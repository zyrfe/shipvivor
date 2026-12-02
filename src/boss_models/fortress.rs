//! The Fjord Fortress: an anchored armoured fortress-ship, slab-sided and casemated,
//! held in the fjord by four great chains. A stepped keep rises amidships under red
//! warning lamps, and at her phase gates she raises gun batteries from the water.
use super::kit::*;

pub const FRAME: &Frame = &REGENT;

/// The battery's muzzle, the middle of its two barrels' mouths, in its own space.
pub const BATTERY_MUZZLE: Vec3 = Vec3::new(0., 8.6, -16.4);

/// The hull plan: a blunt armoured bow, slab sides and a squared stern.
const PLAN: [(f32, f32); 14] = [
    (-7., -89.),
    (7., -89.),
    (15.5, -74.),
    (18.5, -52.),
    (18.6, 0.),
    (18.5, 52.),
    (16.5, 70.),
    (11., 79.),
    (-11., 79.),
    (-16.5, 70.),
    (-18.5, 52.),
    (-18.6, 0.),
    (-18.5, -52.),
    (-15.5, -74.),
];

/// Hawses: where each chain leaves her, and where it runs into the water.
const CHAINS: [(Vec3, Vec3); 4] = [
    (Vec3::new(-10., 4.3, -83.8), Vec3::new(-29., -1., -110.)),
    (Vec3::new(10., 4.3, -83.8), Vec3::new(29., -1., -110.)),
    (Vec3::new(-14., 4.3, 74.), Vec3::new(-35., -1., 96.)),
    (Vec3::new(14., 4.3, 74.), Vec3::new(35., -1., 96.)),
];

pub fn build(b: &mut Build, stage: u8) {
    fortress_hull(b, stage);
    casemates(b, stage);
    for (k, &(a, c)) in CHAINS.iter().enumerate() {
        hawse(b, stage, a, c);
        // Wrecked, her starboard bow chain has parted and hangs from the hawse.
        let end = if stage >= 2 && k == 1 {
            a.lerp(c, 0.3) - Vec3::Y * 4.5
        } else {
            c
        };
        chain(&mut b.body, a, end, paint(RUST_DARK, stage), SAG);
        if end == c {
            buoy(b, stage, a.lerp(c, waterline(a, c)));
        }
    }
    bastions(b, stage);
    citadel(b, stage);
    keep(b, stage);
    funnels(b, stage);
}

// ---------------------------------------------------------------------------------
// Paint and damage.

fn paint(c: Color, stage: u8) -> Color {
    scorched(c, burnt(stage))
}

/// Hull paint scorches less than the upper works.
fn hull_paint(c: Color, stage: u8) -> Color {
    scorched(c, burnt(stage) * 0.6)
}

/// How many windows are dark at `stage`.
fn dark(stage: u8) -> f32 {
    [0.2, 0.55, 0.85][usize::from(stage.min(2))]
}

/// A quad on a flat wall, wound to face `out` whichever way its corners run.
fn face(m: &mut Facets, [a, b, c, d]: [Vec3; 4], out: Vec3, color: Color) {
    if (b - a).cross(d - a).dot(out) >= 0. {
        m.quad([a, b, c, d], color);
    } else {
        m.quad([b, a, d, c], color);
    }
}

/// A fire burning on a break: flame tongues of furnace glow round a yellow core.
fn fire(glow: &mut Facets, at: Vec3, size: f32) {
    for k in 0..3 {
        let a = k as f32 * 2.1 + at.x;
        let off = Vec3::new(a.cos(), 0., a.sin()) * size * 0.35;
        let base = [Vec3::X, Vec3::Z, -Vec3::X, -Vec3::Z].map(|d| at + off + d * size * 0.32);
        prism(
            glow,
            &base,
            Vec3::Y * size * (1.1 + 0.4 * hash(k + at.z.abs() as u32)),
            0.,
            FURNACE,
            FURNACE,
        );
    }
    let core = [Vec3::X, Vec3::Z, -Vec3::X, -Vec3::Z].map(|d| at + d * size * 0.22);
    prism(glow, &core, Vec3::Y * size * 0.8, 0., WINDOW, WINDOW);
}

/// Jagged black spikes standing on a broken top, `w` by `d` round `at`.
fn wreckage(m: &mut Facets, at: Vec3, w: f32, d: f32, seed: u32) {
    for k in 0..6 {
        let x = at.x + (hash(seed + k) - 0.5) * w;
        let z = at.z + (hash(seed + 40 + k) - 0.5) * d;
        let h = 1.5 + 3. * hash(seed + 80 + k);
        let s = 0.8 + 0.8 * hash(seed + 120 + k);
        let base = [
            Vec3::new(-s, 0., -s),
            Vec3::new(s, 0., -s),
            Vec3::new(0., 0., s),
        ]
        .map(|p| Vec3::new(x, at.y, z) + p);
        prism(m, &base, Vec3::new(0.3, h, 0.2), 0.1, SOOT, SOOT);
    }
}

/// A glowing patch on a roof at `y`: the furnace light of a fire below a hole.
fn glow_patch(glow: &mut Facets, c: Vec3, w: f32, d: f32) {
    let y = c.y + 0.05;
    face(
        glow,
        [
            Vec3::new(c.x - w, y, c.z - d),
            Vec3::new(c.x + w, y, c.z - d),
            Vec3::new(c.x + w * 0.7, y, c.z + d),
            Vec3::new(c.x - w * 0.8, y, c.z + d * 0.8),
        ],
        Vec3::Y,
        FURNACE,
    );
}

// ---------------------------------------------------------------------------------
// Hull and walls.

/// Her slab-sided hull, a sloped armour plinth at the waterline and a red warning
/// band under her deck edge.
fn fortress_hull(b: &mut Build, stage: u8) {
    let d = FRAME.deck;
    let hp = HullPaint {
        bottom: ANTIFOUL,
        boot: BOOT,
        sides: hull_paint(HULL, stage),
        deck: hull_paint(DECK, stage),
    };
    hull(&mut b.body, &PLAN, 4., d, 1., &hp);
    // The sloped armour plinth at her waterline.
    let plinth: Vec<Vec3> = PLAN
        .iter()
        .map(|&(x, z)| Vec3::new(x * 1.08, 0., z * 1.03))
        .collect();
    prism(
        &mut b.body,
        &plinth,
        Vec3::Y * 2.2,
        0.97,
        hull_paint(PLATE, stage),
        hull_paint(IRON, stage),
    );
    // Hazard chevrons across her blunt bow and her stern.
    let (y0, y1) = (2.6, d - 0.5);
    stripes(
        &mut b.body,
        [
            Vec3::new(-6.4, y0, -89.04),
            Vec3::new(6.4, y0, -89.04),
            Vec3::new(6.4, y1, -89.04),
            Vec3::new(-6.4, y1, -89.04),
        ],
        -Vec3::Z,
        8,
        0.6,
        HAZARD,
        HAZARD_DARK,
    );
    stripes(
        &mut b.body,
        [
            Vec3::new(10.4, y0, 79.04),
            Vec3::new(-10.4, y0, 79.04),
            Vec3::new(-10.4, y1, 79.04),
            Vec3::new(10.4, y1, 79.04),
        ],
        Vec3::Z,
        12,
        0.6,
        HAZARD,
        HAZARD_DARK,
    );
    warning_band(b, stage);
}

/// A broken line of red warning light along each side under the deck edge.
fn warning_band(b: &mut Build, stage: u8) {
    for s in [-1., 1.] {
        for k in 0..12 {
            if stage >= 1 && hash(k * 5 + 17 + stage as u32) < 0.25 * stage as f32 {
                continue;
            }
            let z0 = -50. + k as f32 * 8.6;
            let x = s * 18.62;
            face(
                &mut b.glow,
                [
                    Vec3::new(x, 4.9, z0),
                    Vec3::new(x, 4.9, z0 + 6.),
                    Vec3::new(x, 5.2, z0 + 6.),
                    Vec3::new(x, 5.2, z0),
                ],
                Vec3::X * s,
                LAMP,
            );
        }
    }
}

/// Casemates along both walls: armoured frames with dark embrasures and short guns,
/// in the gaps between her secondary mounts.
fn casemates(b: &mut Build, stage: u8) {
    for s in [-1., 1.] {
        for k in -5i32..=5 {
            let z = k as f32 * 8.82;
            let x: f32 = s * 18.6;
            let frame = paint(PLATE, stage);
            block(
                &mut b.body,
                Vec3::new(x.min(x + s * 1.3), 1.9, z - 2.6),
                Vec3::new(x.max(x + s * 1.3), 5., z + 2.6),
                frame,
                frame,
            );
            let fx = x + s * 1.32;
            face(
                &mut b.body,
                [
                    Vec3::new(fx, 2.5, z - 1.6),
                    Vec3::new(fx, 2.5, z + 1.6),
                    Vec3::new(fx, 4.2, z + 1.6),
                    Vec3::new(fx, 4.2, z - 1.6),
                ],
                Vec3::X * s,
                SOOT,
            );
            let gun = Vec3::new(fx, 3.3, z);
            if stage >= 2 && k % 3 == 0 {
                fire(&mut b.glow, gun + Vec3::new(s * 0.4, -0.5, 0.), 1.2);
                continue;
            }
            tube(
                &mut b.body,
                gun - Vec3::X * s * 0.2,
                gun + Vec3::X * s * 3.6,
                0.5,
                0.42,
                paint(IRON, stage),
            );
            if hash((k + 9) as u32 * 31 + (s + 1.) as u32) > dark(stage) {
                face(
                    &mut b.glow,
                    [
                        Vec3::new(fx + s * 0.01, 4.35, z - 1.4),
                        Vec3::new(fx + s * 0.01, 4.35, z + 1.4),
                        Vec3::new(fx + s * 0.01, 4.7, z + 1.4),
                        Vec3::new(fx + s * 0.01, 4.7, z - 1.4),
                    ],
                    Vec3::X * s,
                    LAMP,
                );
            }
        }
    }
}

/// A hawse casting where a chain leaves her, aimed down the chain.
fn hawse(b: &mut Build, stage: u8, at: Vec3, toward: Vec3) {
    let d = (toward - at).normalize();
    let flat = Vec3::new(d.x, 0., d.z).normalize();
    drum(
        &mut b.body,
        at - flat * 1.6,
        at + d * 0.9,
        2.,
        paint(IRON, stage),
    );
    drum(
        &mut b.body,
        at + d * 0.9,
        at + d * 1.3,
        2.4,
        paint(PLATE, stage),
    );
    lamp(&mut b.glow, at + Vec3::Y * 2.8 - flat * 0.6, 1.2, LAMP);
}

/// A heavy chain of alternating links from `a` sagging toward `c`.
fn chain(m: &mut Facets, a: Vec3, c: Vec3, color: Color, sag: f32) {
    let len = (c - a).length();
    let link = 3.6;
    let n = (len / (link * 0.78)).ceil() as usize;
    let at = |t: f32| a.lerp(c, t) - Vec3::Y * sag * 4. * t * (1. - t);
    for k in 0..n {
        let (t0, t1) = (k as f32 / n as f32, (k + 1) as f32 / n as f32);
        let (p, q) = (at(t0), at(t1));
        let dir = (q - p).normalize();
        let mid = (p + q) * 0.5;
        let side = dir.cross(Vec3::Y).normalize();
        let w = if k % 2 == 0 {
            side
        } else {
            dir.cross(side).normalize()
        } * 1.1;
        let h = dir * link * 0.5;
        let (p0, p1, p2, p3) = (mid - h - w, mid + h - w, mid + h + w, mid - h + w);
        let bar = 0.75;
        strut(m, p0, p1, bar, color);
        strut(m, p3, p2, bar, color);
        strut(m, p0 - dir * 0.3, p3 - dir * 0.3, bar, color);
        strut(m, p1 + dir * 0.3, p2 + dir * 0.3, bar, color);
    }
}

/// How far each chain sags below the straight line from hawse to water.
const SAG: f32 = 0.5;

/// How far along a chain from `a` to `c` it meets the water.
fn waterline(a: Vec3, c: Vec3) -> f32 {
    // a.y + (c.y - a.y) t - 4 SAG t (1 - t) = 0, the root between 0 and 1.
    let (qa, qb, qc) = (4. * SAG, c.y - a.y - 4. * SAG, a.y);
    let disc = (qb * qb - 4. * qa * qc).max(0.);
    ((-qb - disc.sqrt()) / (2. * qa)).clamp(0., 1.)
}

/// A hazard-banded buoy riding where a chain runs into the water, a red lamp atop.
fn buoy(b: &mut Build, stage: u8, at: Vec3) {
    let at = Vec3::new(at.x, 0., at.z);
    drum(
        &mut b.body,
        at - Vec3::Y * 0.8,
        at + Vec3::Y * 1.2,
        2.4,
        paint(HULL, stage),
    );
    drum(
        &mut b.body,
        at + Vec3::Y * 1.2,
        at + Vec3::Y * 2.2,
        2.5,
        scorched(HAZARD, burnt(stage) * 0.6),
    );
    tube(
        &mut b.body,
        at + Vec3::Y * 2.2,
        at + Vec3::Y * 3.6,
        1.6,
        0.8,
        paint(IRON, stage),
    );
    lamp(&mut b.glow, at + Vec3::Y * 4.2, 1.4, LAMP);
}

// ---------------------------------------------------------------------------------
// The keep.

/// Low armoured bastions on her centreline fore and aft, below the turret tops.
fn bastions(b: &mut Build, stage: u8) {
    let d = FRAME.deck;
    // The fore bastion between the bow turret and the forward wing turrets.
    house(
        b,
        Vec3::new(-5.6, d, -56.),
        Vec3::new(5.6, d + 8.5, -45.),
        paint(PLATE, stage),
        paint(DECK, stage),
        2,
        dark(stage),
    );
    house(
        b,
        Vec3::new(-4., d + 8.5, -54.),
        Vec3::new(4., d + 13., -47.),
        paint(HULL, stage),
        paint(IRON, stage),
        1,
        dark(stage),
    );
    red_slits(b, Vec3::new(0., d + 10.8, -54.05), 3, stage);
    // The long spine joining the bastions to the citadel.
    block(
        &mut b.body,
        Vec3::new(-5.2, d, -45.),
        Vec3::new(5.2, d + 6., 44.),
        paint(HULL, stage),
        paint(DECK, stage),
    );
    // The aft bastion between the after wing turrets and the stern turret.
    house(
        b,
        Vec3::new(-5., d, 42.),
        Vec3::new(5., d + 9., 58.),
        paint(PLATE, stage),
        paint(DECK, stage),
        2,
        dark(stage),
    );
    stripes(
        &mut b.body,
        [
            Vec3::new(-5.1, d + 0.3, -56.05),
            Vec3::new(5.1, d + 0.3, -56.05),
            Vec3::new(5.1, d + 2.2, -56.05),
            Vec3::new(-5.1, d + 2.2, -56.05),
        ],
        -Vec3::Z,
        8,
        0.6,
        HAZARD,
        HAZARD_DARK,
    );
    for (x, z) in [(-5.6, -56.), (5.6, -56.), (-5., 58.), (5., 58.)] {
        lamp(&mut b.glow, Vec3::new(x, d + 9.6, z), 1.1, LAMP);
    }
    if stage < 2 {
        lattice(
            &mut b.body,
            Vec3::new(0., d + 9., 52.),
            Vec3::new(0., d + 24., 52.),
            2.,
            paint(IRON, stage),
        );
        lamp(&mut b.glow, Vec3::new(0., d + 24.8, 52.), 1.2, LAMP);
    } else {
        fire(&mut b.glow, Vec3::new(0., d + 9., 50.), 3.);
    }
}

/// A row of red slit windows facing forward, centred on `c`.
fn red_slits(b: &mut Build, c: Vec3, n: usize, stage: u8) {
    let step = 2.2;
    let start = c - Vec3::X * step * (n as f32 - 1.) * 0.5;
    let dark = [0., 0.35, 0.7][usize::from(stage.min(2))];
    windows(
        &mut b.glow,
        start,
        Vec3::X * step,
        -Vec3::Z,
        n,
        1.6,
        0.5,
        dark,
        LAMP,
    );
}

/// The citadel: a broad armoured block riding high over the wing turrets on a narrow
/// stem, its walls sloped like a bastion, with round corner towers ringed in red.
fn citadel(b: &mut Build, stage: u8) {
    let d = FRAME.deck;
    let (y0, y1) = (15., 24.5);
    // Its stem stands on the spine between the wing turrets.
    block(
        &mut b.body,
        Vec3::new(-6.6, d + 6., -30.),
        Vec3::new(6.6, y0, 22.),
        paint(HULL, stage),
        paint(DECK, stage),
    );
    for s in [-1., 1.] {
        windows(
            &mut b.glow,
            Vec3::new(s * 6.62, 12.6, -27.),
            Vec3::Z * 4.,
            Vec3::X * s,
            13,
            2.,
            0.5,
            dark(stage) * 0.6,
            LAMP,
        );
    }
    solid(
        &mut b.body,
        Vec3::new(-12., y0, -30.),
        Vec3::new(12., y0 + 1.2, 22.),
        paint(HULL, stage),
        paint(DECK, stage),
    );
    let foot = [
        Vec3::new(-12., y0 + 1.2, -30.),
        Vec3::new(12., y0 + 1.2, -30.),
        Vec3::new(12., y0 + 1.2, 22.),
        Vec3::new(-12., y0 + 1.2, 22.),
    ];
    prism(
        &mut b.body,
        &foot,
        Vec3::Y * 4.6,
        0.9,
        paint(PLATE, stage),
        paint(DECK, stage),
    );
    house(
        b,
        Vec3::new(-10.2, y0 + 5.8, -26.),
        Vec3::new(10.2, y1, 18.),
        paint(PLATE, stage),
        paint(IRON, stage),
        1,
        dark(stage),
    );
    red_slits(b, Vec3::new(0., y0 + 4.4, -28.3), 8, stage);
    stripes(
        &mut b.body,
        [
            Vec3::new(-11.6, y0 + 0.15, -30.04),
            Vec3::new(11.6, y0 + 0.15, -30.04),
            Vec3::new(11.6, y0 + 1.05, -30.04),
            Vec3::new(-11.6, y0 + 1.05, -30.04),
        ],
        -Vec3::Z,
        16,
        0.6,
        HAZARD,
        HAZARD_DARK,
    );
    for (k, (x, z)) in [(-11., -29.), (11., -29.), (-11., 21.), (11., 21.)]
        .iter()
        .enumerate()
    {
        corner_tower(b, stage, Vec3::new(*x, y0 + 1.2, *z), k);
    }
    if stage >= 1 {
        glow_patch(&mut b.glow, Vec3::new(-6., y1, 10.), 3.5, 3.);
        fire(&mut b.glow, Vec3::new(-6., y1, 10.), 3.5);
        wreckage(&mut b.body, Vec3::new(-6., y1, 10.), 7., 6., 3);
    }
    if stage >= 2 {
        glow_patch(&mut b.glow, Vec3::new(6., y1, -20.), 3., 4.);
        fire(&mut b.glow, Vec3::new(6., y1, -20.), 4.);
        fire(&mut b.glow, Vec3::new(-8., y0 + 5.8, -24.), 3.);
        wreckage(&mut b.body, Vec3::new(6., y1, -20.), 6., 7., 11);
    }
}

/// A round corner tower with a conical iron cap, a ring of red light under its brim
/// and a lamp on its peak. Battered, one is shot off; wrecked, all are stumps.
fn corner_tower(b: &mut Build, stage: u8, foot: Vec3, k: usize) {
    let broken = stage >= 2 || (stage == 1 && k == 1);
    let h = if broken { 5. } else { 12.5 };
    let top = foot + Vec3::Y * h;
    tube(&mut b.body, foot, top, 2.9, 2.6, paint(PLATE, stage));
    if broken {
        wreckage(&mut b.body, top, 3.5, 3.5, 90 + k as u32);
        fire(&mut b.glow, top, 2.6);
        return;
    }
    tube(
        &mut b.glow,
        top - Vec3::Y * 1.6,
        top - Vec3::Y * 1.0,
        2.68,
        2.66,
        LAMP,
    );
    tube(
        &mut b.body,
        top,
        top + Vec3::Y * 0.6,
        3.2,
        3.2,
        paint(HULL, stage),
    );
    tube(
        &mut b.body,
        top + Vec3::Y * 0.6,
        top + Vec3::Y * 4.2,
        3.2,
        0.2,
        paint(IRON, stage),
    );
    lamp(&mut b.glow, top + Vec3::Y * 4.8, 1.3, LAMP);
}

/// The keep tower on the citadel: storeys, a fire-control top with rangefinder arms,
/// and a lattice mast with red lamps. Battered, the mast is down; wrecked, the tower
/// is a burning stump.
fn keep(b: &mut Build, stage: u8) {
    let y0 = 24.5;
    if stage >= 2 {
        house(
            b,
            Vec3::new(-6., y0, -20.),
            Vec3::new(6., y0 + 5., 2.),
            paint(PLATE, stage),
            paint(SOOT, stage),
            1,
            dark(stage),
        );
        wreckage(&mut b.body, Vec3::new(0., y0 + 5., -9.), 10., 18., 21);
        glow_patch(&mut b.glow, Vec3::new(0., y0 + 5., -9.), 3.5, 5.);
        fire(&mut b.glow, Vec3::new(-1.5, y0 + 5., -12.), 5.);
        fire(&mut b.glow, Vec3::new(2.5, y0 + 5., -4.), 4.);
        return;
    }
    block(
        &mut b.body,
        Vec3::new(-6., y0, -20.),
        Vec3::new(6., y0 + 9., 2.),
        paint(HULL, stage),
        paint(IRON, stage),
    );
    red_slits(b, Vec3::new(0., y0 + 6.5, -20.05), 4, stage);
    for s in [-1., 1.] {
        windows(
            &mut b.glow,
            Vec3::new(s * 6.02, y0 + 3., -17.),
            Vec3::Z * 3.6,
            Vec3::X * s,
            6,
            1.4,
            0.9,
            dark(stage),
            WINDOW,
        );
    }
    house(
        b,
        Vec3::new(-4.5, y0 + 9., -17.),
        Vec3::new(4.5, y0 + 15., -2.),
        paint(PLATE, stage),
        paint(IRON, stage),
        2,
        dark(stage),
    );
    let top = Vec3::new(0., y0 + 15., -10.);
    tier(
        &mut b.body,
        top,
        Vec3::new(10., 4.5, 9.),
        0.8,
        paint(HULL, stage),
        paint(IRON, stage),
    );
    red_slits(b, top + Vec3::new(0., 1.8, -4.4), 3, stage);
    // Rangefinder arms across the top.
    strut(
        &mut b.body,
        top + Vec3::new(-9., 3.2, 1.),
        top + Vec3::new(9., 3.2, 1.),
        0.9,
        paint(IRON, stage),
    );
    for s in [-1., 1.] {
        drum(
            &mut b.body,
            top + Vec3::new(s * 9., 3.2, 1.6),
            top + Vec3::new(s * 9., 3.2, 0.2),
            0.9,
            paint(PLATE, stage),
        );
        lamp(&mut b.glow, top + Vec3::new(s * 9., 4.6, 1.), 1., LAMP);
    }
    if stage == 0 {
        let foot = top + Vec3::Y * 4.5;
        lattice(
            &mut b.body,
            foot,
            foot + Vec3::Y * 16.,
            2.2,
            paint(IRON, stage),
        );
        strut(
            &mut b.body,
            foot + Vec3::new(-5., 12., 0.),
            foot + Vec3::new(5., 12., 0.),
            0.4,
            paint(IRON, stage),
        );
        lamp(&mut b.glow, foot + Vec3::Y * 16.9, 1.6, LAMP);
        lamp(&mut b.glow, foot + Vec3::new(-5., 12.6, 0.), 1., LAMP);
        lamp(&mut b.glow, foot + Vec3::new(5., 12.6, 0.), 1., LAMP);
    } else {
        // The mast lies toppled across the citadel roof.
        let foot = top + Vec3::Y * 4.5;
        lattice(
            &mut b.body,
            foot,
            foot + Vec3::new(3., -2., 14.),
            2.2,
            paint(IRON, stage),
        );
        fire(&mut b.glow, foot, 2.5);
    }
}

/// Two broad funnels on the citadel's after roof.
fn funnels(b: &mut Build, stage: u8) {
    let y0 = 24.5;
    for (k, z) in [8., 16.].iter().enumerate() {
        let h = match stage {
            0 => 15.,
            1 if k == 1 => 6.,
            1 => 15.,
            _ => 4.,
        };
        stack(
            &mut b.body,
            Vec3::new(0., y0, *z),
            h,
            3.,
            paint(HULL, stage),
            CRIMSON,
        );
        if stage >= 1 && h < 10. {
            wreckage(
                &mut b.body,
                Vec3::new(0., y0 + h, *z),
                4.,
                4.,
                41 + k as u32,
            );
            fire(&mut b.glow, Vec3::new(0., y0 + h, *z), 3.);
        } else {
            lamp(&mut b.glow, Vec3::new(2.9, y0 + h + 0.4, *z), 0.8, LAMP);
        }
    }
}

// ---------------------------------------------------------------------------------
// The battery.

/// One of the batteries she raises at her phase gates: a heavy gun casemate on its
/// own armoured caisson in the water, origin at its waterline centre, guns toward -z.
pub fn battery(b: &mut Build, stage: u8) {
    caisson(b, stage);
    casemate(b, stage);
    battery_guns(b, stage);
    for s in [-1., 1.] {
        shutter(b, stage, s);
    }
}

/// The caisson: an eight-sided armoured drum rising from the water, ringed with red
/// lamps.
fn caisson(b: &mut Build, stage: u8) {
    tier(
        &mut b.body,
        Vec3::new(0., -3., 0.),
        Vec3::new(17.4, 3., 17.4),
        1.,
        IRON,
        IRON,
    );
    tier(
        &mut b.body,
        Vec3::ZERO,
        Vec3::new(17.4, 1., 17.4),
        0.98,
        BOOT,
        BOOT,
    );
    tier(
        &mut b.body,
        Vec3::Y,
        Vec3::new(17., 2.8, 17.),
        0.92,
        hull_paint(PLATE, stage),
        hull_paint(DECK, stage),
    );
    stripes(
        &mut b.body,
        inset(
            [
                Vec3::new(-5.95, 1., -8.5),
                Vec3::new(5.95, 1., -8.5),
                Vec3::new(5.47, 3.8, -7.82),
                Vec3::new(-5.47, 3.8, -7.82),
            ],
            0.12,
        ),
        Vec3::new(0., 0.24, -1.),
        10,
        0.6,
        HAZARD,
        HAZARD_DARK,
    );
    // Rust runs down the caisson's flanks.
    for k in 0..6u32 {
        let a = (k as f32 + 0.5) / 6. * std::f32::consts::PI + 0.3;
        let out = Vec3::new(a.cos(), 0., a.sin());
        let p = out * 8.;
        face(
            &mut b.body,
            [
                p + Vec3::Y * 1.3 - out.cross(Vec3::Y) * 0.3,
                p + Vec3::Y * 1.3 + out.cross(Vec3::Y) * 0.3,
                p + Vec3::Y * 3.5 + out.cross(Vec3::Y) * 0.45 - out * 0.3,
                p + Vec3::Y * 3.5 - out.cross(Vec3::Y) * 0.45 - out * 0.3,
            ]
            .map(|v| v + out * 0.12),
            out,
            hull_paint(RUST, stage),
        );
    }
    for k in 0..8 {
        if stage >= 1 && k % 3 == 1 {
            continue;
        }
        let a = k as f32 * std::f32::consts::TAU / 8. + std::f32::consts::FRAC_PI_8;
        lamp(
            &mut b.glow,
            Vec3::new(a.cos() * 7.6, 4.2, a.sin() * 7.6),
            0.9,
            LAMP,
        );
    }
}

/// A quad's corners drawn in toward its middle by `k` of the way.
fn inset(q: [Vec3; 4], k: f32) -> [Vec3; 4] {
    let c = (q[0] + q[1] + q[2] + q[3]) * 0.25;
    q.map(|p| p + (c - p) * k)
}

/// The casemate: an armoured box under a sloped roof, a dark embrasure framed in
/// iron, a red lamp on a post and a red band round its brow.
fn casemate(b: &mut Build, stage: u8) {
    let y0 = 3.8;
    let top = y0 + 6.2;
    block(
        &mut b.body,
        Vec3::new(-6.2, y0, -4.),
        Vec3::new(6.2, top, 5.6),
        paint(PLATE, stage),
        paint(HULL, stage),
    );
    let roof = [
        Vec3::new(-6.6, top, -4.4),
        Vec3::new(6.6, top, -4.4),
        Vec3::new(6.6, top, 6.),
        Vec3::new(-6.6, top, 6.),
    ];
    prism(
        &mut b.body,
        &roof,
        Vec3::Y * 1.6,
        0.72,
        paint(PLATE, stage),
        paint(HULL, stage),
    );
    // The glacis slopes from the embrasure's sill down to the caisson deck.
    let glacis = [
        Vec3::new(-6.2, y0, -4.),
        Vec3::new(6.2, y0, -4.),
        Vec3::new(6.2, y0, -6.8),
        Vec3::new(-6.2, y0, -6.8),
    ];
    prism(
        &mut b.body,
        &glacis,
        Vec3::Y * 2.4,
        0.55,
        paint(PLATE, stage),
        paint(PLATE, stage),
    );
    // The embrasure in an iron frame.
    block(
        &mut b.body,
        Vec3::new(-3.6, y0 + 2.6, -4.5),
        Vec3::new(3.6, y0 + 6., -4.),
        IRON,
        IRON,
    );
    face(
        &mut b.body,
        [
            Vec3::new(-3.1, y0 + 3., -4.53),
            Vec3::new(3.1, y0 + 3., -4.53),
            Vec3::new(3.1, y0 + 5.6, -4.53),
            Vec3::new(-3.1, y0 + 5.6, -4.53),
        ],
        -Vec3::Z,
        SOOT,
    );
    // A red band glows round the brow, broken where she has been hit.
    for (k, (p, q, out)) in [
        (
            Vec3::new(-6.2, top - 0.9, -4.03),
            Vec3::new(6.2, top - 0.9, -4.03),
            -Vec3::Z,
        ),
        (
            Vec3::new(-6.23, top - 0.9, -4.),
            Vec3::new(-6.23, top - 0.9, 5.6),
            -Vec3::X,
        ),
        (
            Vec3::new(6.23, top - 0.9, -4.),
            Vec3::new(6.23, top - 0.9, 5.6),
            Vec3::X,
        ),
    ]
    .iter()
    .enumerate()
    {
        if stage >= 1 && k == 1 {
            continue;
        }
        face(
            &mut b.glow,
            [*p, *q, *q + Vec3::Y * 0.4, *p + Vec3::Y * 0.4],
            *out,
            LAMP,
        );
    }
    let post = Vec3::new(0., top + 1.6, 2.);
    strut(
        &mut b.body,
        post - Vec3::Y * 0.2,
        post + Vec3::Y * 1.2,
        0.35,
        IRON,
    );
    lamp(&mut b.glow, post + Vec3::Y * 1.9, 1.8, LAMP);
    windows(
        &mut b.glow,
        Vec3::new(-3.9, y0 + 3.4, 5.6),
        Vec3::X * 2.6,
        Vec3::Z,
        4,
        1.,
        0.7,
        dark(stage),
        WINDOW,
    );
    if stage >= 1 {
        wreckage(&mut b.body, Vec3::new(3.2, top + 1., 3.), 3.5, 3., 77);
    }
    if stage >= 2 {
        glow_patch(&mut b.glow, Vec3::new(-2.8, top + 1.6, 3.), 1.6, 1.4);
        fire(&mut b.glow, Vec3::new(-2.8, top + 1.6, 3.), 2.8);
        fire(&mut b.glow, Vec3::new(4.5, y0, 6.5), 2.);
    }
}

/// Two heavy barrels run out of the embrasure; wrecked, one droops.
fn battery_guns(b: &mut Build, stage: u8) {
    let m = BATTERY_MUZZLE;
    for (k, dx) in [-1.5f32, 1.5].iter().enumerate() {
        let droop = if stage >= 2 && k == 1 { -2. } else { 0. };
        let root = Vec3::new(*dx, m.y, -4.);
        let mouth = Vec3::new(*dx, m.y + droop, m.z);
        drum(
            &mut b.body,
            root,
            root - Vec3::Z * 1.6,
            1.1,
            paint(IRON, stage),
        );
        tube(&mut b.body, root, mouth, 0.85, 0.65, paint(PLATE, stage));
        drum(
            &mut b.body,
            mouth + (root - mouth).normalize() * 1.4,
            mouth,
            0.85,
            paint(IRON, stage),
        );
        let n = (mouth - root).normalize();
        let bore = mouth + n * 0.04;
        let (u, v) = (Vec3::X * 0.45, n.cross(Vec3::X).normalize() * 0.45);
        face(
            &mut b.glow,
            [bore - u - v, bore + u - v, bore + u + v, bore - u + v],
            n,
            LAMP,
        );
    }
}

/// A hazard-striped armoured shutter drawn back beside the embrasure on side `s`.
/// Battered, the port shutter hangs askew off its rail.
fn shutter(b: &mut Build, stage: u8, s: f32) {
    let skew = if stage >= 1 && s < 0. { 1.1 } else { 0. };
    let (x0, x1) = (s * 3.8, s * 7.2);
    let (lo, hi) = (3.8 + 1.4, 3.8 + 6.6);
    let z = -4.;
    let q = [
        Vec3::new(x0, lo - skew, z),
        Vec3::new(x1, lo + skew, z),
        Vec3::new(x1, hi + skew, z),
        Vec3::new(x0, hi - skew, z),
    ];
    prism(
        &mut b.body,
        &q,
        -Vec3::Z * 0.8,
        1.,
        paint(PLATE, stage),
        paint(PLATE, stage),
    );
    face(&mut b.body, q, Vec3::Z, paint(PLATE, stage));
    let front = q.map(|p| p - Vec3::Z * 0.8);
    stripes(
        &mut b.body,
        inset(front, 0.1),
        -Vec3::Z,
        5,
        0.7,
        scorched(HAZARD, burnt(stage) * 0.5),
        HAZARD_DARK,
    );
    strut(
        &mut b.body,
        Vec3::new(s * 3.4, hi + 0.5, -4.4),
        Vec3::new(s * 7.6, hi + 0.5, -4.4),
        0.4,
        IRON,
    );
}
