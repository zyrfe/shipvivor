//! A patrol saved to disk, to sail on from later. Mid-battle the whole battle is kept,
//! every ship, shell, fire and plane exactly as it stood, with her helm and the run; in
//! the yard, at the chart or over the cards, the run as it stands. The title offers to
//! resume it, or to start a new run, which gives the saved one up when she sails.
//!
//! The patrol is saved as each sea opens, on reaching the cards, the yard, the chart or
//! the Regent's intercept, and whenever the game is left: from the pause menu, the
//! title's Quit, or the window's close button. A run won or lost has nothing to resume, so
//! its save is thrown away. Test mode and the helm trial are never saved.
//!
//! The file is `patrol.save` in the settings folder, or the one `SHIPVIVOR_SAVE_FILE`
//! names. It holds a short label, read for the title on its own, then the patrol: both
//! MessagePack with field names, so a save from a build whose battle has changed shape
//! fails to read rather than reading wrong. Every type in a battle or a run derives
//! `serde::Serialize` and `serde::Deserialize` for it, as each derives `Clone` for the
//! rewind timeline.
use crate::state::{Campaign, Embarked, Encounter, Guns, Mode, PlayerHelm, Screen, TURRETS};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use shipvivor_campaign::{CareerStart, Phase, Run};
use shipvivor_encounter::{Battle, Control};
use shipvivor_navigation::Helm;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Raised when saves written before can no longer be read as the same patrol, though
/// their fields still parse.
const VERSION: u32 = 1;
/// The first line of every save file.
const MAGIC: &[u8] = b"SHIPVIVOR PATROL\n";

pub struct SavePlugin;
impl Plugin for SavePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Shelf::open())
            .add_systems(Update, checkpoint.after(crate::ui::rebuild_screen))
            .add_systems(PreUpdate, close_requested)
            .add_systems(
                Last,
                save_on_exit
                    .run_if(on_message::<AppExit>)
                    .before(crate::telemetry::sign_off),
            );
    }
}

/// What the title shows of a saved patrol, read without the rest of it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Label {
    pub version: u32,
    /// The build that wrote it, or "dev".
    pub build: String,
    /// Seconds since 1970 when it was saved.
    pub saved_at: u64,
    /// The round, from 1.
    pub round: usize,
    pub sea: String,
    /// Seconds she had sailed in that sea.
    pub elapsed: f32,
    /// Saved mid-battle, rather than in the yard, at the chart or over the cards.
    pub in_battle: bool,
    pub hull_percent: u16,
    /// A career run's captain.
    pub captain: Option<String>,
}
impl Label {
    /// Where she is, in a line: "Round 3, Ironsound: 2:14 into the battle, hull 81%".
    pub fn whereabouts(&self) -> String {
        let secs = self.elapsed.max(0.) as u32;
        let at = if self.in_battle {
            format!("{}:{:02} into the battle", secs / 60, secs % 60)
        } else {
            "between seas".to_string()
        };
        format!(
            "Round {}, {}: {at}, hull {}%",
            self.round, self.sea, self.hull_percent
        )
    }
    /// How long ago it was saved, roughly: "Saved 5 min ago".
    pub fn age(&self, now: u64) -> String {
        let mins = now.saturating_sub(self.saved_at) / 60;
        match mins {
            0 => "Saved just now".into(),
            1..60 => format!("Saved {mins} min ago"),
            60..2880 => format!("Saved {} h ago", mins / 60),
            _ => format!("Saved {} days ago", mins / 1440),
        }
    }
}

/// The patrol itself, as it is written.
#[derive(Serialize)]
struct Outgoing<'a> {
    run: &'a Run,
    battle: &'a Battle,
    helm: &'a Helm,
    hits: u32,
    sunk: u32,
    watch: &'a crate::captain::Watch,
    career: &'a Option<CareerStart>,
    controls: &'a [Control; TURRETS],
    /// The run log's code, so the log carries on where it stopped.
    log: Option<&'a str>,
}
/// The patrol itself, as it is read back.
#[derive(Deserialize)]
struct Body {
    run: Run,
    battle: Battle,
    helm: Helm,
    hits: u32,
    sunk: u32,
    watch: crate::captain::Watch,
    career: Option<CareerStart>,
    controls: [Control; TURRETS],
    log: Option<String>,
}

/// The saved patrol, if there is one, read from disk when the game opens and again each
/// time it is written.
#[derive(Resource, Default)]
pub struct Shelf {
    /// Where saves are kept. `None` keeps nothing, as in tests.
    path: Option<PathBuf>,
    /// The saved patrol's label, when there is a save and its label can be read.
    pub label: Option<Label>,
    /// Why the save there can't be resumed, when it can't.
    pub problem: Option<String>,
    body: Option<Box<Body>>,
}
impl Shelf {
    fn open() -> Self {
        if cfg!(test) {
            return Self::default();
        }
        Self::at(file())
    }
    /// The save kept at `path`, read.
    fn at(path: Option<PathBuf>) -> Self {
        let mut shelf = Self {
            path,
            ..default()
        };
        shelf.reread();
        shelf
    }
    fn reread(&mut self) {
        self.label = None;
        self.problem = None;
        self.body = None;
        let Some(path) = &self.path else { return };
        let bytes = match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return,
            Err(err) => {
                self.problem = Some(format!("The saved patrol couldn't be read: {err}"));
                return;
            }
        };
        let (label, body) = decode(&bytes);
        self.label = label;
        match body {
            Ok(body) => self.body = Some(Box::new(body)),
            Err(problem) => {
                warn!("{}: {problem}", path.display());
                self.problem = Some(problem);
            }
        }
    }
    /// A saved patrol the title can resume.
    pub fn resumable(&self) -> bool {
        self.body.is_some()
    }
    /// A save is there, whether or not it can be resumed.
    #[cfg(test)]
    pub fn holds_a_save(&self) -> bool {
        self.label.is_some() || self.problem.is_some()
    }

    /// Save the patrol as it stands, if it is one worth saving: a run under way that is
    /// neither test mode's nor over. A run that is over throws its save away. Says what
    /// it did, for the log.
    pub fn keep(&mut self, patrol: &Patrol) -> Result<Kept, String> {
        let run: &Campaign = patrol.run;
        match worth_saving(run) {
            Worth::Nothing => return Ok(Kept::Nothing),
            Worth::Over => {
                self.discard();
                return Ok(Kept::Discarded);
            }
            Worth::Patrol => {}
        }
        let Some(path) = self.path.clone() else {
            return Ok(Kept::Nothing);
        };
        let label = label_of(run);
        let body = Outgoing {
            run,
            battle: &patrol.battle.0,
            helm: &patrol.helm.0,
            hits: run.hits,
            sunk: run.sunk,
            watch: &run.watch,
            career: &run.career,
            controls: &patrol.guns.controls,
            log: patrol.log,
        };
        let bytes = encode(&label, &body)?;
        write(&path, &bytes).map_err(|err| format!("{}: {err}", path.display()))?;
        self.reread();
        if let Some(problem) = &self.problem {
            return Err(format!("saved, but it won't read back: {problem}"));
        }
        Ok(Kept::Saved(bytes.len()))
    }
    /// Throw the saved patrol away.
    pub fn discard(&mut self) {
        if let Some(path) = &self.path
            && path.exists()
            && let Err(err) = std::fs::remove_file(path)
        {
            warn!("Couldn't remove {}: {err}", path.display());
        }
        self.label = None;
        self.problem = None;
        self.body = None;
    }
    /// Take the saved patrol off the shelf to sail it, as a fresh `Campaign`, battle and
    /// helm. A patrol saved mid-battle opens paused. The save stays on disk until the
    /// next is written over it.
    fn take(&mut self) -> Option<Restored> {
        let body = *self.body.take()?;
        let in_battle = self.label.as_ref().is_some_and(|l| l.in_battle);
        let mode = if in_battle { Mode::Paused } else { Mode::Patrol };
        let mut run = Campaign::with_run(mode, body.run);
        run.hits = body.hits;
        run.sunk = body.sunk;
        run.watch = body.watch;
        run.career = body.career;
        // The body was taken: read it again, so the title can still offer it.
        self.reread();
        Some(Restored {
            run,
            battle: body.battle,
            helm: body.helm,
            controls: body.controls,
            log: body.log,
        })
    }
}

/// What [`Shelf::keep`] did.
#[derive(Debug, PartialEq)]
pub enum Kept {
    /// Nothing to save: no run under way, or test mode's.
    Nothing,
    /// Saved, in so many bytes.
    Saved(usize),
    /// The run is over, and its save was thrown away.
    Discarded,
}

/// The pieces of a patrol a save is made from.
pub struct Patrol<'a> {
    pub run: &'a Campaign,
    pub battle: &'a Encounter,
    pub helm: &'a PlayerHelm,
    pub guns: &'a Guns,
    pub log: Option<&'a str>,
}

/// A saved patrol taken off the shelf.
pub struct Restored {
    pub run: Campaign,
    pub battle: Battle,
    pub helm: Helm,
    pub controls: [Control; TURRETS],
    pub log: Option<String>,
}

enum Worth {
    /// No run under way, or one that is never saved.
    Nothing,
    /// A run won or lost.
    Over,
    Patrol,
}
fn worth_saving(run: &Campaign) -> Worth {
    if run.is_exercise() {
        return Worth::Nothing;
    }
    match run.mode {
        Mode::Title | Mode::Trial => Worth::Nothing,
        Mode::Patrol | Mode::Paused | Mode::Rewind => match run.phase() {
            Phase::Won(_) | Phase::Lost => Worth::Over,
            _ => Worth::Patrol,
        },
    }
}

fn label_of(run: &Campaign) -> Label {
    Label {
        version: VERSION,
        build: crate::ui::BUILD.unwrap_or("dev").to_string(),
        saved_at: now(),
        round: run.stage.round(),
        sea: run.stage.mission().name.to_string(),
        elapsed: run.elapsed,
        in_battle: run.phase() == Phase::Sailing,
        hull_percent: run.hull_percent(),
        captain: run.captain.as_ref().map(|c| c.name.clone()),
    }
}

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |t| t.as_secs())
}

fn encode(label: &Label, body: &Outgoing) -> Result<Vec<u8>, String> {
    let mut bytes = MAGIC.to_vec();
    rmp_serde::encode::write_named(&mut bytes, label).map_err(|e| e.to_string())?;
    rmp_serde::encode::write_named(&mut bytes, body).map_err(|e| e.to_string())?;
    Ok(bytes)
}

/// The label, when it reads, and the patrol, or why it can't be resumed.
fn decode(bytes: &[u8]) -> (Option<Label>, Result<Body, String>) {
    let Some(rest) = bytes.strip_prefix(MAGIC) else {
        return (None, Err("The save file isn't a saved patrol.".into()));
    };
    let mut de = rmp_serde::Deserializer::new(rest);
    let label = match Label::deserialize(&mut de) {
        Ok(label) => label,
        Err(err) => return (None, Err(format!("The saved patrol is damaged ({err})."))),
    };
    if label.version != VERSION {
        return (
            Some(label),
            Err("The saved patrol was made by an older build, and can't be resumed.".into()),
        );
    }
    let body = Body::deserialize(&mut de).map_err(|err| {
        format!("The saved patrol was made by a build whose ships have changed since ({err}).")
    });
    (Some(label), body)
}

/// Write the file whole or not at all: to a partial file first, then over the save.
fn write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let partial = path.with_extension("save.partial");
    std::fs::write(&partial, bytes)?;
    std::fs::rename(&partial, path)
}

/// Where the patrol is saved: the file `SHIPVIVOR_SAVE_FILE` names, or `patrol.save` in
/// the settings folder.
fn file() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("SHIPVIVOR_SAVE_FILE") {
        return Some(path.into());
    }
    crate::ensign::settings_folder().map(|folder| folder.join("patrol.save"))
}

/// The screens a patrol is saved on reaching: each sea as it opens, and every stop
/// between seas.
fn checkpoint_at(was: Option<Screen>, now: Screen) -> bool {
    let between = |s: Screen| {
        matches!(
            s,
            Screen::Refit | Screen::Drydock(_) | Screen::Chart | Screen::Intercept(_)
        )
    };
    let report = |s: Screen| matches!(s, Screen::Won(_) | Screen::Lost);
    // Back to the fight from a pause, the chart or a level's cards is no sea opening.
    let in_sea = |s: Option<Screen>| {
        matches!(
            s,
            Some(
                Screen::Sailing
                    | Screen::Paused
                    | Screen::PassageMap
                    | Screen::Rewind
                    | Screen::Refit
            )
        )
    };
    match now {
        Screen::Sailing => !in_sea(was),
        s if between(s) || report(s) => was != Some(s),
        _ => false,
    }
}

/// Save the patrol at each checkpoint, and throw it away once the run is won or lost.
fn checkpoint(
    run: Res<Campaign>,
    battle: Res<Encounter>,
    helm: Res<PlayerHelm>,
    guns: Res<Guns>,
    log: Option<Res<crate::telemetry::Logbook>>,
    mut shelf: ResMut<Shelf>,
    mut was: Local<Option<Screen>>,
) {
    let now = run.screen();
    if *was == Some(now) {
        return;
    }
    let due = checkpoint_at(*was, now);
    *was = Some(now);
    if !due {
        return;
    }
    let patrol = Patrol {
        run: &run,
        battle: &battle,
        helm: &helm,
        guns: &guns,
        log: log.as_deref().and_then(|l| l.code()),
    };
    if let Err(err) = shelf.keep(&patrol) {
        warn!("Couldn't save the patrol: {err}");
    }
}

/// The window's close button saves the patrol and leaves the game, through the same
/// exit as the menus' Quit, rather than closing the window under a running game.
fn close_requested(
    mut requests: MessageReader<bevy::window::WindowCloseRequested>,
    mut exit: MessageWriter<AppExit>,
) {
    if requests.read().next().is_some() {
        exit.write(AppExit::Success);
    }
}

/// However the game is left, a patrol under way is saved first, and its log says so.
fn save_on_exit(
    run: Res<Campaign>,
    battle: Res<Encounter>,
    helm: Res<PlayerHelm>,
    guns: Res<Guns>,
    log: Option<ResMut<crate::telemetry::Logbook>>,
    mut shelf: ResMut<Shelf>,
) {
    let mut log = log;
    let code = log.as_deref().and_then(|l| l.code()).map(str::to_owned);
    let patrol = Patrol {
        run: &run,
        battle: &battle,
        helm: &helm,
        guns: &guns,
        log: code.as_deref(),
    };
    match shelf.keep(&patrol) {
        Ok(Kept::Saved(_)) => {
            if let Some(log) = log.as_deref_mut() {
                log.give_up("saved and closed: resume it from the title");
            }
        }
        Ok(_) => {}
        Err(err) => warn!("Couldn't save the patrol: {err}"),
    }
}

/// Save the patrol and go back to the title, where it can be resumed.
pub fn save_to_title(
    shelf: &mut Shelf,
    patrol: &Patrol,
    log: Option<&mut crate::telemetry::Logbook>,
) {
    match shelf.keep(patrol) {
        Ok(Kept::Saved(_)) => {
            if let Some(log) = log {
                log.give_up("saved: back to the title, to be resumed from there");
            }
        }
        Ok(_) => {}
        Err(err) => warn!("Couldn't save the patrol: {err}"),
    }
}

/// Sail the saved patrol on from where it was saved. `false` if there is none to resume.
pub fn resume(
    shelf: &mut Shelf,
    run: &mut Campaign,
    battle: &mut Encounter,
    helm: &mut PlayerHelm,
    guns: &mut Guns,
    view: &mut crate::camera::ShipView,
    log: Option<&mut crate::telemetry::Logbook>,
    commands: &mut Commands,
) -> bool {
    let Some(restored) = shelf.take() else {
        return false;
    };
    *run = restored.run;
    battle.0 = restored.battle;
    helm.0 = restored.helm;
    guns.controls = restored.controls;
    guns.selected = None;
    guns.volley = None;
    guns.launch_pending = false;
    guns.torpedo_mode = false;
    guns.firing = false;
    *view = crate::camera::ShipView::astern(helm.heading);
    view.hull_extension = run.added_length();
    if let Some(log) = log {
        log.resumed(restored.log.as_deref(), run, battle);
    }
    commands.trigger(Embarked);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> (Campaign, Encounter, PlayerHelm, Guns) {
        let mut run = Campaign::new(Mode::Patrol);
        run.seed = 41;
        let battle = Encounter::default();
        let helm = PlayerHelm::cruising();
        let mut guns = Guns::default();
        guns.controls[1] = guns.controls[1].next();
        run.hits = 7;
        (run, battle, helm, guns)
    }

    #[test]
    fn a_patrol_reads_back_as_it_was_written() {
        let (run, battle, helm, guns) = sample();
        let label = label_of(&run);
        let body = Outgoing {
            run: &run,
            battle: &battle.0,
            helm: &helm.0,
            hits: run.hits,
            sunk: run.sunk,
            watch: &run.watch,
            career: &run.career,
            controls: &guns.controls,
            log: Some("ABCDEFG"),
        };
        let bytes = encode(&label, &body).unwrap();
        let (read, body) = decode(&bytes);
        assert_eq!(read.as_ref(), Some(&label));
        let body = body.unwrap();
        assert_eq!(body.hits, 7);
        assert_eq!(body.run.seed, 41);
        assert_eq!(body.controls, guns.controls);
        assert_eq!(body.log.as_deref(), Some("ABCDEFG"));
        // The battle comes back whole: written again, it is the same bytes.
        let again = Outgoing {
            run: &body.run,
            battle: &body.battle,
            helm: &body.helm,
            hits: body.hits,
            sunk: body.sunk,
            watch: &body.watch,
            career: &body.career,
            controls: &body.controls,
            log: body.log.as_deref(),
        };
        assert_eq!(encode(&label, &again).unwrap(), bytes);
    }

    /// How big a late, crowded battle's save is and how long it takes, after a minute of
    /// fighting: `cargo test --release save::tests::weigh -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn weigh() {
        use shipvivor_campaign::{Grade, Stage};
        let mut run = Campaign::with_run(
            Mode::Patrol,
            Run::exercise(Stage::CrownDeep, Grade::Tough, 9, 20),
        );
        run.mode = Mode::Patrol;
        let passage = crate::passage::Passage::graded(Stage::CrownDeep, Grade::Tough)
            .with_strength(run.strength())
            .with_squadrons(run.squadrons());
        let chart = passage.chart(run.seed);
        let rewards = crate::options::GameOptions::default().rewards;
        let mut battle = Encounter(shipvivor_sim::open_battle(
            passage.sector(),
            &chart,
            &run,
            rewards,
            true,
        ));
        let mut helm = PlayerHelm(shipvivor_sim::helm_at_start(&chart, &battle, true));
        for _ in 0..3600 {
            shipvivor_sim::steer(&run, &battle, &mut helm, 0.3, 1. / 60., true);
            let aim = shipvivor_encounter::Aim::Nearest;
            let ev = shipvivor_sim::engage(&run, &mut battle, &mut helm, 1. / 60., aim, None);
            shipvivor_sim::settle(&mut run, &mut battle, &helm, 1. / 60., &ev, None);
        }
        let guns = Guns::default();
        let body = Outgoing {
            run: &run,
            battle: &battle.0,
            helm: &helm.0,
            hits: 0,
            sunk: 0,
            watch: &run.watch,
            career: &run.career,
            controls: &guns.controls,
            log: None,
        };
        let started = std::time::Instant::now();
        let bytes = encode(&label_of(&run), &body).unwrap();
        let wrote = started.elapsed();
        let started = std::time::Instant::now();
        let (_, read) = decode(&bytes);
        let read_in = started.elapsed();
        assert!(read.is_ok());
        eprintln!(
            "{} raiders: {} KB, written in {wrote:?}, read in {read_in:?}",
            battle.raiders().len(),
            bytes.len() / 1024
        );
    }

    #[test]
    fn a_save_from_another_shape_says_why_it_cannot_resume() {
        let (label, body) = decode(b"not a save");
        assert!(label.is_none() && body.is_err());
        let mut bytes = MAGIC.to_vec();
        let label = Label {
            version: VERSION,
            ..label_of(&Campaign::new(Mode::Patrol))
        };
        rmp_serde::encode::write_named(&mut bytes, &label).unwrap();
        rmp_serde::encode::write_named(&mut bytes, &("half", "a", "patrol")).unwrap();
        let (read, body) = decode(&bytes);
        assert_eq!(read, Some(label));
        assert!(body.err().unwrap().contains("changed since"));
    }

    #[test]
    fn it_saves_as_each_sea_opens_and_at_every_stop_between() {
        use shipvivor_campaign::LegEnd;
        let yard = Screen::Drydock(LegEnd::BasesDestroyed);
        assert!(checkpoint_at(Some(Screen::Chart), Screen::Sailing));
        assert!(checkpoint_at(Some(Screen::Departure), Screen::Sailing));
        assert!(!checkpoint_at(Some(Screen::Paused), Screen::Sailing));
        assert!(!checkpoint_at(Some(Screen::PassageMap), Screen::Sailing));
        assert!(!checkpoint_at(Some(Screen::Refit), Screen::Sailing));
        assert!(checkpoint_at(Some(Screen::Secured), yard));
        assert!(checkpoint_at(Some(yard), Screen::Chart));
        assert!(checkpoint_at(Some(Screen::Sailing), Screen::Lost));
        assert!(!checkpoint_at(Some(Screen::Sailing), Screen::Paused));
    }

    #[test]
    fn a_save_on_disk_resumes_and_test_mode_leaves_it_be() {
        let folder = std::env::temp_dir().join(format!("shipvivor-save-{}", std::process::id()));
        let path = folder.join("patrol.save");
        let mut shelf = Shelf::at(Some(path.clone()));
        assert!(!shelf.holds_a_save());
        let (run, battle, helm, guns) = sample();
        let patrol = Patrol {
            run: &run,
            battle: &battle,
            helm: &helm,
            guns: &guns,
            log: None,
        };
        assert!(matches!(shelf.keep(&patrol), Ok(Kept::Saved(_))));
        assert!(Shelf::at(Some(path.clone())).resumable());
        let restored = shelf.take().unwrap();
        assert_eq!(restored.run.hits, 7);
        assert_eq!(restored.run.mode, Mode::Paused);
        assert!(shelf.resumable(), "still offered until another is written");
        // Test mode is never saved, and doesn't touch the save there.
        let test = Campaign::with_run(Mode::Patrol, Run::exercise(
            shipvivor_campaign::Stage::IronNarrows,
            shipvivor_campaign::Grade::Tough,
            3,
            1,
        ));
        let patrol = Patrol { run: &test, ..patrol };
        assert_eq!(shelf.keep(&patrol), Ok(Kept::Nothing));
        assert!(path.exists());
        shelf.discard();
        assert!(!path.exists() && !shelf.holds_a_save());
        let _ = std::fs::remove_dir_all(folder);
    }
}
