//! The household's dead off the lot, as the game's `Urnstone` has them: a tombstone picked up
//! ("Pick Up Grave", there and then, its ghost not out) goes into the Sim's inventory with who
//! lies there, how they died and their epitaph, shown as an urn; from there it's put down again
//! ("Place Grave": on the lot, where the player sets it, as the game's hand tool), handed to
//! another of the household, or laid to rest in the town's mausoleum ("Manage The Dead", the
//! game's `Mausoleum.ManageDead`: left there, or taken home again). A tombstone stored in the
//! family inventory in Buy mode keeps its dead too. All of it's kept with the game.

use std::collections::BTreeMap;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::PlayMode;
use crate::inventory::{Inventory, ItemKind, Stack};
use crate::save::SavedGrave;

pub struct UrnsPlugin;

impl Plugin for UrnsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Urns>()
            .add_systems(Update, (laid_down, urn_test, offer_restore, ghostly_members).run_if(in_state(PlayMode::Live)))
            .add_systems(OnExit(crate::AppState::InGame), |mut u: ResMut<Urns>| *u = Urns::default());
    }
}

/// The game's words.
pub const PICK_UP: &str = "Pick Up Grave";
pub const PLACE: &str = "Place Grave";
pub const MANAGE: &str = "Manage The Dead";
/// The tombstone's catalogue object (an urn in the inventory, a tombstone on the lot).
pub const URNSTONE: &str = "UrnstoneHuman";

/// The dead kept off the lot, by their ids: in Sims' inventories, the family inventory or the
/// mausoleum (`mausoleum`, which of them rest there).
#[derive(Resource, Default, Clone, Debug, Serialize, Deserialize)]
pub struct Urns {
    pub kept: BTreeMap<u64, SavedGrave>,
    #[serde(default)]
    pub mausoleum: Vec<u64>,
}

impl Urns {
    /// Those resting in the mausoleum: their ids and names.
    pub fn in_mausoleum(&self) -> Vec<(u64, String)> {
        self.mausoleum.iter().filter_map(|id| Some((*id, full_name(self.kept.get(id)?)))).collect()
    }
}

fn full_name(g: &SavedGrave) -> String {
    format!("{} {}", g.sim.first, g.sim.last).trim().to_string()
}

/// The urn of someone in an inventory: its stack (worth nothing: not to be sold).
pub fn stack(id: u64, name: &str) -> Stack {
    Stack { kind: ItemKind::Urn, key: id.to_string(), name: format!("{name}'s Tombstone"), quality: 0, count: 1, worth: 0 }
}

/// Whose urn a stack is.
pub fn id_of(s: &Stack) -> Option<u64> {
    (s.kind == ItemKind::Urn).then(|| s.key.parse().ok()).flatten()
}

/// A grave as it's kept: where it stood, and who lies there (and whom they knew).
fn kept(grave: &crate::ghosts::Grave, tf: &Transform) -> SavedGrave {
    let sim = crate::save::SavedSim { relationships: grave.known.clone(), ..crate::save::saved_look(&grave.sim) };
    SavedGrave { position: tf.translation.to_array(), rotation: tf.rotation.to_array(), cause: grave.cause.clone(), sim, epitaph: grave.epitaph.clone() }
}

/// Whether a grave's ghost is out (it can't be picked up then: `MyGhost`).
fn ghost_out(w: &mut World, grave: Entity) -> bool {
    let mut q = w.query_filtered::<&crate::ghosts::Ghost, Without<crate::ghosts::Resting>>();
    q.iter(w).any(|g| g.grave == grave)
}

/// "Pick Up Grave": the tombstone off the lot and into their inventory (its ghost, resting, with
/// it).
pub fn pick_up(w: &mut World, sim: Entity, grave: Entity) {
    let Some((g, tf)) = w.get::<crate::ghosts::Grave>(grave).cloned().zip(w.get::<Transform>(grave).copied()) else { return };
    if ghost_out(w, grave) {
        w.resource_mut::<crate::interact::Notifications>().push(format!("The ghost of {} is out of the grave.", g.sim.first));
        return;
    }
    let id = g.sim.id;
    let name = g.sim.full_name();
    // (Its resting ghost goes with it.)
    let mut ghosts = w.query::<(Entity, &crate::ghosts::Ghost)>();
    let resting: Vec<Entity> = ghosts.iter(w).filter(|(_, gh)| gh.grave == grave).map(|(e, _)| e).collect();
    for e in resting {
        w.entity_mut(e).despawn();
    }
    w.resource_mut::<Urns>().kept.insert(id, kept(&g, &tf));
    w.entity_mut(grave).despawn();
    let Ok(mut e) = w.get_entity_mut(sim) else { return };
    if !e.contains::<Inventory>() {
        e.insert(Inventory::default());
    }
    if let Some(mut inv) = e.get_mut::<Inventory>() {
        inv.put(stack(id, &name));
    }
    info!("urns: {name}'s tombstone picked up");
}

/// A tombstone stored in the family inventory (`buy`'s Family Inventory button): its dead kept,
/// the stored object knowing whose it is.
pub fn store_grave(w: &mut World, source: Entity) {
    let Some((g, tf)) = w.get::<crate::ghosts::Grave>(source).cloned().zip(w.get::<Transform>(source).copied()) else { return };
    let id = g.sim.id;
    let name = g.sim.full_name();
    w.resource_mut::<Urns>().kept.insert(id, kept(&g, &tf));
    w.entity_mut(source).remove::<crate::ghosts::Grave>();
    let objd = w.resource::<crate::baked::Baked>().0.catalog.iter().find(|c| c.instance_name == URNSTONE).map(|c| c.objd);
    let mut family = w.resource_mut::<crate::familyinv::FamilyInventory>();
    if let Some(o) = family.0.iter_mut().rev().find(|o| Some(o.objd) == objd && o.item.is_none()) {
        o.item = Some(stack(id, &name));
    }
}

/// A tombstone put down again (from a Sim's or the family inventory, in Buy mode): its dead back
/// in it, and its ghost rising from it again.
#[allow(clippy::type_complexity)]
fn laid_down(mut commands: Commands, placed: Query<(Entity, &crate::paintings::Hung), Added<crate::paintings::Hung>>, mut urns: ResMut<Urns>) {
    for (e, hung) in &placed {
        let Some(id) = id_of(&hung.0) else { continue };
        let Some(g) = urns.kept.remove(&id) else { continue };
        urns.mausoleum.retain(|m| *m != id);
        let sim = crate::save::SaveGame::sim(&g.sim);
        let label = format!("{}'s Tombstone", sim.full_name());
        let grave = crate::ghosts::Grave { sim, cause: g.cause.clone(), epitaph: g.epitaph.clone(), known: g.sim.relationships.clone() };
        commands.entity(e).remove::<(crate::paintings::Hung, crate::save::Bought)>().insert(grave).queue_silenced(move |mut w: EntityWorldMut| {
            if let Some(mut obj) = w.get_mut::<crate::interact::GameObject>() {
                obj.name = label;
            }
        });
        info!("urns: a tombstone put down again");
    }
}

/// The mausoleum's "Manage The Dead": whom a Sim may leave there (their urns) and take home (those
/// resting there).
pub fn manage_menu(inv: Option<&Inventory>, urns: &Urns) -> Vec<(String, u64, bool)> {
    let mut out: Vec<(String, u64, bool)> = inv
        .into_iter()
        .flat_map(|i| i.0.iter())
        .filter_map(|s| Some((format!("Leave {}", s.name), id_of(s)?, true)))
        .filter(|(_, id, _)| urns.kept.contains_key(id))
        .collect();
    out.extend(urns.in_mausoleum().into_iter().map(|(id, name)| (format!("Take {name}'s Tombstone"), id, false)));
    out
}

/// Off to the mausoleum to leave someone there, or to take them home.
#[derive(Component, Clone, Copy, Debug)]
pub struct ManagingDead {
    pub id: u64,
    pub leave: bool,
}

/// The mausoleum's errand, as a rabbit hole's activity (a quarter of an hour inside).
pub const MANAGE_TASK: usize = 994;
pub static MANAGE_ACT: crate::rabbitholes::Activity = crate::rabbitholes::Activity {
    name: MANAGE,
    minutes: 15.0,
    cost: 0,
    per_hour: [-4.0, -4.0, -2.0, 0.0, 0.0, 0.0],
    skill: None,
    open: 0.0,
    close: 24.0,
};

/// Back from the mausoleum: the urn left there, or brought home in their inventory.
pub fn managed(w: &mut World, sim: Entity) {
    let Some(m) = w.get::<ManagingDead>(sim).copied() else { return };
    w.entity_mut(sim).remove::<ManagingDead>();
    let Some(name) = w.resource::<Urns>().kept.get(&m.id).map(full_name) else { return };
    if m.leave {
        let Some(mut inv) = w.get_mut::<Inventory>(sim) else { return };
        let Some(i) = inv.0.iter().position(|s| id_of(s) == Some(m.id)) else { return };
        inv.take_one(i);
        let mut urns = w.resource_mut::<Urns>();
        if !urns.mausoleum.contains(&m.id) {
            urns.mausoleum.push(m.id);
        }
        info!("urns: {name} laid to rest in the mausoleum");
    } else {
        let mut urns = w.resource_mut::<Urns>();
        if !urns.mausoleum.contains(&m.id) {
            return;
        }
        urns.mausoleum.retain(|x| *x != m.id);
        if !w.entity(sim).contains::<Inventory>() {
            w.entity_mut(sim).insert(Inventory::default());
        }
        if let Some(mut inv) = w.get_mut::<Inventory>(sim) {
            inv.put(stack(m.id, &name));
        }
        info!("urns: {name} taken home from the mausoleum");
    }
}

/// `URN_TEST=pick` (tests, with `GRAVE=1`): twelve seconds in, the selected Sim picks up the
/// nearest grave; `URN_TEST=mausoleum`: and is off to leave it in the mausoleum.
fn urn_test(
    mut commands: Commands,
    time: Res<Time>,
    world: Res<crate::loading::CurrentWorld>,
    mut me: Query<(Entity, &Transform, &mut crate::interact::ActionQueue), With<crate::sim::Selected>>,
    graves: Query<(Entity, &Transform), With<crate::ghosts::Grave>>,
    inv: Query<&Inventory>,
    mut stage: Local<u8>,
    mut offers: MessageWriter<crate::opportunities::OfferThis>,
) {
    let Ok(v) = std::env::var("URN_TEST") else { return };
    let t = time.elapsed_secs();
    let Ok((e, tf, mut q)) = me.single_mut() else { return };
    match *stage {
        0 if t > 12.0 => {
            let Some((g, _)) = graves.iter().min_by(|a, b| a.1.translation.distance(tf.translation).total_cmp(&b.1.translation.distance(tf.translation))) else { return };
            *stage = 1;
            commands.queue(move |w: &mut World| pick_up(w, e, g));
            info!("urn test: picking up a grave");
        }
        // (`URN_TEST=place`: and put down again three metres ahead, as from Buy mode.)
        1 if t > 14.0 && v == "place" => {
            *stage = 2;
            let Some(s) = inv.get(e).ok().and_then(|i| i.0.iter().find(|s| id_of(s).is_some()).cloned()) else { return };
            let at = tf.translation + tf.rotation * Vec3::new(0.0, 0.0, 3.0);
            let rot = tf.rotation;
            commands.queue(move |w: &mut World| {
                if let Some(mut i) = w.get_mut::<Inventory>(e)
                    && let Some(k) = i.0.iter().position(|x| x.kind == s.kind && x.key == s.key)
                {
                    i.take_one(k);
                }
                let objd = w.resource::<crate::baked::Baked>().0.catalog.iter().find(|c| c.instance_name == URNSTONE).map(|c| c.objd);
                let Some(objd) = objd else { return };
                let placed = w.run_system_cached_with(
                    |In((objd, at, rot)): In<(s3bake::Key, Vec3, Quat)>, mut commands: Commands, mut assets: ResMut<crate::objects::ObjectAssets>, baked: Res<crate::baked::Baked>, catalog: Res<crate::loading::Catalog>, (mut meshes, mut images, mut materials): (ResMut<Assets<Mesh>>, ResMut<Assets<Image>>, ResMut<Assets<StandardMaterial>>)| {
                        let mut ctx = crate::objects::AssetCtx { baked: &baked.0, meshes: &mut meshes, images: &mut images, materials: &mut materials };
                        crate::home::spawn_game_object_rot(&mut commands, &mut assets, &mut ctx, &catalog, objd, at, rot).map(|o| o.entity)
                    },
                    (objd, at, rot),
                );
                if let Ok(Some(o)) = placed {
                    w.entity_mut(o).insert((crate::save::Bought, crate::paintings::Hung(s)));
                }
            });
            info!("urn test: putting the grave down again");
        }
        // (`URN_TEST=restore`: the science lab's opportunity taken, and off to restore the ghost.)
        1 if t > 14.0 && v == "restore" => {
            *stage = 3;
            commands.insert_resource(crate::opportunities::AutoAccept);
            offers.write(crate::opportunities::OfferThis { sim: e, guid: RESTORE_GUID.to_string() });
            info!("urn test: the science lab's opportunity offered");
        }
        3 if t > 17.0 => {
            *stage = 4;
            commands.remove_resource::<crate::opportunities::AutoAccept>();
            let Some(id) = inv.get(e).ok().and_then(|i| i.0.iter().find_map(id_of)) else { return };
            let Some(lot) = (0..world.data.lots.len()).find(|i| crate::opportunities::lot_types(&world.data, *i).contains(&"ScienceLab")) else {
                warn!("urn test: no science lab");
                return;
            };
            commands.entity(e).insert(RestoringGhost(id));
            q.push_player(crate::interact::Action::new("Restore Ghost", crate::interact::ActionKind::Visit { lot, activity: RESTORE_TASK }, false));
            info!("urn test: off to the science lab");
        }
        1 if t > 14.0 && v == "mausoleum" => {
            *stage = 2;
            let Some(id) = inv.get(e).ok().and_then(|i| i.0.iter().find_map(id_of)) else { return };
            let Some(lot) = world.data.lots.iter().position(|l| crate::venues::is_mausoleum(l)) else {
                warn!("urn test: no mausoleum");
                return;
            };
            commands.entity(e).insert(ManagingDead { id, leave: true });
            q.push_player(crate::interact::Action::new(MANAGE, crate::interact::ActionKind::Visit { lot, activity: MANAGE_TASK }, false));
            info!("urn test: off to the mausoleum");
        }
        _ => {}
    }
}

// ---- Restoring a ghost at the science lab ----

/// The game's own opportunity for it, and its words.
pub const RESTORE_GUID: &str = "Special_RestoreGhost";
pub const RESTORE: &str = "Restore Ghost...";
const NEEDS_URN: &str = "You must have an urn of a restorable ghost in your inventory.";
const CANNOT_AFFORD: &str = "You can't afford to restore a ghost!";
/// What it costs once the opportunity's done (`kGhostRestorationCost`), how long it takes
/// (`kInteractionLength`), and how well the living must like the dead to be offered it
/// (`kMinRelationshipToRestoreGhost`).
pub const RESTORE_COST: i64 = 3000;
const RESTORE_MINUTES: f32 = 60.0;
const MIN_LIKING: f32 = 50.0;
/// The most a household holds.
const HOUSEHOLD_MAX: usize = 8;

/// A playable ghost: one of the household again, see-through in the colour of how they died.
#[derive(Component, Clone, Debug)]
pub struct PlayableGhost {
    pub cause: String,
}

impl PlayableGhost {
    pub fn new(cause: &str) -> Self {
        Self { cause: cause.to_string() }
    }
}

/// Playable ghosts' bodies made ghostly (`ghosts`).
fn ghostly_members(mut commands: Commands, added: Query<(Entity, &PlayableGhost), Added<PlayableGhost>>) {
    for (e, g) in &added {
        commands.entity(e).try_insert(crate::ghosts::Ghostly(crate::ghosts::tint(&g.cause)));
    }
}

/// Off to the science lab to restore whose ghost.
#[derive(Component, Clone, Copy, Debug)]
pub struct RestoringGhost(pub u64);

pub const RESTORE_TASK: usize = 993;
pub static RESTORE_ACT: crate::rabbitholes::Activity = crate::rabbitholes::Activity {
    name: "Restore Ghost",
    minutes: RESTORE_MINUTES,
    cost: 0,
    per_hour: [-4.0, -4.0, -2.0, 0.0, 0.0, 0.0],
    skill: None,
    open: 0.0,
    close: 24.0,
};

/// Whether the opportunity for it's on, or done already (then it costs).
pub fn restore_state(opps: Option<&crate::opportunities::SimOpportunities>, data: &s3bake::GameDataBaked) -> (bool, bool) {
    let active = opps.is_some_and(|o| o.active.iter().any(|a| data.opportunities.get(a.index).is_some_and(|x| x.guid == RESTORE_GUID)));
    let done = opps.is_some_and(|o| o.done.iter().any(|g| g == RESTORE_GUID));
    (active, done)
}

/// The science lab's "Restore Ghost..." (`ScienceLab.RestoreGhost`): once the opportunity's on or
/// done, a ghost to restore for each urn they carry ("Restore Ghost of Bella Goth", its cost once
/// done), greyed without one, or without the money.
pub fn restore_menu(inv: Option<&Inventory>, urns: &Urns, active: bool, done: bool, funds: i64, household: usize) -> Vec<(String, Option<String>)> {
    if !active && !done {
        return Vec::new();
    }
    let carried: Vec<(u64, String)> = inv.into_iter().flat_map(|i| i.0.iter()).filter_map(|s| Some((id_of(s)?, s))).filter_map(|(id, _)| Some((id, full_name(urns.kept.get(&id)?)))).collect();
    if carried.is_empty() {
        return vec![(RESTORE.to_string(), Some(NEEDS_URN.to_string()))];
    }
    carried
        .into_iter()
        .map(|(_, name)| {
            let label = if done { format!("Restore Ghost of {name} (§{RESTORE_COST})") } else { format!("Restore Ghost of {name}") };
            let why = if household >= HOUSEHOLD_MAX {
                Some("Your household is full.".to_string())
            } else if done && funds < RESTORE_COST {
                Some(CANNOT_AFFORD.to_string())
            } else {
                None
            };
            (label, why)
        })
        .collect()
}

/// Whose urn a menu entry's for.
pub fn restore_choice(inv: Option<&Inventory>, urns: &Urns, label: &str) -> Option<u64> {
    inv.into_iter().flat_map(|i| i.0.iter()).filter_map(id_of).find(|id| urns.kept.get(id).is_some_and(|g| label.starts_with(&format!("Restore Ghost of {}", full_name(g)))))
}

/// Back from the science lab: the ghost theirs again, one of the household; the opportunity
/// done, or the fee paid (or billed).
pub fn restored(w: &mut World, sim: Entity) {
    let Some(RestoringGhost(id)) = w.get::<RestoringGhost>(sim).copied() else { return };
    w.entity_mut(sim).remove::<RestoringGhost>();
    let members = w.query_filtered::<(), With<crate::sim::HouseholdMember>>().iter(w).count();
    if members >= HOUSEHOLD_MAX {
        w.resource_mut::<crate::interact::Notifications>().push("You can't complete this opportunity because your household is currently full.");
        return;
    }
    let Some(mut inv) = w.get_mut::<Inventory>(sim) else { return };
    let Some(i) = inv.0.iter().position(|s| id_of(s) == Some(id)) else { return };
    inv.take_one(i);
    let Some(g) = w.resource_mut::<Urns>().kept.remove(&id) else { return };
    // (The opportunity done, or the fee.)
    let data = w.resource::<crate::icons::GameUi>().data.clone();
    let (active, _) = restore_state(w.get::<crate::opportunities::SimOpportunities>(sim), &data);
    let mut words = Vec::new();
    if active {
        if let Some(mut o) = w.get_mut::<crate::opportunities::SimOpportunities>(sim) {
            o.active.retain(|a| data.opportunities.get(a.index).is_none_or(|x| x.guid != RESTORE_GUID));
            o.done.push(RESTORE_GUID.to_string());
        }
        if let Some(o) = data.opportunities.iter().find(|o| o.guid == RESTORE_GUID) {
            words.push(format!("Opportunity complete: {}. {}", o.name, o.completion.trim()));
        }
    } else if let Some(mut h) = w.get_resource_mut::<crate::interact::Household>() {
        if h.funds >= RESTORE_COST {
            h.funds -= RESTORE_COST;
        } else {
            words.push("You don't have enough money to pay for the restoration. Expect a hefty bill in the future!".to_string());
        }
    }
    let at = w.get::<Transform>(sim).map_or(Vec3::ZERO, |t| t.translation + t.rotation * Vec3::new(1.0, 0.0, 0.5));
    let mut ghost = crate::save::SaveGame::sim(&g.sim);
    ghost.id = id;
    let name = ghost.full_name();
    w.resource_mut::<crate::family::Genealogy>().note(ghost.id, &name, ghost.female);
    let g_e = crate::sim::spawn_member(w, ghost, at);
    w.entity_mut(g_e).insert(PlayableGhost::new(&g.cause));
    words.push(format!("The ghost of {name} has been restored and has joined the household!"));
    let mut notes = w.resource_mut::<crate::interact::Notifications>();
    for t in words {
        notes.push(t);
    }
    info!("urns: {name}'s ghost restored");
}

/// The opportunity offered (`Special_RestoreGhost`, by phone): once a day or so, to one of the
/// household (a teen or older) who liked someone now dead well enough (`kMinRelationshipToRestoreGhost`)
/// whose tombstone the household has, if the town has a science lab and there's room for them.
#[allow(clippy::type_complexity)]
fn offer_restore(
    clock: Res<crate::clock::GameClock>,
    world: Res<crate::loading::CurrentWorld>,
    ui: Option<Res<crate::icons::GameUi>>,
    urns: Res<Urns>,
    graves: Query<&crate::ghosts::Grave>,
    sims: Query<(Entity, &crate::sim::Sim, Option<&crate::opportunities::SimOpportunities>), With<crate::sim::HouseholdMember>>,
    mut offers: MessageWriter<crate::opportunities::OfferThis>,
    mut next: Local<f64>,
) {
    let Some(ui) = ui else { return };
    if clock.minutes < *next || !(9.0..19.0).contains(&clock.hour_f()) {
        if *next == 0.0 {
            *next = clock.minutes + 120.0;
        }
        return;
    }
    *next = clock.minutes + if std::env::var_os("RESTORE_OFFER").is_some() { 30.0 } else { 600.0 + rand::random::<f64>() * 900.0 };
    let lab = (0..world.data.lots.len()).any(|i| crate::opportunities::lot_types(&world.data, i).contains(&"ScienceLab"));
    if !lab || sims.iter().count() >= HOUSEHOLD_MAX || !ui.data.opportunities.iter().any(|o| o.guid == RESTORE_GUID) {
        return;
    }
    // (Who they knew: the dead's own record of them, kept with their tombstone.)
    let dead: Vec<&Vec<crate::save::SavedRel>> = graves.iter().map(|g| &g.known).chain(urns.kept.values().map(|g| &g.sim.relationships)).collect();
    for (e, sim, opps) in &sims {
        let (active, done) = restore_state(opps, &ui.data);
        if active || done || !sim.age.is_grown() || sim.age == crate::sim::Age::Child || opps.is_some_and(|o| o.active.len() >= 3) {
            continue;
        }
        if dead.iter().any(|rels| rels.iter().any(|r| r.with == sim.id && r.friendship >= MIN_LIKING)) {
            offers.write(crate::opportunities::OfferThis { sim: e, guid: RESTORE_GUID.to_string() });
            info!("urns: the science lab calls {} about restoring a ghost", sim.first);
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grave(id: u64, first: &str) -> SavedGrave {
        SavedGrave { position: [0.0; 3], rotation: [0.0, 0.0, 0.0, 1.0], cause: "of old age".into(), sim: crate::save::saved_sim_for_test(id, first), epitaph: String::new() }
    }

    #[test]
    fn an_urn_is_whose_it_is_and_not_for_sale() {
        let s = stack(42, "Bella Goth");
        assert_eq!(s.name, "Bella Goth's Tombstone");
        assert_eq!(id_of(&s), Some(42));
        assert_eq!(s.worth, 0);
        let me = crate::sim::random_sim(&mut rand::rng(), "T", Some(true), crate::sim::Age::Adult);
        assert!(crate::inventory::stack_actions(&me, &s).iter().all(|(l, _)| !l.starts_with("Sell")), "urns aren't sold");
        assert!(crate::inventory::stack_actions(&me, &s).iter().any(|(l, _)| l == PLACE));
    }

    #[test]
    fn a_ghost_is_restored_once_the_opportunitys_on_and_for_a_fee_after() {
        let mut urns = Urns::default();
        urns.kept.insert(7, grave(7, "Cal"));
        let mut inv = Inventory::default();
        assert!(restore_menu(Some(&inv), &urns, false, false, 9000, 3).is_empty(), "not before the opportunity");
        let none = restore_menu(Some(&inv), &urns, true, false, 9000, 3);
        assert_eq!(none, vec![(RESTORE.to_string(), Some(NEEDS_URN.to_string()))], "greyed without an urn");
        let name = full_name(&urns.kept[&7]);
        inv.put(stack(7, &name));
        let free = restore_menu(Some(&inv), &urns, true, false, 0, 3);
        assert_eq!(free[0], (format!("Restore Ghost of {name}"), None));
        assert_eq!(restore_choice(Some(&inv), &urns, &free[0].0), Some(7));
        let paid = restore_menu(Some(&inv), &urns, false, true, 100, 3);
        assert!(paid[0].0.ends_with("(§3000)") && paid[0].1.as_deref() == Some(CANNOT_AFFORD));
        assert_eq!(restore_choice(Some(&inv), &urns, &paid[0].0), Some(7));
        assert!(restore_menu(Some(&inv), &urns, true, false, 9000, 8)[0].1.is_some(), "no room");
    }

    #[test]
    fn the_mausoleum_takes_urns_carried_and_gives_back_those_resting() {
        let mut urns = Urns::default();
        urns.kept.insert(1, grave(1, "Ann"));
        urns.kept.insert(2, grave(2, "Bob"));
        urns.mausoleum.push(2);
        let mut inv = Inventory::default();
        inv.put(stack(1, "Ann T"));
        let menu = manage_menu(Some(&inv), &urns);
        assert_eq!(menu.len(), 2);
        assert!(menu.iter().any(|(l, id, leave)| l.starts_with("Leave Ann") && *id == 1 && *leave));
        assert!(menu.iter().any(|(l, id, leave)| l.starts_with("Take Bob") && *id == 2 && !*leave));
    }
}
