//! Squadrons in close order and in line of battle.
use super::*;
use crate::{Aim, Chart, HarbourSite, MainShell, Orders};
use EnemyClass::*;

/// Where the ship lies: far from every base, so no lookout ashore sees her.
const HER: Vec2 = Vec2::new(2500., 3000.);

/// Open water with three bases far apart, and nothing afloat.
fn open_sea() -> Battle {
    let mut chart = Chart::classic([
        Vec2::new(0., -152.),
        Vec2::new(168., -424.),
        Vec2::new(496., -300.),
        Vec2::new(416., 76.),
        Vec2::new(72., 164.),
    ]);
    chart.islets.clear();
    chart.harbours = (0..3)
        .map(|i| HarbourSite {
            pos: Vec2::X * (i as f32 * 5000.),
            heading: 0.,
            works: 1,
            stage: 0,
        })
        .collect();
    let mut b = Battle::for_chart(1000., &chart);
    b.raiders.clear();
    b.squadrons.clear();
    b
}

fn lying_still(at: Vec2) -> Orders {
    Orders {
        player: at,
        heading: 0.,
        speed: 0.,
        hull: Hull::CRUISER,
        aim: Aim::Hold,
        reload: 3.2,
        shell: MainShell::STOCK,
    }
}

/// A squadron of `classes`, heaviest first, in close order on its guide at `at`,
/// heading along `course`. Returns their ids in that order.
fn squadron(b: &mut Battle, classes: &[EnemyClass], at: Vec2, course: Vec2) -> Vec<u64> {
    let hulls: Vec<Hull> = classes.iter().map(|c| c.profile().hull).collect();
    let places = std::iter::once((0., 0.)).chain(close_order(&hulls));
    let ids: Vec<u64> = classes
        .iter()
        .zip(places)
        .map(|(&class, (ahead, starboard))| {
            let spot = at + course * ahead + course.perp() * starboard;
            b.spawn(class, spot, spot + course);
            b.serial
        })
        .collect();
    b.form_squadron(ids.clone());
    ids
}

fn ship(b: &Battle, id: u64) -> &Raider {
    b.ship(id).unwrap()
}

#[test]
fn escorts_take_the_guides_quarters_outward_in_turn_and_never_overlap() {
    let hulls: Vec<Hull> = [Battleship, Cruiser, Cruiser, Destroyer, Destroyer]
        .map(|c| c.profile().hull)
        .to_vec();
    let order = close_order(&hulls);
    assert_eq!(order.len(), 4);
    // Starboard, then port, then each a rank further out and further astern.
    assert!(order[0].1 > 0. && order[1].1 < 0.);
    assert!(order[2].1 > order[0].1 && order[3].1 < order[1].1);
    assert!(order[2].0 < order[0].0 && order[3].0 < order[1].0);
    assert!(order.iter().all(|&(ahead, _)| ahead < 0.));
    let places: Vec<Vec2> = std::iter::once(Vec2::ZERO)
        .chain(
            order
                .iter()
                .map(|&(ahead, starboard)| Vec2::new(starboard, ahead)),
        )
        .collect();
    for i in 0..places.len() {
        for j in i + 1..places.len() {
            let room = hulls[i].bow.max(hulls[i].stern) + hulls[j].bow.max(hulls[j].stern);
            assert!(places[i].distance(places[j]) > room, "{i} and {j} overlap");
        }
    }
}

#[test]
fn a_squadron_on_passage_keeps_close_order_at_the_pace_of_its_slowest() {
    let mut b = open_sea();
    let classes = [Battleship, Cruiser, Cruiser];
    let ids = squadron(&mut b, &classes, HER + Vec2::new(2600., 0.), Vec2::NEG_X);
    // Nobody has word of her, so the squadron makes for its patrol ground together.
    let orders = lying_still(HER);
    let mut farthest = 0_f32;
    for step in 0..1500 {
        b.step(0.1, &orders);
        if step < 600 {
            continue;
        }
        let guide = ship(&b, ids[0]);
        let (at, forward) = (guide.body.pos, guide.body.forward());
        let hulls: Vec<Hull> = classes.iter().map(|c| c.profile().hull).collect();
        for (&id, (ahead, starboard)) in ids[1..].iter().zip(close_order(&hulls)) {
            let station = at + forward * ahead + forward.perp() * starboard;
            farthest = farthest.max(ship(&b, id).body.pos.distance(station));
        }
    }
    assert!(
        farthest < 45.,
        "an escort fell {farthest:.0} m off her station"
    );
    assert!(ids.iter().all(|&id| !ship(&b, id).has_contact));
    let Some(Order::Guide { pace, ring: None }) = ship(&b, ids[0]).order else {
        panic!("the battleship leads, in close order");
    };
    // Coming on, the line keeps the pace of its slowest heavy ship.
    let slowest = classes
        .iter()
        .map(|c| c.profile().speed())
        .fold(f32::INFINITY, f32::min);
    let expected = APPROACH_PACE * slowest / Battleship.profile().speed();
    assert!((pace - expected.min(1.)).abs() < 1e-4, "{pace}");
}

#[test]
fn the_heaviest_ship_hoists_the_flag_and_is_built_to_carry_it() {
    let mut b = open_sea();
    let ids = squadron(
        &mut b,
        &[Cruiser, Destroyer, Destroyer],
        HER + Vec2::X * 3000.,
        Vec2::X,
    );
    assert!(ship(&b, ids[0]).flies_flag());
    assert!(ids[1..].iter().all(|&id| !ship(&b, id).flies_flag()));
    let mut sister = Raider::new(ship(&b, ids[0]).body, Cruiser);
    sister.reweigh(ship(&b, ids[0]).weight());
    let ratio = ship(&b, ids[0]).hull() / sister.hull();
    assert!((ratio - crate::fleet::FLAG_HULL).abs() < 0.01, "{ratio}");
}

#[test]
fn coming_on_the_light_ships_screen_the_line_from_her() {
    let mut b = open_sea();
    let ids = squadron(
        &mut b,
        &[Cruiser, Cruiser, Destroyer, Destroyer, Frigate],
        HER + Vec2::X * 3200.,
        Vec2::NEG_X,
    );
    let orders = lying_still(HER);
    for r in &mut b.raiders {
        r.has_contact = true;
        r.last_sighting = Some(HER);
    }
    // The destroyers have only a knot or two in hand on the cruisers, so it takes them
    // a couple of minutes to draw ahead.
    for _ in 0..1500 {
        b.step(0.1, &orders);
    }
    assert!(b.squadrons().all(|(_, deployed)| !deployed));
    let off = |id: u64| ship(&b, id).body.pos.distance(HER);
    // The destroyers lie between her and the cruisers, the frigate astern of them.
    for &screen in &ids[2..4] {
        assert!(
            off(screen) + 60. < off(ids[0]),
            "{} {}",
            off(screen),
            off(ids[0])
        );
    }
    assert!(
        off(ids[4]) > off(ids[0]) + 30.,
        "{} {}",
        off(ids[4]),
        off(ids[0])
    );
}

#[test]
fn in_reach_of_her_a_squadron_fans_out_into_a_line_of_battle_broadside_on() {
    let mut b = open_sea();
    let classes = [Battleship, Cruiser, Cruiser, Destroyer, Destroyer];
    let ids = squadron(&mut b, &classes, HER + Vec2::X * 760., Vec2::NEG_X);
    let orders = lying_still(HER);
    // Light quick deck guns, a round a second, that worry the destroyers without
    // crippling one short of her station: the stock guns' heavy rounds would.
    b.fit_secondaries(shipvivor_artillery::Secondaries {
        damage: 1,
        reload: 0.82,
        ..shipvivor_artillery::Secondaries::STOCK
    });
    for _ in 0..2400 {
        b.step(0.1, &orders);
    }
    assert!(b.squadrons().all(|(_, deployed)| deployed));
    let bearing = |id: u64| {
        let off = ship(&b, id).body.pos - HER;
        off.y.atan2(off.x)
    };
    // The guide wheels about her at her fighting range, and the line at theirs. The
    // destroyers press in closer on the wings, inside her secondaries' reach, and may
    // not live to be counted.
    assert!(ids[..3].iter().all(|&id| b.ship(id).is_some()));
    let afloat: Vec<u64> = ids
        .iter()
        .copied()
        .filter(|&id| b.ship(id).is_some())
        .collect();
    for &id in &afloat {
        let r = ship(&b, id);
        let range = r.body.pos.distance(HER);
        let (own, most) = if role(r.class) == Role::Wing {
            (PRESS * r.class.profile().range(), 1.45)
        } else {
            (line_range(r.class), 1.3)
        };
        assert!(
            (own * 0.75..own * most).contains(&range),
            "{:?} at {range:.0} m, her station lies at {own:.0} m",
            r.class
        );
    }
    // The line spreads across her bearing, the destroyers out on the wings.
    let guide = bearing(ids[0]);
    let turn = |angle: f32| (angle + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU);
    let spread: Vec<f32> = ids[..3]
        .iter()
        .map(|&id| turn(bearing(id) - guide))
        .collect();
    let (least, most) = spread
        .iter()
        .fold((f32::MAX, f32::MIN), |(lo, hi), &a| (lo.min(a), hi.max(a)));
    assert!(
        most - least > 0.5,
        "the line spans only {:.2} rad",
        most - least
    );
    // The wings swing round onto her quarters, far wider than the line.
    let wide = |id: u64| (bearing(id) - guide).cos();
    for &wing in afloat.iter().filter(|&&id| id == ids[3] || id == ids[4]) {
        assert!(wide(wing) < 0.5 && wide(wing) < wide(ids[1]).min(wide(ids[2])));
    }
    // Each lies broadside on to her, not bows on.
    for &id in &afloat {
        let r = ship(&b, id);
        let towards = (HER - r.body.pos).normalize();
        assert!(
            r.body.forward().dot(towards).abs() < 0.6,
            "{:?} is not broadside on",
            r.class
        );
    }
}

#[test]
fn a_squadron_weighs_as_one_and_shares_what_any_ship_of_it_sees() {
    let mut b = open_sea();
    // Spread far enough that only the leading destroyer has her in sight.
    let ids = squadron(
        &mut b,
        &[Cruiser, Destroyer],
        HER + Vec2::X * 1500.,
        Vec2::X,
    );
    let near = HER + Vec2::X * 600.;
    let destroyer = b.raiders.iter_mut().find(|r| r.body.id == ids[1]).unwrap();
    destroyer.body.pos = near;
    for r in &mut b.raiders {
        r.moor(0);
    }
    b.update_lookouts(0.1, HER);
    assert!(ids.iter().all(|&id| ship(&b, id).has_contact));
    assert!(
        ids.iter()
            .all(|&id| ship(&b, id).last_sighting == Some(HER))
    );
    // One of them has weighed, so the rest weigh with her.
    b.raiders[0].cast_off();
    b.keep_formation(0.1, HER);
    assert!(ids.iter().all(|&id| ship(&b, id).moored_at().is_none()));
}

#[test]
fn a_squadron_covers_its_flagship_adrift_and_scatters_once_she_is_sunk() {
    let mut b = open_sea();
    let ids = squadron(
        &mut b,
        &[Cruiser, Destroyer, Destroyer],
        HER + Vec2::X * 3000.,
        Vec2::X,
    );
    let orders = lying_still(HER);
    b.step(0.1, &orders);
    assert!(matches!(ship(&b, ids[0]).order, Some(Order::Guide { .. })));
    assert!(matches!(ship(&b, ids[1]).order, Some(Order::Keep(_))));
    // Her engine knocked out, she is adrift: the destroyers close round her, between her
    // and the ship.
    let flagship = b.raiders.iter_mut().find(|r| r.body.id == ids[0]).unwrap();
    let engine = (0..flagship.ship.compartments().len())
        .find(|&m| {
            flagship.ship.design().modules()[m]
                .fit
                .contains(&shipvivor_shipyard::Component::Engine)
        })
        .unwrap();
    let (fore, end) = flagship.ship.design().span(engine);
    let left = flagship.ship.compartments()[engine].structure();
    flagship.ship.strike_hull(0.5 * (fore + end), 0.7 * left);
    flagship.sync();
    assert!(flagship.is_disabled() && flagship.afloat());
    b.step(0.1, &orders);
    let at = ship(&b, ids[0]).body.pos;
    let toward = (HER - at).normalize();
    for &id in &ids[1..] {
        let Some(Order::Keep(station)) = ship(&b, id).order else {
            panic!("the destroyers cover her");
        };
        assert!((station.at - at).dot(toward) > 40., "{:?}", station.at - at);
    }
    // Once she is sunk, every ship sails for herself.
    b.raiders.retain(|r| r.body.id != ids[0]);
    b.step(0.1, &orders);
    assert!(ids[1..].iter().all(|&id| ship(&b, id).order.is_none()));
    assert_eq!(b.squadrons().count(), 0);
}

#[test]
fn a_ship_off_the_slips_joins_the_nearest_flotilla_under_its_flag() {
    let mut b = open_sea();
    let ids = squadron(
        &mut b,
        &[Cruiser, Destroyer],
        HER + Vec2::X * 3000.,
        Vec2::X,
    );
    let near = HER + Vec2::new(3000., 600.);
    b.spawn(Destroyer, near, near + Vec2::X);
    b.join_flotilla(b.serial);
    let far = HER + Vec2::new(3000., 2500.);
    b.spawn(Destroyer, far, far + Vec2::X);
    b.join_flotilla(b.serial);
    b.step(0.1, &lying_still(HER));
    let (ships, _) = b.squadrons().next().unwrap();
    assert_eq!(ships.len(), 3);
    assert!(ships.contains(&ids[0]) && ships.contains(&(b.serial - 1)));
    assert!(ship(&b, b.serial).order.is_none());
}

#[test]
fn the_regent_sends_her_screen_ahead_and_comes_up_with_her_line_once_it_is_broken() {
    use crate::{REGENT_SIGHTING, Sortie};
    let chart = Chart::classic([
        Vec2::new(0., -152.),
        Vec2::new(168., -424.),
        Vec2::new(496., -300.),
        Vec2::new(416., 76.),
        Vec2::new(72., 164.),
    ]);
    let mut b = Battle::regent_encounter(14., &chart);
    // Her screen is at sea, led by a cruiser and coming on to meet the ship, none of it
    // in reach yet. She holds back over the horizon.
    let (screen, _) = b.squadrons().next().expect("the screen's squadron");
    let screen = screen.to_vec();
    assert_eq!(screen.len(), super::super::REGENT_SCREEN.len());
    assert!(!b.raiders.iter().any(|r| r.class == Regent));
    assert_eq!(b.flagship(), Some(Sortie::Holding));
    assert_eq!(b.boss(), Some(Regent));
    for r in &b.raiders {
        assert!(
            r.body.pos.length() > r.class.reach(),
            "{:?} in reach",
            r.class
        );
    }
    for r in b.raiders.iter().filter(|r| screen.contains(&r.body.id)) {
        assert_eq!(r.last_sighting, Some(Vec2::ZERO), "{:?}", r.class);
    }
    // She waits until two in three of it are sunk.
    let orders = lying_still(Vec2::ZERO);
    for sunk in 1..=6 {
        b.raiders.retain(|r| r.body.id != screen[sunk]);
        b.step(1. / 30., &orders);
        assert_eq!(b.boss_ship().is_some(), sunk == 6, "{sunk} sunk");
    }
    let regent = b.boss_ship().unwrap();
    assert_eq!(regent.class, Regent);
    assert_eq!(b.flagship(), Some(Sortie::Sighted { at: b.at_sea() }));
    // A tick under way already, from as far off as she sighted the ship.
    assert!(regent.body.pos.length() >= REGENT_SIGHTING.0 - 1.);
    // She comes on at the head of her battle line, knowing where the ship is, and none
    // of it can reach her yet.
    let (fleet, _) = (b.squadrons())
        .find(|(ids, _)| ids.contains(&regent.body.id))
        .expect("her battle line");
    assert_eq!(fleet.len(), 4);
    let battleships = (b.raiders.iter())
        .filter(|r| fleet.contains(&r.body.id) && r.class == Battleship)
        .count();
    assert_eq!(battleships, 3);
    for r in b.raiders.iter().filter(|r| fleet.contains(&r.body.id)) {
        assert!(
            r.body.pos.length() > r.class.reach(),
            "{:?} in reach",
            r.class
        );
        assert_eq!(r.last_sighting, Some(Vec2::ZERO), "{:?}", r.class);
    }
    // A ship whose battery throws little meets her as designed.
    assert_eq!(
        regent.vessel().design().structure(),
        Regent.design().structure()
    );
}

#[test]
fn the_regent_comes_up_built_against_the_weight_of_fire_she_meets() {
    use crate::{REGENT_MATCH, regent_hardening};
    assert_eq!(regent_hardening(0.), 1.);
    assert_eq!(regent_hardening(REGENT_MATCH), 1.);
    // Built up against a heavier battery, though not quite in step with it.
    let (single, double) = (
        regent_hardening(10. * REGENT_MATCH),
        regent_hardening(20. * REGENT_MATCH),
    );
    assert!(
        single > 5. && double > single * 1.6 && double < single * 2.,
        "{single} {double}"
    );
    let chart = Chart::classic([
        Vec2::new(0., -152.),
        Vec2::new(168., -424.),
        Vec2::new(496., -300.),
        Vec2::new(416., 76.),
        Vec2::new(72., 164.),
    ]);
    let mut b = Battle::regent_encounter(14., &chart);
    b.raiders.clear();
    // Fifteen-inch rounds loading in a third of a second, from every barrel aboard.
    let orders = Orders {
        reload: 0.3,
        shell: MainShell {
            bore: 11,
            ..MainShell::STOCK
        },
        ..lying_still(Vec2::ZERO)
    };
    let fire = b.weight_of_fire(&orders);
    let barrels: usize = b.main_mounts().iter().map(|m| m.layout().count()).sum();
    assert!((fire - barrels as f32 * 13. / 0.3).abs() < 0.01, "{fire}");
    b.step(1. / 30., &orders);
    let regent = b.boss_ship().expect("she has come up");
    let factor = regent_hardening(fire);
    // Loaders past what the trigger can walk through add nothing more.
    let quicker = Orders {
        reload: 0.01,
        ..orders
    };
    let most = crate::MOST_ROUNDS_A_SECOND * 13.;
    assert!((b.weight_of_fire(&quicker) - most).abs() < 0.01);
    let built = regent.vessel().design().structure();
    assert!((built / Regent.design().structure() - factor).abs() < 1e-3);
    // Her turrets and her strakes are built up with her hull.
    let turret = |ship: &shipvivor_shipyard::Ship| {
        ship.design()
            .strength(shipvivor_shipyard::Component::MainGun)
            .unwrap()
    };
    let designed = shipvivor_shipyard::Ship::new(Regent.design());
    assert!((turret(regent.vessel()) / turret(&designed) - factor).abs() < 1e-3);
    assert!(regent.strakes().iter().all(|s| s.on()));
}
