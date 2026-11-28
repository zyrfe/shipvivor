//! Refresh the offline review gallery with `cargo test -p shipvivor export_refit_gallery -- --ignored`.
use super::*;
use shipvivor_campaign::{ShipBeam, StartingHull};
use shipvivor_shipyard::{Frame as HullFrame, Module, TurretLayout};
use std::{fmt::Write, fs, path::Path};

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn sample(card: Card, barrel_ranks: u16) -> (Face, Option<Rarity>) {
    let hull = match card {
        Card::QuickTubes | Card::LongRunningTorpedoes | Card::GuidedTorpedoes => {
            StartingHull::HeavyDestroyer
        }
        _ => StartingHull::LightCruiser,
    };
    let mut now = hull.fittings();
    if card == Card::TwinSecondaries {
        now.wing_twin = barrel_ranks;
    }
    let mut design = hull.design();
    if card.rarity().is_none() {
        now.beam = ShipBeam::Battleship;
        design.widen(now.beam.metres());
        for part in [Component::Catapult, Component::MissileRack] {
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
        face_to(card, now, Fittings { turrets: to, ..now }, &design)
    } else {
        face(card, now, &design)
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

fn render(card: Card, f: &Face, rarity: Option<Rarity>, out: &mut String) {
    let style = match f.kind.plate(card) {
        Plate::BilgePump => "background-image:url('../../../src/ui/bilge-pump.png')".to_owned(),
        Plate::Sheet(rect) => crop_style(rect, Vec2::new(1536., 1024.)),
        Plate::DeckGunMount(rect) => format!(
            "background-image:url('../../../src/ui/deck-gun-mounts.png');{}",
            crop_style(rect, Vec2::new(768., 1152.))
        ),
    };
    let id = if card == Card::TwinSecondaries && f.rank.0 > 0 {
        format!("{card:?}-rank-{}", f.rank.0 + 1)
    } else {
        format!("{card:?}")
    };
    let category = f.kind.label();
    let icon = crop_style(f.icon_rect(card), Vec2::new(768., 384.));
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
    for (card, (f, rarity)) in cards {
        render(card, &f, rarity, &mut html);
        if card == Card::TwinSecondaries {
            for owned in 1..limits::WING_BARRELS {
                let (f, rarity) = sample(card, owned);
                render(card, &f, rarity, &mut html);
            }
        }
    }
    fs::write(
        path,
        format!("{head}<!-- cards -->\n{html}<!-- end cards -->{tail}"),
    )
    .unwrap();
}
