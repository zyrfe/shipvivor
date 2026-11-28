//! The light cruiser's railgun as it is seen and heard: the rail in place of her bow
//! turret's guns, its coils glowing as the capacitors fill, the electric flash and the
//! slug's track hanging in the air when it fires, the capacitors' whine as they come
//! ready, and the tunnels the slugs bore clean through the ships they strike, cut out
//! of their hulls so the sea shows through.
use crate::{
    battle_view::{Actor, Kit},
    scene::{GunTubes, Turret, TurretArmour},
    state::{Campaign, Encounter, PlayerHelm, Screen},
};
use bevy::{
    asset::{load_internal_asset, uuid_handle},
    pbr::{ExtendedMaterial, MaterialExtension},
    platform::collections::HashMap,
    prelude::*,
    render::render_resource::{AsBindGroup, ShaderType},
    shader::ShaderRef,
};
use shipvivor_encounter::{EffectKind, RAIL_HOLES, RAIL_RELOAD, RAIL_WHINE, RailHole};

const SHADER: Handle<Shader> = uuid_handle!("6f1d2c0a-93b4-4e8f-a5d7-1c2b3e4f5a61");
const PREPASS: Handle<Shader> = uuid_handle!("8a2e3d1b-04c5-4f90-b6e8-2d3c4f5a6b72");

/// A hull with railgun tunnels cut through it.
pub type HoledHull = ExtendedMaterial<StandardMaterial, Tunnels>;

/// Seconds a tunnel's rim glows before it has cooled to soot.
const COOLING: f32 = 6.;
/// Metres across a tunnel, on the smallest hull, and more for each metre of a heavier
/// class's guns.
const BORE: (f32, f32) = (0.42, 0.22);

#[derive(Clone, Copy, Debug, Default, PartialEq, ShaderType)]
pub struct TunnelUniform {
    /// Each tunnel's entry in the world, and its radius.
    a: [Vec4; RAIL_HOLES],
    /// Each tunnel's exit in the world, and its heat.
    b: [Vec4; RAIL_HOLES],
    /// Tunnels in use.
    count: Vec4,
}

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone, Default)]
pub struct Tunnels {
    #[uniform(100)]
    bore: TunnelUniform,
}
impl MaterialExtension for Tunnels {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
    fn prepass_fragment_shader() -> ShaderRef {
        PREPASS.into()
    }
}

pub struct RailgunPlugin;
impl Plugin for RailgunPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<HoledHull>::default());
        load_internal_asset!(app, SHADER, "railgun.wesl", Shader::from_wesl);
        load_internal_asset!(app, PREPASS, "railgun_prepass.wesl", Shader::from_wesl);
        app.add_systems(
            Update,
            (
                dress_turrets,
                show_rails
                    .after(crate::scene::place_turrets)
                    .after(crate::scene::animate_gun_tubes),
                draw_slugs.after(crate::battle_view::sync),
                bore_hulls.after(crate::battle_view::sync),
                whine,
            ),
        );
    }
}

/// A part of the rail model on a main turret.
#[derive(Component)]
struct RailPart;
/// The rails themselves, which elevate with the turret's guns.
#[derive(Component)]
struct RailCradle(Station);
/// A stock part of a turret hidden while it stands as a rail.
#[derive(Component)]
struct HiddenForRail;
/// The turret has its rail model.
#[derive(Component)]
struct RailDressed;

use shipvivor_encounter::Station;

/// The coils' glow at full charge, in linear light: far brighter than white, so it
/// reads as light, not paint.
const GLOW: LinearRgba = LinearRgba::rgb(0.8, 2.6, 6.);

/// The paints the rail is drawn in, the coils' glow among them.
#[derive(Resource)]
struct RailPaint {
    glow: Handle<StandardMaterial>,
}

/// Give every main turret a rail model, hidden until a turret is rebuilt as the rail.
/// The model stands in the turret's own frame, at a stock bore's size: a low wedge of a
/// house, the capacitor bank behind it, and two long rails braced by collars, with the
/// coils between them glowing.
fn dress_turrets(
    mut cmd: Commands,
    turrets: Query<(Entity, &Turret), Without<RailDressed>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut paints: ResMut<Assets<StandardMaterial>>,
    paint: Option<Res<RailPaint>>,
) {
    if turrets.is_empty() {
        return;
    }
    let cube = meshes.add(Cuboid::default());
    let drum = meshes.add(Cylinder::new(0.5, 1.).mesh().resolution(16));
    let hull = paints.add(StandardMaterial {
        base_color: Color::srgb_u8(98, 108, 116),
        perceptual_roughness: 0.55,
        metallic: 0.3,
        ..default()
    });
    let dark = paints.add(StandardMaterial {
        base_color: Color::srgb_u8(38, 42, 47),
        perceptual_roughness: 0.4,
        metallic: 0.6,
        ..default()
    });
    let rail = paints.add(StandardMaterial {
        base_color: Color::srgb_u8(150, 156, 162),
        perceptual_roughness: 0.22,
        metallic: 0.9,
        ..default()
    });
    let glow = match &paint {
        Some(paint) => paint.glow.clone(),
        None => {
            let glow = paints.add(StandardMaterial {
                base_color: Color::LinearRgba(GLOW),
                unlit: true,
                ..default()
            });
            cmd.insert_resource(RailPaint { glow: glow.clone() });
            glow
        }
    };
    for (mount, turret) in &turrets {
        cmd.entity(mount).insert(RailDressed);
        let station = Station::SLOTS[turret.index()];
        // Parts on the mount itself are shown and hidden with the rail. Those on the
        // cradle go with it.
        let part = |cmd: &mut Commands, parent, mesh: &Handle<Mesh>, mat, at, size, tilt| {
            cmd.spawn((
                RailPart,
                Mesh3d(mesh.clone()),
                MeshMaterial3d(Handle::clone(mat)),
                Transform::from_translation(at)
                    .with_rotation(Quat::from_rotation_x(tilt))
                    .with_scale(size),
                if parent == mount {
                    Visibility::Hidden
                } else {
                    Visibility::Inherited
                },
                ChildOf(parent),
            ));
        };
        let v = Vec3::new;
        // The ring, the low house over it with its sloped face, and the capacitor bank
        // behind, finned to shed its heat.
        part(&mut cmd, mount, &drum, &dark, v(0., 0.1, 0.), v(2.9, 0.4, 2.9), 0.);
        part(&mut cmd, mount, &cube, &hull, v(0., 0.5, 0.2), v(2.3, 0.62, 2.2), 0.);
        part(&mut cmd, mount, &cube, &hull, v(0., 0.42, -1.05), v(2.1, 0.5, 0.7), -0.5);
        part(&mut cmd, mount, &cube, &dark, v(0., 0.72, 1.55), v(2.5, 0.9, 1.1), 0.);
        for k in 0..4 {
            let z = 1.15 + 0.27 * k as f32;
            part(&mut cmd, mount, &cube, &hull, v(0., 1.22, z), v(2.6, 0.1, 0.07), 0.);
        }
        // The bank's charge lamps.
        part(&mut cmd, mount, &cube, &glow, v(0., 0.72, 2.11), v(1.9, 0.12, 0.02), 0.);
        let cradle = cmd
            .spawn((
                RailPart,
                RailCradle(station),
                Transform::from_xyz(0., 0.68, -0.5),
                Visibility::Hidden,
                ChildOf(mount),
            ))
            .id();
        // Two rails seven metres long, side by side, and the coil between them.
        let run = 7.2;
        for x in [-0.21, 0.21] {
            part(&mut cmd, cradle, &cube, &rail, v(x, 0., -run / 2.), v(0.13, 0.34, run), 0.);
        }
        part(&mut cmd, cradle, &cube, &glow, v(0., 0., -run / 2.), v(0.07, 0.07, run - 0.3), 0.);
        // Collars bracing the rails along their length, the last flared at the muzzle.
        for k in 0..5 {
            let z = -0.6 - (run - 0.9) * k as f32 / 4.;
            let size = if k == 4 { v(0.86, 0.78, 0.34) } else { v(0.7, 0.6, 0.14) };
            part(&mut cmd, cradle, &cube, &dark, v(0., 0., z), size, 0.);
        }
        part(&mut cmd, cradle, &cube, &glow, v(0., 0., -run + 0.32), v(0.5, 0.06, 0.02), 0.);
    }
}

/// Show the rail on whichever turret is built as one, in place of its house and guns,
/// laid at the guns' elevation, and light its coils as the capacitors fill.
#[allow(clippy::type_complexity)]
fn show_rails(
    mut cmd: Commands,
    run: Res<Campaign>,
    battle: Res<Encounter>,
    turrets: Query<(&Turret, &Children)>,
    mut parts: Query<
        (
            Entity,
            &mut Visibility,
            Has<RailPart>,
            Has<HiddenForRail>,
            Has<GunTubes>,
            Has<TurretArmour>,
        ),
        Without<Turret>,
    >,
    mut cradles: Query<(&RailCradle, &mut Transform)>,
    paint: Option<Res<RailPaint>>,
    mut paints: ResMut<Assets<StandardMaterial>>,
    time: Res<Time>,
) {
    let yard = matches!(run.screen(), Screen::Drydock(_));
    let preview = yard.then(|| run.display_design().gun_stations());
    let rail_at = |i: usize| match &preview {
        Some(stations) => stations.get(i).is_some_and(|s| s.gunhouse.rail),
        None => battle.main_mounts().get(i).is_some_and(|m| m.rail()),
    };
    for (turret, children) in &turrets {
        let rail = rail_at(turret.index());
        for &child in children {
            let Ok((entity, mut shown, is_rail, hidden, tubes, armour)) = parts.get_mut(child)
            else {
                continue;
            };
            if is_rail {
                shown.set_if_neq(if rail {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                });
            } else if rail {
                // The guns and armour are posed again every frame; the house is not, so
                // it is marked to be shown again should the rail go.
                shown.set_if_neq(Visibility::Hidden);
                if !tubes && !armour && !hidden {
                    cmd.entity(entity).insert(HiddenForRail);
                }
            } else if hidden {
                shown.set_if_neq(Visibility::Inherited);
                cmd.entity(entity).remove::<HiddenForRail>();
            }
        }
    }
    for (cradle, mut pose) in &mut cradles {
        let pitch = if yard {
            0.
        } else {
            battle.main_mounts().get(cradle.0.index()).map_or(0., |m| m.pitch())
        };
        pose.rotation = Quat::from_rotation_x(pitch);
    }
    // The coils glow brighter as the capacitors fill, pulse once charged, and flare as
    // the slug goes.
    let Some(paint) = paint else {
        return;
    };
    let charge = (battle.main_mounts().iter())
        .find(|m| m.rail())
        .filter(|_| !yard)
        .map_or(1., |m| 1. - m.reload_left(0) / RAIL_RELOAD);
    let ready = charge >= 1.;
    let level = if ready {
        1. + 0.25 * (time.elapsed_secs() * 3.1).sin()
    } else if charge < 0.02 {
        6.
    } else {
        0.15 + 0.7 * charge * charge
    };
    if let Some(mut glow) = paints.get_mut(&paint.glow) {
        glow.base_color = Color::LinearRgba(GLOW * level);
    }
}

/// One slug's flash and track, as drawn.
struct Track {
    root: Entity,
    core: Handle<StandardMaterial>,
    sheath: Handle<StandardMaterial>,
    /// The sheath of ionised air, which swells as it fades.
    swell: Entity,
    flash: Entity,
}

/// The flash at the rail's mouth and the slug's track hanging in the air: a white-hot
/// thread that is gone in a moment, inside a blue sheath of ionised air that swells and
/// fades.
#[allow(clippy::too_many_arguments)]
fn draw_slugs(
    mut cmd: Commands,
    battle: Res<Encounter>,
    mut tracks: Local<HashMap<u64, Track>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut paints: ResMut<Assets<StandardMaterial>>,
    mut poses: Query<&mut Transform>,
    mut shape: Local<Option<(Handle<Mesh>, Handle<Mesh>)>>,
) {
    let (rod, ball) = shape
        .get_or_insert_with(|| {
            (
                meshes.add(Cylinder::new(1., 1.).mesh().resolution(10)),
                meshes.add(Sphere::new(1.).mesh().uv(12, 8)),
            )
        })
        .clone();
    let mut live = Vec::new();
    for e in battle.effects() {
        let EffectKind::Rail { length, fall } = e.kind else {
            continue;
        };
        let id = e.body.id;
        live.push(id);
        let dir = shipvivor_compass::direction(e.body.heading);
        let start = Vec3::new(e.body.pos.x, e.height, e.body.pos.y);
        let run = f32::from(length) / 10.;
        let end = start + Vec3::new(dir.x * run, -f32::from(fall) / 100., dir.y * run);
        let track = tracks.entry(id).or_insert_with(|| {
            let glowing = |paints: &mut Assets<StandardMaterial>, colour: LinearRgba| {
                paints.add(StandardMaterial {
                    base_color: Color::LinearRgba(colour),
                    unlit: true,
                    alpha_mode: AlphaMode::Add,
                    ..default()
                })
            };
            let core = glowing(&mut paints, LinearRgba::rgb(6., 8., 12.));
            let sheath = glowing(&mut paints, LinearRgba::rgb(0.1, 0.4, 1.2));
            let flare = glowing(&mut paints, LinearRgba::rgb(5., 9., 16.));
            let middle = 0.5 * (start + end);
            let along = Quat::from_rotation_arc(Vec3::Y, (end - start).normalize_or(Vec3::Y));
            let root = cmd
                .spawn((
                    Transform::from_translation(middle).with_rotation(along),
                    Visibility::default(),
                ))
                .id();
            cmd.spawn((
                Mesh3d(rod.clone()),
                MeshMaterial3d(core.clone()),
                Transform::from_scale(Vec3::new(0.035, run, 0.035)),
                ChildOf(root),
            ));
            let swell = cmd
                .spawn((
                    Mesh3d(rod.clone()),
                    MeshMaterial3d(sheath.clone()),
                    Transform::from_scale(Vec3::new(0.1, run, 0.1)),
                    ChildOf(root),
                ))
                .id();
            let flash = cmd
                .spawn((
                    Mesh3d(ball.clone()),
                    MeshMaterial3d(flare),
                    Transform::from_translation(start).with_scale(Vec3::splat(2.2)),
                ))
                .id();
            Track {
                root,
                core,
                sheath,
                swell,
                flash,
            }
        });
        let age = e.age;
        let t = age / e.kind.lifetime();
        if let Some(mut core) = paints.get_mut(&track.core) {
            core.base_color = Color::LinearRgba(LinearRgba::rgb(6., 8., 12.) * (-age / 0.12).exp());
        }
        if let Some(mut sheath) = paints.get_mut(&track.sheath) {
            sheath.base_color =
                Color::LinearRgba(LinearRgba::rgb(0.1, 0.4, 1.2) * (1. - t).powi(2));
        }
        if let Ok(mut sheath) = poses.get_mut(track.swell) {
            let width = 0.1 + 0.32 * t.sqrt();
            sheath.scale.x = width;
            sheath.scale.z = width;
        }
        if let Ok(mut flash) = poses.get_mut(track.flash) {
            let left = (1. - age / 0.16).max(0.);
            flash.scale = Vec3::splat(0.05 + 2.4 * left * left);
        }
    }
    tracks.retain(|id, track| {
        let keep = live.contains(id);
        if !keep {
            cmd.entity(track.root).despawn();
            cmd.entity(track.flash).despawn();
            paints.remove(&track.core);
            paints.remove(&track.sheath);
        }
        keep
    });
}

/// Cut the tunnels slugs bored through each ship out of her hull. A ship struck gets a
/// hull paint of her own that the tunnels are cut from; the rest share the fleet's.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn bore_hulls(
    mut cmd: Commands,
    battle: Res<Encounter>,
    kit: Option<Res<Kit>>,
    actors: Query<(&Actor, &Transform, &Children)>,
    skins: Query<(Entity, &Mesh3d), With<MeshMaterial3d<StandardMaterial>>>,
    holed_skins: Query<(Entity, &MeshMaterial3d<HoledHull>)>,
    paints: Res<Assets<StandardMaterial>>,
    mut holed: ResMut<Assets<HoledHull>>,
    mut own: Local<HashMap<u64, Handle<HoledHull>>>,
) {
    let Some(kit) = kit else {
        return;
    };
    let (hull_mesh, hull_paint) = kit.hull_skin();
    let clock = battle.at_sea();
    let mut seen = Vec::new();
    for (actor, ship, children) in &actors {
        let Some(id) = actor.hull_of() else {
            continue;
        };
        let raider = (battle.raiders().iter())
            .find(|r| r.body.id == id)
            .or_else(|| battle.sinking(id));
        let Some(raider) = raider.filter(|r| !r.rail_holes().is_empty()) else {
            continue;
        };
        seen.push(id);
        let handle = own
            .entry(id)
            .or_insert_with(|| {
                let base = paints.get(hull_paint).cloned().unwrap_or_default();
                holed.add(HoledHull {
                    base: StandardMaterial {
                        alpha_mode: AlphaMode::Mask(0.5),
                        ..base
                    },
                    extension: Tunnels::default(),
                })
            })
            .clone();
        // Her hull's skin takes her own paint, with the tunnels cut from it.
        for &child in children {
            if let Ok((skin, mesh)) = skins.get(child)
                && mesh.0 == *hull_mesh
            {
                cmd.entity(skin)
                    .remove::<MeshMaterial3d<StandardMaterial>>()
                    .insert(MeshMaterial3d(handle.clone()));
            }
        }
        let gun_scale = raider.class.profile().gun_scale;
        let radius = BORE.0 + BORE.1 * gun_scale;
        let uniform = tunnels(raider.rail_holes(), ship, radius, clock);
        if let Some(mut material) = holed.get_mut(&handle)
            && material.extension.bore != uniform
        {
            material.extension.bore = uniform;
        }
    }
    own.retain(|id, handle| {
        let keep = seen.contains(id);
        if !keep {
            holed.remove(handle.id());
        }
        keep
    });
    // A skin whose ship has no tunnels left to show goes back to the fleet's paint.
    for (skin, material) in &holed_skins {
        if !own.values().any(|h| h.id() == material.0.id()) {
            cmd.entity(skin)
                .remove::<MeshMaterial3d<HoledHull>>()
                .insert(MeshMaterial3d(hull_paint.clone()));
        }
    }
}

/// The tunnels through a ship lying at `ship`, in the world, at `clock` seconds into the
/// battle. A tunnel runs on past her sides a little, so it opens both of them cleanly.
fn tunnels(holes: &[RailHole], ship: &Transform, radius: f32, clock: f32) -> TunnelUniform {
    let mut uniform = TunnelUniform::default();
    for (i, hole) in holes.iter().take(RAIL_HOLES).enumerate() {
        let through = (hole.exit - hole.entry).normalize_or_zero();
        let entry = ship.transform_point(hole.entry - through * 1.5);
        let exit = ship.transform_point(hole.exit + through * 1.5);
        let heat = (1. - (clock - hole.at) / COOLING).clamp(0., 1.);
        uniform.a[i] = entry.extend(radius);
        uniform.b[i] = exit.extend(heat);
    }
    uniform.count = Vec4::splat(holes.len().min(RAIL_HOLES) as f32);
    uniform
}

/// The capacitors whine as they come up to charge, so the captain hears the rail is
/// ready before she sees it.
fn whine(
    battle: Res<Encounter>,
    board: Option<Res<crate::sound::Soundboard>>,
    helm: Res<PlayerHelm>,
    mut was: Local<Option<f32>>,
) {
    let Some(rail) = battle.main_mounts().iter().find(|m| m.rail()) else {
        *was = None;
        return;
    };
    let left = rail.reload_left(0);
    if let (Some(before), Some(board)) = (*was, board)
        && before > RAIL_WHINE
        && left <= RAIL_WHINE
        && left > 0.
    {
        let at = helm.position;
        board.emit(
            shipvivor_acoustics::Sound::RailCharge,
            Vec3::new(at.x, 4., at.y),
            battle.at_sea().to_bits().into(),
        );
    }
    *was = Some(left);
}
