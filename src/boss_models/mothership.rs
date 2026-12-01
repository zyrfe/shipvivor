use super::kit::*;

pub const FRAME: &Frame = &REGENT;

pub fn build(b: &mut Build, stage: u8) {
    let _ = stage;
    stock_hull(b, FRAME);
}

/// Her stern dock gate, apart from her so it can be lowered: a panel in the plane
/// z = 0 facing +z (aft), its hinge along its foot at the origin.
pub fn gate(b: &mut Build, stage: u8) {
    let _ = stage;
    block(&mut b.body, Vec3::new(-8., 0., -0.6), Vec3::new(8., 12., 0.), PLATE, PLATE);
}

/// Where the gate's hinge centre sits on her stern.
pub const GATE: Vec3 = Vec3::new(0., 0., 79.);
/// The gate's width and height.
pub const GATE_SIZE: (f32, f32) = (16., 12.);
