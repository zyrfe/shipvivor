//! A minelayer leaves a spaced string of floating hazards behind her working stern.
use super::{Battle, Blow, Body, Effect, EffectKind, Events, Orders, Raider, body};
use glam::Vec2;

/// Radius of the red casing. Its pale-tipped horns stand proud of it.
pub const MINE_RADIUS: f32 = 1.32;
pub(super) const TOP: f32 = 2.8;
// The upper horns widen the target a little for the bridge sight and shell hits.
pub(super) const TARGET_RADIUS: f32 = MINE_RADIUS * 1.65;
pub(super) const LOAD: u8 = 8;
const SPACING: f32 = 32.;
const ARM_DELAY: f32 = 3.;
const LIFETIME: f32 = 150.;
const DAMAGE: u16 = 14;

#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct Mine {
    pub body: Body,
    pub age: f32,
}

impl Raider {
    /// She can still work her mine rails while she has stock, propulsion and an intact
    /// after working deck. The eight round casings start in two rows over that bay.
    pub fn can_lay_mines(&self) -> bool {
        self.mines_left > 0
            && self.afloat()
            && !self.is_disabled()
            && !self.ship.compartments()[self.ship.compartments().len() - 2].wrecked()
    }

    pub fn mines_left(&self) -> u8 {
        self.mines_left
    }
}

impl Battle {
    pub fn mines(&self) -> &[Mine] {
        &self.mines
    }

    pub(super) fn work_mines(&mut self, dt: f32, orders: &Orders, events: &mut Events) {
        // Drop behind the moving stern. Moorings, shoals and another string's mines
        // interrupt the run instead of bunching the mines up at the obstruction.
        let nearest_drop = orders.hull.bow.max(orders.hull.stern) + 40.;
        for ship in &mut self.raiders {
            if !ship.can_lay_mines() || !ship.has_contact || ship.way.length_squared() < 4. {
                continue;
            }
            let side = if ship.mines_left.is_multiple_of(2) {
                -1.
            } else {
                1.
            };
            let forward = ship.body.forward();
            let pos = ship.body.pos - forward * (ship.class.profile().hull.stern + 1.6)
                + forward.perp() * side;
            if !(nearest_drop..450.).contains(&pos.distance(orders.player))
                || ship
                    .last_mine
                    .is_some_and(|last| last.distance_squared(pos) < SPACING * SPACING)
                || self
                    .mines
                    .iter()
                    .any(|m| m.body.pos.distance_squared(pos) < (SPACING * 0.8).powi(2))
                || self
                    .landmarks
                    .iter()
                    .any(|land| land.clear(pos, MINE_RADIUS) != pos)
                || self
                    .ports
                    .iter()
                    .any(|port| port.clear_land(pos, MINE_RADIUS) != pos)
                || self.floe.icebergs.iter().any(|ice| {
                    let (centre, radius, _) = ice.volume();
                    pos.distance_squared(centre) < (radius + MINE_RADIUS).powi(2)
                })
            {
                continue;
            }
            self.mines.push(Mine {
                body: body(&mut self.serial, pos, ship.body.heading),
                age: 0.,
            });
            self.effects.push(Effect {
                body: body(&mut self.serial, pos, ship.body.heading),
                kind: EffectKind::Splash,
                age: 0.,
                height: 0.,
            });
            ship.last_mine = Some(pos);
            ship.mines_left -= 1;
        }

        let (forward, hull) = self.keel;
        let outline = hull.outline().map(Vec2::from);
        self.mines.retain_mut(|mine| {
            mine.age += dt;
            if mine.age >= LIFETIME {
                return false;
            }
            let offset = mine.body.pos - orders.player;
            if mine.age < ARM_DELAY
                || offset.length_squared()
                    > (hull.stern.max(hull.bow) + MINE_RADIUS + hull.radius).powi(2)
            {
                return true;
            }
            let local = Vec2::new(offset.dot(forward.perp()), -offset.dot(forward));
            // The mine must touch the actual hull, including the long afterbody of a refit.
            if !outline.iter().enumerate().all(|(i, &a)| {
                let edge = outline[(i + 1) % outline.len()] - a;
                edge.perp_dot(local - a) >= -MINE_RADIUS * edge.length()
            }) {
                return true;
            }
            events.blows.push(Blow {
                aft: (hull.bow + local.y).clamp(0., hull.bow + hull.stern),
                abeam: local.x.clamp(-hull.radius, hull.radius),
                damage: DAMAGE,
                calibre: None,
                reach: shipvivor_shipyard::Reach::Bays,
                breach: true,
            });
            events.damage = events.damage.saturating_add(DAMAGE);
            self.effects.push(Effect {
                body: body(&mut self.serial, mine.body.pos, mine.body.heading),
                kind: EffectKind::MineBurst,
                age: 0.,
                height: 0.,
            });
            false
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Aim, Battery, EnemyClass, Hull, MainShell, fire};
    use glam::{Vec3, Vec3Swizzles};

    fn open_water() -> Battle {
        let mut b = Battle::for_route(
            9999.,
            [
                Vec2::NEG_Y * 150.,
                Vec2::new(160., -420.),
                Vec2::new(490., -300.),
                Vec2::new(410., 70.),
                Vec2::new(70., 160.),
            ],
        );
        b.raiders.clear();
        b.landmarks.clear();
        b.ports.clear();
        b
    }
    fn helm(player: Vec2) -> Orders {
        Orders {
            player,
            heading: 0.,
            speed: 0.,
            hull: Hull::CRUISER,
            aim: Aim::Hold,
            reload: 4.,
            shell: MainShell::STOCK,
        }
    }

    #[test]
    fn one_string_has_room_to_steer_between_it_and_stops_when_the_rack_is_empty() {
        let mut b = open_water();
        let at = Vec2::new(0., -110.);
        b.spawn(EnemyClass::Minelayer, at, at + Vec2::X);
        b.raiders[0].has_contact = true;
        b.raiders[0].way = Vec2::X * 7.;
        for i in 0..11 {
            b.raiders[0].body.pos = at + Vec2::X * (i as f32 * (SPACING + 1.));
            b.work_mines(0.01, &helm(Vec2::ZERO), &mut Events::default());
            b.work_mines(0.01, &helm(Vec2::ZERO), &mut Events::default());
        }
        assert_eq!(b.mines.len(), usize::from(LOAD));
        assert!(!b.raiders[0].can_lay_mines());
        for pair in b.mines.windows(2) {
            assert!(pair[0].body.pos.distance(pair[1].body.pos) >= SPACING);
        }
    }

    #[test]
    fn wrecking_the_working_deck_interrupts_the_string() {
        let mut b = open_water();
        let at = Vec2::new(0., -125.);
        b.spawn(EnemyClass::Minelayer, at, at + Vec2::X);
        let ship = &mut b.raiders[0];
        ship.has_contact = true;
        ship.way = Vec2::X * 7.;
        let bay = ship.ship.compartments().len() - 2;
        let (fore, aft) = ship.ship.design().span(bay);
        let damage = ship.ship.compartments()[bay].structure();
        ship.ship.strike_hull((fore + aft) * 0.5, damage);
        assert!(ship.afloat() && ship.ship.propulsion() > 0.);
        assert!(!ship.can_lay_mines());
        b.work_mines(2., &helm(Vec2::ZERO), &mut Events::default());
        assert!(b.mines.is_empty());
        assert_eq!(b.raiders[0].mines_left(), LOAD);
    }

    #[test]
    fn a_mine_arms_in_view_hits_once_and_can_be_shot_clear() {
        let mut b = open_water();
        let pos = Vec2::new(2.5, -25.);
        let fresh = Mine {
            body: body(&mut b.serial, pos, 0.),
            age: 0.,
        };
        let mut events = Events::default();
        let mut orders = helm(pos + Vec2::Y * 10.);
        b.keel = (Vec2::NEG_Y, orders.hull);
        b.mines.push(fresh);
        b.work_mines(1., &orders, &mut events);
        assert!(events.blows.is_empty() && b.mines.len() == 1);
        orders.player += Vec2::X * 12.;
        b.work_mines(ARM_DELAY, &orders, &mut events);
        assert!(
            events.blows.is_empty() && b.mines.len() == 1,
            "a turn clears it"
        );
        orders.player -= Vec2::X * 12.;
        b.work_mines(0.01, &orders, &mut events);
        b.work_mines(0.01, &orders, &mut events);
        assert_eq!(events.blows.len(), 1);
        assert!(events.blows[0].breach && b.mines.is_empty());

        b.mines.push(fresh);
        let eye = Vec3::new(0., 5., 80.);
        let target = pos.extend(1.).xzy();
        let ray = (target - eye).normalize();
        let mark = b.sight(eye, ray, pos + Vec2::NEG_Y * 100.).point;
        assert!(
            mark.distance(target) < 3.,
            "the bridge sight picks up the mine"
        );
        fire(
            &mut b.shots,
            &mut b.effects,
            &mut b.serial,
            eye,
            mark,
            Battery::Main,
            4,
        );
        b.advance_shots(2., eye.xz(), &mut events);
        assert!(b.mines.is_empty(), "the first round sweeps it");

        b.mines.push(fresh);
        let dir = (pos - eye.xz()).normalize();
        b.fire_slug(
            crate::rail::SlugLine {
                start: eye,
                dir,
                fall: (eye.y - target.y) / eye.xz().distance(pos),
                reach: 200.,
            },
            8.,
            &mut events,
        );
        assert!(b.mines.is_empty(), "a rail round can sweep it too");
        assert_eq!(
            events.blows.len(),
            1,
            "sweeping the mine does not strike the player"
        );
    }
}
