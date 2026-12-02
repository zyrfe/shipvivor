//! The barges of the Barge Train: squat, armoured, hazard-striped hulls towed nose to
//! tail behind the engine. Each carries one role: mortars, rockets, mines, flame or
//! flak, on a raised armoured casemate between her bow gun and a deckhouse aft.
use super::kit::*;

pub const FRAME: &Frame = &BARGE;

/// The towing eye on her stem, where the chain from the barge ahead hangs.
pub const BOW_COUPLING: Vec3 = Vec3::new(0., 1.2, -15.0);
/// The towing eye on her transom, where the chain to the barge astern hangs.
pub const STERN_COUPLING: Vec3 = Vec3::new(0., 1.2, 13.3);
/// The flame barge's projector muzzle, over her bow gun.
pub const NOZZLE: Vec3 = Vec3::new(0., 5.4, -6.4);

const D: f32 = 1.72;
/// The roof of her armoured casemate, where her role's gear stands.
const T: f32 = D + 1.25;
/// The casemate's fore and aft ends: clear of the bow gun's sweep.
const CASE_FORE: f32 = -3.9;
const CASE_AFT: f32 = 8.4;

/// The way her mortars point: up and leaning toward the bow.
const MORTAR_DIR: Vec3 = Vec3::new(0., 0.906, -0.423);
const MORTAR_LEN: f32 = 2.8;
/// The mortar mouths, port to starboard.
const MORTARS: [Vec3; 3] = [
    Vec3::new(-1.9, 6.907, 0.716),
    Vec3::new(0., 6.907, 0.716),
    Vec3::new(1.9, 6.907, 0.716),
];

/// The way her rocket rails point: 35 degrees up, toward the bow.
const RAIL_DIR: Vec3 = Vec3::new(0., 0.574, -0.819);
/// From one tier of rails to the next, square to the rails.
const TIER: Vec3 = Vec3::new(0., 0.508, 0.356);
const RAIL_LEN: f32 = 4.4;
/// The rocket rail tips, lower tier then upper, port to starboard.
const ROCKETS: [Vec3; 8] = [
    Vec3::new(-1.65, 6.65, 0.9),
    Vec3::new(-0.55, 6.65, 0.9),
    Vec3::new(0.55, 6.65, 0.9),
    Vec3::new(1.65, 6.65, 0.9),
    Vec3::new(-1.65, 7.158, 1.256),
    Vec3::new(-0.55, 7.158, 1.256),
    Vec3::new(0.55, 7.158, 1.256),
    Vec3::new(1.65, 7.158, 1.256),
];

const SCARLET: Color = Color::srgb_u8(206, 30, 28);

/// Her squat, blunt-ended hull plan, bow first.
const PLAN: [(f32, f32); 10] = [
    (-1.6, -14.4),
    (1.6, -14.4),
    (2.9, -12.6),
    (3.0, -5.),
    (3.0, 10.5),
    (2.6, 12.7),
    (-2.6, 12.7),
    (-3.0, 10.5),
    (-3.0, -5.),
    (-2.9, -12.6),
];

/// The mortar mouths or rocket rail tips of the barge for `role`, where her launch
/// flashes go; empty for the other roles.
pub fn launchers(role: u8) -> &'static [Vec3] {
    match role {
        0 => &MORTARS,
        1 => &ROCKETS,
        _ => &[],
    }
}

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

/// Draws the mortar barge at `stage`.
pub fn build(b: &mut Build, stage: u8) {
    role(b, 0, stage);
}

/// The barge for `role`: 0 mortars, 1 rockets, 2 mines, 3 flame, 4 flak.
pub fn role(b: &mut Build, role: u8, stage: u8) {
    let l = Look::new(stage);
    barge_hull(b, &l);
    casemate(b, &l);
    couplings(b, &l);
    deckhouse(b, &l, role != 4);
    match role {
        0 => mortars(b, &l),
        1 => rockets(b, &l),
        2 => mines(b, &l),
        3 => flame(b, &l),
        _ => flak(b, &l),
    }
    if l.stage == 2 {
        wreckage(b, role);
    }
}

// ---------------------------------------------------------------------------------
// The common barge.

/// Her hull: hazard bands fore and aft and riveted plates amidships.
fn barge_hull(b: &mut Build, l: &Look) {
    let paint = HullPaint {
        bottom: ANTIFOUL,
        boot: BOOT,
        sides: l.c(HULL),
        deck: l.c(DECK),
    };
    hull(&mut b.body, &PLAN, 1.3, D, 1.0, &paint);
    for side in [-1f32, 1.] {
        for (p, q, bands) in [((2.9, -12.6), (3.0, -5.), 5), ((3.0, 4.6), (3.0, 10.5), 4)] {
            flank_stripes(b, l, side, p, q, bands);
        }
        for i in 0..5u32 {
            let color = if hash(i * 5 + side as u32 * 3 + 1) < 0.4 {
                RUST
            } else {
                PLATE
            };
            let at = Vec3::new(side * 3.07, 0.95, -4.0 + i as f32 * 1.7);
            obox(
                &mut b.body,
                at,
                Vec3::X * 0.08,
                Vec3::Y * 0.65,
                Vec3::Z * 0.78,
                l.c(color),
            );
        }
    }
    for (z, out) in [(-14.42, -Vec3::Z), (12.72, Vec3::Z)] {
        let w = if out.z < 0. { 1.5 } else { 2.5 };
        stripes(
            &mut b.body,
            [
                Vec3::new(-w, 0.3, z),
                Vec3::new(w, 0.3, z),
                Vec3::new(w, D - 0.1, z),
                Vec3::new(-w, D - 0.1, z),
            ],
            out,
            if out.z < 0. { 4 } else { 6 },
            0.5,
            l.c(HAZARD),
            l.c(HAZARD_DARK),
        );
    }
}

/// Hazard bands painted on her flank between the plan points `p` and `q`.
fn flank_stripes(b: &mut Build, l: &Look, side: f32, p: (f32, f32), q: (f32, f32), bands: usize) {
    let (p, q) = (
        Vec3::new(side * p.0, 0.25, p.1),
        Vec3::new(side * q.0, 0.25, q.1),
    );
    let inset = 0.25 / (q - p).length();
    let (a, c) = (p.lerp(q, inset), p.lerp(q, 1. - inset));
    let run = c - a;
    let mut out = Vec3::new(run.z, 0., -run.x).normalize();
    if out.x * side < 0. {
        out = -out;
    }
    let up = Vec3::Y * (D - 0.4);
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

/// The raised armoured casemate amidships: lit ports down its flanks and a hazard
/// band across its face.
fn casemate(b: &mut Build, l: &Look) {
    block(
        &mut b.body,
        Vec3::new(-2.7, D - 0.05, CASE_FORE),
        Vec3::new(2.7, T, CASE_AFT),
        l.c(PLATE),
        l.c(IRON),
    );
    stripes(
        &mut b.body,
        [
            Vec3::new(-2.6, D + 0.1, CASE_FORE),
            Vec3::new(2.6, D + 0.1, CASE_FORE),
            Vec3::new(2.6, T - 0.1, CASE_FORE),
            Vec3::new(-2.6, T - 0.1, CASE_FORE),
        ],
        -Vec3::Z,
        8,
        0.6,
        l.c(HAZARD),
        l.c(HAZARD_DARK),
    );
    for side in [-1f32, 1.] {
        let x = side * 2.7;
        windows(
            &mut b.glow,
            Vec3::new(x, D + 0.4, CASE_FORE + 0.9),
            Vec3::Z * 1.4,
            Vec3::X * side,
            9,
            0.6,
            0.45,
            l.dark,
            WINDOW,
        );
        obox(
            &mut b.body,
            Vec3::new(side * 2.55, T + 0.12, (CASE_FORE + CASE_AFT) / 2.),
            Vec3::X * 0.12,
            Vec3::Y * 0.12,
            Vec3::Z * 6.1,
            l.c(RUST_DARK),
        );
    }
}

/// The towing blocks on her stem and transom with their glowing coupling eyes.
fn couplings(b: &mut Build, l: &Look) {
    for (eye, out) in [(BOW_COUPLING, -1f32), (STERN_COUPLING, 1.)] {
        let face_z = if out < 0. { -14.4 } else { 12.7 };
        let block_at = Vec3::new(0., 1.2, face_z + out * 0.2);
        obox(
            &mut b.body,
            block_at,
            Vec3::X * 0.7,
            Vec3::Y * 0.45,
            Vec3::Z * 0.22,
            l.c(IRON),
        );
        beam(
            &mut b.body,
            block_at,
            eye - Vec3::Z * out * 0.3,
            0.3,
            0.3,
            l.c(PLATE_LIGHT),
        );
        for k in 0..8 {
            let (a0, a1) = (
                k as f32 * std::f32::consts::TAU / 8.,
                (k + 1) as f32 * std::f32::consts::TAU / 8.,
            );
            let p = |a: f32| eye + Vec3::new(0., a.sin() * 0.32, a.cos() * 0.32);
            strut(&mut b.glow, p(a0), p(a1), 0.12, FURNACE);
        }
    }
}

/// The crew's deckhouse on her stern, with a lamp mast unless the radar takes its roof.
fn deckhouse(b: &mut Build, l: &Look, mast: bool) {
    let top = D + 2.9;
    house(
        b,
        Vec3::new(-1.9, D, 8.6),
        Vec3::new(1.9, top, 11.8),
        l.c(PLATE_LIGHT),
        l.c(IRON),
        2,
        l.dark,
    );
    stripes(
        &mut b.body,
        [
            Vec3::new(-1.85, top - 0.4, 8.6),
            Vec3::new(1.85, top - 0.4, 8.6),
            Vec3::new(1.85, top - 0.08, 8.6),
            Vec3::new(-1.85, top - 0.08, 8.6),
        ],
        -Vec3::Z,
        6,
        0.5,
        l.c(HAZARD),
        l.c(HAZARD_DARK),
    );
    if mast && l.stage < 2 {
        let foot = Vec3::new(0.9, top, 10.6);
        strut(&mut b.body, foot, foot + Vec3::Y * 2.4, 0.14, l.c(IRON));
        lamp(&mut b.glow, foot + Vec3::Y * 2.6, 0.45, LAMP);
    }
    lamp(&mut b.glow, Vec3::new(-2.5, D + 0.8, 12.2), 0.35, LAMP);
    lamp(&mut b.glow, Vec3::new(2.5, D + 0.8, 12.2), 0.35, LAMP);
}

// ---------------------------------------------------------------------------------
// Roles.

/// Three fat mortars abreast in one armoured cradle, their bores glowing.
fn mortars(b: &mut Build, l: &Look) {
    let cradle = Vec3::new(0., T + 0.7, 2.3);
    obox(
        &mut b.body,
        cradle,
        Vec3::X * 2.85,
        Vec3::Y * 0.7,
        Vec3::Z * 1.1,
        l.c(IRON),
    );
    let f = cradle.z - 1.12;
    stripes(
        &mut b.body,
        [
            Vec3::new(-2.75, T + 0.1, f),
            Vec3::new(2.75, T + 0.1, f),
            Vec3::new(2.75, T + 1.3, f),
            Vec3::new(-2.75, T + 1.3, f),
        ],
        -Vec3::Z,
        10,
        0.6,
        l.c(HAZARD),
        l.c(HAZARD_DARK),
    );
    for (k, &mouth) in MORTARS.iter().enumerate() {
        let (dir, len) = match (l.stage, k) {
            (2, 1) => (Vec3::new(0.3, 0.25, -0.92).normalize(), MORTAR_LEN),
            (2, 2) => (MORTAR_DIR, 1.1),
            (1, 2) => (Vec3::new(0.35, 0.85, -0.4).normalize(), MORTAR_LEN),
            _ => (MORTAR_DIR, MORTAR_LEN),
        };
        let breech = mouth - MORTAR_DIR * MORTAR_LEN;
        let muzzle = breech + dir * len;
        drum(
            &mut b.body,
            breech - dir * 0.4,
            breech + dir * 1.0,
            0.86,
            l.c(HULL),
        );
        tube(
            &mut b.body,
            breech + dir * 1.0,
            muzzle,
            0.76,
            0.72,
            l.c(HULL),
        );
        if len < MORTAR_LEN {
            tube(&mut b.glow, muzzle, muzzle + dir * 0.02, 0.6, 0.6, FURNACE);
            flames(&mut b.glow, muzzle, 0.9, 5);
            continue;
        }
        drum(
            &mut b.body,
            muzzle - dir * 0.6,
            muzzle - dir * 0.25,
            0.78,
            l.c(HAZARD),
        );
        drum(&mut b.body, muzzle - dir * 0.2, muzzle, 0.9, l.c(IRON));
        tube(
            &mut b.glow,
            muzzle,
            muzzle + dir * 0.02,
            0.58,
            0.58,
            FURNACE,
        );
    }
    // Ready shells racked on the roof behind the cradle.
    for i in 0..8 {
        let at = Vec3::new(-1.6 + (i % 4) as f32 * 1.07, T, 4.6 + (i / 4) as f32 * 1.1);
        if l.stage == 2 && i % 3 == 0 || l.stage == 1 && i == 5 {
            continue;
        }
        tube(&mut b.body, at, at + Vec3::Y * 0.8, 0.32, 0.32, l.c(BRASS));
        tube(
            &mut b.body,
            at + Vec3::Y * 0.8,
            at + Vec3::Y * 1.3,
            0.32,
            0.05,
            l.c(CRIMSON),
        );
    }
    obox(
        &mut b.body,
        Vec3::new(0., T + 0.2, 5.15),
        Vec3::X * 2.2,
        Vec3::Y * 0.2,
        Vec3::Z * 1.2,
        l.c(RUST_DARK),
    );
}

/// A tilted rack of eight rocket rails on a turntable, rockets loaded and tails lit.
fn rockets(b: &mut Build, l: &Look) {
    let base = Vec3::new(0., T, 3.0);
    drum(&mut b.body, base, base + Vec3::Y * 0.5, 1.6, l.c(IRON));
    let droop = l.stage == 2;
    let dir = if droop {
        Vec3::new(0., 0.17, -0.985)
    } else {
        RAIL_DIR
    };
    let tip_of = |k: usize| {
        let tip = ROCKETS[k];
        if droop {
            tip - RAIL_DIR * RAIL_LEN + dir * RAIL_LEN - Vec3::Y * 2.0
        } else {
            tip
        }
    };
    // The two side girders, their cross-ties and the legs under them.
    for s in [-1f32, 1.] {
        let tip = Vec3::new(s * 2.25, tip_of(0).y - 0.25, tip_of(0).z);
        let tail = tip - dir * RAIL_LEN;
        beam(&mut b.body, tail, tip, 0.22, 0.5, l.c(HAZARD_DARK));
        beam(
            &mut b.body,
            tail + TIER * 1.4,
            tip + TIER * 1.4,
            0.18,
            0.3,
            l.c(HAZARD),
        );
        strut(&mut b.body, tail, tail + TIER * 1.4, 0.18, l.c(IRON));
        strut(&mut b.body, tip, tip + TIER * 1.4, 0.18, l.c(IRON));
        let low = Vec3::new(s * 1.3, T + 0.5, 3.0);
        strut(&mut b.body, low, tail.lerp(tip, 0.35), 0.3, l.c(IRON));
        strut(&mut b.body, low, tail, 0.3, l.c(IRON));
    }
    let under = tip_of(0) - dir * RAIL_LEN * 0.6 - TIER * 0.2 - Vec3::X * tip_of(0).x;
    beam(
        &mut b.body,
        under - Vec3::X * 2.3,
        under + Vec3::X * 2.3,
        0.3,
        0.3,
        l.c(IRON),
    );
    for k in 0..8 {
        let tip = tip_of(k);
        let tail = tip - dir * RAIL_LEN;
        beam(
            &mut b.body,
            tail - TIER * 0.25,
            tip - TIER * 0.25,
            0.14,
            0.12,
            l.c(IRON),
        );
        if l.stage == 2 && k % 3 != 0 || l.stage == 1 && k == 6 {
            continue;
        }
        let back = tip - dir * 3.0;
        tube(&mut b.body, back, tip - dir * 0.6, 0.24, 0.24, l.c(PALE));
        tube(&mut b.body, tip - dir * 0.6, tip, 0.24, 0.02, l.c(CRIMSON));
        drum(
            &mut b.body,
            back - dir * 0.05,
            back + dir * 0.25,
            0.27,
            l.c(IRON),
        );
        tube(
            &mut b.glow,
            back - dir * 0.05,
            back - dir * 0.08,
            0.18,
            0.18,
            FURNACE,
        );
    }
    // A blast shield on the roof behind the rack.
    obox(
        &mut b.body,
        Vec3::new(0., T + 0.6, 6.6),
        Vec3::X * 2.4,
        Vec3::Y * 0.6,
        Vec3::Z * 0.12,
        l.c(PLATE),
    );
    stripes(
        &mut b.body,
        [
            Vec3::new(-2.3, T + 0.1, 6.47),
            Vec3::new(2.3, T + 0.1, 6.47),
            Vec3::new(2.3, T + 1.1, 6.47),
            Vec3::new(-2.3, T + 1.1, 6.47),
        ],
        -Vec3::Z,
        8,
        0.6,
        l.c(HAZARD),
        l.c(HAZARD_DARK),
    );
}

/// Two racks of scarlet mines down her casemate roof and a little crane swinging one
/// aboard.
fn mines(b: &mut Build, l: &Look) {
    let (z0, z1) = (CASE_FORE + 0.4, CASE_AFT - 0.5);
    for (n, x) in [-1.35f32, 1.35].into_iter().enumerate() {
        for dx in [-0.5, 0.5] {
            strut(
                &mut b.body,
                Vec3::new(x + dx, T + 0.06, z0),
                Vec3::new(x + dx, T + 0.06, z1),
                0.16,
                l.c(PLATE_LIGHT),
            );
            strut(
                &mut b.body,
                Vec3::new(x + dx, T + 1.95, z0),
                Vec3::new(x + dx, T + 1.95, z1),
                0.1,
                l.c(IRON),
            );
            for z in [z0, (z0 + z1) / 2., z1] {
                strut(
                    &mut b.body,
                    Vec3::new(x + dx, T - 0.1, z),
                    Vec3::new(x + dx, T + 2.0, z),
                    0.14,
                    l.c(HAZARD),
                );
            }
        }
        for i in 0..11u32 {
            let z = z0 + 0.55 + i as f32 * 1.05;
            let seed = i * 19 + n as u32 * 211;
            if hash(seed) < [0., 0.3, 0.8][l.stage] {
                continue;
            }
            mine(b, l, Vec3::new(x, T + 0.55, z), 0.46, i % 2 == 0);
            if i < 10 && hash(seed + 3) >= [0.3, 0.6, 1.0][l.stage] {
                mine(b, l, Vec3::new(x, T + 1.38, z + 0.52), 0.46, false);
            }
        }
    }
    // The little crane on her starboard bow quarter, down on the deck.
    let foot = Vec3::new(2.35, D, -4.7);
    if l.stage == 2 {
        tube(
            &mut b.body,
            foot,
            foot + Vec3::Y * 1.2,
            0.22,
            0.18,
            l.c(IRON),
        );
        beam(
            &mut b.body,
            foot + Vec3::Y * 0.4,
            Vec3::new(3.6, 0.6, -2.6),
            0.24,
            0.24,
            l.c(HAZARD),
        );
        return;
    }
    let top = foot + Vec3::Y * 5.0;
    tube(&mut b.body, foot, top, 0.24, 0.2, l.c(IRON));
    drum(
        &mut b.body,
        foot + Vec3::Y * 1.6,
        foot + Vec3::Y * 2.2,
        0.27,
        l.c(HAZARD),
    );
    obox(
        &mut b.body,
        foot + Vec3::Y * 0.6,
        Vec3::X * 0.4,
        Vec3::Y * 0.5,
        Vec3::Z * 0.45,
        l.c(PLATE),
    );
    let tip = if l.stage == 1 {
        Vec3::new(3.8, D + 3.6, -2.4)
    } else {
        Vec3::new(0.3, T + 4.4, -2.0)
    };
    beam(
        &mut b.body,
        top - Vec3::Y * 0.3,
        tip,
        0.28,
        0.28,
        l.c(HAZARD),
    );
    strut(&mut b.body, top + Vec3::Y * 0.3, tip, 0.06, l.c(IRON));
    let hook = tip - Vec3::Y * 1.2;
    strut(&mut b.body, tip, hook, 0.05, l.c(IRON));
    mine(b, l, hook - Vec3::Y * 0.5, 0.46, true);
}

/// Four banded fuel tanks piped to a flame projector on a pedestal, its nozzle
/// reaching out over the bow gun with a pilot light burning at its mouth.
fn flame(b: &mut Build, l: &Look) {
    let manifold = Vec3::new(0., T + 1.4, -1.9);
    for (k, (x, z)) in [
        (-1.35f32, 0.6f32),
        (1.35, 0.6),
        (-1.35, 3.6),
        (1.35, 3.6),
        (0., 6.6),
    ]
    .into_iter()
    .enumerate()
    {
        let foot = Vec3::new(x, T, z);
        let burst = l.stage == 2 && k == 1;
        let (r, h) = if k == 4 { (1.3, 2.0) } else { (1.08, 2.8) };
        let h = if burst { 1.0 } else { h };
        tube(
            &mut b.body,
            foot,
            foot + Vec3::Y * h,
            r,
            r,
            l.c(if k % 2 == 0 { CRIMSON } else { RUST }),
        );
        if burst {
            tube(
                &mut b.glow,
                foot + Vec3::Y * (h - 0.05),
                foot + Vec3::Y * h,
                r - 0.15,
                r - 0.15,
                FURNACE,
            );
            flames(&mut b.glow, foot + Vec3::Y * h, 1.6, 21);
            continue;
        }
        drum(
            &mut b.body,
            foot + Vec3::Y * (h * 0.55),
            foot + Vec3::Y * (h * 0.55 + 0.45),
            r + 0.03,
            l.c(HAZARD),
        );
        tube(
            &mut b.body,
            foot + Vec3::Y * h,
            foot + Vec3::Y * (h + 0.6),
            r,
            r * 0.4,
            l.c(IRON),
        );
        if k < 4 {
            strut(
                &mut b.body,
                foot + Vec3::new(-x.signum() * 0.9, 1.0, 0.),
                manifold,
                0.22,
                l.c(BRASS),
            );
        }
    }
    // The pedestal and projector.
    tier(
        &mut b.body,
        Vec3::new(0., T, -2.7),
        Vec3::new(1.9, 1.6, 1.9),
        0.7,
        l.c(PLATE),
        l.c(IRON),
    );
    let droop = l.stage == 2;
    let dir = if droop {
        Vec3::new(0.25, -0.4, -0.88).normalize()
    } else {
        -Vec3::Z
    };
    let pivot = Vec3::new(0., NOZZLE.y, -2.3);
    let mouth = if droop {
        pivot + dir * (pivot.z - NOZZLE.z)
    } else {
        NOZZLE
    };
    let body_end = pivot + dir * 2.2;
    strut(
        &mut b.body,
        Vec3::new(0., T + 1.5, -2.7),
        pivot,
        0.55,
        l.c(IRON),
    );
    drum(
        &mut b.body,
        pivot - dir * 0.9,
        body_end,
        0.55,
        l.c(HAZARD_DARK),
    );
    drum(
        &mut b.body,
        pivot + dir * 0.5,
        pivot + dir * 1.1,
        0.58,
        l.c(HAZARD),
    );
    tube(
        &mut b.body,
        body_end,
        mouth - dir * 0.25,
        0.36,
        0.26,
        l.c(BRASS),
    );
    drum(&mut b.body, mouth - dir * 0.25, mouth, 0.4, l.c(IRON));
    obox(
        &mut b.body,
        pivot - dir * 0.2 + Vec3::Y * 0.75,
        Vec3::X * 0.85,
        Vec3::Y * 0.25,
        Vec3::Z * 0.6,
        l.c(PLATE),
    );
    if !droop {
        tube(&mut b.glow, mouth, mouth + dir * 0.02, 0.26, 0.26, FURNACE);
        lamp(&mut b.glow, mouth + dir * 0.3, 0.55, WINDOW);
    }
}

/// Twin flak mounts, the aft one raised, and a radar dish over the deckhouse.
fn flak(b: &mut Build, l: &Look) {
    for (k, (z, lift)) in [(-1.4f32, 0.0f32), (4.0, 1.1)].into_iter().enumerate() {
        let foot = Vec3::new(0., T, z);
        if lift > 0. {
            tier(
                &mut b.body,
                foot,
                Vec3::new(2.8, lift, 2.8),
                0.95,
                l.c(PLATE),
                l.c(IRON),
            );
        }
        let deck = foot + Vec3::Y * lift;
        let wrecked = l.stage == 2 && k == 0;
        twin_mount(b, l, deck, wrecked, k as u32);
    }
    // Radar on a lattice mast over the deckhouse.
    let foot = Vec3::new(0., D + 2.9, 10.2);
    let lean = if l.stage == 2 {
        Vec3::new(1.8, -1.0, 0.6)
    } else {
        Vec3::ZERO
    };
    let head = foot + Vec3::Y * 3.4 + lean;
    lattice(&mut b.body, foot, head, 0.7, l.c(IRON));
    let face_dir = if l.stage == 2 {
        Vec3::new(0.7, -0.4, -0.3).normalize()
    } else {
        Vec3::new(0., 0.25, -1.).normalize()
    };
    let hub = head + Vec3::Y * 0.9;
    strut(&mut b.body, head, hub, 0.22, l.c(IRON));
    tube(
        &mut b.body,
        hub - face_dir * 0.3,
        hub + face_dir * 0.4,
        0.2,
        1.8,
        l.c(PALE),
    );
    tube(
        &mut b.body,
        hub - face_dir * 0.3,
        hub - face_dir * 0.31,
        0.2,
        0.2,
        l.c(PALE),
    );
    strut(
        &mut b.body,
        hub + face_dir * 0.4,
        hub + face_dir * 1.4,
        0.09,
        l.c(IRON),
    );
    if l.stage < 2 {
        lamp(&mut b.glow, hub + face_dir * 1.45, 0.35, VENOM);
    }
    lamp(&mut b.glow, hub - face_dir * 0.6 + Vec3::Y * 0.5, 0.4, LAMP);
}

/// One twin flak mount on `deck`: a banded tub, a shielded cradle and two long barrels
/// cocked forward and up, or a burnt-out tub when `wrecked`.
fn twin_mount(b: &mut Build, l: &Look, deck: Vec3, wrecked: bool, seed: u32) {
    tier(
        &mut b.body,
        deck,
        Vec3::new(2.4, 0.7, 2.4),
        1.0,
        l.c(HAZARD_DARK),
        l.c(IRON),
    );
    stripes(
        &mut b.body,
        [
            deck + Vec3::new(-0.8, 0.05, -1.22),
            deck + Vec3::new(0.8, 0.05, -1.22),
            deck + Vec3::new(0.8, 0.65, -1.22),
            deck + Vec3::new(-0.8, 0.65, -1.22),
        ],
        -Vec3::Z,
        4,
        0.5,
        l.c(HAZARD),
        l.c(HAZARD_DARK),
    );
    if wrecked {
        flames(&mut b.glow, deck + Vec3::Y * 0.7, 1.3, 30 + seed);
        return;
    }
    let ring = deck + Vec3::Y * 0.7;
    drum(&mut b.body, ring, ring + Vec3::Y * 0.3, 0.95, l.c(IRON));
    let cradle = ring + Vec3::Y * 0.8;
    obox(
        &mut b.body,
        cradle,
        Vec3::X * 0.85,
        Vec3::Y * 0.5,
        Vec3::Z * 0.65,
        l.c(PLATE),
    );
    obox(
        &mut b.body,
        cradle + Vec3::new(0., 0.25, -0.72),
        Vec3::X * 1.1,
        Vec3::Y * 0.55,
        Vec3::Z * 0.07,
        l.c(PLATE_LIGHT),
    );
    let elev = if l.stage == 1 && seed == 1 {
        0.15
    } else {
        0.75
    };
    let dir = Vec3::new(0., elev, -1.).normalize();
    for x in [-0.36, 0.36] {
        let breech = cradle + Vec3::new(x, 0.2, -0.3);
        let muzzle = breech + dir * 3.2;
        strut(&mut b.body, breech, muzzle, 0.24, l.c(IRON));
        drum(&mut b.body, muzzle - dir * 0.45, muzzle, 0.19, l.c(HULL));
    }
    for s in [-1f32, 1.] {
        obox(
            &mut b.body,
            cradle + Vec3::new(s * 1.05, -0.25, 0.35),
            Vec3::X * 0.22,
            Vec3::Y * 0.28,
            Vec3::Z * 0.32,
            l.c(RUST_DARK),
        );
    }
}

// ---------------------------------------------------------------------------------
// Mines.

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
// Ruin.

/// Wrecked: a breach glowing in her flank and fires on her deck.
fn wreckage(b: &mut Build, role: u8) {
    let side = if role.is_multiple_of(2) { 1f32 } else { -1. };
    let x = side * 3.2;
    face(
        &mut b.glow,
        [
            Vec3::new(x, 0.5, -1.5),
            Vec3::new(x, 0.5, 0.2),
            Vec3::new(x, 1.4, 0.2),
            Vec3::new(x, 1.4, -1.5),
        ],
        Vec3::X * side,
        FURNACE,
    );
    flames(
        &mut b.glow,
        Vec3::new(-side * 1.6, T, 7.4),
        1.3,
        60 + u32::from(role),
    );
    flames(
        &mut b.glow,
        Vec3::new(0.6, D + 2.9, 9.8),
        1.1,
        70 + u32::from(role),
    );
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
