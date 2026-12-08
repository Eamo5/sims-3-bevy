//! City hall's protests, as the game's `CityHall` has them: at ten on a Saturday or Sunday
//! morning (`kTimeForProtestCheck`, `kDaysCanProtest`), one time in five (`kChanceOfProtest`), a
//! protest starts outside city hall for two hours (`kProtestDuration`), all its picket signs the
//! one picture (one of the game's fifteen, `mPicketSignFileNames`). Up to three of the town's
//! Sims (`kProtesterLimit`) come to protest, gathered in front (its gathering slot, from there
//! up to six metres out in a 45° cone, `kMaxProtestRadius`, `kProtestRouteConeAngle`) facing it,
//! with the game's `CityHallProtest`: the sign pulled out, raised, waved, a fist shaken, put
//! away at the end. Passers-by stop to see it (`ReactToProtest`), each as their traits take it:
//! a sigh from the Good, a boo from the Grumpy, Hot-Headed, Mean-Spirited or humourless, the
//! Evil and Party Animals delighted, the Snob's head turned... else a cheer or a boo. While it's
//! on, city hall's menu has "Join Protest" for the household: off there, protesting with the rest
//! till it's over (fun, as the game's `Fun=10`), then home.

use bevy::prelude::*;
use rand::Rng;

use crate::PlayMode;
use crate::anim::{ActionClip, ClipLibrary};
use crate::interact::{ActionKind, ActionQueue};
use crate::life::Trait;
use crate::nav::{Floor, PathFollow, Waypoint};
use crate::sim::{Age, Pose, Sim, SimAnim};

pub struct ProtestsPlugin;

impl Plugin for ProtestsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Protest>()
            .add_systems(Update, (schedule, recruit, protesters, joined, onlookers, sign_pictures, protest_test).chain().after(crate::interact::run_actions).run_if(in_state(PlayMode::Live)));
    }
}

/// The game's words (`CityHall:JoinProtest`, `CityHall:Protest`).
pub const JOIN: &str = "Join Protest";

/// The tuning: how long (hours), how many may protest, the chance (one in five) at the hour
/// it's checked, how far out from the gathering spot and in how wide a cone (degrees), and how
/// far apart they keep.
const HOURS: f64 = 2.0;
const PROTESTERS: usize = 3;
const CHANCE: f64 = 0.2;
const CHECK_HOUR: f32 = 10.0;
const RADIUS: (f32, f32) = (1.5, 6.0);
const CONE: f32 = 45.0;
const SPACING: f32 = 0.9;
/// Passers-by about at once, and how often another comes by (game minutes).
const ONLOOKERS: usize = 2;
const ONLOOKER_EVERY: (f64, f64) = (8.0, 20.0);

/// `CityHallProtest`'s clips: the sign pulled out, the loops, the sign put away.
const PULL_OUT: &str = "a_protest_pull_out_sign_x";
const LOOPS: &[&str] = &["a_protest_loop1_raiseSign_x", "a_protest_loop2_shakeFist_x", "a_protest_loop3_waveSign_x"];
const PUT_AWAY: &str = "a_protest_put_away_sign_x";
const IDLE: &[&str] = &["a_idle_neutral_loop_"];

/// City hall's protest, while there's one on (the game's `IsProtestActive`), and the day it was
/// last checked for.
#[derive(Resource, Default)]
pub struct Protest {
    pub on: Option<Gathering>,
    checked: Option<u32>,
    next_onlooker: f64,
}

/// A protest: till when (game minute), its signs' picture, where it gathers and the way that
/// faces (out from city hall), and city hall's lot.
#[derive(Clone, Debug)]
pub struct Gathering {
    pub until: f64,
    pub sign: usize,
    pub at: Vec2,
    pub facing: Vec2,
    pub lot: usize,
}

/// One protesting: where they stand, how far along, till when that lasts, and whether it's one
/// of the household (off at city hall as at a rabbit hole) or one of the town's.
#[derive(Component, Clone, Copy, Debug)]
pub struct Protester {
    pub spot: Vec2,
    pub stage: Stage,
    until: f64,
    member: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Coming,
    Protesting,
    PuttingAway,
    Leaving,
}

/// One stopped to see it: on the way, reacting (till when), on their way off (to where).
#[derive(Component, Clone, Copy, Debug)]
pub struct Onlooker {
    stage: u8,
    until: f64,
    off: Vec2,
}

/// City hall's errand for joining it, as a rabbit hole's activity (fun, the game's `Fun=10`;
/// its time made the protest's).
pub const PROTEST_TASK: usize = 992;
pub static PROTEST_ACT: crate::rabbitholes::Activity = crate::rabbitholes::Activity {
    name: "Protest",
    minutes: HOURS as f32 * 60.0,
    cost: 0,
    per_hour: [-4.0, -4.0, -2.0, 0.0, 0.0, 10.0],
    skill: None,
    open: 0.0,
    close: 24.0,
};

/// City hall's gathering spot (its rabbit hole's slot) and the way it faces.
pub fn city_hall(world: &crate::loading::WorldInfo) -> Option<(usize, Vec2, Vec2)> {
    world.buildings.iter().find_map(|(lot, b)| {
        b.objects.iter().find_map(|o| {
            let class = o.script.split("RabbitHoles.").nth(1)?;
            if !(class.starts_with("CityHall") || class.starts_with("ComboCityhall")) {
                return None;
            }
            let g = o.gather?;
            Some((*lot, Vec2::new(g[0], g[1]), Vec2::new(g[2], g[3]).normalize_or(Vec2::Y)))
        })
    })
}

/// Whether a protest's checked for then: ten on a Saturday or Sunday morning.
pub fn check_time(weekday: usize, hour: f32) -> bool {
    weekday >= 5 && hour >= CHECK_HOUR
}

/// Where one protests: out from the gathering spot, in the cone, clear of the others.
pub fn protest_spot(at: Vec2, facing: Vec2, taken: &[Vec2], rng: &mut impl Rng) -> Vec2 {
    let half = (CONE * 0.5).to_radians();
    for _ in 0..32 {
        let p = at + Vec2::from_angle(rng.random_range(-half..half)).rotate(facing) * rng.random_range(RADIUS.0..RADIUS.1);
        if taken.iter().all(|t| t.distance(p) >= SPACING) {
            return p;
        }
    }
    at + facing * RADIUS.1
}

/// Turned to face a point.
fn facing(from: Vec2, to: Vec2) -> Quat {
    let d = to - from;
    Quat::from_rotation_y(d.x.atan2(d.y))
}

/// What a passer-by makes of it (`ReactToProtest`): one of what their traits have, else a cheer
/// or a boo.
pub fn reaction(traits: &[Trait], rng: &mut impl Rng) -> &'static str {
    let has = |t: &[Trait]| traits.iter().any(|x| t.contains(x));
    let mut list = Vec::new();
    for (ts, clip) in [
        (&[Trait::Absentminded][..], "a_trait_absentminded_x"),
        (&[Trait::Childish], "a_trait_childish_x"),
        (&[Trait::Coward], "a_trait_coward3_x"),
        (&[Trait::Evil], "a_trait_evil_x"),
        (&[Trait::Excitable], "a_trait_excitable2_x"),
        (&[Trait::Good], "a_react_annoyed_sigh_standing_x"),
        (&[Trait::GoodSenseOfHumor], "a_trait_humorous_x"),
        (&[Trait::Grumpy, Trait::HotHeaded, Trait::MeanSpirited, Trait::NoSenseOfHumor], "a_react_boo02_standing_x"),
        (&[Trait::Insane], "a_trait_insane_argue_x"),
        (&[Trait::OverEmotional], "a_trait_crybaby2_x"),
        (&[Trait::PartyAnimal], "a_trait_partyAnimal_x"),
        (&[Trait::Snob], "a_snobby_reaction_headTurn_slow_x"),
    ] {
        if has(ts) {
            list.push(clip);
        }
    }
    if !list.is_empty() {
        return list[rng.random_range(0..list.len())];
    }
    if rng.random_bool(0.5) { "a_react_cheer_x" } else { "a_react_boo_standing_x" }
}

/// Who may protest or stop to see it: teens and older.
fn old_enough(age: Age) -> bool {
    age == Age::Teen || age.is_grown()
}

/// City hall's menu entry while a protest's on.
pub fn menu(lot: usize, protest: &Protest, now: f64, age: Age) -> Option<String> {
    protest.on.as_ref().filter(|g| g.lot == lot && now < g.until && old_enough(age)).map(|_| JOIN.to_string())
}

/// A protest started there and then, till two hours on.
fn start(protest: &mut Protest, world: &crate::loading::WorldInfo, now: f64, rng: &mut impl Rng) -> bool {
    let Some((lot, at, facing)) = city_hall(world) else { return false };
    let sign = rng.random_range(0..s3formats::model::PICKET_SIGNS.len());
    protest.on = Some(Gathering { until: now + HOURS * 60.0, sign, at, facing, lot });
    protest.next_onlooker = now + 10.0;
    info!("protests: a protest at city hall till {:.0} ({}), gathered at {at} facing {facing}", now + HOURS * 60.0, s3formats::model::PICKET_SIGNS[sign]);
    true
}

/// Checked for at ten on weekend mornings; over after its two hours.
fn schedule(clock: Res<crate::clock::GameClock>, world: Res<crate::loading::CurrentWorld>, mut protest: ResMut<Protest>) {
    let now = clock.minutes;
    if protest.on.as_ref().is_some_and(|g| now >= g.until) {
        protest.on = None;
        info!("protests: the protest at city hall is over");
    }
    let day = clock.day();
    if protest.checked == Some(day) || !check_time(clock.weekday(), clock.hour_f()) {
        return;
    }
    protest.checked = Some(day);
    let mut rng = rand::rng();
    if protest.on.is_none() && rng.random_bool(CHANCE) {
        start(&mut protest, &world.data, now, &mut rng);
    }
}

fn ground(world: &crate::loading::WorldInfo, p: Vec2) -> Vec3 {
    Vec3::new(p.x, world.heightmap.sample(p.x, p.y), p.y)
}

/// One of the town's come over (not one of those strolling past the house): gone again after.
#[derive(Component)]
pub struct FromTown;

type Townies<'w, 's> = Query<'w, 's, (Entity, &'static Sim, &'static crate::town::Townie, &'static mut Transform, &'static mut Floor), (Without<Protester>, Without<Onlooker>)>;

/// Someone to come: one of the town's not out strolling, else another of the town's (a body of
/// their own, gone again after), at `from` facing `to`, on their way there.
fn someone(commands: &mut Commands, townies: &mut Townies, world: &crate::loading::WorldInfo, from: Vec2, to: Vec2, rng: &mut impl Rng) -> (Entity, String) {
    let at = Transform::from_translation(ground(world, from)).with_rotation(facing(from, to));
    let mut pf = PathFollow::new(vec![Waypoint { p: to, level: 1, climb: None, spiral: None }]);
    pf.speed = rng.random_range(1.3..1.7);
    let free: Vec<Entity> = townies.iter().filter(|t| !t.2.walking && old_enough(t.1.age)).map(|t| t.0).collect();
    if let Some(&e) = free.get(rng.random_range(0..free.len().max(1)))
        && let Ok((_, sim, _, mut tf, mut floor)) = townies.get_mut(e)
    {
        *tf = at;
        floor.0 = 1;
        commands
            .entity(e)
            .remove::<(crate::town::Townie, crate::interact::AutonomyTimer, PathFollow)>()
            .insert((pf, Visibility::Inherited))
            .insert_if_new(ActionQueue::default());
        return (e, sim.full_name());
    }
    let age = [Age::Teen, Age::YoungAdult, Age::YoungAdult, Age::Adult, Age::Adult, Age::Elder][rng.random_range(0..6)];
    let last = crate::sim::random_last_name(rng);
    let sim = crate::sim::random_sim(rng, &last, None, age);
    let name = sim.full_name();
    let e = commands
        .spawn((
            at,
            Visibility::default(),
            sim,
            SimAnim::default(),
            crate::anim::ClipPlayer::default(),
            crate::aging::NeedsNewBody,
            Floor(1),
            ActionQueue::default(),
            pf,
            FromTown,
            DespawnOnExit(crate::AppState::InGame),
        ))
        .with_children(|c| {
            c.spawn((Transform::default(), Visibility::default()));
        })
        .id();
    (e, name)
}

/// Done and gone: back about town, or home for one come from elsewhere.
fn gone(commands: &mut Commands, e: Entity, from_town: bool, now: f64, rng: &mut impl Rng) {
    if from_town {
        commands.entity(e).try_despawn();
        return;
    }
    commands
        .entity(e)
        .remove::<(Protester, Onlooker, PathFollow, ActionClip)>()
        .insert((crate::town::Townie { next_walk: now + rng.random_range(60.0..180.0), walking: false }, Visibility::Hidden));
}

/// The town's Sims come to protest, till there are three.
#[allow(clippy::type_complexity)]
fn recruit(
    mut commands: Commands,
    clock: Res<crate::clock::GameClock>,
    world: Res<crate::loading::CurrentWorld>,
    protest: Res<Protest>,
    mut townies: Townies,
    protesters: Query<&Protester>,
    mut next: Local<f64>,
) {
    let Some(g) = &protest.on else { return };
    let now = clock.minutes;
    let standing: Vec<Vec2> = protesters.iter().filter(|p| matches!(p.stage, Stage::Coming | Stage::Protesting)).map(|p| p.spot).collect();
    // (Not in the last half hour, nor all at once.)
    if standing.len() >= PROTESTERS || now < *next || g.until - now < 30.0 {
        return;
    }
    let mut rng = rand::rng();
    *next = now + rng.random_range(3.0..12.0);
    let spot = protest_spot(g.at, g.facing, &standing, &mut rng);
    let from = g.at + g.facing * 16.0 + g.facing.perp() * rng.random_range(-6.0..6.0);
    let (e, name) = someone(&mut commands, &mut townies, &world.data, from, spot, &mut rng);
    commands.entity(e).insert(Protester { spot, stage: Stage::Coming, until: 0.0, member: false });
    info!("protests: {name} comes to protest");
}

fn clip_minutes(lib: &mut ClipLibrary, data: &crate::baked::Baked, name: &str) -> f64 {
    lib.get(data, name).map_or(3.0, |c| c.duration as f64).max(1.0)
}

/// The town's protesters: there, the sign out and up, till it's over; the sign put away; off
/// again, back about town.
#[allow(clippy::type_complexity)]
fn protesters(
    mut commands: Commands,
    clock: Res<crate::clock::GameClock>,
    world: Res<crate::loading::CurrentWorld>,
    protest: Res<Protest>,
    data: Res<crate::baked::Baked>,
    mut lib: ResMut<ClipLibrary>,
    mut sims: Query<(Entity, &mut Protester, &mut Transform, &mut SimAnim, Option<&PathFollow>, Has<FromTown>), Without<crate::rabbitholes::AtRabbitHole>>,
) {
    let now = clock.minutes;
    let mut rng = rand::rng();
    for (e, mut p, mut tf, mut anim, path, from_town) in &mut sims {
        if p.member {
            // (Home again from city hall.)
            commands.entity(e).remove::<Protester>();
            continue;
        }
        let over = protest.on.as_ref().is_none_or(|g| now >= g.until);
        let arrived = path.is_none_or(|f| f.done);
        match p.stage {
            Stage::Coming if over => p.stage = Stage::PuttingAway,
            Stage::Coming if arrived => {
                let Some(g) = &protest.on else { continue };
                tf.rotation = facing(p.spot, g.at);
                anim.pose = Pose::Stand;
                commands.entity(e).remove::<PathFollow>().insert(ActionClip::steps(PULL_OUT, &[], LOOPS));
                p.stage = Stage::Protesting;
            }
            Stage::Protesting if over => {
                commands.entity(e).insert(ActionClip::new(Some(PUT_AWAY), IDLE));
                p.until = now + clip_minutes(&mut lib, &data, PUT_AWAY);
                p.stage = Stage::PuttingAway;
            }
            Stage::PuttingAway if now >= p.until => {
                let Some(fwd) = protest.on.as_ref().map(|g| g.facing).or_else(|| crate::protests::city_hall(&world.data).map(|c| c.2)) else { continue };
                let off = p.spot + fwd * 16.0 + fwd.perp() * rng.random_range(-8.0..8.0);
                let mut pf = PathFollow::new(vec![Waypoint { p: off, level: 1, climb: None, spiral: None }]);
                pf.speed = rng.random_range(1.3..1.7);
                commands.entity(e).remove::<ActionClip>().insert(pf);
                p.stage = Stage::Leaving;
            }
            Stage::Leaving if arrived => {
                anim.pose = Pose::Stand;
                gone(&mut commands, e, from_town, now, &mut rng);
            }
            _ => {}
        }
    }
}

/// The household's, joined from city hall's menu: there after the drive, protesting with the
/// rest till it's over (or they've to be off home), out of sight on the drive home.
#[allow(clippy::type_complexity)]
fn joined(
    mut commands: Commands,
    clock: Res<crate::clock::GameClock>,
    world: Res<crate::loading::CurrentWorld>,
    protest: Res<Protest>,
    data: Res<crate::baked::Baked>,
    mut lib: ResMut<ClipLibrary>,
    mut sims: Query<(Entity, &Sim, &mut crate::rabbitholes::AtRabbitHole, Option<&mut Protester>, &mut Transform, &mut Visibility, &mut Floor, &mut SimAnim)>,
    others: Query<&Protester, Without<crate::rabbitholes::AtRabbitHole>>,
) {
    let now = clock.minutes;
    let mut rng = rand::rng();
    let mut taken: Vec<Vec2> = others.iter().filter(|p| matches!(p.stage, Stage::Coming | Stage::Protesting)).map(|p| p.spot).collect();
    for (e, sim, mut at, p, mut tf, mut vis, mut floor, mut anim) in &mut sims {
        if !std::ptr::eq(at.activity, &PROTEST_ACT) {
            continue;
        }
        let over = protest.on.as_ref().is_none_or(|g| now >= g.until);
        let Some(mut p) = p else {
            // (Off there: till it's over, and the drive home.)
            let end = protest.on.as_ref().map_or(at.inside_from, |g| g.until.max(at.inside_from + 5.0));
            at.until = end + crate::rabbitholes::DRIVE_MINUTES;
            commands.entity(e).insert(Protester { spot: Vec2::ZERO, stage: Stage::Coming, until: 0.0, member: true });
            continue;
        };
        let leaving = over || now >= at.until - crate::rabbitholes::DRIVE_MINUTES;
        match p.stage {
            Stage::Coming if leaving => p.stage = Stage::Leaving,
            Stage::Coming if now >= at.inside_from => {
                let Some(g) = &protest.on else { continue };
                p.spot = protest_spot(g.at, g.facing, &taken, &mut rng);
                taken.push(p.spot);
                tf.translation = ground(&world.data, p.spot);
                tf.rotation = facing(p.spot, g.at);
                floor.0 = 1;
                anim.pose = Pose::Stand;
                *vis = Visibility::Inherited;
                commands.entity(e).insert(ActionClip::steps(PULL_OUT, &[], LOOPS));
                p.stage = Stage::Protesting;
                info!("protests: {} joins the protest at city hall", sim.full_name());
            }
            Stage::Protesting if leaving => {
                commands.entity(e).insert(ActionClip::new(Some(PUT_AWAY), IDLE));
                p.until = now + clip_minutes(&mut lib, &data, PUT_AWAY);
                p.stage = Stage::PuttingAway;
            }
            Stage::PuttingAway if now >= p.until => {
                commands.entity(e).remove::<ActionClip>();
                *vis = Visibility::Hidden;
                p.stage = Stage::Leaving;
            }
            _ => {}
        }
    }
}

/// Passers-by stop to see it, react as they take it, and go on their way.
#[allow(clippy::type_complexity)]
fn onlookers(
    mut commands: Commands,
    clock: Res<crate::clock::GameClock>,
    world: Res<crate::loading::CurrentWorld>,
    mut protest: ResMut<Protest>,
    data: Res<crate::baked::Baked>,
    mut lib: ResMut<ClipLibrary>,
    mut townies: Townies,
    protesters: Query<(&Protester, &Transform), Without<crate::town::Townie>>,
    mut lookers: Query<(Entity, &Sim, &mut Onlooker, &mut Transform, &mut SimAnim, Option<&PathFollow>, Has<FromTown>), (Without<Protester>, Without<crate::town::Townie>)>,
) {
    let now = clock.minutes;
    let mut rng = rand::rng();
    let shown: Vec<Vec3> = protesters.iter().filter(|(p, _)| p.stage == Stage::Protesting).map(|(_, t)| t.translation).collect();
    for (e, sim, mut o, mut tf, mut anim, path, from_town) in &mut lookers {
        let arrived = path.is_none_or(|f| f.done);
        match o.stage {
            0 if arrived => {
                // (Turned to one of them, and their reaction.)
                if let Some(to) = shown.get(rng.random_range(0..shown.len().max(1))) {
                    tf.rotation = facing(tf.translation.xz(), to.xz());
                }
                anim.pose = Pose::Stand;
                let clip = reaction(&sim.traits, &mut rng);
                o.until = now + clip_minutes(&mut lib, &data, clip) + 2.0;
                o.stage = 1;
                commands.entity(e).remove::<PathFollow>().insert(ActionClip::new(Some(clip), IDLE));
                info!("protests: {} reacts to the protest ({clip})", sim.first);
            }
            1 if now >= o.until => {
                let mut pf = PathFollow::new(vec![Waypoint { p: o.off, level: 1, climb: None, spiral: None }]);
                pf.speed = rng.random_range(1.3..1.7);
                commands.entity(e).remove::<ActionClip>().insert(pf);
                o.stage = 2;
            }
            2 if arrived => {
                anim.pose = Pose::Stand;
                gone(&mut commands, e, from_town, now, &mut rng);
            }
            _ => {}
        }
    }
    let Some(g) = protest.on.clone() else { return };
    if shown.is_empty() || lookers.iter().count() >= ONLOOKERS || now < protest.next_onlooker || g.until - now < 10.0 {
        return;
    }
    protest.next_onlooker = now + rng.random_range(ONLOOKER_EVERY.0..ONLOOKER_EVERY.1);
    // (Along the front of it, from one side to the other, stopping off to the side of the cone.)
    let way = if rng.random_bool(0.5) { 1.0 } else { -1.0 };
    let across = g.facing.perp() * way;
    let out = g.facing * rng.random_range(2.0..6.0);
    let from = g.at + out - across * 18.0;
    let stand = g.at + out - across * rng.random_range(4.5..6.5);
    let off = g.at + out + across * 18.0;
    let (e, name) = someone(&mut commands, &mut townies, &world.data, from, stand, &mut rng);
    commands.entity(e).insert(Onlooker { stage: 0, until: 0.0, off });
    debug!("protests: {name} comes by the protest");
}

/// The protesters' signs, the protest's picture on them (the sign's material state).
fn sign_pictures(
    protest: Res<Protest>,
    sims: Query<Entity, (With<Protester>, With<crate::props::HeldProps>)>,
    kids: Query<&Children>,
    mut parts: Query<(&mut crate::grime::MaterialStates, &mut MeshMaterial3d<StandardMaterial>)>,
) {
    let Some(g) = &protest.on else { return };
    let want = s3formats::model::state_hash(s3formats::model::PICKET_SIGNS[g.sign]);
    for e in &sims {
        for part in kids.iter_descendants(e) {
            let Ok((mut states, mut mat)) = parts.get_mut(part) else { continue };
            if states.shown == want {
                continue;
            }
            let Some(h) = states.states.iter().find(|s| s.0 == want).map(|s| s.1.clone()) else { continue };
            if states.shown == 0 {
                states.own = Some(mat.0.clone());
            }
            mat.0 = h;
            states.shown = want;
        }
    }
}

/// `PROTEST=1` (tests): a protest at city hall started there and then; `PROTEST=join`, the
/// selected Sim off to join it too; `PROTEST_CAM=1`, the camera on it.
#[allow(clippy::type_complexity)]
fn protest_test(
    time: Res<Time>,
    clock: Res<crate::clock::GameClock>,
    world: Res<crate::loading::CurrentWorld>,
    mut protest: ResMut<Protest>,
    mut sims: Query<&mut ActionQueue, With<crate::sim::Selected>>,
    mut cams: Query<&mut crate::camera::SimsCamera>,
    protesters: Query<Entity, With<Protester>>,
    mut stage: Local<u8>,
) {
    let Ok(v) = std::env::var("PROTEST") else { return };
    if *stage == 0 && time.elapsed_secs() > 8.0 {
        *stage = 1;
        if !start(&mut protest, &world.data, clock.minutes, &mut rand::rng()) {
            warn!("protest test: no city hall to protest at");
            return;
        }
        if v == "join"
            && let Some(g) = &protest.on
            && let Ok(mut q) = sims.single_mut()
        {
            q.push_player(crate::interact::Action::new(JOIN, ActionKind::Visit { lot: g.lot, activity: PROTEST_TASK }, false));
            info!("protest test: the selected Sim off to join it");
        }
    }
    // (The camera after the first to come, from city hall's side, the signs seen.)
    if *stage == 1
        && std::env::var_os("PROTEST_CAM").is_some()
        && let (Some(g), Some(e), Ok(mut cam)) = (&protest.on, protesters.iter().next(), cams.single_mut())
    {
        *stage = 2;
        cam.follow(e);
        cam.distance = 11.0;
        cam.pitch = 0.4;
        cam.yaw = (-g.facing.x).atan2(-g.facing.y) + 0.4;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protests_are_checked_for_at_ten_on_weekend_mornings() {
        assert!(check_time(5, 10.0) && check_time(6, 10.5));
        assert!(!check_time(5, 9.9), "not before ten");
        assert!(!check_time(0, 10.0) && !check_time(4, 12.0), "not on weekdays");
    }

    #[test]
    fn protesters_stand_out_in_front_in_the_cone_apart() {
        let mut rng = rand::rng();
        let (at, fwd) = (Vec2::new(100.0, 50.0), Vec2::new(-1.0, 0.0));
        let mut taken = Vec::new();
        for _ in 0..3 {
            let p = protest_spot(at, fwd, &taken, &mut rng);
            let d = p - at;
            assert!(d.length() <= RADIUS.1 + 1e-3 && d.length() >= RADIUS.0 - 1e-3, "{p}");
            assert!(d.normalize().angle_to(fwd).abs() <= (CONE * 0.5).to_radians() + 1e-3, "in the cone: {p}");
            assert!(taken.iter().all(|t: &Vec2| t.distance(p) >= SPACING), "apart");
            taken.push(p);
        }
    }

    #[test]
    fn passers_by_react_as_their_traits_take_it() {
        let mut rng = rand::rng();
        assert_eq!(reaction(&[Trait::Snob], &mut rng), "a_snobby_reaction_headTurn_slow_x");
        assert_eq!(reaction(&[Trait::Grumpy], &mut rng), "a_react_boo02_standing_x");
        assert_eq!(reaction(&[Trait::NoSenseOfHumor], &mut rng), "a_react_boo02_standing_x");
        for _ in 0..8 {
            assert!(["a_react_cheer_x", "a_react_boo_standing_x"].contains(&reaction(&[Trait::Athletic], &mut rng)));
        }
    }

    #[test]
    fn join_protest_only_while_its_on_and_for_teens_and_up() {
        let mut p = Protest::default();
        assert_eq!(menu(3, &p, 0.0, Age::Adult), None);
        p.on = Some(Gathering { until: 120.0, sign: 0, at: Vec2::ZERO, facing: Vec2::Y, lot: 3 });
        assert_eq!(menu(3, &p, 60.0, Age::Adult).as_deref(), Some(JOIN));
        assert_eq!(menu(3, &p, 60.0, Age::Child), None);
        assert_eq!(menu(4, &p, 60.0, Age::Adult), None, "city hall's lot only");
        assert_eq!(menu(3, &p, 130.0, Age::Adult), None, "over");
    }
}
