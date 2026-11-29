//! The ship and captain controls around the live view of the bow.
use super::*;
use crate::insignia::Insignia;
use shipvivor_campaign::crew::SkillBook;

pub(super) const GOLD: Color = Color::srgb_u8(255, 199, 91);
pub(super) const PAPER: Color = Color::srgb_u8(236, 229, 210);
pub(super) const PRINT: Color = Color::srgb_u8(29, 42, 48);
pub(super) const NAVY: Color = Color::srgba_u8(9, 26, 35, 231);

pub(super) fn group(cmd: &mut Commands, parent: Entity, node: Node) -> Entity {
    cmd.spawn((node, ChildOf(parent))).id()
}
pub(super) fn size(w: f32, h: f32) -> Node {
    Node {
        width: px(w),
        height: px(h),
        flex_shrink: 0.,
        ..default()
    }
}
pub(super) fn at(x: f32, y: f32, w: f32, h: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: px(x),
        top: px(y),
        ..size(w, h)
    }
}
pub(super) fn row(gap: f32) -> Node {
    Node {
        align_items: AlignItems::Center,
        column_gap: px(gap),
        ..default()
    }
}

/// Small centred separators between the ship's specialties and the reserve post labels.
pub(super) fn tags(cmd: &mut Commands, parent: Entity, labels: &[&str], pt: f32) {
    let strip = group(cmd, parent, row(6.));
    for (i, label) in labels.iter().enumerate() {
        if i > 0 {
            cmd.spawn((size(2., 2.), BackgroundColor(pale()), ChildOf(strip)));
        }
        text(cmd, strip, *label, pt, pale());
    }
}
pub(super) fn bold(
    cmd: &mut Commands,
    p: Entity,
    font: &Handle<Font>,
    s: impl Into<String>,
    pt: f32,
    col: Color,
) -> Entity {
    cmd.spawn((
        Text::new(s.into()),
        TextFont::from_font_size(pt).with_font(font.clone()),
        TextColor(col),
        ChildOf(p),
    ))
    .id()
}
pub(super) fn image(
    cmd: &mut Commands,
    p: Entity,
    node: Node,
    texture: &Handle<Image>,
    rect: Rect,
    tint: Color,
) -> Entity {
    cmd.spawn((
        node,
        ImageNode {
            image: texture.clone(),
            rect: Some(rect),
            color: tint,
            ..default()
        },
        ChildOf(p),
    ))
    .id()
}
/// Cells in the first two rows of the career icon sheet.
#[derive(Clone, Copy)]
pub(super) enum Mark {
    Gun,
    Radar,
    Sight,
    Range,
    Clock,
    Star,
    Plot,
    Plane,
    Eye,
    Crate,
    Wheel,
    Repair,
    Experience,
    Shield,
    Torpedo,
    Bombardment,
}

pub(super) fn mark(cmd: &mut Commands, p: Entity, art: &Insignia, icon: Mark, px: f32, col: Color) {
    let i = icon as u8;
    let x = f32::from(i % 8) * 64.;
    let y = f32::from(i / 8) * 64.;
    image(
        cmd,
        p,
        size(px, px),
        &art.career_marks,
        Rect::new(x, y, x + 64., y + 64.),
        col,
    );
}
pub(super) fn round(cmd: &mut Commands, p: Entity, diam: f32, edge: Color, fill: Color) -> Entity {
    cmd.spawn((
        Node {
            border_radius: BorderRadius::MAX,
            border: UiRect::all(px(2)),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..size(diam, diam)
        },
        BorderColor::all(edge),
        BackgroundColor(fill),
        ChildOf(p),
    ))
    .id()
}
pub(super) fn segment(
    cmd: &mut Commands,
    p: Entity,
    art: &Insignia,
    node: Node,
    filled: bool,
    colour: Color,
) {
    let x = if filled { 304. } else { 336. };
    image(
        cmd,
        p,
        node,
        &art.career_marks,
        Rect::new(x, 304., x + 32., 316.),
        colour,
    );
}

pub(super) fn pips(
    cmd: &mut Commands,
    p: Entity,
    count: usize,
    filled: usize,
    w: f32,
    h: f32,
    col: Color,
) {
    let line = group(cmd, p, row(3.));
    for i in 0..count {
        cmd.spawn((
            Node {
                border: UiRect::all(px(1)),
                ..size(w, h)
            },
            BorderColor::all(col.with_alpha(0.7)),
            BackgroundColor(if i < filled { col } else { Color::NONE }),
            ChildOf(line),
        ));
    }
}

#[derive(Component)]
#[require(RelativeCursorPosition)]
pub(crate) struct CareerHint {
    words: String,
    active: bool,
}
pub(super) fn hint(
    cmd: &mut Commands,
    node: Entity,
    words: impl Into<String>,
    action: Option<Action>,
) {
    cmd.entity(node).insert(CareerHint {
        words: words.into(),
        active: action.is_some(),
    });
    if let Some(action) = action {
        cmd.entity(node).insert(action);
    }
}
#[derive(Component)]
pub(crate) struct Tip;
#[derive(Component)]
pub(crate) struct TipText;
pub(super) fn tooltip(cmd: &mut Commands, root: Entity) {
    let tip = cmd
        .spawn((
            Tip,
            Node {
                position_type: PositionType::Absolute,
                width: px(365),
                padding: UiRect::all(px(12)),
                border: UiRect::left(px(3)),
                ..default()
            },
            BorderColor::all(GOLD),
            BackgroundColor(Color::srgb_u8(9, 23, 31)),
            ZIndex(20),
            Visibility::Hidden,
            ChildOf(root),
        ))
        .id();
    let label = text(cmd, tip, "", 15., ink());
    cmd.entity(label).insert(TipText);
}
pub(crate) fn hover(
    mut hints: Query<(&CareerHint, &RelativeCursorPosition, &mut UiTransform)>,
    mut tip: Query<(&mut Node, &mut Visibility), With<Tip>>,
    mut label: Query<&mut Text, With<TipText>>,
    window: Option<Single<&Window>>,
    scale: Option<Res<UiScale>>,
) {
    let (Ok((mut box_node, mut visible)), Ok(mut label), Some(window)) =
        (tip.single_mut(), label.single_mut(), window)
    else {
        return;
    };
    let mut message = None;
    for (hint, cursor, mut xf) in &mut hints {
        let over = cursor.cursor_over();
        let factor = if over && hint.active { 1.025 } else { 1. };
        if xf.scale.x != factor {
            xf.scale = Vec2::splat(factor);
        }
        if over {
            message = Some(&hint.words);
        }
    }
    if let Some(words) = message
        && let Some(mouse) = window.cursor_position()
    {
        let factor = scale.map_or(1., |s| s.0);
        let screen = window.size() / factor;
        let mouse = mouse / factor;
        box_node.left = px((mouse.x + 16.).clamp(0., (screen.x - 378.).max(0.)));
        box_node.top = px(if mouse.y > screen.y * 0.65 {
            (mouse.y - 152.).max(4.)
        } else {
            mouse.y + 24.
        });
        if label.0 != *words {
            label.0 = words.clone();
        }
        *visible = Visibility::Inherited;
    } else {
        *visible = Visibility::Hidden;
    }
}

pub(super) fn backdrop(cmd: &mut Commands, root: Entity) {
    let shade = |a| Color::srgba_u8(4, 12, 18, a);
    for (right, w, h) in [(false, 1190., 665.), (true, 1060., 460.)] {
        let node = group(
            cmd,
            root,
            Node {
                position_type: PositionType::Absolute,
                top: px(0),
                left: if right { auto() } else { px(0) },
                right: if right { px(0) } else { auto() },
                ..size(w, h)
            },
        );
        cmd.entity(node)
            .insert(BackgroundGradient::from(RadialGradient::new(
                if right {
                    UiPosition::TOP_RIGHT
                } else {
                    UiPosition::TOP_LEFT
                },
                RadialGradientShape::Ellipse(px(w), px(h)),
                vec![
                    ColorStop::percent(shade(231), 0.),
                    ColorStop::percent(shade(165), 47.),
                    ColorStop::percent(shade(0), 100.),
                ],
            )));
    }
    let bottom = group(
        cmd,
        root,
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            right: px(0),
            bottom: px(0),
            height: px(465),
            ..default()
        },
    );
    cmd.entity(bottom)
        .insert(BackgroundGradient::from(LinearGradient::to_top(vec![
            ColorStop::percent(shade(248), 0.),
            ColorStop::percent(shade(216), 51.),
            ColorStop::percent(shade(0), 100.),
        ])));
}

pub(super) fn hull(cmd: &mut Commands, root: Entity, art: &Insignia, hull: StartingHull) {
    let panel = group(
        cmd,
        root,
        Node {
            position_type: PositionType::Absolute,
            left: px(56),
            top: px(40),
            width: px(640),
            ..column(0.)
        },
    );
    title::caption(cmd, panel, "CAREER  /  YOUR SHIP");
    let design = hull.design();
    bold(cmd, panel, &art.display_face, &design.name, 64., ink());
    let choices = group(
        cmd,
        panel,
        Node {
            margin: UiRect::top(px(10)),
            ..row(14.)
        },
    );
    for (i, pick) in StartingHull::ALL.into_iter().enumerate() {
        let active = pick == hull;
        let gold = if active { GOLD } else { ink() };
        let left = if active { 300. } else { 0. };
        let plaque = image(
            cmd,
            choices,
            size(300., 106.),
            &art.career_marks,
            Rect::new(left, 192., left + 300., 298.),
            Color::WHITE,
        );
        let title = group(
            cmd,
            plaque,
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(2),
                ..at(15., 12., 252., 53.)
            },
        );
        bold(cmd, title, &art.display_face, pick.name(), 22., gold);
        tags(
            cmd,
            title,
            match pick {
                StartingHull::LightCruiser => &["SPEED", "REACH", "AIR DEFENCE"],
                StartingHull::HeavyDestroyer => &["BRAWLER", "TORPEDOES"],
            },
            12.,
        );
        let shortcut = group(cmd, plaque, at(261., 12., 27., 25.));
        title::keycap(cmd, shortcut, ["A", "S"][i], ink());
        let x = i as f32 * 256.;
        let w = if i == 0 { 150. } else { 130. };
        image(
            cmd,
            plaque,
            at(288. - w, 65., w, 32.),
            &art.career_marks,
            Rect::new(x, 128., x + 256., 192.),
            if active { GOLD } else { pale() },
        );
        let d = pick.design();
        let tubes: Vec<_> = d
            .tube_mounts()
            .iter()
            .map(|t| match t.aim {
                TubeAim::Ahead => "bow",
                TubeAim::Beam => "amidships",
                TubeAim::Astern => "stern",
            })
            .collect();
        let torpedoes = if tubes.is_empty() {
            "None".into()
        } else {
            tubes.join(", ")
        };
        hint(
            cmd,
            plaque,
            format!(
                "{}\n{}\nLength {:.0} m  /  Torpedo tubes {}",
                pick.name(),
                pick.pitch(),
                d.sheet().length,
                torpedoes
            ),
            Some(Action::Vessel(pick)),
        );
    }
    let sheet = design.sheet();
    let speed = knots(sheet.top_speed);
    let reach = MainShell {
        velocity: hull.fittings().velocity,
        ..MainShell::STOCK
    }
    .reach();
    let plate = hull.protection().thickness;
    let bars = group(
        cmd,
        panel,
        Node {
            margin: UiRect::top(px(14)),
            ..column(7.)
        },
    );
    for (label, value, fraction) in [
        ("SPEED", format!("{speed:.0} kn"), speed / 40.),
        ("REACH", format!("{reach:.0} m"), reach / 1500.),
        ("ARMOUR", format!("{plate} in"), plate / 4.),
    ] {
        let line = group(cmd, bars, row(10.));
        let lab = group(cmd, line, size(78., 18.));
        text(cmd, lab, label, 12., pale());
        let ticks = group(cmd, line, row(3.));
        for i in 0..10 {
            let col = if i >= (fraction * 10.).round() as usize {
                Color::srgba_u8(213, 224, 215, 36)
            } else if fraction < 0.31 {
                Color::srgb_u8(217, 101, 76)
            } else {
                GOLD
            };
            segment(cmd, ticks, art, size(28., 12.), true, col);
        }
        let value_box = group(
            cmd,
            line,
            Node {
                width: px(64),
                justify_content: JustifyContent::FlexEnd,
                ..row(0.)
            },
        );
        text(cmd, value_box, value, 14., ink());
    }
    let grows = group(
        cmd,
        panel,
        Node {
            margin: UiRect::top(px(17)),
            ..row(10.)
        },
    );
    text(cmd, grows, "GROWS INTO", 12., pale());
    let icons = if hull == StartingHull::LightCruiser {
        [Mark::Gun, Mark::Radar, Mark::Sight, Mark::Range]
    } else {
        [Mark::Torpedo, Mark::Gun, Mark::Shield, Mark::Bombardment]
    };
    for (icon, words) in icons.into_iter().zip(hull.line()) {
        let medal = round(cmd, grows, 40., GOLD.with_alpha(0.65), NAVY);
        mark(cmd, medal, art, icon, 21., GOLD);
        hint(cmd, medal, *words, None);
    }
}

/// The icon a post wears on its seat and on every officer card for it, so a card and the
/// seat it fits read as a pair at a glance.
pub(super) fn post_mark(post: &shipvivor_campaign::crew::Post) -> Mark {
    match post.id.as_str() {
        "gunnery" => Mark::Gun,
        "signals" => Mark::Radar,
        "engineering" => Mark::Wheel,
        "damage_control" => Mark::Repair,
        "liaison" => Mark::Plane,
        _ => Mark::Star,
    }
}

pub(super) fn skill_mark(skill: Skill) -> Mark {
    use Skill::*;
    match skill {
        Renown => Mark::Clock,
        Lucky => Mark::Star,
        Reputation | DrilledParty => Mark::Shield,
        Provisioner | Quartermaster => Mark::Crate,
        OldHand => Mark::Experience,
        RatePlot | ForcedDraught => Mark::Plot,
        RadarOperator | TargetIdentification => Mark::Radar,
        SpottingCorrections | FallOfShot => Mark::Sight,
        RangeBoost => Mark::Range,
        BomberStrike | FighterCover => Mark::Plane,
        ReconFlight => Mark::Eye,
        GunFury | FleetGunfire => Mark::Gun,
        Shoring | SecondRepairCrew | Counterflooding => Mark::Repair,
        SteamHeld | SmokeScreen | HardOver => Mark::Wheel,
    }
}

fn brief(skill: Skill, b: &SkillBook, tier: u8) -> String {
    let n = |key| b.number(tier, key);
    match skill {
        Skill::Quartermaster => format!("+{} yard pts", n("points")),
        Skill::Renown => format!("+{} s clock", n("seconds")),
        Skill::Lucky => format!("{:.0}% hits glance", 100. * n("glance")),
        Skill::OldHand => format!("+{:.0}% experience", 100. * n("experience")),
        Skill::Reputation => format!("{:.0}% rarer hands", 100. * n("lean")),
        Skill::Provisioner => format!("+{:.0}% salvage repair", 100. * n("repair")),
        _ => b.tier(tier).text.clone(),
    }
}

pub(super) fn captain(
    cmd: &mut Commands,
    root: Entity,
    art: &Insignia,
    book: &CareerBook,
    wardroom: &Wardroom,
    paint: Option<&crate::captain::CaptainArt>,
) {
    let Some(picked) = wardroom.captains.get(book.captain) else {
        return;
    };
    let in_command = book.roster.get(&picked.id);
    let panel = group(
        cmd,
        root,
        Node {
            position_type: PositionType::Absolute,
            right: px(56),
            top: px(35),
            width: px(668),
            align_items: AlignItems::FlexEnd,
            ..column(3.)
        },
    );
    let faces = group(
        cmd,
        panel,
        Node {
            align_items: AlignItems::FlexEnd,
            ..row(12.)
        },
    );
    let rank = wardroom.ladder.last().map_or("Capt.", |r| r.short.as_str());
    for (i, c) in wardroom
        .captains
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != book.captain)
        .chain(std::iter::once((book.captain, picked)))
    {
        let active = i == book.captain;
        let diameter = if active { 92. } else { 62. };
        let slot = group(
            cmd,
            faces,
            Node {
                align_items: AlignItems::Center,
                ..column(0.)
            },
        );
        let circle = round(
            cmd,
            slot,
            diameter,
            if active {
                GOLD
            } else {
                pale().with_alpha(0.70)
            },
            NAVY,
        );
        if let Some(paint) = paint {
            let (tex, rect) = paint.portrait(&c.id);
            image(
                cmd,
                circle,
                Node {
                    border_radius: BorderRadius::MAX,
                    ..size(diameter - 6., diameter - 6.)
                },
                &tex,
                rect,
                if active {
                    Color::WHITE
                } else {
                    Color::srgb(0.68, 0.72, 0.73)
                },
            );
        } else {
            bold(
                cmd,
                circle,
                &art.display_face,
                c.name.chars().next().unwrap_or('?').to_string(),
                24.,
                ink(),
            );
        }
        let key = group(
            cmd,
            slot,
            Node {
                margin: UiRect::top(px(-10)),
                ..row(0.)
            },
        );
        title::keycap(cmd, key, &(i + 1).to_string(), ink());
        hint(
            cmd,
            slot,
            format!("{rank} {}\n{}\n{}", c.name, c.bio, c.best_at),
            Some(Action::PickCaptain(i)),
        );
    }
    let name = bold(
        cmd,
        panel,
        &art.display_face,
        format!("{rank} {}", picked.name),
        34.,
        ink(),
    );
    let record = in_command.map_or("A new career".to_string(), |c| {
        format!("{} runs / {} wins / {} stars", c.runs, c.wins, c.stars)
    });
    hint(
        cmd,
        name,
        format!("{}\n{}\n{record}", picked.bio, picked.best_at),
        None,
    );
    text(cmd, panel, picked.epithet.to_uppercase(), 13., GOLD);
    let wallet = group(
        cmd,
        panel,
        Node {
            margin: UiRect::top(px(5)),
            ..row(8.)
        },
    );
    let coin = round(cmd, wallet, 36., GOLD, GOLD);
    let balance = in_command.map_or(0, |c| c.points);
    bold(
        cmd,
        coin,
        &art.display_face,
        balance.to_string(),
        if balance > 99 { 11. } else { 15. },
        PRINT,
    );
    text(cmd, wallet, "career points", 13., ink());
    if let Some((_, n)) = book.last_banked.as_ref().filter(|(id, _)| *id == picked.id) {
        hint(
            cmd,
            wallet,
            format!("{n} career points earned last run"),
            None,
        );
    }
    let skills = group(
        cmd,
        panel,
        Node {
            margin: UiRect::top(px(8)),
            justify_content: JustifyContent::FlexEnd,
            flex_wrap: FlexWrap::Wrap,
            row_gap: px(5),
            ..row(12.)
        },
    );
    for (i, &(skill, tier)) in in_command
        .map_or(picked.skills.as_slice(), |c| c.skills.as_slice())
        .iter()
        .enumerate()
    {
        let b = wardroom.skill(skill);
        let chip = cmd
            .spawn((
                Node {
                    height: px(60),
                    padding: UiRect::axes(px(8), px(5)),
                    border: UiRect::all(px(1)),
                    border_radius: BorderRadius::px(30., 5., 5., 30.),
                    ..row(9.)
                },
                BorderColor::all(GOLD.with_alpha(0.35)),
                BackgroundColor(NAVY),
                ChildOf(skills),
            ))
            .id();
        let medal = round(cmd, chip, 43., GOLD.with_alpha(0.75), NAVY);
        mark(cmd, medal, art, skill_mark(skill), 24., GOLD);
        let info = group(cmd, chip, column(2.));
        bold(cmd, info, &art.display_face, &b.name, 17., ink());
        text(cmd, info, brief(skill, b, tier), 12., pale());
        let cost = in_command.and_then(|c| c.next_cost(skill, wardroom));
        let mut info = format!(
            "{} / Tier {tier}/{}\n{}",
            b.name,
            b.tiers.len(),
            b.tier(tier).text
        );
        let mut action = None;
        if let Some(cost) = cost {
            let can = cost <= balance;
            let tint = if can { GOLD } else { pale().with_alpha(0.65) };
            let raise = cmd
                .spawn((
                    Node {
                        border: UiRect::all(px(1)),
                        padding: UiRect::axes(px(6), px(4)),
                        ..row(5.)
                    },
                    BorderColor::all(tint),
                    ChildOf(chip),
                ))
                .id();
            text(cmd, raise, format!("RAISE {cost}"), 12., tint);
            if let Some(key) = ["Q", "W", "E"].get(i) {
                title::keycap(cmd, raise, key, tint);
            }
            info.push_str(&format!(
                "\nNext tier for {cost} points / {}",
                b.tier(tier + 1).text
            ));
            if can {
                action = Some(Action::Raise(i));
            }
        }
        hint(cmd, chip, info, action);
    }
}

pub(super) fn sail(cmd: &mut Commands, root: Entity, face: &Handle<Font>, art: &Insignia) {
    let panel = group(
        cmd,
        root,
        Node {
            position_type: PositionType::Absolute,
            right: px(56),
            bottom: px(40),
            align_items: AlignItems::FlexEnd,
            ..column(12.)
        },
    );
    let go = image(
        cmd,
        panel,
        size(300., 74.),
        &art.career_marks,
        Rect::new(0., 300., 300., 374.),
        Color::WHITE,
    );
    let label = group(
        cmd,
        go,
        Node {
            padding: UiRect::horizontal(px(22)),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::SpaceBetween,
            ..size(300., 74.)
        },
    );
    bold(cmd, label, face, "Set sail", 32., PRINT);
    title::keycap(cmd, label, "ENTER", PRINT);
    hint(
        cmd,
        go,
        "Sail with this captain, hull and crew.",
        Some(Action::Launch),
    );
    let back = group(cmd, panel, row(8.));
    title::keycap(cmd, back, "ESC", ink());
    text(cmd, back, "Back to title", 13., ink());
    hint(
        cmd,
        back,
        "Return to the title screen.",
        Some(Action::Title),
    );
}
