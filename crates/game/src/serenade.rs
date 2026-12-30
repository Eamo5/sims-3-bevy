//! Serenades, as the game's `BandInstrument.Serenade`: someone who knows a composition calls over
//! a Sim they've a romance with (or are flirting with) on the same lot, who comes to stand before
//! them. The "Guitar Serenade" social decides how it goes down: taken well, one of the songs they
//! know's played through to them; not, they're turned down and it's over.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::PlayMode;
use crate::anim::ActionClip;
use crate::interact::{Action, ActionKind, ActionQueue, GameObject, Phase, Skills, Special, interactions_for};
use crate::sim::{Motives, SOCIAL, Sim};
use crate::social::{RelStatus, Relationship, Relationships};

pub struct SerenadePlugin;

impl Plugin for SerenadePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (serenades.after(crate::interact::run_actions), serenade_test).run_if(in_state(PlayMode::Live)));
    }
}

/// How the game names it (`Guitar/InvokeSerenade:InteractionName`).
pub const SERENADE: &str = "Serenade";

/// The social that judges it, by the game's key.
pub const SOCIAL_KEY: &str = "Guitar Serenade";

/// How long they're waited for (`WaitForSynchronizationLevelWithSim`: 60), and how long turning it
/// down takes, in game minutes.
const WAIT: f64 = 60.0;
const TURNING_DOWN: f64 = 4.0;

/// The listener's Social an hour (`ListenToSerenade`'s tuning).
const LISTENING_SOCIAL: f32 = 25.0;

/// The listener's clips (the game's `Serenade` graph).
const TAKEN_WELL: &str = "a2a_soc_neutral_talkFriendly_accept_y";
const TURNED_DOWN: &str = "a2a_soc_Amorous_ProposeWedding_Reject_y";
const LISTENS: &[&str] = &["a2o_guitar_serenade_happy_x", "a2o_tv_watch_idle1_standing_x", "a2o_tv_watch_idle2_standing_x", "a2o_tv_watch_idle3_standing_x"];
const WAITS: &[&str] = &["a2o_tv_watch_idle1_standing_x"];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Stage {
    /// Called over, since when.
    Calling(f64),
    Playing,
    /// Turned down, till when.
    TurnedDown(f64),
}

/// Someone serenading another.
#[derive(Component)]
pub struct Serenading {
    to: Entity,
    stage: Stage,
}

impl Serenading {
    /// Whether the song's to be played: they came, and took it well.
    pub fn song_on(&self) -> bool {
        self.stage == Stage::Playing
    }
}

/// Someone being serenaded.
#[derive(Component)]
pub struct Listening;

/// The Sims about to be serenaded (not those at work, away or in a rabbit hole).
#[derive(SystemParam)]
pub struct Listeners<'w, 's> {
    about: Query<
        'w,
        's,
        (&'static Sim, Option<&'static crate::visit::OnLot>),
        (Without<crate::interact::AtWork>, Without<crate::interact::OffLot>, Without<crate::rabbitholes::AtRabbitHole>),
    >,
}

impl Listeners<'_, '_> {
    /// Those `me` could serenade, on the same lot, by name.
    pub fn of(&self, me: Entity, rels: &Relationships) -> Vec<(Entity, String)> {
        let Ok((_, here)) = self.about.get(me) else { return Vec::new() };
        let here = here.map(|l| l.0);
        let mut out: Vec<(Entity, String)> = rels
            .0
            .iter()
            .filter(|(e, r)| **e != me && may_serenade(r))
            .filter_map(|(e, _)| self.about.get(*e).ok().filter(|(_, l)| l.map(|l| l.0) == here).map(|(s, _)| (*e, s.full_name())))
            .collect();
        out.sort_by(|a, b| a.1.cmp(&b.1));
        out
    }
}

/// Whether there's a romance to serenade for (`FindPotentialRomanticSims`: theirs is, or their
/// conversation is just now).
pub fn may_serenade(rel: &Relationship) -> bool {
    rel.is_romance() || rel.stc.is_romantic()
}

/// What the game calls someone having been serenaded, by the instrument's skill.
fn happening(skill: &str) -> &'static str {
    match skill {
        "Piano" => "kPianoSerenaded",
        "Drums" => "kDrumsSerenaded",
        "LaserHarp" => "kLaserHarpSerenaded",
        _ => "kGuitarSerenaded",
    }
}

fn listen_label(first: &str) -> String {
    format!("Listen to {first}'s Song")
}

/// Whether a Sim's still to listen to `player`: `Some(true)` once they're there.
fn listening_to(queue: &ActionQueue, player: Entity) -> Option<bool> {
    let theirs = |a: &Action| a.serenade == Some(player) && !a.cancel && a.label.starts_with("Listen to ");
    let at = queue.0.iter().position(theirs)?;
    Some(at == 0 && matches!(queue.0[0].phase, Phase::Running(_)))
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn serenades(
    mut commands: Commands,
    clock: Res<crate::clock::GameClock>,
    weather: Option<Res<crate::weather::Weather>>,
    mut memories: ResMut<crate::conversation::SocialMemories>,
    mut sims: Query<(&Sim, &mut ActionQueue, &mut Skills, &mut Relationships, &mut Motives, &crate::life::Mood, Option<&crate::life::Moodlets>, Has<crate::sim::HouseholdMember>)>,
    mut serenading: Query<&mut Serenading>,
    players: Query<Entity, With<ActionQueue>>,
    listeners: Listeners,
    objects: Query<&GameObject>,
    mut dreams: MessageWriter<crate::dreams::DreamEvent>,
    mut notes: ResMut<crate::interact::Notifications>,
    mut last: Local<f64>,
) {
    let now = clock.minutes;
    let passed = (now - *last).clamp(0.0, 10.0) as f32;
    *last = now;
    for me in &players {
        let begun = serenading.get(me).ok().map(|s| (s.to, s.stage));
        // What they're at: serenading whom, with what.
        let at = sims.get(me).ok().and_then(|s| {
            let a = s.1.0.front()?;
            let ActionKind::Object { target, def } = a.kind else { return None };
            let d = interactions_for(objects.get(target).ok()?.kind).get(def)?;
            (d.special == Special::Serenade && !a.cancel && !a.completed && matches!(a.phase, Phase::Running(_))).then_some((target, a.serenade, d.skill?))
        });
        let Some((instrument, to, skill)) = at else {
            // (Over, or called off: the listener's free to go.)
            if let Some((to, _)) = begun {
                if let Ok(mut s) = sims.get_mut(to) {
                    dismiss(&mut s.1, me);
                }
                commands.entity(to).try_remove::<Listening>();
                commands.entity(me).remove::<Serenading>();
            }
            continue;
        };
        let pair = to.filter(|to| *to != me && listeners.about.contains(*to)).and_then(|to| sims.get_many_mut([me, to]).ok().map(|p| (to, p)));
        let Some((to, [mut player, mut listener])) = pair else {
            if let Ok(mut s) = sims.get_mut(me) {
                finish(&mut s.1);
            }
            continue;
        };
        let Some((_, stage)) = begun else {
            // Called over, before whatever else they'd meant to do.
            let Some(watch) = objects.get(instrument).ok().and_then(|o| interactions_for(o.kind).iter().position(|d| d.special == Special::WatchMusic)) else {
                finish(&mut player.1);
                continue;
            };
            let mut action = Action::new(listen_label(&player.0.first), ActionKind::Object { target: instrument, def: watch }, true);
            action.serenade = Some(me);
            let asleep = crate::interact::asleep(&listener.1);
            if let Some(a) = listener.1.0.front_mut().filter(|a| a.autonomous && !asleep) {
                a.cancel = true;
            }
            let next = listener.1.0.len().min(1);
            listener.1.0.insert(next, action);
            commands.entity(me).insert(Serenading { to, stage: Stage::Calling(now) });
            continue;
        };
        let there = listening_to(&listener.1, me);
        let next = match (stage, there) {
            // (Gone off, or never coming.)
            (_, None) => {
                finish(&mut player.1);
                continue;
            }
            (Stage::Calling(since), Some(false)) => {
                if now - since > WAIT {
                    notes.push(format!("{} didn't come to hear {}.", listener.0.first, player.0.first));
                    finish(&mut player.1);
                }
                continue;
            }
            (Stage::Calling(_), Some(true)) => {
                let Some(social) = crate::social::social_index(SOCIAL_KEY) else {
                    finish(&mut player.1);
                    continue;
                };
                let rel = player.3.get(to);
                let holiday = weather.as_deref().and_then(|w| crate::holidays::holiday_today(w, clock.day()));
                let feelings = |m: Option<&crate::life::Moodlets>| -> Vec<crate::life::MoodletKind> { m.map(|m| m.0.iter().map(|x| x.kind).collect()).unwrap_or_default() };
                let (mine, theirs) = (feelings(player.6), feelings(listener.6));
                let outcome = crate::conversation::decide(
                    social,
                    &crate::conversation::Judging {
                        actor: player.0,
                        target: listener.0,
                        actor_moodlets: &mine,
                        target_moodlets: &theirs,
                        liking: rel.friendship,
                        relationship: rel.state(),
                        stc: rel.stc,
                        target_mood: listener.5.0,
                        charisma: player.2.0.get("Charisma").map(|v| *v as u32),
                        partner_elsewhere: listener.3.partner().is_some_and(|(e, _)| e != me),
                        partners: matches!(rel.status, RelStatus::Partner | RelStatus::Engaged | RelStatus::Married),
                        kin: false,
                        repetition: memories.0.entry(me).or_default().before(social, now),
                        actor_member: player.7,
                        target_member: listener.7,
                        holiday: matches!(holiday, Some("Snowflake Day" | "Love Day")),
                        boss_hears: None,
                        reading: false,
                    },
                );
                memories.0.entry(me).or_default().after(social, now);
                // How it went, for both of them: the conversation, liking and the flags.
                let (liking, stc) = crate::conversation::effect(social, rel.friendship, rel.stc, &outcome, player.0, listener.0);
                for (rels, other) in [(&mut player.3, to), (&mut listener.3, me)] {
                    rels.add(other, liking, 0.0);
                    let e = rels.entry(other);
                    e.stc = stc;
                    crate::conversation::apply_bits(e, &outcome);
                }
                info!("{} serenades {}: {:?}, liking {liking:+.1}", player.0.first, listener.0.first, outcome.result);
                let (actor, target, accepted) = (me, to, outcome.accepted);
                commands.queue(move |w: &mut World| crate::dreams::social(w, actor, target, SOCIAL_KEY, accepted, None));
                if let Some(level) = crate::conversation::model(social).map(|m| m.jealousy).filter(|l| *l > 0) {
                    commands.queue(move |w: &mut World| {
                        w.write_message(crate::jealousy::Romanced { actor, target, level, accepted });
                    });
                }
                if crate::conversation::rebuffed(social, &outcome) {
                    commands.entity(to).insert((Listening, ActionClip::new(Some(TURNED_DOWN), WAITS)));
                    Stage::TurnedDown(now + TURNING_DOWN)
                } else {
                    commands.entity(to).insert((Listening, ActionClip::new(Some(TAKEN_WELL), LISTENS)));
                    dreams.write(crate::dreams::DreamEvent { other: Some(to), ..crate::dreams::DreamEvent::new(me, happening(skill)) });
                    Stage::Playing
                }
            }
            (Stage::Playing, _) => {
                listener.4.add(SOCIAL, LISTENING_SOCIAL * passed / 60.0);
                continue;
            }
            (Stage::TurnedDown(till), _) => {
                if now >= till {
                    finish(&mut player.1);
                }
                continue;
            }
        };
        if let Ok(mut s) = serenading.get_mut(me) {
            s.stage = next;
        }
    }
}

/// The serenade's over: they put the instrument down.
fn finish(queue: &mut ActionQueue) {
    if let Some(a) = queue.0.front_mut() {
        a.completed = true;
    }
}

/// The listener goes back to what they were about.
fn dismiss(queue: &mut ActionQueue, player: Entity) {
    for a in queue.0.iter_mut().filter(|a| a.serenade == Some(player) && a.label.starts_with("Listen to ")) {
        a.cancel = true;
    }
}

/// SERENADE=1 (tests): the selected Sim, as good as level ten, serenades someone they've a romance
/// with on an instrument about; SERENADE=cold: someone who can't stand them just now.
#[allow(clippy::type_complexity)]
fn serenade_test(
    mut done: Local<bool>,
    time: Res<Time>,
    selected: Query<Entity, With<crate::sim::Selected>>,
    mut sims: Query<(&Sim, &mut ActionQueue, &mut Skills, &mut Relationships)>,
    listeners: Listeners,
    objects: Query<(Entity, &GameObject, &crate::interact::UsedBy)>,
) {
    if *done || time.elapsed_secs() < 6.0 {
        return;
    }
    let Ok(how) = std::env::var("SERENADE") else { return };
    let Ok(me) = selected.single() else { return };
    let Some((instrument, def)) = objects.iter().find_map(|(e, o, _)| Some((e, interactions_for(o.kind).iter().position(|d| d.special == Special::Serenade)?))) else { return };
    let Some((to, name)) = sims.get(me).ok().and_then(|s| listeners.of(me, s.3).into_iter().next()) else { return };
    // (Anyone else at it called off first, and let to put it down.)
    let mut busy = objects.get(instrument).is_ok_and(|o| o.2.0.is_some_and(|by| by != me));
    for (_, mut q, ..) in &mut sims {
        for a in q.0.iter_mut().filter(|a| a.serenade.is_none() && matches!(a.kind, ActionKind::Object { target, .. } if target == instrument)) {
            a.cancel = true;
            busy = true;
        }
    }
    if busy {
        return;
    }
    for (a, b) in [(me, to), (to, me)] {
        if let Ok(mut s) = sims.get_mut(a)
            && how == "cold"
        {
            let r = s.3.entry(b);
            r.friendship = -80.0;
            r.stc = crate::conversation::Stc { commodity: crate::conversation::Commodity::Insulting, value: 600.0 };
        }
    }
    if let Ok(mut s) = sims.get_mut(me) {
        for sk in ["Guitar", "Piano", "Drums", "LaserHarp"] {
            s.2.0.insert(sk, 10.0);
        }
        let mut action = Action::new(SERENADE, ActionKind::Object { target: instrument, def }, false);
        action.serenade = Some(to);
        s.1.0.clear();
        s.1.push_player(action);
        info!("serenade test: {} serenades {name}", s.0.first);
    }
    *done = true;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listen(player: Entity) -> Action {
        let mut a = Action::new(listen_label("Jack"), ActionKind::GoHere(Vec2::ZERO, 1), true);
        a.serenade = Some(player);
        a
    }

    #[test]
    fn only_a_romance_is_serenaded() {
        assert!(!may_serenade(&Relationship { friendship: 90.0, ..default() }));
        assert!(may_serenade(&Relationship { romantic: true, ..default() }));
        assert!(may_serenade(&Relationship { status: RelStatus::Married, ..default() }));
        assert!(!may_serenade(&Relationship { romantic: true, status: RelStatus::Ex, ..default() }));
    }

    #[test]
    fn a_listeners_there_once_they_are_at_it_and_free_when_its_over() {
        let mut world = World::new();
        let (player, other) = (world.spawn_empty().id(), world.spawn_empty().id());
        let mut q = ActionQueue::default();
        assert_eq!(listening_to(&q, player), None);
        q.0.push_back(listen(player));
        assert_eq!(listening_to(&q, player), Some(false), "on the way");
        q.0[0].phase = Phase::Running(0.0);
        assert_eq!(listening_to(&q, player), Some(true));
        assert_eq!(listening_to(&q, other), None);
        dismiss(&mut q, other);
        assert_eq!(listening_to(&q, player), Some(true));
        dismiss(&mut q, player);
        assert_eq!(listening_to(&q, player), None);
    }

    #[test]
    fn each_instrument_has_its_own_happening() {
        assert_eq!(happening("Guitar"), "kGuitarSerenaded");
        assert_eq!(happening("Piano"), "kPianoSerenaded");
    }
}
