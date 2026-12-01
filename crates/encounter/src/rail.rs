//! The light cruiser's railgun: her bow turret rebuilt as one long rail. It charges
//! slowly, then drives a slug flat and faster than any shell, so it is settled the moment
//! it fires. The slug goes clean through every ship on its line, plate or no plate,
//! hulling each module it crosses and wrecking what stands in them, and flies on until it
//! meets land or the sea. A flagship is too big to gut so: one slug takes no more than
//! [`RAIL_BOSS_SHARE`] of her hull.
//!
//! Each ship it passes through keeps the tunnel it bored, entry to exit, in her deck's
//! frame, so the view can cut it out of her hull and show the sea through her.
use super::*;
use shipvivor_shipyard::Berth;

/// Seconds the rail's capacitors take to charge for the next slug.
pub const RAIL_RELOAD: f32 = 22.;
/// Seconds before the rail is charged that its capacitors start to whine.
pub const RAIL_WHINE: f32 = 1.6;
/// The slug's reach, as a multiple of her main battery's.
pub const RAIL_REACH: f32 = 1.6;
/// Damage the slug does each module it crosses, plate or no plate...
pub const RAIL_BLOW: f32 = 20.;
/// ...and this much more for every inch the rail's cradle is bored past four.
pub const RAIL_PER_INCH: f32 = 2.;
/// The most of a boss's whole hull one slug takes, however many modules it crosses.
pub const RAIL_BOSS_SHARE: f32 = 0.1;
/// Tunnels a ship keeps through her. The oldest goes when a new one would pass this.
pub const RAIL_HOLES: usize = 6;
/// Metres between the points the slug's path through a hull is sampled at.
const SAMPLE: f32 = 0.4;
/// Metres along its line the slug is checked for land.
const LAND_STEP: f32 = 8.;

/// The tunnel a slug bored through a ship, in her deck's frame: x to starboard, y up
/// and z aft, as her scars are.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RailHole {
    pub entry: Vec3,
    pub exit: Vec3,
    /// Seconds into the battle the slug went through.
    pub at: f32,
}

/// Damage a slug from a rail on a cradle of `bore` inches does each module it crosses.
pub fn rail_blow(bore: u16) -> f32 {
    RAIL_BLOW + RAIL_PER_INCH * f32::from(bore.saturating_sub(4))
}

impl Raider {
    /// The tunnels slugs have bored through her.
    pub fn rail_holes(&self) -> &[RailHole] {
        &self.rail_holes
    }

    /// A slug through her from `entry` to `exit` on the chart, at those heights, each
    /// module it crosses taking `blow`, at `clock` seconds into the battle. Returns the
    /// guns it knocked out and the strakes it tore off her side.
    pub(super) fn take_slug(
        &mut self,
        (entry, exit): (Vec3, Vec3),
        blow: f32,
        clock: f32,
    ) -> (Vec<usize>, Vec<usize>) {
        let bow = self.class.profile().hull.bow;
        let deck = self.class.profile().deck;
        let (a, b) = (self.deck_local(entry.xz()), self.deck_local(exit.xz()));
        let design = self.ship.design().clone();
        // The modules it crosses, in order, each with the middle of its path there.
        let steps = (a.distance(b) / SAMPLE).ceil().max(1.) as usize;
        let mut crossed: Vec<(usize, Vec2, usize)> = Vec::new();
        for k in 0..=steps {
            let p = a.lerp(b, k as f32 / steps as f32);
            let module = design.module_at((bow + p.y).max(0.));
            match crossed.last_mut() {
                Some((m, sum, n)) if *m == module => {
                    *sum += p;
                    *n += 1;
                }
                _ => crossed.push((module, p, 1)),
            }
        }
        // A boss gives up no more than a share of her whole hull to one slug.
        let total = blow * crossed.len() as f32;
        let cap = if self.class.is_boss() {
            RAIL_BOSS_SHARE * design.structure()
        } else {
            f32::INFINITY
        };
        let each = blow * (cap / total).min(1.);
        let guns_before: Vec<bool> = self.guns.iter().map(EnemyGun::live).collect();
        for &(module, sum, n) in &crossed {
            let mid = sum / n as f32;
            self.ship.strike_hull((bow + mid.y).max(0.), each);
            // Everything standing in the module is wrecked outright, but a boss's
            // fittings only take the blow.
            let fitted = design.modules()[module].fit.len();
            let wreck = if self.class.is_boss() { each } else { f32::MAX };
            for index in 0..fitted {
                self.ship.strike_fitting(Berth { module, index }, wreck);
            }
            for gun in &mut self.secondaries {
                if gun.module == module {
                    gun.strength = 0;
                }
            }
        }
        self.sync();
        // The strakes over its holes are torn off her side.
        let torn = self.tear_strakes(&[a, b]);
        // The tunnel is cut low in her side, where her hull is.
        let low = |p: Vec2, y: f32| p.extend(y.clamp(0.25 * deck, 0.8 * deck)).xzy();
        if self.rail_holes.len() >= RAIL_HOLES {
            self.rail_holes.remove(0);
        }
        self.rail_holes.push(RailHole {
            entry: low(a, entry.y),
            exit: low(b, exit.y),
            at: clock,
        });
        let lost = (self.guns.iter().map(EnemyGun::live))
            .zip(guns_before)
            .enumerate()
            .filter(|(_, (now, was))| *was && !*now)
            .map(|(i, _)| i)
            .collect();
        (lost, torn)
    }
}

/// The line a slug flies along: from the muzzle, flat towards its aim, down a little
/// to meet it, and on.
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub(super) struct SlugLine {
    pub start: Vec3,
    /// Horizontal direction it flies.
    pub dir: Vec2,
    /// Metres it falls for each metre it flies.
    pub fall: f32,
    /// Metres it flies before it is spent.
    pub reach: f32,
}
impl SlugLine {
    pub fn at(&self, distance: f32) -> Vec3 {
        (self.start.xz() + self.dir * distance)
            .extend(self.start.y - self.fall * distance)
            .xzy()
    }
    /// Metres along it to the sea, or its reach if it never comes down that far.
    fn to_sea(&self) -> f32 {
        if self.fall > 1e-5 {
            (self.start.y / self.fall).min(self.reach)
        } else {
            self.reach
        }
    }
}

impl Battle {
    /// Drive a slug along `line`: through every afloat ship on it until it meets land
    /// or the sea, each module it crosses taking `blow`.
    pub(super) fn fire_slug(&mut self, line: SlugLine, blow: f32, events: &mut Events) {
        let a = line.start.xz();
        // It stops at the first land it meets, and otherwise where it comes down.
        let mut stop = line.to_sea();
        let mut landed = false;
        let mut d = LAND_STEP;
        while d < stop {
            if !self.open_water(a, a + line.dir * d) {
                stop = d;
                landed = true;
                break;
            }
            d += LAND_STEP;
        }
        let b = a + line.dir * stop;
        self.mines.retain(|mine| {
            let Some((enter, leave)) = super::footprint(a, b, mine.body.pos, super::mines::TARGET_RADIUS) else {
                return true;
            };
            if line.at(enter * stop).y.min(line.at(leave * stop).y) > super::mines::TOP {
                return true;
            }
            self.effects.push(Effect {
                body: body(&mut self.serial, mine.body.pos, mine.body.heading),
                height: 0.,
                kind: EffectKind::MineBurst,
                age: 0.,
            });
            false
        });
        // Every ship it passes through, nearest first.
        let mut through: Vec<(usize, f32, f32)> = (self.raiders.iter().enumerate())
            .filter(|(_, r)| r.afloat())
            .filter_map(|(i, r)| r.hull_span(a, b).map(|(t0, t1)| (i, t0, t1)))
            .collect();
        through.sort_by(|x, y| x.1.total_cmp(&y.1));
        let clock = self.at_sea;
        for (i, t0, t1) in through {
            let (entry, exit) = (line.at(t0 * stop), line.at(t1 * stop));
            let (lost, torn) = self.raiders[i].take_slug((entry, exit), blow, clock);
            events.hits += 1;
            let r = &self.raiders[i];
            let (class, heading) = (r.class, r.body.heading);
            for gun in lost {
                let base = r.guns[gun].base(&r.body, class.profile());
                let bearing = r.guns[gun].bearing(&r.body);
                self.effects.push(Effect {
                    body: body(&mut self.serial, base.xz(), bearing),
                    height: base.y,
                    kind: EffectKind::MountLost(class),
                    age: 0.,
                });
            }
            for strake in torn {
                let at = r.strake_at(strake);
                self.effects.push(Effect {
                    body: body(&mut self.serial, at.xz(), heading),
                    height: at.y,
                    kind: EffectKind::StrakeLost(class, strake as u8),
                    age: 0.,
                });
            }
            for (at, outcome) in [(entry, Impact::Penetrated), (exit, Impact::Overpenetrated)] {
                self.effects.push(Effect {
                    body: body(&mut self.serial, at.xz(), heading),
                    height: at.y,
                    kind: EffectKind::Armor {
                        outcome,
                        bore: 6,
                        battery: Battery::Main,
                    },
                    age: 0.,
                });
            }
        }
        // Where it is spent: a burst on land, or a tall column where it skips into the
        // sea.
        let end = line.at(stop);
        self.effects.push(Effect {
            body: body(&mut self.serial, end.xz(), shipvivor_compass::heading(line.dir)),
            height: end.y.max(0.),
            kind: if landed {
                EffectKind::Burst
            } else {
                EffectKind::Column
            },
            age: 0.,
        });
        // The flash at the rail's mouth, and the slug's track hanging in the air.
        self.effects.push(Effect {
            body: body(&mut self.serial, a, shipvivor_compass::heading(line.dir)),
            height: line.start.y,
            kind: EffectKind::Rail {
                length: (stop * 10.).round().min(f32::from(u16::MAX)) as u16,
                fall: (line.fall * stop * 100.).round().clamp(0., f32::from(u16::MAX)) as u16,
            },
            age: 0.,
        });
    }
}

#[cfg(test)]
mod tests;
