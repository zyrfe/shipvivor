use super::*;

fn battle() -> Battle {
    Battle::for_route(
        14.,
        [
            (0., -152.),
            (168., -424.),
            (496., -300.),
            (416., 76.),
            (72., 164.),
        ]
        .map(Vec2::from),
    )
}
use shipvivor_shipyard::{Component, Design, State};

/// A battle with no other ships, no land and no raids coming, and a ship of `class` lying
/// at `center` heading north.
fn alone_with(class: EnemyClass, center: Vec2) -> Battle {
    let mut b = battle();
    b.raiders.clear();
    b.landmarks.clear();
    b.next_wave = 1000.;
    b.spawn(class, center, center + Vec2::NEG_Y);
    b
}

/// A slug fired level from `from` towards `to`, at deck height.
fn slug(from: Vec2, to: Vec2) -> SlugLine {
    SlugLine {
        start: from.extend(1.5).xzy(),
        dir: (to - from).normalize(),
        fall: 0.,
        reach: 2000.,
    }
}

#[test]
fn a_slug_goes_clean_through_every_ship_on_its_line_and_wrecks_what_stands_there() {
    let center = Vec2::new(-75., -125.);
    let mut b = alone_with(EnemyClass::Destroyer, center);
    let beyond = center + Vec2::NEG_X * 30.;
    b.spawn(EnemyClass::Destroyer, beyond, beyond + Vec2::NEG_Y);
    let intact: Vec<f32> = b.raiders.iter().map(Raider::hull).collect();
    // Square across both of them through the forward gun.
    let gun = b.raiders[0].guns[0].base(&b.raiders[0].body, EnemyClass::Destroyer.profile());
    let from = Vec2::new(gun.x + 300., gun.z);
    let mut events = Events::default();
    b.fire_slug(slug(from, gun.xz()), rail_blow(8), &mut events);
    assert_eq!(events.hits, 2);
    for (r, was) in b.raiders.iter().zip(&intact) {
        // A destroyer's module is wrecked outright, whatever it had.
        let module = r.vessel().design().module_structure(1);
        assert!(r.hull() <= *was - 0.99 * module, "{} of {was}", r.hull());
        assert_eq!(r.rail_holes().len(), 1);
        let hole = r.rail_holes()[0];
        // A tunnel right across her, low in her sides.
        assert!((hole.entry.x - hole.exit.x).abs() > 3., "{hole:?}");
        let deck = r.class.profile().deck;
        assert!(hole.entry.y > 0. && hole.entry.y < deck);
    }
    // The gun it went through is knocked out.
    assert!(!b.raiders[0].guns[0].live());
    // So is everything else standing in the module it crossed: her forward module's
    // fittings are all out.
    let r = &b.raiders[0];
    let ship = r.vessel();
    let bow = EnemyClass::Destroyer.profile().hull.bow;
    let module = ship.design().module_at(bow + r.rail_holes()[0].entry.z);
    for index in 0..ship.design().modules()[module].fit.len() {
        let berth = shipvivor_shipyard::Berth { module, index };
        assert_eq!(ship.state(berth), State::Out, "{berth:?}");
    }
    // It is heard and seen at the muzzle, where it went in and came out, and where it
    // came down far beyond.
    let rail = (b.effects.iter()).find(|fx| matches!(fx.kind, EffectKind::Rail { .. }));
    let Some(EffectKind::Rail { length, .. }) = rail.map(|fx| fx.kind) else {
        panic!("no rail effect");
    };
    assert!(length >= 3000, "{length}");
    let pierced = (b.effects.iter())
        .filter(|fx| matches!(fx.kind, EffectKind::Armor { .. }))
        .count();
    assert_eq!(pierced, 4);
}

#[test]
fn raking_a_battleship_end_to_end_guts_her_where_a_broadside_slug_hulls_a_module() {
    let center = Vec2::new(-75., -125.);
    let lost = |from: Vec2| {
        let mut b = alone_with(EnemyClass::Battleship, center);
        let before = b.raiders[0].hull();
        b.fire_slug(slug(from, center), rail_blow(8), &mut Events::default());
        let r = &b.raiders[0];
        (before - r.hull(), if r.afloat() { r.live_guns() } else { 0 })
    };
    let (broadside, guns_left) = lost(center + Vec2::X * 300.);
    // A broadside slug tears off the strake over each hole it makes in her side.
    let mut b = alone_with(EnemyClass::Battleship, center);
    let hung = (b.raiders[0].strakes().iter()).filter(|s| s.on()).count();
    b.fire_slug(slug(center + Vec2::X * 300., center), rail_blow(8), &mut Events::default());
    let left = (b.raiders[0].strakes().iter()).filter(|s| s.on()).count();
    assert_eq!(left, hung - 2, "one a side");
    let (raked, raked_guns) = lost(center + Vec2::NEG_Y * 300.);
    // A broadside slug wrecks the module it crosses, all 21 points of it.
    assert!(broadside >= 20., "{broadside}");
    // A rake guts more than two of her citadel's compartments, which sends her down
    // before the slug is through the rest.
    assert!(raked > 2.5 * broadside, "{raked} {broadside}");
    // Every turret on her centreline goes with a rake, or she goes down under them.
    assert!(raked_guns < guns_left, "{raked_guns} {guns_left}");
    assert_eq!(raked_guns, 0);
}

#[test]
fn a_boss_gives_up_only_a_share_of_her_hull_to_one_slug() {
    let center = Vec2::new(-230., 75.);
    for class in [EnemyClass::Commodore, EnemyClass::Parliament, EnemyClass::Regent] {
        let mut b = alone_with(class, center);
        let full = b.raiders[0].vessel().design().structure();
        let before = b.raiders[0].hull();
        // End to end, through every module she has.
        b.fire_slug(
            slug(center + Vec2::NEG_Y * 400., center),
            rail_blow(18),
            &mut Events::default(),
        );
        let r = &b.raiders[0];
        let lost = before - r.hull();
        assert!(lost > 0., "{class:?}");
        assert!(lost <= RAIL_BOSS_SHARE * full + 1e-3, "{class:?} {lost} of {full}");
        assert!(r.afloat(), "{class:?}");
        // She fights on.
        assert!(r.live_guns() > 0, "{class:?}");
    }
}

#[test]
fn the_rail_turret_charges_slowly_and_fires_a_slug_not_a_shell() {
    let mut b = battle();
    b.raiders.clear();
    b.landmarks.clear();
    b.next_wave = 1000.;
    let target = Vec2::new(175., 0.);
    b.spawn(EnemyClass::Destroyer, target, target + Vec2::NEG_Y);
    let mut design = Design::breakwater();
    let bow = (design.modules().iter())
        .position(|m| m.fit.contains(&Component::MainGun))
        .unwrap();
    let house = design.modules()[bow].gunhouse;
    design
        .rearm(
            bow,
            shipvivor_shipyard::Gunhouse {
                rail: true,
                ..house
            },
        )
        .unwrap();
    b.fit_design(&design, |_| (MainShell::STOCK, TurretLayout::Single));
    let orders = Orders {
        player: Vec2::ZERO,
        heading: 0.,
        speed: 0.,
        hull: Hull::CRUISER,
        aim: Aim::Track(target.extend(1.7).xzy()),
        reload: 3.,
        shell: MainShell::STOCK,
    };
    let mut orders = orders;
    let dt = 1. / 60.;
    // Laid on her as she comes on.
    for _ in 0..360 {
        orders.aim = Aim::Track(b.raiders[0].body.pos.extend(1.7).xzy());
        b.step(dt, &orders);
    }
    let before = b.raiders[0].hull();
    b.order_volley(Volley::Salvo);
    let events = b.step(dt, &orders);
    let rail = (b.main_mounts.iter()).position(MainMount::rail).unwrap();
    assert!((b.main_mounts[rail].reload_left(0) - RAIL_RELOAD).abs() < 0.1);
    // The rail's slug struck at once and left no shell in the air: a destroyer struck
    // through her middle goes down. The other turret fired a shell as ever.
    assert_eq!(events.hits, 1);
    match b.raiders.first() {
        Some(r) => assert!(r.hull() < before && r.rail_holes().len() == 1),
        None => assert_eq!(events.sunk, 1),
    }
    let shells = (b.shots.iter()).filter(|s| s.battery == Battery::Main).count();
    assert_eq!(shells, 1);
}
