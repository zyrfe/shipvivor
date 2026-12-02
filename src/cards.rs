//! Fitting cards for the refit: each card is a face of data (category, rank, before and
//! after stats) on an illustrated equipment plate.
mod frame;
#[cfg(test)]
mod gallery;
pub use frame::{Frame, FramePlugin};

use crate::{insignia::Insignia, ui::Action};
use bevy::{
    prelude::*,
    ui::{ComputedStackIndex, RelativeCursorPosition, UiGlobalTransform},
    window::{CursorGrabMode, CursorOptions},
};
use shipvivor_campaign::{
    CALIBRES, CUTTING_PACE, Card, Fittings, LOADER_GAIN, Rarity, Run, limits, ram_stem,
};
use shipvivor_encounter::{ArmorGrade, FireControl, Guidance, TORPEDO_RANGE, TUBE_RELOAD, gunnery};
use shipvivor_navigation::Helm;
use shipvivor_shipyard::{
    BOMB_DAMAGE, Component, Design, INFLOW, MISSILE_DAMAGE, PUMP, Protection,
};
use std::borrow::Cow;

const KNOTS_PER_MPS: f32 = 1.94384;
const WIDTH: f32 = 320.;
const PLATE_CELL: Vec2 = Vec2::new(576., 288.);
/// Seconds between one card landing and the next.
const STAGGER: f32 = 0.045;
const DEAL: f32 = 0.22;
const ROLL: f32 = 0.22;
const FADE: f32 = 0.15;
const FINISH: f32 = ROLL + 0.05;
/// How far under the cards a fresh hand leaves the pointer, in UI pixels.
const PARK_GAP: f32 = 24.;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Ammunition,
    Gunnery,
    Machinery,
    Protection,
    DeckGuns(usize),
    Secondaries,
    AntiAir,
    StrikeCraft,
    Torpedoes,
    Ram,
}
impl Kind {
    fn label(self) -> &'static str {
        match self {
            Self::Ammunition => "AMMUNITION",
            Self::Gunnery => "MAIN BATTERY",
            Self::Machinery => "MACHINERY",
            Self::Protection => "PROTECTION",
            Self::DeckGuns(_) => "DECK GUNS",
            Self::Secondaries => "SECONDARIES",
            Self::AntiAir => "ANTI-AIRCRAFT",
            Self::StrikeCraft => "STRIKE CRAFT",
            Self::Torpedoes => "TORPEDOES",
            Self::Ram => "RAM BOW",
        }
    }
}

impl Face {
    fn plate(&self, card: Card) -> Plate {
        use Card::*;
        // Match the fitting itself: e.g. the sight, magazine and extra emplacement
        // all belong to the deck guns but each has its own equipment plate.
        let (col, row) = match card {
            HeavySecondaries => (0, 0),
            MoreSecondaries => (1, 0),
            QuickSecondaries => (2, 0),
            SecondaryRange => (3, 0),
            HeavyAntiAir => (0, 1),
            MoreAntiAir => (1, 1),
            QuickAntiAir => (2, 1),
            TrainingGear => (3, 1),
            Loader => (0, 2),
            AutoLoaders => (1, 2),
            TripleTurrets => (2, 2),
            QuadTurrets => (3, 2),
            LongBaseRangefinders => (0, 3),
            SuppressingFire => (1, 3),
            PlungingFire => (2, 3),
            SecondaryTurrets => (3, 3),
            Shells => (0, 4),
            Caps => (1, 4),
            Velocity => (2, 4),
            SuperchargedShells => (3, 4),
            MoreLaunchers => (0, 5),
            MoreMissiles => (1, 5),
            MorePlanes => (2, 5),
            MoreBombs => (3, 5),
            GuidedTorpedoes => (0, 6),
            LongRunningTorpedoes => (1, 6),
            QuickTubes => (2, 6),
            Hardening => (3, 6),
            Turbines => (0, 7),
            Armor => (1, 7),
            Overdrive => (2, 7),
            BattleshipPlate => (3, 7),
            TorpedoBulges => (0, 8),
            BombardLoaders => (1, 8),
            BombardShells => (2, 8),
            SearchRadar => match self.rank.0 {
                0 => (3, 8),
                1 => (1, 9),
                _ => (2, 9),
            },
            Ciws => (0, 9),
            // No plates of their own yet: the armor's and the hardening's stand in.
            IceBreakingForefoot => (1, 7),
            CuttingRam => (3, 6),
            Pumps => return Plate::BilgePump,
            TwinSecondaries => {
                let y = match self.kind {
                    Kind::DeckGuns(4) => 768.,
                    Kind::DeckGuns(3) => 384.,
                    _ => 0.,
                };
                return Plate::DeckGunMount(Rect::new(0., y, 768., y + 384.));
            }
        };
        let origin = Vec2::new(col as f32, row as f32) * PLATE_CELL;
        // Sample inside the cell so linear filtering cannot pull in its neighbour.
        Plate::Sheet(Rect {
            min: origin + 0.5,
            max: origin + PLATE_CELL - 0.5,
        })
    }
}

#[derive(Debug, PartialEq)]
enum Plate {
    Sheet(Rect),
    BilgePump,
    DeckGunMount(Rect),
}

/// Whether the change helps, costs, or adds something new.
#[derive(Clone, Copy)]
pub(crate) enum Change {
    Gain,
    Cost,
    New,
}
impl Change {
    pub(crate) fn color(self) -> Color {
        match self {
            Self::Gain => Color::srgb_u8(126, 240, 160),
            Self::Cost => Color::srgb_u8(255, 122, 102),
            Self::New => Color::srgb_u8(255, 212, 112),
        }
    }
}

pub(crate) struct Stat {
    pub(crate) label: Cow<'static, str>,
    /// Empty when the card adds something the ship did not have, or when the figure is
    /// the change itself, such as the share a loader card takes off every reload.
    pub(crate) before: String,
    pub(crate) after: String,
    pub(crate) change: Change,
}
fn stat(
    label: impl Into<Cow<'static, str>>,
    before: impl ToString,
    after: impl ToString,
    change: Change,
) -> Stat {
    Stat {
        label: label.into(),
        before: before.to_string(),
        after: after.to_string(),
        change,
    }
}
/// A loader card's figures: what it adds to the rate of fire, then each gun it drills as
/// its time now and after, labelled.
fn quicker(guns: impl IntoIterator<Item = (Cow<'static, str>, f32, f32)>) -> Vec<Stat> {
    let cut = stat(
        "Fire rate",
        "",
        format!("+{:.0}%", 100. * LOADER_GAIN),
        Change::Gain,
    );
    let each = (guns.into_iter())
        .map(|(label, now, next)| stat(label, seconds(now), seconds(next), Change::Gain));
    std::iter::once(cut).chain(each).collect()
}
/// Every bore among the main turrets aboard, smallest first, each once.
fn bores(design: &Design, f: Fittings) -> Vec<u16> {
    let mut bores: Vec<u16> = (design.gun_stations().iter())
        .map(|station| f.for_station(station).calibre())
        .collect();
    bores.sort_unstable();
    bores.dedup();
    bores
}

pub(crate) struct Face {
    kind: Kind,
    pub(crate) name: &'static str,
    /// Ranks already fitted, and the most there can be when the card has a limit.
    rank: (u16, Option<u16>),
    pub(crate) stats: Vec<Stat>,
    flavour: &'static str,
}
impl Face {
    /// Crop of the fitting's tab icon on the eight-column insignia sheet.
    fn icon_rect(&self, card: Card) -> Rect {
        use Card::*;
        let (col, row) = match card {
            Loader | AutoLoaders => (0, 0),
            TripleTurrets => (1, 0),
            QuadTurrets => (2, 0),
            TrainingGear => (3, 0),
            SuppressingFire => (4, 0),
            LongBaseRangefinders => (5, 0),
            PlungingFire => (6, 0),
            SecondaryTurrets => (7, 0),
            MoreSecondaries => (0, 1),
            HeavySecondaries => (1, 1),
            QuickSecondaries => (2, 1),
            SecondaryRange => (3, 1),
            TwinSecondaries => match self.kind {
                Kind::DeckGuns(4) => (6, 1),
                Kind::DeckGuns(3) => (5, 1),
                _ => (4, 1),
            },
            Armor | BattleshipPlate => (7, 1),
            Turbines | Overdrive => (0, 2),
            Pumps => (1, 2),
            Hardening => (2, 2),
            Shells => (3, 2),
            Caps => (4, 2),
            Velocity | SuperchargedShells => (5, 2),
            MoreAntiAir => (6, 2),
            HeavyAntiAir => (7, 2),
            QuickAntiAir => (0, 3),
            MoreLaunchers => (1, 3),
            MoreMissiles => (2, 3),
            MorePlanes => (3, 3),
            MoreBombs => (4, 3),
            GuidedTorpedoes => (5, 3),
            QuickTubes => (6, 3),
            LongRunningTorpedoes => (7, 3),
            TorpedoBulges => (0, 4),
            BombardLoaders => (1, 4),
            BombardShells => (2, 4),
            SearchRadar => (3, 4),
            Ciws => (4, 4),
            IceBreakingForefoot => (7, 1),
            CuttingRam => (2, 2),
        };
        let min = Vec2::new(col as f32, row as f32) * 96.;
        Rect {
            min,
            max: min + 96.,
        }
    }

    /// Ranks fitted, and the most there can be when the card has a limit.
    pub(crate) fn rank(&self) -> (u16, Option<u16>) {
        self.rank
    }

    /// Where the fitting stands in a list of what she carries: the main battery's work
    /// first, then her lighter guns, her torpedoes and aircraft, and her machinery and
    /// plate last.
    pub(crate) fn kind_order(&self) -> usize {
        match self.kind {
            Kind::Gunnery => 0,
            Kind::Ammunition => 1,
            Kind::DeckGuns(_) => 2,
            Kind::Secondaries => 3,
            Kind::AntiAir => 4,
            Kind::Torpedoes => 5,
            Kind::StrikeCraft => 6,
            Kind::Ram => 7,
            Kind::Machinery => 8,
            Kind::Protection => 9,
        }
    }

    fn rank_label(&self, card: Card) -> String {
        let (owned, cap) = self.rank;
        let rank = owned.saturating_add(card.legend().map_or(1, |(_, ranks)| ranks));
        let mut rank = cap.map_or_else(
            || format!("RANK {rank}"),
            |cap| format!("RANK {} / {cap}", rank.min(cap)),
        );
        if self.unlocks(card) {
            rank.push_str("    NEW FITTING");
        }
        rank
    }

    /// The card adds something the ship cannot do yet, rather than improving it.
    fn unlocks(&self, card: Card) -> bool {
        self.rank.0 == 0
            && matches!(
                card,
                Card::TwinSecondaries
                    | Card::SecondaryTurrets
                    | Card::GuidedTorpedoes
                    | Card::IceBreakingForefoot
                    | Card::CuttingRam
                    | Card::TripleTurrets
                    | Card::QuadTurrets
            )
    }
}

/// The most secondary gunhouses a side her deck has room for while her deck guns keep
/// theirs.
fn room_for_houses(card: Card, design: &Design, now: &Fittings) -> Option<u16> {
    Some(
        shipvivor_campaign::deck_ranks(card, design, now)
            .map_or(limits::WING_TURRETS, |room| room.min(limits::WING_TURRETS)),
    )
}

/// A deck gun's bore: in whole inches, or to the half inch.
fn bore_inches(bore: f32) -> String {
    if bore.fract() == 0. {
        format!("{bore:.0} in")
    } else {
        format!("{bore:.1} in")
    }
}

fn seconds(s: f32) -> String {
    format!("{s:.2} s")
}
fn metres(m: f32) -> String {
    format!("{m:.0} m")
}
/// Degrees per second, spelled out: the default font has no degree sign.
fn traverse(f: Fittings) -> String {
    format!("{:.0} deg/s", f.traverse())
}
fn share(part: f32) -> String {
    format!("{:.0}%", 100. * part)
}
/// The widest round a sound plate turns aside.
fn inches(calibre: f32) -> String {
    format!("{calibre} in")
}
/// The least structure a module can keep and still be held dry by the crew's pumps alone,
/// with these fittings: its leak grows with the cube of the structure lost.
fn holds_dry(f: Fittings) -> String {
    share(1. - (PUMP * f.pumping() / INFLOW).min(1.).cbrt())
}
/// Damage the first such fitting aboard takes before it fails, with these fittings.
fn strength(design: &Design, f: Fittings, part: Component, stock: Protection) -> String {
    design
        .protected(f.protection(stock))
        .strength(part)
        .map_or_else(String::new, |points| format!("{points:.0}"))
}
fn knots(f: Fittings) -> String {
    format!(
        "{:.1} kn",
        Helm::FULL_AHEAD * f.speed_factor() * KNOTS_PER_MPS
    )
}
/// How her torpedoes steer with these fittings.
fn guidance(f: Fittings) -> Guidance {
    Guidance::for_rank(f.torpedoes().guidance)
}
/// How hard a torpedo turns toward a ship, or that it runs straight.
fn steering(g: Guidance) -> String {
    if g.guided() {
        format!("{:.0} deg/s", g.turn.to_degrees())
    } else {
        "Straight".into()
    }
}
/// How far out a torpedo's seeker sees a ship, and how wide.
fn seeker(g: Guidance) -> String {
    if g.guided() {
        format!("{:.0} m, {:.0} deg", g.reach, 2. * g.cone.to_degrees())
    } else {
        "None".into()
    }
}
/// How many ships a spread is laid across.
fn targets(g: Guidance) -> String {
    match (g.fan, g.spread) {
        (false, _) => "1 ship".into(),
        (true, n) => format!("{n} ships"),
    }
}
/// The torpedo card's figures: the turn and the seeker always, then how many ships a
/// spread fans out across and how many torpedoes go in it, once those come into it.
fn guidance_stats(now: Fittings, next: Fittings) -> Vec<Stat> {
    let (g, after) = (guidance(now), guidance(next));
    let mut stats = vec![
        stat("Turn", steering(g), steering(after), Change::Gain),
        stat("Seeker", seeker(g), seeker(after), Change::Gain),
    ];
    if after.fan {
        stats.push(stat(
            "Fans out across",
            targets(g),
            targets(after),
            Change::Gain,
        ));
    }
    if after.spread != g.spread {
        stats.push(stat("Spread", g.spread, after.spread, Change::Gain));
    }
    stats
}

/// Metres out at which a card reckons what the main battery's round pierces.
const PIERCING_RANGE: f32 = 400.;
/// Inches of plate the main battery's round goes through, [`PIERCING_RANGE`] out.
pub(crate) fn piercing(f: Fittings) -> f32 {
    let round = f.round();
    round.penetration_at(PIERCING_RANGE / round.speed())
}
fn pierces(f: Fittings) -> String {
    format!("{:.1} in", piercing(f))
}
/// The heaviest plate the main battery's round opens [`PIERCING_RANGE`] out.
fn opens(f: Fittings) -> &'static str {
    [
        ArmorGrade::Capital,
        ArmorGrade::Reinforced,
        ArmorGrade::Light,
    ]
    .into_iter()
    .find(|grade| piercing(f) >= grade.inches())
    .map_or("None", ArmorGrade::label)
}
/// The piercing rows for a card that changes the main battery's round: inches of plate
/// pierced, and the heaviest grade opened once that changes.
fn piercing_stats(now: Fittings, next: Fittings) -> Vec<Stat> {
    let mut stats = vec![stat("Pierces", pierces(now), pierces(next), Change::Gain)];
    if opens(now) != opens(next) {
        stats.push(stat("Opens", opens(now), opens(next), Change::Gain));
    }
    stats
}

pub(crate) fn face(card: Card, now: Fittings, design: &Design, stock: Protection) -> Face {
    // A legendary card shows its ordinary card's figures for all the ranks it fits at
    // once, under its own name.
    if let Some((base, ranks)) = card.legend() {
        let (name, flavour) = match card {
            Card::Overdrive => (
                "Overdrive",
                "Every valve screwed down, every governor wired open. The chief engineer has stopped asking questions.",
            ),
            Card::BattleshipPlate => (
                "Battleship Plate",
                "Somebody's battleship is missing her belt. Nobody here knows anything about it.",
            ),
            Card::SuperchargedShells => (
                "Supercharged Shells",
                "Double charges, polished bores, a prayer for the breech blocks. Reach out and touch the horizon.",
            ),
            _ => (
                "Auto-Loaders",
                "A contraption of chains and rams that loads faster than the crew can say \"is that safe\".",
            ),
        };
        let mut face = face_to(base, now, now.with(card), design, stock);
        face.name = name;
        face.flavour = flavour;
        let remaining = face.rank.1.unwrap_or(u16::MAX).saturating_sub(face.rank.0);
        let ranks = ranks.min(remaining);
        let at_once = stat("Ranks at once", "", format!("x{ranks}"), Change::Gain);
        face.stats.insert(0, at_once);
        return face;
    }
    face_to(card, now, now.with(card), design, stock)
}

/// The face of an ordinary card, going from `now` to `next`.
fn face_to(card: Card, now: Fittings, next: Fittings, design: &Design, stock: Protection) -> Face {
    use Change::*;
    let (wing, wing_next) = (now.secondaries(), next.secondaries());
    let deck_guns = Kind::DeckGuns(wing_next.barrels);
    let (flak, flak_next) = (now.anti_air(), next.anti_air());
    let (craft, craft_next) = (now.strike_craft(), next.strike_craft());
    // The most ranks of a card that wants room which her deck or her plane sections
    // have room for.
    let room = |most: u16| {
        Some(shipvivor_campaign::deck_ranks(card, design, &now).map_or(most, |room| most.min(room)))
    };
    match card {
        // [`face`] dresses a legendary card as its ordinary one.
        Card::Overdrive | Card::BattleshipPlate | Card::SuperchargedShells | Card::AutoLoaders => {
            let base = card.legend().map_or(Card::Turbines, |(base, _)| base);
            face_to(base, now, next, design, stock)
        }
        // Turrets of different bores load at their own pace, so each bore aboard has
        // its own line.
        Card::Loader => Face {
            kind: Kind::Gunnery,
            name: "Quick Loaders",
            rank: (now.loader, Some(limits::LOADERS)),
            stats: quicker(bores(design, now).into_iter().map(|calibre| {
                (
                    Cow::Owned(format!("{calibre} in")),
                    now.reload_for(calibre),
                    next.reload_for(calibre),
                )
            })),
            flavour: "Drilled crews ram the next round home sooner.",
        },
        Card::Shells => Face {
            kind: Kind::Ammunition,
            name: "Larger Bore",
            rank: (
                now.shells,
                Some(
                    CALIBRES
                        .iter()
                        .rposition(|&inches| inches <= now.capacity())
                        .unwrap_or(0) as u16,
                ),
            ),
            stats: vec![
                stat(
                    "Calibre",
                    format!("{:.0} in", now.round().calibre_inches()),
                    format!("{:.0} in", next.round().calibre_inches()),
                    Gain,
                ),
                stat(
                    "Breach",
                    now.round().breach_force(),
                    next.round().breach_force(),
                    Gain,
                ),
                stat(
                    "Reload",
                    seconds(now.reload()),
                    seconds(next.reload()),
                    Cost,
                ),
                stat("Traverse", traverse(now), traverse(next), Cost),
            ]
            .into_iter()
            .chain(piercing_stats(now, next))
            .collect(),
            flavour: "A heavier shell loads and trains more slowly.",
        },
        Card::Caps => Face {
            kind: Kind::Ammunition,
            name: "Piercing Caps",
            rank: (now.caps, Some(limits::CAPS)),
            stats: piercing_stats(now, next),
            flavour: "Hardened caps drive every round through heavier plate.",
        },
        Card::Velocity => Face {
            kind: Kind::Ammunition,
            name: "Shell Velocity",
            rank: (now.velocity, Some(limits::VELOCITY)),
            stats: vec![
                stat(
                    "Speed",
                    format!("{:.0} m/s", now.round().speed()),
                    format!("{:.0} m/s", next.round().speed()),
                    Gain,
                ),
                stat(
                    "Range",
                    metres(now.round().reach()),
                    metres(next.round().reach()),
                    Gain,
                ),
            ]
            .into_iter()
            .chain(piercing_stats(now, next))
            .collect(),
            flavour: "A flatter arc, a shorter lead, a longer reach and a harder blow.",
        },
        Card::Turbines => Face {
            kind: Kind::Machinery,
            name: "Turbine Refit",
            rank: (now.turbines, Some(limits::TURBINES)),
            stats: vec![stat("Top speed", knots(now), knots(next), Gain)],
            flavour: "More steam to the shafts. Outrun what you cannot outgun.",
        },
        Card::TripleTurrets | Card::QuadTurrets => Face {
            kind: Kind::Gunnery,
            name: if card == Card::TripleTurrets {
                "Triple Turrets"
            } else {
                "Quad Turrets"
            },
            rank: (now.turrets.count().saturating_sub(2) as u16, Some(2)),
            stats: vec![stat(
                "Barrels",
                now.turrets.count(),
                next.turrets.count(),
                Gain,
            )],
            flavour: "Wider gunhouses, more barrels in every salvo.",
        },
        Card::MoreSecondaries => Face {
            kind: deck_guns,
            name: "More Deck Guns",
            rank: (now.wing_mounts, room(limits::WING_MOUNTS)),
            stats: vec![stat("Guns a side", wing.per_side, wing_next.per_side, Gain)],
            flavour: "Mounts another gun on each beam. Longer hulls have room for more.",
        },
        Card::HeavySecondaries => Face {
            kind: deck_guns,
            name: "Heavier Deck Guns",
            rank: (now.wing_shells, Some(limits::WING_SHELLS)),
            stats: {
                let mut stats = vec![stat("Damage", wing.damage, wing_next.damage, Gain)];
                if wing_next.bore > wing.bore {
                    stats.push(stat(
                        "Bore",
                        bore_inches(wing.bore),
                        bore_inches(wing_next.bore),
                        Gain,
                    ));
                }
                stats
            },
            flavour: "A heavier gun and round on every deck gun, up to three inches. They whittle a ship down; they never wreck her.",
        },
        Card::QuickSecondaries => Face {
            kind: deck_guns,
            name: "Deck Gun Loaders",
            rank: (now.wing_loaders, Some(limits::WING_LOADERS)),
            stats: quicker([("Each gun".into(), wing.reload, wing_next.reload)]),
            flavour: "Ready-use lockers beside every gun.",
        },
        Card::SecondaryRange => Face {
            kind: deck_guns,
            name: "Rangefinders",
            rank: (now.wing_range, Some(limits::WING_RANGE)),
            stats: vec![stat(
                "Reach",
                format!("{:.0} m", wing.range),
                format!("{:.0} m", wing_next.range),
                Gain,
            )],
            flavour: "The crew opens fire on boats farther out.",
        },
        Card::TwinSecondaries => Face {
            kind: deck_guns,
            name: match wing_next.barrels {
                ..=2 => "Twin Deck Guns",
                3 => "Triple Deck Guns",
                _ => "Quad Deck Guns",
            },
            rank: (now.wing_twin, Some(limits::WING_BARRELS)),
            stats: vec![stat("Barrels", wing.barrels, wing_next.barrels, Gain)],
            flavour: "Another barrel on every deck gun. They all fire together.",
        },
        Card::TrainingGear => Face {
            kind: Kind::Gunnery,
            name: "Training Gear",
            rank: (now.training_gear, Some(limits::TRAINING_GEAR)),
            stats: vec![stat("Traverse", traverse(now), traverse(next), Gain)],
            flavour: "Stronger motors swing every gunhouse onto a new bearing, and lay its guns, sooner.",
        },
        Card::Armor => {
            let (a, b) = (now.protection(stock), next.protection(stock));
            Face {
                kind: Kind::Protection,
                name: "Armor Plate",
                rank: (now.armor, Some(now.most_armor())),
                stats: vec![
                    stat("Plate", share(a.plating), share(b.plating), Gain),
                    stat("Stops", inches(a.thickness), inches(b.thickness), Gain),
                ],
                flavour: "Thicker side plating turns light shells aside and takes longer to wear through.",
            }
        }
        Card::Hardening => Face {
            kind: Kind::Protection,
            name: "Hardened Systems",
            rank: (now.hardening, Some(limits::HARDENING)),
            stats: vec![
                stat(
                    "Engine",
                    strength(design, now, Component::Engine, stock),
                    strength(design, next, Component::Engine, stock),
                    Gain,
                ),
                stat(
                    "Turret",
                    strength(design, now, Component::MainGun, stock),
                    strength(design, next, Component::MainGun, stock),
                    Gain,
                ),
            ],
            flavour: "Splinter shields and stiffer seatings. Engine, guns and gear take more before they fail.",
        },
        Card::Pumps => Face {
            kind: Kind::Machinery,
            name: "Bilge Pumps",
            rank: (now.pumps, Some(limits::PUMPS)),
            stats: vec![
                stat("Pumping", share(now.pumping()), share(next.pumping()), Gain),
                stat("Holds dry to", holds_dry(now), holds_dry(next), Gain),
            ],
            flavour: "Heavier pumps send the sea back over the side before a holed compartment floods.",
        },
        Card::MoreAntiAir => Face {
            kind: Kind::AntiAir,
            name: "More AA Guns",
            rank: (now.aa_mounts, room(limits::AA_MOUNTS)),
            stats: vec![stat("Guns", flak.mounts, flak_next.mounts, Gain)],
            flavour: "Another pair of guns in tubs raised over the deck. A longer hull has room for more.",
        },
        Card::HeavyAntiAir => Face {
            kind: Kind::AntiAir,
            name: "Heavier Flak",
            rank: (now.aa_shells, Some(limits::AA_SHELLS)),
            stats: vec![stat("Damage", flak.damage, flak_next.damage, Gain)],
            flavour: "A heavier burst tears up whatever it catches.",
        },
        Card::QuickAntiAir => Face {
            kind: Kind::AntiAir,
            name: "AA Loaders",
            rank: (now.aa_loaders, Some(limits::AA_LOADERS)),
            stats: quicker([("Each mount".into(), flak.reload, flak_next.reload)]),
            flavour: "Clips passed up hand to hand keep the guns firing.",
        },
        Card::SecondaryTurrets => {
            let (houses, houses_next) = (now.gunhouses(), next.gunhouses());
            let room = |h: &shipvivor_encounter::Gunhouses| design.deck_gun_room(h.per_side);
            Face {
                kind: Kind::Secondaries,
                // Named for the bore her class of hull carries.
                name: match now.gunhouse_bore() {
                    Some(..=4) | None => "4-inch Secondary Gunhouses",
                    Some(5..=6) => "6-inch Secondary Gunhouses",
                    Some(_) => "8-inch Secondary Gunhouses",
                },
                rank: (now.wing_turrets, room_for_houses(card, design, &now)),
                stats: vec![
                    stat(
                        "Gunhouses a side",
                        houses.per_side,
                        houses_next.per_side,
                        Gain,
                    ),
                    stat("Damage", "", houses_next.damage, Gain),
                    stat("Reach", "", metres(houses_next.range), Gain),
                    stat("Deck gun room", room(&houses), room(&houses_next), Cost),
                ],
                flavour: "An independent twin mount on each beam. Each uses two deck-gun positions.",
            }
        }
        Card::MoreLaunchers => Face {
            kind: Kind::StrikeCraft,
            name: "More Launchers",
            rank: (now.launchers, Some(limits::LAUNCHERS)),
            stats: vec![
                stat("Each rack", craft.launchers, craft_next.launchers, Gain),
                stat(
                    "Missiles",
                    craft.launchers * craft.salvo,
                    craft_next.launchers * craft_next.salvo,
                    Gain,
                ),
            ],
            flavour: "Another trainable box on every rack, each ripple-firing at the nearest raider.",
        },
        Card::MoreMissiles => Face {
            kind: Kind::StrikeCraft,
            name: "More Missiles",
            rank: (now.missiles, Some(limits::MISSILES)),
            stats: vec![
                stat("Salvo", craft.salvo, craft_next.salvo, Gain),
                stat(
                    "Damage",
                    craft.salvo as u16 * MISSILE_DAMAGE,
                    craft_next.salvo as u16 * MISSILE_DAMAGE,
                    Gain,
                ),
            ],
            flavour: "A bigger box of cells on every launcher, so each salvo carries one more missile.",
        },
        Card::MorePlanes => Face {
            kind: Kind::StrikeCraft,
            name: "More Planes",
            rank: (now.planes, room(limits::PLANES)),
            stats: vec![stat("Planes", craft.planes, craft_next.planes, Gain)],
            flavour: "Another catapult and floatplane. Each hunts the nearest raider the others are not after.",
        },
        Card::MoreBombs => Face {
            kind: Kind::StrikeCraft,
            name: "More Bombs",
            rank: (now.bombs, Some(limits::BOMBS)),
            stats: vec![
                stat("Bombs", craft.bombs, craft_next.bombs, Gain),
                stat(
                    "Stick",
                    craft.bombs as u16 * BOMB_DAMAGE,
                    craft_next.bombs as u16 * BOMB_DAMAGE,
                    Gain,
                ),
            ],
            flavour: "Every plane drops a stick across its mark instead of a single bomb.",
        },
        Card::GuidedTorpedoes => Face {
            kind: Kind::Torpedoes,
            name: "Guided Torpedoes",
            rank: (now.guidance, Some(limits::GUIDANCE)),
            stats: guidance_stats(now, next),
            flavour: match next.guidance {
                ..=1 => {
                    "A seeker in every warhead turns it onto the ship ahead late in its run. A ship that turns hard away from a long shot can still slip it."
                }
                2 => {
                    "A quicker rudder on every torpedo, so it comes round after a ship that turns."
                }
                3 => {
                    "Fire control lays each torpedo of a spread on a ship of its own, the one aimed at first. Spread the love."
                }
                _ => "Five to a spread, and a seeker that sees wider and farther.",
            },
        },
        Card::QuickTubes => Face {
            kind: Kind::Torpedoes,
            name: "Tube Drill",
            rank: (now.quick_tubes, Some(limits::QUICK_TUBES)),
            stats: quicker([(
                "Each set".into(),
                TUBE_RELOAD * now.torpedoes().reload,
                TUBE_RELOAD * next.torpedoes().reload,
            )]),
            flavour: "Spare torpedoes on trolleys beside the tubes, and a crew drilled to reload them.",
        },
        Card::TorpedoBulges => {
            let left = |f: Fittings| share(f.torpedo_share());
            Face {
                kind: Kind::Protection,
                name: "Torpedo Bulges",
                rank: (now.bulges, Some(limits::BULGES)),
                stats: vec![
                    stat("Torpedo blow", left(now), left(next), Gain),
                    stat("Sea let in", left(now), left(next), Gain),
                ],
                flavour: "Hollow blisters along her waterline. A torpedo spends itself on them before it reaches the hull.",
            }
        }
        Card::BombardLoaders => Face {
            kind: Kind::Gunnery,
            name: "Bombard Loaders",
            rank: (now.bombard_loaders, Some(limits::BOMBARD_LOADERS)),
            stats: quicker([(
                "Bombard".into(),
                now.bombard().reload,
                next.bombard().reload,
            )]),
            flavour: "A shell hoist and a crew that swings the next round in while the smoke clears.",
        },
        Card::BombardShells => Face {
            kind: Kind::Ammunition,
            name: "Bombard Shells",
            rank: (now.bombard_shells, Some(limits::BOMBARD_SHELLS)),
            stats: vec![stat(
                "Damage to works",
                now.bombard().damage,
                next.bombard().damage,
                Gain,
            )],
            flavour: "Heavier, thick-walled shells that burrow into concrete before they burst.",
        },
        Card::LongRunningTorpedoes => Face {
            kind: Kind::Torpedoes,
            name: "Long-Running Torpedoes",
            rank: (now.long_run, Some(limits::LONG_RUN)),
            stats: vec![stat(
                "Run",
                metres(TORPEDO_RANGE * now.torpedoes().run),
                metres(TORPEDO_RANGE * next.torpedoes().run),
                Gain,
            )],
            flavour: "A bigger air flask carries every torpedo farther, as fast as ever.",
        },
        Card::SuppressingFire => {
            let held = |f: Fittings, at: f32| gunnery_of(f).suppression(at);
            let line =
                |label, at| stat(label, seconds(held(now, at)), seconds(held(next, at)), Gain);
            let at = gunnery::SUPPRESSION_AT;
            Face {
                kind: Kind::Gunnery,
                name: "Suppressing Fire",
                rank: (now.suppression, Some(limits::SUPPRESSION)),
                stats: vec![
                    line("Crews held", at),
                    line("Close in", 0.5 * at),
                    line("Far out", 1.5 * at),
                ],
                flavour: "Hits interrupt enemy fire and reloads. Crews stay under cover longer at range.",
            }
        }
        Card::LongBaseRangefinders => {
            // What is left of her scatter well out, as a share of what it was.
            let left = |f: Fittings| 1. - gunnery::RANGEFINDER_CUT * f32::from(f.rangefinders);
            Face {
                kind: Kind::Gunnery,
                name: "Long-Base Rangefinders",
                rank: (now.rangefinders, Some(limits::RANGEFINDERS)),
                stats: vec![
                    stat("Scatter far out", share(left(now)), share(left(next)), Gain),
                    stat("Beyond", "", metres(0.5 * next.round().reach()), New),
                ],
                flavour: "A rangefinder as wide as her beam reads the far fall of shot to the yard, and her salvos close up at long range.",
            }
        }
        Card::PlungingFire => {
            let far = gunnery::PLUNGE_RANGE + 1.;
            let (harder, deeper) = gunnery_of(now).plunge(far);
            let (harder_next, deeper_next) = gunnery_of(next).plunge(far);
            let pierce = |deeper: f32| format!("+{:.0}%", 100. * (deeper - 1.));
            Face {
                kind: Kind::Gunnery,
                name: "Plunging Fire",
                rank: (now.plunging, Some(limits::PLUNGING)),
                stats: vec![
                    stat("Plunges beyond", "", metres(gunnery::PLUNGE_RANGE), New),
                    stat(
                        "Extra damage",
                        format!("+{harder}"),
                        format!("+{harder_next}"),
                        Gain,
                    ),
                    stat("Extra pierce", pierce(deeper), pierce(deeper_next), Gain),
                ],
                flavour: "Laid high, her far rounds come down steep through the deck, where the plate is thinnest.",
            }
        }
        Card::SearchRadar => {
            // The chart is drawn 2400 m across at the stock span.
            let chart = |f: Fittings| metres(1200. * f.chart_span());
            let (name, flavour) = match next.radar {
                ..=1 => (
                    "Search Radar",
                    "A rectangular aerial sweeps from the masthead. Distant contacts appear on the chart and the AA opens fire sooner.",
                ),
                2 => (
                    "Air Search Radar",
                    "A broader, curved aerial turns above the mast, picking up aircraft farther out.",
                ),
                _ => (
                    "Phased-Array Radar",
                    "Four fixed panels watch every bearing from the bridge roof while the air-search aerial turns overhead.",
                ),
            };
            Face {
                kind: Kind::AntiAir,
                name,
                rank: (now.radar, Some(limits::RADAR)),
                stats: vec![
                    stat("Chart reach", chart(now), chart(next), Gain),
                    stat(
                        "AA reach",
                        metres(flak.range),
                        metres(flak_next.range),
                        Gain,
                    ),
                ],
                flavour,
            }
        }
        Card::IceBreakingForefoot => {
            let top = design.top_speed() * now.speed_factor();
            let (a, b) = (ram_stem(now.ram, top), ram_stem(next.ram, top));
            // The biggest berg she breaks in one ram at full ahead.
            let berg = |stem: shipvivor_shipyard::Stem| {
                format!("{:.0} m", shipvivor_encounter::berg_broken_at(top) * stem.ice)
            };
            Face {
                kind: Kind::Ram,
                name: "Ice-Breaking Forefoot",
                rank: (now.ram.min(1), Some(1)),
                stats: vec![
                    stat("Breaks bergs to", berg(a), berg(b), Gain),
                    stat("Hurt by ice", "Yes", "No", Gain),
                    stat("Way lost to ice", share(a.ice_way), share(b.ice_way), Gain),
                ],
                flavour: "A thick, raked forefoot of hardened steel rides up onto the ice and breaks it under her weight.",
            }
        }
        Card::CuttingRam => Face {
            kind: Kind::Ram,
            name: "Cutting Ram",
            rank: (now.ram.saturating_sub(1).min(1), Some(1)),
            stats: vec![
                stat(
                    "Cuts in two from",
                    "",
                    format!(
                        "{:.0} kn",
                        CUTTING_PACE * design.top_speed() * now.speed_factor() * KNOTS_PER_MPS
                    ),
                    New,
                ),
                stat("Ships it cuts", "", "No heavier", New),
                stat(
                    "Heavier ships lose",
                    "",
                    share(shipvivor_encounter::RAM_HEAVY_SHARE),
                    New,
                ),
                stat(
                    "Flagships lose",
                    "",
                    share(shipvivor_encounter::RAM_BOSS_SHARE),
                    New,
                ),
            ],
            flavour: "A knife-edged stem on a keel built to take it. At full ahead she goes clean through a ship and out the other side.",
        },
        Card::Ciws => Face {
            kind: Kind::AntiAir,
            name: "Close-In Weapon Systems",
            rank: (now.ciws, Some(limits::CIWS)),
            stats: vec![
                stat(
                    "Rounds a second",
                    format!("{:.1}", 1. / flak.reload),
                    format!("{:.0}", 1. / flak_next.reload),
                    Gain,
                ),
                stat("Reach", metres(flak.range), metres(flak_next.range), Gain),
            ],
            flavour: "Radar-laid gatlings take the pom-poms' place. A burst saws an aircraft apart before it lines up its run.",
        },
    }
}

/// The cruiser's gunnery cards as `f` fits them, on a stock crew's scatter.
fn gunnery_of(f: Fittings) -> FireControl {
    FireControl {
        rangefinders: f.rangefinders,
        suppression: f.suppression,
        plunging: f.plunging,
        ..FireControl::STOCK
    }
}

/// The card currently dealt into slot `slot`, easing in and lifting under the cursor.
#[derive(Component)]
pub struct Dealt {
    slot: usize,
    side: f32,
    age: f32,
    lift: f32,
}
impl Dealt {
    /// How far the card has come in, from 0 still in the deck to 1 landed.
    fn progress(&self) -> f32 {
        ((self.age - self.slot as f32 * STAGGER) / DEAL).clamp(0., 1.)
    }
    /// A card takes a click only once it has landed, not while it sweeps in under the pointer.
    fn landed(&self) -> bool {
        self.progress() >= 1.
    }
}

/// The row a hand is dealt into. Once its layout holds still, the pointer is moved to
/// just under the cards, so a click still meant for the guns lands on none of them.
#[derive(Component, Default)]
pub struct Hand {
    /// Where the pointer goes, as measured last frame, in physical pixels.
    settling: Option<Vec2>,
    parked: bool,
    hovered: Option<Entity>,
    selected: Option<Selection>,
}

#[derive(Component)]
pub struct HandHeading;

#[derive(Component)]
pub struct InstallCaption(Card);

struct Selection {
    card: Card,
    start: UiTransform,
    elapsed: f32,
    opacity: f32,
}

fn mix(a: Color, b: Color, t: f32) -> Color {
    a.mix(&b, t)
}
fn navy() -> Color {
    Color::srgb_u8(12, 28, 38)
}
fn ink() -> Color {
    Color::srgb_u8(236, 240, 226)
}

fn text(
    cmd: &mut Commands,
    parent: Entity,
    s: impl Into<String>,
    size: f32,
    color: Color,
) -> Entity {
    cmd.spawn((
        Text::new(s.into()),
        TextFont::from_font_size(size),
        TextColor(color),
        ChildOf(parent),
    ))
    .id()
}

/// Rarity marks beside the grade in a card’s footer.
#[derive(Component)]
pub struct Gem;
impl Gem {
    pub(crate) fn count(rarity: Rarity) -> usize {
        1 + Rarity::ALL.iter().position(|&r| r == rarity).unwrap_or(0)
    }
    pub(crate) fn color(rarity: Rarity) -> Color {
        match rarity {
            Rarity::Common => Color::srgb_u8(196, 204, 208),
            Rarity::Uncommon => Color::srgb_u8(159, 201, 154),
            Rarity::Rare => Color::srgb_u8(152, 192, 230),
            Rarity::Epic => Color::srgb_u8(199, 169, 228),
            Rarity::Legendary => Color::srgb_u8(245, 189, 100),
        }
    }
}

/// The card table sits directly over the paused sea.
pub fn hand(
    cmd: &mut Commands,
    parent: Entity,
    run: &Run,
    art: &Insignia,
    frames: &mut Assets<Frame>,
) {
    cmd.entity(parent)
        .insert(BackgroundGradient::from(LinearGradient::to_bottom(vec![
            ColorStop::auto(Color::srgba_u8(8, 20, 26, 210)),
            ColorStop::auto(Color::srgba_u8(9, 22, 28, 239)),
        ])));
    let table = group(
        cmd,
        parent,
        Node {
            width: px(WIDTH * 3. + 28.),
            flex_direction: FlexDirection::Column,
            ..default()
        },
    );
    let brass = Color::srgb_u8(232, 193, 128);
    let masthead = group(
        cmd,
        table,
        Node {
            justify_content: JustifyContent::SpaceBetween,
            padding: UiRect::bottom(px(9)),
            border: UiRect::bottom(px(1)),
            ..default()
        },
    );
    cmd.entity(masthead)
        .insert((HandHeading, BorderColor::all(brass.with_alpha(0.55))));
    text(
        cmd,
        masthead,
        run.stage.mission().name.to_uppercase(),
        14.,
        brass,
    );
    text(cmd, masthead, format!("LEVEL {:02}", run.level), 14., brass);
    let header = group(
        cmd,
        table,
        Node {
            align_items: AlignItems::Baseline,
            justify_content: JustifyContent::SpaceBetween,
            margin: UiRect::vertical(px(12)),
            ..default()
        },
    );
    cmd.entity(header).insert(HandHeading);
    let title = if run.perk() == shipvivor_campaign::Perk::FreeFitting && run.elapsed == 0. {
        "Dockyard fitting"
    } else {
        "Field refit"
    };
    display(cmd, header, title, 48., ink(), art);
    text(
        cmd,
        header,
        "Choose one fitting to keep for this run.",
        16.,
        ink(),
    );
    let row = group(
        cmd,
        table,
        Node {
            justify_content: JustifyContent::Center,
            padding: UiRect::vertical(px(37)),
            ..default()
        },
    );
    cmd.entity(row).insert(Hand::default());
    let offers = run.offers();
    let middle = (offers.len() as f32 - 1.) * 0.5;
    for (slot, card) in offers.into_iter().enumerate() {
        let face = face(card, run.fittings, run.ship.design(), run.hull.protection());
        let dealt = Dealt {
            slot,
            side: slot as f32 - middle,
            age: 0.,
            lift: 0.,
        };
        let frame = frames.add(Frame {
            rim: Color::srgb_u8(157, 137, 98).to_linear(),
        });
        spawn_card(
            cmd,
            row,
            dealt,
            face,
            card,
            run.fittings.rarity(card),
            art,
            frame,
        );
    }
}

fn group(cmd: &mut Commands, parent: Entity, node: Node) -> Entity {
    cmd.spawn((node, ChildOf(parent))).id()
}

fn display(
    cmd: &mut Commands,
    parent: Entity,
    words: &str,
    size: f32,
    color: Color,
    art: &Insignia,
) -> Entity {
    let label = text(cmd, parent, words, size, color);
    cmd.entity(label).insert(TextFont {
        font: art.display_face.clone().into(),
        font_size: size.into(),
        ..default()
    });
    label
}

fn spawn_card(
    cmd: &mut Commands,
    row: Entity,
    dealt: Dealt,
    face: Face,
    card: Card,
    rarity: Option<Rarity>,
    art: &Insignia,
    frame: Handle<Frame>,
) {
    let slot = dealt.slot;
    let legendary = rarity == Some(Rarity::Legendary);
    let (paper, print, muted, title, rule) = if legendary {
        (
            Color::srgb_u8(22, 44, 48),
            ink(),
            Color::srgb_u8(200, 210, 196),
            Color::srgb_u8(255, 222, 152),
            Color::srgb_u8(104, 102, 77),
        )
    } else {
        let print = Color::srgb_u8(28, 43, 45);
        (
            Color::srgb_u8(235, 229, 211),
            print,
            Color::srgb_u8(71, 83, 81),
            print,
            Color::srgb_u8(181, 184, 170),
        )
    };
    let root = group(
        cmd,
        row,
        Node {
            width: px(WIDTH),
            min_height: px(452),
            flex_direction: FlexDirection::Column,
            border_radius: BorderRadius::all(px(5)),
            padding: UiRect::all(px(6)),
            ..default()
        },
    );
    cmd.entity(root).insert((
        Action::Card(card),
        RelativeCursorPosition::default(),
        ZIndex(slot as i32),
        dealt,
        MaterialNode(frame),
        BoxShadow::new(Color::BLACK.with_alpha(0.42), px(0), px(5), px(0), px(12)),
        Visibility::Hidden,
    ));

    let plate = group(
        cmd,
        root,
        Node {
            width: percent(100),
            height: px(158),
            flex_shrink: 0.,
            align_items: AlignItems::FlexEnd,
            ..default()
        },
    );
    let (image, rect) = match face.plate(card) {
        Plate::Sheet(rect) => (art.refit_plates.clone(), Some(rect)),
        Plate::BilgePump => (art.bilge_pump.clone(), None),
        Plate::DeckGunMount(rect) => (art.deck_gun_mounts.clone(), Some(rect)),
    };
    cmd.entity(plate).insert(ImageNode {
        image,
        rect,
        image_mode: NodeImageMode::Stretch,
        ..default()
    });
    let tab = group(
        cmd,
        plate,
        Node {
            padding: UiRect::axes(px(9), px(3)),
            align_items: AlignItems::Center,
            column_gap: px(7),
            ..default()
        },
    );
    cmd.entity(tab).insert(BackgroundColor(navy()));
    cmd.spawn((
        ImageNode {
            image: art.fitting_icons.clone(),
            rect: Some(face.icon_rect(card)),
            ..default()
        },
        Node {
            width: px(24),
            height: px(24),
            flex_shrink: 0.,
            ..default()
        },
        ChildOf(tab),
    ));
    text(cmd, tab, face.kind.label(), 12., ink());

    let body = group(
        cmd,
        root,
        Node {
            flex_direction: FlexDirection::Column,
            flex_grow: 1.,
            padding: UiRect::new(px(15), px(26), px(14), px(14)),
            ..default()
        },
    );
    cmd.entity(body).insert(BackgroundColor(paper));
    text(cmd, body, face.rank_label(card), 12., muted);
    display(cmd, body, face.name, 26., title, art);
    let note = text(cmd, body, face.flavour, 14., muted);
    cmd.entity(note).insert(Node {
        margin: UiRect::new(px(0), px(0), px(5), px(14)),
        ..default()
    });

    let stats = group(
        cmd,
        body,
        Node {
            flex_direction: FlexDirection::Column,
            margin: UiRect::top(Val::Auto),
            ..default()
        },
    );
    for (index, s) in face.stats.iter().enumerate() {
        // A legend's first figure is the number of ranks this installation grants.
        if legendary && index == 0 {
            let band = group(
                cmd,
                stats,
                Node {
                    padding: UiRect::axes(px(8), px(2)),
                    margin: UiRect::bottom(px(3)),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::SpaceBetween,
                    ..default()
                },
            );
            cmd.entity(band)
                .insert(BackgroundColor(Color::srgb_u8(229, 194, 128)));
            text(cmd, band, s.label.as_ref(), 14., navy());
            display(cmd, band, &s.after, 19., navy(), art);
            continue;
        }
        let line = group(
            cmd,
            stats,
            Node {
                border: UiRect::top(px(1)),
                flex_wrap: FlexWrap::Wrap,
                padding: UiRect::vertical(px(3)),
                align_items: AlignItems::Baseline,
                justify_content: JustifyContent::SpaceBetween,
                column_gap: px(6),
                ..default()
            },
        );
        cmd.entity(line).insert(BorderColor::all(rule));
        text(cmd, line, s.label.as_ref(), 14., print);
        let values = group(
            cmd,
            line,
            Node {
                align_items: AlignItems::Baseline,
                column_gap: px(5),
                flex_shrink: 0.,
                margin: UiRect::left(Val::Auto),
                justify_content: JustifyContent::FlexEnd,
                ..default()
            },
        );
        if !s.before.is_empty() {
            text(cmd, values, format!("{}  >", s.before), 13., muted);
        }
        let change = match (legendary, s.change) {
            (true, change) => change.color(),
            (false, Change::Gain) => Color::srgb_u8(28, 93, 80),
            (false, Change::Cost) => Color::srgb_u8(148, 57, 43),
            (false, Change::New) => Color::srgb_u8(119, 81, 31),
        };
        display(cmd, values, &s.after, 17., change, art);
    }

    let foot = group(
        cmd,
        root,
        Node {
            padding: UiRect::new(px(12), px(29), px(4), px(4)),
            border: UiRect::top(px(2)),
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            ..default()
        },
    );
    cmd.entity(foot).insert((
        BackgroundColor(navy()),
        BorderColor::all(Color::srgb_u8(177, 153, 103)),
    ));
    let grade = group(
        cmd,
        foot,
        Node {
            align_items: AlignItems::Center,
            column_gap: px(3),
            ..default()
        },
    );
    if let Some(rarity) = rarity {
        let color = Gem::color(rarity);
        for _ in 0..Gem::count(rarity) {
            cmd.spawn((
                Gem,
                Node {
                    width: px(3),
                    height: px(10),
                    ..default()
                },
                BackgroundColor(color),
                ChildOf(grade),
            ));
        }
        let label = text(cmd, grade, rarity.name().to_uppercase(), 12., color);
        cmd.entity(label).insert(Node {
            margin: UiRect::left(px(4)),
            ..default()
        });
    }
    let install = display(cmd, foot, "Install", 15., ink(), art);
    cmd.entity(install).insert((
        InstallCaption(card),
        Node {
            padding: UiRect::axes(px(7), px(3)),
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(2)),
            ..default()
        },
        BackgroundColor(Color::NONE),
        BorderColor::all(Color::NONE),
    ));

    let key = group(
        cmd,
        plate,
        Node {
            position_type: PositionType::Absolute,
            top: px(8),
            left: px(8),
            width: px(26),
            height: px(29),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            border: UiRect::all(px(1)),
            ..default()
        },
    );
    cmd.entity(key).insert((
        BackgroundColor(navy()),
        BorderColor::all(Color::srgb_u8(219, 192, 137)),
    ));
    display(cmd, key, &(slot + 1).to_string(), 18., ink(), art);
    if legendary {
        // Source pixels at 3x. The anchor and corner castings keep their proportions
        // while the side rails stretch to fit the ship's stat rows.
        cmd.spawn((
            ImageNode {
                image: art.legendary_frame.clone(),
                image_mode: NodeImageMode::Sliced(TextureSlicer {
                    border: [150., 150., 138., 81.].into(),
                    ..default()
                }),
                ..default()
            },
            Node {
                position_type: PositionType::Absolute,
                top: px(1.5),
                bottom: px(1.5),
                left: px(1.5),
                right: px(1.5),
                ..default()
            },
            bevy::ui::FocusPolicy::Pass,
            ChildOf(root),
        ));
    }
}

/// Resolve the visible card at an overlap. The same hit drives the lift and the click.
/// Keep the campaign in Refit until the chosen card has reached the middle.
pub fn choose(
    In(action): In<Option<Action>>,
    time: Res<Time>,
    run: Res<crate::state::Campaign>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut hands: Query<&mut Hand>,
    mut captions: Query<(
        &InstallCaption,
        &mut Text,
        &mut TextColor,
        &mut BackgroundColor,
        &mut BorderColor,
    )>,
    cards: Query<(
        Entity,
        &Dealt,
        &Action,
        &RelativeCursorPosition,
        &ComputedStackIndex,
        &UiTransform,
    )>,
) -> Option<Action> {
    if run.screen() != crate::state::Screen::Refit {
        return action;
    }
    let Ok(mut hand) = hands.single_mut() else {
        return action;
    };
    if let Some(selection) = &mut hand.selected {
        let previous = selection.elapsed;
        selection.elapsed += time.delta_secs();
        return (previous < FINISH && selection.elapsed >= FINISH)
            .then_some(Action::Card(selection.card));
    }
    let hit = cards
        .iter()
        .filter(|(_, _, _, cursor, _, _)| cursor.cursor_over())
        .max_by_key(|(_, _, _, _, stack, _)| stack.0)
        .filter(|(_, dealt, ..)| dealt.landed());
    // When the card lifts off a stationary pointer at its lower edge, keep it up
    // until the pointer leaves the little space under it or enters another card.
    hand.hovered = hit.map(|(entity, ..)| entity).or_else(|| {
        let entity = hand.hovered?;
        let (_, _, _, cursor, _, _) = cards.get(entity).ok()?;
        let point = cursor.normalized?;
        (point.x.abs() < 0.51 && (0.49..0.57).contains(&point.y)).then_some(entity)
    });
    let picked = if mouse.just_pressed(MouseButton::Left) {
        hit.map(|(_, _, action, ..)| *action).or(action)
    } else {
        action
    };
    let focus = picked.or_else(|| {
        hand.hovered
            .and_then(|entity| cards.get(entity).ok())
            .map(|(_, _, action, ..)| *action)
    });
    for (caption, mut label, mut text, mut fill, mut border) in &mut captions {
        let lit = focus == Some(Action::Card(caption.0));
        text.set_if_neq(TextColor(if lit {
            Color::srgb_u8(255, 233, 168)
        } else {
            ink()
        }));
        fill.set_if_neq(BackgroundColor(if lit {
            Color::srgb_u8(82, 60, 27)
        } else {
            Color::NONE
        }));
        border.set_if_neq(BorderColor::all(if lit {
            Color::srgb_u8(235, 192, 111)
        } else {
            Color::NONE
        }));
        if picked == Some(Action::Card(caption.0)) {
            label.0 = "Selected".into();
        }
    }
    let Some(Action::Card(card)) = picked else {
        return picked;
    };
    let start = cards
        .iter()
        .find(|(_, _, action, ..)| **action == Action::Card(card))
        .map_or(UiTransform::IDENTITY, |(.., pose)| *pose);
    hand.selected = Some(Selection {
        card,
        start,
        elapsed: 0.,
        opacity: 1.,
    });
    None
}

pub fn animate(
    time: Res<Time>,
    window: Single<&Window>,
    mut frames: ResMut<Assets<Frame>>,
    hands: Query<(&Hand, &ComputedNode, &UiGlobalTransform)>,
    mut cards: Query<(
        Entity,
        &mut Dealt,
        &Action,
        &mut UiTransform,
        &MaterialNode<Frame>,
        &mut Visibility,
        &mut ZIndex,
    )>,
) {
    let Ok((hand, row, place)) = hands.single() else {
        return;
    };
    let dt = time.delta_secs();
    for (entity, mut card, action, mut pose, frame, mut shown, mut layer) in &mut cards {
        let side = card.side;
        if let Some(selection) = &hand.selected {
            if *action == Action::Card(selection.card) {
                *shown = Visibility::Inherited;
                layer.0 = 20;
                let t = (selection.elapsed / ROLL).min(1.);
                let ease = 1. - (1. - t).powi(3);
                let arc = (std::f32::consts::PI * t).sin();
                let start = selection.start;
                let Val2 {
                    x: Val::Px(x),
                    y: Val::Px(y),
                } = start.translation
                else {
                    continue;
                };
                let center_y = (window.physical_height() as f32 * 0.5 - place.translation.y)
                    * row.inverse_scale_factor();
                pose.translation = Val2::px(
                    x.lerp(-side * WIDTH, ease),
                    y.lerp(center_y, ease) - 12. * arc,
                );
                let roll = if side == 0. { 1. } else { -side };
                pose.rotation =
                    Rot2::degrees(start.rotation.as_degrees() * (1. - ease) + roll * 8. * arc);
                pose.scale = start.scale.lerp(Vec2::splat(1.045), ease);
                tint_frame(&mut frames, frame, Color::srgb_u8(250, 218, 157));
            } else {
                let opacity = (1. - selection.elapsed / FADE).max(0.);
                if let Some(mat) = frames.get(frame)
                    && mat.rim.alpha != opacity
                {
                    frames.get_mut(frame).unwrap().rim.alpha = opacity;
                }
            }
            continue;
        }
        card.age += dt;
        let t = card.progress();
        if t > 0. {
            shown.set_if_neq(Visibility::Inherited);
        }
        let hover = hand.hovered == Some(entity);
        let wanted = if hover { 1. } else { 0. };
        card.lift += (wanted - card.lift) * (1. - (-24. * dt).exp());
        let lift = card.lift;
        let deal = (1. - t).powi(3);
        pose.translation = Val2::px(
            -side * (6. + 62. * deal),
            side.abs() * 19. + 25. * deal - 25. * lift,
        );
        pose.rotation = Rot2::degrees(side * (6.5 + 4. * deal) * (1. - 0.76 * lift));
        pose.scale = Vec2::splat(1. + 0.025 * lift);
        layer.0 = if hover { 10 } else { card.slot as i32 };
        tint_frame(
            &mut frames,
            frame,
            mix(
                Color::srgb_u8(157, 137, 98),
                Color::srgb_u8(250, 218, 157),
                lift,
            ),
        );
    }
}

fn tint_frame(frames: &mut Assets<Frame>, frame: &MaterialNode<Frame>, color: Color) {
    let rim = color.to_linear();
    if let Some(mat) = frames.get(frame)
        && mat.rim != rim
    {
        frames.get_mut(frame).unwrap().rim = rim;
    }
}

/// Bevy draws UI descendants individually. Attenuate all their inks, including
/// the artwork and shadow, by the same fraction of the previous frame's opacity.
pub fn fade(
    mut hands: Query<&mut Hand>,
    cards: Query<(Entity, &Action), With<Dealt>>,
    headings: Query<Entity, With<HandHeading>>,
    children: Query<&Children>,
    mut paint: Query<(
        Option<&mut BackgroundColor>,
        Option<&mut BorderColor>,
        Option<&mut TextColor>,
        Option<&mut ImageNode>,
        Option<&mut BoxShadow>,
    )>,
) {
    let Ok(mut hand) = hands.single_mut() else {
        return;
    };
    let Some(selection) = &mut hand.selected else {
        return;
    };
    let opacity = (1. - selection.elapsed / FADE).max(0.);
    if opacity >= selection.opacity {
        return;
    }
    let factor = opacity / selection.opacity;
    selection.opacity = opacity;
    let dim = |color: &mut Color| {
        color.set_alpha(color.alpha() * factor);
    };
    let discarded = cards
        .iter()
        .filter_map(|(id, action)| (*action != Action::Card(selection.card)).then_some(id));
    for root in discarded.chain(headings.iter()) {
        for entity in std::iter::once(root).chain(children.iter_descendants(root)) {
            let Ok((bg, border, text, image, shadow)) = paint.get_mut(entity) else {
                continue;
            };
            if let Some(mut bg) = bg {
                dim(&mut bg.0);
            }
            if let Some(mut border) = border {
                dim(&mut border.top);
                dim(&mut border.right);
                dim(&mut border.bottom);
                dim(&mut border.left);
            }
            if let Some(mut text) = text {
                dim(&mut text.0);
            }
            if let Some(mut image) = image {
                dim(&mut image.color);
            }
            if let Some(mut shadow) = shadow {
                for layer in &mut shadow.0 {
                    dim(&mut layer.color);
                }
            }
        }
    }
}

/// Move the pointer to just under a freshly dealt hand, clear of every card, so the captain
/// has to move up onto the one they want. It waits until the row has held still for a
/// frame, the pointer is free and the window has focus, so it never takes a pointer that
/// is working somewhere else.
pub fn park_pointer(
    mut window: Single<(&mut Window, &CursorOptions)>,
    mut hands: Query<(&mut Hand, &ComputedNode, &UiGlobalTransform)>,
) {
    let (window, cursor) = &mut *window;
    if !window.focused || cursor.grab_mode != CursorGrabMode::None {
        return;
    }
    for (mut hand, row, place) in &mut hands {
        if hand.parked || row.size().y <= 0. {
            continue;
        }
        // Layout works in physical pixels. The cards end at the row's bottom padding.
        let below = 0.5 * row.size().y - row.padding.max_inset.y;
        let spot = place.translation + Vec2::Y * (below + PARK_GAP / row.inverse_scale_factor());
        if hand.settling != Some(spot) {
            hand.settling = Some(spot);
            continue;
        }
        hand.parked = true;
        let edge = window.physical_size().as_vec2() - 1.;
        window.set_physical_cursor_position(Some(spot.clamp(Vec2::ZERO, edge).as_dvec2()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shipvivor_shipyard::Gunhouse;

    #[test]
    fn armor_card_shows_the_plating_of_the_ship_being_refitted() {
        use shipvivor_campaign::StartingHull::{HeavyDestroyer, LightCruiser};
        for (hull, expected) in [
            (LightCruiser, ["0.75 in", "1.125 in"]),
            (HeavyDestroyer, ["1.5 in", "1.875 in"]),
        ] {
            let card = face(
                Card::Armor,
                hull.fittings(),
                &hull.design(),
                hull.protection(),
            );
            let stops = &card.stats[1];
            assert_eq!([stops.before.as_str(), stops.after.as_str()], expected);
        }
    }

    #[test]
    fn legendary_armor_shows_the_ranks_that_fit_this_hull() {
        let mut fitted = Fittings::default();
        let cap = fitted.beam.most_armor();
        fitted.armor = cap - 1;
        let card = Card::BattleshipPlate;
        let offer = face(card, fitted, &Design::breakwater(), Protection::BREAKWATER);
        assert_eq!(offer.stats[0].after, "x1");
        assert_eq!(offer.rank_label(card), format!("RANK {cap} / {cap}"));
    }

    #[test]
    fn deck_gun_cards_picture_the_barrels_after_installation() {
        let design = Design::breakwater();
        let mut fitted = Fittings::default();
        let upgrade = Card::TwinSecondaries;
        let loaders = Card::QuickSecondaries;
        let loading_tray = face(loaders, fitted, &design, Protection::BREAKWATER).plate(loaders);
        for (row, name) in ["Twin Deck Guns", "Triple Deck Guns", "Quad Deck Guns"]
            .into_iter()
            .enumerate()
        {
            let offered = face(upgrade, fitted, &design, Protection::BREAKWATER);
            assert_eq!(offered.name, name);
            assert_eq!(offered.stats[0].after, (row + 2).to_string());
            let left = (4 + row) as f32 * 96.;
            assert_eq!(
                offered.icon_rect(upgrade),
                Rect::new(left, 96., left + 96., 192.)
            );
            fitted = fitted.with(upgrade);
            let top = row as f32 * 384.;
            let expected = Rect::new(0., top, 768., top + 384.);
            assert_eq!(offered.plate(upgrade), Plate::DeckGunMount(expected));
            assert_eq!(
                face(loaders, fitted, &design, Protection::BREAKWATER).plate(loaders),
                loading_tray
            );
        }
    }

    #[test]
    fn a_loader_card_shows_its_share_and_the_time_for_each_bore_aboard() {
        let mut design = Design::breakwater();
        let at = design.gun_stations()[0].berth.module;
        let house = design.modules()[at].gunhouse;
        design.rearm(at, Gunhouse { bore: 6, ..house }).unwrap();
        let now = Fittings {
            loader: 1,
            ..Fittings::default()
        };
        let figures = |card| {
            face(card, now, &design, Protection::BREAKWATER)
                .stats
                .iter()
                .map(|s| (s.label.to_string(), s.before.clone(), s.after.clone()))
                .collect::<Vec<_>>()
        };
        let next = now.with(Card::Loader);
        let time = |f: Fittings, inches| seconds(f.reload_for(inches));
        let row = |inches| {
            (
                format!("{inches} in"),
                time(now, inches),
                time(next, inches),
            )
        };
        assert_eq!(
            figures(Card::Loader),
            [
                ("Fire rate".into(), String::new(), "+16%".into()),
                row(4),
                row(6),
            ]
        );
        // Each bore loads at its own pace, and every one gets the same share off.
        assert!(now.reload_for(6) > now.reload_for(4));
        for inches in [4, 6] {
            let share = next.reload_for(inches) / now.reload_for(inches);
            let expected = shipvivor_campaign::drilled(2) / shipvivor_campaign::drilled(1);
            assert!((share - expected).abs() < 1e-4);
        }
        // The close-range loaders read the same way, for their one gun.
        let wing = figures(Card::QuickSecondaries);
        assert_eq!(wing[0].2, "+16%");
        assert_eq!(wing[1].0, "Each gun");
    }

    #[test]
    fn torpedo_cards_show_what_each_rank_brings() {
        let design = Design::heavy_destroyer();
        let figures = |card, now: Fittings| {
            face(card, now, &design, Protection::BREAKWATER)
                .stats
                .iter()
                .map(|s| (s.label.to_string(), s.before.clone(), s.after.clone()))
                .collect::<Vec<_>>()
        };
        let row = |label: &str, before: &str, after: &str| {
            (label.to_string(), before.to_string(), after.to_string())
        };
        let mut now = Fittings::default();
        let guided = |now| figures(Card::GuidedTorpedoes, now);
        assert_eq!(
            guided(now),
            [
                row("Turn", "Straight", "6 deg/s"),
                row("Seeker", "None", "120 m, 50 deg"),
            ]
        );
        now.guidance = 1;
        assert_eq!(guided(now)[0], row("Turn", "6 deg/s", "14 deg/s"));
        now.guidance = 2;
        assert_eq!(guided(now)[2], row("Fans out across", "1 ship", "3 ships"));
        now.guidance = 3;
        assert_eq!(
            guided(now)[1..],
            [
                row("Seeker", "120 m, 50 deg", "220 m, 80 deg"),
                row("Fans out across", "3 ships", "5 ships"),
                row("Spread", "3", "5"),
            ]
        );
        let now = Fittings::default();
        assert_eq!(
            figures(Card::QuickTubes, now),
            [
                row("Fire rate", "", "+16%"),
                row("Each set", "14.00 s", "12.07 s")
            ]
        );
        assert_eq!(
            figures(Card::LongRunningTorpedoes, now),
            [row("Run", "420 m", "588 m")]
        );
    }
}
