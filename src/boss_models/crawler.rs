//! The Glacier Crawler: a tracked crawler-city that grinds through pack ice. Three
//! huge rust-brown tread units run down each side at the waterline under a slab-sided
//! hull; a toothed crusher drum leads her; a stacked industrial city of blocks,
//! furnaces, smokestacks and cranes rides on top.
use super::kit::*;

pub const FRAME: &Frame = &REGENT;

const D: f32 = REGENT.deck;

/// Her tread units: half-beam of their centre, their width, the loop's bottom and top,
/// and their fore and aft ends.
const TREAD_X: f32 = 19.9;
const TREAD_Y: f32 = (TREAD_LOW + TREAD_HIGH) / 2.;
const TREAD_W: f32 = 5.2;
const TREAD_LOW: f32 = -3.0;
const TREAD_HIGH: f32 = 5.6;
const TREAD_SPANS: [(f32, f32); 3] = [(-70., -28.), (-21., 21.), (28., 70.)];

/// The crusher drum's axis: its centre and radius.
const DRUM: Vec3 = Vec3::new(0., 2.0, -84.8);
const DRUM_R: f32 = 4.2;

/// The tip of her crusher: the leading teeth of the drum at the waterline.
pub const BOW: Vec3 = Vec3::new(0., 2.0, -91.4);

/// The centres of her six tread units, three down each side, for spray and ice chips.
pub const TRACKS: &[Vec3] = &[
    Vec3::new(-TREAD_X, TREAD_Y, -49.),
    Vec3::new(TREAD_X, TREAD_Y, -49.),
    Vec3::new(-TREAD_X, TREAD_Y, 0.),
    Vec3::new(TREAD_X, TREAD_Y, 0.),
    Vec3::new(-TREAD_X, TREAD_Y, 49.),
    Vec3::new(TREAD_X, TREAD_Y, 49.),
];

const TREAD: Color = Color::srgb_u8(132, 72, 40);
const TREAD_DARK: Color = Color::srgb_u8(92, 50, 30);

pub fn build(b: &mut Build, stage: u8) {
    let burn = burnt(stage);
    hull_body(b, burn);
    for (k, &centre) in TRACKS.iter().enumerate() {
        tread_unit(b, centre, k as u32, stage);
    }
    crusher(b, burn);
    stern_works(b, burn);
    lower_city(b, stage);
    match stage {
        0 | 1 => upper_city(b, stage),
        _ => upper_wreck(b),
    }
    stacks(b, stage);
    cranes(b, stage);
}

// ---------------------------------------------------------------------------------
// Hull.

/// The slab-sided hull the treads hang on, with hazard-striped deck edges.
fn hull_body(b: &mut Build, burn: f32) {
    let paint = HullPaint {
        bottom: ANTIFOUL,
        boot: BOOT,
        sides: scorched(HULL, burn * 0.6),
        deck: scorched(DECK, burn * 0.7),
    };
    let plan = [
        (14., -80.),
        (17.3, -74.),
        (17.3, 72.),
        (14., 77.5),
        (-14., 77.5),
        (-17.3, 72.),
        (-17.3, -74.),
        (-14., -80.),
    ];
    hull(&mut b.body, &plan, 3.5, D, 1.0, &paint);
    // Hazard bands on the hull's square bow and stern faces.
    let (y0, y1) = (D - 2.2, D - 0.2);
    stripes(
        &mut b.body,
        [
            Vec3::new(-14., y0, -80.),
            Vec3::new(14., y0, -80.),
            Vec3::new(14., y1, -80.),
            Vec3::new(-14., y1, -80.),
        ],
        -Vec3::Z,
        22,
        0.5,
        HAZARD,
        HAZARD_DARK,
    );
    stripes(
        &mut b.body,
        [
            Vec3::new(14., y0, 77.5),
            Vec3::new(-14., y0, 77.5),
            Vec3::new(-14., y1, 77.5),
            Vec3::new(14., y1, 77.5),
        ],
        Vec3::Z,
        22,
        0.5,
        HAZARD,
        HAZARD_DARK,
    );
}

// ---------------------------------------------------------------------------------
// Treads.

/// The point and outward normal `t` metres round a stadium loop of half-straight `a`
/// and end radius `r`, in its own (z, y) plane, starting at the top run's fore end and
/// running aft along the top.
fn stadium(t: f32, a: f32, r: f32) -> ((f32, f32), (f32, f32)) {
    let half_turn = std::f32::consts::PI * r;
    let p = 4. * a + 2. * half_turn;
    let t = t.rem_euclid(p);
    if t < 2. * a {
        ((-a + t, r), (0., 1.))
    } else if t < 2. * a + half_turn {
        let th = (t - 2. * a) / r;
        let n = (th.sin(), th.cos());
        ((a + n.0 * r, n.1 * r), n)
    } else if t < 4. * a + half_turn {
        ((a - (t - 2. * a - half_turn), -r), (0., -1.))
    } else {
        let th = (t - 4. * a - half_turn) / r;
        let n = (-th.sin(), -th.cos());
        ((-a + n.0 * r, n.1 * r), n)
    }
}

/// A tread unit round `centre`: a loop of rusted track shoes over a side frame with
/// sprockets and road wheels, and a hazard-striped mud guard at each end.
fn tread_unit(b: &mut Build, centre: Vec3, k: u32, stage: u8) {
    let s = centre.x.signum();
    let span = TREAD_SPANS[k as usize / 2];
    let r = (TREAD_HIGH - TREAD_LOW) / 2.;
    let a = (span.1 - span.0) / 2. - r;
    let (x_in, x_out) = (centre.x - s * TREAD_W / 2., centre.x + s * TREAD_W / 2.);
    let at = |zy: (f32, f32), x: f32| Vec3::new(x, centre.y + zy.1, centre.z + zy.0);
    // The side frame filling the loop.
    let mut frame = Vec::new();
    for i in 0..20 {
        let t = i as f32 / 20. * (4. * a + 2. * std::f32::consts::PI * r);
        let (p, n) = stadium(t, a, r);
        let q = (p.0 - n.0 * 0.6, p.1 - n.1 * 0.6);
        frame.push(at(q, x_in));
        frame.push(at(q, x_out - s * 0.05));
    }
    convex(&mut b.body, &frame, |_| scorched(IRON, burnt(stage)));
    shoes(b, centre, a, r, (x_in, x_out), k, stage);
    wheels(b, centre, a, r, x_out, stage);
}

/// The track shoes round one loop, alternating rust tones; a few are shot away once
/// she is battered.
fn shoes(
    b: &mut Build,
    centre: Vec3,
    a: f32,
    r: f32,
    (x_in, x_out): (f32, f32),
    k: u32,
    stage: u8,
) {
    let perimeter = 4. * a + 2. * std::f32::consts::PI * r;
    let n = (perimeter / 1.7).round() as usize;
    let step = perimeter / n as f32;
    let at = |zy: (f32, f32), x: f32| Vec3::new(x, centre.y + zy.1, centre.z + zy.0);
    let burn = burnt(stage) * 0.6;
    for i in 0..n {
        let seed = k * 1000 + i as u32;
        if stage >= 1 && hash(seed) < 0.05 * stage as f32 {
            continue;
        }
        let (t0, t1) = (i as f32 * step, (i as f32 + 0.97) * step);
        let mut pts = Vec::new();
        for t in [t0, t1] {
            let (p, nn) = stadium(t, a, r);
            let inner = (p.0 - nn.0 * 0.7, p.1 - nn.1 * 0.7);
            let outer = (p.0 + nn.0 * 0.15, p.1 + nn.1 * 0.15);
            for x in [x_in, x_out] {
                pts.push(at(inner, x));
                pts.push(at(outer, x));
            }
        }
        let paint = scorched(if i % 2 == 0 { TREAD } else { TREAD_DARK }, burn);
        convex(&mut b.body, &pts, |_| paint);
    }
}

/// Drive sprockets at each end of a loop and road wheels between, on its outer face.
fn wheels(b: &mut Build, centre: Vec3, a: f32, r: f32, x_out: f32, stage: u8) {
    let s = centre.x.signum();
    let iron = scorched(PLATE, burnt(stage));
    let hub = scorched(RUST_DARK, burnt(stage));
    let x0 = x_out - s * 0.1;
    for end in [-a, a] {
        let c = Vec3::new(x0, centre.y, centre.z + end);
        wheel(&mut b.body, c, s * 0.7, r - 1.0, iron);
        wheel(&mut b.body, c + Vec3::X * s * 0.7, s * 0.4, 1.4, hub);
    }
    let count = 5;
    for i in 0..count {
        let z = centre.z - a + 2. * a * (i as f32 + 0.5) / count as f32;
        let c = Vec3::new(x0, centre.y - r + 2.0, z);
        wheel(&mut b.body, c, s * 0.5, 1.6, iron);
        wheel(&mut b.body, c + Vec3::X * s * 0.5, s * 0.3, 0.7, hub);
    }
    // Return rollers along the top run.
    for i in 0..3 {
        let z = centre.z - a * 0.6 + a * 0.6 * i as f32;
        wheel(
            &mut b.body,
            Vec3::new(x0, centre.y + r - 1.6, z),
            s * 0.4,
            0.8,
            hub,
        );
    }
}

/// A flat octagonal wheel on the side of a tread, its face `depth` out along x from
/// `c` (negative for port), `r` round.
fn wheel(m: &mut Facets, c: Vec3, depth: f32, r: f32, color: Color) {
    let mut pts = Vec::new();
    for i in 0..8 {
        let a = (i as f32 + 0.5) * std::f32::consts::TAU / 8.;
        let off = Vec3::new(0., a.sin() * r, a.cos() * r);
        pts.push(c + off);
        pts.push(c + off + Vec3::X * depth);
    }
    convex(m, &pts, |_| color);
}

// ---------------------------------------------------------------------------------
// Crusher.

/// The crusher: a great toothed drum across her bow, held out on two arms under a
/// short armoured brow.
fn crusher(b: &mut Build, burn: f32) {
    let plate = scorched(PLATE, burn * 0.7);
    let (l, rgt) = (DRUM - Vec3::X * 13., DRUM + Vec3::X * 13.);
    drum(&mut b.body, l, rgt, DRUM_R, scorched(RUST_DARK, burn));
    for x in [-6.5, 0., 6.5] {
        let c = DRUM + Vec3::X * x;
        drum(
            &mut b.body,
            c - Vec3::X * 0.5,
            c + Vec3::X * 0.5,
            DRUM_R + 0.25,
            scorched(HAZARD, burn),
        );
    }
    for s in [-1., 1.] {
        let end = DRUM + Vec3::X * 13.4 * s;
        drum(
            &mut b.body,
            end - Vec3::X * 0.4 * s,
            end + Vec3::X * 0.6 * s,
            DRUM_R + 0.6,
            scorched(RUST, burn),
        );
        drum(
            &mut b.body,
            end + Vec3::X * 0.6 * s,
            end + Vec3::X * 1.4 * s,
            1.6,
            scorched(IRON, burn),
        );
        // The arm from the hull to the drum's axle.
        let arm = [
            Vec3::new(13.2 * s, -1., -78.),
            Vec3::new(13.2 * s, D, -78.),
            Vec3::new(15.6 * s, -1., -78.),
            Vec3::new(15.6 * s, D, -78.),
            Vec3::new(14.0 * s, DRUM.y - 1.4, DRUM.z),
            Vec3::new(14.0 * s, DRUM.y + 1.4, DRUM.z),
            Vec3::new(15.6 * s, DRUM.y - 1.4, DRUM.z),
            Vec3::new(15.6 * s, DRUM.y + 1.4, DRUM.z),
        ];
        convex(&mut b.body, &arm, |_| plate);
    }
    drum_teeth(b, burn);
    brow(b, burn);
}

/// Staggered rows of pale steel teeth round the crusher drum.
fn drum_teeth(b: &mut Build, burn: f32) {
    let steel = scorched(PALE, burn * 0.5);
    for row in 0..8 {
        let x = -11.4 + row as f32 * 3.25;
        for k in 0..9 {
            let a = (k as f32 + if row % 2 == 0 { 0. } else { 0.5 }) * std::f32::consts::TAU / 9.;
            let n = Vec3::new(0., a.sin(), -a.cos());
            let base = DRUM + Vec3::X * x + n * (DRUM_R - 0.1);
            // Teeth rake back against the drum's spin.
            let tip = base + n * 2.4 + Vec3::new(0., n.z, -n.y) * -0.5;
            spike(&mut b.body, base, tip, 0.75, steel);
        }
    }
}

/// A short armoured brow between the deck and the drum, striped, with lamps.
fn brow(b: &mut Build, burn: f32) {
    let plate = scorched(HULL, burn * 0.6);
    let mut pts = Vec::new();
    for s in [-1., 1.] {
        pts.extend([
            Vec3::new(15.6 * s, D - 1.5, -79.),
            Vec3::new(15.6 * s, D + 1.2, -79.),
            Vec3::new(15.6 * s, D + 0.6, -81.6),
            Vec3::new(15.6 * s, D - 1.5, -80.6),
        ]);
    }
    convex(&mut b.body, &pts, |n| {
        if n.y > 0.6 {
            scorched(RUST_DARK, burn)
        } else {
            plate
        }
    });
    let out = Vec3::new(0., 0.6, -2.6).normalize();
    stripes(
        &mut b.body,
        [
            Vec3::new(-15.2, D + 0.62, -81.5),
            Vec3::new(15.2, D + 0.62, -81.5),
            Vec3::new(15.2, D + 1.18, -79.1),
            Vec3::new(-15.2, D + 1.18, -79.1),
        ],
        out,
        24,
        0.5,
        HAZARD,
        HAZARD_DARK,
    );
    for s in [-1., 1.] {
        lamp(&mut b.glow, Vec3::new(15.6 * s, D + 1.8, -80.), 1.2, LAMP);
        disc(
            &mut b.glow,
            Vec3::new(9. * s, D - 0.2, -81.25),
            Vec3::new(0., -0.1, -1.),
            0.8,
            8,
            SEARCH,
        );
    }
}

// ---------------------------------------------------------------------------------
// Stern.

/// Low engine works on her stern, below the stern gun's barrels: exhaust grates
/// glowing from the engines.
fn stern_works(b: &mut Build, burn: f32) {
    let iron = scorched(IRON, burn);
    block(
        &mut b.body,
        Vec3::new(-13., D, 73.),
        Vec3::new(13., D + 1.6, 77.3),
        iron,
        scorched(RUST_DARK, burn),
    );
    for i in 0..5 {
        let x = -10. + i as f32 * 5.;
        let c = Vec3::new(x, D + 1.64, 75.1);
        b.glow.quad(
            [
                c + Vec3::new(-1.6, 0., -1.2),
                c + Vec3::new(-1.6, 0., 1.2),
                c + Vec3::new(1.6, 0., 1.2),
                c + Vec3::new(1.6, 0., -1.2),
            ],
            FURNACE,
        );
        for g in 0..3 {
            let gx = x - 1.0 + g as f32;
            strut(
                &mut b.body,
                Vec3::new(gx, D + 1.7, 73.8),
                Vec3::new(gx, D + 1.7, 76.4),
                0.18,
                iron,
            );
        }
    }
}

// ---------------------------------------------------------------------------------
// The city.

/// A city block: its x span, z span, and y span, with storeys of windows.
struct Block {
    x: (f32, f32),
    z: (f32, f32),
    y: (f32, f32),
    rows: usize,
}

const fn blk(x0: f32, x1: f32, z0: f32, z1: f32, y0: f32, y1: f32, rows: usize) -> Block {
    Block {
        x: (x0, x1),
        z: (z0, z1),
        y: (y0, y1),
        rows,
    }
}

/// The deck-level blocks: the spine between the gun pairs, cross blocks in the gaps
/// between them, and the great factory amidships.
const LOWER: [Block; 9] = [
    blk(-6., 6., -57., -46., D, 13., 2),
    blk(-5., 5., -46., -34., D, 17., 3),
    blk(-14.4, 14.4, -33., -28., D, 12., 2),
    blk(-6., 6., -28., -18.6, D, 15., 3),
    blk(-14.4, 14.4, -18., -8., D, 13., 2),
    blk(-6., 6., -7.4, 1.4, D, 16., 3),
    blk(-6., 6., 30.6, 46., D, 15., 3),
    blk(-5., 5., 46., 58., D, 13., 2),
    blk(-4., 4., 58., 62.5, D, 10., 1),
];

/// The factory hall amidships, filling the long gap between the gun pairs.
const FACTORY: Block = blk(-14.4, 14.4, 2.2, 30., D, 19., 4);

/// Terraces above the guns, and the towers on them.
const UPPER: [Block; 4] = [
    blk(-9., 9., -44., -30., 17., 23., 2),
    blk(-10., 10., -26., -6., 16., 24., 2),
    blk(-12., 12., 0., 32., 19., 27., 2),
    blk(-8., 8., 34., 50., 15., 22., 2),
];
const TOWERS: [Block; 4] = [
    blk(-6., 6., -40., -32., 23., 29., 2),
    blk(-6., 6., -22., -10., 24., 32., 3),
    blk(-5., 5., 4., 14., 27., 41., 4),
    blk(-5., 5., 38., 46., 22., 28., 2),
];

fn put(b: &mut Build, k: &Block, wall: Color, roof: Color, dark: f32) {
    house(
        b,
        Vec3::new(k.x.0, k.y.0, k.z.0),
        Vec3::new(k.x.1, k.y.1, k.z.1),
        wall,
        roof,
        k.rows,
        dark,
    );
}

/// The deck-level city and the factory, which stand at every stage, though they burn.
fn lower_city(b: &mut Build, stage: u8) {
    let burn = burnt(stage);
    let dark = [0.3, 0.55, 0.75][usize::from(stage.min(2))];
    for (i, k) in LOWER.iter().enumerate() {
        let wall = scorched(if i % 3 == 1 { RUST_DARK } else { HULL }, burn);
        put(b, k, wall, scorched(IRON, burn), dark);
    }
    put(
        b,
        &FACTORY,
        scorched(PLATE, burn),
        scorched(RUST_DARK, burn),
        dark,
    );
    furnaces(b, stage);
    terrace_rails(b, &LOWER, stage);
}

/// Furnace doors glowing in the factory's fore and aft walls and its flanks.
fn furnaces(b: &mut Build, stage: u8) {
    let f = &FACTORY;
    for s in [-1., 1.] {
        let x = 10. * s;
        let c = Vec3::new(x, D, f.z.0 - 0.06);
        b.glow.quad(
            [
                c + Vec3::new(-2.2, 0., 0.),
                c + Vec3::new(-2.2, 6., 0.),
                c + Vec3::new(2.2, 6., 0.),
                c + Vec3::new(2.2, 0., 0.),
            ],
            FURNACE,
        );
        let side = Vec3::new(f.x.1 * s + 0.06 * s, D, 0.);
        for z in [9., 18.] {
            let p = side + Vec3::Z * z;
            let quad = [
                p,
                p + Vec3::Z * 4.,
                p + Vec3::new(0., 4.5, 4.),
                p + Vec3::Y * 4.5,
            ];
            if s > 0. {
                b.glow.quad([quad[1], quad[0], quad[3], quad[2]], FURNACE);
            } else {
                b.glow.quad(quad, FURNACE);
            }
        }
        // Hazard band over the doors.
        let y = D + 6.2;
        stripes(
            &mut b.body,
            [
                Vec3::new(x - 2.4, y, f.z.0),
                Vec3::new(x + 2.4, y, f.z.0),
                Vec3::new(x + 2.4, y + 1., f.z.0),
                Vec3::new(x - 2.4, y + 1., f.z.0),
            ],
            -Vec3::Z,
            6,
            0.5,
            HAZARD,
            HAZARD_DARK,
        );
    }
    if stage >= 1 {
        flame(&mut b.glow, Vec3::new(-12., f.y.1, 6.), 5., 41);
    }
}

/// Yellow railings round the roofs of `blocks`.
fn terrace_rails(b: &mut Build, blocks: &[Block], stage: u8) {
    if stage >= 2 {
        return;
    }
    for k in blocks.iter().filter(|k| k.x.1 - k.x.0 > 20.) {
        let y = k.y.1;
        let pts = [
            Vec3::new(k.x.0, y, k.z.0),
            Vec3::new(k.x.1, y, k.z.0),
            Vec3::new(k.x.1, y, k.z.1),
            Vec3::new(k.x.0, y, k.z.1),
            Vec3::new(k.x.0, y, k.z.0),
        ];
        rail(&mut b.body, &pts, 1.1, HAZARD);
    }
}

/// The terraces and towers above the guns, with the gantries between them.
fn upper_city(b: &mut Build, stage: u8) {
    let burn = burnt(stage);
    let dark = if stage == 0 { 0.3 } else { 0.6 };
    for (i, k) in UPPER.iter().enumerate() {
        let wall = scorched(if i % 2 == 0 { PLATE } else { HULL }, burn);
        put(b, k, wall, scorched(IRON, burn), dark);
        props(b, k, burn);
    }
    for (i, k) in TOWERS.iter().enumerate() {
        if stage == 1 && i == 1 {
            let foot = Vec3::new(0., k.y.0, (k.z.0 + k.z.1) / 2.);
            stump(
                &mut b.body,
                foot,
                Vec3::new(k.x.1 - k.x.0, 5., k.z.1 - k.z.0),
                71,
                scorched(HULL, burn),
            );
            flame(&mut b.glow, foot + Vec3::Y * 3., 6., 72);
            continue;
        }
        put(b, k, scorched(HULL, burn), scorched(RUST_DARK, burn), dark);
    }
    rail(
        &mut b.body,
        &[
            Vec3::new(-12., 27., 0.),
            Vec3::new(12., 27., 0.),
            Vec3::new(12., 27., 32.),
            Vec3::new(-12., 27., 32.),
            Vec3::new(-12., 27., 0.),
        ],
        1.1,
        HAZARD,
    );
    gantries(b, burn);
    citadel_mast(b, stage);
}

/// Struts propping a terrace's overhang off the block below.
fn props(b: &mut Build, k: &Block, burn: f32) {
    let rust = scorched(RUST, burn);
    for s in [-1., 1.] {
        let x = if s < 0. { k.x.0 } else { k.x.1 };
        if x.abs() <= 6.5 {
            continue;
        }
        for z in [k.z.0 + 1.5, k.z.1 - 1.5] {
            strut(
                &mut b.body,
                Vec3::new(5.6 * s, k.y.0 - 4., z),
                Vec3::new((x.abs() - 0.6) * s, k.y.0, z),
                0.6,
                rust,
            );
        }
    }
}

/// Lattice gantries spanning between the towers.
fn gantries(b: &mut Build, burn: f32) {
    let rust = scorched(RUST, burn);
    lattice(
        &mut b.body,
        Vec3::new(0., 29., -10.),
        Vec3::new(0., 29., 4.),
        1.8,
        rust,
    );
    lattice(
        &mut b.body,
        Vec3::new(0., 25., 32.),
        Vec3::new(0., 25., 38.),
        1.8,
        rust,
    );
    lattice(
        &mut b.body,
        Vec3::new(0., 26., -32.),
        Vec3::new(0., 26., -22.),
        1.6,
        rust,
    );
}

/// A lattice mast on the citadel tower with red lamps up it.
fn citadel_mast(b: &mut Build, stage: u8) {
    let foot = Vec3::new(0., 41., 9.);
    let top = if stage == 0 {
        foot + Vec3::Y * 14.
    } else {
        foot + Vec3::new(3., 9., 2.)
    };
    lattice(&mut b.body, foot, top, 1.4, scorched(IRON, burnt(stage)));
    lamp(&mut b.glow, top + Vec3::Y * 0.8, 1.4, LAMP);
    lamp(&mut b.glow, foot.lerp(top, 0.55) + Vec3::X * 0.9, 0.9, LAMP);
    for s in [-1., 1.] {
        lamp(&mut b.glow, Vec3::new(5. * s, 41.6, 4.), 1.0, LAMP);
    }
}

/// The wrecked upper city: terraces broken to burning stumps, towers gone.
fn upper_wreck(b: &mut Build) {
    let burn = burnt(2);
    for (i, k) in UPPER.iter().enumerate() {
        let foot = Vec3::new((k.x.0 + k.x.1) / 2., k.y.0, (k.z.0 + k.z.1) / 2.);
        let size = Vec3::new(k.x.1 - k.x.0, (k.y.1 - k.y.0) * 0.9, k.z.1 - k.z.0);
        stump(
            &mut b.body,
            foot,
            size,
            200 + i as u32 * 13,
            scorched(PLATE, burn),
        );
        for f in 0..2 {
            let off = Vec3::new(
                (hash(i as u32 * 7 + f) - 0.5) * size.x * 0.6,
                size.y * 0.5,
                (hash(i as u32 * 9 + f) - 0.5) * size.z * 0.6,
            );
            flame(
                &mut b.glow,
                foot + off,
                6. + 3. * hash(i as u32 + f * 5),
                300 + i as u32 * 3 + f,
            );
        }
    }
    let k = &TOWERS[2];
    stump(
        &mut b.body,
        Vec3::new(0., 27., 9.),
        Vec3::new(k.x.1 - k.x.0, 6., k.z.1 - k.z.0),
        444,
        scorched(HULL, burn),
    );
    flame(&mut b.glow, Vec3::new(0., 31., 9.), 8., 445);
}

/// Smokestacks rising from the factory roof, furnace-lit at the mouth; broken to
/// burning stumps as she is wrecked.
fn stacks(b: &mut Build, stage: u8) {
    let burn = burnt(stage);
    let spots = [(-7., 18.), (7., 18.), (-7., 27.), (7., 27.)];
    for (i, &(x, z)) in spots.iter().enumerate() {
        let foot = Vec3::new(x, 27., z);
        let h = match (stage, i) {
            (0, _) => 22.,
            (1, 1) => 9.,
            (1, _) => 22.,
            _ => 3. + 3. * hash(i as u32 + 90),
        };
        let paint = scorched(if i % 2 == 0 { RUST } else { HULL }, burn);
        stack(&mut b.body, foot, h, 2.2, paint, CRIMSON);
        let top = foot + Vec3::Y * h;
        if h < 20. {
            flame(&mut b.glow, top, 5., 500 + i as u32);
        } else {
            disc(
                &mut b.glow,
                top + Vec3::Y * 0.06,
                Vec3::Y,
                1.75,
                10,
                FURNACE,
            );
            lamp(&mut b.glow, top - Vec3::Y * 1.2 + Vec3::X * 2.3, 0.8, LAMP);
        }
    }
    // Short vents on the forward terrace.
    for (i, &(x, z)) in [(-4., -50.), (4., -50.), (0., 52.)].iter().enumerate() {
        let foot = Vec3::new(x, 13., z);
        stack(
            &mut b.body,
            foot,
            if stage == 2 { 3. } else { 7. },
            1.1,
            scorched(RUST_DARK, burn),
            HAZARD,
        );
        if stage == 2 {
            flame(&mut b.glow, foot + Vec3::Y * 3., 3., 600 + i as u32);
        }
    }
}

/// Cranes on the city's terraces; one sags when she is battered, all fall when
/// she is wrecked.
fn cranes(b: &mut Build, stage: u8) {
    let burn = burnt(stage);
    let rust = scorched(RUST, burn);
    if stage == 2 {
        // Fallen jibs across the roofs.
        lattice(
            &mut b.body,
            Vec3::new(-4., 13.2, -54.),
            Vec3::new(-16., 6.5, -42.),
            1.2,
            rust,
        );
        lattice(
            &mut b.body,
            Vec3::new(6., 19.2, 30.),
            Vec3::new(15., 6.5, 22.),
            1.2,
            rust,
        );
        return;
    }
    crane(
        &mut b.body,
        Vec3::new(-2., 13., -54.),
        -Vec3::X,
        13.,
        17.,
        rust,
    );
    if stage == 0 {
        crane(
            &mut b.body,
            Vec3::new(9., 27., 2.),
            Vec3::new(1., 0., -0.3),
            12.,
            15.,
            rust,
        );
    } else {
        lattice(
            &mut b.body,
            Vec3::new(9., 27., 2.),
            Vec3::new(9., 37., 2.),
            1.4,
            rust,
        );
        lattice(
            &mut b.body,
            Vec3::new(9., 37., 2.),
            Vec3::new(20., 27., -2.),
            1.0,
            rust,
        );
    }
    crane(
        &mut b.body,
        Vec3::new(-3., 22., 47.),
        Vec3::new(-1., 0., 0.4),
        11.,
        14.,
        rust,
    );
}

// ---------------------------------------------------------------------------------
// Pieces.

/// A convex solid round `pts`, each face painted by its outward normal. Faces wind
/// outward, and coplanar points share one fanned face.
fn convex(m: &mut Facets, pts: &[Vec3], paint: impl Fn(Vec3) -> Color) {
    let mut p: Vec<Vec3> = Vec::new();
    for &q in pts {
        if !p.iter().any(|r| r.distance(q) < 1e-3) {
            p.push(q);
        }
    }
    let n = p.len();
    if n < 4 {
        return;
    }
    let centre = p.iter().copied().sum::<Vec3>() / n as f32;
    let scale = p.iter().map(|q| q.distance(centre)).fold(0., f32::max);
    let eps = scale * 2e-4 + 1e-5;
    let mut planes: Vec<(Vec3, f32)> = Vec::new();
    for i in 0..n {
        for j in i + 1..n {
            for k in j + 1..n {
                let cross = (p[j] - p[i]).cross(p[k] - p[i]);
                if cross.length() < 1e-7 * scale * scale {
                    continue;
                }
                let mut nrm = cross.normalize();
                let mut d = nrm.dot(p[i]);
                if nrm.dot(centre) > d {
                    nrm = -nrm;
                    d = -d;
                }
                if p.iter().any(|q| nrm.dot(*q) > d + eps) {
                    continue;
                }
                if planes
                    .iter()
                    .any(|&(m2, d2)| m2.dot(nrm) > 1. - 1e-4 && (d2 - d).abs() < eps * 4.)
                {
                    continue;
                }
                planes.push((nrm, d));
                face(m, &p, nrm, d, eps * 4., paint(nrm));
            }
        }
    }
}

/// Fans the face of a convex solid lying in the plane `nrm·p = d`, wound outward.
fn face(m: &mut Facets, p: &[Vec3], nrm: Vec3, d: f32, eps: f32, color: Color) {
    let mut on: Vec<Vec3> = p
        .iter()
        .copied()
        .filter(|q| (nrm.dot(*q) - d).abs() <= eps)
        .collect();
    let fc = on.iter().copied().sum::<Vec3>() / on.len() as f32;
    let Some(far) = on.iter().copied().find(|q| q.distance(fc) > 1e-4) else {
        return;
    };
    let u = (far - fc).normalize();
    let v = nrm.cross(u);
    let angle = |q: &Vec3| (*q - fc).dot(v).atan2((*q - fc).dot(u));
    on.sort_by(|a, b| angle(a).total_cmp(&angle(b)));
    for t in 1..on.len() - 1 {
        let tri = [on[0], on[t], on[t + 1]];
        if (tri[1] - tri[0]).cross(tri[2] - tri[0]).dot(nrm) > 1e-5 {
            m.triangle(tri, color);
        }
    }
}

/// A flat polygon of `sides` round `c`, `r` across (radius), facing `normal`.
fn disc(m: &mut Facets, c: Vec3, normal: Vec3, r: f32, sides: usize, color: Color) {
    let n = normal.normalize();
    let u = n.any_orthonormal_vector();
    let v = n.cross(u);
    let at = |i: usize| {
        let (s, co) = (i as f32 * std::f32::consts::TAU / sides as f32).sin_cos();
        c + (u * co + v * s) * r
    };
    for i in 0..sides {
        m.triangle([c, at(i), at(i + 1)], color);
    }
}

/// A four-sided spike from `base` (`r` across, radius) to a point at `tip`.
fn spike(m: &mut Facets, base: Vec3, tip: Vec3, r: f32, color: Color) {
    let d = (tip - base).normalize();
    let u = d.any_orthonormal_vector() * r;
    let v = d.cross(u);
    convex(m, &[base + u, base + v, base - u, base - v, tip], |_| color);
}

/// A tongue of fire standing on `at`, about `h` tall.
fn flame(glow: &mut Facets, at: Vec3, h: f32, seed: u32) {
    let h = h * 1.4;
    for k in 0..4u32 {
        let off = Vec3::new(hash(seed * 11 + k) - 0.5, 0., hash(seed * 13 + k) - 0.5) * h * 0.5;
        let tall = h * (0.6 + 0.4 * hash(seed * 5 + k));
        let lean = Vec3::new(hash(seed + k * 3) - 0.5, 0., hash(seed + k * 7) - 0.5) * h * 0.3;
        let color = if k == 0 { FURNACE } else { WINDOW };
        spike(
            glow,
            at + off,
            at + off + Vec3::Y * tall + lean,
            h * 0.22,
            color,
        );
    }
}

/// A broken stump of upper works on `foot`: a block whose top is torn off at uneven
/// heights, `size` at most.
fn stump(m: &mut Facets, foot: Vec3, size: Vec3, seed: u32, color: Color) {
    let (hx, hz) = (size.x / 2., size.z / 2.);
    let mut pts = Vec::new();
    for (k, (x, z)) in [(-hx, -hz), (hx, -hz), (hx, hz), (-hx, hz)]
        .into_iter()
        .enumerate()
    {
        pts.push(foot + Vec3::new(x, 0., z));
        let h = size.y * (0.35 + 0.65 * hash(seed + k as u32 * 5));
        pts.push(foot + Vec3::new(x, h, z));
    }
    convex(m, &pts, |n| if n.y > 0.5 { SOOT } else { color });
}
