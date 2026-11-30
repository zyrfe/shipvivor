//! Breakwater's fixed parts for `--export-models`: a child of `scene`, which keeps them private.

use super::{bridge, fittings, radar, ram};
use crate::models::{Library::*, Shelf};

pub(crate) fn fill(s: &mut Shelf) {
    s.group(Ships, "Fleet/Hull", || {
        let _ = super::hull_mesh();
    });
    s.group(Ships, "Breakwater/Fittings", || {
        let _ = bridge::wheelhouse();
        let _ = fittings::quarterdeck();
        let _ = fittings::rangefinder();
        let _ = fittings::launch();
    });
    s.group(Ships, "Breakwater/Gunhouses", || {
        let _ = fittings::main_barrel();
        for barrels in 1..=4 {
            let _ = fittings::shielded_mount(barrels);
        }
        let _ = fittings::sponson();
    });
    s.group(Ships, "Breakwater/Ram", || {
        for rank in 0..=2 {
            let _ = ram::ram_bow(rank);
        }
    });
    s.group(Ships, "Breakwater/Radar", || {
        let _ = radar::bedspring();
        let _ = radar::air_search();
        let _ = radar::phased_array();
    });
}
