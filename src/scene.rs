mod bridge;
#[path = "models/shelf_scene.rs"]
pub(crate) mod model_shelf;
pub(crate) mod fittings;
mod hull;
mod paint;
pub(crate) mod radar;
mod ram;
pub(crate) mod spray;
mod upperworks;
use crate::seascape::Sea;
use crate::state::{Campaign, Encounter, PlayerHelm, TrialCourse};
use bevy::{asset::RenderAssetUsages, prelude::*, render::render_resource::PrimitiveTopology};
use hull::extended_hull_mesh;
pub(crate) use hull::{Form, deck_height};
use shipvivor_campaign::DockModule;
use shipvivor_encounter::{AntiAir, DeckOffsets, Hull, Rack, Station, TurretLayout};
use shipvivor_navigation::Helm;
pub(crate) use upperworks::Look;

#[derive(Component)]
pub struct Ship;

#[derive(Component)]
pub(crate) struct Masthead;

#[derive(Clone, Copy)]
enum Anchor {
    Hull,
    /// Spans the frames and widens with the hull.
    HullWidth,
    Bridge,
    Machinery,
}
#[derive(Component)]
pub struct DeckFitting {
    x: f32,
    y: f32,
    z: f32,
    anchor: Anchor,
    /// Its size as built, which the bridge's is grown from.
    size: Vec3,
}
impl DeckFitting {
    /// Fitted along the hull itself, rather than on the bridge or the machinery.
    pub(crate) fn on_hull(&self) -> bool {
        matches!(self.anchor, Anchor::Hull | Anchor::HullWidth)
    }
}
#[derive(Component)]
pub struct SectionModel(DockModule, usize);
impl SectionModel {
    /// The module of `design` this model stands on, if it is aboard.
    pub(crate) fn place(&self, design: &shipvivor_shipyard::Design) -> Option<usize> {
        let kind = self.0.build();
        design
            .modules()
            .iter()
            .enumerate()
            .filter(|(_, module)| module.same_kind(&kind))
            .nth(self.1)
            .map(|(i, _)| i)
    }
}
/// Gear on a yard section that keeps its own proportions when the beam is widened.
#[derive(Component)]
pub struct Unscaled;

/// Her upperworks amidships: the raised deck, deckhouses, funnels and after director,
/// rebuilt to her class with each refit. See [`Look`].
#[derive(Component)]
pub struct Upperworks;

/// The heavy destroyer's ram bow of one rank, fitted over her stem. Only the rank she
/// carries is shown, and none on the light cruiser.
#[derive(Component)]
pub struct RamBow(u16);

impl Form {
    /// The hull form her line and class draw her to.
    pub(crate) fn of_run(run: &Campaign) -> Self {
        upperworks::Style::of(&run.display_design(), run.hull).form()
    }
}

impl Look {
    /// How her upperworks are laid out as the yard or the sea shows her.
    pub(crate) fn of_run(run: &Campaign) -> Self {
        Self::of(&run.display_design(), run.hull, &run.display_fittings())
    }
}

#[allow(clippy::type_complexity)]
pub fn refit_hull(
    run: Res<Campaign>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut ship: Single<&mut Mesh3d, (With<Ship>, Without<Upperworks>)>,
    mut upperworks: Single<&mut Mesh3d, (With<Upperworks>, Without<Ship>)>,
    mut fittings: Query<(&DeckFitting, &mut Transform), Without<SectionModel>>,
    mut sections: Query<(
        &SectionModel,
        &mut Transform,
        &mut Visibility,
        Has<Unscaled>,
    )>,
    // The bridge model's wheelhouse and glass: everything on the bridge but its tower
    // and masthead.
    mut wheelhouse: Query<
        (&DeckFitting, &mut Visibility),
        (
            Without<SectionModel>,
            Without<RangeTower>,
            Without<Masthead>,
            Without<radar::Radar>,
        ),
    >,
    mut rams: Query<
        (&RamBow, &mut Transform, &mut Visibility),
        (Without<DeckFitting>, Without<SectionModel>),
    >,
    mut prow: Query<
        &mut Transform,
        (
            With<crate::captain::ProwCaptain>,
            Without<DeckFitting>,
            Without<SectionModel>,
            Without<RamBow>,
        ),
    >,
    mut previous: Local<(
        Option<std::sync::Arc<shipvivor_shipyard::Design>>,
        Option<u32>,
        Option<(Hull, Form)>,
        Option<Look>,
        Option<(shipvivor_campaign::StartingHull, u16)>,
    )>,
) {
    let installed = run.ship.design();
    // Orders in the yard refit her in place, so each counts as a new design.
    let preview = Some(run.dock_revision);
    let ram = run.display_fittings().ram;
    if previous.1 == preview
        && previous.4 == Some((run.hull, ram))
        && previous
            .0
            .as_ref()
            .is_some_and(|old| std::sync::Arc::ptr_eq(old, installed))
    {
        return;
    }
    let design = run.display_design();
    let hull = Hull::breakwater(&design);
    let look = Look::of_run(&run);
    let form = look.form();
    if previous.2 != Some((hull, form)) {
        **ship = Mesh3d(meshes.add(extended_hull_mesh(hull, form)));
    }
    if previous.3.as_ref() != Some(&look) {
        **upperworks = Mesh3d(meshes.add(look.mesh()));
    }
    // The destroyer's ram over her stem, stretched across to her beam and drawn out
    // a little longer as she grows.
    let armoured = matches!(form, Form::Armoured(_));
    let beam = hull.radius / Hull::CRUISER.radius;
    let length = beam.powf(0.4);
    for (fitted, mut pose, mut shown) in &mut rams {
        let on = armoured && fitted.0 == ram.min(2);
        shown.set_if_neq(if on {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        *pose = Transform::from_translation(form.stem()).with_scale(Vec3::new(
            beam * length,
            1.,
            length,
        ));
    }
    // The captain stands on her foredeck however her line sheers it.
    for mut pose in &mut prow {
        pose.translation.y = look.deck(pose.translation.z);
    }
    // An armoured hull has a low pilot house of her own in place of the open bridge.
    let open = if look.open_bridge() {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    for (fitting, mut shown) in &mut wheelhouse {
        if matches!(fitting.anchor, Anchor::Bridge) {
            shown.set_if_neq(open);
        }
    }
    *previous = (
        Some(installed.clone()),
        preview,
        Some((hull, form)),
        Some(look.clone()),
        Some((run.hull, ram)),
    );
    let offsets = DeckOffsets::for_design(&design);
    for (fitting, mut pose) in &mut fittings {
        if matches!(fitting.anchor, Anchor::Bridge) {
            // The bridge, its tower and its masthead stand where her class has the bridge.
            let rotation = pose.rotation;
            *pose = look
                .on_bridge(Vec3::new(fitting.x, fitting.y, fitting.z), fitting.size)
                .with_rotation(rotation);
            continue;
        }
        pose.translation.z = match fitting.anchor {
            Anchor::Machinery => fitting.z + offsets.machinery_z,
            _ => Hull::deck_z(fitting.z, hull.extension()),
        };
        if matches!(fitting.anchor, Anchor::HullWidth) {
            pose.scale.x = offsets.beam_scale;
        }
        pose.translation.x = fitting.x * offsets.beam_scale;
        // Gear on deck stands on the raised deck where that covers it.
        if !matches!(fitting.anchor, Anchor::HullWidth) {
            let (x, z) = (pose.translation.x, pose.translation.z);
            pose.translation.y = fitting.y + look.floor(x, z) - deck_height(z);
        }
    }
    for (model, mut pose, mut shown, unscaled) in &mut sections {
        *shown = if let Some(i) = model.place(&design) {
            let (fore, aft) = design.span(i);
            pose.translation.z = (fore + aft) * 0.5 - Hull::CRUISER.bow;
            pose.scale.x = if unscaled { 1. } else { offsets.beam_scale };
            // An engine room or a bay under the raised deck shows its gear on top of it.
            let z = pose.translation.z;
            pose.translation.y = if unscaled {
                0.
            } else {
                look.floor(0., z) - deck_height(z)
            };
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}

#[derive(Component)]
pub struct Turret(Station);
impl Turret {
    /// Its place in the design's list of gun stations.
    pub(crate) fn index(&self) -> usize {
        self.0.index()
    }
}
/// The barbette a raised turret stands on.
#[derive(Component)]
pub struct Barbette(Station);
/// The heavier plate an armoured hull's turrets carry: a collar round the ring and a
/// sloped glacis under the guns.
#[derive(Component)]
pub struct TurretArmour;

/// Most torpedo mounts drawn on deck: a pair for every set amidships, one for a set in
/// the bow or the stern.
const DECK_RACKS: usize = 16;

/// One of the pool of torpedo mounts on deck, by its place in the pool.
#[derive(Component)]
pub struct DeckRack(usize);
/// Height of a torpedo mount's tubes above the deck it stands on.
const RACK_AXLE: f32 = 0.48;

pub(crate) struct RackPosition {
    set: usize,
    pub at: Vec2,
    side: Option<Rack>,
    rest: f32,
    trains: bool,
}

/// One position per visible mount. A beam set can have two racks, or train from
/// the centreline between a destroyer's funnels.
pub(crate) fn rack_positions(
    design: &shipvivor_shipyard::Design,
    look: &Look,
) -> Vec<RackPosition> {
    use shipvivor_shipyard::TubeAim;
    let mut mounts = Vec::new();
    let mut centred = look.centre_tubes;
    for (set, mount) in design.tube_mounts().into_iter().enumerate() {
        let z = mount.aft - Hull::CRUISER.bow;
        let mut place = |x, z, side, rest, trains| {
            mounts.push(RackPosition {
                set,
                at: Vec2::new(x, z),
                side,
                rest,
                trains,
            })
        };
        match mount.aim {
            TubeAim::Ahead => place(0., z, None, 0., false),
            TubeAim::Astern => place(0., z, None, std::f32::consts::PI, false),
            TubeAim::Beam => match centred.take().filter(|at| (at - z).abs() < 3.5) {
                Some(at) => place(0., at, None, 0., true),
                None => {
                    for side in Rack::BOTH {
                        let x = if side == Rack::Port { -1.95 } else { 1.95 };
                        place(
                            x * design.beam_factor(),
                            z,
                            Some(side),
                            side.center(0.),
                            false,
                        );
                    }
                }
            },
        }
    }
    mounts
}

/// Stand a torpedo mount on deck over each set of tubes she carries: one on each beam
/// for a set amidships, trained outboard, and one on the centreline for a set in the
/// bow or the stern, laid fore and aft. The set that would fire trains on the sight.
pub fn place_racks(
    run: Res<Campaign>,
    helm: Res<PlayerHelm>,
    view: Res<crate::camera::ShipView>,
    guns: Res<crate::state::Guns>,
    // Absent until a battle is opened: in the yard and on the title, nothing fires.
    battle: Option<Res<Encounter>>,
    mut racks: Query<(&DeckRack, &mut Transform, &mut Visibility)>,
) {
    let design = run.display_design();
    let look = Look::of_run(&run);
    let firing = battle
        .filter(|_| guns.torpedo_mode)
        .and_then(|battle| battle.tubes_for_aim(helm.heading, view.bearing));
    let trained = Rack::for_aim(helm.heading, view.bearing);
    let mounts = rack_positions(&design, &look);
    for (rack, mut transform, mut vis) in &mut racks {
        let Some(mount) = mounts.get(rack.0) else {
            *vis = Visibility::Hidden;
            continue;
        };
        *vis = Visibility::Inherited;
        let relative = if firing == Some(mount.set)
            && (mount.trains || mount.side.is_some() && mount.side == trained)
        {
            view.bearing - helm.heading
        } else {
            mount.rest
        };
        transform.translation.z = mount.at.y;
        transform.translation.x = mount.at.x;
        // Its tubes' axis stands clear of whatever deck is under it.
        transform.translation.y = look.floor(mount.at.x, mount.at.y) + RACK_AXLE;
        transform.rotation = Quat::from_rotation_y(-relative);
    }
}

#[derive(Component)]
pub struct WingPosition(usize);
impl WingPosition {
    pub(crate) fn index(&self) -> usize {
        self.0
    }
}

/// A wing gun barrel shown when the fitted mounts carry this many barrels, on a
/// shielded mount or in a gunhouse.
#[derive(Component)]
pub struct WingBarrel {
    barrels: usize,
    turret: bool,
}
/// The shielded mount of a deck gun, or a secondary gunhouse, which is drawn to the size
/// of its bore, by the gun's place in the pool.
#[derive(Component)]
pub struct WingHouse {
    gun: usize,
    turret: bool,
}
/// A deck gun's casemate in her side, by the gun's place in the pool: the port, and what
/// moves in it.
#[derive(Component)]
pub struct WingCasemate(usize);
/// The gun in a casemate, which trains in its port and runs in behind its shutter.
#[derive(Component)]
pub struct CasemateGun(usize);
/// A casemate's shutter, hinged along the top of its port: down over the port while the
/// gun has nothing to fire at, swung up and out while it has.
#[derive(Component)]
pub struct CasemateShutter(usize);
/// What a wing gun stands on, by the gun's place in the pool: the sponson built out
/// from her side for a shielded mount on a broad hull, or the barbette under a gunhouse.
#[derive(Component)]
pub struct WingFooting {
    gun: usize,
    sponson: bool,
}

/// The size the wing guns' gunhouses are drawn at, against a main turret's at the same
/// bore, and the radius of a gunhouse's ring at that size.
const WING_TURRET_SCALE: f32 = 0.75;
pub(crate) const WING_HOUSE_RING: f32 = 1.35;
/// Height above her deck of a gunhouse's ring, raised on a short barbette so that the
/// gunhouse and its barrels clear the top of her deck rail.
pub(crate) const WING_HOUSE_LIFT: f32 = 0.74;
/// Hulls this many times her stock beam carry their shielded deck guns in sponsons
/// built out from her side: a battleship hull and broader.
const SPONSON_BEAM: f32 = 1.6;
/// Metres below her deck at its edge that a casemate's port is cut, in the strake of her
/// side between the boot topping and the deck, and how far out her side stands there
/// against her deck edge, for the side leans in below the deck.
const CASEMATE_DROP: f32 = 0.55;
const CASEMATE_SIDE: f32 = 0.955;
/// Metres a casemate gun runs in when its port is shut, and the radians its shutter
/// swings up and out when open.
const CASEMATE_RUN: f32 = 1.45;
const SHUTTER_SWING: f32 = 1.35;
/// Seconds a casemate's crew takes to open its port, or to shut it.
const CASEMATE_TIME: f32 = 0.7;
/// Metres from her centreline to her deck rail at the stock beam, `fore` metres forward
/// of her datum: the waist rail, or the rail that follows her deck edge in towards the
/// bow and the stern.
fn rail_abeam(design: &shipvivor_shipyard::Design, fore: f32) -> f32 {
    (0.97 * design.deck_edge(fore)).min(2.55)
}
/// The size a secondary gunhouse of this bore, in inches, is drawn at, against the main
/// battery's first turret: three quarters of it at four inches, and broader with each
/// inch more.
pub(crate) fn wing_house_scale(bore: u16) -> f32 {
    WING_TURRET_SCALE * (1. + 0.11 * f32::from(bore.saturating_sub(4)))
}
/// The size a deck gun's shielded mount of this bore, in inches, is drawn at: as built
/// for a gun of about two and three quarter inches, smaller for a lighter gun.
fn deck_mount_scale(bore: f32) -> f32 {
    0.72 + 0.1 * bore
}

/// Radius of the shield or turret ring around a secondary's pivot.
pub(crate) fn wing_radius(
    emplacement: shipvivor_shipyard::Emplacement,
    deck: shipvivor_encounter::Secondaries,
    houses: shipvivor_encounter::Gunhouses,
) -> f32 {
    match emplacement {
        shipvivor_shipyard::Emplacement::Gunhouse => {
            WING_HOUSE_RING * wing_house_scale(houses.bore)
        }
        _ => fittings::shield_reach(deck.barrels) * deck_mount_scale(deck.bore),
    }
}

/// A mount on deck clears the rail to either side by its radius and a small gap.
pub(crate) fn exposed_wing_x(
    design: &shipvivor_shipyard::Design,
    fore: f32,
    x: f32,
    emplacement: shipvivor_shipyard::Emplacement,
    radius: f32,
) -> f32 {
    let beam = design.beam_factor();
    let rail = rail_abeam(design, fore) * beam;
    let clearance = radius + 0.04;
    let out = if emplacement == shipvivor_shipyard::Emplacement::Deck && beam >= SPONSON_BEAM {
        (rail + clearance).max(design.deck_edge(fore) * beam + 0.2)
    } else {
        x.abs().min(rail - clearance)
    };
    x.signum() * out
}

/// The rangefinder tower raised on the bridge roof: a tier for each rangefinder
/// fitted, and the spotting top that rides on the highest.
#[derive(Component)]
pub struct RangeTower;
#[derive(Component)]
pub struct TowerTier(u16);
/// The optical crossbar on the director, wider with long-base optics fitted.
#[derive(Component)]
pub struct RangefinderBar;
#[derive(Component, Default)]
pub struct SpottingTop {
    /// Where the top is trained, in radians clockwise from the bow.
    train: f32,
}
impl SpottingTop {
    #[cfg(test)]
    pub(crate) fn train(&self) -> f32 {
        self.train
    }
}
/// How fast the spotting top trains round after the sight, in radians a second: half
/// a turn in a second, so a snap of the sight is seen to swing it.
const TOP_TRAIN_RATE: f32 = std::f32::consts::PI;
/// Height of the bridge roof the tower stands on, and of the top of each tier.
const BRIDGE_ROOF: f32 = 4.57;
const TIER_TOPS: [f32; 5] = [5.55, 6.85, 8.0, 9.0, 9.85];
/// How broad each tier of the tower is, narrowing as it climbs.
const TIER_WIDTHS: [f32; 5] = [1.9, 1.45, 1.15, 0.9, 0.72];

/// The tower stands as many tiers high as rangefinders are fitted, with the spotting
/// top on the highest. At sea the top trains round after the sight, its arms square to
/// the line the player is looking along. In the dock it lies fore and aft.
pub fn place_tower(
    run: Res<Campaign>,
    helm: Res<PlayerHelm>,
    view: Res<crate::camera::ShipView>,
    time: Res<Time>,
    mut towers: Query<&mut Visibility, With<RangeTower>>,
    mut tiers: Query<(&TowerTier, &mut Visibility), Without<RangeTower>>,
    mut tops: Query<(&mut SpottingTop, &mut Transform), Without<RangefinderBar>>,
    mut bars: Query<&mut Transform, With<RangefinderBar>>,
) {
    use crate::state::{Mode, Screen};
    use std::f32::consts::{PI, TAU};
    let fit = run.display_fittings();
    let ranks = fit
        .wing_range
        .max(u16::from(fit.rangefinders > 0))
        .min(TIER_TOPS.len() as u16);
    for mut bar in &mut bars {
        bar.scale.x = 1. + 0.26 * f32::from(fit.rangefinders);
    }
    let raised = if ranks > 0 {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    for mut shown in &mut towers {
        shown.set_if_neq(raised);
    }
    for (tier, mut shown) in &mut tiers {
        shown.set_if_neq(if tier.0 <= ranks {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    let top = TIER_TOPS[usize::from(ranks.max(1)) - 1];
    // The sight is the player's only where the camera rides the ship's own view.
    let yard = matches!(run.screen(), Screen::Drydock(_));
    let sighting = !yard && run.mode != Mode::Title && run.screen() != Screen::Customise;
    let wanted = if sighting {
        view.bearing - helm.heading
    } else {
        0.
    };
    // In the dock it is simply found fore and aft; at sea it swings round at its rate.
    let step = if yard {
        TAU
    } else {
        TOP_TRAIN_RATE * time.delta_secs()
    };
    for (mut spotting, mut pose) in &mut tops {
        pose.translation.y = top;
        let turn = (wanted - spotting.train + PI).rem_euclid(TAU) - PI;
        spotting.train = (spotting.train + turn.clamp(-step, step)).rem_euclid(TAU);
        pose.rotation = Quat::from_rotation_y(-spotting.train);
    }
}

#[derive(Component)]
pub struct GunTubes {
    station: Station,
    tube: usize,
}

#[allow(clippy::type_complexity)]
pub fn place_turrets(
    battle: Res<Encounter>,
    run: Res<Campaign>,
    mut mounts: Query<(&Turret, &mut Transform, &mut Visibility), Without<Barbette>>,
    mut barbettes: Query<(&Barbette, &mut Transform, &mut Visibility), Without<Turret>>,
    mut armour: Query<&mut Visibility, (With<TurretArmour>, Without<Turret>, Without<Barbette>)>,
) {
    let armoured = run.hull == shipvivor_campaign::StartingHull::HeavyDestroyer;
    for mut shown in &mut armour {
        shown.set_if_neq(if armoured {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    let yard = matches!(run.screen(), crate::state::Screen::Drydock(_));
    let preview = yard.then(|| run.display_design().gun_stations());
    let fittings = run.display_fittings();
    // How far her line's deck stands above or below the stock hull's under a turret.
    let form = Form::of_run(&run);
    let sheer = |fore: f32| form.deck(-fore) - deck_height(-fore);
    for (turret, mut pose, mut shown) in &mut mounts {
        let i = turret.0.index();
        let station = if let Some(positions) = &preview {
            positions.get(i).map(|pos| (*pos, pos.home))
        } else {
            battle
                .main_mounts()
                .get(i)
                .map(|mount| (mount.position, mount.deck_bearing()))
        };
        let Some((position, bearing)) = station else {
            *shown = Visibility::Hidden;
            continue;
        };
        *shown = Visibility::Inherited;
        pose.translation.x = position.abeam;
        pose.translation.y = TURRET_DECK + position.lift() + sheer(position.fore);
        pose.translation.z = -position.fore;
        pose.scale = Vec3::splat(fittings.for_station(&position).round().mount_scale());
        pose.rotation = Quat::from_rotation_y(-bearing);
    }
    // A raised turret stands on a drum as high as its lift.
    for (barbette, mut pose, mut shown) in &mut barbettes {
        let i = barbette.0.index();
        let station = match &preview {
            Some(positions) => positions.get(i).copied(),
            None => battle.main_mounts().get(i).map(|mount| mount.position),
        };
        let Some(position) = station.filter(|p| p.lift() > 0.) else {
            shown.set_if_neq(Visibility::Hidden);
            continue;
        };
        shown.set_if_neq(Visibility::Inherited);
        let width = 2.5 * fittings.for_station(&position).round().mount_scale();
        let foot = TURRET_DECK - 0.3 + sheer(position.fore);
        let height = position.lift() + 0.3;
        *pose = Transform::from_xyz(position.abeam, foot + 0.5 * height, -position.fore)
            .with_scale(Vec3::new(width, height, width));
    }
}

/// Height of the deck a main turret's ring stands on.
const TURRET_DECK: f32 = 1.72;

/// Every station along her side has a model. Only the guns fitted are shown: deck guns
/// on shielded mounts at the deck edge, or in casemates in a big hull's side, and the
/// secondary gunhouses. Each on deck stands far enough inboard that its shield or
/// gunhouse ring clears her deck rail, and its barrels are carried over the rail. A
/// broad hull carries shielded mounts out over her side in sponsons instead. A casemate
/// opens its port and runs its gun out only while it has something to fire at.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn place_wing_guns(
    time: Res<Time>,
    run: Res<Campaign>,
    battle: Res<Encounter>,
    mut guns: Query<(&WingPosition, &mut Transform, &mut Visibility)>,
    mut barrels: Query<
        (&WingBarrel, &mut Visibility),
        (
            Without<WingPosition>,
            Without<WingHouse>,
            Without<WingCasemate>,
        ),
    >,
    mut houses: Query<
        (&WingHouse, &mut Transform, &mut Visibility),
        (
            Without<WingPosition>,
            Without<WingBarrel>,
            Without<WingCasemate>,
        ),
    >,
    mut footings: Query<
        (&WingFooting, &mut Transform, &mut Visibility),
        (
            Without<WingPosition>,
            Without<WingBarrel>,
            Without<WingHouse>,
            Without<WingCasemate>,
        ),
    >,
    mut casemates: Query<
        (&WingCasemate, &mut Visibility),
        (
            Without<WingPosition>,
            Without<WingBarrel>,
            Without<WingHouse>,
        ),
    >,
    mut casemate_guns: Query<
        (&CasemateGun, &mut Transform),
        (
            Without<WingPosition>,
            Without<WingHouse>,
            Without<WingFooting>,
            Without<CasemateShutter>,
        ),
    >,
    mut shutters: Query<
        (&CasemateShutter, &mut Transform),
        (
            Without<WingPosition>,
            Without<WingHouse>,
            Without<WingFooting>,
            Without<CasemateGun>,
        ),
    >,
    mut open: Local<Vec<f32>>,
) {
    use shipvivor_encounter::Emplacement;
    let yard = matches!(run.screen(), crate::state::Screen::Drydock(_));
    let design = run.display_design();
    let (deck, gunhouses) = if yard {
        (
            run.display_fittings().secondaries(),
            run.display_fittings().gunhouses(),
        )
    } else {
        (battle.secondaries(), battle.gunhouses())
    };
    // Each gun shown: where it stands, where it is trained, what it stands in, and
    // whether it has something to fire at.
    let mut slots: Vec<Option<(f32, f32, f32, Emplacement, bool)>> = Vec::new();
    if yard {
        let layout = design.wing_layout(gunhouses.per_side);
        let deck_guns = &layout.deck[..(2 * deck.per_side).min(layout.deck.len())];
        let houses = &layout.gunhouses[..(2 * gunhouses.per_side).min(layout.gunhouses.len())];
        slots.extend(
            deck_guns
                .iter()
                .chain(houses)
                .map(|s| Some((s.fore, s.abeam, s.home, s.emplacement, true))),
        );
    } else {
        slots.extend(battle.wing_guns().iter().map(|g| {
            Some((
                g.deck_fore(),
                g.deck_x(),
                g.deck_bearing(),
                g.emplacement(),
                g.engaged(),
            ))
        }));
    }
    let slot = |gun: usize| slots.get(gun).copied().flatten();
    let kind = |gun: usize| slot(gun).map(|s| s.3);

    for (house, mut pose, mut shown) in &mut houses {
        let wanted = if house.turret {
            Emplacement::Gunhouse
        } else {
            Emplacement::Deck
        };
        shown.set_if_neq(if kind(house.gun) == Some(wanted) {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        // A gunhouse is drawn to its bore, and a deck gun's mount to its own.
        let scale = Vec3::splat(if house.turret {
            wing_house_scale(gunhouses.bore)
        } else {
            deck_mount_scale(deck.bore)
        });
        if pose.scale != scale {
            pose.scale = scale;
        }
    }
    for (barrel, mut shown) in &mut barrels {
        let fitted = if barrel.turret {
            gunhouses.barrels
        } else {
            deck.barrels
        };
        shown.set_if_neq(if barrel.barrels == fitted {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    // How far a mount reaches from its pivot below the top of the rail: the shield, or
    // a gunhouse's ring. Only the barrels, carried higher, cross the rail.
    let beam = design.beam_factor();
    let sponsons = beam >= SPONSON_BEAM;
    let radius = |emplacement| wing_radius(emplacement, deck, gunhouses);
    let look = Look::of_run(&run);
    // Where each gun's pivot is drawn: a deck gun inboard of the rail far enough to keep
    // inside it, or on a broad hull out on a sponson far enough to keep outside it; a
    // gunhouse inside the rail; a casemate in her side, below the deck edge.
    let stand = |fore: f32, x: f32, emplacement: Emplacement| -> Vec3 {
        let z = -fore;
        if emplacement == Emplacement::Casemate {
            let edge = design.deck_edge(fore) * beam;
            let belt = if look.style.armoured { 0.2 } else { 0. };
            return Vec3::new(
                x.signum() * (CASEMATE_SIDE * edge + belt),
                look.deck(z) - CASEMATE_DROP,
                z,
            );
        }
        let x = exposed_wing_x(&design, fore, x, emplacement, radius(emplacement));
        Vec3::new(x, look.floor(x, z), z)
    };
    let ease = 1. - (-time.delta_secs() / (0.3 * CASEMATE_TIME)).exp();
    let pool = slots.len().max(open.len());
    open.resize(pool, 0.);
    for (gun, &slot) in slots.iter().enumerate() {
        if let Some((.., Emplacement::Casemate, engaged)) = slot {
            let target = if engaged { 1. } else { 0. };
            open[gun] += (target - open[gun]) * ease;
        }
    }
    for (gun, mut pose, mut shown) in &mut guns {
        let Some((fore, x, bearing, emplacement, _)) = slot(gun.0) else {
            shown.set_if_neq(Visibility::Hidden);
            continue;
        };
        shown.set_if_neq(Visibility::Inherited);
        pose.translation = stand(fore, x, emplacement);
        // A casemate faces square out of her side, and its gun trains inside it.
        pose.rotation = if emplacement == Emplacement::Casemate {
            Quat::from_rotation_y(-x.signum() * std::f32::consts::FRAC_PI_2)
        } else {
            Quat::from_rotation_y(-bearing)
        };
    }
    for (casemate, mut shown) in &mut casemates {
        shown.set_if_neq(if kind(casemate.0) == Some(Emplacement::Casemate) {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    for (gun, mut pose) in &mut casemate_guns {
        let Some((_, x, bearing, ..)) = slot(gun.0) else {
            continue;
        };
        let open = open.get(gun.0).copied().unwrap_or(0.);
        let train = bearing - x.signum() * std::f32::consts::FRAC_PI_2;
        let wanted = Transform::from_xyz(0., 0., CASEMATE_RUN * (1. - open))
            .with_rotation(Quat::from_rotation_y(-train * open));
        if *pose != wanted {
            *pose = wanted;
        }
    }
    for (shutter, mut pose) in &mut shutters {
        let open = open.get(shutter.0).copied().unwrap_or(0.);
        let wanted = Quat::from_rotation_x(SHUTTER_SWING * open);
        if pose.rotation != wanted {
            pose.rotation = wanted;
        }
    }
    for (footing, mut pose, mut shown) in &mut footings {
        let wanted = match kind(footing.gun) {
            Some(Emplacement::Deck) => footing.sponson && sponsons,
            Some(Emplacement::Gunhouse) => !footing.sponson,
            _ => false,
        };
        let Some((_, x, bearing, ..)) = slot(footing.gun).filter(|_| wanted) else {
            shown.set_if_neq(Visibility::Hidden);
            continue;
        };
        shown.set_if_neq(Visibility::Inherited);
        let wanted = if footing.sponson {
            // Square to her side however the gun above it is trained, round to the
            // reach of its shield.
            let outboard = if x < 0. { std::f32::consts::PI } else { 0. };
            let radius = radius(Emplacement::Deck) + 0.09;
            Transform::from_rotation(Quat::from_rotation_y(bearing + outboard))
                .with_scale(Vec3::new(radius, 1., radius))
        } else {
            // Within the flats of the gunhouse's eight-sided ring.
            let radius = 0.9 * radius(Emplacement::Gunhouse);
            Transform::from_xyz(0., 0.5 * WING_HOUSE_LIFT, 0.).with_scale(Vec3::new(
                2. * radius,
                WING_HOUSE_LIFT,
                2. * radius,
            ))
        };
        if *pose != wanted {
            *pose = wanted;
        }
    }
}

/// A light AA mount: the tub it stands in, what trains, and what elevates.
#[derive(Component)]
pub struct AaPosition(usize);
impl AaPosition {
    pub(crate) fn index(&self) -> usize {
        self.0
    }
}
#[derive(Component)]
pub struct AaTrain(usize);
/// The column an AA tub off the bridge wings is raised on, from the deck beneath it.
#[derive(Component)]
pub struct AaColumn(usize);
#[derive(Component)]
pub struct AaCradle(usize);
/// Height of an AA tub's floor as it is built: the light cruiser's old bridge wing deck,
/// which a tub on the main deck is still raised to.
const AA_FLOOR: f32 = 3.04;
/// The least a tub on a column stands above the deck under it.
const AA_COLUMN: f32 = 0.5;

/// A part of an AA mount's gear: the pom-pom's, or the close-in weapon system's that
/// replaces it.
#[derive(Component)]
pub struct AaGear {
    ciws: bool,
}
/// A close-in weapon system's barrel cluster, by its mount, which spins as it fires.
#[derive(Component)]
pub struct CiwsSpin(usize);
/// The flame at a close-in weapon system's muzzle, by its mount, shown as it fires.
#[derive(Component)]
pub struct CiwsFlame(usize);

/// Radians a second a close-in weapon system's barrels turn while it fires: six
/// barrels firing 75 rounds a second between them.
const CIWS_SPIN: f32 = 75. / 6. * std::f32::consts::TAU;

/// A close-in weapon system on an AA mount's `cradle`: the white radome over the gun
/// house, and six barrels in a cluster that spins, with the flame at its muzzle.
#[allow(clippy::type_complexity)]
fn ciws_gun(
    commands: &mut Commands,
    cradle: Entity,
    i: usize,
    (drum, cube, dome): (&Handle<Mesh>, &Handle<Mesh>, &Handle<Mesh>),
    (white, pale, iron, steel): (
        &Handle<StandardMaterial>,
        &Handle<StandardMaterial>,
        &Handle<StandardMaterial>,
        &Handle<StandardMaterial>,
    ),
    flare: &Handle<StandardMaterial>,
) {
    let gear = commands
        .spawn((
            AaGear { ciws: true },
            Transform::default(),
            Visibility::Hidden,
            ChildOf(cradle),
        ))
        .id();
    for (mesh, mat, at, scale) in [
        // The gun house, the ammunition drum under it, and the radome's barrel and top.
        (cube, pale, Vec3::new(0., 0.02, 0.05), Vec3::new(0.34, 0.3, 0.6)),
        (drum, iron, Vec3::new(0., -0.18, 0.18), Vec3::new(0.3, 0.2, 0.3)),
        (drum, white, Vec3::new(0., 0.42, 0.12), Vec3::new(0.46, 0.42, 0.46)),
        (dome, white, Vec3::new(0., 0.63, 0.12), Vec3::new(0.46, 0.4, 0.46)),
    ] {
        commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(mat.clone()),
            Transform::from_translation(at).with_scale(scale),
            ChildOf(gear),
        ));
    }
    let cluster = commands
        .spawn((
            CiwsSpin(i),
            Transform::from_xyz(0., 0.04, -0.25),
            Visibility::Inherited,
            ChildOf(gear),
        ))
        .id();
    for k in 0..6 {
        let (s, c) = (k as f32 * std::f32::consts::TAU / 6.).sin_cos();
        commands.spawn((
            Mesh3d(drum.clone()),
            MeshMaterial3d(steel.clone()),
            Transform::from_xyz(0.055 * c, 0.055 * s, -0.48)
                .with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2))
                .with_scale(Vec3::new(0.032, 0.96, 0.032)),
            ChildOf(cluster),
        ));
    }
    // The clamp round the muzzles.
    commands.spawn((
        Mesh3d(drum.clone()),
        MeshMaterial3d(iron.clone()),
        Transform::from_xyz(0., 0., -0.82)
            .with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2))
            .with_scale(Vec3::new(0.18, 0.05, 0.18)),
        ChildOf(cluster),
    ));
    commands.spawn((
        CiwsFlame(i),
        Mesh3d(dome.clone()),
        MeshMaterial3d(flare.clone()),
        Transform::from_xyz(0., 0.04, -1.32).with_scale(Vec3::new(0.22, 0.22, 0.55)),
        Visibility::Hidden,
        bevy::light::NotShadowCaster,
        ChildOf(gear),
    ));
}

/// Her AA mounts wear the gear fitted: pom-poms, or close-in weapon systems once the
/// yard has rebuilt them, which spin their barrels and flame at the muzzle as they fire.
pub fn dress_aa_guns(
    run: Res<Campaign>,
    battle: Res<Encounter>,
    time: Res<Time>,
    mut gear: Query<(&AaGear, &mut Visibility), (Without<CiwsFlame>,)>,
    mut spins: Query<(&CiwsSpin, &mut Transform), Without<CiwsFlame>>,
    mut flames: Query<(&CiwsFlame, &mut Transform, &mut Visibility), Without<AaGear>>,
) {
    let yard = matches!(run.screen(), crate::state::Screen::Drydock(_));
    let ciws = if yard {
        run.display_fittings().anti_air().ciws
    } else {
        run.fittings.anti_air().ciws
    };
    for (part, mut shown) in &mut gear {
        shown.set_if_neq(if part.ciws == ciws {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    let firing = |i: usize| !yard && battle.aa_mounts().get(i).is_some_and(|m| m.firing());
    let dt = time.delta_secs();
    for (spin, mut pose) in &mut spins {
        if firing(spin.0) {
            pose.rotate_local_z(CIWS_SPIN * dt);
        }
    }
    let t = time.elapsed_secs();
    for (flame, mut pose, mut shown) in &mut flames {
        let lit = ciws && firing(flame.0);
        shown.set_if_neq(if lit {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        if lit {
            // A flicker faster than the eye can count rounds.
            let flick = 0.75 + 0.25 * (t * 97. + flame.0 as f32 * 1.7).sin();
            pose.scale = Vec3::new(0.22, 0.22, 0.55) * flick;
        }
    }
}

/// Every AA station has a model. Only the mounts fitted are shown, trained and laid
/// as the crews have them at sea, and turned outboard in the dock.
#[allow(clippy::type_complexity)]
pub fn place_aa_guns(
    run: Res<Campaign>,
    battle: Res<Encounter>,
    mut tubs: Query<(&AaPosition, &mut Transform, &mut Visibility)>,
    mut trains: Query<(&AaTrain, &mut Transform), (Without<AaPosition>, Without<AaCradle>)>,
    mut cradles: Query<(&AaCradle, &mut Transform), (Without<AaPosition>, Without<AaTrain>)>,
    mut columns: Query<
        (&AaColumn, &mut Transform, &mut Visibility),
        (Without<AaPosition>, Without<AaTrain>, Without<AaCradle>),
    >,
) {
    let yard = matches!(run.screen(), crate::state::Screen::Drydock(_));
    let stations = run.display_design().aa_stations();
    let fitted = yard.then(|| run.display_fittings().anti_air().mounts);
    let look = Look::of_run(&run);
    // Each tub's floor, and what its column stands on: the bridge wing deck for a tub on
    // the wings, or for the others the deck under them, with the tub raised clear of it.
    let footing = |i: usize, x: f32, fore: f32| {
        let ground = look.floor(x, -fore);
        if stations.get(i).is_some_and(|tub| tub.bridge_wing) {
            (look.wing_deck(), ground)
        } else {
            (AA_FLOOR.max(ground + AA_COLUMN), ground)
        }
    };
    // Where each mount stands, where it points from the bow, and how high it is laid.
    let lay = |i: usize| -> Option<(f32, f32, f32, f32)> {
        if let Some(fitted) = fitted {
            let tub = stations.get(i).filter(|_| i < fitted)?;
            Some((tub.abeam, tub.fore, tub.abeam.signum() * 1.1, 0.5))
        } else {
            battle
                .aa_mounts()
                .get(i)
                .map(|m| (m.deck_x(), m.deck_fore(), m.deck_bearing(), m.elevation()))
        }
    };
    for (tub, mut pose, mut shown) in &mut tubs {
        let Some((x, fore, _, _)) = lay(tub.0) else {
            shown.set_if_neq(Visibility::Hidden);
            continue;
        };
        shown.set_if_neq(Visibility::Inherited);
        pose.translation.x = x;
        pose.translation.z = -fore;
        // The tub is built with its floor at the old wing deck's height.
        pose.translation.y = footing(tub.0, x, fore).0 - AA_FLOOR;
    }
    // A tub off the bridge wings stands on a column from the deck under it.
    for (column, mut pose, mut shown) in &mut columns {
        let raised = stations.get(column.0).is_some_and(|tub| !tub.bridge_wing);
        let Some((x, fore, _, _)) = lay(column.0).filter(|_| raised) else {
            shown.set_if_neq(Visibility::Hidden);
            continue;
        };
        shown.set_if_neq(Visibility::Inherited);
        let (floor, ground) = footing(column.0, x, fore);
        // In the tub's own frame, whose floor is drawn at `AA_FLOOR`.
        let ground = ground - (floor - AA_FLOOR);
        pose.translation.y = 0.5 * (ground + AA_FLOOR);
        pose.scale.y = (AA_FLOOR - ground).max(0.01);
    }
    for (train, mut pose) in &mut trains {
        if let Some((_, _, bearing, _)) = lay(train.0) {
            pose.rotation = Quat::from_rotation_y(-bearing);
        }
    }
    for (cradle, mut pose) in &mut cradles {
        if let Some((_, _, _, elevation)) = lay(cradle.0) {
            pose.rotation = Quat::from_rotation_x(elevation.clamp(-0.1, 1.45));
        }
    }
}

pub fn animate_gun_tubes(
    run: Res<Campaign>,
    battle: Res<Encounter>,
    mut barrels: Query<(&GunTubes, &mut Transform, &mut Visibility)>,
) {
    let preview = matches!(run.screen(), crate::state::Screen::Drydock(_))
        .then(|| (run.display_design().gun_stations(), run.display_fittings()));
    // The light cruiser's long slim barrels, or the destroyer's stubby ones.
    let long = preview
        .as_ref()
        .map_or(run.fittings.long_guns, |(_, fittings)| fittings.long_guns);
    let (reach, slim) = if long { LONG_BARREL } else { SHORT_BARREL };
    for (tube, mut pose, mut visibility) in &mut barrels {
        let i = tube.station.index();
        let state = if let Some((stations, fittings)) = &preview {
            stations.get(i).map(|s| {
                let local = fittings.for_station(s);
                (local.turrets, local.round(), 0., 0.)
            })
        } else {
            battle.main_mounts().get(i).map(|m| {
                (
                    m.layout(),
                    m.round(run.fittings.round()),
                    m.recoil(tube.tube),
                    m.pitch(),
                )
            })
        };
        let Some((layout, shell, recoil, pitch)) =
            state.filter(|(l, _, _, _)| tube.tube < l.count())
        else {
            *visibility = Visibility::Hidden;
            continue;
        };
        *visibility = Visibility::Inherited;
        let barrel_width = slim * shell.scale() / shell.mount_scale();
        pose.scale = Vec3::new(barrel_width, barrel_width, reach);
        pose.rotation = Quat::from_rotation_x(pitch);
        // Stretched from the trunnions, the breech would leave the gunhouse's face: it
        // is drawn back to where it stands on a stock barrel.
        let breech = pose.rotation * Vec3::new(0., 0., BREECH * (reach - 1.));
        pose.translation = Vec3::new(layout.barrel_x(tube.tube), 0.63, 0.64 * recoil) + breech;
    }
}

/// The light cruiser's long main barrels, as multiples of the barrel mesh's length and
/// width.
const LONG_BARREL: (f32, f32) = (0.8, 0.8);
/// The destroyer's main barrels: half the mesh's length, so they keep the cruiser's
/// proportion to hers.
const SHORT_BARREL: (f32, f32) = (0.5, 1.);
/// Metres forward of the trunnions that a main barrel's breech stands.
const BREECH: f32 = 0.9;

#[derive(Component)]
pub struct Horizon;

#[derive(Component)]
pub struct Signal(usize);

#[derive(Component)]
pub struct Buoy;

pub fn setup(
    mut commands: Commands,
    course: Res<TrialCourse>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    commands.insert_resource(GlobalAmbientLight {
        brightness: 260.,
        ..default()
    });
    let cube = meshes.add(Cuboid::default());
    let drum = meshes.add(Cylinder::new(0.5, 1.0).mesh().resolution(8));
    let dome = meshes.add(Sphere::new(0.5).mesh().uv(14, 8));
    let flare = materials.add(StandardMaterial {
        base_color: Color::srgb(1., 0.82, 0.45),
        emissive: LinearRgba::rgb(9., 5.5, 1.6),
        unlit: true,
        ..default()
    });
    let mut paint = |r, g, b| materials.add(Color::srgb_u8(r, g, b));
    let steel = paint(108, 134, 142);
    let pale = paint(179, 196, 190);
    let iron = paint(47, 65, 73);
    let brass = paint(234, 170, 66);
    let ivory = paint(222, 226, 192);
    let red = paint(213, 82, 62);
    let green = paint(61, 177, 151);
    let soot = paint(24, 30, 34);

    spray::spawn(&mut commands, &mut meshes, &mut materials);
    let gear = crate::strike_craft::Parts::new(&mut meshes, &mut materials);
    let plating = materials.add(paint::hull_material(&mut images));
    let ship = commands
        .spawn((
            Ship,
            Mesh3d(meshes.add(hull_mesh())),
            MeshMaterial3d(plating.clone()),
            Transform::default(),
        ))
        .id();
    let upperworks_paint = materials.add(StandardMaterial {
        perceptual_roughness: 0.57,
        metallic: 0.08,
        ..default()
    });
    commands.spawn((
        Upperworks,
        Mesh3d(meshes.add(Facets::default().finish())),
        MeshMaterial3d(upperworks_paint.clone()),
        Transform::default(),
        ChildOf(ship),
    ));
    for rank in 0..=2 {
        commands.spawn((
            RamBow(rank),
            Mesh3d(meshes.add(ram::ram_bow(rank))),
            MeshMaterial3d(upperworks_paint.clone()),
            Transform::default(),
            Visibility::Hidden,
            ChildOf(ship),
        ));
    }
    let mut fitting =
        |anchor, mesh: &Handle<Mesh>, material: &Handle<StandardMaterial>, x, y, z, w, h, l| {
            commands.spawn((
                DeckFitting {
                    x,
                    y,
                    z,
                    anchor,
                    size: Vec3::new(w, h, l),
                },
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material.clone()),
                Transform::from_xyz(x, y, z).with_scale(Vec3::new(w, h, l)),
                ChildOf(ship),
            ));
        };
    let (house, glass) = bridge::wheelhouse();
    for (mesh, roughness, metallic) in [(house, 0.57, 0.08), (glass, 0.19, 0.22)] {
        let material = materials.add(StandardMaterial {
            perceptual_roughness: roughness,
            metallic,
            ..default()
        });
        fitting(
            Anchor::Bridge,
            &meshes.add(mesh),
            &material,
            0.,
            0.,
            0.,
            1.,
            1.,
            1.,
        );
    }
    let gunmetal = materials.add(StandardMaterial {
        metallic: 0.15,
        perceptual_roughness: 0.56,
        ..default()
    });
    // The funnels are built with the upperworks, to her class.
    let launch = meshes.add(fittings::launch());
    for x in [-1.84, 1.84] {
        fitting(Anchor::Hull, &launch, &gunmetal, x, 1.56, 4.9, 1., 1., 1.);
    }
    // Deck fittings and rail stanchions keep the silhouette readable in the gunsight.
    for side in [-1., 1.] {
        for z in [-7., -4.5, -2., 0.5, 3., 5.5, 8.] {
            fitting(
                Anchor::Hull,
                &cube,
                &pale,
                side * 2.55,
                1.95,
                z,
                0.09,
                0.8,
                0.10,
            );
        }
        for y in [1.98, 2.32] {
            // Two lengths of rail meet at the splice on the stock ship.
            fitting(
                Anchor::Hull,
                &cube,
                &pale,
                side * 2.55,
                y,
                -1.55,
                0.07,
                0.07,
                11.1,
            );
            fitting(
                Anchor::Hull,
                &cube,
                &pale,
                side * 2.55,
                y,
                6.05,
                0.07,
                0.07,
                4.1,
            );
        }
        fitting(
            Anchor::Hull,
            &cube,
            &steel,
            side * 1.38,
            2.06,
            6.8,
            0.72,
            0.9,
            1.5,
        );
    }
    fitting(
        Anchor::HullWidth,
        &meshes.add(fittings::quarterdeck()),
        &gunmetal,
        0.,
        1.55,
        8.1,
        1.,
        1.,
        1.,
    );
    // Compact deck-edge tubes on both sides of the aft funnel.
    for side in [-1., 1.] {
        fitting(
            Anchor::Machinery,
            &cube,
            &iron,
            side * 1.88,
            1.72,
            1.9,
            1.4,
            0.32,
            1.8,
        );
    }
    // The rangefinder tower: a stepped tier on the bridge roof for each rangefinder, and
    // the spotting top on the highest, its rangefinder arms out to either side.
    let tower = commands
        .spawn((
            RangeTower,
            DeckFitting {
                anchor: Anchor::Bridge,
                x: 0.,
                y: 0.,
                z: 0.,
                size: Vec3::ONE,
            },
            Transform::default(),
            Visibility::Hidden,
            ChildOf(ship),
        ))
        .id();
    let bridge_z = -3.1;
    let mut floor = BRIDGE_ROOF;
    for (rank, (top, width)) in TIER_TOPS.into_iter().zip(TIER_WIDTHS).enumerate() {
        let tier = commands
            .spawn((
                TowerTier(rank as u16 + 1),
                Transform::default(),
                Visibility::Hidden,
                ChildOf(tower),
            ))
            .id();
        let height = top - floor;
        for (mesh, paint, at, size) in [
            (
                &cube,
                &steel,
                Vec3::new(0., floor + 0.5 * height, bridge_z),
                Vec3::new(width, height, width),
            ),
            // A platform rail round the top of the tier.
            (
                &cube,
                &ivory,
                Vec3::new(0., top - 0.06, bridge_z),
                Vec3::new(width + 0.3, 0.12, width + 0.3),
            ),
            // Its scuttles, forward.
            (
                &cube,
                &iron,
                Vec3::new(0., floor + 0.62 * height, bridge_z - 0.5 * width - 0.01),
                Vec3::new(0.7 * width, 0.16, 0.04),
            ),
        ] {
            commands.spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(paint.clone()),
                Transform::from_translation(at).with_scale(size),
                ChildOf(tier),
            ));
        }
        floor = top;
    }
    let top = commands
        .spawn((
            SpottingTop::default(),
            Transform::from_xyz(0., TIER_TOPS[0], bridge_z),
            Visibility::Inherited,
            ChildOf(tower),
        ))
        .id();
    for (mesh, paint, at, size) in [
        (
            &drum,
            &pale,
            Vec3::new(0., 0.34, 0.),
            Vec3::new(1.35, 0.68, 1.35),
        ),
        (
            &drum,
            &iron,
            Vec3::new(0., 0.72, 0.),
            Vec3::new(1.45, 0.08, 1.45),
        ),
        // The vision slit, forward.
        (
            &cube,
            &iron,
            Vec3::new(0., 0.42, -0.62),
            Vec3::new(0.8, 0.14, 0.1),
        ),
    ] {
        commands.spawn((
            Mesh3d(mesh.clone()),
            MeshMaterial3d(paint.clone()),
            Transform::from_translation(at).with_scale(size),
            ChildOf(top),
        ));
    }
    commands.spawn((
        RangefinderBar,
        Mesh3d(meshes.add(fittings::rangefinder())),
        MeshMaterial3d(gunmetal.clone()),
        Transform::from_xyz(0., 0.46, 0.15),
        ChildOf(top),
    ));
    commands.spawn((
        Masthead,
        DeckFitting {
            anchor: Anchor::Bridge,
            x: 0.,
            y: 8.09,
            z: -0.85,
            size: Vec3::new(0.56, 0.56, 0.47),
        },
        // Scaled alike along and across the cloth, so the flag keeps the proportions its
        // colours are laid out in.
        Transform::from_xyz(0., 8.09, -0.85).with_scale(Vec3::new(0.56, 0.56, 0.47)),
        Mesh3d::default(),
        MeshMaterial3d::<StandardMaterial>::default(),
        bevy::light::NotShadowCaster,
        ChildOf(ship),
    ));
    radar::spawn(&mut commands, &mut meshes, &gunmetal, ship);
    for kind in [
        DockModule::Reserve,
        DockModule::EngineRoom,
        DockModule::Floatplane,
        DockModule::Missiles,
        DockModule::Bombard,
    ] {
        for instance in 0..shipvivor_campaign::MAX_SECTIONS_PER_KIND {
            let section = commands
                .spawn((
                    SectionModel(kind, instance),
                    Transform::default(),
                    Visibility::Hidden,
                    ChildOf(ship),
                ))
                .id();
            let mut detail =
                |mesh: &Handle<Mesh>, paint: &Handle<StandardMaterial>, pos: Vec3, size: Vec3| {
                    commands.spawn((
                        Mesh3d(mesh.clone()),
                        MeshMaterial3d(paint.clone()),
                        Transform::from_translation(pos).with_scale(size),
                        ChildOf(section),
                    ));
                };
            for side in [-1., 1.] {
                for y in [1.98, 2.32] {
                    detail(
                        &cube,
                        &pale,
                        Vec3::new(side * 2.55, y, 0.),
                        Vec3::new(0.07, 0.07, 5.),
                    );
                }
                for z in [-1.25, 1.25] {
                    detail(
                        &cube,
                        &pale,
                        Vec3::new(side * 2.55, 1.95, z),
                        Vec3::new(0.09, 0.8, 0.10),
                    );
                }
            }
            match kind {
                DockModule::Reserve => {
                    detail(
                        &cube,
                        &iron,
                        Vec3::new(0., 1.70, 0.),
                        Vec3::new(3.4, 0.34, 3.6),
                    );
                    for z in [-0.85, 0.85] {
                        detail(
                            &cube,
                            &ivory,
                            Vec3::new(0., 1.90, z),
                            Vec3::new(3.1, 0.17, 1.5),
                        );
                        detail(
                            &cube,
                            &brass,
                            Vec3::new(0., 2.02, z),
                            Vec3::new(0.85, 0.12, 0.18),
                        );
                    }
                }
                DockModule::EngineRoom => {
                    detail(
                        &cube,
                        &steel,
                        Vec3::new(0., 1.93, 0.),
                        Vec3::new(3.5, 0.82, 3.7),
                    );
                    for x in [-0.82, 0.82] {
                        detail(
                            &drum,
                            &brass,
                            Vec3::new(x, 2.8, 0.4),
                            Vec3::new(1.04, 1.1, 1.15),
                        );
                        detail(
                            &drum,
                            &iron,
                            Vec3::new(x, 3.45, 0.4),
                            Vec3::new(1.17, 0.32, 1.3),
                        );
                    }
                    for z in [-1.45, -1.12, -0.79] {
                        detail(
                            &cube,
                            &iron,
                            Vec3::new(0., 2.37, z),
                            Vec3::new(2.8, 0.09, 0.16),
                        );
                    }
                }
                // The catapult and the missile launcher keep their own proportions
                // on a widened beam, so they stand on a section of their own.
                DockModule::Floatplane | DockModule::Missiles => {
                    let fitted = commands
                        .spawn((
                            SectionModel(kind, instance),
                            Unscaled,
                            Transform::default(),
                            Visibility::Hidden,
                            ChildOf(ship),
                        ))
                        .id();
                    crate::strike_craft::equip(&mut commands, fitted, kind, instance, &gear);
                }
                // The bombard keeps its proportions on a widened beam as the launcher
                // does: it is a gun, not a deck.
                DockModule::Bombard => {
                    let fitted = commands
                        .spawn((
                            SectionModel(kind, instance),
                            Unscaled,
                            Transform::default(),
                            Visibility::Hidden,
                            ChildOf(ship),
                        ))
                        .id();
                    crate::bombard::equip(
                        &mut commands,
                        fitted,
                        instance,
                        (&cube, &drum),
                        (&steel, &iron, &soot),
                    );
                }
                // Turrets stand on the gun stations.
                DockModule::Turret => {}
            }
        }
    }
    for rack in 0..DECK_RACKS {
        let base = commands
            .spawn((
                DeckRack(rack),
                Transform::from_xyz(0., 2.03, 0.),
                Visibility::Hidden,
                ChildOf(ship),
            ))
            .id();
        for lane in [-0.5, 0., 0.5] {
            commands.spawn((
                Mesh3d(drum.clone()),
                MeshMaterial3d(steel.clone()),
                Transform::from_xyz(lane, 0., 0.)
                    .with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2))
                    .with_scale(Vec3::new(0.43, 1.52, 0.43)),
                ChildOf(base),
            ));
        }
    }
    let house = meshes.add(crate::ordnance::cruiser_gunhouse());
    let main_tube = meshes.add(fittings::main_barrel());
    let ring = meshes.add(Cylinder::new(0.5, 1.).mesh().resolution(20));
    for station in Station::SLOTS {
        commands.spawn((
            Barbette(station),
            Mesh3d(ring.clone()),
            MeshMaterial3d(steel.clone()),
            Transform::default(),
            Visibility::Hidden,
            ChildOf(ship),
        ));
        let mount = commands
            .spawn((
                Turret(station),
                Transform::from_xyz(0., 1.72, 0.),
                Visibility::default(),
                ChildOf(ship),
            ))
            .id();
        for (mesh, at, size, tilt) in [
            (
                &drum,
                Vec3::new(0., 0.12, 0.),
                Vec3::new(3.05, 0.5, 3.05),
                0.,
            ),
            (
                &cube,
                Vec3::new(0., 0.42, -1.34),
                Vec3::new(2.3, 0.62, 0.34),
                -0.55,
            ),
        ] {
            commands.spawn((
                TurretArmour,
                Mesh3d(mesh.clone()),
                MeshMaterial3d(iron.clone()),
                Transform::from_translation(at)
                    .with_rotation(Quat::from_rotation_x(tilt))
                    .with_scale(size),
                Visibility::Hidden,
                ChildOf(mount),
            ));
        }
        for (mesh, paint, position, scale) in [
            (&drum, &iron, Vec3::ZERO, Vec3::new(2.7, 0.42, 2.7)),
            (&house, &gunmetal, Vec3::ZERO, Vec3::ONE),
            (
                &cube,
                &steel,
                Vec3::new(0.40, 1.36, 0.48),
                Vec3::new(0.83, 0.11, 0.66),
            ),
            (
                &cube,
                &iron,
                Vec3::new(0., 0.78, -1.10),
                Vec3::new(1.74, 0.52, 0.30),
            ),
            (
                &cube,
                &steel,
                Vec3::new(0., 0.98, 0.48),
                Vec3::new(3.1, 0.22, 0.32),
            ),
        ] {
            commands.spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(paint.clone()),
                Transform::from_translation(position).with_scale(scale),
                ChildOf(mount),
            ));
        }
        for tube in 0..TurretLayout::Quad.count() {
            commands.spawn((
                GunTubes { station, tube },
                Mesh3d(main_tube.clone()),
                MeshMaterial3d(gunmetal.clone()),
                Transform::from_xyz(0., 0.63, 0.),
                Visibility::Hidden,
                ChildOf(mount),
            ));
        }
    }

    // A model for every station any hull has room for, placed by `place_wing_guns`.
    let shielded = [1, 2, 3, 4].map(|barrels| meshes.add(fittings::shielded_mount(barrels)));
    let sponson = meshes.add(fittings::sponson());
    // Her side's own grey, for a casemate's collar and shutter.
    let side = materials.add(Color::srgb_u8(85, 112, 133));
    let pool = shipvivor_encounter::Secondaries::MOST_PER_SIDE
        + shipvivor_encounter::Gunhouses::MOST_PER_SIDE;
    for i in 0..pool * 2 {
        let wing = commands
            .spawn((
                WingPosition(i),
                Transform::default(),
                Visibility::Hidden,
                ChildOf(ship),
            ))
            .id();
        // A shielded mount of one barrel, or two, three or four side by side behind a
        // broader shield as more are fitted.
        let shield = commands
            .spawn((
                WingHouse {
                    gun: i,
                    turret: false,
                },
                Transform::default(),
                Visibility::Inherited,
                ChildOf(wing),
            ))
            .id();
        for (fitted, mesh) in (1..).zip(&shielded) {
            commands.spawn((
                WingBarrel {
                    barrels: fitted,
                    turret: false,
                },
                Mesh3d(mesh.clone()),
                MeshMaterial3d(gunmetal.clone()),
                Transform::default(),
                if fitted == 1 {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                },
                ChildOf(shield),
            ));
        }
        // A deck gun in a casemate: an armoured collar round a dark port in her side, the
        // gun that runs out of it, and the shutter hinged over it. Its frame faces out
        // of her side, so the port looks down -Z.
        let casemate = commands
            .spawn((
                WingCasemate(i),
                Transform::default(),
                Visibility::Hidden,
                ChildOf(wing),
            ))
            .id();
        for (paint, position, size) in [
            (&side, Vec3::new(0., 0., 0.08), Vec3::new(1.0, 0.64, 0.4)),
            (&iron, Vec3::new(0., 0., -0.1), Vec3::new(0.72, 0.44, 0.06)),
        ] {
            commands.spawn((
                Mesh3d(cube.clone()),
                MeshMaterial3d(paint.clone()),
                Transform::from_translation(position).with_scale(size),
                ChildOf(casemate),
            ));
        }
        let piece = commands
            .spawn((
                CasemateGun(i),
                Transform::default(),
                Visibility::Inherited,
                ChildOf(casemate),
            ))
            .id();
        for (mesh, paint, transform) in [
            (
                &drum,
                &gunmetal,
                Transform::from_xyz(0., 0., -0.55)
                    .with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2))
                    .with_scale(Vec3::new(0.13, 1.6, 0.13)),
            ),
            (
                &cube,
                &gunmetal,
                Transform::from_xyz(0., 0., 0.12).with_scale(Vec3::new(0.36, 0.3, 0.34)),
            ),
        ] {
            commands.spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(paint.clone()),
                transform,
                ChildOf(piece),
            ));
        }
        let hinge = commands
            .spawn((
                CasemateShutter(i),
                Transform::from_xyz(0., 0.24, -0.15),
                Visibility::Inherited,
                ChildOf(casemate),
            ))
            .id();
        commands.spawn((
            Mesh3d(cube.clone()),
            MeshMaterial3d(side.clone()),
            Transform::from_xyz(0., -0.24, 0.).with_scale(Vec3::new(0.8, 0.5, 0.05)),
            ChildOf(hinge),
        ));
        // On a broad hull it stands in a sponson out over her side. A gunhouse stands on
        // a barbette that raises it clear of her rail.
        for (sponson, mesh, paint) in [(true, &sponson, &plating), (false, &ring, &steel)] {
            commands.spawn((
                WingFooting { gun: i, sponson },
                Mesh3d(mesh.clone()),
                MeshMaterial3d(paint.clone()),
                Transform::default(),
                Visibility::Hidden,
                ChildOf(wing),
            ));
        }
        // Rebuilt as a gunhouse, the main battery's first turret drawn a size smaller to
        // fit the deck edge, its ring raised on its barbette. It is built four-inch, and
        // `place_wing_guns` draws it to the bore fitted.
        let scale = wing_house_scale(4);
        let gunhouse = commands
            .spawn((
                WingHouse {
                    gun: i,
                    turret: true,
                },
                Transform::from_xyz(0., WING_HOUSE_LIFT, 0.).with_scale(Vec3::splat(scale)),
                Visibility::Hidden,
                ChildOf(wing),
            ))
            .id();
        for (mesh, paint, position, size) in [
            (&drum, &iron, Vec3::ZERO, Vec3::new(2.7, 0.42, 2.7)),
            (&house, &gunmetal, Vec3::ZERO, Vec3::ONE),
            (
                &cube,
                &iron,
                Vec3::new(0., 0.78, -1.10),
                Vec3::new(1.74, 0.52, 0.30),
            ),
        ] {
            commands.spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(paint.clone()),
                Transform::from_translation(position).with_scale(size),
                ChildOf(gunhouse),
            ));
        }
        for (fitted, layout) in [
            (1, TurretLayout::Single),
            (2, TurretLayout::Twin),
            (3, TurretLayout::Triple),
            (4, TurretLayout::Quad),
        ] {
            for tube in 0..fitted {
                let tubes = commands
                    .spawn((
                        WingBarrel {
                            barrels: fitted,
                            turret: true,
                        },
                        Transform::from_xyz(layout.barrel_x(tube), 0.63, 0.),
                        Visibility::Hidden,
                        ChildOf(gunhouse),
                    ))
                    .id();
                for (depth, width, length, mat) in [
                    (-1.72, 0.43, 1.58, &steel),
                    (-2.95, 0.29, 2.15, &iron),
                    (-3.99, 0.34, 0.18, &pale),
                ] {
                    commands.spawn((
                        Mesh3d(drum.clone()),
                        MeshMaterial3d(mat.clone()),
                        Transform::from_xyz(0., 0., depth)
                            .with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2))
                            .with_scale(Vec3::new(width, length, width)),
                        ChildOf(tubes),
                    ));
                }
            }
        }
    }
    // A tub for every station any hull has room for, placed by `place_aa_guns`.
    for i in 0..AntiAir::MOST_MOUNTS {
        let tub = commands
            .spawn((
                AaPosition(i),
                Transform::default(),
                Visibility::Hidden,
                ChildOf(ship),
            ))
            .id();
        // The bridge wings carry their own pair. The others stand on a column raised
        // from the main deck to the same height.
        commands.spawn((
            AaColumn(i),
            Mesh3d(drum.clone()),
            MeshMaterial3d(steel.clone()),
            Transform::from_scale(Vec3::new(0.42, 1., 0.42)),
            Visibility::Hidden,
            ChildOf(tub),
        ));
        for (mesh, mat, at, scale) in [
            (&drum, &iron, AA_FLOOR - 0.04, Vec3::new(1.12, 0.08, 1.12)),
            (&drum, &pale, AA_FLOOR + 0.16, Vec3::new(1.1, 0.34, 1.1)),
        ] {
            commands.spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(mat.clone()),
                Transform::from_xyz(0., at, 0.).with_scale(scale),
                ChildOf(tub),
            ));
        }
        let train = commands
            .spawn((
                AaTrain(i),
                Transform::from_xyz(0., AA_FLOOR, 0.),
                Visibility::Inherited,
                ChildOf(tub),
            ))
            .id();
        for (mesh, mat, at, scale) in [
            (
                &drum,
                &iron,
                Vec3::new(0., 0.12, 0.),
                Vec3::new(0.5, 0.24, 0.5),
            ),
            (
                &cube,
                &steel,
                Vec3::new(0., 0.36, 0.08),
                Vec3::new(0.46, 0.3, 0.42),
            ),
            (
                &cube,
                &pale,
                Vec3::new(0., 0.5, -0.24),
                Vec3::new(0.78, 0.42, 0.05),
            ),
        ] {
            commands.spawn((
                AaGear { ciws: false },
                Mesh3d(mesh.clone()),
                MeshMaterial3d(mat.clone()),
                Transform::from_translation(at).with_scale(scale),
                ChildOf(train),
            ));
        }
        // The close-in weapon system's pedestal and the mount it trains on.
        for (mesh, mat, at, scale) in [
            (&drum, &iron, Vec3::new(0., 0.1, 0.), Vec3::new(0.62, 0.2, 0.62)),
            (&drum, &pale, Vec3::new(0., 0.3, 0.), Vec3::new(0.5, 0.22, 0.5)),
        ] {
            commands.spawn((
                AaGear { ciws: true },
                Mesh3d(mesh.clone()),
                MeshMaterial3d(mat.clone()),
                Transform::from_translation(at).with_scale(scale),
                Visibility::Hidden,
                ChildOf(train),
            ));
        }
        let cradle = commands
            .spawn((
                AaCradle(i),
                Transform::from_xyz(0., 0.46, 0.).with_rotation(Quat::from_rotation_x(0.5)),
                Visibility::Inherited,
                ChildOf(train),
            ))
            .id();
        commands.spawn((
            Mesh3d(cube.clone()),
            MeshMaterial3d(iron.clone()),
            Transform::from_xyz(0., 0., 0.02).with_scale(Vec3::new(0.34, 0.2, 0.5)),
            ChildOf(cradle),
        ));
        // Two barrels side by side, each with a flash hider at the muzzle.
        for side in [-0.11, 0.11] {
            for (z, width, length, mat) in
                [(-0.68, 0.075, 1.05, &steel), (-1.22, 0.11, 0.12, &iron)]
            {
                commands.spawn((
                    AaGear { ciws: false },
                    Mesh3d(drum.clone()),
                    MeshMaterial3d(mat.clone()),
                    Transform::from_xyz(side, 0.02, z)
                        .with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2))
                        .with_scale(Vec3::new(width, length, width)),
                    ChildOf(cradle),
                ));
            }
        }
        ciws_gun(&mut commands, cradle, i, (&drum, &cube, &dome), (&ivory, &pale, &iron, &steel), &flare);
    }
    for (index, gate) in course.gates().iter().enumerate() {
        for (p, color) in gate.buoys().into_iter().zip([&red, &green]) {
            let base = commands
                .spawn((
                    Buoy,
                    Visibility::Hidden,
                    Transform::from_xyz(p.x, 0.62, p.y),
                ))
                .id();
            for (size, height, material) in [
                (Vec3::new(2.1, 1.05, 2.1), 0., color),
                (Vec3::new(0.75, 1.65, 0.75), 1., &ivory),
                (Vec3::new(1.0, 0.55, 1.0), 2.1, color),
            ] {
                commands.spawn((
                    Mesh3d(drum.clone()),
                    MeshMaterial3d(material.clone()),
                    Transform::from_xyz(0., height, 0.).with_scale(size),
                    ChildOf(base),
                ));
            }
            commands.spawn((
                Signal(index),
                Visibility::Hidden,
                Mesh3d(cube.clone()),
                MeshMaterial3d(brass.clone()),
                Transform::from_xyz(0., 3.85, 0.)
                    .with_scale(Vec3::splat(1.35))
                    .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_4)),
                ChildOf(base),
            ));
        }
    }

    let horizon = commands
        .spawn((Horizon, Transform::default(), Visibility::default()))
        .id();
    let rock_style = materials.add(StandardMaterial {
        unlit: true,
        ..default()
    });
    commands.spawn((
        Mesh3d(meshes.add(distant_shore())),
        Transform::from_scale(Vec3::splat(5.2)),
        MeshMaterial3d(rock_style),
        ChildOf(horizon),
    ));
    commands.spawn((
        DirectionalLight {
            illuminance: 9500.0,
            color: Color::srgb(1., 0.87, 0.72),
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(51., 36., -84.).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

// A flat-shaded mesh lets a whole hull or sea tile use a single material.
#[derive(Default)]
pub(crate) struct Facets {
    positions: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
}

impl Facets {
    pub(crate) fn triangle(&mut self, vertices: [Vec3; 3], color: Color) {
        self.triangle_colors(vertices, [color; 3]);
    }

    pub(crate) fn triangle_colors(&mut self, vertices: [Vec3; 3], colors: [Color; 3]) {
        self.positions.extend(vertices.map(|p| p.to_array()));
        self.colors
            .extend(colors.map(|color| color.to_linear().to_f32_array()));
    }

    pub(crate) fn quad(&mut self, [a, b, c, d]: [Vec3; 4], color: Color) {
        self.triangle([a, b, c], color);
        self.triangle([a, c, d], color);
    }

    // A circular section may run along any axis, for rollers, winches and hollow muzzles.
    pub(crate) fn tube(
        &mut self,
        from: Vec3,
        to: Vec3,
        radius: f32,
        end_radius: f32,
        color: Color,
    ) {
        let direction = (to - from).normalize();
        let u = direction.any_orthonormal_vector();
        let v = direction.cross(u);
        let ring = |i: usize| {
            let (s, c) = (i as f32 * std::f32::consts::TAU / 12.).sin_cos();
            u * c + v * s
        };
        for i in 0..12 {
            let (p, q) = (ring(i), ring(i + 1));
            self.quad(
                [
                    from + p * radius,
                    from + q * radius,
                    to + q * end_radius,
                    to + p * end_radius,
                ],
                color,
            );
            self.triangle([to, to + p * end_radius, to + q * end_radius], color);
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.positions.is_empty()
    }

    pub(crate) fn finish(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
        .with_computed_flat_normals()
    }
}

pub(crate) fn hull_mesh() -> Mesh {
    crate::models::authored("hull/stock", || hull_mesh_code())
}

fn hull_mesh_code() -> Mesh {
    extended_hull_mesh(Hull::CRUISER, Form::Stock)
}

// Two distant headlands give a stable bearing reference when the player pans.
fn distant_shore() -> Mesh {
    let mut mesh = Facets::default();
    for (radius, shift, distant) in [(660., 1.4, true), (427., 0., false)] {
        let ridge = |i: usize| {
            let t = std::f32::consts::TAU * (i % 300) as f32 / 300.;
            let a = t + shift;
            let profile = 0.52 * (3. * a + 0.6).cos() + 0.48 * (5. * a - 1.3).cos() + 0.10;
            let h = (profile * if distant { 103. } else { 71. }
                + 6. * (29. * a).sin()
                + 3. * (53. * a).cos())
            .max(0.);
            let ray = Vec3::new(t.sin(), 0., -t.cos());
            let foot = ray * (radius + 7. * (9. * a).sin()) - Vec3::Y;
            let shoulder =
                ray * (radius + 10. + 0.14 * h) + Vec3::Y * (h * (0.22 + 0.14 * (14. * a).sin()));
            let peak = ray * (radius + 24. + 0.42 * h) + Vec3::Y * h;
            let snow_height =
                if distant { 42. } else { 47. } + 9. * (25. * a).sin() + 4. * (69. * a).cos();
            let t = ((snow_height - shoulder.y) / (peak.y - shoulder.y).max(0.01)).clamp(0., 1.);
            let snowline = shoulder.lerp(peak, t);
            (foot, shoulder, snowline, peak)
        };
        for i in 0..300 {
            let (a, b, c, d) = ridge(i);
            let (e, f, g, h) = ridge(i + 1);
            if d.y == 0. && h.y == 0. {
                continue;
            }
            let light = (0.5 + 0.09 * (d.y - h.y)).clamp(0., 1.);
            let tones = |dark: [u8; 3], bright: [u8; 3]| {
                let color = std::array::from_fn::<_, 3, _>(|j| {
                    f32::from(dark[j]).lerp(f32::from(bright[j]), light) as u8
                });
                Color::srgb_u8(color[0], color[1], color[2])
            };
            let stone = if distant {
                tones([96, 114, 131], [154, 160, 160])
            } else {
                tones([59, 78, 91], [118, 127, 127])
            };
            let base = if distant {
                stone
            } else {
                tones([47, 70, 76], [88, 105, 96])
            };
            let cap = tones([143, 165, 183], [233, 227, 209]);
            for (left, right, up, upper, paint) in
                [(a, e, b, f, base), (b, f, c, g, stone), (c, g, d, h, cap)]
            {
                mesh.triangle([left, right, up], paint);
                mesh.triangle([right, upper, up], paint);
            }
        }
    }
    mesh.finish()
}

pub fn place_ship(
    berthing: Res<crate::dockyard::Berthing>,
    run: Res<Campaign>,
    helm: Res<PlayerHelm>,
    sea: Res<Sea>,
    mut ship: Single<&mut Transform, With<Ship>>,
) {
    // The destroyer's line rides lower in the water, everything aboard with her.
    let sink = Form::of_run(&run).sink();
    if matches!(run.screen(), crate::state::Screen::Drydock(_)) {
        **ship = berthing.ship_pose(run.ship.design().length());
    } else {
        let heel = helm.rudder * (helm.speed / Helm::FULL_AHEAD) * 0.055;
        **ship = sea.float(helm.position, helm.heading, &run.hull_shape());
        ship.rotate_local_z(heel);
    }
    let down = ship.rotation * Vec3::NEG_Y * sink;
    ship.translation += down;
}

pub fn place_horizon(helm: Res<PlayerHelm>, mut horizon: Single<&mut Transform, With<Horizon>>) {
    horizon.translation = Vec3::new(helm.position.x, 0., helm.position.y);
}

pub fn signals(
    course: Res<TrialCourse>,
    run: Res<Campaign>,
    mut lamps: Query<(&Signal, &mut Visibility), Without<Buoy>>,
    mut buoys: Query<&mut Visibility, With<Buoy>>,
) {
    let trial = run.mode == crate::state::Mode::Trial;
    for mut visible in &mut buoys {
        visible.set_if_neq(if trial {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    for (signal, mut lamp) in &mut lamps {
        lamp.set_if_neq(if trial && signal.0 == course.active() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

/// Buoys ride whatever water passes under them.
pub fn float_buoys(sea: Res<Sea>, mut buoys: Query<&mut Transform, With<Buoy>>) {
    for mut place in &mut buoys {
        place.translation.y = 0.62 + sea.height(place.translation.xz());
    }
}
