//! Sims: identity, motives (needs), mood, and their bodies.


use bevy::prelude::*;
use rand::Rng;

use crate::PlayMode;
use crate::clock::SimDelta;

pub struct SimPlugin;

impl Plugin for SimPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SimAssets>()
            .add_systems(Startup, init_sim_assets)
            .add_systems(
                Update,
                (decay_motives, animate_bodies, update_plumbobs).run_if(in_state(PlayMode::Live)),
            );
    }
}

pub const MOTIVE_NAMES: [&str; 6] = ["Hunger", "Bladder", "Energy", "Social", "Hygiene", "Fun"];
pub const HUNGER: usize = 0;
pub const BLADDER: usize = 1;
pub const ENERGY: usize = 2;
pub const SOCIAL: usize = 3;
pub const HYGIENE: usize = 4;
pub const FUN: usize = 5;

/// How much a need falls in a game hour on its own, as the game's `Motives` tuning has it for
/// people: hunger, bladder and energy by the band they're in (each band's `Decay`, slowing as
/// they run low: a Sim very hungry hardly gets hungrier), social and hygiene steadily (the whole
/// range over 72 hours, 168 for a Loner, and 42), and fun only down to nothing (7 an hour, 10
/// for a child or the Childish: the game's `kAdultFunLossPerSimHour`).
pub fn natural_decay(i: usize, value: f32, age: Age, traits: &[crate::life::Trait]) -> f32 {
    use crate::life::Trait;
    let v = value.trunc();
    let little = age.is_little();
    match i {
        HUNGER => match v {
            v if v >= -35.0 => 11.25,
            v if v >= -60.0 => 8.0,
            _ if little => 1.6,
            _ => 0.7916667,
        },
        BLADDER => match v {
            v if v >= -60.0 => if age == Age::Elder { 16.0 } else { 13.333_34 },
            v if v >= -90.0 => 14.5,
            _ => 9.0,
        },
        ENERGY if little => if age == Age::Baby { 200.0 / 35.0 } else { 200.0 / 24.0 },
        ENERGY => match v {
            v if v >= 100.0 => 0.0,
            v if v >= -59.0 => 10.6,
            v if v > -100.0 => 6.333_333,
            _ => 0.0,
        },
        SOCIAL if little => match v {
            v if v >= -60.0 => 11.428_57,
            v if v >= -88.0 => 2.7,
            _ => 1.375,
        },
        SOCIAL => 200.0 / if traits.contains(&Trait::Loner) { 168.0 } else { 72.0 },
        HYGIENE => 200.0 / 42.0,
        FUN if v > 0.0 => if age.is_little() || age == Age::Child || traits.contains(&Trait::Childish) { 10.0 } else { 7.0 },
        _ => 0.0,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Age {
    Baby,
    Toddler,
    Child,
    Teen,
    YoungAdult,
    Adult,
    Elder,
}

impl Age {
    /// Babies and toddlers, who can't look after themselves.
    pub fn is_little(self) -> bool {
        matches!(self, Age::Baby | Age::Toddler)
    }
    /// Young adults, adults and elders.
    pub fn is_grown(self) -> bool {
        matches!(self, Age::YoungAdult | Age::Adult | Age::Elder)
    }
}

#[derive(Component, Clone)]
#[require(crate::nav::Floor, crate::life::Moodlets, crate::life::Mood)]
pub struct Sim {
    /// Stable identity (saves, relationships).
    pub id: u64,
    /// Clothes and hair picked in Create-a-Sim (empty: chosen from `look`).
    pub outfit: OutfitChoice,
    /// Seed for the CAS outfit, so a Sim always looks the same.
    pub look: u64,
    pub first: String,
    pub last: String,
    pub female: bool,
    pub age: Age,
    pub traits: Vec<crate::life::Trait>,
    pub skin: Color,
    pub hair: Color,
    /// Their eyebrows' colour when not their hair's (the game's `EyebrowsUseHairColor` off).
    pub brow_hair: Option<Color>,
    /// Eye colour (the iris's, as Create a Sim's colours are: about half-strength, doubled
    /// over the iris's own shading).
    pub eyes: Color,
    /// Which of the game's three voices they speak Simlish in (0..2).
    pub voice: u8,
    /// How high their voice is, 0 to 1 (the game's `VoicePitchModifier`: a half as they come).
    pub voice_pitch: f32,
    /// What's written of them (Create a Sim's biography).
    pub bio: String,
    pub top: Color,
    pub bottom: Color,
    /// Body shape: weight from thin (-1) to heavy (1), and fitness (0..1).
    pub weight: f32,
    pub fitness: f32,
    pub favorites: Favorites,
    /// Face shape: where they are on each of the game's face sliders (`FACE_SLIDERS`' pairs,
    /// -1 to 1); none, as their look has it.
    pub face: Vec<f32>,
    /// Their preset faces, one for each part of the face (head, eyes, nose, mouth: indices into
    /// the game's, `simbody::presets_of`); none, as their look has it.
    pub face_presets: Option<Vec<u16>>,
    /// Supernatural (the Supernatural pack's life states, and Late Night's vampires).
    pub occult: Option<Occult>,
}

/// A Sim's life state, other than human.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, serde::Serialize, serde::Deserialize)]
pub enum Occult {
    Vampire,
    Werewolf,
    Witch,
    Fairy,
    Zombie,
}

impl Occult {
    pub const ALL: [Occult; 5] = [Occult::Vampire, Occult::Werewolf, Occult::Witch, Occult::Fairy, Occult::Zombie];

    pub fn name(self) -> &'static str {
        match self {
            Occult::Vampire => "Vampire",
            Occult::Werewolf => "Werewolf",
            Occult::Witch => "Witch",
            Occult::Fairy => "Fairy",
            Occult::Zombie => "Zombie",
        }
    }

    pub fn from_name(n: &str) -> Option<Occult> {
        Occult::ALL.into_iter().find(|o| o.name().eq_ignore_ascii_case(n))
    }
}

/// What a Sim likes best, as Create a Sim has it: a food (a recipe's key), a music (one of
/// `FAVORITE_MUSIC`) and a colour (one of `FAVORITE_COLORS`).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Favorites {
    pub food: String,
    pub music: String,
    pub color: String,
}

pub use s3bake::gamedata::{FAVORITE_COLORS, FAVORITE_MUSIC};

/// The base game's recipes that can be favourites (those with a favourite's picture).
pub const FAVORITE_FOODS: [&str; 35] = [
    "MacAndCheese", "AutumnSalad", "BellagianWaffles", "PeanutButterAndJelly", "Pancakes", "Ratatouille", "HotDog", "TofuDog", "GrilledCheese",
    "FriedPeanutButterBanana", "GoopyCarbonara", "FishAndChips", "VegetarianFishAndChips", "Cookies", "Spaghetti", "SpaghettiWithVeggiSauce", "RollSushi",
    "VeggiRolls", "FruitParfait", "Cheesesteak", "CheeseTofuSteak", "StewSurprise", "Hamburger", "Veggieburger", "Cobbler", "KeyLimePie", "TriTipSteak",
    "TriTipTofuSteak", "GrilledSalmon", "VegetarianGrilledSalmon", "FrenchToast", "DimSum", "VegetarianDimSum", "LobsterThermador",
    "VegetarianLobsterThermador",
];

impl Favorites {
    pub fn random(rng: &mut impl Rng) -> Self {
        Self {
            food: FAVORITE_FOODS[rng.random_range(0..FAVORITE_FOODS.len())].to_string(),
            music: FAVORITE_MUSIC[rng.random_range(0..FAVORITE_MUSIC.len())].to_string(),
            color: FAVORITE_COLORS[rng.random_range(0..FAVORITE_COLORS.len())].to_string(),
        }
    }

    /// The same each time for a look (Sims from before favourites, and the town's).
    pub fn by_look(look: u64) -> Self {
        Self::random(&mut <rand::rngs::StdRng as rand::SeedableRng>::seed_from_u64(look ^ 0xFA70_0D5))
    }

    /// The game's picture of a favourite: `food`, `music` or `color`.
    pub fn icon(kind: &str, name: &str) -> String {
        format!("cas_favorites_{kind}_i_{}_r2", name.to_ascii_lowercase())
    }

    /// A music's name.
    pub fn music_name(m: &str) -> &'static str {
        match m {
            "classical" => "Classical",
            "custom" => "My Music",
            "electronica" => "Electronica",
            "indie" => "Indie",
            "kids" => "Kids",
            "latin" => "Latin",
            "pop" => "Pop",
            "rockabilly" => "Rockabilly",
            "roots" => "Roots",
            _ => "Soul",
        }
    }

    /// A colour's name.
    pub fn color_name(c: &str) -> &'static str {
        match c {
            "aqua" => "Aqua",
            "black" => "Black",
            "blue" => "Blue",
            "green" => "Green",
            "grey" => "Grey",
            "hotpink" => "Hot Pink",
            "irishgreen" => "Irish Green",
            "lilac" => "Lilac",
            "lime" => "Lime",
            "orange" => "Orange",
            "pink" => "Pink",
            "purple" => "Purple",
            "red" => "Red",
            "seafoam" => "Sea Foam",
            "spiceberry" => "Spiceberry",
            "spicebrown" => "Spice Brown",
            "turquoise" => "Turquoise",
            "violet" => "Violet",
            "white" => "White",
            _ => "Yellow",
        }
    }
}

/// CAS parts chosen for a Sim (baked part keys).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OutfitChoice {
    pub hair: Option<s3bake::Key>,
    pub top: Option<s3bake::Key>,
    pub bottom: Option<s3bake::Key>,
    pub full: Option<s3bake::Key>,
    pub shoes: Option<s3bake::Key>,
    /// Facial hair, glasses and make-up (`NONE`: chosen to go without).
    pub beard: Option<s3bake::Key>,
    pub glasses: Option<s3bake::Key>,
    pub lipstick: Option<s3bake::Key>,
    pub eyeshadow: Option<s3bake::Key>,
    pub eyeliner: Option<s3bake::Key>,
    pub blush: Option<s3bake::Key>,
    /// Their eyebrows, as chosen (none: as their look has it).
    pub brows: Option<s3bake::Key>,
    /// Jewellery (`simbody::ACCESSORY_TYPES`) as chosen (none: as their look has it).
    pub accessories: Option<Vec<s3bake::Key>>,
    /// Moles, freckles and age weathering (`simbody::DETAIL_TYPES`), as many as chosen.
    pub skin_details: Vec<s3bake::Key>,
    /// Body hair, one for each place it grows (`s3formats::sim::BODY_HAIR_TYPES`).
    pub body_hair: Vec<s3bake::Key>,
    /// The clothes chosen for their other outfits (in `OTHER_OUTFITS`' order).
    pub other: [Clothes; 5],
    /// The colourway chosen for a part (by its key: the game's preset; none, its own).
    pub designs: Vec<(s3bake::Key, u8)>,
    /// Styles made for parts in Create a Style.
    pub styles: Vec<crate::style::CustomStyle>,
}

/// Clothes chosen for one of a Sim's outfits (none chosen: as their look gives them).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Clothes {
    pub top: Option<s3bake::Key>,
    pub bottom: Option<s3bake::Key>,
    pub full: Option<s3bake::Key>,
    pub shoes: Option<s3bake::Key>,
}

/// The outfits besides their everyday clothes that can be chosen, as the game's Create a Sim
/// has them.
pub const OTHER_OUTFITS: [crate::simbody::OutfitKind; 5] = [
    crate::simbody::OutfitKind::Formal,
    crate::simbody::OutfitKind::Sleepwear,
    crate::simbody::OutfitKind::Athletic,
    crate::simbody::OutfitKind::Swimwear,
    crate::simbody::OutfitKind::Outerwear,
];

impl OutfitChoice {
    /// A face choice of nothing at all.
    pub const NONE: s3bake::Key = (0, 0, 0);

    /// The clothes chosen for an outfit.
    pub fn clothes(&self, kind: crate::simbody::OutfitKind) -> Clothes {
        match OTHER_OUTFITS.iter().position(|k| *k == kind) {
            Some(i) => self.other[i],
            None => Clothes { top: self.top, bottom: self.bottom, full: self.full, shoes: self.shoes },
        }
    }

    /// Chooses a piece of clothing for an outfit (a top or bottom in place of an all-in-one,
    /// and the other way round).
    pub fn wear(&mut self, kind: crate::simbody::OutfitKind, t: u32, key: s3bake::Key) {
        use s3formats::sim::{CT_BODY, CT_BOTTOM, CT_SHOES, CT_TOP};
        let mut c = self.clothes(kind);
        match t {
            CT_TOP => {
                c.top = Some(key);
                c.full = None;
            }
            CT_BOTTOM => {
                c.bottom = Some(key);
                c.full = None;
            }
            CT_BODY => {
                c.full = Some(key);
                c.top = None;
                c.bottom = None;
            }
            CT_SHOES => c.shoes = Some(key),
            _ => return,
        }
        match OTHER_OUTFITS.iter().position(|k| *k == kind) {
            Some(i) => self.other[i] = c,
            None => {
                self.top = c.top;
                self.bottom = c.bottom;
                self.full = c.full;
                self.shoes = c.shoes;
            }
        }
    }
}

/// How many semitones a voice goes up or down at the pitch slider's ends (ours: the game's sound
/// events keep their range).
const VOICE_SEMITONES: f32 = 3.0;

impl Sim {
    pub fn full_name(&self) -> String {
        format!("{} {}", self.first, self.last)
    }

    /// How fast their voice's lines play, for its pitch (1 in the middle).
    pub fn voice_speed(&self) -> f32 {
        2f32.powf((self.voice_pitch.clamp(0.0, 1.0) - 0.5) * 2.0 * VOICE_SEMITONES / 12.0)
    }
}

/// Needs in the range -100 (desperate) to 100 (fully satisfied).
#[derive(Component, Clone)]
pub struct Motives(pub [f32; 6]);

impl Default for Motives {
    fn default() -> Self {
        Self([70.0, 60.0, 80.0, 50.0, 70.0, 50.0])
    }
}

impl Motives {
    pub fn add(&mut self, i: usize, v: f32) {
        self.0[i] = (self.0[i] + v).clamp(-100.0, 100.0);
    }

    /// Overall mood from -100 to 100.
    pub fn mood(&self) -> f32 {
        let weights = [1.3, 1.1, 1.2, 0.8, 0.8, 0.9];
        let mut s = 0.0;
        let mut w = 0.0;
        for i in 0..6 {
            // Low motives drag mood down more than high ones lift it.
            let v = self.0[i];
            let v = if v < 0.0 { v * 1.5 } else { v };
            s += v * weights[i];
            w += weights[i];
        }
        (s / w).clamp(-100.0, 100.0)
    }

    pub fn lowest(&self) -> (usize, f32) {
        let mut best = (0, f32::MAX);
        for i in 0..6 {
            if self.0[i] < best.1 {
                best = (i, self.0[i]);
            }
        }
        best
    }
}

/// Multipliers applied to the normal decay (e.g. sleeping slows hunger).
#[derive(Component, Clone, Copy)]
pub struct DecayScale(pub [f32; 6]);

impl Default for DecayScale {
    fn default() -> Self {
        Self([1.0; 6])
    }
}

#[derive(Component)]
pub struct HouseholdMember;

#[derive(Component)]
pub struct Selected;

pub use crate::social::Relationships;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Pose {
    #[default]
    Stand,
    Walk,
    Sit,
    Lie,
    Use,
    Talk,
    Dance,
    Exercise,
}

/// Current animation state of a sim.
#[derive(Component, Default)]
pub struct SimAnim {
    pub pose: Pose,
    pub phase: f32,
    /// Height offset used for sitting / lying on furniture.
    pub seat_height: f32,
}

/// Handles to the stand-in body parts (used when no CAS body could be built).
#[derive(Component)]
pub struct SimBody {
    pub root: Entity,
    pub torso: Entity,
    pub head: Entity,
    pub legs: [Entity; 2],
    pub arms: [Entity; 2],
}

/// The plumbob floating above the sim.
#[derive(Component)]
pub struct PlumbobRef(pub Entity);

/// A Sim out of sight in something (a treehouse) whose plumbob floats over it there instead
/// (the game's plumbob slots), shown though they're hidden.
#[derive(Component, Clone, Copy)]
pub struct PlumbobOver(pub Vec3);

#[derive(Component)]
struct PlumbobTint {
    from: Color,
    target: Color,
    elapsed: f32,
}

impl Default for PlumbobTint {
    fn default() -> Self {
        let green = plumbob_color(0.0);
        Self { from: green, target: green, elapsed: 0.5 }
    }
}

impl PlumbobTint {
    fn color(&self) -> Color {
        self.from.mix(&self.target, (self.elapsed / 0.5).clamp(0.0, 1.0))
    }

    fn update(&mut self, target: Color, seconds: f32) -> Color {
        if self.target != target {
            self.from = self.color();
            self.target = target;
            self.elapsed = 0.0;
        }
        self.elapsed = (self.elapsed + seconds.max(0.0)).min(0.5);
        self.color()
    }
}

#[derive(Resource, Default)]
pub struct SimAssets {
    pub limb: Handle<Mesh>,
    pub torso: Handle<Mesh>,
    pub head: Handle<Mesh>,
    pub hair: Handle<Mesh>,
    pub plumbob: Handle<Mesh>,
    pub plumbob_mat: Handle<StandardMaterial>,
}

fn octahedron() -> Mesh {
    use bevy::asset::RenderAssetUsages;
    use bevy::mesh::{Indices, PrimitiveTopology};
    let v = [
        Vec3::new(0.0, 1.0, 0.0),
        Vec3::new(1.0, 0.0, 0.0),
        Vec3::new(0.0, 0.0, 1.0),
        Vec3::new(-1.0, 0.0, 0.0),
        Vec3::new(0.0, 0.0, -1.0),
        Vec3::new(0.0, -1.0, 0.0),
    ];
    let faces = [[0, 2, 1], [0, 3, 2], [0, 4, 3], [0, 1, 4], [5, 1, 2], [5, 2, 3], [5, 3, 4], [5, 4, 1]];
    let mut pos = Vec::new();
    let mut nrm = Vec::new();
    for f in faces {
        let (a, b, c) = (v[f[0]] * Vec3::new(0.5, 1.0, 0.5), v[f[1]] * Vec3::new(0.5, 1.0, 0.5), v[f[2]] * Vec3::new(0.5, 1.0, 0.5));
        let n = (b - a).cross(c - a).normalize();
        for p in [a, b, c] {
            pos.push(p.to_array());
            nrm.push(n.to_array());
        }
    }
    let n = pos.len() as u32;
    let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD);
    m.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nrm);
    m.insert_indices(Indices::U32((0..n).collect()));
    m
}

fn init_sim_assets(
    mut a: ResMut<SimAssets>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    a.limb = meshes.add(Capsule3d::new(0.065, 0.34));
    a.torso = meshes.add(Capsule3d::new(0.17, 0.32));
    a.head = meshes.add(Sphere::new(0.13).mesh().uv(24, 16));
    a.hair = meshes.add(Sphere::new(0.14).mesh().uv(24, 16));
    a.plumbob = meshes.add(octahedron());
    a.plumbob_mat = mats.add(StandardMaterial {
        base_color: Color::srgb(0.2, 0.95, 0.2),
        emissive: LinearRgba::rgb(0.1, 0.8, 0.1),
        ..default()
    });
}

const FIRST_F: [&str; 16] = [
    "Bella", "Cassandra", "Nina", "Ursula", "Jocasta", "Pauline", "Holly", "Agnes", "Molly", "Darcy", "Tori",
    "Iris", "Hana", "Nancy", "Gretchen", "Mia",
];
const FIRST_M: [&str; 16] = [
    "Mortimer", "Gunther", "Ethan", "Hank", "Jared", "Darren", "Nick", "Tony", "Malcolm", "Geoffrey", "Bill",
    "Vlad", "Mike", "Parker", "Elvis", "Jamie",
];
const LAST: [&str; 12] = [
    "Goth", "Landgraab", "Alto", "Bunch", "Keaton", "Frio", "Hart", "Wolff", "Steel", "Andrews", "Clavell", "Kennedy",
];
pub const SKINS: [(f32, f32, f32); 5] = [(0.96, 0.80, 0.69), (0.87, 0.68, 0.53), (0.72, 0.53, 0.38), (0.55, 0.38, 0.26), (0.38, 0.26, 0.18)];
/// Hair colours, as Create-a-Sim offers them: black, dark brown, brown, blonde, red and grey.
pub const HAIRS: [(f32, f32, f32); 6] = [(0.08, 0.06, 0.05), (0.30, 0.18, 0.08), (0.55, 0.35, 0.15), (0.85, 0.70, 0.40), (0.60, 0.20, 0.10), (0.55, 0.55, 0.55)];

/// Create a Sim's eye colours (the eye colour part's presets): hazel, blue, olive, green, brown,
/// amber, grey and violet.
pub const EYES: [(f32, f32, f32); 8] = [
    (0.5647, 0.5098, 0.4392),
    (0.4902, 0.5490, 0.6471),
    (0.5255, 0.5137, 0.3098),
    (0.4275, 0.5059, 0.4667),
    (0.5882, 0.4118, 0.3333),
    (0.6275, 0.5098, 0.3333),
    (0.5490, 0.5490, 0.5490),
    (0.5373, 0.4353, 0.5333),
];

/// An eye colour from the presets, by a Sim's look (for Sims made before eye colours).
pub fn eyes_by_look(look: u64) -> Color {
    // (The look's bits mixed, so a family's looks don't all land on one colour.)
    let h = (look ^ 0xE7E5_C010).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    let (r, g, b) = EYES[((h >> 32) % EYES.len() as u64) as usize];
    Color::srgb(r, g, b)
}

/// A woman's or a man's first name.
pub fn random_given_name(rng: &mut impl Rng, female: bool) -> String {
    let names: &[&str] = if female { &FIRST_F } else { &FIRST_M };
    names[rng.random_range(0..names.len())].to_string()
}

/// A first name, a girl's or a boy's as a coin falls (the game's `GetRandomGivenName`).
pub fn random_first_name(rng: &mut impl Rng) -> String {
    let names: &[&str] = if rng.random_bool(0.5) { &FIRST_F } else { &FIRST_M };
    names[rng.random_range(0..names.len())].to_string()
}

pub fn random_sim(rng: &mut impl Rng, last: &str, female: Option<bool>, age: Age) -> Sim {
    let female = female.unwrap_or_else(|| rng.random_bool(0.5));
    let first = if female { FIRST_F[rng.random_range(0..FIRST_F.len())] } else { FIRST_M[rng.random_range(0..FIRST_M.len())] };
    let (sr, sg, sb) = SKINS[rng.random_range(0..SKINS.len())];
    let (hr, hg, hb) = HAIRS[rng.random_range(0..HAIRS.len())];
    let hue = rng.random_range(0.0..360.0);
    Sim {
        id: rng.random(),
        outfit: OutfitChoice::default(),
        look: rng.random(),
        first: first.to_string(),
        last: last.to_string(),
        female,
        age,
        traits: crate::life::random_traits(rng, age),
        favorites: Favorites::random(rng),
        face: Vec::new(),
        face_presets: None,
        occult: None,
        skin: Color::srgb(sr, sg, sb),
        hair: Color::srgb(hr, hg, hb),
        brow_hair: None,
        top: Color::hsl(hue, 0.55, 0.5),
        bottom: Color::hsl((hue + 180.0) % 360.0, 0.3, 0.3),
        // Most Sims are of middling build; a few are thin, heavy or very fit.
        weight: if age.is_little() { 0.0 } else { ((rng.random_range(-1.0f32..1.0) + rng.random_range(-1.0f32..1.0)) * 0.45).clamp(-1.0, 1.0) },
        fitness: if age.is_little() { 0.0 } else { (rng.random_range(0.0f32..1.0) * rng.random_range(0.0f32..1.0)).min(1.0) },
        eyes: {
            let (r, g, b) = EYES[rng.random_range(0..EYES.len())];
            Color::srgb(r, g, b)
        },
        voice: rng.random_range(0..3),
        voice_pitch: 0.5,
        bio: String::new(),
    }
}

pub fn random_last_name(rng: &mut impl Rng) -> String {
    LAST[rng.random_range(0..LAST.len())].to_string()
}

/// Asset stores needed to spawn a sim body.
pub struct SimSpawnCtx<'a> {
    pub assets: &'a SimAssets,
    pub render: crate::simbody::SimRenderCtx<'a>,
}

/// Spawns a sim: a real CAS body when `model` is given, otherwise the stand-in body.
pub fn spawn_sim_full(
    commands: &mut Commands,
    ctx: &mut SimSpawnCtx,
    sim: Sim,
    pos: Vec3,
    model: Option<crate::simbody::SimModelCpu>,
) -> Entity {
    let Some(model) = model else {
        return spawn_sim(commands, ctx.assets, ctx.render.mats, sim, pos);
    };
    let scale = if sim.age == Age::Child { 1.0 } else { 1.0 };
    let entity = commands
        .spawn((
            Transform::from_translation(pos).with_scale(Vec3::splat(scale)),
            Visibility::default(),
            sim,
            Motives::default(),
            DecayScale::default(),
            Relationships::default(),
            SimAnim::default(),
            crate::anim::ClipPlayer::default(),
        ))
        .id();
    crate::simbody::spawn_sim_model(commands, entity, model, &mut ctx.render);
    let plumbob = commands
        .spawn((
            Mesh3d(ctx.assets.plumbob.clone()),
            PlumbobTint::default(),
            MeshMaterial3d(ctx.render.mats.add(StandardMaterial {
                base_color: Color::srgb(0.2, 0.95, 0.2),
                emissive: LinearRgba::rgb(0.1, 0.9, 0.1),
                ..default()
            })),
            Transform::from_xyz(0.0, 2.15, 0.0).with_scale(Vec3::splat(0.22)),
            Visibility::Hidden,
            // (The game's plumbob casts no shadow.)
            bevy::light::NotShadowCaster,
        ))
        .id();
    commands.entity(entity).add_child(plumbob).insert(PlumbobRef(plumbob));
    entity
}

/// One of the household again, from a `World` (back from the dead, restored as a ghost): all a
/// member has (a mind of their own, their plumbob), their body made as for a birthday.
pub fn spawn_member(w: &mut World, sim: Sim, pos: Vec3) -> Entity {
    let mesh = w.resource::<SimAssets>().plumbob.clone();
    let mat = w.resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial {
        base_color: Color::srgb(0.2, 0.95, 0.2),
        emissive: LinearRgba::rgb(0.1, 0.9, 0.1),
        ..default()
    });
    let plumbob = w
        .spawn((
            Mesh3d(mesh),
            PlumbobTint::default(),
            MeshMaterial3d(mat),
            Transform::from_xyz(0.0, 2.15, 0.0).with_scale(Vec3::splat(0.22)),
            Visibility::Hidden,
            bevy::light::NotShadowCaster,
        ))
        .id();
    let e = w
        .spawn((
            Transform::from_translation(pos),
            Visibility::default(),
            sim,
            Motives::default(),
            DecayScale::default(),
            Relationships::default(),
            SimAnim::default(),
            crate::anim::ClipPlayer::default(),
            crate::aging::NeedsNewBody,
            crate::nav::Floor(1),
            (
                crate::interact::ActionQueue::default(),
                crate::interact::AutonomyTimer(2.0),
                crate::interact::Skills::default(),
                HouseholdMember,
                crate::aging::Aging::default(),
                PlumbobRef(plumbob),
                DespawnOnExit(crate::AppState::InGame),
            ),
        ))
        .id();
    w.entity_mut(e).add_child(plumbob);
    e
}
/// Spawns a sim with a simple articulated body at `pos`.
pub fn spawn_sim(
    commands: &mut Commands,
    assets: &SimAssets,
    mats: &mut Assets<StandardMaterial>,
    sim: Sim,
    pos: Vec3,
) -> Entity {
    let scale = match sim.age {
        Age::Baby => 0.3,
        Age::Toddler => 0.45,
        Age::Child => 0.65,
        Age::Teen => 0.95,
        Age::Elder => 0.96,
        _ => 1.0,
    };
    let skin = mats.add(StandardMaterial { base_color: sim.skin, perceptual_roughness: 0.6, ..default() });
    let hair = mats.add(StandardMaterial { base_color: sim.hair, perceptual_roughness: 0.8, ..default() });
    let top = mats.add(StandardMaterial { base_color: sim.top, perceptual_roughness: 0.85, ..default() });
    let bottom = mats.add(StandardMaterial { base_color: sim.bottom, perceptual_roughness: 0.85, ..default() });
    let female = sim.female;

    let entity = commands
        .spawn((
            Transform::from_translation(pos),
            Visibility::default(),
            sim,
            Motives::default(),
            DecayScale::default(),
            Relationships::default(),
            SimAnim::default(),
        ))
        .id();

    let root = commands.spawn((Transform::from_scale(Vec3::splat(scale)), Visibility::default())).id();
    let torso = commands
        .spawn((
            Mesh3d(assets.torso.clone()),
            MeshMaterial3d(top.clone()),
            Transform::from_xyz(0.0, 1.12, 0.0).with_scale(if female { Vec3::new(0.88, 1.0, 0.8) } else { Vec3::new(1.0, 1.0, 0.82) }),
        ))
        .id();
    let head = commands
        .spawn((Mesh3d(assets.head.clone()), MeshMaterial3d(skin.clone()), Transform::from_xyz(0.0, 1.62, 0.0)))
        .with_children(|h| {
            let hair_tf = if female {
                Transform::from_xyz(0.0, 0.0, -0.035).with_scale(Vec3::new(1.05, 1.15, 1.1))
            } else {
                Transform::from_xyz(0.0, 0.035, -0.02).with_scale(Vec3::new(1.02, 0.85, 1.02))
            };
            h.spawn((Mesh3d(assets.hair.clone()), MeshMaterial3d(hair.clone()), hair_tf));
        })
        .id();
    let mut limb = |x: f32, y: f32, len_scale: f32, mat: &Handle<StandardMaterial>| {
        // A pivot at the joint with the limb hanging below it.
        let pivot = commands.spawn((Transform::from_xyz(x, y, 0.0), Visibility::default())).id();
        let l = commands
            .spawn((
                Mesh3d(assets.limb.clone()),
                MeshMaterial3d(mat.clone()),
                Transform::from_xyz(0.0, -0.24 * len_scale, 0.0).with_scale(Vec3::new(1.0, len_scale, 1.0)),
            ))
            .id();
        commands.entity(pivot).add_child(l);
        pivot
    };
    let legs = [limb(-0.09, 0.86, 1.65, &bottom), limb(0.09, 0.86, 1.65, &bottom)];
    let arms = [limb(-0.22, 1.40, 1.25, &top), limb(0.22, 1.40, 1.25, &top)];
    let plumbob = commands
        .spawn((
            Mesh3d(assets.plumbob.clone()),
            PlumbobTint::default(),
            MeshMaterial3d(mats.add(StandardMaterial {
                base_color: Color::srgb(0.2, 0.95, 0.2),
                emissive: LinearRgba::rgb(0.1, 0.9, 0.1),
                ..default()
            })),
            Transform::from_xyz(0.0, 2.15, 0.0).with_scale(Vec3::splat(0.22)),
            Visibility::Hidden,
            // (The game's plumbob casts no shadow.)
            bevy::light::NotShadowCaster,
        ))
        .id();
    commands.entity(root).add_children(&[torso, head, legs[0], legs[1], arms[0], arms[1]]);
    commands.entity(entity).add_children(&[root, plumbob]);
    commands.entity(entity).insert((SimBody { root, torso, head, legs, arms }, PlumbobRef(plumbob)));
    entity
}

#[allow(clippy::type_complexity)]
fn decay_motives(
    delta: Res<SimDelta>,
    // (Sims at home elsewhere in town live off stage: they come over as they were.)
    mut q: Query<
        (&mut Motives, &DecayScale, &Sim, Option<&crate::wishes::Wishes>, Has<crate::careers::AtWork>, Has<crate::rabbitholes::AtRabbitHole>, Option<&crate::careers::Job>, Option<&crate::life::Moodlets>),
        Without<crate::interact::OffLot>,
    >,
) {
    let hours = delta.0 / 60.0;
    // (The testing cheats' "Toggle Motive Decay": as they are.)
    if hours <= 0.0 || crate::cheats::no_decay() {
        return;
    }
    for (mut m, scale, sim, wishes, at_work, away, job, moodlets) in &mut q {
        // Stuffed: hunger full, and no hungrier while it lasts (the game's `BuffStuffed` freezes
        // its decay at the ideal).
        let stuffed = moodlets.is_some_and(|ml| ml.has(crate::life::MoodletKind::Stuffed));
        if stuffed {
            m.0[HUNGER] = 100.0;
        }
        // Steel Bladder keeps this need satisfied, including when restored from a save
        // with a low bladder value or when the Sim is away at work.
        if crate::wishes::has(wishes, "SteelBladder") {
            m.0[BLADDER] = 100.0;
        }
        for i in 0..6 {
            // (At work, school or out in town, lunch and the bathrooms are there: what the place
            // does to their hunger and bladder is its own.)
            if (at_work || away) && (i == HUNGER || i == BLADDER) || stuffed && i == HUNGER {
                continue;
            }
            let mut d = -natural_decay(i, m.0[i], sim.age, &sim.traits) * scale.0[i] * crate::life::decay_rate(&sim.traits, i) * crate::wishes::reward_decay(wishes, i) * hours;
            // (Fun falls no further than nothing.)
            if i == FUN && m.0[i] > 0.0 {
                d = d.max(-m.0[i]);
            }
            // (At work, the job's own: the worse of it and the day's, or the job's past nothing;
            // never for a Workaholic, and not while taking it easy.)
            if i == FUN
                && at_work
                && let Some(job) = job
                && !matches!(job.tone, crate::careers::WorkTone::TakeItEasy | crate::careers::WorkTone::PlayGolf)
            {
                let stress = job.career().fun_per_hour * hours;
                d = if sim.traits.contains(&crate::life::Trait::Workaholic) { stress.max(0.0) } else if d < 0.0 && stress <= 0.0 { d.min(stress) } else { stress };
            }
            m.add(i, d);
        }
    }
}

#[cfg(test)]
mod reward_motive_tests {
    use super::*;

    #[test]
    fn needs_fall_as_the_games_motives_tuning_has_it() {
        // (Hunger slows as it runs low; fun goes no lower than nothing.)
        assert_eq!(natural_decay(HUNGER, 80.0, Age::Adult, &[]), 11.25);
        assert_eq!(natural_decay(HUNGER, -50.0, Age::Adult, &[]), 8.0);
        assert!(natural_decay(HUNGER, -90.0, Age::Adult, &[]) < 1.0);
        assert_eq!(natural_decay(FUN, -20.0, Age::Adult, &[]), 0.0);
        assert_eq!(natural_decay(FUN, 20.0, Age::Child, &[]), 10.0);
        assert!(natural_decay(SOCIAL, 0.0, Age::Adult, &[crate::life::Trait::Loner]) < natural_decay(SOCIAL, 0.0, Age::Adult, &[]));
        assert!((natural_decay(HYGIENE, 0.0, Age::Adult, &[]) * 42.0 - 200.0).abs() < 1e-3);
    }

    #[test]
    fn lifetime_rewards_apply_to_normal_decay_and_restored_low_needs() {
        let mut app = App::new();
        app.insert_resource(SimDelta(60.0)).add_systems(Update, decay_motives);
        let mut sim = random_sim(&mut rand::thread_rng(), "Test", Some(false), Age::Adult);
        sim.traits.clear();
        let plain = app.world_mut().spawn((sim.clone(), Motives([50.0; 6]), DecayScale::default())).id();
        let rewarded = app.world_mut().spawn((sim, Motives([50.0; 6]), DecayScale::default(),
            crate::wishes::Wishes::restored(0, vec!["SteelBladder".into(), "PermaClean".into(), "HardlyHungry".into()], 0.0))).id();
        app.update();
        let normal = &app.world().get::<Motives>(plain).unwrap().0;
        let rewards = &app.world().get::<Motives>(rewarded).unwrap().0;
        for i in 0..6 {
            let decay = -natural_decay(i, 50.0, Age::Adult, &[]);
            assert!((normal[i] - (50.0 + decay)).abs() < 1e-3, "motive {i}");
            let expected = match i {
                BLADDER => 100.0,
                HYGIENE => 50.0 + decay * 0.25,
                HUNGER => 50.0 + decay * 0.25,
                _ => normal[i],
            };
            assert!((rewards[i] - expected).abs() < 1e-3, "motive {i}");
        }
        app.update();
        assert_eq!(app.world().get::<Motives>(rewarded).unwrap().0[BLADDER], 100.0);
    }
}

fn animate_bodies(
    time: Res<Time>,
    delta: Res<SimDelta>,
    mut sims: Query<(&mut SimAnim, &SimBody)>,
    mut tfs: Query<&mut Transform, Without<SimAnim>>,
) {
    let paused = delta.0 <= 0.0;
    for (mut anim, body) in &mut sims {
        if !paused {
            let rate = match anim.pose {
                Pose::Walk => 9.0,
                Pose::Dance => 6.0,
                Pose::Exercise => 11.0,
                Pose::Talk => 3.0,
                _ => 1.5,
            };
            anim.phase += time.delta_secs() * rate * (delta.0 / time.delta_secs().max(1e-4)).min(4.0).max(0.5);
        }
        let p = anim.phase;
        let (mut leg, mut arm, mut root_y, mut root_rot, mut arm_out) = (0.0f32, 0.0f32, 0.0f32, Quat::IDENTITY, 0.0f32);
        let mut legs_fwd = 0.0f32;
        match anim.pose {
            Pose::Stand => {
                arm = (p * 0.7).sin() * 0.03;
            }
            Pose::Walk => {
                leg = p.sin() * 0.5;
                arm = -p.sin() * 0.45;
                root_y = (p * 2.0).sin().abs() * 0.03;
            }
            Pose::Sit => {
                legs_fwd = 1.45;
                root_y = anim.seat_height - 0.42;
                arm = 0.35;
            }
            Pose::Lie => {
                root_rot = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
                root_y = anim.seat_height + 0.15;
            }
            Pose::Use => {
                arm = 0.9 + (p * 2.0).sin() * 0.15;
            }
            Pose::Talk => {
                arm = 0.25 + (p * 1.3).sin() * 0.25;
                arm_out = (p * 0.9).sin().abs() * 0.3;
            }
            Pose::Dance => {
                leg = p.sin() * 0.3;
                arm = 1.8 + (p * 2.0).sin() * 0.6;
                arm_out = 0.4;
                root_y = (p * 2.0).sin().abs() * 0.08;
            }
            Pose::Exercise => {
                leg = p.sin() * 0.8;
                arm = -p.sin() * 0.8;
                root_y = (p * 2.0).sin().abs() * 0.06;
            }
        }
        if let Ok(mut t) = tfs.get_mut(body.root) {
            let s = t.scale;
            *t = Transform::from_translation(Vec3::new(0.0, root_y, if anim.pose == Pose::Lie { -0.9 } else { 0.0 }))
                .with_rotation(root_rot)
                .with_scale(s);
        }
        for (i, &l) in body.legs.iter().enumerate() {
            if let Ok(mut t) = tfs.get_mut(l) {
                let sign = if i == 0 { 1.0 } else { -1.0 };
                t.rotation = Quat::from_rotation_x(-legs_fwd + leg * sign);
            }
        }
        for (i, &a) in body.arms.iter().enumerate() {
            if let Ok(mut t) = tfs.get_mut(a) {
                let sign = if i == 0 { 1.0 } else { -1.0 };
                let swing = if matches!(anim.pose, Pose::Walk | Pose::Exercise) { arm * sign } else { -arm };
                t.rotation = Quat::from_rotation_x(swing) * Quat::from_rotation_z(-arm_out * sign);
            }
        }
    }
}

pub fn mood_color(mood: f32) -> Color {
    if mood > 25.0 {
        Color::srgb(0.2, 0.95, 0.2)
    } else if mood > -25.0 {
        Color::srgb(0.95, 0.85, 0.15)
    } else {
        Color::srgb(0.95, 0.2, 0.15)
    }
}

#[cfg(test)]
mod plumbob_tests {
    use super::*;

    #[test]
    fn original_mood_bands_and_half_second_transitions() {
        for (mood, rgb) in [(-100.0, [1.0, 0.0, 0.0]), (-50.0, [1.0, 0.45, 0.0]), (-30.0, [1.0, 0.64, 0.0]), (-10.0, [0.0, 1.0, 0.0]), (0.0, [0.0, 1.0, 0.0])] {
            assert_eq!(plumbob_color(mood), Color::srgb(rgb[0], rgb[1], rgb[2]));
        }
        let mut tint = PlumbobTint::default();
        let red = plumbob_color(-100.0);
        let green = plumbob_color(0.0);
        let halfway = tint.update(red, 0.25);
        assert_eq!(halfway, green.mix(&red, 0.5));
        assert_eq!(tint.update(red, 0.25), red);
        // A new mood midway through a transition begins at the displayed colour.
        let halfway = tint.update(green, 0.25);
        assert_eq!(tint.update(red, 0.0), halfway);
        assert_eq!(tint.update(red, 1.0), red);
    }
}

/// MoodManager's four plumbob colours use raw mood, not the UI's scaled level.
fn plumbob_color(mood: f32) -> Color {
    if mood < -50.0 {
        Color::srgb(1.0, 0.0, 0.0)
    } else if mood < -30.0 {
        Color::srgb(1.0, 0.45, 0.0)
    } else if mood < -10.0 {
        Color::srgb(1.0, 0.64, 0.0)
    } else {
        Color::srgb(0.0, 1.0, 0.0)
    }
}

#[allow(clippy::type_complexity)]
fn update_plumbobs(
    time: Res<Time>,
    sims: Query<(&PlumbobRef, &crate::life::Mood, Has<Selected>, Option<&crate::simbody::Skeleton>, &GlobalTransform, Option<&PlumbobOver>)>,
    joints: Query<&GlobalTransform, Without<PlumbobTint>>,
    mut q: Query<(&mut Transform, &mut Visibility, &MeshMaterial3d<StandardMaterial>, &mut PlumbobTint)>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    for (plumbob, mood, selected, skel, sim_tf, over) in &sims {
        if let Ok((mut tf, mut vis, mat, mut tint)) = q.get_mut(plumbob.0) {
            // (Out of sight in a treehouse: over it, shown all the same.)
            *vis = match (selected, over) {
                (false, _) => Visibility::Hidden,
                (true, Some(_)) => Visibility::Visible,
                (true, None) => Visibility::Inherited,
            };
            tf.rotation = Quat::from_rotation_y(time.elapsed_secs() * 1.5);
            // Over their head, wherever the clip has it (sat down, lying in the bath, a child's
            // lower), as the game's: eased there, so it doesn't sway with every nod.
            let head = match over {
                Some(p) => Some(sim_tf.affine().inverse().transform_point3(p.0)),
                None => skel
                    .and_then(|s| s.rig.bones.iter().position(|b| b.name == "b__Head__").and_then(|i| joints.get(*s.joints.get(i)?).ok()))
                    .map(|h| sim_tf.affine().inverse().transform_point3(h.translation()) + Vec3::Y * 0.5),
            };
            let at = head.unwrap_or(Vec3::new(0.0, 2.15, 0.0)) + Vec3::Y * (time.elapsed_secs() * 2.0).sin() * 0.03;
            let ease = (time.delta_secs() * 6.0).min(1.0);
            tf.translation = if tf.translation.distance(at) > 1.5 { at } else { tf.translation.lerp(at, ease) };
            let c = tint.update(plumbob_color(mood.0), time.delta_secs());
            if let Some(mut m) = mats.get_mut(&mat.0) {
                m.base_color = c;
                m.emissive = c.to_linear() * 0.8;
            }
        }
    }
}
