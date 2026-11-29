//! The escort's flush flight deck and its compact, offset signal island.
use super::{GLASS, IRON, Metal, PALE, RED, STEEL, scorched};
use bevy::prelude::*;
use shipvivor_encounter::carrier::DECK_HEIGHT;

pub(super) const MASTHEAD: f32 = 12.2;
const NONSKID: Color = Color::srgb(0.25, 0.32, 0.34);
const LINE: Color = Color::srgb(0.86, 0.81, 0.62);

pub(super) fn flight_deck(m: &mut Metal) {
    let v = Vec3::new;
    m.tier(v(0., 3.45, 0.2), v(10.7, 1.05, 41.), 0.99, STEEL, IRON);
    // The flight deck overhangs the hull along both sides and carries a single pale runway.
    let corners = [
        (-4.6, -23.8),
        (4.8, -23.8),
        (6.45, -21.4),
        (6.45, 20.4),
        (5.2, 22.8),
        (-5.25, 22.8),
        (-6.45, 21.),
        (-6.45, -20.8),
    ];
    let rim = corners.map(|(x, z)| v(x, DECK_HEIGHT, z));
    for i in 0..rim.len() {
        let a = rim[i];
        let b = rim[(i + 1) % rim.len()];
        m.0.triangle([v(0., DECK_HEIGHT, 0.), b, a], NONSKID);
        m.0.quad([a - Vec3::Y * 0.42, a, b, b - Vec3::Y * 0.42], IRON);
    }
    let stripe = |m: &mut Metal, x: f32, z: f32, w: f32, l: f32, c: Color| {
        let y = DECK_HEIGHT + 0.025;
        m.0.quad(
            [
                v(x - w, y, z - l),
                v(x - w, y, z + l),
                v(x + w, y, z + l),
                v(x + w, y, z - l),
            ],
            c,
        );
    };
    for x in [-5., 2.15] {
        stripe(m, x, 0., 0.1, 21., LINE);
    }
    for z in (-18..=18).step_by(4) {
        stripe(m, -1.4, z as f32, 0.16, 1.12, LINE);
    }
    for z in [15., 16.5, 18., 19.5] {
        stripe(m, -1.4, z, 3.45, 0.11, LINE);
    }
    for z in [-11.5, 6.5] {
        // Aircraft lifts and their short outboard galleries.
        for dz in [-1.6, 1.6] {
            stripe(m, -1.3, z + dz, 3.25, 0.06, IRON);
        }
        for x in [-4.55, 1.95] {
            stripe(m, x, z, 0.06, 1.6, IRON);
        }
    }
    for x in [-5.7, 5.7] {
        for z in [-15., -3., 10., 18.] {
            m.0.tube(v(x * 0.77, 2.3, z), v(x * 1.04, 4.44, z), 0.13, 0.1, STEEL);
        }
    }
    m.tier(
        v(4.65, DECK_HEIGHT, 1.5),
        v(1.12, 3.92, 2.),
        0.88,
        STEEL,
        IRON,
    );
    m.tier(v(4.65, 8.69, 1.5), v(1.02, 0.35, 1.8), 1., RED, IRON);
    m.tier(v(4.65, 9.04, 1.5), v(1.04, 0.11, 1.85), 1., IRON, IRON);
}

pub(super) fn island(m: &mut Metal, stage: u8) {
    let v = Vec3::new;
    let burn = [0., 0.5, 0.88][usize::from(stage.min(2))];
    let paint = |c| scorched(c, burn);
    let h = if stage >= 2 { 0.55 } else { 1. };
    m.tier(
        v(4.5, DECK_HEIGHT, -2.25),
        v(2.4, 1.8 * h, 6.8),
        0.93,
        paint(STEEL),
        paint(IRON),
    );
    let wing = DECK_HEIGHT + 1.8 * h;
    m.tier(
        v(4.5, wing, -3.),
        v(3.12, 0.20, 4.8),
        1.,
        paint(PALE),
        paint(IRON),
    );
    if stage >= 2 {
        return;
    }
    m.windows(v(4.5, wing + 0.2, -3.), v(2.65, 0.7, 4.4), burn);
    m.tier(
        v(4.5, wing + 0.9, -3.),
        v(2.95, 0.19, 4.7),
        1.,
        paint(PALE),
        paint(IRON),
    );
    let tip = if stage == 0 {
        v(4.5, MASTHEAD, -3.)
    } else {
        v(5.6, 10.8, -2.3)
    };
    m.0.tube(v(4.5, wing + 1., -3.), tip, 0.19, 0.07, paint(STEEL));
    let yard = tip - Vec3::Y * 0.8;
    m.0.tube(
        yard - Vec3::X * 1.65,
        yard + Vec3::X * 1.65,
        0.085,
        0.07,
        paint(IRON),
    );
    if stage == 0 {
        m.tier(
            v(4.5, wing + 1.12, -4.),
            v(0.75, 0.28, 0.72),
            0.85,
            GLASS,
            PALE,
        );
    }
}
