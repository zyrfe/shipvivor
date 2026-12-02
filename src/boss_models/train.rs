//! The engine of the Barge Train: an armoured tug-city built like a locomotive. A huge
//! boiler rides her engine house with a round furnace face glaring over her bow, three
//! tall stacks on its spine, a cab and crane aft, and a tow hook on her transom.
use super::kit::*;

pub const FRAME: &Frame = &COMMODORE;

/// Her stern tow point on the transom, where the chain to the first barge hangs.
pub const COUPLING: Vec3 = Vec3::new(0., 1.6, 28.5);

const D: f32 = 3.3;
/// The engine-house roof the boiler rests on.
const ROOF: f32 = D + 7.0;
/// The boiler's axis height, radius and its front and back ends.
const BY: f32 = 14.8;
const BR: f32 = 4.4;
const FRONT: f32 = -15.8;
const BACK: f32 = 3.2;

/// Her own blunt hull plan, bow first.
const PLAN: [(f32, f32); 15] = [
    (0., -31.8),
    (2.2, -29.6),
    (4.7, -23.5),
    (5.9, -15.),
    (6.2, -6.),
    (6.2, 14.),
    (5.9, 21.),
    (4.9, 27.4),
    (-4.9, 27.4),
    (-5.9, 21.),
    (-6.2, 14.),
    (-6.2, -6.),
    (-5.9, -15.),
    (-4.7, -23.5),
    (-2.2, -29.6),
];

/// How a stage looks: paint burnt, windows dark.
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
}

/// Draws the engine at `stage`: 0 sound, 1 battered, 2 wrecked.
pub fn build(b: &mut Build, stage: u8) {
    let l = Look::new(stage);
    hull_plating(b, &l);
    engine_house(b, &l);
    boiler(b, &l);
    furnace_face(b, &l);
    stacks(b, &l);
    cab_and_crane(b, &l);
    tow_gear(b, &l);
    if l.stage == 2 {
        wreckage(b);
    }
}

// ---------------------------------------------------------------------------------
// Hull.

/// Her hull, riveted plates down the flanks and bold hazard bands on her bow and stern.
fn hull_plating(b: &mut Build, l: &Look) {
    let paint = HullPaint {
        bottom: ANTIFOUL,
        boot: BOOT,
        sides: l.c(HULL),
        deck: l.c(DECK),
    };
    hull(&mut b.body, &PLAN, 3.0, D, 1.0, &paint);
    for side in [-1f32, 1.] {
        for i in 0..10u32 {
            let seed = i * 29 + if side > 0. { 300 } else { 0 };
            if l.stage == 2 && hash(seed) < 0.4 {
                continue;
            }
            let color = if hash(seed + 1) < 0.3 { RUST } else { PLATE };
            let at = Vec3::new(side * 6.32, 1.8, -5. + i as f32 * 1.9 + 0.95);
            obox(
                &mut b.body,
                at,
                Vec3::X * 0.12,
                Vec3::Y * 1.1,
                Vec3::Z * 0.85,
                l.c(color),
            );
            windows(
                &mut b.glow,
                at + Vec3::new(side * 0.12, 0.35, 0.),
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
            ((2.2, -29.6), (4.7, -23.5), 4),
            ((4.7, -23.5), (5.9, -15.), 6),
            ((5.9, 21.), (4.9, 27.4), 4),
        ] {
            flank_stripes(b, l, side, p, q, bands);
        }
    }
    let t = 27.42;
    stripes(
        &mut b.body,
        [
            Vec3::new(-4.8, 0.4, t),
            Vec3::new(4.8, 0.4, t),
            Vec3::new(4.8, 3.0, t),
            Vec3::new(-4.8, 3.0, t),
        ],
        Vec3::Z,
        10,
        0.5,
        l.c(HAZARD),
        l.c(HAZARD_DARK),
    );
}

/// Hazard bands painted on her flank between the plan points `p` and `q`.
fn flank_stripes(b: &mut Build, l: &Look, side: f32, p: (f32, f32), q: (f32, f32), bands: usize) {
    let (p, q) = (
        Vec3::new(side * p.0, 0.3, p.1),
        Vec3::new(side * q.0, 0.3, q.1),
    );
    let (a, c) = (p.lerp(q, 0.03), p.lerp(q, 0.97));
    let run = c - a;
    let mut out = Vec3::new(run.z, 0., -run.x).normalize();
    if out.x * side < 0. {
        out = -out;
    }
    let up = Vec3::Y * 2.8;
    stripes(
        &mut b.body,
        [a, c, c + up, a + up],
        out,
        bands,
        0.7,
        l.c(HAZARD),
        l.c(HAZARD_DARK),
    );
}

// ---------------------------------------------------------------------------------
// Engine house and boiler.

/// The engine house amidships: lit storeys, a glowing firing door on each flank, a
/// gallery round it and crimson banners hung from the gallery.
fn engine_house(b: &mut Build, l: &Look) {
    house(
        b,
        Vec3::new(-4.3, D, -9.5),
        Vec3::new(4.3, ROOF, 5.9),
        l.c(PLATE),
        l.c(DECK),
        4,
        l.dark,
    );
    for side in [-1f32, 1.] {
        let x = side * 4.3;
        stripes(
            &mut b.body,
            [
                Vec3::new(x, D, -9.4),
                Vec3::new(x, D, 5.8),
                Vec3::new(x, D + 0.7, 5.8),
                Vec3::new(x, D + 0.7, -9.4),
            ],
            Vec3::X * side,
            18,
            0.6,
            l.c(HAZARD),
            l.c(HAZARD_DARK),
        );
        // The firing door.
        let door = Vec3::new(side * 4.42, D + 2.0, -4.6);
        obox(
            &mut b.body,
            door,
            Vec3::X * 0.14,
            Vec3::Y * 1.6,
            Vec3::Z * 1.7,
            l.c(IRON),
        );
        let g = door + Vec3::X * side * 0.16;
        face(
            &mut b.glow,
            [
                g + Vec3::new(0., -1.3, -1.35),
                g + Vec3::new(0., -1.3, 1.35),
                g + Vec3::new(0., 1.2, 1.35),
                g + Vec3::new(0., 1.2, -1.35),
            ],
            Vec3::X * side,
            FURNACE,
        );
        face(
            &mut b.glow,
            [
                g + Vec3::new(0.01 * side, -1.3, -0.7),
                g + Vec3::new(0.01 * side, -1.3, 0.7),
                g + Vec3::new(0.01 * side, 0.1, 0.7),
                g + Vec3::new(0.01 * side, 0.1, -0.7),
            ],
            Vec3::X * side,
            WINDOW,
        );
        // The gallery and its rail.
        let gy = D + 4.3;
        obox(
            &mut b.body,
            Vec3::new(side * 4.5, gy, -1.8),
            Vec3::X * 0.28,
            Vec3::Y * 0.09,
            Vec3::Z * 7.6,
            l.c(IRON),
        );
        rail(
            &mut b.body,
            &[
                Vec3::new(side * 4.74, gy, -9.3),
                Vec3::new(side * 4.74, gy, 5.7),
            ],
            0.9,
            l.c(HAZARD),
        );
        for (k, z) in [-7.6f32, 1.0, 4.4].into_iter().enumerate() {
            if l.stage >= 1 && k == 1 && side > 0. || l.stage == 2 && k == 0 {
                continue;
            }
            banner(b, l, Vec3::new(side * 4.55, gy - 0.1, z), side);
        }
    }
    // Saddles under the boiler.
    for z in [-8.0, -2.0] {
        obox(
            &mut b.body,
            Vec3::new(0., ROOF + 0.6, z),
            Vec3::X * 3.4,
            Vec3::Y * 0.6,
            Vec3::Z * 0.5,
            l.c(IRON),
        );
    }
}

/// A crimson banner hung from `top` on her `side`, with a hazard chevron on it.
fn banner(b: &mut Build, l: &Look, top: Vec3, side: f32) {
    let out = Vec3::X * side;
    let (w, h) = (0.65, 2.6);
    let p = |z: f32, y: f32| top + Vec3::new(0., y, z);
    face(
        &mut b.body,
        [p(-w, 0.), p(w, 0.), p(w, -h), p(-w, -h)],
        out,
        l.c(CRIMSON),
    );
    tri_out(
        &mut b.body,
        [p(-w, -h), p(w, -h), p(0., -h - 0.8)],
        top - out,
        l.c(CRIMSON),
    );
    let q = |z: f32, y: f32| top + Vec3::new(side * 0.02, y, z);
    tri_out(
        &mut b.body,
        [q(-0.4, -0.7), q(0.4, -0.7), q(0., -1.5)],
        top - out,
        l.c(HAZARD),
    );
}

/// The great boiler along her spine, banded in iron with a hazard ring behind its face
/// and braced down to the engine house front.
fn boiler(b: &mut Build, l: &Look) {
    let axis = |z: f32| Vec3::new(0., BY, z);
    drum(&mut b.body, axis(BACK), axis(FRONT), BR, l.c(PLATE));
    for z in [-11.5, -7.0, -2.5, 1.6] {
        drum(
            &mut b.body,
            axis(z + 0.3),
            axis(z - 0.3),
            BR + 0.12,
            l.c(IRON),
        );
    }
    striped_ring(
        &mut b.body,
        axis(FRONT + 1.4),
        BR + 0.14,
        0.8,
        16,
        l.c(HAZARD),
        l.c(HAZARD_DARK),
    );
    for side in [-1f32, 1.] {
        strut(
            &mut b.body,
            Vec3::new(side * 3.4, D + 4.0, -9.45),
            Vec3::new(side * 3.0, ROOF + 0.4, -14.6),
            0.45,
            l.c(IRON),
        );
    }
}

/// A ring of `n` alternating closed blocks round the z axis at `c`, `r` out and `w`
/// long, banding a drum.
fn striped_ring(m: &mut Facets, c: Vec3, r: f32, w: f32, n: usize, one: Color, two: Color) {
    let half = r * (std::f32::consts::PI / n as f32).tan();
    for k in 0..n {
        let a = (k as f32 + 0.5) * std::f32::consts::TAU / n as f32;
        let out = Vec3::new(a.cos(), a.sin(), 0.);
        let along = Vec3::new(-a.sin(), a.cos(), 0.);
        let color = if k % 2 == 0 { one } else { two };
        obox(
            m,
            c + out * (r - 0.15),
            out * 0.17,
            along * half,
            Vec3::Z * w / 2.,
            color,
        );
    }
}

/// The round furnace face over her bow: an iron flange, a glowing grated door ringed
/// with hot bolts, a headlamp above and a hazard-striped buffer beam below.
fn furnace_face(b: &mut Build, l: &Look) {
    let axis = |z: f32| Vec3::new(0., BY, z);
    drum(
        &mut b.body,
        axis(FRONT + 0.1),
        axis(FRONT - 0.5),
        BR + 0.35,
        l.c(IRON),
    );
    tube(
        &mut b.body,
        axis(FRONT - 0.5),
        axis(FRONT - 0.6),
        BR - 0.3,
        BR - 0.3,
        l.c(RUST_DARK),
    );
    let door = if l.stage == 2 { 3.0 } else { 2.4 };
    tube(
        &mut b.body,
        axis(FRONT - 0.6),
        axis(FRONT - 0.85),
        door + 0.4,
        door + 0.4,
        l.c(IRON),
    );
    tube(
        &mut b.glow,
        axis(FRONT - 0.85),
        axis(FRONT - 0.9),
        door,
        door,
        FURNACE,
    );
    tube(
        &mut b.glow,
        axis(FRONT - 0.9),
        axis(FRONT - 0.92),
        door * 0.55,
        door * 0.55,
        WINDOW,
    );
    let bars: &[f32] = match l.stage {
        0 => &[-1.4, -0.7, 0., 0.7, 1.4],
        1 => &[-1.4, 0., 0.7],
        _ => &[-0.7],
    };
    for &y in bars {
        let half = (door * door - y * y).max(0.).sqrt();
        strut(
            &mut b.body,
            axis(FRONT - 1.0) + Vec3::new(-half, y, 0.),
            axis(FRONT - 1.0) + Vec3::new(half, y, 0.),
            0.22,
            l.c(IRON),
        );
    }
    for k in 0..12 {
        let a = k as f32 * std::f32::consts::TAU / 12.;
        let at = axis(FRONT - 0.62) + Vec3::new(a.cos(), a.sin(), 0.) * 3.5;
        lamp(&mut b.glow, at, 0.4, FURNACE);
    }
    // Headlamp on the boiler crown.
    let head = Vec3::new(0., BY + BR + 0.7, FRONT + 1.0);
    drum(
        &mut b.body,
        head + Vec3::Z * 1.2,
        head - Vec3::Z * 0.4,
        0.8,
        l.c(IRON),
    );
    if l.stage < 2 {
        tube(
            &mut b.glow,
            head - Vec3::Z * 0.4,
            head - Vec3::Z * 0.45,
            0.62,
            0.62,
            SEARCH,
        );
    }
    // The buffer beam and its two buffers.
    let beam_at = Vec3::new(0., ROOF - 0.35, FRONT - 0.2);
    obox(
        &mut b.body,
        beam_at,
        Vec3::X * 3.6,
        Vec3::Y * 0.45,
        Vec3::Z * 0.35,
        l.c(IRON),
    );
    let f = beam_at.z - 0.36;
    stripes(
        &mut b.body,
        [
            Vec3::new(-3.5, beam_at.y - 0.4, f),
            Vec3::new(3.5, beam_at.y - 0.4, f),
            Vec3::new(3.5, beam_at.y + 0.4, f),
            Vec3::new(-3.5, beam_at.y + 0.4, f),
        ],
        -Vec3::Z,
        10,
        0.6,
        l.c(HAZARD),
        l.c(HAZARD_DARK),
    );
    for x in [-2.5, 2.5] {
        let c = Vec3::new(x, beam_at.y, f);
        drum(&mut b.body, c, c - Vec3::Z * 0.8, 0.3, l.c(PLATE_LIGHT));
        drum(
            &mut b.body,
            c - Vec3::Z * 0.8,
            c - Vec3::Z * 0.95,
            0.55,
            l.c(IRON),
        );
    }
    lamp(
        &mut b.glow,
        Vec3::new(-3.4, beam_at.y + 0.7, f - 0.1),
        0.5,
        LAMP,
    );
    lamp(
        &mut b.glow,
        Vec3::new(3.4, beam_at.y + 0.7, f - 0.1),
        0.5,
        LAMP,
    );
}

/// The chimney over the face and three tall stacks down the boiler's spine, knocked
/// askew when battered and broken to glowing stumps when wrecked.
fn stacks(b: &mut Build, l: &Look) {
    let crown = BY + BR - 0.6;
    if l.stage < 2 {
        let c = Vec3::new(0., crown, -12.6);
        tube(&mut b.body, c, c + Vec3::Y * 1.6, 1.25, 1.0, l.c(HULL));
        tube(
            &mut b.body,
            c + Vec3::Y * 1.6,
            c + Vec3::Y * 4.0,
            1.0,
            1.4,
            l.c(HULL),
        );
        tube(
            &mut b.body,
            c + Vec3::Y * 3.95,
            c + Vec3::Y * 4.02,
            1.1,
            1.1,
            SOOT,
        );
        let dome = Vec3::new(0., crown, -10.2);
        tube(
            &mut b.body,
            dome,
            dome + Vec3::Y * 1.5,
            1.0,
            0.9,
            l.c(BRASS),
        );
        tube(
            &mut b.body,
            dome + Vec3::Y * 1.5,
            dome + Vec3::Y * 1.9,
            0.9,
            0.4,
            l.c(BRASS),
        );
    }
    for (k, z) in [-7.3f32, -4.0, -0.7].into_iter().enumerate() {
        let foot = Vec3::new(0., crown, z);
        match l.stage {
            2 => {
                let h = [3.2, 1.8, 4.4][k];
                funnel(&mut b.body, foot, Vec3::Y, h, 1.1, l.c(HULL), l.c(CRIMSON));
                tube(
                    &mut b.glow,
                    foot + Vec3::Y * (h - 0.1),
                    foot + Vec3::Y * h,
                    0.9,
                    0.9,
                    FURNACE,
                );
                flames(&mut b.glow, foot + Vec3::Y * h, 1.4, k as u32 + 3);
            }
            1 if k == 2 => funnel(
                &mut b.body,
                foot,
                Vec3::new(0.45, 0.85, 0.3).normalize(),
                9.0,
                1.1,
                l.c(HULL),
                l.c(CRIMSON),
            ),
            _ => funnel(
                &mut b.body,
                foot,
                Vec3::Y,
                11.5,
                1.1,
                l.c(HULL),
                l.c(CRIMSON),
            ),
        }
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

/// The driver's cab where the boiler ends, and the slewing crane on its roof with a
/// grab swung out to starboard.
fn cab_and_crane(b: &mut Build, l: &Look) {
    let top = ROOF + 4.0;
    house(
        b,
        Vec3::new(-3.3, ROOF, 0.8),
        Vec3::new(3.3, top, 5.8),
        l.c(PLATE_LIGHT),
        l.c(IRON),
        2,
        l.dark,
    );
    obox(
        &mut b.body,
        Vec3::new(0., top + 0.15, 3.3),
        Vec3::X * 3.7,
        Vec3::Y * 0.15,
        Vec3::Z * 2.8,
        l.c(RUST_DARK),
    );
    let foot = Vec3::new(-0.8, top + 0.3, 3.6);
    if l.stage == 2 {
        lattice(
            &mut b.body,
            foot,
            foot + Vec3::new(0.3, 3.0, 0.),
            1.2,
            l.c(HAZARD),
        );
        lattice(
            &mut b.body,
            foot + Vec3::new(0.6, 2.4, -0.4),
            Vec3::new(7.4, D + 0.4, -1.0),
            0.9,
            l.c(HAZARD),
        );
        flames(&mut b.glow, foot + Vec3::Y * 0.2, 1.4, 9);
        return;
    }
    let height = 8.5;
    let head = foot + Vec3::Y * height;
    lattice(&mut b.body, foot, head, 1.2, l.c(HAZARD));
    let slew = if l.stage == 1 {
        Vec3::new(0.7, 0., -0.7)
    } else {
        Vec3::new(1., 0., 0.3)
    }
    .normalize();
    let droop = if l.stage == 1 { -3.5 } else { 1.4 };
    let tip = head + slew * 10.5 + Vec3::Y * droop;
    obox(
        &mut b.body,
        head + Vec3::Y * 0.6,
        Vec3::X * 1.0,
        Vec3::Y * 0.7,
        Vec3::Z * 1.0,
        l.c(PLATE),
    );
    windows(
        &mut b.glow,
        head + Vec3::new(0., 0.4, -1.0),
        Vec3::X,
        -Vec3::Z,
        2,
        0.6,
        0.5,
        0.,
        WINDOW,
    );
    lattice(
        &mut b.body,
        head + Vec3::Y * 0.6 - slew * 1.0,
        tip,
        0.8,
        l.c(HAZARD),
    );
    let tail = head + Vec3::Y * 0.6 - slew * 4.2;
    strut(&mut b.body, head + Vec3::Y * 0.6, tail, 0.4, l.c(IRON));
    obox(
        &mut b.body,
        tail - Vec3::Y * 0.5,
        Vec3::X * 0.9,
        Vec3::Y * 0.8,
        Vec3::Z * 0.9,
        l.c(IRON),
    );
    let mast = head + Vec3::Y * 3.4;
    strut(&mut b.body, head + Vec3::Y * 1.2, mast, 0.25, l.c(IRON));
    strut(&mut b.body, mast, tip, 0.08, l.c(IRON));
    strut(&mut b.body, mast, tail, 0.08, l.c(IRON));
    lamp(&mut b.glow, mast + Vec3::Y * 0.3, 0.6, LAMP);
    let hook = tip - Vec3::Y * 5.5;
    strut(&mut b.body, tip, hook, 0.09, l.c(IRON));
    grab(&mut b.body, l, hook);
}

/// A clamshell grab hanging from `hook`, loaded with coal.
fn grab(m: &mut Facets, l: &Look, hook: Vec3) {
    obox(
        m,
        hook - Vec3::Y * 0.3,
        Vec3::X * 0.5,
        Vec3::Y * 0.3,
        Vec3::Z * 0.5,
        l.c(IRON),
    );
    let base = [
        Vec3::new(-0.5, 0., -0.4),
        Vec3::new(0.5, 0., -0.4),
        Vec3::new(0.5, 0., 0.4),
        Vec3::new(-0.5, 0., 0.4),
    ]
    .map(|p| p + hook - Vec3::Y * 2.2);
    prism(m, &base, Vec3::Y * 1.6, 2.0, l.c(RUST), l.c(SOOT));
}

// ---------------------------------------------------------------------------------
// Stern.

/// Bollards on her quarters and the hazard-striped tow hook on her transom, its
/// coupling eye glowing.
fn tow_gear(b: &mut Build, l: &Look) {
    for x in [-3.0, 3.0] {
        let foot = Vec3::new(x, D, 23.4);
        drum(&mut b.body, foot, foot + Vec3::Y * 1.0, 0.42, l.c(IRON));
        drum(
            &mut b.body,
            foot + Vec3::Y * 1.0,
            foot + Vec3::Y * 1.15,
            0.6,
            l.c(IRON),
        );
        lamp(&mut b.glow, Vec3::new(x * 1.45, D + 0.4, 26.6), 0.5, LAMP);
    }
    let housing = Vec3::new(0., 2.0, 27.75);
    obox(
        &mut b.body,
        housing,
        Vec3::X * 1.4,
        Vec3::Y * 0.95,
        Vec3::Z * 0.35,
        l.c(IRON),
    );
    stripes(
        &mut b.body,
        [
            Vec3::new(-1.3, 1.15, 28.1),
            Vec3::new(1.3, 1.15, 28.1),
            Vec3::new(1.3, 2.85, 28.1),
            Vec3::new(-1.3, 2.85, 28.1),
        ],
        Vec3::Z,
        6,
        0.5,
        l.c(HAZARD),
        l.c(HAZARD_DARK),
    );
    // The hook and its glowing coupling eye.
    beam(
        &mut b.body,
        Vec3::new(0., 2.0, 28.1),
        Vec3::new(0., 1.9, 28.6),
        0.5,
        0.5,
        l.c(PLATE_LIGHT),
    );
    for k in 0..8 {
        let (a0, a1) = (
            k as f32 * std::f32::consts::TAU / 8.,
            (k + 1) as f32 * std::f32::consts::TAU / 8.,
        );
        let p = |a: f32| COUPLING + Vec3::new(0., a.sin() * 0.45, a.cos() * 0.45);
        strut(&mut b.glow, p(a0), p(a1), 0.16, FURNACE);
    }
}

// ---------------------------------------------------------------------------------
// Ruin.

/// Wrecked: breaches glowing in the boiler shell and flanks, and fires on her roofs.
fn wreckage(b: &mut Build) {
    for (a, z, w) in [
        (0.5f32, -6.0f32, 2.2f32),
        (2.5, -1.0, 1.8),
        (1.2, -12.0, 1.6),
    ] {
        let n = Vec3::new(a.cos(), a.sin(), 0.);
        let t = Vec3::new(-a.sin(), a.cos(), 0.);
        let c = Vec3::new(0., BY, z) + n * (BR + 0.25);
        face(
            &mut b.glow,
            [
                c - t * w / 2. - Vec3::Z * w / 2.,
                c + t * w / 2. - Vec3::Z * w / 2.,
                c + t * w / 2. + Vec3::Z * w / 2.,
                c - t * w / 2. + Vec3::Z * w / 2.,
            ],
            n,
            FURNACE,
        );
    }
    for (side, z) in [(1f32, 9.5f32), (-1., -3.0)] {
        let x = side * 6.48;
        face(
            &mut b.glow,
            [
                Vec3::new(x, 1.0, z - 0.9),
                Vec3::new(x, 1.0, z + 0.9),
                Vec3::new(x, 2.4, z + 0.9),
                Vec3::new(x, 2.4, z - 0.9),
            ],
            Vec3::X * side,
            FURNACE,
        );
    }
    for (k, at) in [
        Vec3::new(2.6, ROOF, -8.8),
        Vec3::new(-2.8, ROOF, -4.0),
        Vec3::new(2.2, ROOF + 4.3, 2.0),
        Vec3::new(-3.4, D, 22.0),
    ]
    .into_iter()
    .enumerate()
    {
        flames(&mut b.glow, at, 1.6, k as u32 * 7 + 1);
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
