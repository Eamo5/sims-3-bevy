//! Watching a fire, as the game's `FireSource.WatchFire` has it: once a house has five fires
//! burning (`kNumberOfFiresForWatchFire`, tuned), the town's Sims within sixty metres of it (the
//! game's broadcaster, once each) come to watch: out of doors from six metres off
//! (`kDistanceToWatchOutdoorFire`), facing it; indoors from outside the front door. They watch
//! with the game's `ReactToFire` "Watch" (`a_fire_watch`, a child's own) till it's all out. The
//! household's own don't (theirs is the panic), nor the Daredevils and the Brave, who'd sooner
//! do something about it.

use bevy::prelude::*;
use rand::Rng;
use std::collections::HashSet;

use crate::PlayMode;
use crate::interact::{Action, ActionKind, ActionQueue};
use crate::sim::{HouseholdMember, Sim};

pub struct FireWatchPlugin;

impl Plugin for FireWatchPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (broadcast, watchers).chain().after(crate::interact::run_actions).run_if(in_state(PlayMode::Live)));
    }
}

/// The game's words.
pub const WATCH: &str = "Watch Fire";

/// The tuning: how many fires, how far the broadcaster reaches, how far off an outdoor fire's
/// watched from, and how far from the front door an indoor one's.
const FIRES_FOR_WATCH: usize = 5;
const REACH: f32 = 60.0;
const OUTDOOR_DISTANCE: f32 = 6.0;
const DOOR_DISTANCE: (f32, f32) = (3.0, 5.0);
const CLIPS: &[&str] = &["a_fire_watch"];

/// One watching the fire, from where.
#[derive(Component, Clone, Copy, Debug)]
pub struct WatchingFire {
    pub at: Vec3,
}

/// Whether someone would come to watch: not a baby or toddler, not of the house that's burning,
/// not a Daredevil or Brave.
pub fn would_watch(sim: &Sim, of_household: bool) -> bool {
    use crate::life::Trait;
    !sim.age.is_little() && !of_household && !sim.traits.iter().any(|t| matches!(t, Trait::Daredevil | Trait::Brave))
}

/// Where someone coming from `from` watches an outdoor fire burning round `centre`: six metres
/// off, on their side of it, a little round from the others (`nth`).
pub fn outdoor_spot(centre: Vec2, from: Vec2, nth: usize) -> Vec2 {
    let way = (from - centre).normalize_or(Vec2::X);
    let turn = (nth as f32 * 0.45) * if nth % 2 == 0 { 1.0 } else { -1.0 };
    centre + Vec2::from_angle(turn).rotate(way) * OUTDOOR_DISTANCE
}

/// How many fires it takes (`WATCH_FIRES=<n>` for tests).
fn fires_for_watch() -> usize {
    std::env::var("WATCH_FIRES").ok().and_then(|v| v.parse().ok()).unwrap_or(FIRES_FOR_WATCH)
}

/// The broadcaster: once the fires are many enough, those near come once each to watch.
#[allow(clippy::type_complexity)]
fn broadcast(
    mut commands: Commands,
    clock: Res<crate::clock::GameClock>,
    building: Option<Res<crate::building::ActiveBuilding>>,
    fires: Query<&Transform, With<crate::fire::Fire>>,
    objects: Query<(&crate::interact::GameObject, &Transform), Without<Sim>>,
    mut sims: Query<
        (Entity, &Sim, &Transform, &mut ActionQueue, Has<HouseholdMember>),
        (
            Without<WatchingFire>,
            Without<crate::fire::OnFire>,
            Without<crate::fire::Panicking>,
            Without<crate::fire::Firefighter>,
            Without<crate::death::Dying>,
            Without<crate::interact::AtWork>,
            Without<crate::rabbitholes::AtRabbitHole>,
            Without<crate::interact::OffLot>,
        ),
    >,
    (mut reacted, mut last, mut followed): (Local<HashSet<Entity>>, Local<f64>, Local<bool>),
    mut cams: Query<&mut crate::camera::SimsCamera>,
) {
    let n = fires.iter().count();
    if n == 0 {
        reacted.clear();
        return;
    }
    if n < fires_for_watch() || clock.minutes - *last < 1.0 {
        return;
    }
    *last = clock.minutes;
    let centre = fires.iter().map(|t| t.translation).sum::<Vec3>() / n as f32;
    // (The flames stand up off the floor: indoors by the floor under them.)
    let indoors = building.as_ref().is_some_and(|b| b.is_indoors(centre));
    let mut rng = rand::rng();
    let mut nth = reacted.len();
    for (e, sim, tf, mut q, member) in &mut sims {
        if reacted.contains(&e) || tf.translation.xz().distance(centre.xz()) > REACH {
            continue;
        }
        // (What they were told to do comes first.)
        if q.0.iter().any(|a| !a.autonomous && !a.cancel) {
            continue;
        }
        reacted.insert(e);
        if !would_watch(sim, member) {
            continue;
        }
        let from = tf.translation.xz();
        let spot = if indoors {
            // (Outside the front door, or by the mailbox when the door's too near the flames: the
            // game's `RouteToFrontDoorOrMailbox`.)
            let out = rng.random_range(DOOR_DISTANCE.0..DOOR_DISTANCE.1);
            let door = building.as_ref().and_then(|b| b.front_door_out(from, out)).filter(|p| p.distance(centre.xz()) >= OUTDOOR_DISTANCE);
            let mailbox = || {
                objects
                    .iter()
                    .filter(|(o, _)| o.kind == crate::interact::ObjectKind::Mailbox)
                    .map(|(_, t)| t.translation.xz())
                    .min_by(|a, b| a.distance(centre.xz()).total_cmp(&b.distance(centre.xz())))
                    .filter(|m| m.distance(centre.xz()) < 40.0)
            };
            let Some(p) = door.or_else(mailbox) else { continue };
            p + Vec2::from_angle(rng.random_range(0.0..std::f32::consts::TAU)) * rng.random_range(0.8..2.0)
        } else {
            outdoor_spot(centre.xz(), from, nth)
        };
        nth += 1;
        for a in q.0.iter_mut().filter(|a| a.autonomous) {
            a.cancel = true;
        }
        q.0.push_back(Action::new(WATCH, ActionKind::GoHere(spot, 1), true));
        q.0.push_back(Action::new(WATCH, ActionKind::Outro { clips: &[], then: None, secs: f32::MAX, stand_at: None, target: e }, true));
        commands.entity(e).insert(WatchingFire { at: centre });
        // (FIRE_WATCH_CAM=1, tests: the camera after the first to come.)
        if !*followed
            && std::env::var_os("FIRE_WATCH_CAM").is_some()
            && let Ok(mut cam) = cams.single_mut()
        {
            cam.follow(e);
            cam.distance = 9.0;
            *followed = true;
            info!("fire watch: the camera on {e} at {}", tf.translation);
        }
        info!("fire watch: {} comes to watch the fire (from {spot}, the fire {} at {centre}, {n} burning)", sim.first, if indoors { "indoors" } else { "out of doors" });
    }
}

/// Those watching: turned to the fire and watching once they're there, till it's out (or
/// they're told otherwise).
#[allow(clippy::type_complexity)]
fn watchers(
    mut commands: Commands,
    fires: Query<&Transform, (With<crate::fire::Fire>, Without<WatchingFire>)>,
    mut sims: Query<(Entity, &WatchingFire, &mut ActionQueue, &mut Transform, Option<&crate::anim::ActionClip>, Option<&crate::nav::PathFollow>)>,
) {
    let out = fires.is_empty();
    for (e, w, mut q, mut tf, clip, path) in &mut sims {
        let mine = q.0.iter().any(|a| a.label == WATCH && !a.cancel);
        if out || !mine {
            for a in q.0.iter_mut().filter(|a| a.label == WATCH) {
                a.cancel = true;
            }
            let ours = clip.is_some_and(|c| c.loops == CLIPS);
            let mut ec = commands.entity(e);
            ec.remove::<WatchingFire>();
            if ours {
                ec.remove::<crate::anim::ActionClip>();
            }
            continue;
        }
        let there = q.0.front().is_some_and(|a| a.label == WATCH && matches!(a.kind, ActionKind::Outro { .. }));
        if !there || path.is_some_and(|p| !p.done) {
            continue;
        }
        if clip.is_none_or(|c| c.loops != CLIPS) {
            let d = w.at - tf.translation;
            tf.rotation = Quat::from_rotation_y(d.x.atan2(d.z));
            commands.entity(e).try_insert(crate::anim::ActionClip::new(None, CLIPS));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sim(age: crate::sim::Age) -> Sim {
        let mut s = crate::sim::random_sim(&mut rand::rng(), "T", Some(true), age);
        s.traits.clear();
        s
    }

    #[test]
    fn the_household_daredevils_and_brave_dont_come_to_watch() {
        let mut s = sim(crate::sim::Age::Adult);
        assert!(would_watch(&s, false));
        assert!(!would_watch(&s, true), "it's their own house");
        s.traits = vec![crate::life::Trait::Brave];
        assert!(!would_watch(&s, false));
        let mut kid = sim(crate::sim::Age::Child);
        assert!(would_watch(&kid, false), "children watch too (the game's c_fire_watch)");
        kid.age = crate::sim::Age::Toddler;
        assert!(!would_watch(&kid, false));
    }

    #[test]
    fn an_outdoor_fire_is_watched_from_six_metres_on_their_side() {
        let c = Vec2::new(10.0, 10.0);
        let p = outdoor_spot(c, Vec2::new(40.0, 10.0), 0);
        assert!((p.distance(c) - 6.0).abs() < 1e-3 && p.x > 15.9, "{p}");
        let q = outdoor_spot(c, Vec2::new(40.0, 10.0), 1);
        assert!((q.distance(c) - 6.0).abs() < 1e-3 && q.distance(p) > 2.0, "the next a little round: {q}");
    }
}
