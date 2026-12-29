//! Burglars, as the game's `BurglarSituation` and `PoliceSituation` have them: some nights, in the
//! small hours, a burglar in black slips onto the household's lot (its sting heard, the game back
//! at normal speed), makes for the priciest thing in the house and bags it. A burglar alarm in
//! the room he's in goes off (`alarms`) and calls the police; he runs to it and panics before it
//! for up to forty minutes (`kMaxFreakoutLength`; for as long as the police are there), then makes
//! off. Those of the household within twenty-five metres who are awake (the Brave, even asleep)
//! react: a Coward faints (`traitacts`), the Brave run up and fight him, and the rest run up and
//! panic. Beaten, he waits for the police if they've been called, else makes off without what he
//! took. The police fight him too, and cuff him once he's beaten; what he bagged goes back where
//! it was, and if it was one of the household who beat him, there's a §500 reward
//! (`kRewardAmount`). Should he beat the officer, he's away with it.

use bevy::prelude::*;
use rand::Rng;

use crate::alarms::{Kind, Sounding};
use crate::anim::ActionClip;
use crate::building::ActiveBuilding;
use crate::clock::GameClock;
use crate::interact::{Action, ActionKind, ActionQueue, GameObject, Notifications};
use crate::life::{MoodletKind, Moodlets, Trait};
use crate::nav::{Floor, PathFollow, WalkStyle};
use crate::sim::{Age, HouseholdMember, Sim};
use crate::{AppState, PlayMode};

pub struct BurglarPlugin;

impl Plugin for BurglarPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Break>()
            .add_systems(Update, (break_in, set_off, burglar, defend, police, fought, recover, disarm, watch_him).chain().after(crate::interact::run_actions).run_if(in_state(PlayMode::Live)))
            .add_systems(OnEnter(PlayMode::Live), |mut b: ResMut<Break>| *b = Break::default());
    }
}

/// Tonight's break-in, if any: the burglar, the officer, and when the police were called.
#[derive(Resource, Default)]
pub struct Break {
    /// The day last decided on (one chance a night).
    decided: Option<u32>,
    burglar: Option<Entity>,
    officer: Option<Entity>,
    pub called: Option<f64>,
    /// When an awake household Sim first saw the burglar.
    seen: Option<f64>,
    /// Someone's fight with him: who, and till when.
    fight: Option<(Entity, f64)>,
    /// One of the household beat him.
    beaten_by_us: bool,
    /// Those he's beaten: they've had enough for tonight.
    lost: Vec<Entity>,
    /// Force a break-in tonight (tests).
    pub force: bool,
}

impl Break {
    /// Whether the household's seen tonight's burglar.
    pub fn spotted(&self) -> bool {
        self.burglar.is_some() && self.seen.is_some()
    }

    /// Whether there's a burglar about with the police not called yet (the game's `CallPolice`
    /// test).
    pub fn police_wanted(&self) -> bool {
        self.burglar.is_some() && self.called.is_none()
    }

    /// The police called: whether they weren't already.
    pub fn call(&mut self, now: f64) -> bool {
        let first = self.police_wanted();
        if first {
            self.called = Some(now);
        }
        first
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Stage {
    Sneaking,
    Stealing,
    /// Panicking at a burglar alarm gone off.
    Freaking,
    Fighting,
    /// Beaten: waiting for the police.
    Beaten,
    Leaving,
    Caught,
}

impl Stage {
    /// Whether there's still a burglar to be frightened of, or to fight.
    fn at_large(self) -> bool {
        matches!(self, Stage::Sneaking | Stage::Stealing | Stage::Freaking | Stage::Leaving)
    }
}

/// A burglar on the lot: making for `target`, since when at this stage, and what they've bagged
/// (its catalogue key, where it stood, whether the household bought it, and its name); the alarm
/// they're panicking at.
#[derive(Component)]
pub struct Burglar {
    stage: Stage,
    target: Option<Entity>,
    since: f64,
    loot: Option<(s3bake::Key, Transform, bool, String)>,
    alarm: Vec3,
}

/// Whether someone still has him to face: a fighter till he's dealt with or away, the frightened
/// only till he makes off (they don't run after him), and nobody he's beaten already.
fn faces_him(stage: Stage, fights: bool, lost: bool) -> bool {
    !lost && stage.at_large() && (fights || stage != Stage::Leaving)
}

/// Loot the police got back, to put back where it was.
#[derive(Resource)]
struct Recovered(s3bake::Key, Transform, bool);

/// A police officer come for the burglar.
#[derive(Component)]
pub struct Officer {
    cuffing: Option<f64>,
    leaving: bool,
}

/// One of the household up against the burglar: to fight him, or in a panic.
#[derive(Component)]
struct Defending {
    fights: bool,
    panicking: bool,
    next_route: f64,
}

/// The chance of a break-in each night, when it can happen, how long a theft takes and how long
/// the police take to come.
const NIGHTLY_CHANCE: f64 = 0.12;
const HOURS: std::ops::Range<f32> = 1.0..4.5;
const STEAL_MINUTES: f64 = 20.0;
const RESPONSE_MINUTES: f64 = 15.0;
const CUFF_MINUTES: f64 = 6.0;
/// How long he panics at an alarm, how far off he's noticed (`kBurglarReactionBroadcastParams`),
/// how near the frightened come, how near a fight's had, and the reward (all tuned).
const FREAK_MINUTES: f64 = 40.0;
const NOTICED: f32 = 25.0;
const PANIC_AT: (f32, f32) = (2.5, 3.5);
const FIGHT_AT: f32 = 1.6;
const FIGHT_APART: f32 = 1.0;
const REWARD: i64 = 500;

const REACT: &str = "React to Burglar";
const PANIC: &[&str] = &["a_fire_panic_loop1_x", "a_fire_panic_loop2_x"];

/// How long a theft takes (`BURGLAR_STEAL=<minutes>`, tests).
fn steal_minutes() -> f64 {
    std::env::var("BURGLAR_STEAL").ok().and_then(|v| v.parse().ok()).unwrap_or(STEAL_MINUTES)
}

/// How long the police take (`BURGLAR_POLICE=<minutes>`, tests).
fn response_minutes() -> f64 {
    std::env::var("BURGLAR_POLICE").ok().and_then(|v| v.parse().ok()).unwrap_or(RESPONSE_MINUTES)
}

fn panic_clip() -> ActionClip {
    ActionClip::new(Some("a_fire_panic_start_x"), PANIC)
}

/// Turned to face a point.
fn facing(from: Vec3, to: Vec3) -> Quat {
    let d = to - from;
    Quat::from_rotation_y(d.x.atan2(d.z))
}

/// An NPC body (no needs, no autonomy) in the given outfit, at the lot's way in.
fn npc(commands: &mut Commands, sim: Sim, at: Vec3) -> Entity {
    commands
        .spawn((
            Transform::from_translation(at),
            Visibility::default(),
            sim,
            crate::sim::SimAnim::default(),
            crate::anim::ClipPlayer::default(),
            crate::aging::NeedsNewBody,
            Floor(1),
            ActionQueue::default(),
            DespawnOnExit(AppState::InGame),
        ))
        .with_children(|c| {
            c.spawn((Transform::default(), Visibility::default()));
        })
        .id()
}

/// Some nights a burglar comes: for the most valuable thing on the ground floor.
#[allow(clippy::too_many_arguments)]
fn break_in(
    mut commands: Commands,
    mut clock: ResMut<GameClock>,
    mut b: ResMut<Break>,
    (exit, grid, world): (Option<Res<crate::interact::LotExit>>, Option<Res<crate::nav::NavGrid>>, Res<crate::loading::CurrentWorld>),
    objects: Query<(Entity, &GameObject, &Transform, Option<&Floor>), Without<crate::visit::LotObject>>,
    cas: Option<Res<crate::simbody::CasData>>,
    data: Res<crate::baked::Baked>,
    mut notes: ResMut<Notifications>,
    mut play: MessageWriter<crate::sound::PlaySound>,
) {
    let (Some(exit), Some(grid)) = (exit, grid) else { return };
    let day = (clock.minutes / 1440.0) as u32;
    if b.burglar.is_some() || !b.force && (!HOURS.contains(&clock.hour_f()) || b.decided == Some(day)) {
        return;
    }
    b.decided = Some(day);
    let mut rng = rand::rng();
    if !b.force && !rng.random_bool(NIGHTLY_CHANCE) {
        return;
    }
    b.force = false;
    // The priciest thing within reach (not a door or window).
    let target = objects
        .iter()
        .filter(|(_, o, _, f)| o.price >= 50 && f.is_none_or(|f| f.0 <= 1))
        .filter(|(_, o, ..)| data.0.catalog.iter().find(|c| c.objd == o.objd).is_none_or(|c| crate::building::is_opening(&c.script).is_none() && Kind::of(&c.script).is_none()))
        .max_by_key(|(_, o, ..)| o.price)
        .map(|(e, _, tf, _)| (e, tf.translation));
    let Some((target, at)) = target else { return };
    let part = |name: &str| cas.as_ref().and_then(|c| c.parts.iter().find(|p| p.name == name && p.baked).map(|p| p.key));
    let base = crate::sim::random_sim(&mut rng, "Burglar", Some(false), Age::Adult);
    let burglar = Sim { first: "Burglar".into(), outfit: crate::sim::OutfitChoice { full: part("amBodyNinjaOutfit"), ..base.outfit }, traits: Vec::new(), ..base };
    let p = exit.0;
    let e = npc(&mut commands, burglar, Vec3::new(p.x, world.data.heightmap.sample(p.x, p.y), p.y));
    commands.entity(e).insert(Burglar { stage: Stage::Sneaking, target: Some(target), since: clock.minutes, loot: None, alarm: Vec3::ZERO });
    if let Some(wp) = crate::nav::plan_route(&grid, None, p, 1, at.xz(), 1) {
        commands.entity(e).insert(PathFollow::new(wp));
    }
    b.burglar = Some(e);
    b.seen = None;
    b.fight = None;
    b.beaten_by_us = false;
    b.lost.clear();
    // (The game's own sting and words for it, and time back to normal.)
    play.write(crate::sound::PlaySound::ui("sting_burglar_arrive").with_volume(0.7));
    if clock.speed > 1 {
        clock.set_speed(1);
    }
    notes.push("There is a Burglar on your lot!");
    info!("burglar: one comes, for something at {at}");
}

/// Burglar alarms, each going off when he's in its room: the police called, and he runs to it in
/// a panic.
#[allow(clippy::type_complexity)]
fn set_off(
    mut commands: Commands,
    clock: Res<GameClock>,
    mut b: ResMut<Break>,
    building: Option<Res<ActiveBuilding>>,
    data: Res<crate::baked::Baked>,
    grid: Option<Res<crate::nav::NavGrid>>,
    alarms: Query<(Entity, &GameObject, &Transform), (Without<Sounding>, Without<crate::visit::LotObject>, Without<Burglar>)>,
    mut burglars: Query<(&mut Burglar, &Transform)>,
    mut notes: ResMut<Notifications>,
) {
    let (Some(be), Some(grid)) = (b.burglar, grid) else { return };
    let Ok((mut bur, tf)) = burglars.get_mut(be) else { return };
    if matches!(bur.stage, Stage::Caught | Stage::Beaten) {
        return;
    }
    let here = crate::alarms::room_of(building.as_deref(), tf.translation);
    for (e, o, atf) in &alarms {
        if data.0.catalog_entry(&o.objd).and_then(|c| Kind::of(&c.script)) != Some(Kind::Burglar) {
            continue;
        }
        if !crate::alarms::sets_off(crate::alarms::room_of(building.as_deref(), atf.translation), here, atf.translation.distance(tf.translation)) {
            continue;
        }
        commands.entity(e).insert(Sounding { kind: Kind::Burglar, until: None });
        if b.called.is_none() {
            b.called = Some(clock.minutes);
            notes.push("The burglar alarm went off! The police are on their way.");
        }
        if !matches!(bur.stage, Stage::Freaking | Stage::Fighting) {
            bur.stage = Stage::Freaking;
            bur.since = clock.minutes;
            bur.alarm = atf.translation;
            let front = atf.rotation * Vec3::Z;
            let way = [3.0, 2.0, 4.0, 1.2].iter().find_map(|d| crate::nav::plan_route(&grid, None, tf.translation.xz(), 1, (atf.translation + front * *d).xz(), 1));
            commands.entity(be).remove::<(ActionClip, PathFollow)>();
            if let Some(wp) = way {
                commands.entity(be).insert(PathFollow::new(wp).with_style(WalkStyle::Run));
            }
        }
    }
}

/// The burglar makes for the loot, bags it, and slips away (unless he's panicking at an alarm,
/// fought or caught).
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn burglar(
    mut commands: Commands,
    clock: Res<GameClock>,
    mut b: ResMut<Break>,
    mut burglars: Query<(Entity, &mut Burglar, &mut Transform, Option<&PathFollow>, Option<&ActionClip>)>,
    loot: Query<(&GameObject, &Transform, Has<crate::save::Bought>), Without<Burglar>>,
    awake: Query<(&Sim, &Transform, &crate::sim::SimAnim), (With<HouseholdMember>, Without<Burglar>, Without<crate::interact::AtWork>, Without<crate::rabbitholes::AtRabbitHole>)>,
    (exit, grid): (Option<Res<crate::interact::LotExit>>, Option<Res<crate::nav::NavGrid>>),
    mut removed: ResMut<crate::save::RemovedLotObjects>,
    mut notes: ResMut<Notifications>,
) {
    let Some(be) = b.burglar else { return };
    let Ok((me, mut bur, mut tf, path, clip)) = burglars.get_mut(be) else {
        b.burglar = None;
        return;
    };
    let (Some(exit), Some(grid)) = (exit, grid) else { return };
    // An awake household Sim close by sees them, and calls the police.
    if b.called.is_none() && bur.stage.at_large() && bur.stage != Stage::Leaving {
        let witness = awake.iter().find(|(s, stf, anim)| anim.pose != crate::sim::Pose::Lie && s.age.is_grown() && stf.translation.distance(tf.translation) < 15.0);
        if let Some((s, ..)) = witness {
            let since = *b.seen.get_or_insert(clock.minutes);
            if clock.minutes - since > 5.0 {
                b.called = Some(clock.minutes);
                notes.push(format!("{} spotted a burglar and called the police!", s.first));
            }
        }
    }
    let arrived = path.is_none_or(|p| p.done);
    let mut off = |commands: &mut Commands, bur: &mut Burglar, from: Vec2| {
        commands.entity(me).remove::<ActionClip>();
        if let Some(wp) = crate::nav::plan_route(&grid, None, from, 1, exit.0, 1) {
            commands.entity(me).insert(PathFollow::new(wp).with_style(WalkStyle::Run));
        }
        bur.stage = Stage::Leaving;
        bur.since = clock.minutes;
    };
    match bur.stage {
        Stage::Sneaking if arrived => {
            commands.entity(me).remove::<PathFollow>();
            if let Some(t) = bur.target
                && let Ok((_, ttf, _)) = loot.get(t)
            {
                tf.rotation = facing(tf.translation, ttf.translation);
                commands.entity(me).insert(ActionClip::new(None, &["a2o_burglar_steal_x"]));
            }
            bur.stage = Stage::Stealing;
            bur.since = clock.minutes;
        }
        Stage::Stealing if clock.minutes - bur.since > steal_minutes() => {
            if let Some(t) = bur.target.take()
                && let Ok((obj, otf, bought)) = loot.get(t)
            {
                if !bought {
                    crate::save::note_removed(&mut removed, obj, otf);
                }
                notes.push(format!("A burglar stole {}!", the(&obj.name)));
                bur.loot = Some((obj.objd, *otf, bought, obj.name.clone()));
                commands.entity(t).try_despawn();
            }
            off(&mut commands, &mut bur, tf.translation.xz());
        }
        Stage::Freaking if arrived => {
            if clip.is_none_or(|c| c.loops != PANIC) {
                tf.rotation = facing(tf.translation, bur.alarm);
                commands.entity(me).remove::<PathFollow>().insert(panic_clip());
                info!("burglar: he panics at the alarm");
            }
            // (Longer, while the police are there.)
            if clock.minutes - bur.since > FREAK_MINUTES && b.officer.is_none() {
                off(&mut commands, &mut bur, tf.translation.xz());
            }
        }
        // (Beaten with no police coming: off, without what he took.)
        Stage::Beaten if b.called.is_none() => {
            if let Some((objd, at, bought, _)) = bur.loot.take() {
                commands.insert_resource(Recovered(objd, at, bought));
            }
            off(&mut commands, &mut bur, tf.translation.xz());
        }
        Stage::Leaving if arrived => {
            commands.entity(me).try_despawn();
            b.burglar = None;
            if b.officer.is_none() {
                b.called = None;
            }
        }
        _ => {}
    }
}

/// Those of the household who notice him: the Brave run up and fight, the rest run up and panic,
/// till he's dealt with or gone (or they're told to do something else).
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn defend(
    mut commands: Commands,
    clock: Res<GameClock>,
    mut b: ResMut<Break>,
    (grid, upper): (Option<Res<crate::nav::NavGrid>>, Option<Res<crate::nav::UpperFloors>>),
    mut burglars: Query<(&mut Burglar, &mut Transform), Without<HouseholdMember>>,
    mut sims: Query<
        (Entity, &Sim, &mut Transform, &Floor, &mut ActionQueue, Option<&mut Defending>, Option<&PathFollow>, Option<&ActionClip>),
        (
            With<HouseholdMember>,
            Without<Burglar>,
            Without<crate::interact::AtWork>,
            Without<crate::interact::OffLot>,
            Without<crate::rabbitholes::AtRabbitHole>,
            Without<crate::visit::OnLot>,
            Without<crate::death::Dying>,
            Without<crate::fire::OnFire>,
            Without<crate::fire::Panicking>,
        ),
    >,
) {
    let Some(grid) = grid else { return };
    let found = b.burglar.and_then(|e| burglars.get_mut(e).ok().map(|q| (e, q)));
    let Some((be, (mut bur, mut btf))) = found else {
        for (e, _, _, _, mut q, d, _, clip) in &mut sims {
            if d.is_some() {
                calm(&mut commands, e, &mut q, clip);
            }
        }
        return;
    };
    let now = clock.minutes;
    let mut rng = rand::rng();
    for (e, sim, mut tf, floor, mut q, d, path, clip) in &mut sims {
        let fighting = b.fight.is_some_and(|(w, _)| w == e);
        let apart = tf.translation.distance(btf.translation);
        // (Sleep they were sent to isn't something to be kept at: the Brave get up for him.)
        let sleeping = crate::disturb::asleep(&q);
        let told = q.0.iter().enumerate().any(|(i, a)| !a.autonomous && !a.cancel && a.label != REACT && !(i == 0 && sleeping));
        let lost = b.lost.contains(&e);
        let Some(mut d) = d else {
            // (Cowards faint: `traitacts`.)
            let brave = sim.traits.contains(&Trait::Brave) && !matches!(sim.age, Age::Child);
            if brave && bur.is_changed() {
                debug!("burglar: {} is {apart:.0} m off (asleep {sleeping}, told {told})", sim.first);
            }
            if !faces_him(bur.stage, brave, lost) || apart > NOTICED || sim.age.is_little() || sim.traits.contains(&Trait::Coward) || told || (sleeping && !brave) || crate::traitacts::fainting(&q) {
                continue;
            }
            for a in q.0.iter_mut() {
                a.cancel = true;
            }
            q.0.push_back(Action::new(REACT, ActionKind::Outro { clips: &[], then: None, secs: f32::MAX, stand_at: None, target: be }, true));
            b.seen.get_or_insert(now);
            commands.entity(e).insert(Defending { fights: brave, panicking: false, next_route: 0.0 });
            info!("burglar: {} {}", sim.first, if brave { "goes for him" } else { "is frightened of him" });
            continue;
        };
        if fighting {
            continue;
        }
        if told || !faces_him(bur.stage, d.fights, lost) || !q.0.iter().any(|a| a.label == REACT && !a.cancel) {
            calm(&mut commands, e, &mut q, clip);
            continue;
        }
        // (Once they're up and free of what they were at.)
        if q.0.front().is_none_or(|a| a.label != REACT) {
            continue;
        }
        let walking = path.is_some_and(|p| !p.done);
        if d.fights && b.fight.is_none() && apart <= FIGHT_AT {
            // (Face to face, as the fight's clips have them.)
            let way = (tf.translation - btf.translation).with_y(0.0).normalize_or(Vec3::Z);
            tf.translation = (btf.translation + way * FIGHT_APART).with_y(tf.translation.y);
            tf.rotation = facing(tf.translation, btf.translation);
            btf.rotation = facing(btf.translation, tf.translation);
            commands.entity(e).remove::<PathFollow>().insert(crate::fights::clip('x'));
            commands.entity(be).remove::<PathFollow>().insert(crate::fights::clip('y'));
            bur.stage = Stage::Fighting;
            b.fight = Some((e, now + rng.random_range(crate::fights::MINUTES)));
            info!("burglar: {} fights him", sim.first);
            continue;
        }
        let near = if d.fights { FIGHT_AT } else { PANIC_AT.1 };
        if apart > near + 0.3 {
            if d.panicking {
                d.panicking = false;
                commands.entity(e).remove::<ActionClip>();
            }
            if !walking || now >= d.next_route {
                d.next_route = now + 1.0;
                let back = (tf.translation - btf.translation).xz().normalize_or(Vec2::Y) * if d.fights { FIGHT_APART } else { (PANIC_AT.0 + PANIC_AT.1) * 0.5 };
                let to = btf.translation.xz();
                if let Some(wp) = [to + back, to].into_iter().find_map(|p| crate::nav::plan_route(&grid, upper.as_deref(), tf.translation.xz(), floor.0, p, 1)) {
                    commands.entity(e).insert(PathFollow::new(wp).with_style(WalkStyle::Run));
                }
            }
        } else if !d.fights && !d.panicking {
            d.panicking = true;
            tf.rotation = facing(tf.translation, btf.translation);
            commands.entity(e).remove::<PathFollow>().insert(panic_clip());
        }
    }
}

/// Back to themselves.
fn calm(commands: &mut Commands, e: Entity, q: &mut ActionQueue, clip: Option<&ActionClip>) {
    for a in q.0.iter_mut().filter(|a| a.label == REACT) {
        a.cancel = true;
    }
    let mut ec = commands.entity(e);
    ec.remove::<(Defending, PathFollow)>();
    if clip.is_some_and(|c| c.loops == PANIC) {
        ec.remove::<ActionClip>();
    }
}

/// A fight over: who won it, and what comes of it (`SocialCallback.AfterFight`).
fn fought(w: &mut World) {
    let now = w.resource::<GameClock>().minutes;
    let b = w.resource::<Break>();
    let (Some((who, until)), Some(be)) = (b.fight, b.burglar) else { return };
    if now < until && w.get_entity(who).is_ok() && w.get::<Burglar>(be).is_some() {
        return;
    }
    w.resource_mut::<Break>().fight = None;
    if w.get_entity(who).is_err() || w.get::<Burglar>(be).is_none() {
        return;
    }
    let police = w.get::<Officer>(who).is_some();
    let chance = crate::fights::win_chance(&crate::fights::Fighter::of(w, who), &crate::fights::Fighter::of(w, be));
    let won = match std::env::var("BURGLAR_FIGHT").as_deref() {
        Ok("win") => true,
        Ok("lose") => false,
        _ => rand::rng().random_bool(chance),
    };
    w.entity_mut(who).remove::<ActionClip>();
    w.entity_mut(be).remove::<ActionClip>();
    let first = w.get::<Sim>(who).map_or_else(String::new, |s| s.first.clone());
    info!("burglar: {first} {} the fight ({:.0}% to win)", if won { "wins" } else { "loses" }, chance * 100.0);
    if !police {
        crate::dreams::social(w, who, be, "Fight", true, Some(won));
        if let Some(mut m) = w.get_mut::<Moodlets>(who)
            && won
        {
            m.add(MoodletKind::Winner, now);
        }
        w.resource_mut::<Notifications>().push(if won { format!("{first} beat the burglar!") } else { format!("{first} was no match for the burglar.") });
    }
    if won {
        if !police {
            w.resource_mut::<Break>().beaten_by_us = true;
        }
        if let Some(mut bur) = w.get_mut::<Burglar>(be) {
            bur.stage = Stage::Beaten;
            bur.since = now;
        }
        return;
    }
    w.resource_mut::<Break>().lost.push(who);
    // (He makes off with what he has; an officer beaten gives up.)
    let from = w.get::<Transform>(be).map_or(Vec2::ZERO, |t| t.translation.xz());
    let exit = w.get_resource::<crate::interact::LotExit>().map(|x| x.0);
    let away = |w: &World, from: Vec2| Some(PathFollow::new(crate::nav::plan_route(w.get_resource::<crate::nav::NavGrid>()?, None, from, 1, exit?, 1)?));
    if let Some(p) = away(w, from) {
        w.entity_mut(be).insert(p.with_style(WalkStyle::Run));
    }
    if let Some(mut bur) = w.get_mut::<Burglar>(be) {
        bur.stage = Stage::Leaving;
        bur.since = now;
    }
    if police {
        w.resource_mut::<Notifications>().push(MISSED);
        let from = w.get::<Transform>(who).map_or(Vec2::ZERO, |t| t.translation.xz());
        if let Some(p) = away(w, from) {
            w.entity_mut(who).insert(p);
        }
        if let Some(mut o) = w.get_mut::<Officer>(who) {
            o.leaving = true;
        }
    }
}

const MISSED: &str = "Unfortunately it looks like the burglar was able to get away. We'll get 'em next time!";

/// Recovered loot goes back where it stood.
#[allow(clippy::too_many_arguments)]
fn recover(
    mut commands: Commands,
    recovered: Option<Res<Recovered>>,
    (data, catalog, mut assets): (Res<crate::baked::Baked>, Res<crate::loading::Catalog>, ResMut<crate::objects::ObjectAssets>),
    (mut meshes, mut images, mut mats): (ResMut<Assets<Mesh>>, ResMut<Assets<Image>>, ResMut<Assets<StandardMaterial>>),
    mut removed: ResMut<crate::save::RemovedLotObjects>,
    mut grid: Option<ResMut<crate::nav::NavGrid>>,
) {
    let Some(r) = recovered else { return };
    commands.remove_resource::<Recovered>();
    let Recovered(objd, tf, bought) = *r;
    let had = removed.0.len();
    let mut ctx = crate::objects::AssetCtx { baked: &data.0, meshes: &mut meshes, images: &mut images, materials: &mut mats };
    if let Some(o) = crate::home::spawn_game_object_rot(&mut commands, &mut assets, &mut ctx, &catalog, objd, tf.translation, tf.rotation) {
        if bought {
            commands.entity(o.entity).insert(crate::save::Bought);
        } else if let Some(i) = removed.0.iter().rposition(|s| s.objd == objd && Vec3::from(s.position).distance(tf.translation) < 0.1) {
            removed.0.remove(i);
        }
    }
    info!("burglar: the loot's back at {} (bought {bought}, {} of the lot's things gone, {had} before)", tf.translation, removed.0.len());
    if let Some(g) = grid.as_mut() {
        g.dirty = true;
    }
}

/// The alarms disarmed once he's cuffed or gone (`DisarmAllBurglarAlarms`).
fn disarm(mut commands: Commands, b: Res<Break>, burglars: Query<&Burglar>, alarms: Query<(Entity, &Sounding)>) {
    if b.burglar.and_then(|e| burglars.get(e).ok()).is_some_and(|x| x.stage != Stage::Caught) {
        return;
    }
    for (e, _) in alarms.iter().filter(|(_, s)| s.kind == Kind::Burglar) {
        commands.entity(e).remove::<Sounding>();
    }
}

/// The police come when called: the officer runs up to the burglar, fights him unless he's beaten
/// already, cuffs him, and takes him away.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn police(
    mut commands: Commands,
    clock: Res<GameClock>,
    mut b: ResMut<Break>,
    mut officers: Query<(Entity, &mut Officer, &mut Transform, Option<&PathFollow>), Without<Burglar>>,
    mut burglars: Query<(Entity, &mut Burglar, &mut Transform), Without<Officer>>,
    (exit, grid, world): (Option<Res<crate::interact::LotExit>>, Option<Res<crate::nav::NavGrid>>, Res<crate::loading::CurrentWorld>),
    cas: Option<Res<crate::simbody::CasData>>,
    mut rides: ResMut<crate::traffic::PendingRides>,
    mut notes: ResMut<Notifications>,
    mut household: Option<ResMut<crate::interact::Household>>,
) {
    let (Some(exit), Some(grid)) = (exit, grid) else { return };
    let Some(called) = b.called else { return };
    // The cruiser pulls up.
    if b.officer.is_none() {
        if b.burglar.is_none() {
            b.called = None;
            return;
        }
        if clock.minutes < called + response_minutes() {
            return;
        }
        let mut rng = rand::rng();
        let part = |name: &str| cas.as_ref().and_then(|c| c.parts.iter().find(|p| p.name == name && p.baked).map(|p| p.key));
        let base = crate::sim::random_sim(&mut rng, "Officer", Some(false), Age::Adult);
        let officer = Sim { outfit: crate::sim::OutfitChoice { full: part("amBodyPoliceMan"), hair: part("amHairPoliceman"), ..base.outfit }, traits: Vec::new(), ..base };
        let p = exit.0;
        let e = npc(&mut commands, officer, Vec3::new(p.x, world.data.heightmap.sample(p.x, p.y), p.y));
        commands.entity(e).insert(Officer { cuffing: None, leaving: false });
        rides.0.push((p, "CarPolice"));
        b.officer = Some(e);
        notes.push("The police are here!");
        return;
    }
    let Some(oe) = b.officer else { return };
    let Ok((me, mut off, mut tf, path)) = officers.get_mut(oe) else {
        b.officer = None;
        return;
    };
    let walking = path.is_some_and(|p| !p.done);
    if off.leaving {
        if !walking {
            commands.entity(me).try_despawn();
            b.officer = None;
            b.called = None;
        }
        return;
    }
    let Some((be, mut bur, mut btf)) = b.burglar.and_then(|e| burglars.get_mut(e).ok()) else {
        // Gone before the police got to him.
        notes.push(MISSED);
        off.leaving = true;
        if let Some(wp) = crate::nav::plan_route(&grid, None, tf.translation.xz(), 1, exit.0, 1) {
            commands.entity(me).insert(PathFollow::new(wp));
        }
        return;
    };
    // (Fighting him, or one of the household is.)
    if b.fight.is_some_and(|(w, _)| w == me) {
        return;
    }
    let apart = tf.translation.xz().distance(btf.translation.xz());
    match off.cuffing {
        None if apart < FIGHT_AT && b.fight.is_none() => {
            let way = (tf.translation - btf.translation).with_y(0.0).normalize_or(Vec3::Z);
            tf.rotation = facing(tf.translation, btf.translation);
            btf.rotation = facing(btf.translation, tf.translation);
            commands.entity(me).remove::<PathFollow>();
            commands.entity(be).remove::<PathFollow>();
            if bur.stage == Stage::Beaten {
                commands.entity(me).insert(ActionClip::new(None, &["a2a_burglar_cuff_x"]));
                commands.entity(be).insert(ActionClip::new(None, &["a2a_burglar_cuff_y"]));
                bur.stage = Stage::Caught;
                off.cuffing = Some(clock.minutes);
            } else {
                tf.translation = (btf.translation + way * FIGHT_APART).with_y(tf.translation.y);
                commands.entity(me).insert(crate::fights::clip('x'));
                commands.entity(be).insert(crate::fights::clip('y'));
                bur.stage = Stage::Fighting;
                b.fight = Some((me, clock.minutes + rand::rng().random_range(crate::fights::MINUTES)));
                info!("burglar: the officer fights him");
            }
        }
        // Still on the way, or chasing: after them.
        None if !walking || path.is_some_and(|p| p.waypoints.last().is_some_and(|w| w.p.distance(btf.translation.xz()) > 2.0)) => {
            if apart >= FIGHT_AT
                && let Some(wp) = crate::nav::plan_route(&grid, None, tf.translation.xz(), 1, btf.translation.xz(), 1)
            {
                commands.entity(me).insert(PathFollow::new(wp).with_style(WalkStyle::Run));
            }
        }
        Some(since) if clock.minutes - since > CUFF_MINUTES => {
            match bur.loot.take() {
                Some((objd, tf, bought, name)) => {
                    notes.push(format!("The police caught the burglar and got {} back!", the(&name)));
                    commands.insert_resource(Recovered(objd, tf, bought));
                }
                None => notes.push("The police caught the burglar! Nothing was taken."),
            }
            if b.beaten_by_us {
                notes.push(format!("As a reward for stopping the burglar, here is §{REWARD}!"));
                if let Some(h) = household.as_mut() {
                    h.funds += REWARD;
                }
            }
            commands.entity(be).try_despawn();
            b.burglar = None;
            commands.entity(me).remove::<ActionClip>();
            off.leaving = true;
            if let Some(wp) = crate::nav::plan_route(&grid, None, tf.translation.xz(), 1, exit.0, 1) {
                commands.entity(me).insert(PathFollow::new(wp));
            }
        }
        _ => {}
    }
}

/// `BURGLAR_AFTER=<seconds>` (tests): he comes that long in. `BURGLAR_CAM=<distance>`: the camera
/// after him as he comes.
fn watch_him(came: Query<Entity, Added<Burglar>>, mut cams: Query<&mut crate::camera::SimsCamera>, time: Res<Time>, mut b: ResMut<Break>, mut cued: Local<bool>) {
    if !*cued && std::env::var("BURGLAR_AFTER").ok().and_then(|v| v.parse::<f32>().ok()).is_some_and(|s| time.elapsed_secs() > s) {
        *cued = true;
        b.force = true;
    }
    let Some(d) = std::env::var("BURGLAR_CAM").ok().and_then(|v| v.parse::<f32>().ok()) else { return };
    if let (Some(e), Ok(mut cam)) = (came.iter().next(), cams.single_mut()) {
        cam.follow(e);
        cam.distance = d;
        cam.pitch = 0.6;
    }
}

/// An object's name with "the" before it, unless it has its own ("The Dromedary").
fn the(name: &str) -> String {
    if name.len() >= 4 && name[..4].eq_ignore_ascii_case("the ") { name.to_string() } else { format!("the {name}") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hes_to_be_feared_till_hes_dealt_with() {
        for s in [Stage::Sneaking, Stage::Stealing, Stage::Freaking, Stage::Leaving] {
            assert!(s.at_large(), "{s:?}");
        }
        for s in [Stage::Fighting, Stage::Beaten, Stage::Caught] {
            assert!(!s.at_large(), "{s:?}");
        }
    }

    #[test]
    fn one_hes_beaten_leaves_him_be_and_the_frightened_dont_chase_him() {
        assert!(faces_him(Stage::Stealing, true, false) && faces_him(Stage::Leaving, true, false));
        assert!(!faces_him(Stage::Leaving, true, true), "beaten once is enough");
        assert!(faces_him(Stage::Freaking, false, false) && !faces_him(Stage::Leaving, false, false));
        assert!(!faces_him(Stage::Beaten, true, false));
    }

    #[test]
    fn the_police_are_called_once_and_only_for_a_burglar() {
        let mut b = Break::default();
        assert!(!b.call(5.0), "no burglar");
        b.burglar = Some(Entity::PLACEHOLDER);
        assert!(b.police_wanted() && b.call(5.0));
        assert!(!b.call(9.0), "already");
        assert_eq!(b.called, Some(5.0));
    }
}
