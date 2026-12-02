//! The Iceberg Hurler: a factory ship with two enormous articulated crane arms. Each
//! arm rises from a turntable on a tower high above her turrets: the forward arm
//! swings out to port with a faceted berg gripped in its claw, the after arm reaches
//! out to starboard with its claw open for the next.
use super::kit::*;

pub const FRAME: &Frame = &PARLIAMENT;

const D: f32 = PARLIAMENT.deck;

const ICE_DEEP: Color = Color::srgb_u8(128, 178, 204);
const SNOW: Color = Color::srgb_u8(226, 238, 244);

/// One crane arm: shoulder on the turntable, elbow, wrist, and the way the claw
/// points from the wrist.
struct Arm {
    shoulder: Vec3,
    elbow: Vec3,
    wrist: Vec3,
    claw: Vec3,
    /// How far along the claw's axis its grip centre lies from the wrist.
    reach: f32,
    holding: bool,
}

const FORE_ARM: Arm = Arm {
    shoulder: Vec3::new(-1.5, 27., -12.5),
    elbow: Vec3::new(-8., 43., -24.),
    wrist: Vec3::new(-13., 35., -33.5),
    claw: Vec3::new(-0.23016, -0.91864, -0.32122),
    reach: 7.,
    holding: true,
};
const AFT_ARM: Arm = Arm {
    shoulder: Vec3::new(1.5, 27., 12.5),
    elbow: Vec3::new(10., 39., 22.),
    wrist: Vec3::new(17., 17., 30.),
    claw: Vec3::new(0.2331, -0.9315, 0.2793),
    reach: 5.,
    holding: false,
};

/// Where each claw holds its berg: the forward claw's berg centre, and the grip centre
/// of the after claw, open and empty.
pub const CLAWS: &[Vec3] = &[
    Vec3::new(-14.611, 28.570, -35.749),
    Vec3::new(18.166, 12.343, 31.397),
];

/// The towers the arms rise from: each stands in a gap between the gun pairs.
const TOWER_Z: [f32; 2] = [-12.5, 12.5];
const TOWER_TOP: f32 = 23.;

pub fn build(b: &mut Build, stage: u8) {
    let burn = burnt(stage);
    hull_body(b, burn);
    for z in TOWER_Z {
        tower(b, z, stage);
    }
    for arm in [&FORE_ARM, &AFT_ARM] {
        crane_arm(b, arm, stage);
    }
    berg(&mut b.body, grip(&FORE_ARM), 7.8, 17);
    match stage {
        0 | 1 => factory(b, stage),
        _ => factory_wreck(b),
    }
    fore_and_aft(b, stage);
}

// ---------------------------------------------------------------------------------
// Hull.

/// Her hull, with a rusted armour belt and hazard bands at the bow.
fn hull_body(b: &mut Build, burn: f32) {
    let paint = HullPaint {
        bottom: ANTIFOUL,
        boot: BOOT,
        sides: scorched(HULL, burn * 0.6),
        deck: scorched(DECK, burn * 0.7),
    };
    hull(&mut b.body, &outline(FRAME), 3., D, 1.03, &paint);
    let plan = outline(FRAME);
    let rust = scorched(RUST, burn * 0.5);
    let dark = scorched(RUST_DARK, burn * 0.5);
    for s in [-1., 1.] {
        for k in 0..6 {
            let z0 = -24. + k as f32 * 9.;
            let mut pts = Vec::new();
            for (z, inset) in [(z0, 0.9), (z0 + 8.4, -0.9)] {
                let (x, xo) = (half_beam(&plan, z), half_beam(&plan, z + inset));
                for (x, y, z) in [
                    (x - 0.4, 0.5, z),
                    (x - 0.4, 2.4, z),
                    (xo + 0.55, 0.5, z + inset),
                    (xo + 0.55, 2.4, z + inset),
                ] {
                    pts.push(Vec3::new(x * s, y, z));
                }
            }
            let paint = if k % 2 == 0 { rust } else { dark };
            convex(&mut b.body, &pts, |_| paint);
        }
    }
}

/// Her half-beam at `z` along the hull plan's starboard side.
fn half_beam(plan: &[(f32, f32)], z: f32) -> f32 {
    let side: Vec<(f32, f32)> = plan.iter().copied().filter(|p| p.0 >= 0.).collect();
    for w in side.windows(2) {
        let ((x0, z0), (x1, z1)) = (w[0], w[1]);
        if z >= z0 && z <= z1 {
            return x0 + (x1 - x0) * (z - z0) / (z1 - z0);
        }
    }
    side.iter().map(|p| p.0).fold(0., f32::max) * 0.5
}

// ---------------------------------------------------------------------------------
// Towers and arms.

/// A crane tower in the gap between gun pairs: slim below the turrets' reach, broad
/// above, with a turntable and an operator's cab on top.
fn tower(b: &mut Build, z: f32, stage: u8) {
    let burn = burnt(stage);
    let dark = [0.25, 0.5, 0.75][usize::from(stage.min(2))];
    let wall = scorched(HULL, burn);
    house(
        b,
        Vec3::new(-3.8, D, z - 1.8),
        Vec3::new(3.8, 11., z + 1.8),
        wall,
        scorched(IRON, burn),
        3,
        dark,
    );
    house(
        b,
        Vec3::new(-5., 11., z - 3.6),
        Vec3::new(5., TOWER_TOP, z + 3.6),
        scorched(PLATE, burn),
        scorched(IRON, burn),
        4,
        dark,
    );
    for s in [-1., 1.] {
        // Buttresses from the slim foot out to the broad head.
        strut(
            &mut b.body,
            Vec3::new(3.8 * s, 9.8, z + 1.6 * s),
            Vec3::new(4.6 * s, 11.2, z + 3.4 * s),
            0.7,
            scorched(RUST, burn),
        );
        strut(
            &mut b.body,
            Vec3::new(-3.8 * s, 9.8, z + 1.6 * s),
            Vec3::new(-4.6 * s, 11.2, z + 3.4 * s),
            0.7,
            scorched(RUST, burn),
        );
        stripes(
            &mut b.body,
            [
                Vec3::new(5. * s, TOWER_TOP - 1.6, z - 3.6),
                Vec3::new(5. * s, TOWER_TOP - 1.6, z + 3.6),
                Vec3::new(5. * s, TOWER_TOP - 0.4, z + 3.6),
                Vec3::new(5. * s, TOWER_TOP - 0.4, z - 3.6),
            ],
            Vec3::X * s,
            6,
            0.5,
            HAZARD,
            HAZARD_DARK,
        );
    }
    let table = Vec3::new(0., TOWER_TOP, z);
    drum(
        &mut b.body,
        table,
        table + Vec3::Y * 1.6,
        4.6,
        scorched(RUST_DARK, burn),
    );
    drum(
        &mut b.body,
        table + Vec3::Y * 1.6,
        table + Vec3::Y * 2.2,
        4.9,
        scorched(HAZARD, burn),
    );
    // The operator's cab beside the shoulder.
    let side = if z < 0. { 1. } else { -1. };
    let cab = Vec3::new(2.6 * side, TOWER_TOP + 2.2, z);
    block(
        &mut b.body,
        cab - Vec3::new(1.5, 0., 1.6),
        cab + Vec3::new(1.5, 2.4, 1.6),
        scorched(PLATE_LIGHT, burn),
        scorched(IRON, burn),
    );
    windows(
        &mut b.glow,
        cab + Vec3::new(-0.9, 0.9, -1.6),
        Vec3::X * 0.9,
        -Vec3::Z,
        3,
        0.7,
        1.0,
        if stage == 2 { 0.7 } else { 0. },
        WINDOW,
    );
    windows(
        &mut b.glow,
        cab + Vec3::new(1.5 * side, 0.9, -0.9),
        Vec3::Z * 0.9,
        Vec3::X * side,
        3,
        0.7,
        1.0,
        if stage == 2 { 0.7 } else { 0. },
        WINDOW,
    );
}

/// A crane arm: shoulder casting on the turntable, upper boom and forearm as tapered
/// box beams, rams, joint drums, and the claw.
fn crane_arm(b: &mut Build, arm: &Arm, stage: u8) {
    // The arms are her weapon: they stay readable, scorched less than the rest.
    let burn = burnt(stage) * 0.6;
    let rust = scorched(RUST, burn);
    let iron = scorched(HULL, burn);
    let axis = (arm.elbow - arm.shoulder)
        .cross(arm.wrist - arm.elbow)
        .normalize();
    // Shoulder casting on the turntable.
    let foot = Vec3::new(arm.shoulder.x * 0.3, TOWER_TOP + 2.2, arm.shoulder.z);
    tier(
        &mut b.body,
        foot,
        Vec3::new(6.5, 3.6, 6.5),
        0.7,
        iron,
        scorched(RUST_DARK, burn),
    );
    beam(
        &mut b.body,
        arm.shoulder,
        arm.elbow,
        (3.4, 4.2),
        (2.8, 3.4),
        rust,
        burn,
    );
    beam(
        &mut b.body,
        arm.elbow,
        arm.wrist,
        (2.8, 3.4),
        (2.2, 2.6),
        iron,
        burn,
    );
    for (at, r) in [(arm.shoulder, 2.7), (arm.elbow, 2.4), (arm.wrist, 1.9)] {
        joint(&mut b.body, at, axis, r, burn);
    }
    rams(&mut b.body, arm, axis, burn);
    let web = arm.shoulder.lerp(arm.elbow, 0.12) - Vec3::Y * 2.4;
    lattice(
        &mut b.body,
        web,
        arm.elbow - (arm.elbow - arm.shoulder).normalize() * 3. - Vec3::Y * 2.6,
        1.3,
        scorched(RUST_DARK, burn),
    );
    claw(b, arm, stage);
    for at in [arm.elbow + Vec3::Y * 2.6, arm.wrist + Vec3::Y * 2.1] {
        lamp(&mut b.glow, at, 1.0, LAMP);
    }
    if stage == 2 {
        flame(
            &mut b.glow,
            Vec3::new(arm.shoulder.x * 0.3, TOWER_TOP + 2.2, arm.shoulder.z) + Vec3::X * 3.,
            5.5,
            11 + arm.shoulder.z as i32 as u32,
        );
    }
}

/// The grip centre of an arm's claw; `CLAWS` holds these values.
fn grip(arm: &Arm) -> Vec3 {
    arm.wrist + arm.claw.normalize() * arm.reach
}

/// A box beam from `a` to `b`, `(width, height)` at each end, its top kept up, with
/// hazard bands near each end.
fn beam(
    m: &mut Facets,
    a: Vec3,
    b: Vec3,
    (w0, h0): (f32, f32),
    (w1, h1): (f32, f32),
    color: Color,
    burn: f32,
) {
    let d = (b - a).normalize();
    let side = d.cross(Vec3::Y).normalize();
    let up = side.cross(d).normalize();
    let corners = |p: Vec3, w: f32, h: f32| {
        [
            p + side * w / 2. + up * h / 2.,
            p - side * w / 2. + up * h / 2.,
            p - side * w / 2. - up * h / 2.,
            p + side * w / 2. - up * h / 2.,
        ]
    };
    let (ca, cb) = (corners(a, w0, h0), corners(b, w1, h1));
    let pts: Vec<Vec3> = ca.iter().chain(cb.iter()).copied().collect();
    convex(m, &pts, |n| {
        if n.dot(up) > 0.7 {
            scorched(RUST_DARK, burn)
        } else {
            color
        }
    });
    // Hazard bands on both flanks, near each end.
    for (t0, t1) in [(0.12, 0.3), (0.7, 0.88)] {
        for (i, j, out) in [(0, 3, side), (1, 2, -side)] {
            let q = |t: f32, k: usize, l: usize, f: f32| {
                ca[k].lerp(cb[k], t).lerp(ca[l].lerp(cb[l], t), f)
            };
            stripes(
                m,
                [
                    q(t0, j, i, 0.12),
                    q(t1, j, i, 0.12),
                    q(t1, i, j, 0.12),
                    q(t0, i, j, 0.12),
                ],
                out,
                5,
                0.6,
                scorched(HAZARD, burn),
                HAZARD_DARK,
            );
        }
    }
}

/// A joint drum across the arm at `at`, with a brass hub at each end.
fn joint(m: &mut Facets, at: Vec3, axis: Vec3, r: f32, burn: f32) {
    let half = axis * 2.3;
    drum(m, at - half, at + half, r, scorched(RUST_DARK, burn));
    for s in [-1., 1.] {
        let end = at + half * s;
        drum(m, end, end + axis * 0.5 * s, r * 0.45, BRASS);
    }
}

/// Hydraulic rams: from the shoulder casting up under the upper boom, and from the
/// upper boom to the forearm.
fn rams(m: &mut Facets, arm: &Arm, axis: Vec3, burn: f32) {
    let steel = scorched(PLATE_LIGHT, burn * 0.5);
    let iron = scorched(IRON, burn);
    for s in [-1., 1.] {
        let off = axis * 2.0 * s;
        let base = Vec3::new(arm.shoulder.x * 0.3, TOWER_TOP + 3.4, arm.shoulder.z)
            + (arm.shoulder - arm.elbow).normalize() * 2.5
            + off;
        let top = arm.shoulder.lerp(arm.elbow, 0.55) + off - Vec3::Y * 1.6;
        piston(m, base, top, 0.85, iron, steel);
    }
    let from = arm.shoulder.lerp(arm.elbow, 0.7) + Vec3::Y * 2.3;
    let to = arm.elbow.lerp(arm.wrist, 0.35) + Vec3::Y * 1.6;
    piston(m, from, to, 0.7, iron, steel);
}

/// A hydraulic piston: a fat cylinder half way, a bright rod the rest.
fn piston(m: &mut Facets, a: Vec3, b: Vec3, r: f32, body: Color, rod: Color) {
    let mid = a.lerp(b, 0.55);
    drum(m, a, mid, r, body);
    tube(m, mid, b, r * 0.5, r * 0.5, rod);
}

/// The claw at the wrist: a palm casting and four two-jointed fingers, wrapped round a
/// berg or splayed open.
fn claw(b: &mut Build, arm: &Arm, stage: u8) {
    let burn = burnt(stage);
    let dir = arm.claw.normalize();
    let u = dir.cross(Vec3::X).normalize();
    let v = dir.cross(u);
    let palm = arm.wrist + dir * 1.4;
    let mut pts = Vec::new();
    for (p, s) in [(arm.wrist, 2.2), (palm + dir * 1.2, 3.0)] {
        for k in 0..6 {
            let a = k as f32 * std::f32::consts::TAU / 6.;
            pts.push(p + (u * a.cos() + v * a.sin()) * s);
        }
    }
    convex(&mut b.body, &pts, |_| scorched(IRON, burn));
    let rust = scorched(RUST, burn);
    let steel = scorched(PLATE_LIGHT, burn * 0.5);
    for k in 0..4 {
        let a = (k as f32 + 0.5) * std::f32::consts::TAU / 4.;
        let radial = u * a.cos() + v * a.sin();
        let knuckle = palm + dir * 1.2 + radial * 2.4;
        let (mid, tip) = if arm.holding {
            (
                arm.wrist + dir * 4.0 + radial * 7.0,
                arm.wrist + dir * 9.6 + radial * 4.4,
            )
        } else {
            (
                arm.wrist + dir * 3.6 + radial * 5.6,
                arm.wrist + dir * 7.4 + radial * 4.6,
            )
        };
        finger(&mut b.body, knuckle, mid, 1.3, rust);
        finger(&mut b.body, mid, tip, 1.0, steel);
        joint_pin(&mut b.body, mid, radial.cross(dir), rust);
    }
    lamp(&mut b.glow, palm + dir * 0.5 - v * 3.1, 0.9, SEARCH);
}

/// A tapered finger segment from `a` to a blunt point at `b`.
fn finger(m: &mut Facets, a: Vec3, b: Vec3, r: f32, color: Color) {
    let d = (b - a).normalize();
    let u = d.any_orthonormal_vector() * r;
    let v = d.cross(u);
    let tip_u = u * 0.35;
    let tip_v = v * 0.35;
    convex(
        m,
        &[
            a + u,
            a + v,
            a - u,
            a - v,
            b + tip_u,
            b + tip_v,
            b - tip_u,
            b - tip_v,
        ],
        |_| color,
    );
}

/// A short pin across a finger joint.
fn joint_pin(m: &mut Facets, at: Vec3, axis: Vec3, color: Color) {
    let axis = axis.normalize();
    drum(m, at - axis * 1.1, at + axis * 1.1, 0.8, color);
}

/// An irregular faceted iceberg chunk about `r` in radius round `c`.
fn berg(m: &mut Facets, c: Vec3, r: f32, seed: u32) {
    let mut pts = Vec::new();
    for k in 0..30u32 {
        // Points spread over a sphere by the golden angle, pushed in and out.
        let y = 1. - 2. * (k as f32 + 0.5) / 30.;
        let ring = (1. - y * y).sqrt();
        let a = k as f32 * 2.399_963 + hash(seed * 7 + k);
        let push = 0.72 + 0.36 * hash(seed * 13 + k * 3);
        let flat = if y < -0.6 { 0.8 } else { 1. };
        pts.push(c + Vec3::new(a.cos() * ring * 1.05, y * 0.92 * flat, a.sin() * ring) * r * push);
    }
    convex(m, &pts, |n| {
        if n.y > 0.55 {
            SNOW
        } else if n.y > -0.25 {
            if hash((n.x * 97. + n.z * 31.) as i32 as u32) > 0.5 {
                ICE
            } else {
                Color::srgb_u8(170, 210, 226)
            }
        } else {
            ICE_DEEP
        }
    });
}

// ---------------------------------------------------------------------------------
// The factory.

/// The factory between the towers: a hall on the deck in the middle gap, a broad works
/// above the turrets, furnaces, stacks and walkways.
fn factory(b: &mut Build, stage: u8) {
    let burn = burnt(stage);
    let dark = if stage == 0 { 0.25 } else { 0.55 };
    let wall = scorched(HULL, burn);
    let roof = scorched(RUST_DARK, burn);
    house(
        b,
        Vec3::new(-7.6, D, -3.2),
        Vec3::new(7.6, 11.4, 3.2),
        wall,
        roof,
        2,
        dark,
    );
    house(
        b,
        Vec3::new(-5.4, 11.4, -8.6),
        Vec3::new(5.4, 18.5, 8.6),
        scorched(PLATE, burn),
        roof,
        2,
        dark,
    );
    house(
        b,
        Vec3::new(-3.6, 18.5, -5.),
        Vec3::new(3.6, 23., 5.),
        wall,
        roof,
        1,
        dark,
    );
    house(
        b,
        Vec3::new(-5.4, 18.5, 5.4),
        Vec3::new(-0.6, 21.5, 8.6),
        scorched(PLATE, burn),
        roof,
        1,
        dark,
    );
    if stage == 0 {
        house(
            b,
            Vec3::new(1., 18.5, -8.6),
            Vec3::new(5.4, 21., -5.4),
            scorched(PLATE, burn),
            roof,
            1,
            dark,
        );
        gable(
            &mut b.body,
            Vec3::new(0., 23., 0.),
            Vec3::new(7.2, 3.2, 10.),
            scorched(RUST_DARK, burn),
            scorched(HULL, burn),
        );
    } else {
        // A shell has torn the gable and the forward roof house open.
        stump(
            &mut b.body,
            Vec3::new(3.2, 18.5, -7.),
            Vec3::new(4.4, 2.2, 3.2),
            61,
            scorched(PLATE, burn),
        );
        gable(
            &mut b.body,
            Vec3::new(0., 23., 3.),
            Vec3::new(7.2, 3.2, 4.),
            scorched(RUST_DARK, burn),
            scorched(HULL, burn),
        );
        flame(&mut b.glow, Vec3::new(0., 23., -2.5), 4.5, 62);
        flame(&mut b.glow, Vec3::new(3.2, 19.5, -7.), 3.5, 63);
    }
    for s in [-1., 1.] {
        let c = Vec3::new(5.46 * s, 11.4, -4.);
        let q = [
            c,
            c + Vec3::Z * 3.6,
            c + Vec3::new(0., 4.6, 3.6),
            c + Vec3::Y * 4.6,
        ];
        if s > 0. {
            b.glow.quad([q[1], q[0], q[3], q[2]], FURNACE);
        } else {
            b.glow.quad(q, FURNACE);
        }
    }
    let stacks: &[(f32, f32, f32)] = &[(-2., 23., 14.), (2., 23., 14.), (0., 18.5, 7.)];
    for (i, &(x, y, h)) in stacks.iter().enumerate() {
        let z = if i == 2 { 7.2 } else { 1.5 };
        let h = if stage == 1 && i == 0 { h * 0.45 } else { h };
        let foot = Vec3::new(x, y, z);
        stack(&mut b.body, foot, h, 1.2, scorched(RUST, burn), CRIMSON);
        if stage == 1 && i == 0 {
            flame(&mut b.glow, foot + Vec3::Y * h, 3.5, 90);
        } else {
            disc(
                &mut b.glow,
                foot + Vec3::Y * (h + 0.04),
                Vec3::Y,
                0.95,
                8,
                FURNACE,
            );
        }
    }
    walkways(b, burn);
    if stage == 1 {
        flame(&mut b.glow, Vec3::new(-4., 18.5, -6.), 3.5, 91);
        flame(&mut b.glow, Vec3::new(5., 11.4, 6.), 3., 92);
    }
}

/// A gabled roof standing on `foot`, `size` across, high and long, its ridge fore and aft.
fn gable(m: &mut Facets, foot: Vec3, size: Vec3, roof: Color, wall: Color) {
    let (hx, hz) = (size.x / 2., size.z / 2.);
    let mut pts = Vec::new();
    for z in [-hz, hz] {
        pts.extend([
            foot + Vec3::new(-hx, 0., z),
            foot + Vec3::new(hx, 0., z),
            foot + Vec3::new(0., size.y, z),
        ]);
    }
    convex(m, &pts, |n| if n.y > 0.3 { roof } else { wall });
}

/// A yellow railing round the works' roof.
fn walkways(b: &mut Build, burn: f32) {
    let _ = burn;
    rail(
        &mut b.body,
        &[
            Vec3::new(-5.4, 18.5, -8.6),
            Vec3::new(5.4, 18.5, -8.6),
            Vec3::new(5.4, 18.5, 8.6),
            Vec3::new(-5.4, 18.5, 8.6),
            Vec3::new(-5.4, 18.5, -8.6),
        ],
        1.0,
        HAZARD,
    );
}

/// The wrecked factory: the deck hall stands, the works above burn as stumps.
fn factory_wreck(b: &mut Build) {
    let burn = burnt(2);
    let roof = scorched(RUST_DARK, burn);
    house(
        b,
        Vec3::new(-7.6, D, -3.2),
        Vec3::new(7.6, 11.4, 3.2),
        scorched(HULL, burn),
        roof,
        2,
        0.75,
    );
    stump(
        &mut b.body,
        Vec3::new(0., 11.4, 0.),
        Vec3::new(10.8, 6., 17.2),
        77,
        scorched(PLATE, burn),
    );
    for (i, &(x, z)) in [(-2.5, -5.), (2.5, 3.), (0., 6.5)].iter().enumerate() {
        flame(&mut b.glow, Vec3::new(x, 13.5, z), 7., 80 + i as u32);
    }
    // Fires breaking out of the towers' heads and on the deck.
    for (i, &(x, y, z)) in [
        (-5.2, 17., -12.5),
        (5.2, 19., 12.5),
        (6.5, D, 25.),
        (-6., D, -24.),
    ]
    .iter()
    .enumerate()
    {
        flame(&mut b.glow, Vec3::new(x, y, z), 4.5, 120 + i as u32);
    }
    for (i, &x) in [-2., 2.].iter().enumerate() {
        stack(
            &mut b.body,
            Vec3::new(x, 14., 1.5),
            3.,
            1.2,
            scorched(RUST, burn),
            CRIMSON,
        );
        flame(&mut b.glow, Vec3::new(x, 17., 1.5), 3., 85 + i as u32);
    }
}

/// Small works fore and aft: a signal mast in the forward gap, a store house and
/// derrick in the after gap, a low winch house on the quarterdeck.
fn fore_and_aft(b: &mut Build, stage: u8) {
    let burn = burnt(stage);
    let dark = [0.3, 0.55, 0.8][usize::from(stage.min(2))];
    house(
        b,
        Vec3::new(-3.4, D, -26.8),
        Vec3::new(3.4, 9.5, -22.2),
        scorched(HULL, burn),
        scorched(RUST_DARK, burn),
        2,
        dark,
    );
    house(
        b,
        Vec3::new(-3.4, D, 22.2),
        Vec3::new(3.4, 9., 25.2),
        scorched(HULL, burn),
        scorched(RUST_DARK, burn),
        2,
        dark,
    );
    let mast = Vec3::new(0., 9.5, -24.5);
    if stage < 2 {
        let top = mast
            + if stage == 0 {
                Vec3::Y * 12.
            } else {
                Vec3::new(3.5, 10.5, -2.)
            };
        lattice(&mut b.body, mast, top, 1.1, scorched(IRON, burn));
        lamp(&mut b.glow, top + Vec3::Y * 0.6, 1.0, LAMP);
    } else {
        flame(&mut b.glow, mast, 3., 95);
    }
    if stage < 2 {
        for x in [-1.6, 1.6] {
            stack(
                &mut b.body,
                Vec3::new(x, 9., 23.7),
                9.,
                0.9,
                scorched(RUST, burn),
                CRIMSON,
            );
            disc(
                &mut b.glow,
                Vec3::new(x, 18.04, 23.7),
                Vec3::Y,
                0.7,
                8,
                FURNACE,
            );
        }
    }
    stripes(
        &mut b.body,
        [
            Vec3::new(-3.4, D, -26.8),
            Vec3::new(3.4, D, -26.8),
            Vec3::new(3.4, D + 1.2, -26.8),
            Vec3::new(-3.4, D + 1.2, -26.8),
        ],
        -Vec3::Z,
        8,
        0.5,
        HAZARD,
        HAZARD_DARK,
    );
    // Winch house on the quarterdeck, below the stern gun's barrels.
    block(
        &mut b.body,
        Vec3::new(-3.5, D, 33.),
        Vec3::new(3.5, D + 1.2, 36.),
        scorched(IRON, burn),
        scorched(RUST, burn),
    );
    stripes(
        &mut b.body,
        [
            Vec3::new(-3.5, D, 33.),
            Vec3::new(3.5, D, 33.),
            Vec3::new(3.5, D + 1.0, 33.),
            Vec3::new(-3.5, D + 1.0, 33.),
        ],
        -Vec3::Z,
        8,
        0.5,
        HAZARD,
        HAZARD_DARK,
    );
}

// ---------------------------------------------------------------------------------
// Pieces.

/// A convex solid round `pts`, each face painted by its outward normal. Faces wind
/// outward, and coplanar points share one fanned face.
fn convex(m: &mut Facets, pts: &[Vec3], paint: impl Fn(Vec3) -> Color) {
    let mut p: Vec<Vec3> = Vec::new();
    for &q in pts {
        if !p.iter().any(|r| r.distance(q) < 1e-3) {
            p.push(q);
        }
    }
    let n = p.len();
    if n < 4 {
        return;
    }
    let centre = p.iter().copied().sum::<Vec3>() / n as f32;
    let scale = p.iter().map(|q| q.distance(centre)).fold(0., f32::max);
    let eps = scale * 2e-4 + 1e-5;
    let mut planes: Vec<(Vec3, f32)> = Vec::new();
    for i in 0..n {
        for j in i + 1..n {
            for k in j + 1..n {
                let cross = (p[j] - p[i]).cross(p[k] - p[i]);
                if cross.length() < 1e-7 * scale * scale {
                    continue;
                }
                let mut nrm = cross.normalize();
                let mut d = nrm.dot(p[i]);
                if nrm.dot(centre) > d {
                    nrm = -nrm;
                    d = -d;
                }
                if p.iter().any(|q| nrm.dot(*q) > d + eps) {
                    continue;
                }
                if planes
                    .iter()
                    .any(|&(m2, d2)| m2.dot(nrm) > 1. - 1e-4 && (d2 - d).abs() < eps * 4.)
                {
                    continue;
                }
                planes.push((nrm, d));
                face(m, &p, nrm, d, eps * 4., paint(nrm));
            }
        }
    }
}

/// Fans the face of a convex solid lying in the plane `nrm·p = d`, wound outward.
fn face(m: &mut Facets, p: &[Vec3], nrm: Vec3, d: f32, eps: f32, color: Color) {
    let mut on: Vec<Vec3> = p
        .iter()
        .copied()
        .filter(|q| (nrm.dot(*q) - d).abs() <= eps)
        .collect();
    let fc = on.iter().copied().sum::<Vec3>() / on.len() as f32;
    let Some(far) = on.iter().copied().find(|q| q.distance(fc) > 1e-4) else {
        return;
    };
    let u = (far - fc).normalize();
    let v = nrm.cross(u);
    let angle = |q: &Vec3| (*q - fc).dot(v).atan2((*q - fc).dot(u));
    on.sort_by(|a, b| angle(a).total_cmp(&angle(b)));
    for t in 1..on.len() - 1 {
        let tri = [on[0], on[t], on[t + 1]];
        if (tri[1] - tri[0]).cross(tri[2] - tri[0]).dot(nrm) > 1e-5 {
            m.triangle(tri, color);
        }
    }
}

/// A flat polygon of `sides` round `c`, `r` across (radius), facing `normal`.
fn disc(m: &mut Facets, c: Vec3, normal: Vec3, r: f32, sides: usize, color: Color) {
    let n = normal.normalize();
    let u = n.any_orthonormal_vector();
    let v = n.cross(u);
    let at = |i: usize| {
        let (s, co) = (i as f32 * std::f32::consts::TAU / sides as f32).sin_cos();
        c + (u * co + v * s) * r
    };
    for i in 0..sides {
        m.triangle([c, at(i), at(i + 1)], color);
    }
}

/// A four-sided spike from `base` (`r` across, radius) to a point at `tip`.
fn spike(m: &mut Facets, base: Vec3, tip: Vec3, r: f32, color: Color) {
    let d = (tip - base).normalize();
    let u = d.any_orthonormal_vector() * r;
    let v = d.cross(u);
    convex(m, &[base + u, base + v, base - u, base - v, tip], |_| color);
}

/// A tongue of fire standing on `at`, about `h` tall.
fn flame(glow: &mut Facets, at: Vec3, h: f32, seed: u32) {
    for k in 0..3u32 {
        let off = Vec3::new(hash(seed * 11 + k) - 0.5, 0., hash(seed * 13 + k) - 0.5) * h * 0.5;
        let tall = h * (0.6 + 0.4 * hash(seed * 5 + k));
        let lean = Vec3::new(hash(seed + k * 3) - 0.5, 0., hash(seed + k * 7) - 0.5) * h * 0.3;
        let color = if k == 0 { FURNACE } else { WINDOW };
        spike(
            glow,
            at + off,
            at + off + Vec3::Y * tall + lean,
            h * 0.22,
            color,
        );
    }
}

/// A broken stump of upper works on `foot`: a block whose top is torn off at uneven
/// heights, `size` at most.
fn stump(m: &mut Facets, foot: Vec3, size: Vec3, seed: u32, color: Color) {
    let (hx, hz) = (size.x / 2., size.z / 2.);
    let mut pts = Vec::new();
    for (k, (x, z)) in [(-hx, -hz), (hx, -hz), (hx, hz), (-hx, hz)]
        .into_iter()
        .enumerate()
    {
        pts.push(foot + Vec3::new(x, 0., z));
        let h = size.y * (0.35 + 0.65 * hash(seed + k as u32 * 5));
        pts.push(foot + Vec3::new(x, h, z));
    }
    convex(m, &pts, |n| if n.y > 0.5 { SOOT } else { color });
}
