//! The Twin-Hull Fortress: two armoured hulls yoked side by side by a great bridge
//! high above their turrets. The bridge carries a pagoda keep and a four-barrel
//! bridge gun that glows at the muzzles.
use super::kit::*;

pub const FRAME: &Frame = &PARLIAMENT;

/// Metres between the two hulls' centrelines; the consort lies to starboard.
pub const SPAN: f32 = 44.;

/// Draw the consort beside the lead in `build`, to check the pair. Off in the game.
const PREVIEW_PAIR: bool = false;

/// The bridge gun's muzzle, the middle of its four barrels' mouths, in the lead's space.
pub const BRIDGE_GUN: Vec3 = Vec3::new(MID, GUN_Y, -27.);

/// Searchlights on the bridge-end towers and red lamps on the keep and piers, in the
/// lead's space.
pub const BEACONS: &[Vec3] = &[
    Vec3::new(TOWER_IN, 34.1, -1.45),
    Vec3::new(SPAN - TOWER_IN, 34.1, -1.45),
    Vec3::new(MID, 53.5, 3.5),
    Vec3::new(PIER, 17.9, -4.6),
    Vec3::new(SPAN - PIER, 17.9, -4.6),
    Vec3::new(TOWER_IN, 35.8, 0.),
    Vec3::new(SPAN - TOWER_IN, 35.8, 0.),
];

/// The middle of the bridge, where the keep and the gun stand.
const MID: f32 = SPAN / 2.;
/// Height of the bridge deck and of the bridge gun's bore.
const BRIDGE_Y: f32 = 21.;
const GUN_Y: f32 = 25.;
/// The bridge girder's underside, where it rests on the piers.
const GIRDER_Y: f32 = 17.;
/// The lead pier's centre, off her starboard side; the consort's mirrors it.
const PIER: f32 = 14.6;
/// The bridge-end searchlight towers stand over each hull's inner deck.
const TOWER_IN: f32 = 3.6;

/// The hull plan: a blunt armoured prow, slab sides and a square stern.
const PLAN: [(f32, f32); 14] = [
    (-2.6, -43.),
    (2.6, -43.),
    (7.4, -34.),
    (10., -20.),
    (10.4, -4.),
    (10.3, 20.),
    (9., 32.),
    (6., 38.),
    (-6., 38.),
    (-9., 32.),
    (-10.3, 20.),
    (-10.4, -4.),
    (-10., -20.),
    (-7.4, -34.),
];

const ACCENT: Color = Color::srgb_u8(255, 150, 40);

/// The lead hull, the great bridge, its keep and its gun.
pub fn build(b: &mut Build, stage: u8) {
    twin_hull(b, stage, 0.);
    abutment(b, stage, 0., 1.);
    bridge(b, stage);
    end_tower(b, stage, TOWER_IN, false);
    end_tower(b, stage, SPAN - TOWER_IN, true);
    hub(b, stage);
    bridge_gun(b, stage);
    keep(b, stage);
    if PREVIEW_PAIR {
        consort_at(b, stage, SPAN);
    }
}

/// The starboard hull, yoked to the lead by the bridge the lead carries.
pub fn consort(b: &mut Build, stage: u8) {
    consort_at(b, stage, 0.);
}

fn consort_at(b: &mut Build, stage: u8, ox: f32) {
    twin_hull(b, stage, ox);
    abutment(b, stage, ox, -1.);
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

/// A thin sheet seen from both sides: a banner or a shutter.
fn sheet(m: &mut Facets, q: [Vec3; 4], color: Color) {
    let n = (q[1] - q[0]).cross(q[3] - q[0]).normalize() * 0.03;
    face(m, q.map(|p| p + n), n, color);
    face(m, q.map(|p| p - n), -n, color);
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
            Vec3::Y * size * (1.1 + 0.4 * hash(k + at.z as u32)),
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
    for k in 0..5 {
        let x = at.x + (hash(seed + k) - 0.5) * w;
        let z = at.z + (hash(seed + 40 + k) - 0.5) * d;
        let h = 1. + 2.5 * hash(seed + 80 + k);
        let s = 0.6 + 0.6 * hash(seed + 120 + k);
        let base = [
            Vec3::new(-s, 0., -s),
            Vec3::new(s, 0., -s),
            Vec3::new(0., 0., s),
        ]
        .map(|p| Vec3::new(x, at.y, z) + p);
        prism(m, &base, Vec3::new(0.3, h, 0.2), 0.1, SOOT, SOOT);
    }
}

// ---------------------------------------------------------------------------------
// Hulls.

/// One hull, centred at `ox` across.
fn twin_hull(b: &mut Build, stage: u8, ox: f32) {
    let d = FRAME.deck;
    let plan: Vec<(f32, f32)> = PLAN.iter().map(|&(x, z)| (x + ox, z)).collect();
    let hp = HullPaint {
        bottom: ANTIFOUL,
        boot: BOOT,
        sides: hull_paint(HULL, stage),
        deck: hull_paint(DECK, stage),
    };
    hull(&mut b.body, &plan, 3., d, 1., &hp);
    if stage >= 2 {
        fire(&mut b.glow, Vec3::new(ox - 2., d, -38.5), 2.6);
        fire(&mut b.glow, Vec3::new(ox + 1.5, d, 34.), 3.);
    }
    // The armour belt stands proud of her sides with a ledge on top.
    let belt: Vec<(f32, f32)> = PLAN
        .iter()
        .map(|&(x, z)| (x * 1.07 + ox, z * 1.012))
        .collect();
    let bp = HullPaint {
        bottom: IRON,
        boot: IRON,
        sides: hull_paint(PLATE, stage),
        deck: hull_paint(IRON, stage),
    };
    hull(&mut b.body, &belt, 0.6, 2.5, 1., &bp);
    belt_seams(b, stage, ox);
    prow_vents(b, ox);
    side_ports(b, stage, ox);
    rust_runs(b, stage, ox);
}

/// Dark seams between the belt's plates, so the armour reads as bolted slabs.
fn belt_seams(b: &mut Build, stage: u8, ox: f32) {
    let r = 10.4 * 1.07 + 0.05;
    for k in 0..7 {
        let z = -18. + k as f32 * 6.;
        for s in [-1., 1.] {
            let x = ox + s * r;
            face(
                &mut b.body,
                [
                    Vec3::new(x, 0.3, z - 0.15),
                    Vec3::new(x, 0.3, z + 0.15),
                    Vec3::new(x, 2.5, z + 0.15),
                    Vec3::new(x, 2.5, z - 0.15),
                ],
                Vec3::X * s,
                paint(IRON, stage),
            );
        }
    }
}

/// Grilles in the faces of her prow, as the concept's bow vents.
fn prow_vents(b: &mut Build, ox: f32) {
    for s in [-1., 1.] {
        let (a, c) = (
            Vec3::new(ox + s * 2.6, 0., -43.),
            Vec3::new(ox + s * 7.4, 0., -34.),
        );
        let along = c - a;
        let out = Vec3::new(s * along.z.abs(), 0., -along.x.abs()).normalize() * 0.1;
        let p = |t: f32, y: f32| a.lerp(c, t) + Vec3::Y * y + out;
        face(
            &mut b.body,
            [p(0.25, 2.6), p(0.7, 2.6), p(0.7, 3.8), p(0.25, 3.8)],
            out,
            SOOT,
        );
        for k in 0..4 {
            let t = 0.3 + k as f32 * 0.12;
            face(
                &mut b.body,
                [
                    p(t, 2.6) + out,
                    p(t + 0.04, 2.6) + out,
                    p(t + 0.04, 3.8) + out,
                    p(t, 3.8) + out,
                ],
                out,
                PLATE,
            );
        }
    }
}

/// A row of lit ports along each side above the belt.
fn side_ports(b: &mut Build, stage: u8, ox: f32) {
    for s in [-1., 1.] {
        windows(
            &mut b.glow,
            Vec3::new(ox + s * 10.42, 3., -16.),
            Vec3::Z * 2.5,
            Vec3::X * s,
            15,
            0.9,
            0.55,
            dark(stage),
            WINDOW,
        );
    }
}

/// Rust running down from her deck edge.
fn rust_runs(b: &mut Build, stage: u8, ox: f32) {
    for k in 0..16u32 {
        let s = if k % 2 == 0 { -1. } else { 1. };
        let z = -18. + 36. * hash(k * 7 + 3);
        let len = 0.6 + 1.0 * hash(k * 11 + 5);
        let x = ox + s * 10.43;
        let y0 = FRAME.deck - 0.1;
        face(
            &mut b.body,
            [
                Vec3::new(x, y0 - len, z - 0.12),
                Vec3::new(x, y0 - len, z + 0.12),
                Vec3::new(x, y0, z + 0.2),
                Vec3::new(x, y0, z - 0.2),
            ],
            Vec3::X * s,
            paint(RUST, stage),
        );
    }
}

/// A hull's bridge pier: a sponson off her inner side (`inner`, +1 starboard) and the
/// armoured pier the bridge girder rests on.
fn abutment(b: &mut Build, stage: u8, ox: f32, inner: f32) {
    let s = inner;
    let cx = ox + s * PIER;
    let sponson: Vec<(f32, f32)> = [(9.8, -5.5), (17.6, -4.6), (17.6, 4.6), (9.8, 5.5)]
        .iter()
        .map(|&(x, z)| (ox + s * x, z))
        .collect();
    let sp = HullPaint {
        bottom: ANTIFOUL,
        boot: BOOT,
        sides: paint(HULL, stage),
        deck: paint(DECK, stage),
    };
    hull(&mut b.body, &sponson, 2.5, 3.2, 1., &sp);
    let (x0, x1) = (cx - 3., cx + 3.);
    block(
        &mut b.body,
        Vec3::new(x0, 3.2, -3.6),
        Vec3::new(x1, GIRDER_Y, 3.6),
        paint(PLATE, stage),
        paint(IRON, stage),
    );
    // A corbel flares out under the girder.
    let cap = [
        Vec3::new(x0, 14.5, -3.6),
        Vec3::new(x1, 14.5, -3.6),
        Vec3::new(x1, 14.5, 3.6),
        Vec3::new(x0, 14.5, 3.6),
    ];
    prism(
        &mut b.body,
        &cap,
        Vec3::Y * 2.5,
        1.3,
        paint(HULL, stage),
        paint(IRON, stage),
    );
    // Buttress fins fore and aft.
    for z in [-1., 1.] {
        let base = [
            Vec3::new(cx - 0.8, 3.2, z * 3.6),
            Vec3::new(cx + 0.8, 3.2, z * 3.6),
            Vec3::new(cx, 3.2, z * 7.),
        ];
        prism(
            &mut b.body,
            &base,
            Vec3::Y * 9.,
            0.25,
            paint(HULL, stage),
            paint(IRON, stage),
        );
    }
    stripes(
        &mut b.body,
        [
            Vec3::new(x0, 3.3, -3.62),
            Vec3::new(x1, 3.3, -3.62),
            Vec3::new(x1, 5.3, -3.62),
            Vec3::new(x0, 5.3, -3.62),
        ],
        -Vec3::Z,
        8,
        0.5,
        HAZARD,
        HAZARD_DARK,
    );
    for r in 0..4 {
        let y = 7. + r as f32 * 2.2;
        for z in [-1., 1.] {
            windows(
                &mut b.glow,
                Vec3::new(x0 + 1., y, z * 3.6),
                Vec3::X * 2.,
                Vec3::Z * z,
                3,
                0.8,
                1.,
                dark(stage),
                WINDOW,
            );
        }
    }
    // Lattice braces rake up from the pier, clear over the turrets, to carry the
    // bridge's overhang above the hull.
    for z in [-3.4, 3.4] {
        let foot = Vec3::new(ox + s * 11.8, 11.6, z);
        let head = Vec3::new(ox + s * 4.2, GIRDER_Y - 0.4, z * 1.6);
        if stage >= 2 && z > 0. {
            lattice(
                &mut b.body,
                foot,
                foot.lerp(head, 0.45),
                1.5,
                paint(IRON, stage),
            );
        } else {
            lattice(&mut b.body, foot, head, 1.5, paint(IRON, stage));
        }
    }
    lamp(&mut b.glow, Vec3::new(cx, GIRDER_Y + 0.9, -4.6), 1.1, LAMP);
    lamp(&mut b.glow, Vec3::new(cx + s * 3.3, 12., 0.), 0.9, LAMP);
}

// ---------------------------------------------------------------------------------
// The great bridge.

/// The bridge deck and its trussed girders from hull to hull.
fn bridge(b: &mut Build, stage: u8) {
    let (x0, x1) = (1.5, SPAN - 1.5);
    solid(
        &mut b.body,
        Vec3::new(x0, GIRDER_Y, -6.),
        Vec3::new(x1, BRIDGE_Y, 6.),
        paint(HULL, stage),
        paint(DECK, stage),
    );
    // Trussed girders hang under its fore and aft edges.
    let low = GIRDER_Y - 4.;
    for z in [-5.6, 5.6] {
        let (a, c) = (PIER + 3., SPAN - PIER - 3.);
        strut(
            &mut b.body,
            Vec3::new(a, low, z),
            Vec3::new(c, low, z),
            0.7,
            paint(IRON, stage),
        );
        let bays = 6;
        for k in 0..=bays {
            let x = a + (c - a) * k as f32 / bays as f32;
            strut(
                &mut b.body,
                Vec3::new(x, low, z),
                Vec3::new(x, GIRDER_Y, z),
                0.5,
                paint(IRON, stage),
            );
            if k < bays {
                let xn = a + (c - a) * (k + 1) as f32 / bays as f32;
                let (y0, y1) = if k % 2 == 0 {
                    (low, GIRDER_Y)
                } else {
                    (GIRDER_Y, low)
                };
                strut(
                    &mut b.body,
                    Vec3::new(x, y0, z),
                    Vec3::new(xn, y1, z),
                    0.45,
                    paint(IRON, stage),
                );
            }
        }
    }
    // Hazard bands along the bridge's fore edge and a lit gallery under its lip.
    stripes(
        &mut b.body,
        [
            Vec3::new(x0, GIRDER_Y + 0.4, -6.02),
            Vec3::new(x1, GIRDER_Y + 0.4, -6.02),
            Vec3::new(x1, BRIDGE_Y - 0.4, -6.02),
            Vec3::new(x0, BRIDGE_Y - 0.4, -6.02),
        ],
        -Vec3::Z,
        28,
        0.6,
        HAZARD,
        HAZARD_DARK,
    );
    windows(
        &mut b.glow,
        Vec3::new(x0 + 1.5, GIRDER_Y + 0.8, 6.),
        Vec3::X * 2.6,
        Vec3::Z,
        15,
        1.2,
        1.2,
        dark(stage),
        WINDOW,
    );
    if stage < 2 {
        for z in [-6., 6.] {
            rail(
                &mut b.body,
                &[Vec3::new(x0, BRIDGE_Y, z), Vec3::new(MID - 8., BRIDGE_Y, z)],
                1.,
                BRASS,
            );
            rail(
                &mut b.body,
                &[Vec3::new(MID + 8., BRIDGE_Y, z), Vec3::new(x1, BRIDGE_Y, z)],
                1.,
                BRASS,
            );
        }
    }
    gatehouses(b, stage);
}

/// Small lit gatehouses on the bridge between the keep and the end towers.
fn gatehouses(b: &mut Build, stage: u8) {
    for x in [8.5, SPAN - 8.5] {
        let h = if stage >= 2 { 1.6 } else { 3.4 };
        house(
            b,
            Vec3::new(x - 2.5, BRIDGE_Y, -4.),
            Vec3::new(x + 2.5, BRIDGE_Y + h, 3.),
            paint(PLATE, stage),
            paint(IRON, stage),
            1,
            dark(stage),
        );
        if stage < 2 {
            stack(
                &mut b.body,
                Vec3::new(x, BRIDGE_Y + h, 1.5),
                4.5,
                0.7,
                paint(HULL, stage),
                CRIMSON,
            );
        } else {
            fire(&mut b.glow, Vec3::new(x, BRIDGE_Y + h, -0.5), 2.);
        }
    }
}

/// A lattice searchlight tower at a bridge end over a hull's deck. At stage 1 the
/// starboard tower leans; at stage 2 both are stumps.
fn end_tower(b: &mut Build, stage: u8, x: f32, starboard: bool) {
    let foot = Vec3::new(x, BRIDGE_Y, 0.);
    if stage >= 2 {
        lattice(
            &mut b.body,
            foot,
            foot + Vec3::Y * 4.,
            2.4,
            paint(IRON, stage),
        );
        wreckage(&mut b.body, foot + Vec3::Y * 4., 2., 2., 7 + x as u32);
        fire(&mut b.glow, foot + Vec3::Y * 1., 2.2);
        return;
    }
    let lean = if stage == 1 && starboard {
        Vec3::new(2.6, -1.2, -1.4)
    } else {
        Vec3::ZERO
    };
    let top = foot + Vec3::Y * 12. + lean;
    lattice(&mut b.body, foot, top, 2.4, paint(IRON, stage));
    slab(
        &mut b.body,
        top,
        Vec3::new(3.6, 0.5, 3.6),
        paint(PLATE, stage),
        paint(DECK, stage),
    );
    house(
        b,
        top + Vec3::new(-1.2, 0.5, -1.2),
        top + Vec3::new(1.2, 2.2, 1.2),
        paint(PLATE, stage),
        paint(IRON, stage),
        1,
        dark(stage),
    );
    // The searchlight looks ahead and outboard.
    let lens = top + Vec3::new(0., 1.1, -1.4);
    drum(
        &mut b.body,
        lens + Vec3::Z * 0.9,
        lens,
        0.9,
        paint(IRON, stage),
    );
    face(
        &mut b.glow,
        [
            lens + Vec3::new(-0.7, -0.7, -0.05),
            lens + Vec3::new(0.7, -0.7, -0.05),
            lens + Vec3::new(0.7, 0.7, -0.05),
            lens + Vec3::new(-0.7, 0.7, -0.05),
        ],
        -Vec3::Z,
        SEARCH,
    );
    lamp(&mut b.glow, top + Vec3::Y * 2.8, 0.9, LAMP);
}

// ---------------------------------------------------------------------------------
// The keep and its gun.

/// The hub: a hanging armoured keel under the middle of the bridge with a lit ring,
/// and the platform the keep and gun stand on.
fn hub(b: &mut Build, stage: u8) {
    let ring = [
        (-7., -15.),
        (7., -15.),
        (9., -11.),
        (9., 7.),
        (7., 10.),
        (-7., 10.),
        (-9., 7.),
        (-9., -11.),
    ];
    let base: Vec<Vec3> = ring
        .iter()
        .map(|&(x, z)| Vec3::new(MID + x, BRIDGE_Y, z))
        .collect();
    prism(
        &mut b.body,
        &base,
        -Vec3::Y * 8.,
        0.55,
        paint(HULL, stage),
        paint(IRON, stage),
    );
    block(
        &mut b.body,
        Vec3::new(MID - 9., BRIDGE_Y - 0.6, -15.),
        Vec3::new(MID + 9., BRIDGE_Y + 0.3, 10.),
        paint(PLATE, stage),
        paint(DECK, stage),
    );
    // The lit ring round the hub's waist.
    for i in 0..8 {
        let (p, q) = (base[i], base[(i + 1) % 8]);
        let out = Vec3::new(q.z - p.z, 0., p.x - q.x);
        let out = if out.dot((p + q) * 0.5 - Vec3::new(MID, BRIDGE_Y, -1.)) < 0. {
            -out
        } else {
            out
        };
        let n = out.normalize();
        let shrink = |v: Vec3, y: f32| {
            let s = 1. - 0.45 * (BRIDGE_Y - y) / 8.;
            Vec3::new(MID + (v.x - MID) * s, y, -1. + (v.z + 1.) * s) + n * 0.12
        };
        let (a, c) = (p.lerp(q, 0.12), p.lerp(q, 0.88));
        let col = if stage >= 2 && i % 2 == 0 {
            FURNACE
        } else {
            WINDOW
        };
        if stage >= 1 && i % 3 == 1 {
            continue;
        }
        face(
            &mut b.glow,
            [
                shrink(a, BRIDGE_Y - 2.6),
                shrink(c, BRIDGE_Y - 2.6),
                shrink(c, BRIDGE_Y - 1.7),
                shrink(a, BRIDGE_Y - 1.7),
            ],
            n,
            col,
        );
    }
}

/// The bridge gun: a great armoured drum at the keep's foot with four barrels laid
/// forward, their mouths glowing.
fn bridge_gun(b: &mut Build, stage: u8) {
    let c = Vec3::new(MID, BRIDGE_Y, -8.);
    tube(
        &mut b.body,
        c,
        c + Vec3::Y * 7.5,
        7.,
        6.2,
        paint(PLATE, stage),
    );
    tube(
        &mut b.body,
        c + Vec3::Y * 7.5,
        c + Vec3::Y * 8.6,
        6.2,
        4.5,
        paint(HULL, stage),
    );
    // The mantlet the barrels run out of.
    block(
        &mut b.body,
        Vec3::new(MID - 5.5, GUN_Y - 2.4, -15.6),
        Vec3::new(MID + 5.5, GUN_Y + 2.4, -11.),
        paint(HULL, stage),
        paint(IRON, stage),
    );
    stripes(
        &mut b.body,
        [
            Vec3::new(MID - 5.3, GUN_Y + 1.3, -15.62),
            Vec3::new(MID + 5.3, GUN_Y + 1.3, -15.62),
            Vec3::new(MID + 5.3, GUN_Y + 2.1, -15.62),
            Vec3::new(MID - 5.3, GUN_Y + 2.1, -15.62),
        ],
        -Vec3::Z,
        10,
        0.5,
        HAZARD,
        HAZARD_DARK,
    );
    for (k, dx) in [-3.6f32, -1.2, 1.2, 3.6].iter().enumerate() {
        let droop = if stage >= 2 && k == 0 { -2.2 } else { 0. };
        let root = Vec3::new(MID + dx, GUN_Y, -14.6);
        let mouth = Vec3::new(MID + dx, GUN_Y + droop, -27.);
        tube(&mut b.body, root, mouth, 1.0, 0.8, paint(IRON, stage));
        drum(
            &mut b.body,
            mouth + Vec3::Z * 1.6,
            mouth,
            1.05,
            paint(IRON, stage),
        );
        let n = (mouth - root).normalize();
        let bore = mouth + n * 0.05;
        let (u, v) = (Vec3::X * 0.6, n.cross(Vec3::X).normalize() * 0.6);
        face(
            &mut b.glow,
            [bore - u - v, bore + u - v, bore + u + v, bore - u + v],
            n,
            ACCENT,
        );
    }
    // A glowing range-ring band round the drum.
    let r = 6.65;
    for i in 0..12 {
        if stage >= 1 && i % 4 == 0 {
            continue;
        }
        let (a0, a1) = (
            i as f32 * std::f32::consts::TAU / 12.,
            (i + 1) as f32 * std::f32::consts::TAU / 12.,
        );
        let p = |a: f32, y: f32| c + Vec3::new(a.cos() * r, y, a.sin() * r);
        let mid = (a0 + a1) / 2.;
        face(
            &mut b.glow,
            [p(a0, 2.), p(a1, 2.), p(a1, 2.7), p(a0, 2.7)],
            Vec3::new(mid.cos(), 0., mid.sin()),
            ACCENT,
        );
    }
}

/// The pagoda keep on the bridge behind the gun: lit storeys under flared iron roofs,
/// a spire and red lamps. Battered, its top is shot away; wrecked, it is a burning
/// stump.
fn keep(b: &mut Build, stage: u8) {
    let z = 3.5;
    let storeys: [(f32, f32, f32, f32); 4] = [
        (7., 5.5, 6., 2),
        (5., 4.5, 4.8, 2),
        (3.6, 3.4, 3.6, 1),
        (2.2, 2.4, 2.6, 1),
    ]
    .map(|(w, d, h, r)| (w, d, h, r as f32));
    let keep_n = [4, 3, 1][usize::from(stage.min(2))];
    let mut y = BRIDGE_Y + 0.3;
    for (i, &(w, d, h, rows)) in storeys.iter().enumerate().take(keep_n) {
        let h = if stage >= 2 { h * 0.55 } else { h };
        house(
            b,
            Vec3::new(MID - w, y, z - d),
            Vec3::new(MID + w, y + h, z + d),
            paint(PLATE, stage),
            paint(IRON, stage),
            rows as usize,
            dark(stage),
        );
        y += h;
        if stage >= 2 {
            wreckage(&mut b.body, Vec3::new(MID, y, z), w * 1.6, d * 1.6, 31);
            fire(&mut b.glow, Vec3::new(MID - 2.5, y, z), 4.5);
            fire(&mut b.glow, Vec3::new(MID + 3., y, z + 1.5), 3.6);
            fire(&mut b.glow, Vec3::new(MID - 6.5, BRIDGE_Y + 0.3, -1.), 2.8);
            fire(&mut b.glow, Vec3::new(MID + 6.5, BRIDGE_Y + 0.3, -3.), 2.5);
            break;
        }
        eave(b, stage, Vec3::new(MID, y, z), w + 2.4, d + 2.2, 2.2);
        y += 2.2;
        if i == 0 {
            banners(b, stage, y - 2.2, z - d - 2.2);
        }
    }
    if stage == 0 {
        tube(
            &mut b.body,
            Vec3::new(MID, y, z),
            Vec3::new(MID, y + 6., z),
            0.5,
            0.06,
            paint(IRON, stage),
        );
        lamp(&mut b.glow, Vec3::new(MID, y + 6.4, z), 1.0, LAMP);
    }
    if stage == 1 {
        wreckage(&mut b.body, Vec3::new(MID, y, z), 5., 4., 57);
        fire(&mut b.glow, Vec3::new(MID + 1., y, z), 3.4);
        fire(&mut b.glow, Vec3::new(MID - 7., BRIDGE_Y + 0.3, 6.), 2.);
    }
    // Signal masts flank the keep.
    if stage < 2 {
        for s in [-1., 1.] {
            let foot = Vec3::new(MID + s * 8., BRIDGE_Y + 0.3, 8.);
            strut(
                &mut b.body,
                foot,
                foot + Vec3::Y * 14.,
                0.45,
                paint(IRON, stage),
            );
            strut(
                &mut b.body,
                foot + Vec3::new(-1.6, 11., 0.),
                foot + Vec3::new(1.6, 11., 0.),
                0.3,
                paint(IRON, stage),
            );
            lamp(&mut b.glow, foot + Vec3::Y * 14.4, 0.9, LAMP);
        }
    }
}

/// A flared pagoda roof at `c` (its eaves' centre), `w` by `d` half-sizes, `rise`
/// tall, with up-swept corner tips.
fn eave(b: &mut Build, stage: u8, c: Vec3, w: f32, d: f32, rise: f32) {
    let corners = [
        Vec3::new(-w, 0., -d),
        Vec3::new(w, 0., -d),
        Vec3::new(w, 0., d),
        Vec3::new(-w, 0., d),
    ]
    .map(|p| c + p);
    prism(
        &mut b.body,
        &corners,
        Vec3::Y * rise,
        0.45,
        paint(RUST, stage),
        paint(RUST_DARK, stage),
    );
    for p in corners {
        let out = Vec3::new((p.x - c.x).signum(), 0., (p.z - c.z).signum());
        strut(
            &mut b.body,
            p,
            p + out * 0.9 + Vec3::Y * 1.3,
            0.35,
            paint(IRON, stage),
        );
    }
    // Lamps hang under the eaves' front corners.
    lamp(
        &mut b.glow,
        corners[0] + Vec3::new(0.3, -0.6, 0.3),
        0.7,
        if stage >= 1 { FURNACE } else { WINDOW },
    );
    lamp(
        &mut b.glow,
        corners[1] + Vec3::new(-0.3, -0.6, 0.3),
        0.7,
        if stage >= 1 { FURNACE } else { WINDOW },
    );
}

/// Crimson banners hung from the first roof's front eave.
fn banners(b: &mut Build, stage: u8, y: f32, z: f32) {
    for (k, s) in [-1., 1.].iter().enumerate() {
        if stage >= 1 && k == 1 {
            continue;
        }
        let x = MID + s * 4.;
        sheet(
            &mut b.body,
            [
                Vec3::new(x - 0.9, y - 5., z - 0.1),
                Vec3::new(x + 0.9, y - 5., z - 0.1),
                Vec3::new(x + 0.9, y, z - 0.1),
                Vec3::new(x - 0.9, y, z - 0.1),
            ],
            paint(CRIMSON, stage),
        );
        sheet(
            &mut b.body,
            [
                Vec3::new(x - 0.4, y - 3.6, z - 0.15),
                Vec3::new(x + 0.4, y - 3.6, z - 0.15),
                Vec3::new(x + 0.4, y - 1.2, z - 0.15),
                Vec3::new(x - 0.4, y - 1.2, z - 0.15),
            ],
            paint(HAZARD, stage),
        );
    }
}
