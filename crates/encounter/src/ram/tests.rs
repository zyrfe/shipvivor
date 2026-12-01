use super::*;
use crate::{Aim, EnemyClass, MainShell};
use shipvivor_shipyard::{Design, Founder};

/// The heavy destroyer's hull as the battle sees it.
fn destroyer() -> Hull {
    Hull::breakwater(&Design::heavy_destroyer())
}

/// A battle with nothing in it but a ship of `class` lying still across her track,
/// `gap` metres clear of her stem, with no guns, raids or land to get in the way.
fn lying_across(class: EnemyClass, hull: Hull, gap: f32) -> Battle {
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
    b.landmarks.clear();
    b.next_wave = 1000.;
    for gun in &mut b.wing_guns {
        gun.reload = 1000.;
    }
    let at = Vec2::new(0., -(hull.bow + class.profile().hull.radius + gap));
    b.spawn(class, at, at + Vec2::X);
    for r in &mut b.raiders {
        r.way = Vec2::ZERO;
    }
    b
}

/// Steam north into whatever lies ahead at `speed` for `ticks`. Returns the hull she
/// lost and the ships sunk.
fn ram(b: &mut Battle, hull: Hull, speed: f32, ticks: usize) -> (u16, u16) {
    let dt = 1. / 60.;
    let (mut pos, mut speed) = (Vec2::ZERO, speed);
    let (mut lost, mut sunk) = (0, 0);
    for _ in 0..ticks {
        pos += Vec2::NEG_Y * speed * dt;
        let ev = b.step(
            dt,
            &Orders {
                player: pos,
                heading: 0.,
                speed,
                hull,
                aim: Aim::Hold,
                reload: 3.2,
                shell: MainShell::STOCK,
            },
        );
        pos += ev.shove;
        speed += ev.jolt;
        lost += ev.damage;
        sunk += ev.sunk;
    }
    (lost, sunk)
}

/// The heavy destroyer's stock ram stem, as the campaign fits it.
const RAM_STEM: Stem = Stem {
    take: 0.25,
    deal: 1.5,
    ice: 1.5,
    ice_proof: false,
    ice_way: 1.,
    cuts_at: None,
};

#[test]
fn a_ram_stem_feels_half_what_a_cruisers_does_and_deals_half_again() {
    let strike = |stem: f32| {
        let a = Ship {
            hull: destroyer(),
            pos: Vec2::ZERO,
            forward: Vec2::NEG_Y,
            velocity: Vec2::NEG_Y * 12.,
            stem,
        };
        let b = Ship {
            hull: Hull::CRUISER,
            pos: Vec2::NEG_Y * (a.hull.bow + Hull::CRUISER.radius - 0.1),
            forward: Vec2::X,
            velocity: Vec2::ZERO,
            stem: STEM,
        };
        contact(&a, &b).expect("hulls overlap")
    };
    let (stock, reinforced) = (strike(STEM), strike(RAM_STEM.take));
    assert!(stock.damage[0] >= 2, "{:?}", stock.damage);
    assert!(
        reinforced.damage[0] * 2 <= stock.damage[0] + 1,
        "{:?} {:?}",
        reinforced.damage,
        stock.damage
    );
    // What the struck ship takes is the same blow either way: the stem's own measure
    // comes after.
    assert_eq!(reinforced.damage[1], stock.damage[1]);

    // The ship she strikes takes half as much again from the ram stem.
    let b = lying_across(EnemyClass::Cruiser, destroyer(), 1.);
    let target = &b.raiders[0];
    let mass = destroyer().mass;
    assert_eq!(
        Battle::stem_blow_for(Stem::STOCK, target, mass, 7., 4.),
        Some(4.)
    );
    assert_eq!(
        Battle::stem_blow_for(RAM_STEM, target, mass, 7., 4.),
        Some(6.)
    );

    // In battle her stem feels less of the same ram.
    let felt = |stem: Stem| {
        let mut b = lying_across(EnemyClass::Cruiser, destroyer(), 1.);
        b.fit_stem(stem);
        // The blow may wreck the compartment it lands on, and a cruiser founders with
        // any one gone: what is measured here is what the stem felt.
        let (lost, _) = ram(&mut b, destroyer(), 10., 40);
        lost
    };
    let (stock_lost, ram_lost) = (felt(Stem::STOCK), felt(RAM_STEM));
    assert!(stock_lost >= 2, "{stock_lost}");
    assert!(
        ram_lost * 2 <= stock_lost + 1,
        "{ram_lost} against {stock_lost}"
    );
}

#[test]
fn a_cutting_ram_cuts_a_lighter_ship_in_two_but_only_dents_a_boss() {
    let cutting = Stem {
        cuts_at: Some(7.),
        ..RAM_STEM
    };
    // A destroyer is lighter than she is, and goes down in two halves.
    let mut b = lying_across(EnemyClass::Destroyer, destroyer(), 1.);
    b.fit_stem(cutting);
    let (_, sunk) = ram(&mut b, destroyer(), 11., 40);
    assert_eq!(sunk, 1);
    assert_eq!(b.ram_cuts(), 1);
    let (_, wreck) = b.sunk.last().expect("she went down");
    assert!(
        matches!(wreck.vessel().founder(), Some(Founder::Broken { .. })),
        "{:?}",
        wreck.vessel().founder()
    );

    // Too slow, and the same stem only rams her.
    let mut b = lying_across(EnemyClass::Destroyer, destroyer(), 1.);
    b.fit_stem(cutting);
    ram(&mut b, destroyer(), 5., 40);
    assert_eq!(b.ram_cuts(), 0);

    // A boss is never cut, and gives up no more than her share to one blow.
    let mut b = lying_across(EnemyClass::Commodore, destroyer(), 1.);
    b.fit_stem(cutting);
    let whole = b.raiders[0].vessel().design().structure();
    let before = b.raiders[0].hull();
    let (_, sunk) = ram(&mut b, destroyer(), 11., 40);
    assert_eq!((sunk, b.ram_cuts()), (0, 0));
    let lost = before - b.raiders[0].hull();
    assert!(
        lost > 0. && lost <= RAM_BOSS_SHARE * whole + 1e-3,
        "{lost} of {whole}"
    );

    // A heavier ship is not cut either, but takes a hard blow.
    let mut b = lying_across(EnemyClass::Battleship, destroyer(), 1.);
    b.fit_stem(cutting);
    let whole = b.raiders[0].vessel().design().structure();
    let before = b.raiders[0].hull();
    ram(&mut b, destroyer(), 11., 40);
    assert_eq!(b.ram_cuts(), 0);
    let lost = before - b.raiders[0].hull();
    assert!(lost >= 0.5 * RAM_HEAVY_SHARE * whole, "{lost} of {whole}");
}
