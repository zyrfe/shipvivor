use super::kit::*;

pub const FRAME: &Frame = &REGENT;

pub fn build(b: &mut Build, stage: u8) {
    let _ = stage;
    stock_hull(b, FRAME);
}
