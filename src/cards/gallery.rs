//! Refresh the offline review gallery with `cargo test -p shipvivor export_refit_gallery -- --ignored`.
use super::*;
use shipvivor_campaign::{ShipBeam, StartingHull};
use shipvivor_shipyard::{Frame as HullFrame, Module, TurretLayout};
use std::{
    fmt::Write,
    fs,
    hash::{DefaultHasher, Hasher},
    path::Path,
};

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn sample(card: Card, owned: u16) -> (Face, Option<Rarity>) {
    let tubes = matches!(
        card,
        Card::QuickTubes | Card::LongRunningTorpedoes | Card::GuidedTorpedoes
    );
    let hull = if tubes || !StartingHull::LightCruiser.takes(card) {
        StartingHull::HeavyDestroyer
    } else {
        StartingHull::LightCruiser
    };
    let mut now = hull.fittings();
    if card == Card::TwinSecondaries {
        now.wing_twin = owned;
    } else if card == Card::SearchRadar {
        now.radar = owned;
    }
    if card == Card::Ciws {
        now.aa_mounts = shipvivor_campaign::CIWS_AFTER;
    }
    let mut design = hull.design();
    if card.rarity().is_none() {
        now.beam = ShipBeam::Battleship;
        design.widen(hull.beam_metres(now.beam));
        let parts: &[Component] = match (hull, card) {
            (StartingHull::LightCruiser, _) => &[Component::Catapult, Component::MissileRack],
            (_, Card::BombardLoaders | Card::BombardShells) => &[Component::Bombard],
            _ => &[],
        };
        for &part in parts {
            design
                .insert(
                    Design::BREAKWATER_SPLICE,
                    Module::new(HullFrame::Straight, [part]),
                )
                .unwrap();
        }
    }
    // Yard barrel orders act on an individual turret rather than Fittings::with.
    let barrels = match card {
        Card::TripleTurrets => Some((TurretLayout::Twin, TurretLayout::Triple)),
        Card::QuadTurrets => Some((TurretLayout::Triple, TurretLayout::Quad)),
        _ => None,
    };
    let face = if let Some((from, to)) = barrels {
        now.turrets = from;
        face_to(
            card,
            now,
            Fittings { turrets: to, ..now },
            &design,
            hull.protection(),
        )
    } else {
        face(card, now, &design, hull.protection())
    };
    (face, now.rarity(card))
}

fn crop_style(rect: Rect, sheet: Vec2) -> String {
    let size = 100. * sheet / rect.size();
    let offset = 100. * rect.min / (sheet - rect.size()).max(Vec2::ONE);
    format!(
        "background-size:{:.5}% {:.5}%;background-position:{:.5}% {:.5}%",
        size.x, size.y, offset.x, offset.y
    )
}

fn render(card: Card, f: &Face, rarity: Option<Rarity>, atlas_url: &str, out: &mut String) {
    let style = match f.plate(card) {
        Plate::BilgePump => "background-image:url('../../../src/ui/bilge-pump.png')".to_owned(),
        Plate::Sheet(rect) => format!(
            "background-image:url('{atlas_url}');{}",
            crop_style(rect, PLATE_CELL * Vec2::new(4., 10.))
        ),
        Plate::DeckGunMount(rect) => format!(
            "background-image:url('../../../src/ui/deck-gun-mounts.png');{}",
            crop_style(rect, Vec2::new(768., 1152.))
        ),
    };
    let id = if matches!(card, Card::TwinSecondaries | Card::SearchRadar) && f.rank.0 > 0 {
        format!("{card:?}-rank-{}", f.rank.0 + 1)
    } else {
        format!("{card:?}")
    };
    let category = f.kind.label();
    let icon = crop_style(f.icon_rect(card), Vec2::new(768., 480.));
    let rarity = rarity.map_or("Dockyard", Rarity::name);
    writeln!(
        out,
        r#"<article id="{id}" data-system="{category}" data-rarity="{rarity}">
<div class="plate" style="{style}"><span><i class="fitting-icon" style="{icon}" aria-hidden="true"></i>{category}</span></div>
<div class="paper"><small>{}</small><h2>{}</h2><p>{}</p><dl>"#,
        f.rank_label(card),
        escape(f.name),
        escape(f.flavour)
    )
    .unwrap();
    for s in &f.stats {
        let before = if s.before.is_empty() {
            String::new()
        } else {
            format!("{} → ", escape(&s.before))
        };
        let class = match s.change {
            Change::Gain => "gain",
            Change::Cost => "cost",
            Change::New => "new",
        };
        writeln!(
            out,
            r#"<div><dt>{}</dt><dd>{before}<b class="{class}">{}</b></dd></div>"#,
            escape(&s.label),
            escape(&s.after)
        )
        .unwrap();
    }
    writeln!(
        out,
        r#"</dl></div><footer class="{rarity}">{rarity}</footer></article>"#
    )
    .unwrap();
}

#[test]
fn main_battery_fittings_have_distinct_illustrations() {
    let mut seen = Vec::new();
    for card in Card::ALL {
        let (face, _) = sample(card, 0);
        if face.kind == Kind::Gunnery {
            let plate = face.plate(card);
            assert!(
                !seen.contains(&plate),
                "{card:?} repeats a main battery illustration"
            );
            seen.push(plate);
        }
    }
}

#[test]
#[ignore = "writes the offline fitting catalogue"]
fn export_refit_gallery() {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("work/visualizations/refit-cards/index.html");
    let page = fs::read_to_string(&path).unwrap();
    let (head, rest) = page.split_once("<!-- cards -->").unwrap();
    let (_, tail) = rest.split_once("<!-- end cards -->").unwrap();
    let mut cards = Card::ALL.map(|card| (card, sample(card, 0)));
    cards.sort_by_key(|(card, (f, _))| {
        (
            f.kind != Kind::Machinery,
            f.kind.label(),
            match card {
                Card::Pumps => 0,
                Card::Turbines => 1,
                _ => 2,
            },
            f.name,
        )
    });
    let mut html = String::new();
    let mut revision = DefaultHasher::new();
    revision.write(include_bytes!("../ui/refit-plates.png"));
    let atlas_url = format!("../../../src/ui/refit-plates.png?v={:x}", revision.finish());
    for (card, (f, rarity)) in cards {
        render(card, &f, rarity, &atlas_url, &mut html);
        let variants = match card {
            Card::TwinSecondaries => limits::WING_BARRELS,
            Card::SearchRadar => limits::RADAR,
            _ => 1,
        };
        for owned in 1..variants {
            let (f, rarity) = sample(card, owned);
            render(card, &f, rarity, &atlas_url, &mut html);
        }
    }
    fs::write(
        path,
        format!("{head}<!-- cards -->\n{html}<!-- end cards -->{tail}"),
    )
    .unwrap();
}
