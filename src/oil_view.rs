//! Oil on the water, as the battle view draws it.
//!
//! A patch is a flat ragged disc laid just over the sea: black and glossy at its heart,
//! where the oil lies thick, thinning through brown to a sheen of rainbow colour at its
//! ragged edge, where it is only a film. A few outlines are built, and each patch takes
//! one and a turn of its own, so no two look alike.
use crate::scene::Facets;
use bevy::prelude::*;

/// Outlines built for the patches.
pub const OUTLINES: usize = 4;
/// Steps of thickness a patch is drawn in, from fresh down to a last film.
pub const THICKNESS: usize = 4;
/// Points round a patch's edge.
const RIM: usize = 28;

/// The `variant`th ragged outline: a unit disc whose edge wanders in and out, with lobes
/// where the oil has run on ahead of the rest.
pub fn slick(variant: usize) -> Mesh {
    use std::f32::consts::TAU;
    let seed = variant as f32 * 1.7 + 0.4;
    let edge = |i: usize| {
        let a = i as f32 * TAU / RIM as f32;
        let r = 0.82
            + 0.11 * (3. * a + seed).sin()
            + 0.07 * (5. * a - 2.1 * seed).cos()
            + 0.04 * (11. * a + seed * 3.).sin();
        Vec3::new(a.cos() * r, 0., a.sin() * r)
    };
    // Black at the heart, a dark brown sheen part way out, a rainbow film at the rim.
    let heart = Color::srgba(0.015, 0.014, 0.012, 0.92);
    let brown = Color::srgba(0.07, 0.05, 0.035, 0.78);
    let film = |i: usize| {
        let hue = (i as f32 / RIM as f32 * 2. + variant as f32 * 0.25) * 360.;
        let c = Color::hsla(hue % 360., 0.55, 0.32, 0.).to_srgba();
        Color::srgba(c.red, c.green, c.blue, 0.)
    };
    let mut m = Facets::default();
    for i in 0..RIM {
        let j = (i + 1) % RIM;
        let (a, b) = (edge(i), edge(j));
        let (ia, ib) = (a * 0.62, b * 0.62);
        m.triangle_colors([Vec3::ZERO, ib, ia], [heart, brown, brown]);
        m.triangle_colors([ia, ib, b], [brown, brown, film(j)]);
        m.triangle_colors([ia, b, a], [brown, film(j), film(i)]);
    }
    m.finish()
}

/// The paint a patch of oil is drawn in at each step of thickness: glossy, so the sky
/// shows in it, and fading out as it thins.
pub fn paints(paint: &mut Assets<StandardMaterial>) -> [Handle<StandardMaterial>; THICKNESS] {
    std::array::from_fn(|step| {
        let left = 1. - step as f32 / THICKNESS as f32;
        paint.add(StandardMaterial {
            base_color: Color::srgba(1., 1., 1., 0.35 + 0.65 * left),
            alpha_mode: AlphaMode::Blend,
            perceptual_roughness: 0.08,
            reflectance: 0.7,
            cull_mode: None,
            ..default()
        })
    })
}

/// Which step of thickness a patch with `oil` left is drawn in.
pub fn thickness(oil: f32) -> u8 {
    let step = ((1. - oil.clamp(0., 1.)) * THICKNESS as f32) as usize;
    step.min(THICKNESS - 1) as u8
}

/// Where the `k`th tongue of flame on a burning patch stands, as a share of its radius
/// across the patch, and how tall it burns beside the others.
pub fn flame_spot(id: u64, k: u8) -> (Vec2, f32) {
    let h = id.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ u64::from(k).wrapping_mul(0xBF58_476D);
    let u = ((h >> 11) & 0xFFFF) as f32 / 65535.;
    let v = ((h >> 29) & 0xFFFF) as f32 / 65535.;
    let a = u * std::f32::consts::TAU;
    let r = if k == 0 { 0. } else { 0.25 + 0.45 * v };
    (Vec2::new(a.cos(), a.sin()) * r, 0.7 + 0.6 * v)
}
