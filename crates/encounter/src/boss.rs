//! Boss rigs: a capital ship refitted as a set-piece boss, with attacks the player sees
//! coming and can sail clear of.
//!
//! A rig rides on an ordinary capital hull (see [`BossKind::hull`]) and is keyed by her
//! body id, so everything else about her (her guns, plate, helm and sinking) is the
//! class's own. On top of that the rig works through a repertoire of attacks, one at a
//! time, each telegraphed on the water before it lands: rings that fill as a mortar
//! shell falls, a lane drawn ahead of her bow while the lance charges, froth where mines
//! are about to surface, a frost ring where the sea is about to freeze.
//!
//! **Phase gates.** No single burst of fire sinks her. Her hull is split into three
//! phases at [`GATES`] of her structure (and a share of the compartments she can lose).
//! A tick that would carry her past the next gate is undone, and she is warded for
//! [`WARD`] seconds while she changes phase, then fights on with a harder repertoire.
//!
//! Everything here is plain data on the [`Battle`] (`Clone` and serde) so rewind and
//! saves carry it.
use super::{
    Battery, Battle, Blow, Effect, EffectKind, EnemyClass, Events, IceShape, Mine, Orders, Raider,
    body, projectile::luck,
};
use glam::Vec2;
use shipvivor_compass::{direction, heading as bearing};

/// Shares of her designed structure at which she changes phase.
pub const GATES: [f32; 2] = [0.66, 0.33];
/// Phases she fights through.
pub const PHASES: u8 = 3;
/// Seconds she shrugs off every blow while she changes phase.
pub const WARD: f32 = 6.;
/// Seconds between her attacks shorten by these factors as her phases go by.
const TEMPO: [f32; 3] = [1., 0.8, 0.65];
/// Metres within which she brings her special attacks to bear.
const ATTACK_RANGE: f32 = 1700.;
/// How much stouter than her class a boss comes, before she is matched to the ship's
/// weight of fire as the Regent is.
const STOUTNESS: f32 = 1.5;

/// Metres from the lance's emitter to the end of its beam.
pub const LANCE_REACH: f32 = 1900.;
/// Half the width of the lance's beam, in metres.
pub const LANCE_HALF: f32 = 11.;
/// Seconds the lance charges while she swings her bow onto the ship.
const LANCE_CHARGE: f32 = 4.5;
/// Seconds the lance may charge at most: if she can't bring her bow onto the ship by
/// then, she lets the charge go and fires nothing.
const LANCE_CHARGE_MOST: f32 = 20.;
/// Radians off the ship's bearing within which she locks the lance.
const LANCE_ON: f32 = 0.1;
/// Seconds the lance holds its line, locked and glowing red, before it fires.
pub const LANCE_LOCK: f32 = 1.8;
/// Seconds the beam burns.
pub const LANCE_BURN: f32 = 2.2;
/// Radians a second she can swing her bow while the lance charges: slow enough that a
/// ship close aboard can outturn her.
const LANCE_SLEW: f32 = 0.12;
/// Seconds between the beam's bites, and what each does to a hull in it.
const LANCE_BITE: f32 = 0.2;
const LANCE_BITE_PLAYER: f32 = 6.;
const LANCE_BITE_SHIP: f32 = 9.;

/// Seconds the siege gun tracks the ship before it commits, and the shell's flight.
const SIEGE_TRACK: f32 = 3.2;
const SIEGE_FLIGHT: f32 = 2.6;

/// Metres a second the spotlight closes on the ship: a ship at speed can outrun it.
const LIGHT_SPEED: f32 = 8.;
/// Seconds the light must hold her before the guns it calls fall about her.
const LIGHT_LOCK: f32 = 2.4;
/// Seconds the light rests after it has called a salvo.
const LIGHT_REST: f32 = 3.5;

/// Metres a second of the whirlpool's stream at its strongest.
const WHIRL_PEAK: f32 = 5.;
/// Share of her top speed the ship keeps on a frozen sea.
pub const ICE_GRIP: f32 = 0.35;

/// Seconds a surfaced mine floats before it goes off on its own, at least.
const MINE_FUSE: f32 = 10.;
const MINE_BLAST: f32 = 18.;
const MINE_DAMAGE: f32 = 12.;

/// A boss: which refit she carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum BossKind {
    /// Her whole hull is one spinal lance: she swings her bow onto the ship and burns
    /// everything in a straight line ahead of her.
    Lance,
    /// Rows of fat mortars lobbing shells high and slow, each falling where a ring on
    /// the water has been filling.
    Cathedral,
    /// Froth where mines are about to surface, and mines that blow on their own.
    MineMother,
    /// Coil towers that charge a band of the sea about her, then discharge it.
    Tesla,
    /// Freezes the sea under the ship and raises icebergs between them.
    IceQueen,
    /// Turbines that spin the sea into a whirlpool about her.
    Maelstrom,
    /// Lays lines of oil toward the ship, then lights them.
    Pyre,
    /// One enormous gun that tracks, commits and lands a huge shell.
    Siege,
    /// A searchlight that hunts the ship and calls the guns down where it holds her.
    Lantern,
    /// Bombers walking sticks of bombs across the ship's course.
    Carrier,
}
impl BossKind {
    pub const ALL: [Self; 10] = [
        Self::Lance,
        Self::Cathedral,
        Self::MineMother,
        Self::Tesla,
        Self::IceQueen,
        Self::Maelstrom,
        Self::Pyre,
        Self::Siege,
        Self::Lantern,
        Self::Carrier,
    ];
    /// The short name the dev tools take.
    pub fn key(self) -> &'static str {
        match self {
            Self::Lance => "lance",
            Self::Cathedral => "cathedral",
            Self::MineMother => "mine-mother",
            Self::Tesla => "tesla",
            Self::IceQueen => "ice-queen",
            Self::Maelstrom => "maelstrom",
            Self::Pyre => "pyre",
            Self::Siege => "siege",
            Self::Lantern => "lantern",
            Self::Carrier => "carrier",
        }
    }
    /// Her name as the herald gives it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Lance => "The Lance",
            Self::Cathedral => "The Cathedral",
            Self::MineMother => "Mine Mother",
            Self::Tesla => "Tesla Citadel",
            Self::IceQueen => "Ice Queen",
            Self::Maelstrom => "Maelstrom Engine",
            Self::Pyre => "The Pyre",
            Self::Siege => "Siege Dreadnought",
            Self::Lantern => "The Lantern",
            Self::Carrier => "Battle-Carrier",
        }
    }
    /// The boss a dev tool names: her key, her name, or `random`/`any` for one drawn
    /// from `seed`.
    pub fn parse(text: &str, seed: u64) -> Option<Self> {
        let text = text.trim();
        if text.eq_ignore_ascii_case("random") || text.eq_ignore_ascii_case("any") {
            return Some(Self::ALL[(seed % Self::ALL.len() as u64) as usize]);
        }
        let plain = |s: &str| s.to_ascii_lowercase().replace(['-', '_', ' '], "");
        Self::ALL
            .into_iter()
            .find(|k| plain(k.key()) == plain(text) || plain(k.name()) == plain(text))
    }
    /// The capital hull she is built on.
    pub fn hull(self) -> EnemyClass {
        match self {
            Self::Lance | Self::Tesla | Self::Maelstrom | Self::Carrier => EnemyClass::Regent,
            Self::Cathedral | Self::IceQueen | Self::Pyre | Self::Siege | Self::Lantern => {
                EnemyClass::Parliament
            }
            Self::MineMother => EnemyClass::Commodore,
        }
    }
    /// Her attacks in `phase`, taken in turn. Each phase adds to the last.
    pub fn repertoire(self, phase: u8) -> &'static [Attack] {
        use Attack::*;
        let table: [&'static [Attack]; 3] = match self {
            Self::Lance => [&[Lance], &[Lance, Lanes], &[Lance, Lanes, Lance, Mortars]],
            Self::Cathedral => [
                &[Mortars],
                &[Mortars, Spotlight],
                &[Mortars, Spotlight, Siege],
            ],
            Self::MineMother => [
                &[MineBloom],
                &[MineBloom, BombStick],
                &[MineBloom, BombStick, OilLine],
            ],
            Self::Tesla => [&[Tesla], &[Tesla, Mortars], &[Tesla, Lanes, Tesla, Mortars]],
            Self::IceQueen => [
                &[Freeze, BergWall],
                &[Freeze, BergWall, Siege],
                &[Freeze, Siege, Mortars],
            ],
            Self::Maelstrom => [
                &[Whirlpool, Mortars],
                &[Whirlpool, MineBloom],
                &[Whirlpool, MineBloom, Lanes],
            ],
            Self::Pyre => [
                &[OilLine],
                &[OilLine, MineBloom],
                &[OilLine, Mortars, BombStick],
            ],
            Self::Siege => [&[Siege], &[Siege, Spotlight], &[Siege, Spotlight, Lanes]],
            Self::Lantern => [
                &[Spotlight],
                &[Spotlight, Mortars],
                &[Spotlight, Siege, Mortars],
            ],
            Self::Carrier => [
                &[BombStick],
                &[BombStick, Lanes],
                &[BombStick, Lanes, MineBloom],
            ],
        };
        table[usize::from(phase.min(PHASES - 1))]
    }
}

/// One of a boss's special attacks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Attack {
    Lance,
    Mortars,
    MineBloom,
    BombStick,
    Tesla,
    Freeze,
    BergWall,
    Whirlpool,
    OilLine,
    Siege,
    Spotlight,
    Lanes,
}
impl Attack {
    /// Seconds before her next attack, in her first phase.
    fn cooldown(self) -> f32 {
        match self {
            Self::Lance => 7.,
            Self::Mortars => 6.,
            Self::MineBloom => 9.,
            Self::BombStick => 7.,
            Self::Tesla => 7.,
            Self::Freeze => 6.,
            Self::BergWall => 8.,
            Self::Whirlpool => 20.,
            Self::OilLine => 10.,
            Self::Siege => 4.,
            Self::Spotlight => 22.,
            Self::Lanes => 7.,
        }
    }
}

/// What a fused strike does when it goes off.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum StrikeKind {
    /// A mortar shell falling from high overhead.
    Mortar,
    /// A bomb from a bomber walking its stick across her course.
    Bomb,
    /// The siege gun's enormous shell.
    Siege,
    /// A lane of shellfire raking the sea.
    Barrage,
    /// A band of the sea discharging.
    Discharge,
    /// Froth where a mine is about to surface.
    Seed,
    /// Froth where an iceberg is about to burst up.
    Upheave,
    /// The flame running back along a laid line of oil.
    Kindle,
}

/// A blow on its way, telegraphed on the water until its fuse runs out.
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct Strike {
    pub id: u64,
    pub kind: StrikeKind,
    /// Where it lands: a point, or with `to` the start of a lane.
    pub at: Vec2,
    /// The far end of a lane, or `at` for a ring.
    pub to: Vec2,
    /// Where it was fired or flown from.
    pub from: Vec2,
    /// Metres it reaches from `at` (a ring), or from the line `at`–`to` (a lane).
    pub radius: f32,
    /// Metres from `at` inside which a ring does nothing.
    pub inner: f32,
    /// Seconds left before it goes off, and its whole fuse.
    pub fuse: f32,
    pub lit: f32,
    damage: f32,
    /// The boss that sent it, which it never hurts.
    rig: u64,
}
impl Strike {
    /// How far along its fuse it is, from 0 when sent to 1 as it goes off.
    pub fn progress(&self) -> f32 {
        (1. - self.fuse / self.lit.max(1e-3)).clamp(0., 1.)
    }
    fn lane(&self) -> bool {
        self.at.distance_squared(self.to) > 1.
    }
    /// Metres from the blow's reach to `p`: negative inside it.
    fn reach(&self, p: Vec2) -> f32 {
        if self.lane() {
            segment_distance(p, self.at, self.to) - self.radius
        } else {
            let d = p.distance(self.at);
            (d - self.radius).max(self.inner - d)
        }
    }
}

/// A patch of sea a boss has changed for a while.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ZoneKind {
    /// The sea frozen to a sheet she can barely make way through.
    Ice,
    /// A whirlpool dragging her round and in.
    Whirl,
    /// A searchlight hunting her.
    Light,
}
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct Zone {
    pub id: u64,
    pub kind: ZoneKind,
    pub at: Vec2,
    pub radius: f32,
    /// Seconds before it takes hold, and how long it takes to.
    pub spin_up: f32,
    pub charge: f32,
    /// Seconds it lasts once it has.
    pub life: f32,
    /// The light's hold on her, in seconds, or the seconds it rests.
    pub lock: f32,
    pub rest: f32,
    rig: u64,
}
impl Zone {
    /// How far it has taken hold, from 0 to 1, fading as it ends.
    pub fn strength(&self) -> f32 {
        let rise = 1. - (self.spin_up / self.charge.max(1e-3)).clamp(0., 1.);
        rise * (self.life / 2.).clamp(0., 1.)
    }
}

/// The lance's stage, while she works it.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum LanceStage {
    Charging,
    Locked,
    Firing,
}
/// An attack she works over several ticks.
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
enum Cast {
    Lance {
        stage: LanceStage,
        t: f32,
        /// The bearing the beam is locked on.
        line: f32,
        bite: f32,
    },
    Siege {
        t: f32,
        aim: Vec2,
    },
}

/// A boss's refit and how far into her fight she is.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Rig {
    pub id: u64,
    pub kind: BossKind,
    /// From 0; she has [`PHASES`].
    pub phase: u8,
    /// Seconds left of the ward she changes phase under.
    pub ward: f32,
    /// Her hull as it stood at the start of the tick, put back if the tick would carry
    /// her through a gate.
    saved: Option<shipvivor_shipyard::Ship>,
    next: f32,
    turn: usize,
    cast: Option<Cast>,
    hardened: bool,
}
impl Rig {
    /// The lance's stage and how far through it she is, from 0 to 1, while she works it.
    pub fn lance(&self) -> Option<(LanceStage, f32)> {
        match self.cast {
            Some(Cast::Lance { stage, t, .. }) => Some((
                stage,
                match stage {
                    LanceStage::Charging => (t / LANCE_CHARGE).min(1.),
                    LanceStage::Locked => t / LANCE_LOCK,
                    LanceStage::Firing => t / LANCE_BURN,
                },
            )),
            _ => None,
        }
    }
}

/// Everything the bosses have put on the sea.
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Rigs {
    rigs: Vec<Rig>,
    strikes: Vec<Strike>,
    zones: Vec<Zone>,
    /// Surfaced mines' fuses, by the mine's body id.
    fuses: Vec<(u64, f32)>,
}

/// How a telegraph is drawn on the water.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MarkShape {
    /// A disc of `radius`, or an annulus outside `inner`.
    Ring { at: Vec2, radius: f32, inner: f32 },
    /// A lane `half` metres either side of the line `from`–`to`.
    Lane { from: Vec2, to: Vec2, half: f32 },
}
/// What a telegraph warns of, which sets its colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tint {
    /// Coming, but not yet committed.
    Warning,
    /// Committed: it lands where it is drawn.
    Danger,
    /// The sea about to freeze, or frozen.
    Frost,
    /// A band about to discharge.
    Arc,
    /// Water about to throw something up.
    Froth,
    /// A laid line of oil about to burn.
    Oil,
    /// A searchlight's pool.
    Light,
    /// The lance burning.
    Beam,
    /// A whirlpool's reach.
    Whirl,
}
/// A telegraph on the water: its shape, colour and how far its fill has run, from 0
/// when it appears to 1 as it lands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    pub shape: MarkShape,
    pub tint: Tint,
    pub fill: f32,
}

fn segment_distance(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared().max(1e-6)).clamp(0., 1.);
    p.distance(a + ab * t)
}
/// `from` turned toward `to` by at most `most` radians.
fn turn_toward(from: f32, to: f32, most: f32) -> f32 {
    let tau = std::f32::consts::TAU;
    let mut d = (to - from) % tau;
    if d > std::f32::consts::PI {
        d -= tau;
    } else if d < -std::f32::consts::PI {
        d += tau;
    }
    from + d.clamp(-most, most)
}

impl Battle {
    /// Put boss `kind` to sea at `pos` on `heading`, bound for `toward`. Her body id,
    /// or why she can't go there.
    pub fn dev_boss(
        &mut self,
        kind: BossKind,
        pos: Vec2,
        heading: f32,
        toward: Vec2,
    ) -> Result<u64, String> {
        let id = self.dev_spawn(kind.hull(), pos, heading, None)?;
        if let Some(r) = self.raiders.iter_mut().find(|r| r.body.id == id) {
            r.last_sighting = Some(toward);
        }
        self.rigs.rigs.push(Rig {
            id,
            kind,
            phase: 0,
            ward: 0.,
            saved: None,
            next: 5.,
            turn: 0,
            cast: None,
            hardened: false,
        });
        Ok(id)
    }
    /// Every boss rig at sea.
    pub fn rigs(&self) -> &[Rig] {
        &self.rigs.rigs
    }
    /// The rig ship `id` carries, if she is a boss.
    pub fn rig(&self, id: u64) -> Option<&Rig> {
        self.rigs.rigs.iter().find(|r| r.id == id)
    }
    /// Every blow on its way.
    pub fn strikes(&self) -> &[Strike] {
        &self.rigs.strikes
    }
    pub fn zones(&self) -> &[Zone] {
        &self.rigs.zones
    }
    /// Share of her top speed the ship keeps at `at`: less on a frozen sea.
    pub fn grip(&self, at: Vec2) -> f32 {
        self.rigs
            .zones
            .iter()
            .filter(|z| z.kind == ZoneKind::Ice)
            .fold(1_f32, |grip, z| {
                let inside = 1. - ((z.at.distance(at) - z.radius) / 12.).clamp(0., 1.);
                grip.min(1. - (1. - ICE_GRIP) * inside * z.strength())
            })
    }
    /// The water's set at `at` from the bosses' whirlpools, in metres a second.
    pub(super) fn whirl(&self, at: Vec2) -> Vec2 {
        let mut set = Vec2::ZERO;
        for z in &self.rigs.zones {
            if z.kind != ZoneKind::Whirl {
                continue;
            }
            let off = at - z.at;
            let r = off.length();
            if r < 1. || r > z.radius * 1.2 {
                continue;
            }
            let core = 0.35 * z.radius;
            let speed = if r < core { r / core } else { core / r };
            let fade = 1. - ((r - 0.85 * z.radius) / (0.35 * z.radius)).clamp(0., 1.);
            let out = off / r;
            // Clockwise round her, and drawn in.
            let swirl = WHIRL_PEAK * speed.max(0.35) * fade * z.strength();
            set += -out.perp() * swirl - out * swirl * 0.35;
        }
        set
    }

    /// Every telegraph on the water, for the view to paint.
    pub fn boss_marks(&self) -> Vec<Mark> {
        let mut marks = Vec::new();
        for s in &self.rigs.strikes {
            let fill = s.progress();
            let tint = match s.kind {
                StrikeKind::Discharge => Tint::Arc,
                StrikeKind::Seed | StrikeKind::Upheave => Tint::Froth,
                StrikeKind::Kindle => Tint::Oil,
                _ => Tint::Danger,
            };
            let shape = if s.lane() {
                MarkShape::Lane {
                    from: s.at,
                    to: s.to,
                    half: s.radius,
                }
            } else {
                MarkShape::Ring {
                    at: s.at,
                    radius: s.radius,
                    inner: s.inner,
                }
            };
            marks.push(Mark { shape, tint, fill });
            if s.kind == StrikeKind::Siege {
                marks.push(Mark {
                    shape: MarkShape::Lane {
                        from: s.from,
                        to: s.at,
                        half: 2.5,
                    },
                    tint: Tint::Danger,
                    fill,
                });
            }
        }
        for z in &self.rigs.zones {
            let (tint, fill) = match z.kind {
                ZoneKind::Ice => (Tint::Frost, 1. - z.spin_up / z.charge.max(1e-3)),
                ZoneKind::Whirl => (Tint::Whirl, z.strength()),
                ZoneKind::Light => (Tint::Light, z.lock / LIGHT_LOCK),
            };
            marks.push(Mark {
                shape: MarkShape::Ring {
                    at: z.at,
                    radius: z.radius,
                    inner: 0.,
                },
                tint,
                fill: fill.clamp(0., 1.),
            });
        }
        for (id, fuse) in &self.rigs.fuses {
            if let Some(m) = self.mines.iter().find(|m| m.body.id == *id) {
                marks.push(Mark {
                    shape: MarkShape::Ring {
                        at: m.body.pos,
                        radius: MINE_BLAST,
                        inner: 0.,
                    },
                    tint: Tint::Danger,
                    fill: (1. - fuse / MINE_FUSE).clamp(0., 1.),
                });
            }
        }
        for rig in &self.rigs.rigs {
            let Some(r) = self.raiders.iter().find(|r| r.body.id == rig.id) else {
                continue;
            };
            match rig.cast {
                Some(Cast::Lance { stage, t, line, .. }) => {
                    let line = if stage == LanceStage::Charging {
                        r.body.heading
                    } else {
                        line
                    };
                    let from = emitter(r);
                    let to = from + direction(line) * LANCE_REACH;
                    let (tint, fill, half) = match stage {
                        LanceStage::Charging => (Tint::Warning, (t / LANCE_CHARGE).min(1.), 2.5),
                        LanceStage::Locked => (Tint::Danger, t / LANCE_LOCK, LANCE_HALF),
                        LanceStage::Firing => (Tint::Beam, 1., LANCE_HALF),
                    };
                    marks.push(Mark {
                        shape: MarkShape::Lane { from, to, half },
                        tint,
                        fill,
                    });
                }
                Some(Cast::Siege { t, aim }) => {
                    let fill = t / SIEGE_TRACK;
                    marks.push(Mark {
                        shape: MarkShape::Lane {
                            from: r.body.pos,
                            to: aim,
                            half: 2.,
                        },
                        tint: Tint::Warning,
                        fill,
                    });
                    marks.push(Mark {
                        shape: MarkShape::Ring {
                            at: aim,
                            radius: 36.,
                            inner: 0.,
                        },
                        tint: Tint::Warning,
                        fill,
                    });
                }
                None => {}
            }
        }
        marks
    }

    /// Note each boss's hull before this tick's blows land on it.
    pub(super) fn guard_bosses(&mut self) {
        for rig in &mut self.rigs.rigs {
            if rig.ward > 0. && rig.saved.is_some() {
                continue;
            }
            rig.saved = self
                .raiders
                .iter()
                .find(|r| r.body.id == rig.id)
                .map(|r| r.ship.clone());
        }
    }

    /// Undo this tick's blows on a boss that is warded, or that they would carry
    /// through her next gate, which she changes phase at instead.
    pub(super) fn hold_gates(&mut self, events: &mut Events) {
        let mut shrugs = Vec::new();
        for rig in &mut self.rigs.rigs {
            let Some(r) = self.raiders.iter_mut().find(|r| r.body.id == rig.id) else {
                continue;
            };
            let Some(saved) = &rig.saved else { continue };
            if rig.ward > 0. {
                r.ship = saved.clone();
                r.sync();
                continue;
            }
            if rig.phase + 1 >= PHASES {
                continue;
            }
            let ship = &r.ship;
            let sinks = usize::from(ship.design().sinks_after.max(PHASES));
            let allowed = sinks * usize::from(rig.phase + 1) / usize::from(PHASES);
            let wrecked = ship.compartments().iter().filter(|c| c.wrecked()).count();
            let through = !ship.afloat()
                || ship.integrity() < GATES[usize::from(rig.phase)]
                || wrecked > allowed;
            if !through {
                continue;
            }
            r.ship = saved.clone();
            r.sync();
            rig.phase += 1;
            rig.ward = WARD;
            rig.cast = None;
            rig.next = WARD * 0.6;
            rig.turn = 0;
            shrugs.push((r.body, r.class.profile().hull));
            events.boss_phase = Some(rig.phase);
        }
        for (b, hull) in shrugs {
            // She vents steam from every seam and her crews seal her up.
            for k in 0..7 {
                let t = k as f32 / 6.;
                let along = hull.bow - t * (hull.bow + hull.stern);
                let side = if k % 2 == 0 { 1. } else { -1. };
                let at = b.pos + b.forward() * along + b.forward().perp() * side * hull.radius;
                self.effects.push(Effect {
                    body: body(&mut self.serial, at, b.heading),
                    kind: EffectKind::Column,
                    height: 0.,
                    age: 0.,
                });
            }
        }
    }

    /// Work every boss's attacks, fuse what they sent and run the sea they changed.
    pub(super) fn work_bosses(&mut self, dt: f32, orders: &Orders, way: Vec2, events: &mut Events) {
        let raiders = &self.raiders;
        self.rigs
            .rigs
            .retain(|rig| raiders.iter().any(|r| r.body.id == rig.id));
        if self.rigs.rigs.is_empty()
            && self.rigs.strikes.is_empty()
            && self.rigs.zones.is_empty()
            && self.rigs.fuses.is_empty()
        {
            return;
        }
        let mut rigs = std::mem::take(&mut self.rigs.rigs);
        for rig in &mut rigs {
            self.work_rig(rig, dt, orders, way, events);
        }
        self.rigs.rigs = rigs;
        self.fuse_strikes(dt, orders, events);
        self.tend_zones(dt, orders, way);
        self.fuse_mines(dt, orders, events);
    }

    fn work_rig(
        &mut self,
        rig: &mut Rig,
        dt: f32,
        orders: &Orders,
        way: Vec2,
        events: &mut Events,
    ) {
        rig.ward = (rig.ward - dt).max(0.);
        if !rig.hardened {
            rig.hardened = true;
            let factor = STOUTNESS * super::regent_hardening(self.weight_of_fire(orders));
            if let Some(r) = self.raiders.iter_mut().find(|r| r.body.id == rig.id) {
                r.harden(factor);
            }
        }
        let Some(i) = self.raiders.iter().position(|r| r.body.id == rig.id) else {
            return;
        };
        let player = orders.player;
        let r = &self.raiders[i];
        let at = r.body.pos;
        // She always knows where the ship is: she was built to hunt her.
        let range = at.distance(player);
        if !r.afloat() || r.is_disabled() {
            rig.cast = None;
            return;
        }
        if let Some(cast) = rig.cast {
            rig.cast = self.work_cast(rig.id, i, cast, dt, orders, way, events);
            return;
        }
        rig.next -= dt;
        if rig.next > 0. {
            return;
        }
        if range > ATTACK_RANGE {
            rig.next = 1.;
            return;
        }
        let list = rig.kind.repertoire(rig.phase);
        let attack = list[rig.turn % list.len()];
        rig.turn += 1;
        rig.next = attack.cooldown() * TEMPO[usize::from(rig.phase.min(2))];
        let seed = self.serial ^ rig.id.wrapping_mul(0x51_7cc1);
        self.serial += 1;
        let lead = |t: f32| player + way * t;
        let id = rig.id;
        match attack {
            Attack::Lance => {
                rig.cast = Some(Cast::Lance {
                    stage: LanceStage::Charging,
                    t: 0.,
                    line: self.raiders[i].body.heading,
                    bite: 0.,
                });
            }
            Attack::Siege => {
                rig.cast = Some(Cast::Siege {
                    t: 0.,
                    aim: lead(SIEGE_FLIGHT),
                });
            }
            Attack::Mortars => {
                let n = 5 + usize::from(rig.phase) * 2;
                for k in 0..n {
                    let fuse = 4.2 + 0.35 * k as f32;
                    let mut spot = lead(fuse * 0.8);
                    if k > 0 {
                        let angle = luck(seed, 10 + k as u64) * std::f32::consts::TAU;
                        let out = 35. + 90. * luck(seed, 40 + k as u64);
                        spot += direction(angle) * out;
                    }
                    self.send(id, StrikeKind::Mortar, spot, spot, at, 20., 0., fuse, 16.);
                }
            }
            Attack::BombStick => {
                let course = way
                    .try_normalize()
                    .unwrap_or((player - at).normalize_or(Vec2::Y));
                let skew = (luck(seed, 1) - 0.5) * 0.8;
                let across = Vec2::from_angle(skew).rotate(course.perp());
                let centre = lead(3.5);
                let from = centre - across * 600.;
                let n = 8 + usize::from(rig.phase) * 2;
                for k in 0..n {
                    let off = (k as f32 - (n as f32 - 1.) / 2.) * 24.;
                    let spot = centre + across * off;
                    let fuse = 3. + 0.3 * k as f32;
                    self.send(id, StrikeKind::Bomb, spot, spot, from, 15., 0., fuse, 12.);
                }
            }
            Attack::Tesla => {
                let d = range;
                let (inner, outer) = if d < 520. && luck(seed, 2) < 0.4 {
                    (0., d + 75.)
                } else {
                    let inner = (d - 55. + (luck(seed, 3) - 0.5) * 30.).max(0.);
                    (inner, inner + 110.)
                };
                self.send(id, StrikeKind::Discharge, at, at, at, outer, inner, 5., 22.);
            }
            Attack::Freeze => {
                let spot = lead(3.5);
                self.rigs.zones.push(Zone {
                    id: self.serial,
                    kind: ZoneKind::Ice,
                    at: spot,
                    radius: 110. + 20. * f32::from(rig.phase),
                    spin_up: 3.5,
                    charge: 3.5,
                    life: 14.,
                    lock: 0.,
                    rest: 0.,
                    rig: id,
                });
                self.serial += 1;
            }
            Attack::BergWall => {
                let toward = (player - at).normalize_or(Vec2::Y);
                let mid = at + (player - at) * 0.45;
                let n = 3 + usize::from(rig.phase);
                for k in 0..n {
                    let off = (k as f32 - (n as f32 - 1.) / 2.) * 46.;
                    let jitter = (luck(seed, 20 + k as u64) - 0.5) * 18.;
                    let spot = mid + toward.perp() * off + toward * jitter;
                    let radius = 15. + 7. * luck(seed, 30 + k as u64);
                    self.send(
                        id,
                        StrikeKind::Upheave,
                        spot,
                        spot,
                        spot,
                        radius,
                        0.,
                        2.6,
                        10.,
                    );
                }
            }
            Attack::Whirlpool => {
                self.rigs.zones.push(Zone {
                    id: self.serial,
                    kind: ZoneKind::Whirl,
                    at,
                    radius: 420.,
                    spin_up: 4.,
                    charge: 4.,
                    life: 18.,
                    lock: 0.,
                    rest: 0.,
                    rig: id,
                });
                self.serial += 1;
            }
            Attack::OilLine => {
                let hull = self.raiders[i].class.profile().hull;
                let target = lead(4.);
                let toward = (target - at).normalize_or(Vec2::Y);
                let start = at + toward * (hull.radius + 20.);
                let length = (start.distance(target) + 80.).min(520.);
                let mut laid = 0.;
                while laid <= length {
                    self.spill_oil(start + toward * laid, 6.);
                    laid += 26.;
                }
                let end = start + toward * length;
                self.send(id, StrikeKind::Kindle, start, end, at, 18., 0., 4.5, 0.);
            }
            Attack::Spotlight => {
                let from_her = (at - player).normalize_or(Vec2::Y);
                self.rigs.zones.push(Zone {
                    id: self.serial,
                    kind: ZoneKind::Light,
                    at: player + from_her * 130.,
                    radius: 46.,
                    spin_up: 0.,
                    charge: 1.,
                    life: 20.,
                    lock: 0.,
                    rest: 0.,
                    rig: id,
                });
                self.serial += 1;
            }
            Attack::MineBloom => {
                let n = 6 + 2 * usize::from(rig.phase);
                for k in 0..n {
                    let angle = luck(seed, 50 + k as u64) * std::f32::consts::TAU;
                    let out = 35. + 120. * luck(seed, 70 + k as u64);
                    let spot = self.navigable_position(lead(3.) + direction(angle) * out, 3.);
                    let fuse = 2.6 + 0.2 * k as f32;
                    self.send(id, StrikeKind::Seed, spot, spot, spot, 9., 0., fuse, 0.);
                }
            }
            Attack::Lanes => {
                let toward = (player - at).normalize_or(Vec2::Y);
                let across = toward.perp();
                let shift = if luck(seed, 4) < 0.5 { 32. } else { -32. };
                for k in 0..4 {
                    let off = (k as f32 - 1.5) * 64. + shift;
                    let near = player - toward * 230. + across * off;
                    let far = player + toward * 230. + across * off;
                    self.send(
                        id,
                        StrikeKind::Barrage,
                        near,
                        far,
                        at,
                        15.,
                        0.,
                        4. + 0.2 * k as f32,
                        14.,
                    );
                }
            }
        }
    }

    /// Run an attack she is working on for a tick: the cast she carries on with, or
    /// `None` once it is done.
    #[allow(clippy::too_many_arguments)]
    fn work_cast(
        &mut self,
        id: u64,
        i: usize,
        cast: Cast,
        dt: f32,
        orders: &Orders,
        way: Vec2,
        events: &mut Events,
    ) -> Option<Cast> {
        let player = orders.player;
        match cast {
            Cast::Lance {
                stage,
                mut t,
                line,
                mut bite,
            } => {
                t += dt;
                let r = &mut self.raiders[i];
                match stage {
                    LanceStage::Charging => {
                        let aim = bearing(player + way - r.body.pos);
                        r.body.heading = turn_toward(r.body.heading, aim, LANCE_SLEW * dt);
                        let off = turn_toward(r.body.heading, aim, 10.) - r.body.heading;
                        if t >= LANCE_CHARGE_MOST {
                            return None;
                        }
                        if t >= LANCE_CHARGE && off.abs() < LANCE_ON {
                            return Some(Cast::Lance {
                                stage: LanceStage::Locked,
                                t: 0.,
                                line: r.body.heading,
                                bite: 0.,
                            });
                        }
                        Some(Cast::Lance {
                            stage,
                            t,
                            line,
                            bite,
                        })
                    }
                    LanceStage::Locked => {
                        r.body.heading = line;
                        if t >= LANCE_LOCK {
                            let from = emitter(r);
                            let heading = r.body.heading;
                            self.effects.push(Effect {
                                body: body(&mut self.serial, from, heading),
                                kind: EffectKind::Muzzle(Battery::Heavy),
                                height: 6.,
                                age: 0.,
                            });
                            return Some(Cast::Lance {
                                stage: LanceStage::Firing,
                                t: 0.,
                                line,
                                bite: LANCE_BITE,
                            });
                        }
                        Some(Cast::Lance {
                            stage,
                            t,
                            line,
                            bite,
                        })
                    }
                    LanceStage::Firing => {
                        r.body.heading = line;
                        let from = emitter(r);
                        bite += dt;
                        while bite >= LANCE_BITE {
                            bite -= LANCE_BITE;
                            self.burn_line(id, from, line, orders, events);
                        }
                        (t < LANCE_BURN).then_some(Cast::Lance {
                            stage,
                            t,
                            line,
                            bite,
                        })
                    }
                }
            }
            Cast::Siege { mut t, mut aim } => {
                t += dt;
                let at = self.raiders[i].body.pos;
                if t < SIEGE_TRACK {
                    // She tracks the ship's course, slowly enough to be thrown off.
                    let want = player + way * SIEGE_FLIGHT;
                    aim += (want - aim) * (1. - (-dt * 2.2).exp());
                    return Some(Cast::Siege { t, aim });
                }
                self.effects.push(Effect {
                    body: body(&mut self.serial, at, bearing(aim - at)),
                    kind: EffectKind::Muzzle(Battery::Heavy),
                    height: 8.,
                    age: 0.,
                });
                self.send(
                    id,
                    StrikeKind::Siege,
                    aim,
                    aim,
                    at,
                    36.,
                    0.,
                    SIEGE_FLIGHT,
                    38.,
                );
                None
            }
        }
    }

    /// One bite of the lance's beam along bearing `line` from `from`: everything in it
    /// burns.
    fn burn_line(&mut self, rig: u64, from: Vec2, line: f32, orders: &Orders, events: &mut Events) {
        let ahead = direction(line);
        let to = from + ahead * LANCE_REACH;
        // The beam's track hangs in the air, and the sea flashes to steam along it.
        self.effects.push(Effect {
            body: body(&mut self.serial, from, line),
            kind: EffectKind::Rail {
                length: (LANCE_REACH * 10.) as u16,
                fall: 0,
            },
            height: 5.,
            age: 0.,
        });
        for k in 0..3 {
            let t = luck(self.serial, 90 + k);
            self.effects.push(Effect {
                body: body(&mut self.serial, from + ahead * LANCE_REACH * t, line),
                kind: if k == 0 {
                    EffectKind::Column
                } else {
                    EffectKind::Splash
                },
                height: 0.,
                age: 0.,
            });
        }
        let reach = |p: Vec2| segment_distance(p, from, to) <= LANCE_HALF;
        for r in &mut self.raiders {
            if r.body.id == rig || !r.afloat() {
                continue;
            }
            let hull = r.class.profile().hull;
            let f = r.body.forward();
            for k in 0..5 {
                let t = k as f32 / 4.;
                let p = r.body.pos + f * (hull.bow - t * (hull.bow + hull.stern));
                if reach(p) {
                    r.hit_hull(p, LANCE_BITE_SHIP);
                    events.hits += 1;
                }
            }
        }
        for berg in &mut self.floe.icebergs {
            if segment_distance(berg.body.pos, from, to) <= LANCE_HALF + berg.radius {
                berg.strike(80., ahead);
            }
        }
        let mut burst = Vec::new();
        self.mines.retain(|m| {
            let hit = reach(m.body.pos);
            if hit {
                burst.push(m.body);
            }
            !hit
        });
        for m in burst {
            self.effects.push(Effect {
                body: m,
                kind: EffectKind::MineBurst,
                height: 0.,
                age: 0.,
            });
        }
        if let Some(p) = self.player_points(orders).into_iter().find(|p| reach(*p)) {
            self.strike_player(orders, p, LANCE_BITE_PLAYER, false, events);
        }
        self.ignite(from + ahead * LANCE_REACH * 0.5, LANCE_REACH * 0.5);
    }

    /// Send a fused strike.
    #[allow(clippy::too_many_arguments)]
    fn send(
        &mut self,
        rig: u64,
        kind: StrikeKind,
        at: Vec2,
        to: Vec2,
        from: Vec2,
        radius: f32,
        inner: f32,
        fuse: f32,
        damage: f32,
    ) {
        self.serial += 1;
        self.rigs.strikes.push(Strike {
            id: self.serial,
            kind,
            at,
            to,
            from,
            radius,
            inner,
            fuse,
            lit: fuse,
            damage,
            rig,
        });
    }

    fn fuse_strikes(&mut self, dt: f32, orders: &Orders, events: &mut Events) {
        let mut due = Vec::new();
        self.rigs.strikes.retain_mut(|s| {
            s.fuse -= dt;
            if s.fuse <= 0. {
                due.push(*s);
                false
            } else {
                true
            }
        });
        for s in due {
            self.land(s, orders, events);
        }
    }

    /// A strike goes off.
    fn land(&mut self, s: Strike, orders: &Orders, events: &mut Events) {
        let mut show: Vec<(Vec2, EffectKind)> = Vec::new();
        match s.kind {
            StrikeKind::Mortar => {
                show.push((s.at, EffectKind::Column));
                show.push((s.at, EffectKind::Burst));
            }
            StrikeKind::Bomb => show.push((s.at, EffectKind::Column)),
            StrikeKind::Siege => {
                show.push((s.at, EffectKind::MineBurst));
                for k in 0..6 {
                    let a = k as f32 / 6. * std::f32::consts::TAU;
                    show.push((s.at + direction(a) * s.radius * 0.6, EffectKind::Column));
                }
            }
            StrikeKind::Barrage => {
                let n = (s.at.distance(s.to) / 30.).ceil().max(1.) as usize;
                for k in 0..=n {
                    show.push((s.at.lerp(s.to, k as f32 / n as f32), EffectKind::Column));
                }
            }
            StrikeKind::Discharge => {
                let mid = 0.5 * (s.inner + s.radius);
                let n = ((std::f32::consts::TAU * mid) / 40.).clamp(8., 48.) as usize;
                for k in 0..n {
                    let a = k as f32 / n as f32 * std::f32::consts::TAU;
                    show.push((s.at + direction(a) * mid, EffectKind::Splash));
                }
            }
            StrikeKind::Seed => {
                // A mine bobs up out of the froth, armed, on a fuse of its own.
                self.serial += 1;
                let id = self.serial;
                self.mines.push(Mine {
                    body: super::Body {
                        id,
                        pos: s.at,
                        heading: luck(id, 3) * std::f32::consts::TAU,
                    },
                    age: 10.,
                });
                self.rigs.fuses.push((id, MINE_FUSE + 4. * luck(id, 4)));
                show.push((s.at, EffectKind::Splash));
            }
            StrikeKind::Upheave => {
                self.raise_berg(s.at, s.radius, IceShape::Tabular);
                show.push((s.at, EffectKind::Shatter(s.radius as u8)));
                show.push((s.at, EffectKind::Column));
            }
            StrikeKind::Kindle => {
                self.ignite(s.at, s.radius);
            }
        }
        for (at, kind) in show {
            self.effects.push(Effect {
                body: body(&mut self.serial, at, 0.),
                kind,
                height: 0.,
                age: 0.,
            });
        }
        if s.damage <= 0. {
            return;
        }
        // Its own escorts are caught as readily as the ship.
        for r in &mut self.raiders {
            if r.body.id == s.rig || !r.afloat() {
                continue;
            }
            let hull = r.class.profile().hull;
            let f = r.body.forward();
            let mut struck = false;
            for k in 0..3 {
                let t = k as f32 / 2.;
                let p = r.body.pos + f * (hull.bow - t * (hull.bow + hull.stern));
                if s.reach(p) <= 0. {
                    r.hit_hull(p, s.damage * 0.5);
                    struck = true;
                }
            }
            if struck {
                events.hits += 1;
                r.suppress(2.);
            }
        }
        self.mines.retain(|m| s.reach(m.body.pos) > 0.);
        if let Some(p) = self
            .player_points(orders)
            .into_iter()
            .min_by(|a, b| s.reach(*a).total_cmp(&s.reach(*b)))
            .filter(|p| s.reach(*p) <= 0.)
        {
            self.strike_player(orders, p, s.damage, false, events);
            events.shove += (orders.player - s.at).normalize_or_zero() * 0.8;
        }
        if matches!(
            s.kind,
            StrikeKind::Mortar | StrikeKind::Siege | StrikeKind::Bomb
        ) {
            self.ignite(s.at, s.radius);
        }
    }

    fn tend_zones(&mut self, dt: f32, orders: &Orders, way: Vec2) {
        let player = orders.player;
        let mut calls = Vec::new();
        self.rigs.zones.retain_mut(|z| {
            if z.spin_up > 0. {
                z.spin_up -= dt;
                return true;
            }
            z.life -= dt;
            if z.kind == ZoneKind::Light {
                // The light hunts her, slower than she can run.
                let to = player - z.at;
                let step = (LIGHT_SPEED * dt).min(to.length());
                z.at += to.normalize_or_zero() * step;
                if z.rest > 0. {
                    z.rest -= dt;
                } else if z.at.distance(player) < z.radius {
                    z.lock += dt;
                    if z.lock >= LIGHT_LOCK {
                        calls.push((z.rig, player + way * 2.2));
                        z.lock = 0.;
                        z.rest = LIGHT_REST;
                    }
                } else {
                    z.lock = (z.lock - 0.5 * dt).max(0.);
                }
            }
            z.life > 0.
        });
        for (rig, centre) in calls {
            let from = self
                .raiders
                .iter()
                .find(|r| r.body.id == rig)
                .map_or(centre, |r| r.body.pos);
            self.send(
                rig,
                StrikeKind::Mortar,
                centre,
                centre,
                from,
                16.,
                0.,
                2.2,
                11.,
            );
            for k in 0..6 {
                let spot = centre + direction(k as f32 / 6. * std::f32::consts::TAU) * 34.;
                self.send(rig, StrikeKind::Mortar, spot, spot, from, 16., 0., 2.2, 11.);
            }
        }
    }

    /// Surfaced mines go off when their fuses run out.
    fn fuse_mines(&mut self, dt: f32, orders: &Orders, events: &mut Events) {
        let mines = &self.mines;
        self.rigs
            .fuses
            .retain(|(id, _)| mines.iter().any(|m| m.body.id == *id));
        let mut due = Vec::new();
        for (id, fuse) in &mut self.rigs.fuses {
            *fuse -= dt;
            if *fuse <= 0. {
                due.push(*id);
            }
        }
        self.rigs.fuses.retain(|(_, fuse)| *fuse > 0.);
        for id in due {
            let Some(k) = self.mines.iter().position(|m| m.body.id == id) else {
                continue;
            };
            let m = self.mines.remove(k);
            let blast = Strike {
                id,
                kind: StrikeKind::Bomb,
                at: m.body.pos,
                to: m.body.pos,
                from: m.body.pos,
                radius: MINE_BLAST,
                inner: 0.,
                fuse: 0.,
                lit: 1.,
                damage: MINE_DAMAGE,
                rig: 0,
            };
            self.effects.push(Effect {
                body: m.body,
                kind: EffectKind::MineBurst,
                height: 0.,
                age: 0.,
            });
            self.land(blast, orders, events);
        }
    }

    /// Points along the ship's keel, bow to stern.
    fn player_points(&self, orders: &Orders) -> [Vec2; 5] {
        let (forward, hull) = self.keel;
        std::array::from_fn(|k| {
            let t = k as f32 / 4.;
            orders.player + forward * (hull.bow - t * (hull.bow + hull.stern))
        })
    }
    /// A blow of `damage` on the ship at `point` on her hull.
    fn strike_player(
        &mut self,
        orders: &Orders,
        point: Vec2,
        damage: f32,
        breach: bool,
        events: &mut Events,
    ) {
        let (forward, hull) = self.keel;
        let off = point - orders.player;
        let damage = damage.round().max(1.) as u16;
        events.blows.push(Blow {
            aft: (hull.bow - off.dot(forward)).clamp(0., hull.bow + hull.stern),
            abeam: off.dot(forward.perp()).clamp(-hull.radius, hull.radius),
            damage,
            calibre: None,
            reach: shipvivor_shipyard::Reach::Bays,
            breach,
        });
        events.damage = events.damage.saturating_add(damage);
    }
}

/// Where the lance's beam leaves her: the tip of her bow.
fn emitter(r: &Raider) -> Vec2 {
    r.body.pos + r.body.forward() * r.class.profile().hull.bow
}

#[cfg(test)]
mod tests;
