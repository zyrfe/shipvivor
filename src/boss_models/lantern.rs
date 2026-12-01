use super::kit::*;

pub const FRAME: &Frame = &PARLIAMENT;

pub fn build(b: &mut Build, stage: u8) {
    let _ = stage;
    stock_hull(b, FRAME);
}

/// Where the searchlight's pivot sits on her.
pub const LIGHT_MOUNT: Vec3 = Vec3::new(0., 30., 0.);
/// The lens's centre, in the head's own space.
pub const LENS: Vec3 = Vec3::new(0., 0., -2.);

/// The searchlight head, about its pivot, its lens toward -z.
pub fn light(b: &mut Build, stage: u8) {
    let _ = stage;
    slab(&mut b.body, Vec3::new(0., -2., 0.), Vec3::new(4., 4., 4.), PLATE, IRON);
    lamp(&mut b.glow, LENS, 3., SEARCH);
}
