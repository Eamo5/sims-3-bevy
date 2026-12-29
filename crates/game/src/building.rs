//! The household's house, built from the lot's baked walls, floors and furniture: textured walls
//! with door and window openings, floors styled by room, the foundation, a cutaway view and
//! per-floor visibility. From afar the game's own pre-rendered lot imposter stands in.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use s3bake::*;
use s3formats::world::LotInfo;

use crate::camera::SimsCamera;
use crate::loading::{Catalog, WorldInfo};
use crate::nav::{Floor, Obstacle, StairLink};
use crate::objects::{AssetCtx, ImposterLayer, ObjectAssets, parts_bounds, spawn_parts};
use crate::world::LotImposter;
use crate::{AppState, PlayMode};

pub struct BuildingPlugin;

impl Plugin for BuildingPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<NearbyLots>().init_resource::<WallMode>().add_message::<PoolChanged>().add_systems(
            Update,
            (follow_selected_floor, view_level_keys, camera_to_floor, storey_of_furniture, building_visibility, shell_visibility, visit_floors, bulldozed_lots, stream_nearby_lots, lamps_at_night, cut_openings)
                .chain()
                .run_if(in_state(PlayMode::Live)),
        )
        // (Choosing a lot to move into, the lots the camera comes close to are shown in full,
        // as the game streams them in.)
        .add_systems(Update, stream_nearby_lots.run_if(in_state(PlayMode::ChooseLot).and_then(in_state(AppState::InGame))))
        // (The lots shown went with the game: a game loaded after it, or a household changed to,
        // shows its own.)
        .add_systems(OnExit(crate::AppState::InGame), |mut nearby: ResMut<NearbyLots>| *nearby = NearbyLots::default())
        .add_systems(Update, cut_spiral_holes.run_if(in_state(PlayMode::Live)));
    }
}

/// Furniture put down on the lot without its storey known (the starter furniture, what's
/// restored from a save): on the floor it stands on, so it's hidden with the floors above the
/// one viewed (a basement looked into without the ground floor's furniture over it).
fn storey_of_furniture(mut commands: Commands, building: Option<Res<ActiveBuilding>>, added: Query<(Entity, &Transform), (Added<crate::interact::GameObject>, Without<BuildingPiece>)>) {
    let Some(b) = building else { return };
    for (e, tf) in &added {
        let l = b.local(tf.translation);
        if l.x < 0.0 || l.y < 0.0 || l.x > b.data.width as f32 || l.y > b.data.depth as f32 {
            continue;
        }
        commands.entity(e).insert(BuildingPiece { level: b.level_at_point(tf.translation) });
    }
}

/// How the house's walls are shown, as the game's three wall buttons have it: up, cut away on
/// the camera's side, or down.
#[derive(Resource, Default, Clone, Copy, PartialEq, Eq, Debug)]
pub enum WallMode {
    Up,
    #[default]
    Cutaway,
    Down,
}

impl WallMode {
    pub fn next(self) -> Self {
        match self {
            WallMode::Up => WallMode::Cutaway,
            WallMode::Cutaway => WallMode::Down,
            WallMode::Down => WallMode::Up,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            WallMode::Up => "Walls Up",
            WallMode::Cutaway => "Cutaway",
            WallMode::Down => "Walls Down",
        }
    }

    /// Whether a wall of the viewed floor at `mid` is cut down, for a camera looking along
    /// `view` at a house centred on `center`.
    pub fn cuts(self, mid: Vec3, center: Vec3, view: Vec3) -> bool {
        match self {
            WallMode::Up => false,
            WallMode::Cutaway => (mid - center).dot(view) < 0.3,
            WallMode::Down => true,
        }
    }
}

/// Wall height of one storey, thickness, and the height of cut-away walls.
const WALL_H: f32 = s3bake::building::LEVEL_HEIGHT;
const WALL_T: f32 = 0.14;
const CUT_H: f32 = 0.45;
/// Beyond this camera distance the pre-rendered imposter replaces the detailed house.
/// (Not the engine's limit any more: the household's own house stays itself, walls up and roof
/// on, until it's small on the screen; the game's low pictured stand-in only beyond.)
const IMPOSTER_DISTANCE: f32 = 260.0;

/// The detailed house of the active lot.
#[derive(Resource)]
pub struct ActiveBuilding {
    pub lot: usize,
    pub corner: Vec3,
    pub rot: Quat,
    pub levels: Vec<f32>,
    pub top_level: u8,
    /// Floors above this one are hidden; walls on it are cut away.
    pub view_level: u8,
    pub center: Vec3,
    /// Half the size of the area the house covers (for the upper-floor walk grids).
    pub extent: f32,
    pub stairs: Vec<StairLink>,
    floor_cells: HashMap<(u8, i32, i32), u8>,
    /// Floor tiles' own heights, where not their storey's (a room on a foundation beside
    /// rooms without one).
    floor_heights: HashMap<(u8, i32, i32), f32>,
    /// Room kind (`ROOM_*`) of each floor tile.
    floor_kinds: HashMap<(u8, i32, i32), u8>,
    /// Which room each tile is in (its region; 0: none, outdoors).
    floor_regions: HashMap<(u8, i32, i32), u16>,
    far: Option<bool>,
    /// The house as built (with any repainting), for redrawing parts of it.
    pub data: LotBuildingBaked,
    /// The exterior wall style and the wall caps' material (for building new walls).
    pub exterior: Key,
    pub cap_mat: Handle<StandardMaterial>,
    /// Doors and windows cut into the walls (with their furniture, when it's in play).
    holes: Vec<(Option<Entity>, Hole)>,
    /// Walls the household built: their sides face the rooms they enclose or the outdoors.
    pub built: HashSet<u32>,
    /// No imposter stands in for the house from afar (an empty lot built on, or a house rebuilt).
    pub always_detailed: bool,
    /// The house's own stairs and lifts, and the staircases the household built.
    base_stairs: Vec<StairLink>,
    pub built_stairs: Vec<BuiltStairs>,
    /// The lot came with a house (whose roof the game's imposter shows from afar).
    pub had_house: bool,
    /// The door the household set as the front door (`frontdoor`), if any.
    pub front: Option<Entity>,
    /// What's spawned for each wall, the floors, the household's stairs and roofs (to redraw).
    wall_entities: HashMap<u32, Vec<Entity>>,
    floor_entities: Vec<Entity>,
    stair_entities: Vec<Entity>,
    fence_entities: Vec<Entity>,
    pool_entities: Vec<Entity>,
    foundation_entities: Vec<Entity>,
    roof_entity: Option<Entity>,
    /// The roof pattern on the household's rooms, and their shape.
    pub roof_texture: Key,
    pub roof_style: RoofStyle,
    /// How steep its roofs are, and whether its rooms are roofed at all.
    pub roof_pitch: f32,
    pub roofs_on: bool,
    /// The water the household's poured (the Water tool's ponds): its level at each lot-local
    /// grid point, and a count bumped as it changes (`pondtool` redraws it).
    pub pond: BTreeMap<(u16, u16), f32>,
    pub pond_gen: u32,
    /// The covering the foundation's sides are in (a Foundations panel style's; none: the
    /// house's own).
    pub foundation_cover: Option<Key>,
    /// The curved pieces of the household's pools (the Curved Pool tool's), each shaping the
    /// pool tiles under it.
    pub pool_curves: Vec<PoolCurve>,
    /// The stair style the household's staircases are built in (the house's own, or one of the
    /// town's): its pieces and railings.
    pub stair_style: Option<StairBaked>,
    /// The building of the community lot the household is out at (for its floors).
    pub away: Option<Box<ActiveBuilding>>,
}

impl ActiveBuilding {
    pub fn local(&self, p: Vec3) -> Vec2 {
        let l = self.rot.inverse() * (p - self.corner);
        Vec2::new(l.x, l.z)
    }

    pub fn world(&self, x: f32, z: f32, y: f32) -> Vec3 {
        let p = self.corner + self.rot * Vec3::new(x, 0.0, z);
        Vec3::new(p.x, y, p.z)
    }

    /// Whether a point on the ground floor is inside a room (not a porch or the yard).
    pub fn is_indoors(&self, p: Vec3) -> bool {
        let l = self.local(p);
        self.floor_kinds.get(&(1, l.x.floor() as i32, l.y.floor() as i32)).is_some_and(|k| *k != s3bake::ROOM_PORCH && *k != s3bake::ROOM_OUTSIDE)
    }

    fn dir(&self, x: f32, z: f32) -> Vec3 {
        self.rot * Vec3::new(x, 0.0, z)
    }

    /// The floor (1 = ground) a height is on.
    pub fn level_at(&self, y: f32) -> u8 {
        let mut level = 1;
        for (l, h) in self.levels.iter().enumerate().skip(1) {
            if y > h - 0.3 {
                level = l as u8;
            }
        }
        level
    }

    /// The floor a point is on: a basement's (0) when it's down on one of its tiles, else the
    /// highest floor at or just under it on its tile or one beside it (a painting on a wall
    /// stands on a tile's edge; storeys a hillside or a half-storey makes aren't 3 m apart),
    /// else by its height (1 = ground).
    pub fn level_at_point(&self, p: Vec3) -> u8 {
        let l = self.local(p);
        if self.data.in_basement([l.x, l.y], p.y) {
            return 0;
        }
        let on = |dx: f32, dz: f32| {
            let (x, z) = ((l.x + dx).floor() as i32, (l.y + dz).floor() as i32);
            (1..=self.top_level.max(1))
                .rev()
                .find(|s| self.floor_cells.contains_key(&(*s, x, z)) && p.y >= self.floor_heights.get(&(*s, x, z)).copied().unwrap_or(self.levels[*s as usize]) - 0.3)
        };
        on(0.0, 0.0)
            .or_else(|| [(-0.3, 0.0), (0.3, 0.0), (0.0, -0.3), (0.0, 0.3)].iter().filter_map(|&(dx, dz)| on(dx, dz)).max())
            .unwrap_or_else(|| self.level_at(p.y))
    }

    /// Refreshes the floor lookups after the floors changed.
    fn reindex(&mut self) {
        self.floor_cells = self.data.floors.iter().filter(|f| f.level > 0 || f.y.is_some()).map(|f| ((f.level, f.x as i32, f.z as i32), f.mask)).collect();
        self.floor_heights = self.data.floors.iter().filter_map(|f| Some(((f.level, f.x as i32, f.z as i32), f.y?))).collect();
        self.floor_kinds = self.data.floors.iter().map(|f| ((f.level, f.x as i32, f.z as i32), f.kind)).collect();
        self.floor_regions = self.data.floors.iter().map(|f| ((f.level, f.x as i32, f.z as i32), f.region)).collect();
    }

    /// Doors and windows set in the wall section from `p` to `q` on `level`.
    pub fn openings_on(&self, level: u8, p: Vec2, q: Vec2) -> Vec<Entity> {
        let w = WallBaked { a: p.into(), b: q.into(), level, left: ROOM_OUTSIDE, right: ROOM_OUTSIDE, cover: [NO_COVER; 2], y: None };
        self.holes.iter().filter(|(_, h)| h.cuts(&w)).filter_map(|(e, _)| *e).collect()
    }

    /// Whether a door or window is in the wall behind something hung on it, `tiles` wide (as
    /// `build::snap_to_wall` puts it: at `at`, facing out of the wall).
    pub fn opening_behind(&self, at: Vec3, rot: Quat, tiles: u32) -> bool {
        self.opening_behind_except(at, rot, tiles, None)
    }

    /// Ignore the retained source entity when moving an existing opening.
    pub fn opening_behind_except(&self, at: Vec3, rot: Quat, tiles: u32, source: Option<Entity>) -> bool {
        let fwd = self.local_dir(rot * Vec3::Z);
        let along = fwd.perp();
        // Width is measured in grid sections, including sqrt(2)-long diagonal sections.
        let dir = along / along.abs().max_element().max(1e-6);
        let n = tiles.max(1);
        let start = self.local(at) - fwd * 0.5 - dir * (n as f32 * 0.5);
        (0..n).any(|k| {
            let p = start + dir * k as f32;
            let w = WallBaked { a: p.into(), b: (p + dir).into(), level: self.view_level, left: ROOM_OUTSIDE, right: ROOM_OUTSIDE, cover: [NO_COVER; 2], y: None };
            self.holes.iter().any(|(e, h)| (source.is_none() || *e != source) && h.cuts(&w))
        })
    }

    /// A door's way through: its storey, and the line across the doorway (world, along the
    /// wall from one side of it to the other).
    pub fn door_span(&self, door: Entity) -> Option<(u8, [Vec2; 2])> {
        let (_, h) = self.holes.iter().find(|(e, h)| *e == Some(door) && h.door)?;
        let end = |x: f32| {
            let p = h.wall_point + h.right * x;
            self.world(p.x, p.y, 0.0).xz()
        };
        Some((h.level, [end(h.x0), end(h.x1)]))
    }

    /// The doors on storey `level`: each doorway's middle (lot-local) and the way through it.
    pub fn doorways(&self, level: u8) -> Vec<(Vec2, Vec2)> {
        self.holes.iter().filter(|(_, h)| h.door && h.level == level).map(|(_, h)| (h.wall_point + h.right * ((h.x0 + h.x1) * 0.5), h.fwd)).collect()
    }

    /// (Debugging) the doors and windows that cut no wall: (lot point, facing, door, level).
    pub fn openings_in_no_wall(&self) -> Vec<(Vec2, Vec2, bool, u8)> {
        self.holes.iter().filter(|(_, h)| !self.data.walls.iter().any(|w| h.cuts(w))).map(|(_, h)| (h.wall_point, h.fwd, h.door, h.level)).collect()
    }

    /// (Debugging) the walls on storey `level` within `r` of lot point `p`, each with the
    /// openings through it, and the openings there.
    pub fn openings_report(&self, p: Vec2, level: u8, r: f32) -> Vec<String> {
        let mut out = Vec::new();
        for (i, w) in self.data.walls.iter().enumerate() {
            let mid = (Vec2::from(w.a) + Vec2::from(w.b)) * 0.5;
            if w.storey() != level || mid.distance(p) > r {
                continue;
            }
            let (spans, door) = openings(&self.holes, w);
            out.push(format!("wall {i} {:?}-{:?} y {:?}: openings {spans:?} door {door}", w.a, w.b, w.y));
        }
        for (e, h) in &self.holes {
            if h.wall_point.distance(p) <= r {
                out.push(format!("hole {e:?} at {} level {} fwd {} x {:.2}..{:.2} door {}", h.wall_point, h.level, h.fwd, h.x0, h.x1, h.door));
            }
        }
        out
    }

    /// Lot-local direction of a world rotation's axis.
    fn local_dir(&self, v: Vec3) -> Vec2 {
        let l = self.rot.inverse() * v;
        Vec2::new(l.x, l.z).normalize_or_zero()
    }

    /// Whether there's floor at lot-local `p` on `level`.
    fn floor_cells_has(&self, level: u8, p: Vec2) -> bool {
        let w = self.world(p.x, p.y, 0.0);
        self.floor_y(level, w).is_some()
    }

    /// Floor height at `p` on `level`, if the house has floor there.
    pub fn floor_y(&self, level: u8, p: Vec3) -> Option<f32> {
        let l = self.local(p);
        let (x, z) = (l.x.floor(), l.y.floor());
        let mask = *self.floor_cells.get(&(level, x as i32, z as i32))?;
        let (fx, fz) = (l.x - x - 0.5, l.y - z - 0.5);
        let t = if fz.abs() > fx.abs() {
            if fz < 0.0 { 0 } else { 2 }
        } else if fx > 0.0 {
            1
        } else {
            3
        };
        (mask & (1 << t) != 0).then(|| self.floor_heights.get(&(level, x as i32, z as i32)).copied().unwrap_or(self.levels[level as usize]))
    }

    /// The room (its region) the floor at `p` on `level` is in, indoors.
    pub fn room_id(&self, level: u8, p: Vec3) -> Option<u16> {
        let l = self.local(p);
        self.floor_regions.get(&(level, l.x.floor() as i32, l.y.floor() as i32)).copied().filter(|r| *r > 0)
    }

    /// Whether a place on the ground floor (world) is indoors: in one of the house's rooms (not
    /// a porch).
    pub fn indoors(&self, p: Vec3) -> bool {
        self.room_at(1, p).is_some_and(|k| !matches!(k, ROOM_PORCH | ROOM_OUTSIDE))
    }

    /// How many tiles of floor a room has.
    pub fn room_tiles(&self, level: u8, room: u16) -> usize {
        self.floor_regions.iter().filter(|((l, ..), r)| *l == level && **r == room).count()
    }

    /// Room kind (`ROOM_*`) of the floor at `p` on `level`, if the house has floor there.
    pub fn room_at(&self, level: u8, p: Vec3) -> Option<u8> {
        self.floor_y(level, p)?;
        let l = self.local(p);
        self.floor_kinds.get(&(level, l.x.floor() as i32, l.y.floor() as i32)).copied()
    }

    /// The front door for someone coming from `from` (world): of the ground floor's doors from
    /// a room to the outdoors, the one set as it, else the nearest; where a caller stands
    /// outside it (world), and the door itself.
    pub fn front_door(&self, from: Vec2) -> Option<(Vec2, Option<Entity>)> {
        let from = self.local(Vec3::new(from.x, 0.0, from.y));
        self.outside_doors()
            .min_by(|p, q| self.not_front(p.2).cmp(&self.not_front(q.2)).then(p.0.distance(from).total_cmp(&q.0.distance(from))))
            .map(|(p, _, e)| (self.world(p.x, p.y, 0.0).xz(), e))
    }

    /// The ground floor's doors from a room to the outdoors: where one stands outside each
    /// (local), the way out through it, and the door.
    fn outside_doors(&self) -> impl Iterator<Item = (Vec2, Vec2, Option<Entity>)> + '_ {
        let indoors = |p: Vec2| self.room_at(1, self.world(p.x, p.y, 0.0)).is_some_and(|k| !matches!(k, ROOM_PORCH | ROOM_OUTSIDE));
        self.holes.iter().filter(|(_, h)| h.door && h.level.max(1) == 1).filter_map(move |(e, h)| {
            let (a, b) = (h.wall_point + h.fwd * 0.8, h.wall_point - h.fwd * 0.8);
            match (indoors(a), indoors(b)) {
                (false, true) => Some((a, h.fwd, *e)),
                (true, false) => Some((b, -h.fwd, *e)),
                _ => None,
            }
        })
    }

    fn not_front(&self, door: Option<Entity>) -> bool {
        self.front.is_none() || door != self.front
    }

    /// Whether a door is one of the ground floor's from a room to the outdoors (one that could
    /// be the front door).
    pub fn outside_door(&self, door: Entity) -> bool {
        self.outside_doors().any(|(.., e)| e == Some(door))
    }

    /// Where a caller stands back from the front door to wait, `out` metres outside it (world):
    /// the game's `Lot.MoveAwayFromDoor`, 2 to 4 m out.
    pub fn front_door_out(&self, from: Vec2, out: f32) -> Option<Vec2> {
        let from = self.local(Vec3::new(from.x, 0.0, from.y));
        self.outside_doors()
            .min_by(|p, q| self.not_front(p.2).cmp(&self.not_front(q.2)).then(p.0.distance(from).total_cmp(&q.0.distance(from))))
            // (`out` from the doorway: the standing spot's 0.8 m out.)
            .map(|(p, way, _)| p + way * (out - 0.8))
            .map(|p| self.world(p.x, p.y, 0.0).xz())
    }
}

/// Height a Sim stands at: the house's ground floor when inside it, else the terrain.
pub fn walk_height(world: &WorldInfo, building: Option<&ActiveBuilding>, p: Vec3) -> f32 {
    building
        .and_then(|b| b.floor_y(1, p).or_else(|| b.away.as_ref().and_then(|a| a.floor_y(1, p))))
        .unwrap_or_else(|| world.heightmap.sample(p.x, p.z))
}

/// Part of the detailed house, shown when its level is in view.
#[derive(Component)]
pub struct BuildingPiece {
    pub level: u8,
}

/// A lamp of the active house; its light comes on after dark, or when it's switched on by hand
/// (`lights`).
#[derive(Component)]
pub struct LotLamp;

pub fn lamps_at_night(
    night: Res<crate::clock::Night>,
    mut objects: Query<(&mut crate::lights::Lamp, Option<&crate::lights::Switched>, Option<&crate::lights::Dimmer>)>,
    mut lamps: Query<(&mut PointLight, &mut Visibility, Option<&ChildOf>), With<LotLamp>>,
) {
    for (mut light, mut vis, parent) in &mut lamps {
        let (on, level) = match parent.and_then(|p| objects.get_mut(p.parent()).ok()) {
            Some((mut lamp, switched, dimmer)) => {
                let on = switched.map_or(night.0 > 0.02, |s| s.0);
                if lamp.lit != on {
                    lamp.lit = on;
                }
                (on, dimmer.map_or(1.0, |d| d.0) * if switched.is_some() { 1.0 } else { night.0 })
            }
            None => (night.0 > 0.02, night.0),
        };
        let intensity = 90_000.0 * level;
        if light.intensity != intensity {
            light.intensity = intensity;
        }
        vis.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
    }
}

#[cfg(test)]
mod lamp_tests {
    use super::*;

    #[test]
    fn a_new_lamp_lights_up_without_waiting_for_the_time_of_day_to_change() {
        let mut app = App::new();
        app.insert_resource(crate::clock::Night(1.0)).add_systems(Update, lamps_at_night);
        app.update();
        let e = app.world_mut().spawn((LotLamp, PointLight { intensity: 0.0, ..default() }, Visibility::Hidden)).id();
        app.update();
        assert_eq!(app.world().get::<PointLight>(e).unwrap().intensity, 90_000.0);
        assert_eq!(*app.world().get::<Visibility>(e).unwrap(), Visibility::Inherited);
    }

    #[test]
    fn a_lamp_switched_by_hand_stays_so_whatever_the_hour() {
        let mut app = App::new();
        app.insert_resource(crate::clock::Night(0.0)).add_systems(Update, lamps_at_night);
        let on = app.world_mut().spawn((crate::lights::Lamp::default(), crate::lights::Switched(true), crate::lights::Dimmer(2.0))).id();
        let off = app.world_mut().spawn((crate::lights::Lamp::default(), crate::lights::Switched(false))).id();
        let auto = app.world_mut().spawn(crate::lights::Lamp::default()).id();
        let lights: Vec<Entity> = [on, off, auto].map(|p| app.world_mut().spawn((LotLamp, PointLight::default(), Visibility::Hidden, ChildOf(p))).id()).to_vec();
        app.update();
        assert_eq!(app.world().get::<PointLight>(lights[0]).unwrap().intensity, 180_000.0);
        assert!(app.world().get::<crate::lights::Lamp>(on).unwrap().lit);
        assert_eq!(*app.world().get::<Visibility>(lights[1]).unwrap(), Visibility::Hidden);
        assert_eq!(*app.world().get::<Visibility>(lights[2]).unwrap(), Visibility::Hidden);
        app.insert_resource(crate::clock::Night(1.0));
        app.update();
        assert_eq!(*app.world().get::<Visibility>(lights[1]).unwrap(), Visibility::Hidden);
        assert!(!app.world().get::<crate::lights::Lamp>(off).unwrap().lit);
        assert!(app.world().get::<crate::lights::Lamp>(auto).unwrap().lit);
    }
}

#[cfg(test)]
mod foundation_tests {
    use super::*;

    /// An empty lot with its starter deck (the deck at 0.12 over flat ground at 0).
    fn deck_lot() -> LotBuildingBaked {
        let mut b = LotBuildingBaked { lot: 0, width: 10, depth: 10, levels: vec![0.0, 0.12], walls: Vec::new(), floors: Vec::new(),
            foundation: Vec::new(), foundation_top: Vec::new(), objects: Vec::new(), covers: Vec::new(), ground: Vec::new(), pool: Vec::new(),
            pool_depth: 0.0, fences: Vec::new(), stairs: Vec::new(), basement: None, fountains: Vec::new() };
        for x in 0..3 {
            for z in 0..3 {
                b.floors.push(FloorBaked { level: 1, x, z, mask: 0xF, kind: s3bake::ROOM_PORCH, region: 0, cover: [NO_COVER; 4], y: None });
            }
        }
        b.foundation = vec![([0.0, 0.0], [0.0, 3.0]), ([0.0, 3.0], [3.0, 3.0]), ([3.0, 3.0], [3.0, 0.0]), ([3.0, 0.0], [0.0, 0.0])];
        b
    }

    #[test]
    fn a_foundation_raises_the_ground_floor_and_leaves_the_deck_where_it_is() {
        let mut b = deck_lot();
        assert!(!founded(&b));
        for (x, z) in [(5, 5), (6, 5)] {
            apply_paint(&mut b, &PaintOp::AddFoundation { x, z, ground: 0.0, mask: 0xF });
        }
        assert!(founded(&b));
        // (The game's 0.75 m up; the deck kept at its own height, its sides theirs.)
        assert_eq!(b.levels[1], 0.75);
        assert!(b.floors.iter().filter(|f| f.kind == s3bake::ROOM_PORCH).all(|f| f.y == Some(0.12)));
        assert_eq!(b.foundation_top.len(), b.foundation.len());
        assert!(b.foundation_top[..4].iter().all(|t| *t == 0.12));
        // (Two tiles side by side: six sides round them, none between.)
        assert_eq!(b.foundation.len(), 4 + 6);
        assert!(!b.foundation.iter().any(|(a, c)| (*a == [6.0, 5.0] && *c == [6.0, 6.0]) || (*a == [6.0, 6.0] && *c == [6.0, 5.0])));
        // (Walls on the foundation stand on it; on the deck, on the deck.)
        apply_paint(&mut b, &PaintOp::AddWall { a: [5.0, 5.0], b: [7.0, 5.0], level: 1 });
        apply_paint(&mut b, &PaintOp::AddWall { a: [0.0, 1.0], b: [3.0, 1.0], level: 1 });
        assert_eq!(b.walls[0].y, None);
        assert_eq!(b.walls[1].y, Some(0.12));
        // (A later one, wherever the ground is, is as high as the first.)
        apply_paint(&mut b, &PaintOp::AddFoundation { x: 8, z: 8, ground: 0.4, mask: 0xF });
        assert_eq!(b.levels[1], 0.75);
    }

    #[test]
    fn a_basement_is_dug_a_storey_down_with_walls_round_it() {
        let mut b = deck_lot();
        b.levels = vec![0.0, 0.12, 3.12];
        for (x, z) in [(1, 1), (2, 1)] {
            apply_paint(&mut b, &PaintOp::AddBasement { x, z, mask: 0xF });
        }
        let y = 0.12 - s3bake::building::LEVEL_HEIGHT;
        assert_eq!(b.basement, Some(y));
        assert!(in_basement_tile(&b, 1, 1) && in_basement_tile(&b, 2, 1));
        // (Six walls round two tiles side by side, at the basement's floor; none between.)
        let standing = |b: &LotBuildingBaked| b.walls.iter().filter(|w| w.level == 0 && w.y == Some(y) && w.a != w.b).count();
        assert_eq!(standing(&b), 6);
        assert!(b.walls.iter().all(|w| w.storey() == 0));
        // (Walls built down there stand on its floor.)
        apply_paint(&mut b, &PaintOp::AddWall { a: [1.0, 1.5], b: [1.0, 2.0], level: 0 });
        assert_eq!(b.walls.last().unwrap().y, Some(y));
        // (Filled in: four round the tile left; then none, and no basement.)
        apply_paint(&mut b, &PaintOp::RemoveBasement { x: 2, z: 1, mask: 0xF });
        assert_eq!(standing(&b) - 1, 4);
        apply_paint(&mut b, &PaintOp::RemoveBasement { x: 1, z: 1, mask: 0xF });
        assert_eq!(b.basement, None);
        // (Paving's on the ground over it, not its floor.)
        apply_paint(&mut b, &PaintOp::AddBasement { x: 5, z: 5, mask: 0xF });
        assert!(crate::covering::pave_room(&b, Vec2::new(5.5, 5.5), Key::default(), false, |_| [0.0; 4]).is_empty());
    }

    #[test]
    fn a_diagonal_room_is_floored_to_its_walls_half_tiles_and_all() {
        let mut b = deck_lot();
        // (A diamond two tiles from its middle, at (6, 6).)
        for (p, q) in [([4.0, 6.0], [6.0, 8.0]), ([6.0, 8.0], [8.0, 6.0]), ([8.0, 6.0], [6.0, 4.0]), ([6.0, 4.0], [4.0, 6.0])] {
            apply_paint(&mut b, &PaintOp::AddWall { a: p, b: q, level: 1 });
        }
        let rooms = room_triangles(&b, 1);
        assert_eq!(room_at(&rooms, 10, 10, Vec2::new(6.0, 6.0)), 1);
        assert_eq!(room_at(&rooms, 10, 10, Vec2::new(4.2, 4.2)), 0);
        // (Just inside the diagonal, and just outside it, in the same tile.)
        assert_eq!(room_at(&rooms, 10, 10, Vec2::new(4.2, 5.3)), 0);
        assert_eq!(room_at(&rooms, 10, 10, Vec2::new(4.8, 5.7)), 1);
        for op in room_floors(&b, 1) {
            apply_paint(&mut b, &op);
        }
        let floors: Vec<&FloorBaked> = b.floors.iter().filter(|f| f.level == 1 && f.region > 0).collect();
        // (Its eight tiles' worth: four whole, eight halves.)
        assert_eq!(floors.len(), 12);
        assert_eq!(floors.iter().map(|f| f.mask.count_ones()).sum::<u32>(), 32);
        assert_eq!(floors.iter().filter(|f| f.mask == 0xF).count(), 4);
        // (Its walls' insides face the room.)
        assert!(rooms.iter().flatten().all(|r| *r <= 1));
        // (Its roof's rectangle on the grid turned 45°: two tiles' diagonals each way.)
        let rect = diagonal_rooms(&rooms, 10);
        assert_eq!(rect.len(), 1);
        let (a0, c0, a1, c1) = rect[0].1;
        assert!(((a1 - a0) - 2.0 * 2f32.sqrt()).abs() < 1e-4 && ((c1 - c0) - 2.0 * 2f32.sqrt()).abs() < 1e-4, "{:?}", rect[0].1);
    }
    #[test]
    fn a_curved_pool_piece_rounds_a_corner_off_or_fills_one_in() {
        let convex = PoolCurve { x: 2, z: 2, w: 2, h: 2, corner: 0, concave: false };
        assert_eq!((convex.k(), convex.o()), (Vec2::new(2.0, 2.0), Vec2::new(4.0, 4.0)));
        // (The pool's toward the far corner, the near one rounded off.)
        assert!(convex.inside(Vec2::new(3.0, 3.0)) && convex.inside(Vec2::new(3.9, 3.9)) && !convex.inside(Vec2::new(2.1, 2.1)));
        assert!(convex.side_is_pool(Vec2::new(4.0, 2.0), Vec2::new(4.0, 3.0)) && !convex.side_is_pool(Vec2::new(2.0, 2.0), Vec2::new(3.0, 2.0)));
        // (Its curve from one side through the far corner to the other.)
        let arc = convex.arc();
        assert!(arc[0].distance(Vec2::new(2.0, 4.0)) < 1e-4 && arc[arc.len() - 1].distance(Vec2::new(4.0, 2.0)) < 1e-4);
        assert!(convex.tiles().iter().all(|t| t.2));
        // (Concave: the corner itself kept dry, filled in where the pool was.)
        let concave = PoolCurve { concave: true, ..convex };
        assert!(!concave.inside(Vec2::new(2.1, 2.1)) && concave.inside(Vec2::new(3.9, 3.9)));
        let mut b = deck_lot();
        for x in 2..6 {
            for z in 2..6 {
                apply_paint(&mut b, &PaintOp::AddPool { x, z });
            }
        }
        apply_paint(&mut b, &PaintOp::AddPoolCurve { curve: concave });
        assert!(!b.pool.iter().any(|f| (f.x, f.z) == (2, 2)));
        assert_eq!(b.pool.len(), 15);
        // (A turned one: the corner at the rectangle's most x.)
        let turned = PoolCurve { x: 2, z: 2, w: 3, h: 2, corner: 1, concave: false };
        assert_eq!((turned.k(), turned.o()), (Vec2::new(5.0, 2.0), Vec2::new(2.0, 4.0)));
        assert!(turned.inside(Vec2::new(2.2, 3.8)) && !turned.inside(Vec2::new(4.9, 2.1)));
    }
    #[test]
    fn half_a_tile_of_basement_is_walled_along_the_diagonal() {
        let mut b = deck_lot();
        b.levels = vec![0.0, 0.12, 3.12];
        // (A tile, and beside it the half towards it: its -X and -Z triangles.)
        apply_paint(&mut b, &PaintOp::AddBasement { x: 5, z: 5, mask: 0xF });
        apply_paint(&mut b, &PaintOp::AddBasement { x: 6, z: 5, mask: 0b1001 });
        assert_eq!(basement_mask(&b, 6, 5), 0b1001);
        let standing = |b: &LotBuildingBaked| b.walls.iter().filter(|w| w.level == 0 && w.y.is_some() && w.a != w.b).map(|w| (w.a, w.b)).collect::<Vec<_>>();
        let walls = standing(&b);
        // (The tile's three sides, the half's one along -Z, and the diagonal from corner to
        // corner as one wall; none between the tile and the half.)
        assert_eq!(walls.len(), 3 + 1 + 1, "{walls:?}");
        let diagonal = |p: [f32; 2], q: [f32; 2]| walls.iter().any(|w| (w.0 == p && w.1 == q) || (w.0 == q && w.1 == p));
        assert!(diagonal([6.0, 6.0], [7.0, 5.0]));
        // (The other half dug: the diagonal gone, the tile's sides round both.)
        apply_paint(&mut b, &PaintOp::AddBasement { x: 6, z: 5, mask: 0b0110 });
        assert_eq!(standing(&b).len(), 6);
        // (Half filled in again: the diagonal back.)
        apply_paint(&mut b, &PaintOp::RemoveBasement { x: 6, z: 5, mask: 0b0110 });
        assert_eq!(standing(&b).len(), 5);
        apply_paint(&mut b, &PaintOp::RemoveBasement { x: 6, z: 5, mask: 0xF });
        assert_eq!(standing(&b).len(), 4);
        assert_eq!(basement_mask(&b, 6, 5), 0);
    }
    #[test]
    fn a_foundation_taken_away_leaves_its_neighbour_a_side() {
        let mut b = deck_lot();
        for (x, z) in [(5, 5), (6, 5)] {
            apply_paint(&mut b, &PaintOp::AddFoundation { x, z, ground: 0.0, mask: 0xF });
        }
        apply_paint(&mut b, &PaintOp::RemoveFoundation { x: 6, z: 5, mask: 0xF });
        assert!(!b.floors.iter().any(|f| f.level == 1 && f.x == 6 && f.z == 5));
        // (The one left has its four sides again, looking out.)
        assert_eq!(b.foundation.len(), 4 + 4);
        assert!(b.foundation.iter().any(|(a, c)| *a == [6.0, 6.0] && *c == [6.0, 5.0]));
        assert_eq!(b.foundation_top.len(), b.foundation.len());
    }

    #[test]
    fn half_a_tile_of_foundation_has_its_side_along_the_diagonal() {
        let mut b = deck_lot();
        // (A tile, and beside it the half towards it: the -X and -Z triangles.)
        apply_paint(&mut b, &PaintOp::AddFoundation { x: 5, z: 5, ground: 0.0, mask: 0xF });
        apply_paint(&mut b, &PaintOp::AddFoundation { x: 6, z: 5, ground: 0.0, mask: 0b1001 });
        let half = b.floors.iter().find(|f| f.level == 1 && f.x == 6 && f.z == 5).unwrap();
        assert_eq!((half.mask, half.y), (0b1001, None));
        let sides: Vec<([f32; 2], [f32; 2])> = b.foundation[4..].to_vec();
        let has = |p: [f32; 2], q: [f32; 2]| sides.iter().any(|s| *s == (p, q));
        // (None between the tile and the half; the diagonal from corner to corner in two halves,
        // looking out to +X and +Z.)
        assert!(!sides.iter().any(|(a, c)| (*a == [6.0, 5.0] && *c == [6.0, 6.0]) || (*a == [6.0, 6.0] && *c == [6.0, 5.0])));
        assert!(has([6.0, 6.0], [6.5, 5.5]) && has([6.5, 5.5], [7.0, 5.0]));
        // (Round them: the tile's three sides, the half's one along -Z, and the diagonal's two.)
        assert_eq!(sides.len(), 3 + 1 + 2);
        // (Taken away again: the tile's side looking out over it.)
        apply_paint(&mut b, &PaintOp::RemoveFoundation { x: 6, z: 5, mask: 0xF });
        assert!(!b.floors.iter().any(|f| f.level == 1 && f.x == 6 && f.z == 5));
        assert_eq!(b.foundation.len(), 4 + 4);
        assert_eq!(b.foundation_top.len(), b.foundation.len());
    }
}

/// A door or window: hidden along with the wall it sits in when that wall is cut away.
#[derive(Component)]
pub struct WallObject {
    mid: Vec3,
}

/// Whether an object hangs on a wall, by its model's bounds: the game's paintings, mirrors and
/// wall lamps hang behind their middle (on the wall at the back of their tile), off the floor.
pub fn hangs_on_wall((mn, mx): (Vec3, Vec3)) -> bool {
    mn.y > 0.3 && mx.z < 0.0 && mn.z < -0.3
}

/// One face of a wall segment with its full-height and cut-away meshes.
#[derive(Component)]
pub struct WallFace {
    /// Which wall (index into the building's walls) and side (0 = left, 1 = right; caps 255).
    pub wall: u32,
    pub side: u8,
    full: Handle<Mesh>,
    /// None when nothing of the face remains below the cut height (door openings).
    cut: Option<Handle<Mesh>>,
    mid: Vec3,
    level: u8,
    is_cut: bool,
}

#[derive(Default)]
struct MeshBuf {
    pos: Vec<[f32; 3]>,
    nrm: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    idx: Vec<u32>,
}

impl MeshBuf {
    /// A quad facing `n` (winding fixed up to match).
    fn quad(&mut self, p: [Vec3; 4], uv: [[f32; 2]; 4], n: Vec3) {
        let base = self.pos.len() as u32;
        for k in 0..4 {
            self.pos.push(p[k].into());
            self.nrm.push(n.into());
            self.uv.push(uv[k]);
        }
        let flip = (p[1] - p[0]).cross(p[2] - p[0]).dot(n) < 0.0;
        if flip {
            self.idx.extend_from_slice(&[base, base + 2, base + 1, base, base + 3, base + 2]);
        } else {
            self.idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    }

    fn tri(&mut self, p: [Vec3; 3], uv: [[f32; 2]; 3], n: Vec3) {
        let base = self.pos.len() as u32;
        for k in 0..3 {
            self.pos.push(p[k].into());
            self.nrm.push(n.into());
            self.uv.push(uv[k]);
        }
        if (p[1] - p[0]).cross(p[2] - p[0]).dot(n) < 0.0 {
            self.idx.extend_from_slice(&[base, base + 2, base + 1]);
        } else {
            self.idx.extend_from_slice(&[base, base + 1, base + 2]);
        }
    }

    fn is_empty(&self) -> bool {
        self.idx.is_empty()
    }

    fn mesh(self) -> Mesh {
        let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD);
        m.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.pos);
        m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, self.nrm);
        m.insert_attribute(Mesh::ATTRIBUTE_UV_0, self.uv);
        m.insert_indices(Indices::U32(self.idx));
        m
    }
}

fn floor_style(kind: u8) -> Key {
    match kind {
        ROOM_BATH => STYLE_FLOOR_BATH,
        ROOM_KITCHEN => STYLE_FLOOR_TERRACOTTA,
        ROOM_BED => STYLE_FLOOR_CARPET,
        ROOM_PORCH => STYLE_FLOOR_DECK,
        _ => STYLE_FLOOR_WOOD,
    }
}

fn wall_style(kind: u8, exterior: Key) -> Key {
    match kind {
        ROOM_OUTSIDE | ROOM_PORCH => exterior,
        ROOM_BED | ROOM_BATH => STYLE_WALL_MOULDING,
        _ => STYLE_WALL_DADO,
    }
}

/// Vertical spans of a wall left over around the openings `holes` (each `(y0, y1)`).
fn wall_spans(holes: &[(f32, f32)], top: f32) -> Vec<(f32, f32)> {
    let mut spans = vec![(0.0, top)];
    for &(h0, h1) in holes {
        let mut next = Vec::new();
        for (s0, s1) in spans {
            if h1 <= s0 || h0 >= s1 {
                next.push((s0, s1));
                continue;
            }
            if h0 > s0 + 0.02 {
                next.push((s0, h0));
            }
            if h1 < s1 - 0.02 {
                next.push((h1, s1));
            }
        }
        spans = next;
    }
    spans
}

/// A door or window cut into the wall behind it (lot-local coordinates, heights above the floor).
#[derive(Clone)]
struct Hole {
    level: u8,
    wall_point: Vec2,
    fwd: Vec2,
    right: Vec2,
    x0: f32,
    x1: f32,
    y0: f32,
    y1: f32,
    door: bool,
}

impl Hole {
    /// The opening a door (or window) makes: it stands half a tile in front of its wall, facing
    /// away from it; `mn`/`mx` are its model's bounds.
    fn new(local: Vec2, fwd: Vec2, right: Vec2, (mn, mx): (Vec3, Vec3), door: bool, level: u8) -> Self {
        Hole {
            level,
            wall_point: local - fwd * 0.5,
            fwd,
            right,
            x0: mn.x,
            x1: mx.x,
            y0: if door { 0.0 } else { mn.y.max(0.0) },
            y1: mx.y.min(WALL_H - 0.05),
            door,
        }
    }

    /// Whether the opening goes through (a section of) wall `w`.
    fn cuts(&self, w: &s3bake::types::WallBaked) -> bool {
        let (a, b) = (Vec2::from(w.a), Vec2::from(w.b));
        let len = (b - a).length();
        if len < 1e-3 || self.level != w.storey() {
            return false;
        }
        let along = (b - a) / len;
        // (An opening square to the grid with a diagonal model, set in a diagonal wall (a
        // Bridgeport loft's two-tile door): the wall's sections along its middle, as many as
        // its width covers.)
        if along.x.abs() > 0.1 && along.y.abs() > 0.1 && (self.right.x.abs() < 0.1 || self.right.y.abs() < 0.1) {
            let m = (a + b) * 0.5 - (self.wall_point + self.right * ((self.x0 + self.x1) * 0.5));
            return m.dot(along.perp()).abs() < 0.3 && m.dot(along).abs() < (self.x1 - self.x0) * 0.5 * std::f32::consts::SQRT_2;
        }
        if along.dot(self.right).abs() < 0.9 {
            return false;
        }
        let d = (a + b) * 0.5 - self.wall_point;
        let t = d.dot(self.right);
        d.dot(self.fwd).abs() < 0.3 && t > self.x0 - 0.1 && t < self.x1 + 0.1
    }
}

/// The vertical spans the openings cut out of wall `w`, and whether one is a door.
fn openings(holes: &[(Option<Entity>, Hole)], w: &s3bake::types::WallBaked) -> (Vec<(f32, f32)>, bool) {
    let mut spans = Vec::new();
    let mut door = false;
    for (_, h) in holes {
        if h.cuts(w) {
            spans.push((h.y0, h.y1));
            door |= h.door;
        }
    }
    (spans, door)
}

/// Whether a catalogue script is a door or archway (`Some(true)`) or a window (`Some(false)`).
pub fn is_opening(script: &str) -> Option<bool> {
    let s = script.to_ascii_lowercase();
    if s.contains(".door.") || s.contains("archway") {
        Some(true)
    } else if s.contains(".window.") {
        Some(false)
    } else {
        None
    }
}

/// How high a basement's wall goes: up to the ground floor where that's over it beside the
/// wall, else up to the ground (a basement out under the garden or the paving).
fn basement_wall_top(b: &LotBuildingBaked, w: &s3bake::types::WallBaked) -> f32 {
    let (a, c) = (Vec2::from(w.a), Vec2::from(w.b));
    let mid = (a + c) * 0.5;
    let n = (c - a).normalize_or_zero().perp() * 0.3;
    let ground_floor = b.levels.get(1).copied().unwrap_or(b.levels[0]);
    let covered = [mid + n, mid - n].iter().any(|p| p.x >= 0.0 && p.y >= 0.0 && b.floors.iter().any(|f| f.level == 1 && f.x == p.x as u16 && f.z == p.y as u16));
    if covered { ground_floor } else { b.ground_at(mid.x, mid.y).unwrap_or(b.levels[0]).min(ground_floor) }
}

/// Whether a door is a gate, set into a fence (`…Objects.Door.Fence<Style>_Gate…`).
pub fn is_gate(script: &str) -> bool {
    let s = script.to_ascii_lowercase();
    s.contains(".door.fence") && s.contains("_gate")
}

/// Puts a spawned piece either into the active house (per-floor visibility) or under a
/// neighbouring lot's root entity.
fn place(commands: &mut Commands, e: Entity, root: Option<Entity>, level: u8) {
    match root {
        Some(r) => {
            commands.entity(e).insert((ChildOf(r), PieceLevel(level)));
        }
        None => {
            commands.entity(e).insert((BuildingPiece { level }, DespawnOnExit(AppState::InGame)));
        }
    }
}

/// The storey a piece of a lot drawn beside the house (one visited, or nearby) belongs to.
#[derive(Component)]
pub struct PieceLevel(pub u8);

/// On a visit, the floors above the one the selected Sim is on (and what's on them) are hidden
/// when the camera comes in close, as at home: a rooftop terrace shows under the roof above it.
pub fn visit_floors(
    visited: Option<Res<crate::visit::VisitedLot>>,
    cams: Query<&SimsCamera>,
    selected: Query<(&Floor, &crate::visit::OnLot), With<crate::sim::Selected>>,
    mut pieces: Query<(&PieceLevel, &ChildOf, &mut Visibility)>,
    mut objects: Query<(&crate::visit::LotObject, &Floor, &mut Visibility, Has<crate::props::InHand>), Without<PieceLevel>>,
) {
    let Some(v) = visited else { return };
    let Ok(cam) = cams.single() else { return };
    let here = selected.iter().find(|(_, o)| o.0 == v.lot).map(|(f, _)| f.0);
    let top = match here {
        Some(f) if cam.distance <= ROOF_DISTANCE => f,
        _ => u8::MAX,
    };
    for (l, parent, mut vis) in &mut pieces {
        if parent.parent() == v.root() {
            vis.set_if_neq(if l.0 > top { Visibility::Hidden } else { Visibility::Inherited });
        }
    }
    for (o, f, mut vis, in_hand) in &mut objects {
        if o.0 == v.lot {
            vis.set_if_neq(if f.0 > top || in_hand { Visibility::Hidden } else { Visibility::Inherited });
        }
    }
}

/// The walls of a community lot being visited, full height or cut down (shown as the camera
/// comes in close, as the game's cutaway does).
#[derive(Component)]
pub struct VisitWalls {
    pub cut: bool,
}

/// A floor mesh of the active house (redrawn when the floors are repainted).
#[derive(Component)]
pub struct FloorMesh;

/// A covering's material: its texture on a matte surface.
pub fn surface_material(assets: &mut ObjectAssets, ctx: &mut AssetCtx, key: Key) -> Handle<StandardMaterial> {
    let tex = assets.texture(ctx, key);
    ctx.materials.add(StandardMaterial {
        base_color: if tex.is_some() { Color::WHITE } else { Color::srgb(0.8, 0.78, 0.72) },
        base_color_texture: tex,
        perceptual_roughness: 0.85,
        reflectance: 0.2,
        ..default()
    })
}

/// The house's floors: one mesh per level and covering.
pub fn spawn_floors(commands: &mut Commands, assets: &mut ObjectAssets, ctx: &mut AssetCtx, b: &LotBuildingBaked, active: &ActiveBuilding, neighbor: Option<Entity>) -> Vec<Entity> {
    let level_y = |l: u8| b.levels.get(l as usize).copied().unwrap_or(b.levels[b.levels.len() - 1]);
    let cover_key = |i: u16| (i != s3bake::types::NO_COVER).then(|| b.covers.get(i as usize).copied()).flatten();
    let mut floor_bufs: HashMap<(u8, Key), MeshBuf> = HashMap::new();
    for f in &b.floors {
        // (Ground-level paving sits just above the terrain; a tile may stand at its own height.)
        let y = f.y.unwrap_or(level_y(f.level)) + if f.level == 0 { 0.03 } else { 0.012 };
        let (x, z) = (f.x as f32, f.z as f32);
        let c = Vec2::new(x + 0.5, z + 0.5);
        let corners = [Vec2::new(x, z), Vec2::new(x + 1.0, z), Vec2::new(x + 1.0, z + 1.0), Vec2::new(x, z + 1.0)];
        for t in 0..4 {
            if f.mask & (1 << t) == 0 {
                continue;
            }
            let buf = floor_bufs.entry((f.level, cover_key(f.cover[t]).unwrap_or_else(|| floor_style(f.kind)))).or_default();
            let (p1, p2) = (corners[t], corners[(t + 1) % 4]);
            let pts = [c, p1, p2];
            // (Paving on the ground follows it; a basement's floor is flat.)
            let at = |p: Vec2| match f.level {
                0 if f.y.is_none() => b.ground_at(p.x, p.y).map_or(y, |g| g + 0.03),
                _ => y,
            };
            buf.tri(pts.map(|p| active.world(p.x, p.y, at(p))), pts.map(|p| [p.x, p.y]), Vec3::Y);
        }
    }
    let mut out = Vec::new();
    for ((level, style), buf) in floor_bufs {
        let mat = surface_material(assets, ctx, style);
        let e = commands.spawn((Mesh3d(ctx.meshes.add(buf.mesh())), MeshMaterial3d(mat))).id();
        if neighbor.is_none() {
            commands.entity(e).insert(FloorMesh);
        }
        place(commands, e, neighbor, level);
        out.push(e);
    }
    out
}

/// One repainting of the active house: a wall side, or a floor tile, given a covering texture.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum PaintOp {
    Wall { wall: u32, side: u8, texture: Key },
    Floor { level: u8, x: u16, z: u16, texture: Key },
    /// Selected floor triangles, for covering rooms divided by diagonal walls.
    FloorTriangles { level: u8, x: u16, z: u16, mask: u8, texture: Key },
    /// New outdoor flooring follows the current terrain, including any sculpted heights.
    Pave { x: u16, z: u16, mask: u8, texture: Key, heights: [f32; 4] },
    /// A wall section built (added to the end of the walls).
    AddWall { a: [f32; 2], b: [f32; 2], level: u8 },
    /// A wall knocked down (left in the list with no length, so the others keep their indices).
    RemoveWall { wall: u32 },
    /// A wall cut in two at `at`: it keeps the part from its start; the rest is added to the end.
    SplitWall { wall: u32, at: [f32; 2] },
    /// A floor tile laid; `region` groups a room's tiles for painting (0 = a tile on its own).
    AddFloor {
        level: u8,
        x: u16,
        z: u16,
        region: u16,
        /// Its triangles (half a tile in a diagonal room).
        #[serde(default = "whole_tile")]
        mask: u8,
    },
    RemoveFloor { level: u8, x: u16, z: u16 },
    /// A staircase built (see [`BuiltStairs`]), or the one standing on tile (`x`, `z`) taken away.
    AddStairs { x: u16, z: u16, dir: u8, level: u8 },
    /// The staircase starting at tile (`x`, `z`) made in a catalogue staircase (and railing).
    StairLook { x: u16, z: u16, level: u8, look: StairLook },
    RemoveStairs { x: u16, z: u16, level: u8 },
    /// The roof pattern for the household's rooms.
    Roof { texture: Key },
    /// The shape of the household's roofs.
    RoofStyle { style: RoofStyle },
    /// The foundation's sides in a style's covering (the Foundations panel's).
    FoundationStyle { texture: Key },
    /// Water poured at a lot-local grid point to a level (none: drained).
    PondWater { x: u16, z: u16, level: Option<f32> },
    /// How steep the household's roofs are (rise per run: the game's Roof Pitch slider).
    RoofPitch { pitch: f32 },
    /// Roofs over the household's rooms or not (the game's auto-roofing, and Remove All Roofs).
    AutoRoof { on: bool },
    /// A fence run built along a grid edge (with posts at its ends, for fences that have them).
    AddFence { a: [f32; 2], b: [f32; 2], level: u8, model: Key, post: Option<Key> },
    /// The fence along a grid edge taken down (and posts left standing alone).
    RemoveFence { a: [f32; 2], b: [f32; 2], level: u8 },
    /// A pool tile dug (on the ground floor, out of doors), or filled in again.
    AddPool { x: u16, z: u16 },
    RemovePool { x: u16, z: u16 },
    /// A curved piece of pool laid (the Curved Pool tool's): its tiles dug where it reaches
    /// into them, filled in where it doesn't, and shaped by it (see [`PoolCurve`]).
    AddPoolCurve { curve: PoolCurve },
    /// A tile of foundation laid (the ground floor raised on it, the game's 0.75 m up, over the
    /// highest ground under it, as it was when laid), or taken away again: the whole tile, or
    /// its triangles in `mask` (half a tile, along a diagonal foundation's edge).
    AddFoundation {
        x: u16,
        z: u16,
        ground: f32,
        #[serde(default = "whole_tile")]
        mask: u8,
    },
    RemoveFoundation {
        x: u16,
        z: u16,
        #[serde(default = "whole_tile")]
        mask: u8,
    },
    /// A tile of basement dug (its floor a storey under the ground floor, walls round the dug
    /// area), or filled in again: the whole tile, or its triangles in `mask` (half a tile, along
    /// a diagonal basement's edge).
    AddBasement {
        x: u16,
        z: u16,
        #[serde(default = "whole_tile")]
        mask: u8,
    },
    RemoveBasement {
        x: u16,
        z: u16,
        #[serde(default = "whole_tile")]
        mask: u8,
    },
    /// A fountain tile built (on the ground out of doors: its basin a quarter metre down, its
    /// water and ledge over the ground, as the game's Fountain tool builds them), or taken out.
    AddFountain { x: u16, z: u16 },
    RemoveFountain { x: u16, z: u16 },
}

/// How deep a pool dug in build mode is (a storey down, as the game's).
pub const POOL_DEPTH: f32 = -2.6;

/// The active lot's pool changed: the ground over it opens (or closes) to match.
#[derive(Message, Clone, Copy)]
pub struct PoolChanged;

/// The active house's repaintings since it was built (kept in saves).
#[derive(Resource, Default, Clone)]
pub struct LotPaint(pub Vec<PaintOp>);

/// A whole floor tile's triangles (as a foundation op made before half tiles names them).
fn whole_tile() -> u8 {
    0xF
}

/// A bought spiral staircase whose floor over it has been seen to.
#[derive(Component)]
pub struct HoleCut;

/// The floor tiles over a spiral staircase standing so to cut away, as the game's does: those its
/// steps come up through (its footprint, `spiral_extent` either way), all but the one its top step
/// lands on (lot-local tiles).
pub fn spiral_hole(b: &ActiveBuilding, at: Vec3, rot: Quat) -> Vec<(u16, u16)> {
    const EXTENT: f32 = 0.9;
    let (head, _) = crate::nav::spiral_slot(at, rot, crate::nav::SPIRAL_ON_TOP);
    let landing = b.local(head).floor().as_ivec2();
    let corners: Vec<Vec2> = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].iter().map(|(x, z)| b.local(at + rot * Vec3::new(x * EXTENT, 0.0, z * EXTENT))).collect();
    let lo = corners.iter().fold(Vec2::splat(f32::MAX), |a, c| a.min(*c)).floor().as_ivec2();
    let hi = corners.iter().fold(Vec2::splat(f32::MIN), |a, c| a.max(*c)).ceil().as_ivec2();
    let mut out = Vec::new();
    for z in lo.y.max(0)..hi.y {
        for x in lo.x.max(0)..hi.x {
            if IVec2::new(x, z) != landing {
                out.push((x as u16, z as u16));
            }
        }
    }
    out
}

/// A spiral staircase bought: the floor over it cut away round its steps (`spiral_hole`), the
/// change kept with the lot's (and undone with the purchase's).
#[allow(clippy::type_complexity)]
fn cut_spiral_holes(
    mut commands: Commands,
    new: Query<(Entity, &GlobalTransform, Option<&Floor>), (With<crate::nav::SpiralStair>, With<crate::save::Bought>, Without<HoleCut>)>,
    building: Option<ResMut<ActiveBuilding>>,
    (data, mut assets): (Res<crate::baked::Baked>, ResMut<ObjectAssets>),
    (mut meshes, mut images, mut mats): (ResMut<Assets<Mesh>>, ResMut<Assets<Image>>, ResMut<Assets<StandardMaterial>>),
    mut faces: Query<(&WallFace, &mut MeshMaterial3d<StandardMaterial>)>,
    mut log: Option<ResMut<LotPaint>>,
) {
    let Some(mut b) = building else { return };
    for (e, gt, floor) in &new {
        commands.entity(e).insert(HoleCut);
        let (_, rot, at) = gt.to_scale_rotation_translation();
        let level = floor.map_or(1, |f| f.0) + 1;
        let ops: Vec<PaintOp> = spiral_hole(&b, at, rot)
            .into_iter()
            .filter(|(x, z)| b.data.floors.iter().any(|f| f.level == level && f.x == *x && f.z == *z))
            .map(|(x, z)| PaintOp::RemoveFloor { level, x, z })
            .collect();
        if ops.is_empty() {
            continue;
        }
        info!("spiral staircase: {} floor tiles cut away over it", ops.len());
        let mut ctx = AssetCtx { baked: &data.0, meshes: &mut meshes, images: &mut images, materials: &mut mats };
        repaint(&mut commands, &mut b, &mut assets, &mut ctx, &ops, &mut faces);
        match log.as_mut() {
            Some(l) => l.0.extend(ops),
            None => commands.insert_resource(LotPaint(ops)),
        }
    }
}

/// Logical construction state, independent of the render entities regenerated on undo.
#[derive(Clone)]
pub struct BuildingSnapshot {
    data: LotBuildingBaked,
    built: HashSet<u32>,
    stairs: Vec<BuiltStairs>,
    roof: Key,
    roof_style: RoofStyle,
    roof_pitch: f32,
    roofs_on: bool,
    pond: BTreeMap<(u16, u16), f32>,
    foundation_cover: Option<Key>,
    pool_curves: Vec<PoolCurve>,
    levels: Vec<f32>,
    top_level: u8,
    center: Vec3,
    pub paint: LotPaint,
}

impl BuildingSnapshot {
    pub fn capture(b: &ActiveBuilding, paint: Option<&LotPaint>) -> Self {
        Self {
            data: b.data.clone(), built: b.built.clone(), stairs: b.built_stairs.clone(),
            roof: b.roof_texture, roof_style: b.roof_style, roof_pitch: b.roof_pitch, roofs_on: b.roofs_on, pond: b.pond.clone(), foundation_cover: b.foundation_cover, pool_curves: b.pool_curves.clone(), levels: b.levels.clone(), top_level: b.top_level,
            center: b.center, paint: paint.cloned().unwrap_or_default(),
        }
    }
}

/// Redraw restored construction and refresh navigation, floor visibility and pool terrain cuts.
pub fn restore_history(
    In(snapshot): In<BuildingSnapshot>, mut commands: Commands, mut building: ResMut<ActiveBuilding>,
    data: Res<crate::baked::Baked>, mut assets: ResMut<ObjectAssets>,
    (mut meshes, mut images, mut mats): (ResMut<Assets<Mesh>>, ResMut<Assets<Image>>, ResMut<Assets<StandardMaterial>>),
    mut grid: Option<ResMut<crate::nav::NavGrid>>,
) {
    let b = &mut *building;
    // Include vanished wall indices so their old meshes are removed as well.
    let walls = (0..b.data.walls.len().max(snapshot.data.walls.len()) as u32).collect();
    b.data = snapshot.data;
    b.built = snapshot.built;
    b.built_stairs = snapshot.stairs;
    b.roof_texture = snapshot.roof;
    b.roof_style = snapshot.roof_style;
    b.roof_pitch = snapshot.roof_pitch;
    b.roofs_on = snapshot.roofs_on;
    b.foundation_cover = snapshot.foundation_cover;
    b.pool_curves = snapshot.pool_curves;
    if b.pond != snapshot.pond {
        b.pond = snapshot.pond;
        b.pond_gen = b.pond_gen.wrapping_add(1);
    }
    b.levels = snapshot.levels;
    b.top_level = snapshot.top_level;
    b.view_level = b.view_level.min(b.top_level);
    b.center = snapshot.center;
    b.always_detailed = true;
    b.far = None;
    b.reindex();
    let mut ctx = AssetCtx { baked: &data.0, meshes: &mut meshes, images: &mut images, materials: &mut mats };
    respawn_walls(&mut commands, b, &mut assets, &mut ctx, &walls);
    respawn_stairs(&mut commands, b, &mut assets, &mut ctx);
    respawn_roofs(&mut commands, b, &mut assets, &mut ctx);
    for e in b.floor_entities.drain(..).chain(b.pool_entities.drain(..)).chain(b.fence_entities.drain(..)).chain(b.foundation_entities.drain(..)) {
        commands.entity(e).try_despawn();
    }
    let data = b.data.clone();
    b.foundation_entities = spawn_foundation(&mut commands, &mut assets, &mut ctx, &data, b, None);
    b.floor_entities = spawn_floors(&mut commands, &mut assets, &mut ctx, &data, b, None);
    b.pool_entities = spawn_pool(&mut commands, &mut assets, &mut ctx, &data, b, None);
    b.fence_entities = spawn_fences(&mut commands, &mut assets, &mut ctx, &data, b, None);
    commands.insert_resource(snapshot.paint);
    commands.queue(|world: &mut World| { world.write_message(PoolChanged); });
    if let Some(grid) = grid.as_mut() { grid.dirty = true; }
}

/// Repaints and rebuilds the active house: applies the operations to its data and redraws the
/// walls painted, built or knocked down and, if any floor changed, the floors.
#[allow(clippy::too_many_arguments)]
pub fn repaint(
    commands: &mut Commands,
    b: &mut ActiveBuilding,
    assets: &mut ObjectAssets,
    ctx: &mut AssetCtx,
    ops: &[PaintOp],
    faces: &mut Query<(&WallFace, &mut MeshMaterial3d<StandardMaterial>)>,
) {
    let mut mats: HashMap<Key, Handle<StandardMaterial>> = HashMap::new();
    let mut floors_changed = false;
    let mut walls_changed: BTreeSet<u32> = BTreeSet::new();
    let mut structure = false;
    let mut stairs_changed = false;
    let mut roof_changed = false;
    let mut fences_changed = false;
    let mut pool_changed = false;
    let mut foundation_changed = false;
    for op in ops {
        let walls_before = b.data.walls.len() as u32;
        apply_paint(&mut b.data, op);
        let last = b.data.walls.len().saturating_sub(1) as u32;
        match *op {
            PaintOp::Wall { wall, side, texture } => {
                let m = mats.entry(texture).or_insert_with(|| surface_material(assets, ctx, texture)).clone();
                for (f, mut mat) in faces.iter_mut() {
                    if f.wall == wall && f.side == side {
                        mat.0 = m.clone();
                    }
                }
                walls_changed.extend(b.built.get(&wall));
            }
            PaintOp::Floor { .. } | PaintOp::FloorTriangles { .. } | PaintOp::Pave { .. } | PaintOp::AddFloor { .. } | PaintOp::RemoveFloor { .. } => floors_changed = true,
            PaintOp::AddWall { .. } => {
                b.built.insert(last);
                walls_changed.insert(last);
                structure = true;
            }
            PaintOp::RemoveWall { wall } => {
                b.built.remove(&wall);
                walls_changed.insert(wall);
                structure = true;
            }
            PaintOp::SplitWall { wall, .. } => {
                if b.built.contains(&wall) {
                    b.built.insert(last);
                }
                walls_changed.extend([wall, last]);
                structure = true;
            }
            PaintOp::AddStairs { x, z, dir, level } => {
                b.built_stairs.push(BuiltStairs { x, z, dir, level, look: None });
                stairs_changed = true;
            }
            PaintOp::StairLook { x, z, level, look } => {
                if let Some(s) = b.built_stairs.iter_mut().find(|s| (s.x, s.z, s.level) == (x, z, level)) {
                    s.look = Some(look);
                }
                stairs_changed = true;
            }
            PaintOp::RemoveStairs { x, z, level } => {
                let at = IVec2::new(x as i32, z as i32);
                b.built_stairs.retain(|s| !(s.level == level && s.tiles().contains(&at)));
                stairs_changed = true;
            }
            PaintOp::Roof { texture } => {
                b.roof_texture = texture;
                roof_changed = true;
            }
            PaintOp::RoofStyle { style } => {
                b.roof_style = style;
                roof_changed = true;
            }
            PaintOp::RoofPitch { pitch } => {
                b.roof_pitch = pitch.clamp(ROOF_PITCHES.0, ROOF_PITCHES.1);
                roof_changed = true;
            }
            PaintOp::AutoRoof { on } => {
                b.roofs_on = on;
                roof_changed = true;
            }
            PaintOp::FoundationStyle { texture } => {
                b.foundation_cover = Some(texture);
                foundation_changed = true;
            }
            PaintOp::PondWater { x, z, level } => {
                match level {
                    Some(l) => b.pond.insert((x, z), l),
                    None => b.pond.remove(&(x, z)),
                };
                b.pond_gen = b.pond_gen.wrapping_add(1);
            }
            PaintOp::AddFence { .. } | PaintOp::RemoveFence { .. } => fences_changed = true,
            PaintOp::AddPool { x, z } | PaintOp::RemovePool { x, z } => {
                // (A tile of a curved piece dug or filled in square: the piece gone, its other
                // tiles left as they are.)
                b.pool_curves.retain(|c| !c.covers(x, z));
                pool_changed = true;
            }
            PaintOp::AddPoolCurve { curve } => {
                b.pool_curves.retain(|c| !c.overlaps(&curve));
                b.pool_curves.push(curve);
                pool_changed = true;
            }
            PaintOp::AddFountain { .. } | PaintOp::RemoveFountain { .. } => pool_changed = true,
            PaintOp::AddFoundation { .. } | PaintOp::RemoveFoundation { .. } => {
                foundation_changed = true;
                floors_changed = true;
            }
            PaintOp::AddBasement { .. } | PaintOp::RemoveBasement { .. } => {
                // (Its walls, new and taken down, redrawn; the ground opened over it.)
                b.built.extend(walls_before..b.data.walls.len() as u32);
                walls_changed.extend((0..b.data.walls.len() as u32).filter(|&i| b.data.walls[i as usize].level == 0 && b.data.walls[i as usize].y.is_some()));
                structure = true;
                floors_changed = true;
                pool_changed = true;
            }
        }
    }
    if foundation_changed {
        // (The ground floor may have gone up to it.)
        b.levels = b.data.levels.clone();
        for e in b.foundation_entities.drain(..) {
            commands.entity(e).try_despawn();
        }
        let data = b.data.clone();
        b.foundation_entities = spawn_foundation(commands, assets, ctx, &data, b, None);
    }
    if pool_changed {
        for e in b.pool_entities.drain(..) {
            commands.entity(e).try_despawn();
        }
        let data = b.data.clone();
        b.pool_entities = spawn_pool(commands, assets, ctx, &data, b, None);
        commands.queue(|w: &mut World| {
            w.write_message(PoolChanged);
        });
    }
    if fences_changed {
        for e in b.fence_entities.drain(..) {
            commands.entity(e).try_despawn();
        }
        let data = b.data.clone();
        b.fence_entities = spawn_fences(commands, assets, ctx, &data, b, None);
    }
    if b.data.levels.len() > b.levels.len() {
        b.levels = b.data.levels.clone();
    }
    // Floors with something on them are in view (and walkable).
    let highest = b.data.walls.iter().map(|w| w.level).chain(b.data.floors.iter().map(|f| f.level)).max().unwrap_or(1);
    b.top_level = b.top_level.max(highest.min(b.levels.len().saturating_sub(1) as u8));
    if stairs_changed {
        respawn_stairs(commands, b, assets, ctx);
        b.always_detailed = true;
    }
    if floors_changed {
        b.reindex();
    }
    if structure {
        walls_changed.extend(restyle(b));
        b.always_detailed = true;
        // Cutaway works around the middle of the walls.
        let mids: Vec<Vec2> = b.data.walls.iter().filter(|w| Vec2::from(w.a) != Vec2::from(w.b)).map(|w| (Vec2::from(w.a) + Vec2::from(w.b)) * 0.5).collect();
        if !mids.is_empty() {
            let c = mids.iter().copied().sum::<Vec2>() / mids.len() as f32;
            b.center = b.world(c.x, c.y, b.corner.y);
        }
    }
    respawn_walls(commands, b, assets, ctx, &walls_changed);
    if structure || floors_changed || roof_changed {
        respawn_roofs(commands, b, assets, ctx);
    }
    if floors_changed {
        for e in b.floor_entities.drain(..) {
            commands.entity(e).try_despawn();
        }
        let data = b.data.clone();
        let floors = spawn_floors(commands, assets, ctx, &data, b, None);
        b.floor_entities = floors;
    }
}

/// The foundation's sides, from slightly below the ground up to the floor each holds up.
fn spawn_foundation(commands: &mut Commands, assets: &mut ObjectAssets, ctx: &mut AssetCtx, b: &LotBuildingBaked, active: &ActiveBuilding, neighbor: Option<Entity>) -> Vec<Entity> {
    if b.foundation.is_empty() {
        return Vec::new();
    }
    let level_y = |l: u8| b.levels.get(l as usize).copied().unwrap_or(b.levels[b.levels.len() - 1]);
    let mut buf = MeshBuf::default();
    let (g, top) = (level_y(0) - 0.6, level_y(1));
    for (i, (a, bb)) in b.foundation.iter().enumerate() {
        let (a, bb) = (Vec2::from(*a), Vec2::from(*bb));
        // (Each up to the floor it holds up.)
        let top = b.foundation_top.get(i).copied().unwrap_or(top);
        let len = (bb - a).length();
        if len < 1e-3 {
            continue;
        }
        let n = (bb - a) / len;
        let n3 = active.dir(-n.y, n.x);
        // (Down to the ground where the lot slopes away under the house.)
        let ga = b.ground_at(a.x, a.y).map_or(g, |y| y.min(level_y(0)) - 0.6);
        let gb = b.ground_at(bb.x, bb.y).map_or(g, |y| y.min(level_y(0)) - 0.6);
        let p = [active.world(a.x, a.y, ga), active.world(bb.x, bb.y, gb), active.world(bb.x, bb.y, top), active.world(a.x, a.y, top)];
        let (va, vb) = ((top - ga) / WALL_H, (top - gb) / WALL_H);
        buf.quad(p, [[0.0, va], [len, vb], [len, 0.0], [0.0, 0.0]], n3);
    }
    if buf.is_empty() {
        return Vec::new();
    }
    let mat = {
        let tex = assets.texture(ctx, active.foundation_cover.unwrap_or(STYLE_FOUNDATION));
        ctx.materials.add(StandardMaterial {
            base_color: if tex.is_some() { Color::WHITE } else { Color::srgb(0.8, 0.78, 0.72) },
            base_color_texture: tex,
            perceptual_roughness: 0.85,
            reflectance: 0.2,
            double_sided: true,
            cull_mode: None,
            ..default()
        })
    };
    let e = commands.spawn((Mesh3d(ctx.meshes.add(buf.mesh())), MeshMaterial3d(mat))).id();
    place(commands, e, neighbor, 0);
    vec![e]
}

/// Redraws walls of the active house from its data (with the openings cut into them).
fn respawn_walls(commands: &mut Commands, b: &mut ActiveBuilding, assets: &mut ObjectAssets, ctx: &mut AssetCtx, walls: &BTreeSet<u32>) {
    let mut mats: HashMap<Key, Handle<StandardMaterial>> = HashMap::new();
    let mut material = |assets: &mut ObjectAssets, ctx: &mut AssetCtx, key: Key| mats.entry(key).or_insert_with(|| surface_material(assets, ctx, key)).clone();
    for &i in walls {
        for e in b.wall_entities.remove(&i).unwrap_or_default() {
            commands.entity(e).try_despawn();
        }
        let Some(w) = b.data.walls.get(i as usize).copied() else { continue };
        let (spans, door) = openings(&b.holes, &w);
        let ents = spawn_wall(commands, assets, ctx, b, i as usize, &w, &spans, door, b.exterior, &b.cap_mat, &mut material);
        b.wall_entities.insert(i, ents);
    }
}

/// Every tile of `level` with the room it's in (row by row along z; 0 = outdoors): the room of
/// any of its triangles (a diagonal room's half tiles theirs).
pub fn rooms(b: &LotBuildingBaked, level: u8) -> Vec<u16> {
    room_triangles(b, level).into_iter().map(|t| t.into_iter().find(|r| *r > 0).unwrap_or(0)).collect()
}

/// The room of the triangle of `rooms` (from `room_triangles`) a lot-local point is in (0:
/// outdoors, or off the lot).
pub fn room_at(rooms: &[[u16; 4]], w: usize, d: usize, p: Vec2) -> u16 {
    let (x, z) = (p.x.floor(), p.y.floor());
    if x < 0.0 || z < 0.0 || x as usize >= w || z as usize >= d {
        return 0;
    }
    let (u, v) = (p.x - x, p.y - z);
    // (The triangle whose side of the tile it's nearest: -Z, +X, +Z, -X.)
    let t = [v, 1.0 - u, 1.0 - v, u].iter().enumerate().min_by(|a, b| a.1.total_cmp(b.1)).map_or(0, |m| m.0);
    rooms[z as usize * w + x as usize][t]
}

/// Every tile's triangles of `level` (as a floor's mask has them: -Z, +X, +Z, -X) with the room
/// each is in (0 = outdoors). Rooms are what the walls close off from the lot's edge: those
/// along the grid lines between tiles, and diagonal ones across tiles between their halves.
pub fn room_triangles(b: &LotBuildingBaked, level: u8) -> Vec<[u16; 4]> {
    let (w, d) = (b.width as usize, b.depth as usize);
    // Walled grid edges: along x on line z (`hz`), and along z on line x (`vt`); and each tile's
    // walled half diagonals (bit 0: between -Z and -X, 1: +X and +Z, 2: -Z and +X, 3: +Z and -X).
    let mut hz = vec![false; w * (d + 1)];
    let mut vt = vec![false; (w + 1) * d];
    let mut diag = vec![0u8; w * d];
    for wall in b.walls.iter().filter(|wl| wl.storey() == level) {
        let (a, c) = (Vec2::from(wall.a), Vec2::from(wall.b));
        if a.distance(c) < 0.5 {
            continue;
        }
        let on_line = |v: f32| (v - v.round()).abs() < 0.05;
        if (a.y - c.y).abs() < 0.05 && on_line(a.y) {
            let z = a.y.round() as i32;
            if (0..=d as i32).contains(&z) {
                for x in (a.x.min(c.x).round() as i32).max(0)..(a.x.max(c.x).round() as i32).min(w as i32) {
                    hz[z as usize * w + x as usize] = true;
                }
            }
        } else if (a.x - c.x).abs() < 0.05 && on_line(a.x) {
            let x = a.x.round() as i32;
            if (0..=w as i32).contains(&x) {
                for z in (a.y.min(c.y).round() as i32).max(0)..(a.y.max(c.y).round() as i32).min(d as i32) {
                    vt[z as usize * (w + 1) + x as usize] = true;
                }
            }
        } else if ((a.x - c.x).abs() - (a.y - c.y).abs()).abs() < 0.05 {
            // (A diagonal, half a tile's diagonal at a time.)
            let halves = ((c.x - a.x).abs() * 2.0).round() as i32;
            let step = (c - a) / halves.max(1) as f32;
            for k in 0..halves {
                let mid = a + step * (k as f32 + 0.5);
                let (x, z) = (mid.x.floor(), mid.y.floor());
                if x < 0.0 || z < 0.0 || x as usize >= w || z as usize >= d {
                    continue;
                }
                let (u, v) = (mid.x - x, mid.y - z);
                let bit = match (u < 0.5, v < 0.5) {
                    (true, true) => 0,
                    (false, false) => 1,
                    (false, true) => 2,
                    (true, false) => 3,
                };
                diag[z as usize * w + x as usize] |= 1 << bit;
            }
        }
    }
    // The triangles each triangle meets, and whether a wall's between: across its side of the
    // tile (none: off the lot, the outdoors), and its tile's two beside it.
    let side_walled = |x: usize, z: usize, t: usize| match t {
        0 => hz[z * w + x],
        1 => vt[z * (w + 1) + x + 1],
        2 => hz[(z + 1) * w + x],
        _ => vt[z * (w + 1) + x],
    };
    // (Triangle t's tile neighbours: t+1 and t+3, and the half diagonal between.)
    const BETWEEN: [[u8; 4]; 4] = [[0, 2, 0, 0], [2, 0, 1, 0], [0, 1, 0, 3], [0, 0, 3, 0]];
    let inner_walled = |x: usize, z: usize, t: usize, o: usize| diag[z * w + x] & (1 << BETWEEN[t][o]) != 0;
    let across = |x: usize, z: usize, t: usize| -> Option<(usize, usize, usize)> {
        let (dx, dz) = [(0, -1), (1, 0), (0, 1), (-1, 0)][t];
        let (nx, nz) = (x as i32 + dx, z as i32 + dz);
        (nx >= 0 && nz >= 0 && (nx as usize) < w && (nz as usize) < d).then(|| (nx as usize, nz as usize, (t + 2) % 4))
    };
    const UNSET: u16 = u16::MAX;
    let mut label = vec![[UNSET; 4]; w * d];
    let flood = |label: &mut Vec<[u16; 4]>, seeds: Vec<(usize, usize, usize)>, id: u16| {
        let mut stack = Vec::new();
        for (x, z, t) in seeds {
            if label[z * w + x][t] == UNSET {
                label[z * w + x][t] = id;
                stack.push((x, z, t));
            }
        }
        while let Some((x, z, t)) = stack.pop() {
            let mut next = Vec::with_capacity(3);
            for o in [(t + 1) % 4, (t + 3) % 4] {
                if !inner_walled(x, z, t, o) {
                    next.push((x, z, o));
                }
            }
            if !side_walled(x, z, t)
                && let Some(n) = across(x, z, t)
            {
                next.push(n);
            }
            for (nx, nz, nt) in next {
                if label[nz * w + nx][nt] == UNSET {
                    label[nz * w + nx][nt] = id;
                    stack.push((nx, nz, nt));
                }
            }
        }
    };
    // The outdoors first: in from the lot's edge where no wall stands along it.
    let mut edge = Vec::new();
    for z in 0..d {
        for x in 0..w {
            for t in 0..4 {
                if across(x, z, t).is_none() && !side_walled(x, z, t) {
                    edge.push((x, z, t));
                }
            }
        }
    }
    flood(&mut label, edge, 0);
    let mut next_room = 1u16;
    for i in 0..w * d {
        for t in 0..4 {
            if label[i][t] == UNSET {
                flood(&mut label, vec![(i % w, i / w, t)], next_room);
                next_room += 1;
            }
        }
    }
    label
}
/// Floor for the rooms on `level` that have none yet (as the game lays when walls close a room),
/// and the outdoor floor they close in (a deck's) made theirs.
pub fn room_floors(b: &LotBuildingBaked, level: u8) -> Vec<PaintOp> {
    let rooms = room_triangles(b, level);
    let w = b.width as usize;
    let mut have: HashMap<(u16, u16), u8> = HashMap::new();
    for f in b.floors.iter().filter(|f| f.level == level && f.region > 0) {
        *have.entry((f.x, f.z)).or_default() |= f.mask;
    }
    let base = b.floors.iter().map(|f| f.region).max().unwrap_or(0);
    let mut ops = Vec::new();
    for (i, tri) in rooms.iter().enumerate() {
        let (x, z) = ((i % w) as u16, (i / w) as u16);
        let missing = !have.get(&(x, z)).copied().unwrap_or(0);
        // (Each room in the tile its triangles: half a tile in a diagonal room.)
        let mut done = 0u8;
        for t in 0..4 {
            let room = tri[t];
            if room == 0 || done & (1 << t) != 0 {
                continue;
            }
            let mask = (0..4).filter(|o| tri[*o] == room).fold(0u8, |m, o| m | 1 << o);
            done |= mask;
            if mask & missing != 0 {
                ops.push(PaintOp::AddFloor { level, x, z, region: base + room, mask: mask & missing & 0xF });
            }
        }
    }
    ops
}

/// Faces the sides of the household's own walls into the rooms they close off (or the
/// outdoors); returns the walls whose sides changed.
fn restyle(b: &mut ActiveBuilding) -> Vec<u32> {
    let levels: BTreeSet<u8> = b.built.iter().filter_map(|&i| b.data.walls.get(i as usize)).map(|w| w.storey()).collect();
    let rooms: HashMap<u8, Vec<[u16; 4]>> = levels.into_iter().map(|l| (l, room_triangles(&b.data, l))).collect();
    let (w, d) = (b.data.width as i32, b.data.depth as i32);
    let mut changed = Vec::new();
    let mut built: Vec<u32> = b.built.iter().copied().collect();
    built.sort();
    for i in built {
        let Some(wall) = b.data.walls.get(i as usize).copied() else { continue };
        let (a, c) = (Vec2::from(wall.a), Vec2::from(wall.b));
        let len = a.distance(c);
        if len < 1e-3 {
            continue;
        }
        let level = wall.storey();
        let n = Vec2::new(-(c.y - a.y), c.x - a.x) / len;
        let mid = (a + c) * 0.5;
        let kind_at = |p: Vec2| {
            let (x, z) = (p.x.floor() as i32, p.y.floor() as i32);
            if room_at(&rooms[&level], w as usize, d as usize, p) == 0 {
                return ROOM_OUTSIDE;
            }
            // Indoors: the room's own kind where the house has one.
            match b.floor_kinds.get(&(level, x, z)) {
                Some(&k) if k != ROOM_OUTSIDE && k != ROOM_PORCH => k,
                _ => ROOM_LIVING,
            }
        };
        let (l, r) = (kind_at(mid + n * 0.5), kind_at(mid - n * 0.5));
        if (l, r) != (wall.left, wall.right) {
            let wl = &mut b.data.walls[i as usize];
            wl.left = l;
            wl.right = r;
            changed.push(i);
        }
    }
    changed
}

/// Doors and windows placed in the house cut their openings into the walls behind them (and
/// close them up again when they're moved or sold).
#[allow(clippy::too_many_arguments)]
pub(crate) fn cut_openings(
    mut commands: Commands,
    building: Option<ResMut<ActiveBuilding>>,
    (catalog, data): (Res<Catalog>, Res<crate::baked::Baked>),
    mut assets: ResMut<ObjectAssets>,
    (mut meshes, mut images, mut mats): (ResMut<Assets<Mesh>>, ResMut<Assets<Image>>, ResMut<Assets<StandardMaterial>>),
    added: Query<(Entity, &crate::interact::GameObject, &Transform), (Or<(Added<crate::interact::GameObject>, Changed<Transform>)>, Without<crate::buy::HeldObject>, Without<crate::visit::LotObject>)>,
    mut removed: RemovedComponents<crate::interact::GameObject>,
    mut grid: Option<ResMut<crate::nav::NavGrid>>,
) {
    let gone: Vec<Entity> = removed.read().collect();
    let Some(mut b) = building else { return };
    let mut changed: BTreeSet<u32> = BTreeSet::new();
    let walls_cut = |b: &ActiveBuilding, h: &Hole| -> Vec<u32> { b.data.walls.iter().enumerate().filter(|(_, w)| h.cuts(w)).map(|(i, _)| i as u32).collect() };
    if !gone.is_empty() {
        let closed: Vec<Hole> = b.holes.iter().filter(|(e, _)| e.is_some_and(|e| gone.contains(&e))).map(|(_, h)| h.clone()).collect();
        for h in &closed {
            changed.extend(walls_cut(&b, h));
        }
        b.holes.retain(|(e, _)| !e.is_some_and(|e| gone.contains(&e)));
    }
    let mut ctx = AssetCtx { baked: &data.0, meshes: &mut meshes, images: &mut images, materials: &mut mats };
    for (e, obj, tf) in &added {
        let local = b.local(tf.translation);
        if local.cmplt(Vec2::ZERO).any() || local.cmpgt(Vec2::new(b.data.width as f32, b.data.depth as f32)).any() {
            continue;
        }
        // A retained object has moved: close its previous opening before cutting the new one.
        for (_, h) in b.holes.iter().filter(|(he, _)| *he == Some(e)) {
            changed.extend(walls_cut(&b, h));
        }
        b.holes.retain(|(he, _)| *he != Some(e));
        let Some(bounds) = parts_bounds(&assets.object(&mut ctx, obj.objd)) else { continue };
        // (In a wall: its storey by its height too, a window high in a hall open two storeys
        // standing on no floor of its own.)
        let level = b.level_at_point(tf.translation).max(b.level_at(tf.translation.y));
        let Some(door) = catalog.by_key(&obj.objd).and_then(|c| c.opening) else {
            // Paintings, mirrors and wall lamps hang on the wall behind them: cut away with it.
            if hangs_on_wall(bounds) {
                let mid = tf.translation - tf.rotation * Vec3::Z * 0.5;
                commands.entity(e).insert((WallObject { mid }, BuildingPiece { level }, Floor(level)));
            }
            continue;
        };
        let hole = Hole::new(b.local(tf.translation), b.local_dir(tf.rotation * Vec3::Z), b.local_dir(tf.rotation * Vec3::X), bounds, door, level);
        changed.extend(walls_cut(&b, &hole));
        let mid = b.world(hole.wall_point.x, hole.wall_point.y, tf.translation.y);
        commands.entity(e).remove::<Obstacle>().insert((BuildingPiece { level }, Floor(level)));
        // (The way through it opens, wall or no: a gate cuts none.)
        if let Some(g) = grid.as_mut() {
            g.dirty = true;
        }
        // (Gates stand in fences, never cut away.)
        if !catalog.by_key(&obj.objd).is_some_and(|c| c.gate) {
            commands.entity(e).insert(WallObject { mid });
        }
        b.holes.push((Some(e), hole));
    }
    if changed.is_empty() {
        return;
    }
    respawn_walls(&mut commands, &mut b, &mut assets, &mut ctx, &changed);
    if let Some(g) = grid.as_mut() {
        g.dirty = true;
    }
}

/// Applies a repainting to a building's data.
pub fn apply_paint(b: &mut LotBuildingBaked, op: &PaintOp) {
    let index = |b: &mut LotBuildingBaked, k: Key| -> u16 {
        match b.covers.iter().position(|c| *c == k) {
            Some(i) => i as u16,
            None => {
                b.covers.push(k);
                (b.covers.len() - 1) as u16
            }
        }
    };
    match *op {
        PaintOp::Wall { wall, side, texture } => {
            let i = index(b, texture);
            if let Some(w) = b.walls.get_mut(wall as usize) {
                w.cover[(side as usize).min(1)] = i;
            }
        }
        PaintOp::Floor { level, x, z, texture } => {
            let i = index(b, texture);
            if let Some(f) = b.floors.iter_mut().find(|f| f.level == level && f.x == x && f.z == z) {
                f.cover = [i; 4];
            }
        }
        PaintOp::FloorTriangles { level, x, z, mask, texture } => {
            let i = index(b, texture);
            if let Some(f) = b.floors.iter_mut().find(|f| f.level == level && f.x == x && f.z == z) {
                for t in 0..4 { if f.mask & mask & (1 << t) != 0 { f.cover[t] = i; } }
            }
        }
        PaintOp::Pave { x, z, mask, texture, heights } => {
            if x as u32 >= b.width || z as u32 >= b.depth { return; }
            let i = index(b, texture);
            let tile = match b.floors.iter().position(|f| f.level == 0 && f.y.is_none() && f.x == x && f.z == z) {
                Some(index) => index,
                None => {
                    b.floors.push(FloorBaked { level: 0, x, z, mask: 0, kind: ROOM_OUTSIDE, region: 0, cover: [NO_COVER; 4], y: None });
                    b.floors.len() - 1
                }
            };
            let floor = &mut b.floors[tile];
            floor.mask |= mask;
            for t in 0..4 { if mask & (1 << t) != 0 { floor.cover[t] = i; } }
            let nz = b.depth as usize + 1;
            b.ground.resize((b.width as usize + 1) * nz, b.levels[0]);
            for ((dx, dz), h) in [(0, 0), (1, 0), (1, 1), (0, 1)].into_iter().zip(heights) {
                b.ground[(x as usize + dx) * nz + z as usize + dz] = h;
            }
        }
        PaintOp::AddWall { a, b: end, level } => {
            while b.levels.len() <= level as usize {
                let top = b.levels[b.levels.len() - 1];
                b.levels.push(top + s3bake::building::LEVEL_HEIGHT);
            }
            // (On the ground floor, a wall between tiles at their own height (the deck beside a
            // foundation) stands on them.)
            let y = match level {
                1 => floor_under_wall(b, Vec2::from(a), Vec2::from(end)),
                // (Down in the basement, on its floor.)
                0 => b.basement,
                _ => None,
            };
            b.walls.push(WallBaked { a, b: end, level, left: ROOM_OUTSIDE, right: ROOM_OUTSIDE, cover: [NO_COVER; 2], y });
        }
        PaintOp::RemoveWall { wall } => {
            if let Some(w) = b.walls.get_mut(wall as usize) {
                w.b = w.a;
            }
        }
        PaintOp::SplitWall { wall, at } => {
            if let Some(w) = b.walls.get(wall as usize).copied() {
                let p = Vec2::from(at);
                if p.distance(Vec2::from(w.a)) > 0.05 && p.distance(Vec2::from(w.b)) > 0.05 {
                    b.walls[wall as usize].b = at;
                    b.walls.push(WallBaked { a: at, ..w });
                }
            }
        }
        // (Where the tile's floor is another room's, half a tile across a diagonal wall, the
        // room's own beside it.)
        PaintOp::AddFloor { level, x, z, region, mask } => match b.floors.iter_mut().find(|f| f.level == level && f.x == x && f.z == z && (f.mask & mask != 0 || f.region == region || f.region == 0)) {
            // (An outdoor floor walls now close in, a deck's say: the room's.)
            Some(f) => {
                f.mask |= mask;
                if region > 0 && f.region == 0 {
                    f.region = region;
                    f.kind = ROOM_LIVING;
                }
            }
            None => b.floors.push(FloorBaked {
                level,
                x,
                z,
                mask,
                kind: if region > 0 { ROOM_LIVING } else { ROOM_OUTSIDE },
                region,
                cover: [NO_COVER; 4],
                y: None,
            }),
        },
        PaintOp::RemoveFloor { level, x, z } => b.floors.retain(|f| !(f.level == level && f.x == x && f.z == z)),
        PaintOp::AddStairs { level, .. } => {
            while b.levels.len() <= level as usize + 1 {
                let top = b.levels[b.levels.len() - 1];
                b.levels.push(top + s3bake::building::LEVEL_HEIGHT);
            }
        }
        PaintOp::RemoveStairs { .. } | PaintOp::StairLook { .. } | PaintOp::Roof { .. } | PaintOp::RoofStyle { .. } | PaintOp::RoofPitch { .. } | PaintOp::AutoRoof { .. } | PaintOp::PondWater { .. } | PaintOp::FoundationStyle { .. } => {}
        PaintOp::AddFence { a, b: end, level, model, post } => {
            let same = |f: &s3bake::FenceBaked| f.level == level && ((f.a == a && f.b == end) || (f.a == end && f.b == a));
            if !b.fences.iter().any(same) {
                b.fences.push(s3bake::FenceBaked { a, b: end, level, model });
            }
            if let Some(post) = post {
                for p in [a, end] {
                    if !b.fences.iter().any(|f| f.level == level && f.a == p && f.b == p) {
                        b.fences.push(s3bake::FenceBaked { a: p, b: p, level, model: post });
                    }
                }
            }
        }
        PaintOp::AddPool { x, z } => {
            if !b.pool.iter().any(|f| f.x == x && f.z == z) {
                b.pool.push(FloorBaked { level: 0, x, z, mask: 0xF, kind: ROOM_OUTSIDE, region: 0, cover: [NO_COVER; 4], y: None });
            }
            if b.pool_depth == 0.0 {
                b.pool_depth = POOL_DEPTH;
            }
        }
        PaintOp::RemovePool { x, z } => b.pool.retain(|f| !(f.x == x && f.z == z)),
        PaintOp::AddPoolCurve { curve } => {
            for (x, z, wet) in curve.tiles() {
                let have = b.pool.iter().any(|f| f.x == x && f.z == z);
                if wet && !have && (x as u32) < b.width && (z as u32) < b.depth {
                    b.pool.push(FloorBaked { level: 0, x, z, mask: 0xF, kind: ROOM_OUTSIDE, region: 0, cover: [NO_COVER; 4], y: None });
                } else if !wet && have {
                    b.pool.retain(|f| !(f.x == x && f.z == z));
                }
            }
            if b.pool_depth == 0.0 {
                b.pool_depth = POOL_DEPTH;
            }
        }
        PaintOp::AddFountain { x, z } => {
            let g = b.levels[0];
            let built = |f: &s3bake::types::FountainBaked| (f.floor - (g - BUILT_FOUNTAIN_DEPTH)).abs() < 0.001 && (f.rim - (g + BUILT_FOUNTAIN_RIM)).abs() < 0.001;
            let i = match b.fountains.iter().position(built) {
                Some(i) => i,
                None => {
                    b.fountains.push(s3bake::types::FountainBaked { cells: Vec::new(), floor: g - BUILT_FOUNTAIN_DEPTH, water: g - BUILT_FOUNTAIN_DEPTH + 0.75, rim: g + BUILT_FOUNTAIN_RIM });
                    b.fountains.len() - 1
                }
            };
            if !b.fountains[i].cells.contains(&(x, z)) {
                b.fountains[i].cells.push((x, z));
            }
        }
        PaintOp::RemoveFountain { x, z } => {
            let g = b.levels[0];
            for f in b.fountains.iter_mut().filter(|f| (f.floor - (g - BUILT_FOUNTAIN_DEPTH)).abs() < 0.001 && (f.rim - (g + BUILT_FOUNTAIN_RIM)).abs() < 0.001) {
                f.cells.retain(|c| *c != (x, z));
            }
            b.fountains.retain(|f| !f.cells.is_empty());
        }
        PaintOp::AddFoundation { x, z, ground, mask } => add_foundation(b, x, z, ground, mask),
        PaintOp::RemoveFoundation { x, z, mask } => remove_foundation(b, x, z, mask),
        PaintOp::AddBasement { x, z, mask } => add_basement(b, x, z, mask),
        PaintOp::RemoveBasement { x, z, mask } => remove_basement(b, x, z, mask),
        PaintOp::RemoveFence { a, b: end, level } => {
            let near = |p: [f32; 2], q: [f32; 2]| Vec2::from(p).distance(Vec2::from(q)) < 0.05;
            b.fences.retain(|f| !(f.level == level && f.a != f.b && ((near(f.a, a) && near(f.b, end)) || (near(f.a, end) && near(f.b, a)))));
            // (Posts with no run left at them go too.)
            let runs: Vec<([f32; 2], [f32; 2])> = b.fences.iter().filter(|f| f.level == level && f.a != f.b).map(|f| (f.a, f.b)).collect();
            b.fences.retain(|f| f.level != level || f.a != f.b || !(near(f.a, a) || near(f.a, end)) || runs.iter().any(|r| near(r.0, f.a) || near(r.1, f.a)));
        }
    }
}

/// The height a ground-floor wall from `a` to `b` stands at when the floor either side has its
/// own (and none's at the storey's): none otherwise.
fn floor_under_wall(b: &LotBuildingBaked, a: Vec2, c: Vec2) -> Option<f32> {
    let mid = (a + c) * 0.5;
    let n = (c - a).perp().normalize_or_zero() * 0.5;
    let tiles: Vec<&FloorBaked> = [mid + n, mid - n]
        .iter()
        .filter_map(|p| b.floors.iter().find(|f| f.level == 1 && f.x as f32 == p.x.floor() && f.z as f32 == p.y.floor()))
        .collect();
    if tiles.is_empty() || tiles.iter().any(|f| f.y.is_none()) {
        return None;
    }
    tiles.iter().filter_map(|f| f.y).reduce(f32::max)
}

/// The sides of a floor tile, each from corner to corner turning so its face looks out of the
/// tile (as the foundation's are drawn), with the tile beyond it.
fn tile_sides(x: u16, z: u16) -> [([f32; 2], [f32; 2], (i32, i32)); 4] {
    let (fx, fz) = (x as f32, z as f32);
    let (x, z) = (x as i32, z as i32);
    [
        ([fx, fz], [fx, fz + 1.0], (x - 1, z)),
        ([fx, fz + 1.0], [fx + 1.0, fz + 1.0], (x, z + 1)),
        ([fx + 1.0, fz + 1.0], [fx + 1.0, fz], (x + 1, z)),
        ([fx + 1.0, fz], [fx, fz], (x, z - 1)),
    ]
}

/// Takes away the foundation sides along a tile side (either way round).
fn remove_foundation_side(b: &mut LotBuildingBaked, p: [f32; 2], q: [f32; 2]) {
    let near = |u: [f32; 2], v: [f32; 2]| Vec2::from(u).distance(Vec2::from(v)) < 0.05;
    let mut i = 0;
    while i < b.foundation.len() {
        let (a, c) = b.foundation[i];
        if (near(a, p) && near(c, q)) || (near(a, q) && near(c, p)) {
            b.foundation.remove(i);
            if i < b.foundation_top.len() {
                b.foundation_top.remove(i);
            }
        } else {
            i += 1;
        }
    }
}

/// The height of a ground-floor tile's triangle (`t`: 0 -Z, 1 +X, 2 +Z, 3 -X), if it's floored.
fn ground_triangle_at(b: &LotBuildingBaked, x: i32, z: i32, t: u8) -> Option<f32> {
    b.floors.iter().find(|f| f.level == 1 && f.x as i32 == x && f.z as i32 == z && f.mask & (1 << t) != 0).map(|f| f.y.unwrap_or(b.levels[1]))
}

/// The edges of a tile's triangle (`t`, as a floor's mask has them), each turning so its face
/// looks out of the triangle (as the foundation's sides are drawn), with the triangle beyond it:
/// its side of the tile (the next tile's facing triangle), and the two half diagonals to the
/// tile's middle (the tile's own triangles either side).
fn triangle_sides(x: u16, z: u16, t: u8) -> [([f32; 2], [f32; 2], (i32, i32, u8)); 3] {
    let (p, q, (nx, nz)) = tile_sides(x, z)[3 - t as usize];
    let c = [x as f32 + 0.5, z as f32 + 0.5];
    let (x, z) = (x as i32, z as i32);
    [(p, q, (nx, nz, (t + 2) % 4)), (q, c, (x, z, (t + 3) % 4)), (c, p, (x, z, (t + 1) % 4))]
}

/// Whether the lot's ground floor stands on a foundation: one laid in build mode (a ground-floor
/// tile at the storey's height that isn't the starter deck's), or a house's own.
pub fn founded(b: &LotBuildingBaked) -> bool {
    b.floors.iter().any(|f| f.level == 1 && f.y.is_none() && f.kind != s3bake::ROOM_PORCH && b.walls.is_empty())
        || (b.is_house() && !b.foundation.is_empty() && b.levels.len() > 1 && b.levels[1] - b.levels[0] >= s3bake::building::FOUNDATION_HEIGHT - 0.05)
}

/// Lays a tile of foundation: the ground floor raised on it. The first sets its height, the
/// game's 0.75 m over the highest ground under it, the lot's ground floor going to it (up or
/// down), what's on the floor already (the starter deck) staying where it stands; the
/// foundation's sides go round its edge, where the floor beside isn't as high. Half a tile (a
/// diagonal foundation's edge: `mask`, its triangles) has its side along the diagonal.
fn add_foundation(b: &mut LotBuildingBaked, x: u16, z: u16, ground: f32, mask: u8) {
    let mask = mask & 0xF;
    if x as u32 >= b.width || z as u32 >= b.depth || b.levels.len() < 2 || mask == 0 {
        return;
    }
    if !founded(b) {
        let top = ground + s3bake::building::FOUNDATION_HEIGHT;
        let old = b.levels[1];
        // (What's on the ground floor keeps its height; the storeys above go up with it.)
        for f in b.floors.iter_mut().filter(|f| f.level == 1 && f.y.is_none()) {
            f.y = Some(old);
        }
        for w in b.walls.iter_mut().filter(|w| w.level == 1 && w.y.is_none()) {
            w.y = Some(old);
        }
        let n = b.foundation.len();
        b.foundation_top.resize(n, old);
        for l in b.levels.iter_mut().skip(1) {
            *l += top - old;
        }
    }
    let top = b.levels[1];
    let here = |f: &FloorBaked| f.level == 1 && f.x == x && f.z == z;
    // (A deck tile under it now: foundation, as high as the rest; under half of it, that half,
    // the rest of the deck where it was.)
    let mut covers = [NO_COVER; 4];
    if let Some(i) = b.floors.iter().position(|f| here(f) && f.y.is_some() && f.mask & mask != 0) {
        if b.floors[i].mask & !mask != 0 {
            // (Its planks go up with it.)
            covers = b.floors[i].cover;
            b.floors[i].mask &= !mask;
        } else if !b.floors.iter().any(|f| here(f) && f.y.is_none()) {
            let f = &mut b.floors[i];
            f.y = None;
            if f.kind == s3bake::ROOM_PORCH {
                f.kind = ROOM_OUTSIDE;
            }
        } else {
            b.floors.remove(i);
        }
    }
    let laid = match b.floors.iter_mut().find(|f| here(f) && f.y.is_none()) {
        Some(f) => {
            for t in (0..4).filter(|t| mask & !f.mask & (1 << t) != 0) {
                f.cover[t] = covers[t];
            }
            f.mask |= mask;
            f.mask
        }
        None => {
            b.floors.push(FloorBaked { level: 1, x, z, mask, kind: ROOM_OUTSIDE, region: 0, cover: covers, y: None });
            mask
        }
    };
    for t in (0..4u8).filter(|t| laid & (1 << t) != 0) {
        for (p, q, (nx, nz, nt)) in triangle_sides(x, z, t) {
            remove_foundation_side(b, p, q);
            match ground_triangle_at(b, nx, nz, nt) {
                // (Beside floor as high: one floor, no side between.)
                Some(h) if (h - top).abs() < 0.05 => {}
                // (Beside lower floor or the ground: the side, looking out.)
                _ => {
                    let n = b.foundation.len();
                    b.foundation_top.resize(n, top);
                    b.foundation.push((p, q));
                    b.foundation_top.push(top);
                }
            }
        }
    }
}

/// Takes a tile of foundation away (its triangles in `mask`): its floor, its sides, and the side
/// of the foundation beside it looking out over it now.
fn remove_foundation(b: &mut LotBuildingBaked, x: u16, z: u16, mask: u8) {
    let Some(i) = b.floors.iter().position(|f| f.level == 1 && f.x == x && f.z == z && f.y.is_none()) else { return };
    let gone = b.floors[i].mask & mask;
    b.floors[i].mask &= !mask;
    if b.floors[i].mask == 0 {
        b.floors.remove(i);
    }
    for t in (0..4u8).filter(|t| gone & (1 << t) != 0) {
        for (p, q, (nx, nz, nt)) in triangle_sides(x, z, t) {
            remove_foundation_side(b, p, q);
            if let Some(h) = ground_triangle_at(b, nx, nz, nt) {
                let n = b.foundation.len();
                b.foundation_top.resize(n, b.levels[1]);
                b.foundation.push((q, p));
                b.foundation_top.push(h);
            }
        }
    }
}

/// Whether a tile's dug out for the basement.
pub fn in_basement_tile(b: &LotBuildingBaked, x: i32, z: i32) -> bool {
    b.floors.iter().any(|f| f.level == 0 && f.y.is_some() && f.x as i32 == x && f.z as i32 == z)
}

/// The triangles of a tile dug out for the basement (a floor's mask).
fn basement_mask(b: &LotBuildingBaked, x: i32, z: i32) -> u8 {
    b.floors.iter().filter(|f| f.level == 0 && f.y.is_some() && f.x as i32 == x && f.z as i32 == z).fold(0, |m, f| m | f.mask)
}

/// Whether point `u` lies on the segment from `a` to `c`.
fn on_segment(u: Vec2, a: Vec2, c: Vec2) -> bool {
    (c - a).perp_dot(u - a).abs() < 0.01 && (u - a).dot(c - u) >= -0.01
}

/// Takes down the basement wall along a tile side or half a diagonal: a wall just that long
/// left in the list with no length (as walls knocked down are, so the others keep their
/// places); a longer one along it (a diagonal's other half) cut back to the rest.
fn collapse_basement_wall(b: &mut LotBuildingBaked, p: [f32; 2], q: [f32; 2]) {
    let (p, q) = (Vec2::from(p), Vec2::from(q));
    let mut rest = Vec::new();
    for w in b.walls.iter_mut().filter(|w| w.level == 0 && w.y.is_some() && w.a != w.b) {
        let (a, c) = (Vec2::from(w.a), Vec2::from(w.b));
        if !(on_segment(p, a, c) && on_segment(q, a, c)) {
            continue;
        }
        let (near, far) = if a.distance(p) <= a.distance(q) { (p, q) } else { (q, p) };
        match (a.distance(near) > 0.05, far.distance(c) > 0.05) {
            (true, true) => {
                let mut r = w.clone();
                r.a = far.into();
                rest.push(r);
                w.b = near.into();
            }
            (true, false) => w.b = near.into(),
            (false, true) => w.a = far.into(),
            (false, false) => w.b = w.a,
        }
    }
    b.walls.extend(rest);
}

/// Puts up a basement wall along a tile side or half a diagonal, if there isn't one.
fn basement_wall(b: &mut LotBuildingBaked, p: [f32; 2], q: [f32; 2], y: f32) {
    let (u, v) = (Vec2::from(p), Vec2::from(q));
    if !b.walls.iter().any(|w| w.level == 0 && w.y.is_some() && w.a != w.b && on_segment(u, Vec2::from(w.a), Vec2::from(w.b)) && on_segment(v, Vec2::from(w.a), Vec2::from(w.b))) {
        b.walls.push(WallBaked { a: p, b: q, level: 0, left: ROOM_OUTSIDE, right: ROOM_OUTSIDE, cover: [NO_COVER; 2], y: Some(y) });
    }
}

/// The two halves of a diagonal basement wall meeting in a tile's middle `c`, made one wall from
/// corner to corner (as a diagonal room's are).
fn join_basement_halves(b: &mut LotBuildingBaked, c: [f32; 2]) {
    let c = Vec2::from(c);
    let at: Vec<usize> = (0..b.walls.len())
        .filter(|&i| {
            let w = &b.walls[i];
            w.level == 0 && w.y.is_some() && w.a != w.b && (Vec2::from(w.a).distance(c) < 0.05 || Vec2::from(w.b).distance(c) < 0.05)
        })
        .collect();
    let [i, j] = at[..] else { return };
    let far = |w: &WallBaked| if Vec2::from(w.a).distance(c) < 0.05 { Vec2::from(w.b) } else { Vec2::from(w.a) };
    let (u, v) = (far(&b.walls[i]), far(&b.walls[j]));
    if (u - c).perp_dot(v - c).abs() > 0.01 || (u - c).dot(v - c) > 0.0 {
        return;
    }
    let w = &mut b.walls[i];
    if Vec2::from(w.b).distance(c) < 0.05 {
        w.b = v.into();
    } else {
        w.a = v.into();
    }
    b.walls[j].b = b.walls[j].a;
}

/// Digs a tile of basement (or its triangles in `mask`: half a tile along a diagonal
/// basement's edge): its floor a storey under the ground floor (the basement's, once there's
/// one), walls round the dug area, along the diagonal across a half tile, and none between
/// tiles dug side by side.
fn add_basement(b: &mut LotBuildingBaked, x: u16, z: u16, mask: u8) {
    if x as u32 >= b.width || z as u32 >= b.depth || b.levels.len() < 2 {
        return;
    }
    let dig = mask & 0xF & !basement_mask(b, x as i32, z as i32);
    if dig == 0 {
        return;
    }
    let y = *b.basement.get_or_insert(b.levels[1] - s3bake::building::LEVEL_HEIGHT);
    match b.floors.iter_mut().find(|f| f.level == 0 && f.y.is_some() && f.x == x && f.z == z) {
        Some(f) => f.mask |= dig,
        None => b.floors.push(FloorBaked { level: 0, x, z, mask: dig, kind: ROOM_LIVING, region: 0, cover: [NO_COVER; 4], y: Some(y) }),
    }
    for t in (0..4u8).filter(|t| dig & (1 << t) != 0) {
        for (p, q, (nx, nz, nt)) in triangle_sides(x, z, t) {
            if basement_mask(b, nx, nz) & (1 << nt) != 0 {
                collapse_basement_wall(b, p, q);
            } else {
                basement_wall(b, p, q, y);
            }
        }
    }
    join_basement_halves(b, [x as f32 + 0.5, z as f32 + 0.5]);
}

/// Fills a tile of basement in again (its triangles in `mask`): its floor and walls go, and the
/// dug ground beside it gets a wall where it was. With none left, there's no basement.
fn remove_basement(b: &mut LotBuildingBaked, x: u16, z: u16, mask: u8) {
    let Some(i) = b.floors.iter().position(|f| f.level == 0 && f.y.is_some() && f.x == x && f.z == z) else { return };
    let gone = b.floors[i].mask & mask;
    b.floors[i].mask &= !mask;
    if b.floors[i].mask == 0 {
        b.floors.remove(i);
    }
    let y = b.basement.unwrap_or(b.levels[1] - s3bake::building::LEVEL_HEIGHT);
    for t in (0..4u8).filter(|t| gone & (1 << t) != 0) {
        for (p, q, (nx, nz, nt)) in triangle_sides(x, z, t) {
            collapse_basement_wall(b, p, q);
            if basement_mask(b, nx, nz) & (1 << nt) != 0 {
                basement_wall(b, q, p, y);
            }
        }
    }
    join_basement_halves(b, [x as f32 + 0.5, z as f32 + 0.5]);
    if !b.floors.iter().any(|f| f.level == 0 && f.y.is_some()) {
        b.basement = None;
    }
}

/// A curved piece of pool (the Curved Pool tool's adjustable piece): a rectangle of `w` by `h`
/// tiles from tile (`x`, `z`), its curve a quarter ellipse as wide and deep, about the corner
/// diagonal from `corner` (0: the rectangle's least x and z, then round: 1 most x, 2 most x and
/// z, 3 most z): the pool inside it (convex, a pool's corner rounded off), or (concave) the pool
/// outside one about `corner` itself (an inner corner filled in to the curve). Either way the
/// pool reaches the rectangle's sides through the far corner, not those through `corner`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PoolCurve {
    pub x: u16,
    pub z: u16,
    pub w: u8,
    pub h: u8,
    pub corner: u8,
    pub concave: bool,
}

impl PoolCurve {
    /// The rectangle's corners, in order round from its least x and z.
    fn corners(&self) -> [Vec2; 4] {
        let (x0, z0) = (self.x as f32, self.z as f32);
        let (x1, z1) = (x0 + self.w as f32, z0 + self.h as f32);
        [Vec2::new(x0, z0), Vec2::new(x1, z0), Vec2::new(x1, z1), Vec2::new(x0, z1)]
    }

    /// The corner the pool keeps away from, and the one diagonal from it.
    pub fn k(&self) -> Vec2 {
        self.corners()[self.corner as usize % 4]
    }

    pub fn o(&self) -> Vec2 {
        self.corners()[(self.corner as usize + 2) % 4]
    }

    /// The curve's middle: `o` for a convex piece, `k` for a concave one.
    fn centre(&self) -> Vec2 {
        if self.concave { self.k() } else { self.o() }
    }

    /// Whether a lot-local point is in the pool's part of it.
    pub fn inside(&self, p: Vec2) -> bool {
        let lo = self.corners()[0];
        let hi = self.corners()[2];
        if p.x < lo.x - 1e-4 || p.y < lo.y - 1e-4 || p.x > hi.x + 1e-4 || p.y > hi.y + 1e-4 {
            return false;
        }
        let d = (p - self.centre()) / Vec2::new(self.w as f32, self.h as f32);
        (d.length_squared() <= 1.0) != self.concave
    }

    /// The curve, from where it meets one of the rectangle's sides through `o` to the other (as
    /// many points as it needs to look round).
    pub fn arc(&self) -> Vec<Vec2> {
        let c = self.centre();
        let (kx, kz) = (self.k().x, self.k().y);
        let (ox, oz) = (self.o().x, self.o().y);
        // (From the centre, out along x toward the far side, round to out along z.)
        let (sx, sz) = if self.concave { ((ox - kx).signum(), (oz - kz).signum()) } else { ((kx - ox).signum(), (kz - oz).signum()) };
        let n = (4 * self.w.max(self.h) as usize).max(6);
        (0..=n)
            .map(|i| {
                let t = i as f32 / n as f32 * std::f32::consts::FRAC_PI_2;
                c + Vec2::new(sx * self.w as f32 * t.cos(), sz * self.h as f32 * t.sin())
            })
            .collect()
    }

    /// Its tiles, each with whether the pool reaches into it.
    pub fn tiles(&self) -> Vec<(u16, u16, bool)> {
        let mut out = Vec::new();
        for z in self.z..self.z + self.h as u16 {
            for x in self.x..self.x + self.w as u16 {
                // (Somewhere in the tile, a little way in from its edges.)
                let wet = (0..5).any(|i| (0..5).any(|j| self.inside(Vec2::new(x as f32 + 0.1 + i as f32 * 0.2, z as f32 + 0.1 + j as f32 * 0.2))));
                out.push((x, z, wet));
            }
        }
        out
    }

    /// Whether tile (`x`, `z`) is in its rectangle.
    pub fn covers(&self, x: u16, z: u16) -> bool {
        x >= self.x && z >= self.z && x < self.x + self.w as u16 && z < self.z + self.h as u16
    }

    pub fn overlaps(&self, o: &PoolCurve) -> bool {
        self.x < o.x + o.w as u16 && o.x < self.x + self.w as u16 && self.z < o.z + o.h as u16 && o.z < self.z + self.h as u16
    }

    /// Whether the side of its rectangle between two corners (a tile's side along it) is the
    /// pool's: those through `o` are, those through `k` aren't.
    pub fn side_is_pool(&self, a: Vec2, b: Vec2) -> bool {
        let o = self.o();
        let on = |p: Vec2| (p.x - o.x).abs() < 1e-3 || (p.y - o.y).abs() < 1e-3;
        let along = |p: Vec2, q: Vec2| ((p.x - q.x).abs() < 1e-3 && (p.x - o.x).abs() < 1e-3) || ((p.y - q.y).abs() < 1e-3 && (p.y - o.y).abs() < 1e-3);
        on(a) && on(b) && along(a, b)
    }
}

/// A pool let into the ground: its tiled floor and sides, a stone coping round the edge, and
/// the water (given its material by the water module).
fn spawn_pool(commands: &mut Commands, assets: &mut ObjectAssets, ctx: &mut AssetCtx, b: &LotBuildingBaked, active: &ActiveBuilding, neighbor: Option<Entity>) -> Vec<Entity> {
    let mut out = spawn_fountains(commands, ctx, b, active, neighbor);
    if b.pool.is_empty() {
        return out;
    }
    let level_y = |l: u8| b.levels.get(l as usize).copied().unwrap_or(b.levels[b.levels.len() - 1]);
    let tiles: HashSet<(i32, i32)> = b.pool.iter().map(|f| (f.x as i32, f.z as i32)).collect();
    let cover_key = |i: u16| (i != s3bake::types::NO_COVER).then(|| b.covers.get(i as usize).copied()).flatten();
    let ground_y = |x: f32, z: f32| b.ground_at(x, z).unwrap_or(level_y(0));
    let floor_y = level_y(0) + b.pool_depth;
    let water_y = level_y(0) - 0.22;
    let mut bufs: HashMap<Key, MeshBuf> = HashMap::new();
    let mut coping = MeshBuf::default();
    let mut water = MeshBuf::default();
    let curves = &active.pool_curves;
    let curve_of = |x: i32, z: i32| curves.iter().find(|c| x >= 0 && z >= 0 && c.covers(x as u16, z as u16));
    // (Whether the pool goes on past a tile's side, from (`a`) to (`c`), into the tile there: one
    // of a curved piece's only along its sides through its far corner.)
    let wet = |tx: i32, tz: i32, a: (f32, f32), c: (f32, f32)| tiles.contains(&(tx, tz)) && curve_of(tx, tz).is_none_or(|cv| cv.side_is_pool(Vec2::new(a.0, a.1), Vec2::new(c.0, c.1)));
    for f in &b.pool {
        // (A curved piece's tiles are drawn with it.)
        if curve_of(f.x as i32, f.z as i32).is_some() {
            continue;
        }
        let (x, z) = (f.x as f32, f.z as f32);
        let key = f.cover.iter().find_map(|&c| cover_key(c)).unwrap_or(STYLE_FLOOR_TERRACOTTA);
        let buf = bufs.entry(key).or_default();
        buf.quad(
            [active.world(x, z, floor_y), active.world(x + 1.0, z, floor_y), active.world(x + 1.0, z + 1.0, floor_y), active.world(x, z + 1.0, floor_y)],
            [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            Vec3::Y,
        );
        water.quad(
            [active.world(x, z, water_y), active.world(x + 1.0, z, water_y), active.world(x + 1.0, z + 1.0, water_y), active.world(x, z + 1.0, water_y)],
            [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            Vec3::Y,
        );
        // Sides where the pool ends: tiled down to the floor, the coping along the top.
        for (dx, dz, a, c) in [(-1, 0, (x, z + 1.0), (x, z)), (1, 0, (x + 1.0, z), (x + 1.0, z + 1.0)), (0, -1, (x, z), (x + 1.0, z)), (0, 1, (x + 1.0, z + 1.0), (x, z + 1.0))] {
            if wet(f.x as i32 + dx, f.z as i32 + dz, a, c) {
                continue;
            }
            let inward = active.dir(-dx as f32, -dz as f32);
            let (ya, yc) = (ground_y(a.0, a.1), ground_y(c.0, c.1));
            buf.quad(
                [active.world(a.0, a.1, floor_y), active.world(c.0, c.1, floor_y), active.world(c.0, c.1, yc), active.world(a.0, a.1, ya)],
                [[0.0, 0.0], [1.0, 0.0], [1.0, ya - floor_y], [0.0, yc - floor_y]],
                inward,
            );
            let out = Vec2::new(dx as f32, dz as f32) * 0.3;
            coping.quad(
                [active.world(a.0, a.1, ya + 0.04), active.world(c.0, c.1, yc + 0.04), active.world(c.0 + out.x, c.1 + out.y, yc + 0.04), active.world(a.0 + out.x, a.1 + out.y, ya + 0.04)],
                [[0.0, 0.0], [1.0, 0.0], [1.0, 0.3], [0.0, 0.3]],
                Vec3::Y,
            );
        }
        // The coping round the pool's outer corners.
        for (dx, dz) in [(-1, -1), (1, -1), (1, 1), (-1, 1)] {
            let (tx, tz) = (f.x as i32, f.z as i32);
            if tiles.contains(&(tx + dx, tz)) || tiles.contains(&(tx, tz + dz)) {
                continue;
            }
            let (cx, cz) = (x + (dx + 1) as f32 * 0.5, z + (dz + 1) as f32 * 0.5);
            let y = ground_y(cx, cz) + 0.04;
            let (ox, oz) = (dx as f32 * 0.3, dz as f32 * 0.3);
            let q = [active.world(cx, cz, y), active.world(cx + ox, cz, y), active.world(cx + ox, cz + oz, y), active.world(cx, cz + oz, y)];
            coping.quad(q, [[0.0, 0.0], [0.3, 0.0], [0.3, 0.3], [0.0, 0.3]], Vec3::Y);
        }
    }
    // The curved pieces: floor and water a fan from the far corner over the curve, the curve's
    // side tiled down to the floor with the coping round it, and the sides through the far
    // corner where the pool doesn't go on past them.
    for cv in curves {
        let key = b.pool.iter().filter(|f| cv.covers(f.x, f.z)).find_map(|f| f.cover.iter().find_map(|&c| cover_key(c))).unwrap_or(STYLE_FLOOR_TERRACOTTA);
        let buf = bufs.entry(key).or_default();
        let (arc, o) = (cv.arc(), cv.o());
        for s in arc.windows(2) {
            let (p, q) = (s[0], s[1]);
            let uv = |v: Vec2| [v.x, v.y];
            buf.tri([active.world(o.x, o.y, floor_y), active.world(p.x, p.y, floor_y), active.world(q.x, q.y, floor_y)], [uv(o), uv(p), uv(q)], Vec3::Y);
            water.tri([active.world(o.x, o.y, water_y), active.world(p.x, p.y, water_y), active.world(q.x, q.y, water_y)], [uv(o), uv(p), uv(q)], Vec3::Y);
            // (Into the pool: toward the far corner's side of the curve.)
            let mid = (p + q) * 0.5;
            let along = (q - p).normalize_or_zero();
            let mut inward = along.perp();
            if inward.dot(o - mid) < 0.0 {
                inward = -inward;
            }
            let (yp, yq) = (ground_y(p.x, p.y), ground_y(q.x, q.y));
            let len = p.distance(q);
            buf.quad(
                [active.world(p.x, p.y, floor_y), active.world(q.x, q.y, floor_y), active.world(q.x, q.y, yq), active.world(p.x, p.y, yp)],
                [[0.0, 0.0], [len, 0.0], [len, yq - floor_y], [0.0, yp - floor_y]],
                active.dir(inward.x, inward.y),
            );
            let out = -inward * 0.3;
            coping.quad(
                [active.world(p.x, p.y, yp + 0.04), active.world(q.x, q.y, yq + 0.04), active.world(q.x + out.x, q.y + out.y, yq + 0.04), active.world(p.x + out.x, p.y + out.y, yp + 0.04)],
                [[0.0, 0.0], [len, 0.0], [len, 0.3], [0.0, 0.3]],
                Vec3::Y,
            );
        }
        // (Its sides through the far corner, a tile at a time.)
        let middle = (cv.k() + o) * 0.5;
        for end in [arc[0], arc[arc.len() - 1]] {
            let steps = o.distance(end).round().max(1.0) as i32;
            let dir = (end - o) / steps as f32;
            for s in 0..steps {
                let (p, q) = (o + dir * s as f32, o + dir * (s + 1) as f32);
                let m = (p + q) * 0.5;
                let mut out = dir.normalize_or_zero().perp();
                if out.dot(m - middle) < 0.0 {
                    out = -out;
                }
                let beyond = (m + out * 0.5).floor();
                if wet(beyond.x as i32, beyond.y as i32, (p.x, p.y), (q.x, q.y)) {
                    continue;
                }
                let (yp, yq) = (ground_y(p.x, p.y), ground_y(q.x, q.y));
                buf.quad(
                    [active.world(p.x, p.y, floor_y), active.world(q.x, q.y, floor_y), active.world(q.x, q.y, yq), active.world(p.x, p.y, yp)],
                    [[0.0, 0.0], [1.0, 0.0], [1.0, yq - floor_y], [0.0, yp - floor_y]],
                    active.dir(-out.x, -out.y),
                );
                let o3 = out * 0.3;
                coping.quad(
                    [active.world(p.x, p.y, yp + 0.04), active.world(q.x, q.y, yq + 0.04), active.world(q.x + o3.x, q.y + o3.y, yq + 0.04), active.world(p.x + o3.x, p.y + o3.y, yp + 0.04)],
                    [[0.0, 0.0], [1.0, 0.0], [1.0, 0.3], [0.0, 0.3]],
                    Vec3::Y,
                );
            }
        }
    }
    for (key, buf) in bufs {
        let mat = surface_material(assets, ctx, key);
        let e = commands.spawn((Mesh3d(ctx.meshes.add(buf.mesh())), MeshMaterial3d(mat))).id();
        place(commands, e, neighbor, 1);
        out.push(e);
    }
    let stone = ctx.materials.add(StandardMaterial { base_color: Color::srgb(0.82, 0.8, 0.74), perceptual_roughness: 0.8, ..default() });
    let e = commands.spawn((Mesh3d(ctx.meshes.add(coping.mesh())), MeshMaterial3d(stone))).id();
    place(commands, e, neighbor, 1);
    out.push(e);
    let e = commands.spawn((Mesh3d(ctx.meshes.add(water.mesh())), Transform::default(), Visibility::default(), crate::water::PoolWater)).id();
    place(commands, e, neighbor, 1);
    out.push(e);
    out
}

/// A fountain built with the Fountain tool: its basin's floor a quarter metre into the ground
/// and its ledge three quarters over it (the game's: the water 0.75 m over the floor).
pub const BUILT_FOUNTAIN_DEPTH: f32 = 0.25;
pub const BUILT_FOUNTAIN_RIM: f32 = 0.75;
/// How thick a fountain's ledge is, where nothing about it stands as high.
const LEDGE: f32 = 0.2;

/// The lot's fountains: each basin's floor, its sides up to the rim, and its water; and a
/// ledge round it where nothing about it stands as high (one built with the Fountain tool).
fn spawn_fountains(commands: &mut Commands, ctx: &mut AssetCtx, b: &LotBuildingBaked, active: &ActiveBuilding, neighbor: Option<Entity>) -> Vec<Entity> {
    let mut out = Vec::new();
    if b.fountains.is_empty() {
        return out;
    }
    let (mut stone, mut water) = (MeshBuf::default(), MeshBuf::default());
    for f in &b.fountains {
        let tiles: HashSet<(i32, i32)> = f.cells.iter().map(|&(x, z)| (x as i32, z as i32)).collect();
        for &(cx, cz) in &f.cells {
            let (x, z) = (cx as f32, cz as f32);
            stone.quad(
                [active.world(x, z, f.floor), active.world(x + 1.0, z, f.floor), active.world(x + 1.0, z + 1.0, f.floor), active.world(x, z + 1.0, f.floor)],
                [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
                Vec3::Y,
            );
            water.quad(
                [active.world(x, z, f.water), active.world(x + 1.0, z, f.water), active.world(x + 1.0, z + 1.0, f.water), active.world(x, z + 1.0, f.water)],
                [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
                Vec3::Y,
            );
            // (Its sides, where the basin ends: from its floor up to the rim.)
            for (dx, dz, a, c) in [(-1, 0, (x, z + 1.0), (x, z)), (1, 0, (x + 1.0, z), (x + 1.0, z + 1.0)), (0, -1, (x, z), (x + 1.0, z)), (0, 1, (x + 1.0, z + 1.0), (x, z + 1.0))] {
                if tiles.contains(&(cx as i32 + dx, cz as i32 + dz)) {
                    continue;
                }
                let h = f.rim - f.floor;
                stone.quad(
                    [active.world(a.0, a.1, f.floor), active.world(c.0, c.1, f.floor), active.world(c.0, c.1, f.rim), active.world(a.0, a.1, f.rim)],
                    [[0.0, 0.0], [1.0, 0.0], [1.0, h], [0.0, h]],
                    active.dir(-dx as f32, -dz as f32),
                );
                // (A ledge, where the tile beside it has nothing up as high: its top, and its
                // outer face down to the ground.)
                let (nx, nz) = (cx as i32 + dx, cz as i32 + dz);
                let level_y = |l: u8| b.levels.get(l as usize).copied().unwrap_or(b.levels[0]);
                let walled = b.floors.iter().any(|fl| fl.x as i32 == nx && fl.z as i32 == nz && (fl.y.unwrap_or(level_y(fl.level)) - f.rim).abs() < 0.15);
                if !walled {
                    let out = Vec2::new(dx as f32, dz as f32) * LEDGE;
                    let (ao, co) = ((a.0 + out.x, a.1 + out.y), (c.0 + out.x, c.1 + out.y));
                    stone.quad(
                        [active.world(a.0, a.1, f.rim), active.world(c.0, c.1, f.rim), active.world(co.0, co.1, f.rim), active.world(ao.0, ao.1, f.rim)],
                        [[0.0, 0.0], [1.0, 0.0], [1.0, LEDGE], [0.0, LEDGE]],
                        Vec3::Y,
                    );
                    let ground = |p: (f32, f32)| b.ground_at(p.0, p.1).unwrap_or(b.levels[0]);
                    let (ga, gc) = (ground(ao), ground(co));
                    stone.quad(
                        [active.world(co.0, co.1, gc), active.world(ao.0, ao.1, ga), active.world(ao.0, ao.1, f.rim), active.world(co.0, co.1, f.rim)],
                        [[0.0, 0.0], [1.0, 0.0], [1.0, f.rim - ga], [0.0, f.rim - gc]],
                        active.dir(dx as f32, dz as f32),
                    );
                }
            }
        }
    }
    let mat = ctx.materials.add(StandardMaterial { base_color: Color::srgb(0.78, 0.76, 0.72), perceptual_roughness: 0.85, ..default() });
    let e = commands.spawn((Mesh3d(ctx.meshes.add(stone.mesh())), MeshMaterial3d(mat))).id();
    place(commands, e, neighbor, 1);
    out.push(e);
    let e = commands.spawn((Mesh3d(ctx.meshes.add(water.mesh())), Transform::default(), Visibility::default(), crate::water::PoolWater)).id();
    place(commands, e, neighbor, 1);
    out.push(e);
    out
}

/// A half wall's height (where its style's pieces begin) and thickness (inside their trim).
const HALF_WALL_HEIGHT: f32 = 1.0;
const HALF_WALL_THICK: f32 = 0.15;

/// Fences and railings: each run (and post) is its fence's piece, turned along the run. A half
/// wall's pieces are only what tops it, a metre up (its cap, its glass, its lattice): the wall
/// beneath, which the game's engine draws, is a metre of plain wall along the run.
fn spawn_fences(commands: &mut Commands, assets: &mut ObjectAssets, ctx: &mut AssetCtx, b: &LotBuildingBaked, active: &ActiveBuilding, neighbor: Option<Entity>) -> Vec<Entity> {
    let level_y = |l: u8| b.levels.get(l as usize).copied().unwrap_or(b.levels[b.levels.len() - 1]);
    let mut out = Vec::new();
    let mut half_wall: Option<Handle<StandardMaterial>> = None;
    for f in &b.fences {
        let parts = assets.model(ctx, f.model);
        if parts.is_empty() {
            continue;
        }
        let (a, c) = (Vec2::from(f.a), Vec2::from(f.b));
        let y = if f.level == 0 { b.ground_at(a.x, a.y).unwrap_or(level_y(0)) } else { level_y(f.level) };
        let d = c - a;
        let turn = if d.length_squared() > 1e-6 { Quat::from_rotation_y((-d.y).atan2(d.x)) } else { Quat::IDENTITY };
        let tf = Transform::from_translation(active.world(a.x, a.y, y)).with_rotation(active.rot * turn);
        let e = crate::objects::spawn_parts(commands, &parts, tf);
        place(commands, e, neighbor, f.level.max(1));
        // (A run is a barrier along its length, on its own floor.)
        if d.length_squared() > 1e-6 {
            let len = d.length();
            commands.entity(e).insert((crate::nav::Obstacle { half: Vec2::new(len * 0.5, 0.06), center_offset: Vec2::new(len * 0.5, 0.0) }, crate::nav::Barrier, crate::nav::Floor(f.level.max(1))));
            if parts.iter().all(|p| p.bounds.0.y >= HALF_WALL_HEIGHT - 0.05) {
                let mat = half_wall
                    .get_or_insert_with(|| ctx.materials.add(StandardMaterial { base_color: Color::srgb(0.86, 0.84, 0.8), perceptual_roughness: 0.85, reflectance: 0.2, ..default() }))
                    .clone();
                let body = commands
                    .spawn((
                        Mesh3d(ctx.meshes.add(Cuboid::new(len, HALF_WALL_HEIGHT, HALF_WALL_THICK))),
                        MeshMaterial3d(mat),
                        Transform::from_xyz(len * 0.5, HALF_WALL_HEIGHT * 0.5, 0.0),
                    ))
                    .id();
                commands.entity(e).add_child(body);
            }
        }
        out.push(e);
    }
    out
}

/// The building data of a lot with no house yet: nothing on it, its ground floor at `ground`.
/// The wooden deck a family moving onto an empty lot starts out on: the catalogue's Rustic
/// Wooden Planks in their weathered brown (its second swatch, as Build mode lays it).
pub const DECK_COVER: Key = (s3bake::types::T_COVER, 4 | 1 << 8, 0xEAEE_86E8_4CBD_73D4);

/// The starter deck's tiles on a lot (lot-local: first x, z and one past the last), under the
/// starter furniture's open-plan home in the middle of the lot.
pub fn deck_tiles(lot: &LotInfo) -> (u32, u32, u32, u32) {
    let (w, d) = (18.min(lot.width), 14.min(lot.depth));
    let (x0, z0) = ((lot.width - w) / 2, (lot.depth - d) / 2);
    (x0, z0, x0 + w, z0 + d)
}

/// How high the starter deck stands (a little over the highest ground under it, so the ground
/// never comes through), and the lowest ground under it (its foundation goes down to that).
pub fn deck_heights(lot: &LotInfo, hm: &s3formats::world::Heightmap) -> (f32, f32) {
    let (x0, z0, x1, z1) = deck_tiles(lot);
    let rot = Quat::from_rotation_y(lot.rotation);
    let corner = Vec3::from(lot.corner);
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for x in x0..=x1 {
        for z in z0..=z1 {
            let p = corner + rot * Vec3::new(x as f32, 0.0, z as f32);
            let h = hm.sample(p.x, p.z);
            lo = lo.min(h);
            hi = hi.max(h);
        }
    }
    (hi + 0.12, lo)
}

/// An empty lot with the starter deck laid: its wooden floor tiles (outdoors: painted a tile at a
/// time, as the game's decks are), on a foundation down to the ground.
pub fn deck_building(lot_index: usize, lot: &LotInfo, hm: &s3formats::world::Heightmap) -> LotBuildingBaked {
    let (top, low) = deck_heights(lot, hm);
    let mut b = empty_building(lot_index, lot, top);
    b.levels = vec![low, top];
    b.covers = vec![DECK_COVER];
    let (x0, z0, x1, z1) = deck_tiles(lot);
    for x in x0..x1 {
        for z in z0..z1 {
            b.floors.push(s3bake::types::FloorBaked { level: 1, x: x as u16, z: z as u16, mask: 0xF, kind: s3bake::ROOM_PORCH, region: 0, cover: [0; 4], y: None });
        }
    }
    // (Its sides, facing out.)
    let c = |x: u32, z: u32| [x as f32, z as f32];
    b.foundation = vec![(c(x0, z0), c(x0, z1)), (c(x0, z1), c(x1, z1)), (c(x1, z1), c(x1, z0)), (c(x1, z0), c(x0, z0))];
    b
}

/// A position saved before the starter deck was raised (on the ground under it, or on
/// something standing there), lifted onto the deck: by how far the deck stands over the ground
/// there. Elsewhere, or on a house, as it was.
pub fn onto_deck(b: &ActiveBuilding, hm: &s3formats::world::Heightmap, p: Vec3) -> Vec3 {
    if b.data.is_house() {
        return p;
    }
    match b.floor_y(1, p) {
        Some(top) => p + Vec3::Y * (top - hm.sample(p.x, p.z)).max(0.0),
        None => p,
    }
}

pub fn empty_building(lot_index: usize, lot: &LotInfo, ground: f32) -> LotBuildingBaked {
    LotBuildingBaked {
        lot: lot_index as u32,
        width: lot.width,
        depth: lot.depth,
        levels: vec![ground, ground],
        walls: Vec::new(),
        floors: Vec::new(),
        foundation: Vec::new(),
        foundation_top: Vec::new(),
        objects: Vec::new(),
        covers: Vec::new(),
        ground: Vec::new(),
        pool: Vec::new(),
        pool_depth: 0.0,
        fences: Vec::new(),
        stairs: Vec::new(),
        basement: None,
        fountains: Vec::new(),
    }
}

/// A wall segment of the active house: a face per side (full and cut-away versions), its top
/// caps, and (without a door) the obstacle that keeps Sims from walking through it.
#[allow(clippy::too_many_arguments)]
fn spawn_wall(
    commands: &mut Commands,
    assets: &mut ObjectAssets,
    ctx: &mut AssetCtx,
    active: &ActiveBuilding,
    wall_index: usize,
    w: &s3bake::types::WallBaked,
    seg_holes: &[(f32, f32)],
    has_door: bool,
    exterior: Key,
    cap_mat: &Handle<StandardMaterial>,
    material: &mut dyn FnMut(&mut ObjectAssets, &mut AssetCtx, Key) -> Handle<StandardMaterial>,
) -> Vec<Entity> {
    let b = &active.data;
    let level_y = |l: u8| b.levels.get(l as usize).copied().unwrap_or(b.levels[b.levels.len() - 1]);
    let cover_key = |i: u16| (i != s3bake::types::NO_COVER).then(|| b.covers.get(i as usize).copied()).flatten();
    let level = w.storey();
    let y0 = w.y.unwrap_or(level_y(level));
    let full_h = if level == 0 { (basement_wall_top(b, w) - y0).max(1.0) } else { WALL_H };
    let (a, bb) = (Vec2::from(w.a), Vec2::from(w.b));
    let seg = bb - a;
    let len = seg.length();
    if len < 1e-3 {
        return Vec::new();
    }
    let along = seg / len;
    let n_local = Vec2::new(-along.y, along.x);
    let mid_local = (a + bb) * 0.5;
    let ext = along * (WALL_T * 0.5);
    let (pa, pb) = (a - ext, bb + ext);
    let to3 = |p: Vec2, y: f32| active.world(p.x, p.y, y0 + y);
    let n3 = active.dir(n_local.x, n_local.y);
    let half = n3 * (WALL_T * 0.5);
    let ulen = len + WALL_T;
    let mid = to3(mid_local, 0.0);
    let parent = commands
        .spawn((Transform::IDENTITY, Visibility::default(), BuildingPiece { level }, DespawnOnExit(AppState::InGame)))
        .id();
    for (side_index, (side, kind, cover)) in [(1.0f32, w.left, w.cover[0]), (-1.0, w.right, w.cover[1])].into_iter().enumerate() {
        let mut meshes = [MeshBuf::default(), MeshBuf::default()];
        for (mi, top) in [(0usize, full_h), (1, CUT_H)] {
            for (s0, s1) in wall_spans(&seg_holes, top) {
                let off = half * side;
                let p = [to3(pa, s0) + off, to3(pb, s0) + off, to3(pb, s1) + off, to3(pa, s1) + off];
                let (v0, v1) = (1.0 - s0 / WALL_H, 1.0 - s1 / WALL_H);
                let (u0, u1) = if side > 0.0 { (0.0, ulen) } else { (ulen, 0.0) };
                meshes[mi].quad(p, [[u0, v0], [u1, v0], [u1, v1], [u0, v1]], n3 * side);
            }
        }
        let [full, cut] = meshes;
        if full.is_empty() {
            continue;
        }
        let mat = material(assets, ctx, cover_key(cover).unwrap_or_else(|| wall_style(kind, exterior)));
        let full = ctx.meshes.add(full.mesh());
        let cut = (!cut.is_empty()).then(|| ctx.meshes.add(cut.mesh()));
        let face = commands
            .spawn((
                Mesh3d(full.clone()),
                MeshMaterial3d(mat),
                WallFace { wall: wall_index as u32, side: side_index as u8, full, cut, mid, level, is_cut: false },
            ))
            .id();
        commands.entity(parent).add_child(face);
    }
    // Wall tops: caps over every span, for both heights.
    let mut caps = [MeshBuf::default(), MeshBuf::default()];
    for (mi, top) in [(0usize, full_h), (1, CUT_H)] {
        for (_, s1) in wall_spans(&seg_holes, top) {
            let p = [to3(pa, s1) + half, to3(pb, s1) + half, to3(pb, s1) - half, to3(pa, s1) - half];
            caps[mi].quad(p, [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]], Vec3::Y);
        }
    }
    let [full, cut] = caps;
    if !full.is_empty() {
        let full = ctx.meshes.add(full.mesh());
        let cut = (!cut.is_empty()).then(|| ctx.meshes.add(cut.mesh()));
        let cap = commands
            .spawn((
                Mesh3d(full.clone()),
                MeshMaterial3d(cap_mat.clone()),
                WallFace { wall: wall_index as u32, side: 255, full, cut, mid, level, is_cut: false },
            ))
            .id();
        commands.entity(parent).add_child(cap);
    }
    // Walls block walking on their floor, except where a door is.
    let mut out = vec![parent];
    if !has_door {
        let dir = active.dir(along.x, along.y);
        out.push(
            commands
                .spawn((
                    Transform::from_translation(mid).with_rotation(Quat::from_rotation_y((-dir.z).atan2(dir.x))),
                    Obstacle { half: Vec2::new(len * 0.5 + 0.02, 0.08), center_offset: Vec2::ZERO },
                    crate::nav::Barrier,
                    Floor(level),
                    DespawnOnExit(AppState::InGame),
                ))
                .id(),
        );
    }
    out
}

/// The steps of a straight staircase from `bottom` running `run` along `d` (lot-local), from
/// floor height `y0` up to `y1`.
fn stair_mesh(active: &ActiveBuilding, bottom: Vec2, d: Vec2, run: f32, y0: f32, y1: f32) -> Mesh {
    let side = Vec2::new(-d.y, d.x) * 0.5;
    let steps = ((y1 - y0) / 0.25).round().max(1.0) as usize;
    let mut buf = MeshBuf::default();
    let w = |q: Vec2, y: f32| active.world(q.x, q.y, y);
    for i in 0..steps {
        let (t0, t1) = (i as f32 / steps as f32, (i + 1) as f32 / steps as f32);
        let a = bottom + d * (run * t0);
        let c = bottom + d * (run * t1);
        let h = y0 + (y1 - y0) * t1;
        // Tread.
        buf.quad([w(a - side, h), w(a + side, h), w(c + side, h), w(c - side, h)], [[0.0, t0 * run], [1.0, t0 * run], [1.0, t1 * run], [0.0, t1 * run]], Vec3::Y);
        // Riser.
        let back = active.dir(-d.x, -d.y);
        let hb = y0 + (y1 - y0) * t0;
        buf.quad([w(a - side, hb), w(a + side, hb), w(a + side, h), w(a - side, h)], [[0.0, 0.0], [1.0, 0.0], [1.0, 0.25], [0.0, 0.25]], back);
        // Sides down to the floor.
        for sgn in [-1.0f32, 1.0] {
            let n = active.dir(side.x * sgn * 2.0, side.y * sgn * 2.0);
            let e = side * sgn;
            buf.quad([w(a + e, y0), w(c + e, y0), w(c + e, h), w(a + e, h)], [[t0 * run, 1.0], [t1 * run, 1.0], [t1 * run, 0.0], [t0 * run, 0.0]], n);
        }
    }
    buf.mesh()
}

/// A staircase the household built: four tiles from tile (`x`, `z`) on `level` up along `dir`
/// (0 = +x, 1 = +z, 2 = -x, 3 = -z) to the floor above.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct BuiltStairs {
    pub x: u16,
    pub z: u16,
    pub dir: u8,
    pub level: u8,
    /// The catalogue staircase it's made in (none: the house's own style).
    pub look: Option<StairLook>,
}

/// A catalogue staircase's pieces (CSTR: a tile's flight, the first step, the side panel), and
/// its railing's (CRAL: the sloped rail, the first one, the post), or none.
#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub struct StairLook {
    pub style: Key,
    pub flight: Option<Key>,
    pub start: Option<Key>,
    pub side: Option<Key>,
    pub rail: Option<(Key, [Option<Key>; 3])>,
}

impl StairLook {
    /// As a staircase of the town's (its pieces, and its railing up both sides).
    fn baked(&self) -> StairBaked {
        let rails = self.rail.map(|(style, p)| vec![StairRail { at: [0.0, 0.0], style, rail: p[0], start: p[1], post: p[2] }]).unwrap_or_default();
        StairBaked { style: self.style, min: [0, 0], max: [0, 0], dir: 0, bottom: 0, top: 0, flight: self.flight, start: self.start, side: self.side, rails }
    }
}

/// How far a built staircase runs (tiles).
pub const STAIR_RUN: i32 = 4;

impl BuiltStairs {
    pub fn step(dir: u8) -> IVec2 {
        [IVec2::X, IVec2::Y, IVec2::NEG_X, IVec2::NEG_Y][(dir & 3) as usize]
    }

    /// The tiles it stands on, bottom first.
    pub fn tiles(&self) -> Vec<IVec2> {
        let s = Self::step(self.dir);
        (0..STAIR_RUN).map(|k| IVec2::new(self.x as i32, self.z as i32) + s * k).collect()
    }

    /// The tile it arrives at upstairs.
    pub fn landing(&self) -> IVec2 {
        IVec2::new(self.x as i32, self.z as i32) + Self::step(self.dir) * STAIR_RUN
    }

    /// Where its steps start (lot-local) and which way they climb.
    fn bottom(&self) -> (Vec2, Vec2) {
        let d = Self::step(self.dir).as_vec2();
        (Vec2::new(self.x as f32 + 0.5, self.z as f32 + 0.5) - d * 0.5, d)
    }
}

/// The roof the household's rooms get until another is chosen ("Asphalt Shingle Roof", as the
/// plain field of tiles baked from its atlas).
pub const ROOF_DEFAULT: Key = (T_COVER, 6, 0x70C833585F305186);
/// How far roofs reach past the walls, and how steep they are (rise per run).
const ROOF_OVERHANG: f32 = 0.35;
pub const ROOF_PITCH: f32 = 0.6;
/// How shallow and how steep the Roof Pitch slider makes them (about 15 to 60 degrees).
pub const ROOF_PITCHES: (f32, f32) = (0.27, 1.73);

/// The shapes of roof the household's rooms can have (the game's roof tools': hip, gable, shed
/// and mansard).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, serde::Serialize, serde::Deserialize)]
pub enum RoofStyle {
    #[default]
    Hip,
    Gable,
    Shed,
    Mansard,
}

impl RoofStyle {
    pub const ALL: [RoofStyle; 4] = [RoofStyle::Hip, RoofStyle::Gable, RoofStyle::Shed, RoofStyle::Mansard];

    pub fn label(self) -> &'static str {
        match self {
            RoofStyle::Hip => "Hip Roof",
            RoofStyle::Gable => "Gable Roof",
            RoofStyle::Shed => "Shed Roof",
            RoofStyle::Mansard => "Mansard Roof",
        }
    }
}

/// A mansard's steep lower slopes (rise per run), how far in they reach (at most), and its
/// shallow top; a shed roof's single slope.
const MANSARD_STEEP: f32 = 2.2;
const MANSARD_INSET: f32 = 1.0;
const MANSARD_TOP: f32 = 0.25;
const SHED_PITCH: f32 = 0.35;
/// The colour of the walls a roof's gable and shed ends close in (siding, as the game's plain
/// walls under a roof are painted).
const ROOF_END_COLOR: Color = Color::srgb(0.86, 0.84, 0.8);

/// A roof over the household's rooms (shown in the outside view, as the game's are).
#[derive(Component)]
pub struct BuiltRoof;

/// Splits the marked cells (`w` wide, row by row) into rectangles `(x0, z0, x1, z1)` (exclusive
/// ends), taking the widest run of each row and as many rows of it as fit.
fn rectangles(cells: &mut [bool], w: usize, d: usize) -> Vec<(usize, usize, usize, usize)> {
    let mut out = Vec::new();
    for z in 0..d {
        let mut x = 0;
        while x < w {
            if !cells[z * w + x] {
                x += 1;
                continue;
            }
            let mut x1 = x;
            while x1 < w && cells[z * w + x1] {
                x1 += 1;
            }
            let mut z1 = z + 1;
            while z1 < d && (x..x1).all(|i| cells[z1 * w + i]) {
                z1 += 1;
            }
            for zz in z..z1 {
                for xx in x..x1 {
                    cells[zz * w + xx] = false;
                }
            }
            out.push((x, z, x1, z1));
            x = x1;
        }
    }
    out
}

/// A roof of a style over the lot-local rectangle (`x0`, `z0`)-(`x1`, `z1`) with its eaves at
/// height `y`: its slopes in `buf`, and the walls its gable and shed ends close in, in `ends`.
/// A roof in the household's style over a rectangle: of the lot's grid, or (`diagonal`) of the
/// grid turned 45° (a diagonal room's: `a = (x + z) / √2`, `c = (z - x) / √2`).
#[allow(clippy::too_many_arguments)]
fn style_roof(buf: &mut MeshBuf, ends: &mut MeshBuf, b: &ActiveBuilding, (x0, z0, x1, z1): (f32, f32, f32, f32), y: f32, style: RoofStyle, diagonal: bool) {
    // (As steep as the household's pitch: the shed's and the mansard's slopes in proportion.)
    let k = b.roof_pitch / ROOF_PITCH;
    let (pitch, shed, steep, mtop) = (b.roof_pitch, SHED_PITCH * k, MANSARD_STEEP * k.sqrt(), MANSARD_TOP * k);
    let o = ROOF_OVERHANG;
    let wall_top = y;
    let (x0, z0, x1, z1) = (x0 - o, z0 - o, x1 + o, z1 + o);
    let y = y - o * pitch;
    // Roofed along x when it's the longer way (else along z: swap the axes).
    let along_x = x1 - x0 >= z1 - z0;
    let (a0, a1, c0, c1) = if along_x { (x0, x1, z0, z1) } else { (z0, z1, x0, x1) };
    let half = (c1 - c0) * 0.5;
    let cm = c0 + half;
    let pt = |a: f32, c: f32, h: f32| {
        let (u, v) = if along_x { (a, c) } else { (c, a) };
        let (x, z) = if diagonal { ((u - v) * std::f32::consts::FRAC_1_SQRT_2, (u + v) * std::f32::consts::FRAC_1_SQRT_2) } else { (u, v) };
        b.world(x, z, h)
    };
    // A slope: textured along its eave and up the slope.
    let mut face = |pts: &[(f32, f32, f32)], eave: ((f32, f32), (f32, f32)), eave_y: f32| {
        let p: Vec<Vec3> = pts.iter().map(|&(a, c, h)| pt(a, c, h)).collect();
        let mut n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
        if n.y < 0.0 {
            n = -n;
        }
        let (e0, e1) = (pt(eave.0.0, eave.0.1, eave_y), pt(eave.1.0, eave.1.1, eave_y));
        let ed = (e1 - e0).with_y(0.0).normalize_or_zero();
        let up = Vec3::new(n.x, 0.0, n.z).normalize_or_zero() * -1.0;
        let slope = 1.0 / n.y.max(0.05);
        let m = s3bake::gamedata::ROOF_ATLAS_METRES;
        let uv = |q: Vec3| [(q - e0).dot(ed) / m, (q - e0).with_y(0.0).dot(up) * slope / m];
        if p.len() == 4 {
            buf.quad([p[0], p[1], p[2], p[3]], [uv(p[0]), uv(p[1]), uv(p[2]), uv(p[3])], n);
        } else {
            buf.tri([p[0], p[1], p[2]], [uv(p[0]), uv(p[1]), uv(p[2])], n);
        }
    };
    // An upright wall closing in an end (both faces drawn).
    let mut wall = |pts: &[(f32, f32, f32)]| {
        let p: Vec<Vec3> = pts.iter().map(|&(a, c, h)| pt(a, c, h)).collect();
        let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or_zero();
        let along = (p[1] - p[0]).with_y(0.0).normalize_or_zero();
        let uv = |q: Vec3| [(q - p[0]).dot(along) / 2.0, -(q.y - p[0].y) / 2.0];
        if p.len() == 4 {
            ends.quad([p[0], p[1], p[2], p[3]], [uv(p[0]), uv(p[1]), uv(p[2]), uv(p[3])], n);
        } else {
            ends.tri([p[0], p[1], p[2]], [uv(p[0]), uv(p[1]), uv(p[2])], n);
        }
    };
    // (The walls' line, inside the overhang.)
    let (w0, w1, v0, v1) = (a0 + o, a1 - o, c0 + o, c1 - o);
    match style {
        RoofStyle::Hip => {
            let top = y + half * pitch;
            let (r0, r1) = (a0 + half, a1 - half);
            face(&[(a0, c0, y), (a1, c0, y), (r1, cm, top), (r0, cm, top)], ((a0, c0), (a1, c0)), y);
            face(&[(a1, c1, y), (a0, c1, y), (r0, cm, top), (r1, cm, top)], ((a1, c1), (a0, c1)), y);
            face(&[(a0, c1, y), (a0, c0, y), (r0, cm, top)], ((a0, c1), (a0, c0)), y);
            face(&[(a1, c0, y), (a1, c1, y), (r1, cm, top)], ((a1, c0), (a1, c1)), y);
        }
        RoofStyle::Gable => {
            // Two slopes the length of it, and a gable at either end.
            let top = y + half * pitch;
            face(&[(a0, c0, y), (a1, c0, y), (a1, cm, top), (a0, cm, top)], ((a0, c0), (a1, c0)), y);
            face(&[(a1, c1, y), (a0, c1, y), (a0, cm, top), (a1, cm, top)], ((a1, c1), (a0, c1)), y);
            let at = |c: f32| y + (half - (c - cm).abs()) * pitch;
            for a in [w0, w1] {
                wall(&[(a, v0, wall_top), (a, v1, wall_top), (a, cm, at(cm))]);
            }
        }
        RoofStyle::Shed => {
            // One slope, from the eave at the front up to the back, the sides and the back closed.
            let at = |c: f32| y + (c - c0) * shed;
            face(&[(a0, c0, y), (a1, c0, y), (a1, c1, at(c1)), (a0, c1, at(c1))], ((a0, c0), (a1, c0)), y);
            for a in [w0, w1] {
                wall(&[(a, v0, wall_top), (a, v1, wall_top), (a, v1, at(v1))]);
            }
            wall(&[(w0, v1, wall_top), (w1, v1, wall_top), (w1, v1, at(v1)), (w0, v1, at(v1))]);
        }
        RoofStyle::Mansard => {
            // Steep lower slopes all round, a shallow hip over the top.
            let m = MANSARD_INSET.min(half * 0.45);
            let yb = y + m * steep;
            let (i0, i1, j0, j1) = (a0 + m, a1 - m, c0 + m, c1 - m);
            face(&[(a0, c0, y), (a1, c0, y), (i1, j0, yb), (i0, j0, yb)], ((a0, c0), (a1, c0)), y);
            face(&[(a1, c1, y), (a0, c1, y), (i0, j1, yb), (i1, j1, yb)], ((a1, c1), (a0, c1)), y);
            face(&[(a0, c1, y), (a0, c0, y), (i0, j0, yb), (i0, j1, yb)], ((a0, c1), (a0, c0)), y);
            face(&[(a1, c0, y), (a1, c1, y), (i1, j1, yb), (i1, j0, yb)], ((a1, c0), (a1, c1)), y);
            let ih = (j1 - j0) * 0.5;
            let (im, top) = (j0 + ih, yb + ih * mtop);
            let (r0, r1) = (i0 + ih, i1 - ih);
            face(&[(i0, j0, yb), (i1, j0, yb), (r1, im, top), (r0, im, top)], ((i0, j0), (i1, j0)), yb);
            face(&[(i1, j1, yb), (i0, j1, yb), (r0, im, top), (r1, im, top)], ((i1, j1), (i0, j1)), yb);
            face(&[(i0, j1, yb), (i0, j0, yb), (r0, im, top)], ((i0, j1), (i0, j0)), yb);
            face(&[(i1, j0, yb), (i1, j1, yb), (r1, im, top)], ((i1, j0), (i1, j1)), yb);
        }
    }
}

/// The rooms with half tiles in them (walled diagonally), each with the rectangle its triangles
/// make on the grid turned 45° (as `style_roof` takes it).
fn diagonal_rooms(triangles: &[[u16; 4]], w: usize) -> Vec<(u16, (f32, f32, f32, f32))> {
    let mut out: Vec<(u16, (f32, f32, f32, f32))> = Vec::new();
    let half: HashSet<u16> = triangles.iter().flat_map(|t| t.iter().copied().filter(|r| *r > 0 && t.iter().any(|o| o != r))).collect();
    let s = std::f32::consts::FRAC_1_SQRT_2;
    for (i, t) in triangles.iter().enumerate() {
        let (x, z) = ((i % w) as f32, (i / w) as f32);
        // (Each triangle's corners: its side of the tile and the middle.)
        const SIDES: [[(f32, f32); 2]; 4] = [[(0.0, 0.0), (1.0, 0.0)], [(1.0, 0.0), (1.0, 1.0)], [(1.0, 1.0), (0.0, 1.0)], [(0.0, 1.0), (0.0, 0.0)]];
        for (k, &room) in t.iter().enumerate().filter(|(_, r)| half.contains(r)) {
            let pts = [SIDES[k][0], SIDES[k][1], (0.5, 0.5)].map(|(dx, dz)| ((x + dx + z + dz) * s, (z + dz - x - dx) * s));
            let at = match out.iter().position(|o| o.0 == room) {
                Some(p) => p,
                None => {
                    out.push((room, (f32::MAX, f32::MAX, f32::MIN, f32::MIN)));
                    out.len() - 1
                }
            };
            let r = &mut out[at].1;
            for (a, c) in pts {
                *r = (r.0.min(a), r.1.min(c), r.2.max(a), r.3.max(c));
            }
        }
    }
    out
}

/// Roofs over the household's rooms: each room's top floor (no floor above it) gets hip roofs
/// over rectangles of its tiles. On a lot that came with a house only rooms the household
/// walled get one (the game's imposter shows the house's own roof).
fn respawn_roofs(commands: &mut Commands, b: &mut ActiveBuilding, assets: &mut ObjectAssets, ctx: &mut AssetCtx) {
    if let Some(e) = b.roof_entity.take() {
        commands.entity(e).try_despawn();
    }
    // (Auto-roofing off, or the roofs all taken away: none.)
    if !b.roofs_on {
        return;
    }
    let (w, d) = (b.data.width as usize, b.data.depth as usize);
    let mut buf = MeshBuf::default();
    let mut ends = MeshBuf::default();
    let has_floor: HashSet<(u8, u16, u16)> = b.data.floors.iter().map(|f| (f.level, f.x, f.z)).collect();
    for level in 1..b.levels.len() as u8 {
        let triangles = room_triangles(&b.data, level);
        let rooms: Vec<u16> = triangles.iter().map(|t| t.iter().copied().find(|r| *r > 0).unwrap_or(0)).collect();
        if rooms.iter().all(|r| *r == 0) {
            continue;
        }
        let roofed: HashSet<u16> = if b.had_house {
            // The rooms on either side of the household's walls.
            let mut s = HashSet::new();
            for &i in &b.built {
                let Some(wl) = b.data.walls.get(i as usize).filter(|wl| wl.storey() == level) else { continue };
                let (a, c) = (Vec2::from(wl.a), Vec2::from(wl.b));
                if a.distance(c) < 1e-3 {
                    continue;
                }
                let n = (c - a).perp().normalize();
                for side in [n, -n] {
                    let p = (a + c) * 0.5 + side * 0.5;
                    let (x, z) = (p.x.floor() as i64, p.y.floor() as i64);
                    if x >= 0 && z >= 0 && (x as usize) < w && (z as usize) < d {
                        s.insert(rooms[z as usize * w + x as usize]);
                    }
                }
            }
            s.remove(&0);
            s
        } else {
            rooms.iter().copied().filter(|r| *r > 0).collect()
        };
        let mut cells: Vec<bool> = (0..w * d).map(|i| roofed.contains(&rooms[i]) && !has_floor.contains(&(level + 1, (i % w) as u16, (i / w) as u16))).collect();
        let y = b.levels[level as usize] + WALL_H;
        // (A diagonal room, its walls across tiles: one roof turned with it, over the rectangle
        // its triangles make on the grid turned 45°.)
        for (room, (a0, c0, a1, c1)) in diagonal_rooms(&triangles, w).into_iter().filter(|(r, _)| roofed.contains(r)) {
            let tiles: Vec<usize> = (0..w * d).filter(|i| triangles[*i].contains(&room)).collect();
            if tiles.iter().any(|i| has_floor.contains(&(level + 1, (i % w) as u16, (i / w) as u16))) {
                continue;
            }
            for i in tiles {
                cells[i] = false;
            }
            style_roof(&mut buf, &mut ends, b, (a0, c0, a1, c1), y, b.roof_style, true);
        }
        for (x0, z0, x1, z1) in rectangles(&mut cells, w, d) {
            style_roof(&mut buf, &mut ends, b, (x0 as f32, z0 as f32, x1 as f32, z1 as f32), y, b.roof_style, false);
        }
    }
    if buf.is_empty() {
        return;
    }
    let tex = assets.texture(ctx, b.roof_texture);
    let mat = ctx.materials.add(StandardMaterial {
        base_color: if tex.is_some() { Color::WHITE } else { Color::srgb(0.35, 0.33, 0.32) },
        base_color_texture: tex,
        perceptual_roughness: 0.9,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    let roof = commands.spawn((Mesh3d(ctx.meshes.add(buf.mesh())), MeshMaterial3d(mat), BuiltRoof, Visibility::Hidden, DespawnOnExit(AppState::InGame))).id();
    // (The gable and shed ends, with the roof, hidden and shown with it.)
    if !ends.is_empty() {
        let siding = ctx.materials.add(StandardMaterial { base_color: ROOF_END_COLOR, perceptual_roughness: 0.85, double_sided: true, cull_mode: None, ..default() });
        let e = commands.spawn((Mesh3d(ctx.meshes.add(ends.mesh())), MeshMaterial3d(siding), Transform::default(), Visibility::Inherited)).id();
        commands.entity(roof).add_child(e);
    }
    b.roof_entity = Some(roof);
}

/// The stair style most of the town's houses have (for staircases built on a lot whose house
/// has none of its own).
pub fn town_stair_style(world: &crate::loading::WorldInfo) -> Option<StairBaked> {
    let mut count: HashMap<Key, (usize, usize)> = HashMap::new();
    let mut lots: Vec<&usize> = world.buildings.keys().collect();
    lots.sort();
    let all: Vec<&StairBaked> = lots.into_iter().flat_map(|l| world.buildings[l].stairs.iter()).filter(|s| s.flight.is_some()).collect();
    for (i, s) in all.iter().enumerate() {
        count.entry(s.style).or_insert((0, i)).0 += 1;
    }
    let (style, _) = count.into_iter().max_by_key(|(k, (n, first))| (*n, std::cmp::Reverse(*first), std::cmp::Reverse(*k)))?;
    // (One with its railings, if any have them.)
    all.into_iter().filter(|s| s.style == style).max_by_key(|s| s.rails.iter().filter(|r| r.rail.is_some()).count()).cloned()
}

/// A staircase's pieces as the game puts them together, in `style`: a flight per tile in each
/// lane (each a tile's rise further up), a first step, the side panels, and the railings up the
/// sides given (-1 or 1 across the climb) a tile's sloped rail at a time with a post at the
/// foot. Each with where it goes (lot-local), its height and whether it's stretched to the
/// staircase's rise (the posts aren't).
struct StairPieces {
    pieces: Vec<(Key, Vec2, f32, bool)>,
    rotation: Quat,
    scale: Vec3,
}

#[allow(clippy::too_many_arguments)]
fn stair_pieces(style: &StairBaked, rails: &[(f32, &StairRail)], bottom: Vec2, d: Vec2, run: u16, width: u16, y0: f32, y1: f32, lot_rot: Quat) -> StairPieces {
    let across = Vec2::new(-d.y, d.x);
    let rise = (y1 - y0) / run.max(1) as f32;
    let up = |k: u16| (d * k as f32, y0 + rise * k as f32);
    let mut pieces = Vec::new();
    for lane in 0..width {
        let off = across * (lane as f32 + 0.5 - width as f32 * 0.5);
        pieces.extend((0..run).filter_map(|k| style.flight.map(|f| (f, bottom + up(k).0 + off, up(k).1, true))));
        pieces.extend(style.start.map(|p| (p, bottom + off, y0, true)));
    }
    for sgn in [-1.0f32, 1.0] {
        let off = across * (sgn * width as f32 * 0.5);
        pieces.extend((0..run).filter_map(|k| style.side.map(|p| (p, bottom + up(k).0 + off, up(k).1, true))));
    }
    for &(sgn, r) in rails {
        let off = across * (sgn * width as f32 * 0.5);
        pieces.extend((0..run).filter_map(|k| r.rail.map(|p| (p, bottom + up(k).0 + off, up(k).1, true))));
        pieces.extend(r.start.map(|p| (p, bottom + off, y0, true)));
        pieces.extend(r.post.map(|p| (p, bottom + off, y0, false)));
    }
    StairPieces { pieces, rotation: lot_rot * Quat::from_rotation_y((-d.y).atan2(d.x)), scale: Vec3::new(1.0, rise / 0.75, 1.0) }
}

/// Spawns the household's staircases and links the floors they join.
fn respawn_stairs(commands: &mut Commands, b: &mut ActiveBuilding, assets: &mut ObjectAssets, ctx: &mut AssetCtx) {
    for e in b.stair_entities.drain(..) {
        commands.entity(e).try_despawn();
    }
    let mat = surface_material(assets, ctx, STYLE_FLOOR_DECK);
    let mut links = b.base_stairs.clone();
    for s in b.built_stairs.clone() {
        let (bottom, d) = s.bottom();
        let run = STAIR_RUN as f32;
        let (Some(&y0), Some(&y1)) = (b.levels.get(s.level as usize), b.levels.get(s.level as usize + 1)) else { continue };
        // (Up from the basement: from its floor.)
        let y0 = if s.level == 0 { b.data.basement.unwrap_or(y0) } else { y0 };
        // In the stair style's pieces (with its railing up both sides); steps made here with no
        // style to hand.
        let own = s.look.map(|l| l.baked());
        let built = own.as_ref().or(b.stair_style.as_ref()).map(|style| {
            let rails: Vec<(f32, &StairRail)> = style.rails.first().map(|r| vec![(-1.0, r), (1.0, r)]).unwrap_or_default();
            stair_pieces(style, &rails, bottom, d, STAIR_RUN as u16, 1, y0, y1, b.rot)
        });
        let mut spawned = Vec::new();
        if let Some(p) = built {
            for (key, at, y, stretched) in p.pieces {
                let parts = assets.model(ctx, key);
                if !parts.is_empty() {
                    let scale = if stretched { p.scale } else { Vec3::ONE };
                    spawned.push(spawn_parts(commands, &parts, Transform { translation: b.world(at.x, at.y, y), rotation: p.rotation, scale }));
                }
            }
        }
        if spawned.is_empty() {
            spawned.push(commands.spawn((Mesh3d(ctx.meshes.add(stair_mesh(b, bottom, d, run, y0, y1))), MeshMaterial3d(mat.clone()))).id());
        }
        for e in spawned {
            commands.entity(e).insert((BuildingPiece { level: s.level }, DespawnOnExit(AppState::InGame)));
            b.stair_entities.push(e);
        }
        let bw = |q: Vec2| b.world(q.x, q.y, 0.0).xz();
        links.push(StairLink { level: s.level, upper: s.level + 1, bottom: bw(bottom - d * 0.45), top: bw(bottom + d * (run + 0.45)), y0, y1, spiral: None });
    }
    b.stairs = links;
}

/// Spawns the detailed house of `lot` with all its furniture and returns its state. With a
/// `neighbor` root, it's built for show only (merged meshes, furniture without gameplay); for a
/// `visit` the walls also block walking and the furniture is left to the caller.
#[allow(clippy::too_many_arguments)]
pub fn spawn_building(
    commands: &mut Commands,
    assets: &mut ObjectAssets,
    ctx: &mut AssetCtx,
    catalog: &Catalog,
    b: &LotBuildingBaked,
    lot: &LotInfo,
    neighbor: Option<Entity>,
    visit: bool,
) -> ActiveBuilding {
    let corner = Vec3::from(lot.corner);
    let rot = Quat::from_rotation_y(lot.rotation);
    let top_level = b.levels.len().saturating_sub(2).max(1) as u8;
    let floor_cells = b.floors.iter().filter(|f| f.level > 0 || f.y.is_some()).map(|f| ((f.level, f.x as i32, f.z as i32), f.mask)).collect();
    let floor_heights = b.floors.iter().filter_map(|f| Some(((f.level, f.x as i32, f.z as i32), f.y?))).collect();
    let floor_kinds = b.floors.iter().map(|f| ((f.level, f.x as i32, f.z as i32), f.kind)).collect();
    let floor_regions = b.floors.iter().map(|f| ((f.level, f.x as i32, f.z as i32), f.region)).collect();
    let mut active = ActiveBuilding {
        lot: b.lot as usize,
        corner,
        rot,
        levels: b.levels.clone(),
        top_level,
        view_level: 1,
        center: corner + rot * Vec3::new(b.width as f32 * 0.5, 0.0, b.depth as f32 * 0.5),
        extent: b.width.max(b.depth) as f32 * 0.5,
        stairs: Vec::new(),
        floor_cells,
        floor_heights,
        floor_kinds,
        floor_regions,
        far: None,
        data: b.clone(),
        exterior: STYLE_EXTERIOR[(lot.id % STYLE_EXTERIOR.len() as u64) as usize],
        cap_mat: Handle::default(),
        holes: Vec::new(),
        built: HashSet::new(),
        always_detailed: !b.is_house(),
        base_stairs: Vec::new(),
        built_stairs: Vec::new(),
        had_house: b.is_house(),
        front: None,
        roof_texture: ROOF_DEFAULT,
        roof_style: RoofStyle::Hip,
        roof_pitch: ROOF_PITCH,
        roofs_on: true,
        pond: BTreeMap::new(),
        pond_gen: 0,
        foundation_cover: None,
        pool_curves: Vec::new(),
        stair_style: b.stairs.iter().find(|s| s.flight.is_some()).cloned(),
        away: None,
        wall_entities: HashMap::new(),
        floor_entities: Vec::new(),
        stair_entities: Vec::new(),
        fence_entities: Vec::new(),
        pool_entities: Vec::new(),
        foundation_entities: Vec::new(),
        roof_entity: None,
    };
    let level_y = |l: u8| b.levels.get(l as usize).copied().unwrap_or(b.levels[b.levels.len() - 1]);
    let exterior = STYLE_EXTERIOR[(lot.id % STYLE_EXTERIOR.len() as u64) as usize];
    let mut materials: HashMap<Key, Handle<StandardMaterial>> = HashMap::new();
    let mut material = |assets: &mut ObjectAssets, ctx: &mut AssetCtx, key: Key| -> Handle<StandardMaterial> {
        materials
            .entry(key)
            .or_insert_with(|| {
                let tex = assets.texture(ctx, key);
                ctx.materials.add(StandardMaterial {
                    base_color: if tex.is_some() { Color::WHITE } else { Color::srgb(0.8, 0.78, 0.72) },
                    base_color_texture: tex,
                    perceptual_roughness: 0.85,
                    reflectance: 0.2,
                    double_sided: key == STYLE_FOUNDATION,
                    cull_mode: if key == STYLE_FOUNDATION { None } else { Some(bevy::render::render_resource::Face::Back) },
                    ..default()
                })
            })
            .clone()
    };
    // A wall side's or floor triangle's covering texture, when the lot has one there.
    let cover_key = |i: u16| (i != s3bake::types::NO_COVER).then(|| b.covers.get(i as usize).copied()).flatten();
    let cap_mat = ctx.materials.add(StandardMaterial { base_color: Color::srgb(0.93, 0.91, 0.86), perceptual_roughness: 0.9, ..default() });
    active.cap_mat = cap_mat.clone();

    // Furniture, doors and windows.
    let mut holes: Vec<(Option<Entity>, Hole)> = Vec::new();
    let mut missing: Vec<String> = Vec::new();
    let mut stairs: Vec<(LotObjectBaked, Quat)> = Vec::new();
    for o in &b.objects {
        let q = Quat::from_xyzw(o.rotation[0], o.rotation[1], o.rotation[2], o.rotation[3]);
        let q = if q.length_squared() < 1e-6 { Quat::IDENTITY } else { q.normalize() };
        // Spawners (of fish, insects, rocks, seeds) are invisible markers in play.
        if o.script.contains("Spawner") {
            continue;
        }
        if o.script.contains("Stairs") {
            stairs.push((o.clone(), q));
            continue;
        }
        let opening = is_opening(&o.script);
        let entity = if visit {
            Entity::PLACEHOLDER
        } else if let Some(root) = neighbor {
            let parts = assets.object_design(ctx, o.objd, o.design);
            if parts.is_empty() {
                continue;
            }
            let e = spawn_parts(commands, &parts, Transform::from_translation(Vec3::from(o.position)).with_rotation(q));
            commands.entity(e).insert(ChildOf(root));
            e
        } else {
            let Some(spawned) = crate::home::spawn_game_object_design(commands, assets, ctx, catalog, o.objd, Vec3::from(o.position), q, o.design) else {
                missing.push(o.script.rsplit('.').next().unwrap_or("").to_string());
                continue;
            };
            commands.entity(spawned.entity).insert((BuildingPiece { level: if b.in_basement(o.local, o.position[1]) { 0 } else { o.level } }, Floor(b.object_storey(o))));
            if opening.is_some() || o.script.contains("Stairs") || o.script.contains("Column") {
                commands.entity(spawned.entity).remove::<Obstacle>();
            }
            spawned.entity
        };
        if let (Some(door), Some(bounds)) = (opening, parts_bounds(&assets.object(ctx, o.objd))) {
            let hole = Hole::new(Vec2::from(o.local), active.local_dir(q * Vec3::Z), active.local_dir(q * Vec3::X), bounds, door, b.object_storey(o));
            let wp = hole.wall_point;
            // (Gates stand in fences, never cut away.)
            if neighbor.is_none() && !is_gate(&o.script) {
                commands.entity(entity).insert(WallObject { mid: active.world(wp.x, wp.y, o.position[1]) });
            }
            holes.push((neighbor.is_none().then_some(entity), hole));
        }
    }

    // Stairs, as the game builds them from their styles' pieces: a flight per tile, each a
    // tile's rise further up, a first step, and the side panels; and the floors they join
    // linked for walking. (Lots baked before staircases were: steps generated here.)
    let baked_stairs = b.stairs.iter().any(|s| s.flight.is_some());
    let mut links = Vec::new();
    for s in b.stairs.iter().filter(|s| s.flight.is_some()) {
        let (run, width) = s.run_width();
        let d = Vec2::from(s.climb());
        let across = Vec2::new(-d.y, d.x);
        let middle = (Vec2::new(s.min[0] as f32, s.min[1] as f32) + Vec2::new(s.max[0] as f32, s.max[1] as f32)) * 0.5;
        let bottom = middle - d * (run as f32 * 0.5);
        // (From the floors at either end where they stand at their own heights (a split-level's,
        // a hillside's), or up from the ground where it is.)
        let tile_y = |level: u8, p: Vec2| active.floor_heights.get(&(level, p.x.floor() as i32, p.y.floor() as i32)).copied();
        // (From storey 0: a basement's floor where its foot is in the basement, else the
        // ground, as porch steps beside a basement or a walk-out floor go.)
        let in_basement = |p: Vec2| b.basement.is_some() && b.floors.iter().any(|f| f.level == 0 && f.y.is_some() && f.x as i32 == p.x.floor() as i32 && f.z as i32 == p.y.floor() as i32);
        let from_basement = s.bottom == 0 && (in_basement(bottom - d * 0.5) || in_basement(bottom + d * 0.5));
        let y0 = tile_y(s.bottom, bottom - d * 0.5)
            .or_else(|| (s.bottom == 0).then(|| if from_basement { b.basement } else { b.ground_at(bottom.x, bottom.y) }).flatten())
            .unwrap_or(level_y(s.bottom));
        let y1 = tile_y(s.top, bottom + d * (run as f32 + 0.5)).unwrap_or(level_y(s.top));
        if run == 0 || width == 0 || y1 - y0 < 0.1 {
            continue;
        }
        // (Railings up the side they're on.)
        let rails: Vec<(f32, &StairRail)> = s.rails.iter().map(|r| (if (Vec2::from(r.at) - middle).dot(across) < 0.0 { -1.0 } else { 1.0 }, r)).collect();
        let p = stair_pieces(s, &rails, bottom, d, run, width, y0, y1, active.rot);
        for (key, at, y, stretched) in p.pieces {
            let parts = assets.model(ctx, key);
            if parts.is_empty() {
                continue;
            }
            let e = spawn_parts(commands, &parts, Transform { translation: active.world(at.x, at.y, y), rotation: p.rotation, scale: if stretched { p.scale } else { Vec3::ONE } });
            place(commands, e, neighbor, s.bottom);
        }
        if (s.bottom >= 1 || from_basement) && (neighbor.is_none() || visit) {
            let top = bottom + d * run as f32;
            links.push((s.bottom, s.top, bottom - d * 0.45, top + d * 0.45, y0, y1));
        }
    }
    for (level, upper, from, to, y0, y1) in links {
        let bw = |q: Vec2| active.world(q.x, q.y, 0.0).xz();
        active.stairs.push(StairLink { level, upper, bottom: bw(from), top: bw(to), y0, y1, spiral: None });
    }
    let stair_mat = material(assets, ctx, STYLE_FLOOR_DECK);
    for (o, q) in stairs.iter().filter(|_| !baked_stairs) {
        let fl = {
            let v = rot.inverse() * (*q * Vec3::Z);
            Vec2::new(v.x, v.z).normalize_or_zero()
        };
        let rl = Vec2::new(-fl.y, fl.x);
        let p = Vec2::from(o.local);
        let has = |level: u8, at: Vec2| active.floor_cells_has(level, at);
        let storey = o.level >= 1 && (o.level as usize + 1) < b.levels.len();
        let (run, lower, upper_level) = if storey { (4.0f32, o.level, o.level + 1) } else { (1.0f32, 0u8, 1u8) };
        let dirs = [fl, -fl, rl, -rl];
        let pick = dirs.iter().copied().find(|&d| {
            let bottom = p - d * 0.5;
            let top = bottom + d * run;
            if storey {
                has(upper_level, top + d * 0.5) && has(lower, bottom - d * 0.5)
            } else {
                has(1, top + d * 0.4) && !has(1, bottom - d * 0.4)
            }
        });
        let Some(d) = pick else { continue };
        let (y0, y1) = (level_y(lower), level_y(upper_level));
        let bottom = p - d * 0.5;
        let top = bottom + d * run;
        let e = commands.spawn((Mesh3d(ctx.meshes.add(stair_mesh(&active, bottom, d, run, y0, y1))), MeshMaterial3d(stair_mat.clone()))).id();
        place(commands, e, neighbor, if storey { lower } else { 0 });
        if storey && (neighbor.is_none() || visit) {
            let bw = |q: Vec2| active.world(q.x, q.y, 0.0).xz();
            active.stairs.push(StairLink { level: lower, upper: upper_level, bottom: bw(bottom - d * 0.45), top: bw(top + d * 0.45), y0, y1, spiral: None });
        }
    }

    // (Elevators and spiral staircases: `nav::spiral_links`, from the objects standing.)

    // Ladders, one on each floor they climb from: each goes up to the floor over it, stepped onto at
    // its front at the foot, and at the top on whichever side there's floor (it leans on the floor it
    // climbs to). (Spiral staircases: `nav::spiral_links`.)
    if neighbor.is_none() || visit {
        for o in b.objects.iter().filter(|o| o.script.ends_with(".Objects.Ladder")) {
            let s = b.object_storey(o);
            let q = Quat::from_xyzw(o.rotation[0], o.rotation[1], o.rotation[2], o.rotation[3]).normalize();
            let f = rot.inverse() * (q * Vec3::Z);
            let fwd = Vec2::new(f.x, f.z).normalize_or_zero();
            let right = fwd.perp();
            let at = Vec2::from(o.local);
            let ladder = o.script.ends_with("Ladder");
            let reach = if ladder { 0.8 } else { 1.3 };
            let tops = if ladder { [at - fwd * 0.6, at + fwd * reach, at + right * reach, at - right * reach] } else { [at + right * reach, at - fwd * reach, at - right * reach, at + fwd * reach] };
            // (Onto floor, not through a wall there (the Scotts' houseboat has deck behind the
            // wall beside its spiral's top), nor at a wall (just short of one: on it, its foot
            // was shut in with the wall (the Ichtacas')).)
            let walled = |p: Vec2, storey: u8| {
                let cross = |a: Vec2, b: Vec2, c: Vec2, d: Vec2| {
                    let side = |p: Vec2, q: Vec2, r: Vec2| (q - p).perp_dot(r - p);
                    side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0
                };
                let beyond = at + (p - at) * 1.25;
                b.walls.iter().any(|w| w.storey() == storey && cross(at, beyond, Vec2::from(w.a), Vec2::from(w.b)))
            };
            let pick = |options: &[Vec2], storey: u8| {
                options.iter().copied().find(|p| active.floor_cells_has(storey, *p) && !walled(*p, storey)).or_else(|| options.iter().copied().find(|p| active.floor_cells_has(storey, *p)))
            };
            let bottom = if ladder { at + fwd * reach } else { pick(&[at + fwd * reach, at - right * reach, at + right * reach, at - fwd * reach], s).unwrap_or(at + fwd * reach) };
            let Some(top) = pick(&tops, s + 1) else { continue };
            let (wb, wt) = (active.world(bottom.x, bottom.y, 0.0), active.world(top.x, top.y, 0.0));
            let y0 = active.floor_y(s, wb).unwrap_or(level_y(s));
            let y1 = active.floor_y(s + 1, wt).unwrap_or(level_y(s + 1));
            active.stairs.push(StairLink { level: s, upper: s + 1, bottom: wb.xz(), top: wt.xz(), y0, y1, spiral: None });
        }
    }

    // Walls: one entity per segment with a face per side, full and cut-away versions
    // (neighbours: everything merged into a few meshes).
    // (Indexed by height: full walls, and for a visit cut-down walls too.)
    let mut merged: [HashMap<Key, MeshBuf>; 2] = [HashMap::new(), HashMap::new()];
    let mut merged_caps = [MeshBuf::default(), MeshBuf::default()];
    let heights: &[(usize, f32)] = if visit { &[(0, WALL_H), (1, CUT_H)] } else { &[(0, WALL_H)] };
    for (wall_index, w) in b.walls.iter().enumerate() {
        let level = w.storey();
        let y0 = w.y.unwrap_or(level_y(level));
        let full_h = if level == 0 { (basement_wall_top(b, w) - y0).max(1.0) } else { WALL_H };
        let (a, bb) = (Vec2::from(w.a), Vec2::from(w.b));
        let seg = bb - a;
        let len = seg.length();
        if len < 1e-3 {
            continue;
        }
        let along = seg / len;
        let n_local = Vec2::new(-along.y, along.x);
        let (seg_holes, has_door) = openings(&holes, w);
        let ext = along * (WALL_T * 0.5);
        let (pa, pb) = (a - ext, bb + ext);
        let to3 = |p: Vec2, y: f32| active.world(p.x, p.y, y0 + y);
        let n3 = active.dir(n_local.x, n_local.y);
        let half = n3 * (WALL_T * 0.5);
        let ulen = len + WALL_T;
        if neighbor.is_some() {
            for &(hi, top) in heights {
                let top = if hi == 0 { full_h } else { top };
                for (side, kind, cover) in [(1.0f32, w.left, w.cover[0]), (-1.0, w.right, w.cover[1])] {
                    let buf = merged[hi].entry(cover_key(cover).unwrap_or_else(|| wall_style(kind, exterior))).or_default();
                    for (s0, s1) in wall_spans(&seg_holes, top) {
                        let off = half * side;
                        let p = [to3(pa, s0) + off, to3(pb, s0) + off, to3(pb, s1) + off, to3(pa, s1) + off];
                        let (v0, v1) = (1.0 - s0 / WALL_H, 1.0 - s1 / WALL_H);
                        let (u0, u1) = if side > 0.0 { (0.0, ulen) } else { (ulen, 0.0) };
                        buf.quad(p, [[u0, v0], [u1, v0], [u1, v1], [u0, v1]], n3 * side);
                    }
                }
                for (_, s1) in wall_spans(&seg_holes, top) {
                    let p = [to3(pa, s1) + half, to3(pb, s1) + half, to3(pb, s1) - half, to3(pa, s1) - half];
                    merged_caps[hi].quad(p, [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]], Vec3::Y);
                }
            }
            if visit && !has_door && level == 1 {
                let dir = active.dir(along.x, along.y);
                let mid = to3((a + bb) * 0.5, 0.0);
                commands.spawn((
                    Transform::from_translation(mid).with_rotation(Quat::from_rotation_y((-dir.z).atan2(dir.x))),
                    Obstacle { half: Vec2::new(len * 0.5 + 0.02, 0.08), center_offset: Vec2::ZERO },
                    crate::nav::Barrier,
                    Floor(1),
                    ChildOf(neighbor.unwrap()),
                ));
            }
            continue;
        }
        let ents = spawn_wall(commands, assets, ctx, &active, wall_index, w, &seg_holes, has_door, exterior, &cap_mat, &mut material);
        active.wall_entities.insert(wall_index as u32, ents);
    }

    for (hi, (walls, caps)) in merged.into_iter().zip(merged_caps).enumerate() {
        let mut parts: Vec<Entity> = Vec::new();
        for (style, buf) in walls {
            let mat = material(assets, ctx, style);
            parts.push(commands.spawn((Mesh3d(ctx.meshes.add(buf.mesh())), MeshMaterial3d(mat))).id());
        }
        if !caps.is_empty() {
            parts.push(commands.spawn((Mesh3d(ctx.meshes.add(caps.mesh())), MeshMaterial3d(cap_mat.clone()))).id());
        }
        for e in parts {
            place(commands, e, neighbor, 1);
            if visit {
                commands.entity(e).insert((VisitWalls { cut: hi == 1 }, if hi == 1 { Visibility::Hidden } else { Visibility::Inherited }));
            }
        }
    }

    // Floors, one mesh per level and covering.
    let floor_entities = spawn_floors(commands, assets, ctx, b, &active, neighbor);
    active.floor_entities = floor_entities;

    // Foundation sides from slightly below the ground up to the ground floor.
    active.foundation_entities = spawn_foundation(commands, assets, ctx, b, &active, neighbor);
    // Fences and railings.
    active.fence_entities = spawn_fences(commands, assets, ctx, b, &active, neighbor);

    // The pool.
    active.pool_entities = spawn_pool(commands, assets, ctx, b, &active, neighbor);
    active.holes = holes;
    active.base_stairs = active.stairs.clone();
    // Cutaway and imposter swaps work around the middle of the walls, not of the lot.
    let mids: Vec<Vec2> = b.walls.iter().map(|w| (Vec2::from(w.a) + Vec2::from(w.b)) * 0.5).collect();
    if !mids.is_empty() {
        let c = mids.iter().copied().sum::<Vec2>() / mids.len() as f32;
        active.center = active.world(c.x, c.y, corner.y);
    }
    if neighbor.is_none() {
        info!(
            "house: {} floors, {} objects ({} without a model); levels {:?}, {} foundation edges, ground grid {} ({}x{})",
            top_level,
            b.objects.len(),
            missing.len(),
            b.levels,
            b.foundation.len(),
            b.ground.len(),
            b.width,
            b.depth
        );
    }
    active.view_level = 1;
    active
}

/// When the selected Sim changes floor, the view follows.
fn follow_selected_floor(
    building: Option<ResMut<ActiveBuilding>>,
    sims: Query<&Floor, (With<crate::sim::Selected>, Or<(Changed<Floor>, Added<crate::sim::Selected>)>)>,
) {
    let Some(mut b) = building else { return };
    if let Some(f) = sims.iter().next() {
        let l = f.0.clamp(b.data.lowest_storey(), b.top_level);
        if b.view_level != l {
            b.view_level = l;
        }
    }
}

/// The camera looks at the floor being viewed (as the game's does): over the house, raised to
/// that floor's height above the ground (a rooftop penthouse's tens of metres up); elsewhere, at
/// the ground.
fn camera_to_floor(
    building: Option<Res<ActiveBuilding>>,
    world: Res<crate::loading::CurrentWorld>,
    mut cams: Query<&mut SimsCamera>,
    selected: Query<&Floor, (With<crate::sim::Selected>, With<crate::visit::OnLot>)>,
    mut last: Local<Option<f32>>,
) {
    let Ok(mut cam) = cams.single_mut() else { return };
    let over = |b: &ActiveBuilding| {
        let l = b.local(cam.focus);
        l.x > -4.0 && l.y > -4.0 && l.x < b.data.width as f32 + 4.0 && l.y < b.data.depth as f32 + 4.0
    };
    let ground = world.data.heightmap.sample(cam.focus.x, cam.focus.z);
    // (Over the house the floor viewed, a storey up for each one up, down into a basement;
    // over a lot being visited, the selected Sim's floor there.)
    let want = building.as_deref().and_then(|b| {
        if over(b) {
            Some(b.levels.get(b.view_level as usize).copied().unwrap_or(ground) - ground)
        } else {
            let a = b.away.as_deref().filter(|a| over(a))?;
            let level = selected.iter().next().map_or(1, |f| f.0);
            Some(a.levels.get(level as usize).copied().unwrap_or(ground) - ground)
        }
    });
    // (Set only when it changes, and let down again only if raised here: a camera put
    // somewhere on purpose stays put.)
    match want {
        Some(w) => {
            if last.is_none_or(|l| (l - w).abs() > 0.01) {
                cam.height_offset = w;
                *last = Some(w);
            }
        }
        None => {
            if last.take().is_some() {
                cam.height_offset = 0.0;
            }
        }
    }
}

/// PageUp / PageDown move the floor being viewed.
fn view_level_keys(keys: Res<ButtonInput<KeyCode>>, building: Option<ResMut<ActiveBuilding>>, buy: Option<Res<crate::buy::BuyMode>>) {
    let Some(mut b) = building else { return };
    // With a construction tool in hand, one floor above the top can be built on.
    let building_up = buy.is_some_and(|m| m.active && m.tool.is_some());
    let top = if building_up { (b.top_level + 1).min(6) } else { b.top_level };
    if keys.just_pressed(KeyCode::PageUp) && b.view_level < top {
        b.view_level += 1;
        while b.levels.len() <= b.view_level as usize {
            let h = b.levels[b.levels.len() - 1] + s3bake::building::LEVEL_HEIGHT;
            b.levels.push(h);
        }
    }
    // (Down into the basement, to look into it, or to build there.)
    if keys.just_pressed(KeyCode::PageDown) && b.view_level > b.data.lowest_storey() {
        b.view_level -= 1;
    }
}

/// Shows the detailed house near the camera (with upper floors hidden and the front walls cut
/// away) and the game's imposter from afar.
#[allow(clippy::type_complexity)]
/// A building shell round the rooms of a lot (Bridgeport's apartments and storefronts): seen
/// from outside as the building it is, and taken away, as walls and roof are, when the camera
/// comes in close to the lot, so what's inside shows (unless walls are kept up).
#[derive(Component)]
pub struct Shell;

fn shell_visibility(walls: Res<WallMode>, cams: Query<&SimsCamera>, mut shells: Query<(&GlobalTransform, &mut Visibility), With<Shell>>) {
    let Ok(cam) = cams.single() else { return };
    for (tf, mut vis) in &mut shells {
        let close = cam.distance <= ROOF_DISTANCE && cam.focus.xz().distance(tf.translation().xz()) < 40.0;
        vis.set_if_neq(if close && *walls != WallMode::Up { Visibility::Hidden } else { Visibility::Inherited });
    }
}

fn building_visibility(
    (building, walls, mut trees_shown): (Option<ResMut<ActiveBuilding>>, Res<WallMode>, Local<Option<bool>>),
    cams: Query<(&SimsCamera, &GlobalTransform)>,
    mut pieces: Query<
        (&BuildingPiece, Option<&WallObject>, &mut Visibility, (Has<crate::traffic::CarOut>, Has<crate::props::InHand>, Has<crate::bicycles::BikeAway>)),
        (Without<LotImposter>, Without<crate::world::Tree>, Without<crate::buy::HeldObject>),
    >,
    mut imposters: Query<(&LotImposter, &mut Visibility), (Without<BuildingPiece>, Without<crate::world::Tree>)>,
    mut faces: Query<(&mut WallFace, &mut Mesh3d, &mut Visibility), (Without<BuildingPiece>, Without<LotImposter>, Without<crate::world::Tree>)>,
    mut trees: Query<(&GlobalTransform, &mut Visibility), (With<crate::world::Tree>, Without<BuildingPiece>, Without<LotImposter>)>,
    mut roofs: Query<
        &mut Visibility,
        (With<BuiltRoof>, Without<BuildingPiece>, Without<LotImposter>, Without<crate::world::Tree>, Without<WallFace>, Without<crate::sim::Sim>),
    >,
    mut sims: Query<
        (&Floor, &mut Visibility),
        (
            With<crate::sim::Sim>,
            Without<crate::interact::AtWork>,
            Without<crate::rabbitholes::AtRabbitHole>,
            Without<crate::interact::OffLot>,
            Without<crate::death::Dying>,
            Without<crate::town::Townie>,
            Without<BuildingPiece>,
            Without<LotImposter>,
            Without<crate::world::Tree>,
            Without<WallFace>,
            // (In a treehouse, or climbing in or out: shown as `treehouse` has them.)
            Without<crate::treehouse::InTreehouse>,
            Without<crate::treehouse::Climbing>,
            // (A ghost resting in its grave by day: hidden, `ghosts`.)
            Without<crate::ghosts::Resting>,
            // (Having their portrait taken: shown for it, whichever floor they're on.)
            Without<crate::portraits::Staged>,
        ),
    >,
) {
    let Some(mut b) = building else { return };
    let Ok((cam, cam_tf)) = cams.single() else { return };
    let far = !b.always_detailed && (cam.distance > IMPOSTER_DISTANCE || cam.focus.distance(b.center) > IMPOSTER_DISTANCE * 1.4);
    // World trees right around the house would hide it in close-up (not once it's seen from
    // outside, walls up).
    let trees_out = far || cam.distance > ROOF_DISTANCE;
    if b.far != Some(far) || *trees_shown != Some(trees_out) {
        b.far = Some(far);
        *trees_shown = Some(trees_out);
        let _ = &mut imposters;
        for (tf, mut vis) in &mut trees {
            let near = tf.translation().xz().distance(b.center.xz()) < 22.0;
            if near {
                *vis = if trees_out { Visibility::Inherited } else { Visibility::Hidden };
            }
        }
    }
    // Cutaway: walls of the viewed floor in the half of the house nearer the camera are cut down.
    let view = cam_tf.forward().as_vec3();
    let view = Vec3::new(view.x, 0.0, view.z).normalize_or_zero();
    // Zoomed out, the house is seen from outside: every floor, walls up, roof on.
    let exterior = cam.distance > ROOF_DISTANCE;
    let view_level = if exterior { b.top_level } else { b.view_level };
    for mut vis in &mut roofs {
        vis.set_if_neq(if exterior && !far { Visibility::Inherited } else { Visibility::Hidden });
    }
    let is_cut = |mid: Vec3, level: u8| !exterior && level == view_level && walls.cuts(mid, b.center, view);
    for (floor, mut vis) in &mut sims {
        vis.set_if_neq(if floor.0 <= view_level { Visibility::Inherited } else { Visibility::Hidden });
    }
    for (piece, wall_obj, mut vis, (car_out, in_hand, bike_away)) in &mut pieces {
        // (The household's car is away while someone's out in it; the guitar's in its player's
        // hands.)
        let show = !far && !car_out && !in_hand && !bike_away && piece.level <= view_level && !wall_obj.is_some_and(|w| is_cut(w.mid, piece.level));
        vis.set_if_neq(if show { Visibility::Inherited } else { Visibility::Hidden });
    }
    if far {
        return;
    }
    for (mut face, mut mesh, mut vis) in &mut faces {
        let cut = is_cut(face.mid, face.level);
        if cut != face.is_cut {
            face.is_cut = cut;
            match (&face.cut, cut) {
                (Some(h), true) => mesh.0 = h.clone(),
                (None, true) => *vis = Visibility::Hidden,
                _ => {
                    mesh.0 = face.full.clone();
                    *vis = Visibility::Inherited;
                }
            }
        }
    }
}

/// Lots near the camera shown with their real walls and furniture (the imposter keeps only its
/// painted ground and its roofs), as the game does around the camera.
#[derive(Resource, Default)]
pub struct NearbyLots {
    /// The next to be shown, while what it's drawn with is being read.
    coming: Option<(usize, Coming)>,
    spawned: HashMap<usize, Entity>,
}

/// A house of the town's put down on another lot of the same size (Edit Town's Place a House):
/// the same building, turned and raised to the new lot's place.
pub fn relocated(src: &LotBuildingBaked, from: &LotInfo, to: &LotInfo, to_index: usize) -> LotBuildingBaked {
    let dy = to.corner[1] - from.corner[1];
    let mut b = src.clone();
    b.lot = to_index as u32;
    for l in &mut b.levels {
        *l += dy;
    }
    for f in b.floors.iter_mut().chain(b.pool.iter_mut()) {
        if let Some(y) = &mut f.y {
            *y += dy;
        }
    }
    for w in &mut b.walls {
        if let Some(y) = &mut w.y {
            *y += dy;
        }
    }
    for t in b.foundation_top.iter_mut().chain(b.ground.iter_mut()) {
        *t += dy;
    }
    let (corner, rot) = (Vec3::from(to.corner), Quat::from_rotation_y(to.rotation));
    let turn = Quat::from_rotation_y(to.rotation - from.rotation);
    for o in &mut b.objects {
        let p = corner + rot * Vec3::new(o.local[0], 0.0, o.local[1]);
        o.position = [p.x, o.position[1] + dy, p.z];
        o.rotation = (turn * Quat::from_array(o.rotation)).normalize().to_array();
    }
    b
}

/// Edit Town's changes to the town (the town's story keeps them): houses put down on empty lots
/// stand there, and lots bulldozed stand empty. The world's data takes them (so everything
/// takes the lots as they are now, to move onto and build on), and the pictures and detailed
/// houses drawn for the lots as they were go.
pub fn bulldozed_lots(
    mut commands: Commands,
    story: Res<crate::story::TownStory>,
    mut world: ResMut<crate::loading::CurrentWorld>,
    mut nearby: ResMut<NearbyLots>,
    imposters: Query<(Entity, &crate::world::LotImposter)>,
    // (The world as this last left it, and each edited lot's state applied to it: a world loaded
    // afresh has none applied.)
    mut applied: Local<(usize, HashMap<u64, Option<u64>>, HashMap<u64, Option<String>>)>,
    (data, mut assets): (Res<crate::baked::Baked>, ResMut<ObjectAssets>),
    (mut meshes, mut images, mut mats): (ResMut<Assets<Mesh>>, ResMut<Assets<Image>>, ResMut<Assets<StandardMaterial>>),
) {
    if std::sync::Arc::as_ptr(&world.data) as usize != applied.0 {
        applied.1.clear();
        applied.2.clear();
    }
    // (Lots whose type was changed: renamed as what they are now.)
    let retyped: Vec<(u64, Option<String>)> = story.lot_types.iter().filter(|(l, k)| applied.2.get(*l) != Some(*k)).map(|(l, k)| (*l, k.clone())).collect();
    if !retyped.is_empty() {
        let mut w = (*world.data).clone();
        for (id, kind) in &retyped {
            if let Some(l) = w.lots.iter_mut().find(|l| l.id == *id) {
                crate::story::retype(l, kind.as_deref());
            }
            applied.2.insert(*id, kind.clone());
        }
        world.data = std::sync::Arc::new(w);
        applied.0 = std::sync::Arc::as_ptr(&world.data) as usize;
    }
    // Each lot edited: a copy of another lot's house on it, or else (bulldozed) nothing.
    let wanted: Vec<(u64, Option<u64>)> = story
        .placed
        .iter()
        .map(|(to, from)| (*to, Some(*from)))
        .chain(story.bulldozed.iter().filter(|l| !story.placed.contains_key(l)).map(|l| (*l, None)))
        .filter(|(l, w)| applied.1.get(l) != Some(w))
        .collect();
    if wanted.is_empty() {
        return;
    }
    let index = |id: u64| world.data.lots.iter().position(|l| l.id == id);
    // (Copies made from the town's houses as they stood before this round of changes.)
    let before = world.data.clone();
    let mut w = (*world.data).clone();
    let mut changed = Vec::new();
    let mut pictures = Vec::new();
    for (lot, from) in &wanted {
        let Some(to) = index(*lot) else { continue };
        match from.and_then(index) {
            Some(f) => {
                let Some(src) = before.buildings.get(&f).filter(|b| b.is_house()) else { continue };
                w.buildings.insert(to, relocated(src, &before.lots[f], &before.lots[to], to));
                pictures.push((to, f));
            }
            None => {
                w.buildings.remove(&to);
            }
        }
        changed.push(to);
        applied.1.insert(*lot, *from);
    }
    world.data = std::sync::Arc::new(w);
    applied.0 = std::sync::Arc::as_ptr(&world.data) as usize;
    // (The pictures and detailed houses drawn for the lots as they were go.)
    for (e, imp) in &imposters {
        if changed.contains(&imp.0) {
            commands.entity(e).try_despawn();
        }
    }
    for i in &changed {
        if let Some(e) = nearby.spawned.remove(i) {
            commands.entity(e).try_despawn();
        }
    }
    // (A house put down takes its picture with it: the roof the detailed house is drawn under,
    // and what's seen of it from afar.)
    let mut ctx = AssetCtx { baked: &data.0, meshes: &mut meshes, images: &mut images, materials: &mut mats };
    for (to, from) in pictures {
        let key = (s3pkg::types::MODL, 0x00B0_C507, before.lots[from].id);
        let parts = assets.model(&mut ctx, key);
        if parts.is_empty() {
            continue;
        }
        let l = &before.lots[to];
        let tf = Transform::from_translation(Vec3::from(l.corner)).with_rotation(Quat::from_rotation_y(l.rotation));
        let e = spawn_parts(&mut commands, &parts, tf);
        commands.entity(e).insert((crate::world::LotImposter(to), DespawnOnExit(crate::AppState::InGame)));
    }
}

/// Lots within this of the camera's focus are shown in full detail (further as the camera
/// draws back, so the street round the household's house is real too, not the game's low
/// pictures), and dropped again a little further out; the nearest so many at most.
const NEARBY_IN: f32 = 70.0;
const NEARBY_OUT: f32 = 95.0;
const NEARBY_MAX: usize = 16;

/// How far round the focus lots are shown in full detail, with the camera this far back.
fn nearby_radius(cam_distance: f32) -> (f32, f32) {
    let r = (NEARBY_IN + (cam_distance - 40.0).max(0.0) * 0.6).min(220.0);
    (r, r * NEARBY_OUT / NEARBY_IN)
}
/// Below this camera distance the active house's roof is taken off.
const ROOF_DISTANCE: f32 = 42.0;

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
/// A household played before's home as they left it: the lot's house (or, on a lot that had
/// none, nothing) with their building and painting done, the furniture they bought, and none
/// they sold. (`script` names a catalogue object's script, for doors and windows.)
pub fn dormant_building(world: &crate::loading::WorldInfo, lot: usize, game: &crate::save::SaveGame, script: impl Fn(Key) -> String) -> Option<LotBuildingBaked> {
    let l = world.lots.get(lot)?;
    let center = crate::home::lot_center(l);
    let _ = center;
    let mut b = world.buildings.get(&lot).filter(|b| b.is_house()).cloned().unwrap_or_else(|| deck_building(lot, l, &world.heightmap));
    for op in &game.paint {
        apply_paint(&mut b, op);
    }
    b.objects.retain(|o| !game.removed.iter().any(|r| r.objd == o.objd && Vec3::from(r.position).distance(Vec3::from(o.position)) < 0.1));
    // (Saved before the deck was raised: what was on it, lifted onto it.)
    let (deck_top, _) = deck_heights(l, &world.heightmap);
    let (dx0, dz0, dx1, dz1) = deck_tiles(l);
    let house = b.is_house();
    let lift = |p: [f32; 3]| -> [f32; 3] {
        if game.deck || house {
            return p;
        }
        let rot = Quat::from_rotation_y(l.rotation);
        let local = rot.inverse() * (Vec3::from(p) - Vec3::from(l.corner));
        let on = local.x >= dx0 as f32 && local.x <= dx1 as f32 && local.z >= dz0 as f32 && local.z <= dz1 as f32;
        if on { [p[0], p[1] + (deck_top - world.heightmap.sample(p[0], p[2])).max(0.0), p[2]] } else { p }
    };
    let (s, c) = l.rotation.sin_cos();
    // (On a lot the world left empty, the starter furniture they moved in with, less what they
    // sold.)
    if !world.buildings.get(&lot).is_some_and(|b| b.is_house()) {
        for (objd, p, q) in crate::home::starter_furniture(l, &world.heightmap) {
            if game.removed.iter().any(|r| r.objd == objd && Vec3::from(r.position).xz().distance(p.xz()) < 0.1) {
                continue;
            }
            let (dx, dz) = (p.x - l.corner[0], p.z - l.corner[2]);
            b.objects.push(s3bake::types::LotObjectBaked {
                objd,
                position: p.to_array(),
                rotation: q.to_array(),
                script: script(objd),
                level: 1,
                local: [dx * c - dz * s, dx * s + dz * c],
                design: None,
                gather: None,
            });
        }
    }
    for o in &game.bought {
        let p = lift(o.position);
        let (dx, dz) = (p[0] - l.corner[0], p[2] - l.corner[2]);
        let level = b.levels.iter().enumerate().skip(1).filter(|(_, y)| p[1] >= **y - 0.3).map(|(i, _)| i as u8).last().unwrap_or(0);
        b.objects.push(s3bake::types::LotObjectBaked {
            objd: o.objd,
            position: p,
            rotation: o.rotation,
            script: script(o.objd),
            level,
            local: [dx * c - dz * s, dx * s + dz * c],
            design: o.design_texture(),
            gather: None,
        });
    }
    Some(b)
}

/// How far a lot to be shown has got: what it's drawn with being read, then taken in.
enum Coming {
    Reading(bevy::tasks::Task<crate::objects::ReadAhead>),
    Read(crate::objects::ReadAhead),
}

/// The models a lot's furniture, fences and stairs are drawn with, and the textures of its
/// coverings and its furniture's designs, each once.
fn lot_assets(baked: &crate::baked::BakedData, b: &LotBuildingBaked) -> (HashSet<Key>, HashSet<Key>) {
    let placed = || b.objects.iter().filter(|o| !o.script.contains("Spawner") && !o.script.contains("Stairs"));
    let stairs = b.stairs.iter().flat_map(|s| [s.flight, s.start, s.side].into_iter().chain(s.rails.iter().flat_map(|r| [r.rail, r.start, r.post]))).flatten();
    let furniture = placed().filter_map(|o| baked.catalog_entry(&o.objd)).flat_map(|c| c.models.iter().copied());
    let models = furniture.chain(b.fences.iter().map(|f| f.model)).chain(stairs).collect();
    let textures = b.covers.iter().copied().chain(placed().filter_map(|o| o.design)).collect();
    (models, textures)
}

fn stream_nearby_lots(
    mut commands: Commands,
    mut nearby: ResMut<NearbyLots>,
    world: Res<crate::loading::CurrentWorld>,
    data: Res<crate::baked::Baked>,
    catalog: Res<Catalog>,
    mut assets: ResMut<ObjectAssets>,
    (mut meshes, mut images, mut mats): (ResMut<Assets<Mesh>>, ResMut<Assets<Image>>, ResMut<Assets<StandardMaterial>>),
    cams: Query<&SimsCamera>,
    active: Option<Res<ActiveBuilding>>,
    imposters: Query<(Entity, &LotImposter)>,
    mut layers: Query<(&ImposterLayer, &ChildOf, &mut Visibility)>,
    visited: Option<Res<crate::visit::VisitedLot>>,
    dormant: Res<crate::household::Dormant>,
) {
    let Ok(cam) = cams.single() else { return };
    let active_lot = active.as_ref().map(|a| a.lot);
    let visited_lot = visited.as_ref().map(|v| v.lot);
    let zoomed_in = cam.distance < IMPOSTER_DISTANCE;
    let (near_in, near_out) = nearby_radius(cam.distance);
    // (NEARBY_MAX=<n>: a test's own cap, to weigh what the detailed street costs.)
    let most = std::env::var("NEARBY_MAX").ok().and_then(|v| v.parse::<usize>().ok()).unwrap_or(NEARBY_MAX);
    let lot_center = |i: usize| crate::home::lot_center(&world.data.lots[i]);
    // Drop lots that went out of range (and the furthest, past the most there's room for).
    let mut by_distance: Vec<(usize, f32)> = nearby.spawned.keys().map(|&i| (i, lot_center(i).xz().distance(cam.focus.xz()))).collect();
    by_distance.sort_by(|a, b| a.1.total_cmp(&b.1));
    let gone: Vec<usize> = by_distance
        .iter()
        .enumerate()
        .filter(|(n, (i, d))| !zoomed_in || Some(*i) == active_lot || Some(*i) == visited_lot || *d > near_out || *n >= most)
        .map(|(_, (i, _))| *i)
        .collect();
    for i in gone {
        if let Some(e) = nearby.spawned.remove(&i) {
            commands.entity(e).try_despawn();
        }
    }
    // Bring in the nearest lot not yet shown (one per frame).
    if zoomed_in && nearby.spawned.len() < most {
        let coming = nearby.coming.as_ref().map(|c| c.0);
        // (The households played before's homes too, as they left them: on an empty lot, what
        // they built.)
        let next = world
            .data
            .buildings
            .keys()
            .copied()
            .chain(dormant.0.iter().filter(|d| !d.homeless).map(|d| d.lot_index))
            .filter(|i| *i < world.data.lots.len() && Some(*i) != active_lot && Some(*i) != visited_lot && !nearby.spawned.contains_key(i))
            .map(|i| (i, lot_center(i).xz().distance(cam.focus.xz())))
            .filter(|(_, d)| *d < near_in)
            // (One being read is seen through while it's in range, whichever's nearest by then.)
            .min_by(|a, b| (Some(a.0) != coming).cmp(&(Some(b.0) != coming)).then(a.1.total_cmp(&b.1)));
        if let Some((i, _)) = next {
            let mut ctx = AssetCtx { baked: &data.0, meshes: &mut meshes, images: &mut images, materials: &mut mats };
            let script = |k: Key| data.0.catalog_entry(&k).map(|c| c.script.clone()).unwrap_or_default();
            let left = || dormant.0.iter().find(|d| d.lot_index == i && !d.homeless).and_then(|d| dormant_building(&world.data, i, d, script));
            // What it's drawn with is read off the main thread first, its imposter standing till then.
            let ready = match nearby.coming.take().filter(|c| c.0 == i) {
                None => {
                    let left = left();
                    let (mut models, mut textures) = left.as_ref().or(world.data.buildings.get(&i)).map(|b| lot_assets(&data.0, b)).unwrap_or_default();
                    models.retain(|k| !assets.has_model(*k));
                    textures.retain(|k| assets.cached_texture(*k).is_none());
                    let none = models.is_empty() && textures.is_empty();
                    if !none {
                        let (baked, seen) = (data.0.clone(), assets.seen_textures());
                        let task = bevy::tasks::AsyncComputeTaskPool::get().spawn(async move { crate::objects::read_ahead(&baked, models, textures, seen) });
                        nearby.coming = Some((i, Coming::Reading(task)));
                    }
                    none
                }
                Some((_, Coming::Reading(mut task))) => {
                    let read = bevy::tasks::block_on(bevy::tasks::poll_once(&mut task));
                    nearby.coming = Some((i, read.map_or_else(|| Coming::Reading(task), Coming::Read)));
                    false
                }
                Some((_, Coming::Read(mut read))) => {
                    let all = assets.take_in(&mut ctx, &mut read);
                    if !all {
                        nearby.coming = Some((i, Coming::Read(read)));
                    }
                    all
                }
            };
            if ready {
                let root = commands.spawn((Transform::IDENTITY, Visibility::default(), DespawnOnExit(AppState::InGame))).id();
                if let Some(b) = left().as_ref().or(world.data.buildings.get(&i)) {
                    spawn_building(&mut commands, &mut assets, &mut ctx, &catalog, b, &world.data.lots[i], Some(root), false);
                }
                nearby.spawned.insert(i, root);
            }
        }
    }
    // Imposter layers: detailed lots keep their roofs (the active house loses its roof when
    // the camera comes in close). The pre-lit ground picture is never drawn: the terrain's own
    // pre-composited colour already has the lots' paint, and the picture is far darker.
    let lot_of: HashMap<Entity, usize> = imposters.iter().map(|(e, l)| (e, l.0)).collect();
    let active_far = active.as_ref().is_none_or(|a| a.far != Some(false));
    for (layer, parent, mut vis) in &mut layers {
        let Some(&lot) = lot_of.get(&parent.parent()) else { continue };
        let detailed = nearby.spawned.contains_key(&lot) || (Some(lot) == active_lot && !active_far) || Some(lot) == visited_lot;
        let show = (!detailed && layer.0 != LAYER_GROUND)
            || (layer.0 == LAYER_ROOF && ((Some(lot) != active_lot && Some(lot) != visited_lot) || cam.distance > ROOF_DISTANCE));
        vis.set_if_neq(if show { Visibility::Inherited } else { Visibility::Hidden });
    }
}
