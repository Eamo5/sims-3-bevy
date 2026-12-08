//! Data structures of the baked asset cache. Everything here is serialized with `postcard`.

use serde::{Deserialize, Serialize};

pub use s3formats::sim::{Clip, Rig};
pub use s3formats::world::{Heightmap, LotInfo};

/// Bump whenever any baked format changes; stale caches are rebuilt.
pub const BAKE_VERSION: u32 = 8;
/// Version of the Create-a-Sim meshes in `cas.pack` (bumped when `SkinMesh` changes; 14, the
/// hats).
pub const CAS_VERSION: u32 = 14;

/// Whether a hairstyle is one of the game's hats (hair with a hat on it: "afHairCowboyHatMed"),
/// as Create a Sim's Hats tab lists them apart from the hair.
pub fn is_hat(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.contains("hat") && !n.contains("hatless")
}

/// Texture-store type of a hat's own layer (the hat alone, over the hair it's worn with, which
/// takes the Sim's hair colour): `(T_HAT_LAYER, 0, the part's instance)`, listed in `hats.bin`;
/// with group 1, the hair and hat whole (the part's layer).
pub const T_HAT_LAYER: u32 = 0x0CA5_4A70;
/// The objects' models and textures (the global bake's, beside its packs' `BAKE_VERSION`): 1,
/// cut-outs drawn from bled copies of their textures; 2, the wardrobe in a fixed order; 3, the
/// packs' objects whose patches name their models without the pack's byte; 4, the board
/// breaker's boards' kinds (their material states); 5, a nectar maker's squished fruit; 6, its
/// animated texture's first frame.
pub const OBJECTS_VERSION: u32 = 7;
/// Version of `world.bin` alone, so world-only changes don't force a global rebake.
pub const WORLD_VERSION: u32 = 86;

/// A resource key `(type, group, instance)`.
pub type Key = (u32, u32, u64);

pub fn key_of(k: &s3pkg::ResourceKey) -> Key {
    (k.t, k.g, k.i)
}

pub fn rkey(k: Key) -> s3pkg::ResourceKey {
    s3pkg::ResourceKey::new(k.0, k.1, k.2)
}

/// One drawable mesh with its material, ready to upload.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct BakedPart {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
    /// Texture id (a file in the texture store), or none for untextured parts.
    pub texture: Option<Key>,
    /// 0 opaque, 1 alpha-tested, 2 alpha-blended.
    pub mode: u8,
    /// Pre-rendered (lot imposters): draw unlit.
    pub unlit: bool,
    /// Which part of a lot imposter this is (see `LAYER_*`); 0 for ordinary models.
    pub layer: u8,
    pub bmin: [f32; 3],
    pub bmax: [f32; 3],
    /// Its material's other states' textures (a toilet dirty, very dirty, clogged; see
    /// `s3formats::model::STATE_*`): drawn for the state, its own texture with the state's dirt
    /// over it (`composite_key`).
    #[serde(default)]
    pub states: Vec<(u32, Key)>,
    /// The dirt overlays those are drawn from (the bake's).
    #[serde(default)]
    pub overlays: Vec<Key>,
}

/// A texture drawn from another with an overlay over it (a dirty state's): its key in the
/// texture store.
pub fn composite_key(base: Key, overlay: Key) -> Key {
    (0x00B2_D882, 0x00D1_D700, base.2 ^ overlay.2.rotate_left(17))
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct BakedModel {
    pub parts: Vec<BakedPart>,
}

/// A catalog object (OBJD) with everything gameplay needs.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct CatalogEntry {
    pub objd: Key,
    pub name: String,
    /// Catalog price, or -1 when the object isn't sold in buy mode.
    pub price: i32,
    pub script: String,
    pub instance_name: String,
    pub models: Vec<Key>,
}

/// A skinned body mesh (CAS GEOM) with joints already mapped to rig bone indices.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct SkinMesh {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
    pub joints: Vec<[u16; 4]>,
    pub weights: Vec<[f32; 4]>,
    pub shader: u32,
    /// The mesh's own texture (eyes, lashes), if any.
    pub texture: Option<Key>,
    /// Body-shape morphs: position deltas per vertex for heavy, fit and thin (empty when the
    /// part has none).
    pub morphs: [Vec<[f32; 3]>; 3],
}

/// Index entry for a CAS part; meshes live in the CAS pack.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct CasPartInfo {
    pub key: Key,
    pub name: String,
    pub clothing_type: u32,
    pub age_gender: u32,
    pub category: u32,
    /// Whether meshes and a layer texture were baked for this part.
    pub baked: bool,
    /// Composited clothing/hair layer (RGBA with coverage in alpha).
    pub layer: Option<Key>,
}

/// A premade outfit (a career's uniform): its CAS parts, each with the layer its own design
/// makes (rendered from the outfit's presets).
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct OutfitInfo {
    pub name: String,
    pub parts: Vec<OutfitPartInfo>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct OutfitPartInfo {
    pub part: CasPartInfo,
    /// Only a layer, without meshes of its own (stockings, a burglar's mask).
    pub layer_only: bool,
    /// A hat's layer (coverage in alpha), drawn as it is over the hair it comes with (which
    /// takes the Sim's own hair colour).
    pub hat: Option<Key>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct CasPartMeshes {
    pub meshes: Vec<SkinMesh>,
}

/// Skin detail textures per age/gender and part (2 scalp, 4 face, 8 body), plus the tone ramp.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct ToneBaked {
    pub textures: Vec<(u32, u32, Key)>,
    /// Ramp colours from light to dark (linear 0..1 RGB).
    pub ramp: Vec<[f32; 3]>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct CasBaked {
    pub parts: Vec<CasPartInfo>,
    pub tone: ToneBaked,
    pub adult_rig: Option<Rig>,
    pub child_rig: Option<Rig>,
    pub toddler_rig: Option<Rig>,
    /// Babies have a skeleton of their own (the rig named after the baby body).
    pub baby_rig: Option<Rig>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct GlobalManifest {
    pub version: u32,
    pub install_root: String,
    pub catalog_entries: usize,
    pub models: usize,
    pub textures: usize,
    pub cas_parts: usize,
    pub clips: usize,
    #[serde(default)]
    pub cas_version: u32,
    #[serde(default)]
    pub objects_version: u32,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct LotBaked {
    pub info: LotInfo,
    pub display_name: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct InstanceBaked {
    pub model: Key,
    pub position: [f32; 3],
    pub rotation: [f32; 4],
    /// Lot index for lot imposters.
    pub lot: Option<u32>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct TreeBaked {
    pub position: [f32; 3],
    pub rotation: [f32; 4],
    pub scale: f32,
    pub kind: u64,
}

/// A SpeedTree species drawn from its billboard pictures.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct TreeKindBaked {
    /// SpeedTree resource instance (matches [`TreeBaked::kind`]).
    pub kind: u64,
    pub billboard: Key,
    /// Side views in the billboard atlas: uv rectangles [u0, v0, u1, v1] (for a tree's 360°
    /// billboard, its views all the way round, in the atlas's order; for shrubs and flowers,
    /// their leaf cards).
    pub views: Vec<[f32; 4]>,
    /// The view from above, of a 360° billboard.
    pub top: Option<[f32; 4]>,
    /// Whether `views` go all the way round the tree (a 360° billboard).
    pub round: bool,
    /// Width / height of the atlas texture.
    pub atlas_aspect: f32,
    pub height: f32,
    pub radius: f32,
    /// Its billboard's name (`treeBirchLarge_composite_billboards_d`): the species.
    pub name: String,
    /// What the tree's grown from up close (its SpeedTree parameters), its bark's and composite
    /// map's (leaves' and fronds') textures, and its outline from the billboard to fit it to
    /// (`spt::fit`).
    pub speedtree: Option<crate::spt::SpeedTree>,
    pub bark: Option<Key>,
    pub composite: Option<Key>,
    pub envelope: Vec<f32>,
    /// What the composite map's leaves are multiplied by to be as bright as the billboard's.
    pub leaf_tint: Option<[f32; 3]>,
}

/// One road / sidewalk / intersection mesh, already in world space.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct RoadPart {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    /// Base texture coordinates.
    pub uvs: Vec<[f32; 2]>,
    /// Overlay / opacity texture coordinates.
    pub uvs1: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
    pub base: Option<Key>,
    /// Tire tracks, crosswalks, curb corners: blended over the base by their alpha.
    pub overlay: Option<Key>,
    /// Edge fade (red channel) for sidewalks and dirt roads.
    pub opacity: Option<Key>,
}

/// A world-sized texture stitched from the per-sector maps: block-compressed mip chain.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct WorldMap {
    pub size: u32,
    pub mips: u32,
    /// true: BC3 (16-byte blocks), false: BC1.
    pub bc3: bool,
    pub data: Vec<u8>,
}

/// Lot imposter layers: the painted ground, the roofs, and everything else (walls, objects).
pub const LAYER_GROUND: u8 = 1;
pub const LAYER_ROOF: u8 = 2;
pub const LAYER_REST: u8 = 3;

/// Texture-store key of a lot's picture.
pub fn lot_thumbnail_key(lot_id: u64) -> Key {
    (0xD84E7FC6, 0, lot_id)
}

pub const ROOM_OUTSIDE: u8 = 0;
pub const ROOM_BATH: u8 = 1;
pub const ROOM_KITCHEN: u8 = 2;
pub const ROOM_BED: u8 = 3;
pub const ROOM_LIVING: u8 = 4;
pub const ROOM_PORCH: u8 = 5;

const fn txtc(g: u32, i: u64) -> Key {
    (0x033A1435, g, i)
}

/// Exterior wall styles (one is picked per lot).
pub const STYLE_EXTERIOR: [Key; 5] = [
    txtc(0x00D74299, 0x71B67700DCD90437), // Wall_Full_Siding
    txtc(0x00F0974C, 0xA9FC84C2F785667C), // Wall_Full_ShinglesShaker
    txtc(0x00F36FB7, 0x9B84A916F214B399), // Wall_Brick_Stretcher
    txtc(0x005DDCDB, 0x85E8AC046BB5C0F9), // Wall_Full_Stackstone
    txtc(0x00D268FC, 0xD4A569451BC53D37), // Wall_Structured_TimberPlanks
];
pub const STYLE_WALL_DADO: Key = txtc(0x0074783D, 0x711337AE3EE8A911);
pub const STYLE_WALL_MOULDING: Key = txtc(0x00C916CA, 0x0241D1C5E6BB47FC);
pub const STYLE_FOUNDATION: Key = txtc(0x0034D846, 0xD553F349EB51DA9C);
pub const STYLE_FLOOR_WOOD: Key = txtc(0x00D10E21, 0xE4D9401C5E2E03C1);
pub const STYLE_FLOOR_PARQUET: Key = txtc(0x0084FCE7, 0x2134A0DC5CF6E85A);
pub const STYLE_FLOOR_TERRACOTTA: Key = txtc(0x003274D4, 0xA4238A6F01598F18);
pub const STYLE_FLOOR_BATH: Key = txtc(0x00ED60C7, 0x75F11D379B9BE092);
pub const STYLE_FLOOR_CARPET: Key = txtc(0x0035D0BA, 0xEE7E52B9B0B42003);
pub const STYLE_FLOOR_DECK: Key = txtc(0x0049B5A2, 0xBBBB05A3610A7C7C);

pub const BUILD_STYLES: [Key; 14] = [
    STYLE_EXTERIOR[0],
    STYLE_EXTERIOR[1],
    STYLE_EXTERIOR[2],
    STYLE_EXTERIOR[3],
    STYLE_EXTERIOR[4],
    STYLE_WALL_DADO,
    STYLE_WALL_MOULDING,
    STYLE_FOUNDATION,
    STYLE_FLOOR_WOOD,
    STYLE_FLOOR_PARQUET,
    STYLE_FLOOR_TERRACOTTA,
    STYLE_FLOOR_BATH,
    STYLE_FLOOR_CARPET,
    STYLE_FLOOR_DECK,
];

/// A wall segment in lot-local tile coordinates, with the kind of room on each side
/// (left = the +normal side, normal = (-dz, dx) of a->b).
#[derive(Serialize, Deserialize, Clone, Copy, Debug)]
pub struct WallBaked {
    pub a: [f32; 2],
    pub b: [f32; 2],
    pub level: u8,
    pub left: u8,
    pub right: u8,
    /// The covering of the left and right side: an index into `LotBuildingBaked::covers`
    /// (`NO_COVER` = none, styled by room kind).
    pub cover: [u16; 2],
    /// Where it stands, when not on its storey's floor (a room on a foundation beside rooms
    /// without one).
    #[serde(default)]
    pub y: Option<f32>,
}

impl WallBaked {
    /// Its storey: a basement's (0, with its own height) or one from the ground floor (1) up.
    pub fn storey(&self) -> u8 {
        if self.level == 0 && self.y.is_some() { 0 } else { self.level.max(1) }
    }
}

pub const NO_COVER: u16 = u16::MAX;

/// Texture type of the lot's wall and floor coverings rendered at bake time.
pub const T_COVER: u32 = 0x7C0FE000;

/// Floor triangles of one tile (bit 0 = -Z, 1 = +X, 2 = +Z, 3 = -X triangle).
#[derive(Serialize, Deserialize, Clone, Copy, Debug)]
pub struct FloorBaked {
    pub level: u8,
    pub x: u16,
    pub z: u16,
    pub mask: u8,
    pub kind: u8,
    pub region: u16,
    /// Covering of each triangle (index into `LotBuildingBaked::covers`).
    pub cover: [u16; 4],
    /// Its height, when not its storey's (a room on a foundation beside rooms without one).
    #[serde(default)]
    pub y: Option<f32>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct LotObjectBaked {
    pub objd: Key,
    pub position: [f32; 3],
    pub rotation: [f32; 4],
    pub script: String,
    pub level: u8,
    /// Position in lot-local tile coordinates.
    pub local: [f32; 2],
    /// The design it was furnished in (its colours and patterns, drawn into the texture store),
    /// in place of the object's own composited texture.
    pub design: Option<Key>,
    /// A rabbit hole's gathering spot (its model's slot `0x31229A4C`, where the game's City Hall
    /// has its protests and celebrations): world x, z and the way it faces (x, z).
    #[serde(default)]
    pub gather: Option<[f32; 4]>,
}

/// Texture-store type of the designs the lots' furniture is in: `(T_LOT_DESIGN, 0, hash of
/// the design)`, shared by every object in the same design.
pub const T_LOT_DESIGN: u32 = 0x0DE5_1601;

/// A pre-built house: walls, floors and furniture of one lot.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct LotBuildingBaked {
    /// Index into `WorldBaked::lots`.
    pub lot: u32,
    pub width: u32,
    pub depth: u32,
    /// Floor height of each level (0 = ground under the foundation).
    pub levels: Vec<f32>,
    pub walls: Vec<WallBaked>,
    pub floors: Vec<FloorBaked>,
    /// Foundation outline edges (lot-local).
    pub foundation: Vec<([f32; 2], [f32; 2])>,
    /// How high each foundation edge comes up, where not all to the ground floor (a room on a
    /// foundation beside rooms without one).
    #[serde(default)]
    pub foundation_top: Vec<f32>,
    pub objects: Vec<LotObjectBaked>,
    /// Texture keys of the lot's wall and floor coverings.
    pub covers: Vec<Key>,
    /// The ground's height at each lot vertex (`[x][z]`, `(width+1) x (depth+1)`), for paving
    /// laid on it; empty for a flat lot.
    pub ground: Vec<f32>,
    /// The pool's floor tiles (with their coverings), and how far down its floor is below the
    /// ground (metres, negative).
    pub pool: Vec<FloorBaked>,
    pub pool_depth: f32,
    /// Fence and railing runs (and posts) about the lot.
    pub fences: Vec<FenceBaked>,
    /// The staircases, as the game builds them from their styles' pieces.
    #[serde(default)]
    pub stairs: Vec<StairBaked>,
    /// A basement's floor height: its walls and floors are storey 0, each at its own height
    /// (`y`), under the ground (the ground's paving is storey 0 too, with no height of its own).
    #[serde(default)]
    pub basement: Option<f32>,
    /// The lot's fountains (the game's buildable ones).
    #[serde(default)]
    pub fountains: Vec<FountainBaked>,
}

/// A fountain: its basin's tiles (lot-local), the heights of its floor, water and rim.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct FountainBaked {
    pub cells: Vec<(u16, u16)>,
    pub floor: f32,
    pub water: f32,
    pub rim: f32,
}

/// A staircase's lower level when it's below the ground (the record's -1), before the bake
/// puts it in a basement's storey.
pub const BELOW_GROUND: u8 = 255;

/// A staircase: the tiles it covers (lot-local, `min..max`), which way it climbs (`dir`: 0 −X,
/// 2 +Z, 4 +X, 6 −Z, as the game's ×45°), the levels it joins, and its style's piece models: a
/// flight (a tile's run of steps along +X, 0.75 m up, a tile wide), the first step, and the
/// side panel along a tile.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct StairBaked {
    pub style: Key,
    pub min: [u16; 2],
    pub max: [u16; 2],
    pub dir: u8,
    pub bottom: u8,
    pub top: u8,
    pub flight: Option<Key>,
    pub start: Option<Key>,
    pub side: Option<Key>,
    /// Its railings: which side (a point on it, lot-local) and the railing style's pieces.
    #[serde(default)]
    pub rails: Vec<StairRail>,
}

/// A staircase's railing on one side: a point of that side (lot-local), its style (CRAL), and
/// the style's pieces: a tile's sloped rail along +X, the short first one, and a post.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct StairRail {
    pub at: [f32; 2],
    pub style: Key,
    pub rail: Option<Key>,
    pub start: Option<Key>,
    pub post: Option<Key>,
}

impl StairBaked {
    /// The climb direction (lot-local).
    pub fn climb(&self) -> [f32; 2] {
        match self.dir & 7 {
            0 | 1 => [-1.0, 0.0],
            2 | 3 => [0.0, 1.0],
            4 | 5 => [1.0, 0.0],
            _ => [0.0, -1.0],
        }
    }

    /// How many tiles it runs, and how many wide.
    pub fn run_width(&self) -> (u16, u16) {
        let (dx, dz) = (self.max[0] - self.min[0], self.max[1] - self.min[1]);
        if self.climb()[0] != 0.0 { (dx, dz) } else { (dz, dx) }
    }
}

/// A run of fence from `a` to `b` (lot-local, a tile or a diagonal long), or a post (`a == b`),
/// on a level (0 = the ground), drawn with a model whose run lies along +X.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct FenceBaked {
    pub a: [f32; 2],
    pub b: [f32; 2],
    pub level: u8,
    pub model: Key,
}

impl LotBuildingBaked {
    /// Whether a point (lot-local, with its height) is down in the basement: well below the
    /// ground, over one of its floor tiles (not in a pool, as a pool's ladder is).
    pub fn in_basement(&self, local: [f32; 2], y: f32) -> bool {
        // (Well under the ground floor: a walk-out lower floor's is over the lot's own level. On
        // one of its tiles; or by a wall beside one at its floor's height, as its doors and
        // windows are (a wide one's origin half a tile out from the wall), not out in a garden
        // a storey over it.)
        if self.basement.is_none() || y >= self.levels.get(1).copied().unwrap_or(self.levels[0]) - 1.5 {
            return false;
        }
        let tile = |dx: f32, dz: f32| {
            let (x, z) = (local[0] + dx, local[1] + dz);
            (x >= 0.0 && z >= 0.0).then_some((x as u16, z as u16))
        };
        let own = tile(0.0, 0.0);
        let beside: Vec<(u16, u16)> = [(0.6, 0.0), (-0.6, 0.0), (0.0, 0.6), (0.0, -0.6)].iter().filter_map(|&(dx, dz)| tile(dx, dz)).collect();
        self.floors.iter().any(|f| {
            f.level == 0
                && f.y.is_some_and(|fy| {
                    let at = (f.x, f.z);
                    Some(at) == own || (beside.contains(&at) && (y - fy).abs() < 0.5)
                })
        })
    }

    /// The storey an object stands on: the basement's (0), else from the ground floor (1) up.
    pub fn object_storey(&self, o: &LotObjectBaked) -> u8 {
        if self.in_basement(o.local, o.position[1]) { 0 } else { o.level.max(1) }
    }

    /// A basement's tiles the ground over is left open for (to look into it): those whose dug
    /// triangles the ground floor covers (a whole tile, or a diagonal basement's half under a
    /// diagonal room's half), but for any beside a basement tile left shut (under the garden or
    /// the paving, or part of a tile), whose dug edge would show under a deck's or porch's edge.
    pub fn basement_open(&self) -> std::collections::HashSet<(u16, u16)> {
        let masks = |level: u8, dug: bool| {
            let mut m: std::collections::HashMap<(u16, u16), u8> = std::collections::HashMap::new();
            for f in self.floors.iter().filter(|f| f.level == level && (!dug || f.y.is_some())) {
                *m.entry((f.x, f.z)).or_default() |= f.mask;
            }
            m
        };
        let (over, below) = (masks(1, false), masks(0, true));
        let covered = |t: &(u16, u16), m: u8| m & !over.get(t).copied().unwrap_or(0) == 0;
        let shut = |x: i32, z: i32| x >= 0 && z >= 0 && below.get(&(x as u16, z as u16)).is_some_and(|m| !covered(&(x as u16, z as u16), *m));
        below
            .iter()
            .filter(|(t, m)| covered(t, **m))
            .map(|(t, _)| *t)
            .filter(|&(x, z)| ![(-1, 0), (1, 0), (0, -1), (0, 1)].iter().any(|(dx, dz)| shut(x as i32 + dx, z as i32 + dz)))
            .collect()
    }

    /// The triangles of a basement tile that are dug (a floor's mask; 0 for none).
    pub fn basement_mask(&self, x: u16, z: u16) -> u8 {
        self.floors.iter().filter(|f| f.level == 0 && f.y.is_some() && f.x == x && f.z == z).fold(0, |m, f| m | f.mask)
    }

    /// The lowest storey: the basement's, or the ground floor.
    pub fn lowest_storey(&self) -> u8 {
        if self.basement.is_some() { 0 } else { 1 }
    }

    /// The ground's height at a lot-local point (paving follows it), if the lot keeps one.
    pub fn ground_at(&self, x: f32, z: f32) -> Option<f32> {
        if self.ground.is_empty() {
            return None;
        }
        let (nx, nz) = (self.width as usize + 1, self.depth as usize + 1);
        let at = |x: usize, z: usize| self.ground.get(x.min(nx - 1) * nz + z.min(nz - 1)).copied();
        let (fx, fz) = (x.clamp(0.0, nx as f32 - 1.0), z.clamp(0.0, nz as f32 - 1.0));
        let (ix, iz) = (fx.floor() as usize, fz.floor() as usize);
        let (tx, tz) = (fx - fx.floor(), fz - fz.floor());
        let a = at(ix, iz)? + (at(ix + 1, iz)? - at(ix, iz)?) * tx;
        let b = at(ix, iz + 1)? + (at(ix + 1, iz + 1)? - at(ix, iz + 1)?) * tx;
        Some(a + (b - a) * tz)
    }

    /// Whether there's an actual house (walls), not just furniture on an open lot.
    pub fn is_house(&self) -> bool {
        !self.walls.is_empty()
    }

    /// A penthouse on top of a tower shell: its floors sit far above the lot's own wall levels.
    pub fn is_penthouse(&self) -> bool {
        let top = self.levels.len() as u8;
        self.objects.iter().filter(|o| o.level > top + 1).count() > 5
    }

    /// A house that comes with furniture (beds, fridge...), not an empty shell for sale.
    pub fn is_furnished(&self) -> bool {
        // Within reach by stairs (penthouses need elevators).
        let has = |k: &str| self.objects.iter().any(|o| o.level <= 4 && o.script.to_ascii_lowercase().contains(k));
        self.is_house() && !self.is_penthouse() && has(".beds.") && (has("fridge") || has("toilet"))
    }
}

#[derive(Serialize, Deserialize, Clone)]
pub struct WorldBaked {
    pub version: u32,
    pub name: String,
    pub heightmap: Heightmap,
    pub sea_level: f32,
    /// BC3 texture array: width, height, mip count, layer count, data (layer-major).
    pub layer_dims: (u32, u32, u32, u32),
    pub layer_data: Vec<u8>,
    /// Average linear colour of each paint layer.
    pub layer_avg: Vec<[f32; 3]>,
    /// LZ4-compressed RGBA8 blend weights: 4 array layers of `weights_size`² texels.
    pub weights_size: u32,
    pub weights_lz4: Vec<u8>,
    pub lots: Vec<LotBaked>,
    pub instances: Vec<InstanceBaked>,
    pub trees: Vec<TreeBaked>,
    pub roads: Vec<RoadPart>,
    /// The game's pre-composited terrain colour (roads, lots and shadows painted in), 1 texel per metre.
    pub overview: Option<WorldMap>,
    /// rgb: night-light glow, a: tree shadows; 1 texel per metre.
    pub lightmap: Option<WorldMap>,
    pub buildings: Vec<LotBuildingBaked>,
    pub tree_kinds: Vec<TreeKindBaked>,
    /// The road graph: roads as cubic beziers (four x/z control points), and the intersections
    /// joining them (x, z, angle).
    pub road_curves: Vec<[[f32; 2]; 4]>,
    pub road_intersections: Vec<[f32; 3]>,
    /// Ponds on lots (their basins already carved into `heightmap`).
    pub ponds: Vec<PondBaked>,
    /// World cells (x, z) the terrain leaves open: pools are let into the ground there.
    pub terrain_holes: Vec<[i32; 2]>,
}

/// A lot's water: the water height at each lot-grid vertex (`[x][z]`, `nx × nz`, the lot's
/// own axes), NaN where the ground is above it.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct PondBaked {
    pub lot: u32,
    pub nx: u32,
    pub nz: u32,
    pub water: Vec<f32>,
}
