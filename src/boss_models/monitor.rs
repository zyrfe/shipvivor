//! The Deep Monitor: a low, riveted, domed armoured monitor that rides half awash and
//! dives. Ballast blisters run along her waterline, a riveted dome rises amidships,
//! and a tall slim periscope stands clear of the sea with a green lens even when she
//! has dived. Her bow torpedo tubes glow green at their mouths.
use super::kit::*;

pub const FRAME: &Frame = &COMMODORE;

/// The top of her periscope: its green lens. It stands about 7.5 m clear of the
/// water when the game sinks her 9 m to dive.
pub const PERISCOPE: Vec3 = Vec3::new(0., MAST_TOP + 0.6, MAST_Z - 0.95);

/// The mouths of her bow torpedo tubes.
pub const TUBES: &[Vec3] = &[
    Vec3::new(-0.85, 1.35, -31.9),
    Vec3::new(0.85, 1.35, -31.9),
    Vec3::new(-2.3, 1.2, -30.4),
    Vec3::new(2.3, 1.2, -30.4),
];

/// The dome amidships: its centre on deck and its half lengths.
const DOME_Z: f32 = -1.75;
const DOME: Vec3 = Vec3::new(4.4, 5.6, 7.6);
/// The periscope mast's foot and head.
const MAST_Z: f32 = -2.2;
const MAST_TOP: f32 = 17.2;

const TAU: f32 = std::f32::consts::TAU;

/// Draws the Deep Monitor at `stage`: 0 sound, 1 battered, 2 wrecked.
pub fn build(b: &mut Build, stage: u8) {
    hull_and_blisters(b, stage);
    bow_cap(b, stage);
    tubes(b, stage);
    dome(b, stage);
    conning_tower(b, stage);
    periscope(b, stage);
    stern(b, stage);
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

/// How dark her portholes run at `stage`.
fn dark(stage: u8) -> f32 {
    0.25 + 0.25 * f32::from(stage)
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

/// A point on the upper half of an ellipsoid about `c` with half lengths `r`, at
/// `seg` of `segs` round and `ring` of `rings` up (the last ring is the crown).
fn shell(c: Vec3, r: Vec3, seg: usize, segs: usize, ring: usize, rings: usize) -> Vec3 {
    let t = seg as f32 * TAU / segs as f32;
    let e = ring as f32 / rings as f32 * TAU / 4.;
    c + Vec3::new(
        r.x * e.cos() * t.cos(),
        r.y * e.sin(),
        r.z * e.cos() * t.sin(),
    )
}

/// A faceted half-ellipsoid dome about `c` (its floor centre), half lengths `r`.
/// `paint_of(seg, ring)` colours each facet; `None` leaves it out.
fn ellipsoid(
    m: &mut Facets,
    c: Vec3,
    r: Vec3,
    segs: usize,
    rings: usize,
    paint_of: &dyn Fn(usize, usize) -> Option<Color>,
) {
    for j in 0..rings {
        for i in 0..segs {
            let Some(col) = paint_of(i, j) else { continue };
            let p = |s: usize, k: usize| shell(c, r, s, segs, k, rings);
            if j + 1 == rings {
                tri(m, [p(i, j), p(i + 1, j), c + Vec3::Y * r.y], c, col);
            } else {
                face(
                    m,
                    [p(i, j), p(i + 1, j), p(i + 1, j + 1), p(i, j + 1)],
                    c,
                    col,
                );
            }
        }
    }
}

// ---------------------------------------------------------------------------------
// Hull.

/// Her hull: the sim's plan with a blunt stem, tumbled home to a low deck, with riveted
/// seams, lit portholes and long ballast blisters along her waterline.
fn hull_and_blisters(b: &mut Build, stage: u8) {
    let plan = plan();
    let paint_h = HullPaint {
        bottom: ANTIFOUL,
        boot: BOOT,
        sides: paint(HULL, stage),
        deck: paint(DECK, stage),
    };
    hull(&mut b.body, &plan, 3.4, FRAME.deck, FLARE, &paint_h);
    for side in [-1., 1.] {
        blister(b, side, stage);
        seams(b, side, stage);
        for k in 0..11 {
            let z = -13. + k as f32 * 2.6;
            let at = Vec3::new(side * (hull_x(z, 2.4) + 0.05), 2.15, z);
            windows(
                &mut b.glow,
                at,
                Vec3::Z,
                Vec3::new(side, 0., 0.),
                1,
                0.45,
                0.45,
                dark(stage),
                WINDOW,
            );
        }
    }
}

/// How far her sides tumble home at the deck.
const FLARE: f32 = 0.93;

/// Her plan: the sim's outline with the stem cut blunt for her bow cap.
fn plan() -> Vec<(f32, f32)> {
    let mut plan = outline(FRAME);
    plan[0] = (1.7, -30.4);
    plan.insert(0, (-1.7, -30.4));
    plan
}

/// Her half beam at `z` and height `y` up her tumbled-home side.
fn hull_x(z: f32, y: f32) -> f32 {
    let plan = plan();
    let side: Vec<(f32, f32)> = plan.iter().copied().filter(|p| p.0 > 0.).collect();
    let mut half = side[0].0;
    for w in side.windows(2) {
        let ((x0, z0), (x1, z1)) = (w[0], w[1]);
        if z >= z0 && z <= z1 {
            half = x0 + (x1 - x0) * (z - z0) / (z1 - z0);
        }
    }
    half * (1. + (FLARE - 1.) * y.clamp(0., FRAME.deck) / FRAME.deck)
}

/// A long ballast blister along one side at the waterline, tapered at both ends,
/// with green-lit flood vents along its back.
fn blister(b: &mut Build, side: f32, stage: u8) {
    let at = |z: f32| Vec3::new(side * 5.9, 0.35, z);
    let col = paint(PLATE, stage);
    pipe(
        &mut b.body,
        at(-21.),
        at(-15.),
        0.3,
        1.45,
        8,
        (true, false),
        col,
    );
    pipe(
        &mut b.body,
        at(-15.),
        at(14.),
        1.45,
        1.45,
        8,
        (false, false),
        col,
    );
    pipe(
        &mut b.body,
        at(14.),
        at(20.),
        1.45,
        0.3,
        8,
        (false, true),
        col,
    );
    // Iron bands round it, and flood vents glowing green along its back.
    for k in 0..6 {
        let z = -12. + k as f32 * 5.;
        pipe(
            &mut b.body,
            at(z - 0.25),
            at(z + 0.25),
            1.6,
            1.6,
            8,
            (true, true),
            paint(IRON, stage),
        );
        if stage < 2 || k % 2 == 0 {
            let c = at(z + 2.5) + Vec3::new(side * 0.6, 1.47, 0.);
            let out = Vec3::new(side * 0.6, 1.47, 0.).normalize();
            let along = Vec3::Z * 0.8;
            let across = out.cross(Vec3::Z).normalize() * 0.18;
            face(
                &mut b.glow,
                [
                    c - along - across,
                    c + along - across,
                    c + along + across,
                    c - along + across,
                ],
                at(z + 2.5),
                VENOM,
            );
        }
    }
}

/// Riveted seams down her side: a strake line along her and frame lines across it.
fn seams(b: &mut Build, side: f32, stage: u8) {
    let iron = paint(IRON, stage);
    let at = |z: f32, y: f32| Vec3::new(side * (hull_x(z, y) + 0.03), y, z);
    for w in [-15f32, -9.7, 11.6, 15.].windows(2) {
        strut(&mut b.body, at(w[0], 2.9), at(w[1], 2.9), 0.12, iron);
    }
    for k in 0..7 {
        let z = -13.5 + k as f32 * 4.5;
        strut(&mut b.body, at(z, 1.25), at(z, 3.2), 0.12, iron);
    }
}

/// A riveted dome over her forefoot, with hazard bands, carrying the torpedo tubes.
fn bow_cap(b: &mut Build, stage: u8) {
    let c = Vec3::new(0., 0.4, -26.2);
    let r = Vec3::new(3.3, 3.2, 5.4);
    let (plate, rust) = (paint(PLATE, stage), paint(RUST, stage));
    ellipsoid(&mut b.body, c, r, 12, 4, &|i, j| {
        Some(if hash(i as u32 * 7 + j as u32 * 31) > 0.78 {
            rust
        } else {
            plate
        })
    });
    for k in [2usize, 4, 8, 10] {
        let p = |j: usize| shell(c, r * 1.02, k, 12, j, 4);
        for j in 0..3 {
            strut(&mut b.body, p(j), p(j + 1), 0.14, paint(IRON, stage));
        }
    }
}

/// The torpedo tubes: short barrels out of her bow cap, iron lips round their mouths
/// and the green glow of a loaded fish in each.
fn tubes(b: &mut Build, stage: u8) {
    for &mouth in TUBES {
        let dir = if mouth.x.abs() > 2. {
            Vec3::new(mouth.x.signum() * 0.45, 0., -1.).normalize()
        } else {
            -Vec3::Z
        };
        let root = mouth - dir * 2.6;
        pipe(
            &mut b.body,
            root,
            mouth - dir * 0.3,
            0.55,
            0.55,
            8,
            (false, false),
            paint(HULL, stage),
        );
        pipe(
            &mut b.body,
            mouth - dir * 0.35,
            mouth,
            0.78,
            0.78,
            8,
            (true, true),
            paint(IRON, stage),
        );
        pipe(
            &mut b.glow,
            mouth,
            mouth + dir * 0.04,
            0.5,
            0.5,
            8,
            (false, true),
            VENOM,
        );
    }
}

// ---------------------------------------------------------------------------------
// Dome and periscope.

/// The great riveted dome amidships, rust streaked, with meridian ribs and a ring of
/// portholes round its foot. Wrecked, it is holed and burns inside.
fn dome(b: &mut Build, stage: u8) {
    let c = Vec3::new(0., FRAME.deck - 0.2, DOME_Z);
    let (plate, rust) = (paint(HULL, stage), paint(RUST, stage));
    let hole = |i: usize, j: usize| {
        stage >= 2 && ((i == 2 && j == 1) || (i == 9 && j == 2) || (i == 5 && j == 1))
    };
    ellipsoid(&mut b.body, c, DOME, 16, 5, &|i, j| {
        if hole(i, j) {
            None
        } else if hash(i as u32 * 13 + j as u32 * 57 + 5) > 0.8 {
            Some(rust)
        } else {
            Some(plate)
        }
    });
    if stage >= 2 {
        // Fire inside: each break glows where its plate was.
        ellipsoid(&mut b.glow, c, DOME, 16, 5, &|i, j| {
            if hole(i, j) { Some(FURNACE) } else { None }
        });
        for (i, j) in [(2usize, 1usize), (9, 2), (5, 1)] {
            let mid = (shell(c, DOME, i, 16, j, 5) + shell(c, DOME, i + 1, 16, j + 1, 5)) / 2.;
            flame(&mut b.glow, mid - Vec3::Y * 0.3, 0.9);
        }
    }
    // Meridian ribs, a few torn away once she is battered.
    for k in 0..8 {
        if stage >= 1 && (k == 3 || (stage >= 2 && k == 6)) {
            continue;
        }
        let seg = k * 2 + 1;
        for j in 0..4 {
            let p = |jj: usize| shell(c, DOME * 1.015, seg, 16, jj, 5);
            strut(&mut b.body, p(j), p(j + 1), 0.16, paint(IRON, stage));
        }
    }
    // A riveted collar round its foot.
    for k in 0..16 {
        let p = |s: usize| {
            shell(c, DOME * 1.02 + Vec3::new(0.05, 0., 0.05), s, 16, 0, 5) + Vec3::Y * 0.45
        };
        strut(&mut b.body, p(k), p(k + 1), 0.45, paint(IRON, stage));
    }
    // Portholes round its foot.
    for k in 0..16 {
        let t = (k as f32 + 0.5) * TAU / 16.;
        let dir = Vec3::new(t.cos(), 0., t.sin());
        let at = c + Vec3::new(DOME.x * 0.97 * dir.x, 1.2, DOME.z * 0.97 * dir.z);
        let normal = Vec3::new(dir.x / DOME.x, 0.25 / DOME.y, dir.z / DOME.z).normalize();
        let along = Vec3::Y.cross(normal).normalize();
        windows(
            &mut b.glow,
            at,
            along,
            normal,
            1,
            0.55,
            0.5,
            dark(stage),
            WINDOW,
        );
    }
}

/// The conning tower on the dome's crown, slit with lit vision ports.
fn conning_tower(b: &mut Build, stage: u8) {
    let top = FRAME.deck - 0.2 + DOME.y;
    let foot = Vec3::new(0., top - 0.4, DOME_Z);
    if stage >= 2 {
        tier(
            &mut b.body,
            foot,
            Vec3::new(2.6, 1.2, 3.2),
            0.85,
            paint(HULL, stage),
            SOOT,
        );
        flame(&mut b.glow, foot + Vec3::new(0.6, 1.2, 0.8), 0.8);
        return;
    }
    tier(
        &mut b.body,
        foot,
        Vec3::new(2.6, 2.3, 3.4),
        0.82,
        paint(PLATE, stage),
        paint(IRON, stage),
    );
    windows(
        &mut b.glow,
        foot + Vec3::new(-0.6, 1.5, -1.62),
        Vec3::X * 0.6,
        -Vec3::Z,
        3,
        0.4,
        0.22,
        0.,
        WINDOW,
    );
    lamp(&mut b.glow, foot + Vec3::new(0., 2.5, 1.2), 0.45, LAMP);
}

/// The tall slim periscope standing up from the conning tower, braced, with a ladder
/// of rungs, its head cranked forward over a green lens; beside it a snorkel with
/// its cowl. The periscope stands whole at every stage: she sights through it.
fn periscope(b: &mut Build, stage: u8) {
    let foot = Vec3::new(0., FRAME.deck - 0.2 + DOME.y + 1.5, MAST_Z);
    let top = Vec3::new(0., MAST_TOP, MAST_Z);
    let iron = paint(IRON, stage);
    // A thicker sleeve, then the slim tube.
    pipe(
        &mut b.body,
        foot - Vec3::Y * 1.5,
        foot + Vec3::Y * 3.,
        0.55,
        0.45,
        8,
        (false, true),
        paint(PLATE, stage),
    );
    pipe(
        &mut b.body,
        foot + Vec3::Y * 3.,
        top,
        0.3,
        0.26,
        8,
        (false, true),
        paint(HULL, stage),
    );
    for y in [12.8f32, 15.2] {
        pipe(
            &mut b.body,
            Vec3::new(0., y, MAST_Z),
            Vec3::new(0., y + 0.25, MAST_Z),
            0.42,
            0.42,
            8,
            (true, true),
            HAZARD,
        );
    }
    // Its head: a cranked housing looking forward, the lens and a lamp on top.
    let head = top + Vec3::new(0., 0.6, 0.);
    obox(
        &mut b.body,
        head,
        Vec3::X * 0.42,
        Vec3::Y * 0.55,
        Vec3::Z * 0.6,
        paint(PLATE, stage),
    );
    pipe(
        &mut b.body,
        head,
        PERISCOPE,
        0.46,
        0.46,
        8,
        (false, true),
        iron,
    );
    pipe(
        &mut b.glow,
        PERISCOPE,
        PERISCOPE - Vec3::Z * 0.05,
        0.4,
        0.4,
        8,
        (false, true),
        VENOM,
    );
    // A green collar under the head, so she reads from every side when dived.
    pipe(
        &mut b.glow,
        top - Vec3::Y * 0.25,
        top + Vec3::Y * 0.05,
        0.5,
        0.5,
        8,
        (true, true),
        VENOM,
    );
    lamp(&mut b.glow, head + Vec3::Y * 0.85, 0.6, LAMP);
    // Two stays down to the dome.
    for x in [-1.8, 1.8] {
        strut(
            &mut b.body,
            top - Vec3::Y * 4.,
            Vec3::new(x, FRAME.deck + 3.2, MAST_Z + 2.),
            0.08,
            iron,
        );
    }
    snorkel(b, stage);
}

/// The snorkel beside the periscope, its cowl turned aft. Battered, the cowl is gone.
fn snorkel(b: &mut Build, stage: u8) {
    let foot = Vec3::new(0.9, FRAME.deck - 0.2 + DOME.y + 0.6, MAST_Z + 1.6);
    let tall = if stage == 0 { 8.5 } else { 5.5 };
    let top = foot + Vec3::Y * tall;
    pipe(
        &mut b.body,
        foot - Vec3::Y * 0.8,
        top,
        0.3,
        0.3,
        6,
        (false, true),
        paint(PLATE, stage),
    );
    if stage == 0 {
        pipe(
            &mut b.body,
            top - Vec3::Y * 0.3,
            top + Vec3::new(0., 0.4, 0.9),
            0.36,
            0.5,
            6,
            (true, true),
            CRIMSON,
        );
    } else {
        flame(&mut b.glow, top, 0.5);
    }
}

/// Her stern: a low whaleback cowl over her screws and a stern lamp.
fn stern(b: &mut Build, stage: u8) {
    let c = Vec3::new(0., FRAME.deck - 0.6, 23.3);
    let r = Vec3::new(3.6, 1.15, 3.6);
    ellipsoid(&mut b.body, c, r, 12, 3, &|i, _| {
        Some(if i % 4 == 1 {
            paint(RUST, stage)
        } else {
            paint(PLATE, stage)
        })
    });
    lamp(
        &mut b.glow,
        Vec3::new(0., FRAME.deck + 0.9, 26.6),
        0.5,
        LAMP,
    );
    for x in [-4.6, 4.6] {
        lamp(&mut b.glow, Vec3::new(x, FRAME.deck + 0.3, -18.), 0.4, LAMP);
    }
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

/// Fires on deck for a battered or wrecked hull, clear of the turrets.
fn battle_damage(b: &mut Build, stage: u8) {
    let d = FRAME.deck;
    let spots: &[(f32, f32)] = if stage >= 2 {
        &[(-3.6, -6.), (3.4, 4.5), (-3.2, 21.), (2., -24.6)]
    } else {
        &[(3.4, 4.5)]
    };
    for &(x, z) in spots {
        slab(
            &mut b.body,
            Vec3::new(x, d, z),
            Vec3::new(1.6, 0.2, 1.6),
            SOOT,
            SOOT,
        );
        flame(
            &mut b.glow,
            Vec3::new(x, d + 0.2, z),
            0.8 + f32::from(stage) * 0.25,
        );
    }
}
