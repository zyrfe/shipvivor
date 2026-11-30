//! Every model the game builds in code, with every variant, for `--export-models`. A model
//! missing here still loads from Blender if it goes through `authored`; it just isn't dumped
//! to the .blend files until it is listed.

use super::{Library::*, Shelf};
use shipvivor_encounter::{EnemyClass, STRAKES_A_SIDE};

pub(super) fn fill(s: &mut Shelf) {
    crate::scene::model_shelf::fill(s);
    s.group(Ships, "Fleet/Deckwork", || {
        for class in EnemyClass::ALL {
            let _ = crate::fleet_models::deckwork(class);
        }
    });
    s.group(Ships, "Fleet/Upperworks", || {
        for class in EnemyClass::ALL {
            for stage in 0..=2 {
                let _ = crate::fleet_models::upperworks(class, stage);
            }
        }
    });
    s.group(Ships, "Fleet/Guns", || {
        for class in EnemyClass::ALL {
            for barrels in 1..=4 {
                let _ = crate::fleet_models::gun(class, barrels);
            }
        }
    });
    s.group(Ships, "Fleet/Strakes", || {
        for class in EnemyClass::ALL.into_iter().filter(|c| c.plated()) {
            for index in 0..2 * STRAKES_A_SIDE {
                let _ = crate::fleet_models::strake(class, index);
            }
        }
    });
    s.group(Ships, "Fleet/Mines", || {
        let _ = crate::fleet_models::floating_mine();
    });
    s.group(Ships, "Breakwater/Gunhouses", || {
        let _ = crate::ordnance::cruiser_gunhouse();
    });
    s.group(Ships, "Ordnance", || {
        let _ = crate::ordnance::shell();
        let _ = crate::strike_craft::missile_mesh();
        let _ = crate::strike_craft::bomb_mesh();
    });
    crate::battle_view::model_shelf::fill(s);
    s.group(Landscape, "Ice", || {
        for shape in crate::icefield::SHAPES {
            for cut in 0..crate::icefield::CUTS {
                let _ = crate::icefield::mesh(shape, cut);
            }
        }
    });
}
