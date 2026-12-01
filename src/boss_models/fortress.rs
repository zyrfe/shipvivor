use super::kit::*;

pub const FRAME: &Frame = &REGENT;

pub fn build(b: &mut Build, stage: u8) {
    let _ = stage;
    stock_hull(b, FRAME);
}

/// One of the batteries she raises at her phase gates: a gun emplacement standing on
/// its own caisson in the water, origin at its waterline centre, guns toward -z.
pub fn battery(b: &mut Build, stage: u8) {
    let _ = stage;
    slab(&mut b.body, Vec3::ZERO, Vec3::new(14., 6., 14.), PLATE, DECK);
}
