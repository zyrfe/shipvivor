//! The Ice Queen: an icebreaker sorceress-ship. A massive raked, ice-crusted bow, a
//! frosted palace raised on three pylons above her turrets and crowned with ice
//! spikes round a glowing crystal, and frost vents along both beams that breathe on
//! the sea to freeze it.
use super::kit::*;

pub const FRAME: &Frame = &PARLIAMENT;

const D: f32 = PARLIAMENT.deck;

/// Packed ice: crusts, icicles and the crown's spikes.
const ICE_DEEP: Color = Color::srgb_u8(128, 178, 204);
const SNOW: Color = Color::srgb_u8(226, 238, 244);

/// The mouths of her frost vents, four down each beam, aimed out and down at the sea.
/// The game breathes frost from these.
pub const VENTS: &[Vec3] = &[
    Vec3::new(-12.5, 1.3, -12.0),
    Vec3::new(12.5, 1.3, -12.0),
    Vec3::new(-12.6, 1.3, -1.0),
    Vec3::new(12.6, 1.3, -1.0),
    Vec3::new(-12.66, 1.3, 10.0),
    Vec3::new(12.66, 1.3, 10.0),
    Vec3::new(-12.03, 1.3, 21.0),
    Vec3::new(12.03, 1.3, 21.0),
];

pub fn build(b: &mut Build, stage: u8) {
    let burn = burnt(stage);
    hull_and_bow(b, burn);
    for &mouth in VENTS {
        vent(b, mouth, burn);
    }
    pylons(b, stage);
    match stage {
        0 => palace(b, 0),
        1 => palace(b, 1),
        _ => palace_wreck(b),
    }
    foremast(b, stage);
    stern_works(b, burn);
}

// ---------------------------------------------------------------------------------
// Hull.

/// Her slab-sided hull, the great raked ice-breaking bow and its ice crust.
fn hull_and_bow(b: &mut Build, burn: f32) {
    let paint = HullPaint {
        bottom: ANTIFOUL,
        boot: BOOT,
        sides: scorched(HULL, burn * 0.6),
        deck: scorched(DECK, burn * 0.7),
    };
    let plan = [
        (7.0, -28.),
        (10.2, -13.4),
        (10.4, 16.1),
        (7.94, 34.1),
        (5.3, 37.9),
        (-5.3, 37.9),
        (-7.94, 34.1),
        (-10.4, 16.1),
        (-10.2, -13.4),
        (-7.0, -28.),
    ];
    hull(&mut b.body, &plan, 3., D, 1.0, &paint);
    bow(b, burn);
    belt(b, burn);
}

/// The raked bow: a faceted armoured wedge whose stem runs from far forward at the
/// deck down and back to the forefoot, with an ice knife on the stem.
fn bow(b: &mut Build, burn: f32) {
    let mut upper = vec![Vec3::new(0., D, -52.), Vec3::new(0., 0., -41.5)];
    let mut lower = vec![Vec3::new(0., 0., -41.5), Vec3::new(0., -2.6, -35.)];
    for s in [-1., 1.] {
        upper.extend([
            Vec3::new(3.2 * s, D, -47.),
            Vec3::new(5.8 * s, D, -38.5),
            Vec3::new(7.3 * s, D, -28.),
            Vec3::new(4.6 * s, 0., -35.),
            Vec3::new(7.0 * s, 0., -28.),
        ]);
        lower.extend([
            Vec3::new(4.6 * s, 0., -35.),
            Vec3::new(7.0 * s, 0., -28.),
            Vec3::new(5.4 * s, -2.6, -28.),
        ]);
    }
    let side = scorched(PLATE, burn * 0.6);
    let deck = scorched(DECK, burn * 0.7);
    convex(&mut b.body, &upper, |n| if n.y > 0.9 { deck } else { side });
    convex(&mut b.body, &lower, |_| ANTIFOUL);
    // Rust bands down the bow's armour chines.
    for s in [-1., 1.] {
        strut(
            &mut b.body,
            Vec3::new(3.2 * s, D - 0.1, -46.9),
            Vec3::new(4.6 * s, 0.1, -35.),
            0.5,
            RUST,
        );
        strut(
            &mut b.body,
            Vec3::new(5.8 * s, D - 0.1, -38.4),
            Vec3::new(6.9 * s, 0.1, -28.5),
            0.45,
            RUST_DARK,
        );
    }
    ice_knife(b);
    bow_ice(b);
    ice_collar(b);
    bow_bulwarks(b, burn);
}

/// An iron cutting blade proud of the stem, its crest crusted with ice.
fn ice_knife(b: &mut Build) {
    let mut pts = vec![
        Vec3::new(0., D + 3.6, -53.),
        Vec3::new(0., D + 0.2, -53.8),
        Vec3::new(0., 0., -42.9),
        Vec3::new(0., -1.5, -39.),
    ];
    for s in [-1., 1.] {
        pts.extend([
            Vec3::new(0.7 * s, D - 0.6, -44.5),
            Vec3::new(0.7 * s, D + 3.1, -50.),
            Vec3::new(0.7 * s, 0., -39.5),
            Vec3::new(0.7 * s, -1.5, -36.),
        ]);
    }
    convex(&mut b.body, &pts, |n| if n.y > 0.4 { SNOW } else { IRON });
}

/// Ice crusted along the bow's deck edge and icicles hanging off its overhang.
fn bow_ice(b: &mut Build) {
    for s in [-1., 1.] {
        let edge = [
            (0.4, -51.5),
            (2.0, -49.),
            (3.6, -46.),
            (4.8, -42.5),
            (5.9, -38.),
            (6.7, -33.),
        ];
        for (k, &(x, z)) in edge.iter().enumerate() {
            let at = Vec3::new(x * s, D - 0.3, z);
            lump(
                &mut b.body,
                at,
                1.3 + hash(k as u32 * 7 + 3) * 0.8,
                40 + k as u32 + (s as i32 + 1) as u32 * 20,
            );
            let len = 1.6 + hash(k as u32 * 13 + 5) * 2.2;
            icicle(&mut b.body, at + Vec3::new(0.3 * s, -0.3, 0.3), len, 0.35);
            icicle(
                &mut b.body,
                at + Vec3::new(0.5 * s, -0.3, 1.3),
                len * 0.6,
                0.25,
            );
        }
    }
}

/// A collar of broken pack ice heaped against the stem at the waterline.
fn ice_collar(b: &mut Build) {
    for (k, &(x, y, z, size)) in [
        (0., 0.4, -43.2, 2.6),
        (1.9, 0.3, -40.6, 2.4),
        (-1.9, 0.3, -40.6, 2.4),
        (3.6, 0.2, -37.4, 2.2),
        (-3.6, 0.2, -37.4, 2.2),
        (1.0, 1.9, -45.8, 1.8),
        (-1.0, 1.9, -45.8, 1.8),
        (5.2, 0.2, -33.8, 1.9),
        (-5.2, 0.2, -33.8, 1.9),
    ]
    .iter()
    .enumerate()
    {
        lump(
            &mut b.body,
            Vec3::new(x, y - size * 0.3, z),
            size,
            500 + k as u32 * 3,
        );
    }
}

/// Low armoured cheeks along the bow's edges, below the bow guns' barrels.
fn bow_bulwarks(b: &mut Build, burn: f32) {
    let wall = scorched(RUST_DARK, burn);
    for s in [-1., 1.] {
        let a = Vec3::new(3.5 * s, D, -45.5);
        let c = Vec3::new(7.0 * s, D, -29.);
        let out = Vec3::new(s, 0., -0.212).normalize();
        let rise = Vec3::Y * 0.8;
        let foot = [a, c, c - out * 0.6, a - out * 0.6];
        let pts: Vec<Vec3> = foot
            .iter()
            .flat_map(|&p| [p - Vec3::Y * 0.4, p + rise])
            .collect();
        convex(&mut b.body, &pts, |n| if n.y > 0.5 { SNOW } else { wall });
        stripes(
            &mut b.body,
            [a, c, c + rise * 0.88, a + rise * 0.88],
            out,
            10,
            0.5,
            HAZARD,
            HAZARD_DARK,
        );
    }
}

/// Rusted armour belt plates down both sides at the waterline.
fn belt(b: &mut Build, burn: f32) {
    let rust = scorched(RUST, burn * 0.5);
    for s in [-1., 1.] {
        for k in 0..7 {
            let z = -22.6 + k as f32 * 8.4;
            let mut pts = Vec::new();
            for (z, inset) in [(z - 3.9, 0.8), (z + 3.9, -0.8)] {
                let (x, xo) = (half_beam(z), half_beam(z + inset));
                for (x, y, z) in [
                    (x - 0.4, 0.6, z),
                    (x - 0.4, 2.0, z),
                    (xo + 0.5, 0.6, z + inset),
                    (xo + 0.5, 2.0, z + inset),
                ] {
                    pts.push(Vec3::new(x * s, y, z));
                }
            }
            let paint = if k % 2 == 0 {
                rust
            } else {
                scorched(RUST_DARK, burn)
            };
            convex(&mut b.body, &pts, |_| paint);
        }
    }
}

/// Her half-beam at `z`, along the straight-sided hull plan.
fn half_beam(z: f32) -> f32 {
    let pts = [
        (-28., 7.0),
        (-13.4, 10.2),
        (16.1, 10.4),
        (34.1, 7.94),
        (37.9, 5.3),
    ];
    for w in pts.windows(2) {
        let ((z0, x0), (z1, x1)) = (w[0], w[1]);
        if z <= z1 {
            return x0 + (x1 - x0) * ((z - z0) / (z1 - z0)).clamp(0., 1.);
        }
    }
    5.3
}

// ---------------------------------------------------------------------------------
// Frost vents.

/// A frost vent: a flared iron cowl out of her side, aimed down at the sea, with
/// glowing coil bands and a frost-lit mouth at `mouth`.
fn vent(b: &mut Build, mouth: Vec3, burn: f32) {
    let s = mouth.x.signum();
    let root = Vec3::new(mouth.x - s * 2.7, mouth.y + 1.2, mouth.z);
    let dir = (mouth - root).normalize();
    let neck = root.lerp(mouth, 0.65);
    let iron = scorched(IRON, burn);
    tube(&mut b.body, root - dir * 0.8, neck, 1.35, 1.35, iron);
    tube(&mut b.body, neck, mouth, 1.35, 1.75, scorched(PLATE, burn));
    // Housing over the cowl where it leaves the hull.
    let foot = Vec3::new(root.x - s * 0.3, 0.9, root.z);
    slab(&mut b.body, foot, Vec3::new(1.6, 3.0, 3.6), iron, iron);
    for t in [0.25, 0.5] {
        let at = root.lerp(mouth, t);
        tube(&mut b.glow, at, at + dir * 0.3, 1.45, 1.45, FROST);
    }
    disc(&mut b.glow, mouth + dir * 0.04, dir, 1.6, 10, FROST);
    disc(&mut b.glow, mouth + dir * 0.06, dir, 0.9, 8, SNOW);
    // Rime frozen round the lip.
    for k in 0..3 {
        let at = mouth + Vec3::new(-s * 0.15, 1.55, (k as f32 - 1.) * 0.95);
        icicle(&mut b.body, at, 0.8 + 0.5 * (k % 2) as f32, 0.2);
    }
}

// ---------------------------------------------------------------------------------
// The palace.

/// Three narrow pylons between the gun pairs carry the palace above the turrets.
fn pylons(b: &mut Build, stage: u8) {
    let dark = [0.25, 0.5, 0.75][usize::from(stage.min(2))];
    let wall = scorched(PLATE, burnt(stage) * 0.8);
    for (z0, z1) in [(-14.2, -10.8), (-3.2, 3.2), (10.8, 14.2)] {
        house(
            b,
            Vec3::new(-3.6, D, z0),
            Vec3::new(3.6, 10.6, z1),
            wall,
            SNOW,
            3,
            dark,
        );
        for s in [-1., 1.] {
            let x = 3.6 * s;
            let out = Vec3::X * s;
            stripes(
                &mut b.body,
                [
                    Vec3::new(x, D, z0),
                    Vec3::new(x, D, z1),
                    Vec3::new(x, D + 1.0, z1),
                    Vec3::new(x, D + 1.0, z0),
                ],
                out,
                6,
                0.5,
                HAZARD,
                HAZARD_DARK,
            );
        }
    }
}

/// The sound or battered palace: platform, two tiers, bridge, tower, crown and stacks.
fn palace(b: &mut Build, stage: u8) {
    let burn = burnt(stage);
    let dark = [0.2, 0.55][usize::from(stage.min(1))];
    let plate = scorched(PLATE, burn);
    let iron = scorched(IRON, burn);
    // Platform over the turrets.
    solid(
        &mut b.body,
        Vec3::new(-5.6, 10.6, -16.),
        Vec3::new(5.6, 11.6, 16.),
        iron,
        SNOW,
    );
    house(
        b,
        Vec3::new(-5., 11.6, -15.),
        Vec3::new(5., 15.6, 15.),
        plate,
        SNOW,
        2,
        dark,
    );
    if stage == 0 {
        house(
            b,
            Vec3::new(-3.8, 15.6, -10.),
            Vec3::new(3.8, 19.4, 9.),
            plate,
            SNOW,
            2,
            dark,
        );
    } else {
        battered_tier(b, plate, dark);
    }
    bridge(b, burn, stage);
    eaves(
        b,
        stage,
        &[
            (5.6, -16., 16., 10.6),
            (5., -15., 15., 15.6),
            (3.8, -10., 9., 19.4),
        ],
    );
    frost_band(b, 10.6);
    stacks(b, stage);
    tower(b, stage);
}

/// Tier 2 with a shell breach: its after end torn open and burning, fire on the
/// platform below.
fn battered_tier(b: &mut Build, plate: Color, dark: f32) {
    house(
        b,
        Vec3::new(-3.8, 15.6, -10.),
        Vec3::new(3.8, 19.4, 0.5),
        plate,
        SNOW,
        2,
        dark,
    );
    stump(
        &mut b.body,
        Vec3::new(-1.9, 15.6, 2.6),
        Vec3::new(3.8, 3.4, 4.2),
        611,
        plate,
    );
    stump(
        &mut b.body,
        Vec3::new(1.9, 15.6, 7.),
        Vec3::new(3.8, 2.2, 4.),
        633,
        plate,
    );
    flame(&mut b.glow, Vec3::new(-1.5, 16.8, 2.4), 4.2, 21);
    flame(&mut b.glow, Vec3::new(2.4, 16.2, 7.2), 3.4, 22);
    flame(&mut b.glow, Vec3::new(4.6, 11.6, 13.), 2.8, 23);
}

/// The bridge across the palace's forward end, its wings wide, its long window band
/// lit frost blue.
fn bridge(b: &mut Build, burn: f32, stage: u8) {
    let plate = scorched(PLATE_LIGHT, burn);
    block(
        &mut b.body,
        Vec3::new(-6.4, 15.6, -14.4),
        Vec3::new(6.4, 18.4, -11.),
        plate,
        SNOW,
    );
    let lit = if stage == 0 { 0.05 } else { 0.5 };
    windows(
        &mut b.glow,
        Vec3::new(-5.8, 16.5, -14.4),
        Vec3::X * 1.3,
        -Vec3::Z,
        10,
        1.0,
        1.1,
        lit,
        FROST,
    );
    for s in [-1., 1.] {
        windows(
            &mut b.glow,
            Vec3::new(6.4 * s, 16.5, -13.6),
            Vec3::Z * 1.2,
            Vec3::X * s,
            2,
            0.9,
            1.1,
            lit,
            FROST,
        );
        lamp(&mut b.glow, Vec3::new(6.4 * s, 18.8, -12.6), 0.7, LAMP);
    }
}

/// Ice crusts along the palace's roof edges, icicles hanging from every eave.
/// `levels` are (half beam, fore, aft, eave height).
fn eaves(b: &mut Build, stage: u8, levels: &[(f32, f32, f32, f32)]) {
    let keep = [1.0, 0.65, 0.3][usize::from(stage.min(2))];
    let mut seed = 300;
    for &(x, z0, z1, y) in levels {
        let n = ((z1 - z0) / 2.6) as usize;
        for k in 0..=n {
            let z = z0 + (z1 - z0) * k as f32 / n as f32;
            for s in [-1., 1.] {
                seed += 1;
                if hash(seed) > keep {
                    continue;
                }
                let at = Vec3::new(x * s, y, z);
                icicle(
                    &mut b.body,
                    at + Vec3::new(0.15 * s, 0., 0.),
                    1.2 + hash(seed * 3) * 2.4,
                    0.3,
                );
                if y > 11. {
                    lump(
                        &mut b.body,
                        at + Vec3::new(-0.2 * s, 0.05, 0.),
                        1.0 + hash(seed * 5) * 0.7,
                        seed,
                    );
                }
            }
        }
    }
}

/// Two funnels aft of the tower, breathing frost instead of smoke.
fn stacks(b: &mut Build, stage: u8) {
    let burn = burnt(stage);
    for s in [-1., 1.] {
        let foot = Vec3::new(1.9 * s, 19.4, 5.5);
        let broken = stage >= 1 && s > 0.;
        let h = if broken { 5.5 } else { 10. };
        stack(&mut b.body, foot, h, 1.3, scorched(HULL, burn), CRIMSON);
        let top = foot + Vec3::Y * h;
        if broken {
            flame(&mut b.glow, top, 2.6, 7);
        } else {
            disc(&mut b.glow, top + Vec3::Y * 0.04, Vec3::Y, 1.05, 10, FROST);
            icicle(&mut b.body, top + Vec3::new(1.3 * s, -0.4, 0.), 2.2, 0.28);
            icicle(&mut b.body, top + Vec3::new(0., -0.4, -1.3), 1.6, 0.24);
        }
    }
}

/// An octagonal tower crowned with a ring of ice spikes round a frost crystal.
fn tower(b: &mut Build, stage: u8) {
    let burn = burnt(stage);
    let foot = Vec3::new(0., 19.4, -3.);
    tier(
        &mut b.body,
        foot,
        Vec3::new(5.8, 8., 5.8),
        0.72,
        scorched(PLATE, burn),
        SNOW,
    );
    windows(
        &mut b.glow,
        foot + Vec3::new(-1.6, 4.6, -2.95),
        Vec3::X * 1.1,
        -Vec3::Z,
        4,
        0.6,
        1.4,
        if stage == 0 { 0.1 } else { 0.6 },
        FROST,
    );
    let crown = foot + Vec3::Y * 8.;
    for k in 0..8 {
        if stage >= 1 && (k == 1 || k == 4 || k == 6) {
            continue;
        }
        let a = k as f32 * std::f32::consts::TAU / 8.;
        let dir = Vec3::new(a.cos(), 0., a.sin());
        let base = crown + dir * 1.9;
        let len = if k % 2 == 0 { 7.5 } else { 4.8 };
        let tip = base + Vec3::Y * len + dir * len * 0.3;
        spike(&mut b.body, base, tip, 0.75, ICE);
    }
    let lean = if stage == 0 {
        Vec3::ZERO
    } else {
        Vec3::new(2.4, -1.8, 0.8)
    };
    crystal(&mut b.glow, crown, crown + Vec3::Y * 11. + lean, 1.5, FROST);
    lamp(&mut b.glow, crown + Vec3::Y * 11.6 + lean, 1.0, SNOW);
}

/// A frost-lit band round the platform's edge, the palace's sign at range.
fn frost_band(b: &mut Build, y: f32) {
    let (x, z) = (5.6, 16.);
    let (y0, y1) = (y + 0.25, y + 0.75);
    for (a, c, out) in [
        (Vec3::new(-x, 0., -z), Vec3::new(x, 0., -z), -Vec3::Z),
        (Vec3::new(x, 0., z), Vec3::new(-x, 0., z), Vec3::Z),
        (Vec3::new(x, 0., -z), Vec3::new(x, 0., z), Vec3::X),
        (Vec3::new(-x, 0., z), Vec3::new(-x, 0., -z), -Vec3::X),
    ] {
        let l = out * 0.05;
        let (p, q) = (a + l, c + l);
        let quad = [
            p + Vec3::Y * y0,
            q + Vec3::Y * y0,
            q + Vec3::Y * y1,
            p + Vec3::Y * y1,
        ];
        if (quad[1] - quad[0]).cross(quad[3] - quad[0]).dot(out) > 0. {
            b.glow.quad(quad, FROST);
        } else {
            b.glow.quad([quad[1], quad[0], quad[3], quad[2]], FROST);
        }
    }
}

/// The wrecked palace: the platform and first tier hold, everything above is broken
/// to burning stumps, the crown fallen.
fn palace_wreck(b: &mut Build) {
    let burn = burnt(2);
    let iron = scorched(IRON, burn);
    solid(
        &mut b.body,
        Vec3::new(-5.6, 10.6, -16.),
        Vec3::new(5.6, 11.6, 16.),
        iron,
        scorched(SNOW, 0.5),
    );
    house(
        b,
        Vec3::new(-5., 11.6, -15.),
        Vec3::new(5., 14.2, 15.),
        scorched(PLATE, burn),
        scorched(SNOW, 0.5),
        1,
        0.8,
    );
    eaves(b, 2, &[(5.6, -16., 16., 10.6), (5., -15., 15., 14.2)]);
    frost_band(b, 10.6);
    let plate = scorched(PLATE, burn);
    for (i, &(x, z, w, l, h)) in [
        (0., -12.5, 11., 3.4, 2.6),
        (-1.5, -3., 4.5, 5., 4.4),
        (1.8, 5.5, 3., 3., 3.2),
        (-2., 6.5, 2.6, 2.6, 1.6),
        (1.2, 10.5, 4., 3., 1.8),
    ]
    .iter()
    .enumerate()
    {
        stump(
            &mut b.body,
            Vec3::new(x, 14.2, z),
            Vec3::new(w, h, l),
            900 + i as u32 * 17,
            plate,
        );
        flame(
            &mut b.glow,
            Vec3::new(x, 14.2 + h * 0.4, z),
            3.6 + h * 0.6,
            50 + i as u32,
        );
    }
    // The crown's spikes lie broken on the roof.
    for (k, &(x, z)) in [(-3.5, -8.), (3.2, -1.5), (-2.8, 12.)].iter().enumerate() {
        let at = Vec3::new(x, 14.3, z);
        spike(
            &mut b.body,
            at,
            at + Vec3::new(1.5, 0.8, 3.0 * if k % 2 == 0 { 1. } else { -1. }),
            0.6,
            ICE,
        );
    }
    crystal(
        &mut b.glow,
        Vec3::new(2.6, 14.2, -9.),
        Vec3::new(4.2, 15.8, -14.),
        1.0,
        FROST,
    );
}

// ---------------------------------------------------------------------------------
// Fore and aft.

/// A frosted lattice foremast between the bow gun and the forward pair.
fn foremast(b: &mut Build, stage: u8) {
    let foot = Vec3::new(0., D, -24.5);
    let (top, lean) = match stage {
        0 => (foot + Vec3::Y * 17., Vec3::ZERO),
        1 => (foot + Vec3::new(2.5, 15., -1.5), Vec3::new(2.5, 0., -1.5)),
        _ => (foot + Vec3::new(0.8, 6., 0.), Vec3::ZERO),
    };
    let iron = scorched(IRON, burnt(stage));
    lattice(&mut b.body, foot, top, 1.2, iron);
    if stage == 2 {
        flame(&mut b.glow, top, 2.0, 77);
        return;
    }
    let yard = foot + Vec3::Y * 12. + lean * 0.8;
    strut(
        &mut b.body,
        yard - Vec3::X * 4.,
        yard + Vec3::X * 4.,
        0.35,
        iron,
    );
    for s in [-1., 1.] {
        icicle(&mut b.body, yard + Vec3::X * 3.6 * s, 2.0, 0.22);
        lamp(&mut b.glow, yard + Vec3::new(4. * s, 0.3, 0.), 0.6, LAMP);
    }
    lump(&mut b.body, top, 1.2, 81);
    lamp(&mut b.glow, top + Vec3::Y * 0.9, 0.9, LAMP);
}

/// A low frost-engine house on the quarterdeck, clear of the stern gun's barrels.
fn stern_works(b: &mut Build, burn: f32) {
    let wall = scorched(HULL, burn);
    block(
        &mut b.body,
        Vec3::new(-4., D, 33.),
        Vec3::new(4., D + 1.5, 36.8),
        wall,
        SNOW,
    );
    stripes(
        &mut b.body,
        [
            Vec3::new(-4., D, 33.),
            Vec3::new(4., D, 33.),
            Vec3::new(4., D + 1.3, 33.),
            Vec3::new(-4., D + 1.3, 33.),
        ],
        -Vec3::Z,
        12,
        0.5,
        HAZARD,
        HAZARD_DARK,
    );
    for s in [-1., 1.] {
        let at = Vec3::new(2.4 * s, D + 1.5, 36.8);
        disc(&mut b.glow, at + Vec3::Z * 0.05, Vec3::Z, 0.6, 8, FROST);
        icicle(&mut b.body, Vec3::new(4. * s, D + 1.5, 35.), 1.2, 0.25);
    }
    for (k, &(x, z)) in [(-6.6, 34.), (6.4, 33.2), (0., 37.4)].iter().enumerate() {
        lump(&mut b.body, Vec3::new(x, D, z), 1.4, 120 + k as u32);
    }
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

/// An icicle hanging `len` down from `top`, `r` thick at its root.
fn icicle(m: &mut Facets, top: Vec3, len: f32, r: f32) {
    spike(m, top, top - Vec3::Y * len, r, ICE);
}

/// An irregular faceted crust of ice about `size` across, sitting on `at`.
fn lump(m: &mut Facets, at: Vec3, size: f32, seed: u32) {
    let mut pts = Vec::new();
    for k in 0..9u32 {
        let a = k as f32 * 2.399 + hash(seed * 31 + k) * 0.6;
        let r = size * (0.35 + 0.25 * hash(seed * 17 + k));
        let y = size * (0.55 * hash(seed * 7 + k * 3) - 0.1);
        pts.push(at + Vec3::new(a.cos() * r, y.max(-0.15), a.sin() * r));
    }
    pts.push(at + Vec3::Y * size * 0.6);
    convex(m, &pts, |n| {
        if n.y > 0.55 {
            SNOW
        } else if n.y > 0. {
            ICE
        } else {
            ICE_DEEP
        }
    });
}

/// A glowing elongated crystal from `a` to `b`, `r` across its waist.
fn crystal(glow: &mut Facets, a: Vec3, b: Vec3, r: f32, color: Color) {
    let d = (b - a).normalize();
    let u = d.any_orthonormal_vector() * r;
    let v = d.cross(u);
    let waist = a.lerp(b, 0.3);
    convex(
        glow,
        &[a, b, waist + u, waist + v, waist - u, waist - v],
        |_| color,
    );
}

/// A tongue of fire standing on `at`, `h` tall.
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

/// A broken stump of upper works: a block whose top is torn off at uneven heights.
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
