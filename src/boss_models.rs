//! Boss hulls: each boss's own model, drawn in place of the capital hull and works the
//! sim gives her. Her turrets and secondaries are still the class's, where the sim
//! mounts them, and every model is built round them. Built in the `forge` (a
//! standalone crate with a preview renderer) and kept to the same API here.
//!
//! Meshes are built on demand, the first time a boss shows at a stage, as a lit `body`
//! and an unlit `glow` for windows, furnaces and lamps.
//!
//! Each model file exports hardpoints for the effects hung off it; not every boss's
//! are used yet, so dead code is allowed across the models.
#![allow(dead_code)]
// Model builders take a pose and a paint for each part they lay down.
#![allow(clippy::too_many_arguments)]
pub mod barge;
pub mod carrier;
pub mod cathedral;
pub mod crawler;
pub mod fortress;
pub mod hurler;
pub mod ice_queen;
pub mod kit;
pub mod lance;
pub mod lantern;
pub mod maelstrom;
pub mod mine_mother;
pub mod monitor;
pub mod mothership;
pub mod pyre;
pub mod siege;
pub mod tesla;
pub mod train;
pub mod twin;

use bevy::prelude::*;
use shipvivor_encounter::{Battle, BossKind, BossPart, CarRole};
use std::collections::HashMap;

/// A model: a boss's hull, a part of one drawn apart so it can move, or a work.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Model {
    Hull(BossKind),
    /// The twin's starboard hull.
    Consort,
    Barge(CarRole),
    /// The siege dreadnought's great gun, which trains.
    SiegeGun,
    /// The lantern's searchlight head, which swivels.
    Light,
    /// One of the maelstrom's turbine rotors, which spins.
    Rotor,
    /// A battery the fortress raises.
    Battery,
    /// The mothership's dock gate, which drops.
    Gate,
}

// The twin's model is built for the yoke the sim holds her hulls at.
const _: () = assert!(twin::SPAN == shipvivor_encounter::TWIN_SPAN);

/// Metres the monitor sinks to when she dives, leaving her periscope standing.
pub const DIVE_DEPTH: f32 = 9.;

/// How a boss hull is drawn this frame.
#[derive(Clone, Copy)]
pub struct Look {
    pub model: Model,
    pub stage: u8,
    /// Metres she has settled under the sea: the monitor diving.
    pub sink: f32,
}

/// How ship `id` is drawn, if she is part of a boss.
pub fn look(battle: &Battle, id: u64) -> Option<Look> {
    let rig = battle.rig(id)?;
    let (model, stage) = match rig.part {
        BossPart::Lead => (Model::Hull(rig.kind), rig.phase.min(2)),
        BossPart::Consort { .. } => (Model::Consort, rig.phase.min(2)),
        // A barge shows her wounds as any ship does.
        BossPart::Car { role, .. } => (
            Model::Barge(role),
            (battle.raiders().iter())
                .find(|r| r.body.id == id)
                .map_or(0, |r| r.works_stage()),
        ),
    };
    let sink = rig.dive().map_or(0., |(_, depth)| depth) * DIVE_DEPTH;
    Some(Look { model, stage, sink })
}

fn build(model: Model, stage: u8) -> kit::Build {
    let mut b = kit::Build::default();
    let role = |role: CarRole| match role {
        CarRole::Mortars => 0,
        CarRole::Rockets => 1,
        CarRole::Mines => 2,
        CarRole::Flame => 3,
        CarRole::Flak => 4,
    };
    match model {
        Model::Hull(kind) => match kind {
            BossKind::Lance => lance::build(&mut b, stage),
            BossKind::Cathedral => cathedral::build(&mut b, stage),
            BossKind::MineMother => mine_mother::build(&mut b, stage),
            BossKind::Tesla => tesla::build(&mut b, stage),
            BossKind::IceQueen => ice_queen::build(&mut b, stage),
            BossKind::Maelstrom => maelstrom::build(&mut b, stage),
            BossKind::Pyre => pyre::build(&mut b, stage),
            BossKind::Siege => siege::build(&mut b, stage),
            BossKind::Lantern => lantern::build(&mut b, stage),
            BossKind::Carrier => carrier::build(&mut b, stage),
            BossKind::Twin => twin::build(&mut b, stage),
            BossKind::Fortress => fortress::build(&mut b, stage),
            BossKind::Crawler => crawler::build(&mut b, stage),
            BossKind::Train => train::build(&mut b, stage),
            BossKind::Mothership => mothership::build(&mut b, stage),
            BossKind::Hurler => hurler::build(&mut b, stage),
            BossKind::Monitor => monitor::build(&mut b, stage),
        },
        Model::Consort => twin::consort(&mut b, stage),
        Model::Barge(r) => barge::role(&mut b, role(r), stage),
        Model::SiegeGun => siege::gun(&mut b, stage),
        Model::Light => lantern::light(&mut b, stage),
        Model::Rotor => maelstrom::rotor(&mut b, stage),
        Model::Battery => fortress::battery(&mut b, stage),
        Model::Gate => mothership::gate(&mut b, stage),
    }
    b
}

/// A model's lit body and, if it has any, its glow.
type Parts = (Handle<Mesh>, Option<Handle<Mesh>>);

/// Boss meshes built so far, and the unlit paint their glow wears.
#[derive(Resource)]
pub struct Meshes {
    built: HashMap<(Model, u8), Parts>,
    pub glow: Handle<StandardMaterial>,
}
impl Meshes {
    pub fn new(glow: Handle<StandardMaterial>) -> Self {
        Self {
            built: HashMap::new(),
            glow,
        }
    }
    /// Build `model` at `stage`, unless it is built already.
    pub fn ensure(&mut self, meshes: &mut Assets<Mesh>, model: Model, stage: u8) {
        if self.built.contains_key(&(model, stage)) {
            return;
        }
        let b = build(model, stage);
        let glow = (!b.glow.is_empty()).then(|| meshes.add(b.glow.finish()));
        self.built
            .insert((model, stage), (meshes.add(b.body.finish()), glow));
    }
    /// The lit body and the glow of `model` at `stage`, once built.
    pub fn get(&self, model: Model, stage: u8) -> Option<&Parts> {
        self.built.get(&(model, stage))
    }
}
