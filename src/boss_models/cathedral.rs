//! The Cathedral: a gothic iron minster raised on a narrow spine above her guns, its
//! transept roof and stepped stern terraces set with rows of fat mortars that lob
//! shells high and slow.
use super::kit::*;
use std::f32::consts::FRAC_1_SQRT_2;

pub const FRAME: &Frame = &PARLIAMENT;

/// Her deck height.
const D: f32 = 4.1;

/// The mouths of her mortars, port then starboard in each row: four in wells on the
/// transept roof, six on the stepped terraces astern.
pub const MORTARS: &[Vec3] = &[
    Vec3::new(-5.0, 19.4, 0.0),
    Vec3::new(5.0, 19.4, 0.0),
    Vec3::new(-7.3, 19.4, 0.0),
    Vec3::new(7.3, 19.4, 0.0),
    Vec3::new(-5.5, 11.1, 23.6),
    Vec3::new(5.5, 11.1, 23.6),
    Vec3::new(-5.5, 10.1, 28.4),
    Vec3::new(5.5, 10.1, 28.4),
    Vec3::new(-5.3, 9.1, 32.6),
    Vec3::new(5.3, 9.1, 32.6),
];

/// Stained glass for the rose and lancet windows.
const GLASS_RED: Color = Color::srgb_u8(236, 64, 40);
const GLASS_AMBER: Color = Color::srgb_u8(255, 150, 44);
/// Weathered stone-grey iron of her walls.
const STONE: Color = Color::srgb_u8(80, 82, 86);
/// The dark slate of her roofs.
const SLATE: Color = Color::srgb_u8(44, 46, 52);

/// Where the nave (ahead of the crossing) and the choir (abaft it) run fore and aft.
const NAVE: (f32, f32) = (-13.2, -2.6);
const CHOIR: (f32, f32) = (2.6, 13.0);
/// Heights of her upper storeys: the floor over the guns, the aisle roofs, the
/// clerestory eaves and the ridge.
const FLOOR: f32 = 10.6;
const AISLE: f32 = 14.2;
const EAVES: f32 = 19.5;
const RIDGE: f32 = 23.0;

/// How the model is drawn at one stage of damage.
struct Look {
    stage: u8,
    burn: f32,
    dark: f32,
}

impl Look {
    fn new(stage: u8) -> Self {
        Look {
            stage,
            burn: burnt(stage),
            dark: [0.12, 0.5, 0.86][usize::from(stage.min(2))],
        }
    }
    fn paint(&self, c: Color) -> Color {
        scorched(c, self.burn)
    }
}

pub fn build(b: &mut Build, stage: u8) {
    let look = Look::new(stage);
    hull_and_banners(b, &look);
    spine_and_transept(b, &look);
    nave_and_choir(b, &look);
    buttresses(b, &look);
    west_front(b, &look);
    crossing_tower(b, &look);
    apse_and_stacks(b, &look);
    mortar_terraces(b, &look);
    for (k, &mouth) in MORTARS.iter().enumerate() {
        let (h, r) = if k < 4 { (3.4, 1.1) } else { (4.4, 1.55) };
        mortar(b, mouth, h, r, &look);
    }
    bow_spire(b, &look);
    if stage >= 1 {
        damage(b, &look);
    }
}

// ---------------------------------------------------------------------------------
// Small helpers.

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// A flat convex polygon wound to face `out`.
fn face(m: &mut Facets, pts: &[Vec3], out: Vec3, color: Color) {
    let n = (pts[1] - pts[0]).cross(pts[2] - pts[0]);
    let flip = n.dot(out) < 0.;
    for i in 1..pts.len() - 1 {
        if flip {
            m.triangle([pts[0], pts[i + 1], pts[i]], color);
        } else {
            m.triangle([pts[0], pts[i], pts[i + 1]], color);
        }
    }
}

/// A flat disc of `n` wedges about `centre` facing `out`, alternating two colours.
fn disc(m: &mut Facets, centre: Vec3, out: Vec3, r: f32, n: usize, one: Color, two: Color) {
    let out = out.normalize();
    let u = out.any_orthonormal_vector();
    let w = out.cross(u);
    for i in 0..n {
        let a = i as f32 * std::f32::consts::TAU / n as f32;
        let b = (i + 1) as f32 * std::f32::consts::TAU / n as f32;
        let p = centre + (u * a.cos() + w * a.sin()) * r;
        let q = centre + (u * b.cos() + w * b.sin()) * r;
        face(m, &[centre, p, q], out, if i % 2 == 0 { one } else { two });
    }
}

/// A flat ring from `r0` to `r1` about `centre`, facing `out`.
fn ring(m: &mut Facets, centre: Vec3, out: Vec3, r0: f32, r1: f32, color: Color) {
    let out = out.normalize();
    let u = out.any_orthonormal_vector();
    let w = out.cross(u);
    for i in 0..12 {
        let (a, b) = (
            i as f32 * std::f32::consts::TAU / 12.,
            (i + 1) as f32 * std::f32::consts::TAU / 12.,
        );
        let (da, db) = (u * a.cos() + w * a.sin(), u * b.cos() + w * b.sin());
        face(
            m,
            &[
                centre + da * r0,
                centre + da * r1,
                centre + db * r1,
                centre + db * r0,
            ],
            out,
            color,
        );
    }
}

/// A tall pointed window `w` wide whose sill centre is `base`, facing `out`.
fn lancet(glow: &mut Facets, base: Vec3, out: Vec3, w: f32, h: f32, color: Color) {
    let out = out.normalize();
    let base = base + out * 0.06;
    let right = Vec3::Y.cross(out).normalize() * (w / 2.);
    let (bl, br) = (base - right, base + right);
    let (tl, tr) = (bl + Vec3::Y * h, br + Vec3::Y * h);
    face(glow, &[bl, br, tr, tl], out, color);
    face(glow, &[tl, tr, base + Vec3::Y * (h + w * 0.9)], out, color);
}

/// The stained-glass colour of window `k`.
fn glass(k: u32) -> Color {
    match (hash(k * 31 + 7) * 3.) as u32 {
        0 => GLASS_RED,
        1 => GLASS_AMBER,
        _ => WINDOW,
    }
}

/// A run of `count` lancets along a wall from `start`, stepping by `step`, facing
/// `out`; some are hashed dark by the stage.
fn lancets(
    b: &mut Build,
    start: Vec3,
    step: Vec3,
    out: Vec3,
    count: usize,
    w: f32,
    h: f32,
    look: &Look,
) {
    for k in 0..count {
        let at = start + step * k as f32;
        let seed = (at.x * 7.3 + at.y * 3.1 + at.z * 11.7).abs() as u32 + k as u32 * 101;
        if hash(seed) < look.dark {
            lancet(&mut b.body, at, out, w, h, SOOT);
        } else {
            lancet(&mut b.glow, at, out, w, h, glass(seed));
        }
    }
}

/// A gabled roof over `x0..x1` running fore and aft over `z0..z1`, eaves at `y` and
/// ridge at `peak`.
fn gable(
    m: &mut Facets,
    x0: f32,
    x1: f32,
    y: f32,
    peak: f32,
    z0: f32,
    z1: f32,
    roof: Color,
    end: Color,
) {
    let xm = (x0 + x1) / 2.;
    let rise = peak - y;
    face(
        m,
        &[v(x0, y, z0), v(x0, y, z1), v(xm, peak, z1), v(xm, peak, z0)],
        v(-rise, xm - x0, 0.),
        roof,
    );
    face(
        m,
        &[v(x1, y, z0), v(x1, y, z1), v(xm, peak, z1), v(xm, peak, z0)],
        v(rise, x1 - xm, 0.),
        roof,
    );
    face(
        m,
        &[v(x0, y, z0), v(x1, y, z0), v(xm, peak, z0)],
        -Vec3::Z,
        end,
    );
    face(
        m,
        &[v(x0, y, z1), v(x1, y, z1), v(xm, peak, z1)],
        Vec3::Z,
        end,
    );
}

/// An eight-sided spire from `foot`, `w` across and `h` tall, leaning by `lean`.
fn spire(m: &mut Facets, foot: Vec3, w: f32, h: f32, lean: Vec3, color: Color) {
    let base: Vec<Vec3> = (0..8)
        .map(|i| {
            let a = (i as f32 + 0.5) * std::f32::consts::TAU / 8.;
            foot + v(a.cos(), 0., a.sin()) * (w / 2.)
        })
        .collect();
    prism(m, &base, Vec3::Y * h + lean, 0.04, color, color);
}

/// A small pinnacle: a square shaft capped with a spirelet.
fn pinnacle(b: &mut Build, foot: Vec3, w: f32, h: f32, look: &Look) {
    slab(
        &mut b.body,
        foot,
        v(w, h * 0.45, w),
        look.paint(STONE),
        look.paint(SLATE),
    );
    spire(
        &mut b.body,
        foot + Vec3::Y * h * 0.45,
        w * 1.1,
        h * 0.55,
        Vec3::ZERO,
        look.paint(SLATE),
    );
}

/// A burst of fire: a few glowing tongues about `at`, `size` tall.
fn fire(glow: &mut Facets, at: Vec3, size: f32) {
    for k in 0..3 {
        let a = k as f32 * 2.1 + at.x;
        let off = v(a.cos(), 0., a.sin()) * size * 0.35;
        let h = size * (0.7 + 0.3 * hash(k + (at.z * 10.).abs() as u32));
        let r = size * 0.28;
        let foot = at + off;
        let base = [
            foot + v(-r, 0., -r),
            foot + v(r, 0., -r),
            foot + v(r, 0., r),
            foot + v(-r, 0., r),
        ];
        prism(glow, &base, Vec3::Y * h, 0.02, FURNACE, FURNACE);
        let inner = base.map(|p| foot + (p - foot) * 0.5 + Vec3::Y * 0.05);
        prism(
            glow,
            &inner,
            Vec3::Y * h * 0.6 + off * 0.02,
            0.02,
            WINDOW,
            WINDOW,
        );
    }
}

/// The half-breadth of her hull plan at `z` (at the boot-top).
fn half_beam(z: f32) -> f32 {
    let plan = outline(FRAME);
    let side: Vec<(f32, f32)> = plan.iter().copied().filter(|p| p.0 >= 0.).collect();
    for w in side.windows(2) {
        let ((x0, z0), (x1, z1)) = (w[0], w[1]);
        if (z0 - z) * (z1 - z) <= 0. && (z1 - z0).abs() > 1e-4 {
            return x0 + (x1 - x0) * (z - z0) / (z1 - z0);
        }
    }
    0.
}

// ---------------------------------------------------------------------------------
// Hull.

fn hull_and_banners(b: &mut Build, look: &Look) {
    let paint = HullPaint {
        bottom: ANTIFOUL,
        boot: BOOT,
        sides: look.paint(HULL),
        deck: look.paint(DECK),
    };
    hull(&mut b.body, &outline(FRAME), 3., D, 1.04, &paint);
    // Riveted armour ribs down her flanks.
    for k in 0..15 {
        let z = -28. + k as f32 * 4.6;
        let hb = half_beam(z);
        for s in [-1., 1.] {
            let foot = v(s * (hb + 0.08), 0.9, z);
            let head = v(s * (hb * 1.035 + 0.08), D - 0.1, z);
            strut(&mut b.body, foot, head, 0.35, look.paint(IRON));
        }
    }
    // Crimson banners hung between her secondary mounts.
    for (k, z) in [-15.3f32, -5.1, 5.1, 15.3].into_iter().enumerate() {
        if look.stage == 2 && k % 2 == 1 {
            continue;
        }
        for s in [-1f32, 1.] {
            banner(&mut b.body, z, s, look);
        }
    }
}

/// A banner on her side at `z`, on the side `s` (-1 port, +1 starboard).
fn banner(m: &mut Facets, z: f32, s: f32, look: &Look) {
    let hb = half_beam(z);
    let at = |y: f32, dz: f32| v(s * (hb * 1.04 + 0.18 + 0.03 * (D - y)), y, z + dz);
    let out = v(s, 0., 0.);
    let cloth = look.paint(CRIMSON);
    face(
        m,
        &[
            at(1.6, -0.9),
            at(1.6, 0.9),
            at(D - 0.2, 0.9),
            at(D - 0.2, -0.9),
        ],
        out,
        cloth,
    );
    face(m, &[at(1.6, -0.9), at(0.8, 0.), at(1.6, 0.9)], out, cloth);
    let gold = look.paint(BRASS);
    let lift = out * 0.03;
    face(
        m,
        &[
            at(2.9, 0.) + lift,
            at(2.3, -0.45) + lift,
            at(1.7, 0.) + lift,
            at(2.3, 0.45) + lift,
        ],
        out,
        gold,
    );
}

/// A small iron spire on her stem, beyond the reach of the forward guns.
fn bow_spire(b: &mut Build, look: &Look) {
    let foot = v(0., D, -40.4);
    tier(
        &mut b.body,
        foot,
        v(1.1, 2.4, 1.4),
        0.8,
        look.paint(STONE),
        look.paint(SLATE),
    );
    spire(
        &mut b.body,
        foot + Vec3::Y * 2.4,
        1.0,
        4.0,
        Vec3::ZERO,
        look.paint(SLATE),
    );
    lamp(&mut b.glow, foot + Vec3::Y * 6.6, 0.6, LAMP);
    stripes(
        &mut b.body,
        [
            v(-1.6, D + 0.02, -37.),
            v(1.6, D + 0.02, -37.),
            v(1.6, D + 0.02, -38.2),
            v(-1.6, D + 0.02, -38.2),
        ],
        Vec3::Y,
        6,
        0.6,
        HAZARD,
        HAZARD_DARK,
    );
}

// ---------------------------------------------------------------------------------
// The cathedral.

/// The narrow spine she stands on between her guns, the lower transept across
/// amidships, and the upper transept whose roof carries the mortar wells.
fn spine_and_transept(b: &mut Build, look: &Look) {
    let (wall, roof) = (look.paint(STONE), look.paint(SLATE));
    house(
        b,
        v(-1.5, D, NAVE.0),
        v(1.5, FLOOR, 16.45),
        wall,
        roof,
        2,
        look.dark,
    );
    house(
        b,
        v(-4.8, D, -3.2),
        v(4.8, FLOOR, 3.2),
        wall,
        roof,
        3,
        look.dark,
    );
    // Corbels carrying the aisles out over the guns.
    for k in 0..8 {
        let z = if k < 4 {
            NAVE.0 + 1.5 + k as f32 * 2.8
        } else {
            CHOIR.0 + 1.2 + (k - 4) as f32 * 2.8
        };
        for s in [-1., 1.] {
            strut(
                &mut b.body,
                v(s * 1.5, 8.0, z),
                v(s * 3.0, FLOOR - 0.05, z),
                0.5,
                look.paint(IRON),
            );
        }
    }
    // The upper transept and its roof terrace.
    let lo = v(-8.8, FLOOR, -3.2);
    let hi = v(8.8, 16.4, 3.2);
    solid(&mut b.body, lo, hi, wall, look.paint(DECK));
    for s in [-1., 1.] {
        slab(
            &mut b.body,
            v(s * 8.55, D, 0.),
            v(0.6, FLOOR - D, 1.8),
            look.paint(IRON),
            look.paint(IRON),
        );
        rose(b, v(s * 8.8, 13.5, 0.), v(s, 0., 0.), 2.5, look);
        // Parapet round the mortar terrace.
        for z in [-3.05, 3.05] {
            slab(
                &mut b.body,
                v(s * 6.25, 16.4, z),
                v(5.1, 0.7, 0.3),
                wall,
                roof,
            );
        }
        slab(
            &mut b.body,
            v(s * 8.65, 16.4, 0.),
            v(0.3, 0.7, 6.4),
            wall,
            roof,
        );
        lamp(&mut b.glow, v(s * 8.7, 17.4, -3.0), 0.5, LAMP);
        lamp(&mut b.glow, v(s * 8.7, 17.4, 3.0), 0.5, LAMP);
        // Lancets in the transept sides, fore and aft faces.
        for out in [-1f32, 1.] {
            lancets(
                b,
                v(s * 5.3, 11.2, out * 3.2),
                v(s * 1.25, 0., 0.),
                v(0., 0., out),
                3,
                0.7,
                2.6,
                look,
            );
        }
    }
}

/// The nave ahead of the crossing and the choir abaft it: aisles, clerestory, roof.
fn nave_and_choir(b: &mut Build, look: &Look) {
    let (wall, roof) = (look.paint(STONE), look.paint(SLATE));
    for (z0, z1) in [NAVE, CHOIR] {
        solid(
            &mut b.body,
            v(-4.4, FLOOR, z0),
            v(4.4, AISLE, z1),
            wall,
            look.paint(RUST_DARK),
        );
        block(
            &mut b.body,
            v(-2.8, AISLE, z0),
            v(2.8, EAVES, z1),
            wall,
            roof,
        );
        let broken_roof = look.stage == 2 && z0 < 0.;
        if !broken_roof {
            gable(&mut b.body, -3.1, 3.1, EAVES, RIDGE, z0, z1, roof, wall);
        }
        let n = ((z1 - z0) / 2.2).floor() as usize;
        let step = (z1 - z0) / n as f32;
        for s in [-1., 1.] {
            let x_aisle = s * 4.4;
            let x_clere = s * 2.8;
            lancets(
                b,
                v(x_aisle, 11.0, z0 + step / 2.),
                v(0., 0., step),
                v(s, 0., 0.),
                n,
                0.8,
                1.9,
                look,
            );
            lancets(
                b,
                v(x_clere, 14.8, z0 + step / 2.),
                v(0., 0., step),
                v(s, 0., 0.),
                n,
                1.0,
                3.4,
                look,
            );
        }
    }
}

/// Flying buttresses: piers on the aisle edges with spirelets, struts arching to the
/// clerestory.
fn buttresses(b: &mut Build, look: &Look) {
    let stone = look.paint(STONE);
    for (k, z) in [-11.2f32, -8.2, -5.2, 5.2, 8.2, 11.2]
        .into_iter()
        .enumerate()
    {
        for (j, s) in [-1f32, 1.].into_iter().enumerate() {
            let knocked = look.stage >= 1 && (k * 2 + j) % 5 == 1;
            let felled = look.stage == 2 && (k + j) % 2 == 0;
            let top = if felled { 16.0 } else { 19.6 };
            slab(
                &mut b.body,
                v(s * 4.3, AISLE, z),
                v(0.6, top - AISLE, 0.8),
                stone,
                stone,
            );
            if !felled {
                strut(
                    &mut b.body,
                    v(s * 4.2, 18.4, z),
                    v(s * 2.8, 19.3, z),
                    0.45,
                    stone,
                );
                strut(
                    &mut b.body,
                    v(s * 4.2, 16.6, z),
                    v(s * 2.8, 17.4, z),
                    0.35,
                    stone,
                );
                if !knocked {
                    spire(
                        &mut b.body,
                        v(s * 4.3, top, z),
                        0.9,
                        2.2,
                        Vec3::ZERO,
                        look.paint(SLATE),
                    );
                }
            }
        }
    }
}

/// The west front facing her bow: twin towers, a portal and the great rose window.
fn west_front(b: &mut Build, look: &Look) {
    let (wall, roof) = (look.paint(STONE), look.paint(SLATE));
    let z = NAVE.0;
    for (j, s) in [-1f32, 1.].into_iter().enumerate() {
        let foot = v(s * 3.4, D, z - 0.4);
        let top = match (look.stage, j) {
            (2, 0) => 16.5,
            (2, _) => 19.0,
            _ => 24.0,
        };
        tier(&mut b.body, foot, v(2.6, top - D, 2.6), 0.92, wall, roof);
        if top > 20. {
            for (out, dx, dz) in [
                (v(0., 0., -1.), 0., -1.25),
                (v(s, 0., 0.), s * 1.2, 0.),
                (v(0., 0., 1.), 0., 1.25),
            ] {
                lancets(
                    b,
                    foot + v(dx, 19.0 - D, dz),
                    Vec3::ZERO,
                    out,
                    1,
                    0.8,
                    2.8,
                    look,
                );
            }
            let lean = if look.stage == 1 && j == 0 {
                v(-1.6, 0., -0.8)
            } else {
                Vec3::ZERO
            };
            spire(&mut b.body, v(s * 3.4, top, z - 0.4), 2.5, 10.0, lean, roof);
            lamp(
                &mut b.glow,
                v(s * 3.4, top + 10.2, z - 0.4) + lean,
                0.6,
                LAMP,
            );
        } else {
            fire(&mut b.glow, v(s * 3.4, top, z - 0.4), 2.4);
        }
    }
    rose(b, v(0., 16.6, z), -Vec3::Z, 2.3, look);
    lancet(
        &mut b.glow,
        v(0., FLOOR + 0.3, z),
        -Vec3::Z,
        1.6,
        2.0,
        WINDOW,
    );
    pinnacle(b, v(0., RIDGE - 0.4, z), 0.7, 3.0, look);
}

/// A rose window: a disc of stained glass with iron tracery, facing `out`.
fn rose(b: &mut Build, centre: Vec3, out: Vec3, r: f32, look: &Look) {
    let out = out.normalize();
    let lit = look.stage < 2;
    if lit {
        disc(
            &mut b.glow,
            centre + out * 0.06,
            out,
            r,
            16,
            GLASS_RED,
            GLASS_AMBER,
        );
        disc(
            &mut b.glow,
            centre + out * 0.08,
            out,
            r * 0.38,
            8,
            WINDOW,
            WINDOW,
        );
    } else {
        disc(&mut b.body, centre + out * 0.06, out, r, 16, SOOT, SOOT);
        fire(&mut b.glow, centre - Vec3::Y * r * 0.7 + out * 0.4, r * 0.9);
    }
    let iron = look.paint(IRON);
    let u = out.any_orthonormal_vector();
    let w = out.cross(u);
    let front = centre + out * 0.16;
    for i in 0..8 {
        let a = i as f32 * std::f32::consts::TAU / 8.;
        strut(
            &mut b.body,
            front,
            front + (u * a.cos() + w * a.sin()) * r,
            0.14,
            iron,
        );
    }
    ring(&mut b.body, centre + out * 0.12, out, r, r * 1.16, iron);
    ring(
        &mut b.body,
        centre + out * 0.14,
        out,
        r * 0.38,
        r * 0.46,
        iron,
    );
}

/// The crossing tower: a lantern of tall lancets, corner pinnacles and the great spire.
fn crossing_tower(b: &mut Build, look: &Look) {
    let (wall, roof) = (look.paint(STONE), look.paint(SLATE));
    let top = if look.stage == 2 { 22.5 } else { 28.0 };
    tier(
        &mut b.body,
        v(0., FLOOR, 0.),
        v(7.0, top - FLOOR, 7.0),
        0.94,
        wall,
        roof,
    );
    for (out, at) in [
        (-Vec3::Z, v(0., 0., -3.35)),
        (Vec3::Z, v(0., 0., 3.35)),
        (-Vec3::X, v(-3.35, 0., 0.)),
        (Vec3::X, v(3.35, 0., 0.)),
    ] {
        let along = Vec3::Y.cross(out) * 1.3;
        let (y, h) = if look.stage == 2 {
            (17.2, 3.0)
        } else {
            (20.4, 3.6)
        };
        lancets(
            b,
            at + along * -0.5 + Vec3::Y * y,
            along,
            out,
            2,
            0.9,
            h,
            look,
        );
    }
    if look.stage == 2 {
        fire(&mut b.glow, v(0.8, top, -0.6), 3.4);
        fire(&mut b.glow, v(-1.6, top, 1.2), 2.4);
        for (x, z, h) in [(-2.4, -2.4, 2.5), (2.6, 2.2, 1.6)] {
            slab(&mut b.body, v(x, top, z), v(1.0, h, 1.0), wall, roof);
        }
        return;
    }
    for (x, z) in [(-2.6, -2.6), (2.6, -2.6), (-2.6, 2.6), (2.6, 2.6)] {
        pinnacle(b, v(x, top, z), 1.0, 4.6, look);
    }
    if look.stage == 1 {
        // The great spire snapped off halfway, burning at the break.
        let base: Vec<Vec3> = (0..8)
            .map(|i| {
                let a = (i as f32 + 0.5) * std::f32::consts::TAU / 8.;
                v(a.cos() * 3.0, top, a.sin() * 3.0)
            })
            .collect();
        prism(&mut b.body, &base, v(0.4, 8.5, 0.), 0.5, roof, SOOT);
        fire(&mut b.glow, v(0.4, top + 8.5, 0.), 3.0);
        return;
    }
    let spire_h = 18.0;
    spire(&mut b.body, v(0., top, 0.), 6.0, spire_h, Vec3::ZERO, roof);
    // Lucarnes in the spire's foot.
    for out in [-Vec3::Z, Vec3::Z, -Vec3::X, Vec3::X] {
        lancet(
            &mut b.glow,
            v(0., top + 0.8, 0.) + out * 2.45,
            out,
            0.7,
            1.5,
            GLASS_AMBER,
        );
    }
    lamp(&mut b.glow, v(0., top + spire_h + 0.3, 0.), 0.9, LAMP);
}

/// The apse closing the choir, and the two furnace stacks rising behind it.
fn apse_and_stacks(b: &mut Build, look: &Look) {
    let (wall, roof) = (look.paint(STONE), look.paint(SLATE));
    let c = CHOIR.1;
    tier(
        &mut b.body,
        v(0., FLOOR, c),
        v(9.1, AISLE - FLOOR, 7.0),
        1.0,
        wall,
        look.paint(RUST_DARK),
    );
    tier(
        &mut b.body,
        v(0., AISLE, c),
        v(5.9, EAVES - AISLE, 5.0),
        1.0,
        wall,
        roof,
    );
    tier(
        &mut b.body,
        v(0., EAVES, c),
        v(6.2, 3.6, 5.6),
        0.12,
        roof,
        roof,
    );
    for (dx, dz) in [
        (0f32, 1.),
        (FRAC_1_SQRT_2, FRAC_1_SQRT_2),
        (-FRAC_1_SQRT_2, FRAC_1_SQRT_2),
    ] {
        let out = v(dx, 0., dz);
        lancets(
            b,
            v(0., 14.8, c) + v(dx * 2.6, 0., dz * 2.3),
            Vec3::ZERO,
            out,
            1,
            1.0,
            3.4,
            look,
        );
        lancets(
            b,
            v(0., 11.0, c) + v(dx * 4.1, 0., dz * 3.2),
            Vec3::ZERO,
            out,
            1,
            0.9,
            2.0,
            look,
        );
    }
    for (j, s) in [-1f32, 1.].into_iter().enumerate() {
        let foot = v(s * 2.1, FLOOR, 15.4);
        let h = if look.stage == 2 && j == 1 { 9.0 } else { 22.0 };
        if look.stage == 1 && j == 0 {
            leaning_stack(b, foot, v(-2.6, 19.0, 3.0), look);
            continue;
        }
        stack(
            &mut b.body,
            foot,
            h,
            1.05,
            look.paint(HULL),
            look.paint(RUST),
        );
        disc(
            &mut b.glow,
            foot + Vec3::Y * (h + 0.04),
            Vec3::Y,
            0.8,
            8,
            FURNACE,
            FURNACE,
        );
        if h < 20. {
            fire(&mut b.glow, foot + Vec3::Y * h, 2.0);
        }
    }
}

/// A stack knocked askew, leaning along `rise` from `foot`, its throat still burning.
fn leaning_stack(b: &mut Build, foot: Vec3, rise: Vec3, look: &Look) {
    let top = foot + rise;
    let band = foot + rise * 0.8;
    tube(&mut b.body, foot, band, 1.1, 1.05, look.paint(HULL));
    tube(
        &mut b.body,
        band,
        band + rise * 0.1,
        1.05,
        1.05,
        look.paint(RUST),
    );
    tube(
        &mut b.body,
        band + rise * 0.1,
        top,
        1.05,
        1.02,
        look.paint(HULL),
    );
    disc(
        &mut b.glow,
        top + rise.normalize() * 0.04,
        rise,
        0.8,
        8,
        FURNACE,
        FURNACE,
    );
    fire(&mut b.glow, foot + Vec3::Y * 0.2, 1.8);
}

// ---------------------------------------------------------------------------------
// Mortars.

/// The stepped terraces astern that carry six of her mortars, hazard-striped.
fn mortar_terraces(b: &mut Build, look: &Look) {
    let wall = look.paint(PLATE);
    let top = look.paint(DECK);
    for (z0, z1, h, x1) in [
        (21.4f32, 26.0f32, 2.6f32, 7.3f32),
        (26.0, 30.8, 1.6, 7.3),
        (30.8, 34.6, 0.6, 7.0),
    ] {
        for s in [-1f32, 1.] {
            let (xa, xb) = (s * 3.7, s * x1);
            block(
                &mut b.body,
                v(xa.min(xb), D, z0),
                v(xa.max(xb), D + h, z1),
                wall,
                top,
            );
            stripes(
                &mut b.body,
                [
                    v(xa, D, z0 + 0.1),
                    v(xa, D, z1 - 0.1),
                    v(xa, D + (h - 0.12).min(1.0), z1 - 0.1),
                    v(xa, D + (h - 0.12).min(1.0), z0 + 0.1),
                ],
                v(-s, 0., 0.),
                6,
                0.5,
                HAZARD,
                HAZARD_DARK,
            );
        }
    }
}

/// A fat mortar whose mouth is at `mouth`: an armoured well collar, a squat barrel
/// flaring to its breech, a muzzle swell, and a throat glowing with the next charge.
fn mortar(b: &mut Build, mouth: Vec3, h: f32, r: f32, look: &Look) {
    let foot = mouth - Vec3::Y * h;
    let (rb, rm) = (r * 1.12, r * 0.74);
    let well = r * 1.25 + 0.1;
    let iron = look.paint(IRON);
    // The well: a squat collar banded in hazard paint.
    tube(
        &mut b.body,
        foot,
        foot + Vec3::Y * 0.9,
        well,
        well - 0.06,
        iron,
    );
    hazard_band(&mut b.body, foot + Vec3::Y * 0.2, well + 0.03, 0.45);
    ring(
        &mut b.body,
        foot + Vec3::Y * 0.65,
        Vec3::Y,
        well - 0.2,
        well + 0.04,
        HAZARD_DARK,
    );
    // The barrel, open at the mouth.
    tube(
        &mut b.body,
        mouth - Vec3::Y * 0.06,
        foot + Vec3::Y * 0.5,
        rm,
        rb,
        look.paint(PLATE),
    );
    let t = 0.42;
    let y = foot + Vec3::Y * (h * t);
    drum(
        &mut b.body,
        y,
        y + Vec3::Y * 0.45,
        rb + (rm - rb) * t + 0.12,
        look.paint(RUST),
    );
    drum(
        &mut b.body,
        mouth - Vec3::Y * 0.7,
        mouth - Vec3::Y * 0.05,
        rm * 1.2,
        iron,
    );
    // The throat: a glowing charge ringed by heat.
    ring(
        &mut b.glow,
        mouth - Vec3::Y * 0.04,
        Vec3::Y,
        rm * 0.86,
        rm * 1.2,
        FURNACE,
    );
    disc(
        &mut b.glow,
        mouth - Vec3::Y * 0.03,
        Vec3::Y,
        rm * 0.86,
        12,
        GLASS_RED,
        FURNACE,
    );
    disc(
        &mut b.glow,
        mouth - Vec3::Y * 0.01,
        Vec3::Y,
        rm * 0.5,
        8,
        WINDOW,
        WINDOW,
    );
}

/// A ring of hazard stripes round a vertical drum: `r` round, `h` high from `foot`.
fn hazard_band(m: &mut Facets, foot: Vec3, r: f32, h: f32) {
    for i in 0..12 {
        let (a, c) = (
            i as f32 * std::f32::consts::TAU / 12.,
            (i + 1) as f32 * std::f32::consts::TAU / 12.,
        );
        let (p, q) = (v(a.cos(), 0., a.sin()) * r, v(c.cos(), 0., c.sin()) * r);
        let out = (p + q).normalize();
        let color = if i % 2 == 0 { HAZARD } else { HAZARD_DARK };
        face(
            m,
            &[
                foot + p,
                foot + q,
                foot + q + Vec3::Y * h,
                foot + p + Vec3::Y * h,
            ],
            out,
            color,
        );
    }
}

// ---------------------------------------------------------------------------------
// Damage.

/// Fires in the breaks, and wreckage lying where the roofs were.
fn damage(b: &mut Build, look: &Look) {
    if look.stage == 1 {
        fire(&mut b.glow, v(1.2, RIDGE - 1.5, -9.0), 2.8);
        fire(&mut b.glow, v(-0.8, RIDGE - 1.2, 7.0), 2.4);
        fire(&mut b.glow, v(-6.2, 16.4, 1.6), 2.2);
        fire(&mut b.glow, v(3.9, AISLE, -6.0), 1.8);
        fire(&mut b.glow, v(-6.0, D + 1.6, 30.0), 1.6);
        return;
    }
    // The nave roof is gone: its floor burns between the broken clerestory walls.
    for (x, z, s) in [(-1.0, -11.0, 3.0), (1.2, -7.6, 3.6), (-0.6, -4.6, 2.6)] {
        fire(&mut b.glow, v(x, EAVES, z), s);
    }
    for (x, z, h, lean) in [(-2.0, -9.5, 3.0, 0.8), (1.5, -6.0, 2.2, -0.6)] {
        strut(
            &mut b.body,
            v(x, EAVES, z),
            v(x + lean, EAVES + h, z + 0.6),
            0.5,
            SOOT,
        );
    }
    fire(&mut b.glow, v(6.2, 16.4, -1.4), 2.4);
    fire(&mut b.glow, v(-3.6, AISLE, 9.0), 2.2);
    fire(&mut b.glow, v(5.8, D + 1.6, 30.0), 1.8);
    fire(&mut b.glow, v(0.0, D, -20.0), 1.6);
}
