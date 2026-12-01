//! Coastal freight for the yard fitting out the sector boss. Distances run along
//! the permanent way, so coupled vehicles follow the bends one after another.
use super::projectile::{PortPart, rectangle};
use super::{Battle, Effect, EffectKind, Port, Sortie, body};
use glam::{Vec2, Vec3, Vec3Swizzles};
use std::sync::Arc;

const SPEED: f32 = 10.;
const BRAKE: f32 = 1.9;
const PITCH: f32 = 8.4;
pub const CARS: usize = 5;
const TRAINS: u8 = 3;
const GRADE: f32 = 0.022;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, serde::Serialize, serde::Deserialize)]
pub enum RailBed {
    Ledge,
    Tunnel,
    Iron,
    Stone,
    Depot,
    Siding,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum RailTarget {
    Car(usize),
    Bridge(usize),
}

#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct RailSection {
    pub start: Vec2,
    pub end: Vec2,
    pub distance: f32,
    pub length: f32,
    /// Side of the track backed by the rock cutting, in its travelling frame.
    pub cliff_side: f32,
    pub bed: RailBed,
    pub bridge: Option<usize>,
}
impl RailSection {
    pub fn level(&self) -> f32 {
        14. - GRADE * self.distance
    }
}
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct Bridge {
    pub strength: u16,
    pub fallen: Option<f32>,
}

#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
struct Fall {
    start: Vec3,
    heading: f32,
    speed: f32,
    age: f32,
}
#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
struct Car {
    hp: u16,
    fall: Option<Fall>,
}
#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct CarPose {
    pub at: Vec3,
    pub heading: f32,
    pub pitch: f32,
    pub roll: f32,
    pub wrecked: bool,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Railway {
    pub sections: Arc<[RailSection]>,
    pub bridges: [Bridge; 2],
    bounds: (Vec2, Vec2),
    cars: [Car; CARS],
    lead: f32,
    speed: f32,
    next: f32,
    trains: u8,
    running: bool,
    pub braking: bool,
    pub delivered: u8,
}
impl Railway {
    fn plan(port: &Port, battle: &Battle) -> Self {
        let yard = port.factory_position(0);
        let out = port.body.forward();
        let berth = port.berth();
        let shore: Vec<_> = battle
            .landmarks
            .iter()
            .filter(|land| land.body.pos.distance_squared(yard) < (land.radius + 350.).powi(2))
            .map(|land| (land.body.pos, land.radius))
            .collect();
        let guns: Vec<_> = port
            .turrets()
            .iter()
            .map(|g| g.position(&port.body))
            .collect();
        // Try both banks and several bearings. Keep the spans over the water,
        // the track out of existing high ground and the slip's fairway clear.
        let mut best = (f32::INFINITY, Vec::new());
        for sign in [-1., 1.] {
            for turn in [-0.85_f32, -0.55, -0.25, 0., 0.25, 0.55, 0.85] {
                let axis = Vec2::from_angle(turn).rotate(out.perp() * sign);
                let mut distance = 0.;
                let mut cost = 0.;
                let mut sections = Vec::new();
                let point = |s: f32| {
                    yard - out * 7.
                        + axis * s
                        + out * (12. * (s / 41.).sin() + 6. * (s / 22.).sin())
                };
                let stations = [
                    310., 289., 266., 248., 227., 185., 165., 144., 124., 103., 63., 42., 21., 0.,
                ];
                for (i, pair) in stations.windows(2).enumerate() {
                    let (start, end) = (point(pair[0]), point(pair[1]));
                    let length = start.distance(end);
                    let (bed, bridge) = match i {
                        0 | 6 => (RailBed::Tunnel, None),
                        4 => (RailBed::Iron, Some(0)),
                        9 => (RailBed::Stone, Some(1)),
                        12 => (RailBed::Depot, None),
                        _ => (RailBed::Ledge, None),
                    };
                    for t in [0., 0.5, 1.] {
                        let p = start.lerp(end, t);
                        for &(at, radius) in &shore {
                            let inside = radius - at.distance(p);
                            if inside > -5. {
                                cost += if bridge.is_some() { 400. } else { 8. } + inside.max(0.);
                            }
                        }
                        if bridge.is_some() && p.distance(port.body.pos) < super::ISLAND_RADIUS {
                            cost += 400.;
                        }
                        cost += (60. - p.distance(berth)).max(0.) * 3.;
                        for gate in &battle.fairway {
                            cost += (65. - gate.distance(p)).max(0.) * 8.;
                        }
                        for gun in &guns {
                            cost += (14. - gun.distance(p)).max(0.) * 6.;
                        }
                    }
                    let cliff_side = if (end - start).perp().dot(out) > 0. {
                        -1.
                    } else {
                        1.
                    };
                    sections.push(RailSection {
                        start,
                        end,
                        distance,
                        length,
                        bed,
                        bridge,
                        cliff_side,
                    });
                    distance += length;
                }
                if cost < best.0 {
                    best = (cost, sections);
                }
            }
        }
        let bounds = best.1.iter().fold(
            (Vec2::splat(f32::INFINITY), Vec2::splat(f32::NEG_INFINITY)),
            |(low, high), s| (low.min(s.start).min(s.end), high.max(s.start).max(s.end)),
        );
        Self {
            bounds: (bounds.0 - 22., bounds.1 + 22.),
            sections: best.1.into(),
            bridges: [
                Bridge {
                    strength: 8,
                    fallen: None,
                },
                Bridge {
                    strength: 32,
                    fallen: None,
                },
            ],
            cars: Self::consist(),
            lead: 0.,
            speed: 0.,
            next: 8.,
            trains: 0,
            running: false,
            braking: false,
            delivered: 0,
        }
    }
    fn consist() -> [Car; CARS] {
        std::array::from_fn(|i| Car {
            hp: if i == 0 { 12 } else { 4 },
            fall: None,
        })
    }
    fn section(&self, d: f32) -> &RailSection {
        let i = self
            .sections
            .partition_point(|s| s.distance + s.length <= d);
        &self.sections[i.min(self.sections.len() - 1)]
    }
    fn on_track(&self, d: f32) -> CarPose {
        let seg = self.section(d);
        let dir = (seg.end - seg.start) / seg.length;
        let at = (seg.start + dir * (d - seg.distance))
            .extend(14. - GRADE * d)
            .xzy();
        CarPose {
            at,
            heading: super::bearing(dir),
            pitch: -GRADE.atan(),
            roll: 0.,
            wrecked: false,
        }
    }
    pub fn car(&self, i: usize) -> Option<CarPose> {
        let car = self.cars.get(i)?;
        if !self.running {
            return None;
        }
        if let Some(f) = car.fall {
            let t = f.age;
            let pos = f.start
                + (shipvivor_compass::direction(f.heading) * f.speed * t)
                    .extend(-4.9 * t * t)
                    .xzy();
            return (pos.y > -5.).then_some(CarPose {
                at: pos,
                heading: f.heading,
                pitch: -0.85 * t,
                roll: 0.22 * t * (i as f32 + 1.).sin(),
                wrecked: car.hp == 0,
            });
        }
        let d = self.lead - i as f32 * PITCH;
        let end = self.sections.last().unwrap();
        if d < 0. || d > end.distance + end.length {
            return None;
        }
        let mut pose = self.on_track(d);
        let axles = self.on_track(d + 2.4).at - self.on_track(d - 2.4).at;
        pose.heading = super::bearing(axles.xz());
        pose.wrecked = car.hp == 0;
        Some(pose)
    }
    pub fn strength(&self, target: RailTarget) -> u16 {
        match target {
            RailTarget::Car(i) => self.cars[i].hp,
            RailTarget::Bridge(i) => self.bridges[i].strength,
        }
    }
    /// Outcrop over the blind end of the first bore, where the consist appears.
    pub fn tunnel_rock(&self) -> (Vec2, f32, f32) {
        let mouth = self.sections[0];
        (
            mouth.start - (mouth.end - mouth.start) / mouth.length * 5.,
            15.,
            29.,
        )
    }

    pub fn engine_in_open(&self) -> bool {
        !matches!(
            self.section(self.lead).bed,
            RailBed::Tunnel | RailBed::Depot
        )
    }
    pub(super) fn nearby(&self, p: Vec2, reach: f32) -> bool {
        p.cmpge(self.bounds.0 - reach).all() && p.cmple(self.bounds.1 + reach).all()
    }
    pub(super) fn shores(&self) -> impl Iterator<Item = (Vec2, f32)> + '_ {
        self.sections
            .iter()
            .filter(|s| s.bridge.is_none_or(|j| self.bridges[j].strength > 0))
            .flat_map(|s| {
                let count = (s.length / 7.).ceil() as usize;
                let crag = matches!(s.bed, RailBed::Ledge | RailBed::Tunnel);
                let inland = (s.end - s.start).perp() / s.length * s.cliff_side;
                (0..count).map(move |i| {
                    (
                        s.start.lerp(s.end, (i as f32 + 0.5) / count as f32)
                            + if crag { inland * 3. } else { Vec2::ZERO },
                        if crag {
                            10.
                        } else if s.bridge.is_some() {
                            3.2
                        } else {
                            6.4
                        },
                    )
                })
            })
    }
    /// Exhaust beats follow distance rolled, so they die away under braking.
    pub fn exhaust_beat(&self) -> Option<u32> {
        (self.moving() && self.cars[0].hp > 0 && self.car(0).is_some())
            .then_some((self.lead / 3.) as u32)
    }
    pub fn moving(&self) -> bool {
        self.running && self.speed > 0.1 && self.cars[0].fall.is_none()
    }
    fn tick(&mut self, dt: f32, active: bool, accepting: bool, mut splash: impl FnMut(Vec2)) {
        for (i, bridge) in self.bridges.iter_mut().enumerate() {
            if let Some(age) = &mut bridge.fallen {
                let old = *age;
                *age += dt;
                if old < 1.7
                    && *age >= 1.7
                    && let Some(span) = self.sections.iter().find(|s| s.bridge == Some(i))
                {
                    splash(span.start.midpoint(span.end));
                }
            }
        }
        if !self.running {
            if !active || !accepting || self.trains >= TRAINS {
                return;
            }
            self.next -= dt;
            if self.next > 0. {
                return;
            }
            self.trains += 1;
            self.running = true;
            self.lead = 0.;
            self.speed = SPEED;
            self.cars = Self::consist();
        }
        let front = self.lead + 3.6;
        // The driver can see about fifty metres beyond the next portal. A span
        // cut inside stopping distance still takes the engine over the edge.
        let sight = if self.section(self.lead).bed == RailBed::Tunnel {
            22.
        } else {
            54.
        };
        let danger = self.sections.iter().any(|s| {
            s.bridge.is_some_and(|i| self.bridges[i].strength == 0)
                && s.distance + s.length > front
                && s.distance - front < sight
        });
        let dragging = self.cars[0].fall.is_some();
        self.braking = !dragging && (danger || self.cars[0].hp == 0);
        let old = self.lead;
        let v = self.speed;
        if self.braking {
            self.speed = (v - BRAKE * dt).max(0.);
        }
        if dragging {
            self.speed = self.speed.max(5.5);
        }
        self.lead += if self.braking {
            (v + self.speed) * 0.5 * dt.min(v / BRAKE)
        } else {
            self.speed * dt
        };
        for i in 0..CARS {
            let offset = i as f32 * PITCH;
            if self.cars[i].fall.is_none() {
                for s in self
                    .sections
                    .iter()
                    .filter(|s| s.bridge.is_some_and(|j| self.bridges[j].strength == 0))
                {
                    if self.lead - offset + 3.6 >= s.distance
                        && old - offset - 2.4 < s.distance + s.length
                    {
                        let pose = self.on_track(
                            (old - offset)
                                .max(s.distance - 3.6)
                                .min(s.distance + s.length),
                        );
                        self.cars[i].fall = Some(Fall {
                            start: pose.at,
                            heading: pose.heading,
                            speed: self.speed,
                            age: 0.,
                        });
                        break;
                    }
                }
            }
            if let Some(f) = &mut self.cars[i].fall {
                let water = (f.start.y / 4.9).sqrt();
                if f.age < water && f.age + dt >= water {
                    splash(
                        f.start.xz() + shipvivor_compass::direction(f.heading) * f.speed * water,
                    );
                }
                f.age += dt;
            }
        }
        let last = self.sections.last().unwrap();
        let terminal = last.distance + last.length;
        if accepting {
            for (i, car) in self.cars.iter().enumerate().skip(1) {
                let arrival = terminal + i as f32 * PITCH;
                if car.hp > 0 && car.fall.is_none() && old <= arrival && self.lead > arrival {
                    self.delivered += 1;
                }
            }
        }
        if self.lead - (CARS - 1) as f32 * PITCH > terminal {
            self.running = false;
            self.next = 33.;
        }
    }

    pub(super) fn contacts(
        &self,
        a: Vec2,
        b: Vec2,
        depot_open: bool,
        mut visit: impl FnMut((f32, f32), f32, f32, PortPart),
    ) {
        if a.min(b).cmpgt(self.bounds.1).any() || a.max(b).cmplt(self.bounds.0).any() {
            return;
        }
        for s in self.sections.iter() {
            let dir = (s.end - s.start) / s.length;
            let centre = s.start.midpoint(s.end);
            let level = s.level() - GRADE * s.length * 0.5;
            if let Some(i) = s.bridge {
                if self.bridges[i].strength == 0 {
                    continue;
                }
                if let Some(span) = rectangle(a, b, centre, dir, s.length * 0.5, 3.1) {
                    visit(
                        span,
                        level - 1.4,
                        level + 0.25,
                        PortPart::Freight(RailTarget::Bridge(i)),
                    );
                }
                if s.bed == RailBed::Stone {
                    for part in 0..12 {
                        let u = (part as f32 + 0.5) / 12.;
                        let arch = (2. * u - 1.).abs();
                        let depth = 2.2 + 8. * (1. - (1. - arch * arch).sqrt());
                        if let Some(span) =
                            rectangle(a, b, s.start.lerp(s.end, u), dir, s.length / 24., 3.12)
                        {
                            visit(
                                span,
                                level - depth - 0.4,
                                level - 1.,
                                PortPart::Freight(RailTarget::Bridge(i)),
                            );
                        }
                    }
                    for end in [0.015, 0.985] {
                        if let Some(span) =
                            rectangle(a, b, s.start.lerp(s.end, end), dir, 0.65, 3.32)
                        {
                            visit(span, 0., level, PortPart::Freight(RailTarget::Bridge(i)));
                        }
                    }
                }
                let bridge = PortPart::Freight(RailTarget::Bridge(i));
                for side in [-1., 1.] {
                    let side_centre = centre + dir.perp() * 2.85 * side;
                    let Some(side_hit) = rectangle(a, b, side_centre, dir, s.length * 0.5, 0.32)
                    else {
                        continue;
                    };
                    if s.bed == RailBed::Stone {
                        visit(side_hit, level - 1.1, level + 0.8, bridge);
                        continue;
                    }
                    visit(side_hit, level + 4.45, level + 4.95, bridge);
                    // The open panels admit fire between the truss members.
                    let panel = s.length / 10.;
                    for j in 0..10 {
                        let post = side_centre + dir * (panel * j as f32 - s.length * 0.5);
                        if let Some(u) = rectangle(a, b, post, dir, 0.16, 0.2) {
                            visit(u, level - 0.7, level + 4.8, bridge);
                        }
                        for step in 0..8 {
                            let u = (step as f32 + 0.5) / 8.;
                            let rise = 4.7 - 10.8 * (u - 0.5).abs();
                            if let Some(hit) =
                                rectangle(a, b, post + dir * panel * u, dir, panel / 16., 0.19)
                            {
                                visit(hit, level + rise - 0.8, level + rise + 0.8, bridge);
                            }
                        }
                    }
                }
                if s.bed == RailBed::Iron {
                    for j in 0..=10 {
                        if let Some(tie) =
                            rectangle(a, b, s.start.lerp(s.end, j as f32 / 10.), dir, 0.16, 3.)
                        {
                            visit(tie, level + 4.8, level + 5.2, bridge);
                        }
                    }
                }
            } else {
                if matches!(s.bed, RailBed::Ledge | RailBed::Tunnel)
                    && let Some(cliff) = rectangle(
                        a,
                        b,
                        centre + dir.perp() * 8.9 * s.cliff_side,
                        dir,
                        s.length * 0.5,
                        4.2,
                    )
                {
                    visit(cliff, 0., level + 7.5, PortPart::Ground);
                }
                let Some(span) = rectangle(a, b, centre, dir, s.length * 0.5, 4.55) else {
                    continue;
                };
                visit(span, 0., level, PortPart::Ground);
                if s.bed == RailBed::Tunnel || (s.bed == RailBed::Depot && depot_open) {
                    let (top, part) = if s.bed == RailBed::Depot {
                        (6.35, PortPart::Factory(0))
                    } else {
                        (9., PortPart::Ground)
                    };
                    visit(span, level + 5.8, level + top, part);
                    if s.bed == RailBed::Depot
                        && let Some(end) = rectangle(a, b, s.end, dir, 0.25, 4.4)
                    {
                        visit(end, level, level + 6., part);
                    }
                    for side in [-1., 1.] {
                        if let Some(wall) = rectangle(
                            a,
                            b,
                            centre + dir.perp() * 3.7 * side,
                            dir,
                            s.length * 0.5,
                            0.85,
                        ) {
                            visit(wall, level, level + 6., part);
                        }
                    }
                }
            }
        }
        for i in 0..CARS {
            if self.cars[i].fall.is_some() {
                continue;
            }
            if let Some(p) = self.car(i) {
                let dir = shipvivor_compass::direction(p.heading);
                if let Some(span) = rectangle(a, b, p.at.xz(), dir, 3.65, 1.55) {
                    let h = if p.wrecked && i > 0 { 1.05 } else { 3.7 };
                    visit(
                        span,
                        p.at.y + 0.25,
                        p.at.y + h,
                        PortPart::Freight(RailTarget::Car(i)),
                    );
                }
            }
        }
    }
    pub(super) fn strike(&mut self, target: RailTarget, hp: u16) -> bool {
        let remaining = match target {
            RailTarget::Car(i) => &mut self.cars[i].hp,
            RailTarget::Bridge(i) => &mut self.bridges[i].strength,
        };
        let was = *remaining;
        *remaining = was.saturating_sub(hp);
        let down = was > 0 && *remaining == 0;
        if down && let RailTarget::Bridge(i) = target {
            self.bridges[i].fallen = Some(0.);
        }
        down
    }
    pub fn unloading(&self) -> bool {
        let end = self.sections.last().unwrap();
        self.moving() && self.lead > end.distance + end.length
    }
    pub fn hardening(&self) -> f32 {
        1. + 0.06 * f32::from(self.delivered)
    }
}

impl Battle {
    pub(super) fn lay_railway(&mut self) {
        if self.freight_yard().is_some() {
            return;
        }
        // A circuit has no final harbour along a fairway. Its outermost yard
        // fits out the boss. On a passage she is built at the head of the channel.
        let yard = if self.fairway.is_empty() {
            (0..self.ports.len()).max_by(|&a, &b| {
                self.sortie_station(&self.ports[a])
                    .length_squared()
                    .total_cmp(&self.sortie_station(&self.ports[b]).length_squared())
            })
        } else {
            (0..self.ports.len())
                .max_by_key(|&i| (self.ports[i].stage(), self.ports[i].works_count(), i))
        };
        if let Some(i) = yard {
            self.ports[i].railway = Some(Railway::plan(&self.ports[i], self));
        }
    }
    pub fn freight_yard(&self) -> Option<(usize, &Railway)> {
        self.ports
            .iter()
            .enumerate()
            .find_map(|(i, p)| p.railway.as_ref().map(|r| (i, r)))
    }
    pub(super) fn advance_freight(&mut self, dt: f32, player: Vec2) {
        let departure = match self.flagship {
            Some(Sortie::Due(t)) => Some(t),
            _ => None,
        };
        for port in &mut self.ports {
            let accepting =
                departure.is_some() && port.factories().first().is_some_and(|f| f.live());
            let Some(r) = &mut port.railway else { continue };
            let active = port.body.pos.distance(player) < 800.
                || departure.is_some_and(|due| self.at_sea > due - 65.);
            r.tick(dt, active, accepting, |at| {
                self.effects.push(Effect {
                    body: body(&mut self.serial, at, 0.),
                    height: 0.,
                    age: 0.,
                    kind: EffectKind::Column,
                })
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Battery, Chart, EnemyClass, Events, projectile::FlightPath};

    fn battle() -> Battle {
        let gates = [
            (0., -152.),
            (168., -424.),
            (496., -300.),
            (416., 76.),
            (72., 164.),
        ]
        .map(Vec2::from);
        let mut b = Battle::chart_sector(20., &Chart::classic(gates));
        b.landmarks.clear();
        b.with_boss(EnemyClass::Commodore)
    }
    fn drive(line: &mut Railway, seconds: usize) -> usize {
        let mut splashes = 0;
        for _ in 0..seconds * 60 {
            line.tick(1. / 60., true, true, |_| splashes += 1);
        }
        splashes
    }
    fn roll() -> Railway {
        let b = battle();
        let mut line = b.freight_yard().unwrap().1.clone();
        line.next = 0.;
        drive(&mut line, 1);
        line
    }
    #[test]
    fn a_driver_brakes_for_a_distant_gap_but_a_late_cut_takes_the_consist_over() {
        let mut line = roll();
        let lip = line
            .sections
            .iter()
            .find(|s| s.bridge == Some(0))
            .unwrap()
            .distance;
        line.lead = lip - 48.;
        assert!(line.strike(RailTarget::Bridge(0), 8));
        assert_eq!(drive(&mut line, 9), 1); // only the bridge itself splashes
        assert!(line.braking && !line.moving());
        assert!(line.lead > lip - 28. && line.lead < lip - 12.);
        assert!(line.cars.iter().all(|c| c.fall.is_none()));
        let at = line.lead;
        drive(&mut line, 20);
        assert_eq!(line.lead, at);
        let mut late = roll();
        late.lead = lip - 7.;
        late.strike(RailTarget::Bridge(0), 8);
        late.tick(0.1, true, true, |_| {});
        assert!(late.braking && late.speed < SPEED);
        late.tick(0.4, true, true, |_| {});
        assert!(late.cars[0].fall.is_some() && late.cars[1].fall.is_none());
        assert_eq!(drive(&mut late, 10), CARS + 1);
        assert!(late.cars.iter().all(|c| c.fall.is_some()));
        assert_eq!(late.delivered, 0);
    }
    #[test]
    fn a_disabled_engine_coasts_to_a_stop_and_stone_outlasts_iron() {
        let mut line = roll();
        assert!(!line.strike(RailTarget::Car(0), 8));
        assert!(line.strike(RailTarget::Car(0), 4));
        let at = line.lead;
        drive(&mut line, 10);
        assert!(!line.moving() && line.lead > at + 20.);
        assert!(line.car(0).unwrap().wrecked);
        drive(&mut line, 90);
        assert_eq!((line.trains, line.delivered), (1, 0));
        assert!(line.strike(RailTarget::Bridge(0), 8));
        for _ in 0..3 {
            assert!(!line.strike(RailTarget::Bridge(1), 8));
        }
        assert!(line.strike(RailTarget::Bridge(1), 8));
    }
    #[test]
    fn only_surviving_wagonloads_harden_the_ship_that_leaves_the_receiving_yard() {
        let mut b = battle();
        let yard = b.freight_yard().unwrap().0;
        let mut control = b.clone();
        let rail = b.ports[yard].railway.as_mut().unwrap();
        drive(rail, 16);
        rail.strike(RailTarget::Car(1), 4);
        rail.strike(RailTarget::Car(3), 4);
        drive(rail, 30);
        assert_eq!(rail.delivered, 2);
        for sector in [&mut b, &mut control] {
            sector.at_sea = crate::FLAGSHIP_SORTIE;
            sector.sortie(Vec2::splat(5000.));
            assert!(matches!(sector.flagship,Some(Sortie::Sailed{port,..}) if port==yard));
        }
        let toughness = |sector: &Battle| sector.boss_ship().unwrap().ship.design().toughness;
        assert!((toughness(&b) / toughness(&control) - 1.12).abs() < 1e-4);
    }
    #[test]
    fn the_gunsight_and_live_rounds_pick_off_one_wagon_and_respect_tunnel_cover() {
        let mut b = battle();
        let yard = b.freight_yard().unwrap().0;
        let rail = b.ports[yard].railway.as_mut().unwrap();
        rail.next = 0.;
        drive(rail, 1);
        let seg = rail.sections[2];
        rail.lead = seg.distance + seg.length * 0.5 + PITCH;
        let at = rail.car(1).unwrap().at + Vec3::Y * 2.3;
        let sea = -(seg.end - seg.start).normalize().perp() * seg.cliff_side;
        let eye = at + (sea * 23.).extend(1.).xzy();
        let ray = (at - eye).normalize();
        assert_eq!(
            b.sight(eye, ray, at.xz() + ray.xz() * 12.).freight,
            Some((yard, RailTarget::Car(1)))
        );
        FlightPath::to(eye, at, Battery::Main).unwrap().launch(
            &mut b.shots,
            &mut b.effects,
            &mut b.serial,
            Battery::Main,
            4,
        );
        b.advance_shots(0.5, eye.xz(), &mut Events::default());
        let rail = b.ports[yard].railway.as_mut().unwrap();
        assert_eq!(rail.strength(RailTarget::Car(1)), 0);
        assert_eq!(rail.strength(RailTarget::Car(2)), 4);
        let tunnel = rail.sections[6];
        rail.lead = tunnel.distance + tunnel.length * 0.5;
        let at = rail.car(0).unwrap().at + Vec3::Y * 2.;
        let side = (tunnel.end - tunnel.start).normalize().perp() * -tunnel.cliff_side;
        let eye = at + (side * 22.).extend(1.).xzy();
        let sight = b.sight(eye, (at - eye).normalize(), at.xz());
        assert!(sight.freight.is_none() && sight.point.xz().distance(at.xz()) > 2.);
    }
}
