//! Damage parties get one chance to contain a shipboard fire. New damage can start
//! another fire, while a blackened but cold gun stays cold.
use super::{Battle, EnemyClass, Raider};
use glam::{Vec2, Vec3Swizzles};

const CONTAIN: f32 = 10.;
const FOUNDER: f32 = 32.;

#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub(super) struct ShipFire {
    losses: usize,
    age: Option<f32>,
}
impl ShipFire {
    /// Put out, as an escort alongside does with her hoses.
    pub(super) fn put_out(&mut self) {
        self.age = None;
    }
}

impl Battle {
    /// Count separate ships whose working batteries have a clear damaging shot.
    pub fn threatening_ships(&self, player: Vec2, limit: usize) -> usize {
        let clear = |at, battery| {
            let Some(path) =
                super::projectile::FlightPath::to(at, player.extend(1.5).xzy(), battery)
            else {
                return false;
            };
            let arc = path.trajectory();
            let from = arc.point(0.).xz();
            let end = arc.end().xz();
            let blocks = |(center, radius, top)| {
                super::footprint(from, end, center, radius).is_some_and(|(enter, leave)| {
                    arc.point(arc.duration * enter)
                        .y
                        .min(arc.point(arc.duration * leave).y)
                        <= top
                })
            };
            !self
                .landmarks
                .iter()
                .flat_map(super::Landmark::volumes)
                .any(blocks)
                && !self
                    .ports
                    .iter()
                    .flat_map(super::Port::land_volumes)
                    .any(blocks)
                && !self
                    .icebergs()
                    .iter()
                    .map(super::Iceberg::volume)
                    .any(blocks)
        };
        self.raiders
            .iter()
            .filter(|r| r.threatens(player, clear))
            .take(limit)
            .count()
    }
}

impl Raider {
    pub fn ablaze(&self) -> bool {
        self.fire.age.is_some()
    }

    pub(super) fn fight_fire(&mut self, dt: f32) {
        let integrity = self.ship.integrity();
        let lost = self.guns.len() - self.live_guns()
            + self.secondaries.iter().filter(|gun| !gun.live()).count()
            + usize::from(self.works_stage())
            + usize::from(self.is_disabled())
            + usize::from(
                integrity
                    < if self.class == EnemyClass::Tanker {
                        0.45
                    } else {
                        0.60
                    },
            )
            + usize::from(integrity < 0.30);
        let fuel_alight = self.class != EnemyClass::Tanker || integrity < 0.45;
        if lost > self.fire.losses && self.fire.age.is_none() && fuel_alight {
            self.fire.age = Some(0.);
        }
        self.fire.losses = lost;
        let Some(previous) = self.fire.age else {
            return;
        };
        let age = previous + dt;
        self.fire.age = Some(age);
        if age < CONTAIN {
            return;
        }
        // Flagships keep independent damage parties while a main turret is still worked.
        let can_contain = self.protected()
            || self.ship.powered()
                && !self.is_disabled()
                && integrity > 0.38
                && !(self.class == EnemyClass::Tanker && integrity < 0.45)
                && !self.cooking_off();
        if can_contain {
            self.fire.age = None;
        } else if age >= FOUNDER && self.afloat() {
            self.ship.scuttle(shipvivor_shipyard::Founder::ByTheStern);
        }
    }

    /// Merchants follow their routes and torpedo boats have their own run home.
    /// A warship whose last battery or specialist equipment is lost breaks station.
    pub(super) fn should_withdraw(&self) -> bool {
        !self.class.is_merchant()
            && self.attack.is_none()
            && !(self.guns_working()
                && ((self.live_guns() > 0 && self.main_pierces())
                    || (self.secondary_pierces() && self.secondaries.iter().any(|g| g.live()))))
            && !self.can_lay_mines()
            && !self.can_launch_bombers()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Aim, Battle, Body, Hull, MainShell, Orders};
    use glam::Vec2;

    fn ship(class: EnemyClass, id: u64) -> Raider {
        Raider::new(
            Body {
                id,
                pos: Vec2::ZERO,
                heading: 0.,
            },
            class,
        )
    }

    #[test]
    fn a_knocked_out_turret_goes_cold_and_can_stay_cold() {
        let mut vessel = ship(EnemyClass::Destroyer, 12);
        assert!(vessel.hit_gun(0, 200.));
        vessel.fight_fire(0.5);
        assert!(vessel.ablaze());
        for _ in 0..80 {
            vessel.fight_fire(0.5);
        }
        assert!(!vessel.ablaze() && vessel.afloat());
        assert!(!vessel.guns()[0].live());
    }

    #[test]
    fn heavy_plate_and_unworked_or_harassing_guns_do_not_trigger_the_bridge_horn() {
        let target = Vec2::NEG_Y * 90.;
        let mut cruiser = ship(EnemyClass::Cruiser, 3);
        let mut patrol = ship(EnemyClass::Patrol, 5);
        let mut boat = ship(EnemyClass::TorpedoBoat, 7);
        for r in [&mut cruiser, &mut patrol, &mut boat] {
            r.has_contact = true;
        }
        assert!(cruiser.threatens(target, |_, _| true));
        assert!(patrol.threatens(target, |_, _| true));
        assert!(!boat.threatens(target, |_, _| true));
        patrol.opposing_plate = 6.;
        cruiser.opposing_plate = 6.;
        assert!(!patrol.threatens(target, |_, _| true));
        assert!(cruiser.threatens(target, |_, _| true));
        assert!(!cruiser.threatens(Vec2::NEG_Y * (cruiser.main_reach() + 200.), |_, _| true));
        cruiser.has_contact = false;
        assert!(!cruiser.threatens(target, |_, _| true));
        cruiser.has_contact = true;
        for index in 0..cruiser.guns.len() {
            cruiser.hit_gun(index, 100.);
        }
        assert!(!cruiser.threatens(target, |_, _| true));
    }

    #[test]
    fn a_radio_report_from_behind_a_headland_does_not_sound_the_horn() {
        let mut b = Battle::for_route(1000., [Vec2::splat(2500.); 5]);
        let player = Vec2::ZERO;
        b.raiders.clear();
        b.ports.clear();
        b.landmarks.clear();
        for n in -1..=1 {
            let mut ship = ship(EnemyClass::Cruiser, (n + 10) as u64);
            ship.body.pos = Vec2::new(n as f32 * 28., 230.);
            ship.has_contact = true;
            b.raiders.push(ship);
        }
        assert_eq!(b.threatening_ships(player, 3), 3);
        let headland = super::super::Landmark::new(
            Body {
                id: 30,
                pos: Vec2::Y * 110.,
                heading: 0.,
            },
            70.,
            super::super::LandmarkKind::Mainland,
        );
        b.landmarks.push(headland);
        assert_eq!(b.threatening_ships(player, 3), 0);
        assert_eq!(b.threatening_ships(Vec2::new(160., 130.), 3), 3);
    }

    #[test]
    fn a_disarmed_escort_breaks_station_and_opens_the_range_under_power() {
        let player = Vec2::splat(1800.);
        let mut b = Battle::for_route(
            1000.,
            [
                Vec2::ZERO,
                Vec2::X * 300.,
                Vec2::splat(300.),
                Vec2::Y * 300.,
                Vec2::ZERO,
            ],
        );
        b.raiders.clear();
        b.wing_guns.clear();
        let position = player + Vec2::X * 150.;
        b.spawn(EnemyClass::Patrol, position, player);
        b.spawn(EnemyClass::Destroyer, position + Vec2::Y * 85., player);
        let id = b.raiders[0].body.id;
        b.form_squadron(vec![id, b.raiders[1].body.id]);
        b.raiders[0].hit_gun(0, 200.);
        let orders = Orders {
            player,
            heading: 0.,
            speed: 0.,
            hull: Hull::CRUISER,
            aim: Aim::Hold,
            reload: 100.,
            shell: MainShell::STOCK,
        };
        for _ in 0..45 * 30 {
            b.step(1. / 30., &orders);
        }
        let escort = b.ship(id).unwrap();
        assert!(!escort.is_disabled() && !escort.in_squadron());
        assert!(
            escort.body.pos.distance(player) > 230.,
            "{:?}",
            escort.body.pos - player
        );
    }
}
