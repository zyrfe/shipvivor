//! Breakwater's plated sides, raised forecastle and ground tackle, drawn to the line she
//! started in: the stock hull every enemy class shares, the heavy destroyer's low, bluff,
//! plumb-stemmed hull, or the light cruiser's sheered and flared clipper.
use super::{Facets, Hull, paint};
use bevy::mesh::VertexAttributeValues;
use bevy::prelude::*;

/// The stock hull's main deck: the sheer starts ahead of the forward gun and lifts the
/// stem clear of the bow wave.
pub(crate) fn deck_height(z: f32) -> f32 {
    Form::Stock.deck(z)
}

/// The shape her hull is drawn to. Each of Breakwater's lines carries how far up its
/// ladder of hull classes she has grown, from 0 at the start to 1 at the broadest. None
/// of it changes her outline in the battle, only how she is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Form {
    /// The hull every enemy class shares.
    Stock,
    /// The heavy destroyer's line: low in the water, bluff and beamy, with little sheer
    /// and a near-plumb stem over her ram.
    Armoured(f32),
    /// The light cruiser's line: a raked clipper bow, a fine entry flaring out to a
    /// sheered forecastle, and a fine run aft.
    Clipper(f32),
}

impl Form {
    /// The paint on her topsides, above the boot-topping: the destroyer's a dark armour
    /// grey, the cruiser's a lighter haze over the stock hull's blue.
    fn topsides(self) -> Color {
        match self {
            Self::Stock => Color::srgb_u8(85, 112, 133),
            Self::Armoured(_) => Color::srgb_u8(70, 86, 98),
            Self::Clipper(_) => Color::srgb_u8(108, 134, 152),
        }
    }

    /// Height of her main deck at `z` aft of her datum, in her own frame.
    pub(crate) fn deck(self, z: f32) -> f32 {
        match self {
            Self::Stock => 1.55 + ((-z - 7.) / 9.).clamp(0., 1.).powi(2) * 1.15,
            // Barely any sheer: a low, wet forecastle.
            Self::Armoured(_) => 1.55 + ((-z - 9.) / 7.).clamp(0., 1.).powi(2) * 0.3,
            // A long sweep up to a high flared stem.
            Self::Clipper(grown) => {
                1.55 + ((-z - 6.) / (11.2 + 0.9 * grown)).clamp(0., 1.).powf(2.1)
                    * (2.0 + 0.5 * grown)
            }
        }
    }

    /// Metres her frame sits lower in the water than the stock hull's, which takes her
    /// deck and everything on it down with it: the heavy destroyer's freeboard, lower
    /// with each class she grows into. Her hull below is drawn back up by as much.
    pub(crate) fn sink(self) -> f32 {
        match self {
            Self::Armoured(grown) => 0.5 + 0.2 * grown,
            _ => 0.,
        }
    }

    /// Her deck edge as drawn, from the outline she has in the battle: the destroyer's
    /// bow fuller and her transom broader, the cruiser's stem drawn out ahead in an
    /// overhang and her entry finer.
    fn plan(self, mut outline: [(f32, f32); 11]) -> [(f32, f32); 11] {
        let last = outline.len() - 1;
        match self {
            Self::Stock => {}
            Self::Armoured(grown) => {
                for i in [1, last] {
                    outline[i].0 *= 1.12 + 0.06 * grown;
                }
                for i in [5, 6] {
                    outline[i].0 *= 1.15;
                }
            }
            Self::Clipper(grown) => {
                outline[0].1 -= 1.2 + 0.9 * grown;
                for i in [1, last] {
                    outline[i].0 *= 0.92;
                    outline[i].1 -= 0.3;
                }
            }
        }
        outline
    }

    /// Her side at a point `(x, z)` of her deck edge, from the keel up: the foot of each
    /// strake and the deck edge, in her own frame. `stern` is how far aft her stern is.
    fn rows(self, x: f32, z: f32, stern: f32) -> [Vec3; 5] {
        let deck = self.deck(z);
        let sink = self.sink();
        // Each strake's foot: its height, and how far in it is drawn across and along,
        // forward and aft. An overhang aft keeps to the stock hull's metres however long
        // she is lengthened.
        let k: [(f32, f32, f32, f32); 4] = match self {
            Self::Stock => [
                (-1.9, 0.62, 0.62, 0.62),
                (0.18, 0.885, 0.885, 0.885),
                (0.48, 0.91, 0.91, 0.91),
                (deck - 0.105, 0.997, 0.997, 0.997),
            ],
            // Slab sided and full bodied, a plumb stem and a squat transom.
            Self::Armoured(grown) => [
                (-1.9 + sink, 0.76 + 0.06 * grown, 0.9, 0.8),
                (0.18 + sink, 0.955, 0.99, 0.95),
                (0.48 + sink, 0.975, 0.995, 0.965),
                (deck - 0.105, 0.998, 0.999, 0.998),
            ],
            // Pinched in below a flared bow, and fining away to a long counter aft.
            Self::Clipper(_) => {
                let fore = ((-z - 3.) / 13.).clamp(0., 1.);
                let aft = ((z - 4.) / (stern - 4.).max(1.)).clamp(0., 1.);
                [
                    (-1.9, 0.56 - 0.06 * aft, 0.6, 0.6),
                    (0.18, 0.89 - 0.1 * fore - 0.07 * aft, 0.83, 0.88),
                    (0.48, 0.915 - 0.08 * fore - 0.05 * aft, 0.86, 0.9),
                    (deck - 0.105, 0.997, 0.997, 0.997),
                ]
            }
        };
        let row = |(y, across, fore, aft): (f32, f32, f32, f32)| {
            let along = match self {
                Self::Stock => across * z,
                _ if z < 0. => fore * z,
                _ => z - (1. - aft) * Hull::CRUISER.stern * (z / stern.max(1.)),
            };
            Vec3::new(across * x, y, along)
        };
        [
            row(k[0]),
            row(k[1]),
            row(k[2]),
            row(k[3]),
            Vec3::new(x, deck, z),
        ]
    }

    /// Where her stem meets the sea, in her own frame: where a ram bow is fitted.
    pub(crate) fn stem(self) -> Vec3 {
        let tip = self.plan(Hull::CRUISER.outline())[0];
        let waterline = self.rows(tip.0, tip.1, Hull::CRUISER.stern)[1];
        Vec3::new(0., self.sink(), waterline.z)
    }

    /// The share of her deck edge's breadth her side stands out to amidships at `y`.
    pub(crate) fn breadth(self, y: f32) -> f32 {
        let rows = self.rows(1., 0., Hull::CRUISER.stern);
        rows.windows(2).find(|w| y <= w[1].y).map_or(1., |w| {
            let t = ((y - w[0].y) / (w[1].y - w[0].y)).clamp(0., 1.);
            w[0].x + (w[1].x - w[0].x) * t
        })
    }
}

pub(super) fn extended_hull_mesh(hull: Hull, form: Form) -> Mesh {
    let outline = form.plan(hull.outline());
    let stern = outline[5].1;
    let deck_height = |z: f32| form.deck(z);
    let mut mesh = Facets::default();
    let mut uv = Vec::new();
    let mut plate_normals = Vec::new();
    let paint = Color::srgb_u8;
    for (i, &(ax, az)) in outline.iter().enumerate() {
        let (bx, bz) = outline[(i + 1) % outline.len()];
        let rows = |x: f32, z: f32| form.rows(x, z, stern);
        let a = rows(ax, az);
        let b = rows(bx, bz);
        let (px, pz) = outline[(i + outline.len() - 1) % outline.len()];
        let (cx, cz) = outline[(i + 2) % outline.len()];
        let previous = rows(px, pz);
        let next = rows(cx, cz);
        for (j, color) in [
            paint(148, 66, 47),
            paint(48, 61, 67),
            form.topsides(),
            paint(183, 189, 168),
        ]
        .into_iter()
        .enumerate()
        {
            let start = mesh.positions.len();
            mesh.quad([a[j], a[j + 1], b[j + 1], b[j]], color);
            uv.extend(
                mesh.positions[start..]
                    .iter()
                    .map(|p| paint::shell_uv((*p).into())),
            );
            // Fair the light along each strake, retaining the creases at the stem and transom.
            let side_normal = |p: &[Vec3; 5], q: &[Vec3; 5]| {
                ((p[j + 1] - p[j]) + (q[j + 1] - q[j]))
                    .cross(q[j] - p[j])
                    .normalize()
            };
            let n = side_normal(&a, &b);
            let join = |other: Vec3| {
                if n.dot(other) > 0.65 {
                    (other + n).normalize()
                } else {
                    n
                }
            };
            let na = join(side_normal(&previous, &a));
            let nb = join(side_normal(&b, &next));
            plate_normals.push((start, [na, na, nb, na, nb, nb]));
        }

        // Set each scuttle and the anchor pocket on the actual sloping shell plate.
        let upper = b[3] - a[3];
        let normal = (a[3] - a[2]).cross(upper).normalize();
        let along = upper.normalize();
        let up = along.cross(normal).normalize();
        // Interpolate on the two rendered triangles. The flared bow quad is not planar.
        let point = |t: f32, h: f32| {
            if h >= t {
                a[2] * (1. - h) + a[3] * (h - t) + b[3] * t
            } else {
                a[2] * (1. - t) + b[3] * h + b[2] * (t - h)
            }
        };
        let at_bow = az.min(bz) < -15.;
        if at_bow {
            // Alternating draft ticks follow the rake of the stem on both cheeks.
            for mark in 0..7 {
                let h = 0.045 + 0.084 * mark as f32;
                let width = if mark % 2 == 0 { 0.052 } else { 0.028 };
                let from = if az < bz { 0.27 } else { 0.73 - width };
                let dash = |t, y| point(t, y) + normal * 0.014;
                mesh.quad(
                    [
                        dash(from, h),
                        dash(from, h + 0.018),
                        dash(from + width, h + 0.018),
                        dash(from + width, h),
                    ],
                    paint(196, 195, 166),
                );
            }
            let center = point(if az < bz { 0.70 } else { 0.30 }, 0.77) + normal * 0.035;
            eyelet(&mut mesh, center, along * 0.34, up * 0.22, normal);
            // A stockless anchor stowed crown down, with the two flukes folded to the hull.
            let stock = center + normal * 0.075;
            let crown = stock - up * 0.63;
            mesh.tube(crown, stock, 0.075, 0.063, paint(45, 55, 59));
            mesh.tube(
                crown - along * 0.25,
                crown + along * 0.25,
                0.081,
                0.081,
                paint(58, 70, 72),
            );
            for sign in [-1., 1.] {
                let base = crown + along * sign * 0.18;
                let tip = base + along * sign * 0.19 + up * 0.30;
                let corners = [
                    base - up * 0.06,
                    base + normal * 0.14,
                    tip,
                    base + along * sign * 0.12,
                ];
                mesh.quad(corners, paint(64, 75, 79));
                mesh.quad(
                    [corners[3], corners[2], corners[1], corners[0]],
                    paint(80, 91, 92),
                );
            }
        } else if (bx + ax).abs() > 1. {
            let count = (upper.length() / 1.8).floor() as usize;
            for j in 0..count {
                let p = point((j as f32 + 0.5) / count as f32, 0.68) + normal * 0.028;
                eyelet(&mut mesh, p, along * 0.125, up * 0.12, normal);
            }
        }
        uv.resize(mesh.positions.len(), paint::PLAIN);
    }

    let rail = paint(201, 204, 185);
    // Transverse deck strips follow the sheer across the full beam.
    for pair in outline[..=outline.len() / 2].windows(2) {
        let [(ax, az), (bx, bz)] = [pair[0], pair[1]];
        let a = Vec3::new(ax, deck_height(az), az);
        let b = Vec3::new(bx, deck_height(bz), bz);
        let mirror = Vec3::new(-1., 1., 1.);
        let decking = mesh.positions.len();
        // The destroyer's deck is bare armour plate, the others' laid with teak.
        let (planking, laid) = match form {
            Form::Armoured(_) => (paint(112, 118, 116), false),
            _ => (paint(159, 149, 126), true),
        };
        mesh.triangle([a * mirror, b * mirror, b], planking);
        if ax > 0. {
            mesh.triangle([a * mirror, b, a], planking);
        }
        uv.extend(mesh.positions[decking..].iter().map(|p| {
            if laid {
                paint::teak_uv((*p).into())
            } else {
                paint::PLAIN
            }
        }));
        if az >= -7. {
            continue;
        }
        for side in [-1., 1.] {
            let edge = Vec3::new(0.97 * side, 1., 1.);
            let start = a * edge;
            let end = if bz > -7. {
                (a * edge).lerp(b * edge, (-7. - az) / (bz - az))
            } else {
                b * edge
            };
            for h in [0.37, 0.75] {
                mesh.tube(start + Vec3::Y * h, end + Vec3::Y * h, 0.031, 0.031, rail);
            }
            let posts = ((end - start).length() / 1.65).ceil() as usize;
            for j in 0..posts {
                if side < 0. && ax == 0. && j == 0 {
                    continue;
                }
                let foot = start.lerp(end, j as f32 / posts as f32);
                mesh.tube(foot, foot + Vec3::Y * 0.77, 0.040, 0.031, rail);
            }
        }
        uv.resize(mesh.positions.len(), paint::PLAIN);
    }
    // Her bottom, plated in across the keel: she shows it when she rolls over.
    for pair in outline[..=outline.len() / 2].windows(2) {
        let [(ax, az), (bx, bz)] = [pair[0], pair[1]];
        let a = form.rows(ax, az, stern)[0];
        let b = form.rows(bx, bz, stern)[0];
        let mirror = Vec3::new(-1., 1., 1.);
        let bottom = paint(148, 66, 47);
        let plating = mesh.positions.len();
        mesh.triangle([a * mirror, b, b * mirror], bottom);
        if ax > 0. {
            mesh.triangle([a * mirror, a, b], bottom);
        }
        uv.extend(
            mesh.positions[plating..]
                .iter()
                .map(|p| paint::shell_uv((*p).into())),
        );
    }
    ground_tackle(&mut mesh, hull, &outline, form);
    uv.resize(mesh.positions.len(), paint::PLAIN);
    let mut mesh = mesh
        .finish()
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    if let Some(VertexAttributeValues::Float32x3(normals)) =
        mesh.attribute_mut(Mesh::ATTRIBUTE_NORMAL)
    {
        for (start, plate) in plate_normals {
            normals[start..start + 6].copy_from_slice(&plate.map(|n| n.to_array()));
        }
    }
    mesh
}

/// A riding chain leads from each hawse to its capstan on the raised forecastle.
fn ground_tackle(mesh: &mut Facets, hull: Hull, outline: &[(f32, f32)], form: Form) {
    let iron = Color::srgb_u8(53, 66, 70);
    let rim = Color::srgb_u8(123, 130, 122);
    let rust = Color::srgb_u8(99, 83, 69);
    let deck_height = |z: f32| form.deck(z);
    // The deck is flat across each frame and rises in straight runs between frames.
    let deck = |x: f32, z: f32| {
        let pair = outline[..3]
            .windows(2)
            .find(|frames| frames[1].1 >= z)
            .unwrap();
        let (a, b) = (pair[0].1, pair[1].1);
        let t = (z - a) / (b - a);
        Vec3::new(
            x * hull.radius / Hull::CRUISER.radius,
            deck_height(a) * (1. - t) + deck_height(b) * t,
            z,
        )
    };
    for side in [-1., 1.] {
        let drum = deck(side * 0.66, -10.95);
        for (low, high, r1, r2, color) in [
            (-0.08, 0.10, 0.32, 0.30, iron),
            (0.10, 0.30, 0.25, 0.21, iron),
            (0.30, 0.36, 0.21, 0.29, rim),
            (0.36, 0.40, 0.29, 0.26, iron),
        ] {
            mesh.tube(drum + Vec3::Y * low, drum + Vec3::Y * high, r1, r2, color);
        }
        let hawse = deck(side * 0.68, -13.45);
        mesh.tube(
            hawse - Vec3::Y * 0.04,
            hawse + Vec3::Y * 0.08,
            0.22,
            0.20,
            rim,
        );
        mesh.tube(
            hawse + Vec3::Y * 0.08,
            hawse + Vec3::Y * 0.09,
            0.14,
            0.14,
            iron,
        );
        // Alternate flat and upright stud links; their openings catch the light up close.
        for link in 0..12 {
            let t = link as f32 / 11.;
            let center = deck(side * (0.68 + 0.22 * t), -13.45 + 2.50 * t) + Vec3::Y * 0.085;
            let across = if link % 2 == 0 {
                Vec3::X
            } else {
                Vec3::new(0.26, 0.96, 0.)
            };
            let at = |i: usize, inner: bool| {
                let (sin, cos) = (i as f32 * std::f32::consts::TAU / 8.).sin_cos();
                center
                    + Vec3::Z * cos * if inner { 0.105 } else { 0.167 }
                    + across * sin * if inner { 0.040 } else { 0.082 }
            };
            let lip = Vec3::Z.cross(across) * 0.024;
            for i in 0..8 {
                let (a, b) = (at(i, false), at(i + 1, false));
                let (c, d) = (at(i + 1, true), at(i, true));
                mesh.quad([a + lip, b + lip, c + lip, d + lip], rim);
                mesh.quad([d - lip, c - lip, b - lip, a - lip], iron);
                mesh.quad([a - lip, b - lip, b + lip, a + lip], rust);
            }
        }
    }
}

/// Rolled metal lip around a dark recess. Both sides of the hull use an outward-facing frame.
fn eyelet(mesh: &mut Facets, center: Vec3, along: Vec3, up: Vec3, normal: Vec3) {
    let ring = |i: usize| {
        let (s, c) = (i as f32 * std::f32::consts::TAU / 12.).sin_cos();
        along * c + up * s
    };
    for i in 0..12 {
        let a = ring(i);
        let b = ring(i + 1);
        let inset = center + normal * 0.018;
        mesh.quad(
            [center + b, center + a, inset + a * 0.72, inset + b * 0.72],
            Color::srgb_u8(170, 159, 127),
        );
        mesh.triangle(
            [inset, inset + b * 0.72, inset + a * 0.72],
            Color::srgb_u8(33, 49, 57),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_line_is_drawn_to_a_hull_of_its_own() {
        let (stock, destroyer, cruiser) = (Form::Stock, Form::Armoured(0.), Form::Clipper(0.));
        // Enemies keep the deck they have always stood on.
        assert_eq!(stock.deck(-16.), 1.55 + 1.15);
        assert_eq!(stock.sink(), 0.);
        // Amidships every line's deck stands at the same height in her own frame, so
        // what is placed there needs no line of its own.
        for form in [
            stock,
            destroyer,
            cruiser,
            Form::Armoured(1.),
            Form::Clipper(1.),
        ] {
            assert_eq!(form.deck(0.), 1.55);
        }
        // The destroyer: lower in the water with each class, barely sheered, and her
        // stem near plumb over the ram.
        assert!(destroyer.sink() >= 0.4 && Form::Armoured(1.).sink() > destroyer.sink());
        assert!(destroyer.deck(-16.) - destroyer.deck(0.) < 0.4);
        let tip = destroyer.plan(Hull::CRUISER.outline())[0];
        let rows = destroyer.rows(tip.0, tip.1, Hull::CRUISER.stern);
        assert!((rows[4].z - rows[1].z).abs() < 0.3, "{rows:?}");
        assert!((destroyer.stem().y - destroyer.sink()).abs() < 1e-6);
        // The cruiser: a high sheer forward, and a raked stem overhanging ahead.
        assert!(cruiser.deck(-16.) > stock.deck(-16.) + 0.3);
        let tip = cruiser.plan(Hull::CRUISER.outline())[0];
        assert!(tip.1 < -Hull::CRUISER.bow);
        let rows = cruiser.rows(tip.0, tip.1, Hull::CRUISER.stern);
        assert!(rows[1].z - rows[4].z > 2., "{rows:?}");
    }

    #[test]
    fn every_line_is_plated_in_under_her_keel() {
        for form in [Form::Stock, Form::Armoured(1.), Form::Clipper(1.)] {
            let mesh = extended_hull_mesh(Hull::CRUISER, form);
            let Some(VertexAttributeValues::Float32x3(at)) =
                mesh.attribute(Mesh::ATTRIBUTE_POSITION)
            else {
                panic!("a hull with no shape");
            };
            // What she shows from straight below, under the waterline.
            let bottom: f32 = at
                .chunks_exact(3)
                .map(|t| t.iter().map(|&p| Vec3::from(p)).collect::<Vec<_>>())
                .filter(|t| t.iter().all(|p| p.y < 0.))
                .map(|t| (t[1] - t[0]).cross(t[2] - t[0]) / 2.)
                .filter(|n| n.y < -0.9 * n.length())
                .map(|n| n.length())
                .sum();
            assert!(bottom > 30., "{form:?} is open underneath: {bottom} m²");
        }
    }
}
