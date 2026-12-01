//! The pall of black smoke off burning oil and burning ships, and the cover it gives.
//!
//! Burning oil throws up thick black smoke. It rises a few metres, then rolls away
//! downwind low over the water, spreading and thinning as it goes, so a fire lays a
//! long dark bank across the sea behind it. Every puff of it is kept here, so the smoke
//! the view draws is the smoke the enemy's gunlayers look through. A round laid on her
//! through it is laid blind and falls wide, the wider the thicker the smoke between.
//! With a fire between her and a battery, she can hide in its smoke.
use super::{Battery, Battle, Vec2, Vec3, Vec3Swizzles, projectile::luck};

/// Puffs a burning patch of oil throws up a second at its fiercest, and the most all the
/// fires together throw up, so that a sea ablaze stays within the budget.
const FIRE_SMOKE: f32 = 0.55;
const FIRE_SMOKE_MOST: f32 = 7.;
/// Seconds a puff hangs, and the metres from its middle to its edge as it starts.
pub const SOOT_LIFE: f32 = 26.;
pub const SOOT_SIZE: f32 = 3.4;
/// The most puffs aloft. The oldest give way first.
const SOOT_MOST: usize = 220;
/// Share of its first speed upward a puff keeps after each second, and the seconds it
/// takes to pick up the wind.
const THROW: f32 = 0.18;
const CATCH: f32 = 1.6;
/// Metres per second of wind blowing the smoke before the view says otherwise.
pub(super) const BREEZE: Vec2 = Vec2::new(2.4, 1.8);

/// How fast the smoke blinds a gunlayer: the share of his eye a line through smoke this
/// thick leaves him is `exp(-BLINDING * thickness)`. One fresh puff, crossed through its
/// heart, leaves him a quarter of it.
const BLINDING: f32 = 1.5;
/// Metres a round laid wholly blind falls from her: a fixed wide miss, and a share of the
/// range on top. Each lands somewhere on a ring between half that and all of it.
const BLIND_MISS: (f32, f32) = (45., 0.14);
/// Metres above the water the gunlayers lay on her hull.
const HER_HULL: f32 = 2.;
/// Lines of fire through smoke thinner than this see her well enough.
const CLEAR: f32 = 0.03;

/// A puff of the smoke.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Soot {
    pub at: Vec3,
    /// Metres per second the heat gives it, apart from the wind. It dies away fast.
    thrown: Vec3,
    drift: Vec3,
    pub age: f32,
    pub life: f32,
    size: f32,
    /// Sets the look of its billows.
    pub seed: u8,
    /// How hot the fire under it was, from 0 to 1. A fresh puff over a fierce fire
    /// glows from beneath.
    pub heat: f32,
}
impl Soot {
    /// A puff `age` seconds old hanging still at `at`, as a test sets one.
    #[cfg(test)]
    pub(super) fn hanging(at: Vec3, age: f32) -> Self {
        Self {
            at,
            thrown: Vec3::ZERO,
            drift: Vec3::ZERO,
            age,
            life: SOOT_LIFE,
            size: SOOT_SIZE,
            seed: 0,
            heat: 1.,
        }
    }
    /// Metres from its middle to its edge.
    pub fn radius(&self) -> f32 {
        self.size * (1. + 0.85 * self.age.sqrt())
    }
    /// How thick it is now, from 0 to 1: it thins as it spreads, and fades out at the end.
    pub fn density(&self) -> f32 {
        let t = self.age / self.life;
        let spread = (self.size / self.radius()).powf(0.7);
        let fade = 1. - ((t - 0.5) / 0.5).clamp(0., 1.).powi(2);
        0.9 * spread * fade
    }
}

/// How thick the smoke lies along the line from `from` to `to`: for every puff the line
/// passes through, its thickness times the share of its width the line crosses.
pub fn smoke_between(soot: &[Soot], from: Vec3, to: Vec3) -> f32 {
    let line = to - from;
    let length = line.length_squared();
    if length < 1e-6 {
        return 0.;
    }
    soot.iter()
        .map(|puff| {
            let r = puff.radius();
            let t = ((puff.at - from).dot(line) / length).clamp(0., 1.);
            let miss = (from + line * t).distance_squared(puff.at);
            if miss >= r * r {
                return 0.;
            }
            puff.density() * (1. - miss / (r * r)).sqrt()
        })
        .sum()
}

/// How blind a gunlayer is, from 0 to 1, looking through smoke this thick.
pub fn blindness(thickness: f32) -> f32 {
    1. - (-BLINDING * thickness).exp()
}

/// The enemy's guns, which lay their rounds on her by eye.
fn laid_by_eye(battery: Battery) -> bool {
    matches!(
        battery,
        Battery::Raider
            | Battery::EnemySecondary
            | Battery::Shore
            | Battery::Heavy
            | Battery::Aircraft
    )
}

impl Battle {
    /// The puffs of black smoke aloft.
    pub fn soot(&self) -> &[Soot] {
        &self.soot
    }
    /// Set the wind that blows the smoke: its way and its metres per second.
    pub fn set_wind(&mut self, wind: Vec2) {
        self.wind = wind;
    }
    /// How blind an enemy gun at `from` is to her at `player`, from 0 to 1.
    pub fn screened(&self, from: Vec3, player: Vec2) -> f32 {
        blindness(smoke_between(
            &self.soot,
            from,
            player.extend(HER_HULL).xzy(),
        ))
    }

    /// Move the smoke on with the wind, and send up more off every fire: off each
    /// burning patch of oil, and out of oilers and ammunition ships ablaze.
    pub(super) fn roll_smoke(&mut self, dt: f32) {
        let wind = self.wind.extend(0.).xzy();
        let catch = 1. - (-dt / CATCH).exp();
        let keep = THROW.powf(dt);
        for puff in &mut self.soot {
            puff.age += dt;
            puff.drift += (wind - puff.drift) * catch;
            puff.thrown *= keep;
            puff.at += (puff.thrown + puff.drift) * dt;
        }
        self.soot.retain(|puff| puff.age < puff.life);

        let mut fires: Vec<(Vec3, f32, f32, u64)> = (self.slicks.iter())
            .filter(|s| s.alight())
            .map(|s| {
                (
                    s.body.pos.extend(0.6).xzy(),
                    s.blaze(),
                    s.radius(),
                    s.body.id,
                )
            })
            .collect();
        for r in self
            .raiders
            .iter()
            .filter(|r| r.ablaze() || r.cooking_off())
        {
            let p = r.class.profile();
            fires.push((
                r.body.pos.extend(p.deck + 1.).xzy(),
                0.8,
                p.hull.radius,
                r.body.id,
            ));
        }
        let wanted: f32 = fires.iter().map(|f| f.1 * FIRE_SMOKE).sum();
        if wanted <= 0. {
            self.soot_due = 0.;
            return;
        }
        self.soot_due += wanted.min(FIRE_SMOKE_MOST) * dt;
        while self.soot_due >= 1. {
            self.soot_due -= 1.;
            self.soot_drawn = self.soot_drawn.wrapping_add(1);
            let draw = |k: u64| luck(self.soot_drawn, k);
            // The fiercest fires most often: walk the fires by their share of the smoke.
            let mut aim = draw(0) * wanted;
            let mut fire = fires[0];
            for f in &fires {
                aim -= f.1 * FIRE_SMOKE;
                fire = *f;
                if aim <= 0. {
                    break;
                }
            }
            let (at, blaze, radius, _) = fire;
            let wander = |k: u64| draw(k) * 2. - 1.;
            let spot = Vec3::new(wander(1), 0., wander(3)) * radius * 0.6;
            self.soot.push(Soot {
                at: at + spot,
                thrown: Vec3::Y * (3.2 + 1.8 * blaze) + Vec3::new(wander(5), 0., wander(7)) * 0.6,
                drift: Vec3::ZERO,
                age: 0.,
                life: SOOT_LIFE * (0.8 + 0.4 * draw(2)),
                size: SOOT_SIZE * (0.8 + 0.5 * blaze),
                seed: (draw(4) * 255.) as u8,
                heat: blaze,
            });
        }
        if self.soot.len() > SOOT_MOST {
            let extra = self.soot.len() - SOOT_MOST;
            self.soot.drain(..extra);
        }
    }

    /// Every round an enemy gun has just laid on her through the smoke is laid blind:
    /// it falls wide of her, the wider the thicker the smoke and the longer the range.
    pub(super) fn lay_blind(&mut self, player: Vec2) {
        if self.soot.is_empty() {
            return;
        }
        let her = player.extend(HER_HULL).xzy();
        for shot in self.shots.iter_mut() {
            if !laid_by_eye(shot.battery) || !shot.just_fired() {
                continue;
            }
            let thickness = smoke_between(&self.soot, shot.position(), her);
            if thickness < CLEAR {
                continue;
            }
            let blind = blindness(thickness);
            let range = shot.origin().distance(player);
            let id = shot.body.id;
            let turn = luck(id, 91) * std::f32::consts::TAU;
            let out = 0.5 + 0.5 * luck(id, 92);
            let miss = (BLIND_MISS.0 + BLIND_MISS.1 * range) * blind * out;
            shot.lay_off(Vec2::from_angle(turn) * miss, player);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn puff(at: Vec3) -> Soot {
        Soot {
            at,
            thrown: Vec3::ZERO,
            drift: Vec3::ZERO,
            age: 1.,
            life: SOOT_LIFE,
            size: SOOT_SIZE,
            seed: 0,
            heat: 1.,
        }
    }

    #[test]
    fn a_line_through_the_heart_of_a_puff_is_blinder_than_one_grazing_it() {
        let soot = [puff(Vec3::ZERO)];
        let r = soot[0].radius();
        let a = Vec3::new(-100., 0., 0.);
        let b = Vec3::new(100., 0., 0.);
        let heart = smoke_between(&soot, a, b);
        let graze = smoke_between(&soot, a + Vec3::Z * r * 0.9, b + Vec3::Z * r * 0.9);
        let clear = smoke_between(&soot, a + Vec3::Z * r * 1.1, b + Vec3::Z * r * 1.1);
        assert!(heart > 0.5, "{heart}");
        assert!(graze > 0. && graze < heart * 0.5, "{graze} of {heart}");
        assert_eq!(clear, 0.);
        assert!(blindness(heart) > 0.5);
    }

    #[test]
    fn a_puff_behind_the_gun_or_beyond_her_hides_nothing() {
        let soot = [puff(Vec3::new(-40., 0., 0.)), puff(Vec3::new(140., 0., 0.))];
        let thickness = smoke_between(&soot, Vec3::ZERO, Vec3::new(100., 0., 0.));
        assert_eq!(thickness, 0.);
    }
}
