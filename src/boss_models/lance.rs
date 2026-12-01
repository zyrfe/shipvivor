use super::kit::*;

pub const FRAME: &Frame = &REGENT;

pub fn build(b: &mut Build, stage: u8) {
    let _ = stage;
    stock_hull(b, FRAME);
}

/// The lance's muzzle, where the beam leaves her.
pub const EMITTER: Vec3 = Vec3::new(0., 14., -100.);
