//! One hull built to a design, and where each hit goes.
use crate::design::{Berth, Component, Design, Fault, Module, Protection, Slot};
use crate::repair::Task;
use std::sync::Arc;

/// Share of each point of hull damage that the crew cannot make good at sea.
const SCAR: f32 = 0.35;
/// Share of a hit on a wrecked module that carries into the modules beside it.
const SPILL: f32 = 0.5;
/// A detonating magazine strikes each neighbour with this share of its module's structure.
const BLAST: f32 = 0.5;
/// Speed lost for each share of her length full of water: water aboard is weight to
/// drag through the sea, so one module of six flooded costs her three tenths of her
/// speed.
const FLOOD_DRAG: f32 = 1.8;
/// Share of a module the sea pours into through a torpedo's hole before the crew
/// shores it, and the share a second it pours in at. It comes in faster than any pump
/// can clear it, so a module struck twice before it is pumped out floods.
pub const BREACH: f32 = 0.9;
const RUSH: f32 = 0.5;
/// Seconds of reserve power regained for each second an engine runs.
const RECHARGE: f32 = 0.5;
/// Strength of each stretch of stock side plating, as a share of its module's structure.
const PLATE: f32 = 0.5;
/// A hit where the plating is gone does this multiple of its damage. Sound plating
/// holds it to the damage itself, and worn plating to a share of the difference.
const BARE: f32 = 2.;
/// Share of a round's damage that wears the plate when the plate turns it aside.
const SCUFF: f32 = 0.25;
/// Share of a module the sea fills each second once it is holed to nothing. A module
/// less battered leaks by the cube of the share of its structure lost, so a sound one
/// stays dry and a stock crew's pumps hold one down to about a third of its structure.
pub const INFLOW: f32 = 0.15;
/// Rounds into her side kept in her log until it is read. Nothing older matters to
/// anyone listening, and a log nobody reads stays this short.
pub(crate) const STRUCK_KEPT: usize = 16;
/// The bays stand this far inside their module's bulkheads, fore and aft, in metres.
const BAY_INSET: f32 = 0.6;
/// Multiple of a module's structure that must be driven into it at once to snap her
/// keel there if that sinks her: a broadside of guns far too heavy for her, or a
/// magazine going up. A 14-inch round does it to a destroyer, and it takes six 16-inch
/// rounds into one module of a battleship.
pub const SNAP: f32 = 4.;
/// Seconds over which the shock of a blow dies away. Rounds of one salvo land well
/// inside it, and a slow fire never builds up enough to snap her.
const SHOCK_HOLD: f32 = 0.8;
/// Share of her half-length the water aboard must lie toward one end, on average, for
/// her to go down by that end rather than over on her side.
const TRIM: f32 = 0.25;
/// Shares of her length from the bow inside which a break is kept, so each half of her
/// still has some length to it.
const BREAK_SPAN: (f32, f32) = (0.2, 0.8);
/// Share of their module's beam the bays fill, about the centreline. The rest is
/// side passages, sponsons and coal bunkers.
const BAY_BEAM: f32 = 0.6;

/// One beam of the hull.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Side {
    Port,
    Starboard,
}

/// One stretch of side plating on a module: a beam, and the fore or after half.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Panel {
    pub side: Side,
    pub fore: bool,
}
impl Panel {
    pub const ALL: [Self; 4] = [
        Self::new(Side::Port, true),
        Self::new(Side::Port, false),
        Self::new(Side::Starboard, true),
        Self::new(Side::Starboard, false),
    ];
    pub const fn new(side: Side, fore: bool) -> Self {
        Self { side, fore }
    }
    fn index(self) -> usize {
        2 * usize::from(self.side == Side::Starboard) + usize::from(!self.fore)
    }
}

/// How well a fitted component is working.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum State {
    Working,
    /// At or below half strength: it gives half its output.
    Damaged,
    /// Knocked out, or standing on a wrecked module.
    Out,
}
impl State {
    pub fn output(self) -> f32 {
        match self {
            Self::Working => 1.,
            Self::Damaged => 0.5,
            Self::Out => 0.,
        }
    }
}

/// Something a hit cost the ship, in the order it happened.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Loss {
    Knocked(Berth),
    Wrecked(usize),
    Detonated(usize),
    Foundered,
}

/// How she went down, from where the sea got into her and the blow that finished her.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Founder {
    /// Her back broken `aft` metres behind the bow tip, by a blow far heavier than the
    /// module there could take (see [`SNAP`]). The two halves go down apart.
    Broken { aft: f32 },
    /// Down by the head, the water in her fore part.
    ByTheHead,
    /// Down by the stern, the water in her after part.
    ByTheStern,
    /// Rolled over onto the side she was holed on, the water spread along her.
    Capsized(Side),
}

/// What one blow into her side did, as her plating took it: what is heard aboard
/// when she is hit.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Struck {
    /// Where it landed: metres aft of the bow tip, and to starboard (negative to port).
    pub aft: f32,
    pub abeam: f32,
    /// Inches across the round, or `None` for a blow no plate can turn.
    pub calibre: Option<f32>,
    /// Inches of plate it met: the design's thickness, less the share worn away there.
    pub plate: f32,
    /// The plate turned it aside, and it did no harm behind.
    pub turned: bool,
    /// Damage that got through to the module behind, and what that cost her.
    pub dealt: f32,
    pub losses: Vec<Loss>,
}

/// How far into her a blow got, which decides whether it reaches the engines and
/// magazines in her bays. The module it lands on takes the damage either way.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Reach {
    /// Every bay in the module, as a ram, an iceberg or a bomb through the deck does.
    Bays,
    /// A dive bomb also strikes one exposed fitting on the section it hits.
    DeckBlast,
    /// The bays a round's path crosses below the deck, from where it went in to where
    /// it burst, each end in metres aft of the bow tip and to starboard. `None` is a
    /// round that burst above the deck, in a funnel or the bridge, and reached no bay.
    Track(Option<[(f32, f32); 2]>),
}

impl Reach {
    /// Whether the blow gets into the bays of `module`: the middle of its beam, clear
    /// of the bulkheads at either end.
    fn reaches(self, design: &Design, module: usize) -> bool {
        let Self::Track(track) = self else {
            return true;
        };
        let Some([from, to]) = track else {
            return false;
        };
        let (fore, end) = design.span(module);
        let half = 0.5 * BAY_BEAM * design.module_beam(module);
        crosses(from, to, (fore + BAY_INSET, -half), (end - BAY_INSET, half))
    }
}

/// Whether the segment from `a` to `b` passes through the box from `low` to `high`.
fn crosses(a: (f32, f32), b: (f32, f32), low: (f32, f32), high: (f32, f32)) -> bool {
    let (mut enter, mut leave) = (0_f32, 1_f32);
    for (start, delta, min, max) in [
        (a.0, b.0 - a.0, low.0, high.0),
        (a.1, b.1 - a.1, low.1, high.1),
    ] {
        if delta.abs() < 1e-6 {
            if start < min || start > max {
                return false;
            }
        } else {
            let (t0, t1) = ((min - start) / delta, (max - start) / delta);
            enter = enter.max(t0.min(t1));
            leave = leave.min(t0.max(t1));
        }
    }
    enter <= leave
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub(crate) struct Gear {
    pub health: f32,
    pub max: f32,
    /// Stays set until repairs bring the component back into service.
    pub out: bool,
}

/// The condition of one module: the watertight space inside, and the four stretches
/// of side plating over it, each worn by the hits that land on it.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Compartment {
    pub(crate) structure: f32,
    pub(crate) ceiling: f32,
    pub(crate) max: f32,
    pub(crate) wrecked: bool,
    /// Share of the space full of water, from 0 to 1. A module fills once it is
    /// battered enough to leak faster than the pumps can clear it.
    pub(crate) water: f32,
    /// Share of the space the sea has still to pour in through a hole below the
    /// waterline before it is shored.
    pub(crate) inrush: f32,
    pub(crate) gear: Vec<Gear>,
    /// Strength left in each panel, in [`Panel::index`] order.
    pub(crate) plates: [f32; 4],
    pub(crate) plate_max: f32,
    /// Damage driven into the module lately, overkill and all, dying away over
    /// [`SHOCK_HOLD`]: what decides whether the blow that sinks her breaks her.
    pub(crate) shock: f32,
}
impl Compartment {
    fn new(design: &Design, index: usize) -> Self {
        let max = design.module_structure(index);
        let gear = design.modules()[index]
            .fit
            .iter()
            .map(|component| {
                let max = component.health(max, design);
                Gear {
                    health: max,
                    max,
                    out: false,
                }
            })
            .collect();
        let plate = design.plate_strength(index);
        Self {
            structure: max,
            ceiling: max,
            max,
            wrecked: false,
            water: 0.,
            inrush: 0.,
            gear,
            plates: [plate; 4],
            plate_max: plate,
            shock: 0.,
        }
    }

    /// Plating left on one panel, from 0 to 1.
    pub fn plating(&self, panel: Panel) -> f32 {
        if self.plate_max > 0. {
            self.plates[panel.index()] / self.plate_max
        } else {
            0.
        }
    }

    /// Mend every panel by `share` of its full strength.
    pub(crate) fn mend_plates(&mut self, share: f32) {
        let max = self.plate_max;
        for plate in &mut self.plates {
            *plate = (*plate + share * max).min(max);
        }
    }

    /// Hull points left.
    pub fn structure(&self) -> f32 {
        self.structure
    }
    /// The most the crew can restore at sea. Stores and the dock raise it.
    pub fn ceiling(&self) -> f32 {
        self.ceiling
    }
    pub fn capacity(&self) -> f32 {
        self.max
    }
    /// Flooded and out of action, with everything fitted to it.
    pub fn wrecked(&self) -> bool {
        self.wrecked
    }
    /// Share of the space full of water, from 0 to 1. A flooded module is full.
    pub fn water(&self) -> f32 {
        if self.wrecked {
            1_f32.max(self.water)
        } else {
            self.water
        }
    }
    /// Holed below the waterline, with the sea still pouring in.
    pub fn breached(&self) -> bool {
        self.inrush > 0.
    }
    /// Share of the space a breach has still to let the sea into.
    pub fn inrush(&self) -> f32 {
        self.inrush
    }
    /// The sea pouring in through a breach this step of `dt` seconds, taken from what
    /// it has still to let in.
    pub(crate) fn pour(&mut self, dt: f32) -> f32 {
        let poured = (RUSH * dt).min(self.inrush);
        self.inrush -= poured;
        poured
    }
    /// Share of the space the sea fills each second through her damage: nothing while
    /// she is sound, and [`INFLOW`] once she is holed to nothing.
    pub fn inflow(&self) -> f32 {
        let lost = (1. - self.structure / self.max).clamp(0., 1.);
        INFLOW * lost.powi(3)
    }
    /// Structure left, from 0 to 1.
    pub fn soundness(&self) -> f32 {
        self.structure / self.max
    }
}

impl Design {
    /// Strength of each of the four stretches of side plating over one module.
    pub fn plate_strength(&self, module: usize) -> f32 {
        PLATE * self.plating * self.module_structure(module)
    }
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Ship {
    design: Arc<Design>,
    pub(crate) holds: Vec<Compartment>,
    pub(crate) party: Option<Task>,
    pub(crate) foundered: bool,
    /// How she went down, once she has.
    founder: Option<Founder>,
    /// Damage through her plating to starboard less that to port: the side she lies
    /// over to as she fills.
    heel: f32,
    /// Seconds of reserve power left.
    charge: f32,
    /// Blows into her side not yet read from her log, the latest last.
    struck: Vec<Struck>,
}

impl Ship {
    /// Fractions of normal propulsion and gun movement on auxiliary machinery.
    pub const RESERVE_SPEED: f32 = 0.15;
    pub const RESERVE_GUN_RATE: f32 = 0.30;

    /// A sound ship fresh from the dock.
    pub fn new(design: impl Into<Arc<Design>>) -> Self {
        let design = design.into();
        let holds = (0..design.modules().len())
            .map(|i| Compartment::new(&design, i))
            .collect();
        Self {
            charge: design.reserve,
            design,
            holds,
            party: None,
            foundered: false,
            founder: None,
            heel: 0.,
            struck: Vec::new(),
        }
    }

    /// The blows into her side since this was last asked, the earliest first: no more
    /// than the last [`STRUCK_KEPT`] of them.
    pub fn take_struck(&mut self) -> Vec<Struck> {
        std::mem::take(&mut self.struck)
    }

    /// Splice in a sound compartment, preserving damage, equipment and repair assignments.
    pub fn insert_module(&mut self, at: usize, module: Module) -> Result<(), Fault> {
        Arc::make_mut(&mut self.design).insert(at, module)?;
        self.holds.insert(at, Compartment::new(&self.design, at));
        if let Some(task) = &mut self.party {
            let index = match task {
                Task::Module(index) => index,
                Task::Fitting(berth) => &mut berth.module,
            };
            if *index >= at {
                *index += 1;
            }
        }
        Ok(())
    }

    pub fn design(&self) -> &Arc<Design> {
        &self.design
    }

    /// Fit pumps that clear water at `pumps` times a stock crew's rate.
    pub fn fit_pumps(&mut self, pumps: f32) {
        if self.design.pumps() != pumps {
            Arc::make_mut(&mut self.design).fit_pumps(pumps);
        }
    }

    /// Refit her plating and harden her fittings, at sea or in the dock. Every panel
    /// and component keeps the share of its strength it had left, so a knocked-out
    /// fitting stays out until it is mended.
    pub fn protect(&mut self, protection: Protection) {
        if self.design.protection() == protection {
            return;
        }
        Arc::make_mut(&mut self.design).protect(protection);
        for (module, hold) in self.holds.iter_mut().enumerate() {
            let plate = self.design.plate_strength(module);
            let rescale = |now: f32, old: f32, new: f32| {
                if old > 0. { now * new / old } else { new }
            };
            for panel in &mut hold.plates {
                *panel = rescale(*panel, hold.plate_max, plate);
            }
            hold.plate_max = plate;
            let fit = &self.design.modules()[module].fit;
            for (gear, component) in hold.gear.iter_mut().zip(fit) {
                let max = component.health(hold.max, &self.design);
                gear.health = rescale(gear.health, gear.max, max);
                gear.max = max;
            }
        }
    }

    pub fn widen(&mut self, beam_metres: f32) {
        Arc::make_mut(&mut self.design).widen(beam_metres);
    }

    /// Give her hull the form of her line and class: her share of the speed and of the
    /// rate of turn her power, mass and length give her.
    pub fn reform(&mut self, speed_factor: f32, turn_factor: f32) {
        if self.design.speed_factor != speed_factor || self.design.turn_factor != turn_factor {
            let design = Arc::make_mut(&mut self.design);
            design.speed_factor = speed_factor;
            design.turn_factor = turn_factor;
        }
    }

    pub fn move_module(&mut self, from: usize, to: usize) -> Result<(), Fault> {
        Arc::make_mut(&mut self.design).move_module(from, to)?;
        let hold = self.holds.remove(from);
        self.holds.insert(to, hold);
        if let Some(task) = &mut self.party {
            let index = match task {
                Task::Module(i) => i,
                Task::Fitting(b) => &mut b.module,
            };
            *index = if *index == from {
                to
            } else if from < *index && *index <= to {
                *index - 1
            } else if to <= *index && *index < from {
                *index + 1
            } else {
                *index
            };
        }
        Ok(())
    }

    /// Rebuild the turrets on one module, leaving its compartment as it stands.
    pub fn rearm(&mut self, at: usize, gunhouse: crate::Gunhouse) -> Result<(), Fault> {
        Arc::make_mut(&mut self.design).rearm(at, gunhouse)
    }

    /// Fit a set of torpedo tubes into module `at`, beside what it carries, leaving its
    /// compartment as it stands. The new tubes come aboard sound.
    pub fn fit_tubes(&mut self, at: usize) -> Result<Berth, Fault> {
        let berth = Arc::make_mut(&mut self.design).fit(at, Component::TorpedoRack)?;
        let max = self.design.module_structure(at);
        let health = Component::TorpedoRack.health(max, &self.design);
        self.holds[at].gear.push(Gear {
            health,
            max: health,
            out: false,
        });
        Ok(berth)
    }

    pub fn replace_module(&mut self, at: usize, module: Module) -> Result<(), Fault> {
        Arc::make_mut(&mut self.design).replace_module(at, module)?;
        self.holds[at] = Compartment::new(&self.design, at);
        if matches!(self.party, Some(Task::Module(i)) if i == at)
            || matches!(self.party, Some(Task::Fitting(b)) if b.module == at)
        {
            self.party = None;
        }
        Ok(())
    }

    /// One compartment per module, bow to stern.
    pub fn compartments(&self) -> &[Compartment] {
        &self.holds
    }

    pub fn afloat(&self) -> bool {
        !self.foundered
    }

    /// How she went down, or `None` while she is afloat.
    pub fn founder(&self) -> Option<Founder> {
        self.founder
    }

    /// Let the shock of past blows die away over `dt` seconds.
    pub(crate) fn ease_shock(&mut self, dt: f32) {
        let keep = (-dt / SHOCK_HOLD).exp();
        for hold in &mut self.holds {
            hold.shock *= keep;
        }
    }

    /// Hull points left across the ship.
    pub fn hull(&self) -> f32 {
        self.holds.iter().map(|h| h.structure).sum()
    }

    /// Hull points left as a share of the design's, from 0 to 1.
    pub fn integrity(&self) -> f32 {
        self.hull() / self.design.structure()
    }

    pub fn state(&self, berth: Berth) -> State {
        let Some(hold) = self.holds.get(berth.module) else {
            return State::Out;
        };
        match hold.gear.get(berth.index) {
            Some(gear) if !hold.wrecked && !gear.out => {
                if gear.health > 0.5 * gear.max {
                    State::Working
                } else {
                    State::Damaged
                }
            }
            _ => State::Out,
        }
    }

    /// Strength left in one component, from 0 to 1.
    pub fn health(&self, berth: Berth) -> f32 {
        self.holds
            .get(berth.module)
            .and_then(|hold| hold.gear.get(berth.index))
            .map_or(0., |gear| gear.health / gear.max)
    }

    /// Every berth carrying one kind of component, with its state.
    pub fn fitted(&self, component: Component) -> impl Iterator<Item = (Berth, State)> + '_ {
        self.design
            .modules()
            .iter()
            .enumerate()
            .flat_map(move |(module, m)| {
                m.fit
                    .iter()
                    .enumerate()
                    .filter(move |(_, c)| **c == component)
                    .map(move |(index, _)| Berth { module, index })
            })
            .map(|berth| (berth, self.state(berth)))
    }

    /// Share of her length full of water, counting each module by how full it is.
    pub fn water_aboard(&self) -> f32 {
        let water: f32 = (0..self.holds.len())
            .map(|i| self.holds[i].water() * self.design.module_length(i))
            .sum();
        water / self.design.length()
    }

    /// Share of normal speed available at the telegraph. Water aboard drags on the
    /// main drive, which loses [`FLOOD_DRAG`] of its speed for each share of her
    /// length full.
    pub fn propulsion(&self) -> f32 {
        if self.foundered {
            return 0.;
        }
        let running = self.running();
        if running == 0. && self.design.auxiliary_drive {
            return Self::RESERVE_SPEED;
        }
        running / self.design.count(Component::Engine) as f32
            * (1. - FLOOD_DRAG * self.water_aboard()).max(0.)
    }

    /// Output of the engines still turning, counted in engines.
    fn running(&self) -> f32 {
        self.fitted(Component::Engine)
            .map(|(_, state)| state.output())
            .sum()
    }

    /// Auxiliary drive takes over immediately when the last main engine goes out.
    pub fn on_reserve_power(&self) -> bool {
        self.afloat() && self.design.auxiliary_drive && self.running() == 0.
    }

    /// Speed of powered traverse and elevation on a serviceable mount.
    pub fn gun_train_rate(&self) -> f32 {
        if self.on_reserve_power() {
            Self::RESERVE_GUN_RATE
        } else if self.powered() {
            1.
        } else {
            0.
        }
    }

    /// Whether a running engine, auxiliary machinery or battery can power the weapons.
    pub fn powered(&self) -> bool {
        self.afloat() && (self.design.auxiliary_drive || self.charge > 0. || self.running() > 0.)
    }

    /// Battery charge, from 0 to 1. Auxiliary machinery can supply power continuously.
    pub fn reserve(&self) -> f32 {
        if self.design.reserve > 0. {
            self.charge / self.design.reserve
        } else {
            0.
        }
    }

    /// Whether a component can be used right now: in service, and powered.
    pub fn ready(&self, berth: Berth) -> bool {
        self.powered() && self.state(berth) != State::Out
    }

    /// Drain the reserve while the engines are stopped and refill it while they run.
    pub(crate) fn draw_power(&mut self, dt: f32) {
        self.charge = if self.design.auxiliary_drive || self.running() > 0. {
            (self.charge + RECHARGE * dt).min(self.design.reserve)
        } else {
            (self.charge - dt).max(0.)
        };
    }

    pub(crate) fn recharge(&mut self) {
        self.charge = self.design.reserve;
    }

    /// Multiple of the normal reload time. A ship built without a director has
    /// nothing to lose. One that carries them loads slowly once they are gone.
    pub fn reload_factor(&self) -> f32 {
        let best = self
            .fitted(Component::Director)
            .map(|(_, state)| state.output())
            .reduce(f32::max);
        match best {
            None => 1.,
            Some(output) if output >= 1. => 1.,
            Some(output) if output > 0. => 1.3,
            Some(_) => 1.65,
        }
    }

    /// How many vital modules are wrecked, and how few of them would sink her.
    pub fn flooding(&self) -> (usize, usize) {
        let vitals = self.design.vitals();
        let wrecked = vitals.clone().filter(|&m| self.holds[m].wrecked).count();
        let mut lengths: Vec<f32> = vitals.map(|m| self.design.module_length(m)).collect();
        lengths.sort_by(|a, b| b.total_cmp(a));
        let whole: f32 = lengths.iter().sum();
        let mut gone = 0.;
        let fatal = lengths
            .iter()
            .enumerate()
            .position(|(i, length)| {
                gone += length;
                self.design.sunk_by(i + 1, gone, whole)
            })
            .map_or(lengths.len(), |last| last + 1);
        (wrecked, fatal)
    }

    /// Whether losing one more vital module could sink her.
    pub fn in_peril(&self) -> bool {
        let (mut wrecked, mut whole, mut largest, mut count) = (0., 0., 0_f32, 0);
        for module in self.design.vitals() {
            let length = self.design.module_length(module);
            whole += length;
            if self.holds[module].wrecked {
                wrecked += length;
                count += 1;
            } else {
                largest = largest.max(length);
            }
        }
        !self.foundered && self.design.sunk_by(count + 1, wrecked + largest, whole)
    }

    /// The module and stretch of plating over a point on the hull, `aft` metres behind
    /// the bow tip and `abeam` metres to starboard of the centreline (negative to port).
    pub fn panel_at(&self, aft: f32, abeam: f32) -> (usize, Panel) {
        let module = self.design.module_at(aft);
        let (fore, end) = self.design.span(module);
        let side = if abeam < 0. {
            Side::Port
        } else {
            Side::Starboard
        };
        (module, Panel::new(side, aft < 0.5 * (fore + end)))
    }

    /// A shell into her side, `aft` metres behind the bow tip and `abeam` metres to
    /// starboard (negative to port).
    ///
    /// `calibre` is the round's width in inches, or `None` for a blow no plate can
    /// turn, such as a ram or a bomb through the deck. A round no wider than the plate
    /// left on the panel it lands on glances off: it does no harm and only scuffs the
    /// plate. A sound panel turns rounds up to the design's full thickness, and one
    /// worn to half turns rounds up to half of it, so heavy guns open the way for light
    /// ones.
    ///
    /// Damage is what a round that gets through does against sound plate. The plate is
    /// worn by every blow that gets through, and the more worn it is the more gets
    /// through, up to twice the damage once it is gone. Fire kept on one spot tells,
    /// and a fresh beam turned to the enemy starts over. What gets through reaches the
    /// module as [`Ship::strike_hull`] does, bays and all.
    pub fn strike_side(
        &mut self,
        aft: f32,
        abeam: f32,
        damage: f32,
        calibre: Option<f32>,
    ) -> Vec<Loss> {
        self.strike_into(aft, abeam, damage, calibre, Reach::Bays)
    }

    /// As [`Ship::strike_side`], for a blow that got only as far into her as `reach`.
    /// The module takes what gets through the plating, but the engines and magazines
    /// in its bays are harmed only when the blow reaches them.
    ///
    /// Each blow is written in her log for [`Ship::take_struck`], even one that does
    /// no damage: it was still a round striking her.
    pub fn strike_into(
        &mut self,
        aft: f32,
        abeam: f32,
        damage: f32,
        calibre: Option<f32>,
        reach: Reach,
    ) -> Vec<Loss> {
        if self.foundered {
            return Vec::new();
        }
        let (module, panel) = self.panel_at(aft, abeam);
        let thickness = self.design.thickness;
        let hold = &mut self.holds[module];
        let left = hold.plating(panel);
        let plate = &mut hold.plates[panel.index()];
        let turned = calibre.is_some_and(|calibre| calibre <= thickness * left);
        let mut struck = Struck {
            aft,
            abeam,
            calibre,
            plate: thickness * left,
            turned,
            dealt: 0.,
            losses: Vec::new(),
        };
        if damage > 0. && turned {
            *plate = (*plate - SCUFF * damage).max(0.);
        } else if damage > 0. {
            *plate = (*plate - damage).max(0.);
            struck.dealt = damage * (1. + (BARE - 1.) * (1. - left));
            self.heel += struck.dealt * if abeam < 0. { -1. } else { 1. };
            struck.losses = self.strike_reaching(aft, struck.dealt, reach);
        }
        let losses = struck.losses.clone();
        if self.struck.len() >= STRUCK_KEPT {
            self.struck.remove(0);
        }
        self.struck.push(struck);
        losses
    }

    /// A penetrating hit on the module `aft` metres behind the bow tip, for just the
    /// damage given: plating plays no part. [`Ship::strike_side`] works out a shell
    /// into her side from the plating it lands on.
    ///
    /// The module there takes the damage, and so does everything in its bays. A
    /// round's path decides which bays it reaches instead: see [`Ship::strike_into`]. A
    /// module that is already wrecked passes half of it to the modules on each side.
    pub fn strike_hull(&mut self, aft: f32, damage: f32) -> Vec<Loss> {
        self.strike_reaching(aft, damage, Reach::Bays)
    }

    fn strike_reaching(&mut self, aft: f32, damage: f32, reach: Reach) -> Vec<Loss> {
        let mut losses = Vec::new();
        if self.foundered || damage <= 0. {
            return losses;
        }
        let module = self.design.module_at(aft);
        // The whole of the blow shakes her there, however little of it the module had
        // left to take.
        self.holds[module].shock += damage;
        if self.holds[module].wrecked {
            // The blow first tears open what the party has patched over the hole, so the
            // sea gains on the pumps again. What is left of it carries on into the
            // modules on either side.
            let hold = &mut self.holds[module];
            let torn = damage.min(hold.structure);
            hold.structure -= torn;
            hold.ceiling -= torn * SCAR;
            let damage = damage - torn;
            let sound = |i: &usize| !self.holds[*i].wrecked;
            let beside: Vec<usize> = (0..module)
                .rev()
                .find(sound)
                .into_iter()
                .chain((module + 1..self.holds.len()).find(sound))
                .collect();
            for &next in beside.iter().filter(|_| damage > 0.) {
                let spilt = damage * SPILL / beside.len() as f32;
                let spill_reach = if reach == Reach::DeckBlast {
                    Reach::Bays
                } else {
                    reach
                };
                self.hurt(next, spilt, spill_reach, &mut losses);
            }
        } else {
            self.hurt(module, damage, reach, &mut losses);
        }
        self.settle(&mut losses);
        losses
    }

    /// A torpedo's hole below the waterline, `aft` metres behind the bow tip. The sea
    /// pours into the module there, [`BREACH`] of it at a rush, before the crew can shore
    /// the hole, and her pumps clear it afterwards. A ship that does not leak, or a
    /// module already flooded, takes no more.
    pub fn breach(&mut self, aft: f32) {
        self.breach_by(aft, 1.);
    }

    /// A breach that lets in only `share` of the sea a full one does: a torpedo spent
    /// against her bulges.
    pub fn breach_by(&mut self, aft: f32, share: f32) {
        if self.foundered || !self.design.leaks {
            return;
        }
        let hold = &mut self.holds[self.design.module_at(aft)];
        if !hold.wrecked {
            hold.inrush = (hold.inrush + BREACH * share.clamp(0., 1.)).min(1.);
        }
    }

    /// A hit on one fitted component. The hull behind it is not harmed.
    pub fn strike_fitting(&mut self, berth: Berth, damage: f32) -> Vec<Loss> {
        let mut losses = Vec::new();
        if self.foundered || damage <= 0. || self.state(berth) == State::Out {
            return losses;
        }
        let gear = &mut self.holds[berth.module].gear[berth.index];
        gear.health = (gear.health - damage).max(0.);
        if gear.health == 0. {
            gear.out = true;
            losses.push(Loss::Knocked(berth));
            if self.design.component(berth) == Some(Component::Magazine) {
                self.detonate(berth.module, &mut losses);
            }
        }
        self.settle(&mut losses);
        losses
    }

    fn hurt(&mut self, module: usize, damage: f32, reach: Reach, losses: &mut Vec<Loss>) {
        let reached = reach.reaches(&self.design, module);
        let hold = &mut self.holds[module];
        if hold.wrecked {
            return;
        }
        let dealt = damage.min(hold.structure);
        hold.structure -= dealt;
        hold.ceiling -= dealt * SCAR;
        let mut blown = false;
        let fit = &self.design.modules()[module].fit;
        let mut deck_blast = reach == Reach::DeckBlast;
        for (index, (gear, component)) in hold.gear.iter_mut().zip(fit).enumerate() {
            if gear.out || !reached {
                continue;
            }
            if component.slot() != Slot::Bay {
                if !deck_blast {
                    continue;
                }
                deck_blast = false;
            }
            gear.health = (gear.health - damage).max(0.);
            if gear.health == 0. {
                gear.out = true;
                losses.push(Loss::Knocked(Berth { module, index }));
                blown |= *component == Component::Magazine;
            }
        }
        if blown {
            self.detonate(module, losses);
        } else if hold.structure <= 0. {
            hold.wrecked = true;
            hold.water = 1.;
            hold.inrush = 0.;
            losses.push(Loss::Wrecked(module));
        }
    }

    fn detonate(&mut self, module: usize, losses: &mut Vec<Loss>) {
        let hold = &mut self.holds[module];
        hold.ceiling -= hold.structure * SCAR;
        hold.structure = 0.;
        // A magazine going up breaks her back there, if it sinks her.
        hold.shock = hold.shock.max(SNAP * hold.max);
        hold.wrecked = true;
        hold.water = 1.;
        hold.inrush = 0.;
        losses.push(Loss::Detonated(module));
        losses.push(Loss::Wrecked(module));
        let blast = hold.max * BLAST;
        for next in [module.checked_sub(1), Some(module + 1)]
            .into_iter()
            .flatten()
        {
            if next < self.holds.len() {
                self.hurt(next, blast, Reach::Bays, losses);
            }
        }
    }

    /// The ship goes down once enough of its vital length is wrecked, or enough of its
    /// vital compartments (see [`Design::sinks_after`]). On an armoured ship only the
    /// citadel counts, so wrecked ends cannot sink it.
    pub(crate) fn settle(&mut self, losses: &mut Vec<Loss>) {
        if self.foundered {
            return;
        }
        let (mut wrecked, mut whole, mut count) = (0., 0., 0);
        for module in self.design.vitals() {
            let length = self.design.module_length(module);
            whole += length;
            if self.holds[module].wrecked {
                wrecked += length;
                count += 1;
            }
        }
        if self.design.sunk_by(count, wrecked, whole) {
            self.foundered = true;
            self.founder = Some(self.manner());
            self.party = None;
            losses.push(Loss::Foundered);
        }
    }

    /// How she goes down as she founders: broken where a blow far too heavy for her
    /// has just fallen, else by whichever end the water lies in, else over on the side
    /// that took the most through her plating.
    fn manner(&self) -> Founder {
        if let Some(broken) = self.snapped() {
            return broken;
        }
        let length = self.design.length();
        let (mut water, mut moment) = (0., 0.);
        for (module, hold) in self.holds.iter().enumerate() {
            let (fore, end) = self.design.span(module);
            let volume = hold.water() * (end - fore);
            water += volume;
            moment += volume * (0.5 * (fore + end) - 0.5 * length);
        }
        let trim = if water > 0. {
            moment / (water * 0.5 * length)
        } else {
            0.
        };
        if trim <= -TRIM {
            Founder::ByTheHead
        } else if trim >= TRIM {
            Founder::ByTheStern
        } else if self.heel < 0. {
            Founder::Capsized(Side::Port)
        } else {
            Founder::Capsized(Side::Starboard)
        }
    }

    /// Her back broken at the module most shaken, if any has taken [`SNAP`] times its
    /// structure lately.
    fn snapped(&self) -> Option<Founder> {
        let (module, _) = (0..self.holds.len())
            .map(|m| (m, self.holds[m].shock / self.holds[m].max))
            .filter(|&(_, shock)| shock >= SNAP)
            .max_by(|a, b| a.1.total_cmp(&b.1))?;
        let length = self.design.length();
        let (fore, end) = self.design.span(module);
        let (low, high) = BREAK_SPAN;
        let aft = (0.5 * (fore + end)).clamp(low * length, high * length);
        Some(Founder::Broken { aft })
    }

    /// A stem driven clean through her `aft` metres behind the bow tip: the module there
    /// is wrecked and shaken [`SNAP`] times over, and she founders broken in two there.
    pub fn cut_in_two(&mut self, aft: f32) -> Vec<Loss> {
        let mut losses = Vec::new();
        if self.foundered {
            return losses;
        }
        let module = self.design.module_at(aft);
        let hold = &mut self.holds[module];
        hold.shock = hold.shock.max(SNAP * hold.max);
        if !hold.wrecked {
            hold.ceiling -= hold.structure * SCAR;
            hold.structure = 0.;
            hold.wrecked = true;
            hold.water = 1.;
            hold.inrush = 0.;
            losses.push(Loss::Wrecked(module));
        }
        self.foundered = true;
        self.founder = self.snapped().or(Some(Founder::Broken { aft }));
        self.party = None;
        losses.push(Loss::Foundered);
        losses
    }

    /// Send her down at once, going down `how` whatever her damage: for the dev tools,
    /// to watch each way a ship founders.
    pub fn scuttle(&mut self, how: Founder) {
        if !self.foundered {
            self.foundered = true;
            self.founder = Some(how);
            self.party = None;
        }
    }

    /// A blow still on its way as she founders, `aft` metres behind the bow tip: the
    /// rest of the salvo that sank her. It does no more harm, but its shock counts
    /// toward breaking her, so a broadside far too heavy for her snaps her though its
    /// first rounds sank her.
    pub fn shake(&mut self, aft: f32, damage: f32) {
        if damage <= 0. {
            return;
        }
        let module = self.design.module_at(aft);
        self.holds[module].shock += damage;
        if self.foundered && !matches!(self.founder, Some(Founder::Broken { .. })) {
            self.founder = self.snapped().or(self.founder);
        }
    }
}
