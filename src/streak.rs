//! Kill streaks: ships sunk one after another, each within [`GAP`] seconds of the last.
//! From the second sinking a board under the sector clock racks them up by class,
//! "+2 Cruiser", "+1 Destroyer", each count springing up as another goes down. When the
//! run of them ends, a banner below says how long it was and what it scored, and the
//! score goes to the leg's and the run's totals, with their bests kept between runs.
use crate::state::{Campaign, Encounter, Screen};
use bevy::prelude::*;
use shipvivor_campaign::Stage;
use shipvivor_encounter::{EffectKind, EnemyClass};
use std::{collections::BTreeMap, path::PathBuf};

/// Seconds after a sinking within which the next keeps the streak going.
pub const GAP: f32 = 10.;
/// Sinkings at which a run of them is a streak: shown on the board and scored.
const LEAST: u32 = 2;
/// Seconds a count springs up when another of its class goes down, and how much bigger
/// it grows at first.
const PULSE: f32 = 0.5;
const SWELL: f32 = 0.3;
/// Seconds the banner for a finished streak stays up, the last of them fading.
const BANNER: f32 = 5.;
const FADE: f32 = 1.2;
/// Rows on the board, one for each class sunk in the streak. There are ten classes.
const ROWS: usize = 10;
const BOARD_WIDTH: f32 = 220.;

fn chalk() -> Color {
    Color::srgb_u8(239, 240, 220)
}
fn sea_glass() -> Color {
    Color::srgb_u8(145, 219, 195)
}
fn brass() -> Color {
    Color::srgb_u8(255, 201, 101)
}
fn coral() -> Color {
    Color::srgb_u8(255, 148, 123)
}
fn plate() -> Color {
    Color::srgba_u8(12, 31, 40, 239)
}
fn dim() -> Color {
    Color::srgb_u8(151, 179, 179)
}

/// Points for one ship of a class in a streak. A streak scores what it sank times how
/// many it sank, so a long one is worth far more than its ships one at a time.
pub fn worth(class: EnemyClass) -> u32 {
    match class {
        EnemyClass::Frigate | EnemyClass::Minelayer => 250,
        EnemyClass::EscortCarrier => 550,
        EnemyClass::Coaster => 50,
        EnemyClass::Patrol | EnemyClass::TorpedoBoat => 100,
        EnemyClass::Freighter | EnemyClass::Tanker | EnemyClass::AmmoShip => 150,
        EnemyClass::Destroyer => 250,
        EnemyClass::Cruiser => 500,
        EnemyClass::Battleship => 1000,
        EnemyClass::Commodore | EnemyClass::Parliament | EnemyClass::Regent => 2500,
    }
}

/// A class's name on the board.
fn name(class: EnemyClass) -> &'static str {
    match class {
        EnemyClass::Freighter => "Freighter",
        other => crate::mission_hud::ship_class(other),
    }
}

/// 12,400.
pub fn figure(n: u32) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// One class's line on the board: how many went down and when the last did, in the
/// voyage's seconds.
#[derive(Clone, Copy)]
struct Row {
    class: EnemyClass,
    count: u32,
    at: f32,
}

/// The streak running now.
#[derive(Default)]
struct Open {
    rows: Vec<Row>,
    count: u32,
    last: f32,
}
impl Open {
    fn score(&self) -> u32 {
        self.rows
            .iter()
            .map(|r| worth(r.class) * r.count)
            .sum::<u32>()
            * self.count
    }
}

/// A finished streak, as its banner shows it.
#[derive(Clone)]
struct Banner {
    at: f32,
    count: u32,
    score: u32,
    leg: u32,
    leg_best: u32,
    run: u32,
    run_best: u32,
    new_leg_best: bool,
    new_run_best: bool,
}

/// The best streak scores kept between runs: a whole run's, and each sea's.
#[derive(Default)]
struct Bests {
    run: u32,
    legs: BTreeMap<String, u32>,
}
impl Bests {
    fn leg(&self, stage: Stage) -> u32 {
        self.legs.get(&key(stage)).copied().unwrap_or(0)
    }
    fn parse(text: &str) -> Self {
        let mut bests = Self::default();
        for line in text.lines() {
            let words: Vec<&str> = line.split_whitespace().collect();
            match words.as_slice() {
                ["run", n] => bests.run = n.parse().unwrap_or(0),
                ["leg", sea, n] => {
                    bests.legs.insert((*sea).into(), n.parse().unwrap_or(0));
                }
                _ => {}
            }
        }
        bests
    }
    fn code(&self) -> String {
        let mut text = format!("run {}\n", self.run);
        for (sea, n) in &self.legs {
            text += &format!("leg {sea} {n}\n");
        }
        text
    }
}
fn key(stage: Stage) -> String {
    format!("{stage:?}")
}

/// Where the bests are kept: the file `SHIPVIVOR_STREAK_FILE` names, or
/// `streak-bests.txt` beside the career.
fn shelf() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("SHIPVIVOR_STREAK_FILE") {
        return Some(path.into());
    }
    crate::ensign::settings_folder().map(|folder| folder.join("streak-bests.txt"))
}

/// Kill streaks, the leg's and the run's streak scores and the bests to beat.
#[derive(Resource)]
pub struct Streak {
    /// The run and the sea being scored.
    leg: Option<(u64, Stage)>,
    /// The voyage's seconds at the last look, to catch the battle wound back.
    seen: f32,
    open: Option<Open>,
    /// Streaks banked this leg, when each ended and what it scored, so winding the
    /// battle back takes back what was scored after the moment it goes to.
    banked: Vec<(f32, u32)>,
    /// What streaks scored on the run's earlier legs.
    earlier: u32,
    banner: Option<Banner>,
    bests: Bests,
}
impl Default for Streak {
    fn default() -> Self {
        let bests = (shelf().filter(|_| !cfg!(test)))
            .and_then(|path| std::fs::read_to_string(path).ok())
            .map(|text| Bests::parse(&text))
            .unwrap_or_default();
        Self {
            leg: None,
            seen: 0.,
            open: None,
            banked: Vec::new(),
            earlier: 0,
            banner: None,
            bests,
        }
    }
}
impl Streak {
    /// What streaks have scored this leg.
    pub fn leg_score(&self) -> u32 {
        self.banked.iter().map(|&(_, n)| n).sum()
    }
    /// What streaks have scored this run.
    pub fn run_score(&self) -> u32 {
        self.earlier + self.leg_score()
    }
    /// The leg's and the run's streak scores as they stand, a streak still running
    /// counted in, and the bests they are up against, for the report at a leg's end:
    /// "Streaks  9,600 (best 12,000)   /   run 30,100 (best 45,000)".
    pub fn report(&self, run: &Campaign) -> String {
        let running = (self.open.as_ref())
            .filter(|o| o.count >= LEAST)
            .map_or(0, Open::score);
        let (leg, total) = (self.leg_score() + running, self.run_score() + running);
        let best = |now: u32, best: u32| {
            if now > best && !run.is_exercise() {
                "new best".to_string()
            } else {
                format!("best {}", figure(best.max(now)))
            }
        };
        format!(
            "Streaks  {} ({})   /   run {} ({})",
            figure(leg),
            best(leg, self.bests.leg(run.stage)),
            figure(total),
            best(total, self.bests.run),
        )
    }

    /// Follow the run onto a new leg or a new run.
    fn follow(&mut self, run: &Campaign) {
        let leg = (run.seed, run.stage);
        match self.leg {
            Some(was) if was == leg => return,
            Some((seed, _)) if seed == run.seed => self.earlier += self.leg_score(),
            _ => self.earlier = 0,
        }
        self.leg = Some(leg);
        self.banked.clear();
        self.open = None;
        self.banner = None;
        self.seen = 0.;
    }

    /// Count the ships the battle's last tick sank, and end a streak that has gone
    /// quiet. Called each tick she is at sea.
    pub fn tally(&mut self, battle: &Encounter, run: &Campaign) {
        let sunk = (battle.effects().iter())
            .filter(|fx| fx.age == 0.)
            .filter_map(|fx| match fx.kind {
                EffectKind::Wreck(class) => Some(class),
                _ => None,
            });
        self.record(run, battle.at_sea(), sunk);
    }

    /// The ships sunk at this moment of the voyage, in seconds.
    fn record(&mut self, run: &Campaign, now: f32, sunk: impl IntoIterator<Item = EnemyClass>) {
        self.follow(run);
        if now + 0.01 < self.seen {
            // The battle was wound back: what came after that moment never happened.
            self.open = None;
            self.banner = None;
            self.banked.retain(|&(at, _)| at <= now);
        }
        self.seen = now;
        if self.open.as_ref().is_some_and(|o| now - o.last > GAP) {
            self.close(run, now);
        }
        for class in sunk {
            let open = self.open.get_or_insert_with(Open::default);
            open.count += 1;
            open.last = now;
            match open.rows.iter_mut().find(|r| r.class == class) {
                Some(row) => (row.count, row.at) = (row.count + 1, now),
                None => open.rows.push(Row {
                    class,
                    count: 1,
                    at: now,
                }),
            }
        }
    }

    /// End the streak running, scoring it if it was one.
    fn close(&mut self, run: &Campaign, now: f32) {
        let Some(open) = self.open.take() else {
            return;
        };
        if open.count < LEAST {
            return;
        }
        let score = open.score();
        self.banked.push((open.last, score));
        let (leg, total) = (self.leg_score(), self.run_score());
        let (leg_best, run_best) = (self.bests.leg(run.stage), self.bests.run);
        let (new_leg_best, new_run_best) = (leg > leg_best, total > run_best);
        // A test sortie sets no records.
        if !run.is_exercise() && (new_leg_best || new_run_best) {
            if new_leg_best {
                self.bests.legs.insert(key(run.stage), leg);
            }
            self.bests.run = self.bests.run.max(total);
            self.keep();
        }
        self.banner = Some(Banner {
            at: now,
            count: open.count,
            score,
            leg,
            leg_best: leg_best.max(leg),
            run: total,
            run_best: run_best.max(total),
            new_leg_best,
            new_run_best,
        });
    }

    fn keep(&self) {
        if cfg!(test) {
            return;
        }
        let Some(path) = shelf() else {
            return;
        };
        let kept = (path.parent())
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&path, self.bests.code()));
        if let Err(err) = kept {
            warn!(
                "Could not keep the streak bests in {}: {err}",
                path.display()
            );
        }
    }
}

#[derive(Component)]
pub struct Board;
#[derive(Component)]
pub struct BoardTitle;
#[derive(Component)]
pub struct BoardBar;
#[derive(Component)]
pub struct RowLine(usize);
#[derive(Component)]
pub struct RowCount(usize);
#[derive(Component)]
pub struct RowName(usize);
#[derive(Component)]
pub struct Herald;
#[derive(Component)]
pub enum HeraldLine {
    Count,
    Score,
    Leg,
    Run,
}

fn line(cmd: &mut Commands, parent: Entity, size: f32, color: Color) -> Entity {
    cmd.spawn((
        Text::new(""),
        TextFont::from_font_size(size),
        TextColor(color),
        TextLayout::justify(Justify::Center),
        ChildOf(parent),
    ))
    .id()
}

/// The board and the banner, in the column under the sector clock.
pub fn spawn(cmd: &mut Commands, header: Entity) {
    let board = cmd
        .spawn((
            Board,
            Node {
                width: px(BOARD_WIDTH),
                margin: UiRect::top(px(5)),
                padding: UiRect::new(px(10), px(10), px(4), px(6)),
                flex_direction: FlexDirection::Column,
                border: UiRect::top(px(2)),
                display: Display::None,
                ..default()
            },
            BackgroundColor(plate()),
            BorderColor::all(coral()),
            ChildOf(header),
        ))
        .id();
    let title = line(cmd, board, 13., coral());
    cmd.entity(title).insert(BoardTitle);
    let track = cmd
        .spawn((
            Node {
                width: percent(100),
                height: px(2),
                margin: UiRect::vertical(px(3)),
                ..default()
            },
            BackgroundColor(Color::srgb_u8(52, 76, 80)),
            ChildOf(board),
        ))
        .id();
    cmd.spawn((
        BoardBar,
        Node {
            height: percent(100),
            ..default()
        },
        BackgroundColor(coral()),
        ChildOf(track),
    ));
    for i in 0..ROWS {
        let row = cmd
            .spawn((
                RowLine(i),
                Node {
                    align_items: AlignItems::Center,
                    column_gap: px(8),
                    height: px(22),
                    display: Display::None,
                    ..default()
                },
                ChildOf(board),
            ))
            .id();
        cmd.spawn((
            RowCount(i),
            Node {
                width: px(38),
                justify_content: JustifyContent::End,
                ..default()
            },
            Text::new(""),
            TextFont::from_font_size(17.),
            TextColor(chalk()),
            TextLayout::justify(Justify::Right),
            TextShadow {
                offset: Vec2::new(1., 0.),
                color: Color::NONE,
            },
            UiTransform::default(),
            ChildOf(row),
        ));
        cmd.spawn((
            RowName(i),
            Text::new(""),
            TextFont::from_font_size(14.),
            TextColor(chalk()),
            ChildOf(row),
        ));
    }
    let herald = cmd
        .spawn((
            Herald,
            Node {
                margin: UiRect::top(px(5)),
                padding: UiRect::axes(px(18), px(6)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                border: UiRect::top(px(2)),
                display: Display::None,
                ..default()
            },
            BackgroundColor(plate()),
            BorderColor::all(brass()),
            UiTransform::default(),
            ChildOf(header),
        ))
        .id();
    for (part, size, color) in [
        (HeraldLine::Count, 30., brass()),
        (HeraldLine::Score, 20., sea_glass()),
        (HeraldLine::Leg, 12., dim()),
        (HeraldLine::Run, 12., dim()),
    ] {
        let id = line(cmd, herald, size, color);
        cmd.entity(id).insert(part);
    }
}

/// Bank a streak running when the leg ends, and keep the board and banner.
#[allow(clippy::type_complexity)]
pub fn update(
    mut streak: ResMut<Streak>,
    run: Res<Campaign>,
    battle: Res<Encounter>,
    mut board: Query<&mut Node, (With<Board>, Without<RowLine>, Without<Herald>)>,
    mut title: Query<&mut Text, (With<BoardTitle>, Without<RowCount>, Without<RowName>)>,
    mut bar: Query<
        &mut Node,
        (
            With<BoardBar>,
            Without<Board>,
            Without<RowLine>,
            Without<Herald>,
        ),
    >,
    mut lines: Query<(&RowLine, &mut Node), (Without<Board>, Without<Herald>)>,
    mut counts: Query<
        (
            &RowCount,
            &mut Text,
            &mut TextColor,
            &mut TextShadow,
            &mut UiTransform,
        ),
        Without<RowName>,
    >,
    mut names: Query<(&RowName, &mut Text), (Without<RowCount>, Without<BoardTitle>)>,
    mut herald: Query<
        (
            &mut Node,
            &mut UiTransform,
            &mut BackgroundColor,
            &mut BorderColor,
        ),
        (
            With<Herald>,
            Without<Board>,
            Without<RowLine>,
            Without<RowCount>,
        ),
    >,
    mut parts: Query<
        (&HeraldLine, &mut Text, &mut TextColor),
        (Without<RowCount>, Without<RowName>, Without<BoardTitle>),
    >,
) {
    let screen = run.screen();
    // The leg is over: a streak still running when it ends is scored as it stands.
    if matches!(
        screen,
        Screen::Secured
            | Screen::Refit
            | Screen::Drydock(_)
            | Screen::Chart
            | Screen::Intercept(_)
            | Screen::Won(_)
            | Screen::Lost
    ) && streak.open.is_some()
    {
        let now = battle.at_sea();
        streak.close(&run, now);
    }
    if screen != Screen::Sailing {
        return;
    }
    let now = battle.at_sea();
    let shown = streak.open.as_ref().filter(|o| o.count >= LEAST);
    for mut node in &mut board {
        let display = if shown.is_some() {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
    }
    if let Some(open) = shown {
        for mut text in &mut title {
            let words = format!("STREAK  {}    {}", open.count, figure(open.score()));
            if text.0 != words {
                text.0 = words;
            }
        }
        for mut node in &mut bar {
            node.width = percent(100. * (1. - (now - open.last) / GAP).clamp(0., 1.));
        }
        for (row, mut node) in &mut lines {
            let display = if row.0 < open.rows.len() {
                Display::Flex
            } else {
                Display::None
            };
            if node.display != display {
                node.display = display;
            }
        }
        for (row, mut text, mut ink, mut shadow, mut pose) in &mut counts {
            let Some(r) = open.rows.get(row.0) else {
                continue;
            };
            let words = format!("+{}", r.count);
            if text.0 != words {
                text.0 = words;
            }
            // The count just added to springs up bigger and bolder, a second stroke
            // beside the first thickening it, and settles back.
            let fresh = (1. - (now - r.at) / PULSE).clamp(0., 1.).powf(1.5);
            let scale = Vec2::splat(1. + SWELL * fresh);
            if pose.scale != scale {
                pose.scale = scale;
            }
            ink.set_if_neq(TextColor(chalk().mix(&brass(), fresh)));
            shadow.color = brass().with_alpha(fresh);
        }
        for (row, mut text) in &mut names {
            let Some(r) = open.rows.get(row.0) else {
                continue;
            };
            if text.0 != name(r.class) {
                text.0 = name(r.class).into();
            }
        }
    }
    // The banner for a streak just ended, unless another is running.
    let banner = (streak.banner.clone())
        .filter(|b| now - b.at < BANNER && now >= b.at)
        .filter(|_| shown.is_none());
    for (mut node, mut pose, mut back, mut edge) in &mut herald {
        let Some(b) = &banner else {
            if node.display != Display::None {
                node.display = Display::None;
            }
            continue;
        };
        node.display = Display::Flex;
        let t = now - b.at;
        let pop = 1. + 0.25 * (-7. * t).exp() * (14. * t).cos().max(0.);
        pose.scale = Vec2::splat(pop);
        let alpha = ((BANNER - t) / FADE).clamp(0., 1.);
        back.set_if_neq(BackgroundColor(plate().with_alpha(plate().alpha() * alpha)));
        *edge = BorderColor::all(brass().with_alpha(alpha));
    }
    let Some(b) = banner else {
        return;
    };
    let alpha = ((BANNER - (now - b.at)) / FADE).clamp(0., 1.);
    let sea = run.stage.mission().name.to_uppercase();
    for (part, mut text, mut ink) in &mut parts {
        let (words, color) = match part {
            HeraldLine::Count => (format!("STREAK  x{}", b.count), brass()),
            HeraldLine::Score => (format!("+{}", figure(b.score)), sea_glass()),
            HeraldLine::Leg if b.new_leg_best && !run.is_exercise() => {
                (format!("{sea}  {}    NEW BEST", figure(b.leg)), brass())
            }
            HeraldLine::Leg => (
                format!("{sea}  {}    BEST {}", figure(b.leg), figure(b.leg_best)),
                dim(),
            ),
            HeraldLine::Run if b.new_run_best && !run.is_exercise() => {
                (format!("RUN  {}    NEW BEST", figure(b.run)), brass())
            }
            HeraldLine::Run => (
                format!("RUN  {}    BEST {}", figure(b.run), figure(b.run_best)),
                dim(),
            ),
        };
        if text.0 != words {
            text.0 = words;
        }
        ink.set_if_neq(TextColor(color.with_alpha(alpha)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn figures_are_grouped_in_thousands() {
        assert_eq!(figure(0), "0");
        assert_eq!(figure(950), "950");
        assert_eq!(figure(1000), "1,000");
        assert_eq!(figure(12400), "12,400");
        assert_eq!(figure(1234567), "1,234,567");
    }

    #[test]
    fn a_streak_scores_its_ships_times_its_length() {
        let open = Open {
            rows: vec![
                Row {
                    class: EnemyClass::Cruiser,
                    count: 1,
                    at: 0.,
                },
                Row {
                    class: EnemyClass::Destroyer,
                    count: 2,
                    at: 0.,
                },
            ],
            count: 3,
            last: 0.,
        };
        assert_eq!(open.score(), (500 + 2 * 250) * 3);
    }

    #[test]
    fn ships_sunk_close_together_make_a_streak() {
        let mut run = Campaign::default();
        run.seed = 1;
        let mut streak = Streak::default();
        let at = |s: &mut Streak, run: &Campaign, t: f32, sunk: &[EnemyClass]| {
            s.record(run, t, sunk.iter().copied())
        };
        // One ship alone is no streak and scores nothing.
        at(&mut streak, &run, 1., &[EnemyClass::Destroyer]);
        at(&mut streak, &run, 12., &[]);
        assert!(streak.open.is_none() && streak.banner.is_none());
        assert_eq!(streak.leg_score(), 0);
        // Three, each within the gap of the last, are one streak.
        at(&mut streak, &run, 20., &[EnemyClass::Cruiser]);
        at(&mut streak, &run, 29., &[EnemyClass::Destroyer]);
        at(&mut streak, &run, 38., &[EnemyClass::Destroyer]);
        let open = streak.open.as_ref().unwrap();
        assert_eq!(open.count, 3);
        assert_eq!(open.rows.len(), 2);
        at(&mut streak, &run, 38. + GAP + 0.1, &[]);
        let score = (500 + 2 * 250) * 3;
        assert_eq!(streak.leg_score(), score);
        assert_eq!(streak.banner.as_ref().unwrap().count, 3);
        // Wound back to before it ended, the battle takes the streak back.
        at(&mut streak, &run, 30., &[]);
        assert_eq!(streak.leg_score(), 0);
        // The next sea keeps the run's score and starts the leg's afresh.
        at(&mut streak, &run, 31., &[EnemyClass::Patrol]);
        at(&mut streak, &run, 32., &[EnemyClass::Patrol]);
        at(&mut streak, &run, 50., &[]);
        assert_eq!(streak.leg_score(), 400);
        run.stage = Stage::AukBay;
        at(&mut streak, &run, 0., &[]);
        assert_eq!((streak.leg_score(), streak.run_score()), (0, 400));
        // A new run starts from nothing.
        run.seed = 2;
        at(&mut streak, &run, 0., &[]);
        assert_eq!(streak.run_score(), 0);
    }

    #[test]
    fn bests_round_trip() {
        let mut bests = Bests {
            run: 45000,
            ..default()
        };
        bests.legs.insert(key(Stage::ShingleRoad), 12000);
        let back = Bests::parse(&bests.code());
        assert_eq!(back.run, 45000);
        assert_eq!(back.leg(Stage::ShingleRoad), 12000);
        assert_eq!(back.leg(Stage::AukBay), 0);
    }
}
