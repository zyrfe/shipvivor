//! The Mine Mother: a broad, riveted minelaying mothership. An armoured casemate
//! amidships carries racks of scarlet spiked mines and two great coil-sprung mine
//! throwers; mine rails run down both quarters to hooded chutes over her stern.
use super::kit::*;

pub const FRAME: &Frame = &COMMODORE;

/// The mouths of her two stern chutes, port then starboard, where her mines drop into
/// the sea.
pub const DROPS: &[Vec3] = &[Vec3::new(-3.75, 1.0, 29.0), Vec3::new(3.75, 1.0, 29.0)];

const D: f32 = 3.3;
/// The casemate roof.
const ROOF: f32 = D + 5.6;
/// The rails and chutes run this far out from her centreline.
const RAIL_X: f32 = 3.75;
const SCARLET: Color = Color::srgb_u8(206, 30, 28);

/// Her own blunt, broad-sterned hull plan, bow first.
const PLAN: [(f32, f32); 15] = [
    (0., -32.),
    (2.4, -27.5),
    (4.6, -21.),
    (5.9, -13.),
    (6.3, -5.),
    (6.3, 12.),
    (6.1, 21.),
    (5.6, 27.4),
    (-5.6, 27.4),
    (-6.1, 21.),
    (-6.3, 12.),
    (-6.3, -5.),
    (-5.9, -13.),
    (-4.6, -21.),
    (-2.4, -27.5),
];

/// How a stage looks: paint burnt, windows dark, pieces lost.
struct Look {
    stage: usize,
    burn: f32,
    dark: f32,
}

impl Look {
    fn new(stage: u8) -> Self {
        let stage = usize::from(stage.min(2));
        Look {
            stage,
            burn: burnt(stage as u8),
            dark: [0.2, 0.5, 0.85][stage],
        }
    }

    /// The paint `c` as burnt as this stage.
    fn c(&self, c: Color) -> Color {
        scorched(c, self.burn)
    }

    /// Whether the piece hashed by `seed` has been knocked off by this stage.
    fn lost(&self, seed: u32) -> bool {
        hash(seed) < [0., 0.3, 0.75][self.stage]
    }
}

/// Draws the Mine Mother at `stage`: 0 sound, 1 battered, 2 wrecked.
pub fn build(b: &mut Build, stage: u8) {
    let l = Look::new(stage);
    hull_plating(b, &l);
    citadel(b, &l);
    upperworks(b, &l);
    for side in [-1., 1.] {
        thrower(b, &l, side);
        roof_rack(b, &l, side);
        mine_rail(b, &l, side);
        chute(b, &l, side);
        small_crane(b, &l, side);
    }
    lamps(b, &l);
    if l.stage == 2 {
        wreckage(b);
    }
}

// ---------------------------------------------------------------------------------
// Hull.

/// Her hull, armour plates down the flanks and hazard bands at the bow and stern.
fn hull_plating(b: &mut Build, l: &Look) {
    let paint = HullPaint {
        bottom: ANTIFOUL,
        boot: BOOT,
        sides: l.c(HULL),
        deck: l.c(DECK),
    };
    hull(&mut b.body, &PLAN, 3.0, D, 1.0, &paint);
    for (n, side) in [-1f32, 1.].into_iter().enumerate() {
        for i in 0..8u32 {
            let seed = i * 31 + n as u32 * 7 + 3;
            if l.stage > 0 && l.lost(seed) {
                continue;
            }
            let color = if hash(seed + 1) < 0.35 {
                RUST_DARK
            } else {
                PLATE
            };
            let at = Vec3::new(side * 6.42, 1.75, -4. + i as f32 * 2. + 1.);
            obox(
                &mut b.body,
                at,
                Vec3::X * 0.12,
                Vec3::Y * 1.15,
                Vec3::Z * 0.92,
                l.c(color),
            );
            windows(
                &mut b.glow,
                at + Vec3::new(side * 0.12, 0.4, 0.),
                Vec3::Z,
                Vec3::X * side,
                1,
                0.45,
                0.4,
                l.dark,
                WINDOW,
            );
        }
        for (p, q, bands) in [
            ((2.4, -27.5), (4.6, -21.), 5),
            ((4.6, -21.), (5.9, -13.), 6),
        ] {
            flank_stripes(b, l, side, p, q, bands);
        }
        flank_stripes(b, l, side, (6.1, 21.), (5.6, 27.4), 5);
    }
    let t = 27.42;
    stripes(
        &mut b.body,
        [
            Vec3::new(-5.45, 0.4, t),
            Vec3::new(5.45, 0.4, t),
            Vec3::new(5.45, 2.9, t),
            Vec3::new(-5.45, 2.9, t),
        ],
        Vec3::Z,
        12,
        0.5,
        l.c(HAZARD),
        l.c(HAZARD_DARK),
    );
}

/// Hazard bands painted on her flank between the plan points `p` and `q`.
fn flank_stripes(b: &mut Build, l: &Look, side: f32, p: (f32, f32), q: (f32, f32), bands: usize) {
    let (p, q) = (
        Vec3::new(side * p.0, 0.5, p.1),
        Vec3::new(side * q.0, 0.5, q.1),
    );
    let (a, c) = (p.lerp(q, 0.03), p.lerp(q, 0.97));
    let run = c - a;
    let mut out = Vec3::new(run.z, 0., -run.x).normalize();
    if out.x * side < 0. {
        out = -out;
    }
    let up = Vec3::Y * 2.4;
    stripes(
        &mut b.body,
        [a, c, c + up, a + up],
        out,
        bands,
        0.6,
        l.c(HAZARD),
        l.c(HAZARD_DARK),
    );
}

// ---------------------------------------------------------------------------------
// Citadel and upperworks.

/// The armoured casemate amidships, its foot banded and its aft mine doors lit.
fn citadel(b: &mut Build, l: &Look) {
    house(
        b,
        Vec3::new(-4.3, D, -9.4),
        Vec3::new(4.3, ROOF, 5.8),
        l.c(PLATE),
        l.c(DECK),
        3,
        l.dark,
    );
    for side in [-1f32, 1.] {
        let x = side * 4.3;
        stripes(
            &mut b.body,
            [
                Vec3::new(x, D, -9.3),
                Vec3::new(x, D, 5.7),
                Vec3::new(x, D + 0.6, 5.7),
                Vec3::new(x, D + 0.6, -9.3),
            ],
            Vec3::X * side,
            18,
            0.6,
            l.c(HAZARD),
            l.c(HAZARD_DARK),
        );
        // A brow of armour along the roof edge.
        obox(
            &mut b.body,
            Vec3::new(side * 4.1, ROOF + 0.2, -1.8),
            Vec3::X * 0.22,
            Vec3::Y * 0.25,
            Vec3::Z * 7.55,
            l.c(RUST_DARK),
        );
        // The mine door the rail runs out of.
        let door = Vec3::new(side * RAIL_X, D + 1.0, 5.9);
        obox(
            &mut b.body,
            door,
            Vec3::X * 0.95,
            Vec3::Y * 1.0,
            Vec3::Z * 0.12,
            l.c(IRON),
        );
        let g = door + Vec3::Z * 0.14;
        let glow = if l.stage == 2 { FURNACE } else { LAMP };
        face(
            &mut b.glow,
            [
                g + Vec3::new(-0.7, -1.0, 0.),
                g + Vec3::new(0.7, -1.0, 0.),
                g + Vec3::new(0.7, 0.75, 0.),
                g + Vec3::new(-0.7, 0.75, 0.),
            ],
            Vec3::Z,
            glow,
        );
    }
}

/// The tier, bridge, mast and funnels on the casemate roof, or their stumps.
fn upperworks(b: &mut Build, l: &Look) {
    let base = [
        Vec3::new(-2.5, ROOF, -8.0),
        Vec3::new(2.5, ROOF, -8.0),
        Vec3::new(2.5, ROOF, 4.6),
        Vec3::new(-2.5, ROOF, 4.6),
    ];
    if l.stage == 2 {
        prism(
            &mut b.body,
            &base,
            Vec3::Y * 1.3,
            0.9,
            l.c(PLATE),
            l.c(SOOT),
        );
        for x in [-1.35, 1.35] {
            funnel(
                &mut b.body,
                Vec3::new(x, ROOF + 1.2, 1.4),
                Vec3::Y,
                2.2,
                0.95,
                l.c(HULL),
                l.c(CRIMSON),
            );
            tube(
                &mut b.glow,
                Vec3::new(x, ROOF + 3.3, 1.4),
                Vec3::new(x, ROOF + 3.45, 1.4),
                0.7,
                0.7,
                FURNACE,
            );
        }
        slab(
            &mut b.body,
            Vec3::new(0.3, ROOF + 1.2, -5.6),
            Vec3::new(3.2, 1.4, 2.6),
            l.c(PLATE),
            l.c(SOOT),
        );
        return;
    }
    let tier = ROOF + 2.6;
    prism(
        &mut b.body,
        &base,
        Vec3::Y * 2.6,
        0.82,
        l.c(PLATE),
        l.c(DECK),
    );
    house(
        b,
        Vec3::new(-2.0, tier, -7.0),
        Vec3::new(2.0, tier + 3.1, -3.6),
        l.c(PLATE_LIGHT),
        l.c(IRON),
        2,
        l.dark,
    );
    // Bridge wings and a lit bridge band.
    obox(
        &mut b.body,
        Vec3::new(0., tier + 2.6, -6.2),
        Vec3::X * 3.7,
        Vec3::Y * 0.18,
        Vec3::Z * 0.8,
        l.c(IRON),
    );
    let mast = Vec3::new(0., tier + 3.1, -5.3);
    let lean = if l.stage == 1 {
        Vec3::new(1.6, -0.4, 1.2)
    } else {
        Vec3::ZERO
    };
    let head = mast + Vec3::Y * 7. + lean;
    lattice(&mut b.body, mast, head, 0.8, l.c(IRON));
    strut(
        &mut b.body,
        head - Vec3::Y * 1.4 - Vec3::X * 2.2,
        head - Vec3::Y * 1.4 + Vec3::X * 2.2,
        0.16,
        l.c(IRON),
    );
    lamp(&mut b.glow, head + Vec3::Y * 0.3, 0.7, LAMP);
    for (k, x) in [-1.35f32, 1.35].into_iter().enumerate() {
        let tilt = l.stage == 1 && k == 1;
        let dir = if tilt {
            Vec3::new(0.38, 0.9, 0.22).normalize()
        } else {
            Vec3::Y
        };
        let h = if tilt { 6.5 } else { 8.5 };
        funnel(
            &mut b.body,
            Vec3::new(x, tier, 1.4),
            dir,
            h,
            0.95,
            l.c(HULL),
            l.c(SCARLET),
        );
    }
}

/// A funnel from `foot` along `dir`, `h` long and `r` round, banded near its lip.
fn funnel(m: &mut Facets, foot: Vec3, dir: Vec3, h: f32, r: f32, paint: Color, band: Color) {
    let top = foot + dir * h;
    let lip = foot + dir * (h * 0.78);
    let band_top = foot + dir * (h * 0.9);
    tube(m, foot, lip, r * 1.05, r, paint);
    tube(m, lip, band_top, r, r, band);
    tube(m, band_top, top, r, r * 0.97, paint);
    tube(
        m,
        top - dir * 0.05,
        top + dir * 0.01,
        r * 0.8,
        r * 0.8,
        SOOT,
    );
}

// ---------------------------------------------------------------------------------
// Mines and how she lays them.

/// A great coil-sprung mine thrower on her `side` of the casemate roof: a glowing coil
/// drum at the shoulder and a hazard-striped arm cocked outboard with a mine in its cup.
fn thrower(b: &mut Build, l: &Look, side: f32) {
    let (y, z) = (ROOF + 1.3, -1.6);
    drum(
        &mut b.body,
        Vec3::new(side * 2.8, y, z),
        Vec3::new(side * 5.0, y, z),
        1.2,
        l.c(IRON),
    );
    for k in 0..4 {
        let x = side * (3.2 + k as f32 * 0.5);
        tube(
            &mut b.glow,
            Vec3::new(x - side * 0.1, y, z),
            Vec3::new(x + side * 0.1, y, z),
            1.27,
            1.27,
            FURNACE,
        );
    }
    tube(
        &mut b.glow,
        Vec3::new(side * 5.0, y, z),
        Vec3::new(side * 5.07, y, z),
        0.75,
        0.75,
        FURNACE,
    );
    obox(
        &mut b.body,
        Vec3::new(side * 3.9, ROOF + 0.4, z),
        Vec3::X * 1.0,
        Vec3::Y * 0.4,
        Vec3::Z * 1.3,
        l.c(PLATE),
    );
    let shoulder = Vec3::new(side * 4.0, y, z);
    let mut elbow = Vec3::new(side * 6.4, y + 6.4, z + 1.8);
    let mut tip = Vec3::new(side * 9.2, y + 7.6, z - 3.6);
    let mut holds = true;
    match (l.stage, side > 0.) {
        (1, true) => tip = Vec3::new(side * 8.8, y + 3.2, z - 2.2),
        (2, false) => {
            elbow = shoulder.lerp(elbow, 0.5);
            tip = elbow;
            holds = false;
        }
        (2, true) => {
            elbow = Vec3::new(side * 7.0, y + 1.2, z + 2.0);
            tip = Vec3::new(side * 8.2, D - 0.4, z + 4.6);
            holds = false;
        }
        _ => {}
    }
    beam(&mut b.body, shoulder, elbow, 0.9, 0.9, l.c(PLATE));
    let ram = Vec3::new(side * 3.1, ROOF + 0.8, z + 2.0);
    strut(
        &mut b.body,
        ram,
        ram.lerp(shoulder.lerp(elbow, 0.55), 0.55),
        0.36,
        l.c(IRON),
    );
    strut(
        &mut b.body,
        ram.lerp(shoulder.lerp(elbow, 0.55), 0.5),
        shoulder.lerp(elbow, 0.55),
        0.2,
        l.c(PALE),
    );
    if tip == elbow {
        flames(&mut b.glow, elbow, 1.2, 40 + side as u32);
        return;
    }
    drum(
        &mut b.body,
        elbow - Vec3::Z * 0.6,
        elbow + Vec3::Z * 0.6,
        0.6,
        l.c(IRON),
    );
    tube(
        &mut b.glow,
        elbow - Vec3::Z * 0.15,
        elbow + Vec3::Z * 0.15,
        0.66,
        0.66,
        FURNACE,
    );
    for k in 0..4 {
        let (p, q) = (
            elbow.lerp(tip, k as f32 / 4.),
            elbow.lerp(tip, (k + 1) as f32 / 4.),
        );
        let color = if k % 2 == 0 { HAZARD } else { HAZARD_DARK };
        beam(&mut b.body, p, q, 0.7, 0.7, l.c(color));
    }
    if holds {
        let cup = tip + Vec3::Y * 0.3;
        prism(
            &mut b.body,
            &ring(cup, 0.5, 6),
            Vec3::Y * 0.5,
            1.6,
            l.c(IRON),
            l.c(IRON),
        );
        mine(b, l, cup + Vec3::Y * 1.2, 0.85, true);
    }
}

/// The double-tiered mine racks along her `side` of the casemate roof.
fn roof_rack(b: &mut Build, l: &Look, side: f32) {
    let x = side * 3.45;
    for (n, (z0, z1)) in [(-9.0f32, -3.2f32), (0.0, 5.5)].into_iter().enumerate() {
        for dx in [-0.55, 0.55] {
            strut(
                &mut b.body,
                Vec3::new(x + dx, ROOF + 0.25, z0),
                Vec3::new(x + dx, ROOF + 0.25, z1),
                0.14,
                l.c(IRON),
            );
            strut(
                &mut b.body,
                Vec3::new(x + dx, ROOF + 2.1, z0),
                Vec3::new(x + dx, ROOF + 2.1, z1),
                0.1,
                l.c(IRON),
            );
            for z in [z0, z1] {
                strut(
                    &mut b.body,
                    Vec3::new(x + dx, ROOF - 0.2, z),
                    Vec3::new(x + dx, ROOF + 2.15, z),
                    0.14,
                    l.c(IRON),
                );
            }
        }
        let count = ((z1 - z0) / 1.1) as usize;
        for i in 0..count {
            let seed = (i * 13 + n * 101) as u32 + if side > 0. { 500 } else { 0 };
            if !l.lost(seed) {
                mine(
                    b,
                    l,
                    Vec3::new(x, ROOF + 0.62, z0 + 0.55 + i as f32 * 1.1),
                    0.48,
                    i % 2 == 0,
                );
            }
            if i + 1 < count && !l.lost(seed + 9) {
                mine(
                    b,
                    l,
                    Vec3::new(x, ROOF + 1.47, z0 + 1.1 + i as f32 * 1.1),
                    0.48,
                    false,
                );
            }
        }
    }
}

/// A mine rail down her `side` quarter from the casemate's mine door to the stern
/// chute, lined in hazard yellow and loaded with mines on trolleys.
fn mine_rail(b: &mut Build, l: &Look, side: f32) {
    let x = side * RAIL_X;
    for dx in [-0.42, 0.42] {
        strut(
            &mut b.body,
            Vec3::new(x + dx, D + 0.06, 5.8),
            Vec3::new(x + dx, D + 0.06, 27.2),
            0.18,
            l.c(PLATE_LIGHT),
        );
    }
    for dx in [-0.72f32, 0.72] {
        let (a, c) = (
            Vec3::new(x + dx - 0.07, D + 0.02, 5.9),
            Vec3::new(x + dx + 0.07, D + 0.02, 20.6),
        );
        face(
            &mut b.body,
            [a, Vec3::new(c.x, a.y, a.z), c, Vec3::new(a.x, a.y, c.z)],
            Vec3::Y,
            l.c(HAZARD),
        );
    }
    for i in 0..15 {
        obox(
            &mut b.body,
            Vec3::new(x, D + 0.04, 6.4 + i as f32),
            Vec3::X * 0.6,
            Vec3::Y * 0.05,
            Vec3::Z * 0.12,
            l.c(IRON),
        );
    }
    for i in 0..10u32 {
        let z = 7.1 + i as f32 * 1.4;
        let seed = i * 17 + if side > 0. { 900 } else { 0 };
        if l.lost(seed) {
            continue;
        }
        obox(
            &mut b.body,
            Vec3::new(x, D + 0.3, z),
            Vec3::X * 0.5,
            Vec3::Y * 0.12,
            Vec3::Z * 0.4,
            l.c(RUST_DARK),
        );
        mine(b, l, Vec3::new(x, D + 0.95, z), 0.52, i % 2 == 0);
    }
}

/// The hooded chute over her stern on her `side`: the rail runs out of a lit hood,
/// along the deck and steeply down over the transom to its mouth.
fn chute(b: &mut Build, l: &Look, side: f32) {
    let x = side * RAIL_X;
    let start = Vec3::new(x, D + 0.12, 21.6);
    let edge = Vec3::new(x, D + 0.12, 27.3);
    let mouth = DROPS[usize::from(side > 0.)];
    for (a, c) in [(start, edge), (edge, mouth)] {
        beam(&mut b.body, a, c, 1.4, 0.18, l.c(IRON));
    }
    for dx in [-0.74, 0.74] {
        let off = Vec3::new(dx, 0.42, 0.);
        beam(
            &mut b.body,
            start + off,
            edge + off,
            0.14,
            0.84,
            l.c(HAZARD_DARK),
        );
        for k in 0..4 {
            let (p, q) = (
                edge.lerp(mouth, k as f32 / 4.),
                edge.lerp(mouth, (k + 1) as f32 / 4.),
            );
            let color = if k % 2 == 0 { HAZARD } else { HAZARD_DARK };
            beam(&mut b.body, p + off, q + off, 0.14, 0.84, l.c(color));
        }
    }
    strut(
        &mut b.body,
        Vec3::new(x, 0.6, 27.4),
        edge.lerp(mouth, 0.55) - Vec3::Y * 0.2,
        0.3,
        l.c(IRON),
    );
    // The hood the rail runs into, lit red within.
    block(
        &mut b.body,
        Vec3::new(x - 1.05, D, 20.0),
        Vec3::new(x + 1.05, D + 2.3, 22.0),
        l.c(PLATE),
        l.c(IRON),
    );
    stripes(
        &mut b.body,
        [
            Vec3::new(x - 0.98, D + 1.6, 22.0),
            Vec3::new(x + 0.98, D + 1.6, 22.0),
            Vec3::new(x + 0.98, D + 2.2, 22.0),
            Vec3::new(x - 0.98, D + 2.2, 22.0),
        ],
        Vec3::Z,
        6,
        0.5,
        l.c(HAZARD),
        l.c(HAZARD_DARK),
    );
    let g = Vec3::new(x, D, 22.04);
    face(
        &mut b.glow,
        [
            g + Vec3::new(-0.7, 0.2, 0.),
            g + Vec3::new(0.7, 0.2, 0.),
            g + Vec3::new(0.7, 1.4, 0.),
            g + Vec3::new(-0.7, 1.4, 0.),
        ],
        Vec3::Z,
        if l.stage == 2 { FURNACE } else { LAMP },
    );
    lamp(&mut b.glow, mouth + Vec3::Y * 1.3, 0.5, LAMP);
    if l.stage < 2 {
        mine(b, l, Vec3::new(x, D + 0.85, 24.8), 0.52, true);
    }
}

/// A little derrick on her `side` quarter, swinging a mine over the chute.
fn small_crane(b: &mut Build, l: &Look, side: f32) {
    let foot = Vec3::new(side * 5.05, D, 24.6);
    if l.stage == 2 && side < 0. {
        tube(
            &mut b.body,
            foot,
            foot + Vec3::Y * 1.6,
            0.26,
            0.2,
            l.c(IRON),
        );
        beam(
            &mut b.body,
            foot + Vec3::new(-side * 0.3, 0.3, 0.4),
            Vec3::new(side * 3.0, D + 0.3, 27.0),
            0.3,
            0.3,
            l.c(HAZARD),
        );
        flames(&mut b.glow, foot + Vec3::Y * 1.6, 0.7, 77);
        return;
    }
    let top = foot + Vec3::Y * 5.0;
    tube(&mut b.body, foot, top, 0.28, 0.22, l.c(IRON));
    for k in 0..3 {
        let y = 1.8 + k as f32 * 0.5;
        let color = if k % 2 == 0 { HAZARD } else { HAZARD_DARK };
        drum(
            &mut b.body,
            foot + Vec3::Y * y,
            foot + Vec3::Y * (y + 0.5),
            0.3,
            l.c(color),
        );
    }
    obox(
        &mut b.body,
        foot + Vec3::new(0., 1.0, 0.),
        Vec3::X * 0.45,
        Vec3::Y * 0.55,
        Vec3::Z * 0.6,
        l.c(PLATE),
    );
    windows(
        &mut b.glow,
        foot + Vec3::new(-side * 0.45, 1.0, 0.),
        Vec3::Z,
        -Vec3::X * side,
        1,
        0.6,
        0.4,
        0.,
        WINDOW,
    );
    let tip = if l.stage == 1 && side > 0. {
        Vec3::new(side * 6.6, D + 4.2, 27.4)
    } else {
        Vec3::new(side * RAIL_X, D + 5.7, 27.4)
    };
    beam(
        &mut b.body,
        top - Vec3::Y * 0.4,
        tip,
        0.32,
        0.32,
        l.c(HAZARD),
    );
    strut(&mut b.body, top + Vec3::Y * 0.3, tip, 0.07, l.c(IRON));
    let hook = tip - Vec3::Y * 1.6;
    strut(&mut b.body, tip, hook, 0.06, l.c(IRON));
    mine(b, l, hook - Vec3::Y * 0.5, 0.45, true);
}

/// A scarlet spiked mine of radius `r` at `at`, a red lamp on its crown when `lit`.
fn mine(b: &mut Build, l: &Look, at: Vec3, r: f32, lit: bool) {
    globe(&mut b.body, at, r, l.c(SCARLET));
    for k in 0..8 {
        let a = k as f32 * std::f32::consts::FRAC_PI_4;
        let up = if k % 2 == 0 { 0. } else { 0.8 };
        spike(
            &mut b.body,
            at,
            Vec3::new(a.cos(), up, a.sin()).normalize(),
            r,
            l.c(IRON),
        );
    }
    if lit {
        lamp(&mut b.glow, at + Vec3::Y * r * 1.05, r * 0.55, LAMP);
    }
}

/// A sphere of radius `r` about `c`, eight faces round and four bands high.
fn globe(m: &mut Facets, c: Vec3, r: f32, color: Color) {
    let (seg, bands) = (8, 4);
    let p = |i: usize, j: usize| {
        let th = j as f32 / bands as f32 * std::f32::consts::PI;
        let ph = i as f32 / seg as f32 * std::f32::consts::TAU;
        c + Vec3::new(th.sin() * ph.cos(), th.cos(), th.sin() * ph.sin()) * r
    };
    for j in 0..bands {
        for i in 0..seg {
            let (a, b, cc, d) = (p(i, j), p(i + 1, j), p(i + 1, j + 1), p(i, j + 1));
            if j > 0 {
                tri_out(m, [a, b, cc], c, color);
            }
            if j + 1 < bands {
                tri_out(m, [a, cc, d], c, color);
            }
        }
    }
}

/// A three-sided spike out of a sphere of radius `r` about `c` along `dir`.
fn spike(m: &mut Facets, c: Vec3, dir: Vec3, r: f32, color: Color) {
    let u = dir.any_orthonormal_vector();
    let v = dir.cross(u);
    let base: Vec<Vec3> = (0..3)
        .map(|k| {
            let a = k as f32 * std::f32::consts::TAU / 3.;
            c + dir * r * 0.6 + (u * a.cos() + v * a.sin()) * r * 0.2
        })
        .collect();
    let apex = c + dir * r * 1.5;
    for k in 0..3 {
        tri_out(
            m,
            [apex, base[k], base[(k + 1) % 3]],
            c + dir * r * 0.7,
            color,
        );
    }
}

// ---------------------------------------------------------------------------------
// Light and ruin.

/// Red warning lamps at her corners.
fn lamps(b: &mut Build, l: &Look) {
    for side in [-1f32, 1.] {
        for at in [
            Vec3::new(side * 3.9, D + 0.3, -22.0),
            Vec3::new(side * 4.3, ROOF + 0.6, -9.3),
            Vec3::new(side * 4.3, ROOF + 0.6, 5.7),
            Vec3::new(side * 5.4, D + 0.3, 26.8),
        ] {
            if !l.lost(at.z.to_bits() ^ side.to_bits()) {
                lamp(&mut b.glow, at, 0.5, LAMP);
            }
        }
    }
}

/// Wrecked: breaches glowing in her flanks and fires on her roof and quarters.
fn wreckage(b: &mut Build) {
    for (side, z, w) in [(1f32, -2.0f32, 2.4f32), (-1., 9.0, 1.8), (1., 15.5, 1.4)] {
        let x = side * 6.58;
        face(
            &mut b.glow,
            [
                Vec3::new(x, 1.0, z - w / 2.),
                Vec3::new(x, 1.0, z + w / 2.),
                Vec3::new(x, 2.3, z + w / 2.),
                Vec3::new(x, 2.3, z - w / 2.),
            ],
            Vec3::X * side,
            FURNACE,
        );
    }
    for (k, at) in [
        Vec3::new(1.2, ROOF + 1.3, -3.0),
        Vec3::new(-1.6, ROOF + 1.3, 2.6),
        Vec3::new(-0.8, ROOF + 2.6, -5.6),
        Vec3::new(2.0, ROOF, 4.5),
        Vec3::new(-4.6, D, 18.5),
    ]
    .into_iter()
    .enumerate()
    {
        face(
            &mut b.glow,
            [
                at + Vec3::new(-1., 0.03, -1.),
                at + Vec3::new(1., 0.03, -1.),
                at + Vec3::new(1., 0.03, 1.),
                at + Vec3::new(-1., 0.03, 1.),
            ],
            Vec3::Y,
            FURNACE,
        );
        flames(&mut b.glow, at, 1.6, k as u32 * 11);
    }
}

/// A knot of flames `size` across standing on `at`.
fn flames(glow: &mut Facets, at: Vec3, size: f32, seed: u32) {
    for k in 0..3 {
        let s = seed * 3 + k;
        let off = Vec3::new((hash(s) - 0.5) * size, 0., (hash(s + 50) - 0.5) * size);
        let h = size * (1.0 + hash(s + 99));
        let color = if k == 0 { WINDOW } else { FURNACE };
        pyramid(glow, at + off, size * 0.35, h, color);
    }
}

/// A four-sided pyramid on `foot`, `r` from its axis to its corners and `h` high.
fn pyramid(m: &mut Facets, foot: Vec3, r: f32, h: f32, color: Color) {
    let apex = foot + Vec3::Y * h;
    let base = [Vec3::X, Vec3::Z, -Vec3::X, -Vec3::Z].map(|d| foot + d * r);
    for k in 0..4 {
        tri_out(
            m,
            [apex, base[k], base[(k + 1) % 4]],
            foot + Vec3::Y * h * 0.3,
            color,
        );
    }
}

// ---------------------------------------------------------------------------------
// Shapes.

/// `n` points round a horizontal ring of radius `r` about `c`.
fn ring(c: Vec3, r: f32, n: usize) -> Vec<Vec3> {
    (0..n)
        .map(|k| {
            let a = k as f32 * std::f32::consts::TAU / n as f32;
            c + Vec3::new(a.cos(), 0., a.sin()) * r
        })
        .collect()
}

/// A triangle turned to face away from `inside`.
fn tri_out(m: &mut Facets, [a, b, c]: [Vec3; 3], inside: Vec3, color: Color) {
    let n = (b - a).cross(c - a);
    if n.dot((a + b + c) / 3. - inside) >= 0. {
        m.triangle([a, b, c], color);
    } else {
        m.triangle([a, c, b], color);
    }
}

/// A quad turned to face `out`, whichever way its corners run.
fn face(m: &mut Facets, q: [Vec3; 4], out: Vec3, color: Color) {
    let n = (q[1] - q[0]).cross(q[2] - q[0]);
    if n.dot(out) >= 0. {
        m.quad(q, color);
    } else {
        m.quad([q[0], q[3], q[2], q[1]], color);
    }
}

/// A closed box about `c` with half-axes `ax`, `ay` and `az`, which may lean any way.
/// Its faces go out upmost first, so its underside never wins a tie along an edge.
fn obox(m: &mut Facets, c: Vec3, ax: Vec3, ay: Vec3, az: Vec3, color: Color) {
    let mut faces: Vec<(Vec3, Vec3, Vec3)> = Vec::with_capacity(6);
    for (a, p, q) in [(ax, ay, az), (ay, az, ax), (az, ax, ay)] {
        faces.push((a, p, q));
        faces.push((-a, q, p));
    }
    faces.sort_by(|x, y| (y.0.y / y.0.length()).total_cmp(&(x.0.y / x.0.length())));
    for (a, p, q) in faces {
        let f = c + a;
        face(m, [f + p + q, f - p + q, f - p - q, f + p - q], a, color);
    }
}

/// A beam from `a` to `b`, `w` across and `h` deep, its depth kept near upright.
fn beam(m: &mut Facets, a: Vec3, b: Vec3, w: f32, h: f32, color: Color) {
    let d = b - a;
    let dir = d.normalize();
    let side = if dir.y.abs() > 0.95 { Vec3::X } else { Vec3::Y };
    let across = dir.cross(side).normalize();
    let up = across.cross(dir).normalize();
    obox(m, (a + b) / 2., d / 2., up * h / 2., across * w / 2., color);
}
