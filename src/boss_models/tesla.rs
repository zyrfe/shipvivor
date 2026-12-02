//! The Tesla Citadel: a stepped capacitor fortress ringed by four copper coil towers on
//! insulator stacks, which charge a band of the sea about her and then discharge it.
use super::kit::*;

pub const FRAME: &Frame = &REGENT;

/// Her deck height.
const D: f32 = 5.8;

/// A coil tower's height to its finial tip, at full scale, above the deck.
const COIL_TIP: f32 = 43.0;
/// The scale of the lesser coils fore and aft.
const SMALL: f32 = 0.72;

/// The finial tips of her coils, where the arcs leap from: fore, the great pair
/// port and starboard, and aft.
pub const COILS: &[Vec3] = &[
    Vec3::new(0.0, D + COIL_TIP * SMALL, -48.0),
    Vec3::new(-10.5, D + COIL_TIP, 12.0),
    Vec3::new(10.5, D + COIL_TIP, 12.0),
    Vec3::new(0.0, D + COIL_TIP * SMALL, 44.0),
];

/// Porcelain of the insulator stacks.
const PORCELAIN: Color = Color::srgb_u8(200, 196, 178);
/// A dim charge colour for coil bands that have gone dark.
const DEAD_COIL: Color = Color::srgb_u8(58, 52, 50);

/// How the model is drawn at one stage of damage.
struct Look {
    stage: u8,
    burn: f32,
    dark: f32,
}

impl Look {
    fn new(stage: u8) -> Self {
        Look {
            stage,
            burn: burnt(stage),
            dark: [0.15, 0.5, 0.85][usize::from(stage.min(2))],
        }
    }
    fn paint(&self, c: Color) -> Color {
        scorched(c, self.burn)
    }
}

pub fn build(b: &mut Build, stage: u8) {
    let look = Look::new(stage);
    hull_and_electrodes(b, &look);
    citadel(b, &look);
    capacitor_banks(b, &look);
    generator_hall(b, &look);
    aft_works(b, &look);
    for (k, &tip) in COILS.iter().enumerate() {
        let s = if k == 1 || k == 2 { 1.0 } else { SMALL };
        coil(b, v(tip.x, D, tip.z), s, k, &look);
    }
    bus_bars(b, &look);
    cranes(b, &look);
    if stage >= 1 {
        damage(b, &look);
    }
}

// ---------------------------------------------------------------------------------
// Small helpers.

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// A flat convex polygon wound to face `out`.
fn face(m: &mut Facets, pts: &[Vec3], out: Vec3, color: Color) {
    let n = (pts[1] - pts[0]).cross(pts[2] - pts[0]);
    let flip = n.dot(out) < 0.;
    for i in 1..pts.len() - 1 {
        if flip {
            m.triangle([pts[0], pts[i + 1], pts[i]], color);
        } else {
            m.triangle([pts[0], pts[i], pts[i + 1]], color);
        }
    }
}

/// A regular `sides`-gon of radius `r` at height `y` about the vertical axis at `c`.
fn polygon(c: Vec3, y: f32, r: f32, sides: usize) -> Vec<Vec3> {
    (0..sides)
        .map(|i| {
            let a = i as f32 * std::f32::consts::TAU / sides as f32;
            v(c.x + a.cos() * r, y, c.z + a.sin() * r)
        })
        .collect()
}

/// A vertical drum of `sides` facets from `y0` to `y1` about `c`, roofed.
fn column(
    m: &mut Facets,
    c: Vec3,
    y0: f32,
    y1: f32,
    r0: f32,
    r1: f32,
    sides: usize,
    wall: Color,
    roof: Color,
) {
    let base = polygon(c, y0, r0, sides);
    prism(m, &base, Vec3::Y * (y1 - y0), r1 / r0, wall, roof);
}

/// A doughnut about the vertical axis at `centre`: `big` round, its tube `small` thick.
/// `gaps` drops every so many segments, for a cap blown open.
fn torus(m: &mut Facets, centre: Vec3, big: f32, small: f32, color: Color, gaps: usize) {
    const N: usize = 16;
    const M: usize = 8;
    let p = |i: usize, j: usize| {
        let (t, f) = (
            i as f32 * std::f32::consts::TAU / N as f32,
            j as f32 * std::f32::consts::TAU / M as f32,
        );
        let r = big + small * f.cos();
        centre + v(t.cos() * r, small * f.sin(), t.sin() * r)
    };
    for i in 0..N {
        if gaps > 0 && i % gaps == 0 {
            // Close the broken ends either side of the gap.
            for (end, sign) in [(i, 1f32), (i + 1, -1f32)] {
                let t = end as f32 * std::f32::consts::TAU / N as f32;
                let ring: Vec<Vec3> = (0..M).map(|j| p(end, j)).collect();
                face(m, &ring, v(-t.sin(), 0., t.cos()) * sign, color);
            }
            continue;
        }
        for j in 0..M {
            let (t, f) = (
                (i as f32 + 0.5) * std::f32::consts::TAU / N as f32,
                (j as f32 + 0.5) * std::f32::consts::TAU / M as f32,
            );
            let out = v(t.cos() * f.cos(), f.sin(), t.sin() * f.cos());
            face(
                m,
                &[p(i, j), p(i + 1, j), p(i + 1, j + 1), p(i, j + 1)],
                out,
                color,
            );
        }
    }
}

/// A burst of fire: a few glowing tongues about `at`, `size` tall.
fn fire(glow: &mut Facets, at: Vec3, size: f32) {
    for k in 0..3 {
        let a = k as f32 * 2.1 + at.x;
        let off = v(a.cos(), 0., a.sin()) * size * 0.35;
        let h = size * (0.7 + 0.3 * hash(k + (at.z * 10.).abs() as u32));
        let r = size * 0.28;
        let foot = at + off;
        let base = [
            foot + v(-r, 0., -r),
            foot + v(r, 0., -r),
            foot + v(r, 0., r),
            foot + v(-r, 0., r),
        ];
        prism(glow, &base, Vec3::Y * h, 0.02, FURNACE, FURNACE);
        let inner = base.map(|p| foot + (p - foot) * 0.5 + Vec3::Y * 0.05);
        prism(glow, &inner, Vec3::Y * h * 0.6, 0.02, WINDOW, WINDOW);
    }
}

/// The half-breadth of her hull plan at `z` (at the boot-top).
fn half_beam(z: f32) -> f32 {
    let plan = outline(FRAME);
    let side: Vec<(f32, f32)> = plan.iter().copied().filter(|p| p.0 >= 0.).collect();
    for w in side.windows(2) {
        let ((x0, z0), (x1, z1)) = (w[0], w[1]);
        if (z0 - z) * (z1 - z) <= 0. && (z1 - z0).abs() > 1e-4 {
            return x0 + (x1 - x0) * (z - z0) / (z1 - z0);
        }
    }
    0.
}

// ---------------------------------------------------------------------------------
// Hull.

/// Her hull, armour ribs, glowing furnace ports, and the electrode plates along her
/// waterline that charge the sea.
fn hull_and_electrodes(b: &mut Build, look: &Look) {
    let paint = HullPaint {
        bottom: ANTIFOUL,
        boot: BOOT,
        sides: look.paint(HULL),
        deck: look.paint(DECK),
    };
    hull(&mut b.body, &outline(FRAME), 4., D, 1.04, &paint);
    for k in 0..25 {
        let z = -66. + k as f32 * 5.5;
        let hb = half_beam(z);
        for s in [-1f32, 1.] {
            // Riveted ribs.
            strut(
                &mut b.body,
                v(s * (hb + 0.1), 1.2, z),
                v(s * (hb * 1.04 + 0.1), D - 0.1, z),
                0.5,
                look.paint(IRON),
            );
            // Electrode plates at the waterline, between the ribs.
            let ze = z + 2.75;
            let he = half_beam(ze) * 1.012 + 0.1;
            let lit = look.stage < 2 || k % 2 == 0;
            let color = if lit { ARC } else { DEAD_COIL };
            let at = |y: f32, dz: f32| v(s * (he + 0.02 * (1.2 - y)), y, ze + dz);
            face(
                &mut b.glow,
                &[at(0.25, -1.6), at(0.25, 1.6), at(0.95, 1.6), at(0.95, -1.6)],
                v(s, 0.02, 0.),
                color,
            );
            // Furnace ports above them on every other bay.
            if k % 2 == 1 && (-50.0..50.0).contains(&ze) {
                let hp = half_beam(ze) * 1.03 + 0.1;
                let at = |y: f32, dz: f32| v(s * (hp + 0.03 * (D - y)), y, ze + dz);
                let port = if hash(k as u32 * 5 + 77) < look.dark {
                    SOOT
                } else {
                    FURNACE
                };
                let m = if port == SOOT {
                    &mut b.body
                } else {
                    &mut b.glow
                };
                face(
                    m,
                    &[at(2.2, -1.1), at(2.2, 1.1), at(3.6, 1.1), at(3.6, -1.1)],
                    v(s, 0.05, 0.),
                    port,
                );
            }
        }
    }
    stripes(
        &mut b.body,
        [
            v(-4.0, D + 0.02, -72.),
            v(4.0, D + 0.02, -72.),
            v(4.0, D + 0.02, -75.),
            v(-4.0, D + 0.02, -75.),
        ],
        Vec3::Y,
        10,
        0.6,
        HAZARD,
        HAZARD_DARK,
    );
}

// ---------------------------------------------------------------------------------
// The citadel.

/// The stepped capacitor citadel amidships-forward, with its lit window banks.
fn citadel(b: &mut Build, look: &Look) {
    let (wall, roof) = (look.paint(PLATE), look.paint(HULL));
    house(
        b,
        v(-6.2, D, -36.0),
        v(6.2, 15.0, 0.0),
        wall,
        roof,
        3,
        look.dark,
    );
    let top2 = if look.stage == 2 { 19.5 } else { 24.0 };
    // The second step overhangs the first, high over the wing turrets, on brackets.
    house(
        b,
        v(-7.6, 15.0, -33.0),
        v(7.6, top2, -4.0),
        look.paint(HULL),
        roof,
        2,
        look.dark,
    );
    face(
        &mut b.body,
        &[
            v(-7.6, 15.0, -33.0),
            v(7.6, 15.0, -33.0),
            v(7.6, 15.0, -4.0),
            v(-7.6, 15.0, -4.0),
        ],
        -Vec3::Y,
        look.paint(IRON),
    );
    for k in 0..6 {
        let z = -31.0 + k as f32 * 5.2;
        for s in [-1f32, 1.] {
            strut(
                &mut b.body,
                v(s * 6.2, 11.5, z),
                v(s * 7.4, 15.0, z),
                0.6,
                look.paint(IRON),
            );
        }
    }
    // A hazard band round the first step.
    for s in [-1f32, 1.] {
        stripes(
            &mut b.body,
            [
                v(s * 6.2, 13.9, -35.8),
                v(s * 6.2, 13.9, -0.2),
                v(s * 6.2, 14.9, -0.2),
                v(s * 6.2, 14.9, -35.8),
            ],
            v(s, 0., 0.),
            18,
            0.6,
            HAZARD,
            HAZARD_DARK,
        );
    }
    if look.stage == 2 {
        return;
    }
    house(
        b,
        v(-5.4, top2, -29.0),
        v(5.4, 33.0, -9.0),
        wall,
        roof,
        3,
        look.dark,
    );
    // The great window bank on her brow.
    for k in 0..3 {
        let x = -1.8 + k as f32 * 1.8;
        face(
            &mut b.glow,
            &[
                v(x - 0.55, 25.0, -29.06),
                v(x + 0.55, 25.0, -29.06),
                v(x + 0.55, 31.8, -29.06),
                v(x - 0.55, 31.8, -29.06),
            ],
            -Vec3::Z,
            WINDOW,
        );
    }
    // The crown: a control house under masts, stacks and a pair of spark balls.
    let crown_top = if look.stage == 1 { 35.0 } else { 38.0 };
    house(
        b,
        v(-2.8, 33.0, -24.0),
        v(2.8, crown_top, -14.0),
        look.paint(IRON),
        roof,
        1,
        look.dark * 0.5,
    );
    for (x, z, h) in [(-1.6, -21.0, 7.0), (1.6, -17.0, 5.0), (0.0, -22.0, 9.5)] {
        if look.stage == 1 && x > 1. {
            continue;
        }
        strut(
            &mut b.body,
            v(x, crown_top, z),
            v(x, crown_top + h, z),
            0.3,
            look.paint(IRON),
        );
        lamp(&mut b.glow, v(x, crown_top + 0.2 + h, z), 0.7, LAMP);
    }
    stack(
        &mut b.body,
        v(-2.6, 33.0, -11.0),
        6.5,
        1.05,
        look.paint(HULL),
        look.paint(RUST),
    );
    stack(
        &mut b.body,
        v(2.6, 33.0, -11.0),
        6.5,
        1.05,
        look.paint(HULL),
        look.paint(RUST),
    );
    for x in [-3.2f32, 3.2] {
        let foot = v(x * 1.3, 33.0, -26.5);
        column(
            &mut b.body,
            foot,
            33.0,
            36.0,
            0.5,
            0.4,
            8,
            PORCELAIN,
            PORCELAIN,
        );
        lamp(&mut b.glow, foot + Vec3::Y * 4.0, 2.2, ARC);
    }
}

/// Rows of capacitor drums on the citadel's terraces, their insulated tops lit with
/// stored charge.
fn capacitor_banks(b: &mut Build, look: &Look) {
    let rows: [(f32, f32, f32, usize); 3] = [
        (15.0, -34.6, 3.6, 4),
        (15.0, -2.0, 3.6, 4),
        (24.0, -6.6, 3.4, 4),
    ];
    for (k, &(y, z, step, n)) in rows.iter().enumerate() {
        if look.stage == 2 && k == 2 {
            continue;
        }
        for i in 0..n {
            let x = (i as f32 - (n - 1) as f32 / 2.) * step;
            capacitor(b, v(x, y, z), 1.05, 3.2, (k * 7 + i) as u32, look);
        }
    }
}

/// One capacitor: an iron can with a porcelain bushing and a glowing charge cap.
fn capacitor(b: &mut Build, foot: Vec3, r: f32, h: f32, seed: u32, look: &Look) {
    column(
        &mut b.body,
        foot,
        foot.y,
        foot.y + h,
        r,
        r,
        10,
        look.paint(IRON),
        look.paint(PLATE),
    );
    column(
        &mut b.body,
        foot,
        foot.y + h * 0.3,
        foot.y + h * 0.4,
        r + 0.12,
        r + 0.12,
        10,
        look.paint(COPPER),
        look.paint(COPPER),
    );
    column(
        &mut b.body,
        foot,
        foot.y + h,
        foot.y + h + 0.8,
        r * 0.45,
        r * 0.35,
        8,
        PORCELAIN,
        PORCELAIN,
    );
    let lit = look.stage == 0 || hash(seed + 300) > look.dark * 0.8;
    let charge = if lit { ARC } else { DEAD_COIL };
    let m = if lit { &mut b.glow } else { &mut b.body };
    column(
        m,
        foot,
        foot.y + h + 0.8,
        foot.y + h + 1.3,
        r * 0.5,
        r * 0.5,
        8,
        charge,
        charge,
    );
}

/// The generator hall between the great coils: furnace-lit turbine sheds.
fn generator_hall(b: &mut Build, look: &Look) {
    let (wall, roof) = (look.paint(PLATE), look.paint(RUST_DARK));
    house(
        b,
        v(-6.0, D, 3.0),
        v(6.0, 14.0, 25.0),
        wall,
        roof,
        2,
        look.dark,
    );
    // A gabled turbine shed on top, glowing at its ends.
    let (y0, y1) = (14.0, 18.5);
    for (x0, x1) in [(-5.0f32, 0.0f32), (0.0, 5.0)] {
        let xm = (x0 + x1) / 2.;
        let roofc = look.paint(RUST);
        face(
            &mut b.body,
            &[
                v(x0, y0, 4.0),
                v(x0, y0, 24.0),
                v(xm, y1, 24.0),
                v(xm, y1, 4.0),
            ],
            v(-1., 1., 0.),
            roofc,
        );
        face(
            &mut b.body,
            &[
                v(x1, y0, 4.0),
                v(x1, y0, 24.0),
                v(xm, y1, 24.0),
                v(xm, y1, 4.0),
            ],
            v(1., 1., 0.),
            roofc,
        );
        for (z, out) in [(4.0f32, -1f32), (24.0, 1.)] {
            face(
                &mut b.body,
                &[v(x0, y0, z), v(x1, y0, z), v(xm, y1, z)],
                v(0., 0., out),
                wall,
            );
            let lift = out * 0.06;
            let glow = if look.stage == 2 { SOOT } else { FURNACE };
            let m = if look.stage == 2 {
                &mut b.body
            } else {
                &mut b.glow
            };
            face(
                m,
                &[
                    v(x0 + 1.0, y0 + 0.3, z + lift),
                    v(x1 - 1.0, y0 + 0.3, z + lift),
                    v(xm, y1 - 1.2, z + lift),
                ],
                v(0., 0., out),
                glow,
            );
        }
    }
    // Furnace doors along the hall's flanks.
    for s in [-1f32, 1.] {
        for k in 0..4 {
            let z = 6.0 + k as f32 * 5.0;
            let lift = s * 0.06;
            face(
                &mut b.glow,
                &[
                    v(s * 6.0 + lift, D + 0.2, z),
                    v(s * 6.0 + lift, D + 0.2, z + 2.6),
                    v(s * 6.0 + lift, D + 2.8, z + 2.6),
                    v(s * 6.0 + lift, D + 2.8, z),
                ],
                v(s, 0., 0.),
                FURNACE,
            );
        }
    }
}

/// The works abaft the hall: a transformer house before the aft coil.
fn aft_works(b: &mut Build, look: &Look) {
    house(
        b,
        v(-4.6, D, 27.0),
        v(4.6, 12.5, 37.0),
        look.paint(PLATE),
        look.paint(HULL),
        2,
        look.dark,
    );
    for x in [-2.2f32, 2.2] {
        capacitor(b, v(x, 12.5, 32.0), 1.0, 2.6, (x * 10.).abs() as u32, look);
    }
}

// ---------------------------------------------------------------------------------
// The coils.

/// A coil tower standing on `foot`, scaled by `s`: an armoured footing, a stack of
/// porcelain insulators, a copper coil banded with charge, a toroid cap and a finial.
fn coil(b: &mut Build, foot: Vec3, s: f32, k: usize, look: &Look) {
    let c = foot;
    let y = |h: f32| foot.y + h * s;
    let iron = look.paint(IRON);
    // Footing and its splayed legs.
    tier(
        &mut b.body,
        foot,
        v(8.6 * s, 4.0 * s, 8.6 * s),
        0.8,
        look.paint(PLATE),
        look.paint(HULL),
    );
    for i in 0..4 {
        let a = (i as f32 + 0.5) * std::f32::consts::FRAC_PI_2;
        let d = v(a.cos(), 0., a.sin());
        strut(
            &mut b.body,
            c + d * 3.6 * s + Vec3::Y * 3.6 * s,
            v(c.x, y(15.0), c.z) + d * 2.3 * s,
            0.6 * s,
            iron,
        );
    }
    stripes(
        &mut b.body,
        [
            v(c.x - 2.2 * s, y(0.0), c.z - 4.31 * s),
            v(c.x + 2.2 * s, y(0.0), c.z - 4.31 * s),
            v(c.x + 2.0 * s, y(1.6), c.z - 4.15 * s),
            v(c.x - 2.0 * s, y(1.6), c.z - 4.15 * s),
        ],
        v(0., 0.25, -1.),
        6,
        0.5,
        HAZARD,
        HAZARD_DARK,
    );
    // The insulator stack.
    column(
        &mut b.body,
        c,
        y(4.0),
        y(14.5),
        1.2 * s,
        1.2 * s,
        10,
        iron,
        iron,
    );
    for j in 0..7 {
        let h = 4.8 + j as f32 * 1.4;
        column(
            &mut b.body,
            c,
            y(h),
            y(h + 0.55),
            2.3 * s,
            2.0 * s,
            12,
            PORCELAIN,
            PORCELAIN,
        );
    }
    // The coil: copper wound over an iron former, banded with glowing charge.
    column(
        &mut b.body,
        c,
        y(14.5),
        y(15.5),
        3.3 * s,
        3.1 * s,
        12,
        iron,
        iron,
    );
    column(
        &mut b.body,
        c,
        y(15.5),
        y(34.0),
        2.8 * s,
        2.6 * s,
        12,
        look.paint(COPPER),
        look.paint(COPPER),
    );
    for j in 0..9 {
        let h = 16.6 + j as f32 * 1.95;
        let r = (2.8 - 0.2 * (h - 15.5) / 18.5) * s + 0.14;
        let dead = look.stage >= 1
            && hash((k * 31 + j) as u32) < [0.0, 0.3, 0.55][usize::from(look.stage.min(2))];
        let m = if dead { &mut b.body } else { &mut b.glow };
        column(
            m,
            c,
            y(h),
            y(h + 0.95),
            r,
            r,
            12,
            if dead { DEAD_COIL } else { ARC },
            if dead { DEAD_COIL } else { ARC },
        );
    }
    // Neck, toroid and finial.
    column(
        &mut b.body,
        c,
        y(34.0),
        y(36.4),
        2.6 * s,
        1.0 * s,
        12,
        iron,
        iron,
    );
    let gaps = if look.stage == 2 { 4 } else { 0 };
    torus(
        &mut b.body,
        v(c.x, y(37.0), c.z),
        4.0 * s,
        1.15 * s,
        look.paint(PLATE_LIGHT),
        gaps,
    );
    let under = v(c.x, y(37.0) - 1.16 * s, c.z);
    ring_glow(&mut b.glow, under, 3.2 * s, 4.8 * s);
    column(
        &mut b.body,
        c,
        y(36.4),
        y(38.6),
        1.0 * s,
        0.7 * s,
        10,
        iron,
        iron,
    );
    tube(
        &mut b.body,
        v(c.x, y(38.6), c.z),
        v(c.x, y(COIL_TIP), c.z),
        0.45 * s,
        0.08 * s,
        look.paint(BRASS),
    );
    lamp(&mut b.glow, v(c.x, y(COIL_TIP), c.z), 1.3 * s, ARC);
    lamp(&mut b.glow, v(c.x, y(39.6), c.z), 1.1 * s, ARC);
}

/// A glowing ring under a toroid, facing down: the charge pooling on the cap.
fn ring_glow(glow: &mut Facets, centre: Vec3, r0: f32, r1: f32) {
    let n = 16;
    for i in 0..n {
        let (a, b) = (
            i as f32 * std::f32::consts::TAU / n as f32,
            (i + 1) as f32 * std::f32::consts::TAU / n as f32,
        );
        let (da, db) = (v(a.cos(), 0., a.sin()), v(b.cos(), 0., b.sin()));
        face(
            glow,
            &[
                centre + da * r0,
                centre + da * r1,
                centre + db * r1,
                centre + db * r0,
            ],
            -Vec3::Y,
            ARC,
        );
    }
}

/// Copper bus bars carrying charge from the citadel up to the great coils.
fn bus_bars(b: &mut Build, look: &Look) {
    let copper = look.paint(COPPER);
    for s in [-1f32, 1.] {
        let from = v(s * 7.6, 20.0, -6.0);
        let to = v(s * 9.0, 19.0, 9.5);
        if look.stage == 2 && s > 0. {
            strut(
                &mut b.body,
                from,
                from.lerp(to, 0.4) - Vec3::Y * 2.0,
                0.7,
                copper,
            );
            continue;
        }
        strut(&mut b.body, from, to, 0.7, copper);
        for t in [0.33, 0.66] {
            let p = from.lerp(to, t);
            tube(
                &mut b.body,
                p - Vec3::Y * 0.6,
                p + Vec3::Y * 0.6,
                0.6,
                0.6,
                PORCELAIN,
            );
        }
        // Down-leads from the hall roof to the fore and aft coils.
        let (fore, aft) = (
            v(s * 1.6, 14.0 + (s + 1.) * 0.5, -36.0),
            v(s * 1.6, 14.0, 37.0),
        );
        strut(&mut b.body, fore, v(s * 1.6, 16.5, -44.5), 0.45, copper);
        strut(&mut b.body, aft, v(s * 1.6, 15.5, 40.5), 0.45, copper);
    }
}

/// Dockyard cranes at her bow and stern quarter.
fn cranes(b: &mut Build, look: &Look) {
    let paint = look.paint(HAZARD);
    let (bow, stern) = (v(4.2, D, -72.0), v(-8.5, D, 60.0));
    if look.stage == 2 {
        // Toppled: the tower stump and the jib lying across the deck.
        lattice(&mut b.body, bow, bow + Vec3::Y * 5.0, 1.6, look.paint(RUST));
        lattice(
            &mut b.body,
            bow + v(0., 5.0, 0.),
            v(-3.0, D + 1.0, -82.0),
            1.0,
            look.paint(RUST),
        );
        lattice(
            &mut b.body,
            stern,
            stern + Vec3::Y * 5.0,
            1.6,
            look.paint(RUST),
        );
        return;
    }
    crane(&mut b.body, bow, v(1., 0., -0.6), 13.0, 13.0, paint);
    let toward = if look.stage == 1 {
        v(-1., 0., -1.2)
    } else {
        v(-1., 0., 0.4)
    };
    crane(&mut b.body, stern, toward, 15.0, 14.0, paint);
    lamp(&mut b.glow, bow + Vec3::Y * 13.6, 0.7, LAMP);
    lamp(&mut b.glow, stern + Vec3::Y * 15.6, 0.7, LAMP);
}

// ---------------------------------------------------------------------------------
// Damage.

/// Fires in the breaks.
fn damage(b: &mut Build, look: &Look) {
    if look.stage == 1 {
        fire(&mut b.glow, v(1.0, 35.0, -19.0), 3.4);
        fire(&mut b.glow, v(-6.5, 24.0, -20.0), 3.0);
        fire(&mut b.glow, v(4.4, 15.1, 14.0), 2.8);
        fire(&mut b.glow, v(0.0, 33.0, -27.5), 2.4);
        fire(&mut b.glow, v(-12.0, D, -10.0), 2.4);
        return;
    }
    for (x, y, z, s) in [
        (0.0, 19.5, -24.0, 4.2),
        (-2.6, 19.5, -14.0, 3.6),
        (3.0, 19.5, -9.0, 3.0),
        (-3.0, 15.0, -33.0, 3.0),
        (2.6, 18.5, 14.0, 3.4),
        (-3.0, 14.0, 21.0, 2.8),
        (0.0, 12.5, 31.0, 2.6),
        (-12.0, D, -12.0, 2.4),
        (9.0, D, 40.0, 2.2),
        (2.0, D, -66.0, 2.0),
    ] {
        fire(&mut b.glow, v(x, y, z), s);
    }
}
