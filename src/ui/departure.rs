//! The chart of anchorages a run opens on: three strips side by side, one a patrol, each
//! with a sketch of the waters the run's seed charts there, the ships moored in them and,
//! at its foot, how hard it runs. The three are billed against a stock ship with no crew,
//! always moderate, challenging and impossible from left to right, and a career's
//! upgrades ease every one of them a level at a time (see [`shipvivor_campaign::easing`]).
use super::{Action, action, brass, ink, navy, pale, text, trim};
use crate::career::CareerBook;
use crate::crew_book::CrewBook;
use crate::state::{Campaign, Screen};
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    ui::RelativeCursorPosition,
};
use shipvivor_campaign::{EASING, Exit, OPENINGS, Threat, easing, openings};
use shipvivor_encounter::EnemyClass;
use sketch::{SKETCH, Sounding};
use tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Transform};

mod sketch;

/// The page, taken down whenever it is drawn again.
#[derive(Component)]
pub struct DeparturePage;
/// A patrol's strip, which sails it when clicked.
#[derive(Component)]
pub struct Strip;

/// Logical width of the page at a UI scale of one, and the height it needs.
pub const PAGE_WIDTH: f32 = 1220.;
pub const PAGE_HEIGHT: f32 = 1010.;
/// Pixels across and down a ship's silhouette, and the share of its width the heaviest
/// class fills.
const PROFILE: (u32, u32) = (240, 52);

type Ink = [u8; 4];
const SILHOUETTE: Ink = [222, 230, 214, 255];

/// The ink a threat is printed in, from an easy patrol to an impossible one.
fn threat_ink(threat: Threat) -> Color {
    match threat {
        Threat::Easy => Color::srgb_u8(126, 204, 146),
        Threat::Moderate => Color::srgb_u8(226, 196, 112),
        Threat::Challenging => Color::srgb_u8(240, 146, 84),
        Threat::Difficult => Color::srgb_u8(236, 104, 84),
        Threat::Impossible => Color::srgb_u8(214, 52, 74),
    }
}

/// Draw the page on show, again whenever the run seed, the career's upgrades or the crew
/// data change, and take it down on leaving.
#[allow(clippy::too_many_arguments)]
pub fn draw(
    mut cmd: Commands,
    run: Res<Campaign>,
    book: Option<Res<CareerBook>>,
    crew: Option<Res<CrewBook>>,
    art: Option<Res<crate::insignia::Insignia>>,
    mut images: ResMut<Assets<Image>>,
    pages: Query<Entity, With<DeparturePage>>,
    mut last: Local<Option<(u64, Option<u32>)>>,
    mut sketches: Local<Option<(u64, [(Handle<Image>, Vec<Sounding>); 3])>>,
    mut profiles: Local<Vec<(EnemyClass, Handle<Image>)>>,
) {
    let showing = run.screen() == Screen::Departure;
    let upgrades = career_upgrades(&run, book.as_deref(), crew.as_deref());
    let key = showing.then_some((run.seed, upgrades));
    if *last == key && !crew.as_ref().is_some_and(|c| c.is_changed()) {
        return;
    }
    *last = key;
    for page in &pages {
        cmd.entity(page).despawn();
    }
    let Some(art) = art.filter(|_| showing) else {
        *sketches = None;
        return;
    };
    let face = &art.display_face;
    let exits = openings(run.seed);
    if sketches.as_ref().is_none_or(|(seed, _)| *seed != run.seed) {
        let drawn = exits.map(|exit| {
            let chart = shipvivor_sim::Sector::sailed(&exit).charted(run.seed).chart;
            let (pixmap, soundings) = sketch::sketch(&chart);
            (images.add(image_of(pixmap)), soundings)
        });
        *sketches = Some((run.seed, drawn));
    }
    let maps = sketches
        .as_ref()
        .map(|(_, maps)| maps.clone())
        .unwrap_or_default();
    let steps = upgrades.map_or(0, easing);

    let root = cmd
        .spawn((
            DeparturePage,
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                top: px(0),
                width: percent(100),
                height: percent(100),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
        ))
        .id();
    let panel = cmd
        .spawn((
            Node {
                width: px(PAGE_WIDTH),
                max_width: percent(96),
                padding: UiRect::axes(px(26), px(22)),
                border: UiRect::top(px(3)),
                flex_direction: FlexDirection::Column,
                row_gap: px(14),
                ..default()
            },
            BorderColor::all(brass()),
            BackgroundColor(navy()),
            ChildOf(root),
        ))
        .id();
    let header = cmd
        .spawn((
            Node {
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::FlexEnd,
                ..default()
            },
            ChildOf(panel),
        ))
        .id();
    cmd.spawn((
        Text::new("First patrol"),
        TextFont::from_font_size(36.).with_font(face.clone()),
        TextColor(Color::srgb_u8(249, 244, 221)),
        ChildOf(header),
    ));
    text(
        &mut cmd,
        header,
        "Choose your anchorage   [1] [2] [3]",
        18.,
        brass(),
    );
    let row = cmd
        .spawn((
            Node {
                column_gap: px(18),
                align_items: AlignItems::Stretch,
                ..default()
            },
            ChildOf(panel),
        ))
        .id();
    for (i, exit) in exits.iter().enumerate() {
        let billed = OPENINGS[i];
        let fleet = exit.stage.fleet();
        let ships: Vec<(EnemyClass, Handle<Image>, usize)> = (shipvivor_sim::outlook::moored(exit)
            .into_iter())
        .map(|(class, n)| (class, profile(&mut profiles, &mut images, class), n))
        .collect();
        strip(
            &mut cmd,
            row,
            face,
            (i, exit),
            (art.fleet(fleet), maps[i].clone()),
            &ships,
            (billed, steps, upgrades),
        );
    }
    let foot = cmd
        .spawn((
            Node {
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            },
            ChildOf(panel),
        ))
        .id();
    text(
        &mut cmd,
        foot,
        "Rated for a stock ship with no crew. Your captain's and officers' upgrades ease every patrol.",
        14.,
        pale(),
    );
    action(
        &mut cmd,
        foot,
        Some(Action::Title),
        "Back to title     [Esc]",
        "",
        false,
    );
}

/// Upgrades the career sailing this run has won, or `None` for a run with no career.
fn career_upgrades(
    run: &Campaign,
    book: Option<&CareerBook>,
    crew: Option<&CrewBook>,
) -> Option<u32> {
    let id = &run.career.as_ref()?.captain.id;
    let career = book?.roster.get(id)?;
    Some(career.upgrades(&crew?.wardroom))
}

/// One patrol's strip: its number and name, its waters, what holds them and how hard it
/// runs.
fn strip(
    cmd: &mut Commands,
    row: Entity,
    face: &Handle<Font>,
    (i, exit): (usize, &Exit),
    (badge, (map, soundings)): (Handle<Image>, (Handle<Image>, Vec<Sounding>)),
    ships: &[(EnemyClass, Handle<Image>, usize)],
    (billed, steps, upgrades): (Threat, u32, Option<u32>),
) {
    let threat = billed.eased(steps);
    let stage = exit.stage;
    let sector = shipvivor_sim::Sector::sailed(exit);
    let card = cmd
        .spawn((
            Strip,
            Action::Depart(stage),
            RelativeCursorPosition::default(),
            Node {
                flex_basis: px(0),
                flex_grow: 1.,
                min_width: px(0),
                flex_direction: FlexDirection::Column,
                row_gap: px(10),
                padding: UiRect::all(px(14)),
                border: UiRect {
                    top: px(5),
                    ..UiRect::all(px(1))
                },
                ..default()
            },
            BackgroundColor(super::button_color(false)),
            BorderColor {
                top: threat_ink(threat),
                ..BorderColor::all(trim())
            },
            ChildOf(row),
        ))
        .id();

    // The number key and the name.
    let title = cmd
        .spawn((
            Node {
                column_gap: px(10),
                align_items: AlignItems::Center,
                ..default()
            },
            ChildOf(card),
        ))
        .id();
    let disc = cmd
        .spawn((
            Node {
                width: px(30),
                height: px(30),
                border_radius: BorderRadius::MAX,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                flex_shrink: 0.,
                ..default()
            },
            BackgroundColor(ink()),
            ChildOf(title),
        ))
        .id();
    cmd.spawn((
        Text::new(format!("{}", i + 1)),
        TextFont::from_font_size(18.).with_font(face.clone()),
        TextColor(Color::srgb_u8(13, 32, 42)),
        ChildOf(disc),
    ));
    cmd.spawn((
        Text::new(stage.mission().name),
        TextFont::from_font_size(24.).with_font(face.clone()),
        TextColor(ink()),
        ChildOf(title),
    ));

    // The waters, sketched from the chart the run seed draws for them, with the depth
    // printed small in fathoms here and there.
    let sea = cmd
        .spawn((
            ImageNode::new(map),
            Node {
                width: percent(100),
                aspect_ratio: Some(SKETCH.0 as f32 / SKETCH.1 as f32),
                border: UiRect::all(px(1)),
                ..default()
            },
            BorderColor::all(trim()),
            ChildOf(card),
        ))
        .id();
    for sounding in soundings {
        // A box centred on the sounding, wider than any figure, to centre it in.
        let room = cmd
            .spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: percent(sounding.at.x * 100.),
                    top: percent(sounding.at.y * 100.),
                    width: px(40),
                    height: px(14),
                    margin: UiRect::new(px(-20), px(0), px(-7), px(0)),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                ChildOf(sea),
            ))
            .id();
        text(
            cmd,
            room,
            sounding.fathoms.to_string(),
            11.,
            Color::srgba_u8(22, 75, 80, 230),
        );
    }
    text(
        cmd,
        card,
        format!("{} min.  {}.", stage.mission().minutes, sector.note()),
        14.,
        pale(),
    );

    // What holds them: the fleet, then each class moored, heaviest first.
    let held = cmd
        .spawn((
            Node {
                column_gap: px(8),
                align_items: AlignItems::Center,
                ..default()
            },
            ChildOf(card),
        ))
        .id();
    cmd.spawn((
        ImageNode {
            image: badge,
            color: brass(),
            ..default()
        },
        Node {
            width: px(16),
            height: px(16),
            ..default()
        },
        ChildOf(held),
    ));
    text(cmd, held, stage.fleet().name(), 16., brass());
    let roster = cmd
        .spawn((
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(2),
                // Room for five classes, so the threat sits at the same height on every
                // strip.
                min_height: px(5. * 32.),
                ..default()
            },
            ChildOf(card),
        ))
        .id();
    for (class, image, n) in ships {
        let line = cmd
            .spawn((
                Node {
                    column_gap: px(10),
                    align_items: AlignItems::Center,
                    height: px(30),
                    ..default()
                },
                ChildOf(roster),
            ))
            .id();
        cmd.spawn((
            ImageNode::new(image.clone()),
            Node {
                width: px(PROFILE.0 as f32 * 0.6),
                height: px(PROFILE.1 as f32 * 0.6),
                flex_shrink: 0.,
                ..default()
            },
            ChildOf(line),
        ));
        let name = crate::mission_hud::ship_class(*class);
        let named = if *n == 1 {
            name.to_string()
        } else {
            format!("{name}s")
        };
        text(
            cmd,
            line,
            format!("{n}  {}", named.to_lowercase()),
            14.,
            ink(),
        );
    }

    // What it pays.
    let mut pays = format!("{} pts a star", exit.star_points());
    if exit.punishing {
        pays.push_str(&format!(
            ", +{} to come through",
            shipvivor_campaign::SURVIVAL_POINTS
        ));
    }
    text(cmd, card, pays, 14., pale());

    // How hard it runs, at its foot.
    let foot = cmd
        .spawn((
            Node {
                margin: UiRect::top(auto()),
                padding: UiRect::axes(px(12), px(10)),
                flex_direction: FlexDirection::Column,
                row_gap: px(6),
                ..default()
            },
            BackgroundColor(Color::srgba_u8(6, 18, 26, 200)),
            ChildOf(card),
        ))
        .id();
    let rating = cmd
        .spawn((
            Node {
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            },
            ChildOf(foot),
        ))
        .id();
    cmd.spawn((
        Text::new(threat.name().to_uppercase()),
        TextFont::from_font_size(22.).with_font(face.clone()),
        TextColor(threat_ink(threat)),
        ChildOf(rating),
    ));
    let gauge = cmd
        .spawn((
            Node {
                column_gap: px(3),
                align_items: AlignItems::FlexEnd,
                ..default()
            },
            ChildOf(rating),
        ))
        .id();
    for level in 0..Threat::ALL.len() {
        let lit = level <= threat.level();
        cmd.spawn((
            Node {
                width: px(7),
                height: px(8. + 4. * level as f32),
                ..default()
            },
            BackgroundColor(if lit {
                threat_ink(threat)
            } else {
                Color::srgb_u8(44, 66, 72)
            }),
            ChildOf(gauge),
        ));
    }
    text(cmd, foot, crew_note(billed, steps, upgrades), 13., pale());
}

/// What the career's upgrades have done to a patrol billed `billed`, and how far off the
/// next easing is.
fn crew_note(billed: Threat, steps: u32, upgrades: Option<u32>) -> String {
    let Some(upgrades) = upgrades else {
        return "Stock ship, no crew".to_string();
    };
    let next = EASING.get(steps as usize).copied();
    let eased = billed.eased(steps);
    match (eased == billed, next) {
        (true, Some(next)) => format!("Crew upgrades {upgrades}/{next} to ease it"),
        (true, None) => "Already as easy as it gets".to_string(),
        (false, Some(next)) => {
            format!("{} for a stock ship. Crew {upgrades}/{next}", billed.name())
        }
        (false, None) => format!("{} for a stock ship, eased by your crew", billed.name()),
    }
}

/// The silhouette of `class`, drawn once and kept.
fn profile(
    profiles: &mut Vec<(EnemyClass, Handle<Image>)>,
    images: &mut Assets<Image>,
    class: EnemyClass,
) -> Handle<Image> {
    if let Some((_, image)) = profiles.iter().find(|(c, _)| *c == class) {
        return image.clone();
    }
    let image = images.add(silhouette(class));
    profiles.push((class, image.clone()));
    image
}

fn paint(ink: Ink) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color_rgba8(ink[0], ink[1], ink[2], ink[3]);
    paint.anti_alias = true;
    paint
}

fn image_of(pixmap: Pixmap) -> Image {
    let (width, height) = (pixmap.width(), pixmap.height());
    Image::new(
        Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixmap.take(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

/// A side view of a ship of `class` in one flat ink, bow to the right, drawn to a common
/// scale so a battleship stands three times a patrol boat's length.
fn silhouette(class: EnemyClass) -> Image {
    use EnemyClass::*;
    let (w, h) = (PROFILE.0 as f32, PROFILE.1 as f32);
    let mut pixmap = Pixmap::new(PROFILE.0, PROFILE.1).expect("a silhouette has pixels");
    // Length as a share of the width, freeboard and turrets fore and aft.
    let (length, freeboard, fore, aft, funnels) = match class {
        EscortCarrier => (0.94, 0.34, 0, 0, 1),
        Frigate => (0.50, 0.16, 1, 1, 1),
        Minelayer => (0.56, 0.21, 1, 1, 1),
        TorpedoBoat => (0.28, 0.14, 0, 0, 1),
        Patrol => (0.34, 0.16, 1, 0, 1),
        Coaster => (0.3, 0.18, 0, 0, 1),
        Destroyer => (0.52, 0.17, 1, 1, 2),
        Freighter => (0.66, 0.24, 0, 0, 1),
        Tanker => (0.74, 0.17, 0, 0, 1),
        AmmoShip => (0.6, 0.24, 0, 0, 1),
        Cruiser => (0.74, 0.2, 2, 1, 2),
        Battleship | Commodore => (0.94, 0.24, 2, 2, 2),
        Parliament | Regent => (1., 0.26, 3, 2, 2),
    };
    let ink = paint(SILHOUETTE);
    let l = (w - 8.) * length;
    let x0 = 4.;
    let x1 = x0 + l;
    let waterline = h - 6.;
    let deck = waterline - h * freeboard;
    // The hull: a raked bow, a short counter at the stern.
    let mut hull = PathBuilder::new();
    hull.move_to(x0, deck + 1.);
    hull.line_to(x1, deck - 2.);
    hull.line_to(x1 - l * 0.07, waterline);
    hull.line_to(x0 + l * 0.04, waterline);
    hull.close();
    if let Some(path) = hull.finish() {
        pixmap.fill_path(&path, &ink, FillRule::Winding, Transform::identity(), None);
    }
    let rect = |pixmap: &mut Pixmap, x: f32, y: f32, rw: f32, rh: f32| {
        if let Some(r) = tiny_skia::Rect::from_xywh(x, y, rw, rh) {
            pixmap.fill_rect(r, &ink, Transform::identity(), None);
        }
    };
    // The bridge and upperworks amidships, taller on a bigger ship.
    let tall = h * (0.18 + 0.2 * length);
    let mid = x0 + l * 0.52;
    rect(
        &mut pixmap,
        mid - l * 0.1,
        deck - tall * 0.55,
        l * 0.2,
        tall * 0.55 + 1.,
    );
    rect(&mut pixmap, mid + l * 0.02, deck - tall, l * 0.06, tall);
    // Funnels just abaft the bridge.
    for f in 0..funnels {
        let x = mid - l * (0.06 + 0.09 * f as f32);
        rect(
            &mut pixmap,
            x - l * 0.025,
            deck - tall * 0.8,
            l * 0.05,
            tall * 0.8,
        );
    }
    // Turrets with their guns trained out over the ends, a step higher toward the middle.
    let turret = |pixmap: &mut Pixmap, x: f32, rise: f32, ahead: bool| {
        let tw = (l * 0.08).max(7.);
        let th = (h * 0.1).max(4.);
        let top = deck - th - rise;
        rect(pixmap, x - tw / 2., top, tw, th + rise + 1.);
        let barrel = tw * 1.1;
        let bx = if ahead {
            x + tw / 2.
        } else {
            x - tw / 2. - barrel
        };
        rect(pixmap, bx, top + th * 0.3, barrel, 2.);
    };
    for t in 0..fore {
        let x = x1 - l * (0.18 + 0.11 * t as f32);
        turret(&mut pixmap, x, 3. * t as f32, true);
    }
    for t in 0..aft {
        let x = x0 + l * (0.16 + 0.11 * t as f32);
        turret(&mut pixmap, x, 3. * t as f32, false);
    }
    if class == TorpedoBoat {
        // A tube on deck in place of a gun.
        rect(&mut pixmap, x0 + l * 0.15, deck - 4., l * 0.3, 3.);
    }
    image_of(pixmap)
}
