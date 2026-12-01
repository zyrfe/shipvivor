//! What the bridge hears. Each new effect in the battle becomes a cue for the mixer,
//! which plays on the audio thread and makes the listener wait for distant sound.
//! Shells are followed through the air, and the land and ice nearest the ship are
//! charted so they can echo.
//! A round striking her is heard as her plating took it: a tap off plate far too thick
//! for it, a clank off plate that only just held, or a punch through and a burst inside
//! her as bad as the damage, and a section giving way when one is lost.
//! A base that has word of the ship, or is being hit, sounds its siren, and a boss
//! sounds her horn as she puts to sea: the bigger she is, the deeper it is.
//! The engines are heard as they are: damaged ones stumble and bang, and those knocked
//! out are silent. An engine is heard to take the blow that damages it and to die when
//! it is knocked out, and the repair party is heard at work where it has been sent. Around it all the places make their own sounds, which are surf,
//! seabirds, ice and the work of a yard. Each base's spotter is heard overhead.
use crate::{
    alert::BaseAlerts,
    camera::ShipView,
    state::{Campaign, Embarked, Encounter, PlayerHelm, Screen},
};
use bevy::{
    audio::{AddAudioSource, ChannelCount, SampleRate, Source},
    prelude::*,
    reflect::TypePath,
};
use shipvivor_acoustics::{
    AIRCRAFT, Air, Alert, Ambience, Bank, Cue, Cues, Feed, Harm, Haunt, Hit, Mixer, Place, Rotor,
    SAMPLE_RATE, Sound, console,
};
use shipvivor_compass::direction;
use shipvivor_encounter::{
    Battery, EffectKind, EnemyClass, Events, Hull, ISLAND_RADIUS, Impact, LandmarkKind, YardState,
};
use shipvivor_navigation::Helm;
use shipvivor_shipyard::{Component, Loss, State, Struck, Task};
use std::{sync::Mutex, time::Duration};

/// Height of the listener above the water, on the bridge.
const BRIDGE: f32 = 7.5;
/// Height of the part of an island that throws sound back.
const BLUFF: f32 = 5.;
/// Surfaces the mixer has room to echo from, and the smallest ice worth one of them.
const SHORES: usize = 8;
const FLOE: f32 = 10.;
/// Land that runs together is one shore. A point of it this far inside another piece
/// is buried, and no two answers are taken from shore closer together than `APART`.
const LAP: f32 = 1.;
const APART: f32 = 120.;
/// A mainland's surf and birds are heard from the stretches of its shore within this
/// many metres, each of them about what one small island would give.
const SURF: f32 = 420.;
/// Height of a base's siren, on a mast over its yard.
const MAST: f32 = 14.;
/// Height above the water of a boss's horn, on her foremast.
const HORN: f32 = 16.;
/// The mixer's voices for base sirens, and for floatplanes. The fourth aircraft voice
/// belongs to a shore-based attacker, and the rest to the harriers aloft. A sector may
/// hold more bases than that, so the voices go to the nearest roused bases, and if
/// more harriers are aloft than there are voices, to the nearest of them.
const SIRENS: usize = 3;
const SPOTTERS: usize = 3;
const HARRIERS: usize = {
    let (aloft, voices) = (shipvivor_encounter::MOST_ALOFT, AIRCRAFT - SPOTTERS - 1);
    if aloft < voices { aloft } else { voices }
};

/// Height above the water from which a yard's work is heard.
const SLIP: f32 = 6.;

/// Seconds before an enemy torpedo would reach her that the alarm bell is rung for it,
/// and the metres beyond her ends within which a track counts as closing on her.
const TORPEDO_WARNING: f32 = 5.5;
const TORPEDO_MARGIN: f32 = 4.;

/// An aeroplane that has moved further than this in one tick has been put somewhere
/// new, and has no speed to be reckoned from the move.
const LEAP: f32 = 5.;

/// Height above the water at which the repair party works, how far either side of the
/// centreline, and the seconds after the party is sent before it is first heard.
const DECK: f32 = 2.2;
const ABEAM: f32 = 1.6;
const SENT: f32 = 0.5;
/// Metres within which the burst a round made on her is the round her plating took.
const STRUCK_NEAR: f32 = 2.5;
/// The repair party's work: each tool, how often it is taken up against the others, and
/// the shortest and longest seconds from taking it up to the next.
const TOOLS: [(Sound, f32, (f32, f32)); 3] = [
    (Sound::Hammer, 0.45, (1.8, 3.2)),
    (Sound::Ratchet, 0.3, (2., 3.4)),
    (Sound::Torch, 0.25, (3.2, 4.4)),
];

/// Blasts of the klaxon when the ship first comes close to sinking, the seconds from
/// one to the next, and the seconds before they are sounded again while she stays so.
const KLAXON: (usize, f32, f32) = (3, 2.2, 20.);

/// The klaxon's button: whether the ship was in peril at the last tick, the blasts
/// still to sound, when the next is due and when the whole call is due again.
#[derive(Default)]
struct Klaxon {
    peril: bool,
    left: usize,
    next: f32,
    again: f32,
}

/// Seconds with nothing more destroyed after which a chain of kills is over and its call
/// is played: soon after one kill, and longer the longer the chain has run, up to the
/// most, so a hard fight can keep a chain going. A base's fanfare holds the next call off
/// until it has played out.
const CHAIN_GAP: (f32, f32, f32) = (3., 0.3, 7.);
const FANFARE_HOLD: f32 = 4.5;
/// Kills in a chain at which the call grows: a flourish, a rally and a triumph. Fewer
/// than the first is the bridge call alone.
const CHAIN_CALLS: [(u32, Sound); 3] = [
    (15, Sound::Triumph),
    (6, Sound::Rally),
    (2, Sound::Flourish),
];

/// What the enemy has lost one after another, for the call played when the run of it
/// is over: ships, turrets, harbour guns, yard buildings, airfield works and vehicles,
/// but not aircraft. One call for a whole chain keeps a hard fight from being one
/// trumpet over another.
#[derive(Resource, Default)]
pub struct Chain {
    /// Destroyed since the report last looked, and in the chain so far.
    fresh: u32,
    count: u32,
    /// When the last of the chain was destroyed, and the voyage's seconds before which
    /// no call is played.
    last: f32,
    held: f32,
}
impl Chain {
    /// Count what the battle's last tick destroyed of the enemy's.
    pub fn tally(&mut self, ev: &Events, battle: &Encounter) {
        let works = (battle.effects().iter())
            .filter(|fx| fx.age == 0.)
            .filter(|fx| {
                matches!(
                    fx.kind,
                    EffectKind::Wreck(_)
                        | EffectKind::MountLost(_)
                        | EffectKind::Demolition { .. }
                        | EffectKind::Felled(_)
                        | EffectKind::FuelBlast { depot: true }
                )
            })
            .count() as u32;
        // A truck's blast looks like a parked aircraft's, so trucks are counted from
        // the battle's own tally, as are harbour guns, which fall with no effect.
        self.fresh += works + u32::from(ev.guns_silenced) + u32::from(ev.vehicles);
    }

    /// Seconds of quiet that end a chain this long.
    fn gap(count: u32) -> f32 {
        (CHAIN_GAP.0 + CHAIN_GAP.1 * count.saturating_sub(1) as f32).min(CHAIN_GAP.2)
    }

    /// The call for a chain this long.
    pub fn call(count: u32) -> Sound {
        (CHAIN_CALLS.iter())
            .find(|(least, _)| count >= *least)
            .map_or(Sound::Trumpet, |&(_, call)| call)
    }
}

/// Metres beyond her own length within which a round landing or striking puts a
/// merchant under fire, the seconds she then waits before she sounds her horn again,
/// least and most, and the seconds between one merchant's horn and the next's.
const ALARM_REACH: f32 = 35.;
const ALARM_AGAIN: (f32, f32) = (12., 18.);
const ALARM_APART: f32 = 1.5;
/// Height above the water of a merchant's horn, as a share of her length.
const ALARM_HEIGHT: f32 = 0.3;

/// Seconds left on the leg's clock when the bridge clock starts to be heard.
const LAST_MINUTE: f32 = 60.;
/// Seconds the ticking takes to swell in, and to fade out once a base puts time back.
const TICK_FADE: f32 = 1.5;
/// How loud a tick is at the minute, against its full strength in the last seconds.
const FIRST_TICK: f32 = 0.45;
/// Seconds of the clock a base's time holds the ticking off for, so even time won in
/// the last seconds, which leaves the clock inside its last minute, is a relief.
const TICK_GRACE: f32 = 15.;
/// The ticking's strength below which a fading beat is no longer struck: about three
/// dying beats once a base puts time back.
const TICK_FLOOR: f32 = 0.1;

/// The bridge clock counting out a leg's last minute: soft at the minute and firmer as
/// it runs down. Time put back on the clock lets the ticking die away, not stop dead.
#[derive(Default)]
struct Countdown {
    /// The whole seconds the clock read at the last look.
    shown: Option<i32>,
    /// How strongly it is ticking, from 0 to 1.
    level: f32,
    /// Seconds on the leg's clock at the last look, to hear time put on it.
    clock: f32,
    /// Seconds left that the clock must come down to before it ticks again, once a base
    /// has put time on it.
    hush: Option<f32>,
}

/// What `report` keeps from one tick to the next about the ship's surroundings: the
/// maker of their sounds, the engine order last rung, when the battle was last seen,
/// and where each aircraft was.
#[derive(Default)]
pub struct Surroundings {
    fleet: crate::alert::FleetWatch,
    ambience: Ambience,
    order: Option<f32>,
    klaxon: Klaxon,
    countdown: Countdown,
    seen: f32,
    aircraft: [Option<Vec3>; SPOTTERS + 1 + HARRIERS],
    /// Which base each siren voice and each floatplane voice is following, and which
    /// harrier each harrier voice.
    sirens: [Option<usize>; SIRENS],
    spotters: [Option<usize>; SPOTTERS],
    harriers: [Option<u64>; HARRIERS],
    /// Where each siren voice last sounded from.
    siren_at: [Vec3; SIRENS],
    /// Enemy torpedoes already heard leaving the tube, and those the alarm bell has
    /// already been rung for.
    torpedoes: Vec<u64>,
    alarmed: Vec<u64>,
    /// The boss whose horn has sounded this voyage.
    boss: Option<u64>,
    /// Each merchant that has sounded her horn under fire, and when she may again, and
    /// when any merchant may next sound hers.
    hooted: Vec<(u64, f32)>,
    next_hoot: f32,
    train_beat: Option<u32>,
    train_braking: bool,
    /// The state each engine was last heard in.
    engines: Vec<State>,
    /// When the repair party next takes up a tool, and how many it has taken up.
    mending: f32,
    tools: u64,
    /// The voyage's seconds before which no other close-in weapon system's burst is
    /// voiced: her mounts open together, and one BRRRT for them all keeps the mixer's
    /// voices for everything else.
    gatling_quiet: f32,
}

/// Seconds after one close-in weapon system's burst is voiced before another may be.
const GATLING_SPACING: f32 = 0.3;

/// A share from 0 to 1 that is the same for the same `seed`.
fn chance(seed: u64) -> f32 {
    (seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 40) as f32 / (1 << 24) as f32
}

/// Keep each voice on the base or aircraft it follows while that is still among those
/// `wanted`, and give each free voice to the next one wanted without a voice.
fn allot<T: Copy + PartialEq, const N: usize>(voices: &mut [Option<T>; N], wanted: &[T]) {
    for voice in voices.iter_mut() {
        if voice.is_some_and(|base| !wanted.contains(&base)) {
            *voice = None;
        }
    }
    for &base in wanted {
        if voices.contains(&Some(base)) {
            continue;
        }
        if let Some(free) = voices.iter_mut().find(|voice| voice.is_none()) {
            *free = Some(base);
        }
    }
}

/// The roused bases nearest `at` that `keep` lets through, nearest first, at most `n`.
fn nearest_bases(
    battle: &Encounter,
    at: Vec2,
    n: usize,
    keep: impl Fn(usize) -> bool,
) -> Vec<usize> {
    let mut bases: Vec<(usize, f32)> = (battle.ports().iter().enumerate())
        .filter(|&(i, port)| port.roused() && keep(i))
        .map(|(i, port)| (i, crate::mission_hud::anchor(port).distance_squared(at)))
        .collect();
    bases.sort_by(|a, b| a.1.total_cmp(&b.1));
    bases.into_iter().take(n).map(|(i, _)| i).collect()
}

/// A piece of land or ice as sound meets it: a disc at the waterline, and the height
/// of the part of it that throws sound back.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Disc {
    pub at: Vec2,
    pub radius: f32,
    pub height: f32,
}

/// The shore that a ship at `from` has before her. Each disc is given with the point
/// of it nearest her, wherever that point is the water's edge and not buried in a
/// neighbour. Land runs together, a mainland most of all, and what answers a gun or
/// carries surf is the edge of the whole.
pub fn open_shore(from: Vec2, discs: &[Disc]) -> Vec<(Disc, Vec2)> {
    let faces = discs.iter().filter_map(|disc| {
        let face = disc.at + (from - disc.at).normalize_or_zero() * disc.radius;
        let buries = |other: &Disc| other != disc && face.distance(other.at) < other.radius - LAP;
        (!discs.iter().any(buries)).then_some((*disc, face))
    });
    faces.collect()
}

/// The best of these stretches of shore, by `worth`, taking none within `apart` metres
/// of one already taken and no more than `most`.
pub fn spaced(
    mut shore: Vec<(Disc, Vec2)>,
    worth: impl Fn(&(Disc, Vec2)) -> f32,
    apart: f32,
    most: usize,
) -> Vec<(Disc, Vec2)> {
    shore.sort_by(|a, b| worth(b).total_cmp(&worth(a)));
    let mut kept: Vec<(Disc, Vec2)> = Vec::with_capacity(most);
    for stretch in shore {
        if kept.len() < most
            && kept
                .iter()
                .all(|taken| taken.1.distance(stretch.1) >= apart)
        {
            kept.push(stretch);
        }
    }
    kept
}

/// The game's line to the mixer. The mixer waits here until an output claims it.
#[derive(Resource)]
pub struct Soundboard {
    cues: Cues,
    mixer: Mutex<Option<Mixer>>,
    flowing: bool,
    steaming: bool,
}
impl Default for Soundboard {
    fn default() -> Self {
        let (cues, mixer) = console(Bank::standard(), Air::SCALED);
        Self {
            cues,
            mixer: Mutex::new(Some(mixer)),
            flowing: true,
            steaming: true,
        }
    }
}
impl Soundboard {
    /// Hand the mixer to whatever will play it. There is only one to take.
    pub fn claim(&self) -> Option<Mixer> {
        self.mixer.lock().ok()?.take()
    }
}

/// Send the ears, the ship's way and the state of her engines, every effect born this
/// tick, every shell in the air, the state of each base's alarm and whatever the
/// places round about have done. Runs straight after the battle steps.
#[allow(clippy::too_many_arguments)]
pub fn report(
    battle: Res<Encounter>,
    mut run: ResMut<Campaign>,
    helm: Res<PlayerHelm>,
    view: Res<ShipView>,
    board: Res<Soundboard>,
    clock: Res<Time<Fixed>>,
    mut aloft: Local<Vec<(u64, Vec3)>>,
    alerts: Res<BaseAlerts>,
    mut around: Local<Surroundings>,
    mut chain: ResMut<Chain>,
) {
    // What each blow into her side did, read from her log as it is heard.
    let mut struck = run.ship.take_struck();
    // The listener stands on the bridge and faces wherever the sight is turned.
    let ahead = direction(view.bearing);
    board.cues.send(Cue::Ears {
        position: Vec3::new(helm.position.x, BRIDGE, helm.position.y),
        right: Vec3::new(-ahead.y, 0., ahead.x),
    });
    // The engines answer the telegraph. The wash answers the speed actually made.
    board.cues.send(Cue::Way {
        speed: helm.speed,
        throttle: helm.ordered_speed() / Helm::FULL_AHEAD,
    });
    // A damaged engine runs rough and one knocked out does not run at all.
    let engines = || run.ship.fitted(Component::Engine);
    let share = |state| {
        engines().filter(|(_, is)| *is == state).count() as f32 / engines().count().max(1) as f32
    };
    board.cues.send(Cue::Engines {
        damaged: share(State::Damaged),
        stopped: share(State::Out),
    });
    // The engine room answers a new order on the telegraph's bell. The order the
    // voyage begins with was rung before anyone was listening.
    let bridge = Vec3::new(helm.position.x, BRIDGE, helm.position.y);
    let (ordered, voyage) = (helm.ordered_speed(), battle.at_sea());
    if voyage < around.seen {
        // Blows from a voyage nobody was listening to the end of are not heard now.
        struck.clear();
        around.order = None;
        around.klaxon = Klaxon::default();
        around.fleet = Default::default();
        around.countdown = Countdown::default();
        around.torpedoes.clear();
        around.alarmed.clear();
        around.boss = None;
        around.hooted.clear();
        around.next_hoot = 0.;
        around.train_beat = None;
        around.train_braking = false;
        *chain = Chain::default();
        around.engines.clear();
        around.mending = 0.;
    }
    let threats = battle.threatening_ships(helm.position, crate::alert::FleetWatch::GROUP_SIZE);
    if around.fleet.warn(voyage, threats) {
        board.emit(Sound::FleetWarning, bridge, u64::from(voyage.to_bits()));
    }
    if around.order.is_some_and(|last| last != ordered) {
        board.cues.send(Cue::Emit {
            sound: Sound::Telegraph,
            position: bridge,
            serial: voyage.to_bits().into(),
        });
    }
    if let Some((_, line)) = battle.freight_yard() {
        let beat = line.exhaust_beat();
        let braking = line.braking && line.moving();
        if let Some(engine) = line.car(0) {
            let serial = u64::from(voyage.to_bits());
            if beat.is_some() && beat != around.train_beat {
                board.emit(Sound::SteamChuff, engine.at + Vec3::Y * 3., serial);
            }
            if braking && !around.train_braking {
                board.emit(Sound::TrainBrake, engine.at, serial);
            }
        }
        (around.train_beat, around.train_braking) = (beat, braking);
        for section in line
            .sections
            .iter()
            .filter(|s| s.bridge.is_some_and(|i| line.bridges[i].fallen == Some(0.)))
        {
            let at = section
                .start
                .midpoint(section.end)
                .extend(section.level())
                .xzy();
            let crash = if section.bed == shipvivor_encounter::RailBed::Iron {
                Sound::Ruin
            } else {
                Sound::BrickFall
            };
            board.emit(crash, at, voyage.to_bits().into());
        }
    }
    // Each working stroke rings out from the Bell Works. Emitting from the forge
    // lets distance and the time sound takes to cross the bay place it in the scene.
    use shipvivor_encounter::IndustrialYard;
    let stroke =
        |t: f32| (t / IndustrialYard::HAMMER_PERIOD - IndustrialYard::HAMMER_STRIKE).floor();
    if stroke(voyage) > stroke(around.seen) {
        for port in battle.ports().iter().filter(|port| {
            port.industrial_yard() == Some(IndustrialYard::BellWorks)
                && port.industrial_collapse().is_none()
        }) {
            board.cues.send(Cue::Emit {
                sound: Sound::Clank,
                position: port.industrial_center().extend(6.).xzy(),
                serial: voyage.to_bits().into(),
            });
        }
    }
    (around.order, around.seen) = (Some(ordered), voyage);
    // One more module lost would sink her. The klaxon says so when it first becomes
    // true, and again every so often for as long as it stays true.
    let (peril, klaxon) = (run.ship.in_peril(), &mut around.klaxon);
    if peril && (!klaxon.peril || voyage >= klaxon.again) {
        (klaxon.left, klaxon.next, klaxon.again) = (KLAXON.0, voyage, voyage + KLAXON.2);
    }
    if !peril {
        klaxon.left = 0;
    }
    klaxon.peril = peril;
    if klaxon.left > 0 && voyage >= klaxon.next {
        board.cues.send(Cue::Emit {
            sound: Sound::Klaxon,
            position: bridge,
            serial: voyage.to_bits().into(),
        });
        klaxon.left -= 1;
        klaxon.next += KLAXON.1;
    }
    // The last minute of a patrol's clock ticks on the bridge, one beat a second. A base
    // wrecked puts time back on it, and the ticking fades away over the next beats and
    // holds off while the clock runs down through the grace.
    let left = run.remaining();
    let countdown = &mut around.countdown;
    if run.clock() > countdown.clock + 0.5 {
        countdown.hush = Some(left - TICK_GRACE);
    } else if run.clock() < countdown.clock - 0.5 {
        // A new leg's fresh clock owes nothing to the last one's bases.
        countdown.hush = None;
    }
    countdown.clock = run.clock();
    let counting = run.screen() == Screen::Sailing
        && run.stage != shipvivor_campaign::Stage::CrownDeep
        && left > 0.
        && left <= LAST_MINUTE.min(countdown.hush.unwrap_or(f32::INFINITY));
    let target = if counting { 1. } else { 0. };
    countdown.level += (target - countdown.level) * (clock.delta_secs() / TICK_FADE).min(1.);
    let second = left.ceil() as i32;
    if countdown.shown.is_some_and(|was| second < was) && second > 0 && countdown.level > TICK_FLOOR
    {
        let urgency = 1. - (left / LAST_MINUTE).clamp(0., 1.);
        board.cues.send(Cue::Notice {
            sound: Sound::Tick,
            level: countdown.level * (FIRST_TICK + (1. - FIRST_TICK) * urgency),
            serial: second.rem_euclid(2) as u64,
        });
    }
    countdown.shown = Some(second);
    // An engine is heard to take the blow that leaves it running rough, and to sputter
    // out when it is knocked out. One mended comes back with no more than its running.
    let states: Vec<State> = engines().map(|(_, state)| state).collect();
    if around.engines.len() == states.len() {
        for (was, now) in around.engines.iter().zip(&states) {
            let sound = match (was, now) {
                (State::Working, State::Damaged) => Sound::EngineHurt,
                (State::Working | State::Damaged, State::Out) => Sound::EngineStall,
                _ => continue,
            };
            board.cues.send(Cue::Emit {
                sound,
                position: bridge,
                serial: voyage.to_bits().into(),
            });
        }
    }
    around.engines = states;
    // The repair party is heard at work on deck over the section it was sent to:
    // hammering, a torch and spanners by turns, with a breath between.
    match run.ship.party().filter(|_| run.ship.afloat()) {
        Some(task) if voyage >= around.mending => {
            let module = match task {
                Task::Module(module) => module,
                Task::Fitting(berth) => berth.module,
            };
            let (fore, aft) = run.ship.design().span(module);
            let seed = around.tools;
            around.tools += 1;
            let pick = chance(seed);
            let mut taken = 0.;
            let (sound, _, (soonest, latest)) = *TOOLS
                .iter()
                .find(|(_, often, _)| {
                    taken += often;
                    pick < taken
                })
                .unwrap_or(&TOOLS[0]);
            let ahead = helm.forward();
            let at = helm.position
                + ahead * (Hull::CRUISER.bow - 0.5 * (fore + aft))
                + ahead.perp() * ABEAM * (2. * chance(seed ^ 0xA5) - 1.);
            board.cues.send(Cue::Emit {
                sound,
                position: Vec3::new(at.x, DECK, at.y),
                serial: seed,
            });
            around.mending = voyage + soonest + (latest - soonest) * chance(seed ^ 0x5A);
        }
        Some(_) => {}
        None => around.mending = voyage + SENT,
    }
    // Each blow into her is heard where it struck, as her plating took it: a tap or a
    // clank off plate that turned it, or a punch through plate that did not and a burst
    // inside her as bad as the damage it did, and worse for what it cost her. A round
    // is heard so in place of the burst it made on her.
    let (keel, bow) = (helm.forward(), run.hull_shape().bow);
    let mut rounds = Vec::new();
    for (n, blow) in struck.iter().enumerate() {
        let at = helm.position + keel * (bow - blow.aft) + keel.perp() * blow.abeam;
        if blow.calibre.is_some() {
            rounds.push(at);
        }
        board.cues.send(Cue::Hit {
            position: Vec3::new(at.x, DECK, at.y),
            serial: u64::from(voyage.to_bits()).wrapping_add(n as u64),
            hit: heard(blow),
        });
    }
    for fx in battle.effects().iter().filter(|fx| fx.age == 0.) {
        let sound = match fx.kind {
            EffectKind::Muzzle(Battery::Main) => Sound::MainGun,
            EffectKind::Rail { .. } => Sound::RailShot,
            EffectKind::Muzzle(
                Battery::Secondary | Battery::EnemySecondary | Battery::Aircraft,
            ) => Sound::SecondaryGun,
            // Her light AA is a pom-pom, heard by its beat: the player knows by ear
            // that she is fighting aircraft.
            EffectKind::Muzzle(Battery::AntiAir) => Sound::PomPom,
            // Her close-in weapon systems rip: a burst is heard as it opens, once
            // for mounts opening together.
            EffectKind::Muzzle(Battery::Ciws) if voyage < around.gatling_quiet => continue,
            EffectKind::Muzzle(Battery::Ciws) => {
                around.gatling_quiet = voyage + GATLING_SPACING;
                Sound::Ciws
            }
            EffectKind::Muzzle(Battery::Raider) => Sound::RaiderGun,
            EffectKind::Muzzle(Battery::Shore) => Sound::ShoreGun,
            EffectKind::Muzzle(Battery::Heavy) => Sound::HeavyGun,
            EffectKind::Muzzle(Battery::Bombard) => Sound::Bombard,
            EffectKind::Bombarded => Sound::BombardBurst,
            EffectKind::DeckHit(at) => bomb_impact(&battle, &run, at.as_vec2() / 100.),
            EffectKind::Splash => Sound::Splash,
            EffectKind::Column => Sound::Column,
            EffectKind::Felled(_) => Sound::Collapse,
            // A lighthouse toppling, or a tier of a sea stack shot away.
            EffectKind::Toppled(_) => Sound::Collapse,
            EffectKind::FuelBlast { .. } => Sound::Wreck,
            EffectKind::MagazineBlast => Sound::MagazineBlast,
            EffectKind::Burst
                if rounds
                    .iter()
                    .any(|at| at.distance(fx.body.pos) < STRUCK_NEAR) =>
            {
                continue;
            }
            // A ram has no voice of its own yet and borrows the shell burst.
            EffectKind::Burst
            | EffectKind::Crunch
            | EffectKind::MountLost(_)
            | EffectKind::StrakeLost(..)
            | EffectKind::Flak => Sound::Burst,
            // A stricken aircraft is heard when it meets the water.
            EffectKind::Downed(_) | EffectKind::Shredded(_) => continue,
            EffectKind::Armor {
                outcome: Impact::Bounced,
                ..
            } => Sound::ArmorRing,
            EffectKind::Armor {
                outcome: Impact::Embedded,
                ..
            } => Sound::ArmorKnock,
            EffectKind::Armor { .. } => Sound::Burst,
            EffectKind::Wreck(_) => Sound::Wreck,
            // A factory crumbles. The gantry takes the whole yard down with it.
            EffectKind::Demolition { dock: false } => Sound::BrickFall,
            EffectKind::Demolition { dock: true } => Sound::Ruin,
            EffectKind::Torpedoed | EffectKind::MineBurst => Sound::Torpedoed,
            // A slab off an ice shelf comes apart like a glacier's front. Lesser ice cracks.
            EffectKind::Shatter(radius) if radius >= 19 => Sound::Calving,
            EffectKind::Shatter(_) => Sound::IceCrack,
        };
        board.cues.send(Cue::Emit {
            sound,
            position: Vec3::new(fx.body.pos.x, fx.height, fx.body.pos.y),
            serial: fx.body.id,
        });
        // The ship's own guns are felt through the deck before they are heard.
        let felt = match fx.kind {
            EffectKind::Muzzle(Battery::Main) | EffectKind::Rail { .. } => Sound::Recoil,
            EffectKind::Muzzle(Battery::Secondary) => Sound::Kick,
            // A base destroyed is cheered at once, and the chain's call waits for the
            // fanfare. Its fall is heard when it arrives.
            EffectKind::Demolition { dock: true } => {
                chain.held = voyage + FANFARE_HOLD;
                Sound::Fanfare
            }
            _ => continue,
        };
        board.cues.send(Cue::Emit {
            sound: felt,
            position: Vec3::new(helm.position.x, BRIDGE, helm.position.y),
            serial: fx.body.id,
        });
    }
    // Whatever the enemy lost is cheered once the run of it is over, with a call as
    // long as the run.
    let fresh = std::mem::take(&mut chain.fresh);
    if fresh > 0 {
        (chain.count, chain.last) = (chain.count + fresh, voyage);
    }
    let over = (chain.last + Chain::gap(chain.count)).max(chain.held);
    if chain.count > 0 && voyage >= over {
        board.cues.send(Cue::Emit {
            sound: Chain::call(chain.count),
            position: bridge,
            serial: u64::from(chain.count),
        });
        chain.count = 0;
    }
    // A merchant with rounds falling about her sounds the danger signal on her horn: a
    // coaster's little reed horn quacks, a freighter's air horn honks. She waits a while
    // before she sounds it again, and no two merchants sound theirs at once.
    let falling = (battle.effects().iter())
        .filter(|fx| fx.age == 0.)
        .filter(|fx| {
            matches!(
                fx.kind,
                EffectKind::Splash
                    | EffectKind::Column
                    | EffectKind::Burst
                    | EffectKind::DeckHit(_)
                    | EffectKind::Armor { .. }
            )
        })
        .map(|fx| fx.body.pos);
    let falling: Vec<Vec2> = falling.collect();
    around.hooted.retain(|&(_, again)| again > voyage);
    for ship in battle.raiders().iter().filter(|r| r.class.is_merchant()) {
        let hull = ship.class.profile().hull;
        let length = hull.bow + hull.stern;
        let reach = ALARM_REACH + length;
        let under_fire = (falling.iter()).any(|at| at.distance(ship.body.pos) <= reach);
        let id = ship.body.id;
        if !under_fire || voyage < around.next_hoot || around.hooted.iter().any(|h| h.0 == id) {
            continue;
        }
        let (least, most) = ALARM_AGAIN;
        let again = voyage + least + (most - least) * chance(id ^ voyage.to_bits() as u64);
        around.hooted.push((id, again));
        around.next_hoot = voyage + ALARM_APART;
        board.cues.send(Cue::Emit {
            sound: if ship.class == EnemyClass::Coaster {
                Sound::Quack
            } else {
                Sound::Honk
            },
            position: Vec3::new(ship.body.pos.x, ALARM_HEIGHT * length, ship.body.pos.y),
            serial: id,
        });
    }
    // An enemy torpedo is heard leaving its tube, from where it was fired, and the
    // bridge rings its alarm bell once for each whose track is closing on her.
    let way = direction(helm.heading) * helm.speed;
    let shape = run.hull_shape();
    let reach = shape.bow.max(shape.stern) + TORPEDO_MARGIN;
    let fish = battle.torpedoes().iter().filter(|t| t.hostile());
    for t in fish {
        let id = t.body.id;
        if !around.torpedoes.contains(&id) {
            around.torpedoes.push(id);
            board.cues.send(Cue::Emit {
                sound: Sound::TorpedoLaunch,
                position: Vec3::new(t.body.pos.x, 1.5, t.body.pos.y),
                serial: id,
            });
        }
        let closing = t.closing(helm.position, way, reach);
        if closing.is_some_and(|s| s <= TORPEDO_WARNING) && !around.alarmed.contains(&id) {
            around.alarmed.push(id);
            board.cues.send(Cue::Emit {
                sound: Sound::TorpedoAlarm,
                position: bridge,
                serial: id,
            });
        }
    }
    let running: Vec<u64> = battle.torpedoes().iter().map(|t| t.body.id).collect();
    around.torpedoes.retain(|id| running.contains(id));
    around.alarmed.retain(|id| running.contains(id));
    // Whatever stands out of the sea throws a report back: the bases, the islands, the
    // mainland and any ice big enough. The mixer has room for a few, so it is told each
    // tick of those that will answer loudest, which are the big and the near. Where
    // land runs together only its open shore answers, and no stretch of it twice.
    let disc = |at: Vec2, radius: f32, height: f32| Disc { at, radius, height };
    let bases = battle.ports().iter();
    let bases = bases.map(|port| disc(port.body.pos, ISLAND_RADIUS, BLUFF));
    let islands = battle.landmarks().iter();
    let islands = islands.map(|land| disc(land.body.pos, land.radius, BLUFF));
    let ice = battle.icebergs().iter().filter(|berg| berg.radius >= FLOE);
    let ice = ice.map(|berg| disc(berg.body.pos, berg.radius, 0.5 * berg.top()));
    let discs: Vec<Disc> = bases.chain(islands).chain(ice).collect();
    let shore = open_shore(helm.position, &discs);
    let answers = |(disc, face): &(Disc, Vec2)| {
        disc.radius.min(2. * ISLAND_RADIUS) / face.distance_squared(helm.position).max(1.)
    };
    let echoing = spaced(shore.clone(), answers, APART, SHORES);
    for slot in 0..SHORES {
        let (at, radius, height) = echoing.get(slot).map_or((Vec2::ZERO, 0., 0.), |(disc, _)| {
            (disc.at, disc.radius, disc.height)
        });
        board.cues.send(Cue::Shore {
            slot,
            position: Vec3::new(at.x, height, at.y),
            radius,
        });
    }
    // A base sounds its siren while it has word of the ship or is being hit, and for
    // a while after. A ruined yard has no power, and its siren is left to run down.
    let near = nearest_bases(&battle, helm.position, SIRENS, |_| true);
    allot(&mut around.sirens, &near);
    for slot in 0..SIRENS {
        let alert = match around.sirens[slot] {
            Some(base) => {
                let port = &battle.ports()[base];
                let yard = crate::mission_hud::anchor(port);
                around.siren_at[slot] = Vec3::new(yard.x, MAST, yard.y);
                // A base that is finished is heard to be: its siren comes down with
                // the last of its works and its note drops away to nothing.
                if port.wrecked() {
                    Alert::Wrecked
                } else if alerts.raised(base, &battle) {
                    Alert::Raised
                } else {
                    Alert::Lowered
                }
            }
            None => Alert::Lowered,
        };
        board.cues.send(Cue::Alarm {
            slot,
            rotor: Rotor::Shore,
            position: around.siren_at[slot],
            alert,
        });
    }
    // Every place makes its own sounds. A yard is at work until it is wrecked, and
    // downs tools while its siren is going. A mainland is a hundred pieces run together,
    // far too many to have each its own surf, so it is heard as the stretches of its
    // open shore that lie near the ship.
    let mainland: Vec<Disc> = (battle.landmarks().iter())
        .filter(|land| land.kind == LandmarkKind::Mainland)
        .map(|land| disc(land.body.pos, land.radius, BLUFF))
        .collect();
    let near = |(_, face): &(Disc, Vec2)| face.distance(helm.position) < SURF;
    let coast = shore
        .into_iter()
        .filter(|stretch| mainland.contains(&stretch.0) && near(stretch));
    let nearest = |(_, face): &(Disc, Vec2)| -face.distance(helm.position);
    let coast = spaced(coast.collect(), nearest, APART, SHORES);
    let coast = coast.into_iter().map(|(_, face)| {
        // Each stretch is given as a small island whose shore lies along it.
        let inland = (face - helm.position).normalize_or_zero();
        let middle = face + inland * ISLAND_RADIUS;
        Place {
            haunt: Haunt::Coast,
            position: Vec3::new(middle.x, BLUFF, middle.y),
            radius: ISLAND_RADIUS,
        }
    });
    let islands = battle.landmarks().iter();
    let islands = islands.filter(|land| land.kind != LandmarkKind::Mainland);
    let land = islands.map(|land| Place {
        haunt: match land.kind {
            LandmarkKind::Glacier => Haunt::Glacier,
            _ => Haunt::Island,
        },
        position: Vec3::new(land.body.pos.x, BLUFF, land.body.pos.y),
        radius: land.radius,
    });
    let harbours = battle.ports().iter().map(|port| Place {
        haunt: Haunt::Island,
        position: Vec3::new(port.body.pos.x, BLUFF, port.body.pos.y),
        radius: ISLAND_RADIUS,
    });
    let quiet = (0..battle.ports().len()).map(|base| !alerts.raised(base, &battle));
    let yards = battle
        .ports()
        .iter()
        .zip(quiet)
        .filter(|&(_, quiet)| quiet)
        .flat_map(|(port, _)| {
            // Each slip at work is heard on its own.
            (0..port.docks().len())
                .filter(|&i| {
                    matches!(
                        port.docks()[i].state(),
                        YardState::Working | YardState::Damaged
                    )
                })
                .map(|i| {
                    let yard = port.dock_position(i);
                    Place {
                        haunt: Haunt::Yard,
                        position: Vec3::new(yard.x, SLIP, yard.y),
                        radius: 0.,
                    }
                })
        });
    let bergs = battle.icebergs().iter().filter(|berg| berg.radius >= FLOE);
    let bergs = bergs.map(|berg| Place {
        haunt: Haunt::Berg,
        position: Vec3::new(berg.body.pos.x, 0.5 * berg.top(), berg.body.pos.y),
        radius: berg.radius,
    });
    around.ambience.pass(
        clock.delta_secs(),
        bridge,
        helm.speed / Helm::FULL_AHEAD,
        land.chain(coast).chain(harbours).chain(yards).chain(bergs),
        &board.cues,
    );
    // The fourth engine belongs to a shore-based attacker while it is aloft.
    let dt = clock.delta_secs();
    let attacker = battle.air_station().and_then(|base| base.aircraft.as_ref());
    let flying = |i: usize| battle.spotters().get(i).is_some_and(|p| p.airborne());
    let near = nearest_bases(&battle, helm.position, SPOTTERS, flying);
    allot(&mut around.spotters, &near);
    let spotter = |voice: Option<usize>| {
        let plane = &battle.spotters()[voice?];
        plane.airborne().then(|| plane.position_3d())
    };
    // An airfield's aircraft share the harriers' voices, the nearest heard first.
    let mut harriers: Vec<(u64, f32)> = (battle.harriers().iter())
        .map(|p| (p.body.id, p.body.pos.distance_squared(helm.position)))
        .chain(
            (battle.warplanes().iter())
                .map(|p| (p.body.id, p.body.pos.distance_squared(helm.position))),
        )
        .collect();
    harriers.sort_by(|a, b| a.1.total_cmp(&b.1));
    let harriers: Vec<u64> = harriers
        .into_iter()
        .take(HARRIERS)
        .map(|(id, _)| id)
        .collect();
    allot(&mut around.harriers, &harriers);
    let harrier = |voice: Option<u64>| {
        let voice = voice?;
        let harrier = battle.harriers().iter().find(|p| p.body.id == voice);
        let warplane = || battle.warplanes().iter().find(|p| p.body.id == voice);
        harrier
            .map(|p| p.position_3d())
            .or_else(|| warplane().map(|p| p.position_3d()))
    };
    let positions = (around.spotters.map(spotter).into_iter())
        .chain([attacker.map(|p| p.position_3d())])
        .chain(around.harriers.map(harrier));
    for (slot, (now, before)) in positions.zip(&mut around.aircraft).enumerate() {
        let Some(position) = now.or(*before) else {
            continue;
        };
        let moved = position - before.unwrap_or(position);
        let steady = dt > 0. && moved.length() < LEAP;
        board.cues.send(Cue::Aircraft {
            slot,
            position,
            velocity: if steady { moved / dt } else { Vec3::ZERO },
            flying: now.is_some(),
        });
        *before = now;
    }
    // A boss sounds her horn as she puts out, or as she comes over the horizon, as the
    // Regent does once her screen is broken. The horn goes with her, and a longer
    // ship's is deeper. Sunk, her last blast is left to cross the water from where she was.
    if let Some(ship) = battle.raiders().iter().find(|r| r.class.is_boss()) {
        let hull = ship.class.profile().hull;
        let blow = around.boss != Some(ship.body.id);
        around.boss = Some(ship.body.id);
        board.cues.send(Cue::Horn {
            position: Vec3::new(ship.body.pos.x, HORN, ship.body.pos.y),
            length: hull.bow + hull.stern,
            blow,
        });
    }
    for bomb in battle.bombs() {
        if let Some((serial, remaining)) = bomb.whistle() {
            board.cues.send(Cue::DiveBomb {
                serial,
                position: bomb.position,
                velocity: bomb.velocity,
                remaining,
            });
        }
    }
    // A shell's velocity is how far it came since the last tick. One fired this tick
    // is first heard on the next.
    // A close-in weapon system's rounds go twenty a second from each mount: its burst
    // is heard whole, and its rounds are not followed one by one.
    let shells = (battle.shots().iter())
        .filter(|shot| shot.battery != Battery::Ciws)
        .map(|shot| {
        let position = shot.position();
        let before = aloft.iter().find(|(id, _)| *id == shot.body.id);
        if let Some(&(_, before)) = before.filter(|(_, before)| dt > 0. && *before != position) {
            let weight = match shot.battery {
                Battery::Main => shot.shell.scale(),
                Battery::Shore => 1.2,
                // A heavy shell's rush is deep and carries.
                Battery::Heavy => 2.6,
                // Her bombard's shell is the heaviest thing in the air.
                Battery::Bombard => 3.,
                Battery::Raider => 0.7,
                Battery::Secondary | Battery::EnemySecondary | Battery::Aircraft => 0.4,
                Battery::AntiAir => 0.25,
                // Filtered out above: a gatling's rounds are too many to follow.
                Battery::Ciws => 0.1,
            };
            board.cues.send(Cue::Shell {
                serial: shot.body.id,
                position,
                velocity: (position - before) / dt,
                weight,
            });
        }
        (shot.body.id, position)
    });
    *aloft = shells.collect();
}

/// Pick the contact from the footprint seen from above, including mounts added
/// in the yard. A tub on a bridge wing takes the blow before the roof under it.
fn bomb_impact(
    battle: &shipvivor_encounter::Battle,
    run: &shipvivor_campaign::Run,
    p: Vec2,
) -> Sound {
    use crate::scene::{Look, WING_HOUSE_RING, exposed_wing_x, rack_positions, wing_radius};
    let design = run.ship.design();
    let on = |(fore, x): (f32, f32), radius: f32| {
        p.distance_squared(Vec2::new(x, -fore)) <= radius * radius
    };
    let turret = battle.main_mounts().iter().any(|gun| {
        let station = &gun.position;
        let scale = run.fittings.for_station(station).round().mount_scale();
        on((station.fore, station.abeam), WING_HOUSE_RING * scale)
    });
    let secondary = battle.wing_guns().iter().any(|gun| {
        let kind = gun.emplacement();
        if kind == shipvivor_shipyard::Emplacement::Casemate {
            return false;
        }
        let radius = wing_radius(kind, battle.secondaries(), battle.gunhouses());
        let x = exposed_wing_x(design, gun.deck_fore(), gun.deck_x(), kind, radius);
        on((gun.deck_fore(), x), radius)
    });
    if turret
        || secondary
        || battle
            .aa_mounts()
            .iter()
            .any(|g| on((g.deck_fore(), g.deck_x()), 0.56))
    {
        return Sound::MountCrunch;
    }
    if battle.bombards().iter().any(|g| on(g.station(), 1.35))
        || battle.launchers().iter().any(|g| on(g.station(), 0.95))
    {
        return Sound::MountCrunch;
    }
    let look = Look::of(design, run.hull, &run.fittings);
    if rack_positions(design, &look)
        .iter()
        .any(|rack| rack.at.distance_squared(p) <= 0.9 * 0.9)
    {
        Sound::MountCrunch
    } else if look.over_upperworks(p) || battle.floatplanes().iter().any(|g| on(g.station(), 1.1)) {
        Sound::UpperworksCrash
    } else {
        Sound::DeckThunk
    }
}

/// What a blow into her is heard to have been.
fn heard(blow: &Struck) -> Hit {
    let harm = (blow.losses.iter())
        .map(|loss| match loss {
            Loss::Knocked(_) => Harm::Knocked,
            Loss::Wrecked(_) | Loss::Foundered => Harm::Wrecked,
            Loss::Detonated(_) => Harm::Detonated,
        })
        .max()
        .unwrap_or_default();
    Hit {
        calibre: blow.calibre,
        plate: blow.plate,
        turned: blow.turned,
        dealt: blow.dealt,
        harm,
    }
}

#[cfg(test)]
mod bomb_tests {
    use super::*;

    #[test]
    fn dive_bomb_contacts_follow_the_deck_plan_through_a_refit() {
        use shipvivor_shipyard::{Frame, Module};
        let mut run = shipvivor_campaign::Run::default();
        let mut battle = Encounter::default();
        shipvivor_sim::fit_player(&mut battle, &run);
        let after_turret = |battle: &Encounter| {
            let gun = battle.main_mounts().last().unwrap().position;
            Vec2::new(gun.abeam, -gun.fore)
        };
        let before = after_turret(&battle);
        assert_eq!(bomb_impact(&battle, &run, before), Sound::MountCrunch);
        assert_eq!(
            bomb_impact(&battle, &run, Vec2::new(0., -3.)),
            Sound::UpperworksCrash
        );
        assert_eq!(
            bomb_impact(&battle, &run, Vec2::new(0., -14.)),
            Sound::DeckThunk
        );

        run.ship
            .insert_module(4, Module::new(Frame::Straight, [Component::Catapult]))
            .unwrap();
        shipvivor_sim::fit_player(&mut battle, &run);
        let after = after_turret(&battle);
        assert!(before.distance(after) > 4.);
        assert_eq!(bomb_impact(&battle, &run, after), Sound::MountCrunch);
        let (fore, abeam) = battle.floatplanes()[0].station();
        assert_eq!(
            bomb_impact(&battle, &run, Vec2::new(abeam, -fore)),
            Sound::UpperworksCrash
        );
    }
}

/// Sound in the air waits out a pause or a fitting choice with the battle that made it.
/// Off the water the engines are quiet and only the sea is heard.
pub fn keep_time(run: Res<Campaign>, mut board: ResMut<Soundboard>) {
    let flowing = !matches!(
        run.screen(),
        Screen::Paused | Screen::Rewind | Screen::PassageMap | Screen::Refit
    );
    if flowing != board.flowing {
        board.flowing = flowing;
        board.cues.send(Cue::Flow(flowing));
    }
    let steaming = run.under_way() || !flowing;
    if steaming != board.steaming {
        board.steaming = steaming;
        if !steaming {
            board.cues.send(Cue::Moored);
        }
    }
}

/// A new voyage starts in still air.
pub fn hush(_: On<Embarked>, board: Res<Soundboard>) {
    board.silence();
}
impl Soundboard {
    /// Stop every sound in the air, as when the battle jumps in time.
    pub fn silence(&self) {
        self.cues.send(Cue::Hush);
    }
    /// A sound made once at a point in the world, as the battle makes them.
    pub fn emit(&self, sound: Sound, position: Vec3, serial: u64) {
        self.cues.send(Cue::Emit {
            sound,
            position,
            serial,
        });
    }
    /// Someone aboard saying a recorded line, over the world: see [`Cue::Speak`].
    pub fn speak(&self, line: std::sync::Arc<[f32]>) {
        self.cues.send(Cue::Speak(line));
    }
    /// The game speaking, at a strength of its own from 0 to 1: see [`Cue::Notice`].
    pub fn notice(&self, sound: Sound, level: f32, serial: u64) {
        self.cues.send(Cue::Notice {
            sound,
            level,
            serial,
        });
    }
}

/// A local interface sound that plays while the encounter is paused.
#[derive(Event)]
pub struct Notice(pub Sound);

pub fn play_notice(notice: On<Notice>, board: Res<Soundboard>) {
    board.cues.send(Cue::Emit {
        sound: notice.event().0,
        position: Vec3::ZERO,
        serial: 0,
    });
}

/// Plays the mixer through the audio device. The game sends cues with or without it.
pub struct SoundPlugin;
impl Plugin for SoundPlugin {
    fn build(&self, app: &mut App) {
        app.add_audio_source::<Loudspeaker>()
            .add_systems(Startup, connect);
    }
}

fn connect(
    board: Res<Soundboard>,
    mut speakers: ResMut<Assets<Loudspeaker>>,
    mut commands: Commands,
) {
    if let Some(mixer) = board.claim() {
        let speaker = speakers.add(Loudspeaker(Mutex::new(Some(mixer))));
        commands.spawn(AudioPlayer(speaker));
    }
}

/// An audio source that never ends: the mixer's output, for as long as the game runs.
#[derive(Asset, TypePath)]
struct Loudspeaker(Mutex<Option<Mixer>>);
impl Decodable for Loudspeaker {
    type Decoder = Line;
    fn decoder(&self) -> Line {
        let mixer = self.0.lock().ok().and_then(|mut mixer| mixer.take());
        debug!(
            "audio output opened, mixer on the line: {}",
            mixer.is_some()
        );
        Line(mixer.map(Mixer::feed))
    }
}

/// The mixer as the audio device reads it. A second line from one speaker is silent.
struct Line(Option<Feed>);
impl Iterator for Line {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        self.0.as_mut()?.next()
    }
}
impl Source for Line {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> ChannelCount {
        ChannelCount::new(2).expect("stereo")
    }
    fn sample_rate(&self) -> SampleRate {
        SampleRate::new(SAMPLE_RATE).expect("a positive rate")
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}
