use super::*;

pub(super) fn show(
    cmd: &mut Commands,
    root: Entity,
    face: &Handle<Font>,
    shelf: Option<&crate::save::Shelf>,
) {
    backdrop(cmd, root);
    // The build number, bottom centre, so a round can be pinned to the build that sailed it.
    let build = cmd
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                right: px(0),
                bottom: px(14),
                justify_content: JustifyContent::Center,
                ..default()
            },
            ChildOf(root),
        ))
        .id();
    text(cmd, build, build_label(), 13., ink().with_alpha(0.6));

    let panel = cmd
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: percent(5.5),
                bottom: percent(8.),
                width: px(380),
                max_width: percent(89),
                ..column(12.)
            },
            ChildOf(root),
        ))
        .id();
    caption(cmd, panel, "BREAKWATER   /   COASTAL PATROL");
    cmd.spawn((
        Text::new("SHIPVIVOR"),
        TextFont::from_font_size(74.).with_font(face.clone()),
        TextColor(Color::srgb_u8(249, 244, 221)),
        ChildOf(panel),
    ));
    text(
        cmd,
        panel,
        "Clear enemy drydocks to break through the patrols. Earn stars for new routes, then hunt the Iron Regent.",
        16.,
        ink(),
    );

    let choices = cmd
        .spawn((
            Node {
                margin: UiRect::top(px(8)),
                ..column(8.)
            },
            ChildOf(panel),
        ))
        .id();
    // A saved patrol leads the list, and the rest start over without it. The list
    // closes up to make room for it.
    let saved = shelf.and_then(|s| s.label.as_ref().filter(|_| s.resumable()));
    let height = if saved.is_some() { 55. } else { 59. };
    if let Some(label) = saved {
        let button = button(cmd, choices, Action::ResumeSaved, face, "Resume patrol", "R");
        let detail = format!(
            "{}. {}.",
            label.whereabouts(),
            label.age(crate::save::now())
        );
        text(cmd, button.labels, &detail, 12., DARK.with_alpha(0.87));
        text(
            cmd,
            choices,
            "Career or New run starts over: the saved patrol is given up once she sails.",
            12.,
            ink().with_alpha(0.7),
        );
    } else if let Some(problem) = shelf.and_then(|s| s.problem.as_deref()) {
        text(cmd, choices, problem, 12., ink().with_alpha(0.7));
    }
    for (action, label, detail, shortcut) in [
        (
            Action::Career,
            "Career",
            "A captain who carries over from run to run, and a hull of your choosing",
            "ENTER",
        ),
        (
            Action::Start,
            "New run",
            "Choose your first patrol on the chart",
            "N",
        ),
        (
            Action::Trial,
            "Helm trial",
            "Practice on the five-gate buoy course",
            "T",
        ),
        (
            Action::Customise,
            "Customise",
            "Pick the flag Breakwater flies",
            "C",
        ),
        (
            Action::Options,
            "Options",
            "Adjust mouse sensitivity, rewards and playtest options",
            "O",
        ),
        (
            Action::TestMode,
            "Test mode",
            "Sail any sea at any grade from a yard that charges nothing",
            "X",
        ),
    ] {
        // With a patrol to resume, Career stands back among the rest.
        let primary = primary(action) && saved.is_none();
        let button = styled(cmd, choices, action, face, label, shortcut, primary);
        if !primary {
            cmd.entity(button.node).insert(Plain);
        }
        cmd.entity(button.node)
            .entry::<Node>()
            .and_modify(move |mut node| node.height = px(height));
        let foreground = if primary { DARK } else { ink() };
        text(cmd, button.labels, detail, 12., foreground.with_alpha(0.87));
    }

    // Leaving the game, small in the far corner.
    let corner = cmd
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                right: px(28),
                bottom: px(18),
                width: px(150),
                ..default()
            },
            ChildOf(root),
        ))
        .id();
    let quit = styled(cmd, corner, Action::Quit, face, "Quit", "Q", false);
    cmd.entity(quit.node)
        .insert(Plain)
        .entry::<Node>()
        .and_modify(|mut node| node.height = px(42));
}

/// Lettering on a brass button.
const DARK: Color = Color::srgb_u8(24, 43, 47);

/// A button drawn outlined whatever its action, as Career is with a patrol to resume.
#[derive(Component)]
pub(crate) struct Plain;

/// The brass buttons: the title's lead choice and the career page's launch.
fn primary(action: Action) -> bool {
    matches!(
        action,
        Action::Career | Action::Launch | Action::ResumeSaved
    )
}

/// A brass rule and a line of small capitals over a panel.
pub(super) fn caption(cmd: &mut Commands, panel: Entity, words: &str) {
    let caption = cmd
        .spawn((
            Node {
                align_items: AlignItems::Center,
                column_gap: px(11),
                ..default()
            },
            ChildOf(panel),
        ))
        .id();
    cmd.spawn((
        Node {
            width: px(32),
            height: px(2),
            ..default()
        },
        BackgroundColor(brass()),
        ChildOf(caption),
    ));
    text(cmd, caption, words, 14., brass());
}

pub(super) struct Button {
    pub node: Entity,
    /// The column holding the label, for a line of detail under it.
    pub labels: Entity,
}

/// A title button: a label on the left and its key on the right. `Career` is filled
/// with brass; the rest are outlined.
pub(super) fn button(
    cmd: &mut Commands,
    parent: Entity,
    action: Action,
    face: &Handle<Font>,
    label: &str,
    shortcut: &str,
) -> Button {
    styled(cmd, parent, action, face, label, shortcut, primary(action))
}

/// A title button, filled with brass or outlined.
fn styled(
    cmd: &mut Commands,
    parent: Entity,
    action: Action,
    face: &Handle<Font>,
    label: &str,
    shortcut: &str,
    primary: bool,
) -> Button {
    let node = cmd
        .spawn((
            Node {
                width: percent(100),
                height: px(59),
                padding: UiRect::horizontal(px(15)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                border: UiRect::all(px(1)),
                ..default()
            },
            BorderColor::all(if primary {
                brass()
            } else {
                Color::srgba_u8(192, 213, 202, 100)
            }),
            BackgroundColor(if primary {
                fill(action, false)
            } else {
                plain_fill(false)
            }),
            action,
            RelativeCursorPosition::default(),
            ChildOf(parent),
        ))
        .id();
    let foreground = if primary { DARK } else { ink() };
    let labels = cmd.spawn((column(0.), ChildOf(node))).id();
    cmd.spawn((
        Text::new(label),
        TextFont::from_font_size(21.).with_font(face.clone()),
        TextColor(foreground),
        ChildOf(labels),
    ));
    keycap(cmd, node, shortcut, foreground);
    Button { node, labels }
}

/// A key's name in a thin box, at the right of a choice. Gives back the box and the name.
pub(super) fn keycap(
    cmd: &mut Commands,
    parent: Entity,
    shortcut: &str,
    foreground: Color,
) -> (Entity, Entity) {
    let keycap = cmd
        .spawn((
            Node {
                min_width: px(26),
                padding: UiRect::axes(px(6), px(2)),
                justify_content: JustifyContent::Center,
                border: UiRect::all(px(1)),
                ..default()
            },
            BorderColor::all(foreground.with_alpha(0.45)),
            ChildOf(parent),
        ))
        .id();
    let label = text(cmd, keycap, shortcut, 12., foreground);
    (keycap, label)
}

/// Leave the starboard side of the frame open for the ship and keep type legible over sunlit water.
pub(super) fn backdrop(cmd: &mut Commands, root: Entity) {
    let shade = |alpha| Color::srgba_u8(7, 23, 33, alpha);
    cmd.entity(root).insert(BackgroundGradient(vec![
        LinearGradient::to_right(vec![
            ColorStop::percent(shade(202), 0.),
            ColorStop::percent(shade(147), 24.),
            ColorStop::percent(shade(0), 57.),
        ])
        .into(),
        LinearGradient::to_top(vec![
            ColorStop::percent(shade(224), 0.),
            ColorStop::percent(shade(118), 22.),
            ColorStop::percent(shade(0), 54.),
        ])
        .into(),
    ]));
}

pub(super) fn fill(action: Action, hovered: bool) -> Color {
    match (primary(action), hovered) {
        (true, true) => Color::srgb_u8(255, 224, 146),
        (true, false) => Color::srgb_u8(236, 188, 99),
        (false, _) => plain_fill(hovered),
    }
}

/// An outlined button's fill.
pub(super) fn plain_fill(hovered: bool) -> Color {
    if hovered {
        button_color(true)
    } else {
        Color::srgba_u8(16, 39, 49, 213)
    }
}
