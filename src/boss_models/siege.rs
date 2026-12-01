use super::kit::*;

pub const FRAME: &Frame = &PARLIAMENT;

pub fn build(b: &mut Build, stage: u8) {
    let _ = stage;
    stock_hull(b, FRAME);
}

/// Where the great gun's turntable sits on her.
pub const GUN_MOUNT: Vec3 = Vec3::new(0., 16., 0.);
/// The gun's muzzle, in its own space.
pub const MUZZLE: Vec3 = Vec3::new(0., 3., -30.);

/// The great gun, about its turntable, its barrel toward -z.
pub fn gun(b: &mut Build, stage: u8) {
    let _ = stage;
    slab(&mut b.body, Vec3::ZERO, Vec3::new(10., 6., 12.), PLATE, IRON);
    strut(&mut b.body, Vec3::new(0., 3., -4.), MUZZLE, 2., IRON);
}
