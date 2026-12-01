use super::{
    Battery, Battle, Blow, Body, Effect, EffectKind, Events, Landmark, MainShell, Orders, Port,
    Raider, Vec2, WingGun, bearing, body, harrier::MOORED_TOP,
};
use glam::{Vec3, Vec3Swizzles};
use shipvivor_artillery::{FireControl, Impact, Round, ShellArc};
use shipvivor_shipyard::Reach;

pub const SIGHT_LIMIT: f32 = 1400.;
/// Metres per second of a light anti-aircraft round.
pub(super) const AA_SPEED: f32 = 300.;
/// Metres a second a close-in weapon system's rounds fly: twice a pom-pom's, so the
/// stream reaches a crossing aircraft before it has moved far.
pub(super) const CIWS_SPEED: f32 = 650.;
/// A round that holes the player runs on this far inside her before it bursts.
const ROUND_RUN: f32 = 3.;
/// Height of the tops of her bays above the water, a little under her deck at 1.55 m.
const BAY_TOP: f32 = 1.2;
/// Share of its way a round keeps when it skips off plate, and of its penetration and
/// its damage.
const RICOCHET_WAY: f32 = 0.55;
const RICOCHET_KEEP: f32 = 0.5;
/// Share of its damage a round that went clean through a ship still carries beyond her.
const THROUGH_HEFT: f32 = 0.8;
/// Share of a round's damage that wears a strake, for the guns that aren't the main
/// battery's.
const LIGHT_WEAR: f32 = 0.5;

/// Seconds ahead over which her rounds still on their way to a ship that has just
/// foundered count toward breaking her: the rest of the salvo that sank her.
const AFTERSHOCK: f32 = 0.6;
/// Seconds between the points along a round's path checked against a foundering hull:
/// a few metres at any muzzle speed, short of a torpedo boat's beam.
const AFTERSHOCK_STEP: f32 = 0.004;

/// Shake `r`, who has just foundered, where each of her main and secondary rounds
/// still on its way would have struck her in the next [`AFTERSHOCK`] seconds.
pub(super) fn aftershock(shots: &[Shot], r: &mut Raider) {
    let p = r.class.profile();
    let theirs = |s: &&Shot| matches!(s.battery, Battery::Main | Battery::Secondary);
    for shot in shots.iter().filter(theirs) {
        let mut t = shot.age;
        while t <= shot.age + AFTERSHOCK {
            let at = shot.point(t);
            if at.y < 0. {
                break;
            }
            let local = r.deck_local(at.xz());
            let aboard =
                local.x.abs() <= p.hull.radius && (-p.hull.bow..=p.hull.stern).contains(&local.y);
            if aboard && at.y <= p.deck {
                r.ship
                    .shake(p.hull.bow + local.y, f32::from(shot.damage_now()));
                break;
            }
            t += AFTERSHOCK_STEP;
        }
    }
}

/// A draw from 0 to 1 fixed by a round's serial number and `draw`: whether it is the
/// lucky one.
pub(super) fn luck(id: u64, draw: u64) -> f32 {
    let mut x = id ^ draw.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^= x >> 31;
    (x >> 40) as f32 / (1_u64 << 24) as f32
}

/// The ship, or the one part of her, that a round flying on from her has already struck.
#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
struct Passed {
    ship: u64,
    /// The part it skipped off, or `None` once it has gone clean through her.
    part: Option<ShipPart>,
}

/// How a round that struck a ship flies on from her.
enum FlyOn {
    /// Clean through her, along its arc, with this share of its penetration left.
    Through { ship: u64, keep: f32 },
    /// Off the part it skipped from, on a fresh arc away from the face it met.
    Skipped {
        ship: u64,
        part: ShipPart,
        normal: Vec3,
    },
}
impl FlyOn {
    /// What becomes of a round on `part` of ship `ship` that met `plate` inches of it
    /// with `round` and came off as `impact`, if it flies on.
    fn after(
        impact: Impact,
        round: Round,
        plate: f32,
        keep: f32,
        ship: u64,
        part: ShipPart,
        normal: Vec3,
    ) -> Option<Self> {
        match impact {
            Impact::Overpenetrated => {
                let left = round.beyond(plate).penetration;
                (left > 0.).then(|| Self::Through {
                    ship,
                    keep: keep * left / round.penetration.max(1e-3),
                })
            }
            Impact::Bounced => Some(Self::Skipped { ship, part, normal }),
            _ => None,
        }
    }
}

/// The part of a round's run into her, from where it struck along its flight, that
/// lies low enough to reach her bays. `None` if the whole run stays above them, as a
/// shot skimming the deck does.
fn below_bays(at: Vec3, travel: Vec3) -> Option<[Vec3; 2]> {
    let end = at + travel * ROUND_RUN;
    let (high, low) = (at.y, end.y);
    if high.min(low) > BAY_TOP {
        return None;
    }
    if (high - low).abs() < 1e-6 || high.max(low) <= BAY_TOP {
        return Some([at, end]);
    }
    let level = at + (end - at) * ((high - BAY_TOP) / (high - low));
    Some(if high > BAY_TOP {
        [level, end]
    } else {
        [at, level]
    })
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]

pub struct Shot {
    pub body: Body,
    pub battery: Battery,
    origin: Vec2,
    velocity: Vec2,
    arc: ShellArc,
    age: f32,
    damage: u16,
    pub shell: MainShell,
    /// Visible projectile body width on the compressed sea, in scene metres.
    pub diameter: f32,
    /// Seconds after firing that a time-fused round bursts, if nothing stops it first.
    fuse: Option<f32>,
    /// Share of its penetration the round still has: less once it has gone clean
    /// through a ship or skipped off one.
    keep: f32,
    /// Share of its damage it still carries.
    heft: f32,
    /// Seconds it had flown before its present arc began. A ricochet starts a new one.
    flown: f32,
    /// What it struck last and flies on from, so as not to strike it again on the way out.
    passed: Option<Passed>,
}

impl Shot {
    pub fn position(&self) -> Vec3 {
        self.point(self.age)
    }
    pub fn tangent(&self) -> Vec3 {
        Vec3::new(self.velocity.x, self.arc.slope(self.age), self.velocity.y).normalize()
    }
    /// Where the round was a `share` of the way back along the last `seconds` of its
    /// present arc, or along all of it while it has flown less: the path its trail
    /// hangs on, no further back than the muzzle or the plate it skipped off.
    pub fn wake(&self, seconds: f32, share: f32) -> Vec3 {
        self.point(self.age - self.age.min(seconds) * share)
    }
    /// Where on the chart the round left the muzzle.
    pub fn origin(&self) -> Vec2 {
        self.origin
    }
    /// The round has only just left the gun, on the arc it was laid on.
    pub(super) fn just_fired(&self) -> bool {
        self.age == 0. && self.flown == 0. && self.passed.is_none()
    }
    /// Lay the round `by` metres off where it would have been as it came up to `mark`,
    /// on the same arc and at the same moment, so it falls wide by as much.
    pub(super) fn lay_off(&mut self, by: Vec2, mark: Vec2) {
        let speed = self.velocity.length_squared();
        if speed < 1e-6 {
            return;
        }
        let reached = ((mark - self.origin).dot(self.velocity) / speed).max(0.05);
        self.velocity += by / reached;
    }
    /// Inches across the round. Every battery's round is drawn to the size of its gun,
    /// so its width is its calibre: under three inches from secondaries and aircraft,
    /// about five from a patrol boat, eight from a cruiser and twelve from a battleship
    /// or a shore gun.
    pub fn calibre(&self) -> f32 {
        self.diameter / 0.0254
    }
    /// The round as it meets plate `time` seconds into its present arc.
    fn round_at(&self, time: f32) -> Round {
        let flight = self.flown + time;
        let round = if self.battery == Battery::Main {
            self.shell.round_at(flight)
        } else {
            Round::plain(self.calibre(), flight)
        };
        Round {
            penetration: round.penetration * self.keep,
            ..round
        }
    }
    /// The damage it does whatever it strikes, less what it spent on the way.
    fn damage_now(&self) -> u16 {
        if self.heft >= 1. {
            self.damage
        } else {
            ((f32::from(self.damage) * self.heft).round() as u16).max(1)
        }
    }
    fn point(&self, time: f32) -> Vec3 {
        let p = self.origin + self.velocity * time;
        Vec3::new(p.x, self.arc.height(time), p.y)
    }
}

/// Where a round goes: out along a straight line over the water at its muzzle speed,
/// rising and falling on its arc.
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct Trajectory {
    origin: Vec2,
    velocity: Vec2,
    arc: ShellArc,
    /// Seconds from leaving the gun to reaching the aim, or coming down at its reach.
    pub duration: f32,
}
impl Trajectory {
    /// Where the round is `t` seconds after it leaves the gun. Past `duration` it keeps
    /// falling along the same arc.
    pub fn point(&self, t: f32) -> Vec3 {
        let p = self.origin + self.velocity * t;
        Vec3::new(p.x, self.arc.height(t), p.y)
    }
    /// Where it reaches the aim, or the point at its reach if the aim lies beyond.
    pub fn end(&self) -> Vec3 {
        self.point(self.duration)
    }
    /// Seconds until it comes down to `height`, on the way down.
    pub fn descends_to(&self, height: f32) -> Option<f32> {
        self.arc
            .contact(0., f32::MAX, height, height)
            .filter(|&t| t > 0.)
    }
}

/// The same arcade flight is used to train a mount and launch its round.
#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
pub(super) struct FlightPath {
    pub heading: f32,
    pub pitch: f32,
    muzzle: Vec2,
    velocity: Vec2,
    arc: ShellArc,
    shell: MainShell,
    diameter: f32,
    /// Seconds from the muzzle to the aim, or to the round's reach.
    pub duration: f32,
}

pub(super) const RAIDER_BORE: f32 = 0.15;
pub(super) const SECONDARY_BORE: f32 = 0.07;

impl FlightPath {
    pub fn to(mount: Vec3, target: Vec3, battery: Battery) -> Option<Self> {
        let barrel = match battery {
            Battery::Main => 4.1 * MainShell::STOCK.mount_scale(),
            Battery::Secondary | Battery::EnemySecondary | Battery::Aircraft => 1.8,
            Battery::AntiAir => 1.1,
            Battery::Ciws => 0.9,
            Battery::Raider => 2.8,
            Battery::Shore | Battery::Heavy => 8.,
            Battery::Bombard => 2.6,
        };
        Self::from_barrel(mount, target, battery, barrel)
    }

    pub fn from_barrel(mount: Vec3, target: Vec3, battery: Battery, barrel: f32) -> Option<Self> {
        Self::solve(mount, target, battery, barrel, MainShell::STOCK)
    }
    pub fn main(mount: Vec3, target: Vec3, shell: MainShell) -> Option<Self> {
        Self::solve(
            mount,
            target,
            Battery::Main,
            4.1 * shell.mount_scale(),
            shell,
        )
    }
    fn solve(
        mount: Vec3,
        target: Vec3,
        battery: Battery,
        barrel: f32,
        shell: MainShell,
    ) -> Option<Self> {
        let (speed, reach) = ballistics(battery, shell);
        let offset = target.xz() - mount.xz();
        let dir = offset.try_normalize()?;
        let muzzle = mount.xz() + dir * barrel.min(offset.length() * 0.5);
        let distance = muzzle.distance(target.xz()).min(reach);
        // A bombard's shell hangs high a while whatever the range.
        let duration = if battery == Battery::Bombard {
            super::bombard::BOMBARD_HANG + distance / speed
        } else {
            (distance / speed).max(0.015)
        };
        let speed = distance / duration;
        let arc = if battery == Battery::Heavy {
            ShellArc::lobbed(mount.y, target.y, duration, super::ranging::HEAVY_DROP)
        } else {
            ShellArc::between(mount.y, target.y, duration)
        };
        let diameter = match battery {
            Battery::Main => shell.diameter_metres(),
            Battery::Secondary | Battery::EnemySecondary | Battery::Aircraft => SECONDARY_BORE,
            Battery::AntiAir => 0.05,
            Battery::Ciws => 0.03,
            // The same gun asset is drawn at a different scale on each enemy class.
            Battery::Raider => RAIDER_BORE * barrel / 3.2,
            Battery::Shore => 0.32,
            Battery::Heavy => super::HEAVY_CALIBRE * 0.0254,
            Battery::Bombard => super::BOMBARD_CALIBRE * 0.0254,
        };
        Some(Self {
            diameter,
            shell,
            muzzle,
            velocity: dir * speed,
            arc,
            heading: bearing(dir),
            pitch: arc.slope(0.).atan2(speed),
            duration,
        })
    }

    pub fn trajectory(&self) -> Trajectory {
        Trajectory {
            origin: self.muzzle,
            velocity: self.velocity,
            arc: self.arc,
            duration: self.duration,
        }
    }

    /// Fire a round `inches` across in place of the battery's own: a secondary rebuilt
    /// as a gunhouse fires its bore's round, which pierces as one.
    pub fn rebore(&mut self, inches: f32) {
        self.diameter = inches * 0.0254;
    }

    pub fn offset_muzzle(&mut self, lateral: f32) {
        self.muzzle += shipvivor_compass::direction(self.heading).perp() * lateral;
    }

    /// This main-battery round laid off its mark as `fire` scatters it: over or short
    /// along the line of fire and to either side across it, by draws `seed` fixes, so a
    /// seed sails the same waters.
    pub(super) fn laid_off(self, fire: FireControl, seed: u64) -> Self {
        let start = self.muzzle.extend(self.arc.height(0.)).xzy();
        let end = self.trajectory().end();
        let flat = end.xz() - start.xz();
        let Some(dir) = flat.try_normalize() else {
            return self;
        };
        let (along, across) = fire.scatter(flat.length(), self.shell.reach());
        let draw = |n| super::ranging::spread(seed, 0, n);
        let mark = end.xz() + dir * along * draw(0) + dir.perp() * across * draw(1);
        Self::solve(
            start,
            mark.extend(end.y).xzy(),
            Battery::Main,
            0.,
            self.shell,
        )
        .unwrap_or(self)
    }

    pub fn launch(
        self,
        shots: &mut Vec<Shot>,
        effects: &mut Vec<Effect>,
        serial: &mut u64,
        battery: Battery,
        damage: u16,
    ) {
        // A close-in weapon system's rounds go twenty a second: its burst is flashed and
        // heard once, as it opens fire, not round by round.
        if battery != Battery::Ciws {
            effects.push(Effect {
                body: body(serial, self.muzzle, self.heading),
                height: self.arc.height(0.),
                kind: EffectKind::Muzzle(battery),
                age: 0.,
            });
        }
        shots.push(Shot {
            body: body(serial, self.muzzle, self.heading),
            battery,
            origin: self.muzzle,
            velocity: self.velocity,
            arc: self.arc,
            age: 0.,
            damage,
            shell: self.shell,
            diameter: self.diameter,
            fuse: matches!(battery, Battery::AntiAir | Battery::Ciws).then_some(self.duration),
            keep: 1.,
            heft: 1.,
            flown: 0.,
            passed: None,
        });
    }
}

/// Muzzle speed and greatest reach of a battery's rounds.
pub(super) fn ballistics(battery: Battery, shell: MainShell) -> (f32, f32) {
    match battery {
        Battery::Main => (shell.speed(), shell.reach()),
        Battery::AntiAir => (AA_SPEED, 2. * AA_SPEED),
        Battery::Ciws => (CIWS_SPEED, 2. * CIWS_SPEED),
        // Out past the farthest her secondaries engage: six-inch gunhouses with every
        // rangefinder.
        Battery::Secondary => (240., 560.),
        Battery::EnemySecondary | Battery::Aircraft => (240., 405.),
        // Out past the Regent's greatest reach.
        Battery::Raider => (245., 800.),
        Battery::Shore => (280., super::SHORE_RANGE + 35.),
        Battery::Heavy => (super::ranging::HEAVY_SPEED, super::ranging::HEAVY_REACH),
        Battery::Bombard => (
            super::bombard::BOMBARD_SPEED,
            shipvivor_shipyard::Bombardment::STOCK.reach * 1.5,
        ),
    }
}

/// How far a secondary's round may fall to either side of where the gun is laid, and
/// short of it or over, as shares of the range: four metres either side at 160 m, and
/// ten short or over. Most fall near the middle. A boat that turns after the gun is
/// laid is still somewhere in the pattern, and a small one is no longer hit every time.
const SECONDARY_SPREAD: (f32, f32) = (0.025, 0.06);

/// Where the round numbered `serial` from a secondary at `from` falls when the gun is
/// laid on `mark`: each round its own way off, within [`SECONDARY_SPREAD`].
pub(super) fn strewn(from: Vec3, mark: Vec3, serial: u64) -> Vec3 {
    let line = mark.xz() - from.xz();
    let off = |draw: u64| luck(serial, draw) + luck(serial, draw + 1) - 1.;
    let fall =
        mark.xz() + line.perp() * SECONDARY_SPREAD.0 * off(1) + line * SECONDARY_SPREAD.1 * off(3);
    fall.extend(mark.y).xzy()
}

/// Where a ship making `way` will be when a round from `from` reaches her.
pub(super) fn lead(from: Vec2, target: Vec2, way: Vec2, battery: Battery) -> Vec2 {
    let speed = ballistics(battery, MainShell::STOCK).0;
    let mut at = target;
    for _ in 0..3 {
        at = target + way * (from.distance(at) / speed);
    }
    at
}

pub(super) fn fire(
    shots: &mut Vec<Shot>,
    effects: &mut Vec<Effect>,
    serial: &mut u64,
    mount: Vec3,
    target: Vec3,
    battery: Battery,
    damage: u16,
) {
    if let Some(path) = FlightPath::to(mount, target, battery) {
        path.launch(shots, effects, serial, battery, damage);
    }
}

/// Entry and exit fractions of a segment through an oriented rectangular footprint.
pub(super) fn rectangle(
    a: Vec2,
    b: Vec2,
    c: Vec2,
    forward: Vec2,
    length: f32,
    width: f32,
) -> Option<(f32, f32)> {
    let (mut enter, mut exit) = (0_f32, 1_f32);
    for (axis, half) in [(forward, length), (forward.perp(), width)] {
        let start = (a - c).dot(axis);
        let delta = (b - a).dot(axis);
        if delta.abs() < 1e-6 {
            if start.abs() > half {
                return None;
            }
            continue;
        }
        let t = (-half - start) / delta;
        let u = (half - start) / delta;
        enter = enter.max(t.min(u));
        exit = exit.min(t.max(u));
    }
    (enter <= exit).then_some((enter, exit))
}

/// Entry and exit of a swept point through a circular footprint.
pub(super) fn footprint(from: Vec2, to: Vec2, center: Vec2, radius: f32) -> Option<(f32, f32)> {
    let offset = from - center;
    let delta = to - from;
    let a = delta.length_squared();
    let c = offset.length_squared() - radius * radius;
    if a < 1e-10 {
        return (c <= 0.).then_some((0., 1.));
    }
    let b = offset.dot(delta);
    let disc = b * b - a * c;
    if disc < 0. {
        return None;
    }
    let root = disc.sqrt();
    let entry = ((-b - root) / a).max(0.);
    let exit = ((-b + root) / a).min(1.);
    (entry <= exit).then_some((entry, exit))
}

fn local(raider: &Raider, p: Vec2) -> Vec2 {
    let f = raider.body.forward();
    let d = p - raider.body.pos;
    let hull = raider.class.profile().hull;
    let half = (hull.bow + hull.stern) * 0.5;
    Vec2::new(
        d.dot(f.perp()) / hull.radius,
        (d.dot(f) - (hull.bow - half)) / half,
    )
}

#[derive(Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
enum ShipPart {
    Hull,
    Tower,
    Mount(usize),
    SecondaryMount(usize),
}

impl Raider {
    fn contacts(&self, a: Vec2, b: Vec2, mut visit: impl FnMut((f32, f32), f32, f32, ShipPart)) {
        let p = self.class.profile();
        if footprint(a, b, self.body.pos, p.hull.bow + 3.).is_none() {
            return;
        }
        for (i, gun) in self.guns().iter().enumerate().filter(|(_, g)| g.live()) {
            let center = gun.base(&self.body, p);
            if let Some(span) = footprint(a, b, center.xz(), gun.radius(p)) {
                visit(span, p.deck, gun.top(p), ShipPart::Mount(i));
            }
        }
        for (i, gun) in self
            .secondaries
            .iter()
            .enumerate()
            .filter(|(_, g)| g.live())
        {
            let at = gun.station(&self.body, p);
            if let Some(span) = footprint(a, b, at.xz(), 0.84) {
                visit(span, p.deck, p.deck + 1., ShipPart::SecondaryMount(i));
            }
        }
        // The small silhouettes keep a forgiving acquisition volume: the patrol boat's,
        // a coaster's up to the top of her deck cargo and wheelhouse, and a torpedo
        // boat's up to her funnel cap.
        let small = matches!(
            self.class,
            super::EnemyClass::Patrol | super::EnemyClass::Coaster | super::EnemyClass::TorpedoBoat
        );
        let hull = if small {
            footprint(local(self, a), local(self, b), Vec2::ZERO, 1.)
        } else {
            self.hull_span(a, b)
        };
        if let Some(span) = hull {
            let roof = match self.class {
                super::EnemyClass::Patrol => 3.8,
                super::EnemyClass::Coaster => 3.,
                // Up to the top of her funnel.
                super::EnemyClass::TorpedoBoat => 2.6,
                _ => p.deck,
            };
            visit(span, 0., roof, ShipPart::Hull);
        }
        if self.class == super::EnemyClass::EscortCarrier {
            let forward = self.body.forward();
            if let Some(span) = rectangle(a, b, self.body.pos, forward, 22.8, 6.45) {
                visit(span, p.deck, crate::carrier::DECK_HEIGHT, ShipPart::Hull);
            }
            let island = self.body.pos + forward.perp() * 4.5 + forward * 2.;
            if let Some(span) = rectangle(a, b, island, forward, 4.6, 1.35) {
                visit(span, crate::carrier::DECK_HEIGHT, 9.1, ShipPart::Tower);
            }
            return;
        }
        // The central tower is also a hull target after the flagship is stripped.
        if self.class == super::EnemyClass::Frigate
            && self.works_stage() == 0
            && let Some(span) = footprint(a, b, self.body.pos, 3.25)
        {
            visit(
                span,
                p.deck + super::FRIGATE_AERIAL - 2.4,
                p.deck + super::FRIGATE_AERIAL,
                ShipPart::Tower,
            );
        }
        if let Some(span) = footprint(a, b, self.body.pos, p.hull.radius * 0.67) {
            let tiers = if self.class.is_flagship() { 3.5 } else { 2.6 };
            visit(span, p.deck, p.deck + tiers * p.gun_scale, ShipPart::Tower);
        }
    }
}

#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
enum Contact {
    Water,
    Land,
    /// A tree, sea stack or lighthouse: the landmark, and the feature's index on it.
    Feature(usize, usize),
    /// A piece of ice, by its index among the battle's icebergs.
    Ice(usize),
    Mine(usize),
    /// Her hull, or with `upperworks` the bridge and funnel standing above the deck.
    Player {
        upperworks: bool,
    },
    Raider(usize, ShipPart),
    Port(usize, PortPart),
    /// A harrier lying at a base's mooring, by its index among them.
    Moored(usize),
    /// A boss's battery or open dock gate, by its index among her works.
    Work(usize),
}

#[derive(Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(super) enum PortPart {
    Freight(super::RailTarget),
    Dock(usize),
    Factory(usize),
    Gun(usize),
    Ground,
    /// A building, truck or aircraft on the base's airfield.
    Airfield(super::AirfieldPart),
}

impl super::Port {
    /// The gunsight and flying rounds use the same building and terrain volumes.
    fn contacts(&self, a: Vec2, b: Vec2, mut visit: impl FnMut((f32, f32), f32, f32, PortPart)) {
        if let Some(r) = &self.railway {
            r.contacts(a, b, self.factories()[0].live(), &mut visit);
        }
        for i in 0..self.docks().len() {
            if let Some(span) = self.dock_span(i, a, b) {
                visit(span, 3.2, self.dock_top(i), PortPart::Dock(i));
            }
        }
        for i in 0..self.factories().len() {
            if let Some(span) = self.factory_span(i, a, b) {
                let bottom = self.factory_bottom(i);
                if bottom > 3.2 {
                    visit(span, 3.2, bottom, PortPart::Ground);
                }
                visit(span, bottom, self.factory_top(i), PortPart::Factory(i));
            }
        }
        self.industrial_contacts(a, b, |span, low, high| {
            let impact = a.lerp(b, span.0);
            let part = (0..self.production_works().len())
                .filter(|&i| self.factories()[i].live())
                .min_by(|&i, &j| {
                    self.factory_position(i)
                        .distance_squared(impact)
                        .total_cmp(&self.factory_position(j).distance_squared(impact))
                })
                .map_or(PortPart::Ground, PortPart::Factory);
            visit(span, low, high, part)
        });
        if let Some(field) = self.airfield() {
            field.contacts(a, b, |span, low, high, part| {
                visit(span, low, high, PortPart::Airfield(part));
            });
        }
        for (i, gun) in self.turrets().iter().enumerate() {
            if let Some(span) = footprint(a, b, gun.position(&self.body), gun.radius()) {
                let apron = 3.9 + gun.elevation();
                visit(span, 0., apron, PortPart::Ground);
                if gun.live() {
                    visit(span, apron, gun.top(), PortPart::Gun(i));
                } else if gun.cliff_battery() && gun.strength() > 0 {
                    visit(span, apron, gun.top(), PortPart::Ground);
                }
            }
        }
        for (center, radius, top) in self.land_volumes() {
            if let Some(span) = footprint(a, b, center, radius) {
                visit(span, 0., top, PortPart::Ground);
            }
        }
    }
}

// A structure can stand on a low shelf while a bluff or another building masks it.
// Use the same three-dimensional sightline for the crew and the player's reticle.
/// `trees` says whether a pine islet's trees stop the line. They hide what is behind
/// them from a crew, but the captain's sight passes over them.
fn first_visible(
    eye: Vec3,
    end: Vec3,
    raiders: &[Raider],
    ports: &[Port],
    landmarks: &[Landmark],
    ice: &[super::Iceberg],
    mines: &[super::Mine],
    trees: bool,
) -> Option<(f32, Contact)> {
    let hit = |span: Option<(f32, f32)>, bottom: f32, top: f32| {
        let (mut enter, mut exit) = span?;
        let dy = end.y - eye.y;
        if dy.abs() < 1e-5 {
            return (bottom..=top).contains(&eye.y).then_some(enter);
        }
        let a = (bottom - eye.y) / dy;
        let b = (top - eye.y) / dy;
        enter = enter.max(a.min(b));
        exit = exit.min(a.max(b));
        (enter <= exit).then_some(enter)
    };
    let mut best: Option<(f32, Contact)> = None;
    let mut record = |time: Option<f32>, contact| {
        if let Some(t) = time
            && best.is_none_or(|(old, _)| t < old)
        {
            best = Some((t, contact));
        }
    };
    for (i, raider) in raiders.iter().enumerate() {
        raider.contacts(eye.xz(), end.xz(), |span, low, high, part| {
            record(hit(Some(span), low, high), Contact::Raider(i, part));
        });
    }
    for (i, island) in landmarks.iter().enumerate() {
        if island.radio.is_some()
            && let Some((p, r, h)) = island.features[0].volume()
        {
            record(
                hit(footprint(eye.xz(), end.xz(), p, r), super::FOOTING, h),
                Contact::Feature(i, 0),
            );
        }
        for (center, radius, top) in island.volumes_seen(trees) {
            record(
                hit(footprint(eye.xz(), end.xz(), center, radius), 0., top),
                Contact::Land,
            );
        }
    }
    for (i, berg) in ice.iter().enumerate() {
        let (center, radius, top) = berg.volume();
        record(
            hit(footprint(eye.xz(), end.xz(), center, radius), 0., top),
            Contact::Ice(i),
        );
    }
    for (i, mine) in mines.iter().enumerate() {
        record(
            hit(footprint(eye.xz(), end.xz(), mine.body.pos, super::mines::TARGET_RADIUS), 0., super::mines::TOP),
            Contact::Mine(i),
        );
    }
    for (i, port) in ports.iter().enumerate() {
        port.contacts(eye.xz(), end.xz(), |span, low, high, part| {
            record(hit(Some(span), low, high), Contact::Port(i, part));
        });
    }
    best
}

impl WingGun {
    pub(super) fn shore_target(
        &self,
        orders: &Orders,
        range: f32,
        raiders: &[Raider],
        ports: &[Port],
        landmarks: &[Landmark],
        ice: &[super::Iceberg],
    ) -> Option<Vec3> {
        let eye = self.pivot(orders.player, orders.heading);
        let mut nearest = None;
        let mut limit = range * range;
        for (i, port) in ports.iter().enumerate() {
            let docks = (0..port.docks().len())
                .filter(|&j| port.docks()[j].live())
                .map(|j| {
                    (
                        PortPart::Dock(j),
                        port.dock_position(j),
                        (3.2 + port.dock_top(j)) * 0.5,
                    )
                });
            let guns = port
                .turrets()
                .iter()
                .enumerate()
                .filter(|(_, g)| g.live())
                .map(|(j, g)| (PortPart::Gun(j), g.position(&port.body), g.aim_height()));
            let factories = port
                .factories()
                .iter()
                .enumerate()
                .filter(|(_, f)| f.live())
                .map(|(j, _)| {
                    (
                        PortPart::Factory(j),
                        port.factory_position(j),
                        (port.factory_bottom(j) + port.factory_top(j)) * 0.5,
                    )
                });
            // On an airfield, the aircraft rolling out and the trucks as well as its works.
            let field = (port.airfield().map(|field| field.targets()).into_iter().flatten())
                .map(|(part, pos, height)| (PortPart::Airfield(part), pos, height));
            for (part, pos, height) in docks.chain(guns).chain(factories).chain(field) {
                let distance = pos.distance_squared(orders.player);
                if distance > limit || !self.covers(orders.player, orders.heading, pos) {
                    continue;
                }
                let point = pos.extend(height).xzy();
                if matches!(first_visible(eye, point, raiders, ports, landmarks, ice, &[], true),
                    Some((_,Contact::Port(hit, object))) if hit == i && object == part)
                {
                    nearest = Some(point);
                    limit = distance;
                }
            }
        }
        nearest
    }
}

#[derive(Clone, Copy, Default, serde::Serialize, serde::Deserialize)]
pub struct Sighting {
    pub freight: Option<(usize, super::RailTarget)>,
    pub radio: Option<usize>,
    pub point: Vec3,
    /// The port and drydock under the crosshair. Both indices start at zero.
    pub yard: Option<(usize, usize)>,
    /// The port and factory under the crosshair. Both indices start at zero.
    pub factory: Option<(usize, usize)>,
    pub shore_turret: Option<(usize, usize)>,
    /// The port and the part of its airfield under the crosshair.
    pub airfield: Option<(usize, super::AirfieldPart)>,
    pub ship: Option<super::EnemyClass>,
    pub ship_id: Option<u64>,
    /// Number painted on the spotting display, counting from one.
    pub turret: Option<usize>,
    pub director: Option<bool>,
    /// Drift ice under the crosshair, which the sight looks past for a contact.
    pub ice: bool,
}

impl Battle {
    pub fn sight_point(&self, eye: Vec3, ray: Vec3, fallback: Vec2) -> Vec3 {
        self.sight(eye, ray, fallback).point
    }

    /// First visible contact, shared by the main battery and the spotting display. The
    /// sight passes over trees and harriers at their moorings: the main guns never engage
    /// them, so they would only snatch the sight off what it is laid on.
    pub fn sight(&self, eye: Vec3, ray: Vec3, fallback: Vec2) -> Sighting {
        let sea = Vec3::new(fallback.x, 0., fallback.y);
        let length = (sea.xz() - eye.xz()).length() / ray.xz().length().max(0.01);
        let end = eye + ray * length;
        let best = first_visible(
            eye,
            end,
            &self.raiders,
            &self.ports,
            &self.landmarks,
            &self.floe.icebergs,
            &self.mines,
            false,
        );
        let mut sight = Sighting {
            point: sea,
            ..Sighting::default()
        };
        if let Some((time, object)) = best {
            sight.point = eye.lerp(end, time);
            match object {
                Contact::Port(i, PortPart::Gun(j)) => sight.shore_turret = Some((i, j)),
                Contact::Port(i, PortPart::Dock(j)) => sight.yard = Some((i, j)),
                Contact::Port(i, PortPart::Freight(target)) => sight.freight = Some((i, target)),
                Contact::Feature(i, _) if self.landmarks[i].radio.is_some() => {
                    sight.radio = Some(i)
                }
                Contact::Port(i, PortPart::Factory(j)) => sight.factory = Some((i, j)),
                Contact::Port(i, PortPart::Airfield(part)) => sight.airfield = Some((i, part)),
                Contact::Ice(_) => sight.ice = true,
                Contact::Raider(i, part) => {
                    let r = &self.raiders[i];
                    sight.ship = Some(r.class);
                    sight.ship_id = Some(r.body.id);
                    sight.turret = match part {
                        ShipPart::Mount(i) => Some(i + 1),
                        ShipPart::SecondaryMount(i) => Some(r.class.main_count() + i + 1),
                        ShipPart::Hull | ShipPart::Tower => None,
                    };
                    sight.director = (matches!(part, ShipPart::Tower)
                        && r.class == super::EnemyClass::Battleship)
                        .then_some(!r.director_lost);
                }
                _ => {}
            }
        }
        sight
    }

    /// What the crew of a main turret engages on its own: the nearest enemy ship it can see
    /// in its arc and reach that has found her or come within the secondaries' range, led
    /// by her way over the round's flight, or failing one, the nearest gun it can see at a
    /// base that is awake. The crew leaves sleeping ships and bases, yards and factories to
    /// the captain.
    pub(super) fn crew_target(&self, mount: &super::MainMount, orders: &Orders) -> Option<Vec3> {
        let eye = mount.pivot(orders.player, orders.heading);
        let (speed, reach) = ballistics(Battery::Main, mount.round(orders.shell));
        let fits = |p: Vec3| {
            p.xz().distance_squared(eye.xz()) <= reach * reach
                && mount.bears_on(orders.player, orders.heading, p)
        };
        let seen = |mark: Vec3| {
            first_visible(
                eye,
                mark,
                &self.raiders,
                &self.ports,
                &self.landmarks,
                &self.floe.icebergs,
                &[],
                true,
            )
            .map(|(_, contact)| contact)
        };
        let nearest = |a: &Vec3, b: &Vec3| {
            (a.xz().distance_squared(eye.xz())).total_cmp(&b.xz().distance_squared(eye.xz()))
        };
        let close = self.secondaries.range.powi(2);
        let ship = (self.raiders.iter().enumerate())
            .filter(|(_, r)| {
                r.afloat()
                    && (r.has_contact || r.body.pos.distance_squared(orders.player) <= close)
            })
            .filter_map(|(i, r)| {
                let mark = r.aim_point(orders.player);
                let flight = mark.xz().distance(eye.xz()) / speed;
                let led = mark + (r.way * flight).extend(0.).xzy();
                (fits(led) && matches!(seen(mark), Some(Contact::Raider(j, _)) if j == i))
                    .then_some(led)
            })
            .min_by(nearest);
        ship.or_else(|| {
            (self.ports.iter().enumerate())
                .filter(|(_, port)| port.roused() && !port.wrecked())
                .flat_map(|(i, port)| {
                    (port.turrets().iter().enumerate())
                        .filter(|(_, gun)| gun.live())
                        .map(move |(j, gun)| {
                            (
                                i,
                                j,
                                gun.position(&port.body).extend(gun.aim_height()).xzy(),
                            )
                        })
                })
                .filter(|&(i, j, p)| {
                    let gun = PortPart::Gun(j);
                    fits(p) && matches!(seen(p), Some(Contact::Port(h, part)) if h == i && part == gun)
                })
                .map(|(.., p)| p)
                .min_by(nearest)
        })
    }

    pub(super) fn advance_shots(&mut self, dt: f32, player: Vec2, events: &mut Events) {
        let (forward, hull) = self.keel;
        let vertices = hull.outline().map(Vec2::from);
        let local =
            |p: Vec2| Vec2::new((p - player).dot(forward.perp()), -(p - player).dot(forward));
        let fire = self.fire_control;
        let mut bursts = Vec::new();
        // Rounds that skipped off a ship, flying off on arcs of their own.
        let mut ricochets = Vec::new();
        // Rounds on an airfield, and her shells bursting near one, are settled after.
        let mut on_airfields = Vec::new();
        let mut near_airfields = Vec::new();
        // Bombard shells that burst ashore, and their damage.
        let mut blasts = Vec::new();
        // Boss works shot to pieces, settled after.
        let mut wrecked_works = Vec::new();
        self.shots.retain_mut(|shot| {
            let start = shot.age;
            // A fused round goes no farther than its burst.
            let step = shot.fuse.map_or(dt, |fuse| (fuse - start).clamp(0., dt));
            let finish = start + step;
            let a = shot.body.pos;
            let b = shot.point(finish).xz();
            let contact_time = |span: Option<(f32, f32)>, low, high| {
                let (enter, leave) = span?;
                shot.arc
                    .contact(start + enter * step, start + leave * step, low, high)
            };
            let mut first = shot
                .arc
                .contact(start, finish, 0., 0.)
                .map(|t| (t, Contact::Water));
            let mut consider = |time: Option<f32>, contact| {
                if let Some(t) = time
                    && first.is_none_or(|(old, _)| t < old)
                {
                    first = Some((t, contact));
                }
            };
            let friendly = matches!(
                shot.battery,
                Battery::Main
                    | Battery::Secondary
                    | Battery::AntiAir
                    | Battery::Ciws
                    | Battery::Bombard
            );
            for (i, berg) in self.floe.icebergs.iter().enumerate() {
                let (center, radius, top) = berg.volume();
                consider(
                    contact_time(footprint(a, b, center, radius), 0., top),
                    Contact::Ice(i),
                );
            }
            for (i, island) in self.landmarks.iter().enumerate() {
                for (center, radius, top) in island.ground() {
                    consider(
                        contact_time(footprint(a, b, center, radius), 0., top),
                        Contact::Land,
                    );
                }
                for (j, feature) in island.features.iter().enumerate() {
                    if let Some((center, radius, top)) = feature.volume() {
                        consider(
                            contact_time(footprint(a, b, center, radius), 0., top),
                            Contact::Feature(i, j),
                        );
                    }
                }
            }
            for (i, port) in self.ports.iter().enumerate() {
                port.contacts(a, b, |span, low, high, part| {
                    let object = if friendly {
                        Contact::Port(i, part)
                    } else {
                        Contact::Land
                    };
                    consider(contact_time(Some(span), low, high), object);
                });
            }
            if friendly {
                for (i, mine) in self.mines.iter().enumerate() {
                    let span = footprint(a, b, mine.body.pos, super::mines::TARGET_RADIUS);
                    consider(contact_time(span, 0., super::mines::TOP), Contact::Mine(i));
                }
                for (i, span) in self.moorings.crossings(a, b) {
                    consider(contact_time(Some(span), 0., MOORED_TOP), Contact::Moored(i));
                }
                for (i, center, radius, top) in self.rigs.work_volumes() {
                    consider(
                        contact_time(footprint(a, b, center, radius), 0., top),
                        Contact::Work(i),
                    );
                }
                let passed = shot.passed;
                // A boss gone under is out of reach of shot.
                let afloat = |r: &Raider| r.afloat() && !self.rigs.submerged(r.body.id);
                for (i, r) in self.raiders.iter().enumerate().filter(|(_, r)| afloat(r)) {
                    let id = r.body.id;
                    r.contacts(a, b, |span, low, high, part| {
                        // A round flying on from her keeps clear of what it already
                        // struck: all of her, once it has gone clean through.
                        if passed.is_some_and(|was| {
                            was.ship == id && was.part.is_none_or(|struck| struck == part)
                        }) {
                            return;
                        }
                        consider(
                            contact_time(Some(span), low, high),
                            Contact::Raider(i, part),
                        );
                    });
                }
            } else {
                let start = local(a);
                let delta = local(b) - start;
                consider(
                    contact_time(super::plating::clip_hull(&vertices, start, delta), 0., 1.55),
                    Contact::Player { upperworks: false },
                );
                // The bridge is taller than the deck, and occupies only the fore superstructure.
                let bridge_z = self.deck.bridge_z;
                let bridge = [
                    Vec2::new(-1.85, -5.1 + bridge_z),
                    Vec2::new(1.85, -5.1 + bridge_z),
                    Vec2::new(1.85, 0.9 + bridge_z),
                    Vec2::new(-1.85, 0.9 + bridge_z),
                ];
                // Her forward funnel stands within it. A round that bursts up there
                // reaches nothing below the deck.
                consider(
                    contact_time(super::plating::clip_hull(&bridge, start, delta), 1.55, 4.6),
                    Contact::Player { upperworks: true },
                );
            }
            if let Some((time, object)) = first {
                let p = shot.point(time);
                let travel = Vec3::new(shot.velocity.x, shot.arc.slope(time), shot.velocity.y)
                    .normalize_or_zero();
                let mut heading = shot.body.heading;
                let mut round = shot.round_at(time);
                let lucky = luck(shot.body.id, u64::from(shot.keep.to_bits()));
                // The damage it carries onto a ship, and onto anything else.
                let mut carried = f32::from(shot.damage) * shot.heft;
                let mut damage = shot.damage_now();
                // With plunging fire, her rounds landing far out come down through the
                // deck: harder, and deeper. A ricochet's arc starts where it skipped, so
                // it is never one.
                if shot.battery == Battery::Main {
                    let (harder, deeper) = fire.plunge(shot.origin.distance(p.xz()));
                    round.penetration *= deeper;
                    carried += f32::from(harder);
                    damage = damage.saturating_add(harder);
                }
                let mut fly_on = None;
                let mut armor_effect = |outcome: Impact, normal: Vec3| {
                    let out = if outcome == Impact::Bounced {
                        travel.reflect(normal)
                    } else {
                        normal
                    };
                    if out.xz().length_squared() > 0.0001 {
                        heading = bearing(out.xz());
                    }
                    EffectKind::Armor {
                        outcome,
                        bore: shot.shell.bore,
                        battery: shot.battery,
                    }
                };
                if let Contact::Raider(i, _) = object {
                    events.hits += 1;
                    // With suppressing fire, her main battery's hits throw the ship's gun
                    // crews off their guns, the longer the farther out.
                    if shot.battery == Battery::Main {
                        self.raiders[i].suppress(fire.suppression(p.xz().distance(player)));
                    }
                }
                // A base under Breakwater's fire is roused, whatever its stage.
                // A bombard's shell is meant for works: on a ship it does little.
                if shot.battery == Battery::Bombard
                    && matches!(object, Contact::Raider(..) | Contact::Moored(..))
                {
                    carried *= super::bombard::ON_SHIPS;
                    damage = ((f32::from(damage) * super::bombard::ON_SHIPS).round() as u16).max(1);
                }
                // Ashore, its blast reaches every work close about where it burst.
                if shot.battery == Battery::Bombard
                    && matches!(object, Contact::Port(..) | Contact::Land | Contact::Feature(..))
                {
                    blasts.push((p.xz(), damage));
                }
                if let Contact::Port(i, _) = object
                    && matches!(
                        shot.battery,
                        Battery::Main | Battery::Secondary | Battery::Bombard
                    )
                {
                    self.ports[i].alarm = true;
                }
                let mut effect_at = p;
                let kind = match object {
                    // A heavy shell throws up a column that reads from far off.
                    Contact::Water if shot.battery == Battery::Heavy => EffectKind::Column,
                    Contact::Water => EffectKind::Splash,
                    Contact::Mine(i) => {
                        let mine = self.mines.swap_remove(i);
                        effect_at = mine.body.pos.extend(0.).xzy();
                        EffectKind::MineBurst
                    }
                    Contact::Ice(i) => {
                        self.floe.icebergs[i].strike(f32::from(damage), travel.xz());
                        EffectKind::Burst
                    }
                    Contact::Land | Contact::Port(_, PortPart::Ground) => EffectKind::Burst,
                    // Whatever stands on an island takes the round, and a stack's tier or
                    // a lighthouse coming down throws up its own dust.
                    Contact::Feature(i, j) => {
                        let island = &mut self.landmarks[i];
                        if let Some((kind, at)) = island.strike(j, damage, travel.xz(), self.at_sea)
                        {
                            self.effects.push(Effect {
                                body: body(&mut self.serial, at.xz(), shot.body.heading),
                                height: at.y,
                                kind: EffectKind::Toppled(kind),
                                age: 0.,
                            });
                        }
                        EffectKind::Burst
                    }
                    Contact::Player { upperworks } => {
                        events.damage = events.damage.saturating_add(damage);
                        let at = local(p.xz());
                        let plan = |q: Vec3| {
                            let at = local(q.xz());
                            (hull.bow + at.y, at.x)
                        };
                        let track = (!upperworks)
                            .then(|| below_bays(p, travel))
                            .flatten()
                            .map(|ends| ends.map(plan));
                        events.blows.push(Blow {
                            aft: (hull.bow + at.y).clamp(0., hull.bow + hull.stern),
                            abeam: at.x,
                            damage,
                            calibre: Some(shot.calibre()),
                            reach: Reach::Track(track),
                            breach: false,
                        });
                        EffectKind::Burst
                    }
                    Contact::Port(i, PortPart::Dock(j)) => {
                        let port = &mut self.ports[i];
                        if port.damage_dock(j, damage) {
                            events.recovered += self.rewards.at_once(super::DRYDOCK_STORES);
                            events.docks_felled += 1;
                            effect_at = port.dock_position(j).extend(3.2).xzy();
                            EffectKind::Demolition { dock: true }
                        } else {
                            EffectKind::Burst
                        }
                    }
                    Contact::Port(i, PortPart::Freight(target)) => {
                        self.ports[i]
                            .railway
                            .as_mut()
                            .unwrap()
                            .strike(target, damage);
                        EffectKind::Burst
                    }
                    Contact::Port(i, PortPart::Factory(j)) => {
                        let port = &mut self.ports[i];
                        if !port.damage_factory(j, damage) {
                            EffectKind::Burst
                        } else if port.industrial_yard().is_some()
                            && j == super::IndustrialYard::FUEL_TANK
                        {
                            let tank = port.factory_position(j);
                            effect_at = tank.extend(8.).xzy();
                            // A fuel fire takes the nearby quay gun with it. The outward
                            // pickets and the protected cliff gallery are out of the blast.
                            for gun in &mut port.turrets {
                                if gun.live() && gun.position(&port.body).distance(tank) < 24. {
                                    gun.strength = 0;
                                    events.guns_silenced += 1;
                                }
                            }
                            EffectKind::FuelBlast { depot: true }
                        } else {
                            events.recovered += self.rewards.at_once(super::FACTORY_STORES);
                            effect_at =
                                if !port.is_storehouse(j) && port.industrial_collapse().is_some() {
                                    port.industrial_center().extend(11.).xzy()
                                } else {
                                    port.factory_position(j)
                                        .extend(port.factory_bottom(j))
                                        .xzy()
                                };
                            EffectKind::Demolition { dock: false }
                        }
                    }
                    Contact::Port(i, PortPart::Airfield(part)) => {
                        on_airfields.push((i, part, damage, p));
                        EffectKind::Burst
                    }
                    Contact::Port(i, PortPart::Gun(j)) => {
                        let port = &mut self.ports[i];
                        let at = port.turrets[j].position(&port.body);
                        let gun = &mut port.turrets[j];
                        let was_live = gun.live();
                        gun.strength = gun.strength.saturating_sub(damage);
                        if was_live && !gun.live() {
                            events.guns_silenced += 1;
                        }
                        if gun.live() {
                            gun.pock(at, p, shot.calibre());
                        }
                        EffectKind::Burst
                    }
                    Contact::Raider(i, ShipPart::SecondaryMount(index)) => {
                        let gun = &mut self.raiders[i].secondaries[index];
                        gun.strength = gun.strength.saturating_sub(damage);
                        if !gun.live() {
                            self.effects.push(Effect {
                                body: body(&mut self.serial, p.xz(), shot.body.heading),
                                height: p.y,
                                kind: EffectKind::MountLost(super::EnemyClass::Patrol),
                                age: 0.,
                            });
                        }
                        armor_effect(Impact::Penetrated, -travel)
                    }
                    Contact::Raider(i, ShipPart::Mount(index)) => {
                        let r = &mut self.raiders[i];
                        let (strike, normal, _, plate) =
                            r.strike_mount(index, p, travel, round, lucky);
                        let dealt = carried * strike.share;
                        if dealt > 0. && r.hit_gun(index, dealt) {
                            let gun = &r.guns[index];
                            let base = gun.base(&r.body, r.class.profile());
                            self.effects.push(Effect {
                                body: body(&mut self.serial, base.xz(), gun.bearing(&r.body)),
                                height: base.y,
                                kind: EffectKind::MountLost(r.class),
                                age: 0.,
                            });
                        }
                        if dealt > 0. && r.class == super::EnemyClass::Patrol {
                            r.hit_hull(p.xz(), dealt);
                        }
                        let part = ShipPart::Mount(index);
                        fly_on = FlyOn::after(
                            strike.impact,
                            round,
                            plate,
                            shot.keep,
                            r.body.id,
                            part,
                            normal,
                        );
                        armor_effect(strike.impact, normal)
                    }
                    Contact::Raider(i, part) => {
                        let r = &mut self.raiders[i];
                        let tower = matches!(part, ShipPart::Tower);
                        // Every round that strikes a strake on her side wears it, held or
                        // not, the light guns' less than the main battery's.
                        let wear = carried
                            * if shot.battery == Battery::Main {
                                1.
                            } else {
                                LIGHT_WEAR
                            };
                        let struck =
                            r.strike_hull(p, travel, round, tower, wear, lucky, self.at_sea);
                        let normal = struck.normal;
                        let dealt = carried * struck.share;
                        // The Parliament's bridge stands in her upperworks and takes a
                        // round there in place of her hull.
                        let bridged = r.bridge_standing();
                        if dealt > 0. {
                            if tower {
                                // Her upperworks take it, and the Parliament's bridge in
                                // them, which can be smashed while her turrets screen her.
                                if r.hit_works(dealt) {
                                    self.effects.push(Effect {
                                        body: body(&mut self.serial, p.xz(), shot.body.heading),
                                        height: p.y,
                                        kind: EffectKind::Burst,
                                        age: 0.,
                                    });
                                }
                                if bridged && r.hit_bridge(dealt) {
                                    self.effects.push(Effect {
                                        body: body(&mut self.serial, p.xz(), shot.body.heading),
                                        height: p.y,
                                        kind: EffectKind::Burst,
                                        age: 0.,
                                    });
                                }
                                if matches!(
                                    r.class,
                                    super::EnemyClass::Battleship | super::EnemyClass::Frigate
                                ) {
                                    // Her director stands in the upperworks with its own berth.
                                    if struck.impact.opened() {
                                        r.disable_director();
                                    }
                                } else if !bridged {
                                    r.hit_hull(p.xz(), dealt);
                                }
                            } else if struck.bare {
                                r.hit_bare_hull(p.xz(), dealt);
                            } else {
                                r.hit_hull(p.xz(), dealt);
                            }
                        }
                        if let Some(strake) = struck.loosed {
                            let at = r.strake_at(strake);
                            let kind = EffectKind::StrakeLost(r.class, strake as u8);
                            let heading = r.body.heading;
                            self.effects.push(Effect {
                                body: body(&mut self.serial, at.xz(), heading),
                                height: at.y,
                                kind,
                                age: 0.,
                            });
                        }
                        fly_on = FlyOn::after(
                            struck.impact,
                            round,
                            struck.plate,
                            shot.keep,
                            r.body.id,
                            part,
                            normal,
                        );
                        armor_effect(struck.impact, normal)
                    }
                    Contact::Work(i) => {
                        wrecked_works.extend(self.rigs.strike_work(i, damage));
                        EffectKind::Burst
                    }
                    Contact::Moored(i) => {
                        self.moorings.wreck(i, self.at_sea, &mut self.effects);
                        events.planes_downed += 1;
                        EffectKind::Burst
                    }
                };
                // Any round's blast brings down the trees close by where it bursts.
                for island in &mut self.landmarks {
                    island.blast(p, shot.calibre(), self.at_sea);
                }
                // Her shells' splinters wreck any harrier lying close by where they burst.
                if matches!(
                    shot.battery,
                    Battery::Main | Battery::Secondary | Battery::Bombard
                ) {
                    events.planes_downed +=
                        (self.moorings).blast(p, shot.calibre(), self.at_sea, &mut self.effects);
                    near_airfields.push((p, shot.calibre()));
                }
                // A bombard shell bursting ashore throws up the heaviest blast she makes,
                // and one falling in the sea a heavy shell's column.
                let kind = match (shot.battery, kind) {
                    (Battery::Bombard, EffectKind::Burst)
                        if !matches!(object, Contact::Raider(..)) =>
                    {
                        EffectKind::Bombarded
                    }
                    (Battery::Bombard, EffectKind::Splash) => EffectKind::Column,
                    (_, kind) => kind,
                };
                if let EffectKind::Armor {
                    battery: Battery::Main,
                    outcome,
                    ..
                } = kind
                {
                    self.last_strike = Some((outcome, 1.35));
                }
                self.effects.push(Effect {
                    body: body(&mut self.serial, effect_at.xz(), heading),
                    height: effect_at.y.max(0.),
                    kind,
                    age: 0.,
                });
                match fly_on {
                    // Clean through her, it flies on along its arc, into whatever lies
                    // beyond: with luck, another ship.
                    Some(FlyOn::Through { ship, keep }) => {
                        shot.keep = keep;
                        shot.heft *= THROUGH_HEFT;
                        shot.passed = Some(Passed { ship, part: None });
                        shot.age = time;
                        shot.body.pos = p.xz();
                        return true;
                    }
                    // Off her plate, it tumbles away slower on an arc of its own, and
                    // may yet find her upperworks, a turret, or a ship beside her.
                    Some(FlyOn::Skipped { ship, part, normal }) => {
                        let way = Vec3::new(shot.velocity.x, shot.arc.slope(time), shot.velocity.y)
                            .reflect(normal)
                            * RICOCHET_WAY;
                        if way.xz().length_squared() > 1. {
                            let from = p + normal * 0.05;
                            ricochets.push(Shot {
                                body: body(&mut self.serial, from.xz(), bearing(way.xz())),
                                battery: shot.battery,
                                origin: from.xz(),
                                velocity: way.xz(),
                                arc: ShellArc::thrown(from.y, way.y),
                                age: 0.,
                                damage: shot.damage,
                                shell: shot.shell,
                                diameter: shot.diameter,
                                fuse: None,
                                keep: shot.keep * RICOCHET_KEEP,
                                heft: shot.heft * RICOCHET_KEEP,
                                flown: shot.flown + time,
                                passed: Some(Passed {
                                    ship,
                                    part: Some(part),
                                }),
                            });
                        }
                    }
                    None => {}
                }
                return false;
            }
            if shot.fuse.is_some_and(|fuse| finish >= fuse) {
                bursts.push((shot.point(finish), shot.damage, shot.battery == Battery::Ciws));
                return false;
            }
            shot.age = finish;
            shot.body.pos = b;
            true
        });
        self.shots.extend(ricochets);
        for work in wrecked_works {
            self.work_wrecked(work, events);
        }
        self.bombard_blasts(blasts, events);
        for (at, damage, ciws) in bursts {
            self.burst_flak(at, damage, ciws, events);
        }
        for (port, part, damage, at) in on_airfields {
            let (kind, effect_at) = self.strike_airfield(port, part, damage, at, events);
            if kind != EffectKind::Burst {
                self.effects.push(Effect {
                    body: body(&mut self.serial, effect_at.xz(), 0.),
                    height: effect_at.y,
                    kind,
                    age: 0.,
                });
            }
        }
        for (at, calibre) in near_airfields {
            self.splinter_airfields(at, calibre, events);
        }
    }
}
