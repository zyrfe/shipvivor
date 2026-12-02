//! The Lantern: a spotting flagship built round a banded iron lighthouse, its huge
//! searchlight hunting the player while her bridge rangefinder calls the guns down.
use super::kit::*;

pub const FRAME: &Frame = &PARLIAMENT;

/// Her deck height.
const D: f32 = 4.1;

/// Where the searchlight's pivot sits on her: the trunnion axis atop the lighthouse.
pub const LIGHT_MOUNT: Vec3 = Vec3::new(0.0, PEDESTAL + 3.8 * K, 0.0);

/// The centre of the searchlight's lens in the head's own space (it faces -z).
pub const LENS: Vec3 = Vec3::new(0.0, 0.0, -2.42 * K);

/// The head's scale: it is laid out at unit size and drawn this much larger.
const K: f32 = 1.3;

/// Draw the head in place on her, to check it against the tower.
const PREVIEW_LIGHT: bool = false;

/// The top of the lighthouse gallery, and of the pedestal the head turns on.
const GALLERY: f32 = 36.0;
const PEDESTAL: f32 = 38.6;

/// Searchlight glass: the bright beam colour and a dimmer ring between the prisms.
const LENS_DIM: Color = Color::srgb_u8(236, 214, 150);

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
            dark: [0.15, 0.5, 0.85][usize::from(stage.min(2))],
        }
    }
    fn paint(&self, c: Color) -> Color {
        scorched(c, self.burn)
    }
}

pub fn build(b: &mut Build, stage: u8) {
    let look = Look::new(stage);
    hull_and_lights(b, &look);
    lighthouse(b, &look);
    gallery(b, &look);
    bridge(b, &look);
    rangefinder(b, &look);
    aft_house(b, &look);
    radio_mast(b, &look);
    guys(b, &look);
    if stage >= 1 {
        damage(b, &look);
    }
    if PREVIEW_LIGHT {
        head(b, stage, LIGHT_MOUNT, -0.6);
    }
}

/// The searchlight head, swivelled by the game: its origin is the pivot (the trunnion
/// axis) and its lens faces -z. Its yoke and turntable hang below the pivot down to the
/// pedestal top.
pub fn light(b: &mut Build, stage: u8) {
    head(b, stage, Vec3::ZERO, 0.);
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

/// A flat disc of `n` wedges about `centre` facing `out`.
fn disc(m: &mut Facets, centre: Vec3, out: Vec3, r: f32, n: usize, color: Color) {
    ring(m, centre, out, 0., r, n, color);
}

/// A flat ring of `n` segments from `r0` to `r1` about `centre`, facing `out`.
fn ring(m: &mut Facets, centre: Vec3, out: Vec3, r0: f32, r1: f32, n: usize, color: Color) {
    let out = out.normalize();
    let u = if out.y.abs() > 0.9 {
        Vec3::X
    } else {
        Vec3::Y.cross(out).normalize()
    };
    let w = out.cross(u);
    for i in 0..n {
        let (a, b) = (
            i as f32 * std::f32::consts::TAU / n as f32,
            (i + 1) as f32 * std::f32::consts::TAU / n as f32,
        );
        let (da, db) = (u * a.cos() + w * a.sin(), u * b.cos() + w * b.sin());
        if r0 <= 0. {
            face(m, &[centre, centre + da * r1, centre + db * r1], out, color);
        } else {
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
}

/// A regular `sides`-gon of radius `r` at height `y` about the vertical axis at `c`.
fn polygon(c: Vec3, y: f32, r: f32, sides: usize) -> Vec<Vec3> {
    (0..sides)
        .map(|i| {
            let a = i as f32 * std::f32::consts::TAU / sides as f32;
            v(c.x + a.cos() * r, y, c.z + a.sin() * r)
        })
        .collect()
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
        prism(glow, &inner, Vec3::Y * h * 0.6, 0.02, WINDOW, WINDOW);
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

fn hull_and_lights(b: &mut Build, look: &Look) {
    let paint = HullPaint {
        bottom: ANTIFOUL,
        boot: BOOT,
        sides: look.paint(HULL),
        deck: look.paint(DECK),
    };
    hull(&mut b.body, &outline(FRAME), 3., D, 1.04, &paint);
    // A row of lit scuttles down each flank, tilted to catch the eye from above.
    for k in 0..30 {
        let z = -31. + k as f32 * 2.2;
        let hb = half_beam(z) * 1.04 + 0.12;
        for s in [-1f32, 1.] {
            let seed = k as u32 * 7 + if s > 0. { 3 } else { 0 };
            if hash(seed + 400) < look.dark {
                continue;
            }
            let at = |y: f32, dz: f32| v(s * (hb + 0.03 * (D - y)), y, z + dz);
            face(
                &mut b.glow,
                &[at(2.2, -0.35), at(2.2, 0.35), at(2.8, 0.35), at(2.8, -0.35)],
                v(s, 0.05, 0.),
                WINDOW,
            );
        }
    }
    // Hazard stripes on the foredeck and a red lamp on the jack staff.
    stripes(
        &mut b.body,
        [
            v(-1.8, D + 0.02, -36.),
            v(1.8, D + 0.02, -36.),
            v(1.8, D + 0.02, -37.4),
            v(-1.8, D + 0.02, -37.4),
        ],
        Vec3::Y,
        7,
        0.6,
        HAZARD,
        HAZARD_DARK,
    );
    strut(
        &mut b.body,
        v(0., D, -40.6),
        v(0., D + 4.5, -40.6),
        0.15,
        look.paint(IRON),
    );
    lamp(&mut b.glow, v(0., D + 4.7, -40.6), 0.6, LAMP);
}

// ---------------------------------------------------------------------------------
// The lighthouse.

/// The tower's radius at height `y`.
fn tower_r(y: f32) -> f32 {
    3.15 - 0.75 * (y - D) / (GALLERY - D)
}

/// The banded iron lighthouse, its flared fins and a spiral of lit windows.
fn lighthouse(b: &mut Build, look: &Look) {
    let bands = [
        (D, 8.0, HULL),
        (8.0, 11.0, CRIMSON),
        (11.0, 19.0, PLATE),
        (19.0, 22.0, CRIMSON),
        (22.0, 30.0, PLATE),
        (30.0, 33.0, CRIMSON),
        (33.0, GALLERY, PLATE),
    ];
    for (y0, y1, color) in bands {
        let base = polygon(Vec3::ZERO, y0, tower_r(y0), 12);
        prism(
            &mut b.body,
            &base,
            Vec3::Y * (y1 - y0),
            tower_r(y1) / tower_r(y0),
            look.paint(color),
            look.paint(IRON),
        );
    }
    // Rivet rings at the band joints.
    for y in [8.0, 11.0, 19.0, 22.0, 30.0, 33.0] {
        let base = polygon(Vec3::ZERO, y - 0.15, tower_r(y) + 0.12, 12);
        prism(
            &mut b.body,
            &base,
            Vec3::Y * 0.3,
            1.0,
            look.paint(PLATE),
            look.paint(PLATE),
        );
    }
    fins(b, look);
    // A spiral of windows climbing the stair inside.
    for k in 0..26 {
        let y = 12.0 + k as f32 * 0.85;
        if (19.0..22.4).contains(&y) || (30.0..33.4).contains(&y) || hash(k * 13 + 5) < look.dark {
            continue;
        }
        let i = (k * 5) % 12;
        let a = (i as f32 + 0.5) * std::f32::consts::TAU / 12.;
        let out = v(a.cos(), 0., a.sin());
        let r = tower_r(y + 0.4) * (std::f32::consts::PI / 12.).cos() + 0.06;
        let side = v(-a.sin(), 0., a.cos()) * 0.35;
        let c = out * r;
        face(
            &mut b.glow,
            &[
                c - side + v(0., y, 0.),
                c + side + v(0., y, 0.),
                c + side + v(0., y + 0.9, 0.),
                c - side + v(0., y + 0.9, 0.),
            ],
            out,
            WINDOW,
        );
    }
    // A door at her foot, and the lamp of the lower watch.
    for s in [-1f32, 1.] {
        face(
            &mut b.glow,
            &[
                v(-0.6, D, s * 3.2),
                v(0.6, D, s * 3.2),
                v(0.6, D + 2.2, s * 3.18),
                v(-0.6, D + 2.2, s * 3.18),
            ],
            v(0., 0., s),
            WINDOW,
        );
    }
}

/// Buttress fins flaring the tower's foot: two along the spine, two athwartships.
fn fins(b: &mut Build, look: &Look) {
    let iron = look.paint(PLATE);
    for s in [-1f32, 1.] {
        let fore = [
            v(-0.4, D, s * 2.8),
            v(-0.4, D, s * 10.5),
            v(-0.4, D + 1.4, s * 10.5),
            v(-0.4, 15.0, s * 2.6),
        ];
        plate_prism(&mut b.body, &fore, v(0.8, 0., 0.), iron);
        let side = [
            v(s * 2.8, D, -0.4),
            v(s * 4.6, D, -0.4),
            v(s * 4.6, D + 1.2, -0.4),
            v(s * 2.7, 12.0, -0.4),
        ];
        plate_prism(&mut b.body, &side, v(0., 0., 0.8), iron);
        stripes(
            &mut b.body,
            [
                v(s * 4.62, D, -0.4),
                v(s * 4.62, D, 0.4),
                v(s * 4.62, D + 1.2, 0.4),
                v(s * 4.62, D + 1.2, -0.4),
            ],
            v(s, 0., 0.),
            3,
            0.4,
            HAZARD,
            HAZARD_DARK,
        );
    }
}

/// A flat plate cut to the outline `base` and thickened by `rise`, closed both sides.
fn plate_prism(m: &mut Facets, base: &[Vec3], rise: Vec3, color: Color) {
    prism(m, base, rise, 1.0, color, color);
    face(m, base, -rise, color);
}

/// The gallery round the lamp room: a platform on brackets, a railing, red lamps, and
/// the windowed pedestal the head turns on.
fn gallery(b: &mut Build, look: &Look) {
    let plate = look.paint(PLATE);
    let iron = look.paint(IRON);
    let deck = polygon(Vec3::ZERO, GALLERY, 4.5, 16);
    prism(
        &mut b.body,
        &deck,
        Vec3::Y * 0.6,
        1.0,
        plate,
        look.paint(DECK),
    );
    ring(
        &mut b.body,
        v(0., GALLERY + 0.01, 0.),
        -Vec3::Y,
        tower_r(GALLERY) - 0.2,
        4.42,
        16,
        iron,
    );
    for k in 0..8 {
        let a = k as f32 * std::f32::consts::TAU / 8.;
        let d = v(a.cos(), 0., a.sin());
        strut(
            &mut b.body,
            d * (tower_r(32.5) - 0.1) + Vec3::Y * 32.5,
            d * 4.2 + Vec3::Y * (GALLERY - 0.05),
            0.35,
            iron,
        );
    }
    if look.stage < 2 {
        let mut rail_pts = polygon(Vec3::ZERO, GALLERY + 0.6, 4.35, 16);
        rail_pts.push(rail_pts[0]);
        rail(&mut b.body, &rail_pts, 1.0, look.paint(HAZARD));
    }
    for k in 0..8 {
        if look.stage >= 1 && k % 3 == 1 {
            continue;
        }
        let a = (k as f32 + 0.5) * std::f32::consts::TAU / 8.;
        lamp(
            &mut b.glow,
            v(a.cos() * 4.35, GALLERY + 1.9, a.sin() * 4.35),
            0.55,
            LAMP,
        );
    }
    // The lamp room: a drum ringed with windows, and the turntable seat on top.
    let room = polygon(Vec3::ZERO, GALLERY + 0.6, 2.6, 12);
    prism(
        &mut b.body,
        &room,
        Vec3::Y * (PEDESTAL - GALLERY - 0.6),
        1.0,
        iron,
        plate,
    );
    for i in 0..12 {
        if i % 2 == 1 {
            continue;
        }
        let a = (i as f32 + 0.5) * std::f32::consts::TAU / 12.;
        let out = v(a.cos(), 0., a.sin());
        let c = out * (2.6 * (std::f32::consts::PI / 12.).cos() + 0.05);
        let side = v(-a.sin(), 0., a.cos()) * 0.45;
        let (y0, y1) = (GALLERY + 1.0, PEDESTAL - 0.5);
        face(
            &mut b.glow,
            &[
                c - side + Vec3::Y * y0,
                c + side + Vec3::Y * y0,
                c + side + Vec3::Y * y1,
                c - side + Vec3::Y * y1,
            ],
            out,
            SEARCH,
        );
    }
}

// ---------------------------------------------------------------------------------
// The spotting works about the tower.

/// The forward spine and the bridge raised over the guns, with its wheelhouse.
fn bridge(b: &mut Build, look: &Look) {
    let (wall, roof) = (look.paint(PLATE), look.paint(HULL));
    house(
        b,
        v(-1.5, D, -24.0),
        v(1.5, 10.6, -3.0),
        wall,
        roof,
        2,
        look.dark,
    );
    if look.stage == 2 {
        solid(
            &mut b.body,
            v(-3.4, 10.6, -14.5),
            v(3.4, 12.4, -7.5),
            wall,
            look.paint(SOOT),
        );
        return;
    }
    solid(
        &mut b.body,
        v(-3.4, 10.6, -14.5),
        v(3.4, 14.6, -7.5),
        wall,
        roof,
    );
    window_band(b, v(-3.4, 12.2, -14.5), v(3.4, 13.6, -14.5), -Vec3::Z, look);
    for s in [-1f32, 1.] {
        window_band(
            b,
            v(s * 3.4, 12.2, -14.5),
            v(s * 3.4, 13.6, -7.5),
            v(s, 0., 0.),
            look,
        );
        searchlamp(
            b,
            v(s * 3.0, 14.6, -13.6),
            v(s * 0.5, -0.15, -1.),
            0.7,
            look,
        );
    }
    house(
        b,
        v(-2.6, 14.6, -13.0),
        v(2.6, 17.0, -9.0),
        wall,
        roof,
        1,
        look.dark * 0.5,
    );
    window_band(b, v(-2.6, 15.6, -13.0), v(2.6, 16.5, -13.0), -Vec3::Z, look);
}

/// A continuous band of bridge glazing on a wall between the corners `lo` and `hi`,
/// facing `out`; once she is hurt only a scrap of it stays lit.
fn window_band(b: &mut Build, lo: Vec3, hi: Vec3, out: Vec3, look: &Look) {
    let lift = out.normalize() * 0.06;
    // Kept clear of the wall's corners, so no edge of it stands proud of them.
    let (z0, z1) = (lo.z.min(hi.z) + 0.2, lo.z.max(hi.z) - 0.2);
    let (x0, x1) = (lo.x.min(hi.x) + 0.2, lo.x.max(hi.x) - 0.2);
    let pts = if out.x.abs() > 0.5 {
        [
            v(lo.x, lo.y, z0),
            v(lo.x, lo.y, z1),
            v(lo.x, hi.y, z1),
            v(lo.x, hi.y, z0),
        ]
    } else {
        [
            v(x0, lo.y, lo.z),
            v(x1, lo.y, lo.z),
            v(x1, hi.y, lo.z),
            v(x0, hi.y, lo.z),
        ]
    };
    let pts = pts.map(|p| p + lift);
    if look.stage == 0 {
        face(&mut b.glow, &pts, out, WINDOW);
    } else {
        face(&mut b.body, &pts, out, SOOT);
        let mid = (pts[0] + pts[2]) / 2.;
        let half = (pts[2] - pts[0]) * 0.25;
        face(
            &mut b.glow,
            &[
                mid - half,
                mid + v(half.x, -half.y, half.z),
                mid + half,
                mid + v(-half.x, half.y, -half.z),
            ]
            .map(|p| p + lift),
            out,
            WINDOW,
        );
    }
}

/// A small searchlight of the lower watch: a drum `r` round aimed along `aim`.
fn searchlamp(b: &mut Build, foot: Vec3, aim: Vec3, r: f32, look: &Look) {
    let aim = aim.normalize();
    let centre = foot + Vec3::Y * (r + 0.5);
    strut(&mut b.body, foot, centre, 0.3, look.paint(IRON));
    drum(
        &mut b.body,
        centre - aim * r * 0.8,
        centre + aim * r * 0.8,
        r,
        look.paint(IRON),
    );
    disc(
        &mut b.glow,
        centre + aim * (r * 0.8 + 0.03),
        aim,
        r * 0.85,
        12,
        SEARCH,
    );
}

/// The stereoscopic rangefinder spanning her bridge: a long arm with glowing eyes at
/// either end, which finds the range the searchlight holds.
fn rangefinder(b: &mut Build, look: &Look) {
    if look.stage == 2 {
        drum(
            &mut b.body,
            v(-4.6, 13.1, -10.4),
            v(-0.8, 13.0, -11.6),
            0.65,
            SOOT,
        );
        return;
    }
    let iron = look.paint(IRON);
    tube(
        &mut b.body,
        v(0., 17.0, -11.0),
        v(0., 17.9, -11.0),
        1.1,
        1.0,
        iron,
    );
    let (left, right) = if look.stage == 1 {
        (v(-8.2, 18.0, -11.0), v(4.6, 17.0, -10.2))
    } else {
        (v(-8.6, 18.4, -11.0), v(8.6, 18.4, -11.0))
    };
    let centre = v(0., 18.4, -11.0);
    drum(&mut b.body, centre, left, 0.65, look.paint(PLATE));
    drum(&mut b.body, centre, right, 0.65, look.paint(PLATE));
    slab(
        &mut b.body,
        v(0., 17.9, -11.0),
        v(3.0, 1.4, 2.2),
        look.paint(PLATE),
        iron,
    );
    for end in [left, right] {
        let out = (end - centre).normalize();
        tube(
            &mut b.body,
            end - out * 0.7,
            end + out * 0.1,
            0.62,
            0.85,
            iron,
        );
        disc(&mut b.glow, end + out * 0.13, out, 0.6, 10, SEARCH);
        // Hazard paint on the arm's tips.
        drum(&mut b.body, end - out * 1.6, end - out * 0.4, 0.66, HAZARD);
    }
    lamp(&mut b.glow, v(0., 19.4, -11.0), 0.6, LAMP);
}

/// The aft spine and deckhouse, with her funnel.
fn aft_house(b: &mut Build, look: &Look) {
    let (wall, roof) = (look.paint(PLATE), look.paint(HULL));
    house(
        b,
        v(-1.5, D, 3.0),
        v(1.5, 10.6, 19.0),
        wall,
        roof,
        2,
        look.dark,
    );
    let top = if look.stage == 2 { 12.0 } else { 14.2 };
    solid(
        &mut b.body,
        v(-3.4, 10.6, 6.0),
        v(3.4, top, 15.0),
        wall,
        roof,
    );
    if look.stage < 2 {
        for s in [-1f32, 1.] {
            window_band(
                b,
                v(s * 3.4, 12.0, 6.6),
                v(s * 3.4, 13.1, 14.4),
                v(s, 0., 0.),
                look,
            );
            searchlamp(b, v(s * 2.8, 14.2, 14.2), v(s * 0.6, -0.1, 1.), 0.6, look);
        }
    }
    let h = if look.stage == 2 { 4.0 } else { 12.0 };
    stack(
        &mut b.body,
        v(0., top, 9.0),
        h,
        1.55,
        look.paint(HULL),
        look.paint(CRIMSON),
    );
    if look.stage == 2 {
        fire(&mut b.glow, v(0., top + h, 9.0), 2.4);
    }
}

/// The radio mast abaft the funnel, with a signal yard of lamps.
fn radio_mast(b: &mut Build, look: &Look) {
    let iron = look.paint(IRON);
    let foot = v(0., 14.2, 13.4);
    if look.stage == 2 {
        // Brought down across the deckhouse.
        lattice(
            &mut b.body,
            v(0., 12.0, 13.4),
            v(5.6, 10.8, 24.0),
            1.0,
            SOOT,
        );
        return;
    }
    let lean = if look.stage == 1 {
        v(2.9, 0., 1.6)
    } else {
        Vec3::ZERO
    };
    let top = foot + Vec3::Y * 17.0 + lean;
    lattice(&mut b.body, foot, top, 1.1, iron);
    let yard = foot + (top - foot) * 0.82;
    strut(
        &mut b.body,
        yard - Vec3::X * 4.2,
        yard + Vec3::X * 4.2,
        0.22,
        iron,
    );
    for (k, x) in [-4.0f32, -2.0, 2.0, 4.0].into_iter().enumerate() {
        let color = if k % 2 == 0 { LAMP } else { WINDOW };
        lamp(&mut b.glow, yard + v(x, -0.4, 0.), 0.55, color);
    }
    lamp(&mut b.glow, top + Vec3::Y * 0.3, 0.7, LAMP);
}

/// Stays from the tower down to the stem, strung with lamps.
fn guys(b: &mut Build, look: &Look) {
    let iron = look.paint(IRON);
    for s in [-1f32, 1.] {
        let (hi, lo) = (v(s * 0.8, 31.0, -2.2), v(s * 0.8, D + 0.5, -25.6));
        if look.stage == 2 && s > 0. {
            strut(&mut b.body, lo, lo + (hi - lo) * 0.3, 0.12, iron);
            continue;
        }
        strut(&mut b.body, hi, lo, 0.12, iron);
        for t in [0.25, 0.5, 0.75] {
            lamp(
                &mut b.glow,
                hi.lerp(lo, t) - Vec3::Y * 0.25,
                0.4,
                if s < 0. { LAMP } else { WINDOW },
            );
        }
    }
    slab(&mut b.body, v(0., D, -25.6), v(2.4, 0.7, 1.0), iron, iron);
}

// ---------------------------------------------------------------------------------
// The searchlight head.

/// Draws the head about `origin`, turned by `yaw` (radians, toward starboard), so the
/// forge can preview it in place; the game draws it at the origin unturned.
fn head(b: &mut Build, stage: u8, origin: Vec3, yaw: f32) {
    let look = Look::new(stage);
    let (s, c) = yaw.sin_cos();
    // Laid out at unit scale and blown up by K about the pivot.
    let dir = |p: Vec3| v(p.x * c - p.z * s, p.y, p.x * s + p.z * c);
    let at = |p: Vec3| origin + dir(p * K);
    let body = &mut b.body;
    let (iron, plate) = (look.paint(IRON), look.paint(PLATE));
    // Turntable and yoke.
    drum(
        body,
        at(v(0., -3.8, 0.)),
        at(v(0., -3.2, 0.)),
        2.5 * K,
        iron,
    );
    hazard_ring(body, at(v(0., -3.75, 0.)), 2.56 * K, 0.4 * K);
    strut(
        body,
        at(v(-3.6, -3.25, 0.)),
        at(v(3.6, -3.25, 0.)),
        K,
        plate,
    );
    for x in [-3.6f32, 3.6] {
        strut(body, at(v(x, -3.4, 0.)), at(v(x, 0.4, 0.)), 0.8 * K, plate);
        drum(
            body,
            at(v(x * 0.82, 0., 0.)),
            at(v(x * 1.08, 0., 0.)),
            0.7 * K,
            iron,
        );
    }
    // The barrel: a great drum with a tapered lamp house behind, hooped in iron.
    drum(
        body,
        at(v(0., 0., -2.1)),
        at(v(0., 0., 1.9)),
        3.0 * K,
        plate,
    );
    tube(
        body,
        at(v(0., 0., 1.9)),
        at(v(0., 0., 3.6)),
        3.0 * K,
        1.7 * K,
        iron,
    );
    for z in [-1.3f32, 1.1] {
        drum(
            body,
            at(v(0., 0., z)),
            at(v(0., 0., z + 0.35)),
            3.15 * K,
            iron,
        );
    }
    // Cooling fins and a vent on her back.
    for k in 0..5 {
        let z = -0.6 + k as f32 * 0.55;
        let bent = look.stage == 2 && k % 2 == 0;
        let tip = if bent {
            v(0.9, 3.9, z + 0.3)
        } else {
            v(0., 4.0, z)
        };
        strut(body, at(v(0., 2.8, z)), at(tip), 0.18 * K, iron);
        strut(
            body,
            at(v(-1.2, 2.5, z)),
            at(v(-1.6, 3.6, z)),
            0.18 * K,
            iron,
        );
        strut(body, at(v(1.2, 2.5, z)), at(v(1.6, 3.6, z)), 0.18 * K, iron);
    }
    tube(
        body,
        at(v(0., 1.6, 2.8)),
        at(v(0., 4.4, 3.0)),
        0.55 * K,
        0.5 * K,
        iron,
    );
    // The bezel.
    let f = dir(-Vec3::Z);
    drum(
        body,
        at(v(0., 0., -2.35)),
        at(v(0., 0., -2.1)),
        3.25 * K,
        look.paint(BRASS),
    );
    // A spider of struts carrying the lamp's reflector, and cracks once she is hurt.
    let lens = LENS / K;
    for k in 0..4 {
        let a = k as f32 * std::f32::consts::FRAC_PI_2 + std::f32::consts::FRAC_PI_4;
        let d = v(a.cos(), a.sin(), 0.);
        strut(
            body,
            at(lens + d * 0.55 - Vec3::Z * 0.08),
            at(lens + d * 2.75 - Vec3::Z * 0.08),
            0.12 * K,
            iron,
        );
    }
    if stage >= 1 {
        for (p, q) in [
            (v(-1.9, 1.2, 0.), v(-0.3, -0.4, 0.)),
            (v(-0.3, -0.4, 0.), v(0.6, -2.1, 0.)),
        ] {
            strut(
                body,
                at(lens + p - Vec3::Z * 0.06),
                at(lens + q - Vec3::Z * 0.06),
                0.1 * K,
                SOOT,
            );
        }
    }
    // The lens: bright glass ringed by the prisms, a hot core at its heart.
    let glow = &mut b.glow;
    let centre = at(lens);
    disc(glow, centre, f, 2.75 * K, 16, SEARCH);
    for (r0, r1) in [(0.85, 1.0), (1.65, 1.8), (2.35, 2.5)] {
        ring(glow, centre + f * 0.02, f, r0 * K, r1 * K, 16, LENS_DIM);
    }
    disc(glow, centre + f * 0.03, f, 0.5 * K, 8, WINDOW);
    lamp(glow, at(v(0., 4.7, 3.0)), 0.6, LAMP);
    if stage == 2 {
        fire(glow, at(v(-1.6, 3.0, 1.6)), 1.8);
    }
}

/// A ring of hazard stripes round a vertical drum: `r` round, `h` high from `foot`.
fn hazard_ring(m: &mut Facets, foot: Vec3, r: f32, h: f32) {
    for i in 0..16 {
        let (a, c) = (
            i as f32 * std::f32::consts::TAU / 16.,
            (i + 1) as f32 * std::f32::consts::TAU / 16.,
        );
        let (p, q) = (v(a.cos(), 0., a.sin()) * r, v(c.cos(), 0., c.sin()) * r);
        let color = if i % 2 == 0 { HAZARD } else { HAZARD_DARK };
        face(
            m,
            &[
                foot + p,
                foot + q,
                foot + q + Vec3::Y * h,
                foot + p + Vec3::Y * h,
            ],
            (p + q).normalize(),
            color,
        );
    }
    ring(m, foot + Vec3::Y * h, Vec3::Y, r - 0.3, r, 16, HAZARD_DARK);
}

// ---------------------------------------------------------------------------------
// Damage.

/// Fires in the breaks and holes burnt through the tower plating.
fn damage(b: &mut Build, look: &Look) {
    // Holes burnt through the plating, each on one face of the tower: (face, height, size).
    let holes: &[(usize, f32, f32)] = if look.stage == 1 {
        &[(2, 16.0, 1.6), (6, 26.0, 1.4)]
    } else {
        &[
            (2, 16.0, 2.4),
            (6, 26.0, 2.2),
            (4, 34.2, 1.6),
            (10, 13.0, 2.0),
        ]
    };
    for &(i, y, size) in holes {
        let a = (i as f32 + 0.5) * std::f32::consts::TAU / 12.;
        let out = v(a.cos(), 0., a.sin());
        let r = tower_r(y + size * 0.6) * (std::f32::consts::PI / 12.).cos() + 0.04;
        let c = out * r + Vec3::Y * y;
        let side = v(-a.sin(), 0., a.cos()) * 0.4;
        let up = Vec3::Y * size * 0.6;
        face(
            &mut b.body,
            &[c - side - up, c + side - up, c + side + up, c - side + up],
            out,
            SOOT,
        );
        let lift = out * 0.03;
        face(
            &mut b.glow,
            &[
                c - side * 0.7 + lift,
                c - up * 0.8 + lift,
                c + side * 0.7 + lift,
                c + up * 0.8 + lift,
            ],
            out,
            FURNACE,
        );
    }
    if look.stage == 1 {
        fire(&mut b.glow, v(1.0, 14.6, -9.0), 2.8);
        fire(&mut b.glow, v(-2.0, 14.2, 11.5), 2.6);
        fire(&mut b.glow, v(2.6, GALLERY + 0.6, 2.0), 1.6);
        fire(&mut b.glow, v(-5.0, D, 24.0), 1.8);
        return;
    }
    fire(&mut b.glow, v(0.0, 12.4, -11.0), 3.2);
    fire(&mut b.glow, v(-2.0, 12.4, -8.5), 2.4);
    fire(&mut b.glow, v(-1.4, 12.0, 12.0), 2.8);
    fire(&mut b.glow, v(2.2, 12.0, 7.0), 2.0);
    fire(&mut b.glow, v(-4.6, D, 25.0), 1.8);
    fire(&mut b.glow, v(0.0, D, -21.0), 1.6);
}
