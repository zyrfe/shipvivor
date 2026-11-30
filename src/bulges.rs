//! The heavy destroyer's torpedo bulges: a long blister swelling out of each side of her
//! hull along the waterline amidships, from her first section abaft the bow to her last
//! ahead of the stern, tapering into her side at either end. A second rank swells it
//! fuller. They are drawn whenever she has them, in the yard and at sea.
use crate::scene::Ship;
use crate::state::Campaign;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use shipvivor_encounter::Hull;
use shipvivor_shipyard::Design;
use std::f32::consts::PI;

/// Metres the blister stands out from her side at its fullest, with one rank and with
/// each rank after.
const SWELL: f32 = 0.75;
const SWELL_STEP: f32 = 0.25;
/// Height of its fullest line above the sea, and the metres it reaches above and below.
const CROWN: f32 = 0.3;
const DEPTH: (f32, f32) = (0.7, 0.9);
/// Share of the deck edge's breadth her side stands out to at the waterline, where the
/// blister grows from: the side leans in below the deck (see `scene::hull`).
const SIDE: f32 = 0.885;
/// Stations along the blister and around its section.
const ALONG: usize = 40;
const AROUND: usize = 10;

/// The bulges on both sides of her hull, one mesh.
#[derive(Component)]
pub struct Bulges;

/// The blisters for `design` with `ranks` of bulges, in her own frame: z aft, x to
/// starboard, y up.
fn mesh(design: &Design, ranks: u16) -> Mesh {
    let last = design.modules().len().saturating_sub(1);
    let start = design.span(1.min(last)).0 + 1.;
    let end = design.span(last.saturating_sub(1)).1 - 1.;
    let out = SWELL + SWELL_STEP * f32::from(ranks.saturating_sub(1));
    let beam = design.beam_factor();
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    for side in [1_f32, -1.] {
        let base = positions.len() as u32;
        for i in 0..=ALONG {
            let t = i as f32 / ALONG as f32;
            let aft = start + (end - start) * t;
            let fore = Hull::CRUISER.bow - aft;
            // Fullest in the middle, eased into her side at either end.
            // `sin` of a whole turn comes out a hair below nought, which the power
            // would make NaN.
            let taper = (PI * t).sin().max(0.).powf(0.45);
            let inner = SIDE * design.deck_edge(fore) * beam;
            for j in 0..=AROUND {
                // From well under the sea, out and round, up to just over it.
                let a = -0.5 * PI + PI * j as f32 / AROUND as f32;
                let reach = if a < 0. { DEPTH.1 } else { DEPTH.0 };
                let x = inner + (out * taper * a.cos()).max(0.) - 0.05;
                let y = CROWN + reach * a.sin() * (0.35 + 0.65 * taper);
                positions.push([side * x, y, aft - Hull::CRUISER.bow]);
            }
        }
        let row = AROUND as u32 + 1;
        for i in 0..ALONG as u32 {
            for j in 0..AROUND as u32 {
                let a = base + i * row + j;
                let (b, c, d) = (a + row, a + 1, a + row + 1);
                // Wound to face outward on either side.
                if side > 0. {
                    indices.extend([a, c, b, b, c, d]);
                } else {
                    indices.extend([a, b, c, b, d, c]);
                }
            }
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_indices(Indices::U32(indices))
    .with_computed_smooth_normals()
}

/// Give her bulges when she has them, rebuilt to her hull as it changes, and take them
/// away when she has none. Each change spawns them afresh, built with their mesh.
pub fn dress(
    mut cmd: Commands,
    run: Res<Campaign>,
    ship: Option<Single<Entity, With<Ship>>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    bulges: Query<Entity, With<Bulges>>,
    mut paint: Local<Option<Handle<StandardMaterial>>>,
    mut built: Local<Option<(u32, usize, u16, u32)>>,
) {
    let Some(ship) = ship else {
        return;
    };
    let ranks = run.display_fittings().bulges;
    let design = run.display_design();
    let key = (
        run.dock_revision,
        design.modules().len(),
        ranks,
        design.beam_factor().to_bits(),
    );
    if *built == Some(key) {
        return;
    }
    *built = Some(key);
    for old in &bulges {
        cmd.entity(old).despawn();
    }
    if ranks == 0 {
        return;
    }
    let paint = paint
        .get_or_insert_with(|| {
            materials.add(StandardMaterial {
                // A shade lighter than her side, so the swell reads at a distance.
                base_color: Color::srgb_u8(74, 92, 104),
                perceptual_roughness: 0.82,
                ..default()
            })
        })
        .clone();
    // Her frame rides as much lower as her line sits, and the blisters keep to the sea.
    let sink = crate::scene::Form::of_run(&run).sink();
    cmd.spawn((
        Bulges,
        Mesh3d(meshes.add(mesh(&design, ranks))),
        MeshMaterial3d(paint),
        Transform::from_xyz(0., sink, 0.),
        ChildOf(*ship),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bulge_stands_out_of_her_side_and_a_second_rank_swells_it() {
        let mut design = Design::heavy_destroyer();
        design.widen(9.5);
        let widest = |ranks| {
            let m = mesh(&design, ranks);
            let Some(bevy::mesh::VertexAttributeValues::Float32x3(p)) =
                m.attribute(Mesh::ATTRIBUTE_POSITION)
            else {
                panic!("no positions");
            };
            p.iter().map(|v| v[0]).fold(0_f32, f32::max)
        };
        let fore = Hull::CRUISER.bow - 0.5 * design.length();
        let side = SIDE * design.deck_edge(fore) * design.beam_factor();
        assert!(widest(1) > side + 0.3, "{} against {side}", widest(1));
        assert!(widest(2) > widest(1) + 0.1);
        // Every point is a number, even where the blister closes into her side.
        let m = mesh(&design, 2);
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(p)) =
            m.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("no positions");
        };
        assert!(p.iter().flatten().all(|x| x.is_finite()));
    }
}
