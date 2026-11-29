//! The run stays in the yard until the last line is aboard and the ship has cleared the basin.
use super::{
    BERTH, BOLLARD_PITCH, Basin, Campaign, FIRST_BOLLARD, Hull, LAST_BOLLARD, Screen, bollard,
};
use bevy::prelude::*;

const GLIDE_IN: f32 = 2.4;
const MAKE_FAST: f32 = 1.05;
const CAST_OFF: f32 = 0.95;
const GLIDE_OUT: f32 = 2.15;
const LENGTHS: usize = 8;

#[derive(Resource, Default, Debug, PartialEq)]
pub enum Berthing {
    #[default]
    Away,
    Arriving(f32),
    Alongside,
    Departing(f32),
}

impl Berthing {
    pub fn alongside(&self) -> bool {
        *self == Self::Alongside
    }

    pub fn cast_off(&mut self) {
        if self.alongside() {
            *self = Self::Departing(0.);
        }
    }

    /// Return true once, when the bow and stern have passed out of view.
    pub fn advance(&mut self, seconds: f32) -> bool {
        if *self == Self::Away {
            *self = Self::Arriving(0.);
        }
        match self {
            Self::Arriving(t) => {
                *t += seconds;
                if *t >= GLIDE_IN + MAKE_FAST {
                    *self = Self::Alongside;
                }
            }
            Self::Departing(t) => {
                *t += seconds;
                if *t >= CAST_OFF + GLIDE_OUT {
                    *self = Self::Away;
                    return true;
                }
            }
            _ => {}
        }
        false
    }

    pub fn ship_pose(&self, length: f32) -> Transform {
        // Both ends of the basin are open. She enters bow first, loses way at the berth,
        // and gathers way again through the opposite end.
        let (travel, heel) = match *self {
            Self::Arriving(t) => {
                let remaining = (1. - t / GLIDE_IN).clamp(0., 1.);
                (remaining * remaining, 0.022 * remaining * (3.6 * t).sin())
            }
            Self::Departing(t) => {
                let progress = ((t - CAST_OFF) / GLIDE_OUT).clamp(0., 1.);
                (-progress * progress, -0.018 * progress * (3. * t).sin())
            }
            _ => (0., 0.),
        };
        Transform::from_translation(BERTH + Vec3::Z * travel * (length * 1.4 + 26.))
            .with_rotation(Quat::from_rotation_z(heel))
    }

    /// The four lines go over in succession. On release their free ends come back aboard.
    fn line_out(&self, line: usize) -> f32 {
        let beat = line as f32 * 0.09;
        let out = match *self {
            Self::Away => 0.,
            Self::Arriving(t) => (t - GLIDE_IN - beat) / (MAKE_FAST - 0.27),
            Self::Alongside => 1.,
            Self::Departing(t) => 1. - (t - beat) / (CAST_OFF - 0.27),
        }
        .clamp(0., 1.);
        out * out * (3. - 2. * out)
    }
}

#[derive(Component)]
pub(crate) struct YardControls;

#[derive(Component)]
pub(crate) struct Hawser {
    line: usize,
    span: usize,
}

pub(super) fn rig(
    cmd: &mut Commands,
    basin: Entity,
    cylinder: &Handle<Mesh>,
    rope: Handle<StandardMaterial>,
) {
    for line in 0..4 {
        for span in 0..LENGTHS {
            cmd.spawn((
                Hawser { line, span },
                Mesh3d(cylinder.clone()),
                MeshMaterial3d(rope.clone()),
                Transform::default(),
                Visibility::Hidden,
                ChildOf(basin),
            ));
        }
    }
}

pub(crate) fn tend(
    berth: Res<Berthing>,
    run: Res<Campaign>,
    mut lines: Query<(&Hawser, &mut Transform, &mut Visibility), Without<YardControls>>,
    mut controls: Query<&mut Visibility, (With<YardControls>, Without<Basin>)>,
    mut drawn: Local<Option<u32>>,
) {
    if !matches!(run.screen(), Screen::Drydock(_)) {
        return;
    }
    for mut visibility in &mut controls {
        visibility.set_if_neq(if berth.alongside() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    if berth.alongside() && !berth.is_changed() && *drawn == Some(run.dock_revision) {
        return;
    }
    *drawn = Some(run.dock_revision);
    let hull = Hull::breakwater(run.ship.design());
    // Fairleads just inboard of the outboard deck edge, on the forecastle and quarterdeck.
    let fore = -hull.bow + 6.;
    let aft = hull.stern - 4.;
    let mut anchors = [(Vec3::ZERO, Vec3::ZERO); 4];
    let look = crate::scene::Look::of_run(&run);
    for (i, (deck, quay)) in anchors.iter_mut().enumerate() {
        let side = if i < 2 { -1. } else { 1. };
        let bow = i % 2 == 0;
        let z = if bow { fore } else { aft };
        let x = side * hull.radius * if bow { 0.57 } else { 0.72 };
        *deck = Vec3::new(x, look.floor(x, z) + 0.13, z);
        *quay = line_bollard(side, z, bow);
    }
    for (rope, mut pose, mut visibility) in &mut lines {
        let out = berth.line_out(rope.line);
        if out <= 0.001 {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        }
        let (deck, quay) = anchors[rope.line];
        let end = deck.lerp(quay, out) + Vec3::Y * (5.2 * out * (1. - out));
        let point = |i: usize| {
            let u = i as f32 / LENGTHS as f32;
            deck.lerp(end, u) - Vec3::Y * (4. * u * (1. - u) * out * (0.55 + 0.75 * (1. - out)))
        };
        let a = point(rope.span);
        let b = point(rope.span + 1);
        let delta = b - a;
        pose.set_if_neq(
            Transform::from_translation((a + b) * 0.5)
                .with_rotation(Quat::from_rotation_arc(Vec3::Y, delta.normalize()))
                .with_scale(Vec3::new(0.15, delta.length() + 0.014, 0.15)),
        );
        visibility.set_if_neq(Visibility::Inherited);
    }
}

fn line_bollard(side: f32, fairlead_z: f32, bow: bool) -> Vec3 {
    let abreast = (fairlead_z / BOLLARD_PITCH as f32).round() as i32;
    let station = abreast + if bow { -1 } else { 1 };
    bollard(side, station.clamp(FIRST_BOLLARD, LAST_BOLLARD))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{apply_action, scene::Ship, sound::Soundboard, ui::Action};
    use shipvivor_acoustics::Sound;
    use shipvivor_campaign::{Card, DockJob, Stage};
    use std::time::Duration;

    #[test]
    fn the_longest_stern_has_an_after_bollard_on_both_quays() {
        let stern = Hull::CRUISER.stern + shipvivor_campaign::MAX_LENGTH
            - shipvivor_shipyard::Design::BREAKWATER_LENGTH;
        for side in [-1., 1.] {
            let after = line_bollard(side, stern - 4., false);
            let forward = line_bollard(side, -Hull::CRUISER.bow + 6., true);
            assert!(after.z > stern);
            assert!(forward.z < -Hull::CRUISER.bow + 6.);
            assert!((FIRST_BOLLARD..=LAST_BOLLARD).any(|post| bollard(side, post) == after));
            assert!((FIRST_BOLLARD..=LAST_BOLLARD).any(|post| bollard(side, post) == forward));
        }
    }

    #[test]
    fn the_ship_stops_before_lines_go_out_and_leaves_only_after_they_come_in() {
        let mut app = crate::tests::headless_game();
        let w = app.world_mut();
        let mut mixer = w.resource::<Soundboard>().claim().unwrap();
        let tick = |w: &mut World, dt| {
            w.resource_mut::<Time<Virtual>>()
                .advance_by(Duration::from_secs_f32(dt));
            w.run_schedule(Update);
        };
        let z = |w: &mut World| {
            w.query_filtered::<&Transform, With<Ship>>()
                .single(w)
                .unwrap()
                .translation
                .z
        };
        let lines = |w: &mut World| {
            w.query_filtered::<&Visibility, With<Hawser>>()
                .iter(w)
                .filter(|v| **v == Visibility::Inherited)
                .count()
        };
        let act = |w: &mut World, action| {
            w.run_system_cached_with(apply_action, Some(action))
                .unwrap();
        };
        w.insert_resource(Campaign::default().exercise(Stage::IronNarrows, 351));
        tick(w, 0.5);
        let arriving = z(w);
        assert!(arriving > 0.);
        assert_eq!(lines(w), 0);
        tick(w, 1.);
        assert!(z(w) < arriving && z(w) > 0.);
        tick(w, 1.);
        assert_eq!(z(w), 0.);
        assert!(lines(w) > 0 && lines(w) < LENGTHS * 4);
        tick(w, MAKE_FAST);
        assert!(w.resource::<Berthing>().alongside());
        assert_eq!(lines(w), LENGTHS * 4);

        act(w, Action::Order(usize::MAX));
        let mut frames = [[0.; 2]; 512];
        mixer.render(&mut frames);
        assert_eq!(mixer.making(Sound::YardFitting).0, 0);
        act(w, Action::Draft(DockJob::Fitting(Card::Loader)));
        mixer.render(&mut frames);
        assert_eq!(mixer.making(Sound::YardFitting).0, 1);
        act(w, Action::Draft(DockJob::Fitting(Card::Armor)));
        mixer.render(&mut frames);
        assert_eq!(mixer.making(Sound::YardPlate).0, 1);
        act(w, Action::Sail);
        mixer.render(&mut frames);
        assert_eq!(mixer.making(Sound::YardRivets).0, 1);
        assert!(w.resource::<Berthing>().alongside());

        act(w, Action::Sail);
        tick(w, 0.82);
        assert_eq!(z(w), 0.);
        assert!(lines(w) > 0 && lines(w) < LENGTHS * 4);
        act(w, Action::Sail);
        act(w, Action::Draft(DockJob::Fitting(Card::Loader)));
        assert!(w.resource::<Campaign>().plan().is_none());
        tick(w, 0.55);
        assert!(z(w) < 0.);
        assert_eq!(lines(w), 0);
        assert!(matches!(
            w.resource::<Campaign>().screen(),
            Screen::Drydock(_)
        ));
        tick(w, GLIDE_OUT);
        assert_eq!(w.resource::<Campaign>().screen(), Screen::Sailing);
    }
}
