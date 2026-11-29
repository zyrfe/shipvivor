//! The service yards inland of the slips and the wooded shoulders around them.
//! All positions here are in the island mesh's frame, with the slips facing -Z.
use super::super::foreshore::{self, Coast};
use super::{CONCRETE, Harbour, IRON, MARINE_BLUE, OXIDE, ROOF, STEEL, STRIPE, TIMBER, Works};
use crate::surfaces::{hash, sample};
use bevy::prelude::*;
use shipvivor_encounter::{IndustrialYard, Port};
use std::f32::consts::TAU;

#[derive(Clone, Copy)]
struct Strip {
    from: Vec2,
    to: Vec2,
    width: f32, // Half-width, with round ends.
}

impl Strip {
    fn nearest(&self, p: Vec2) -> Vec2 {
        let d = self.to - self.from;
        let t = ((p - self.from).dot(d) / d.length_squared().max(0.001)).clamp(0., 1.);
        self.from.lerp(self.to, t)
    }
    fn distance(&self, p: Vec2) -> f32 {
        self.nearest(p).distance(p) - self.width
    }
}

#[derive(Clone, Copy)]
enum Load {
    LoadingBay,
    Timber,
    Cable,
    Receivers,
    PipeRack,
}

struct Layout {
    lots: Vec<(Vec2, Load)>,
    lanes: Vec<Strip>,
    power: Option<Strip>,
    pines: Vec<(Vec2, f32)>,
    rocks: Vec<(Vec2, Vec3)>,
}

/// Reused body IDs can refer to a new piece of coast after a change of passage.
/// Only permanent geography participates, so a fallen span or gun leaves the layout alone.
pub(in super::super) fn seed(port: &Port) -> u32 {
    let point = |p: Vec2| hash(p.x.to_bits()) ^ hash(p.y.to_bits()).rotate_left(13);
    let kind = match port.industrial_yard() {
        Some(IndustrialYard::RedShift) => 2,
        Some(IndustrialYard::BellWorks) => 3,
        None => u32::from(port.airfield().is_some()),
    };
    let rail = port
        .railway
        .as_ref()
        .map_or(0, |r| point(r.sections[0].start));
    hash(
        point(port.body.pos)
            ^ port.body.heading.to_bits()
            ^ rail
            ^ (kind << 8)
            ^ port.turrets().len() as u32,
    )
}

fn working_footprints(port: &Port, harbour: Harbour) -> Vec<Strip> {
    let forward = port.body.forward();
    let local = |world: Vec2| {
        let d = world - port.body.pos;
        Vec2::new(d.dot(forward.perp()), -d.dot(forward))
    };
    let mut occupied = Vec::new();
    let mut reserve = |from, to, width| occupied.push(Strip { from, to, width });
    for (i, _) in port.docks().iter().enumerate() {
        let p = local(port.dock_position(i));
        reserve(p + Vec2::Y * 5.5, p - Vec2::Y * 50., 8.2);
    }
    for (i, _) in port.factories().iter().enumerate() {
        let p = local(port.factory_position(i));
        let wing = if port.is_storehouse(i) { 6. } else { 3. };
        reserve(p - Vec2::X * wing, p + Vec2::X * wing, 6.);
    }
    for gun in port.turrets() {
        let p = local(gun.position(&port.body));
        reserve(p, p, gun.radius() + 3.);
    }
    if port.industrial_yard().is_some() {
        let hall = local(port.industrial_center());
        reserve(hall - Vec2::X * 24., hall + Vec2::X * 24., 13.);
    }
    if harbour == Harbour::TwinMills {
        reserve(
            local(port.factory_position(0)),
            local(port.factory_position(1)),
            3.,
        );
    }
    if harbour == Harbour::Foundry {
        for track in super::plate_tracks() {
            for pair in track.windows(2) {
                reserve(pair[0], pair[1], 2.);
            }
        }
    }
    if let Some(line) = &port.railway {
        for s in line.sections.iter() {
            reserve(local(s.start), local(s.end), 9.);
        }
    }
    occupied
}

fn layout(port: &Port, harbour: Harbour, seed: u32) -> Layout {
    let coast = Coast::Yard(harbour);
    let mut occupied = working_footprints(port, harbour);
    let clear = |used: &[Strip], p: Vec2, radius: f32| used.iter().all(|s| s.distance(p) > radius);
    let mut yards = Layout {
        lots: Vec::new(),
        lanes: vec![Strip {
            from: Vec2::new(0., -24.),
            to: Vec2::new(0., 21.),
            width: 2.0,
        }],
        power: None,
        pines: Vec::new(),
        rocks: Vec::new(),
    };
    use Load::*;
    let loads: &[Load] = match harbour {
        Harbour::Cannery => &[LoadingBay, Timber, Cable],
        Harbour::TwinMills => &[Cable, Timber, LoadingBay, PipeRack],
        Harbour::Foundry => &[Receivers, PipeRack, Cable, LoadingBay, PipeRack],
    };
    // Start across from the quays, then use the shoulders of the service road.
    // A siding can take up any one of these lots on a boss island.
    let mirror = if seed & 1 == 0 { 1. } else { -1. };
    let preferred = [
        (-12., -14.),
        (13., 11.),
        (-11., 19.),
        (12., -4.),
        (-23., -17.5),
        (23., 17.),
        (-25., 9.),
        (25., -3.),
        (-12., -3.),
        (11., 21.),
        (11., -18.),
    ];
    let shoulders = (-4..=4).flat_map(|row| {
        [-1., 1., -2., 2., -3., 3., -4., 4.].map(|col| (col * 7.5, row as f32 * 7.))
    });
    for (x, z) in preferred.into_iter().chain(shoulders) {
        let p = Vec2::new(x * mirror, z);
        if !clear(&occupied, p, 5.4)
            || !clear(&yards.lanes, p, 4.8)
            || [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y]
                .into_iter()
                .any(|side| coast.height(p + side * 5.2) < 3.10)
        {
            continue;
        }
        let entry = yards
            .lanes
            .iter()
            .map(|lane| lane.nearest(p))
            .filter(|&a| (0..8).all(|i| clear(&occupied, a.lerp(p, i as f32 / 8.), 1.6)))
            .min_by(|a, b| a.distance_squared(p).total_cmp(&b.distance_squared(p)));
        let Some(entry) = entry else { continue };
        let end = p + (entry - p).normalize() * 3.05;
        let lane = Strip {
            from: entry,
            to: end,
            width: 1.65,
        };
        yards.lanes.push(lane);
        occupied.push(Strip {
            from: p,
            to: p,
            width: 5.7,
        });
        yards.lots.push((p, loads[yards.lots.len()]));
        if yards.lots.len() == loads.len() {
            break;
        }
    }
    // Run the overhead feeder along a free curb. Lorries can cross under the wire,
    // but the three poles need solid shoulders outside the turning aprons.
    let feeders = [-3.8, 3.8].into_iter().flat_map(|x| {
        [-18., -12., -6.].map(|z| Strip {
            from: Vec2::new(x, z),
            to: Vec2::new(x, z + 23.),
            width: 1.15,
        })
    });
    yards.power = feeders.into_iter().find(|s| {
        (0..=8).all(|i| clear(&occupied, s.from.lerp(s.to, i as f32 / 8.), s.width))
            && [s.from, s.from.midpoint(s.to), s.to]
                .into_iter()
                .all(|at| clear(&yards.lanes, at, 0.45))
    });
    occupied.extend(yards.power);
    occupied.extend_from_slice(&yards.lanes);

    // Pockets of wind-pruned spruce alternate with exposed shelves of jointed granite.
    // Keep the open lip of the quay low and leave a clear view along the slips.
    for grove in 0..30 {
        if grove >= 10 && yards.pines.len() >= 12 {
            break;
        }
        let angle = TAU * ((grove % 10) as f32 + 0.7 * sample(grove, 1, seed)) / 10.
            + 0.24 * (grove / 10) as f32;
        let centre = Vec2::from_angle(angle) * (29. + 9. * sample(grove, 2, seed));
        for j in 0..9 {
            let i = grove * 9 + j;
            let p = centre
                + Vec2::from_angle(TAU * sample(i, 3, seed)) * (10. * sample(i, 4, seed).sqrt());
            let height = 3.8 + (if p.y < -12. { 2. } else { 4.6 }) * sample(i, 5, seed);
            let radius = height * 0.33;
            if coast.height(p) < 2.55
                || p.length() < 22.
                || (p.y < -18. && p.x.abs() < 19.)
                || !clear(&occupied, p, radius)
            {
                continue;
            }
            yards.pines.push((p, height));
            occupied.push(Strip {
                from: p,
                to: p,
                width: radius,
            });
        }
    }
    for ledge in 0..50 {
        if ledge >= 20 && yards.rocks.len() >= 9 {
            break;
        }
        let angle = TAU * ((ledge % 20) as f32 + sample(ledge, 6, seed)) / 20.;
        let centre = Vec2::from_angle(angle) * (33. + 9. * sample(ledge, 7, seed));
        for j in 0..7 {
            let i = ledge * 7 + j;
            let p = centre
                + Vec2::new(
                    (sample(i, 8, seed) - 0.5) * 11.,
                    (sample(i, 9, seed) - 0.5) * 6.,
                );
            let w = if j == 0 {
                3.2
            } else {
                0.8 + 1.6 * sample(i, 10, seed)
            };
            if coast.height(p) < 1.65 || !clear(&occupied, p, w) {
                continue;
            }
            yards
                .rocks
                .push((p, Vec3::new(w, 0.32 + 0.62 * w, 0.69 * w)));
            occupied.push(Strip {
                from: p,
                to: p,
                width: w * 0.75,
            });
        }
    }
    yards
}

pub(in super::super) fn meshes(port: &Port, harbour: Harbour, seed: u32) -> [Mesh; 2] {
    let coast = Coast::Yard(harbour);
    let yard = layout(port, harbour, seed);
    let mut bank = foreshore::features();
    for (i, (p, h)) in yard.pines.into_iter().enumerate() {
        let root = p.extend(coast.height(p) - 0.18).xzy();
        let tree_seed = hash(seed ^ i as u32) >> 1;
        bank.yard_pine(root, h, tree_seed);
    }
    for (i, (p, size)) in yard.rocks.into_iter().enumerate() {
        let foot = p.extend(coast.height(p) - 0.56).xzy();
        bank.slab(
            foot,
            size,
            0.44 + 0.35 * sample(i as u32, 12, seed),
            hash(i as u32 ^ seed) >> 1,
        );
    }
    let mut m = Works::default();
    for (i, lane) in yard.lanes.iter().enumerate() {
        service_lane(&mut m, lane, i == 0);
    }
    if let Some(line) = yard.power {
        feeder(&mut m, line);
    }
    for (p, load) in yard.lots {
        stockyard(&mut m, p.extend(coast.height(p)).xzy(), load);
    }
    [bank.finish(), m.finish()]
}

fn feeder(m: &mut Works, line: Strip) {
    let poles = [line.from, line.from.midpoint(line.to), line.to].map(|p| p.extend(3.13).xzy());
    for foot in poles {
        m.stack(foot, 5.35, 0.22, 0.14, TIMBER);
        m.slab(foot + Vec3::Y * 5.03, Vec3::new(2.45, 0.19, 0.22), TIMBER);
        for side in [-1., 1.] {
            let tip = foot + Vec3::new(side, 5.13, 0.);
            m.girder(foot + Vec3::Y * 4.39, tip, 0.09, IRON);
            m.stack(tip, 0.33, 0.15, 0.11, STRIPE);
        }
    }
    for span in poles.windows(2) {
        for side in [-1., 1.] {
            let wire = Vec3::new(side, 5.46, 0.);
            let sag = span[0].midpoint(span[1]) + wire - Vec3::Y * 0.44;
            m.girder(span[0] + wire, sag, 0.07, IRON);
            m.girder(sag, span[1] + wire, 0.07, IRON);
        }
    }
}

// Each turning off the road joins a loading apron. Dark wheel ruts and pale gravel
// shoulders make the route readable even in a distant view of the snowy island.
fn service_lane(m: &mut Works, lane: &Strip, main: bool) {
    let dir = (lane.to - lane.from).normalize();
    let across = dir.perp();
    let rise = if main { 3.19 } else { 3.17 };
    let mut band = |left, right, y, tone| {
        let edge = |p: Vec2, w: f32| (p + across * w).extend(y).xzy();
        m.quad(
            [
                edge(lane.from, left),
                edge(lane.from, right),
                edge(lane.to, right),
                edge(lane.to, left),
            ],
            tone,
        );
    };
    let w = lane.width;
    band(-w - 0.28, w + 0.28, rise, Color::srgb_u8(160, 152, 131));
    band(-w, w, rise + 0.012, Color::srgb_u8(119, 115, 102));
    for side in [-1., 1.] {
        let track = side * 0.80;
        band(
            track - 0.17,
            track + 0.17,
            rise + 0.022,
            Color::srgb_u8(92, 91, 82),
        );
    }
}

fn stockyard(m: &mut Works, foot: Vec3, load: Load) {
    let v = Vec3::new;
    let at = |x, y, z| foot + v(x, y, z);
    m.slab(at(0., 0.07, 0.), v(8.2, 0.24, 6.4), CONCRETE);
    match load {
        Load::LoadingBay => {
            for x in [-3.6, 3.6] {
                for z in [-2.5, 2.5] {
                    m.slab(at(x, 1.8, z), v(0.24, 3.5, 0.24), TIMBER);
                    m.girder(at(x, 2.6, z), at(x * 0.72, 3.45, z), 0.17, TIMBER);
                }
                m.slab(at(x, 3.45, 0.), v(0.25, 0.22, 5.8), TIMBER);
            }
            // Twin pitches over open sides, the cargo still visible from the water.
            for side in [-1., 1.] {
                m.block(
                    at(0., 3.95, side * 1.54),
                    v(8.45, 0.18, 3.25),
                    Quat::from_rotation_x(side * 0.26),
                    MARINE_BLUE,
                );
            }
            for (x, z, count) in [
                (-2.25, 1., 2),
                (-0.48, 1., 2),
                (1.6, 1., 1),
                (1.6, -0.65, 1),
            ] {
                for j in 0..count {
                    let y = 0.76 + 1.17 * j as f32;
                    m.slab(
                        at(x, y, z),
                        v(1.65, 1.12, 1.5),
                        Color::srgb_u8(168, 120, 72),
                    );
                    for dx in [-0.62, 0.62] {
                        m.slab(at(x + dx, y, z), v(0.11, 1.15, 1.53), TIMBER);
                    }
                }
            }
        }
        Load::Timber | Load::PipeRack => {
            for x in [-2.7, 2.7] {
                m.slab(at(x, 0.35, 0.), v(0.54, 0.34, 4.95), TIMBER);
                for z in [-2.1, 2.1] {
                    m.slab(at(x, 1.48, z), v(0.22, 2.55, 0.22), OXIDE);
                }
            }
            for row in 0..3 {
                for j in 0..(4 - row) {
                    let z = (j as f32 + 0.5 * row as f32 - 1.5) * 0.89;
                    let y = 0.94 + 0.76 * row as f32;
                    let x = 0.18 * ((row * 4 + j) as f32 * 2.7).sin();
                    if matches!(load, Load::Timber) {
                        m.slab(
                            at(x, y, z),
                            v(7.3, 0.75, 0.80),
                            Color::srgb_u8(153 + 8 * j, 111 + 5 * row, 72),
                        );
                    } else {
                        m.tube(at(x - 3.6, y, z), at(x + 3.6, y, z), 0.43, 0.43, STEEL);
                        // Collars and dark mouths at both ends of each length of pipe.
                        for side in [-1., 1.] {
                            m.tube(
                                at(x + side * 3.46, y, z),
                                at(x + side * 3.6, y, z),
                                0.46,
                                0.46,
                                STEEL,
                            );
                            let end = x + side * 3.62;
                            m.tube(at(end - 0.02 * side, y, z), at(end, y, z), 0.30, 0.30, IRON);
                        }
                    }
                }
            }
        }
        Load::Cable => {
            for (x, z, r) in [(-2.2, -0.65, 1.23), (0.2, 1.1, 1.05), (2.25, -1.15, 1.42)] {
                let y = 0.22 + r;
                m.tube(
                    at(x - 0.81, y, z),
                    at(x + 0.81, y, z),
                    r * 0.78,
                    r * 0.78,
                    IRON,
                );
                for side in [-1., 1.] {
                    m.tube(
                        at(x + side * 0.73, y, z),
                        at(x + side * 0.91, y, z),
                        r,
                        r,
                        TIMBER,
                    );
                    m.tube(
                        at(x + side * 0.72, y, z),
                        at(x + side * 0.96, y, z),
                        0.25,
                        0.25,
                        STEEL,
                    );
                }
                for dz in [-1., 1.] {
                    m.slab(at(x, 0.36, z + dz * r * 0.75), v(1.92, 0.34, 0.40), TIMBER);
                }
            }
        }
        Load::Receivers => {
            // The paired compressor vessels share a header carried on concrete saddles.
            for z in [-1.55, 1.55] {
                for x in [-1.9, 1.9] {
                    m.slab(at(x, 0.57, z), v(0.72, 0.88, 2.15), STEEL);
                }
                let y = 1.76;
                m.tube(at(-2.9, y, z), at(2.9, y, z), 1.13, 1.13, ROOF);
                for side in [-1., 1.] {
                    m.tube(at(side * 2.9, y, z), at(side * 3.4, y, z), 1.13, 0.72, ROOF);
                    let x = 1.85 * side;
                    m.tube(at(x - 0.09, y, z), at(x + 0.09, y, z), 1.17, 1.17, IRON);
                }
                m.tube(at(2.55, 2.67, z), at(2.55, 3.35, z), 0.17, 0.17, OXIDE);
            }
            m.tube(
                at(2.55, 3.34, -1.72),
                at(2.55, 3.34, 1.72),
                0.18,
                0.18,
                OXIDE,
            );
            m.tube(at(2.55, 3.34, 0.), at(2.55, 3.82, 0.), 0.12, 0.12, STEEL);
            m.tube(at(2.55, 3.81, 0.), at(2.55, 3.90, 0.), 0.43, 0.43, STRIPE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shipvivor_encounter::{AIRFIELD_WORKS, Battle, Chart, EnemyClass, HarbourSite};

    fn island(works: u8, n: u32) -> Battle {
        let mut chart = Chart::classic([Vec2::NEG_Y * 200.; 5]);
        chart.harbours = vec![HarbourSite {
            pos: Vec2::new(530. + n as f32 * 11., -80.),
            heading: n as f32 * 0.87,
            works,
            stage: 0,
        }];
        if works == AIRFIELD_WORKS {
            let port = chart.harbours[0];
            chart.islets.push(shipvivor_encounter::Islet {
                pos: port.pos + shipvivor_compass::direction(port.heading).perp() * 180.,
                heading: port.heading,
                radius: shipvivor_encounter::AIRFIELD_RADIUS,
                kind: shipvivor_encounter::LandmarkKind::Airfield,
            });
        }
        let b = Battle::for_chart(60., &chart);
        if n.is_multiple_of(2) {
            b.with_boss(EnemyClass::Parliament)
        } else {
            b
        }
    }

    #[test]
    fn every_kind_of_yard_has_stock_and_wooded_shore_around_its_working_slips() {
        for works in [1, 2, 3, AIRFIELD_WORKS, 5, 6] {
            for n in 0..16 {
                let battle = island(works, n);
                let port = &battle.ports()[0];
                let harbour = if port.airfield().is_some() {
                    Harbour::Cannery
                } else {
                    Harbour::for_factories(port.works_count())
                };
                let plan = layout(port, harbour, seed(port));
                let counts = (plan.lots.len(), plan.pines.len(), plan.rocks.len());
                assert!(
                    counts.0 >= 3 && counts.1 >= 8 && counts.2 >= 6,
                    "yard {works}, chart {n}, counts {counts:?}"
                );
                let forward = port.body.forward();
                for (p, _) in &plan.lots {
                    let world = port.body.pos + forward.perp() * p.x - forward * p.y;
                    for gun in port.turrets() {
                        assert!(world.distance(gun.position(&port.body)) > gun.radius() + 5.);
                    }
                    for i in 0..port.factories().len() {
                        assert!(world.distance(port.factory_position(i)) > 10.);
                    }
                }
                for (p, _) in plan.pines {
                    assert!(Coast::Yard(harbour).height(p) >= 2.55);
                    for slip in harbour.slips() {
                        assert!(p.y > -24. || (p.x - slip).abs() > 8.);
                    }
                    for lane in &plan.lanes {
                        assert!(lane.distance(p) > 1.);
                    }
                }
            }
        }
    }
}
