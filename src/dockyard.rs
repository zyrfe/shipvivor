//! The intermission yard. The ship itself is the menu: select a section of her and its
//! refits hang beneath it. Work on the hull as a whole has its own panel, and whole
//! sections from the yard's stock are dragged onto the ship where they should go.
//!
//! Every order is made on the ship at once and drawn as a blueprint, listed under its
//! section with its price, and can be taken back until the refit is built.
use crate::{
    cards,
    insignia::Insignia,
    state::{Campaign, Encounter, Screen},
    ui::{Action, leg_result},
};
use bevy::{camera::ScalingMode, prelude::*, ui::RelativeCursorPosition, window::PrimaryWindow};
use shipvivor_campaign::{Card, DeckModule, DockJob, DockModule, LegEnd, Refusal, ShipBeam};
use shipvivor_encounter::Hull;
use shipvivor_shipyard::Design;

mod catalog;
mod mooring;
pub(crate) use mooring::{Berthing, tend};
mod proposal;

/// A dedicated basin keeps the drydock view independent of where the patrol ended.
pub const BERTH: Vec3 = Vec3::new(8000., 0., 0.);

const SILL_WIDTH: f32 = 1.9;
const BOLLARD_PITCH: i32 = 5;
const FIRST_BOLLARD: i32 = -9;
// Breakwater lengthens aft. Leave a post beyond the longest stern for each after line.
const LAST_BOLLARD: i32 =
    ((shipvivor_campaign::MAX_LENGTH - Hull::CRUISER.bow) / BOLLARD_PITCH as f32) as i32 + 1;

/// Centre of the innermost step, leaving five metres of water outside either beam.
fn quay_x(side: f32) -> f32 {
    side * (ShipBeam::BROADEST.metres() * 0.5 + 5. + SILL_WIDTH * 0.5)
}

fn bollard(side: f32, station: i32) -> Vec3 {
    Vec3::new(
        quay_x(side) + side * 3.8,
        2.68,
        (station * BOLLARD_PITCH) as f32,
    )
}

#[derive(Component)]
pub struct YardButton {
    selected: bool,
    confirm: bool,
}
#[derive(Component)]
pub struct Basin;
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum Cage {
    Proposal,
    Selection,
    Hover,
    /// The seam a carried section would be spliced into.
    Gap,
}
#[derive(Component)]
pub struct Dimension;
/// A yard panel. A click on one is not a click on the ship behind it.
#[derive(Component)]
pub struct Solid;
#[derive(Component)]
pub struct Callout;
#[derive(Component)]
pub struct Leader;
#[derive(Component)]
pub struct HoverTag;
#[derive(Component)]
pub struct HoverText;
#[derive(Component)]
pub struct HoverIcon;
/// The floor of the yard along the bottom: the hull panel and the stock beside it.
#[derive(Component)]
pub struct Floor;
/// One section in the yard's stock. A refused one cannot be lifted.
#[derive(Component)]
pub struct StockTile {
    module: DockModule,
    refused: bool,
}
/// The carried section, drawn under the cursor.
#[derive(Component)]
pub struct Ghost;
/// The control for work that the work picked out waits on. It strobes to be found.
#[derive(Component)]
pub struct Beckon;

/// Work the yard offers that the work picked out waits on: a job, or a section from the
/// stock to lengthen her.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Need {
    Job(DockJob),
    Stock(DockModule),
}

/// What the work picked out waits on, when the yard offers it. Work it waits on that
/// cannot be ordered yet itself, because it waits in turn, beckons the step she can take
/// first: a section from the stock to lengthen her for the broader beam a bore needs.
fn need(run: &Campaign) -> Option<Need> {
    let first = wait(run, run.dock_job()?)?;
    match first {
        Need::Job(next) if run.quote(next).is_none() => wait(run, next).or(Some(first)),
        _ => Some(first),
    }
}

/// What `job` waits on, when the yard offers it: a broader beam for thicker plate, a
/// heavier bore or more barrels; fewer barrels for a bore no beam carries in these; and a
/// longer hull, by a section from the stock, for a broader beam.
fn wait(run: &Campaign, job: DockJob) -> Option<Need> {
    let widen = Some(Need::Job(DockJob::WidenBeam));
    match run.refusal(job) {
        Some(Refusal::Beam(_)) => return widen,
        // Any section lengthens her, and an empty bay is the cheapest.
        Some(Refusal::Length(_)) => {
            return std::iter::once(DockModule::Reserve)
                .chain(DockModule::ALL)
                .find(|&module| run.stock_refusal(module).is_none())
                .map(Need::Stock);
        }
        // Another section of that kind, which the stock beckons.
        Some(Refusal::Section(module)) => return Some(Need::Stock(module)),
        Some(_) => return None,
        None if job.fits(run) => return None,
        None => {}
    }
    let house = |at: usize| run.ship.design().modules().get(at).map(|m| m.gunhouse);
    match job {
        DockJob::Calibre { at, to, .. } => {
            let barrels = house(at)?.barrels;
            match run.beam_for(at, barrels, to) {
                Some(beam) if beam > run.beam_class() => widen,
                Some(_) => None,
                // No beam carries it in so many barrels, but fewer would.
                None => {
                    run.beam_for(at, shipvivor_encounter::TurretLayout::Single, to)?;
                    let fewer = barrels.fewer()?;
                    Some(Need::Job(DockJob::Barrels {
                        at,
                        from: barrels,
                        to: fewer,
                    }))
                }
            }
        }
        DockJob::Barrels { at, to, .. } => run
            .beam_for(at, to, house(at)?.bore)
            .filter(|&beam| beam > run.beam_class())
            .and(widen),
        _ => None,
    }
}

/// A steady strobe, one pulse every half second: 0 at rest, 1 at its brightest.
fn strobe(seconds: f32) -> f32 {
    const PERIOD: f32 = 0.5;
    0.5 - 0.5 * (std::f32::consts::TAU * seconds / PERIOD).cos()
}
/// A beckoning control's fill and edge at this point in its strobe.
fn beckon_paint(base: Color, pulse: f32) -> (Color, Color) {
    (
        base.mix(&Color::srgb_u8(150, 116, 44), pulse),
        brass().mix(&Color::srgb_u8(255, 238, 186), pulse),
    )
}

fn brass() -> Color {
    Color::srgb_u8(249, 192, 91)
}
fn paper() -> Color {
    Color::srgb_u8(237, 236, 216)
}
fn muted() -> Color {
    Color::srgb_u8(169, 188, 185)
}
fn cyan() -> Color {
    Color::srgb_u8(124, 229, 218)
}
fn panel() -> Color {
    Color::srgba_u8(17, 31, 36, 247)
}
fn rule() -> Color {
    Color::srgb_u8(87, 100, 96)
}
fn coords(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

pub fn camera(run: &Campaign, mast_height: f32) -> (Transform, Projection) {
    let length = run.ship.design().length();
    let target = BERTH + Vec3::new(0., 1., (length - Design::BREAKWATER_LENGTH) * 0.5 - 2.0);
    let pose =
        Transform::from_translation(target + Vec3::new(-52., 30., 3.)).looking_at(target, Vec3::Y);
    // Keep the keel above the work panels and the fitted mast below the yard header.
    let pose = pose.with_translation(pose.translation - pose.up() * 1.4);
    let clearance = mast_height + 2. + run.ship.design().beam() * 0.25;
    let projection = OrthographicProjection {
        scaling_mode: ScalingMode::AutoMin {
            min_width: (length + 11.) * 1.22,
            min_height: (clearance * 2.5).max(26.),
        },
        ..OrthographicProjection::default_3d()
    };
    (pose, projection.into())
}

pub fn setup(
    mut cmd: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut paints: ResMut<Assets<StandardMaterial>>,
) {
    let root = cmd
        .spawn((
            Basin,
            Transform::from_translation(BERTH),
            Visibility::Hidden,
        ))
        .id();
    let cube = meshes.add(Cuboid::default());
    let cylinder = meshes.add(Cylinder::new(0.5, 1.).mesh().resolution(12));
    let mut paint = |r, g, b| paints.add(Color::srgb_u8(r, g, b));
    let water = paint(45, 91, 98);
    let wet = paint(73, 79, 72);
    let concrete = paint(132, 128, 110);
    let pale = paint(175, 167, 141);
    let metal = paint(67, 78, 77);
    let black = paint(46, 49, 42);
    let yellow = paint(216, 156, 57);
    let wood = paint(145, 119, 81);
    let crate_edge = paint(170, 149, 113);
    // Stepped sills on either side of the open-ended berth.
    let mut part = |mesh: &Handle<Mesh>,
                    material: &Handle<StandardMaterial>,
                    at: Vec3,
                    size: Vec3,
                    rotation: Quat| {
        cmd.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            Transform::from_translation(at)
                .with_rotation(rotation)
                .with_scale(size),
            ChildOf(root),
        ));
    };
    let still = Quat::IDENTITY;
    part(
        &cube,
        &water,
        coords(0., -0.77, 0.),
        coords(185., 0.5, 190.),
        still,
    );
    let port = quay_x(-1.);
    let starboard = quay_x(1.);
    let first_z = FIRST_BOLLARD * BOLLARD_PITCH;
    let last_z = LAST_BOLLARD * BOLLARD_PITCH;
    let row_length = (last_z - first_z) as f32;
    let row_mid = (last_z + first_z) as f32 * 0.5;
    for side in [-1., 1.] {
        let x = quay_x(side);
        for lane in 0..3 {
            let rise = lane as f32 * 0.62;
            part(
                &cube,
                &wet,
                coords(x + side * lane as f32, -1.05 + rise, row_mid),
                coords(SILL_WIDTH, 2.1, row_length + 15.),
                still,
            );
        }
        part(
            &cube,
            &concrete,
            coords(x + side * 21., 0.26, row_mid),
            coords(38., 3.5, row_length + 20.),
            still,
        );
        for station in FIRST_BOLLARD..=LAST_BOLLARD {
            let post = bollard(side, station);
            let z = post.z;
            part(
                &cube,
                &pale,
                coords(x + side * 2.5, 1.76, z),
                coords(1.25, 0.40, 4.92),
                still,
            );
            part(
                &cylinder,
                &black,
                post.with_y(2.40),
                coords(0.48, 0.75, 0.48),
                still,
            );
            part(
                &cylinder,
                &metal,
                post.with_y(2.78),
                coords(0.72, 0.16, 0.72),
                still,
            );
            // Alternating amber and tarred chocks mark the lip of the dock.
            part(
                &cube,
                &yellow,
                coords(x + side * 2.5, 2.02, z + 0.7),
                coords(0.45, 0.12, 1.60),
                still,
            );
            part(
                &cube,
                &black,
                coords(x + side * 2.5, 2.02, z + 2.25),
                coords(0.45, 0.12, 1.25),
                still,
            );
        }
    }
    for x in [starboard + 6.2, starboard + 12.2] {
        part(
            &cube,
            &metal,
            coords(x, 2.13, row_mid),
            coords(0.20, 0.25, row_length + 5.),
            still,
        );
    }
    // Expansion joints in the apron and a grated channel along the working edge.
    for side in [-1., 1.] {
        for across in 0..6 {
            let x = quay_x(side) + side * (5.2 + 3.8 * across as f32);
            part(
                &cube,
                &wet,
                coords(x, 2.021, row_mid),
                coords(0.048, 0.018, row_length + 6.),
                still,
            );
        }
        for z in (first_z + 1..last_z + 3).step_by(4) {
            let x = quay_x(side) + side * 13.;
            part(
                &cube,
                &wet,
                coords(x, 2.025, z as f32),
                coords(19., 0.02, 0.052),
                still,
            );
        }
    }
    part(
        &cube,
        &metal,
        coords(port - 4.1, 2.05, row_mid),
        coords(0.42, 0.09, row_length + 6.),
        still,
    );
    for z in first_z - 1..last_z + 1 {
        part(
            &cube,
            &wet,
            coords(port - 4.1, 2.105, z as f32),
            coords(0.52, 0.04, 0.15),
            still,
        );
    }
    // Spare plate is stored in low stacks with timber spacers.
    for (x, z) in [(port - 5.6, 12.4), (starboard + 8.9, -6.8)] {
        for lift in 0..4 {
            let y = 2.24 + lift as f32 * 0.23;
            part(
                &cube,
                &metal,
                coords(x, y, z),
                coords(1.7, 0.12, 4.6),
                still,
            );
            for dz in [-1.45, 1.45] {
                part(
                    &cube,
                    &wood,
                    coords(x, y + 0.13, z + dz),
                    coords(1.78, 0.14, 0.16),
                    still,
                );
            }
        }
    }
    for (x, z) in [
        (starboard + 5.9, -16.),
        (starboard + 7.4, -15.),
        (starboard + 6.5, 17.),
        (starboard + 8.9, 16.),
        (starboard + 8.1, 20.),
        (port - 5.7, -8.),
        (port - 6.4, -5.),
    ] {
        part(
            &cube,
            &wood,
            coords(x, 2.83, z),
            coords(1.65, 1.65, 2.1),
            still,
        );
        for dz in [-0.8, 0.8] {
            part(
                &cube,
                &crate_edge,
                coords(x, 2.82, z + dz),
                coords(1.75, 1.75, 0.16),
                still,
            );
        }
    }
    let workshop = starboard + 20.7;
    for z in [-27., -9., 11., 29.] {
        part(
            &cube,
            &concrete,
            coords(workshop, 5.0, z),
            coords(13., 6., 16.9),
            still,
        );
        part(
            &cube,
            &metal,
            coords(workshop, 8.22, z),
            coords(14., 0.45, 17.9),
            still,
        );
        for dz in [-5.6, -2.8, 0., 2.8, 5.6] {
            part(
                &cube,
                &black,
                coords(workshop - 6.57, 5.7, z + dz),
                coords(0.16, 1.8, 2.25),
                still,
            );
            part(
                &cube,
                &pale,
                coords(workshop - 6.7, 5.7, z + dz),
                coords(0.10, 1.8, 0.1),
                still,
            );
        }
        // Sheet joints and a roll-up door at the left end of each workshop.
        let door_z = z - 6.8;
        part(
            &cube,
            &metal,
            coords(workshop - 6.76, 3.72, door_z),
            coords(0.22, 3.3, 2.6),
            still,
        );
        for h in 0..7 {
            part(
                &cube,
                &wet,
                coords(workshop - 6.90, 2.35 + h as f32 * 0.46, door_z),
                coords(0.08, 0.055, 2.44),
                still,
            );
        }
        for dz in [-8.1, -3.3, 3.3, 8.1] {
            part(
                &cube,
                &pale,
                coords(workshop - 6.68, 5.15, z + dz),
                coords(0.26, 6.15, 0.25),
                still,
            );
        }
    }
    // Crane bogies, cross-braced uprights and an offset travelling hoist.
    let crane = starboard + 6.2;
    let hoist = crane - 10.7;
    for z in [-21., 24.] {
        for dz in [-2.1, 2.1] {
            part(
                &cube,
                &yellow,
                coords(crane, 7.55, z + dz),
                coords(0.64, 10.7, 0.66),
                still,
            );
        }
        part(
            &cube,
            &metal,
            coords(crane, 2.63, z),
            coords(2.35, 1.03, 5.9),
            still,
        );
        for tier in 0..4 {
            for sign in [-1., 1.] {
                part(
                    &cube,
                    &yellow,
                    coords(crane, 4.0 + tier as f32 * 2.5, z),
                    coords(0.23, 4.8, 0.22),
                    Quat::from_rotation_x(sign * 1.03),
                );
            }
        }
        part(
            &cube,
            &yellow,
            coords(crane - 4.5, 12.65, z),
            coords(13., 0.76, 0.9),
            still,
        );
        part(
            &cube,
            &metal,
            coords(crane, 12.9, z),
            coords(2.85, 2.2, 3.4),
            still,
        );
        part(
            &cube,
            &yellow,
            coords(hoist, 12.0, z),
            coords(1.5, 0.9, 1.25),
            still,
        );
        for dz in [-0.26, 0.26] {
            part(
                &cube,
                &black,
                coords(hoist, 9.85, z + dz),
                coords(0.065, 3.7, 0.065),
                still,
            );
        }
        part(
            &cube,
            &yellow,
            coords(hoist, 7.85, z),
            coords(0.55, 0.55, 0.8),
            still,
        );
    }

    let rope = paints.add(Color::srgb_u8(182, 151, 98));
    mooring::rig(&mut cmd, root, &cylinder, rope);
    let tools = cmd.spawn((
        mooring::YardControls, Transform::default(), Visibility::Hidden, ChildOf(root),
    )).id();
    // Wire cages: cyan for the refit being previewed, brass round the selected section
    // and a pale one round the section under the cursor.
    let mut cage = |cmd: &mut Commands, kind: Cage, color: Color, tint: Option<Color>| {
        let wire = paints.add(StandardMaterial {
            base_color: color,
            unlit: true,
            ..default()
        });
        let frame = cmd
            .spawn((
                kind,
                Transform::default(),
                Visibility::Hidden,
                ChildOf(tools),
            ))
            .id();
        if let Some(tint) = tint {
            let tint = paints.add(StandardMaterial {
                base_color: tint,
                unlit: true,
                alpha_mode: AlphaMode::Blend,
                ..default()
            });
            cmd.spawn((
                Mesh3d(cube.clone()),
                MeshMaterial3d(tint),
                Transform::from_xyz(-0.497, 0., 0.).with_scale(coords(0.005, 0.98, 0.98)),
                ChildOf(frame),
            ));
        }
        for axis in 0..3 {
            for i in [-0.5, 0.5] {
                for j in [-0.5, 0.5] {
                    let mut at = Vec3::ZERO;
                    let mut scale = Vec3::splat(0.016);
                    at[(axis + 1) % 3] = i;
                    at[(axis + 2) % 3] = j;
                    scale[axis] = 1.;
                    cmd.spawn((
                        Mesh3d(cube.clone()),
                        MeshMaterial3d(wire.clone()),
                        Transform::from_translation(at).with_scale(scale),
                        ChildOf(frame),
                    ));
                }
            }
        }
    };
    cage(
        &mut cmd,
        Cage::Proposal,
        cyan(),
        Some(Color::srgba(0.30, 0.93, 0.83, 0.24)),
    );
    cage(&mut cmd, Cage::Selection, brass(), None);
    cage(&mut cmd, Cage::Hover, Color::srgb_u8(214, 226, 222), None);
    cage(
        &mut cmd,
        Cage::Gap,
        cyan(),
        Some(Color::srgba(0.30, 0.93, 0.83, 0.55)),
    );
    // A traverse fan for each main turret the selected section can carry.
    let fan = paints.add(StandardMaterial {
        base_color: Color::WHITE,
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        double_sided: true,
        ..default()
    });
    for slot in 0..2 {
        cmd.spawn((
            Fan(slot),
            Mesh3d::default(),
            MeshMaterial3d(fan.clone()),
            Transform::default(),
            Visibility::Hidden,
            bevy::light::NotShadowCaster,
            ChildOf(tools),
        ));
    }
}

/// The block a section of the ship occupies in the basin, as a centre and a size. The
/// same block is outlined when the section is selected and is what a click must hit.
fn section_box(design: &Design, at: usize) -> (Vec3, Vec3) {
    let (fore, aft) = design.span(at);
    (
        coords(0., 1.75, 0.5 * (fore + aft) - Hull::CRUISER.bow),
        coords(design.beam() + 0.6, 5.3, (aft - fore).max(1.)),
    )
}

/// The section a ray from the camera meets first, in basin coordinates.
pub fn section_at(design: &Design, origin: Vec3, direction: Vec3) -> Option<usize> {
    let inverse = direction.recip();
    (0..design.modules().len())
        .filter_map(|at| {
            let (centre, size) = section_box(design, at);
            let a = (centre - 0.5 * size - origin) * inverse;
            let b = (centre + 0.5 * size - origin) * inverse;
            let near = a.min(b).max_element().max(0.);
            let far = a.max(b).min_element();
            (far >= near).then_some((near, at))
        })
        .min_by(|x, y| x.0.total_cmp(&y.0))
        .map(|(_, at)| at)
}

/// The seam a section carried along a ray would be spliced into: the one nearest where
/// the ray crosses the ship's centreline, between the bow and the stern. Seam `at` lies
/// ahead of module `at`, so the new section becomes module `at`.
pub fn gap_at(design: &Design, origin: Vec3, direction: Vec3) -> Option<usize> {
    if direction.x.abs() < 1e-4 {
        return None;
    }
    let crossing = origin + direction * (-origin.x / direction.x);
    let bow = -Hull::CRUISER.bow;
    let stern = bow + design.length();
    if !(-2.5..=8.).contains(&crossing.y) || !(bow - 3.0..=stern + 3.0).contains(&crossing.z) {
        return None;
    }
    (1..design.modules().len()).min_by(|&a, &b| {
        let seam = |at| (design.span(at).0 + bow - crossing.z).abs();
        seam(a).total_cmp(&seam(b))
    })
}

/// The section under the cursor, whether the cursor is over a yard panel instead, and a
/// section from the yard's stock carried to the ship.
#[derive(Resource, Default, Clone, Copy, PartialEq, Eq)]
pub struct Pointer {
    pub hovered: Option<usize>,
    pub over_panel: bool,
    pub carrying: Option<DockModule>,
    /// The seam the carried section is over.
    pub gap: Option<usize>,
    /// Set for one frame when the carried section is let go over a seam.
    pub dropped: Option<(usize, DockModule)>,
    /// Lifted with a click rather than a drag, so the next click places it.
    sticky: bool,
}

#[allow(clippy::too_many_arguments)]
pub fn point(
    berthing: Res<Berthing>,
    run: Res<Campaign>,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    window: Query<&Window, With<PrimaryWindow>>,
    camera: Query<(&Camera, &GlobalTransform), With<crate::camera::FollowCamera>>,
    panels: Query<&RelativeCursorPosition, With<Solid>>,
    tiles: Query<(&StockTile, &RelativeCursorPosition)>,
    mut pointer: ResMut<Pointer>,
) {
    if !matches!(run.screen(), Screen::Drydock(_)) || !berthing.alongside() {
        pointer.set_if_neq(Pointer::default());
        return;
    }
    let mut next = Pointer {
        carrying: pointer.carrying,
        sticky: pointer.sticky,
        over_panel: panels.iter().any(RelativeCursorPosition::cursor_over),
        ..default()
    };
    let ray = (!next.over_panel)
        .then(|| {
            let (window, (camera, pose)) = (window.single().ok()?, camera.single().ok()?);
            camera
                .viewport_to_world(pose, window.cursor_position()?)
                .ok()
        })
        .flatten();
    let design = run.ship.design();
    if let Some(ray) = ray {
        next.hovered = section_at(design, ray.origin - BERTH, *ray.direction);
        if next.carrying.is_some() {
            next.gap = gap_at(design, ray.origin - BERTH, *ray.direction);
        }
    }
    let tile = tiles
        .iter()
        .find(|(_, place)| place.cursor_over())
        .map(|(tile, _)| tile);
    let (pressed, released) = (
        mouse.just_pressed(MouseButton::Left),
        mouse.just_released(MouseButton::Left),
    );
    if keys.just_pressed(KeyCode::Escape) {
        next.carrying = None;
    } else if let Some(module) = next.carrying
        && (released && !next.sticky || pressed && next.sticky)
    {
        if let Some(at) = next.gap {
            next.dropped = Some((at, module));
            next.carrying = None;
        } else if released && tile.is_some_and(|t| t.module == module) {
            // A click on a tile lifts its section until the next click.
            next.sticky = true;
        } else {
            next.carrying = None;
        }
    }
    if pressed
        && next.carrying.is_none()
        && next.dropped.is_none()
        && let Some(tile) = tile.filter(|t| !t.refused)
    {
        next.carrying = Some(tile.module);
        next.sticky = false;
    }
    if next.carrying.is_none() {
        next.gap = None;
    }
    pointer.set_if_neq(next);
}

/// Arriving in the yard selects the first bay that can take another turret. A test
/// sortie comes back as she sailed, so her mounts are fitted again as they were then.
pub fn open(mut run: ResMut<Campaign>, mut battle: ResMut<Encounter>, mut docked: Local<bool>) {
    let now = matches!(run.screen(), Screen::Drydock(_));
    if now && !*docked {
        run.open_dock();
        if run.is_exercise() {
            battle.fit_player(&run);
        }
    }
    *docked = now;
}

/// Where the previewed refit happens, if it has a place to show.
fn proposal_box(run: &Campaign, job: DockJob) -> Option<(Vec3, Vec3)> {
    let design = run.ship.design();
    let fits = job.fits(run);
    Some(match job {
        DockJob::Insert { at, .. } if fits => {
            let proposed = run.projected_design(job)?;
            let (centre, size) = section_box(&proposed, at);
            (centre, size - coords(0.4, 0.4, 0.))
        }
        // Plate goes on the whole hull, so the whole hull is outlined.
        DockJob::Fitting(Card::Armor) if fits => (
            coords(0., 0.9, 0.5 * design.length() - Hull::CRUISER.bow),
            coords(design.beam() + 0.2, 3.8, design.length()),
        ),
        // The whole hull is widened, so the whole hull is outlined at her new beam.
        DockJob::WidenBeam if fits => (
            coords(0., 0.9, 0.5 * design.length() - Hull::CRUISER.bow),
            coords(
                run.class_beam(run.next_beam().unwrap_or(run.beam_class())) + 0.2,
                3.8,
                design.length(),
            ),
        ),
        DockJob::Move { from, to } => {
            let at = if fits { to } else { from };
            let (fore, aft) = design.span(at);
            (
                coords(0., 1.85, 0.5 * (fore + aft) - Hull::CRUISER.bow),
                coords(design.beam() + 0.2, 5.2, aft - fore),
            )
        }
        DockJob::Replace { at, .. } => {
            let (fore, aft) = design.span(at);
            (
                coords(0., 1.85, 0.5 * (fore + aft) - Hull::CRUISER.bow),
                coords(design.beam() + 0.2, 5.2, aft - fore),
            )
        }
        // The pair a new mounting adds, or the first pair for work on every secondary.
        DockJob::Fitting(
            Card::MoreSecondaries
            | Card::TwinSecondaries
            | Card::SecondaryRange
            | Card::QuickSecondaries
            | Card::HeavySecondaries,
        ) if fits => {
            let houses = run.display_fittings().gunhouses().per_side;
            let stations = design.wing_layout(houses).deck;
            let index = if job == DockJob::Fitting(Card::MoreSecondaries) {
                2 * run
                    .display_fittings()
                    .secondaries()
                    .per_side
                    .saturating_sub(1)
            } else {
                0
            };
            let station = stations.get(index).or(stations.last())?;
            let (x, fore) = (station.abeam, station.fore);
            (
                coords(0., 2.05, -fore),
                coords(x.abs() * 2. + 1.4, 1.45, 3.),
            )
        }
        // The pair of gunhouses the card adds.
        DockJob::Fitting(Card::SecondaryTurrets) if fits => {
            let houses = run.display_fittings().gunhouses().per_side;
            let stations = design.wing_layout(houses + 1).gunhouses;
            let station = stations.get(2 * houses).or(stations.last())?;
            let (x, fore) = (station.abeam, station.fore);
            (coords(0., 2.4, -fore), coords(x.abs() * 2. + 2.4, 2.2, 4.))
        }
        DockJob::Fitting(Card::MoreAntiAir | Card::HeavyAntiAir | Card::QuickAntiAir) if fits => {
            // The pair the card adds, or the first pair for an upgrade to every gun.
            let tubs = design.aa_stations();
            let index = if job == DockJob::Fitting(Card::MoreAntiAir) {
                run.fittings.anti_air().mounts
            } else {
                0
            };
            let tub = tubs.get(index).or(tubs.last())?;
            let (x, fore) = (tub.abeam, tub.fore);
            (
                coords(0., 3.55, -fore),
                coords(x.abs() * 2. + 1.4, 1.3, 2.2),
            )
        }
        DockJob::Fitting(Card::Turbines | Card::Hardening | Card::Pumps) if fits => {
            let deck = shipvivor_encounter::DeckOffsets::for_design(design);
            (
                coords(0., 2.4, 1.1 + deck.machinery_z),
                coords(3.4, 4.8, 4.5),
            )
        }
        DockJob::Fitting(_)
        | DockJob::Calibre { .. }
        | DockJob::Barrels { .. }
        | DockJob::Barbette { .. }
        | DockJob::Railgun { .. }
            if fits =>
        {
            // A turret's own refit outlines it, standing as it would. Shells and gear
            // change every turret, so the one on this bay is shown.
            let bay = match job {
                DockJob::Calibre { at, .. }
                | DockJob::Barrels { at, .. }
                | DockJob::Barbette { at, .. }
                | DockJob::Railgun { at } => at,
                _ => run.dock_module,
            };
            let projected = run.projected_design(job);
            let guns = projected.as_ref().unwrap_or(design).gun_stations();
            let mount = guns
                .iter()
                .find(|g| g.berth.module == bay)
                .or_else(|| guns.iter().find(|g| !g.paired()))
                .or(guns.first())?;
            let scale = run
                .display_fittings()
                .for_station(mount)
                .round()
                .mount_scale();
            let local_size = if mount.abeam != 0. {
                coords(6., 2.15, 3.35)
            } else {
                coords(3.35, 2.15, 6.)
            };
            let at = coords(
                mount.abeam + mount.home.sin() * 1.4 * scale,
                1.72 + mount.lift() + 0.7 * scale,
                -mount.fore - mount.home.cos() * 1.4 * scale,
            );
            (at, local_size * scale)
        }
        _ => return None,
    })
}

#[allow(clippy::type_complexity)]
pub fn stage(
    run: Res<Campaign>,
    pointer: Res<Pointer>,
    mut basin: Single<&mut Visibility, (With<Basin>, Without<Cage>)>,
    mut cages: Query<(&Cage, &mut Transform, &mut Visibility), Without<Basin>>,
    mut buttons: Query<
        (
            Option<&YardButton>,
            Option<&RelativeCursorPosition>,
            &mut BackgroundColor,
            &mut BorderColor,
            Has<Beckon>,
        ),
        (Without<StockTile>, Or<(With<YardButton>, With<Beckon>)>),
    >,
    mut tiles: Query<(
        &StockTile,
        &RelativeCursorPosition,
        &mut BackgroundColor,
        &mut BorderColor,
        Has<Beckon>,
    )>,
    clock: Res<Time>,
) {
    if !matches!(run.screen(), Screen::Drydock(_)) {
        basin.set_if_neq(Visibility::Hidden);
        return;
    }
    basin.set_if_neq(Visibility::Inherited);
    let design = run.ship.design();
    let job = run.dock_job();
    // Work with its own outline puts the selection aside: a bay refit outlines the bay,
    // and hull work or a new section is not about the selected one.
    let own_outline = matches!(
        job,
        Some(
            DockJob::Move { .. }
                | DockJob::Replace { .. }
                | DockJob::Insert { .. }
                | DockJob::WidenBeam
        )
    );
    let last = design.modules().len();
    for (kind, mut pose, mut visible) in &mut cages {
        let placed = match kind {
            Cage::Proposal => job.and_then(|job| proposal_box(&run, job)),
            Cage::Selection if !own_outline && run.dock_module < last => {
                Some(section_box(design, run.dock_module))
            }
            Cage::Selection => None,
            Cage::Hover if pointer.carrying.is_some() => None,
            Cage::Hover => pointer
                .hovered
                .filter(|&at| at != run.dock_module && at < last)
                .map(|at| section_box(design, at)),
            Cage::Gap => pointer.gap.map(|at| {
                let (centre, size) = section_box(design, at);
                (
                    centre - coords(0., 0., 0.5 * size.z),
                    coords(size.x + 0.5, size.y + 0.4, 0.6),
                )
            }),
        };
        if let Some((at, size)) = placed {
            *pose = Transform::from_translation(at).with_scale(size);
            visible.set_if_neq(Visibility::Inherited);
        } else {
            visible.set_if_neq(Visibility::Hidden);
        }
    }
    // Work that the work picked out waits on strobes, so it can be found, even when the
    // points left cannot pay for it and it takes no click.
    let pulse = strobe(clock.elapsed_secs());
    for (button, mouse, mut bg, mut edge, beckons) in &mut buttons {
        let base = match button {
            Some(button) => button_paint(
                button.selected,
                button.confirm,
                mouse.is_some_and(|m| m.cursor_over()),
            ),
            None => panel(),
        };
        if beckons {
            let (fill, rim) = beckon_paint(base, pulse);
            bg.set_if_neq(BackgroundColor(fill));
            edge.set_if_neq(BorderColor::all(rim));
        } else {
            bg.set_if_neq(BackgroundColor(base));
        }
    }
    for (tile, mouse, mut bg, mut edge, beckons) in &mut tiles {
        let lifted = pointer.carrying == Some(tile.module);
        let base = if tile.refused {
            panel()
        } else {
            button_paint(lifted, false, mouse.cursor_over())
        };
        if beckons {
            let (fill, rim) = beckon_paint(base, pulse);
            bg.set_if_neq(BackgroundColor(fill));
            edge.set_if_neq(BorderColor::all(rim));
        } else {
            bg.set_if_neq(BackgroundColor(base));
        }
    }
}

/// Keep the callout under its section, joined to the hull by a leader, and name the
/// section under the cursor above it.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn place(
    run: Res<Campaign>,
    pointer: Res<Pointer>,
    scale: Res<UiScale>,
    window: Query<&Window, With<PrimaryWindow>>,
    camera: Single<(&Camera, &GlobalTransform), With<crate::camera::FollowCamera>>,
    mut callout: Query<
        (&mut Node, &ComputedNode),
        (
            With<Callout>,
            Without<Leader>,
            Without<HoverTag>,
            Without<Ghost>,
        ),
    >,
    mut leader: Query<
        &mut Node,
        (
            With<Leader>,
            Without<Callout>,
            Without<HoverTag>,
            Without<Ghost>,
        ),
    >,
    mut tag: Query<
        (&mut Node, &ComputedNode),
        (
            With<HoverTag>,
            Without<Callout>,
            Without<Leader>,
            Without<Ghost>,
        ),
    >,
    floor: Query<&ComputedNode, With<Floor>>,
    mut ledgers: Query<
        (&Ledger, &mut Node, &ComputedNode),
        (
            Without<Callout>,
            Without<Leader>,
            Without<HoverTag>,
            Without<Ghost>,
        ),
    >,
    mut ghost: Query<(&mut Node, &mut ImageNode), (With<Ghost>, Without<HoverIcon>)>,
    mut label: Query<&mut Text, With<HoverText>>,
    mut glyph: Query<&mut ImageNode, (With<HoverIcon>, Without<Ghost>)>,
    art: Res<Insignia>,
) {
    let (camera, pose) = *camera;
    let design = run.ship.design();
    let project = |local: Vec3| {
        camera
            .world_to_viewport(pose, BERTH + local)
            .ok()
            .map(|p| p / scale.0)
    };
    let Some(screen) = camera.logical_viewport_size().map(|s| s / scale.0) else {
        return;
    };
    let size = |c: &ComputedNode| c.size() * c.inverse_scale_factor();
    // The orders made on each section are listed under it, and the callout hangs under
    // the selected section, below its list.
    let keel = |at: usize| {
        (at < design.modules().len())
            .then(|| {
                project(coords(
                    -0.5 * design.beam(),
                    -0.6,
                    section_box(design, at).0.z,
                ))
            })
            .flatten()
    };
    // The callout keeps room for one row of the selected section's orders, so the first
    // orders made on it fill that room and leave its tiles where they were.
    let mut listed = LEDGER_ROOM;
    for (ledger, mut node, computed) in &mut ledgers {
        let Some(anchor) = keel(ledger.0) else {
            node.display = Display::None;
            continue;
        };
        let extent = size(computed);
        node.display = Display::Flex;
        node.left = px(anchor.x - 0.5 * extent.x);
        node.top = px(anchor.y + 8.);
        if ledger.0 == run.dock_module {
            listed = listed.max(extent.y + 8.);
        }
    }
    let anchor = keel(run.dock_module);
    // The callout stays clear of the panels along the floor of the yard.
    let ceiling = floor
        .iter()
        .map(|c| screen.y - 12. - size(c).y)
        .fold(screen.y, f32::min);
    for (mut node, computed) in &mut callout {
        let Some(anchor) = anchor else {
            node.display = Display::None;
            continue;
        };
        let extent = size(computed);
        // The options column sits under the section; the panel stays on screen. It keeps
        // room for the figures column, so showing them never moves the options.
        let room = OPTIONS_WIDTH + 24. + FIGURES_WIDTH + 15.;
        let left =
            (anchor.x - 0.5 * OPTIONS_WIDTH - 12.).clamp(12., (screen.x - room - 12.).max(12.));
        let preferred_top = anchor.y + 34. + listed;
        // Reserve space for changing figures only below the hull. A short list on a
        // laptop screen should not push a mostly empty panel up over the ship.
        node.min_height = px((ceiling - 10. - preferred_top).clamp(0., CALLOUT_HEIGHT));
        let top = preferred_top
            .min(ceiling - extent.y - 10.)
            .max(12.);
        node.display = Display::Flex;
        node.left = px(left);
        node.top = px(top);
        for mut line in &mut leader {
            let drop = top - anchor.y - 4.;
            line.display = if drop > 2. {
                Display::Flex
            } else {
                Display::None
            };
            line.left = px(anchor.x - 1.);
            line.top = px(anchor.y + 4.);
            line.height = px(drop.max(0.));
        }
    }
    let hovered = pointer
        .hovered
        .filter(|&at| pointer.carrying.is_none() && at != run.dock_module)
        .filter(|&at| at < design.modules().len());
    let cursor = window
        .single()
        .ok()
        .and_then(Window::cursor_position)
        .map(|p| p / scale.0);
    for (mut node, mut image) in &mut ghost {
        let (Some(module), Some(cursor)) = (pointer.carrying, cursor) else {
            node.display = Display::None;
            continue;
        };
        node.display = Display::Flex;
        node.left = px(cursor.x + 10.);
        node.top = px(cursor.y + 10.);
        let picture = catalog::stock_art(module, &art);
        if image.image != picture {
            image.image = picture;
        }
        image.color = if pointer.gap.is_some() {
            cyan()
        } else {
            paper()
        };
    }
    let peak = hovered.and_then(|at| {
        let (centre, extent) = section_box(design, at);
        project(coords(0., centre.y + 0.5 * extent.y, centre.z))
    });
    for (mut node, computed) in &mut tag {
        let Some(peak) = peak else {
            node.display = Display::None;
            continue;
        };
        let extent = size(computed);
        node.display = Display::Flex;
        node.left = px(peak.x - 0.5 * extent.x);
        node.top = px(peak.y - extent.y - 6.);
    }
    if let Some(at) = hovered {
        let name = section_name(&run, at);
        for mut text in &mut label {
            if text.0 != name {
                text.0 = name.to_string();
            }
        }
        let image = section_art(&run, at, &art);
        for mut glyph in &mut glyph {
            if glyph.image != image {
                glyph.image = image.clone();
            }
        }
    }
}

const OPTIONS_WIDTH: f32 = 372.;
/// Width of the column of figures for the refit under the cursor.
const FIGURES_WIDTH: f32 = 250.;
/// Height the callout keeps above it for one row of the selected section's orders: a
/// 24-pixel order, the list's padding and rule, and the gap under it.
const LEDGER_ROOM: f32 = 24. + 8. + 2. + 8.;

/// What the hover tag and the callout call a section.
fn section_name(run: &Campaign, at: usize) -> &'static str {
    let design = run.ship.design();
    if at == 0 {
        "Bow"
    } else if at + 1 >= design.modules().len() {
        "Stern"
    } else {
        catalog::slot_name(design, at)
    }
}

/// The pictogram for a section of the ship.
fn section_art(run: &Campaign, at: usize, art: &Insignia) -> Handle<Image> {
    use shipvivor_shipyard::Component::*;
    let design = run.ship.design();
    if at == 0 || at + 1 >= design.modules().len() {
        return art.hull.clone();
    }
    let parts = &design.modules()[at].fit;
    if parts.contains(&Engine) {
        art.fitting(Card::Turbines)
    } else if parts.contains(&Director) {
        art.bridge.clone()
    } else if parts.contains(&Catapult) {
        art.floatplane.clone()
    } else if parts.contains(&MissileRack) {
        art.missile.clone()
    } else if design.modules()[at].frame == shipvivor_shipyard::Frame::DoubleBattery {
        art.double_turrets.clone()
    } else {
        match parts.iter().filter(|&&p| p == MainGun).count() {
            0 => art.reserve_bay.clone(),
            1 => art.turret.clone(),
            _ => art.wing_turrets.clone(),
        }
    }
}

/// Exchanges are named by what happens to the bay's turrets, so the list says plainly
/// which choice adds one.
fn exchange_name(run: &Campaign, at: usize, with: DeckModule) -> &'static str {
    use shipvivor_shipyard::Component::MainGun;
    let guns = run
        .ship
        .design()
        .modules()
        .get(at)
        .map_or(0, |m| m.fit.iter().filter(|&&c| c == MainGun).count());
    if run.module_locked(at) {
        return with.name();
    }
    match (with, guns) {
        (DeckModule::CentreBattery, 0) => "Add centre turret",
        (DeckModule::CentreBattery, 1) => "Centre turret",
        (DeckModule::CentreBattery, _) => "Merge into centre turret",
        (DeckModule::WingBattery, 0) => "Add wing turrets",
        (DeckModule::WingBattery, 1) => "Split into wing turrets",
        (DeckModule::WingBattery, _) => "Wing turrets",
        (DeckModule::DoubleBattery, 0) => "Add double turrets",
        (DeckModule::DoubleBattery, 1) => "Make double turrets",
        (DeckModule::DoubleBattery, _) => "Double turrets",
        (DeckModule::Reserve, 0) => "Reserve bay",
        (DeckModule::Reserve, 1) => "Remove turret",
        (DeckModule::Reserve, _) => "Remove both turrets",
    }
}
fn job_name(job: DockJob, run: &Campaign) -> String {
    match job {
        DockJob::Insert { module, .. } => format!("Add {}", module.name().to_lowercase()),
        DockJob::WidenBeam => match run.beam_class().next() {
            Some(next) => format!("{} hull", run.class_name(next)),
            None => "Heaviest hull".into(),
        },
        DockJob::Fitting(card) | DockJob::Deal(card) => cards::face(card, run.fittings, run.ship.design(), run.hull.protection())
            .name
            .into(),
        DockJob::Calibre { to, .. } => format!("{to}-inch guns"),
        DockJob::Barrels { from, to, .. } => match (to > from, to.count()) {
            (false, _) => "Fewer barrels".into(),
            (true, 2) => "Twin turret".into(),
            (true, 3) => "Triple turret".into(),
            _ => "Quad turret".into(),
        },
        DockJob::Barbette { from, to, .. } if to > from => "Raise turret".into(),
        DockJob::Barbette { .. } => "Lower turret".into(),
        DockJob::Move { from, to } => if to < from {
            "Move forward"
        } else {
            "Move aft"
        }
        .into(),
        DockJob::Replace { at, with } => exchange_name(run, at, with).into(),
        DockJob::Tubes { at } => {
            let last = run.ship.design().modules().len() - 1;
            match at {
                0 => "Bow torpedo tubes",
                _ if at == last => "Stern torpedo tubes",
                _ => "Torpedo tubes",
            }
            .into()
        }
        DockJob::Railgun { .. } => "Bow railgun".into(),
    }
}
fn button_paint(selected: bool, confirm: bool, hover: bool) -> Color {
    match (selected, confirm, hover) {
        (_, true, true) => Color::srgb_u8(255, 204, 111),
        (_, true, false) => brass(),
        (true, _, _) => Color::srgb_u8(66, 60, 39),
        (_, _, true) => Color::srgb_u8(48, 73, 76),
        _ => Color::srgb_u8(32, 48, 51),
    }
}
fn text(cmd: &mut Commands, parent: Entity, words: impl Into<String>, size: f32, color: Color) {
    cmd.spawn((
        Text::new(words.into()),
        TextFont::from_font_size(size),
        TextColor(color),
        ChildOf(parent),
    ));
}
fn node(cmd: &mut Commands, parent: Entity, node: Node, color: Color) -> Entity {
    cmd.spawn((node, BackgroundColor(color), ChildOf(parent)))
        .id()
}
fn button(
    cmd: &mut Commands,
    parent: Entity,
    action: Option<Action>,
    selected: bool,
    confirm: bool,
    node: Node,
) -> Entity {
    let mut entity = cmd.spawn((
        node,
        BackgroundColor(if action.is_some() {
            button_paint(selected, confirm, false)
        } else {
            panel()
        }),
        BorderColor::all(if selected || confirm && action.is_some() {
            brass()
        } else {
            rule()
        }),
        ChildOf(parent),
    ));
    if let Some(action) = action {
        entity.insert((
            action,
            RelativeCursorPosition::default(),
            YardButton { selected, confirm },
        ));
    }
    entity.id()
}
/// A tile's price in yard points, in its top corner by the spanner.
fn price_tag(cmd: &mut Commands, tile: Entity, art: &Insignia, cost: u16, ink: Color) {
    let price = cmd
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: px(3),
                right: px(4),
                column_gap: px(2),
                align_items: AlignItems::Center,
                ..default()
            },
            ChildOf(tile),
        ))
        .id();
    icon(cmd, price, art.order.clone(), ink, 9.);
    text(cmd, price, cost.to_string(), 10., ink);
}
fn icon(cmd: &mut Commands, parent: Entity, image: Handle<Image>, color: Color, size: f32) {
    cmd.spawn((
        ImageNode {
            image,
            color,
            ..default()
        },
        Node {
            width: px(size),
            height: px(size),
            ..default()
        },
        ChildOf(parent),
    ));
}

/// A pictogram and a figure side by side.
fn badge(
    cmd: &mut Commands,
    parent: Entity,
    image: Handle<Image>,
    color: Color,
    words: impl Into<String>,
    size: f32,
) {
    let row = node(
        cmd,
        parent,
        Node {
            align_items: AlignItems::Center,
            column_gap: px(5),
            ..default()
        },
        Color::NONE,
    );
    icon(cmd, row, image, color, 14.);
    text(cmd, row, words, size, color);
}

fn spacer(cmd: &mut Commands, parent: Entity) {
    node(
        cmd,
        parent,
        Node {
            flex_grow: 1.,
            ..default()
        },
        Color::NONE,
    );
}

/// The yard's panels. With `ask`, the way out carries the playtest feedback sheet for the
/// round just sailed.
pub fn screen(
    cmd: &mut Commands,
    root: Entity,
    run: &Campaign,
    battle: &Encounter,
    art: &Insignia,
    reason: LegEnd,
    ask: bool,
) {
    let root = cmd.spawn((
        mooring::YardControls,
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
        ChildOf(root),
    )).id();
    // The length a section carried over a seam would add, measured under where it goes.
    let measure = cmd
        .spawn((
            Dimension,
            Node {
                position_type: PositionType::Absolute,
                display: Display::None,
                height: px(26),
                border: UiRect {
                    left: px(2),
                    right: px(2),
                    bottom: px(2),
                    ..default()
                },
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BorderColor::all(cyan()),
            ChildOf(root),
        ))
        .id();
    let caption = node(
        cmd,
        measure,
        Node {
            padding: UiRect::axes(px(5), px(1)),
            ..default()
        },
        panel(),
    );
    text(cmd, caption, "+5 m", 15., cyan());
    header(cmd, root, run, battle, art, reason);

    // The section under the cursor, named above it each frame.
    let tag = cmd
        .spawn((
            HoverTag,
            Node {
                position_type: PositionType::Absolute,
                display: Display::None,
                padding: UiRect::axes(px(7), px(3)),
                border: UiRect::all(px(1)),
                column_gap: px(5),
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(panel()),
            BorderColor::all(rule()),
            ChildOf(root),
        ))
        .id();
    cmd.spawn((
        HoverIcon,
        ImageNode {
            image: art.hull.clone(),
            color: paper(),
            ..default()
        },
        Node {
            width: px(14),
            height: px(14),
            ..default()
        },
        ChildOf(tag),
    ));
    cmd.spawn((
        HoverText,
        Text::new(""),
        TextFont::from_font_size(13.),
        TextColor(paper()),
        ChildOf(tag),
    ));
    cmd.spawn((
        Leader,
        Node {
            position_type: PositionType::Absolute,
            display: Display::None,
            width: px(2),
            ..default()
        },
        BackgroundColor(brass()),
        ChildOf(root),
    ));

    ledgers(cmd, root, run, art);
    floor(cmd, root, run, art, ask);
    callout(cmd, root, run, art);
    // Drawn last, so the carried section passes over every panel.
    cmd.spawn((
        Ghost,
        ImageNode {
            image: art.add_bay.clone(),
            color: paper(),
            ..default()
        },
        Node {
            position_type: PositionType::Absolute,
            display: Display::None,
            width: px(30),
            height: px(30),
            ..default()
        },
        ChildOf(root),
    ));
}

/// The orders made on one section and not yet built, listed on the water under it.
#[derive(Component)]
pub struct Ledger(pub usize);

fn ledgers(cmd: &mut Commands, root: Entity, run: &Campaign, art: &Insignia) {
    let Some(plan) = run.plan() else { return };
    let mut sections: Vec<usize> = plan.orders().iter().filter_map(|o| plan.place(o)).collect();
    sections.sort_unstable();
    sections.dedup();
    for at in sections {
        // The selected section's orders run across in a row over its callout, in the room
        // the callout keeps for them, so ordering does not move the tiles. The others are
        // stacked under their sections.
        let across = at == run.dock_module;
        let list = cmd
            .spawn((
                Ledger(at),
                Solid,
                RelativeCursorPosition::default(),
                Node {
                    position_type: PositionType::Absolute,
                    display: Display::None,
                    flex_direction: if across {
                        FlexDirection::Row
                    } else {
                        FlexDirection::Column
                    },
                    flex_wrap: FlexWrap::Wrap,
                    max_width: if across {
                        px(OPTIONS_WIDTH + FIGURES_WIDTH)
                    } else {
                        Val::Auto
                    },
                    row_gap: px(3),
                    column_gap: px(3),
                    padding: UiRect::all(px(4)),
                    border: UiRect::top(px(2)),
                    ..default()
                },
                BackgroundColor(panel()),
                BorderColor::all(cyan()),
                ChildOf(root),
            ))
            .id();
        for group in order_groups(run, |order| plan.place(order) == Some(at)) {
            order_row(cmd, list, run, art, &group);
        }
    }
}

/// The orders `listed` picks out, the same work made more than once gathered into one
/// group, in the order each was first made. Each group lists its orders' places in the
/// plan, oldest first.
fn order_groups(
    run: &Campaign,
    listed: impl Fn(&shipvivor_campaign::Order) -> bool,
) -> Vec<Vec<usize>> {
    let Some(plan) = run.plan() else {
        return Vec::new();
    };
    let mut groups: Vec<(DockJob, String, Vec<usize>)> = Vec::new();
    for (index, order) in plan.orders().iter().enumerate() {
        if !listed(order) {
            continue;
        }
        let caption = order_caption(run, index, order);
        match groups
            .iter_mut()
            .find(|(job, words, _)| *job == order.job && *words == caption)
        {
            Some((.., group)) => group.push(index),
            None => groups.push((order.job, caption, vec![index])),
        }
    }
    groups.into_iter().map(|(.., group)| group).collect()
}

/// What an order not yet built is called on its row.
fn order_caption(run: &Campaign, index: usize, order: &shipvivor_campaign::Order) -> String {
    match order.job {
        // The class this order made of her. Any hull ordered after it made a heavier one.
        DockJob::WidenBeam => {
            let later = run.plan().map_or(0, |plan| {
                (plan.orders().iter().skip(index + 1))
                    .filter(|o| o.job == DockJob::WidenBeam)
                    .count()
            });
            let classes = shipvivor_campaign::ShipBeam::ALL;
            let now = classes.iter().position(|&class| class == run.beam_class());
            now.and_then(|at| at.checked_sub(later))
                .map_or(run.beam_class(), |at| classes[at])
                .name()
                .to_string()
        }
        job => catalog::order_caption(job, run),
    }
}

/// Orders not yet built of the same work: what it is, how many times it was made, and
/// what they cost together. A click takes back the latest of them.
fn order_row(cmd: &mut Commands, parent: Entity, run: &Campaign, art: &Insignia, group: &[usize]) {
    let Some(plan) = run.plan() else { return };
    let (Some(&first), Some(&latest)) = (group.first(), group.last()) else {
        return;
    };
    let order = &plan.orders()[first];
    let row = button(
        cmd,
        parent,
        Some(Action::Undo(latest)),
        false,
        false,
        Node {
            height: px(24),
            padding: UiRect::axes(px(6), px(0)),
            column_gap: px(5),
            align_items: AlignItems::Center,
            border: UiRect::all(px(1)),
            ..default()
        },
    );
    icon(
        cmd,
        row,
        catalog::tile_art(order.job, run, art),
        cyan(),
        14.,
    );
    text(cmd, row, order_caption(run, first, order), 12., paper());
    if group.len() > 1 {
        text(cmd, row, format!("×{}", group.len()), 12., cyan());
    }
    spacer(cmd, row);
    let cost: u16 = group.iter().map(|&i| plan.orders()[i].cost).sum();
    if cost > 0 {
        icon(cmd, row, art.order.clone(), brass(), 11.);
        text(cmd, row, cost.to_string(), 12., brass());
    } else {
        text(cmd, row, "Free", 11., muted());
    }
    icon(cmd, row, art.undo.clone(), muted(), 10.);
}

/// The refits of the selected section, hung under it, with the figures for the one under
/// the cursor beside them.
fn callout(cmd: &mut Commands, root: Entity, run: &Campaign, art: &Insignia) {
    let callout = cmd
        .spawn((
            Callout,
            Solid,
            RelativeCursorPosition::default(),
            Node {
                position_type: PositionType::Absolute,
                display: Display::None,
                padding: UiRect::all(px(12)),
                column_gap: px(14),
                border: UiRect::top(px(2)),
                align_items: AlignItems::FlexStart,
                ..default()
            },
            BackgroundColor(panel()),
            BorderColor::all(brass()),
            ChildOf(root),
        ))
        .id();
    let options = node(
        cmd,
        callout,
        Node {
            flex_direction: FlexDirection::Column,
            min_width: px(170),
            max_width: px(OPTIONS_WIDTH),
            row_gap: px(6),
            ..default()
        },
        Color::NONE,
    );
    let head = node(
        cmd,
        options,
        Node {
            align_items: AlignItems::Center,
            column_gap: px(8),
            ..default()
        },
        Color::NONE,
    );
    let at = run.dock_module;
    let jobs = run.dock_jobs();
    icon(cmd, head, section_art(run, at, art), brass(), 22.);
    text(cmd, head, section_name(run, at), 17., brass());
    spacer(cmd, head);
    let design = run.ship.design();
    if at == 0 || at + 1 >= design.modules().len() {
        let row = node(
            cmd,
            options,
            Node {
                align_items: AlignItems::Center,
                column_gap: px(6),
                ..default()
            },
            Color::NONE,
        );
        icon(cmd, row, art.lock.clone(), muted(), 14.);
        text(cmd, row, "Fixed", 13., muted());
        return;
    }
    // Every main turret aboard, with this bay's own in brass.
    let here = design
        .gun_stations()
        .iter()
        .filter(|g| g.berth.module == at)
        .count();
    proposal::pips(
        cmd,
        head,
        &[(here, brass()), (run.main_turrets() - here, paper())],
        run.beam_class().most_turrets(),
    );
    catalog::options(cmd, options, run, art, &jobs);
    // The figures for the refit picked out with the keys, or else for the order just made
    // here, read against the ship as she stood before it. Their column keeps its room when
    // there is neither.
    let receipt = run.dock_receipt.as_ref().filter(|receipt| !receipt.on_hull);
    match (run.dock_job().filter(|job| jobs.contains(job)), receipt) {
        (Some(job), _) => order_card(cmd, callout, run, art, job, true, None),
        (None, Some(receipt)) => order_card(
            cmd,
            callout,
            &receipt.before(),
            art,
            receipt.job,
            true,
            Some(receipt.spent),
        ),
        (None, None) => {
            let spec = figures(cmd, callout, true);
            text(cmd, spec, "Click a refit to order it", 13., muted());
        }
    }
}

/// Height reserved for changing figures when there is room below the selected section.
const CALLOUT_HEIGHT: f32 = 290.;

/// The column a refit's figures stand in, beside the options or on top of the hull panel.
fn figures(cmd: &mut Commands, parent: Entity, column: bool) -> Entity {
    cmd.spawn((
        Node {
            flex_direction: FlexDirection::Column,
            width: px(FIGURES_WIDTH),
            row_gap: px(7),
            padding: if column {
                UiRect::left(px(14))
            } else {
                UiRect::bottom(px(4))
            },
            border: if column {
                UiRect::left(px(1))
            } else {
                UiRect::ZERO
            },
            ..default()
        },
        BorderColor::all(rule()),
        ChildOf(parent),
    ))
    .id()
}

/// A refit's figures: its name, what it changes, and what it costs. Picked out with the
/// keys, its price orders it. Already ordered, `booked` holds the points the order took,
/// and `run` is the yard as it stood before it, so the figures read as the change it made.
fn order_card(
    cmd: &mut Commands,
    parent: Entity,
    run: &Campaign,
    art: &Insignia,
    job: DockJob,
    column: bool,
    booked: Option<i32>,
) {
    let spec = figures(cmd, parent, column);
    text(cmd, spec, job_name(job, run), 16., paper());
    if catalog::ship_wide(job) {
        text(cmd, spec, "ALL TURRETS", 10., cyan());
    }
    proposal::details(cmd, spec, run, art, job);
    let fits = job.fits(run);
    let cost = run.price(job);
    let left = run.points_after(job);
    let enabled = fits && left.is_some();
    // An empty bay that leaves too few points for a turret has nothing to put on it.
    if let Some(left) = left.filter(|_| enabled && run.leaves_bay_empty(job)) {
        badge(
            cmd,
            spec,
            art.order.clone(),
            brass(),
            format!(
                "{left} point{} left: this bay sails empty",
                if left == 1 { "" } else { "s" }
            ),
            12.,
        );
    }
    // Ordered: the points it took, or gave back by taking back an earlier order. It stands
    // where the price would, at the price's height, so nothing moves.
    if let Some(spent) = booked {
        let chip = node(
            cmd,
            spec,
            Node {
                height: px(34),
                padding: UiRect::axes(px(10), px(0)),
                column_gap: px(6),
                align_items: AlignItems::Center,
                border: UiRect::all(px(1)),
                ..default()
            },
            Color::NONE,
        );
        cmd.entity(chip).insert(BorderColor::all(cyan()));
        if spent == 0 {
            text(cmd, chip, "Free", 14., cyan());
        } else {
            icon(cmd, chip, art.order.clone(), cyan(), 14.);
            text(cmd, chip, spent.unsigned_abs().to_string(), 15., cyan());
        }
        let words = if spent < 0 {
            "  Refunded"
        } else {
            "  On order"
        };
        text(cmd, chip, words, 14., cyan());
        return;
    }
    // A fitting at its last rank, or a bore she already mounts, is done, not locked. Work
    // the yard can make is ordered from its price: what it books, less what any order it
    // takes back gives.
    let quote = run.quote(job);
    let enabled = quote.is_some();
    let done = catalog::fully_fitted(job, run) || !enabled && fits && left.is_some();
    let cost = quote.map_or(i32::from(cost), |spent| spent.max(0));
    let price = button(
        cmd,
        spec,
        enabled.then_some(Action::Confirm),
        false,
        true,
        Node {
            height: px(34),
            padding: UiRect::axes(px(10), px(0)),
            column_gap: px(6),
            align_items: AlignItems::Center,
            border: UiRect::all(px(1)),
            ..default()
        },
    );
    let ink = if enabled {
        panel()
    } else if done {
        cyan()
    } else if !fits {
        muted()
    } else {
        cards::Change::Cost.color()
    };
    if !enabled {
        cmd.entity(price)
            .insert((BorderColor::all(ink), BackgroundColor(Color::NONE)));
    }
    if done {
        text(cmd, price, "Fitted", 14., ink);
        return;
    }
    if !fits {
        icon(cmd, price, art.lock.clone(), ink, 14.);
        text(cmd, price, "Locked", 14., ink);
        return;
    }
    if cost > 0 {
        icon(cmd, price, art.order.clone(), ink, 14.);
        text(cmd, price, cost.to_string(), 15., ink);
    } else {
        text(cmd, price, "Free", 14., ink);
    }
    if enabled {
        text(cmd, price, "  Order  [Enter]", 14., ink);
    } else {
        text(cmd, price, " Short of points", 13., ink);
    }
}

/// The floor of the yard: work on the hull as a whole, the stock of whole sections to
/// drag onto the ship, and the way out: build the orders, then sail.
fn floor(cmd: &mut Commands, root: Entity, run: &Campaign, art: &Insignia, ask: bool) {
    let floor = cmd
        .spawn((
            Floor,
            Node {
                position_type: PositionType::Absolute,
                left: px(16),
                right: px(16),
                bottom: px(12),
                align_items: AlignItems::FlexEnd,
                column_gap: px(12),
                ..default()
            },
            ChildOf(root),
        ))
        .id();
    let shelf = |cmd: &mut Commands, accent: Color| {
        cmd.spawn((
            Solid,
            RelativeCursorPosition::default(),
            Node {
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(px(10)),
                row_gap: px(7),
                border: UiRect::top(px(2)),
                ..default()
            },
            BackgroundColor(panel()),
            BorderColor::all(accent),
            ChildOf(floor),
        ))
        .id()
    };
    let title = |cmd: &mut Commands, parent: Entity, image: Handle<Image>, words: &str| {
        let row = node(
            cmd,
            parent,
            Node {
                align_items: AlignItems::Center,
                column_gap: px(8),
                ..default()
            },
            Color::NONE,
        );
        icon(cmd, row, image, brass(), 18.);
        text(cmd, row, words, 15., brass());
        row
    };

    // The hull as a whole: how long and how wide she is, and the work on both. The
    // figures for the hull work just ordered float above the panel, so nothing moves.
    let hull = shelf(cmd, brass());
    let receipt = run.dock_receipt.as_ref().filter(|receipt| receipt.on_hull);
    if let Some(receipt) = receipt {
        let float = cmd
            .spawn((
                Solid,
                RelativeCursorPosition::default(),
                Node {
                    position_type: PositionType::Absolute,
                    left: px(0),
                    bottom: percent(100),
                    margin: UiRect::bottom(px(6)),
                    padding: UiRect::all(px(10)),
                    border: UiRect::top(px(2)),
                    ..default()
                },
                BackgroundColor(panel()),
                BorderColor::all(brass()),
                ChildOf(hull),
            ))
            .id();
        order_card(
            cmd,
            float,
            &receipt.before(),
            art,
            receipt.job,
            false,
            Some(receipt.spent),
        );
    }
    let head = title(cmd, hull, art.hull.clone(), "HULL");
    // The class she is built to now.
    text(cmd, head, run.class_name(run.beam_class()), 12., cyan());
    spacer(cmd, head);
    let design = run.ship.design();
    let figures = node(
        cmd,
        hull,
        Node {
            column_gap: px(12),
            ..default()
        },
        Color::NONE,
    );
    badge(
        cmd,
        figures,
        art.length.clone(),
        paper(),
        format!("{:.0} m", design.length()),
        14.,
    );
    badge(
        cmd,
        figures,
        art.beam.clone(),
        paper(),
        format!("{:.1} m", design.beam()),
        14.,
    );
    // Hull work on order, each with its price, taken back with a click.
    if let Some(plan) = run.plan() {
        let list = node(
            cmd,
            hull,
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(3),
                ..default()
            },
            Color::NONE,
        );
        let hull_work =
            |order: &shipvivor_campaign::Order| plan.place(order).is_none() && !matches!(order.job, DockJob::Deal(_));
        for group in order_groups(run, hull_work) {
            order_row(cmd, list, run, art, &group);
        }
    }
    let works = node(
        cmd,
        hull,
        Node {
            column_gap: px(4),
            ..default()
        },
        Color::NONE,
    );
    let need = need(run);
    for job in run.hull_jobs() {
        let refused = run.refusal(job);
        // A click orders the work at once. Work the yard cannot make, or the points left
        // cannot pay for, takes no click.
        let orderable = run.quote(job).is_some();
        let tint = if orderable { paper() } else { rule() };
        let tile = button(
            cmd,
            works,
            orderable.then_some(Action::Draft(job)),
            false,
            false,
            Node {
                // The hull's next class is named in full, and a lock names the class
                // the plate waits on.
                width: px(if job == DockJob::WidenBeam { 104 } else { 80 }),
                height: px(50),
                border: UiRect::all(px(1)),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                row_gap: px(3),
                ..default()
            },
        );
        if need == Some(Need::Job(job)) {
            cmd.entity(tile).insert(Beckon);
        }
        let (image, words) = match job {
            DockJob::Fitting(card) => (
                art.fitting(card),
                if job.fits(run) {
                    catalog::caption(job, run).to_string()
                } else {
                    "Full".to_string()
                },
            ),
            // The hull is rebuilt as the next class up, which the tile names.
            _ => (
                art.beam.clone(),
                match (refused, run.beam_class().next()) {
                    (Some(Refusal::Widest), _) | (_, None) => "Heaviest".to_string(),
                    (_, Some(next)) => run.class_name(next).to_string(),
                },
            ),
        };
        icon(cmd, tile, image, tint, 22.);
        if refused.is_none() && job.fits(run) {
            let ink = if orderable {
                brass()
            } else {
                cards::Change::Cost.color()
            };
            price_tag(cmd, tile, art, run.price(job), ink);
        }
        // A step the hull is not ready for shows what it waits on, as the stock tiles do:
        // thicker armor on a heavier class of hull, and a heavier class on a longer hull.
        let waits = match refused {
            Some(Refusal::Beam(beam)) => Some((None, run.class_short_name(beam).to_string())),
            Some(Refusal::Length(metres)) => {
                Some((Some(art.length.clone()), format!("{metres} m")))
            }
            _ => None,
        };
        match waits {
            // A new hull keeps its name, and what it waits on stands in the corner where
            // its price will.
            Some((image, wait)) if job == DockJob::WidenBeam => {
                let corner = node(
                    cmd,
                    tile,
                    Node {
                        position_type: PositionType::Absolute,
                        top: px(3),
                        right: px(4),
                        column_gap: px(2),
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    Color::NONE,
                );
                icon(cmd, corner, art.lock.clone(), muted(), 9.);
                if let Some(image) = image {
                    icon(cmd, corner, image, muted(), 9.);
                }
                text(cmd, corner, wait, 10., muted());
                text(cmd, tile, words, 10., tint);
            }
            Some((image, words)) => {
                let caption = node(
                    cmd,
                    tile,
                    Node {
                        align_items: AlignItems::Center,
                        column_gap: px(3),
                        ..default()
                    },
                    Color::NONE,
                );
                icon(cmd, caption, art.lock.clone(), muted(), 9.);
                if let Some(image) = image {
                    icon(cmd, caption, image, muted(), 9.);
                }
                text(cmd, caption, words, 10., muted());
            }
            None => text(cmd, tile, words, 10., tint),
        }
    }

    // The yard's stock: whole sections, each dragged to the seam it should go into.
    let tray = shelf(cmd, rule());
    let head = title(cmd, tray, art.add_bay.clone(), "MODULES");
    text(cmd, head, "Drag onto the ship", 12., cyan());
    let row = node(
        cmd,
        tray,
        Node {
            column_gap: px(6),
            ..default()
        },
        Color::NONE,
    );
    for module in run.stock() {
        let refused = run.stock_refusal(module);
        let tint = if refused.is_some() { rule() } else { paper() };
        let tile = cmd
            .spawn((
                StockTile {
                    module,
                    refused: refused.is_some(),
                },
                RelativeCursorPosition::default(),
                Node {
                    // Wide enough for the class of hull a locked section waits on.
                    width: px(80),
                    height: px(62),
                    border: UiRect::all(px(1)),
                    flex_direction: FlexDirection::Column,
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    row_gap: px(3),
                    ..default()
                },
                BackgroundColor(panel()),
                BorderColor::all(rule()),
                ChildOf(row),
            ))
            .id();
        if need == Some(Need::Stock(module)) {
            cmd.entity(tile).insert(Beckon);
        }
        // A price the yard cannot pay is red.
        let ink = if refused.is_some() {
            rule()
        } else if run
            .points_after(DockJob::Insert { at: 1, module })
            .is_none()
        {
            cards::Change::Cost.color()
        } else {
            brass()
        };
        price_tag(cmd, tile, art, module.cost(), ink);
        icon(cmd, tile, catalog::stock_art(module, art), tint, 24.);
        let caption = node(
            cmd,
            tile,
            Node {
                align_items: AlignItems::Center,
                column_gap: px(3),
                ..default()
            },
            Color::NONE,
        );
        match refused {
            None => text(cmd, caption, catalog::stock_caption(module), 10., tint),
            Some(why) => {
                icon(cmd, caption, art.lock.clone(), muted(), 9.);
                let (image, words) = match why {
                    // The class of hull it waits on.
                    Refusal::Beam(beam) => (None, run.class_short_name(beam).to_string()),
                    Refusal::Longest => (Some(art.length.clone()), "Max".to_string()),
                    Refusal::Full(_)
                    | Refusal::Length(_)
                    | Refusal::Section(_)
                    | Refusal::Widest => (None, "Full".to_string()),
                };
                if let Some(image) = image {
                    icon(cmd, caption, image, muted(), 9.);
                }
                text(cmd, caption, words, 10., muted());
            }
        }
    }

    spacer(cmd, floor);
    finish(cmd, floor, run, art, ask);
}

/// The way out of the yard, big enough to find at a glance, with the points left to spend
/// above it: lock in the orders, then sail. It does its own work whatever refit is picked
/// out, and says that points left over are banked for the next yard.
fn finish(cmd: &mut Commands, parent: Entity, run: &Campaign, art: &Insignia, ask: bool) {
    let plan = run.plan();
    let points = run.points();
    let plural = |n: usize| if n == 1 { "" } else { "s" };
    let stack = node(
        cmd,
        parent,
        Node {
            flex_direction: FlexDirection::Column,
            row_gap: px(6),
            ..default()
        },
        Color::NONE,
    );
    // How the round just sailed played, scored on the way out: a click saves it.
    if ask {
        let heading = format!("RATE ROUND {}", run.stage.round());
        let card = crate::ui::feedback::card(cmd, stack, &heading);
        cmd.entity(card)
            .insert((Solid, RelativeCursorPosition::default()));
        // Set apart from the points and the way out below it.
        cmd.entity(card).entry::<Node>().and_modify(|mut node| {
            node.margin = UiRect::bottom(px(6));
        });
    }
    // The points left once the orders are built, and what the orders cost. Test mode's
    // yard charges nothing: it shows what her work has come to, over what a run brings.
    let shelf = cmd
        .spawn((
            Solid,
            RelativeCursorPosition::default(),
            Node {
                padding: UiRect::axes(px(12), px(7)),
                flex_direction: FlexDirection::Column,
                row_gap: px(4),
                align_items: AlignItems::Center,
                border: UiRect::top(px(2)),
                ..default()
            },
            BackgroundColor(panel()),
            BorderColor::all(brass()),
            ChildOf(stack),
        ))
        .id();
    let purse = node(
        cmd,
        shelf,
        Node {
            column_gap: px(10),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        Color::NONE,
    );
    let words = if run.is_exercise() {
        format!("{} spent", run.spent())
    } else {
        format!("{points} point{}", plural(points.into()))
    };
    badge(cmd, purse, art.order.clone(), brass(), words, 18.);
    if let Some(plan) = plan {
        text(
            cmd,
            purse,
            format!("({} on order)", plan.cost()),
            13.,
            cyan(),
        );
    }
    if run.is_exercise() {
        par_advisory(cmd, shelf, run);
    }
    let big = button(
        cmd,
        stack,
        Some(Action::Sail),
        false,
        true,
        Node {
            min_width: px(250),
            height: px(84),
            padding: UiRect::axes(px(26), px(8)),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            row_gap: px(5),
            border: UiRect::all(px(2)),
            ..default()
        },
    );
    cmd.entity(big)
        .insert((Solid, BorderColor::all(Color::srgb_u8(255, 226, 160))));
    let line = |cmd: &mut Commands| {
        node(
            cmd,
            big,
            Node {
                align_items: AlignItems::Center,
                column_gap: px(8),
                ..default()
            },
            Color::NONE,
        )
    };
    let top = line(cmd);
    let foot = line(cmd);
    if let Some(plan) = plan {
        let orders = plan.orders().len();
        icon(cmd, top, art.lock.clone(), panel(), 24.);
        text(cmd, top, "LOCK IN", 26., panel());
        // What the orders leave unspent is banked too, so say so before she locks in,
        // not only after: a lone point that buys nothing here is not lost.
        let banked = if points > 0 {
            format!(", {points} banked")
        } else {
            String::new()
        };
        text(
            cmd,
            foot,
            format!("{orders} order{}{banked}   [Enter]", plural(orders)),
            14.,
            panel(),
        );
    } else {
        icon(cmd, top, art.hull.clone(), panel(), 28.);
        text(cmd, top, "SAIL", 28., panel());
        // Points left over are banked for the next yard, not lost.
        if points > 0 {
            text(
                cmd,
                foot,
                format!("{points} point{} banked", plural(points.into())),
                14.,
                panel(),
            );
        }
        if run.is_exercise() {
            let sea = run.stage.mission().name;
            text(cmd, foot, format!("for {sea}   [Enter]"), 14., panel());
        } else {
            text(cmd, foot, "[Enter]", 14., panel());
        }
    }
}

/// Test mode's advisory under what her work has come to: what a run usually brings to
/// this round at this grade, how far over or under it she stands, and what par is made
/// of. Fittings a run is dealt free are bought here like any other work, or picked from
/// the table of cards as a hand would deal them; either way they count at the yard's
/// price, and the cards picked are set beside par's fittings on a line of their own.
fn par_advisory(cmd: &mut Commands, shelf: Entity, run: &Campaign) {
    let par = run.par();
    let card_price = DockJob::Fitting(shipvivor_campaign::Card::Loader).cost();
    let (spent, worth) = (run.spent() + run.dealt() * card_price, par.worth());
    let grade = if run.stage.is_opening() {
        String::new()
    } else {
        format!(", {}", run.grade.name().to_lowercase())
    };
    let (standing, ink) = match spent.cmp(&worth) {
        std::cmp::Ordering::Less => (format!("{} under", worth - spent), cyan()),
        std::cmp::Ordering::Equal => ("on par".to_string(), cyan()),
        std::cmp::Ordering::Greater => (
            format!("{} over", spent - worth),
            cards::Change::Cost.color(),
        ),
    };
    let line = node(
        cmd,
        shelf,
        Node {
            column_gap: px(8),
            align_items: AlignItems::Center,
            ..default()
        },
        Color::NONE,
    );
    text(
        cmd,
        line,
        format!("Par for round {}{grade}: {worth}", par.round),
        13.,
        paper(),
    );
    text(cmd, line, standing, 13., ink);
    let made_of = if worth == 0 {
        "A run begins here with a stock ship".to_string()
    } else {
        format!(
            "{} yard points + {} fittings, level {}",
            par.points, par.fittings, par.level
        )
    };
    text(cmd, shelf, made_of, 11., muted());
    // The cards picked against the fittings a run is dealt by now, and the points spent
    // in the yard against those it has earned.
    if worth > 0 {
        let split = node(
            cmd,
            shelf,
            Node {
                column_gap: px(10),
                align_items: AlignItems::Center,
                ..default()
            },
            Color::NONE,
        );
        let against = |have: u16, par: u16| {
            if have > par {
                cards::Change::Cost.color()
            } else {
                cyan()
            }
        };
        text(
            cmd,
            split,
            format!("Points {} / {}", run.spent(), par.points),
            12.,
            against(run.spent(), par.points),
        );
        text(
            cmd,
            split,
            format!("Cards {} / {}   [K]", run.dealt(), par.fittings),
            12.,
            against(run.dealt(), par.fittings),
        );
    }
}

/// The train of one main turret on the selected section, laid flat on the deck.
#[derive(Component)]
pub struct Fan(usize);

/// Metres from a turret to the rim of its traverse fan.
const FAN_REACH: f32 = 8.5;

/// A flat fan over the bearings a turret can train to: a pale sector with a bright rim
/// and bright edges where its arc stops. Bearings are from the bow, to starboard.
pub fn fan_mesh(station: &shipvivor_shipyard::GunStation, reach: f32) -> Mesh {
    use std::f32::consts::TAU;
    const STEPS: usize = 180;
    let fill = Color::srgba(0.49, 0.90, 0.85, 0.26);
    let edge = Color::srgba(0.55, 0.95, 0.90, 0.85);
    let along = |bearing: f32, r: f32| Vec3::new(bearing.sin() * r, 0., -bearing.cos() * r);
    let bearing = |i: usize| i as f32 * TAU / STEPS as f32;
    let mut mesh = crate::scene::Facets::default();
    let bears = |i: usize| station.bears(bearing(i % STEPS) + 0.5 * TAU / STEPS as f32);
    for i in 0..STEPS {
        if !bears(i) {
            continue;
        }
        let (a, b) = (bearing(i), bearing(i + 1));
        mesh.triangle([Vec3::ZERO, along(b, reach), along(a, reach)], fill);
        mesh.quad(
            [
                along(a, reach * 0.95),
                along(a, reach),
                along(b, reach),
                along(b, reach * 0.95),
            ],
            edge,
        );
        // Where the arc stops, a bright edge runs out to the rim.
        for (side, open) in [(a, !bears(i + STEPS - 1)), (b, !bears(i + 1))] {
            if open {
                let across = Vec3::new(side.cos(), 0., side.sin()) * 0.06;
                let tip = along(side, reach);
                mesh.quad([-across, across, tip + across, tip - across], edge);
            }
        }
    }
    mesh.finish()
}

/// Lay the traverse fans of the selected section's main turrets on the deck, as they
/// stand or as the refit under the cursor would leave them.
#[allow(clippy::type_complexity)]
pub fn fans(
    run: Res<Campaign>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut fans: Query<(&Fan, &mut Mesh3d, &mut Transform, &mut Visibility)>,
    mut last: Local<Option<(u32, usize, Option<DockJob>)>>,
) {
    if !matches!(run.screen(), Screen::Drydock(_)) {
        for (_, _, _, mut shown) in &mut fans {
            shown.set_if_neq(Visibility::Hidden);
        }
        *last = None;
        return;
    }
    let job = run.dock_job();
    let key = (run.dock_revision, run.dock_module, job);
    if *last == Some(key) {
        return;
    }
    *last = Some(key);
    let reshapes = |job: &DockJob| {
        matches!(
            job,
            DockJob::Barbette { .. } | DockJob::Move { .. } | DockJob::Replace { .. }
        )
    };
    let projected = job
        .filter(reshapes)
        .and_then(|job| run.projected_design(job));
    let design = projected.as_ref().unwrap_or(run.ship.design());
    let at = match job.filter(|_| projected.is_some()) {
        Some(DockJob::Move { to, .. }) => to,
        _ => run.dock_module,
    };
    let stations: Vec<_> = design
        .gun_stations()
        .into_iter()
        .filter(|g| g.berth.module == at)
        .collect();
    for (fan, mut mesh, mut pose, mut shown) in &mut fans {
        let Some(station) = stations.get(fan.0) else {
            shown.set_if_neq(Visibility::Hidden);
            continue;
        };
        *mesh = Mesh3d(meshes.add(fan_mesh(station, FAN_REACH)));
        *pose = Transform::from_xyz(station.abeam, 2.0 + station.lift(), -station.fore);
        shown.set_if_neq(Visibility::Inherited);
    }
}

fn header(
    cmd: &mut Commands,
    root: Entity,
    run: &Campaign,
    battle: &Encounter,
    art: &Insignia,
    reason: LegEnd,
) {
    let header = cmd
        .spawn((
            Solid,
            RelativeCursorPosition::default(),
            Node {
                position_type: PositionType::Absolute,
                top: px(0),
                left: px(0),
                right: px(0),
                padding: UiRect::axes(px(24), px(10)),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                border: UiRect::bottom(px(2)),
                ..default()
            },
            BackgroundColor(panel()),
            BorderColor::all(brass()),
            ChildOf(root),
        ))
        .id();
    let column = |cmd: &mut Commands, align: AlignItems| {
        node(
            cmd,
            header,
            Node {
                flex_direction: FlexDirection::Column,
                align_items: align,
                row_gap: px(4),
                ..default()
            },
            Color::NONE,
        )
    };
    let line = |cmd: &mut Commands, parent: Entity| {
        node(
            cmd,
            parent,
            Node {
                align_items: AlignItems::Center,
                column_gap: px(12),
                ..default()
            },
            Color::NONE,
        )
    };

    // Her length and beam are on the hull panel, with the work that changes them.
    let name = column(cmd, AlignItems::Start);
    let yard = if run.is_exercise() {
        "TEST YARD"
    } else {
        "DRYDOCK"
    };
    text(cmd, name, yard, 27., brass());
    let ship = line(cmd, name);
    badge(cmd, ship, art.hull.clone(), paper(), "BREAKWATER", 14.);
    text(cmd, name, "Click the ship to refit", 12., cyan());

    if run.is_exercise() {
        let briefing = column(cmd, AlignItems::Center);
        test_briefing(cmd, briefing, run);
        // The ships kept to fit out again, and the way back to the list of seas, with the
        // ship kept.
        let end = column(cmd, AlignItems::End);
        let seas = line(cmd, end);
        let tool = |cmd: &mut Commands, action, lit, words| {
            let tool = button(
                cmd,
                seas,
                Some(action),
                lit,
                false,
                Node {
                    height: px(34),
                    padding: UiRect::axes(px(12), px(0)),
                    align_items: AlignItems::Center,
                    border: UiRect::all(px(1)),
                    ..default()
                },
            );
            text(cmd, tool, words, 14., paper());
        };
        tool(cmd, Action::Cards, run.cards_open, "Cards   [K]");
        tool(cmd, Action::Presets, run.presets_open, "Presets   [P]");
        tool(cmd, Action::TestMode, false, "Change sea   [M]");
        if run.presets_open {
            preset_shelf(cmd, seas);
        }
        if run.cards_open {
            card_table(cmd, seas, run, art);
        }
        return;
    }

    let sortie = column(cmd, AlignItems::Center);
    text(cmd, sortie, leg_result(reason), 19., paper());
    let tally = line(cmd, sortie);
    let stars = node(
        cmd,
        tally,
        Node {
            column_gap: px(3),
            ..default()
        },
        Color::NONE,
    );
    for i in 0..shipvivor_campaign::MAX_STARS {
        let earned = i < run.stars();
        icon(
            cmd,
            stars,
            art.star.clone(),
            if earned { brass() } else { rule() },
            16.,
        );
    }
    text(
        cmd,
        tally,
        format!(
            "{} / {} bases",
            if reason == LegEnd::BasesDestroyed {
                battle.ports().len()
            } else {
                battle.ruined_yards()
            },
            battle.ports().len()
        ),
        13.,
        muted(),
    );
    // The clock pays on top of the stars, or says it was missed.
    if run.beat_clock() {
        text(
            cmd,
            tally,
            format!("Clock beaten  +{} pts", run.clock_points()),
            13.,
            brass(),
        );
    } else {
        text(cmd, tally, "Past the clock", 13., muted());
    }
    if run.survival_points() > 0 {
        text(
            cmd,
            tally,
            format!("Came through punishing  +{} pts", run.survival_points()),
            13.,
            brass(),
        );
    }

    // Her hull, as the dock has mended it. The points to spend stand over the way out.
    let orders = column(cmd, AlignItems::End);
    let hull = line(cmd, orders);
    let percent = run.hull_percent();
    icon(cmd, hull, art.hull.clone(), muted(), 14.);
    let gauge = node(
        cmd,
        hull,
        Node {
            width: px(90),
            height: px(8),
            ..default()
        },
        rule(),
    );
    node(
        cmd,
        gauge,
        Node {
            width: percent_of(percent),
            height: percent_of(100),
            ..default()
        },
        if percent >= 70 {
            Color::srgb_u8(126, 240, 160)
        } else if percent >= 40 {
            brass()
        } else {
            Color::srgb_u8(255, 122, 102)
        },
    );
    text(cmd, hull, format!("{percent}%"), 13., paper());
}

/// The middle of test mode's header: the sea she will sail and how, what holds it, and
/// how the last sortie from this yard went.
/// Test mode's kept ships, dropped down under the yard's buttons: a slot a row, each
/// to keep the ship as she stands in, or to rebuild her as the ship kept there.
fn preset_shelf(cmd: &mut Commands, under: Entity) {
    let shelf = cmd
        .spawn((
            Solid,
            RelativeCursorPosition::default(),
            GlobalZIndex(10),
            Node {
                position_type: PositionType::Absolute,
                top: percent(100),
                right: px(0),
                margin: UiRect::top(px(12)),
                width: px(560),
                padding: UiRect::all(px(12)),
                flex_direction: FlexDirection::Column,
                row_gap: px(6),
                border: UiRect::all(px(1)),
                ..default()
            },
            BackgroundColor(panel()),
            BorderColor::all(brass()),
            ChildOf(under),
        ))
        .id();
    text(cmd, shelf, "SHIP PRESETS", 14., brass());
    text(
        cmd,
        shelf,
        "Save keeps the ship as she stands. Load rebuilds her, sound and with nothing on order.",
        12.,
        muted(),
    );
    for (slot, kept) in crate::presets::shelf().into_iter().enumerate() {
        let row = node(
            cmd,
            shelf,
            Node {
                align_items: AlignItems::Center,
                column_gap: px(8),
                padding: UiRect::axes(px(8), px(5)),
                ..default()
            },
            Color::srgb_u8(24, 38, 41),
        );
        text(cmd, row, (slot + 1).to_string(), 16., brass());
        let about = node(
            cmd,
            row,
            Node {
                flex_direction: FlexDirection::Column,
                flex_grow: 1.,
                row_gap: px(1),
                ..default()
            },
            Color::NONE,
        );
        let readable = match kept {
            crate::presets::Slot::Empty => {
                text(cmd, about, "Empty", 13., muted());
                false
            }
            crate::presets::Slot::Unreadable => {
                text(cmd, about, "Kept by an older build: save over it", 13., muted());
                false
            }
            crate::presets::Slot::Kept { summary, saved_at } => {
                text(cmd, about, summary, 13., paper());
                text(cmd, about, crate::presets::age(saved_at), 11., muted());
                true
            }
        };
        for (action, words) in [
            (Some(Action::SavePreset(slot)), "Save"),
            (readable.then_some(Action::LoadPreset(slot)), "Load"),
        ] {
            let tool = button(
                cmd,
                row,
                action,
                false,
                false,
                Node {
                    width: px(64),
                    height: px(30),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    border: UiRect::all(px(1)),
                    ..default()
                },
            );
            text(
                cmd,
                tool,
                words,
                13.,
                if action.is_some() { paper() } else { rule() },
            );
        }
    }
}

/// Test mode's table of cards, dropped down under the yard's buttons: every card a
/// level-up hand can deal a ship of her line, with its rank and how many have been
/// picked, beside par's fittings for the round. A click fits one as a hand would deal it;
/// the − on a card picked takes the last of them back.
fn card_table(cmd: &mut Commands, under: Entity, run: &Campaign, art: &Insignia) {
    let table = cmd
        .spawn((
            Solid,
            RelativeCursorPosition::default(),
            GlobalZIndex(10),
            Node {
                position_type: PositionType::Absolute,
                top: percent(100),
                right: px(0),
                margin: UiRect::top(px(12)),
                width: px(700),
                padding: UiRect::all(px(12)),
                flex_direction: FlexDirection::Column,
                row_gap: px(8),
                border: UiRect::all(px(1)),
                ..default()
            },
            BackgroundColor(panel()),
            BorderColor::all(brass()),
            ChildOf(under),
        ))
        .id();
    let par = run.par();
    let head = node(
        cmd,
        table,
        Node {
            column_gap: px(12),
            align_items: AlignItems::Center,
            ..default()
        },
        Color::NONE,
    );
    text(cmd, head, "CARDS", 14., brass());
    text(
        cmd,
        head,
        format!("{} picked", run.dealt()),
        14.,
        if run.dealt() > par.fittings {
            cards::Change::Cost.color()
        } else {
            paper()
        },
    );
    text(
        cmd,
        head,
        format!(
            "A run has been dealt about {} by round {}",
            par.fittings, par.round
        ),
        12.,
        muted(),
    );
    text(
        cmd,
        table,
        "Click a card to fit it as a level-up hand would deal it, free of yard points. − takes one back.",
        12.,
        muted(),
    );
    // Picked cards by kind, the latest order of each to take back.
    let plan = run.plan();
    let picked = |card: Card| -> (usize, Option<usize>) {
        let Some(plan) = plan else { return (0, None) };
        let picks: Vec<usize> = (plan.orders().iter().enumerate())
            .filter(|(_, o)| o.job == DockJob::Deal(card))
            .map(|(i, _)| i)
            .collect();
        (picks.len(), picks.last().copied())
    };
    let grid = node(
        cmd,
        table,
        Node {
            flex_wrap: FlexWrap::Wrap,
            column_gap: px(5),
            row_gap: px(5),
            ..default()
        },
        Color::NONE,
    );
    let design = run.ship.design();
    for &(card, _) in shipvivor_campaign::DECK {
        if !run.hull.takes(card) {
            continue;
        }
        let job = DockJob::Deal(card);
        let open = job.fits(run);
        let face = cards::face(card, run.fittings, design, run.hull.protection());
        let rarity = run.fittings.rarity(card).or(card.rarity());
        let (count, latest) = picked(card);
        let tile = cmd
            .spawn((
                Node {
                    width: px(108),
                    height: px(64),
                    padding: UiRect::axes(px(6), px(4)),
                    flex_direction: FlexDirection::Column,
                    justify_content: JustifyContent::SpaceBetween,
                    border: UiRect::all(px(1)),
                    ..default()
                },
                BackgroundColor(button_paint(count > 0, false, false)),
                BorderColor::all(match rarity {
                    Some(rarity) if open => cards::Gem::color(rarity),
                    _ => rule(),
                }),
                ChildOf(grid),
            ))
            .id();
        if open {
            cmd.entity(tile).insert((
                Action::Deal(card),
                RelativeCursorPosition::default(),
                YardButton {
                    selected: count > 0,
                    confirm: false,
                },
            ));
        }
        let ink = if open || count > 0 { paper() } else { rule() };
        let top = node(
            cmd,
            tile,
            Node {
                column_gap: px(4),
                align_items: AlignItems::Center,
                ..default()
            },
            Color::NONE,
        );
        icon(
            cmd,
            top,
            art.fitting(card),
            if open { cyan() } else { rule() },
            16.,
        );
        spacer(cmd, top);
        if count > 0 {
            text(cmd, top, format!("×{count}"), 13., cyan());
        }
        text(cmd, tile, face.name, 11., ink);
        let foot = node(
            cmd,
            tile,
            Node {
                align_items: AlignItems::Center,
                ..default()
            },
            Color::NONE,
        );
        let rank = match face.rank() {
            (now, Some(most)) => format!("{now} / {most}"),
            (now, None) if now > 0 => format!("rank {now}"),
            _ => String::new(),
        };
        text(cmd, foot, rank, 10., muted());
        spacer(cmd, foot);
        if let Some(latest) = latest {
            let back = button(
                cmd,
                foot,
                Some(Action::Undo(latest)),
                false,
                false,
                Node {
                    width: px(20),
                    height: px(16),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    border: UiRect::all(px(1)),
                    ..default()
                },
            );
            text(cmd, back, "−", 12., paper());
        }
    }
}

fn test_briefing(cmd: &mut Commands, column: Entity, run: &Campaign) {
    let stage = run.stage;
    let grade = if stage.is_opening() {
        String::new()
    } else {
        format!("   /   {}", run.grade.name())
    };
    text(
        cmd,
        column,
        format!(
            "{}   /   Round {} of {}{grade}",
            stage.mission().name,
            stage.round(),
            shipvivor_campaign::ROUNDS
        ),
        19.,
        paper(),
    );
    let sector = shipvivor_sim::Sector::of(stage, run.grade)
        .with_strength(run.strength())
        .with_squadrons(run.squadrons());
    let air = if run.under_air_cover() {
        ", under air cover"
    } else {
        ""
    };
    text(
        cmd,
        column,
        format!(
            "{}, {} bases{air}. {}. Every order is free.",
            sector.fleet().name(),
            sector.bases(),
            sector.note()
        ),
        13.,
        muted(),
    );
    if let Some(debrief) = &run.debrief {
        text(cmd, column, format!("Last sortie: {debrief}"), 13., brass());
    }
}

fn percent_of(value: u16) -> Val {
    Val::Percent(f32::from(value.min(100)))
}

/// Project both ends of the frame a carried section would make, under the seam it is
/// over.
pub fn dimension(
    run: Res<Campaign>,
    pointer: Res<Pointer>,
    scale: Res<UiScale>,
    camera: Single<(&Camera, &GlobalTransform), With<crate::camera::FollowCamera>>,
    mut labels: Query<&mut Node, With<Dimension>>,
) {
    let (camera, pose) = *camera;
    let carried = pointer.carrying.zip(pointer.gap).and_then(|(module, at)| {
        let job = DockJob::Insert { at, module };
        run.projected_design(job).map(|design| (design, at))
    });
    for mut label in &mut labels {
        let Some((design, at)) = &carried else {
            label.display = Display::None;
            continue;
        };
        let point = |aft: f32| {
            camera
                .world_to_viewport(
                    pose,
                    BERTH + Vec3::new(-0.5 * design.beam() - 0.35, -1.05, aft - Hull::CRUISER.bow),
                )
                .ok()
                .map(|p| p / scale.0)
        };
        let (fore, aft) = design.span(*at);
        let (Some(a), Some(b)) = (point(fore), point(aft)) else {
            label.display = Display::None;
            continue;
        };
        label.display = Display::Flex;
        label.left = px(a.x.min(b.x));
        label.top = px(a.y.max(b.y) + 4.);
        label.width = px((a.x - b.x).abs());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stock_and_maximum_hulls_clear_the_quays_and_fit_under_the_yard_header() {
        use bevy::camera::CameraProjection;
        let stock = Campaign::default();
        let mut large = stock.exercise(shipvivor_campaign::Stage::IronNarrows, 351);
        for module in [
            DockModule::Turret,
            DockModule::Turret,
            DockModule::EngineRoom,
            DockModule::Turret,
            DockModule::Turret,
            DockModule::Missiles,
            DockModule::Turret,
            DockModule::Turret,
        ] {
            let at = large.default_gap();
            assert!(large.refit_in_dock(DockJob::Insert { at, module }));
            if DockJob::WidenBeam.fits(&large) {
                assert!(large.refit_in_dock(DockJob::WidenBeam));
            }
        }
        assert_eq!(large.beam_class(), ShipBeam::BROADEST);
        assert_eq!(large.ship.design().length(), shipvivor_campaign::MAX_LENGTH);
        assert_eq!(
            large.ship.design().gun_stations().len(),
            large.beam_class().most_turrets()
        );
        for run in [&stock, &large] {
            let look = crate::scene::Look::of_run(run);
            let mast = look
                .on_bridge(Vec3::new(0., 8.09, -0.85), Vec3::ONE)
                .translation;
            let hull = run.hull_shape();
            let port = quay_x(-1.) + SILL_WIDTH * 0.5;
            let starboard = quay_x(1.) - SILL_WIDTH * 0.5;
            assert!((-hull.radius - port).min(starboard - hull.radius) >= 5. - 1e-4);
            for tick in 0..=40 {
                let t = tick as f32 * 0.1;
                for state in [Berthing::Arriving(t), Berthing::Departing(t)] {
                    let roll = state.ship_pose(run.ship.design().length()).rotation;
                    for (x, z) in hull.outline() {
                        let deck = roll * Vec3::new(x, look.floor(x, z), z);
                        assert!((deck.x - port).min(starboard - deck.x) > 4.9);
                    }
                }
            }
            for (w, h) in [(1280., 800.), (1920., 1080.), (3440., 1440.)] {
                let (pose, Projection::Orthographic(mut lens)) = camera(run, mast.y) else {
                    unreachable!()
                };
                lens.update(w, h);
                let screen = |p| {
                    let xy = pose
                        .compute_affine()
                        .inverse()
                        .transform_point3(BERTH + p)
                        .truncate();
                    let uv = (xy - lens.area.min) / lens.area.size();
                    Vec2::new(uv.x, 1. - uv.y)
                };
                assert!(screen(mast + Vec3::Y).y > 0.14, "flag clears the header");
                assert!(
                    (0.40..0.62).contains(&screen(Vec3::ZERO).y),
                    "hull clears the work panels"
                );
                for (x, z) in hull.outline() {
                    let point = screen(Vec3::new(x, 0., z));
                    assert!((0.04..0.96).contains(&point.x));
                    assert!((0.14..0.72).contains(&point.y));
                }
            }
        }
    }

    #[test]
    fn a_click_along_the_yard_camera_picks_the_section_under_it() {
        let run = Campaign::default();
        let design = run.ship.design();
        let look = *camera(&run, 9.).0.forward();
        for at in 0..design.modules().len() {
            let (centre, _) = section_box(design, at);
            let deck = centre + Vec3::Y;
            assert_eq!(section_at(design, deck - look * 80., look), Some(at));
        }
        // Open water beside the hull is not the ship.
        let water = coords(-design.beam() - 6., 0., 0.);
        assert_eq!(section_at(design, water - look * 80., look), None);
    }

    #[test]
    fn a_turret_fan_covers_the_bearings_it_trains_to_and_none_it_cannot() {
        let run = Campaign::default();
        let guns = run.ship.design().gun_stations();
        // The forward turret trains across the bow, and not back over the bridge.
        let fore = guns[0];
        assert!(fore.bears(0.) && !fore.bears(std::f32::consts::PI));
        let mesh = fan_mesh(&fore, FAN_REACH);
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(points)) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("a fan has positions");
        };
        let mut ahead = false;
        for p in points.iter().map(|p| Vec3::from_array(*p)) {
            if p.length() < 0.5 {
                continue;
            }
            // Bearings from the bow, to starboard, as the fan is laid out.
            let bearing = p.x.atan2(-p.z);
            let step = std::f32::consts::TAU / 180.;
            assert!(
                fore.bears(bearing) || fore.bears(bearing + step) || fore.bears(bearing - step),
                "{bearing}"
            );
            ahead |= bearing.abs() < 0.1;
        }
        assert!(ahead, "the fan reaches dead ahead");
    }

    #[test]
    fn a_section_carried_over_the_ship_goes_into_the_nearest_seam_between_bow_and_stern() {
        let run = Campaign::default();
        let design = run.ship.design();
        let look = *camera(&run, 9.).0.forward();
        let last = design.modules().len() - 1;
        let over = |aft: f32| {
            let deck = coords(0., 2.5, aft - Hull::CRUISER.bow);
            gap_at(design, deck - look * 80., look)
        };
        for at in 1..=last {
            let seam = design.span(at).0;
            assert_eq!(over(seam + 0.4), Some(at));
            assert_eq!(over(seam - 0.4), Some(at));
        }
        // Ahead of the stem a section still goes in behind the bow, and astern of the
        // transom ahead of the stern. Bow and stern stay at the ends.
        assert_eq!(over(-1.), Some(1));
        assert_eq!(over(design.length() + 1.), Some(last));
        // Well clear of her there is no seam to drop into.
        assert_eq!(over(-20.), None);
        let sky = coords(0., 30., 0.);
        assert_eq!(gap_at(design, sky - look * 80., look), None);
    }
}
