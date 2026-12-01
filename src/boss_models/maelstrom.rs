use super::kit::*;

pub const FRAME: &Frame = &REGENT;

pub fn build(b: &mut Build, stage: u8) {
    let _ = stage;
    stock_hull(b, FRAME);
}

/// Her rotors' hubs.
pub const ROTORS: &[Vec3] = &[Vec3::new(-22., 2., 0.), Vec3::new(22., 2., 0.)];

/// One turbine rotor, about its hub, spinning about +y.
pub fn rotor(b: &mut Build, stage: u8) {
    let _ = stage;
    for k in 0..4 {
        let a = k as f32 * std::f32::consts::FRAC_PI_2;
        strut(&mut b.body, Vec3::ZERO, Vec3::new(a.cos() * 8., 0., a.sin() * 8.), 1.2, RUST);
    }
}
