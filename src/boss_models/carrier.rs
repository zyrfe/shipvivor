//! The Battle-Carrier: a battleship hull with a whole flight deck raised high over her
//! on pylons and hangar towers. Her turrets fight from the shade underneath it, while
//! her wings launch from two catapults at the deck's forward edge.
use super::kit::*;

pub const FRAME: &Frame = &REGENT;

/// The height of her flight deck's top, above the waterline.
pub const DECK_HEIGHT: f32 = 24.;

/// Her two catapults' launch points, at the flight deck's forward edge.
pub const CATAPULTS: &[Vec3] = &[
    Vec3::new(-7.5, DECK_HEIGHT + 0.2, -54.),
    Vec3::new(7.5, DECK_HEIGHT + 0.2, -54.),
];

/// The flight deck's plan: forward edge, aft edge and half-beam.
const FORE: f32 = -54.;
const AFT: f32 = 84.;
const HALF: f32 = 21.;
const THICK: f32 = 1.6;
/// Her flight deck's dark, worn steel and its white paint.
const FLIGHT: Color = Color::srgb_u8(64, 66, 68);
const PAINT: Color = Color::srgb_u8(214, 214, 204);
/// Under the deck: the gallery's dark iron.
const GALLERY: Color = Color::srgb_u8(46, 48, 52);

/// Draws the Battle-Carrier at `stage`: hull, hangar towers, pylons, flight deck,
/// island, planes and lights.
pub fn build(b: &mut Build, stage: u8) {
    hull_body(b, stage);
    bow_works(b, stage);
    towers(b, stage);
    pylons(b, stage);
    flight_deck(b, stage);
    trusses(b, stage);
    markings(b, stage);
    deck_lights(b, stage);
    catapults(b, stage);
    island(b, stage);
    planes(b, stage);
}

// ---------------------------------------------------------------------------------
// Hull.

fn hull_body(b: &mut Build, stage: u8) {
    let k = burnt(stage);
    let paint = HullPaint {
        bottom: ANTIFOUL,
        boot: BOOT,
        sides: scorched(HULL, k),
        deck: scorched(DECK, k),
    };
    hull(&mut b.body, &outline(FRAME), 3.4, FRAME.deck, 1.03, &paint);
    // Rust streaks down her riveted sides.
    for i in 0..16 {
        let s = if i % 2 == 0 { -1. } else { 1. };
        let z = -24. + (i / 2) as f32 * 7. + hash(i + 5) * 2.5;
        let x = side_x(z) + 0.1;
        let (w, h) = (0.8 + hash(i + 50) * 1.2, 1.8 + hash(i + 90) * 2.2);
        let top = FRAME.deck - 0.3;
        face(
            &mut b.body,
            &[
                Vec3::new(s * x, top - h, z),
                Vec3::new(s * x, top - h, z + w),
                Vec3::new(s * x, top, z + w * 1.3),
                Vec3::new(s * x, top, z),
            ],
            Vec3::X * s,
            scorched(RUST, k * 0.6),
        );
    }
}

/// Her hull's half-beam at `z`, at her deck, from the frame's plan.
fn side_x(z: f32) -> f32 {
    let plan = outline(FRAME);
    let mut best: f32 = 0.;
    for i in 0..plan.len() {
        let (a, c) = (plan[i], plan[(i + 1) % plan.len()]);
        if a.0 < 0. || c.0 < 0. || (a.1 - z) * (c.1 - z) > 0. || a.1 == c.1 {
            continue;
        }
        let t = (z - a.1) / (c.1 - a.1);
        best = best.max(a.0 + (c.0 - a.0) * t);
    }
    best * 1.03
}

/// Her battleship bow ahead of the flight deck: a hazard-striped breakwater and a
/// jackstaff lamp, so she reads as a battleship first.
fn bow_works(b: &mut Build, stage: u8) {
    let k = burnt(stage);
    let d = FRAME.deck;
    let z = -72.;
    let hw = side_x(z) - 0.8;
    let foot = [
        Vec3::new(-hw, d - 0.3, z + 1.),
        Vec3::new(0., d - 0.3, z - 3.),
        Vec3::new(hw, d - 0.3, z + 1.),
    ];
    for (p, q) in [(foot[0], foot[1]), (foot[1], foot[2])] {
        let up = Vec3::Y * 1.7 + Vec3::Z * 0.4;
        let back = (q - p).cross(Vec3::Y).normalize() * 0.5;
        // Striped in alternate blocks of hazard paint.
        let n = 7;
        for i in 0..n {
            let (a, c) = (
                p.lerp(q, i as f32 / n as f32),
                p.lerp(q, (i + 1) as f32 / n as f32),
            );
            let paint = if i % 2 == 0 {
                scorched(HAZARD, k)
            } else {
                HAZARD_DARK
            };
            hexa(
                &mut b.body,
                [
                    a,
                    c,
                    c + back,
                    a + back,
                    a + up,
                    c + up,
                    c + up + back,
                    a + up + back,
                ],
                paint,
            );
        }
    }
    lamp(&mut b.glow, Vec3::new(0., d + 3.4, -86.), 1.0, LAMP);
    strut(
        &mut b.body,
        Vec3::new(0., d, -86.),
        Vec3::new(0., d + 3., -86.),
        0.2,
        scorched(IRON, k),
    );
}

// ---------------------------------------------------------------------------------
// The colonnade under her flight deck.

fn dark(stage: u8) -> f32 {
    [0.25, 0.55, 0.85][usize::from(stage.min(2))]
}

/// Hangar towers on her centreline between the turrets, holding up the deck: tall lit
/// blocks, the forward one her conning tower with a wide bridge face.
fn towers(b: &mut Build, stage: u8) {
    let k = burnt(stage);
    let d = FRAME.deck;
    let top = DECK_HEIGHT - THICK;
    let spans = [(-53., -44.), (-31., -15.), (3., 25.), (40., 58.)];
    for (i, &(z0, z1)) in spans.iter().enumerate() {
        let hw = if i == 3 { 4.2 } else { 4.6 };
        house(
            b,
            Vec3::new(-hw, d, z0),
            Vec3::new(hw, top, z1),
            scorched(HULL, k),
            scorched(IRON, k),
            6,
            dark(stage),
        );
        // Hazard paint round each tower's foot, where her crews dodge the guns.
        for s in [-1., 1.] {
            let (a, c) = (
                Vec3::new(s * (hw + 0.02), d, z0),
                Vec3::new(s * (hw + 0.02), d, z1),
            );
            stripes(
                &mut b.body,
                [a, c, c + Vec3::Y * 1.3, a + Vec3::Y * 1.3],
                Vec3::X * s,
                ((z1 - z0) / 1.4) as usize,
                0.5,
                scorched(HAZARD, k),
                HAZARD_DARK,
            );
        }
    }
    // The conning bridge: a broad window band across the forward tower's face.
    let (z, y) = (-53.07, d + 9.);
    let lit = if stage >= 2 { FURNACE } else { WINDOW };
    face(
        &mut b.glow,
        &[
            Vec3::new(-4.2, y, z),
            Vec3::new(4.2, y, z),
            Vec3::new(4.2, y + 1.4, z),
            Vec3::new(-4.2, y + 1.4, z),
        ],
        -Vec3::Z,
        lit,
    );
    searchlight(b, Vec3::new(-3.2, d + 11.8, -53.6), stage);
    searchlight(b, Vec3::new(3.2, d + 11.8, -53.6), stage);
}

fn searchlight(b: &mut Build, at: Vec3, stage: u8) {
    drum(
        &mut b.body,
        at,
        at + Vec3::Y * 1.2,
        0.8,
        scorched(PLATE, burnt(stage)),
    );
    face(
        &mut b.glow,
        &[
            at + Vec3::new(-0.6, 0.2, -0.85),
            at + Vec3::new(0.6, 0.2, -0.85),
            at + Vec3::new(0.6, 1.0, -0.85),
            at + Vec3::new(-0.6, 1.0, -0.85),
        ],
        -Vec3::Z,
        SEARCH,
    );
}

/// Pylons at the deck's edges, outboard of her secondaries: each stands on a blister
/// bulged out from her side below the deck, and they are cross-braced fore and aft.
fn pylons(b: &mut Build, stage: u8) {
    let k = burnt(stage);
    let zs = [-40., -12., 16., 44., 72.];
    let top = DECK_HEIGHT - THICK;
    for s in [-1., 1.] {
        let mut heads = Vec::new();
        for &z in &zs {
            let x = if z > 60. { 18. } else { HALF - 1.2 };
            let inner = side_x(z) - 1.5;
            // The blister: a bulge from her side out under the pylon.
            let (x0, x1) = if s > 0. {
                (inner, x + 1.8)
            } else {
                (-x - 1.8, -inner)
            };
            solid(
                &mut b.body,
                Vec3::new(x0, -1.6, z - 2.4),
                Vec3::new(x1, 3.2, z + 2.4),
                scorched(HULL, k),
                scorched(RUST_DARK, k),
            );
            let foot = Vec3::new(s * x, 3.2, z);
            hexa(
                &mut b.body,
                box8(
                    foot - Vec3::new(1.3, 0.3, 1.6),
                    Vec3::new(2.6, top - 2.9, 3.2),
                ),
                scorched(GALLERY, k),
            );
            // A hazard band at the pylon's foot.
            for r in 0..3 {
                let y = 3.2 + 0.8 + r as f32 * 0.6;
                let paint = if r % 2 == 0 {
                    scorched(HAZARD, k)
                } else {
                    HAZARD_DARK
                };
                hexa(
                    &mut b.body,
                    box8(
                        foot + Vec3::new(-1.36, y - 3.2, -1.66),
                        Vec3::new(2.72, 0.6, 3.32),
                    ),
                    paint,
                );
            }
            lamp(&mut b.glow, foot + Vec3::new(s * 1.5, 6., 0.), 0.8, LAMP);
            heads.push((foot, Vec3::new(s * x, top, z)));
        }
        for w in heads.windows(2) {
            let ((f0, h0), (f1, h1)) = (w[0], w[1]);
            let lo = |p: Vec3| p + Vec3::Y * 6.;
            strut(
                &mut b.body,
                lo(f0),
                h1 - Vec3::Y * 1.,
                0.7,
                scorched(IRON, k),
            );
            strut(
                &mut b.body,
                lo(f1),
                h0 - Vec3::Y * 1.,
                0.7,
                scorched(IRON, k),
            );
        }
    }
}

/// Warren trusses under the flight deck: one along each edge, and one across her at
/// every pylon station, all well above her turrets.
fn trusses(b: &mut Build, stage: u8) {
    let k = burnt(stage);
    let paint = scorched(IRON, k);
    let (lo, hi) = (DECK_HEIGHT - THICK - 2.4, DECK_HEIGHT - THICK);
    for (z0, z1) in spans(stage) {
        let (z0, z1) = (z0.max(FORE + 9.) + 0.5, z1 - 1.);
        for s in [-1., 1.] {
            let x = s * (HALF - 1.2);
            zigzag(
                &mut b.body,
                Vec3::new(x, lo, z0),
                Vec3::new(x, lo, z1),
                hi - lo,
                0.5,
                paint,
            );
        }
    }
    for z in [-40., -12., 16., 44., 72.] {
        if !spans(stage).iter().any(|&(z0, z1)| z > z0 && z < z1) {
            continue;
        }
        zigzag(
            &mut b.body,
            Vec3::new(-HALF + 1.2, lo, z),
            Vec3::new(HALF - 1.2, lo, z),
            hi - lo,
            0.5,
            paint,
        );
    }
}

/// A flat Warren truss: a bottom chord from `a` to `c` and diagonals zig-zagging up
/// `rise` to the deck above, a bay about every `rise * 2`.
fn zigzag(m: &mut Facets, a: Vec3, c: Vec3, rise: f32, width: f32, color: Color) {
    strut(m, a, c, width, color);
    let bays = ((c - a).length() / (rise * 2.)).ceil().max(1.) as usize;
    for i in 0..bays {
        let (p, q) = (
            a.lerp(c, i as f32 / bays as f32),
            a.lerp(c, (i + 1) as f32 / bays as f32),
        );
        let up = Vec3::Y * rise;
        strut(m, p, p.lerp(q, 0.5) + up, width * 0.8, color);
        strut(m, p.lerp(q, 0.5) + up, q, width * 0.8, color);
    }
}

/// Eight corners of an axis-aligned box from `min`, `size` across, for `hexa`.
fn box8(min: Vec3, size: Vec3) -> [Vec3; 8] {
    let c = |x: f32, y: f32, z: f32| min + Vec3::new(x * size.x, y * size.y, z * size.z);
    [
        c(0., 0., 0.),
        c(1., 0., 0.),
        c(1., 0., 1.),
        c(0., 0., 1.),
        c(0., 1., 0.),
        c(1., 1., 0.),
        c(1., 1., 1.),
        c(0., 1., 1.),
    ]
}

// ---------------------------------------------------------------------------------
// The flight deck.

/// The deck's spans, fore to aft. Wrecked, she loses a span aft of her island, its
/// broken ends glowing.
fn spans(stage: u8) -> Vec<(f32, f32)> {
    if stage >= 2 {
        vec![(FORE, 27.), (39., AFT)]
    } else {
        vec![(FORE, AFT)]
    }
}

/// The deck's plan from `z0` to `z1`: chamfered at her forward edge.
fn deck_plan(z0: f32, z1: f32) -> Vec<Vec3> {
    let y = DECK_HEIGHT - THICK;
    let mut plan = Vec::new();
    if z0 <= FORE {
        plan.push(Vec3::new(-15., y, z0));
        plan.push(Vec3::new(15., y, z0));
        plan.push(Vec3::new(HALF, y, z0 + 9.));
    } else {
        plan.push(Vec3::new(-HALF, y, z0));
        plan.push(Vec3::new(HALF, y, z0));
    }
    plan.push(Vec3::new(HALF, y, z1));
    plan.push(Vec3::new(-HALF, y, z1));
    if z0 <= FORE {
        plan.push(Vec3::new(-HALF, y, z0 + 9.));
    }
    plan
}

/// The flight deck: a thick slab on the towers and pylons, its underside ribbed, with
/// a lit gallery round its edge.
fn flight_deck(b: &mut Build, stage: u8) {
    let k = burnt(stage);
    for (z0, z1) in spans(stage) {
        let plan = deck_plan(z0, z1);
        prism(
            &mut b.body,
            &plan,
            Vec3::Y * THICK,
            1.,
            scorched(GALLERY, k),
            scorched(FLIGHT, k),
        );
        face(&mut b.body, &plan, -Vec3::Y, scorched(GALLERY, k));
        gallery(b, &plan, stage);
        for z in [z0 + 6., (z0 + z1) / 2., z1 - 6.] {
            solid(
                &mut b.body,
                Vec3::new(-HALF + 1., DECK_HEIGHT - THICK - 1.2, z - 0.6),
                Vec3::new(HALF - 1., DECK_HEIGHT - THICK, z + 0.6),
                scorched(IRON, k),
                scorched(IRON, k),
            );
        }
        if stage >= 2 {
            let y = DECK_HEIGHT + 0.05;
            for z in [z0, z1] {
                if z == FORE || z == AFT {
                    continue;
                }
                ragged(b, z, y, if z == z0 { 1. } else { -1. });
            }
        }
    }
    if stage >= 1 {
        burn_marks(b, stage);
    }
}

/// A gallery of lit windows round the deck's edge face.
fn gallery(b: &mut Build, plan: &[Vec3], stage: u8) {
    let n = plan.len();
    let centre = plan.iter().copied().sum::<Vec3>() / n as f32;
    for i in 0..n {
        let (p, q) = (plan[i], plan[(i + 1) % n]);
        let mid = (p + q) / 2.;
        let out = Vec3::new(mid.x - centre.x, 0., mid.z - centre.z);
        let normal = (q - p).cross(Vec3::Y);
        let out = if normal.dot(out) >= 0. {
            normal
        } else {
            -normal
        };
        let len = (q - p).length();
        let count = (len / 2.2) as usize;
        if count == 0 {
            continue;
        }
        let step = (q - p) / count as f32;
        windows(
            &mut b.glow,
            p + step * 0.5 + Vec3::Y * 0.45,
            step,
            out,
            count,
            0.9,
            0.6,
            dark(stage),
            WINDOW,
        );
    }
}

/// The broken end of a deck span at `z`: jagged plates and fire along the break.
/// `toward` is +1 when the deck lies aft of the break.
fn ragged(b: &mut Build, z: f32, y: f32, toward: f32) {
    for i in 0..7 {
        let x = -HALF + 3. + i as f32 * 6.;
        let reach = 1. + hash(i as u32 + (z as i32 as u32)) * 3.;
        let p = Vec3::new(x, y - 0.6, z);
        let tooth = [
            p + Vec3::new(-2.2, -0.5, 0.),
            p + Vec3::new(2.2, -0.5, 0.),
            p + Vec3::new(0.4, -1.9, -toward * reach),
        ];
        prism(&mut b.body, &tooth, Vec3::Y * 0.5, 1., SOOT, SOOT);
        flames(
            &mut b.glow,
            Vec3::new(x, y, z + toward * 1.2),
            2.2 + hash(i as u32 + 9) * 2.,
        );
    }
    let strip = [
        Vec3::new(-HALF, y, z),
        Vec3::new(HALF, y, z),
        Vec3::new(HALF, y, z + toward * 2.5),
        Vec3::new(-HALF, y, z + toward * 2.5),
    ];
    face(&mut b.glow, &strip, Vec3::Y, FURNACE);
}

/// Scorch and fire on the deck once she is battered: black burns, and burning holes.
fn burn_marks(b: &mut Build, stage: u8) {
    let y = DECK_HEIGHT + 0.04;
    let marks: &[(f32, f32, f32)] = if stage >= 2 {
        &[
            (-8., -30., 6.),
            (6., -6., 5.),
            (-10., 56., 7.),
            (9., 70., 5.),
        ]
    } else {
        &[(-8., -30., 7.), (5., 40., 6.), (9., 64., 5.5)]
    };
    for (i, &(x, z, r)) in marks.iter().enumerate() {
        let c = Vec3::new(x, y, z);
        patch(&mut b.body, c, r, i as u32, SOOT);
        patch(
            &mut b.glow,
            c + Vec3::Y * 0.03,
            r * 0.45,
            i as u32 + 7,
            FURNACE,
        );
        flames(&mut b.glow, c, r * 0.7);
    }
}

/// Paint on the flight deck: a dashed white centreline, white edge lines, a striped
/// round-down aft, striped lips forward and three elevators.
fn markings(b: &mut Build, stage: u8) {
    let k = burnt(stage) * 0.7;
    let y = DECK_HEIGHT + 0.03;
    let white = scorched(PAINT, k);
    let live = |z: f32| {
        spans(stage)
            .iter()
            .any(|&(z0, z1)| z > z0 + 0.5 && z < z1 - 0.5)
    };
    let mut z = FORE + 3.;
    while z < AFT - 6. {
        if live(z) && live(z + 4.) {
            flat(
                &mut b.body,
                Vec3::new(-0.5, y, z),
                Vec3::new(0.5, y, z + 4.),
                white,
            );
        }
        z += 7.;
    }
    for s in [-1., 1.] {
        for (z0, z1) in spans(stage) {
            let z0 = z0.max(FORE + 9.);
            flat(
                &mut b.body,
                Vec3::new(s * (HALF - 1.6) - 0.3, y, z0 + 0.5),
                Vec3::new(s * (HALF - 1.6) + 0.3, y, z1 - 0.5),
                white,
            );
        }
    }
    // Elevators: darker plates edged in hazard paint.
    for &(x, z) in &[(-11., -20.), (-11., 30.), (0., 47.)] {
        if !live(z - 5.) || !live(z + 5.) {
            continue;
        }
        flat(
            &mut b.body,
            Vec3::new(x - 5., y, z - 5.),
            Vec3::new(x + 5., y, z + 5.),
            scorched(HAZARD, k),
        );
        flat(
            &mut b.body,
            Vec3::new(x - 4.4, y + 0.01, z - 4.4),
            Vec3::new(x + 4.4, y + 0.01, z + 4.4),
            scorched(IRON, k),
        );
    }
    // Hazard stripes on the deck's forward lip and its aft round-down.
    let (lo, hi) = (DECK_HEIGHT - THICK, DECK_HEIGHT);
    let fore = [
        Vec3::new(-15., lo, FORE),
        Vec3::new(15., lo, FORE),
        Vec3::new(15., hi, FORE),
        Vec3::new(-15., hi, FORE),
    ];
    stripes(
        &mut b.body,
        fore,
        -Vec3::Z,
        16,
        0.6,
        scorched(HAZARD, k),
        HAZARD_DARK,
    );
    let aft = [
        Vec3::new(HALF, lo, AFT),
        Vec3::new(-HALF, lo, AFT),
        Vec3::new(-HALF, hi, AFT),
        Vec3::new(HALF, hi, AFT),
    ];
    stripes(
        &mut b.body,
        aft,
        Vec3::Z,
        20,
        0.6,
        scorched(HAZARD, k),
        HAZARD_DARK,
    );
    flat(
        &mut b.body,
        Vec3::new(-HALF + 0.5, y, AFT - 3.),
        Vec3::new(HALF - 0.5, y, AFT - 0.5),
        scorched(HAZARD, k),
    );
    let mut x = -HALF + 0.5;
    while x < HALF - 2. {
        flat(
            &mut b.body,
            Vec3::new(x, y + 0.01, AFT - 3.),
            Vec3::new(x + 1.6, y + 0.01, AFT - 0.5),
            HAZARD_DARK,
        );
        x += 3.2;
    }
}

/// Lamps along both deck edges and down her landing line; red at the corners. Fewer
/// burn as she is battered.
fn deck_lights(b: &mut Build, stage: u8) {
    let y = DECK_HEIGHT + 0.35;
    let lost = [0.0, 0.4, 0.75][usize::from(stage.min(2))];
    let live = |z: f32| {
        spans(stage)
            .iter()
            .any(|&(z0, z1)| z > z0 + 0.5 && z < z1 - 0.5)
    };
    let mut i = 0u32;
    let mut z = FORE + 10.;
    while z < AFT - 1. {
        for s in [-1., 1.] {
            i += 1;
            if hash(i * 13) < lost || !live(z) {
                continue;
            }
            lamp(&mut b.glow, Vec3::new(s * (HALF - 0.5), y, z), 0.7, WINDOW);
        }
        z += 5.;
    }
    // A line of landing lights down the centre, aft.
    let mut z = 30.;
    while z < AFT - 2. {
        i += 1;
        if hash(i * 7) >= lost && live(z) {
            lamp(&mut b.glow, Vec3::new(0., y - 0.2, z), 0.6, SEARCH);
        }
        z += 4.;
    }
    for (x, z) in [
        (-15., FORE + 0.5),
        (15., FORE + 0.5),
        (-HALF + 0.5, AFT - 0.5),
        (HALF - 0.5, AFT - 0.5),
    ] {
        lamp(&mut b.glow, Vec3::new(x, y + 0.2, z), 1.1, LAMP);
    }
    // The landing mirror on her port quarter, a pale lens that stays lit.
    let at = Vec3::new(-HALF + 0.3, DECK_HEIGHT, 52.);
    slab(&mut b.body, at, Vec3::new(0.6, 1.6, 3.), IRON, IRON);
    face(
        &mut b.glow,
        &[
            at + Vec3::new(0.32, 0.4, -1.2),
            at + Vec3::new(0.32, 0.4, 1.2),
            at + Vec3::new(0.32, 1.3, 1.2),
            at + Vec3::new(0.32, 1.3, -1.2),
        ],
        Vec3::X,
        FROST,
    );
}

/// Two catapult tracks running aft from the forward edge, each with a glowing shuttle
/// at the launch point and a blast deflector behind.
fn catapults(b: &mut Build, stage: u8) {
    let k = burnt(stage);
    let y = DECK_HEIGHT + 0.04;
    for (i, &cat) in CATAPULTS.iter().enumerate() {
        flat(
            &mut b.body,
            Vec3::new(cat.x - 0.35, y, FORE + 0.5),
            Vec3::new(cat.x + 0.35, y, FORE + 30.),
            scorched(IRON, k * 0.5),
        );
        let mut z = FORE + 3.;
        while z < FORE + 30. {
            flat(
                &mut b.glow,
                Vec3::new(cat.x - 0.15, y + 0.01, z),
                Vec3::new(cat.x + 0.15, y + 0.01, z + 1.),
                if stage >= 1 && i == 1 {
                    FURNACE
                } else {
                    SEARCH
                },
            );
            z += 4.;
        }
        lamp(
            &mut b.glow,
            Vec3::new(cat.x, DECK_HEIGHT + 0.5, FORE + 1.),
            1.2,
            if stage >= 1 && i == 1 { LAMP } else { SEARCH },
        );
        // The blast deflector, raised behind the shuttle.
        let z = FORE + 32.;
        let foot = [
            Vec3::new(cat.x - 3., DECK_HEIGHT - 0.2, z),
            Vec3::new(cat.x + 3., DECK_HEIGHT - 0.2, z),
        ];
        let top = [
            foot[0] + Vec3::new(0., 2.2, 1.2),
            foot[1] + Vec3::new(0., 2.2, 1.2),
        ];
        let front = [foot[0], foot[1], top[1], top[0]];
        let back = Vec3::new(0., -0.48, 0.88) * 0.35;
        hexa(
            &mut b.body,
            [
                front[0],
                front[1],
                front[1] + back,
                front[0] + back,
                front[3],
                front[2],
                front[2] + back,
                front[3] + back,
            ],
            scorched(IRON, k),
        );
        stripes(
            &mut b.body,
            inset(front, 0.1),
            Vec3::new(0., 1., -1.8),
            6,
            0.6,
            scorched(HAZARD, k),
            HAZARD_DARK,
        );
    }
}

// ---------------------------------------------------------------------------------
// The island.

/// Her island on the starboard deck edge: a lit tower with a bridge band, a raked
/// funnel and a lattice mast with radar. Askew when battered, a burning stump wrecked.
fn island(b: &mut Build, stage: u8) {
    let k = burnt(stage);
    let y = DECK_HEIGHT;
    let (wall, roof) = (scorched(HULL, k), scorched(IRON, k));
    if stage >= 2 {
        house(
            b,
            Vec3::new(13., y, 0.),
            Vec3::new(20., y + 5., 20.),
            wall,
            roof,
            1,
            0.9,
        );
        patch(&mut b.glow, Vec3::new(16.5, y + 5.06, 10.), 3.2, 3, FURNACE);
        flames(&mut b.glow, Vec3::new(16., y + 5., 6.), 5.);
        flames(&mut b.glow, Vec3::new(17., y + 5., 15.), 4.);
        for i in 0..4 {
            let p = Vec3::new(14. + hash(i + 1) * 5., y + 5., 2. + i as f32 * 5.);
            tier(
                &mut b.body,
                p,
                Vec3::new(1.8, 2. + hash(i + 3) * 4., 1.8),
                0.25,
                roof,
                SOOT,
            );
        }
        return;
    }
    house(
        b,
        Vec3::new(13., y, -2.),
        Vec3::new(20.4, y + 12., 22.),
        wall,
        roof,
        4,
        dark(stage),
    );
    house(
        b,
        Vec3::new(12.2, y + 12., 0.),
        Vec3::new(20.8, y + 16.5, 13.),
        scorched(PLATE, k),
        roof,
        1,
        dark(stage) * 0.3,
    );
    house(
        b,
        Vec3::new(14., y + 16.5, 2.),
        Vec3::new(19.6, y + 20.5, 10.),
        wall,
        roof,
        1,
        dark(stage),
    );
    // The bridge band of windows facing forward.
    face(
        &mut b.glow,
        &[
            Vec3::new(12.4, y + 13.8, -0.06),
            Vec3::new(20.6, y + 13.8, -0.06),
            Vec3::new(20.6, y + 15.4, -0.06),
            Vec3::new(12.4, y + 15.4, -0.06),
        ],
        -Vec3::Z,
        WINDOW,
    );
    // Hazard paint round the island's foot.
    let (a, c) = (Vec3::new(12.98, y, 22.), Vec3::new(12.98, y, -2.));
    stripes(
        &mut b.body,
        [a, c, c + Vec3::Y * 1.2, a + Vec3::Y * 1.2],
        -Vec3::X,
        16,
        0.5,
        scorched(HAZARD, k),
        HAZARD_DARK,
    );
    // The raked funnel aft on the island.
    let foot = Vec3::new(17., y + 10., 17.);
    let top = foot + Vec3::new(1.5, 15., 3.5);
    let axis = (top - foot).normalize();
    drum(&mut b.body, foot, top, 3.1, scorched(HULL, k));
    drum(
        &mut b.body,
        top - axis * 2.8,
        top - axis * 1.6,
        3.2,
        scorched(CRIMSON, k),
    );
    drum(&mut b.body, top, top + axis * 0.2, 2.4, SOOT);
    // The mast and its radar.
    let base = Vec3::new(16.8, y + 20.5, 6.);
    let head = if stage == 0 {
        base + Vec3::Y * 15.
    } else {
        base + Vec3::new(-4., 10., 2.5)
    };
    lattice(&mut b.body, base, head, 1.8, scorched(IRON, k));
    let radar = head - (head - base).normalize() * 3.;
    solid(
        &mut b.body,
        radar + Vec3::new(-4., -0.7, -0.3),
        radar + Vec3::new(4., 0.7, 0.3),
        scorched(PLATE, k),
        scorched(PLATE, k),
    );
    strut(
        &mut b.body,
        head - (head - base).normalize() * 7. - Vec3::X * 3.5,
        head - (head - base).normalize() * 7. + Vec3::X * 3.5,
        0.3,
        scorched(IRON, k),
    );
    lamp(&mut b.glow, head + Vec3::Y * 0.7, 1.6, LAMP);
    searchlight(b, Vec3::new(13.2, y + 16.5, 0.6), stage);
    searchlight(b, Vec3::new(19.8, y + 16.5, 0.6), stage);
}

// ---------------------------------------------------------------------------------
// Planes.

/// Her wings spotted on deck: two on the catapults and a park aft. Fewer survive as
/// she is battered; the wrecked ones are burnt hulks.
fn planes(b: &mut Build, stage: u8) {
    let mut spots = vec![
        (CATAPULTS[0] + Vec3::Z * 8., 0.),
        (CATAPULTS[1] + Vec3::Z * 8., 0.),
    ];
    for row in 0..2 {
        for col in 0..2 {
            let x = if col == 0 { -9.5 } else { 9.5 };
            let z = 62. + row as f32 * 13.;
            spots.push((
                Vec3::new(x, DECK_HEIGHT, z),
                0.3 * if (row + col) % 2 == 0 { 1. } else { -1. },
            ));
        }
    }
    spots.push((Vec3::new(-11., DECK_HEIGHT, -20.), 0.));
    for (i, &(at, yaw)) in spots.iter().enumerate() {
        let at = at.with_y(DECK_HEIGHT);
        let gone = match stage {
            0 => false,
            1 => i % 3 == 1,
            _ => i % 2 == 0,
        };
        if gone {
            continue;
        }
        plane(b, at, yaw, stage);
    }
}

/// One plane standing on `at`, nose forward turned by `yaw`: fuselage, wings, tail and
/// a glowing cockpit. Wrecked planes are sooty and burning.
fn plane(b: &mut Build, at: Vec3, yaw: f32, stage: u8) {
    let k = burnt(stage);
    let body = if stage >= 2 {
        SOOT
    } else {
        scorched(Color::srgb_u8(128, 136, 124), k)
    };
    // Sizes in tenths of her span, so one number scales the whole plane.
    let u = 1.35;
    let fwd = Vec3::new(yaw.sin(), 0., -yaw.cos()) * u;
    let side = Vec3::new(-fwd.z, 0., fwd.x);
    let lift = Vec3::Y * 1.1 * u;
    let nose = at + lift + fwd * 4.5;
    let tail = at + lift + Vec3::Y * 0.3 * u - fwd * 4.5;
    strut(&mut b.body, nose, tail, 1.3 * u, body);
    // Wings and tailplane as flat plates.
    let wing = |c: Vec3, span: f32, chord: f32| {
        let (a, v) = (side * span / 2., fwd * chord / 2.);
        [c - a - v, c + a - v, c + a + v, c - a + v]
    };
    plate(
        &mut b.body,
        wing(at + lift + fwd * 0.8 - Vec3::Y * 0.3 * u, 12., 2.4),
        0.3,
        body,
    );
    plate(&mut b.body, wing(tail, 4.6, 1.4), 0.25, body);
    strut(
        &mut b.body,
        tail,
        tail + Vec3::Y * 1.8 * u - fwd * 0.4,
        0.3,
        body,
    );
    // Engines on the wing and a glowing cockpit.
    for s in [-1., 1.] {
        let e = at + lift + side * s * 3. + fwd * 1.6 - Vec3::Y * 0.3 * u;
        drum(&mut b.body, e - fwd * 1.5, e + fwd * 1.2, 0.6 * u, body);
    }
    if stage >= 2 {
        flames(&mut b.glow, at + lift, 2.6);
    } else {
        lamp(
            &mut b.glow,
            at + lift + fwd * 2.6 + Vec3::Y * 0.8 * u,
            1.1,
            WINDOW,
        );
    }
}

// ---------------------------------------------------------------------------------
// Small helpers.

/// A flat convex polygon wound to face along `out`.
fn face(m: &mut Facets, pts: &[Vec3], out: Vec3, c: Color) {
    let n = (pts[1] - pts[0]).cross(pts[2] - pts[0]);
    let flip = n.dot(out) < 0.;
    for i in 1..pts.len() - 1 {
        if flip {
            m.triangle([pts[0], pts[i + 1], pts[i]], c);
        } else {
            m.triangle([pts[0], pts[i], pts[i + 1]], c);
        }
    }
}

/// A quad drawn in by `d` toward its middle, so paint laid on a face stays inside
/// its edges.
fn inset(q: [Vec3; 4], d: f32) -> [Vec3; 4] {
    let mid = (q[0] + q[1] + q[2] + q[3]) / 4.;
    q.map(|p| p + (mid - p).normalize() * d)
}

/// A flat rectangle of paint lying on the deck from `a` to `c` (x and z), facing up.
fn flat(m: &mut Facets, a: Vec3, c: Vec3, color: Color) {
    face(
        m,
        &[
            a,
            Vec3::new(c.x, a.y, a.z),
            Vec3::new(c.x, a.y, c.z),
            Vec3::new(a.x, a.y, c.z),
        ],
        Vec3::Y,
        color,
    );
}

/// A closed six-faced solid from four floor corners and the four roof corners above
/// them, in the same order. Each face is wound out from the solid's middle.
fn hexa(m: &mut Facets, p: [Vec3; 8], c: Color) {
    let mid = p.iter().copied().sum::<Vec3>() / 8.;
    let faces = [
        [0, 3, 2, 1],
        [4, 5, 6, 7],
        [0, 1, 5, 4],
        [1, 2, 6, 5],
        [2, 3, 7, 6],
        [3, 0, 4, 7],
    ];
    for f in faces {
        let q = f.map(|i| p[i]);
        let ctr = (q[0] + q[1] + q[2] + q[3]) / 4.;
        face(m, &[q[0], q[1], q[2]], ctr - mid, c);
        face(m, &[q[0], q[2], q[3]], ctr - mid, c);
    }
}

/// A thin plate from a flat quad, `th` thick: a wing or a tailplane.
fn plate(m: &mut Facets, q: [Vec3; 4], th: f32, c: Color) {
    let up = Vec3::Y * th / 2.;
    hexa(
        m,
        [
            q[0] - up,
            q[1] - up,
            q[2] - up,
            q[3] - up,
            q[0] + up,
            q[1] + up,
            q[2] + up,
            q[3] + up,
        ],
        c,
    );
}

/// A ragged round patch lying flat at `at`, `r` across, facing up.
fn patch(m: &mut Facets, at: Vec3, r: f32, seed: u32, color: Color) {
    let ring: Vec<Vec3> = (0..8)
        .map(|i| {
            let a = i as f32 * std::f32::consts::TAU / 8.;
            let rr = r * (0.6 + 0.4 * hash(seed * 31 + i));
            at + Vec3::new(a.cos() * rr, 0., a.sin() * rr)
        })
        .collect();
    face(m, &ring, Vec3::Y, color);
}

/// A fire: a glowing four-sided flame standing on `at`, `size` high.
fn flames(glow: &mut Facets, at: Vec3, size: f32) {
    let r = size * 0.45;
    let tip = at + Vec3::new(0.15 * size, size * 1.3, 0.1 * size);
    let base = [
        at + Vec3::X * r,
        at + Vec3::Z * r,
        at - Vec3::X * r,
        at - Vec3::Z * r,
    ];
    for i in 0..4 {
        let (p, q) = (base[i], base[(i + 1) % 4]);
        let out = (p + q) / 2. - at;
        let color = if i % 2 == 0 { FURNACE } else { WINDOW };
        face(glow, &[p, q, tip], out + Vec3::Y * 0.2, color);
    }
}
