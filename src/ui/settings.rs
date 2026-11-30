//! Mouse controls shared by the Escape menu and the title's options.
use super::*;
use crate::options::GameOptions;

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Control {
    Track,
    Step(i16),
    Reset,
}

#[derive(Component)]
pub(crate) struct Reading;

#[derive(Component)]
pub(crate) struct Thumb;

#[derive(Component)]
pub(crate) struct Fill;

pub(super) fn show(cmd: &mut Commands, parent: Entity) {
    let panel = cmd
        .spawn((
            Node {
                padding: UiRect::axes(px(12), px(10)),
                border: UiRect::all(px(1)),
                ..column(6.)
            },
            BackgroundColor(navy()),
            BorderColor::all(trim()),
            ChildOf(parent),
        ))
        .id();
    text(cmd, panel, "SETTINGS", 12., pale());
    let heading = cmd
        .spawn((
            Node {
                justify_content: JustifyContent::SpaceBetween,
                ..default()
            },
            ChildOf(panel),
        ))
        .id();
    text(cmd, heading, "Mouse sensitivity", 18., ink());
    let reading = text(cmd, heading, "", 18., brass());
    cmd.entity(reading).insert(Reading);
    let row = cmd
        .spawn((
            Node {
                column_gap: px(12),
                align_items: AlignItems::Center,
                ..default()
            },
            ChildOf(panel),
        ))
        .id();
    button(
        cmd,
        row,
        Control::Step(-(GameOptions::MOUSE_STEP as i16)),
        "-5%",
    );
    let track = cmd
        .spawn((
            Node {
                flex_grow: 1.,
                height: px(32),
                ..default()
            },
            Control::Track,
            RelativeCursorPosition::default(),
            ChildOf(row),
        ))
        .id();
    for fill in [false, true] {
        let line = cmd
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: px(0),
                    top: px(14),
                    width: percent(if fill { 0. } else { 100. }),
                    height: px(4),
                    ..default()
                },
                BackgroundColor(if fill { brass() } else { trim() }),
                ChildOf(track),
            ))
            .id();
        if fill {
            cmd.entity(line).insert(Fill);
        }
    }
    cmd.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: percent(0),
            top: px(5),
            margin: UiRect::left(px(-7)),
            width: px(14),
            height: px(22),
            border: UiRect::all(px(1)),
            ..default()
        },
        Thumb,
        BackgroundColor(brass()),
        BorderColor::all(ink()),
        ChildOf(track),
    ));
    button(
        cmd,
        row,
        Control::Step(GameOptions::MOUSE_STEP as i16),
        "+5%",
    );
    let footer = cmd
        .spawn((
            Node {
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                column_gap: px(8),
                ..default()
            },
            ChildOf(panel),
        ))
        .id();
    text(cmd, footer, "100% = default     Left / Right adjust", 12., pale());
    button(cmd, footer, Control::Reset, "Reset");
}

fn button(cmd: &mut Commands, parent: Entity, control: Control, label: &str) {
    let button = cmd
        .spawn((
            Node {
                padding: UiRect::axes(px(9), px(6)),
                flex_shrink: 0.,
                border: UiRect::all(px(1)),
                ..default()
            },
            control,
            RelativeCursorPosition::default(),
            BackgroundColor(button_color(false)),
            BorderColor::all(trim()),
            ChildOf(parent),
        ))
        .id();
    text(cmd, button, label, 14., ink());
}

/// Keep a drag captured outside the track, and save once on release or leaving the menu.
pub fn adjust(
    run: Res<Campaign>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    window: Single<&Window>,
    controls: Query<(Entity, &Control, &RelativeCursorPosition)>,
    mut options: ResMut<GameOptions>,
    mut dragging: Local<Option<(Entity, u16)>>,
) {
    let active = matches!(run.screen(), Screen::Paused | Screen::Options) && window.focused;
    if let Some((entity, initial)) = *dragging
        && (!active || !mouse.pressed(MouseButton::Left) || controls.get(entity).is_err())
    {
        if options.mouse_sensitivity != initial {
            crate::options::keep(&options);
        }
        *dragging = None;
    }
    if !active {
        return;
    }
    let before = options.mouse_sensitivity;
    if mouse.just_pressed(MouseButton::Left)
        && let Some((entity, control, _)) = controls.iter().find(|(_, _, p)| p.cursor_over())
    {
        match *control {
            Control::Track => *dragging = Some((entity, before)),
            Control::Step(step) => {
                options.set_mouse_sensitivity(before.saturating_add_signed(step));
            }
            Control::Reset => options.mouse_sensitivity = GameOptions::STOCK.mouse_sensitivity,
        }
    }
    if let Some((entity, _)) = *dragging {
        if let Ok((_, _, cursor)) = controls.get(entity)
            && let Some(at) = cursor.normalized
        {
            let share = (at.x + 0.5).clamp(0., 1.);
            let value = f32::from(GameOptions::MOUSE_MIN)
                + share * f32::from(GameOptions::MOUSE_MAX - GameOptions::MOUSE_MIN);
            options.set_mouse_sensitivity(value.round() as u16);
        }
    } else {
        let direction = i16::from(keys.just_pressed(KeyCode::ArrowRight))
            - i16::from(keys.just_pressed(KeyCode::ArrowLeft));
        if direction != 0 {
            let value = options.mouse_sensitivity;
            options.set_mouse_sensitivity(
                value.saturating_add_signed(direction * GameOptions::MOUSE_STEP as i16),
            );
        }
        if options.mouse_sensitivity != before {
            crate::options::keep(&options);
        }
    }
}

pub fn refresh(
    options: Res<GameOptions>,
    mut readings: Query<&mut Text, With<Reading>>,
    mut nodes: Query<(&mut Node, Has<Thumb>), Or<(With<Thumb>, With<Fill>)>>,
    mut buttons: Query<(&RelativeCursorPosition, &mut BackgroundColor), With<Control>>,
) {
    let share = f32::from(options.mouse_sensitivity - GameOptions::MOUSE_MIN)
        / f32::from(GameOptions::MOUSE_MAX - GameOptions::MOUSE_MIN);
    for mut reading in &mut readings {
        let value = format!("{}%", options.mouse_sensitivity);
        if reading.0 != value {
            reading.0 = value;
        }
    }
    for (mut node, thumb) in &mut nodes {
        let position = if thumb {
            &mut node.left
        } else {
            &mut node.width
        };
        let value = percent(share * 100.);
        if *position != value {
            *position = value;
        }
    }
    for (cursor, mut background) in &mut buttons {
        let color = button_color(cursor.cursor_over());
        if background.0 != color {
            background.0 = color;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{headless_game, press};

    fn point(world: &mut World, control: Control, x: f32, over: bool) {
        let mut cursors = world.query::<(&Control, &mut RelativeCursorPosition)>();
        for (kind, mut cursor) in cursors.iter_mut(world) {
            cursor.cursor_over = *kind == control && over;
            cursor.normalized = (*kind == control).then_some(Vec2::new(x, 0.));
        }
    }

    fn click(world: &mut World, control: Control) {
        point(world, control, 0., true);
        world
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        world.run_schedule(PreUpdate);
        world.resource_mut::<ButtonInput<MouseButton>>().reset_all();
        world.run_schedule(PreUpdate);
        world.run_schedule(Update);
    }

    fn value(world: &World) -> u16 {
        world.resource::<GameOptions>().mouse_sensitivity
    }

    #[test]
    fn mouse_sensitivity_controls_work_in_title_and_pause_and_survive_resuming() {
        let mut app = headless_game();
        let w = app.world_mut();
        press(w, KeyCode::KeyO);
        assert_eq!(value(w), 100);
        click(w, Control::Step(-5));
        assert_eq!(value(w), 95);
        click(w, Control::Step(5));
        assert_eq!(value(w), 100);
        press(w, KeyCode::ArrowRight);
        assert_eq!(value(w), 105);

        // Clicking the track jumps to a five-percent step. Dragging stays captured
        // outside it, clamps at the ends, and stops on release.
        point(w, Control::Track, 0., true);
        w.resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        w.run_schedule(PreUpdate);
        w.resource_mut::<ButtonInput<MouseButton>>().clear();
        assert_eq!(value(w), 155);
        point(w, Control::Track, -2., false);
        w.run_schedule(PreUpdate);
        assert_eq!(value(w), GameOptions::MOUSE_MIN);
        point(w, Control::Track, 2., false);
        w.run_schedule(PreUpdate);
        assert_eq!(value(w), GameOptions::MOUSE_MAX);
        w.resource_mut::<ButtonInput<MouseButton>>().reset_all();
        w.run_schedule(PreUpdate);
        point(w, Control::Track, -0.5, true);
        w.run_schedule(PreUpdate);
        assert_eq!(value(w), GameOptions::MOUSE_MAX);
        click(w, Control::Step(5));
        assert_eq!(value(w), GameOptions::MOUSE_MAX);
        click(w, Control::Reset);
        assert_eq!(value(w), 100);

        press(w, KeyCode::Escape);
        press(w, KeyCode::KeyN);
        press(w, KeyCode::Digit1);
        press(w, KeyCode::Escape);
        assert_eq!(w.resource::<Campaign>().screen(), Screen::Paused);
        click(w, Control::Step(-5));
        press(w, KeyCode::ArrowLeft);
        assert_eq!(value(w), 90);
        let mut readings = w.query_filtered::<&Text, With<Reading>>();
        assert_eq!(readings.single(w).unwrap().0, "90%");
        let clock = w.resource::<Campaign>().elapsed;
        w.run_schedule(FixedUpdate);
        assert_eq!(w.resource::<Campaign>().elapsed, clock);
        press(w, KeyCode::Escape);
        assert_eq!(w.resource::<Campaign>().screen(), Screen::Sailing);
        assert_eq!(value(w), 90);
        press(w, KeyCode::ArrowRight);
        assert_eq!(value(w), 90, "settings shortcuts only work in menus");
        press(w, KeyCode::Escape);
        assert_eq!(value(w), 90);

        // Leaving mid-drag releases capture; reopening the menu cannot continue it.
        point(w, Control::Track, -0.5, true);
        w.resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        w.run_schedule(PreUpdate);
        w.resource_mut::<ButtonInput<MouseButton>>().clear();
        assert_eq!(value(w), 5);
        press(w, KeyCode::Escape);
        press(w, KeyCode::Escape);
        point(w, Control::Track, 0.5, true);
        w.run_schedule(PreUpdate);
        assert_eq!(value(w), 5);
        w.resource_mut::<ButtonInput<MouseButton>>().reset_all();
        click(w, Control::Step(-5));
        assert_eq!(value(w), 5);
        click(w, Control::Reset);
        assert_eq!(value(w), 100);
    }
}
