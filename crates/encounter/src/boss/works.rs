//! What a boss stands up on the sea apart from her hull: the batteries the fortress
//! raises at her gates, and the mothership's open dock gate. Shot wrecks either.
use super::*;

/// What a work is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum WorkKind {
    /// A heavy gun on its own caisson, risen from the sea.
    Battery,
    /// The mothership's dock gate while it stands open: her weak point.
    Gate,
}

#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct Work {
    pub id: u64,
    pub kind: WorkKind,
    pub at: Vec2,
    /// The way its guns face, or the way the gate looks out.
    pub heading: f32,
    /// How far it has risen out of the sea, from 0 to 1.
    pub rise: f32,
    pub strength: f32,
    pub max: f32,
    reload: f32,
    /// The boss it belongs to.
    pub rig: u64,
}

/// Metres a battery reaches, round and high; and a gate.
const BATTERY_RADIUS: f32 = 8.;
const BATTERY_TOP: f32 = 9.;
const GATE_RADIUS: f32 = 7.5;
const GATE_TOP: f32 = 6.;
/// What a battery and a gate stand, in shell damage.
const BATTERY_STRENGTH: f32 = 70.;
const GATE_STRENGTH: f32 = 45.;
/// Seconds a battery takes to rise and to load, and its reach.
const BATTERY_RISING: f32 = 4.;
const BATTERY_RELOAD: f32 = 7.5;
const BATTERY_REACH: f32 = 1700.;
/// The damage a wrecked gate lets into her, in blows on her stern.
const GATE_WRECK_BLOWS: usize = 4;
const GATE_WRECK_BLOW: f32 = 40.;

impl Rigs {
    /// Each work's waterline centre, radius and top, for shot to strike.
    pub(crate) fn work_volumes(&self) -> impl Iterator<Item = (usize, Vec2, f32, f32)> + '_ {
        self.works.iter().enumerate().map(|(i, w)| match w.kind {
            WorkKind::Battery => (i, w.at, BATTERY_RADIUS, BATTERY_TOP * w.rise.max(0.1)),
            WorkKind::Gate => (i, w.at, GATE_RADIUS, GATE_TOP),
        })
    }

    /// Ship `id` is a boss under water, where shot can't reach her.
    pub(crate) fn submerged(&self, id: u64) -> bool {
        self.rigs.iter().any(|r| r.id == id && r.submerged())
    }

    /// A round of `damage` strikes work `i`: the work, if that wrecks it.
    pub(crate) fn strike_work(&mut self, i: usize, damage: u16) -> Option<Work> {
        let w = self.works.get_mut(i)?;
        w.strength -= f32::from(damage);
        (w.strength <= 0.).then(|| self.works.remove(i))
    }
}

impl Battle {
    /// Every battery and open gate a boss has standing.
    pub fn boss_works(&self) -> &[Work] {
        &self.rigs.works
    }

    /// Work `w` is shot to pieces. A battery wrecked is silenced; a gate wrecked jams
    /// her dock and blows her stern open.
    pub(crate) fn work_wrecked(&mut self, w: Work, events: &mut Events) {
        for kind in [EffectKind::MineBurst, EffectKind::Column] {
            self.effects.push(Effect {
                body: body(&mut self.serial, w.at, w.heading),
                kind,
                height: 0.,
                age: 0.,
            });
        }
        match w.kind {
            WorkKind::Battery => events.guns_silenced += 1,
            WorkKind::Gate => {
                if let Some(rig) = self.rigs.rigs.iter_mut().find(|r| r.id == w.rig) {
                    rig.jammed = true;
                    // No more boats come out of a wrecked dock.
                    if let Some(Cast::Launch { t, sent }) = rig.cast {
                        rig.cast = Some(Cast::Launch {
                            t: t.max(GATE_OPENING + GATE_OPEN),
                            sent,
                        });
                    }
                }
                if let Some(r) = self.raiders.iter_mut().find(|r| r.body.id == w.rig) {
                    let hull = r.class.profile().hull;
                    let aft = r.body.pos - r.body.forward() * hull.stern * 0.85;
                    for k in 0..GATE_WRECK_BLOWS {
                        let side = (k as f32 - 1.5) * hull.radius * 0.3;
                        r.hit_hull(aft + r.body.forward().perp() * side, GATE_WRECK_BLOW);
                    }
                    r.suppress(4.);
                }
                events.hits += 1;
            }
        }
    }

    /// The fortress raises a battery for each phase she has come into.
    pub(super) fn raise_batteries(&mut self, rig: &mut Rig, at: Vec2, player: Vec2) {
        while rig.raised < rig.phase {
            rig.raised += 1;
            let n = if rig.raised == 1 { 2 } else { 3 };
            let toward = (player - at).normalize_or(Vec2::Y);
            for k in 0..n {
                let spread = (k as f32 - (n as f32 - 1.) / 2.) * 0.75;
                let out = 240. + 90. * f32::from(rig.raised) + 40. * luck(self.serial, k as u64);
                let spot = at + Vec2::from_angle(spread).rotate(toward) * out;
                let spot = self.navigable_position(spot, BATTERY_RADIUS + 4.);
                self.serial += 1;
                self.rigs.works.push(Work {
                    id: self.serial,
                    kind: WorkKind::Battery,
                    at: spot,
                    heading: bearing(player - spot),
                    rise: 0.,
                    strength: BATTERY_STRENGTH,
                    max: BATTERY_STRENGTH,
                    reload: BATTERY_RELOAD * (0.5 + 0.2 * k as f32),
                    rig: rig.id,
                });
                self.effects.push(Effect {
                    body: body(&mut self.serial, spot, 0.),
                    kind: EffectKind::Column,
                    height: 0.,
                    age: 0.,
                });
            }
        }
    }

    /// Batteries rise, train on the ship and fire; a gate follows her stern.
    pub(super) fn tend_works(&mut self, dt: f32, orders: &Orders, way: Vec2) {
        let player = orders.player;
        let rigs = &self.rigs.rigs;
        let raiders = &self.raiders;
        // A work goes with the boss it belongs to; a gate with her dock shut.
        self.rigs.works.retain(|w| {
            let Some(rig) = rigs.iter().find(|r| r.id == w.rig) else {
                return false;
            };
            let afloat = raiders
                .iter()
                .any(|r| r.body.id == w.rig && r.afloat() && !r.is_disabled());
            match w.kind {
                WorkKind::Battery => true,
                WorkKind::Gate => afloat && rig.gate() > 0.2 && !rig.jammed,
            }
        });
        let mut shots = Vec::new();
        for w in &mut self.rigs.works {
            match w.kind {
                WorkKind::Battery => {
                    w.rise = (w.rise + dt / BATTERY_RISING).min(1.);
                    w.heading = super::turn_toward(w.heading, bearing(player - w.at), 0.4 * dt);
                    if w.rise < 1. {
                        continue;
                    }
                    w.reload -= dt;
                    if w.reload <= 0. && w.at.distance(player) < BATTERY_REACH {
                        w.reload = BATTERY_RELOAD;
                        shots.push((w.rig, w.at, w.heading));
                    }
                }
                WorkKind::Gate => {
                    if let Some(r) = raiders.iter().find(|r| r.body.id == w.rig) {
                        let hull = r.class.profile().hull;
                        w.at = r.body.pos - r.body.forward() * hull.stern;
                        w.heading = r.body.heading + std::f32::consts::PI;
                    }
                }
            }
        }
        for (rig, at, heading) in shots {
            let aim = player + way * 2.4;
            self.effects.push(Effect {
                body: body(&mut self.serial, at, heading),
                kind: EffectKind::Muzzle(Battery::Heavy),
                height: 6.,
                age: 0.,
            });
            self.send(rig, StrikeKind::Siege, aim, aim, at, 22., 0., 2.4, 13.);
        }
    }

    /// The mothership's gate stands open: a work shot can wreck.
    pub(super) fn open_gate(&mut self, rig: u64, at: Vec2, heading: f32) {
        if self
            .rigs
            .works
            .iter()
            .any(|w| w.rig == rig && w.kind == WorkKind::Gate)
        {
            return;
        }
        self.serial += 1;
        self.rigs.works.push(Work {
            id: self.serial,
            kind: WorkKind::Gate,
            at,
            heading,
            rise: 1.,
            strength: GATE_STRENGTH,
            max: GATE_STRENGTH,
            reload: 0.,
            rig,
        });
    }
}
