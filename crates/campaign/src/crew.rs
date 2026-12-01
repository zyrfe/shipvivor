//! Breakwater's wardroom as data: the posts officers hold, the skills they bring and each
//! skill's tiers, the officers who can be dealt as leader cards, how a skill ranks up,
//! and the odds of a leader hand. It all comes from `data/crew.toml`, so it can be tuned
//! without a rebuild. The game knows only each [`Skill`]'s id, the numbers its effect
//! reads, and what its experience counts.
use crate::Rarity;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::fmt;

/// The wardroom the game ships with, built into it.
pub const STOCK: &str = include_str!("../../../data/crew.toml");

/// A skill an officer can bring. Its numbers, tiers and card text are data.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize)]
pub enum Skill {
    GunFury,
    SpottingCorrections,
    RatePlot,
    RadarOperator,
    TargetIdentification,
    RangeBoost,
    FallOfShot,
    ForcedDraught,
    SteamHeld,
    SmokeScreen,
    HardOver,
    SecondRepairCrew,
    DrilledParty,
    Shoring,
    Counterflooding,
    BomberStrike,
    ReconFlight,
    FleetGunfire,
    FighterCover,
    // The captain's skills, which work ship-wide. No officer brings them.
    Quartermaster,
    Renown,
    Lucky,
    OldHand,
    Reputation,
    Provisioner,
}

impl Skill {
    pub const ALL: [Self; 25] = [
        Self::GunFury,
        Self::SpottingCorrections,
        Self::RatePlot,
        Self::RadarOperator,
        Self::TargetIdentification,
        Self::RangeBoost,
        Self::FallOfShot,
        Self::ForcedDraught,
        Self::SteamHeld,
        Self::SmokeScreen,
        Self::HardOver,
        Self::SecondRepairCrew,
        Self::DrilledParty,
        Self::Shoring,
        Self::Counterflooding,
        Self::BomberStrike,
        Self::ReconFlight,
        Self::FleetGunfire,
        Self::FighterCover,
        Self::Quartermaster,
        Self::Renown,
        Self::Lucky,
        Self::OldHand,
        Self::Reputation,
        Self::Provisioner,
    ];

    /// The skills only a captain brings: ship-wide, and apart from every officer's post.
    pub const CAPTAIN: [Self; 6] = [
        Self::Quartermaster,
        Self::Renown,
        Self::Lucky,
        Self::OldHand,
        Self::Reputation,
        Self::Provisioner,
    ];

    /// A captain's skill, which no officer brings.
    pub fn captain(self) -> bool {
        Self::CAPTAIN.contains(&self)
    }

    /// Its name in the data file.
    pub fn id(self) -> &'static str {
        match self {
            Self::GunFury => "gun_fury",
            Self::SpottingCorrections => "spotting_corrections",
            Self::RatePlot => "rate_plot",
            Self::RadarOperator => "radar_operator",
            Self::TargetIdentification => "target_identification",
            Self::RangeBoost => "range_boost",
            Self::FallOfShot => "fall_of_shot",
            Self::ForcedDraught => "forced_draught",
            Self::SteamHeld => "steam_held",
            Self::SmokeScreen => "smoke_screen",
            Self::HardOver => "hard_over",
            Self::SecondRepairCrew => "second_repair_crew",
            Self::DrilledParty => "drilled_party",
            Self::Shoring => "shoring",
            Self::Counterflooding => "counterflooding",
            Self::BomberStrike => "bomber_strike",
            Self::ReconFlight => "recon_flight",
            Self::FleetGunfire => "fleet_gunfire",
            Self::FighterCover => "fighter_cover",
            Self::Quartermaster => "quartermaster",
            Self::Renown => "renown",
            Self::Lucky => "lucky",
            Self::OldHand => "old_hand",
            Self::Reputation => "reputation",
            Self::Provisioner => "provisioner",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|skill| skill.id() == id)
    }

    /// The numbers every tier must give: what the skill's effect reads. A `true` or
    /// `false` in the file reads as 1 or 0.
    pub fn numbers(self) -> &'static [&'static str] {
        match self {
            Self::GunFury => &["seconds", "reload", "cooldown"],
            Self::SpottingCorrections => &["per_salvo", "most"],
            Self::RatePlot => &["scatter"],
            Self::RadarOperator => &["range", "lay_guns"],
            Self::TargetIdentification => &["show_aim", "damage"],
            Self::RangeBoost => &["reach"],
            Self::FallOfShot => &["every_shell", "torpedoes"],
            Self::ForcedDraught => &["speed"],
            Self::SteamHeld => &["power"],
            Self::SmokeScreen => &["seconds", "cooldown"],
            Self::HardOver => &["rudder"],
            Self::SecondRepairCrew => &["power"],
            Self::DrilledParty => &["repairs"],
            Self::Shoring => &["restore"],
            Self::Counterflooding => &["drag"],
            Self::BomberStrike => &["bombers", "per_round", "pick_target"],
            Self::ReconFlight => &["hidden_fleet", "spotter"],
            Self::FleetGunfire => &["per_round", "barrels", "bore"],
            Self::FighterCover => &["fighters", "every_raid"],
            Self::Quartermaster => &["points"],
            Self::Renown => &["seconds"],
            Self::Lucky => &["glance"],
            Self::OldHand => &["experience"],
            Self::Reputation => &["lean"],
            Self::Provisioner => &["repair"],
        }
    }

    /// What one unit of the skill's `experience` rate is earned for, or `None` where
    /// nothing it does can be credited to it, so it ranks up from officer points alone.
    pub fn earns(self) -> Option<&'static str> {
        match self {
            Self::GunFury => Some("point of damage dealt while a fury is on"),
            Self::SpottingCorrections => Some("hit from a corrected salvo"),
            Self::RatePlot => Some("hit on a ship making over half her speed"),
            Self::RadarOperator => Some("point of damage to a ship first seen on radar"),
            Self::TargetIdentification => Some("point of damage to the marked threat"),
            Self::RangeBoost => Some("hit beyond the weapon's stock reach"),
            Self::SteamHeld => Some("second steamed on a cooked engine"),
            Self::SmokeScreen => Some("enemy round that misses her through smoke"),
            Self::SecondRepairCrew => Some("hull point the second crew mends"),
            Self::DrilledParty => Some("hull point mended by steady repairs"),
            Self::Shoring => Some("knocked-out part brought back"),
            Self::Counterflooding => Some("tonne of water pumped out"),
            Self::BomberStrike => Some("point of damage the bombers do to port facilities"),
            Self::FleetGunfire => Some("point of damage the salvos do"),
            Self::FighterCover => Some("plane the fighters bring down"),
            // A captain's skills rank up only from career points.
            Self::FallOfShot
            | Self::ForcedDraught
            | Self::HardOver
            | Self::ReconFlight
            | Self::Quartermaster
            | Self::Renown
            | Self::Lucky
            | Self::OldHand
            | Self::Reputation
            | Self::Provisioner => None,
        }
    }
}

/// Everything wrong with a crew file, one problem a line.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Problems(pub Vec<String>);

impl fmt::Display for Problems {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0.join("\n"))
    }
}

impl std::error::Error for Problems {}

/// How skills rank up.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Growth {
    /// Experience to reach each tier past the first.
    pub experience: Vec<u32>,
    /// Officer points each star of a leg pays.
    pub points_per_star: u32,
    /// Experience one officer point buys.
    pub experience_per_point: u32,
}

impl Growth {
    /// The most tiers any skill can have.
    pub fn most_tiers(&self) -> usize {
        self.experience.len() + 1
    }

    /// The tier, from one, that `experience` reaches, before any skill's own cap.
    pub fn tier(&self, experience: u32) -> u8 {
        1 + self
            .experience
            .iter()
            .filter(|&&need| experience >= need)
            .count() as u8
    }

    /// The experience a skill holds on reaching `tier`, so one that starts there has it.
    pub fn floor(&self, tier: u8) -> u32 {
        match tier {
            0 | 1 => 0,
            _ => self.experience[usize::from(tier) - 2],
        }
    }
}

/// The leader hand dealt as a career run ends, won or lost.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Hand {
    /// Stars a win counts for on top of the run's own, toward the band.
    pub win_stars: u32,
    /// Experience a card brings an officer already in the wardroom, to each skill below
    /// its cap.
    pub training: u32,
    /// From the fewest stars up; the first is for 0.
    bands: Vec<Band>,
}

impl Hand {
    /// The band a run of `stars` deals from: the highest it reaches.
    pub fn band(&self, stars: u32, won: bool) -> &Band {
        let counted = stars + if won { self.win_stars } else { 0 };
        self.bands
            .iter()
            .rev()
            .find(|band| counted >= band.stars)
            .unwrap_or(&self.bands[0])
    }

    pub fn bands(&self) -> &[Band] {
        &self.bands
    }
}

/// How a run that earned at least `stars` deals its hand.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Band {
    pub stars: u32,
    pub cards: usize,
    /// Common, uncommon and rare.
    weights: [f32; 3],
}

impl Band {
    /// How often an officer of `rarity` is dealt, against the others.
    pub fn weight(&self, rarity: Rarity) -> f32 {
        match rarity {
            Rarity::Common => self.weights[0],
            Rarity::Uncommon => self.weights[1],
            Rarity::Rare | Rarity::Epic | Rarity::Legendary => self.weights[2],
        }
    }

    /// [`Band::weight`], leaned rarer by a captain's reputation: commons dealt less by
    /// `lean` of their weight and rares more by as much. A lean of 0 changes nothing.
    pub fn weight_leaning(&self, rarity: Rarity, lean: f32) -> f32 {
        let weight = self.weight(rarity);
        match rarity {
            Rarity::Common => weight * (1. - lean).max(0.),
            Rarity::Uncommon => weight,
            Rarity::Rare | Rarity::Epic | Rarity::Legendary => weight * (1. + lean.max(0.)),
        }
    }
}

/// How a career captain earns points across runs, and what each tier of a skill costs.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CareerRules {
    /// Career points each star of a run pays when it ends, won or lost.
    pub points_per_star: u32,
    /// Career points more for a run that sinks the Regent.
    pub points_for_a_win: u32,
    /// Career points to raise a captain's skill to tier II, then tier III.
    pub tier_cost: Vec<u32>,
    /// Officers who sail with the captain each run, at most one a post.
    pub seats: usize,
}

impl CareerRules {
    /// The points to raise a skill to `tier`, or `None` past the last tier priced.
    pub fn cost(&self, tier: u8) -> Option<u32> {
        let at = usize::from(tier).checked_sub(2)?;
        self.tier_cost.get(at).copied()
    }
}

/// A captain who can be picked to start a career.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Captain {
    pub id: String,
    pub name: String,
    pub portrait: Option<String>,
    /// What the fleet calls them, shown under the name.
    pub epithet: String,
    /// A line or two on who they are.
    pub bio: String,
    /// What they are best at, in plain words, for a player choosing between captains.
    pub best_at: String,
    /// The captain's skills and the tier each starts at, in [`Skill::ALL`] order.
    pub skills: Vec<(Skill, u8)>,
}

/// A post one officer holds.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Post {
    pub id: String,
    pub name: String,
    pub colour: [u8; 3],
}

/// One stripe of gold lace on a shoulder board.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Lace {
    /// The broad band a commodore wears.
    Broad,
    /// The ordinary stripe.
    Wide,
    /// The thin stripe set between two wide ones.
    Thin,
}

/// An officer's rank. It follows the skill tiers the officer holds, all skills together,
/// so it climbs as their skills rank up.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Rank {
    pub name: String,
    /// Written before the name: `Lt. Cdr.`.
    pub short: String,
    /// The stripes on the shoulder board, from the outer end in. The post's colour shows
    /// between them.
    pub lace: Vec<Lace>,
    /// Skill tiers held, all skills together, to wear it.
    pub tiers: u32,
}

/// A skill as the data has it.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SkillBook {
    pub skill: Skill,
    pub name: String,
    /// Set off with a key, rather than always working.
    pub key: bool,
    /// Experience for each unit of [`Skill::earns`].
    pub experience: f32,
    pub tiers: Vec<Tier>,
}

impl SkillBook {
    /// The tier, from one, that `experience` reaches, capped at this skill's last.
    pub fn tier_at(&self, growth: &Growth, experience: u32) -> u8 {
        growth.tier(experience).min(self.tiers.len() as u8)
    }

    /// Tier `tier`, counting from one. A tier past the last gives the last.
    pub fn tier(&self, tier: u8) -> &Tier {
        &self.tiers[usize::from(tier.max(1) - 1).min(self.tiers.len() - 1)]
    }

    /// One of the skill's [`Skill::numbers`] at `tier`.
    ///
    /// # Panics
    /// If `name` is not one of them: that is a mistake in the game, not the data.
    pub fn number(&self, tier: u8, name: &str) -> f32 {
        let at = self
            .skill
            .numbers()
            .iter()
            .position(|&n| n == name)
            .unwrap_or_else(|| panic!("{} has no number `{name}`", self.skill.id()));
        self.tier(tier).values[at]
    }

    /// Whether one of its numbers is set at `tier`: true, or anything but zero.
    pub fn flag(&self, tier: u8, name: &str) -> bool {
        self.number(tier, name) != 0.
    }
}

/// One tier of a skill.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Tier {
    /// The card's line for this tier, numbers filled in.
    pub text: String,
    /// In the order of [`Skill::numbers`].
    values: Vec<f32>,
}

/// An officer who can be dealt as a leader card.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Officer {
    pub id: String,
    pub name: String,
    /// Into [`Wardroom::posts`].
    pub post: usize,
    pub rarity: Rarity,
    pub portrait: Option<String>,
    /// The skills the officer brings and the tier each starts at, in [`Skill::ALL`] order.
    pub skills: Vec<(Skill, u8)>,
    /// The highest tier each skill can reach for this officer, in the order of `skills`.
    pub caps: Vec<u8>,
}

impl Officer {
    /// The skill tiers the officer joins with, all skills together.
    pub fn tiers(&self) -> u32 {
        self.skills.iter().map(|&(_, tier)| u32::from(tier)).sum()
    }

    /// The highest tier `skill` can reach for this officer, or 0 if they don't bring it.
    pub fn cap(&self, skill: Skill) -> u8 {
        self.skills
            .iter()
            .position(|&(s, _)| s == skill)
            .map_or(0, |at| self.caps[at])
    }

    /// The most skill tiers the officer can ever hold, all skills together.
    pub fn most_tiers(&self) -> u32 {
        self.caps.iter().map(|&cap| u32::from(cap)).sum()
    }
}

/// The whole crew file, read and checked.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Wardroom {
    pub growth: Growth,
    pub hand: Hand,
    pub posts: Vec<Post>,
    /// Ranks from the lowest up.
    pub ladder: Vec<Rank>,
    /// One for every skill, in [`Skill::ALL`] order.
    skills: Vec<SkillBook>,
    pub officers: Vec<Officer>,
    pub career: CareerRules,
    pub captains: Vec<Captain>,
}

impl Wardroom {
    /// The wardroom the game ships with.
    ///
    /// # Panics
    /// If the built-in file has a problem, which its test rules out.
    pub fn stock() -> Self {
        Self::parse(STOCK).unwrap_or_else(|problems| panic!("data/crew.toml:\n{problems}"))
    }

    pub fn skill(&self, skill: Skill) -> &SkillBook {
        &self.skills[Skill::ALL.iter().position(|&s| s == skill).unwrap_or(0)]
    }

    pub fn skills(&self) -> &[SkillBook] {
        &self.skills
    }

    pub fn officer(&self, id: &str) -> Option<&Officer> {
        self.officers.iter().find(|officer| officer.id == id)
    }

    pub fn post(&self, officer: &Officer) -> &Post {
        &self.posts[officer.post]
    }

    pub fn captain(&self, id: &str) -> Option<&Captain> {
        self.captains.iter().find(|captain| captain.id == id)
    }

    /// The rank of an officer holding `tiers` skill tiers, all skills together: the
    /// highest they have the tiers for, or the lowest.
    pub fn rank(&self, tiers: u32) -> &Rank {
        self.ladder
            .iter()
            .rev()
            .find(|rank| tiers >= rank.tiers)
            .unwrap_or(&self.ladder[0])
    }

    /// Reads a crew file, and checks everything the game would trip on.
    ///
    /// # Errors
    /// Every problem found, each naming where it is.
    pub fn parse(text: &str) -> Result<Self, Problems> {
        let raw: RawWardroom =
            toml::from_str(text).map_err(|err| Problems(vec![err.to_string()]))?;
        let mut problems = Vec::new();
        let growth = growth(raw.growth, &mut problems);
        let hand = hand(raw.hand, &mut problems);
        let posts = posts(raw.post, &mut problems);
        let ladder = ladder(raw.rank, &mut problems);
        let skills = skills(raw.skill, &growth, &mut problems);
        let officers = officers(raw.officer, &posts, &ladder, &skills, &mut problems);
        let career = career(raw.career, &skills, &mut problems);
        let captains = captains(raw.captain, &ladder, &skills, &mut problems);
        if problems.is_empty() {
            Ok(Self {
                growth,
                hand,
                posts,
                ladder,
                skills,
                officers,
                career,
                captains,
            })
        } else {
            Err(Problems(problems))
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawWardroom {
    growth: RawGrowth,
    hand: RawHand,
    #[serde(default)]
    post: Vec<RawPost>,
    #[serde(default)]
    rank: Vec<RawRank>,
    #[serde(default)]
    skill: Vec<RawSkill>,
    #[serde(default)]
    officer: Vec<RawOfficer>,
    career: RawCareer,
    #[serde(default)]
    captain: Vec<RawCaptain>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawCareer {
    points_per_star: u32,
    points_for_a_win: u32,
    tier_cost: Vec<u32>,
    seats: usize,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawCaptain {
    id: String,
    name: String,
    portrait: Option<String>,
    #[serde(default)]
    epithet: String,
    #[serde(default)]
    bio: String,
    #[serde(default)]
    best_at: String,
    skills: BTreeMap<String, u8>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawGrowth {
    experience: Vec<u32>,
    points_per_star: u32,
    experience_per_point: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawHand {
    win_stars: u32,
    training: u32,
    #[serde(default)]
    band: Vec<RawBand>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawBand {
    stars: u32,
    cards: usize,
    weight: BTreeMap<String, f32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawPost {
    id: String,
    name: String,
    colour: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRank {
    name: String,
    short: String,
    lace: String,
    tiers: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSkill {
    id: String,
    name: String,
    #[serde(default)]
    key: bool,
    card: Option<String>,
    #[serde(default)]
    experience: f32,
    tiers: Vec<toml::Table>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawOfficer {
    id: String,
    name: String,
    post: String,
    rarity: String,
    portrait: Option<String>,
    skills: BTreeMap<String, RawStart>,
}

/// An officer's skill as the file gives it: a starting tier, or "tier/cap".
#[derive(Deserialize)]
#[serde(untagged)]
enum RawStart {
    Tier(u8),
    Capped(String),
}

const RARITIES: [(&str, Rarity); 3] = [
    ("common", Rarity::Common),
    ("uncommon", Rarity::Uncommon),
    ("rare", Rarity::Rare),
];

fn rarity(name: &str) -> Option<Rarity> {
    RARITIES
        .iter()
        .find(|(n, _)| *n == name)
        .map(|&(_, rarity)| rarity)
}

fn growth(raw: RawGrowth, problems: &mut Vec<String>) -> Growth {
    if raw.experience.windows(2).any(|pair| pair[1] <= pair[0]) {
        problems.push(format!(
            "growth.experience: each tier must need more than the one before, not {:?}",
            raw.experience
        ));
    }
    if raw.experience.first() == Some(&0) {
        problems.push("growth.experience: tier II must need more than 0".into());
    }
    if raw.experience_per_point == 0 {
        problems.push("growth.experience_per_point: must be more than 0".into());
    }
    Growth {
        experience: raw.experience,
        points_per_star: raw.points_per_star,
        experience_per_point: raw.experience_per_point,
    }
}

fn hand(raw: RawHand, problems: &mut Vec<String>) -> Hand {
    if raw.band.first().is_none_or(|band| band.stars != 0) {
        problems.push("hand.band: the first band must be for stars = 0".into());
    }
    let mut bands: Vec<Band> = Vec::new();
    for band in raw.band {
        let at = format!("hand.band for {} stars", band.stars);
        if let Some(below) = bands.last()
            && band.stars <= below.stars
        {
            problems.push(format!(
                "{at}: must be for more stars than the band before it ({})",
                below.stars
            ));
        }
        if band.cards == 0 {
            problems.push(format!("{at}: a hand needs at least 1 card"));
        }
        let mut weights = [0.; 3];
        let mut given = [false; 3];
        for (name, weight) in band.weight {
            let Some(place) = RARITIES.iter().position(|(n, _)| *n == name) else {
                problems.push(format!(
                    "{at}: weight.{name}: no such rarity (common, uncommon or rare)"
                ));
                continue;
            };
            if weight < 0. {
                problems.push(format!("{at}: weight.{name} can't be negative"));
            }
            weights[place] = weight.max(0.);
            given[place] = true;
        }
        for (place, (name, _)) in RARITIES.iter().enumerate() {
            if !given[place] {
                problems.push(format!("{at}: weight.{name} missing"));
            }
        }
        if given.iter().all(|&g| g) && weights.iter().sum::<f32>() <= 0. {
            problems.push(format!("{at}: some rarity needs a weight above 0"));
        }
        bands.push(Band {
            stars: band.stars,
            cards: band.cards,
            weights,
        });
    }
    if bands.is_empty() {
        bands.push(Band {
            stars: 0,
            cards: 1,
            weights: [1., 0., 0.],
        });
    }
    Hand {
        win_stars: raw.win_stars,
        training: raw.training,
        bands,
    }
}

fn colour(text: &str) -> Option<[u8; 3]> {
    let hex = text.strip_prefix('#')?;
    if hex.len() != 6 || !hex.is_ascii() {
        return None;
    }
    let byte = |at: usize| u8::from_str_radix(&hex[at..at + 2], 16).ok();
    Some([byte(0)?, byte(2)?, byte(4)?])
}

fn posts(raw: Vec<RawPost>, problems: &mut Vec<String>) -> Vec<Post> {
    let mut posts: Vec<Post> = Vec::new();
    for post in raw {
        if posts.iter().any(|p| p.id == post.id) {
            problems.push(format!("post {}: listed twice", post.id));
            continue;
        }
        let colour = colour(&post.colour).unwrap_or_else(|| {
            problems.push(format!(
                "post {}: colour {:?} is not like \"#f06858\"",
                post.id, post.colour
            ));
            [255; 3]
        });
        posts.push(Post {
            id: post.id,
            name: post.name,
            colour,
        });
    }
    posts
}

fn skills(raw: Vec<RawSkill>, growth: &Growth, problems: &mut Vec<String>) -> Vec<SkillBook> {
    let mut found: Vec<SkillBook> = Vec::new();
    for book in raw {
        let Some(skill) = Skill::from_id(&book.id) else {
            problems.push(format!(
                "skill {}: the game has no such skill (it knows {})",
                book.id,
                Skill::ALL.map(Skill::id).join(", ")
            ));
            continue;
        };
        if found.iter().any(|b| b.skill == skill) {
            problems.push(format!("skill {}: listed twice", book.id));
            continue;
        }
        let at = format!("skill {}", book.id);
        if book.experience < 0. {
            problems.push(format!("{at}: experience can't be negative"));
        }
        if skill.earns().is_none() && book.experience != 0. {
            problems.push(format!(
                "{at}: nothing it does is counted, so experience must be 0"
            ));
        }
        if book.tiers.is_empty() || book.tiers.len() > growth.most_tiers() {
            problems.push(format!(
                "{at}: give 1 to {} tiers (growth.experience allows that many), not {}",
                growth.most_tiers(),
                book.tiers.len()
            ));
        }
        let tiers = book
            .tiers
            .into_iter()
            .enumerate()
            .map(|(i, table)| tier(skill, &at, i + 1, table, book.card.as_deref(), problems))
            .collect();
        found.push(SkillBook {
            skill,
            name: book.name,
            key: book.key,
            experience: book.experience,
            tiers,
        });
    }
    let mut skills = Vec::new();
    for skill in Skill::ALL {
        match found.iter().position(|b| b.skill == skill) {
            Some(at) => skills.push(found.swap_remove(at)),
            None => problems.push(format!("skill {}: missing", skill.id())),
        }
    }
    skills
}

fn tier(
    skill: Skill,
    at: &str,
    number: usize,
    mut table: toml::Table,
    card: Option<&str>,
    problems: &mut Vec<String>,
) -> Tier {
    let at = format!("{at}, tier {number}");
    let own_text = match table.remove("text") {
        Some(toml::Value::String(text)) => Some(text),
        Some(other) => {
            problems.push(format!("{at}: text must be a string, not {other}"));
            None
        }
        None => None,
    };
    let mut values = Vec::new();
    for &name in skill.numbers() {
        let value = match table.remove(name) {
            Some(toml::Value::Integer(n)) => n as f32,
            Some(toml::Value::Float(n)) => n as f32,
            Some(toml::Value::Boolean(b)) => f32::from(u8::from(b)),
            Some(other) => {
                problems.push(format!(
                    "{at}: {name} must be a number or true/false, not {other}"
                ));
                0.
            }
            None => {
                problems.push(format!("{at}: missing {name}"));
                0.
            }
        };
        values.push(value);
    }
    for name in table.keys() {
        problems.push(format!(
            "{at}: no number called {name} ({} takes {}, and text)",
            skill.id(),
            skill.numbers().join(", ")
        ));
    }
    let text = match (own_text, card) {
        (Some(text), _) => text,
        (None, Some(card)) => fill(card, skill, &values).unwrap_or_else(|problem| {
            problems.push(format!("{at}: card {problem}"));
            card.to_string()
        }),
        (None, None) => {
            problems.push(format!("{at}: needs a text, as the skill has no card line"));
            String::new()
        }
    };
    Tier { text, values }
}

/// A card line with each `{name}` replaced by that number, and each `{name%}` by it as a
/// percentage.
fn fill(card: &str, skill: Skill, values: &[f32]) -> Result<String, String> {
    let mut out = String::new();
    let mut rest = card;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let close = rest[open..]
            .find('}')
            .ok_or_else(|| format!("has an unclosed {{ in {card:?}"))?;
        let field = &rest[open + 1..open + close];
        let (name, percent) = match field.strip_suffix('%') {
            Some(name) => (name, true),
            None => (field, false),
        };
        let at = skill
            .numbers()
            .iter()
            .position(|&n| n == name)
            .ok_or_else(|| format!("names {{{field}}}, which isn't one of the skill's numbers"))?;
        let value = values[at];
        out.push_str(&if percent {
            format!("{}%", plain(value * 100.))
        } else {
            plain(value)
        });
        rest = &rest[open + close + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

/// A number as a card writes it: whole numbers bare, others to at most two places.
fn plain(value: f32) -> String {
    let rounded = (value * 100.).round() / 100.;
    if rounded.fract() == 0. {
        format!("{rounded:.0}")
    } else {
        format!("{rounded:.2}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_string()
    }
}

fn ladder(raw: Vec<RawRank>, problems: &mut Vec<String>) -> Vec<Rank> {
    if raw.is_empty() {
        problems.push("rank: give at least one rank".into());
    }
    let mut ladder: Vec<Rank> = Vec::new();
    for rank in raw {
        let at = format!("rank {}", rank.name);
        if let Some(below) = ladder.last()
            && rank.tiers <= below.tiers
        {
            problems.push(format!(
                "{at}: needs {} tiers, but it must need more than {} below it ({})",
                rank.tiers, below.name, below.tiers
            ));
        }
        if rank.short.trim().is_empty() {
            problems.push(format!("{at}: short can't be blank"));
        }
        let lace: Option<Vec<Lace>> = rank
            .lace
            .chars()
            .map(|c| match c {
                'b' => Some(Lace::Broad),
                'w' => Some(Lace::Wide),
                'n' => Some(Lace::Thin),
                _ => None,
            })
            .collect();
        let lace = match lace {
            Some(lace) if (1..=6).contains(&lace.len()) => lace,
            _ => {
                problems.push(format!(
                    "{at}: lace \"{}\" should be 1 to 6 of b (broad), w (wide), n (thin)",
                    rank.lace
                ));
                vec![Lace::Wide]
            }
        };
        ladder.push(Rank {
            name: rank.name,
            short: rank.short,
            lace,
            tiers: rank.tiers,
        });
    }
    ladder
}

fn officers(
    raw: Vec<RawOfficer>,
    posts: &[Post],
    ladder: &[Rank],
    skills: &[SkillBook],
    problems: &mut Vec<String>,
) -> Vec<Officer> {
    let mut officers: Vec<Officer> = Vec::new();
    for officer in raw {
        let at = format!("officer {}", officer.id);
        if officers.iter().any(|o| o.id == officer.id) {
            problems.push(format!("{at}: listed twice"));
            continue;
        }
        if let Some(rank) = ladder
            .iter()
            .find(|rank| officer.name.starts_with(&format!("{} ", rank.short)))
        {
            problems.push(format!(
                "{at}: leave {} off the name; the card puts the officer's rank there",
                rank.short
            ));
        }
        let post = posts.iter().position(|p| p.id == officer.post);
        if post.is_none() {
            problems.push(format!("{at}: no post called {}", officer.post));
        }
        let rarity = rarity(&officer.rarity);
        if rarity.is_none() {
            problems.push(format!(
                "{at}: rarity {} is not common, uncommon or rare",
                officer.rarity
            ));
        }
        if officer.skills.is_empty() {
            problems.push(format!("{at}: brings no skills"));
        }
        let mut brings = Vec::new();
        for (id, given) in &officer.skills {
            let Some(skill) = Skill::from_id(id) else {
                problems.push(format!("{at}: no skill called {id}"));
                continue;
            };
            if skill.captain() {
                problems.push(format!("{at}: {id} is a captain's skill"));
            }
            let tiers = skills
                .iter()
                .find(|b| b.skill == skill)
                .map_or(0, |b| b.tiers.len()) as u8;
            let (start, cap) = match given {
                RawStart::Tier(start) => (*start, tiers),
                RawStart::Capped(text) => match text
                    .split_once('/')
                    .and_then(|(a, b)| Some((a.trim().parse().ok()?, b.trim().parse().ok()?)))
                {
                    Some(pair) => pair,
                    None => {
                        problems.push(format!(
                            "{at}: {id} = {text:?} should be a tier, or \"tier/cap\" like \"1/4\""
                        ));
                        (1, tiers)
                    }
                },
            };
            if start == 0 || start > tiers {
                problems.push(format!(
                    "{at}: {id} starts at tier {start}, but it has tiers 1 to {tiers}"
                ));
            } else if cap < start || cap > tiers {
                problems.push(format!(
                    "{at}: {id} is capped at tier {cap}, but the cap must be from its start \
                     ({start}) to its last tier ({tiers})"
                ));
            }
            brings.push((skill, start, cap.clamp(start, tiers.max(start))));
        }
        brings.sort();
        officers.push(Officer {
            id: officer.id,
            name: officer.name,
            post: post.unwrap_or(0),
            rarity: rarity.unwrap_or(Rarity::Common),
            portrait: officer.portrait,
            skills: brings.iter().map(|&(skill, start, _)| (skill, start)).collect(),
            caps: brings.iter().map(|&(_, _, cap)| cap).collect(),
        });
    }
    officers
}

fn career(raw: RawCareer, skills: &[SkillBook], problems: &mut Vec<String>) -> CareerRules {
    let priced = skills
        .iter()
        .filter(|book| book.skill.captain())
        .map(|book| book.tiers.len())
        .max()
        .unwrap_or(1)
        - 1;
    if raw.tier_cost.len() < priced {
        problems.push(format!(
            "career.tier_cost: give {priced} costs, one for each tier past the first of the \
             captain's skills, not {}",
            raw.tier_cost.len()
        ));
    }
    if raw.tier_cost.contains(&0) {
        problems.push("career.tier_cost: a tier must cost more than 0".into());
    }
    if raw.seats == 0 {
        problems.push("career.seats: at least one officer must be able to sail".into());
    }
    CareerRules {
        points_per_star: raw.points_per_star,
        points_for_a_win: raw.points_for_a_win,
        tier_cost: raw.tier_cost,
        seats: raw.seats,
    }
}

fn captains(
    raw: Vec<RawCaptain>,
    ladder: &[Rank],
    skills: &[SkillBook],
    problems: &mut Vec<String>,
) -> Vec<Captain> {
    if raw.is_empty() {
        problems.push("captain: give at least one captain".into());
    }
    let mut captains: Vec<Captain> = Vec::new();
    for captain in raw {
        let at = format!("captain {}", captain.id);
        if captains.iter().any(|c| c.id == captain.id) {
            problems.push(format!("{at}: listed twice"));
            continue;
        }
        if let Some(rank) = ladder
            .iter()
            .find(|rank| captain.name.starts_with(&format!("{} ", rank.short)))
        {
            problems.push(format!(
                "{at}: leave {} off the name; the card puts the rank there",
                rank.short
            ));
        }
        if !(1..=3).contains(&captain.skills.len()) {
            problems.push(format!(
                "{at}: brings {} skills; a captain brings 1 to 3",
                captain.skills.len()
            ));
        }
        let mut brings = Vec::new();
        for (id, start) in &captain.skills {
            let Some(skill) = Skill::from_id(id) else {
                problems.push(format!("{at}: no skill called {id}"));
                continue;
            };
            if !skill.captain() {
                problems.push(format!(
                    "{at}: {id} is an officer's skill; a captain brings {}",
                    Skill::CAPTAIN.map(Skill::id).join(", ")
                ));
            }
            let tiers = skills
                .iter()
                .find(|b| b.skill == skill)
                .map_or(0, |b| b.tiers.len());
            if *start == 0 || usize::from(*start) > tiers {
                problems.push(format!(
                    "{at}: {id} starts at tier {start}, but it has tiers 1 to {tiers}"
                ));
            }
            brings.push((skill, *start));
        }
        brings.sort();
        captains.push(Captain {
            id: captain.id,
            name: captain.name,
            portrait: captain.portrait,
            epithet: captain.epithet,
            bio: captain.bio,
            best_at: captain.best_at,
            skills: brings,
        });
    }
    captains
}

#[cfg(test)]
mod tests {
    use super::*;

    fn problems(text: &str) -> Vec<String> {
        Wardroom::parse(text).expect_err("should be refused").0
    }

    /// The stock file with `from` replaced by `to`, which must be there.
    fn stock_with(from: &str, to: &str) -> String {
        assert!(STOCK.contains(from), "the stock file has no {from:?}");
        STOCK.replacen(from, to, 1)
    }

    #[test]
    fn the_shipped_wardroom_is_sound() {
        let wardroom = Wardroom::parse(STOCK).unwrap_or_else(|p| panic!("{p}"));
        assert_eq!(wardroom.posts.len(), 5);
        assert_eq!(wardroom.officers.len(), 15);
        for skill in Skill::ALL {
            assert_eq!(wardroom.skill(skill).skill, skill);
        }
        // Every post has an officer of each rarity.
        for (at, post) in wardroom.posts.iter().enumerate() {
            for (_, rarity) in RARITIES {
                assert!(
                    wardroom
                        .officers
                        .iter()
                        .any(|o| o.post == at && o.rarity == rarity),
                    "{} has no {rarity:?} officer",
                    post.id
                );
            }
        }
    }

    #[test]
    fn rank_follows_the_tiers_held() {
        let wardroom = Wardroom::stock();
        let rank = |tiers| wardroom.rank(tiers).short.as_str();
        assert_eq!(rank(0), "Sub-Lt.");
        assert_eq!(rank(2), "Sub-Lt.");
        assert_eq!(rank(3), "Lt.");
        assert_eq!(rank(4), "Lt.");
        assert_eq!(rank(5), "Lt. Cdr.");
        assert_eq!(rank(8), "Cdr.");
        assert_eq!(rank(11), "Capt.");
        assert_eq!(wardroom.rank(5).lace, [Lace::Wide, Lace::Thin, Lace::Wide]);
        // Commons join as sub-lieutenants and the rest as lieutenants; each has
        // promotions ahead of them.
        for officer in &wardroom.officers {
            let joins = wardroom.rank(officer.tiers());
            let expected = if officer.rarity == Rarity::Common {
                "Sub-Lt."
            } else {
                "Lt."
            };
            assert_eq!(joins.short, expected, "{}", officer.id);
            assert_ne!(wardroom.rank(officer.most_tiers()), joins, "{}", officer.id);
        }
    }

    #[test]
    fn a_bad_ladder_or_a_rank_in_a_name_is_refused() {
        let text = stock_with("lace = \"wnw\"\ntiers = 5", "lace = \"wxw\"\ntiers = 2").replacen(
            "name = \"Augustin Brask\"",
            "name = \"Lt. Augustin Brask\"",
            1,
        );
        assert_eq!(
            problems(&text),
            vec![
                "rank Lieutenant Commander: needs 2 tiers, but it must need more than \
                 Lieutenant below it (3)",
                "rank Lieutenant Commander: lace \"wxw\" should be 1 to 6 of b (broad), \
                 w (wide), n (thin)",
                "officer brask: leave Lt. off the name; the card puts the officer's rank there",
            ]
        );
    }

    #[test]
    fn numbers_and_card_lines_come_from_the_tiers() {
        let wardroom = Wardroom::stock();
        let fury = wardroom.skill(Skill::GunFury);
        assert!(fury.key);
        assert_eq!(fury.number(1, "seconds"), 10.);
        assert_eq!(fury.number(1, "reload"), 0.5);
        assert_eq!(fury.number(3, "cooldown"), 40.);
        assert_eq!(fury.tier(1).text, "10 s at 50% reload time, 60 s cooldown");
        let range = wardroom.skill(Skill::RangeBoost);
        assert_eq!(range.tier(3).text, "All weapons +40% reach");
        // A tier past the last reads as the last.
        assert_eq!(range.number(9, "reach"), range.number(6, "reach"));
        let radar = wardroom.skill(Skill::RadarOperator);
        assert!(!radar.flag(2, "lay_guns"));
        assert!(radar.flag(3, "lay_guns"));
        assert_eq!(
            radar.tier(1).text,
            "Contacts beyond line of sight, out to 1500 m"
        );
    }

    #[test]
    fn experience_ranks_a_skill_up_to_its_last_tier() {
        let wardroom = Wardroom::stock();
        let growth = &wardroom.growth;
        assert_eq!(growth.tier(0), 1);
        assert_eq!(growth.tier(99), 1);
        assert_eq!(growth.tier(100), 2);
        assert_eq!(growth.tier(10_000), 6);
        assert_eq!(growth.floor(2), 100);
        let fury = wardroom.skill(Skill::GunFury);
        assert_eq!(fury.tier_at(growth, 10_000), 6);
        // A skill with fewer tiers stops at its own last.
        assert_eq!(wardroom.skill(Skill::FallOfShot).tier_at(growth, 10_000), 3);
        let brask = wardroom.officer("brask").unwrap();
        assert_eq!(wardroom.post(brask).name, "Gunnery");
        assert_eq!(brask.rarity, Rarity::Uncommon);
        assert!(brask.skills.contains(&(Skill::GunFury, 2)));
        assert_eq!(brask.cap(Skill::GunFury), 6);
        assert_eq!(brask.cap(Skill::SpottingCorrections), 3);
        assert_eq!(brask.cap(Skill::RangeBoost), 0);
    }

    #[test]
    fn the_hand_leans_rarer_with_stars() {
        let hand = Wardroom::stock().hand;
        // A bad beat still deals, but only a little, and only commons.
        let poor = hand.band(0, false);
        assert_eq!(poor.cards, 2);
        assert_eq!(poor.weight(Rarity::Rare), 0.);
        assert_eq!(poor.weight(Rarity::Uncommon), 0.);
        assert_eq!(hand.band(3, false), poor);
        assert_eq!(hand.band(4, false).cards, 3);
        assert!(hand.band(15, false).weight(Rarity::Rare) > hand.band(4, false).weight(Rarity::Rare));
        // A win counts for more stars.
        assert_eq!(hand.band(11, true), hand.band(15, false));
        assert_eq!(hand.band(500, false), hand.bands().last().unwrap());
        let band = hand.band(9, false);
        assert!(band.weight_leaning(Rarity::Rare, 0.3) > band.weight(Rarity::Rare));
        assert!(band.weight_leaning(Rarity::Common, 0.3) < band.weight(Rarity::Common));
    }

    #[test]
    fn an_officer_caps_each_skill_and_rarity_sets_how_far_they_rise() {
        let wardroom = Wardroom::stock();
        for officer in &wardroom.officers {
            let (count, first, most) = match officer.rarity {
                Rarity::Common => (2, 1, 7),
                Rarity::Uncommon => (2, 2, 9),
                _ => (3, 1, 13),
            };
            assert_eq!(officer.skills.len(), count, "{}", officer.id);
            assert_eq!(
                officer.skills.iter().map(|&(_, t)| t).max(),
                Some(first),
                "{}",
                officer.id
            );
            assert_eq!(officer.most_tiers(), most, "{}", officer.id);
        }
        let capped = |from: &str, to: &str| problems(&stock_with(from, to));
        assert_eq!(
            capped("gun_fury = \"2/6\"", "gun_fury = \"2/7\""),
            vec![
                "officer brask: gun_fury is capped at tier 7, but the cap must be from its \
                 start (2) to its last tier (6)"
            ]
        );
        assert_eq!(
            capped("gun_fury = \"2/6\"", "gun_fury = \"3/2\""),
            vec![
                "officer brask: gun_fury is capped at tier 2, but the cap must be from its \
                 start (3) to its last tier (6)"
            ]
        );
        assert_eq!(
            capped("gun_fury = \"2/6\"", "gun_fury = \"two\""),
            vec!["officer brask: gun_fury = \"two\" should be a tier, or \"tier/cap\" like \"1/4\""]
        );
        // A bare tier caps at the skill's last.
        let text = stock_with("gun_fury = \"2/6\"", "gun_fury = 2");
        let brask = Wardroom::parse(&text).unwrap().officer("brask").unwrap().clone();
        assert_eq!(brask.cap(Skill::GunFury), 6);
    }

    #[test]
    fn a_misspelt_number_is_named_with_what_the_skill_takes() {
        let found = problems(&stock_with(
            "{ seconds = 10, reload = 0.5, cooldown = 60 }",
            "{ secnds = 10, reload = 0.5, cooldown = 60 }",
        ));
        assert!(found.contains(&"skill gun_fury, tier 1: missing seconds".to_string()));
        assert!(found.iter().any(|p| {
            p.starts_with("skill gun_fury, tier 1: no number called secnds")
                && p.contains("seconds, reload, cooldown")
        }));
    }

    #[test]
    fn a_bad_file_lists_every_problem_at_once() {
        let text = stock_with("rarity = \"rare\"", "rarity = \"legendary\"")
            .replacen("post = \"signals\"", "post = \"sonar\"", 1)
            .replacen(
                "experience = [100, 250, 450, 700, 1000]",
                "experience = [250, 100, 450, 700, 1000]",
                1,
            );
        let found = problems(&text);
        assert_eq!(found.len(), 3, "{found:#?}");
        assert!(found[0].starts_with("growth.experience"));
        assert!(
            found
                .iter()
                .any(|p| p.contains("officer sollum: rarity legendary"))
        );
        assert!(
            found
                .iter()
                .any(|p| p.contains("officer callender: no post called sonar"))
        );
    }

    #[test]
    fn unknown_fields_and_broken_toml_say_where() {
        let unknown = problems(&stock_with("points_per_star = 1", "points_per_starr = 1"));
        assert!(unknown[0].contains("points_per_starr"), "{unknown:?}");
        assert!(unknown[0].contains("line"), "{unknown:?}");
        let broken = problems("[growth\nexperience = [100]");
        assert!(broken[0].contains("line 1"), "{broken:?}");
    }

    #[test]
    fn skills_must_all_be_there_and_known() {
        let renamed = problems(&stock_with("id = \"hard_over\"", "id = \"hard_overr\""));
        assert!(
            renamed
                .iter()
                .any(|p| p.starts_with("skill hard_overr: the game has no such skill"))
        );
        assert!(renamed.contains(&"skill hard_over: missing".to_string()));
    }

    #[test]
    fn a_tier_beyond_the_ranks_or_the_skill_is_refused() {
        let found = problems(&stock_with(
            "skills = { target_identification = \"2/6\", fall_of_shot = \"1/3\" }",
            "skills = { target_identification = \"2/6\", fall_of_shot = 4 }",
        ));
        assert_eq!(
            found,
            vec!["officer haddad: fall_of_shot starts at tier 4, but it has tiers 1 to 3"]
        );
        let seven = problems(&stock_with(
            "    { scatter = 0.45 },\n]",
            "    { scatter = 0.45 },\n    { scatter = 0.50 },\n]",
        ));
        assert_eq!(
            seven,
            vec!["skill rate_plot: give 1 to 6 tiers (growth.experience allows that many), not 7"]
        );
    }

    #[test]
    fn card_lines_fill_numbers_and_percentages() {
        let fill = |card| fill(card, Skill::GunFury, &[12., 0.35, 7.5]);
        assert_eq!(
            fill("{seconds} s, {reload%}, {cooldown}").unwrap(),
            "12 s, 35%, 7.5"
        );
        assert!(fill("{speed}").unwrap_err().contains("{speed}"));
        assert!(fill("{seconds").is_err());
        assert_eq!(plain(0.125), "0.13");
        assert_eq!(plain(2500.), "2500");
    }

    #[test]
    fn counted_experience_only_where_something_is_counted() {
        let found = problems(&stock_with(
            "name = \"Hard Over\"\ncard = \"Rudder +{rudder%}\"\nexperience = 0.0",
            "name = \"Hard Over\"\ncard = \"Rudder +{rudder%}\"\nexperience = 1.0",
        ));
        assert_eq!(
            found,
            vec!["skill hard_over: nothing it does is counted, so experience must be 0"]
        );
    }
}
