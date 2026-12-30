//! Live-mode user interface: needs panel, clock and speed, action queue, household portraits,
//! notifications, and the pie menu for interacting with the world.

use bevy::input::mouse::MouseButton;
use bevy::picking::mesh_picking::ray_cast::{MeshRayCast, MeshRayCastSettings};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use crate::camera::SimsCamera;
use crate::clock::GameClock;
use crate::interact::*;
use crate::loading::CurrentWorld;
use crate::menu::{BTN_HOVER, BTN_NORMAL, BTN_PRESS, PLUMBOB_GREEN, text};
use crate::sim::*;
use crate::{AppState, PlayMode};

pub struct HudPlugin;

/// Where screenshots go: `SIMS3_SCREENSHOTS`, or a Screenshots folder beside the saves.
pub fn screenshots_dir() -> std::path::PathBuf {
    std::env::var_os("SIMS3_SCREENSHOTS").map(std::path::PathBuf::from).unwrap_or_else(|| {
        let saves = crate::save::saves_dir();
        saves.parent().map_or_else(|| std::path::PathBuf::from("Screenshots"), |p| p.join("Screenshots"))
    })
}

/// Print Screen (or F12) takes a picture of the game, as the game's camera button does, into
/// the Screenshots folder (named for the household and the moment).
fn take_screenshot(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    household: Option<Res<Household>>,
    clock: Res<crate::clock::GameClock>,
    mut notes: ResMut<Notifications>,
    snapshot: Option<Res<crate::livehud::Snapshot>>,
) {
    let puck = snapshot.is_some();
    if puck {
        commands.remove_resource::<crate::livehud::Snapshot>();
    }
    if !(puck || keys.just_pressed(KeyCode::PrintScreen) || keys.just_pressed(KeyCode::F12)) {
        return;
    }
    let dir = screenshots_dir();
    if std::fs::create_dir_all(&dir).is_err() {
        notes.push("Couldn't make the Screenshots folder.");
        return;
    }
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let m = clock.minutes as i64;
    let who = household.as_ref().map_or("Sims", |h| h.name.as_str());
    let path = dir.join(format!("{who} - day {} {:02}{:02} - {stamp}.png", m / 1440 + 1, (m / 60) % 24, m % 60));
    commands.spawn(bevy::render::view::screenshot::Screenshot::primary_window()).observe(bevy::render::view::screenshot::save_to_disk(path.clone()));
    notes.push(format!("Screenshot saved: {}", path.display()));
}

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PieMenu>()
            .add_systems(OnEnter(PlayMode::Live), spawn_hud)
            .add_systems(Update, (floor_controls, update_moodlets_panel, phone_button, save_button, update_wishes_panel, wish_buttons, fade_help, take_screenshot).run_if(in_state(PlayMode::Live)))
            .add_systems(
                Update,
                (
                    pointer_over_ui,
                    world_click,
                    pie_buttons,
                    hud_buttons,
                    update_needs_panel,
                    update_clock_panel,
                    update_queue_panel,
                    update_members_panel,
                    update_notifications,
                    keyboard_shortcuts,
                    hud_button_visuals,
                    pie_bubble_visuals,
                    pie_portrait,
                    test_pie,
                    update_fps,
                    update_trait_icons,
                    update_skill_icons,
                )
                    .chain()
                    .run_if(in_state(PlayMode::Live)),
            );
    }
}

use crate::menu::PANEL_BG;

#[derive(Resource, Default)]
pub struct PointerOverUi(pub bool);

#[derive(Resource, Default)]
pub struct PieMenu {
    pub root: Option<Entity>,
    pub actor: Option<Entity>,
    pub options: Vec<(String, ActionKind)>,
    /// Second-level menus (social categories), opened by `PIE_SUBMENU` options.
    pub submenus: Vec<(String, Vec<(String, ActionKind)>)>,
    pub at: Vec2,
    /// What it's titled (a submenu's name: "Have Dinner").
    pub title: String,
    /// The menus a submenu was opened from (where each was, its title and options), back to
    /// which its middle goes.
    pub parents: Vec<(Vec2, String, Vec<(String, ActionKind)>)>,
    /// Where the pointer's to be put: the middle of a menu moved onto the screen.
    pub warp: Option<Vec2>,
    /// A long menu's pages, each led by "More..." to the next.
    pub pages: Vec<Vec<(String, ActionKind)>>,
    /// Which way each option lies from the middle (for picking by the pointer's direction).
    pub dirs: Vec<Vec2>,
    /// The car or bike whose menu it is: its trips taken on it.
    pub vehicle: Option<Entity>,
    /// No name under the face (an object's menu, and its submenus).
    pub nameless: bool,
    /// The place in a pool's water a menu was opened on ("Swim", "Swim Here").
    pub swim_to: Option<Vec2>,
}

/// A Sim's menu as clicking them in the world gives, there where the pointer is: the selected
/// Sim's own (their picture in the panel clicked: `livehud`), or another's (their map tag
/// clicked: `maptags`).
#[derive(Resource)]
pub struct PieFor(pub Entity);

/// The Adoption Service called (`servicesdialog`): who's to come home, asked of this Sim.
#[derive(Resource)]
pub struct AdoptChoice(pub Entity);

/// Whom to adopt, as a menu where the dialog was: a baby (only where there's a crib for it), a
/// toddler or a child, a girl or a boy.
pub fn adopt_choice(mut commands: Commands, choice: Option<Res<AdoptChoice>>, mut pie: ResMut<PieMenu>, objects: Query<&GameObject>, windows: Query<&Window, With<PrimaryWindow>>) {
    let Some(c) = choice else { return };
    commands.remove_resource::<AdoptChoice>();
    let crib = objects.iter().any(|o| o.kind == ObjectKind::Crib);
    let list: Vec<(String, ActionKind)> = [(0u8, "Baby"), (1, "Toddler"), (2, "Child")]
        .into_iter()
        .filter(|(a, _)| *a > 0 || crib)
        .flat_map(|(a, n)| [(format!("{n} Girl"), ActionKind::Adopt { age: a, female: true }), (format!("{n} Boy"), ActionKind::Adopt { age: a, female: false })])
        .collect();
    let at = windows.single().ok().map_or(Vec2::new(800.0, 450.0), |w| Vec2::new(w.width(), w.height()) * 0.5);
    pie.submenus.clear();
    pie.at = at;
    open_pie(&mut commands, &mut pie, at, "Adopt", c.0, list);
}

/// The fridge's (and microwave's) menu of snacks, as the game titles it.
const QUICK_MEAL: &str = "Have Quick Meal";
/// The fridge's menu of leftovers.
const LEFTOVERS: &str = "Eat Leftovers";
/// A stereo's menu of stations.
const CHANGE_STATION: &str = "Change to";

/// The TV's channel menu (the game's "Change to...": its middle adds the dots).
const CHANGE_CHANNEL: &str = "Change to";
/// A bed's side given to one of the household (the game's `SetBedOwnership`).
const SET_BED_OWNER: &str = "Set Bed Ownership";
/// The computer's chat with someone known (the game's `ChatSpecific`, "Chat...").
const CHAT_WITH: &str = "Chat";
/// The bookshelf's skill books' menu.
const READ_SKILL_BOOK: &str = "Read a Skill Book";
const READ_NOVEL: &str = "Read a Novel";
const GO_HERE_WITH: &str = "Go Here With";
/// The game's visitor menu: "Invite Inside" and "Ask to Leave" (`VisitSituation`'s).
const INVITE_INSIDE: &str = "Invite Inside";
const ASK_TO_LEAVE: &str = "Ask to Leave";
/// The car's (`CarOwnable`'s `VisitCommunityLot`, `VisitLot`, their `...With`, `GoShopping`).
const TO_COMMUNITY_LOT: &str = "Go to Community Lot";
const VISIT_LOT: &str = "Visit Lot";
const TO_COMMUNITY_LOT_WITH: &str = "Go to Community Lot with";
const VISIT_LOT_WITH: &str = "Visit Lot With";
const GO_SHOPPING: &str = "Go Shopping";
/// Everyone about, along.
const EVERYONE: &str = "Everyone";
/// The game's `kGoHereWithOnLotAvailableDistance`: how far from where the Sim is a place must be
/// for others to come along.
const GO_HERE_WITH_DISTANCE: f32 = 30.0;

/// A recipe as the food menus list it: with what its ingredients cost, when they do.
fn recipe_label(r: &s3bake::gamedata::RecipeInfo) -> String {
    if r.cost > 0 { format!("{} (§{})", r.name, r.cost) } else { r.name.clone() }
}

/// A recipe to cook as the food menus list it: with what's missing of its ingredients costs
/// (the game's "RecipeWithCost"); greyed when the household can't afford that, or when what it
/// needs can't be had (the game's `Food:NotEnoughMoney` and `Food:Requires`, its ingredients
/// listed).
fn cooked_option(
    data: &s3bake::GameDataBaked,
    ui: Option<&crate::layout::UiAssets>,
    r: &s3bake::gamedata::RecipeInfo,
    (cook, fridge): (Option<&crate::inventory::Inventory>, &[crate::inventory::Stack]),
    funds: Option<i64>,
    kind: ActionKind,
) -> (String, ActionKind) {
    let word = |key: &str, plain: &str| ui.and_then(|u| u.localize(key)).unwrap_or_else(|| plain.to_string());
    match crate::ingredients::plan(data, &r.ingredients, cook, fridge) {
        Some(p) => {
            let label = if p.cost > 0 { format!("{} (§{})", r.name, p.cost) } else { r.name.clone() };
            if funds.is_some_and(|f| p.cost > f) {
                (label, ActionKind::Greyed(word("Gameplay/Objects/CookingObjects/Food:NotEnoughMoney", "You can't afford this recipe.")))
            } else {
                (label, kind)
            }
        }
        None => {
            let mut why = word("Gameplay/Objects/FoodObjects/Food:Requires", "{0.String} requires:").replace("{0.String}", &r.name);
            let mut seen: Vec<&String> = Vec::new();
            for want in &r.ingredients {
                if seen.contains(&want) {
                    continue;
                }
                seen.push(want);
                let name = data.ingredients.iter().find(|i| &i.key == want).map_or(want.as_str(), |i| i.name.as_str());
                let n = r.ingredients.iter().filter(|w| *w == want).count();
                why.push('\n');
                why.push_str(name);
                if n > 1 {
                    why.push_str(&format!(" ({n})"));
                }
            }
            (r.name.clone(), ActionKind::Greyed(why))
        }
    }
}

/// The game's food menus, its fridge's and stove's: "Have Dinner" and "Serve Dinner", the
/// recipes they know for the time of day made for one or for everyone (cooked at `stove`),
/// "Serve Dessert", and "Have Quick Meal", the snacks (out of the fridge, or heated in the
/// microwave; not for children, those).
#[allow(clippy::too_many_arguments)]
fn food_menus(
    pie: &mut PieMenu,
    options: &mut Vec<(String, ActionKind)>,
    data: &s3bake::GameDataBaked,
    sim: &Sim,
    cooking: u32,
    known: Option<&crate::meals::KnownRecipes>,
    (hour, weekday): (f32, usize),
    stove: Option<ActionKind>,
    (fridge, microwave): (Option<ActionKind>, Option<ActionKind>),
    stock: (Option<&crate::inventory::Inventory>, &[crate::inventory::Stack]),
    (ui, funds): (Option<&crate::layout::UiAssets>, Option<i64>),
) {
    use s3bake::gamedata::MEAL_DESSERT;
    let (meal, word) = crate::meals::meal_time(hour, weekday);
    if let Some(cook) = stove.filter(|_| ObjectKind::Stove.usable_by(sim.age)) {
        for (title, m, one) in [(format!("Have {word}"), meal, true), (format!("Serve {word}"), meal, false), ("Serve Dessert".to_string(), MEAL_DESSERT, false)] {
            let list: Vec<(String, ActionKind)> = crate::meals::known_for(data, sim, cooking, known, m)
                .into_iter()
                .map(|r| &data.recipes[r])
                // (Desserts on their own menu.)
                .filter(|r| (m == MEAL_DESSERT || r.meals & MEAL_DESSERT == 0) && if one { r.for_one } else { r.for_group })
                .map(|r| cooked_option(data, ui, r, stock, funds, cook.clone()))
                .collect();
            if !list.is_empty() {
                options.push((format!("{title} ›"), submenu_kind(pie.submenus.len())));
                pie.submenus.push((title, list));
            }
        }
    }
    let child = sim.age == crate::sim::Age::Child;
    let list: Vec<(String, ActionKind)> = data
        .recipes
        .iter()
        .filter(|r| r.snack)
        .filter_map(|r| Some((recipe_label(r), if r.microwave { microwave.clone().filter(|_| !child)? } else { fridge.clone()? })))
        .collect();
    if !list.is_empty() {
        options.push((format!("{QUICK_MEAL} ›"), submenu_kind(pie.submenus.len())));
        pie.submenus.push((QUICK_MEAL.to_string(), list));
    }
}

/// What the Sim's in no state to do greyed (`stress`), on the menu and in its submenus, with
/// why.
fn grey_stressed(options: &mut [(String, ActionKind)], submenus: &mut [(String, Vec<(String, ActionKind)>)], objects: &Query<&GameObject>, why_not: impl Fn(([f32; 6], bool)) -> Option<String>) {
    for (_, k) in options.iter_mut().chain(submenus.iter_mut().flat_map(|s| s.1.iter_mut())) {
        if let Some(e) = crate::stress::exit_of(k, objects)
            && let Some(why) = why_not(e)
        {
            *k = ActionKind::Greyed(why);
        }
    }
}

/// A Sim's testing cheats (Shift-clicked, the game's `Cheats.AddSimCheatInteractions`): grown up
/// now, needs full, and (one not of the household) one of it.
fn cheat_options(target: Entity, member: bool) -> Vec<(String, ActionKind)> {
    let mut out = vec![
        (crate::cheats::TRIGGER_AGE.to_string(), ActionKind::Social { target, social: usize::MAX - 9 }),
        (crate::cheats::MAKE_HAPPY.to_string(), ActionKind::Social { target, social: usize::MAX - 9 }),
    ];
    if !member {
        out.push((crate::cheats::ADD_TO_FAMILY.to_string(), ActionKind::Social { target, social: usize::MAX - 9 }));
    }
    out
}

/// Marks a pie option that opens `submenus[i]` (`ActionKind::GoHere(NaN, i)`).
pub(crate) fn submenu_kind(i: usize) -> ActionKind {
    ActionKind::GoHere(Vec2::new(f32::NAN, f32::INFINITY), i as u8)
}

/// The Equestrian Center's "Enter Equestrian Competition..." (`equestrian`): its competitions,
/// each a submenu of its levels, or greyed with why not.
fn equestrian_entries(pie: &mut PieMenu, options: &mut Vec<(String, ActionKind)>, enter: String, menu: crate::equestrian::Menu) {
    match menu {
        Err(why) => options.push((enter, ActionKind::Greyed(why))),
        Ok(kinds) => {
            let mut list = Vec::new();
            for (label, levels) in kinds {
                match levels {
                    Err(why) => list.push((label, ActionKind::Greyed(why))),
                    Ok(levels) => {
                        list.push((format!("{label}... ›"), submenu_kind(pie.submenus.len())));
                        pie.submenus.push((label, levels));
                    }
                }
            }
            options.push((format!("{enter} ›"), submenu_kind(pie.submenus.len())));
            pie.submenus.push((enter, list));
        }
    }
}

fn as_submenu(k: &ActionKind) -> Option<usize> {
    match k {
        ActionKind::GoHere(p, i) if p.x.is_nan() && p.y == f32::INFINITY => Some(*i as usize),
        _ => None,
    }
}

/// Marks a long menu's "More..." option, to `pages[i]` (`ActionKind::GoHere(NaN, -inf, i)`).
fn more_kind(i: usize) -> ActionKind {
    ActionKind::GoHere(Vec2::new(f32::NAN, f32::NEG_INFINITY), i as u8)
}

fn as_more(k: &ActionKind) -> Option<usize> {
    match k {
        ActionKind::GoHere(p, i) if p.x.is_nan() && p.y == f32::NEG_INFINITY => Some(*i as usize),
        _ => None,
    }
}

/// A pie menu option (its place in `PieMenu::options`).
#[derive(Component)]
pub struct PieOption(pub usize);

#[derive(Component)]
struct NeedsName;
/// The selected Sim's moodlets (above the needs panel).
#[derive(Component)]
struct MoodletsPanel;
#[derive(Component)]
struct TraitsText;
/// Row of the selected Sim's trait icons.
#[derive(Component)]
struct TraitIcons;
/// Row of the selected Sim's skills (icon and level).
#[derive(Component)]
struct SkillIcons;
#[derive(Component)]
struct WishesPanel;
/// An offered wish button (index into `Wishes::offered`).
#[derive(Component)]
struct WishButton(usize);
/// Opens the lifetime rewards (the game's "Lifetime happiness" tab).
#[derive(Component)]
pub struct RewardsButton;
#[derive(Component)]
struct NeedsDetail;
#[derive(Component)]
struct MotiveBar(usize);
#[derive(Component)]
struct ClockText;

/// The season, the temperature and the weather, under the clock.
#[derive(Component)]
struct SeasonText;
#[derive(Component)]
struct FundsText;
#[derive(Component)]
struct SpeedButton(usize);

/// Up / down a floor of the house (+1 / -1).
#[derive(Component)]
struct FloorButton(i8);

/// Cycles the walls: up, cutaway, down (Home too).
#[derive(Component)]
struct WallButton;

#[derive(Component)]
struct WallText;

#[derive(Component)]
struct FloorText;

#[derive(Component)]
struct PhoneButton;

#[derive(Component)]
struct SaveButton;

/// The floor controls, shown only in a house with more than one floor.
#[derive(Component)]
struct FloorControls;
#[derive(Component)]
struct QueuePanel;
#[derive(Component)]
struct QueueButton(usize);
#[derive(Component)]
struct MembersPanel;
#[derive(Component)]
struct MemberButton(Entity);
#[derive(Component)]
struct NotesPanel;
#[derive(Component)]
struct HudButton;
#[derive(Component)]
pub struct FpsText;

fn update_fps(time: Res<Time>, mut avg: Local<f32>, mut q: Query<&mut Text, With<FpsText>>, (mut logged, mut shown): (Local<f32>, Local<f32>), nodes: Query<(&Node, &InheritedVisibility, Ref<Node>)>, (roots, kids): (Query<(Entity, Option<&crate::layout::UiWin>, &InheritedVisibility), (With<Node>, Without<ChildOf>)>, Query<&Children>)) {
    // (FPS_LOG=1: the frame rate in the log every few seconds, for comparing runs.)
    if std::env::var("FPS_LOG").is_ok() && time.elapsed_secs() - *logged > 3.0 && *avg > 0.0 {
        *logged = time.elapsed_secs();
        info!("fps {:.1} at {:.0}s", 1.0 / *avg, time.elapsed_secs());
        // (And how much of an interface there is to lay out: all of it, what's seen, what's put away
        // without a place kept for it, and what changed this frame.)
        let count = |f: &dyn Fn(&(&Node, &InheritedVisibility, Ref<Node>)) -> bool| nodes.iter().filter(|n| f(n)).count();
        info!("interface: {} pieces, {} seen, {} set aside, {} changed", nodes.iter().count(), count(&|n| n.1.get()), count(&|n| n.0.display == Display::None), count(&|n| n.2.is_changed()));
        // (And the windows with the most in them, by their ids in the layouts.)
        let mut sizes: Vec<(usize, u32, bool)> = roots.iter().map(|(e, w, v)| (kids.iter_descendants(e).count(), w.map_or(0, |w| w.0), v.get())).collect();
        sizes.sort_unstable_by(|a, b| b.0.cmp(&a.0));
        let top: Vec<String> = sizes.iter().take(16).map(|(n, id, seen)| format!("{id:08x}:{n}{}", if *seen { "" } else { " hidden" })).collect();
        info!("interface: {} windows, the biggest {}", sizes.len(), top.join(", "));
    }
    let dt = time.delta_secs().max(1e-4);
    *avg = if *avg == 0.0 { dt } else { *avg * 0.95 + dt * 0.05 };
    // (Four times a second, and only a new number: text written every frame has the whole interface
    // laid out again every frame.)
    if time.elapsed_secs() - *shown < 0.25 {
        return;
    }
    *shown = time.elapsed_secs();
    if let Ok(mut t) = q.single_mut() {
        let now = format!("{:.0} fps", 1.0 / *avg);
        if t.0 != now {
            t.0 = now;
        }
    }
}
/// UI regions that should swallow world clicks.
#[derive(Component)]
pub struct BlocksWorld;

fn panel(node: Node) -> impl Bundle {
    (
        Node { border_radius: BorderRadius::all(Val::Px(12.0)), border: UiRect::all(Val::Px(2.0)), ..node },
        BackgroundColor(PANEL_BG),
        BorderColor::all(crate::menu::PANEL_BORDER),
        BoxShadow::new(Color::srgba(0.0, 0.0, 0.0, 0.35), Val::Px(0.0), Val::Px(3.0), Val::Px(0.0), Val::Px(8.0)),
        Interaction::default(),
        BlocksWorld,
    )
}

fn spawn_hud(mut commands: Commands, ui: Option<Res<crate::layout::UiAssets>>) {
    commands.insert_resource(PointerOverUi::default());
    // (With the game's own HUD up, its panels stand in for these: see `livehud`.)
    let old = !crate::livehud::active(ui.as_deref());
    if old {
        spawn_old_panels(&mut commands);
    }
    spawn_common(&mut commands, old);
}

/// The Sim's panel, wishes and moodlets, the clock bar and the household's buttons, for when
/// the game's interface isn't to hand.
fn spawn_old_panels(commands: &mut Commands) {
    // Bottom-left column: the Sim's panel, with wishes and moodlets stacked above it.
    let left_column = commands
        .spawn((
            DespawnOnExit(AppState::InGame),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(12.0),
                bottom: Val::Px(12.0),
                width: Val::Px(390.0),
                flex_direction: FlexDirection::ColumnReverse,
                row_gap: Val::Px(8.0),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .id();
    // Needs panel
    commands
        .spawn((
            ChildOf(left_column),
            panel(Node {
                width: Val::Percent(100.0),
                padding: UiRect::all(Val::Px(12.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(6.0),
                ..default()
            }),
        ))
        .with_children(|p| {
            p.spawn((text("", 22.0, Color::WHITE), NeedsName));
            p.spawn((text("", 14.0, Color::srgb(0.75, 0.85, 1.0)), NeedsDetail));
            crate::simpanel::tab_strip(p);
            p.spawn((text("", 13.0, Color::srgb(0.95, 0.85, 0.55)), TraitsText, crate::simpanel::NeedsOnly, Node::default()));
            p.spawn((TraitIcons, crate::simpanel::NeedsOnly, Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(4.0), ..default() }));
            p.spawn((SkillIcons, crate::simpanel::NeedsOnly, Node { flex_direction: FlexDirection::Row, flex_wrap: FlexWrap::Wrap, column_gap: Val::Px(8.0), ..default() }));
            p.spawn((
                crate::simpanel::TabContent,
                Node { display: Display::None, flex_direction: FlexDirection::Column, row_gap: Val::Px(5.0), ..default() },
            ));
            p.spawn((
                crate::simpanel::NeedsOnly,
                Node {
                    flex_direction: FlexDirection::Row,
                    flex_wrap: FlexWrap::Wrap,
                    column_gap: Val::Px(10.0),
                    row_gap: Val::Px(6.0),
                    ..default()
                },
            ))
            .with_children(|g| {
                for (i, name) in MOTIVE_NAMES.iter().enumerate() {
                    g.spawn(Node { width: Val::Px(173.0), flex_direction: FlexDirection::Column, ..default() })
                        .with_children(|c| {
                            c.spawn(text(*name, 14.0, Color::WHITE));
                            c.spawn((
                                Node { width: Val::Percent(100.0), height: Val::Px(12.0), border_radius: BorderRadius::all(Val::Px(4.0)), ..default() },
                                BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.5)),
                            ))
                            .with_children(|b| {
                                b.spawn((
                                    Node { width: Val::Percent(50.0), height: Val::Percent(100.0), border_radius: BorderRadius::all(Val::Px(4.0)), ..default() },
                                    BackgroundColor(Color::srgb(0.3, 0.9, 0.3)),
                                    MotiveBar(i),
                                ));
                            });
                        });
                }
            });
        });

    // Wishes and moodlets (above the needs panel)
    commands
        .spawn((
            ChildOf(left_column),
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(8.0),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|c| {
            c.spawn((
                WishesPanel,
                Node { flex_direction: FlexDirection::Row, flex_wrap: FlexWrap::Wrap, column_gap: Val::Px(6.0), row_gap: Val::Px(6.0), ..default() },
            ));
            c.spawn((
                MoodletsPanel,
                Node { flex_direction: FlexDirection::Row, flex_wrap: FlexWrap::Wrap, column_gap: Val::Px(6.0), row_gap: Val::Px(6.0), ..default() },
                Pickable::IGNORE,
            ));
        });

    // Clock and speed (bottom-centre)
    commands
        .spawn((
            DespawnOnExit(AppState::InGame),
            Node {
                position_type: PositionType::Absolute,
                bottom: Val::Px(12.0),
                left: Val::Px(412.0),
                right: Val::Px(214.0),
                justify_content: JustifyContent::Center,
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|row| {
            row.spawn(panel(Node {
                padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
                column_gap: Val::Px(5.0),
                row_gap: Val::Px(5.0),
                flex_wrap: FlexWrap::Wrap,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            }))
            .with_children(|p| {
                p.spawn((
                    Button,
                    HudButton,
                    PhoneButton,
                    Node {
                        border_radius: BorderRadius::all(Val::Px(8.0)),
                        width: Val::Px(66.0),
                        height: Val::Px(34.0),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        margin: UiRect::right(Val::Px(2.0)),
                        ..default()
                    },
                    BackgroundColor(BTN_NORMAL),
                ))
                .with_children(|b| {
                    b.spawn(text("Phone", 15.0, Color::WHITE));
                });
                p.spawn((
                    Button,
                    HudButton,
                    crate::relations::RelationsButton,
                    crate::icons::Tooltip("Relationships (R)".into()),
                    Node {
                        border_radius: BorderRadius::all(Val::Px(8.0)),
                        height: Val::Px(34.0),
                        padding: UiRect::horizontal(Val::Px(8.0)),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        margin: UiRect::right(Val::Px(2.0)),
                        ..default()
                    },
                    BackgroundColor(BTN_NORMAL),
                ))
                .with_children(|b| {
                    b.spawn(text("Relationships", 15.0, Color::WHITE));
                });
                p.spawn((
                    Button,
                    HudButton,
                    crate::opportunities::OpportunitiesButton,
                    crate::icons::Tooltip("Opportunities (O)".into()),
                    Node {
                        border_radius: BorderRadius::all(Val::Px(8.0)),
                        height: Val::Px(34.0),
                        padding: UiRect::horizontal(Val::Px(8.0)),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        margin: UiRect::right(Val::Px(2.0)),
                        ..default()
                    },
                    BackgroundColor(BTN_NORMAL),
                ))
                .with_children(|b| {
                    b.spawn(text("Opportunities", 15.0, Color::WHITE));
                });
                p.spawn((
                    Button,
                    HudButton,
                    crate::collecting::JournalButton,
                    crate::icons::Tooltip("Collection Journal (J)".into()),
                    Node {
                        border_radius: BorderRadius::all(Val::Px(8.0)),
                        height: Val::Px(34.0),
                        padding: UiRect::horizontal(Val::Px(8.0)),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        margin: UiRect::right(Val::Px(2.0)),
                        ..default()
                    },
                    BackgroundColor(BTN_NORMAL),
                ))
                .with_children(|b| {
                    b.spawn(text("Collection", 15.0, Color::WHITE));
                });
                p.spawn((
                    Button,
                    HudButton,
                    SaveButton,
                    Node {
                        border_radius: BorderRadius::all(Val::Px(8.0)),
                        width: Val::Px(58.0),
                        height: Val::Px(34.0),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        margin: UiRect::right(Val::Px(2.0)),
                        ..default()
                    },
                    BackgroundColor(BTN_NORMAL),
                ))
                .with_children(|b| {
                    b.spawn(text("Save", 15.0, Color::WHITE));
                });
                p.spawn(Node { flex_direction: FlexDirection::Column, width: Val::Px(182.0), ..default() }).with_children(|c| {
                    c.spawn((text("", 18.0, Color::WHITE), ClockText));
                    c.spawn((text("", 12.0, Color::srgb(0.8, 0.88, 1.0)), SeasonText));
                });
                for (i, label) in ["II", ">", ">>", ">>>"].iter().enumerate() {
                    p.spawn((
                        Button,
                        HudButton,
                        SpeedButton(i),
                        Node {
                            border_radius: BorderRadius::all(Val::Px(8.0)),
                            width: Val::Px(46.0),
                            height: Val::Px(34.0),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        BackgroundColor(BTN_NORMAL),
                    ))
                    .with_children(|b| {
                        b.spawn(text(*label, 18.0, Color::WHITE));
                    });
                }
                p.spawn((text("", 20.0, PLUMBOB_GREEN), FundsText, Node { margin: UiRect::left(Val::Px(12.0)), ..default() }));
                p.spawn((
                    Button,
                    HudButton,
                    WallButton,
                    Node {
                        border_radius: BorderRadius::all(Val::Px(8.0)),
                        width: Val::Px(104.0),
                        height: Val::Px(34.0),
                        margin: UiRect::left(Val::Px(12.0)),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(BTN_NORMAL),
                    crate::icons::Tooltip("Walls up, cut away or down (Home)".into()),
                ))
                .with_children(|b| {
                    b.spawn((text("Cutaway", 15.0, Color::WHITE), WallText));
                });
                p.spawn((Node { column_gap: Val::Px(6.0), align_items: AlignItems::Center, margin: UiRect::left(Val::Px(12.0)), display: Display::None, ..default() }, FloorControls))
                    .with_children(|f| {
                        f.spawn((text("", 16.0, Color::WHITE), FloorText, Node { width: Val::Px(62.0), ..default() }));
                        for (step, label) in [(1i8, "Up"), (-1, "Down")] {
                            f.spawn((
                                Button,
                                HudButton,
                                FloorButton(step),
                                Node {
                                    border_radius: BorderRadius::all(Val::Px(8.0)),
                                    width: Val::Px(58.0),
                                    height: Val::Px(34.0),
                                    justify_content: JustifyContent::Center,
                                    align_items: AlignItems::Center,
                                    ..default()
                                },
                                BackgroundColor(BTN_NORMAL),
                            ))
                            .with_children(|b| {
                                b.spawn(text(label, 16.0, Color::WHITE));
                            });
                        }
                    });
            });
        });

}

/// The action queue, notifications, frame rate and help line.
fn spawn_common(commands: &mut Commands, old: bool) {
    // Action queue (top-left; the game's HUD has its own)
    if old {
        commands.spawn((
            DespawnOnExit(AppState::InGame),
            QueuePanel,
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(12.0),
                top: Val::Px(12.0),
                column_gap: Val::Px(6.0),
                ..default()
            },
        ));
    }

    // Household members (right; the game's HUD has its skewer)
    if old {
        commands.spawn((
            DespawnOnExit(AppState::InGame),
            MembersPanel,
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(12.0),
                bottom: Val::Px(12.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(6.0),
                ..default()
            },
        ));
    }

    // Notifications (top-right; the game's HUD has its own cards)
    if old {
        commands.spawn((
        DespawnOnExit(AppState::InGame),
        NotesPanel,
        Node {
            position_type: PositionType::Absolute,
            right: Val::Px(12.0),
            top: Val::Px(12.0),
            width: Val::Px(360.0),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(6.0),
            ..default()
        },
        ));
    }

    // Frame rate (top centre)
    commands.spawn((
        DespawnOnExit(AppState::InGame),
        FpsText,
        text("", 13.0, Color::srgba(1.0, 1.0, 1.0, 0.6)),
        Node { position_type: PositionType::Absolute, top: Val::Px(6.0), left: Val::Percent(48.0), ..default() },
    ));

    // Help line (top, fading once play has started; the game's own HUD has its tooltips)
    if !old {
        return;
    }
    commands.spawn((
        DespawnOnExit(AppState::InGame),
        HelpLine,
        text(
            "Click objects / sims for actions · Click ground to walk · WASD/arrows pan · Q/E rotate · wheel zoom · Space pause · 1/2/3 speed · Tab next sim · C follow sim · PgUp/PgDn floors · B buy mode · R relationships · O opportunities",
            13.0,
            Color::srgba(1.0, 1.0, 1.0, 0.75),
        ),
        TextLayout::justify(Justify::Center),
        Node { position_type: PositionType::Absolute, left: Val::Px(160.0), right: Val::Px(160.0), top: Val::Px(26.0), ..default() },
        Pickable::IGNORE,
    ));
}

#[derive(Component)]
struct HelpLine;

/// The help line fades out after the first minute and a half.
fn fade_help(mut commands: Commands, time: Res<Time>, mut since: Local<Option<f32>>, mut q: Query<(Entity, &mut TextColor), With<HelpLine>>) {
    let t0 = *since.get_or_insert(time.elapsed_secs());
    let a = (1.0 - (time.elapsed_secs() - t0 - 90.0) / 5.0).clamp(0.0, 1.0) * 0.75;
    for (e, mut c) in &mut q {
        if a <= 0.0 {
            commands.entity(e).try_despawn();
        } else {
            c.0 = Color::srgba(1.0, 1.0, 1.0, a);
        }
    }
}

pub(crate) fn pointer_over_ui(mut over: ResMut<PointerOverUi>, q: Query<(&Interaction, &InheritedVisibility), Or<(With<BlocksWorld>, With<Button>)>>) {
    over.0 = q.iter().any(|(i, v)| v.get() && *i != Interaction::None);
}

fn close_pie(commands: &mut Commands, pie: &mut PieMenu) {
    if let Some(r) = pie.root.take() {
        commands.entity(r).try_despawn();
    }
    pie.options.clear();
}

/// A rabbit-hole activity with what it costs (or pays).
pub fn activity_label(a: &crate::rabbitholes::Activity) -> String {
    let cost = match a.cost {
        c if c > 0 => format!(" (§{c})"),
        c if c < 0 => format!(" (earn §{})", -c),
        _ => String::new(),
    };
    format!("{}{cost}", a.name)
}

/// The game's pie menu look: pale bubbles with dark writing, blue under the pointer.
pub const BUBBLE: Color = Color::srgba(0.97, 0.98, 1.0, 0.97);
pub const BUBBLE_HOVER: Color = Color::srgb(0.70, 0.85, 1.0);
const BUBBLE_PRESS: Color = Color::srgb(0.55, 0.80, 0.45);
const BUBBLE_TEXT: Color = Color::srgb(0.08, 0.16, 0.33);

/// A pie menu option's bubble.
#[derive(Component)]
struct PieBubble;

/// The middle of a pie menu, where the Sim's portrait goes.
#[derive(Component)]
struct PieCenter(Entity);

pub fn open_pie(commands: &mut Commands, pie: &mut PieMenu, at: Vec2, title: &str, actor: Entity, options: Vec<(String, ActionKind)>) {
    pie.parents.clear();
    pie.nameless = false;
    pie.swim_to = None;
    spawn_pie(commands, pie, at, title, actor, options);
}

/// An object's menu: no name under the face (the game's pie names nothing it's opened on, only
/// what can be done).
fn open_object_pie(commands: &mut Commands, pie: &mut PieMenu, at: Vec2, title: &str, actor: Entity, options: Vec<(String, ActionKind)>) {
    pie.parents.clear();
    pie.nameless = true;
    pie.swim_to = None;
    spawn_pie(commands, pie, at, title, actor, options);
}

/// The open menu's option `k` chosen, if it opens a submenu (tests): the submenu, where the menu
/// was.
pub fn choose_submenu(commands: &mut Commands, pie: &mut PieMenu, k: usize) -> bool {
    let (Some(i), Some(a)) = (pie.options.get(k).and_then(|o| as_submenu(&o.1)), pie.actor) else { return false };
    let Some((title, list)) = pie.submenus.get(i).cloned() else { return false };
    let parent = (pie.at, pie.title.clone(), pie.options.clone());
    let at = pie.at;
    open_submenu(commands, pie, at, &title, a, list, parent);
    true
}

/// A submenu, opened where its option was clicked (as the game's are), with the way back to the
/// menu it's in at its middle.
fn open_submenu(commands: &mut Commands, pie: &mut PieMenu, at: Vec2, title: &str, actor: Entity, options: Vec<(String, ActionKind)>, parent: (Vec2, String, Vec<(String, ActionKind)>)) {
    pie.parents.push(parent);
    spawn_pie(commands, pie, at, title, actor, options);
}

fn spawn_pie(commands: &mut Commands, pie: &mut PieMenu, at: Vec2, title: &str, actor: Entity, options: Vec<(String, ActionKind)>) {
    close_pie(commands, pie);
    if options.is_empty() {
        return;
    }
    // (More than the game shows at once: in pages of eleven, each led by "More..." to the next
    // and the last back to the first, as UI.dll's `ValidateMenuStructure` has it.)
    let options = if options.len() > crate::piemenu::MAX_ITEMS {
        let chunks: Vec<Vec<(String, ActionKind)>> = options.chunks(crate::piemenu::MAX_ITEMS - 1).map(|c| c.to_vec()).collect();
        let n = chunks.len();
        pie.pages = chunks.into_iter().enumerate().map(|(i, c)| std::iter::once(("More ›".to_string(), more_kind((i + 1) % n))).chain(c).collect()).collect();
        pie.pages[0].clone()
    } else {
        options
    };
    let submenu = !pie.parents.is_empty();
    let n = options.len();
    let radius = 90.0 + n as f32 * 10.0;
    // (In the game's own bubbles when its interface is to hand: see `piemenu`.)
    let game_look = crate::piemenu::GAME_PIE.load(std::sync::atomic::Ordering::Relaxed) && n <= crate::piemenu::MAX_ITEMS;
    // (Which way each lies, for the pointer's direction: see `piemenu::PieMask`.)
    pie.dirs = if game_look {
        crate::piemenu::places(n).into_iter().map(|p| p.0).collect()
    } else {
        (0..n)
            .map(|i| {
                let a = -std::f32::consts::FRAC_PI_2 + i as f32 / n as f32 * std::f32::consts::TAU;
                Vec2::new(a.cos() * radius, a.sin() * radius * 0.8)
            })
            .collect()
    };
    let root = commands
        .spawn((
            DespawnOnExit(AppState::InGame),
            Node { position_type: PositionType::Absolute, left: Val::Px(at.x), top: Val::Px(at.y), ..default() },
            GlobalZIndex(10),
        ))
        .with_children(|p| {
            // (The whole menu under its bubbles: picked by the pointer's direction.)
            if !game_look {
                let (hw, hh) = (radius + 100.0, radius * 0.8 + 40.0);
                p.spawn(crate::piemenu::mask(Rect::new(-hw, -hh, hw, hh)));
            }
            // A submenu's middle: the way back, named for it (see `piemenu`; here, a bubble).
            if submenu {
                if !game_look {
                    p.spawn((
                        Button,
                        PieBubble,
                        crate::piemenu::PieBack,
                        Node {
                            border_radius: BorderRadius::all(Val::Px(17.0)),
                            border: UiRect::all(Val::Px(1.5)),
                            position_type: PositionType::Absolute,
                            left: Val::Px(-75.0),
                            top: Val::Px(-16.0),
                            width: Val::Px(150.0),
                            height: Val::Px(32.0),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        BorderColor::all(Color::srgb(0.45, 0.6, 0.82)),
                        BackgroundColor(BUBBLE),
                    ))
                    .with_children(|b| {
                        b.spawn((text(format!("{title}..."), 14.0, BUBBLE_TEXT), Pickable::IGNORE));
                    });
                }
            }
            let named = !pie.nameless && !title.is_empty();
            if !submenu {
                // The one acting, in the middle, with what's been clicked above.
                p.spawn((
                    PieCenter(actor),
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(-28.0),
                        top: Val::Px(-28.0),
                        width: Val::Px(56.0),
                        height: Val::Px(56.0),
                        border: UiRect::all(Val::Px(2.0)),
                        border_radius: BorderRadius::all(Val::Px(28.0)),
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    BorderColor::all(Color::WHITE),
                    BackgroundColor(Color::srgb(0.55, 0.7, 0.9)),
                    BoxShadow::new(Color::srgba(0.0, 0.0, 0.0, 0.45), Val::Px(0.0), Val::Px(2.0), Val::Px(0.0), Val::Px(6.0)),
                    Pickable::IGNORE,
                ));
                // (A label under it, on a dark pill so it reads over anything: whom it's
                // for, not an object's name.)
                if named {
                    p.spawn((
                        Node { position_type: PositionType::Absolute, left: Val::Px(-110.0), top: Val::Px(31.0), width: Val::Px(220.0), justify_content: JustifyContent::Center, ..default() },
                        Pickable::IGNORE,
                    ))
                    .with_children(|l| {
                        l.spawn((
                            Node { padding: UiRect::axes(Val::Px(8.0), Val::Px(1.0)), border_radius: BorderRadius::all(Val::Px(9.0)), ..default() },
                            BackgroundColor(Color::srgba(0.05, 0.12, 0.25, 0.75)),
                            Pickable::IGNORE,
                        ))
                        .with_children(|b| {
                            b.spawn((text(title, 13.0, Color::WHITE), Pickable::IGNORE));
                        });
                    });
                }
            }
            for (i, (label, kind)) in options.iter().enumerate().filter(|_| !game_look) {
                let why = if let ActionKind::Greyed(w) = kind { Some(w.clone()) } else { None };
                let a = -std::f32::consts::FRAC_PI_2 + i as f32 / n as f32 * std::f32::consts::TAU;
                let (x, y) = (a.cos() * radius, a.sin() * radius * 0.8);
                p.spawn((
                    Button,
                    PieBubble,
                    PieOption(i),
                    Node {
                        border_radius: BorderRadius::all(Val::Px(17.0)),
                        border: UiRect::all(Val::Px(1.5)),
                        position_type: PositionType::Absolute,
                        left: Val::Px(x - 88.0),
                        top: Val::Px(y - 16.0),
                        width: Val::Px(176.0),
                        height: Val::Px(32.0),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BorderColor::all(Color::srgb(0.45, 0.6, 0.82)),
                    BackgroundColor(BUBBLE),
                    BoxShadow::new(Color::srgba(0.0, 0.0, 0.0, 0.35), Val::Px(0.0), Val::Px(2.0), Val::Px(0.0), Val::Px(5.0)),
                ))
                .insert_if(crate::icons::Tooltip(why.clone().unwrap_or_default()), || why.is_some())
                .with_children(|b| {
                    b.spawn((text(label.clone(), 14.0, if why.is_some() { Color::srgb(0.44, 0.51, 0.67) } else { BUBBLE_TEXT }), Pickable::IGNORE));
                });
            }
        })
        .id();
    if game_look {
        let greyed = options.iter().map(|o| if let ActionKind::Greyed(why) = &o.1 { Some(why.clone()) } else { None }).collect();
        commands.entity(root).insert(crate::piemenu::PieRequest(options.iter().map(|o| o.0.clone()).collect(), submenu.then(|| title.to_string()), greyed));
    }
    pie.root = Some(root);
    pie.actor = Some(actor);
    pie.options = options;
    pie.title = title.to_string();
    // (Where its submenus open too.)
    pie.at = at;
}

/// How far along a ray it meets a box (none: it misses).
fn slab(o: Vec3, d: Vec3, min: Vec3, max: Vec3) -> Option<f32> {
    let (mut t0, mut t1) = (0.0f32, f32::MAX);
    for a in 0..3 {
        if d[a].abs() < 1e-6 {
            if o[a] < min[a] || o[a] > max[a] {
                return None;
            }
            continue;
        }
        let (ta, tb) = ((min[a] - o[a]) / d[a], (max[a] - o[a]) / d[a]);
        t0 = t0.max(ta.min(tb));
        t1 = t1.min(ta.max(tb));
        if t0 > t1 {
            return None;
        }
    }
    Some(t0)
}

/// How far along a ray it meets an object: its footprint, up to its height, in its own frame.
/// (Its meshes are the GPU's alone, with no copy to test.)
pub(crate) fn object_hit(ray: Ray3d, tf: &GlobalTransform, o: &GameObject) -> Option<f32> {
    let inv = tf.affine().inverse();
    let (lo, ld) = (inv.transform_point3(ray.origin), inv.transform_vector3(Vec3::from(ray.direction)));
    // (Some thickness to what's flat against a wall, a mirror.)
    let (h, half) = (o.height.max(0.15), o.half.max(Vec2::splat(0.08)));
    slab(lo, ld, Vec3::new(o.center.x - half.x, -0.05, o.center.y - half.y), Vec3::new(o.center.x + half.x, h, o.center.y + half.y))
}

/// The shown object, Sim or pet aimed at: of those whose boxes the ray passes through (an
/// object's footprint up to its height, a Sim or pet a box their size round where they stand),
/// the one whose middle it passes nearest, the smaller winning a near tie (a sink set in a
/// counter, a chair at a table, a counter under an overhead cabinet).
#[allow(clippy::type_complexity)]
pub(crate) fn pick_by_box(
    ray: Ray3d,
    pickable: &Query<(Entity, &GlobalTransform, &InheritedVisibility, Option<&GameObject>, Has<crate::pets::Pet>), Or<(With<GameObject>, With<Sim>, With<crate::pets::Pet>)>>,
) -> Option<Entity> {
    let dir = Vec3::from(ray.direction);
    pickable
        .iter()
        // (Not what there's nothing to do with, a rug: a click there is on the floor. A house
        // phone opens the phone's own menu.)
        .filter(|(_, _, vis, obj, _)| vis.get() && obj.is_none_or(|o| matches!(o.kind, ObjectKind::Phone | ObjectKind::HorseJump) || !crate::interact::interactions_for(o.kind).is_empty()))
        .filter_map(|(e, tf, _, obj, pet)| {
            let (mid, size) = match obj {
                Some(o) => {
                    object_hit(ray, tf, o)?;
                    (tf.transform_point(Vec3::new(o.center.x, o.height.max(0.15) * 0.5, o.center.y)), o.half.x.max(o.half.y))
                }
                None => {
                    let p = tf.translation();
                    let (r, h) = if pet { (0.4, 0.8) } else { (0.3, 1.8) };
                    slab(ray.origin, dir, p + Vec3::new(-r, 0.0, -r), p + Vec3::new(r, h, r))?;
                    (p + Vec3::Y * h * 0.5, r)
                }
            };
            // (How far the ray passes from its middle.)
            let off = (mid - ray.origin).cross(dir).length();
            Some((e, off + 0.25 * size))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(e, _)| e)
}

fn ancestor_with<F: Fn(Entity) -> bool>(mut e: Entity, parents: &Query<&ChildOf>, pred: F) -> Option<Entity> {
    for _ in 0..8 {
        if pred(e) {
            return Some(e);
        }
        e = parents.get(e).ok()?.parent();
    }
    None
}

/// Ray-marches the heightmap to find where a ray meets the ground.
/// Where a click lands: on a house floor (the viewed one first, then those below) or the ground.
pub fn floor_hit(ray: Ray3d, world: &CurrentWorld, building: Option<&crate::building::ActiveBuilding>) -> Option<(Vec3, u8)> {
    if let Some(b) = building {
        let planes = b.data.floors.iter().filter(|f| f.level > 0 && f.level <= b.view_level).filter_map(|f| {
            Some((f.level, f.y.or_else(|| b.levels.get(f.level as usize).copied())?))
        });
        if let Some(hit) = floor_plane_hit(ray, planes, |level, p| b.floor_y(level, p).is_some_and(|y| (p.y - y).abs() < 0.01)) {
            return Some(hit);
        }
    }
    ground_hit(ray, world).map(|p| (p, 1))
}

/// Test each distinct rendered floor elevation, retaining the nearest occupied intersection.
fn floor_plane_hit(ray: Ray3d, planes: impl IntoIterator<Item = (u8, f32)>, contains: impl Fn(u8, Vec3) -> bool) -> Option<(Vec3, u8)> {
    if ray.direction.y.abs() < 1e-4 { return None; }
    let mut seen = std::collections::HashSet::new();
    let mut best: Option<(f32, Vec3, u8)> = None;
    for (level, y) in planes {
        if !y.is_finite() || !seen.insert((level, y.to_bits())) { continue; }
        let t = (y - ray.origin.y) / ray.direction.y;
        if t <= 0.0 || best.is_some_and(|(distance, _, _)| t >= distance) { continue; }
        let p = ray.origin + *ray.direction * t;
        if contains(level, p) { best = Some((t, p, level)); }
    }
    best.map(|(_, p, level)| (p, level))
}

#[cfg(test)]
mod floor_picking_tests {
    use super::*;

    #[test]
    fn slanted_ray_selects_actual_raised_tile_not_default_storey_plane() {
        let ray = Ray3d::new(Vec3::new(0.0, 4.0, 0.5), Dir3::new(Vec3::new(1.0, -1.0, 0.0)).unwrap());
        let hit = floor_plane_hit(ray, [(1, 0.0), (1, 2.0)], |_, p| (1.5..2.5).contains(&p.x) && (p.y - 2.0).abs() < 0.01).unwrap();
        assert!((hit.0.x - 2.0).abs() < 0.001);
        assert_eq!(hit.0.y, 2.0);
        assert_eq!(hit.1, 1);
    }

    #[test]
    fn nearest_occupied_floor_wins_and_holes_reveal_lower_floors() {
        let ray = Ray3d::new(Vec3::new(0.5, 8.0, 0.5), Dir3::NEG_Y);
        let planes = [(1, 0.0), (2, 3.0), (2, 3.0), (3, 6.0)];
        assert_eq!(floor_plane_hit(ray, planes, |_, _| true).unwrap().1, 3);
        assert_eq!(floor_plane_hit(ray, planes, |level, _| level < 3).unwrap().1, 2);
        assert!(floor_plane_hit(ray, planes, |_, _| false).is_none());
        assert!(floor_plane_hit(Ray3d::new(ray.origin, Dir3::Y), planes, |_, _| true).is_none());
        assert!(floor_plane_hit(Ray3d::new(ray.origin, Dir3::X), planes, |_, _| true).is_none());
    }
}

pub fn ground_hit(ray: Ray3d, world: &CurrentWorld) -> Option<Vec3> {
    let hm = &world.data.heightmap;
    let mut t: f32 = 0.0;
    let mut prev = ray.origin;
    while t < 3000.0 {
        let step = (t * 0.01).max(0.25);
        t += step;
        let p = ray.origin + *ray.direction * t;
        let g = hm.sample(p.x, p.z);
        if p.y <= g {
            // Refine by bisection.
            let (mut a, mut b) = (prev, p);
            for _ in 0..12 {
                let m = (a + b) * 0.5;
                if m.y <= hm.sample(m.x, m.z) {
                    b = m;
                } else {
                    a = m;
                }
            }
            return Some(b);
        }
        prev = p;
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn world_click(
    mut commands: Commands,
    mouse: Res<ButtonInput<MouseButton>>,
    over_ui: Res<PointerOverUi>,
    windows: Query<&Window, With<PrimaryWindow>>,
    cams: Query<(&Camera, &GlobalTransform), With<SimsCamera>>,
    mut ray_cast: MeshRayCast,
    parents: Query<&ChildOf>,
    sims: Query<(&Sim, Has<HouseholdMember>, Has<Selected>)>,
    (objects, broken_q, lit_q, hw_q, trash_q, (leftovers, fridge_keeps), sprinkling, weather, chess, music, potties, fires_q): (
        Query<&GameObject>,
        Query<(), With<crate::interact::Broken>>,
        Query<(), With<crate::fireplace::Lit>>,
        Query<&crate::rabbitholes::Homework>,
        Query<&crate::surroundings::TrashFill>,
        (Res<crate::meals::Leftovers>, Res<crate::meals::FridgeKeeps>),
        Query<(), With<crate::gardening::Sprinkling>>,
        Res<crate::weather::Weather>,
        Res<crate::chess::ChessTables>,
        Res<crate::tips::Performances>,
        Res<crate::potty::Potties>,
        Query<(Entity, &GlobalTransform, &crate::fire::Fire)>,
    ),
    (selected, pet_sel, bowl_food_q, baked, (pet_info_q, home_objects_q, unnamed_q, (toy_objects_q, toycrates_q, holding_pet_q, carried_pets_q, courts_res, training_q, nav_grid, seesaws_res, costume_q, playground_q, (treehouses_res, house_info_q, in_tree_q, knocked_q, breakers_res, cobras_q, (nectar_q, recipes_q, posts_q, fire_colors_q, memorized_q, off_floor_q, pregnant_q, seekers_q, (urns_r, protest_r)))))): (
        Query<(Entity, &Relationships, &Sim, &crate::sim::Motives), With<Selected>>,
        Query<(Entity, &crate::pets::Pet, Option<&crate::pets::PetBonds>, Has<crate::petlitters::PetPregnant>, Option<&crate::petaging::PetAge>), (With<Selected>, With<crate::pets::HomePet>)>,
        Query<&crate::petneeds::BowlFood>,
        Res<crate::baked::Baked>,
        (
            Query<(&crate::pets::HomePet, Has<crate::petlitters::PetPregnant>, Option<&crate::petaging::PetAge>)>,
            Query<&GameObject, Without<crate::visit::LotObject>>,
            Query<(), With<crate::petlitters::Unnamed>>,
            (Query<(Entity, &GameObject), Without<crate::visit::LotObject>>, Query<&crate::toycrate::ToyCrate>, Query<&crate::petcarry::HoldingPet>, Query<(), With<crate::petcarry::CarriedPet>>, Res<crate::hopscotch::Courts>, Query<(Entity, &crate::trainingposts::Training)>, Option<Res<crate::nav::NavGrid>>, Res<crate::seesaw::Boards>, Query<(Option<&crate::costumes::WornCostume>, Option<&crate::simbody::Wearing>)>, Query<(Entity, &GameObject, Option<&crate::visit::LotObject>, Option<&crate::interact::UsedBy>)>, (Res<crate::treehouse::Houses>, Query<(&crate::treehouse::HouseInfo, &crate::treehouse::HouseRules)>, Query<&crate::treehouse::InTreehouse>, Query<&crate::ornaments::KnockedOver>, Res<crate::boardbreaker::Breakers>, Query<(), With<crate::snakecharm::KingCobra>>, (Query<&crate::nectar::Maker>, Query<&crate::nectar::Recipes>, Query<&crate::forums::Posts>, Query<&crate::fireplace::FireColor>, Query<(), With<crate::photos::Memorized>>, Query<(), Or<(With<crate::little::Carried>, With<crate::little::InCrib>)>>, Query<(), With<crate::little::Pregnancy>>, Query<&crate::careercelebs::AutographSeeker>, (Res<crate::urns::Urns>, Res<crate::protests::Protest>)))),
        ),
    ),
    (members_q, laundry, sides_q, moods_q, locks_q, lot_objects_q, journals_q, klepto_q, fridge_stock, postures, (graves_q, queues_q, cuddles_q, convs, ghosts_q, club_q, unflushed, tv_on, (layout_ui, charities_q), (mood_q, smashed_q, trays_q, easel_q, lamps_q), (can_owners, rummaged, tipped_q, family_homes, coupons, real_estate))): (
        Query<(), With<HouseholdMember>>,
        Res<crate::laundry::Laundry>,
        Query<crate::social::SideQuery>,
        Query<&crate::life::Moodlets>,
        Query<&crate::doorlocks::DoorLock>,
        Query<(), With<crate::visit::LotObject>>,
        Query<&crate::journal::SkillJournal>,
        (
            Query<(Entity, &GameObject, &GlobalTransform, &crate::visit::LotObject, Option<&crate::nav::Floor>, Option<&crate::interact::UsedBy>)>,
            Query<(Entity, &Transform, Option<&crate::nav::Floor>, Option<&crate::visit::OnLot>), With<Sim>>,
            Query<&crate::klepto::SwipedToday>,
        ),
        Res<crate::ingredients::Fridge>,
        Query<(&crate::sim::SimAnim, &GlobalTransform, Option<&crate::nav::Floor>)>,
        (
            Query<&crate::ghosts::Grave>,
            Query<&ActionQueue>,
            Query<&crate::seatedtalk::Cuddling>,
            Res<crate::groups::Conversations>,
            Query<(), With<crate::ghosts::Ghost>>,
            Query<(Has<crate::computertraits::BookClub>, Option<&crate::computertraits::WorkToDo>)>,
            Res<crate::toilets::Unflushed>,
            Query<(Has<crate::effects::TvOn>, Has<crate::effects::TvLeftOn>)>,
            (Option<Res<crate::layout::UiAssets>>, Query<&crate::charity::Charities>),
            (Query<&crate::life::Mood>, Query<(), With<crate::dollhouse::Smashed>>, Query<&crate::hotdrinks::DrinkTray>, Query<&crate::paintings::LeftOnEasel>, Query<&crate::lights::Lamp>),
            (Res<crate::trashcans::CanOwners>, Res<crate::trashcans::Rummaged>, Query<(), With<crate::trashcans::TippedOver>>, Res<crate::homes::FamilyHomes>, Res<crate::coupons::Coupons>, Res<crate::realestate::RealEstate>),
        ),
    ),
    world: Res<CurrentWorld>,
    mut pie: ResMut<PieMenu>,
    (buy, edit_town, pickable, keys, pie_for): (
        Option<Res<crate::buy::BuyMode>>,
        Res<crate::edittown::EditTown>,
        Query<(Entity, &GlobalTransform, &InheritedVisibility, Option<&GameObject>, Has<crate::pets::Pet>), Or<(With<GameObject>, With<Sim>, With<crate::pets::Pet>)>>,
        Res<ButtonInput<KeyCode>>,
        Option<Res<PieFor>>,
    ),
    (listeners, building, opp_q, front_doors, mess): (
        crate::serenade::Listeners,
        Option<Res<crate::building::ActiveBuilding>>,
        (
            Option<Res<crate::icons::GameUi>>,
            Query<Option<&crate::opportunities::SimOpportunities>, With<Selected>>,
            Res<crate::clock::GameClock>,
            Query<&crate::gardening::GrowingPlant>,
            Option<Res<crate::interact::Household>>,
            Option<Res<crate::gardening::Garden>>,
            Res<crate::appliances::Alarm>,
            Option<Res<crate::sound::Sounds>>,
            Query<(Option<&crate::music::StereoOn>, Has<crate::interact::Unmade>, Option<&crate::grime::Grime>, Option<&crate::music::StereoVolume>)>,
        ),
        (Res<crate::frontdoor::Front>, Res<crate::frontdoor::Doorbell>),
        Res<crate::traitacts::Mess>,
    ),
    (on_lot, writers, jobs_q, toddler_q, (bowl_q, terra_q), inv_q, upg_q, family, door_q, pets_q, labour_q, tv_levels, classes_q, (books_q, novels_q, carry_q, (stay_q, spots_q, swim_q, (obstacles_q, mounted_q, horse_skills_q, home_pets_q, block_structures, preferred_q, (tied_q, horses_q)))), company_q): (
        Query<&crate::visit::OnLot>,
        Query<(Option<&crate::writing::Author>, &crate::interact::Skills, Option<&crate::meals::KnownRecipes>)>,
        Query<Option<&crate::careers::Job>>,
        Query<&crate::little::ToddlerSkills>,
        (Query<&crate::fishbowl::BowlFish>, Query<(Option<&crate::terrarium::TerrariumPet>, Option<&crate::terrarium::TerrariumFood>, Option<&crate::terrarium::TerrariumKind>)>),
        Query<&crate::inventory::Inventory>,
        Query<&crate::upgrades::Upgrades>,
        Res<crate::family::Genealogy>,
        Query<&crate::doorbell::AtTheDoor>,
        Query<(&crate::pets::Pet, &GlobalTransform, Option<&crate::pets::PetBonds>, Has<crate::pets::HomePet>, (Has<crate::riding::Tack>, Option<&crate::dogtricks::DogTricks>))>,
        Query<(), With<crate::little::Labour>>,
        Query<&crate::tvchannels::TvLevel>,
        Query<(&Sim, Option<&crate::classes::ClassesTaken>)>,
        (
            Query<(&crate::skillbooks::SkillBooks, Has<HouseholdMember>)>,
            Query<(&crate::novels::Novels, Has<HouseholdMember>)>,
            crate::carry::CarryLook,
            (
                Query<(), With<crate::guests::StayingOver>>,
                Query<&crate::collecting::FishingSpot>,
                Query<(), With<crate::swim::Swimming>>,
                (Query<&crate::horsejumps::Obstacle>, Query<&crate::riding::Mounted>, Query<&crate::horsejumps::HorseSkills>, Query<(), With<crate::pets::HomePet>>, Res<crate::blocks::Structures>, Query<&crate::bicycles::PreferredVehicle>, (Query<(Entity, &crate::hitching::Tied)>, Query<(Entity, &crate::pets::Pet), With<crate::pets::HomePet>>)),
            ),
        ),
        Query<(Entity, &Sim, Has<crate::interact::Visitor>, Option<&crate::visit::OnLot>), Or<(With<HouseholdMember>, With<crate::interact::Visitor>)>>,
    ),
) {
    // (Not in buy mode, nor in Edit Town: a click there picks lots.)
    if buy.as_ref().is_some_and(|b| b.active) || edit_town.is_open() {
        if mouse.just_pressed(MouseButton::Left) {
            debug!("click in {}", if edit_town.is_open() { "Edit Town" } else { "buy mode" });
        }
        return;
    }
    if mouse.just_pressed(MouseButton::Right) {
        close_pie(&mut commands, &mut pie);
        return;
    }
    // (A Sim's picture in the panel or their map tag clicked: their menu.)
    let asked = pie_for.as_ref().map(|p| p.0);
    let own = asked.is_some();
    if own {
        commands.remove_resource::<PieFor>();
    }
    if !own && (!mouse.just_pressed(MouseButton::Left) || over_ui.0) {
        if mouse.just_pressed(MouseButton::Left) {
            debug!("click at {:?}: on the interface", windows.single().ok().and_then(|w| w.cursor_position()));
        }
        return;
    }
    let Ok(window) = windows.single() else { return };
    let Some(cursor) = window.cursor_position() else { return };
    let Ok((camera, cam_tf)) = cams.single() else { return };
    let Ok(ray) = camera.viewport_to_world(cam_tf, cursor) else { return };
    close_pie(&mut commands, &mut pie);
    pie.vehicle = None;
    let Ok((actor, rels, actor_sim, actor_motives)) = selected.single() else {
        // (A pet selected: the world's clicks are its, `petcontrol`.)
        if let Ok((pe, pet, bonds, pregnant, age)) = pet_sel.single() {
            // (An object, a Sim or another pet; else the ground.)
            let is_target = |e: Entity| e != pe && (objects.contains(e) || sims.contains(e) || pets_q.contains(e));
            let filter = |e: Entity| ancestor_with(e, &parents, is_target).is_some();
            let hits = ray_cast.cast_ray(ray, &MeshRayCastSettings::default().with_filter(&filter));
            let target = hits.first().and_then(|(e, _)| ancestor_with(*e, &parents, is_target)).or_else(|| pick_by_box(ray, &pickable)).filter(|t| is_target(*t));
            let (title, options) = match target {
                Some(t) if objects.contains(t) => objects
                    .get(t)
                    .map(|o| {
                        let mut opts = crate::petcontrol::object_options(pet, t, o, bowl_food_q.get(t).ok(), toycrates_q.get(t).ok());
                        // (Training posts: trained at, in a tone, `trainingposts`.)
                        if o.kind == ObjectKind::TrainingPosts {
                            pie.submenus.clear();
                            let trainee = training_q.iter().find(|(_, tr)| tr.posts.contains(&t)).and_then(|(h, _)| pets_q.get(h).ok().map(|p| (h, p.0.name.as_str())));
                            opts.extend(crate::trainingposts::horse_options(t, pe, pet, horse_skills_q.get(pe).ok(), trainee, &mut pie.submenus, submenu_kind));
                        }
                        (o.name.clone(), opts)
                    })
                    .unwrap_or_default(),
                Some(t) if sims.contains(t) => {
                    let (sim, member, _) = sims.get(t).unwrap();
                    let liking = bonds.map_or(if member { crate::pets::FAMILY_LIKING } else { 0.0 }, |b| b.liking(sim.id, member));
                    // (Sitting on a sofa: a lap to sit in, `petlap`.)
                    let seated = queues_q.get(t).ok().and_then(|q| crate::petlap::seated_on_sofa(q, |o| objects.get(o).ok().map(|g| g.kind))).map(|_| sim.first.as_str());
                    (sim.full_name(), crate::petcontrol::sim_options(&baked, pet, t, sim.age, liking, seated))
                }
                Some(t) => pets_q
                    .get(t)
                    .map(|(other, ..)| {
                        // (Trying for young: of a kind and both sexes, fond enough, a place for it.)
                        use crate::petlitters::{LIKING_TO_TRY, Mate, can_try, place_kind};
                        let can = pet_info_q.get(t).is_ok_and(|(h, their_preg, their_age)| {
                            let me = Mate { kind: &pet.kind, female: pet.female, elder: age.is_some_and(|a| a.elder), pregnant };
                            let them = Mate { kind: &other.kind, female: other.female, elder: their_age.is_some_and(|a| a.elder), pregnant: their_preg };
                            can_try(me, them) && bonds.map_or(crate::pets::FAMILY_LIKING, |b| b.liking(h.id, true)) >= LIKING_TO_TRY && home_objects_q.iter().any(|o| o.kind == place_kind(&pet.kind))
                        });
                        (other.name.clone(), crate::petcontrol::pet_options(&baked, pet, t, &other.kind, can))
                    })
                    .unwrap_or_default(),
                None => (String::new(), floor_hit(ray, &world, building.as_deref()).map(|(p, _)| crate::petcontrol::ground_options(pet, p.xz())).unwrap_or_default()),
            };
            if !options.is_empty() {
                open_object_pie(&mut commands, &mut pie, cursor, &title, pe, options);
            }
        }
        return;
    };
    // (Chores, skills and work greyed while they're in no state for them: `stress`.)
    let front_exit = queues_q.get(actor).ok().and_then(|q| q.0.front()).is_some_and(|a| crate::stress::exit_of(&a.kind, &objects).is_some());
    let mood = mood_q.get(actor).map_or(0.0, |m| m.0);
    let why_not = |e| crate::stress::why_not(layout_ui.as_deref(), actor_sim, actor_motives, mood, queues_q.get(actor).ok(), front_exit, e);

    let is_target = |e: Entity| sims.contains(e) || objects.contains(e) || pets_q.contains(e);
    let filter = |e: Entity| ancestor_with(e, &parents, is_target).is_some();
    let hits = ray_cast.cast_ray(ray, &MeshRayCastSettings::default().with_filter(&filter));
    // (The objects' meshes are the GPU's alone, so most are found by their footprints: the
    // nearest object, Sim or pet whose box the ray passes through, of those shown.)
    let target = if own { asked } else { hits.first().and_then(|(e, _)| ancestor_with(*e, &parents, is_target)).or_else(|| pick_by_box(ray, &pickable)) };
    debug!("click at {cursor}: {:?} ({})", target.map(|t| objects.get(t).map_or("a Sim or pet".to_string(), |o| o.name.clone())), if hits.is_empty() { "by its box" } else { "by its mesh" });

    // A fire: put out ("Extinguish", the game's: teens and up), before what's burning.
    let fire = fires_q
        .iter()
        .filter(|_| !own)
        .filter_map(|(e, ftf, f)| {
            let p = ftf.translation();
            slab(ray.origin, Vec3::from(ray.direction), p + Vec3::new(-0.5, 0.0, -0.5), p + Vec3::new(0.5, 1.5, 0.5)).map(|t| (e, t, p, f.level))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1));
    if let Some((f, _, at, level)) = fire
        && !actor_sim.age.is_little()
        && actor_sim.age != crate::sim::Age::Child
    {
        pie.submenus.clear();
        pie.at = cursor;
        open_pie(&mut commands, &mut pie, cursor, "Fire", actor, vec![(crate::fire::EXTINGUISH.to_string(), ActionKind::Extinguish { target: f, at, level })]);
        return;
    }
    // A pet: what can be done with it.
    if let Some((t, (pet, ptf, bonds, home, (saddled, dog_tricks)))) = target.and_then(|t| pets_q.get(t).ok().map(|p| (t, p)))
        && !actor_sim.age.is_little()
    {
        let kind: &'static str = ["ac", "cc", "ad", "cd", "al", "cl", "ah", "ch"].into_iter().find(|k| *k == pet.kind).unwrap_or("ac");
        let at = Vec2::new(ptf.translation().x, ptf.translation().z);
        let mut options: Vec<(String, ActionKind)> = crate::pets::PET_SOCIALS
            .iter()
            .enumerate()
            .filter(|(_, s)| s.suits(kind))
            // (What asks for more liking than it has for them isn't offered: the pack's `ALTR`.)
            .filter(|(_, s)| s.min_liking.is_none_or(|m| bonds.map_or(if home { crate::pets::FAMILY_LIKING } else { 0.0 }, |b| b.liking(actor_sim.id, home)) >= m))
            .map(|(i, s)| (s.name.to_string(), ActionKind::PetSocial { target: t, social: i, at, kind }))
            .collect();
        // (A cat or little dog: picked up, by one not holding one already (a child too); held,
        // petted in the arms or put down: `petcarry`.)
        if holding_pet_q.get(actor).is_ok_and(|h| h.0 == t) {
            options = crate::petcarry::held_options(t);
        } else if crate::petcarry::liftable(kind) && !carried_pets_q.contains(t) && holding_pet_q.get(actor).is_err() {
            options.insert(0, (crate::petcarry::PICK_UP.to_string(), ActionKind::PickUpPet { pet: t, at }));
        }
        // (A kitten or puppy near by: "Awwww", the pack's `Awwww`.)
        if crate::petmoods::cute(kind) && postures.get(actor).is_ok_and(|p| p.1.translation().xz().distance(at) <= crate::petmoods::AWWW_DISTANCE) {
            options.push(("Awwww".to_string(), ActionKind::Awww { target: t, at, cat: kind == "cc" }));
        }
        // (A young one of the household's not yet named: "Name Pet", the game's `NamePet`.)
        if home && unnamed_q.contains(t) {
            options.insert(0, ("Name Pet".to_string(), ActionKind::PetCommand(crate::petcontrol::PetCommand::Name(t))));
        }
        // (A horse of the household's: ridden, by a teen or older it likes well enough, none up on
        // it already; its rider's to get down from it: `riding`.)
        if kind == "ah" {
            let riding = queues_q.get(actor).ok().and_then(crate::riding::riding_on);
            let liking = bonds.map_or(if home { crate::pets::FAMILY_LIKING } else { 0.0 }, |b| b.liking(actor_sim.id, home));
            // (Tied to a hitching post: untied, the game's `Untie`, by a teen or older.)
            if let Ok((_, tied)) = tied_q.get(t)
                && crate::riding::can_ride(actor_sim)
                && let Ok((_, gtf, ..)) = pickable.get(tied.post)
            {
                let at = crate::hitching::tie_spot(&gtf.compute_transform(), tied.part).0;
                options.insert(0, (crate::hitching::UNTIE.to_string(), ActionKind::Untie { horse: t, at }));
            }
            // (Produce they carry that it eats, fed from their hand, on foot and it untied:
            // `horsetreats`.)
            if riding.is_none()
                && tied_q.get(t).is_err()
                && !queues_q.iter().any(|q| crate::riding::riding_on(q) == Some(t))
                && let Some(ui) = opp_q.0.as_ref()
            {
                let stacks = crate::horsetreats::treats(&ui.data, inv_q.get(actor).ok());
                options.extend(crate::horsetreats::options(t, at, &stacks, &mut pie.submenus, submenu_kind));
            }
            if riding == Some(t) {
                options = vec![("Dismount".to_string(), ActionKind::Dismount)];
            } else if home
                && riding.is_none()
                && crate::riding::can_ride(actor_sim)
                && liking >= crate::riding::MIN_LIKING_OFFERED
                && !queues_q.iter().any(|q| crate::riding::riding_on(q) == Some(t))
            {
                let slot = crate::riding::mount_slot(&ptf.compute_transform());
                options.insert(0, ("Ride".to_string(), ActionKind::Ride { horse: t, slot, unsaddle: false }));
                // (Saddled, from a ride: its saddle taken off.)
                if saddled {
                    options.push(("Unsaddle".to_string(), ActionKind::Ride { horse: t, slot, unsaddle: true }));
                }
            }
        }
        // (A grown cat or dog of the household's: bathed in the house's tub by a teen or older,
        // the game's `BathePet`.)
        if crate::petbath::bathable(kind) && home && crate::riding::can_ride(actor_sim) {
            let tub = pickable
                .iter()
                .filter(|(e, _, _, o, _)| o.is_some_and(|o| matches!(o.kind, crate::interact::ObjectKind::Bathtub | crate::interact::ObjectKind::ShowerTub)) && lot_objects_q.get(*e).is_err())
                .min_by(|a, b| a.1.translation().distance(ptf.translation()).total_cmp(&b.1.translation().distance(ptf.translation())))
                .map(|(e, ..)| e);
            if let Some(tub) = tub {
                let a = crate::petbath::bath_action(t, kind, tub, false);
                options.push((a.label.clone(), a.kind));
            }
        }
        pie.submenus.clear();
        // (A dog of the household's: its tricks taught, by a teen or older, and asked for.)
        if crate::dogtricks::trick_dog(kind) && home && crate::riding::can_ride(actor_sim) {
            use crate::dogtricks::{COMMAND, TEACH, TRICKS};
            let dt = dog_tricks.cloned().unwrap_or_default();
            let tired = format!("{} needs a break from learning new skills!", pet.name);
            for (title, list, teach) in [(TEACH, dt.learnable(), true), (COMMAND, dt.known(), false)] {
                if list.is_empty() {
                    continue;
                }
                if dt.worn_out {
                    options.push((title.to_string(), ActionKind::Greyed(tired.clone())));
                    continue;
                }
                let items = list.into_iter().map(|i| (TRICKS[i].name.to_string(), ActionKind::DogTrick { target: t, trick: i as u8, teach, at, kind })).collect();
                options.push((format!("{title} ›"), submenu_kind(pie.submenus.len())));
                pie.submenus.push((title.to_string(), items));
            }
        }
        pie.at = cursor;
        open_pie(&mut commands, &mut pie, cursor, &format!("{} ({})", pet.name, pet.species()), actor, options);
        return;
    }
    if let Some(t) = target {
        if let Ok((sim, member, is_sel)) = sims.get(t) {
            // Clicking themselves: what they can do on their own.
            if is_sel {
                let mut options = Vec::new();
                // (Asleep: woken, as the game's `Wake Up`.)
                if queues_q.get(actor).is_ok_and(crate::interact::asleep) {
                    options.push(("Wake Up".to_string(), ActionKind::WakeUp { target: actor }));
                }
                if crate::jog::can_jog(sim) && on_lot.get(actor).is_err() {
                    let jog = ActionKind::Jog { home: Vec2::ZERO };
                    let kind = crate::stress::exit_of(&jog, &objects).and_then(why_not).map_or(jog, ActionKind::Greyed);
                    options.push(("Go Jogging".to_string(), kind));
                }
                // (In labour: off to the hospital to have the baby, as the game's "Go to Hospital".)
                if labour_q.contains(actor)
                    && let Some(lot) = world.data.lots.iter().position(|l| l.internal_name.to_ascii_lowercase().contains("hospital"))
                {
                    options.push(("Go to the Hospital".to_string(), ActionKind::Visit { lot, activity: crate::little::BIRTH_TASK }));
                }
                // (Their cell phone, as the game's: calls, services, adopting, moving.)
                if !sim.age.is_little() {
                    options.push((PHONE_LABEL.to_string(), ActionKind::EatHere));
                }
                // (What they do for who they are: talking to themselves, freaking out, a fake
                // faint, a TaDa!)
                options.extend(crate::traitacts::offered(sim, moods_q.get(actor).ok()));
                // (Dressed up: playing pretend, `costumes`.)
                let dressed = costume_q.get(actor).ok().and_then(|(w, k)| crate::costumes::dressed_up(w, k));
                options.extend(crate::costumes::self_options(dressed, queues_q.get(actor).is_ok_and(crate::costumes::pretending)));
                // (A werewolf under the full moon howls at it.)
                if sim.occult == Some(crate::sim::Occult::Werewolf) && crate::supernatural::full_moon_night(opp_q.2.minutes) {
                    options.push((
                        "Howl at the Moon".to_string(),
                        ActionKind::Outro { clips: &["a_werewolf_howlAtMoon_success"], then: None, secs: 6.0, stand_at: None, target: actor },
                    ));
                }
                // (Shift-clicked, the testing cheats on: theirs.)
                if crate::cheats::testing() && keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]) {
                    options.extend(cheat_options(actor, true));
                }
                if !options.is_empty() {
                    pie.submenus.clear();
                    pie.at = cursor;
                    open_pie(&mut commands, &mut pie, cursor, &sim.full_name(), actor, options);
                }
                return;
            }
            let mut options = Vec::new();
            if member {
                options.push((format!("Select {}", sim.first), ActionKind::GoHere(Vec2::NAN, 1)));
            }
            // (Asleep: woken, as the game's `Wake Up` on another.)
            if queues_q.get(t).is_ok_and(crate::interact::asleep) {
                options.push(("Wake Up".to_string(), ActionKind::WakeUp { target: t }));
            }
            let rel = rels.get(t);
            let target_member = members_q.contains(t);
            // (Someone at the door, rung and waiting: invited in, the game's "Invite Inside"; a
            // visitor about the place asked to leave.)
            if members_q.contains(actor) && !target_member {
                if door_q.get(t).is_ok_and(|d| d.since.is_some())
                    && let Some(si) = crate::social::social_index("Greet")
                {
                    options.push((INVITE_INSIDE.to_string(), ActionKind::Social { target: t, social: si }));
                }
                if company_q.get(t).is_ok_and(|c| c.2)
                    && let Some(si) = crate::social::social_index("Say Goodbye")
                {
                    options.push((ASK_TO_LEAVE.to_string(), ActionKind::Social { target: t, social: si }));
                }
            }
            // (A baby or toddler: picked up, put down, put in a crib; family's, or a friend's.)
            if sim.age.is_little() {
                let related = (member && target_member) || rel.friendship >= crate::carry::STRANGER_LIKING;
                let at = postures.get(actor).map_or(Vec3::ZERO, |p| p.1.translation());
                options.extend(carry_q.on_little(actor, actor_sim.age, at, t, related));
            }
            // (Playing pretend: another child asked to play too, `costumes`.)
            if queues_q.get(actor).is_ok_and(crate::costumes::pretending) {
                let dressed = costume_q.get(t).ok().and_then(|(w, k)| crate::costumes::dressed_up(w, k)).is_some();
                let busy = queues_q.get(t).is_ok_and(|q| crate::costumes::pretending(q) || q.0.front().is_some_and(|a| matches!(a.kind, ActionKind::PutOnCostume { .. })));
                let chest = objects.iter().any(|o| o.kind == ObjectKind::CostumeChest);
                options.extend(crate::costumes::ask_option(t, sim, dressed, busy, chest));
            }
            // (Talking in a group: someone they know called over to join it.)
            if convs.group(actor).is_some() && !convs.together(actor, t) && rels.0.contains_key(&t) && !sim.age.is_little() {
                options.push((crate::groups::INVITE_LABEL.to_string(), ActionKind::Social { target: t, social: crate::groups::INVITE }));
            }
            // (An opportunity's delivery to make to them: its words.)
            let delivery = opp_q.0.as_ref().and_then(|ui| {
                let opps = opp_q.1.single().ok().flatten();
                let i = crate::opportunities::delivery_for(&ui.data, opps, inv_q.get(actor).ok(), sim.id)?;
                let o = ui.data.opportunities.get(opps?.active[i].index)?;
                Some(if o.interaction.is_empty() { o.name.clone() } else { o.interaction.clone() })
            });
            // (Sat near each other: what can be said where they sit, the game's seated talk.)
            let posture = |e: Entity| postures.get(e).ok().map(|(a, tf, f)| (a, tf.translation(), f.map_or(1, |f| f.0)));
            let seated = matches!((posture(actor), posture(t)), (Some(a), Some(b)) if crate::seatedtalk::sat_together(a, b));
            // (Sat on the same sofa, or two grown-ups relaxing in the same double bed: a cuddle,
            // the game's seated one or its `BedCuddle`.)
            let spot = |e: Entity| crate::seatedtalk::cuddle_spot(queues_q.get(e).ok(), |o| objects.get(o).ok().map(|g| g.kind));
            let together = spot(actor).is_some() && spot(actor) == spot(t);
            let same_bed = together && spot(actor).is_some_and(|s| s.1) && actor_sim.age.is_grown() && sim.age.is_grown();
            let same_sofa = together && seated && !same_bed;
            // (Cuddling already: a kiss, or making out, the game's.)
            let cuddling = (same_sofa || same_bed) && cuddles_q.get(actor).is_ok_and(|c| c.with == t && c.accepted);
            pie.submenus.clear();
            for cat in crate::social::SocialCat::ALL {
                let list: Vec<(String, ActionKind)> = crate::social::all_socials()
                    .filter(|(_, s)| {
                        let cuddle = s.name == crate::seatedtalk::CUDDLE || (cuddling && crate::seatedtalk::WHILE_CUDDLING.contains(&s.name));
                        // (Lying in bed together: the cuddle, and WooHoo.)
                        if same_bed {
                            cuddle || matches!(s.effect, crate::social::SocialEffect::WooHoo | crate::social::SocialEffect::TryForBaby)
                        } else {
                            !seated || crate::social::seated_ok(s) || (same_sofa && cuddle)
                        }
                    })
                    // (A cuddle only sat on a sofa or lying in bed together, and not twice over.)
                    .filter(|(_, s)| s.name != crate::seatedtalk::CUDDLE || ((same_sofa || same_bed) && !cuddling))
                    .filter(|(_, s)| {
                        s.cat == cat
                            // (While cuddling, a kiss or making out is the couple's to have, as the
                            // game's `CuddleSeatedKiss`: their romance, not the talk's turn.)
                            && ((cuddling && crate::seatedtalk::WHILE_CUDDLING.contains(&s.name) && (rel.is_romance() || rel.romance >= s.min_romance)) || crate::social::available(
                                s,
                                &rel,
                                actor_sim,
                                sim,
                                target_member,
                                family.kin(actor_sim.id, sim.id).is_some(),
                                [crate::social::Side::of(actor, sides_q.get(actor).ok()), crate::social::Side::of(t, sides_q.get(t).ok())],
                            ))
                    })
                    // (Nothing more to teach a toddler who's learned it; homework helped with only
                    // when there's some.)
                    .filter(|(_, s)| match s.effect {
                        crate::social::SocialEffect::TeachWalk => !toddler_q.get(t).is_ok_and(|k| k.walks()),
                        crate::social::SocialEffect::TeachTalk => !toddler_q.get(t).is_ok_and(|k| k.talks()),
                        crate::social::SocialEffect::HelpHomework => hw_q.contains(t),
                        // (Callers are invited in from the top of the menu: "Invite Inside".)
                        crate::social::SocialEffect::Greet => false,
                        // (Catch with a ball about.)
                        crate::social::SocialEffect::PlayCatch => objects.iter().any(|o| o.kind == ObjectKind::Ball),
                        // (Peek-A-Boo with a toddler stood on the floor: not in arms, nor in the crib,
                        // nor at something, `ChildUtils.TestInteractionWithChildOnFloor`.)
                        crate::social::SocialEffect::PeekABoo => !off_floor_q.contains(t) && queues_q.get(t).is_ok_and(|q| q.0.is_empty()),
                        // (An opportunity's delivery to them, what it asks held.)
                        crate::social::SocialEffect::DeliverOpportunity => delivery.is_some(),
                        // (A ghost doesn't move in: the game's, for those not yet playable.)
                        crate::social::SocialEffect::MoveIn => !ghosts_q.contains(t),
                        // (A guest let in, in the evening or the night, not staying already.)
                        crate::social::SocialEffect::StayOver => {
                            company_q.get(t).is_ok_and(|c| c.2) && !door_q.contains(t) && !stay_q.contains(t) && crate::guests::stay_over_hour(opp_q.2.hour_f())
                        }
                        _ => true,
                    })
                    // (A delivery under the opportunity's own words: "Deliver Painting".)
                    .map(|(i, s)| (if s.effect == crate::social::SocialEffect::DeliverOpportunity { delivery.clone().unwrap_or_default() } else { s.name.to_string() }, ActionKind::Social { target: t, social: i }))
                    .collect();
                // (Those of a kind together, as the game's menus have them: "Ask About ›" Day,
                // Career...)
                let list = crate::social::grouped(list, |label, sub| {
                    pie.submenus.push((label.to_string(), sub));
                    submenu_kind(pie.submenus.len() - 1)
                });
                // (Sat together, the game's single-level menu: the friendly talk, at the top; in bed
                // together, the same.)
                if seated || same_bed {
                    options.extend(list);
                } else if !list.is_empty() {
                    options.push((format!("{} ›", cat.name()), submenu_kind(pie.submenus.len())));
                    pie.submenus.push((cat.name().to_string(), list));
                }
            }
            // (A cuddle on the sofa first, as the game's own interaction beside the talk.)
            for first in crate::seatedtalk::WHILE_CUDDLING.iter().rev().chain([&crate::seatedtalk::CUDDLE]) {
                if (seated || same_bed) && let Some(i) = options.iter().position(|o| o.0 == *first) {
                    let c = options.remove(i);
                    let at = options.iter().position(|o| !o.0.starts_with("Select")).unwrap_or(options.len());
                    options.insert(at, c);
                }
            }
            // (Both swimming: the pool's own socials, at the top.)
            if swim_q.contains(actor) && swim_q.contains(t) && !sim.age.is_little() {
                let at = options.iter().position(|o| !o.0.starts_with("Select")).unwrap_or(options.len());
                for (k, play) in crate::swim::PoolPlay::ALL.into_iter().enumerate().rev() {
                    options.insert(at, (play.label().to_string(), ActionKind::Social { target: t, social: crate::swim::POOL_SOCIAL + k }));
                }
            }
            // (One after their autograph: turned down, `careercelebs`.)
            if seekers_q.get(t).is_ok_and(|s| s.celeb == actor) {
                options.push((crate::careercelebs::DENY.to_string(), ActionKind::Social { target: t, social: usize::MAX - 9 }));
            }
            if crate::cheats::testing() && keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]) {
                options.extend(cheat_options(t, member));
            }
            let title = format!("{} ({})", sim.full_name(), rel.label_for(sim.female));
            pie.at = cursor;
            open_pie(&mut commands, &mut pie, cursor, &title, actor, options);
            // Remember which sim "Select" refers to.
            pie.options.iter_mut().for_each(|(l, k)| {
                if l.starts_with("Select") {
                    *k = ActionKind::Social { target: t, social: usize::MAX };
                }
            });
        } else if let Ok(obj) = objects.get(t) {
            let mut options: Vec<(String, ActionKind)> = Vec::new();
            if broken_q.contains(t) {
                let grown = actor_sim.age.is_grown() && actor_sim.age != crate::sim::Age::Child;
                if grown {
                    options.push((crate::interact::repair_of(obj.kind).0.to_string(), ActionKind::Repair { target: t }));
                }
                grey_stressed(&mut options, &mut [], &objects, why_not);
                open_object_pie(&mut commands, &mut pie, cursor, &format!("{} (broken)", obj.name), actor, options);
                return;
            }
            // A house phone: the phone's menu.
            if obj.kind == ObjectKind::Phone {
                commands.insert_resource(OpenPhone);
                return;
            }
            let usable = if obj.kind.suits(actor_sim) { interactions_for(obj.kind) } else { &[] };
            let plant = opp_q.3.get(t).ok();
            pie.submenus.clear();
            // (A crib: the little one held put in it, or the one in it picked up.)
            if obj.kind == ObjectKind::Crib {
                options.extend(carry_q.on_crib(actor, actor_sim.age, t));
            }
            // A bike: the trips its car would offer, for one the right size (`bicycles`), and
            // made the Sim's own.
            let bike = matches!(obj.kind, ObjectKind::Bicycle | ObjectKind::ChildBicycle);
            if bike {
                options.extend(crate::bicycles::options(actor_sim, t, obj.kind, preferred_q.get(actor).ok().map(|p| p.0), layout_ui.as_deref()));
            }
            // The household's car, as the game's `CarOwnable` offers it (to teens and up): to
            // work when it's nearly time, or to a community lot ("Go to Community Lot...").
            if (obj.kind == ObjectKind::Car || bike) && crate::bicycles::can_use(actor_sim, obj.kind) {
                pie.vehicle = Some(t);
                let clock = &opp_q.2;
                if let Ok(Some(job)) = jobs_q.get(actor)
                    && crate::careers::may_go_to_work(job, clock)
                {
                    options.push(("Go to Work".to_string(), ActionKind::GoToWork));
                }
                let lots: Vec<(String, ActionKind)> = (0..world.data.lots.len())
                    .filter(|&l| crate::visit::visitable(&world.data, l))
                    .map(|l| (crate::visit::place_name(&world.data, l), ActionKind::GoToLot { lot: l }))
                    .collect();
                // (The town's families' homes: where two families share a name, their streets.)
                let homes: Vec<(String, ActionKind)> = family_homes
                    .0
                    .iter()
                    .map(|(l, name)| {
                        let shared = family_homes.0.iter().filter(|(_, n)| n == name).count() > 1;
                        let street = world.data.lot_names.get(*l).filter(|s| shared && !s.is_empty());
                        let label = match street {
                            Some(s) => format!("The {name} Household ({s})"),
                            None => format!("The {name} Household"),
                        };
                        (label, ActionKind::GoToLot { lot: *l })
                    })
                    .collect();
                // (Those of the household about, to bring along.)
                let here = on_lot.get(actor).ok().map(|l| l.0);
                let company: Vec<String> = company_q
                    .iter()
                    .filter(|c| c.0 != actor && !c.1.age.is_little() && !c.2 && members_q.contains(c.0) && c.3.map(|l| l.0) == here)
                    .map(|c| c.1.full_name())
                    .collect();
                for (to, with, list) in [(TO_COMMUNITY_LOT, TO_COMMUNITY_LOT_WITH, lots), (VISIT_LOT, VISIT_LOT_WITH, homes)] {
                    if list.is_empty() {
                        continue;
                    }
                    options.push((format!("{to} ›"), submenu_kind(pie.submenus.len())));
                    pie.submenus.push((to.to_string(), list.clone()));
                    // ("...With...": who first, then where.)
                    if !company.is_empty() {
                        let mut who: Vec<(String, ActionKind)> = Vec::new();
                        let names: Vec<String> = if company.len() > 1 { std::iter::once(EVERYONE.to_string()).chain(company.iter().cloned()).collect() } else { company.clone() };
                        for name in names {
                            who.push((format!("{name} ›"), submenu_kind(pie.submenus.len() + 1 + who.len())));
                        }
                        options.push((format!("{with}... ›"), submenu_kind(pie.submenus.len())));
                        let names: Vec<String> = who.iter().map(|(n, _)| n.trim_end_matches(" ›").to_string()).collect();
                        pie.submenus.push((format!("{with}..."), who));
                        for name in names {
                            pie.submenus.push((format!("{with} {name}"), list.clone()));
                        }
                    }
                }
                // (Groceries: the grocery's Shop, while it's open.)
                let clock = &opp_q.2;
                if let Some((lot, task)) = (0..world.data.lots.len()).find_map(|l| {
                    crate::venues::world_lot_options(&world.data, l, clock.day(), clock.hour_f(), actor_sim.age).into_iter().find(|(label, _)| label == "Shop").map(|(_, t)| (l, t))
                }) {
                    options.push((GO_SHOPPING.to_string(), ActionKind::Visit { lot, activity: task }));
                }
            }
            // (The wall dancer: played with a cat of theirs that doesn't dislike them:
            // `walldancer`.)
            if obj.kind == ObjectKind::CatWallToy
                && !actor_sim.age.is_little()
                && let Ok((_, gtf, ..)) = pickable.get(t)
            {
                let ttf = gtf.compute_transform();
                let cats: Vec<(Entity, String)> = horses_q
                    .iter()
                    .filter(|(c, p)| p.kind == "ac" && pets_q.get(*c).ok().is_none_or(|x| x.2.is_none_or(|b| b.liking(actor_sim.id, x.3) >= crate::walldancer::MIN_LIKING)))
                    .map(|(c, p)| (c, p.name.clone()))
                    .collect();
                let here = pickable.get(actor).map_or(ttf.translation.xz(), |a| a.1.translation().xz());
                let slot = crate::walldancer::nearer_slot(&ttf, here);
                options.extend(crate::walldancer::options(t, slot, actor_sim.age == crate::sim::Age::Child, &cats, &mut pie.submenus, submenu_kind));
            }
            // (A hopscotch court: practice, join a game, or play with someone about: `hopscotch`.)
            if obj.kind == ObjectKind::Hopscotch
                && crate::hopscotch::can_play(actor_sim.age)
                && let Ok((_, gtf, ..)) = pickable.get(t)
            {
                let ctf = gtf.compute_transform();
                let n = courts_res.queue_len(t);
                let others: Vec<(Entity, String, (Vec2, Vec2))> = company_q
                    .iter()
                    .filter(|(o, s, ..)| *o != actor && crate::hopscotch::can_play(s.age) && !courts_res.has(t, *o))
                    .filter(|(o, ..)| pickable.get(*o).is_ok_and(|p| p.1.translation().distance(ctf.translation) < 30.0))
                    .map(|(o, s, ..)| (o, s.full_name(), crate::hopscotch::wait_spot(&ctf, n + 1)))
                    .collect();
                options.extend(crate::hopscotch::options(t, &courts_res, actor, crate::hopscotch::wait_spot(&ctf, n), &others, &mut pie.submenus, submenu_kind));
            }
            // (A seesaw: play on it, join the one on it, or seesaw with someone about: `seesaw`.)
            if obj.kind == ObjectKind::Seesaw
                && crate::seesaw::can_play(actor_sim.age)
                && let Ok((_, gtf, ..)) = pickable.get(t)
            {
                let stf = gtf.compute_transform();
                let here = pickable.get(actor).map_or(stf.translation.xz(), |a| a.1.translation().xz());
                let others: Vec<(Entity, String)> = company_q
                    .iter()
                    .filter(|(o, s, ..)| *o != actor && crate::seesaw::can_play(s.age) && !seesaws_res.on(*o))
                    .filter(|(o, ..)| pickable.get(*o).is_ok_and(|p| p.1.translation().distance(stf.translation) < crate::seesaw::ASK_WITHIN))
                    .map(|(o, s, ..)| (o, s.full_name()))
                    .collect();
                options.extend(crate::seesaw::options(t, &stf, &seesaws_res, actor, actor_sim, here, &others, &mut pie.submenus, submenu_kind));
            }
            // (A playground thing: playing on the playground, from one thing to the next, with
            // another free on the lot: `playground`.)
            // (Not from up a treehouse: they're playing there already.)
            if crate::playground::is_playground(obj.kind) && crate::playground::can_play(actor_sim.age) && !in_tree_q.contains(actor) {
                let lot = playground_q.get(t).ok().and_then(|p| p.2).map(|l| l.0);
                let cands: Vec<crate::playground::Candidate> = playground_q
                    .iter()
                    .filter(|(_, o, l, _)| crate::playground::is_playground(o.kind) && o.kind.usable_by(actor_sim.age) && l.map(|l| l.0) == lot)
                    .map(|(e, o, _, u)| crate::playground::candidate(actor, e, o.kind, u.and_then(|u| u.0), &seesaws_res, &treehouses_res, 0))
                    .collect();
                if crate::playground::offered(t, &cands) {
                    options.push((crate::playground::PLAY_ON_PLAYGROUND.to_string(), ActionKind::PlayOnPlayground { target: t }));
                }
            }
            // (A pet rock: played with or picked up, by its name: `petstones`.)
            if obj.kind == ObjectKind::PetStone
                && let Ok((_, gtf, ..)) = pickable.get(t)
            {
                let here = pickable.get(actor).map_or(gtf.translation().xz(), |p| p.1.translation().xz());
                options.extend(crate::petstones::options(t, &gtf.compute_transform(), &obj.name, actor_sim.age, here));
            }
            // (A flamingo or a gnome: kicked over, or stood up again: `ornaments`.)
            if obj.kind == ObjectKind::LawnOrnament
                && let Ok((_, gtf, ..)) = pickable.get(t)
            {
                let here = pickable.get(actor).map_or(gtf.translation().xz(), |p| p.1.translation().xz());
                let what = baked.0.catalog.iter().find(|c| c.objd == obj.objd).map_or(crate::ornaments::Ornament::Gnome, |c| crate::ornaments::Ornament::of(&c.script));
                options.extend(crate::ornaments::options(t, &gtf.compute_transform(), what, &obj.name, knocked_q.get(t).ok().copied(), actor_sim.age, here));
            }
            // (A board breaker: its boards to break, another kind while at it, someone at it
            // watched: `boardbreaker`.)
            if obj.kind == ObjectKind::BoardBreaker
                && let Ok((_, gtf, ..)) = pickable.get(t)
            {
                let here = pickable.get(actor).map_or(gtf.translation().xz(), |p| p.1.translation().xz());
                let level = writers.get(actor).map_or(0.0, |w| w.1.0.get("MartialArts").copied().unwrap_or(0.0));
                let moods = moods_q.get(actor).ok();
                let has = |k: crate::life::MoodletKind| moods.is_some_and(|m| m.has(k));
                let unwell = (has(crate::life::MoodletKind::Fatigued), has(crate::life::MoodletKind::HurtHand));
                options.extend(crate::boardbreaker::options(t, &gtf.compute_transform(), (actor, actor_sim), level, unwell, here, &breakers_res, &mut pie.submenus, submenu_kind));
            }
            // (A nectar maker: fruit in, squished, made into nectar, the bottles taken: `nectar`.)
            if obj.kind == ObjectKind::NectarMaker
                && let (Ok(m), Ok((_, gtf, ..)), Some(ui)) = (nectar_q.get(t), pickable.get(t), opp_q.0.as_ref())
            {
                let level = writers.get(actor).map_or(0.0, |w| w.1.0.get(crate::nectar::SKILL).copied().unwrap_or(0.0));
                options.extend(crate::nectar::options(t, &gtf.compute_transform(), m, actor_sim, level, inv_q.get(actor).ok(), recipes_q.get(actor).ok(), ui, &mut pie.submenus, submenu_kind));
            }
            // (A treehouse: in, out, playing, pretending and sleeping in it, calling the children
            // down: `treehouse`.)
            if obj.kind == ObjectKind::Treehouse
                && let (Ok((info, rules)), Ok((_, gtf, ..))) = (house_info_q.get(t), pickable.get(t))
            {
                let htf = gtf.compute_transform();
                // (Those about it, and whom they'd WooHoo or try for a baby with up there.)
                let near = |o: Entity| pickable.get(o).is_ok_and(|p| p.1.translation().xz().distance(htf.translation.xz()) < 40.0);
                let mut about = crate::treehouse::About::default();
                let wi = crate::social::social_index("WooHoo");
                let bi = crate::social::social_index("Try for Baby");
                for (o, s, ..) in company_q.iter().filter(|(o, ..)| *o != actor && near(*o)) {
                    about.sims.push((o, s.first.clone(), s.age, s.female, in_tree_q.contains(o)));
                    let rel = rels.get(o);
                    let ok = |i: Option<usize>| {
                        i.is_some_and(|i| {
                            crate::social::available(crate::social::social(i), &rel, actor_sim, s, members_q.contains(o), family.kin(actor_sim.id, s.id).is_some(), [crate::social::Side::of(actor, sides_q.get(actor).ok()), crate::social::Side::of(o, sides_q.get(o).ok())])
                        })
                    };
                    if ok(wi) {
                        about.woohoo.push((o, s.first.clone()));
                    }
                    if ok(bi) {
                        about.baby.push((o, s.first.clone()));
                    }
                }
                options.extend(crate::treehouse::options(t, &htf, (info, rules), &treehouses_res, (actor, actor_sim), in_tree_q.get(actor).ok(), &about, &mut pie.submenus, submenu_kind));
            }
            // (A stroller: out for a stroll with a little one of theirs, `strollers`.)
            if obj.kind == ObjectKind::Stroller
                && crate::strollers::can_push(actor_sim.age)
                && !queues_q.iter().any(|q| q.0.iter().any(|a| matches!(a.kind, ActionKind::Stroll { stroller, .. } if stroller == t)))
                && let Ok((_, gtf, ..)) = pickable.get(t)
            {
                let stf = gtf.compute_transform();
                let littles: Vec<(Entity, String)> = carry_q.strollable(actor).into_iter().filter(|(c, _)| sims.get(*c).is_ok_and(|s| s.1)).collect();
                options.extend(crate::strollers::options(t, &stf, &littles, &mut pie.submenus, submenu_kind));
            }
            // (The costume chest: dress up, play pretend, ask another child to join: `costumes`.)
            if obj.kind == ObjectKind::CostumeChest
                && crate::costumes::can_play(actor_sim.age)
                && let Ok((_, gtf, ..)) = pickable.get(t)
            {
                let ctf = gtf.compute_transform();
                let spot = crate::costumes::chest_spot(obj, &ctf);
                let dressed = costume_q.get(actor).ok().and_then(|(w, k)| crate::costumes::dressed_up(w, k));
                let playing = queues_q.get(actor).is_ok_and(crate::costumes::pretending);
                let others: Vec<(Entity, String)> = company_q
                    .iter()
                    .filter(|(o, s, ..)| *o != actor && s.age == crate::sim::Age::Child && !queues_q.get(*o).is_ok_and(crate::costumes::pretending))
                    .map(|(o, s, ..)| (o, s.full_name()))
                    .collect();
                options.extend(crate::costumes::chest_options(t, spot, dressed, playing, &others, &mut pie.submenus, submenu_kind));
            }
            // (A pet toy crate: its toys lying about put away: `toycrate`.)
            if obj.kind == ObjectKind::PetToyCrate && !actor_sim.age.is_little() {
                let loose = crate::toycrate::loose_toys(toy_objects_q.iter(), &baked);
                options.extend(crate::toycrate::crate_options(t, &loose));
            }
            // (A hitching post: "Tie Up" up on a horse; on foot, a horse about tied to it, or one
            // tied there untied: `hitching`.)
            if obj.kind == ObjectKind::HitchingPost
                && crate::riding::can_ride(actor_sim)
                && let Ok((_, gtf, ..)) = pickable.get(t)
            {
                let ptf = gtf.compute_transform();
                let riding = mounted_q.get(actor).ok().is_some_and(|m| m.up());
                let here: Vec<(Entity, usize)> = tied_q.iter().filter(|(_, x)| x.post == t).map(|(h, x)| (h, x.part)).collect();
                let tied_here: Vec<(Entity, String, Vec2)> = here.iter().filter_map(|(h, part)| pets_q.get(*h).ok().map(|p| (*h, p.0.name.clone(), crate::hitching::tie_spot(&ptf, *part).0))).collect();
                // (The household's grown horses, not tied up nor ridden.)
                let free: Vec<(Entity, String)> = horses_q
                    .iter()
                    .filter(|(h, p)| p.kind == "ah" && !tied_q.contains(*h) && !queues_q.iter().any(|q| crate::riding::riding_on(q) == Some(*h)))
                    .map(|(h, p)| (h, p.name.clone()))
                    .collect();
                let taken: Vec<usize> = here.iter().map(|x| x.1).collect();
                let part = crate::hitching::free_part(&taken).unwrap_or(0);
                options.extend(crate::hitching::post_options(t, part, riding, taken.len(), &free, &tied_here, &mut pie.submenus, submenu_kind));
            }
            // (A spring rider: a toddler of the household set on it by a teen or grown-up,
            // `springriders`.)
            if obj.kind == ObjectKind::SpringRider
                && crate::carry::can_carry(actor_sim.age)
                && let Ok((_, gtf, ..)) = pickable.get(t)
            {
                let rtf = gtf.compute_transform();
                let (held, about) = carry_q.toddlers(actor);
                let about: Vec<(Entity, String)> = about.into_iter().filter(|(c, _)| sims.get(*c).is_ok_and(|s| s.1)).collect();
                options.extend(crate::springriders::adult_options(t, &rtf, held.as_ref().map(|(c, n)| (*c, n.as_str())), &about, &mut pie.submenus, submenu_kind));
            }
            // (Training posts: up on a horse, "Train <Horse> For Racing"; on foot, "Watch" a horse
            // training there: `trainingposts`.)
            if obj.kind == ObjectKind::TrainingPosts
                && let Ok((_, gtf, ..)) = pickable.get(t)
            {
                let ptf = gtf.compute_transform();
                let riding = mounted_q.get(actor).ok().filter(|m| m.up()).and_then(|m| pets_q.get(m.horse).ok().map(|p| (m.horse, p.0, horse_skills_q.get(m.horse).ok())));
                let trainee = training_q.iter().find(|(_, tr)| tr.posts.contains(&t)).and_then(|(h, _)| pets_q.get(h).ok().map(|p| (h, p.0.name.as_str())));
                let here = pickable.get(actor).map_or(ptf.translation.xz(), |a| a.1.translation().xz());
                let level = writers.get(actor).map_or(0, |w| w.1.level("Riding"));
                let g = nav_grid.as_deref();
                let free = |p: Vec2| g.is_none_or(|g| g.cell_of(p).is_some_and(|(x, z)| !g.is_blocked(x, z)));
                options.extend(crate::trainingposts::sim_options(t, &ptf, actor_sim, level, riding, trainee, here, free));
            }
            // (A horse jump: "Jump" up on a horse, "Pick Up" its bars knocked down.)
            if obj.kind == ObjectKind::HorseJump
                && let (Ok(obs), Ok((_, gtf, ..))) = (obstacles_q.get(t), pickable.get(t))
            {
                let otf = gtf.compute_transform();
                let riding = mounted_q.get(actor).ok().filter(|m| m.up()).and_then(|m| pets_q.get(m.horse).ok().map(|p| (p.0, horse_skills_q.get(m.horse).ok())));
                options.extend(crate::horsejumps::options(t, obs, &otf, obj, actor_sim, riding));
            }
            let usable = if obj.kind == ObjectKind::Car || bike { &[] } else { usable };
            for (i, d) in usable.iter().enumerate() {
                if plant.is_some_and(|p| !crate::gardening::offers(p, d.special)) {
                    continue;
                }
                // (What the Sim may do to a plant: fertilize, revive, talk to it.)
                if plant.is_some() && !crate::gardening::sim_offers(actor_sim, writers.get(actor).map_or(0, |w| w.1.level("Gardening")), d.special) {
                    continue;
                }
                // Fertilizing: with which of their produce or fish ("Fertilize ›").
                if d.special == Special::Fertilize {
                    if let (Ok(inv), Some(ui)) = (inv_q.get(actor), opp_q.0.as_ref()) {
                        // (Each with how good it is, as the game's picker has it.)
                        let list: Vec<(String, ActionKind)> = crate::gardening::fertilizers(&ui.data, inv)
                            .map(|s| {
                                let how = crate::gardening::effectiveness(&ui.data, s).map(|v| format!(" ({})", crate::gardening::effectiveness_word(v))).unwrap_or_default();
                                (format!("{}: {}{how}", crate::gardening::FERTILIZE, s.name), ActionKind::Object { target: t, def: i })
                            })
                            .collect();
                        if !list.is_empty() {
                            options.push((format!("{} ›", crate::gardening::FERTILIZE), submenu_kind(pie.submenus.len())));
                            pie.submenus.push((crate::gardening::FERTILIZE.to_string(), list));
                        }
                        // (The whole garden with the best they've got.)
                        if crate::gardening::best_fertilizer(&ui.data, inv).is_some() {
                            options.push((crate::gardening::FERTILIZE_ALL.to_string(), ActionKind::Object { target: t, def: i }));
                        }
                    }
                    continue;
                }
                // (A tombstone's epitaph read once there is one; engraved where someone lies.)
                if (d.special == Special::ReadEpitaph && graves_q.get(t).ok().is_none_or(|g| g.epitaph.is_empty())) || (d.special == Special::Engrave && !graves_q.contains(t)) {
                    continue;
                }
                // A fireplace offers lighting when cold, the rest when lit.
                if matches!(obj.kind, ObjectKind::Fireplace | ObjectKind::FirePit | ObjectKind::Candle) && d.special != Special::NeuroticCheck && (d.special == Special::LightFire) == lit_q.contains(t) {
                    continue;
                }
                // (A Daredevil's play with the fire; an upgraded fire's colours, those it isn't,
                // under "Change Fire Color": `fireplace`.)
                if d.special == Special::ChangeFireColor {
                    if d.name == crate::fireplace::FireColor::Normal.name() {
                        let (up, now) = (upg_q.get(t).ok(), fire_colors_q.get(t).ok());
                        let list: Vec<(String, ActionKind)> = crate::interact::interactions_for(obj.kind)
                            .iter()
                            .enumerate()
                            .filter(|(_, c)| c.special == Special::ChangeFireColor && crate::fireplace::offers(c.special, actor_sim, up, now, c.name))
                            .map(|(k, c)| (c.name.to_string(), ActionKind::Object { target: t, def: k }))
                            .collect();
                        if !list.is_empty() {
                            options.push((format!("{} ›", crate::fireplace::CHANGE_COLOR), submenu_kind(pie.submenus.len())));
                            pie.submenus.push((crate::fireplace::CHANGE_COLOR.to_string(), list));
                        }
                    }
                    continue;
                }
                if !crate::fireplace::offers(d.special, actor_sim, None, None, d.name) {
                    continue;
                }
                // (A bubble bath with bubble bath in the house, a play with the duck with one.)
                if d.special.needs().is_some_and(|k| !objects.iter().any(|o| o.kind == k)) {
                    continue;
                }
                // (A snack sticking is what a purchase turns into, not one to choose.)
                if d.special == Special::VendStuck {
                    continue;
                }
                if d.special == Special::VampireOnly && actor_sim.occult != Some(crate::sim::Occult::Vampire) {
                    continue;
                }
                // (At a mirror, what's theirs: Admire Self the Snobs', Play with Mirror the children's.)
                if !crate::mirrors::offers(d.special, actor_sim) {
                    continue;
                }
                // (A Neurotic's Check Sink, Check Stove, Check Fireplace.)
                if !crate::neurotic::offers(d.special, actor_sim) {
                    continue;
                }
                // (Flush: while it needs one.)
                // (At an activity table: blocks for toddlers and children, a structure knocked
                // down by a child, greyed till one's built.)
                if obj.kind == ObjectKind::ActivityTable {
                    if !crate::blocks::offers(d.special, actor_sim) {
                        continue;
                    }
                    if d.special == Special::KnockDownBlocks && !block_structures.0.iter().any(|(tb, _, who)| *tb == t && *who != actor) {
                        let why = layout_ui.as_ref().and_then(|u| u.localize("Gameplay/Objects/Toys/ActivityTable:WaitForThemToBuild")).unwrap_or_else(|| "Wait for them to build something before knocking it down!".into());
                        options.push((d.name.to_string(), ActionKind::Greyed(why)));
                        continue;
                    }
                }
                // (A training dummy: not while worn out from it, `Practice`'s test.)
                if obj.kind == ObjectKind::TrainingDummy && moods_q.get(actor).is_ok_and(|m| m.has(crate::life::MoodletKind::Fatigued)) {
                    options.push((d.name.to_string(), ActionKind::Greyed(crate::martialarts::too_fatigued(&actor_sim.first))));
                    continue;
                }
                // (A snake charming basket's King Cobra: at level eight, while it's a garter snake,
                // greyed short of the money: `PurchaseKingCobra`.)
                if d.special == Special::BuyKingCobra {
                    let level = writers.get(actor).map_or(0.0, |w| w.1.0.get("SnakeCharming").copied().unwrap_or(0.0));
                    let funds = opp_q.4.as_ref().map_or(0, |h| h.funds);
                    match crate::snakecharm::cobra_offer(level, cobras_q.contains(t), funds, &actor_sim.first) {
                        Some(Ok(label)) => options.push((label, ActionKind::Object { target: t, def: i })),
                        Some(Err(why)) => options.push((format!("{} (§{})", crate::snakecharm::BUY_COBRA, crate::snakecharm::COBRA_COST), ActionKind::Greyed(why))),
                        None => {}
                    }
                    continue;
                }
                // (A chin-up bar: by their traits' name for it, not while worn out.)
                if obj.kind == ObjectKind::ChinUpBar {
                    let label = crate::chinup::label(&actor_sim.traits).to_string();
                    let tired = moods_q.get(actor).is_ok_and(|m| m.has(crate::life::MoodletKind::Fatigued));
                    options.push((label, if tired { ActionKind::Greyed(crate::chinup::TOO_TIRED.into()) } else { ActionKind::Object { target: t, def: i } }));
                    continue;
                }
                // (Being sick in it's never asked for: `nausea`; nor a book put back.)
                if matches!(d.special, Special::Vomit | Special::ReturnBook) {
                    continue;
                }
                if d.special == Special::Flush && !unflushed.0.contains_key(&t) {
                    continue;
                }
                // (A dollhouse whole: played with, or smashed in a temper; smashed: thrown away.)
                if obj.kind == ObjectKind::DollHouse {
                    let smashed = smashed_q.contains(t);
                    let temper = crate::dollhouse::may_smash(mood_q.get(actor).map_or(0.0, |m| m.0));
                    let ok = match d.special {
                        Special::SmashDollhouse => !smashed && temper,
                        Special::DisposeDollhouse => smashed,
                        _ => !smashed && crate::dollhouse::may_play(actor_sim),
                    };
                    if !ok {
                        continue;
                    }
                }
                // (An outdoor trash can: knocked over, set up again, rummaged through, as the game's
                // tests have it; whose it is decides.)
                if obj.kind == ObjectKind::OutdoorTrashCan {
                    let owner = can_owners.0.get(&t).cloned().unwrap_or_default();
                    let at_home = owner.lot.is_none();
                    let tipped = tipped_q.contains(t);
                    let ok = match d.special {
                        Special::KnockOverCan => !tipped && crate::trashcans::may_knock_over(actor_sim, at_home, crate::trashcans::enemy_of(rels, &owner)),
                        Special::PickUpCan => tipped && crate::trashcans::may_pick_up(actor_sim, at_home),
                        Special::Rummage => {
                            let employed = jobs_q.get(actor).ok().flatten().is_some();
                            let today = pickable.get(t).is_ok_and(|p| rummaged.today(opp_q.2.day(), p.1.translation()));
                            !tipped && crate::trashcans::may_rummage(actor_sim, at_home, owner.lived_in, employed, today)
                        }
                        _ => true,
                    };
                    if !ok {
                        continue;
                    }
                }
                // (A bed's sides given to the household: the game's `SetBedOwnership`, child and up.)
                if crate::bedowners::is_bed(obj.kind) && d.name == "Sleep" {
                    let list: Vec<(String, ActionKind)> = company_q
                        .iter()
                        .filter(|c| !c.2 && !c.1.age.is_little())
                        .map(|c| (c.1.full_name(), ActionKind::Object { target: t, def: i }))
                        .collect();
                    if !list.is_empty() {
                        options.push((format!("{SET_BED_OWNER}... ›"), submenu_kind(pie.submenus.len())));
                        pie.submenus.push((SET_BED_OWNER.to_string(), list));
                    }
                }
                // (Something swiped to give back: its list, `klepto`.)
                if d.special == Special::ReturnStolen {
                    let list: Vec<(String, ActionKind)> = crate::klepto::stolen(inv_q.get(actor).ok()).into_iter().map(|(_, name)| (name, ActionKind::Object { target: t, def: i })).collect();
                    if !list.is_empty() {
                        options.push((format!("{} ›", crate::klepto::RETURN), submenu_kind(pie.submenus.len())));
                        pie.submenus.push((crate::klepto::RETURN.to_string(), list));
                    }
                    continue;
                }
                // (A donation, the game's `DonateToCharity`: the Good's or Evil's, once a day, to
                // either of this week's two causes, as much as the household can spare.)
                if d.special == Special::Donate {
                    let day = opp_q.2.day();
                    let funds = opp_q.4.as_ref().map_or(0, |h| h.funds);
                    let mine = charities_q.get(actor).ok();
                    if crate::charity::gives(actor_sim, mine, day) && funds > crate::charity::AMOUNTS[2].0 {
                        let causes = crate::charity::causes_for(actor_sim, mine, day);
                        if mine.is_none_or(|c| c.causes != causes) {
                            commands.entity(actor).insert(crate::charity::Charities { causes: causes.clone(), chosen_on: day, gave_on: mine.and_then(|c| c.gave_on) });
                        }
                        for cause in &causes {
                            let name = crate::charity::cause_name(layout_ui.as_deref(), cause);
                            let title = crate::charity::menu_title(actor_sim, &name);
                            let list: Vec<(String, ActionKind)> = crate::charity::AMOUNTS.iter().filter(|(a, _)| funds > *a).map(|(a, _)| (format!("Donate §{a}"), ActionKind::Object { target: t, def: i })).collect();
                            options.push((format!("{title}... ›"), submenu_kind(pie.submenus.len())));
                            pie.submenus.push((title, list));
                        }
                    }
                    continue;
                }
                // (The TV turned on when it's off; off when it's been left on.)
                let (on, left) = tv_on.get(t).unwrap_or((false, false));
                if (d.special == Special::TvTurnOn && (on || left)) || (d.special == Special::TvTurnOff && !left) {
                    continue;
                }
                // (Strength training at the stereo: teens and up, as the game's.)
                if matches!(d.special, Special::StrengthWorkOut | Special::SpongeBath) && !(actor_sim.age == crate::sim::Age::Teen || actor_sim.age.is_grown()) {
                    continue;
                }
                // (A jungle gym's play a child's, its hanging out a teen's.)
                if !crate::interact::play_age_ok(d, obj.kind, actor_sim.age) {
                    continue;
                }
                // (At the computer, the traits' own: a Genius's problems, a Workaholic's job, a
                // Bookworm's club.)
                let work_to_do = club_q.get(actor).ok().and_then(|c| c.1).is_some_and(|w| w.0 > opp_q.2.minutes);
                // (Hacking's for the night hours.)
                if d.special == Special::Hack && !crate::computertraits::hack_hours(opp_q.2.hour_f()) {
                    continue;
                }
                // (Working from home out of work hours; overclocking a computer not upgraded yet.)
                if d.special == Special::WorkFromHome && !crate::computertraits::may_work_from_home(actor_sim, jobs_q.get(actor).ok().flatten(), work_to_do, &opp_q.2) {
                    continue;
                }
                if d.special == Special::Overclock && upg_q.get(t).is_ok_and(|u| u.has(crate::upgrades::Upgrade::Improved) || u.has(crate::upgrades::Upgrade::Unbreakable)) {
                    continue;
                }
                // (A policeman's reports, a journalist's stories, written up: `careermetrics`.)
                if d.special == Special::WriteReport {
                    if let Some(job) = jobs_q.get(actor).ok().flatten() {
                        for (label, names) in crate::careermetrics::writing_options(job) {
                            match names {
                                None => options.push((label, ActionKind::Object { target: t, def: i })),
                                Some(names) => {
                                    let list = names.into_iter().map(|n| (n, ActionKind::Object { target: t, def: i })).collect();
                                    options.push((format!("{label} ›"), submenu_kind(pie.submenus.len())));
                                    pie.submenus.push((label, list));
                                }
                            }
                        }
                    }
                    continue;
                }
                // (A Technophobe's sabotage: of what still works.)
                if d.special == Special::Sabotage && !crate::sabotage::offers(actor_sim, obj.kind, false, upg_q.get(t).is_ok_and(|u| u.has(crate::upgrades::Upgrade::Unbreakable))) {
                    continue;
                }
                // (The forums, the blog, a Frugal Sim's coupons: `forums`.)
                if !crate::forums::offers(d.special, actor_sim, posts_q.get(actor).is_ok_and(|p| !p.0.is_empty()), coupons.any_store()) {
                    continue;
                }
                if !crate::computertraits::offers(d.special, actor_sim, jobs_q.get(actor).ok().flatten(), club_q.get(actor).is_ok_and(|c| c.0), work_to_do) {
                    continue;
                }
                // (Art scanned by an Art Appraiser, the scanner ready: `careermetrics`.)
                if d.special == Special::ScanArt && !crate::careermetrics::may_scan_art(jobs_q.get(actor).ok().flatten(), opp_q.2.minutes) {
                    continue;
                }
                // Chess, as the game's table offers it: practice alone, or a game with whoever's
                // there alone ("Play Chess With Bella Goth"); "Play Chess With..." anyone about,
                // with both chairs free; a game watched while there's one (and they're not in it).
                // (Played in the chair at it: not on the chair's own menu.)
                if matches!(d.special, Special::PlayChess | Special::ChessMatch) && obj.kind != ObjectKind::Chess {
                    continue;
                }
                if d.special == Special::WatchChess && !chess.watchable(t, actor) {
                    continue;
                }
                // A door of their own home: locked for everybody, all but themselves or the
                // household, or all but the Sims picked; or unlocked (the game's "Lock...").
                if d.special == Special::LockDoor {
                    use crate::doorlocks as dl;
                    if lot_objects_q.contains(t) || actor_sim.age.is_little() || actor_sim.age == crate::sim::Age::Child {
                        continue;
                    }
                    let lock = locks_q.get(t).ok();
                    if lock.is_some() {
                        options.push((dl::UNLOCK.to_string(), ActionKind::Object { target: t, def: i }));
                    }
                    let mut list: Vec<(String, ActionKind)> = [dl::EVERYBODY, dl::BUT_ME, dl::BUT_HOUSEHOLD]
                        .into_iter()
                        .filter(|l| !lock.is_some_and(|k| k.is(l, actor_sim)))
                        .map(|l| (l.to_string(), ActionKind::Object { target: t, def: i }))
                        .collect();
                    let here = on_lot.get(actor).ok().map(|l| l.0);
                    let picks: Vec<(String, ActionKind)> = company_q
                        .iter()
                        .filter(|c| c.3.map(|l| l.0) == here && !c.1.age.is_little())
                        .map(|c| (dl::picker_label(c.1, lock), ActionKind::Object { target: t, def: i }))
                        .collect();
                    if !picks.is_empty() {
                        list.push((format!("{}... ›", dl::SPECIFY), submenu_kind(pie.submenus.len() + 1)));
                    }
                    options.push((format!("{}... ›", dl::LOCK), submenu_kind(pie.submenus.len())));
                    pie.submenus.push((dl::LOCK.to_string(), list));
                    if !picks.is_empty() {
                        pie.submenus.push((dl::SPECIFY.to_string(), picks));
                    }
                    // The home's front door picked ("Set as Front Door"), or put back to the
                    // one nearest the street; and the front door's bell changed by a handy Sim
                    // ("Change Doorbell...", the bell they have left off).
                    use crate::frontdoor as fd;
                    let (front, bell) = (&front_doors.0, &front_doors.1);
                    let set_here = building.as_deref().is_some_and(|b| b.front == Some(t));
                    if set_here {
                        options.push((fd::UNSET.to_string(), ActionKind::Object { target: t, def: i }));
                    } else if fd::settable(building.as_deref(), t, set_here) {
                        options.push((fd::SET.to_string(), ActionKind::Object { target: t, def: i }));
                    }
                    if front.0 == Some(t) && writers.get(actor).is_ok_and(|(_, skills, _)| skills.level("Handiness") >= fd::LEVEL) {
                        let bells: Vec<(String, ActionKind)> = fd::BELLS
                            .iter()
                            .enumerate()
                            .filter(|(n, _)| *n != bell.0 as usize)
                            .map(|(n, b)| (b.0.to_string(), ActionKind::Upgrade { target: t, bit: fd::bell_bit(n as u8) }))
                            .collect();
                        options.push((format!("{} ›", fd::CHANGE), submenu_kind(pie.submenus.len())));
                        pie.submenus.push((fd::CHANGE.to_string(), bells));
                    }
                    continue;
                }
                // (The testing cheats' own, while they're on; posting from the inventory's menu.)
                if d.special == Special::MakeAllHappy && !crate::cheats::testing() || d.special == Special::PostAway {
                    continue;
                }
                // A lamp: turned on or off, left to the dark ("Auto-Lights..."), or set brighter or
                // dimmer; it, its room's, or all the lot's (the game's light menus).
                if d.special == Special::LightSwitch {
                    use crate::lights as li;
                    let lit = lamps_q.get(t).is_ok_and(|l| l.lit);
                    let scopes = || li::SCOPES.iter().map(|s| (s.0.to_string(), ActionKind::Object { target: t, def: i })).collect::<Vec<_>>();
                    for menu in [if lit { li::TURN_OFF } else { li::TURN_ON }, li::AUTO] {
                        options.push((format!("{menu}... ›"), submenu_kind(pie.submenus.len())));
                        pie.submenus.push((menu.to_string(), scopes()));
                    }
                    let first = pie.submenus.len() + 1;
                    let list = li::INTENSITIES.iter().enumerate().map(|(k, n)| (format!("{}... ›", n.0), submenu_kind(first + k))).collect();
                    options.push((format!("{}... ›", li::SET_INTENSITY), submenu_kind(pie.submenus.len())));
                    pie.submenus.push((li::SET_INTENSITY.to_string(), list));
                    for n in li::INTENSITIES {
                        pie.submenus.push((n.0.to_string(), scopes()));
                    }
                    continue;
                }
                // A high chair: a toddler of the family put in it ("Put Lucy in High Chair"), fed
                // and taken out once one's sat there.
                if obj.kind == ObjectKind::HighChair {
                    if !crate::highchair::suits(d, actor_sim) || d.special == Special::HighChairSit {
                        continue;
                    }
                    let here = on_lot.get(actor).ok().map(|l| l.0);
                    // (Who's sat in it, and whether eating.)
                    let sat = company_q.iter().filter(|c| c.1.age == crate::sim::Age::Toddler).find_map(|c| {
                        let a = queues_q.get(c.0).ok()?.0.front()?;
                        match a.kind {
                            ActionKind::Object { target, def } if target == t && !a.cancel => {
                                interactions_for(obj.kind).get(def).map(|d| (c.0, d.special, matches!(a.phase, crate::interact::Phase::Running(_))))
                            }
                            _ => None,
                        }
                    });
                    match d.special {
                        Special::PutInHighChair => {
                            if sat.is_some() {
                                continue;
                            }
                            let toddlers = company_q
                                .iter()
                                .filter(|c| c.3.map(|l| l.0) == here)
                                .map(|c| (c.0, c.1, members_q.contains(c.0) || family.kin(actor_sim.id, c.1.id).is_some()));
                            for (_, name) in crate::highchair::sittable(toddlers) {
                                options.push((format!("{} {name} {}", crate::highchair::PUT_IN, crate::highchair::IN_HIGH_CHAIR), ActionKind::Object { target: t, def: i }));
                            }
                        }
                        // (Fed once they're sat in it, not eating already.)
                        Special::GiveBabyFood if sat.is_some_and(|s| s.1 == Special::HighChairSit && s.2) => options.push((d.name.to_string(), ActionKind::Object { target: t, def: i })),
                        Special::TakeOutOfHighChair if sat.is_some_and(|s| s.2) => options.push((d.name.to_string(), ActionKind::Object { target: t, def: i })),
                        _ => {}
                    }
                    continue;
                }
                // A potty chair: sat on by toddlers; a grown-up's to empty once used, and to
                // "Potty Train..." the family's toddlers not yet trained on.
                if obj.kind == ObjectKind::PottyChair {
                    if !crate::potty::suits(d, actor_sim) || (d.special == Special::EmptyPotty && !potties.needs_emptying(t)) || d.special == Special::PottyLesson {
                        continue;
                    }
                    if d.special == Special::PottyTrain {
                        let here = on_lot.get(actor).ok().map(|l| l.0);
                        let toddlers = company_q
                            .iter()
                            .filter(|c| c.3.map(|l| l.0) == here)
                            .map(|c| (c.0, c.1, members_q.contains(c.0) || family.kin(actor_sim.id, c.1.id).is_some()));
                        let list: Vec<(String, ActionKind)> = crate::potty::trainable(&potties, toddlers)
                            .into_iter()
                            .map(|(_, name)| (format!("{} {name}", crate::potty::POTTY_TRAIN), ActionKind::Object { target: t, def: i }))
                            .collect();
                        match list.len() {
                            0 => {}
                            1 => options.extend(list),
                            _ => {
                                options.push((format!("{}... ›", crate::potty::POTTY_TRAIN), submenu_kind(pie.submenus.len())));
                                pie.submenus.push((crate::potty::POTTY_TRAIN.to_string(), list));
                            }
                        }
                        continue;
                    }
                }
                // (An instrument played for tips outdoors or on a community lot, as the game's;
                // watched while someone else is playing it.)
                if d.special == Special::PlayForTips {
                    if music.tips_ok(t) {
                        options.push((crate::tips::PLAY_FOR_TIPS.to_string(), ActionKind::Object { target: t, def: i }));
                    }
                    continue;
                }
                if d.special == Special::DanceToMusic && !music.danceable(t, actor) {
                    continue;
                }
                if d.special == Special::WatchMusic && !music.watchable(t, actor) {
                    continue;
                }
                // (A hot beverage machine's: their favourite drink by name, others to try, and
                // serving; a tray's, its next cup by name.)
                if matches!(obj.kind, ObjectKind::HotBeverage | ObjectKind::DrinkTray)
                    && let Some(ui) = opp_q.0.as_ref()
                {
                    let n = &ui.data.drinks;
                    let kind = ActionKind::Object { target: t, def: i };
                    match d.special {
                        Special::ServeDrinks => options.push((crate::hotdrinks::serve_label(n, &actor_sim.traits), kind)),
                        Special::GrabDrink => {
                            if let Some(c) = trays_q.get(t).ok().and_then(|tr| tr.cups.first()) {
                                options.push((crate::hotdrinks::drink_label(n, &actor_sim.traits, &c.0), kind));
                            }
                        }
                        _ => {
                            options.push((crate::hotdrinks::drink_label(n, &actor_sim.traits, &crate::hotdrinks::favorite(n, actor_sim.id)), kind.clone()));
                            let list: Vec<(String, ActionKind)> =
                                crate::hotdrinks::others(n, actor_sim.id, crate::hotdrinks::TRY_ANOTHER, &mut rand::rng()).into_iter().map(|name| (name, kind.clone())).collect();
                            if !list.is_empty() {
                                options.push((format!("{} ›", n.try_else), submenu_kind(pie.submenus.len())));
                                pie.submenus.push((n.try_else.clone(), list));
                            }
                        }
                    }
                    continue;
                }
                // (Daydreaming: only while relaxing in this bed, as the game's `RelaxingPosture`
                // offers it.)
                if d.special == Special::Daydream && !queues_q.get(actor).is_ok_and(|q| crate::daydream::relaxing_in(q, t, obj.kind)) {
                    continue;
                }
                // (The compositions they know, to perform: by teens and up.)
                if d.special == Special::Perform {
                    let (Some(ui), Some(sk), Ok((_, skills, _))) = (opp_q.0.as_ref(), d.skill, writers.get(actor)) else { continue };
                    if !(actor_sim.age == crate::sim::Age::Teen || actor_sim.age.is_grown()) || music.playing.contains_key(&t) {
                        continue;
                    }
                    let list: Vec<(String, ActionKind)> = crate::instruments::known(&ui.data, sk, skills.level(sk), &actor_sim.traits, actor_sim.id)
                        .into_iter()
                        .map(|s| (ui.data.compositions[s].name.clone(), ActionKind::Object { target: t, def: i }))
                        .collect();
                    if !list.is_empty() {
                        options.push((format!("{}... ›", crate::instruments::PERFORM), submenu_kind(pie.submenus.len())));
                        pie.submenus.push((crate::instruments::PERFORM.to_string(), list));
                    }
                    continue;
                }
                // (Someone they've a romance with here, to play a song they know to.)
                if d.special == Special::Serenade {
                    let (Some(ui), Some(sk), Ok((_, skills, _))) = (opp_q.0.as_ref(), d.skill, writers.get(actor)) else { continue };
                    if music.playing.contains_key(&t) || crate::instruments::known(&ui.data, sk, skills.level(sk), &actor_sim.traits, actor_sim.id).is_empty() {
                        continue;
                    }
                    let list: Vec<(String, ActionKind)> = listeners.of(actor, rels).into_iter().map(|(_, name)| (name, ActionKind::Object { target: t, def: i })).collect();
                    if !list.is_empty() {
                        options.push((format!("{}... ›", crate::serenade::SERENADE), submenu_kind(pie.submenus.len())));
                        pie.submenus.push((crate::serenade::SERENADE.to_string(), list));
                    }
                    continue;
                }
                if d.special == Special::PlayChess {
                    let players = chess.players(t);
                    if players.contains(&actor) {
                        continue;
                    }
                    let label = match players.as_slice() {
                        [one] => sims.get(*one).map_or(crate::chess::PRACTICE.to_string(), |s| format!("{} {}", crate::chess::PLAY_WITH, s.0.full_name())),
                        _ => crate::chess::PRACTICE.to_string(),
                    };
                    options.push((label, ActionKind::Object { target: t, def: i }));
                    let here = on_lot.get(actor).ok().map(|l| l.0);
                    let list: Vec<(String, ActionKind)> = company_q
                        .iter()
                        .filter(|c| c.0 != actor && !c.1.age.is_little() && c.3.map(|l| l.0) == here && !players.contains(&c.0))
                        .map(|c| (c.1.full_name(), ActionKind::Object { target: t, def: i }))
                        .collect();
                    if players.is_empty() && chess.free_chairs(t) >= 2 && !list.is_empty() {
                        options.push((format!("{}... ›", crate::chess::PLAY_WITH), submenu_kind(pie.submenus.len())));
                        pie.submenus.push((crate::chess::PLAY_WITH.to_string(), list));
                    }
                    continue;
                }
                // The TV's channels: "Change to..." one of those the set gets, as the game's.
                if d.special == Special::TurnOnTv {
                    let level = tv_levels.get(t).map_or(2, |l| l.0);
                    let list: Vec<(String, ActionKind)> = crate::tvchannels::channels_for(level).map(|(_, c)| (c.name.to_string(), ActionKind::Object { target: t, def: i })).collect();
                    options.push((format!("{CHANGE_CHANNEL}... ›"), submenu_kind(pie.submenus.len())));
                    pie.submenus.push((CHANGE_CHANNEL.to_string(), list));
                }
                // (Online, someone they know who isn't here nor one of the household: the game's
                // "Chat...", `CanSimBeChattedWith`.)
                if d.special == Special::ChatOnline {
                    let here = on_lot.get(actor).ok().map(|l| l.0);
                    let present = |o: Entity| company_q.get(o).is_ok_and(|c| c.3.map(|l| l.0) == here);
                    let mut list: Vec<(String, ActionKind)> = rels
                        .0
                        .keys()
                        .filter(|o| **o != actor && !present(**o))
                        .filter_map(|o| sims.get(*o).ok())
                        .filter(|(s, member, _)| !member && s.age != crate::sim::Age::Toddler && crate::chatonline::may_chat(actor_sim, s, true))
                        .map(|(s, ..)| (s.full_name(), ActionKind::Object { target: t, def: i }))
                        .collect();
                    list.sort_by(|a, b| a.0.cmp(&b.0));
                    if !list.is_empty() {
                        options.push((format!("{CHAT_WITH}... ›"), submenu_kind(pie.submenus.len())));
                        pie.submenus.push((CHAT_WITH.to_string(), list));
                    }
                }
                if d.special == Special::Homework && !hw_q.contains(actor) {
                    continue;
                }
                // (Another's homework of the same school further along, to copy: `rabbitholes`.)
                if d.special == Special::Homework
                    && let Ok(mine) = hw_q.get(actor)
                {
                    let here = company_q.get(actor).ok().and_then(|c| c.3.map(|l| l.0));
                    for (e, s, _, lot) in company_q.iter() {
                        let busy = queues_q.get(e).is_ok_and(crate::rabbitholes::doing_homework);
                        if e != actor && lot.map(|l| l.0) == here && hw_q.get(e).is_ok_and(|theirs| crate::rabbitholes::copyable((actor_sim.age, mine.0), (s.age, theirs.0, busy))) {
                            options.push((crate::rabbitholes::copy_label(&s.first), ActionKind::Object { target: t, def: i }));
                        }
                    }
                }
                // A terrarium, as the game's: "Stock" it with one of the pack's species of its kind
                // (empty), fill its dish, watch its pet, its pet's info, mourn a dead one.
                if matches!(obj.kind, ObjectKind::Terrarium | ObjectKind::BirdCage)
                    && let Some(g) = opp_q.0.as_deref()
                {
                    let (pet, food, tkind) = terra_q.get(t).unwrap_or((None, None, None));
                    let funds = opp_q.4.as_ref().map_or(0, |h| h.funds);
                    let live = pet.filter(|p| !p.dead);
                    match d.special {
                        Special::StockTerrarium if pet.is_none() => {
                            let kind = tkind.map_or("Turtles", |k| k.0);
                            let list: Vec<(String, ActionKind)> = crate::terrarium::stockable(g, kind).into_iter().filter(|p| funds >= p.max_value as i64).map(|p| (crate::terrarium::stock_label(p), ActionKind::Object { target: t, def: i })).collect();
                            if list.is_empty() {
                                options.push((crate::terrarium::STOCK.to_string(), ActionKind::Greyed("Insufficient funds".into())));
                            } else {
                                options.push((format!("{} ›", crate::terrarium::STOCK), submenu_kind(pie.submenus.len())));
                                pie.submenus.push((crate::terrarium::STOCK.to_string(), list));
                            }
                        }
                        Special::FillTerrarium if pet.is_none_or(|p| !p.dead) => {
                            let now = pet.map(|p| p.food).or(food.map(|f| f.0)).unwrap_or(0);
                            let cost = crate::terrarium::fill_cost(now);
                            let label = match live {
                                Some(p) => format!("Fill {}'s Food (§{cost})", p.called(g)),
                                None => format!("Fill Food (§{cost})"),
                            };
                            if now >= crate::terrarium::FOOD_SERVINGS {
                                options.push((label, ActionKind::Greyed("Food dish is already full.".into())));
                            } else if funds < cost {
                                options.push((label, ActionKind::Greyed("Not enough funds.".into())));
                            } else {
                                options.push((label, ActionKind::Object { target: t, def: i }));
                            }
                        }
                        Special::WatchMinorPet if live.is_some() => options.push((format!("Watch {}", live.unwrap().called(g)), ActionKind::Object { target: t, def: i })),
                        Special::MinorPetInfo if pet.is_some() => options.push((format!("Show {} Info", pet.unwrap().called(g)), ActionKind::Object { target: t, def: i })),
                        Special::Scrub if pet.is_some() && opp_q.8.get(t).is_ok_and(|s| s.2.is_some_and(|g| g.needs_cleaning())) => {
                            let home = if obj.kind == ObjectKind::BirdCage { "Cage" } else { "Terrarium" };
                            options.push((format!("Clean {}'s {home}", pet.unwrap().called(g)), ActionKind::Object { target: t, def: i }))
                        }
                        // (A large bird: talked with once it can talk, and taught the ways it can't.)
                        Special::TalkWithBird if live.is_some_and(|p| p.talker(g) && !p.known().is_empty()) => {
                            options.push((format!("Talk With {}", live.unwrap().called(g)), ActionKind::Object { target: t, def: i }))
                        }
                        Special::TeachBirdToTalk if live.is_some_and(|p| p.talker(g) && !p.unknown().is_empty()) => {
                            let list = live.unwrap().unknown().into_iter().map(|w| (w.to_string(), ActionKind::Object { target: t, def: i })).collect();
                            options.push((format!("{} ›", crate::terrarium::TEACH_TO_TALK), submenu_kind(pie.submenus.len())));
                            pie.submenus.push((crate::terrarium::TEACH_TO_TALK.to_string(), list));
                        }
                        Special::MournMinorPet if pet.is_some_and(|p| p.dead) => options.push((format!("Mourn {}", pet.unwrap().called(g)), ActionKind::Object { target: t, def: i })),
                        _ => {}
                    }
                    continue;
                }
                // A fish bowl, as the game's: "Stock" it with a fish from their inventory, or a
                // goldfish bought (greyed when there's neither).
                if d.special == Special::PlaceFish {
                    let Some(g) = opp_q.0.as_deref() else { continue };
                    if bowl_q.contains(t) {
                        continue;
                    }
                    let mut list: Vec<(String, ActionKind)> = inv_q
                        .get(actor)
                        .map(|inv| inv.0.iter().filter(|s| s.kind == crate::inventory::ItemKind::Fish).map(|s| (crate::fishbowl::stock_label(g, s), ActionKind::Object { target: t, def: i })).collect())
                        .unwrap_or_default();
                    let price = crate::fishbowl::goldfish_price(g);
                    if opp_q.4.as_ref().is_some_and(|h| h.funds >= price) {
                        list.push((format!("{} - §{price}", crate::fishbowl::BUY_GOLDFISH), ActionKind::Object { target: t, def: i }));
                    }
                    if list.is_empty() {
                        options.push((crate::fishbowl::STOCK.to_string(), ActionKind::Greyed("Insufficient funds".into())));
                    } else {
                        options.push((format!("{} ›", crate::fishbowl::STOCK), submenu_kind(pie.submenus.len())));
                        pie.submenus.push((crate::fishbowl::STOCK.to_string(), list));
                    }
                    continue;
                }
                // (A live fish taken out or fed; a dead one only cleaned out.)
                let fish = bowl_q.get(t).ok();
                if matches!(d.special, Special::TakeFish | Special::FeedFish) && !fish.is_some_and(|b| !b.dead) {
                    continue;
                }
                if d.special == Special::CleanBowl && !fish.is_some_and(|b| b.dead) {
                    continue;
                }
                // (The bowl's fish by its name, or its kind: "Feed Minnow", "Scoop Out Bubbles",
                // "Dispose of Minnow"; and a live one named, or renamed.)
                if let (Some(b), Some(g)) = (fish, opp_q.0.as_deref())
                    && matches!(d.special, Special::TakeFish | Special::FeedFish | Special::CleanBowl)
                {
                    let verb = match d.special {
                        Special::TakeFish => "Scoop Out",
                        Special::FeedFish => "Feed",
                        _ => "Dispose of",
                    };
                    options.push((format!("{verb} {}", b.called(g)), ActionKind::Object { target: t, def: i }));
                    if d.special == Special::FeedFish {
                        let label = match &b.name {
                            Some(n) => format!("{}{n}", crate::fishbowl::RENAME),
                            None => format!("{}{}", crate::fishbowl::GIVE_NAME, crate::fishbowl::species(g, &b.fish.key)),
                        };
                        options.push((label, ActionKind::Object { target: t, def: i }));
                    }
                    continue;
                }
                // Fishing: with the bait used last, if they've some ("Fish with Apple (Minnow)",
                // the fish it's known for); or "Choose Bait...", none or one of those held.
                if d.special == Special::Fish
                    && let (Ok(inv), Some(ui)) = (inv_q.get(actor), opp_q.0.as_ref())
                {
                    let level = writers.get(actor).map_or(0, |w| w.1.level("Fishing"));
                    let journal = journals_q.get(actor).ok();
                    let known = |s: &crate::inventory::Stack| crate::bait::known_for(&ui.data, journal, &s.key);
                    let last = journal.and_then(|j| j.bait.as_ref()).and_then(|b| crate::bait::held(inv, b, level));
                    options.push((last.map_or(d.name.to_string(), |s| crate::bait::fish_with(s, known(s))), ActionKind::Object { target: t, def: i }));
                    let baits = crate::bait::baits(inv, level);
                    if !baits.is_empty() {
                        let mut list = vec![(crate::bait::NO_BAIT.to_string(), ActionKind::Object { target: t, def: i })];
                        list.extend(baits.into_iter().map(|s| (crate::bait::fish_with(s, known(s)), ActionKind::Object { target: t, def: i })));
                        options.push((format!("{}... ›", crate::bait::CHOOSE_BAIT), submenu_kind(pie.submenus.len())));
                        pie.submenus.push((crate::bait::CHOOSE_BAIT.to_string(), list));
                    }
                    continue;
                }
                // (An empty trash can has nothing to take out.)
                if d.special == Special::Leftovers && leftovers.0.is_empty() {
                    continue;
                }
                // (The paper's coupon: the Frugal's to clip, once.)
                if d.special == Special::ClipCoupon && !coupons.offers(actor_sim, t) {
                    continue;
                }
                // (A fridge cleaned out with something in it gone off: teens and up.)
                if d.special == Special::CleanOutFridge
                    && (!leftovers.any_spoiled(opp_q.2.minutes, fridge_keeps.0) || !(actor_sim.age == crate::sim::Age::Teen || actor_sim.age.is_grown()))
                {
                    continue;
                }
                // The leftovers in the fridge, each dish once ("Eat Leftovers..."), as the game's
                // `Fridge_EatLeftovers` lists them.
                if d.special == Special::Leftovers {
                    let Some(ui) = opp_q.0.as_ref() else { continue };
                    let mut list: Vec<(String, ActionKind)> = Vec::new();
                    for (n, key) in leftovers.0.iter().enumerate() {
                        let Some(r) = ui.data.recipes.iter().find(|r| &r.key == key) else { continue };
                        // (Those gone off, as the game's list shows them.)
                        let name = if leftovers.spoiled(n, opp_q.2.minutes, fridge_keeps.0) { format!("{} (Spoiled)", r.name) } else { r.name.clone() };
                        if !list.iter().any(|(l, _)| *l == name) {
                            list.push((name, ActionKind::Object { target: t, def: i }));
                        }
                    }
                    if !list.is_empty() {
                        options.push((format!("{LEFTOVERS} ›"), submenu_kind(pie.submenus.len())));
                        pie.submenus.push((LEFTOVERS.to_string(), list));
                    }
                    continue;
                }
                // A sprinkler: on or off, and played in while it's on.
                let on = sprinkling.contains(t);
                if (d.special == Special::SprinklerOn && on) || (matches!(d.special, Special::SprinklerOff | Special::PlayInSprinkler) && !on) {
                    continue;
                }
                if d.special == Special::EmptyTrash && !trash_q.get(t).is_ok_and(|f| f.0 > 0) {
                    continue;
                }
                // (The laundry's steps as it stands: a load on when there are clothes to wash, the
                // wet clothes out once washed, the dry ones once dry.)
                if !laundry.offers(d.special, obj.kind, t) {
                    continue;
                }
                // A stereo: on or off, and "Change to..." each of the game's stations (there and
                // then, as its `ChangeStation` is), beside Turn On or Turn Off.
                if obj.kind == ObjectKind::Stereo && matches!(d.special, Special::StereoOn | Special::StereoOff) {
                    let on = opp_q.8.get(t).ok().and_then(|s| s.0);
                    if d.special == Special::StereoOn {
                        let current = on.and_then(|o| o.0.clone());
                        let list: Vec<(String, ActionKind)> = crate::music::stations(opp_q.7.as_deref())
                            .into_iter()
                            .filter(|(k, _)| current.as_deref() != Some(*k))
                            .map(|(_, name)| (name, ActionKind::Object { target: t, def: i }))
                            .collect();
                        if !list.is_empty() {
                            options.push((format!("{CHANGE_STATION} ›"), submenu_kind(pie.submenus.len())));
                            pie.submenus.push((CHANGE_STATION.to_string(), list));
                        }
                    }
                    // (Turned on: its volume, and a song skipped, there and then, as the game's
                    // `ChangeVolume` and `SkipSong` are.)
                    if d.special == Special::StereoOff && on.is_some() {
                        let current = opp_q.8.get(t).ok().and_then(|s| s.3).map_or(1, |v| v.0);
                        let list: Vec<(String, ActionKind)> = (0..crate::music::VOLUMES.len())
                            .filter(|&v| v != current)
                            .map(|v| (crate::music::VOLUMES[v].0.to_string(), ActionKind::Object { target: t, def: i }))
                            .collect();
                        options.push((format!("{} ›", crate::music::CHANGE_VOLUME), submenu_kind(pie.submenus.len())));
                        pie.submenus.push((crate::music::CHANGE_VOLUME.to_string(), list));
                        let skip = [crate::music::FORWARD, crate::music::BACKWARD].map(|s| (s.to_string(), ActionKind::Object { target: t, def: i })).to_vec();
                        options.push((format!("{} ›", crate::music::SKIP), submenu_kind(pie.submenus.len())));
                        pie.submenus.push((crate::music::SKIP.to_string(), skip));
                    }
                    if (d.special == Special::StereoOn) == on.is_some() {
                        continue;
                    }
                }
                // (Cleaned only once it needs it.)
                if d.special == Special::Scrub && !opp_q.8.get(t).is_ok_and(|s| s.2.is_some_and(|g| g.needs_cleaning())) {
                    continue;
                }
                // (A bed's made only when it's unmade.)
                if d.special == Special::MakeBed && !opp_q.8.get(t).is_ok_and(|s| s.1) {
                    continue;
                }
                // (A job quit only by someone who has one.)
                if d.special == Special::QuitJob && jobs_q.get(actor).ok().flatten().is_none() {
                    continue;
                }
                // (The bills paid only when there are some in the mailbox, as the game offers.)
                if d.special == Special::PayBills && opp_q.4.as_ref().is_none_or(|h| h.bills.is_empty()) {
                    continue;
                }
                // (Dishes are washed up when cleared away, not from the menu.)
                if matches!(d.special, Special::WashDishes | Special::DropTrash | Special::LoadDryer | Special::ReadBook | Special::GetIngredients | Special::PrepFood | Special::PlaceMeal | Special::WatchTv | Special::WooHoo | Special::TryForBaby) || (d.special == Special::Cook && d.name == "Take Out Dinner") || (d.special == Special::ReadPaper && d.name == "Read the Paper") {
                    continue;
                }
                // (A snack's on the fridge's Have Quick Meal menu, not apart from it.)
                if obj.kind == ObjectKind::Fridge && d.name == "Grab a Snack" {
                    continue;
                }
                // The fridge's food menus (cooked at the stove nearest it, or heated in the
                // microwave), the stove's, and the microwave's quick meals.
                if (obj.kind == ObjectKind::Fridge && d.special == Special::Cook) || (obj.kind == ObjectKind::Stove && d.special == Special::ServeMeal) || d.special == Special::Microwave {
                    let (Ok((_, skills, known)), Some(ui)) = (writers.get(actor), opp_q.0.as_ref()) else { continue };
                    let at = pickable.get(t).map_or(Vec3::ZERO, |p| p.1.translation());
                    let nearest = |kind: ObjectKind, special: Special| -> Option<ActionKind> {
                        let def = interactions_for(kind).iter().position(|d| d.special == special)?;
                        pickable
                            .iter()
                            .filter(|(e, _, _, o, _)| o.is_some_and(|o| o.kind == kind) && !broken_q.contains(*e))
                            .map(|(e, tf, ..)| (e, tf.translation()))
                            .filter(|(_, p)| (p.y - at.y).abs() < 1.5)
                            .min_by(|a, b| a.1.distance(at).total_cmp(&b.1.distance(at)))
                            .map(|(e, _)| ActionKind::Object { target: e, def })
                    };
                    let here = ActionKind::Object { target: t, def: i };
                    let (stove, fridge, microwave) = match obj.kind {
                        ObjectKind::Fridge => (nearest(ObjectKind::Stove, Special::ServeMeal), Some(here), nearest(ObjectKind::Microwave, Special::Microwave)),
                        ObjectKind::Stove => (Some(here), None, None),
                        _ => (None, None, Some(here)),
                    };
                    let time = (opp_q.2.hour_f(), opp_q.2.weekday());
                    let stock = (inv_q.get(actor).ok(), fridge_stock.stock());
                    let funds = opp_q.4.as_ref().map(|h| h.funds);
                    food_menus(&mut pie, &mut options, &ui.data, actor_sim, skills.level("Cooking"), known, time, stove, (fridge, microwave), stock, (layout_ui.as_deref(), funds));
                    continue;
                }
                if d.special == Special::WriteNovel {
                    // Carry on with the book under way, or start one in a genre they can write.
                    let Ok((author, skills, _)) = writers.get(actor) else { continue };
                    if let Some(dr) = author.and_then(|a| a.draft.as_ref()) {
                        options.push((format!("Continue Writing “{}” ({:.0}%)", dr.title, dr.pages / dr.length * 100.0), ActionKind::Object { target: t, def: i }));
                    }
                    let data = opp_q.0.as_ref().map(|u| &*u.data);
                    let list: Vec<(String, ActionKind)> = crate::writing::GENRES
                        .iter()
                        .filter(|g| crate::writing::unlocked(g, actor_sim, skills, author, data))
                        .map(|g| (format!("Write: {}", g.name), ActionKind::Object { target: t, def: i }))
                        .collect();
                    options.push(("Write Novel ›".to_string(), submenu_kind(pie.submenus.len())));
                    pie.submenus.push(("Write Novel".to_string(), list));
                    continue;
                }
                // The grill's menu: the recipes they know that grill.
                if d.special == Special::ServeMeal
                    && obj.kind == ObjectKind::Grill
                    && let (Ok((_, skills, known)), Some(ui)) = (writers.get(actor), opp_q.0.as_ref())
                {
                    let list: Vec<(String, ActionKind)> = crate::meals::cookable(&ui.data, actor_sim, skills.level("Cooking"), known, 0xFF)
                        .into_iter()
                        .filter(|&r| crate::appliances::GRILL_RECIPES.contains(&ui.data.recipes[r].key.as_str()))
                        .map(|r| (format!("Grill: {}", ui.data.recipes[r].name), ActionKind::Object { target: t, def: i }))
                        .collect();
                    if !list.is_empty() {
                        options.push(("Grill ›".to_string(), submenu_kind(pie.submenus.len())));
                        pie.submenus.push(("Grill".to_string(), list));
                    }
                    continue;
                }
                // The Teleporter: the lots it goes to.
                if d.special == Special::Teleport {
                    let list: Vec<(String, ActionKind)> = (0..world.data.lots.len())
                        .filter(|&l| crate::visit::visitable(&world.data, l))
                        .map(|l| (crate::visit::place_name(&world.data, l), ActionKind::Teleport { pad: t, lot: l }))
                        .collect();
                    if !list.is_empty() {
                        options.push(("Teleport To ›".to_string(), submenu_kind(pie.submenus.len())));
                        pie.submenus.push(("Teleport To".to_string(), list));
                    }
                    continue;
                }
                // The body sculptor's shapes and the moodlet manager's moods: submenus.
                if matches!(d.special, Special::Sculpt | Special::SetMood) {
                    let defs = crate::interact::interactions_for(obj.kind);
                    if defs.iter().position(|x| x.special == d.special) == Some(i) {
                        let list: Vec<(String, ActionKind)> =
                            defs.iter().enumerate().filter(|(_, x)| x.special == d.special).map(|(j, x)| (x.name.to_string(), ActionKind::Object { target: t, def: j })).collect();
                        let title = if d.special == Special::Sculpt { "Sculpt" } else { "Set Mood" };
                        options.push((format!("{title} ›"), submenu_kind(pie.submenus.len())));
                        pie.submenus.push((title.to_string(), list));
                    }
                    continue;
                }
                // The household's skill books, for those whose skill they'd teach.
                if d.special == Special::GetBook
                    && let (Some(ui), Ok((_, skills, _))) = (opp_q.0.as_ref(), writers.get(actor))
                {
                    let owned = crate::skillbooks::shelved(books_q.iter().filter(|b| b.1).map(|b| b.0));
                    let mine = books_q.get(actor).ok().map(|b| b.0);
                    let list: Vec<(String, ActionKind)> =
                        crate::skillbooks::readable(&ui.data.skill_books, &owned, mine, skills).into_iter().map(|(_, label)| (label, ActionKind::Object { target: t, def: i })).collect();
                    if !list.is_empty() {
                        options.push((format!("{READ_SKILL_BOOK} ›"), submenu_kind(pie.submenus.len())));
                        pie.submenus.push((READ_SKILL_BOOK.to_string(), list));
                    }
                }
                // The household's own books, read for their own sake (the game's "Read...").
                if d.special == Special::GetBook
                    && let Some(ui) = opp_q.0.as_ref()
                {
                    let owned = crate::novels::shelved(novels_q.iter().filter(|b| b.1).map(|b| b.0));
                    let mine = novels_q.get(actor).ok().map(|b| b.0);
                    let list: Vec<(String, ActionKind)> = crate::novels::readable(&ui.data.novels, &owned, mine).into_iter().map(|(_, label)| (label, ActionKind::Object { target: t, def: i })).collect();
                    if !list.is_empty() {
                        options.push((format!("{READ_NOVEL} ›"), submenu_kind(pie.submenus.len())));
                        pie.submenus.push((READ_NOVEL.to_string(), list));
                    }
                }
                // The canvas to paint on.
                if d.special == Special::SellPainting {
                    // (A painting left on it: its painter's to "Continue", the household's to scrap,
                    // as the game's `CanPaint` and `CanScrap`.)
                    if let Ok(l) = easel_q.get(t) {
                        if l.painter == actor_sim.id {
                            options.push((crate::paintings::CONTINUE.to_string(), ActionKind::Object { target: t, def: i }));
                        }
                        if members_q.contains(actor) {
                            options.push((crate::paintings::SCRAP.to_string(), ActionKind::Object { target: t, def: i }));
                        }
                        continue;
                    }
                    let list: Vec<(String, ActionKind)> =
                        crate::paintings::CANVASES.iter().map(|c| (format!("Paint: {c}"), ActionKind::Object { target: t, def: i })).collect();
                    options.push(("Paint ›".to_string(), submenu_kind(pie.submenus.len())));
                    pie.submenus.push(("Paint".to_string(), list));
                    // (A still life of what they see, from level five, and stylized as their
                    // traits and skill allow: `photos`, the game's `PaintStillLife`.)
                    let level = writers.get(actor).map_or(0.0, |w| w.1.0.get("Painting").copied().unwrap_or(0.0)) as u32;
                    let masterpieces = journals_q.get(actor).map_or(0.0, |j| j.get(crate::journal::Stat::Masterpieces));
                    if crate::photos::can_paint(crate::photos::PaintStyle::Basic, level, &actor_sim.traits, masterpieces) {
                        options.push((crate::photos::STILL_LIFE.to_string(), ActionKind::Object { target: t, def: i }));
                        let styles: Vec<(String, ActionKind)> = crate::photos::PaintStyle::STYLIZED
                            .into_iter()
                            .filter(|s| crate::photos::can_paint(*s, level, &actor_sim.traits, masterpieces))
                            .map(|s| (s.name().to_string(), ActionKind::Object { target: t, def: i }))
                            .collect();
                        if !styles.is_empty() {
                            options.push((format!("{} ›", crate::photos::STYLIZED), submenu_kind(pie.submenus.len())));
                            pie.submenus.push((crate::photos::STYLIZED.trim_end_matches('.').to_string(), styles));
                        }
                    }
                    // (A portrait of someone about the lot, from level seven, and a scene
                    // memorized with the phone, from eight: the game's `PaintPortrait`,
                    // `PaintFromMemory`.)
                    if level >= crate::photos::PORTRAIT_LEVEL {
                        let here = on_lot.get(actor).ok().map(|l| l.0);
                        let list: Vec<(String, ActionKind)> = company_q
                            .iter()
                            .filter(|c| c.0 != actor && c.1.age != crate::sim::Age::Baby && c.3.map(|l| l.0) == here)
                            .map(|c| (c.1.full_name(), ActionKind::Object { target: t, def: i }))
                            .collect();
                        if !list.is_empty() {
                            options.push((format!("{} ›", crate::photos::PORTRAIT_MENU), submenu_kind(pie.submenus.len())));
                            pie.submenus.push((crate::photos::PORTRAIT_MENU.to_string(), list));
                        }
                    }
                    if level >= crate::photos::MEMORY_LEVEL && memorized_q.contains(actor) {
                        options.push((crate::photos::FROM_MEMORY.to_string(), ActionKind::Object { target: t, def: i }));
                    }
                    continue;
                }
                if d.special == Special::ToggleAlarm {
                    let label = if opp_q.6.on { "Turn Off Alarm" } else { "Set Alarm" };
                    options.push((label.to_string(), ActionKind::Object { target: t, def: i }));
                    continue;
                }
                if d.special == Special::ChangeClothes {
                    // The outfits to change into (their uniform, if their job has one).
                    let uniform = jobs_q.get(actor).ok().flatten().is_some_and(|j| j.uniform(actor_sim).is_some());
                    let list: Vec<(String, ActionKind)> = crate::simbody::OutfitKind::CHOICES
                        .iter()
                        .filter(|k| **k != crate::simbody::OutfitKind::Career || uniform)
                        .map(|k| (format!("Change Into: {}", k.label()), ActionKind::Object { target: t, def: i }))
                        .collect();
                    options.push(("Change Into ›".to_string(), submenu_kind(pie.submenus.len())));
                    pie.submenus.push(("Change Into".to_string(), list));
                    // (A uniform of their career's, any level reached: `careers`.)
                    let uniforms = jobs_q.get(actor).ok().flatten().map(|j| crate::careers::uniforms_reached(j, actor_sim)).unwrap_or_default();
                    if !uniforms.is_empty() {
                        let list: Vec<(String, ActionKind)> = uniforms.into_iter().map(|(title, _)| (title, ActionKind::Object { target: t, def: i })).collect();
                        options.push((format!("{} ›", crate::careers::PUT_ON_UNIFORM), submenu_kind(pie.submenus.len())));
                        pie.submenus.push((crate::careers::PUT_ON_UNIFORM.to_string(), list));
                    }
                    continue;
                }
                if d.special == Special::FindJob {
                    // The day's job listings (see `jobpaper`), for teens and up.
                    if actor_sim.age == crate::sim::Age::Teen || actor_sim.age.is_grown() {
                        options.push((d.name.to_string(), ActionKind::Object { target: t, def: i }));
                    }
                } else if d.special != Special::EatMeal {
                    options.push((d.name.to_string(), ActionKind::Object { target: t, def: i }));
                }
            }
            // The upgrades a handy enough teen or grown-up can make to it (the tunings' ages).
            if (actor_sim.age == crate::sim::Age::Teen || actor_sim.age.is_grown())
                && let Ok((_, skills, _)) = writers.get(actor)
            {
                let have = upg_q.get(t).map_or(0, |u| u.0);
                let level = skills.level("Handiness") as u32;
                let list: Vec<(String, ActionKind)> = crate::upgrades::Upgrade::ALL
                    .into_iter()
                    .filter(|u| have & u.bit() == 0 && level >= u.level(obj.kind))
                    .filter_map(|u| Some((format!("Upgrade: {}", u.name(obj.kind)?), ActionKind::Upgrade { target: t, bit: u.bit() })))
                    .collect();
                if !list.is_empty() {
                    options.push(("Upgrade ›".to_string(), submenu_kind(pie.submenus.len())));
                    pie.submenus.push(("Upgrade".to_string(), list));
                }
            }
            // (By a fishing spot, a Sim who's taken up fishing looks the water over: the game's
            // Inspect Water, Fishing 1 and up.)
            if let (Ok(spot), Some(gu)) = (spots_q.get(t), opp_q.0.as_ref())
                && let Ok((_, skills, _)) = writers.get(actor)
                && skills.level("Fishing") >= 1
            {
                let journal = journals_q.get(actor).ok();
                let words = crate::collecting::inspect_water(gu, layout_ui.as_deref(), &spot.class, skills.level("Fishing") as u32, |k| journal.is_some_and(|j| j.caught(k) > 0.0));
                let label = layout_ui.as_ref().and_then(|u| u.localize("Gameplay/Core/Terrain/InspectWater:InteractionName")).unwrap_or_else(|| "Inspect Water".into());
                options.push((label, ActionKind::Notice(words)));
            }
            grey_stressed(&mut options, &mut pie.submenus, &objects, why_not);
            open_object_pie(&mut commands, &mut pie, cursor, &obj.name, actor, options);
        }
    } else if actor_sim.age == crate::sim::Age::Baby {
        // Babies stay put.
    } else if let Some((p, level)) = floor_hit(ray, &world, building.as_deref()) {
        // A pool's water: a swim to there, in by the pool's ladder (the game's "Swim", "Extreme
        // Swim" for a Daredevil), or, swimming in it already, over to there ("Swim Here").
        if level <= 1
            && !actor_sim.age.is_little()
            && let Some(at) = crate::swim::water_hit(&world.data, ray)
            && let Some((ladder, def)) = crate::swim::ladder_for(&world.data, at, pickable.iter().filter_map(|(e, gt, _, o, _)| o.map(|o| (e, o.kind, gt.translation()))))
        {
            let label = if swim_q.contains(actor) {
                crate::swim::SWIM_HERE
            } else if actor_sim.traits.contains(&crate::life::Trait::Daredevil) {
                "Extreme Swim"
            } else {
                "Swim"
            };
            open_pie(&mut commands, &mut pie, cursor, "", actor, vec![(label.to_string(), ActionKind::Object { target: ladder, def })]);
            pie.swim_to = Some(at);
            return;
        }
        // (Up on a horse: ridden there, the game's "Ride Here"; at the Equestrian Center, its
        // competitions.)
        if queues_q.get(actor).ok().and_then(crate::riding::riding_on).is_some() {
            let mut options = vec![("Ride Here".to_string(), ActionKind::GoHere(Vec2::new(p.x, p.z), level))];
            let mut title = String::new();
            if let Some(lot) = crate::rabbitholes::lot_at(&world.data.lots, p).filter(|l| crate::equestrian::is_center(&world.data, *l)) {
                title = crate::rabbitholes::lot_title(&world.data.lots[lot], world.data.lot_names.get(lot).map_or("", |s| s.as_str()));
                pie.submenus.clear();
                let riding = writers.get(actor).map_or(0, |(_, s, _)| s.level("Riding"));
                let horse = mounted_q.get(actor).ok().filter(|m| m.up()).and_then(|m| pets_q.get(m.horse).ok().map(|h| (h.0, horse_skills_q.get(m.horse).ok())));
                let clock = &opp_q.2;
                let menu = crate::equestrian::menu(layout_ui.as_deref(), lot, actor_sim, riding, horse, clock.weekday(), clock.hour_f());
                equestrian_entries(&mut pie, &mut options, crate::equestrian::enter_label(layout_ui.as_deref()), menu);
            }
            open_pie(&mut commands, &mut pie, cursor, &title, actor, options);
            return;
        }
        let mut options = vec![("Go Here".to_string(), ActionKind::GoHere(Vec2::new(p.x, p.z), level))];
        // (A little one in their arms: put down there.)
        options.extend(carry_q.on_ground(actor, Vec2::new(p.x, p.z)));
        let mut title = String::new();
        let here = crate::rabbitholes::lot_at(&world.data.lots, p);
        let out_at = on_lot.get(actor).ok().map(|l| l.0);
        let from = postures.get(actor).ok().map(|(_, tf, _)| tf.translation());
        // (At a jog, for the athletic: the game's "Jog Here".)
        if let (Some(from), Ok((_, skills, _))) = (from, writers.get(actor))
            && crate::jog::can_jog_here(actor_sim, skills.level("Athletic"), from, p)
        {
            options.push(("Jog Here".to_string(), ActionKind::GoHere(Vec2::new(p.x, p.z), level)));
        }
        // (With others of the household there, somewhere a way off: "Go Here With...".)
        if let Some(from) = from.filter(|f| f.xz().distance(p.xz()) > GO_HERE_WITH_DISTANCE) {
            let mine = on_lot.get(actor).ok().map(|l| l.0);
            let others: Vec<String> = company_q
                .iter()
                .filter(|c| c.0 != actor && !c.2 && !c.1.age.is_little() && c.3.map(|l| l.0) == mine && postures.get(c.0).is_ok_and(|(_, tf, _)| tf.translation().distance(from) < 60.0))
                .map(|c| c.1.full_name())
                .collect();
            if !others.is_empty() {
                let mut list: Vec<(String, ActionKind)> = others.iter().map(|n| (n.clone(), ActionKind::GoHere(Vec2::new(p.x, p.z), level))).collect();
                if others.len() > 1 {
                    list.insert(0, ("Everyone".to_string(), ActionKind::GoHere(Vec2::new(p.x, p.z), level)));
                }
                options.push((format!("{GO_HERE_WITH} ›"), submenu_kind(pie.submenus.len())));
                pie.submenus.push((GO_HERE_WITH.to_string(), list));
            }
        }
        // A community lot: its rabbit hole's activities, and opportunities done there.
        if let Some(lot) = here.filter(|l| Some(*l) != out_at) {
            let l = &world.data.lots[lot];
            let acts = crate::rabbitholes::activities(l);
            let opp_tasks = opp_q
                .0
                .as_ref()
                .map(|ui| crate::opportunities::lot_options(&world.data, lot, opp_q.1.single().ok().flatten(), &ui.data, crate::opportunities::Today::of(&opp_q.2, jobs_q.get(actor).ok().flatten())))
                .unwrap_or_default();
            let mut opp_tasks: Vec<(String, ActionKind)> = opp_tasks.into_iter().chain(crate::gardening::lot_options(&world.data, lot)).collect();
            // (The hospital's medical advice, for the pregnant: `little`.)
            opp_tasks.extend(crate::little::hospital_options(l, lot, pregnant_q.contains(actor), opp_q.4.as_ref().map_or(0, |h| h.funds)));
            // (Its skill classes, in class hours.)
            if let Ok((s, taken)) = classes_q.get(actor) {
                let clock = &opp_q.2;
                opp_tasks.extend(crate::classes::lot_classes(l, clock.hour_f(), clock.day(), s.age, taken, None).into_iter().map(|(label, task)| (label, ActionKind::Visit { lot, activity: task })));
                // (The venue's own: its show, its game, its meals, its treatments...)
                opp_tasks.splice(0..0, crate::venues::world_lot_options(&world.data, lot, clock.day(), clock.hour_f(), s.age).into_iter().map(|(label, task)| (label, ActionKind::Visit { lot, activity: task })));
            }
            let visit = crate::visit::visitable(&world.data, lot);
            // (Its careers: joined there, or quit or retired from by those who work there.)
            let mut jobs_here = crate::careerholes::options(&world.data, lot, actor_sim, jobs_q.get(actor).ok().flatten());
            // (Its real estate: a stake bought, bought out, collected from or sold.)
            jobs_here.extend(crate::realestate::options(&world.data, lot, actor_sim, opp_q.4.as_ref().map_or(0, |h| h.funds), &real_estate));
            // (A journalist's reviews; none of its shows or meals where they're banned since a bad one.)
            if let Some(job) = jobs_q.get(actor).ok().flatten() {
                if job.tally.banned(lot, opp_q.2.day()) {
                    opp_tasks.retain(|(_, k)| !matches!(k, ActionKind::Visit { activity, .. } if activity.checked_sub(crate::venues::VENUE_TASK).is_some_and(|i| i < crate::venues::ACTS.len())));
                }
                opp_tasks.extend(crate::careermetrics::review_options(&world.data, lot, Some(job), (opp_q.2.day(), opp_q.2.hour_f())).into_iter().map(|(label, task)| (label, ActionKind::Visit { lot, activity: task })));
            }
            // (Its gigs for their job: a meeting held, a concert put on.)
            jobs_here.extend(crate::careermetrics::options(
                &world.data,
                lot,
                jobs_q.get(actor).ok().flatten(),
                (opp_q.2.day(), opp_q.2.weekday(), opp_q.2.hour_f()),
                mood_q.get(actor).map_or(0.0, |m| m.0),
            ));
            let equestrian = crate::equestrian::is_center(&world.data, lot);
            if !acts.is_empty() || !opp_tasks.is_empty() || visit || !jobs_here.is_empty() || equestrian {
                title = crate::rabbitholes::lot_title(l, world.data.lot_names.get(lot).map_or("", |s| s.as_str()));
                options.clear();
                if visit {
                    options.push(("Visit".to_string(), ActionKind::GoToLot { lot }));
                }
                for (i, a) in acts.iter().enumerate() {
                    options.push((activity_label(a), ActionKind::Visit { lot, activity: i }));
                }
                options.extend(jobs_here.into_iter().map(|(label, task)| (label, ActionKind::Visit { lot, activity: task })));
                // (The Equestrian Center's competitions, up on a horse: each one's levels.)
                if equestrian {
                    let riding = writers.get(actor).map_or(0, |(_, s, _)| s.level("Riding"));
                    let horse = mounted_q.get(actor).ok().filter(|m| m.up()).and_then(|m| pets_q.get(m.horse).ok().map(|p| (p.0, horse_skills_q.get(m.horse).ok())));
                    let clock = &opp_q.2;
                    let menu = crate::equestrian::menu(layout_ui.as_deref(), lot, actor_sim, riding, horse, clock.weekday(), clock.hour_f());
                    equestrian_entries(&mut pie, &mut options, crate::equestrian::enter_label(layout_ui.as_deref()), menu);
                    options.push(crate::equestrian::sell_option(layout_ui.as_deref(), lot, actor_sim, horse.map(|h| h.0)));
                    let pets = home_pets_q.iter().count();
                    options.push(crate::horsemarket::option(layout_ui.as_deref(), lot, pets, members_q.iter().count() + pets));
                }
                // (Going out with someone: those about with the Sim, as the game's "...With".)
                let here = on_lot.get(actor).ok().map(|l| l.0);
                let company: Vec<String> = company_q
                    .iter()
                    .filter(|c| c.0 != actor && !c.1.age.is_little() && c.3.map(|l| l.0) == here && (!c.2 || here.is_none()))
                    .map(|c| c.1.full_name())
                    .collect();
                let outings: Vec<(String, usize)> = opp_tasks.iter().filter_map(|(_, k)| match k {
                    ActionKind::Visit { activity, .. } if crate::venues::groupable(*activity) => Some((crate::venues::outing_name(*activity)?.to_string(), *activity)),
                    _ => None,
                }).collect();
                options.extend(opp_tasks);
                // (City hall's "Change Name... ›": their own, or a young child's of theirs,
                // `cityhall`.)
                let who = crate::cityhall::renamable((actor, actor_sim), opp_q.2.hour_f(), &family.children(actor_sim.id), company_q.iter().map(|c| (c.0, c.1)));
                // (The mausoleum's "Manage The Dead ›": urns left there, or taken home, `urns`.)
                if crate::venues::is_mausoleum(l) {
                    let list: Vec<(String, ActionKind)> = crate::urns::manage_menu(inv_q.get(actor).ok(), &urns_r).into_iter().map(|(n, ..)| (n, ActionKind::Visit { lot, activity: crate::urns::MANAGE_TASK })).collect();
                    if !list.is_empty() {
                        options.push((format!("{} ›", crate::urns::MANAGE), submenu_kind(pie.submenus.len())));
                        pie.submenus.push((crate::urns::MANAGE.to_string(), list));
                    }
                }
                // (The science lab's "Restore Ghost...": `urns`.)
                if crate::opportunities::lot_types(&world.data, lot).contains(&"ScienceLab")
                    && let Some(ui) = opp_q.0.as_ref()
                {
                    let (active, done) = crate::urns::restore_state(opp_q.1.single().ok().flatten(), &ui.data);
                    let funds = opp_q.4.as_ref().map_or(0, |h| h.funds);
                    for (label, why) in crate::urns::restore_menu(inv_q.get(actor).ok(), &urns_r, active, done, funds, members_q.iter().count()) {
                        options.push((label, why.map_or(ActionKind::Visit { lot, activity: crate::urns::RESTORE_TASK }, ActionKind::Greyed)));
                    }
                }
                // (The grocery's quick sales of the fish or produce carried: `shop`.)
                if crate::opportunities::lot_types(&world.data, lot).contains(&"Grocery") {
                    for (label, task) in crate::shop::quick_sales(inv_q.get(actor).ok()) {
                        options.push((label, ActionKind::Visit { lot, activity: task }));
                    }
                }
                // (City hall's protest, while one's on: `protests`.)
                if let Some(label) = crate::protests::menu(lot, &protest_r, opp_q.2.minutes, actor_sim.age) {
                    options.push((label, ActionKind::Visit { lot, activity: crate::protests::PROTEST_TASK }));
                }
                if let Some((label, list)) = crate::cityhall::menu(l, lot, &who) {
                    options.push((format!("{label} ›"), submenu_kind(pie.submenus.len())));
                    pie.submenus.push((label, list));
                }
                if !company.is_empty() {
                    for (name, task) in outings {
                        let list: Vec<(String, ActionKind)> = company.iter().map(|c| (c.clone(), ActionKind::Visit { lot, activity: task })).collect();
                        options.push((format!("{name}{} ›", crate::venues::WITH), submenu_kind(pie.submenus.len())));
                        pie.submenus.push((format!("{name}{}", crate::venues::WITH), list));
                    }
                }
                // (The bookstore's books are in its shop: `shop`.)
            }
            // Planting a seed outdoors on the home lot.
            let home = opp_q.4.as_ref().map(|h| h.lot_index) == Some(lot);
            let outdoors = building.as_deref().is_none_or(|b| !b.is_indoors(p));
            if home && outdoors && level <= 1 {
                if let (Some(g), Some(ui)) = (opp_q.5.as_ref(), opp_q.0.as_ref()) {
                    options.extend(crate::gardening::plant_options(g, &ui.data, Vec2::new(p.x, p.z), level));
                }
            }
        }
        // Seasons: out in the snow, a snowman or a snow angel; in snow or rain, catching it.
        if !actor_sim.age.is_little() && level <= 1 && !crate::weather::sheltered(building.as_deref(), p) {
            for what in crate::seasonal::Outdoor::options(&weather, opp_q.2.minutes) {
                options.push((what.label().to_string(), ActionKind::Outdoor { at: Vec2::new(p.x, p.z), level, what }));
            }
        }
        // A Genius with something of worth about them: contemplated (the game's `Contemplate`,
        // from where they stand).
        if let Some(from) = from {
            let things = pickable.iter().filter_map(|(_, gt, _, o, _)| o.map(|o| (gt.translation(), o.price)));
            if crate::traitacts::may_contemplate(actor_sim, moods_q.get(actor).ok(), swim_q.contains(actor), from, things) {
                options.push((crate::traitacts::CONTEMPLATE.to_string(), ActionKind::Outdoor { at: Vec2::new(p.x, p.z), level, what: crate::seasonal::Outdoor::Contemplate }));
            }
        }
        // A Neat Sim at home, indoors, with something to clean: Clean House.
        let indoors = building.as_deref().is_some_and(|b| b.is_indoors(p));
        if crate::traitacts::may_clean_house(actor_sim, out_at.is_none() && opp_q.4.as_ref().is_some_and(|h| here == Some(h.lot_index)), indoors, &mess) {
            options.push((crate::traitacts::CLEAN_HOUSE.to_string(), crate::traitacts::TraitAct::CleanHouse.action(false).kind));
        }
        // A Kleptomaniac out on another's lot after dark: something near there pocketed, if no
        // one's in the room to see.
        if let Some(lot) = out_at.filter(|l| here == Some(*l))
            && let Some(ui) = opp_q.0.as_ref()
            && crate::klepto::ready(actor_sim, klepto_q.2.get(actor).ok(), opp_q.2.hour_f(), opp_q.2.day(), true)
        {
            let (things, about) = crate::klepto::lot_scene(&ui.data, building.as_deref(), &klepto_q.0, &klepto_q.1, lot);
            let room = building.as_deref().and_then(|b| b.room_id(level, p));
            if !crate::klepto::watched(actor, level, room, &about)
                && let Some(t) = crate::klepto::pick(&things, p, level, room)
            {
                options.push((crate::klepto::SWIPE.to_string(), ActionKind::Outdoor { at: t.at.xz(), level: t.level, what: crate::seasonal::Outdoor::Swipe }));
            }
        }
        // Out on a community lot: home again.
        if out_at.is_some() {
            options.insert(0, ("Go Home".to_string(), ActionKind::GoHomeFromLot));
        }
        open_pie(&mut commands, &mut pie, cursor, &title, actor, options);
    }
}

fn pie_buttons(
    mut commands: Commands,
    q: Query<(&Interaction, &PieOption), Changed<Interaction>>,
    mut pie: ResMut<PieMenu>,
    mut queues: Query<&mut ActionQueue>,
    selected: Query<Entity, With<Selected>>,
    (mut wishes, mut notes): (Query<(&Sim, &mut crate::wishes::Wishes), With<Selected>>, ResMut<Notifications>),
    (ui_data, inventories, people, locks, postures, (sofas, cuddles, rels_q)): (
        Option<Res<crate::icons::GameUi>>,
        Query<&crate::inventory::Inventory>,
        Query<(Entity, &Sim, Has<HouseholdMember>)>,
        Query<&crate::doorlocks::DoorLock>,
        Query<(&crate::sim::SimAnim, &GlobalTransform, Option<&crate::nav::Floor>)>,
        (Query<&GameObject>, Query<&crate::seatedtalk::Cuddling>, Query<&Relationships>),
    ),
    mut jobs: Query<&mut crate::careers::Job>,
    (back, windows, sounds): (Query<&Interaction, (Changed<Interaction>, With<crate::piemenu::PieBack>)>, Query<&Window, With<PrimaryWindow>>, Option<Res<crate::sound::Sounds>>),
    mask: Query<&Interaction, (Changed<Interaction>, With<crate::piemenu::PieMask>)>,
) {
    // A submenu's middle: back to the menu it was opened from, where that was.
    if back.iter().any(|i| *i == Interaction::Pressed)
        && let (Some((at, title, options)), Some(a)) = (pie.parents.pop(), pie.actor)
    {
        spawn_pie(&mut commands, &mut pie, at, &title, a, options);
        return;
    }
    let mut chosen = None;
    for (i, opt) in &q {
        if *i == Interaction::Pressed {
            chosen = Some(opt.0);
        }
    }
    // (Pressed between the bubbles: the one it points towards, as the game's.)
    if chosen.is_none()
        && mask.iter().any(|i| *i == Interaction::Pressed)
        && let Some(c) = windows.single().ok().and_then(|w| w.cursor_position())
    {
        chosen = crate::piemenu::option_toward(&pie.dirs, c - pie.at);
    }
    let Some(idx) = chosen else { return };
    let Some((mut label, kind)) = pie.options.get(idx).cloned() else { return };
    if matches!(kind, ActionKind::Greyed(_)) {
        return;
    }
    // (A ringtone chosen: the cell phone's, there and then (the game's `ChangeRingtone`, an
    // immediate interaction), and a ring of it to hear, `calls`.)
    if pie.title == crate::calls::RINGTONE_MENU
        && let (Some(a), Some(tone)) = (pie.actor, crate::calls::Ringtone::named(&label))
    {
        close_pie(&mut commands, &mut pie);
        commands.entity(a).insert(tone);
        info!("phone: the ringtone's now {}", tone.name());
        commands.queue(move |w: &mut World| {
            w.write_message(crate::sound::PlaySound::ui(&format!("{}_ui", tone.sound())));
        });
        return;
    }
    // (Learned at once: a notice, the menu closed.)
    if let ActionKind::Notice(words) = &kind {
        close_pie(&mut commands, &mut pie);
        notes.push(words.clone());
        return;
    }
    let actor = pie.actor;
    let swim_to = pie.swim_to.take();
    let title = std::mem::take(&mut pie.title);
    let parent = (pie.at, title.clone(), pie.options.clone());
    close_pie(&mut commands, &mut pie);
    // (A pet told what to do: off it goes, `petcontrol`; one to be named, its name asked for.)
    if let (ActionKind::PetCommand(c), Some(a)) = (&kind, actor) {
        match c {
            crate::petcontrol::PetCommand::Name(t) => {
                commands.entity(*t).insert(crate::petlitters::WantsName);
            }
            _ => {
                commands.entity(a).insert(crate::petcontrol::PetOrder(*c));
            }
        }
        return;
    }
    // (A bike made a Sim's own there and then; a trip off a car's or bike's menu taken on it.)
    if let (ActionKind::PreferVehicle { vehicle }, Some(a)) = (&kind, actor) {
        commands.entity(a).insert(crate::bicycles::PreferredVehicle(*vehicle));
        return;
    }
    if as_submenu(&kind).is_none()
        && as_more(&kind).is_none()
        && let (Some(v), Some(a)) = (pie.vehicle.take(), actor)
        && matches!(kind, ActionKind::GoToWork | ActionKind::GoToLot { .. } | ActionKind::Visit { .. })
    {
        commands.entity(a).insert(crate::bicycles::PreferredVehicle(v));
    }
    // (The pool's socials, begun there and then: `swim`.)
    if let ActionKind::Social { target, social } = kind
        && let Some(k) = social.checked_sub(crate::swim::POOL_SOCIAL)
        && let (Some(a), Some(play)) = (actor, crate::swim::PoolPlay::ALL.get(k).copied())
    {
        commands.queue(move |w: &mut World| crate::swim::start_pool_social(w, a, target, play));
        return;
    }
    // (A swimmer sent somewhere else in the pool there and then: `swim`.)
    if label == crate::swim::SWIM_HERE
        && let (Some(a), Some(to)) = (actor, swim_to)
    {
        commands.queue(move |w: &mut World| crate::swim::swim_here(w, a, to));
        return;
    }
    // (Woken there and then: their sleep cut short.)
    if let ActionKind::WakeUp { target } = kind {
        if let Ok(mut q) = queues.get_mut(target)
            && let Some(a) = q.0.front_mut()
            && matches!(a.label.as_str(), "Sleep" | "Nap")
        {
            a.cancel = true;
        }
        return;
    }
    if let ActionKind::BuyReward(_) = kind {
        return;
    }
    // (Another child asked to play pretend, there and then: the game's `AskToJoin` is immediate.)
    if let (ActionKind::AskToPretend { child }, Some(a)) = (&kind, actor) {
        let child = *child;
        commands.queue(move |w: &mut World| crate::costumes::ask(w, a, child));
        return;
    }
    // (A treehouse's invitation up, or its sign changed: there and then, as the game's.)
    if let (ActionKind::TreehouseNow { house, now }, Some(a)) = (&kind, actor) {
        let (house, now) = (*house, *now);
        commands.queue(move |w: &mut World| crate::treehouse::now(w, a, house, now));
        return;
    }
    // (Another kind of board to break: there and then, `ChangeBoard`'s immediate.)
    if let (ActionKind::ChangeBoard { breaker, board }, Some(a)) = (&kind, actor) {
        let (breaker, board) = (*breaker, *board);
        commands.queue(move |w: &mut World| crate::boardbreaker::change(w, a, breaker, board));
        return;
    }
    if label == PHONE_LABEL {
        commands.insert_resource(OpenPhone);
        return;
    }
    // (A bed's side given there and then: the game's `SetBedOwnership` is immediate.)
    if title == SET_BED_OWNER
        && let ActionKind::Object { target, .. } = kind
        && let Some((_, s, _)) = people.iter().find(|(_, s, _)| s.full_name() == label)
    {
        let id = s.id;
        notes.push(format!("{} has this bed now.", s.first));
        commands.queue(move |w: &mut World| crate::bedowners::assign(w, target, id));
        return;
    }
    // (The phones silenced or not, there and then.)
    if let ActionKind::SilencePhone = kind {
        commands.queue(|w: &mut World| {
            let mut s = w.resource_mut::<crate::calls::PhonesSilenced>();
            s.0 = !s.0;
        });
        return;
    }
    // (An inventory stack's actions: see `hudpanels::inventory_panel`.)
    if let ActionKind::InventoryItem(b, owner, stack) = kind {
        commands.insert_resource(crate::inventory::DoItem(b, owner, stack));
        return;
    }
    let _ = (&mut wishes, &mut notes);
    // A TV turned on (and left on) or off, there and then (the game's are immediate).
    if let ActionKind::Object { target, def } = kind
        && let Some(special) = sofas.get(target).ok().and_then(|o| crate::interact::interactions_for(o.kind).get(def)).map(|d| d.special)
        && matches!(special, Special::TvTurnOn | Special::TvTurnOff)
    {
        if special == Special::TvTurnOn {
            commands.entity(target).insert(crate::effects::TvLeftOn);
        } else {
            commands.entity(target).remove::<crate::effects::TvLeftOn>();
        }
        return;
    }
    // A stereo changed to a station, there and then.
    if title == CHANGE_STATION
        && let ActionKind::Object { target, .. } = kind
        && let Some((key, _)) = crate::music::stations(sounds.as_deref()).into_iter().find(|(_, n)| *n == label)
    {
        commands.entity(target).insert(crate::music::StereoOn(Some(key.to_string())));
        return;
    }
    // An unfinished painting scrapped from the easel, there and then (the game's is immediate).
    if let ActionKind::Object { target, .. } = kind
        && label == crate::paintings::SCRAP
    {
        commands.entity(target).remove::<crate::paintings::LeftOnEasel>();
        return;
    }
    // A stereo turned up or down, or a song skipped, there and then.
    if let ActionKind::Object { target, .. } = kind
        && (title == crate::music::CHANGE_VOLUME || title == crate::music::SKIP)
    {
        if let Some(v) = crate::music::VOLUMES.iter().position(|(n, _)| *n == label) {
            commands.entity(target).insert(crate::music::StereoVolume(v));
        } else {
            commands.entity(target).insert(crate::music::SkipSong(label == crate::music::FORWARD));
        }
        return;
    }
    // (A bowl's fish named there and then: the game's `GiveName`.)
    if let ActionKind::Object { target, .. } = kind
        && (label.starts_with(crate::fishbowl::GIVE_NAME) || label.starts_with(crate::fishbowl::RENAME))
        && sofas.get(target).is_ok_and(|o| o.kind == ObjectKind::FishBowl)
    {
        commands.queue(move |w: &mut World| crate::fishbowl::ask_name(w, target));
        return;
    }
    // (The testing cheats' "Make All Happy" and the others, there and then.)
    if label == crate::cheats::MAKE_ALL_HAPPY {
        commands.queue(crate::cheats::make_all_happy);
        return;
    }
    match label.as_str() {
        crate::cheats::MAKE_FRIENDS => {
            commands.queue(crate::cheats::make_friends);
            return;
        }
        crate::cheats::KNOW_EVERYONE => {
            commands.queue(crate::cheats::know_everyone);
            return;
        }
        crate::cheats::MOTIVE_DECAY => {
            commands.queue(crate::cheats::toggle_decay);
            return;
        }
        crate::cheats::FORCE_VISITOR => {
            crate::dropins::FORCE.store(true, std::sync::atomic::Ordering::Relaxed);
            return;
        }
        _ => {}
    }
    // (A Sim's, Shift-clicked with the testing cheats on.)
    if let ActionKind::Social { target, .. } = kind {
        match label.as_str() {
            crate::cheats::TRIGGER_AGE => {
                commands.entity(target).try_insert(crate::aging::GrowUpNow);
                return;
            }
            crate::cheats::ADD_TO_FAMILY => {
                commands.entity(target).try_insert(crate::interact::JoinHousehold { last_name: None });
                return;
            }
            crate::careercelebs::DENY => {
                if let Some(a) = actor {
                    commands.queue(move |w: &mut World| crate::careercelebs::deny(w, a, target));
                }
                return;
            }
            crate::cheats::MAKE_HAPPY => {
                commands.queue(move |w: &mut World| {
                    if let Some(mut m) = w.get_mut::<crate::sim::Motives>(target) {
                        m.0 = [100.0; 6];
                    }
                    if let Some(mut ml) = w.get_mut::<crate::life::Moodlets>(target) {
                        ml.0.retain(|x| x.value >= 0);
                    }
                });
                return;
            }
            _ => {}
        }
    }
    // A lamp switched (or its room's, or the lot's), there and then (the game's are immediate).
    if let ActionKind::Object { target, .. } = kind
        && sofas.get(target).is_ok_and(|o| o.kind == ObjectKind::Light)
        && let Some(asked) = crate::lights::chosen(&title, &label)
    {
        commands.entity(target).insert(asked);
        return;
    }
    // The front door set or put back, there and then (the game's are immediate).
    if let ActionKind::Object { target, .. } = kind
        && (label == crate::frontdoor::SET || label == crate::frontdoor::UNSET)
    {
        let set = label == crate::frontdoor::SET;
        commands.queue(move |w: &mut World| crate::frontdoor::set_front(w, target, set));
        return;
    }
    // A door locked or unlocked, there and then (the game's are immediate).
    if let ActionKind::Object { target, .. } = kind
        && (title == crate::doorlocks::LOCK || title == crate::doorlocks::SPECIFY || label == crate::doorlocks::UNLOCK)
        && let Some((_, me, _)) = actor.and_then(|a| people.get(a).ok())
    {
        let picked = (title == crate::doorlocks::SPECIFY).then(|| people.iter().find(|p| p.1.full_name() == label.trim_end_matches(" ✓")).map(|p| p.1)).flatten();
        if let Some(lock) = crate::doorlocks::DoorLock::chosen(&label, me, locks.get(target).ok(), picked) {
            match lock {
                Some(l) => {
                    commands.entity(target).insert(l);
                }
                None => {
                    commands.entity(target).remove::<crate::doorlocks::DoorLock>();
                }
            }
        }
        return;
    }
    // A toddler put in a high chair: the grown-up to the chair, the toddler called over.
    if let ActionKind::Object { .. } = kind
        && let Some(name) = label.strip_prefix(&format!("{} ", crate::highchair::PUT_IN)).and_then(|l| l.strip_suffix(&format!(" {}", crate::highchair::IN_HIGH_CHAIR)))
        && let (Some(a), Some(toddler)) = (actor, people.iter().find(|p| p.1.first == name && p.1.age == crate::sim::Age::Toddler).map(|p| p.0))
        && let Ok(mut q) = queues.get_mut(a)
    {
        q.push_player(Action::new(label.clone(), kind.clone(), false));
        commands.entity(a).insert(crate::highchair::PuttingIn { toddler, asked: false });
        return;
    }
    // A toddler potty trained: the grown-up to the chair, the toddler sat on it once they're there.
    if let ActionKind::Object { .. } = kind
        && let Some(name) = label.strip_prefix(&format!("{} ", crate::potty::POTTY_TRAIN))
        && let (Some(a), Some((toddler, _))) = (actor, people.iter().find(|p| p.1.first == name && p.1.age == crate::sim::Age::Toddler).map(|p| (p.0, p.1)))
        && let Ok(mut q) = queues.get_mut(a)
    {
        q.push_player(Action::new(label.clone(), kind.clone(), false));
        commands.entity(a).insert(crate::potty::PottyTraining { toddler, asked: false });
        return;
    }
    // A name changed at city hall: whose, and off there (`cityhall`).
    if title == crate::cityhall::CHANGE_NAME
        && let ActionKind::Visit { .. } = kind
        && let (Some(a), Some(person)) = (actor, people.iter().find(|p| p.1.full_name() == label).map(|p| p.0))
        && let Ok(mut q) = queues.get_mut(a)
    {
        q.push_player(Action::new(crate::cityhall::CHANGE_NAME, kind.clone(), false));
        commands.entity(a).insert(crate::cityhall::ChangingName(person));
        return;
    }
    // Someone to leave at the mausoleum, or to take home: off there (`urns`).
    if title == crate::urns::MANAGE
        && let ActionKind::Visit { .. } = kind
        && let Some(a) = actor
    {
        let (kind, label) = (kind.clone(), label.clone());
        commands.queue(move |w: &mut World| {
            let menu = crate::urns::manage_menu(w.get::<crate::inventory::Inventory>(a), w.resource::<crate::urns::Urns>());
            let Some((_, id, leave)) = menu.into_iter().find(|(n, ..)| *n == label) else { return };
            w.entity_mut(a).insert(crate::urns::ManagingDead { id, leave });
            if let Some(mut q) = w.get_mut::<crate::interact::ActionQueue>(a) {
                q.push_player(Action::new(crate::urns::MANAGE, kind, false));
            }
        });
        return;
    }
    // A ghost to restore at the science lab: whose, and off there (`urns`).
    if let ActionKind::Visit { activity, .. } = kind
        && activity == crate::urns::RESTORE_TASK
        && let Some(a) = actor
    {
        let (kind, label) = (kind.clone(), label.clone());
        commands.queue(move |w: &mut World| {
            let Some(id) = crate::urns::restore_choice(w.get::<crate::inventory::Inventory>(a), w.resource::<crate::urns::Urns>(), &label) else { return };
            w.entity_mut(a).insert(crate::urns::RestoringGhost(id));
            if let Some(mut q) = w.get_mut::<crate::interact::ActionQueue>(a) {
                q.push_player(Action::new(label, kind, false));
            }
        });
        return;
    }
    // A grave picked up there and then (the game's `PickUpGrave`, `urns`).
    if let ActionKind::Object { target, .. } = kind
        && label == crate::urns::PICK_UP
        && let Some(a) = actor
    {
        commands.queue(move |w: &mut World| crate::urns::pick_up(w, a, target));
        return;
    }
    // Something swiped picked to give back: off to the mailbox with it (`klepto`).
    if title == crate::klepto::RETURN
        && let ActionKind::Object { .. } = kind
        && let Some(a) = actor
        && let Some((key, _)) = crate::klepto::stolen(inventories.get(a).ok()).into_iter().find(|(_, n)| *n == label)
        && let Ok(mut q) = queues.get_mut(a)
    {
        q.push_player(Action::new("Return Stolen Item", kind.clone(), false));
        commands.entity(a).insert(crate::klepto::Returning(key));
        return;
    }
    // A portrait of someone: the painter to the easel, the sitter before it (`photos`).
    if title == crate::photos::PORTRAIT_MENU
        && let ActionKind::Object { target, .. } = kind
        && let (Some(a), Some(paintee)) = (actor, people.iter().find(|p| p.1.full_name() == label).map(|p| p.0))
    {
        commands.queue(move |w: &mut World| crate::photos::sit_for_portrait(w, a, paintee, target));
        return;
    }
    // Chess with someone: both to the table, a chair each.
    if title == crate::chess::PLAY_WITH
        && let ActionKind::Object { target, def } = kind
        && let (Some(a), Some(other)) = (actor, people.iter().find(|p| p.1.full_name() == label).map(|p| (p.0, p.1)))
        && let Ok(me) = people.get(a).map(|p| (p.0, p.1))
    {
        crate::chess::play_with(&mut queues, target, def, me, other);
        return;
    }
    // An outing with someone: off they both go.
    if let (Some(name), ActionKind::Visit { .. }) = (title.strip_suffix(crate::venues::WITH), &kind)
        && let (Some(a), Some((companion, ..))) = (actor, people.iter().find(|p| p.1.full_name() == label))
    {
        for (who, other) in [(a, companion), (companion, a)] {
            if let Ok(mut q) = queues.get_mut(who) {
                q.push_player(Action::new(name, kind.clone(), false));
            }
            commands.entity(who).insert(crate::venues::OutingWith(other));
        }
        return;
    }
    // A long menu's next page, where it was.
    if let Some(i) = as_more(&kind)
        && let (Some(page), Some(a)) = (pie.pages.get(i).cloned(), actor)
    {
        spawn_pie(&mut commands, &mut pie, parent.0, &title, a, page);
        return;
    }
    // (Opened where its option was clicked, as the game's are.)
    if let Some(i) = as_submenu(&kind)
        && let (Some((title, list)), Some(a)) = (pie.submenus.get(i).cloned(), actor)
    {
        // (Where the menu was: the pointer's still over it.)
        let at = parent.0;
        open_submenu(&mut commands, &mut pie, at, &title, a, list, parent);
        return;
    }
    if let ActionKind::Social { target, social } = kind
        && social == usize::MAX
    {
        for s in &selected {
            commands.entity(s).remove::<Selected>();
        }
        commands.entity(target).insert(Selected);
        return;
    }
    // (Moving out, some of the household: who, kept for the move; the call made.)
    if let (ActionKind::Social { target, social: crate::moveout::MOVE_OUT | crate::moveout::MOVE_OUT_TOGETHER }, Some(a)) = (&kind, actor)
        && let Ok(mut queue) = queues.get_mut(a)
    {
        let together = matches!(kind, ActionKind::Social { social: crate::moveout::MOVE_OUT_TOGETHER, .. });
        let mover = people.get(*target).ok().map(|(_, s, _)| s.id);
        let partnered = |e: Entity| {
            rels_q.get(*target).is_ok_and(|r| r.0.get(&e).is_some_and(|x| matches!(x.status, crate::social::RelStatus::Partner | crate::social::RelStatus::Engaged | crate::social::RelStatus::Married)))
        };
        let partner = together.then(|| people.iter().find(|(e, _, m)| *m && *e != *target && partnered(*e)).map(|(_, s, _)| s.id)).flatten();
        let movers: Vec<u64> = mover.into_iter().chain(partner).collect();
        commands.insert_resource(crate::moveout::MoveOutChoice(movers));
        queue.push_player(Action::new("Move Out", ActionKind::MoveHouse, false));
        return;
    }
    // (The whole household moving: no one split off.)
    if matches!(kind, ActionKind::MoveHouse) {
        commands.remove_resource::<crate::moveout::MoveOutChoice>();
    }
    // (Called over to join the conversation: the call over, then their Chat.)
    if let (ActionKind::Social { target, social: crate::groups::INVITE }, Some(a)) = (&kind, actor)
        && let Ok(mut queue) = queues.get_mut(a)
    {
        queue.0.push_front(crate::groups::invite_action(*target));
        commands.entity(a).insert((crate::groups::CallingOver(*target), crate::anim::ActionClip::new(Some("a_soc_callOver_x"), &[])));
        return;
    }
    // (Relaxing in bed turned to daydreaming, lying on.)
    if let (Some(a), ActionKind::Object { target, def }) = (actor, &kind)
        && label == crate::daydream::DAYDREAM
        && let Ok(mut q) = queues.get_mut(a)
        && let Ok(kind_of) = sofas.get(*target).map(|g| g.kind)
        && crate::daydream::relaxing_in(&q, *target, kind_of)
    {
        crate::daydream::start(&mut q, *def);
        return;
    }
    // (A cuddle with someone on the same sofa: worked out before the queue's taken.)
    let spot = |e: Entity| crate::seatedtalk::cuddle_spot(queues.get(e).ok(), |o| sofas.get(o).ok().map(|g| g.kind));
    let cuddle_ok = match (actor, &kind) {
        (Some(a), ActionKind::Social { target, .. }) => spot(a).is_some() && spot(a) == spot(*target),
        _ => false,
    };
    // (Lying in bed together: had where they lie.)
    let in_bed = cuddle_ok && actor.and_then(spot).is_some_and(|s| s.1);
    let cuddling = match (actor, &kind) {
        (Some(a), ActionKind::Social { target, .. }) => cuddle_ok && cuddles.get(a).is_ok_and(|c| c.with == *target && c.accepted),
        _ => false,
    };
    if let Some(a) = actor
        && let Ok(mut queue) = queues.get_mut(a)
    {
        let mut recipe_choice = label.strip_prefix("Cook: ").or_else(|| label.strip_prefix("Grill: "))
            .and_then(|n| ui_data.as_ref().and_then(|ui| ui.data.recipes.iter().position(|r| r.name == n)));
        // A dish off the food menus: which, and whether for one ("Have Dinner") or everyone.
        let mut for_one = false;
        // (A dish of leftovers: "Eat Leftover Spaghetti".)
        if title == LEFTOVERS
            && let Some(r) = ui_data.as_ref().and_then(|ui| ui.data.recipes.iter().position(|r| r.name == label))
        {
            recipe_choice = Some(r);
            label = format!("Eat Leftover {label}");
        }
        let snack = title == QUICK_MEAL;
        let verb = if snack || title.starts_with("Have ") { Some("Have") } else { title.starts_with("Serve ").then_some("Serve") };
        if let Some(verb) = verb
            && let Some(ui) = ui_data.as_ref()
        {
            let name = label.split(" (§").next().unwrap_or_default().to_string();
            if let Some(r) = ui.data.recipes.iter().position(|r| r.name == name && r.snack == snack) {
                recipe_choice = Some(r);
                for_one = verb == "Have" && !snack;
                label = format!("{verb} {name}");
            }
        }
        // The fish chosen to stock a bowl with (or a goldfish bought: `fishbowl`); a terrarium's
        // species (`terrarium`).
        let mut fish_choice = if title != crate::fishbowl::STOCK {
            None
        } else if let Some(species) = ui_data.as_deref().and_then(|g| crate::terrarium::stock_choice(g, &label)) {
            Some((species, 0))
        } else if label.starts_with(crate::fishbowl::BUY_GOLDFISH) {
            Some((crate::fishbowl::BUY_GOLDFISH.to_string(), 0))
        } else {
            ui_data.as_deref().and_then(|g| {
                let inv = inventories.get(a).ok()?;
                inv.0.iter().find(|s| s.kind == crate::inventory::ItemKind::Fish && crate::fishbowl::stock_label(g, s) == label).map(|s| (s.key.clone(), s.quality))
            })
        };
        if fish_choice.is_some() {
            label = crate::fishbowl::STOCK.to_string();
        }
        // (The way of talking a bird's taught: `terrarium`.)
        if title == crate::terrarium::TEACH_TO_TALK {
            fish_choice = Some((label.clone(), 0));
            label = crate::terrarium::TEACH_TO_TALK.to_string();
        }
        // (What a plant's fertilized with: `gardening`.)
        if let Some(n) = label.strip_prefix(&format!("{}: ", crate::gardening::FERTILIZE))
            && let Some(s) = inventories.get(a).ok().and_then(|inv| inv.0.iter().find(|s| s.name == n || n.starts_with(&format!("{} (", s.name))))
        {
            fish_choice = Some((s.key.clone(), s.quality));
            label = crate::gardening::FERTILIZE.to_string();
        }
        // (The whole garden, the best first: `gardening`.)
        if label == crate::gardening::FERTILIZE_ALL
            && let ActionKind::Object { target, .. } = kind
            && let Some(s) = ui_data.as_ref().zip(inventories.get(a).ok()).and_then(|(u, inv)| crate::gardening::best_fertilizer(&u.data, inv))
        {
            fish_choice = Some((s.key.clone(), s.quality));
            label = crate::gardening::FERTILIZE.to_string();
            commands.entity(a).insert(crate::gardening::FertilizingAll(target));
        }
        // (The bait chosen to fish with, as the menu offered it; "No Bait", none.)
        if let ActionKind::Object { .. } = kind {
            if label == crate::bait::NO_BAIT {
                fish_choice = Some((String::new(), 0));
                label = "Fish".to_string();
            } else if let Some(b) = inventories.get(a).ok().and_then(|inv| crate::bait::chosen(&label, inv, u32::MAX)) {
                fish_choice = Some(b);
                label = "Fish".to_string();
            }
        }
        let mut outfit_choice = label.strip_prefix("Change Into: ").and_then(|n| crate::simbody::OutfitKind::CHOICES.into_iter().find(|k| k.label() == n));
        // (Someone's homework to copy: whose, `rabbitholes`.)
        if let ActionKind::Object { .. } = kind
            && let Some(first) = label.strip_prefix("Copy ").and_then(|l| l.strip_suffix("'s Homework"))
            && let Some(owner) = people.iter().find(|p| p.0 != a && p.1.first == first).map(|p| p.0)
        {
            commands.entity(a).insert(crate::rabbitholes::CopyingHomework(owner));
            info!("homework: copying {first}'s");
            label = crate::rabbitholes::COPY_HOMEWORK.to_string();
        }
        // (A uniform of their career's put on: `careers`.)
        if title == crate::careers::PUT_ON_UNIFORM
            && let Some(u) = jobs.get(a).ok().zip(people.get(a).ok()).and_then(|(j, (_, me, _))| crate::careers::uniforms_reached(j, me).into_iter().find(|(t, _)| *t == label).map(|(_, u)| u))
        {
            outfit_choice = Some(crate::simbody::OutfitKind::Uniform);
            commands.entity(a).insert(crate::simbody::UniformOn(u));
            label = "Put On Uniform".to_string();
        }
        let canvas_choice = label.strip_prefix("Paint: ").and_then(|n| crate::paintings::CANVASES.iter().position(|c| *c == n)).map(|c| c as u8);
        // (Another drink tried: "Drink Soy Chai with Caramel Swirl", as they'd put it.)
        if let Some(ui) = ui_data.as_ref()
            && !ui.data.drinks.try_else.is_empty()
            && title == ui.data.drinks.try_else
            && let Some((_, me, _)) = people.get(a).ok()
        {
            label = crate::hotdrinks::drink_label(&ui.data.drinks, &me.traits, &label);
        }
        // (The composition chosen to perform: "Performing A Love Since Forgotten".)
        let song_choice = (title == crate::instruments::PERFORM)
            .then(|| ui_data.as_ref().and_then(|u| u.data.compositions.iter().position(|c| c.name == label)))
            .flatten()
            .map(|s| s as u16);
        if song_choice.is_some() {
            label = format!("{} {label}", crate::instruments::PERFORMING);
        }
        // (Who's to be serenaded.)
        let serenade = (title == crate::serenade::SERENADE).then(|| people.iter().find(|(_, s, _)| s.full_name() == label).map(|(e, ..)| e)).flatten();
        if serenade.is_some() {
            label = crate::serenade::SERENADE.to_string();
        }
        // (The channel chosen from "Change to...".)
        let channel_choice = (title == CHANGE_CHANNEL).then(|| crate::tvchannels::CHANNELS.iter().position(|c| c.name == label)).flatten().map(|c| c as u8);
        if channel_choice.is_some() {
            label = format!("Watch {label}");
        }
        // (The skill book chosen from the shelf: "Read a Book", that book.)
        let book_choice = (title == READ_SKILL_BOOK)
            .then(|| ui_data.as_ref().and_then(|u| u.data.skill_books.iter().position(|b| label == b.name || label.starts_with(&format!("{} (", b.name)))))
            .flatten()
            .map(|b| b as u16)
            // (Or one of the household's own books.)
            .or_else(|| (title == READ_NOVEL).then(|| ui_data.as_ref().and_then(|u| crate::novels::by_label(&u.data.novels, &label))).flatten().map(|b| crate::novels::NOVEL_CHOICE + b as u16));
        if book_choice.is_some() {
            label = "Read a Book".to_string();
        }
        // Keep the genre with its action: later queued choices must not replace
        // the draft currently being written or survive cancellation of that choice.
        let novel_genre = label.strip_prefix("Write: ").and_then(|n| crate::writing::GENRES.iter().position(|g| g.name == n));
        // (A social chosen from a group's menu by the rest of its name: its whole name.)
        if let ActionKind::Social { social, .. } = kind {
            label = crate::social::social(social).name.to_string();
        }
        // (Others of the household along in the car: "Go to Community Lot with Gretle Goth".)
        if let ActionKind::GoToLot { lot } = kind
            && let Some((to, who)) = title.strip_prefix(TO_COMMUNITY_LOT_WITH).map(|w| (TO_COMMUNITY_LOT, w)).or_else(|| title.strip_prefix(VISIT_LOT_WITH).map(|w| (VISIT_LOT, w)))
        {
            let who = who.trim();
            let here = postures.get(a).ok().map(|p| p.1.translation());
            let along: Vec<Entity> = people
                .iter()
                .filter(|(e, s, member)| *e != a && *member && !s.age.is_little() && (who == EVERYONE || s.full_name() == who) && here.is_some_and(|h| postures.get(*e).is_ok_and(|p| p.1.translation().distance(h) < 60.0)))
                .map(|(e, ..)| e)
                .collect();
            queue.push_player(Action::new(to, ActionKind::GoToLot { lot }, false));
            for f in along {
                if let Ok(mut q) = queues.get_mut(f) {
                    q.push_player(Action::new(to, ActionKind::GoToLot { lot }, false));
                }
            }
            return;
        }
        // (Others of the household along too: "Go Here With...".)
        let go_with = title == GO_HERE_WITH;
        let near = |e: Entity| match (postures.get(a), postures.get(e)) {
            (Ok((_, x, _)), Ok((_, y, _))) => x.translation().distance(y.translation()) < 60.0,
            _ => false,
        };
        let followers: Vec<Entity> = if go_with {
            people.iter().filter(|(e, s, member)| *e != a && *member && !s.age.is_little() && near(*e) && (label == "Everyone" || s.full_name() == label)).map(|(e, ..)| e).collect()
        } else {
            Vec::new()
        };
        if go_with {
            label = "Go Here".to_string();
        }
        let jog = label == "Jog Here";
        // (A trick to teach: "Teach Sit".)
        if title == crate::dogtricks::TEACH {
            label = format!("Teach {label}");
        }
        // (A donation chosen: to which cause, how much.)
        let donation = title
            .strip_prefix("Donate to ")
            .zip(label.strip_prefix("Donate §").and_then(|a| a.parse::<i64>().ok()))
            .map(|(cause, amount)| (cause.trim_start_matches("Undermine ").to_string(), amount));
        if donation.is_some() {
            label = "Donate to Charity".to_string();
        }
        // (Someone asked out to a place picked: "Invite Gretle Goth Out".)
        if let (Some(who), &ActionKind::InviteOut { date, .. }) = (title.strip_prefix("Where to Meet "), &kind) {
            label = if date { format!("Ask {who} Out on Date") } else { format!("Invite {who} Out") };
        }
        // (Someone known chatted with online: "Chat...".)
        // (A report or story begun on someone, gone on with, or scrapped: `careermetrics`.)
        if let ActionKind::Object { .. } = kind
            && let Some(mut j) = jobs.get_mut(a).ok()
        {
            match crate::careermetrics::pick_writing(&mut j.tally, &title, &label) {
                crate::careermetrics::Pick::Begun(name) | crate::careermetrics::Pick::Continued(name) => label = name.to_string(),
                crate::careermetrics::Pick::Scrapped => {
                    notes.push(format!("{} scrapped it.", people.get(a).map(|p| p.1.first.clone()).unwrap_or_default()));
                    return;
                }
                crate::careermetrics::Pick::Other => {}
            }
        }
        let chat_with = (title == CHAT_WITH).then(|| people.iter().find(|(_, s, _)| s.full_name() == label).map(|(e, ..)| e)).flatten();
        if chat_with.is_some() {
            label = format!("Chat with {label}");
        }
        // (Someone picked from a treehouse's menu: "Dump Water on Arlo", "WooHoo with Judy".)
        if let ActionKind::Treehouse { act, .. } = &kind {
            match act {
                crate::treehouse::Act::DumpWater(_) => label = format!("Dump Water on {label}"),
                crate::treehouse::Act::WooHoo(_, false) => label = format!("WooHoo with {label}"),
                crate::treehouse::Act::WooHoo(_, true) => label = format!("Try for Baby with {label}"),
                _ => {}
            }
        }
        let mut action = Action::new(label, kind.clone(), false);
        action.jog = jog;
        action.chat_with = chat_with;
        action.donation = donation;
        action.novel_genre = novel_genre;
        action.outfit_choice = outfit_choice;
        action.canvas_choice = canvas_choice;
        action.channel_choice = channel_choice;
        action.book_choice = book_choice;
        action.fish_choice = fish_choice;
        action.swim_to = swim_to;
        action.recipe_choice = recipe_choice;
        action.song_choice = song_choice;
        action.serenade = serenade;
        action.for_one = for_one;
        // (Sat near each other, a talk had where they sit: before what they sat down to, which
        // carries on after.)
        if let ActionKind::Social { target, social } = action.kind
            && (crate::social::seated_ok(crate::social::social(social))
                || (crate::social::social(social).name == crate::seatedtalk::CUDDLE && cuddle_ok)
                || (cuddling && crate::seatedtalk::WHILE_CUDDLING.contains(&crate::social::social(social).name)))
        {
            let posture = |e: Entity| postures.get(e).ok().map(|(an, tf, f)| (an, tf.translation(), f.map_or(1, |f| f.0)));
            if in_bed || matches!((posture(a), posture(target)), (Some(me), Some(them)) if crate::seatedtalk::sat_together(me, them)) {
                action.seated = true;
                queue.0.push_front(action);
                return;
            }
        }
        queue.push_player(action);
        // (Those along with them: there too, a step apart.)
        if let ActionKind::GoHere(p, level) = kind {
            for (k, f) in followers.into_iter().enumerate() {
                let a = (k as f32 + 1.0) * 2.1;
                let at = p + Vec2::new(a.cos(), a.sin()) * 1.2;
                if let Ok(mut q) = queues.get_mut(f) {
                    q.push_player(Action::new("Go Here", ActionKind::GoHere(at, level), false));
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn hud_buttons(
    mut commands: Commands,
    speed: Query<(&Interaction, &SpeedButton), Changed<Interaction>>,
    queue_btns: Query<(&Interaction, &QueueButton), Changed<Interaction>>,
    member_btns: Query<(&Interaction, &MemberButton), Changed<Interaction>>,
    mut clock: ResMut<GameClock>,
    mut queues: Query<&mut ActionQueue, With<Selected>>,
    selected: Query<Entity, With<Selected>>,
    positions: Query<&Transform, With<Sim>>,
    mut cam: Query<&mut SimsCamera>,
    buy: Res<crate::buy::BuyMode>,
    menu: Res<crate::options::GameMenu>,
) {
    for (i, s) in &speed {
        if *i == Interaction::Pressed && !buy.active && !menu.is_open() {
            clock.set_speed(s.0);
        }
    }
    for (i, b) in &queue_btns {
        // (The panel's buttons are those not already cancelled, in turn.)
        if *i == Interaction::Pressed
            && let Ok(mut q) = queues.single_mut()
            && let Some(a) = q.0.iter_mut().filter(|a| !a.cancel).nth(b.0)
        {
            a.cancel = true;
        }
    }
    for (i, b) in &member_btns {
        if *i == Interaction::Pressed {
            let already = selected.contains(b.0);
            for s in &selected {
                commands.entity(s).remove::<Selected>();
            }
            commands.entity(b.0).insert(Selected);
            // (The selected Sim's portrait clicked again: the camera to them, and following them
            // about.)
            if already
                && let (Ok(tf), Ok(mut c)) = (positions.get(b.0), cam.single_mut())
            {
                c.look_at(tf.translation);
                c.follow(b.0);
            }
        }
    }
}

/// Floor buttons step the viewed floor; the label shows which floor is in view. The walls
/// button (and Home) cycles walls up, cutaway and down.
#[allow(clippy::type_complexity)]
fn floor_controls(
    building: Option<ResMut<crate::building::ActiveBuilding>>,
    buttons: Query<(&Interaction, &FloorButton), Changed<Interaction>>,
    mut label: Query<&mut Text, (With<FloorText>, Without<WallText>)>,
    mut controls: Query<&mut Node, With<FloorControls>>,
    (wall_button, mut wall_text, mut walls, keys): (
        Query<&Interaction, (Changed<Interaction>, With<WallButton>)>,
        Query<&mut Text, (With<WallText>, Without<FloorText>)>,
        ResMut<crate::building::WallMode>,
        Res<ButtonInput<KeyCode>>,
    ),
) {
    if wall_button.iter().any(|i| *i == Interaction::Pressed) || keys.just_pressed(KeyCode::Home) {
        *walls = walls.next();
    }
    for mut t in &mut wall_text {
        if t.0 != walls.label() {
            t.0 = walls.label().to_string();
        }
    }
    let Some(mut b) = building else {
        for mut n in &mut controls {
            n.display = Display::None;
        }
        return;
    };
    for (i, f) in &buttons {
        if *i == Interaction::Pressed {
            b.view_level = (b.view_level as i8 + f.0).clamp(b.data.lowest_storey() as i8, b.top_level as i8) as u8;
        }
    }
    for mut n in &mut controls {
        let want = if b.top_level > 1 { Display::Flex } else { Display::None };
        if n.display != want {
            n.display = want;
        }
    }
    let s = format!("Floor {}", b.view_level);
    for mut t in &mut label {
        if t.0 != s {
            t.0 = s.clone();
        }
    }
}

fn pie_bubble_visuals(mut q: Query<(&Interaction, &mut BackgroundColor), (Changed<Interaction>, With<PieBubble>)>) {
    for (i, mut bg) in &mut q {
        bg.0 = match i {
            Interaction::Pressed => BUBBLE_PRESS,
            Interaction::Hovered => BUBBLE_HOVER,
            Interaction::None => BUBBLE,
        };
    }
}

/// PIE=1: a pie menu opens in the middle of the screen (tests).
fn test_pie(mut commands: Commands, mut pie: ResMut<PieMenu>, time: Res<Time>, sel: Query<Entity, With<Selected>>, windows: Query<&Window, With<PrimaryWindow>>, mut done: Local<bool>) {
    if *done || std::env::var("PIE").is_err() || time.elapsed_secs() < 8.0 {
        return;
    }
    let (Ok(actor), Ok(w)) = (sel.single(), windows.single()) else { return };
    *done = true;
    // (PIE=<n>: n numbered options, a long menu's pages.)
    let options = match std::env::var("PIE").ok().and_then(|v| v.parse::<usize>().ok()) {
        Some(n) => (1..=n).map(|i| (format!("Option {i}"), ActionKind::EatHere)).collect(),
        None => ["Have Dinner ›", "Serve Dinner ›", "Serve Dessert ›", "Have Quick Meal ›", "Bake Birthday Cake", "Clean"].iter().map(|s| (s.to_string(), ActionKind::EatHere)).collect(),
    };
    open_pie(&mut commands, &mut pie, Vec2::new(w.width() * 0.5, w.height() * 0.45), "Fridge", actor, options);
}

/// The acting Sim's portrait in the middle of a pie menu.
fn pie_portrait(
    mut commands: Commands,
    centers: Query<(Entity, &PieCenter), Without<ImageNode>>,
    (mut portraits, mut images): (ResMut<crate::portraits::Portraits>, ResMut<Assets<Image>>),
) {
    for (e, c) in &centers {
        let h = portraits.portrait(&mut images, c.0);
        commands.entity(e).insert((ImageNode::new(h), crate::portraits::PortraitOf(c.0)));
    }
}

fn hud_button_visuals(mut q: Query<(&Interaction, &mut BackgroundColor, Option<&SpeedButton>), With<HudButton>>, clock: Res<GameClock>, modal: Query<(), With<crate::dialog::Modal>>) {
    // (Paused while a question waits for an answer.)
    let speed_now = if modal.is_empty() { clock.speed } else { 0 };
    for (i, mut bg, speed) in &mut q {
        let active = speed.is_some_and(|s| s.0 == speed_now);
        bg.0 = match i {
            Interaction::Pressed => BTN_PRESS,
            Interaction::Hovered => BTN_HOVER,
            Interaction::None if active => Color::srgb(0.25, 0.6, 0.2),
            Interaction::None => BTN_NORMAL,
        };
    }
}

fn motive_color(v: f32) -> Color {
    let t = ((v + 100.0) / 200.0).clamp(0.0, 1.0);
    if t > 0.5 {
        Color::srgb(0.95 - (t - 0.5) * 1.3, 0.85, 0.2)
    } else {
        Color::srgb(0.9, 0.2 + t * 1.3, 0.15)
    }
}

#[allow(clippy::type_complexity)]
fn update_needs_panel(
    sel: Query<(&Sim, &Motives, &Skills, Option<&Job>, Option<&AtWork>, &ActionQueue, &crate::life::Mood), With<Selected>>,
    away_q: Query<(Option<&crate::rabbitholes::AtRabbitHole>, Option<&crate::rabbitholes::SchoolGrades>), With<Selected>>,
    mut name: Query<&mut Text, (With<NeedsName>, Without<NeedsDetail>, Without<TraitsText>)>,
    mut detail: Query<&mut Text, (With<NeedsDetail>, Without<NeedsName>, Without<TraitsText>)>,
    mut traits: Query<&mut Text, (With<TraitsText>, Without<NeedsName>, Without<NeedsDetail>)>,
    mut bars: Query<(&MotiveBar, &mut Node, &mut BackgroundColor)>,
    ui: Option<Res<crate::icons::GameUi>>,
) {
    let Ok((sim, motives, skills, job, at_work, _, mood)) = sel.single() else { return };
    let (away, grades) = away_q.single().unwrap_or((None, None));
    if let Ok(mut t) = traits.single_mut() {
        let s = sim.traits.iter().map(|t| t.name()).collect::<Vec<_>>().join(" · ");
        if t.0 != s {
            t.0 = s;
        }
    }
    if let Ok(mut t) = name.single_mut() {
        let s = format!("{} — {}", sim.full_name(), mood.label());
        if t.0 != s {
            t.0 = s;
        }
    }
    if let Ok(mut t) = detail.single_mut() {
        let job_s = match (job, at_work) {
            (Some(j), Some(_)) => format!("At work: {}", j.describe()),
            (Some(j), None) => format!(
                "{} · {}–{} · performance {:+.0}",
                j.describe(),
                hour_label(j.info().start),
                hour_label(j.info().end),
                j.performance
            ),
            _ if grades.is_some() => format!("School grade: {}", grades.map_or("C", |g| g.letter())),
            _ => match sim.age {
                crate::sim::Age::Baby => "Baby".into(),
                crate::sim::Age::Toddler => "Toddler".into(),
                crate::sim::Age::Elder => "Retired".into(),
                _ => "Unemployed".into(),
            },
        };
        let job_s = match away {
            Some(a) => format!("Away: {} ({})", a.place, a.activity.name),
            None => job_s,
        };
        let mut sk: Vec<String> = skills.0.iter().filter(|(_, v)| **v >= 1.0).map(|(k, v)| format!("{k} {}", *v as u32)).collect();
        sk.sort();
        let s = if sk.is_empty() || ui.is_some() { job_s } else { format!("{job_s} · Skills: {}", sk.join(", ")) };
        if t.0 != s {
            t.0 = s;
        }
    }
    for (bar, mut node, mut bg) in &mut bars {
        let v = motives.0[bar.0];
        let width = Val::Percent(((v + 100.0) / 2.0).clamp(2.0, 100.0));
        if node.width != width {
            node.width = width;
            bg.0 = motive_color(v);
        }
    }
}

fn update_clock_panel(
    clock: Res<GameClock>,
    household: Option<Res<Household>>,
    mut t: Query<&mut Text, (With<ClockText>, Without<FundsText>, Without<SeasonText>)>,
    mut f: Query<&mut Text, (With<FundsText>, Without<ClockText>, Without<SeasonText>)>,
    (mut season, weather, world): (Query<&mut Text, (With<SeasonText>, Without<ClockText>, Without<FundsText>)>, Res<crate::weather::Weather>, Option<Res<crate::data::SelectedWorld>>),
) {
    if let Ok(mut t) = t.single_mut() {
        let s = format!("{} {}", clock.weekday_name(), clock.time_string());
        if t.0 != s {
            t.0 = s;
        }
    }
    // (As the game's: the season and its day, the temperature, the weather, and the moon.)
    if let Ok(mut t) = season.single_mut() {
        let s = if world.is_some_and(|w| crate::weather::vacation(&w.0.name)) || weather.temperature.is_nan() {
            String::new()
        } else {
            // (The moon while it's up.)
            let h = clock.hour_f();
            let moon = if !(6.0..18.0).contains(&h) { format!(" · {}", crate::supernatural::moon_name(clock.minutes)) } else { String::new() };
            format!(
                "{} {}/{} · {:.0}°F · {}{moon}",
                weather.season(clock.day()).name(),
                weather.season_day(clock.day()),
                weather.season_days,
                weather.temperature,
                weather.describe(),
            )
        };
        if t.0 != s {
            t.0 = s;
        }
    }
    if let (Ok(mut f), Some(h)) = (f.single_mut(), household) {
        let s = format!("§{}", crate::lifetime::group(h.funds));
        if f.0 != s {
            f.0 = s;
        }
    }
}

/// What a queued action is shown with, as the game's queue: the object's catalogue picture, or
/// the other Sim's portrait.
#[derive(Clone, PartialEq)]
enum QueuePicture {
    None,
    Object(s3bake::Key),
    Sim(Entity),
}

#[allow(clippy::type_complexity)]
fn update_queue_panel(
    mut commands: Commands,
    panel: Query<Entity, With<QueuePanel>>,
    sel: Query<&ActionQueue, With<Selected>>,
    objects: Query<&GameObject>,
    sims: Query<(), With<Sim>>,
    mut last: Local<Vec<(String, bool)>>,
    (mut ui, mut portraits, mut images): (Option<ResMut<crate::icons::GameUi>>, ResMut<crate::portraits::Portraits>, ResMut<Assets<Image>>),
) {
    let Ok(p) = panel.single() else { return };
    let entries: Vec<(String, QueuePicture)> = sel
        .single()
        .map(|q| {
            q.0.iter()
                .filter(|a| !a.cancel)
                .map(|a| {
                    let pic = match &a.kind {
                        ActionKind::Object { target, .. } | ActionKind::Repair { target } | ActionKind::Upgrade { target, .. } => {
                            objects.get(*target).map_or(QueuePicture::None, |o| QueuePicture::Object(o.objd))
                        }
                        ActionKind::Social { target, .. } | ActionKind::PhoneChat { target } | ActionKind::Invite { target } if sims.contains(*target) => QueuePicture::Sim(*target),
                        // (A game of tag: the other player's picture, as the game's `GetIconKey`.)
                        ActionKind::Outro { target, .. } if a.label == crate::playtag::PLAY_TAG && sims.contains(*target) => QueuePicture::Sim(*target),
                        _ => QueuePicture::None,
                    };
                    (a.label.clone(), pic)
                })
                .collect()
        })
        .unwrap_or_default();
    let sig: Vec<(String, bool)> = entries.iter().map(|(l, p)| (l.clone(), *p != QueuePicture::None)).collect();
    if *last == sig {
        return;
    }
    *last = sig;
    commands.entity(p).despawn_children();
    commands.entity(p).with_children(|c| {
        for (i, (l, pic)) in entries.iter().enumerate() {
            let image = match pic {
                QueuePicture::Object(objd) => ui.as_deref_mut().and_then(|u| u.icon(&mut images, &s3bake::gamedata::thumb_name(objd.2))).map(|h| (h, None)),
                QueuePicture::Sim(e) => Some((portraits.portrait(&mut images, *e), Some(*e))),
                QueuePicture::None => None,
            };
            c.spawn((
                Button,
                HudButton,
                QueueButton(i),
                Node {
                    border_radius: BorderRadius::all(Val::Px(10.0)),
                    padding: UiRect::axes(Val::Px(if image.is_some() { 6.0 } else { 12.0 }), Val::Px(if image.is_some() { 4.0 } else { 8.0 })),
                    border: UiRect::all(Val::Px(2.0)),
                    column_gap: Val::Px(6.0),
                    align_items: AlignItems::Center,
                    ..default()
                },
                BorderColor::all(if i == 0 { PLUMBOB_GREEN } else { Color::WHITE }),
                BackgroundColor(BTN_NORMAL),
                crate::icons::Tooltip(format!("{l} (click to cancel)")),
            ))
            .with_children(|b| {
                if let Some((h, of)) = image {
                    let mut img = b.spawn((
                        ImageNode::new(h),
                        Node { width: Val::Px(30.0), height: Val::Px(30.0), border_radius: BorderRadius::all(Val::Px(6.0)), ..default() },
                        Pickable::IGNORE,
                    ));
                    if let Some(e) = of {
                        img.insert(crate::portraits::PortraitOf(e));
                    }
                }
                b.spawn((text(l.clone(), 15.0, Color::WHITE), Pickable::IGNORE));
            });
        }
    });
}

fn update_members_panel(
    mut commands: Commands,
    panel: Query<Entity, With<MembersPanel>>,
    members: Query<(Entity, &Sim, &crate::life::Mood, Has<Selected>), With<HouseholdMember>>,
    mut last: Local<Vec<(Entity, bool, u8)>>,
    (mut portraits, mut images): (ResMut<crate::portraits::Portraits>, ResMut<Assets<Image>>),
) {
    let Ok(p) = panel.single() else { return };
    let mut list: Vec<(Entity, String, bool, f32)> = members.iter().map(|(e, s, m, sel)| (e, s.first.clone(), sel, m.level())).collect();
    list.sort_by_key(|x| x.0);
    let sig: Vec<(Entity, bool, u8)> = list.iter().map(|x| (x.0, x.2, ((x.3 + 100.0) / 50.0) as u8)).collect();
    if *last == sig {
        return;
    }
    *last = sig;
    commands.entity(p).despawn_children();
    commands.entity(p).with_children(|c| {
        for (e, name, sel, mood) in list {
            c.spawn((
                Button,
                HudButton,
                MemberButton(e),
                Node {
                    border_radius: BorderRadius::all(Val::Px(10.0)),
                    width: Val::Px(170.0),
                    padding: UiRect::all(Val::Px(5.0)),
                    border: UiRect::all(Val::Px(if sel { 3.0 } else { 1.0 })),
                    column_gap: Val::Px(9.0),
                    align_items: AlignItems::Center,
                    ..default()
                },
                BorderColor::all(if sel { PLUMBOB_GREEN } else { Color::srgba(1.0, 1.0, 1.0, 0.4) }),
                BackgroundColor(BTN_NORMAL),
            ))
            .with_children(|b| {
                // The Sim's face, ringed in the colour of their mood.
                b.spawn((
                    Node {
                        width: Val::Px(50.0),
                        height: Val::Px(50.0),
                        border: UiRect::all(Val::Px(3.0)),
                        border_radius: BorderRadius::all(Val::Px(8.0)),
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    BorderColor::all(mood_color(mood)),
                    Pickable::IGNORE,
                ))
                .with_children(|f| {
                    f.spawn((
                        ImageNode::new(portraits.portrait(&mut images, e)),
                        crate::portraits::PortraitOf(e),
                        Node { width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() },
                        Pickable::IGNORE,
                    ));
                });
                b.spawn(text(name, 17.0, Color::WHITE));
            });
        }
    });
}

fn update_notifications(
    mut commands: Commands,
    time: Res<Time>,
    mut notes: ResMut<Notifications>,
    panel: Query<Entity, With<NotesPanel>>,
    mut last: Local<usize>,
    (people, mut portraits, mut images): (Query<(Entity, &Sim, Has<HouseholdMember>)>, ResMut<crate::portraits::Portraits>, ResMut<Assets<Image>>),
) {
    for n in notes.0.iter_mut() {
        n.1 -= time.delta_secs();
    }
    let before = notes.0.len();
    notes.0.retain(|n| n.1 > 0.0);
    let Ok(p) = panel.single() else { return };
    let sig = notes.0.iter().map(|n| n.0.len()).sum::<usize>() + notes.0.len() * 1000;
    if sig == *last && before == notes.0.len() {
        return;
    }
    *last = sig;
    commands.entity(p).despawn_children();
    commands.entity(p).with_children(|c| {
        for (msg, _) in notes.0.iter() {
            // Like the game's, a notice about a Sim carries their picture: the household's Sim
            // (or else anyone about) the notice begins with.
            let starts = |s: &Sim| msg.starts_with(&format!("{} ", s.first)) || msg.starts_with(&format!("{}'", s.first)) || msg.starts_with(&s.full_name());
            let about = people.iter().filter(|(_, s, _)| !s.first.is_empty() && starts(s)).max_by_key(|(_, _, member)| *member).map(|(e, ..)| e);
            c.spawn((
                Node {
                    padding: UiRect::all(Val::Px(if about.is_some() { 6.0 } else { 10.0 })),
                    column_gap: Val::Px(8.0),
                    align_items: AlignItems::Center,
                    border_radius: BorderRadius::all(Val::Px(8.0)),
                    ..default()
                },
                BackgroundColor(crate::menu::NOTICE_BG),
            ))
            .with_children(|b| {
                if let Some(e) = about {
                    b.spawn((
                        Node { width: Val::Px(40.0), height: Val::Px(40.0), flex_shrink: 0.0, border_radius: BorderRadius::all(Val::Px(6.0)), overflow: Overflow::clip(), ..default() },
                        Pickable::IGNORE,
                    ))
                    .with_children(|f| {
                        f.spawn((
                            ImageNode::new(portraits.portrait(&mut images, e)),
                            crate::portraits::PortraitOf(e),
                            Node { width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() },
                        ));
                    });
                }
                b.spawn(text(msg.clone(), 15.0, Color::WHITE));
            });
        }
    });
}

fn keyboard_shortcuts(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    members: Query<Entity, With<HouseholdMember>>,
    selected: Query<Entity, With<Selected>>,
    positions: Query<&Transform, With<Sim>>,
    mut cam: Query<&mut SimsCamera>,
    mut pie: ResMut<PieMenu>,
    grabbing: Option<Res<crate::photos::Grabbing>>,
) {
    // (Taking a picture: its own keys, `photos`.)
    if grabbing.is_some() {
        return;
    }
    if keys.just_pressed(KeyCode::Escape) {
        close_pie(&mut commands, &mut pie);
    }
    if keys.just_pressed(KeyCode::Tab) {
        let mut all: Vec<Entity> = members.iter().collect();
        all.sort();
        if all.is_empty() {
            return;
        }
        let cur = selected.single().ok();
        let idx = cur.and_then(|c| all.iter().position(|e| *e == c)).map(|i| (i + 1) % all.len()).unwrap_or(0);
        for s in &selected {
            commands.entity(s).remove::<Selected>();
        }
        commands.entity(all[idx]).insert(Selected);
        if let (Ok(tf), Ok(mut c)) = (positions.get(all[idx]), cam.single_mut()) {
            c.look_at(tf.translation);
        }
    }
    // C: the camera on the selected Sim, following them about (again: no longer).
    if keys.just_pressed(KeyCode::KeyC)
        && let Ok(s) = selected.single()
        && let (Ok(tf), Ok(mut c)) = (positions.get(s), cam.single_mut())
    {
        if c.follow == Some(s) {
            c.follow = None;
        } else {
            c.look_at(tf.translation);
            c.follow(s);
        }
    }
}

/// The selected Sim's moodlets as coloured chips (positive green, negative red).
#[allow(clippy::too_many_arguments)]
fn update_moodlets_panel(
    mut commands: Commands,
    panel: Query<Entity, With<MoodletsPanel>>,
    sel: Query<(&crate::life::Moodlets, Option<&crate::sim::Sim>), With<Selected>>,
    clock: Res<crate::clock::GameClock>,
    mut ui: Option<ResMut<crate::icons::GameUi>>,
    mut images: ResMut<Assets<Image>>,
    mut last: Local<(Vec<String>, bool, u32)>,
) {
    let Ok(p) = panel.single() else { return };
    let (mut list, who): (Vec<crate::life::Moodlet>, String) = sel.single().map(|(m, s)| (m.0.clone(), s.map(|s| s.first.clone()).unwrap_or_default())).unwrap_or_default();
    list.sort_by_key(|x| -x.value.abs());
    let mut labels: Vec<String> = list.iter().map(crate::life::moodlet_label).collect();
    labels.push(who.clone());
    // (Time left in the tooltips is refreshed every game hour.)
    let hour = (clock.minutes / 60.0) as u32;
    if last.0 == labels && last.1 == ui.is_some() && last.2 == hour {
        return;
    }
    *last = (labels, ui.is_some(), hour);
    commands.entity(p).despawn_children();
    commands.entity(p).with_children(|c| {
        for m in list {
            let v = m.value;
            let (name, desc, icon) = match ui.as_deref() {
                Some(ui) => ui.moodlet_info(m.kind),
                None => (m.kind.def().name.to_string(), m.kind.def().desc.to_string(), String::new()),
            };
            let desc = crate::icons::with_name(&desc, &who);
            let icon = ui.as_deref_mut().and_then(|ui| ui.icon(&mut images, &icon));
            let left = if m.until.is_finite() {
                let h = ((m.until - clock.minutes) / 60.0).max(0.0);
                if h >= 1.0 { format!("\n{h:.0} hours left") } else { format!("\n{:.0} minutes left", h * 60.0) }
            } else {
                String::new()
            };
            let tip = format!("{name} ({}{v})\n{desc}{left}", if v >= 0 { "+" } else { "" });
            let frame = if v > 0 {
                Color::srgb(0.30, 0.78, 0.25)
            } else if v < 0 {
                Color::srgb(0.85, 0.22, 0.18)
            } else {
                Color::srgb(0.9, 0.75, 0.2)
            };
            match icon {
                Some(h) => {
                    c.spawn((
                        Node {
                            width: Val::Px(44.0),
                            height: Val::Px(44.0),
                            border: UiRect::all(Val::Px(3.0)),
                            border_radius: BorderRadius::all(Val::Px(8.0)),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        BorderColor::all(frame),
                        BackgroundColor(Color::srgba(0.95, 0.97, 1.0, 0.95)),
                        Interaction::default(),
                        BlocksWorld,
                        crate::icons::Tooltip(tip),
                    ))
                    .with_children(|b| {
                        b.spawn((crate::icons::icon_bundle(h, 32.0), Pickable::IGNORE));
                    });
                }
                None => {
                    let bg = if v >= 0 { Color::srgba(0.12, 0.45, 0.15, 0.92) } else { Color::srgba(0.55, 0.12, 0.10, 0.92) };
                    c.spawn((
                        Node { padding: UiRect::axes(Val::Px(8.0), Val::Px(4.0)), border_radius: BorderRadius::all(Val::Px(8.0)), ..default() },
                        BackgroundColor(bg),
                        Interaction::default(),
                        crate::icons::Tooltip(tip),
                    ))
                    .with_children(|b| {
                        b.spawn(text(format!("{name} {}{v}", if v >= 0 { "+" } else { "" }), 13.0, Color::WHITE));
                    });
                }
            }
        }
    });
}

/// The selected Sim's skills as the game's skill icons with their levels; the skill's
/// description on hover.
fn update_skill_icons(
    mut commands: Commands,
    row: Query<Entity, With<SkillIcons>>,
    sel: Query<(&Sim, &Skills), With<Selected>>,
    mut ui: Option<ResMut<crate::icons::GameUi>>,
    mut images: ResMut<Assets<Image>>,
    mut last: Local<(Vec<(&'static str, u32)>, bool)>,
) {
    let (Ok(r), Ok((sim, skills))) = (row.single(), sel.single()) else { return };
    let mut list: Vec<(&'static str, u32)> = skills.0.iter().filter(|(k, v)| **v >= 1.0 && !crate::interact::hidden_skill(k)).map(|(k, v)| (*k, *v as u32)).collect();
    list.sort();
    if last.0 == list && last.1 == ui.is_some() {
        return;
    }
    *last = (list.clone(), ui.is_some());
    commands.entity(r).despawn_children();
    let Some(ui) = ui.as_deref_mut() else { return };
    commands.entity(r).with_children(|c| {
        for (name, level) in list {
            let info = ui.data.skill(name).cloned();
            let Some(h) = info.as_ref().and_then(|i| ui.icon(&mut images, &i.icon)) else { continue };
            let max = info.as_ref().map_or(10, |i| i.max_level.max(1));
            let desc = info.as_ref().map(|i| i.desc_for(sim.female).replace("{0.SimFirstName}", &sim.first)).unwrap_or_default();
            let tip = format!("{} — level {level} of {max}\n{desc}", info.as_ref().map_or(name, |i| i.name.as_str()));
            c.spawn((
                Node { flex_direction: FlexDirection::Row, align_items: AlignItems::Center, column_gap: Val::Px(2.0), ..default() },
                Interaction::default(),
                BlocksWorld,
                crate::icons::Tooltip(tip),
            ))
            .with_children(|b| {
                b.spawn((crate::icons::icon_bundle(h, 24.0), Pickable::IGNORE));
                b.spawn((text(level.to_string(), 14.0, Color::srgb(1.0, 0.9, 0.5)), Pickable::IGNORE));
            });
        }
    });
}

/// The selected Sim's traits as the game's icons, named on hover.
fn update_trait_icons(
    mut commands: Commands,
    row: Query<Entity, With<TraitIcons>>,
    sel: Query<&Sim, With<Selected>>,
    mut ui: Option<ResMut<crate::icons::GameUi>>,
    mut images: ResMut<Assets<Image>>,
    mut last: Local<(Vec<crate::life::Trait>, bool)>,
    mut names: Query<&mut Node, With<TraitsText>>,
) {
    let (Ok(r), Ok(sim)) = (row.single(), sel.single()) else { return };
    if last.0 == sim.traits && last.1 == ui.is_some() {
        return;
    }
    *last = (sim.traits.clone(), ui.is_some());
    commands.entity(r).despawn_children();
    let Some(ui) = ui.as_deref_mut() else { return };
    // The icons replace the list of names.
    for mut n in &mut names {
        n.display = Display::None;
    }
    commands.entity(r).with_children(|c| {
        for t in &sim.traits {
            let info = ui.trait_info(*t);
            let Some(h) = info.as_ref().and_then(|i| ui.icon(&mut images, &i.icon)) else { continue };
            let tip = match &info {
                Some(i) if !i.desc.is_empty() => format!("{}\n{}", i.name, i.desc),
                _ => t.name().to_string(),
            };
            c.spawn((crate::icons::icon_bundle(h, 30.0), Interaction::default(), BlocksWorld, crate::icons::Tooltip(tip)));
        }
    });
}

/// The selected Sim's own menu's way to their cell phone.
const PHONE_LABEL: &str = "Phone ›";

/// The phone: call people the selected Sim knows and invite them over.
#[allow(clippy::type_complexity)]
/// The phone's menu asked for from a house phone (clicked in the world).
#[derive(Resource)]
pub struct OpenPhone;

fn phone_button(
    mut commands: Commands,
    buttons: Query<&Interaction, (Changed<Interaction>, With<PhoneButton>)>,
    asked: Option<Res<OpenPhone>>,
    selected: Query<(Entity, &Relationships, &Sim, Has<crate::careers::Job>), With<Selected>>,
    away: Query<(Entity, &Sim), (With<crate::interact::OffLot>, Without<crate::interact::Invited>)>,
    (windows, household): (Query<&Window, With<PrimaryWindow>>, Query<(Entity, &Sim, &Relationships), With<HouseholdMember>>),
    mut pie: ResMut<PieMenu>,
    mut notes: ResMut<Notifications>,
    (work_q, clock, silenced): (Query<(Option<&crate::careers::Job>, Option<&crate::timeoff::TimeOff>, Option<&crate::life::Moodlets>)>, Res<crate::clock::GameClock>, Res<crate::calls::PhonesSilenced>),
    (fires_q, dept, breakin, out_q): (
        Query<(), With<crate::fire::Fire>>,
        Res<crate::fire::FireDepartment>,
        Res<crate::burglar::Break>,
        Query<(), (With<HouseholdMember>, With<crate::visit::OnLot>)>,
    ),
    world: Res<CurrentWorld>,
    ui: Option<Res<crate::layout::UiAssets>>,
    (painters, tones): (Query<&crate::interact::Skills>, Query<&crate::calls::Ringtone>),
) {
    if asked.is_some() {
        commands.remove_resource::<OpenPhone>();
    } else if !buttons.iter().any(|i| *i == Interaction::Pressed) {
        return;
    }
    let Ok((actor, rels, me, has_job)) = selected.single() else { return };
    // The Sims they know, best friends first.
    let mut known: Vec<(f32, Entity, String)> = away.iter().filter(|(e, _)| rels.0.contains_key(e)).map(|(e, s)| (rels.friendship(e), e, s.full_name())).collect();
    if known.is_empty() {
        notes.push("There's nobody to call yet — meet some Sims first!");
    }
    known.sort_by(|a, b| b.0.total_cmp(&a.0));
    known.truncate(12);
    // (The game's "Services...": its Telephone Services dialog once through, `servicesdialog`; only
    // from home, greyed elsewhere: `CallForServices`.)
    let services = ui.as_ref().and_then(|u| u.localize("Gameplay/Objects/Electronics/Phone:Services")).unwrap_or_else(|| "Services".into());
    let mut options: Vec<(String, ActionKind)> = vec![
        (format!("{services}..."), ActionKind::CallServices),
        // (The game's "Throw Party": its picker up during the call, `partypicker`.)
        ("Throw Party...".to_string(), ActionKind::ThrowParty),
    ];
    if out_q.contains(actor) {
        let why = ui.as_ref().and_then(|u| u.localize("Gameplay/Objects/Electronics/Phone/CallForServices:ServicesOnlyOnHomeLot")).unwrap_or_else(|| "You can only call for services on your home lot.".into());
        options[0].1 = ActionKind::Greyed(why);
    }
    // (A photo with the phone's camera, children and up; a scene memorized to paint, from
    // Painting 8: `photos`.)
    if !me.age.is_little() {
        options.push((crate::photos::TAKE_PHOTO.to_string(), crate::photos::take_photo(actor)));
        if painters.get(actor).is_ok_and(|s| s.level("Painting") >= crate::photos::MEMORY_LEVEL) {
            options.push((crate::photos::MEMORIZE.to_string(), crate::photos::take_photo(actor)));
        }
    }
    // Calling someone they know: for a chat, or to invite them over.
    pie.submenus.clear();
    // (The game's "Real Estate and Travel Services...": the household's real estate, its dialog.)
    if me.age.is_grown() && me.age != crate::sim::Age::Child {
        options.push(("Real Estate and Travel Services... ›".to_string(), submenu_kind(pie.submenus.len())));
        pie.submenus.push(("Real Estate and Travel Services".to_string(), vec![("Check Real Estate".to_string(), ActionKind::CheckRealEstate)]));
    }
    // (The cell phone's "Phone Settings..." › "Change Ringtone..." ›: any but the one it rings
    // with, `calls`.)
    if !me.age.is_little() {
        let list: Vec<(String, ActionKind)> = tones.get(actor).copied().unwrap_or_default().others().map(|r| (r.name().to_string(), ActionKind::Notice(String::new()))).collect();
        let ring = pie.submenus.len();
        pie.submenus.push((crate::calls::RINGTONE_MENU.to_string(), list));
        pie.submenus.push((crate::calls::PHONE_SETTINGS.to_string(), vec![(format!("{} ›", crate::calls::RINGTONE_MENU), submenu_kind(ring))]));
        options.push((format!("{} ›", crate::calls::PHONE_SETTINGS), submenu_kind(ring + 1)));
    }
    if !known.is_empty() {
        let chat = known.iter().map(|(_, e, n)| (format!("Chat with {n}"), ActionKind::PhoneChat { target: *e })).collect();
        options.push(("Chat with a Friend ›".to_string(), submenu_kind(pie.submenus.len())));
        pie.submenus.push(("Chat".to_string(), chat));
        let invite = known.iter().map(|(_, e, n)| (format!("Invite {n} Over"), ActionKind::Invite { target: *e })).collect();
        options.push(("Invite Someone Over ›".to_string(), submenu_kind(pie.submenus.len())));
        pie.submenus.push(("Invite Over".to_string(), invite));
        // (Out to a community lot, as the game's `CallInviteToLot`: anyone known well enough,
        // and on a date only someone romantic; the place picked from the town's.)
        let lots: Vec<usize> = (0..world.data.lots.len()).filter(|&l| crate::visit::visitable(&world.data, l)).collect();
        if !lots.is_empty() && !me.age.is_little() {
            for date in [false, true] {
                let mut who: Vec<(String, ActionKind)> = Vec::new();
                for (f, e, n) in &known {
                    let ok = if date {
                        away.get(*e).is_ok_and(|(_, s)| crate::meetups::can_date(me, s, rels, *e))
                    } else {
                        *f >= crate::meetups::INVITE_OUT_MIN
                    };
                    if !ok {
                        continue;
                    }
                    let places = lots.iter().map(|&l| (crate::visit::place_name(&world.data, l), ActionKind::InviteOut { target: *e, lot: l, date })).collect();
                    who.push((format!("{n} ›"), submenu_kind(pie.submenus.len())));
                    pie.submenus.push((format!("Where to Meet {n}"), places));
                }
                if !who.is_empty() {
                    let (label, title) = if date { ("Ask Out on Date ›", "Ask Out on Date") } else { ("Invite Out ›", "Invite Out") };
                    options.push((label.to_string(), submenu_kind(pie.submenus.len())));
                    pie.submenus.push((title.to_string(), who));
                }
            }
        }
        // (A Workaholic calling to Check Up On Work, the game's `CallCheckUpOnWork`.)
        if has_job && me.traits.contains(&crate::life::Trait::Workaholic) {
            options.push(("Check Up On Work".to_string(), ActionKind::CheckUpOnWork));
        }
        // (A prank call, the game's `CallPrank`.)
        if !me.age.is_little() {
            let prank = known.iter().map(|(_, e, n)| (format!("Prank Call {n}"), ActionKind::PrankCall { target: *e })).collect();
            options.push(("Prank Call ›".to_string(), submenu_kind(pie.submenus.len())));
            pie.submenus.push(("Prank Call".to_string(), prank));
        }
    }
    // Grown-ups can adopt: a child through the services' Adoption Service (`AdoptChoice`).
    if me.age.is_grown() && me.age != crate::sim::Age::Child {
        // (And a pet, from the Pets pack's adoption: each kind for its fee.)
        let pets: Vec<(String, ActionKind)> = ["ac", "cc", "ad", "cd", "al", "ah", "ch"]
            .into_iter()
            .map(|k| (format!("{} (§{})", crate::pets::kind_name(k), crate::pets::adoption_fee(k)), ActionKind::AdoptPet { kind: k }))
            .collect();
        options.push(("Adopt a Pet ›".to_string(), submenu_kind(pie.submenus.len())));
        pie.submenus.push(("Adopt a Pet".to_string(), pets));
        options.push(("Move to a New Home".to_string(), ActionKind::MoveHouse));
        // (Some of the household moving out to a home of their own, the game's move split:
        // a grown-up on their own, or with their partner.)
        let members: Vec<(u64, crate::sim::Age)> = household.iter().map(|(_, s, _)| (s.id, s.age)).collect();
        let mut out: Vec<(String, ActionKind)> = Vec::new();
        for (e, s, r) in &household {
            if crate::moveout::may_move_out(&members, &[s.id]) {
                out.push((s.full_name(), ActionKind::Social { target: e, social: crate::moveout::MOVE_OUT }));
            }
            let partner = household.iter().find(|(o, _, _)| r.0.get(o).is_some_and(|x| matches!(x.status, crate::social::RelStatus::Partner | crate::social::RelStatus::Engaged | crate::social::RelStatus::Married)));
            if let Some((_, p, _)) = partner
                && s.id < p.id
                && crate::moveout::may_move_out(&members, &[s.id, p.id])
            {
                out.push((format!("{} and {}", s.first, p.first), ActionKind::Social { target: e, social: crate::moveout::MOVE_OUT_TOGETHER }));
            }
        }
        if !out.is_empty() {
            options.push(("Move Out ›".to_string(), submenu_kind(pie.submenus.len())));
            pie.submenus.push(("Move Out".to_string(), out));
        }
    }
    // Time off work, as the game's "Jobs and Offers...": sick (or fake sick) before a shift, or
    // unpaid days.
    if let Ok((Some(job), off, moodlets)) = work_q.get(actor) {
        let (sick, unpaid) = crate::timeoff::offers(job, off, moodlets, clock.weekday(), clock.hour_f(), clock.minutes);
        if let Some(ask) = sick {
            options.push((ask.label(), ActionKind::TimeOff(ask)));
        }
        if !unpaid.is_empty() {
            options.push(("Take Unpaid Time Off... ›".to_string(), submenu_kind(pie.submenus.len())));
            pie.submenus.push(("Take Unpaid Time Off".to_string(), unpaid.into_iter().map(|a| (a.label(), ActionKind::TimeOff(a))).collect()));
        }
    }
    // (Quitting by phone: the game's `CallToQuitWork`.)
    if has_job {
        options.push(("Quit Job".to_string(), ActionKind::QuitJobCall));
    }
    options.push((if silenced.0 { "Unsilence Phone" } else { "Silence Phone" }.to_string(), ActionKind::SilencePhone));
    // (Emergencies, as the game's: the police while there's a burglar about, the firefighters
    // while there's a fire, neither already called; everybody home while some are out.)
    if breakin.police_wanted() {
        options.insert(0, ("Call Police".to_string(), ActionKind::CallPolice));
    }
    if !fires_q.is_empty() && dept.called.is_none() {
        options.insert(0, ("Call Firefighters".to_string(), ActionKind::CallFirefighters));
    }
    if household.iter().any(|(e, ..)| e != actor && out_q.contains(e)) {
        options.push(("Call Everybody Home".to_string(), ActionKind::CallEverybodyHome));
    }
    // An elder with a job can retire, on a pension.
    if me.age == crate::sim::Age::Elder && has_job {
        options.push(("Retire".to_string(), ActionKind::Retire));
    }
    let at = windows.single().ok().map_or(Vec2::new(600.0, 600.0), |w| Vec2::new(w.width() * 0.4, w.height() - 260.0));
    close_pie(&mut commands, &mut pie);
    pie.at = at;
    open_pie(&mut commands, &mut pie, at, "Phone", actor, options);
}

/// The Save button (and Ctrl+S).
fn save_button(
    buttons: Query<&Interaction, (Changed<Interaction>, With<SaveButton>)>,
    keys: Res<ButtonInput<KeyCode>>,
    mut save: MessageWriter<crate::save::SaveRequest>,
) {
    let ctrl = keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::ControlRight);
    if buttons.iter().any(|i| *i == Interaction::Pressed) || (ctrl && keys.just_pressed(KeyCode::KeyS)) {
        crate::save::request_save(&mut save);
    }
}

/// The selected Sim's wishes: promised ones in gold, offered ones to click and promise, and
/// their lifetime happiness with the rewards button.
fn update_wishes_panel(
    mut commands: Commands,
    panel: Query<Entity, With<WishesPanel>>,
    sel: Query<(&Sim, &crate::wishes::Wishes, Option<&crate::lifetime::LifetimeWish>), With<Selected>>,
    mut ui: Option<ResMut<crate::icons::GameUi>>,
    mut images: ResMut<Assets<Image>>,
    mut last: Local<Vec<String>>,
) {
    let Ok(p) = panel.single() else { return };
    let Ok((sim, w, ltw)) = sel.single() else { return };
    let mut sig: Vec<String> = w.promised.iter().map(|x| format!("P{}", x.text())).collect();
    sig.push(ltw.map_or(String::new(), |l| format!("L{} {}", l.wish, l.status)));
    sig.extend(w.offered.iter().map(|x| format!("O{}", x.text())));
    sig.push(w.points.to_string());
    sig.push(sim.traits.contains(&crate::life::Trait::Ambitious).to_string());
    sig.push(ui.is_some().to_string());
    if *last == sig {
        return;
    }
    *last = sig;
    // A wish as the game's icon in a frame (gold when promised), named on hover.
    let mut icon = |x: &crate::wishes::Wish| -> Option<Handle<Image>> {
        let ui = ui.as_deref_mut()?;
        let name = x.icon(&ui.data.clone());
        ui.icon(&mut images, &name)
    };
    let tile = |promised: bool| {
        (
            Node {
                width: Val::Px(48.0),
                height: Val::Px(48.0),
                border: UiRect::all(Val::Px(3.0)),
                border_radius: BorderRadius::all(Val::Px(24.0)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BorderColor::all(if promised { Color::srgb(1.0, 0.8, 0.2) } else { Color::srgb(0.55, 0.75, 1.0) }),
            BackgroundColor(Color::srgba(0.95, 0.97, 1.0, 0.95)),
        )
    };
    let promised_icons: Vec<Option<Handle<Image>>> = w.promised.iter().map(&mut icon).collect();
    let offered_icons: Vec<Option<Handle<Image>>> = w.offered.iter().map(&mut icon).collect();
    // The lifetime wish, larger, first in the row.
    let lifetime = ltw.map(|l| {
        let d = l.def();
        let data = ui.as_ref().map(|u| u.data.clone());
        let h = ui.as_deref_mut().and_then(|u| u.icon(&mut images, &d.icon(data.as_deref())));
        let tip = format!("Lifetime Wish: {}\n{}\n{} (+{} lifetime happiness)", d.name, d.describe(data.as_deref()), l.status, crate::lifetime::group(d.points(data.as_deref()) as i64));
        (h, tip, l.fulfilled)
    });
    commands.entity(p).despawn_children();
    commands.entity(p).with_children(|c| {
        c.spawn((
            Button,
            HudButton,
            RewardsButton,
            Node { padding: UiRect::axes(Val::Px(8.0), Val::Px(4.0)), border_radius: BorderRadius::all(Val::Px(8.0)), ..default() },
            BackgroundColor(BTN_NORMAL),
        ))
        .with_children(|b| {
            b.spawn(text(format!("Lifetime Happiness: {}", w.points), 13.0, Color::srgb(1.0, 0.85, 0.3)));
        });
        if let Some((Some(h), tip, fulfilled)) = lifetime {
            c.spawn((
                Node {
                    width: Val::Px(58.0),
                    height: Val::Px(58.0),
                    border: UiRect::all(Val::Px(3.0)),
                    border_radius: BorderRadius::all(Val::Px(29.0)),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                BorderColor::all(if fulfilled { Color::srgb(1.0, 0.8, 0.2) } else { PLUMBOB_GREEN }),
                BackgroundColor(Color::srgba(0.95, 0.97, 1.0, 0.95)),
                Interaction::default(),
                BlocksWorld,
                crate::icons::Tooltip(tip),
            ))
            .with_children(|b| {
                b.spawn((crate::icons::icon_bundle(h, 44.0), Pickable::IGNORE));
            });
        }
        for (x, h) in w.promised.iter().zip(promised_icons) {
            let tip = crate::icons::Tooltip(format!("Promised: {} (+{})", x.text(), x.reward_points(&sim.traits)));
            match h {
                Some(h) => {
                    c.spawn((tile(true), Interaction::default(), BlocksWorld, tip)).with_children(|b| {
                        b.spawn((crate::icons::icon_bundle(h, 34.0), Pickable::IGNORE));
                    });
                }
                None => {
                    c.spawn((
                        Node { padding: UiRect::axes(Val::Px(8.0), Val::Px(4.0)), border_radius: BorderRadius::all(Val::Px(8.0)), ..default() },
                        BackgroundColor(Color::srgba(0.55, 0.42, 0.08, 0.95)),
                    ))
                    .with_children(|b| {
                        b.spawn(text(format!("Promised: {} +{}", x.text(), x.reward_points(&sim.traits)), 13.0, Color::WHITE));
                    });
                }
            }
        }
        for (i, (x, h)) in w.offered.iter().zip(offered_icons).enumerate() {
            let tip = crate::icons::Tooltip(format!("{} (+{})\nClick to promise this wish.", x.text(), x.reward_points(&sim.traits)));
            match h {
                Some(h) => {
                    c.spawn((Button, WishButton(i), tile(false), tip)).with_children(|b| {
                        b.spawn((crate::icons::icon_bundle(h, 34.0), Pickable::IGNORE));
                    });
                }
                None => {
                    c.spawn((
                        Button,
                        HudButton,
                        WishButton(i),
                        Node { padding: UiRect::axes(Val::Px(8.0), Val::Px(4.0)), border_radius: BorderRadius::all(Val::Px(8.0)), ..default() },
                        BackgroundColor(BTN_NORMAL),
                    ))
                    .with_children(|b| {
                        b.spawn(text(format!("{} +{}", x.text(), x.reward_points(&sim.traits)), 13.0, Color::srgb(0.85, 0.9, 1.0)));
                    });
                }
            }
        }
    });
}

/// Clicking an offered wish promises it; the LTH button opens the lifetime rewards.
fn wish_buttons(
    mut commands: Commands,
    wishes_btn: Query<(&Interaction, &WishButton), Changed<Interaction>>,
    rewards_btn: Query<&Interaction, (Changed<Interaction>, With<RewardsButton>)>,
    mut sel: Query<(Entity, &Sim, &mut crate::wishes::Wishes), With<Selected>>,
    mut pie: ResMut<PieMenu>,
    (mut questions, ui): (ResMut<crate::dialog::Questions>, Option<Res<crate::icons::GameUi>>),
) {
    let Ok((actor, sim, mut w)) = sel.single_mut() else { return };
    for (i, b) in &wishes_btn {
        if *i == Interaction::Pressed {
            w.promise(b.0);
        }
    }
    // The lifetime rewards, in the game's dialog.
    if rewards_btn.iter().any(|i| *i == Interaction::Pressed)
        && let Some(ui) = ui
    {
        close_pie(&mut commands, &mut pie);
        crate::wishes::ask_reward(&mut questions, &ui.data, actor, sim, &w);
    }
}
