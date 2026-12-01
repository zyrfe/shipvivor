//! Oilers and ammunition ships: what they bring their yards, what they leak, and how
//! they go up.
use super::*;

/// Open water well clear of the sector's islands and harbours.
const SEA: Vec2 = Vec2::new(2000., 2000.);
const DT: f32 = 1. / 60.;

/// A sector with nobody in it, and nothing sailing from its yards.
fn quiet() -> Battle {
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
    b.next_wave = 1e6;
    for port in &mut b.ports {
        port.convoy_clock = 1e6;
        port.supply_clock = 1e6;
        port.coaster_clock = 1e6;
    }
    for gun in &mut b.wing_guns {
        gun.reload = 1e6;
    }
    b
}

/// Breakwater lying stopped at `player`, holding her fire.
fn orders(player: Vec2) -> Orders {
    Orders {
        player,
        heading: 0.,
        speed: 0.,
        hull: Hull::CRUISER,
        aim: Aim::Hold,
        reload: 1e6,
        shell: MainShell::STOCK,
    }
}

fn ship(b: &Battle, class: EnemyClass) -> Option<&Raider> {
    b.raiders.iter().find(|r| r.class == class)
}

/// Shoot her hull through amidships until she has `left` of it.
fn batter(r: &mut Raider, left: f32) {
    let hull = r.class.profile().hull;
    let length = hull.bow + hull.stern;
    for blow in 0..10_000 {
        if r.vessel().integrity() <= left {
            return;
        }
        // Along her whole length in turn, so no one module is shot out first.
        let along = hull.bow - length * ((blow % 9) as f32 + 0.5) / 9.;
        let at = r.body.pos + r.body.forward() * along;
        r.hit_hull(at, 0.05);
    }
    panic!("her hull would not come down to {left}");
}

#[test]
fn an_ammunition_ship_going_up_sinks_a_destroyer_alongside_and_staves_in_breakwater() {
    let mut b = quiet();
    b.spawn(EnemyClass::AmmoShip, SEA, SEA + Vec2::X);
    b.spawn(
        EnemyClass::Destroyer,
        SEA + Vec2::new(0., 28.),
        SEA + Vec2::new(1., 28.),
    );
    b.spawn(
        EnemyClass::Battleship,
        SEA + Vec2::new(0., 85.),
        SEA + Vec2::new(1., 85.),
    );
    let player = SEA + Vec2::new(0., -45.);
    let battleship = b.raiders[2].hull();
    b.raiders[0].blow_up();
    let events = b.step(DT, &orders(player));
    assert!(
        b.effects
            .iter()
            .any(|fx| fx.kind == EffectKind::MagazineBlast),
        "she goes up"
    );
    assert!(ship(&b, EnemyClass::AmmoShip).is_none());
    // The destroyer is wrecked where she lay: she goes down within the tick after.
    let dd = ship(&b, EnemyClass::Destroyer);
    assert!(
        dd.is_none_or(|r| !r.afloat()),
        "the destroyer alongside goes down"
    );
    let bb = ship(&b, EnemyClass::Battleship).expect("the battleship outlasts it");
    assert!(bb.hull() < battleship, "but is hurt");
    assert!(
        events.damage >= 10,
        "Breakwater close by is staved in: {}",
        events.damage
    );
    assert!(events.blows.iter().all(|blow| blow.calibre.is_none()));
}

#[test]
fn the_blast_falls_away_to_nothing_at_its_reach() {
    assert_eq!(magazine::blast_share(0.), 1.);
    assert_eq!(magazine::blast_share(MAGAZINE_BLAST.core), 1.);
    assert!(magazine::blast_share(60.) > 0. && magazine::blast_share(60.) < 0.5);
    assert_eq!(magazine::blast_share(MAGAZINE_BLAST.reach), 0.);
    let mut b = quiet();
    b.spawn(EnemyClass::AmmoShip, SEA, SEA + Vec2::X);
    b.raiders[0].blow_up();
    let far = SEA + Vec2::new(0., MAGAZINE_BLAST.reach + 40.);
    assert_eq!(b.step(DT, &orders(far)).damage, 0);
}

#[test]
fn one_ammunition_ship_going_up_sets_off_another_beside_her() {
    let mut b = quiet();
    b.spawn(EnemyClass::AmmoShip, SEA, SEA + Vec2::X);
    b.spawn(
        EnemyClass::AmmoShip,
        SEA + Vec2::new(0., 26.),
        SEA + Vec2::new(1., 26.),
    );
    b.raiders[0].blow_up();
    let player = SEA + Vec2::new(0., -400.);
    let mut blasts = 0;
    for _ in 0..30 {
        b.step(DT, &orders(player));
        blasts += (b.effects.iter())
            .filter(|fx| fx.kind == EffectKind::MagazineBlast && fx.age == 0.)
            .count();
    }
    assert_eq!(blasts, 2);
}

#[test]
fn a_badly_hurt_ammunition_ship_cooks_off_until_her_magazines_go() {
    let mut b = quiet();
    b.spawn(EnemyClass::AmmoShip, SEA, SEA + Vec2::X);
    batter(&mut b.raiders[0], 0.5);
    assert!(b.raiders[0].cooking_off());
    let player = SEA + Vec2::new(0., -400.);
    let mut bursts = 0;
    for _ in 0..(8. / DT) as usize {
        b.step(DT, &orders(player));
        bursts += (b.effects.iter())
            .filter(|fx| fx.kind == EffectKind::Burst && fx.age == 0.)
            .count();
    }
    assert!(bursts >= 3, "{bursts} cook-offs");
    assert!(
        ship(&b, EnemyClass::AmmoShip).is_some(),
        "still afloat above the mark"
    );
    batter(&mut b.raiders[0], 0.2);
    let mut gone = false;
    for _ in 0..(40. / DT) as usize {
        b.step(DT, &orders(player));
        if ship(&b, EnemyClass::AmmoShip).is_none() {
            gone = true;
            break;
        }
    }
    assert!(gone, "near gone, a cook-off sets off her magazines");
    assert!(
        b.effects
            .iter()
            .any(|fx| fx.kind == EffectKind::MagazineBlast)
    );
}

#[test]
fn a_holed_oiler_trails_oil_and_dumps_the_rest_as_she_sinks() {
    let mut b = quiet();
    b.spawn(EnemyClass::Tanker, SEA, SEA + Vec2::X * 500.);
    let player = SEA + Vec2::new(0., -400.);
    b.step(DT, &orders(player));
    assert!(b.slicks.is_empty(), "sound, she leaks nothing");
    batter(&mut b.raiders[0], 0.6);
    for _ in 0..(10. / DT) as usize {
        b.step(DT, &orders(player));
    }
    let trailed = b.slicks.len();
    assert!(trailed >= 5, "{trailed} patches");
    assert!(
        b.slicks.iter().all(|s| !s.alight()),
        "nothing has lit it yet"
    );
    b.raiders[0].blow_up();
    b.step(DT, &orders(player));
    assert!(b.slicks.len() >= trailed + 5, "her tanks go over the side");
}

#[test]
fn a_burst_lights_the_oil_and_the_fire_runs_on_to_the_patches_it_touches() {
    let mut b = quiet();
    for k in 0..4 {
        b.spill_oil(SEA + Vec2::X * (k as f32 * 9.), 20.);
    }
    let player = SEA + Vec2::new(0., -400.);
    b.step(DT, &orders(player));
    assert!(b.slicks.iter().all(|s| !s.alight()));
    b.effects.push(Effect {
        body: body(&mut b.serial, SEA, 0.),
        kind: EffectKind::Torpedoed,
        height: 0.,
        age: 0.,
    });
    b.tend_oil(DT, player, &mut Events::default());
    assert_eq!(
        b.slicks.iter().filter(|s| s.alight()).count(),
        2,
        "it lights where it fell"
    );
    for _ in 0..(6. / DT) as usize {
        b.step(DT, &orders(player));
    }
    assert!(
        b.slicks.iter().all(Slick::alight),
        "and runs on along the oil"
    );
    for _ in 0..((BURN_TIME + 2.) / DT) as usize {
        b.step(DT, &orders(player));
    }
    assert!(b.slicks.is_empty(), "until it has burnt away");
}

#[test]
fn burning_oil_burns_the_ships_in_it_and_breakwater_too() {
    let mut b = quiet();
    b.spill_oil(SEA, 30.);
    let player = SEA + Vec2::new(60., 0.);
    b.spill_oil(player, 30.);
    // A freighter, which keeps afloat as the fire takes a compartment.
    b.spawn(EnemyClass::Freighter, SEA, SEA + Vec2::Y);
    b.raiders[0].has_contact = false;
    let sound = b.raiders[0].hull();
    b.ignite(SEA, 0.);
    b.ignite(player, 0.);
    let mut damage = 0;
    for _ in 0..(6. / DT) as usize {
        b.raiders[0].body.pos = SEA;
        damage += b.step(DT, &orders(player)).damage;
    }
    assert!(
        b.raiders[0].hull() < sound - 3.,
        "{} of {sound}",
        b.raiders[0].hull()
    );
    assert!(damage >= 4, "{damage}");
}

#[test]
fn a_shell_falling_in_oil_may_light_it_and_may_not() {
    let mut lit = 0;
    for k in 0..40_u64 {
        let mut b = quiet();
        b.spill_oil(SEA, 30.);
        b.serial += k * 101;
        b.effects.push(Effect {
            body: body(&mut b.serial, SEA, 0.),
            kind: EffectKind::Splash,
            height: 0.,
            age: 0.,
        });
        b.tend_oil(DT, SEA + Vec2::Y * 400., &mut Events::default());
        lit += usize::from(b.slicks[0].alight());
    }
    assert!((4..=24).contains(&lit), "{lit} of 40");
}

#[test]
fn supply_ships_landing_their_cargo_fuel_and_gun_the_yards_next_ships() {
    let mut b = quiet();
    let port = 0;
    let berth = b.ports[port].berth();
    for class in [EnemyClass::Tanker, EnemyClass::AmmoShip] {
        b.spawn(class, berth, berth + Vec2::X);
        b.raiders.last_mut().unwrap().cargo_run = Some((port, berth));
    }
    b.receive_convoys();
    assert!(b.raiders.is_empty(), "both made port and unloaded");
    assert_eq!(b.ports[port].fuel_held(), SUPPLY_ISSUE);
    assert_eq!(b.ports[port].shell_held(), SUPPLY_ISSUE);
    let stock = Raider::new(body(&mut b.serial, SEA, 0.), EnemyClass::Destroyer);
    let mut supplied = Raider::new(body(&mut b.serial, SEA, 0.), EnemyClass::Destroyer);
    let (fuel, shell) = b.ports[port].issue();
    supplied.supply(fuel, shell);
    assert!(supplied.fuelled() && supplied.armed());
    assert!((supplied.top_speed() / stock.top_speed() - FUELLED_SPEED).abs() < 1e-4);
    assert!(supplied.round_damage() > stock.round_damage());
    assert_eq!(b.ports[port].fuel_held(), SUPPLY_ISSUE - 1);
    // A merchant takes no shell for guns she hasn't got.
    let mut oiler = Raider::new(body(&mut b.serial, SEA, 0.), EnemyClass::Tanker);
    oiler.supply(true, true);
    assert!(!oiler.armed());
}

#[test]
fn a_roused_yard_calls_for_an_oiler_and_an_ammunition_ship_by_turns() {
    let mut b = quiet();
    for port in &mut b.ports {
        port.supply_clock = 0.;
        port.roused = true;
    }
    let player = SEA + Vec2::new(0., -400.);
    b.send_supply_ships(DT, player);
    let sent: Vec<EnemyClass> = b.raiders.iter().map(|r| r.class).collect();
    assert!(sent.contains(&EnemyClass::Tanker), "{sent:?}");
    assert!(sent.iter().all(|c| c.is_supply_ship()));
    for r in &b.raiders {
        assert!(r.destination_port().is_some());
    }
    // Once the first is gone, the next call is for the other.
    b.raiders.clear();
    for port in &mut b.ports {
        port.supply_clock = 0.;
    }
    b.send_supply_ships(DT, player);
    assert!(b.raiders.iter().any(|r| r.class == EnemyClass::AmmoShip));
}

/// Hits a cruiser lying `range` metres off lands on Breakwater stopped over `seconds`,
/// with a bank of smoke kept hanging across the line between them or not.
fn hits_through(screened: bool, range: f32, seconds: f32) -> u32 {
    let mut b = quiet();
    let player = SEA + Vec2::new(0., -range);
    b.spawn(EnemyClass::Cruiser, SEA, SEA + Vec2::X);
    let mut hits = 0;
    for _ in 0..(seconds / DT) as usize {
        b.raiders[0].body.pos = SEA;
        b.raiders[0].has_contact = true;
        b.soot.clear();
        if screened {
            for k in 1..4 {
                let at = SEA.lerp(player, k as f32 / 4.);
                b.soot.push(pall::Soot::hanging(at.extend(3.).xzy(), 1.));
            }
        }
        hits += u32::from(b.step(DT, &orders(player)).damage);
    }
    hits
}

#[test]
fn an_enemy_firing_through_the_smoke_of_burning_oil_lays_his_rounds_blind() {
    let clear = hits_through(false, 250., 40.);
    let screened = hits_through(true, 250., 40.);
    eprintln!("hits in the clear {clear}, through the smoke {screened}");
    assert!(clear >= 6, "in the clear she is hit: {clear}");
    assert!(
        screened * 5 <= clear,
        "behind the smoke she is all but spared: {screened} of {clear}"
    );
}

#[test]
fn burning_oil_sends_its_smoke_off_downwind() {
    let mut b = quiet();
    b.set_wind(Vec2::new(4., 0.));
    for k in 0..4 {
        b.spill_oil(SEA + Vec2::Y * (k as f32 * 9. - 13.5), 30.);
    }
    b.ignite(SEA, 30.);
    let player = SEA + Vec2::new(0., -400.);
    for _ in 0..(12. / DT) as usize {
        b.step(DT, &orders(player));
    }
    assert!(b.soot().len() > 10, "{}", b.soot().len());
    let lee = b.soot().iter().filter(|s| s.at.x > SEA.x + 15.).count();
    let windward = b.soot().iter().filter(|s| s.at.x < SEA.x - 15.).count();
    assert!(lee > 3 && windward == 0, "{lee} downwind, {windward} up");
    assert!(b.soot().iter().all(|s| s.at.y < 8.), "it rolls low over the water");
    // Seen across the bank it lays, a battery downwind of the fire is blind to her.
    let behind = SEA + Vec2::new(30., -40.);
    let gun = (SEA + Vec2::new(30., 60.)).extend(6.).xzy();
    assert!(b.screened(gun, behind) > 0.5, "{}", b.screened(gun, behind));
    let open = SEA + Vec2::new(-60., -40.);
    let clear_gun = (SEA + Vec2::new(-60., 60.)).extend(6.).xzy();
    assert!(b.screened(clear_gun, open) < 0.05);
}
