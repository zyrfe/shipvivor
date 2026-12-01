use super::{Stage, TICK, wav};
use glam::Vec3;
use shipvivor_acoustics::{Cue, Harm, Hit, SAMPLE_RATE, Sound};
use std::{fs, io, path::Path};

/// Each serial selects the same whistle noise and impact take in the sequence
/// and in the individual previews. The listener is on the bridge.
const DROPS: [(u64, &str, Sound, Vec3); 4] = [
    (1, "deck-thunk", Sound::DeckThunk, Vec3::new(0., 1.6, -14.)),
    (
        2,
        "mount-crunch",
        Sound::MountCrunch,
        Vec3::new(0., 1.6, -8.5),
    ),
    (
        3,
        "upperworks-crash",
        Sound::UpperworksCrash,
        Vec3::new(0., 1.6, -3.),
    ),
    (4, "splash", Sound::Splash, Vec3::new(11., 0., -5.)),
];

fn fall(stage: &mut Stage, serial: u64, at: Vec3) {
    let velocity = Vec3::new(38., 0., 0.);
    let acceleration = -14. * Vec3::Y;
    let fall = (2. * (260. - 1.5) / -acceleration.y).sqrt();
    let release = at.with_y(260.) - velocity * fall;
    let mut t = 0.;
    while t < fall {
        stage.cues.send(Cue::DiveBomb {
            serial,
            position: release + velocity * t + 0.5 * acceleration * t * t,
            velocity: velocity + acceleration * t,
            remaining: fall - t,
        });
        let start = stage.frames.len();
        stage
            .frames
            .resize(start + (SAMPLE_RATE as f32 * TICK) as usize, [0.; 2]);
        stage.mixer.render(&mut stage.frames[start..]);
        t += TICK;
    }
}

pub(super) fn sequence(stage: &mut Stage) {
    for (serial, name, sound, at) in DROPS {
        stage.play("before release", 0.4, false, &[]);
        fall(stage, serial, at);
        if sound != Sound::Splash {
            // The hull also carries the shock to the bridge.
            stage.cues.send(Cue::Hit {
                position: at,
                serial: serial - 1,
                hit: Hit {
                    calibre: None,
                    plate: 0.,
                    turned: false,
                    dealt: 12.,
                    harm: Harm::None,
                },
            });
        }
        stage.cues.send(Cue::Emit {
            serial,
            sound,
            position: at,
        });
        stage.play(name, 1.6, false, &[]);
    }
}

pub(super) fn write_samples(dir: &Path) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let write = |name: &str, stage: Stage| -> io::Result<()> {
        let path = dir.join(format!("{name}.wav"));
        fs::write(&path, wav(&stage.frames))?;
        println!("wrote {}", path.display());
        Ok(())
    };

    let mut mix = Stage::new();
    sequence(&mut mix);
    write("sequence", mix)?;

    let mut whistle = Stage::new();
    let (serial, _, _, at) = DROPS[0];
    fall(&mut whistle, serial, at);
    whistle.play("whistle tail", 1.6, false, &[]);
    write("whistle", whistle)?;

    for (serial, name, sound, position) in DROPS {
        let mut solo = Stage::new();
        solo.cues.send(Cue::Emit {
            serial,
            sound,
            position,
        });
        solo.play(name, 3., false, &[]);
        write(name, solo)?;
    }
    Ok(())
}
