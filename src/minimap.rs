//! North-up chart. All symbols use the simulation's world positions.
//!
//! The chart is drawn in vector, anti-aliased, at the size its face shows on screen. Its
//! geometry is laid out in chart units, [`SIZE`] across and [`METRES_PER_UNIT`] metres
//! each, and scaled to the face's pixels as it is painted, so symbols are crisp at any
//! window size and slide smoothly instead of stepping a pixel at a time.
use crate::state::{Campaign, Encounter, PlayerHelm, Screen};
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use shipvivor_campaign::Stage;
use shipvivor_encounter::{Battle, EnemyClass, ISLAND_RADIUS, Sortie};
use shipvivor_navigation::Helm;
use tiny_skia::{
    FillRule, LineCap, LineJoin, Mask, Paint, Path, PathBuilder, PixmapMut, Stroke, StrokeDash,
    Transform,
};

/// Chart units across the chart.
const SIZE: f32 = 192.;
/// The face's size before the teletype docks it to its own width.
pub const SHOWN: f32 = SIZE * 1.5;
const METRES_PER_UNIT: f32 = 12.5;
/// Pixels across the chart's image before its face has been laid out, and the bounds it
/// follows the face's size within.
const DEFAULT_PIXELS: u32 = 768;
const MIN_PIXELS: u32 = 192;
const MAX_PIXELS: u32 = 2048;
/// Metres of an enemy torpedo's track drawn behind it.
const TORPEDO_TRACK: f32 = 90.;
/// Line weights, in chart units.
const GRID_WIDTH: f32 = 0.5;
const INK_WIDTH: f32 = 1.;
type Ink = [u8; 4];
const WATER: Ink = [25, 57, 68, 255];
const GRID: Ink = [46, 79, 86, 255];
const LAND: Ink = [178, 190, 192, 255];
/// Land under an ice cap, and ice adrift.
const GLACIER: Ink = [224, 236, 240, 255];
const ICE: Ink = [168, 226, 240, 255];
const CLEARED: Ink = [93, 226, 213, 255];
const ENEMY: Ink = [255, 111, 93, 255];
/// A heavy battery's reach, while it has no plot of her.
const REACH: Ink = [158, 82, 72, 255];
/// An enemy ship's reach shows once she is within this share of it, as an arc this far
/// either side of the line from that ship to her.
const ENEMY_REACH_SHOWN: f32 = 1.2;
const ENEMY_ARC_HALF: f32 = 40. * std::f32::consts::PI / 180.;
const GOLD: Ink = [255, 200, 94, 255];
/// Cargo ships: orange targets, apart from the red raiders that fight back and the
/// gold of stores and bases. Their route to the next yard is a dim shade of it.
const CARGO: Ink = [255, 146, 32, 255];
const CARGO_ROUTE: Ink = [176, 108, 44, 255];
/// An oiler is drawn in the black of her cargo, ringed in cargo orange, and an
/// ammunition ship in the red of the flag she flies for it.
const OILER: Ink = [28, 30, 34, 255];
const MUNITIONS: Ink = [236, 46, 38, 255];
const WHITE: Ink = [246, 248, 229, 255];
/// Backing behind the flagship's crown and the base badges, so they read over land and
/// grid alike.
const SHADOW: Ink = [21, 38, 44, 255];
const WRECKED_BADGE: Ink = [132, 178, 175, 255];
const DOCK_ARM: Ink = [223, 211, 163, 255];
/// Her own reach is ringed round her: the main battery's in her white, and the
/// secondaries' in the green of their refit cards. Pale ink is lost on land and ice, so
/// there each ring darkens the ground instead, in a deep shade of its own colour.
const MAIN_INKS: [Ink; 2] = [WHITE, SHADOW];
const SECONDARY_INKS: [Ink; 2] = [[132, 224, 120, 255], [36, 96, 44, 255]];
/// How far each of her rings tints the chart it crosses: faint, but plain on water,
/// land and ice alike.
const MAIN_TINT: f32 = 0.34;
const SECONDARY_TINT: f32 = 0.5;
/// Width of her rings in chart units.
const RING_WIDTH: f32 = 1.5;
/// Seconds a ring of hers takes to ease out to a new reach after a refit.
const RING_EASE: f32 = 1.;
/// How much more a ring tints the chart at the middle of its ease, so the eye catches it.
const RING_GLOW: f32 = 0.8;

/// One of her range rings, in metres: where it eases from, the reach it eases to, and
/// how far along it is.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Swing {
    from: f32,
    to: f32,
    /// Seconds since the ring set out for `to`. It has arrived at [`RING_EASE`].
    age: f32,
}
impl Swing {
    fn settled(reach: f32) -> Self {
        Self {
            from: reach,
            to: reach,
            age: RING_EASE,
        }
    }
    fn moving(&self) -> bool {
        self.age < RING_EASE
    }
    /// The reach drawn now, eased in and out on a cubic: slow to leave, quick through
    /// the middle, slow to arrive.
    fn shown(&self) -> f32 {
        let t = (self.age / RING_EASE).clamp(0., 1.);
        let eased = if t < 0.5 {
            4. * t * t * t
        } else {
            1. - (2. - 2. * t).powi(3) / 2.
        };
        self.from.lerp(self.to, eased)
    }
    /// Rises and falls across the ease, nothing once the ring has arrived.
    fn glow(&self) -> f32 {
        if self.moving() {
            (std::f32::consts::PI * self.age / RING_EASE).sin()
        } else {
            0.
        }
    }
    /// Head for `reach`, or `dt` seconds further toward it. A new reach takes up from
    /// wherever the ring stands, so a second refit mid-ease never jumps it.
    fn follow(&mut self, reach: f32, dt: f32) {
        if reach == self.to {
            self.age = (self.age + dt).min(RING_EASE);
        } else {
            *self = Self {
                from: self.shown(),
                to: reach,
                age: 0.,
            };
        }
    }
}

/// Metres her main battery reaches as she is fitted now: its longest-reaching mount.
pub(crate) fn main_reach(run: &Campaign, battle: &Battle) -> f32 {
    let round = run.fittings.round();
    battle
        .main_mounts()
        .iter()
        .map(|mount| mount.round(round).reach())
        .fold(0., f32::max)
}

/// Her main battery's ring and her secondaries'.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Rings {
    main: Swing,
    secondaries: Swing,
}
impl Rings {
    /// Metres her main battery and her secondaries reach as she is fitted now, or
    /// nothing for a battery she doesn't carry.
    fn reach(run: &Campaign, battle: &Battle) -> [f32; 2] {
        let main = main_reach(run, battle);
        let secondaries = if battle.wing_guns().is_empty() {
            0.
        } else {
            battle.secondaries().range
        };
        [main, secondaries]
    }
    fn settled([main, secondaries]: [f32; 2]) -> Self {
        Self {
            main: Swing::settled(main),
            secondaries: Swing::settled(secondaries),
        }
    }
    fn moving(&self) -> bool {
        self.main.moving() || self.secondaries.moving()
    }
    fn follow(&mut self, [main, secondaries]: [f32; 2], dt: f32) {
        self.main.follow(main, dt);
        self.secondaries.follow(secondaries, dt);
    }
}

#[derive(Resource)]
pub struct ChartImage(pub Handle<Image>);
/// The chart's face on the patrol's chart panel, which the teletype under it sizes to
/// its own width.
#[derive(Component)]
pub struct ChartFace;
/// The chart's face on the pause screen, large, which the teletype leaves alone.
#[derive(Component)]
pub struct PauseChart;

fn blank(pixels: u32) -> Image {
    Image::new_fill(
        Extent3d {
            width: pixels,
            height: pixels,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        &WATER,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

pub fn setup(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    commands.insert_resource(ChartImage(images.add(blank(DEFAULT_PIXELS))));
}

/// Strokes of the base letters A to H, in a box 4 wide and 6 tall.
const LETTERS: [&[&[(f32, f32)]]; crate::mission_hud::MAX_BASES] = [
    &[
        &[(0., 6.), (0., 2.), (2., 0.), (4., 2.), (4., 6.)],
        &[(0., 3.8), (4., 3.8)],
    ],
    &[
        &[
            (0., 3.),
            (3., 3.),
            (4., 4.),
            (4., 5.),
            (3., 6.),
            (0., 6.),
            (0., 0.),
            (3., 0.),
        ],
        &[(3., 0.), (4., 1.), (4., 2.), (3., 3.)],
    ],
    &[&[
        (4., 1.),
        (3., 0.),
        (1., 0.),
        (0., 1.),
        (0., 5.),
        (1., 6.),
        (3., 6.),
        (4., 5.),
    ]],
    &[&[
        (0., 0.),
        (0., 6.),
        (2.5, 6.),
        (4., 4.5),
        (4., 1.5),
        (2.5, 0.),
        (0., 0.),
    ]],
    &[
        &[(4., 0.), (0., 0.), (0., 6.), (4., 6.)],
        &[(0., 3.), (3., 3.)],
    ],
    &[&[(4., 0.), (0., 0.), (0., 6.)], &[(0., 3.), (3., 3.)]],
    &[&[
        (4., 1.),
        (3., 0.),
        (1., 0.),
        (0., 1.),
        (0., 5.),
        (1., 6.),
        (3., 6.),
        (4., 5.),
        (4., 3.5),
        (2.5, 3.5),
    ]],
    &[
        &[(0., 0.), (0., 6.)],
        &[(4., 0.), (4., 6.)],
        &[(0., 3.), (4., 3.)],
    ],
];

fn paint(ink: Ink, alpha: f32) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color_rgba8(
        ink[0],
        ink[1],
        ink[2],
        (f32::from(ink[3]) * alpha.clamp(0., 1.)).round() as u8,
    );
    paint.anti_alias = true;
    paint
}

fn pen(width: f32) -> Stroke {
    Stroke {
        width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..default()
    }
}

fn circle(center: Vec2, radius: f32) -> Option<Path> {
    PathBuilder::from_circle(center.x, center.y, radius.max(0.01))
}

fn polyline(points: &[Vec2], closed: bool) -> Option<Path> {
    let (first, rest) = points.split_first()?;
    let mut path = PathBuilder::new();
    path.move_to(first.x, first.y);
    for p in rest {
        path.line_to(p.x, p.y);
    }
    if closed {
        path.close();
    }
    path.finish()
}

fn rounded_rect(min: Vec2, max: Vec2, r: f32) -> Option<Path> {
    let mut path = PathBuilder::new();
    path.move_to(min.x + r, min.y);
    path.line_to(max.x - r, min.y);
    path.quad_to(max.x, min.y, max.x, min.y + r);
    path.line_to(max.x, max.y - r);
    path.quad_to(max.x, max.y, max.x - r, max.y);
    path.line_to(min.x + r, max.y);
    path.quad_to(min.x, max.y, min.x, max.y - r);
    path.line_to(min.x, min.y + r);
    path.quad_to(min.x, min.y, min.x + r, min.y);
    path.close();
    path.finish()
}

struct Chart<'a> {
    canvas: PixmapMut<'a>,
    /// Chart units to the canvas's pixels.
    to_pixels: Transform,
    center: Vec2,
    /// Metres each chart unit spans: [`METRES_PER_UNIT`], or more under search radar.
    metres_per_unit: f32,
    /// Coverage of land and ice, laid down with the coast, so her rings can take a dark
    /// ink over light ground.
    ground: Mask,
}
impl<'a> Chart<'a> {
    fn new(pixels: &'a mut [u8], size: u32, center: Vec2, span: f32) -> Option<Self> {
        let scale = size as f32 / SIZE;
        Some(Self {
            canvas: PixmapMut::from_bytes(pixels, size, size)?,
            to_pixels: Transform::from_scale(scale, scale),
            center,
            metres_per_unit: METRES_PER_UNIT * span,
            ground: Mask::new(size, size)?,
        })
    }

    fn project(&self, pos: Vec2) -> Vec2 {
        (pos - self.center) / self.metres_per_unit + Vec2::splat(SIZE / 2.)
    }

    fn keep_on_chart(&self, point: Vec2, margin: f32) -> Vec2 {
        let middle = Vec2::splat(SIZE / 2.);
        let offset = point - middle;
        let limit = SIZE / 2. - margin;
        middle + offset * (limit / offset.abs().max_element().max(limit))
    }

    fn fill(&mut self, path: Option<Path>, ink: Ink) {
        if let Some(path) = path {
            self.canvas.fill_path(
                &path,
                &paint(ink, 1.),
                FillRule::Winding,
                self.to_pixels,
                None,
            );
        }
    }

    fn stroke_with(
        &mut self,
        path: Option<Path>,
        stroke: &Stroke,
        paint: &Paint,
        mask: Option<&Mask>,
    ) {
        if let Some(path) = path {
            self.canvas
                .stroke_path(&path, paint, stroke, self.to_pixels, mask);
        }
    }

    fn stroke(&mut self, path: Option<Path>, width: f32, ink: Ink) {
        self.stroke_with(path, &pen(width), &paint(ink, 1.), None);
    }

    fn line(&mut self, a: Vec2, b: Vec2, ink: Ink) {
        self.stroke(polyline(&[a, b], false), INK_WIDTH, ink);
    }

    fn dot(&mut self, p: Vec2, radius: f32, ink: Ink) {
        self.fill(circle(p, radius), ink);
    }

    /// A disc of land or ice: painted, and marked as ground for her rings.
    fn ground_disc(&mut self, center: Vec2, radius: f32, ink: Ink) {
        if let Some(path) = circle(center, radius) {
            self.ground
                .fill_path(&path, FillRule::Winding, true, self.to_pixels);
            self.fill(Some(path), ink);
        }
    }

    /// A circle of dots `gap` units apart.
    fn dotted(&mut self, center: Vec2, radius: f32, gap: f32, ink: Ink) {
        let stroke = Stroke {
            dash: StrokeDash::new(vec![0.05, gap - 0.05], 0.),
            ..pen(INK_WIDTH)
        };
        self.stroke_with(circle(center, radius), &stroke, &paint(ink, 1.), None);
    }

    /// The shape a plane is drawn as: a chevron with a tail, its nose along `nose`.
    fn strafer(&mut self, p: Vec2, nose: Vec2, wing: f32, front: f32, tail: f32, ink: Ink) {
        let tip = p + nose * front;
        let span = nose.perp() * wing;
        self.stroke(polyline(&[p - span, tip, p + span], false), INK_WIDTH, ink);
        self.line(tip, p - nose * tail, ink);
    }

    // Letters correspond to the objective strip. A short leader reaches the actual dock
    // so the badge never substitutes for its position on the coastline. A base that
    // sleeps further up the channel gets no badge until it is roused.
    fn port_badges(&mut self, battle: &Battle) {
        let mut placed: Vec<Vec2> = Vec::with_capacity(battle.ports().len());
        for (index, port) in battle.ports().iter().enumerate() {
            if !crate::mission_hud::charted(port) {
                continue;
            }
            let clear = port.wrecked();
            let point = self.project(crate::mission_hud::anchor(port));
            let anchor = self.keep_on_chart(point, 2.);
            let side = if anchor.x >= SIZE / 2. { 1. } else { -1. };
            let desired = anchor + Vec2::new(side * 10., -8.);
            let fits = |p: Vec2| p.clamp(Vec2::splat(9.), Vec2::splat(SIZE - 10.));
            let center = [
                Vec2::ZERO,
                Vec2::new(0., 14.),
                Vec2::new(0., -14.),
                Vec2::new(18., 0.),
                Vec2::new(-18., 0.),
                Vec2::new(0., 28.),
                Vec2::new(0., -28.),
            ]
            .into_iter()
            .map(|bump| fits(desired + bump))
            .find(|p| {
                placed
                    .iter()
                    .all(|q| (q.x - p.x).abs() > 16. || (q.y - p.y).abs() > 12.)
            })
            .unwrap_or_else(|| fits(desired));
            placed.push(center);
            let border = if clear { WRECKED_BADGE } else { ENEMY };
            self.line(anchor, center, border);
            let half = Vec2::new(if clear { 7.5 } else { 5.5 }, 5.5);
            let badge = rounded_rect(center - half, center + half, 1.8);
            self.fill(badge.clone(), SHADOW);
            self.stroke(badge, INK_WIDTH, border);
            let corner = center + Vec2::new(if clear { -5. } else { -2. }, -3.);
            let letter = if clear { border } else { WHITE };
            for strokes in LETTERS[index.min(LETTERS.len() - 1)] {
                let points: Vec<Vec2> = strokes
                    .iter()
                    .map(|&(x, y)| corner + Vec2::new(x, y))
                    .collect();
                self.stroke(polyline(&points, false), 0.9, letter);
            }
            if clear {
                let tick = [(1., 0.), (2.6, 2.), (5., -2.2)].map(|(x, y)| center + Vec2::new(x, y));
                self.stroke(polyline(&tick, false), INK_WIDTH, CLEARED);
            }
            if let Some(base) = battle.air_station().filter(|base| base.port == index) {
                let ink = if base.operational(port) { ENEMY } else { GRID };
                let p = center + Vec2::new(0., 7.5);
                self.line(p - Vec2::X * 4., p + Vec2::X * 4., ink);
                self.line(p - Vec2::Y, p + Vec2::Y * 2., ink);
            }
        }
    }

    /// A ring [`RING_WIDTH`] wide and `radius` units round `center`, tinting what it
    /// crosses by `strength`: with the first ink over water, and the second over land
    /// and ice.
    fn halo(&mut self, center: Vec2, radius: f32, [on_water, on_land]: [Ink; 2], strength: f32) {
        if radius < 1. {
            return;
        }
        let land = self.ground.clone();
        let mut water = land.clone();
        water.invert();
        let ring = circle(center, radius);
        let stroke = pen(RING_WIDTH);
        self.stroke_with(
            ring.clone(),
            &stroke,
            &paint(on_water, strength),
            Some(&water),
        );
        self.stroke_with(ring, &stroke, &paint(on_land, strength), Some(&land));
    }

    /// The reach of each armed enemy ship she is coming up on, as an arc of it across
    /// the line between them, so a line of battle ahead shows as a wall of arcs. Only
    /// ships she lies within [`ENEMY_REACH_SHOWN`] of their reach of, to keep the chart
    /// clear. Dotted while her guns can't yet bear on her, solid once they can.
    fn enemy_reach(&mut self, player: Vec2, battle: &Battle) {
        for raider in battle.raiders() {
            if raider.class.is_merchant()
                || !raider.afloat()
                || !raider.vessel().powered()
                || raider.live_guns() == 0
            {
                continue;
            }
            let reach = raider.class.reach();
            let offset = player - raider.body.pos;
            if offset.length_squared() > (reach * ENEMY_REACH_SHOWN).powi(2) {
                continue;
            }
            let centre = self.project(raider.body.pos);
            let bearing = shipvivor_compass::heading(offset);
            let steps = 16;
            let points: Vec<Vec2> = (0..=steps)
                .map(|i| {
                    let angle = bearing + ENEMY_ARC_HALF * (2. * i as f32 / steps as f32 - 1.);
                    centre + shipvivor_compass::direction(angle) * reach / self.metres_per_unit
                })
                .collect();
            if raider.bears_on(player) {
                self.stroke(polyline(&points, false), INK_WIDTH, ENEMY);
            } else {
                let stroke = Stroke {
                    dash: StrokeDash::new(vec![0.05, 2.45], 0.),
                    ..pen(INK_WIDTH)
                };
                self.stroke_with(polyline(&points, false), &stroke, &paint(REACH, 1.), None);
            }
        }
    }

    /// Her own reach, drawn round the middle of the chart where she always is.
    fn reach_rings(&mut self, rings: &Rings) {
        let middle = Vec2::splat(SIZE / 2.);
        for (swing, inks, tint) in [
            (rings.main, MAIN_INKS, MAIN_TINT),
            (rings.secondaries, SECONDARY_INKS, SECONDARY_TINT),
        ] {
            let strength = (tint * (1. + RING_GLOW * swing.glow())).min(1.);
            self.halo(middle, swing.shown() / self.metres_per_unit, inks, strength);
        }
    }

    /// A ringed crown that stays on the chart edge wherever she is. For a while after
    /// she puts to sea the crown blinks and rings spread from her, so the eye finds her.
    fn flagship(&mut self, battle: &Battle) {
        let Some(ship) = battle.raiders().iter().find(|r| r.class.is_flagship()) else {
            return;
        };
        let p = self.keep_on_chart(self.project(ship.body.pos), 9.);
        let fresh = match battle.flagship() {
            Some(Sortie::Sailed { at, .. } | Sortie::Sighted { at }) => {
                Some(battle.at_sea() - at).filter(|&age| age < crate::flagship_hud::HERALD_SECONDS)
            }
            _ => None,
        };
        match fresh {
            Some(age) => {
                for lag in [0., 0.5] {
                    let spread = (age + lag).fract();
                    let ink = if spread < 0.5 { GOLD } else { ENEMY };
                    // Each ripple fades as it spreads.
                    self.stroke_with(
                        circle(p, 8. + spread * 16.),
                        &pen(INK_WIDTH),
                        &paint(ink, 1. - 0.7 * spread),
                        None,
                    );
                }
            }
            None => self.stroke(circle(p, 8.), INK_WIDTH, GOLD),
        }
        self.fill(
            rounded_rect(p + Vec2::new(-7.5, -5.), p + Vec2::new(7.5, 6.), 2.),
            SHADOW,
        );
        let crown = if fresh.is_some_and(|age| (age * 4.).fract() < 0.5) {
            WHITE
        } else {
            GOLD
        };
        // Three points over a red band.
        let points = [
            (-6., 2.5),
            (-6., -4.),
            (-3., -0.8),
            (0., -4.),
            (3., -0.8),
            (6., -4.),
            (6., 2.5),
        ]
        .map(|(x, y)| p + Vec2::new(x, y));
        self.fill(polyline(&points, true), crown);
        self.stroke(
            polyline(&[p + Vec2::new(-6., 4.2), p + Vec2::new(6., 4.2)], false),
            1.3,
            ENEMY,
        );
    }

    fn draw(&mut self, helm: &Helm, battle: &Battle, rings: &Rings) {
        self.canvas.fill(tiny_skia::Color::from_rgba8(
            WATER[0], WATER[1], WATER[2], WATER[3],
        ));
        self.ground.clear();
        // Sixteen units to one 200-metre grid square.
        let origin = self.project(Vec2::ZERO);
        let mut grid = PathBuilder::new();
        let mut x = origin.x.rem_euclid(16.);
        while x < SIZE {
            grid.move_to(x, 0.);
            grid.line_to(x, SIZE);
            x += 16.;
        }
        let mut y = origin.y.rem_euclid(16.);
        while y < SIZE {
            grid.move_to(0., y);
            grid.line_to(SIZE, y);
            y += 16.;
        }
        self.stroke(grid.finish(), GRID_WIDTH, GRID);

        for island in battle.landmarks() {
            let c = self.project(island.body.pos);
            let ground = if island.kind == shipvivor_encounter::LandmarkKind::Glacier {
                GLACIER
            } else {
                LAND
            };
            self.ground_disc(c, island.radius / self.metres_per_unit, ground);
            // A lighthouse shows its light until it is brought down.
            if island.kind == shipvivor_encounter::LandmarkKind::Beacon
                && island.features.iter().all(|tower| tower.standing())
            {
                if let Some(post) = island.radio {
                    let ink = if post.signal > 0. { ENEMY } else { GOLD };
                    self.dot(c, 0.85, ink);
                    self.stroke(circle(c, 2.), 0.55, ink);
                } else {
                    self.dot(c, 0.8, WHITE);
                }
            }
        }
        // Bergs big enough to hurt show on the plot. Growlers are too low to pick out.
        for berg in battle
            .icebergs()
            .iter()
            .filter(|b| b.radius >= shipvivor_encounter::AVOIDED_RADIUS)
        {
            let c = self.project(berg.body.pos);
            self.ground_disc(c, berg.radius / self.metres_per_unit, ICE);
        }
        for port in battle.ports() {
            let c = self.project(port.body.pos);
            self.ground_disc(c, ISLAND_RADIUS / self.metres_per_unit, LAND);
            for (at, radius, _) in port.industrial_rocks() {
                self.ground_disc(self.project(at), radius / self.metres_per_unit, LAND);
            }
            // Grey once wrecked, red while a dock burns or lies down, white while the
            // base has no steel anywhere, and gold while it builds.
            let starved = port.stock == 0 && port.docks().iter().all(|d| d.laid() == 0);
            let status = if port.wrecked() {
                GRID
            } else if port.docks().iter().any(|d| {
                matches!(
                    d.state(),
                    shipvivor_encounter::YardState::Burning
                        | shipvivor_encounter::YardState::Ruined
                )
            }) {
                ENEMY
            } else if starved {
                WHITE
            } else {
                GOLD
            };
            // A sleeping base is only an island on the chart.
            if !crate::mission_hud::charted(port) {
                continue;
            }
            if let Some(line) = &port.railway {
                for section in line.sections.iter() {
                    if section.bridge.is_none_or(|i| line.bridges[i].strength > 0) {
                        self.line(
                            self.project(section.start),
                            self.project(section.end),
                            DOCK_ARM,
                        );
                    }
                }
                if let Some(engine) = line.car(0).filter(|car| car.at.y > 0.) {
                    self.dot(self.project(engine.at.xz()), 1.2, GOLD);
                }
            }
            self.line(c - Vec2::X, c + Vec2::X, status);
            for slip in 0..port.docks().len() {
                let dock = self.project(port.dock_berth(slip));
                self.line(c, dock, DOCK_ARM);
                self.line(dock - Vec2::X, dock + Vec2::X, WHITE);
            }
            for gun in port.turrets().iter().filter(|g| g.live()) {
                let at = self.project(gun.position(&port.body));
                self.dot(at, 0.8, ENEMY);
                // A heavy battery's reach is dotted round it, the water it can shell. The
                // dots brighten while it is ranging on her.
                if let Some(plot) = gun.ranging() {
                    let ink = if plot.ranging() { ENEMY } else { REACH };
                    self.dotted(at, gun.reach() / self.metres_per_unit, 5., ink);
                }
            }
        }
        // Over the coast and under everything that moves.
        self.reach_rings(rings);
        self.enemy_reach(helm.position, battle);
        for cargo in battle.salvage() {
            let p = self.project(cargo.body.pos);
            let width = if cargo.stores >= 3 { 2. } else { 1.2 };
            self.line(p - Vec2::X * width, p + Vec2::X * width, GOLD);
            self.line(p - Vec2::Y * 1.2, p + Vec2::Y * 1.2, GOLD);
        }
        for (plane, port) in battle.spotters().iter().zip(battle.ports()) {
            if port.wrecked() || !plane.airborne() {
                continue;
            }
            let p = self.project(plane.position);
            let nose = shipvivor_compass::direction(plane.heading);
            let wing = nose.perp() * 3.;
            let ink = if plane.alert_left > 0. { WHITE } else { GOLD };
            self.line(p - wing, p + wing, ink);
            self.line(p - nose * 3., p + nose * 2., ink);
        }
        if let Some(plane) = battle.air_station().and_then(|base| base.aircraft.as_ref()) {
            let p = self.keep_on_chart(self.project(plane.body.pos), 6.);
            self.strafer(p, plane.body.forward(), 5., 2., 4., ENEMY);
        }
        // Harriers are the strafer's mark drawn small.
        for plane in battle.harriers() {
            let p = self.project(plane.body.pos);
            self.strafer(p, plane.body.forward(), 3., 1., 2., ENEMY);
        }
        // An airfield's bombers and torpedo planes are the strafer's mark.
        for plane in battle.warplanes() {
            let p = self.project(plane.body.pos);
            self.strafer(p, plane.body.forward(), 4., 2., 3., ENEMY);
        }
        // An enemy torpedo is a white head on the red line of its track, so its run
        // across her course can be read off the chart.
        for fish in battle.torpedoes().iter().filter(|t| t.hostile()) {
            let p = self.project(fish.body.pos);
            let track = fish.run().min(TORPEDO_TRACK);
            let tail = self.project(fish.body.pos - fish.body.forward() * track);
            self.line(tail, p, ENEMY);
            self.dot(p, 0.8, WHITE);
        }
        for raider in battle.raiders() {
            let boss = raider.class.is_flagship();
            if raider.class == EnemyClass::Coaster {
                // A coaster is a small orange block, with no route drawn: they are many,
                // and they trade only with the next yard along.
                let p = self.project(raider.body.pos);
                self.fill(
                    rounded_rect(p + Vec2::new(-2.5, -0.5), p + Vec2::new(2.5, 1.5), 0.5),
                    CARGO,
                );
                continue;
            }
            if matches!(
                raider.class,
                EnemyClass::Freighter | EnemyClass::Tanker | EnemyClass::AmmoShip
            ) {
                let p = self.keep_on_chart(self.project(raider.body.pos), 4.);
                if let Some(port) = raider.destination_port().map(|i| &battle.ports()[i])
                    && !port.wrecked()
                    && !raider.is_disabled()
                {
                    let to = self.project(port.berth());
                    let from = self.project(raider.body.pos);
                    let length = from.distance(to);
                    let along = (to - from).normalize_or_zero();
                    let mut k = 3.;
                    while k < length {
                        self.dot(from + along * k, 0.6, CARGO_ROUTE);
                        k += 4.;
                    }
                }
                let block = |grow: f32| {
                    let half = match raider.class {
                        EnemyClass::Tanker => Vec2::new(4.5, 1.3),
                        _ => Vec2::new(3.5, 1.5),
                    } + Vec2::splat(grow);
                    rounded_rect(p - half, p + half, 0.6)
                };
                match raider.class {
                    EnemyClass::Tanker => {
                        self.fill(block(0.7), CARGO);
                        self.fill(block(0.), OILER);
                    }
                    EnemyClass::AmmoShip => self.fill(block(0.), MUNITIONS),
                    _ => self.fill(block(0.), CARGO),
                }
                self.dot(p - Vec2::new(2., 2.), 0.7, WHITE);
                continue;
            }
            // The flagship is drawn last, over everything else.
            if boss {
                continue;
            }
            if raider.body.pos.distance_squared(helm.position)
                <= shipvivor_encounter::SIGHT_LIMIT.powi(2)
            {
                let p = self.project(raider.body.pos);
                let r = match raider.class {
                    EnemyClass::TorpedoBoat => 1.,
                    EnemyClass::Freighter
                    | EnemyClass::Coaster
                    | EnemyClass::Tanker
                    | EnemyClass::AmmoShip
                    | EnemyClass::Patrol => 2.,
                    EnemyClass::Destroyer | EnemyClass::Frigate | EnemyClass::Minelayer => 3.,
                    EnemyClass::Cruiser | EnemyClass::EscortCarrier => 4.,
                    EnemyClass::Battleship
                    | EnemyClass::Commodore
                    | EnemyClass::Parliament
                    | EnemyClass::Regent => 5.,
                };
                let wedge =
                    [(-r - 0.5, -1.5), (r + 0.5, -1.5), (0., r)].map(|(x, y)| p + Vec2::new(x, y));
                self.fill(polyline(&wedge, true), ENEMY);
                if raider.class == EnemyClass::Battleship {
                    self.line(p + Vec2::new(-r, -3.2), p + Vec2::new(r, -3.2), ENEMY);
                }
            }
        }
        self.port_badges(battle);
        self.flagship(battle);
        let c = self.project(helm.position);
        let forward = helm.forward();
        let tip = c + forward * 6.;
        let tail = c - forward * 3.;
        let side = forward.perp() * 3.;
        self.stroke(
            polyline(&[tail - side, tip, tail + side], true),
            INK_WIDTH,
            WHITE,
        );
        self.line(tail, tip, WHITE);
    }
}

/// Pixels across the chart's face as it stands on screen.
fn face_pixels(face: Option<&ComputedNode>) -> u32 {
    face.map(|node| node.size().x.round() as u32)
        .filter(|&px| px >= MIN_PIXELS)
        .map_or(DEFAULT_PIXELS, |px| px.min(MAX_PIXELS))
}

#[allow(clippy::too_many_arguments)]
pub fn update(
    mut images: ResMut<Assets<Image>>,
    chart: Res<ChartImage>,
    run: Res<Campaign>,
    helm: Res<PlayerHelm>,
    battle: Res<Encounter>,
    time: Res<Time>,
    face: Query<&ComputedNode, Or<(With<ChartFace>, With<PauseChart>)>>,
    mut rings: Local<Option<Rings>>,
    mut last: Local<Option<(Stage, f32)>>,
) {
    // A new run opens with her rings at their stock reach. Through a patrol's refits,
    // yards and pauses they hold the reach last shown, so a card taken there eases them
    // out once she is under way again.
    let screen = run.screen();
    if !matches!(
        screen,
        Screen::Sailing
            | Screen::Secured
            | Screen::Refit
            | Screen::Drydock(_)
            | Screen::Chart
            | Screen::PassageMap
            | Screen::Intercept(_)
            | Screen::Paused
    ) {
        *rings = None;
    }
    // Paused, the chart stands still, and is drawn again only to fit its larger face.
    let paused = screen == Screen::Paused;
    if screen != Screen::Sailing && !paused {
        *last = None;
        return;
    }
    let reach = Rings::reach(&run, &battle);
    let was_moving = rings.as_ref().is_some_and(Rings::moving);
    let rings = rings.get_or_insert_with(|| Rings::settled(reach));
    if !paused {
        rings.follow(reach, time.delta_secs());
    }
    // The image follows the face's size on screen, one pixel to one.
    let pixels = face_pixels(face.iter().next());
    let resized = images
        .get(&chart.0)
        .is_some_and(|image| image.width() != pixels);
    if resized && let Some(mut image) = images.get_mut(&chart.0) {
        *image = blank(pixels);
    }
    // An easing ring is redrawn every frame, and once more as it arrives.
    let easing = !paused && (was_moving || rings.moving());
    if !easing
        && !resized
        && last.is_some_and(|(stage, time)| {
            stage == run.stage && (0.0..0.1).contains(&(run.elapsed - time))
        })
    {
        return;
    }
    *last = Some((run.stage, run.elapsed));
    if let Some(mut image) = images.get_mut(&chart.0)
        && let Some(data) = image.data.as_mut()
        // Her search radar draws the chart farther out.
        && let Some(mut chart) = Chart::new(data, pixels, helm.position, run.fittings.chart_span())
    {
        chart.draw(&helm, &battle, rings);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PIXELS: u32 = 768;

    /// The colour at a point on the chart, in chart units.
    fn at(pixels: &[u8], p: Vec2) -> Ink {
        let scale = PIXELS as f32 / SIZE;
        let [x, y] = (p * scale).floor().as_uvec2().to_array();
        let i = ((y * PIXELS + x) * 4) as usize;
        [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
    }

    fn chart_of(pixels: &mut [u8], ground: Option<Ink>) -> Chart<'_> {
        let mut chart = Chart::new(pixels, PIXELS, Vec2::ZERO, 1.).unwrap();
        let [r, g, b, a] = ground.unwrap_or(WATER);
        chart.canvas.fill(tiny_skia::Color::from_rgba8(r, g, b, a));
        if ground.is_some() {
            let all =
                PathBuilder::from_rect(tiny_skia::Rect::from_xywh(0., 0., SIZE, SIZE).unwrap());
            chart
                .ground
                .fill_path(&all, FillRule::Winding, false, chart.to_pixels);
        }
        chart
    }

    #[test]
    fn a_ring_eases_out_to_a_new_reach_slow_fast_slow_and_then_rests() {
        let mut ring = Swing::settled(780.);
        assert!(!ring.moving());
        ring.follow(900., 0.1);
        assert!(ring.moving());
        assert_eq!(ring.shown(), 780.);
        let mut shown = vec![ring.shown()];
        for _ in 0..10 {
            ring.follow(900., RING_EASE / 10.);
            shown.push(ring.shown());
        }
        assert!(!ring.moving());
        assert_eq!(ring.shown(), 900.);
        let steps: Vec<f32> = shown.windows(2).map(|w| w[1] - w[0]).collect();
        assert!(steps.iter().all(|&step| step >= 0.), "{steps:?}");
        // Eased in and out: the middle of the swing covers more ground than either end.
        assert!(
            steps[5] > 3. * steps[0] && steps[5] > 3. * steps[9],
            "{steps:?}"
        );
        // The glow comes and goes with the ease.
        assert_eq!(ring.glow(), 0.);
    }

    #[test]
    fn a_second_refit_mid_ease_takes_up_from_where_the_ring_stands() {
        let mut ring = Swing::settled(160.);
        ring.follow(200., 0.);
        ring.follow(200., RING_EASE / 2.);
        let midway = ring.shown();
        assert!((160. ..200.).contains(&midway));
        assert!(ring.glow() > 0.9);
        ring.follow(240., 0.);
        assert_eq!(ring.shown(), midway);
        for _ in 0..20 {
            ring.follow(240., RING_EASE / 10.);
        }
        assert_eq!(ring.shown(), 240.);
    }

    #[test]
    fn her_rings_tint_the_chart_at_their_reach_and_leave_the_rest_alone() {
        let mut pixels = vec![0; (PIXELS * PIXELS * 4) as usize];
        chart_of(&mut pixels, None).reach_rings(&Rings::settled([780., 160.]));
        let middle = SIZE / 2.;
        let main = 780. / METRES_PER_UNIT;
        let wings = 160. / METRES_PER_UNIT;
        // Clear water inside, between and outside the rings.
        for x in [middle, middle + wings + 4., middle + main + 4.] {
            assert_eq!(at(&pixels, Vec2::new(x, middle)), WATER, "x {x}");
        }
        // Faint: brighter than the grid, well short of the colour itself.
        let main_ink = at(&pixels, Vec2::new(middle + main, middle));
        assert!(
            main_ink[0] > GRID[0] + 30 && main_ink[0] < WHITE[0] / 2,
            "{main_ink:?}"
        );
        let wing_ink = at(&pixels, Vec2::new(middle, middle - wings));
        assert!(
            wing_ink[1] > GRID[1] + 30 && wing_ink[1] < SECONDARY_INKS[0][1],
            "{wing_ink:?}"
        );
        assert!(
            wing_ink[1] > wing_ink[0],
            "secondaries read green: {wing_ink:?}"
        );
        assert_eq!(main_ink[3], 255);
    }

    #[test]
    fn over_land_and_ice_her_rings_darken_the_ground_so_they_still_show() {
        for ground in [LAND, GLACIER, ICE] {
            let mut pixels = vec![0; (PIXELS * PIXELS * 4) as usize];
            chart_of(&mut pixels, Some(ground)).reach_rings(&Rings::settled([780., 160.]));
            let middle = SIZE / 2.;
            for metres in [780., 160.] {
                let ink = at(
                    &pixels,
                    Vec2::new(middle + metres / METRES_PER_UNIT, middle),
                );
                let luma = |p: &[u8]| {
                    0.3 * f32::from(p[0]) + 0.59 * f32::from(p[1]) + 0.11 * f32::from(p[2])
                };
                let drop = luma(&ground) - luma(&ink);
                assert!(drop > 35., "{metres} m ring on {ground:?}: {drop}");
            }
        }
    }
}
