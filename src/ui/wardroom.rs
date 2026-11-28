//! Officers on screen: the leader hand dealt as a career run ends, and the captain's
//! wardroom on the career page. A card shows the officer's post, rarity and rank, and each
//! skill at its tier out of the cap that officer can reach, as a MechWarrior pilot's do.
use super::*;
use crate::career::CareerBook;
use crate::crew_book::CrewBook;
use shipvivor_campaign::Career;
use shipvivor_campaign::crew::{Officer, Skill, Wardroom};

/// The leader hand's own root on the after-action report.
#[derive(Component)]
pub(crate) struct HandRoot;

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

/// Draw the run's leader hand beside the after-action report: the cards to choose from
/// while it waits, then the one chosen, so the pick reads as made. Taken down when the
/// report goes.
pub fn draw_hand(
    mut cmd: Commands,
    run: Res<Campaign>,
    book: Res<CareerBook>,
    crew: Res<CrewBook>,
    art: Option<Res<crate::insignia::Insignia>>,
    roots: Query<Entity, With<HandRoot>>,
    mut last: Local<Option<(u32, bool)>>,
) {
    let report = matches!(run.screen(), Screen::Won(_) | Screen::Lost);
    let career = dealt(&run, &book).filter(|_| report);
    let key = career.map(|_| (book.revision, run.is_exercise()));
    if *last == key && !crew.is_changed() {
        return;
    }
    *last = key;
    for root in &roots {
        cmd.entity(root).despawn();
    }
    let (Some(career), Some(art)) = (career, art) else {
        return;
    };
    let wardroom = &crew.wardroom;
    let Some(dealt) = career.hand.as_ref() else {
        return;
    };
    let root = cmd
        .spawn((
            HandRoot,
            GlobalZIndex(2),
            Node {
                position_type: PositionType::Absolute,
                right: px(18),
                top: px(0),
                bottom: px(0),
                width: px(330),
                justify_content: JustifyContent::Center,
                ..column(8.)
            },
        ))
        .id();
    // The hand on its own dark backing, so the lines around the cards read over the sea.
    let root = cmd
        .spawn((
            Node {
                padding: UiRect::all(px(16)),
                border: UiRect::all(px(1)),
                ..column(8.)
            },
            BackgroundColor(super::career::backing()),
            BorderColor::all(brass().with_alpha(0.25)),
            ChildOf(root),
        ))
        .id();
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
        officer_card(
            &mut cmd,
            root,
            &art.display_face,
            wardroom,
            officer,
            career,
            None,
            true,
        );
        let post = &wardroom.post(officer).name;
        let note = match career.recruit(&officer.id) {
            Some(recruit) if recruit.appointed => format!("Sails next run in the {post} seat."),
            _ => format!(
                "In reserve for {post}: everyone already aboard stays. Choose who sails on the career page."
            ),
        };
        text(&mut cmd, root, note, 12., pale());
        return;
    }
    title::caption(&mut cmd, root, "CHOOSE ONE OFFICER");
    cmd.spawn((
        Text::new("Pick a new officer"),
        TextFont::from_font_size(22.).with_font(art.display_face.clone()),
        TextColor(ink()),
        ChildOf(root),
    ));
    text(
        &mut cmd,
        root,
        format!(
            "One of these joins {}'s wardroom and stays from run to run. Nobody is replaced: the officers you have keep their places.",
            career.name
        ),
        12.,
        pale(),
    );
    let keys = ["1", "2", "3", "4", "5", "6"];
    for (at, id) in dealt.cards.iter().enumerate() {
        let Some(officer) = wardroom.officer(id) else {
            continue;
        };
        officer_card(
            &mut cmd,
            root,
            &art.display_face,
            wardroom,
            officer,
            career,
            Some((Action::Recruit(at), keys.get(at).copied().unwrap_or(""))),
            true,
        );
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

/// An empty post: a slim slot edged in the post's colour, so it reads as a place to fill.
fn vacant(cmd: &mut Commands, parent: Entity, post: &str, [r, g, b]: [u8; 3], words: &str) {
    let colour = Color::srgb_u8(r, g, b);
    let slot = cmd
        .spawn((
            Node {
                padding: UiRect::axes(px(10), px(6)),
                border: UiRect {
                    left: px(4),
                    right: px(1),
                    top: px(1),
                    bottom: px(1),
                },
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            },
            BorderColor {
                left: colour,
                ..BorderColor::all(colour.with_alpha(0.3))
            },
            BackgroundColor(super::career::card_fill().with_alpha(0.6)),
            ChildOf(parent),
        ))
        .id();
    text(cmd, slot, post.to_uppercase(), 11., colour);
    text(cmd, slot, words, 12., pale());
}

/// A pip for each seat: filled for each officer seated to sail.
fn seat_pips(cmd: &mut Commands, parent: Entity, seated: usize, seats: usize) {
    let strip = cmd
        .spawn((
            Node {
                column_gap: px(4),
                ..default()
            },
            ChildOf(parent),
        ))
        .id();
    for at in 0..seats {
        cmd.spawn((
            Node {
                width: px(14),
                height: px(8),
                border: UiRect::all(px(1)),
                ..default()
            },
            BorderColor::all(brass()),
            BackgroundColor(if at < seated { brass() } else { Color::NONE }),
            ChildOf(strip),
        ));
    }
}

fn surname(name: &str) -> &str {
    name.rsplit(' ').next().unwrap_or(name)
}

/// The career page's wardroom: a hand left unchosen when its run ended, then who sails:
/// each post with the officer seated in it, and those in reserve to seat. Up to the
/// crew data's seats sail, one a post; clicking a seated officer stands them down.
pub(super) fn wardroom_column(
    cmd: &mut Commands,
    panel: Entity,
    face: &Handle<Font>,
    career: Option<&Career>,
    wardroom: &Wardroom,
) {
    title::caption(cmd, panel, "WARDROOM");
    cmd.spawn((
        Text::new("Wardroom"),
        TextFont::from_font_size(36.).with_font(face.clone()),
        TextColor(Color::srgb_u8(249, 244, 221)),
        ChildOf(panel),
    ));
    let Some(career) = career else {
        text(
            cmd,
            panel,
            "Every run in command, won or lost, ends with a leader hand: officers asking to come aboard. Better runs deal more, and rarer.",
            13.,
            pale(),
        );
        return;
    };
    if let Some(dealt) = career.hand.as_ref().filter(|hand| hand.waiting()) {
        text(
            cmd,
            panel,
            "LEFT UNCHOSEN AFTER YOUR LAST RUN: PICK ONE TO ADD",
            11.,
            brass(),
        );
        for (at, id) in dealt.cards.iter().enumerate() {
            if let Some(officer) = wardroom.officer(id) {
                officer_card(
                    cmd,
                    panel,
                    face,
                    wardroom,
                    officer,
                    career,
                    Some((Action::Recruit(at), "")),
                    true,
                );
            }
        }
        // One step at a time: the pick first, then who sails, which also keeps the page
        // clear of the launch bar.
        text(cmd, panel, "Then choose who sails this run.", 11., pale());
        return;
    }
    let seats = wardroom.career.seats;
    let seated = career.seated();
    let gauge = cmd
        .spawn((
            Node {
                column_gap: px(8),
                align_items: AlignItems::Center,
                margin: UiRect::top(px(4)),
                ..default()
            },
            ChildOf(panel),
        ))
        .id();
    text(cmd, gauge, "SAILING THIS RUN", 11., brass());
    seat_pips(cmd, gauge, seated, seats);
    text(cmd, gauge, format!("{seated}/{seats}"), 12., ink());
    text(
        cmd,
        panel,
        "Click an officer to seat or stand them down. One a post.",
        11.,
        pale(),
    );
    let appointed = career.appointed(wardroom);
    for (post_at, post) in wardroom.posts.iter().enumerate() {
        let holder = appointed[post_at].and_then(|r| {
            let at = career
                .officers
                .iter()
                .position(|o| o.officer == r.officer)?;
            Some((at, wardroom.officer(&r.officer)?))
        });
        match holder {
            Some((at, officer)) => {
                // Brief, so four seated and a waiting hand still fit the page.
                let card = officer_card(cmd, panel, face, wardroom, officer, career, None, false);
                cmd.entity(card)
                    .insert((Action::Appoint(at), RelativeCursorPosition::default()));
            }
            None if seated < seats => {
                vacant(cmd, panel, &post.name, post.colour, "Empty seat");
            }
            None => vacant(cmd, panel, &post.name, post.colour, "Sails empty"),
        }
        // Officers in reserve for this post, to seat in place of the one holding it.
        let reserve: Vec<(usize, &Officer)> = career
            .officers
            .iter()
            .enumerate()
            .filter(|(_, r)| !r.appointed)
            .filter_map(|(at, r)| Some((at, wardroom.officer(&r.officer)?)))
            .filter(|(_, o)| o.post == post_at)
            .collect();
        if reserve.is_empty() {
            continue;
        }
        let row = cmd
            .spawn((
                Node {
                    flex_wrap: FlexWrap::Wrap,
                    column_gap: px(6),
                    row_gap: px(4),
                    align_items: AlignItems::Center,
                    ..default()
                },
                ChildOf(panel),
            ))
            .id();
        text(cmd, row, "RESERVE", 10., pale());
        for (at, officer) in reserve {
            let tiers = career.officers[at].tiers(wardroom);
            // With every seat taken and no one in this post to stand down, the tile is
            // inert: stand someone down elsewhere first.
            let open = career.can_seat(&officer.id, wardroom);
            let tile = cmd
                .spawn((
                    Node {
                        padding: UiRect::axes(px(7), px(3)),
                        border: UiRect::all(px(1)),
                        ..default()
                    },
                    BorderColor::all(ink().with_alpha(if open { 0.3 } else { 0.12 })),
                    BackgroundColor(title::fill(Action::Appoint(at), false)),
                    ChildOf(row),
                ))
                .id();
            if open {
                cmd.entity(tile)
                    .insert((Action::Appoint(at), RelativeCursorPosition::default()));
            }
            text(
                cmd,
                tile,
                format!(
                    "{} {}",
                    wardroom.rank(tiers).short,
                    surname(&officer.name)
                ),
                12.,
                if open { ink() } else { pale().with_alpha(0.5) },
            );
        }
    }
}
