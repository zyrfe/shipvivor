//! Careers: each captain carried from run to run with the tiers their skills have
//! reached, and the points runs have paid to raise them. Every captain who has sailed
//! keeps their own career in the [`Roster`]; taking another captain to sea loses
//! nothing. The captain's skills work
//! ship-wide on every run they command, through the [`CaptainPerks`] the run carries.
//!
//! A career also keeps the captain's wardroom: every officer a leader hand has brought
//! aboard, with the experience each of their skills holds, and which of them holds each
//! post. A hand is dealt as each run ends, won or lost, and waits until one is taken.
use crate::crew::{Captain, CareerRules, Officer, Skill, Wardroom};
use crate::{Phase, Run, StartingHull};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What a captain's skills do on a run, read from the crew data when the run starts.
/// All zero for a run with no captain.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CaptainPerks {
    /// Yard points more every patrol.
    pub yard_points: u16,
    /// Seconds more on every patrol's clock.
    pub clock_seconds: f32,
    /// Chance a hit on her glances off and does nothing.
    pub glance: f32,
    /// Share more experience for everything that pays it.
    pub experience: f32,
    /// How far leader hands lean rarer: see [`crate::crew::Hand::weight_leaning`].
    pub hand_lean: f32,
    /// Share more repair from salvaged stores.
    pub stores_repair: f32,
}

impl CaptainPerks {
    /// The perks of a captain holding `skills`, each at its tier, as `wardroom` has them.
    pub fn of(wardroom: &Wardroom, skills: &[(Skill, u8)]) -> Self {
        let mut perks = Self::default();
        for &(skill, tier) in skills {
            let book = wardroom.skill(skill);
            let n = |name| book.number(tier, name);
            match skill {
                Skill::Quartermaster => perks.yard_points += n("points").max(0.).round() as u16,
                Skill::Renown => perks.clock_seconds += n("seconds"),
                Skill::Lucky => perks.glance += n("glance"),
                Skill::OldHand => perks.experience += n("experience"),
                Skill::Reputation => perks.hand_lean += n("lean"),
                Skill::Provisioner => perks.stores_repair += n("repair"),
                _ => {}
            }
        }
        perks.glance = perks.glance.clamp(0., 1.);
        perks
    }
}

/// The captain in command of a run.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CaptainAboard {
    /// The captain's id in the crew data.
    pub id: String,
    pub name: String,
    pub skills: Vec<(Skill, u8)>,
    pub perks: CaptainPerks,
}

/// How a career run begins: in which hull, under which captain.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CareerStart {
    pub hull: StartingHull,
    pub captain: CaptainAboard,
}

impl CareerStart {
    /// `run` as this start sets her out.
    #[must_use]
    pub fn board(self, run: Run) -> Run {
        let mut run = run.with_hull(self.hull);
        run.captain = Some(self.captain);
        run
    }
}

/// One captain's career, kept between runs.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Career {
    /// The captain's id in the crew data.
    pub captain: String,
    pub name: String,
    /// The captain's skills at the tiers they have reached, in [`Skill::ALL`] order.
    pub skills: Vec<(Skill, u8)>,
    /// Career points earned and not yet spent.
    pub points: u32,
    /// Runs commanded, won or lost.
    pub runs: u32,
    /// Runs that sank the Iron Regent.
    pub wins: u32,
    /// Stars earned over every run.
    pub stars: u32,
    /// What the last run commanded has paid so far, so a run rewound and ended again
    /// pays only what it adds.
    pub last_run: Option<Paid>,
    /// Every officer leader hands have brought aboard, appointed or ashore.
    pub officers: Vec<Recruit>,
    /// The last leader hand dealt, taken or still waiting.
    pub hand: Option<Dealt>,
}

/// An officer a leader hand brought into a captain's wardroom, kept from run to run.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Recruit {
    /// The officer's id in the crew data.
    pub officer: String,
    /// The experience each of their skills holds, in the order the crew data lists them.
    pub experience: Vec<(Skill, u32)>,
    /// Holds their post aboard. One officer holds each post; the rest wait in reserve.
    pub appointed: bool,
}

impl Recruit {
    /// `officer` as they join, in reserve: each skill holding the experience of its
    /// starting tier.
    pub fn new(officer: &Officer, wardroom: &Wardroom) -> Self {
        Self {
            officer: officer.id.clone(),
            experience: officer
                .skills
                .iter()
                .map(|&(skill, tier)| (skill, wardroom.growth.floor(tier)))
                .collect(),
            appointed: false,
        }
    }

    /// Each skill with the tier it has reached and the highest it can reach, or nothing if
    /// the crew data no longer has the officer.
    pub fn skills(&self, wardroom: &Wardroom) -> Vec<(Skill, u8, u8)> {
        let Some(officer) = wardroom.officer(&self.officer) else {
            return Vec::new();
        };
        self.experience
            .iter()
            .map(|&(skill, experience)| {
                let cap = officer.cap(skill);
                let tier = wardroom.skill(skill).tier_at(&wardroom.growth, experience);
                (skill, tier.min(cap).max(1), cap)
            })
            .collect()
    }

    /// The skill tiers held, all skills together, which set the officer's rank.
    pub fn tiers(&self, wardroom: &Wardroom) -> u32 {
        self.skills(wardroom)
            .iter()
            .map(|&(_, tier, _)| u32::from(tier))
            .sum()
    }

    /// Every skill at its cap: nothing more to learn.
    pub fn capped(&self, wardroom: &Wardroom) -> bool {
        self.skills(wardroom)
            .iter()
            .all(|&(_, tier, cap)| tier >= cap)
    }

    /// Add `experience` to every skill below its cap, stopping at the cap.
    pub fn train(&mut self, experience: u32, wardroom: &Wardroom) {
        let Some(officer) = wardroom.officer(&self.officer) else {
            return;
        };
        for (skill, held) in &mut self.experience {
            let most = wardroom.growth.floor(officer.cap(*skill));
            if *held < most {
                *held = held.saturating_add(experience).min(most);
            }
        }
    }
}

/// A leader hand dealt as a run ended: officers asking to come aboard, one to be taken.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Dealt {
    /// The seed of the run that dealt it.
    pub seed: u64,
    /// The stars the run had earned when it dealt, its win counted in.
    pub stars: u32,
    /// Officer ids, by place in the hand.
    pub cards: Vec<String>,
    /// The place of the card taken, once one is.
    pub taken: Option<usize>,
}

impl Dealt {
    /// Still waiting for a card to be taken.
    pub fn waiting(&self) -> bool {
        self.taken.is_none() && !self.cards.is_empty()
    }
}

/// Keeps the leader hands' stream apart from every other draw on a run's seed.
const OFFICER_STREAM: u64 = 0x6f66_6669_6365_7200;

/// What one run has paid a career.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Paid {
    /// The run's seed, which tells one run from another.
    pub seed: u64,
    pub points: u32,
    pub stars: u32,
    pub won: bool,
}

impl Career {
    /// A new career for `captain`, at the tiers they start with.
    pub fn new(captain: &Captain) -> Self {
        Self {
            captain: captain.id.clone(),
            name: captain.name.clone(),
            skills: captain.skills.clone(),
            points: 0,
            runs: 0,
            wins: 0,
            stars: 0,
            last_run: None,
            officers: Vec::new(),
            hand: None,
        }
    }

    /// The officer with this id in the wardroom, if a hand has brought them aboard.
    pub fn recruit(&self, officer: &str) -> Option<&Recruit> {
        self.officers.iter().find(|r| r.officer == officer)
    }

    /// The officer holding each post, in the crew data's order of posts.
    pub fn appointed<'a>(&'a self, wardroom: &'a Wardroom) -> Vec<Option<&'a Recruit>> {
        (0..wardroom.posts.len())
            .map(|post| {
                self.officers.iter().find(|r| {
                    r.appointed && wardroom.officer(&r.officer).is_some_and(|o| o.post == post)
                })
            })
            .collect()
    }

    /// Upgrades this career has won over a stock ship with no crew: each tier the
    /// captain's own skills have been raised past where they started, and each tier the
    /// officers holding a post have reached. They ease the first patrols: see
    /// [`crate::easing`].
    pub fn upgrades(&self, wardroom: &Wardroom) -> u32 {
        let start = wardroom.captains.iter().find(|c| c.id == self.captain);
        let raised: u32 = (self.skills.iter())
            .map(|&(skill, tier)| {
                let from = start
                    .and_then(|c| c.skills.iter().find(|&&(s, _)| s == skill))
                    .map_or(0, |&(_, from)| from);
                u32::from(tier.saturating_sub(from))
            })
            .sum();
        let crew: u32 = (self.appointed(wardroom).into_iter().flatten())
            .map(|recruit| recruit.tiers(wardroom))
            .sum();
        raised + crew
    }

    /// The hand a run ending with `stars` deals this captain: officers drawn by rarity as
    /// the band for those stars weighs them, leaned rarer by the captain's reputation.
    /// Each officer is dealt once a hand, and an officer already at every cap not at all.
    /// The same seed and stars always deal the same hand.
    pub fn deal(&self, seed: u64, stars: u32, won: bool, wardroom: &Wardroom) -> Vec<String> {
        let band = wardroom.hand.band(stars, won);
        let lean = CaptainPerks::of(wardroom, &self.skills).hand_lean;
        let mut pool: Vec<&Officer> = wardroom
            .officers
            .iter()
            .filter(|o| !self.recruit(&o.id).is_some_and(|r| r.capped(wardroom)))
            .collect();
        let mut state = crate::mix(seed ^ OFFICER_STREAM);
        let mut hand = Vec::with_capacity(band.cards);
        while hand.len() < band.cards && !pool.is_empty() {
            // A rarity's weight is shared among the officers of it left, so the odds of
            // each rarity hold however many officers it has.
            let weight = |officer: &Officer| {
                let alike = pool.iter().filter(|o| o.rarity == officer.rarity).count();
                band.weight_leaning(officer.rarity, lean) / alike as f32
            };
            let weights: Vec<f32> = pool.iter().map(|o| weight(o)).collect();
            let total: f32 = weights.iter().sum();
            let roll = (crate::next(&mut state) >> 40) as f32 / (1u64 << 24) as f32;
            let pick = if total > 0. {
                let mut left = roll * total;
                weights
                    .iter()
                    .position(|&w| {
                        left -= w;
                        left < 0.
                    })
                    .unwrap_or(pool.len() - 1)
            } else {
                // Only rarities this band never deals are left: deal them evenly.
                ((roll * pool.len() as f32) as usize).min(pool.len() - 1)
            };
            hand.push(pool.remove(pick).id.clone());
        }
        hand
    }

    /// Deal the hand for `run`, once it is over and if this captain commanded it. A run
    /// deals once; rewound and ended again with more stars, it deals afresh only if its
    /// hand is still waiting. A hand not taken is gone when the next run deals. True if a
    /// hand was dealt.
    pub fn deal_hand(&mut self, run: &Run, wardroom: &Wardroom) -> bool {
        let over = matches!(run.phase(), Phase::Won(_) | Phase::Lost);
        let ours = run.captain.as_ref().is_some_and(|c| c.id == self.captain);
        if !over || !ours {
            return false;
        }
        let won = matches!(run.phase(), Phase::Won(_));
        let stars = u32::from(run.previous_stars) + u32::from(run.stars());
        let counted = stars + if won { wardroom.hand.win_stars } else { 0 };
        if let Some(dealt) = &self.hand
            && dealt.seed == run.seed
            && (!dealt.waiting() || dealt.stars >= counted)
        {
            return false;
        }
        self.hand = Some(Dealt {
            seed: run.seed,
            stars: counted,
            cards: self.deal(run.seed, stars, won, wardroom),
            taken: None,
        });
        true
    }

    /// Take the card at `at` from the waiting hand. A new officer joins the wardroom,
    /// adding to it and replacing no one: they take a seat if their post has none and a
    /// seat is free, and otherwise wait in reserve to be seated. An officer already aboard trains
    /// instead, by the hand's `training`. False if there is no such card.
    pub fn take(&mut self, at: usize, wardroom: &Wardroom) -> bool {
        let Some(dealt) = self.hand.as_mut().filter(|d| d.waiting()) else {
            return false;
        };
        let Some(id) = dealt.cards.get(at).cloned() else {
            return false;
        };
        let Some(officer) = wardroom.officer(&id) else {
            return false;
        };
        dealt.taken = Some(at);
        match self.officers.iter_mut().find(|r| r.officer == id) {
            Some(recruit) => recruit.train(wardroom.hand.training, wardroom),
            None => {
                let vacant = self.appointed(wardroom)[officer.post].is_none();
                self.officers.push(Recruit::new(officer, wardroom));
                if vacant {
                    self.appoint(&id, wardroom);
                }
            }
        }
        true
    }

    /// How many officers are seated to sail with the captain.
    pub fn seated(&self) -> usize {
        self.officers.iter().filter(|r| r.appointed).count()
    }

    /// Whether `officer` could be seated now: they're in the wardroom, and either seated
    /// already, or their post has someone to stand down, or a seat is free.
    pub fn can_seat(&self, officer: &str, wardroom: &Wardroom) -> bool {
        let Some(post) = wardroom.officer(officer).map(|o| o.post) else {
            return false;
        };
        let Some(recruit) = self.recruit(officer) else {
            return false;
        };
        recruit.appointed
            || self.appointed(wardroom)[post].is_some()
            || self.seated() < wardroom.career.seats
    }

    /// Seat `officer` to sail, or stand them down to the reserve if seated already.
    /// False if nothing changed: they aren't in the wardroom, or every seat is taken and
    /// their post has no one to stand down.
    pub fn toggle_seat(&mut self, officer: &str, wardroom: &Wardroom) -> bool {
        match self.officers.iter_mut().find(|r| r.officer == officer) {
            Some(recruit) if recruit.appointed => {
                recruit.appointed = false;
                true
            }
            Some(_) => self.appoint(officer, wardroom),
            None => false,
        }
    }

    /// Seat `officer` in their post, standing down whoever held it to the reserve. False
    /// if they aren't in the wardroom, or their post is empty and every seat is taken.
    pub fn appoint(&mut self, officer: &str, wardroom: &Wardroom) -> bool {
        let Some(post) = wardroom.officer(officer).map(|o| o.post) else {
            return false;
        };
        if !self.can_seat(officer, wardroom) {
            return false;
        }
        for recruit in &mut self.officers {
            if wardroom.officer(&recruit.officer).is_some_and(|o| o.post == post) {
                recruit.appointed = recruit.officer == officer;
            }
        }
        true
    }

    /// The tier `skill` stands at, or `None` if the captain lacks it.
    pub fn tier(&self, skill: Skill) -> Option<u8> {
        self.skills
            .iter()
            .find(|&&(s, _)| s == skill)
            .map(|&(_, tier)| tier)
    }

    /// Career points to raise `skill` a tier, or `None` if the captain lacks it or it is
    /// at its last tier.
    pub fn next_cost(&self, skill: Skill, wardroom: &Wardroom) -> Option<u32> {
        let tier = self.tier(skill)?;
        if usize::from(tier) >= wardroom.skill(skill).tiers.len() {
            return None;
        }
        wardroom.career.cost(tier + 1)
    }

    /// Raise `skill` a tier with career points. False, and nothing spent, if it can't be
    /// raised or the points don't cover it.
    pub fn raise(&mut self, skill: Skill, wardroom: &Wardroom) -> bool {
        let Some(cost) = self.next_cost(skill, wardroom) else {
            return false;
        };
        if cost > self.points {
            return false;
        }
        self.points -= cost;
        for entry in &mut self.skills {
            if entry.0 == skill {
                entry.1 += 1;
            }
        }
        true
    }

    /// The captain as they come aboard a run, with what their skills do.
    pub fn aboard(&self, wardroom: &Wardroom) -> CaptainAboard {
        CaptainAboard {
            id: self.captain.clone(),
            name: self.name.clone(),
            skills: self.skills.clone(),
            perks: CaptainPerks::of(wardroom, &self.skills),
        }
    }

    /// Career points `run` pays as it stands: its stars, and more for a win.
    pub fn earned(run: &Run, rules: &CareerRules) -> u32 {
        let stars = u32::from(run.previous_stars) + u32::from(run.stars());
        let win = matches!(run.phase(), Phase::Won(_));
        stars * rules.points_per_star + if win { rules.points_for_a_win } else { 0 }
    }

    /// Bank what `run` has paid, once it is over and if this captain commanded it.
    /// A run rewound after it ended and ended again banks only what it adds; it is never
    /// counted twice. Returns the points banked, or `None` if there was nothing new.
    pub fn settle(&mut self, run: &Run, rules: &CareerRules) -> Option<u32> {
        let over = matches!(run.phase(), Phase::Won(_) | Phase::Lost);
        let ours = run.captain.as_ref().is_some_and(|c| c.id == self.captain);
        if !over || !ours {
            return None;
        }
        let now = Paid {
            seed: run.seed,
            points: Self::earned(run, rules),
            stars: u32::from(run.previous_stars) + u32::from(run.stars()),
            won: matches!(run.phase(), Phase::Won(_)),
        };
        let before = match self.last_run {
            Some(paid) if paid.seed == run.seed => paid,
            _ => {
                self.runs += 1;
                Paid {
                    seed: run.seed,
                    points: 0,
                    stars: 0,
                    won: false,
                }
            }
        };
        let points = now.points.saturating_sub(before.points);
        self.points += points;
        self.stars += now.stars.saturating_sub(before.stars);
        self.wins += u32::from(now.won && !before.won);
        self.last_run = Some(Paid {
            points: now.points.max(before.points),
            stars: now.stars.max(before.stars),
            won: now.won || before.won,
            ..now
        });
        (points > 0).then_some(points)
    }

    /// The career as the save file keeps it.
    fn kept(&self) -> Kept {
        Kept {
            captain: self.captain.clone(),
            name: self.name.clone(),
            points: self.points,
            runs: self.runs,
            wins: self.wins,
            stars: self.stars,
            last_run: self.last_run.map(|paid| LastRun {
                seed: format!("{:016x}", paid.seed),
                points: paid.points,
                stars: paid.stars,
                won: paid.won,
            }),
            skills: self
                .skills
                .iter()
                .map(|&(skill, tier)| (skill.id().to_string(), tier))
                .collect(),
            officer: self
                .officers
                .iter()
                .map(|r| KeptRecruit {
                    id: r.officer.clone(),
                    appointed: r.appointed,
                    experience: r
                        .experience
                        .iter()
                        .map(|&(skill, xp)| (skill.id().to_string(), xp))
                        .collect(),
                })
                .collect(),
            hand: self.hand.as_ref().map(|d| KeptHand {
                seed: format!("{:016x}", d.seed),
                stars: d.stars,
                cards: d.cards.clone(),
                taken: d.taken.map(|t| t as u32),
            }),
        }
    }

    /// A career as the save file kept it, checked against `wardroom`: a captain or a
    /// skill the crew data no longer has is refused, and a tier past a skill's last is
    /// brought down to it.
    /// An officer the crew data no longer has is left out of the wardroom, and named in
    /// `notes`; one it still has keeps the experience of the skills they still bring.
    fn from_kept(kept: Kept, wardroom: &Wardroom, notes: &mut Vec<String>) -> Result<Self, String> {
        if wardroom.captain(&kept.captain).is_none() {
            return Err(format!(
                "no captain called {} in the crew data",
                kept.captain
            ));
        }
        let mut skills = Vec::new();
        for (id, tier) in kept.skills {
            let skill = Skill::from_id(&id).ok_or_else(|| format!("no skill called {id}"))?;
            if !skill.captain() {
                return Err(format!("{id} is not a captain's skill"));
            }
            let most = wardroom.skill(skill).tiers.len() as u8;
            skills.push((skill, tier.clamp(1, most)));
        }
        skills.sort();
        let last_run = match kept.last_run {
            Some(last) => Some(Paid {
                seed: u64::from_str_radix(&last.seed, 16)
                    .map_err(|_| format!("last_run.seed {} is not a run's seed", last.seed))?,
                points: last.points,
                stars: last.stars,
                won: last.won,
            }),
            None => None,
        };
        let mut officers: Vec<Recruit> = Vec::new();
        for one in kept.officer {
            let Some(officer) = wardroom.officer(&one.id) else {
                notes.push(format!(
                    "{}'s officer {} left out: not in the crew data",
                    kept.captain, one.id
                ));
                continue;
            };
            if officers.iter().any(|r| r.officer == one.id) {
                continue;
            }
            let mut recruit = Recruit::new(officer, wardroom);
            for (skill, held) in &mut recruit.experience {
                if let Some(&xp) = one.experience.get(skill.id()) {
                    *held = xp.min(wardroom.growth.floor(officer.cap(*skill)));
                }
            }
            recruit.appointed = one.appointed;
            officers.push(recruit);
        }
        let hand = match kept.hand {
            Some(hand) => Some(Dealt {
                seed: u64::from_str_radix(&hand.seed, 16)
                    .map_err(|_| format!("hand.seed {} is not a run's seed", hand.seed))?,
                stars: hand.stars,
                // A card for an officer the data has dropped can't be taken.
                cards: hand
                    .cards
                    .into_iter()
                    .filter(|id| wardroom.officer(id).is_some())
                    .collect(),
                taken: hand.taken.map(|t| t as usize),
            }),
            None => None,
        };
        let mut career = Self {
            last_run,
            captain: kept.captain,
            name: kept.name,
            skills,
            points: kept.points,
            runs: kept.runs,
            wins: kept.wins,
            stars: kept.stars,
            officers,
            hand,
        };
        // One officer a post, should the file hold two.
        let held: Vec<String> = career
            .officers
            .iter()
            .filter(|r| r.appointed)
            .map(|r| r.officer.clone())
            .collect();
        for id in held.iter().rev() {
            if career.recruit(id).is_some_and(|r| r.appointed) {
                career.appoint(id, wardroom);
            }
        }
        // No more seated than there are seats, should the file (or a change to the crew
        // data) hold more: the last seated stand down.
        let mut over = career.seated().saturating_sub(wardroom.career.seats);
        for recruit in career.officers.iter_mut().rev() {
            if over > 0 && recruit.appointed {
                recruit.appointed = false;
                over -= 1;
            }
        }
        Ok(career)
    }
}

/// Every captain's career, and who sailed last.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Roster {
    careers: Vec<Career>,
    /// The captain who last took a run to sea, by id.
    pub last: Option<String>,
}

impl Roster {
    pub fn careers(&self) -> &[Career] {
        &self.careers
    }

    /// The career of the captain with this id, if they have sailed.
    pub fn get(&self, captain: &str) -> Option<&Career> {
        self.careers.iter().find(|c| c.captain == captain)
    }

    pub fn get_mut(&mut self, captain: &str) -> Option<&mut Career> {
        self.careers.iter_mut().find(|c| c.captain == captain)
    }

    /// The career of `captain`, begun now if they have none yet.
    pub fn enlist(&mut self, captain: &Captain) -> &mut Career {
        let at = match self.careers.iter().position(|c| c.captain == captain.id) {
            Some(at) => at,
            None => {
                self.careers.push(Career::new(captain));
                self.careers.len() - 1
            }
        };
        &mut self.careers[at]
    }

    /// The career of the captain who sailed last.
    pub fn last_career(&self) -> Option<&Career> {
        self.get(self.last.as_deref()?)
    }

    /// The roster as the save file keeps it.
    pub fn code(&self) -> String {
        let kept = KeptRoster {
            last: self.last.clone(),
            career: self.careers.iter().map(Career::kept).collect(),
        };
        toml::to_string(&kept).unwrap_or_default()
    }

    /// The roster from its save file, checked against `wardroom`. A career whose captain
    /// the crew data no longer has is left out, and named among the problems returned
    /// beside the roster. A file from before every captain kept a career of their own,
    /// holding one career, is read as a roster of one.
    ///
    /// # Errors
    /// Why the file can't be read at all.
    pub fn parse(text: &str, wardroom: &Wardroom) -> Result<(Self, Vec<String>), String> {
        let kept: KeptRoster = match toml::from_str(text) {
            Ok(roster) => roster,
            Err(err) => match toml::from_str::<Kept>(text) {
                Ok(one) => KeptRoster {
                    last: Some(one.captain.clone()),
                    career: vec![one],
                },
                Err(_) => return Err(err.to_string()),
            },
        };
        let mut roster = Self {
            careers: Vec::new(),
            last: kept.last,
        };
        let mut problems = Vec::new();
        for one in kept.career {
            let captain = one.captain.clone();
            match Career::from_kept(one, wardroom, &mut problems) {
                Ok(career) if roster.get(&career.captain).is_none() => roster.careers.push(career),
                Ok(_) => problems.push(format!("{captain}'s career is kept twice")),
                Err(why) => problems.push(format!("{captain}'s career left out: {why}")),
            }
        }
        if roster.last_career().is_none() {
            roster.last = None;
        }
        Ok((roster, problems))
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct KeptRoster {
    last: Option<String>,
    #[serde(default)]
    career: Vec<Kept>,
}

/// A career as it is written to its file.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Kept {
    captain: String,
    name: String,
    points: u32,
    runs: u32,
    wins: u32,
    stars: u32,
    skills: BTreeMap<String, u8>,
    last_run: Option<LastRun>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    hand: Option<KeptHand>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    officer: Vec<KeptRecruit>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct KeptRecruit {
    id: String,
    appointed: bool,
    experience: BTreeMap<String, u32>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct KeptHand {
    /// In hex, as `last_run.seed`.
    seed: String,
    stars: u32,
    cards: Vec<String>,
    taken: Option<u32>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct LastRun {
    /// In hex: a seed runs past what a TOML integer holds.
    seed: String,
    points: u32,
    stars: u32,
    won: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{LegEnd, Rarity};

    fn ashby(wardroom: &Wardroom) -> Career {
        Career::new(wardroom.captain("ashby").unwrap())
    }

    #[test]
    fn a_career_raises_its_captains_skills_with_points_and_survives_its_file() {
        let wardroom = Wardroom::stock();
        let mut career = ashby(&wardroom);
        assert_eq!(career.tier(Skill::Lucky), Some(1));
        assert_eq!(career.next_cost(Skill::Lucky, &wardroom), Some(6));
        // A skill the captain lacks can't be raised, nor one the points don't cover.
        assert!(!career.raise(Skill::OldHand, &wardroom));
        assert!(!career.raise(Skill::Lucky, &wardroom));
        career.points = 20;
        assert!(career.raise(Skill::Lucky, &wardroom));
        assert!(career.raise(Skill::Lucky, &wardroom));
        assert_eq!((career.tier(Skill::Lucky), career.points), (Some(3), 2));
        assert_eq!(career.next_cost(Skill::Lucky, &wardroom), None);
        assert!(!career.raise(Skill::Lucky, &wardroom));

        let roster = Roster {
            careers: vec![career.clone()],
            last: Some("ashby".into()),
        };
        let (kept, problems) = Roster::parse(&roster.code(), &wardroom).unwrap();
        assert_eq!((kept, problems), (roster.clone(), vec![]));
        // A career naming a captain the data has dropped is left out, not guessed at.
        let gone = roster.code().replace("ashby", "nobody");
        let (kept, problems) = Roster::parse(&gone, &wardroom).unwrap();
        assert!(kept.careers().is_empty() && kept.last.is_none());
        assert_eq!(problems.len(), 1);
        assert!(Roster::parse("last = 3", &wardroom).is_err());
    }

    #[test]
    fn every_captain_keeps_their_own_career_and_an_old_save_is_a_roster_of_one() {
        let wardroom = Wardroom::stock();
        let mut roster = Roster::default();
        roster.enlist(wardroom.captain("ashby").unwrap()).points = 9;
        roster.enlist(wardroom.captain("thorne").unwrap()).points = 4;
        // Coming back to a captain finds their career as they left it.
        assert_eq!(roster.enlist(wardroom.captain("ashby").unwrap()).points, 9);
        assert_eq!(roster.careers().len(), 2);
        roster.last = Some("thorne".into());
        let (kept, _) = Roster::parse(&roster.code(), &wardroom).unwrap();
        assert_eq!(kept.last_career().map(|c| c.points), Some(4));
        assert_eq!(kept.get("ashby").map(|c| c.points), Some(9));

        // The save from before rosters: one captain's career at the top of the file.
        let mut one = ashby(&wardroom);
        one.points = 3;
        let old = toml::to_string(&one.kept()).unwrap();
        let (kept, problems) = Roster::parse(&old, &wardroom).unwrap();
        assert!(problems.is_empty());
        assert_eq!(kept.last_career(), Some(&one));
    }

    #[test]
    fn perks_follow_the_tiers_and_a_run_pays_its_captain_once() {
        let wardroom = Wardroom::stock();
        let mut career = ashby(&wardroom);
        let perks = career.aboard(&wardroom).perks;
        assert_eq!((perks.glance, perks.clock_seconds), (0.04, 20.));
        assert_eq!(perks.yard_points, 0);

        let start = CareerStart {
            hull: StartingHull::HeavyDestroyer,
            captain: career.aboard(&wardroom),
        };
        let mut run = start.board(Run::default());
        assert_eq!(run.hull, StartingHull::HeavyDestroyer);
        let clock = Run::default().clock();
        assert_eq!(run.clock(), clock + 20.);
        run.seed = u64::MAX - 1;
        // Nothing is banked while the run goes on.
        assert_eq!(career.settle(&run, &wardroom.career), None);
        // Lost, rewound and sailed on to a win: the loss pays, then only what the win adds.
        run.previous_stars = 5;
        run.phase = Phase::Lost;
        assert_eq!(career.settle(&run, &wardroom.career), Some(5));
        assert_eq!(career.settle(&run, &wardroom.career), None);
        run.previous_stars = 7;
        run.phase = Phase::Won(LegEnd::RegentSunk);
        assert_eq!(career.settle(&run, &wardroom.career), Some(2 + 5));
        assert_eq!(
            (career.points, career.runs, career.wins, career.stars),
            (12, 1, 1, 7)
        );
        // The file keeps what the last run paid, seed and all.
        let kept = Career::from_kept(career.kept(), &wardroom, &mut vec![]).unwrap();
        assert_eq!(kept, career);
        // The next run is a new one.
        run.seed = 3;
        assert_eq!(career.settle(&run, &wardroom.career), Some(12));
        assert_eq!(career.runs, 2);
        // Another captain's run pays this one nothing.
        let mut other = Run::default().with_captain_named("thorne");
        other.phase = Phase::Lost;
        assert_eq!(career.settle(&other, &wardroom.career), None);
    }

    #[test]
    fn luck_turns_hits_and_an_old_hand_earns_more_experience() {
        let lucky = CaptainPerks {
            glance: 1.,
            experience: 0.5,
            ..CaptainPerks::default()
        };
        let mut run = Run::default().with_captain_named("ashby");
        run.captain.as_mut().unwrap().perks = lucky;
        let hull = run.hull();
        run.strike(17., 12);
        assert_eq!(run.hull(), hull, "every hit glances");
        // Five experience a torpedo boat, half again: 7, then the half carried makes 8.
        run.sink_torpedo_boats(1);
        assert_eq!(run.experience, 7);
        run.sink_torpedo_boats(1);
        assert_eq!(run.experience, 15);

        // Without a captain, a hit lands and experience is as stock.
        let mut plain = Run::default();
        plain.strike(17., 12);
        assert!(plain.hull() < hull);
        plain.sink_torpedo_boats(1);
        assert_eq!(plain.experience, 5);
    }

    #[test]
    fn a_poor_run_deals_a_small_plain_hand_and_a_good_one_leans_rarer() {
        let wardroom = Wardroom::stock();
        let career = ashby(&wardroom);
        let rarity = |id: &String| wardroom.officer(id).unwrap().rarity;
        let mut rares = [0; 2];
        for seed in 0..400 {
            let poor = career.deal(seed, 1, false, &wardroom);
            assert_eq!(poor.len(), 2);
            assert!(poor.iter().all(|id| rarity(id) == Rarity::Common), "{poor:?}");
            let good = career.deal(seed, 18, true, &wardroom);
            assert_eq!(good.len(), 3);
            // Never the same officer twice in a hand.
            assert!(good[0] != good[1] && good[1] != good[2] && good[0] != good[2]);
            rares[0] += career
                .deal(seed, 5, false, &wardroom)
                .iter()
                .filter(|id| rarity(id) == Rarity::Rare)
                .count();
            rares[1] += good.iter().filter(|id| rarity(id) == Rarity::Rare).count();
        }
        assert!(rares[1] > rares[0] * 4, "{rares:?}");
        // The same seed and stars deal the same hand.
        assert_eq!(
            career.deal(77, 9, false, &wardroom),
            career.deal(77, 9, false, &wardroom)
        );
    }

    #[test]
    fn four_seats_sail_one_a_post_and_a_full_wardroom_waits_in_reserve() {
        let wardroom = Wardroom::stock();
        assert_eq!(wardroom.career.seats, 4);
        let mut career = ashby(&wardroom);
        let take = |career: &mut Career, id: &str| {
            career.hand = Some(Dealt {
                seed: 1,
                stars: 0,
                cards: vec![id.into()],
                taken: None,
            });
            assert!(career.take(0, &wardroom));
        };
        // One from each post: the first four take the four seats, the fifth waits.
        for id in ["varenholt", "callender", "rao", "abernathy", "morrow"] {
            take(&mut career, id);
        }
        assert_eq!(career.seated(), 4);
        assert!(!career.recruit("morrow").unwrap().appointed);
        assert!(!career.can_seat("morrow", &wardroom), "every seat taken");
        assert!(!career.toggle_seat("morrow", &wardroom));
        // Standing one down frees a seat for her.
        assert!(career.toggle_seat("rao", &wardroom));
        assert_eq!(career.seated(), 3);
        assert!(career.toggle_seat("morrow", &wardroom));
        assert_eq!(career.seated(), 4);
        // With every seat full, a reserve officer for a seated post swaps in.
        take(&mut career, "brask");
        assert!(!career.recruit("brask").unwrap().appointed);
        assert!(career.can_seat("brask", &wardroom));
        assert!(career.toggle_seat("brask", &wardroom));
        assert!(!career.recruit("varenholt").unwrap().appointed);
        assert_eq!(career.seated(), 4);

        // A save holding more seated than there are seats stands the last ones down.
        for recruit in &mut career.officers {
            recruit.appointed = true;
        }
        let kept = career.kept();
        let mut notes = Vec::new();
        let back = Career::from_kept(kept, &wardroom, &mut notes).unwrap();
        assert_eq!(back.seated(), 4);
    }

    #[test]
    fn taking_a_card_adds_the_officer_and_a_second_card_trains_them() {
        let wardroom = Wardroom::stock();
        let mut career = ashby(&wardroom);
        let mut run = Run::default().with_captain_named("ashby");
        run.seed = 41;
        // Nothing is dealt while the run goes on, nor for another captain's run.
        assert!(!career.deal_hand(&run, &wardroom));
        run.phase = Phase::Lost;
        assert!(!ashby(&wardroom).deal_hand(&Run::default().with_captain_named("thorne"), &wardroom));
        assert!(career.deal_hand(&run, &wardroom));
        // A run deals once, unless rewound to more stars while the hand still waits.
        assert!(!career.deal_hand(&run, &wardroom));
        run.previous_stars = 12;
        assert!(career.deal_hand(&run, &wardroom));
        assert_eq!(career.hand.as_ref().unwrap().cards.len(), 3);

        // Hand-pick the cards, to know who is in them.
        career.hand.as_mut().unwrap().cards = vec!["varenholt".into(), "brask".into()];
        assert!(!career.take(5, &wardroom));
        assert!(career.take(0, &wardroom));
        assert!(!career.take(1, &wardroom), "one card a hand");
        let gunnery = wardroom.posts.iter().position(|p| p.id == "gunnery").unwrap();
        assert_eq!(
            career.appointed(&wardroom)[gunnery].map(|r| r.officer.as_str()),
            Some("varenholt")
        );
        let varenholt = career.recruit("varenholt").unwrap();
        assert_eq!(
            varenholt.skills(&wardroom),
            vec![
                (Skill::SpottingCorrections, 1, 4),
                (Skill::RatePlot, 1, 3)
            ]
        );
        assert_eq!(wardroom.rank(varenholt.tiers(&wardroom)).short, "Sub-Lt.");

        // A new officer for a held post joins in reserve, and the holder keeps it until
        // the captain appoints the newcomer.
        career.hand = Some(Dealt {
            seed: 1,
            stars: 0,
            cards: vec!["brask".into()],
            taken: None,
        });
        assert!(career.take(0, &wardroom));
        assert_eq!(career.officers.len(), 2);
        assert_eq!(
            career.appointed(&wardroom)[gunnery].map(|r| r.officer.as_str()),
            Some("varenholt")
        );
        assert!(!career.recruit("brask").unwrap().appointed);
        assert!(career.appoint("brask", &wardroom));
        assert!(!career.recruit("varenholt").unwrap().appointed);
        assert!(!career.appoint("sollum", &wardroom), "not in the wardroom");

        // Dealt again, an officer trains, and stops at each cap.
        for _ in 0..20 {
            career.hand = Some(Dealt {
                seed: 2,
                stars: 0,
                cards: vec!["varenholt".into()],
                taken: None,
            });
            assert!(career.take(0, &wardroom));
        }
        let varenholt = career.recruit("varenholt").unwrap();
        assert!(varenholt.capped(&wardroom));
        assert_eq!(
            varenholt.skills(&wardroom),
            vec![
                (Skill::SpottingCorrections, 4, 4),
                (Skill::RatePlot, 3, 3)
            ]
        );
        assert_eq!(wardroom.rank(varenholt.tiers(&wardroom)).short, "Lt. Cdr.");
        // An officer at every cap is never dealt.
        for seed in 0..200 {
            assert!(!career.deal(seed, 2, false, &wardroom).contains(&"varenholt".to_string()));
        }

        // The wardroom and the hand survive the file.
        let roster = Roster {
            careers: vec![career.clone()],
            last: Some("ashby".into()),
        };
        let (kept, problems) = Roster::parse(&roster.code(), &wardroom).unwrap();
        assert_eq!((kept, problems), (roster.clone(), vec![]));
        // An officer the data has dropped is left out, and named.
        let gone = roster.code().replace("\"brask\"", "\"nobody\"");
        let (kept, problems) = Roster::parse(&gone, &wardroom).unwrap();
        assert!(kept.careers()[0].recruit("brask").is_none());
        assert_eq!(kept.careers()[0].officers.len(), 1);
        assert_eq!(problems.len(), 1, "{problems:?}");
    }

    impl Run {
        fn with_captain_named(mut self, id: &str) -> Self {
            self.captain = Some(CaptainAboard {
                id: id.into(),
                name: id.into(),
                skills: vec![],
                perks: CaptainPerks::default(),
            });
            self
        }
    }
}
