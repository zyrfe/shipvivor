//! Oil on the water: what a holed oiler leaks, and the fires it feeds.
//!
//! Every hole in an oiler bleeds oil, a patch at a time, and a sinking one lets go of
//! all she has left. Each patch spreads and thins as it drifts on the current. A shell
//! falling in one may light it, a burst or a blast on it lights it for certain, and a
//! burning oiler lights whatever lies about her. Fire runs from patch to patch where
//! they touch, burns any hull sitting in it and throws up thick black smoke, until the
//! oil is gone.
use super::{Battle, Blow, Body, EffectKind, EnemyClass, Events, Vec2, body, projectile::luck};

/// Metres across a fresh patch, and the most one spreads to, as a radius.
pub const SLICK_START: f32 = 5.;
pub const SLICK_SPREAD: f32 = 17.;
/// Seconds a patch takes to spread most of the way out.
const SPREADING: f32 = 22.;
/// Seconds an unlit patch takes to thin away, and a full one to burn out.
pub const SLICK_LIFE: f32 = 150.;
pub const BURN_TIME: f32 = 30.;
/// Seconds a patch burns before it can light the patches that touch it.
const CATCHING: f32 = 1.4;
/// The most patches on the water. A new one past it tops up the nearest instead.
pub const SLICKS: usize = 80;
/// Patches an oiler leaks a second with her hull all shot away, in step with what she
/// has lost, and the patches each dock point of her cargo sent over the side makes.
const LEAK_RATE: f32 = 1.1;
const GUSH: f32 = 14.;
/// Patches she lets go as she sinks, about her, all she still had.
const FOUNDER_PATCHES: usize = 7;
/// Hull points a second a ship takes sitting in oil at its fiercest, and Breakwater.
pub const FIRE_DAMAGE: f32 = 1.1;
pub const SCORCH: f32 = 1.4;

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Slick {
    /// Where it lies, and the turn of its ragged outline.
    pub body: Body,
    /// What is left in it, from 1 fresh down to nothing.
    pub oil: f32,
    pub age: f32,
    /// Seconds it has burnt, while it burns.
    pub burning: Option<f32>,
}
impl Slick {
    fn new(body: Body, age: f32) -> Self {
        Self {
            body,
            oil: 1.,
            age,
            burning: None,
        }
    }
    /// Metres from its middle to its edge.
    pub fn radius(&self) -> f32 {
        SLICK_START + (SLICK_SPREAD - SLICK_START) * (1. - (-self.age / SPREADING).exp())
    }
    pub fn alight(&self) -> bool {
        self.burning.is_some()
    }
    /// How fiercely it burns, from 0 to 1: it takes a moment to catch, and dies down as
    /// the last of its oil goes.
    pub fn blaze(&self) -> f32 {
        self.burning
            .map_or(0., |t| (t / 1.2).min(1.) * (self.oil / 0.25).min(1.))
    }
    fn covers(&self, at: Vec2, margin: f32) -> bool {
        self.body.pos.distance_squared(at) < (self.radius() + margin).powi(2)
    }
    fn light(&mut self) {
        if self.burning.is_none() {
            self.burning = Some(0.);
        }
    }
}

impl Battle {
    pub fn slicks(&self) -> &[Slick] {
        &self.slicks
    }
    /// Let a patch of oil go at `at`, `age` seconds spread already. Past [`SLICKS`] it
    /// tops up the nearest patch rather than making another.
    pub(super) fn spill_oil(&mut self, at: Vec2, age: f32) {
        let crowded = self.slicks.len() >= SLICKS;
        let near = self
            .slicks
            .iter_mut()
            .filter(|s| crowded || s.body.pos.distance(at) < 0.6 * SLICK_START)
            .min_by(|a, b| {
                a.body
                    .pos
                    .distance_squared(at)
                    .total_cmp(&b.body.pos.distance_squared(at))
            });
        if let Some(slick) = near {
            slick.oil = 1.;
            return;
        }
        let heading = luck(self.serial, 17) * std::f32::consts::TAU;
        let patch = body(&mut self.serial, at, heading);
        self.slicks.push(Slick::new(patch, age));
    }
    /// Each oiler afloat bleeds oil from her holes: a gush for what this tick's hits put
    /// over the side, `spilt` by her index, and a steady leak the worse she is hurt. The
    /// oil comes out along her length and either side of her.
    pub(super) fn leak_oil(&mut self, dt: f32, spilt: &[(usize, f32)]) {
        for &(index, cargo) in spilt {
            let r = &mut self.raiders[index];
            if r.class == EnemyClass::Tanker {
                r.leak += cargo * GUSH;
            }
        }
        let mut leaks = Vec::new();
        for r in &mut self.raiders {
            if r.class != EnemyClass::Tanker {
                continue;
            }
            let hurt = 1. - r.vessel().integrity().clamp(0., 1.);
            r.leak += dt * LEAK_RATE * hurt;
            while r.leak >= 1. {
                r.leak -= 1.;
                leaks.push((r.body, r.class.profile().hull));
            }
        }
        for (ship, hull) in leaks {
            let along = luck(self.serial, 3) * (hull.bow + hull.stern) - hull.stern;
            let side = if luck(self.serial, 5) < 0.5 { -1. } else { 1. };
            let at = ship.pos
                + ship.forward() * along * 0.85
                + ship.forward().perp() * side * (hull.radius + 1.5);
            self.spill_oil(at, 0.);
            self.serial += 1;
        }
    }
    /// An oiler going down lets go of all she has left about her, already spreading. If
    /// she was burning, or the oil about her was, it goes up with her.
    pub(super) fn founder_oil(&mut self, ship: Body, hull: super::Hull, ablaze: bool) {
        for k in 0..FOUNDER_PATCHES {
            let t = k as f32 / (FOUNDER_PATCHES - 1) as f32;
            let along = hull.bow - t * (hull.bow + hull.stern);
            let side = if k % 2 == 0 { 1. } else { -1. };
            let at = ship.pos
                + ship.forward() * along
                + ship.forward().perp() * side * hull.radius * 1.4;
            self.spill_oil(at, 8.);
        }
        if ablaze {
            self.ignite(ship.pos, hull.bow);
        }
    }
    /// Light every patch within `radius` of `at`.
    pub(super) fn ignite(&mut self, at: Vec2, radius: f32) {
        for slick in &mut self.slicks {
            if slick.covers(at, radius) {
                slick.light();
            }
        }
    }
    /// What lit the oil this tick: shells falling in it, bursts and blasts on it, and
    /// oilers burning in it.
    fn kindle(&mut self) {
        if self.slicks.is_empty() {
            return;
        }
        let mut sparks = Vec::new();
        for fx in self.effects.iter().filter(|fx| fx.age == 0.) {
            // How likely it is to light the oil it falls in, and how far round it.
            let (chance, reach) = match fx.kind {
                EffectKind::Splash => (0.3, 0.),
                EffectKind::Column => (0.6, 2.),
                EffectKind::Burst | EffectKind::DeckHit(_) if fx.height < 6. => (0.55, 1.),
                EffectKind::Torpedoed | EffectKind::MineBurst | EffectKind::Crunch => (1., 3.),
                EffectKind::Wreck(_) => (1., 6.),
                EffectKind::FuelBlast { .. } | EffectKind::Bombarded => (1., 10.),
                EffectKind::MagazineBlast => (1., super::MAGAZINE_BLAST.reach * 0.6),
                _ => continue,
            };
            if luck(fx.body.id, 41) < chance {
                sparks.push((fx.body.pos, reach));
            }
        }
        for r in &self.raiders {
            if r.ablaze() || r.cooking_off() {
                sparks.push((r.body.pos, r.class.profile().hull.bow));
            }
        }
        for (at, reach) in sparks {
            self.ignite(at, reach);
        }
    }
    /// Move the oil on: it drifts on the current, spreads and thins, burns away, and
    /// the fire runs on to the patches that touch it. Whatever sits in a burning patch
    /// burns with it.
    pub(super) fn tend_oil(&mut self, dt: f32, player: Vec2, events: &mut Events) {
        self.kindle();
        if self.slicks.is_empty() {
            return;
        }
        for slick in &mut self.slicks {
            slick.age += dt;
            slick.body.pos += self.floe.currents.at(slick.body.pos) * dt;
            match &mut slick.burning {
                Some(t) => {
                    *t += dt;
                    slick.oil -= dt / BURN_TIME;
                }
                None => slick.oil -= dt / SLICK_LIFE,
            }
        }
        self.slicks.retain(|s| s.oil > 0.);
        // The fire runs on to every patch a well-caught one touches.
        let fronts: Vec<(Vec2, f32)> = (self.slicks.iter())
            .filter(|s| s.burning.is_some_and(|t| t >= CATCHING))
            .map(|s| (s.body.pos, s.radius()))
            .collect();
        for slick in self.slicks.iter_mut().filter(|s| !s.alight()) {
            if fronts.iter().any(|&(at, r)| slick.covers(at, r * 0.85)) {
                slick.light();
            }
        }
        // Each hull in burning oil burns, the fiercer the fire the faster.
        for r in &mut self.raiders {
            let hull = r.class.profile().hull;
            let heat: f32 = (self.slicks.iter())
                .filter(|s| s.covers(r.body.pos, hull.radius))
                .map(Slick::blaze)
                .fold(0., f32::max);
            if heat > 0. {
                let at = r.body.pos;
                r.hit_hull(at, heat * FIRE_DAMAGE * dt);
            }
        }
        let (_, hull) = self.keel;
        let heat: f32 = (self.slicks.iter())
            .filter(|s| s.covers(player, hull.radius))
            .map(Slick::blaze)
            .fold(0., f32::max);
        self.scorch += heat * SCORCH * dt;
        if self.scorch >= 1. {
            let damage = self.scorch.floor();
            self.scorch -= damage;
            // The fire licks along her waterline wherever she lies in it, and burns
            // what stands above it.
            let along = luck(self.serial, 23) * (hull.bow + hull.stern);
            let side = if luck(self.serial, 29) < 0.5 { -1. } else { 1. };
            self.serial += 1;
            events.blows.push(Blow {
                aft: along,
                abeam: side * hull.radius,
                damage: damage as u16,
                calibre: None,
                reach: shipvivor_shipyard::Reach::Track(None),
                breach: false,
            });
            events.damage = events.damage.saturating_add(damage as u16);
        }
        if heat == 0. {
            self.scorch = 0.;
        }
    }
}
