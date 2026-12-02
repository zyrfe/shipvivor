//! Authored ammunition for the compressed game sea. Plate thicknesses are game tiers.
use crate::Round;

/// Metres a stock round carries.
const STOCK_REACH: f32 = 780.;
/// The stock loading curve runs through these two guns, each given as its bore in
/// inches and the seconds one barrel takes to load.
const LOADING: ((f32, f32), (f32, f32)) = ((4., 3.5), (30., 42.));
/// Share of a faster round's gain in muzzle speed that it gains in reach: a round half
/// again as fast carries about a third farther.
const REACH_GAIN: f32 = 0.65;
/// Ranks of velocity a round can take.
pub const MOST_VELOCITY: u16 = 5;
/// Share of a round's penetration each rank of piercing caps adds.
const CAP_GAIN: f32 = 0.25;
/// Share of its reach each hull class past an escort adds to a round from the light
/// cruiser's long guns: laid from a bigger, steadier, higher platform with a taller
/// director, they carry farther the bigger she grows.
pub const CLASS_REACH: f32 = 0.1;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MainShell {
    pub bore: u16,
    pub caps: u16,
    pub velocity: u16,
    /// Hull classes past an escort her long guns are laid from: each carries the round
    /// [`CLASS_REACH`] farther. Zero on any other gun.
    pub class_steps: u16,
}

impl MainShell {
    pub const STOCK: Self = Self {
        bore: 0,
        caps: 0,
        velocity: 0,
        class_steps: 0,
    };
    pub fn calibre_inches(self) -> f32 {
        4. + f32::from(self.bore)
    }
    /// Metres a second at the muzzle. The first rank of velocity adds a quarter to the
    /// stock round's, and the ranks after less each: the [`MOST_VELOCITY`] it can take
    /// add five eighths between them.
    pub fn speed(self) -> f32 {
        let rank = f32::from(self.velocity.min(MOST_VELOCITY));
        360. + 360. * rank / (3. + rank)
    }
    /// Game range gains [`REACH_GAIN`] of the fractional speed bonus from velocity
    /// fittings, a sixth with the first rank and two fifths with them all, and
    /// [`CLASS_REACH`] for each hull class her long guns are laid from.
    pub fn reach(self) -> f32 {
        STOCK_REACH
            * (1. + REACH_GAIN * (self.speed() / Self::STOCK.speed() - 1.))
            * (1. + CLASS_REACH * f32::from(self.class_steps))
    }
    /// Bore relative to the six-inch barrel model.
    pub fn scale(self) -> f32 {
        self.calibre_inches() / 6.
    }
    /// How much deck space the game model occupies. Large gunhouses are
    /// compact enough to train on one modular deck section.
    pub fn mount_scale(self) -> f32 {
        let inches = self.calibre_inches();
        (inches.min(6.) + (inches - 6.).max(0.) * 0.25) / 6.
    }
    pub fn diameter_metres(self) -> f32 {
        self.calibre_inches() * 0.0254
    }
    /// Seconds a stock crew takes to load one barrel with this round. A light gun loads
    /// in moments, and the time grows faster than the bore: 3.5 s at four inches, about
    /// 8 s at eight, 22 s at eighteen and 42 s at thirty.
    pub fn load_seconds(self) -> f32 {
        let ((light, quick), (heavy, slow)) = LOADING;
        let steepness = (slow / quick).ln() / (heavy / light).ln();
        quick * (self.calibre_inches() / light).powf(steepness)
    }
    /// The larger projectile displaces more material once a plate opens.
    pub fn breach_force(self) -> u16 {
        2_u16.saturating_add(self.bore)
    }
    /// Inches of sound plate the round goes through striking square at the muzzle. It
    /// starts at its bore, each rank of caps adds a quarter, and a faster round drives in
    /// harder in step with its muzzle speed.
    pub fn penetration(self) -> f32 {
        self.calibre_inches()
            * (1. + CAP_GAIN * f32::from(self.caps))
            * (self.speed() / Self::STOCK.speed())
    }
    /// Inches of sound plate it goes through `flight_seconds` out. It loses way as it
    /// flies, so a faster round, which gets there sooner, keeps more of it.
    pub fn penetration_at(self, flight_seconds: f32) -> f32 {
        self.penetration() * Round::retained(flight_seconds)
    }
    /// The round as it meets plate `flight_seconds` out.
    pub fn round_at(self, flight_seconds: f32) -> Round {
        Round {
            calibre: self.calibre_inches(),
            penetration: self.penetration_at(flight_seconds),
        }
    }
}
