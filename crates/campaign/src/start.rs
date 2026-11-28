//! The ship a run starts in, picked before her first patrol.
use crate::{Card, DockModule, Fittings, Run};
use shipvivor_artillery::FireControl;
use shipvivor_shipyard::{Design, Protection, Ship};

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

/// The hulls a run can start in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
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
                "Fast and long-armed. She kills from beyond the enemy's reach, but her plate is \
                 thin, so every hit she takes counts."
            }
            Self::HeavyDestroyer => {
                "Built like a tank. She closes the range, shrugs off hits that would sink a \
                 cruiser and finishes the job with torpedoes."
            }
        }
    }

    /// The refits only her line is offered, in the order a run tends to reach them.
    pub fn line(self) -> &'static [&'static str] {
        match self {
            Self::LightCruiser => &[
                "Long guns: slow to load, hard-hitting, deadly accurate",
                "Missile racks and search radar",
                "Close-in weapons that shred whole air wings",
                "A bow railgun that punches clean through a battleship",
            ],
            Self::HeavyDestroyer => &[
                "Guided torpedoes that fan out across a fleet",
                "Guns mounted low in her hull sides",
                "Torpedo bulges once she is a battleship",
                "A heavy bombard that levels shore works and concrete pens",
            ],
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
            Self::HeavyDestroyer => Fittings::default(),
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
    /// is hers alone, and the destroyer's bulges and bombard work hers.
    pub fn takes(self, card: Card) -> bool {
        if CRUISER_GUNNERY.contains(&card) || CRUISER_AIR.contains(&card) {
            self == Self::LightCruiser
        } else if DESTROYER_REFITS.contains(&card) {
            self == Self::HeavyDestroyer
        } else {
            true
        }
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
        assert!(design.top_speed() > cruiser.ship.design().top_speed());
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
