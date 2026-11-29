//! The officers who sail, the reserves who can relieve them, and the last run's hand.
use super::deck::*;
use super::*;
use crate::insignia::Insignia;
use shipvivor_campaign::Career;
use shipvivor_campaign::crew::{Lace, Officer, Post};

const WIDTH: f32 = 196.;
const HEIGHT: f32 = 300.;
const RESERVES: usize = 4;
const POSTS: usize = 5;
// Portrait contact sheet, reading across each row.
const PORTRAITS: [&str; 15] = [
    "varenholt",
    "brask",
    "sollum",
    "callender",
    "haddad",
    "wyck",
    "rao",
    "marsk",
    "brenner",
    "abernathy",
    "dalisay",
    "fuimaono",
    "morrow",
    "vance",
    "quintero",
];

fn surname(name: &str) -> &str {
    name.rsplit(' ').next().unwrap_or(name)
}
fn colour(post: &Post) -> Color {
    let [r, g, b] = post.colour;
    Color::srgb_u8(r, g, b)
}

/// A post's icon on a disc of its colour: the mark a seat and every card that fits it share.
/// `corner` pins it to the bottom right of its parent, over a portrait.
fn emblem(cmd: &mut Commands, p: Entity, art: &Insignia, post: &Post, diam: f32, corner: bool) {
    let col = colour(post);
    let disc = round(cmd, p, diam, NAVY, col);
    if corner {
        cmd.entity(disc).entry::<Node>().and_modify(|mut node| {
            node.position_type = PositionType::Absolute;
            node.right = px(-4);
            node.bottom = px(-4);
        });
    }
    mark(cmd, disc, art, post_mark(post), diam * 0.6, NAVY);
}

fn portrait(
    cmd: &mut Commands,
    p: Entity,
    node: Node,
    art: &Insignia,
    officer: &Officer,
    head: bool,
) {
    if let Some(i) = PORTRAITS.iter().position(|id| *id == officer.id) {
        let x = (i % 5) as f32 * 392.;
        let y = (i / 5) as f32 * 356.;
        let rect = if head {
            Rect::new(x + 66., y, x + 304., y + 238.)
        } else {
            Rect::new(x, y, x + 392., y + 356.)
        };
        image(cmd, p, node, &art.officer_portraits, rect, Color::WHITE);
    } else {
        let frame = cmd
            .spawn((
                Node {
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..node
                },
                BackgroundColor(NAVY),
                ChildOf(p),
            ))
            .id();
        bold(
            cmd,
            frame,
            &art.display_face,
            officer
                .name
                .split_whitespace()
                .filter_map(|s| s.chars().next())
                .collect::<String>(),
            if head { 18. } else { 44. },
            pale(),
        );
    }
}

fn badge(cmd: &mut Commands, p: Entity, lace: &[Lace], post: Color) {
    let board = cmd
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                right: px(8),
                top: px(8),
                width: px(34),
                height: px(56),
                padding: UiRect::all(px(4)),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(4)),
                justify_content: JustifyContent::FlexEnd,
                ..column(2.)
            },
            BorderColor::all(GOLD.with_alpha(0.85)),
            BackgroundColor(Color::srgb_u8(13, 26, 43)),
            ChildOf(p),
        ))
        .id();
    for (i, band) in lace.iter().enumerate() {
        if i > 0 {
            cmd.spawn((
                Node {
                    height: px(2),
                    ..default()
                },
                BackgroundColor(post),
                ChildOf(board),
            ));
        }
        let h = match band {
            Lace::Thin => 2.,
            Lace::Wide => 4.,
            Lace::Broad => 8.,
        };
        cmd.spawn((
            Node {
                height: px(h),
                ..default()
            },
            BackgroundColor(GOLD),
            ChildOf(board),
        ));
    }
}
fn short_skill(skill: Skill, name: &str) -> &str {
    match skill {
        Skill::SpottingCorrections => "Spotting",
        Skill::RadarOperator => "Radar",
        Skill::SecondRepairCrew => "Repair crew",
        Skill::TargetIdentification => "Identification",
        _ => name,
    }
}

fn card(
    cmd: &mut Commands,
    p: Entity,
    art: &Insignia,
    wardroom: &Wardroom,
    officer: &Officer,
    career: &Career,
    action: Action,
    place: usize,
) {
    let post = wardroom.post(officer);
    let col = colour(post);
    let gem = crate::cards::Gem::color(officer.rarity);
    let skills = career.recruit(&officer.id).map_or_else(
        || {
            officer
                .skills
                .iter()
                .map(|&(s, t)| (s, t, officer.cap(s)))
                .collect()
        },
        |r| r.skills(wardroom),
    );
    let rank = wardroom.rank(skills.iter().map(|&(_, t, _)| u32::from(t)).sum());
    let c = cmd
        .spawn((
            size(WIDTH, HEIGHT),
            BackgroundColor(PAPER),
            // Edged in the post's colour, like the seat it fits.
            Outline::new(px(2), px(0), col),
            UiTransform::from_rotation(Rot2::degrees([-2., -0.7, 0.7, 2.][place % 4])),
            ChildOf(p),
        ))
        .id();
    let top = group(cmd, c, at(0., 0., WIDTH, 178.));
    portrait(cmd, top, at(0., 3., WIDTH, 175.), art, officer, false);
    cmd.spawn((at(0., 0., WIDTH, 8.), BackgroundColor(col), ChildOf(top)));
    let tag = cmd
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                bottom: px(0),
                padding: UiRect::axes(px(8), px(3)),
                align_items: AlignItems::Center,
                ..row(5.)
            },
            BackgroundColor(NAVY),
            ChildOf(top),
        ))
        .id();
    mark(cmd, tag, art, post_mark(post), 14., col);
    text(cmd, tag, post.name.to_uppercase(), 11., col);
    cmd.spawn((
        at(9., 11., 13., 13.),
        UiTransform::from_rotation(Rot2::degrees(45.)),
        BackgroundColor(gem),
        ChildOf(top),
    ));
    badge(cmd, top, &rank.lace, col);
    let body = group(
        cmd,
        c,
        Node {
            position_type: PositionType::Absolute,
            left: px(11),
            right: px(10),
            top: px(187),
            ..column(1.)
        },
    );
    text(
        cmd,
        body,
        rank.short.to_uppercase(),
        11.,
        Color::srgb_u8(74, 86, 91),
    );
    bold(
        cmd,
        body,
        &art.display_face,
        surname(&officer.name),
        23.,
        PRINT,
    );
    let mut note = format!(
        "{} {} / {} / {}",
        rank.short,
        officer.name,
        post.name,
        officer.rarity.name()
    );
    for (skill, tier, cap) in skills {
        let b = wardroom.skill(skill);
        let line = group(
            cmd,
            body,
            Node {
                height: px(19),
                ..row(6.)
            },
        );
        mark(cmd, line, art, skill_mark(skill), 15., col);
        let label = group(
            cmd,
            line,
            Node {
                flex_grow: 1.,
                min_width: px(0),
                ..row(0.)
            },
        );
        text(cmd, label, short_skill(skill, &b.name), 12., PRINT);
        pips(
            cmd,
            line,
            cap as usize,
            tier as usize,
            8.,
            6.,
            col.mix(&PRINT, 0.18),
        );
        note.push_str(&format!(
            "\n{} {tier}/{cap} / {}",
            b.name,
            b.tier(tier).text
        ));
    }
    let effect = match action {
        Action::Recruit(_) if career.recruit(&officer.id).is_some() => format!(
            "Recruit again for +{} experience per skill.",
            wardroom.hand.training
        ),
        Action::Recruit(_)
            if career.seated() < wardroom.career.seats
                && career.appointed(wardroom)[officer.post].is_none() =>
        {
            "Recruit into the open seat.".to_owned()
        }
        Action::Recruit(_) => "Recruit into reserve.".to_owned(),
        _ => "Click to stand down into reserve.".to_owned(),
    };
    note.push('\n');
    note.push_str(&effect);
    hint(cmd, c, note, Some(action));
    for (x, y, top) in [(-3., -3., true), (WIDTH - 15., HEIGHT - 15., false)] {
        cmd.spawn((
            Node {
                border: if top {
                    UiRect::new(px(3), px(0), px(3), px(0))
                } else {
                    UiRect::new(px(0), px(3), px(0), px(3))
                },
                ..at(x, y, 18., 18.)
            },
            BorderColor::all(GOLD.with_alpha(0.76)),
            ChildOf(c),
        ));
    }
}

/// A post nobody holds: its dashed frame, wash and emblem in the post's colour, the same
/// emblem its officers' cards and reserve chips wear. `waiting` counts the reserves who
/// could take it; `open` is whether a seat is free for them, or the post sails empty.
fn vacant(
    cmd: &mut Commands,
    p: Entity,
    art: &Insignia,
    post: &Post,
    waiting: usize,
    open: bool,
    first_page: Option<usize>,
) {
    let col = colour(post);
    let lit = if open { 1. } else { 0.45 };
    let c = image(
        cmd,
        p,
        Node {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            row_gap: px(6),
            ..size(WIDTH, HEIGHT)
        },
        &art.career_marks,
        Rect::new(602., 192., 798., 492.),
        col.with_alpha(lit),
    );
    cmd.entity(c)
        .insert(BackgroundColor(col.with_alpha(0.05 * lit)));
    let disc = round(cmd, c, 76., col.with_alpha(lit), col.with_alpha(0.16 * lit));
    mark(cmd, disc, art, post_mark(post), 42., col.with_alpha(lit));
    text(cmd, c, post.name.to_uppercase(), 14., col.with_alpha(lit));
    let (state, detail) = match (open, waiting) {
        (false, _) => ("Sails empty", "Every seat is taken".to_owned()),
        (true, 0) => ("Empty seat", "None recruited yet".to_owned()),
        (true, 1) => ("Empty seat", "1 in reserve".to_owned()),
        (true, n) => ("Empty seat", format!("{n} in reserve")),
    };
    text(cmd, c, state, 13., if open { ink() } else { pale() });
    text(cmd, c, detail, 12., pale());
    hint(
        cmd,
        c,
        match (open, waiting) {
            (false, _) => format!(
                "Every seat is taken, so {} sails empty. Stand an officer down to seat one here.",
                post.name
            ),
            (true, 0) => format!("Recruit a {} officer after a patrol.", post.name),
            (true, _) => format!(
                "Choose a reserve officer wearing this mark for {}.",
                post.name
            ),
        },
        first_page.map(Action::CrewPage),
    );
}

fn tab(cmd: &mut Commands, p: Entity, label: &str, action: Action) {
    let b = cmd
        .spawn((
            Node {
                border: UiRect::all(px(1)),
                padding: UiRect::axes(px(10), px(5)),
                ..row(0.)
            },
            BorderColor::all(GOLD.with_alpha(0.75)),
            BackgroundColor(NAVY),
            ChildOf(p),
        ))
        .id();
    text(cmd, b, label, 13., GOLD);
    hint(cmd, b, label, Some(action));
}

pub(super) fn draw(
    cmd: &mut Commands,
    root: Entity,
    art: &Insignia,
    wardroom: &Wardroom,
    career: Option<&Career>,
    book: &CareerBook,
) {
    let panel = group(
        cmd,
        root,
        Node {
            position_type: PositionType::Absolute,
            left: px(56),
            bottom: px(40),
            ..column(20.)
        },
    );
    let head = group(cmd, panel, row(15.));
    let seats = wardroom.career.seats;
    let seated = career.map_or(0, Career::seated);
    let hand = career.and_then(|c| c.hand.as_ref()).filter(|h| h.waiting());
    let choosing = hand.is_some() && book.choosing_recruit;
    bold(
        cmd,
        head,
        &art.display_face,
        if choosing {
            "Choose an officer"
        } else {
            "Who sails"
        },
        31.,
        ink(),
    );
    // Who sits in each seat: the counter lights a seat in its officer's post colour.
    let appointed = career.map(|c| c.appointed(wardroom));
    let holder = |i: usize| appointed.as_ref().and_then(|list| list[i]);
    if !choosing {
        let places = group(cmd, head, row(3.));
        let held: Vec<Color> = (0..wardroom.posts.len())
            .filter(|&i| holder(i).is_some())
            .map(|i| colour(&wardroom.posts[i]))
            .collect();
        for seat in 0..seats {
            let lit = held.get(seat).copied();
            segment(
                cmd,
                places,
                art,
                size(19., 10.),
                lit.is_some(),
                lit.unwrap_or(GOLD),
            );
        }
        text(cmd, head, format!("{seated} of {seats} seats"), 14., pale());
    }
    if let Some(h) = hand {
        let label = if choosing {
            "Back to crew".to_string()
        } else {
            format!("Recruit an officer ({})", h.cards.len())
        };
        tab(cmd, head, &label, Action::CareerRecruits(!choosing));
    }
    let line = group(
        cmd,
        panel,
        Node {
            align_items: AlignItems::FlexEnd,
            ..row(16.)
        },
    );
    if let (true, Some(h), Some(c)) = (choosing, hand, career) {
        let pages = h.cards.len().div_ceil(6);
        let page = book.crew_page.min(pages.saturating_sub(1));
        for (i, id) in h.cards.iter().enumerate().skip(page * 6).take(6) {
            if let Some(officer) = wardroom.officer(id) {
                card(cmd, line, art, wardroom, officer, c, Action::Recruit(i), i);
            }
        }
        pager(cmd, head, page, pages);
        return;
    }
    // Every post shows, in roster order, so each reserve card has the seat it fits in
    // view. There are fewer seats than posts: once they're all taken, the posts left
    // over show as sailing empty.
    let roster = career.map(|c| c.officers.as_slice()).unwrap_or_default();
    let open = seated < seats;
    let posts: Vec<usize> = (0..wardroom.posts.len()).collect();
    let reserve: Vec<_> = roster
        .iter()
        .enumerate()
        .filter(|(_, r)| !r.appointed)
        .filter_map(|(i, r)| Some((i, wardroom.officer(&r.officer)?)))
        .collect();
    let pages = posts
        .len()
        .div_ceil(POSTS)
        .max(reserve.len().div_ceil(RESERVES));
    let page = book.crew_page.min(pages.saturating_sub(1));
    let post_page = page.min(posts.len().saturating_sub(1) / POSTS);
    for (place, &i) in posts.iter().skip(post_page * POSTS).take(POSTS).enumerate() {
        let post = &wardroom.posts[i];
        if let (Some(c), Some(r)) = (career, holder(i))
            && let Some(officer) = wardroom.officer(&r.officer)
            && let Some(index) = roster.iter().position(|r| r.officer == officer.id)
        {
            card(
                cmd,
                line,
                art,
                wardroom,
                officer,
                c,
                Action::Appoint(index),
                place,
            );
        } else {
            let first = reserve
                .iter()
                .position(|(_, o)| o.post == i)
                .map(|j| j / RESERVES);
            let waiting = reserve.iter().filter(|(_, o)| o.post == i).count();
            vacant(
                cmd,
                line,
                art,
                post,
                waiting,
                open,
                first.filter(|&n| n != page),
            );
        }
    }
    if let Some(c) = career
        && !reserve.is_empty()
    {
        let ashore = group(
            cmd,
            line,
            Node {
                height: px(HEIGHT),
                margin: UiRect::left(px(16)),
                padding: UiRect::left(px(22)),
                border: UiRect::left(px(1)),
                justify_content: JustifyContent::FlexEnd,
                ..column(8.)
            },
        );
        cmd.entity(ashore)
            .insert(BorderColor::all(pale().with_alpha(0.35)));
        text(cmd, ashore, "RESERVE", 12., pale());
        let reserve_page = page.min((reserve.len() - 1) / RESERVES);
        for &(index, o) in reserve.iter().skip(reserve_page * RESERVES).take(RESERVES) {
            let post = wardroom.post(o);
            let available = c.can_seat(&o.id, wardroom);
            let chip = group(cmd, ashore, row(10.));
            let face = round(
                cmd,
                chip,
                54.,
                colour(post).with_alpha(if available { 1. } else { 0.45 }),
                NAVY,
            );
            portrait(
                cmd,
                face,
                Node {
                    border_radius: BorderRadius::MAX,
                    ..size(48., 48.)
                },
                art,
                o,
                true,
            );
            emblem(cmd, face, art, post, 22., true);
            let words = group(cmd, chip, column(1.));
            bold(
                cmd,
                words,
                &art.display_face,
                surname(&o.name),
                17.,
                if available { ink() } else { pale() },
            );
            let swap = holder(o.post).is_some();
            let department = post.name.to_uppercase();
            if swap {
                tags(cmd, words, &[&department, "SWAP"], 11.);
            } else {
                text(
                    cmd,
                    words,
                    department,
                    11.,
                    colour(post).with_alpha(if available { 1. } else { 0.55 }),
                );
            }
            hint(
                cmd,
                chip,
                format!(
                    "{}\n{}",
                    o.name,
                    if !available {
                        "Stand down a seated officer to make room."
                    } else if swap {
                        "Relieve the officer in this post."
                    } else {
                        "Appoint to the crew."
                    }
                ),
                available.then_some(Action::Appoint(index)),
            );
        }
    }
    pager(cmd, head, page, pages);
    if seated == 0 && hand.is_none() && reserve.is_empty() {
        text(cmd, head, "Recruit officers after a patrol.", 14., pale());
    }
}
fn pager(cmd: &mut Commands, p: Entity, page: usize, pages: usize) {
    if pages <= 1 {
        return;
    }
    if page > 0 {
        tab(cmd, p, "Previous", Action::CrewPage(page - 1));
    }
    text(cmd, p, format!("{} / {pages}", page + 1), 12., ink());
    if page + 1 < pages {
        tab(cmd, p, "Next", Action::CrewPage(page + 1));
    }
}
