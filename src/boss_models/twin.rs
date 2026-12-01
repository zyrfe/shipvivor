use super::kit::*;

pub const FRAME: &Frame = &PARLIAMENT;

pub fn build(b: &mut Build, stage: u8) {
    let _ = stage;
    stock_hull(b, FRAME);
}

/// Metres between the two hulls' centrelines; the consort lies to starboard.
pub const SPAN: f32 = 44.;

/// The starboard hull, yoked to the lead by the bridge the lead carries.
pub fn consort(b: &mut Build, stage: u8) {
    build(b, stage);
}
