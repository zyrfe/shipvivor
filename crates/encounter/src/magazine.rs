//! An ammunition ship's cargo going up.
//!
//! Hurt badly, she starts to cook off: rounds in her holds go off one after another,
//! each a burst on her deck that anyone can see, and once she is near gone any one of
//! them may set off the rest. Sunk or set off, her magazines go up in a single blast
//! that throws the ships about her aside, wrecks the lighter ones outright and staves
//! in the heavier, and Breakwater with them if she lies close. Another ammunition ship
//! caught in it may go up in turn, and it lights any oil on the water round it.
use super::{Battle, Blow, Effect, EffectKind, EnemyClass, Events, Vec2, body, projectile::luck};

/// How far a magazine blast reaches, and how hard it lands.
pub struct MagazineBlast {
    /// Metres within which it does all it can, and past which it does nothing.
    pub core: f32,
    pub reach: f32,
    /// Damage to each of up to [`STAVED`] points along a ship's length within the core.
    pub ship: f32,
    /// Damage to Breakwater within the core, spread over three blows along her.
    pub player: f32,
    /// Metres a second it throws a light ship aside within the core.
    pub throw: f32,
}
pub const MAGAZINE_BLAST: MagazineBlast = MagazineBlast {
    core: 24.,
    reach: 95.,
    ship: 8.,
    player: 30.,
    throw: 9.,
};
/// Points along a ship's length the blast stoves in.
const STAVED: usize = 5;
/// Seconds between cook-offs, at most and at least: they come quicker as she burns.
const COOK_OFF: (f32, f32) = (2.6, 0.7);
/// The chance each cook-off sets off her magazines once she is down to
/// [`super::fleet::MAGAZINES_GO`] of her hull.
const SET_OFF: f32 = 0.22;

/// How much of the blast's strength reaches `distance` metres from it: all of it in the
/// core, falling away with the square of the way out to its reach.
pub fn blast_share(distance: f32) -> f32 {
    let b = MAGAZINE_BLAST;
    let t = ((distance - b.core) / (b.reach - b.core)).clamp(0., 1.);
    (1. - t).powi(2)
}

impl Battle {
    /// An ammunition ship that is cooking off throws a burst up from her deck now and
    /// then, quicker the worse she is hurt. Near gone, a cook-off may set off the rest.
    pub(super) fn cook_off(&mut self, dt: f32) {
        for r in &mut self.raiders {
            if !r.cooking_off() {
                r.cook = 0.;
                continue;
            }
            r.cook -= dt;
            if r.cook > 0. {
                continue;
            }
            let left = r.vessel().integrity().clamp(0., 1.);
            let burn = (left / super::fleet::COOKING_OFF).clamp(0., 1.);
            let seed = self.serial ^ r.body.id.wrapping_mul(0x9e37);
            self.serial += 1;
            r.cook = COOK_OFF.1 + (COOK_OFF.0 - COOK_OFF.1) * burn * (0.6 + 0.8 * luck(seed, 1));
            let hull = r.class.profile().hull;
            let along = (luck(seed, 2) - 0.5) * (hull.bow + hull.stern) * 0.8;
            let across = (luck(seed, 3) - 0.5) * hull.radius;
            let at = r.body.pos + r.body.forward() * along + r.body.forward().perp() * across;
            self.effects.push(Effect {
                body: body(&mut self.serial, at, r.body.heading),
                kind: EffectKind::Burst,
                height: r.class.profile().deck + 0.4,
                age: 0.,
            });
            if left < super::fleet::MAGAZINES_GO && luck(seed, 4) < SET_OFF {
                r.blow_up();
            }
        }
    }
    /// Her magazines go up where `at` is: the blast stoves in every ship about her,
    /// throws the lighter aside and catches Breakwater if she lies close.
    pub(super) fn magazine_blast(&mut self, at: Vec2, player: Vec2, events: &mut Events) {
        let blast = MAGAZINE_BLAST;
        let turn = luck(self.serial, 9) * std::f32::consts::TAU;
        self.effects.push(Effect {
            body: body(&mut self.serial, at, turn),
            kind: EffectKind::MagazineBlast,
            height: 0.,
            age: 0.,
        });
        for r in &mut self.raiders {
            if !r.afloat() {
                continue;
            }
            let p = r.class.profile();
            let forward = r.body.forward();
            let mut struck = false;
            for k in 0..STAVED {
                let t = k as f32 / (STAVED - 1) as f32;
                let point = r.body.pos + forward * (p.hull.bow - t * (p.hull.bow + p.hull.stern));
                let share = blast_share(point.distance(at));
                if share > 0. {
                    r.hit_hull(point, blast.ship * share);
                    struck = true;
                }
            }
            if struck {
                events.hits += 1;
                let away = (r.body.pos - at).normalize_or(forward.perp());
                let share = blast_share(r.body.pos.distance(at));
                r.knock += away * blast.throw * share / p.hull.mass.cbrt().max(1.);
                // Her crews are thrown from their guns.
                r.suppress(4. * share);
            }
        }
        let (forward, hull) = self.keel;
        let share = blast_share(player.distance(at));
        if share > 0. {
            let whole = blast.player * share;
            // The side towards the blast takes it, bow, waist and quarter.
            let toward = at - player;
            let side = if toward.dot(forward.perp()) >= 0. {
                1.
            } else {
                -1.
            };
            let length = hull.bow + hull.stern;
            let mut left = whole.round() as u16;
            for k in 0..3 {
                let damage = if k == 2 {
                    left
                } else {
                    (whole / 3.).round() as u16
                };
                let damage = damage.min(left);
                left -= damage;
                if damage == 0 {
                    continue;
                }
                events.blows.push(Blow {
                    aft: length * (0.2 + 0.3 * k as f32),
                    abeam: side * hull.radius,
                    damage,
                    calibre: None,
                    reach: shipvivor_shipyard::Reach::Bays,
                    breach: false,
                });
                events.damage = events.damage.saturating_add(damage);
            }
            // The blast heels her and shoves her bodily aside.
            events.shove += (player - at).normalize_or_zero() * 1.6 * share;
        }
        self.ignite(at, blast.reach * 0.6);
    }
}

/// Whether a ship of `class` sets off a magazine blast when she goes down.
pub(super) fn explodes(class: EnemyClass) -> bool {
    class == EnemyClass::AmmoShip
}
