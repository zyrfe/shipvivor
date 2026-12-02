//! The Dockyard Mothership: a floating dockyard city that launches boats from a lit
//! dock tunnel in her stern. Furnaces, stacks, gantries and yellow cranes crowd a
//! spine of lit blocks between her turrets.
use super::kit::*;

pub const FRAME: &Frame = &REGENT;

/// Where the dock gate's hinge centre sits on her: the foot of the tunnel mouth in
/// her stern transom.
pub const GATE: Vec3 = Vec3::new(0., 0., STERN);

/// The dock gate's width and height.
pub const GATE_SIZE: (f32, f32) = (TUNNEL_W, TUNNEL_H);

/// Her square stern transom.
const STERN: f32 = 79.;
/// The dock tunnel: full width, the height of its mouth, and how far forward it runs.
const TUNNEL_W: f32 = 14.;
const TUNNEL_H: f32 = 5.;
const TUNNEL_BACK: f32 = 44.;

/// Yellow for the cranes, so they read against the dark city.
const CRANE: Color = Color::srgb_u8(214, 168, 40);

/// The hull plan forward of the dock tunnel: a blunt bow, slab sides, squared off
/// where the tunnel and its side blocks begin.
const FORE_PLAN: [(f32, f32); 10] = [
    (-9., -89.),
    (9., -89.),
    (16.5, -72.),
    (18.6, -50.),
    (18.8, 0.),
    (18.7, TUNNEL_BACK),
    (-18.7, TUNNEL_BACK),
    (-18.8, 0.),
    (-18.6, -50.),
    (-16.5, -72.),
];

pub fn build(b: &mut Build, stage: u8) {
    dock_hull(b, stage);
    side_doors(b, stage);
    tunnel(b, stage);
    mouth(b, stage);
    command_tower(b, stage);
    furnace_hall(b, stage);
    tanks(b, stage);
    city_blocks(b, stage);
    dock_control(b, stage);
    gantry(b, stage, 17.6, 0);
    gantry(b, stage, -8.8, 1);
    yard_cranes(b, stage);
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
    [0.15, 0.5, 0.82][usize::from(stage.min(2))]
}

/// A quad on a flat wall, wound to face `out` whichever way its corners run.
fn face(m: &mut Facets, [a, b, c, d]: [Vec3; 4], out: Vec3, color: Color) {
    if (b - a).cross(d - a).dot(out) >= 0. {
        m.quad([a, b, c, d], color);
    } else {
        m.quad([b, a, d, c], color);
    }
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
            Vec3::Y * size * (1.1 + 0.4 * hash(k + at.z.abs() as u32)),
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
    for k in 0..6 {
        let x = at.x + (hash(seed + k) - 0.5) * w;
        let z = at.z + (hash(seed + 40 + k) - 0.5) * d;
        let h = 1.5 + 3. * hash(seed + 80 + k);
        let s = 0.8 + 0.8 * hash(seed + 120 + k);
        let base = [
            Vec3::new(-s, 0., -s),
            Vec3::new(s, 0., -s),
            Vec3::new(0., 0., s),
        ]
        .map(|p| Vec3::new(x, at.y, z) + p);
        prism(m, &base, Vec3::new(0.3, h, 0.2), 0.1, SOOT, SOOT);
    }
}

/// A broken-off block: its stump, black spikes and a fire in the break.
fn stump(b: &mut Build, stage: u8, min: Vec3, max: Vec3, seed: u32) {
    let top = min.y + (max.y - min.y) * 0.35;
    house(
        b,
        min,
        Vec3::new(max.x, top, max.z),
        paint(PLATE, stage),
        paint(SOOT, stage),
        1,
        dark(stage),
    );
    let c = Vec3::new((min.x + max.x) * 0.5, top, (min.z + max.z) * 0.5);
    wreckage(&mut b.body, c, max.x - min.x, max.z - min.z, seed);
    fire(
        &mut b.glow,
        c,
        ((max.x - min.x).min(max.z - min.z) * 0.45).min(5.),
    );
}

/// A lit block, or its burning stump once she is wrecked.
fn block_or_stump(b: &mut Build, stage: u8, min: Vec3, max: Vec3, rows: usize, seed: u32) {
    if stage >= 2 {
        stump(b, stage, min, max, seed);
    } else {
        house(
            b,
            min,
            max,
            paint(PLATE, stage),
            paint(IRON, stage),
            rows,
            dark(stage),
        );
    }
}

// ---------------------------------------------------------------------------------
// Hull and dock.

/// Her hull: the fore body walled up to the tunnel's back, and two side blocks
/// flanking the tunnel to the transom, roofed over by the deck the stern turret
/// stands on.
fn dock_hull(b: &mut Build, stage: u8) {
    let d = FRAME.deck;
    let hp = HullPaint {
        bottom: ANTIFOUL,
        boot: BOOT,
        sides: hull_paint(HULL, stage),
        deck: hull_paint(DECK, stage),
    };
    hull(&mut b.body, &FORE_PLAN, 4., d, 1., &hp);
    let w = TUNNEL_W / 2.;
    for s in [-1., 1.] {
        let side: Vec<(f32, f32)> = [
            (w, TUNNEL_BACK),
            (18.7, TUNNEL_BACK),
            (18.6, 60.),
            (17.5, STERN),
            (w, STERN),
        ]
        .iter()
        .map(|&(x, z)| (s * x, z))
        .collect();
        hull(&mut b.body, &side, 4., d, 1., &hp);
    }
    solid(
        &mut b.body,
        Vec3::new(-w, TUNNEL_H, TUNNEL_BACK),
        Vec3::new(w, d, STERN),
        hull_paint(HULL, stage),
        hull_paint(DECK, stage),
    );
    // Lit ports along both sides.
    for s in [-1., 1.] {
        windows(
            &mut b.glow,
            Vec3::new(s * 18.82, 3.6, -46.),
            Vec3::Z * 4.,
            Vec3::X * s,
            23,
            1.1,
            0.6,
            dark(stage),
            WINDOW,
        );
    }
}

/// Great bay doors in her sides, shut, with hazard bands along their feet.
fn side_doors(b: &mut Build, stage: u8) {
    for s in [-1., 1.] {
        for z in [-36., 8., 30.] {
            let x = s * 18.85;
            let (z0, z1) = (z - 5., z + 5.);
            face(
                &mut b.body,
                [
                    Vec3::new(x, 0.6, z0),
                    Vec3::new(x, 0.6, z1),
                    Vec3::new(x, 5.2, z1),
                    Vec3::new(x, 5.2, z0),
                ],
                Vec3::X * s,
                hull_paint(PLATE, stage),
            );
            let x2 = x + s * 0.03;
            face(
                &mut b.body,
                [
                    Vec3::new(x2, 0.6, z - 0.12),
                    Vec3::new(x2, 0.6, z + 0.12),
                    Vec3::new(x2, 5.2, z + 0.12),
                    Vec3::new(x2, 5.2, z - 0.12),
                ],
                Vec3::X * s,
                IRON,
            );
            stripes(
                &mut b.body,
                [
                    Vec3::new(x2, 0.7, z0 + 0.1),
                    Vec3::new(x2, 0.7, z1 - 0.1),
                    Vec3::new(x2, 1.7, z1 - 0.1),
                    Vec3::new(x2, 1.7, z0 + 0.1),
                ],
                Vec3::X * s,
                10,
                0.6,
                HAZARD,
                HAZARD_DARK,
            );
            lamp(
                &mut b.glow,
                Vec3::new(x + s * 0.4, 5.3, z0 - 0.6),
                0.9,
                LAMP,
            );
            lamp(
                &mut b.glow,
                Vec3::new(x + s * 0.4, 5.3, z1 + 0.6),
                0.9,
                LAMP,
            );
        }
    }
}

/// The dock tunnel's lit cavity: a glowing back wall, lit galleries down both sides,
/// lamps under the roof, a slipway and a launch on it, bow aft for the gate.
fn tunnel(b: &mut Build, stage: u8) {
    let w = TUNNEL_W / 2.;
    let back = TUNNEL_BACK + 0.06;
    let core = if stage >= 2 { FURNACE } else { WINDOW };
    face(
        &mut b.glow,
        [
            Vec3::new(-w + 0.8, 0., back),
            Vec3::new(w - 0.8, 0., back),
            Vec3::new(w - 0.8, TUNNEL_H - 0.6, back),
            Vec3::new(-w + 0.8, TUNNEL_H - 0.6, back),
        ],
        Vec3::Z,
        core,
    );
    for s in [-1., 1.] {
        let x = s * (w - 0.06);
        face(
            &mut b.glow,
            [
                Vec3::new(x, 1.2, TUNNEL_BACK + 1.),
                Vec3::new(x, 1.2, STERN - 1.5),
                Vec3::new(x, 1.7, STERN - 1.5),
                Vec3::new(x, 1.7, TUNNEL_BACK + 1.),
            ],
            -Vec3::X * s,
            FURNACE,
        );
        windows(
            &mut b.glow,
            Vec3::new(x, 2.7, TUNNEL_BACK + 2.),
            Vec3::Z * 2.6,
            -Vec3::X * s,
            13,
            1.3,
            1.3,
            dark(stage) * 0.5,
            WINDOW,
        );
        for k in 0..5 {
            lamp(
                &mut b.glow,
                Vec3::new(
                    s * (w - 1.),
                    TUNNEL_H - 0.5,
                    TUNNEL_BACK + 4. + k as f32 * 7.,
                ),
                0.7,
                WINDOW,
            );
        }
    }
    // The slipway rises gently from the mouth to the back wall, lit by bars of
    // amber light across it and lamp strips down its edges.
    let ramp_y = |z: f32| 0.15 + (STERN - z) / (STERN - TUNNEL_BACK) * 0.9;
    let up = Vec3::new(0., 1., 0.026);
    face(
        &mut b.body,
        [
            Vec3::new(-w, ramp_y(STERN), STERN),
            Vec3::new(w, ramp_y(STERN), STERN),
            Vec3::new(w, ramp_y(TUNNEL_BACK), TUNNEL_BACK),
            Vec3::new(-w, ramp_y(TUNNEL_BACK), TUNNEL_BACK),
        ],
        up,
        hull_paint(DECK, stage),
    );
    for s in [-1., 1.] {
        let (xa, xb) = (s * (w - 0.3), s * (w - 0.9));
        face(
            &mut b.glow,
            [
                Vec3::new(xa, ramp_y(STERN) + 0.03, STERN),
                Vec3::new(xb, ramp_y(STERN) + 0.03, STERN),
                Vec3::new(xb, ramp_y(TUNNEL_BACK) + 0.03, TUNNEL_BACK),
                Vec3::new(xa, ramp_y(TUNNEL_BACK) + 0.03, TUNNEL_BACK),
            ],
            up,
            HAZARD,
        );
    }
    for k in 0..6 {
        let z = STERN - 1.5 - k as f32 * 3.2;
        let y = ramp_y(z) + 0.03;
        face(
            &mut b.glow,
            [
                Vec3::new(-4.8, y, z),
                Vec3::new(4.8, y, z),
                Vec3::new(4.8, y, z - 0.7),
                Vec3::new(-4.8, y, z - 0.7),
            ],
            up,
            if k % 2 == 0 { WINDOW } else { FURNACE },
        );
    }
    // The galleries near the mouth glow floor to roof.
    for s in [-1., 1.] {
        let x = s * (w - 0.07);
        face(
            &mut b.glow,
            [
                Vec3::new(x, 0.3, STERN - 9.),
                Vec3::new(x, 0.3, STERN - 0.6),
                Vec3::new(x, 0.9, STERN - 0.6),
                Vec3::new(x, 0.9, STERN - 9.),
            ],
            -Vec3::X * s,
            FURNACE,
        );
    }
    launch(b, stage, Vec3::new(0., ramp_y(62.) + 0.3, 62.));
}

/// A small gunboat on the slipway, bow aft, ready to run out of the gate.
fn launch(b: &mut Build, stage: u8, at: Vec3) {
    let plan: Vec<(f32, f32)> = [
        (0., 8.),
        (2.2, 4.),
        (2.4, -5.),
        (1.6, -7.),
        (-1.6, -7.),
        (-2.4, -5.),
        (-2.2, 4.),
    ]
    .iter()
    .map(|&(x, z)| (at.x + x, at.z + z))
    .collect();
    let lp = HullPaint {
        bottom: ANTIFOUL,
        boot: BOOT,
        sides: paint(PALE, stage),
        deck: paint(TIMBER, stage),
    };
    hull(&mut b.body, &plan, 0.6, 1.6, 1.05, &lp);
    let deck = at + Vec3::Y * 1.2;
    slab(
        &mut b.body,
        deck + Vec3::new(0., 0., -1.),
        Vec3::new(2.6, 1.5, 3.4),
        paint(PLATE, stage),
        paint(IRON, stage),
    );
    stack(
        &mut b.body,
        deck + Vec3::new(0., 1.5, -2.),
        1.4,
        0.45,
        paint(HULL, stage),
        CRIMSON,
    );
    slab(
        &mut b.body,
        deck + Vec3::new(0., 0., 4.6),
        Vec3::new(1.2, 0.8, 1.4),
        paint(PLATE, stage),
        paint(PLATE, stage),
    );
    strut(
        &mut b.body,
        deck + Vec3::new(0., 0.4, 5.),
        deck + Vec3::new(0., 0.4, 7.),
        0.22,
        paint(IRON, stage),
    );
    windows(
        &mut b.glow,
        deck + Vec3::new(-0.9, 0.6, 0.7),
        Vec3::X * 0.9,
        Vec3::Z,
        3,
        0.5,
        0.4,
        0.,
        WINDOW,
    );
}

/// The tunnel mouth in her transom: armoured pylons either side carrying a lintel
/// high over the stern turret, hazard bands and red warning lamps.
fn mouth(b: &mut Build, stage: u8) {
    let w = TUNNEL_W / 2.;
    let d = FRAME.deck;
    for s in [-1., 1.] {
        let (x0, x1) = (s * (w + 0.2), s * (w + 4.6));
        block(
            &mut b.body,
            Vec3::new(x0.min(x1), 0., STERN - 5.),
            Vec3::new(x0.max(x1), 15.5, STERN + 1.2),
            hull_paint(PLATE, stage),
            hull_paint(IRON, stage),
        );
        stripes(
            &mut b.body,
            [
                Vec3::new(x0, 0.4, STERN + 1.2),
                Vec3::new(x1, 0.4, STERN + 1.2),
                Vec3::new(x1, 5., STERN + 1.2),
                Vec3::new(x0, 5., STERN + 1.2),
            ]
            .map(|p| p + Vec3::new(-s * 0.15, 0., 0.)),
            Vec3::Z,
            5,
            0.8,
            HAZARD,
            HAZARD_DARK,
        );
        let xm = (x0 + x1) * 0.5;
        face(
            &mut b.glow,
            [
                Vec3::new(xm - 0.8, 7., STERN + 1.24),
                Vec3::new(xm + 0.8, 7., STERN + 1.24),
                Vec3::new(xm + 0.8, 11.5, STERN + 1.24),
                Vec3::new(xm - 0.8, 11.5, STERN + 1.24),
            ],
            Vec3::Z,
            WINDOW,
        );
        lamp(
            &mut b.glow,
            Vec3::new((x0 + x1) * 0.5, 16.4, STERN + 0.6),
            1.6,
            LAMP,
        );
        lamp(&mut b.glow, Vec3::new(x1, d + 0.6, STERN + 1.6), 1.1, LAMP);
        lamp(
            &mut b.glow,
            Vec3::new(x0, TUNNEL_H + 0.3, STERN + 1.6),
            1.0,
            LAMP,
        );
        // Light strips down the pylon's inner face frame the portal.
        let xi = x0 - s * 0.05;
        for z in [STERN - 3.6, STERN - 0.2] {
            face(
                &mut b.glow,
                [
                    Vec3::new(xi, 0.4, z),
                    Vec3::new(xi, 0.4, z + 0.8),
                    Vec3::new(xi, 12.6, z + 0.8),
                    Vec3::new(xi, 12.6, z),
                ],
                -Vec3::X * s,
                if stage >= 2 { FURNACE } else { WINDOW },
            );
        }
    }
    // The lintel spans the pylons above the stern turret's sweep.
    let (lo, hi) = (13., 15.5);
    if stage < 2 {
        solid(
            &mut b.body,
            Vec3::new(-w - 4.6, lo, STERN - 3.5),
            Vec3::new(w + 4.6, hi, STERN + 1.),
            hull_paint(HULL, stage),
            hull_paint(IRON, stage),
        );
        stripes(
            &mut b.body,
            [
                Vec3::new(-w, lo + 0.3, STERN + 1.),
                Vec3::new(w, lo + 0.3, STERN + 1.),
                Vec3::new(w, hi - 0.3, STERN + 1.),
                Vec3::new(-w, hi - 0.3, STERN + 1.),
            ],
            Vec3::Z,
            12,
            0.7,
            HAZARD,
            HAZARD_DARK,
        );
        for k in 0..4 {
            lamp(
                &mut b.glow,
                Vec3::new(-4.5 + k as f32 * 3., lo - 0.4, STERN + 0.6),
                0.9,
                if k % 2 == 0 { LAMP } else { WINDOW },
            );
        }
    } else {
        fire(&mut b.glow, Vec3::new(w + 2.4, 15.5, STERN - 2.), 2.6);
    }
    // A hazard band over the mouth itself.
    stripes(
        &mut b.body,
        [
            Vec3::new(-w, TUNNEL_H + 0.05, STERN + 0.03),
            Vec3::new(w, TUNNEL_H + 0.05, STERN + 0.03),
            Vec3::new(w, d - 0.05, STERN + 0.03),
            Vec3::new(-w, d - 0.05, STERN + 0.03),
        ],
        Vec3::Z,
        12,
        0.7,
        HAZARD,
        HAZARD_DARK,
    );
}

// ---------------------------------------------------------------------------------
// The dockyard city.

/// The command tower forward: a lit block topped by a broad bridge and a mast.
fn command_tower(b: &mut Build, stage: u8) {
    let d = FRAME.deck;
    house(
        b,
        Vec3::new(-6.5, d, -58.),
        Vec3::new(6.5, 20., -44.),
        paint(PLATE, stage),
        paint(IRON, stage),
        4,
        dark(stage),
    );
    stripes(
        &mut b.body,
        [
            Vec3::new(-6.2, d + 0.3, -58.05),
            Vec3::new(6.2, d + 0.3, -58.05),
            Vec3::new(6.2, d + 2., -58.05),
            Vec3::new(-6.2, d + 2., -58.05),
        ],
        -Vec3::Z,
        8,
        0.6,
        HAZARD,
        HAZARD_DARK,
    );
    if stage >= 2 {
        stump(
            b,
            stage,
            Vec3::new(-9.5, 20., -57.),
            Vec3::new(9.5, 26., -45.),
            5,
        );
        return;
    }
    house(
        b,
        Vec3::new(-9.5, 20., -57.),
        Vec3::new(9.5, 26., -45.),
        paint(HULL, stage),
        paint(IRON, stage),
        2,
        dark(stage),
    );
    house(
        b,
        Vec3::new(-4., 26., -54.),
        Vec3::new(4., 30., -47.),
        paint(PLATE, stage),
        paint(IRON, stage),
        1,
        dark(stage),
    );
    for s in [-1., 1.] {
        lamp(&mut b.glow, Vec3::new(s * 9.5, 26.6, -57.), 1.1, LAMP);
    }
    if stage == 0 {
        lattice(
            &mut b.body,
            Vec3::new(0., 30., -50.5),
            Vec3::new(0., 44., -50.5),
            1.8,
            paint(IRON, stage),
        );
        strut(
            &mut b.body,
            Vec3::new(-4., 40., -50.5),
            Vec3::new(4., 40., -50.5),
            0.35,
            paint(IRON, stage),
        );
        lamp(&mut b.glow, Vec3::new(0., 44.8, -50.5), 1.3, LAMP);
    } else {
        lattice(
            &mut b.body,
            Vec3::new(0., 30., -50.5),
            Vec3::new(5., 33., -42.),
            1.8,
            paint(IRON, stage),
        );
        fire(&mut b.glow, Vec3::new(1.5, 30., -52.), 2.4);
    }
}

/// The furnace hall: a tall block with molten light pouring from great openings in
/// both flanks, and three red-banded stacks.
fn furnace_hall(b: &mut Build, stage: u8) {
    let d = FRAME.deck;
    let (z0, z1) = (-31., -8.);
    let top = if stage >= 2 { 15. } else { 24. };
    block(
        &mut b.body,
        Vec3::new(-7., d, z0),
        Vec3::new(7., top, z1),
        paint(HULL, stage),
        paint(IRON, stage),
    );
    // A sloped roof monitor along its ridge.
    if stage < 2 {
        let ridge = [
            Vec3::new(-7.4, top, z0 - 0.4),
            Vec3::new(7.4, top, z0 - 0.4),
            Vec3::new(7.4, top, z1 + 0.4),
            Vec3::new(-7.4, top, z1 + 0.4),
        ];
        prism(
            &mut b.body,
            &ridge,
            Vec3::Y * 3.,
            0.5,
            paint(RUST_DARK, stage),
            paint(IRON, stage),
        );
    }
    for s in [-1., 1.] {
        let x = s * 7.04;
        // The furnace mouth, and the pour running down to the deck.
        face(
            &mut b.glow,
            [
                Vec3::new(x, 11., -24.),
                Vec3::new(x, 11., -15.),
                Vec3::new(x, 15.5, -15.),
                Vec3::new(x, 15.5, -24.),
            ],
            Vec3::X * s,
            FURNACE,
        );
        face(
            &mut b.glow,
            [
                Vec3::new(x, 12., -22.),
                Vec3::new(x, 12., -17.),
                Vec3::new(x, 14.8, -17.),
                Vec3::new(x, 14.8, -22.),
            ]
            .map(|p| p + Vec3::X * s * 0.03),
            Vec3::X * s,
            WINDOW,
        );
        face(
            &mut b.glow,
            [
                Vec3::new(x, d + 0.2, -20.3),
                Vec3::new(x, d + 0.2, -18.7),
                Vec3::new(x, 11., -18.),
                Vec3::new(x, 11., -21.),
            ],
            Vec3::X * s,
            FURNACE,
        );
        windows(
            &mut b.glow,
            Vec3::new(x, 18., z0 + 2.),
            Vec3::Z * 3.,
            Vec3::X * s,
            8,
            1.4,
            1.4,
            dark(stage),
            WINDOW,
        );
        lamp(&mut b.glow, Vec3::new(x, 16.4, -24.6), 1., LAMP);
        lamp(&mut b.glow, Vec3::new(x, 16.4, -14.4), 1., LAMP);
    }
    for (k, z) in [-27.5f32, -19.5, -11.5].iter().enumerate() {
        let h = match (stage, k) {
            (0, _) => 26.,
            (1, 1) => 9.,
            (1, _) => 26.,
            _ => 4.,
        };
        let foot = Vec3::new(0., top + 1., *z);
        stack(&mut b.body, foot, h, 2.4, paint(HULL, stage), CRIMSON);
        if h < 10. {
            wreckage(&mut b.body, foot + Vec3::Y * h, 3.5, 3.5, 60 + k as u32);
            fire(&mut b.glow, foot + Vec3::Y * h, 3.);
        } else {
            // Furnace light in the stack's mouth.
            tube(
                &mut b.glow,
                foot + Vec3::Y * (h - 0.1),
                foot + Vec3::Y * (h + 0.02),
                1.7,
                1.7,
                FURNACE,
            );
        }
    }
}

/// Two storage tanks under domes amidships, and a pipe run between them.
fn tanks(b: &mut Build, stage: u8) {
    let d = FRAME.deck;
    for (k, s) in [-1f32, 1.].iter().enumerate() {
        let foot = Vec3::new(s * 3.4, d, 2.);
        tier(
            &mut b.body,
            foot,
            Vec3::new(6.6, 7., 6.6),
            1.,
            paint(PLATE, stage),
            paint(PLATE, stage),
        );
        if stage >= 2 && k == 0 {
            wreckage(&mut b.body, foot + Vec3::Y * 7., 5., 5., 130);
            fire(&mut b.glow, foot + Vec3::Y * 7., 3.5);
            continue;
        }
        tier(
            &mut b.body,
            foot + Vec3::Y * 7.,
            Vec3::new(6.6, 2.2, 6.6),
            0.62,
            paint(PLATE_LIGHT, stage),
            paint(PLATE_LIGHT, stage),
        );
        tier(
            &mut b.body,
            foot + Vec3::Y * 9.2,
            Vec3::new(4.1, 1.2, 4.1),
            0.45,
            paint(PLATE_LIGHT, stage),
            paint(PLATE_LIGHT, stage),
        );
        stripes(
            &mut b.body,
            [
                Vec3::new(s * 3.4 - 2.2, d + 4., 2. - 3.32),
                Vec3::new(s * 3.4 + 2.2, d + 4., 2. - 3.32),
                Vec3::new(s * 3.4 + 2.2, d + 5.2, 2. - 3.32),
                Vec3::new(s * 3.4 - 2.2, d + 5.2, 2. - 3.32),
            ],
            -Vec3::Z,
            6,
            0.6,
            HAZARD,
            HAZARD_DARK,
        );
    }
    for y in [d + 8., d + 9.4] {
        drum(
            &mut b.body,
            Vec3::new(-0.6, y, -6.5),
            Vec3::new(-0.6, y, 10.),
            0.5,
            paint(COPPER, stage),
        );
    }
}

/// The dense lit blocks of the yard city, stepping up between the turrets.
fn city_blocks(b: &mut Build, stage: u8) {
    let d = FRAME.deck;
    // Forward of the furnace hall.
    house(
        b,
        Vec3::new(-6., d, -43.),
        Vec3::new(6., 16., -32.),
        paint(PLATE, stage),
        paint(IRON, stage),
        3,
        dark(stage),
    );
    block_or_stump(
        b,
        stage,
        Vec3::new(-7.5, 16., -42.),
        Vec3::new(7.5, 24., -33.),
        2,
        11,
    );
    // Aft of the tanks: the tallest stack of blocks.
    house(
        b,
        Vec3::new(-6.5, d, 11.),
        Vec3::new(6.5, 18., 30.),
        paint(PLATE, stage),
        paint(IRON, stage),
        3,
        dark(stage),
    );
    block_or_stump(
        b,
        stage,
        Vec3::new(-8.5, 18., 12.),
        Vec3::new(4., 27., 22.),
        2,
        21,
    );
    block_or_stump(
        b,
        stage,
        Vec3::new(-3., 18., 22.),
        Vec3::new(8.5, 31., 29.),
        3,
        31,
    );
    if stage < 2 {
        house(
            b,
            Vec3::new(-6., 27., 13.),
            Vec3::new(1., 35., 20.),
            paint(HULL, stage),
            paint(IRON, stage),
            2,
            dark(stage),
        );
        // A walkway and pipe bridge to the dock control.
        solid(
            &mut b.body,
            Vec3::new(-1.5, 22., 29.),
            Vec3::new(1.5, 23., 50.),
            paint(IRON, stage),
            paint(DECK, stage),
        );
        drum(
            &mut b.body,
            Vec3::new(2.5, 24., 29.),
            Vec3::new(2.5, 24., 50.),
            0.6,
            paint(COPPER, stage),
        );
    }
    house(
        b,
        Vec3::new(-6., d, 30.),
        Vec3::new(6., 15., 44.),
        paint(HULL, stage),
        paint(IRON, stage),
        2,
        dark(stage),
    );
    // A long assembly-hall window band.
    for s in [-1., 1.] {
        face(
            &mut b.glow,
            [
                Vec3::new(s * 6.04, 9., 31.5),
                Vec3::new(s * 6.04, 9., 42.5),
                Vec3::new(s * 6.04, 10.6, 42.5),
                Vec3::new(s * 6.04, 10.6, 31.5),
            ],
            Vec3::X * s,
            if stage >= 2 { FURNACE } else { WINDOW },
        );
    }
    if stage >= 1 {
        fire(&mut b.glow, Vec3::new(3., 18., 26.), 2.6);
        fire(&mut b.glow, Vec3::new(-3.5, 24., -38.), 3.);
        fire(&mut b.glow, Vec3::new(-4., 15., 37.), 2.6);
        wreckage(&mut b.body, Vec3::new(-3.5, 24., -38.), 5., 5., 140);
    }
}

/// The dock control over the tunnel: a narrow stem past the after turrets, widening
/// above them into a broad lit house overlooking the stern.
fn dock_control(b: &mut Build, stage: u8) {
    let d = FRAME.deck;
    block(
        &mut b.body,
        Vec3::new(-5., d, 44.),
        Vec3::new(5., 18., 61.),
        paint(HULL, stage),
        paint(IRON, stage),
    );
    for s in [-1., 1.] {
        windows(
            &mut b.glow,
            Vec3::new(s * 5.02, 14., 46.),
            Vec3::Z * 3.,
            Vec3::X * s,
            5,
            1.2,
            1.2,
            dark(stage),
            WINDOW,
        );
    }
    if stage >= 2 {
        stump(
            b,
            stage,
            Vec3::new(-9., 18., 47.),
            Vec3::new(9., 25., 61.),
            41,
        );
        return;
    }
    house(
        b,
        Vec3::new(-9., 18., 47.),
        Vec3::new(9., 25., 61.),
        paint(PLATE, stage),
        paint(IRON, stage),
        2,
        dark(stage),
    );
    // The control room's long window looks aft over the gate.
    face(
        &mut b.glow,
        [
            Vec3::new(-7.5, 21.5, 61.06),
            Vec3::new(7.5, 21.5, 61.06),
            Vec3::new(7.5, 23.8, 61.06),
            Vec3::new(-7.5, 23.8, 61.06),
        ],
        Vec3::Z,
        WINDOW,
    );
    for s in [-1., 1.] {
        lamp(&mut b.glow, Vec3::new(s * 9., 25.7, 61.), 1.1, LAMP);
    }
}

/// A gantry crane straddling her whole beam at `z`, a hull section slung under its
/// trolley. Battered, the after gantry's load has fallen; wrecked, only leg stumps
/// stand.
fn gantry(b: &mut Build, stage: u8, z: f32, k: u32) {
    let d = FRAME.deck;
    let (h, x) = (35., 18.8);
    let color = paint(CRANE, stage);
    if stage >= 2 {
        for s in [-1., 1.] {
            lattice(
                &mut b.body,
                Vec3::new(s * x, d, z),
                Vec3::new(s * x, d + 9., z),
                2.6,
                color,
            );
            fire(&mut b.glow, Vec3::new(s * x, d + 9., z), 2.2);
        }
        return;
    }
    for s in [-1., 1.] {
        lattice(
            &mut b.body,
            Vec3::new(s * x, d, z - 2.8),
            Vec3::new(s * x, h, z - 0.8),
            2.2,
            color,
        );
        lattice(
            &mut b.body,
            Vec3::new(s * x, d, z + 2.8),
            Vec3::new(s * x, h, z + 0.8),
            2.2,
            color,
        );
        slab(
            &mut b.body,
            Vec3::new(s * x, d, z),
            Vec3::new(2.8, 1., 8.),
            paint(IRON, stage),
            paint(IRON, stage),
        );
        lamp(&mut b.glow, Vec3::new(s * x, h + 2.4, z), 1.2, LAMP);
    }
    if stage == 1 && k == 1 {
        // Battered, the forward gantry's beam is shot through and its port half
        // hangs down onto the city.
        lattice(
            &mut b.body,
            Vec3::new(-1., h + 1., z),
            Vec3::new(x + 1.5, h + 1., z),
            2.6,
            color,
        );
        lattice(
            &mut b.body,
            Vec3::new(-x, h - 0.5, z),
            Vec3::new(-2.5, h - 9., z + 1.5),
            2.6,
            color,
        );
        fire(&mut b.glow, Vec3::new(-1., h - 1., z), 2.4);
        return;
    }
    lattice(
        &mut b.body,
        Vec3::new(-x - 1.5, h + 1., z),
        Vec3::new(x + 1.5, h + 1., z),
        2.6,
        color,
    );
    let trolley = Vec3::new(if k == 0 { 11. } else { -11.5 }, h - 0.6, z);
    house(
        b,
        trolley - Vec3::new(2.2, 0., 1.6),
        trolley + Vec3::new(2.2, 2.6, 1.6),
        paint(PLATE, stage),
        paint(IRON, stage),
        1,
        dark(stage),
    );
    if stage == 1 && k == 0 {
        return;
    }
    let load = trolley - Vec3::Y * 13.;
    for dz in [-4., 4.] {
        strut(
            &mut b.body,
            trolley,
            load + Vec3::new(0., 2., dz),
            0.18,
            IRON,
        );
    }
    hull_section(b, stage, load);
}

/// A rust-red hull section slung from a gantry.
fn hull_section(b: &mut Build, stage: u8, at: Vec3) {
    let plan: Vec<(f32, f32)> = [
        (0., -7.),
        (2.4, -4.),
        (2.6, 5.),
        (2., 7.),
        (-2., 7.),
        (-2.6, 5.),
        (-2.4, -4.),
    ]
    .iter()
    .map(|&(x, z)| (at.x + x, at.z + z))
    .collect();
    let paint_rust = HullPaint {
        bottom: paint(RUST_DARK, stage),
        boot: paint(RUST, stage),
        sides: paint(RUST, stage),
        deck: paint(RUST_DARK, stage),
    };
    hull_raised(&mut b.body, &plan, at.y, &paint_rust);
}

/// A hull walled from `y` up 3 m with a keel under it, for a section hanging in air.
fn hull_raised(m: &mut Facets, plan: &[(f32, f32)], y: f32, paint: &HullPaint) {
    let n = plan.len();
    let c = plan.iter().fold((0., 0.), |c, p| {
        (c.0 + p.0 / n as f32, c.1 + p.1 / n as f32)
    });
    let top: Vec<Vec3> = plan
        .iter()
        .map(|&(x, z)| Vec3::new(x, y + 2.5, z))
        .collect();
    let keel: Vec<Vec3> = plan
        .iter()
        .map(|&(x, z)| Vec3::new(c.0 + (x - c.0) * 0.45, y, c.1 + (z - c.1) * 0.9))
        .collect();
    // Its keel plate, then walls from the narrow keel up to the deck, then the deck.
    let under = Vec3::new(c.0, y, c.1);
    for i in 0..n {
        let j = (i + 1) % n;
        let (p, q) = (keel[i], keel[j]);
        if (p - under).cross(q - under).y < 0. {
            m.triangle([under, p, q], paint.bottom);
        } else {
            m.triangle([under, q, p], paint.bottom);
        }
    }
    for i in 0..n {
        let j = (i + 1) % n;
        let mid = (top[i] + top[j]) * 0.5;
        let out = Vec3::new(mid.x - c.0, 0., mid.z - c.1);
        face(
            m,
            [keel[i], keel[j], top[j], top[i]],
            out - Vec3::Y * 0.3,
            paint.sides,
        );
    }
    let centre = Vec3::new(c.0, y + 2.5, c.1);
    for i in 0..n {
        let j = (i + 1) % n;
        let (p, q) = (top[i], top[j]);
        if (p - centre).cross(q - centre).y > 0. {
            m.triangle([centre, p, q], paint.deck);
        } else {
            m.triangle([centre, q, p], paint.deck);
        }
    }
}

/// Yellow jib cranes on the city roofs.
fn yard_cranes(b: &mut Build, stage: u8) {
    if stage >= 2 {
        return;
    }
    let color = paint(CRANE, stage);
    crane(
        &mut b.body,
        Vec3::new(4., 16., -38.),
        Vec3::new(1., 0., -0.4),
        11.,
        13.,
        color,
    );
    if stage == 0 {
        crane(
            &mut b.body,
            Vec3::new(-4.5, 31., 25.5),
            Vec3::new(-1., 0., 0.3),
            9.,
            12.,
            color,
        );
    }
    crane(
        &mut b.body,
        Vec3::new(5.5, 18., 15.),
        Vec3::new(1., 0., 0.6),
        8.,
        11.,
        color,
    );
}

// ---------------------------------------------------------------------------------
// The gate.

/// Her stern dock gate, apart from her so it can be lowered: a panel in the plane
/// z = 0 facing +z (aft), its hinge along its foot at the origin.
pub fn gate(b: &mut Build, stage: u8) {
    let (w, h) = (TUNNEL_W / 2., TUNNEL_H);
    let t = 0.7;
    solid(
        &mut b.body,
        Vec3::new(-w, 0., -t),
        Vec3::new(w, h, 0.),
        hull_paint(PLATE, stage),
        hull_paint(IRON, stage),
    );
    // Ribs on its outer face: the treads once it is down as a ramp.
    for k in 0..7 {
        let x = -w + 1. + k as f32 * (TUNNEL_W - 2.) / 6.;
        if stage >= 2 && k == 5 {
            continue;
        }
        strut(
            &mut b.body,
            Vec3::new(x, 1.3, 0.2),
            Vec3::new(x, h - 1.3, 0.2),
            0.45,
            hull_paint(PLATE_LIGHT, stage),
        );
    }
    strut(
        &mut b.body,
        Vec3::new(-w + 0.4, h - 1.05, 0.15),
        Vec3::new(w - 0.4, h - 1.05, 0.15),
        0.5,
        hull_paint(PLATE_LIGHT, stage),
    );
    stripes(
        &mut b.body,
        [
            Vec3::new(-w + 0.15, h - 0.75, 0.01),
            Vec3::new(w - 0.15, h - 0.75, 0.01),
            Vec3::new(w - 0.15, h - 0.12, 0.01),
            Vec3::new(-w + 0.15, h - 0.12, 0.01),
        ],
        Vec3::Z,
        14,
        -0.8,
        scorched(HAZARD, burnt(stage) * 0.5),
        HAZARD_DARK,
    );
    stripes(
        &mut b.body,
        [
            Vec3::new(-w + 0.15, 0.12, 0.01),
            Vec3::new(w - 0.15, 0.12, 0.01),
            Vec3::new(w - 0.15, 1.1, 0.01),
            Vec3::new(-w + 0.15, 1.1, 0.01),
        ],
        Vec3::Z,
        14,
        0.8,
        scorched(HAZARD, burnt(stage) * 0.5),
        HAZARD_DARK,
    );
    // Hinge knuckles along its foot.
    for k in 0..4 {
        let x = -w + 1.5 + k as f32 * 3.67;
        drum(
            &mut b.body,
            Vec3::new(x - 0.8, 0.25, -0.35),
            Vec3::new(x + 0.8, 0.25, -0.35),
            0.45,
            IRON,
        );
    }
    for s in [-1., 1.] {
        lamp(
            &mut b.glow,
            Vec3::new(s * (w - 0.6), h - 0.4, 0.45),
            0.8,
            LAMP,
        );
    }
    if stage >= 1 {
        // A shell hole punched through it, scorched round.
        face(
            &mut b.body,
            [
                Vec3::new(1.4, 2.2, 0.03),
                Vec3::new(3.4, 2.4, 0.03),
                Vec3::new(3.1, 4.1, 0.03),
                Vec3::new(1.2, 3.8, 0.03),
            ],
            Vec3::Z,
            SOOT,
        );
    }
    if stage >= 2 {
        face(
            &mut b.glow,
            [
                Vec3::new(1.8, 2.6, 0.06),
                Vec3::new(3., 2.7, 0.06),
                Vec3::new(2.8, 3.7, 0.06),
                Vec3::new(1.6, 3.5, 0.06),
            ],
            Vec3::Z,
            FURNACE,
        );
        face(
            &mut b.body,
            [
                Vec3::new(-5.8, 2.6, 0.03),
                Vec3::new(-3.6, 2.9, 0.03),
                Vec3::new(-4., 4.6, 0.03),
                Vec3::new(-6.1, 4.2, 0.03),
            ],
            Vec3::Z,
            SOOT,
        );
    }
}
