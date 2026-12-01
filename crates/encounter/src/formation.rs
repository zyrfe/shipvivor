//! Squadrons sail as one under a flagship. A base's squadron weighs together and its
//! heaviest ship hoists the flag, built stouter than her sisters to carry it. While she
//! leads, every ship has her part (see [`Role`]). Coming on, the heavy ships keep close
//! order on her, on her quarters or in column astern where the water is too narrow,
//! while the destroyers and patrol boats are thrown out ahead as a screen between her
//! guns and the line, and the frigate, the minelayer and the carrier keep astern. Once
//! the flagship has the ship in reach across open water, the heavy ships fan out into a
//! line of battle across her bearing, each broadside on at her own fighting range, and
//! wheel about her as the flagship does. The screen splits into two wings that swing
//! round onto her quarters and press in closer than the line. A flagship adrift has her
//! squadron close round her, between her and the ship. Once she is sunk the squadron
//! scatters, and every ship fights on as she sees fit. Ships off the slips join the
//! nearest squadron whose flagship still leads. The squadron signals what it sees, so
//! one ship's sighting is every ship's.
use super::{Battle, EnemyClass, Hull, Raider, Weight, pilotage};
use glam::Vec2;
use std::collections::VecDeque;

/// Share of her true range at which a ship lies in the line of battle. Her guns are
/// laid true there, and she is far enough out that the line has room to fan.
pub const LINE_RANGE: f32 = 0.8;
/// Metres beyond her fighting range at which a guide deploys her squadron into line,
/// and the more it takes to draw the line back into close order.
pub const DEPLOY: f32 = 380.;
const RECALL: f32 = 160.;
/// Share of its slowest ship's speed a squadron makes, so every ship has way in hand
/// to take up and hold her station.
pub const SQUADRON_PACE: f32 = 0.85;
/// Share of its slowest heavy ship's speed a squadron makes coming on before it has her
/// in reach: it closes as fast as it can and still keep order, since every minute out
/// of its own reach is a minute under her guns with no reply.
pub const APPROACH_PACE: f32 = 0.95;
/// Metres ahead of the flagship's bow that the screen lies as the squadron comes on,
/// and metres between the screen's ships abreast.
const SCREEN_AHEAD: f32 = 150.;
const SCREEN_SPACE: f32 = 70.;
/// Degrees round from the line's bearing at which the first ship of each wing lies off
/// her, and how much farther round each next ship of the wing lies.
const FLANK: f32 = 75.;
const FLANK_STEP: f32 = 14.;
/// Share of her own true range a wing presses in to: inside a well-found ship's
/// secondaries, outside a stock one's.
const PRESS: f32 = 0.8;
/// Metres astern of the flagship that the supporting ships keep, and between them.
const SUPPORT_ASTERN: f32 = 70.;
/// Metres off a flagship adrift that her squadron closes round her, between her and
/// the ship, and between its ships.
const RALLY: f32 = 60.;
const RALLY_SPACE: f32 = 45.;
/// Metres out from a boss's side that her nearest escorts keep, how much farther each
/// next rank lies, and metres between escorts abreast.
const ESCORT_OUT: f32 = 45.;
const ESCORT_STEP: f32 = 40.;
const ESCORT_SPACE: f32 = 55.;
/// Metres off a boss's side within which an escort can work on her.
const TEND_REACH: f32 = 110.;
/// Metres from a squadron's flagship within which a ship off the slips joins it.
pub const REINFORCE: f32 = 1500.;
/// Metres between hulls in the line of battle, and in column.
const LINE_SPACE: f32 = 60.;
const COLUMN_SPACE: f32 = 30.;
/// Metres between beams in close order, and the share of their length each rank of
/// escorts drops astern of the one before.
const ABREAST_SPACE: f32 = 48.;
const ECHELON: f32 = 0.45;
/// Seconds the other close order must look right before the squadron changes to it.
const DOUBT: f32 = 3.;
/// Metres apart the guide's track is marked for the ships in column astern of her.
const TRAIL_STEP: f32 = 6.;
/// Metres off her station past which a ship drops her station-keeping and makes for it.
const CATCH_UP: f32 = 120.;
/// Metres off her station, ahead of it or astern, past which she comes round and makes
/// for it rather than waiting for it to come up.
const COME_ROUND: f32 = 300.;
/// Metres ahead of her station along its course that a ship keeping it steers for. The
/// error she corrects at once is no more than this, so she eases into place.
const KEEP_LEAD: f32 = 50.;
/// Metres a second more than her station's pace a ship makes for each metre she lies
/// astern of it, and the least share of her full speed she slows to when ahead.
const TAKE_UP: f32 = 0.05;
const SLOWEST: f32 = 0.12;

/// A ship's part in her squadron for one tick.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub(super) enum Order {
    /// Lead the squadron at `pace`, a share of her full speed. In line of battle she
    /// holds the ship at `ring` metres, wheeling about her.
    Guide { pace: f32, ring: Option<f32> },
    /// Take up and hold this station on the guide.
    Keep(Station),
}

/// Where a ship keeping station should lie, and the course and speed it is making.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub(super) struct Station {
    pub at: Vec2,
    /// Unit vector of the station's course.
    pub heading: Vec2,
    pub speed: f32,
}
impl Station {
    /// The course she steers from `from` to take up the station and hold it.
    pub(super) fn course(&self, from: Vec2) -> Vec2 {
        let off = self.at - from;
        let along = off.dot(self.heading);
        if self.making_for(off, along) {
            return off.normalize_or(self.heading);
        }
        // Close to it, she steers ahead of it along its course, and comes across onto it
        // no more sharply than the lead allows. Ahead of it, she eases and lets it come up.
        let across = off.dot(self.heading.perp());
        (self.heading * (KEEP_LEAD + along.clamp(-0.5 * KEEP_LEAD, KEEP_LEAD))
            + self.heading.perp() * across.clamp(-KEEP_LEAD, KEEP_LEAD))
        .normalize_or(self.heading)
    }
    /// Whether she drops her station-keeping and makes straight for it, `off` it and
    /// `along` its course: well astern of it, or so far off it, a wing's station across
    /// the ship from her, that easing to let it come up would leave her there.
    fn making_for(&self, off: Vec2, along: f32) -> bool {
        let distance = off.length();
        distance > COME_ROUND || (distance > CATCH_UP && along > 0.)
    }
    /// The share of her full speed `full` she makes from `from`: more while she lies
    /// astern of her station, less while she is ahead of it.
    pub(super) fn throttle(&self, from: Vec2, full: f32) -> f32 {
        let off = self.at - from;
        let along = off.dot(self.heading);
        let wanted = if self.making_for(off, along) {
            full
        } else {
            self.speed + along * TAKE_UP
        };
        (wanted / full.max(0.1)).clamp(SLOWEST, 1.)
    }
}

/// The ships of one squadron and how it is sailing.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(super) struct Squadron {
    /// Body ids of the ships still in it, the flagship among them while she leads.
    ships: Vec<u64>,
    /// The flagship's id: see [`Raider::flies_flag`].
    #[serde(default)]
    flag: Option<u64>,
    /// The guide of the last tick, whose track `trail` follows.
    guide: u64,
    /// In line of battle rather than in close order.
    deployed: bool,
    /// In close order, in column astern of the guide rather than spread on her quarters.
    column: bool,
    /// Seconds the other close order has looked right.
    doubt: f32,
    /// Where the guide has been, newest first, a [`TRAIL_STEP`] apart.
    trail: VecDeque<Vec2>,
}
impl Squadron {
    pub(super) fn of(ships: Vec<u64>) -> Self {
        Self {
            guide: ships.first().copied().unwrap_or_default(),
            flag: None,
            ships,
            deployed: false,
            column: false,
            doubt: 0.,
            trail: VecDeque::new(),
        }
    }
    pub(super) fn ships(&self) -> &[u64] {
        &self.ships
    }
    pub(super) fn deployed(&self) -> bool {
        self.deployed
    }
}

/// A squadron scattered: its flagship has gone down, and every ship left in it fights
/// on for herself.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Scatter {
    /// The flagship's class and weight, and where she went down.
    pub class: EnemyClass,
    pub weight: Weight,
    pub at: Vec2,
    /// Ships left afloat that had sailed under her.
    pub ships: usize,
}

/// A ship's part in a squadron under its flag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// The heavy ships: close order on the flagship coming on, the line of battle once
    /// she is in reach.
    Line,
    /// Destroyers and patrol boats: the screen thrown out ahead of the line coming on,
    /// then two wings that swing round onto her quarters and press in.
    Wing,
    /// The spotting frigate, the minelayer and the escort carrier, which keep astern of
    /// the line out of harm's way.
    Support,
}
/// The part a ship of `class` takes in a squadron she does not lead.
pub fn role(class: EnemyClass) -> Role {
    match class {
        EnemyClass::Destroyer | EnemyClass::Patrol | EnemyClass::TorpedoBoat => Role::Wing,
        EnemyClass::Frigate | EnemyClass::Minelayer | EnemyClass::EscortCarrier => Role::Support,
        _ => Role::Line,
    }
}

/// How heavy a ship of `class` and `weight` is, the heaviest first: the order of a
/// squadron's line, whose guide is its heaviest ship.
fn precedence(class: EnemyClass, weight: Weight) -> (u8, Weight) {
    let rank = match class {
        EnemyClass::Regent => 9,
        EnemyClass::Parliament => 8,
        EnemyClass::Commodore => 7,
        EnemyClass::Battleship => 6,
        EnemyClass::Cruiser | EnemyClass::EscortCarrier => 5,
        EnemyClass::Destroyer => 4,
        EnemyClass::Frigate => 3,
        EnemyClass::Patrol | EnemyClass::Minelayer => 3,
        EnemyClass::TorpedoBoat => 2,
        EnemyClass::Freighter | EnemyClass::Coaster | EnemyClass::Tanker | EnemyClass::AmmoShip => {
            1
        }
    };
    (rank, weight)
}

/// Metres off the ship at which a ship of `class` lies in the line of battle. The
/// Regent keeps her own stand-off, and her line forms on her.
pub fn line_range(class: EnemyClass) -> f32 {
    let p = class.profile();
    if matches!(class, EnemyClass::Regent | EnemyClass::EscortCarrier) {
        p.stand_off()
    } else {
        LINE_RANGE * p.range()
    }
}

/// Where each ship after the guide lies in close order, in a squadron of `hulls` in
/// line order, the guide first: metres ahead of the guide (astern is negative) and to
/// her starboard (port is negative). The second ship takes the guide's starboard
/// quarter, the third her port quarter, and so on outward, each rank a little further
/// astern than the one inside it.
pub fn close_order(hulls: &[Hull]) -> Vec<(f32, f32)> {
    let mut wings = [(0., 0., hulls[0]); 2];
    hulls[1..]
        .iter()
        .enumerate()
        .map(|(i, hull)| {
            let (astern, abeam, inner) = &mut wings[i % 2];
            *abeam += ABREAST_SPACE + 2. * inner.radius.max(hull.radius);
            *astern += ECHELON * (inner.stern + hull.bow) + 8.;
            *inner = *hull;
            let side = if i % 2 == 0 { 1. } else { -1. };
            (-*astern, side * *abeam)
        })
        .collect()
}

/// Each ship's place along a line, in a squadron of `hulls` in line order, the guide
/// first: metres from the guide along it, to the starboard wing's end (the port wing's
/// is negative). The second ship lies next to the guide on the starboard wing, the
/// third next on the port wing, and so on outward.
fn line_places(hulls: &[Hull], space: f32) -> Vec<f32> {
    let mut ends = [(0_f32, hulls[0]); 2];
    std::iter::once(0.)
        .chain(hulls[1..].iter().enumerate().map(|(i, hull)| {
            let (run, inner) = &mut ends[i % 2];
            *run += inner.bow.max(inner.stern) + hull.bow.max(hull.stern) + space;
            *inner = *hull;
            if i % 2 == 0 { *run } else { -*run }
        }))
        .collect()
}

/// The point `run` metres astern of the newest point along `trail`, and the course
/// there, or `None` when the trail is shorter.
fn along_trail(trail: &VecDeque<Vec2>, mut run: f32) -> Option<(Vec2, Vec2)> {
    for (newer, older) in trail.iter().zip(trail.iter().skip(1)) {
        let leg = newer.distance(*older);
        if run <= leg && leg > 0. {
            let course = (*newer - *older) / leg;
            return Some((newer.lerp(*older, run / leg), course));
        }
        run -= leg;
    }
    None
}

impl Battle {
    /// Form a squadron of the ships with these ids, if there are two or more. Its
    /// heaviest ship hoists the flag.
    pub(super) fn form_squadron(&mut self, ships: Vec<u64>) {
        if ships.len() < 2 {
            return;
        }
        let mut squadron = Squadron::of(ships);
        let flagship = (self.raiders.iter_mut())
            .filter(|r| squadron.ships.contains(&r.body.id))
            .max_by_key(|r| {
                (
                    precedence(r.class, r.weight()),
                    std::cmp::Reverse(r.body.id),
                )
            });
        if let Some(flagship) = flagship {
            flagship.hoist_flag();
            squadron.flag = Some(flagship.body.id);
        }
        self.squadrons.push(squadron);
    }

    /// A warship just off the slips joins the nearest squadron whose flagship still
    /// leads it, within [`REINFORCE`] of her. Torpedo boats keep to their own runs.
    pub(super) fn join_flotilla(&mut self, id: u64) {
        let Some(ship) = self.raiders.iter().find(|r| r.body.id == id) else {
            return;
        };
        if ship.class.is_merchant() || ship.class == EnemyClass::TorpedoBoat {
            return;
        }
        let at = ship.body.pos;
        let raiders = &self.raiders;
        let flagship_at = |squadron: &Squadron| {
            let flag = squadron.flag?;
            squadron.ships.contains(&flag).then_some(())?;
            let r = raiders.iter().find(|r| r.body.id == flag)?;
            (r.afloat() && !r.is_disabled() && r.moored.is_none()).then_some(r.body.pos)
        };
        let nearest = (self.squadrons.iter_mut())
            .filter_map(|squadron| flagship_at(squadron).map(|pos| (squadron, pos)))
            .filter(|(_, pos)| pos.distance(at) <= REINFORCE)
            .min_by(|a, b| {
                a.1.distance_squared(at)
                    .total_cmp(&b.1.distance_squared(at))
            });
        if let Some((squadron, _)) = nearest {
            squadron.ships.push(id);
        }
    }

    /// A squadron signals what it sees: once any of its ships has the ship in sight or
    /// by radio, every one of them has, and they all know where she is.
    pub(super) fn signal_squadrons(&mut self, player: Vec2) {
        for squadron in &self.squadrons {
            let member = |r: &Raider| squadron.ships.contains(&r.body.id);
            if self.raiders.iter().any(|r| member(r) && r.has_contact) {
                for r in self.raiders.iter_mut().filter(|r| member(r)) {
                    r.has_contact = true;
                    r.last_sighting = Some(player);
                }
            }
        }
    }

    /// Give every ship in a squadron her order for this tick: the flagship her pace and
    /// her range as she leads, and the rest their stations by their parts. A squadron
    /// at anchor weighs together once any of it has weighed. Ships sunk or disabled
    /// fall out. A flagship adrift has the rest close round her, and a squadron whose
    /// flagship is sunk scatters. One with no flagship is led by its heaviest ship, and
    /// a squadron of one is a ship on her own.
    pub(super) fn keep_formation(&mut self, dt: f32, player: Vec2) {
        for raider in &mut self.raiders {
            raider.order = None;
        }
        let mut squadrons = std::mem::take(&mut self.squadrons);
        let ground = self.patrol_ground();
        let mut orders: Vec<(usize, Order)> = Vec::new();
        for squadron in &mut squadrons {
            let find = |id: u64| self.raiders.iter().position(|r| r.body.id == id);
            let flagship = squadron
                .flag
                .and_then(find)
                .filter(|&i| self.raiders[i].afloat());
            if let (Some(flag), None) = (squadron.flag, flagship) {
                // Her flag is down: every ship for herself.
                let left = (squadron.ships.iter())
                    .filter(|&&id| id != flag && find(id).is_some_and(|i| self.raiders[i].afloat()))
                    .count();
                let wreck = (self.sunk.iter().rev()).find(|(_, r)| r.body.id == flag);
                if let (true, Some((_, wreck))) = (left > 0, wreck) {
                    self.scattered.push(Scatter {
                        class: wreck.class,
                        weight: wreck.weight(),
                        at: wreck.body.pos,
                        ships: left,
                    });
                }
                squadron.ships.clear();
                continue;
            }
            squadron.ships.retain(|&id| {
                find(id).is_some_and(|i| {
                    let ship = &self.raiders[i];
                    ship.afloat() && !ship.is_disabled() && !ship.should_withdraw()
                })
            });
            if let Some(flag) = flagship
                && !squadron.ships.contains(&self.raiders[flag].body.id)
            {
                // She can't lead: the rest close round her to cover her.
                if self.raiders[flag].moored.is_none() {
                    let rally: Vec<usize> =
                        squadron.ships.iter().filter_map(|&id| find(id)).collect();
                    orders.extend(self.rally(flag, &rally, player));
                }
                continue;
            }
            if squadron.ships.len() < 2 {
                continue;
            }
            let mut line: Vec<usize> = squadron.ships.iter().filter_map(|&id| find(id)).collect();
            if line.iter().any(|&i| self.raiders[i].moored.is_none()) {
                for &i in &line {
                    self.raiders[i].moored.take();
                }
            }
            line.sort_by_key(|&i| {
                let r = &self.raiders[i];
                (
                    Some(i) != flagship,
                    std::cmp::Reverse(precedence(r.class, r.weight())),
                    r.body.id,
                )
            });
            if self.raiders[line[0]].moored.is_some() {
                continue;
            }
            // The heavy ships keep the line on the flagship. The rest take their parts.
            let (heavy, rest): (Vec<usize>, Vec<usize>) = (line.iter().copied())
                .partition(|&i| i == line[0] || role(self.raiders[i].class) == Role::Line);
            let wings: Vec<usize> = (rest.iter().copied())
                .filter(|&i| role(self.raiders[i].class) == Role::Wing)
                .collect();
            let support: Vec<usize> = (rest.iter().copied())
                .filter(|&i| role(self.raiders[i].class) == Role::Support)
                .collect();

            let guide = &self.raiders[heavy[0]];
            let (at, forward) = (guide.body.pos, guide.body.forward());
            if squadron.guide != guide.body.id {
                squadron.guide = guide.body.id;
                squadron.trail.clear();
            }
            if squadron
                .trail
                .front()
                .is_none_or(|p| p.distance(at) >= TRAIL_STEP)
            {
                squadron.trail.push_front(at);
            }
            let hulls: Vec<Hull> = heavy
                .iter()
                .map(|&i| self.raiders[i].class.profile().hull)
                .collect();
            let reach: f32 = line_places(&hulls, COLUMN_SPACE)
                .iter()
                .map(|run| run.abs())
                .sum::<f32>()
                + 60.;
            squadron
                .trail
                .truncate((reach / TRAIL_STEP).ceil() as usize + 2);

            // She deploys only with the ship in reach across open water.
            let range = line_range(guide.class);
            let off = at.distance(player);
            let bound = guide.last_sighting.unwrap_or(ground);
            let piloting = pilotage(&self.fairway, &self.landmarks, at, bound) != bound;
            let clear = guide.has_contact && !piloting && self.open_water(at, player);
            let out = if squadron.deployed { RECALL } else { 0. };
            squadron.deployed = clear && off < range + DEPLOY + out;

            // Coming on, the line closes as fast as its slowest heavy ship can and keep
            // order. In line of battle every ship keeps the slowest's pace.
            let pacers: &[usize] = if squadron.deployed { &line } else { &heavy };
            let share = if squadron.deployed {
                SQUADRON_PACE
            } else {
                APPROACH_PACE
            };
            let pace = share
                * pacers
                    .iter()
                    .map(|&i| self.raiders[i].class.profile().speed())
                    .fold(f32::INFINITY, f32::min);
            let speed = guide.way_on().max(0.);
            let ring = (squadron.deployed && guide.class != EnemyClass::Regent).then_some(range);
            orders.push((
                heavy[0],
                Order::Guide {
                    pace: (pace / guide.class.profile().speed()).min(1.),
                    ring,
                },
            ));
            let toward = (player - at).normalize_or(forward);
            if guide.class.is_boss() {
                // A boss's escort keeps close about her, between her and the ship, and
                // works on her as it goes.
                let escort: Vec<usize> = line[1..].to_vec();
                let room = guide.class.profile().hull.radius;
                for (i, side, rank) in self.sides(&escort, at, toward) {
                    let hull = self.raiders[i].class.profile().hull;
                    let spot = at
                        + toward * (room + hull.radius + ESCORT_OUT + ESCORT_STEP * rank)
                        + toward.perp() * side * ESCORT_SPACE * (rank + 0.5);
                    orders.push((
                        i,
                        Order::Keep(Station {
                            at: self.navigable_position(spot, hull.radius + 8.),
                            heading: forward,
                            speed,
                        }),
                    ));
                }
                let boss = heavy[0];
                let tenders = (escort.iter())
                    .filter(|&&i| {
                        let r = &self.raiders[i];
                        r.body.pos.distance(at) <= room + r.class.profile().hull.radius + TEND_REACH
                    })
                    .count();
                self.raiders[boss].tend(tenders, dt);
                continue;
            }
            let stations: Vec<Station> = if squadron.deployed {
                // The line lies across her bearing from the guide, and curves about her.
                // It unfolds from close order: the starboard wing, which lay clockwise of
                // the guide as she bore down on her, keeps that end of the line, so no
                // ship crosses another to take up her station.
                let u = -toward;
                let wheel = forward.dot(u.perp());
                let span = off.max(range);
                let places = line_places(&hulls, LINE_SPACE);
                heavy
                    .iter()
                    .zip(places)
                    .skip(1)
                    .map(|(&i, place)| {
                        let r = &self.raiders[i];
                        let turn = Vec2::from_angle(-place / span);
                        let own = line_range(r.class);
                        let out = (off + own - range).max(0.5 * own);
                        let station = player + turn.rotate(u) * out;
                        let hull = r.class.profile().hull;
                        Station {
                            at: self.navigable_position(station, hull.radius + 8.),
                            heading: turn.rotate(forward),
                            speed: speed * (1. - wheel.abs() + wheel.abs() * out / off.max(1.)),
                        }
                    })
                    .collect()
            } else {
                let abreast: Vec<Station> = close_order(&hulls)
                    .into_iter()
                    .map(|(ahead, starboard)| Station {
                        at: at + forward * ahead + forward.perp() * starboard,
                        heading: forward,
                        speed,
                    })
                    .collect();
                let fits = abreast.iter().zip(&hulls[1..]).all(|(station, hull)| {
                    self.navigable_position(station.at, hull.radius + 12.)
                        .distance_squared(station.at)
                        < 0.01
                        && self.open_water(at, station.at)
                });
                // Change only once the other order has looked right for a while.
                if fits == squadron.column {
                    squadron.doubt += dt;
                    if squadron.doubt >= DOUBT {
                        squadron.column = !fits;
                        squadron.doubt = 0.;
                    }
                } else {
                    squadron.doubt = 0.;
                }
                if squadron.column {
                    let mut run = 0.;
                    hulls
                        .windows(2)
                        .map(|pair| {
                            run += pair[0].stern + pair[1].bow + COLUMN_SPACE;
                            let (at, heading) = along_trail(&squadron.trail, run)
                                .unwrap_or((at - forward * run, forward));
                            Station { at, heading, speed }
                        })
                        .collect()
                } else {
                    abreast
                }
            };
            orders.extend(
                heavy[1..]
                    .iter()
                    .zip(stations)
                    .map(|(&i, station)| (i, Order::Keep(station))),
            );
            let bow = guide.class.profile().hull.bow;
            let stern = guide.class.profile().hull.stern;
            for (i, side, rank) in self.sides(&wings, at, toward) {
                let r = &self.raiders[i];
                let station = if squadron.deployed {
                    // A wing swings round onto her quarter, and presses in.
                    let turn = Vec2::from_angle(side * (FLANK + rank * FLANK_STEP).to_radians());
                    let out = PRESS * r.class.profile().range();
                    Station {
                        at: player + turn.rotate(-toward) * out,
                        heading: turn.rotate(forward),
                        speed,
                    }
                } else {
                    // The screen lies ahead of the flagship, between her and the ship.
                    let across = side * SCREEN_SPACE * (rank + 0.5);
                    Station {
                        at: at
                            + toward * (bow + SCREEN_AHEAD + 0.4 * across.abs())
                            + toward.perp() * across,
                        heading: forward,
                        speed,
                    }
                };
                let hull = r.class.profile().hull;
                orders.push((
                    i,
                    Order::Keep(Station {
                        at: self.navigable_position(station.at, hull.radius + 8.),
                        ..station
                    }),
                ));
            }
            for (n, &i) in support.iter().enumerate() {
                // Astern of the flagship, on the side away from the ship.
                let side = if n % 2 == 0 { 1. } else { -1. };
                let astern = stern + SUPPORT_ASTERN * (n + 1) as f32;
                let hull = self.raiders[i].class.profile().hull;
                let spot = at - toward * astern + toward.perp() * side * 0.5 * SUPPORT_ASTERN;
                orders.push((
                    i,
                    Order::Keep(Station {
                        at: self.navigable_position(spot, hull.radius + 8.),
                        heading: forward,
                        speed,
                    }),
                ));
            }
        }
        squadrons.retain(|s| s.ships.len() >= 2 || (s.flag.is_some() && !s.ships.is_empty()));
        self.squadrons = squadrons;
        for (i, order) in orders {
            self.raiders[i].order = Some(order);
        }
    }

    /// Which side of the line each of `ships` takes, and her rank outward on it, by the
    /// side of `at` she lies on now looking `toward` the ship: no ship crosses the line
    /// to her station, since nothing steers her round the ships in it.
    fn sides(&self, ships: &[usize], at: Vec2, toward: Vec2) -> Vec<(usize, f32, f32)> {
        let mut abeam: Vec<(usize, f32)> = (ships.iter())
            .map(|&i| (i, (self.raiders[i].body.pos - at).dot(toward.perp())))
            .collect();
        abeam.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        let port = abeam.len() / 2;
        let starboard = abeam.len() - port;
        abeam
            .into_iter()
            .enumerate()
            .map(|(n, (i, _))| {
                if n < starboard {
                    (i, 1., (starboard - 1 - n) as f32)
                } else {
                    (i, -1., (n - starboard) as f32)
                }
            })
            .collect()
    }

    /// Stations round a flagship adrift for the ships at `rally`: abreast between her
    /// and the ship, so what is fired at her finds them first.
    fn rally(&self, flag: usize, rally: &[usize], player: Vec2) -> Vec<(usize, Order)> {
        let flagship = &self.raiders[flag];
        let at = flagship.body.pos;
        let toward = (player - at).normalize_or(flagship.body.forward());
        let room = flagship.class.profile().hull.radius;
        rally
            .iter()
            .enumerate()
            .map(|(n, &i)| {
                let side = if n % 2 == 0 { 1. } else { -1. };
                let across = side * RALLY_SPACE * ((n / 2) as f32 + 0.5);
                let hull = self.raiders[i].class.profile().hull;
                let spot = at + toward * (room + hull.radius + RALLY) + toward.perp() * across;
                (
                    i,
                    Order::Keep(Station {
                        at: self.navigable_position(spot, hull.radius + 8.),
                        heading: toward.perp() * side,
                        speed: 0.,
                    }),
                )
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;
