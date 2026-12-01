pub(crate) mod career;
pub(crate) mod customise;
pub(crate) mod departure;
pub(crate) mod exercise;
pub(crate) mod feedback;
pub(crate) mod options;
pub(crate) mod passage_chart;
pub(crate) mod settings;
mod ship_sheet;
mod title;
pub(crate) mod wardroom;
use crate::state::{Campaign, Encounter, PlayerHelm, Screen, TrialCourse};
use bevy::{prelude::*, ui::RelativeCursorPosition};
use shipvivor_campaign::{
    Card, Fittings, Grade, LegEnd, MAX_STARS, PATROLS, Perk, ROUNDS, Stage, anchorages,
};

const KNOTS_PER_MPS: f32 = 1.94384;
const CHART_TABLE_WIDTH: f32 = 964.;
/// The after-action report of a career run: three officer cards abreast across it.
const REPORT_WIDTH: f32 = 1000.;
/// Logical pixels the tallest chart table stands, the yard's with its three passage
/// cards, with a margin above and below: the table is scaled to fit it in the window.
const CHART_TABLE_HEIGHT: f32 = 840.;

/// Whole compass degrees, 0 to 359.
fn degrees(heading: f32) -> i32 {
    (heading.to_degrees().round() as i32).rem_euclid(360)
}
fn knots(metres_per_second: f32) -> f32 {
    metres_per_second * KNOTS_PER_MPS
}
/// The leg's clock as the instruments read it: the time left to beat, or once it has
/// run out, how far over she is.
pub(crate) fn clock_reading(run: &Campaign) -> String {
    let left = run.remaining();
    let whole = left.abs().ceil() as u32;
    let sign = if run.late() { "+" } else { "" };
    format!("{sign}{:02}:{:02}", whole / 60, whole % 60)
}

/// This release build's number, counted up by `build.rs`. Dev builds have none.
pub(crate) const BUILD: Option<&str> = option_env!("SHIPVIVOR_BUILD");

/// "Build 42", or "Dev build", as the title screen shows it.
pub(crate) fn build_label() -> String {
    BUILD.map_or_else(|| "Dev build".into(), |number| format!("Build {number}"))
}

pub(crate) fn leg_result(reason: LegEnd) -> &'static str {
    match reason {
        LegEnd::RegentSunk => "Iron Regent sunk",
        LegEnd::BasesDestroyed => "Sector cleared",
    }
}

fn ink() -> Color {
    Color::srgb_u8(234, 239, 222)
}
fn pale() -> Color {
    Color::srgb_u8(164, 194, 192)
}
fn brass() -> Color {
    Color::srgb_u8(255, 199, 91)
}
fn navy() -> Color {
    Color::srgba_u8(13, 32, 42, 246)
}
fn trim() -> Color {
    Color::srgb_u8(74, 106, 108)
}
/// The fill of the yard-point meter, set apart from the brass of the level bar.
fn cyan() -> Color {
    Color::srgb_u8(124, 229, 218)
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Component)]
pub(crate) enum Action {
    Start,
    Trial,
    RestartTrial,
    Title,
    Resume,
    /// On the title: sail the saved patrol on from where it was saved.
    ResumeSaved,
    /// On the pause menu: save the patrol and go back to the title.
    SaveToTitle,
    /// Leave the game, saving a patrol under way first.
    Quit,
    Pause,
    ToggleChart,
    Card(Card),
    /// Select a section of the ship in the drydock, counted from the bow.
    Module(usize),
    /// Pick out a refit on the selected section's list with the arrow keys, to read its
    /// figures.
    Preview(usize),
    /// Order a refit on the selected section's list at once, with a click on its tile or
    /// its number key.
    Order(usize),
    /// Order work from the hull panel at once, or a section from the yard's stock dropped
    /// onto the ship.
    Draft(shipvivor_campaign::DockJob),
    /// Take back an order the yard has not yet built.
    Undo(usize),
    /// Order the refit picked out, or with none picked out, build every order.
    Confirm,
    /// Leave the drydock for the chart once every work order is spent.
    Sail,
    Continue,
    Depart(Stage),
    Engage,
    /// Open the customise screen from the title.
    Customise,
    /// On the customise screen: fly a pattern, choose which of its slots to colour,
    /// colour it, or spin the wheel for a pattern and its colours together.
    Pattern(shipvivor_ensign::Pattern),
    Slot(usize),
    Tincture(shipvivor_ensign::Tincture),
    Spin,
    /// Open the options screen from the title.
    Options,
    /// On the options screen: how the ship earns experience.
    Rewards(shipvivor_encounter::Rewards),
    /// On the options screen: whether rounds and runs end by asking for playtest scores.
    Feedback(bool),
    /// In the yard after a round, or on the report at a run's end: give one of the
    /// playtest scores, or take it back with a second click.
    Rate(crate::feedback::Metric, i8),
    /// Open test mode's list of seas, from the title or from test mode's yard.
    TestMode,
    /// On test mode's list of seas: show a round's seas, set the grade they are sailed
    /// at, or open the yard before one.
    TestRound(usize),
    TestGrade(Grade),
    TestSea(Stage),
    /// In test mode's yard: open or close the list of kept ships, keep the ship as she
    /// stands in a slot of it, or rebuild her as the ship kept in one.
    Presets,
    SavePreset(usize),
    LoadPreset(usize),
    /// In test mode's yard: open or close the table of cards, or fit one as a level-up
    /// hand would deal it.
    Cards,
    Deal(Card),
    /// Leave a test sortie, won, lost or paused, for its yard, with the ship as she sailed.
    Yard,
    /// On the chart from a yard: set the passage at this place punishing, or back again.
    Punish(usize),
    /// Open the battle's timeline, from the pause menu or the report of her loss, to sail
    /// on from an earlier moment of the leg.
    Rewind,
    /// Open the career page from the title.
    Career,
    CareerRecruits(bool),
    CrewPage(usize),
    /// On the career page: preview the captain at this place in the crew data.
    PickCaptain(usize),
    /// On the career page: raise the career captain's skill at this place a tier.
    Raise(usize),
    /// On the career page: preview this hull.
    Vessel(shipvivor_campaign::StartingHull),
    /// On the career page: lock in the captain and hull picked, and launch the run.
    Launch,
    /// On the report at a career run's end, or the career page: take the card at this
    /// place from the leader hand waiting.
    Recruit(usize),
    /// On the career page: give the officer at this place in the wardroom their post.
    Appoint(usize),
}
#[derive(Component)]
pub struct ScreenRoot;
#[derive(Component)]
pub enum Instrument {
    Navigation,
    Flagship,
    Target,
    Spotting,
    AirRaid,
    Impact,
    Engine,
    Orders,
    Experience,
}

pub fn intent(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    run: Res<Campaign>,
    pointer: Res<crate::dockyard::Pointer>,
    buttons: Query<(&Action, &RelativeCursorPosition), Without<crate::cards::Dealt>>,
) -> Option<Action> {
    if mouse.just_pressed(MouseButton::Left) {
        let hovered: Vec<Action> = buttons
            .iter()
            .filter(|(_, p)| p.cursor_over())
            .map(|(action, ..)| *action)
            .collect();
        // A passage card's punishing switch sits inside the card, and wins the click.
        let switch = hovered.iter().find(|a| matches!(a, Action::Punish(_)));
        if let Some(&action) = switch.or(hovered.first()) {
            return Some(action);
        }
    }
    let key = |k| keys.just_pressed(k);
    let choice = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3]
        .into_iter()
        .position(key);
    match run.screen() {
        Screen::Title if key(KeyCode::Enter) => Some(Action::Career),
        Screen::Title if key(KeyCode::KeyN) => Some(Action::Start),
        Screen::Title if key(KeyCode::KeyT) => Some(Action::Trial),
        Screen::Title if key(KeyCode::KeyC) => Some(Action::Customise),
        Screen::Title if key(KeyCode::KeyO) => Some(Action::Options),
        Screen::Title if key(KeyCode::KeyX) => Some(Action::TestMode),
        Screen::Title if key(KeyCode::KeyR) => Some(Action::ResumeSaved),
        Screen::Title if key(KeyCode::KeyQ) => Some(Action::Quit),
        Screen::Career if key(KeyCode::Escape) => Some(Action::Title),
        Screen::Career if key(KeyCode::Enter) => Some(Action::Launch),
        Screen::Career if key(KeyCode::KeyA) => {
            Some(Action::Vessel(shipvivor_campaign::StartingHull::LightCruiser))
        }
        Screen::Career if key(KeyCode::KeyS) => {
            Some(Action::Vessel(shipvivor_campaign::StartingHull::HeavyDestroyer))
        }
        Screen::Career => [KeyCode::KeyQ, KeyCode::KeyW, KeyCode::KeyE]
            .into_iter()
            .position(key)
            .map(Action::Raise)
            .or_else(|| {
                [
                    KeyCode::Digit1,
                    KeyCode::Digit2,
                    KeyCode::Digit3,
                    KeyCode::Digit4,
                    KeyCode::Digit5,
                    KeyCode::Digit6,
                ]
                .into_iter()
                .position(key)
                .map(Action::PickCaptain)
            }),
        Screen::Exercise if key(KeyCode::Escape) => Some(Action::Title),
        Screen::Exercise if key(KeyCode::KeyG) => Some(Action::TestGrade(match run.bench.1 {
            Grade::Moderate => Grade::Tough,
            Grade::Tough => Grade::Moderate,
        })),
        Screen::Exercise => [
            KeyCode::Digit1,
            KeyCode::Digit2,
            KeyCode::Digit3,
            KeyCode::Digit4,
            KeyCode::Digit5,
            KeyCode::Digit6,
            KeyCode::Digit7,
        ]
        .into_iter()
        .position(key)
        .map(|i| Action::TestRound(i + 1)),
        Screen::Options if key(KeyCode::Escape) || key(KeyCode::Enter) => Some(Action::Title),
        Screen::Options => [
            KeyCode::Digit1,
            KeyCode::Digit2,
            KeyCode::Digit3,
            KeyCode::Digit4,
        ]
        .into_iter()
        .position(key)
        .and_then(options::keyed),
        Screen::Departure if key(KeyCode::Escape) => Some(Action::Title),
        Screen::Departure => {
            choice.and_then(|i| anchorages(run.seed).get(i).copied().map(Action::Depart))
        }
        Screen::Customise if key(KeyCode::Escape) || key(KeyCode::Enter) => Some(Action::Title),
        Screen::Customise if key(KeyCode::KeyR) => Some(Action::Spin),
        Screen::Customise => [
            KeyCode::Digit1,
            KeyCode::Digit2,
            KeyCode::Digit3,
            KeyCode::Digit4,
            KeyCode::Digit5,
            KeyCode::Digit6,
        ]
        .into_iter()
        .position(key)
        .map(Action::Slot),
        Screen::Trial if key(KeyCode::KeyR) => Some(Action::RestartTrial),
        Screen::Trial | Screen::Won(_) | Screen::Lost if key(KeyCode::Escape) => {
            Some(Action::Title)
        }
        Screen::Secured if key(KeyCode::Enter) => Some(Action::Continue),
        Screen::Sailing if key(KeyCode::Escape) => Some(Action::Pause),
        Screen::Sailing | Screen::PassageMap if key(KeyCode::Tab) => Some(Action::ToggleChart),
        Screen::PassageMap
            if key(KeyCode::Escape) && run.chart_roll.is_some_and(|roll| roll.opening) =>
        {
            Some(Action::ToggleChart)
        }
        Screen::Paused if key(KeyCode::Escape) || key(KeyCode::Enter) => Some(Action::Resume),
        Screen::Paused if key(KeyCode::KeyM) && run.is_exercise() => Some(Action::Title),
        Screen::Paused if key(KeyCode::KeyM) => Some(Action::SaveToTitle),
        Screen::Paused if key(KeyCode::KeyQ) => Some(Action::Quit),
        Screen::Paused if key(KeyCode::KeyY) && run.is_exercise() => Some(Action::Yard),
        Screen::Paused | Screen::Lost if key(KeyCode::KeyR) => Some(Action::Rewind),
        Screen::Drydock(_) => {
            // The ship is the menu: a click on her selects the section under the cursor.
            let count = run.dock_jobs().len();
            let step = |forward: bool| {
                (count > 0).then(|| {
                    Action::Preview(match (run.dock_option, forward) {
                        (None, true) => 0,
                        (None, false) => count - 1,
                        (Some(i), true) => (i + 1) % count,
                        (Some(i), false) => (i + count - 1) % count,
                    })
                })
            };
            if let Some((at, module)) = pointer.dropped {
                // A section from the yard's stock let go over a seam is tried there.
                Some(Action::Draft(shipvivor_campaign::DockJob::Insert {
                    at,
                    module,
                }))
            } else if pointer.carrying.is_some() {
                None
            } else if mouse.just_pressed(MouseButton::Left) && !pointer.over_panel {
                pointer.hovered.map(Action::Module)
            } else if key(KeyCode::Enter) {
                // Enter orders the refit picked out, and one the yard cannot make stays
                // picked out, its figures saying why: it never sails her by mistake. With
                // nothing picked out it does what the big button does: locks in the
                // orders, then sails.
                Some(if run.dock_job().is_some() {
                    Action::Confirm
                } else {
                    Action::Sail
                })
            } else if key(KeyCode::Backspace) {
                // The last order made is taken back.
                run.plan()
                    .and_then(|plan| plan.orders().len().checked_sub(1))
                    .map(Action::Undo)
            } else if key(KeyCode::Escape) && run.presets_open {
                Some(Action::Presets)
            } else if key(KeyCode::Escape) && run.cards_open {
                Some(Action::Cards)
            } else if key(KeyCode::Escape) {
                Some(Action::Module(run.dock_module))
            } else if key(KeyCode::KeyM) && run.is_exercise() {
                Some(Action::TestMode)
            } else if key(KeyCode::KeyP) && run.is_exercise() {
                Some(Action::Presets)
            } else if key(KeyCode::KeyK) && run.is_exercise() {
                Some(Action::Cards)
            } else if key(KeyCode::BracketLeft) {
                Some(Action::Module(run.dock_module.saturating_sub(1)))
            } else if key(KeyCode::BracketRight) {
                Some(Action::Module(run.dock_module + 1))
            } else if key(KeyCode::ArrowLeft) || key(KeyCode::ArrowUp) {
                step(false)
            } else if key(KeyCode::ArrowRight) || key(KeyCode::ArrowDown) {
                step(true)
            } else {
                [
                    KeyCode::Digit1,
                    KeyCode::Digit2,
                    KeyCode::Digit3,
                    KeyCode::Digit4,
                    KeyCode::Digit5,
                    KeyCode::Digit6,
                    KeyCode::Digit7,
                    KeyCode::Digit8,
                    KeyCode::Digit9,
                ]
                .into_iter()
                .position(key)
                .map(Action::Order)
            }
        }
        Screen::Refit => choice.and_then(|i| run.offers().get(i).copied().map(Action::Card)),
        Screen::Intercept(_) if key(KeyCode::Enter) => Some(Action::Engage),
        // Shift and a passage's number set it punishing; the number alone sails it.
        Screen::Chart if keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]) => {
            choice.map(Action::Punish)
        }
        Screen::Chart => choice.and_then(|i| Some(Action::Depart(run.exits()?[i].stage))),
        // A leader hand waiting beside the report: its cards by number.
        Screen::Won(_) | Screen::Lost if choice.is_some() => choice.map(Action::Recruit),
        Screen::Won(_) | Screen::Lost if key(KeyCode::Enter) && run.is_exercise() => {
            Some(Action::Yard)
        }
        Screen::Won(_) | Screen::Lost if key(KeyCode::Enter) => Some(Action::Start),
        _ => None,
    }
}
fn shows_chart_table(screen: Screen) -> bool {
    matches!(screen, Screen::Chart | Screen::Intercept(_))
}

pub fn scale(window: Single<&Window>, run: Res<Campaign>, mut scale: ResMut<UiScale>) {
    // Minimised, or closing, Windows gives the window no size at all: a scale of zero
    // would wreck the layout it comes back to.
    if window.width() < 1. || window.height() < 1. {
        return;
    }
    let screen = run.screen();
    let bridge_scale = (window.width() / 1000.)
        .min(window.height() / 650.)
        .clamp(0.45, 1.);
    let size = if screen == Screen::PassageMap {
        passage_chart::reading_scale(window.size())
    } else if screen == Screen::Options {
        // Fit all settings above the panel's eight-percent bottom margin, with the
        // same clearance at the top on shorter windows.
        bridge_scale.min(window.height() * 0.84 / options::PAGE_HEIGHT)
    } else if matches!(screen, Screen::Drydock(_)) {
        // The yard's panels grow on a large screen, so its controls stay easy to hit.
        (window.width() / 2000.)
            .min(window.height() / 1150.)
            .max(bridge_scale)
            .min(1.6)
    } else if screen == Screen::Refit {
        (window.width() / 1070.)
            .min(window.height() / 746.)
            .clamp(0.1, 1.75)
    } else if screen == Screen::Exercise {
        // Test mode's list of seas stands twelve to a round at its tallest: it shrinks
        // to fit a small window whole and grows on a large one, as the yard does.
        (window.width() / 1400.)
            .min(window.height() / 800.)
            .clamp(0.45, 1.6)
    } else if screen == Screen::Career {
        (window.width() / 1920.).min(window.height() / 1050.).max(0.1)
    } else if screen == Screen::Departure {
        // The three strips of the first patrol stand whole in the window, and grow with
        // a large one.
        (window.width() * 0.96 / departure::PAGE_WIDTH)
            .min(window.height() * 0.96 / departure::PAGE_HEIGHT)
            .clamp(0.45, 2.4)
    } else if screen == Screen::Paused {
        // The ship sheet and the sea chart stand whole in the window, and grow with a
        // large one.
        (window.width() * 0.94 / PAUSE_WIDTH)
            .min(window.height() * 0.96 / PAUSE_HEIGHT)
            .clamp(0.4, 2.)
    } else if shows_chart_table(screen) {
        // Leave the table its usual side margins, and the yard's three passage cards
        // room to stand whole: no larger than the window's height allows, even where
        // that is smaller than the bridge's lettering.
        let tall = window.height() / CHART_TABLE_HEIGHT;
        (window.width() * 0.92 / CHART_TABLE_WIDTH)
            .min(tall)
            .max(bridge_scale.min(tall))
    } else {
        bridge_scale
    };
    if scale.0 != size {
        scale.0 = size;
    }
}
fn column(gap: f32) -> Node {
    Node {
        flex_direction: FlexDirection::Column,
        row_gap: px(gap),
        ..default()
    }
}
fn text(
    cmd: &mut Commands,
    parent: Entity,
    s: impl Into<String>,
    size: f32,
    color: Color,
) -> Entity {
    cmd.spawn((
        Text::new(s.into()),
        TextFont::from_font_size(size),
        TextColor(color),
        ChildOf(parent),
    ))
    .id()
}
fn action(
    cmd: &mut Commands,
    parent: Entity,
    opt: Option<Action>,
    title: &str,
    detail: &str,
    card: bool,
) -> Entity {
    let node = cmd
        .spawn((
            Node {
                padding: UiRect::axes(px(16), px(12)),
                border: UiRect::left(px(3)),
                flex_basis: if card { px(0) } else { auto() },
                flex_grow: if card { 1. } else { 0. },
                min_width: px(0),
                min_height: if card { px(146) } else { auto() },
                ..column(7.)
            },
            BackgroundColor(if opt.is_some() {
                button_color(false)
            } else {
                Color::srgb_u8(29, 45, 51)
            }),
            BorderColor::all(if opt.is_some() { brass() } else { trim() }),
            ChildOf(parent),
        ))
        .id();
    if let Some(a) = opt {
        cmd.entity(node)
            .insert((a, RelativeCursorPosition::default()));
    }
    text(
        cmd,
        node,
        title,
        if card { 20. } else { 18. },
        if opt.is_some() { ink() } else { pale() },
    );
    if !detail.is_empty() {
        text(cmd, node, detail, 14., pale());
    }
    node
}
/// How hard a passage looks for her, in a line a narrow card holds: "Fair for your
/// ship", or for a hard one what would help her most, "Hard: needs penetration, armor",
/// with the second need only when it fits.
pub(crate) fn verdict(outlook: &shipvivor_sim::Outlook) -> String {
    let rating = outlook.rating.name();
    let mut needs = outlook.needs.iter().map(|need| need.name());
    let Some(first) = needs.next() else {
        return format!("{rating} for your ship");
    };
    let one = format!("{rating}: needs {first}");
    match needs.next() {
        Some(second) if one.len() + second.len() + 2 <= CARD_LINE => format!("{one}, {second}"),
        _ => one,
    }
}
/// Characters a passage card holds on one line of its detail: its column is what the
/// chart table leaves beside the plate, the same at any scale.
pub(crate) const CARD_LINE: usize = 38;
/// The verdict's ink on a card, from an easy passage to a deadly one.
fn verdict_ink(rating: shipvivor_sim::Rating) -> Color {
    [
        Color::srgb_u8(126, 204, 146),
        Color::srgb_u8(226, 196, 112),
        Color::srgb_u8(240, 146, 84),
        Color::srgb_u8(246, 104, 100),
    ][rating.level() - 1]
}
/// The ships a flagship sails with, counted class by class in the order they sail:
/// "2 battleships and a cruiser". `None` for a flagship that sails alone.
pub(crate) fn escorted(escort: &[shipvivor_encounter::EnemyClass]) -> Option<String> {
    let mut counts: Vec<(shipvivor_encounter::EnemyClass, usize)> = Vec::new();
    for &class in escort {
        match counts.iter_mut().find(|(c, _)| *c == class) {
            Some((_, n)) => *n += 1,
            None => counts.push((class, 1)),
        }
    }
    let parts: Vec<String> = (counts.into_iter())
        .map(|(class, n)| {
            let name = crate::mission_hud::ship_class(class).to_lowercase();
            if n == 1 {
                format!("a {name}")
            } else {
                format!("{n} {name}s")
            }
        })
        .collect();
    match parts.as_slice() {
        [] => None,
        [one] => Some(one.clone()),
        [rest @ .., last] => Some(format!("{} and {last}", rest.join(", "))),
    }
}
fn button_color(hover: bool) -> Color {
    if hover {
        Color::srgb_u8(52, 86, 89)
    } else {
        Color::srgb_u8(30, 61, 68)
    }
}
/// Menu buttons. Fitting cards light themselves.
type Buttons = (
    With<Action>,
    Without<crate::cards::Dealt>,
    Without<crate::dockyard::YardButton>,
    Without<feedback::Tile>,
    Without<career::CareerHint>,
);

pub fn hover(
    run: Res<Campaign>,
    mut buttons: Query<
        (
            &Action,
            &RelativeCursorPosition,
            &mut BackgroundColor,
            Has<passage_chart::ChartName>,
            Has<title::Plain>,
        ),
        Buttons,
    >,
) {
    // A passage's tab on the chart and its card beside it light together.
    let lit = passage_chart::focus(
        buttons
            .iter()
            .map(|(action, cursor, ..)| (action, cursor)),
    );
    for (action, cursor, mut bg, chart_name, plain) in &mut buttons {
        let over = cursor.cursor_over()
            || matches!(*action, Action::Depart(stage) if lit == Some(stage));
        let desired = if plain {
            title::plain_fill(over)
        } else if matches!(
            run.screen(),
            Screen::Title
                | Screen::Customise
                | Screen::Options
                | Screen::Exercise
                | Screen::Career
        ) {
            title::fill(*action, over)
        } else if let Action::Punish(lane) = *action {
            punish_color(run.punishing_offers()[lane], over)
        } else if chart_name {
            if over {
                brass()
            } else {
                passage_chart::PAPER.with_alpha(0.92)
            }
        } else {
            button_color(over)
        };
        if bg.0 != desired {
            bg.0 = desired;
        }
    }
}
/// A passage card's punishing switch: deep red while it is set, the card's own blue-green
/// while it is not.
fn punish_color(on: bool, hover: bool) -> Color {
    match (on, hover) {
        (true, false) => Color::srgb_u8(122, 28, 34),
        (true, true) => Color::srgb_u8(158, 40, 46),
        (false, false) => Color::srgb_u8(24, 50, 56),
        (false, true) => Color::srgb_u8(44, 74, 78),
    }
}
/// The switch inside passage card `lane` that sets it punishing, or back again.
fn punish_switch(cmd: &mut Commands, card: Entity, lane: usize, on: bool) {
    let switch = cmd
        .spawn((
            Action::Punish(lane),
            RelativeCursorPosition::default(),
            Node {
                padding: UiRect::axes(px(8), px(4)),
                border: UiRect::all(px(1)),
                align_self: AlignSelf::FlexStart,
                ..default()
            },
            BackgroundColor(punish_color(on, false)),
            BorderColor::all(if on { brass() } else { trim() }),
            ChildOf(card),
        ))
        .id();
    let label = if on {
        format!(
            "PUNISHING: 2x ships, +{} to survive  [Shift+{}]",
            shipvivor_campaign::SURVIVAL_POINTS,
            lane + 1
        )
    } else {
        format!("Sail punishing: 2x ships  [Shift+{}]", lane + 1)
    };
    text(cmd, switch, label, 13., if on { ink() } else { pale() });
}
fn menu_panel(cmd: &mut Commands, root: Entity, width: f32) -> Entity {
    cmd.spawn((
        Node {
            width: px(width),
            max_width: percent(92),
            padding: UiRect::all(px(26)),
            border: UiRect::top(px(3)),
            ..column(12.)
        },
        BorderColor::all(brass()),
        BackgroundColor(navy()),
        ChildOf(root),
    ))
    .id()
}
// Everything a menu screen is built from. The HUD updates its own text every frame.
type ScreenKey = (
    Screen,
    Stage,
    Fittings,
    u16,
    Option<usize>,
    usize,
    (u32, bool),
    // Test mode: the round and grade its list of seas shows, and a sortie reported.
    (usize, Grade, bool),
    // The passages on the chart set punishing.
    [bool; shipvivor_campaign::OFFERED],
    // Test mode's yard: its list of kept ships open, ships kept, and its cards open.
    (bool, u32, bool),
);

pub fn rebuild_screen(
    art: Res<crate::insignia::Insignia>,
    captain: Res<crate::captain::CaptainArt>,
    chart: Res<crate::minimap::ChartImage>,
    plans: (Local<crate::gunnery::DeckPlan>, ResMut<Assets<Image>>),
    mut frames: ResMut<Assets<crate::cards::Frame>>,
    mut cmd: Commands,
    patrol: (Res<Campaign>, Res<Encounter>, Res<crate::streak::Streak>),
    old: Query<Entity, With<ScreenRoot>>,
    mut last: Local<Option<ScreenKey>>,
    ask: (
        Res<crate::options::GameOptions>,
        Option<Res<crate::telemetry::Logbook>>,
    ),
    (timeline, crew, shelf): (
        Res<crate::rewind::Timeline>,
        Option<Res<crate::crew_book::CrewBook>>,
        Option<Res<crate::save::Shelf>>,
    ),
) {
    let (run, battle, streak) = patrol;
    // A test sortie is no round of a run: nothing is asked of it.
    let ask = feedback::asking(&ask.0, ask.1.as_deref()) && !run.is_exercise();
    let key = (
        run.screen(),
        run.stage,
        run.fittings,
        run.fittings_remaining(),
        run.dock_option,
        run.dock_module,
        (run.dock_revision, run.dock_receipt.is_some()),
        (run.bench.0, run.bench.1, run.debrief.is_some()),
        run.punishing_offers(),
        (run.presets_open, run.presets_saved, run.cards_open),
    );
    if *last == Some(key) {
        return;
    }
    *last = Some(key);
    for e in &old {
        cmd.entity(e).despawn();
    }
    let sailing = matches!(run.screen(), Screen::Sailing | Screen::Trial);
    let root = cmd
        .spawn((
            ScreenRoot,
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                top: px(0),
                width: percent(100),
                height: percent(100),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..column(0.)
            },
        ))
        .id();
    if let Some(roll) = run
        .chart_roll
        .filter(|_| run.screen() == Screen::PassageMap)
    {
        passage_chart::unfurl(&mut cmd, root, &run, &art, roll);
        return;
    }
    if sailing {
        let (mut plan, mut images) = plans;
        let deck = (run.screen() == Screen::Sailing).then(|| plan.image(&run, &mut images));
        hud(
            &mut cmd,
            root,
            &run,
            chart.0.clone(),
            (art.contact.clone(), art.order.clone()),
            deck,
            &captain,
        );
        return;
    }
    if run.screen() == Screen::Refit {
        crate::cards::hand(&mut cmd, root, &run, &art, &mut frames);
        return;
    }
    if run.screen() == Screen::Secured {
        crate::mission_hud::clearance(&mut cmd, root, &battle, &run, &streak);
        return;
    }
    if let Screen::Drydock(reason) = run.screen() {
        crate::dockyard::screen(&mut cmd, root, &run, &battle, &art, reason, ask);
        return;
    }
    if run.screen() == Screen::Title {
        title::show(&mut cmd, root, &art.display_face, shelf.as_deref());
        return;
    }
    if run.screen() == Screen::Customise {
        customise::show(&mut cmd, root, &art);
        return;
    }
    if run.screen() == Screen::Options {
        options::show(&mut cmd, root, &art.display_face);
        return;
    }
    if run.screen() == Screen::Exercise {
        exercise::show(&mut cmd, root, &run, &art.display_face);
        return;
    }
    // The career page draws itself as the career changes: see `career::draw`.
    // The first patrol's strips draw themselves: see `departure::draw`.
    if run.screen() == Screen::Departure {
        cmd.entity(root)
            .insert(BackgroundColor(Color::srgba_u8(6, 18, 26, 145)));
        return;
    }
    if run.screen() == Screen::Career {
        title::backdrop(&mut cmd, root);
        return;
    }
    // The timeline draws its own bar, over the waters of the moment it shows.
    if run.screen() == Screen::Rewind {
        return;
    }
    // On the pause menu and the report of her loss: back along this leg's timeline.
    let rewind = timeline.can_open(&run).then(|| {
        let sunk = (timeline.marks().iter())
            .filter(|m| matches!(m.kind, crate::rewind::MarkKind::Sunk(_)))
            .count();
        format!(
            "Scrub back through this leg, {} so far, and sail on from any moment.",
            match sunk {
                0 => "no ship sunk".to_string(),
                1 => "1 ship sunk".to_string(),
                n => format!("{n} ships sunk"),
            }
        )
    });
    cmd.entity(root)
        .insert(BackgroundColor(Color::srgba_u8(6, 18, 26, 145)));
    let nautical = shows_chart_table(run.screen());
    let paused = run.screen() == Screen::Paused;
    // A career run's report deals officers, and they lie side by side across it.
    let report = matches!(run.screen(), Screen::Won(_) | Screen::Lost);
    let dealing = report && run.captain.is_some() && !run.is_exercise();
    let width = if nautical {
        CHART_TABLE_WIDTH
    } else if paused {
        PAUSE_WIDTH
    } else if dealing {
        REPORT_WIDTH
    } else {
        560.
    };
    let panel = menu_panel(&mut cmd, root, width);
    let panel = if nautical {
        passage_chart::table(&mut cmd, panel, &run, &art)
    } else {
        panel
    };
    match run.screen() {
        Screen::Chart => {
            text(&mut cmd, panel, "Choose your passage", 26., ink());
            // Every passage of a round leads to the same flagship, so the chart leaves
            // it to this heading.
            let flagship = run
                .exits()
                .and_then(|exits| shipvivor_sim::Sector::of(exits[0].stage, exits[0].grade).boss())
                .map_or(String::new(), |class| {
                    format!("\nFlagship: {}", crate::mission_hud::ship_class(class))
                });
            text(
                &mut cmd,
                panel,
                format!(
                    "{}   /   {} / {MAX_STARS} stars\nNext: round {} of {ROUNDS}{flagship}",
                    run.stage.mission().name,
                    run.stars(),
                    run.stage.round() + 1
                ),
                16.,
                brass(),
            );
            for (i, exit) in run.exits().into_iter().flatten().enumerate() {
                let (stage, required) = (exit.stage, exit.stars);
                let open = run.stars() >= required;
                let sector = shipvivor_sim::Sector::sailed(&exit);
                // Six lines a card, so three of them fit the table: what holds the
                // waters, who sails with the flagship, the waters, how hard the passage
                // runs and what it grants, and the spanner count on the chart spelled
                // out: every star at the grade's rate, the same again for beating the
                // clock, and every base, before any cargo. A locked card gives the
                // waters' line to its lock and keeps only the sum. One fact a line, so
                // a narrow card never wraps one phrase into the next.
                let grade = match (exit.perk, exit.under_air_cover(), stage.is_last_patrol()) {
                    (Perk::Repair(hull), ..) => format!("Moderate: repairs {hull} hull"),
                    (_, true, true) => "Tough: fitting, air to Crown Deep".to_string(),
                    (_, true, false) => "Tough: free fitting, air cover".to_string(),
                    _ => format!("{}: a free fitting", exit.grade.name()),
                };
                let fleet = sector.fleet();
                let held = format!("{}: {}", fleet.name(), fleet.report().to_lowercase());
                let escort = match escorted(sector.escort()) {
                    Some(ships) => format!("Escort: {ships}"),
                    None => fleet.suits().to_string(),
                };
                let most = sector.most_points();
                let detail = if open {
                    format!(
                        "{held}\n{escort}\n{}\n{grade}\nUp to {most} points:\n{} a star and the clock, {} a base",
                        sector.note(),
                        exit.star_points(),
                        shipvivor_campaign::YARD_POINTS
                    )
                } else {
                    format!(
                        "Locked - needs {required} stars\n{held}\n{escort}\n{grade}\nUp to {most} points"
                    )
                };
                // How hard it looks for her as she stands goes first, in its own ink.
                let outlook = passage_chart::outlook(&run, &exit);
                let card = action(
                    &mut cmd,
                    panel,
                    open.then_some(Action::Depart(stage)),
                    &format!("[{}]  {}", i + 1, stage.mission().name),
                    "",
                    false,
                );
                let ink = if open {
                    verdict_ink(outlook.rating)
                } else {
                    pale()
                };
                text(&mut cmd, card, verdict(&outlook), 14., ink);
                text(&mut cmd, card, detail, 14., pale());
                // Any passage she can take she may take punishing.
                if open {
                    punish_switch(&mut cmd, card, i, exit.punishing);
                }
            }
        }
        Screen::Intercept(reason) => {
            text(
                &mut cmd,
                panel,
                "FINAL INTERCEPT   /   CROWN DEEP",
                14.,
                brass(),
            );
            text(&mut cmd, panel, "Sink the Iron Regent", 34., ink());
            text(
                &mut cmd,
                panel,
                format!("{}   /   {}", run.stage.mission().name, leg_result(reason)),
                17.,
                pale(),
            );
            text(
                &mut cmd,
                panel,
                "Her screen of cruisers and destroyers meets you first. Break it, and the Regent comes up the deep with her battleships: a 168-metre dreadnought, built up against the guns you bring. Break her gold turrets to expose the hull, and change course when a turret flashes.",
                18.,
                ink(),
            );
            action(
                &mut cmd,
                panel,
                Some(Action::Engage),
                "Intercept     [Enter]",
                "She sails as the yard left her. The crossing mends nothing more.",
                false,
            );
        }
        Screen::Won(_) | Screen::Lost => {
            text(
                &mut cmd,
                panel,
                if run.is_exercise() {
                    "TEST MODE   /   AFTER-ACTION REPORT"
                } else {
                    "BREAKWATER   /   AFTER-ACTION REPORT"
                },
                14.,
                brass(),
            );
            text(
                &mut cmd,
                panel,
                match run.screen() {
                    Screen::Won(_) => "Iron Regent sunk",
                    Screen::Lost if run.ship.afloat() && run.stage == Stage::CrownDeep => {
                        "The Regent escaped"
                    }
                    _ => "Ship lost",
                },
                38.,
                ink(),
            );
            // Stars out of every patrol sailed, the one she ended on included.
            let sailed = run.stage.round().min(PATROLS) as u8;
            let tally = if run.stage.is_opening() || run.is_exercise() {
                format!("{} / {MAX_STARS} stars", run.stars())
            } else {
                format!(
                    "{} / {} run stars   /   round {} of {ROUNDS}",
                    run.previous_stars + run.stars(),
                    sailed * MAX_STARS,
                    run.stage.round()
                )
            };
            text(
                &mut cmd,
                panel,
                format!(
                    "{}   /   {}\n{} raiders sunk   /   {} stores recovered this leg\nRun    Ship hits {}    Sunk {}\n{}",
                    run.stage.mission().name,
                    tally,
                    run.objectives.kills,
                    run.objectives.crates,
                    run.hits,
                    run.sunk,
                    streak.report(&run)
                ),
                17.,
                pale(),
            );
            if run.under_air_cover() {
                text(
                    &mut cmd,
                    panel,
                    "Enemy bombers and strafers fly from hangar A.",
                    15.,
                    brass(),
                );
            }
            // The officers dealt go here, front and centre: see `wardroom::draw_hand`.
            if dealing {
                cmd.spawn((wardroom::HandSlot, column(10.), ChildOf(panel)));
            }
            // The ways on, under the officers: abreast on the wide report, one under
            // another on the narrow one.
            let ways = cmd
                .spawn((
                    Node {
                        flex_direction: if dealing {
                            FlexDirection::Row
                        } else {
                            FlexDirection::Column
                        },
                        column_gap: px(10),
                        row_gap: px(12),
                        margin: UiRect::top(px(4)),
                        ..default()
                    },
                    ChildOf(panel),
                ))
                .id();
            let way = |cmd: &mut Commands, act: Action, title: &str, detail: &str| {
                let button = action(cmd, ways, Some(act), title, detail, false);
                if dealing {
                    // One with a line under its name gets the room to keep it short.
                    let grow = if detail.is_empty() { 1. } else { 2. };
                    cmd.entity(button)
                        .entry::<Node>()
                        .and_modify(move |mut node| {
                            node.flex_grow = grow;
                            node.flex_basis = px(0);
                            node.min_width = px(0);
                        });
                }
            };
            if let Some(detail) = rewind.as_deref().filter(|_| run.screen() == Screen::Lost) {
                way(
                    &mut cmd,
                    Action::Rewind,
                    "Rewind and try again     [R]",
                    detail,
                );
            }
            if run.is_exercise() {
                way(
                    &mut cmd,
                    Action::Yard,
                    "Back to the yard     [Enter]",
                    "She is as she sailed, to refit and sail again.",
                );
            } else {
                way(&mut cmd, Action::Start, "New run     [Enter]", "");
            }
            way(&mut cmd, Action::Title, "Title menu     [Esc]", "");
            // The playtest's scores stand apart, down in the corner, as in the yard. The
            // report rides between two equal margins, the corner the right one, so it
            // stays centred where there is room and gives way to the card where not.
            cmd.entity(root).entry::<Node>().and_modify(|mut node| {
                node.flex_direction = FlexDirection::Row;
            });
            let margin = |cmd: &mut Commands| {
                cmd.spawn((
                    Node {
                        flex_grow: 1.,
                        flex_basis: px(0),
                        align_self: AlignSelf::Stretch,
                        flex_direction: FlexDirection::Column,
                        justify_content: JustifyContent::FlexEnd,
                        align_items: AlignItems::FlexEnd,
                        padding: UiRect::all(px(18)),
                        ..default()
                    },
                    ChildOf(root),
                ))
                .id()
            };
            let left = margin(&mut cmd);
            cmd.entity(root).insert_children(0, &[left]);
            let corner = margin(&mut cmd);
            if ask {
                feedback::card(&mut cmd, corner, "RATE THE RUN");
            }
        }
        Screen::Paused => {
            let ship = (&*run, &*battle, &*art, &*captain, crew.as_deref());
            pause(&mut cmd, panel, ship, chart.0.clone(), rewind.as_deref());
        }
        _ => {}
    }
}

/// The pause screen: her ship sheet beside the sea she is in, and the ways on along
/// the foot.
fn pause(
    cmd: &mut Commands,
    panel: Entity,
    (run, battle, art, captain, crew): (
        &Campaign,
        &Encounter,
        &crate::insignia::Insignia,
        &crate::captain::CaptainArt,
        Option<&crate::crew_book::CrewBook>,
    ),
    chart: Handle<Image>,
    rewind: Option<&str>,
) {
    let body = cmd
        .spawn((
            Node {
                column_gap: px(PAUSE_GAP),
                align_items: AlignItems::FlexStart,
                ..default()
            },
            ChildOf(panel),
        ))
        .id();
    ship_sheet::show(cmd, body, run, battle, art, captain, crew);
    let sea = sea_chart(cmd, body, run, art, chart);
    settings::show(cmd, sea);
    let ways = cmd
        .spawn((
            Node {
                column_gap: px(10),
                margin: UiRect::top(px(6)),
                ..default()
            },
            ChildOf(panel),
        ))
        .id();
    let way = |cmd: &mut Commands, act: Action, title: &str, detail: &str| {
        let button = action(cmd, ways, Some(act), title, detail, false);
        // One with a line under its name gets the room to keep it short.
        let grow = if detail.is_empty() { 1. } else { 2. };
        cmd.entity(button)
            .entry::<Node>()
            .and_modify(move |mut node| {
                node.flex_grow = grow;
                node.flex_basis = px(0);
                node.min_width = px(0);
            });
    };
    way(cmd, Action::Resume, "Resume patrol   [Esc]", "");
    if let Some(detail) = rewind {
        way(cmd, Action::Rewind, "Rewind   [R]", detail);
    }
    if run.is_exercise() {
        way(cmd, Action::Yard, "Back to the yard   [Y]", "");
        way(cmd, Action::Title, "End run, back to title   [M]", "");
        way(cmd, Action::Quit, "Quit game   [Q]", "");
    } else {
        way(cmd, Action::SaveToTitle, "Save to title   [M]", "");
        way(cmd, Action::Quit, "Save & quit   [Q]", "");
    }
}
/// Where this leg stands in the run, and what the yard after it will offer.
fn pause_note(run: &Campaign) -> String {
    let round = run.stage.round();
    if run.is_exercise() {
        let grade = if run.stage.is_opening() {
            String::new()
        } else {
            format!(", {}", run.grade.name().to_lowercase())
        };
        return format!(
            "Test mode: round {round} of {ROUNDS}{grade}. However the sortie ends, she goes back to her yard as she sailed."
        );
    }
    if run.stage == Stage::CrownDeep {
        return if run.under_air_cover() {
            format!(
                "Round {round} of {ROUNDS}. The air station here launches bombers as well as strafers."
            )
        } else {
            format!("Round {round} of {ROUNDS}. Sink the Iron Regent: there is no going home.")
        };
    }
    let air = if run.under_air_cover() {
        " Strafers fly from the air station here."
    } else {
        ""
    };
    // The passages on from the yard are the yard's chart table's to explain.
    let next = if run.stage.is_last_patrol() {
        " The yard after it sails her on to the Iron Regent at Crown Deep."
    } else {
        ""
    };
    let clock = "Sink every base to finish the patrol. Each base wrecked puts 45 seconds on the clock, and finishing inside it pays a star's worth of yard points.";
    format!("Round {round} of {ROUNDS}.{air} {clock}{next}")
}

/// What the sight reads over part of an airfield: what it is, and how it stands.
fn airfield_reading(
    port: &shipvivor_encounter::Port,
    base: usize,
    part: shipvivor_encounter::AirfieldPart,
) -> String {
    use shipvivor_encounter::AirfieldPart;
    let letter = crate::mission_hud::letter(base);
    let Some(field) = port.airfield() else {
        return format!("Airfield {letter}");
    };
    match part {
        AirfieldPart::Hangar(i) => {
            let condition = if field.hangar_live(i) {
                "Building aircraft"
            } else {
                "Destroyed"
            };
            format!("Hangar {letter}{}  /  {condition}", i + 1)
        }
        AirfieldPart::Tower => match field.tower_raised() {
            None => format!(
                "Control tower {letter}  /  Next wing {:.0} s",
                field.wing_due().max(0.)
            ),
            Some(raised) => format!(
                "Control tower {letter}  /  Down, {:.0}% raised\nWings go up slowly",
                raised * 100.
            ),
        },
        AirfieldPart::Depot => {
            if field.depot_live() {
                format!("Fuel depot {letter}  /  {} trucks", field.trucks().len())
            } else {
                format!("Fuel depot {letter}  /  Burnt out")
            }
        }
        AirfieldPart::Shelter(i) => {
            let inside = field.shelters()[i].plane.map_or("Empty".to_string(), |plane| {
                format!("{:.0}% fuelled", plane.fuel * 100.)
            });
            format!("Aircraft shelter {letter}{}  /  {inside}\nConcrete: no round goes through", i + 1)
        }
        AirfieldPart::Truck(_) => format!("Fuel truck  /  Airfield {letter}"),
        AirfieldPart::Plane(i) => {
            let kind = field.taxiing().get(i).map_or("Aircraft", |taxi| match taxi.kind {
                shipvivor_encounter::PlaneKind::Bomber => "Light bomber",
                shipvivor_encounter::PlaneKind::DiveBomber => "Dive bomber",
                shipvivor_encounter::PlaneKind::Torpedo => "Torpedo plane",
            });
            format!("{kind}  /  On the ground at {letter}")
        }
    }
}

/// The sea she is in, for the pause screen: the bridge's chart, with the leg's orders
/// under it. The run's passages wait for the yard's chart table.
fn sea_chart(
    cmd: &mut Commands,
    parent: Entity,
    run: &Campaign,
    art: &crate::insignia::Insignia,
    chart: Handle<Image>,
) -> Entity {
    let sea = cmd
        .spawn((
            Node {
                width: px(PAUSE_CHART),
                flex_shrink: 0.,
                ..column(8.)
            },
            ChildOf(parent),
        ))
        .id();
    let heading = text(cmd, sea, run.stage.mission().name, 26., ink());
    cmd.entity(heading)
        .insert(TextFont::from_font_size(26.).with_font(art.display_face.clone()));
    if run.stage != Stage::CrownDeep {
        let tally = cmd
            .spawn((
                Node {
                    column_gap: px(3),
                    align_items: AlignItems::Center,
                    ..default()
                },
                ChildOf(sea),
            ))
            .id();
        for i in 0..MAX_STARS {
            let earned = i < run.stars();
            cmd.spawn((
                ImageNode::new(art.star.clone()).with_color(if earned { brass() } else { trim() }),
                Node {
                    width: px(16),
                    height: px(16),
                    ..default()
                },
                ChildOf(tally),
            ));
        }
        let leg = text(
            cmd,
            tally,
            format!("{} / {MAX_STARS} stars this leg", run.stars()),
            14.,
            pale(),
        );
        cmd.entity(leg).insert(Node {
            margin: UiRect::left(px(6)),
            ..default()
        });
    }
    cmd.spawn((
        ImageNode::new(chart),
        crate::minimap::PauseChart,
        Node {
            width: px(PAUSE_CHART),
            height: px(PAUSE_CHART),
            border: UiRect::all(px(1)),
            ..default()
        },
        BorderColor::all(trim()),
        ChildOf(sea),
    ));
    text(
        cmd,
        sea,
        "North up     200 m grid     A B C   Enemy drydocks",
        13.,
        pale(),
    );
    text(cmd, sea, pause_note(run), 14., pale());
    sea
}

/// The sea chart's side on the pause screen, beside the ship sheet.
const PAUSE_CHART: f32 = 400.;
/// Between the ship sheet and the sea chart.
const PAUSE_GAP: f32 = 32.;
/// The pause screen's panel: the ship sheet and the sea chart abreast, with the panel's
/// padding either side.
const PAUSE_WIDTH: f32 = ship_sheet::WIDTH + PAUSE_GAP + PAUSE_CHART + 2. * 26.;
/// Logical pixels the pause screen stands at its tallest, with a margin: it is scaled to
/// stand whole in the window.
const PAUSE_HEIGHT: f32 = 900.;

/// The patrol's instruments. `icons` are the contact mark and the yard's spanner.
fn hud(
    cmd: &mut Commands,
    root: Entity,
    run: &Campaign,
    chart: Handle<Image>,
    (contact_icon, spanner): (Handle<Image>, Handle<Image>),
    deck: Option<Handle<Image>>,
    captain: &crate::captain::CaptainArt,
) {
    if run.screen() == Screen::Sailing {
        crate::mission_hud::spawn(cmd, root, run.stage);
        crate::slip_badges::spawn(cmd, root, spanner.clone());
        crate::flagship_hud::spawn(cmd, root);
        crate::gun_sight::spawn(cmd, root, run);
        crate::fire_control::spawn(cmd, root, contact_icon);
        let panel = cmd
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    right: px(18),
                    top: px(18),
                    padding: UiRect::all(px(8)),
                    border: UiRect::all(px(1)),
                    ..column(4.)
                },
                BorderColor::all(trim()),
                BackgroundColor(navy()),
                ChildOf(root),
            ))
            .id();
        text(cmd, panel, "CHART    NORTH UP", 14., ink());
        cmd.spawn((
            ImageNode::new(chart),
            crate::minimap::ChartFace,
            Node {
                width: px(crate::minimap::SHOWN),
                height: px(crate::minimap::SHOWN),
                ..default()
            },
            ChildOf(panel),
        ));
        text(
            cmd,
            panel,
            "200 m grid     A B C   Enemy drydocks",
            12.,
            pale(),
        );
        let key = cmd
            .spawn((
                Node {
                    column_gap: px(9),
                    ..default()
                },
                ChildOf(panel),
            ))
            .id();
        for (s, c) in [
            ("Cleared", Color::srgb_u8(145, 219, 195)),
            ("Raiders", Color::srgb_u8(255, 124, 102)),
            ("Cargo", Color::srgb_u8(255, 146, 32)),
            ("Stores", brass()),
        ] {
            text(cmd, key, s, 12., c);
        }
        // The readouts come and go as she looks about, so they stand in a block as tall
        // as the most they can print: the panel keeps one height, and the teletype
        // docked under it holds still.
        let readouts = cmd.spawn(ChildOf(panel)).id();
        let mut reserved = 0.;
        let mut readout = |cmd: &mut Commands, size: f32, color: Color, lines: f32| {
            reserved += lines * size * 1.2 + 4.;
            text(cmd, readouts, "", size, color)
        };
        let target = readout(cmd, 13., brass(), 1.);
        cmd.entity(target).insert(Instrument::Target);
        // A drydock's reading runs to four lines.
        let spotted = readout(cmd, 12., ink(), 4.);
        cmd.entity(spotted).insert(Instrument::Spotting);
        if run.under_air_cover() {
            let raid = readout(cmd, 13., brass(), 1.);
            cmd.entity(raid).insert(Instrument::AirRaid);
        }
        if !run.stage.is_opening() {
            let report = readout(cmd, 13., brass(), 3.);
            cmd.entity(report).insert(Instrument::Flagship);
        }
        cmd.entity(readouts).insert(Node {
            height: px(reserved - 4.),
            overflow: Overflow::clip(),
            ..column(4.)
        });
    }
    // Centred by the full-viewport HUD root. The corner panels are absolutely positioned.
    let sight = cmd
        .spawn((
            Node {
                width: px(32),
                height: px(20),
                ..default()
            },
            ChildOf(root),
        ))
        .id();
    if run.screen() == Screen::Sailing {
        let report = text(cmd, sight, "", 14., brass());
        cmd.entity(report).insert((
            Instrument::Impact,
            TextLayout::justify(Justify::Center),
            TextShadow::default(),
            Node {
                position_type: PositionType::Absolute,
                top: px(67),
                left: px(-94),
                width: px(220),
                ..default()
            },
        ));
        // Under the call of the last salvo: the tubes are loaded and bear, and the key
        // that lays them.
        let call = cmd
            .spawn((
                TorpedoCall,
                Node {
                    position_type: PositionType::Absolute,
                    top: px(88),
                    left: px(-94),
                    width: px(220),
                    display: Display::None,
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    column_gap: px(7),
                    ..default()
                },
                ChildOf(sight),
            ))
            .id();
        let words = text(cmd, call, "Torpedoes Ready", 14., brass());
        cmd.entity(words).insert(TextShadow::default());
        let (cap, label) = title::keycap(cmd, call, "", brass());
        cmd.entity(cap)
            .insert(BackgroundColor(navy().with_alpha(0.55)));
        cmd.entity(label).insert(TorpedoKey);
    }
    for (x, y, w, h) in [
        (0., 9., 12., 3.),
        (20., 9., 12., 3.),
        (15., 13., 3., 7.),
        (15., 8., 3., 3.),
    ] {
        cmd.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(x),
                top: px(y),
                width: px(w),
                height: px(h),
                border: UiRect::all(px(0.75)),
                ..default()
            },
            BackgroundColor(ink()),
            BorderColor::all(Color::srgb_u8(23, 42, 46)),
            ChildOf(sight),
        ));
    }
    for (inst, title, top, right) in [
        (
            Instrument::Navigation,
            if run.screen() == Screen::Trial {
                "SOUNDING RUN"
            } else {
                run.stage.mission().name
            },
            true,
            false,
        ),
        (Instrument::Engine, "BREAKWATER", false, false),
        (Instrument::Orders, "HELM ORDERS", false, true),
    ] {
        let panel = cmd
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: if right { auto() } else { px(18) },
                    right: if right { px(18) } else { auto() },
                    top: if top { px(18) } else { auto() },
                    bottom: if top { auto() } else { px(18) },
                    padding: UiRect::axes(px(14), px(9)),
                    border: UiRect::left(px(3)),
                    ..column(4.)
                },
                BackgroundColor(navy()),
                BorderColor::all(brass()),
                ChildOf(root),
            ))
            .id();
        let title = if matches!(inst, Instrument::Engine) && run.screen() == Screen::Sailing {
            format!("{title}   /   {:.0} m", run.ship.design().length())
        } else {
            title.to_uppercase()
        };
        let heading = if matches!(inst, Instrument::Engine) {
            let row = cmd
                .spawn((
                    Node {
                        align_items: AlignItems::Center,
                        column_gap: px(10),
                        ..default()
                    },
                    ChildOf(panel),
                ))
                .id();
            crate::captain::portrait(cmd, row, captain);
            cmd.spawn((column(3.), ChildOf(row))).id()
        } else {
            panel
        };
        text(cmd, heading, title, 16., brass());
        let e = text(cmd, heading, "", 14., ink());
        if matches!(inst, Instrument::Navigation)
            && run.screen() == Screen::Sailing
            && run.stage != Stage::CrownDeep
        {
            text(
                cmd,
                panel,
                format!(
                    "Each star   {} yard points\nEach base   {} yard point, +{:.0} s\nInside the clock   {} yard points",
                    run.star_points(),
                    shipvivor_campaign::YARD_POINTS,
                    shipvivor_campaign::BASE_TIME,
                    run.star_points()
                ),
                12.,
                pale(),
            );
        }
        if matches!(inst, Instrument::Engine) {
            if let Some(deck) = &deck {
                crate::gunnery::spawn(cmd, panel, deck.clone(), run);
                crate::damage_control::spawn(cmd, panel, run);
            }
            let row = cmd
                .spawn((
                    Node {
                        column_gap: px(3),
                        ..default()
                    },
                    ChildOf(panel),
                ))
                .id();
            for notch in -3_i8..=4 {
                let cell = cmd
                    .spawn((
                        Notch(notch),
                        Node {
                            width: px(31),
                            height: px(20),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        BackgroundColor(trim()),
                        ChildOf(row),
                    ))
                    .id();
                let label = if notch > 0 {
                    format!("+{notch}")
                } else {
                    notch.to_string()
                };
                text(cmd, cell, label, 12., ink());
            }
            if run.screen() == Screen::Sailing {
                let xp = text(cmd, panel, "", 13., brass());
                cmd.entity(xp).insert(Instrument::Experience);
                let track = cmd
                    .spawn((
                        Node {
                            width: percent(100),
                            height: px(4),
                            ..default()
                        },
                        BackgroundColor(trim()),
                        ChildOf(panel),
                    ))
                    .id();
                cmd.spawn((
                    XpBar,
                    Node {
                        height: percent(100),
                        ..default()
                    },
                    BackgroundColor(brass()),
                    ChildOf(track),
                ));
                if run.stage != Stage::CrownDeep {
                    dock_meter_gauge(cmd, panel, run, spanner.clone());
                }
            }
        }
        cmd.entity(e).insert(inst);
    }
}
#[derive(Component)]
pub struct Notch(i8);
#[derive(Component)]
pub struct XpBar;

/// Seconds of the flourish when cargo sunk makes a whole yard point.
const FLOURISH: f32 = 0.9;
/// The yard-point meter under the level bar. Cargo sunk ranks up into yard points on
/// its own: it shows the points banked this leg and how far it is to the next, and
/// flourishes as each one comes.
#[derive(Component)]
pub struct DockMeter {
    shown: u16,
    /// Seconds since the last point came, while its flourish plays.
    since: Option<f32>,
}
#[derive(Component)]
pub struct DockMeterBadge;
#[derive(Component)]
pub struct DockMeterCount;
#[derive(Component)]
pub struct DockMeterBar;

/// The spanner the yard prices its work with, the yard points cargo has made this leg,
/// and a bar filling toward the next.
fn dock_meter_gauge(cmd: &mut Commands, panel: Entity, run: &Campaign, spanner: Handle<Image>) {
    let points = run.cargo_points();
    let meter = cmd
        .spawn((
            DockMeter {
                shown: points,
                since: None,
            },
            Node {
                width: percent(100),
                align_items: AlignItems::Center,
                column_gap: px(7),
                margin: UiRect::top(px(2)),
                ..default()
            },
            ChildOf(panel),
        ))
        .id();
    let badge = cmd
        .spawn((
            DockMeterBadge,
            UiTransform::default(),
            Node {
                align_items: AlignItems::Center,
                column_gap: px(3),
                ..default()
            },
            ChildOf(meter),
        ))
        .id();
    cmd.spawn((
        ImageNode {
            image: spanner,
            color: brass(),
            ..default()
        },
        Node {
            width: px(13),
            height: px(13),
            ..default()
        },
        ChildOf(badge),
    ));
    let count = text(cmd, badge, points.to_string(), 13., brass());
    cmd.entity(count).insert(DockMeterCount);
    let track = cmd
        .spawn((
            Node {
                flex_grow: 1.,
                height: px(4),
                ..default()
            },
            BackgroundColor(trim()),
            ChildOf(meter),
        ))
        .id();
    cmd.spawn((
        DockMeterBar,
        Node {
            width: percent(100. * run.cargo_progress()),
            height: percent(100),
            ..default()
        },
        BackgroundColor(cyan()),
        ChildOf(track),
    ));
}

/// Fill the yard-point meter, and flourish when a whole point comes: the spanner and
/// its count spring up and flash, and the bar brims white before it drains to what is
/// left over toward the next.
pub fn dock_meter(
    time: Res<Time>,
    run: Res<Campaign>,
    mut meters: Query<&mut DockMeter>,
    mut badges: Query<&mut UiTransform, With<DockMeterBadge>>,
    mut counts: Query<(&mut Text, &mut TextColor), With<DockMeterCount>>,
    mut bars: Query<(&mut Node, &mut BackgroundColor), With<DockMeterBar>>,
) {
    let points = run.cargo_points();
    let mut since = None;
    for mut meter in &mut meters {
        if points > meter.shown {
            meter.since = Some(0.);
        }
        meter.shown = points;
        meter.since = meter
            .since
            .map(|t| t + time.delta_secs().min(0.05))
            .filter(|&t| t < FLOURISH);
        since = meter.since;
    }
    let flash = |base: Color, t: f32| base.mix(&Color::WHITE, (1. - t / 0.45).max(0.));
    for mut pose in &mut badges {
        let spring = since.map_or(0., |t| 0.6 * (-6. * t).exp() * (14. * t).sin());
        pose.scale = Vec2::splat(1. + spring);
    }
    for (mut label, mut color) in &mut counts {
        if label.0 != points.to_string() {
            label.0 = points.to_string();
        }
        color.0 = since.map_or(brass(), |t| flash(brass(), t));
    }
    let progress = run.cargo_progress();
    for (mut node, mut fill) in &mut bars {
        let (share, ink) = match since {
            Some(t) => {
                let drain = ((t - 0.45) / 0.3).clamp(0., 1.);
                let drain = drain * drain * (3. - 2. * drain);
                (1. + (progress - 1.) * drain, flash(cyan(), t))
            }
            None => (progress, cyan()),
        };
        node.width = percent(100. * share);
        fill.0 = ink;
    }
}
pub fn gauges(
    helm: Res<PlayerHelm>,
    run: Res<Campaign>,
    mut cells: Query<(&Notch, &mut BackgroundColor)>,
    mut bars: Query<&mut Node, With<XpBar>>,
) {
    for (notch, mut color) in &mut cells {
        color.0 = if notch.0 == helm.notch() {
            Color::srgb_u8(153, 92, 31)
        } else {
            Color::srgb_u8(47, 70, 77)
        };
    }
    for mut node in &mut bars {
        node.width = percent(100. * run.experience as f32 / run.next_level_xp() as f32);
    }
}

/// The call under the sight that the tubes are loaded and bear on a ship.
#[derive(Component)]
pub struct TorpedoCall;
/// The name of the key that lays the tubes, on its cap beside the call.
#[derive(Component)]
pub struct TorpedoKey;

/// A ship well inside a torpedo's run that loaded tubes bear on: the sighted one, or
/// else the nearest.
fn tubes_bear(battle: &Encounter, helm: &PlayerHelm, view: &crate::camera::ShipView) -> bool {
    let quarry = view
        .target(battle)
        .or_else(|| battle.nearest_ship(helm.position));
    quarry.is_some_and(|ship| {
        let at = ship.body.pos;
        at.distance(helm.position) < battle.torpedo_range() * 0.8
            && battle
                .tubes_for_aim(helm.heading, shipvivor_compass::heading(at - helm.position))
                .is_some_and(|set| battle.tube_sets()[set].loaded())
    })
}

/// Show the torpedo call while the tubes bear and are not yet being laid, with the key
/// that lays them looked up rather than named.
pub fn torpedo_call(
    run: Res<Campaign>,
    battle: Res<Encounter>,
    helm: Res<PlayerHelm>,
    view: Res<crate::camera::ShipView>,
    guns: Res<crate::state::Guns>,
    controls: Res<crate::controls::Controls>,
    mut calls: Query<&mut Node, With<TorpedoCall>>,
    mut keys: Query<&mut Text, With<TorpedoKey>>,
) {
    let shown =
        run.screen() == Screen::Sailing && !guns.torpedo_mode && tubes_bear(&battle, &helm, &view);
    let display = if shown { Display::Flex } else { Display::None };
    for mut node in &mut calls {
        if node.display != display {
            node.display = display;
        }
    }
    let cap = crate::controls::cap(controls.torpedoes);
    for mut key in &mut keys {
        if key.0 != cap {
            key.0.clone_from(&cap);
        }
    }
}

pub fn instruments(
    run: Res<Campaign>,
    battle: Res<Encounter>,
    helm: Res<PlayerHelm>,
    view: Res<crate::camera::ShipView>,
    (guns, controls): (Res<crate::state::Guns>, Res<crate::controls::Controls>),
    course: Res<TrialCourse>,
    mut labels: Query<(&Instrument, &mut Text)>,
) {
    for (inst, mut label) in &mut labels {
        let value = match inst {
            Instrument::Navigation => {
                let goal = run.stage.mission();
                if run.screen() == Screen::Trial {
                    let p = course.next_gate().center - helm.position;
                    let bearing = degrees(shipvivor_compass::heading(p));
                    format!(
                        "Lap {}   Gate {} / {}\nGold buoys   {bearing:03} deg   {:.0} m",
                        course.lap(),
                        course.active() + 1,
                        course.gates().len(),
                        p.length()
                    )
                } else if run.stage == Stage::CrownDeep {
                    format!(
                        "Sink the Iron Regent\nEscorts sunk   {}   /   Stores recovered   {}",
                        run.objectives.kills, run.objectives.crates
                    )
                } else {
                    let g = run.objectives;
                    format!(
                        "Raiders {} / {}     Stores  {} / {}\nDrydock destroyed  {} / 1\nShip hits {}     Sunk {}\n{}",
                        g.kills,
                        goal.kills,
                        g.crates,
                        goal.crates,
                        u8::from(g.destroyed_drydock),
                        run.hits,
                        run.sunk,
                        if run.late() {
                            format!(
                                "Past the clock  {}  : a base wrecked wins back {:.0} s",
                                clock_reading(&run),
                                shipvivor_campaign::BASE_TIME
                            )
                        } else {
                            format!(
                                "Clear it inside  {}  for {} more points",
                                clock_reading(&run),
                                run.star_points()
                            )
                        }
                    )
                }
            }
            Instrument::Target => (view.quarry(&battle))
                .and_then(|quarry| quarry.frame(&battle))
                .map_or_else(String::new, |(at, _)| {
                    let selection = if view.locked() { "LOCK" } else { "AUTO" };
                    format!("{selection}   {:.0} m", helm.position.distance(at))
                }),
            Instrument::AirRaid => battle.air_station().map_or_else(String::new, |base| {
                let port = &battle.ports()[base.port];
                if let Some(plane) = base.aircraft.as_ref().filter(|plane| plane.inbound()) {
                    let offset = plane.body.pos - helm.position;
                    let raid = match plane.raid {
                        shipvivor_encounter::AirRaid::Strafe => "Strafing run",
                        shipvivor_encounter::AirRaid::Bomb => "Bomber inbound",
                    };
                    format!(
                        "{raid}   {:03} deg   {:.0} m",
                        degrees(shipvivor_compass::heading(offset)),
                        offset.length()
                    )
                } else if !base.operational(port) {
                    "Air station A / Silenced".into()
                } else {
                    "Air station A / Hangar active".into()
                }
            }),
            Instrument::Spotting => {
                let contact = view.sight(helm.position, &battle);
                if let Some(class) = contact.ship {
                    let class_name = crate::mission_hud::ship_class(class);
                    // Her weight before her class: a light cruiser, a heavy battleship.
                    let name = (contact.ship_id)
                        .and_then(|id| battle.ship(id))
                        .map_or_else(|| class_name.to_owned(), |r| r.weight().name(class_name));
                    if let Some(live) = contact.director {
                        format!(
                            "{name}  /  {}",
                            if live { "Director" } else { "Director out" }
                        )
                    } else {
                        match contact.turret {
                            Some(n) if n > class.main_count() => {
                                format!("{name}  /  Secondary {}", n - class.main_count())
                            }
                            Some(n) => format!("{name}  /  Turret {n}"),
                            None => name.to_owned(),
                        }
                    }
                } else if let Some((base, target)) = contact.freight {
                    use shipvivor_encounter::RailTarget;
                    let rail = battle.ports()[base].railway.as_ref().unwrap();
                    let name = match target {
                        RailTarget::Car(0) => "Locomotive",
                        RailTarget::Car(_) => "Armour wagon",
                        RailTarget::Bridge(0) => "Iron railway bridge",
                        RailTarget::Bridge(_) => "Stone railway bridge",
                    };
                    format!(
                        "{name}   {} HP\nFreight for base {}",
                        rail.strength(target),
                        crate::mission_hud::letter(base)
                    )
                } else if let Some(i) = contact.radio {
                    let post = battle.landmarks()[i].radio.unwrap();
                    let status = if post.transmitted {
                        "Signal sent"
                    } else if post.signal > 0. {
                        "Transmitting"
                    } else {
                        "Watching"
                    };
                    format!(
                        "Radio mast   {status}\nHarbour {}",
                        crate::mission_hud::letter(post.port)
                    )
                } else if let Some((base, part)) = contact.airfield {
                    airfield_reading(&battle.ports()[base], base, part)
                } else if let Some((base, factory)) = contact.factory {
                    let port = &battle.ports()[base];
                    let building = &port.factories()[factory];
                    let state = match building.state() {
                        shipvivor_encounter::YardState::Working => "Intact",
                        shipvivor_encounter::YardState::Damaged => "Damaged",
                        shipvivor_encounter::YardState::Burning => "Burning",
                        shipvivor_encounter::YardState::Ruined => "Ruined",
                    };
                    let condition =
                        format!("{state}  {} / {}", building.strength(), building.max_strength());
                    if port.is_storehouse(factory) {
                        format!("Reinforced storehouse  /  {condition}")
                    } else if let Some(yard) = port.industrial_yard() {
                        if factory == shipvivor_encounter::IndustrialYard::FUEL_TANK {
                            format!("{}  /  Fuel tank\n{condition}", yard.name())
                        } else {
                            format!(
                                "{}  /  Governor {}  /  {condition}\n{} of 2 governors online",
                                yard.name(),
                                factory + 1,
                                port.live_factories()
                            )
                        }
                    } else if factory == 0
                        && battle
                            .air_station()
                            .is_some_and(|station| station.port == base)
                    {
                        format!(
                            "Seaplane hangar {}  /  {condition}",
                            crate::mission_hud::letter(base)
                        )
                    } else {
                        format!(
                            "Factory {}{}  /  {condition}\nBase output   {:.0} steel/min",
                            crate::mission_hud::letter(base),
                            factory + 1,
                            port.production_per_minute()
                        )
                    }
                } else if let Some((base, index)) = contact.shore_turret {
                    let gun = &battle.ports()[base].turrets()[index];
                    let id = crate::mission_hud::letter(base);
                    let kind = if gun.cliff_battery() {
                        "Cliff battery"
                    } else if gun.heavy_battery() {
                        "Heavy battery"
                    } else {
                        "Shore turret"
                    };
                    format!(
                        "{kind} {id}{}  /  {} {}\nMount strength   {} / {}",
                        index + 1,
                        gun.barrels,
                        if gun.barrels == 1 {
                            "barrel"
                        } else {
                            "barrels"
                        },
                        gun.strength(),
                        gun.max_strength()
                    )
                } else if let Some((index, slip)) = contact.yard {
                    let port = &battle.ports()[index];
                    let dock = &port.docks()[slip];
                    let base = crate::mission_hud::letter(index);
                    // A base with two slips numbers them.
                    let id = if port.docks().len() > 1 {
                        format!("{base}{}", slip + 1)
                    } else {
                        base.to_owned()
                    };
                    let factories = format!(
                        "Factories online   {} / {}",
                        port.live_factories(),
                        port.production_works().len()
                    );
                    if port.wrecked() {
                        format!("Base {base} destroyed\nLaunch slip closed")
                    } else if dock.rebuilding().is_some() {
                        match port.rebuild_eta() {
                            Some(eta) => format!(
                                "Drydock {id}  /  Wrecked\nFactories rebuilding   {:.0} s\n{factories}",
                                eta.ceil()
                            ),
                            None => format!("Drydock {id}  /  Wrecked\nLaunch slip closed"),
                        }
                    } else {
                        let (class, cost) = dock.order();
                        let order = if dock.laid() >= cost {
                            "Funded"
                        } else {
                            "Building"
                        };
                        format!(
                            "Drydock {id}  /  {:?}  {} / {}\n{order}  {}\nSteel   {} laid / {cost} needed\n{factories}",
                            dock.state(),
                            dock.strength(),
                            dock.max_strength(),
                            crate::mission_hud::ship_class(class),
                            dock.laid(),
                        )
                    }
                } else {
                    String::new()
                }
            }
            Instrument::Impact if guns.torpedo_mode => {
                let sets = battle.tube_sets();
                match battle.tubes_for_aim(helm.heading, view.bearing) {
                    None if sets.is_empty() => "No tubes aboard".to_string(),
                    None if sets.iter().all(|set| !set.in_service) => {
                        "Tubes knocked out".to_string()
                    }
                    None => "Turn to bring tubes to bear".to_string(),
                    Some(set) => {
                        let name = tube_name(&sets[set], helm.heading, view.bearing);
                        let left = sets[set].reload();
                        if left > 0. {
                            format!("{name} tubes   /   {:.0} s", left.ceil())
                        } else {
                            format!("{name} tubes ready")
                        }
                    }
                }
            }
            Instrument::Impact => {
                use shipvivor_encounter::Impact;
                let report = match battle.salvo_report() {
                    Some(Impact::Bounced) => "RICOCHET",
                    Some(Impact::Embedded) => "ARMOR HELD",
                    Some(Impact::Penetrated) => "PENETRATION",
                    Some(Impact::PassedThrough) => "OPEN BREACH",
                    Some(Impact::Overpenetrated) => "OVERPENETRATION",
                    None => "",
                };
                report.into()
            }
            Instrument::Flagship => {
                let boss = crate::mission_hud::ship_class(
                    battle
                        .boss()
                        .unwrap_or(shipvivor_encounter::EnemyClass::Parliament),
                )
                .to_uppercase();
                if let Some(ship) = battle.boss_ship() {
                    let n = ship.live_guns();
                    let range = helm.position.distance(ship.body.pos).round() as u32;
                    let name = crate::mission_hud::ship_class(ship.class).to_uppercase();
                    if !ship.class.is_flagship() {
                        let (flooded, fatal) = ship.vessel().flooding();
                        format!(
                            "{name}    {range} m\n{n} / {} turrets firing  /  {flooded} / {fatal} flooded\nSink her to clear the patrol",
                            ship.guns().len()
                        )
                    } else if ship.screened() {
                        format!(
                            "{name}    {range} m\n{n} / {} gun mounts intact  /  hull screened\nBreak the gold turrets or shoot off her side armour",
                            ship.guns().len()
                        )
                    } else if n > 0 {
                        let (flooded, fatal) = ship.vessel().flooding();
                        format!(
                            "{name}    {range} m\n{n} / {} gun mounts intact  /  hull open  /  {flooded} / {fatal} flooded\nSink her",
                            ship.guns().len()
                        )
                    } else {
                        let (flooded, fatal) = ship.vessel().flooding();
                        format!(
                            "{name}    {range} m\nHull exposed  /  {flooded} / {fatal} compartments flooded"
                        )
                    }
                } else if let Some(to_go) = battle.regent_screen() {
                    if to_go > 0 {
                        format!(
                            "{boss}    over the horizon\nSink {to_go} more of her screen and she comes up"
                        )
                    } else {
                        format!(
                            "{boss}    over the horizon\nHer screen is broken: she is coming up"
                        )
                    }
                } else if let Some(shipvivor_encounter::Sortie::Due(due)) = battle.flagship() {
                    let left = (due - battle.at_sea()).max(0.).ceil() as u32;
                    if left > 0 {
                        format!(
                            "{boss}    fitting out\nPuts to sea in {}:{:02}",
                            left / 60,
                            left % 60
                        )
                    } else {
                        format!("{boss}    fitting out\nPutting to sea")
                    }
                } else {
                    format!("{boss} SUNK")
                }
            }
            Instrument::Experience => format!(
                "Level {}    XP   {} / {}",
                run.level,
                run.experience,
                run.next_level_xp()
            ),
            Instrument::Engine => {
                let helm_info = format!(
                    "{}   {:+.1} kn    HDG {:03}",
                    helm.order_label(),
                    knots(helm.speed),
                    degrees(helm.heading)
                );
                if run.screen() == Screen::Trial {
                    format!("{helm_info}\nRudder {:+.0} deg", helm.rudder * 35.)
                } else {
                    // The main battery has its own board in the centre.
                    let batteries = if guns.torpedo_mode {
                        let sets: Vec<String> = battle
                            .tube_sets()
                            .iter()
                            .map(|set| {
                                let state = if !set.in_service {
                                    "OUT".into()
                                } else if set.reload() > 0. {
                                    format!("{:.0}s", set.reload())
                                } else {
                                    "READY".into()
                                };
                                format!("{} {state}", tube_initial(set))
                            })
                            .collect();
                        if sets.is_empty() {
                            "\nTubes   none".to_string()
                        } else {
                            format!("\nTubes   {}", sets.join("   "))
                        }
                    } else {
                        String::new()
                    };
                    format!(
                        "{helm_info}\nHull {}{batteries}",
                        match run.hull_percent() {
                            // One more wrecked module would sink her.
                            _ if run.ship.in_peril() => "critical",
                            100 => "sound",
                            70.. => "scarred",
                            35.. => "battered",
                            _ => "critical",
                        }
                    )
                }
            }
            Instrument::Orders => {
                if run.screen() == Screen::Trial {
                    "Tap W / S   One engine notch     A / D   Rudder\nMouse   Look     Shift   Zoom     C   Astern\nR   Reset course         Esc   Title"
                        .into()
                } else {
                    let torpedoes = crate::controls::cap(controls.torpedoes);
                    let weapon = if guns.torpedo_mode {
                        format!("Release {torpedoes}  Launch spread")
                    } else {
                        "Click  One gun   Double-click  Salvo\nHold  Ripple     Space  At target"
                            .into()
                    };
                    format!(
                        "W/S  Engine   A/D  Rudder   C  Astern\nX  Pin / release   Hold {torpedoes}  Torpedoes\nMouse  Look   RMB + drag  Trim lock\n{weapon}\n1-9  Turret   Z  Manual / Scope / Auto\nShift  Scope   Tab  Chart   Esc  Pause"
                    )
                }
            }
        };
        if label.0 != value {
            label.0 = value;
        }
    }
}

/// What the captain calls a set of tubes firing at `aim` from a ship steering
/// `heading`: bow, stern, or the beam it fires over.
fn tube_name(set: &shipvivor_encounter::TubeSet, heading: f32, aim: f32) -> &'static str {
    use shipvivor_encounter::Rack;
    use shipvivor_shipyard::TubeAim;
    match set.mount.aim {
        TubeAim::Ahead => "Bow",
        TubeAim::Astern => "Stern",
        TubeAim::Beam => match Rack::for_aim(heading, aim) {
            Some(Rack::Port) => "Port",
            _ => "Starboard",
        },
    }
}

/// A set of tubes in one letter for the helm readout: B for the bow, S for the stern
/// and M for a set amidships.
fn tube_initial(set: &shipvivor_encounter::TubeSet) -> &'static str {
    use shipvivor_shipyard::TubeAim;
    match set.mount.aim {
        TubeAim::Ahead => "B",
        TubeAim::Astern => "S",
        TubeAim::Beam => "M",
    }
}
