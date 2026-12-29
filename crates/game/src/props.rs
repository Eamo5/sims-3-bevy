//! Props in Sims' hands: the plate and fork while eating, the book being read, the toothbrush,
//! the guitar. A Sim clip like `a2o_eat_stand_fork_neat_x` comes with clips for its props
//! (`…_fork`), whose `transformBone` track places the prop in the slot it is parented to (the
//! clips' parent events name the hand slots). Each prop is the game's own object, attached to
//! that slot joint for as long as the Sim's clip uses it.

use std::collections::{HashMap, HashSet};

use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};

use crate::{AppState, PlayMode};
use crate::anim::{ClipLibrary, ClipPlayer};
use crate::baked::Baked;
use crate::objects::{AssetCtx, CpuPart, ObjectAssets};
use crate::simbody::Skeleton;
use s3bake::types::Key;

pub struct PropsPlugin;

impl Plugin for PropsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, hold_props.after(crate::anim::drive_skeletons).run_if(in_state(PlayMode::Live)))
            .add_systems(OnEnter(AppState::InGame), read_props)
            .add_systems(Update, ready_props.run_if(in_state(AppState::InGame).and_then(resource_exists::<PropsToReady>)));
    }
}

/// The props the game's clips use: the clip actor, the object it is, the slot it is held in
/// (from the clips' parent events: Sims eat standing with the plate in the right hand and the
/// fork in the left), and where the object's `transformBone` sits in its model (its rig's bind
/// pose: the guitar's model stands on the floor, its middle 0.44 m up), and a nudge in the
/// slot: the game rests the guitar against the body with IK the clips leave to the engine.
const PROPS: &[(&str, &str, &str, [f32; 3], [f32; 3])] = &[
    ("fork", "UtensilFork", "b__L_Hand_slot", [0.0; 3], [0.0; 3]),
    ("plateDinner", "Plate", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    ("book", "BookGeneral", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    ("toothbrush", "Toothbrush", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    ("sponge", "AccessorySponge", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    // (A pet's brush, as brushing a pet: the Pets pack's.)
    ("brush", "accessoryPetBrushSmallPets", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    // (An Art Appraiser's art scanner.)
    ("artScanner", "accessoryArtScanner", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    // (Mucking out a box stall.)
    ("pitchfork", "accessoryPitchforkAdult", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    ("toiletBrush", "ToiletBrush", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    // (The mop's clip carries it about from the Sim's root.)
    ("mop", "cleaningMop", "b__ROOT__", [0.0; 3], [0.0; 3]),
    ("guitar", "musicalInstrumentGuitar", "b__R_carry_slot", [0.0, 0.43762, -0.020687], [0.0, -0.08, 0.17]),
    ("spatula", "Spatula", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    ("scythe", "DeathScythe", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    ("newspaperReading", "NewspaperReading", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    ("bills", "billsSingle", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    // (An autograph's pen: the game's `social_Autograph`.)
    ("signingPen", "SigningPen", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    // (A protester's picket sign, `protests`.)
    ("signsPicket", "SignsPicket", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    ("repomanGun", "RepomanGun", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    ("wateringCan", "WateringCan", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    ("fishingPole", "FishingPole", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    ("fishingRod", "FishingPole", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    ("fireExtinguisher", "FireExtinguisher", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    ("bag", "AccessoryBurglarBag", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    ("phone", "PhoneCell", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    ("phone1", "PhoneCell", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    ("VGcontroller", "VideoGameSystemController", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    ("VGcontroller2", "VideoGameSystemController", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    ("vrGoggles", "VRGoggles", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    ("coffeeCup", "CoffeeCup", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    ("blender", "BlenderBar", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    ("glassBar01", "GlassBar", "b__L_Hand_slot", [0.0; 3], [0.0; 3]),
    ("glassBar", "GlassBar", "b__L_Hand_slot", [0.0; 3], [0.0; 3]),
    ("plate", "Plate", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    ("trashbag", "TrashBag", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    ("clothesBag", "clothesBag", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    ("newspaper", "Newspaper", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    ("foodTray", "FoodTray", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    // (The serving platter, carried from the stove.)
    ("carryObject", "PlateServing", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    ("fryingPan", "FryingPan", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    ("cuttingBoard", "CuttingBoard", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    ("knife", "KnifeLarge", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    ("cookingKnife", "KnifeLarge", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    ("newspaperRolled", "NewspaperRolled", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    ("wrench", "Wrench", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    ("firePitSkewer", "FirePitSkewer", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    ("fireplaceLighter", "AccessoryFireplaceLighter", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    ("poker", "AccessoryFireplacePoker", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    ("fireplacePoker", "AccessoryFireplacePoker", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    ("mixingBowl", "mixingBowlChild", "b__L_Hand_slot", [0.0; 3], [0.0; 3]),
    ("spoon", "spoonChild", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    ("platePaper", "PlatePaper", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    // (From a vending machine.)
    ("soda", "foodVendDrink", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    ("candy", "foodVendCandyBar", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    ("hamburger", "FoodEatHamburger", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    ("ducky", "RubberDucky", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    ("baseball", "BaseBall", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    ("rake", "accessoryRakeAdult", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    ("snowBallAccessory", "accessorySnowBall", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    ("treat", "accessoryDogTreat", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    // (A game of fetch's stick: thrown, and carried back in the dog's mouth.)
    ("stick", "accessoryPetFetchStick", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    // (Cleaning a horse's hooves.)
    ("hoofPick", "accessoryHoofPick", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    // (Drying off a pet bathed.)
    ("hairDryer", "accessoryHairDryer", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    // (Tug of war's rope, a rig of its own: in the Sim's hand, and taken in the dog's mouth.)
    ("ropeFK", "accessoryToyRopeFK", "b__L_Hand_slot", [0.0; 3], [0.0; 3]),
    ("ropeIK", "accessoryToyRopeIK", "b__L_Hand_slot", [0.0; 3], [0.0; 3]),
    ("wand", "magicWandClassic", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    // (Hopscotch's marker, tossed onto the court: its clip carries it from the Sim's root.)
    ("marker", "accessoryMarkerHopscotch", "b__ROOT__", [0.0; 3], [0.0; 3]),
    // (The packs' games and instruments.)
    ("cue", "PoolCue", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    ("mic", "accessoryMic", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    ("dartInHand", "dartboardDart", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    ("bowlingBall", "bowlingBall", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    ("drumStick", "drumstick", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    ("drumStick1", "drumstick", "b__L_Hand_slot", [0.0; 3], [0.0; 3]),
    ("horseShoe", "accessoryHorseshoe", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    ("puckInHand", "shuffleboardPuck", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    ("arcadeWhackAGnomeMallet", "arcadeWhackAGnomeMallet", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    // (A block from the activity table, played with and stacked.)
    ("block", "activityTableSingleBlock", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    // (Looking out of a treehouse's window: the clubhouse's spyglass, the hideaway's alien
    // scanner; a bucket of water tipped out of one.)
    ("spyglass", "accessorySpyglass", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    ("alienScanner", "accessoryAlienScanner", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    ("bucket", "accessoryBucket", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    // (A bottle of nectar taken out of the maker, and a glass of it tasted.)
    ("nectarBottle", "NectarBottle", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    ("glass", "NectarGlass", "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
    // (A snake charmer's pungi, its gourd's mouthpiece at the lips.)
    ("pungi", "Pungi", "b__mouth_slot", [0.0, 0.0, 0.269748], [0.0; 3]),
    // (Whichever stuffed animal or toy is being played with.)
    ("stuffedAnimal", ANY, "b__R_carry_slot", [0.0; 3], [0.0; 3]),
    // (Whichever pet rock is played with.)
    ("petStone", ANY, "b__R_Hand_slot", [0.0; 3], [0.0; 3]),
];

/// A prop that's the object being used itself, whatever it is.
const ANY: &str = "*";

/// The clip-actor suffixes that are props (for the clip bake).
pub fn prop_actor(suffix: &str) -> bool {
    PROPS.iter().any(|(a, ..)| a.eq_ignore_ascii_case(suffix))
}

/// The props a Sim is holding: which one, its entity and the slot (rig bone) it hangs from, and
/// the object put away while its copy is in hand (the guitar played from where it stood).
#[derive(Component, Default)]
pub struct HeldProps(Vec<(usize, Entity, usize)>, Option<Entity>, HashMap<usize, bool>);

/// A prop's model as read, with the textures no other before it has.
struct ReadModel {
    key: Key,
    parts: Vec<CpuPart>,
    textures: Vec<(Key, Option<Image>)>,
}

/// The props' models: being read off the main thread as play begins, then handed over one a frame,
/// so that none has to be read as it's first taken in hand.
#[derive(Resource)]
enum PropsToReady {
    Reading(Task<Vec<ReadModel>>),
    Read(Vec<ReadModel>),
}

/// The textures some parts are drawn with, in any state, that haven't been `seen`.
fn new_textures(parts: &[CpuPart], seen: &mut HashSet<Key>) -> Vec<Key> {
    parts.iter().flat_map(|p| p.tex.into_iter().chain(p.states.iter().map(|s| s.1))).filter(|k| seen.insert(*k)).collect()
}

fn read_props(mut commands: Commands, data: Res<Baked>) {
    let baked = data.0.clone();
    let task = AsyncComputeTaskPool::get().spawn(async move {
        let (mut models, mut textures) = (HashSet::new(), HashSet::new());
        let mut read = Vec::new();
        for c in baked.catalog.iter().filter(|c| PROPS.iter().any(|(_, o, ..)| *o == c.instance_name)) {
            for key in c.models.iter().copied() {
                if !models.insert(key) {
                    continue;
                }
                let Some(parts) = baked.model(&key).map(crate::objects::cpu_model) else { continue };
                let textures = new_textures(&parts, &mut textures).into_iter().map(|k| (k, crate::objects::cpu_texture(&baked, k))).collect();
                read.push(ReadModel { key, parts, textures });
            }
        }
        read
    });
    commands.insert_resource(PropsToReady::Reading(task));
}

fn ready_props(
    mut commands: Commands,
    mut waiting: ResMut<PropsToReady>,
    data: Res<Baked>,
    mut assets: ResMut<ObjectAssets>,
    (mut meshes, mut images, mut materials): (ResMut<Assets<Mesh>>, ResMut<Assets<Image>>, ResMut<Assets<StandardMaterial>>),
) {
    let read = match &mut *waiting {
        PropsToReady::Reading(task) => {
            if let Some(read) = block_on(poll_once(task)) {
                *waiting = PropsToReady::Read(read);
            }
            return;
        }
        PropsToReady::Read(read) => read,
    };
    let Some(m) = read.pop() else {
        commands.remove_resource::<PropsToReady>();
        return;
    };
    for (k, img) in m.textures {
        assets.ingest_texture(&mut images, k, img);
    }
    // (One taken in hand meanwhile has been made already.)
    if !assets.has_model(m.key) {
        let mut ctx = AssetCtx { baked: &data.0, meshes: &mut meshes, images: &mut images, materials: &mut materials };
        assets.ingest_model(&mut ctx, m.key, m.parts);
    }
}

/// A prop in a Sim's hand.
#[derive(Component)]
struct Prop;

/// An object put away while its copy's in a Sim's hand (the guitar played from where it stood):
/// kept out of sight whatever storey's shown.
#[derive(Component)]
pub struct InHand;

#[allow(clippy::too_many_arguments)]
#[allow(clippy::type_complexity)]
fn hold_props(
    mut commands: Commands,
    data: Res<Baked>,
    mut lib: ResMut<ClipLibrary>,
    mut assets: ResMut<ObjectAssets>,
    (mut meshes, mut images, mut materials): (ResMut<Assets<Mesh>>, ResMut<Assets<Image>>, ResMut<Assets<StandardMaterial>>),
    mut sims: Query<(
        Entity,
        &ClipPlayer,
        &Skeleton,
        Option<&mut HeldProps>,
        &crate::interact::ActionQueue,
        Has<crate::anim::ActionClip>,
        Option<&crate::anim::Carrying>,
        &crate::sim::SimAnim,
        Has<crate::seatedtalk::TalkOverlay>,
    )>,
    (mut props, mut shown): (Query<&mut Transform, With<Prop>>, Query<&mut Visibility, (With<Prop>, Without<crate::interact::GameObject>)>),
    mut placed: Query<(&crate::interact::GameObject, &mut Visibility), Without<Prop>>,
    pets: Query<&crate::pets::PetSkeleton>,
    (rigs, kids, mut bones): (Query<&crate::objanim::ObjectRig>, Query<&Children>, Query<&mut Transform, (Without<Prop>, Without<crate::sim::Sim>, Without<crate::interact::GameObject>)>),
    (globals, parents): (Query<&GlobalTransform>, Query<&ChildOf>),
    mut objects: Local<Option<HashMap<String, Key>>>,
    mut companions: Local<HashMap<String, Vec<(usize, String)>>>,
) {
    // The props' objects, by the game's internal names.
    let objects = objects.get_or_insert_with(|| {
        data.0.catalog.iter().filter(|c| PROPS.iter().any(|(_, o, ..)| *o == c.instance_name)).map(|c| (c.instance_name.clone(), c.objd)).collect()
    });
    for (sim, player, skel, held, queue, acting, carrying, anim, talking) in &mut sims {
        // (Something carried: the carry clip's props, at its time.)
        let carry = carrying.filter(|_| crate::anim::Carrying::shows(anim.pose, acting)).map(|c| c.0);
        let (clip_of, time_of) = match carry {
            Some(c) => (c.to_string(), player.carry_time),
            None => (player.name.clone(), player.time),
        };
        // The props this clip has clips for.
        let want = companions
            .entry(clip_of.clone())
            .or_insert_with(|| {
                let Some(stem) = clip_of.strip_suffix("_x") else { return Vec::new() };
                PROPS
                    .iter()
                    .enumerate()
                    .filter_map(|(i, (actor, ..))| {
                        // (Standing and seated Sim clips can share their props' clips.)
                        let general = stem.replace("_standing", "").replace("_seated", "");
                        [format!("{stem}_{actor}"), format!("{general}_{actor}")]
                            .iter()
                            .find_map(|name| data.0.clip_named(name))
                            .map(|n| (i, n.clone()))
                    })
                    .collect()
            })
            .clone();
        let Some(mut held) = held else {
            if !want.is_empty() {
                commands.entity(sim).insert(HeldProps::default());
            }
            continue;
        };
        // The object being used, when the Sim holds its copy (shown again afterwards).
        let target = queue.0.front().and_then(|a| match a.kind {
            crate::interact::ActionKind::Object { target, .. } => Some(target),
            // (A pet rock played with: the rock itself, `petstones`.)
            crate::interact::ActionKind::PetStone { stone, .. } => Some(stone),
            _ => None,
        });
        // (A pet being played with: what's thrown for it goes to it.)
        let partner = queue.0.front().and_then(|a| match a.kind {
            crate::interact::ActionKind::PetSocial { target, .. } => Some(target),
            _ => None,
        });
        let in_hand = target.filter(|t| {
            placed.get(*t).is_ok_and(|(o, _)| want.iter().any(|(i, _)| PROPS[*i].1 == ANY || objects.get(PROPS[*i].1) == Some(&o.objd)))
        });
        if held.1 != in_hand {
            if let Some(old) = held.1
                && let Ok((_, mut v)) = placed.get_mut(old)
            {
                *v = Visibility::Inherited;
                commands.entity(old).try_remove::<InHand>();
            }
            if let Some(new) = in_hand
                && let Ok((_, mut v)) = placed.get_mut(new)
            {
                *v = Visibility::Hidden;
                commands.entity(new).try_insert(InHand);
            }
            held.1 = in_hand;
        }
        // Put away what the action no longer uses (props stay in hand through the action's
        // clips that don't move them, like reading between page turns), or that went with a
        // rebuilt body.
        let mut gone = Vec::new();
        held.0.retain(|(i, e, _)| {
            let keep = ((acting && carry.is_none()) || want.iter().any(|(w, _)| w == i)) && props.contains(*e);
            if !keep {
                commands.entity(*e).try_despawn();
                gone.push(*i);
            }
            keep
        });
        for i in gone {
            held.2.remove(&i);
        }
        for (i, clip_name) in &want {
            let (actor, object, slot, bind, nudge) = PROPS[*i];
            // (PROP_SLOT=<actor>:<slot>, PROP_NUDGE=<actor>:<x>,<y>,<z> (tests): another slot, a
            // nudge in it.)
            let over = |k: &str| std::env::var(k).ok().and_then(|v| v.split_once(':').filter(|(a, _)| a.eq_ignore_ascii_case(actor)).map(|(_, s)| s.to_string()));
            let slot_over = over("PROP_SLOT");
            let slot = slot_over.as_deref().unwrap_or(slot);
            let nudge = over("PROP_NUDGE").map(|s| s.split(',').filter_map(|x| x.trim().parse::<f32>().ok()).collect::<Vec<_>>()).filter(|v| v.len() == 3).map_or(nudge, |v| [v[0], v[1], v[2]]);
            let entity = match held.0.iter().find(|(h, ..)| h == i) {
                Some((_, e, _)) => *e,
                None => {
                    let Some(bone) = skel.rig.bones.iter().position(|b| b.name.eq_ignore_ascii_case(slot)) else { continue };
                    let objd = if object == ANY { in_hand.and_then(|t| placed.get(t).ok()).map(|(o, _)| o.objd) } else { objects.get(object).copied() };
                    let Some(objd) = objd else { continue };
                    let mut ctx = AssetCtx { baked: &data.0, meshes: &mut meshes, images: &mut images, materials: &mut materials };
                    let parts = assets.object(&mut ctx, objd);
                    if parts.is_empty() {
                        continue;
                    }
                    // (The model hangs from its transformBone.)
                    let model = crate::objects::spawn_parts(&mut commands, &parts, Transform::from_translation(-Vec3::from(bind)));
                    let e = commands.spawn((Transform::default(), Visibility::default(), Prop)).add_child(model).id();
                    commands.entity(skel.joints[bone]).add_child(e);
                    held.0.push((*i, e, bone));
                    continue;
                }
            };
            // Placed in the slot as the prop's clip has it.
            // (At the Sim's clip's time, held at its end when it's the shorter: the goggles put
            // on stay on.)
            let sim_len = lib.get(&data, &clip_of).map_or(f32::MAX, |c| c.duration);
            let Some(clip) = lib.get(&data, clip_name) else { continue };
            let t = if carry.is_some() { time_of % clip.duration.max(0.01) } else { time_of.min(sim_len).min(clip.duration) };
            // (Moved to another slot as the clip says: goggles from the hand to the face. Not
            // shown while the clip has it elsewhere than on the Sim: a toy still on the floor.)
            let parent = clip.parents.iter().rev().find(|p| p.time <= t + 1e-3);
            // (Handed over to the pet played with, as the clip has it: the stick in flight, in its
            // frame, then in its mouth's slot.)
            let to_pet = parent.filter(|p| p.parent != SIM_ACTOR).and(partner).filter(|p| pets.contains(*p));
            if let (Some(p), Some(pet)) = (parent, to_pet)
                && let Some(h) = held.0.iter_mut().find(|(h, ..)| h == i)
            {
                let (joint, key) = match pets.get(pet).ok().and_then(|s| s.slot_joint(p.slot)) {
                    Some(j) => (j, ON_PET_SLOT),
                    None => (pet, ON_PET),
                };
                if h.2 != key {
                    h.2 = key;
                    commands.entity(joint).add_child(entity);
                }
            }
            // (Shown and hidden as the clip says, as it last said through clips that don't: the
            // rope in the hand swapped for the one the dog's taken hold of.)
            if let Some(on) = clip.visibility.iter().rev().find(|v| v.0 <= t + 1e-3).map(|v| v.1).or_else(|| clip.visibility.first().map(|v| !v.1)) {
                held.2.insert(*i, on);
            }
            let visible = held.2.get(i).copied().unwrap_or(true);
            if let Ok(mut v) = shown.get_mut(entity) {
                // (The mop's clip carries it about the puddle's root, where the Sim stands.)
                let on_sim = parent.is_none_or(|p| p.parent == SIM_ACTOR) || OBJECT_SPACE.contains(&PROPS[*i].0) || to_pet.is_some();
                // (Put down to talk where they sit, the hands at the talk.)
                v.set_if_neq(if on_sim && !talking && visible { Visibility::Inherited } else { Visibility::Hidden });
            }
            // (A prop with a rig of its own, its bones as its clip moves them: a rope. The one the
            // dog's taken hold of is stretched to the Sim's hand below.)
            for model in kids.get(entity).into_iter().flatten().filter(|_| PROPS[*i].0 != "ropeIK") {
                if let Ok(rig) = rigs.get(*model) {
                    for (bone, tf) in rig.clip_pose(&clip, t, TRANSFORM_BONE) {
                        if let Ok(mut b) = bones.get_mut(bone) {
                            *b = tf;
                        }
                    }
                }
            }
            if let Some(p) = parent.filter(|p| p.parent == SIM_ACTOR)
                && let Some(bone) = skel.rig.bones.iter().position(|b| s3pkg::fnv32(&b.name) == p.slot)
                && let Some(h) = held.0.iter_mut().find(|(h, ..)| h == i)
                && h.2 != bone
            {
                h.2 = bone;
                commands.entity(skel.joints[bone]).add_child(entity);
            }
            let Some(track) = clip.tracks.get(&TRANSFORM_BONE) else { continue };
            if let Ok(mut tf) = props.get_mut(entity) {
                if let Some(p) = crate::anim::sample_track_vec(&track.translation, t) {
                    tf.translation = p + Vec3::from(nudge);
                }
                if let Some(r) = crate::anim::sample_track_quat(&track.rotation, t) {
                    tf.rotation = r;
                }
                // (PROP_TURN=<actor>:<x>,<y>,<z> degrees (tests): turned after the clip's.)
                if let Some(v) = over("PROP_TURN").map(|s| s.split(',').filter_map(|x| x.trim().parse::<f32>().ok()).collect::<Vec<_>>()).filter(|v| v.len() == 3) {
                    tf.rotation *= Quat::from_euler(EulerRot::XYZ, v[0].to_radians(), v[1].to_radians(), v[2].to_radians());
                }
            }
            // (The rope the dog's taken hold of, from its mouth to the Sim's hand, as the game's
            // IK draws it out; at its own length where the hand's no further.)
            let on_pet = held.0.iter().find(|(h, ..)| h == i).is_some_and(|h| h.2 == ON_PET_SLOT || h.2 == ON_PET);
            if PROPS[*i].0 == "ropeIK"
                && on_pet
                && let Some(hand) = skel.rig.bones.iter().position(|b| b.name.eq_ignore_ascii_case(ROPE_HAND)).and_then(|b| globals.get(skel.joints[b]).ok())
                && let Some(up) = parents.get(entity).ok().and_then(|p| globals.get(p.parent()).ok())
                && let Ok(mut tf) = props.get_mut(entity)
            {
                let to = hand.translation() - up.transform_point(tf.translation);
                if to.length() > 0.05 {
                    let (_, up_rot, _) = up.to_scale_rotation_translation();
                    tf.rotation = up_rot.inverse() * Quat::from_rotation_arc(Vec3::Y, to.normalize());
                    tf.scale = Vec3::new(1.0, (to.length() / ROPE_LENGTH).clamp(1.0, ROPE_STRETCH), 1.0);
                }
            }
        }
    }
}

/// The hand the Sim holds the tug-of-war rope in, and the rope's length from the dog's mouth.
const ROPE_HAND: &str = "b__L_Hand_slot";
const ROPE_LENGTH: f32 = 0.5;
/// How far it draws out at most (its end behind the dog's mouth drawn out with it).
const ROPE_STRETCH: f32 = 1.6;

/// Props whose clips move them about the object's root rather than in a Sim's hand: held at
/// the Sim's root, the object's origin, where they stand to use it.
const OBJECT_SPACE: &[&str] = &["mop"];

/// A prop held by the pet played with (its slot, or its own frame), not one of the Sim's bones.
const ON_PET_SLOT: usize = usize::MAX;
const ON_PET: usize = usize::MAX - 1;

/// fnv32("x"): the Sim in an object clip.
const SIM_ACTOR: u32 = 0x050C5D67;

/// fnv32("transformBone"): a prop's root in its clips.
pub(crate) const TRANSFORM_BONE: u32 = 0xCD68F001;

#[cfg(test)]
mod readying {
    use super::*;

    #[test]
    fn a_texture_two_props_share_is_read_once() {
        let part = |tex: u64, state: u64| CpuPart {
            mesh: Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::RENDER_WORLD),
            tex: Some((0, 0, tex)),
            mode: 0,
            unlit: false,
            bounds: (Vec3::ZERO, Vec3::ONE),
            layer: 0,
            states: vec![(1, (0, 0, state))],
        };
        let mut seen = HashSet::new();
        assert_eq!(new_textures(&[part(1, 2), part(1, 3)], &mut seen), vec![(0, 0, 1), (0, 0, 2), (0, 0, 3)]);
        assert_eq!(new_textures(&[part(2, 4)], &mut seen), vec![(0, 0, 4)]);
    }
}
