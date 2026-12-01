use super::kit::*;

pub const FRAME: &Frame = &BARGE;

pub fn build(b: &mut Build, stage: u8) {
    role(b, 0, stage);
}

/// The barge for `role`: 0 mortars, 1 rockets, 2 mines, 3 flame, 4 flak.
pub fn role(b: &mut Build, role: u8, stage: u8) {
    let _ = (role, stage);
    stock_hull(b, FRAME);
}

/// Where the chain from the car ahead makes fast, and the one to the car astern.
pub const BOW_COUPLING: Vec3 = Vec3::new(0., 2., -14.);
pub const STERN_COUPLING: Vec3 = Vec3::new(0., 2., 12.6);
