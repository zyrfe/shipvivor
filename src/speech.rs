//! Voices aboard. The captain and the officers speak at the turns of a patrol: setting
//! out, a battle line forming, the clock run out, every base down, and the end of her.
//! Every line said shows as a subtitle at the foot of the screen, whether or not a
//! recording of it is found.
//!
//! The words come from `data/voice_lines.toml`. A recording of a line is the file
//! `data/voices/<who>/<id>.wav` (16-bit PCM), looked for beside the executable and then
//! in the folder the game was started from, and read the first time it is wanted.
use crate::{
    career::CareerBook,
    crew_book::CrewBook,
    sound::Soundboard,
    state::{Campaign, Embarked, Encounter, Mode, Screen},
};
use bevy::{
    prelude::*,
    text::{FontSize, FontSource},
};
use shipvivor_acoustics::SAMPLE_RATE;
use shipvivor_campaign::lines::{Line, Moment, Script};
use shipvivor_encounter::EnemyClass;
use std::{
    collections::{HashMap, VecDeque},
    fmt::Write as _,
    path::PathBuf,
    sync::Arc,
    time::Instant,
};

/// The captain of a run with none appointed: the first to take Breakwater out.
const STANDING_CAPTAIN: &str = "calloway";
/// The post whose officer calls a fleet in sight.
const LOOKOUT_POST: &str = "signals";
/// Seconds a subtitle stays up after its recording ends, and between one line and the next.
const LINGER: f32 = 0.6;
const BETWEEN: f32 = 0.3;
/// Lines said lately, kept for a dev capture's note so a line on screen can be found.
const HEARD: usize = 4;
/// Seconds a line with no recording is shown for: a floor, and a share for each letter.
const READING: (f32, f32) = (2.2, 0.06);
/// Words and speaker, as shares of the screen's height in hundredths.
const WORDS: f32 = 2.4;
const SPEAKER: f32 = 1.4;

pub struct SpeechPlugin;
impl Plugin for SpeechPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Speech>()
            .add_observer(embark)
            .add_systems(Startup, build)
            .add_systems(Update, (watch, say, show).chain());
    }
}

/// Something someone aboard has to say, waiting its turn or being said.
#[derive(Clone, Debug, PartialEq)]
struct Said {
    /// The line in the script.
    line: Line,
    /// Who, as the subtitle names them: "CAPTAIN ASHBY", "SIGNALS · CALLENDER".
    speaker: String,
    words: String,
    recording: Option<Arc<[f32]>>,
}

impl Said {
    /// Seconds it holds the screen.
    fn seconds(&self) -> f32 {
        match &self.recording {
            Some(samples) => samples.len() as f32 / SAMPLE_RATE as f32 + LINGER,
            None => READING.0.max(READING.1 * self.words.chars().count() as f32) + LINGER,
        }
    }
}

/// What the patrol has done that someone might speak to.
#[derive(Default)]
struct Watch {
    /// A new course has been set and nobody has spoken to it yet.
    embarked: bool,
    screen: Option<Screen>,
    /// The clock has run out on this leg and been spoken to.
    late: bool,
    /// The lead ship of each squadron deployed so far, and battle time when last looked.
    lines: Vec<u64>,
    seen: f32,
}

#[derive(Resource)]
pub struct Speech {
    script: Script,
    /// Recordings read so far, by speaker and line, with `None` for one not found.
    recordings: HashMap<(String, String), Option<Arc<[f32]>>>,
    folder: Option<PathBuf>,
    waiting: VecDeque<Said>,
    /// The line being said and the seconds it has left on screen.
    saying: Option<(Said, f32)>,
    /// Lines said, which turns over the takes.
    spoken: u64,
    /// The last few lines said, newest first, and when they were.
    heard: VecDeque<(Said, Instant)>,
    watch: Watch,
}

impl Default for Speech {
    fn default() -> Self {
        let folder = if cfg!(test) { None } else { voices_folder() };
        match &folder {
            Some(folder) => info!("Voice recordings from {}", folder.display()),
            None => info!("No data/voices folder found: lines are subtitled only"),
        }
        Self {
            script: Script::stock(),
            recordings: HashMap::new(),
            folder,
            waiting: VecDeque::new(),
            saying: None,
            spoken: 0,
            heard: VecDeque::new(),
            watch: Watch::default(),
        }
    }
}

impl Speech {
    /// Queue `who`'s next take for a moment. Someone with no line for it says nothing.
    fn say(&mut self, who: &str, speaker: String, moment: Moment) {
        let Some(line) = self.script.pick(who, moment, self.spoken).cloned() else {
            return;
        };
        self.spoken += 1;
        let recording = self.recording(who, &line.id);
        self.waiting.push_back(Said {
            words: line.said(),
            line,
            speaker,
            recording,
        });
    }

    /// The lines on screen, waiting and said lately, for a dev capture's note: who, the
    /// line's id in `data/voice_lines.toml`, its words with their tags, and its recording.
    pub fn note(&self) -> String {
        let mut s = String::new();
        if self.heard.is_empty() && self.waiting.is_empty() {
            return s;
        }
        let _ = writeln!(s, "- Voice lines (data/voice_lines.toml), newest first:");
        let on_screen = self.saying.as_ref().is_some_and(|(_, left)| *left > 0.);
        let entry = |s: &mut String, when: &str, said: &Said| {
            let Line { who, id, text } = &said.line;
            let recorded = if said.recording.is_some() {
                format!("data/voices/{who}/{id}.wav")
            } else {
                "no recording, subtitle only".into()
            };
            let _ = writeln!(
                s,
                "  - {when}: {}, `{who}` `{id}`: \"{text}\" ({recorded})",
                said.speaker
            );
        };
        for said in self.waiting.iter().rev() {
            entry(&mut s, "Waiting", said);
        }
        for (n, (said, at)) in self.heard.iter().enumerate() {
            let when = if n == 0 && on_screen {
                "On screen now".to_owned()
            } else {
                format!("{:.0} s ago", at.elapsed().as_secs_f32())
            };
            entry(&mut s, &when, said);
        }
        s
    }

    fn recording(&mut self, who: &str, id: &str) -> Option<Arc<[f32]>> {
        let key = (who.to_owned(), id.to_owned());
        if let Some(found) = self.recordings.get(&key) {
            return found.clone();
        }
        let file = self.folder.as_ref()?.join(who).join(format!("{id}.wav"));
        let found = std::fs::read(&file).ok().and_then(|bytes| {
            let samples = wav(&bytes);
            if samples.is_none() {
                warn!("{} is not 16-bit PCM WAV", file.display());
            }
            samples
        });
        self.recordings.insert(key, found.clone());
        found
    }
}

/// `data/voices` beside the executable, else in the folder the game was started from.
fn voices_folder() -> Option<PathBuf> {
    let beside = std::env::current_exe()
        .ok()
        .and_then(|exe| Some(exe.parent()?.join("data/voices")));
    [beside, Some(PathBuf::from("data/voices"))]
        .into_iter()
        .flatten()
        .find(|path| path.is_dir())
}

/// The samples of a 16-bit PCM WAV, mixed down to one channel at [`SAMPLE_RATE`].
fn wav(bytes: &[u8]) -> Option<Arc<[f32]>> {
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return None;
    }
    let (mut format, mut data) = (None, None);
    let mut at = 12;
    while at + 8 <= bytes.len() {
        let id = &bytes[at..at + 4];
        let len = u32::from_le_bytes(bytes[at + 4..at + 8].try_into().ok()?) as usize;
        let body = bytes.get(at + 8..(at + 8 + len).min(bytes.len()))?;
        match id {
            b"fmt " if body.len() >= 16 => {
                let word = |i: usize| u16::from_le_bytes([body[i], body[i + 1]]);
                let rate = u32::from_le_bytes(body[4..8].try_into().ok()?);
                format = Some((word(0), word(2).max(1) as usize, rate, word(14)));
            }
            b"data" => data = Some(body),
            _ => {}
        }
        at += 8 + len + (len & 1);
    }
    let (pcm, channels, rate, bits) = format?;
    if pcm != 1 || bits != 16 || rate == 0 {
        return None;
    }
    let frames: Vec<f32> = data?
        .chunks_exact(2 * channels)
        .map(|frame| {
            let sum: f32 = (frame.as_chunks::<2>().0.iter())
                .map(|&s| f32::from(i16::from_le_bytes(s)))
                .sum();
            sum / (channels as f32 * 32768.)
        })
        .collect();
    if rate == SAMPLE_RATE {
        return Some(frames.into());
    }
    // Any other rate is drawn out or squeezed to the mixer's, a straight line between samples.
    let step = rate as f64 / f64::from(SAMPLE_RATE);
    let out = (frames.len() as f64 / step) as usize;
    let resampled: Vec<f32> = (0..out)
        .map(|n| {
            let t = n as f64 * step;
            let (i, f) = (t as usize, (t.fract()) as f32);
            let a = frames[i.min(frames.len() - 1)];
            let b = frames[(i + 1).min(frames.len() - 1)];
            a + (b - a) * f
        })
        .collect();
    Some(resampled.into())
}

fn embark(_: On<Embarked>, mut speech: ResMut<Speech>) {
    speech.watch.embarked = true;
}

/// The captain in command, and who the subtitle says is speaking.
fn captain(run: &Campaign, crew: &CrewBook) -> (String, String) {
    let id = (run.captain.as_ref().map(|c| c.id.clone())).unwrap_or(STANDING_CAPTAIN.into());
    let name = (crew.wardroom.captains.iter())
        .find(|c| c.id == id)
        .map_or(id.clone(), |c| c.name.clone());
    let surname = name.rsplit(' ').next().unwrap_or(&name).to_uppercase();
    (id, format!("CAPTAIN {surname}"))
}

/// The officer seated at the lookout post this run, if the captain has one there.
fn lookout(run: &Campaign, crew: &CrewBook, book: &CareerBook) -> Option<(String, String)> {
    let wardroom = &crew.wardroom;
    let post = wardroom.posts.iter().position(|p| p.id == LOOKOUT_POST)?;
    let career = book.roster.get(&run.captain.as_ref()?.id)?;
    let recruit = (*career.appointed(wardroom).get(post)?)?;
    let officer = wardroom.officer(&recruit.officer)?;
    let surname = officer.name.rsplit(' ').next().unwrap_or(&officer.name);
    let speaker = format!(
        "{} · {}",
        wardroom.posts[post].name.to_uppercase(),
        surname.to_uppercase()
    );
    Some((officer.id.clone(), speaker))
}

/// Squadrons deployed in the battle, each by its lead ship.
fn deployed(battle: &Encounter) -> Vec<u64> {
    (battle.squadrons())
        .filter(|(_, deployed)| *deployed)
        .filter_map(|(ships, _)| ships.first().copied())
        .collect()
}

/// Notice the turns of the patrol and have the right person speak to each.
fn watch(
    run: Res<Campaign>,
    battle: Res<Encounter>,
    crew: Res<CrewBook>,
    book: Res<CareerBook>,
    mut speech: ResMut<Speech>,
) {
    let screen = run.screen();
    let was = speech.watch.screen.replace(screen);
    if run.mode != Mode::Patrol && !matches!(screen, Screen::Paused | Screen::Rewind) {
        return;
    }
    let (skipper, title) = captain(&run, &crew);
    // Setting out: the captain speaks once she is under way. What the scouts already
    // knew of the sea is no news.
    if speech.watch.embarked && screen == Screen::Sailing && run.mode == Mode::Patrol {
        speech.watch = Watch {
            screen: Some(screen),
            lines: deployed(&battle),
            seen: battle.at_sea(),
            ..Watch::default()
        };
        speech.say(&skipper, title.clone(), Moment::Enter);
    }
    let arrived = |now: Screen| was != Some(now) && screen == now;
    if (arrived(Screen::Secured)
        || matches!(screen, Screen::Won(_)) && !matches!(was, Some(Screen::Won(_))))
        && was.is_some()
    {
        speech.say(&skipper, title.clone(), Moment::Victory);
    }
    if arrived(Screen::Lost) && was.is_some() {
        speech.waiting.clear();
        speech.say(&skipper, title.clone(), Moment::Rout);
    }
    if screen != Screen::Sailing {
        return;
    }
    if run.late() && !speech.watch.late {
        speech.watch.late = true;
        speech.say(&skipper, title.clone(), Moment::ObjectiveFailed);
    }
    // A battle wound back is taken as it now stands.
    if battle.at_sea() < speech.watch.seen {
        speech.watch.lines = deployed(&battle);
    }
    speech.watch.seen = battle.at_sea();
    // A battle line forming: heavy ships in a line, which want careful handling.
    for (ships, deployed) in battle.squadrons() {
        let Some(&lead) = ships.first() else {
            continue;
        };
        if !deployed || speech.watch.lines.contains(&lead) {
            continue;
        }
        speech.watch.lines.push(lead);
        let line: Vec<_> = (battle.raiders().iter())
            .filter(|r| ships.contains(&r.body.id) && !r.class.is_boss())
            .collect();
        let count = |class| line.iter().filter(|r| r.class == class).count();
        if count(EnemyClass::Battleship) == 0 && count(EnemyClass::Cruiser) < 2 {
            continue;
        }
        let (who, speaker) =
            lookout(&run, &crew, &book).unwrap_or((skipper.clone(), title.clone()));
        speech.say(&who, speaker, Moment::Armada);
    }
}

/// Say the next line once the last is done, on the clock of the room, not the battle:
/// speech goes on through a pause.
fn say(time: Option<Res<Time<Real>>>, board: Res<Soundboard>, mut speech: ResMut<Speech>) {
    let dt = time.map_or(0., |t| t.delta_secs());
    if let Some((_, left)) = &mut speech.saying {
        *left -= dt;
        if *left > -BETWEEN {
            return;
        }
        speech.saying = None;
    }
    let Some(said) = speech.waiting.pop_front() else {
        return;
    };
    if let Some(recording) = &said.recording {
        board.speak(recording.clone());
    }
    let seconds = said.seconds();
    speech.heard.push_front((said.clone(), Instant::now()));
    speech.heard.truncate(HEARD);
    speech.saying = Some((said, seconds));
}

#[derive(Component)]
struct Subtitle;
#[derive(Component)]
struct SubtitleSpeaker;
#[derive(Component)]
struct SubtitleWords;
/// A subtitle line's words and the face they are set in.
type Lettering = (&'static mut Text, &'static mut TextFont);

fn build(mut cmd: Commands) {
    let plate = cmd
        .spawn((
            Subtitle,
            Node {
                position_type: PositionType::Absolute,
                bottom: percent(9.),
                left: percent(25.),
                width: percent(50.),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                ..default()
            },
            Visibility::Hidden,
            GlobalZIndex(40),
        ))
        .id();
    let card = cmd
        .spawn((
            Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                padding: UiRect::axes(px(22), px(10)),
                row_gap: px(4),
                ..default()
            },
            BackgroundColor(Color::srgba(0.02, 0.04, 0.06, 0.72)),
            ChildOf(plate),
        ))
        .id();
    cmd.spawn((
        SubtitleSpeaker,
        Text::default(),
        TextFont {
            font_size: FontSize::Vh(SPEAKER),
            ..default()
        },
        TextColor(Color::srgb(0.93, 0.76, 0.38)),
        ChildOf(card),
    ));
    cmd.spawn((
        SubtitleWords,
        Text::default(),
        TextFont {
            font_size: FontSize::Vh(WORDS),
            ..default()
        },
        TextColor(Color::srgb(0.96, 0.96, 0.93)),
        TextLayout::justify(Justify::Center),
        ChildOf(card),
    ));
}

/// The line being said, at the foot of the screen.
fn show(
    speech: Res<Speech>,
    insignia: Option<Res<crate::insignia::Insignia>>,
    mut plate: Query<&mut Visibility, With<Subtitle>>,
    mut speaker: Query<Lettering, (With<SubtitleSpeaker>, Without<SubtitleWords>)>,
    mut words: Query<Lettering, (With<SubtitleWords>, Without<SubtitleSpeaker>)>,
) {
    let Ok(mut visibility) = plate.single_mut() else {
        return;
    };
    let shown = speech.saying.as_ref().filter(|(_, left)| *left > 0.);
    let want = if shown.is_some() {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    visibility.set_if_neq(want);
    let Some((said, _)) = shown else {
        return;
    };
    for (line, value) in [
        (speaker.single_mut().ok(), &said.speaker),
        (words.single_mut().ok(), &said.words),
    ] {
        let Some((mut text, mut font)) = line else {
            continue;
        };
        if text.0 != *value {
            text.0.clone_from(value);
        }
        // The script's dashes, ellipses and the speaker's dot are not in Bevy's own
        // font, so they are set in the display face, which has them.
        if let Some(face) = &insignia
            && font.font != FontSource::Handle(face.display_face.clone())
        {
            font.font = FontSource::Handle(face.display_face.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn riff(channels: u16, rate: u32, samples: &[i16]) -> Vec<u8> {
        let data: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
        let mut out = b"RIFF".to_vec();
        out.extend(((36 + 26 + data.len()) as u32).to_le_bytes());
        out.extend(b"WAVE");
        // A chunk the reader has no use for, of odd length, comes first.
        out.extend(b"LIST");
        out.extend(17_u32.to_le_bytes());
        out.extend([0; 18]);
        out.extend(b"fmt ");
        out.extend(16_u32.to_le_bytes());
        out.extend(1_u16.to_le_bytes());
        out.extend(channels.to_le_bytes());
        out.extend(rate.to_le_bytes());
        out.extend((rate * 2 * u32::from(channels)).to_le_bytes());
        out.extend((2 * channels).to_le_bytes());
        out.extend(16_u16.to_le_bytes());
        out.extend(b"data");
        out.extend((data.len() as u32).to_le_bytes());
        out.extend(data);
        out
    }

    #[test]
    fn a_recording_is_read_to_one_channel_at_the_mixer_rate() {
        let mono = wav(&riff(1, SAMPLE_RATE, &[0, 16384, -32768])).unwrap();
        assert_eq!(&*mono, &[0., 0.5, -1.]);
        // Two channels are mixed down.
        let stereo = wav(&riff(2, SAMPLE_RATE, &[16384, 0, -16384, -16384])).unwrap();
        assert_eq!(&*stereo, &[0.25, -0.5]);
        // Half the rate is drawn out to twice the samples.
        let slow = wav(&riff(1, SAMPLE_RATE / 2, &[0; 100])).unwrap();
        assert_eq!(slow.len(), 200);
        assert!(wav(b"not a wave file at all").is_none());
    }

    #[test]
    fn the_captain_speaks_at_the_turns_of_a_patrol_and_every_line_is_subtitled() {
        use crate::tests::{headless_game, press};
        let mut app = headless_game();
        app.add_plugins(SpeechPlugin);
        let w = app.world_mut();
        w.run_system_cached(build).unwrap();
        let script = Script::stock();
        let takes = |moment| -> Vec<String> {
            (script.takes(STANDING_CAPTAIN, moment).iter())
                .map(|l| l.said())
                .collect()
        };
        // A run with no captain appointed sails under the standing one. Setting out, he
        // speaks, with no recording in a test, and the words are up at the foot.
        press(w, KeyCode::KeyN);
        press(w, KeyCode::Digit1);
        assert_eq!(w.resource::<Campaign>().screen(), Screen::Sailing);
        let (said, _) = w
            .resource::<Speech>()
            .saying
            .clone()
            .expect("a line is said");
        assert_eq!(said.speaker, "CAPTAIN CALLOWAY");
        assert!(takes(Moment::Enter).contains(&said.words));
        assert!(said.recording.is_none());
        let mut words = w.query_filtered::<&Text, With<SubtitleWords>>();
        assert_eq!(words.single(w).unwrap().0, said.words);
        let mut plate = w.query_filtered::<&Visibility, With<Subtitle>>();
        assert_eq!(*plate.single(w).unwrap(), Visibility::Inherited);
        // A capture taken now names the line, so it can be found in the script.
        let note = w.resource::<Speech>().note();
        assert!(note.contains("On screen now: CAPTAIN CALLOWAY, `calloway` `enter-"));
        assert!(note.contains(&said.line.text) && note.contains("subtitle only"));
        // The clock runs out: that waits its turn behind the line being said.
        w.resource_mut::<Campaign>().elapsed = 600.;
        w.run_schedule(Update);
        let waiting = &w.resource::<Speech>().waiting;
        assert_eq!(waiting.len(), 1);
        assert!(takes(Moment::ObjectiveFailed).contains(&waiting[0].words));
        w.run_schedule(Update);
        assert_eq!(w.resource::<Speech>().waiting.len(), 1, "said once a leg");
        // She goes down: the end of her is said before anything still waiting.
        w.resource_mut::<Campaign>()
            .tick(1., shipvivor_campaign::Objectives::default(), 1000);
        w.run_schedule(Update);
        let speech = w.resource::<Speech>();
        assert_eq!(speech.waiting.len(), 1);
        assert!(takes(Moment::Rout).contains(&speech.waiting[0].words));
    }

    #[test]
    fn a_line_with_no_recording_is_still_shown_long_enough_to_read() {
        let short = Said {
            line: Line {
                who: "ashby".into(),
                id: "rout-1".into(),
                text: "Go!".into(),
            },
            speaker: "CAPTAIN ASHBY".into(),
            words: "Go!".into(),
            recording: None,
        };
        assert!(short.seconds() >= READING.0);
        let long = Said {
            words: "x".repeat(100),
            ..short.clone()
        };
        assert!(long.seconds() > short.seconds());
        let recorded = Said {
            recording: Some(vec![0.; SAMPLE_RATE as usize * 3].into()),
            ..short
        };
        assert!((recorded.seconds() - (3. + LINGER)).abs() < 1e-3);
    }
}
