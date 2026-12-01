//! A small flight deck carries two torpedo planes. Each surviving aircraft can return,
//! rearm and fly again. There are no replacements at sea.
use crate::{Battle, Body, Raider, Warplane, body};
use glam::Vec2;
use shipvivor_shipyard::Component;

pub const DECK_HEIGHT: f32 = 4.85;
/// The two aircraft spots in the carrier's frame (starboard, forward).
pub const SPOTS: [(f32, f32); 2] = [(-2.4, 4.), (-2.4, -10.)];

#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
enum Spot {
    Aboard(f32),
    Aloft,
    Lost,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub(crate) struct AirGroup {
    spots: [Spot; SPOTS.len()],
    stagger: f32,
}
impl Default for AirGroup {
    fn default() -> Self {
        Self {
            spots: [Spot::Aboard(6.); SPOTS.len()],
            stagger: 0.,
        }
    }
}
impl AirGroup {
    pub(crate) fn recover(&mut self, spot: usize) {
        self.spots[spot] = Spot::Aboard(38.);
    }
    pub(crate) fn lose(&mut self, spot: usize) {
        self.spots[spot] = Spot::Lost;
    }
}

impl Raider {
    /// A working flight deck with at least one surviving aircraft, aboard or aloft.
    /// Rearming a recovered bomber, or waiting for it to return, keeps her in the fight.
    pub fn can_launch_bombers(&self) -> bool {
        self.air_group.as_ref().is_some_and(|group| {
            group.spots.iter().any(|spot| !matches!(spot, Spot::Lost)) && self.flight_deck_open()
        })
    }

    pub(crate) fn flight_deck_open(&self) -> bool {
        self.afloat()
            && self.works_stage() < 2
            && self
                .ship
                .fitted(Component::Catapult)
                .any(|(bay, _)| self.ship.ready(bay))
    }

    pub fn deck_aircraft(&self) -> impl Iterator<Item = usize> + '_ {
        self.air_group.iter().flat_map(|group| {
            group
                .spots
                .iter()
                .enumerate()
                .filter_map(|(i, spot)| matches!(spot, Spot::Aboard(_)).then_some(i))
        })
    }
}

impl Battle {
    pub(crate) fn launch_carrier_bombers(&mut self, dt: f32, player: Vec2) {
        let mut room = self.flight_room();
        for ship in &mut self.raiders {
            if !ship.can_launch_bombers() {
                continue;
            }
            let group = ship.air_group.as_mut().expect("operational flight deck");
            group.stagger = (group.stagger - dt).max(0.);
            for spot in &mut group.spots {
                if let Spot::Aboard(rearm) = spot {
                    *rearm = (*rearm - dt).max(0.);
                }
            }
            if room == 0
                || group.stagger > 0.
                || !ship.has_contact
                || ship.moored.is_some()
                || ship.body.pos.distance_squared(player) > 1050_f32.powi(2)
            {
                continue;
            }
            let Some(slot) = group
                .spots
                .iter()
                .position(|s| matches!(s, Spot::Aboard(t) if *t <= 0.))
            else {
                continue;
            };
            let f = ship.body.forward();
            let (side, fore) = SPOTS[slot];
            let at = ship.body.pos + f * fore + f.perp() * side;
            let plane = body(&mut self.serial, at, ship.body.heading);
            self.warplanes
                .push(Warplane::off_deck(plane, ship.body.id, slot));
            group.spots[slot] = Spot::Aloft;
            group.stagger = 3.5;
            room -= 1;
        }
    }
}

/// A carrier recovers aircraft over her stern and heading up the moving deck.
pub(crate) fn touchdown(deck: Body) -> Vec2 {
    deck.pos - deck.forward() * 12.
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Airbase, Chart, EnemyClass, Events};

    fn open_sea() -> Battle {
        let chart = Chart::classic([Vec2::splat(1800.); 5]);
        let mut battle = Battle::for_chart(1000., &chart);
        battle.raiders.clear();
        battle.landmarks.clear();
        battle.ports.clear();
        battle.spawn(EnemyClass::EscortCarrier, Vec2::new(0., -400.), Vec2::X);
        battle.raiders[0].has_contact = true;
        battle
    }

    #[test]
    fn two_bombers_leave_their_own_deck_and_aircraft_losses_are_permanent() {
        let mut b = open_sea();
        let id = b.raiders[0].body.id;
        b.raiders[0].has_contact = false;
        b.launch_carrier_bombers(30., Vec2::ZERO);
        assert_eq!(b.raiders[0].deck_aircraft().count(), 2);
        b.raiders[0].has_contact = true;
        let mut ev = Events::default();
        for slot in 0..2 {
            let carrier = &b.raiders[0];
            let (side, fore) = SPOTS[slot];
            let f = carrier.body.forward();
            let expected = carrier.body.pos + f * fore + f.perp() * side;
            b.launch_carrier_bombers(4., Vec2::ZERO);
            let plane = &b.warplanes[0];
            assert_eq!(plane.base, Airbase::Carrier(id));
            assert_eq!(plane.body.pos, expected);
            assert!(b.raiders[0].can_launch_bombers());
            b.down_warplane(0, &mut ev);
        }
        assert_eq!(ev.planes_downed, 2);
        assert!(!b.raiders[0].can_launch_bombers());
        b.launch_carrier_bombers(90., Vec2::ZERO);
        assert!(b.warplanes.is_empty());
    }

    #[test]
    fn the_deck_recovers_its_bombers_and_their_wakes_can_be_dodged() {
        for dodge in [false, true] {
            let mut b = open_sea();
            let dt = 1. / 60.;
            let mut player = Vec2::ZERO;
            let mut released = false;
            let mut recovered = false;
            let mut way = Vec2::ZERO;
            let mut hits = Events::default();
            for _ in 0..(115 * 60) {
                // A moving recovery deck, even when Breakwater is stopped.
                b.raiders[0].body.pos.x += 1.7 * dt;
                if !released && b.warplanes.is_empty() {
                    b.launch_carrier_bombers(dt, player);
                }
                b.fly_warplanes(dt, player, way, &mut hits);
                if !released && !b.torpedoes.is_empty() {
                    released = true;
                    assert!(b.torpedoes[0].body.pos.distance(player) >= 140.);
                    if dodge {
                        way = b.torpedoes[0].body.forward().perp() * 7.;
                    }
                }
                player += way * dt;
                b.advance_torpedoes(dt, player, &mut hits);
                if released && b.raiders[0].deck_aircraft().count() == 2 {
                    recovered = true;
                    break;
                }
            }
            assert!(
                released && recovered,
                "released {released}, recovered {recovered}"
            );
            assert_eq!(
                hits.damage > 0,
                !dodge,
                "damage {}, dodged {dodge}",
                hits.damage
            );
        }
    }

    #[test]
    fn knocking_out_the_aircraft_bay_stops_launches_with_planes_still_on_deck() {
        let mut b = open_sea();
        let carrier = &mut b.raiders[0];
        let (bay, _) = carrier.ship.fitted(Component::Catapult).next().unwrap();
        carrier.ship.strike_fitting(bay, 100.);
        assert!(carrier.afloat());
        assert!(!carrier.can_launch_bombers());
        b.launch_carrier_bombers(60., Vec2::ZERO);
        assert_eq!(b.raiders[0].deck_aircraft().count(), 2);
        assert!(b.warplanes.is_empty());
    }

    #[test]
    fn a_carrier_with_a_wrecked_island_cannot_launch_and_its_aircrew_leave() {
        let mut b = open_sea();
        b.launch_carrier_bombers(8., Vec2::ZERO);
        assert_eq!(b.warplanes.len(), 1);
        b.raiders[0].hit_works(100.);
        assert!(!b.raiders[0].can_launch_bombers());
        for _ in 0..600 {
            b.launch_carrier_bombers(0.1, Vec2::ZERO);
            b.fly_warplanes(0.1, Vec2::ZERO, Vec2::ZERO, &mut Events::default());
        }
        assert!(b.warplanes.is_empty() && b.torpedoes.is_empty());
    }
}
