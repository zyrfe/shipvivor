//! A ship going down as she was sunk: by the head or the stern where the sea is in her,
//! rolled over onto the side she was holed on, or broken in two where a blow far too
//! heavy for her landed, each half going down on its own.
use super::{Actor, Kit, Shape, draw_vessel, pose};
use bevy::mesh::{Indices, VertexAttributeValues};
use bevy::prelude::*;
use shipvivor_encounter::{Battle, Effect, EnemyClass};
use shipvivor_shipyard::{Founder, Side};
use std::collections::HashMap;
use std::f32::consts::PI;

/// Places a broken wreck may part at, as shares of her length from the bow. A break is
/// drawn at the nearest of them.
const BREAKS: usize = 13;
const FIRST_BREAK: f32 = 0.2;
const BREAK_STEP: f32 = 0.05;
/// How far the torn edge wanders either side of the break, as a share of her length.
const RAGGED: f32 = 0.035;
/// The stock hull mesh's half-beam and deck height before it is scaled to a class, and
/// the length its bow is drawn out to (see `Shape::Ship`).
const STOCK_BEAM: f32 = 2.75;
const STOCK_DECK: f32 = 1.55;
const STOCK_BOW: f32 = 16.;

/// The two halves of each class's hull and deckwork, parted at each break as a broken
/// wreck first needs them: hull fore, hull aft, deckwork fore, deckwork aft.
#[derive(Resource, Default)]
pub struct Halves(HashMap<(EnemyClass, u8), [Handle<Mesh>; 4]>);

impl Halves {
    pub fn get(&self, class: EnemyClass, station: u8) -> Option<&[Handle<Mesh>; 4]> {
        self.0.get(&(class, station))
    }

    /// Part her hull and deckwork at `station`, unless that is done already.
    pub fn ensure(&mut self, meshes: &mut Assets<Mesh>, kit: &Kit, class: EnemyClass, station: u8) {
        if self.0.contains_key(&(class, station)) {
            return;
        }
        let p = class.profile();
        let cut = station_z(class, station);
        let ragged = RAGGED * length(class);
        let stock = STOCK_BOW / p.hull.bow;
        let (Some(hull), Some(deck)) = (
            meshes.get(&kit.hull).cloned(),
            meshes.get(&kit.fleet[&class].deckwork).cloned(),
        ) else {
            return;
        };
        let hull = |fore| {
            part(
                &hull,
                cut * stock,
                ragged * stock,
                (STOCK_BEAM, STOCK_DECK),
                fore,
            )
        };
        let deck = |fore| part(&deck, cut, ragged, (p.hull.radius, p.deck), fore);
        let halves = [hull(true), hull(false), deck(true), deck(false)].map(|m| meshes.add(m));
        self.0.insert((class, station), halves);
    }
}

/// Her length from bow tip to stern, in her own metres.
fn length(class: EnemyClass) -> f32 {
    let h = class.profile().hull;
    h.bow + h.stern
}

/// Where along her a break at `station` lies, in her own frame: metres aft of her
/// middle, forward being negative.
pub fn station_z(class: EnemyClass, station: u8) -> f32 {
    let share = FIRST_BREAK + BREAK_STEP * f32::from(station);
    -class.profile().hull.bow + share * length(class)
}

/// The break nearest a share of her length from the bow.
fn station(share: f32) -> u8 {
    ((share - FIRST_BREAK) / BREAK_STEP)
        .round()
        .clamp(0., (BREAKS - 1) as f32) as u8
}

/// The triangles of `mesh` fore of `cut`, or aft of it, along a torn edge that wanders
/// `ragged` either side. `size` is the half-beam and deck height of the space the mesh
/// is built in, so the hull and her deckwork tear along the same line.
fn part(mesh: &Mesh, cut: f32, ragged: f32, size: (f32, f32), fore: bool) -> Mesh {
    let Some(VertexAttributeValues::Float32x3(at)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
    else {
        return mesh.clone();
    };
    let corners: Vec<u32> = match mesh.indices() {
        Some(indices) => indices.iter().map(|i| i as u32).collect(),
        None => (0..at.len() as u32).collect(),
    };
    let mut kept = Vec::with_capacity(corners.len() / 2);
    for tri in corners.as_chunks::<3>().0 {
        let c = tri
            .iter()
            .map(|&i| Vec3::from(at[i as usize]))
            .sum::<Vec3>()
            / 3.;
        let (x, y) = (c.x / size.0, c.y / size.1);
        let tear = 0.6 * (2.9 * x + 4.1 * y).sin() + 0.4 * (7.3 * x - 5.2 * y + 1.3).sin();
        if (c.z < cut + ragged * tear) == fore {
            kept.extend_from_slice(tri);
        }
    }
    let mut half = mesh.clone();
    half.insert_indices(Indices::U32(kept));
    half
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

/// Progress from 0 to 1 through the stretch of `u` from `from` to `to`.
fn between(u: f32, from: f32, to: f32) -> f32 {
    ((u - from) / (to - from)).clamp(0., 1.)
}

/// `xf` turned by `turn` about `pivot` in its own frame.
fn about(xf: Transform, pivot: Vec3, turn: Quat) -> Transform {
    xf.mul_transform(Transform::from_translation(pivot))
        .mul_transform(Transform::from_rotation(turn))
        .mul_transform(Transform::from_translation(-pivot))
}

/// One way or the other, fixed by her wreck's id.
fn either(id: u64) -> f32 {
    if id.is_multiple_of(2) { 1. } else { -1. }
}

/// How the wreck lies `u` of the way through her going down.
enum Wreckage {
    Whole(Transform),
    Broken {
        station: u8,
        /// Her frame as she was before she parted, and each half's.
        base: Transform,
        fore: Transform,
        aft: Transform,
    },
}

fn wreckage(e: &Effect, class: EnemyClass, founder: Option<Founder>, share: f32) -> Wreckage {
    let p = class.profile();
    let length = length(class);
    let u = e.age / e.kind.lifetime();
    let id = e.body.id;
    match founder {
        // The sea in her fore or after part pulls that end down. She settles by it,
        // then the other end rises out of the water as she plunges.
        Some(Founder::ByTheHead | Founder::ByTheStern) => {
            let end = if founder == Some(Founder::ByTheHead) {
                -1.
            } else {
                1.
            };
            let settle = between(u, 0., 0.3);
            let plunge = between(u, 0.3, 1.);
            let pitch = 0.1 * settle + 1.05 * smooth(plunge);
            let depth = 0.03 * length * settle + 0.9 * length * plunge * plunge;
            let base = pose(&e.body, -depth);
            let pivot = Vec3::new(0., 0., end * 0.3 * length);
            let mut xf = about(base, pivot, Quat::from_rotation_x(end * pitch));
            xf.rotate_local_z(either(id) * 0.08 * settle);
            Wreckage::Whole(xf)
        }
        // Lists to the side she was holed on, goes over about that side's waterline
        // until she lies keel up, and goes down so.
        Some(Founder::Capsized(side)) => {
            let to = if side == Side::Starboard { 1. } else { -1. };
            let list = between(u, 0., 0.25);
            let over = smooth(between(u, 0.2, 0.6));
            let gone = between(u, 0.55, 1.);
            let roll = 0.35 * list + 2.45 * over;
            let depth = 0.02 * length * list
                + 0.3 * p.deck * over
                + (3. * p.deck + 2. * p.hull.radius + 0.08 * length) * gone * gone;
            let base = pose(&e.body, -depth);
            let pivot = Vec3::new(to * p.hull.radius, 0., 0.);
            let mut xf = about(base, pivot, Quat::from_rotation_z(-to * roll));
            xf.rotate_local_x(either(id) * 0.3 * gone * gone);
            Wreckage::Whole(xf)
        }
        // Her back broken, she heaves at the blow and parts. Each half swings up about
        // the break as it fills, bow and stern rising, and they go down drifting apart.
        Some(Founder::Broken { .. }) => {
            let station = station(share);
            let cut = station_z(class, station);
            let heave = 0.3 * p.deck * (PI * between(u, 0., 0.08)).sin();
            let fold = smooth(between(u, 0.02, 0.6));
            let gone = between(u, 0.2, 1.);
            let depth = 0.04 * length * between(u, 0., 0.2) + 0.78 * length * gone * gone - heave;
            let base = pose(&e.body, -depth);
            let gap = 0.05 * length * fold;
            let pivot = Vec3::new(0., 0., cut);
            let twist = either(id) * fold;
            let fore = about(
                base.mul_transform(Transform::from_xyz(0., 0., -gap)),
                pivot,
                Quat::from_rotation_x(1.0 * fold) * Quat::from_rotation_z(0.22 * twist),
            );
            let aft = about(
                base.mul_transform(Transform::from_xyz(0., 0., gap)),
                pivot,
                Quat::from_rotation_x(-0.85 * fold) * Quat::from_rotation_z(-0.16 * twist),
            );
            Wreckage::Broken {
                station,
                base,
                fore,
                aft,
            }
        }
        // As a wreck was drawn before she knew how she went down.
        None => {
            let mut xf = pose(&e.body, -e.age * e.age * 0.68);
            xf.rotate_local_z(e.age * 0.42);
            xf.rotate_local_x(e.age * 0.12);
            Wreckage::Whole(xf)
        }
    }
}

/// Draw a ship's wreck going down, as the fight left her and as she was sunk.
pub fn draw(
    e: &Effect,
    class: EnemyClass,
    battle: &Battle,
    elapsed: f32,
    kit: &Kit,
    wanted: &mut HashMap<Actor, Transform>,
) {
    let p = class.profile();
    let id = e.body.id;
    let age = e.age;
    let sinking = battle.sinking(id);
    let founder = sinking.and_then(|r| r.vessel().founder());
    let share = match (founder, sinking) {
        (Some(Founder::Broken { aft }), Some(r)) => aft / r.vessel().design().length(),
        _ => 0.5,
    };
    let lay = |xf: Transform, wanted: &mut HashMap<Actor, Transform>| match sinking {
        Some(r) => draw_vessel(
            r,
            id,
            xf,
            battle.at_sea(),
            elapsed,
            kit,
            crate::boss_models::look(battle, id),
            wanted,
        ),
        None => {
            wanted.insert(Actor(id, Shape::Ship(class)), xf);
            if kit.fleet[&class].upperworks.is_some() {
                wanted.insert(Actor(id, Shape::Upperworks(class, 0)), xf);
            }
        }
    };
    let center = match wreckage(e, class, founder, share) {
        Wreckage::Whole(xf) => {
            lay(xf, wanted);
            xf
        }
        Wreckage::Broken {
            station,
            base,
            fore,
            aft,
        } => {
            // Everything aboard goes with the half it stands on.
            let cut = station_z(class, station);
            let mut whole = HashMap::new();
            lay(base, &mut whole);
            let undo = base.compute_affine().inverse();
            for (key, xf) in whole {
                if key.1 == Shape::Ship(class) {
                    continue;
                }
                let local = Transform::from_matrix((undo * xf.compute_affine()).into());
                let half = if local.translation.z < cut { fore } else { aft };
                wanted.insert(key, half.mul_transform(local));
            }
            wanted.insert(Actor(id, Shape::Half(class, station, true)), fore);
            wanted.insert(Actor(id, Shape::Half(class, station, false)), aft);
            draw_break(e, class, base, fore, aft, cut, elapsed, wanted);
            base
        }
    };
    if class.is_flagship() {
        for (i, offset) in [-22., 15., -7., 26., 0.].into_iter().enumerate() {
            let t = (age - i as f32 * 0.43) / 1.3;
            if (0.0..1.).contains(&t) {
                let point = center.transform_point(Vec3::new(0., p.deck, -offset));
                let size = 0.2 + 7. * (PI * t).sin();
                wanted.insert(
                    Actor(id, Shape::Blast(i as u8)),
                    Transform::from_translation(point + Vec3::Y * t * 5.)
                        .with_scale(Vec3::splat(size)),
                );
            }
        }
    }
    if age < 1.3 {
        for i in 0..4 {
            let a = i as f32 * 1.7 + e.body.heading;
            let mut shard = pose(&e.body, 2. + 10. * age - 9. * age * age);
            shard.translation += Vec3::new(a.cos(), 0., a.sin()) * age * 7.;
            shard.rotate_local_x(age * 4.);
            wanted.insert(Actor(id, Shape::Debris(i)), shard);
        }
    }
}

/// The blast that broke her, plating thrown wide, fire in each torn end and a column of
/// smoke over the break.
#[allow(clippy::too_many_arguments)]
fn draw_break(
    e: &Effect,
    class: EnemyClass,
    base: Transform,
    fore: Transform,
    aft: Transform,
    cut: f32,
    elapsed: f32,
    wanted: &mut HashMap<Actor, Transform>,
) {
    let p = class.profile();
    let id = e.body.id;
    let age = e.age;
    let s = p.gun_scale.max(0.5);
    let at = base.transform_point(Vec3::new(0., 0.5 * p.deck, cut));
    let flash = age / 0.5;
    if flash < 1. {
        let size = 0.3 + 3.2 * p.hull.radius * (PI * flash).sin();
        wanted.insert(
            Actor(id, Shape::Blast(10)),
            Transform::from_translation(at + Vec3::Y * flash * 2.).with_scale(Vec3::splat(size)),
        );
    }
    if age < 2. {
        for i in 0..6_u8 {
            let a = f32::from(i) * 1.05 + e.body.heading + 0.4;
            let up = 9. + 2. * f32::from(i % 3);
            let height = 0.5 * p.deck + up * age - 9.8 * 0.5 * age * age;
            if height < -1. {
                continue;
            }
            let mut shard = Transform::from_translation(
                at + Vec3::new(a.cos(), 0., a.sin()) * age * (6. + f32::from(i))
                    + Vec3::Y * (height - 0.5 * p.deck),
            );
            shard.rotate_local_x(age * (3. + f32::from(i)));
            shard.rotate_local_z(age * 2.);
            shard.scale = Vec3::splat(0.5 + 0.25 * s);
            wanted.insert(Actor(id, Shape::Debris(10 + i)), shard);
        }
    }
    // Each torn end burns until the sea puts it out.
    for (k, (half, toward)) in [(fore, -1.), (aft, 1.)].into_iter().enumerate() {
        let mouth = half.transform_point(Vec3::new(0., p.deck, cut + toward * 0.6));
        if mouth.y < 0. {
            continue;
        }
        let flicker = 0.85 + 0.2 * (elapsed * 9. + k as f32 * 2.1).sin();
        wanted.insert(
            Actor(id, Shape::GunFire(230 + k as u8)),
            Transform::from_translation(mouth)
                .with_scale(Vec3::splat(0.55 * p.hull.radius * flicker)),
        );
    }
    // Smoke boils up off the break and drifts downwind as the halves go.
    for puff in 0..4_u8 {
        let life = (elapsed * 0.45 + f32::from(puff) * 0.25 + (id % 5) as f32 * 0.17).fract();
        let mut cloud = Transform::from_translation(
            at + Vec3::new(life * life * 4., 0.5 * p.deck + 3. * s + 9. * s * life, 0.),
        );
        let swell = 0.3 + (PI * life).sin() * (0.8 + 1.6 * life);
        let fade = 1. - between(age / e.kind.lifetime(), 0.6, 1.);
        cloud.scale = Vec3::splat(s * swell * (0.4 + 0.6 * fade) * p.hull.radius / 2.);
        wanted.insert(Actor(id, Shape::Soot(230 + puff)), cloud);
    }
    // White water heaved up round her where she parted.
    if age < 1.6 {
        let t = age / 1.6;
        let mut ring = Transform::from_xyz(at.x, 0.06, at.z);
        let spread = p.hull.radius * (1.4 + 3.5 * t);
        ring.scale = Vec3::new(spread, 0.9 * (1. - t), spread);
        wanted.insert(Actor(id, Shape::FoamRing), ring);
        let lift = (PI * t.powf(0.6)).sin().max(0.);
        let mut spray = Transform::from_xyz(at.x, 0.05, at.z);
        spray.scale = Vec3::new(
            p.hull.radius * (0.8 + t),
            0.3 + 3. * lift * s,
            p.hull.radius * (0.8 + t),
        );
        wanted.insert(Actor(id, Shape::Splash), spray);
    }
}

/// The torn face of one half where she parted: a dark bulkhead of wreckage across her,
/// in the half's own frame.
pub fn torn_face(class: EnemyClass, station: u8, fore: bool) -> (Vec3, Vec3) {
    let p = class.profile();
    let inset = if fore { -0.15 } else { 0.15 };
    (
        Vec3::new(0., 0.45 * p.deck, station_z(class, station) + inset),
        Vec3::new(0.8 * p.hull.radius, 0.5 * p.deck, 0.3),
    )
}

/// Whether a ship's colours hoisted at `hoist` fly from the half `fore` of a break at
/// `station`.
pub fn flies_from(class: EnemyClass, station: u8, fore: bool, hoist: Vec3) -> bool {
    (hoist.z < station_z(class, station)) == fore
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_break_lands_at_the_nearest_station_inside_her_length() {
        assert_eq!(station(0.), 0);
        assert_eq!(station(0.5), 6);
        assert_eq!(station(1.), (BREAKS - 1) as u8);
        let class = EnemyClass::Destroyer;
        let h = class.profile().hull;
        assert!(station_z(class, 0) > -h.bow);
        assert!(station_z(class, (BREAKS - 1) as u8) < h.stern);
    }

    #[test]
    fn the_halves_of_a_mesh_share_out_every_triangle() {
        let mesh = Mesh::from(Cuboid::new(2., 1., 10.));
        let triangles = |m: &Mesh| m.indices().map_or(0, |i| i.len() / 3);
        let fore = part(&mesh, 0., 0.3, (1., 0.5), true);
        let aft = part(&mesh, 0., 0.3, (1., 0.5), false);
        assert_eq!(triangles(&fore) + triangles(&aft), triangles(&mesh));
        assert!(triangles(&fore) > 0 && triangles(&aft) > 0);
    }

    /// Triangles in a mesh, indexed or not.
    fn triangles(mesh: &Mesh) -> usize {
        mesh.indices().map_or(mesh.count_vertices(), |i| i.len()) / 3
    }

    #[test]
    fn every_class_parts_with_some_of_her_hull_and_deckwork_either_side_of_each_break() {
        let hull = crate::scene::hull_mesh();
        for class in EnemyClass::ALL {
            let p = class.profile();
            let stock = STOCK_BOW / p.hull.bow;
            let ragged = RAGGED * length(class);
            let deck = crate::fleet_models::deckwork(class);
            for station in 0..BREAKS as u8 {
                let cut = station_z(class, station);
                let halves = [true, false].map(|fore| {
                    let size = (STOCK_BEAM, STOCK_DECK);
                    (
                        part(&hull, cut * stock, ragged * stock, size, fore),
                        part(&deck, cut, ragged, (p.hull.radius, p.deck), fore),
                    )
                });
                // Her hull runs the length of her. Her deckwork may stand clear of a
                // break near either end, but none of it goes missing.
                for (mesh, halves, whole) in [
                    (&hull, [&halves[0].0, &halves[1].0], true),
                    (&deck, [&halves[0].1, &halves[1].1], false),
                ] {
                    let [fore, aft] = halves.map(triangles);
                    assert!(
                        !whole || (fore > 0 && aft > 0),
                        "{class:?} at break {station}: {fore} fore, {aft} aft"
                    );
                    assert_eq!(fore + aft, triangles(mesh));
                }
            }
        }
    }
}
