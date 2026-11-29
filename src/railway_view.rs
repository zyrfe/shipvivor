use super::{Actor, Shape, harbour_models::RailModel};
use bevy::prelude::*;
use shipvivor_encounter::{FREIGHT_CARS, Port};
use std::collections::HashMap;

pub(super) fn draw(wanted: &mut HashMap<Actor, Transform>, port: &Port, now: f32) {
    let Some(line) = &port.railway else {
        return;
    };
    let id = port.body.id;
    let (rock, radius, rise) = line.tunnel_rock();
    wanted.insert(
        Actor(id, Shape::IndustrialRock(u8::MAX)),
        Transform::from_translation(rock.extend(0.).xzy())
            .with_scale(super::foreshore::industrial_rock_scale(radius, rise)),
    );
    for (i, s) in line.sections.iter().enumerate() {
        let dir = (s.end - s.start) / s.length;
        let heading = -shipvivor_compass::heading(dir);
        let middle = s.start.midpoint(s.end);
        let base = Transform::from_translation(middle.extend(s.level() - 0.011 * s.length).xzy())
            .with_rotation(Quat::from_rotation_y(heading) * Quat::from_rotation_x(-0.022));
        let bed = if s.bed == shipvivor_encounter::RailBed::Depot && !port.factories()[0].live() {
            shipvivor_encounter::RailBed::Siding
        } else {
            s.bed
        };
        let part = RailModel::Road(bed);
        if let Some(b) = s.bridge {
            // Both ends tear off their seats and pitch into the gap.
            let age = line.bridges[b].fallen.unwrap_or(0.);
            if age > 2.8 {
                continue;
            }
            for half in 0..2 {
                let sign = if half == 0 { -1. } else { 1. };
                let z = s.length * 0.25 * sign;
                let mut piece = base.mul_transform(Transform::from_xyz(0., -3.9 * age * age, z));
                if half == 0 {
                    piece.rotate_local_y(std::f32::consts::PI);
                }
                piece.rotate_local_x(-age * 0.65);
                piece.rotate_local_z(age * 0.16 * sign);
                piece.scale.z = s.length / 40.;
                wanted.insert(Actor(id, Shape::Rail(part, (i * 2 + half) as u8)), piece);
            }
        } else {
            let mut base = base;
            if matches!(
                s.bed,
                shipvivor_encounter::RailBed::Ledge | shipvivor_encounter::RailBed::Tunnel
            ) && s.cliff_side < 0.
            {
                base.rotate_local_y(std::f32::consts::PI);
            }
            wanted.insert(
                Actor(id, Shape::Rail(part, (i * 2) as u8)),
                base.with_scale(Vec3::new(1., 1., s.length / 20.)),
            );
        }
    }
    for i in 0..FREIGHT_CARS {
        let Some(car) = line.car(i) else {
            continue;
        };
        let frame = Transform::from_translation(car.at).with_rotation(
            Quat::from_rotation_y(-car.heading)
                * Quat::from_rotation_x(car.pitch)
                * Quat::from_rotation_z(car.roll),
        );
        let model = if i == 0 {
            RailModel::Engine(car.wrecked)
        } else {
            RailModel::Wagon(car.wrecked)
        };
        wanted.insert(Actor(id, Shape::Rail(model, i as u8)), frame);
        if i == 0 && line.engine_in_open() && car.at.y > 0. && (line.moving() || car.wrecked) {
            for j in 0..3 {
                let t = (now * 0.75 + j as f32 / 3.).fract();
                let puff = frame.transform_point(Vec3::new(t * 1.3, 4.1 + t * 5., -2.35 + t * 5.));
                wanted.insert(
                    Actor(id, Shape::Soot(124 + j)),
                    Transform::from_translation(puff)
                        .with_scale(Vec3::splat(0.38 + 1.25 * (t * std::f32::consts::PI).sin())),
                );
            }
        }
        if i == 0 && line.braking && line.moving() {
            let at = frame.transform_point(Vec3::new(1.28, 0.45, 1.8));
            wanted.insert(
                Actor(id, Shape::GunFire(127)),
                Transform::from_translation(at)
                    .with_scale(Vec3::splat(0.2 + 0.2 * (now * 43.).sin().abs())),
            );
        }
    }
}
