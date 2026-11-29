//! The black smoke of burning oil and burning ships, as the battle view draws it.
//!
//! The encounter keeps every puff of the smoke, since the enemy's gunlayers cannot see
//! her through it (see `shipvivor_encounter::Soot`). Here each puff is drawn as a soft
//! sprite turned to face the eye. A fire keeps a couple of hundred of them aloft, many
//! over one another and spreading wide, so the sprite only reads a baked picture of
//! billowing smoke and lights it with a few sums. There is no marching through each
//! puff, as the gun smoke has. The baked picture carries how thick the smoke is, how
//! well its tops catch the light from above, and how much of its underside a fire
//! below would light. A fresh puff over a fierce fire glows orange from beneath.
use crate::{
    camera::FollowCamera,
    seascape::Sea,
    state::{Campaign, Encounter, Mode, Screen},
};
use bevy::{
    asset::{RenderAssetUsages, load_internal_asset, uuid_handle},
    camera::visibility::NoFrustumCulling,
    light::NotShadowCaster,
    mesh::MeshTag,
    prelude::*,
    render::render_resource::{AsBindGroup, Extent3d, ShaderType, TextureDimension, TextureFormat},
    shader::ShaderRef,
};

const SHADER: Handle<Shader> = uuid_handle!("b8d2c4e1-7f36-4a09-9c5e-2e41a6d07f93");

/// Pixels along each side of one baked puff, and puffs baked along each side of the
/// sheet. Each puff drawn takes one of them by its seed.
const SIDE: usize = 128;
const SHEET: usize = 2;

/// What the shader is told each frame.
#[derive(ShaderType, Clone, Debug, Default)]
struct PallLight {
    /// The colour a fire lights the smoke from below.
    fire: Vec4,
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct Pall {
    #[uniform(0)]
    light: PallLight,
    #[texture(1)]
    #[sampler(2)]
    billows: Handle<Image>,
}
impl Material for Pall {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
}

#[derive(Resource)]
struct Kit {
    quad: Handle<Mesh>,
    pall: Handle<Pall>,
}

/// A puff of the smoke drawn in the world, by its place in the encounter's list.
#[derive(Component)]
struct PuffSprite(usize);

pub struct SootPlugin;
impl Plugin for SootPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<Pall>::default());
        load_internal_asset!(app, SHADER, "soot.wesl", Shader::from_wesl);
        app.add_systems(Startup, setup)
            .add_systems(FixedUpdate, blow.before(crate::advance_ship))
            .add_systems(Update, draw.after(crate::camera::follow));
    }
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut palls: ResMut<Assets<Pall>>,
    mut images: ResMut<Assets<Image>>,
) {
    let billows = images.add(billows_image());
    commands.insert_resource(Kit {
        quad: meshes.add(Rectangle::new(2., 2.)),
        pall: palls.add(Pall {
            light: PallLight {
                fire: Vec4::new(1., 0.42, 0.12, 0.),
            },
            billows,
        }),
    });
}

/// The wind the sea shows blows the smoke in the encounter.
fn blow(sea: Res<Sea>, mut battle: ResMut<Encounter>) {
    let wind = crate::gunsmoke::breeze(&sea);
    battle.set_wind(Vec2::new(wind.x, wind.z));
}

/// The battle is drawn on patrol. In the yard and on the chart the smoke is not drawn.
fn at_sea(run: &Campaign) -> bool {
    !matches!(run.mode, Mode::Title | Mode::Trial)
        && !matches!(run.screen(), Screen::Drydock(_) | Screen::Chart)
}

/// Each puff in the encounter drawn where it is, each sprite kept while its puff lasts.
fn draw(
    mut commands: Commands,
    run: Res<Campaign>,
    battle: Res<Encounter>,
    kit: Res<Kit>,
    mut sprites: Query<(Entity, &PuffSprite, &mut Transform, &mut MeshTag), Without<FollowCamera>>,
) {
    let soot = if at_sea(&run) { battle.soot() } else { &[] };
    let mut drawn = vec![false; soot.len()];
    for (entity, sprite, mut pose, mut tag) in &mut sprites {
        let Some(puff) = soot.get(sprite.0) else {
            commands.entity(entity).despawn();
            continue;
        };
        drawn[sprite.0] = true;
        let wanted = Transform::from_translation(puff.at).with_scale(Vec3::splat(puff.radius()));
        if *pose != wanted {
            *pose = wanted;
        }
        tag.set_if_neq(MeshTag::new(look(puff)));
    }
    for (i, puff) in soot.iter().enumerate().filter(|(i, _)| !drawn[*i]) {
        commands.spawn((
            PuffSprite(i),
            Mesh3d(kit.quad.clone()),
            MeshMaterial3d(kit.pall.clone()),
            Transform::from_translation(puff.at).with_scale(Vec3::splat(puff.radius())),
            MeshTag::new(look(puff)),
            NotShadowCaster,
            // It is turned to the eye in the shader, so its box says nothing of where
            // it shows.
            NoFrustumCulling,
        ));
    }
}

/// The look of a puff, packed for the shader: how thick it is, the seed of its shape,
/// and how brightly the fire under it lights it, which dies away as it leaves the fire.
fn look(puff: &shipvivor_encounter::Soot) -> u32 {
    let thick = (puff.density() * 255.).clamp(0., 255.) as u32;
    let glow = (puff.heat * (1. - puff.age / 2.5).clamp(0., 1.)).powi(2);
    let glow = (glow * 255.) as u32;
    thick | (u32::from(puff.seed) << 8) | (glow << 16)
}

/// A sheet of billowing puffs, each a lumpy ball of smoke with smaller lumps round its
/// edge. Red is how thick the smoke is, green how well it is lit from above, where the
/// tops of the billows stand out into the light, and blue how much of it a fire below
/// would light: its underside and its thin edges.
fn billows_image() -> Image {
    let size = SIDE * SHEET;
    let mut data = vec![0_u8; size * size * 4];
    for sheet in 0..SHEET * SHEET {
        let seed = sheet as f32 * 17.31 + 3.7;
        let density = |u: f32, v: f32| {
            let r = (u * u + v * v).sqrt();
            let lumps = fbm(u * 2.4 + seed, v * 2.4 - seed * 0.7);
            let shape = (0.78 - r) * 2.4 + (lumps - 0.5) * 1.1;
            (shape / 0.35).clamp(0., 1.) * (0.6 + 0.8 * lumps).min(1.)
        };
        let (ox, oy) = ((sheet % SHEET) * SIDE, (sheet / SHEET) * SIDE);
        for y in 0..SIDE {
            for x in 0..SIDE {
                let u = (x as f32 + 0.5) / SIDE as f32 * 2. - 1.;
                // The image runs down the page, the puff up it.
                let v = 1. - (y as f32 + 0.5) / SIDE as f32 * 2.;
                let d = density(u, v);
                // Light from above: the less smoke lies over a point, the more it gets.
                let over: f32 = (1..=4).map(|k| density(u, v + 0.09 * k as f32)).sum();
                let lit = (-over * 0.55).exp();
                let under: f32 = (1..=3).map(|k| density(u, v - 0.1 * k as f32)).sum();
                let fired = (-under * 0.8).exp() * (0.5 - 0.5 * v).powf(0.6);
                let at = ((oy + y) * size + ox + x) * 4;
                data[at..at + 4].copy_from_slice(&[
                    (d * 255.) as u8,
                    (lit * 255.) as u8,
                    (fired.min(1.) * 255.) as u8,
                    255,
                ]);
            }
        }
    }
    Image::new(
        Extent3d {
            width: size as u32,
            height: size as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    )
}

fn hash(x: i32, y: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841);
    h = (h ^ (h >> 13)).wrapping_mul(0x5bd1_e995);
    (h ^ (h >> 15)) as f32 / u32::MAX as f32
}

fn noise(x: f32, y: f32) -> f32 {
    let (i, j) = (x.floor() as i32, y.floor() as i32);
    let (fx, fy) = (x - x.floor(), y - y.floor());
    let (sx, sy) = (fx * fx * (3. - 2. * fx), fy * fy * (3. - 2. * fy));
    let a = hash(i, j) + (hash(i + 1, j) - hash(i, j)) * sx;
    let b = hash(i, j + 1) + (hash(i + 1, j + 1) - hash(i, j + 1)) * sx;
    a + (b - a) * sy
}

/// Billows: big lumps with smaller ones on them.
fn fbm(x: f32, y: f32) -> f32 {
    0.55 * noise(x, y)
        + 0.28 * noise(x * 2.1 + 5.2, y * 2.1 - 1.3)
        + 0.17 * noise(x * 4.3 - 2.7, y * 4.3 + 8.1)
}
