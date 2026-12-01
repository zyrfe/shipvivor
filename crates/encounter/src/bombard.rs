//! Her heavy bombard: a squat, huge-bore howitzer on a section of its own, the heavy
//! destroyer's answer to works that shrug off a cruiser's shells. It lays itself on the
//! nearest standing work ashore within its reach (a drydock, a factory, a shore gun, an
//! airfield's hangar or tower) and lobs a shell high over anything between, land
//! included. The shell bursts with a blast that hurts every work close about it. A ship
//! is no mark of its own, and a shell that comes down on one does it little harm.
use super::*;
use shipvivor_compass::direction;
use shipvivor_shipyard::{Berth, Bombardment, Component, Design, Ship};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Metres a second the shell crosses the chart at, besides [`BOMBARD_HANG`]: a slow,
/// high lob.
pub(super) const BOMBARD_SPEED: f32 = 400.;
/// Seconds every shell hangs in the air before its distance is counted, so that even a
/// close mark is reached by a high arc.
pub(super) const BOMBARD_HANG: f32 = 2.4;
/// Inches across the shell, as drawn and as it strikes plate.
pub const BOMBARD_CALIBRE: f32 = 16.;
/// Height of the muzzle above the sea.
const BOMBARD_DECK: f32 = 3.6;
/// Radians a second the mount trains, and the most it may be off its mark to fire.
const BOMBARD_TRAIN: f32 = 0.7;
const BOMBARD_LAID: f32 = 0.06;
/// Elevation, in radians, the barrel rests at, and the most it climbs to.
const REST_ELEVATION: f32 = 0.2;
const MOST_ELEVATION: f32 = 1.15;
/// Metres about a burst ashore in which every work takes [`BLAST_SHARE`] of the shell's
/// damage besides the one it struck.
pub(super) const BLAST_RADIUS: f32 = 16.;
pub(super) const BLAST_SHARE: f32 = 0.5;
/// Share of its damage a shell does to a ship it happens to come down on.
pub(super) const ON_SHIPS: f32 = 0.15;
/// Seconds the barrel takes to run back out after it fires.
const RECOIL: f32 = 0.9;

/// One heavy bombard and its mount.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct BombardMount {
    berth: Berth,
    /// Metres forward of the ship's position, then to starboard.
    station: (f32, f32),
    /// Bearing of the barrel relative to the ship's head, in radians.
    pub train: f32,
    /// Radians the barrel is raised above the horizontal.
    pub elevation: f32,
    /// Seconds before it is loaded again.
    pub reload: f32,
    /// From 1 as it fires down to 0 once the barrel has run out again.
    pub recoil: f32,
    in_service: bool,
}
impl BombardMount {
    pub fn in_service(&self) -> bool {
        self.in_service
    }
    /// Metres forward of the ship's position, then to starboard.
    pub fn station(&self) -> (f32, f32) {
        self.station
    }
}

fn wrap(angle: f32) -> f32 {
    (angle + PI).rem_euclid(TAU) - PI
}

/// The elevation a shell lobbed to `distance` metres leaves the barrel at, from the arc
/// the shell flies.
fn elevation_for(distance: f32) -> f32 {
    let duration = BOMBARD_HANG + distance / BOMBARD_SPEED;
    let arc = shipvivor_artillery::ShellArc::between(BOMBARD_DECK, 4., duration);
    let across = distance / duration;
    arc.slope(0.).atan2(across).clamp(REST_ELEVATION, MOST_ELEVATION)
}

impl Battle {
    pub fn bombards(&self) -> &[BombardMount] {
        &self.bombards
    }
    pub fn bombardment(&self) -> Bombardment {
        self.bombard_fit
    }
    /// Fit the bombards out so: their reload, the damage of their shells and their reach.
    pub fn fit_bombard(&mut self, fit: Bombardment) {
        self.bombard_fit = fit;
    }

    /// Mount a bombard on every section of `design` that carries one. A mount still in
    /// the same place keeps its state.
    pub(super) fn fit_bombards(&mut self, design: &Design) {
        let old = std::mem::take(&mut self.bombards);
        self.bombards = (design.fittings().into_iter())
            .filter(|f| f.component == Component::Bombard)
            .map(|f| {
                let station = (Hull::CRUISER.bow - f.aft, f.abeam);
                old.iter().find(|m| m.station == station).map_or(
                    BombardMount {
                        berth: f.berth,
                        station,
                        train: 0.,
                        elevation: REST_ELEVATION,
                        reload: 0.,
                        recoil: 0.,
                        in_service: true,
                    },
                    |m| BombardMount {
                        berth: f.berth,
                        ..m.clone()
                    },
                )
            })
            .collect();
    }

    pub(super) fn bombard_service(&mut self, ship: &Ship) {
        for mount in &mut self.bombards {
            mount.in_service = ship.ready(mount.berth);
        }
    }

    /// The nearest work still standing ashore within `reach` of `from`, and the height
    /// to lay on: halfway up it, so the falling shell comes down into it.
    pub(super) fn bombard_mark(&self, from: Vec2, reach: f32) -> Option<Vec3> {
        let mut marks: Vec<Vec3> = Vec::new();
        for port in &self.ports {
            for i in 0..port.docks().len() {
                if port.docks()[i].live() {
                    let top = port.dock_top(i);
                    marks.push(port.dock_position(i).extend(0.5 * (3.2 + top)).xzy());
                }
            }
            for i in 0..port.factories().len() {
                if port.factories()[i].live() {
                    let (bottom, top) = (port.factory_bottom(i), port.factory_top(i));
                    marks.push(port.factory_position(i).extend(0.5 * (bottom + top)).xzy());
                }
            }
            for gun in port.turrets().iter().filter(|g| g.live()) {
                marks.push(gun.position(&port.body).extend(0.5 * (3.2 + gun.top())).xzy());
            }
            if let Some(field) = port.airfield() {
                let level = airfield::FIELD_LEVEL + 2.5;
                for i in 0..2 {
                    if field.hangar_live(i) {
                        marks.push(field.hangar_position(i).extend(level).xzy());
                    }
                }
                if field.tower_live() {
                    marks.push(field.tower_position().extend(level + 2.).xzy());
                }
                if field.depot_live() {
                    marks.push(field.depot_position().extend(level - 1.).xzy());
                }
            }
        }
        marks
            .into_iter()
            .filter(|m| m.xz().distance_squared(from) <= reach * reach)
            .min_by(|a, b| {
                (a.xz().distance_squared(from)).total_cmp(&b.xz().distance_squared(from))
            })
    }

    /// Train every bombard on the nearest work in reach and fire each that is loaded and
    /// laid. With nothing in reach the barrel comes back to rest fore and aft.
    pub(super) fn fire_bombards(&mut self, dt: f32, player: Vec2, heading: f32) {
        let fit = self.bombard_fit;
        for i in 0..self.bombards.len() {
            let station = self.bombards[i].station;
            let muzzle = player
                + direction(heading) * station.0
                + direction(heading + FRAC_PI_2) * station.1;
            let mark = self
                .bombard_mark(muzzle, fit.reach)
                .filter(|_| self.bombards[i].in_service);
            let mount = &mut self.bombards[i];
            mount.reload = (mount.reload - dt).max(0.);
            mount.recoil = (mount.recoil - dt / RECOIL).max(0.);
            let (laid, raised) = mark.map_or((0., REST_ELEVATION), |at| {
                (
                    wrap(bearing(at.xz() - muzzle) - heading),
                    elevation_for(at.xz().distance(muzzle)),
                )
            });
            let error = wrap(laid - mount.train);
            let step = BOMBARD_TRAIN * dt;
            mount.train = wrap(mount.train + error.clamp(-step, step));
            mount.elevation += (raised - mount.elevation).clamp(-step, step);
            let Some(at) = mark else {
                continue;
            };
            if mount.reload > 0. || error.abs() > BOMBARD_LAID || !mount.in_service {
                continue;
            }
            mount.reload = fit.reload;
            mount.recoil = 1.;
            let from = muzzle.extend(BOMBARD_DECK).xzy();
            if let Some(path) = projectile::FlightPath::to(from, at, Battery::Bombard) {
                path.launch(
                    &mut self.shots,
                    &mut self.effects,
                    &mut self.serial,
                    Battery::Bombard,
                    fit.damage,
                );
            }
        }
    }

    /// The blast of each bombard shell that burst ashore at `(at, damage)`: every dock,
    /// factory and gun within [`BLAST_RADIUS`] takes [`BLAST_SHARE`] of its damage, and
    /// whatever it brings down pays and falls as a direct hit would.
    pub(super) fn bombard_blasts(&mut self, blasts: Vec<(Vec2, u16)>, events: &mut Events) {
        for (at, damage) in blasts {
            let share = (f32::from(damage) * BLAST_SHARE).round() as u16;
            let near = |p: Vec2| p.distance_squared(at) <= BLAST_RADIUS * BLAST_RADIUS;
            for i in 0..self.ports.len() {
                let port = &mut self.ports[i];
                for j in 0..port.docks().len() {
                    if port.docks()[j].live()
                        && near(port.dock_position(j))
                        && port.damage_dock(j, share)
                    {
                        events.recovered += self.rewards.at_once(DRYDOCK_STORES);
                        events.docks_felled += 1;
                        let pos = port.dock_position(j);
                        self.effects.push(Effect {
                            body: body(&mut self.serial, pos, 0.),
                            height: 3.2,
                            kind: EffectKind::Demolition { dock: true },
                            age: 0.,
                        });
                    }
                }
                let port = &mut self.ports[i];
                for j in 0..port.factories().len() {
                    if port.factories()[j].live()
                        && near(port.factory_position(j))
                        && port.damage_factory(j, share)
                    {
                        events.recovered += self.rewards.at_once(FACTORY_STORES);
                        let pos = port.factory_position(j);
                        let height = port.factory_bottom(j);
                        self.effects.push(Effect {
                            body: body(&mut self.serial, pos, 0.),
                            height,
                            kind: EffectKind::Demolition { dock: false },
                            age: 0.,
                        });
                    }
                }
                let port = &mut self.ports[i];
                let base = port.body.clone();
                for gun in &mut port.turrets {
                    if gun.live() && near(gun.position(&base)) {
                        gun.strength = gun.strength.saturating_sub(share);
                        if !gun.live() {
                            events.guns_silenced += 1;
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_barrel_lobs_high_and_climbs_for_a_longer_reach() {
        let near = elevation_for(150.);
        let far = elevation_for(700.);
        assert!(near > 0.6, "{near}");
        assert!(far >= REST_ELEVATION && far <= MOST_ELEVATION);
        // Every shell hangs in the air a while, however close its mark.
        let path = projectile::FlightPath::to(
            Vec3::new(0., BOMBARD_DECK, 0.),
            Vec3::new(0., 5., 150.),
            Battery::Bombard,
        )
        .unwrap();
        assert!(path.duration >= BOMBARD_HANG);
        assert!(path.trajectory().point(0.5 * path.duration).y > 30.);
    }

    const TICK: f32 = 1. / 60.;

    /// A battle on the test route with her bombard aboard, lying `off` metres seaward
    /// of the first harbour's first drydock. Returns the battle and where she lies.
    fn off_the_yard(off: f32) -> (Battle, Ship, Vec2) {
        use shipvivor_shipyard::{Frame, Module};
        let mut design = Design::heavy_destroyer();
        let at = design.modules().len() - 2;
        design
            .insert(at, Module::new(Frame::Straight, [Component::Bombard]))
            .unwrap();
        let ship = Ship::new(design);
        let mut b = Battle::for_route(
            14.,
            [
                (0., -152.),
                (168., -424.),
                (496., -300.),
                (416., 76.),
                (72., 164.),
            ]
            .map(Vec2::from),
        );
        b.raiders.clear();
        b.landmarks.clear();
        b.fit_design(ship.design(), |_| {
            (MainShell::STOCK, shipvivor_artillery::TurretLayout::Single)
        });
        b.update_mount_service(&ship);
        let port = &b.ports[0];
        let dock = port.dock_position(0);
        let out = (dock - port.body.pos).normalize_or(Vec2::X);
        (b, ship, dock + out * off)
    }

    /// Fire and fly her bombard for `seconds`, lying still at `at`.
    fn bombard(b: &mut Battle, at: Vec2, seconds: f32) -> Events {
        let mut events = Events::default();
        for _ in 0..(seconds / TICK) as usize {
            b.fire_bombards(TICK, at, 0.);
            b.advance_shots(TICK, at, &mut events);
        }
        events
    }

    #[test]
    fn the_bombard_brings_a_stout_drydock_down_in_a_few_shells() {
        let (mut b, _, at) = off_the_yard(300.);
        assert_eq!(b.bombards().len(), 1);
        let start = b.ports[0].docks()[0].strength();
        let fit = b.bombardment();
        // Its shell and the blast about it take most of a dock at a stroke, where a
        // stock four-inch round takes 2.
        assert!(f32::from(fit.damage) * (1. + BLAST_SHARE) >= 0.5 * f32::from(start));
        // Three loads and the flight of the last see the first dock down.
        let events = bombard(&mut b, at, 3. * fit.reload + 8.);
        assert!(!b.ports[0].docks()[0].live(), "{}", b.ports[0].docks()[0].strength());
        assert!(events.docks_felled >= 1);
    }

    #[test]
    fn the_bombard_holds_fire_with_no_work_in_reach_and_spares_ships() {
        let (mut b, _, _) = off_the_yard(300.);
        let far = Vec2::splat(4000.);
        bombard(&mut b, far, 30.);
        assert!(b.shots.iter().all(|s| s.battery != Battery::Bombard));
        assert!(b.bombards()[0].reload == 0.);
        // A shell that comes down on a ship does only a sliver of its damage.
        assert!(f32::from(b.bombardment().damage) * ON_SHIPS < 2.);
    }

    #[test]
    fn a_refitted_bombard_loads_quicker_and_hits_harder() {
        let (mut b, _, at) = off_the_yard(300.);
        b.fit_bombard(Bombardment {
            reload: 6.,
            damage: 18,
            ..Bombardment::STOCK
        });
        let events = bombard(&mut b, at, 2. * 6. + 8.);
        assert!(events.docks_felled >= 1);
    }
}
