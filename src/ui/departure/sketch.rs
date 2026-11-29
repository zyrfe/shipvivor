//! The sketch of a patrol's waters on its strip, inked as a sea chart would ink them:
//! the depth by its contours and a scatter of soundings, the set of the current, the
//! water the shore guns reach, the lights and runways, and her course from the mouth of
//! the channel up to the heavy yard at its head, turned so she sails up the sketch.
//!
//! The sea has no charted bottom of its own. The depth is laid off from the nearest
//! shore, shoaling toward the land as the surf the sea draws there does.
use glam::Vec2;
use shipvivor_encounter::{Battle, Chart, ISLAND_RADIUS, LandmarkKind, MAX_CURRENT};
use tiny_skia::{
    BlendMode, FillRule, LineCap, LineJoin, Mask, Paint, Path, PathBuilder, Pixmap, PixmapPaint,
    Stroke, StrokeDash, Transform,
};

/// Pixels across and down the sketch, drawn at about twice the size it shows at, so it
/// stays crisp on a large screen.
pub const SKETCH: (u32, u32) = (640, 720);

type Ink = [u8; 4];
/// Open water, deeper than the last contour.
const DEEP: Ink = [212, 232, 224, 255];
/// The contours, from the deepest in: fathoms, and the tint of the water inside them.
const BANDS: [(f32, Ink); 3] = [
    (20., [194, 222, 213, 255]),
    (10., [176, 211, 203, 255]),
    (5., [157, 199, 193, 255]),
];
const CONTOUR: Ink = [22, 75, 80, 90];
const SHORE: Ink = [22, 75, 80, 255];
const LAND: Ink = [238, 237, 211, 255];
const AIRSTRIP: Ink = [214, 204, 172, 255];
const RUNWAY: Ink = [92, 88, 74, 255];
const PENCIL: Ink = [147, 55, 41, 255];
const BASE: Ink = [158, 26, 34, 255];
/// The lights' flares, in the magenta of a printed chart.
const FLARE: Ink = [192, 46, 142, 230];
/// The set of the current.
const SET: Ink = [30, 88, 112, 220];

/// Pixels between the cells the current is sampled in, and the slowest water marked.
const SET_CELL: f32 = 104.;
const SET_SLOWEST: f32 = 0.18;
/// Pixels between the cells a sounding may stand in, and the most a sketch carries.
const SOUNDING_CELL: f32 = 84.;
const SOUNDINGS: usize = 14;

/// A depth figure on the sketch: where it stands, as a share of the sketch across and
/// down, and the fathoms of water there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sounding {
    pub at: Vec2,
    pub fathoms: u32,
}

/// Fathoms of water `offing` metres out from the nearest shore.
fn fathoms(offing: f32) -> f32 {
    1. + 0.32 * offing.max(0.).powf(0.8)
}
/// Metres out from the shore the water reaches `depth` fathoms.
fn offing(depth: f32) -> f32 {
    ((depth - 1.) / 0.32).max(0.).powf(1.25)
}

fn paint(ink: Ink) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color_rgba8(ink[0], ink[1], ink[2], ink[3]);
    paint.anti_alias = true;
    paint
}

fn fill(pixmap: &mut Pixmap, path: &Path, ink: Ink) {
    pixmap.fill_path(
        path,
        &paint(ink),
        FillRule::Winding,
        Transform::identity(),
        None,
    );
}

fn stroke(pixmap: &mut Pixmap, path: &Path, ink: Ink, width: f32) {
    let line = Stroke {
        width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Default::default()
    };
    pixmap.stroke_path(path, &paint(ink), &line, Transform::identity(), None);
}

/// A number in [0, 1) from the chart's seed and a cell, the same every time.
fn hash(seed: u64, a: i32, b: i32, salt: u64) -> f32 {
    let mut z = seed
        ^ (a as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (b as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
        ^ salt.wrapping_mul(0x1656_67B1_9E37_79F9);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z >> 40) as f32 / (1u64 << 24) as f32
}

/// Pixels from `p` to the nearest point of a polyline.
fn off_line(p: Vec2, line: &[Vec2]) -> f32 {
    line.windows(2)
        .map(|leg| {
            let (a, b) = (leg[0], leg[1]);
            let ab = b - a;
            let t = ((p - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0., 1.);
            p.distance(a + ab * t)
        })
        .fold(f32::MAX, f32::min)
}

/// Sketch `chart`'s waters, and the soundings to print over them.
pub fn sketch(chart: &Chart) -> (Pixmap, Vec<Sounding>) {
    let (w, h) = (SKETCH.0 as f32, SKETCH.1 as f32);
    let mut pixmap = Pixmap::new(SKETCH.0, SKETCH.1).expect("a sketch has pixels");
    pixmap.fill(tiny_skia::Color::from_rgba8(
        DEEP[0], DEEP[1], DEEP[2], DEEP[3],
    ));
    // The sector as it is sailed: its bases' guns and rocks, and the current solved.
    let battle = Battle::for_chart(1., chart);

    // Turn the chart so the course runs from the bottom of the sketch to the top: from
    // her first mark to the base at the head of the channel.
    let start = chart.gates.first().copied().unwrap_or(Vec2::ZERO);
    let heavy = (chart.harbours.iter())
        .max_by_key(|h| (h.stage, h.works))
        .map(|h| h.pos);
    let head = heavy.unwrap_or(chart.gates.last().copied().unwrap_or(Vec2::Y));
    let along = (head - start).try_normalize().unwrap_or(Vec2::Y);
    let turn = Vec2::NEG_Y.rotate(Vec2::new(along.x, -along.y));
    let marks: Vec<Vec2> = (chart.gates.iter().copied())
        .chain(chart.harbours.iter().map(|h| h.pos))
        .map(|p| turn.rotate(p))
        .collect();
    let (lo, hi) = marks.iter().fold(
        (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)),
        |(lo, hi), &p| (lo.min(p), hi.max(p)),
    );
    let middle = (lo + hi) / 2.;
    // Sea room round the marks, so the shores show either side of the channel.
    let span = ((hi - lo) * 1.35).max(Vec2::splat(400.));
    let scale = (w / span.x).min(h / span.y);
    let centre = Vec2::new(w / 2., h / 2.);
    let at = |p: Vec2| (turn.rotate(p) - middle) * scale + centre;
    let back = Vec2::new(turn.x, -turn.y);
    let chart_at = |px: Vec2| back.rotate((px - centre) / scale + middle);
    let on_sketch = |v: Vec2| turn.rotate(v);

    // Every shore: the coast and islands, each base's island, and the rocks off a yard.
    let mut land: Vec<(Vec2, f32, Option<LandmarkKind>)> = (chart.coast.iter())
        .chain(&chart.islets)
        .map(|i| (i.pos, i.radius, Some(i.kind)))
        .collect();
    land.extend(chart.harbours.iter().map(|h| (h.pos, ISLAND_RADIUS, None)));
    for port in battle.ports() {
        land.extend(port.industrial_rocks().map(|(p, r, _)| (p, r, None)));
    }
    let offshore = |p: Vec2| {
        land.iter()
            .map(|&(c, r, _)| p.distance(c) - r)
            .fold(f32::MAX, f32::min)
    };
    let circles = |grow: f32, keep: &dyn Fn(Option<LandmarkKind>) -> bool| {
        let mut pb = PathBuilder::new();
        for &(c, r, _) in land.iter().filter(|l| keep(l.2)) {
            let (c, r) = (at(c), r * scale + grow);
            if r > 0.5 && c.x > -r && c.y > -r && c.x < w + r && c.y < h + r {
                pb.push_circle(c.x, c.y, r);
            }
        }
        pb.finish()
    };
    let all = |_: Option<LandmarkKind>| true;

    // The depth: each contour a thin line round the shoaler water inside it.
    for (depth, tint) in BANDS {
        let grow = offing(depth) * scale;
        if let Some(path) = circles(grow + 1.6, &all) {
            fill(&mut pixmap, &path, CONTOUR);
        }
        if let Some(path) = circles(grow, &all) {
            fill(&mut pixmap, &path, tint);
        }
    }

    // The water the shore guns reach, hatched in red inside a firm line, with the heavy
    // battery's long reach dashed round it alone.
    danger(&mut pixmap, &battle, &at, scale);

    // Her course and where she starts, to keep the figures and arrows clear of them.
    let course: Vec<Vec2> = chart.gates.iter().map(|&g| at(g)).collect();
    let bases: Vec<Vec2> = chart.harbours.iter().map(|h| at(h.pos)).collect();
    let clear = |p: Vec2, room: f32| {
        off_line(p, &course) > room && bases.iter().all(|b| b.distance(p) > room + 14.)
    };

    // The set of the current, an arrow in each cell where the water runs.
    let seed = chart.seed.unwrap_or(0);
    let mut arrows = Vec::new();
    let (cols, rows) = ((w / SET_CELL) as i32, (h / SET_CELL) as i32);
    for j in 0..rows {
        for i in 0..cols {
            let jitter = Vec2::new(hash(seed, i, j, 1), hash(seed, i, j, 2)) - 0.5;
            let p = (Vec2::new(i as f32, j as f32) + 0.5 + jitter * 0.5) * SET_CELL;
            let world = chart_at(p);
            let flow = battle.current(world);
            let speed = flow.length();
            if speed < SET_SLOWEST || offshore(world) < 40. || !clear(p, 18.) {
                continue;
            }
            let way = on_sketch(flow).normalize();
            let length = 16. + 30. * (speed / MAX_CURRENT).min(1.);
            arrow(&mut pixmap, p, way, length);
            arrows.push(p);
        }
    }

    // The soundings, in the cells clear of everything else, the shoal ones first.
    let mut soundings = Vec::new();
    let (cols, rows) = ((w / SOUNDING_CELL) as i32, (h / SOUNDING_CELL) as i32);
    for j in 0..rows {
        for i in 0..cols {
            let jitter = Vec2::new(hash(seed, i, j, 3), hash(seed, i, j, 4)) - 0.5;
            let p = (Vec2::new(i as f32, j as f32) + 0.5 + jitter * 0.6) * SOUNDING_CELL;
            if p.x < 16. || p.y < 12. || p.x > w - 16. || p.y > h - 12. {
                continue;
            }
            let off = offshore(chart_at(p));
            if off < 10. || !clear(p, 22.) || arrows.iter().any(|a| a.distance(p) < 34.) {
                continue;
            }
            let wobble = (hash(seed, i, j, 5) - 0.5) * 2.;
            let depth = (fathoms(off) + wobble).round().max(2.) as u32;
            soundings.push((
                hash(seed, i, j, 6),
                Sounding {
                    at: p / Vec2::new(w, h),
                    fathoms: depth,
                },
            ));
        }
    }
    soundings.sort_by(|a, b| a.0.total_cmp(&b.0));
    let soundings = soundings
        .into_iter()
        .take(SOUNDINGS)
        .map(|(_, s)| s)
        .collect();

    // The land: a dark rim round every shore first, then the land over it, so pieces that
    // overlap read as one coast. A glacier is land like any other.
    if let Some(path) = circles(3., &all) {
        fill(&mut pixmap, &path, SHORE);
    }
    if let Some(path) = circles(0., &|k| k != Some(LandmarkKind::Airfield)) {
        fill(&mut pixmap, &path, LAND);
    }
    if let Some(path) = circles(0., &|k| k == Some(LandmarkKind::Airfield)) {
        fill(&mut pixmap, &path, AIRSTRIP);
    }

    // What stands on the islands: a runway across each airfield, a light on each beacon.
    for islet in chart.islets.iter().chain(&chart.coast) {
        let c = at(islet.pos);
        match islet.kind {
            LandmarkKind::Airfield => {
                let out = on_sketch(shipvivor_compass::direction(islet.heading));
                let half = out.perp() * (islet.radius * scale * 0.7).max(10.);
                let mut pb = PathBuilder::new();
                pb.move_to(c.x - half.x, c.y - half.y);
                pb.line_to(c.x + half.x, c.y + half.y);
                if let Some(path) = pb.finish() {
                    stroke(&mut pixmap, &path, RUNWAY, 5.);
                }
            }
            LandmarkKind::Beacon => light(&mut pixmap, c),
            _ => {}
        }
    }

    // Her course through the marks, in pencil, from the start.
    let mut pb = PathBuilder::new();
    for (n, p) in course.iter().enumerate() {
        if n == 0 {
            pb.move_to(p.x, p.y);
        } else {
            pb.line_to(p.x, p.y);
        }
    }
    if let Some(path) = pb.finish() {
        let line = Stroke {
            width: 4.,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            dash: StrokeDash::new(vec![16., 12.], 0.),
            ..Default::default()
        };
        let mut ink = paint(PENCIL);
        ink.set_color_rgba8(PENCIL[0], PENCIL[1], PENCIL[2], 200);
        pixmap.stroke_path(&path, &ink, &line, Transform::identity(), None);
    }
    let from = at(start);
    if let Some(path) = PathBuilder::from_circle(from.x, from.y, 11.) {
        fill(&mut pixmap, &path, LAND);
        stroke(&mut pixmap, &path, PENCIL, 4.);
    }

    // The bases: a red diamond each, the heavy yard at the head the largest.
    for harbour in &chart.harbours {
        let c = at(harbour.pos);
        let r = if Some(harbour.pos) == heavy { 22. } else { 15. };
        let mut pb = PathBuilder::new();
        pb.move_to(c.x, c.y - r);
        pb.line_to(c.x + r, c.y);
        pb.line_to(c.x, c.y + r);
        pb.line_to(c.x - r, c.y);
        pb.close();
        if let Some(path) = pb.finish() {
            stroke(&mut pixmap, &path, LAND, 6.);
            fill(&mut pixmap, &path, BASE);
        }
    }
    (pixmap, soundings)
}

/// The water the shore guns reach. The light mounts' reach is hatched inside a firm line
/// round all of it, drawn on a layer of its own so that overlapping reaches read as one;
/// the heavy battery's, which can cover most of a sketch, is a dashed ring alone.
fn danger(pixmap: &mut Pixmap, battle: &Battle, at: &dyn Fn(Vec2) -> Vec2, scale: f32) {
    let (w, h) = (pixmap.width(), pixmap.height());
    let mut near = Vec::new();
    let mut far = Vec::new();
    for port in battle.ports() {
        for gun in port.turrets() {
            let c = at(gun.position(&port.body));
            let r = gun.reach() * scale;
            if gun.heavy_battery() {
                far.push((c, r));
            } else {
                near.push((c, r));
            }
        }
    }
    let union = |reach: &[(Vec2, f32)], grow: f32| {
        let mut pb = PathBuilder::new();
        for &(c, r) in reach {
            pb.push_circle(c.x, c.y, (r + grow).max(0.5));
        }
        pb.finish()
    };
    let Some(mut layer) = Pixmap::new(w, h) else {
        return;
    };
    if let (Some(outer), Some(inner)) = (union(&near, 0.), union(&near, -2.5)) {
        // The firm line: the whole reach, with all but its rim cleared out again.
        fill(&mut layer, &outer, [BASE[0], BASE[1], BASE[2], 170]);
        let mut clear = paint(BASE);
        clear.blend_mode = BlendMode::Clear;
        layer.fill_path(
            &inner,
            &clear,
            FillRule::Winding,
            Transform::identity(),
            None,
        );
        // The hatching, kept inside the reach by a mask of it.
        if let Some(mut mask) = Mask::new(w, h) {
            mask.fill_path(&inner, FillRule::Winding, true, Transform::identity());
            let mut pb = PathBuilder::new();
            let step = 11.;
            let mut x = -(h as f32);
            while x < w as f32 {
                pb.move_to(x, h as f32);
                pb.line_to(x + h as f32, 0.);
                x += step;
            }
            if let Some(hatch) = pb.finish() {
                let line = Stroke {
                    width: 2.,
                    ..Default::default()
                };
                let ink = paint([BASE[0], BASE[1], BASE[2], 95]);
                layer.stroke_path(&hatch, &ink, &line, Transform::identity(), Some(&mask));
            }
        }
    }
    for &(c, r) in &far {
        if let Some(ring) = PathBuilder::from_circle(c.x, c.y, r) {
            let line = Stroke {
                width: 2.5,
                line_cap: LineCap::Round,
                dash: StrokeDash::new(vec![14., 10.], 0.),
                ..Default::default()
            };
            let ink = paint([BASE[0], BASE[1], BASE[2], 170]);
            layer.stroke_path(&ring, &ink, &line, Transform::identity(), None);
        }
    }
    pixmap.draw_pixmap(
        0,
        0,
        layer.as_ref(),
        &PixmapPaint::default(),
        Transform::identity(),
        None,
    );
}

/// A current arrow centred on `p`, pointing the way the water runs.
fn arrow(pixmap: &mut Pixmap, p: Vec2, way: Vec2, length: f32) {
    let (tail, tip) = (p - way * length / 2., p + way * length / 2.);
    let barb = way * 7.;
    let side = way.perp() * 5.;
    let mut pb = PathBuilder::new();
    pb.move_to(tail.x, tail.y);
    pb.line_to(tip.x, tip.y);
    pb.move_to(tip.x - barb.x + side.x, tip.y - barb.y + side.y);
    pb.line_to(tip.x, tip.y);
    pb.line_to(tip.x - barb.x - side.x, tip.y - barb.y - side.y);
    // The feathers at the tail of a stream that runs.
    let feather = tail + way * 5.;
    pb.move_to(tail.x - side.x * 0.8, tail.y - side.y * 0.8);
    pb.line_to(feather.x, feather.y);
    if let Some(path) = pb.finish() {
        stroke(pixmap, &path, SET, 2.2);
    }
}

/// A light: a dot where it stands and a magenta flare off it, as a chart prints one.
fn light(pixmap: &mut Pixmap, c: Vec2) {
    let way = Vec2::new(0.6, -0.8);
    let side = way.perp();
    let (base, tip) = (c + way * 3., c + way * 22.);
    let bulge = c + way * 11.;
    let mut pb = PathBuilder::new();
    pb.move_to(base.x, base.y);
    pb.quad_to(bulge.x + side.x * 8., bulge.y + side.y * 8., tip.x, tip.y);
    pb.quad_to(bulge.x - side.x * 8., bulge.y - side.y * 8., base.x, base.y);
    pb.close();
    if let Some(path) = pb.finish() {
        fill(pixmap, &path, FLARE);
    }
    if let Some(dot) = PathBuilder::from_circle(c.x, c.y, 4.) {
        fill(pixmap, &dot, SHORE);
    }
}
