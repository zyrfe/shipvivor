use super::kit::*;

pub const FRAME: &Frame = &PARLIAMENT;

pub fn build(b: &mut Build, stage: u8) {
    let _ = stage;
    stock_hull(b, FRAME);
}

/// Where each claw holds its berg.
pub const CLAWS: &[Vec3] = &[Vec3::new(-20., 30., -20.)];
