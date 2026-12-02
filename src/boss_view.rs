//! What the bosses show the player: their telegraphs painted into the sea, their shells
//! and bombs in the air, the lance's glow and beam, the parts of them that move (the
//! siege gun, the searchlight, the turbines, the dock gate), the batteries the fortress
//! raises, bergs in flight, the train's chains, and a banner naming the boss, her
//! phase and her ward. Their hulls are drawn with the fleet (see `boss_models`). See
//! `shipvivor_encounter::boss` for what they do.
use crate::boss_models::{self, Model};
use crate::{
    seascape::Sea,
    state::{Campaign, Encounter, PlayerHelm, Screen},
};
use bevy::{light::NotShadowCaster, prelude::*, render::render_resource::ShaderType};
use shipvivor_encounter::{
    Body, BossKind, BossMarkShape, BossPart, BossStrikeKind, BossTint, BossWorkKind, BossZoneKind,
    LANCE_HALF, LANCE_REACH, LanceStage,
};
use std::collections::HashMap;

/// Telegraphs the sea can paint at once. The sea shader holds as many.
pub const MARKS: usize = 48;

/// The bosses' telegraphs, painted into the water by the sea shader as the torpedo fans
/// are, so the swell never hides them.
#[derive(ShaderType, Clone, Debug)]
pub struct Marks {
    /// Three for each mark: where it lies, east and south, its shape (0 a ring, 1 a lane)
    /// and how far its fill has run; then a ring's radius and inner radius, or a lane's
    /// far end and half-width, and its tint; then its linear colour.
    marks: [Vec4; 3 * MARKS],
    count: u32,
}
impl Default for Marks {
    fn default() -> Self {
        Self {
            marks: [Vec4::ZERO; 3 * MARKS],
            count: 0,
        }
    }
}
impl Marks {
    fn push(&mut self, shape: BossMarkShape, tint: BossTint, fill: f32) {
        let i = self.count as usize;
        if i >= MARKS {
            return;
        }
        let style = tint_index(tint);
        let (a, b) = match shape {
            BossMarkShape::Ring { at, radius, inner } => (
                Vec4::new(at.x, at.y, 0., fill),
                Vec4::new(radius, inner, 0., style),
            ),
            BossMarkShape::Lane { from, to, half } => (
                Vec4::new(from.x, from.y, 1., fill),
                Vec4::new(to.x, to.y, half, style),
            ),
        };
        self.marks[3 * i] = a;
        self.marks[3 * i + 1] = b;
        self.marks[3 * i + 2] = tint_color(tint);
        self.count += 1;
    }
}

fn tint_index(tint: BossTint) -> f32 {
    match tint {
        BossTint::Warning => 0.,
        BossTint::Danger => 1.,
        BossTint::Frost => 2.,
        BossTint::Arc => 3.,
        BossTint::Froth => 4.,
        BossTint::Oil => 5.,
        BossTint::Light => 6.,
        BossTint::Beam => 7.,
        BossTint::Whirl => 8.,
        BossTint::Venom => 9.,
        BossTint::Target => 10.,
    }
}
/// Linear colours, lifted past white where a telegraph should glow.
fn tint_color(tint: BossTint) -> Vec4 {
    match tint {
        BossTint::Warning => Vec4::new(1.6, 0.75, 0.12, 1.),
        BossTint::Danger => Vec4::new(1.9, 0.16, 0.08, 1.),
        BossTint::Frost => Vec4::new(0.55, 0.95, 1.5, 1.),
        BossTint::Arc => Vec4::new(0.5, 0.85, 2.2, 1.),
        BossTint::Froth => Vec4::new(1.1, 1.15, 1.15, 1.),
        BossTint::Oil => Vec4::new(0.9, 0.42, 0.08, 1.),
        BossTint::Light => Vec4::new(1.8, 1.7, 1.2, 1.),
        BossTint::Beam => Vec4::new(3., 2.4, 1.6, 1.),
        BossTint::Whirl => Vec4::new(0.9, 1.1, 1.2, 1.),
        BossTint::Venom => Vec4::new(0.35, 2., 0.9, 1.),
        BossTint::Target => Vec4::new(2.2, 1.7, 0.35, 1.),
    }
}

pub struct BossViewPlugin;
impl Plugin for BossViewPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup).add_systems(
            Update,
            (
                place_marks.before(crate::seascape::roll),
                show_shells,
                show_lances,
                show_parts,
                banner,
            ),
        );
    }
}

#[derive(Resource)]
struct Kit {
    ball: Handle<Mesh>,
    beam: Handle<Mesh>,
    shell: Handle<StandardMaterial>,
    bomb: Handle<StandardMaterial>,
    glow: [Handle<StandardMaterial>; 3],
    ray: Handle<StandardMaterial>,
    ice: Handle<StandardMaterial>,
    chain: Handle<StandardMaterial>,
    /// Painted metal, as the fleet's fittings wear it.
    paint: Handle<StandardMaterial>,
}
#[derive(Component)]
struct Banner;
#[derive(Component)]
struct BannerName;
#[derive(Component)]
struct BannerState;

fn setup(
    mut cmd: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut glowing = |color: LinearRgba| {
        materials.add(StandardMaterial {
            base_color: Color::BLACK,
            emissive: color,
            unlit: false,
            ..default()
        })
    };
    let kit = Kit {
        ball: meshes.add(Sphere::new(1.).mesh().ico(2).unwrap()),
        beam: meshes.add(Cylinder::new(1., 1.)),
        shell: glowing(LinearRgba::rgb(9., 3.2, 0.6)),
        bomb: glowing(LinearRgba::rgb(0.4, 0.4, 0.45)),
        glow: [
            glowing(LinearRgba::rgb(8., 3.5, 0.5)),
            glowing(LinearRgba::rgb(14., 0.8, 0.4)),
            glowing(LinearRgba::rgb(30., 24., 16.)),
        ],
        ray: glowing(LinearRgba::rgb(40., 30., 18.)),
        ice: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(214, 236, 242),
            perceptual_roughness: 0.4,
            ..default()
        }),
        chain: materials.add(StandardMaterial {
            base_color: Color::srgb_u8(46, 44, 42),
            metallic: 0.4,
            perceptual_roughness: 0.6,
            ..default()
        }),
        paint: materials.add(StandardMaterial {
            emissive: LinearRgba::rgb(0.028, 0.032, 0.036),
            metallic: 0.12,
            perceptual_roughness: 0.62,
            ..default()
        }),
    };
    cmd.insert_resource(kit);
    // Windows, furnaces and lamps carry their own light, a little past white.
    cmd.insert_resource(boss_models::Meshes::new(materials.add(StandardMaterial {
        base_color: Color::linear_rgb(1.9, 1.9, 1.9),
        unlit: true,
        cull_mode: None,
        ..default()
    })));
    let banner = cmd
        .spawn((
            Banner,
            Node {
                position_type: PositionType::Absolute,
                top: px(178),
                left: px(0),
                right: px(0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                display: Display::None,
                ..default()
            },
            GlobalZIndex(4),
        ))
        .id();
    cmd.spawn((
        BannerName,
        Text::new(""),
        TextFont::from_font_size(22.),
        TextColor(Color::srgb_u8(255, 201, 101)),
        TextShadow::default(),
        ChildOf(banner),
    ));
    cmd.spawn((
        BannerState,
        Text::new(""),
        TextFont::from_font_size(15.),
        TextColor(Color::srgb_u8(239, 240, 220)),
        TextShadow::default(),
        ChildOf(banner),
    ));
}

/// Gather the bosses' telegraphs for the sea to paint.
fn place_marks(run: Res<Campaign>, battle: Res<Encounter>, mut sea: ResMut<Sea>) {
    let mut marks = Marks::default();
    if run.screen() != Screen::Title {
        for m in battle.boss_marks() {
            marks.push(m.shape, m.tint, m.fill);
        }
    }
    sea.marks = marks;
}

/// The bosses' shells and bombs in the air, keyed by the strike that carries them.
fn show_shells(
    mut cmd: Commands,
    kit: Res<Kit>,
    battle: Res<Encounter>,
    mut live: Local<HashMap<u64, Entity>>,
) {
    let mut seen = Vec::new();
    for s in battle.strikes() {
        let p = s.progress();
        let (place, size, material) = match s.kind {
            BossStrikeKind::Mortar | BossStrikeKind::Siege => {
                let apex = if s.kind == BossStrikeKind::Siege {
                    170.
                } else {
                    260.
                };
                let ground = s.from.lerp(s.at, p);
                let height = 4. * apex * p * (1. - p) + 2.;
                let size = if s.kind == BossStrikeKind::Siege {
                    4.5
                } else {
                    2.4
                };
                (
                    Vec3::new(ground.x, height, ground.y),
                    size,
                    kit.shell.clone(),
                )
            }
            BossStrikeKind::Bomb if s.fuse < 1.3 => {
                // It drops from the bomber's height through its last second and more.
                let t = s.fuse / 1.3;
                let height = 110. * t * t + 1.;
                (Vec3::new(s.at.x, height, s.at.y), 1.4, kit.bomb.clone())
            }
            _ => continue,
        };
        seen.push(s.id);
        let pose = Transform::from_translation(place).with_scale(Vec3::splat(size));
        match live.get(&s.id) {
            Some(&e) => {
                cmd.entity(e).insert(pose);
            }
            None => {
                let e = cmd
                    .spawn((
                        Mesh3d(kit.ball.clone()),
                        MeshMaterial3d(material),
                        pose,
                        NotShadowCaster,
                    ))
                    .id();
                live.insert(s.id, e);
            }
        }
    }
    live.retain(|id, e| {
        let keep = seen.contains(id);
        if !keep {
            cmd.entity(*e).despawn();
        }
        keep
    });
}

#[derive(Default)]
struct LanceParts {
    glow: Option<Entity>,
    beam: Option<Entity>,
}

/// Each lance's emitter glowing as it charges, and its beam while it burns.
fn show_lances(
    mut cmd: Commands,
    kit: Res<Kit>,
    time: Res<Time>,
    sea: Res<Sea>,
    battle: Res<Encounter>,
    mut live: Local<HashMap<u64, LanceParts>>,
) {
    let mut seen = Vec::new();
    for rig in battle.rigs() {
        let Some(r) = battle.raiders().iter().find(|r| r.body.id == rig.id) else {
            continue;
        };
        let Some((stage, t)) = rig.lance() else {
            continue;
        };
        seen.push(rig.id);
        let parts = live.entry(rig.id).or_default();
        let f = r.body.forward();
        let at = frame(&sea, &r.body, r.class, 0.).transform_point(boss_models::lance::EMITTER);
        let pulse = 0.85 + 0.15 * (time.elapsed_secs() * 14.).sin();
        let (size, material) = match stage {
            LanceStage::Charging => (2. + 7. * t, kit.glow[0].clone()),
            LanceStage::Locked => ((9. + 2. * t) * pulse, kit.glow[1].clone()),
            LanceStage::Firing => (13. * pulse, kit.glow[2].clone()),
        };
        let pose = Transform::from_translation(at).with_scale(Vec3::splat(size));
        match parts.glow {
            Some(e) => {
                cmd.entity(e).insert((pose, MeshMaterial3d(material)));
            }
            None => {
                parts.glow = Some(
                    cmd.spawn((
                        Mesh3d(kit.ball.clone()),
                        MeshMaterial3d(material),
                        pose,
                        NotShadowCaster,
                    ))
                    .id(),
                );
            }
        }
        if stage == LanceStage::Firing {
            // The cylinder stands on Y: lay it along her heading, half its length ahead.
            let dir = Vec3::new(f.x, 0., f.y);
            let mid = at + dir * (LANCE_REACH * 0.5);
            let pose = Transform::from_translation(mid)
                .with_rotation(Quat::from_rotation_arc(Vec3::Y, dir))
                .with_scale(Vec3::new(
                    LANCE_HALF * 0.35 * pulse,
                    LANCE_REACH,
                    LANCE_HALF * 0.35 * pulse,
                ));
            match parts.beam {
                Some(e) => {
                    cmd.entity(e).insert(pose);
                }
                None => {
                    parts.beam = Some(
                        cmd.spawn((
                            Mesh3d(kit.beam.clone()),
                            MeshMaterial3d(kit.ray.clone()),
                            pose,
                            NotShadowCaster,
                        ))
                        .id(),
                    );
                }
            }
        } else if let Some(e) = parts.beam.take() {
            cmd.entity(e).despawn();
        }
    }
    live.retain(|id, parts| {
        let keep = seen.contains(id);
        if !keep {
            for e in [parts.glow.take(), parts.beam.take()].into_iter().flatten() {
                cmd.entity(e).despawn();
            }
        }
        keep
    });
}

/// A boss's hull as the sea carries it, settled `sink` metres: what her parts hang off.
fn frame(sea: &Sea, body: &Body, class: shipvivor_encounter::EnemyClass, sink: f32) -> Transform {
    let pose = Transform::from_xyz(body.pos.x, -sink, body.pos.y)
        .with_rotation(Quat::from_rotation_y(-body.heading));
    sea.lift(body.pos, body.heading, &class.profile().hull)
        .mul_transform(pose)
}

/// A turn about the vertical that lays a part on her at `heading` onto the bearing of
/// `target` from `from`.
fn train(heading: f32, from: Vec2, target: Vec2) -> Quat {
    let bearing = shipvivor_compass::heading(target - from);
    Quat::from_rotation_y(-(bearing - heading))
}

/// A part the bosses show apart from their hulls, keyed so it is moved, not respawned.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Piece {
    Gun(u64),
    Light(u64),
    Rotor(u64, u8),
    Gate(u64),
    Battery(u64, u8),
    Berg(u64),
    Link(u64, u8),
}
/// What a piece is drawn with: a boss model at a stage, or a plain ball.
#[derive(Clone, Copy)]
enum Dress {
    Model(Model, u8),
    Ice,
    Chain,
}

/// The parts of the bosses that move, the batteries the fortress raises, the bergs
/// the hurler throws and the chains between the train's barges.
#[allow(clippy::too_many_arguments)]
fn show_parts(
    mut cmd: Commands,
    kit: Res<Kit>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut models: ResMut<boss_models::Meshes>,
    sea: Res<Sea>,
    time: Res<Time>,
    battle: Res<Encounter>,
    helm: Res<PlayerHelm>,
    mut live: Local<HashMap<Piece, Entity>>,
) {
    let mut wanted: Vec<(Piece, Transform, Dress)> = Vec::new();
    let clock = time.elapsed_secs();
    let raider = |id: u64| battle.raiders().iter().find(|r| r.body.id == id);
    for rig in battle.rigs() {
        let Some(r) = raider(rig.id) else { continue };
        if !r.afloat() {
            continue;
        }
        let stage = rig.phase.min(2);
        let sink = rig.dive().map_or(0., |(_, d)| d) * boss_models::DIVE_DEPTH;
        let hull = frame(&sea, &r.body, r.class, sink);
        match (rig.kind, rig.part) {
            (BossKind::Siege, BossPart::Lead) => {
                use boss_models::siege::GUN_MOUNT;
                let aim = rig.siege_aim().unwrap_or(helm.position);
                let mount = Transform::from_translation(GUN_MOUNT).with_rotation(train(
                    r.body.heading,
                    r.body.pos,
                    aim,
                ));
                wanted.push((
                    Piece::Gun(rig.id),
                    hull.mul_transform(mount),
                    Dress::Model(Model::SiegeGun, stage),
                ));
            }
            (BossKind::Lantern, BossPart::Lead) => {
                use boss_models::lantern::LIGHT_MOUNT;
                let pool = (battle.zones().iter())
                    .find(|z| z.kind == BossZoneKind::Light && z.owner() == rig.id)
                    .map(|z| z.at);
                let target = pool.unwrap_or(helm.position);
                let reach = r.body.pos.distance(target).max(1.);
                let dip = if pool.is_some() {
                    (LIGHT_MOUNT.y / reach).atan()
                } else {
                    0.05
                };
                let mount = Transform::from_translation(LIGHT_MOUNT).with_rotation(
                    train(r.body.heading, r.body.pos, target) * Quat::from_rotation_x(-dip),
                );
                wanted.push((
                    Piece::Light(rig.id),
                    hull.mul_transform(mount),
                    Dress::Model(Model::Light, stage),
                ));
            }
            (BossKind::Maelstrom, BossPart::Lead) => {
                let spinning = (battle.zones().iter())
                    .any(|z| z.kind == BossZoneKind::Whirl && z.owner() == rig.id);
                let rate = if spinning { 2.6 } else { 0.5 };
                for (k, &hub) in boss_models::maelstrom::ROTORS.iter().enumerate() {
                    let turn = if k % 2 == 0 { 1. } else { -1. };
                    let mount = Transform::from_translation(hub)
                        .with_rotation(Quat::from_rotation_y(turn * rate * clock));
                    wanted.push((
                        Piece::Rotor(rig.id, k as u8),
                        hull.mul_transform(mount),
                        Dress::Model(Model::Rotor, stage),
                    ));
                }
            }
            (BossKind::Mothership, BossPart::Lead) => {
                // The gate drops outward like a ramp; wrecked, it hangs down.
                let open = if rig.jammed { 1. } else { rig.gate() };
                let mount = Transform::from_translation(boss_models::mothership::GATE)
                    .with_rotation(Quat::from_rotation_x(open * 1.45));
                wanted.push((
                    Piece::Gate(rig.id),
                    hull.mul_transform(mount),
                    Dress::Model(Model::Gate, stage),
                ));
            }
            (BossKind::Train, BossPart::Car { engine, index, .. }) => {
                // The chain from the car ahead, sagging between its stern and her bow.
                let ahead = (battle.rigs().iter())
                    .filter(|o| {
                        matches!(o.part, BossPart::Car { engine: e, index: i, .. }
                            if e == engine && i < index && raider(o.id).is_some_and(|r| r.afloat()))
                    })
                    .max_by_key(|o| match o.part {
                        BossPart::Car { index, .. } => index,
                        _ => 0,
                    });
                let from = match ahead {
                    Some(o) => raider(o.id).map(|a| {
                        frame(&sea, &a.body, a.class, 0.)
                            .transform_point(boss_models::barge::STERN_COUPLING)
                    }),
                    None => raider(engine).filter(|e| e.afloat()).map(|e| {
                        frame(&sea, &e.body, e.class, 0.)
                            .transform_point(boss_models::train::COUPLING)
                    }),
                };
                let Some(from) = from else { continue };
                let to = hull.transform_point(boss_models::barge::BOW_COUPLING);
                let sag = (from.distance(to) * 0.12).min(4.);
                for k in 0..LINKS {
                    let t = (f32::from(k) + 0.5) / f32::from(LINKS);
                    let at = from.lerp(to, t) - Vec3::Y * sag * 4. * t * (1. - t);
                    wanted.push((
                        Piece::Link(rig.id, k),
                        Transform::from_translation(at).with_scale(Vec3::splat(0.7)),
                        Dress::Chain,
                    ));
                }
            }
            _ => {}
        }
    }
    for w in battle.boss_works() {
        if w.kind != BossWorkKind::Battery {
            continue;
        }
        let left = w.strength / w.max.max(1.);
        let stage = if left > 0.6 {
            0
        } else if left > 0.3 {
            1
        } else {
            2
        };
        let rise = BATTERY_SINK * (1. - w.rise);
        let pose = Transform::from_xyz(w.at.x, sea.height(w.at) - rise, w.at.y)
            .with_rotation(Quat::from_rotation_y(-w.heading));
        wanted.push((
            Piece::Battery(w.id, stage),
            pose,
            Dress::Model(Model::Battery, stage),
        ));
    }
    for s in battle.strikes() {
        if s.kind != BossStrikeKind::Hurl {
            continue;
        }
        // It leaves the claw of the hurler that threw it.
        let claw = (battle.rigs().iter())
            .filter(|rig| rig.kind == BossKind::Hurler)
            .filter_map(|rig| raider(rig.id))
            .min_by(|a, b| (a.body.pos.distance(s.from)).total_cmp(&b.body.pos.distance(s.from)))
            .map(|r| {
                let claws = boss_models::hurler::CLAWS;
                frame(&sea, &r.body, r.class, 0.)
                    .transform_point(claws[(s.id % claws.len() as u64) as usize])
            })
            .unwrap_or(Vec3::new(s.from.x, 30., s.from.y));
        let p = s.progress();
        let ground = claw.xz().lerp(s.at, p);
        let height = claw.y * (1. - p) + 4. * 120. * p * (1. - p);
        let pose = Transform::from_xyz(ground.x, height, ground.y)
            .with_rotation(Quat::from_rotation_x(clock * 1.3) * Quat::from_rotation_z(clock * 0.7))
            .with_scale(Vec3::new(8., 6., 7.));
        wanted.push((Piece::Berg(s.id), pose, Dress::Ice));
    }
    let mut seen = Vec::new();
    for (piece, pose, dress) in wanted {
        seen.push(piece);
        if let Some(&e) = live.get(&piece) {
            cmd.entity(e).insert(pose);
            continue;
        }
        let root = cmd.spawn((pose, Visibility::default())).id();
        match dress {
            Dress::Model(model, stage) => {
                models.ensure(&mut meshes, model, stage);
                if let Some((body, glow)) = models.get(model, stage) {
                    cmd.spawn((
                        Mesh3d(body.clone()),
                        MeshMaterial3d(kit.paint.clone()),
                        ChildOf(root),
                    ));
                    if let Some(glow) = glow {
                        cmd.spawn((
                            Mesh3d(glow.clone()),
                            MeshMaterial3d(models.glow.clone()),
                            NotShadowCaster,
                            ChildOf(root),
                        ));
                    }
                }
            }
            Dress::Ice | Dress::Chain => {
                let paint = if matches!(dress, Dress::Ice) {
                    kit.ice.clone()
                } else {
                    kit.chain.clone()
                };
                cmd.spawn((
                    Mesh3d(kit.ball.clone()),
                    MeshMaterial3d(paint),
                    ChildOf(root),
                ));
            }
        }
        live.insert(piece, root);
    }
    live.retain(|piece, e| {
        let keep = seen.contains(piece);
        if !keep {
            cmd.entity(*e).despawn();
        }
        keep
    });
}

/// Links drawn in each chain between the train's cars.
const LINKS: u8 = 7;
/// Metres under the sea a battery starts from as it rises.
const BATTERY_SINK: f32 = 14.;

type StateLine<'a> = (&'a mut Text, &'a mut TextColor);

/// The nearest boss's name, phase and ward over the screen.
fn banner(
    run: Res<Campaign>,
    helm: Res<PlayerHelm>,
    battle: Res<Encounter>,
    time: Res<Time>,
    mut node: Single<&mut Node, With<Banner>>,
    mut name: Single<&mut Text, (With<BannerName>, Without<BannerState>)>,
    mut state: Single<StateLine, (With<BannerState>, Without<BannerName>)>,
) {
    let nearest = (battle.rigs().iter())
        .filter(|rig| rig.is_lead())
        .filter_map(|rig| {
            let r = battle.raiders().iter().find(|r| r.body.id == rig.id)?;
            Some((rig, r.body.pos.distance(helm.position)))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1));
    let show = run.screen() == Screen::Sailing && nearest.is_some();
    node.display = if show { Display::Flex } else { Display::None };
    let Some((rig, range)) = nearest else { return };
    let phase = rig.phase + 1;
    let title = format!(
        "{}   |   PHASE {phase}/{}   |   {:.0} m",
        rig.kind.name().to_uppercase(),
        shipvivor_encounter::BOSS_PHASES,
        range
    );
    if name.0 != title {
        name.0 = title;
    }
    let (text, color) = &mut *state;
    let calm = Color::srgb_u8(239, 240, 220);
    let alarm = Color::srgb_u8(255, 148, 123);
    let flash = (time.elapsed_secs() * 6.).sin() > 0.;
    let barges = (battle.rigs().iter())
        .filter(|car| matches!(car.part, BossPart::Car { engine, .. } if engine == rig.id))
        .filter(|car| (battle.raiders().iter()).any(|r| r.body.id == car.id && r.afloat()))
        .count();
    let cut = usize::from(rig.cars).saturating_sub(barges);
    let need = (usize::from(rig.cars) * 2 * usize::from(rig.phase + 1)).div_ceil(5);
    let (line, tone) = if rig.dive().is_some() && rig.ward > 0. {
        (
            "SUBMERGED — watch for the sea to boil where she comes up".to_string(),
            Color::srgb_u8(150, 236, 255),
        )
    } else if rig.coupled > 0. && cut < need {
        (
            format!(
                "COUPLED — her barges hold her together: cut {} more",
                need - cut
            ),
            if flash { alarm } else { calm },
        )
    } else if rig.kind == BossKind::Mothership && rig.gate() > 0.5 && !rig.jammed {
        (
            "DOCK OPEN — shoot the gate at her stern".to_string(),
            if flash {
                Color::srgb_u8(255, 214, 96)
            } else {
                calm
            },
        )
    } else if rig.ward > 0. {
        (
            format!("WARDED — she seals her hull ({:.0} s)", rig.ward.ceil()),
            if flash { alarm } else { calm },
        )
    } else if rig.cars > 0 {
        (
            format!(
                "{} — {barges} of {} barges coupled",
                hint(rig.kind),
                rig.cars
            ),
            calm,
        )
    } else {
        (hint(rig.kind).to_string(), calm)
    };
    if text.0 != line {
        text.0 = line;
    }
    color.0 = tone;
}

/// One line on how to live through her.
fn hint(kind: BossKind) -> &'static str {
    match kind {
        BossKind::Lance => "Keep off her bow when the line turns red",
        BossKind::Cathedral => "Stay out of the rings before they fill",
        BossKind::MineMother => "Steer clear of the froth; shoot the mines",
        BossKind::Tesla => "Leave the charged band before it discharges",
        BossKind::IceQueen => "Keep out of the frost ring; shoot through the ice",
        BossKind::Maelstrom => "Fight the current at the whirlpool's edge",
        BossKind::Pyre => "Clear the oil before the flame runs back along it",
        BossKind::Siege => "Turn hard when the great gun commits",
        BossKind::Lantern => "Outrun the searchlight",
        BossKind::Carrier => "Change speed when the bomb stick walks your way",
        BossKind::Twin => "Find the strip between the lanes, then cross before the second wave",
        BossKind::Fortress => "Silence the batteries she raises before they range you",
        BossKind::Crawler => "Get off the crack before it heaves; never let her ram you",
        BossKind::Train => "Cut her barges away: she holds at each gate until you do",
        BossKind::Mothership => "Shoot her dock gate while it stands open",
        BossKind::Hurler => "Leave the ring before the berg lands, and mind the ice it leaves",
        BossKind::Monitor => "Watch for the boil: she comes up firing on your beam",
    }
}

/// With the dev tools, `SHIPVIVOR_BOSS=<kind>` (a key such as `lance`, a name, or
/// `random`) puts that boss to sea at the start of every patrol, about 1.3 km ahead of
/// the ship and coming for her. `SHIPVIVOR_BOSS=list` prints the kinds.
#[cfg(feature = "dev-tools")]
pub fn dev_boss(battle: &mut shipvivor_encounter::Battle, helm: &PlayerHelm, seed: u64) {
    let Ok(wanted) = std::env::var("SHIPVIVOR_BOSS") else {
        return;
    };
    let Some(kind) = BossKind::parse(&wanted, seed) else {
        let kinds: Vec<_> = BossKind::ALL.iter().map(|k| k.key()).collect();
        eprintln!(
            "SHIPVIVOR_BOSS: no boss {wanted:?}; try one of {}",
            kinds.join(", ")
        );
        return;
    };
    for range in [1300., 1100., 1500., 900., 1800., 700.] {
        for swing in [0., 0.5, -0.5, 1., -1., 1.6, -1.6, std::f32::consts::PI] {
            let bearing = helm.heading + swing;
            let at = helm.position + shipvivor_compass::direction(bearing) * range;
            let facing = shipvivor_compass::heading(helm.position - at);
            if let Ok(id) = battle.dev_boss(kind, at, facing, helm.position) {
                info!(
                    "SHIPVIVOR_BOSS: {} (ship {id}) at {range:.0} m",
                    kind.name()
                );
                return;
            }
        }
    }
    eprintln!(
        "SHIPVIVOR_BOSS: no open water to put {} to sea in",
        kind.name()
    );
}
