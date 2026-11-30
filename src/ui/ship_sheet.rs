//! The pause screen's ship sheet: Breakwater as the run has built her. Her hull, level
//! and purse along the top, her headline figures as bars that show what the run added
//! to her stock ship, her armament as icons with counts, every fitting she carries as
//! a chip with its ranks, and the captain in command.
use super::*;
use crate::{captain::CaptainArt, cards, crew_book::CrewBook, insignia::Insignia};
use shipvivor_shipyard::Component;

/// The sheet's width on the pause screen: three fitting chips abreast.
pub(super) const WIDTH: f32 = 900.;
const CHIP: f32 = 292.;
/// Segments in a figure's bar.
const SEGMENTS: usize = 14;
/// A chip shows its ranks as pips up to this many, and as a count past it.
const MOST_PIPS: u16 = 8;

/// Her stock ship's share of a bar, and the ranks she started the run with.
fn stock_ink() -> Color {
    Color::srgb_u8(140, 122, 82)
}
fn empty_ink() -> Color {
    Color::srgba_u8(213, 224, 215, 30)
}
fn chip_fill() -> Color {
    Color::srgba_u8(29, 52, 60, 200)
}

pub(super) fn show(
    cmd: &mut Commands,
    parent: Entity,
    run: &Campaign,
    battle: &Encounter,
    art: &Insignia,
    captain: &CaptainArt,
    crew: Option<&CrewBook>,
) {
    let sheet = cmd
        .spawn((
            Node {
                width: px(WIDTH),
                flex_shrink: 0.,
                ..column(14.)
            },
            ChildOf(parent),
        ))
        .id();
    header(cmd, sheet, run, art);
    figures(cmd, sheet, run, battle);
    armament(cmd, sheet, run, battle, art);
    fittings(cmd, sheet, run, art);
    if let Some(aboard) = &run.captain {
        in_command(cmd, sheet, aboard, art, captain, crew);
    }
}

fn row(cmd: &mut Commands, parent: Entity, gap: f32) -> Entity {
    cmd.spawn((
        Node {
            column_gap: px(gap),
            align_items: AlignItems::Center,
            ..default()
        },
        ChildOf(parent),
    ))
    .id()
}
fn caption(cmd: &mut Commands, parent: Entity, words: impl Into<String>) {
    text(cmd, parent, words, 12., pale());
}
fn icon(cmd: &mut Commands, parent: Entity, image: Handle<Image>, size: f32, tint: Color) {
    cmd.spawn((
        ImageNode::new(image).with_color(tint),
        Node {
            width: px(size),
            height: px(size),
            flex_shrink: 0.,
            ..default()
        },
        ChildOf(parent),
    ));
}
/// A thin gauge `width` across, filled to `fill` of it.
fn gauge(cmd: &mut Commands, parent: Entity, width: f32, fill: f32, ink: Color) {
    let track = cmd
        .spawn((
            Node {
                width: px(width),
                height: px(8),
                ..default()
            },
            BackgroundColor(empty_ink()),
            ChildOf(parent),
        ))
        .id();
    cmd.spawn((
        Node {
            width: percent(100. * fill.clamp(0., 1.)),
            height: percent(100),
            ..default()
        },
        BackgroundColor(ink),
        ChildOf(track),
    ));
}

/// Her name in the display face, her line, hull class and level, then how she stands:
/// hull, experience to the next level, yard points banked and the run's stars.
fn header(cmd: &mut Commands, sheet: Entity, run: &Campaign, art: &Insignia) {
    let name = text(cmd, sheet, run.ship.design().name.clone(), 40., ink());
    cmd.entity(name)
        .insert(TextFont::from_font_size(40.).with_font(art.display_face.clone()));
    text(
        cmd,
        sheet,
        format!(
            "{}   /   {} hull   /   Level {}",
            run.hull.name(),
            run.class_name(run.beam_class()),
            run.level
        ),
        16.,
        brass(),
    );
    let standing = row(cmd, sheet, 26.);
    let hull = row(cmd, standing, 8.);
    icon(cmd, hull, art.hull.clone(), 16., pale());
    let percent = run.hull_percent();
    let health = if percent >= 70 {
        Color::srgb_u8(126, 240, 160)
    } else if percent >= 40 {
        brass()
    } else {
        Color::srgb_u8(255, 122, 102)
    };
    gauge(cmd, hull, 110., f32::from(percent) / 100., health);
    text(cmd, hull, format!("Hull {percent}%"), 14., ink());

    let level = row(cmd, standing, 8.);
    let due = run.next_level_xp().max(1);
    gauge(
        cmd,
        level,
        110.,
        run.experience as f32 / due as f32,
        brass(),
    );
    text(
        cmd,
        level,
        format!("{} / {due} to level {}", run.experience, run.level + 1),
        14.,
        ink(),
    );

    if !run.is_exercise() {
        let purse = row(cmd, standing, 6.);
        icon(cmd, purse, art.order.clone(), 16., brass());
        text(
            cmd,
            purse,
            format!("{} pts banked", run.points()),
            14.,
            ink(),
        );
        let stars = row(cmd, standing, 6.);
        icon(cmd, stars, art.star.clone(), 16., brass());
        text(
            cmd,
            stars,
            format!("{} run stars", run.previous_stars + run.stars()),
            14.,
            ink(),
        );
    }
}

/// One headline figure as a segmented bar: her stock ship's share in dull gold, what the
/// run has added to it in brass.
fn bar(cmd: &mut Commands, parent: Entity, label: &str, value: String, stock: f32, now: f32) {
    let line = row(cmd, parent, 12.);
    let name = cmd
        .spawn((
            Node {
                width: px(80),
                ..default()
            },
            ChildOf(line),
        ))
        .id();
    caption(cmd, name, label);
    let segments = cmd
        .spawn((
            Node {
                column_gap: px(3),
                ..default()
            },
            ChildOf(line),
        ))
        .id();
    let lit = |share: f32| (share.clamp(0., 1.) * SEGMENTS as f32).round() as usize;
    let (base, all) = (lit(stock.min(now)), lit(now).max(1));
    for i in 0..SEGMENTS {
        let ink = if i < base {
            stock_ink()
        } else if i < all {
            brass()
        } else {
            empty_ink()
        };
        cmd.spawn((
            Node {
                width: px(24),
                height: px(12),
                border_radius: BorderRadius::all(px(2)),
                ..default()
            },
            BackgroundColor(ink),
            ChildOf(segments),
        ));
    }
    text(cmd, line, value, 15., ink());
}

/// The four figures that say most about how she fights, each against her stock ship's.
fn figures(cmd: &mut Commands, sheet: Entity, run: &Campaign, battle: &Encounter) {
    let block = cmd.spawn((column(6.), ChildOf(sheet))).id();
    let stock = run.hull.fittings();
    let stock_design = run.hull.design();
    let speed = |top: f32, f: Fittings| knots(top) * f.speed_factor();
    let (was, now) = (
        speed(stock_design.sheet().top_speed, stock),
        speed(run.ship.design().sheet().top_speed, run.fittings),
    );
    bar(
        cmd,
        block,
        "SPEED",
        format!("{now:.0} kn"),
        was / 40.,
        now / 40.,
    );

    let reach = crate::minimap::main_reach(run, battle);
    let stock_reach = stock.round().reach();
    bar(
        cmd,
        block,
        "REACH",
        format!("{reach:.0} m"),
        stock_reach / 2400.,
        reach / 2400.,
    );

    let plate = |f: Fittings| f.protection(run.hull.protection()).thickness;
    let (was, now) = (plate(stock), plate(run.fittings));
    bar(
        cmd,
        block,
        "ARMOUR",
        format!("{now:.1} in"),
        was / 12.,
        now / 12.,
    );

    let (was, now) = (cards::piercing(stock), cards::piercing(run.fittings));
    bar(
        cmd,
        block,
        "PIERCES",
        format!("{now:.1} in"),
        was / 18.,
        now / 18.,
    );
}

/// What she carries, as icons with counts: the main battery first, then whatever else
/// she mounts.
fn armament(cmd: &mut Commands, sheet: Entity, run: &Campaign, battle: &Encounter, art: &Insignia) {
    let shelf = cmd
        .spawn((
            Node {
                flex_wrap: FlexWrap::Wrap,
                column_gap: px(10),
                row_gap: px(8),
                ..default()
            },
            ChildOf(sheet),
        ))
        .id();
    let item = |cmd: &mut Commands, image: Handle<Image>, title: &str, detail: String| {
        let chip = cmd
            .spawn((
                Node {
                    padding: UiRect::axes(px(10), px(6)),
                    column_gap: px(9),
                    align_items: AlignItems::Center,
                    border: UiRect::left(px(2)),
                    ..default()
                },
                BackgroundColor(chip_fill()),
                BorderColor::all(trim()),
                ChildOf(shelf),
            ))
            .id();
        icon(cmd, chip, image, 26., ink());
        let words = cmd.spawn((column(1.), ChildOf(chip))).id();
        caption(cmd, words, title);
        text(cmd, words, detail, 14., ink());
    };

    let design = run.ship.design();
    let stations = design.gun_stations();
    if !stations.is_empty() {
        let fitted: Vec<Fittings> = (stations.iter())
            .map(|station| run.fittings.for_station(station))
            .collect();
        let barrels: usize = (stations.iter())
            .map(|station| station.gunhouse.barrels.count())
            .sum();
        let span = |values: Vec<f32>, unit: &str, places: usize| {
            let low = values.iter().copied().fold(f32::INFINITY, f32::min);
            let high = values.iter().copied().fold(0., f32::max);
            if (high - low).abs() < 0.05 {
                format!("{low:.places$} {unit}")
            } else {
                format!("{low:.places$}-{high:.places$} {unit}")
            }
        };
        let bores = span(
            fitted.iter().map(|f| f32::from(f.calibre())).collect(),
            "in",
            0,
        );
        let reloads = span(fitted.iter().map(Fittings::reload).collect(), "s", 1);
        // "2 twin turrets" where every turret carries the same, else the barrels all told.
        let layout = stations[0].gunhouse.barrels;
        let alike = (stations.iter()).all(|station| station.gunhouse.barrels == layout);
        let plural = if stations.len() == 1 { "" } else { "s" };
        let turrets = if alike {
            let kind = ["single", "twin", "triple", "quad"][layout.count().clamp(1, 4) - 1];
            format!("{} {kind} turret{plural}", stations.len())
        } else {
            format!("{} turret{plural}, {barrels} barrels", stations.len())
        };
        item(
            cmd,
            art.turret.clone(),
            "MAIN BATTERY",
            format!("{turrets}   {bores}   {reloads}"),
        );
    }
    let f = run.fittings;
    let deck = f.secondaries();
    if !battle.wing_guns().is_empty() {
        let bore = if deck.bore.fract() == 0. {
            format!("{:.0}", deck.bore)
        } else {
            format!("{:.1}", deck.bore)
        };
        let twin = if deck.barrels > 1 { ", twin" } else { "" };
        item(
            cmd,
            art.fitting(Card::MoreSecondaries),
            "DECK GUNS",
            format!("{} a side   {bore} in{twin}", deck.per_side),
        );
    }
    let houses = f.gunhouses();
    if houses.per_side > 0 {
        item(
            cmd,
            art.fitting(Card::SecondaryTurrets),
            "SECONDARIES",
            format!("{} a side   {} in", houses.per_side, houses.bore),
        );
    }
    let flak = f.anti_air();
    if flak.mounts > 0 {
        let kind = if f.ciws > 0 { "CIWS" } else { "mounts" };
        item(
            cmd,
            art.fitting(Card::MoreAntiAir),
            "ANTI-AIR",
            format!("{} {kind}", flak.mounts),
        );
    }
    let count = |part: Component| design.count(part);
    let racks = count(Component::TorpedoRack);
    if racks > 0 {
        item(
            cmd,
            art.tubes.clone(),
            "TORPEDOES",
            format!("{racks} {}", if racks == 1 { "set" } else { "sets" }),
        );
    }
    let craft = f.strike_craft();
    if count(Component::MissileRack) > 0 {
        item(
            cmd,
            art.missile.clone(),
            "MISSILES",
            format!("{} launchers x {}", craft.launchers, craft.salvo),
        );
    }
    let catapults = count(Component::Catapult);
    if catapults > 0 {
        item(
            cmd,
            art.floatplane.clone(),
            "FLOATPLANES",
            format!("{catapults}   {} bombs", craft.bombs),
        );
    }
    if count(Component::Bombard) > 0 {
        item(
            cmd,
            art.fitting(Card::BombardShells),
            "BOMBARD",
            format!("{}", count(Component::Bombard)),
        );
    }
}

/// Every fitting she carries, grouped by what it works on: its icon, its name, and its
/// ranks as pips, those she sailed with dull and those the run gave her bright.
fn fittings(cmd: &mut Commands, sheet: Entity, run: &Campaign, art: &Insignia) {
    let design = run.ship.design();
    let stock = run.hull.fittings();
    let stock_design = run.hull.design();
    let protection = run.hull.protection();
    let mut carried: Vec<(usize, Card, cards::Face, u16)> = (Card::ALL.into_iter())
        .filter(|card| {
            card.legend().is_none()
                && !matches!(card, Card::Shells | Card::TripleTurrets | Card::QuadTurrets)
        })
        .filter_map(|card| {
            let face = cards::face(card, run.fittings, design, protection);
            let (ranks, _) = face.rank();
            if ranks == 0 {
                return None;
            }
            let (sailed, _) = cards::face(card, stock, &stock_design, protection).rank();
            Some((face.kind_order(), card, face, sailed.min(ranks)))
        })
        .collect();
    carried.sort_by_key(|(order, ..)| *order);
    let gained: u16 = (carried.iter())
        .map(|(_, _, face, sailed)| face.rank().0 - sailed)
        .sum();

    let heading = row(cmd, sheet, 12.);
    text(cmd, heading, "FITTINGS", 14., ink());
    caption(
        cmd,
        heading,
        match gained {
            0 => "as she sailed".to_string(),
            1 => "1 rank fitted this run".to_string(),
            n => format!("{n} ranks fitted this run"),
        },
    );
    if carried.is_empty() {
        caption(cmd, sheet, "None yet: every level deals a hand of them.");
        return;
    }
    let grid = cmd
        .spawn((
            Node {
                flex_wrap: FlexWrap::Wrap,
                column_gap: px(8),
                row_gap: px(6),
                margin: UiRect::top(px(-6)),
                ..default()
            },
            ChildOf(sheet),
        ))
        .id();
    for (_, card, face, sailed) in carried {
        let (ranks, most) = face.rank();
        let new = ranks > sailed;
        let chip = cmd
            .spawn((
                Node {
                    width: px(CHIP),
                    height: px(34),
                    padding: UiRect::axes(px(8), px(4)),
                    column_gap: px(8),
                    align_items: AlignItems::Center,
                    border: UiRect::left(px(2)),
                    ..default()
                },
                BackgroundColor(chip_fill()),
                BorderColor::all(if new { brass() } else { trim() }),
                ChildOf(grid),
            ))
            .id();
        icon(cmd, chip, art.fitting(card), 24., ink());
        let name = cmd
            .spawn((
                Node {
                    flex_grow: 1.,
                    min_width: px(0),
                    ..default()
                },
                ChildOf(chip),
            ))
            .id();
        text(cmd, name, face.name, 13., ink());
        ranks_shown(cmd, chip, sailed, ranks, most);
    }
}

/// A fitting's ranks: a pip each, dull for those she sailed with and bright for those
/// gained, then hollow ones up to her limit. A long ladder is a count instead.
fn ranks_shown(cmd: &mut Commands, chip: Entity, sailed: u16, ranks: u16, most: Option<u16>) {
    let most = most.unwrap_or(ranks).max(ranks);
    if most > MOST_PIPS {
        let ink = if ranks > sailed { brass() } else { pale() };
        let words = if most > ranks {
            format!("{ranks}/{most}")
        } else {
            format!("x{ranks}")
        };
        text(cmd, chip, words, 13., ink);
        return;
    }
    let pips = cmd
        .spawn((
            Node {
                column_gap: px(2),
                flex_shrink: 0.,
                ..default()
            },
            ChildOf(chip),
        ))
        .id();
    for i in 0..most {
        let ink = if i < sailed {
            stock_ink()
        } else if i < ranks {
            brass()
        } else {
            empty_ink()
        };
        cmd.spawn((
            Node {
                width: px(6),
                height: px(13),
                border_radius: BorderRadius::all(px(1)),
                ..default()
            },
            BackgroundColor(ink),
            ChildOf(pips),
        ));
    }
}

/// The career captain in command: face, name, and the skills they bring to the ship.
fn in_command(
    cmd: &mut Commands,
    sheet: Entity,
    aboard: &shipvivor_campaign::CaptainAboard,
    art: &Insignia,
    captain: &CaptainArt,
    crew: Option<&CrewBook>,
) {
    let line = row(cmd, sheet, 14.);
    let (faces, cell) = captain.portrait(&aboard.id);
    let frame = cmd
        .spawn((
            Node {
                width: px(58),
                height: px(58),
                flex_shrink: 0.,
                border: UiRect::all(px(1)),
                overflow: Overflow::clip(),
                ..default()
            },
            BorderColor::all(Color::srgb_u8(152, 131, 87)),
            ChildOf(line),
        ))
        .id();
    cmd.spawn((
        ImageNode {
            image: faces,
            rect: Some(cell),
            ..default()
        },
        Node {
            width: percent(100),
            height: percent(100),
            ..default()
        },
        ChildOf(frame),
    ));
    let words = cmd.spawn((column(3.), ChildOf(line))).id();
    caption(cmd, words, "IN COMMAND");
    let name = text(cmd, words, aboard.name.clone(), 20., ink());
    cmd.entity(name)
        .insert(TextFont::from_font_size(20.).with_font(art.display_face.clone()));
    let skills: Vec<String> = (aboard.skills.iter())
        .map(|&(skill, tier)| {
            let name = crew.map_or_else(
                || format!("{skill:?}"),
                |book| book.wardroom.skill(skill).name.clone(),
            );
            format!("{name} {}", roman(tier))
        })
        .collect();
    if !skills.is_empty() {
        text(cmd, words, skills.join("   /   "), 13., pale());
    }
}

fn roman(tier: u8) -> &'static str {
    ["I", "II", "III", "IV", "V", "VI"]
        .get(usize::from(tier.max(1)) - 1)
        .copied()
        .unwrap_or("VI")
}
