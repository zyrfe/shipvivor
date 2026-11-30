//! The battle's aircraft, harbours, airfields and shores for `--export-models`: a child of
//! `battle_view`, which keeps them private.

use super::{
    airfield_models as field, foreshore, harbour_models as harbour, spotter_model, warplane_model,
};
use crate::models::{Library::*, Shelf};
use foreshore::Coast;
use harbour::{Harbour, IndustrialPart, RailModel};
use shipvivor_encounter::{IndustrialYard, LandmarkKind, YardState};

const STATES: [YardState; 4] = [
    YardState::Working,
    YardState::Damaged,
    YardState::Burning,
    YardState::Ruined,
];

pub(crate) fn fill(s: &mut Shelf) {
    s.group(Ships, "Aircraft", || {
        let _ = spotter_model::plane();
        let _ = spotter_model::raider();
        let _ = spotter_model::propeller();
        let _ = warplane_model::bomber();
        let _ = warplane_model::dive_bomber();
        let _ = warplane_model::torpedo_plane();
        let _ = warplane_model::unladen();
    });
    s.group(Landscape, "Harbour/Slipways", || {
        for h in Harbour::ALL {
            let _ = harbour::slipway(h);
        }
    });
    s.group(Landscape, "Harbour/Docks", || {
        for h in Harbour::ALL {
            for state in STATES {
                let _ = harbour::dock(h, state);
            }
        }
    });
    s.group(Landscape, "Harbour/Factories", || {
        for h in Harbour::ALL {
            for state in STATES {
                let _ = harbour::factory(h, state);
            }
        }
    });
    s.group(Landscape, "Harbour/Storehouses", || {
        for state in STATES {
            let _ = harbour::storehouse(state);
        }
    });
    s.group(Landscape, "Harbour/Shipbuilding", || {
        for progress in 0..=2 {
            let _ = harbour::cradle(progress);
        }
        for progress in 0..=2 {
            let _ = harbour::lighter(progress);
        }
        let _ = harbour::plate_rigging();
        let _ = harbour::suspended_plate();
        let _ = harbour::conveyor();
    });
    s.group(Landscape, "Harbour/Defences", || {
        let _ = harbour::gun_platform();
        for barrels in 0..=4 {
            let _ = harbour::battery(barrels);
        }
    });
    s.group(Landscape, "Harbour/Seaplane sheds", || {
        for live in [true, false] {
            let _ = harbour::hangar(live);
        }
    });
    s.group(Landscape, "Railway", || {
        for model in RailModel::ALL {
            let _ = harbour::rail_mesh(model);
        }
    });
    for (yard, group) in [
        (IndustrialYard::RedShift, "Industrial/Red Shift"),
        (IndustrialYard::BellWorks, "Industrial/Bell Works"),
    ] {
        s.group(Landscape, group, || {
            for part in IndustrialPart::ALL {
                let _ = harbour::industrial(yard, part);
            }
        });
    }
    s.group(Landscape, "Airfield", || {
        let _ = field::ground();
        let _ = field::shelter();
        let _ = field::truck();
        for live in [true, false] {
            let _ = field::hangar(live);
            let _ = field::tower(live);
            let _ = field::depot(live);
        }
    });
    s.group(Landscape, "Shore/Coasts", || {
        for h in Harbour::ALL {
            let _ = foreshore::mesh(Coast::Yard(h));
        }
        for kind in [
            LandmarkKind::Beacon,
            LandmarkKind::Pines,
            LandmarkKind::Stacks,
            LandmarkKind::Glacier,
            LandmarkKind::Mainland,
            LandmarkKind::Airfield,
        ] {
            let _ = foreshore::mesh(Coast::Landmark(kind));
        }
        let _ = foreshore::industrial_rock();
    });
    s.group(Landscape, "Shore/Pines", || {
        for (index, site) in LandmarkKind::Pines.sites().iter().enumerate() {
            let _ = foreshore::pine(site, index);
        }
    });
    s.group(Landscape, "Shore/Stacks", || {
        for (index, site) in LandmarkKind::Stacks.sites().iter().enumerate() {
            for tier in 0..=3 {
                let _ = foreshore::stack_tier(site, index, tier);
            }
        }
    });
}

/// A small model with tri-planar UVs, for the model tests.
#[cfg(test)]
pub(crate) fn sample_weathered() -> bevy::prelude::Mesh {
    field::truck()
}
