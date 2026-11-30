//! The coastal narrow gauge. Track sections run down local -Z, with rail heads at Y=0.
use super::*;
use shipvivor_encounter::RailBed;

#[derive(Clone, Copy, Debug, Hash, Eq, PartialEq)]
pub(crate) enum RailModel {
    Road(RailBed),
    Engine(bool),
    Wagon(bool),
    Mast,
}
impl RailModel {
    pub(crate) const ALL: [Self; 11] = [
        Self::Road(RailBed::Ledge),
        Self::Road(RailBed::Tunnel),
        Self::Road(RailBed::Iron),
        Self::Road(RailBed::Stone),
        Self::Road(RailBed::Depot),
        Self::Road(RailBed::Siding),
        Self::Engine(false),
        Self::Engine(true),
        Self::Wagon(false),
        Self::Wagon(true),
        Self::Mast,
    ];
}

pub(crate) fn rail_mesh(model: RailModel) -> Mesh {
    crate::models::weathered(&format!("railway/{model:?}"), 5.3, || rail_mesh_code(model))
}

fn rail_mesh_code(model: RailModel) -> Mesh {
    let mut m = Works::default();
    match model {
        RailModel::Road(bed) => road(&mut m, bed),
        RailModel::Engine(dead) => rolling_stock(&mut m, true, dead),
        RailModel::Wagon(empty) => rolling_stock(&mut m, false, empty),
        RailModel::Mast => mast(&mut m),
    }
    m.finish()
}

fn road(m: &mut Works, bed: RailBed) {
    let v = Vec3::new;
    for i in 0..16 {
        let z = (i as f32 + 0.5) * 1.25 - 10.;
        m.slab(v(0., -0.21, z), v(3.15, 0.21, 0.45), TIMBER);
    }
    for side in [-1., 1.] {
        m.slab(v(0.93 * side, -0.05, 0.), v(0.14, 0.19, 20.03), STEEL);
    }
    match bed {
        RailBed::Iron => {
            m.slab(v(0., -0.67, 0.), v(6., 0.63, 20.), IRON);
            for side in [-1., 1.] {
                let x = side * 2.85;
                for y in [-0.7, 4.7] {
                    m.slab(v(x, y, 0.), v(0.4, 0.48, 20.), OXIDE);
                }
                for i in 0..5 {
                    let z = -10. + i as f32 * 4.;
                    m.girder(v(x, -0.7, z), v(x, 4.7, z + 2.), 0.29, OXIDE);
                    m.girder(v(x, 4.7, z + 2.), v(x, -0.7, z + 4.), 0.29, OXIDE);
                    m.slab(v(x, 2., z), v(0.26, 5.55, 0.26), IRON);
                    m.slab(v(0., 5., z), v(6., 0.27, 0.27), STEEL);
                    m.girder(v(-2.8, 5., z), v(2.8, 5., z + 4.), 0.18, IRON);
                }
            }
        }
        RailBed::Stone => {
            m.slab(v(0., -0.64, 0.), v(6.4, 0.8, 20.), CONCRETE);
            for side in [-1., 1.] {
                m.slab(v(3. * side, 0.31, 0.), v(0.45, 1.0, 20.), CONCRETE);
            }
            // Half an arch, from the springing at +Z to its crown at -Z.
            for i in 0..12 {
                let u = (i as f32 + 0.5) / 12.;
                let h = 1.2 + 8. * (1. - (1. - u * u).sqrt());
                let z = -10. + 20. * u;
                let tint = if i % 3 == 0 { ROOF } else { CONCRETE };
                m.slab(v(0., -1. - h / 2., z), v(6.1, h, 1.69), tint);
                m.slab(v(0., -1. - h, z), v(6.45, 0.85, 1.64), TIN);
            }
            m.slab(v(0., -8.8, 9.4), v(6.65, 15., 1.2), CONCRETE);
        }
        RailBed::Ledge | RailBed::Tunnel | RailBed::Depot | RailBed::Siding => {
            // The battered foot flares out into the sea. The near-vertical face
            // stays below rail level, leaving the rolling stock exposed between portals.
            let rock = Color::srgb(0.39, 0.43, 0.45);
            m.slab(v(0., -0.55, 0.), v(9.4, 0.8, 20.5), CONCRETE);
            for side in [-1., 1.] {
                let x = side * 4.5;
                for i in 0..5 {
                    let z = -10. + i as f32 * 4.;
                    let toe = |n: usize| x + side * [2.2, 3.1, 2.4, 1.7, 2.8, 2.2][n];
                    let mut face = [
                        v(x, -0.85, z),
                        v(x, -0.85, z + 4.),
                        v(toe(i + 1), -16., z + 4.),
                        v(toe(i), -16., z),
                    ];
                    if side < 0. {
                        face.reverse();
                    }
                    m.quad(face, rock);
                }
            }
            for sign in [-1., 1.] {
                let z = 10. * sign;
                let mut face = [
                    v(-4.5, -0.85, z),
                    v(4.5, -0.85, z),
                    v(6.7, -16., z),
                    v(-6.7, -16., z),
                ];
                if sign > 0. {
                    face.reverse();
                }
                m.quad(face, rock);
            }
            if matches!(bed, RailBed::Ledge | RailBed::Tunnel) {
                // Snow follows a broken ridge above the cutting. The track-side
                // face stands back from the trains all the way to each portal.
                let rim = |i: usize| {
                    let (x, y) = [
                        (6.2, 6.5),
                        (5.4, 8.4),
                        (6.4, 11.2),
                        (5.9, 7.8),
                        (6.8, 10.0),
                        (6.2, 6.5),
                    ][i];
                    v(x, y, -10. + 4. * i as f32)
                };
                for i in 0..5 {
                    let a = rim(i);
                    let b = rim(i + 1);
                    let foot = |p: Vec3| v(4.55, -0.7, p.z);
                    let crown = |p: Vec3| v(p.x + 3.6, p.y + 0.8, p.z);
                    let toe = |p: Vec3| v(13.1, -15., p.z);
                    m.quad([foot(a), foot(b), b, a], rock);
                    m.quad([a, b, crown(b), crown(a)], Color::srgb(0.81, 0.85, 0.84));
                    m.quad([crown(a), crown(b), toe(b), toe(a)], rock);
                }
                for (i, reverse) in [(0, true), (5, false)] {
                    let p = rim(i);
                    let mut end = [
                        v(4.55, -15., p.z),
                        p,
                        v(p.x + 3.6, p.y + 0.8, p.z),
                        v(13.1, -15., p.z),
                    ];
                    if !reverse {
                        end.reverse();
                    }
                    m.quad(end, rock);
                }
            }
            if bed == RailBed::Depot {
                for side in [-1., 1.] {
                    m.slab(v(side * 3.75, 2.9, 0.), v(1.6, 5.8, 20.3), BRICK);
                    for z in [-9., -4.5, 0., 4.5, 9.] {
                        m.slab(v(side * 4.6, 3.8, z), v(0.22, 1.2, 2.5), WINDOW);
                        m.slab(v(side * 4.6, 2.6, z + 1.8), v(0.36, 5.3, 0.50), IRON);
                    }
                }
                m.slab(v(0., 6., 0.), v(9.6, 0.68, 20.5), TIN);
                m.slab(v(0., 3., -9.9), v(8.6, 6., 0.4), BRICK);
            }
            if bed == RailBed::Tunnel {
                for side in [-1., 1.] {
                    m.slab(v(3.75 * side, 2.9, 0.), v(1.75, 5.8, 20.4), rock);
                    for z in [-9.85, 9.85] {
                        for course in 0..5 {
                            m.slab(
                                v(3.68 * side, 0.5 + course as f32 * 1.02, z),
                                v(1.7, 0.96, 1.),
                                CONCRETE,
                            );
                        }
                        m.girder(
                            v(3.5 * side, 4.9, z),
                            v(2.0 * side, 6.15, z),
                            0.95,
                            CONCRETE,
                        );
                    }
                }
                m.slab(v(0., 6.25, 0.), v(9.4, 1., 20.3), rock);
                // A mantle of bedrock runs from the seaward lip to the ridge
                // behind the bore. The cut faces show at both tunnel mouths.
                let profile = |i: usize| {
                    let z = -10. + 4. * i as f32;
                    [
                        v(-4.6, 6.75, z),
                        v(-3.8, [7.1, 8.2, 7.8, 9.0, 8.0, 7.5][i], z),
                        v(
                            [0.8, 1.5, 0.5, 1.8, 1.2, 0.8][i],
                            [8.3, 9.7, 10.2, 11.1, 9.8, 8.5][i],
                            z,
                        ),
                        v(6.5, [7.8, 9.2, 11.6, 8.3, 10.5, 7.9][i], z),
                    ]
                };
                let snow = Color::srgb(0.81, 0.85, 0.84);
                for i in 0..5 {
                    let a = profile(i);
                    let b = profile(i + 1);
                    for strip in 0..3 {
                        m.quad(
                            [a[strip], b[strip], b[strip + 1], a[strip + 1]],
                            if strip == 0 { rock } else { snow },
                        );
                    }
                }
                for (i, sign) in [(0, -1.), (5, 1.)] {
                    let ridge = profile(i);
                    for s in 0..3 {
                        let (a, b) = (ridge[s], ridge[s + 1]);
                        let mut face = [a, b, v(b.x, 6.24, b.z), v(a.x, 6.24, a.z)];
                        if sign > 0. {
                            face.reverse();
                        }
                        m.quad(face, rock);
                    }
                    let z = 10. * sign;
                    for j in 0..7 {
                        let angle = (j as f32 + 0.5) * std::f32::consts::PI / 7.;
                        let (sn, cs) = angle.sin_cos();
                        m.block(
                            v(3.35 * cs, 4.65 + 1.66 * sn, z),
                            v(1.38, 0.78, 1.1),
                            Quat::from_rotation_z((-1.66 * cs).atan2(3.35 * sn)),
                            CONCRETE,
                        );
                    }
                }
            }
        }
    }
}

fn rolling_stock(m: &mut Works, engine: bool, ruined: bool) {
    let v = Vec3::new;
    m.slab(v(0., 0.95, 0.), v(2.75, 0.56, 7.35), IRON);
    for sign in [-1., 1.] {
        m.slab(v(0., 0.91, sign * 3.91), v(0.44, 0.22, 0.78), STEEL);
        m.slab(v(0., 0.96, sign * 4.13), v(0.61, 0.32, 0.25), CHAR);
    }
    for side in [-1., 1.] {
        for z in [-2.4, -0.8, 0.8, 2.4] {
            let hub = v(side * 1.16, 0.56, z);
            m.tube(hub - Vec3::X * 0.15, hub + Vec3::X * 0.15, 0.53, 0.53, CHAR);
            m.tube(
                hub + Vec3::X * side * 0.16,
                hub + Vec3::X * side * 0.24,
                0.26,
                0.26,
                OXIDE,
            );
        }
        if engine {
            m.slab(v(side * 1.42, 0.50, 0.), v(0.13, 0.14, 5.25), STEEL);
        }
    }
    if engine {
        let coat = if ruined { CHAR } else { MARINE_BLUE };
        m.tube(v(0., 2., -2.97), v(0., 2., 1.48), 0.97, 0.97, coat);
        for z in [-2.72, -1.3, 0.22] {
            m.tube(v(0., 2., z), v(0., 2., z + 0.12), 1., 1., IRON);
        }
        m.stack(
            v(0., 2.77, -2.35),
            if ruined { 0.45 } else { 1.35 },
            0.30,
            0.48,
            CHAR,
        );
        m.stack(v(0., 2.75, -0.55), 0.53, 0.44, 0.4, OCHRE);
        m.slab(v(0., 2.02, 2.15), v(2.68, 1.55, 2.45), coat);
        for x in [-1.18, 1.18] {
            for z in [1.18, 3.08] {
                m.slab(v(x, 3.12, z), v(0.17, 1.2, 0.18), IRON);
            }
        }
        m.slab(v(0., 3.82, 2.1), v(2.95, 0.25, 2.72), coat);
        m.slab(v(0., 1.06, -3.65), v(2.85, 0.54, 0.32), OXIDE);
        m.stack(v(0., 2.88, -2.95), 0.27, 0.24, 0.22, STRIPE);
    } else {
        m.slab(v(0., 1.18, 0.), v(2.96, 0.25, 7.03), TIMBER);
        if !ruined {
            for z in [-1.65, 1.65] {
                m.slab(v(0., 2.12, z), v(2.63, 1.64, 2.95), OXIDE);
                m.slab(v(0., 3.02, z), v(2.51, 0.17, 2.9), TIMBER);
                for strap in [-0.91, 0.91] {
                    m.slab(v(0., 2.21, z + strap), v(2.69, 1.85, 0.16), IRON);
                }
            }
        }
    }
}

fn mast(m: &mut Works) {
    let v = Vec3::new;
    m.slab(v(0., 1., 0.), v(4.6, 2., 4.1), CONCRETE);
    for i in 0..4 {
        let y = 2. + i as f32 * 3.;
        let r = 1.9 - i as f32 * 0.35;
        let top = r - 0.35;
        for x in [-1., 1.] {
            for z in [-1., 1.] {
                m.girder(v(x * r, y, z * r), v(x * top, y + 3., z * top), 0.23, STEEL);
                m.girder(v(x * r, y, z * r), v(-x * top, y + 3., z * top), 0.13, IRON);
                m.girder(v(x * r, y, z * r), v(x * top, y + 3., -z * top), 0.13, IRON);
            }
        }
    }
    m.stack(v(0., 14., 0.), 2.4, 0.17, 0.08, IRON);
    for y in [14.3, 15.4] {
        m.girder(v(-1.8, y, 0.), v(1.8, y, 0.), 0.12, STRIPE);
    }
}
