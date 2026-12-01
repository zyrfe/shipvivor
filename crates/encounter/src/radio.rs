//! Signal posts on the approaches to concealed harbours.
use super::{Battle, EnemyClass, Landmark, LandmarkKind, Vec2, fairway_point, fairway_run};

const RANGE: f32 = 360.;
const TRANSMIT: f32 = 5.;

#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct RadioPost {
    pub port: usize,
    pub signal: f32,
    pub transmitted: bool,
    remaining: u8,
    delay: f32,
}

impl RadioPost {
    fn watching(port: usize) -> Self {
        Self {
            port,
            signal: 0.,
            transmitted: false,
            remaining: 0,
            delay: 0.,
        }
    }
}

// Enclose the cruiser’s camera boom at one end and the whole patrol boat at the other.
pub(super) fn cover_needed(t: f32, player_hull: super::Hull) -> Vec2 {
    let boom = super::Hull::camera_boom(player_hull.stern - super::Hull::CRUISER.stern);
    // A patrol launch is 15 m long and flies its ensign off a 4 m stern staff.
    // Include her swell and fittings. The camera pivots 3 m above the player.
    let camera = Vec2::new(boom + 2., boom + 3.);
    camera.lerp(Vec2::new(11., 7.), t)
}

pub(super) fn crest_cover(radius: f32) -> f32 {
    super::mainland_top(radius) * 0.77
}

fn screened(islands: &[Landmark], from: Vec2, berth: Vec2, hull: super::Hull) -> bool {
    let ray = berth - from;
    if ray.length_squared() < super::SPAWN_STANDOFF.powi(2) {
        return false;
    }
    islands
        .iter()
        .filter(|l| matches!(l.kind, LandmarkKind::Mainland | LandmarkKind::Glacier))
        .any(|land| {
            // Project the whole launch (bow, stern and mast), allowing for the
            // cruising camera's displacement from the player at the near end.
            let t = (land.body.pos - from).dot(ray) / ray.length_squared();
            if !(0.05..0.98).contains(&t) {
                return false;
            }
            let off = (from + ray * t).distance(land.body.pos);
            let room = cover_needed(t, hull);
            let outer = off + room.x;
            match land.kind {
                // The crenellated mainland can dip below its nominal crest.
                LandmarkKind::Mainland => {
                    outer + 12. < land.radius * super::MAINLAND_CREST
                        && crest_cover(land.radius) > room.y
                }
                // An ice cap rounds off toward the edge of its high ground.
                LandmarkKind::Glacier => {
                    let u = outer / (land.radius * 0.70);
                    u < 1. && 25. * (1. - u * u).sqrt() > room.y
                }
                _ => false,
            }
        })
}

/// Water a ship can use to approach a beacon, from the middle of the fairway
/// out to either shoulder. Charting and stationing the lookout use the same bends.
pub(super) fn approaches(fairway: &[Vec2], here: f32) -> impl Iterator<Item = Vec2> + '_ {
    [0., 80., 160., 240., 320.]
        .into_iter()
        .flat_map(move |back| {
            let run = (here - back).max(0.);
            let mid = fairway_point(fairway, run);
            let side = (fairway_point(fairway, run + 1.) - mid)
                .normalize_or_zero()
                .perp();
            [0., -90., 90., -180., 180., -270., 270.]
                .into_iter()
                .map(move |off| mid + side * off)
        })
}

impl Battle {
    pub(super) fn site_radio(&mut self) {
        if self.fairway.len() < 2 {
            return;
        }
        let mut assigned = vec![false; self.ports.len()];
        for i in 0..self.landmarks.len() {
            let land = &self.landmarks[i];
            if land.kind != LandmarkKind::Beacon {
                continue;
            }
            let here = fairway_run(&self.fairway, land.body.pos);
            let next = self
                .ports
                .iter()
                .enumerate()
                .map(|(i, p)| (i, fairway_run(&self.fairway, p.body.pos)))
                .filter(|(_, s)| *s > here + 50.)
                .min_by(|a, b| a.1.total_cmp(&b.1));
            let Some((port, _)) = next else {
                continue;
            };
            if assigned[port] {
                continue;
            }
            let berth = self.ports[port].berth();
            // Search water on both shoulders of the inbound fairway. A ship
            // rounding the outside of a bend sees a different face of the coast.
            let hidden_approach = approaches(&self.fairway, here).any(|at| {
                at.distance(land.body.pos) < RANGE
                    && screened(&self.landmarks, at, berth, super::Hull::CRUISER)
                    && self.navigable_position(at, 9.).distance(at) < 0.1
                    && super::recon::sees(
                        land.body.pos,
                        23.,
                        at,
                        RANGE,
                        &self.ports,
                        &self.landmarks,
                        &[],
                    )
            });
            if hidden_approach {
                self.landmarks[i].radio = Some(RadioPost::watching(port));
                assigned[port] = true;
            }
        }
    }

    fn radio_berth(&self, index: usize, player: Vec2, player_hull: super::Hull) -> Option<Vec2> {
        let port = &self.ports[index];
        let hull = EnemyClass::Patrol.profile().hull;
        port.docks()
            .iter()
            .enumerate()
            .filter(|(_, dock)| dock.live())
            .map(|(i, _)| {
                port.dock_berth(i) + port.body.forward() * (hull.stern - super::Hull::RAIDER.stern)
            })
            .find(|&at| {
                screened(&self.landmarks, player, at, player_hull)
                    && self.navigable_position(at, hull.radius).distance(at) < 0.1
                    && self
                        .icebergs()
                        .iter()
                        .all(|ice| ice.body.pos.distance(at) > ice.radius + hull.bow)
                    && self.raiders.iter().all(|r| {
                        r.body.pos.distance(at) > hull.bow + r.class.profile().hull.bow + 2.
                    })
            })
    }

    pub(super) fn watch_radio(&mut self, dt: f32, player: Vec2, player_hull: super::Hull) {
        for i in 0..self.landmarks.len() {
            let island = &self.landmarks[i];
            let Some(mut radio) = island.radio else {
                continue;
            };
            let Some(port) = self.ports.get(radio.port) else {
                continue;
            };
            if port.wrecked() {
                continue;
            }
            if !radio.transmitted {
                let sees = island.features[0].standing()
                    && super::recon::sees(
                        island.body.pos,
                        23.,
                        player,
                        RANGE,
                        &self.ports,
                        &self.landmarks,
                        &self.floe.icebergs,
                    );
                radio.signal = if sees {
                    (radio.signal + dt / TRANSMIT).min(1.)
                } else {
                    0.
                };
                if radio.signal >= 1. {
                    radio.transmitted = true;
                    radio.remaining = 2;
                    self.ports[radio.port].alarm = true;
                }
            } else if radio.remaining > 0 {
                radio.delay = (radio.delay - dt).max(0.);
                if radio.delay == 0.
                    && let Some(at) = self.radio_berth(radio.port, player, player_hull)
                {
                    let out = port.body.forward();
                    self.spawn(EnemyClass::Patrol, at, at + out);
                    radio.remaining -= 1;
                    radio.delay = 5.;
                }
            }
            self.landmarks[i].radio = Some(radio);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Chart, body};
    use glam::Vec3Swizzles;

    fn coast() -> (Battle, Vec2, Vec2) {
        let mut battle = Battle::chart_sector(20., &Chart::classic([Vec2::Y * 200.; 5]));
        battle.ports.truncate(1);
        battle.ports[0].body.pos = Vec2::new(900., 0.);
        battle.ports[0].body.heading = 0.;
        let berth = battle.ports[0].berth();
        let tower = berth - Vec2::X * 730.;
        let screen = berth - Vec2::X * 160.;
        battle.landmarks = vec![
            Landmark::new(
                body(&mut battle.serial, tower, 0.),
                25.,
                LandmarkKind::Beacon,
            ),
            Landmark::new(
                body(&mut battle.serial, screen, 0.),
                112.,
                LandmarkKind::Mainland,
            ),
        ];
        // A beacon on the inside shoulder of an inbound dogleg.
        battle.fairway = vec![
            tower - Vec2::X * 300. + Vec2::Y * 100.,
            tower + Vec2::Y * 100.,
            screen + Vec2::Y * 175.,
            berth + Vec2::X * 70.,
        ];
        battle.site_radio();
        assert_eq!(battle.landmarks[0].radio.unwrap().port, 0);
        (battle, tower + Vec2::Y * 100., berth - Vec2::Y * 600.)
    }
    #[test]
    fn the_camera_behind_an_extended_stern_must_also_be_screened() {
        let (battle, player, _) = coast();
        let mut long = crate::Hull::CRUISER;
        long.stern *= 3.;
        assert!(
            battle
                .radio_berth(0, player, crate::Hull::CRUISER)
                .is_some()
        );
        assert!(battle.radio_berth(0, player, long).is_none());
    }
    #[test]
    fn only_a_complete_signal_calls_patrols_and_each_launch_needs_cover() {
        let (mut b, hidden, visible) = coast();
        b.watch_radio(3., hidden, crate::Hull::CRUISER);
        assert!(b.landmarks[0].radio.unwrap().signal > 0.);
        b.watch_radio(1., visible, crate::Hull::CRUISER);
        assert_eq!(b.landmarks[0].radio.unwrap().signal, 0.);
        b.watch_radio(5., hidden, crate::Hull::CRUISER);
        assert!(b.landmarks[0].radio.unwrap().transmitted && b.ports[0].alarm);
        b.watch_radio(8., visible, crate::Hull::CRUISER);
        assert!(b.raiders.is_empty());
        b.watch_radio(0.1, hidden, crate::Hull::CRUISER);
        assert_eq!(b.raiders.len(), 1);
        // The first patrol still occupies the slip.
        b.watch_radio(6., hidden, crate::Hull::CRUISER);
        assert_eq!(b.raiders.len(), 1);
        b.raiders[0].body.pos += Vec2::Y * 80.;
        b.watch_radio(6., visible, crate::Hull::CRUISER);
        assert_eq!(b.raiders.len(), 1);
        b.watch_radio(0.1, hidden, crate::Hull::CRUISER);
        assert_eq!(b.raiders.len(), 2);
        b.raiders[1].body.pos += Vec2::Y * 100.;
        b.watch_radio(30., hidden, crate::Hull::CRUISER);
        assert_eq!(b.raiders.len(), 2);
    }
    #[test]
    fn toppling_a_transmitting_mast_prevents_the_call_and_open_harbours_keep_their_light() {
        let (mut b, player, _) = coast();
        let eye = b.landmarks[0].body.pos + Vec2::Y * 100.;
        let aim = b.landmarks[0].body.pos.extend(14.).xzy();
        let eye = eye.extend(10.).xzy();
        assert_eq!(
            b.sight(eye, (aim - eye).normalize(), aim.xz()).radio,
            Some(0)
        );
        b.watch_radio(4., player, crate::Hull::CRUISER);
        b.landmarks[0].strike(0, 30, Vec2::X, 1.);
        b.watch_radio(2., player, crate::Hull::CRUISER);
        assert!(!b.landmarks[0].radio.unwrap().transmitted);
        assert!(b.raiders.is_empty());
        b.landmarks.truncate(1);
        b.landmarks[0].radio = None;
        b.site_radio();
        assert!(b.landmarks[0].radio.is_none());
    }
}
