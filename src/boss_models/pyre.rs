//! The Pyre: an oil rig turned warship. A furnace platform stands on four splayed legs
//! high over her turrets, crowned by a derrick, flare booms and oil tanks, and her bow
//! spouts lay lines of oil toward the player that she then sets alight.
use super::kit::*;

pub const FRAME: &Frame = &PARLIAMENT;

/// The tips of her flare stacks, where her gas flames burn: two booms reaching out
/// over her bow quarters and a tall stack aft.
pub const FLARES: &[Vec3] = &[
    Vec3::new(-21.5, 31.5, -19.5),
    Vec3::new(21.5, 31.5, -19.5),
    Vec3::new(0., 45., 15.5),
];

/// Her oil outlets: two nozzles either side of her stem near the waterline, aimed
/// ahead, from which she lays her burning lines.
pub const SPOUTS: &[Vec3] = &[Vec3::new(-2.6, 1.1, -40.6), Vec3::new(2.6, 1.1, -40.6)];

const TAU: f32 = std::f32::consts::TAU;
/// Her sooty black paint and the oily brown of her pipework.
const BLACK: Color = Color::srgb_u8(38, 36, 35);
const OILY: Color = Color::srgb_u8(58, 48, 40);
/// The rust red of her legs.
const LEG: Color = Color::srgb_u8(110, 46, 34);
/// The platform: her process deck, a thick block on the legs above her turrets.
const DECK_LOW: f32 = 11.2;
const DECK_TOP: f32 = 17.;
const DECK_X: f32 = 11.;
const DECK_Z: f32 = 13.;

/// Draws the Pyre at `stage`: hull, legs, platform, derrick, flares, tanks and spouts.
pub fn build(b: &mut Build, stage: u8) {
    hull_body(b, stage);
    legs(b, stage);
    platform(b, stage);
    derrick(b, stage);
    flares(b, stage);
    tanks(b, stage);
    stacks(b, stage);
    cranes(b, stage);
    bow_spouts(b, stage);
    stern_works(b, stage);
}

// ---------------------------------------------------------------------------------
// Hull and legs.

fn hull_body(b: &mut Build, stage: u8) {
    let k = burnt(stage);
    let paint = HullPaint {
        bottom: RUST_DARK,
        boot: scorched(RUST, k * 0.5),
        sides: scorched(BLACK, k),
        deck: scorched(OILY, k),
    };
    hull(&mut b.body, &outline(FRAME), 3., FRAME.deck, 1.04, &paint);
    // Rust weeping down her sides from the scuppers.
    for i in 0..10 {
        let s = if i % 2 == 0 { -1. } else { 1. };
        let z = -12. + (i / 2) as f32 * 5.5 + hash(i) * 2.;
        let x = side_x(z) + 0.12;
        let (w, h) = (0.7 + hash(i + 40), 1.6 + hash(i + 80) * 1.6);
        let top = FRAME.deck - 0.2;
        face(
            &mut b.body,
            &[
                Vec3::new(s * x, top - h, z),
                Vec3::new(s * x, top - h, z + w),
                Vec3::new(s * x, top, z + w * 1.4),
                Vec3::new(s * x, top, z),
            ],
            Vec3::X * s,
            scorched(RUST, k * 0.6),
        );
    }
}

/// Her hull's half-beam at `z` (near enough, at her deck), from the frame's plan.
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
    best * 1.04
}

/// Four splayed legs from caisson feet in the sea to the platform's corners, braced to
/// her hull below the deck so her secondaries stay clear.
fn legs(b: &mut Build, stage: u8) {
    let k = burnt(stage);
    for (sx, sz) in [(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)] {
        let foot = Vec3::new(sx * 14.5, 0., sz * 16.5);
        let head = Vec3::new(sx * (DECK_X - 1.3), DECK_LOW, sz * (DECK_Z - 1.6));
        drum(
            &mut b.body,
            foot - Vec3::Y * 2.,
            foot + Vec3::Y * 1.6,
            3.4,
            scorched(RUST_DARK, k),
        );
        drum(
            &mut b.body,
            foot + Vec3::Y * 1.6,
            foot + Vec3::Y * 2.2,
            2.9,
            scorched(BLACK, k),
        );
        let base = foot + Vec3::Y * 2.2;
        let corner = |t: f32, i: usize| {
            let w = 1.5 + (1.2 - 1.5) * t;
            let (x, z) = [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)][i];
            base.lerp(head, t) + Vec3::new(x * w, 0., z * w)
        };
        let section = |t0: f32, t1: f32| {
            let (a, c) = (corner(t0, 0), corner(t1, 0));
            [
                a,
                corner(t0, 1),
                corner(t0, 2),
                corner(t0, 3),
                c,
                corner(t1, 1),
                corner(t1, 2),
                corner(t1, 3),
            ]
        };
        let knee = 0.32;
        hexa(&mut b.body, section(0., knee - 0.14), scorched(LEG, k));
        hexa(&mut b.body, section(knee, 1.), scorched(BLACK, k));
        // Hazard rings where the rust meets the black.
        for r in 0..4 {
            let (t0, t1) = (
                knee - 0.14 + r as f32 * 0.035,
                knee - 0.14 + (r + 1) as f32 * 0.035,
            );
            let paint = if r % 2 == 0 {
                scorched(HAZARD, k)
            } else {
                HAZARD_DARK
            };
            hexa(&mut b.body, section(t0, t1), paint);
        }
        // Box girders tie the caisson to her hull, low under her deck edge.
        let hull_side = Vec3::new(sx * (side_x(foot.z) - 1.), 1.2, foot.z);
        strut(
            &mut b.body,
            hull_side,
            foot + Vec3::Y * 1.2,
            1.4,
            scorched(BLACK, k),
        );
        strut(
            &mut b.body,
            hull_side + Vec3::Y * 1.6,
            foot + Vec3::new(0., 1.9, -sz * 2.4),
            0.8,
            scorched(RUST_DARK, k),
        );
        lamp(&mut b.glow, foot + Vec3::new(sx * 3.4, 2.4, 0.), 0.9, LAMP);
    }
}

// ---------------------------------------------------------------------------------
// The platform.

/// Her process deck: a thick block on the legs, high over her turrets, its walls
/// burning with arched furnace mouths and lit windows.
fn platform(b: &mut Build, stage: u8) {
    let k = burnt(stage);
    let (min, max) = (
        Vec3::new(-DECK_X, DECK_LOW, -DECK_Z),
        Vec3::new(DECK_X, DECK_TOP, DECK_Z),
    );
    solid(&mut b.body, min, max, scorched(BLACK, k), scorched(OILY, k));
    // A rusted skirt and a hazard band round its foot.
    let skirt = DECK_LOW + 1.4;
    for (a, c, out) in walls(min.with_y(DECK_LOW), max) {
        let quad = [a, c, c.with_y(skirt), a.with_y(skirt)];
        stripes(
            &mut b.body,
            quad,
            out,
            ((c - a).length() / 1.6) as usize,
            0.5,
            scorched(HAZARD, k),
            HAZARD_DARK,
        );
    }
    furnace_mouths(b, stage);
    // A row of lit windows under the deck's lip.
    let dark = [0.2, 0.55, 0.8][usize::from(stage.min(2))];
    for (a, c, out) in walls(min.with_y(DECK_TOP - 1.6), max) {
        let len = (c - a).length();
        let n = (len / 1.5) as usize;
        let step = (c - a) / n as f32;
        windows(
            &mut b.glow,
            a + step * 0.5,
            step,
            out,
            n,
            0.6,
            0.8,
            dark,
            WINDOW,
        );
    }
    // A railing round the deck's edge.
    let y = DECK_TOP;
    let ring = [
        Vec3::new(-DECK_X, y, -DECK_Z),
        Vec3::new(DECK_X, y, -DECK_Z),
        Vec3::new(DECK_X, y, DECK_Z),
        Vec3::new(-DECK_X, y, DECK_Z),
        Vec3::new(-DECK_X, y, -DECK_Z),
    ];
    rail(&mut b.body, &ring, 1.1, scorched(HAZARD, k));
    pipe_racks(b, stage);
    grates(b, stage);
    for (x, z) in [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)] {
        lamp(
            &mut b.glow,
            Vec3::new(x * (DECK_X - 0.4), DECK_TOP + 1.6, z * (DECK_Z - 0.4)),
            1.0,
            SEARCH,
        );
    }
    if stage >= 2 {
        fire_patch(&mut b.glow, Vec3::new(-6., DECK_TOP, 6.), 4.);
        fire_patch(&mut b.glow, Vec3::new(5., DECK_TOP, -4.), 3.5);
        flames(&mut b.glow, Vec3::new(-6., DECK_TOP, 6.), 5.);
        flames(&mut b.glow, Vec3::new(5., DECK_TOP, -4.), 4.);
    }
}

/// Furnace grates in the platform's belly, glowing down on her turrets and the sea.
fn grates(b: &mut Build, stage: u8) {
    let y = DECK_LOW - 0.06;
    for (i, (x, z)) in [(-5.5, -6.5), (5.5, -6.5), (-5.5, 6.5), (5.5, 6.5)]
        .into_iter()
        .enumerate()
    {
        if stage == 1 && i == 2 {
            continue;
        }
        let (hx, hz) = (3.6, 4.2);
        let c = Vec3::new(x, y, z);
        face(
            &mut b.glow,
            &[
                c + Vec3::new(-hx, 0., -hz),
                c + Vec3::new(hx, 0., -hz),
                c + Vec3::new(hx, 0., hz),
                c + Vec3::new(-hx, 0., hz),
            ],
            -Vec3::Y,
            FURNACE,
        );
        for k in 0..4 {
            let bz = z - hz + (k as f32 + 0.5) * hz / 2.;
            strut(
                &mut b.body,
                Vec3::new(x - hx, y - 0.2, bz),
                Vec3::new(x + hx, y - 0.2, bz),
                0.35,
                IRON,
            );
        }
    }
}

/// The four walls of the box from `min` to `max` at `min.y`: foot ends and the
/// outward normal, wound so each runs left to right seen from outside.
fn walls(min: Vec3, max: Vec3) -> [(Vec3, Vec3, Vec3); 4] {
    let y = min.y;
    [
        (
            Vec3::new(min.x, y, min.z),
            Vec3::new(max.x, y, min.z),
            -Vec3::Z,
        ),
        (
            Vec3::new(max.x, y, max.z),
            Vec3::new(min.x, y, max.z),
            Vec3::Z,
        ),
        (
            Vec3::new(min.x, y, max.z),
            Vec3::new(min.x, y, min.z),
            -Vec3::X,
        ),
        (
            Vec3::new(max.x, y, min.z),
            Vec3::new(max.x, y, max.z),
            Vec3::X,
        ),
    ]
}

/// Big arched furnace mouths on every wall of the platform, glowing orange. Fewer burn
/// as she is battered, and the wrecked ones gape wider.
fn furnace_mouths(b: &mut Build, stage: u8) {
    let (min, max) = (
        Vec3::new(-DECK_X, DECK_LOW, -DECK_Z),
        Vec3::new(DECK_X, DECK_TOP, DECK_Z),
    );
    for (w, (a, c, out)) in walls(min, max).into_iter().enumerate() {
        let len = (c - a).length();
        let n = if len > 24. { 4 } else { 3 };
        let along = (c - a) / len;
        for i in 0..n {
            if stage == 1 && hash((w * 7 + i) as u32) < 0.3 {
                continue;
            }
            let centre = a + along * (len * (i as f32 + 0.5) / n as f32) + out * 0.07;
            let (hw, low, high) = if stage >= 2 {
                (1.9, 1.6, 4.4)
            } else {
                (1.4, 1.7, 3.7)
            };
            let arch = [
                centre + Vec3::Y * low - along * hw,
                centre + Vec3::Y * low + along * hw,
                centre + Vec3::Y * high + along * hw,
                centre + Vec3::Y * (high + 0.9) + along * hw * 0.45,
                centre + Vec3::Y * (high + 0.9) - along * hw * 0.45,
                centre + Vec3::Y * high - along * hw,
            ];
            face(&mut b.glow, &arch, out, FURNACE);
            // A hotter yellow core in each mouth.
            let core = [
                centre + Vec3::Y * low - along * hw * 0.5 + out * 0.03,
                centre + Vec3::Y * low + along * hw * 0.5 + out * 0.03,
                centre + Vec3::Y * (low + 1.2) + along * hw * 0.5 + out * 0.03,
                centre + Vec3::Y * (low + 1.2) - along * hw * 0.5 + out * 0.03,
            ];
            face(&mut b.glow, &core, out, WINDOW);
        }
    }
}

/// Pipe racks along the platform's top and down its fore face, oily and rusted.
fn pipe_racks(b: &mut Build, stage: u8) {
    let k = burnt(stage);
    let y = DECK_TOP + 0.8;
    for (i, x) in [-9.6, -8.8, 8.8, 9.6].into_iter().enumerate() {
        let r = if i % 3 == 0 { 0.45 } else { 0.35 };
        let paint = if i % 2 == 0 {
            scorched(OILY, k)
        } else {
            scorched(RUST, k)
        };
        drum(
            &mut b.body,
            Vec3::new(x, y, -DECK_Z + 1.),
            Vec3::new(x, y, DECK_Z - 1.),
            r,
            paint,
        );
    }
    for z in [-10., -4., 2., 8.] {
        for x in [-9.2, 9.2] {
            slab(
                &mut b.body,
                Vec3::new(x, DECK_TOP, z),
                Vec3::new(2.2, 0.5, 0.4),
                scorched(IRON, k),
                scorched(IRON, k),
            );
        }
    }
}

// ---------------------------------------------------------------------------------
// The derrick.

/// Her derrick: a tapering lattice tower over a drill-floor house, with a crown block,
/// red lamps and a hazard-striped foot. Bent when battered, a stump when wrecked.
fn derrick(b: &mut Build, stage: u8) {
    let k = burnt(stage);
    let foot = Vec3::new(0., DECK_TOP, 1.);
    house(
        b,
        foot + Vec3::new(-5., 0., -4.),
        foot + Vec3::new(5., 4.5, 4.),
        scorched(BLACK, k),
        scorched(RUST_DARK, k),
        2,
        [0.2, 0.5, 0.8][usize::from(stage.min(2))],
    );
    let base = foot + Vec3::Y * 4.5;
    let paint = scorched(RUST, k * 0.8);
    match stage {
        0 => {
            tower(&mut b.body, base, 7.5, 2.2, 26., Vec3::ZERO, paint);
            crown(b, base + Vec3::Y * 26., stage);
        }
        1 => {
            tower(&mut b.body, base, 7.5, 3.6, 17., Vec3::ZERO, paint);
            let knee = base + Vec3::Y * 17.;
            tower(
                &mut b.body,
                knee,
                3.6,
                2.2,
                9.,
                Vec3::new(4.5, 0., 1.5),
                paint,
            );
            crown(b, knee + Vec3::new(4.5, 9., 1.5), stage);
        }
        _ => {
            tower(
                &mut b.body,
                base,
                7.5,
                5.4,
                7.,
                Vec3::ZERO,
                scorched(paint, 0.6),
            );
            // The upper derrick lies fallen across her deck toward the stern.
            let lie = base + Vec3::new(1., 1., 4.);
            lattice(
                &mut b.body,
                lie,
                lie + Vec3::new(3., -1.5, 11.),
                2.6,
                scorched(paint, 0.6),
            );
            fire_patch(&mut b.glow, base + Vec3::Y * 0.1, 3.);
            flames(&mut b.glow, base, 6.);
        }
    }
    let band = [
        base + Vec3::new(-3.75, -2.2, -3.8),
        base + Vec3::new(3.75, -2.2, -3.8),
        base + Vec3::new(3.75, -0.4, -3.8),
        base + Vec3::new(-3.75, -0.4, -3.8),
    ];
    let lift = Vec3::new(0., 0., -0.25);
    stripes(
        &mut b.body,
        band.map(|p| p + lift),
        -Vec3::Z,
        8,
        0.6,
        scorched(HAZARD, k),
        HAZARD_DARK,
    );
}

/// The crown block atop the derrick, lamps at its corners.
fn crown(b: &mut Build, top: Vec3, stage: u8) {
    let k = burnt(stage);
    slab(
        &mut b.body,
        top,
        Vec3::new(3.2, 1.6, 3.2),
        scorched(HAZARD, k),
        scorched(IRON, k),
    );
    for (x, z) in [(-1.6, -1.6), (1.6, -1.6), (1.6, 1.6), (-1.6, 1.6)] {
        lamp(&mut b.glow, top + Vec3::new(x, 1.9, z), 0.9, LAMP);
    }
    strut(&mut b.body, top, top - Vec3::Y * 9., 0.15, IRON);
    slab(
        &mut b.body,
        top - Vec3::Y * 10.5,
        Vec3::new(1.4, 1.6, 1.4),
        scorched(HAZARD, k),
        scorched(HAZARD, k),
    );
}

/// A tapering square truss from `foot`: `w0` across at the foot, `w1` at the head,
/// `height` tall, its head leaning by `lean`.
fn tower(m: &mut Facets, foot: Vec3, w0: f32, w1: f32, height: f32, lean: Vec3, color: Color) {
    let corner = |t: f32, i: usize| {
        let w = (w0 + (w1 - w0) * t) / 2.;
        let (x, z) = [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)][i];
        foot + lean * t + Vec3::new(x * w, height * t, z * w)
    };
    for i in 0..4 {
        strut(m, corner(0., i), corner(1., i), 0.55, color);
    }
    let bays = (height / 4.5).ceil() as usize;
    for k in 0..=bays {
        let t = k as f32 / bays as f32;
        for i in 0..4 {
            strut(m, corner(t, i), corner(t, (i + 1) % 4), 0.32, color);
            if k < bays {
                let t1 = (k + 1) as f32 / bays as f32;
                let (p, q) = if k % 2 == 0 {
                    (corner(t, i), corner(t1, (i + 1) % 4))
                } else {
                    (corner(t, (i + 1) % 4), corner(t1, i))
                };
                strut(m, p, q, 0.24, color);
            }
        }
    }
}

// ---------------------------------------------------------------------------------
// Flares, tanks, stacks and cranes.

/// Her flare booms: two lattice booms reaching out over her bow quarters and a tall
/// flare stack aft, each with a burner head and a pilot glow where the game's flames
/// burn. They stand through every stage: her fires never go out.
fn flares(b: &mut Build, stage: u8) {
    let k = burnt(stage);
    let paint = scorched(HAZARD, k * 0.7);
    for (i, &tip) in FLARES.iter().enumerate() {
        let root = if i < 2 {
            Vec3::new(
                tip.x.signum() * (DECK_X - 1.5),
                DECK_TOP + 0.5,
                -DECK_Z + 2.,
            )
        } else {
            Vec3::new(0., DECK_TOP, DECK_Z - 2.5)
        };
        let neck = tip - (tip - root).normalize() * 1.6;
        if i < 2 {
            lattice(&mut b.body, root, neck, 1.5, paint);
            // A stay from the derrick house roof holds each boom up.
            strut(
                &mut b.body,
                Vec3::new(tip.x.signum() * 4., DECK_TOP + 4.5, -2.),
                neck.lerp(root, 0.3),
                0.18,
                scorched(IRON, k),
            );
        } else {
            tower(
                &mut b.body,
                root,
                3.6,
                1.4,
                neck.y - root.y,
                neck - root - Vec3::Y * (neck.y - root.y),
                paint,
            );
        }
        drum(
            &mut b.body,
            neck - Vec3::Y * 0.4,
            tip,
            0.85,
            scorched(IRON, k),
        );
        drum(&mut b.body, tip - Vec3::Y * 0.3, tip, 1.1, SOOT);
        flames(&mut b.glow, tip, 1.8);
        lamp(&mut b.glow, neck.lerp(root, 0.5) + Vec3::Y * 1.2, 0.8, LAMP);
    }
}

/// Oil tanks on her platform: two spheres aft on stilts and two upright drums forward,
/// banded in hazard paint. One burns once she is battered.
fn tanks(b: &mut Build, stage: u8) {
    let k = burnt(stage);
    for s in [-1., 1.] {
        let c = Vec3::new(s * 6.8, DECK_TOP + 4.4, 8.4);
        for (x, z) in [(-1.8, -1.8), (1.8, -1.8), (1.8, 1.8), (-1.8, 1.8)] {
            strut(
                &mut b.body,
                Vec3::new(c.x + x, DECK_TOP, c.z + z),
                c + Vec3::new(x * 0.6, 0., z * 0.6),
                0.3,
                scorched(IRON, k),
            );
        }
        let holed = stage >= 1 && s > 0.;
        if stage >= 2 && s > 0. {
            ball(&mut b.body, c - Vec3::Y * 1.4, 2.4, SOOT);
            flames(&mut b.glow, c, 4.5);
        } else {
            ball(&mut b.body, c, 3.4, scorched(PALE, k));
            ball_band(&mut b.body, c, 3.4, scorched(RUST, k));
        }
        if holed && stage == 1 {
            flames(&mut b.glow, c + Vec3::new(0., 2.6, 0.), 2.6);
        }
        let d = Vec3::new(s * 7.2, DECK_TOP, -8.6);
        drum(&mut b.body, d, d + Vec3::Y * 6.5, 2.4, scorched(RUST, k));
        drum(
            &mut b.body,
            d + Vec3::Y * 5.,
            d + Vec3::Y * 5.8,
            2.5,
            scorched(HAZARD, k),
        );
        tube(
            &mut b.body,
            d + Vec3::Y * 6.5,
            d + Vec3::Y * 7.4,
            2.4,
            0.6,
            scorched(IRON, k),
        );
    }
}

/// Three striped smokestacks on her furnace deck, black with rust and crimson bands;
/// stubs with fire in them once she is wrecked.
fn stacks(b: &mut Build, stage: u8) {
    let k = burnt(stage);
    let feet = [
        Vec3::new(-6.6, DECK_TOP, -2.),
        Vec3::new(6.6, DECK_TOP, -2.),
        Vec3::new(-4.4, DECK_TOP, -11.),
    ];
    for (i, &foot) in feet.iter().enumerate() {
        let h = [13., 11., 9.][i];
        if stage >= 2 && i != 1 {
            drum(&mut b.body, foot, foot + Vec3::Y * 3., 1.2, SOOT);
            flames(&mut b.glow, foot + Vec3::Y * 3., 2.4);
            continue;
        }
        stack(
            &mut b.body,
            foot,
            h,
            1.1,
            scorched(BLACK, k),
            scorched(CRIMSON, k),
        );
        drum(
            &mut b.body,
            foot + Vec3::Y * (h * 0.5),
            foot + Vec3::Y * (h * 0.58),
            1.13,
            scorched(PALE, k),
        );
        lamp(&mut b.glow, foot + Vec3::Y * (h + 0.4), 0.7, LAMP);
    }
}

/// Two yellow dockside cranes on the platform's fore corners. One is gone once she is
/// battered, both once she is wrecked.
fn cranes(b: &mut Build, stage: u8) {
    let k = burnt(stage);
    if stage < 2 {
        crane(
            &mut b.body,
            Vec3::new(-8.6, DECK_TOP, -10.8),
            Vec3::new(-1., 0., -0.3),
            8.,
            9.,
            scorched(HAZARD, k),
        );
    }
    if stage < 1 {
        crane(
            &mut b.body,
            Vec3::new(9., DECK_TOP, 10.8),
            Vec3::new(1., 0., 0.4),
            7.,
            8.,
            scorched(HAZARD, k),
        );
    }
}

// ---------------------------------------------------------------------------------
// Bow spouts and stern works.

/// The oil main: a fat pipe from the platform's fore face over her bow turret to a
/// gantry at her stem, then down to two nozzles near the waterline.
fn bow_spouts(b: &mut Build, stage: u8) {
    let k = burnt(stage);
    let pipe = scorched(OILY, k);
    let gy = 11.;
    let gz = -37.;
    let start = Vec3::new(0., 13., -DECK_Z);
    let over = Vec3::new(0., gy, gz);
    drum(&mut b.body, start + Vec3::Z * 0.5, over, 0.8, pipe);
    // The gantry at her stem.
    for s in [-1., 1.] {
        strut(
            &mut b.body,
            Vec3::new(s * 1.9, FRAME.deck - 0.3, gz),
            Vec3::new(s * 1.6, gy + 0.6, gz),
            0.6,
            scorched(BLACK, k),
        );
    }
    strut(
        &mut b.body,
        Vec3::new(-2.3, gy + 0.4, gz),
        Vec3::new(2.3, gy + 0.4, gz),
        0.8,
        scorched(HAZARD, k),
    );
    lamp(&mut b.glow, Vec3::new(0., gy + 1.4, gz), 1., LAMP);
    let manifold = Vec3::new(0., 3.6, gz - 1.6);
    drum(&mut b.body, over, manifold, 0.7, pipe);
    for &spout in SPOUTS {
        let s = spout.x.signum();
        let elbow = Vec3::new(s * 1.6, 2.2, spout.z + 2.2);
        drum(&mut b.body, manifold, elbow, 0.55, pipe);
        drum(&mut b.body, elbow, spout, 0.55, pipe);
        // A flared nozzle, rust round a glowing throat of hot oil.
        let ahead = (spout - elbow).normalize();
        drum(
            &mut b.body,
            spout - ahead * 0.2,
            spout + ahead * 0.5,
            0.85,
            scorched(RUST, k),
        );
        let throat = spout + ahead * 0.52;
        disc(&mut b.glow, throat, ahead, 0.55, FURNACE);
    }
    // Hazard chevrons on her stem.
    let (y0, y1) = (1.6, FRAME.deck - 0.2);
    for s in [-1., 1.] {
        let z0 = -42.;
        let z1 = -36.;
        let quad = [
            Vec3::new(s * (side_x(z0) + 0.25), y0, z0),
            Vec3::new(s * (side_x(z1) + 0.25), y0, z1),
            Vec3::new(s * (side_x(z1) + 0.25), y1, z1),
            Vec3::new(s * (side_x(z0) + 0.25), y1, z0),
        ];
        let out = Vec3::new(s * 3., 0., -1.);
        stripes(
            &mut b.body,
            quad,
            out,
            5,
            0.7,
            scorched(HAZARD, k),
            HAZARD_DARK,
        );
    }
}

/// A boiler house on her stern quarter, aft of her stern turret, with a squat stack.
fn stern_works(b: &mut Build, stage: u8) {
    let k = burnt(stage);
    let d = FRAME.deck;
    house(
        b,
        Vec3::new(-4.2, d, 33.4),
        Vec3::new(4.2, d + 4.6, 37.4),
        scorched(BLACK, k),
        scorched(RUST_DARK, k),
        2,
        [0.2, 0.5, 0.8][usize::from(stage.min(2))],
    );
    if stage < 2 {
        stack(
            &mut b.body,
            Vec3::new(2., d + 4.6, 35.4),
            5.,
            0.9,
            scorched(BLACK, k),
            scorched(CRIMSON, k),
        );
    } else {
        flames(&mut b.glow, Vec3::new(1., d + 4.6, 35.4), 3.);
    }
    lamp(&mut b.glow, Vec3::new(-3., d + 5.1, 37.), 0.8, LAMP);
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

/// A low-poly sphere: eight slices, six stacks.
fn ball(m: &mut Facets, c: Vec3, r: f32, color: Color) {
    let (slices, stacks) = (8, 6);
    let at = |i: usize, j: usize| {
        let a = i as f32 * TAU / slices as f32;
        let p = j as f32 * std::f32::consts::PI / stacks as f32;
        c + Vec3::new(a.cos() * p.sin(), p.cos(), a.sin() * p.sin()) * r
    };
    for j in 0..stacks {
        for i in 0..slices {
            let quad = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
            let mid = (quad[0] + quad[1] + quad[2] + quad[3]) / 4.;
            if j == 0 {
                face(m, &[quad[0], quad[2], quad[3]], mid - c, color);
            } else if j == stacks - 1 {
                face(m, &[quad[0], quad[1], quad[2]], mid - c, color);
            } else {
                face(m, &[quad[0], quad[1], quad[2]], mid - c, color);
                face(m, &[quad[0], quad[2], quad[3]], mid - c, color);
            }
        }
    }
}

/// A band round a sphere's equator, a hair proud of it.
fn ball_band(m: &mut Facets, c: Vec3, r: f32, color: Color) {
    m.tube(
        c - Vec3::Y * 0.5,
        c + Vec3::Y * 0.5,
        r * 1.02,
        r * 1.02,
        color,
    );
}

/// A flat round disc at `at` facing `out`.
fn disc(m: &mut Facets, at: Vec3, out: Vec3, r: f32, color: Color) {
    let u = out.any_orthonormal_vector();
    let v = out.cross(u);
    let ring: Vec<Vec3> = (0..10)
        .map(|i| {
            let a = i as f32 * TAU / 10.;
            at + (u * a.cos() + v * a.sin()) * r
        })
        .collect();
    face(m, &ring, out, color);
}

/// A glowing patch of burning wreckage lying on a roof at `at`.
fn fire_patch(glow: &mut Facets, at: Vec3, r: f32) {
    let ring: Vec<Vec3> = (0..7)
        .map(|i| {
            let a = i as f32 * TAU / 7.;
            let rr = r * (0.6 + 0.4 * hash(i as u32 + (at.x * 10.) as i32 as u32));
            at + Vec3::new(a.cos() * rr, 0.06, a.sin() * rr)
        })
        .collect();
    face(glow, &ring, Vec3::Y, FURNACE);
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
