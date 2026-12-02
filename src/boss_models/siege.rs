//! The Siege Dreadnought: one enormous gun on a towering central barbette that trains
//! over all her turrets, tracks the player, commits and lands a huge shell. The gun is
//! its own part, drawn by `gun`, so the game can train it; `build` draws the rest.
use super::kit::*;

pub const FRAME: &Frame = &PARLIAMENT;

/// Where the gun's origin (its turntable centre) sits on her, in model space.
pub const GUN_MOUNT: Vec3 = Vec3::new(0., 17., 0.);

/// The muzzle tip in the gun's own space: trunnion plus the barrel's length along its
/// 15 degree elevation.
pub const MUZZLE: Vec3 = Vec3::new(
    0.,
    TRUNNION_Y + BARREL * SIN_EL,
    TRUNNION_Z - BARREL * COS_EL,
);

/// Draws the gun into the model at its mount, to check it here. The game draws it
/// itself, so this stays false.
const PREVIEW_GUN: bool = false;

/// The trunnion in gun space and the barrel's length from it.
const TRUNNION_Y: f32 = 4.;
const TRUNNION_Z: f32 = -5.;
const BARREL: f32 = 34.;
/// The sine and cosine of her 15 degree elevation.
const SIN_EL: f32 = 0.258_819;
const COS_EL: f32 = 0.965_926;

/// The gunhouse's plan, its height, how far its roof draws in and its plan centroid.
const HOUSE: [(f32, f32); 8] = [
    (-4.2, -7.),
    (4.2, -7.),
    (6.4, -3.5),
    (6.4, 6.5),
    (5., 9.),
    (-5., 9.),
    (-6.4, 6.5),
    (-6.4, -3.5),
];
const HOUSE_H: f32 = 7.;
const HOUSE_TAPER: f32 = 0.78;
const HOUSE_CZ: f32 = 1.25;

const TAU: f32 = std::f32::consts::TAU;

/// Draws her at `stage` (0 sound, 1 battered, 2 wrecked), everything but the gun.
pub fn build(b: &mut Build, stage: u8) {
    hull_and_belt(b, stage);
    barbette(b, stage);
    castle(b, stage);
    deck_dressing(b, stage);
    if stage >= 1 {
        battle_damage(b, stage);
    }
    if PREVIEW_GUN {
        gun_at(b, stage, GUN_MOUNT);
    }
}

/// Draws the great gun with its origin at the turntable centre and its barrel toward
/// -z, elevated 15 degrees.
pub fn gun(b: &mut Build, stage: u8) {
    gun_at(b, stage, Vec3::ZERO);
}

// ---------------------------------------------------------------------------------
// Private helpers.

/// Paint blackened for her stage.
fn paint(c: Color, stage: u8) -> Color {
    scorched(c, burnt(stage))
}

/// How dark her windows run at `stage`.
fn dark(stage: u8) -> f32 {
    0.3 + 0.25 * f32::from(stage)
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

/// A point on a vertical octagon round the y axis at `k` eighths, flat faces fore,
/// aft and abeam.
fn octo(k: usize, r: f32, y: f32) -> Vec3 {
    let t = (k as f32 + 0.5) * TAU / 8.;
    Vec3::new(r * t.cos(), y, r * t.sin())
}

/// A closed box about `c` with half-axes `hx`, `hy` and `hz`, any way round.
fn obox(m: &mut Facets, c: Vec3, hx: Vec3, hy: Vec3, hz: Vec3, color: Color) {
    for (a, u, v) in [(hx, hy, hz), (hy, hz, hx), (hz, hx, hy)] {
        for s in [-1., 1.] {
            let f = c + a * s;
            face(m, [f - u - v, f + u - v, f + u + v, f - u + v], c, color);
        }
    }
}

/// A point on the gunhouse's sloped face over its plan edge `p`-`q`: `t` along the
/// edge and `h` (0..1) up the face, lifted a hair proud of it.
fn on_house(o: Vec3, p: (f32, f32), q: (f32, f32), t: f32, h: f32) -> Vec3 {
    let foot = Vec3::new(p.0 + (q.0 - p.0) * t, 0., p.1 + (q.1 - p.1) * t);
    let centre = Vec3::new(0., 0., HOUSE_CZ);
    let head = Vec3::new(0., HOUSE_H, HOUSE_CZ) + (foot - centre) * HOUSE_TAPER;
    let edge = Vec3::new(q.0 - p.0, 0., q.1 - p.1);
    let mut out = edge.cross(Vec3::Y).normalize();
    if out.dot(foot - centre) < 0. {
        out = -out;
    }
    o + foot.lerp(head, h) + out * 0.05
}

// ---------------------------------------------------------------------------------
// Hull.

/// Her hull from the sim's plan, with a faceted armour belt and rust down her sides.
fn hull_and_belt(b: &mut Build, stage: u8) {
    let plan = outline(FRAME);
    let main = HullPaint {
        bottom: ANTIFOUL,
        boot: BOOT,
        sides: paint(HULL, stage),
        deck: paint(DECK, stage),
    };
    hull(&mut b.body, &plan, 3.2, FRAME.deck, 1.0, &main);
    let belt: Vec<(f32, f32)> = plan.iter().map(|&(x, z)| (x * 1.09, z * 1.015)).collect();
    let armour = HullPaint {
        bottom: ANTIFOUL,
        boot: BOOT,
        sides: paint(PLATE, stage),
        deck: paint(IRON, stage),
    };
    hull(&mut b.body, &belt, 1.5, 2.6, 0.97, &armour);
    for side in [-1., 1.] {
        for k in 0..5u32 {
            let z = -11. + k as f32 * 6. + hash(k * 17 + 3) * 2.;
            let w = 1.2 + hash(k * 7) * 2.;
            let top = 3.9 - hash(k * 3 + 1) * 0.5;
            let x = side * half_beam(z) + side * 0.04;
            face(
                &mut b.body,
                [
                    Vec3::new(x, 2.7, z - w / 2.),
                    Vec3::new(x, 2.7, z + w / 2.),
                    Vec3::new(x, top, z + w / 2.),
                    Vec3::new(x, top, z - w / 2.),
                ],
                Vec3::new(0., 3., z),
                paint(RUST, stage),
            );
        }
    }
}

/// Her half beam at the deck at `z` along her flat midbody.
fn half_beam(z: f32) -> f32 {
    let plan = outline(FRAME);
    let (p, q) = (plan[2], plan[3]);
    let t = ((z - p.1) / (q.1 - p.1)).clamp(0., 1.);
    p.0 + (q.0 - p.0) * t
}

// ---------------------------------------------------------------------------------
// Barbette.

/// The great barbette tower amidships: an octagonal drum clear of her turrets, a
/// corbelled flare above them, a toothed roller ring and the turntable the gun rides.
fn barbette(b: &mut Build, stage: u8) {
    let d = FRAME.deck;
    let base = Vec3::new(0., d, 0.);
    let top = 10.4;
    pipe(
        &mut b.body,
        base,
        Vec3::new(0., top, 0.),
        6.4,
        6.1,
        8,
        (false, false),
        paint(PLATE, stage),
    );
    // A hazard band at its foot and lit slits round each face.
    pipe(
        &mut b.body,
        base,
        base + Vec3::Y * 1.2,
        6.55,
        6.5,
        8,
        (false, true),
        HAZARD,
    );
    for k in 0..8 {
        let (p, q) = (octo(k, 6.25, 7.6), octo(k + 1, 6.25, 7.6));
        let out = ((p + q) / 2. - Vec3::Y * 7.6).normalize();
        windows(
            &mut b.glow,
            p.lerp(q, 0.2),
            (q - p) * 0.3,
            out,
            3,
            0.7,
            1.3,
            dark(stage),
            WINDOW,
        );
    }
    // The corbel flare and the roller ring.
    pipe(
        &mut b.body,
        Vec3::new(0., top, 0.),
        Vec3::new(0., 13.2, 0.),
        6.1,
        9.6,
        8,
        (false, false),
        paint(HULL, stage),
    );
    pipe(
        &mut b.body,
        Vec3::new(0., 13.2, 0.),
        Vec3::new(0., 15.4, 0.),
        9.8,
        9.8,
        8,
        (true, true),
        paint(IRON, stage),
    );
    gear_teeth(b, stage);
    // The turntable the gun rides, lit round its rim.
    pipe(
        &mut b.body,
        Vec3::new(0., 15.4, 0.),
        Vec3::new(0., GUN_MOUNT.y, 0.),
        8.6,
        8.6,
        8,
        (false, true),
        paint(PLATE, stage),
    );
    for k in 0..8 {
        let (p, q) = (octo(k, 9.82, 14.), octo(k + 1, 9.82, 14.));
        let out = ((p + q) / 2. - Vec3::Y * 14.).normalize();
        windows(
            &mut b.glow,
            p.lerp(q, 0.25),
            (q - p) * 0.5,
            out,
            2,
            1.2,
            0.8,
            0.,
            FURNACE,
        );
    }
    // Buttress ribs down the flare.
    for k in 0..8 {
        let a = octo(k, 6.3, top - 1.5);
        let z = octo(k, 9.9, 13.3);
        strut(&mut b.body, a, z, 0.7, paint(RUST_DARK, stage));
    }
}

/// Teeth round the roller ring, the great gear she trains on. A wrecked ring has lost
/// a run of them.
fn gear_teeth(b: &mut Build, stage: u8) {
    let n = 32;
    for k in 0..n {
        if stage >= 2 && (5..11).contains(&k) {
            continue;
        }
        let t = k as f32 * TAU / n as f32;
        let dir = Vec3::new(t.cos(), 0., t.sin());
        let c = dir * 9.8 + Vec3::Y * 14.3;
        obox(
            &mut b.body,
            c,
            dir * 0.8,
            Vec3::Y * 0.8,
            Vec3::Y.cross(dir) * 0.45,
            paint(BRASS, stage),
        );
    }
}

// ---------------------------------------------------------------------------------
// Upper works aft.

/// Her castle aft: a slim spine clear of the after turrets carrying a lit block, a
/// bridge, stacks and a short mast, all kept under the great gun's sweep.
fn castle(b: &mut Build, stage: u8) {
    let d = FRAME.deck;
    let (wall, roof) = (paint(PLATE, stage), paint(IRON, stage));
    slab(
        &mut b.body,
        Vec3::new(0., d, 18.),
        Vec3::new(2.6, 10.2 - d, 7.),
        paint(HULL, stage),
        roof,
    );
    slab(
        &mut b.body,
        Vec3::new(0., d, 10.5),
        Vec3::new(2.6, 10.2 - d, 6.),
        paint(HULL, stage),
        roof,
    );
    if stage >= 2 {
        hall(
            b,
            Vec3::new(-6.5, 10.2, 11.),
            Vec3::new(6.5, 12.5, 25.),
            wall,
            roof,
            1,
            0.8,
        );
        for (x, z, h) in [
            (-4.5, 13., 3.),
            (2., 16., 4.5),
            (4.5, 22., 2.5),
            (-2., 22., 3.5),
        ] {
            slab(
                &mut b.body,
                Vec3::new(x, 12.5, z),
                Vec3::new(2.5, h, 3.),
                paint(HULL, stage),
                SOOT,
            );
            flame(&mut b.glow, Vec3::new(x + 1.4, 12.5, z), 1.5);
        }
        stack(&mut b.body, Vec3::new(0., 12.5, 23.5), 2.5, 1.5, SOOT, SOOT);
        flame(&mut b.glow, Vec3::new(0., 15., 23.5), 1.8);
        return;
    }
    hall(
        b,
        Vec3::new(-6.5, 10.2, 11.),
        Vec3::new(6.5, 15.5, 25.),
        wall,
        roof,
        2,
        dark(stage),
    );
    house(
        b,
        Vec3::new(-4.5, 15.5, 15.),
        Vec3::new(4.5, 18.6, 21.),
        paint(HULL, stage),
        roof,
        1,
        0.,
    );
    windows(
        &mut b.glow,
        Vec3::new(-3.4, 16.9, 14.94),
        Vec3::X * 1.13,
        -Vec3::Z,
        7,
        0.8,
        0.9,
        0.,
        WINDOW,
    );
    rail(
        &mut b.body,
        &[Vec3::new(-6.5, 15.5, 11.), Vec3::new(6.5, 15.5, 11.)],
        0.9,
        HAZARD,
    );
    let tall = if stage == 0 { 6.2 } else { 3. };
    stack(
        &mut b.body,
        Vec3::new(-2.2, 15.5, 23.),
        tall,
        1.4,
        paint(HULL, stage),
        CRIMSON,
    );
    stack(
        &mut b.body,
        Vec3::new(2.2, 15.5, 23.),
        6.2,
        1.4,
        paint(HULL, stage),
        CRIMSON,
    );
    if stage == 1 {
        flame(&mut b.glow, Vec3::new(-2.2, 15.5 + tall, 23.), 1.4);
    }
    // A short mast with a yard, kept under the gun's sweep.
    let foot = Vec3::new(0., 18.6, 20.);
    let head = if stage == 0 {
        foot + Vec3::Y * 3.
    } else {
        foot + Vec3::new(1.5, 2.2, 0.8)
    };
    strut(&mut b.body, foot, head, 0.35, paint(IRON, stage));
    strut(
        &mut b.body,
        head - Vec3::new(2.2, 0.8, 0.),
        head + Vec3::new(2.2, -0.8, 0.),
        0.2,
        paint(IRON, stage),
    );
    lamp(&mut b.glow, head + Vec3::Y * 0.3, 0.8, LAMP);
}

/// A hazard ring painted round the barbette's foot, ventilators and her stem lamp.
fn deck_dressing(b: &mut Build, stage: u8) {
    let d = FRAME.deck;
    lamp(&mut b.glow, Vec3::new(0., d + 0.5, -42.6), 0.9, LAMP);
    for (x, z) in [(-7.2, -28.), (7.2, -28.), (-7.8, 30.), (7.8, 30.)] {
        lamp(&mut b.glow, Vec3::new(x, d + 0.4, z), 0.6, LAMP);
    }
    // Ventilator cowls on the open deck forward, clear of the turrets.
    for x in [-2.2f32, 2.2] {
        let at = Vec3::new(x, d, -11.);
        pipe(
            &mut b.body,
            at,
            at + Vec3::Y * 1.6,
            0.5,
            0.5,
            6,
            (false, true),
            paint(HULL, stage),
        );
        pipe(
            &mut b.body,
            at + Vec3::Y * 1.6,
            at + Vec3::new(0., 2.2, -0.6),
            0.6,
            0.75,
            6,
            (true, true),
            CRIMSON,
        );
    }
}

/// Fires and breaches for a battered or wrecked hull.
fn battle_damage(b: &mut Build, stage: u8) {
    let d = FRAME.deck;
    let spots: &[(f32, f32)] = if stage >= 2 {
        &[
            (-7.6, -1.),
            (6.5, 25.5),
            (3.5, -25.),
            (-6.5, -13.),
            (-3., 11.5),
        ]
    } else {
        &[(-7.6, -1.), (6.5, 25.5)]
    };
    for &(x, z) in spots {
        slab(
            &mut b.body,
            Vec3::new(x, d, z),
            Vec3::new(2.2, 0.25, 2.2),
            SOOT,
            SOOT,
        );
        flame(
            &mut b.glow,
            Vec3::new(x, d + 0.25, z),
            1.1 + f32::from(stage) * 0.3,
        );
    }
    if stage >= 2 {
        // Furnace breaches torn in the barbette's faces.
        for k in [1, 4, 6] {
            let (p, q) = (octo(k, 6.32, 5.5), octo(k + 1, 6.32, 5.5));
            let out = ((p + q) / 2. - Vec3::Y * 5.5).normalize();
            windows(
                &mut b.glow,
                p.lerp(q, 0.5),
                q - p,
                out,
                1,
                2.2,
                2.6,
                0.,
                FURNACE,
            );
        }
    }
}

// ---------------------------------------------------------------------------------
// The gun.

/// The gun drawn about `o`: gunhouse, mantlet, the long faceted barrel with its hoops
/// and vents, and the glowing bore at the muzzle.
fn gun_at(b: &mut Build, stage: u8, o: Vec3) {
    gunhouse(b, stage, o);
    barrel(b, stage, o);
}

/// The armoured gunhouse: a faceted casemate sloped at the front, with vision slits,
/// a rangefinder bar, hazard stripes aft and a red lamp on its crown.
fn gunhouse(b: &mut Build, stage: u8, o: Vec3) {
    let base: Vec<Vec3> = HOUSE
        .iter()
        .map(|&(x, z)| o + Vec3::new(x, 0., z))
        .collect();
    prism(
        &mut b.body,
        &base,
        Vec3::Y * HOUSE_H,
        HOUSE_TAPER,
        paint(PLATE, stage),
        paint(HULL, stage),
    );
    // A dark skirt where it meets the turntable.
    pipe(
        &mut b.body,
        o,
        o + Vec3::Y * 0.6,
        7.,
        7.,
        8,
        (false, true),
        paint(IRON, stage),
    );
    // Rust streaks down its cheeks, and vision slits across its sloped front.
    for (p, q) in [(HOUSE[2], HOUSE[3]), (HOUSE[6], HOUSE[7])] {
        for (t0, t1, h) in [(0.2, 0.36, 0.6), (0.6, 0.82, 0.45)] {
            let f = |t: f32, hh: f32| on_house(o, p, q, t, hh);
            face(
                &mut b.body,
                [f(t0, 0.12), f(t1, 0.12), f(t1, h), f(t0, h + 0.05)],
                o + Vec3::Y * 3.,
                paint(RUST, stage),
            );
        }
    }
    for (p, q) in [(HOUSE[1], HOUSE[2]), (HOUSE[7], HOUSE[0])] {
        let f = |t: f32, hh: f32| on_house(o, p, q, t, hh);
        face(
            &mut b.glow,
            [f(0.2, 0.5), f(0.8, 0.5), f(0.8, 0.62), f(0.2, 0.62)],
            o + Vec3::Y * 3.,
            WINDOW,
        );
    }
    let bar = o + Vec3::new(0., 7.3, 3.);
    drum(
        &mut b.body,
        bar - Vec3::X * 8.,
        bar + Vec3::X * 8.,
        0.55,
        paint(IRON, stage),
    );
    for x in [-8.2f32, 8.2] {
        lamp(&mut b.glow, bar + Vec3::X * x, 0.7, LAMP);
    }
    slab(
        &mut b.body,
        o + Vec3::new(0., 7., 3.),
        Vec3::new(3., 1.6, 3.5),
        paint(HULL, stage),
        paint(IRON, stage),
    );
    lamp(&mut b.glow, o + Vec3::new(0., 9., 3.), 0.9, LAMP);
    let (p, q) = (HOUSE[4], HOUSE[5]);
    let f = |t: f32, hh: f32| on_house(o, p, q, t, hh);
    let out = Vec3::new(0., 1. - HOUSE_TAPER, HOUSE_H / (9. - HOUSE_CZ)).normalize();
    stripes(
        &mut b.body,
        [f(0., 0.12), f(1., 0.12), f(1., 0.34), f(0., 0.34)],
        out,
        10,
        0.6,
        HAZARD,
        HAZARD_DARK,
    );
}

/// The barrel: mantlet, a faceted chase in two tapering lengths, iron hoops with
/// steam vents, a swelled muzzle and its furnace-hot bore.
fn barrel(b: &mut Build, stage: u8, o: Vec3) {
    let dir = Vec3::new(0., SIN_EL, -COS_EL);
    let up = Vec3::new(0., COS_EL, SIN_EL);
    let root = o + Vec3::new(0., TRUNNION_Y, TRUNNION_Z);
    let at = |d: f32| root + dir * d;
    let (steel, iron) = (paint(HULL, stage), paint(IRON, stage));
    pipe(
        &mut b.body,
        at(-1.),
        at(3.2),
        3.4,
        3.1,
        8,
        (true, true),
        paint(PLATE, stage),
    );
    pipe(
        &mut b.body,
        at(3.2),
        at(16.),
        2.3,
        2.1,
        8,
        (false, false),
        steel,
    );
    pipe(
        &mut b.body,
        at(16.),
        at(BARREL - 4.),
        1.9,
        1.65,
        8,
        (false, false),
        steel,
    );
    pipe(
        &mut b.body,
        at(BARREL - 4.),
        at(BARREL),
        1.65,
        2.2,
        8,
        (false, true),
        paint(PLATE, stage),
    );
    // Hoops; a wrecked gun has lost one and shows the bare chase.
    for (k, d) in [6.0f32, 11., 16., 22., 27.].into_iter().enumerate() {
        if stage >= 2 && k == 3 {
            continue;
        }
        let r = if d < 16. { 2.7 } else { 2.3 };
        pipe(
            &mut b.body,
            at(d - 0.6),
            at(d + 0.6),
            r,
            r,
            8,
            (true, true),
            if k == 2 { RUST } else { iron },
        );
        if k % 2 == 1 {
            let v = at(d) + up * (r - 0.1);
            pipe(
                &mut b.body,
                v,
                v + up * 1.,
                0.35,
                0.3,
                6,
                (false, true),
                iron,
            );
        }
    }
    // The hot bore, glowing out of the muzzle face.
    pipe(
        &mut b.glow,
        at(BARREL),
        at(BARREL + 0.05),
        1.5,
        1.5,
        8,
        (false, true),
        FURNACE,
    );
    pipe(
        &mut b.glow,
        at(BARREL + 0.05),
        at(BARREL + 0.1),
        0.8,
        0.8,
        8,
        (false, true),
        WINDOW,
    );
}
