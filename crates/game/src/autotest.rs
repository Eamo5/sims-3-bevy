//! Command-line driven automation used for testing without a human at the keyboard:
//!   --world <name>          skip the menu and load this world
//!   --screenshot <path>     save a screenshot after the game has been running a while
//!   --shot-delay <secs>     seconds in-game before the screenshot (default 8)
//!   --cam x,z,dist,yaw,pitch  initial camera placement
//!   --exit-after-shot       quit once the screenshot is written
//!   --view-level <n>        floor of the house to view (PageUp / PageDown in play)
//!   --speed <0-3>           game speed once playing
//!   --hour <h>              start the day at this hour
//!   --save-at <secs>        save the game after this long in play
//!   --load <n>              load the n-th most recent save from the main menu

use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};

use crate::AppState;
use crate::camera::{CameraStart, SimsCamera};
use crate::data::{SelectedWorld, WorldList};

#[derive(Resource, Default, Clone)]
pub struct AutoArgs {
    pub world: Option<String>,
    pub screenshot: Option<String>,
    pub shot_delay: f32,
    pub cam: Option<[f32; 5]>,
    pub exit_after: bool,
    pub showroom: Option<(usize, usize)>,
    pub lot: Option<String>,
    pub portrait: bool,
    pub action: Option<String>,
    /// `--place <script class part>`: put that catalog object beside the selected Sim.
    pub place: Option<String>,
    /// `--paint`: repaper the house's indoor walls and recover its ground floor.
    pub paint: bool,
    /// `--build <x,z,w,d>`: build a room there (lot tiles) with a door and a window.
    pub build: Option<[i32; 4]>,
    /// `--knock <x0,z0,x1,z1>`: knock down the walls along that grid line.
    pub knock: Option<[i32; 4]>,
    /// `--follow`: the camera keeps the selected Sim in view.
    pub follow: bool,
    /// `--home-after <seconds>`: the selected Sim, out on a community lot, heads home.
    pub home_after: Option<f32>,
    /// `--use <ObjectKind>`: once out on a lot (or at once, at home), the selected Sim uses the
    /// nearest object of that kind there.
    pub use_kind: Option<String>,
    /// `--storey`: after `--build`, stairs up inside the room, a floor and room above, and the
    /// selected Sim sent upstairs.
    pub storey: bool,
    /// `--relations`: open the Relationships panel.
    pub relations: bool,
    /// `--balloon <kind>:<icon>[:<axis>]`: keep showing this balloon over the selected Sim
    /// (kind thought / speech / dream; axis 1 like, 2 dislike).
    pub balloon: Option<String>,
    /// `--family <name>`: play this town family.
    pub family: Option<String>,
    /// `--select <first name>`: select this household member.
    pub select: Option<String>,
    pub ui_flow: Option<String>,
    pub view_level: Option<u8>,
    pub speed: Option<usize>,
    pub hour: Option<f64>,
    pub save_at: Option<f32>,
    pub load: Option<usize>,
}

impl AutoArgs {
    pub fn from_env() -> Self {
        let mut a = AutoArgs { shot_delay: 8.0, ..default() };
        let args: Vec<String> = std::env::args().collect();
        let mut i = 1;
        while i < args.len() {
            let next = args.get(i + 1).cloned();
            match args[i].as_str() {
                "--world" => a.world = next,
                "--screenshot" => a.screenshot = next,
                "--shot-delay" => a.shot_delay = next.and_then(|s| s.parse().ok()).unwrap_or(8.0),
                "--cam" => {
                    a.cam = next.and_then(|s| {
                        let v: Vec<f32> = s.split(',').filter_map(|x| x.parse().ok()).collect();
                        (v.len() == 5).then(|| [v[0], v[1], v[2], v[3], v[4]])
                    })
                }
                "--lot" => a.lot = next,
                "--do" => a.action = next,
                "--place" => a.place = next,
                "--build" | "--knock" => {
                    let v: Vec<i32> = next.as_deref().unwrap_or("").split(',').filter_map(|s| s.trim().parse().ok()).collect();
                    let v = (v.len() == 4).then(|| [v[0], v[1], v[2], v[3]]);
                    if args[i] == "--build" {
                        a.build = v;
                    } else {
                        a.knock = v;
                    }
                }
                "--balloon" => a.balloon = next,
                "--family" => a.family = next,
                "--select" => a.select = next,
                "--ui-flow" => a.ui_flow = next,
                // (0: the selected Sim's; "basement": a basement's storey.)
                "--view-level" => a.view_level = next.and_then(|s| if s == "basement" { Some(BASEMENT_VIEW) } else { s.parse().ok() }),
                "--speed" => a.speed = next.and_then(|s| s.parse().ok()),
                "--hour" => a.hour = next.and_then(|s| s.parse().ok()),
                "--save-at" => a.save_at = next.and_then(|s| s.parse().ok()),
                "--load" => a.load = next.and_then(|s| s.parse().ok()),
                "--home-after" => a.home_after = next.and_then(|s| s.parse().ok()),
                "--use" => a.use_kind = next,
                "--showroom" => {
                    a.showroom = next.and_then(|s| {
                        let mut it = s.split(',').filter_map(|x| x.parse().ok());
                        Some((it.next()?, it.next().unwrap_or(0)))
                    })
                }
                "--portrait" => {
                    a.portrait = true;
                    i += 1;
                    continue;
                }
                "--paint" => {
                    a.paint = true;
                    i += 1;
                    continue;
                }
                "--follow" => {
                    a.follow = true;
                    i += 1;
                    continue;
                }
                "--storey" => {
                    a.storey = true;
                    i += 1;
                    continue;
                }
                "--relations" => {
                    a.relations = true;
                    i += 1;
                    continue;
                }
                "--exit-after-shot" => {
                    a.exit_after = true;
                    i += 1;
                    continue;
                }
                _ => {
                    i += 1;
                    continue;
                }
            }
            i += 2;
        }
        a
    }
}

pub struct AutoTestPlugin;

/// Input scripts and their assertions share time since entering Live Mode, not load time.
#[derive(Default)]
pub struct InputTimeline;

fn tick_input_timeline(time: Res<Time>, mut timeline: ResMut<Time<InputTimeline>>) {
    timeline.advance_by(time.delta());
}

#[cfg(test)]
mod timeline_tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn loading_time_does_not_advance_live_input_scripts() {
        let mut app = App::new();
        app.init_resource::<Time>().init_resource::<Time<InputTimeline>>()
            .add_systems(Update, tick_input_timeline);
        // The application has spent two minutes loading before Live systems begin.
        app.world_mut().resource_mut::<Time>().advance_by(Duration::from_secs(120));
        app.world_mut().resource_mut::<Time>().advance_by(Duration::from_millis(16));
        app.update();
        assert_eq!(app.world().resource::<Time<InputTimeline>>().elapsed(), Duration::from_millis(16));
        app.world_mut().resource_mut::<Time>().advance_by(Duration::from_secs(5));
        app.update();
        assert_eq!(app.world().resource::<Time<InputTimeline>>().elapsed(), Duration::from_millis(5016));
    }
}

impl Plugin for AutoTestPlugin {
    fn build(&self, app: &mut App) {
        let args = AutoArgs::from_env();
        if let Some(c) = args.cam {
            app.insert_resource(CameraStart(Vec3::new(c[0], 0.0, c[1])));
        }
        app.insert_resource(args)
            .init_resource::<Time<InputTimeline>>()
            .add_systems(OnEnter(crate::PlayMode::Live), |mut time: ResMut<Time<InputTimeline>>| { *time = Time::default(); })
            .add_systems(First, tick_input_timeline.after(bevy::time::TimeSystems).run_if(in_state(crate::PlayMode::Live)))
            .add_systems(Update, list_cams)
            .add_systems(Update, auto_pick_world.run_if(in_state(AppState::MainMenu)))
            .add_systems(Update, (apply_cam, watch_insect, ask_question, (keep_hungry, all_use, set_grime, dresser_menu), wear_uniform, give_items, make_mess, show_uniforms, auto_terrain, auto_sculpt, (run_out, give_topics, give_homework), face_hook, shots_every, (show_designs, show_style), walls_hook, hang_paintings, buy_close, diving_board, route_debug, near_debug).run_if(in_state(crate::PlayMode::Live)))
            .add_systems(Update, (strand_swimmers, sim_cam).run_if(in_state(crate::PlayMode::Live)))
            .add_systems(PreUpdate, press_key.after(bevy::input::InputSystems).before(crate::buy::toggle_buy).run_if(in_state(crate::PlayMode::Live)))
            .add_systems(PreUpdate, hold_shift.after(bevy::input::InputSystems))
            .add_systems(Update, swim_to_test.run_if(in_state(crate::PlayMode::Live)))
            .add_systems(PreUpdate, buy_pick.after(bevy::ui::UiSystems::Focus).run_if(in_state(crate::PlayMode::Live)))
            .add_systems(Update, know_people.run_if(in_state(crate::PlayMode::Live)))
            .add_systems(Update, load_shot.run_if(in_state(AppState::Loading)))
            .add_systems(Update, game_popup.run_if(in_state(crate::PlayMode::Live)))
            .add_systems(Update, options_dialog)
            .add_systems(Update, give_skill.run_if(in_state(crate::PlayMode::Live)))
            .add_systems(Update, ask_question_hook.run_if(in_state(crate::PlayMode::Live)))
            .add_systems(PreUpdate, ui_click.after(bevy::ui::UiSystems::Focus).run_if(in_state(crate::PlayMode::Live)))
            .add_systems(PreUpdate, ui_right_click.after(bevy::ui::UiSystems::Focus).run_if(in_state(crate::PlayMode::Live)))
            .add_systems(PreUpdate, pointer_script.after(bevy::input::InputSystems).before(bevy::ui::UiSystems::Focus).run_if(in_state(crate::PlayMode::Live)))
            .add_systems(PreUpdate, key_script.after(bevy::input::InputSystems).before(crate::options::game_menu_key).before(crate::buy::toggle_buy).run_if(in_state(crate::PlayMode::Live)))
            // Observe furniture after gameplay's deferred restore/despawn commands apply.
            .add_systems(PostUpdate, buy_move_test.run_if(in_state(crate::PlayMode::Live)))
            .add_systems(PostUpdate, buy_history_test.run_if(in_state(crate::PlayMode::Live)))
            .add_systems(PostUpdate, buy_design_test.run_if(in_state(crate::PlayMode::Live)))
            .add_systems(PostUpdate, build_navigation_test.run_if(in_state(crate::PlayMode::Live)))
            .add_systems(Update, wall_snap_test.run_if(in_state(crate::PlayMode::Live)))
            .add_systems(PreUpdate, build_history_test.after(bevy::input::InputSystems).after(bevy::ui::UiSystems::Focus).run_if(in_state(crate::PlayMode::Live)))
            .add_systems(Update, auto_screenshot.run_if(in_state(AppState::InGame)))
            // (With no town to load, the main menu's picture.)
            .add_systems(Update, auto_screenshot.run_if(in_state(AppState::MainMenu)).run_if(|a: Res<AutoArgs>| a.world.is_none() && a.load.is_none()))
            .add_systems(Update, portrait_cam.run_if(in_state(crate::PlayMode::Live)))
            .add_systems(Update, auto_action.run_if(in_state(crate::PlayMode::Live)))
            .add_systems(Update, auto_place.run_if(in_state(crate::PlayMode::Live)))
            .add_systems(Update, auto_paint.run_if(in_state(crate::PlayMode::Live)))
            .add_systems(Update, auto_build.run_if(in_state(crate::PlayMode::Live)))
            .add_systems(Update, auto_fence.run_if(in_state(crate::PlayMode::Live)))
            .add_systems(Update, auto_gate_route.run_if(in_state(crate::PlayMode::Live)))
            .add_systems(Update, (auto_reach, auto_pick, auto_leftovers, auto_skill).run_if(in_state(crate::PlayMode::Live)))
            .add_systems(PreUpdate, auto_click_use.after(bevy::input::InputSystems).before(bevy::ui::UiSystems::Focus).run_if(in_state(crate::PlayMode::Live)))
            .add_systems(Update, auto_balloon.run_if(in_state(crate::PlayMode::Live)))
            .add_systems(
                Update,
                (|mut commands: Commands, args: Res<AutoArgs>, mut p: ResMut<crate::relations::RelationsPanel>, mut j: ResMut<crate::collecting::JournalPanel>, mut done: Local<bool>, time: Res<Time>| {
                    if args.relations && !*done {
                        *done = true;
                        p.open = true;
                        // (FAMILY_TREE=1: the family tree too.)
                        p.with_tree = std::env::var("FAMILY_TREE").is_ok();
                    }
                    // SIMTAB=<Skills|Career|Simology>: that tab of the Sim panel.
                    if let Ok(t) = std::env::var("SIMTAB") {
                        commands.queue(move |w: &mut World| {
                            let tab = crate::simpanel::SimTab::ALL.into_iter().find(|x| x.label().eq_ignore_ascii_case(&t)).unwrap_or_default();
                            if *w.resource::<crate::simpanel::SimTab>() != tab {
                                *w.resource_mut::<crate::simpanel::SimTab>() = tab;
                            }
                        });
                    }
                    // JOURNAL_SKILL=<skill>: that skill's journal open in the Skills tab;
                    // JOURNAL_GIVE=<tally>=<n>,...: the selected Sim's journal with those
                    // tallies (once).
                    if let Some(skill) = std::env::var("JOURNAL_SKILL").ok().and_then(|s| crate::save::SKILLS.iter().find(|k| k.eq_ignore_ascii_case(&s)).copied()) {
                        commands.queue(move |w: &mut World| {
                            if w.resource::<crate::simpanel::OpenJournal>().0 != Some(skill) {
                                w.resource_mut::<crate::simpanel::OpenJournal>().0 = Some(skill);
                            }
                        });
                    }
                    if let Ok(v) = std::env::var("JOURNAL_GIVE") {
                        commands.queue(move |w: &mut World| {
                            let mut q = w.query_filtered::<(Entity, Option<&crate::journal::SkillJournal>), With<crate::sim::Selected>>();
                            let Some((e, None)) = q.iter(w).next().map(|(e, j)| (e, j.cloned())) else { return };
                            let mut j = crate::journal::SkillJournal::default();
                            for (k, n) in v.split(',').filter_map(|p| p.split_once('=')) {
                                j.tally.insert(k.trim().to_string(), n.trim().parse().unwrap_or(0.0));
                            }
                            w.entity_mut(e).insert(j);
                        });
                    }
                    // BUYTAB=<category>: buy mode open on that tab.
                    // (Held open, till BUY_CLOSE_AT if that's asked for.)
                    if let Ok(t) = std::env::var("BUYTAB")
                        && time.elapsed_secs() > 6.0
                        && std::env::var("BUY_CLOSE_AT").ok().and_then(|v| v.parse::<f32>().ok()).is_none_or(|close| time.elapsed_secs() < close)
                    {
                        commands.queue(move |w: &mut World| {
                            let paint = crate::buy::PAINT_TABS.iter().position(|c| c.eq_ignore_ascii_case(&t)).map(|i| crate::buy::CATEGORIES.len() + i);
                            if let Some(i) = crate::buy::CATEGORIES.iter().position(|c| c.eq_ignore_ascii_case(&t)).or(paint) {
                                let mut b = w.resource_mut::<crate::buy::BuyMode>();
                                if !b.active || b.category != i {
                                    b.show(i);
                                }
                            }
                        });
                    }
                    // JOURNAL=<seconds>: the collection journal opens then.
                    if let Some(t) = std::env::var("JOURNAL").ok().and_then(|t| t.parse::<f32>().ok())
                        && time.elapsed_secs() > t
                        && !j.open
                    {
                        j.open = true;
                    }
                })
                .run_if(in_state(crate::PlayMode::Live)),
            )
            .add_systems(Update, auto_view_level.run_if(in_state(crate::PlayMode::Live)))
            .add_systems(
                Update,
                // --use <Kind>[:<interaction>]: the selected Sim uses the nearest such object (the
                // named interaction, or its first); USE_REPEAT=1 queues it again whenever they're
                // idle. SKILL=<skill>:<level> sets a skill first.
                (|args: Res<AutoArgs>,
                  mut done: Local<bool>,
                  time: Res<Time>,
                  mut sel: Query<(&mut crate::interact::ActionQueue, &Transform, Option<&crate::visit::OnLot>, &mut crate::interact::Skills), With<crate::sim::Selected>>,
                  objects: Query<(Entity, &crate::interact::GameObject, &Transform, Option<&crate::visit::LotObject>)>,
                  mut commands: Commands,
                  named: Query<(Entity, &crate::sim::Sim, Has<crate::sim::HouseholdMember>, Has<crate::interact::OffLot>)>| {
                    let Some(first) = &args.use_kind else { return };
                    let Ok((mut q, tf, on, mut skills)) = sel.single_mut() else { return };
                    // THEN_USE=<Kind>:<interaction>: once that's done, this.
                    let mut want = first.clone();
                    if *done
                        && q.0.is_empty()
                        && let Ok(then) = std::env::var("THEN_USE")
                        && let Some(kind) = then.split(':').next()
                        && objects.iter().any(|(_, o, _, _)| format!("{:?}", o.kind).eq_ignore_ascii_case(kind))
                    {
                        // SAFETY: a test setting, read only here, on this thread; cleared once used.
                        unsafe { std::env::remove_var("THEN_USE") };
                        want = then;
                        *done = false;
                    }
                    if *done && std::env::var("USE_REPEAT").is_ok() && q.0.is_empty() {
                        *done = false;
                    }
                    if *done || time.elapsed_secs() < 8.0 {
                        return;
                    }
                    if let Some((s, l)) = std::env::var("SKILL").ok().and_then(|v| v.split_once(':').map(|(s, l)| (s.to_string(), l.parse::<f32>().unwrap_or(0.0))))
                        && let Some(name) = crate::save::SKILLS.iter().find(|n| n.eq_ignore_ascii_case(&s))
                    {
                        let v = skills.0.entry(name).or_insert(0.0);
                        *v = v.max(l);
                    }
                    if args.action.as_deref().is_some_and(|a| a.starts_with("Visit:")) && on.is_none() {
                        return;
                    }
                    // (`--use Go:<x>,<z>`: a walk there, on the ground; `GoBy:<dx>,<dz>`, that far from
                    // where they stand.)
                    let by = want.starts_with("GoBy:").then(|| Vec2::new(tf.translation.x, tf.translation.z)).unwrap_or_default();
                    if let Some((x, z)) = want.strip_prefix("Go:").or_else(|| want.strip_prefix("GoBy:")).and_then(|v| v.split_once(',')).and_then(|(x, z)| Some((x.trim().parse::<f32>().ok()? + by.x, z.trim().parse::<f32>().ok()? + by.y))) {
                        *done = true;
                        info!("use test: Go Here {x},{z}");
                        q.0.clear();
                        q.push_player(crate::interact::Action::new("Go Here", crate::interact::ActionKind::GoHere(Vec2::new(x, z), 1), false));
                        return;
                    }
                    // (`--use Help:<first name>`: they have homework, and are helped with it.)
                    if let Some(who) = want.strip_prefix("Help:")
                        && let Some((t, ..)) = named.iter().find(|(_, s, ..)| s.first.eq_ignore_ascii_case(who))
                        && let Some(i) = crate::social::SOCIALS.iter().position(|s| s.effect == crate::social::SocialEffect::HelpHomework)
                    {
                        *done = true;
                        info!("use test: Help with Homework ({who})");
                        commands.entity(t).insert(crate::rabbitholes::Homework::default());
                        q.0.clear();
                        q.push_player(crate::interact::Action::new("Help with Homework", crate::interact::ActionKind::Social { target: t, social: i }, false));
                        return;
                    }
                    // (`--use Invite`: someone they know, away at home, is invited over.)
                    if want.eq_ignore_ascii_case("invite") {
                        if let Some((t, s, ..)) = named.iter().find(|(_, _, member, away)| !member && *away) {
                            info!("use test: inviting {} over", s.full_name());
                            q.0.clear();
                            q.push_player(crate::interact::Action::new("Invite Over", crate::interact::ActionKind::Invite { target: t }, false));
                            *done = true;
                        }
                        return;
                    }
                    // (`--use Outdoor:<snowman|angel|catch>`: that, a couple of metres off.)
                    if let Some(w) = want.strip_prefix("Outdoor:") {
                        let what = match w {
                            "snowman" => crate::seasonal::Outdoor::Snowman,
                            "angel" => crate::seasonal::Outdoor::SnowAngel,
                            "rain" => crate::seasonal::Outdoor::CatchRain,
                            _ => crate::seasonal::Outdoor::CatchSnow,
                        };
                        *done = true;
                        info!("use test: {}", what.label());
                        q.0.clear();
                        let at = tf.translation + Vec3::new(2.0, 0.0, 2.0);
                        q.push_player(crate::interact::Action::new(what.label(), crate::interact::ActionKind::Outdoor { at: Vec2::new(at.x, at.z), level: 1, what }, false));
                        return;
                    }
                    // (`--use Jog`: out jogging.)
                    if want.eq_ignore_ascii_case("jog") {
                        *done = true;
                        info!("use test: Go Jogging");
                        q.0.clear();
                        q.push_player(crate::interact::Action::new("Go Jogging", crate::interact::ActionKind::Jog { home: Vec2::ZERO }, false));
                        return;
                    }
                    let lot = on.map(|l| l.0);
                    let want = want.to_ascii_lowercase();
                    let (want, named) = want.split_once(':').map_or((want.as_str(), None), |(k, n)| (k, Some(n)));
                    let best = objects
                        .iter()
                        // (USE_NAME=<part of its name>: that one of them.)
                        .filter(|(_, o, _, _)| std::env::var("USE_NAME").map_or(true, |n| o.name.to_ascii_lowercase().contains(&n.to_ascii_lowercase())))
                        .filter(|(_, o, _, l)| format!("{:?}", o.kind).to_ascii_lowercase() == want && l.map(|l| l.0) == lot)
                        .min_by(|a, b| a.2.translation.distance(tf.translation).total_cmp(&b.2.translation.distance(tf.translation)));
                    if let Some((e, o, ..)) = best
                        && let Some((i, d)) = crate::interact::interactions_for(o.kind).iter().enumerate().find(|(_, d)| named.is_none_or(|n| d.name.eq_ignore_ascii_case(n)))
                    {
                        *done = true;
                        info!("use test: {} on the {} ({e:?})", d.name, o.name);
                        q.0.clear();
                        q.push_player(crate::interact::Action::new(d.name, crate::interact::ActionKind::Object { target: e, def: i }, false));
                    }
                })
                .run_if(in_state(crate::PlayMode::Live)),
            )
            .add_systems(
                Update,
                (|args: Res<AutoArgs>,
                  time: Res<Time>,
                  mut since: Local<Option<f32>>,
                  mut done: Local<bool>,
                  mut sel: Query<&mut crate::interact::ActionQueue, (With<crate::sim::Selected>, With<crate::visit::OnLot>)>| {
                    let Some(after) = args.home_after else { return };
                    let t0 = *since.get_or_insert(time.elapsed_secs());
                    if *done || time.elapsed_secs() - t0 < after {
                        return;
                    }
                    if let Ok(mut q) = sel.single_mut() {
                        *done = true;
                        q.0.clear();
                        q.push_player(crate::interact::Action::new("Go Home", crate::interact::ActionKind::GoHomeFromLot, false));
                    }
                })
                .run_if(in_state(crate::PlayMode::Live)),
            )
            .add_systems(
                Update,
                (|mut commands: Commands,
                  args: Res<AutoArgs>,
                  sel: Query<(&Transform, &crate::interact::ActionQueue, Option<&crate::visit::OnLot>), With<crate::sim::Selected>>,
                  named: Query<(&Transform, &crate::interact::ActionQueue, Option<&crate::visit::OnLot>, &crate::sim::Sim)>,
                  mut cam: Query<&mut SimsCamera>,
                  mut last: Local<f32>,
                  time: Res<Time>,
                  (bobs, globals): (Query<&crate::sim::PlumbobRef, With<crate::sim::Selected>>, Query<&GlobalTransform>)| {
                    if !args.follow || time.elapsed_secs() - *last < 2.0 {
                        return;
                    }
                    if *last == 0.0 {
                        commands.insert_resource(crate::opportunities::AutoDecline);
                    }
                    *last = time.elapsed_secs();
                    // (FOLLOW_NAME=<name>: whoever has that first or last name, while they're about.)
                    let who = std::env::var("FOLLOW_NAME").ok().and_then(|n| named.iter().find(|s| s.3.first == n || s.3.last == n).map(|s| (s.0, s.1, s.2)));
                    if let (Some((tf, q, on)), Ok(mut c)) = (who.or(sel.single().ok()), cam.single_mut()) {
                        c.look_at(tf.translation);
                        // (FOLLOW_HEAD=1: at the selected Sim's head, under the plumbob, where a clip
                        // has carried it: in the bath.)
                        if who.is_none()
                            && std::env::var("FOLLOW_HEAD").is_ok()
                            && let Some(b) = bobs.single().ok().and_then(|b| globals.get(b.0).ok())
                        {
                            c.look_at(b.translation());
                        }
                        if let Some(d) = std::env::var("FOLLOW_DIST").ok().and_then(|d| d.parse::<f32>().ok()) {
                            c.distance = d;
                        }
                        // (FOLLOW_YAW / FOLLOW_PITCH: from which way, how steeply.)
                        if let Some(y) = std::env::var("FOLLOW_YAW").ok().and_then(|d| d.parse::<f32>().ok()) {
                            c.yaw = y;
                        }
                        if let Some(p) = std::env::var("FOLLOW_PITCH").ok().and_then(|d| d.parse::<f32>().ok()) {
                            c.pitch = p;
                        }
                        info!(
                            "follow: at {:.1},{:.1},{:.1} on lot {:?} doing {:?}",
                            tf.translation.x,
                            tf.translation.y,
                            tf.translation.z,
                            on.map(|l| l.0),
                            q.0.front().map(|a| (&a.label, a.phase))
                        );
                    }
                })
                .run_if(in_state(crate::PlayMode::Live)),
            )
            .add_systems(Update, auto_speed.run_if(in_state(crate::PlayMode::Live)))
            .add_systems(Update, look_kind.run_if(in_state(crate::PlayMode::Live)))
            .add_systems(Update, queue_log.run_if(in_state(crate::PlayMode::Live)))
            .add_systems(Update, queue_diff.run_if(in_state(crate::PlayMode::Live)))
            .add_systems(Update, zoom_shots.run_if(in_state(crate::PlayMode::Live)))
            .add_systems(Update, spin_shots.run_if(in_state(crate::PlayMode::Live)))
            .add_systems(Update, (idle_shots, react_shots, face_shots, spawn_shots, note_hook).run_if(in_state(crate::PlayMode::Live)))
            .add_systems(Update, auto_save.run_if(in_state(crate::PlayMode::Live)))
            .add_systems(Update, auto_switch.run_if(in_state(crate::PlayMode::Live)))
            .add_systems(Update, auto_load.run_if(in_state(AppState::MainMenu)))
            .add_systems(PreUpdate, ui_flow.after(bevy::ui::UiSystems::Focus))
            .add_systems(PreUpdate, auto_move_house.after(bevy::ui::UiSystems::Focus).run_if(in_state(crate::PlayMode::ChooseLot)))
            .add_systems(OnEnter(AppState::InGame), showroom)
            .add_systems(Update, (show_layouts, layout_tree, edges_at).run_if(in_state(crate::PlayMode::Live)));
    }
}

/// UI_EDGE=<x> (tests): fifteen seconds in, every piece of the interface seen with its left or
/// right edge within two pixels of that column of the screen (as in a screenshot): where it is,
/// its window's id and its parents', and what it draws. For finding what leaves a line there.
#[allow(clippy::type_complexity)]
fn edges_at(
    time: Res<Time>,
    mut done: Local<bool>,
    nodes: Query<(Entity, &ComputedNode, &bevy::ui::UiGlobalTransform, &InheritedVisibility, Option<&ImageNode>, Option<&BackgroundColor>, Option<&BorderColor>)>,
    (windows, up): (Query<&crate::layout::UiWin>, Query<&ChildOf>),
) {
    let Some(x) = std::env::var("UI_EDGE").ok().and_then(|v| v.parse::<f32>().ok()) else { return };
    if *done || time.elapsed_secs() < 15.0 {
        return;
    }
    *done = true;
    for (e, node, tf, seen, image, back, border) in &nodes {
        if !seen.get() || node.size.min_element() <= 0.0 {
            continue;
        }
        let (at, half) = (tf.translation, node.size * 0.5);
        let (left, right) = (at.x - half.x, at.x + half.x);
        if (left - x).abs() > 2.0 && (right - x).abs() > 2.0 {
            continue;
        }
        let line: Vec<String> = std::iter::once(e).chain(up.iter_ancestors(e)).map(|p| windows.get(p).map_or("-".into(), |w| format!("{:08x}", w.0))).collect();
        let draws = match (image, back.filter(|b| b.0.alpha() > 0.0), border.filter(|b| b.left.alpha() > 0.0)) {
            (Some(i), ..) => format!("picture {:?}", i.image_mode).chars().take(60).collect(),
            (_, Some(b), _) => format!("colour {:?}", b.0),
            (_, _, Some(_)) => "a border".to_string(),
            _ => "nothing itself".to_string(),
        };
        info!("edge: x {left:.2} to {right:.2}, y {:.1} to {:.1}, {draws}, in {}", at.y - half.y, at.y + half.y, line.join(" < "));
    }
}

fn auto_pick_world(
    args: Res<AutoArgs>,
    worlds: Res<WorldList>,
    mut commands: Commands,
    mut next: ResMut<NextState<AppState>>,
    mut done: Local<bool>,
) {
    if *done {
        return;
    }
    let Some(name) = &args.world else { return };
    *done = true;
    let lname = name.to_ascii_lowercase();
    if let Some(w) = worlds.0.iter().find(|w| w.name.to_ascii_lowercase().contains(&lname)) {
        commands.insert_resource(SelectedWorld(w.clone()));
        let mut pending = crate::home::PendingHousehold::random();
        if let Some(fam) = &args.family {
            let root = s3bake::default_root();
            let stem = w.path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            let _ = s3bake::ensure_premades(&root, &w.path, &stem);
            let want = fam.to_ascii_lowercase();
            match s3bake::load_premades(&root, &stem).and_then(|p| p.playable().find(|h| h.name.to_ascii_lowercase().contains(&want)).cloned()) {
                Some(h) => {
                    pending.members = h.members.iter().map(crate::premade::to_sim).collect();
                    pending.last_name = h.name.clone();
                    pending.premade = Some(h);
                }
                None => warn!("--family {fam}: no such family in {}", w.name),
            }
        }
        // TIES=<i>-<j>:<Spouses|Partners|Siblings|ParentOf|ChildOf>[;...]: what the new
        // household's Sims are to each other.
        if let Ok(v) = std::env::var("TIES") {
            let ties = v
                .split(';')
                .filter_map(|t| {
                    let (pair, kind) = t.split_once(':')?;
                    let (i, j) = pair.split_once('-')?;
                    let (a, b) = (pending.members.get(i.parse::<usize>().ok()?)?.id, pending.members.get(j.parse::<usize>().ok()?)?.id);
                    let kind = crate::family::Tie::ALL.into_iter().find(|k| format!("{k:?}").eq_ignore_ascii_case(kind))?;
                    Some((a, b, kind))
                })
                .collect();
            commands.insert_resource(crate::family::HouseholdTies { members: pending.members.iter().map(|m| m.id).collect(), ties });
        }
        commands.insert_resource(pending);
        next.set(AppState::Loading);
    } else {
        warn!("--world {name}: no such world");
    }
}

/// ASK=<Reward|LifetimeWish>@<seconds>: that question put to the selected Sim then (the
/// reward shop with 25,000 lifetime happiness to spend).
fn ask_question_hook(
    time: Res<Time>,
    mut questions: ResMut<crate::dialog::Questions>,
    ui: Option<Res<crate::icons::GameUi>>,
    mut sel: Query<(Entity, &crate::sim::Sim, Option<&mut crate::wishes::Wishes>), With<crate::sim::Selected>>,
    mut done: Local<bool>,
) {
    let Some((what, at)) = std::env::var("ASK").ok().and_then(|v| v.split_once('@').map(|(w, t)| (w.to_string(), t.parse::<f32>().unwrap_or(6.0)))) else { return };
    if *done || time.elapsed_secs() < at {
        return;
    }
    let (Some(ui), Ok((e, sim, w))) = (ui, sel.single_mut()) else { return };
    match what.as_str() {
        "Reward" => {
            let Some(mut w) = w else { return };
            w.points = w.points.max(25_000);
            crate::wishes::ask_reward(&mut questions, &ui.data, e, sim, &w);
        }
        // (The first career that forks, at its fork.)
        "CareerPath" => {
            let Some((track, c)) = crate::careers::careers().iter().enumerate().find(|(_, c)| c.paths.len() >= 2) else { return };
            let first = &c.paths[0].levels;
            let level = (0..first.len()).find(|&l| c.paths.iter().any(|p| p.levels.get(l).map(|x| &x.title) != first.get(l).map(|x| &x.title))).unwrap_or(5);
            let job = crate::careers::Job { level, ..crate::careers::Job::new(track) };
            questions.ask_career_path(e, sim, &job);
        }
        _ => crate::lifetime::ask_lifetime_wish(&mut questions, Some(&ui.data), e, sim),
    }
    *done = true;
}

/// GIVE_SKILL=<skill>:<level>[,...]: the selected Sim is that good at them from the start.
fn give_skill(mut sel: Query<&mut crate::interact::Skills, With<crate::sim::Selected>>, mut done: Local<bool>) {
    let Ok(v) = std::env::var("GIVE_SKILL") else { return };
    if *done {
        return;
    }
    let Ok(mut skills) = sel.single_mut() else { return };
    for (name, level) in v.split(',').filter_map(|p| p.split_once(':').map(|(s, l)| (s.trim().to_string(), l.parse::<f32>().unwrap_or(0.0)))) {
        if let Some(n) = crate::save::SKILLS.iter().find(|n| n.eq_ignore_ascii_case(&name)) {
            let v = skills.0.entry(n).or_insert(0.0);
            *v = v.max(level);
        }
    }
    *done = true;
}

/// OPTIONS_DIALOG=<seconds>: the Options dialog opened then.
fn options_dialog(mut commands: Commands, time: Res<Time>, mut done: Local<bool>) {
    let Some(at) = std::env::var("OPTIONS_DIALOG").ok().and_then(|v| v.parse::<f32>().ok()) else { return };
    if !*done && time.elapsed_secs() > at {
        commands.insert_resource(crate::optionsdialog::OpenOptionsDialog);
        *done = true;
    }
}

/// GAME_POPUP=<seconds>: the puck's options menu opened then.
fn game_popup(mut commands: Commands, time: Res<Time>, mut done: Local<bool>) {
    let Some(at) = std::env::var("GAME_POPUP").ok().and_then(|v| v.parse::<f32>().ok()) else { return };
    if !*done && time.elapsed_secs() > at {
        commands.insert_resource(crate::gamepopup::OpenGamePopup);
        *done = true;
    }
}

/// LOAD_SHOT=<path>@<seconds>: a screenshot that long into loading a town.
fn load_shot(mut commands: Commands, time: Res<Time>, mut start: Local<Option<f32>>, mut done: Local<bool>) {
    let Some((path, at)) = std::env::var("LOAD_SHOT").ok().and_then(|v| v.rsplit_once('@').map(|(p, t)| (p.to_string(), t.parse::<f32>().unwrap_or(3.0)))) else { return };
    let s = *start.get_or_insert(time.elapsed_secs());
    if !*done && time.elapsed_secs() - s > at {
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
        *done = true;
    }
}

/// KNOW=<n>: after a few seconds the selected Sim knows n of the Sims about, from enemies to a
/// spouse (to see the relationships panel full).
/// (ROMANCE=<first name>: the selected Sim and that one romantically involved, liking 60.)
fn know_people(time: Res<Time>, mut sel: Query<(Entity, &mut crate::sim::Relationships), With<crate::sim::Selected>>, others: Query<(Entity, &crate::sim::Sim), Without<crate::sim::Selected>>, mut done: Local<bool>) {
    if *done || time.elapsed_secs() < 6.0 {
        return;
    }
    if let Ok(who) = std::env::var("ROMANCE")
        && let Ok((_, mut rels)) = sel.single_mut()
        && let Some((e, _)) = others.iter().find(|(_, s)| s.first == who)
    {
        let r = rels.entry(e);
        r.romantic = true;
        r.friendship = 60.0;
        r.romance = 40.0;
        info!("autotest: romantically involved with {who}");
        *done = true;
    }
    let Some(n) = std::env::var("KNOW").ok().and_then(|v| v.parse::<usize>().ok()) else { return };
    let Ok((me, mut rels)) = sel.single_mut() else { return };
    let mut people: Vec<Entity> = others.iter().map(|(e, _)| e).filter(|e| *e != me).collect();
    people.sort();
    let k = people.len().min(n).max(1);
    for (i, e) in people.into_iter().take(n).enumerate() {
        let r = rels.entry(e);
        r.friendship = -80.0 + 175.0 * i as f32 / (k - 1).max(1) as f32;
        if i + 1 == k {
            r.romance = 80.0;
            r.status = crate::social::RelStatus::Married;
        }
    }
    info!("autotest: the selected Sim knows {k}");
    *done = true;
}

/// BUY_PICK=<n>@<seconds>: the n-th object of buy mode's catalogue (along the rows) clicked then.
fn buy_pick(time: Res<Time<InputTimeline>>, mut q: Query<(&crate::buy::BuyButton, &mut Interaction, &bevy::ui::UiGlobalTransform)>, mut done: Local<bool>) {
    let Some((n, at)) = std::env::var("BUY_PICK").ok().and_then(|v| v.split_once('@').and_then(|(n, t)| Some((n.parse::<usize>().ok()?, t.parse::<f32>().unwrap_or(10.0))))) else { return };
    if *done || time.elapsed_secs() < at {
        return;
    }
    let mut cells: Vec<(Vec2, Mut<Interaction>)> = q.iter_mut().filter(|(b, ..)| matches!(b, crate::buy::BuyButton::Item(_))).map(|(_, i, t)| (t.translation, i)).collect();
    cells.sort_by(|a, b| a.0.y.total_cmp(&b.0.y).then(a.0.x.total_cmp(&b.0.x)));
    let rows: Vec<f32> = cells.iter().map(|c| c.0.y.round()).collect();
    let mut order: Vec<usize> = (0..cells.len()).collect();
    order.sort_by(|a, b| rows[*a].total_cmp(&rows[*b]).then(cells[*a].0.x.total_cmp(&cells[*b].0.x)));
    if let Some(&k) = order.get(n) {
        *cells[k].1 = Interaction::Pressed;
        info!("autotest: catalogue object {n} picked");
        *done = true;
    }
}

/// UI_CLICK=<hex control id>@<seconds>;...: click visible original-layout controls in order.
fn ui_click(time: Res<Time<InputTimeline>>, mut controls: Query<(&crate::layout::UiWin, &InheritedVisibility, &mut Interaction)>, mut step: Local<usize>) {
    let Some((id, at)) = std::env::var("UI_CLICK").ok().and_then(|v| v.split(';').nth(*step).and_then(|s| s.split_once('@')).and_then(|(id, at)| Some((u32::from_str_radix(id.trim().trim_start_matches("0x"), 16).ok()?, at.parse::<f32>().ok()?)))) else { return };
    if time.elapsed_secs() < at {
        return;
    }
    if let Some((_, _, mut interaction)) = controls.iter_mut().find(|(w, v, _)| w.0 == id && v.get()) {
        *interaction = Interaction::Pressed;
        info!("autotest: UI control {id:08X} clicked");
        *step += 1;
    }
}

/// UI_RIGHT_CLICK=<hex control id>@<seconds>;...: exercise right-click HUD actions.
fn ui_right_click(
    time: Res<Time<InputTimeline>>,
    mut controls: Query<(&crate::layout::UiWin, &InheritedVisibility, &mut Interaction)>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    mut state: Local<(usize, bool)>,
) {
    if state.1 {
        mouse.release(MouseButton::Right);
        state.1 = false;
    }
    let Some((id, at)) = std::env::var("UI_RIGHT_CLICK").ok().and_then(|v| v.split(';').nth(state.0).and_then(|s| s.split_once('@')).and_then(|(id, at)| Some((u32::from_str_radix(id.trim().trim_start_matches("0x"), 16).ok()?, at.parse::<f32>().ok()?)))) else { return };
    if time.elapsed_secs() < at { return; }
    if let Some((_, _, mut interaction)) = controls.iter_mut().find(|(w, v, _)| w.0 == id && v.get()) {
        *interaction = Interaction::Hovered;
        mouse.press(MouseButton::Right);
        state.0 += 1;
        state.1 = true;
        info!("autotest: UI control {id:08X} right-clicked");
    }
}

/// WALL_SNAP_TEST=1 verifies placement on both sides of the loaded lot's axis/diagonal walls.
fn wall_snap_test(time: Res<Time<InputTimeline>>, building: Option<Res<crate::building::ActiveBuilding>>, mut done: Local<bool>,
    objects: Query<(Entity, &crate::interact::GameObject, &Transform)>, catalog: Res<crate::loading::Catalog>) {
    if std::env::var_os("WALL_SNAP_TEST").is_none() || *done || time.elapsed_secs() < 6.0 { return; }
    let Some(b) = building else { return };
    let mut checked = 0;
    let mut raised = 0;
    let mut diagonal = 0;
    for w in b.data.walls.iter().filter(|w| w.level.max(1) == b.view_level) {
        let (a, c) = (Vec2::from(w.a), Vec2::from(w.b));
        let d = c - a;
        let is_diagonal = d.x.abs() > 0.01 && d.y.abs() > 0.01;
        if d.length() < 0.99 || is_diagonal && (d.x.abs() - d.y.abs()).abs() > 0.01 { continue; }
        let y = w.y.unwrap_or(b.levels[b.view_level as usize]);
        for side in [-1.0, 1.0] {
            let p = (a + c) * 0.5 + d.normalize().perp() * (0.4 * side);
            let ray = Ray3d::new(b.world(p.x, p.y, y + 10.0), Dir3::NEG_Y);
            let Some((at, rot, _)) = crate::build::snap_to_wall(&b, ray, 1) else { continue };
            assert!((at.y - y).abs() < 0.01, "wall snap follows its authored elevation");
            let local = b.local(at);
            let side_offset = (local - a).dot(d.normalize().perp());
            assert!((side_offset - 0.5 * side).abs() < 0.01, "wall snap keeps the pointer's side on a rotated lot");
            let facing = b.rot.inverse() * (rot * Vec3::Z);
            assert!(facing.xz().dot(d.normalize().perp() * side) > 0.99);
            checked += 1;
            if is_diagonal { diagonal += 1; }
            if w.y.is_some_and(|h| (h - b.levels[b.view_level as usize]).abs() > 0.01) { raised += 1; }
        }
    }
    assert!(checked > 0, "the runtime fixture must exercise placed walls");
    let own_slots = objects.iter().filter(|(_, obj, _)| catalog.by_key(&obj.objd).is_some_and(|c| c.opening.is_some()))
        .filter(|(entity, obj, tf)| {
            let tiles = (obj.half.x * 2.0).round().max(1.0) as u32;
            b.opening_behind(tf.translation, tf.rotation, tiles)
                && !b.opening_behind_except(tf.translation, tf.rotation, tiles, Some(*entity))
        }).count();
    assert!(own_slots > 0, "new openings must be blocked while retained originals can return to their own slots");
    info!("autotest: wall snapping PASS — {checked} transformed wall-side placements, {diagonal} diagonal, {raised} authored height offsets, {own_slots} occupied/self-excluded opening slots");
    *done = true;
}

/// BUILD_NAV_TEST=1 checks the documented UI_CLICK sequence against actual tool and HUD state.
fn build_navigation_test(
    time: Res<Time<InputTimeline>>, buy: Res<crate::buy::BuyMode>,
    hud: Option<Res<crate::buildhud::BuildHud>>, visibility: Query<&InheritedVisibility>,
    mut step: Local<usize>,
) {
    if std::env::var_os("BUILD_NAV_TEST").is_none() || *step >= 8 { return; }
    if time.elapsed_secs() < 6.5 + *step as f32 { return; }
    use crate::buy::{BUILD_TAB, WALLPAPER_TAB};
    use crate::build::BuildTool;
    match *step {
        0 => assert_eq!(buy.tool, Some(BuildTool::Wall)),
        1 => assert_eq!(buy.tool, Some(BuildTool::Room)),
        2 | 4 => { assert_eq!(buy.category, BUILD_TAB); assert!(buy.tool.is_none()); }
        3 => assert_eq!(buy.tool, Some(BuildTool::Pool)),
        5 => assert_eq!(buy.category, WALLPAPER_TAB),
        6 => assert!(!buy.active, "the original Build puck must return to Live"),
        7 => assert!(buy.active && buy.category < WALLPAPER_TAB, "the Live puck must enter Buy"),
        _ => unreachable!(),
    }
    let root = hud.as_ref().and_then(|h| h.puck.root).expect("original Build HUD exists");
    assert_eq!(visibility.get(root).unwrap().get(), *step < 6);
    *step += 1;
    if *step == 8 { info!("autotest: Build navigation PASS — wall, room, Back, pool, wallpaper, Live and Buy"); }
}

#[derive(Default)]
struct BuildHistoryProbe {
    stage: u8,
    end: Vec2,
    before: String,
    after: String,
    funds: i64,
    paid: i64,
    quote_cost: i64,
    paint_before: String,
    paint_after: String,
    objects_before: String,
    objects_after: String,
    removed_before: String,
    removed_after: String,
}

/// BUILD_HISTORY_TEST=room|pool|demolish|terrain|sculpt: real drags followed by original HUD
/// undo/redo clicks, checking exact construction data, funds and replayable save operations.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn build_history_test(
    time: Res<Time<InputTimeline>>, mut buy: ResMut<crate::buy::BuyMode>,
    building: Option<Res<crate::building::ActiveBuilding>>, household: Option<ResMut<crate::interact::Household>>,
    log: Option<Res<crate::building::LotPaint>>, (mut mouse, mut keys): (ResMut<ButtonInput<MouseButton>>, ResMut<ButtonInput<KeyCode>>),
    mut windows: Query<&mut Window, With<bevy::window::PrimaryWindow>>,
    camera: Query<(&Camera, &GlobalTransform), With<SimsCamera>>,
    mut controls: Query<(&crate::layout::UiWin, &InheritedVisibility, &mut Interaction)>,
    objects: Query<(Entity, &Transform, &crate::interact::GameObject, Option<&crate::upgrades::Upgrades>, Has<crate::interact::Broken>)>,
    removed: Res<crate::save::RemovedLotObjects>,
    (strokes, sculpted, world, paint_map, images, ui): (Res<crate::terrain_paint::Strokes>, Res<crate::terrain_paint::Sculpted>, Res<crate::loading::CurrentWorld>, Option<Res<crate::terrain_paint::PaintMap>>, Res<Assets<Image>>, Option<Res<crate::icons::GameUi>>),
    mut probe: Local<BuildHistoryProbe>,
    quotes: Query<(&crate::buy::CoverQuote, &Visibility)>,
) {
    let Ok(mode) = std::env::var("BUILD_HISTORY_TEST") else { return };
    if probe.stage >= 7 || time.elapsed_secs() < 6.0 + probe.stage as f32 * 0.5 { return; }
    let (Some(b), Some(mut h), Ok((camera, camera_tf)), Ok(mut window)) = (building, household, camera.single(), windows.single_mut()) else { return };
    let fingerprint = || {
        let mut built: Vec<_> = b.built.iter().copied().collect();
        built.sort_unstable();
        use std::hash::{Hash, Hasher};
        let mut heights = std::collections::hash_map::DefaultHasher::new();
        world.data.heightmap.data.hash(&mut heights);
        let mut pixels = std::collections::hash_map::DefaultHasher::new();
        if let Some(image) = paint_map.as_ref().and_then(|map| images.get(&map.image)) { image.data.hash(&mut pixels); }
        serde_json::to_string(&(&b.data, format!("{:?}", b.built_stairs), b.roof_texture, built,
            strokes.saved(), sculpted.saved(), heights.finish(), pixels.finish())).unwrap()
    };
    let paint = || serde_json::to_string(&log.as_ref().map(|l| l.0.as_slice()).unwrap_or_default()).unwrap();
    let object_state = || {
        let mut values = objects.iter().map(|(e, tf, o, upgrades, broken)| format!("{e:?}|{tf:?}|{:?}|{:?}|{broken}", o.objd, upgrades.map(|u| u.0))).collect::<Vec<_>>();
        values.sort();
        values.join("\n")
    };
    let project = |at: Vec2| camera.world_to_viewport(camera_tf, b.world(at.x, at.y, b.levels[b.view_level as usize])).ok()
        .filter(|p| p.x > 420.0 && p.x < window.width() * 0.70 && p.y > 100.0 && p.y < window.height() - 400.0);
    match probe.stage {
        0 => {
            assert!(buy.active && buy.category >= crate::buy::WALLPAPER_TAB);
            let wall_screen = mode.starts_with("wall").then(|| b.data.walls.iter().filter(|w| w.level.max(1) == b.view_level).find_map(|w| {
                let at = (Vec2::from(w.a) + Vec2::from(w.b)) * 0.5;
                let y = w.y.unwrap_or(b.levels[b.view_level as usize]) + 1.5;
                camera.world_to_viewport(camera_tf, b.world(at.x, at.y, y)).ok()
                    .filter(|p| p.x > 420.0 && p.x < window.width() * 0.70 && p.y > 100.0 && p.y < window.height() - 400.0)
            }).expect("visible wall covering target"));
            let (start, end, tool) = if wall_screen.is_some() {
                (Vec2::ZERO, Vec2::ZERO, crate::build::BuildTool::Wall)
            } else if mode.starts_with("floor") {
                let tile = b.data.floors.iter().find(|f| f.level == b.view_level && f.mask == 0xF
                    && project(Vec2::new(f.x as f32 + 0.5, f.z as f32 + 0.5)).is_some()
                    && (mode != "floor-room" || crate::covering::floors(&b.data, f.level, Vec2::new(f.x as f32 + 0.5, f.z as f32 + 0.5), (0, 0, 0), true).len() > 1)).expect("visible floor to cover");
                let at = Vec2::new(tile.x as f32 + 0.5, tile.z as f32 + 0.5);
                (at, at, crate::build::BuildTool::Floor)
            } else if mode == "demolish" {
                let wall = b.data.walls.iter().find(|w| w.level.max(1) == b.view_level
                    && Vec2::from(w.a).distance(Vec2::from(w.b)) >= 1.0
                    && !b.openings_on(w.level, Vec2::from(w.a), Vec2::from(w.b)).is_empty()
                    && project(Vec2::from(w.a)).is_some() && project(Vec2::from(w.b)).is_some()).expect("visible wall with a door/window");
                (Vec2::from(wall.a), Vec2::from(wall.b), crate::build::BuildTool::Sledgehammer)
            } else {
                let at = (2..b.data.depth as i32 - 4).flat_map(|z| (2..b.data.width as i32 - 4).map(move |x| IVec2::new(x, z)))
                    .find(|p| (0..=3).all(|z| (0..=3).all(|x| !b.data.floors.iter().chain(&b.data.pool).any(|f| f.x as i32 == p.x + x && f.z as i32 == p.y + z)))
                        && project(p.as_vec2()).is_some() && project(p.as_vec2() + Vec2::splat(2.0)).is_some()).expect("visible empty construction area");
                let offset = if matches!(mode.as_str(), "pool" | "pave" | "foundation" | "basement") { Vec2::splat(0.2) } else { Vec2::ZERO };
                (at.as_vec2() + offset, at.as_vec2() + Vec2::splat(2.0) + offset,
                    match mode.as_str() {
                        "pool" => crate::build::BuildTool::Pool,
                        "foundation" => crate::build::BuildTool::Foundation,
                        "basement" => crate::build::BuildTool::Basement,
                        "terrain" => crate::build::BuildTool::Terrain,
                        "sculpt" => crate::build::BuildTool::Sculpt,
                        _ => crate::build::BuildTool::Room,
                    })
            };
            if mode == "floor-poor" { h.funds = 0; }
            probe.before = fingerprint();
            probe.paint_before = paint();
            probe.funds = h.funds;
            probe.objects_before = object_state();
            probe.removed_before = serde_json::to_string(&removed.0).unwrap();
            probe.end = wall_screen.or_else(|| project(end)).unwrap();
            let start = wall_screen.or_else(|| project(start)).unwrap();
            buy.tool = Some(tool);
            buy.show(crate::buy::BUILD_TAB);
            if mode.starts_with("floor") || mode.starts_with("wall") || mode == "pave" {
                let ui = ui.as_ref().expect("original covering catalogue");
                let floor = !mode.starts_with("wall");
                let pattern = ui.data.patterns.iter().position(|p| p.floor == floor && !b.data.covers.contains(&p.texture)).expect("new covering design");
                buy.tool = None;
                buy.painting = Some(pattern);
                buy.show(if floor { crate::buy::FLOORS_TAB } else { crate::buy::WALLPAPER_TAB });
                if mode.ends_with("-room") { keys.press(KeyCode::ShiftLeft); }
            }
            window.set_cursor_position(Some(start));
        }
        1 => {
            if mode.starts_with("floor") || mode.starts_with("wall") || mode == "pave" {
                assert_eq!(fingerprint(), probe.before, "hover preview must not change the lot");
                assert_eq!(paint(), probe.paint_before, "hover preview must not add saved operations");
                assert_eq!(h.funds, probe.funds, "hover preview must not charge money");
                let (quote, visibility) = quotes.single().expect("covering price preview");
                assert_ne!(*visibility, Visibility::Hidden);
                assert_eq!(quote.affordable, mode != "floor-poor");
                assert!(quote.cost > 0);
                assert!(quote.reused_targets, "stationary hover must reuse its room targets");
                probe.quote_cost = quote.cost;
            }
            mouse.press(MouseButton::Left);
        }
        2 => window.set_cursor_position(Some(probe.end)),
        3 => mouse.release(MouseButton::Left),
        4 => {
            keys.release(KeyCode::ShiftLeft);
            if mode == "floor-poor" {
                assert_eq!(fingerprint(), probe.before, "unaffordable click must not change surfaces");
                assert_eq!(paint(), probe.paint_before, "unaffordable click must not add save operations");
                assert_eq!(h.funds, 0);
                info!("autotest: covering affordability PASS — positive quote, insufficient funds and rejected click preserve the lot");
                probe.stage = 7;
                return;
            }
            probe.after = fingerprint();
            probe.paint_after = paint();
            probe.paid = h.funds;
            if mode == "floor" || mode == "floor-room" || mode.starts_with("wall") {
                let (quote, visible) = quotes.single().unwrap();
                assert_ne!(*visible, Visibility::Hidden);
                assert_eq!(quote.cost, 0, "repainting the selected design has a zero quote");
            }
            probe.objects_after = object_state();
            probe.removed_after = serde_json::to_string(&removed.0).unwrap();
            assert_ne!(probe.before, probe.after, "the construction drag must modify the lot");
            if mode != "terrain" && mode != "sculpt" {
                assert_ne!(probe.paint_before, probe.paint_after, "construction must be recorded for saving");
            }
            if mode.starts_with("floor") || mode.starts_with("wall") || mode == "pave" {
                assert_eq!(probe.funds - probe.paid, probe.quote_cost, "charged price must match the hover quote");
                let before: Vec<crate::building::PaintOp> = serde_json::from_str(&probe.paint_before).unwrap();
                let after: Vec<crate::building::PaintOp> = serde_json::from_str(&probe.paint_after).unwrap();
                if mode == "floor" || mode == "pave" || mode == "wall" { assert_eq!(after.len() - before.len(), 1, "normal click covers one surface"); }
                else { assert!(after.len() - before.len() > 1, "Shift covers the enclosed room"); }
            }
            let (_, _, mut i) = controls.iter_mut().find(|(id, v, _)| id.0 == 0x2e2 && v.get()).expect("original Undo button");
            *i = Interaction::Pressed;
        }
        5 => {
            assert_eq!(fingerprint(), probe.before, "undo restores exact building data");
            assert_eq!(paint(), probe.paint_before, "undo restores saved construction operations");
            assert_eq!(h.funds, probe.funds);
            assert_eq!(object_state(), probe.objects_before, "undo restores the original door/window entities and state");
            assert_eq!(serde_json::to_string(&removed.0).unwrap(), probe.removed_before);
            let (_, _, mut i) = controls.iter_mut().find(|(id, v, _)| id.0 == 0x2e3 && v.get()).expect("original Redo button");
            *i = Interaction::Pressed;
        }
        6 => {
            assert_eq!(fingerprint(), probe.after, "redo reapplies exact building data");
            assert_eq!(paint(), probe.paint_after);
            assert_eq!(h.funds, probe.paid);
            assert_eq!(object_state(), probe.objects_after);
            assert_eq!(serde_json::to_string(&removed.0).unwrap(), probe.removed_after);
            info!("autotest: construction history {mode} PASS — real drag, original buttons, building data, funds and save replay");
        }
        _ => unreachable!(),
    }
    probe.stage += 1;
}

/// CLICK_AT=<x,y>@<seconds>;...: window-relative clicks through the real input path (`r<x,y>`
/// with the right button). CURSOR_AT uses the same format to move the pointer without clicking.
fn pointer_script(time: Res<Time<InputTimeline>>, mut windows: Query<&mut Window, With<bevy::window::PrimaryWindow>>, mut mouse: ResMut<ButtonInput<MouseButton>>, mut step: Local<usize>, mut release: Local<Option<MouseButton>>) {
    if let Some(b) = release.take() {
        mouse.release(b);
        *step += 1;
        return;
    }
    let script = std::env::var("CLICK_AT").ok().map(|s| (s, true)).or_else(|| std::env::var("CURSOR_AT").ok().map(|s| (s, false)));
    let Some((script, click)) = script else { return };
    let Some((xy, at)) = script.split(';').nth(*step).and_then(|s| s.split_once('@')) else { return };
    let (button, xy) = match xy.strip_prefix('r') {
        Some(rest) => (MouseButton::Right, rest),
        None => (MouseButton::Left, xy),
    };
    // (`d<x,y>`: the left button pressed there and held; `u<x,y>`: moved there and let go; a
    // plain step between, CURSOR_AT's way, moves it: a drag.)
    let (hold, drop, xy) = match (xy.strip_prefix('d'), xy.strip_prefix('u')) {
        (Some(rest), _) => (true, false, rest),
        (_, Some(rest)) => (false, true, rest),
        _ => (false, false, xy),
    };
    let Some((x, y)) = xy.split_once(',').and_then(|(x, y)| Some((x.parse::<f32>().ok()?, y.parse::<f32>().ok()?))) else { return };
    if time.elapsed_secs() < at.parse::<f32>().unwrap_or(10.0) {
        return;
    }
    let Ok(mut window) = windows.single_mut() else { return };
    window.set_cursor_position(Some(Vec2::new(x, y)));
    if hold || drop {
        if hold {
            mouse.press(MouseButton::Left);
        } else {
            mouse.release(MouseButton::Left);
        }
        *step += 1;
    } else if click {
        mouse.press(button);
        *release = Some(button);
    } else {
        *step += 1;
    }
    info!("autotest: pointer at {x},{y} (click {click})");
}

/// KEY_AT=<key>@<seconds>;...: key presses through the real input path (Escape, Enter, Space,
/// Tab, PageUp, PageDown, or a letter or digit), each with SHOT_AFTER_KEY=<folder>: a picture a
/// second later.
fn key_script(
    mut commands: Commands,
    time: Res<Time<InputTimeline>>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut step: Local<usize>,
    mut pending: Local<Option<(KeyCode, f32)>>,
    mut shot_at: Local<Option<(f32, usize)>>,
) {
    let Ok(script) = std::env::var("KEY_AT") else { return };
    let t = time.elapsed_secs();
    if let Some((k, _)) = pending.take() {
        keys.release(k);
    }
    if let Some((at, n)) = *shot_at
        && t >= at
    {
        *shot_at = None;
        if let Ok(dir) = std::env::var("SHOT_AFTER_KEY") {
            let _ = std::fs::create_dir_all(&dir);
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("{dir}/key{n}.png")));
        }
    }
    let Some((name, at)) = script.split(';').nth(*step).and_then(|s| s.split_once('@')) else { return };
    if t < at.parse::<f32>().unwrap_or(10.0) {
        return;
    }
    let key = match name {
        "Escape" => KeyCode::Escape,
        "Enter" => KeyCode::Enter,
        "Space" => KeyCode::Space,
        "Tab" => KeyCode::Tab,
        "PageUp" => KeyCode::PageUp,
        "PageDown" => KeyCode::PageDown,
        s if s.len() == 1 => match s.chars().next().unwrap().to_ascii_uppercase() {
            c @ 'A'..='Z' => [KeyCode::KeyA, KeyCode::KeyB, KeyCode::KeyC, KeyCode::KeyD, KeyCode::KeyE, KeyCode::KeyF, KeyCode::KeyG, KeyCode::KeyH, KeyCode::KeyI, KeyCode::KeyJ, KeyCode::KeyK, KeyCode::KeyL, KeyCode::KeyM, KeyCode::KeyN, KeyCode::KeyO, KeyCode::KeyP, KeyCode::KeyQ, KeyCode::KeyR, KeyCode::KeyS, KeyCode::KeyT, KeyCode::KeyU, KeyCode::KeyV, KeyCode::KeyW, KeyCode::KeyX, KeyCode::KeyY, KeyCode::KeyZ][(c as u8 - b'A') as usize],
            c @ '0'..='9' => [KeyCode::Digit0, KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5, KeyCode::Digit6, KeyCode::Digit7, KeyCode::Digit8, KeyCode::Digit9][(c as u8 - b'0') as usize],
            _ => return,
        },
        _ => return,
    };
    keys.press(key);
    *pending = Some((key, t));
    *step += 1;
    *shot_at = Some((t + 1.0, *step));
    info!("autotest: key {name}");
}

/// BUY_MOVE_TEST=move|cancel: pick up furniture with upgrades and breakage, then assert that a
/// CLICK_AT placement (or Escape cancellation) retains its identity and its gameplay state.
#[allow(clippy::type_complexity)]
fn buy_move_test(
    mut commands: Commands,
    time: Res<Time<InputTimeline>>,
    buy: Res<crate::buy::BuyMode>,
    objects: Query<(Entity, &crate::interact::GameObject, &Transform, Option<&crate::upgrades::Upgrades>, Has<crate::interact::Broken>, Has<crate::buy::HeldObject>, Option<&crate::interact::UsedBy>, Option<&crate::nav::Floor>)>,
    mut picked: Local<Option<(Entity, Vec3)>>,
    mut stage: Local<u8>,
) {
    let Ok(expect) = std::env::var("BUY_MOVE_TEST") else { return };
    if *stage == 0 && buy.active && time.elapsed_secs() > 6.0 {
        if let Some((e, _, tf, ..)) = objects.iter().filter(|(_, o, _, _, _, _, used, floor)| o.price > 0 && floor.is_none_or(|f| f.0 <= 1) && used.is_none_or(|u| u.0.is_none())).min_by_key(|(_, o, ..)| !matches!(o.kind, crate::interact::ObjectKind::Tv | crate::interact::ObjectKind::Shower | crate::interact::ObjectKind::Computer | crate::interact::ObjectKind::Sink)) {
            *picked = Some((e, tf.translation));
            commands.entity(e).insert((crate::upgrades::Upgrades(3), crate::interact::Broken));
            commands.insert_resource(crate::buy::PickupRequest(e));
            *stage = 1;
            info!("autotest: move probe picked {e:?}");
        }
    } else if *stage == 1 && let Some((e, _)) = *picked && objects.get(e).is_ok_and(|(_, _, _, _, _, held, ..)| held) {
        *stage = 2;
    } else if *stage == 2 && buy.placing.is_none() && time.elapsed_secs() > 9.0 {
        let (e, before) = picked.unwrap();
        let (_, _, tf, upgrades, broken, held, ..) = objects.get(e).expect("moving furniture must retain its original entity");
        assert!(!held, "the original object must be returned to play");
        assert!(broken, "moving must preserve breakage");
        assert_eq!(upgrades.map(|u| u.0), Some(3), "moving must preserve upgrades");
        let moved = tf.translation.distance(before) > 0.1;
        assert_eq!(moved, expect == "move", "move/cancel outcome");
        info!("autotest: move probe PASS — entity, upgrades and breakage retained; moved {moved}");
        *stage = 3;
    }
    if time.elapsed_secs() > 11.0 {
        assert_eq!(*stage, 3, "the move probe must complete, rather than silently skipping");
    }
}

/// BUY_HISTORY_TEST=1: sell an upgraded, broken object and reverse/reapply the transaction.
/// Verifies the real placement system and history schedule, including money and save records.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn buy_history_test(
    mut commands: Commands,
    time: Res<Time<InputTimeline>>,
    mut buy: ResMut<crate::buy::BuyMode>,
    mut history: ResMut<crate::buyhistory::BuyHistory>,
    household: Option<Res<crate::interact::Household>>,
    removed: Res<crate::save::RemovedLotObjects>,
    objects: Query<(Entity, &crate::interact::GameObject, &Transform, Option<&crate::interact::UsedBy>, Option<&crate::nav::Floor>)>,
    state: Query<(Has<crate::interact::Broken>, Option<&crate::upgrades::Upgrades>, Has<crate::buyhistory::HistoryHidden>)>,
    mut probe: Local<Option<(Entity, Vec3, i64, i64, usize)>>,
    mut stage: Local<u8>,
) {
    let Ok(mode) = std::env::var("BUY_HISTORY_TEST") else { return };
    let Some(household) = household else { return };
    if *stage == 0 && buy.active && time.elapsed_secs() > 6.0 {
        if let Some((entity, object, tf, ..)) = objects.iter().find(|(_, o, _, used, floor)| {
            o.price > 0 && floor.is_none_or(|f| f.0 <= 1) && used.is_none_or(|u| u.0.is_none())
        }) {
            *probe = Some((entity, tf.translation, household.funds, object.price as i64, removed.0.len()));
            commands.entity(entity).insert((crate::upgrades::Upgrades(3), crate::interact::Broken));
            commands.insert_resource(crate::buy::PickupRequest(entity));
            buy.selling = true;
            *stage = 1;
        }
    } else if let Some((entity, position, funds, price, removed_count)) = *probe {
        let (broken, upgrades, hidden) = state.get(entity).expect("undoable sales retain the original entity");
        match *stage {
            1 | 3 if hidden && buy.placing.is_none() => {
                assert!(objects.get(entity).is_err(), "sold furniture is absent from gameplay and saves");
                assert_eq!(household.funds, funds + price);
                assert!(history.can_undo());
                if mode == "1" { history.request = Some(crate::buyhistory::Request::Undo); }
                *stage += 1;
            }
            2 | 4 if !hidden && buy.placing.is_none() => {
                let (_, _, tf, ..) = objects.get(entity).expect("undo returns furniture to play");
                assert_eq!(tf.translation, position);
                assert!(broken);
                assert_eq!(upgrades.map(|u| u.0), Some(3));
                assert_eq!(household.funds, funds);
                assert_eq!(removed.0.len(), removed_count);
                assert!(history.can_redo());
                if *stage == 2 && mode == "1" {
                    history.request = Some(crate::buyhistory::Request::Redo);
                } else if *stage == 4 {
                    info!("autotest: buy history PASS — sale/undo/redo/undo retain entity, upgrades, breakage, funds and save records");
                }
                *stage += 1;
            }
            _ => {}
        }
    }
    if time.elapsed_secs() > 11.0 {
        assert_eq!(*stage, 5, "the buy history probe must complete");
    }
}

/// BUY_DESIGN_TEST=apply|cancel: restyle existing furniture without changing its transform,
/// then check cancellation or undo/redo through the real BuyButton handlers.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn buy_design_test(
    mut commands: Commands,
    time: Res<Time<InputTimeline>>,
    data: Res<crate::baked::Baked>,
    mut buy: ResMut<crate::buy::BuyMode>,
    mut history: ResMut<crate::buyhistory::BuyHistory>,
    household: Option<Res<crate::interact::Household>>,
    objects: Query<(Entity, &crate::interact::GameObject, &Transform, Option<&crate::objects::Design>, Option<&crate::interact::UsedBy>, Option<&crate::nav::Floor>)>,
    transforms: Query<&Transform>,
    mut probe: Local<Option<(Entity, Transform, Option<s3bake::Key>, s3bake::Key, i64)>>,
    mut stage: Local<u8>,
    mut trigger: Local<Option<Entity>>,
) {
    let Ok(mode) = std::env::var("BUY_DESIGN_TEST") else { return };
    let Some(household) = household else { return };
    if *stage == 0 && buy.active && time.elapsed_secs() > 6.0 {
        if let Some((entity, object, tf, design, ..)) = objects.iter().find(|(_, o, _, _, used, floor)| {
            data.0.designs.get(&o.objd).is_some_and(|d| d.count > 1)
                && floor.is_none_or(|f| f.0 <= 1) && used.is_none_or(|u| u.0.is_none())
        }) {
            let original = design.map(|d| d.0);
            let index = if original == Some(crate::objects::design_texture(object.objd, 1)) { 0 } else { 1 };
            *probe = Some((entity, *tf, original, crate::objects::design_texture(object.objd, index), household.funds));
            buy.design_tool = true;
            commands.insert_resource(crate::buy::PickupRequest(entity));
            *stage = 1;
        }
    } else if let Some((entity, original_tf, original_design, chosen, funds)) = *probe {
        let (_, _, tf, design, ..) = objects.get(entity).expect("restyling retains the original object");
        assert_eq!(*tf, original_tf, "restyling must not move, rotate or resize furniture");
        assert_eq!(household.funds, funds);
        match *stage {
            1 if buy.placing.as_ref().is_some_and(|p| p.edit_in_place) => {
                *trigger = Some(commands.spawn((crate::buy::BuyButton::Design(chosen.1 as u8), Interaction::Pressed)).id());
                *stage = 2;
            }
            2 if buy.placing.as_ref().is_some_and(|p| p.design == Some(chosen)) => {
                let placing = buy.placing.as_ref().unwrap();
                assert_eq!(*transforms.get(placing.ghost).unwrap(), original_tf, "the design preview stays in place");
                assert_eq!(design.map(|d| d.0), original_design, "preview must be cancellable");
                if let Some(e) = trigger.take() { commands.entity(e).try_despawn(); }
                if mode == "preview" {
                    *stage = 6;
                    return;
                }
                let action = if mode == "cancel" { crate::buy::BuyButton::CancelDesign } else { crate::buy::BuyButton::ApplyDesign };
                *trigger = Some(commands.spawn((action, Interaction::Pressed)).id());
                *stage = 3;
            }
            3 if buy.placing.is_none() => {
                if let Some(e) = trigger.take() { commands.entity(e).try_despawn(); }
                if mode == "cancel" {
                    assert_eq!(design.map(|d| d.0), original_design);
                    assert!(!history.can_undo(), "cancelling must not create a transaction");
                    *stage = 6;
                    info!("autotest: in-place design cancellation PASS");
                } else {
                    assert_eq!(design.map(|d| d.0), Some(chosen));
                    history.request = Some(crate::buyhistory::Request::Undo);
                    *stage = 4;
                }
            }
            4 if design.map(|d| d.0) == original_design => {
                history.request = Some(crate::buyhistory::Request::Redo);
                *stage = 5;
            }
            5 if design.map(|d| d.0) == Some(chosen) => {
                *stage = 6;
                info!("autotest: in-place design apply/undo/redo PASS");
            }
            _ => {}
        }
    }
    if time.elapsed_secs() > 11.0 { assert_eq!(*stage, 6, "the design probe must complete"); }
}

/// SWIM_TO=1 (tests): the selected Sim sent swimming to the far side of the nearest pool, as its
/// water clicked ("Swim"), and twenty-five seconds after they're in, "Swim Here" back by the
/// ladder; POOL_SOCIAL=splash|breath, ten seconds on, that with whoever else is swimming.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn swim_to_test(
    mut commands: Commands,
    time: Res<Time>,
    world: Res<crate::loading::CurrentWorld>,
    mut sel: Query<(Entity, &Transform, &mut crate::interact::ActionQueue, Has<crate::swim::Swimming>), With<crate::sim::Selected>>,
    objects: Query<(Entity, &crate::interact::GameObject, &GlobalTransform)>,
    mut stage: Local<(u8, f32, Option<Vec3>)>,
    others: Query<(Entity, &crate::sim::Sim), (With<crate::swim::Swimming>, Without<crate::sim::Selected>)>,
) {
    if std::env::var("SWIM_TO").is_err() {
        return;
    }
    let t = time.elapsed_secs();
    let Ok((e, tf, mut q, swimming)) = sel.single_mut() else { return };
    let near = |p: Vec3| p.xz().distance(tf.translation.xz());
    let ladder = objects.iter().filter(|(_, o, _)| o.kind == crate::interact::ObjectKind::PoolLadder).min_by(|a, b| near(a.2.translation()).total_cmp(&near(b.2.translation())));
    // (The ladder they went in by, all through.)
    let Some(at) = stage.2.or_else(|| ladder.map(|l| l.2.translation())) else { return };
    let tiles = crate::swim::tiles_near(&world.data, at);
    let from_ladder = |p: &&Vec2| p.distance(at.xz());
    match stage.0 {
        0 if t > 12.0 => {
            let Some(&far) = tiles.iter().max_by(|a, b| from_ladder(a).total_cmp(&from_ladder(b))) else { return };
            let Some((ladder, def)) = crate::swim::ladder_for(&world.data, far, objects.iter().map(|(e, o, g)| (e, o.kind, g.translation()))) else { return };
            let mut a = crate::interact::Action::new("Swim", crate::interact::ActionKind::Object { target: ladder, def }, false);
            a.swim_to = Some(far);
            q.0.clear();
            q.push_player(a);
            info!("swim test: off to {far} ({} tiles, ladder at {at})", tiles.len());
            *stage = (1, t, Some(at));
        }
        1 if swimming => *stage = (2, t, stage.2),
        2 if t - stage.1 > 25.0 => {
            let Some(&back) = tiles.iter().min_by(|a, b| from_ladder(a).total_cmp(&from_ladder(b))) else { return };
            info!("swim test: Swim Here to {back}");
            commands.queue(move |w: &mut World| crate::swim::swim_here(w, e, back));
            *stage = (3, t, stage.2);
        }
        // (POOL_SOCIAL=splash|breath: then, with someone else in the water, the pool's social.)
        3 if t - stage.1 > 10.0 && swimming => {
            let Ok(what) = std::env::var("POOL_SOCIAL") else { return };
            let Some((other, o)) = others.iter().next() else { return };
            let play = if what == "breath" { crate::swim::PoolPlay::HoldBreath } else { crate::swim::PoolPlay::Splash };
            info!("swim test: {} with {}", play.label(), o.first);
            commands.queue(move |w: &mut World| crate::swim::start_pool_social(w, e, other, play));
            *stage = (4, t, stage.2);
        }
        _ => {}
    }
}

/// HOLD_SHIFT=1 (tests): Shift held down throughout (a Shift-click's menus).
fn hold_shift(mut keys: ResMut<ButtonInput<KeyCode>>) {
    if std::env::var("HOLD_SHIFT").is_ok() {
        keys.press(KeyCode::ShiftLeft);
    }
}

/// PRESS_KEY=<key>@<seconds>;...: keys pressed in order (and let go a moment later): F1–F12,
/// PrintScreen, PageUp, PageDown, Escape, Home, a letter or a digit.
fn press_key(time: Res<Time<InputTimeline>>, mut keys: ResMut<ButtonInput<KeyCode>>, mut done: Local<usize>) {
    let Some((chord, at)) = std::env::var("PRESS_KEY").ok().and_then(|v| v.split(';').nth(*done / 2).and_then(|s| s.split_once('@')).map(|(k, t)| (k.to_string(), t.parse::<f32>().unwrap_or(10.0)))) else { return };
    let mut parts: Vec<&str> = chord.split('+').map(str::trim).collect();
    let k = parts.pop().unwrap_or("");
    let modifiers: Vec<KeyCode> = parts.into_iter().filter_map(|p| match p {
        "Ctrl" => Some(KeyCode::ControlLeft), "Shift" => Some(KeyCode::ShiftLeft), "Alt" => Some(KeyCode::AltLeft), _ => None,
    }).collect();
    const F: [KeyCode; 12] = [KeyCode::F1, KeyCode::F2, KeyCode::F3, KeyCode::F4, KeyCode::F5, KeyCode::F6, KeyCode::F7, KeyCode::F8, KeyCode::F9, KeyCode::F10, KeyCode::F11, KeyCode::F12];
    const LETTERS: [KeyCode; 26] = [
        KeyCode::KeyA, KeyCode::KeyB, KeyCode::KeyC, KeyCode::KeyD, KeyCode::KeyE, KeyCode::KeyF, KeyCode::KeyG, KeyCode::KeyH, KeyCode::KeyI, KeyCode::KeyJ, KeyCode::KeyK, KeyCode::KeyL, KeyCode::KeyM,
        KeyCode::KeyN, KeyCode::KeyO, KeyCode::KeyP, KeyCode::KeyQ, KeyCode::KeyR, KeyCode::KeyS, KeyCode::KeyT, KeyCode::KeyU, KeyCode::KeyV, KeyCode::KeyW, KeyCode::KeyX, KeyCode::KeyY, KeyCode::KeyZ,
    ];
    const DIGITS: [KeyCode; 10] = [KeyCode::Digit0, KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3, KeyCode::Digit4, KeyCode::Digit5, KeyCode::Digit6, KeyCode::Digit7, KeyCode::Digit8, KeyCode::Digit9];
    let key = match k {
        "PrintScreen" => KeyCode::PrintScreen,
        "PageUp" => KeyCode::PageUp,
        "PageDown" => KeyCode::PageDown,
        "Home" => KeyCode::Home,
        "Delete" => KeyCode::Delete,
        "Backspace" => KeyCode::Backspace,
        "Enter" => KeyCode::Enter,
        f if f.starts_with('F') && f.len() > 1 => f[1..].parse::<usize>().ok().and_then(|n| F.get(n.wrapping_sub(1)).copied()).unwrap_or(KeyCode::Escape),
        c if c.len() == 1 && c.as_bytes()[0].is_ascii_alphabetic() => LETTERS[(c.as_bytes()[0].to_ascii_uppercase() - b'A') as usize],
        d if d.len() == 1 && d.as_bytes()[0].is_ascii_digit() => DIGITS[(d.as_bytes()[0] - b'0') as usize],
        _ => KeyCode::Escape,
    };
    match *done % 2 {
        0 if time.elapsed_secs() > at => {
            for modifier in &modifiers { keys.press(*modifier); }
            keys.press(key);
            *done += 1;
        }
        1 => {
            keys.release(key);
            for modifier in &modifiers { keys.release(*modifier); }
            *done += 1;
        }
        _ => {}
    }
}

/// WALLS=up|cutaway|down: the walls shown that way.
fn walls_hook(mut walls: ResMut<crate::building::WallMode>, mut done: Local<bool>) {
    if *done {
        return;
    }
    *done = true;
    *walls = match std::env::var("WALLS").as_deref() {
        Ok("up") => crate::building::WallMode::Up,
        Ok("down") => crate::building::WallMode::Down,
        _ => return,
    };
}

/// SHOTS_EVERY=<seconds> (with SHOTS_DIR=<folder>): a picture that often while playing, with
/// the game clock in its name (for long runs looked over afterwards).
fn shots_every(mut commands: Commands, time: Res<Time>, clock: Res<crate::clock::GameClock>, mut last: Local<f32>, mut n: Local<u32>) {
    let (Some(every), Ok(dir)) = (std::env::var("SHOTS_EVERY").ok().and_then(|v| v.parse::<f32>().ok()), std::env::var("SHOTS_DIR")) else { return };
    if time.elapsed_secs() - *last < every {
        return;
    }
    *last = time.elapsed_secs();
    *n += 1;
    let m = clock.minutes as i64;
    let path = std::path::Path::new(&dir).join(format!("{:03}_day{}_{:02}{:02}.png", *n, m / 1440, (m / 60) % 24, m % 60));
    info!("shot {}", path.display());
    commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
}

/// NOTE=<words>@<seconds>[|<words>@<seconds>...]: notifications of those words then (one
/// beginning with a Sim's name carries their picture).
fn note_hook(time: Res<Time>, mut notes: ResMut<crate::interact::Notifications>, mut step: Local<usize>) {
    let Some((words, at)) = std::env::var("NOTE").ok().and_then(|v| v.split('|').nth(*step).and_then(|n| n.rsplit_once('@')).and_then(|(w, t)| Some((w.to_string(), t.parse::<f32>().ok()?)))) else { return };
    if time.elapsed_secs() < at {
        return;
    }
    *step += 1;
    notes.push(words);
}

/// CAMS=1: the cameras and UI roots, every couple of seconds (debugging).
fn list_cams(time: Res<Time>, mut last: Local<f32>, cams: Query<(Entity, &Camera, Has<Camera3d>, Has<Camera2d>, Option<&bevy::camera::RenderTarget>)>, roots: Query<(Entity, &ComputedNode, Option<&UiTargetCamera>), (With<Node>, Without<ChildOf>)>) {
    if std::env::var("CAMS").is_err() || time.elapsed_secs() - *last < 2.0 {
        return;
    }
    *last = time.elapsed_secs();
    for (e, c, d3, d2, t) in &cams {
        info!("camera {e:?} order {} active {} 3d {d3} 2d {d2} target {:?}", c.order, c.is_active, t);
    }
    for (e, n, t) in &roots {
        info!("ui root {e:?} size {:?} target {:?}", n.size(), t.map(|t| t.0));
    }
}

/// `--do Move:<lot name part>` (or `MoveOut:<first name>:<lot name part>`): moving house, the lot
/// is chosen and Move In pressed.
fn auto_move_house(
    args: Res<AutoArgs>,
    moving: Option<Res<crate::home::Moving>>,
    world: Res<crate::loading::CurrentWorld>,
    mut chosen: ResMut<crate::home::ChosenLot>,
    mut commands: Commands,
    time: Res<Time>,
    mut since: Local<Option<f32>>,
) {
    let lot_of = |a: &str| a.strip_prefix("Move:").or_else(|| a.strip_prefix("MoveOut:").and_then(|r| r.split_once(':')).map(|(_, l)| l)).map(str::to_string);
    let (Some(_), Some(want)) = (moving, args.action.as_deref().and_then(lot_of)) else { return };
    let t0 = *since.get_or_insert(time.elapsed_secs());
    if time.elapsed_secs() - t0 < 2.0 {
        return;
    }
    let want = want.to_ascii_lowercase();
    let Some(l) = world.data.lot_names.iter().position(|n| n.to_ascii_lowercase().contains(&want)) else { return };
    chosen.0 = Some(l);
    commands.insert_resource(crate::home::MoveInNow);
}

/// HUNGRY=<first name>: that Sim's hunger stays at the bottom.
/// UNIFORM=<career>:<level>: the selected Sim takes that job (level from 1) and puts its
/// uniform on. CHANGE_INTO=<outfit>: the outfit they'll change into at a dresser (with
/// `--use "Dresser:Change Into"`).
fn wear_uniform(mut commands: Commands, sel: Query<Entity, With<crate::sim::Selected>>, sims: Query<&crate::sim::Sim>, mut queues: Query<&mut crate::interact::ActionQueue>, mut done: Local<bool>, time: Res<Time>) {
    if let Some(k) = std::env::var("CHANGE_INTO").ok().and_then(|n| crate::simbody::OutfitKind::CHOICES.into_iter().find(|k| k.label().eq_ignore_ascii_case(&n)))
        && let Ok(e) = sel.single()
        && !*done
        && time.elapsed_secs() > 6.0
        && let Ok(mut queue) = queues.get_mut(e)
        && let Some(action) = queue.0.iter_mut().find(|a| a.label == "Change Into" && !a.cancel)
    {
        *done = true;
        action.outfit_choice = Some(k);
    }
    // PLAN_OUTFIT=1: the selected Sim's wardrobe opens (PLAN_OUTFIT=<outfit>: on that outfit;
    // PLAN_OUTFIT=looks: Change Appearance, as at a mirror; PLAN_OUTFIT=traits: a Mid-Life
    // Crisis's trait picker).
    if let Ok(v) = std::env::var("PLAN_OUTFIT")
        && let Ok(e) = sel.single()
        && time.elapsed_secs() > 6.0
        && !*done
    {
        *done = true;
        if v.eq_ignore_ascii_case("looks") {
            commands.insert_resource(crate::planner::OutfitPlanner::looks(e));
            return;
        }
        if v.eq_ignore_ascii_case("traits") {
            commands.insert_resource(crate::midlife::TraitPicker::open(e, &sims.get(e).map(|s| s.traits.clone()).unwrap_or_default(), 0));
            return;
        }
        let kind = crate::simbody::OutfitKind::CHOICES.into_iter().find(|k| k.label().eq_ignore_ascii_case(&v)).unwrap_or_default();
        let p = crate::planner::OutfitPlanner::open_on(&mut commands, e, kind);
        commands.insert_resource(p);
    }
    let Ok(v) = std::env::var("UNIFORM") else { return };
    if *done || time.elapsed_secs() < 4.0 {
        return;
    }
    let Ok(e) = sel.single() else { return };
    // (`<career>:<level>[:<branch>]`.)
    let mut parts = v.split(':');
    let name = parts.next().unwrap_or("");
    let level: usize = parts.next().and_then(|l| l.parse().ok()).unwrap_or(1);
    let branch = parts.next();
    let Some(track) = crate::careers::careers().iter().position(|c| c.name.eq_ignore_ascii_case(name)) else {
        warn!("no career {name}");
        *done = true;
        return;
    };
    *done = true;
    let mut job = crate::careers::Job::new(track);
    job.level = level.max(1) - 1;
    if let Some(b) = branch.and_then(|b| crate::careers::careers()[track].paths.iter().position(|p| p.branch.eq_ignore_ascii_case(b))) {
        job.branch = b;
    }
    info!("uniform test: {} level {}", name, job.level + 1);
    commands.entity(e).insert((job, crate::simbody::Wearing(crate::simbody::OutfitKind::Career), crate::aging::NeedsNewBody));
}

/// UNIFORM_MENU=1 (with UNIFORM): nine seconds in, the menu of the dresser nearest the selected
/// Sim is up (for `PHOTO_MENU=Put On Uniform>...`), the camera on it; MENU_OF=<special> (`Homework`...)
/// the nearest thing's offering that.
fn dresser_menu(mut commands: Commands, time: Res<Time>, sel: Query<&Transform, With<crate::sim::Selected>>, objects: Query<(Entity, &crate::interact::GameObject, &Transform), Without<crate::visit::LotObject>>, mut cam: Query<&mut SimsCamera>, mut done: Local<bool>) {
    let want = std::env::var("MENU_OF").ok().or_else(|| std::env::var_os("UNIFORM_MENU").map(|_| "ChangeClothes".to_string()));
    let Some(want) = want.filter(|_| !*done && time.elapsed_secs() >= 9.0) else { return };
    let Ok(at) = sel.single().map(|t| t.translation) else { return };
    let dresser = objects
        .iter()
        .filter(|(_, o, _)| crate::interact::interactions_for(o.kind).iter().any(|d| format!("{:?}", d.special) == want))
        .min_by(|a, b| a.2.translation.distance(at).total_cmp(&b.2.translation.distance(at)));
    let Some((e, _, tf)) = dresser else { return };
    *done = true;
    if let Ok(mut c) = cam.single_mut() {
        c.look_at(tf.translation);
        c.distance = 8.0;
    }
    commands.insert_resource(crate::hud::PieFor(e));
}

/// GIVE=<item>,...: puts things in the selected Sim's inventory: a collectible's key
/// (`Ruby`, `Minnow`) or `<produce>/<quality 0-9>`, each with an optional `*<count>`.
/// EAT=1: then they eat the first produce. POST=<key>:<cut number|smelt|mount>[:all]: then they
/// mail one of those off to be cut, smelted or (a fish) mounted, as its inventory menu does
/// (`rgmmail`).
/// EAT=check: verify consumption at the start, then cancel and verify it stays consumed.
fn give_items(
    mut commands: Commands,
    mut sel: Query<(Entity, &mut crate::interact::ActionQueue, Option<&crate::inventory::Inventory>), With<crate::sim::Selected>>,
    ui: Option<Res<crate::icons::GameUi>>,
    mut done: Local<u8>,
    time: Res<Time<InputTimeline>>,
    mut expected: Local<Option<(String, u8, u32)>>,
) {
    let Ok(v) = std::env::var("GIVE") else { return };
    let (Ok((e, mut queue, inv)), Some(ui)) = (sel.single_mut(), ui) else { return };
    if std::env::var("EAT").as_deref() == Ok("check") && *done >= 2 && *done < 4 {
        let (key, quality, original) = expected.as_ref().expect("produce check target");
        let remaining = inv.map_or(0, |i| i.0.iter().filter(|s| s.kind == crate::inventory::ItemKind::Produce && s.key == *key && s.quality == *quality).map(|s| s.count).sum::<u32>());
        if *done == 2 {
            if let Some(action) = queue.0.front_mut()
                && matches!(action.kind, crate::interact::ActionKind::EatItem { .. })
                && matches!(action.phase, crate::interact::Phase::Running(_))
            {
                assert_eq!(remaining, original - 1, "produce must be consumed before eating completes");
                action.cancel = true;
                *done = 3;
            }
        } else if !queue.0.iter().any(|a| matches!(a.kind, crate::interact::ActionKind::EatItem { .. })) {
            assert_eq!(remaining, original - 1, "cancelling eating must not refund consumed food");
            info!("autotest: inventory eating PASS — consumed before completion and retained consumption after cancellation");
            *done = 4;
        }
        assert!(*done == 4 || time.elapsed_secs() < 20.0, "inventory eating probe must finish");
    }
    if *done == 1
        && let Ok(p) = std::env::var("POST")
        && let Some(s) = p.split(':').next().and_then(|key| inv.and_then(|i| i.0.iter().find(|s| s.key == key && (s.quality == 0 || s.kind == crate::inventory::ItemKind::Fish))))
    {
        *done = 2;
        let mut parts = p.split(':').skip(1);
        let what = match parts.next() {
            Some("smelt") => crate::rgmmail::Post::Smelt,
            Some("mount") => crate::rgmmail::Post::Mount,
            n => crate::rgmmail::Post::Cut(n.and_then(|n| n.parse().ok()).unwrap_or(0)),
        };
        info!("posting {} ({what:?})", s.name);
        commands.insert_resource(crate::inventory::DoItem(crate::inventory::ItemButton::Post(what, parts.next() == Some("all")), e, s.clone()));
    }
    if *done == 1
        && std::env::var("EAT").is_ok()
        && let Some(s) = inv.and_then(|i| i.0.iter().find(|s| s.kind == crate::inventory::ItemKind::Produce))
    {
        *done = 2;
        *expected = Some((s.key.clone(), s.quality, s.count));
        info!("eating {} (have {})", s.name, s.count);
        queue.push_player(crate::interact::Action::new(format!("Eat {}", s.name), crate::interact::ActionKind::EatItem { key: s.key.clone(), quality: s.quality }, false));
    }
    if std::env::var("BOWL").is_ok() && *done == 1
        && let Some((key, quality, _)) = expected.as_ref()
        && let Some(action) = queue.0.iter_mut().find(|a| (a.label == "Place Fish" || a.label == crate::fishbowl::STOCK) && !a.cancel)
    {
        action.fish_choice = Some((key.clone(), *quality));
        *done = 2;
    }
    if *done > 0 || time.elapsed_secs() < 6.0 {
        return;
    }
    *done = 1;
    use crate::inventory::ItemKind;
    for item in v.split(',') {
        let (what, n) = item.split_once('*').map_or((item, 1), |(w, n)| (w, n.parse().unwrap_or(1)));
        // A fish of a quality: `Minnow/9`.
        if let Some((key, q)) = what.split_once('/')
            && let Some(c) = ui.data.collectibles.iter().find(|c| c.key.eq_ignore_ascii_case(key) && c.kind == s3bake::gamedata::CollectKind::Fish)
        {
            let q: usize = q.parse().unwrap_or(3).min(9);
            let word = crate::gardening::QUALITIES[q].0;
            crate::inventory::give(&mut commands, e, ItemKind::Fish, c.key.clone(), format!("{word} {}", c.name), q as u8, c.max_price as i64, n);
            if std::env::var("BOWL").is_ok() {
                *expected = Some((c.key.clone(), q as u8, n));
            }
            continue;
        }
        if what.eq_ignore_ascii_case("painting") {
            crate::inventory::give(&mut commands, e, ItemKind::Painting, "painting#test".into(), "Fine Painting".into(), 0, 120, n);
        } else if what.eq_ignore_ascii_case("DeathFlower") {
            crate::inventory::give(&mut commands, e, ItemKind::Keepsake, "DeathFlower".into(), crate::gardening::DEATH_FLOWER.into(), 3, 25, n);
        } else if let Some(rarity) = what.strip_prefix("seed:") {
            // (Seeds of a rarity, found.)
            let data = ui.data.clone();
            let rarity = rarity.to_string();
            commands.queue(move |w: &mut World| {
                let mut g = w.resource_mut::<crate::gardening::Garden>();
                for _ in 0..n {
                    crate::gardening::find_seed(&mut g, &data, &rarity, &mut rand::rng());
                }
            });
        } else if let Some((produce, q)) = what.split_once('/') {
            let q: usize = q.parse().unwrap_or(3).min(9);
            let Some(p) = ui.data.plants.iter().find(|p| p.produce.eq_ignore_ascii_case(produce)) else { continue };
            let (word, m) = crate::gardening::QUALITIES[q];
            let each = (p.price as f32 * m).round() as i64;
            crate::inventory::give(&mut commands, e, ItemKind::Produce, p.produce.clone(), format!("{word} {}", p.produce), q as u8, each, n);
        } else if let Some(c) = ui.data.collectibles.iter().find(|c| c.key.eq_ignore_ascii_case(what)) {
            let kind = match c.kind {
                s3bake::gamedata::CollectKind::Fish => ItemKind::Fish,
                s3bake::gamedata::CollectKind::Butterfly | s3bake::gamedata::CollectKind::Beetle => ItemKind::Insect,
                _ => ItemKind::Find,
            };
            crate::inventory::give(&mut commands, e, kind, c.key.clone(), c.name.clone(), 0, c.min_price as i64, n);
        } else {
            warn!("GIVE: no such item {what}");
        }
    }
}

/// MESS=<n>: n dirty plates set down around the selected Sim (who then stays put, unless told
/// to `--use` something: `--use "Dirty Dishes:Clean Up"`).
#[allow(clippy::too_many_arguments)]
fn make_mess(
    mut commands: Commands,
    args: Res<AutoArgs>,
    mut sel: Query<(&Transform, &mut crate::interact::ActionQueue), With<crate::sim::Selected>>,
    (data, catalog, mut assets): (Res<crate::baked::Baked>, Res<crate::loading::Catalog>, ResMut<crate::objects::ObjectAssets>),
    (mut meshes, mut images, mut mats): (ResMut<Assets<Mesh>>, ResMut<Assets<Image>>, ResMut<Assets<StandardMaterial>>),
    mut done: Local<bool>,
    time: Res<Time>,
) {
    let Some(n) = std::env::var("MESS").ok().and_then(|v| v.parse::<usize>().ok()) else { return };
    let Ok((tf, mut queue)) = sel.single_mut() else { return };
    if args.use_kind.is_none() || !*done {
        queue.0.clear();
    }
    if *done || time.elapsed_secs() < 6.0 {
        return;
    }
    *done = true;
    let mut ctx = crate::objects::AssetCtx { baked: &data.0, meshes: &mut meshes, images: &mut images, materials: &mut mats };
    for i in 0..n {
        let a = i as f32 * 1.3;
        let at = tf.translation + Vec3::new(a.cos() * 1.2, 0.0, a.sin() * 1.2);
        let e = crate::meals::spawn_dish(&mut commands, &mut assets, &mut ctx, &catalog, crate::meals::PLATE, crate::interact::ObjectKind::DirtyDishes, "Dirty Dishes", at, a);
        info!("mess: plate {e:?} at {at:.1?}");
    }
}

/// TERRAIN=<x>,<z>,<radius>,<layer>[;...]: terrain paint strokes on the lot (lot coordinates;
/// layer 255 erases), with the camera on the first.
fn auto_terrain(
    mut strokes: ResMut<crate::terrain_paint::Strokes>,
    building: Option<Res<crate::building::ActiveBuilding>>,
    mut cam: Query<&mut SimsCamera>,
    mut done: Local<bool>,
    time: Res<Time>,
) {
    let Ok(v) = std::env::var("TERRAIN") else { return };
    let Some(b) = building else { return };
    if *done || time.elapsed_secs() < 5.0 {
        return;
    }
    *done = true;
    for (i, s) in v.split(';').enumerate() {
        let n: Vec<f32> = s.split(',').filter_map(|x| x.trim().parse().ok()).collect();
        if n.len() < 4 {
            continue;
        }
        let at = b.world(n[0], n[1], 0.0);
        strokes.pending.push(crate::terrain_paint::Stroke { x: at.x, z: at.z, radius: n[2], layer: n[3] as u8, square: false, softness: crate::terrain_paint::SOFTNESS });
        if i == 0
            && let Ok(mut c) = cam.single_mut()
        {
            c.focus = Vec3::new(at.x, c.focus.y, at.z);
            c.distance = 18.0;
        }
    }
}

/// SCULPT=<x>,<z>,<tool>,<steps>: the terrain tool (0 raise, 1 lower, 2 flatten, 3 smooth)
/// held down at that lot point, with the camera on it.
fn auto_sculpt(
    mut test: ResMut<crate::terrain_paint::SculptAt>,
    mut buy: ResMut<crate::buy::BuyMode>,
    building: Option<Res<crate::building::ActiveBuilding>>,
    world: Res<crate::loading::CurrentWorld>,
    mut cam: Query<&mut SimsCamera>,
    mut done: Local<bool>,
    time: Res<Time>,
) {
    let Ok(v) = std::env::var("SCULPT") else { return };
    let Some(b) = building else { return };
    if *done || time.elapsed_secs() < 5.0 {
        return;
    }
    *done = true;
    let n: Vec<f32> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    if n.len() < 4 {
        return;
    }
    let at = b.world(n[0], n[1], 0.0);
    let at = Vec3::new(at.x, world.data.heightmap.sample(at.x, at.z), at.z);
    buy.sculpt = n[2] as u8;
    test.0 = Some((at, n[3] as u32));
    if let Ok(mut c) = cam.single_mut() {
        c.focus = Vec3::new(at.x, c.focus.y, at.z);
        c.distance = 16.0;
    }
}

/// FACE=<beard index>[,<glasses index>]: the household's men get that beard (and everyone
/// those glasses), from the game's baked lists, a few seconds in; WEAR_ACC too: see below.
fn face_hook(mut commands: Commands, mut sims: Query<(Entity, &mut crate::sim::Sim), With<crate::sim::HouseholdMember>>, cas: Option<Res<crate::simbody::CasData>>, mut done: Local<bool>, time: Res<Time>) {
    let Ok(v) = std::env::var("FACE") else { return };
    let Some(cas) = cas else { return };
    if *done || time.elapsed_secs() < 6.0 {
        return;
    }
    *done = true;
    let n: Vec<usize> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    let list = |t: u32| cas.parts.iter().filter(|p| p.baked && p.clothing_type == t && p.age_gender & 0x20 != 0).map(|p| (p.key, p.name.clone())).collect::<Vec<_>>();
    for (e, mut s) in &mut sims {
        if !s.female
            && let Some((k, name)) = n.first().and_then(|i| list(s3formats::sim::CT_BEARD).get(*i).cloned())
        {
            info!("face test: {} grows {name}", s.first);
            s.outfit.beard = Some(k);
        }
        if let Some((k, name)) = n.get(1).and_then(|i| list(s3formats::sim::CT_GLASSES).get(*i).cloned()) {
            info!("face test: {} puts on {name}", s.first);
            s.outfit.glasses = Some(k);
        }
        // (WEAR_ACC=<name part>,...: that jewellery on whoever it fits, one of each kind.)
        if let Ok(names) = std::env::var("WEAR_ACC") {
            let (age, gender) = (crate::simbody::age_bits(s.age), if s.female { s3formats::sim::GENDER_FEMALE } else { s3formats::sim::GENDER_MALE });
            let mut worn: Vec<(s3bake::Key, u32)> = Vec::new();
            for n in names.split(',') {
                // (Eyeliner and blush too.)
                let makeup = [s3formats::sim::CT_EYELINER, s3formats::sim::CT_BLUSH];
                let Some(p) = cas.parts.iter().find(|p| p.baked && (crate::simbody::ACCESSORY_TYPES.contains(&p.clothing_type) || makeup.contains(&p.clothing_type)) && p.age_gender & age != 0 && p.age_gender & gender != 0 && p.name.to_ascii_lowercase().contains(&n.trim().to_ascii_lowercase())) else { continue };
                info!("face test: {} puts on {}", s.first, p.name);
                match p.clothing_type {
                    s3formats::sim::CT_EYELINER => s.outfit.eyeliner = Some(p.key),
                    s3formats::sim::CT_BLUSH => s.outfit.blush = Some(p.key),
                    _ => {}
                }
                if makeup.contains(&p.clothing_type) {
                    continue;
                }
                worn.retain(|w| !crate::simbody::accessories_clash(w.1, p.clothing_type));
                worn.push((p.key, p.clothing_type));
            }
            s.outfit.accessories = Some(worn.into_iter().map(|w| w.0).collect());
        }
        commands.entity(e).insert(crate::aging::NeedsNewBody);
    }
}

/// SIM_CAM=<distance>: the camera kept on the selected Sim, that far off.
fn sim_cam(sel: Query<&Transform, With<crate::sim::Selected>>, mut cam: Query<&mut SimsCamera>) {
    let Some(d) = std::env::var("SIM_CAM").ok().and_then(|d| d.parse::<f32>().ok()) else { return };
    if let (Ok(tf), Ok(mut c)) = (sel.single(), cam.single_mut()) {
        c.look_at(tf.translation + Vec3::Y * 0.9);
        c.distance = d;
    }
}

/// SHOW_UNIFORM=1: the maid, the repairman, the mail carrier and the pizza delivery stand in a
/// row in front of the selected Sim (who stays put), with the camera on them.
fn show_uniforms(mut commands: Commands, mut sel: Query<(&Transform, &mut crate::interact::ActionQueue), With<crate::sim::Selected>>, mut cam: Query<&mut SimsCamera>, mut done: Local<bool>, time: Res<Time>) {
    if std::env::var("SHOW_UNIFORM").is_err() {
        return;
    }
    let Ok((tf, mut queue)) = sel.single_mut() else { return };
    queue.0.clear();
    if *done || time.elapsed_secs() < 6.0 {
        return;
    }
    *done = true;
    use crate::simbody::ServiceUniform as U;
    let mut rng = rand::rng();
    let ahead = (tf.rotation * Vec3::Z).with_y(0.0).normalize_or(Vec3::Z);
    let side = Vec3::new(ahead.z, 0.0, -ahead.x);
    for (i, (u, female, age)) in [(U::Maid, true, crate::sim::Age::Adult), (U::Repair, false, crate::sim::Age::Adult), (U::MailCarrier, true, crate::sim::Age::Adult), (U::PizzaDelivery, false, crate::sim::Age::Teen)].into_iter().enumerate() {
        let at = tf.translation + ahead * 2.2 + side * (i as f32 - 1.5) * 0.9;
        let sim = crate::sim::random_sim(&mut rng, "Uniform", Some(female), age);
        let e = crate::services::arrive(&mut commands, sim, at, Some(u), crate::interact::Skills::default());
        commands.entity(e).insert(Transform::from_translation(at).looking_to(-ahead, Vec3::Y));
    }
    if let Ok(mut c) = cam.single_mut() {
        c.look_at(tf.translation + ahead * 2.2 + Vec3::Y * 0.9);
        c.distance = 5.5;
    }
}

/// DESIGNS=<catalogue instance name>: that object in each of its designs, in a row in front of
/// the selected Sim, with the camera on them (DESIGNS_BUY=1: and buy mode holding one, its
/// designs on show).
#[allow(clippy::too_many_arguments)]
fn show_designs(
    mut commands: Commands,
    sel: Query<&Transform, With<crate::sim::Selected>>,
    mut cam: Query<&mut SimsCamera>,
    mut done: Local<bool>,
    time: Res<Time>,
    (data, catalog, mut assets): (Res<crate::baked::Baked>, Res<crate::loading::Catalog>, ResMut<crate::objects::ObjectAssets>),
    (mut meshes, mut images, mut mats): (ResMut<Assets<Mesh>>, ResMut<Assets<Image>>, ResMut<Assets<StandardMaterial>>),
) {
    let Ok(name) = std::env::var("DESIGNS") else { return };
    if *done || time.elapsed_secs() < 6.0 {
        return;
    }
    let Ok(tf) = sel.single() else { return };
    *done = true;
    let Some(objd) = data.0.catalog.iter().find(|e| e.instance_name.eq_ignore_ascii_case(&name)).map(|e| e.objd) else {
        warn!("designs test: no catalogue object {name}");
        return;
    };
    let Some(entry) = catalog.by_key(&objd) else { return };
    let mut ctx = crate::objects::AssetCtx { baked: &data.0, meshes: &mut meshes, images: &mut images, materials: &mut mats };
    let n = crate::objects::ObjectAssets::design_count(&ctx, objd);
    info!("designs test: {} has {n} designs; channels {:?}", entry.name, data.0.designs.get(&objd).map(|d| d.channels.clone()));
    let width = crate::objects::parts_bounds(&assets.object(&mut ctx, objd)).map_or(1.0, |(a, b)| (b.x - a.x).max(b.z - a.z) + 0.4);
    let ahead = (tf.rotation * Vec3::Z).with_y(0.0).normalize_or(Vec3::Z);
    let side = Vec3::new(ahead.z, 0.0, -ahead.x);
    let face = Quat::from_rotation_arc(Vec3::Z, -ahead);
    for d in 0..n.max(1) {
        let at = tf.translation + ahead * 2.5 + side * (d as f32 - (n as f32 - 1.0) / 2.0) * width;
        crate::home::spawn_game_object_design(&mut commands, &mut assets, &mut ctx, &catalog, objd, at, face, Some(crate::objects::design_texture(objd, d)));
    }
    if let Ok(mut c) = cam.single_mut() {
        c.look_at(tf.translation + ahead * 2.5);
        c.distance = (n as f32 * width * 0.9).max(4.0);
    }
    // Buy mode, holding one.
    if std::env::var("DESIGNS_BUY").is_err() {
        return;
    }
    commands.queue(move |w: &mut World| {
        let parts = w.resource_scope(|w, mut assets: Mut<crate::objects::ObjectAssets>| {
            w.resource_scope(|w, data: Mut<crate::baked::Baked>| {
                w.resource_scope(|w, mut meshes: Mut<Assets<Mesh>>| {
                    w.resource_scope(|w, mut images: Mut<Assets<Image>>| {
                        let mut mats = w.resource_mut::<Assets<StandardMaterial>>();
                        let mut ctx = crate::objects::AssetCtx { baked: &data.0, meshes: &mut meshes, images: &mut images, materials: &mut mats };
                        assets.object_design(&mut ctx, objd, Some(crate::objects::design_texture(objd, 1)))
                    })
                })
            })
        });
        let ghost = w.spawn((Transform::from_xyz(0.0, -1000.0, 0.0), Visibility::default())).id();
        for p in parts {
            let child = w.spawn((Mesh3d(p.mesh.clone()), MeshMaterial3d(p.material.clone()))).id();
            w.entity_mut(ghost).add_child(child);
        }
        let mut b = w.resource_mut::<crate::buy::BuyMode>();
        b.show(0);
        b.placing = Some(crate::buy::Placing::new(objd, ghost, false, Some(crate::objects::design_texture(objd, 1))));
    });
}

/// OBJ_STYLE=1 (with DESIGNS): the style made for the object in hand, once rendered, also put
/// down in front of the row of its designs (the one in hand follows the pointer, under the
/// panel).
#[allow(clippy::too_many_arguments)]
fn show_style(
    mut commands: Commands,
    mut ready: MessageReader<crate::style::ObjectStyleReady>,
    sel: Query<&Transform, With<crate::sim::Selected>>,
    (data, catalog, mut assets): (Res<crate::baked::Baked>, Res<crate::loading::Catalog>, ResMut<crate::objects::ObjectAssets>),
    (mut meshes, mut images, mut mats): (ResMut<Assets<Mesh>>, ResMut<Assets<Image>>, ResMut<Assets<StandardMaterial>>),
) {
    for r in ready.read() {
        if std::env::var("OBJ_STYLE").is_err() {
            continue;
        }
        let Ok(tf) = sel.single() else { continue };
        let ahead = (tf.rotation * Vec3::Z).with_y(0.0).normalize_or(Vec3::Z);
        let mut ctx = crate::objects::AssetCtx { baked: &data.0, meshes: &mut meshes, images: &mut images, materials: &mut mats };
        let put = crate::home::spawn_game_object_design(&mut commands, &mut assets, &mut ctx, &catalog, r.0.objd, tf.translation + ahead * 1.0, Quat::from_rotation_arc(Vec3::Z, -ahead), Some(r.0.texture()));
        info!("object style test: {:?} put down in its style ({})", r.0.colours, put.is_some());
    }
}

/// PAINTINGS=<Painting level>: the selected Sim paints a painting on each canvas at that level
/// (into their inventory), and three more hang on the nearest long wall, with the camera on
/// them (PAINTINGS_BUY=1: and buy mode holding the first from the inventory). PAINTINGS=look:
/// the camera on the first painting already hanging; PAINTINGS=easel: on the lot's easel.
#[allow(clippy::too_many_arguments)]
fn hang_paintings(
    mut commands: Commands,
    sel: Query<(Entity, &Transform, &crate::sim::Sim), With<crate::sim::Selected>>,
    mut cam: Query<&mut SimsCamera>,
    mut done: Local<bool>,
    time: Res<Time>,
    building: Option<Res<crate::building::ActiveBuilding>>,
    (data, catalog, mut assets): (Res<crate::baked::Baked>, Res<crate::loading::Catalog>, ResMut<crate::objects::ObjectAssets>),
    (mut meshes, mut images, mut mats): (ResMut<Assets<Mesh>>, ResMut<Assets<Image>>, ResMut<Assets<StandardMaterial>>),
    hung: Query<(&Transform, &crate::paintings::Hung)>,
    easels: Query<(&Transform, &crate::interact::GameObject)>,
    world: Res<crate::loading::CurrentWorld>,
) {
    use crate::inventory::{ItemKind, Stack};
    let Ok(v) = std::env::var("PAINTINGS") else { return };
    if *done || time.elapsed_secs() < 6.0 {
        return;
    }
    let frame = |c: &mut SimsCamera, pos: Vec3, rot: Quat| {
        let fwd = rot * Vec3::Z;
        c.look_at(pos - fwd * 0.5 + Vec3::Y * 1.2);
        c.yaw = fwd.x.atan2(fwd.z);
        c.pitch = 0.12;
        c.distance = 5.0;
        c.height_offset = 2.6;
    };
    if v == "easel" {
        if let (Some((tf, _)), Ok(mut c)) = (easels.iter().find(|(_, o)| o.kind == crate::interact::ObjectKind::Easel), cam.single_mut()) {
            *done = true;
            let fwd = tf.rotation * Vec3::Z;
            c.look_at(tf.translation + Vec3::Y * 1.0);
            c.yaw = (fwd.x + fwd.z * 0.6).atan2(fwd.z - fwd.x * 0.6);
            c.pitch = 0.3;
            c.distance = 4.5;
            // (Upstairs, maybe: the camera's height is over the ground.)
            c.height_offset = tf.translation.y - world.data.heightmap.sample(tf.translation.x, tf.translation.z) + 1.3;
            info!("paintings test: easel at {:.1?}", tf.translation);
        }
        return;
    }
    if v == "look" {
        *done = true;
        info!("paintings test: {} hanging: {:?}", hung.iter().count(), hung.iter().map(|(_, h)| &h.0.key).collect::<Vec<_>>());
        if let (Some((tf, _)), Ok(mut c)) = (hung.iter().next(), cam.single_mut()) {
            frame(&mut c, tf.translation, tf.rotation);
        }
        return;
    }
    let (Ok((me, tf, sim)), Some(b)) = (sel.single(), building) else { return };
    *done = true;
    let level: u32 = v.parse().unwrap_or(5);
    let pd = &data.0.paintings;
    info!("paintings test: {} pictures, canvases {:?}", pd.paintings.len(), pd.canvases.iter().map(|c| (c.objd, c.uv)).collect::<Vec<_>>());
    let mut rng = rand::rng();
    let items: Vec<Stack> = [0u8, 1, 2, 2, 1, 0]
        .into_iter()
        .map(|size| {
            let p = crate::paintings::paint(Some(pd), size, level, &sim.traits, false, false, false, &mut rng);
            info!("painted {} ({}, §{})", p.key, p.name, p.worth);
            Stack { kind: ItemKind::Painting, key: p.key, name: p.name.into(), quality: 0, count: 1, worth: p.worth }
        })
        .collect();
    for s in &items[3..] {
        crate::inventory::give(&mut commands, me, s.kind, s.key.clone(), s.name.clone(), 0, s.worth, 1);
    }
    // Three spots on the nearest walls.
    let here = b.local(tf.translation);
    let dist = |w: &&s3bake::types::WallBaked| {
        let (a, c) = (Vec2::from(w.a), Vec2::from(w.b));
        let t = ((here - a).dot(c - a) / (c - a).length_squared()).clamp(0.0, 1.0);
        here.distance(a + (c - a) * t)
    };
    let straight: Vec<&s3bake::types::WallBaked> =
        b.data.walls.iter().filter(|w| w.level.max(1) == 1 && ((w.a[0] - w.b[0]).abs() < 0.01 || (w.a[1] - w.b[1]).abs() < 0.01)).collect();
    let y = b.levels.get(1).copied().unwrap_or(0.0);
    let mut ctx = crate::objects::AssetCtx { baked: &data.0, meshes: &mut meshes, images: &mut images, materials: &mut mats };
    let mut first = None;
    // (With no window behind, two metres apart, facing the same way.)
    let mut near = straight;
    near.sort_by(|x, y| dist(x).total_cmp(&dist(y)));
    let mut spots: Vec<(Vec3, Quat)> = Vec::new();
    for w in near {
        let (a, c) = (Vec2::from(w.a), Vec2::from(w.b));
        let n = (c - a).normalize().perp();
        for side in [1.0, -1.0] {
            let lp = (a + c) / 2.0 + n * 0.4 * side;
            let ray = Ray3d::new(b.world(lp.x, lp.y, y) + Vec3::Y * 5.0, Dir3::NEG_Y);
            if let Some((pos, rot, _)) = crate::build::snap_to_wall(&b, ray, 1)
                && !b.opening_behind(pos, rot, 1)
                && spots.first().is_none_or(|(_, r)| (*r * Vec3::Z).dot(rot * Vec3::Z) > 0.9)
                && spots.iter().all(|(p, _)| p.distance(pos) > 1.8)
            {
                spots.push((pos, rot));
            }
        }
        if spots.len() == 3 {
            break;
        }
    }
    for (s, (pos, rot)) in items[..3].iter().zip(spots) {
        let Some((objd, design)) = crate::paintings::object(pd, s) else { continue };
        if let Some(o) = crate::home::spawn_game_object_design(&mut commands, &mut assets, &mut ctx, &catalog, objd, pos, rot, Some(design)) {
            commands.entity(o.entity).insert((crate::save::Bought, crate::paintings::Hung(s.clone())));
            first.get_or_insert((pos, rot));
            info!("hung {} at {pos:.1?}", s.key);
        }
    }
    if let (Some((pos, rot)), Ok(mut c)) = (first, cam.single_mut()) {
        frame(&mut c, pos, rot);
    }
    if std::env::var("PAINTINGS_BUY").is_ok()
        && let Some((objd, design)) = crate::paintings::object(pd, &items[3])
    {
        commands.insert_resource(crate::buy::HoldRequest { objd, design: Some(design), item: items[3].clone(), from: me });
    }
}

/// DIVE=1: a diving board on the lot's pool's edge, a couple of metres from its ladder, with the
/// camera on it.
#[allow(clippy::too_many_arguments)]
fn diving_board(
    mut commands: Commands,
    mut done: Local<bool>,
    time: Res<Time>,
    building: Option<Res<crate::building::ActiveBuilding>>,
    ladders: Query<(&Transform, &crate::interact::GameObject)>,
    mut cam: Query<&mut SimsCamera>,
    world: Res<crate::loading::CurrentWorld>,
    (data, catalog, mut assets): (Res<crate::baked::Baked>, Res<crate::loading::Catalog>, ResMut<crate::objects::ObjectAssets>),
    (mut meshes, mut images, mut mats): (ResMut<Assets<Mesh>>, ResMut<Assets<Image>>, ResMut<Assets<StandardMaterial>>),
) {
    if std::env::var("DIVE").is_err() || *done || time.elapsed_secs() < 5.0 {
        return;
    }
    let Some(b) = building else { return };
    *done = true;
    // (Near its ladder, or else by one of the pool's tiles.)
    let near = match ladders.iter().find(|(_, o)| o.kind == crate::interact::ObjectKind::PoolLadder) {
        Some((ltf, _)) => ltf.translation + ltf.rotation * Vec3::X * 2.5,
        None => {
            let Some(t) = b.data.pool.first() else {
                warn!("dive test: no pool");
                return;
            };
            b.world(t.x as f32 + 0.5, t.z as f32 + 0.5, b.levels.first().copied().unwrap_or(0.0))
        }
    };
    let Some(objd) = data.0.catalog.iter().find(|c| c.instance_name == "DivingBoardClassic").map(|c| c.objd) else { return };
    let Some((pos, rot)) = crate::build::snap_to_pool(&b, near) else {
        warn!("dive test: nowhere on the pool's edge");
        return;
    };
    let mut ctx = crate::objects::AssetCtx { baked: &data.0, meshes: &mut meshes, images: &mut images, materials: &mut mats };
    if let Some(o) = crate::home::spawn_game_object_design(&mut commands, &mut assets, &mut ctx, &catalog, objd, pos, rot, None) {
        commands.entity(o.entity).insert(crate::save::Bought);
        info!("dive test: a diving board at {pos:.1?}");
    }
    if let Ok(mut c) = cam.single_mut() {
        let fwd = rot * Vec3::Z;
        c.look_at(pos + fwd * 1.5);
        c.yaw = (fwd.x + fwd.z * 0.9).atan2(fwd.z - fwd.x * 0.9) + std::f32::consts::PI;
        c.pitch = 0.35;
        c.distance = 8.0;
        c.height_offset = (pos.y - world.data.heightmap.sample(pos.x, pos.z)).max(0.0) + 0.5;
    }
}

/// STRAND=1: once someone's swimming, the pool's ladders are taken away (to see them drown).
fn strand_swimmers(mut commands: Commands, mut done: Local<bool>, swimmers: Query<(), With<crate::swim::Swimming>>, ladders: Query<(Entity, &crate::interact::GameObject)>) {
    if *done || std::env::var("STRAND").is_err() || swimmers.is_empty() {
        return;
    }
    *done = true;
    for (e, o) in &ladders {
        if matches!(o.kind, crate::interact::ObjectKind::PoolLadder | crate::interact::ObjectKind::DivingBoard) {
            info!("strand test: the {} is gone", o.name);
            commands.entity(e).try_despawn();
        }
    }
}

/// NEAR_DEBUG=<x>,<y>,<z>,<r>: every mesh drawn within `r` of that world point (by its bounds'
/// centre), with what it belongs to (logged once, after the house is up).
#[allow(clippy::type_complexity)]
fn near_debug(
    mut done: Local<bool>,
    time: Res<Time>,
    meshes: Res<Assets<Mesh>>,
    q: Query<(Entity, &Mesh3d, &GlobalTransform, &InheritedVisibility, Option<&ChildOf>)>,
    names: Query<(Option<&crate::interact::GameObject>, Has<crate::building::BuildingPiece>, Has<crate::building::WallFace>, Has<crate::building::FloorMesh>)>,
    building: Option<Res<crate::building::ActiveBuilding>>,
) {
    let Some(v) = std::env::var("NEAR_DEBUG").ok().map(|s| s.split(',').filter_map(|x| x.parse::<f32>().ok()).collect::<Vec<_>>()).filter(|v| v.len() == 4) else { return };
    if *done || time.elapsed_secs() < 12.0 {
        return;
    }
    *done = true;
    info!("near: house levels {:?}", building.as_ref().map(|b| b.levels.clone()));
    let (at, r) = (Vec3::new(v[0], v[1], v[2]), v[3]);
    for (e, m, tf, vis, parent) in &q {
        let Some(aabb) = meshes.get(&m.0).and_then(|m| bevy::camera::primitives::MeshAabb::compute_aabb(m)) else { continue };
        let c = tf.transform_point(Vec3::from(aabb.center));
        if c.distance(at) > r {
            continue;
        }
        let who = |x: Entity| names.get(x).ok().map(|(o, piece, face, floor)| format!("{:?} piece {piece} face {face} floor {floor}", o.map(|o| o.name.clone())));
        info!(
            "near: {e:?} centre {c:.2} half {:.2?} visible {} self [{}] parent {:?} [{}]",
            Vec3::from(aabb.half_extents),
            vis.get(),
            who(e).unwrap_or_default(),
            parent.map(|p| p.parent()),
            parent.and_then(|p| who(p.parent())).unwrap_or_default()
        );
    }
}

/// ROUTE_DEBUG=<object kind>: on a community lot, each such object's use point, whether its
/// grid cell is free and whether there's a way to it from the lot's way in (logged once).
fn route_debug(
    mut done: Local<bool>,
    visited: Option<Res<crate::visit::VisitedLot>>,
    objects: Query<(&crate::interact::GameObject, &Transform, Has<crate::visit::LotObject>)>,
    (home, sel, time): (Option<Res<crate::nav::NavGrid>>, Query<&Transform, With<crate::sim::Selected>>, Res<Time>),
) {
    let Ok(kind) = std::env::var("ROUTE_DEBUG") else { return };
    // (On a community lot from its way in; at home, from the selected Sim.)
    let (g, from, town) = match (&visited, &home, sel.single()) {
        (Some(v), _, _) => (&v.grid, v.exit, true),
        (None, Some(h), Ok(s)) if time.elapsed_secs() > 12.0 => (h.as_ref(), s.translation.xz(), false),
        _ => return,
    };
    if *done || g.dirty {
        return;
    }
    *done = true;
    for (o, tf, _) in objects.iter().filter(|(o, _, lot)| *lot == town && format!("{:?}", o.kind).eq_ignore_ascii_case(&kind)) {
        let p = o.use_point(tf);
        let cell = g.cell_of(p);
        let free = cell.is_some_and(|(x, z)| !g.is_blocked(x, z));
        let path = g.find_path(from, p).map(|w| w.len());
        // (How much free ground is joined to the use point, and how far it goes.)
        let mut seen = std::collections::HashSet::new();
        let mut open: Vec<(usize, usize)> = cell.into_iter().collect();
        let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
        while let Some((x, z)) = open.pop() {
            if seen.len() > 5000 || !seen.insert((x, z)) || g.is_blocked(x, z) {
                continue;
            }
            let c = g.center_of(x, z);
            (lo, hi) = (lo.min(c), hi.max(c));
            for (dx, dz) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                let (nx, nz) = (x as i32 + dx, z as i32 + dz);
                if nx >= 0 && nz >= 0 && (nx as usize) < g.w && (nz as usize) < g.h {
                    open.push((nx as usize, nz as usize));
                }
            }
        }
        info!("route debug: {} at {:.1?}, use point {p:.1?}: cell free {free}, path {path:?}, {} cells joined, {lo:.1?}..{hi:.1?}", o.name, tf.translation, seen.len());
        // (The grid round it: # blocked, . free, U the use point, O the object.)
        if let Some((ux, uz)) = cell {
            let oc = g.cell_of(tf.translation.xz());
            for z in uz.saturating_sub(8)..(uz + 9).min(g.h) {
                let row: String = (ux.saturating_sub(12)..(ux + 13).min(g.w))
                    .map(|x| if (x, z) == (ux, uz) { 'U' } else if Some((x, z)) == oc { 'O' } else if g.is_blocked(x, z) { '#' } else { '.' })
                    .collect();
                info!("route debug: {row}");
            }
        }
    }
}

/// BUY_CLOSE_AT=<seconds>: buy mode closed then (with whatever's in hand), and the selected
/// Sim's inventory logged before and after.
fn buy_close(mut commands: Commands, time: Res<Time>, mut state: Local<u8>, mut buy: ResMut<crate::buy::BuyMode>, sel: Query<&crate::inventory::Inventory, With<crate::sim::Selected>>) {
    let Some(at) = std::env::var("BUY_CLOSE_AT").ok().and_then(|v| v.parse::<f32>().ok()) else { return };
    let t = time.elapsed_secs();
    let log = |when: &str| {
        let items: Vec<String> = sel.single().map(|i| i.0.iter().map(|s| format!("{}×{}", s.key, s.count)).collect()).unwrap_or_default();
        info!("buy close test {when}: holding {}, inventory {items:?}", buy.placing.as_ref().map_or("nothing".to_string(), |p| format!("{:?}", p.item.as_ref().map(|i| &i.key))));
    };
    if *state == 0 && t > at {
        log("before");
        buy.active = false;
        buy.drop_tools(&mut commands);
        *state = 1;
    } else if *state == 1 && t > at + 2.0 {
        log("after");
        *state = 2;
    }
}

/// EXHAUST=<first name>: that Sim's energy (or BLADDER_FAIL=<first name>: bladder; SMELLY:
/// hygiene) runs out, once, a few seconds in (`*`: the selected Sim's).
fn run_out(mut sims: Query<(&crate::sim::Sim, &mut crate::sim::Motives, Has<crate::sim::Selected>)>, mut done: Local<bool>, time: Res<Time>) {
    if *done || time.elapsed_secs() < 8.0 {
        return;
    }
    for (var, motive) in [("EXHAUST", crate::sim::ENERGY), ("BLADDER_FAIL", crate::sim::BLADDER), ("SMELLY", crate::sim::HYGIENE)] {
        let Ok(who) = std::env::var(var) else { continue };
        *done = true;
        for (s, mut m, selected) in &mut sims {
            if s.first == who || (who == "*" && selected) {
                info!("{}'s {var} runs out", s.first);
                m.0[motive] = -100.0;
            }
        }
    }
}

/// HOMEWORK=<first name>[:<percent done>],...: a few seconds in, those Sims have homework to do.
fn give_homework(mut commands: Commands, sims: Query<(Entity, &crate::sim::Sim)>, mut done: Local<bool>, time: Res<Time>) {
    if *done || time.elapsed_secs() < 8.0 {
        return;
    }
    let Ok(list) = std::env::var("HOMEWORK") else { return };
    *done = true;
    // (`<first name>[:<percent done>],...`.)
    for who in list.split(',') {
        let (who, done) = who.split_once(':').map_or((who, 0.0), |(w, p)| (w, p.parse().unwrap_or(0.0)));
        for (e, s) in &sims {
            if s.first.eq_ignore_ascii_case(who.trim()) {
                info!("{} has homework ({done}% done)", s.first);
                commands.entity(e).insert(crate::rabbitholes::Homework(done, false));
            }
        }
    }
}

/// TOPICS=<topic>,<topic>... (the game's topic names): a few seconds in, every Sim has them
/// (`Thank For Cooking` about the selected Sim).
fn give_topics(sims: Query<(Entity, Has<crate::sim::Selected>), With<crate::sim::Sim>>, selected: Query<Entity, With<crate::sim::Selected>>, mut topics: MessageWriter<crate::topics::AddTopic>, mut done: Local<bool>, time: Res<Time>) {
    if *done || time.elapsed_secs() < 8.0 {
        return;
    }
    let Ok(list) = std::env::var("TOPICS") else { return };
    *done = true;
    let about = selected.single().ok();
    for name in list.split(',') {
        let name: &'static str = Box::leak(name.trim().to_string().into_boxed_str());
        for (e, me) in &sims {
            info!("test topic: {name}");
            topics.write(crate::topics::AddTopic { sim: e, name, about: about.filter(|_| !me) });
        }
    }
}

/// ALL_USE=<Kind>:<option>: ten seconds in, every grown-up of the household is sent to the
/// nearest such object for it, one after another (two Sims to one double bed).
fn all_use(
    time: Res<Time>,
    mut done: Local<bool>,
    mut sims: Query<(&crate::sim::Sim, &Transform, &mut crate::interact::ActionQueue), With<crate::sim::HouseholdMember>>,
    objects: Query<(Entity, &crate::interact::GameObject, &Transform)>,
) {
    if *done || time.elapsed_secs() < 10.0 {
        return;
    }
    let Ok(want) = std::env::var("ALL_USE") else { return };
    let (kind, name) = want.split_once(':').unwrap_or((want.as_str(), ""));
    let mut sent = 0;
    for (sim, tf, mut q) in &mut sims {
        if !sim.age.is_grown() {
            continue;
        }
        let Some((e, o, _)) = objects
            .iter()
            .filter(|(_, o, _)| format!("{:?}", o.kind).eq_ignore_ascii_case(kind))
            .min_by(|a, b| a.2.translation.distance(tf.translation).total_cmp(&b.2.translation.distance(tf.translation)))
        else {
            continue;
        };
        let Some((def, d)) = crate::interact::interactions_for(o.kind).iter().enumerate().find(|(_, d)| name.is_empty() || d.name.eq_ignore_ascii_case(name)) else { continue };
        q.0.clear();
        q.push_player(crate::interact::Action::new(d.name, crate::interact::ActionKind::Object { target: e, def }, false));
        info!("all use: {} to {} the {}", sim.first, d.name, o.name);
        sent += 1;
    }
    *done = sent > 0;
}

/// IDLE_SHOTS=<folder>: a picture of the selected Sim halfway through each idle they play (a
/// dozen at most), named after it.
fn idle_shots(mut commands: Commands, idling: Query<&crate::idles::Idling, With<crate::sim::Selected>>, mut was: Local<f32>, mut n: Local<u32>) {
    let Ok(dir) = std::env::var("IDLE_SHOTS") else { return };
    let Ok(i) = idling.single() else {
        *was = 0.0;
        return;
    };
    let (name, at) = i.progress();
    if *was < 0.5 && at >= 0.5 && *n < 12 {
        *n += 1;
        let path = std::path::Path::new(&dir).join(format!("idle{:02}_{name}.png", *n));
        info!("shot {}", path.display());
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
    }
    *was = at;
}

/// REACT_SHOTS=<folder>: the camera to each Sim as they start reacting to something (see
/// `reactions`), and a picture of them halfway through it, up to a dozen.
fn react_shots(
    mut commands: Commands,
    sims: Query<(Entity, &crate::sim::Sim, &Transform, &crate::interact::ActionQueue)>,
    mut cam: Query<&mut SimsCamera>,
    mut shot: Local<Vec<Entity>>,
    mut n: Local<u32>,
) {
    let Ok(dir) = std::env::var("REACT_SHOTS") else { return };
    for (e, sim, tf, queue) in &sims {
        let Some(a) = queue.0.front().filter(|a| a.label == "React") else {
            shot.retain(|s| *s != e);
            continue;
        };
        let (crate::interact::Phase::Running(t), crate::interact::ActionKind::Outro { secs, .. }) = (a.phase, &a.kind) else { continue };
        if t < 0.2 && !shot.contains(&e)
            && let Ok(mut c) = cam.single_mut()
        {
            c.focus = tf.translation;
            c.distance = 7.0;
        }
        if t >= secs * 0.5 && !shot.contains(&e) && *n < 12 {
            shot.push(e);
            *n += 1;
            let path = std::path::Path::new(&dir).join(format!("react{:02}_{}.png", *n, sim.first));
            info!("shot {}", path.display());
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
        }
    }
}

/// FACE_SHOTS=<folder>: while the selected Sim's face shows an expression (see `faces`), the
/// camera close in front of it, and a picture a second in, up to six.
fn face_shots(
    mut commands: Commands,
    sel: Query<(&Transform, &crate::sim::Sim, Option<&crate::anim::FaceOverlay>), With<crate::sim::Selected>>,
    mut cam: Query<&mut SimsCamera>,
    mut shot: Local<Option<String>>,
    mut n: Local<u32>,
) {
    let Ok(dir) = std::env::var("FACE_SHOTS") else { return };
    let (Ok((tf, sim, face)), Ok(mut c)) = (sel.single(), cam.single_mut()) else { return };
    let Some(face) = face else {
        *shot = None;
        return;
    };
    let ahead = tf.rotation * Vec3::Z;
    c.focus = tf.translation;
    c.yaw = ahead.x.atan2(ahead.z);
    c.pitch = 0.08;
    c.distance = 1.0;
    c.height_offset = if sim.age == crate::sim::Age::Child { 1.0 } else { 1.55 };
    if face.time >= 1.0 && shot.as_deref() != Some(face.clip.as_str()) && *n < 6 {
        *shot = Some(face.clip.clone());
        *n += 1;
        let path = std::path::Path::new(&dir).join(format!("face{:02}_{}.png", *n, face.clip));
        info!("shot {}", path.display());
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
    }
}

/// SPAWN_SHOTS=<Kind>:<folder>: the camera to each object of that kind as it's put down (a pile
/// of clothes left on the floor), and a picture of it a moment later, up to six.
fn spawn_shots(
    mut commands: Commands,
    time: Res<Time>,
    added: Query<(&crate::interact::GameObject, &Transform), Added<crate::interact::GameObject>>,
    mut cam: Query<&mut SimsCamera>,
    mut due: Local<Option<f32>>,
    mut n: Local<u32>,
) {
    let Some((kind, dir)) = std::env::var("SPAWN_SHOTS").ok().and_then(|v| v.split_once(':').map(|(k, d)| (k.to_string(), d.to_string()))) else { return };
    if let Some(at) = *due
        && time.elapsed_secs() >= at
    {
        *due = None;
        *n += 1;
        let path = std::path::Path::new(&dir).join(format!("spawn{:02}.png", *n));
        info!("shot {}", path.display());
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
    }
    if due.is_some() || *n >= 6 {
        return;
    }
    if let Some((_, tf)) = added.iter().find(|(o, _)| format!("{:?}", o.kind).eq_ignore_ascii_case(&kind))
        && let Ok(mut c) = cam.single_mut()
    {
        c.focus = tf.translation;
        c.distance = 4.0;
        *due = Some(time.elapsed_secs() + 1.5);
    }
}

/// SPIN_SHOTS=<folder>: a picture of each change of clothes mid-turn (in the sparkles) and just
/// after (in the new clothes), up to a dozen.
fn spin_shots(mut commands: Commands, spins: Query<&crate::dressing::ClothesSpin>, mut was: Local<Vec<f32>>, mut n: Local<u32>) {
    let Ok(dir) = std::env::var("SPIN_SHOTS") else { return };
    let now: Vec<f32> = spins.iter().map(|s| s.at()).collect();
    for t in &now {
        let before = was.iter().copied().filter(|w| w <= t).fold(-1.0f32, f32::max);
        for mark in [0.4, 0.75] {
            if before < mark && *t >= mark && *n < 12 {
                *n += 1;
                let path = std::path::Path::new(&dir).join(format!("spin{:02}_{mark}.png", *n));
                info!("shot {}", path.display());
                commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
            }
        }
    }
    *was = now;
}

/// ZOOM_SHOTS=<folder>:<d1>,<d2>,...: from twelve seconds in, the camera zoomed out to each
/// distance in turn (from where `--cam` put it), a picture of each once it's settled.
fn zoom_shots(mut commands: Commands, time: Res<Time>, mut cam: Query<&mut SimsCamera>, mut step: Local<(usize, f32)>) {
    let Some((dir, list)) = std::env::var("ZOOM_SHOTS").ok().and_then(|v| v.rsplit_once(':').map(|(a, b)| (a.to_string(), b.to_string()))) else { return };
    let dists: Vec<f32> = list.split(',').filter_map(|d| d.trim().parse().ok()).collect();
    let now = time.elapsed_secs();
    if now < 12.0 || step.0 >= dists.len() * 2 {
        return;
    }
    if now < step.1 {
        return;
    }
    let i = step.0 / 2;
    if step.0 % 2 == 0 {
        if let Ok(mut c) = cam.single_mut() {
            c.distance = dists[i];
        }
        *step = (step.0 + 1, now + 3.0);
    } else {
        let path = std::path::Path::new(&dir).join(format!("zoom_{:03}.png", dists[i] as i32));
        info!("shot {}", path.display());
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
        *step = (step.0 + 1, now + 0.5);
    }
}

/// QUEUE_DIFF=1: each household Sim's queue whenever it changes (labels, cancelled ones marked
/// with a `~`), to see where an action came from.
fn queue_diff(
    clock: Res<crate::clock::GameClock>,
    mut was: Local<std::collections::HashMap<Entity, Vec<String>>>,
    sims: Query<(Entity, &crate::sim::Sim, &crate::interact::ActionQueue), With<crate::sim::HouseholdMember>>,
) {
    if std::env::var("QUEUE_DIFF").is_err() {
        return;
    }
    for (e, sim, q) in &sims {
        let now: Vec<String> = q.0.iter().map(|a| format!("{}{}", if a.cancel { "~" } else { "" }, a.label)).collect();
        if was.get(&e) != Some(&now) {
            info!("queue diff {} @{:.0}: {:?}", sim.first, clock.minutes, now);
            was.insert(e, now);
        }
    }
}

/// QUEUE_LOG=<seconds>: that often, what each Sim of the household is about (the action, its
/// phase, whether they've a path and how far along it, and where they are): for finding Sims
/// who stall. One with nothing to do that their free will is kept from is logged with what
/// keeps it ("idle ...").
#[allow(clippy::type_complexity)]
fn queue_log(
    time: Res<Time>,
    clock: Res<crate::clock::GameClock>,
    mut last: Local<f32>,
    sims: Query<(Entity, &crate::sim::Sim, &Transform, &crate::interact::ActionQueue, Option<&crate::nav::PathFollow>, Has<crate::portraits::Staged>, Has<crate::anim::ActionClip>), With<crate::sim::HouseholdMember>>,
    blockers: Query<(
        Option<&crate::interact::SocialPartner>,
        Has<crate::meals::MealRequest>,
        Has<crate::meals::ServingFrom>,
        Has<crate::fire::Panicking>,
        Has<crate::fire::OnFire>,
        Has<crate::interact::OffLot>,
        Has<crate::doorbell::AtTheDoor>,
        Has<crate::reactions::Pending>,
        Has<crate::privacy::WaitingForPrivacy>,
    )>,
) {
    let Some(every) = std::env::var("QUEUE_LOG").ok().and_then(|v| v.parse::<f32>().ok()) else { return };
    if time.elapsed_secs() - *last < every {
        return;
    }
    *last = time.elapsed_secs();
    for (e, sim, tf, q, path, staged, clip) in &sims {
        if q.0.is_empty()
            && let Ok((partner, meal, serving, panic, burning, off, door, pending, privacy)) = blockers.get(e)
        {
            let flags = [("meal request", meal), ("serving", serving), ("panicking", panic), ("burning", burning), ("off lot", off), ("at the door", door), ("reaction pending", pending), ("waiting for privacy", privacy)];
            let on: Vec<&str> = flags.iter().filter(|f| f.1).map(|f| f.0).collect();
            if partner.is_some() || !on.is_empty() {
                info!("idle {} @{:.0}: partner of {:?}, {:?}", sim.first, clock.minutes, partner.map(|p| p.0), on);
            }
        }
        let path = path.map(|p| (p.done, p.waypoints.len()));
        info!(
            "queue {} @{:.0}: {:?} path {:?} staged {} clip {} at {:.1},{:.1},{:.1} then {:?}",
            sim.first,
            clock.minutes,
            q.0.front().map(|a| (&a.label, a.phase)),
            path,
            staged,
            clip,
            tf.translation.x,
            tf.translation.y,
            tf.translation.z,
            q.0.iter().skip(1).map(|a| a.label.as_str()).collect::<Vec<_>>()
        );
    }
}

/// LOOK_KIND=<Kind>: the camera held on the household's first such object (a stove, to see it
/// burn), from FOLLOW_DIST / FOLLOW_YAW / FOLLOW_PITCH.
/// (LOOK_AT=<x>,<y>,<z>: the camera held on that place instead.)
fn look_kind(time: Res<Time>, objects: Query<(&crate::interact::GameObject, &GlobalTransform)>, mut cam: Query<&mut SimsCamera>) {
    if time.elapsed_secs() < 8.0 {
        return;
    }
    let at = std::env::var("LOOK_AT").ok().and_then(|v| {
        let p: Vec<f32> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
        (p.len() == 3).then(|| Vec3::new(p[0], p[1], p[2]))
    });
    let target = match (at, std::env::var("LOOK_KIND")) {
        (Some(p), _) => Some(p),
        (None, Ok(kind)) => objects.iter().find(|(o, _)| format!("{:?}", o.kind).eq_ignore_ascii_case(&kind)).map(|(_, g)| g.translation()),
        _ => return,
    };
    let (Some(target), Ok(mut c)) = (target, cam.single_mut()) else { return };
    c.look_at(target);
    let env = |k: &str| std::env::var(k).ok().and_then(|d| d.parse::<f32>().ok());
    if let Some(d) = env("FOLLOW_DIST") {
        c.distance = d;
    }
    if let Some(y) = env("FOLLOW_YAW") {
        c.yaw = y;
    }
    if let Some(p) = env("FOLLOW_PITCH") {
        c.pitch = p;
    }
}

/// GRIME=<0-100>: every bathroom thing that dirty, a few seconds in.
fn set_grime(time: Res<Time>, mut done: Local<bool>, mut grime: Query<&mut crate::grime::Grime>) {
    if *done || time.elapsed_secs() < 9.0 {
        return;
    }
    let Some(v) = std::env::var("GRIME").ok().and_then(|v| v.parse::<f32>().ok()) else { return };
    for mut g in &mut grime {
        g.0 = v;
        *done = true;
    }
}

fn keep_hungry(mut sims: Query<(&crate::sim::Sim, &mut crate::sim::Motives), With<crate::sim::HouseholdMember>>, mut dirtied: Local<bool>, time: Res<Time>) {
    // (DIRTY=1: the household start in need of a wash, once; FULL=1: not hungry at all, once.)
    if !*dirtied && (std::env::var("DIRTY").is_ok() || std::env::var("FULL").is_ok() && time.elapsed_secs() > 10.0) && !sims.is_empty() {
        for (_, mut m) in &mut sims {
            if std::env::var("DIRTY").is_ok() {
                m.0[crate::sim::HYGIENE] = -80.0;
            }
            if std::env::var("FULL").is_ok() {
                m.0[crate::sim::HUNGER] = 90.0;
            }
        }
        *dirtied = true;
    }
    // (MISERABLE=<first name>: fun, company and hygiene kept at their worst, hungry and tired, for a temper.)
    if let Ok(who) = std::env::var("MISERABLE") {
        for (s, mut m) in &mut sims {
            if s.first == who {
                for i in [crate::sim::FUN, crate::sim::SOCIAL, crate::sim::HYGIENE] {
                    m.0[i] = -100.0;
                }
                m.0[crate::sim::HUNGER] = -50.0;
                m.0[crate::sim::ENERGY] = -50.0;
            }
        }
    }
    let Ok(who) = std::env::var("HUNGRY") else { return };
    for (s, mut m) in &mut sims {
        if s.first == who {
            m.0[crate::sim::HUNGER] = -100.0;
        }
    }
}

/// ASK=<lifetime|career:<career>>: once play is under way, the selected Sim is asked to pick a
/// lifetime wish, or is put just past the branch of that career and asked which path to take.
fn ask_question(
    mut commands: Commands,
    time: Res<Time>,
    mut done: Local<bool>,
    mut questions: ResMut<crate::dialog::Questions>,
    ui: Option<Res<crate::icons::GameUi>>,
    sel: Query<(Entity, &crate::sim::Sim), With<crate::sim::Selected>>,
    mut wishes: Query<&mut crate::wishes::Wishes>,
    mut queues: Query<&mut crate::interact::ActionQueue>,
    objects: Query<&crate::interact::GameObject>,
    mut recipe_done: Local<bool>,
) {
    // RECIPE=<key>: the selected Sim's next meal is that recipe.
    // RECIPE_NEXT=<key>: queue another recipe before the first finishes.
    if let (Ok(key), Some(ui)) = (std::env::var("RECIPE"), ui.as_ref())
        && let Ok((e, _)) = sel.single()
        && !*recipe_done
        && let Some(r) = ui.data.recipes.iter().position(|r| r.key == key)
        && let Ok(mut queue) = queues.get_mut(e)
        && let Some(action) = queue.0.iter_mut().find(|a| {
            let crate::interact::ActionKind::Object { target, def } = a.kind else { return false };
            !a.cancel && objects.get(target).ok().and_then(|o| crate::interact::interactions_for(o.kind).get(def))
                .is_some_and(|d| d.special == crate::interact::Special::ServeMeal)
        })
    {
        action.recipe_choice = Some(r);
        action.label = format!("Cook: {}", ui.data.recipes[r].name);
        let kind = action.kind.clone();
        if let Ok(next) = std::env::var("RECIPE_NEXT")
            && let Some(recipe) = ui.data.recipes.iter().position(|r| r.key == next)
        {
            let mut next = crate::interact::Action::new(format!("Cook: {}", ui.data.recipes[recipe].name), kind, false);
            next.recipe_choice = Some(recipe);
            queue.push_player(next);
        }
        *recipe_done = true;
    }
    // LTW=<name>: the selected Sim's lifetime wish.
    if let Ok(name) = std::env::var("LTW")
        && let Ok((e, _)) = sel.single()
        && !*done
        && time.elapsed_secs() > 4.0
        && let Some(i) = crate::lifetime::LIFETIME_WISHES.iter().position(|w| w.name.eq_ignore_ascii_case(&name))
    {
        *done = true;
        commands.entity(e).insert(crate::lifetime::LifetimeWish::new(i));
    }
    let Ok(what) = std::env::var("ASK") else { return };
    if *done || time.elapsed_secs() < 3.0 {
        return;
    }
    let Ok((e, sim)) = sel.single() else { return };
    // LTH=<points>: lifetime happiness to spend.
    if what == "rewards" {
        if let (Some(ui), Ok(mut w)) = (ui.as_ref(), wishes.get_mut(e)) {
            *done = true;
            if let Some(n) = std::env::var("LTH").ok().and_then(|n| n.parse().ok()) {
                w.points = n;
            }
            crate::wishes::ask_reward(&mut questions, &ui.data, e, sim, &w);
        }
        return;
    }
    *done = true;
    if what == "lifetime" {
        crate::lifetime::ask_lifetime_wish(&mut questions, ui.as_ref().map(|u| &*u.data), e, sim);
        commands.entity(e).remove::<crate::lifetime::LifetimeWish>().insert(crate::lifetime::ChoosingLifetimeWish);
    } else if let Some(name) = what.strip_prefix("career:")
        && let Some(track) = crate::careers::careers().iter().position(|c| c.name == name)
        && let Some(at) = crate::careers::careers()[track].branch_at
    {
        let mut job = crate::careers::Job::new(track);
        job.level = at;
        questions.ask_career_path(e, sim, &job);
        commands.entity(e).insert(job);
    }
}

/// WATCH_INSECT=<distance>: the camera keeps to the first butterfly or beetle about.
fn watch_insect(
    mut q: Query<&mut SimsCamera>,
    insects: Query<(&GlobalTransform, &crate::interact::GameObject), With<crate::collecting::Insect>>,
    objects: Query<(&GlobalTransform, &crate::interact::GameObject, (Has<crate::fireplace::Lit>, Has<crate::effects::TvOn>), &crate::interact::UsedBy)>,
) {
    // WATCH_KIND=<kind>,<distance>[,<yaw>[,<pitch>]]: the camera on the first object of that kind.
    if let Some((kind, d, yaw, pitch)) = std::env::var("WATCH_KIND").ok().and_then(|v| {
        let mut it = v.split(',');
        let (k, d) = (it.next()?.to_string(), it.next()?.parse::<f32>().ok()?);
        Some((k, d, it.next().and_then(|y| y.parse::<f32>().ok()), it.next().and_then(|p| p.parse::<f32>().ok())))
    }) {
        // (One in use, or a lit fireplace, first.)
        let mut of_kind: Vec<_> = objects.iter().filter(|(_, o, _, _)| format!("{:?}", o.kind) == kind || o.name.contains(&kind)).collect();
        of_kind.sort_by_key(|(_, _, (lit, on), used)| (used.0.is_none() && !*on, !*lit));
        if let (Ok(mut cam), Some((g, _, _, _))) = (q.single_mut(), of_kind.first()) {
            cam.look_at(g.translation());
            cam.distance = d;
            if let Some(y) = yaw {
                cam.yaw = y;
            }
            if let Some(p) = pitch {
                cam.pitch = p;
            }
        }
        return;
    }
    let Some(d) = std::env::var("WATCH_INSECT").ok().and_then(|v| v.parse::<f32>().ok()) else { return };
    // (Butterflies first.)
    let first = insects.iter().find(|(_, o)| o.kind == crate::interact::ObjectKind::Butterfly).or_else(|| insects.iter().next()).map(|(g, _)| g);
    let (Ok(mut cam), Some(g)) = (q.single_mut(), first) else { return };
    cam.look_at(g.translation());
    cam.distance = d;
}

/// Applies `--cam` shortly after play starts (after the move-in camera placement).
fn apply_cam(args: Res<AutoArgs>, time: Res<Time>, mut since: Local<Option<f32>>, mut done: Local<bool>, mut q: Query<&mut SimsCamera>, world: Option<Res<crate::loading::CurrentWorld>>) {
    let Some(c) = args.cam else { return };
    if *done {
        return;
    }
    // (Held for the first seconds of play, over the move-in camera.)
    let t0 = *since.get_or_insert(time.elapsed_secs());
    if let Ok(mut cam) = q.single_mut() {
        // (At the ground there.)
        let y = world.as_ref().map_or(0.0, |w| w.data.heightmap.sample(c[0], c[1]));
        cam.look_at(Vec3::new(c[0], y, c[1]));
        cam.distance = c[2];
        cam.yaw = c[3];
        cam.pitch = c[4];
        *done = time.elapsed_secs() - t0 > 6.0;
    }
}

#[allow(clippy::too_many_arguments)]
fn auto_screenshot(
    args: Res<AutoArgs>,
    time: Res<Time>,
    mut start: Local<Option<f32>>,
    mut state: Local<u8>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    sims: Query<(Entity, &crate::sim::Sim, &Visibility, &GlobalTransform)>,
    children: Query<&Children>,
    vis: Query<(&InheritedVisibility, Option<&Name>, Has<Mesh3d>)>,
) {
    let Some(path) = &args.screenshot else { return };
    let t = time.elapsed_secs();
    let s = *start.get_or_insert(t);
    match *state {
        0 if t - s > args.shot_delay => {
            info!("autotest: {:.1} fps (frame {:.2} ms)", 1.0 / time.delta_secs().max(1e-4), time.delta_secs() * 1000.0);
            // Hidden Sims must not leave visible parts behind.
            for (e, sim, v, tf) in &sims {
                if *v != Visibility::Hidden {
                    continue;
                }
                let leaked = children.iter_descendants(e).filter(|c| vis.get(*c).is_ok_and(|(iv, _, mesh)| mesh && iv.get())).count();
                if leaked > 0 {
                    warn!("autotest: hidden {} at {:?} still shows {leaked} meshes", sim.full_name(), tf.translation());
                }
            }
            commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path.clone()));
            *state = 1;
        }
        1 if t - s > args.shot_delay + 2.0 => {
            *state = 2;
            if args.exit_after {
                info!("autotest: exiting");
                exit.write(AppExit::Success);
            }
        }
        _ => {}
    }
}

/// Lays out catalog objects in a grid near the camera start, for visual checks.
fn showroom(
    args: Res<AutoArgs>,
    data: Res<crate::baked::Baked>,
    world: Res<crate::loading::CurrentWorld>,
    start: Option<Res<CameraStart>>,
    mut assets: ResMut<crate::objects::ObjectAssets>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
) {
    let Some((count, skip)) = args.showroom else { return };
    let origin = start.map(|s| s.0).unwrap_or(Vec3::new(1024.0, 0.0, 1024.0));
    // SHOWROOM_NAMES=<a,b,...>: just those catalogue objects (by internal name).
    let names: Option<Vec<String>> = std::env::var("SHOWROOM_NAMES").ok().map(|v| v.split(',').map(|s| s.to_ascii_lowercase()).collect());
    let keys: Vec<s3bake::Key> =
        data.0.catalog.iter().filter(|c| names.as_ref().is_none_or(|n| n.contains(&c.instance_name.to_ascii_lowercase()))).map(|c| c.objd).collect();
    let mut ctx = crate::objects::AssetCtx {
        baked: &data.0,
        meshes: &mut meshes,
        images: &mut images,
        materials: &mut materials,
    };
    let cols = (count as f32).sqrt().ceil() as usize;
    let mut placed = 0;
    for k in keys.into_iter().skip(skip) {
        if placed >= count {
            break;
        }
        let parts = assets.object(&mut ctx, k);
        let Some((mn, mx)) = crate::objects::parts_bounds(&parts) else { continue };
        if (mx - mn).max_element() > 6.0 {
            continue;
        }
        let (gx, gz) = ((placed % cols) as f32, (placed / cols) as f32);
        let x = origin.x + gx * 3.0;
        let z = origin.z + gz * 3.0;
        let y = world.data.heightmap.sample(x, z);
        crate::objects::spawn_parts(&mut commands, &parts, Transform::from_xyz(x, y, z));
        placed += 1;
    }
    info!("showroom: placed {placed} objects");
}

/// `--portrait`: keep the camera on the selected sim at head height.
fn portrait_cam(
    mut commands: Commands,
    args: Res<AutoArgs>,
    sel: Query<&Transform, With<crate::sim::Selected>>,
    members: Query<(Entity, &crate::sim::Sim, Has<crate::sim::Selected>), With<crate::sim::HouseholdMember>>,
    mut cam: Query<&mut SimsCamera>,
) {
    if let Some(want) = &args.select
        && let Some((e, _, is_sel)) = members
            .iter()
            .find(|(_, s, _)| {
                s.first.eq_ignore_ascii_case(want)
                    || (want == "@baby" && s.age == crate::sim::Age::Baby)
                    || (want == "@man" && !s.female && s.age.is_grown())
                    || (want == "@woman" && s.female && s.age.is_grown())
            })
    {
        for (o, _, selected) in &members {
            if selected && o != e {
                commands.entity(o).remove::<crate::sim::Selected>();
            }
        }
        if !is_sel {
            commands.entity(e).insert(crate::sim::Selected);
        }
    }
    if !args.portrait {
        return;
    }
    if let (Ok(t), Ok(mut c)) = (sel.single(), cam.single_mut()) {
        let fwd = t.rotation * Vec3::Z;
        c.look_at(t.translation);
        c.height_offset = std::env::var("PORTRAIT_HEIGHT").ok().and_then(|v| v.parse().ok()).unwrap_or(1.25);
        c.distance = std::env::var("PORTRAIT_DIST").ok().and_then(|v| v.parse().ok()).unwrap_or(2.6);
        c.pitch = std::env::var("PORTRAIT_PITCH").ok().and_then(|v| v.parse().ok()).unwrap_or(0.12);
        c.yaw = fwd.x.atan2(fwd.z) + std::env::var("PORTRAIT_YAW").ok().and_then(|v| v.parse().ok()).unwrap_or(0.35);
    }
}

/// `--balloon`: the balloon again every three seconds.
fn auto_balloon(
    args: Res<AutoArgs>,
    time: Res<Time>,
    mut next: Local<f32>,
    sel: Query<Entity, With<crate::sim::Selected>>,
    members: Query<Entity, With<crate::sim::HouseholdMember>>,
    mut commands: Commands,
) {
    let Some(spec) = &args.balloon else { return };
    if time.elapsed_secs() < *next {
        return;
    }
    let Ok(e) = sel.single() else { return };
    *next = time.elapsed_secs() + 3.0;
    let mut parts = spec.split(':');
    let kind = match parts.next() {
        Some("speech") => crate::balloons::BalloonKind::Speech,
        Some("dream") => crate::balloons::BalloonKind::Dream,
        _ => crate::balloons::BalloonKind::Thought,
    };
    let mut icon = parts.next().unwrap_or("balloon_question").to_string();
    // "@other": another household member's picture.
    if icon == "@other"
        && let Some(o) = members.iter().find(|m| *m != e)
    {
        icon = format!("@portrait:{}", o.to_bits());
    }
    let axis = parts.next().and_then(|a| a.parse().ok()).unwrap_or(0);
    commands.entity(e).insert(crate::balloons::BalloonRequest { kind, icon, axis });
}

/// `--paint`: once the house is in, every indoor wall side gets the dearest wallpaper and the
/// ground floor the dearest flooring, through the same repainting the build tool uses.
#[allow(clippy::too_many_arguments)]
fn auto_paint(
    args: Res<AutoArgs>,
    mut done: Local<bool>,
    time: Res<Time>,
    mut since: Local<Option<f32>>,
    mut commands: Commands,
    ui: Option<Res<crate::icons::GameUi>>,
    mut building: Option<ResMut<crate::building::ActiveBuilding>>,
    (data, mut assets): (Res<crate::baked::Baked>, ResMut<crate::objects::ObjectAssets>),
    (mut meshes, mut images, mut materials): (ResMut<Assets<Mesh>>, ResMut<Assets<Image>>, ResMut<Assets<StandardMaterial>>),
    mut faces: Query<(&crate::building::WallFace, &mut MeshMaterial3d<StandardMaterial>)>,
) {
    if !args.paint || *done {
        return;
    }
    let t0 = *since.get_or_insert(time.elapsed_secs());
    if time.elapsed_secs() - t0 < 3.0 {
        return;
    }
    let (Some(ui), Some(b)) = (ui, building.as_deref_mut()) else { return };
    *done = true;
    let pick = |floor: bool| ui.data.patterns.iter().filter(|p| p.floor == floor).max_by_key(|p| p.price).map(|p| p.texture);
    let (Some(wall_tex), Some(floor_tex)) = (pick(false), pick(true)) else { return };
    let mut ops = Vec::new();
    for (i, w) in b.data.walls.iter().enumerate() {
        for (side, kind) in [(0u8, w.left), (1, w.right)] {
            if kind != s3bake::ROOM_OUTSIDE {
                ops.push(crate::building::PaintOp::Wall { wall: i as u32, side, texture: wall_tex });
            }
        }
    }
    for f in b.data.floors.iter().filter(|f| f.level == 1) {
        ops.push(crate::building::PaintOp::Floor { level: 1, x: f.x, z: f.z, texture: floor_tex });
    }
    info!("paint test: {} repaintings", ops.len());
    let mut ctx = crate::objects::AssetCtx { baked: &data.0, meshes: &mut meshes, images: &mut images, materials: &mut materials };
    crate::building::repaint(&mut commands, b, &mut assets, &mut ctx, &ops, &mut faces);
    commands.insert_resource(crate::building::LotPaint(ops));
}

/// POOL_MAP=1 logs the lot's floors and pools as a map, a row of tiles a line.
/// FENCE=<x0>,<z0>,<x1>,<z1>[,<style>]: a fence put up along the grid between those lot points
/// (the style an index into the game's fences); FENCE_CAM=1 then looks at it (FENCE_CAM=<n>: from n metres).
#[allow(clippy::too_many_arguments)]
fn auto_fence(
    mut commands: Commands,
    time: Res<Time>,
    mut done: Local<bool>,
    mut building: Option<ResMut<crate::building::ActiveBuilding>>,
    (data, mut assets, ui): (Res<crate::baked::Baked>, ResMut<crate::objects::ObjectAssets>, Option<Res<crate::icons::GameUi>>),
    (mut meshes, mut images, mut materials): (ResMut<Assets<Mesh>>, ResMut<Assets<Image>>, ResMut<Assets<StandardMaterial>>),
    mut faces: Query<(&crate::building::WallFace, &mut MeshMaterial3d<StandardMaterial>)>,
    (mut log, mut grid): (Option<ResMut<crate::building::LotPaint>>, Option<ResMut<crate::nav::NavGrid>>),
    mut cam: Query<&mut SimsCamera>,
    catalog: Res<crate::loading::Catalog>,
) {
    // POOL=<x0>,<z0>,<x1>,<z1>: a pool dug over those lot tiles instead (POOL_LADDER=1: with a
    // ladder at its first edge).
    // (FOUNTAIN=<x0>,<z0>,<x1>,<z1>: a fountain built there with the Fountain tool.)
    let pool = std::env::var("POOL").ok();
    let fountain = std::env::var("FOUNTAIN").ok();
    let Some(v) = std::env::var("FENCE").ok().or(pool.clone()).or(fountain.clone()) else { return };
    if *done || time.elapsed_secs() < 4.0 {
        return;
    }
    let (Some(b), Some(ui)) = (building.as_deref_mut(), ui) else { return };
    *done = true;
    let n: Vec<i32> = v.split(',').filter_map(|s| s.trim().parse().ok()).collect();
    if n.len() < 4 {
        return;
    }
    let (ops, cost) = if fountain.is_some() {
        crate::build::plan_fountain(b, false, b.view_level, IVec2::new(n[0], n[1]), IVec2::new(n[2], n[3]))
    } else if pool.is_some() {
        crate::build::plan_pool(b, false, b.view_level, IVec2::new(n[0], n[1]), IVec2::new(n[2], n[3]))
    } else {
        // (FENCE_NAME=<part>: the style by its name, a half wall's say, rather than its place.)
        let named = std::env::var("FENCE_NAME").ok().and_then(|want| ui.data.fences.iter().find(|f| f.name.to_lowercase().contains(&want.to_lowercase())));
        let Some(style) = named.or_else(|| ui.data.fences.get(n.get(4).copied().unwrap_or(0) as usize)) else { return };
        info!("fence test: {} ({}half wall)", style.name, if style.half_wall { "" } else { "not a " });
        crate::build::plan_fence(b, style, false, b.view_level, IVec2::new(n[0], n[1]), IVec2::new(n[2], n[3]))
    };
    let (mut lo, mut hi) = (IVec2::MAX, IVec2::MIN);
    for f in &b.data.floors {
        lo = lo.min(IVec2::new(f.x as i32, f.z as i32));
        hi = hi.max(IVec2::new(f.x as i32, f.z as i32));
    }
    info!("build test: {} ops, §{cost}; lot {}x{}, floors {lo}..{hi}", ops.len(), b.data.width, b.data.depth);
    if std::env::var("POOL_MAP").is_ok() {

        for z in 0..b.data.depth as u16 {
            let row: String = (0..b.data.width as u16)
                .map(|x| match (b.data.pool.iter().any(|f| f.x == x && f.z == z), b.data.floors.iter().filter(|f| f.x == x && f.z == z).map(|f| f.level).max()) {
                    (true, _) => '~',
                    (_, Some(l)) => char::from_digit(l as u32, 10).unwrap_or('#'),
                    _ => '.',
                })
                .collect();
            info!("map {z:2} {row}");
        }
    }
    let mut ctx = crate::objects::AssetCtx { baked: &data.0, meshes: &mut meshes, images: &mut images, materials: &mut materials };
    crate::building::repaint(&mut commands, b, &mut assets, &mut ctx, &ops, &mut faces);
    match log.as_mut() {
        Some(l) => l.0.extend(ops),
        None => commands.insert_resource(crate::building::LotPaint(ops)),
    }
    if let Some(g) = grid.as_mut() {
        g.dirty = true;
    }
    if pool.is_some()
        && std::env::var("POOL_LADDER").is_ok()
        && let Some(e) = catalog.entries.iter().filter(|e| e.price > 0 && e.kind == crate::interact::ObjectKind::PoolLadder).min_by_key(|e| e.price)
        // At the pool's near edge, facing into the water.
        && let Some((at, face)) = crate::build::snap_to_pool(b, b.world(n[0] as f32 + 0.5, n[1] as f32, b.levels[0]))
    {
        if let Some(o) = crate::home::spawn_game_object_rot(&mut commands, &mut assets, &mut ctx, &catalog, e.key, at, face) {
            commands.entity(o.entity).insert(crate::save::Bought);
        }
        info!("build test: {} at the pool, {at}", e.name);
    }
    // FENCE_GATE=<x>,<z>[,<name part>[,wide]]: a gate (the cheapest, or the one so named; `wide`:
    // the dearest of that name, its double) set into the fence at that lot point, through the
    // same snapping as the pointer.
    if let Ok(g) = std::env::var("FENCE_GATE") {
        let parts: Vec<&str> = g.split(',').collect();
        let (x, z) = (parts.first().and_then(|s| s.trim().parse::<f32>().ok()).unwrap_or(0.0), parts.get(1).and_then(|s| s.trim().parse::<f32>().ok()).unwrap_or(0.0));
        let want = parts.get(2).map(|s| s.to_ascii_lowercase());
        let wide = parts.get(3).is_some_and(|s| s.trim() == "wide");
        let gate = catalog.entries.iter().filter(|e| e.price > 0 && e.gate && want.as_ref().is_none_or(|w| e.name.to_ascii_lowercase().contains(w.as_str()))).min_by_key(|e| if wide { -e.price } else { e.price });
        let mut ctx = crate::objects::AssetCtx { baked: &data.0, meshes: &mut meshes, images: &mut images, materials: &mut materials };
        if let Some(e) = gate {
            let bounds = crate::objects::parts_bounds(&assets.object(&mut ctx, e.key));
            let tiles = bounds.map_or(1, |(mn, mx)| ((mx.x - mn.x).round() as u32).max(1));
            let centre = bounds.map_or(0.0, |(mn, mx)| ((mn.x + mx.x) * 0.5 * 2.0).round() * 0.5);
            let ray = Ray3d::new(b.world(x, z, b.levels[0] + 20.0), Dir3::NEG_Y);
            match crate::build::snap_to_fence(b, ray, tiles, centre) {
                Some((at, rot, ops)) => {
                    crate::building::repaint(&mut commands, b, &mut assets, &mut ctx, &ops, &mut faces);
                    if let Some(l) = log.as_mut() {
                        l.0.extend(ops.iter().cloned());
                    }
                    if let Some(o) = crate::home::spawn_game_object_design(&mut commands, &mut assets, &mut ctx, &catalog, e.key, at, rot, None) {
                        commands.entity(o.entity).insert((crate::save::Bought, crate::nav::Floor(1), crate::building::BuildingPiece { level: 1 }));
                    }
                    info!("gate test: {} ({tiles} wide) set in, {} fence runs out, at {at}", e.name, ops.len());
                }
                None => {
                    let near: Vec<String> = b.data.fences.iter().filter(|f| f.a != f.b && (Vec2::from(f.a) - Vec2::new(x, z)).length() < 3.0).map(|f| format!("{:?}-{:?}@{}", f.a, f.b, f.level)).collect();
                    info!("gate test: {} ({tiles} wide) has no fence at {x},{z}: runs near {near:?}", e.name)
                }
            }
        }
        if let Some(g) = grid.as_mut() {
            g.dirty = true;
        }
    }
    if let Ok(d) = std::env::var("FENCE_CAM")
        && let Ok(mut c) = cam.single_mut()
    {
        let mid = b.world((n[0] + n[2]) as f32 * 0.5, (n[1] + n[3]) as f32 * 0.5, 0.0);
        c.focus = Vec3::new(mid.x, c.focus.y, mid.z);
        c.distance = d.parse().unwrap_or(14.0);
    }
}

/// FENCE_GATE (tests), a few seconds after the gate's in: the way from a metre and a half before
/// the gate to as far beyond it, through it (as long as the straight line) or round the fence.
fn auto_gate_route(
    time: Res<Time>,
    mut done: Local<bool>,
    building: Option<Res<crate::building::ActiveBuilding>>,
    grid: Option<Res<crate::nav::NavGrid>>,
    upper: Option<Res<crate::nav::UpperFloors>>,
    exit: Option<Res<crate::interact::LotExit>>,
    mut cams: Query<&mut SimsCamera>,
    (obstacles, names): (Query<(Entity, &GlobalTransform, &crate::nav::Obstacle, Option<&crate::nav::Floor>, Has<crate::nav::Barrier>)>, Query<&crate::interact::GameObject>),
) {
    // NAV_MAP=<x>,<z>,<floor>,<radius> (lot-local): the walls and openings round that point, and
    // the floor's walk grid there ('#' blocked, '+' a cell with a barrier through it).
    if let Ok(v) = std::env::var("NAV_MAP") {
        if *done || time.elapsed_secs() < 9.0 {
            return;
        }
        let (Some(b), Some(grid)) = (building.as_deref(), grid.as_deref()) else { return };
        *done = true;
        let n: Vec<f32> = v.split(',').filter_map(|s| s.trim().parse().ok()).collect();
        if n.len() < 4 {
            return;
        }
        let (p, level, r) = (Vec2::new(n[0], n[1]), n[2] as u8, n[3]);
        // (NAV_MAP_CAM=<distance>: the camera on the point.)
        if let Some(d) = std::env::var("NAV_MAP_CAM").ok().and_then(|v| v.parse::<f32>().ok())
            && let Ok(mut c) = cams.single_mut()
        {
            let at = b.world(p.x, p.y, b.levels.get(level as usize).copied().unwrap_or(0.0));
            c.focus = at;
            c.distance = d;
        }
        for line in b.openings_report(p, level, r) {
            info!("nav map: {line}");
        }
        for f in b.data.floors.iter().filter(|f| (Vec2::new(f.x as f32 + 0.5, f.z as f32 + 0.5) - p).length() < r.min(1.5)) {
            info!("nav map: floor level {} at ({}, {}) mask {:#x} kind {} y {:?} cover {:?} ground {:?}", f.level, f.x, f.z, f.mask, f.kind, f.y, f.cover, b.data.ground_at(f.x as f32 + 0.5, f.z as f32 + 0.5));
        }
        for (e, gt, ob, floor, barrier) in &obstacles {
            let l = b.local(gt.translation());
            if floor.map_or(1, |f| f.0) == level && l.distance(p) < r + ob.half.length() {
                info!("nav map: obstacle {e:?} {} at {l} half {} offset {} barrier {barrier}", names.get(e).map_or("-".to_string(), |o| o.name.clone()), ob.half, ob.center_offset);
            }
        }
        // (Floor 0 a basement's own grid, where there's one.)
        let own = upper.as_deref().and_then(|u| u.grids.get(&level)).filter(|_| level != 1);
        let g = if level <= 1 && own.is_none() { Some(grid) } else { own };
        // (On the ground floor, 'o': a cell reached from the way off the lot.)
        let reach = (level <= 1 && own.is_none()).then(|| exit.as_deref().map(|e| grid.reachable_from(e.0))).flatten();
        if let Some(g) = g {
            // (Rows along the lot's z, a character a quarter metre; NAV_MAP_STEP=<metres> for
            // coarser.)
            let step = std::env::var("NAV_MAP_STEP").ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.25);
            let n = (r * 2.0 / step) as i32;
            for zi in 0..=n {
                let z = p.y - r + zi as f32 * step;
                let row: String = (0..=n)
                    .map(|xi| {
                        let x = p.x - r + xi as f32 * step;
                        let w = b.world(x, z, 0.0).xz();
                        match g.cell_of(w) {
                            Some((cx, cz)) if g.is_blocked(cx, cz) => '#',
                            Some(_) if g.crosses(w, w + Vec2::new(0.01, 0.0)) || g.crosses(w, w + Vec2::new(0.0, 0.01)) => '+',
                            Some((cx, cz)) if reach.as_ref().is_some_and(|r| r[cz * g.w + cx]) => 'o',
                            Some(_) => '.',
                            None => ' ',
                        }
                    })
                    .collect();
                info!("nav map {z:6.2} {row}");
            }
        }
        return;
    }
    // NAV_CHECK=<x0>,<z0>,<x1>,<z1> (lot-local): the way between those two points, and how much
    // longer it is than the straight line (a wall or fence between them should make it so).
    // NAV_CHECK=<x0>,<z0>,<floor>,<x1>,<z1>,<floor>: between floors, by the stairs (each stair
    // link's ends checked on their floors' grids).
    if let Ok(v) = std::env::var("NAV_CHECK")
        && v.split(',').count() == 6
    {
        if *done || time.elapsed_secs() < 9.0 {
            return;
        }
        let (Some(b), Some(grid), Some(upper)) = (building.as_deref(), grid.as_deref(), upper.as_deref()) else { return };
        *done = true;
        let n: Vec<f32> = v.split(',').filter_map(|s| s.trim().parse().ok()).collect();
        // (NAV_CHECK_WORLD=1: the points in the world's coordinates, as the logs give them.)
        let (from, to) = if std::env::var("NAV_CHECK_WORLD").is_ok() {
            (Vec2::new(n[0], n[1]), Vec2::new(n[3], n[4]))
        } else {
            (b.world(n[0], n[1], 0.0).xz(), b.world(n[3], n[4], 0.0).xz())
        };
        let (l0, l1) = (n[2] as u8, n[5] as u8);
        let grid_of = |l: u8| if l <= 1 { Some(grid) } else { upper.grids.get(&l) };
        for s in &upper.stairs {
            let (bl, tl) = (grid_of(s.level), grid_of(s.upper));
            let free = |g: Option<&crate::nav::NavGrid>, p: Vec2| g.and_then(|g| g.cell_of(p).map(|(x, z)| !g.is_blocked(x, z)));
            info!(
                "nav check: stairs {}->{} bottom {:?} free {:?}, top {:?} free {:?}; from start {:?}, to goal {:?}",
                s.level,
                s.upper,
                b.local(Vec3::new(s.bottom.x, 0.0, s.bottom.y)),
                free(bl, s.bottom),
                b.local(Vec3::new(s.top.x, 0.0, s.top.y)),
                free(tl, s.top),
                bl.filter(|_| s.level == l0).and_then(|g| g.find_path(from, s.bottom)).map(|p| p.len()),
                tl.filter(|_| s.upper == l1).and_then(|g| g.find_path(s.top, to)).map(|p| p.len()),
            );
        }
        match crate::nav::plan_route(grid, Some(upper), from, l0, to, l1) {
            Some(w) => info!("nav check: {} waypoints from floor {l0} to {l1}", w.len()),
            None => info!("nav check: no way from floor {l0} to {l1}"),
        }
        return;
    }
    if let Ok(v) = std::env::var("NAV_CHECK") {
        if *done || time.elapsed_secs() < 9.0 {
            return;
        }
        let (Some(b), Some(grid)) = (building.as_deref(), grid.as_deref()) else { return };
        *done = true;
        let n: Vec<f32> = v.split(',').filter_map(|s| s.trim().parse().ok()).collect();
        if n.len() < 4 {
            return;
        }
        let (from, to) = (b.world(n[0], n[1], 0.0).xz(), b.world(n[2], n[3], 0.0).xz());
        match grid.find_path(from, to) {
            Some(path) => {
                let len: f32 = std::iter::once(from).chain(path.iter().copied()).collect::<Vec<_>>().windows(2).map(|w| w[0].distance(w[1])).sum();
                info!("nav check: {len:.1} m for {:.1} m straight", from.distance(to));
            }
            None => info!("nav check: no way"),
        }
        return;
    }
    let Ok(g) = std::env::var("FENCE_GATE") else { return };
    if *done || time.elapsed_secs() < 9.0 {
        return;
    }
    let (Some(b), Some(grid)) = (building, grid) else { return };
    *done = true;
    let n: Vec<f32> = g.split(',').take(2).filter_map(|s| s.trim().parse().ok()).collect();
    let Ok(f) = std::env::var("FENCE") else { return };
    let line: Vec<f32> = f.split(',').take(4).filter_map(|s| s.trim().parse().ok()).collect();
    if n.len() < 2 || line.len() < 4 {
        return;
    }
    // (Across the fence's line at the gate.)
    let along = Vec2::new(line[2] - line[0], line[3] - line[1]).normalize_or_zero();
    let on = Vec2::new(line[0], line[1]) + along * (Vec2::new(n[0], n[1]) - Vec2::new(line[0], line[1])).dot(along);
    let across = along.perp();
    let (from, to) = (b.world(on.x - across.x * 1.5, on.y - across.y * 1.5, 0.0).xz(), b.world(on.x + across.x * 1.5, on.y + across.y * 1.5, 0.0).xz());
    match grid.find_path(from, to) {
        Some(path) => {
            let len: f32 = std::iter::once(from).chain(path.iter().copied()).collect::<Vec<_>>().windows(2).map(|w| w[0].distance(w[1])).sum();
            info!("gate route: {len:.1} m from one side of the gate to the other ({} through it; {} barriers, crossing {})", if len < 4.5 { "straight" } else { "not" }, grid.barrier_count(), grid.crosses(from, to));
        }
        None => info!("gate route: no way from one side of the gate to the other"),
    }
}

/// CLICK_USE=<kind>,<kind>... (tests, object kinds as `ObjectKind` names): one after another, the
/// camera turned on the nearest such object shown, a click on it through the real input path,
/// the pie's first option (not a submenu) pressed as a player would, and what the selected Sim
/// then has queued logged. `<kind>:<option>><option>` picks the options instead, by how their
/// labels start (`Fridge:Have Quick Meal>Cereal`). `Sim` is the nearest other Sim (its socials),
/// `Sim=<first or last name>` that one, `Fire` the nearest fire, `Water` a pool's;
/// CLICK_SHOTS=<folder> takes a picture of each menu as it opens; CLICK_USE_DISTANCE=<metres>
/// brings the camera that near; CLICK_USE_AFTER=<seconds> waits that long first (ten by default:
/// longer for a lot being visited), an entry `wait:<seconds>` that long between two, and
/// `select:<first name>` the Sim to click with from then on.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn auto_click_use(
    mut commands: Commands,
    sims: Query<(Entity, &crate::sim::Sim, &GlobalTransform), Without<crate::sim::Selected>>,
    mut shots: Local<u32>,
    time: Res<Time>,
    mut state: Local<(usize, u8, f32)>,
    mut depth: Local<usize>,
    mut windows: Query<&mut Window, With<bevy::window::PrimaryWindow>>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    mut cams: Query<(&Camera, &GlobalTransform, &mut crate::camera::SimsCamera)>,
    (objects, fires, world): (Query<(Entity, &crate::interact::GameObject, &GlobalTransform, &InheritedVisibility)>, Query<(Entity, &GlobalTransform), With<crate::fire::Fire>>, Res<crate::loading::CurrentWorld>),
    pie: Res<crate::hud::PieMenu>,
    options: Query<(&crate::hud::PieOption, &bevy::ui::UiGlobalTransform)>,
    queues: Query<&crate::interact::ActionQueue, With<crate::sim::Selected>>,
    pickable: Query<(Entity, &GlobalTransform, &InheritedVisibility, Option<&crate::interact::GameObject>, Has<crate::pets::Pet>), Or<(With<crate::interact::GameObject>, With<crate::sim::Sim>, With<crate::pets::Pet>)>>,
    back: Query<&bevy::ui::UiGlobalTransform, With<crate::piemenu::PieBack>>,
    selected: Query<Entity, With<crate::sim::Selected>>,
) {
    let Ok(list) = std::env::var("CLICK_USE") else { return };
    // (Each `Kind` or `Kind:Option>Submenu option`, by the start of their labels.)
    let entries: Vec<(&str, Vec<&str>)> = list.split(',').map(|e| e.split_once(':').map_or((e, Vec::new()), |(k, p)| (k, p.split('>').collect()))).collect();
    let kinds: Vec<&str> = entries.iter().map(|e| e.0).collect();
    let t = time.elapsed_secs();
    let (idx, stage, at) = *state;
    // (A click lasts a frame.)
    mouse.release(MouseButton::Left);
    let after = std::env::var("CLICK_USE_AFTER").ok().and_then(|s| s.parse().ok()).unwrap_or(10.0);
    if idx >= kinds.len() || t < after || t < at {
        return;
    }
    if let Some(secs) = kinds[idx].strip_prefix("wait") {
        let secs: f32 = entries[idx].1.first().and_then(|s| s.parse().ok()).or_else(|| secs.trim_start_matches(':').parse().ok()).unwrap_or(10.0);
        info!("click use: waiting {secs} s");
        *state = (idx + 1, 0, t + secs);
        return;
    }
    // (`cancel`: what the selected Sim's doing is cancelled, as the queue's X does.)
    if kinds[idx].eq_ignore_ascii_case("cancel") {
        info!("click use: cancelling");
        commands.queue(|w: &mut World| {
            let mut q = w.query_filtered::<&mut crate::interact::ActionQueue, With<crate::sim::Selected>>();
            for mut queue in q.iter_mut(w) {
                if let Some(a) = queue.0.front_mut() {
                    a.cancel = true;
                }
            }
        });
        *state = (idx + 1, 0, t + 0.5);
        return;
    }
    if kinds[idx].eq_ignore_ascii_case("select") {
        let name = entries[idx].1.first().copied().unwrap_or_default();
        if let Some((e, ..)) = sims.iter().find(|(_, s, _)| s.first.eq_ignore_ascii_case(name)) {
            info!("click use: selecting {name}");
            for s in &selected {
                commands.entity(s).remove::<crate::sim::Selected>();
            }
            commands.entity(e).insert(crate::sim::Selected);
        }
        *state = (idx + 1, 0, t + 0.5);
        return;
    }
    let Ok((camera, cam_tf, mut cam)) = cams.single_mut() else { return };
    let target = || {
        // (`Sim=<first name>`: that one.)
        let named = kinds[idx].split_once('=').filter(|(k, _)| k.eq_ignore_ascii_case("Sim")).map(|(_, n)| n);
        if kinds[idx].eq_ignore_ascii_case("Sim") || named.is_some() {
            return sims
                .iter()
                .filter(|(_, s, _)| (named.is_some() || !s.age.is_little()) && named.is_none_or(|n| s.first.eq_ignore_ascii_case(n) || s.last.eq_ignore_ascii_case(n)))
                .map(|(e, s, tf)| (e, s.first.clone(), tf.translation() + Vec3::Y))
                .min_by(|a, b| a.2.distance(cam.focus).total_cmp(&b.2.distance(cam.focus)));
        }
        // (`Water`: a pool's, a few metres out from its westernmost ladder, wherever the camera's
        // gone; `WaterFar`, its far end.)
        let far = kinds[idx].eq_ignore_ascii_case("WaterFar");
        if kinds[idx].eq_ignore_ascii_case("Water") || far {
            let (e, _, tf, _) = objects.iter().filter(|(_, o, _, _)| o.kind == crate::interact::ObjectKind::PoolLadder).min_by(|a, b| a.2.translation().x.total_cmp(&b.2.translation().x))?;
            let at = tf.translation();
            let tiles = crate::swim::tiles_near(&world.data, at);
            let by = |a: &&Vec2, b: &&Vec2| a.distance(at.xz()).total_cmp(&b.distance(at.xz()));
            let p = if far { tiles.iter().max_by(by)? } else { tiles.iter().filter(|t| t.distance(at.xz()) > 3.0).min_by(by)? };
            return Some((e, "Water".to_string(), Vec3::new(p.x, crate::swim::water_near(&world.data, at).unwrap_or(at.y), p.y)));
        }
        if kinds[idx].eq_ignore_ascii_case("Fire") {
            return fires.iter().map(|(e, tf)| (e, "Fire".to_string(), tf.translation() + Vec3::Y * 0.7)).min_by(|a, b| a.2.distance(cam.focus).total_cmp(&b.2.distance(cam.focus)));
        }
        objects
            .iter()
            .filter(|(_, o, _, vis)| vis.get() && format!("{:?}", o.kind).eq_ignore_ascii_case(kinds[idx]))
            .map(|(e, o, tf, _)| (e, o.name.clone(), tf.transform_point(Vec3::new(o.center.x, o.height.max(0.15) * 0.5, o.center.y))))
            .min_by(|a, b| a.2.distance(cam.focus).total_cmp(&b.2.distance(cam.focus)))
    };
    match stage {
        // The camera on it.
        0 => {
            let Some((_, name, mid)) = target() else {
                info!("click use: {}: none shown", kinds[idx]);
                *state = (idx + 1, 0, t);
                return;
            };
            info!("click use: {}: '{}'", kinds[idx], name.trim());
            *depth = 0;
            cam.focus = mid;
            // (CLICK_USE_DISTANCE=<metres>: nearer, for a closer look after.)
            cam.distance = std::env::var("CLICK_USE_DISTANCE").ok().and_then(|d| d.parse().ok()).unwrap_or(9.0);
            // (CLICK_USE_SETTLE=<seconds>: longer for the camera to get there, at a low frame rate.)
            *state = (idx, 1, t + std::env::var("CLICK_USE_SETTLE").ok().and_then(|d| d.parse().ok()).unwrap_or(1.5));
        }
        // A click on it.
        1 => {
            let Some((_, _, mid)) = target() else { return };
            let (Ok(screen), Ok(mut window)) = (camera.world_to_viewport(cam_tf, mid), windows.single_mut()) else {
                info!("click use: {}: off screen", kinds[idx]);
                *state = (idx + 1, 0, t);
                return;
            };
            // (CLICK_USE_TOP=1: the camera eased back until it's at the screen's top edge, for
            // a menu that won't fit there.)
            if std::env::var("CLICK_USE_TOP").is_ok() && screen.y > 24.0 {
                let ahead = cam_tf.forward().with_y(0.0).normalize_or_zero();
                cam.focus -= ahead * 0.2;
                return;
            }
            window.set_cursor_position(Some(screen));
            mouse.press(MouseButton::Left);
            // (What a box test finds there, for when no pie opens.)
            let picked = camera.viewport_to_world(cam_tf, screen).ok().and_then(|ray| crate::hud::pick_by_box(ray, &pickable));
            debug!("click use: picked {:?} at {screen} (camera at {:?}, focus {:?})", picked.map(|e| objects.get(e).map_or("a Sim or pet".to_string(), |o| o.1.name.clone())), cam_tf.translation(), cam.focus);
            *state = (idx, 2, t + 1.0);
        }
        // The pie's first option.
        2 => {
            if pie.root.is_none() || pie.options.is_empty() {
                info!("click use: {}: no pie opened", kinds[idx]);
                *state = (idx + 1, 0, t);
                return;
            }
            let labels: Vec<&str> = pie.options.iter().map(|(l, _)| l.as_str()).collect();
            if let Ok(dir) = std::env::var("CLICK_SHOTS") {
                *shots += 1;
                let path = std::path::Path::new(&dir).join(format!("menu{:02}.png", *shots));
                info!("shot {}", path.display());
                commands.spawn(bevy::render::view::screenshot::Screenshot::primary_window()).observe(bevy::render::view::screenshot::save_to_disk(path));
            }
            // (`<`: the submenu's middle, back to the menu before.)
            if entries[idx].1.get(*depth) == Some(&"<") {
                if let (Ok(at), Ok(mut window)) = (back.single(), windows.single_mut()) {
                    let scale = window.scale_factor();
                    info!("click use: {}: back from {labels:?}", kinds[idx]);
                    window.set_cursor_position(Some(at.translation / scale));
                    mouse.press(MouseButton::Left);
                } else {
                    info!("click use: {}: no way back from {labels:?}", kinds[idx]);
                }
                *depth += 1;
                *state = (idx, 2, t + 1.0);
                return;
            }
            // (The first that does something; failing that, the first submenu, then its first.)
            let submenu = |a: &crate::interact::ActionKind| matches!(a, crate::interact::ActionKind::GoHere(p, _) if p.x.is_nan());
            let k = match entries[idx].1.get(*depth) {
                Some(want) => {
                    let Some(k) = pie.options.iter().position(|(l, _)| l.starts_with(want)) else {
                        info!("click use: {}: no '{want}' in {labels:?}", kinds[idx]);
                        *state = (idx + 1, 0, t);
                        return;
                    };
                    k
                }
                None => pie.options.iter().position(|(_, a)| !submenu(a)).unwrap_or(0),
            };
            let opens = submenu(&pie.options[k].1);
            info!("click use: {}: pie {:?}, choosing '{}'", kinds[idx], labels, pie.options[k].0);
            // (A click on its bubble, as a player's.)
            if let (Some((_, at)), Ok(mut window)) = (options.iter().find(|(o, _)| o.0 == k), windows.single_mut()) {
                let scale = window.scale_factor();
                debug!("click use: option {k} of {} at {:?}", options.iter().count(), at.translation / scale);
                window.set_cursor_position(Some(at.translation / scale));
                mouse.press(MouseButton::Left);
            }
            *depth += 1;
            *state = if opens { (idx, 2, t + 1.0) } else { (idx, 3, t + 2.0) };
        }
        _ => {
            let last = queues.single().ok().and_then(|q| q.0.back().map(|a| a.label.clone()));
            info!("click use: {}: the Sim's queue now ends with {:?}", kinds[idx], last);
            *state = (idx + 1, 0, t);
        }
    }
}

/// LEFTOVERS=<recipe key>,... (tests): those servings put away in the fridge from the start.
/// SKILL=<skill>:<level> for the selected Sim, when what they do is clicked (CLICK_USE): that
/// skill to at least that level. SKILL_JOURNAL=<seconds> opens its journal then.
fn auto_skill(mut done: Local<bool>, time: Res<Time>, mut sel: Query<&mut crate::interact::Skills, With<crate::sim::Selected>>, mut journal: ResMut<crate::simpanel::OpenJournal>) {
    if let Some(t) = std::env::var("SKILL_JOURNAL").ok().and_then(|t| t.parse::<f32>().ok())
        && time.elapsed_secs() > t
        && journal.0.is_none()
        && let Some(s) = std::env::var("SKILL").ok().and_then(|v| v.split_once(':').map(|(s, _)| s.to_string()))
        && let Some(name) = crate::save::SKILLS.iter().find(|n| n.eq_ignore_ascii_case(&s))
    {
        journal.0 = Some(name);
    }
    if *done || time.elapsed_secs() < 5.0 || std::env::var("CLICK_USE").is_err() {
        return;
    }
    let Some((s, l)) = std::env::var("SKILL").ok().and_then(|v| v.split_once(':').map(|(s, l)| (s.to_string(), l.parse::<f32>().unwrap_or(0.0)))) else { return };
    let Some(name) = crate::save::SKILLS.iter().find(|n| n.eq_ignore_ascii_case(&s)) else { return };
    let Ok(mut skills) = sel.single_mut() else { return };
    *done = true;
    let v = skills.0.entry(name).or_insert(0.0);
    *v = v.max(l);
    info!("test: {s} at {l}");
}

/// (LEFTOVERS_AGO=<hours>: put away that long ago, to have gone off.)
fn auto_leftovers(mut done: Local<bool>, mut leftovers: ResMut<crate::meals::Leftovers>, clock: Res<crate::clock::GameClock>) {
    if *done {
        return;
    }
    *done = true;
    if let Ok(v) = std::env::var("LEFTOVERS") {
        let ago = std::env::var("LEFTOVERS_AGO").ok().and_then(|h| h.parse::<f64>().ok()).unwrap_or(0.0);
        for k in v.split(',').map(|k| k.trim().to_string()).filter(|k| !k.is_empty()) {
            leftovers.put(k, clock.minutes - ago * 60.0);
        }
    }
}

/// PICK_TEST=1 (tests), ten seconds in: whether a click through the middle of each object shown
/// that has something to do picks it (not another whose box is in front), from the camera as
/// it is; those that don't are logged with what was picked instead.
#[allow(clippy::type_complexity)]
fn auto_pick(
    time: Res<Time>,
    mut done: Local<bool>,
    cams: Query<(&Camera, &GlobalTransform), With<crate::camera::SimsCamera>>,
    pickable: Query<(Entity, &GlobalTransform, &InheritedVisibility, Option<&crate::interact::GameObject>, Has<crate::pets::Pet>), Or<(With<crate::interact::GameObject>, With<crate::sim::Sim>, With<crate::pets::Pet>)>>,
    names: Query<&crate::interact::GameObject>,
) {
    if std::env::var("PICK_TEST").is_err() || *done || time.elapsed_secs() < 10.0 {
        return;
    }
    let Ok((camera, cam_tf)) = cams.single() else { return };
    *done = true;
    let (mut ok, mut stolen, mut off) = (0, 0, 0);
    for (e, tf, vis, obj, _) in &pickable {
        let Some(o) = obj else { continue };
        if !vis.get() || crate::interact::interactions_for(o.kind).is_empty() {
            continue;
        }
        let mid = tf.transform_point(Vec3::new(o.center.x, o.height.max(0.15) * 0.5, o.center.y));
        let Ok(screen) = camera.world_to_viewport(cam_tf, mid) else {
            off += 1;
            continue;
        };
        let Ok(ray) = camera.viewport_to_world(cam_tf, screen) else { continue };
        match crate::hud::pick_by_box(ray, &pickable) {
            Some(p) if p == e => ok += 1,
            other => {
                stolen += 1;
                info!("pick test: {} at {mid} picked {:?} instead", o.name, other.and_then(|p| names.get(p).ok()).map(|n| n.name.clone()));
            }
        }
    }
    info!("pick test: {ok} picked, {stolen} picked something else, {off} off screen");
}

/// NAV_REACH=1 (tests), ten seconds in: whether each object on the lot can be walked to from
/// the lot's way off it (shut-in rooms, walls or furniture across a doorway), the ones that
/// can't logged with where they stand.
#[allow(clippy::type_complexity)]
fn auto_reach(
    time: Res<Time>,
    mut done: Local<bool>,
    building: Option<Res<crate::building::ActiveBuilding>>,
    (grid, upper, exit): (Option<Res<crate::nav::NavGrid>>, Option<Res<crate::nav::UpperFloors>>, Option<Res<crate::interact::LotExit>>),
    objects: Query<(&crate::interact::GameObject, &Transform, Option<&crate::nav::Floor>)>,
) {
    if std::env::var("NAV_REACH").is_err() || *done || time.elapsed_secs() < 10.0 {
        return;
    }
    let (Some(b), Some(grid), Some(exit)) = (building.as_deref(), grid.as_deref(), exit) else { return };
    if !grid.ready() || upper.as_deref().is_some_and(|u| !u.ready()) {
        return;
    }
    *done = true;
    let size = Vec2::new(b.data.width as f32, b.data.depth as f32);
    let (mut ok, mut bad) = (0, 0);
    for (o, tf, floor) in &objects {
        let l = b.local(tf.translation);
        // (Only what Sims use: not decorations, windows or lights, nor anything else there's
        // nothing to do with.)
        if l.cmplt(Vec2::ZERO).any()
            || l.cmpgt(size).any()
            || o.price <= 0
            || matches!(o.kind, crate::interact::ObjectKind::Other | crate::interact::ObjectKind::Light)
            || crate::interact::interactions_for(o.kind).is_empty()
            || o.name.contains("Floor Panel")
        {
            continue;
        }
        let level = floor.map_or(1, |f| f.0);
        let to = o.use_point(tf);
        // (As the game goes: some are reached from another side when the front can't be.)
        let others = o.other_approaches(tf);
        // (A pool's ladder or diving board filed a storey low: reached from the one above, as
        // the game's Sims do.)
        let pool_thing = matches!(o.kind, crate::interact::ObjectKind::PoolLadder | crate::interact::ObjectKind::DivingBoard);
        if std::iter::once(to).chain(others).any(|p| crate::nav::plan_route(grid, upper.as_deref(), exit.0, 1, p, level).is_some())
            || (pool_thing && crate::nav::plan_route(grid, upper.as_deref(), exit.0, 1, to, level + 1).is_some())
        {
            ok += 1;
        } else {
            bad += 1;
            info!("nav reach: can't reach {} on floor {level} at lot {l} (use point {}; box centre {} half {}, route {:?})", o.name, b.local(Vec3::new(to.x, 0.0, to.y)), o.center, o.half, o.route);
            // (On the ground floor: the barriers a way would cross without them.)
            if level <= 1
                && let Some(path) = grid.without_barriers().find_path(exit.0, to)
            {
                let mut crossed = Vec::new();
                for w in std::iter::once(exit.0).chain(path.iter().copied()).collect::<Vec<_>>().windows(2) {
                    for [c, d] in grid.barriers_crossed(w[0], w[1]) {
                        crossed.push(format!("{}-{}", b.local(Vec3::new(c.x, 0.0, c.y)), b.local(Vec3::new(d.x, 0.0, d.y))));
                    }
                }
                info!("nav reach:   without barriers it'd cross {crossed:?}");
            }
        }
    }
    info!("nav reach: {ok} objects reached, {bad} not");
    if bad > 0 {
        let reached = grid.reachable_from(exit.0);
        let n = reached.iter().filter(|r| **r).count();
        let blocked = grid.blocked.iter().filter(|b| **b).count();
        let at = |p: Vec2| grid.cell_of(p).map(|(x, z)| (grid.is_blocked(x, z), reached[z * grid.w + x]));
        info!(
            "nav reach: the way in at lot {} (free, reached: {:?}); {n} cells reached of {} ({blocked} blocked); the lot's middle {:?}",
            b.local(Vec3::new(exit.0.x, 0.0, exit.0.y)),
            at(exit.0),
            grid.w * grid.h,
            at(b.world(b.data.width as f32 * 0.5, b.data.depth as f32 * 0.5, 0.0).xz())
        );
    }
    for (p, fwd, door, level) in b.openings_in_no_wall() {
        info!("nav reach: {} on floor {level} at lot {p} facing {fwd} is in no wall", if door { "door" } else { "window" });
    }
    // The ground floor's doors walked to from the way in, on either side: one reached and not
    // the other is a door shut to walking (what's in the way said).
    if bad > 0 {
        for level in 1..=b.top_level {
            let Some(g) = (if level <= 1 { Some(grid) } else { upper.as_deref().and_then(|u| u.grids.get(&level)) }) else { continue };
            for (mid, fwd) in b.doorways(level) {
                let side = |s: f32| b.world(mid.x + fwd.x * 0.6 * s, mid.y + fwd.y * 0.6 * s, 0.0).xz();
                let (a, c) = (side(1.0), side(-1.0));
                let reached = |p: Vec2| crate::nav::plan_route(grid, upper.as_deref(), exit.0, 1, p, level).is_some_and(|w| w.last().is_some_and(|q| q.p.distance(p) < 0.6));
                let (ra, rc) = (reached(a), reached(c));
                if ra != rc {
                    let blocked = |p: Vec2| g.cell_of(p).is_some_and(|(x, z)| g.is_blocked(x, z));
                    let crossed: Vec<String> = g.barriers_crossed(a, c).iter().map(|[p, q]| format!("{}-{}", b.local(Vec3::new(p.x, 0.0, p.y)), b.local(Vec3::new(q.x, 0.0, q.y)))).collect();
                    info!("nav reach: door on floor {level} at lot {mid} reached on one side only (cells blocked: {} / {}), barriers across it {crossed:?}", blocked(a), blocked(c));
                    for (o, tf, floor) in &objects {
                        if floor.map_or(1, |f| f.0) == level && b.local(tf.translation).distance(mid) < 1.6 {
                            info!("nav reach:   by it: {} at {} (half {}, centre {})", o.name, b.local(tf.translation), o.half, o.center);
                        }
                    }
                }
            }
        }
    }
}

/// `--build`: a room built with the room tool, a door put in its front wall and a window in its
/// side (through the same snapping as the pointer), then build mode left open on the tools.
#[allow(clippy::too_many_arguments)]
fn auto_build(
    args: Res<AutoArgs>,
    mut stage: Local<u8>,
    time: Res<Time>,
    mut since: Local<Option<f32>>,
    mut commands: Commands,
    mut building: Option<ResMut<crate::building::ActiveBuilding>>,
    (data, catalog, mut assets): (Res<crate::baked::Baked>, Res<crate::loading::Catalog>, ResMut<crate::objects::ObjectAssets>),
    (mut meshes, mut images, mut materials): (ResMut<Assets<Mesh>>, ResMut<Assets<Image>>, ResMut<Assets<StandardMaterial>>),
    mut faces: Query<(&crate::building::WallFace, &mut MeshMaterial3d<StandardMaterial>)>,
    (mut log, mut grid, mut buy): (Option<ResMut<crate::building::LotPaint>>, Option<ResMut<crate::nav::NavGrid>>, ResMut<crate::buy::BuyMode>),
    (objects, mut removed, mut household, mut notes): (
        Query<(&crate::interact::GameObject, &Transform, Has<crate::save::Bought>)>,
        ResMut<crate::save::RemovedLotObjects>,
        Option<ResMut<crate::interact::Household>>,
        ResMut<crate::interact::Notifications>,
    ),
    mut sel: Query<(&mut crate::interact::ActionQueue, &Transform, &crate::nav::Floor, Option<&crate::nav::PathFollow>), With<crate::sim::Selected>>,
    (mut last_log, world, game_ui): (Local<f32>, Option<Res<crate::loading::CurrentWorld>>, Option<Res<crate::icons::GameUi>>),
) {
    if args.build.is_none() && args.knock.is_none() {
        return;
    }
    let [x, z, w, d] = args.build.unwrap_or([0, 0, 0, 0]);
    let t0 = *since.get_or_insert(time.elapsed_secs());
    let Some(b) = building.as_deref_mut() else { return };
    let mut ctx = crate::objects::AssetCtx { baked: &data.0, meshes: &mut meshes, images: &mut images, materials: &mut materials };
    let mut apply = |commands: &mut Commands, assets: &mut crate::objects::ObjectAssets, b: &mut crate::building::ActiveBuilding, ctx: &mut crate::objects::AssetCtx, ops: Vec<crate::building::PaintOp>| {
        crate::building::repaint(commands, b, assets, ctx, &ops, &mut faces);
        match log.as_mut() {
            Some(l) => l.0.extend(ops),
            None => commands.insert_resource(crate::building::LotPaint(ops)),
        }
    };
    match *stage {
        0 if time.elapsed_secs() - t0 > 3.0 && args.build.is_none() => {
            let long: Vec<String> = b
                .data
                .walls
                .iter()
                .filter(|w| Vec2::from(w.a).distance(Vec2::from(w.b)) > 1.05)
                .take(6)
                .map(|w| format!("({:.0},{:.0})-({:.0},{:.0})", w.a[0], w.a[1], w.b[0], w.b[1]))
                .collect();
            info!("build test: {} walls; long ones {}", b.data.walls.len(), long.join(" "));
            let [x0, z0, x1, z1] = args.knock.unwrap();
            let (ops, _) = crate::build::plan(b, crate::build::BuildTool::Sledgehammer, true, b.view_level, IVec2::new(x0, z0), IVec2::new(x1, z1));
            info!("build test: knock-down — {} ops: {:?}", ops.len(), ops);
            let c = b.world((x0 + x1) as f32 * 0.5, (z0 + z1) as f32 * 0.5, 0.0);
            info!("build test: knocked at {:.1},{:.1}", c.x, c.z);
            apply(&mut commands, &mut assets, b, &mut ctx, ops);
            *stage = 3;
        }
        0 if time.elapsed_secs() - t0 > 3.0 && std::env::var("BUILD_POOL").is_ok() => {
            // (BUILD_POOL=1: a pool dug there instead of the room, and POOL_CURVES=<x,z,w,h,corner,
            // concave 0|1>;... curved pieces laid after it.)
            let (ops, cost) = crate::build::plan_pool(b, false, 1, IVec2::new(x, z), IVec2::new(x + w - 1, z + d - 1));
            let c = b.world(x as f32 + w as f32 * 0.5, z as f32 + d as f32 * 0.5, 0.0);
            info!("build test: pool — {} tiles, §{cost}, at {:.1},{:.1}", ops.len(), c.x, c.z);
            apply(&mut commands, &mut assets, b, &mut ctx, ops);
            // (POOL_RECTS=<x,z,w,h>;...: more dug beside it.)
            for r in std::env::var("POOL_RECTS").unwrap_or_default().split(';').filter(|p| !p.is_empty()) {
                let n: Vec<i32> = r.split(',').filter_map(|v| v.trim().parse().ok()).collect();
                let [rx, rz, rw, rh] = n[..] else { continue };
                let (ops, _) = crate::build::plan_pool(b, false, 1, IVec2::new(rx, rz), IVec2::new(rx + rw - 1, rz + rh - 1));
                apply(&mut commands, &mut assets, b, &mut ctx, ops);
            }
            for piece in std::env::var("POOL_CURVES").unwrap_or_default().split(';').filter(|p| !p.is_empty()) {
                let n: Vec<u16> = piece.split(',').filter_map(|v| v.trim().parse().ok()).collect();
                let [cx, cz, cw, ch, corner, concave] = n[..] else { continue };
                let curve = crate::building::PoolCurve { x: cx, z: cz, w: cw as u8, h: ch as u8, corner: corner as u8, concave: concave != 0 };
                match crate::build::plan_pool_curve(b, 1, curve) {
                    Ok((ops, cost)) => {
                        info!("build test: curved pool piece {curve:?}, §{cost}");
                        apply(&mut commands, &mut assets, b, &mut ctx, ops);
                    }
                    Err(why) => warn!("build test: curved pool piece {curve:?}: {why}"),
                }
            }
            if let Some(g) = grid.as_mut() {
                g.dirty = true;
            }
            *stage = 2;
        }
        0 if time.elapsed_secs() - t0 > 3.0 => {
            // (BUILD_FOUNDATION=1: on a foundation laid first, as the game's houses go.)
            if std::env::var("BUILD_FOUNDATION").is_ok()
                && let Some(world) = world.as_ref()
            {
                let ground = |gx: f32, gz: f32| {
                    let p = b.world(gx, gz, 0.0);
                    world.data.heightmap.sample(p.x, p.z)
                };
                // (With BUILD_DIAGONAL, the Diagonal foundation's diamond under the diagonal room.)
                let (ops, cost, why) = if std::env::var("BUILD_DIAGONAL").is_ok() {
                    crate::build::plan_diagonal_foundation(b, false, 1, IVec2::new(x, z), IVec2::new(x + w, z + d), ground)
                } else {
                    crate::build::plan_foundation(b, false, 1, IVec2::new(x, z), IVec2::new(x + w - 1, z + d - 1), ground)
                };
                info!("build test: foundation — {} tiles, §{cost} {why:?}", ops.len());
                apply(&mut commands, &mut assets, b, &mut ctx, ops);
            }
            // (BUILD_BASEMENT=1: a basement dug under it first, with stairs up from it.)
            if std::env::var("BUILD_BASEMENT").is_ok() {
                // (With BUILD_DIAGONAL, the Diagonal basement's diamond under the diagonal room,
                // the stairs in its middle.)
                let diagonal = std::env::var("BUILD_DIAGONAL").is_ok();
                let (ops, cost) = if diagonal {
                    crate::build::plan_diagonal_basement(b, false, 1, IVec2::new(x, z), IVec2::new(x + w, z + d))
                } else {
                    crate::build::plan_basement(b, false, 1, IVec2::new(x, z), IVec2::new(x + w - 1, z + d - 1))
                };
                info!("build test: basement — {} tiles, §{cost}", ops.len());
                apply(&mut commands, &mut assets, b, &mut ctx, ops);
                let stairs_at = if diagonal { IVec2::new(x + w / 2 - 1, z + d / 2 - 1) } else { IVec2::new(x + 1, z + d - 2) };
                match crate::build::plan_stairs(b, 0, stairs_at, 0, false) {
                    Ok(ops) => apply(&mut commands, &mut assets, b, &mut ctx, ops),
                    Err(why) => warn!("build test: basement stairs: {why}"),
                }
            }
            // (BUILD_DIAGONAL=1: the Diagonal Room tool's diamond, dragged the same way.)
            let tool = if std::env::var("BUILD_DIAGONAL").is_ok() { crate::build::BuildTool::DiagonalRoom } else { crate::build::BuildTool::Room };
            let (ops, cost) = crate::build::plan(b, tool, false, b.view_level, IVec2::new(x, z), IVec2::new(x + w, z + d));
            let c = b.world(x as f32 + w as f32 * 0.5, z as f32 + d as f32 * 0.5, 0.0);
            info!("build test: room {}x{} at {:.1},{:.1} — {} ops, §{cost}", w, d, c.x, c.z, ops.len());
            apply(&mut commands, &mut assets, b, &mut ctx, ops);
            // (ROOF_STYLE=hip|gable|shed|mansard: the roofs in that shape.)
            if let Ok(s) = std::env::var("ROOF_STYLE")
                && let Some(style) = crate::building::RoofStyle::ALL.into_iter().find(|r| r.label().to_ascii_lowercase().starts_with(&s.to_ascii_lowercase()))
            {
                info!("build test: {}", style.label());
                apply(&mut commands, &mut assets, b, &mut ctx, vec![crate::building::PaintOp::RoofStyle { style }]);
            }
            // (ROOF_PITCH=<rise per run>: the roofs that steep.)
            if let Some(pitch) = std::env::var("ROOF_PITCH").ok().and_then(|v| v.parse::<f32>().ok()) {
                info!("build test: roof pitch {pitch}");
                apply(&mut commands, &mut assets, b, &mut ctx, vec![crate::building::PaintOp::RoofPitch { pitch }]);
            }
            *stage = 1;
        }
        1 if time.elapsed_secs() - t0 > 4.0 => {
            // A door in the middle of the front wall (z = start), a window in the left wall.
            let y = b.levels[b.view_level as usize];
            let down = |lx: f32, lz: f32, b: &crate::building::ActiveBuilding| Ray3d::new(b.world(lx, lz, y + 40.0), Dir3::NEG_Y);
            let cheapest = |doors: bool| catalog.openings(doors).into_iter().find(|e| e.name.len() > 2).map(|e| e.key);
            for (doors, lx, lz) in [(true, x as f32 + w as f32 * 0.5, z as f32 - 0.3), (false, x as f32 - 0.3, z as f32 + d as f32 * 0.5)] {
                let Some(key) = cheapest(doors) else { continue };
                let tiles = crate::objects::parts_bounds(&assets.object(&mut ctx, key)).map_or(1, |(mn, mx)| ((mx.x - mn.x).round() as u32).max(1));
                let Some((pos, rot, ops)) = crate::build::snap_to_wall(b, down(lx, lz, b), tiles) else {
                    warn!("build test: no wall for the {}", if doors { "door" } else { "window" });
                    continue;
                };
                if !ops.is_empty() {
                    apply(&mut commands, &mut assets, b, &mut ctx, ops);
                }
                if let Some(o) = crate::home::spawn_game_object_rot(&mut commands, &mut assets, &mut ctx, &catalog, key, pos, rot) {
                    commands.entity(o.entity).insert(crate::save::Bought);
                }
            }
            // A painting on the back wall and a sconce on the left one, inside.
            for (name, lx, lz) in [("PaintingMission", x as f32 + w as f32 * 0.5, (z + d) as f32 - 0.3), ("LightingWallSconceCountry", x as f32 + 0.3, z as f32 + d as f32 * 0.5 + 1.0)] {
                let Some(key) = data.0.catalog.iter().find(|c| c.instance_name == name).map(|c| c.objd) else { continue };
                let Some((pos, rot, _)) = crate::build::snap_to_wall(b, down(lx, lz, b), 1) else {
                    warn!("build test: no wall for the {name}");
                    continue;
                };
                info!("build test: {name} hung at {:.2},{:.2},{:.2}", pos.x, pos.y, pos.z);
                if let Some(o) = crate::home::spawn_game_object_rot(&mut commands, &mut assets, &mut ctx, &catalog, key, pos, rot) {
                    commands.entity(o.entity).insert(crate::save::Bought);
                }
            }
            if let Some(g) = grid.as_mut() {
                g.dirty = true;
            }
            buy.show(crate::buy::BUILD_TAB);
            buy.tool = Some(crate::build::BuildTool::Wall);
            *stage = 2;
        }
        3 if time.elapsed_secs() - t0 > 6.0 => {
            *stage = 4;
            // (Down into the basement.)
            if std::env::var("BUILD_BASEMENT").is_ok() {
                let to = if std::env::var("BUILD_DIAGONAL").is_ok() { b.world(x as f32 + w as f32 * 0.5 + 1.5, z as f32 + d as f32 * 0.5, 0.0).xz() } else { b.world(x as f32 + w as f32 - 1.5, z as f32 + 1.5, 0.0).xz() };
                if let Ok((mut q, ..)) = sel.single_mut() {
                    q.0.clear();
                    q.0.push_back(crate::interact::Action::new("Go Here", crate::interact::ActionKind::GoHere(to, 0), false));
                }
            }
            // (On a foundation: in through the door and up onto it.)
            if std::env::var("BUILD_FOUNDATION").is_ok() {
                let to = b.world(x as f32 + w as f32 * 0.5, z as f32 + d as f32 - 1.5, 0.0).xz();
                if let Ok((mut q, ..)) = sel.single_mut() {
                    q.0.clear();
                    q.0.push_back(crate::interact::Action::new("Go Here", crate::interact::ActionKind::GoHere(to, 1), false));
                }
            }
            if !args.storey {
                return;
            }
            let level = b.view_level;
            match crate::build::plan_stairs(b, level, IVec2::new(x + 1, z + 1), 0, false) {
                Ok(mut ops) => {
                    // (STAIR_STYLE=<n>: in the catalogue's nth staircase.)
                    if let Some(n) = std::env::var("STAIR_STYLE").ok().and_then(|v| v.parse().ok()) {
                        buy.stair_style = Some(n);
                        if let Some((look, _)) = crate::build::stair_look(&buy, game_ui.as_deref()) {
                            info!("build test: stairs in style {n}");
                            ops.push(crate::building::PaintOp::StairLook { x: (x + 1) as u16, z: (z + 1) as u16, level, look });
                        }
                    }
                    info!("build test: stairs — {} ops", ops.len());
                    apply(&mut commands, &mut assets, b, &mut ctx, ops);
                }
                Err(why) => warn!("build test: stairs: {why}"),
            }
            let (ops, cost) = crate::build::plan(b, crate::build::BuildTool::Floor, false, level + 1, IVec2::new(x, z), IVec2::new(x + w - 1, z + d - 1));
            info!("build test: upstairs floor — {} tiles, §{cost}", ops.len());
            apply(&mut commands, &mut assets, b, &mut ctx, ops);
            let (ops, cost) = crate::build::plan(b, crate::build::BuildTool::Room, false, level + 1, IVec2::new(x, z), IVec2::new(x + w, z + d));
            info!("build test: upstairs room — {} ops, §{cost}", ops.len());
            apply(&mut commands, &mut assets, b, &mut ctx, ops);
            if let Some(g) = grid.as_mut() {
                g.dirty = true;
            }
            let to = b.world(x as f32 + w as f32 - 1.5, z as f32 + d as f32 - 1.5, 0.0).xz();
            if let Ok((mut q, ..)) = sel.single_mut() {
                q.0.clear();
                q.0.push_back(crate::interact::Action::new("Go Here", crate::interact::ActionKind::GoHere(to, level + 1), false));
            }
        }
        2 if time.elapsed_secs() - t0 > 5.0 => {
            *stage = 3;
            let Some([x0, z0, x1, z1]) = args.knock else { return };
            let (s, e) = (IVec2::new(x0, z0), IVec2::new(x1, z1));
            let (ops, _) = crate::build::plan(b, crate::build::BuildTool::Sledgehammer, true, b.view_level, s, e);
            info!("build test: knock-down — {} ops", ops.len());
            let level = b.view_level;
            crate::build::sell_openings(&mut commands, b, level, &crate::build::edges(crate::build::BuildTool::Sledgehammer, s, e), &objects, &mut removed, household.as_deref_mut(), &mut notes);
            apply(&mut commands, &mut assets, b, &mut ctx, ops);
            if let Some(g) = grid.as_mut() {
                g.dirty = true;
            }
        }
        4 if args.storey && time.elapsed_secs() - *last_log > 4.0 => {
            *last_log = time.elapsed_secs();
            if let Ok((q, tf, floor, path)) = sel.single() {
                info!(
                    "build test: selected at {:.1},{:.1},{:.1} floor {} — {:?}, path {:?}",
                    tf.translation.x,
                    tf.translation.y,
                    tf.translation.z,
                    floor.0,
                    q.0.front().map(|a| (&a.label, a.phase)),
                    path.map(|p| p.waypoints.len())
                );
            }
        }
        _ => {}
    }
}

/// `--place <kind>`: the cheapest catalog object of that kind (`Telescope`, `HotTub`…), set down
/// 2 m in front of the selected Sim (PLACE_ON_COUNTER=1: on the counter nearest them).
#[allow(clippy::too_many_arguments)]
fn auto_place(
    args: Res<AutoArgs>,
    mut done: Local<bool>,
    sel: Query<&Transform, With<crate::sim::Selected>>,
    (catalog, data): (Res<crate::loading::Catalog>, Res<crate::baked::Baked>),
    mut assets: ResMut<crate::objects::ObjectAssets>,
    (mut meshes, mut images, mut materials): (ResMut<Assets<Mesh>>, ResMut<Assets<Image>>, ResMut<Assets<StandardMaterial>>),
    mut commands: Commands,
    building: Option<Res<crate::building::ActiveBuilding>>,
    surfaces: Query<(&crate::interact::GameObject, &Transform), Without<crate::sim::Selected>>,
) {
    let Some(want) = &args.place else { return };
    if *done {
        return;
    }
    let Ok(tf) = sel.single() else { return };
    *done = true;
    // (Several, comma-separated: side by side.)
    for (i, want) in want.to_ascii_lowercase().split(',').enumerate() {
        // (PLACE_NAME=<part of its name>: that one of them.)
        let named = |e: &&crate::loading::CatalogEntry| std::env::var("PLACE_NAME").map_or(true, |n| e.name.to_ascii_lowercase().contains(&n.to_ascii_lowercase()));
        let Some(e) = catalog.entries.iter().filter(|e| e.price > 0 && format!("{:?}", e.kind).to_ascii_lowercase() == want).filter(named).min_by_key(|e| e.price) else {
            let like: Vec<String> = catalog.entries.iter().filter(|e| e.name.to_ascii_lowercase().contains(want)).take(6).map(|e| format!("{} {:?} {}", e.name, e.kind, e.price)).collect();
            warn!("--place {want}: nothing in the catalog (named so: {like:?})");
            continue;
        };
        // (PLACE_AHEAD=<metres>: further off than the 2 m before them, clear of the hedges.)
        let ahead: f32 = std::env::var("PLACE_AHEAD").ok().and_then(|s| s.parse().ok()).unwrap_or(2.0);
        let mut pos = tf.translation + tf.rotation * Vec3::new(i as f32 * 2.0, 0.0, ahead);
        let mut rot = Quat::IDENTITY;
        if std::env::var("PLACE_ON_COUNTER").is_ok() {
            let mut tables: Vec<(String, f32, f32, f32)> = surfaces
                .iter()
                .filter(|(o, _)| o.kind == crate::interact::ObjectKind::Table)
                .map(|(o, t)| (o.name.clone(), o.height, t.translation.y, t.translation.distance(tf.translation)))
                .collect();
            tables.sort_by(|a, b| a.3.total_cmp(&b.3));
            info!("counters near: {:?}", &tables[..tables.len().min(6)]);
        }
        if std::env::var("PLACE_ON_COUNTER").is_ok()
            && let Some((o, ctf)) = surfaces
                .iter()
                .filter(|(o, t)| o.kind == crate::interact::ObjectKind::Table && (0.9..1.2).contains(&o.height) && (t.translation.y - tf.translation.y).abs() < 3.0)
                .min_by(|a, b| a.1.translation.distance(tf.translation).total_cmp(&b.1.translation.distance(tf.translation)))
        {
            pos = o.world_center(ctf).with_y(ctf.translation.y + o.height);
            rot = ctf.rotation;
        }
        let mut ctx = crate::objects::AssetCtx { baked: &data.0, meshes: &mut meshes, images: &mut images, materials: &mut materials };
        let design = crate::objects::first_design(&data.0, e.key);
        if let Some(object) = crate::home::spawn_game_object_design(&mut commands, &mut assets, &mut ctx, &catalog, e.key, pos, rot, design) {
            let level = building.as_ref().map_or(1, |b| b.level_at_point(pos));
            commands.entity(object.entity).insert((crate::save::Bought, crate::nav::Floor(level), crate::building::BuildingPiece { level }));
            info!("placed {} for the test at {pos}", e.name);
        }
    }
}

/// `--do <interaction>`: the selected sim performs this interaction on the first object offering it.
fn auto_action(
    args: Res<AutoArgs>,
    (mut done, mut expecting): (Local<bool>, Local<bool>),
    mut sel: Query<&mut crate::interact::ActionQueue, With<crate::sim::Selected>>,
    objects: Query<(Entity, &crate::interact::GameObject)>,
    visitors: Query<Entity, With<crate::interact::Visitor>>,
    sel_e: Query<Entity, With<crate::sim::Selected>>,
    mut rels_q: Query<&mut crate::sim::Relationships>,
    world: Res<crate::loading::CurrentWorld>,
    (mut commands, clock, members): (Commands, Res<crate::clock::GameClock>, Query<(Entity, &crate::sim::Sim), With<crate::sim::HouseholdMember>>),
    (time, mut since): (Res<Time>, Local<Option<f32>>),
    (opps_q, ui, sel_tf): (Query<&crate::opportunities::SimOpportunities>, Option<Res<crate::icons::GameUi>>, Query<&Transform, With<crate::sim::Selected>>),
    townsfolk: Query<(Entity, &crate::sim::Sim), (Without<crate::sim::HouseholdMember>, Or<(With<crate::interact::OffLot>, With<crate::town::Townie>)>)>,
    tfs: Query<&GlobalTransform>,
    jobs: Query<&crate::careers::Job>,
) {
    let Some(name) = &args.action else { return };
    if *done {
        return;
    }
    // (Once the Sim asked for is the one selected.)
    if let Some(want) = &args.select
        && !sel_e.single().ok().and_then(|e| members.get(e).ok()).is_some_and(|(_, s)| s.first.eq_ignore_ascii_case(want))
    {
        return;
    }
    // (Once everyone has settled in.)
    let t0 = *since.get_or_insert(time.elapsed_secs());
    // (And, a save loaded, once its Sims are back: they'd come with their own queues. Something
    // placed for the test, once it's there.)
    if (matches!(name.as_str(), "Meal" | "Die" | "Starve" | "Shock" | "Electrocute") || name.starts_with("Visit") || args.load.is_some() || args.place.is_some()) && time.elapsed_secs() - t0 < 4.0 {
        return;
    }
    // "Care:<social>": the selected Sim looks after the household's baby (or toddler with
    // "CareT:"), bringing a baby into the world first if there isn't one.
    if let Some((want, social)) = name.strip_prefix("Care:").map(|s| (crate::sim::Age::Baby, s)).or_else(|| name.strip_prefix("CareT:").map(|s| (crate::sim::Age::Toddler, s))) {
        let little = members.iter().find(|(_, s)| s.age == want).map(|(e, _)| e);
        match little {
            Some(target) => {
                let Ok(mut q) = sel.single_mut() else { return };
                let si = crate::social::social_index(social).unwrap();
                q.0.clear();
                q.push_player(crate::interact::Action::new(social, crate::interact::ActionKind::Social { target, social: si }, false));
                info!("care test: {social} queued on {target:?}");
                *done = true;
            }
            None if want == crate::sim::Age::Baby => {
                let mum = members.iter().find(|(_, s)| s.female && s.age.is_grown() && s.age != crate::sim::Age::Child).map(|(e, _)| e);
                if let Some(e) = mum
                    && !*expecting
                {
                    commands.entity(e).insert(crate::little::Pregnancy { stage: 2, hour: 71, ..crate::little::Pregnancy::new(clock.minutes - 3.0 * 1440.0 + 5.0, None) });
                    *expecting = true;
                }
            }
            None => {}
        }
        return;
    }
    // "Pregnant": the selected Sim (a grown woman) is visibly expecting, a day and a half along.
    if name == "Pregnant" {
        if let Ok((e, _)) = members.iter().find(|(e, s)| s.female && s.age.is_grown() && s.age != crate::sim::Age::Child && sel.contains(*e)).ok_or(()) {
            commands.entity(e).insert(crate::little::Pregnancy { stage: 2, hour: 36, ..crate::little::Pregnancy::new(clock.minutes - 1.5 * 1440.0, None) });
        }
        *done = true;
        return;
    }
    // "Baby": a grown woman of the household is about to give birth.
    if name == "Baby" {
        if let Some((e, _)) = members.iter().find(|(_, s)| s.female && s.age.is_grown() && s.age != crate::sim::Age::Child) {
            // (BIRTH=hospital: off to the hospital in labour, an hour and a half to go.)
            let hospital = std::env::var("BIRTH").is_ok_and(|b| b == "hospital");
            let since = clock.minutes - 3.0 * 1440.0 + if hospital { 90.0 } else { 20.0 };
            // (BIRTH_MOOD=<mood>: her mood all along.)
            let mood = std::env::var("BIRTH_MOOD").ok().and_then(|m| m.parse::<f64>().ok()).unwrap_or(0.0) * (clock.minutes - since);
            commands.entity(e).insert(crate::little::Pregnancy { stage: 2, hour: 69, mood, ..crate::little::Pregnancy::new(since, None) });
            if hospital && let Some(lot) = world.data.lots.iter().position(|l| l.internal_name.to_ascii_lowercase().contains("hospital")) {
                commands.entity(e).queue(move |mut w: EntityWorldMut| {
                    if let Some(mut q) = w.get_mut::<crate::interact::ActionQueue>() {
                        q.push_player(crate::interact::Action::new("Go to the Hospital", crate::interact::ActionKind::Visit { lot, activity: crate::little::BIRTH_TASK }, false));
                    }
                });
            }
        }
        *done = true;
        return;
    }
    let Ok(mut q) = sel.single_mut() else { return };
    // "Opp": an opportunity is offered now. "OppDo": accepted, and the Sim goes to do it.
    if name == "Opp" || name == "OppDo" {
        commands.insert_resource(crate::opportunities::ForceOffer);
        if name == "OppDo" {
            commands.insert_resource(crate::opportunities::AutoAccept);
        } else {
            *done = true;
        }
        let Ok(mut q) = sel.single_mut() else { return };
        let Ok(me) = sel_e.single() else { return };
        let Ok(opps) = opps_q.get(me) else { return };
        let Some(ui) = ui.as_ref() else { return };
        for lot in 0..world.data.lots.len() {
            let any_day = crate::opportunities::Today { hour: 12.0, weekday: 5, work_day: false };
            if let Some((label, kind)) = crate::opportunities::lot_options(&world.data, lot, Some(opps), &ui.data, any_day).into_iter().next() {
                info!("going to do {label}");
                q.0.clear();
                q.push_player(crate::interact::Action::new(label, kind, false));
                *done = true;
                return;
            }
        }
        return;
    }
    // "Grave": a grave by the selected Sim, of someone who died in a fire (for the ghosts).
    if name == "Grave" {
        let Ok(me) = sel_e.single() else { return };
        let Ok(tf) = sel_tf.get(me) else { return };
        let at = tf.translation + tf.rotation * Vec3::new(0.0, 0.0, 2.5);
        let rot = tf.rotation;
        commands.queue(move |w: &mut World| {
            let sim = crate::sim::random_sim(&mut rand::rng(), "Lothario", Some(false), crate::sim::Age::Adult);
            let objd = w.resource::<crate::baked::Baked>().0.catalog.iter().find(|c| c.instance_name == "UrnstoneHuman").map(|c| c.objd);
            let Some(objd) = objd else { return };
            w.resource_scope(|w, mut assets: Mut<crate::objects::ObjectAssets>| {
                w.resource_scope(|w, catalog: Mut<crate::loading::Catalog>| {
                    w.resource_scope(|w, data: Mut<crate::baked::Baked>| {
                        w.resource_scope(|w, mut meshes: Mut<Assets<Mesh>>| {
                            w.resource_scope(|w, mut images: Mut<Assets<Image>>| {
                                w.resource_scope(|w, mut mats: Mut<Assets<StandardMaterial>>| {
                                    let mut queue = bevy::ecs::world::CommandQueue::default();
                                    let mut commands = Commands::new(&mut queue, w);
                                    let mut ctx = crate::objects::AssetCtx { baked: &data.0, meshes: &mut meshes, images: &mut images, materials: &mut mats };
                                    if let Some(o) = crate::home::spawn_game_object_rot(&mut commands, &mut assets, &mut ctx, &catalog, objd, at, rot) {
                                        commands.entity(o.entity).insert(crate::ghosts::Grave::new(sim, "in a fire"));
                                    }
                                    queue.apply(w);
                                });
                            });
                        });
                    });
                });
            });
        });
        *done = true;
        return;
    }
    // "AllOut": every teen and grown-up heads out for four hours (the little ones stay home).
    if name == "AllOut" {
        commands.queue(|w: &mut World| {
            let now = w.resource::<crate::clock::GameClock>().minutes;
            let mut q = w.query_filtered::<(Entity, &crate::sim::Sim), With<crate::sim::HouseholdMember>>();
            let out: Vec<Entity> = q.iter(w).filter(|(_, s)| s.age == crate::sim::Age::Teen || s.age.is_grown()).map(|(e, _)| e).collect();
            for e in out {
                w.entity_mut(e).insert((
                    crate::rabbitholes::AtRabbitHole { lot: usize::MAX, activity: &crate::rabbitholes::SCHOOL, inside_from: now, until: now + 240.0, place: "town".into() },
                    Visibility::Hidden,
                ));
            }
        });
        *done = true;
        return;
    }
    // "Burglar": a burglar breaks in now.
    if name == "Burglar" {
        commands.queue(|w: &mut World| w.resource_mut::<crate::burglar::Break>().force = true);
        *done = true;
        return;
    }
    // "JogHere" / "GoHereWith": the selected Sim jogs (or walks, the household with them) to a
    // place thirty metres off along the street side.
    if name == "JogHere" || name == "GoHereWith" {
        let Ok(tf) = sel_tf.single() else { return };
        let Ok(me) = sel_e.single() else { return };
        let to = tf.translation.xz() + Vec2::new(30.0, 0.0);
        if let Ok(mut q) = sel.single_mut() {
            let mut a = crate::interact::Action::new(if name == "JogHere" { "Jog Here" } else { "Go Here" }, crate::interact::ActionKind::GoHere(to, 1), false);
            a.jog = name == "JogHere";
            q.push_player(a);
        }
        if name == "GoHereWith" {
            for (k, (e, s)) in members.iter().filter(|(e, s)| *e != me && !s.age.is_little()).enumerate() {
                let at = to + Vec2::new(0.0, (k as f32 + 1.0) * 1.2);
                commands.entity(e).queue_silenced(move |mut w: EntityWorldMut| {
                    if let Some(mut q) = w.get_mut::<crate::interact::ActionQueue>() {
                        q.push_player(crate::interact::Action::new("Go Here", crate::interact::ActionKind::GoHere(at, 1), false));
                    }
                });
                info!("go here with: {}", s.first);
            }
        }
        *done = true;
        return;
    }
    // "Burn": the selected Sim catches fire.
    if name == "Burn" {
        commands.queue(|w: &mut World| {
            let now = w.resource::<crate::clock::GameClock>().minutes;
            let mut q = w.query_filtered::<Entity, With<crate::sim::Selected>>();
            if let Some(e) = q.iter(w).next() {
                w.entity_mut(e).insert(crate::fire::OnFire::caught(now));
            }
        });
        *done = true;
        return;
    }
    // "Fire": the stove catches fire.
    if name == "Fire" {
        if let Some((e, _)) = objects.iter().find(|(_, o)| o.kind == crate::interact::ObjectKind::Stove) {
            commands.entity(e).queue_silenced(|w: EntityWorldMut| {
                let lift = w.get::<crate::interact::GameObject>().map_or(0.0, |o| o.height * 0.85);
                let at = w.get::<Transform>().map(|t| t.translation + Vec3::Y * lift);
                let level = w.get::<crate::nav::Floor>().map_or(1, |f| f.0);
                if let Some(at) = at {
                    w.into_world_mut().write_message(crate::fire::StartFire { at, level });
                }
            });
        }
        *done = true;
        return;
    }
    // "AdoptPet:<kind>": the selected Sim phones to adopt a pet (`ac`, `ad`, `ah`...).
    if let Some(k) = name.strip_prefix("AdoptPet:") {
        let kind: &'static str = ["ac", "cc", "ad", "cd", "al", "ah", "ch"].into_iter().find(|x| *x == k).unwrap_or("ac");
        if let Ok(mut q) = sel.single_mut() {
            *done = true;
            q.push_player(crate::interact::Action::new("Adopt a Pet", crate::interact::ActionKind::AdoptPet { kind }, false));
        }
        return;
    }
    // "Adopt:<0|1|2>": the selected Sim phones to adopt a baby, toddler or child (a girl).
    if let Some(a) = name.strip_prefix("Adopt:").and_then(|a| a.parse::<u8>().ok()) {
        if let Ok(mut q) = sel.single_mut() {
            *done = true;
            q.push_player(crate::interact::Action::new("Adopt", crate::interact::ActionKind::Adopt { age: a, female: true }, false));
        }
        return;
    }
    // "MoveOut:<first name>:<lot name part>": the selected Sim phones for that Sim of the
    // household to move out (the lot's picked below).
    if let Some((who, _)) = name.strip_prefix("MoveOut:").and_then(|r| r.split_once(':')) {
        if let Ok(mut q) = sel.single_mut() {
            *done = true;
            let who = who.to_string();
            commands.queue(move |w: &mut World| {
                let mut q = w.query_filtered::<&crate::sim::Sim, With<crate::sim::HouseholdMember>>();
                let ids: Vec<u64> = q.iter(w).filter(|s| s.first.eq_ignore_ascii_case(&who)).map(|s| s.id).collect();
                w.insert_resource(crate::moveout::MoveOutChoice(ids));
            });
            q.push_player(crate::interact::Action::new("Move Out", crate::interact::ActionKind::MoveHouse, false));
        }
        return;
    }
    // "Move:<lot name part>": the selected Sim phones to move house (the lot's picked below).
    if name.starts_with("Move:") {
        if let Ok(mut q) = sel.single_mut() {
            *done = true;
            q.push_player(crate::interact::Action::new("Move", crate::interact::ActionKind::MoveHouse, false));
        }
        return;
    }
    // "BuyRecipe:<recipe key>": the selected Sim goes to the bookstore for that recipe book.
    if let (Some(key), Some(ui)) = (name.strip_prefix("BuyRecipe:"), ui.as_ref()) {
        let r = ui.data.recipes.iter().position(|r| r.key == key);
        let lot = (0..world.data.lots.len()).find(|&l| crate::opportunities::lot_types(&world.data, l).contains(&"Bookstore"));
        if let (Some(r), Some(lot), Ok(mut q)) = (r, lot, sel.single_mut()) {
            *done = true;
            info!("buying the recipe book for {key} at lot {lot}");
            q.push_player(crate::interact::Action::new("Buy a Recipe Book", crate::interact::ActionKind::Visit { lot, activity: crate::meals::RECIPE_TASK + r }, false));
        }
        return;
    }
    // "Visit:<lot name part>": the selected Sim drives to that community lot.
    if let Some(want) = name.strip_prefix("Visit:") {
        let want = want.to_ascii_lowercase();
        let found = (0..world.data.lots.len()).find(|&i| {
            crate::visit::visitable(&world.data, i)
                && (world.data.lots[i].internal_name.to_ascii_lowercase().contains(&want) || world.data.lot_names.get(i).is_some_and(|n| n.to_ascii_lowercase().contains(&want)))
        });
        match found {
            Some(lot) => {
                q.0.clear();
                q.push_player(crate::interact::Action::new("Visit", crate::interact::ActionKind::GoToLot { lot }, false));
            }
            None => warn!("--do {name}: no such community lot"),
        }
        *done = true;
        return;
    }
    // "Garden": the selected Sim plants a tomato seed a few steps away (outdoors); "Garden <plant>"
    // that plant's (an unknown seed, if it isn't a common one): "Garden Money Tree".
    if let Some(which) = name.strip_prefix("Garden") {
        let Some(ui) = ui.as_ref() else { return };
        let which = which.trim();
        let Some(i) = ui.data.plants.iter().position(|p| if which.is_empty() { p.produce == "Tomato" } else { p.name.eq_ignore_ascii_case(which) }) else { return };
        let Ok(me) = sel_e.single() else { return };
        let Ok(tf) = sel_tf.get(me) else { return };
        let info = &ui.data.plants[i];
        let r = crate::gardening::RARITIES.iter().position(|r| *r == info.rarity).unwrap_or(0);
        let (garden, plant) = if r == 0 {
            (crate::gardening::Garden { seeds: [(i, 2)].into_iter().collect(), ..default() }, i)
        } else {
            (crate::gardening::Garden { unknown: [(i, 1)].into_iter().collect(), ..default() }, crate::gardening::UNKNOWN_SEED + r)
        };
        commands.insert_resource(garden);
        let at = tf.translation + tf.rotation * Vec3::new(0.0, 0.0, 3.0);
        if let Ok(mut q) = sel.single_mut() {
            q.push_player(crate::interact::Action::new("Plant", crate::interact::ActionKind::PlantSeed { at: Vec2::new(at.x, at.z), level: 1, plant }, false));
        }
        *done = true;
        return;
    }
    // "Flood": a sink breaks (and is left broken, spilling puddles).
    if name == "Flood" {
        if let Some((e, _)) = objects.iter().find(|(_, o)| o.kind == crate::interact::ObjectKind::Sink) {
            commands.entity(e).insert(crate::interact::Broken);
        }
        *done = true;
        return;
    }
    // "Break": a shower breaks and the selected Sim repairs it.
    if name == "Break" {
        if let Some((e, _)) = objects.iter().find(|(_, o)| o.kind == crate::interact::ObjectKind::Shower) {
            commands.entity(e).insert(crate::interact::Broken);
            if let Ok(mut q) = sel.single_mut() {
                q.push_player(crate::interact::Action::new("Repair", crate::interact::ActionKind::Repair { target: e }, false));
            }
        }
        *done = true;
        return;
    }
    // "Repairman": a shower breaks and the selected Sim phones the repairman; "Maid": they hire
    // a maid; "Pizza": they order a pizza.
    if let Some(kind) = match name.as_str() {
        "Repairman" => Some(crate::interact::ActionKind::CallRepairman),
        "Maid" => Some(crate::interact::ActionKind::HireMaid(true)),
        "Pizza" => Some(crate::interact::ActionKind::OrderPizza),
        _ => None,
    } {
        // (A shower, a TV, a computer, a sink, a stereo and a toilet break.)
        if name == "Repairman" {
            use crate::interact::ObjectKind as K;
            for kind in [K::Shower, K::Tv, K::Computer, K::Sink, K::Stereo, K::Toilet] {
                if let Some((e, _)) = objects.iter().find(|(_, o)| o.kind == kind) {
                    commands.entity(e).insert(crate::interact::Broken);
                }
            }
        }
        // (The maid's hired straight away too, should the call be cut short.)
        if name == "Maid" {
            commands.queue(|w: &mut World| w.resource_mut::<crate::services::MaidService>().hired = true);
        }
        if let Ok(mut q) = sel.single_mut() {
            q.push_player(crate::interact::Action::new(name.clone(), kind, false));
        }
        *done = true;
        return;
    }
    // "Upgrade": the selected Sim (made handy) makes the shower unbreakable and gives it a water
    // heater.
    if name == "Upgrade" {
        if let (Ok(me), Some((shower, _))) = (sel_e.single(), objects.iter().find(|(_, o)| o.kind == crate::interact::ObjectKind::Shower)) {
            commands.queue(move |w: &mut World| {
                if let Some(mut s) = w.get_mut::<crate::interact::Skills>(me) {
                    s.0.insert("Handiness", 6.0);
                }
            });
            if let Ok(mut q) = sel.single_mut() {
                for u in crate::upgrades::Upgrade::ALL {
                    q.push_player(crate::interact::Action::new("Upgrade", crate::interact::ActionKind::Upgrade { target: shower, bit: u.bit() }, false));
                }
            }
        }
        *done = true;
        return;
    }
    // "Mail": bills for §123 go out with the mail carrier.
    if name == "Mail" {
        commands.insert_resource(crate::services::MailDue(crate::interact::Bill { amount: 123, day: 0 }));
        *done = true;
        return;
    }
    // "Party": the selected Sim throws a party (knowing a few of the town's grown-ups first,
    // friends and acquaintances, to ask).
    if name == "Party" {
        let me = sel_e.single().unwrap();
        let known: Vec<Entity> = townsfolk.iter().filter(|(_, s)| s.age.is_grown() && s.age != crate::sim::Age::Child).map(|(e, _)| e).take(8).collect();
        // (PARTY=wedding: the best liked their fiancé(e).)
        let wedding = std::env::var("PARTY").is_ok_and(|p| p.eq_ignore_ascii_case("wedding"));
        for (k, &e) in known.iter().enumerate() {
            let liking = [60.0, 45.0, 30.0, 20.0, 10.0, 5.0, 0.0, -10.0][k];
            for (a, b) in [(me, e), (e, me)] {
                if let Ok(mut rels) = rels_q.get_mut(a) {
                    let r = rels.entry(b);
                    r.friendship = liking;
                    if wedding && k == 0 {
                        (r.status, r.romance, r.romantic) = (crate::social::RelStatus::Engaged, 80.0, true);
                    }
                }
            }
        }
        if let Ok(mut q) = sel.single_mut() {
            q.push_player(crate::parties::throw_party_action());
        }
        *done = true;
        return;
    }
    // "Call": the selected Sim phones the Sim they know best (who isn't about) for a chat.
    // "CheckUp": the selected Sim phones to Check Up On Work.
    if name == "CheckUp" {
        if let Ok(mut q) = sel.single_mut() {
            *done = true;
            q.push_player(crate::interact::Action::new("Check Up On Work", crate::interact::ActionKind::CheckUpOnWork, false));
        }
        return;
    }
    // "CallRealEstate": the selected Sim phones to Check Real Estate.
    if name == "CallRealEstate" {
        if let Ok(mut q) = sel.single_mut() {
            *done = true;
            q.push_player(crate::interact::Action::new("Check Real Estate", crate::interact::ActionKind::CheckRealEstate, false));
        }
        return;
    }
    // "TimeOff:sick|fake|1|2|5": the selected Sim phones for time off work.
    if let Some(what) = name.strip_prefix("TimeOff:") {
        use crate::timeoff::Ask;
        let ask = match what {
            "sick" => Ask::Sick,
            "fake" => Ask::FakeSick,
            "2" => Ask::Unpaid(1),
            "5" => Ask::Unpaid(2),
            _ => Ask::Unpaid(0),
        };
        if let Ok(mut q) = sel.single_mut() {
            *done = true;
            q.push_player(crate::interact::Action::new(ask.label(), crate::interact::ActionKind::TimeOff(ask), false));
        }
        return;
    }
    // "Prank": the selected Sim prank calls the best friend they know out of the house.
    if name == "Prank" {
        let me = sel_e.single().unwrap();
        commands.queue(move |w: &mut World| {
            let mut away = w.query_filtered::<Entity, With<crate::interact::OffLot>>();
            let away: Vec<Entity> = away.iter(w).collect();
            let Some(rels) = w.get::<crate::social::Relationships>(me) else { return };
            let Some(target) = away.into_iter().filter(|e| rels.0.contains_key(e)).max_by(|a, b| rels.friendship(*a).total_cmp(&rels.friendship(*b))) else {
                warn!("prank test: nobody to call");
                return;
            };
            let name = w.get::<crate::sim::Sim>(target).map(|s| s.full_name()).unwrap_or_default();
            info!("prank test: prank calling {name}");
            if let Some(mut q) = w.get_mut::<crate::interact::ActionQueue>(me) {
                q.push_player(crate::interact::Action::new(&format!("Prank Call {name}"), crate::interact::ActionKind::PrankCall { target }, false));
            }
        });
        *done = true;
        return;
    }
    if name == "Call" {
        let me = sel_e.single().unwrap();
        commands.queue(move |w: &mut World| {
            let mut away = w.query_filtered::<Entity, With<crate::interact::OffLot>>();
            let away: Vec<Entity> = away.iter(w).collect();
            let Some(rels) = w.get::<crate::social::Relationships>(me) else { return };
            let Some(target) = away.into_iter().filter(|e| rels.0.contains_key(e)).max_by(|a, b| rels.friendship(*a).total_cmp(&rels.friendship(*b))) else {
                warn!("call test: nobody to call");
                return;
            };
            let name = w.get::<crate::sim::Sim>(target).map(|s| s.full_name()).unwrap_or_default();
            let before = rels.friendship(target);
            info!("call test: phoning {name} (friendship {before:.1})");
            if let Some(mut q) = w.get_mut::<crate::interact::ActionQueue>(me) {
                q.push_player(crate::interact::Action::new(&format!("Chat with {name}"), crate::interact::ActionKind::PhoneChat { target }, false));
            }
        });
        *done = true;
        return;
    }
    // "Retire": the selected Sim retires from their career, on a pension.
    if name == "Retire" {
        if let Ok(mut q) = sel.single_mut() {
            q.push_player(crate::interact::Action::new("Retire", crate::interact::ActionKind::Retire, false));
        }
        *done = true;
        return;
    }
    // "Pizza": the selected Sim phones for a pizza.
    if name == "Pizza" {
        if let Ok(mut q) = sel.single_mut() {
            q.push_player(crate::interact::Action::new("Order Pizza", crate::interact::ActionKind::OrderPizza, false));
        }
        *done = true;
        return;
    }
    // "Die": the selected Sim's time has come.
    if name == "Die" {
        let me = sel_e.single().unwrap();
        commands.entity(me).insert(crate::death::Dying::new());
        *done = true;
        return;
    }
    // "Starve": the selected Sim dies of hunger. "Shock": an electric shock (a second one kills).
    if name == "Starve" {
        let me = sel_e.single().unwrap();
        commands.entity(me).insert(crate::death::Dying::starved());
        *done = true;
        return;
    }
    if name == "Shock" || name == "Electrocute" {
        let me = sel_e.single().unwrap();
        if name == "Shock" {
            commands.entity(me).insert(crate::death::Shocked);
        } else {
            commands.entity(me).insert(crate::death::Dying::electrocuted());
        }
        *done = true;
        return;
    }
    // "Meal": dinner is on the table (served from the nearest stove) for the household.
    if name == "Meal" {
        let me = sel_e.single().unwrap();
        if let Some((stove, _)) = objects.iter().find(|(_, o)| o.kind == crate::interact::ObjectKind::Stove) {
            commands.entity(me).insert(crate::meals::MealRequest::Serve(stove));
        }
        *done = true;
        return;
    }
    // "Social:<name>": the selected Sim does this social three times with another grown-up of
    // the household (or a visitor), as friends ("Social:<a>;<b>;...": each of those once).
    // (`Social@<first name>:<social>`: with that Sim; `Social@visitor:...`, with a visitor.)
    let named = name.strip_prefix("Social@").and_then(|r| r.split_once(':'));
    if let Some(list) = name.strip_prefix("Social:").or(named.map(|n| n.1)) {
        let me = sel_e.single().unwrap();
        let target = match named {
            Some(("visitor", _)) => visitors.iter().next(),
            Some((who, _)) => members.iter().find(|(e, s)| *e != me && s.first.eq_ignore_ascii_case(who)).map(|(e, _)| e),
            None => members.iter().find(|(e, s)| *e != me && s.age.is_grown() && s.age != crate::sim::Age::Child).map(|(e, _)| e).or_else(|| visitors.iter().next()),
        };
        let Some(target) = target else { return };
        for (a, b) in [(me, target), (target, me)] {
            if let Ok(mut rels) = rels_q.get_mut(a) {
                let r = rels.entry(b);
                r.friendship = r.friendship.max(60.0);
                r.romance = r.romance.max(30.0);
            }
        }
        q.0.clear();
        let socials: Vec<&str> = list.split(';').collect();
        let times = if socials.len() == 1 { 3 } else { 1 };
        for social in socials {
            let Some(si) = crate::social::social_index(social) else {
                warn!("social test: no social {social:?}");
                continue;
            };
            info!("social test: {social} ({:?})", crate::interact::social_clips(social, None, false));
            for _ in 0..times {
                q.push_player(crate::interact::Action::new(social, crate::interact::ActionKind::Social { target, social: si }, false));
            }
        }
        *done = true;
        return;
    }
    // "Try for Baby": with a household member (or visitor) of the other sex.
    if name == "Try for Baby" {
        let me = sel_e.single().unwrap();
        let Ok((_, me_sim)) = members.get(me) else { return };
        let target = members
            .iter()
            .find(|(e, s)| *e != me && s.female != me_sim.female && s.age.is_grown() && s.age != crate::sim::Age::Child)
            .map(|(e, _)| e)
            .or_else(|| visitors.iter().next());
        let Some(target) = target else { return };
        for (a, b) in [(me, target), (target, me)] {
            if let Ok(mut rels) = rels_q.get_mut(a) {
                let r = rels.entry(b);
                r.friendship = r.friendship.max(60.0);
                r.romance = r.romance.max(80.0);
                if !matches!(r.status, crate::social::RelStatus::Married | crate::social::RelStatus::Engaged) {
                    r.status = crate::social::RelStatus::Partner;
                }
            }
        }
        q.0.clear();
        let si = crate::social::social_index("Try for Baby").unwrap();
        for _ in 0..3 {
            q.push_player(crate::interact::Action::new(name.clone(), crate::interact::ActionKind::Social { target, social: si }, false));
        }
        *done = true;
        return;
    }
    // "Romance": the selected Sim courts a visitor through to marriage.
    if name == "Romance" {
        let Some(target) = visitors.iter().next() else { return };
        if let Ok(mut rels) = rels_q.get_mut(sel_e.single().unwrap()) {
            let r = rels.entry(target);
            r.friendship = 60.0;
            r.romance = 80.0;
            r.status = crate::social::RelStatus::Partner;
        }
        if let Ok(mut rels) = rels_q.get_mut(target) {
            let me = sel_e.single().unwrap();
            let r = rels.entry(me);
            r.friendship = 60.0;
            r.romance = 80.0;
            r.status = crate::social::RelStatus::Partner;
        }
        q.0.clear();
        for social in ["Kiss", "Propose Marriage", "Get Married"] {
            let si = crate::social::social_index(social).unwrap();
            q.push_player(crate::interact::Action::new(social, crate::interact::ActionKind::Social { target, social: si }, false));
        }
        *done = true;
        return;
    }
    // "BuyBook <words>": off to the bookstore for the skill book whose title has them; "ReadBook
    // <words>": that book on the household's shelf, read at the nearest bookshelf.
    if let Some((buy, words)) = name.strip_prefix("BuyBook ").map(|w| (true, w)).or_else(|| name.strip_prefix("ReadBook ").map(|w| (false, w))) {
        let Some(ui) = ui.as_ref() else { return };
        let Some(i) = ui.data.skill_books.iter().position(|b| b.name.to_ascii_lowercase().contains(&words.to_ascii_lowercase())) else {
            warn!("book test: no book {words:?}");
            *done = true;
            return;
        };
        let me = sel_e.single().unwrap();
        if buy {
            let lot = (0..world.data.lots.len()).find(|&l| crate::opportunities::lot_types(&world.data, l).contains(&"Bookstore"));
            if let (Some(lot), Ok(mut q)) = (lot, sel.single_mut()) {
                info!("book test: buying {} at lot {lot}", ui.data.skill_books[i].name);
                q.0.clear();
                q.push_player(crate::interact::Action::new("Buy a Skill Book", crate::interact::ActionKind::Visit { lot, activity: crate::skillbooks::BOOK_TASK + i }, false));
            }
        } else {
            let at = sel_tf.single().map(|t| t.translation).unwrap_or_default();
            let shelf = objects.iter().filter(|(_, o)| o.kind == crate::interact::ObjectKind::Bookshelf).min_by(|a, b| {
                let d = |e: Entity| tfs.get(e).map(|t| t.translation().distance(at)).unwrap_or(f32::MAX);
                d(a.0).total_cmp(&d(b.0))
            });
            let def = crate::interact::interactions_for(crate::interact::ObjectKind::Bookshelf).iter().position(|d| d.special == crate::interact::Special::GetBook);
            if let (Some((shelf, _)), Some(def), Ok(mut q)) = (shelf, def, sel.single_mut()) {
                info!("book test: reading {}", ui.data.skill_books[i].name);
                commands.entity(me).insert(crate::skillbooks::SkillBooks(vec![(ui.data.skill_books[i].key.clone(), 0.0)]));
                q.0.clear();
                let mut a = crate::interact::Action::new("Read a Book", crate::interact::ActionKind::Object { target: shelf, def }, false);
                a.book_choice = Some(i as u16);
                q.push_player(a);
            }
        }
        *done = true;
        return;
    }
    // "Venue <place>:<activity>": off to that venue for one of its own ("Venue bistro:Eat Here").
    let with = name.starts_with("VenueWith ");
    if let Some((place, what)) = name.strip_prefix("Venue ").or_else(|| name.strip_prefix("VenueWith ")).and_then(|r| r.split_once(':')) {
        let place = place.to_ascii_lowercase();
        // (By the lot's name, or a rabbit hole on it: the plaza's grocery.)
        let named = |lot: usize, l: &s3formats::world::LotInfo| format!("{} {}", l.internal_name, crate::opportunities::lot_types(&world.data, lot).join(" ")).to_ascii_lowercase();
        let found = world.data.lots.iter().enumerate().filter(|(lot, l)| !l.is_residential() && named(*lot, l).contains(&place)).find_map(|(lot, l)| {
            let n = named(lot, l).replace("amphitheater", "amphi");
            let i = crate::venues::ACTS.iter().position(|a| a.activity.name.eq_ignore_ascii_case(what) && a.venue.iter().any(|v| n.contains(v)))?;
            Some((lot, i))
        });
        if found.is_none() {
            warn!("venue test: no {what} at {place}; the town's: {}", world.data.lots.iter().enumerate().filter(|(_, l)| !l.is_residential()).map(|(lot, l)| named(lot, l)).collect::<Vec<_>>().join(", "));
        }
        if let (Some((lot, i)), Ok(mut q)) = (found, sel.single_mut()) {
            info!("venue test: {what} at lot {lot}");
            q.0.clear();
            q.push_player(crate::interact::Action::new(what, crate::interact::ActionKind::Visit { lot, activity: crate::venues::VENUE_TASK + i }, false));
            // ("VenueWith": another of the household along.)
            let me = sel_e.single().unwrap();
            if with && let Some((other, _)) = members.iter().find(|(e, s)| *e != me && !s.age.is_little()) {
                commands.entity(me).insert(crate::venues::OutingWith(other));
                commands.entity(other).insert(crate::venues::OutingWith(me));
                commands.entity(other).queue(move |mut w: EntityWorldMut| {
                    if let Some(mut q) = w.get_mut::<crate::interact::ActionQueue>() {
                        q.push_player(crate::interact::Action::new("Outing", crate::interact::ActionKind::Visit { lot, activity: crate::venues::VENUE_TASK + i }, false));
                    }
                });
            }
        }
        *done = true;
        return;
    }
    // "Estate <lot name part>:<option>": off to that rabbit hole for one of its real estate deals
    // ("Estate diner:Become a Partner"), as its menu offers them the selected Sim.
    if let Some((place, want)) = name.strip_prefix("Estate ").and_then(|s| s.split_once(':')) {
        let (place, want) = (place.to_ascii_lowercase(), want.to_string());
        let Ok(me) = sel_e.single() else { return };
        *done = true;
        commands.queue(move |w: &mut World| {
            let funds = w.get_resource::<crate::interact::Household>().map_or(0, |h| h.funds);
            let re = w.resource::<crate::realestate::RealEstate>().clone();
            let world = w.resource::<crate::loading::CurrentWorld>();
            let Some(sim) = w.get::<crate::sim::Sim>(me).cloned() else { return };
            let found = (0..world.data.lots.len())
                .filter(|&l| world.data.lots[l].internal_name.to_ascii_lowercase().contains(&place))
                .find_map(|l| crate::realestate::options(&world.data, l, &sim, funds, &re).into_iter().find(|(label, _)| label.starts_with(&want)).map(|o| (l, o)));
            match found {
                Some((lot, (label, task))) => {
                    info!("estate test: {label} at lot {lot}");
                    if let Some(mut q) = w.get_mut::<crate::interact::ActionQueue>(me) {
                        q.0.clear();
                        q.push_player(crate::interact::Action::new(label, crate::interact::ActionKind::Visit { lot, activity: task }, false));
                    }
                }
                None => warn!("estate test: no {want} at {place} (funds {funds})"),
            }
        });
        return;
    }
    // "Job <lot name part>:<option>": off to that rabbit hole for one of its career errands
    // ("Job hospital:Join", "Job hospital:Quit Job"), as its menu offers them the selected Sim.
    if let Some((place, want)) = name.strip_prefix("Job ").and_then(|s| s.split_once(':')) {
        let place = place.to_ascii_lowercase();
        if let (Ok(me), Ok(mut q)) = (sel_e.single(), sel.single_mut())
            && let Ok((_, sim)) = members.get(me)
        {
            let found = (0..world.data.lots.len())
                .filter(|&l| world.data.lots[l].internal_name.to_ascii_lowercase().contains(&place))
                .find_map(|l| crate::careerholes::options(&world.data, l, sim, jobs.get(me).ok()).into_iter().find(|(label, _)| label.starts_with(want)).map(|o| (l, o)));
            match found {
                Some((lot, (label, task))) => {
                    info!("job test: {label} at lot {lot}");
                    q.0.clear();
                    q.push_player(crate::interact::Action::new(label, crate::interact::ActionKind::Visit { lot, activity: task }, false));
                }
                None => info!("job test: no '{want}' at '{place}'"),
            }
        }
        *done = true;
        return;
    }
    // "Class <skill>": off to the lot teaching it, to attend its class.
    if let Some(skill) = name.strip_prefix("Class ") {
        let found = crate::classes::CLASSES.iter().position(|c| c.skill.eq_ignore_ascii_case(skill)).and_then(|i| {
            let c = &crate::classes::CLASSES[i];
            let lot = world.data.lots.iter().position(|l| {
                let n = l.internal_name.to_ascii_lowercase();
                !l.is_residential() && c.venue.iter().any(|v| n.contains(v))
            })?;
            Some((lot, i))
        });
        if let (Some((lot, i)), Ok(mut q)) = (found, sel.single_mut()) {
            info!("class test: {skill} at lot {lot}");
            q.0.clear();
            q.push_player(crate::interact::Action::new(name.clone(), crate::interact::ActionKind::Visit { lot, activity: crate::classes::CLASS_TASK + i }, false));
        }
        *done = true;
        return;
    }
    // "Visit <place>": drive to that community lot's first activity.
    if let Some(place) = name.strip_prefix("Visit ") {
        let place = place.to_ascii_lowercase();
        let lot = world.data.lots.iter().position(|l| {
            l.internal_name.to_ascii_lowercase().contains(&place) && !crate::rabbitholes::activities(l).is_empty()
        });
        if let Some(lot) = lot {
            q.0.clear();
            q.push_player(crate::interact::Action::new(name.clone(), crate::interact::ActionKind::Visit { lot, activity: 0 }, false));
        }
        *done = true;
        return;
    }
    // "Join <career>": apply at the computer.
    if let Some(career) = name.strip_prefix("Join ") {
        let track = crate::careers::careers().iter().position(|c| c.name.eq_ignore_ascii_case(career));
        let computer = objects.iter().find(|(_, o)| matches!(o.kind, crate::interact::ObjectKind::Computer)).map(|(e, _)| e);
        if let (Some(track), Some(target)) = (track, computer) {
            q.0.clear();
            q.push_player(crate::interact::Action::new(name.clone(), crate::interact::ActionKind::JoinCareer { target, track }, false));
        }
        *done = true;
        return;
    }
    // "Teleport": off from the Teleporter to the first lot there is to visit.
    if name == "Teleport" {
        let pad = objects.iter().find(|(_, o)| o.kind == crate::interact::ObjectKind::Teleporter).map(|(e, _)| e);
        let lot = (0..world.data.lots.len()).find(|&l| crate::visit::visitable(&world.data, l));
        if let (Some(pad), Some(lot)) = (pad, lot) {
            info!("teleport test: to {}", crate::visit::place_name(&world.data, lot));
            q.0.clear();
            q.push_player(crate::interact::Action::new("Teleport", crate::interact::ActionKind::Teleport { pad, lot }, false));
            *done = true;
        }
        return;
    }
    // ("Paint: Large Canvas": on that canvas.)
    let canvas = name.strip_prefix("Paint: ").and_then(|c| crate::paintings::CANVASES.iter().position(|x| x.eq_ignore_ascii_case(c)));
    let def_name = if canvas.is_some() { "Paint" } else { name.as_str() };
    // (The nearest that offers it: one placed for the test before the lot's own.)
    let here = sel_tf.single().map_or(Vec3::ZERO, |t| t.translation);
    let mut offering: Vec<(Entity, &crate::interact::GameObject)> = objects.iter().collect();
    offering.sort_by(|a, b| {
        let d = |e: Entity| tfs.get(e).map_or(f32::MAX, |t| t.translation().distance(here));
        d(a.0).total_cmp(&d(b.0))
    });
    for (e, o) in offering {
        if let Some(i) = crate::interact::interactions_for(o.kind).iter().position(|d| d.name.eq_ignore_ascii_case(def_name)) {
            q.0.clear();
            let mut action = crate::interact::Action::new(name.clone(), crate::interact::ActionKind::Object { target: e, def: i }, false);
            action.canvas_choice = canvas.map(|c| c as u8);
            q.push_player(action);
            info!("--do {name}: queued on {e:?}");
            *done = true;
            return;
        }
    }
    debug!("--do {name}: nothing offers it yet");
}

/// `--ui-flow <dir>`: clicks through the real menus (world → household → lot → move in),
/// saving a screenshot of each screen, then exits after a while in live mode.
#[allow(clippy::too_many_arguments)]
/// CAS actions asked for as the game's panels ask (no buttons of their own to press).
fn ask_cas(commands: &mut Commands, actions: &[crate::home::CasAction]) {
    let actions = actions.to_vec();
    commands.queue(move |w: &mut World| {
        for a in actions {
            w.write_message(crate::cas::CasActionRequest(a));
        }
    });
}

fn ui_flow(
    args: Res<AutoArgs>,
    time: Res<Time>,
    state: Res<State<AppState>>,
    play: Option<Res<State<crate::PlayMode>>>,
    mut commands: Commands,
    mut stage: Local<(u8, f32)>,
    mut menu: Query<(&mut Interaction, &crate::menu::MenuAction), (Without<crate::home::CasAction>, Without<crate::home::LotButton>, Without<crate::home::MoveInButton>)>,
    mut cas: Query<(&mut Interaction, &crate::home::CasAction), (Without<crate::home::LotButton>, Without<crate::home::MoveInButton>)>,
    mut lots: Query<(&mut Interaction, &crate::home::LotButton), Without<crate::home::MoveInButton>>,
    mut move_in: Query<&mut Interaction, With<crate::home::MoveInButton>>,
    mut exit: MessageWriter<AppExit>,
    world: Option<Res<crate::loading::CurrentWorld>>,
    (mut panel, settings, mut game_menu, mut clock): (
        ResMut<crate::options::OptionsPanel>,
        Res<crate::options::Settings>,
        ResMut<crate::options::GameMenu>,
        Option<ResMut<crate::clock::GameClock>>,
    ),
    mut buy: ResMut<crate::buy::BuyMode>,
    mut main_menu: Option<ResMut<crate::mainmenu::MainMenuUi>>,
) {
    let Some(dir) = &args.ui_flow else { return };
    let now = time.elapsed_secs();
    let since = now - stage.1;
    let shot = |commands: &mut Commands, name: &str| {
        let _ = std::fs::create_dir_all(dir);
        let path = format!("{dir}/{name}.png");
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
    };
    let advance = |stage: &mut (u8, f32)| {
        stage.0 += 1;
        stage.1 = now;
    };
    match (stage.0, state.get(), play.as_ref().map(|p| *p.get())) {
        (0, AppState::MainMenu, _) if since > 1.5 => {
            shot(&mut commands, "1_menu");
            if let Some((mut i, _)) = menu.iter_mut().find(|(_, a)| matches!(a, crate::menu::MenuAction::Options)) {
                *i = Interaction::Pressed;
            }
            *stage = (30, now);
        }
        (30, AppState::MainMenu, _) if since > 1.0 => {
            shot(&mut commands, "1a_options");
            crate::options::close_options(&mut commands, &mut panel, &settings);
            *stage = (1, now);
        }
        (1, AppState::MainMenu, _) if since > 0.5 => {
            if let Some((mut i, _)) = menu.iter_mut().find(|(_, a)| matches!(a, crate::menu::MenuAction::PlayWorld(0))) {
                *i = Interaction::Pressed;
                advance(&mut stage);
            } else if let Some(m) = main_menu.as_deref_mut() {
                // (The game's own menu: the first town chosen, then its Play Now.)
                crate::mainmenu::choose_world(m, 0);
            } else {
                advance(&mut stage);
            }
        }
        (2, AppState::CreateHousehold, _) if since > 1.5 => {
            shot(&mut commands, "2_household");
            *stage = (40, now);
        }
        // Body shape: five steps heavier, a picture, ten steps thinner, another.
        (40..=44, AppState::CreateHousehold, _) if since > 0.3 => {
            if let Some((mut i, _)) = cas.iter_mut().find(|(_, a)| **a == crate::home::CasAction::Weight(1)) {
                *i = Interaction::Pressed;
            } else if stage.0 == 40 {
                // (The game's Basics panel: its sliders' heaviest and darkest.)
                ask_cas(&mut commands, &[crate::home::CasAction::SetWeight(1.0), crate::home::CasAction::SetSkin(1.0)]);
            }
            advance(&mut stage);
        }
        (45, AppState::CreateHousehold, _) if since > 1.5 => {
            shot(&mut commands, "2w_heavy");
            advance(&mut stage);
        }
        (46..=55, AppState::CreateHousehold, _) if since > 0.3 => {
            if let Some((mut i, _)) = cas.iter_mut().find(|(_, a)| **a == crate::home::CasAction::Weight(-1)) {
                *i = Interaction::Pressed;
            } else if stage.0 == 46 {
                ask_cas(&mut commands, &[crate::home::CasAction::SetWeight(-1.0), crate::home::CasAction::SetSkin(0.5)]);
            }
            advance(&mut stage);
        }
        (56, AppState::CreateHousehold, _) if since > 1.5 => {
            shot(&mut commands, "2w_thin");
            // CAS_UNDO=1: the last two changes taken back (heavier again), then one put back, a
            // picture of each.
            if std::env::var("CAS_UNDO").is_ok() {
                *stage = (118, now);
                return;
            }
            if let Some((mut i, _)) = cas.iter_mut().find(|(_, a)| matches!(a, crate::home::CasAction::Tab(crate::cas::CasTab::Traits))) {
                *i = Interaction::Pressed;
            }
            *stage = (3, now);
        }
        // (A change asked for a moment after a picture: the picture is taken a frame or two on.)
        (122, AppState::CreateHousehold, _) if since > 1.0 => {
            commands.queue(|w: &mut World| {
                let k = w.resource::<crate::cas::CasSelected>().0;
                let eyes = w.resource::<crate::home::PendingHousehold>().members.get(k).map(|m| m.eyes.to_srgba());
                if let Some(c) = eyes {
                    w.insert_resource(crate::cascolour::PickColour(crate::cascolour::PickFor::Eyes, [c.red, c.green, c.blue]));
                }
            });
            *stage = (123, now);
        }
        (123, AppState::CreateHousehold, _) if since > 2.0 => {
            shot(&mut commands, "2e_eye_picker");
            *stage = (124, now);
        }
        (124, AppState::CreateHousehold, _) if since > 1.0 => {
            ask_cas(&mut commands, &[crate::home::CasAction::Tab(crate::cas::CasTab::Face), crate::home::CasAction::EyeRgb([0.95, 0.2, 0.7])]);
            *stage = (125, now);
        }
        (125, AppState::CreateHousehold, _) if since > 3.0 => {
            shot(&mut commands, "2e_eye_pink");
            *stage = (127, now);
        }
        (127, AppState::CreateHousehold, _) if since > 1.0 => {
            // (Accept: the dialog's button 0x31.)
            commands.queue(|w: &mut World| {
                let mut q = w.query_filtered::<(&crate::layout::UiWin, &mut Interaction), With<crate::layout::UiButton>>();
                for (win, mut i) in q.iter_mut(w) {
                    if win.0 == 0x31 {
                        *i = Interaction::Pressed;
                    }
                }
            });
            *stage = (126, now);
        }
        (126, AppState::CreateHousehold, _) if since > 1.5 => {
            shot(&mut commands, "2e_eye_accepted");
            *stage = (128, now);
        }
        // (Then the hair's picker: blue hair, green eyebrows.)
        (128, AppState::CreateHousehold, _) if since > 1.0 => {
            commands.queue(|w: &mut World| {
                let k = w.resource::<crate::cas::CasSelected>().0;
                let hair = w.resource::<crate::home::PendingHousehold>().members.get(k).map(|m| m.hair.to_srgba());
                if let Some(c) = hair {
                    w.insert_resource(crate::cascolour::PickColour(crate::cascolour::PickFor::Hair, [c.red, c.green, c.blue]));
                }
            });
            *stage = (129, now);
        }
        (129, AppState::CreateHousehold, _) if since > 2.0 => {
            shot(&mut commands, "2e_hair_picker");
            *stage = (130, now);
        }
        (130, AppState::CreateHousehold, _) if since > 1.0 => {
            ask_cas(&mut commands, &[crate::home::CasAction::HairRgb([0.15, 0.3, 0.9]), crate::home::CasAction::BrowRgb([0.1, 0.8, 0.2])]);
            *stage = (131, now);
        }
        (131, AppState::CreateHousehold, _) if since > 3.0 => {
            shot(&mut commands, "2e_hair_blue");
            *stage = (132, now);
        }
        (132, AppState::CreateHousehold, _) if since > 1.0 => {
            commands.queue(|w: &mut World| {
                let mut q = w.query_filtered::<(&crate::layout::UiWin, &mut Interaction), With<crate::layout::UiButton>>();
                for (win, mut i) in q.iter_mut(w) {
                    if win.0 == 0x31 {
                        *i = Interaction::Pressed;
                    }
                }
            });
            *stage = (133, now);
        }
        (133, AppState::CreateHousehold, _) if since > 1.5 => {
            if let Some((mut i, _)) = cas.iter_mut().find(|(_, a)| matches!(a, crate::home::CasAction::Tab(crate::cas::CasTab::Traits))) {
                *i = Interaction::Pressed;
            }
            *stage = (3, now);
        }
        (118, AppState::CreateHousehold, _) if since > 1.0 => {
            ask_cas(&mut commands, &[crate::home::CasAction::Undo, crate::home::CasAction::Undo]);
            *stage = (120, now);
        }
        (120, AppState::CreateHousehold, _) if since > 4.0 => {
            shot(&mut commands, "2u_undone");
            *stage = (119, now);
        }
        (119, AppState::CreateHousehold, _) if since > 1.0 => {
            ask_cas(&mut commands, &[crate::home::CasAction::Redo]);
            *stage = (121, now);
        }
        (121, AppState::CreateHousehold, _) if since > 4.0 => {
            shot(&mut commands, "2u_redone");
            // CAS_EYE_PICK=1: the eyes' colour picker, a colour of their own given, Accept.
            if std::env::var("CAS_EYE_PICK").is_ok() {
                *stage = (122, now);
                return;
            }
            if let Some((mut i, _)) = cas.iter_mut().find(|(_, a)| matches!(a, crate::home::CasAction::Tab(crate::cas::CasTab::Traits))) {
                *i = Interaction::Pressed;
            }
            *stage = (3, now);
        }
        (3, AppState::CreateHousehold, _) if since > 1.0 => {
            shot(&mut commands, "2a_traits");
            // Pick the second lifetime wish on offer.
            if let Some((mut i, _)) = cas.iter_mut().filter(|(_, a)| matches!(a, crate::home::CasAction::LifetimeWish(_))).nth(1) {
                *i = Interaction::Pressed;
            } else {
                // (The game's character panel: a wish as its slots ask.)
                ask_cas(&mut commands, &[crate::home::CasAction::LifetimeWish(3)]);
            }
            *stage = (69, now);
        }
        (69, AppState::CreateHousehold, _) if since > 1.0 => {
            shot(&mut commands, "2b_lifetime_wish");
            *stage = (204, now);
        }
        // The traits picker, then the favourites (the game's character panel's).
        (204, AppState::CreateHousehold, _) if since > 0.5 => {
            crate::caschar::TEST_STEP.store(1, std::sync::atomic::Ordering::Relaxed);
            *stage = (202, now);
        }
        (202, AppState::CreateHousehold, _) if since > 1.5 => {
            shot(&mut commands, "2p_traits_picker");
            *stage = (205, now);
        }
        (205, AppState::CreateHousehold, _) if since > 0.5 => {
            crate::caschar::TEST_STEP.store(2, std::sync::atomic::Ordering::Relaxed);
            *stage = (203, now);
        }
        (203, AppState::CreateHousehold, _) if since > 1.5 => {
            shot(&mut commands, "2v_favorites");
            *stage = (206, now);
        }
        (206, AppState::CreateHousehold, _) if since > 0.5 => {
            crate::caschar::TEST_STEP.store(3, std::sync::atomic::Ordering::Relaxed);
            *stage = (68, now);
        }
        (68, AppState::CreateHousehold, _) if since > 0.5 => {
            if let Some((mut i, _)) = cas.iter_mut().find(|(_, a)| matches!(a, crate::home::CasAction::Tab(crate::cas::CasTab::Hair))) {
                *i = Interaction::Pressed;
            }
            *stage = (65, now);
        }
        (65, AppState::CreateHousehold, _) if since > 1.5 => {
            shot(&mut commands, "2h_hair");
            // (Another style and colour, as the game's hair panel's cells ask.)
            ask_cas(&mut commands, &[crate::home::CasAction::PickPart(s3formats::sim::CT_HAIR, 4), crate::home::CasAction::HairColor(0)]);
            *stage = (200, now);
        }
        (200, AppState::CreateHousehold, _) if since > 2.0 => {
            shot(&mut commands, "2h_hair_picked");
            // (The Hats tab, and a hat on.)
            crate::cashair::TEST_HATS.store(true, std::sync::atomic::Ordering::Relaxed);
            ask_cas(&mut commands, &[crate::home::CasAction::PickHat(2)]);
            *stage = (250, now);
        }
        (250, AppState::CreateHousehold, _) if since > 2.5 => {
            shot(&mut commands, "2h_hats");
            // (The eyebrows, and another style.)
            crate::casbrows::OPEN.store(true, std::sync::atomic::Ordering::Relaxed);
            ask_cas(&mut commands, &[crate::home::CasAction::PickPart(s3formats::sim::CT_EYEBROW, 2)]);
            *stage = (253, now);
        }
        (253, AppState::CreateHousehold, _) if since > 2.5 => {
            shot(&mut commands, "2h_brows");
            *stage = (254, now);
        }
        (254, AppState::CreateHousehold, _) if since > 0.5 => {
            crate::casbrows::OPEN.store(false, std::sync::atomic::Ordering::Relaxed);
            *stage = (67, now);
        }
        (67, AppState::CreateHousehold, _) if since > 0.5 => {
            if let Some((mut i, _)) = cas.iter_mut().find(|(_, a)| matches!(a, crate::home::CasAction::Tab(crate::cas::CasTab::Tops))) {
                *i = Interaction::Pressed;
            }
            *stage = (66, now);
        }
        (66, AppState::CreateHousehold, _) if since > 1.5 => {
            shot(&mut commands, "2t_tops");
            // (The second top in its second colourway, as the game's clothing rows ask.)
            ask_cas(&mut commands, &[crate::home::CasAction::WearDesign(s3formats::sim::CT_TOP, 1, 1)]);
            *stage = (201, now);
        }
        (201, AppState::CreateHousehold, _) if since > 2.0 => {
            shot(&mut commands, "2t_tops_picked");
            crate::casclothing::TEST_ACCESSORIES.store(true, std::sync::atomic::Ordering::Relaxed);
            *stage = (218, now);
        }
        (218, AppState::CreateHousehold, _) if since > 1.5 => {
            shot(&mut commands, "2t_accessories");
            *stage = (90, now);
        }
        // The outfit worn, in another of its colourways (on the tab of what's worn).
        (90, AppState::CreateHousehold, _) if since > 0.5 => {
            if !cas.iter().any(|(_, a)| matches!(a, crate::home::CasAction::Colourway(_)))
                && let Some((mut i, _)) = cas.iter_mut().find(|(_, a)| matches!(a, crate::home::CasAction::Tab(crate::cas::CasTab::Outfits)))
            {
                *i = Interaction::Pressed;
            }
            *stage = (92, now);
        }
        (92, AppState::CreateHousehold, _) if since > 1.5 => {
            shot(&mut commands, "2c_colours");
            if let Some((mut i, _)) = cas.iter_mut().find(|(_, a)| matches!(a, crate::home::CasAction::Colourway(n) if *n > 0)) {
                *i = Interaction::Pressed;
            } else {
                // (The game's clothing rows: the worn item's second colourway.)
                ask_cas(&mut commands, &[crate::home::CasAction::Colourway(1)]);
            }
            *stage = (91, now);
        }
        (91, AppState::CreateHousehold, _) if since > 2.0 => {
            shot(&mut commands, "2c_colourway");
            if crate::casstyle::STYLE_UP.load(std::sync::atomic::Ordering::Relaxed) {
                // (The game's Create a Style, on the top worn.)
                ask_cas(&mut commands, &[crate::home::CasAction::Tab(crate::cas::CasTab::Tops), crate::home::CasAction::Styling]);
            } else if let Some((mut i, _)) = cas.iter_mut().find(|(_, a)| **a == crate::home::CasAction::Styling) {
                *i = Interaction::Pressed;
            }
            *stage = (93, now);
        }
        // Create a Style: the first channel red.
        (93, AppState::CreateHousehold, _) if since > 1.0 => {
            shot(&mut commands, "2c_style_panel");
            if let Some((mut i, _)) = cas.iter_mut().find(|(_, a)| **a == crate::home::CasAction::StyleColour(0, 6)) {
                *i = Interaction::Pressed;
            } else {
                // (The game's Create a Style: the first channel red, as its palette asks.)
                ask_cas(&mut commands, &[crate::home::CasAction::StyleRgb(0, crate::style::PALETTE[6])]);
            }
            *stage = (94, now);
        }
        (94, AppState::CreateHousehold, _) if since > 5.0 => {
            shot(&mut commands, "2c_styled");
            // (Kept: Create a Style closed with OK.)
            if crate::casstyle::STYLE_UP.load(std::sync::atomic::Ordering::Relaxed) {
                ask_cas(&mut commands, &[crate::home::CasAction::Styling]);
            }
            *stage = (86, now);
        }
        // Dressing the formal wear: its tops, and the third of them worn.
        (86, AppState::CreateHousehold, _) if since > 1.0 => {
            if let Some((mut i, _)) = cas.iter_mut().find(|(_, a)| **a == crate::home::CasAction::Wear(1)) {
                *i = Interaction::Pressed;
            }
            *stage = (80, now);
        }
        (80, AppState::CreateHousehold, _) if since > 1.5 => {
            if let Some((mut i, _)) = cas.iter_mut().find(|(_, a)| **a == crate::home::CasAction::Pick(2)) {
                *i = Interaction::Pressed;
            }
            *stage = (81, now);
        }
        (81, AppState::CreateHousehold, _) if since > 1.5 => {
            shot(&mut commands, "2f_formal");
            *stage = (84, now);
        }
        (84, AppState::CreateHousehold, _) if since > 1.0 => {
            if let Some((mut i, _)) = cas.iter_mut().find(|(_, a)| **a == crate::home::CasAction::Wear(4)) {
                *i = Interaction::Pressed;
            }
            *stage = (82, now);
        }
        (82, AppState::CreateHousehold, _) if since > 1.5 => {
            shot(&mut commands, "2s_swimwear");
            *stage = (85, now);
        }
        (85, AppState::CreateHousehold, _) if since > 1.0 => {
            if let Some((mut i, _)) = cas.iter_mut().find(|(_, a)| **a == crate::home::CasAction::Wear(0)) {
                *i = Interaction::Pressed;
            }
            *stage = (83, now);
        }
        (83, AppState::CreateHousehold, _) if since > 0.8 => {
            // The second Sim's face: a beard, glasses and green eyes.
            if let Some((mut i, _)) = cas.iter_mut().find(|(_, a)| matches!(a, crate::home::CasAction::Select(1))) {
                *i = Interaction::Pressed;
            }
            *stage = (59, now);
        }
        (59, AppState::CreateHousehold, _) if since > 0.8 => {
            if let Some((mut i, _)) = cas.iter_mut().find(|(_, a)| matches!(a, crate::home::CasAction::Tab(crate::cas::CasTab::Face))) {
                *i = Interaction::Pressed;
            }
            *stage = (64, now);
        }
        (64, AppState::CreateHousehold, _) if since > 1.0 => {
            if let Some((mut i, _)) = cas.iter_mut().find(|(_, a)| matches!(a, crate::home::CasAction::FacePart(16, 3))) {
                *i = Interaction::Pressed;
            }
            *stage = (63, now);
        }
        (63, AppState::CreateHousehold, _) if since > 1.0 => {
            if let Some((mut i, _)) = cas.iter_mut().find(|(_, a)| matches!(a, crate::home::CasAction::FacePart(12, 2))) {
                *i = Interaction::Pressed;
            }
            *stage = (58, now);
        }
        (58, AppState::CreateHousehold, _) if since > 1.0 => {
            if let Some((mut i, _)) = cas.iter_mut().find(|(_, a)| matches!(a, crate::home::CasAction::EyeColor(3))) {
                *i = Interaction::Pressed;
            } else {
                // (The game's face panels: the eyes, as their colour swatches ask; eyeliner and
                // blush on.)
                ask_cas(&mut commands, &[crate::home::CasAction::FaceArea(1), crate::home::CasAction::EyeColor(3), crate::home::CasAction::FacePart(s3formats::sim::CT_EYELINER, 1), crate::home::CasAction::FacePart(s3formats::sim::CT_BLUSH, 1)]);
                // (Freckles and a mole; and chest, stomach and calf hair.)
                ask_cas(&mut commands, &[crate::home::CasAction::FacePart(s3formats::sim::CT_FRECKLES, 0), crate::home::CasAction::FacePart(s3formats::sim::CT_MOLES, 0)]);
                ask_cas(&mut commands, &[crate::home::CasAction::FacePart(39, 0), crate::home::CasAction::FacePart(40, 0), crate::home::CasAction::FacePart(45, 0)]);
            }
            *stage = (62, now);
        }
        (62, AppState::CreateHousehold, _) if since > 2.0 => {
            shot(&mut commands, "2f_face");
            *stage = (95, now);
        }
        // Sculpting the face: a wider jaw, a preset nose (the nose's eighth), then a bigger nose,
        // a slider step a moment.
        (95..=99, AppState::CreateHousehold, _) if since > 0.4 => {
            let nose = |n: usize| crate::simbody::face_presets().and_then(|a| a.presets.iter().enumerate().filter(|(_, p)| p.region == s3bake::gamedata::FACE_NOSE).nth(n)).map_or(0, |(i, _)| i as u16);
            let want = match stage.0 {
                95 => crate::home::CasAction::FaceSlider(0, 1),
                96 => crate::home::CasAction::FacePreset(2, nose(7)),
                97 => crate::home::CasAction::FaceArea(2),
                _ => crate::home::CasAction::FaceSlider(10, 1),
            };
            if let Some((mut i, _)) = cas.iter_mut().find(|(_, a)| **a == want) {
                *i = Interaction::Pressed;
            } else {
                ask_cas(&mut commands, &[want]);
            }
            *stage = (stage.0 + 1, now);
        }
        (100, AppState::CreateHousehold, _) if since > 2.0 => {
            shot(&mut commands, "2g_sculpted");
            *stage = (103, now);
        }
        (103, AppState::CreateHousehold, _) if since > 0.5 => {
            // (A preset nose: the nose's first but one preset of the game's.)
            let nose = crate::simbody::face_presets().and_then(|a| a.presets.iter().enumerate().filter(|(_, p)| p.region == s3bake::gamedata::FACE_NOSE).nth(1)).map(|(i, _)| i as u16);
            if let Some(p) = nose {
                ask_cas(&mut commands, &[crate::home::CasAction::FacePreset(2, p)]);
            }
            *stage = (101, now);
        }
        (101, AppState::CreateHousehold, _) if since > 2.0 => {
            shot(&mut commands, "2g_preset");
            *stage = (102, now);
        }
        (102, AppState::CreateHousehold, _) if since > 0.5 => {
            // (A child of the two, in the game's genetics screen.)
            crate::casgenetics::OPEN.store(true, std::sync::atomic::Ordering::Relaxed);
            *stage = (230, now);
        }
        (230, AppState::CreateHousehold, _) if since > 1.5 => {
            shot(&mut commands, "2u_genetics");
            *stage = (232, now);
        }
        (232, AppState::CreateHousehold, _) if since > 0.5 => {
            crate::casgenetics::TEST_CHILD.store(true, std::sync::atomic::Ordering::Relaxed);
            *stage = (231, now);
        }
        (231, AppState::CreateHousehold, _) if since > 3.0 => {
            shot(&mut commands, "2u_child");
            *stage = (233, now);
        }
        (233, AppState::CreateHousehold, _) if since > 0.5 => {
            // (The game's family screen, as Accept puts it up for a household.)
            crate::casfamily::OPEN.store(true, std::sync::atomic::Ordering::Relaxed);
            *stage = (207, now);
        }
        (207, AppState::CreateHousehold, _) if since > 1.5 => {
            shot(&mut commands, "2r_relationships");
            *stage = (209, now);
        }
        (209, AppState::CreateHousehold, _) if since > 0.5 => {
            crate::casfamily::TEST_DIALOG.store(true, std::sync::atomic::Ordering::Relaxed);
            *stage = (208, now);
        }
        (208, AppState::CreateHousehold, _) if since > 1.5 => {
            shot(&mut commands, "2r_add_relationship");
            // With --family, browse the town's families first.
            let want = if args.family.is_some() { crate::home::CasAction::Families } else { crate::home::CasAction::Done };
            if let Some((mut i, _)) = cas.iter_mut().find(|(_, a)| **a == want) {
                *i = Interaction::Pressed;
            } else {
                ask_cas(&mut commands, &[want]);
            }
            if args.family.is_some() {
                *stage = (20, now);
            } else {
                *stage = (4, now);
            }
        }
        (20, AppState::CreateHousehold, _) if since > 1.0 => {
            shot(&mut commands, "2b_families");
            if let Some((mut i, _)) = cas.iter_mut().find(|(_, a)| matches!(a, crate::home::CasAction::Family(0))) {
                *i = Interaction::Pressed;
            }
            advance(&mut stage);
        }
        (21, AppState::CreateHousehold, _) if since > 2.0 => {
            shot(&mut commands, "2c_family");
            if let Some((mut i, _)) = cas.iter_mut().find(|(_, a)| matches!(a, crate::home::CasAction::Done)) {
                *i = Interaction::Pressed;
            }
            *stage = (4, now);
        }
        // A town family moves straight into their home.
        (5, AppState::InGame, Some(crate::PlayMode::Live)) => *stage = (7, now),
        (4, AppState::Loading, _) if since > 1.0 => {
            shot(&mut commands, "3_loading");
            advance(&mut stage);
        }
        (4, AppState::InGame, _) => advance(&mut stage),
        (5, AppState::InGame, Some(crate::PlayMode::ChooseLot)) if since > 3.0 => {
            shot(&mut commands, "4_choose_lot");
            // The first furnished house, as a player would pick from the top of the list.
            let house = world.as_ref().and_then(|w| lots.iter().map(|(_, b)| b.0).filter(|i| w.data.buildings.get(i).is_some_and(|b| b.is_furnished())).min());
            if let (Some(h), Some(w)) = (house, world.as_ref())
                && let Some(l) = w.data.lots.get(h)
            {
                info!("ui flow lot {h}: {:016X} {} {:?}", l.id, l.internal_name, l.string_keys);
            }
            // (In the game's play flow: a house they can afford, from the bin of homes.)
            if crate::playflow::GAME_FLOW.load(std::sync::atomic::Ordering::Relaxed) {
                *stage = (242, now);
                return;
            } else if let Some((mut i, _)) = lots.iter_mut().find(|(_, b)| house.is_none_or(|h| b.0 == h)) {
                *i = Interaction::Pressed;
            }
            advance(&mut stage);
        }
        (6, AppState::InGame, Some(crate::PlayMode::ChooseLot)) if since > 2.0 => {
            shot(&mut commands, "5_lot_selected");
            // (The game's purchase dialog: Purchase, then Play.)
            if crate::playflow::GAME_FLOW.load(std::sync::atomic::Ordering::Relaxed) {
                *stage = (240, now);
                return;
            }
            if let Ok(mut i) = move_in.single_mut() {
                *i = Interaction::Pressed;
            }
            advance(&mut stage);
        }
        // (Bought, given up, bought again; then Play. PLAYFLOW_BACK: given up, then back to CAS.)
        (242, AppState::InGame, Some(crate::PlayMode::ChooseLot)) if since > 0.5 => {
            commands.queue(crate::playflow::test_pick);
            *stage = (6, now);
        }
        (240, AppState::InGame, Some(crate::PlayMode::ChooseLot)) if since > 0.5 => {
            commands.queue(|w: &mut World| crate::playflow::press(w, crate::playflow::Press::Purchase));
            *stage = (95, now);
        }
        (95, AppState::InGame, Some(crate::PlayMode::ChooseLot)) if since > 1.5 => {
            shot(&mut commands, "5b_purchased");
            *stage = (241, now);
        }
        (241, AppState::InGame, Some(crate::PlayMode::ChooseLot)) if since > 0.5 => {
            commands.queue(|w: &mut World| crate::playflow::press(w, crate::playflow::Press::Cancel));
            *stage = (96, now);
        }
        (96, AppState::InGame, Some(crate::PlayMode::ChooseLot)) if since > 1.0 => {
            shot(&mut commands, "5c_unbought");
            if std::env::var("PLAYFLOW_BACK").is_ok() {
                commands.queue(|w: &mut World| crate::playflow::press(w, crate::playflow::Press::Cancel));
                *stage = (251, now);
                return;
            }
            commands.queue(crate::playflow::test_pick);
            *stage = (97, now);
        }
        (97, AppState::InGame, Some(crate::PlayMode::ChooseLot)) if since > 1.0 => {
            commands.queue(|w: &mut World| crate::playflow::press(w, crate::playflow::Press::Purchase));
            *stage = (98, now);
        }
        (98, AppState::InGame, Some(crate::PlayMode::ChooseLot)) if since > 1.0 => {
            commands.queue(|w: &mut World| crate::playflow::press(w, crate::playflow::Press::Play));
            *stage = (7, now);
        }
        (251, AppState::CreateHousehold, _) if since > 4.0 => {
            shot(&mut commands, "5d_back_to_cas");
            *stage = (252, now);
        }
        (252, AppState::CreateHousehold, _) if since > 1.0 => {
            exit.write(AppExit::Success);
        }
        (7, AppState::InGame, Some(crate::PlayMode::Live)) if since > 10.0 => {
            shot(&mut commands, "6_live");
            advance(&mut stage);
        }
        (8, AppState::InGame, _) if since > 1.0 => {
            buy.show(0);
            *stage = (63, now);
        }
        (63, AppState::InGame, _) if since > 1.5 => {
            shot(&mut commands, "6a_buy");
            *stage = (64, now);
        }
        (64, AppState::InGame, _) if since > 0.5 => {
            buy.show(crate::buy::WALLPAPER_TAB);
            *stage = (60, now);
        }
        (60, AppState::InGame, _) if since > 1.5 => {
            shot(&mut commands, "6b_wallpaper");
            *stage = (61, now);
        }
        (61, AppState::InGame, _) if since > 0.5 => {
            buy.show(0);
            buy.active = false;
            *stage = (62, now);
        }
        (62, AppState::InGame, _) if since > 1.0 => {
            crate::options::toggle_game_menu(&mut commands, &mut game_menu, clock.as_deref_mut());
            *stage = (9, now);
        }
        (9, AppState::InGame, _) if since > 1.0 => {
            shot(&mut commands, "7_game_menu");
            advance(&mut stage);
        }
        (10, AppState::InGame, _) if since > 1.0 => {
            crate::options::open_options(&mut commands, &mut panel, &settings);
            advance(&mut stage);
        }
        (11, AppState::InGame, _) if since > 1.0 => {
            shot(&mut commands, "8_options_in_game");
            crate::options::close_options(&mut commands, &mut panel, &settings);
            crate::options::toggle_game_menu(&mut commands, &mut game_menu, clock.as_deref_mut());
            advance(&mut stage);
        }
        (12, _, _) if since > 2.0 => {
            exit.write(AppExit::Success);
        }
        _ => {}
    }
}

fn auto_speed(mut commands: Commands, args: Res<AutoArgs>, mut clock: ResMut<crate::clock::GameClock>, mut done: Local<(bool, bool)>, pending: Option<Res<crate::save::PendingLoad>>, live: Option<Res<State<crate::PlayMode>>>) {
    if !done.0 {
        done.0 = true;
        if let Some(s) = args.speed {
            clock.speed = s.min(3);
            // (Left on its own, the game answers its own questions and turns opportunities
            // down, rather than standing still waiting for an answer; KEEP_DIALOGS=1, they're
            // left up to be seen.)
            let opp = args.action.as_deref().is_some_and(|a| a.starts_with("Opp"));
            if std::env::var("KEEP_DIALOGS").is_err() {
                commands.insert_resource(crate::dialog::AutoAnswer(0));
            }
            if !opp {
                commands.insert_resource(crate::opportunities::AutoDecline);
            }
        }
    }
    // The hour of the day (on the save's own day, once a saved game has loaded).
    if !done.1 && pending.is_none() && live.is_some_and(|s| *s.get() == crate::PlayMode::Live) {
        done.1 = true;
        if let Some(h) = args.hour {
            clock.minutes = (clock.minutes / 1440.0).floor() * 1440.0 + h * 60.0;
        }
    }
}

/// `--view-level <n>` once, or `--view-level 0`: keep viewing the selected Sim's floor.
/// `--view-level basement`.
const BASEMENT_VIEW: u8 = 254;

fn auto_view_level(
    args: Res<AutoArgs>,
    building: Option<ResMut<crate::building::ActiveBuilding>>,
    mut done: Local<bool>,
    sel: Query<&crate::nav::Floor, With<crate::sim::Selected>>,
) {
    match (args.view_level, building) {
        (Some(0), Some(mut b)) => {
            if let Ok(f) = sel.single() {
                let l = f.0.clamp(1, b.top_level);
                if b.view_level != l {
                    b.view_level = l;
                }
            }
        }
        (Some(l), Some(mut b)) if !*done => {
            b.view_level = if l == BASEMENT_VIEW { b.data.lowest_storey() } else { l.clamp(1, b.top_level) };
            // (The basement's, once there's one: one dug by the test comes later.)
            *done = l != BASEMENT_VIEW || b.view_level == 0;
        }
        _ => {}
    }
}

/// `--save-at <secs>`: the game saved then (SAVE_AS=1: as a new game, in a file of its own).
fn auto_save(
    args: Res<AutoArgs>,
    time: Res<Time>,
    mut since: Local<Option<f32>>,
    mut done: Local<bool>,
    mut w: MessageWriter<crate::save::SaveRequest>,
    mut save_as: MessageWriter<crate::save::SaveAsRequest>,
) {
    let Some(at) = args.save_at else { return };
    let start = *since.get_or_insert(time.elapsed_secs());
    if !*done && time.elapsed_secs() - start >= at {
        *done = true;
        if std::env::var("SAVE_AS").is_ok() {
            save_as.write(crate::save::SaveAsRequest);
        } else {
            crate::save::request_save(&mut w);
        }
    }
}

/// SWITCH_EVERY=<secs>: the household is changed (as by the pause menu's Change Household) that
/// long after each one moves in, ANSWER=<n> choosing which; SWITCH_SAVE=1 saves a few seconds
/// after each one moves in; CAM_LOT=<lot name part> looks at that lot once each has moved in.
fn auto_switch(
    time: Res<Time>,
    household: Option<Res<crate::interact::Household>>,
    mut since: Local<Option<(String, f32, bool, bool)>>,
    mut ask: MessageWriter<crate::household::ChooseHousehold>,
    mut save: MessageWriter<crate::save::SaveRequest>,
    (world, mut cams): (Res<crate::loading::CurrentWorld>, Query<&mut crate::camera::SimsCamera>),
) {
    let Some(every) = std::env::var("SWITCH_EVERY").ok().and_then(|v| v.parse::<f32>().ok()) else { return };
    let Some(h) = household else { return };
    if since.as_ref().is_none_or(|s| s.0 != h.name) {
        *since = Some((h.name.clone(), time.elapsed_secs(), false, false));
    }
    if let Ok(want) = std::env::var("CAM_LOT")
        && since.as_ref().is_some_and(|s| time.elapsed_secs() - s.1 > 3.0 && time.elapsed_secs() - s.1 < 3.5)
        && let Some(i) = world.data.lots.iter().position(|l| l.internal_name.to_ascii_lowercase().contains(&want.to_ascii_lowercase()))
        && let Ok(mut c) = cams.single_mut()
    {
        c.look_at(crate::home::lot_center(&world.data.lots[i]));
        c.distance = 34.0;
        c.pitch = 0.7;
    }
    let Some((_, t0, saved, asked)) = since.as_mut() else { return };
    let t = time.elapsed_secs() - *t0;
    if !*saved && t > 8.0 && std::env::var("SWITCH_SAVE").is_ok() {
        *saved = true;
        info!("autotest: saving the {} household", h.name);
        save.write(crate::save::SaveRequest);
    }
    if !*asked && t > every {
        *asked = true;
        info!("autotest: changing household from the {} household", h.name);
        ask.write(crate::household::ChooseHousehold);
    }
}

fn auto_load(args: Res<AutoArgs>, worlds: Res<WorldList>, mut commands: Commands, mut next: ResMut<NextState<AppState>>, mut done: Local<bool>) {
    let Some(n) = args.load else { return };
    if *done {
        return;
    }
    *done = true;
    if let Some((p, g)) = crate::save::list_saves().into_iter().nth(n)
        && crate::save::begin_load(&mut commands, &worlds, g, Some(p))
    {
        next.set(AppState::Loading);
    }
}

/// LAYOUT_TREE=<name,name...>: the game's interface layouts' windows logged, as a tree (each
/// window's class, id, area, place and words: for laying out a dialog from one).
fn layout_tree(ui: Option<Res<crate::layout::UiAssets>>, mut done: Local<bool>) {
    let (Ok(v), Some(ui)) = (std::env::var("LAYOUT_TREE"), ui) else { return };
    if *done {
        return;
    }
    *done = true;
    fn walk(w: &s3bake::ui::UiWindow, depth: usize, out: &mut String) {
        out.push_str(&format!(
            "{}{} {:#010x} [{:.0} {:.0} {:.0} {:.0}] {:?} flags {:#x}{}{}
",
            "  ".repeat(depth),
            w.cls,
            w.id,
            w.area[0],
            w.area[1],
            w.area[2],
            w.area[3],
            w.place,
            w.flags,
            if w.caption.is_empty() { String::new() } else { format!(" \"{}\"", w.caption) },
            w.grid.map_or(String::new(), |g| format!(" grid {:?}x{} {:?}", g.cell, g.columns, g.rows)),
        ));
        for c in &w.children {
            walk(c, depth + 1, out);
        }
    }
    for name in v.split(',') {
        let mut out = String::new();
        match ui.layout(name.trim()) {
            Some(w) => walk(w, 0, &mut out),
            None => out.push_str("(none)"),
        }
        info!("LAYOUT_TREE {name}:
{out}");
    }
}

/// SHOW_LAYOUTS=<name,name...>: the game's interface layouts put on screen as they are (to see
/// the layout engine draw them).
fn show_layouts(
    mut commands: Commands,
    ui: Option<ResMut<crate::layout::UiAssets>>,
    (mut images, mut fonts): (ResMut<Assets<Image>>, ResMut<Assets<Font>>),
    mut done: Local<bool>,
) {
    let (Ok(v), Some(mut ui)) = (std::env::var("SHOW_LAYOUTS"), ui) else { return };
    if *done {
        return;
    }
    *done = true;
    for name in v.split(',') {
        match ui.spawn(&mut commands, &mut images, &mut fonts, name.trim()) {
            Some(s) => {
                if let Some(r) = s.root {
                    commands.entity(r).insert((DespawnOnExit(AppState::InGame), GlobalZIndex(50)));
                }
                info!("SHOW_LAYOUTS: {name}");
            }
            None => warn!("SHOW_LAYOUTS: no layout {name}"),
        }
    }
}
