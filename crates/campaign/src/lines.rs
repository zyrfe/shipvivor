//! What the captain and officers say at the turns of a patrol, from `data/voice_lines.toml`.
//! Each line belongs to someone (a captain's or officer's id) and a moment, and each
//! moment has a few takes to choose between. A line's text carries delivery tags in
//! square brackets for the voice it was recorded with; [`Line::said`] is the words alone.
use serde::Deserialize;

/// The script the game ships with.
pub const STOCK: &str = include_str!("../../../data/voice_lines.toml");

/// A turn of a patrol that someone aboard speaks to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Moment {
    /// Setting out into a sea.
    Enter,
    /// Every base down, or the Regent sunk.
    Victory,
    /// The leg's clock run out with the work still undone.
    ObjectiveFailed,
    /// She is going down.
    Rout,
    /// A fleet that wants careful handling: a battle line forming.
    Armada,
}

impl Moment {
    pub const ALL: [Self; 5] = [
        Self::Enter,
        Self::Victory,
        Self::ObjectiveFailed,
        Self::Rout,
        Self::Armada,
    ];
    /// What a line's id starts with: `enter-1`, `armada-2`.
    pub fn key(self) -> &'static str {
        match self {
            Self::Enter => "enter",
            Self::Victory => "victory",
            Self::ObjectiveFailed => "objective-failed",
            Self::Rout => "rout",
            Self::Armada => "armada",
        }
    }
    fn of(id: &str) -> Option<Self> {
        let (key, take) = id.rsplit_once('-')?;
        take.parse::<u8>().ok()?;
        Self::ALL.into_iter().find(|m| m.key() == key)
    }
}

/// One thing someone says.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Line {
    /// The captain or officer saying it.
    pub who: String,
    /// The moment and take, as `victory-2`: also the name of its recording.
    pub id: String,
    /// The words with their delivery tags.
    pub text: String,
}

impl Line {
    pub fn moment(&self) -> Option<Moment> {
        Moment::of(&self.id)
    }
    /// The words alone, as a subtitle shows them: no delivery tags, no doubled spaces.
    pub fn said(&self) -> String {
        let mut words = String::with_capacity(self.text.len());
        let mut depth = 0_u32;
        for c in self.text.chars() {
            match c {
                '[' => depth += 1,
                ']' => depth = depth.saturating_sub(1),
                _ if depth == 0 => words.push(c),
                _ => {}
            }
        }
        words.split_whitespace().collect::<Vec<_>>().join(" ")
    }
}

/// Every line, in the file's order.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Script {
    pub lines: Vec<Line>,
}

#[derive(Deserialize)]
struct File {
    #[serde(default)]
    line: Vec<Line>,
}

impl Script {
    /// The script the game ships with.
    ///
    /// # Panics
    /// If the built-in file has a problem, which its test rules out.
    pub fn stock() -> Self {
        Self::parse(STOCK).unwrap_or_else(|problem| panic!("data/voice_lines.toml: {problem}"))
    }

    /// Read a script. A line whose id names no moment is a mistake in the file.
    pub fn parse(text: &str) -> Result<Self, String> {
        let file: File = toml::from_str(text).map_err(|e| e.to_string())?;
        if let Some(stray) = file.line.iter().find(|l| l.moment().is_none()) {
            return Err(format!(
                "{} says {:?}, which names no moment",
                stray.who, stray.id
            ));
        }
        Ok(Self { lines: file.line })
    }

    /// The takes `who` has for a moment.
    pub fn takes(&self, who: &str, moment: Moment) -> Vec<&Line> {
        (self.lines.iter())
            .filter(|l| l.who == who && l.moment() == Some(moment))
            .collect()
    }

    /// One of `who`'s takes for a moment, the `nth` of them round and round.
    pub fn pick(&self, who: &str, moment: Moment, nth: u64) -> Option<&Line> {
        let takes = self.takes(who, moment);
        (!takes.is_empty()).then(|| takes[(nth % takes.len() as u64) as usize])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crew::Wardroom;

    #[test]
    fn every_captain_and_officer_has_two_takes_of_every_moment() {
        let script = Script::stock();
        let wardroom = Wardroom::stock();
        let people = (wardroom.captains.iter().map(|c| c.id.as_str()))
            .chain(wardroom.officers.iter().map(|o| o.id.as_str()));
        for who in people {
            for moment in Moment::ALL {
                assert_eq!(script.takes(who, moment).len(), 2, "{who} {moment:?}");
            }
        }
        // Nobody in the script is missing from the crew.
        for line in &script.lines {
            let known = wardroom.captains.iter().any(|c| c.id == line.who)
                || wardroom.officer(&line.who).is_some();
            assert!(known, "{} is in no wardroom", line.who);
        }
    }

    #[test]
    fn a_subtitle_drops_the_delivery_tags() {
        let line = Line {
            who: "brask".into(),
            id: "rout-2".into(),
            text: "[desperate] Keep firing! Keep — [shouting] all right, OVER THE SIDE!".into(),
        };
        assert_eq!(line.said(), "Keep firing! Keep — all right, OVER THE SIDE!");
        assert_eq!(line.moment(), Some(Moment::Rout));
    }

    #[test]
    fn takes_come_round_in_turn_and_a_stray_id_is_refused() {
        let script = Script::stock();
        let first = script.pick("ashby", Moment::Victory, 0).unwrap();
        let second = script.pick("ashby", Moment::Victory, 1).unwrap();
        assert_ne!(first.id, second.id);
        assert_eq!(script.pick("ashby", Moment::Victory, 2), Some(first));
        assert!(script.pick("nobody", Moment::Victory, 0).is_none());
        let stray = "[[line]]\nwho = \"ashby\"\nid = \"hello\"\ntext = \"Hi.\"\n";
        assert!(Script::parse(stray).is_err());
    }
}
