use super::kit::*;

pub const FRAME: &Frame = &COMMODORE;

pub fn build(b: &mut Build, stage: u8) {
    let _ = stage;
    stock_hull(b, FRAME);
}

/// Her stern tow point.
pub const COUPLING: Vec3 = Vec3::new(0., 3., 27.);
