//! What the bosses show the player: their telegraphs painted into the sea, their shells
//! and bombs in the air, the lance's glow and beam, the parts of them that move (the
//! siege gun, the searchlight, the turbines, the dock gate), the batteries the fortress
//! raises, bergs in flight, the train's chains, and a banner naming the boss, her
//! phase and her ward. Their hulls are drawn with the fleet (see `boss_models`). See
//! `shipvivor_encounter::boss` for what they do.
use crate::{
    seascape::Sea,
    state::{Campaign, Encounter, PlayerHelm, Screen},
};
use bevy::{light::NotShadowCaster, prelude::*, render::render_resource::ShaderType};
use crate::boss_models::{self, Model};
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
    let (line, tone) = if rig.ward > 0. {
        let flash = (time.elapsed_secs() * 6.).sin() > 0.;
        (
            format!("WARDED — she seals her hull ({:.0} s)", rig.ward.ceil()),
            if flash {
                Color::srgb_u8(255, 148, 123)
            } else {
                Color::srgb_u8(239, 240, 220)
            },
        )
    } else {
        (hint(rig.kind).to_string(), Color::srgb_u8(239, 240, 220))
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
