//! The heavy destroyer's heavy bombard on deck: a squat armoured gunhouse on a broad
//! barbette, and a short, fat howitzer barrel that climbs steeply toward the works it
//! lays on and leaps back as it fires.
use crate::state::{Campaign, Encounter, Mode, Screen};
use bevy::prelude::*;
use std::f32::consts::FRAC_PI_2;

/// Height of the barbette's top above the section's base, a little over her deck.
const BARBETTE_TOP: f32 = 2.15;
/// Elevation the barrel rests at in the yard.
const REST: f32 = 0.35;
/// Metres the barrel runs back on firing.
const RECOIL: f32 = 0.7;

/// The gunhouse, which trains.
#[derive(Component)]
pub struct BombardHouse(usize);
/// The trunnions, which elevate the barrel.
#[derive(Component)]
pub struct BombardTrunnion(usize);
/// The barrel and its jackets, which run back on firing.
#[derive(Component)]
pub struct BombardTube(usize);

/// Build bombard number `instance` onto `gear`, a yard section's unscaled gear.
pub(crate) fn equip(
    commands: &mut Commands,
    gear: Entity,
    instance: usize,
    (cube, drum): (&Handle<Mesh>, &Handle<Mesh>),
    (steel, iron, dark): (
        &Handle<StandardMaterial>,
        &Handle<StandardMaterial>,
        &Handle<StandardMaterial>,
    ),
) {
    let part = |commands: &mut Commands,
                parent: Entity,
                mesh: &Handle<Mesh>,
                paint: &Handle<StandardMaterial>,
                pose: Transform| {
        commands
            .spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(paint.clone()),
                pose,
                ChildOf(parent),
            ))
            .id()
    };
    // A broad, low barbette, as wide as her deck allows.
    part(
        commands,
        gear,
        drum,
        iron,
        Transform::from_xyz(0., 1.85, 0.).with_scale(Vec3::new(3.3, 0.6, 3.3)),
    );
    let house = commands
        .spawn((
            BombardHouse(instance),
            Transform::from_xyz(0., BARBETTE_TOP, 0.),
            Visibility::Inherited,
            ChildOf(gear),
        ))
        .id();
    // The gunhouse sits back on the barbette, low and blunt, with a heavy mantlet
    // across its face and a thick roof plate.
    for (mesh, paint, at, size) in [
        (cube, steel, Vec3::new(0., 0.55, 0.35), Vec3::new(2.9, 1.1, 2.7)),
        (cube, steel, Vec3::new(0., 1.16, 0.45), Vec3::new(2.5, 0.16, 2.3)),
        (cube, iron, Vec3::new(0., 0.6, -1.05), Vec3::new(2.1, 1.05, 0.42)),
        // Vision hood and the crew's door aft.
        (cube, iron, Vec3::new(0.75, 1.32, 0.9), Vec3::new(0.5, 0.2, 0.5)),
        (cube, dark, Vec3::new(0., 0.45, 1.71), Vec3::new(0.7, 0.75, 0.04)),
    ] {
        part(commands, house, mesh, paint, Transform::from_translation(at).with_scale(size));
    }
    let trunnion = commands
        .spawn((
            BombardTrunnion(instance),
            Transform::from_xyz(0., 0.62, -1.1).with_rotation(Quat::from_rotation_x(REST)),
            Visibility::Inherited,
            ChildOf(house),
        ))
        .id();
    let tube = commands
        .spawn((
            BombardTube(instance),
            Transform::default(),
            Visibility::Inherited,
            ChildOf(trunnion),
        ))
        .id();
    // A short, fat barrel laid along -Z, its breech jacket thicker still, a band at the
    // muzzle and the dark of its huge bore.
    let along = Quat::from_rotation_x(FRAC_PI_2);
    for (paint, z, width, length) in [
        (iron, -1.05, 0.98, 2.3),
        (steel, -0.1, 1.28, 0.9),
        (iron, -2.15, 1.18, 0.32),
    ] {
        part(
            commands,
            tube,
            drum,
            paint,
            Transform::from_xyz(0., 0., z)
                .with_rotation(along)
                .with_scale(Vec3::new(width, length, width)),
        );
    }
    part(
        commands,
        tube,
        drum,
        dark,
        Transform::from_xyz(0., 0., -2.3)
            .with_rotation(along)
            .with_scale(Vec3::new(0.72, 0.04, 0.72)),
    );
}

/// Lay each bombard as the battle has it at sea: trained, raised and running back. In
/// the yard it rests fore and aft, raised a little.
pub fn lay(
    run: Res<Campaign>,
    battle: Res<Encounter>,
    mut houses: Query<(&BombardHouse, &mut Transform), (Without<BombardTrunnion>, Without<BombardTube>)>,
    mut trunnions: Query<(&BombardTrunnion, &mut Transform), (Without<BombardHouse>, Without<BombardTube>)>,
    mut tubes: Query<(&BombardTube, &mut Transform), (Without<BombardHouse>, Without<BombardTrunnion>)>,
) {
    let sea = !matches!(run.mode, Mode::Title | Mode::Trial)
        && !matches!(run.screen(), Screen::Drydock(_));
    let mount = |instance: usize| sea.then(|| battle.bombards().get(instance)).flatten();
    for (house, mut pose) in &mut houses {
        let train = mount(house.0).map_or(0., |m| m.train);
        pose.rotation = Quat::from_rotation_y(-train);
    }
    for (trunnion, mut pose) in &mut trunnions {
        let raised = mount(trunnion.0).map_or(REST, |m| m.elevation);
        pose.rotation = Quat::from_rotation_x(raised);
    }
    for (tube, mut pose) in &mut tubes {
        // It leaps back at once and runs out again slowly.
        let back = mount(tube.0).map_or(0., |m| m.recoil.powf(0.6));
        pose.translation.z = RECOIL * back;
    }
}
