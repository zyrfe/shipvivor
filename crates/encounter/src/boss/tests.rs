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

#[test]
#[ignore]
fn print_hull_stations() {
    for kind in [BossKind::Lance, BossKind::Cathedral, BossKind::MineMother] {
        let (b, _, id) = sea(kind);
        let r = b.raiders.iter().find(|r| r.body.id == id).unwrap();
        let p = r.class.profile();
        println!("{:?} {:?} radius {} bow {} stern {} deck {} gun_scale {} barrels {}", kind, r.class, p.hull.radius, p.hull.bow, p.hull.stern, p.deck, p.gun_scale, r.barrels());
        for g in r.guns() { println!("  gun {:?}", g.offset()); }
        for s in &r.secondaries { println!("  sec {:?}", s.offset()); }
    }
}
