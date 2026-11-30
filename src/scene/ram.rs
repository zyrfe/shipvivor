//! The heavy destroyer's ram bow, fitted over her stem: her stock reinforced ram stem
//! (rank 0), the ice-breaking forefoot (rank 1) and the cutting ram (rank 2). Each is
//! built for the stock beam in her own axes (x to starboard, y up, z aft), with its
//! origin where her stem meets the sea, and is stretched across to her beam where it is
//! fitted.
use super::Facets;
use bevy::prelude::*;

/// Half the breadth her bow's sides spread to for each metre aft of the stem, at the
/// waterline on the stock beam, as far aft as her entry runs, and beyond it.
const ENTRY: f32 = 0.41;
const ENTRY_RUN: f32 = 4.1;
const SHOULDER: f32 = 0.13;
/// Height of her stem head above the sea: the ram stops short of her deck edge.
const STEM_HEAD: f32 = 1.12;

pub(crate) fn ram_bow(rank: u16) -> Mesh {
    let rank = rank.min(2);
    crate::models::authored(&format!("breakwater/ram/{rank}"), || ram_bow_code(rank))
}

fn ram_bow_code(rank: u16) -> Mesh {
    let mut mesh = Facets::default();
    match rank {
        0 => reinforced_stem(&mut mesh),
        1 => ice_forefoot(&mut mesh),
        _ => cutting_ram(&mut mesh),
    }
    mesh.finish()
}

const RED_LEAD: Color = Color::srgb(0.58, 0.26, 0.18);
const ARMOUR: Color = Color::srgb(0.247, 0.294, 0.318);
const IRON: Color = Color::srgb(0.212, 0.255, 0.271);
const STEEL: Color = Color::srgb(0.42, 0.47, 0.48);
const ICE_STEEL: Color = Color::srgb(0.63, 0.67, 0.66);
const EDGE: Color = Color::srgb(0.84, 0.86, 0.81);

/// Breadth of her bow's side at `z` aft of the stem, at the waterline.
fn hull(z: f32) -> f32 {
    let z = z.max(0.);
    ENTRY * z.min(ENTRY_RUN) + SHOULDER * (z - ENTRY_RUN).max(0.)
}

/// Height of the boot-topping's upper edge above the sea: red lead below it.
const BOOT_TOP: f32 = 0.12;

/// A ring round the centreline at `z`: its crown, its shoulders and bilges either side,
/// and its keel, each as (half breadth, height). Each side is broken at the
/// boot-topping, so the paint changes along a seam.
fn ring(z: f32, top: f32, shoulder: (f32, f32), bilge: (f32, f32), keel: f32) -> [Vec3; 8] {
    let t = ((shoulder.1 - BOOT_TOP) / (shoulder.1 - bilge.1)).clamp(0.05, 0.95);
    let waterline = (
        shoulder.0 + (bilge.0 - shoulder.0) * t,
        shoulder.1 + (bilge.1 - shoulder.1) * t,
    );
    [
        Vec3::new(0., top, z),
        Vec3::new(shoulder.0, shoulder.1, z),
        Vec3::new(waterline.0, waterline.1, z),
        Vec3::new(bilge.0, bilge.1, z),
        Vec3::new(0., keel, z),
        Vec3::new(-bilge.0, bilge.1, z),
        Vec3::new(-waterline.0, waterline.1, z),
        Vec3::new(-shoulder.0, shoulder.1, z),
    ]
}

/// Faces between successive rings, each turned outward from the ring's middle, painted
/// red lead below the boot-topping and `paint` above.
fn loft(mesh: &mut Facets, rings: &[[Vec3; 8]], paint: Color) {
    for pair in rings.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let axis = |r: &[Vec3; 8]| Vec3::new(0., 0.5 * (r[0].y + r[4].y), r[0].z);
        for i in 0..8 {
            let j = (i + 1) % 8;
            let quad = [a[i], a[j], b[j], b[i]];
            let centre = quad.iter().copied().sum::<Vec3>() / 4.;
            let inside = axis(&a).lerp(axis(&b), 0.5);
            let colour = if centre.y < BOOT_TOP { RED_LEAD } else { paint };
            face(mesh, quad, centre - inside, colour);
        }
    }
}

/// A quad turned to face `outward`.
fn face(mesh: &mut Facets, mut q: [Vec3; 4], outward: Vec3, colour: Color) {
    let normal = (q[1] - q[0]).cross(q[2] - q[0]) + (q[2] - q[0]).cross(q[3] - q[0]);
    if normal.dot(outward) < 0. {
        q.reverse();
    }
    mesh.quad(q, colour);
}

/// A plate standing `proud` off her side from `fore` to `aft` and from `low` to `high`,
/// on both sides, with its edges bevelled back into the side.
fn cheek(
    mesh: &mut Facets,
    (fore, aft): (f32, f32),
    (low, high): (f32, f32),
    proud: f32,
    paint: Color,
) {
    let steps = ((aft - fore) / 0.4).ceil().max(1.) as usize;
    for side in [-1., 1.] {
        let at = |k: usize, y: f32, out: f32| {
            let z = fore + (aft - fore) * k as f32 / steps as f32;
            Vec3::new(side * (hull(z) + out), y, z)
        };
        let outward = Vec3::X * side;
        for k in 0..steps {
            let (inset, lip) = (0.06, proud);
            face(
                mesh,
                [
                    at(k, low + inset, lip),
                    at(k, high - inset, lip),
                    at(k + 1, high - inset, lip),
                    at(k + 1, low + inset, lip),
                ],
                outward,
                paint,
            );
            face(
                mesh,
                [
                    at(k, high - inset, lip),
                    at(k, high, -0.02),
                    at(k + 1, high, -0.02),
                    at(k + 1, high - inset, lip),
                ],
                outward + Vec3::Y,
                paint,
            );
            face(
                mesh,
                [
                    at(k, low, -0.02),
                    at(k, low + inset, lip),
                    at(k + 1, low + inset, lip),
                    at(k + 1, low, -0.02),
                ],
                outward - Vec3::Y,
                paint,
            );
        }
        // Its after edge, faired into her side.
        face(
            mesh,
            [
                at(steps, low, -0.02),
                at(steps, low + 0.06, proud),
                at(steps, high - 0.06, proud),
                at(steps, high, -0.02),
            ],
            Vec3::Z,
            paint,
        );
    }
}

/// Rows of bolt heads along a cheek plate on both sides.
fn bolts(mesh: &mut Facets, (fore, aft): (f32, f32), rows: &[f32], proud: f32, size: f32) {
    let count = ((aft - fore) / 0.5).floor().max(1.) as usize;
    for side in [-1., 1.] {
        for &y in rows {
            for k in 0..count {
                let z = fore + (aft - fore) * (k as f32 + 0.5) / count as f32;
                let at = Vec3::new(side * (hull(z) + proud + 0.5 * size), y, z);
                mesh.tube(
                    at - Vec3::X * side * size,
                    at + Vec3::X * side * size * 0.6,
                    size,
                    size * 0.7,
                    IRON,
                );
            }
        }
    }
}

/// A bar of square section running up her stem from `foot` to `head`.
fn stem_bar(mesh: &mut Facets, foot: Vec3, head: Vec3, half: f32, depth: f32, paint: Color) {
    let box_at = |p: Vec3, w: f32| {
        [
            p + Vec3::new(0., 0., -0.6 * depth),
            p + Vec3::new(w, 0., 0.),
            p + Vec3::new(w, 0., depth),
            p + Vec3::new(0., 0., 1.2 * depth),
            p + Vec3::new(-w, 0., depth),
            p + Vec3::new(-w, 0., 0.),
        ]
    };
    let (a, b) = (box_at(foot, half), box_at(head, half * 0.8));
    let middle = 0.5 * (foot + head) + Vec3::Z * 0.3 * depth;
    for i in 0..6 {
        let j = (i + 1) % 6;
        let quad = [a[i], a[j], b[j], b[i]];
        let centre = quad.iter().copied().sum::<Vec3>() / 4.;
        face(mesh, quad, centre - middle, paint);
    }
    for i in 1..5 {
        mesh.triangle([b[0], b[i], b[i + 1]], paint);
    }
}

/// Rank 0: a cast ram stem. A blunt spur juts ahead under the sea, a stem bar runs up
/// to her stem head, and doubling plates stiffen her bow either side.
fn reinforced_stem(mesh: &mut Facets) {
    loft(
        mesh,
        &[
            ring(-1.6, 0.16, (0.06, 0.08), (0.06, -0.25), -0.38),
            ring(-0.8, 0.4, (0.2, 0.28), (0.24, -0.45), -0.85),
            ring(-0.1, 0.58, (0.3, 0.42), (0.33, -0.8), -1.4),
            ring(
                1.4,
                0.6,
                (hull(1.4) + 0.05, 0.46),
                (hull(1.4) - 0.04, -0.9),
                -1.75,
            ),
        ],
        ARMOUR,
    );
    stem_bar(
        mesh,
        Vec3::new(0., 0.5, -0.12),
        Vec3::new(0., STEM_HEAD, -0.02),
        0.09,
        0.2,
        STEEL,
    );
    cheek(mesh, (0.3, 2.6), (-0.25, 0.75), 0.06, ARMOUR);
    bolts(mesh, (0.4, 2.5), &[0.6], 0.06, 0.035);
}

/// Rank 1: an ice-breaking forefoot. A broad spoon juts ahead along the waterline, its
/// back raked up so she rides onto the floe and breaks it under her weight; a scuffed
/// ice belt runs back along her waterline, and a knife under the forefoot splits it.
fn ice_forefoot(mesh: &mut Facets) {
    loft(
        mesh,
        &[
            ring(-2.1, 0.12, (0.14, 0.06), (0.14, -0.22), -0.32),
            ring(-1.2, 0.42, (0.36, 0.3), (0.4, -0.4), -0.78),
            ring(0.1, 0.95, (0.5, 0.75), (0.52, -0.7), -1.6),
            ring(
                1.8,
                0.98,
                (hull(1.8) + 0.08, 0.8),
                (hull(1.8) - 0.02, -0.8),
                -1.85,
            ),
        ],
        ICE_STEEL,
    );
    // The knife, a fin under the spoon.
    let knife = [
        Vec3::new(0., -0.3, -1.75),
        Vec3::new(0., -0.4, -1.95),
        Vec3::new(0., -1.25, -0.55),
        Vec3::new(0., -1.1, -0.35),
    ];
    for side in [-1., 1.] {
        let lift = Vec3::X * side * 0.05;
        face(
            mesh,
            [
                knife[0] + lift,
                knife[1] + lift,
                knife[2] + lift,
                knife[3] + lift,
            ],
            Vec3::X * side,
            RED_LEAD,
        );
    }
    face(
        mesh,
        [
            knife[1] - Vec3::X * 0.05,
            knife[1] + Vec3::X * 0.05,
            knife[2] + Vec3::X * 0.05,
            knife[2] - Vec3::X * 0.05,
        ],
        Vec3::new(0., -1., -1.),
        RED_LEAD,
    );
    stem_bar(
        mesh,
        Vec3::new(0., 0.85, 0.05),
        Vec3::new(0., STEM_HEAD, 0.08),
        0.13,
        0.24,
        ICE_STEEL,
    );
    // The ice belt, broad at the bow and running aft along her waterline.
    cheek(mesh, (0.5, 6.0), (-0.4, 0.62), 0.12, ICE_STEEL);
    // Its butt straps, dark across the scuffed plate.
    for side in [-1., 1.] {
        for z in [1.6, 3.0, 4.4] {
            let x = side * (hull(z) + 0.135);
            mesh.quad(
                if side > 0. {
                    [
                        Vec3::new(x, -0.3, z),
                        Vec3::new(x, 0.52, z),
                        Vec3::new(x, 0.52, z + 0.07),
                        Vec3::new(x, -0.3, z + 0.07),
                    ]
                } else {
                    [
                        Vec3::new(x, -0.3, z + 0.07),
                        Vec3::new(x, 0.52, z + 0.07),
                        Vec3::new(x, 0.52, z),
                        Vec3::new(x, -0.3, z),
                    ]
                },
                IRON,
            );
        }
    }
    bolts(mesh, (0.6, 5.8), &[0.5, -0.25], 0.12, 0.04);
}

/// Rank 2: a cutting ram. A long blade runs out ahead along the waterline to a knife
/// edge, saw teeth stand along its back, and heavy bolted armour plates her bow.
fn cutting_ram(mesh: &mut Facets) {
    let tip = Vec3::new(0., 0.14, -3.5);
    loft(
        mesh,
        &[
            ring(-3.45, 0.24, (0.03, 0.18), (0.03, 0.06), 0.0),
            ring(-2.0, 0.6, (0.14, 0.48), (0.17, -0.3), -0.5),
            ring(-0.25, 1.05, (0.42, 0.86), (0.46, -0.9), -1.4),
            ring(
                1.7,
                1.08,
                (hull(1.7) + 0.1, 0.92),
                (hull(1.7) - 0.02, -0.9),
                -1.85,
            ),
        ],
        IRON,
    );
    // The bright cutting edges: along the back from the tip to the stem head, and
    // under the blade down to her forefoot.
    let back = Vec3::new(0., 1.05, -0.25);
    let under = Vec3::new(0., -1.4, -0.25);
    mesh.tube(tip, back, 0.05, 0.05, EDGE);
    mesh.tube(tip, under + Vec3::Z * 0.1, 0.05, 0.05, EDGE);
    mesh.tube(back, Vec3::new(0., STEM_HEAD, 0.05), 0.07, 0.05, EDGE);
    // Saw teeth along the back of the blade, raked forward.
    for k in 0..5 {
        let t = 0.12 + 0.17 * k as f32;
        let base = tip.lerp(back, t);
        let along = (back - tip).normalize();
        let a = base - along * 0.14;
        let b = base + along * 0.2;
        let apex = base + Vec3::new(0., 0.34, -0.16);
        for side in [-1., 1.] {
            let w = Vec3::X * side * 0.05;
            let mut tri = [a + w, apex, b + w];
            if side < 0. {
                tri.reverse();
            }
            mesh.triangle(tri, EDGE);
        }
        mesh.triangle([a + Vec3::X * 0.05, a - Vec3::X * 0.05, apex], STEEL);
    }
    // Heavy armour over her bow, bolted through.
    cheek(mesh, (0.2, 4.8), (-0.55, 1.0), 0.14, ARMOUR);
    bolts(mesh, (0.3, 4.6), &[0.82, 0.25, -0.35], 0.14, 0.05);
}
