#![allow(dead_code)]
//! The shared kit every boss model is built from. Model space: +x starboard, +y up from
//! the waterline (y = 0), and the bow toward -z. A turret the sim mounts at
//! `(side, fore, riser)` stands at `(side, deck + riser, -fore)`.
//!
//! Faces wind counter-clockwise seen from outside: the game culls back faces.
pub(crate) use crate::scene::Facets;
pub use bevy::prelude::{Color, Vec3};

/// A boss model: `body` is lit painted metal; `glow` is unlit and carries its own
/// light (windows, furnaces, lamps, coils), so it reads in fog and at night.
#[derive(Default)]
pub struct Build {
    pub body: Facets,
    pub glow: Facets,
}

/// The sim hull a boss rides on: her footprint, deck height and where the sim mounts
/// her turrets `(side, fore, riser)` and secondaries `(side, fore)`. Hits land on this
/// footprint, so her model keeps to it, give or take overhangs.
pub struct Frame {
    pub name: &'static str,
    /// Half her beam.
    pub radius: f32,
    /// Metres from amidships to the stem (toward -z) and to the stern (toward +z).
    pub bow: f32,
    pub stern: f32,
    pub deck: f32,
    pub gun_scale: f32,
    pub turrets: &'static [(f32, f32, f32)],
    pub secondaries: &'static [(f32, f32)],
}

pub const REGENT: Frame = Frame {
    name: "Regent",
    radius: 18.5,
    bow: 89.,
    stern: 79.,
    deck: 5.8,
    gun_scale: 3.55,
    turrets: &[
        (0.0, 64.0, 1.2),
        (12.0, -35.0, 1.0),
        (-11.0, 38.0, 1.0),
        (12.5, 23.0, 2.0),
        (-12.5, 3.0, 2.0),
        (0.0, -68.0, 1.2),
        (-12.0, -35.0, 1.0),
        (11.0, 38.0, 1.0),
        (-12.5, 23.0, 2.0),
        (12.5, 3.0, 2.0),
        (-10.0, -50.0, 0.0),
        (10.0, -50.0, 0.0),
    ],
    secondaries: &[
        (-15.13, -48.52),
        (15.13, -48.52),
        (-15.44, -39.70),
        (15.44, -39.70),
        (-15.75, -30.88),
        (15.75, -30.88),
        (-16.06, -22.05),
        (16.06, -22.05),
        (-16.37, -13.23),
        (16.37, -13.23),
        (-16.68, -4.41),
        (16.68, -4.41),
        (-16.68, 4.41),
        (16.68, 4.41),
        (-16.37, 13.23),
        (16.37, 13.23),
        (-16.06, 22.05),
        (16.06, 22.05),
        (-15.75, 30.88),
        (15.75, 30.88),
        (-15.44, 39.70),
        (15.44, 39.70),
        (-15.13, 48.52),
        (15.13, 48.52),
    ],
};

pub const PARLIAMENT: Frame = Frame {
    name: "Parliament",
    radius: 10.4,
    bow: 43.,
    stern: 38.,
    deck: 4.1,
    gun_scale: 2.65,
    turrets: &[
        (0.0, 31.0, 0.0),
        (5.0, -18.0, 0.0),
        (-6.6, 7.0, 1.6),
        (5.0, 18.0, 0.0),
        (-6.6, -7.0, 1.6),
        (0.0, -29.0, 1.0),
        (-5.0, 18.0, 0.0),
        (6.6, -7.0, 1.6),
        (-5.0, -18.0, 0.0),
        (6.6, 7.0, 1.6),
    ],
    secondaries: &[
        (-8.52, -22.91),
        (8.52, -22.91),
        (-8.73, -17.82),
        (8.73, -17.82),
        (-8.94, -12.73),
        (8.94, -12.73),
        (-9.15, -7.64),
        (9.15, -7.64),
        (-9.36, -2.55),
        (9.36, -2.55),
        (-9.36, 2.55),
        (9.36, 2.55),
        (-9.15, 7.64),
        (9.15, 7.64),
        (-8.94, 12.73),
        (8.94, 12.73),
        (-8.73, 17.82),
        (8.73, 17.82),
        (-8.52, 22.91),
        (8.52, 22.91),
    ],
};

pub const COMMODORE: Frame = Frame {
    name: "Commodore",
    radius: 6.2,
    bow: 31.,
    stern: 27.,
    deck: 3.3,
    gun_scale: 2.15,
    turrets: &[
        (0.0, 20.5, 0.0),
        (0.0, 12.5, 2.8),
        (0.0, -9.0, 2.8),
        (0.0, -16.5, 0.0),
    ],
    secondaries: &[
        (-5.10, -15.83),
        (5.10, -15.83),
        (-5.25, -11.31),
        (5.25, -11.31),
        (-5.41, -6.78),
        (5.41, -6.78),
        (-5.56, -2.26),
        (5.56, -2.26),
        (-5.56, 2.26),
        (5.56, 2.26),
        (-5.41, 6.78),
        (5.41, 6.78),
        (-5.25, 11.31),
        (5.25, 11.31),
        (-5.10, 15.83),
        (5.10, 15.83),
    ],
};

/// A barge of the train rides a minelayer's hull.
pub const BARGE: Frame = Frame {
    name: "Minelayer (barge)",
    radius: 3.0,
    bow: 14.4,
    stern: 12.6,
    deck: 1.72,
    gun_scale: 0.85,
    turrets: &[(0.0, 7.0, 0.0)],
    secondaries: &[],
};

// ---------------------------------------------------------------------------------
// Palette. Dark gunmetal and rust, yellow-lit windows, hazard stripes and red lamps.

pub const HULL: Color = Color::srgb_u8(54, 58, 62);
pub const PLATE: Color = Color::srgb_u8(78, 84, 88);
pub const PLATE_LIGHT: Color = Color::srgb_u8(106, 112, 112);
pub const IRON: Color = Color::srgb_u8(38, 42, 46);
pub const RUST: Color = Color::srgb_u8(122, 68, 42);
pub const RUST_DARK: Color = Color::srgb_u8(86, 48, 32);
pub const DECK: Color = Color::srgb_u8(66, 62, 58);
pub const TIMBER: Color = Color::srgb_u8(122, 98, 70);
pub const BOOT: Color = Color::srgb_u8(28, 30, 32);
pub const ANTIFOUL: Color = Color::srgb_u8(128, 52, 40);
pub const HAZARD: Color = Color::srgb_u8(222, 172, 36);
pub const HAZARD_DARK: Color = Color::srgb_u8(30, 30, 32);
pub const BRASS: Color = Color::srgb_u8(176, 136, 62);
pub const CRIMSON: Color = Color::srgb_u8(150, 34, 30);
pub const PALE: Color = Color::srgb_u8(190, 196, 180);
pub const SOOT: Color = Color::srgb_u8(24, 22, 21);
pub const ICE: Color = Color::srgb_u8(196, 226, 236);
pub const COPPER: Color = Color::srgb_u8(150, 92, 58);

// Glow colours: these go in `Build::glow`.
pub const WINDOW: Color = Color::srgb_u8(255, 198, 96);
pub const FURNACE: Color = Color::srgb_u8(255, 118, 28);
pub const LAMP: Color = Color::srgb_u8(255, 52, 36);
pub const ARC: Color = Color::srgb_u8(130, 182, 255);
pub const FROST: Color = Color::srgb_u8(150, 236, 255);
pub const SEARCH: Color = Color::srgb_u8(255, 244, 200);
pub const VENOM: Color = Color::srgb_u8(120, 255, 170);

/// How burnt her paint is at `stage`: 0 sound, 1 battered, 2 wrecked.
pub fn burnt(stage: u8) -> f32 {
    [0., 0.45, 0.8][usize::from(stage.min(2))]
}

/// `paint` blackened by fire, `burnt` of the way to soot.
pub fn scorched(paint: Color, burnt: f32) -> Color {
    let (a, b) = (paint.to_srgba(), SOOT.to_srgba());
    let k = burnt.clamp(0., 1.);
    Color::srgb(
        a.red + (b.red - a.red) * k,
        a.green + (b.green - a.green) * k,
        a.blue + (b.blue - a.blue) * k,
    )
}

/// A cheap repeatable 0..1 hash for scattering details (windows lit or dark, rust).
pub fn hash(i: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x & 0xFFFF) as f32 / 65535.
}

// ---------------------------------------------------------------------------------
// Hulls.

/// The sim's hull plan, `(x, z)` in model space, bow first, round to starboard aft
/// and back up the port side: the class outline scaled to `frame`.
pub fn outline(frame: &Frame) -> Vec<(f32, f32)> {
    const PLAN: [(f32, f32); 11] = [
        (0., -16.),
        (1.65, -11.7),
        (2.7, -5.),
        (2.75, 6.),
        (2.1, 12.7),
        (1.4, 14.1),
        (-1.4, 14.1),
        (-2.1, 12.7),
        (-2.75, 6.),
        (-2.7, -5.),
        (-1.65, -11.7),
    ];
    let (sx, sz) = (frame.radius / 2.75, frame.bow / 16.);
    PLAN.iter().map(|&(x, z)| (x * sx, z * sz)).collect()
}

/// Paint for a hull's bands, waterline up.
pub struct HullPaint {
    pub bottom: Color,
    pub boot: Color,
    pub sides: Color,
    pub deck: Color,
}
pub const HULL_PAINT: HullPaint = HullPaint {
    bottom: ANTIFOUL,
    boot: BOOT,
    sides: HULL,
    deck: DECK,
};

/// A hull walled up from `plan` (a convex-ish loop of `(x, z)` points, either winding)
/// from `draft` below the waterline to `deck` above it. Her sides flare out by `flare`
/// (1 = straight) at the deck and tuck in to 0.8 at the keel. The deck and the bottom
/// are fanned from the plan's centroid, so a strongly concave plan wants splitting
/// into pieces.
pub fn hull(
    m: &mut Facets,
    plan: &[(f32, f32)],
    draft: f32,
    deck: f32,
    flare: f32,
    paint: &HullPaint,
) {
    let n = plan.len();
    let centre = plan.iter().fold((0., 0.), |c, p| (c.0 + p.0, c.1 + p.1));
    let centre = (centre.0 / n as f32, centre.1 / n as f32);
    // Wind the plan counter-clockwise seen from above (+y), so walls face out.
    let area: f32 = (0..n)
        .map(|i| {
            let (a, b) = (plan[i], plan[(i + 1) % n]);
            a.0 * b.1 - b.0 * a.1
        })
        .sum();
    let plan: Vec<(f32, f32)> = if area > 0. {
        plan.iter().rev().copied().collect()
    } else {
        plan.to_vec()
    };
    let at = |p: (f32, f32), y: f32, s: f32| {
        Vec3::new(
            centre.0 + (p.0 - centre.0) * s,
            y,
            centre.1 + (p.1 - centre.1) * s,
        )
    };
    let boot = (0.22 * deck).min(1.2);
    let rows = [
        (-draft, 0.8, paint.bottom),
        (0., 1., paint.boot),
        (boot, 1. + (flare - 1.) * boot / deck, paint.sides),
        (deck, flare, paint.sides),
    ];
    for i in 0..n {
        let (a, b) = (plan[i], plan[(i + 1) % n]);
        for r in 0..3 {
            let (y0, s0, c) = rows[r];
            let (y1, s1, _) = rows[r + 1];
            m.quad(
                [at(a, y0, s0), at(b, y0, s0), at(b, y1, s1), at(a, y1, s1)],
                c,
            );
        }
    }
    let mid = Vec3::new(centre.0, deck, centre.1);
    for i in 0..n {
        let (a, b) = (plan[i], plan[(i + 1) % n]);
        m.triangle([mid, at(a, deck, flare), at(b, deck, flare)], paint.deck);
    }
    // Her bottom, plated in: she shows it when she rolls over.
    let keel = Vec3::new(centre.0, -draft, centre.1);
    for i in 0..n {
        let (a, b) = (plan[i], plan[(i + 1) % n]);
        m.triangle([keel, at(b, -draft, 0.8), at(a, -draft, 0.8)], paint.bottom);
    }
}

// ---------------------------------------------------------------------------------
// Solids.

/// A box from `min` to `max` with a roof and no floor.
pub fn block(m: &mut Facets, min: Vec3, max: Vec3, wall: Color, roof: Color) {
    let c = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
    let (a, b) = (min, max);
    // -z face (fore), +z face (aft), -x, +x, roof.
    m.quad(
        [
            c(a.x, a.y, a.z),
            c(a.x, b.y, a.z),
            c(b.x, b.y, a.z),
            c(b.x, a.y, a.z),
        ],
        wall,
    );
    m.quad(
        [
            c(b.x, a.y, b.z),
            c(b.x, b.y, b.z),
            c(a.x, b.y, b.z),
            c(a.x, a.y, b.z),
        ],
        wall,
    );
    m.quad(
        [
            c(a.x, a.y, b.z),
            c(a.x, b.y, b.z),
            c(a.x, b.y, a.z),
            c(a.x, a.y, a.z),
        ],
        wall,
    );
    m.quad(
        [
            c(b.x, a.y, a.z),
            c(b.x, b.y, a.z),
            c(b.x, b.y, b.z),
            c(b.x, a.y, b.z),
        ],
        wall,
    );
    m.quad(
        [
            c(a.x, b.y, a.z),
            c(a.x, b.y, b.z),
            c(b.x, b.y, b.z),
            c(b.x, b.y, a.z),
        ],
        roof,
    );
}

/// A box standing on `foot` (the centre of its floor), `size` across, high and long.
pub fn slab(m: &mut Facets, foot: Vec3, size: Vec3, wall: Color, roof: Color) {
    let half = Vec3::new(size.x / 2., 0., size.z / 2.);
    block(m, foot - half, foot + half + Vec3::Y * size.y, wall, roof);
}

/// A box with a floor too, for anything seen from below (a bridge span, a gantry).
pub fn solid(m: &mut Facets, min: Vec3, max: Vec3, wall: Color, roof: Color) {
    block(m, min, max, wall, roof);
    let c = |x: f32, z: f32| Vec3::new(x, min.y, z);
    m.quad(
        [
            c(min.x, min.z),
            c(max.x, min.z),
            c(max.x, max.z),
            c(min.x, max.z),
        ],
        wall,
    );
}

/// An eight-sided casting standing on `foot`: `size` is full beam, height and length,
/// and its roof is `taper` of its footprint.
pub fn tier(m: &mut Facets, foot: Vec3, size: Vec3, taper: f32, wall: Color, roof: Color) {
    const HOUSE: [(f32, f32); 8] = [
        (-0.35, -0.5),
        (0.35, -0.5),
        (0.5, -0.34),
        (0.5, 0.34),
        (0.35, 0.5),
        (-0.35, 0.5),
        (-0.5, 0.34),
        (-0.5, -0.34),
    ];
    let base = HOUSE.map(|(x, z)| foot + Vec3::new(x * size.x, 0., z * size.z));
    let cap = foot + Vec3::Y * size.y;
    let top = base.map(|p| cap + (p - foot) * taper);
    for i in 0..8 {
        let j = (i + 1) % 8;
        m.triangle([base[i], top[j], base[j]], wall);
        m.triangle([base[i], top[i], top[j]], wall);
        m.triangle([cap, top[j], top[i]], roof);
    }
}

/// A prism walled up from the loop `base` (any winding, roughly convex) by `rise`,
/// its roof scaled about its centroid by `taper`.
pub fn prism(m: &mut Facets, base: &[Vec3], rise: Vec3, taper: f32, wall: Color, roof: Color) {
    let n = base.len();
    let centre = base.iter().copied().sum::<Vec3>() / n as f32;
    let normal: Vec3 = (0..n).map(|i| base[i].cross(base[(i + 1) % n])).sum();
    let base: Vec<Vec3> = if normal.dot(rise) < 0. {
        base.iter().rev().copied().collect()
    } else {
        base.to_vec()
    };
    let cap = centre + rise;
    let top: Vec<Vec3> = base.iter().map(|&p| cap + (p - centre) * taper).collect();
    for i in 0..n {
        let j = (i + 1) % n;
        m.quad([base[i], base[j], top[j], top[i]], wall);
        m.triangle([cap, top[i], top[j]], roof);
    }
}

/// A square-section strut from `a` to `b`, `width` across: girders, braces, booms.
pub fn strut(m: &mut Facets, a: Vec3, b: Vec3, width: f32, color: Color) {
    let d = (b - a).normalize();
    let side = if d.y.abs() > 0.95 { Vec3::X } else { Vec3::Y };
    let u = d.cross(side).normalize() * width / 2.;
    let v = d.cross(u).normalize() * width / 2.;
    let ring = [u + v, -u + v, -u - v, u - v];
    for i in 0..4 {
        let (p, q) = (ring[i], ring[(i + 1) % 4]);
        m.quad([a + p, a + q, b + q, b + p], color);
    }
    m.quad([b + ring[0], b + ring[1], b + ring[2], b + ring[3]], color);
    m.quad([a + ring[0], a + ring[3], a + ring[2], a + ring[1]], color);
}

/// A round section from `a` to `b`, `r0` across at `a` and `r1` at `b` (radii), capped
/// at `b`. The same as the game's `Facets::tube`.
pub fn tube(m: &mut Facets, a: Vec3, b: Vec3, r0: f32, r1: f32, color: Color) {
    m.tube(a, b, r0, r1, color);
}

/// A tube capped at both ends.
pub fn drum(m: &mut Facets, a: Vec3, b: Vec3, r: f32, color: Color) {
    m.tube(a, b, r, r, color);
    m.tube(a, a - (b - a).normalize() * 0.001, r, r, color);
}

/// A truss mast or jib from `a` to `b`, `width` across: four chords laced with
/// zig-zag braces every `width` or so.
pub fn lattice(m: &mut Facets, a: Vec3, b: Vec3, width: f32, color: Color) {
    let d = (b - a).normalize();
    let side = if d.y.abs() > 0.95 { Vec3::X } else { Vec3::Y };
    let u = d.cross(side).normalize() * width / 2.;
    let v = d.cross(u).normalize() * width / 2.;
    let corners = [u + v, -u + v, -u - v, u - v];
    let chord = (width * 0.12).max(0.12);
    for c in corners {
        strut(m, a + c, b + c, chord, color);
    }
    let bays = ((b - a).length() / width).ceil().max(1.) as usize;
    for k in 0..bays {
        let (t0, t1) = (k as f32 / bays as f32, (k + 1) as f32 / bays as f32);
        let (p0, p1) = (a.lerp(b, t0), a.lerp(b, t1));
        for f in 0..4 {
            let (c0, c1) = (corners[f], corners[(f + 1) % 4]);
            let (x, y) = if k % 2 == 0 { (c0, c1) } else { (c1, c0) };
            strut(m, p0 + x, p1 + y, chord * 0.7, color);
        }
    }
}

/// A funnel standing on `foot`, `height` tall and `radius` round, with a coloured band
/// near its lip and a sooty cap.
pub fn stack(m: &mut Facets, foot: Vec3, height: f32, radius: f32, paint: Color, band: Color) {
    let top = foot + Vec3::Y * height;
    let lip = foot + Vec3::Y * (height * 0.78);
    let band_top = foot + Vec3::Y * (height * 0.9);
    m.tube(foot, lip, radius * 1.05, radius, paint);
    m.tube(lip, band_top, radius, radius, band);
    m.tube(band_top, top, radius, radius * 0.97, paint);
    m.tube(
        top - Vec3::Y * 0.05,
        top + Vec3::Y * 0.01,
        radius * 0.8,
        radius * 0.8,
        SOOT,
    );
}

/// A dockside derrick standing on `foot`: a lattice tower `height` tall, its jib
/// reaching `reach` toward `toward` (horizontal), a block and a load hanging off it.
pub fn crane(m: &mut Facets, foot: Vec3, toward: Vec3, height: f32, reach: f32, paint: Color) {
    let toward = Vec3::new(toward.x, 0., toward.z).normalize();
    let top = foot + Vec3::Y * height;
    lattice(m, foot, top, (height * 0.12).max(0.8), paint);
    let tip = top + toward * reach + Vec3::Y * reach * 0.12;
    lattice(
        m,
        top - toward * reach * 0.2,
        tip,
        (height * 0.08).max(0.6),
        paint,
    );
    slab(
        m,
        top - toward * reach * 0.25 - Vec3::Y * 0.5,
        Vec3::splat((height * 0.14).max(1.)),
        IRON,
        IRON,
    );
    let hook = tip - Vec3::Y * height * 0.45;
    strut(m, tip, hook, 0.12, IRON);
    slab(
        m,
        hook - Vec3::Y * 1.2,
        Vec3::new(1.6, 1.2, 1.6),
        RUST,
        RUST_DARK,
    );
}

/// A railing along `points` at `height`: posts and a top rail.
pub fn rail(m: &mut Facets, points: &[Vec3], height: f32, color: Color) {
    for w in points.windows(2) {
        let (a, b) = (w[0], w[1]);
        strut(m, a + Vec3::Y * height, b + Vec3::Y * height, 0.08, color);
        let posts = ((b - a).length() / 2.).ceil().max(1.) as usize;
        for k in 0..posts {
            let p = a.lerp(b, k as f32 / posts as f32);
            strut(m, p, p + Vec3::Y * height, 0.07, color);
        }
    }
}

/// Hazard stripes painted on a wall facing `out`: the quad runs `a`→`b` along its foot
/// and `d`→`c` along its head (either way round). `bands` alternate colour from the
/// `a`-`d` edge to the `b`-`c` edge, each slanted by `slant` of a band.
pub fn stripes(
    m: &mut Facets,
    [a, b, c, d]: [Vec3; 4],
    out: Vec3,
    bands: usize,
    slant: f32,
    one: Color,
    two: Color,
) {
    let lift = out.normalize() * 0.04;
    for k in 0..bands {
        let (t0, t1) = (k as f32 / bands as f32, (k + 1) as f32 / bands as f32);
        let s = slant / bands as f32;
        let bottom = |t: f32| a.lerp(b, t.clamp(0., 1.));
        let top = |t: f32| d.lerp(c, (t + s).clamp(0., 1.));
        let (p, q, r, w) = (
            bottom(t0) + lift,
            bottom(t1) + lift,
            top(t1) + lift,
            top(t0) + lift,
        );
        let color = if k % 2 == 0 { one } else { two };
        if (q - p).cross(w - p).dot(out) >= 0. {
            m.quad([p, q, r, w], color);
        } else {
            m.quad([q, p, w, r], color);
        }
    }
}

// ---------------------------------------------------------------------------------
// Light.

/// A row of `count` lit windows on a wall: starting at `start`, spaced along `along`
/// (a step vector), each `w` wide and `h` high, facing `out` (the wall's outward
/// normal). Windows hashed dark by `dark` (0..1) are skipped, so the city looks lived in.
pub fn windows(
    glow: &mut Facets,
    start: Vec3,
    along: Vec3,
    out: Vec3,
    count: usize,
    w: f32,
    h: f32,
    dark: f32,
    color: Color,
) {
    let out = out.normalize();
    let right = along.normalize() * w / 2.;
    let up = Vec3::Y * h;
    let lift = out * 0.06;
    for k in 0..count {
        let seed =
            (start.x * 13.1 + start.y * 7.7 + start.z * 3.3) as i32 as u32 ^ (k as u32 * 977);
        if hash(seed) < dark {
            continue;
        }
        let c = start + along * k as f32 + lift;
        let (a, b, cc, d) = (c - right, c + right, c + right + up, c - right + up);
        // Face outward whichever way `along` runs.
        if (b - a).cross(d - a).dot(out) >= 0. {
            glow.quad([a, b, cc, d], color);
        } else {
            glow.quad([b, a, d, cc], color);
        }
    }
}

/// A block from `min` to `max` with rows of lit windows on its four walls: the
/// building every boss's city is made of. `rows` storeys of windows, `dark` of them
/// unlit.
pub fn house(
    b: &mut Build,
    min: Vec3,
    max: Vec3,
    wall: Color,
    roof: Color,
    rows: usize,
    dark: f32,
) {
    block(&mut b.body, min, max, wall, roof);
    let size = max - min;
    let storey = size.y / (rows as f32 + 0.6);
    let (w, h) = ((storey * 0.4).min(1.2), storey * 0.45);
    for r in 0..rows {
        let y = min.y + storey * (r as f32 + 0.55);
        for (start, along, len, out) in [
            (Vec3::new(min.x, y, min.z), Vec3::X, size.x, -Vec3::Z),
            (Vec3::new(max.x, y, max.z), -Vec3::X, size.x, Vec3::Z),
            (Vec3::new(min.x, y, max.z), -Vec3::Z, size.z, -Vec3::X),
            (Vec3::new(max.x, y, min.z), Vec3::Z, size.z, Vec3::X),
        ] {
            let count = ((len - 0.6) / (w * 2.2)).floor().max(0.) as usize;
            if count == 0 {
                continue;
            }
            let step = len / count as f32;
            windows(
                &mut b.glow,
                start + along * step * 0.5,
                along * step,
                out,
                count,
                w,
                h,
                dark,
                WINDOW,
            );
        }
    }
}

/// A small glowing lamp: an octahedron `size` across at `at`.
pub fn lamp(glow: &mut Facets, at: Vec3, size: f32, color: Color) {
    let r = size / 2.;
    let (x, y, z) = (Vec3::X * r, Vec3::Y * r, Vec3::Z * r);
    let ring = [x, z, -x, -z];
    for i in 0..4 {
        let (p, q) = (ring[i], ring[(i + 1) % 4]);
        glow.triangle([at + y, at + q, at + p], color);
        glow.triangle([at - y, at + p, at + q], color);
    }
}

/// No sim hull under it: a standalone piece (an emplacement, a gate).
pub const NONE: Frame = Frame {
    name: "standalone",
    radius: 1.,
    bow: 1.,
    stern: 1.,
    deck: 0.,
    gun_scale: 1.,
    turrets: &[],
    secondaries: &[],
};

/// The plain hull every model starts from until it has its own: the sim's outline
/// walled up to her deck.
pub fn stock_hull(b: &mut Build, frame: &Frame) {
    hull(
        &mut b.body,
        &outline(frame),
        3.,
        frame.deck,
        1.02,
        &HULL_PAINT,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::{Mesh, VertexAttributeValues};

    #[test]
    fn a_hull_is_plated_in_under_her_keel() {
        let mut m = Facets::default();
        let plan = [(-5., -20.), (5., -20.), (5., 20.), (-5., 20.)];
        hull(&mut m, &plan, 3., 4., 1., &HULL_PAINT);
        let mesh = m.finish();
        let Some(VertexAttributeValues::Float32x3(at)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("a hull with no shape");
        };
        // What she shows from straight below: her plan, tucked in to 0.8 at the keel.
        let bottom: f32 = at
            .chunks_exact(3)
            .map(|t| t.iter().map(|&p| Vec3::from(p)).collect::<Vec<_>>())
            .map(|t| (t[1] - t[0]).cross(t[2] - t[0]) / 2.)
            .filter(|n| n.y < -0.9 * n.length())
            .map(|n| n.length())
            .sum();
        assert!((bottom - 256.).abs() < 1., "her bottom shows {bottom} m²");
    }
}
