use super::*;
use crate::{Aim, Hull, MainShell};

fn sea(kind: BossKind) -> (Battle, Orders, u64) {
    let mut b = Battle::for_route(
        14.,
        [
            (0., -152.),
            (168., -424.),
            (496., -300.),
            (416., 76.),
            (72., 164.),
        ]
        .map(Vec2::from),
    );
    b.raiders.clear();
    // The test sea lies well off the route, where the floe's bounds would cull ice.
    b.unbound_ice();
    let player = Vec2::new(2600., 2600.);
    let orders = Orders {
        player,
        heading: 0.,
        speed: 0.,
        hull: Hull::CRUISER,
        aim: Aim::Hold,
        reload: 3.2,
        shell: MainShell::STOCK,
    };
    let id = b
        .dev_boss(kind, player + Vec2::new(300., -650.), 0.6, player)
        .unwrap();
    (b, orders, id)
}

#[test]
fn every_boss_telegraphs_and_lands_her_attacks() {
    for kind in BossKind::ALL {
        let (mut b, orders, _) = sea(kind);
        let bergs = b.icebergs().len();
        let (mut marked, mut hurt, mut held) = (false, 0_u32, false);
        for _ in 0..60 * 90 {
            let events = b.step(1. / 60., &orders);
            marked |= !b.boss_marks().is_empty();
            hurt += u32::from(events.damage);
            held |= b.grip(orders.player) < 0.9;
        }
        assert!(marked, "{kind:?} never telegraphed an attack");
        if kind == BossKind::IceQueen {
            assert!(held, "the ice queen never froze the sea under her");
            assert!(b.icebergs().len() > bergs, "the ice queen raised no bergs");
        } else {
            assert!(hurt > 0, "{kind:?} never hurt a ship lying still");
        }
    }
}

#[test]
fn the_lance_swings_onto_the_ship_and_burns_her() {
    let (mut b, orders, id) = sea(BossKind::Lance);
    let mut fired = false;
    for _ in 0..60 * 30 {
        b.step(1. / 60., &orders);
        if let Some((LanceStage::Firing, _)) = b.rig(id).and_then(Rig::lance) {
            fired = true;
            let r = b.raiders.iter().find(|r| r.body.id == id).unwrap();
            let line = r.body.forward();
            let to = (orders.player - r.body.pos).normalize();
            assert!(line.dot(to) > 0.95, "she fired off the ship's bearing");
        }
    }
    assert!(fired, "the lance never fired");
}

#[test]
fn a_full_send_only_carries_a_boss_through_one_gate() {
    let (mut b, orders, id) = sea(BossKind::Lance);
    b.step(1. / 60., &orders);
    b.guard_bosses();
    let r = b.raiders.iter_mut().find(|r| r.body.id == id).unwrap();
    for _ in 0..200 {
        let at = r.body.pos;
        r.hit_bare_hull(at, 400.);
    }
    let mut events = Events::default();
    b.hold_gates(&mut events);
    let r = b.raiders.iter().find(|r| r.body.id == id).unwrap();
    assert!(r.afloat());
    assert_eq!(events.boss_phase, Some(1));
    let rig = b.rig(id).unwrap();
    assert_eq!(rig.phase, 1);
    assert!(rig.ward > 0.);
    // Warded, she shrugs off the next as well.
    let before = r.hull();
    b.guard_bosses();
    let r = b.raiders.iter_mut().find(|r| r.body.id == id).unwrap();
    let at = r.body.pos;
    r.hit_bare_hull(at, 400.);
    b.hold_gates(&mut events);
    let r = b.raiders.iter().find(|r| r.body.id == id).unwrap();
    assert_eq!(r.hull(), before);
}

#[test]
fn a_whirlpool_sets_the_water_round_her() {
    let (mut b, orders, id) = sea(BossKind::Maelstrom);
    let mut strongest = 0_f32;
    for _ in 0..60 * 30 {
        b.step(1. / 60., &orders);
        let at = b
            .raiders
            .iter()
            .find(|r| r.body.id == id)
            .map(|r| r.body.pos);
        if let Some(z) = b.zones().iter().find(|z| z.kind == ZoneKind::Whirl) {
            let probe = z.at + Vec2::new(150., 0.);
            strongest = strongest.max(b.whirl(probe).length());
            let _ = at;
        }
    }
    assert!(strongest > 2., "the whirlpool never spun up: {strongest}");
}

fn ship(b: &Battle, id: u64) -> &Raider {
    b.raiders.iter().find(|r| r.body.id == id).unwrap()
}

/// Wreck ship `id` well past any gate in one tick, the way a full send would.
fn full_send(b: &mut Battle, id: u64) -> Events {
    b.guard_bosses();
    let r = b.raiders.iter_mut().find(|r| r.body.id == id).unwrap();
    for _ in 0..200 {
        let at = r.body.pos;
        r.hit_bare_hull(at, 400.);
    }
    let mut events = Events::default();
    b.hold_gates(&mut events);
    events
}

#[test]
fn a_twin_keeps_her_consort_on_her_starboard_beam() {
    let (mut b, orders, id) = sea(BossKind::Twin);
    let consort = b
        .rigs()
        .iter()
        .find(|r| r.part == Part::Consort { lead: id })
        .expect("she put to sea alone")
        .id;
    for _ in 0..60 * 20 {
        b.step(1. / 60., &orders);
        let (lead, other) = (ship(&b, id), ship(&b, consort));
        let off = other.body.pos - lead.body.pos;
        assert!(
            (off.length() - TWIN_SPAN).abs() < 1.,
            "the yoke slipped: {off}"
        );
        assert!(
            off.dot(lead.body.forward().perp()) > 0.,
            "her consort is not to starboard"
        );
        assert!((other.body.heading - lead.body.heading).abs() < 1e-3);
    }
}

#[test]
fn the_train_follows_her_engine_and_holds_her_gate_until_barges_are_cut() {
    let (mut b, orders, id) = sea(BossKind::Train);
    let cars: Vec<u64> = b
        .rigs()
        .iter()
        .filter(|r| matches!(r.part, Part::Car { engine, .. } if engine == id))
        .map(|r| r.id)
        .collect();
    assert_eq!(cars.len(), CarRole::TRAIN.len());
    for _ in 0..60 * 20 {
        b.step(1. / 60., &orders);
    }
    // Each barge rides astern of the one before.
    let mut ahead = ship(&b, id).body.pos;
    for &car in &cars {
        let at = ship(&b, car).body.pos;
        let gap = at.distance(ahead);
        assert!(
            gap > 25. && gap < 60.,
            "a barge strayed: {gap} m off the car ahead"
        );
        ahead = at;
    }
    // Coupled, a full send can't break her first gate.
    let events = full_send(&mut b, id);
    assert_eq!(events.boss_phase, None);
    assert!(b.rig(id).unwrap().coupled > 0.);
    // Two barges cut away, it can.
    for &car in &cars[..2] {
        b.dev_sink(car, None).unwrap();
    }
    let events = full_send(&mut b, id);
    assert_eq!(events.boss_phase, Some(1));
    assert!(ship(&b, id).afloat());
}

#[test]
fn the_mothership_launches_boats_and_her_wrecked_gate_hurts_her() {
    let (mut b, orders, id) = sea(BossKind::Mothership);
    let before = b.raiders.len();
    let mut gate = None;
    for _ in 0..60 * 30 {
        b.step(1. / 60., &orders);
        if let Some(i) = b.boss_works().iter().position(|w| w.kind == WorkKind::Gate) {
            gate = Some(i);
            break;
        }
    }
    let gate = gate.expect("her dock gate never opened");
    for _ in 0..60 * 4 {
        b.step(1. / 60., &orders);
    }
    assert!(b.raiders.len() > before, "no boats came out of her dock");
    let hull = ship(&b, id).hull();
    let gate = gate.min(b.boss_works().len() - 1);
    let wrecked = b
        .rigs
        .strike_work(gate, 999)
        .expect("the gate stood a broadside");
    let mut events = Events::default();
    b.work_wrecked(wrecked, &mut events);
    assert!(b.rig(id).unwrap().jammed);
    assert!(
        ship(&b, id).hull() < hull,
        "wrecking her gate cost her nothing"
    );
}

#[test]
fn the_monitor_dives_out_of_reach_and_comes_up_firing() {
    let (mut b, orders, id) = sea(BossKind::Monitor);
    let (mut under, mut fired) = (false, false);
    for _ in 0..60 * 60 {
        b.step(1. / 60., &orders);
        under |= b.rigs.submerged(id);
        fired |= b.torpedoes().iter().any(|t| t.fired_by == Some(id));
        if under && fired {
            break;
        }
    }
    assert!(under, "she never went under");
    assert!(fired, "she never fired her tubes");
}

#[test]
fn the_fortress_lies_at_anchor_and_raises_batteries_at_her_gate() {
    let (mut b, orders, id) = sea(BossKind::Fortress);
    let home = ship(&b, id).body.pos;
    for _ in 0..60 * 10 {
        b.step(1. / 60., &orders);
    }
    assert!(
        ship(&b, id).body.pos.distance(home) < 1.,
        "she weighed anchor"
    );
    assert!(b.boss_works().is_empty());
    full_send(&mut b, id);
    for _ in 0..60 * 12 {
        b.step(1. / 60., &orders);
    }
    let batteries = b
        .boss_works()
        .iter()
        .filter(|w| w.kind == WorkKind::Battery)
        .count();
    assert_eq!(batteries, 2, "she raised no batteries at her first gate");
    assert!(b.boss_works().iter().all(|w| w.rise >= 1.));
}

#[test]
fn the_crawler_and_the_hurler_raise_ice_in_the_ships_way() {
    for kind in [BossKind::Crawler, BossKind::Hurler] {
        let (mut b, orders, _) = sea(kind);
        let bergs = b.icebergs().len();
        for _ in 0..60 * 30 {
            b.step(1. / 60., &orders);
        }
        assert!(b.icebergs().len() > bergs, "{kind:?} raised no ice");
    }
}
