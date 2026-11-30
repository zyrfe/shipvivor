//! The light cruiser's search radar, up her foremast, growing with each rank of the
//! card: a rectangular lattice aerial turning on the masthead, then a broader air
//! search array turning on the masthead, then the fixed faces of a phased array round
//! the foot of the mast above the bridge roof, with the air search kept turning over
//! them. Every piece is laid out in the bridge model's own frame, about the mast.
use super::{
    Anchor, DeckFitting, Facets,
    upperworks::{MAST_HEAD, MAST_Z},
};
use crate::state::{Campaign, Screen};
use bevy::prelude::*;

const STEEL: Color = Color::srgb(0.62, 0.65, 0.64);
const IRON: Color = Color::srgb(0.25, 0.28, 0.29);
const DIPOLE: Color = Color::srgb(0.84, 0.85, 0.80);
const FACE: Color = Color::srgb(0.18, 0.22, 0.25);
const SEAM: Color = Color::srgb(0.34, 0.39, 0.42);

/// Seconds an aerial takes to turn once: the small set briskly, the air search slower.
const TURN: [f32; 2] = [2.6, 4.2];

/// One rank's radar, shown while that many ranks or more are fitted. The small set
/// gives way to the air search at the second rank.
#[derive(Component)]
pub struct Radar {
    rank: u16,
}
/// An aerial that turns, and the seconds it takes to turn once.
#[derive(Component)]
pub struct Sweep(f32);

/// Every rank's radar, hidden until fitted, as children of `ship`.
pub(super) fn spawn(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    material: &Handle<StandardMaterial>,
    ship: Entity,
) {
    let fitting = |y: f32, z: f32| DeckFitting {
        anchor: Anchor::Bridge,
        x: 0.,
        y,
        z,
        size: Vec3::ONE,
    };
    // Both rotating sets sit on the masthead spindle, clear of the signal yard.
    for (rank, aerial, turn) in [(1, bedspring(), TURN[0]), (2, air_search(), TURN[1])] {
        let root = commands
            .spawn((
                Radar { rank },
                fitting(MAST_HEAD, MAST_Z),
                Transform::from_xyz(0., MAST_HEAD, MAST_Z),
                Visibility::Hidden,
                ChildOf(ship),
            ))
            .id();
        commands.spawn((
            Sweep(turn),
            Mesh3d(meshes.add(aerial)),
            MeshMaterial3d(material.clone()),
            Transform::default(),
            ChildOf(root),
        ));
    }
    commands.spawn((
        Radar { rank: 3 },
        fitting(super::BRIDGE_ROOF, MAST_Z),
        Transform::from_xyz(0., super::BRIDGE_ROOF, MAST_Z),
        Visibility::Hidden,
        Mesh3d(meshes.add(phased_array())),
        MeshMaterial3d(material.clone()),
        ChildOf(ship),
    ));
}

/// Show each rank's radar as fitted, the yard showing what is ordered, and turn the
/// aerials.
pub fn show(
    run: Res<Campaign>,
    time: Res<Time>,
    mut radars: Query<(&Radar, &mut Visibility)>,
    mut sweeps: Query<(&Sweep, &mut Transform)>,
) {
    let fitted = if matches!(run.screen(), Screen::Drydock(_)) {
        run.display_fittings().radar
    } else {
        run.fittings.radar
    };
    for (radar, mut shown) in &mut radars {
        let up = match radar.rank {
            1 => fitted == 1,
            rank => fitted >= rank,
        };
        shown.set_if_neq(if up {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    let dt = time.delta_secs();
    for (sweep, mut pose) in &mut sweeps {
        pose.rotate_y(std::f32::consts::TAU * dt / sweep.0);
    }
}

/// A rectangular bedspring aerial with a mesh reflector behind its rows of dipoles.
pub(crate) fn bedspring() -> Mesh {
    crate::models::authored("breakwater/radar/bedspring", || bedspring_code())
}

fn bedspring_code() -> Mesh {
    let mut m = Facets::default();
    let (width, h) = (3.85, 0.96);
    let w = width / 2.;
    let base = 0.12;
    m.tube(Vec3::ZERO, Vec3::Y * base, 0.07, 0.06, IRON);
    // The frame.
    let corner = |x: f32, y: f32| Vec3::new(x, base + y, 0.);
    for (a, b) in [
        (corner(-w, 0.), corner(w, 0.)),
        (corner(-w, h), corner(w, h)),
        (corner(-w, 0.), corner(-w, h)),
        (corner(w, 0.), corner(w, h)),
    ] {
        m.tube(a, b, 0.022, 0.022, STEEL);
    }
    // The six X-braced bays and central turntable are visible in the fitting card.
    let rear = Vec3::Z * 0.05;
    for bay in 0..6 {
        let x = -w + width * bay as f32 / 6.;
        let end = x + width / 6.;
        m.tube(
            corner(x, 0.) + rear,
            corner(end, h) + rear,
            0.016,
            0.016,
            STEEL,
        );
        m.tube(
            corner(x, h) + rear,
            corner(end, 0.) + rear,
            0.016,
            0.016,
            STEEL,
        );
    }
    m.tube(Vec3::ZERO, Vec3::Y * 0.055, 0.17, 0.17, STEEL);
    // Rows of dipoles across its face, and the reflector's bars behind them.
    let rows = 4;
    for r in 0..rows {
        let y = h * (r as f32 + 0.5) / rows as f32;
        m.tube(
            corner(-w, y) - Vec3::Z * 0.06,
            corner(w, y) - Vec3::Z * 0.06,
            0.012,
            0.012,
            DIPOLE,
        );
    }
    for c in 0..7 {
        let x = -w + width * c as f32 / 6.;
        m.tube(
            corner(x, 0.) + Vec3::Z * 0.05,
            corner(x, h) + Vec3::Z * 0.05,
            0.01,
            0.01,
            IRON,
        );
    }
    m.finish()
}

/// The air search array: a broad, shallow aerial on a turntable, its face a lattice
/// and its back braced to the pedestal.
pub(crate) fn air_search() -> Mesh {
    crate::models::authored("breakwater/radar/air-search", || air_search_code())
}

fn air_search_code() -> Mesh {
    let mut m = Facets::default();
    let (w, low, high) = (2.78, 0.22, 1.12);
    m.tube(Vec3::ZERO, Vec3::Y * low, 0.09, 0.08, IRON);
    m.tube(Vec3::Y * (low - 0.04), Vec3::Y * low, 0.2, 0.2, STEEL);
    let at = |x: f32, y: f32, z: f32| Vec3::new(x, y + 0.16 * (x / w).powi(2), z);
    // The frame, curved a little forward at its ends like a reflector.
    let bow = |x: f32| -0.27 * (x / w).powi(2);
    let steps = 10;
    for i in 0..steps {
        let (x0, x1) = (
            -w + 2. * w * i as f32 / steps as f32,
            -w + 2. * w * (i + 1) as f32 / steps as f32,
        );
        for y in [low, high] {
            m.tube(at(x0, y, bow(x0)), at(x1, y, bow(x1)), 0.026, 0.026, STEEL);
        }
        for (y0, y1) in [(low, high), (high, low)] {
            m.tube(
                at(x0, y0, bow(x0)),
                at(x1, y1, bow(x1)),
                0.012,
                0.012,
                STEEL,
            );
        }
    }
    for i in 0..=steps {
        let x = -w + 2. * w * i as f32 / steps as f32;
        m.tube(
            at(x, low, bow(x)),
            at(x, high, bow(x)),
            0.013,
            0.013,
            DIPOLE,
        );
    }
    for k in 1..4 {
        let y = low + (high - low) * k as f32 / 4.;
        for i in 0..steps {
            let (x0, x1) = (
                -w + 2. * w * i as f32 / steps as f32,
                -w + 2. * w * (i + 1) as f32 / steps as f32,
            );
            m.tube(at(x0, y, bow(x0)), at(x1, y, bow(x1)), 0.009, 0.009, IRON);
        }
    }
    // Back stays from the pedestal to the frame.
    for x in [-0.7 * w, 0.7 * w] {
        m.tube(at(0., low, 0.18), at(x, high, bow(x)), 0.02, 0.02, IRON);
        m.tube(at(0., low, 0.18), at(x, low, bow(x)), 0.02, 0.02, IRON);
    }
    m.finish()
}

/// The phased array: a squat deckhouse round the mast's foot, four broad faces leaning
/// back on it, one to each quarter, each tiled in a grid of seams.
pub(crate) fn phased_array() -> Mesh {
    crate::models::authored("breakwater/radar/phased-array", || phased_array_code())
}

fn phased_array_code() -> Mesh {
    let mut m = Facets::default();
    let (half, top) = (1.40, 1.4);
    // The deckhouse: a box from the bridge roof's level, its corners cut back.
    let ring = |y: f32, r: f32| -> [Vec3; 8] {
        let cut = 0.76 * r;
        [
            Vec3::new(-cut, y, -r),
            Vec3::new(cut, y, -r),
            Vec3::new(r, y, -cut),
            Vec3::new(r, y, cut),
            Vec3::new(cut, y, r),
            Vec3::new(-cut, y, r),
            Vec3::new(-r, y, cut),
            Vec3::new(-r, y, -cut),
        ]
    };
    let (foot, crown) = (ring(0., half), ring(top, half * 0.73));
    // The mast stands aft of the wheelhouse. Carry the array down to the deck
    // behind it, where the wheelhouse roof no longer supports the housing.
    let (base, shoulder) = (
        ring(2.93 - super::BRIDGE_ROOF, half * 0.80),
        ring(0., half * 0.86),
    );
    for i in 0..8 {
        let j = (i + 1) % 8;
        m.quad([base[i], shoulder[i], shoulder[j], base[j]], IRON);
        m.quad([shoulder[i], foot[i], foot[j], shoulder[j]], STEEL);
        m.quad([foot[i], crown[i], crown[j], foot[j]], STEEL);
    }
    for i in 1..7 {
        m.triangle([crown[0], crown[i + 1], crown[i]], STEEL);
    }
    // The faces: on the four broad sides, standing proud and leaning back with them.
    for side in [0, 2, 4, 6] {
        let j = side + 1;
        let (a, b) = (foot[side], foot[j]);
        let (c, d) = (crown[side], crown[j]);
        let out = ((a + b) / 2.).with_y(0.).normalize_or_zero() * 0.03;
        let lerp = |p: Vec3, q: Vec3, t: f32| p + (q - p) * t;
        let corner = |u: f32, v: f32| {
            let low = lerp(a, b, u);
            let high = lerp(d, c, 1. - u);
            lerp(low, high, v) + out
        };
        let (u0, u1, v0, v1) = (0.08, 0.92, 0.14, 0.91);
        m.quad(
            [
                corner(u0, v0),
                corner(u0, v1),
                corner(u1, v1),
                corner(u1, v0),
            ],
            FACE,
        );
        // Seams across the face, a little prouder still.
        let lift = out * 1.4;
        for k in 1..4 {
            let u = u0 + (u1 - u0) * k as f32 / 4.;
            m.tube(
                corner(u, v0) + lift,
                corner(u, v1) + lift,
                0.008,
                0.008,
                SEAM,
            );
        }
        for k in 1..4 {
            let v = v0 + (v1 - v0) * k as f32 / 4.;
            m.tube(
                corner(u0, v) + lift,
                corner(u1, v) + lift,
                0.008,
                0.008,
                SEAM,
            );
        }
    }
    m.finish()
}
