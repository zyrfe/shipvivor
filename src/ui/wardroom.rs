//! The officer hand dealt on the after-action report when a career run ends.
use super::*;
use crate::career::CareerBook;
use crate::crew_book::CrewBook;
use shipvivor_campaign::Career;
use shipvivor_campaign::crew::{Officer, Skill, Wardroom};

/// The leader hand's own root on the after-action report.
#[derive(Component)]
pub(crate) struct HandRoot;
/// The place the report keeps for the hand, front and centre above the ways on.
#[derive(Component)]
pub(crate) struct HandSlot;

/// How wide an officer card stands in the hand, three abreast across the report.
const HAND_CARD: f32 = 300.;

/// The career of the captain who commanded the run on show, if that run dealt it a hand,
/// waiting or taken.
fn dealt<'a>(run: &Campaign, book: &'a CareerBook) -> Option<&'a Career> {
    let id = &run.captain.as_ref()?.id;
    book.roster.get(id).filter(|career| {
        career
            .hand
            .as_ref()
            .is_some_and(|hand| hand.seed == run.seed && !hand.cards.is_empty())
    })
}

/// Draw the run's leader hand in the middle of the after-action report, in the slot it
/// keeps for it: the cards to choose from abreast while it waits, then the one chosen, so
/// the pick reads as made. Goes with the report.
pub fn draw_hand(
    mut cmd: Commands,
    run: Res<Campaign>,
    book: Res<CareerBook>,
    crew: Res<CrewBook>,
    art: Option<Res<crate::insignia::Insignia>>,
    roots: Query<Entity, With<HandRoot>>,
    slots: Query<Entity, With<HandSlot>>,
    mut last: Local<Option<(u32, bool, Entity)>>,
) {
    let report = matches!(run.screen(), Screen::Won(_) | Screen::Lost);
    let career = dealt(&run, &book).filter(|_| report);
    // A rebuilt report keeps a new slot, and the hand goes into it afresh.
    let slot = slots.iter().next();
    let key = career
        .zip(slot)
        .map(|(_, slot)| (book.revision, run.is_exercise(), slot));
    if *last == key && !crew.is_changed() {
        return;
    }
    *last = key;
    for root in &roots {
        cmd.entity(root).try_despawn();
    }
    let (Some(career), Some(art), Some(slot)) = (career, art, slot) else {
        return;
    };
    let wardroom = &crew.wardroom;
    let Some(dealt) = career.hand.as_ref() else {
        return;
    };
    // Ruled off from the report's figures above it.
    let root = cmd
        .spawn((
            HandRoot,
            Node {
                padding: UiRect::top(px(14)),
                border: UiRect::top(px(1)),
                align_items: AlignItems::Center,
                ..column(8.)
            },
            BorderColor::all(trim()),
            ChildOf(slot),
        ))
        .id();
    // The cards side by side, each as wide as the others.
    let row = |cmd: &mut Commands| {
        cmd.spawn((
            Node {
                column_gap: px(14),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Stretch,
                margin: UiRect::top(px(4)),
                ..default()
            },
            ChildOf(root),
        ))
        .id()
    };
    let size = |cmd: &mut Commands, card: Entity| {
        cmd.entity(card).entry::<Node>().and_modify(|mut node| {
            node.width = px(HAND_CARD);
            node.flex_shrink = 0.;
        });
    };
    if let Some(taken) = dealt.taken {
        title::caption(&mut cmd, root, "OFFICER CHOSEN");
        cmd.spawn((
            Text::new(format!("Added to {}'s wardroom", career.name)),
            TextFont::from_font_size(22.).with_font(art.display_face.clone()),
            TextColor(ink()),
            ChildOf(root),
        ));
        let Some(officer) = dealt.cards.get(taken).and_then(|id| wardroom.officer(id)) else {
            return;
        };
        let cards = row(&mut cmd);
        let card = officer_card(
            &mut cmd,
            cards,
            &art.display_face,
            wardroom,
            officer,
            career,
            None,
            true,
        );
        size(&mut cmd, card);
        let post = &wardroom.post(officer).name;
        let note = match career.recruit(&officer.id) {
            Some(recruit) if recruit.appointed => format!("Sails next run in the {post} seat."),
            _ => format!(
                "In reserve for {post}: everyone already aboard stays. Choose who sails on the career page."
            ),
        };
        let note = text(&mut cmd, root, note, 13., pale());
        cmd.entity(note)
            .insert(TextLayout::justify(Justify::Center));
        return;
    }
    title::caption(&mut cmd, root, "CHOOSE ONE OFFICER");
    cmd.spawn((
        Text::new("Pick a new officer"),
        TextFont::from_font_size(22.).with_font(art.display_face.clone()),
        TextColor(ink()),
        ChildOf(root),
    ));
    let note = text(
        &mut cmd,
        root,
        format!(
            "One of these joins {}'s wardroom and stays from run to run. Nobody is replaced: the officers you have keep their places.",
            career.name
        ),
        13.,
        pale(),
    );
    cmd.entity(note)
        .insert(TextLayout::justify(Justify::Center));
    let keys = ["1", "2", "3", "4", "5", "6"];
    let cards = row(&mut cmd);
    for (at, id) in dealt.cards.iter().enumerate() {
        let Some(officer) = wardroom.officer(id) else {
            continue;
        };
        let card = officer_card(
            &mut cmd,
            cards,
            &art.display_face,
            wardroom,
            officer,
            career,
            Some((Action::Recruit(at), keys.get(at).copied().unwrap_or(""))),
            true,
        );
        size(&mut cmd, card);
    }
}

/// One officer's card: as dealt in a hand when `pick` is given, or as they stand in the
/// wardroom when not. An officer already in `career`'s wardroom shows the tiers they have
/// reached.
#[allow(clippy::too_many_arguments)]
pub(super) fn officer_card(
    cmd: &mut Commands,
    parent: Entity,
    face: &Handle<Font>,
    wardroom: &Wardroom,
    officer: &Officer,
    career: &Career,
    pick: Option<(Action, &str)>,
    detail: bool,
) -> Entity {
    let post = wardroom.post(officer);
    let [r, g, b] = post.colour;
    let colour = Color::srgb_u8(r, g, b);
    let gem = crate::cards::Gem::color(officer.rarity);
    let recruit = career.recruit(&officer.id);
    let card = cmd
        .spawn((
            Node {
                padding: UiRect::new(px(10), px(10), px(8), px(10)),
                border: UiRect {
                    left: px(4),
                    right: px(1),
                    top: px(1),
                    bottom: px(1),
                },
                ..column(5.)
            },
            BorderColor {
                left: colour,
                ..BorderColor::all(gem.with_alpha(0.5))
            },
            BackgroundColor(super::career::card_fill()),
            ChildOf(parent),
        ))
        .id();
    if let Some((action, _)) = pick {
        cmd.entity(card)
            .insert((action, RelativeCursorPosition::default()));
    }

    // Post and rarity, then rank and name.
    let top = cmd
        .spawn((
            Node {
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            },
            ChildOf(card),
        ))
        .id();
    text(cmd, top, post.name.to_uppercase(), 11., colour);
    let right = cmd
        .spawn((
            Node {
                column_gap: px(8),
                align_items: AlignItems::Center,
                ..default()
            },
            ChildOf(top),
        ))
        .id();
    text(cmd, right, officer.rarity.name().to_uppercase(), 11., gem);
    if let Some((_, key)) = pick.filter(|(_, key)| !key.is_empty()) {
        title::keycap(cmd, right, key, ink());
    }
    let skills: Vec<(Skill, u8, u8)> = match recruit {
        Some(recruit) => recruit.skills(wardroom),
        None => officer
            .skills
            .iter()
            .map(|&(skill, tier)| (skill, tier, officer.cap(skill)))
            .collect(),
    };
    let tiers: u32 = skills.iter().map(|&(_, tier, _)| u32::from(tier)).sum();
    cmd.spawn((
        Text::new(format!("{} {}", wardroom.rank(tiers).short, officer.name)),
        TextFont::from_font_size(18.).with_font(face.clone()),
        TextColor(ink()),
        ChildOf(card),
    ));

    // Each skill at its tier, out of this officer's cap.
    for (skill, tier, cap) in skills {
        let book = wardroom.skill(skill);
        let line = cmd
            .spawn((
                Node {
                    column_gap: px(8),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::SpaceBetween,
                    ..default()
                },
                ChildOf(card),
            ))
            .id();
        let name = if book.key {
            format!("{} (key)", book.name)
        } else {
            book.name.clone()
        };
        text(cmd, line, name, 13., ink());
        let gauge = cmd
            .spawn((
                Node {
                    column_gap: px(6),
                    align_items: AlignItems::Center,
                    ..default()
                },
                ChildOf(line),
            ))
            .id();
        capped_pips(cmd, gauge, tier, cap, colour);
        text(cmd, gauge, format!("{tier}/{cap}"), 12., pale());
        if detail {
            text(cmd, card, book.tier(tier).text.clone(), 11., pale());
        }
    }

    // What taking the card does.
    if pick.is_some() {
        let note = match recruit {
            Some(_) => format!(
                "Already in the wardroom: +{} experience to each skill",
                wardroom.hand.training
            ),
            None => match career.appointed(wardroom)[officer.post] {
                Some(holder) => {
                    let held = wardroom.officer(&holder.officer).map_or_else(
                        || holder.officer.clone(),
                        |o| {
                            let rank = wardroom.rank(holder.tiers(wardroom));
                            format!("{} {}", rank.short, surname(&o.name))
                        },
                    );
                    format!("Joins in reserve: {held} keeps {}", post.name)
                }
                None if career.seated() < wardroom.career.seats => {
                    format!("Joins and sails in the empty {} seat", post.name)
                }
                None => "Joins in reserve: every seat is taken".to_string(),
            },
        };
        text(cmd, card, note, 11., brass());
    }
    card
}

/// Tier pips out to an officer's cap: filled for each tier reached, hollow for each still
/// to come.
fn capped_pips(cmd: &mut Commands, parent: Entity, tier: u8, cap: u8, colour: Color) {
    let strip = cmd
        .spawn((
            Node {
                column_gap: px(3),
                ..default()
            },
            ChildOf(parent),
        ))
        .id();
    for at in 0..cap {
        cmd.spawn((
            Node {
                width: px(11),
                height: px(6),
                border: UiRect::all(px(1)),
                ..default()
            },
            BorderColor::all(colour),
            BackgroundColor(if at < tier { colour } else { Color::NONE }),
            ChildOf(strip),
        ));
    }
}

fn surname(name: &str) -> &str {
    name.rsplit(' ').next().unwrap_or(name)
}
