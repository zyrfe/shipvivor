//! The ship a run starts in, picked before her first patrol.
use crate::{Card, DockModule, Fittings, Run, ShipBeam};
use shipvivor_artillery::FireControl;
use shipvivor_shipyard::{Design, Protection, Ship, Stem};

/// The light cruiser's long-range gunnery: cards dealt and fitted only on her line.
pub const CRUISER_GUNNERY: [Card; 3] = [
    Card::SuppressingFire,
    Card::LongBaseRangefinders,
    Card::PlungingFire,
];

/// The light cruiser's air defence: search radar and close-in weapon systems. Fitted
/// only on her line.
pub const CRUISER_AIR: [Card; 2] = [Card::SearchRadar, Card::Ciws];

/// The heavy destroyer's brawling refits: torpedo bulges, and the work on her heavy
/// bombard. Fitted only on her line.
pub const DESTROYER_REFITS: [Card; 3] = [
    Card::TorpedoBulges,
    Card::BombardLoaders,
    Card::BombardShells,
];

/// The heavy destroyer's ram bow, a step at a time: the ice-breaking forefoot, then the
/// cutting ram built onto it. Dealt and fitted only on her line, and in the yard on her
/// bow.
pub const DESTROYER_RAM: [Card; 2] = [Card::IceBreakingForefoot, Card::CuttingRam];

/// The heavy destroyer's stock ram stem feels this share of a blow taken on it, against
/// one taken anywhere else (a cruiser's stem feels half)...
pub const RAM_STEM_TAKE: f32 = 0.25;
/// ...deals this many times the blow of a cruiser's stem...
pub const RAM_STEM_DEAL: f32 = 1.5;
/// ...and crushes ice this many times as hard, so the bergs she breaks in one ram are
/// half again as big.
pub const RAM_STEM_ICE: f32 = 1.5;
/// The ice-breaking forefoot crushes ice this many times as hard as a cruiser's stem...
pub const FOREFOOT_ICE: f32 = 2.5;
/// ...and she loses this share of the way ice would take off her.
pub const FOREFOOT_WAY: f32 = 0.4;
/// The cutting ram cuts a ship in two from a closing speed of this share of her top
/// speed.
pub const CUTTING_PACE: f32 = 0.6;
/// The cruiser's top speed grows by this share for each class of hull past an escort:
/// her lines grow finer as she lengthens.
pub const CRUISER_CLASS_SPEED: f32 = 0.04;
/// Modules fewer than a cruiser's of the same class the destroyer's hull runs to, on
/// every class past an escort: she stays short and squat.
pub const DESTROYER_SHORTER: usize = 2;
/// The destroyer's hull may be rebuilt as the next class up once she is this share of
/// the length a cruiser's must be.
pub const DESTROYER_LENGTH: f32 = 0.85;

/// The hulls a run can start in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum StartingHull {
    /// Long-barrelled guns that outreach a destroyer's, under thin plate, and no tubes.
    #[default]
    LightCruiser,
    /// Built like a tank: a third again the hull, half again the plate and a second
    /// engine, with one main gun to the cruiser's two and tubes in the bow, amidships and
    /// the stern.
    HeavyDestroyer,
}

impl StartingHull {
    pub const ALL: [Self; 2] = [Self::LightCruiser, Self::HeavyDestroyer];

    /// The word the settings files keep it under.
    pub fn id(self) -> &'static str {
        match self {
            Self::LightCruiser => "light_cruiser",
            Self::HeavyDestroyer => "heavy_destroyer",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|hull| hull.id() == id)
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::LightCruiser => "Light cruiser",
            Self::HeavyDestroyer => "Heavy destroyer",
        }
    }

    /// Her role in a few words, shown under her name on the career page.
    pub fn role(self) -> &'static str {
        match self {
            Self::LightCruiser => "Speed, reach and air defence",
            Self::HeavyDestroyer => "Close-in brawler",
        }
    }

    /// How she fights, for a player choosing a hull.
    pub fn pitch(self) -> &'static str {
        match self {
            Self::LightCruiser => {
                "Sleek and fast, with the longest guns afloat. She kills from beyond the \
                 enemy's reach, but her plate is thin, so every hit she takes counts."
            }
            Self::HeavyDestroyer => {
                "Squat, low and armoured to the hilt. Slower than a cruiser but quick on the \
                 helm, she closes the range, shrugs off hits and slugs it out with torpedoes, \
                 her bombard and a ram bow."
            }
        }
    }

    /// The refits only her line is offered, in the order a run tends to reach them.
    pub fn line(self) -> &'static [&'static str] {
        match self {
            Self::LightCruiser => &[
                "Long guns: slow to load, hard-hitting, deadly accurate",
                "More speed and more reach with every bigger hull",
                "Missile racks and search radar",
                "Close-in weapons that shred whole air wings",
                "A bow railgun that punches clean through a battleship",
            ],
            Self::HeavyDestroyer => &[
                "A ram bow that cuts through ice and ships alike",
                "Guided torpedoes that fan out across a fleet",
                "Guns mounted low in her hull sides",
                "Torpedo bulges once she is a monitor",
                "A heavy bombard that levels shore works and concrete pens",
            ],
        }
    }

    /// Her hull of class `beam`, as the yard names it for her line.
    pub fn class_name(self, beam: ShipBeam) -> &'static str {
        match (self, beam) {
            (Self::LightCruiser, ShipBeam::Escort) => "Light cruiser",
            (Self::LightCruiser, ShipBeam::HeavyCruiser) => "Heavy cruiser",
            (Self::LightCruiser, ShipBeam::Battleship) => "Battlecruiser",
            (Self::LightCruiser, ShipBeam::HeavyBattleship) => "Large cruiser",
            (Self::LightCruiser, ShipBeam::UltraHeavyBattleship) => "Fast battleship",
            (Self::HeavyDestroyer, ShipBeam::Escort) => "Heavy destroyer",
            (Self::HeavyDestroyer, ShipBeam::HeavyCruiser) => "Armoured cruiser",
            (Self::HeavyDestroyer, ShipBeam::Battleship) => "Monitor",
            (Self::HeavyDestroyer, ShipBeam::HeavyBattleship) => "Battleship",
            (Self::HeavyDestroyer, ShipBeam::UltraHeavyBattleship) => "Dreadnought",
        }
    }

    /// Her hull of class `beam` in a word or two, for a tile's caption.
    pub fn class_short_name(self, beam: ShipBeam) -> &'static str {
        match (self, beam) {
            (Self::LightCruiser, ShipBeam::Escort) => "Lt cruiser",
            (Self::LightCruiser, ShipBeam::HeavyCruiser) => "Hvy cruiser",
            (Self::LightCruiser, ShipBeam::Battleship) => "B'cruiser",
            (Self::LightCruiser, ShipBeam::HeavyBattleship) => "Lg cruiser",
            (Self::LightCruiser, ShipBeam::UltraHeavyBattleship) => "Fast b'ship",
            (Self::HeavyDestroyer, ShipBeam::Escort) => "Hvy destroyer",
            (Self::HeavyDestroyer, ShipBeam::HeavyCruiser) => "Arm. cruiser",
            (Self::HeavyDestroyer, ShipBeam::Battleship) => "Monitor",
            (Self::HeavyDestroyer, ShipBeam::HeavyBattleship) => "Battleship",
            (Self::HeavyDestroyer, ShipBeam::UltraHeavyBattleship) => "Dreadnought",
        }
    }

    /// Her beam in metres on a hull of class `beam`: the destroyer's is
    /// [`Design::DESTROYER_BEAM`] times a cruiser's.
    pub fn beam_metres(self, beam: ShipBeam) -> f32 {
        match self {
            Self::LightCruiser => beam.metres(),
            Self::HeavyDestroyer => beam.metres() * Design::DESTROYER_BEAM,
        }
    }

    /// The most modules, bow and stern included, her hull of class `beam` runs to: the
    /// destroyer's [`DESTROYER_SHORTER`] fewer past an escort's.
    pub fn most_modules(self, beam: ShipBeam) -> usize {
        match (self, beam) {
            (Self::HeavyDestroyer, ShipBeam::Escort) | (Self::LightCruiser, _) => {
                beam.most_modules()
            }
            (Self::HeavyDestroyer, _) => beam.most_modules() - DESTROYER_SHORTER,
        }
    }

    /// The shortest hull of her line that may be rebuilt as class `beam`: the destroyer
    /// steps up while still short ([`DESTROYER_LENGTH`]).
    pub fn min_length(self, beam: ShipBeam) -> f32 {
        match self {
            Self::LightCruiser => beam.min_length(),
            Self::HeavyDestroyer => beam.min_length() * DESTROYER_LENGTH,
        }
    }

    /// Her hull form's share of the speed her power and mass give her, on a hull of
    /// class `beam`: the cruiser's lines grow finer with each class
    /// ([`CRUISER_CLASS_SPEED`]), and the destroyer's squat hull is always slow.
    pub fn speed_factor(self, beam: ShipBeam) -> f32 {
        match self {
            Self::LightCruiser => 1. + CRUISER_CLASS_SPEED * f32::from(beam.steps()),
            Self::HeavyDestroyer => Design::DESTROYER_SPEED,
        }
    }

    /// Her hull form's share of the rate of turn her length gives her.
    pub fn turn_factor(self) -> f32 {
        match self {
            Self::LightCruiser => 1.,
            Self::HeavyDestroyer => Design::DESTROYER_TURN,
        }
    }

    pub fn design(self) -> Design {
        match self {
            Self::LightCruiser => Design::breakwater(),
            Self::HeavyDestroyer => Design::heavy_destroyer(),
        }
    }

    /// Her plate before any armour is fitted.
    pub fn protection(self) -> Protection {
        match self {
            Self::LightCruiser => Protection::LIGHT_CRUISER,
            Self::HeavyDestroyer => Protection::HEAVY_DESTROYER,
        }
    }

    /// What she sails with before any card: the light cruiser's long barrels are a rank
    /// of muzzle velocity.
    pub fn fittings(self) -> Fittings {
        match self {
            // The cruiser's deck guns are one-inch: she fights with her main battery,
            // and the destroyer's two-inch guns make up for her single turret.
            Self::LightCruiser => Fittings {
                velocity: 1,
                one_inch_deck_guns: true,
                long_guns: true,
                ..Fittings::default()
            },
            Self::HeavyDestroyer => Fittings {
                deep_plate: true,
                ..Fittings::default()
            },
        }
    }

    /// Her main battery's scatter, as a multiple of the stock crew's: the cruiser lays
    /// her guns from a steadier platform, and the destroyer's are sloppy off her lively
    /// deck.
    pub fn dispersion(self) -> f32 {
        match self {
            Self::LightCruiser => 0.65,
            Self::HeavyDestroyer => 1.25,
        }
    }

    /// The yard builds a section of `module` into a ship of her line. Missile racks are
    /// the light cruiser's alone, and the heavy bombard the heavy destroyer's.
    pub fn builds(self, module: DockModule) -> bool {
        match module {
            DockModule::Missiles => self == Self::LightCruiser,
            DockModule::Bombard => self == Self::HeavyDestroyer,
            _ => true,
        }
    }

    /// Her line can rebuild her bow turret as a railgun: the light cruiser's.
    pub fn rails(self) -> bool {
        self == Self::LightCruiser
    }

    /// A ship of her line can be fitted with `card`. The cruiser's long-range gunnery
    /// is hers alone, and the destroyer's bulges, bombard work and ram hers.
    pub fn takes(self, card: Card) -> bool {
        if CRUISER_GUNNERY.contains(&card) || CRUISER_AIR.contains(&card) {
            self == Self::LightCruiser
        } else if DESTROYER_REFITS.contains(&card) || DESTROYER_RAM.contains(&card) {
            self == Self::HeavyDestroyer
        } else {
            true
        }
    }
}

/// The heavy destroyer's ram bow at rank `ram` (see [`Fittings::ram`]), on a ship whose
/// top speed is `top_speed`. Her reinforced ram stem feels less of a ram, deals more and
/// breaks bigger ice. The forefoot breaks bigger ice again without harm and shoulders
/// through it, and the cutting ram cuts a ship no heavier than her in two from
/// [`CUTTING_PACE`] of her top speed.
pub fn ram_stem(ram: u16, top_speed: f32) -> Stem {
    Stem {
        take: RAM_STEM_TAKE,
        deal: RAM_STEM_DEAL,
        ice: if ram >= 1 { FOREFOOT_ICE } else { RAM_STEM_ICE },
        ice_proof: ram >= 1,
        ice_way: if ram >= 1 { FOREFOOT_WAY } else { 1. },
        cuts_at: (ram >= 2).then_some(CUTTING_PACE * top_speed),
    }
}

impl Run {
    /// This run, before her first patrol, in a new ship of `hull`.
    #[must_use]
    pub fn with_hull(mut self, hull: StartingHull) -> Self {
        self.hull = hull;
        self.ship = Ship::new(hull.design());
        self.fittings = hull.fittings();
        self.refit_protection();
        self
    }

    /// Her beam in metres on a hull of class `beam`, as her line builds it.
    pub fn class_beam(&self, beam: ShipBeam) -> f32 {
        self.hull.beam_metres(beam)
    }

    /// Her hull of class `beam`, as the yard names it for her line.
    pub fn class_name(&self, beam: ShipBeam) -> &'static str {
        self.hull.class_name(beam)
    }

    /// Her hull of class `beam` in a word or two, for a tile's caption.
    pub fn class_short_name(&self, beam: ShipBeam) -> &'static str {
        self.hull.class_short_name(beam)
    }

    /// How her stem meets what she rams: the cruiser's is a stock stem, and the
    /// destroyer's her ram bow as fitted (see [`ram_stem`]).
    pub fn stem(&self) -> Stem {
        if self.hull != StartingHull::HeavyDestroyer {
            return Stem::STOCK;
        }
        let top = self.ship.design().top_speed() * self.fittings.speed_factor();
        ram_stem(self.fittings.ram, top)
    }

    /// Give her hull the form of her line and class: see [`StartingHull::speed_factor`].
    pub(crate) fn refit_form(&mut self) {
        let hull = self.hull;
        self.ship
            .reform(hull.speed_factor(self.fittings.beam), hull.turn_factor());
    }

    /// Her main battery's fire control: her hull's scatter, and the cruiser's gunnery
    /// cards.
    pub fn fire_control(&self) -> FireControl {
        let fit = &self.fittings;
        FireControl {
            dispersion: self.hull.dispersion(),
            rangefinders: fit.rangefinders,
            suppression: fit.suppression,
            plunging: fit.plunging,
            punch: if fit.long_guns { crate::LONG_GUN_PUNCH } else { 1. },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shipvivor_shipyard::{Component, TubeAim};

    #[test]
    fn each_hull_starts_as_described() {
        let cruiser = Run::default();
        assert_eq!(cruiser.hull, StartingHull::LightCruiser);
        assert_eq!(cruiser.fittings.velocity, 1);
        assert!(cruiser.ship.design().tube_mounts().is_empty());

        let destroyer = Run::default().with_hull(StartingHull::HeavyDestroyer);
        let design = destroyer.ship.design();
        let aims: Vec<TubeAim> = design.tube_mounts().iter().map(|t| t.aim).collect();
        assert_eq!(aims, [TubeAim::Ahead, TubeAim::Beam, TubeAim::Astern]);
        assert_eq!(design.count(Component::Engine), 2);
        assert_eq!(design.machinery(), Some(3));
        // Squat and beamy: slower than the cruiser for her two engines, but handier.
        assert!(design.top_speed() < cruiser.ship.design().top_speed());
        assert!(design.turn_rate() > cruiser.ship.design().turn_rate());
        assert!(design.beam() > cruiser.ship.design().beam());
        assert!(design.protection().thickness > cruiser.ship.design().protection().thickness);
        assert_eq!(destroyer.fittings.velocity, 0);
        // Fewer guns, more hull: one main turret to the cruiser's two, and a third again
        // the structure.
        assert_eq!(design.gun_stations().len(), 1);
        assert_eq!(cruiser.ship.design().gun_stations().len(), 2);
        assert!(design.structure() > 1.25 * cruiser.ship.design().structure());
    }

    #[test]
    fn each_line_gets_its_own_refits() {
        use crate::DockModule;
        let cruiser = Run::default();
        let destroyer = Run::default().with_hull(StartingHull::HeavyDestroyer);
        // Missile racks are the cruiser's: the destroyer's yard does not stock them.
        assert!(cruiser.stock().any(|m| m == DockModule::Missiles));
        assert!(!destroyer.stock().any(|m| m == DockModule::Missiles));
        assert!(destroyer.stock_refusal(DockModule::Missiles).is_some());
        // Hull-side casemates are the destroyer's.
        assert!(destroyer.ship.design().hull_casemates);
        assert!(!cruiser.ship.design().hull_casemates);
        // The cruiser's long guns load slower, hit harder and scatter less.
        let (long, short) = (cruiser.fire_control(), destroyer.fire_control());
        assert!(cruiser.fittings.reload() > destroyer.fittings.reload());
        assert!(long.driven(10) > short.driven(10));
        assert!(long.dispersion < short.dispersion);
        // Her weight of fire still comes out ahead at every bore.
        for force in [2_u16, 6, 10, 14] {
            let rate = |run: &Run, fire: FireControl| {
                f32::from(fire.driven(force)) / run.fittings.reload()
            };
            assert!(rate(&cruiser, long) >= rate(&destroyer, short), "{force}");
        }
    }
}
