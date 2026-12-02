//! The Maelstrom Engine: a battleship city slung between four giant turbine housings on
//! outrigger sponsons. Her rotors lie flat in their ducts and spin the sea into a
//! whirlpool about her, driven by shafts from the engine halls on her spine.
use super::kit::*;

pub const FRAME: &Frame = &REGENT;

/// The hubs of her four turbine rotors, in model space. The game draws each rotor with
/// `rotor` at one of these and spins it about +y round the hub.
pub const ROTORS: &[Vec3] = &[
    Vec3::new(-30., 3.0, -40.),
    Vec3::new(30., 3.0, -40.),
    Vec3::new(-30., 3.0, 40.),
    Vec3::new(30., 3.0, 40.),
];

/// Draws the rotors from `build` too, to check them in the forge. The game draws them
/// itself, so this stays false.
const PREVIEW_ROTORS: bool = false;

const TAU: f32 = std::f32::consts::TAU;
/// The hot orange of her turbine vents and blade tips.
const VENT: Color = Color::srgb_u8(255, 156, 40);
/// Housing radii: the duct's outer wall and its bore.
const DUCT_OUT: f32 = 12.0;
const DUCT_IN: f32 = 10.5;
/// How far a rotor blade reaches from the hub.
const BLADE: f32 = 9.9;

/// Draws her hull, sponsons, turbine housings, drive shafts and engine-hall city: all
/// but the rotors, which the game draws and spins on its own.
pub fn build(b: &mut Build, stage: u8) {
    hull_body(b, stage);
    for (i, &hub) in ROTORS.iter().enumerate() {
        sponson(b, hub, stage);
        housing(b, hub, i, stage);
    }
    city(b, stage);
    shafts(b, stage);
    if PREVIEW_ROTORS {
        for &hub in ROTORS {
            rotor_at(b, hub, stage);
        }
    }
}

/// One turbine rotor with its hub at the origin, its blades lying flat so it spins
/// about +y: a hub drum, a brass spinner and five pitched blades with glowing tips.
pub fn rotor(b: &mut Build, stage: u8) {
    rotor_at(b, Vec3::ZERO, stage);
}

fn rotor_at(b: &mut Build, hub: Vec3, stage: u8) {
    // Her blades scour themselves bright, so they stay readable as she burns.
    let k = burnt(stage) * 0.5;
    drum(
        &mut b.body,
        hub - Vec3::Y * 0.9,
        hub + Vec3::Y * 0.9,
        1.9,
        scorched(PLATE, k),
    );
    tube(
        &mut b.body,
        hub + Vec3::Y * 0.9,
        hub + Vec3::Y * 3.0,
        1.9,
        0.25,
        scorched(BRASS, k),
    );
    for i in 0..5 {
        let a = i as f32 * TAU / 5.;
        let reach = if stage >= 2 && i == 2 { 3.6 } else { BLADE };
        blade(b, hub, a, reach, stage);
    }
}

/// One pitched blade at angle `a` round the hub, `reach` long, its tip painted in
/// hazard stripes with a glowing lip that draws a ring of fire as she spins.
fn blade(b: &mut Build, hub: Vec3, a: f32, reach: f32, stage: u8) {
    let k = burnt(stage) * 0.5;
    let d = Vec3::new(a.cos(), 0., a.sin());
    let t = Vec3::new(-a.sin(), 0., a.cos());
    let section = |r: f32, chord: f32, pitch: f32, th: f32| {
        let c = hub + d * r;
        let lead = c + t * chord / 2. + Vec3::Y * pitch / 2.;
        let trail = c - t * chord / 2. - Vec3::Y * pitch / 2.;
        [
            lead - Vec3::Y * th,
            trail - Vec3::Y * th,
            trail + Vec3::Y * th,
            lead + Vec3::Y * th,
        ]
    };
    let root = section(1.5, 3.8, 1.5, 0.28);
    let band = reach - 2.8;
    let mid = section(band, 3.0, 0.8, 0.2);
    let tip = section(reach, 2.7, 0.5, 0.18);
    hexa(
        &mut b.body,
        [
            root[0], root[1], mid[1], mid[0], root[3], root[2], mid[2], mid[3],
        ],
        scorched(PLATE_LIGHT, k),
    );
    if reach < BLADE {
        return;
    }
    let one = scorched(HAZARD, k);
    let two = HAZARD_DARK;
    let half = |p: Vec3, q: Vec3| p.lerp(q, 0.5);
    let (m0, m1, m2, m3) = (
        half(mid[0], tip[0]),
        half(mid[1], tip[1]),
        half(mid[2], tip[2]),
        half(mid[3], tip[3]),
    );
    hexa(
        &mut b.body,
        [mid[0], mid[1], m1, m0, mid[3], mid[2], m2, m3],
        one,
    );
    hexa(
        &mut b.body,
        [m0, m1, tip[1], tip[0], m3, m2, tip[2], tip[3]],
        two,
    );
    // A glowing lip on the tip's upper face.
    let lift = Vec3::Y * 0.05;
    face(
        &mut b.glow,
        &[tip[3] + lift, tip[2] + lift, m2 + lift, m3 + lift],
        Vec3::Y,
        VENT,
    );
}

// ---------------------------------------------------------------------------------
// Hull and sponsons.

fn hull_body(b: &mut Build, stage: u8) {
    let k = burnt(stage);
    let paint = HullPaint {
        bottom: ANTIFOUL,
        boot: BOOT,
        sides: scorched(HULL, k),
        deck: scorched(DECK, k),
    };
    hull(&mut b.body, &outline(FRAME), 3.4, FRAME.deck, 1.03, &paint);
    // A rusted armour belt along each side, just above the boot-topping.
    let belt = scorched(RUST_DARK, k);
    for s in [-1., 1.] {
        let z = [-64., -28., 33., 70.];
        let x = [11.6, 18.85, 19.05, 14.6];
        for i in 0..3 {
            let (a, c) = (
                Vec3::new(s * x[i], 1.3, z[i]),
                Vec3::new(s * x[i + 1], 1.3, z[i + 1]),
            );
            let up = Vec3::Y * 1.6;
            face(&mut b.body, &[a, c, c + up, a + up], Vec3::X * s, belt);
        }
    }
    bow_ram(b, stage);
}

/// A blunt iron ram at her stem, striped in hazard paint, to shoulder the sea aside.
fn bow_ram(b: &mut Build, stage: u8) {
    let k = burnt(stage);
    let stem = Vec3::new(0., 0., -FRAME.bow);
    let p = [
        stem + Vec3::new(0., -1.5, -3.),
        stem + Vec3::new(-3.4, -1.5, 9.),
        stem + Vec3::new(3.4, -1.5, 9.),
    ];
    let q = [
        stem + Vec3::new(0., 3.6, -1.),
        stem + Vec3::new(-3.0, 4.2, 9.),
        stem + Vec3::new(3.0, 4.2, 9.),
    ];
    let mid = (p[0] + p[1] + p[2] + q[0] + q[1] + q[2]) / 6.;
    for (i, j) in [(0, 1), (1, 2), (2, 0)] {
        let quad = [p[i], p[j], q[j], q[i]];
        let ctr = (quad[0] + quad[1] + quad[2] + quad[3]) / 4.;
        face(&mut b.body, &quad, ctr - mid, scorched(IRON, k));
    }
    face(&mut b.body, &q, Vec3::Y, scorched(HAZARD, k));
    for s in [-1., 1.] {
        let a = stem + Vec3::new(0., 3.65, -0.95);
        let c = stem + Vec3::new(s * 3.0, 4.25, 9.);
        lamp(&mut b.glow, a.lerp(c, 0.5) + Vec3::Y * 0.4, 0.7, LAMP);
    }
}

/// The outrigger under one turbine: two box girders from her side to the housing, low
/// under her deck edge so her secondaries stay clear, with striped tops.
fn sponson(b: &mut Build, hub: Vec3, stage: u8) {
    let k = burnt(stage);
    let s = hub.x.signum();
    let inner = 11.;
    let outer = hub.x.abs() - DUCT_IN - 0.5;
    for dz in [-4.6, 4.6] {
        let z = hub.z + dz;
        let (x0, x1) = if s > 0. {
            (inner, outer)
        } else {
            (-outer, -inner)
        };
        solid(
            &mut b.body,
            Vec3::new(x0, 0.4, z - 1.3),
            Vec3::new(x1, 4.4, z + 1.3),
            scorched(HULL, k),
            scorched(PLATE, k),
        );
        let y = 4.42;
        let (a, c) = (
            Vec3::new(s * 15., y, z - 1.3),
            Vec3::new(s * outer, y, z - 1.3),
        );
        let w = Vec3::Z * 2.6;
        stripes(
            &mut b.body,
            [a, c, c + w, a + w],
            Vec3::Y,
            7,
            0.6,
            scorched(HAZARD, k),
            HAZARD_DARK,
        );
    }
    // A cross-brace between the girders, out by the housing.
    let x = s * (hub.x.abs() - DUCT_OUT - 1.8);
    strut(
        &mut b.body,
        Vec3::new(x, 1.0, hub.z - 4.6),
        Vec3::new(x, 4.0, hub.z + 4.6),
        0.8,
        scorched(IRON, k),
    );
    strut(
        &mut b.body,
        Vec3::new(x, 4.0, hub.z - 4.6),
        Vec3::new(x, 1.0, hub.z + 4.6),
        0.8,
        scorched(IRON, k),
    );
}

// ---------------------------------------------------------------------------------
// Turbine housings.

/// One turbine housing round `hub`: a riveted duct with intake grilles at the sea, a
/// ring of glowing vents, a stator cross over the rotor and the motor that drives it.
fn housing(b: &mut Build, hub: Vec3, idx: usize, stage: u8) {
    let k = burnt(stage);
    let c = Vec3::new(hub.x, 0., hub.z);
    duct(
        &mut b.body,
        c,
        DUCT_OUT,
        DUCT_IN,
        -1.6,
        6.6,
        22,
        scorched(HULL, k),
        scorched(RUST_DARK, k),
    );
    duct(
        &mut b.body,
        c,
        DUCT_OUT + 0.8,
        DUCT_IN - 0.2,
        6.0,
        7.4,
        22,
        scorched(PLATE, k),
        scorched(RUST, k),
    );
    duct(
        &mut b.body,
        c,
        DUCT_OUT + 1.2,
        DUCT_OUT - 0.1,
        -1.0,
        0.9,
        22,
        scorched(RUST, k),
        scorched(RUST_DARK, k),
    );
    grilles(b, c, stage);
    vents(b, c, idx, stage);
    let wrecked = stage >= 2 && idx == 1;
    if !wrecked {
        motor(b, hub, stage);
    } else {
        // Her motor here is blown off its stator: a stump and a fire in the bearing.
        drum(&mut b.body, c + Vec3::Y * 7.4, c + Vec3::Y * 8.8, 2.4, SOOT);
        flames(&mut b.glow, c + Vec3::Y * 8.8, 3.5);
    }
    for i in 0..4 {
        let a = i as f32 * TAU / 4. + TAU / 8.;
        let p = c + Vec3::new(a.cos(), 0., a.sin()) * (DUCT_OUT + 0.4) + Vec3::Y * 7.9;
        lamp(&mut b.glow, p, 0.8, if i % 2 == 0 { LAMP } else { WINDOW });
    }
}

/// Dark intake slats round the duct just above the sea, where she drinks it in.
fn grilles(b: &mut Build, c: Vec3, stage: u8) {
    let slat = scorched(IRON, burnt(stage) * 0.5);
    let n = 40;
    let r = DUCT_OUT + 0.06;
    for i in 0..n {
        if i % 2 == 1 {
            continue;
        }
        let (a0, a1) = (i as f32 * TAU / n as f32, (i as f32 + 0.8) * TAU / n as f32);
        let (d0, d1) = (dir(a0), dir(a1));
        let mid = dir((a0 + a1) / 2.);
        let pts = [
            c + d0 * r + Vec3::Y * 0.9,
            c + d1 * r + Vec3::Y * 0.9,
            c + d1 * r + Vec3::Y * 2.9,
            c + d0 * r + Vec3::Y * 2.9,
        ];
        face(&mut b.body, &pts, mid, slat);
    }
}

/// A ring of glowing vent panels round the duct, the turbine's heat showing through.
fn vents(b: &mut Build, c: Vec3, idx: usize, stage: u8) {
    let n = 16;
    let r = DUCT_OUT + 0.07;
    for i in 0..n {
        // A battered turbine has a few vents gone dark.
        if hash((idx * 31 + i) as u32) < [0., 0.25, 0.5][usize::from(stage.min(2))] {
            continue;
        }
        let (a0, a1) = (i as f32 * TAU / n as f32, (i as f32 + 0.6) * TAU / n as f32);
        let pts = [
            c + dir(a0) * r + Vec3::Y * 3.5,
            c + dir(a1) * r + Vec3::Y * 3.5,
            c + dir(a1) * r + Vec3::Y * 5.4,
            c + dir(a0) * r + Vec3::Y * 5.4,
        ];
        face(&mut b.glow, &pts, dir((a0 + a1) / 2.), VENT);
    }
}

/// The stator over a rotor: four spokes from the duct lip to a bearing, the motor drum
/// on it and a gearbox where her drive shaft comes in.
fn motor(b: &mut Build, hub: Vec3, stage: u8) {
    let k = burnt(stage);
    let c = Vec3::new(hub.x, 0., hub.z);
    let bearing = c + Vec3::Y * 8.6;
    for i in 0..4 {
        let a = i as f32 * TAU / 4.;
        let rim = c + dir(a) * (DUCT_IN + 0.3) + Vec3::Y * 6.8;
        strut(
            &mut b.body,
            rim,
            bearing + dir(a) * 2.0,
            0.9,
            scorched(IRON, k),
        );
    }
    drum(
        &mut b.body,
        bearing - Vec3::Y * 0.8,
        bearing + Vec3::Y * 3.6,
        2.9,
        scorched(PLATE, k),
    );
    drum(
        &mut b.body,
        bearing + Vec3::Y * 1.0,
        bearing + Vec3::Y * 1.8,
        3.15,
        scorched(RUST, k),
    );
    slab(
        &mut b.body,
        bearing + Vec3::Y * 3.6,
        Vec3::new(4.4, 2.4, 4.4),
        scorched(HULL, k),
        scorched(RUST_DARK, k),
    );
    lamp(&mut b.glow, bearing + Vec3::Y * 6.4, 1.2, LAMP);
    // A glowing band round the motor, so the turbines read as alive at range.
    let band = bearing + Vec3::Y * 2.3;
    let n = 12;
    for i in 0..n {
        let (a0, a1) = (i as f32 * TAU / n as f32, (i + 1) as f32 * TAU / n as f32);
        let r = 2.97;
        let pts = [
            band + dir(a0) * r,
            band + dir(a1) * r,
            band + dir(a1) * r + Vec3::Y * 0.7,
            band + dir(a0) * r + Vec3::Y * 0.7,
        ];
        face(&mut b.glow, &pts, dir((a0 + a1) / 2.), VENT);
    }
}

// ---------------------------------------------------------------------------------
// The engine-hall city on her spine.

fn city(b: &mut Build, stage: u8) {
    bridge(b, stage);
    fore_hall(b, stage);
    great_hall(b, stage);
    aft_hall(b, stage);
    funnels(b, stage);
}

fn dark(stage: u8) -> f32 {
    [0.25, 0.55, 0.85][usize::from(stage.min(2))]
}

/// Her bridge tower forward: a tiered block, a wide wheelhouse and a mast with a lamp.
fn bridge(b: &mut Build, stage: u8) {
    let k = burnt(stage);
    let d = FRAME.deck;
    let (wall, roof) = (scorched(HULL, k), scorched(IRON, k));
    house(
        b,
        Vec3::new(-6., d, -58.),
        Vec3::new(6., d + 10., -46.),
        wall,
        roof,
        3,
        dark(stage),
    );
    if stage >= 2 {
        stump(
            b,
            Vec3::new(0., d + 10., -52.),
            Vec3::new(10., 3., 9.),
            stage,
        );
        return;
    }
    house(
        b,
        Vec3::new(-9., d + 10., -57.),
        Vec3::new(9., d + 15., -49.),
        scorched(PLATE, k),
        roof,
        1,
        dark(stage) * 0.5,
    );
    house(
        b,
        Vec3::new(-4., d + 15., -55.),
        Vec3::new(4., d + 19., -50.),
        wall,
        roof,
        1,
        dark(stage),
    );
    let foot = Vec3::new(0., d + 19., -52.5);
    let top = if stage == 0 {
        foot + Vec3::Y * 14.
    } else {
        foot + Vec3::new(3.5, 9., 2.)
    };
    lattice(&mut b.body, foot, top, 1.4, scorched(IRON, k));
    strut(
        &mut b.body,
        top - Vec3::Y * 3. - Vec3::X * 4.,
        top - Vec3::Y * 3. + Vec3::X * 4.,
        0.3,
        scorched(IRON, k),
    );
    lamp(&mut b.glow, top + Vec3::Y * 0.6, 1.4, LAMP);
    searchlight(b, Vec3::new(-8., d + 15.6, -56.), stage);
    searchlight(b, Vec3::new(8., d + 15.6, -56.), stage);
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

/// The forward engine hall, gabled, between her forward turbines' shafts.
fn fore_hall(b: &mut Build, stage: u8) {
    let k = burnt(stage);
    let d = FRAME.deck;
    let (min, max) = (Vec3::new(-6., d, -44.), Vec3::new(6., d + 12., -27.));
    house(
        b,
        min,
        max,
        scorched(HULL, k),
        scorched(IRON, k),
        4,
        dark(stage),
    );
    if stage >= 2 {
        stump(
            b,
            Vec3::new(0., max.y, -35.5),
            Vec3::new(10., 2.5, 14.),
            stage,
        );
    } else {
        gable(b, min.with_y(max.y), max + Vec3::Y * 4., stage);
    }
    // A gearbox on each flank where the forward shafts leave.
    for s in [-1., 1.] {
        slab(
            &mut b.body,
            Vec3::new(s * 7.4, d + 11., -40.),
            Vec3::new(3.2, 5., 5.),
            scorched(PLATE, k),
            scorched(RUST, k),
        );
        lamp(&mut b.glow, Vec3::new(s * 7.4, d + 16.6, -40.), 0.8, LAMP);
    }
}

/// The great engine hall amidships: a long block crowned by the governor, a huge
/// octagonal drum with a glowing waist where the turbines' power is gathered.
fn great_hall(b: &mut Build, stage: u8) {
    let k = burnt(stage);
    let d = FRAME.deck;
    let (min, max) = (Vec3::new(-6.2, d, -25.), Vec3::new(6.2, d + 16., 9.));
    house(
        b,
        min,
        max,
        scorched(HULL, k),
        scorched(IRON, k),
        5,
        dark(stage),
    );
    // Hazard stripes along her hall's foot.
    for s in [-1., 1.] {
        let x = s * 6.25;
        let (a, c) = (Vec3::new(x, d, -25.), Vec3::new(x, d, 9.));
        stripes(
            &mut b.body,
            [a, c, c + Vec3::Y * 1.4, a + Vec3::Y * 1.4],
            Vec3::X * s,
            16,
            0.5,
            scorched(HAZARD, k),
            HAZARD_DARK,
        );
    }
    let top = d + 16.;
    if stage >= 2 {
        stump(b, Vec3::new(0., top, -8.), Vec3::new(14., 4., 16.), stage);
        flames(&mut b.glow, Vec3::new(-3., top + 1., 2.), 4.);
        return;
    }
    let gov = Vec3::new(0., top, -10.);
    tier(
        &mut b.body,
        gov,
        Vec3::new(16., 6., 18.),
        0.92,
        scorched(PLATE, k),
        scorched(RUST, k),
    );
    // The governor's glowing waist.
    let waist = gov + Vec3::Y * 6.;
    octagon_band(&mut b.glow, waist, 7.3, 8.3, 1.6, VENT);
    tier(
        &mut b.body,
        waist,
        Vec3::new(14.6, 1.6, 16.6),
        1.,
        scorched(IRON, k),
        scorched(IRON, k),
    );
    tier(
        &mut b.body,
        waist + Vec3::Y * 1.6,
        Vec3::new(15., 5., 17.),
        0.6,
        scorched(HULL, k),
        scorched(RUST_DARK, k),
    );
    if stage == 0 {
        crane(
            &mut b.body,
            waist + Vec3::new(0., 6.6, 3.),
            Vec3::new(1., 0., 0.4),
            8.,
            13.,
            scorched(RUST, k),
        );
    }
    spire(b, Vec3::new(0., top, 4.5), stage);
}

/// The control spire behind the governor: a tall lit block with a lamp-topped mast.
fn spire(b: &mut Build, foot: Vec3, stage: u8) {
    let k = burnt(stage);
    let h = if stage == 0 { 15. } else { 10. };
    house(
        b,
        foot + Vec3::new(-4., 0., -4.5),
        foot + Vec3::new(4., h, 4.5),
        scorched(HULL, k),
        scorched(IRON, k),
        5,
        dark(stage),
    );
    house(
        b,
        foot + Vec3::new(-5.5, h, -3.5),
        foot + Vec3::new(5.5, h + 3., 3.5),
        scorched(PLATE, k),
        scorched(RUST_DARK, k),
        1,
        dark(stage) * 0.4,
    );
    let mast = foot + Vec3::Y * (h + 3.);
    let tip = if stage == 0 {
        mast + Vec3::Y * 9.
    } else {
        mast + Vec3::new(-2., 5., 1.5)
    };
    lattice(&mut b.body, mast, tip, 1.0, scorched(IRON, k));
    lamp(&mut b.glow, tip + Vec3::Y * 0.5, 1.3, LAMP);
}

/// The aft engine hall and its tower, between her aft turbines' shafts.
fn aft_hall(b: &mut Build, stage: u8) {
    let k = burnt(stage);
    let d = FRAME.deck;
    let (min, max) = (Vec3::new(-6., d, 11.), Vec3::new(6., d + 12., 44.));
    house(
        b,
        min,
        max,
        scorched(HULL, k),
        scorched(IRON, k),
        4,
        dark(stage),
    );
    if stage >= 2 {
        stump(b, Vec3::new(0., max.y, 30.), Vec3::new(10., 3., 20.), stage);
    } else {
        gable(b, Vec3::new(-6., max.y, 24.), max + Vec3::Y * 4., stage);
    }
    for s in [-1., 1.] {
        slab(
            &mut b.body,
            Vec3::new(s * 7.4, d + 11., 40.),
            Vec3::new(3.2, 5., 5.),
            scorched(PLATE, k),
            scorched(RUST, k),
        );
        lamp(&mut b.glow, Vec3::new(s * 7.4, d + 16.6, 40.), 0.8, LAMP);
    }
    // The aft tower, narrow between her aft turrets.
    house(
        b,
        Vec3::new(-4.4, d, 46.),
        Vec3::new(4.4, d + 14., 60.),
        scorched(HULL, k),
        scorched(IRON, k),
        4,
        dark(stage),
    );
    if stage < 2 {
        let foot = Vec3::new(0., d + 14., 53.);
        crane(
            &mut b.body,
            foot,
            Vec3::new(-0.5, 0., 1.),
            9.,
            12.,
            scorched(RUST, k),
        );
    } else {
        flames(&mut b.glow, Vec3::new(1., d + 14., 52.), 3.);
    }
}

/// Two great funnels on her halls, black with a crimson band. Askew when battered,
/// stubs with fire in them when wrecked.
fn funnels(b: &mut Build, stage: u8) {
    let k = burnt(stage);
    let d = FRAME.deck;
    let feet = [Vec3::new(0., d + 16., 5.), Vec3::new(0., d + 16., 30.)];
    for (i, &foot) in feet.iter().enumerate() {
        let (h, r) = ([26., 22.][i], [3.4, 3.0][i]);
        match stage {
            0 => stack(&mut b.body, foot, h, r, scorched(HULL, k), CRIMSON),
            1 if i == 1 => {
                let base = foot - Vec3::Y * 3.;
                let top = foot + Vec3::new(2.5, h * 0.8, 3.);
                drum(&mut b.body, base, top, r, scorched(HULL, k));
                drum(
                    &mut b.body,
                    top,
                    top + (top - foot).normalize() * 0.3,
                    r * 0.85,
                    SOOT,
                );
            }
            1 => stack(
                &mut b.body,
                foot,
                h,
                r,
                scorched(HULL, k),
                scorched(CRIMSON, k),
            ),
            _ => {
                drum(&mut b.body, foot, foot + Vec3::Y * 5., r * 1.05, SOOT);
                flames(&mut b.glow, foot + Vec3::Y * 5., r * 1.3);
            }
        }
    }
}

/// A gabled hall roof over the box from `min` to `max` (ridge along z).
fn gable(b: &mut Build, min: Vec3, max: Vec3, stage: u8) {
    let k = burnt(stage);
    let mid = (min.x + max.x) / 2.;
    let base = [
        Vec3::new(min.x, min.y, min.z),
        Vec3::new(max.x, min.y, min.z),
        Vec3::new(max.x, min.y, max.z),
        Vec3::new(min.x, min.y, max.z),
    ];
    let ridge = [Vec3::new(mid, max.y, min.z), Vec3::new(mid, max.y, max.z)];
    let roof = scorched(RUST_DARK, k);
    let end = scorched(HULL, k);
    face(
        &mut b.body,
        &[base[0], base[3], ridge[1], ridge[0]],
        -Vec3::X + Vec3::Y,
        roof,
    );
    face(
        &mut b.body,
        &[base[1], ridge[0], ridge[1], base[2]],
        Vec3::X + Vec3::Y,
        roof,
    );
    face(&mut b.body, &[base[0], ridge[0], base[1]], -Vec3::Z, end);
    face(&mut b.body, &[base[3], base[2], ridge[1]], Vec3::Z, end);
    // A strip of skylights down each pitch.
    for s in [-1., 1.] {
        let x = mid + s * (max.x - min.x) * 0.25;
        let y = (min.y + max.y) / 2. + 0.1;
        let out = Vec3::new(s, 1., 0.);
        let (z0, z1) = (min.z + 1.5, max.z - 1.5);
        face(
            &mut b.glow,
            &[
                Vec3::new(x - 0.5 * s, y + 0.5, z0),
                Vec3::new(x + 0.5 * s, y - 0.5, z0),
                Vec3::new(x + 0.5 * s, y - 0.5, z1),
                Vec3::new(x - 0.5 * s, y + 0.5, z1),
            ],
            out,
            WINDOW,
        );
    }
}

/// Wrecked upper works: a sooty broken stump with jagged teeth and fire in the breaks.
fn stump(b: &mut Build, foot: Vec3, size: Vec3, stage: u8) {
    let k = burnt(stage);
    slab(
        &mut b.body,
        foot,
        Vec3::new(size.x, size.y * 0.5, size.z),
        scorched(HULL, k),
        SOOT,
    );
    for i in 0..5 {
        let fx = (hash(i * 7 + 1) - 0.5) * size.x * 0.8;
        let fz = (hash(i * 7 + 2) - 0.5) * size.z * 0.8;
        let h = size.y * (0.6 + hash(i * 7 + 3) * 1.4);
        let p = foot + Vec3::new(fx, size.y * 0.5, fz);
        tier(
            &mut b.body,
            p,
            Vec3::new(2.2, h, 2.2),
            0.25,
            scorched(IRON, k),
            SOOT,
        );
    }
    let roof = foot + Vec3::Y * (size.y * 0.5 + 0.06);
    let (hx, hz) = (size.x * 0.35, size.z * 0.35);
    face(
        &mut b.glow,
        &[
            roof + Vec3::new(-hx, 0., -hz),
            roof + Vec3::new(hx, 0., -hz * 0.4),
            roof + Vec3::new(hx * 0.6, 0., hz),
            roof + Vec3::new(-hx, 0., hz * 0.7),
        ],
        Vec3::Y,
        FURNACE,
    );
    flames(
        &mut b.glow,
        roof + Vec3::new(hx * 0.3, 0., 0.),
        size.y * 1.5,
    );
    flames(
        &mut b.glow,
        roof + Vec3::new(-hx * 0.5, 0., hz * 0.5),
        size.y * 1.1,
    );
    flames(
        &mut b.glow,
        roof + Vec3::new(hx * 0.2, 0., -hz * 0.7),
        size.y * 0.9,
    );
}

// ---------------------------------------------------------------------------------
// Drive shafts.

/// The four drive shafts from her halls' gearboxes out to the turbine motors, high
/// over her turrets, cased and collared. One hangs broken once she is battered.
fn shafts(b: &mut Build, stage: u8) {
    let k = burnt(stage);
    let d = FRAME.deck;
    for (i, &hub) in ROTORS.iter().enumerate() {
        let s = hub.x.signum();
        let from = Vec3::new(s * 8.8, d + 13.5, hub.z);
        let to = Vec3::new(hub.x - s * 2.2, 13.6, hub.z);
        let broken = (stage >= 1 && i == 2) || (stage >= 2 && i == 1);
        if broken {
            let mid = from.lerp(to, 0.45);
            tube(&mut b.body, from, mid, 1.3, 1.1, scorched(PLATE, k));
            flames(&mut b.glow, mid, 1.6);
            continue;
        }
        drum(&mut b.body, from, to, 1.25, scorched(PLATE, k));
        for t in [0.25, 0.5, 0.75] {
            let p = from.lerp(to, t);
            let axis = (to - from).normalize();
            drum(
                &mut b.body,
                p - axis * 0.5,
                p + axis * 0.5,
                1.7,
                scorched(RUST, k),
            );
            lamp(
                &mut b.glow,
                p + Vec3::Y * 1.9,
                0.6,
                if t == 0.5 { LAMP } else { WINDOW },
            );
        }
    }
}

// ---------------------------------------------------------------------------------
// Small helpers.

fn dir(a: f32) -> Vec3 {
    Vec3::new(a.cos(), 0., a.sin())
}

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

/// A round duct standing on `c`: an outer wall, a bore and a top lip, from `y0` to `y1`.
#[allow(clippy::too_many_arguments)]
fn duct(
    m: &mut Facets,
    c: Vec3,
    r_out: f32,
    r_in: f32,
    y0: f32,
    y1: f32,
    segs: usize,
    wall: Color,
    top: Color,
) {
    for i in 0..segs {
        let (a0, a1) = (
            i as f32 * TAU / segs as f32,
            (i + 1) as f32 * TAU / segs as f32,
        );
        let (d0, d1) = (dir(a0), dir(a1));
        let mid = dir((a0 + a1) / 2.);
        let at = |d: Vec3, r: f32, y: f32| c + d * r + Vec3::Y * y;
        face(
            m,
            &[
                at(d0, r_out, y0),
                at(d1, r_out, y0),
                at(d1, r_out, y1),
                at(d0, r_out, y1),
            ],
            mid,
            wall,
        );
        face(
            m,
            &[
                at(d0, r_in, y0),
                at(d1, r_in, y0),
                at(d1, r_in, y1),
                at(d0, r_in, y1),
            ],
            -mid,
            wall,
        );
        face(
            m,
            &[
                at(d0, r_in, y1),
                at(d1, r_in, y1),
                at(d1, r_out, y1),
                at(d0, r_out, y1),
            ],
            Vec3::Y,
            top,
        );
        face(
            m,
            &[
                at(d0, r_in, y0),
                at(d1, r_in, y0),
                at(d1, r_out, y0),
                at(d0, r_out, y0),
            ],
            -Vec3::Y,
            wall,
        );
    }
}

/// A glowing octagonal band round `foot`, matching `tier`'s eight sides.
fn octagon_band(glow: &mut Facets, foot: Vec3, hx: f32, hz: f32, h: f32, c: Color) {
    let ring = [
        (-0.7, -1.),
        (0.7, -1.),
        (1., -0.68),
        (1., 0.68),
        (0.7, 1.),
        (-0.7, 1.),
        (-1., 0.68),
        (-1., -0.68),
    ];
    let pt = |i: usize| foot + Vec3::new(ring[i].0 * hx, 0., ring[i].1 * hz);
    for i in 0..8 {
        let j = (i + 1) % 8;
        let (p, q) = (pt(i), pt(j));
        let out = Vec3::new((p.x + q.x) / 2. - foot.x, 0., (p.z + q.z) / 2. - foot.z);
        face(glow, &[p, q, q + Vec3::Y * h, p + Vec3::Y * h], out, c);
    }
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
