//! The falling whistle and the three contacts a dive bomb makes aboard.
//! Render the individual cues and the four-drop sequence with the audition
//! example's `bomb-samples` mode.

use super::{blend, breath, groan, pierce, render, strike, struck};
use crate::{
    RATE,
    filter::{Biquad, Rng},
};

/// Share of the usual reverb send during the fall and at first contact on deck.
pub(crate) const REVERB_SEND: f32 = 0.035;

/// Set the pitch and air bands at the instant the sound left the bomb.
pub(crate) fn tune_whistle(seconds_left: f32, whistle: &mut Biquad, rush: &mut Biquad) -> f32 {
    let octaves_left = (seconds_left / 6.).min(1.);
    let hz = 550. * octaves_left.exp2();
    whistle.retune(Biquad::band_pass(hz, 7.));
    rush.retune(Biquad::band_pass(0.75 * hz, 0.9));
    hz
}

pub(crate) fn whistle_gain(seconds_flown: f32, body_gain: f32) -> f32 {
    let attack = (seconds_flown / 0.25).clamp(0., 1.);
    0.82 * body_gain.sqrt() * attack
}

pub(crate) fn whistle_sample(
    phase: f32,
    noise: f32,
    whistle: &mut Biquad,
    rush: &mut Biquad,
) -> f32 {
    let breath = whistle.run(noise);
    0.55 * phase.sin() + 1.8 * breath + 0.42 * rush.run(noise)
}

// Close-range gains for each impact's detail, body and rumble layers.
pub(crate) const DECK_LEVELS: [f32; 3] = [0.32, 0.86, 0.56];
pub(crate) const MOUNT_LEVELS: [f32; 3] = [0.69, 0.90, 0.48];
pub(crate) const UPPERWORKS_LEVELS: [f32; 3] = [0.91, 0.82, 0.45];

/// A heavy object seating against a plate. The first slap dies almost at once.
/// Two low plate modes carry the weight of the blow.
pub(super) fn deck_thunk(rng: &mut Rng) -> [Vec<f32>; 3] {
    let pitch = rng.within(0.91, 1.07);
    let mut slap = Biquad::band_pass(800. * pitch, 0.8);
    let detail = render(0.08, |t| slap.run(rng.noise()) * (-t / 0.009).exp());
    let body = render(0.36, |t| {
        struck(t, 0., (154. * pitch, 1., 0.056)) + struck(t, 0., (263. * pitch, 0.44, 0.033))
    });
    let weight = render(0.40, |t| struck(t, 0., (71. * pitch, 1., 0.075)));
    [detail, body, weight]
}

/// The mounting takes the weight, then its fastenings shear in a short, coarse tear.
pub(super) fn mount_crunch(rng: &mut Rng) -> [Vec<f32>; 3] {
    let [mut tear, mut body, weight] = pierce(rng);
    let buckle = groan(0.31, rng.within(1.1, 1.4), rng.within(34., 49.), rng);
    blend(&mut body, &buckle, 0.8);
    for (at, weight) in [(0.036, 0.9), (0.085, 0.72), (0.14, 0.45)] {
        let at = at * rng.within(0.8, 1.2);
        breath(
            &mut tear,
            at,
            0.07,
            &mut [Biquad::band_pass(1750., 0.8)],
            rng,
            |t| weight * (-t / 0.016).exp(),
        );
    }
    [tear, body, weight]
}

/// The deckhouse goes in with a broad crash. Loose steel comes down in distinct
/// pieces, each ringing at its own pitch.
pub(super) fn upperworks_crash(rng: &mut Rng) -> [Vec<f32>; 3] {
    const SHEET: [(f32, f32, f32); 4] = [
        (418., 1., 0.078),
        (727., 0.8, 0.065),
        (1321., 0.5, 0.042),
        (2417., 0.3, 0.029),
    ];
    let [_, mut body, weight] = deck_thunk(rng);
    body.resize(RATE as usize, 0.);
    let mut debris = render(1., |t| rng.noise() * (-t / 0.025).exp());
    for (at, force) in [
        (0., 1.),
        (0.09, 0.82),
        (0.21, 0.68),
        (0.36, 0.44),
        (0.57, 0.29),
    ] {
        let at = at * rng.within(0.9, 1.1);
        let pitch = rng.within(0.70, 1.45);
        strike(&mut debris, at, &SHEET, (force, pitch, 0.8), rng);
        strike(
            &mut body,
            at,
            &[(179., 1., 0.05)],
            (force, pitch, 0.75),
            rng,
        );
    }
    [debris, body, weight]
}
