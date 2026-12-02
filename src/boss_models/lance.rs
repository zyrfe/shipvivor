//! The Lance: her whole hull is the mount of one spinal emitter. An octagonal barrel
//! rides a lit gallery down her centreline, clear above her centreline turrets, and its
//! muzzle crown stands out past her bow. Capacitor rings and coil bands glow along it;
//! the game recolours them amber while she charges and white-hot when she fires.
use super::kit::*;

pub const FRAME: &Frame = &REGENT;

/// The muzzle tip, where the beam starts.
pub const EMITTER: Vec3 = Vec3::new(0., SPINE_Y, -105.);

/// The centres of the capacitor rings along the spine, bow last.
pub const CAPACITORS: &[Vec3] = &[
    Vec3::new(0., SPINE_Y, 18.),
    Vec3::new(0., SPINE_Y, 6.),
    Vec3::new(0., SPINE_Y, -6.),
    Vec3::new(0., SPINE_Y, -18.),
    Vec3::new(0., SPINE_Y, -30.),
    Vec3::new(0., SPINE_Y, -42.),
    Vec3::new(0., SPINE_Y, -54.),
    Vec3::new(0., SPINE_Y, -66.),
    Vec3::new(0., SPINE_Y, -78.),
];

/// The height of the spine's axis above the waterline.
const SPINE_Y: f32 = 21.;
/// Where the barrel's breech ends aft and where its muzzle bell starts.
const BREECH_Z: f32 = 58.;
const BELL_Z: f32 = -92.;
const MOUTH_Z: f32 = -100.;
/// The half width of the lit gallery that carries the spine.
const GALLERY: f32 = 4.8;

const TAU: f32 = std::f32::consts::TAU;

/// Draws the Lance at `stage`: 0 sound, 1 battered, 2 wrecked.
pub fn build(b: &mut Build, stage: u8) {
    hull_and_belt(b, stage);
    gallery(b, stage);
    spine(b, stage);
    muzzle(b, stage);
    castle(b, stage);
    reactor(b, stage);
    kingpost(b, stage);
    bow_dressing(b);
    if stage >= 1 {
        battle_damage(b, stage);
    }
}

// ---------------------------------------------------------------------------------
// Private helpers.

/// Paint blackened for her stage.
fn paint(c: Color, stage: u8) -> Color {
    scorched(c, burnt(stage))
}

/// A quad wound to face away from the point `inside`.
fn face(m: &mut Facets, p: [Vec3; 4], inside: Vec3, c: Color) {
    let n = (p[1] - p[0]).cross(p[2] - p[0]);
    let mid = (p[0] + p[1] + p[2] + p[3]) / 4.;
    if n.dot(mid - inside) >= 0. {
        m.quad(p, c);
    } else {
        m.quad([p[3], p[2], p[1], p[0]], c);
    }
}

/// A triangle wound to face away from the point `inside`.
fn tri(m: &mut Facets, p: [Vec3; 3], inside: Vec3, c: Color) {
    let n = (p[1] - p[0]).cross(p[2] - p[0]);
    let mid = (p[0] + p[1] + p[2]) / 3.;
    if n.dot(mid - inside) >= 0. {
        m.triangle(p, c);
    } else {
        m.triangle([p[2], p[1], p[0]], c);
    }
}

/// An `n`-sided pipe from `a` (radius `r0`) to `b` (radius `r1`), flat on top, with
/// end caps where asked.
fn pipe(
    m: &mut Facets,
    a: Vec3,
    b: Vec3,
    r0: f32,
    r1: f32,
    n: usize,
    caps: (bool, bool),
    c: Color,
) {
    let d = (b - a).normalize();
    let up = if d.y.abs() > 0.9 { Vec3::X } else { Vec3::Y };
    let u = up.cross(d).normalize();
    let v = d.cross(u);
    let ring = |i: usize| {
        let t = (i as f32 + 0.5) * TAU / n as f32;
        u * t.cos() + v * t.sin()
    };
    let axis = (a + b) / 2.;
    for i in 0..n {
        let (p, q) = (ring(i), ring(i + 1));
        face(m, [a + p * r0, a + q * r0, b + q * r1, b + p * r1], axis, c);
        if caps.1 && r1 > 1e-3 {
            tri(m, [b, b + p * r1, b + q * r1], b - d, c);
        }
        if caps.0 && r0 > 1e-3 {
            tri(m, [a, a + p * r0, a + q * r0], a + d, c);
        }
    }
}

/// A flame licking up from `at`, `size` across: a furnace cone round a hotter core.
fn flame(glow: &mut Facets, at: Vec3, size: f32) {
    pipe(
        glow,
        at,
        at + Vec3::Y * size * 1.8,
        size * 0.5,
        0.,
        5,
        (true, false),
        FURNACE,
    );
    pipe(
        glow,
        at + Vec3::Y * size * 0.1,
        at + Vec3::Y * size * 1.1,
        size * 0.3,
        0.,
        4,
        (false, false),
        WINDOW,
    );
}

/// A box with a floor, lit windows on its walls: a storey block that overhangs.
fn hall(b: &mut Build, min: Vec3, max: Vec3, wall: Color, roof: Color, rows: usize, dark: f32) {
    house(b, min, max, wall, roof, rows, dark);
    let c = |x: f32, z: f32| Vec3::new(x, min.y, z);
    b.body.quad(
        [
            c(min.x, min.z),
            c(max.x, min.z),
            c(max.x, max.z),
            c(min.x, max.z),
        ],
        wall,
    );
}

/// The barrel's outer radius at `z`: full aft, tapering toward the bell.
fn barrel_r(z: f32) -> f32 {
    if z >= -30. {
        5.
    } else {
        5. - (z + 30.) / (BELL_Z + 30.) * 1.
    }
}

/// How dark her windows run at `stage`.
fn dark(stage: u8) -> f32 {
    0.3 + 0.25 * f32::from(stage)
}

// ---------------------------------------------------------------------------------
// Hull.

/// Her hull walled up from the sim's plan, with an armour belt at the waterline and
/// rows of portholes along her flat sides.
fn hull_and_belt(b: &mut Build, stage: u8) {
    let plan = outline(FRAME);
    let main = HullPaint {
        bottom: ANTIFOUL,
        boot: BOOT,
        sides: paint(HULL, stage),
        deck: paint(DECK, stage),
    };
    hull(&mut b.body, &plan, 4.5, FRAME.deck, 1.0, &main);
    let belt: Vec<(f32, f32)> = plan.iter().map(|&(x, z)| (x * 1.07, z * 1.012)).collect();
    let armour = HullPaint {
        bottom: ANTIFOUL,
        boot: BOOT,
        sides: paint(PLATE, stage),
        deck: paint(IRON, stage),
    };
    hull(&mut b.body, &belt, 2., 3.6, 1.0, &armour);
    belt_rust(b, &belt, stage);
    portholes(b, stage);
}

/// Rust streaks down the belt's long sides.
fn belt_rust(b: &mut Build, belt: &[(f32, f32)], stage: u8) {
    let (p, q) = (belt[2], belt[3]);
    for side in [-1., 1.] {
        for k in 0..9 {
            let t = (k as f32 + 0.3 + hash(k * 31 + 7) * 0.4) / 9.;
            let z = p.1 + (q.1 - p.1) * t;
            let x = (p.0 + (q.0 - p.0) * t) * side + side * 0.05;
            let w = 2. + hash(k * 13) * 3.;
            let top = 3.2 - hash(k * 5 + 1) * 0.6;
            let base = [
                Vec3::new(x, 0.9, z - w / 2.),
                Vec3::new(x, 0.9, z + w / 2.),
                Vec3::new(x, top, z + w / 2.),
                Vec3::new(x, top, z - w / 2.),
            ];
            face(&mut b.body, base, Vec3::new(0., 2., z), paint(RUST, stage));
        }
    }
}

/// A row of lit portholes along each flat side above the belt.
fn portholes(b: &mut Build, stage: u8) {
    let plan = outline(FRAME);
    let (p, q) = (plan[2], plan[3]);
    for side in [-1., 1.] {
        for k in 0..20 {
            let t = (k as f32 + 0.5) / 20.;
            let z = p.1 + (q.1 - p.1) * t;
            let x = (p.0 + (q.0 - p.0) * t) * side;
            let at = Vec3::new(x, 4.3, z);
            windows(
                &mut b.glow,
                at,
                Vec3::Z,
                Vec3::X * side,
                1,
                0.8,
                0.7,
                dark(stage) + 0.1,
                WINDOW,
            );
        }
    }
}

// ---------------------------------------------------------------------------------
// Spine.

/// The lit gallery down her centreline that carries the spine, clear of every turret.
fn gallery(b: &mut Build, stage: u8) {
    let d = FRAME.deck;
    let (wall, roof) = (paint(PLATE, stage), paint(IRON, stage));
    for (z0, z1, top) in [(-57., -20., 17.), (-20., 14., 17.5), (14., 47., 17.5)] {
        house(
            b,
            Vec3::new(-GALLERY, d, z0),
            Vec3::new(GALLERY, top, z1),
            wall,
            roof,
            3,
            dark(stage),
        );
        stripes(
            &mut b.body,
            [
                Vec3::new(-GALLERY, d, z0),
                Vec3::new(GALLERY, d, z0),
                Vec3::new(GALLERY, d + 2., z0),
                Vec3::new(-GALLERY, d + 2., z0),
            ],
            -Vec3::Z,
            8,
            0.5,
            HAZARD,
            HAZARD_DARK,
        );
    }
}

/// The emitter barrel: octagonal, plated, ringed with capacitors and wound with coils.
fn spine(b: &mut Build, stage: u8) {
    let y = SPINE_Y;
    let at = |z: f32| Vec3::new(0., y, z);
    let steel = paint(HULL, stage);
    // The barrel in three runs: full bore aft, tapering forward.
    pipe(
        &mut b.body,
        at(BREECH_Z),
        at(-30.),
        5.,
        5.,
        8,
        (true, false),
        steel,
    );
    pipe(
        &mut b.body,
        at(-30.),
        at(BELL_Z),
        5.,
        barrel_r(BELL_Z),
        8,
        (false, false),
        steel,
    );
    // Dark armour stringers along her shoulders.
    for side in [-1., 1.] {
        let s = |z: f32| at(z) + Vec3::new(side * barrel_r(z) * 0.72, barrel_r(z) * 0.72, 0.);
        strut(&mut b.body, s(44.), s(-30.), 0.9, paint(IRON, stage));
        strut(
            &mut b.body,
            s(-30.),
            s(BELL_Z + 1.),
            0.8,
            paint(IRON, stage),
        );
    }
    for (k, c) in CAPACITORS.iter().enumerate() {
        capacitor(b, *c, k, stage);
    }
    coils(b);
}

/// One capacitor ring at `c`: two iron flanges round a broad glowing band, clamped
/// to the barrel with four lugs.
fn capacitor(b: &mut Build, c: Vec3, k: usize, stage: u8) {
    let r = barrel_r(c.z);
    let z = Vec3::Z;
    // Battered rings lose a flange; the band still glows, for she can still fire.
    let askew = stage >= 1 && k % 4 == 1;
    let flange = paint(IRON, stage);
    pipe(
        &mut b.body,
        c - z * 1.6,
        c - z * 1.0,
        r + 2.2,
        r + 2.2,
        8,
        (true, true),
        flange,
    );
    if !askew {
        pipe(
            &mut b.body,
            c + z * 1.0,
            c + z * 1.6,
            r + 2.2,
            r + 2.2,
            8,
            (true, true),
            flange,
        );
    } else {
        let tilt = Vec3::new(0.25, 0.6, 1.0).normalize();
        pipe(
            &mut b.body,
            c + z * 1.4,
            c + z * 1.4 + tilt * 0.6,
            r + 2.0,
            r + 2.0,
            8,
            (true, true),
            paint(RUST_DARK, stage),
        );
    }
    pipe(
        &mut b.glow,
        c - z * 1.0,
        c + z * 1.0,
        r + 1.6,
        r + 1.6,
        8,
        (true, true),
        FURNACE,
    );
    for side in [-1., 1.] {
        let lug = c + Vec3::new(side * (r + 1.4), 0., 0.);
        solid(
            &mut b.body,
            lug - Vec3::new(0.7, 1.2, 2.4),
            lug + Vec3::new(0.7, 1.2, 2.4),
            paint(PLATE, stage),
            paint(PLATE, stage),
        );
    }
    solid(
        &mut b.body,
        c + Vec3::new(-1.2, r + 1.3, -2.4),
        c + Vec3::new(1.2, r + 2.6, 2.4),
        paint(PLATE, stage),
        HAZARD,
    );
}

/// Coil windings between the rings: thin glowing bands, two to a bay.
fn coils(b: &mut Build) {
    for w in CAPACITORS.windows(2) {
        for t in [1. / 3., 2. / 3.] {
            let c = w[0].lerp(w[1], t);
            let r = barrel_r(c.z) + 0.45;
            pipe(
                &mut b.glow,
                c - Vec3::Z * 0.6,
                c + Vec3::Z * 0.6,
                r,
                r,
                8,
                (true, true),
                WINDOW,
            );
        }
    }
}

/// The muzzle: a flared bell, a glowing lens, a white-hot needle and a crown of
/// prongs that focus the beam ahead of her bow.
fn muzzle(b: &mut Build, stage: u8) {
    let at = |z: f32| Vec3::new(0., SPINE_Y, z);
    let rb = barrel_r(BELL_Z);
    pipe(
        &mut b.body,
        at(BELL_Z),
        at(MOUTH_Z),
        rb,
        7.2,
        8,
        (true, true),
        paint(PLATE, stage),
    );
    pipe(
        &mut b.body,
        at(BELL_Z - 0.2),
        at(BELL_Z + 1.4),
        rb + 1.,
        rb + 1.,
        8,
        (true, true),
        HAZARD,
    );
    // The lens and its rim.
    pipe(
        &mut b.body,
        at(MOUTH_Z + 0.2),
        at(MOUTH_Z - 1.),
        7.4,
        7.4,
        8,
        (true, true),
        paint(IRON, stage),
    );
    pipe(
        &mut b.glow,
        at(MOUTH_Z - 1.),
        at(MOUTH_Z - 1.3),
        5.6,
        5.6,
        8,
        (true, true),
        FURNACE,
    );
    pipe(
        &mut b.glow,
        at(MOUTH_Z - 1.3),
        at(MOUTH_Z - 1.5),
        3.2,
        3.2,
        8,
        (true, true),
        SEARCH,
    );
    pipe(
        &mut b.glow,
        at(MOUTH_Z - 1.5),
        EMITTER,
        1.4,
        0.3,
        6,
        (true, true),
        SEARCH,
    );
    // The crown: eight prongs leaning in toward the emitter, glowing at the tips.
    let broken = if stage >= 2 {
        3
    } else if stage == 1 {
        1
    } else {
        0
    };
    for k in 0..8 {
        let t = (k as f32 + 0.5) * TAU / 8.;
        let dir = Vec3::new(t.cos(), t.sin(), 0.);
        let root = at(MOUTH_Z - 0.6) + dir * 6.6;
        let mut tip = at(EMITTER.z + 1.5) + dir * 3.2;
        if k % 3 == 0 && (k / 3) < broken {
            tip = root.lerp(tip, 0.45);
        }
        strut(&mut b.body, root, tip, 0.9, paint(IRON, stage));
        lamp(&mut b.glow, tip, 1.1, FURNACE);
    }
}

// ---------------------------------------------------------------------------------
// Upper works.

/// The castle aft: lit storeys that straddle the spine, a bridge, a mast and stacks.
/// Battered, she loses a stack top and her crane; wrecked, it is a burning stump.
fn castle(b: &mut Build, stage: u8) {
    let (wall, roof) = (paint(PLATE, stage), paint(IRON, stage));
    if stage >= 2 {
        hall(
            b,
            Vec3::new(-11., 16.5, 24.),
            Vec3::new(11., 22., 42.),
            wall,
            roof,
            1,
            0.85,
        );
        stumps(b, stage);
        return;
    }
    hall(
        b,
        Vec3::new(-11., 16.5, 24.),
        Vec3::new(11., 30., 42.),
        wall,
        roof,
        4,
        dark(stage),
    );
    house(
        b,
        Vec3::new(-8., 30., 27.),
        Vec3::new(8., 37., 40.),
        paint(HULL, stage),
        roof,
        2,
        dark(stage),
    );
    house(
        b,
        Vec3::new(-6., 37., 29.),
        Vec3::new(6., 41.5, 35.),
        wall,
        roof,
        1,
        0.,
    );
    // A band of bridge glass on her face.
    windows(
        &mut b.glow,
        Vec3::new(-4.8, 39., 28.95),
        Vec3::X * 1.6,
        -Vec3::Z,
        7,
        1.3,
        1.4,
        0.,
        WINDOW,
    );
    mast(b, stage);
    rail(
        &mut b.body,
        &[
            Vec3::new(-11., 30., 24.),
            Vec3::new(11., 30., 24.),
            Vec3::new(11., 30., 42.),
        ],
        1.1,
        HAZARD,
    );
    let tall = if stage == 0 { 20. } else { 11. };
    stack(
        &mut b.body,
        Vec3::new(-8.5, 30., 39.),
        tall,
        2.2,
        paint(HULL, stage),
        CRIMSON,
    );
    stack(
        &mut b.body,
        Vec3::new(8.5, 30., 39.),
        20.,
        2.2,
        paint(HULL, stage),
        CRIMSON,
    );
    if stage == 0 {
        crane(
            &mut b.body,
            Vec3::new(9., 30., 27.),
            Vec3::new(1., 0., -0.4),
            9.,
            11.,
            HAZARD,
        );
    } else {
        flame(&mut b.glow, Vec3::new(-8.5, 30. + tall, 39.), 2.4);
    }
}

/// The bridge mast with its yard and lamps; battered, it is snapped and hangs over.
fn mast(b: &mut Build, stage: u8) {
    let iron = paint(IRON, stage);
    let foot = Vec3::new(0., 41.5, 33.);
    if stage >= 1 {
        let snap = Vec3::new(0., 50., 33.);
        lattice(&mut b.body, foot, snap, 1.6, iron);
        lattice(&mut b.body, snap, snap + Vec3::new(8., -3., 1.), 1.4, iron);
        flame(&mut b.glow, snap, 1.4);
        return;
    }
    lattice(&mut b.body, foot, Vec3::new(0., 60., 33.), 1.6, iron);
    strut(
        &mut b.body,
        Vec3::new(-5., 55., 33.),
        Vec3::new(5., 55., 33.),
        0.4,
        iron,
    );
    lamp(&mut b.glow, Vec3::new(0., 61., 33.), 1.4, LAMP);
    lamp(&mut b.glow, Vec3::new(-5., 55.6, 33.), 0.9, LAMP);
    lamp(&mut b.glow, Vec3::new(5., 55.6, 33.), 0.9, LAMP);
}

/// The wrecked castle's broken upper works: jagged stumps of wall with fire in them.
fn stumps(b: &mut Build, stage: u8) {
    let soot = paint(HULL, stage);
    for k in 0..7u32 {
        let x = -9. + 3. * k as f32;
        let z = 25. + hash(k * 7 + 3) * 14.;
        let h = 2. + hash(k * 11 + 1) * 7.;
        let w = 2. + hash(k * 3) * 2.5;
        slab(
            &mut b.body,
            Vec3::new(x, 22., z),
            Vec3::new(w, h, w * 1.3),
            soot,
            SOOT,
        );
        if k % 2 == 0 {
            flame(&mut b.glow, Vec3::new(x + 1.2, 22., z - 1.8), 2.2);
        }
    }
    stack(&mut b.body, Vec3::new(8.5, 22., 39.), 7., 2.2, soot, SOOT);
    flame(&mut b.glow, Vec3::new(8.5, 29., 39.), 2.6);
    // Glowing breaches in the stump's walls.
    for x in [-11.05f32, 11.05] {
        let out = Vec3::X * x.signum();
        windows(
            &mut b.glow,
            Vec3::new(x, 18., 27.),
            Vec3::Z * 5.,
            out,
            3,
            3.4,
            2.6,
            0.,
            FURNACE,
        );
    }
}

/// The reactor at her breech: a fat octagonal drum with furnace ports and two stacks.
fn reactor(b: &mut Build, stage: u8) {
    let at = |z: f32| Vec3::new(0., SPINE_Y, z);
    pipe(
        &mut b.body,
        at(44.),
        at(60.),
        8.,
        8.,
        8,
        (true, true),
        paint(HULL, stage),
    );
    for z in [46., 58.] {
        pipe(
            &mut b.body,
            at(z - 0.6),
            at(z + 0.6),
            8.6,
            8.6,
            8,
            (true, true),
            paint(RUST_DARK, stage),
        );
    }
    // Furnace ports round the drum, and a great hatch on its after face.
    for k in 0..8 {
        let t = k as f32 * TAU / 8.;
        if t.sin() < -0.5 {
            continue;
        }
        let dir = Vec3::new(t.cos(), t.sin(), 0.);
        let side = Vec3::Z.cross(dir);
        let c = at(52.) + dir * 7.45;
        let (w, h) = (side * 1.1, Vec3::Z * 3.);
        face(
            &mut b.glow,
            [c - w - h, c + w - h, c + w + h, c - w + h],
            at(52.),
            FURNACE,
        );
    }
    pipe(
        &mut b.glow,
        at(60.),
        at(60.25),
        4.,
        4.,
        8,
        (false, true),
        FURNACE,
    );
    if stage < 2 {
        for x in [-4., 4.] {
            stack(
                &mut b.body,
                Vec3::new(x, 27., 52.),
                13.,
                1.7,
                paint(HULL, stage),
                HAZARD,
            );
        }
    } else {
        stack(&mut b.body, Vec3::new(-4., 27., 52.), 5., 1.7, SOOT, SOOT);
        flame(&mut b.glow, Vec3::new(-4., 32., 52.), 2.);
    }
}

/// The king-post: an A-frame over the spine with stays that carry the long barrel and
/// its bell. Battered, a stay has parted; wrecked, the legs are snapped stumps.
fn kingpost(b: &mut Build, stage: u8) {
    let d = FRAME.deck;
    // Battered, the A-frame has started and leans to starboard.
    let apex = if stage == 1 {
        Vec3::new(3.5, 49., -50.)
    } else {
        Vec3::new(0., 50., -50.)
    };
    let iron = paint(RUST_DARK, stage);
    if stage >= 2 {
        for x in [-10., 10.] {
            let foot = Vec3::new(x, d, -48.);
            lattice(&mut b.body, foot, foot.lerp(apex, 0.3), 1.7, iron);
            flame(&mut b.glow, foot.lerp(apex, 0.3), 1.8);
        }
        return;
    }
    for x in [-10., 10.] {
        lattice(&mut b.body, Vec3::new(x, d, -48.), apex, 1.7, iron);
    }
    lamp(&mut b.glow, apex + Vec3::Y * 1.2, 1.6, LAMP);
    let top = |z: f32| Vec3::new(0., SPINE_Y + barrel_r(z) * 0.92, z);
    let mut stays = vec![top(-66.), top(-90.), top(-26.), top(-8.)];
    if stage == 1 {
        stays.remove(1);
        strut(
            &mut b.body,
            apex,
            apex + Vec3::new(1.5, -14., -6.),
            0.4,
            paint(IRON, stage),
        );
    }
    for s in stays {
        strut(&mut b.body, apex, s, 0.45, paint(IRON, stage));
    }
}

/// Hazard stripes round her bow and red lamps at her stem and quarters.
fn bow_dressing(b: &mut Build) {
    let plan = outline(FRAME);
    let d = FRAME.deck;
    for (i, j) in [(0, 1), (10, 0)] {
        let (p, q) = (plan[i], plan[j]);
        let (a, bb) = (Vec3::new(p.0, d - 1.8, p.1), Vec3::new(q.0, d - 1.8, q.1));
        let e = bb - a;
        let mut out = Vec3::new(e.z, 0., -e.x).normalize();
        if out.dot(a + bb) < 0. {
            out = -out;
        }
        stripes(
            &mut b.body,
            [a, bb, bb + Vec3::Y * 1.6, a + Vec3::Y * 1.6],
            out,
            12,
            0.6,
            HAZARD,
            HAZARD_DARK,
        );
    }
    let lights = [
        Vec3::new(0., d + 0.6, -88.6),
        Vec3::new(-15., d + 0.6, 66.),
        Vec3::new(15., d + 0.6, 66.),
    ];
    for l in lights {
        lamp(&mut b.glow, l, 1.2, LAMP);
    }
}

/// Fires and holes for a battered or wrecked hull: furnace breaches in the gallery
/// walls and burning patches on deck clear of the turrets.
fn battle_damage(b: &mut Build, stage: u8) {
    let d = FRAME.deck;
    let spots: &[(f32, f32)] = if stage >= 2 {
        &[
            (-15., -10.),
            (14., 10.),
            (-3., 60.),
            (16., -56.),
            (-14., 44.),
            (2., -80.),
        ]
    } else {
        &[(-15., -10.), (16., -56.)]
    };
    for &(x, z) in spots {
        slab(
            &mut b.body,
            Vec3::new(x, d, z),
            Vec3::new(3., 0.3, 3.),
            SOOT,
            SOOT,
        );
        flame(
            &mut b.glow,
            Vec3::new(x, d + 0.3, z),
            1.6 + f32::from(stage) * 0.4,
        );
    }
    let breaches: &[f32] = if stage >= 2 {
        &[-48., -12., 6., 30.]
    } else {
        &[-12.]
    };
    for &z in breaches {
        for side in [-1., 1.] {
            let at = Vec3::new(side * (GALLERY + 0.02), d + 3., z);
            windows(
                &mut b.glow,
                at,
                Vec3::Z,
                Vec3::X * side,
                1,
                4.,
                3.5,
                0.,
                FURNACE,
            );
        }
    }
}
