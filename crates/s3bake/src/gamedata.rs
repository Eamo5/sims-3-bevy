//! Gameplay data from the game's own tuning tables (`Game/Bin/Gameplay/GameplayData.package`,
//! XML exported from the designers' spreadsheets): the base game's moodlets (buffs), traits and
//! skills with their names and descriptions in English and the interface icons that go with
//! them. The icons (PNG, `0x2F7D0004`, instance = fnv64 of the lowercase name) are copied to
//! `icons.pack` as they are.

use std::collections::{BTreeSet, HashMap, HashSet};

use s3pkg::{Package, PackageSet};
use serde::{Deserialize, Serialize};

use crate::bake::BakeRoot;
use crate::pack::{PackReader, PackWriter, read_value, write_value};

pub const GAMEDATA_VERSION: u32 = 191;
/// Interface images.
pub const T_ICON: u32 = 0x2F7D0004;
const T_XML: u32 = 0x0333406C;
/// Interaction tuning (ITUN).
const T_ITUN: u32 = 0x03B3_3DDF;
/// Textures (balloon icons are 64 px DDS pictures, instance = fnv64 of the lowercase name).
const T_DDS: u32 = 0x00B2D882;
/// Buy-mode catalogue thumbnails, 128 px PNG (`Thumbnails/AllThumbnails.package`): instance =
/// the object's OBJD instance, group = its colour variant.
const T_THUMB_LARGE: u32 = 0x0580A2B6;
/// Build mode's own catalogue thumbnails (the large ones), by the item's instance: fences and
/// half walls (by their CFEN), staircases, railings and terrain paints. Filed as objects' are.
const T_THUMB_FENCE: u32 = 0x2653_E3CA;
const T_THUMB_STAIRS: u32 = 0x5DE9_DBA2;
const T_THUMB_RAILING: u32 = 0x2D42_84F2;
const T_THUMB_TERRAIN: u32 = 0x05B1_B526;

/// Create-a-Sim part thumbnails, 128 px PNG (`Thumbnails/CasThumbnails.package`): instance =
/// the CASP instance, group = its colour preset.
const T_CAS_THUMB: u32 = 0x626F60CD;

/// One of the game's own Buy-mode collections (`GameData/Shared/NonPackaged/Collections`, a
/// package each holding a `0x0C07456D` resource): its name's string key, its icon (a UI image's
/// instance), and its objects (their OBJD instances).
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct CollectionInfo {
    pub name_key: String,
    #[serde(default)]
    pub name: String,
    pub icon: u64,
    pub objects: Vec<u64>,
}

/// A collection resource: `u32` version, the name's key (`u32` length, UTF-16), a count and the
/// icon's resource key (type, group, instance), then the objects (`u32` count; each an OBJD key,
/// type and group and instance, and a `u32`).
pub fn parse_collection(d: &[u8]) -> Option<CollectionInfo> {
    let u32_at = |o: usize| d.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let u64_at = |o: usize| d.get(o..o + 8).map(|b| u64::from_le_bytes(b.try_into().unwrap()));
    let len = u32_at(4)? as usize;
    let name: Vec<u16> = (0..len).map(|i| d.get(8 + i * 2..10 + i * 2).map(|b| u16::from_le_bytes([b[0], b[1]]))).collect::<Option<_>>()?;
    let mut o = 8 + len * 2;
    let _count = u32_at(o)?;
    o += 4;
    let icon = u64_at(o + 8)?;
    o += 16;
    let n = u32_at(o)? as usize;
    o += 4;
    let mut objects = Vec::with_capacity(n);
    for _ in 0..n {
        let t = u32_at(o)?;
        let i = u64_at(o + 8)?;
        if t == s3pkg::types::OBJD {
            objects.push(i);
        }
        o += 20;
    }
    Some(CollectionInfo { name_key: String::from_utf16_lossy(&name), name: String::new(), icon, objects })
}

/// The install's collections, each pack's after the base game's.
pub fn read_collections(install_root: &std::path::Path) -> Vec<CollectionInfo> {
    let mut dirs = vec![install_root.join("GameData/Shared/NonPackaged/Collections")];
    if let Ok(rd) = std::fs::read_dir(install_root) {
        let mut packs: Vec<std::path::PathBuf> = rd.flatten().map(|e| e.path().join("GameData/Shared/NonPackaged/Collections")).filter(|p| p.is_dir()).collect();
        packs.sort();
        dirs.extend(packs);
    }
    let mut out = Vec::new();
    for dir in dirs {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        let mut files: Vec<std::path::PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "package")).collect();
        files.sort();
        for f in files {
            let Ok(p) = Package::open(&f) else { continue };
            for e in p.of_type(0x0C07_456D) {
                if let Some(c) = p.read(e).ok().and_then(|d| parse_collection(&d))
                    && !out.iter().any(|x: &CollectionInfo| x.name_key == c.name_key)
                {
                    out.push(c);
                }
            }
        }
    }
    out
}

/// The icon name a collection's icon is stored under.
pub fn collection_icon_name(icon: u64) -> String {
    format!("coll_{icon:016x}")
}

/// The icon name an object's catalogue thumbnail is stored under.
pub fn thumb_name(objd_instance: u64) -> String {
    format!("thumb_{objd_instance:016x}")
}

/// The icon name a CAS part's thumbnail is stored under.
pub fn cas_thumb_name(casp_instance: u64) -> String {
    format!("casthumb_{casp_instance:016x}")
}

/// The icon name a preset face's thumbnail is stored under, as it looks on Sims of an age and sex
/// (the game's `CASAgeGenderFlags`' age and sex bits: 0x2010 a young adult woman).
pub fn face_thumb_name(preset_instance: u64, age_sex: u32) -> String {
    format!("facethumb_{preset_instance:016x}_{age_sex:04x}")
}
const T_NMAP: u32 = 0x0166038C;

/// A moodlet: the game's buff table row.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct BuffInfo {
    pub hex: String,
    pub name: String,
    pub desc: String,
    pub icon: String,
    /// The mood it affects ("Happy", "Uncomfortable"…) and by how much.
    pub axis: String,
    pub value: i32,
    /// Minutes until it wears off (0 = while its cause lasts).
    pub timeout: f32,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct TraitInfo {
    pub hex: String,
    pub name: String,
    pub desc: String,
    /// Large icon (Create-a-Sim) and the small one used in menus.
    pub icon: String,
    pub icon_small: String,
    pub category: String,
    /// A lifetime reward's cost in lifetime happiness (`RewardMotive`, `RewardShop`... traits).
    pub points: u32,
    /// A personality trait's score (the same `Points`: +10 good, -10 bad, -20 or less horrible)
    /// and its weight when drawn at random (`RandomWeight`), as a newborn's are; whether it's
    /// ever drawn so (`CanBeLearnedRandomly`).
    #[serde(default)]
    pub score: i32,
    #[serde(default)]
    pub weight: f32,
    #[serde(default)]
    pub random: bool,
    /// How it's said of someone, once it's learned ("{0.SimFirstName} is a Bookworm": its
    /// `Predicate`).
    #[serde(default)]
    pub predicate: String,
}

/// A skill book (the game's `BookSkill`): for the skill between its levels, so many points a
/// page, so many pages (read so many a minute, a Bookworm more), at its price.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct SkillBookInfo {
    pub key: String,
    pub name: String,
    pub author: String,
    pub skill: String,
    pub min: u32,
    pub max: u32,
    pub points_per_page: f32,
    pub pages: u32,
    pub price: i64,
    pub pages_per_minute: f32,
    pub bookworm_pages_per_minute: f32,
}

impl SkillInfo {
    /// Its description, as it's worded for a woman or a man.
    pub fn desc_for(&self, female: bool) -> &str {
        if female && !self.desc_female.is_empty() { &self.desc_female } else { &self.desc }
    }
}

/// The hot beverage machine's drinks, named as the game's `CustomDrinkRecipe` puts them
/// together (`Pattern_#` filled with a `Tuple_#`, a `Flavor_#`, a `Cream_#` and a `Mixin_#` of
/// another flavour; `@` for none), and how its interactions are named, plainly and for the Evil,
/// the Good and the Daredevils (`DrinkInteractionName`..., `ServeHotBeverages`'
/// `InteractionName`...).
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct DrinkNames {
    pub patterns: Vec<String>,
    pub mixins: Vec<String>,
    pub flavors: Vec<String>,
    pub creams: Vec<String>,
    pub tuples: Vec<String>,
    /// `BoringDrink`, `TrySomethingElse`.
    pub plain: String,
    pub try_else: String,
    pub drink: [String; 4],
    pub serve: [String; 4],
}

/// A composition an instrument's played (the `Skills` sheet's instrument tables: `Guitar`,
/// `Piano`, `Drums`, `BassGuitar`, `LaserHarp`): its name, its music, and whether it's a master
/// track (granted, never learned by level).
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct CompositionInfo {
    pub skill: String,
    pub name: String,
    pub clip: String,
    pub master: bool,
}

/// A photography subject (the `Photography` table's `Subjects`): its key and collection, whether
/// it's hidden (a part of others), the skill and simoleons it's worth new, how its score's
/// scaled, its name and title (the title's `{0.SimName}`s its key objects'), how it's scored
/// (`SubjectScoringFunctions`'s method and its arguments), and its pack.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct PhotoSubject {
    pub key: String,
    pub collection: String,
    pub hidden: bool,
    pub skill_points: i32,
    pub value: i32,
    pub scale: f32,
    pub name: String,
    pub title: String,
    pub method: String,
    pub args: Vec<String>,
    pub sku: String,
}

/// A collection of photography subjects: its name, the level it shows from, whether the
/// camera's subject line names it, its score's scale, and what its photos are worth more (and
/// once it's complete).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct PhotoCollection {
    pub key: String,
    pub name: String,
    pub min_level: i32,
    pub hide_in_ui: bool,
    pub score: f32,
    pub value: f32,
    pub value_complete: f32,
    pub sku: String,
}

/// One of the game's Lessons (its tutorialettes, the `Tutorial` table): its `Lessons` name, its
/// title, what the lightbulb says when it comes up, and its pages (each a text and a picture's
/// name, among the interface icons); whether it comes up regardless of the last one's
/// (`IgnoreGlobalCooldown`).
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct LessonInfo {
    pub key: String,
    pub name: String,
    pub tns: String,
    pub pages: Vec<(String, String)>,
    pub ignore_cooldown: bool,
}

/// A book to read for its own sake (`Books`' `BookGeneral` rows): a novel, a biography, a
/// career's handbook (those not sold at the bookstore).
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct NovelInfo {
    /// The game's id: its title's key and author's together.
    pub key: String,
    pub name: String,
    pub author: String,
    /// Its genre, in words.
    pub genre: String,
    pub pages: u32,
    pub price: i64,
    pub pages_per_minute: f32,
    pub bookworm_pages_per_minute: f32,
    /// Sold at the bookstore.
    pub in_store: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct SkillInfo {
    pub hex: String,
    pub name: String,
    pub desc: String,
    /// The description for a woman (the key's `_Female`, where it differs: "found her muse").
    #[serde(default)]
    pub desc_female: String,
    /// Small icon, the wish icon and the picture of the skill's object.
    pub icon: String,
    pub wish_icon: String,
    pub object_icon: String,
    pub max_level: u32,
    /// The skill points it takes to reach each level (running totals, level 1 first: the
    /// table's `Level_N`, the first row's where it has none).
    #[serde(default)]
    pub points: Vec<u32>,
}

/// One of a career level's performance metrics.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct CareerMetric {
    pub kind: String,
    pub mappings: [f32; 3],
    pub arg: String,
}

/// One level of a career (a row of the career's own table).
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct CareerLevelInfo {
    pub level: u32,
    /// "Base" until the career branches, then the branch's name.
    pub branch: String,
    pub title: String,
    pub title_female: String,
    /// Simoleons per hour.
    pub hourly: f32,
    pub start: f32,
    pub hours: f32,
    /// When a Sim at this level gets up for work (the table's `WakeupTime`; 0 where it has none).
    #[serde(default)]
    pub wakeup: f32,
    /// How performance is judged at this level (the table's `Metric1..4`, `Mappings1..4` and
    /// `Args1..4`): each metric (`Mood`, `RelBoss`, `RelCoworkers`, `SkillX`...), the values it
    /// scores -3, 0 and +3 at, and its skill.
    #[serde(default)]
    pub metrics: Vec<CareerMetric>,
    /// Whether there's a boss at this level (`HasBoss`).
    #[serde(default)]
    pub has_boss: bool,
    /// Workdays: bit 0 = Monday.
    pub days: u8,
    /// Skills that count towards performance at this level.
    pub skills: Vec<String>,
    /// The uniform (an outfit's name, or empty for everyday clothes) for men, women, elderly
    /// men and elderly women.
    pub outfits: [String; 4],
    /// What reaching this level the first time brings (`PromotionRewardData`): a catalogue
    /// object's name (or a few, one of them), a skill (a Science book), or something unlocked.
    #[serde(default)]
    pub reward: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct CareerInfo {
    pub hex: String,
    pub name: String,
    pub desc: String,
    /// How fast performance flows at work: an hour at the best (`MaxPerfFlow`) and worst
    /// (`MinPerfFlow`) metrics, the same at the top levels (`...MaxLevel`), and an hour missed
    /// (`MissWorkPerf`); a promotion's bonus in hours' pay (`BonusAmountInHours`); fun an hour at
    /// work (`FunStressPerHour`); how many coworkers (`MinCoworkers`, `MaxCoworkers`).
    #[serde(default)]
    pub flow: [f32; 4],
    #[serde(default)]
    pub miss_work: f32,
    #[serde(default)]
    pub bonus_hours: f32,
    #[serde(default)]
    pub fun_per_hour: f32,
    #[serde(default)]
    pub coworkers: (u8, u8),
    /// What the job listings say of it (`Text_JobOffer`: "The Hospital could always use...").
    #[serde(default)]
    pub offer: String,
    pub icon: String,
    pub part_time: bool,
    pub levels: Vec<CareerLevelInfo>,
    /// What can happen at work (the game's `CareerEvents` table).
    #[serde(default)]
    pub events: Vec<CareerEventInfo>,
    /// Its ways to work (the `CareerList` columns `WorkHardTone`... `ExtraTone5`): each column,
    /// the tone's word in it ("PowerWork"), and its name ("Power Work").
    #[serde(default)]
    pub tones: Vec<(String, String, String)>,
}

/// One of a career's events at work (a row of the game's `CareerEvents` table): a message with
/// its rewards (`EventReward`), a choice (`EventChoice`: yes might win or lose, no), or a career
/// opportunity offered (`EventOpportunity`); how likely each work day, at which levels (1-based;
/// none: any) of which branch ("All" or one), whether it's the day's sure one; its words (for a
/// man and for a woman); what it gives (the game's reward strings: `CareerPerformance,20`,
/// `Buff,Fatigued`...).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct CareerEventInfo {
    pub key: String,
    pub kind: String,
    pub likelihood: f32,
    pub branch: String,
    pub levels: Vec<u32>,
    pub sure: bool,
    pub text: [String; 2],
    pub yes: [String; 2],
    pub no: [String; 2],
    pub yes_result: [String; 2],
    pub yes_lose_result: [String; 2],
    pub no_result: [String; 2],
    /// The chance (percent) a yes wins, and what changes it (`Mood,30`, `Skill,Cooking,5`).
    pub chance: f32,
    pub modifiers: Vec<String>,
    pub rewards_yes: Vec<String>,
    pub rewards_yes_lose: Vec<String>,
    pub rewards_no: Vec<String>,
    pub opportunity: String,
}

/// The events of one career in the game's `CareerEvents` table (rows under the career's own
/// tag, the first its defaults), their words from the career's `CareerEvents` sheet (a woman's
/// under the key's `_Female`, where there's one).
pub fn career_events(xml: &str, career: &str, text: &dyn Fn(&str) -> String) -> Vec<CareerEventInfo> {
    let text = |k: &str| -> [String; 2] {
        let m = text(k);
        let f = if k.is_empty() { String::new() } else { text(&format!("{k}_Female")) };
        let f = if f.is_empty() { m.clone() } else { f };
        [m, f]
    };
    let rows = records(xml, career);
    let default = rows.first().cloned().unwrap_or_default();
    let mut out = Vec::new();
    for r in rows.iter().skip(1) {
        let get = |k: &str| r.get(k).or(default.get(k)).map(|v| v.trim().to_string()).unwrap_or_default();
        let name = get("EventName");
        let class = name.split(',').next().unwrap_or("").rsplit(['+', '.']).next().unwrap_or("").to_string();
        let opportunity = get("OpportunityName");
        let kind = match class.as_str() {
            "EventReward" => "Reward",
            "EventChoice" => "Choice",
            "" if !opportunity.is_empty() => "Opportunity",
            _ => continue,
        };
        let mut levels = Vec::new();
        for part in get("AvailableLevels").split(',').map(str::trim).filter(|p| !p.is_empty()) {
            let (a, b) = part.split_once(':').unwrap_or((part, part));
            if let (Ok(a), Ok(b)) = (a.trim().parse::<u32>(), b.trim().parse::<u32>()) {
                levels.extend(a..=b);
            }
        }
        let list = |prefix: &str| (1..=3).map(|i| get(&format!("{prefix}{i}"))).filter(|v| !v.is_empty()).collect::<Vec<_>>();
        out.push(CareerEventInfo {
            key: get("EventType"),
            kind: kind.into(),
            likelihood: get("Likelihood").parse().unwrap_or(0.0),
            branch: { let b = get("BranchName"); if b.is_empty() { "All".into() } else { b } },
            levels,
            sure: get("SureShotEvent") == "1",
            text: text(&get("Description")),
            yes: text(&get("YesText")),
            no: text(&get("NoText")),
            yes_result: text(&get("YesResultText")),
            yes_lose_result: text(&get("YesLoseResultText")),
            no_result: text(&get("NoResultText")),
            chance: get("ChanceToWin").parse().unwrap_or(100.0),
            modifiers: list("ChanceModifier"),
            rewards_yes: list("RewardYes"),
            rewards_yes_lose: list("RewardYesLose"),
            rewards_no: list("RewardNo"),
            opportunity,
        });
    }
    out
}

/// An opportunity done at a rabbit hole (the game's most common kind): go to a venue of a type
/// during its hours and spend some time there, for a reward.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct OpportunityInfo {
    pub guid: String,
    pub name: String,
    pub desc: String,
    pub completion: String,
    pub failure: String,
    pub icon: String,
    /// The rabbit hole type (`CityHall`, `Restaurant`, `ScienceLab`...).
    pub rabbit_hole: String,
    /// What the Sim does there, and for how long (minutes), between these hours.
    pub interaction: String,
    pub minutes: f32,
    pub open: f32,
    pub close: f32,
    /// Days to do it in (0: no limit).
    pub days: f32,
    /// A career (its key, like `Business`) or skill (`Logic`, min..max level) it's offered for.
    pub career: String,
    pub skill: String,
    pub skill_min: u32,
    pub skill_max: u32,
    /// Rewards: simoleons, job performance, a raise (percent), skill (percent of a level).
    pub money: i64,
    pub performance: f32,
    pub raise: f32,
    pub skill_reward: f32,
    pub repeat: bool,
    /// A book the boss hands over to be read (a `BookGeneral`'s id), the opportunity done by
    /// going to work once it's finished.
    #[serde(default)]
    pub book: String,
    /// The boss's liking for it.
    #[serde(default)]
    pub boss_liking: f32,
    /// Done at the venue, then reported on at work (the game's `kVisitedRabbitHole` heard, then
    /// `kWentToWork`).
    #[serde(default)]
    pub then_work: bool,
    /// The days the venue's task can be done on (`TargetInteractionDays`: `NonWorkDays`,
    /// `WeekendDays`, or the weekdays named); empty, any.
    #[serde(default)]
    pub on_days: String,
    /// Things to take in to work (`TargetInteractionItemRequired`), taken from the inventory (or,
    /// `deliver`, given to the Sim it's done with).
    #[serde(default)]
    pub bring: Option<BringItems>,
    /// The Sim it's done with (`Target` `Sim`, its `TargetData`: `AcquaintanceOrHigher`,
    /// `Stranger`, `NonFriendCoworker`, `InCareer,Culinary`, `NonHouseholdAdult`...).
    #[serde(default)]
    pub with: String,
    /// Done by becoming this to them (`kRelationshipLTRChanged`: `Friend`, `Best Friend`, `Enemy`).
    #[serde(default)]
    pub becomes: String,
    /// Done by the game's "Deliver Opportunity" social with them (`kDeliveredToSim`): its words,
    /// `interaction`.
    #[serde(default)]
    pub deliver: bool,
    /// One of the game's own (`Special_RestoreGhost`): offered and done as this game's code for
    /// it has it (`urns`), not the venue's generic task.
    #[serde(default)]
    pub special: String,
}

/// The Sims an opportunity can be done with, as this game picks them.
pub const WITH_SIMS: [&str; 7] = ["AcquaintanceOrHigher", "Stranger", "NonFriendCoworker", "InCareer", "NonHouseholdAdult", "YAAcquaintanceOrHigher", "ChildOrTeenAcquaintanceOrHigher"];

/// What an opportunity wants taken in to work: paintings, fish or produce (`Painting`, `Fish`,
/// `Produce`), of a kind (its key; empty, any), of a quality (its name: `Nice`, `VeryNice`...;
/// empty, any) or better (or no better: `worse`), each worth at least so much, so many.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct BringItems {
    pub kind: String,
    pub key: String,
    pub quality: String,
    pub worse: bool,
    pub worth: i64,
    pub count: u32,
}

/// The game's `TargetInteractionItemRequired` for the things this game keeps in an inventory:
/// `PaintingAny[,worth]`, `Fish,<key|Any>,<quality|Any>`, `Harvestable,<key|Any>,<quality|Any>[,EqualOrBetter|EqualOrWorse]`.
pub fn bring_items(required: &str, count: &str) -> Option<BringItems> {
    let p: Vec<&str> = required.split(',').map(|x| x.trim()).collect();
    let count = count.trim().parse().unwrap_or(1).max(1);
    let any = |s: Option<&&str>| s.filter(|v| !v.eq_ignore_ascii_case("Any")).map(|v| v.to_string()).unwrap_or_default();
    match p.first().copied()? {
        "PaintingAny" => Some(BringItems { kind: "Painting".into(), worth: p.get(1).and_then(|v| v.parse().ok()).unwrap_or(0), count, ..Default::default() }),
        // (A canvas's size: its key.)
        size @ ("PaintingSmall" | "PaintingMedium" | "PaintingLarge") => Some(BringItems { kind: "Painting".into(), key: size.trim_start_matches("Painting").into(), count, ..Default::default() }),
        "Fish" => Some(BringItems { kind: "Fish".into(), key: any(p.get(1)), quality: any(p.get(2)), count, ..Default::default() }),
        "Harvestable" => Some(BringItems { kind: "Produce".into(), key: any(p.get(1)), quality: any(p.get(2)), worse: p.get(3).is_some_and(|c| c.eq_ignore_ascii_case("EqualOrWorse")), count, ..Default::default() }),
        _ => None,
    }
}

/// A garden plant from the game's `plants` table, with what it bears (`ingredients`).
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct PlantInfo {
    pub name: String,
    /// Common, Uncommon, Rare or Special.
    pub rarity: String,
    /// Its seed's name ("Tomato Seed", "Money Tree Seed").
    #[serde(default)]
    pub seed: String,
    /// The plant object (`GardenPlantBush`, `PlantLargeTree`, `PlantSmallVine`) and how high its
    /// produce grows (Low, Medium, High: the harvesting animation).
    pub model: String,
    pub height: String,
    /// What it bears and what each is worth.
    pub produce: String,
    pub price: i64,
    pub harvest_min: u32,
    pub harvest_max: u32,
    /// Harvests in its life.
    pub lifetime: u32,
    /// Water lost per hour (percent), and how weedy it gets.
    pub water_decay: f32,
    pub weeds: f32,
    /// Gardening skill points for planting and harvesting.
    pub skill_plant: f32,
    pub skill_harvest: f32,
    /// The produce's model (in `produce.pack`; its group is the geometry state's hash).
    pub produce_model: Option<crate::types::Key>,
    /// What a day in dry, neither, and wet soil adds to how it's doing (`PerfBonusDrySoil`...).
    #[serde(default)]
    pub soil_bonus: [f32; 3],
}

/// A fence from the build catalogue, with its pieces' models (in `fences.pack`).
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct FenceStyle {
    /// The CFEN.
    pub key: crate::types::Key,
    pub name: String,
    pub price: i32,
    pub straight: Option<crate::types::Key>,
    pub diagonal: Option<crate::types::Key>,
    pub post: Option<crate::types::Key>,
    /// One of the Half Walls tool's (`fences::CatalogFence::half_wall`).
    #[serde(default)]
    pub half_wall: bool,
}

/// A staircase from the build catalogue (CSTR): its pieces (a tile's flight, the first step,
/// the side panel).
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct StairStyle {
    pub key: crate::types::Key,
    pub name: String,
    pub price: i32,
    pub flight: Option<crate::types::Key>,
    pub start: Option<crate::types::Key>,
    pub side: Option<crate::types::Key>,
    /// The instances its picture may be under (the catalogue's twins of it by name: the game
    /// keeps the picture with one of them).
    #[serde(default)]
    pub thumbs: Vec<u64>,
}

/// A minor pet species, as the pack's `MinorPets` table has it: its kind (the table's tab:
/// `Turtles`, `Snakes`, `Lizards`, `Rodents`, `SmallBirds`, `LargeBirds`), its species key, name and
/// description, how rare it is, what it's worth (a stocked one costs its most: `StockCost`),
/// whether a terrarium can be stocked with it, and the chance of catching it.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct MinorPetInfo {
    pub kind: String,
    pub species: String,
    pub name: String,
    pub desc: String,
    pub rarity: String,
    pub min_value: i32,
    pub max_value: i32,
    pub stockable: bool,
    pub catch_chance: f32,
    /// As a cat's prey (its `PreyData`): the Hunting levels it's caught at, and its weight among
    /// the prey at the least and most of them (none: not hunted, as large birds aren't).
    #[serde(default)]
    pub hunt: Option<(u8, u8, f32, f32)>,
    /// Its catalogue object's instance name (`ModelName`).
    #[serde(default)]
    pub model: String,
}

/// A blueprint: a ready-made room (Blueprint mode's), its name (its tokens filled in), its room
/// kind (`BlueprintCatalog`'s flag bit: 1 living room, 2 dining room, 3 kitchen, 4 kids' room, 5
/// bathroom, 6 bedroom, 7 study, 8 outdoors) and price, and what it's made of, about its middle:
/// its walls (each side's covering drawn), its floor tiles (their quarters, their covering), its
/// furniture (and what goes in its slots), doors and windows.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct BlueprintInfo {
    pub objd: crate::types::Key,
    pub name: String,
    pub room: u8,
    pub price: i32,
    pub walls: Vec<BlueprintWall>,
    pub floors: Vec<BlueprintFloor>,
    pub objects: Vec<BlueprintObject>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct BlueprintWall {
    pub a: [f32; 2],
    pub b: [f32; 2],
    /// The left side's covering and the right's (left: the +normal side, as lots' walls).
    pub cover: [Option<crate::types::Key>; 2],
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct BlueprintFloor {
    pub x: i16,
    pub z: i16,
    pub quarters: u8,
    pub cover: Option<crate::types::Key>,
}

/// A blueprint's object: what (its OBJD), where (about the middle), which way it faces
/// (radians, its forward `(sin, cos)`), whether it's a door or window (set in a wall), and what's
/// in its slots.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct BlueprintObject {
    pub objd: crate::types::Key,
    pub at: [f32; 3],
    pub facing: f32,
    pub in_wall: bool,
    pub slotted: Vec<(crate::types::Key, u32, f32)>,
}

/// A foundation or deck style from the build catalogue (CFND): its name, what it says of
/// itself, its price, and its sides' covering (its CWAL, rendered under the covering key).
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct FoundationStyle {
    pub key: crate::types::Key,
    pub name: String,
    pub desc: String,
    pub price: i32,
    pub texture: crate::types::Key,
}

/// A railing from the build catalogue (CRAL): a tile's sloped rail, the short first one, a post.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct RailStyle {
    pub key: crate::types::Key,
    pub name: String,
    pub rail: Option<crate::types::Key>,
    pub start: Option<crate::types::Key>,
    pub post: Option<crate::types::Key>,
    #[serde(default)]
    pub thumbs: Vec<u64>,
}

/// A wallpaper or floor covering from the build catalogue.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct PatternInfo {
    pub name: String,
    pub price: i32,
    pub floor: bool,
    /// Original CWAL material-category flags, interpreted separately for floors and walls.
    #[serde(default)]
    pub sort_flags: u32,
    /// Its rendered texture in the texture store.
    pub texture: crate::types::Key,
    /// The catalogue pattern (CWAL instance); its swatches (the game's colour presets for it,
    /// each rendered: the first is `texture`), and each swatch's colour channels for Create a
    /// Style.
    #[serde(default)]
    pub cwal: u64,
    #[serde(default)]
    pub swatches: Vec<crate::types::Key>,
    #[serde(default)]
    pub channels: Vec<Vec<(u8, [f32; 3])>>,
}

/// How many of a wall or floor pattern's colour presets are offered as swatches.
const PATTERN_SWATCHES: usize = 8;

/// One choice in a balloon list: an icon, or another list to draw from (`refkey`), or one of the
/// game's special pickers (an icon name like "GetSpeechBalloonImageForChat").
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct BalloonEntry {
    pub icon: String,
    pub refkey: String,
    /// 0 neutral, 1 like (a smile badge), 2 dislike (crossed out).
    pub axis: u8,
    pub weight: f32,
}

/// The game's balloon table (`Balloons`): what Sims think and say, keyed by need, moodlet or
/// trait (idle thoughts), social interaction, conversation topic, and random sets.
/// One of the game's social interactions (its `SocialData` tables): what it's called, its tone
/// (`Friendly`, `Funny`, `Amorous`, `Insulting`...), the ages that do it and have it done to
/// them, whether Sims do it of their own accord or only when told, the traits it asks of the one
/// it's done to (`AKTT`) and of the one who does it (`ATREQ`), those that rule it out (`ATR`, and
/// of their own accord `ATRA`) and those that make a Sim keener on it (`ATE`), the liking it needs
/// (`ALTR`), the game's own test for it (when it has one), and its animations' graph and suite.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct SocialAction {
    pub key: String,
    pub name: String,
    pub tone: String,
    pub actor_ages: Vec<String>,
    pub target_ages: Vec<String>,
    pub autonomous: bool,
    pub user_only: bool,
    /// The traits the one it's done to must have, each of them (the game's `AKTT`: unless the one
    /// doing it has it too).
    pub target_traits: Vec<String>,
    pub keen: Vec<String>,
    /// The traits that rule it out for the one who'd do it (`ATR`).
    pub restrict: Vec<String>,
    pub liking: Option<(f32, f32)>,
    pub test: String,
    pub graph: String,
    pub suite: String,
    /// The topics it's offered under (the game's `SocializingActionAvailability`): a topic's
    /// name (`Evil Trait`, `Buff Fired`, `Birthday`...), and whether it's offered to the Sim
    /// with the topic (or to others, with them). None: it's always offered.
    #[serde(default)]
    pub topics: Vec<(String, bool)>,
    /// The traits that rule it out of a Sim's own accord (`ATRA`).
    #[serde(default)]
    pub restrict_auto: Vec<String>,
    /// The traits one of which the one doing it must have (`ATREQ`, the robots' chips and modes
    /// left out).
    #[serde(default)]
    pub required: Vec<String>,
    /// What kind of talk it is (`<SA key>`: Talk, Boast, Request...; empty: none).
    #[serde(default)]
    pub speech_act: String,
    /// How many times running it goes down well before it's repetition, and how many more chances
    /// doing something else between earns back (`<Misc c r>`, 2 and 2 where not given).
    #[serde(default)]
    pub chances: u8,
    #[serde(default)]
    pub recharges: u8,
    /// How it strikes a partner who sees it (`<Misc JL>`: 1 low, a flirt; 2 medium, a kiss; 3
    /// high, WooHoo; 0 not at all).
    #[serde(default)]
    pub jealousy: u8,
    /// Its own rules (`<LHS>`), each with the result it gives.
    #[serde(default)]
    pub rules: Vec<SocialRule>,
    /// The game's `ActionDataBits` (`<AD val>`): whether it's grouped, terminating, not while
    /// carrying a child (8), forces a jig (0x2000)...
    #[serde(default)]
    pub bits: u32,
    /// What each result does (`<RHS>`): the conversation's push towards it and the relationship's
    /// flags it sets or clears.
    #[serde(default)]
    pub outcomes: Vec<SocialOutcome>,
}

/// One of the game's social rules: a general one (the `Socializing` table's `<GR>` rows, for
/// socials of one intended commodity) or a social's own (`<LHS>`). What it asks of the
/// conversation, the two Sims and their relationship, and the result (a commodity) it gives;
/// the first that fits, most specific first, decides. Negations are written `~X`.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct SocialRule {
    /// The intended commodity a general rule is for (`GC`; empty for a social's own).
    pub commodity: String,
    pub result: String,
    pub spec: f32,
    /// The kind of talk it's for (`SpAct`; empty: any).
    pub speech_act: String,
    /// 0: judged by the one it's done to; 1: by onlookers only; 2: both.
    pub third_party: u8,
    /// The conversation's commodity positive (1) or negative (-1), or either (0).
    pub stc_positive: i8,
    pub st_commodity: String,
    pub st_context: String,
    /// The target's mood at least this (or, below 0, at most); -101: any.
    pub mood: f32,
    pub relationship: String,
    pub liking: (f32, f32),
    pub actor_traits: Vec<String>,
    pub target_traits: Vec<String>,
    /// The actor's skill at least `skill_level` (`~Skill`: below it).
    pub skill: String,
    pub skill_level: f32,
    /// Increased and reduced effectiveness asked of the actor and of the one judging.
    pub actor_increased: String,
    pub actor_reduced: String,
    pub target_increased: String,
    pub target_reduced: String,
    /// The game's own test it runs (`SocialTest.<name>`).
    pub proc_test: String,
    /// 1: must be so; -1: must not; 0: either.
    pub partner: i8,
    pub wrong_gender: i8,
    pub repetition: i8,
    pub betrayed: i8,
    pub actor_ages: Vec<String>,
    pub target_ages: Vec<String>,
    /// Liking changed by this, flat, instead of by the conversation (`LTROverride`).
    pub ltr_override: f32,
}

/// What one of a social's results does (its `<RHS>`): the commodity, how far it moves the
/// conversation (`<TUN val>`, 40 where not given), and the relationship's flags (the game's
/// `InteractionBits`) it sets and clears.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct SocialOutcome {
    pub result: String,
    pub amount: f32,
    pub bits_add: u32,
    pub bits_remove: u32,
    /// The Charisma points it's worth when it goes down well (`<TUN charInc>`; -1: the
    /// context's).
    #[serde(default = "no_charisma_override")]
    pub charisma: f32,
    /// The topics it raises (`<Topic x y teo>`): the actor's, the target's, and the
    /// conversation's (both of theirs).
    #[serde(default)]
    pub topics: [String; 3],
    /// Whether it may teach the actor one of the target's traits (`<TUN is>`: the game's
    /// `LearnRandomTrait`, Chat, Deep Conversation, Share Interests...).
    #[serde(default)]
    pub learn_random: bool,
    /// The traits it teaches if they have them (`<Trait x y>`: the actor's, learned by the
    /// target, and the target's, learned by the actor; comma lists).
    #[serde(default)]
    pub teaches: [String; 2],
}

fn no_charisma_override() -> f32 {
    -1.0
}

/// One of the game's short-term contexts (the `Socializing` table's `<STC>` rows): the
/// conversation's commodity and its range, the liking change a social makes in it (`Y1` below
/// liking `X2`, `Y2` below `X3`, else `Y3`), the liking it drifts by a day above and below
/// nothing, and the mood a request is accepted at.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct StcInfo {
    pub name: String,
    pub commodity: String,
    pub min: f32,
    pub max: f32,
    pub x2: f32,
    pub x3: f32,
    pub y: [f32; 3],
    pub decay_above: f32,
    pub decay_below: f32,
    pub mood_to_accept: f32,
    pub charisma: f32,
}

/// Which socials the game offers in a conversation (its `SocializingActionAvailability`
/// table's `SAA` rows): in a context (`Cat`), between Sims in a relationship state (`Gr`: one of
/// them, `Default` for the rest, `All` for any), the socials' keys.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct SocialMenu {
    pub stc: String,
    pub group: String,
    pub socials: Vec<String>,
}

/// The `SAA` rows as menus: a `Cat` row starts a context, `Gr` rows the relationship states
/// (consecutive ones sharing what follows), `FPA` rows the socials.
pub fn social_menus(xml: &str) -> Vec<SocialMenu> {
    let mut out: Vec<SocialMenu> = Vec::new();
    let mut stc = String::new();
    // (The groups taking the socials that follow, and whether a social came since the last.)
    let mut groups: Vec<usize> = Vec::new();
    let mut since_social = true;
    for r in records(xml, "SAA").iter().skip(1) {
        let get = |k: &str| r.get(k).map(|v| v.trim()).filter(|v| !v.is_empty());
        if let Some(c) = get("Cat") {
            stc = c.to_string();
            groups.clear();
            since_social = true;
        }
        if let Some(g) = get("Gr") {
            if since_social {
                groups.clear();
            }
            since_social = false;
            out.push(SocialMenu { stc: stc.clone(), group: g.to_string(), socials: Vec::new() });
            groups.push(out.len() - 1);
        }
        if let Some(a) = get("FPA") {
            since_social = true;
            for &g in &groups {
                if !out[g].socials.iter().any(|s| s == a) {
                    out[g].socials.push(a.to_string());
                }
            }
        }
    }
    out
}

/// A rule's specificity where the table doesn't give it (`SocialRuleLHS.Specificity`).
fn rule_specificity(r: &SocialRule, general: bool) -> f32 {
    let mut s = if general { 0.9 } else { 1.0 };
    let set = |v: &str| !v.is_empty() && v != "None";
    if set(&r.speech_act) {
        s += 0.5;
    }
    if r.stc_positive != 0 {
        s += 0.5;
    }
    if set(&r.st_commodity) {
        s += 1.0;
    }
    if set(&r.st_context) {
        s += 2.0;
    }
    if r.mood != -101.0 {
        s += 10.0;
    }
    if set(&r.relationship) {
        s += 3.0;
    }
    if r.liking != (-100.0, 100.0) {
        s += 3.0 + 1.0 - (r.liking.1 - r.liking.0) / 200.0;
    }
    s += 4.0 * r.actor_traits.len() as f32 + 8.0 * r.target_traits.len() as f32;
    if set(&r.skill) {
        s += 4.5 + 0.1 * r.skill_level;
    }
    for (v, w) in [(&r.actor_increased, 5.0), (&r.actor_reduced, 5.0), (&r.target_increased, 4.0), (&r.target_reduced, 4.0)] {
        if set(v) {
            s += w;
        }
    }
    if set(&r.proc_test) {
        s += 25.0;
    }
    if r.partner != 0 {
        s += 8.0;
    }
    if r.repetition != 0 {
        s += 10.0;
    }
    if !r.actor_ages.is_empty() {
        s += 20.0;
    }
    if !r.target_ages.is_empty() {
        s += 20.0;
    }
    if r.betrayed != 0 {
        s += 20.0;
    }
    if r.wrong_gender != 0 {
        s += 30.0;
    }
    if r.third_party == 1 {
        s += 50.0;
    }
    s
}

/// A tri-state flag as the tables write it.
fn maybe(v: Option<&str>) -> i8 {
    match v.map(str::trim) {
        Some("True") | Some("1") => 1,
        Some("False") | Some("-1") => -1,
        _ => 0,
    }
}

/// The general rules (the `Socializing` table's `<GR>` rows; the first is the defaults).
pub fn general_rules(xml: &str) -> Vec<SocialRule> {
    let rows = records(xml, "GR");
    let Some(defaults) = rows.first().cloned() else { return Vec::new() };
    let field = |r: &HashMap<String, String>, k: &str| r.get(k).filter(|v| !v.is_empty()).or_else(|| defaults.get(k).filter(|v| !v.is_empty())).cloned().unwrap_or_default();
    let num = |r: &HashMap<String, String>, k: &str, d: f32| field(r, k).trim().parse::<f32>().unwrap_or(d);
    rows.iter()
        .skip(1)
        .map(|r| {
            let mut rule = SocialRule {
                commodity: field(r, "GC"),
                result: field(r, "Result"),
                speech_act: field(r, "SpAct").replace("None", ""),
                third_party: num(r, "ThP", 0.0) as u8,
                stc_positive: num(r, "STCPos", 0.0) as i8,
                st_commodity: field(r, "STCom"),
                st_context: field(r, "STContext"),
                mood: num(r, "Mood", -101.0),
                relationship: field(r, "LTRelationship"),
                liking: (num(r, "LTRMin", -100.0), num(r, "LTRMax", 100.0)),
                actor_traits: list(Some(&field(r, "AcTr"))),
                target_traits: list(Some(&field(r, "TaTr"))),
                skill: field(r, "Skill"),
                skill_level: num(r, "SkillLevel", 1.0),
                actor_increased: field(r, "AIE"),
                actor_reduced: field(r, "ARE"),
                target_increased: field(r, "TIE"),
                target_reduced: field(r, "TRE"),
                proc_test: field(r, "Proc"),
                partner: num(r, "Partner", 0.0) as i8,
                wrong_gender: num(r, "WrongGender", 0.0) as i8,
                repetition: num(r, "Repetition", 0.0) as i8,
                betrayed: num(r, "TargetBetrayed", 0.0) as i8,
                actor_ages: list(Some(&field(r, "ActorAge"))),
                target_ages: list(Some(&field(r, "TargetAge"))),
                ltr_override: num(r, "LTROverride", 0.0),
                spec: num(r, "Spec", 0.0),
            };
            if rule.spec == 0.0 {
                rule.spec = rule_specificity(&rule, true);
            }
            rule
        })
        .collect()
}

/// A social's own rules (its `<LHS>`) and outcomes (its `<RHS>`), from its `<Rules>`.
fn social_rules(body: &str) -> (Vec<SocialRule>, Vec<SocialOutcome>) {
    let Some(rules) = body.find("<Rules>").map(|s| &body[s..]) else { return (Vec::new(), Vec::new()) };
    let mut out = Vec::new();
    let mut rest = rules;
    while let Some(a) = rest.find("<LHS ") {
        let head_end = rest[a..].find('>').map_or(rest.len(), |e| a + e);
        let head = &rest[a..head_end];
        let end = if head.ends_with('/') { head_end } else { rest[head_end..].find("</LHS>").map_or(rest.len(), |e| head_end + e) };
        let inner = &rest[head_end..end];
        rest = &rest[end..];
        // (`~` before what must not be so: the tables' `is`/`val` flags false.)
        let flagged = |v: Option<&str>, is: Option<&str>| match v.filter(|v| !v.is_empty() && *v != "Undefined" && *v != "None") {
            Some(v) if is == Some("True") => v.to_string(),
            Some(v) => format!("~{v}"),
            None => String::new(),
        };
        let lltr = tag(inner, "LLTR");
        let sc = tag(inner, "SC");
        let sk = tag(inner, "SK");
        let se = tag(inner, "SE");
        let age = tag(inner, "AGE");
        let traits = tag(inner, "Trait");
        let mb = tag(inner, "MAYBE");
        let num = |t: Option<&str>, k: &str, d: f32| t.and_then(|t| attr(t, k)).and_then(|v| v.parse::<f32>().ok()).unwrap_or(d);
        let effect = |k: &str| se.and_then(|t| attr(t, k)).filter(|v| *v != "None").unwrap_or("").to_string();
        let mut rule = SocialRule {
            result: attr(head, "com").unwrap_or("").to_string(),
            speech_act: attr(head, "SA").filter(|v| *v != "None").unwrap_or("").to_string(),
            third_party: attr(head, "TP").and_then(|v| v.parse().ok()).unwrap_or(0),
            stc_positive: attr(head, "cp").and_then(|v| v.parse().ok()).unwrap_or(0),
            st_commodity: flagged(sc.and_then(|t| attr(t, "com")), sc.and_then(|t| attr(t, "is"))),
            st_context: flagged(sc.and_then(|t| attr(t, "stc")), sc.and_then(|t| attr(t, "val"))),
            mood: num(lltr, "mood", -101.0),
            relationship: flagged(lltr.and_then(|t| attr(t, "key")), lltr.and_then(|t| attr(t, "is"))),
            liking: (num(lltr, "min", -100.0), num(lltr, "max", 100.0)),
            actor_traits: list(traits.and_then(|t| attr(t, "x"))),
            target_traits: list(traits.and_then(|t| attr(t, "y"))),
            skill: match sk.and_then(|t| attr(t, "key")).filter(|v| !v.is_empty() && *v != "None") {
                Some(k) if sk.and_then(|t| attr(t, "is")) == Some("True") => k.to_string(),
                Some(k) => format!("~{k}"),
                None => String::new(),
            },
            skill_level: num(sk, "val", -1.0),
            actor_increased: effect("x"),
            actor_reduced: effect("remX"),
            target_increased: effect("y"),
            target_reduced: effect("remY"),
            proc_test: attr(head, "ProcTest").unwrap_or("").to_string(),
            partner: maybe(mb.and_then(|t| attr(t, "part"))),
            wrong_gender: maybe(mb.and_then(|t| attr(t, "wgp"))),
            repetition: maybe(mb.and_then(|t| attr(t, "rep"))),
            betrayed: maybe(mb.and_then(|t| attr(t, "tb"))),
            actor_ages: list(age.and_then(|t| attr(t, "x"))),
            target_ages: list(age.and_then(|t| attr(t, "y"))),
            ltr_override: attr(head, "ltro").and_then(|v| v.parse().ok()).unwrap_or(0.0),
            spec: attr(head, "val").and_then(|v| v.parse().ok()).unwrap_or(0.0),
            commodity: String::new(),
        };
        if rule.spec == 0.0 {
            rule.spec = rule_specificity(&rule, false);
        }
        out.push(rule);
    }
    let mut outcomes = Vec::new();
    let mut rest = rules;
    while let Some(a) = rest.find("<RHS ") {
        let head_end = rest[a..].find('>').map_or(rest.len(), |e| a + e);
        let head = &rest[a..head_end];
        let end = rest[head_end..].find("</RHS>").map_or(rest.len(), |e| head_end + e);
        let inner = &rest[head_end..end];
        rest = &rest[end..];
        let hex = |v: Option<&str>| v.and_then(|v| u32::from_str_radix(v.trim().trim_start_matches("0x"), 16).ok()).unwrap_or(0);
        let bits = tag(inner, "LTRBits");
        outcomes.push(SocialOutcome {
            result: attr(head, "com").unwrap_or("").to_string(),
            amount: tag(inner, "TUN").and_then(|t| attr(t, "val")).and_then(|v| v.parse().ok()).unwrap_or(40.0),
            bits_add: hex(bits.and_then(|t| attr(t, "val"))),
            bits_remove: hex(bits.and_then(|t| attr(t, "rem"))),
            charisma: tag(inner, "TUN").and_then(|t| attr(t, "charInc")).and_then(|v| v.parse().ok()).unwrap_or(-1.0),
            learn_random: tag(inner, "TUN").and_then(|t| attr(t, "is")).is_some_and(|v| v.eq_ignore_ascii_case("true")),
            teaches: ["x", "y"].map(|k| tag(inner, "Trait").and_then(|t| attr(t, k)).unwrap_or("").to_string()),
            topics: ["x", "y", "teo"].map(|k| tag(inner, "Topic").and_then(|t| attr(t, k)).unwrap_or("").to_string()),
        });
    }
    (out, outcomes)
}

/// The short-term contexts (the `Socializing` table's `<STC>` rows; the first is the defaults).
pub fn stc_infos(xml: &str) -> Vec<StcInfo> {
    let rows = records(xml, "STC");
    rows.iter()
        .skip(1)
        .filter(|r| r.get("Commodity").is_some_and(|c| !c.is_empty()))
        .map(|r| {
            let num = |k: &str| r.get(k).and_then(|v| v.trim().parse::<f32>().ok()).unwrap_or(0.0);
            StcInfo {
                name: r.get("Name").cloned().unwrap_or_default(),
                commodity: r.get("Commodity").cloned().unwrap_or_default(),
                min: num("RangeMin"),
                max: num("RangeMax"),
                x2: num("X2"),
                x3: num("X3"),
                y: [num("Y1"), num("Y2"), num("Y3")],
                decay_above: num("LTRDecayFromAbove"),
                decay_below: num("LTRDecayFromBelow"),
                mood_to_accept: num("MoodThresholdForAcceptRequest"),
                charisma: num("CharismaIncrease"),
            }
        })
        .collect()
}

/// How an object breaks and is repaired, as the game tunes each class (its `RepairableComponent`
/// tuning): unbreakable that many hours once new or repaired, then a chance a use (per cent)
/// growing with each time it's broken; the repair's complexity (the Handiness it takes to do it
/// quickest and safest), its time (game minutes, at no skill and at that skill), and the chance
/// of a shock (per cent, likewise), and whether standing in water means one.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct RepairTuning {
    /// The class it's for (`TVCheap`, `ToiletCheap`...).
    pub class: String,
    pub hours_unbreakable: f32,
    pub start_break: f32,
    pub break_increase: f32,
    pub complexity: f32,
    pub min_time: f32,
    pub max_time: f32,
    pub min_shock: f32,
    pub max_shock: f32,
    pub shock_in_puddle: bool,
    /// Handiness points for mending it from broken to whole (`RepairSkillGain`), and for its
    /// never-breaks upgrade (`UpgradeUnbreakable`'s `SkillGainRate`).
    #[serde(default)]
    pub repair_skill: f32,
    #[serde(default)]
    pub upgrade_skill: f32,
}

/// An object class's repair tuning, from its tuning XML (the first of each value; none when it
/// doesn't break).
pub fn repair_tuning(class: &str, xml: &str) -> Option<RepairTuning> {
    let val = |k: &str| -> Option<&str> {
        let at = xml.find(&format!("<{k} value=\""))? + k.len() + 9;
        xml[at..].split('"').next()
    };
    let num = |k: &str| val(k).and_then(|v| v.trim().parse::<f32>().ok());
    let (start, inc) = (num("StartPercentChanceBreak")?, num("PercentChanceBreakIncrease").unwrap_or(0.0));
    if start == 0.0 && inc == 0.0 {
        return None;
    }
    Some(RepairTuning {
        class: class.to_string(),
        hours_unbreakable: num("HoursUnbreakable").unwrap_or(24.0),
        start_break: start,
        break_increase: inc,
        complexity: num("RepairComplexity").unwrap_or(1.0),
        min_time: num("MinRepairTime").unwrap_or(30.0),
        max_time: num("MaxRepairTime").unwrap_or(90.0),
        min_shock: num("MinChanceOfElectrocution").unwrap_or(0.0),
        max_shock: num("MaxChanceOfElectrocution").unwrap_or(0.0),
        shock_in_puddle: val("ShouldShockInPuddle").is_some_and(|v| v.eq_ignore_ascii_case("true")),
        repair_skill: num("RepairSkillGain").unwrap_or(1000.0),
        upgrade_skill: xml.find("<UpgradeUnbreakable>").and_then(|at| {
            let rest = &xml[at..];
            let rest = &rest[rest.find("<SkillGainRate value=\"")? + 22..];
            rest.split('"').next()?.trim().parse::<f32>().ok()
        }).unwrap_or(3600.0),
    })
}

/// How a class of stove or grill cooks (its tuning): food points it adds to what's cooked on it
/// (`ApplianceBonusFoodPoints`), how much likelier the food is to burn there
/// (`ChanceOfRandomFailureMultiplier`), and the chance (per cent) burning sets it alight
/// (`ChanceOfRandomFireAfterFailure`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ApplianceCooking {
    pub class: String,
    pub bonus_points: f32,
    pub failure: f32,
    pub fire: f32,
}

/// A stove's or grill's cooking, from its class's tuning; none when it isn't one.
pub fn appliance_cooking(class: &str, xml: &str) -> Option<ApplianceCooking> {
    let num = |k: &str| -> Option<f32> {
        let at = xml.find(&format!("<{k} value=\""))? + k.len() + 9;
        xml[at..].split('"').next()?.trim().parse().ok()
    };
    Some(ApplianceCooking {
        class: class.to_string(),
        bonus_points: num("ApplianceBonusFoodPoints")?,
        failure: num("ChanceOfRandomFailureMultiplier").unwrap_or(1.0),
        fire: num("ChanceOfRandomFireAfterFailure").unwrap_or(5.0),
    })
}

/// What one of the game's interactions does to needs on a class of object (its interaction
/// tuning, ITUN): each need's `ContinuousFlow` change an hour and its `ImmediateDelta` once,
/// in the order hunger, bladder, energy, social, hygiene, fun.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct InteractionRates {
    /// The object's class (`TVCheap`) and the interaction (`WatchTV`).
    pub class: String,
    pub interaction: String,
    pub per_hour: [f32; 6],
    pub once: [f32; 6],
}

/// The game's interaction tuning (an ITUN's XML) as need changes; none when it changes none.
pub fn interaction_rates(xml: &str) -> Option<InteractionRates> {
    let attr = |tag: &str| -> Option<&str> {
        let at = xml.find(&format!("<{tag} name=\""))? + tag.len() + 8;
        xml[at..].split('"').next()
    };
    // (`...Electronics.TV+WatchTV+Definition` or `...Electronics.PlayComputerGames+Definition`:
    // the interaction's own name; the object's class last of its namespace.)
    let interaction = attr("Interaction")?.trim_end_matches("+Definition").rsplit(['+', '.']).next()?.to_string();
    let class = attr("Object")?.rsplit('.').next()?.to_string();
    let mut r = InteractionRates { class, interaction, ..Default::default() };
    let mut any = false;
    for change in xml.split("<Change ").skip(1) {
        let val = |k: &str| -> Option<&str> {
            let at = change.find(&format!(" {k}=\""))? + k.len() + 3;
            change[at..].split('"').next()
        };
        let i = match change.split('"').nth(1) {
            Some("Hunger") => 0,
            Some("Bladder") => 1,
            Some("Energy") => 2,
            Some("Social") => 3,
            Some("Hygiene") => 4,
            Some("Fun") => 5,
            _ => continue,
        };
        let Some(v) = val("actual").and_then(|v| v.trim().parse::<f32>().ok()).filter(|v| *v != 0.0) else { continue };
        match val("updateType") {
            Some("ContinuousFlow") => r.per_hour[i] = v,
            Some("ImmediateDelta") => r.once[i] = v,
            _ => continue,
        }
        any = true;
    }
    any.then_some(r)
}

/// One of the game's conversation topics (its `ActiveTopic` rows): how long it lasts once a Sim
/// has it (game hours; 0 as long as what gives it), whether others talk to the Sim about it, and
/// whether a social under it is done only once between two Sims.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct TopicInfo {
    pub name: String,
    pub hours: f32,
    pub for_other: bool,
    pub used_up: bool,
}

/// The game's conversation topics (its `SocializingActionAvailability` table's `ActiveTopic`
/// rows; the first row's values stand for any left out).
pub fn topic_infos(xml: &str) -> Vec<TopicInfo> {
    let field = |row: &str, name: &str| -> Option<String> {
        let (open, close) = (format!("<{name}>"), format!("</{name}>"));
        let a = row.find(&open)? + open.len();
        let b = row[a..].find(&close)?;
        Some(row[a..a + b].trim().to_string()).filter(|v| !v.is_empty())
    };
    let mut out = Vec::new();
    let mut defaults: Option<(f32, bool, bool)> = None;
    let mut rest = xml;
    while let Some(a) = rest.find("<ActiveTopic>") {
        let Some(b) = rest[a..].find("</ActiveTopic>") else { break };
        let row = &rest[a..a + b];
        rest = &rest[a + b..];
        let num = |k: &str| field(row, k).and_then(|v| v.parse::<f32>().ok());
        let d = *defaults.get_or_insert((num("Duration").unwrap_or(0.0), num("AvailableForOtherSim") == Some(1.0), num("UsedUpAfterDoneOnce") == Some(1.0)));
        let Some(name) = field(row, "Name") else { continue };
        out.push(TopicInfo {
            name,
            hours: num("Duration").unwrap_or(d.0),
            for_other: num("AvailableForOtherSim").map_or(d.1, |v| v == 1.0),
            used_up: num("UsedUpAfterDoneOnce").map_or(d.2, |v| v == 1.0),
        });
    }
    out
}

/// Whether a trait the game's socials ask for is the robots' own (their chips and modes), which
/// it asks only of them.
fn bot_trait(t: &str) -> bool {
    t.ends_with("Chip") || t.starts_with("Bot") || t == "RobotHiddenTrait" || t == "CareerCashBooster"
}

/// The game's topics and the socials each offers (its `SocializingActionAvailability` table's
/// `TAA` rows, in order: a `Cat` names a topic, then its `FPA`s are offered to the Sim with it and
/// its `SPA`s to others with them).
pub fn social_topics(xml: &str) -> Vec<(String, String, bool)> {
    let mut out = Vec::new();
    let mut topic = String::new();
    let field = |row: &str, name: &str| -> Option<String> {
        let (open, close) = (format!("<{name}>"), format!("</{name}>"));
        let a = row.find(&open)? + open.len();
        let b = row[a..].find(&close)?;
        Some(row[a..a + b].trim().to_string()).filter(|v| !v.is_empty())
    };
    let mut rest = xml;
    while let Some(a) = rest.find("<TAA>") {
        let Some(b) = rest[a..].find("</TAA>") else { break };
        let row = &rest[a..a + b];
        rest = &rest[a + b..];
        // (A topic's row may name its socials too: Generations' "HasWornCostumeForLongTime".)
        if let Some(cat) = field(row, "Cat") {
            topic = cat;
        }
        if topic.is_empty() {
            continue;
        }
        if let Some(f) = field(row, "FPA") {
            out.push((topic.clone(), f, true));
        }
        if let Some(s) = field(row, "SPA") {
            out.push((topic.clone(), s, false));
        }
    }
    out
}

/// An attribute's value in a tag's text (`key="..."`).
fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let at = tag.find(&format!(" {name}=\""))? + name.len() + 3;
    let len = tag[at..].find('"')?;
    Some(&tag[at..at + len])
}

/// The text of the first `<name .../>` tag in a body.
fn tag<'a>(body: &'a str, name: &str) -> Option<&'a str> {
    let a = body.find(&format!("<{name} "))?;
    let b = body[a..].find('>')?;
    Some(&body[a..a + b])
}

fn list(v: Option<&str>) -> Vec<String> {
    v.map(|v| v.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()).unwrap_or_default()
}

/// The social interactions in one of the game's `SocialData` tables, named in English by `name`
/// (their text keys).
pub fn social_actions(xml: &str, name: &dyn Fn(&str) -> String) -> Vec<SocialAction> {
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(a) = rest.find("<Action ") {
        let head_end = rest[a..].find('>').map_or(rest.len(), |e| a + e);
        let head = &rest[a..head_end];
        let Some(close) = rest[head_end..].find("</Action>") else { break };
        let body = &rest[head_end..head_end + close];
        rest = &rest[head_end + close..];
        let Some(key) = attr(head, "key") else { continue };
        // (Its availability: `<AA>`, or with attributes, `<AA oaend="1">`.)
        let aa = body.find("<AA>").or_else(|| body.find("<AA ")).and_then(|s| body[s..].find("</AA>").map(|e| &body[s..s + e])).unwrap_or("");
        let age = tag(aa, "AGE");
        let available = tag(aa, "Available");
        let graph = tag(body, "Graph");
        let text = tag(body, "Text").and_then(|t| attr(t, "key")).unwrap_or(key);
        let liking = tag(aa, "ALTR").and_then(|t| Some((attr(t, "min")?.parse().ok()?, attr(t, "max")?.parse().ok()?)));
        let (rules, outcomes) = social_rules(body);
        let misc = tag(body, "Misc");
        out.push(SocialAction {
            key: key.to_string(),
            name: Some(name(text)).filter(|n| !n.is_empty()).unwrap_or_else(|| key.to_string()),
            tone: attr(head, "com").unwrap_or("").to_string(),
            actor_ages: list(age.and_then(|t| attr(t, "x"))),
            target_ages: list(age.and_then(|t| attr(t, "y"))),
            autonomous: available.and_then(|t| attr(t, "auto")) == Some("True"),
            user_only: available.and_then(|t| attr(t, "udo")) == Some("True"),
            target_traits: list(tag(aa, "AKTT").and_then(|t| attr(t, "val"))),
            keen: list(tag(aa, "ATE").and_then(|t| attr(t, "val"))),
            restrict: list(tag(aa, "ATR").and_then(|t| attr(t, "val"))),
            restrict_auto: list(tag(aa, "ATRA").and_then(|t| attr(t, "val"))),
            required: list(tag(aa, "ATREQ").and_then(|t| attr(t, "val"))).into_iter().filter(|t| !bot_trait(t)).collect(),
            liking,
            test: tag(aa, "ProcTest").and_then(|t| attr(t, "key")).unwrap_or("").to_string(),
            graph: graph.and_then(|t| attr(t, "val")).unwrap_or("").to_string(),
            suite: graph.and_then(|t| attr(t, "suite")).unwrap_or("").to_string(),
            topics: Vec::new(),
            speech_act: tag(body, "SA").and_then(|t| attr(t, "key")).filter(|v| *v != "None").unwrap_or("").to_string(),
            chances: misc.and_then(|t| attr(t, "c")).and_then(|v| v.parse().ok()).unwrap_or(2),
            recharges: misc.and_then(|t| attr(t, "r")).and_then(|v| v.parse().ok()).unwrap_or(2),
            jealousy: misc.and_then(|t| attr(t, "JL")).map_or(0, |v| match v {
                "Low" => 1,
                "Medium" => 2,
                "High" => 3,
                _ => 0,
            }),
            rules,
            outcomes,
            bits: tag(body, "AD").and_then(|t| attr(t, "val")).and_then(|v| u32::from_str_radix(v.trim().trim_start_matches("0x"), 16).ok()).unwrap_or(0),
        });
    }
    out
}

/// One of the game's idle animations (its `Idles` tuning): its clips (a start, a loop and a stop,
/// or one), how likely it is among its fellows, the ages it's for (the table's letters: C, T,
/// Y, A, E, and the pets'), and the thought balloon list it may show.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct IdleAnim {
    pub clips: Vec<String>,
    pub probability: u32,
    pub ages: Vec<String>,
    pub balloon: String,
    /// Only for Sims with this trait (the game's trait name; empty: anyone).
    #[serde(default)]
    pub trait_required: String,
}

/// The game's idle tables: the everyday standing idles, and those by mood flavour (`Sad`,
/// `Happy`...), trait (`Neurotic`...) and moodlet (`Hungry`, `HasToPee`...).
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct IdleTables {
    /// The facial expressions by kind (`FacialHappy`, `FacialSad`...): each clip and its weight.
    #[serde(default)]
    pub faces: Vec<(String, Vec<(String, f32)>)>,
    /// The reactions (`Shocked`, `SmellsBad`, `PointLaugh`, `Cry`...): each one's clips.
    #[serde(default)]
    pub reactions: Vec<(String, Vec<IdleAnim>)>,
    pub standing: Vec<IdleAnim>,
    pub mood: Vec<(String, Vec<IdleAnim>)>,
    pub traits: Vec<(String, Vec<IdleAnim>)>,
    pub buffs: Vec<(String, Vec<IdleAnim>)>,
}

/// An idle table's rows, grouped under the row that names them (`key`; the rows after it
/// without a name are more of its idles). The first row holds the defaults the others leave
/// out. With no `key`, one group.
fn idle_rows(xml: &str, row: &str, key: &str) -> Vec<(String, Vec<IdleAnim>)> {
    let rows = records(xml, row);
    let Some(defaults) = rows.first().cloned() else { return Vec::new() };
    let field = |r: &HashMap<String, String>, k: &str| r.get(k).filter(|v| !v.is_empty()).or_else(|| defaults.get(k)).cloned().unwrap_or_default();
    let mut out: Vec<(String, Vec<IdleAnim>)> = Vec::new();
    if key.is_empty() {
        out.push((String::new(), Vec::new()));
    }
    for r in rows.iter().skip(1) {
        let name = if key.is_empty() { String::new() } else { r.get(key).cloned().unwrap_or_default() };
        if !name.is_empty() {
            out.push((name, Vec::new()));
        }
        let anim = r.get("AnimationName").cloned().unwrap_or_default();
        let Some(group) = out.last_mut() else { continue };
        // (Create a Sim's alone: the trait's preview there.)
        if anim.is_empty() || field(r, "CASOnly") == "True" {
            continue;
        }
        let trait_required = field(r, "TraitRequired");
        // (A looping one, named by its state machine (`wedding_genericClap`, "Looping, 15, 30"):
        // its clips, `a_wedding_genericClap_start_x`, the loop a few times, the stop.)
        let looping = r.get("AnimationType").is_some_and(|t| t.starts_with("Looping")) && !anim.contains(',') && !anim.starts_with("a_");
        let clips: Vec<String> = if looping {
            let n = anim.trim();
            vec![format!("a_{n}_start_x"), format!("a_{n}_loop_x"), format!("a_{n}_loop_x"), format!("a_{n}_loop_x"), format!("a_{n}_stop_x")]
        } else {
            anim.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
        };
        group.1.push(IdleAnim {
            clips,
            probability: field(r, "AnimationProbability").parse().unwrap_or(1),
            ages: field(r, "AgesSpeciesAllowed").split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect(),
            balloon: r.get("ThoughtBalloon").cloned().unwrap_or_default(),
            trait_required: if trait_required == "Unknown" { String::new() } else { trait_required },
        });
    }
    out.retain(|g| !g.1.is_empty());
    out
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct BalloonTable {
    pub idle: HashMap<String, Vec<BalloonEntry>>,
    pub social: HashMap<String, Vec<BalloonEntry>>,
    pub topic: HashMap<String, Vec<BalloonEntry>>,
    pub random: HashMap<String, Vec<BalloonEntry>>,
}

impl BalloonTable {
    /// A list by key from any of the tables (the order references are looked up in).
    pub fn list(&self, key: &str) -> Option<&Vec<BalloonEntry>> {
        self.idle.get(key).or_else(|| self.topic.get(key)).or_else(|| self.random.get(key)).or_else(|| self.social.get(key))
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct GameDataBaked {
    pub version: u32,
    /// The game's wishes: their types, dream trees and tables (`dnp`).
    #[serde(default)]
    pub dnp: crate::dnp::DnpData,
    /// The idle animations Sims play standing about (the game's `Idles`): by trait, moodlet and
    /// mood, and the everyday ones.
    #[serde(default)]
    pub idles: IdleTables,
    /// The game's social interactions (its `SocialData` tables).
    #[serde(default)]
    pub socials: Vec<SocialAction>,
    /// The conversation topics they're offered under.
    #[serde(default)]
    pub social_topics: Vec<TopicInfo>,
    /// How each class of object breaks and is repaired.
    #[serde(default)]
    pub repairs: Vec<RepairTuning>,
    /// What the game's interactions do to needs on each class of object, and how much faster
    /// each class of bed restores energy (its `EnergyMultiplier`).
    #[serde(default)]
    pub interaction_rates: Vec<InteractionRates>,
    #[serde(default)]
    pub energy_multipliers: Vec<(String, f32)>,
    /// What each class of object adds to the look of a room (its `EnvironmentScore`).
    #[serde(default)]
    pub environment_scores: Vec<(String, f32)>,
    /// How each class of stove and grill cooks.
    #[serde(default)]
    pub appliance_cooking: Vec<ApplianceCooking>,
    /// The game's general social rules and its short-term contexts.
    #[serde(default)]
    pub general_rules: Vec<SocialRule>,
    #[serde(default)]
    pub stcs: Vec<StcInfo>,
    /// The socials offered in each context and relationship.
    #[serde(default)]
    pub social_menus: Vec<SocialMenu>,
    pub buffs: Vec<BuffInfo>,
    pub traits: Vec<TraitInfo>,
    pub skills: Vec<SkillInfo>,
    /// The instruments' compositions.
    #[serde(default)]
    pub compositions: Vec<CompositionInfo>,
    /// The hot beverage machine's drinks.
    #[serde(default)]
    pub drinks: DrinkNames,
    pub careers: Vec<CareerInfo>,
    pub patterns: Vec<PatternInfo>,
    pub balloons: BalloonTable,
    pub opportunities: Vec<OpportunityInfo>,
    pub plants: Vec<PlantInfo>,
    pub roofs: Vec<RoofPattern>,
    pub collectibles: Vec<CollectibleInfo>,
    /// What an analyzed space rock turns out to be (`RockGemMetal`'s `RockNames`).
    #[serde(default)]
    pub rock_names: Vec<RockName>,
    pub spawners: Vec<SpawnerInfo>,
    /// The build catalogue's fences.
    pub fences: Vec<FenceStyle>,
    /// Its staircases and railings (their pieces in `fences.pack` too).
    #[serde(default)]
    pub stair_styles: Vec<StairStyle>,
    #[serde(default)]
    pub rail_styles: Vec<RailStyle>,
    /// The Pets pack's minor pets (`MinorPets`): turtles, snakes, lizards, rodents and birds.
    #[serde(default)]
    pub minor_pets: Vec<MinorPetInfo>,
    /// The game's own Buy-mode collections (`read_collections`), their names in English, their
    /// icons stored as `collection_icon_name`.
    #[serde(default)]
    pub collections: Vec<CollectionInfo>,
    /// Blueprint mode's rooms (`bp…` objects' `Blueprint` XML).
    #[serde(default)]
    pub blueprints: Vec<BlueprintInfo>,
    /// Its foundations' and decks' styles (CFND).
    #[serde(default)]
    pub foundation_styles: Vec<FoundationStyle>,
    /// Each object's effect slots (model space): where showers spray, fountains gush and
    /// fires burn.
    pub fx_slots: Vec<(crate::types::Key, Vec<[f32; 3]>)>,
    /// Counter sinks' bowls (model space): their points under the taps, the counter they're set
    /// in cut away over them (`s3formats::object::object_basin`).
    #[serde(default)]
    pub basins: Vec<(crate::types::Key, Vec<[f32; 3]>)>,
    /// Each object's routing slots (model space): where Sims stand to use it, by slot number,
    /// and the way they face.
    pub route_slots: Vec<(crate::types::Key, Vec<(u8, [f32; 3], [f32; 3])>)>,
    pub lifetime_wishes: Vec<LifetimeWishInfo>,
    /// The Writing skill's tuning (`kLengthRomanceMin`, `kRoyaltyRomanceMax`, `kRateBasePPM`,
    /// `kQualityLevel5ChanceHit`...).
    pub writing: HashMap<String, f32>,
    /// Titles for the books Sims write, by genre (`Fiction`, `SciFi`, `Romance`...).
    pub book_titles: Vec<(String, Vec<String>)>,
    /// The skill books (`Books`' `BookSkill` rows).
    #[serde(default)]
    pub skill_books: Vec<SkillBookInfo>,
    /// The books read for their own sake (`Books`' `BookGeneral` rows).
    #[serde(default)]
    pub novels: Vec<NovelInfo>,
    /// The base game's Lessons.
    #[serde(default)]
    pub lessons: Vec<LessonInfo>,
    /// Photography's subjects and collections (`photosubjects`).
    #[serde(default)]
    pub photo_subjects: Vec<PhotoSubject>,
    #[serde(default)]
    pub photo_collections: Vec<PhotoCollection>,
    pub recipes: Vec<RecipeInfo>,
    /// The Seasons tuning (`Seasons` table and SeasonsManager's managers).
    pub seasons: SeasonsTuning,
    /// The catalogue's trees, shrubs and flowers drawn by SpeedTree (no models of their own):
    /// each OBJD with its species' billboard, to plant in Build mode.
    pub garden: Vec<(crate::types::Key, crate::types::TreeKindBaked)>,
    /// The catalogue objects that can be stolen (their OBJDs' flag), by OBJD instance, sorted.
    #[serde(default)]
    pub stealable: Vec<u64>,
    /// The ingredients, of the kinds there are (the game's `ItemTypes` tree).
    #[serde(default)]
    pub ingredients: Vec<IngredientInfo>,
    /// What goes on what: each catalogue object's slot placement flags (its OBJD's: the slot
    /// sizes it fits, 0x08 small, 0x10 medium, 0x20 large; the surfaces it needs, 0xC0000; the
    /// slots of its own for chairs 0x200, sinks 0x400, barstools 0x1000, dishwashers 0x2000) and
    /// each surface's container slots (model space, with theirs), by OBJD instance, sorted.
    #[serde(default)]
    pub placement: Vec<(u64, u32)>,
    #[serde(default)]
    pub surfaces: Vec<(u64, Vec<SurfaceSlot>)>,
    /// What each catalogue object's preview says it does (its OBJD's moodlet, degree and topic
    /// ratings: `s3formats::object::ObjdRatings`), by OBJD instance, sorted.
    #[serde(default)]
    pub ratings: Vec<(u64, ObjectRatings)>,
    /// Each horse jump class's tuning (its `kJumpTuning`), by class name.
    #[serde(default)]
    pub horse_jumps: Vec<HorseJumpTuning>,
    /// The Equestrian Center's competitions (`EquestrianCenter`'s data: its `Scoring` and
    /// `SkillValues` tables).
    #[serde(default)]
    pub equestrian: EquestrianTables,
}

/// The Equestrian Center's competition tables, as its data sheet has them: each place's score
/// needed and prize, by competition (`Racing`, `Jumping`, `CrossCountry`: 0, 1, 2) and level
/// (`Beginner`, `Advanced`, `International`: 0, 1, 2); and each skill level's bonus to a leg's
/// score for the rider's Riding and the horse's Racing and Jumping, and the rider's Riding's lift
/// to a pace's chance (`RidingSkillToneMultiplier`).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct EquestrianTables {
    pub scoring: Vec<EquestrianPlace>,
    pub skills: Vec<EquestrianSkillRow>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct EquestrianPlace {
    pub kind: u8,
    pub level: u8,
    pub place: u8,
    pub score: i32,
    pub money: i32,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct EquestrianSkillRow {
    pub level: u8,
    pub riding: i32,
    pub racing: i32,
    pub jumping: i32,
    pub tone: f32,
}

/// The Equestrian Center's tables from its data sheet (rows left blank, the sheet's defaults,
/// skipped).
pub fn equestrian_tables(xml: &str) -> EquestrianTables {
    let kind = |s: &str| ["Racing", "Jumping", "CrossCountry"].iter().position(|k| k.eq_ignore_ascii_case(s.trim())).map(|i| i as u8);
    let level = |s: &str| ["Beginner", "Advanced", "International"].iter().position(|k| k.eq_ignore_ascii_case(s.trim())).map(|i| i as u8);
    let int = |r: &HashMap<String, String>, k: &str| r.get(k).and_then(|v| v.trim().parse::<i32>().ok());
    let scoring = records(xml, "Scoring")
        .iter()
        .filter_map(|r| {
            Some(EquestrianPlace {
                kind: kind(r.get("CompetitionType")?)?,
                level: level(r.get("CompetitionLevel")?)?,
                place: int(r, "Place")? as u8,
                score: int(r, "ScoreRequired")?,
                money: int(r, "MoneyReward").unwrap_or(0),
            })
        })
        .collect();
    let skills = records(xml, "SkillValues")
        .iter()
        .filter_map(|r| {
            Some(EquestrianSkillRow {
                level: int(r, "Level")? as u8,
                riding: int(r, "RidingSkill").unwrap_or(0),
                racing: int(r, "RacingSkill").unwrap_or(0),
                jumping: int(r, "JumpingSkill").unwrap_or(0),
                tone: r.get("RidingSkillToneMultiplier").and_then(|v| v.trim().parse::<f32>().ok()).unwrap_or(1.0),
            })
        })
        .collect();
    EquestrianTables { scoring, skills }
}

/// How a horse jump goes, as the game tunes each kind of obstacle (`HorseJumpTuning`): the
/// chances of a clean jump and of a scrape over by the horse's Jumping level (0 to 10, the rest
/// a refusal), the roll's lift from its rider's Riding (by level) and the two's mood, and its
/// weight for a horse that hates jumping; Jumping points for a clean jump and a scrape, Riding
/// points the rider's; how tiring it is by level; whether a scrape over looks clean, and sets
/// the rider alight (a fire jump).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct HorseJumpTuning {
    pub class: String,
    pub high: Vec<f32>,
    pub low: Vec<f32>,
    pub ride_skill: Vec<f32>,
    pub mood: f32,
    pub hates_jumping: f32,
    pub high_gain: f32,
    pub low_gain: f32,
    pub rider_high_gain: f32,
    pub rider_low_gain: f32,
    pub fatigue: Vec<f32>,
    pub high_anim_always: bool,
    pub fire_on_low: bool,
}

/// A horse jump class's tuning from its tuning XML (none where it's not one): its `kJumpTuning`, or
/// an oxer's or triple bars' as it stands high (`kHighTuning`; `tag` another).
pub fn horse_jump_tuning(class: &str, xml: &str) -> Option<HorseJumpTuning> {
    horse_jump_tuning_of(class, xml, "kJumpTuning").or_else(|| horse_jump_tuning_of(class, xml, "kHighTuning"))
}

pub fn horse_jump_tuning_of(class: &str, xml: &str, tag: &str) -> Option<HorseJumpTuning> {
    let at = xml.find(&format!("<{tag}>"))?;
    let xml = &xml[at..];
    let xml = &xml[..xml.find(&format!("</{tag}>")).unwrap_or(xml.len())];
    let val = |k: &str| -> Option<&str> {
        let at = xml.find(&format!("<{k} value=\""))? + k.len() + 9;
        xml[at..].split('"').next()
    };
    let num = |k: &str| val(k).and_then(|v| v.trim().parse::<f32>().ok()).unwrap_or(0.0);
    let list = |k: &str| val(k).map(|v| v.split(',').filter_map(|x| x.trim().parse::<f32>().ok()).collect::<Vec<_>>()).unwrap_or_default();
    let flag = |k: &str| val(k).is_some_and(|v| v.trim().eq_ignore_ascii_case("true"));
    let high = list("HighSuccessChances");
    (!high.is_empty()).then(|| HorseJumpTuning {
        class: class.to_string(),
        high,
        low: list("LowSuccessChances"),
        ride_skill: list("RideSkillModifier"),
        mood: num("MoodModifier"),
        hates_jumping: num("HatesJumpingModifier"),
        high_gain: num("HighSuccessGain"),
        low_gain: num("LowSuccessGain"),
        rider_high_gain: num("RiderHighSuccessGain"),
        rider_low_gain: num("RiderLowSuccessGain"),
        fatigue: list("FatigueModifiers"),
        high_anim_always: flag("HighSuccessAnimAlways"),
        fire_on_low: flag("SimCatchesFireOnLowSuccess"),
    })
}

/// An object's catalogue ratings: the moodlet it gives (1 Comfy, 2 Well Rested, 3 Enjoying
/// Music) and how much (1 to 3: "+" to "+++"), and its topics (the game's `Moodlet` table's
/// effects) with their ratings (11: "+ skill"; 0: the name alone).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct ObjectRatings {
    pub icon: u8,
    pub degree: u8,
    pub topics: Vec<(u8, u8)>,
}

/// A container slot things can be put in: where (model space), facing (its turn about up), and
/// its flags (what fits).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct SurfaceSlot {
    pub pos: [f32; 3],
    pub yaw: f32,
    pub flags: u32,
}

/// Slot flags: sizes, surface kinds, the special slots (chairs, sinks, barstools; dishwashers).
pub const SLOT_SIZES: u32 = 0x38;
pub const SLOT_KINDS: u32 = 0x000C_0000;
pub const SLOT_SPECIAL: u32 = 0x1600;
pub const SLOT_UNDER_COUNTER: u32 = 0x2000;

/// Whether an object with these slot placement flags fits a slot with these, as the premade
/// lots have them: a chair in a chair slot, a sink in a sink slot (and nothing else in those);
/// otherwise by size (a computer's or a TV's, `0x1`, a large one) and, where the object needs
/// one, the kind of surface.
pub fn slot_fits(obj: u32, slot: u32) -> bool {
    let special = obj & SLOT_SPECIAL | if obj & SLOT_SIZES == 0 { obj & SLOT_UNDER_COUNTER } else { 0 };
    if special != 0 {
        return slot & special != 0;
    }
    if slot & SLOT_SPECIAL != 0 {
        return false;
    }
    let size = if obj & SLOT_SIZES != 0 { obj & SLOT_SIZES } else if obj & 1 != 0 { 0x20 } else { return false };
    slot & size != 0 && (obj & SLOT_KINDS == 0 || slot & obj & SLOT_KINDS != 0)
}

/// An ingredient: a base game row of `ingredients`, or a fish of `Fishing`. What kind of thing it
/// is (the game's `ItemTypes`, by `Parent`: a Tomato a Vegetable, a Minnow a Fish), and what
/// the grocery asks for it.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct IngredientInfo {
    /// `Tomato`, `Hot Dogs`, `Minnow`; or a kind of them (`Vegetable`, `Fish`, `Ingredient`).
    pub key: String,
    pub name: String,
    /// The kind it's of (`ROOT` at the top).
    pub parent: String,
    /// A kind of ingredient, not one in itself.
    pub kind: bool,
    pub price: i32,
    /// Sold at the grocery.
    pub can_buy: bool,
    /// A plant's produce: the grocery asks its quality's price for it.
    pub grown: bool,
    /// The grocery's tab for it (`Meat`, `Produce`, `Fish`).
    pub tab: String,
    /// As fertilizer: what it adds to a plant's day, and for how many days (`Fertilizer_Value`,
    /// `Fertilizer_Days`; none where they're empty).
    #[serde(default)]
    pub fertilizer: Option<(f32, u32)>,
    /// The animals that eat it off the ground (`PetSpeciesThatCanEatOffGround`: `AllDogs`,
    /// `Cats`, `Horses`, `AB` the deer, `AllAvailable`), and off the plant.
    #[serde(default)]
    pub pets_eat: Vec<String>,
    #[serde(default)]
    pub pets_graze: Vec<String>,
    /// What it adds to a nectar's worth, a fruit (`Nectar_Value`; 0 for what isn't one).
    #[serde(default)]
    pub nectar: i32,
}

/// The seasons' weather, from the game's `Seasons` table: temperatures through the day, how
/// quickly snow melts or freezes, and each kind of weather's chances; plus the ground cover
/// tuning (`SeasonsManager+TerrainCoverManager`). Seasons are `Summer`, `Fall`, `Winter`,
/// `Spring`.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct SeasonsTuning {
    /// Each season's temperatures (°F), morning, noon, evening and night, each {min, max}.
    pub temperature: Vec<(String, [[f32; 2]; 4])>,
    /// {temperature (°F), rate per hour}: negative freezes (ponds), positive melts (snow).
    pub freeze_melt: Vec<[f32; 2]>,
    pub weather: Vec<WeatherProfile>,
    /// `TerrainCoverManager` values (`kSnowAccumulationTime`, `kRainDryTime`...).
    pub cover: HashMap<String, Vec<f32>>,
}

/// A kind of weather in a season: `Sunny`, `Rain`, `Snow`, `Fog`, `Hail`.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct WeatherProfile {
    pub kind: String,
    pub season: String,
    pub weight: f32,
    /// How long it lasts (hours).
    pub min_length: f32,
    pub max_length: f32,
    /// The temperatures it comes at (°F).
    pub min_temp: f32,
    pub max_temp: f32,
    /// Light, moderate and heavy (precipitation).
    pub intensity: [f32; 3],
}

/// Meal times a recipe is cooked for (`RecipeInfo::meals`).
pub const MEAL_BREAKFAST: u8 = 1;
pub const MEAL_BRUNCH: u8 = 2;
pub const MEAL_LUNCH: u8 = 4;
pub const MEAL_DINNER: u8 = 8;
pub const MEAL_DESSERT: u8 = 16;

/// A recipe: a base game row of `RecipeMasterList` that's cooked as a meal, or one of its
/// snacks (the fridge's "Have Quick Meal..." menu: cereal, juice...), after the meals.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct RecipeInfo {
    /// `Spaghetti`, `GoopyCarbonara`...
    pub key: String,
    pub name: String,
    /// The Cooking level it takes.
    pub level: u8,
    /// Known once a Sim reaches its level (the rest are learned from recipe books).
    pub auto: bool,
    /// The meal times it's for (`MEAL_*` bits).
    pub meals: u8,
    pub vegetarian: bool,
    /// What it costs at a restaurant.
    pub cost: i32,
    pub ingredients: Vec<String>,
    /// The serving dish full, half-full and emptied, and a plateful and the empty plate: models in
    /// `food.pack` (each key's group is its geometry state's hash).
    pub group: Option<crate::types::Key>,
    pub group_half: Option<crate::types::Key>,
    pub group_empty: Option<crate::types::Key>,
    /// What its recipe book costs at the bookstore (0: there's none).
    pub book_price: i32,
    pub single: Option<crate::types::Key>,
    pub single_half: Option<crate::types::Key>,
    pub single_empty: Option<crate::types::Key>,
    /// A snack, taken out of the fridge rather than cooked (no meal times of its own).
    #[serde(default)]
    pub snack: bool,
    /// Heated in a microwave (the Microwave Meal).
    #[serde(default)]
    pub microwave: bool,
    /// Its ingredients prepared at a food processor where the lot has one (`Allows_Food_Processor`).
    #[serde(default)]
    pub food_processor: bool,
    /// Whether it's made for one ("Have Dinner...") and for a group ("Serve Dinner...").
    #[serde(default)]
    pub for_one: bool,
    #[serde(default)]
    pub for_group: bool,
}

/// A lifetime wish: one of the base game's "Lifetime Dreams" (`DreamsAndPromisesNodes`), with
/// its fulfillment score from `DreamNodeInstanceDefaults`.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct LifetimeWishInfo {
    pub id: u32,
    /// The game's check for it, e.g. `NSimoleonsInCashMajorDreamCheckFunction` (empty for a
    /// few that are fulfilled by an event instead).
    pub check: String,
    /// The number it asks for (simoleons, friends, career level), when it takes one.
    pub number: f32,
    pub icon: String,
    /// Fulfillment score: a tenth of the lifetime happiness it's worth.
    pub score: u32,
}

/// What kind of find a collectible is.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum CollectKind {
    Gem,
    Metal,
    SpaceRock,
    Butterfly,
    Beetle,
    Fish,
}

/// What a space rock analyzed turns out to be (a row of `RockNames`): its key, its name, and what
/// the rock's worth is multiplied by.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct RockName {
    pub key: String,
    pub name: String,
    pub multiplier: f32,
}

/// Something to find about town: a gem, metal, space rock, insect or fish (base game rows of the
/// `RockGemMetal`, `Insects` and `Fishing` tables).
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct CollectibleInfo {
    /// The tables' key ("Ruby", "ButterflyMoth", "Minnow").
    pub key: String,
    pub name: String,
    pub kind: CollectKind,
    pub min_price: i32,
    pub max_price: i32,
    pub rarity: String,
    /// The skill level needed to find it (fishing for fish).
    pub level: u8,
    /// The catalogue object showing it (by instance name): "Gem", "Metal", "MeteorMedium",
    /// "fishMinnow"...
    pub model: String,
    /// A fish's preferred bait: the ingredient or fish it bites on most ("Apple", "Minnow").
    #[serde(default)]
    pub bait: String,
    /// A fish's weights (lb), lightest to heaviest, and whether one can grow heavier still.
    #[serde(default)]
    pub weight: (f32, f32),
    #[serde(default)]
    pub over_max: bool,
}

/// What a spawner (placed on lots by the world builders) turns up, by its script class.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SpawnerInfo {
    /// The spawner's class ("RockGemMetalSpawner11", "InsectSpawner3", "FishingSpawner6").
    pub class: String,
    /// Collectible keys with relative weights ("None" = nothing).
    pub items: Vec<(String, f32)>,
    /// How many can be lying about at once.
    pub capacity: u8,
    /// Hours between finds.
    pub hours: (f32, f32),
}

/// A roof pattern from the build catalogue.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct RoofPattern {
    pub name: String,
    /// The roof material's diffuse map: an atlas of the field of tiles with the ridge and hip
    /// pieces stamped over it.
    pub texture: crate::types::Key,
    /// Just the field of tiles (covering [`ROOF_ATLAS_METRES`] square), for repeating over a
    /// roof (see [`roof_tile`]).
    pub tile: crate::types::Key,
}

/// How much roof (metres) a roof atlas covers.
pub const ROOF_ATLAS_METRES: f32 = 3.0;

/// The plain field of tiles from a roof atlas (covering as much roof as the atlas). The field
/// repeats along one axis or both, and the ridge and hip pieces sit over parts of it, so the
/// median of every repeat of each pixel leaves just the tiles.
pub fn roof_tile(atlas: &s3formats::dds::Rgba) -> Option<s3formats::dds::Rgba> {
    let (w, h) = (atlas.width, atlas.height);
    if w < 64 || h < 64 {
        return None;
    }
    let lum: Vec<f32> = atlas.data.chunks_exact(4).map(|p| p[0] as f32 * 0.3 + p[1] as f32 * 0.59 + p[2] as f32 * 0.11).collect();
    // The repeat along an axis: the shift (16 px or more) where the atlas best matches itself,
    // if that's clearly better than shifts in general; with how much better (lower is clearer).
    let period = |horizontal: bool| -> Option<(usize, f32)> {
        let n = if horizontal { w } else { h };
        let diff = |p: usize| {
            let (mut sum, mut cnt) = (0.0f32, 0usize);
            let (xs, ys) = if horizontal { (w - p, h) } else { (w, h - p) };
            for y in (0..ys).step_by(2) {
                for x in (0..xs).step_by(2) {
                    let (x2, y2) = if horizontal { (x + p, y) } else { (x, y + p) };
                    sum += (lum[y * w + x] - lum[y2 * w + x2]).abs();
                    cnt += 1;
                }
            }
            sum / cnt.max(1) as f32
        };
        let diffs: Vec<f32> = (0..=n / 2).map(|p| if p >= 15 { diff(p) } else { 0.0 }).collect();
        let mut sorted: Vec<f32> = diffs[16..].to_vec();
        sorted.sort_by(|a, b| a.total_cmp(b));
        let med = sorted[sorted.len() / 2].max(1e-3);
        (16..n / 2)
            .filter(|&p| diffs[p] <= diffs[p - 1] && diffs[p] <= diffs[p + 1] && diffs[p] < 0.85 * med)
            .min_by(|&a, &b| diffs[a].total_cmp(&diffs[b]))
            .map(|p| (p, diffs[p] / med))
    };
    let (mut px, mut py) = (period(true), period(false));
    // The clearer repeat, and the other only when it's clear too.
    match (px, py) {
        (Some(x), Some(y)) if x.1 <= y.1 && y.1 >= 0.8 => py = None,
        (Some(x), Some(y)) if y.1 < x.1 && x.1 >= 0.8 => px = None,
        _ => {}
    }
    let tx = px.map_or(w, |p| p.0);
    let ty = py.map_or(h, |p| p.0);
    let (kx, ky) = (w / tx, h / ty);
    let mut tile = vec![0u8; tx * ty * 4];
    let mut samples: Vec<u8> = Vec::with_capacity(kx * ky);
    for y in 0..ty {
        for x in 0..tx {
            for c in 0..4 {
                samples.clear();
                for j in 0..ky {
                    for i in 0..kx {
                        samples.push(atlas.data[((y + j * ty) * w + x + i * tx) * 4 + c]);
                    }
                }
                samples.sort_unstable();
                tile[(y * tx + x) * 4 + c] = samples[samples.len() / 2];
            }
        }
    }
    // Repeated over the atlas's area again, at 256 x 256.
    let (rx, ry) = (((w as f32 / tx as f32).round() as usize).max(1), ((h as f32 / ty as f32).round() as usize).max(1));
    let size = 256usize;
    let mut data = vec![0u8; size * size * 4];
    for y in 0..size {
        for x in 0..size {
            let sx = (x * tx * rx / size) % tx;
            let sy = (y * ty * ry / size) % ty;
            let o = (y * size + x) * 4;
            data[o..o + 4].copy_from_slice(&tile[(sy * tx + sx) * 4..(sy * tx + sx) * 4 + 4]);
        }
    }
    Some(s3formats::dds::Rgba { width: size, height: size, data })
}


impl GameDataBaked {
    pub fn buff(&self, hex: &str) -> Option<&BuffInfo> {
        self.buffs.iter().find(|b| b.hex.eq_ignore_ascii_case(hex))
    }
    pub fn trait_info(&self, hex: &str) -> Option<&TraitInfo> {
        self.traits.iter().find(|t| t.hex.eq_ignore_ascii_case(hex))
    }
    pub fn skill(&self, hex: &str) -> Option<&SkillInfo> {
        self.skills.iter().find(|s| s.hex.eq_ignore_ascii_case(hex))
    }
}

pub fn gamedata_ready(root: &BakeRoot) -> bool {
    let g = root.global_dir();
    crate::PackReader::current(&g.join("icons.pack")) && read_value::<GameDataBaked>(&g.join("gamedata.bin")).is_ok_and(|d| d.version == GAMEDATA_VERSION)
}

pub fn load_gamedata(root: &BakeRoot) -> Option<GameDataBaked> {
    read_value(&root.global_dir().join("gamedata.bin")).ok().filter(|d: &GameDataBaked| d.version == GAMEDATA_VERSION)
}

/// The baked interface icons (PNG bytes by name).
pub struct Icons(PackReader);

impl Icons {
    pub fn open(root: &BakeRoot) -> Option<Self> {
        PackReader::open(&root.global_dir().join("icons.pack")).ok().map(Self)
    }
    /// The PNG of an icon, by name.
    pub fn png(&self, name: &str) -> Option<Vec<u8>> {
        self.0.get(&icon_key(name))
    }
}

pub fn icon_key(name: &str) -> crate::types::Key {
    (T_ICON, 0, s3pkg::fnv64(&name.to_ascii_lowercase()))
}

/// Decodes an icon's PNG into RGBA8 (width, height, pixels).
pub fn decode_icon(png: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let img = crate::bake::decode_png(png)?;
    Some((img.width as u32, img.height as u32, img.data))
}

/// The records of a tuning table: each `<row>` element's child tags and their text.
pub fn records(xml: &str, row: &str) -> Vec<HashMap<String, String>> {
    let (open, close) = (format!("<{row}>"), format!("</{row}>"));
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(a) = rest.find(&open) {
        let body_start = a + open.len();
        let Some(b) = rest[body_start..].find(&close) else { break };
        let body = &rest[body_start..body_start + b];
        let mut f = HashMap::new();
        let mut s = body;
        while let Some(lt) = s.find('<') {
            let Some(gt) = s[lt..].find('>') else { break };
            let tag = &s[lt + 1..lt + gt];
            if tag.starts_with('/') || tag.ends_with('/') || tag.starts_with('!') {
                s = &s[lt + gt + 1..];
                continue;
            }
            let after = &s[lt + gt + 1..];
            let end_tag = format!("</{tag}>");
            match after.find(&end_tag) {
                Some(e) => {
                    let v = after[..e].trim();
                    f.insert(tag.to_string(), unescape(v));
                    s = &after[e + end_tag.len()..];
                }
                None => s = after,
            }
        }
        out.push(f);
        rest = &rest[body_start + b + close.len()..];
    }
    out
}

/// A tuning file's current values: `<kName value="1.5">` → ("kName", 1.5).
fn tuning_values(xml: &str) -> HashMap<String, f32> {
    let cur = xml.split("<Current_Tuning>").nth(1).unwrap_or(xml);
    let cur = cur.split("</Current_Tuning>").next().unwrap_or(cur);
    let mut out = HashMap::new();
    let mut rest = cur;
    while let Some(i) = rest.find("<k") {
        rest = &rest[i + 1..];
        let Some(end) = rest.find('>') else { break };
        let tag = &rest[..end];
        let name = tag.split_whitespace().next().unwrap_or("");
        if let Some(v) = tag.split("value=\"").nth(1).and_then(|v| v.split('"').next()).and_then(|v| v.trim().parse::<f32>().ok()) {
            out.insert(name.to_string(), v);
        }
    }
    out
}

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}

/// Converts the base game's buffs, traits and skills and their icons.
/// The careers' uniforms (`outfits.bin`): each outfit's parts with their designs rendered from
/// the outfit's presets into the texture store, and the meshes of parts the everyday wardrobe
/// doesn't have (`outfits.pack`). Formal wear that isn't everyday wear too (suits, tuxedos,
/// cocktail dresses) joins the wardrobe the same way (`wardrobe.bin`).
/// The face sliders every Sim's face is shaped with, in opposing pairs (a Sim leans one way or
/// the other on each, by their look). The game shapes faces by moving the face's bones: a
/// slider is one bone adjustment (BOND) per age and sex, `<age><sex>FaceDeformations<Slider>`.
pub const FACE_SLIDERS: [(&str, &str); 17] = [
    ("JawWide", "JawThin"),
    ("JawChinScaleUp", "JawChinScaleDown"),
    ("JawChinUp", "JawChinDown"),
    ("MouthWide", "MouthThin"),
    ("MouthOut", "MouthIn"),
    ("TranslateMouthUp", "TranslateMouthDown"),
    ("EyesScaleUp", "EyesScaleDown"),
    ("EyesApart", "EyesIn"),
    ("TranslateEyesUp", "TranslateEyesDown"),
    ("EyesBrowsUp", "EyesBrowsDown"),
    ("NoseScaleUp", "NoseScaleDown"),
    ("NoseWide", "NoseThin"),
    ("NoseUp", "NoseDown"),
    ("NoseTipScaleUp", "NoseTipScaleDown"),
    ("JawCheeksBoneUp", "JawCheeksBoneDown"),
    ("JawCheeksOut", "JawCheeksIn"),
    ("HeadWide", "HeadThin"),
];

/// The age-and-sex prefixes of the face sliders' bone adjustments.
pub const FACE_PREFIXES: [&str; 10] = ["am", "af", "ym", "yf", "em", "ef", "tm", "tf", "cu", "pu"];

/// One bone's adjustment by a face slider (at full strength).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default)]
pub struct FaceBone {
    /// FNV-32 of the bone's name (lowercase).
    pub bone: u32,
    pub offset: [f32; 3],
    pub scale: [f32; 3],
    pub rotation: [f32; 4],
}

/// The face sliders' bone adjustments by age-and-sex prefix: per slider (index into the
/// flattened `FACE_SLIDERS`), its bones.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct FaceBones {
    pub prefix: String,
    pub sliders: Vec<(u8, Vec<FaceBone>)>,
}

/// Create a Sim's preset faces, as the game has them: compound blends (CBLN, `0x051DF2DD`) of its
/// face blends (FACE, `0x0358B08A`), each preset for one region of the face, and each blend's bone
/// adjustments by age-and-sex prefix (`face_presets.bin`).
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct FacePresets {
    pub blends: Vec<FaceBlendBones>,
    pub presets: Vec<FacePreset>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct FaceBlendBones {
    /// The blend's name ("NoseBridgeHeight").
    pub name: String,
    /// Its bones at full strength, by `FACE_PREFIXES` prefix.
    pub bones: Vec<(String, Vec<FaceBone>)>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct FacePreset {
    /// "NosePreset9".
    pub name: String,
    /// Which part of the face: `FACE_EYES` 1, `FACE_NOSE` 2, `FACE_MOUTH` 4, `FACE_HEAD` 640.
    pub region: u32,
    /// The ages and sexes it's for (the game's `CASAgeGenderFlags`).
    pub age_gender: u32,
    /// Its blends (indices into `blends`) and how much of each.
    pub blends: Vec<(u16, f32)>,
    /// Its CBLN's instance (its thumbnails': `face_thumb_name`).
    pub instance: u64,
}

pub const FACE_EYES: u32 = 1;
pub const FACE_NOSE: u32 = 2;
pub const FACE_MOUTH: u32 = 4;
pub const FACE_HEAD: u32 = 640;
pub const FACE_REGIONS: [u32; 4] = [FACE_HEAD, FACE_EYES, FACE_NOSE, FACE_MOUTH];

/// A face (or a pet's body) blend's bone adjustments for the first of its entries whose ages,
/// sexes and species `want` takes, at that entry's weight (its BOND, or the VPXY that names it).
pub fn blend_bones(pkgs: &PackageSet, face: &s3formats::sim::BlendInfo, want: impl Fn(u32) -> bool) -> Vec<FaceBone> {
    let read = |k: &s3pkg::ResourceKey| pkgs.read(k).or_else(|| pkgs.read_ti(k.t, k.i));
    for e in &face.entries {
        for (flags, weight, ki) in &e.bones {
            if !want(*flags) {
                continue;
            }
            let bond = face.keys.get(*ki as usize).and_then(|bk| {
                let d = read(bk)?;
                if bk.t == s3formats::sim::T_BOND {
                    return s3formats::sim::parse_bond(&d).ok();
                }
                let inner = s3formats::model::vpxy_keys(&d).into_iter().find(|k| k.t == s3formats::sim::T_BOND)?;
                s3formats::sim::parse_bond(&read(&inner)?).ok()
            });
            if let Some(bond) = bond {
                return bond.iter().map(|a| FaceBone { bone: a.bone, offset: a.offset.map(|v| v * weight), scale: a.scale.map(|v| v * weight), rotation: a.rotation.map(|v| v * weight) }).collect();
            }
        }
    }
    Vec::new()
}

/// A pet kind's age and species bits (`ad`: an adult dog), as blends' entries name them.
pub fn pet_flags(kind: &str) -> (u32, u32) {
    let age = if kind.starts_with('c') { 0x04 } else { 0x20 };
    let species = match kind.as_bytes().get(1) {
        Some(b'c') => 0x300,
        Some(b'd') => 0x400,
        Some(b'l') => 0x500,
        _ => 0x200,
    };
    (age, species)
}

/// Whether a blend entry's flags are for a pet kind (its species, at its age).
pub fn for_pet(kind: &str, flags: u32) -> bool {
    let (age, species) = pet_flags(kind);
    flags & 0xF00 == species && flags & age != 0
}

/// Bones' adjustments summed (a breed's blends, each at its amount).
pub fn add_bones(into: &mut Vec<FaceBone>, bones: &[FaceBone], amount: f32) {
    for b in bones {
        let at = match into.iter().position(|x| x.bone == b.bone) {
            Some(i) => i,
            None => {
                into.push(FaceBone { bone: b.bone, ..FaceBone::default() });
                into.len() - 1
            }
        };
        let x = &mut into[at];
        for k in 0..3 {
            x.offset[k] += b.offset[k] * amount;
            x.scale[k] += b.scale[k] * amount;
        }
        for k in 0..4 {
            x.rotation[k] += b.rotation[k] * amount;
        }
    }
}

/// Whether an age-and-sex prefix ("af", "cu") is among the game's age/gender flags.
pub fn prefix_in(prefix: &str, flags: u32) -> bool {
    let age = match prefix.as_bytes().first() {
        Some(b'p') => 0x2,
        Some(b'c') => 0x4,
        Some(b't') => 0x8,
        Some(b'y') => 0x10,
        Some(b'a') => 0x20,
        Some(b'e') => 0x40,
        _ => 0,
    };
    let sex = match prefix.as_bytes().get(1) {
        Some(b'm') => 0x1000,
        Some(b'f') => 0x2000,
        _ => 0x3000,
    };
    flags & age != 0 && (flags & 0x3000 == 0 || flags & sex != 0)
}

/// Eye colours, as the game draws them: the iris (a greyscale image, its alpha the iris's
/// shape) in the eye colour, at twice the image's shade times the colour, over the eyes' own
/// texture (every face's eyes have their iris in the same place); and Create a Sim's presets.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct EyeColors {
    /// The iris (in the texture store).
    pub overlay: Option<crate::types::Key>,
    pub presets: Vec<[f32; 3]>,
}

/// Texture-store type of a catalogue object's designs: `(T_DESIGN, design, OBJD instance)`.
pub const T_DESIGN: u32 = 0x0DE5_1600;
/// How big designs are drawn (the longer side).
const DESIGN_SIZE: usize = 256;

/// A catalogue object's designs (the game's colour and pattern presets for it): how many drawn
/// (none when it comes in just the one), and the texture of its meshes designs stand in for
/// (the object's composited texture; the lots' furniture is in designs of its own too).
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct ObjectDesigns {
    pub objd: crate::types::Key,
    pub count: u8,
    pub texture: crate::types::Key,
    /// Each design's solid colour channels (A to D as 0 to 3) and their colours (what Create a
    /// Style changes), and the size designs are drawn at.
    #[serde(default)]
    pub channels: Vec<Vec<(u8, [f32; 3])>>,
    #[serde(default)]
    pub size: (u16, u16),
}

/// Whether an object's sold in Build mode though not flagged for the Buy catalogue: the
/// fireplaces (the Construction catalogue's), not the chimney pieces built over them.
pub fn sold_in_build_mode(script: &str) -> bool {
    script.contains(".Fireplaces.") && !script.contains("Chimney")
}

/// The prices of the objects Build mode sells that the Buy catalogue doesn't (`build_prices.bin`,
/// by OBJD key): the catalogue has them unsold (-1).
fn bake_build_prices(root: &BakeRoot, pkgs: &PackageSet) -> Result<usize, String> {
    let g = root.global_dir();
    let catalog: Vec<crate::types::CatalogEntry> = read_value(&g.join("catalog.bin")).map_err(|e| format!("catalog.bin: {e}"))?;
    let prices: Vec<(crate::types::Key, i32)> = catalog
        .iter()
        .filter(|c| c.price < 0 && sold_in_build_mode(&c.script))
        .filter_map(|c| {
            let o = s3formats::object::parse_objd(&pkgs.read(&crate::types::rkey(c.objd))?).ok()?;
            (o.price > 0.0).then_some((c.objd, o.price as i32))
        })
        .collect();
    write_value(&g.join("build_prices.bin"), &prices).map_err(|e| e.to_string())?;
    Ok(prices.len())
}

/// Every buyable object's designs, each drawn from its complate into the texture store (objects
/// whose meshes share one composited texture: the designs are recipes for it).
fn bake_object_designs(root: &BakeRoot, pkgs: &PackageSet) -> Result<usize, String> {
    let g = root.global_dir();
    let catalog: Vec<crate::types::CatalogEntry> = read_value(&g.join("catalog.bin")).map_err(|e| format!("catalog.bin: {e}"))?;
    let models = PackReader::open(&g.join("models.pack")).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(root.textures_dir()).ok();
    // (Every catalogue object, sold or not: the towns' lots use variants the catalogue doesn't
    // sell, in designs of their own.)
    let buyable: Vec<&crate::types::CatalogEntry> = catalog.iter().collect();
    // (DESIGN_DEBUG=<instance>: why an object has no designs.)
    if let Some(i) = std::env::var("DESIGN_DEBUG").ok().and_then(|v| v.parse::<u64>().ok()) {
        for c in catalog.iter().filter(|c| c.objd.2 == i) {
            let o = pkgs.read(&crate::types::rkey(c.objd)).and_then(|d| s3formats::object::parse_objd(&d).ok());
            let txtcs: Vec<_> = c.models.iter().filter_map(|m| models.get::<crate::types::BakedModel>(m)).flat_map(|m| m.parts.into_iter().map(|p| p.texture)).collect();
            eprintln!("design debug {}: price {} presets {:?} part textures {txtcs:?}", c.instance_name, c.price, o.map(|o| o.presets.len()));
        }
    }
    let out: Vec<ObjectDesigns> = crate::bake::par_map(&buyable, |c| {
        let o = s3formats::object::parse_objd(&pkgs.read(&crate::types::rkey(c.objd))?).ok()?;
        if o.presets.is_empty() {
            return None;
        }
        // The one composited texture the designs are recipes for.
        let mut txtcs: Vec<crate::types::Key> = c
            .models
            .iter()
            .filter_map(|m| models.get::<crate::types::BakedModel>(m))
            .flat_map(|m| m.parts.into_iter().filter_map(|p| p.texture))
            .filter(|t| t.0 == s3pkg::types::TXTC)
            .collect();
        txtcs.sort();
        txtcs.dedup();
        let [texture] = txtcs[..] else { return None };
        // (Drawn in the shape of that texture.)
        let (w, h) = pkgs
            .read(&crate::types::rkey(texture))
            .and_then(|d| s3formats::txtc::Txtc::parse(&d).ok())
            .map(|t| s3formats::compositor::Compositor::new(pkgs).output_size(&t))
            .filter(|(w, h)| *w > 0 && *h > 0)
            .unwrap_or((DESIGN_SIZE, DESIGN_SIZE));
        let scale = DESIGN_SIZE as f32 / w.max(h) as f32;
        let (w, h) = (((w as f32 * scale) as usize).max(16), ((h as f32 * scale) as usize).max(16));
        let mut count = 0u8;
        for (i, p) in o.presets.iter().enumerate().take(16).filter(|_| o.presets.len() > 1) {
            let key = (T_DESIGN, i as u32, c.objd.2);
            if !root.tex_path(key).exists() || s3formats::complate::uses_escaped_names(&p.complate) && crate::bake::drawn_before_names_fixed(&root.tex_path(key)) {
                let Some(img) = s3formats::complate::render(pkgs, &p.complate, &p.keys, w, h) else { break };
                let _ = std::fs::write(root.tex_path(key), crate::ddsw::encode_dds(&img));
            }
            count = i as u8 + 1;
        }
        let channels = o.presets.iter().take(16).map(|p| p.complate.solid_channels()).collect();
        Some(ObjectDesigns { objd: c.objd, count, texture, channels, size: (w as u16, h as u16) })
    })
    .into_iter()
    .flatten()
    .collect();
    let n = out.len();
    write_value(&g.join("object_designs.bin"), &out).map_err(|e| e.to_string())?;
    Ok(n)
}

/// One of the game's painting pictures (a row of the Painting skill's picture table, base game).
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct PaintingInfo {
    /// The canvas: 0 small, 1 medium, 2 large.
    pub size: u8,
    /// The picture's name (its texture is the DDS of instance fnv64 of it).
    pub name: String,
    /// The Painting skill levels it's painted at.
    pub min: u8,
    pub max: u8,
    /// 0 an ordinary painting, 1 a dabble, 2 a brilliant painting, 3 a masterpiece.
    pub kind: u8,
    /// The versions painted by Sims of a trait: (the table's trait column, picture).
    pub traits: Vec<(String, String)>,
}

/// A canvas size: the finished painting's catalogue object, its model (drawn at its size) and
/// where on a picture's texture the painted face shows it (u0, v0, u1, v1).
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct CanvasInfo {
    pub objd: crate::types::Key,
    pub model: crate::types::Key,
    pub uv: [f32; 4],
}

/// The paintings Sims paint, and the canvases they're painted on (small, medium, large).
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct PaintingsBaked {
    pub paintings: Vec<PaintingInfo>,
    pub canvases: Vec<CanvasInfo>,
    /// The texture of the canvas's painted face (the picture stands in for it, as a design).
    pub face: crate::types::Key,
    /// Where each easel holds the canvas being painted.
    pub easels: Vec<EaselSlots>,
}

/// Where an easel holds a canvas (its rig's canvas slots, in its model space): the small one,
/// and the medium and large ones. (Translation, and rotation as x, y, z, w.)
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct EaselSlots {
    pub objd: crate::types::Key,
    pub small: ([f32; 3], [f32; 4]),
    pub large: ([f32; 3], [f32; 4]),
}

/// A rig bone's place in the rig's (the object's model) space: its parents' transforms
/// composed with its own.
fn bone_transform(rig: &s3formats::sim::Rig, i: usize) -> ([f32; 3], [f32; 4]) {
    let qmul = |a: [f32; 4], b: [f32; 4]| {
        [
            a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
            a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
            a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
            a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
        ]
    };
    let rotate = |q: [f32; 4], v: [f32; 3]| {
        let p = qmul(qmul(q, [v[0], v[1], v[2], 0.0]), [-q[0], -q[1], -q[2], q[3]]);
        [p[0], p[1], p[2]]
    };
    let b = &rig.bones[i];
    match usize::try_from(b.parent).ok().filter(|&p| p < rig.bones.len() && p != i) {
        Some(p) => {
            let (pp, pr) = bone_transform(rig, p);
            let d = rotate(pr, b.position);
            ([pp[0] + d[0], pp[1] + d[1], pp[2] + d[2]], qmul(pr, b.rotation))
        }
        None => (b.position, b.rotation),
    }
}

/// The texture of a painting picture.
pub fn painting_texture(name: &str) -> crate::types::Key {
    (T_DDS, 0, s3pkg::fnv64(name))
}

/// Model-store group of the canvases drawn at each size (over the canvas model's instance).
pub const CANVAS_GROUP: u32 = 0x0CA4_7A50;

/// The Painting skill's picture table and the pictures, and the canvas model at each size
/// (one model for all three, its geometry states the sizes).
/// A catalogue model with parts that move (a fridge's door, a swing's seat): its rig, and how
/// its meshes are skinned to it (in `skins.pack`, by MODL key).
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct ObjectSkin {
    /// The rig's bones: FNV-32 of the name (as the clips' tracks name them), parent (-1 for
    /// none) and bind pose relative to it (translation; rotation x, y, z, w).
    pub bones: Vec<(u32, i16, [f32; 3], [f32; 4])>,
    /// Each skinned mesh of the model, in model order.
    pub meshes: Vec<SkinMesh>,
}

/// A mesh's skinning: its vertex count and first vertex (to find its baked part), and each
/// vertex's four rig bones (indices into `ObjectSkin::bones`) and weights (in 255ths).
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct SkinMesh {
    pub verts: u32,
    pub first: [f32; 3],
    pub bones: Vec<[u16; 4]>,
    pub weights: Vec<[u8; 4]>,
}

/// An object's rig (OBJD → OBJK → its VPXY, which names the rig).
fn object_rig(pkgs: &PackageSet, objd: crate::types::Key) -> Option<s3formats::sim::Rig> {
    pkgs.read(&crate::types::rkey(objd))
        .and_then(|d| s3formats::object::objd_objk(pkgs, &d))
        .and_then(|o| o.model_key)
        .and_then(|k| pkgs.read(&k).or_else(|| pkgs.read_ti(k.t, k.i)))
        .and_then(|v| s3formats::model::vpxy_keys(&v).into_iter().find(|k| k.t == 0x8EAF13DE))
        .and_then(|k| pkgs.read(&k).or_else(|| pkgs.read_ti(k.t, k.i)))
        .and_then(|d| s3formats::sim::Rig::parse(&d).ok())
}

/// The catalogue's models with moving parts (meshes skinned to more than the object's root
/// bones), with their rigs, for the object animations the clips play: `skins.pack`.
fn bake_object_skins(root: &BakeRoot, pkgs: &PackageSet) -> Result<usize, String> {
    let g = root.global_dir();
    let catalog: Vec<crate::types::CatalogEntry> = read_value(&g.join("catalog.bin")).map_err(|e| format!("catalog.bin: {e}"))?;
    let fixed = ["transformBone", "b__ROOT__", "offsetBone"].map(s3pkg::fnv32);
    let mut done: HashSet<crate::types::Key> = HashSet::new();
    let mut n = 0;
    let mut pack = PackWriter::create(&g.join("skins.pack")).map_err(|e| e.to_string())?;
    for c in &catalog {
        if c.models.iter().all(|m| done.contains(m)) {
            continue;
        }
        let Some(rig) = object_rig(pkgs, c.objd) else { continue };
        if rig.bones.len() < 2 {
            continue;
        }
        let hashes: Vec<u32> = rig.bones.iter().map(|b| s3pkg::fnv32(&b.name)).collect();
        for &modl in &c.models {
            if !done.insert(modl) {
                continue;
            }
            let meshes = s3formats::model::load_model(pkgs, &crate::types::rkey(modl)).unwrap_or_default();
            let mut moves = false;
            let mut out = ObjectSkin {
                bones: rig.bones.iter().zip(&hashes).map(|(b, h)| (*h, b.parent.clamp(-1, i16::MAX as i32) as i16, b.position, b.rotation)).collect(),
                meshes: Vec::new(),
            };
            for m in meshes.iter().filter(|m| !m.blend_indices.is_empty() && !m.positions.is_empty()) {
                // (Each of the mesh's joints as a rig bone: the root when the rig hasn't it.)
                let joints: Vec<u16> = m.joints.iter().map(|j| hashes.iter().position(|h| h == j).unwrap_or(0) as u16).collect();
                let mut bones = Vec::with_capacity(m.blend_indices.len());
                let mut weights = Vec::with_capacity(m.blend_indices.len());
                for (ix, w) in m.blend_indices.iter().zip(&m.blend_weights) {
                    let b = ix.map(|i| joints.get(i as usize).copied().unwrap_or(0));
                    let w = w.map(|x| (x.clamp(0.0, 1.0) * 255.0).round() as u8);
                    if b.iter().zip(&w).any(|(b, w)| *w > 0 && !fixed.contains(&hashes[*b as usize])) {
                        moves = true;
                    }
                    bones.push(b);
                    weights.push(w);
                }
                out.meshes.push(SkinMesh { verts: m.positions.len() as u32, first: m.positions[0], bones, weights });
            }
            if moves {
                pack.add(modl, &out).map_err(|e| e.to_string())?;
                n += 1;
            }
        }
    }
    pack.finish().map_err(|e| e.to_string())?;
    Ok(n)
}

fn bake_paintings(root: &BakeRoot, pkgs: &PackageSet, table: Option<String>) -> Result<usize, String> {
    let g = root.global_dir();
    let mut out = PaintingsBaked::default();
    let catalog: Vec<crate::types::CatalogEntry> = read_value(&g.join("catalog.bin")).map_err(|e| format!("catalog.bin: {e}"))?;
    let has_tex = |name: &str| pkgs.read_ti(T_DDS, s3pkg::fnv64(name)).is_some();
    let traits = ["Artistic", "CantStandArt", "ComputerWhiz", "Evil", "Genius", "Grumpy", "Insane", "Neurotic", "Virtuoso"];
    for (size, tag) in ["Small", "Medium", "Large"].into_iter().enumerate() {
        let rows = table.as_deref().map(|x| records(x, tag)).unwrap_or_default();
        let Some((defaults, rows)) = rows.split_first() else { continue };
        let field = |f: &HashMap<String, String>, k: &str| f.get(k).or_else(|| defaults.get(k)).cloned().unwrap_or_default();
        for f in rows {
            // (The base game's: the expansions' rows name theirs.)
            if field(f, "SKU") != "BaseGame" || field(f, "Skill") != "Painting" || field(f, "Occupation") != "Undefined" {
                continue;
            }
            let name = field(f, "PaintingNames");
            if name.is_empty() || !has_tex(&name) {
                continue;
            }
            let flag = |k: &str| field(f, k) == "True";
            let kind = if flag("Masterpiece") {
                3
            } else if flag("Brilliant") {
                2
            } else if flag("Dabble") {
                1
            } else {
                0
            };
            out.paintings.push(PaintingInfo {
                size: size as u8,
                min: field(f, "MinLevelToPaint").parse().unwrap_or(0),
                max: field(f, "MaxLevelToPaint").parse().unwrap_or(10),
                kind,
                traits: traits
                    .iter()
                    .filter_map(|t| {
                        let v = f.get(*t)?;
                        (!v.is_empty() && has_tex(v)).then(|| (t.to_string(), v.clone()))
                    })
                    .collect(),
                name,
            });
        }
    }
    std::fs::create_dir_all(root.textures_dir()).ok();
    let names: Vec<String> = out.paintings.iter().flat_map(|p| std::iter::once(p.name.clone()).chain(p.traits.iter().map(|(_, n)| n.clone()))).collect();
    crate::bake::par_map(&names, |n| {
        let k = painting_texture(n);
        if !root.tex_path(k).exists()
            && let Some(dds) = crate::bake::bake_texture(pkgs, k, 256, false)
        {
            let _ = std::fs::write(root.tex_path(k), dds);
        }
    });
    // The canvas: its painted face's three states, smallest to largest, are the sizes.
    let objd = |n: &str| catalog.iter().find(|c| c.instance_name == n).map(|c| (c.objd, c.models.first().copied()));
    if let (Some((small, Some(modl))), Some((medium, _)), Some((large, _))) =
        (objd("EaselCanvasPaintingSmall"), objd("EaselCanvasPaintingMedium"), objd("EaselCanvasPaintingLarge"))
    {
        let meshes = s3formats::model::load_model(pkgs, &crate::types::rkey(modl)).unwrap_or_default();
        if let Some(face) = meshes.iter().filter(|m| m.states.len() == 3).min_by_key(|m| m.indices.len()) {
            out.face = face.material.texture(s3formats::model::P_DIFFUSE_MAP).map(|k| crate::types::key_of(&k)).unwrap_or_default();
            let mut sizes: Vec<(f32, u32, [f32; 4])> = face
                .states
                .iter()
                .map(|(h, ix)| {
                    let (mut lo, mut hi, mut uv) = ([f32::MAX; 2], [f32::MIN; 2], [f32::MAX, f32::MAX, f32::MIN, f32::MIN]);
                    for &i in ix {
                        let (p, t) = (face.positions[i as usize], face.uvs[i as usize]);
                        lo = [lo[0].min(p[0]), lo[1].min(p[1])];
                        hi = [hi[0].max(p[0]), hi[1].max(p[1])];
                        uv = [uv[0].min(t[0]), uv[1].min(t[1]), uv[2].max(t[0]), uv[3].max(t[1])];
                    }
                    ((hi[0] - lo[0]) * (hi[1] - lo[1]), *h, uv.map(|v| v.clamp(0.0, 1.0)))
                })
                .collect();
            sizes.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut pack = PackWriter::create(&g.join("canvases.pack")).map_err(|e| e.to_string())?;
            for ((_, state, uv), objd) in sizes.into_iter().zip([small, medium, large]) {
                let model = (modl.0, CANVAS_GROUP + out.canvases.len() as u32, modl.2);
                pack.add(model, &crate::bake::bake_model_state(pkgs, &crate::types::rkey(modl), Some(state))).map_err(|e| e.to_string())?;
                out.canvases.push(CanvasInfo { objd, model, uv });
            }
            pack.finish().map_err(|e| e.to_string())?;
        }
    }
    // The easels' canvas slots (their rigs' `_cntm_…Painting` bones).
    for c in catalog.iter().filter(|c| c.script.contains("HobbiesSkills") && c.script.contains("Easel") && !c.script.contains("Canvas")) {
        // (OBJD → OBJK → its VPXY, which names the rig.)
        let rig = pkgs
            .read(&crate::types::rkey(c.objd))
            .and_then(|d| s3formats::object::objd_objk(pkgs, &d))
            .and_then(|o| o.model_key)
            .and_then(|k| pkgs.read(&k).or_else(|| pkgs.read_ti(k.t, k.i)))
            .and_then(|v| s3formats::model::vpxy_keys(&v).into_iter().find(|k| k.t == 0x8EAF13DE))
            .and_then(|k| pkgs.read(&k).or_else(|| pkgs.read_ti(k.t, k.i)))
            .and_then(|d| s3formats::sim::Rig::parse(&d).ok());
        let Some(rig) = rig else { continue };
        let slot = |want: &dyn Fn(&str) -> bool| {
            rig.bones.iter().position(|b| {
                let n = b.name.to_ascii_lowercase();
                n.starts_with("_cntm_") && n.contains("painting") && want(&n)
            })
        };
        if let (Some(s), Some(l)) = (slot(&|n| n.contains("small")), slot(&|n| n.contains("large") || n.contains("med"))) {
            out.easels.push(EaselSlots { objd: c.objd, small: bone_transform(&rig, s), large: bone_transform(&rig, l) });
        }
    }
    let n = out.paintings.len();
    write_value(&g.join("paintings.bin"), &out).map_err(|e| e.to_string())?;
    Ok(n)
}

/// The eye colour part's presets: its iris overlay and colours.
fn bake_eye_colors(root: &BakeRoot, pkgs: &PackageSet) -> Result<usize, String> {
    use s3formats::catalog::CValue;
    let mut out = EyeColors::default();
    let part = pkgs.read_ti(s3pkg::types::CASP, s3pkg::fnv64("amFaceEyeColor")).and_then(|d| s3formats::sim::CasPart::parse(&d).ok());
    for p in part.map(|c| c.presets).unwrap_or_default() {
        let Some((c, keys)) = s3formats::complate::preset(&p) else { continue };
        let value = |c: &s3formats::catalog::Complate, name: &str| c.overrides.iter().find(|(k, _)| k == name).map(|(_, v)| v.clone());
        if out.overlay.is_none()
            && let Some(CValue::Tgi(i)) = value(&c, "Face Overlay")
            && let Some(k) = keys.get(i as usize)
        {
            out.overlay = Some((k.t, k.g, k.i));
        }
        let colour = c.blocks.iter().find_map(|b| match value(b, "Color") {
            Some(CValue::Str(s)) => {
                let v: Vec<f32> = s.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                (v.len() >= 3).then(|| [v[0], v[1], v[2]])
            }
            _ => None,
        });
        out.presets.extend(colour);
    }
    if let Some(k) = out.overlay
        && !root.tex_path(k).exists()
        && let Some(dds) = crate::bake::bake_texture(pkgs, k, 512, false)
    {
        let _ = std::fs::write(root.tex_path(k), dds);
    }
    let n = out.presets.len();
    write_value(&root.global_dir().join("eye_colors.bin"), &out).map_err(|e| e.to_string())?;
    Ok(n)
}

fn bake_face_bones(root: &BakeRoot, pkgs: &PackageSet) -> Result<usize, String> {
    let names: Vec<&str> = FACE_SLIDERS.iter().flat_map(|(a, b)| [*a, *b]).collect();
    let out: Vec<FaceBones> = FACE_PREFIXES
        .iter()
        .map(|prefix| {
            let sliders = names
                .iter()
                .enumerate()
                .filter_map(|(i, n)| {
                    let key = s3pkg::ResourceKey::new(s3formats::sim::T_BOND, 1, s3pkg::fnv32(&format!("{prefix}FaceDeformations{n}")) as u64);
                    let adj = s3formats::sim::parse_bond(&pkgs.read(&key)?).ok()?;
                    let bones: Vec<FaceBone> = adj.iter().map(|a| FaceBone { bone: a.bone, offset: a.offset, scale: a.scale, rotation: a.rotation }).collect();
                    (!bones.is_empty()).then_some((i as u8, bones))
                })
                .collect();
            FaceBones { prefix: prefix.to_string(), sliders }
        })
        .collect();
    let n = out.iter().map(|f| f.sliders.len()).sum();
    write_value(&root.global_dir().join("face_bones.bin"), &out).map_err(|e| e.to_string())?;
    bake_face_presets(root, pkgs)?;
    Ok(n)
}

const T_CBLN: u32 = 0x051D_F2DD;
const T_FACE: u32 = 0x0358_B08A;

/// A CBLN: `u32 version, u32 name length (chars), UTF-16 name, u32 region, u32 age/gender,
/// u32 count, count x {f32 amount, u64 instance, u32 group, u32 type}`.
pub fn parse_cbln(d: &[u8]) -> Option<(String, u32, u32, Vec<(f32, u64)>)> {
    let u32_at = |p: usize| d.get(p..p + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let len = u32_at(4)? as usize;
    if len > 256 || d.len() < 8 + len * 2 {
        return None;
    }
    let name: String = char::decode_utf16((0..len).map(|i| u16::from_le_bytes([d[8 + i * 2], d[9 + i * 2]]))).filter_map(|c| c.ok()).collect();
    let mut p = 8 + len * 2;
    let region = u32_at(p)?;
    let age_gender = u32_at(p + 4)?;
    let count = u32_at(p + 8)? as usize;
    p += 12;
    if count > 64 {
        return None;
    }
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        let amount = f32::from_bits(u32_at(p)?);
        let inst = u32_at(p + 4)? as u64 | (u32_at(p + 8)? as u64) << 32;
        out.push((amount, inst));
        p += 20;
    }
    Some((name, region, age_gender, out))
}

/// The game's preset faces (human ones) and their blends' bones.
fn bake_face_presets(root: &BakeRoot, pkgs: &PackageSet) -> Result<usize, String> {
    let mut out = FacePresets::default();
    let mut index: HashMap<u64, u16> = HashMap::new();
    // (The humans' are group 0; Pets' horses, dogs and cats have their own.)
    let mut keys: Vec<s3pkg::ResourceKey> = pkgs.keys_of_type(T_CBLN).filter(|k| k.g == 0).copied().collect();
    keys.sort();
    keys.dedup_by_key(|k| k.i);
    for k in keys {
        let Some((name, region, age_gender, entries)) = pkgs.read(&k).and_then(|d| parse_cbln(&d)) else { continue };
        // (Humans': the species bits, 0xF00, Human's 0x100, or none.)
        if !matches!(age_gender & 0xF00, 0 | 0x100) || !FACE_REGIONS.contains(&region) {
            continue;
        }
        let mut blends = Vec::new();
        for (amount, inst) in entries {
            let i = match index.get(&inst) {
                Some(i) => *i,
                None => {
                    let Some(face) = pkgs.read(&s3pkg::ResourceKey::new(T_FACE, 0, inst)).and_then(|d| s3formats::sim::BlendInfo::parse(&d).ok()) else { continue };
                    // Its bones by prefix: each entry's bone adjustments (BONDs), for the ages and
                    // sexes it's for, at the entry's amount.
                    let mut bones: Vec<(String, Vec<FaceBone>)> = Vec::new();
                    for e in &face.entries {
                        for (ag, weight, ki) in &e.bones {
                            // (The entry's key is the BOND itself, or a VPXY that refers to it.)
                            let read = |k: &s3pkg::ResourceKey| pkgs.read(k).or_else(|| pkgs.read_ti(k.t, k.i));
                            let bond = face.keys.get(*ki as usize).and_then(|bk| {
                                let d = read(bk)?;
                                if bk.t == s3formats::sim::T_BOND {
                                    return s3formats::sim::parse_bond(&d).ok();
                                }
                                let inner = s3formats::model::vpxy_keys(&d).into_iter().find(|k| k.t == s3formats::sim::T_BOND)?;
                                s3formats::sim::parse_bond(&read(&inner)?).ok()
                            });
                            let Some(bond) = bond else { continue };
                            for prefix in FACE_PREFIXES.iter().filter(|p| prefix_in(p, *ag)) {
                                if bones.iter().any(|(p, _)| p == prefix) {
                                    continue;
                                }
                                let list = bond
                                    .iter()
                                    .map(|a| FaceBone {
                                        bone: a.bone,
                                        offset: a.offset.map(|v| v * weight),
                                        scale: a.scale.map(|v| v * weight),
                                        rotation: a.rotation.map(|v| v * weight),
                                    })
                                    .collect();
                                bones.push((prefix.to_string(), list));
                            }
                        }
                    }
                    if bones.is_empty() {
                        continue;
                    }
                    out.blends.push(FaceBlendBones { name: face.name.clone(), bones });
                    let i = (out.blends.len() - 1) as u16;
                    index.insert(inst, i);
                    i
                }
            };
            blends.push((i, amount));
        }
        if !blends.is_empty() {
            out.presets.push(FacePreset { name, region, age_gender, blends, instance: k.i });
        }
    }
    // (In their natural order: "NosePreset2" before "NosePreset10".)
    out.presets.sort_by_key(|p| {
        let digits: String = p.name.chars().filter(|c| c.is_ascii_digit()).collect();
        (p.region, p.name.trim_end_matches(|c: char| c.is_ascii_digit()).to_string(), digits.parse::<u32>().unwrap_or(0))
    });
    let n = out.presets.len();
    write_value(&root.global_dir().join("face_presets.bin"), &out).map_err(|e| e.to_string())?;
    Ok(n)
}

/// Create a Sim's Face tab: beards, glasses, lipsticks and eye shadows; and the skin's details
/// (moles, freckles, age weathering).
pub const FACE_TYPES: [u32; 9] = [
    s3formats::sim::CT_BEARD,
    s3formats::sim::CT_GLASSES,
    s3formats::sim::CT_LIPSTICK,
    s3formats::sim::CT_EYESHADOW,
    s3formats::sim::CT_EYELINER,
    s3formats::sim::CT_BLUSH,
    s3formats::sim::CT_MOLES,
    s3formats::sim::CT_FRECKLES,
    s3formats::sim::CT_AGE_WEATHERING,
];
/// Create a Sim's jewellery (the Accessories rows), the base game's and the packs'.
pub const ACCESSORY_TYPES: [u32; 7] = [
    s3formats::sim::CT_NECKLACE,
    s3formats::sim::CT_EARRINGS,
    s3formats::sim::CT_EARRING_LEFT,
    s3formats::sim::CT_EARRING_RIGHT,
    s3formats::sim::CT_BRACELET,
    s3formats::sim::CT_RING_LEFT,
    s3formats::sim::CT_RING_RIGHT,
];

/// A skin detail's layer (moles, freckles, weathering). The game's recipe blends its colour into
/// the skin through the marks' alpha, which a layer over the skin can't do: here, the recipe's
/// colour where its marks are.
fn detail_layer(pkgs: &PackageSet, key: crate::types::Key, max: u32) -> Option<Vec<u8>> {
    use s3formats::txtc::{P_COLOR, STEP_COLOR_FILL, Txtc};
    let rk = crate::types::rkey(key);
    if rk.t != s3pkg::types::TXTC {
        return crate::bake::bake_texture(pkgs, key, max, true);
    }
    let t = Txtc::parse(&pkgs.read(&rk).or_else(|| pkgs.read_ti(rk.t, rk.i))?).ok()?;
    let tint = t
        .steps
        .iter()
        .filter(|s| s.kind() == STEP_COLOR_FILL)
        .filter_map(|s| s.props.iter().find(|(p, _)| *p == P_COLOR).and_then(|(_, v)| v.as_u32()))
        .filter(|c| c & 0xFF_FFFF != 0xFF_FFFF)
        .last();
    let mut c = s3formats::compositor::Compositor::new(pkgs);
    c.max_size = max as usize;
    c.layer_mode = true;
    let (w, h) = c.output_size(&t);
    let mut img = c.run(&t, w.min(max as usize), h.min(max as usize));
    if let Some(tint) = tint {
        let rgb = [(tint >> 16) as u8, (tint >> 8) as u8, tint as u8];
        for px in img.data.chunks_exact_mut(4) {
            px[..3].copy_from_slice(&rgb);
        }
    }
    Some(crate::ddsw::encode_dds(&img))
}

/// The costume chest's costumes (Generations' `kCostumeUniformNames`): the T-Rex, the astronaut,
/// the prince and the princess, three of each.
pub const COSTUME_OUTFITS: [&str; 12] = [
    "cuBodyEP4DinosaurVar1",
    "cuBodyEP4DinosaurVar2",
    "cuBodyEP4DinosaurVar3",
    "cuBodyEP4AstronautVar1",
    "cuBodyEP4AstronautVar2",
    "cuBodyEP4AstronautVar3",
    "cuBodyEP4PrinceVar1",
    "cuBodyEP4PrinceVar2",
    "cuBodyEP4PrinceVar3",
    "cuBodyEP4DressPrincessVar1",
    "cuBodyEP4DressPrincessVar2",
    "cuBodyEP4DressPrincessVar3",
];

/// What children playing pretend think of (`kCostumeTumbnailNames`): dinosaur eggs, mammoths and
/// cavemen; aliens, planets and spaceships; dragons, castles and crown jewels.
pub const PRETEND_BALLOONS: [&str; 9] = [
    "ep4_balloon_dinosaureggs",
    "ep4_balloon_mammoths",
    "ep4_balloon_caveman",
    "ep4_balloon_alien",
    "balloon_planet",
    "balloon_spaceship",
    "balloon_dragon",
    "ep4_balloon_castle",
    "ep4_balloon_crownjewels",
];

/// The Martial Arts levels with a karate gi of their own (the `Skills` table's `MartialArts`
/// rows' `OutfitName...`: none at five or seven, where the last one's kept).
pub const GI_LEVELS: [u8; 8] = [1, 2, 3, 4, 6, 8, 9, 10];

/// Every karate gi's outfit name (`amMartialArts01`...: teen, adult and elder, men's and women's).
pub fn martial_arts_gis() -> Vec<String> {
    let mut out = Vec::new();
    for age in ["t", "a", "e"] {
        for g in ["m", "f"] {
            out.extend(GI_LEVELS.iter().map(|l| format!("{age}{g}MartialArts{l:02}")));
        }
    }
    out
}

/// The CAS parts of the town's service uniforms, by name.
pub const SERVICE_UNIFORMS: [&str; 5] = ["BodyFrenchMaid", "HairFrenchMaidBunLoose", "BodyRepair", "BodyMailCarrier", "BodyPizzaDeliveryOutfit"];

fn bake_outfits(root: &BakeRoot, pkgs: &PackageSet, careers: &[CareerInfo]) -> Result<(), String> {
    use crate::types::{CasBaked, CasPartInfo, CasPartMeshes, Key, OutfitInfo, OutfitPartInfo, key_of};
    use s3formats::sim::{CasPart, SimOutfit, T_OUTFIT};
    let g = root.global_dir();
    let mut names: Vec<String> = careers.iter().flat_map(|c| c.levels.iter().flat_map(|l| l.outfits.iter().cloned())).filter(|n| !n.is_empty()).collect();
    // (And the service Sims' own: the repo man's; and the costume chest's costumes.)
    names.extend(["MaleRepo", "FemaleRepo"].map(String::from));
    names.extend(COSTUME_OUTFITS.iter().map(|s| s.to_string()));
    // (And the martial artists' karate gis, a belt for each level that has one.)
    names.extend(martial_arts_gis());
    names.sort_by_key(|n| n.to_ascii_lowercase());
    names.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    let cas: CasBaked = read_value(&g.join("cas.bin")).map_err(|e| format!("cas.bin: {e}"))?;
    let rig = cas.adult_rig.as_ref().ok_or("no adult rig")?;
    let have: std::collections::HashSet<Key> = cas.parts.iter().filter(|p| p.baked).map(|p| p.key).collect();
    // (Of those, the ones with meshes: the rest are layers alone, like eyebrows.)
    let cas_pack = PackReader::open(&g.join("cas.pack")).map_err(|e| e.to_string())?;
    let have_meshes: std::collections::HashSet<Key> =
        have.iter().copied().filter(|k| cas_pack.get::<CasPartMeshes>(k).is_some_and(|m| !m.meshes.is_empty())).collect();
    std::fs::create_dir_all(root.textures_dir()).ok();
    type Baked = (OutfitInfo, Vec<(Key, CasPartMeshes)>);
    let baked: Vec<Option<Baked>> = crate::bake::par_map(&names, |name| {
        let o = SimOutfit::parse(&pkgs.read_ti(T_OUTFIT, s3pkg::fnv64(name))?).ok()?;
        let mut info = OutfitInfo { name: name.to_ascii_lowercase(), parts: Vec::new() };
        let mut meshes = Vec::new();
        for (i, p) in o.parts.iter().enumerate() {
            let Some(c) = pkgs.read(&p.casp).or_else(|| pkgs.read_ti(p.casp.t, p.casp.i)).and_then(|d| CasPart::parse(&d).ok()) else { continue };
            let key = key_of(&p.casp);
            let mut layer_only = have.contains(&key) && !have_meshes.contains(&key);
            if !have.contains(&key) {
                let m = crate::bake::cas_part_meshes(pkgs, &c, rig, cas.baby_rig.as_ref());
                layer_only = m.meshes.is_empty();
                for t in m.meshes.iter().filter_map(|m| m.texture) {
                    if !root.tex_path(t).exists()
                        && let Some(dds) = crate::bake::bake_texture(pkgs, t, 512, false)
                    {
                        let _ = std::fs::write(root.tex_path(t), dds);
                    }
                }
                meshes.push((key, m));
            }
            // The part's layer in the outfit's colours: clothes as a layer over the skin (the
            // compositor's second target), hair whole (its hat drawn over it there).
            let hair = c.clothing_type == s3formats::sim::CT_HAIR;
            let layer: Key = (T_OUTFIT, i as u32, s3pkg::fnv64(name));
            let img = s3formats::complate::render_preset(pkgs, &p.preset, 512, !hair);
            if let Some(img) = &img {
                let _ = std::fs::write(root.tex_path(layer), crate::ddsw::encode_dds(img));
            }
            // (Without a design of its own, the part's default.)
            let fallback = c.diffuse.first().map(key_of).filter(|_| img.is_none());
            if let Some(k) = fallback
                && !root.tex_path(k).exists()
                && let Some(dds) = crate::bake::bake_texture(pkgs, k, 512, !hair)
            {
                let _ = std::fs::write(root.tex_path(k), dds);
            }
            // A hat's own layer, so the hair under it can take the Sim's colour.
            let mut hat = None;
            if hair && p.preset.contains(r#"key="IsHat" value="true""#) {
                let k: Key = (T_OUTFIT, 0x100 + i as u32, s3pkg::fnv64(name));
                if let Some(img) = s3formats::complate::render_preset(pkgs, &p.preset, 512, true) {
                    let _ = std::fs::write(root.tex_path(k), crate::ddsw::encode_dds(&img));
                    hat = Some(k);
                }
            }
            info.parts.push(OutfitPartInfo {
                part: CasPartInfo {
                    key,
                    name: c.name,
                    clothing_type: c.clothing_type,
                    age_gender: c.age_gender,
                    category: c.category,
                    baked: true,
                    layer: img.map(|_| layer).or(fallback),
                },
                layer_only,
                hat,
            });
        }
        Some((info, meshes))
    });
    // Formal wear, with its default design; and the town's service uniforms (the maid's dress
    // and capped bun, the repairman's overalls, the mail carrier's and the pizza delivery's).
    let formal: Vec<(s3pkg::ResourceKey, CasPart)> = crate::bake::par_map(&pkgs.keys_of_type(s3pkg::types::CASP).copied().collect::<Vec<_>>(), |k| {
        let c = CasPart::parse(&pkgs.read(k)?).ok()?;
        let human = matches!((c.age_gender >> 8) & 0xF, 0 | 1) && c.age_gender & 0x7E != 0;
        let formal = c.category & s3formats::sim::CAT_FORMAL != 0
            && c.category & s3formats::sim::CAT_VALID_RANDOM != 0
            && c.category & s3formats::sim::CAT_HIDDEN == 0
            && matches!(c.clothing_type, s3formats::sim::CT_BODY | s3formats::sim::CT_TOP | s3formats::sim::CT_BOTTOM | s3formats::sim::CT_SHOES);
        let service = SERVICE_UNIFORMS.iter().any(|n| c.name.contains(n))
            && !c.name.to_ascii_lowercase().ends_with("_unlock")
            && matches!(c.clothing_type, s3formats::sim::CT_BODY | s3formats::sim::CT_HAIR);
        // The base game's beards, glasses, lipsticks and eye shadows (for Create a Sim's Face tab),
        // and the jewellery.
        // (Body hair too, for Create a Sim's Body Hair: not the werewolves' coats.)
        let body_hair = s3formats::sim::BODY_HAIR_TYPES.contains(&c.clothing_type) && k.g == 0 && !c.name.contains("WereWolf");
        let face = (FACE_TYPES.contains(&c.clothing_type) && k.g == 0 || ACCESSORY_TYPES.contains(&c.clothing_type) || body_hair)
            && c.category & s3formats::sim::CAT_HIDDEN == 0
            && !c.name.to_ascii_lowercase().ends_with("_unlock")
            && (matches!(c.clothing_type, s3formats::sim::CT_GLASSES | s3formats::sim::CT_BEARD) || !c.diffuse.is_empty());
        let wanted = human && (formal || service || face) && !have.contains(&key_of(k));
        wanted.then_some((*k, c))
    })
    .into_iter()
    .flatten()
    .collect();
    let formal: Vec<(CasPartInfo, CasPartMeshes)> = crate::bake::par_map(&formal, |(k, c)| {
        let m = crate::bake::cas_part_meshes(pkgs, c, rig, cas.baby_rig.as_ref());
        let layer = c.diffuse.first().map(key_of);
        // (Moles, freckles and weathering: their marks in their recipe's colour.)
        let detail = matches!(c.clothing_type, s3formats::sim::CT_MOLES | s3formats::sim::CT_FRECKLES | s3formats::sim::CT_AGE_WEATHERING);
        if detail
            && let Some(l) = layer
            && let Some(dds) = detail_layer(pkgs, l, 512)
        {
            let _ = std::fs::write(root.tex_path(l), dds);
        }
        let textures = m.meshes.iter().filter_map(|m| m.texture).map(|t| (t, false)).chain(layer.filter(|_| !detail).map(|l| (l, true)));
        for (t, as_layer) in textures {
            if !root.tex_path(t).exists()
                && let Some(dds) = crate::bake::bake_texture(pkgs, t, 512, as_layer)
            {
                let _ = std::fs::write(root.tex_path(t), dds);
            }
        }
        // (Make-up is layers drawn onto the face, with no mesh of its own, and so are the beards
        // with no mesh (goatees, chinstraps...: the game tints them with the hair colour); glasses
        // and the other beards are meshes.)
        let layer_only = matches!(
            c.clothing_type,
            s3formats::sim::CT_LIPSTICK | s3formats::sim::CT_EYESHADOW | s3formats::sim::CT_EYELINER | s3formats::sim::CT_BLUSH | s3formats::sim::CT_MOLES | s3formats::sim::CT_FRECKLES | s3formats::sim::CT_AGE_WEATHERING
        ) || s3formats::sim::BODY_HAIR_TYPES.contains(&c.clothing_type)
            || c.clothing_type == s3formats::sim::CT_BEARD && m.meshes.is_empty();
        let info = CasPartInfo { key: key_of(k), name: c.name.clone(), clothing_type: c.clothing_type, age_gender: c.age_gender, category: c.category, baked: !m.meshes.is_empty() || layer_only && layer.is_some(), layer };
        Some((info, m))
    })
    .into_iter()
    .flatten()
    .collect();
    let mut w = PackWriter::create(&g.join("outfits.pack")).map_err(|e| e.to_string())?;
    let mut seen = std::collections::HashSet::new();
    let mut wardrobe = Vec::new();
    for (info, m) in formal {
        if seen.insert(info.key) {
            w.add(info.key, &m).map_err(|e| e.to_string())?;
        }
        wardrobe.push(info);
    }
    write_value(&g.join("wardrobe.bin"), &wardrobe).map_err(|e| e.to_string())?;
    let mut outfits = Vec::new();
    for (info, meshes) in baked.into_iter().flatten() {
        for (k, m) in meshes {
            if seen.insert(k) {
                w.add(k, &m).map_err(|e| e.to_string())?;
            }
        }
        outfits.push(info);
    }
    w.finish().map_err(|e| e.to_string())?;
    write_value(&g.join("outfits.bin"), &outfits).map_err(|e| e.to_string())
}

/// Texture-store type of the wardrobe's colourways: `(T_CAS_PRESET, preset, the part's
/// instance)` (preset 0, the part's own, is its default layer).
pub const T_CAS_PRESET: u32 = 0x0CA5_9E70;

/// A wardrobe part's colourways (the game's presets for it, as Create a Sim's swatches show
/// them): each preset's swatch colour (its average), none for one that wouldn't render.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct CasColourways {
    pub part: crate::types::Key,
    pub swatches: Vec<Option<[f32; 3]>>,
    /// Each preset's solid colour channels (A to D as 0 to 3) and their colours: what Create a
    /// Style changes.
    #[serde(default)]
    pub channels: Vec<Vec<(u8, [f32; 3])>>,
}

/// The average colour of a clothing layer where it's drawn (alpha over a half).
fn swatch_colour(img: &s3formats::dds::Rgba) -> Option<[f32; 3]> {
    let (mut sum, mut n) = ([0f64; 3], 0usize);
    for px in img.data.chunks_exact(4).step_by(3) {
        if px[3] > 128 {
            for c in 0..3 {
                sum[c] += px[c] as f64;
            }
            n += 1;
        }
    }
    (n > 16).then(|| sum.map(|s| (s / n as f64 / 255.0) as f32))
}

/// The colourways of the wardrobe's clothes and shoes (`cas_presets.bin`): every preset of each
/// part rendered (at 256), the others than its own written to the texture store, with each
/// one's swatch colour.
fn bake_cas_colourways(root: &BakeRoot, pkgs: &PackageSet) -> Result<usize, String> {
    use crate::types::{CasBaked, CasPartInfo, Key};
    use s3formats::sim::{CT_BODY, CT_BOTTOM, CT_SHOES, CT_TOP, CasPart};
    let g = root.global_dir();
    let mut cas: CasBaked = read_value(&g.join("cas.bin")).map_err(|e| format!("cas.bin: {e}"))?;
    cas.parts.extend(read_value::<Vec<CasPartInfo>>(&g.join("wardrobe.bin")).unwrap_or_default());
    let mut parts: Vec<Key> = cas.parts.iter().filter(|p| p.baked && matches!(p.clothing_type, CT_TOP | CT_BOTTOM | CT_BODY | CT_SHOES)).map(|p| p.key).collect();
    parts.sort();
    parts.dedup();
    let ways: Vec<Option<CasColourways>> = crate::bake::par_map(&parts, |&key| {
        let c = CasPart::parse(&pkgs.read(&s3pkg::ResourceKey::new(key.0, key.1, key.2))?).ok()?;
        if c.presets.is_empty() {
            return None;
        }
        let channels = c.presets.iter().take(8).map(|xml| s3formats::complate::solid_channels(xml)).collect();
        let swatches = c
            .presets
            .iter()
            .take(8)
            .enumerate()
            .map(|(i, xml)| {
                let img = s3formats::complate::render_preset(pkgs, xml, 256, true)?;
                let tex: Key = (T_CAS_PRESET, i as u32, key.2);
                if i > 0 && !root.tex_path(tex).exists() {
                    let _ = std::fs::write(root.tex_path(tex), crate::ddsw::encode_dds(&img));
                }
                swatch_colour(&img)
            })
            .collect();
        Some(CasColourways { part: key, swatches, channels })
    });
    // (Those with colourways to choose, or colours to change.)
    let ways: Vec<CasColourways> =
        ways.into_iter().flatten().filter(|w| w.swatches.iter().filter(|s| s.is_some()).count() > 1 || w.channels.iter().any(|c| !c.is_empty())).collect();
    let n = ways.len();
    write_value(&g.join("cas_presets.bin"), &ways).map_err(|e| e.to_string())?;
    Ok(n)
}

/// Geometry states the game switches objects to (`alt_states.pack`): a dollhouse smashed, an
/// outdoor trash can with its lid off, an activity table's blocks as they're built up (`blocks`),
/// a nectar maker's bin with no fruit in it (`nectar`), a photograph's frame on a wall or a desk
/// (`photos`), a burglar alarm gone off, its light red (`burglar`).
pub const ALT_STATES: [&str; 16] = ["redLightOn", "dollhouseSmashed", "BinOnly", "pile", "midPointStructure", "house", "castle", "bridge", "sphinx", "tower", "empty", "partiallyFull", "full", "fruitNone", "frameWall", "frameDesk"];

/// A model's key in one of its other states (`alt_states.pack`): the state's hash its group.
pub fn alt_state_key(model: crate::types::Key, state: u32) -> crate::types::Key {
    (model.0, state, model.2)
}

/// The catalogue's fences (`fences.pack` holds their pieces).
#[allow(clippy::type_complexity)]
fn bake_fence_styles(root: &BakeRoot, pkgs: &PackageSet, strings: &HashMap<u64, String>) -> Result<(Vec<FenceStyle>, Vec<StairStyle>, Vec<RailStyle>), String> {
    let mut keys: Vec<s3pkg::ResourceKey> = pkgs.keys_of_type(0x0418FE2A).copied().collect();
    keys.sort();
    keys.dedup_by_key(|k| k.i);
    let styles: Vec<Option<(FenceStyle, Option<s3formats::catalog::PatternMaterial>)>> = crate::bake::par_map(&keys, |k| {
        let d = pkgs.read(k)?;
        let c = crate::fences::catalog_entry(&d)?;
        let name = strings.get(&c.name_guid).cloned().filter(|n| !n.is_empty())?;
        if !c.shown {
            return None;
        }
        let p = crate::fences::pieces(pkgs, k);
        p.straight?;
        let material = crate::fences::materials(&d).into_iter().next();
        Some((FenceStyle { key: crate::types::key_of(k), name, price: c.price.round() as i32, straight: p.straight, diagonal: p.diagonal, post: p.post, half_wall: c.half_wall }, material))
    });
    let mut styles: Vec<(FenceStyle, Option<s3formats::catalog::PatternMaterial>)> = styles.into_iter().flatten().collect();
    styles.sort_by_key(|(s, _)| (s.price, s.name.clone()));
    // (One of each: a style's shown more than once only as the same thing.)
    styles.dedup_by(|a, b| a.0.name == b.0.name);
    let g = root.global_dir();
    let mut w = PackWriter::create(&g.join("fences.pack")).map_err(|e| e.to_string())?;
    let mut seen = BTreeSet::new();
    let mut drawn = BTreeSet::new();
    // (The towns' own fences, baked with their lots: the same pieces, their textures under keys
    // of their own, drawn from the material too.)
    let worlds: Vec<PackReader> = std::fs::read_dir(root.dir.join("worlds")).into_iter().flatten().flatten().filter_map(|e| PackReader::open(&e.path().join("models.pack")).ok()).collect();
    for (s, material) in &styles {
        for m in [s.straight, s.diagonal, s.post].into_iter().flatten() {
            if !seen.insert(m) {
                continue;
            }
            let in_towns: Vec<crate::types::Key> = worlds
                .iter()
                .filter_map(|w| w.get::<crate::types::BakedModel>(&m))
                .flat_map(|b| b.parts.into_iter().filter_map(|p| p.texture))
                .filter(|t| t.0 == s3pkg::types::TXTC)
                .collect();
            let b = crate::bake::bake_model(pkgs, &crate::types::rkey(m));
            for t in b.parts.iter().filter_map(|p| p.texture) {
                // (A composited texture is drawn from the style's own material, as the game
                // draws it: its colours, its pattern, the gaps between a picket fence's slats.)
                if let Some(mat) = material.as_ref().filter(|_| t.0 == s3pkg::types::TXTC && drawn.insert(t)) {
                    let (w, h) = pkgs
                        .read(&crate::types::rkey(t))
                        .and_then(|d| s3formats::txtc::Txtc::parse(&d).ok())
                        .map(|x| s3formats::compositor::Compositor::new(pkgs).output_size(&x))
                        .filter(|(w, h)| *w > 0 && *h > 0)
                        .unwrap_or((256, 256));
                    let scale = (FENCE_TEX_MAX as f32 / w.max(h) as f32).min(1.0);
                    if let Some(img) = s3formats::complate::render(pkgs, &mat.complate, &mat.keys, ((w as f32 * scale) as usize).max(16), ((h as f32 * scale) as usize).max(16)) {
                        let dds = crate::ddsw::encode_dds(&img);
                        for k in in_towns.iter().filter(|k| k.2 == t.2 && **k != t) {
                            let _ = std::fs::write(root.tex_path(*k), &dds);
                        }
                        let _ = std::fs::write(root.tex_path(t), dds);
                        continue;
                    }
                }
                if !root.tex_path(t).exists()
                    && let Some(dds) = crate::bake::bake_texture(pkgs, t, crate::bake::OBJECT_TEX_MAX, false)
                {
                    let _ = std::fs::write(root.tex_path(t), dds);
                }
            }
            w.add(m, &b).map_err(|e| e.to_string())?;
        }
    }
    // The staircases and railings the catalogue shows, their pieces with the fences'.
    let catalogued = |t: u32| -> Vec<(s3pkg::ResourceKey, String, i32, Vec<u64>)> {
        let mut keys: Vec<s3pkg::ResourceKey> = pkgs.keys_of_type(t).copied().collect();
        keys.sort();
        keys.dedup_by_key(|k| k.i);
        let all: Vec<(s3pkg::ResourceKey, String, i32, bool)> = keys
            .into_iter()
            .filter_map(|k| {
                let c = crate::fences::catalog_entry(&pkgs.read(&k)?)?;
                let name = strings.get(&c.name_guid).cloned().filter(|n| !n.is_empty())?;
                Some((k, name, c.price.round() as i32, c.shown))
            })
            .collect();
        let mut out: Vec<(s3pkg::ResourceKey, String, i32, Vec<u64>)> = all
            .iter()
            .filter(|a| a.3)
            .map(|(k, n, p, _)| {
                let twins = std::iter::once(k.i).chain(all.iter().filter(|a| &a.1 == n && a.0.i != k.i).map(|a| a.0.i)).collect();
                (*k, n.clone(), *p, twins)
            })
            .collect();
        out.sort_by_key(|(_, n, p, _)| (*p, n.clone()));
        out.dedup_by(|a, b| a.1 == b.1);
        out
    };
    let stairs: Vec<StairStyle> = catalogued(0x049C_A4CD)
        .into_iter()
        .filter_map(|(k, name, price, thumbs)| {
            let (flight, start, side) = crate::building::stair_pieces(pkgs, &k);
            flight?;
            Some(StairStyle { key: crate::types::key_of(&k), name, price, flight, start, side, thumbs })
        })
        .collect();
    let rails: Vec<RailStyle> = catalogued(0x04C5_8103)
        .into_iter()
        .filter_map(|(k, name, _, thumbs)| {
            let (rail, start, post) = crate::building::rail_pieces(pkgs, &k);
            rail?;
            Some(RailStyle { key: crate::types::key_of(&k), name, rail, start, post, thumbs })
        })
        .collect();
    let pieces = stairs.iter().flat_map(|s| [s.flight, s.start, s.side]).chain(rails.iter().flat_map(|r| [r.rail, r.start, r.post])).flatten();
    for m in pieces.collect::<Vec<_>>() {
        if !seen.insert(m) {
            continue;
        }
        let b = crate::bake::bake_model(pkgs, &crate::types::rkey(m));
        for t in b.parts.iter().filter_map(|p| p.texture) {
            if !root.tex_path(t).exists()
                && let Some(dds) = crate::bake::bake_texture(pkgs, t, crate::bake::OBJECT_TEX_MAX, false)
            {
                let _ = std::fs::write(root.tex_path(t), dds);
            }
        }
        w.add(m, &b).map_err(|e| e.to_string())?;
    }
    w.finish().map_err(|e| e.to_string())?;
    Ok((styles.into_iter().map(|(s, _)| s).collect(), stairs, rails))
}

/// How big a fence's material is drawn (the longer side).
const FENCE_TEX_MAX: usize = 512;

/// The catalogue's SpeedTree objects (trees, shrubs, flowers: their OBJK's model is a
/// SpeedTree), each with its species' billboard baked.
fn bake_garden(root: &BakeRoot, pkgs: &PackageSet) -> Vec<(crate::types::Key, crate::types::TreeKindBaked)> {
    const T_SPEEDTREE: u32 = 0x00B552EA;
    let catalog: Vec<crate::types::CatalogEntry> = read_value(&root.global_dir().join("catalog.bin")).unwrap_or_default();
    let found: Vec<(crate::types::Key, u64)> = crate::bake::par_map(&catalog, |c| {
        if c.price <= 0 || !c.models.is_empty() {
            return None;
        }
        let d = pkgs.read(&crate::types::rkey(c.objd))?;
        let objk = s3formats::object::objd_objk(pkgs, &d)?;
        let m = objk.model_key.filter(|k| k.t == T_SPEEDTREE)?;
        Some((c.objd, m.i))
    })
    .into_iter()
    .flatten()
    .collect();
    let mut kinds: Vec<u64> = found.iter().map(|f| f.1).collect();
    kinds.sort();
    kinds.dedup();
    let (baked, textures) = crate::trees::bake_tree_kinds(pkgs, &kinds);
    crate::bake::bake_textures(root, pkgs, &textures, 512, "Converting: garden", &|_| {});
    let by_kind: HashMap<u64, crate::types::TreeKindBaked> = baked.into_iter().map(|k| (k.kind, k)).collect();
    found.into_iter().filter_map(|(objd, kind)| Some((objd, by_kind.get(&kind)?.clone()))).collect()
}

pub fn bake_gamedata(root: &BakeRoot, pkgs: &PackageSet, install_root: &std::path::Path, progress: &dyn Fn(&str)) -> Result<usize, String> {
    progress("Converting: moodlets, traits and skills…");
    let path = install_root.join("Game").join("Bin").join("Gameplay").join("GameplayData.package");
    let pkg = Package::open(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    // The package's XML by name.
    let mut names: HashMap<u64, String> = HashMap::new();
    for e in pkg.of_type(T_NMAP) {
        if let Ok(d) = pkg.read(e) {
            names.extend(s3formats::audio::parse_name_map(&d));
        }
    }
    // (Tuning for a class is named after it with a hash: `Writing_0x49f73ba878b269dc`.)
    let xml = |name: &str| -> Option<String> {
        let named = |n: &String| n.eq_ignore_ascii_case(name) || n.strip_prefix(name).is_some_and(|rest| rest.starts_with("_0x"));
        let e = pkg.of_type(T_XML).find(|e| names.get(&e.key.i).is_some_and(named))?;
        pkg.read(e).ok().map(|d| String::from_utf8_lossy(&d).into_owned())
    };
    let strings = s3formats::stbl::load_english(pkgs);
    let text = |sheet: &str, key: &str| -> String {
        if key.is_empty() {
            return String::new();
        }
        strings.get(&s3pkg::fnv64(&format!("Gameplay/Excel/{sheet}:{key}").to_ascii_lowercase())).cloned().unwrap_or_default()
    };
    let num = |f: &HashMap<String, String>, k: &str| f.get(k).and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
    let get = |f: &HashMap<String, String>, k: &str| f.get(k).cloned().unwrap_or_default();

    let mut out = GameDataBaked { version: GAMEDATA_VERSION, ..Default::default() };
    // The social interactions: the base game's. (The packs' are left: theirs are mostly bound to
    // what those packs bring, a celebrity, a degree, the future, under tests in their code.)
    // The objects' breakage and repair tuning, every class that breaks.
    for e in pkg.of_type(T_XML) {
        let Some(name) = names.get(&e.key.i) else { continue };
        let class = name.split("_0x").next().unwrap_or(name);
        if class.contains('+') {
            continue;
        }
        let Ok(d) = pkg.read(e) else { continue };
        let x = String::from_utf8_lossy(&d);
        if x.contains("StartPercentChanceBreak")
            && let Some(t) = repair_tuning(class, &x)
            && !out.repairs.iter().any(|r| r.class == t.class)
        {
            out.repairs.push(t);
        }
        if let Some(at) = x.find("<EnergyMultiplier value=\"")
            && let Some(v) = x[at + 25..].split('"').next().and_then(|v| v.trim().parse::<f32>().ok())
            && !out.energy_multipliers.iter().any(|(c, _)| c == class)
        {
            out.energy_multipliers.push((class.to_string(), v));
        }
        if let Some(at) = x.find("<EnvironmentScore value=\"")
            && let Some(v) = x[at + 25..].split('"').next().and_then(|v| v.trim().parse::<f32>().ok())
            && v != 0.0
            && !out.environment_scores.iter().any(|(c, _)| c == class)
        {
            out.environment_scores.push((class.to_string(), v));
        }
        if let Some(c) = appliance_cooking(class, &x)
            && !out.appliance_cooking.iter().any(|o| o.class == c.class)
        {
            out.appliance_cooking.push(c);
        }
        if (x.contains("<kJumpTuning>") || x.contains("<kHighTuning>"))
            && let Some(t) = horse_jump_tuning(class, &x)
            && !out.horse_jumps.iter().any(|o| o.class == t.class)
        {
            out.horse_jumps.push(t);
        }
    }
    // The interactions' need changes, each class's (the game's ITUNs).
    for e in pkg.of_type(T_ITUN) {
        let Ok(d) = pkg.read(e) else { continue };
        if let Some(r) = interaction_rates(&String::from_utf8_lossy(&d))
            && !out.interaction_rates.iter().any(|o| o.class == r.class && o.interaction == r.interaction)
        {
            out.interaction_rates.push(r);
        }
    }
    // (The base game's, then each pack's: their socials too, where what they ask is known.)
    let tables = std::iter::once("SocialData_BaseGame".to_string()).chain((1..=11).map(|n| format!("SocialData_EP{n}")));
    let mut found = false;
    for table in tables {
        let Some(x) = xml(&table) else { continue };
        found = true;
        for a in social_actions(&x, &|key| text("Socializing/Action", key)) {
            if !out.socials.iter().any(|s| s.key == a.key) {
                out.socials.push(a);
            }
        }
    }
    if found {
        // (How they go: the general rules and the conversation's contexts.)
        if let Some(s) = xml("Socializing") {
            out.general_rules = general_rules(&s);
            out.stcs = stc_infos(&s);
        }
        // (And the topics they're offered under, and the contexts.)
        if let Some(t) = xml("SocializingActionAvailability") {
            out.social_menus = social_menus(&t);
            out.social_topics = topic_infos(&t);
            for (topic, action, first) in social_topics(&t) {
                for s in out.socials.iter_mut().filter(|s| s.key == action) {
                    if !s.topics.iter().any(|x| x.0 == topic && x.1 == first) {
                        s.topics.push((topic.clone(), first));
                    }
                }
            }
        }
    }
    // The idle animations.
    if let Some(x) = xml("Idles") {
        out.idles = IdleTables {
            standing: idle_rows(&x, "StandingIdle", "").into_iter().next().map(|g| g.1).unwrap_or_default(),
            mood: idle_rows(&x, "MoodIdle", "MoodFlavor"),
            traits: idle_rows(&x, "TraitIdle", "Trait"),
            buffs: idle_rows(&x, "BuffIdle", "BuffName"),
            reactions: idle_rows(&x, "Reactions", "ReactionType"),
            faces: {
                let mut faces: Vec<(String, Vec<(String, f32)>)> = Vec::new();
                for r in records(&x, "FacialOverlays").into_iter().skip(1) {
                    // (The table names one clip with a doubled underscore: `angry2__noblink`.)
                    let (cat, clip) = (r.get("Category").cloned().unwrap_or_default(), r.get("Clip").cloned().unwrap_or_default().replace("__", "_"));
                    if cat.is_empty() || clip.is_empty() {
                        continue;
                    }
                    let w = r.get("Weight").and_then(|w| w.parse::<f32>().ok()).unwrap_or(1.0);
                    match faces.iter_mut().find(|f| f.0 == cat) {
                        Some(f) => f.1.push((clip, w)),
                        None => faces.push((cat, vec![(clip, w)])),
                    }
                }
                faces
            },
        };
    }
    progress("Converting: object effect slots…");
    let mut objds: Vec<s3pkg::ResourceKey> = pkgs.keys_of_type(s3pkg::types::OBJD).copied().collect();
    objds.sort();
    out.fx_slots = crate::bake::par_map(&objds, |k| {
        let fx = s3formats::object::object_fx_slots(pkgs, k);
        (!fx.is_empty()).then(|| (crate::types::key_of(k), fx))
    })
    .into_iter()
    .flatten()
    .collect();
    // (Only sinks set in counters: their bowls drawn through the counter top.)
    let sinks: Vec<s3pkg::ResourceKey> = objds.iter().filter(|k| pkgs.read(k).and_then(|d| s3formats::object::objd_objk(pkgs, &d)).and_then(|o| o.script_class).is_some_and(|s| s.contains("SinkCounter"))).copied().collect();
    out.basins = crate::bake::par_map(&sinks, |k| s3formats::object::object_basin(pkgs, k).map(|pts| (crate::types::key_of(k), pts))).into_iter().flatten().collect();
    progress(&format!("sink basins: {} of {} counter sinks ({} objects)", out.basins.len(), sinks.len(), objds.len()));
    out.route_slots = crate::bake::par_map(&objds, |k| {
        let r = s3formats::object::object_route_slots(pkgs, k);
        (!r.is_empty()).then(|| (crate::types::key_of(k), r))
    })
    .into_iter()
    .flatten()
    .collect();
    // Buffs: rows without a SKU belong to the base game.
    // (The packs' buffs too, as Seasons' Getting Chilly or Soaked, when the base game hasn't one
    // by that name.)
    let buff_rows = records(&xml("Buffs").ok_or("no Buffs table")?, "BuffList");
    let base = |f: &HashMap<String, String>| f.get("SKU").is_none_or(|s| s == "BaseGame" || s == "None");
    let base_hex: std::collections::HashSet<String> = buff_rows.iter().filter(|f| base(f)).filter_map(|f| f.get("Hex").cloned()).collect();
    for f in buff_rows {
        let hex = get(&f, "Hex");
        if hex.is_empty() || (!base(&f) && base_hex.contains(&hex)) || out.buffs.iter().any(|b| b.hex == hex) {
            continue;
        }
        let name_key = get(&f, "BuffName");
        out.buffs.push(BuffInfo {
            name: text("Buffs/BuffList", &name_key),
            desc: text("Buffs/BuffList", &get(&f, "BuffDescription")),
            icon: get(&f, "ThumbFilename"),
            axis: get(&f, "AxisEffected"),
            value: num(&f, "EffectValue") as i32,
            timeout: num(&f, "TimeoutLength"),
            hex,
        });
    }
    for f in records(&xml("Traits").ok_or("no Traits table")?, "TraitList") {
        let hex = get(&f, "Hex");
        if hex.is_empty() {
            continue;
        }
        let name_key = get(&f, "Name");
        out.traits.push(TraitInfo {
            name: text("Traits/TraitList", &name_key),
            desc: text("Traits/TraitList", &get(&f, "Description")),
            icon: get(&f, "ThumbFilename"),
            icon_small: get(&f, "ThumbPieMenu"),
            category: get(&f, "Category"),
            points: num(&f, "Points").max(0.0) as u32,
            score: num(&f, "Points") as i32,
            weight: num(&f, "RandomWeight"),
            random: !get(&f, "CanBeLearnedRandomly").eq_ignore_ascii_case("false"),
            predicate: text("Traits/TraitList", &get(&f, "Predicate")),
            hex,
        });
    }
    // The hot beverage machine's drinks' names.
    {
        let s = |key: &str| strings.get(&s3pkg::fnv64(&key.to_ascii_lowercase())).cloned().unwrap_or_default();
        let m = |k: &str| s(&format!("Gameplay/Objects/Appliances/HotBeverageMachine:{k}"));
        let list = |p: &str, n: usize| (0..n).map(|i| m(&format!("{p}{i}"))).collect::<Vec<_>>();
        let make = |k: &str| s(&format!("Gameplay/Objects/Appliances/HotBeverageMachine/MakeHotBeverage:{k}"));
        let serve = |k: &str| s(&format!("Gameplay/Objects/Appliances/HotBeverageMachine/ServeHotBeverages:{k}"));
        // (The counts are its tuning's: `kStylePatternCount`...)
        out.drinks = DrinkNames {
            patterns: list("Pattern_", 4),
            mixins: list("Mixin_", 3),
            flavors: list("Flavor_", 6),
            creams: list("Cream_", 4),
            tuples: list("Tuple_", 5),
            plain: m("BoringDrink"),
            try_else: m("TrySomethingElse").trim().to_string(),
            drink: ["DrinkInteractionName", "DrinkInteractionName_Evil", "DrinkInteractionName_Good", "DrinkInteractionName_Daredevil"].map(make),
            serve: ["InteractionName", "EvilInteractionName", "GoodInteractionName", "ExtremeInteractionName"].map(serve),
        };
    }
    // The Equestrian Center's competition tables (its data sheet, not its tuning).
    if let Some(e) = pkg.of_type(T_XML).find(|e| names.get(&e.key.i).is_some_and(|n| n == "EquestrianCenter"))
        && let Ok(d) = pkg.read(e)
    {
        out.equestrian = equestrian_tables(&String::from_utf8_lossy(&d));
    }
    if let Some(skills) = xml("Skills") {
        let rows = records(&skills, "SkillList");
        // (The first row is every skill's default.)
        let default = rows.first().cloned().unwrap_or_default();
        for f in rows {
            let hex = get(&f, "Hex");
            let mut total = 0;
            let points = (1..=10)
                .map(|n| {
                    let k = format!("Level_{n}");
                    total += f.get(&k).or(default.get(&k)).and_then(|v| v.trim().parse::<u32>().ok()).unwrap_or(0);
                    total
                })
                .collect();
            // (The packs' skills that show in the skills panel too: Late Night's piano and
            // drums, Into the Future's laser harp...)
            if hex.is_empty() || (f.get("CodeVersion").is_some_and(|s| s != "BaseGame") && get(&f, "IconKey").is_empty()) {
                continue;
            }
            out.skills.push(SkillInfo {
                name: text("Skills/SkillList", &get(&f, "SkillName")),
                desc: text("Skills/SkillList", &get(&f, "SkillDescription")),
                desc_female: text("Skills/SkillList", &format!("{}_Female", get(&f, "SkillDescription"))),
                icon: get(&f, "IconKey"),
                wish_icon: get(&f, "DreamsAndPromisesIcon"),
                object_icon: get(&f, "SkillUIIcon"),
                max_level: num(&f, "MaxSkillLevel") as u32,
                points,
                hex,
            });
        }
        for skill in ["Guitar", "Piano", "Drums", "BassGuitar", "LaserHarp"] {
            for f in records(&skills, skill) {
                let clip = get(&f, "AudioClipName");
                if clip.is_empty() {
                    continue;
                }
                out.compositions.push(CompositionInfo {
                    skill: skill.to_string(),
                    name: text(&format!("Skills/{skill}"), &get(&f, "CompositionName")),
                    clip,
                    master: get(&f, "IsMaster").eq_ignore_ascii_case("true"),
                });
            }
        }
    }

    // Careers: the base game's full-time careers and part-time jobs, each with its own table
    // of levels (and branches).
    let events_xml = xml("CareerEvents").unwrap_or_default();
    if let Some(careers) = xml("Careers") {
        let day_bit = |d: &str| match d.trim() {
            "M" => 1u8,
            "T" => 2,
            "W" => 4,
            "R" => 8,
            "F" => 16,
            "S" => 32,
            "U" => 64,
            _ => 0,
        };
        let list = records(&careers, "CareerList");
        // (Columns a row leaves out are the first row's, the defaults.)
        let list_default = list.first().cloned().unwrap_or_default();
        for f in list.iter().skip(1) {
            let f = &{
                let mut f = f.clone();
                for (k, v) in &list_default {
                    f.entry(k.clone()).or_insert_with(|| v.clone());
                }
                f
            };
            let name_key = get(f, "CareerName");
            let table = get(&f, "TableName");
            let category = get(&f, "Category");
            // (The packs' careers too: Education, Film, Fortune Teller, Game Developer, Sports Agent,
            // Art Appraiser, Astronomer, the Bot Arena; each worked at its own rabbit hole.)
            if name_key.is_empty() || table.is_empty() {
                continue;
            }
            if category != "FullTime" && category != "PartTime" {
                continue;
            }
            let mut levels = Vec::new();
            let mut last_skill: Vec<String> = Vec::new();
            let rows = records(&careers, &table);
            let row_default = rows.first().cloned().unwrap_or_default();
            for r in rows {
                let r = {
                    let mut r = r;
                    for (k, v) in &row_default {
                        r.entry(k.clone()).or_insert_with(|| v.clone());
                    }
                    r
                };
                let level = num(&r, "Level") as u32;
                if level == 0 {
                    continue;
                }
                let title_key = get(&r, "Title");
                let skills: Vec<String> = (1..=4)
                    .filter(|i| r.get(&format!("Metric{i}")).is_some_and(|m| m == "SkillX"))
                    .filter_map(|i| r.get(&format!("Args{i}")).cloned())
                    .collect();
                // (Rows that don't name the skill keep the previous level's.)
                if !skills.is_empty() {
                    last_skill = skills;
                }
                let start = num(&r, "StartTime");
                levels.push(CareerLevelInfo {
                    level,
                    branch: r.get("BranchName").cloned().unwrap_or_else(|| "Base".into()),
                    title: text(&format!("Careers/{table}"), &title_key),
                    title_female: text(&format!("Careers/{table}"), &format!("{title_key}_Female")),
                    hourly: num(&r, "BasePay"),
                    start,
                    hours: num(&r, "DayLength"),
                    wakeup: num(&r, "WakeupTime"),
                    metrics: (1..=4)
                        .filter_map(|i| {
                            let m = get(&r, &format!("Metric{i}"));
                            // (`Sims3.Gameplay.Careers.MetricMood, Sims3GameplaySystems` is `Mood`.)
                            let kind = m.split(',').next()?.rsplit('.').next()?.trim().trim_start_matches("Metric").to_string();
                            if kind.is_empty() {
                                return None;
                            }
                            let map: Vec<f32> = get(&r, &format!("Mappings{i}")).split(',').filter_map(|v| v.trim().parse().ok()).collect();
                            Some(CareerMetric { kind, mappings: if map.len() == 3 { [map[0], map[1], map[2]] } else { [0.0; 3] }, arg: get(&r, &format!("Args{i}")) })
                        })
                        .collect(),
                    has_boss: get(&r, "HasBoss").eq_ignore_ascii_case("true") || get(&r, "HasBoss") == "1",
                    days: get(&r, "DaysToWork").split(',').map(day_bit).fold(0, |a, b| a | b),
                    skills: last_skill.clone(),
                    outfits: ["OutfitMale", "OutfitFemale", "OutfitMaleElder", "OutfitFemaleElder"].map(|c| get(&r, c)),
                    reward: get(&r, "PromotionRewardData").trim().to_string(),
                });
            }
            if levels.is_empty() {
                continue;
            }
            let n = |k: &str, d: f32| f.get(k).and_then(|v| v.trim().parse::<f32>().ok()).unwrap_or(d);
            out.careers.push(CareerInfo {
                name: text("Careers/CareerList", &name_key),
                desc: text("Careers/CareerList", &get(f, "CareerDescription")),
                offer: text("Careers/CareerList", &get(f, "Text_JobOffer")),
                icon: get(f, "DreamsAndPromisesIcon"),
                flow: [n("MaxPerfFlow", 14.0), n("MinPerfFlow", -8.0), n("MaxPerfFlowMaxLevel", 8.0), n("MinPerfFlowMaxLevel", -10.0)],
                miss_work: n("MissWorkPerf", -10.0),
                bonus_hours: n("BonusAmountInHours", 12.0),
                fun_per_hour: n("FunStressPerHour", -5.0),
                coworkers: (n("MinCoworkers", 2.0) as u8, n("MaxCoworkers", 4.0) as u8),
                part_time: category == "PartTime",
                events: career_events(&events_xml, &name_key, &|k| text(&format!("CareerEvents/{name_key}"), k)),
                tones: ["WorkHardTone", "TakeItEasyTone", "MeetCoworkersTone", "HangWithCoworkersTone", "SuckUpToBossTone", "SleepAtWorkTone", "ExtraTone1", "ExtraTone2", "ExtraTone3", "ExtraTone4", "ExtraTone5"]
                    .iter()
                    .filter_map(|c| {
                        let key = get(f, c);
                        (!key.is_empty()).then(|| (c.to_string(), key.clone(), text("Careers/CareerList", &key)))
                    })
                    .collect(),
                hex: name_key,
                levels,
            });
        }
    }

    // The wishes: their types, the dream trees, the tables beside them (`dnp`).
    {
        let words = |k: &str| strings.get(&s3pkg::fnv64(&k.to_ascii_lowercase())).cloned().unwrap_or_default();
        let rows = xml("DreamsAndPromisesNodes").map(|x| records(&x, "Primitives")).unwrap_or_default();
        let (primitives, names) = crate::dnp::primitives(&rows, &words);
        let known: std::collections::HashSet<u32> = primitives.iter().map(|p| p.id).collect();
        let mut trees: Vec<crate::dnp::DnpTree> = pkg
            .of_type(crate::dnp::T_DREAM_TREE)
            .filter_map(|e| pkg.read(e).ok().and_then(|d| crate::dnp::tree(e.key.i, &String::from_utf8_lossy(&d), &|p| known.contains(&p))))
            .collect();
        trees.sort_by_key(|t| t.id);
        let misc = xml("MiscDnPData").unwrap_or_default();
        let mut equivalent: Vec<Vec<u32>> = Vec::new();
        for r in records(&misc, "EquivalentNodes").iter().skip(1) {
            let Some(p) = r.get("Primitives").and_then(|v| v.parse::<u32>().ok()) else { continue };
            if r.get("GroupName").is_some_and(|g| !g.is_empty()) || equivalent.is_empty() {
                equivalent.push(Vec::new());
            }
            if let Some(g) = equivalent.last_mut() {
                g.push(p);
            }
        }
        let after_death = records(&misc, "SpecialValidityNodes")
            .iter()
            .skip(1)
            .filter(|r| r.get("IsValidAfterDeath").is_some_and(|v| v.eq_ignore_ascii_case("true")))
            .filter_map(|r| r.get("Primitives").and_then(|v| v.parse().ok()))
            .collect();
        let links = xml("LinkedWishes")
            .map(|x| records(&x, "Wishes"))
            .unwrap_or_default()
            .iter()
            .skip(1)
            .filter_map(|r| {
                let prim = *names.get(r.get("PrimitiveId")?)?;
                let lifetime = *names.get(r.get("DreamId")?)?;
                (known.contains(&prim) && known.contains(&lifetime)).then(|| crate::dnp::DnpLink {
                    prim,
                    subject: r.get("Subject").cloned().unwrap_or_default(),
                    number: r.get("Number").and_then(|v| v.parse().ok()),
                    lifetime,
                })
            })
            .collect();
        let icons = xml("DnPDefaultIcons").unwrap_or_default();
        let subject_icons = records(&icons, "PrimaryDynamicIcons").iter().map(|r| (get(r, "SubjectType"), get(r, "IconName"))).collect();
        let number_icons = records(&icons, "SecondaryDynamicIcons").iter().skip(1).filter_map(|r| Some((r.get("NumberValue")?.parse().ok()?, get(r, "IconName")))).collect();
        let mut categories: Vec<crate::dnp::DnpCategory> = Vec::new();
        for r in xml("ObjectCategoryData").map(|x| records(&x, "Categories")).unwrap_or_default().iter().skip(1) {
            let key = get(r, "Key");
            if key.is_empty() || !get(r, "CodeVersion").eq_ignore_ascii_case("BaseGame") {
                continue;
            }
            let class = get(r, "ClassName");
            match categories.iter_mut().find(|c| c.key == key) {
                Some(c) => c.classes.push(class),
                None => categories.push(crate::dnp::DnpCategory {
                    name: text("ObjectCategoryData/Categories", &key),
                    icon: get(r, "DreamsAndPromisesIcon"),
                    vacation: get(r, "AllowOnVacation").eq_ignore_ascii_case("true"),
                    classes: vec![class],
                    key,
                }),
            }
        }
        progress(&format!("wishes: {} types, {} trees ({} nodes)", primitives.len(), trees.len(), trees.iter().map(|t| t.nodes.len()).sum::<usize>()));
        out.dnp = crate::dnp::DnpData { primitives, trees, equivalent, after_death, links, subject_icons, number_icons, categories };
    }

    // The build catalogue's wallpapers and floors, each rendered in its first swatch (under the
    // key lot coverings use for catalogue patterns).
    progress("Converting: wallpapers and floors…");
    {
        let mut keys: Vec<s3pkg::ResourceKey> = pkgs.keys_of_type(s3formats::catalog::T_CWAL).copied().collect();
        keys.sort();
        keys.dedup_by_key(|k| k.i);
        let done = std::sync::atomic::AtomicUsize::new(0);
        let found: Vec<PatternInfo> = crate::bake::par_map(&keys, |k| {
            let p = s3formats::catalog::WallFloorPattern::parse(&pkgs.read(k)?).ok()?;
            done.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let floor = match p.pattern_type {
                s3formats::catalog::PATTERN_FLOOR => true,
                s3formats::catalog::PATTERN_WALL => false,
                _ => return None,
            };
            let name = strings.get(&p.name_guid).cloned().unwrap_or_default();
            if !p.in_catalog || p.price <= 0.0 || name.is_empty() {
                return None;
            }
            let texture = (crate::types::T_COVER, if floor { 4 } else { 3 }, k.i);
            let (w, h) = if floor { (256, 256) } else { (256, 512) };
            // Its colour presets, each drawn once (the first under the pattern's own key; some
            // patterns list the same preset twice).
            let mut seen: Vec<String> = Vec::new();
            let mut swatches = Vec::new();
            let mut channels = Vec::new();
            for (i, m) in p.materials.iter().enumerate() {
                let sig = format!("{:?}", m.complate.blocks);
                if seen.contains(&sig) || swatches.len() >= PATTERN_SWATCHES {
                    continue;
                }
                seen.push(sig);
                let key = if i == 0 { texture } else { (crate::types::T_COVER, (if floor { 4 } else { 3 }) | (i as u32) << 8, k.i) };
                let path = root.tex_path(key);
                if !path.exists() || s3formats::complate::uses_escaped_names(&m.complate) && crate::bake::drawn_before_names_fixed(&path) {
                    let Some(img) = s3formats::complate::render(pkgs, &m.complate, &m.keys, w, h) else { continue };
                    if std::fs::write(&path, crate::ddsw::encode_dds(&img)).is_err() {
                        continue;
                    }
                }
                swatches.push(key);
                channels.push(m.complate.solid_channels());
            }
            if swatches.first() != Some(&texture) {
                return None;
            }
            Some(PatternInfo { name, price: p.price.round() as i32, floor, sort_flags: p.sort_flags, texture, cwal: k.i, swatches, channels })
        })
        .into_iter()
        .flatten()
        .collect();
        out.patterns = found;
        out.patterns.sort_by(|a, b| a.floor.cmp(&b.floor).then(a.price.cmp(&b.price)).then(a.name.cmp(&b.name)));
        out.patterns.dedup_by(|a, b| a.floor == b.floor && a.name == b.name);
    }

    // Blueprints: each `bp…` object's `Blueprint` XML (the last XML its OBJD names).
    progress("Converting: blueprints…");
    {
        let catalog: Vec<crate::types::CatalogEntry> = read_value(&root.global_dir().join("catalog.bin")).unwrap_or_default();
        let bps: Vec<&crate::types::CatalogEntry> = catalog.iter().filter(|c| c.price > 0 && c.script.ends_with("Core.Blank") && c.instance_name.to_ascii_lowercase().starts_with("bp")).collect();
        let drawn = std::sync::Mutex::new(std::collections::HashSet::<u64>::new());
        // A covering: a product's (CWAL) preset, or the blueprint's own; drawn once, under a key
        // of what it is.
        let cover = |product: Option<&str>, preset_id: Option<usize>, custom: Option<&str>, floor: bool| -> Option<crate::types::Key> {
            let (w, h) = if floor { (256, 256) } else { (256, 512) };
            let (sig, img): (u64, Box<dyn Fn() -> Option<s3formats::dds::Rgba>>) = match custom {
                Some(xml) => (s3pkg::fnv64(xml), Box::new(move || s3formats::complate::render_preset(pkgs, xml, 512, false))),
                None => {
                    let p: Vec<u64> = product?.split(',').filter_map(|v| v.trim().parse().ok()).collect();
                    let key = s3pkg::ResourceKey::new(*p.first()? as u32, *p.get(1)? as u32, p.get(3)? << 32 | p.get(2)?);
                    let i = preset_id.unwrap_or(0);
                    (key.i ^ (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15), Box::new(move || {
                        let pat = s3formats::catalog::WallFloorPattern::parse(&pkgs.read(&key).or_else(|| pkgs.read_ti(key.t, key.i))?).ok()?;
                        let m = pat.materials.get(i).or(pat.materials.first())?;
                        s3formats::complate::render(pkgs, &m.complate, &m.keys, w, h)
                    }))
                }
            };
            let k = (crate::types::T_COVER, if floor { 6 } else { 7 }, sig);
            if drawn.lock().unwrap().insert(k.2 ^ floor as u64) && !root.tex_path(k).exists() {
                let img = img()?;
                std::fs::write(root.tex_path(k), crate::ddsw::encode_dds(&img)).ok()?;
            }
            root.tex_path(k).exists().then_some(k)
        };
        let key3 = |s: &str| -> Option<crate::types::Key> {
            let p: Vec<u64> = s.split(',').filter_map(|v| v.trim().parse().ok()).collect();
            Some((*p.first()? as u32, *p.get(1)? as u32, p.get(3)? << 32 | p.get(2)?))
        };
        let f = |t: &str, a: &str| attr(t, a).and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
        let token = |k: &str| -> String {
            match k.split_once('_') {
                Some(("BPrintDimensions", d)) => d.split_once('_').map_or(String::new(), |(a, b)| format!("({a}x{b})")),
                _ => strings.get(&s3pkg::fnv64(&format!("Gameplay/Objects/Blueprints:{k}").to_ascii_lowercase())).cloned().unwrap_or_default(),
            }
        };
        // (Each room kind's room in the catalogue's tabs: the homes' kinds only, not the resorts'
        // and pools'.)
        let rooms: [(&str, u8); 17] = [
            ("LivingRoom", 1),
            ("FamilyRoom", 1),
            ("HomeTheater", 1),
            ("Foyer", 1),
            ("Hallway", 1),
            ("DiningRoom", 2),
            ("Kitchen", 3),
            ("KidsRoom", 4),
            ("Bathroom", 5),
            ("MasterBedroom", 6),
            ("SpareBedroom", 6),
            ("Bedroom", 6),
            ("Study", 7),
            ("HomeOffice", 7),
            ("ArtStudio", 7),
            ("InHouseGym", 7),
            ("Studio", 7),
        ];
        let found: Vec<BlueprintInfo> = crate::bake::par_map(&bps, |c| {
            let d = pkgs.read(&crate::types::rkey(c.objd))?;
            // (The XML among the OBJD's resource keys: type, group, instance.)
            let xml_key = d.windows(16).rev().find(|w| w[0..4] == 0x0333_406Cu32.to_le_bytes()).map(|w| s3pkg::ResourceKey::new(0x0333_406C, u32::from_le_bytes(w[4..8].try_into().unwrap()), u64::from_le_bytes(w[8..16].try_into().unwrap())))?;
            let x = String::from_utf8_lossy(&pkgs.read(&xml_key).or_else(|| pkgs.read_ti(xml_key.t, xml_key.i))?).into_owned();
            if !x.contains("<Blueprint") {
                return None;
            }
            // Its own presets (custom colours), by their place in the list.
            let presets: Vec<String> = x.split("<Preset ").skip(1).filter_map(|p| attr(&format!(" {p}"), "PresetXML").map(unescape)).collect();
            let side = |t: &str, s: &str, floor: bool| -> Option<crate::types::Key> {
                let custom = attr(t, &format!("{s}CustomPresetIndex")).and_then(|i| i.parse::<usize>().ok()).and_then(|i| presets.get(i));
                let pid = attr(t, &format!("{s}PresetId")).and_then(|i| i.parse().ok());
                cover(attr(t, &format!("{s}PresetProductKey")), pid, custom.map(|s| s.as_str()), floor)
            };
            let tags = |name: &str| -> Vec<String> { x.split(&format!("<{name} ")).skip(1).map(|t| format!(" {}", &t[..t.find('>').unwrap_or(t.len())])).collect() };
            let walls = tags("Wall").iter().map(|t| BlueprintWall { a: [f(t, "OriginX"), f(t, "OriginZ")], b: [f(t, "DestinationX"), f(t, "DestinationZ")], cover: [side(t, "LS", false), side(t, "RS", false)] }).collect();
            let mut floors: Vec<BlueprintFloor> = Vec::new();
            for t in tags("Floor") {
                let (x0, z0) = (f(&t, "X").round() as i16, f(&t, "Z").round() as i16);
                let q = attr(&t, "Quadrant").and_then(|v| v.parse::<u8>().ok()).unwrap_or(15);
                match floors.iter_mut().find(|fl| (fl.x, fl.z) == (x0, z0)) {
                    Some(fl) => fl.quarters |= q,
                    None => floors.push(BlueprintFloor { x: x0, z: z0, quarters: q, cover: side(&t, "", true) }),
                }
            }
            // (Objects, with what's in their slots after each: doors and windows set in walls.)
            let mut objects: Vec<BlueprintObject> = Vec::new();
            for part in x.split('<').skip(1) {
                let (name, rest) = part.split_once(' ').unwrap_or((part, ""));
                let t = format!(" {}", &rest[..rest.find('>').unwrap_or(rest.len())]);
                match name {
                    "Object" | "Door" | "Window" => {
                        let Some(objd) = attr(&t, "ResourceKey").and_then(key3) else { continue };
                        objects.push(BlueprintObject { objd, at: [f(&t, "X"), f(&t, "Y"), f(&t, "Z")], facing: f(&t, "Facing"), in_wall: name != "Object", slotted: Vec::new() });
                    }
                    "SlottedObject" => {
                        let (Some(objd), Some(o)) = (attr(&t, "ResourceKey").and_then(key3), objects.last_mut()) else { continue };
                        o.slotted.push((objd, attr(&t, "SlotID").and_then(|v| v.parse().ok()).unwrap_or(0), f(&t, "Facing")));
                    }
                    _ => {}
                }
            }
            let name: String = {
                let mut out = String::new();
                let mut rest = c.name.as_str();
                while let Some(a) = rest.find('{') {
                    out.push_str(&rest[..a]);
                    let Some(b) = rest[a..].find('}') else { break };
                    out.push_str(&token(&rest[a + 1..a + b]));
                    rest = &rest[a + b + 1..];
                }
                out.push_str(rest);
                out
            };
            let room = rooms.iter().find(|(r, _)| c.name.contains(&format!("{{BPrint_RoomType{r}}}")))?.1;
            let price = attr(&x, "TotalCost").and_then(|v| v.parse().ok()).unwrap_or(c.price);
            Some(BlueprintInfo { objd: c.objd, name, room, price, walls, floors, objects })
        })
        .into_iter()
        .flatten()
        .collect();
        out.blueprints = found;
        out.blueprints.sort_by(|a, b| a.room.cmp(&b.room).then(a.price.cmp(&b.price)).then(a.name.cmp(&b.name)));
        progress(&format!("Converting: {} blueprints", out.blueprints.len()));
    }

    // The minor pets: each tab's rows after its first (the defaults the rest fill in from).
    if let Some(x) = xml("MinorPets") {
        for kind in ["Turtles", "Snakes", "Lizards", "Rodents", "SmallBirds", "LargeBirds"] {
            let rows = records(&x, kind);
            let Some(defaults) = rows.first().cloned() else { continue };
            for r in rows.iter().skip(1) {
                let field = |k: &str| r.get(k).filter(|v| !v.is_empty()).or_else(|| defaults.get(k)).cloned().unwrap_or_default();
                let species = field("Species");
                if species.is_empty() {
                    continue;
                }
                let sheet = format!("MinorPets/{kind}");
                out.minor_pets.push(MinorPetInfo {
                    kind: kind.to_string(),
                    name: text(&sheet, &field("Name")),
                    desc: text(&sheet, &field("Description")),
                    rarity: field("Rarity"),
                    min_value: field("MinValue").parse().unwrap_or(0),
                    max_value: field("MaxValue").parse().unwrap_or(100),
                    stockable: field("Stockable").eq_ignore_ascii_case("true"),
                    catch_chance: field("CatchChance").parse().unwrap_or(0.5),
                    hunt: (!field("MinHuntSkillLevel").is_empty()).then(|| {
                        let n = |k: &str, or: f32| field(k).parse::<f32>().unwrap_or(or);
                        (n("MinHuntSkillLevel", 0.0) as u8, n("MaxHuntSkillLevel", 10.0) as u8, n("MinHuntWeight", 1.0), n("MaxHuntWeight", 10.0))
                    }),
                    model: field("ModelName"),
                    species,
                });
            }
        }
        progress(&format!("Converting: {} minor pets", out.minor_pets.len()));
    }

    // The foundations' and decks' styles: each one's sides' wall covering drawn.
    progress("Converting: foundation styles…");
    {
        let mut keys: Vec<s3pkg::ResourceKey> = pkgs.keys_of_type(0x316C_78F2).copied().collect();
        keys.sort();
        keys.dedup_by_key(|k| k.i);
        let mut styles: Vec<FoundationStyle> = crate::bake::par_map(&keys, |k| {
            let d = pkgs.read(k)?;
            let c = crate::fences::catalog_entry(&d)?;
            let name = strings.get(&c.name_guid).cloned().filter(|n| !n.is_empty())?;
            if !c.shown {
                return None;
            }
            // (Its TGI list: at the offset in its second word, counted; the CWAL in it.)
            let u32_at = |o: usize| d.get(o..o + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()));
            let at = u32_at(4)? as usize + 8;
            let n = u32_at(at)?.min(16) as usize;
            let cwal = (0..n).find_map(|i| {
                let o = at + 4 + i * 16;
                if u32_at(o)? != s3formats::catalog::T_CWAL { return None }
                Some(s3pkg::ResourceKey::new(u32_at(o)?, u32_at(o + 4)?, (u32_at(o + 12)? as u64) << 32 | u32_at(o + 8)? as u64))
            })?;
            let p = s3formats::catalog::WallFloorPattern::parse(&pkgs.read(&cwal).or_else(|| pkgs.read_ti(cwal.t, cwal.i))?).ok()?;
            let texture = (crate::types::T_COVER, 3, cwal.i);
            let path = root.tex_path(texture);
            if !path.exists() {
                let m = p.materials.first()?;
                let img = s3formats::complate::render(pkgs, &m.complate, &m.keys, 256, 512)?;
                std::fs::write(&path, crate::ddsw::encode_dds(&img)).ok()?;
            }
            Some(FoundationStyle { key: crate::types::key_of(k), name, desc: String::new(), price: c.price.round() as i32, texture })
        })
        .into_iter()
        .flatten()
        // (The foundation tool's square kinds: not the diagonal tool's diamonds, the pool's and the
        // fountain's, nor the friezes.)
        .filter(|s| !s.name.starts_with("Diamond") && !["Pool", "Fountain", "Frieze"].contains(&s.name.as_str()))
        .collect();
        styles.sort_by(|a, b| a.price.cmp(&b.price).then(a.name.cmp(&b.name)));
        styles.dedup_by(|a, b| a.name == b.name);
        progress(&format!("Converting: {} foundation styles", styles.len()));
        out.foundation_styles = styles;
    }

    // Roof patterns: each one's first visual proxy holds its roof material, whose diffuse map
    // is the tiles' texture. The name is a string key after the header (UTF-16BE, 7-bit length).
    progress("Converting: roof patterns…");
    {
        let mut keys: Vec<s3pkg::ResourceKey> = pkgs.keys_of_type(s3formats::catalog::T_ROOF_PATTERN).copied().collect();
        keys.sort();
        keys.dedup_by_key(|k| k.i);
        for k in keys {
            let Some(d) = pkgs.read(&k) else { continue };
            if d.len() < 0x22 {
                continue;
            }
            let n = d[0x20] as usize;
            let key_name: String = if d.len() >= 0x21 + n {
                String::from_utf16_lossy(&d[0x21..0x21 + n].chunks(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect::<Vec<_>>())
            } else {
                String::new()
            };
            let guid = u64::from_le_bytes(d[0x10..0x18].try_into().unwrap());
            let name = strings
                .get(&guid)
                .or_else(|| strings.get(&s3pkg::fnv64(&key_name.to_ascii_lowercase())))
                .cloned()
                .unwrap_or_else(|| key_name.rsplit(':').next().unwrap_or("").trim_start_matches("Roof").trim_start_matches('_').to_string());
            let Ok(tgis) = s3formats::model::tgi_table_at(&d, 4) else { continue };
            let Some(vk) = tgis.iter().find(|t| t.t == s3pkg::types::VPXY) else { continue };
            let Some(vd) = pkgs.read(vk).or_else(|| pkgs.read_ti(vk.t, vk.i)) else { continue };
            let Some(m) = s3formats::model::vpxy_keys(&vd).iter().filter(|t| t.t == 0x01D0E75D).find_map(|mk| s3formats::model::load_matd_resource(pkgs, mk)) else { continue };
            let Some(tex) = m.texture(s3formats::model::P_DIFFUSE_MAP) else { continue };
            let texture: crate::types::Key = (tex.t, tex.g, tex.i);
            let path = root.tex_path(texture);
            if !path.exists() {
                let Some(dds) = crate::bake::bake_texture(pkgs, texture, 512, false) else { continue };
                if std::fs::write(&path, dds).is_err() {
                    continue;
                }
            }
            let tile: crate::types::Key = (crate::types::T_COVER, 6, k.i);
            let tile_path = root.tex_path(tile);
            if !tile_path.exists() {
                let Some(atlas) = std::fs::read(&path).ok().and_then(|d| s3formats::dds::decode(&d, 512)) else { continue };
                let Some(img) = roof_tile(&atlas) else { continue };
                if std::fs::write(&tile_path, crate::ddsw::encode_dds(&img)).is_err() {
                    continue;
                }
            }
            out.roofs.push(RoofPattern { name, texture, tile });
        }
        out.roofs.sort_by(|a, b| a.name.cmp(&b.name));
        out.roofs.dedup_by(|a, b| a.texture == b.texture);
    }

    // Collectibles and the spawners that turn them up. (Base game: rows without a CodeVersion.)
    let base = |f: &HashMap<String, String>| get(f, "CodeVersion").is_empty() && get(f, "RequiredWorld").is_empty();
    let pretty = |key: &str| {
        let mut out = String::new();
        for (i, c) in key.chars().enumerate() {
            if i > 0 && c.is_uppercase() {
                out.push(' ');
            }
            out.push(c);
        }
        out
    };
    let list = |s: &str| -> Vec<String> { s.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect() };
    let weights = |items: &str, probs: &str| -> Vec<(String, f32)> {
        let w: Vec<f32> = list(probs).iter().map(|p| p.parse().unwrap_or(0.0)).collect();
        list(items).into_iter().enumerate().map(|(i, k)| (k, w.get(i).copied().unwrap_or(1.0))).collect()
    };
    let short = |class: &str| class.rsplit('.').next().unwrap_or(class).to_string();
    if let Some(x) = xml("RockGemMetal") {
        for (row, kind, sheet) in [("Gems", CollectKind::Gem, "RockGemMetal/Gems"), ("Metals", CollectKind::Metal, "RockGemMetal/Metals"), ("Rocks", CollectKind::SpaceRock, "RockGemMetal/Rocks")] {
            for f in records(&x, row) {
                let label = get(&f, "Name");
                // (Spawners name rocks by their Hex: "SpaceRockSmall".)
                let key = Some(get(&f, "Hex")).filter(|h| !h.is_empty() && h != "0").unwrap_or_else(|| label.clone());
                if label.is_empty() || !base(&f) {
                    continue;
                }
                let name = text(sheet, &label);
                let model = match kind {
                    CollectKind::Gem => "Gem".to_string(),
                    CollectKind::Metal => "Metal".to_string(),
                    _ => if key.contains("Large") { "MeteorLarge" } else { "MeteorMedium" }.to_string(),
                };
                out.collectibles.push(CollectibleInfo {
                    name: if name.is_empty() { pretty(&key) } else { name },
                    key,
                    kind,
                    min_price: num(&f, "MinPrice") as i32,
                    max_price: num(&f, "MaxPrice") as i32,
                    rarity: get(&f, "Rarity"),
                    level: num(&f, "MinHuntSkillLevel") as u8,
                    model,
                    bait: String::new(),
                    weight: (0.0, 0.0),
                    over_max: false,
                });
            }
        }
        // (What space rocks turn out to be: their names and what they multiply a rock's worth by.)
        for f in records(&x, "RockNames") {
            let key = get(&f, "Name");
            if key.is_empty() {
                continue;
            }
            let name = text("RockGemMetal/RockNames", &key);
            out.rock_names.push(RockName { name: if name.is_empty() { pretty(&key) } else { name }, key, multiplier: f.get("ValueMultiplier").and_then(|v| v.trim().parse().ok()).unwrap_or(1.0) });
        }
        for f in records(&x, "Spawners") {
            let class = short(&get(&f, "SpawnerClassName"));
            if class.is_empty() {
                continue;
            }
            out.spawners.push(SpawnerInfo {
                class,
                items: weights(&get(&f, "Spawns"), &get(&f, "Probability")),
                capacity: num(&f, "MaxSpawnCapacity").max(1.0) as u8,
                hours: (num(&f, "SpawnMinTime"), num(&f, "SpawnMaxTime")),
            });
        }
    }
    // Seed spawners (their classes' tuning): seeds of each rarity by its chances ("seed:Common"),
    // a couple at most out, every four to ten hours seven times in ten.
    for class in [
        "SeedSpawnerCommon1", "SeedSpawnerCommon2", "SeedSpawnerCommon3", "SeedSpawnerCommon4", "SeedSpawnerUncommon1", "SeedSpawnerUncommon2", "SeedSpawnerUncommon3", "SeedSpawnerRare1",
        "SeedSpawnerRare2", "SeedSpawnerRare3", "SeedSpawnerSpecial1", "SeedSpawnerSpecial2", "SeedSpawnerSpecial3",
    ] {
        let Some(x) = xml(class) else { continue };
        let val = |k: &str| -> Vec<f32> {
            x.find(&format!("<{k} value=\""))
                .and_then(|at| x[at + k.len() + 9..].split('"').next())
                .map(|v| v.split(',').filter_map(|n| n.trim().parse().ok()).collect())
                .unwrap_or_default()
        };
        let chances = val("SeedRarityChances");
        let every = val("SpawnFrequency");
        let chance = val("SpawnChance").first().copied().unwrap_or(1.0).max(0.05);
        if chances.len() < 4 || chances.iter().all(|c| *c <= 0.0) {
            continue;
        }
        out.spawners.push(SpawnerInfo {
            class: class.to_string(),
            items: ["Common", "Uncommon", "Rare", "Special"].iter().zip(&chances).filter(|(_, c)| **c > 0.0).map(|(r, c)| (format!("seed:{r}"), *c)).collect(),
            capacity: val("MaxSpawnCapacity").first().copied().unwrap_or(2.0).max(1.0) as u8,
            hours: (every.first().copied().unwrap_or(4.0) / chance, every.get(1).copied().unwrap_or(10.0) / chance),
        });
    }
    if let Some(x) = xml("Insects") {
        for (row, kind, sheet) in [("Butterflies", CollectKind::Butterfly, "Insects/Butterflies"), ("Beetles", CollectKind::Beetle, "Insects/Beetles")] {
            for f in records(&x, row) {
                let key = get(&f, "Type");
                let label = get(&f, "LocalizedName");
                if key.is_empty() || label.is_empty() || !base(&f) {
                    continue;
                }
                let name = text(sheet, &label);
                let noun = if kind == CollectKind::Butterfly { "Butterfly" } else { "Beetle" };
                let name = if name.is_empty() { format!("{} {noun}", pretty(&label)) } else { name };
                let value = num(&f, "Value") as i32;
                out.collectibles.push(CollectibleInfo {
                    key,
                    name,
                    kind,
                    min_price: value,
                    max_price: value,
                    rarity: get(&f, "Rarity"),
                    level: 0,
                    model: get(&f, "ModelMaterial").split(':').next().unwrap_or("").to_string(),
                    bait: String::new(),
                    weight: (0.0, 0.0),
                    over_max: false,
                });
            }
        }
        // (What space rocks turn out to be: their names and what they multiply a rock's worth by.)
        for f in records(&x, "RockNames") {
            let key = get(&f, "Name");
            if key.is_empty() {
                continue;
            }
            let name = text("RockGemMetal/RockNames", &key);
            out.rock_names.push(RockName { name: if name.is_empty() { pretty(&key) } else { name }, key, multiplier: f.get("ValueMultiplier").and_then(|v| v.trim().parse().ok()).unwrap_or(1.0) });
        }
        for f in records(&x, "Spawners") {
            let class = short(&get(&f, "SpawnerClassName"));
            if class.is_empty() {
                continue;
            }
            out.spawners.push(SpawnerInfo {
                class,
                items: weights(&get(&f, "Spawns"), &get(&f, "Probability")),
                capacity: num(&f, "MaxSpawnCapacity").max(1.0) as u8,
                hours: (num(&f, "MinSpawnFrequency"), num(&f, "MaxSpawnFrequency")),
            });
        }
    }
    // Writing: the skill's tuning, and the titles written books get.
    if let Some(x) = xml("Writing") {
        out.writing = tuning_values(&x);
    }
    if let Some(x) = xml("Books") {
        let mut by_genre: Vec<(String, Vec<String>)> = Vec::new();
        for f in records(&x, "WrittenBookTitles") {
            let mut genres: Vec<(&String, &String)> = f.iter().collect();
            genres.sort();
            for (genre, key) in genres {
                let title = text("Books/WrittenBookTitles", key);
                if title.is_empty() {
                    continue;
                }
                match by_genre.iter_mut().find(|(g, _)| g == genre) {
                    Some((_, v)) => v.push(title),
                    None => by_genre.push((genre.clone(), vec![title])),
                }
            }
        }
        out.book_titles = by_genre;
        // (The skill books: the first row is the defaults; those of the base game's worlds.)
        let rows = records(&x, "BookSkill");
        let defaults = rows.first().cloned().unwrap_or_default();
        let field = |f: &HashMap<String, String>, k: &str| f.get(k).filter(|v| !v.trim().is_empty()).or(defaults.get(k)).map(|v| v.trim().to_string()).unwrap_or_default();
        for f in rows.iter().skip(1) {
            let key = get(f, "Title");
            let worlds = field(f, "AllowedWorldTypes");
            let version = field(f, "CodeVersion");
            if key.is_empty() || !version.eq_ignore_ascii_case("Basegame") || !worlds.split(',').any(|w| w.trim() == "Base") {
                continue;
            }
            let n = |k: &str| field(f, k).parse::<f32>().unwrap_or(0.0);
            out.skill_books.push(SkillBookInfo {
                name: text("Books/BookSkill", &key),
                author: text("Books/BookSkill", &get(f, "Author")),
                skill: get(f, "Skill"),
                min: n("MinSkill") as u32,
                max: n("MaxSkill") as u32,
                points_per_page: n("SkillPointsPerPage"),
                pages: n("Length") as u32,
                price: n("Value") as i64,
                pages_per_minute: n("PagesMinNorm").max(0.1),
                bookworm_pages_per_minute: n("PagesMinBW").max(0.1),
                key,
            });
        }
        // (The books read for their own sake, the same way; their id the title's key and the
        // author's together, as the game's.)
        let rows = records(&x, "BookGeneral");
        let defaults = rows.first().cloned().unwrap_or_default();
        let field = |f: &HashMap<String, String>, k: &str| f.get(k).filter(|v| !v.trim().is_empty()).or(defaults.get(k)).map(|v| v.trim().to_string()).unwrap_or_default();
        for f in rows.iter().skip(1) {
            let (title, author) = (get(f, "Title"), get(f, "Author"));
            let worlds = field(f, "AllowedWorldTypes");
            let version = field(f, "CodeVersion");
            if title.is_empty() || !version.eq_ignore_ascii_case("Basegame") || !worlds.split(',').any(|w| w.trim() == "Base") {
                continue;
            }
            let name = text("Books/BookGeneral", &title);
            if name.is_empty() {
                continue;
            }
            let n = |k: &str| field(f, k).parse::<f32>().unwrap_or(0.0);
            // (Its genre's words: the enum's, any case.)
            let genre = match field(f, "Genre").to_ascii_lowercase().as_str() {
                "nonfiction" => "NonFiction".to_string(),
                g => ["Article", "Autobiography", "Biography", "Childrens", "Drama", "Fantasy", "Fiction", "Historical", "Humor", "LifeStory", "Masterpiece", "Mystery", "PoliticalMemoir", "Romance", "Satire", "SciFi", "Trashy", "Vaudeville", "Poetry", "Horror", "Sports"]
                    .into_iter()
                    .find(|x| x.eq_ignore_ascii_case(g))
                    .unwrap_or("None")
                    .to_string(),
            };
            let genre = Some(text("Books/BookGeneral", &genre).trim().to_string()).filter(|g| !g.is_empty()).unwrap_or(genre);
            out.novels.push(NovelInfo {
                key: format!("{title}{author}"),
                name,
                author: text("Books/BookGeneral", &author),
                genre,
                pages: n("Length") as u32,
                price: n("Value") as i64,
                pages_per_minute: n("PagesMinNorm").max(0.1),
                bookworm_pages_per_minute: n("PagesMinBW").max(0.1),
                in_store: !field(f, "NotInBookStore").eq_ignore_ascii_case("true"),
            });
        }
    }
    // Recipes, with the food they make (the dish and a plate of it, full and emptied).
    if let Some(x) = xml("RecipeMasterList") {
        progress("Converting: recipes and food…");
        // Food models by name (the name maps), each drawn in the geometry state a recipe names:
        // `foodServeRatatouille#foodFull:Default` is the `foodFull` state of that model.
        let mut food: HashMap<String, u64> = HashMap::new();
        for k in pkgs.keys_of_type(T_NMAP) {
            if let Some(d) = pkgs.read(k) {
                for (inst, n) in s3formats::audio::parse_name_map(&d) {
                    // (Snacks' own have a part in the name: `foodSnackBreadandJam_slice`.)
                    let lower = n.to_ascii_lowercase();
                    if n.starts_with("food") && (!n.contains('_') || lower.starts_with("foodsnack")) && pkgs.find_ti(s3pkg::types::MODL, inst).is_some() {
                        food.insert(n.to_ascii_lowercase(), inst);
                    }
                }
            }
        }
        // (Some are hidden catalogue objects instead: `FoodEatHamburger`.)
        let catalog: Vec<crate::types::CatalogEntry> = read_value(&root.global_dir().join("catalog.bin")).unwrap_or_default();
        let mut models: Vec<(crate::types::Key, s3pkg::ResourceKey, u32)> = Vec::new();
        // (Others are named only by their rig and footprint (`foodServeBelgianWaffles`), which
        // the model's VPXY lists beside it: the models by those names' hashes.)
        let mut by_rig: Option<HashMap<u64, s3pkg::ResourceKey>> = None;
        let mut model_of = |spec: &str| -> Option<crate::types::Key> {
            let (name, rest) = spec.split_once('#').unwrap_or((spec, ""));
            let state = rest.split(':').next().filter(|s| !s.is_empty());
            let modl = match food.get(&name.to_ascii_lowercase()) {
                Some(&inst) => pkgs.find_ti(s3pkg::types::MODL, inst)?,
                None => match catalog.iter().find(|c| c.instance_name.eq_ignore_ascii_case(name)) {
                    Some(c) => crate::types::rkey(*c.models.first()?),
                    None => *by_rig
                        .get_or_insert_with(|| {
                            let mut m = HashMap::new();
                            for k in pkgs.keys_of_type(s3pkg::types::VPXY).filter(|k| k.g == 1) {
                                let keys = pkgs.read(k).map(|d| s3formats::model::vpxy_keys(&d)).unwrap_or_default();
                                if let Some(modl) = keys.iter().find(|x| x.t == s3pkg::types::MODL) {
                                    for x in keys.iter().filter(|x| x.t == 0x8EAF13DE || x.t == 0xD382BF57) {
                                        m.entry(x.i).or_insert(*modl);
                                    }
                                }
                            }
                            m
                        })
                        .get(&s3pkg::fnv64(name))?,
                },
            };
            let inst = modl.i;
            let hash = state.map_or(0, s3pkg::fnv32);
            let key = (s3pkg::types::MODL, hash, inst);
            if !models.iter().any(|(k, ..)| *k == key) {
                models.push((key, modl, hash));
            }
            Some(key)
        };
        let mut snacks = Vec::new();
        for f in records(&x, "Data") {
            let code = get(&f, "CodeVersion");
            let key = get(&f, "Recipe_Key");
            let meals = [("Breakfast", MEAL_BREAKFAST), ("Brunch", MEAL_BRUNCH), ("Lunch", MEAL_LUNCH), ("Dinner", MEAL_DINNER), ("Dessert", MEAL_DESSERT)]
                .iter()
                .filter(|(m, _)| !get(&f, m).is_empty())
                .fold(0, |a, (_, b)| a | b);
            let snack = !get(&f, "Snack").is_empty();
            if key.is_empty() || !(code.is_empty() || code == "BaseGame") || (!snack && (meals == 0 || get(&f, "Learnable") == "False")) {
                continue;
            }
            let name = text("RecipeMasterList/Data", &key);
            (if snack { &mut snacks } else { &mut out.recipes }).push(RecipeInfo {
                name: if name.is_empty() { pretty(&key) } else { name },
                level: num(&f, "Level") as u8,
                auto: !get(&f, "Auto_Learn").is_empty(),
                meals,
                vegetarian: !get(&f, "Is_Vegetarian").is_empty(),
                cost: num(&f, "RegisterCost") as i32,
                ingredients: ["Ingredient_1", "Ingredient_2", "Ingredient_3"].iter().map(|i| get(&f, i)).filter(|i| !i.is_empty()).collect(),
                group: model_of(&get(&f, "Group_Full")),
                group_half: model_of(&get(&f, "Group_Half")),
                group_empty: model_of(&get(&f, "Group_Empty")),
                single: model_of(&get(&f, "Single_Full")),
                single_half: model_of(&get(&f, "Single_Half")),
                single_empty: model_of(&get(&f, "Single_Empty")),
                book_price: 0,
                snack,
                microwave: get(&f, "Recipe_Class") == "MicrowaveMeal",
                food_processor: !get(&f, "Allows_Food_Processor").is_empty(),
                for_one: !get(&f, "Can_Make_Single").is_empty(),
                for_group: !get(&f, "Can_Make_Group").is_empty(),
                key,
            });
        }
        out.recipes.append(&mut snacks);
        // Recipe books (`Books`' `BookRecipe` rows) and their prices.
        if let Some(b) = xml("Books") {
            for f in records(&b, "BookRecipe") {
                let key = get(&f, "Recipe");
                if let Some(r) = out.recipes.iter_mut().find(|r| r.key == key) {
                    r.book_price = num(&f, "Value") as i32;
                }
            }
        }
        // The food models, and their textures.
        let g = root.global_dir();
        std::fs::create_dir_all(&g).map_err(|e| e.to_string())?;
        let mut fpack = PackWriter::create(&g.join("food.pack")).map_err(|e| e.to_string())?;
        let mut tex = BTreeSet::new();
        for (key, modl, state) in &models {
            let m = crate::bake::bake_model_state(pkgs, modl, (*state != 0).then_some(*state));
            tex.extend(m.parts.iter().filter_map(|p| p.texture));
            fpack.add(*key, &m).map_err(|e| e.to_string())?;
        }
        fpack.finish().map_err(|e| e.to_string())?;
        std::fs::create_dir_all(root.textures_dir()).ok();
        for t in tex {
            if !root.tex_path(t).exists()
                && let Some(dds) = crate::bake::bake_texture(pkgs, t, crate::bake::OBJECT_TEX_MAX, false)
            {
                let _ = std::fs::write(root.tex_path(t), dds);
            }
        }
    }
    progress("Converting: career outfits…");
    bake_outfits(root, pkgs, &out.careers)?;
    progress("Converting: clothes' colourways…");
    let ways = bake_cas_colourways(root, pkgs)?;
    progress(&format!("Converting: colourways for {ways} clothes…"));
    let faces = bake_face_bones(root, pkgs)?;
    progress(&format!("Converting: face shapes ({faces} slider bones)…"));
    let eyes = bake_eye_colors(root, pkgs)?;
    progress(&format!("Converting: eye colours ({eyes} presets)…"));
    progress("Converting: object designs…");
    let designs = bake_object_designs(root, pkgs)?;
    progress(&format!("Converting: designs for {designs} objects…"));
    let fireplaces = bake_build_prices(root, pkgs)?;
    progress(&format!("Converting: Build mode prices for {fireplaces} fireplaces…"));
    let paintings = bake_paintings(root, pkgs, xml("PaintingSkillDB"))?;
    progress(&format!("Converting: {paintings} paintings…"));
    let skins = bake_object_skins(root, pkgs)?;
    progress(&format!("Converting: {skins} objects with moving parts…"));
    progress("Converting: fences…");
    (out.fences, out.stair_styles, out.rail_styles) = bake_fence_styles(root, pkgs, &strings)?;
    progress("Converting: garden trees and flowers…");
    out.garden = bake_garden(root, pkgs);
    // Catalogue models with alternative geometry states, drawn in their fullest (the objects'
    // models pack has every state at once: a chess table's every game piled on its board).
    progress("Converting: object states…");
    {
        let catalog: Vec<crate::types::CatalogEntry> = read_value(&root.global_dir().join("catalog.bin")).unwrap_or_default();
        let mut keys: Vec<crate::types::Key> = catalog.iter().flat_map(|c| c.models.iter().copied()).collect();
        keys.sort();
        keys.dedup();
        let baked = crate::bake::par_map(&keys, |k| {
            let rk = crate::types::rkey(*k);
            let meshes = s3formats::model::load_model(pkgs, &rk)?;
            let state = crate::bake::default_state(&meshes)?;
            Some((*k, crate::bake::bake_model_state(pkgs, &rk, Some(state))))
        });
        let g = root.global_dir();
        std::fs::create_dir_all(&g).map_err(|e| e.to_string())?;
        let mut spack = PackWriter::create(&g.join("states.pack")).map_err(|e| e.to_string())?;
        for (k, m) in baked.into_iter().flatten() {
            spack.add(k, &m).map_err(|e| e.to_string())?;
        }
        spack.finish().map_err(|e| e.to_string())?;
        // (And the states the game switches them to (a smashed dollhouse), each under its own
        // key: the model's, with the state's hash for its group, `alt_state_key`.)
        let alts: Vec<u32> = ALT_STATES.iter().map(|s| s3pkg::fnv32(s)).collect();
        let alt = crate::bake::par_map(&keys, |k| {
            let rk = crate::types::rkey(*k);
            let meshes = s3formats::model::load_model(pkgs, &rk)?;
            let found: Vec<(crate::types::Key, crate::types::BakedModel)> = alts
                .iter()
                // (A state that hides a mesh counts: a nectar maker's bin with no fruit.)
                .filter(|h| meshes.iter().any(|m| m.states.iter().any(|(s, _)| s == *h)))
                .map(|h| (alt_state_key(*k, *h), crate::bake::bake_model_state(pkgs, &rk, Some(*h))))
                .collect();
            Some(found)
        });
        let mut apack = PackWriter::create(&g.join("alt_states.pack")).map_err(|e| e.to_string())?;
        for (k, m) in alt.into_iter().flatten().flatten() {
            apack.add(k, &m).map_err(|e| e.to_string())?;
        }
        apack.finish().map_err(|e| e.to_string())?;
    }
    // Lifetime wishes: the base game's lifetime dreams, with their instances' scores.
    if let (Some(nodes), Some(inst)) = (xml("DreamsAndPromisesNodes"), xml("DreamNodeInstanceDefaults")) {
        let mut scores: HashMap<String, u32> = HashMap::new();
        for f in records(&inst, "DreamNodeInstance") {
            if let Some(s) = f.get("FulfillmentScore").and_then(|s| s.parse().ok()) {
                scores.entry(get(&f, "PrototypeId")).or_insert(s);
            }
        }
        for f in records(&nodes, "Primitives") {
            if get(&f, "LifeEventIsLifetimeDream") != "True" || get(&f, "RequiredProductVersions") != "BaseGame" {
                continue;
            }
            let id = get(&f, "Id");
            out.lifetime_wishes.push(LifetimeWishInfo {
                id: id.parse().unwrap_or(0),
                check: get(&f, "CheckFunction"),
                number: num(&f, "LifeEventInputNumber"),
                icon: get(&f, "PrimaryIcon"),
                score: scores.get(&id).copied().unwrap_or(0),
            });
        }
    }
    if let Some(x) = xml("Fishing") {
        for f in records(&x, "Fish") {
            let key = get(&f, "Name");
            if key.is_empty() || !base(&f) {
                continue;
            }
            let name = text("Fishing/Fish", &key);
            out.collectibles.push(CollectibleInfo {
                name: if name.is_empty() { pretty(&key) } else { name },
                min_price: num(&f, "MinPrice") as i32,
                max_price: num(&f, "MaxPrice") as i32,
                rarity: get(&f, "Rarity"),
                level: num(&f, "Level") as u8,
                model: get(&f, "Model_Name"),
                kind: CollectKind::Fish,
                bait: get(&f, "Bait"),
                // (As the game reads them: a tenth of a pound to ten by default.)
                weight: (
                    get(&f, "MinWeight").parse().unwrap_or(0.1),
                    get(&f, "MaxWeight").parse().unwrap_or(10.0),
                ),
                over_max: get(&f, "OverMax").eq_ignore_ascii_case("true"),
                key,
            });
        }
        for f in records(&x, "Spawner") {
            let class = short(&get(&f, "SpawnerClassName"));
            if class.is_empty() {
                continue;
            }
            out.spawners.push(SpawnerInfo {
                class,
                items: weights(&get(&f, "ActiveFish"), &get(&f, "ActiveProbability")),
                capacity: num(&f, "ActiveMaxFish").max(1.0) as u8,
                hours: (0.25, 1.0),
            });
        }
    }

    // Garden plants (the base game's everyday ones) and their produce.
    if let (Some(p), Some(ing)) = (xml("plants"), xml("ingredients")) {
        let heights: HashMap<String, String> = records(&p, "MedatorInstanceList").into_iter().map(|f| (get(&f, "MedatorName"), get(&f, "PlantHeight"))).collect();
        let produce: HashMap<String, (String, i64, String)> = records(&ing, "Data")
            .into_iter()
            .filter(|f| f.get("CodeVersion").is_none_or(|v| v == "BaseGame"))
            .filter_map(|f| Some((f.get("Plant_Name").filter(|s| !s.is_empty())?.clone(), (get(&f, "Ingredient_Key"), num(&f, "Price") as i64, get(&f, "Model_Name")))))
            .collect();
        // The produce's models by name (`tomatoesWhole#tomatoWhole`: that model in that state).
        // (A name is shared by a model's rig and footprint: only the model's instance counts.)
        let mut names: HashMap<String, u64> = HashMap::new();
        for k in pkgs.keys_of_type(T_NMAP) {
            if let Some(d) = pkgs.read(k) {
                for (i, n) in s3formats::audio::parse_name_map(&d) {
                    if pkgs.find_ti(s3pkg::types::MODL, i).is_some() {
                        names.insert(n.to_ascii_lowercase(), i);
                    }
                }
            }
        }
        // (Or a catalogue object of that name: `apple`.)
        let catalog: Vec<crate::types::CatalogEntry> = read_value(&root.global_dir().join("catalog.bin")).unwrap_or_default();
        let g = root.global_dir();
        std::fs::create_dir_all(&g).map_err(|e| e.to_string())?;
        let mut ppack = PackWriter::create(&g.join("produce.pack")).map_err(|e| e.to_string())?;
        let mut baked_models: BTreeSet<crate::types::Key> = BTreeSet::new();
        let mut produce_model = |spec: &str| -> Option<crate::types::Key> {
            let (name, state) = spec.split_once('#').map_or((spec, None), |(n, s)| (n, Some(s)));
            let modl = match names.get(&name.to_ascii_lowercase()) {
                Some(&i) => pkgs.find_ti(s3pkg::types::MODL, i)?,
                None => crate::types::rkey(*catalog.iter().find(|c| c.instance_name.eq_ignore_ascii_case(name))?.models.first()?),
            };
            let hash = state.map_or(0, s3pkg::fnv32);
            let key = (s3pkg::types::MODL, hash, modl.i);
            if baked_models.insert(key) {
                let m = crate::bake::bake_model_state(pkgs, &modl, state.map(s3pkg::fnv32));
                for t in m.parts.iter().filter_map(|p| p.texture) {
                    if !root.tex_path(t).exists()
                        && let Some(dds) = crate::bake::bake_texture(pkgs, t, crate::bake::OBJECT_TEX_MAX, false)
                    {
                        let _ = std::fs::write(root.tex_path(t), dds);
                    }
                }
                ppack.add(key, &m).ok()?;
            }
            Some(key)
        };
        // (What the special plants bear that isn't food: a Death Flower, a money bag.)
        let not_food: HashMap<String, (String, i64, String)> = HashMap::from([
            ("Death Flower Bush".to_string(), ("Death Flower".to_string(), 25, "DeathFlower".to_string())),
            ("Money Tree".to_string(), ("Money Bag".to_string(), 0, "HarvestMoneyBag".to_string())),
        ]);
        for f in records(&p, "PlantList") {
            let name = get(&f, "PlantName");
            let rarity = get(&f, "Rarity");
            // (The special ones found about town; not those only from the store.)
            if name.is_empty()
                || f.get("CodeVersion").is_some_and(|v| v != "BaseGame")
                || !matches!(rarity.as_str(), "Common" | "Uncommon" | "Rare" | "Special")
                || get(&f, "LimitedAvailability").eq_ignore_ascii_case("true")
            {
                continue;
            }
            let Some((produce, price, spec)) = produce.get(&name).or_else(|| not_food.get(&name)).cloned() else { continue };
            let seed = text("Plants/PlantList", &get(&f, "LocalizationKeySeedName"));
            let seed = if seed.is_empty() { format!("{} Seed", if rarity == "Special" { name.trim_end_matches(" Bush") } else { produce.as_str() }) } else { seed };
            let model = get(&f, "MedatorName");
            let produce_model = produce_model(&spec);
            out.plants.push(PlantInfo {
                height: heights.get(&model).cloned().unwrap_or_else(|| "Medium".into()),
                name,
                rarity,
                seed,
                model,
                produce,
                price,
                harvest_min: num(&f, "NumHarvestablesMin") as u32,
                harvest_max: num(&f, "NumHarvestablesMax") as u32,
                lifetime: num(&f, "NumLifetimeHarvestables") as u32,
                water_decay: num(&f, "WaterDecay"),
                weeds: num(&f, "WeedProblem"),
                skill_plant: num(&f, "SkillPointsPlant"),
                skill_harvest: num(&f, "SkillPointsHarvest"),
                produce_model,
                soil_bonus: [num(&f, "PerfBonusDrySoil"), num(&f, "PerfBonusNeutralSoil"), num(&f, "PerfBonusWetSoil")],
            });
        }
        ppack.finish().map_err(|e| e.to_string())?;
    }
    // The ingredients, and the fish (as ingredients: a kind of Fish).
    let fertilizer = |f: &HashMap<String, String>| -> Option<(f32, u32)> {
        let value = f.get("Fertilizer_Value")?.trim().parse::<f32>().ok()?;
        let days = f.get("Fertilizer_Days")?.trim().parse::<f32>().ok()? as u32;
        (days > 0).then_some((value, days))
    };
    let species_list = |f: &HashMap<String, String>, k: &str| -> Vec<String> { get(f, k).split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect() };
    if let Some(ing) = xml("ingredients") {
        for f in records(&ing, "Data") {
            let key = get(&f, "Ingredient_Key");
            if key.is_empty() || !f.get("CodeVersion").is_none_or(|v| v.is_empty() || v == "BaseGame") {
                continue;
            }
            let name = text("Ingredients/Data", &get(&f, "Ingredient_Name"));
            out.ingredients.push(IngredientInfo {
                name: if name.is_empty() { key.clone() } else { name },
                parent: get(&f, "Parent"),
                kind: !get(&f, "Abstract").is_empty(),
                price: num(&f, "Price") as i32,
                can_buy: get(&f, "CanBuyFromStore").eq_ignore_ascii_case("true"),
                grown: !get(&f, "Plant_Name").is_empty(),
                tab: get(&f, "UiTab"),
                fertilizer: fertilizer(&f),
                pets_eat: species_list(&f, "PetSpeciesThatCanEatOffGround"),
                pets_graze: species_list(&f, "PetSpeciesThatCanEatOffPlant"),
                nectar: num(&f, "Nectar_Value") as i32,
                key,
            });
        }
    }
    if let Some(x) = xml("Fishing") {
        for f in records(&x, "Fish") {
            let key = get(&f, "Name");
            if key.is_empty() || !f.get("CodeVersion").is_none_or(|v| v.is_empty() || v == "BaseGame") || out.ingredients.iter().any(|i| i.key == key) {
                continue;
            }
            let can_buy = get(&f, "CanBuyFromStore").eq_ignore_ascii_case("true");
            let name = out.collectibles.iter().find(|c| c.key == key).map_or(key.clone(), |c| c.name.clone());
            out.ingredients.push(IngredientInfo {
                name,
                parent: "Fish".into(),
                kind: false,
                // (Sold at its least, if at all.)
                price: if can_buy { num(&f, "MinPrice") as i32 } else { 0 },
                can_buy,
                grown: false,
                tab: "Fish".into(),
                fertilizer: fertilizer(&f),
                pets_eat: species_list(&f, "PetSpeciesThatCanEatOffGround"),
                pets_graze: species_list(&f, "PetSpeciesThatCanEatOffPlant"),
                nectar: 0,
                key,
            });
        }
    }

    // Opportunities (the base game's), the ones done at a rabbit hole.
    if let Some(x) = xml("Opportunities_BaseGame") {
        let by_guid = |sheet: &str| -> HashMap<String, HashMap<String, String>> {
            records(&x, sheet).into_iter().filter_map(|f| Some((f.get("GUID").filter(|g| !g.is_empty())?.clone(), f))).collect()
        };
        let (setup, reqs, done, names) = (by_guid("OpportunitiesSetup"), by_guid("OpportunitiesRequirements"), by_guid("OpportunitiesCompletion"), by_guid("Names"));
        // The text keys' workbook isn't the XML's name: try the likely ones.
        let opp_text = |key: &str| -> String {
            if key.is_empty() {
                return String::new();
            }
            ["Opportunities_BaseGame/Names", "Opportunities/Names", "Opportunities_BaseGame/OpportunitiesSetup", "Opportunities/OpportunitiesSetup"]
                .iter()
                .find_map(|t| strings.get(&s3pkg::fnv64(&format!("Gameplay/Excel/{t}:{key}").to_ascii_lowercase())).cloned())
                .unwrap_or_default()
        };
        let hour = |t: &str| -> f32 {
            let t = t.trim().to_ascii_uppercase();
            let pm = t.ends_with("PM");
            let core = t.trim_end_matches("AM").trim_end_matches("PM");
            let (h, m) = core.split_once(':').unwrap_or((core, "0"));
            let h: f32 = h.parse().unwrap_or(0.0);
            let m: f32 = m.parse().unwrap_or(0.0);
            (h % 12.0) + if pm { 12.0 } else { 0.0 } + m / 60.0
        };
        let careers = [
            ("BusinessCareer", "Business"),
            ("CriminalCareer", "Criminal"),
            ("CulinaryCareer", "Culinary"),
            ("PoliticalCareer", "Political"),
            ("AthleticCareer", "ProfessionalSports"),
            ("ScienceCareer", "Science"),
            ("JournalismCareer", "Journalism"),
            ("LawEnforcement", "LawEnforcement"),
            ("MilitaryCareer", "Military"),
            ("MusicCareer", "Music"),
            ("MedicalCareer", "Medical"),
        ];
        let mut guids: Vec<&String> = setup.keys().collect();
        guids.sort();
        for g in guids {
            let s = &setup[g];
            // (Only the ones that are done by going there: some also need a feat first, which
            // the game listens for with its event listeners.)
            // (Nor ones that need things brought along: paintings, fish, produce.)
            // (Or a book from the boss, read and reported on at work.)
            let book = get(s, "Object") == "BookGeneral" && get(s, "EventListenerInfo1") == "kReadBook" && get(s, "CompletionEvent") == "kWentToWork";
            // (Or a venue's task, then a report on it at work.)
            // (The science lab's ghost restoring, offered and done by its own code: `urns`.)
            if g == "Special_RestoreGhost" {
                let nm = names.get(g);
                let key = |k: &str| nm.map(|f| get(f, k)).unwrap_or_default();
                out.opportunities.push(OpportunityInfo {
                    guid: g.clone(),
                    name: opp_text(&key("OpportunityName")),
                    desc: opp_text(&key("OpportunityDescription")),
                    completion: opp_text("Special_RestoreGhostCompletion"),
                    icon: get(s, "Icon"),
                    rabbit_hole: get(s, "TargetData"),
                    interaction: opp_text(&key("ProgressText")),
                    minutes: 60.0,
                    close: 24.0,
                    special: "RestoreGhost".into(),
                    ..Default::default()
                });
                continue;
            }
            let then_work = get(s, "Target") == "RabbitHole"
                && get(s, "EventListenerInfo1").starts_with("kVisitedRabbitHole")
                && get(s, "EventListenerInfo2").is_empty()
                && get(s, "CompletionEvent") == "kWentToWork"
                && get(s, "Object").is_empty()
                && get(s, "TargetInteractionItemRequired").is_empty();
            // (Or done with a Sim: becoming their friend (or enemy), or delivering to them.)
            let with = (get(s, "Target") == "Sim").then(|| get(s, "TargetData")).filter(|w| WITH_SIMS.contains(&w.split(',').next().unwrap_or("")));
            let listener = get(s, "EventListenerInfo1");
            let becomes = listener.strip_prefix("kRelationshipLTRChanged").map(|r| r.trim_start_matches(',').trim().to_string()).filter(|b| ["Friend", "Best Friend", "Enemy"].contains(&b.as_str()));
            let deliver = get(s, "CompletionEvent") == "kDeliveredToSim" && listener.is_empty() && get(s, "Object").is_empty();
            let wanted = get(s, "TargetInteractionItemRequired");
            let deliver_items = (!wanted.is_empty()).then(|| bring_items(&wanted, &get(s, "TargetInteractionNumberItemsRequired")));
            let with_sim = with.is_some()
                && get(s, "EventListenerInfo2").is_empty()
                && ((becomes.is_some() && wanted.is_empty() && ["", "kWentToWork"].contains(&get(s, "CompletionEvent").as_str()))
                    || (deliver && deliver_items.as_ref().is_none_or(|i| i.is_some())));
            // (Or things taken in to work, out of the inventory.)
            let bring = (get(s, "Target").is_empty() && get(s, "EventListenerInfo1").is_empty() && get(s, "CompletionEvent") == "kWentToWork")
                .then(|| bring_items(&get(s, "TargetInteractionItemRequired"), &get(s, "TargetInteractionNumberItemsRequired")))
                .flatten();
            if !book
                && !then_work
                && bring.is_none()
                && !with_sim
                && (get(s, "CompletionEvent") != "kVisitedRabbitHole"
                    || get(s, "Target") != "RabbitHole"
                    || !get(s, "Object").is_empty()
                    || !get(s, "EventListenerInfo1").is_empty()
                    || !get(s, "TargetInteractionItemRequired").is_empty()
                    || !get(s, "TargetInteractionNumberItemsRequired").is_empty())
            {
                continue;
            }
            let mut o = OpportunityInfo { guid: g.clone(), ..Default::default() };
            if book {
                o.book = get(s, "ObjectData");
            } else if with_sim {
                o.with = with.unwrap_or_default();
                o.becomes = becomes.unwrap_or_default();
                o.deliver = deliver;
                o.bring = deliver_items.flatten();
                o.then_work = get(s, "CompletionEvent") == "kWentToWork";
            } else if bring.is_some() {
                o.bring = bring;
            } else {
                o.rabbit_hole = get(s, "TargetData");
                o.then_work = then_work;
                o.on_days = get(s, "TargetInteractionDays");
            }
            o.icon = get(s, "Icon");
            o.minutes = num(s, "TargetInteractionLength").max(15.0);
            o.open = s.get("TargetInteractionStartTime").map_or(0.0, |t| hour(t));
            o.close = s.get("TargetInteractionEndTime").map_or(24.0, |t| hour(t));
            if o.close <= o.open {
                o.close = 24.0;
            }
            o.days = if get(s, "Timeout") == "SimDays" { num(s, "TimeoutData") } else { 0.0 };
            o.repeat = get(s, "RepeatLevel") == "Always";
            let prefix = g.split('_').next().unwrap_or("");
            if get(s, "OpportunityType") == "Skill" {
                // (The skill comes from the requirements.)
            } else if let Some((_, c)) = careers.iter().find(|(p, _)| *p == prefix) {
                o.career = c.to_string();
            } else {
                continue;
            }
            // Requirements: only the ones this game can tell.
            let mut ok = true;
            for (k, v) in reqs.get(g).into_iter().flatten() {
                if !k.starts_with("Requirement") || v.is_empty() {
                    continue;
                }
                let p: Vec<&str> = v.split(',').map(|x| x.trim()).collect();
                match p[0] {
                    "Skill" if p.len() >= 4 => {
                        o.skill = p[1].to_string();
                        o.skill_min = p[2].parse().unwrap_or(0);
                        o.skill_max = p[3].parse().unwrap_or(10);
                    }
                    "WorldHasRabbitHoleType" => {}
                    // (Someone to do it with: found as it's offered.)
                    "HasAcquaintanceOrHigher" | "HasStrangers" | "HasNonFriendCoworker" | "WorldHasSimInCareer" | "HasNonHouseholdAdultSims" | "HasYAAcquaintanceOrHigher" | "HasChildOrTeenAcquaintanceOrHigher"
                        if !o.with.is_empty() => {}
                    _ => ok = false,
                }
            }
            if !ok || (o.career.is_empty() && o.skill.is_empty()) {
                continue;
            }
            for (k, v) in done.get(g).into_iter().flatten() {
                if !k.starts_with("CompletionWinReward") && !k.starts_with("CompletionModifier") {
                    continue;
                }
                let p: Vec<&str> = v.split(',').map(|x| x.trim()).collect();
                let n = |i: usize| p.get(i).and_then(|x| x.parse::<f32>().ok()).unwrap_or(0.0);
                match p[0] {
                    "Money" => o.money += n(1) as i64,
                    "CareerPerformance" => o.performance += n(1),
                    "CareerRaise" => o.raise += n(1),
                    "SkillPercentage" => o.skill_reward += n(2).max(n(1)),
                    "Skill" => o.skill_reward += n(2),
                    "RelationshipWithBoss" => o.boss_liking += n(1),
                    _ => {}
                }
            }
            let nm = names.get(g);
            let key = |k: &str| nm.map(|f| get(f, k)).unwrap_or_default();
            o.name = opp_text(&key("OpportunityName"));
            o.desc = opp_text(&key("OpportunityDescription"));
            o.completion = opp_text(&key("CompletionText"));
            o.failure = opp_text(&key("FailureText"));
            o.interaction = opp_text(&get(s, "TargetInteractionName"));
            if o.name.is_empty() {
                continue;
            }
            out.opportunities.push(o);
        }
    }

    // Balloons: each table's rows in order; a row without a key continues the list above it.
    if let Some(b) = xml("Balloons") {
        for (row, key_tag, table) in [
            ("Idle", "IdleKey", &mut out.balloons.idle),
            ("Social", "ActionKey", &mut out.balloons.social),
            ("Topic", "Key", &mut out.balloons.topic),
            ("Random", "Key", &mut out.balloons.random),
        ] {
            let mut current = String::new();
            for f in records(&b, row) {
                let key = get(&f, key_tag);
                if !key.is_empty() {
                    current = key;
                }
                let (icon, refkey) = (get(&f, "BalloonName"), get(&f, "ReferencedKey"));
                if current.is_empty() || (icon.is_empty() && refkey.is_empty()) {
                    continue;
                }
                let axis = match f.get("BalloonAxis").map(String::as_str) {
                    Some("kLike") => 1,
                    Some("kDislike") => 2,
                    _ => 0,
                };
                let weight = f.get("Weight").and_then(|w| w.parse().ok()).unwrap_or(1.0);
                table.entry(current.clone()).or_default().push(BalloonEntry { icon, refkey, axis, weight });
            }
        }
    }

    // Seasons: the weather's tuning table (its first row of each kind holds the defaults).
    if let Some(x) = xml("Seasons") {
        let n = |f: &HashMap<String, String>, k: &str, d: f32| f.get(k).and_then(|v| v.trim().parse::<f32>().ok()).unwrap_or(d);
        for f in records(&x, "Temperature").into_iter().filter(|f| f.get("Season").is_some_and(|s| !s.is_empty())) {
            let pair = |p: &str| [n(&f, &format!("{p}Min"), 0.0), n(&f, &format!("{p}Max"), 0.0)];
            out.seasons.temperature.push((get(&f, "Season"), [pair("Morning"), pair("Noon"), pair("Evening"), pair("Night")]));
        }
        // (Its rows hold a field of the row's own name: read as pairs.)
        // (Each field's text and where it ends; the first row's are empty.)
        let field = |s: &str, tag: &str| -> Option<(Option<f32>, usize)> {
            let a = s.find(&format!("<{tag}>"))? + tag.len() + 2;
            let b = a + s[a..].find('<')?;
            Some((s[a..b].trim().parse().ok(), b))
        };
        let mut rest = x.split_once("<FreezeMeltRate>").map_or("", |(_, r)| r);
        while let Some((t, at)) = field(rest, "Temperature") {
            rest = &rest[at..];
            let Some((r, at)) = field(rest, "FreezeMeltRate") else { break };
            rest = &rest[at..];
            if let (Some(t), Some(r)) = (t, r) {
                out.seasons.freeze_melt.push([t, r]);
            }
        }
        for kind in ["Sunny", "Rain", "Snow", "Fog", "Hail"] {
            let rows = records(&x, &format!("{kind}Tuning"));
            let Some(def) = rows.iter().find(|f| f.get("Season").is_none_or(|s| s.is_empty())).cloned() else { continue };
            let v = |f: &HashMap<String, String>, k: &str| f.get(k).filter(|s| !s.trim().is_empty()).or(def.get(k)).and_then(|s| s.trim().parse::<f32>().ok()).unwrap_or(0.0);
            for f in rows.iter().filter(|f| f.get("Season").is_some_and(|s| !s.is_empty())) {
                out.seasons.weather.push(WeatherProfile {
                    kind: kind.to_string(),
                    season: get(f, "Season"),
                    weight: v(f, "Weight"),
                    min_length: v(f, "MinLength"),
                    max_length: v(f, "MaxLength"),
                    min_temp: if f.contains_key("MinTemp") || def.contains_key("MinTemp") { v(f, "MinTemp") } else { -1000.0 },
                    max_temp: if f.contains_key("MaxTemp") || def.contains_key("MaxTemp") { v(f, "MaxTemp") } else { 1000.0 },
                    intensity: [v(f, "LightWeight"), v(f, "ModerateWeight"), v(f, "HeavyWeight")],
                });
            }
        }
    }
    if let Some(x) = xml("SeasonsManager+TerrainCoverManager") {
        // (`<kRainDryTime value="4">`.)
        let mut rest = x.as_str();
        while let Some(a) = rest.find("<k") {
            let tag = &rest[a + 1..];
            let Some(sp) = tag.find(' ') else { break };
            let name = &tag[..sp];
            if let Some(v) = tag[sp..].strip_prefix(" value=\"").and_then(|r| r.split('"').next()) {
                let vals: Vec<f32> = v.split(',').filter_map(|s| s.trim().parse().ok()).collect();
                if !vals.is_empty() {
                    out.seasons.cover.insert(name.to_string(), vals);
                }
            }
            rest = &tag[sp..];
        }
    }

    // Photography's subjects and their collections (World Adventures' `Photography` table: each
    // row's empty fields as its first row has them), in the game's words.
    let photography = pkg
        .of_type(T_XML)
        .find(|e| names.get(&e.key.i).is_some_and(|n| n == "Photography"))
        .and_then(|e| pkg.read(e).ok())
        .or_else(|| pkgs.read_ti(T_XML, s3pkg::fnv64("Photography")))
        .map(|d| String::from_utf8_lossy(&d).into_owned());
    if let Some(x) = photography {
        let text = |sheet: &str, k: &str| if k.is_empty() { String::new() } else { strings.get(&s3pkg::fnv64(&format!("Gameplay/Excel/Photography/{sheet}:{k}").to_ascii_lowercase())).cloned().unwrap_or_default() };
        let rows = records(&x, "Subjects");
        let defaults = rows.first().cloned().unwrap_or_default();
        let field = |f: &HashMap<String, String>, k: &str| f.get(k).filter(|v| !v.is_empty()).or_else(|| defaults.get(k)).cloned().unwrap_or_default();
        for f in rows.iter().skip(1) {
            let key = field(f, "Key");
            if key.is_empty() {
                continue;
            }
            let args: Vec<String> = (0..4).map(|i| field(f, &format!("Arg{i}"))).map(|a| if a.trim() == ")" { String::new() } else { a }).collect();
            out.photo_subjects.push(PhotoSubject {
                key,
                collection: field(f, "Collection"),
                hidden: field(f, "MinLevel").parse::<i32>().is_ok_and(|l| l < 0),
                skill_points: field(f, "SkillPoints").parse().unwrap_or(0),
                value: field(f, "Value").parse().unwrap_or(0),
                scale: field(f, "Scale").parse().unwrap_or(1.0),
                name: text("Subjects", &field(f, "NameKey")),
                title: text("Subjects", &field(f, "TitleKey")),
                method: field(f, "Method"),
                args,
                sku: field(f, "SKU"),
            });
        }
        let rows = records(&x, "Collections");
        let defaults = rows.first().cloned().unwrap_or_default();
        let field = |f: &HashMap<String, String>, k: &str| f.get(k).filter(|v| !v.is_empty()).or_else(|| defaults.get(k)).cloned().unwrap_or_default();
        for f in rows.iter().skip(1) {
            let key = field(f, "Key");
            if key.is_empty() {
                continue;
            }
            out.photo_collections.push(PhotoCollection {
                name: text("Collections", &field(f, "NameKey")),
                min_level: field(f, "MinLevel").parse().unwrap_or(0),
                hide_in_ui: field(f, "HideInCaptureUI").eq_ignore_ascii_case("true"),
                score: field(f, "Score").parse().unwrap_or(1.0),
                value: field(f, "ValueMultiplier").parse().unwrap_or(1.0),
                value_complete: field(f, "ValueMultiplierWhenComplete").parse().unwrap_or(1.25),
                sku: field(f, "SKU"),
                key,
            });
        }
    }

    // The Lessons: each row with a key begins one, and every row adds a page; the base game's
    // (no pack named).
    if let Some(x) = xml("Tutorial") {
        let text = |k: &str| strings.get(&s3pkg::fnv64(&format!("Gameplay/Excel/Tutorial/Tutorialettes:{k}").to_ascii_lowercase())).cloned().unwrap_or_default();
        let mut base = false;
        for f in records(&x, "Tutorialettes") {
            let ep = f.get("EPValid").map(String::as_str).unwrap_or("");
            let here = ep.is_empty() || ep.eq_ignore_ascii_case("BaseGame");
            if let Some(key) = f.get("LessonKey").filter(|k| !k.is_empty()) {
                base = here;
                if base {
                    out.lessons.push(LessonInfo {
                        key: key.clone(),
                        name: text(&get(&f, "LessonName")),
                        tns: f.get("TnsKey").filter(|k| !k.is_empty()).map(|k| text(k)).unwrap_or_default(),
                        pages: Vec::new(),
                        ignore_cooldown: get(&f, "IgnoreGlobalCooldown").eq_ignore_ascii_case("true"),
                    });
                }
            }
            if base
                && here
                && let (Some(l), Some(page)) = (out.lessons.last_mut(), f.get("PageText").filter(|p| !p.is_empty()))
            {
                l.pages.push((text(page), get(&f, "PageImage")));
            }
        }
        out.lessons.retain(|l| !l.name.is_empty() && !l.pages.is_empty());
    }

    // Icons: everything these tables name, plus interface pieces used directly.
    progress("Converting: interface icons…");
    let mut wanted: BTreeSet<String> = BTreeSet::new();
    // (The Lessons' pictures.)
    wanted.extend(out.lessons.iter().flat_map(|l| l.pages.iter().map(|p| p.1.clone())));
    // (The fairies' wings, as the Supernatural pack's Create a Sim pictures them.)
    wanted.extend((1..=12).map(|i| format!("FairyWings{i:02}")));
    for b in &out.buffs {
        wanted.insert(b.icon.clone());
    }
    for t in &out.traits {
        wanted.insert(t.icon.clone());
        wanted.insert(t.icon_small.clone());
    }
    for s in &out.skills {
        wanted.extend([s.icon.clone(), s.wish_icon.clone(), s.object_icon.clone()]);
    }
    for c in &out.careers {
        wanted.insert(c.icon.clone());
    }
    for o in &out.opportunities {
        wanted.insert(o.icon.clone());
    }
    for w in &out.lifetime_wishes {
        wanted.insert(w.icon.clone());
    }
    // (The wishes' own: each type's two, the subjects' and numbers' defaults, the categories'.)
    for p in &out.dnp.primitives {
        wanted.extend([p.icon.clone(), p.icon2.clone()]);
    }
    wanted.extend(out.dnp.subject_icons.iter().map(|(_, i)| i.clone()));
    wanted.extend(out.dnp.number_icons.iter().map(|(_, i)| i.clone()));
    wanted.extend(out.dnp.categories.iter().map(|c| c.icon.clone()));
    wanted.extend(EXTRA_ICONS.iter().map(|s| s.to_string()));
    // Create a Sim's favourites: a picture of each food (by recipe), music and colour.
    for r in &out.recipes {
        wanted.insert(format!("cas_favorites_food_i_{}_r2", r.key.to_ascii_lowercase()));
    }
    for m in FAVORITE_MUSIC {
        wanted.insert(format!("cas_favorites_music_i_{m}_r2"));
    }
    for c in FAVORITE_COLORS {
        wanted.insert(format!("cas_favorites_color_i_{c}_r2"));
    }
    wanted.remove("");
    let g = root.global_dir();
    std::fs::create_dir_all(&g).map_err(|e| e.to_string())?;
    let mut pack = PackWriter::create(&g.join("icons.pack")).map_err(|e| e.to_string())?;
    let mut n = 0;
    for name in &wanted {
        let lower = name.to_ascii_lowercase();
        if let Some(png) = pkgs.read_ti(T_ICON, s3pkg::fnv64(&lower)) {
            pack.add(icon_key(name), &png).map_err(|e| e.to_string())?;
            n += 1;
        }
    }
    // The catalogue's object thumbnails (the first colour variant of each), for buy mode: the
    // base game's and each installed pack's (`EP*/Thumbnails`, `SP*/Thumbnails`).
    // The collections, and their icons.
    out.collections = read_collections(install_root);
    for c in &mut out.collections {
        c.name = strings.get(&s3pkg::fnv64(&c.name_key.to_ascii_lowercase())).cloned().unwrap_or_else(|| c.name_key.rsplit(':').next().unwrap_or(&c.name_key).to_string());
        if let Some(png) = pkgs.read_ti(T_ICON, c.icon) {
            pack.add(icon_key(&collection_icon_name(c.icon)), &png).map_err(|e| e.to_string())?;
            n += 1;
        }
    }
    progress("Converting: catalogue thumbnails…");
    let mut dirs = vec![install_root.join("Thumbnails")];
    if let Ok(rd) = std::fs::read_dir(install_root) {
        let mut packs: Vec<std::path::PathBuf> = rd.flatten().map(|e| e.path().join("Thumbnails")).filter(|p| p.is_dir()).collect();
        packs.sort();
        dirs.extend(packs);
    }
    // (Objects, then Create-a-Sim parts.)
    for (file, kind, name) in [
        ("AllThumbnails.package", T_THUMB_LARGE, thumb_name as fn(u64) -> String),
        ("AllThumbnails.package", T_THUMB_FENCE, thumb_name),
        ("AllThumbnails.package", T_THUMB_STAIRS, thumb_name),
        ("AllThumbnails.package", T_THUMB_RAILING, thumb_name),
        ("AllThumbnails.package", T_THUMB_TERRAIN, thumb_name),
        ("CasThumbnails.package", T_CAS_THUMB, cas_thumb_name as fn(u64) -> String),
    ] {
        let mut seen: BTreeSet<u64> = BTreeSet::new();
        for dir in &dirs {
            let Ok(tp) = Package::open(dir.join(file)) else { continue };
            let mut first: HashMap<u64, &s3pkg::IndexEntry> = HashMap::new();
            for e in tp.of_type(kind) {
                let keep = !seen.contains(&e.key.i) && first.get(&e.key.i).is_none_or(|f| e.key.g < f.key.g);
                if keep {
                    first.insert(e.key.i, e);
                }
            }
            for (i, e) in first {
                if let Ok(png) = tp.read(e) {
                    pack.add(icon_key(&name(i)), &png).map_err(|e| e.to_string())?;
                    seen.insert(i);
                    n += 1;
                }
            }
        }
    }
    // Create a Sim's preset faces: a picture of each as it looks on each age and sex (filed by
    // the preset's instance and `0x10000 | age | sex`).
    // (And Create a Pet's shapes, the pets' own, filed by sex, species and age.)
    // (And Create a Pet's fur shapes, filed the same way.)
    let faces: HashSet<u64> = pkgs.keys_of_type(T_CBLN).chain(pkgs.keys_of_type(crate::pets::T_FUR_BLEND)).map(|k| k.i).collect();
    let mut seen: HashSet<(u64, u32)> = HashSet::new();
    for dir in &dirs {
        let Ok(tp) = Package::open(dir.join("CasThumbnails.package")) else { continue };
        for e in tp.of_type(T_CAS_THUMB) {
            let age_sex = e.key.g & 0xFFFF;
            if faces.contains(&e.key.i)
                && seen.insert((e.key.i, age_sex))
                && let Ok(png) = tp.read(e)
            {
                pack.add(icon_key(&face_thumb_name(e.key.i, age_sex)), &png).map_err(|e| e.to_string())?;
                n += 1;
            }
        }
    }

    // Map tags: the venue glyphs cut from the game's map-tag atlas (it has no layout table of its
    // own; these are the glyphs' places in it), stored as `maptag_<venue>`.
    if let Some(atlas) = pkgs.read_ti(T_ICON, s3pkg::fnv64(&"ATLAS_MapTagColors_00".to_ascii_lowercase())).and_then(|p| crate::bake::decode_png(&p)) {
        for (name, [x0, y0, x1, y1]) in MAP_TAG_GLYPHS {
            let (x0, y0) = (x0.saturating_sub(2), y0.saturating_sub(2));
            let (x1, y1) = ((x1 + 2).min(atlas.width), (y1 + 2).min(atlas.height));
            // Square, centred.
            let side = (x1 - x0).max(y1 - y0);
            let mut img = s3formats::dds::Rgba { width: side, height: side, data: vec![0; side * side * 4] };
            let (ox, oy) = ((side - (x1 - x0)) / 2, (side - (y1 - y0)) / 2);
            for y in y0..y1 {
                for x in x0..x1 {
                    let s = (y * atlas.width + x) * 4;
                    let d = ((y - y0 + oy) * side + (x - x0 + ox)) * 4;
                    img.data[d..d + 4].copy_from_slice(&atlas.data[s..s + 4]);
                }
            }
            pack.add(icon_key(&format!("maptag_{name}")), &encode_png(&img)).map_err(|e| e.to_string())?;
            n += 1;
        }
    }

    // Balloon pictures are textures: decoded and stored as PNG beside the interface icons.
    let mut balloon_icons: BTreeSet<String> = BALLOON_FRAMES.iter().chain(SKY_TEXTURES).chain(PRETEND_BALLOONS.iter()).map(|s| s.to_string()).collect();
    for t in [&out.balloons.idle, &out.balloons.social, &out.balloons.topic, &out.balloons.random] {
        for e in t.values().flatten() {
            balloon_icons.insert(e.icon.clone());
        }
    }
    balloon_icons.retain(|n| !n.is_empty() && !wanted.contains(n));
    let mut have: BTreeSet<String> = BTreeSet::new();
    for name in &balloon_icons {
        let Some(dds) = pkgs.read_ti(T_DDS, s3pkg::fnv64(&name.to_ascii_lowercase())) else { continue };
        let Some(img) = s3formats::dds::decode(&dds, 128) else { continue };
        pack.add(icon_key(name), &encode_png(&img)).map_err(|e| e.to_string())?;
        have.insert(name.clone());
        n += 1;
    }
    // Lists keep only the icons there are pictures for (and the special pickers).
    let known = |e: &BalloonEntry| !e.refkey.is_empty() || have.contains(&e.icon) || wanted.contains(&e.icon) || SPECIAL_PICKERS.contains(&e.icon.as_str());
    for t in [&mut out.balloons.idle, &mut out.balloons.social, &mut out.balloons.topic, &mut out.balloons.random] {
        for list in t.values_mut() {
            list.retain(known);
        }
        t.retain(|_, l| !l.is_empty());
    }
    pack.finish().map_err(|e| e.to_string())?;
    // The objects that can be stolen (a Kleptomaniac's swipes).
    let catalog: Vec<crate::types::CatalogEntry> = read_value(&g.join("catalog.bin")).unwrap_or_default();
    out.stealable = crate::bake::par_map(&catalog.iter().collect::<Vec<_>>(), |c| {
        s3formats::object::parse_objd(&pkgs.read(&crate::types::rkey(c.objd))?).ok().filter(|o| o.stealable).map(|_| c.objd.2)
    })
    .into_iter()
    .flatten()
    .collect();
    out.stealable.sort_unstable();
    out.stealable.dedup();
    // What goes on what (`placement`, `surfaces`).
    progress("Converting: surfaces…");
    let found = crate::bake::par_map(&catalog.iter().collect::<Vec<_>>(), |c| {
        let key = crate::types::rkey(c.objd);
        let d = pkgs.read(&key)?;
        let o = s3formats::object::parse_objd(&d).ok()?;
        let flags = s3formats::object::objd_slot_placement(&d, &o).unwrap_or(0);
        let rated = s3formats::object::objd_ratings(&d, &o)
            .filter(|r| r.icon != 0 || !r.topics.is_empty())
            .map(|r| ObjectRatings { icon: r.icon as u8, degree: r.degree as u8, topics: r.topics.iter().map(|t| (t.0 as u8, t.1 as u8)).collect() });
        let slots: Vec<SurfaceSlot> = s3formats::object::object_container_slots(pkgs, &key)
            .into_iter()
            .filter(|s| s.flags & (SLOT_SIZES | SLOT_SPECIAL | SLOT_UNDER_COUNTER) != 0)
            .map(|s| SurfaceSlot { pos: s.pos, yaw: s.rot[0][2].atan2(s.rot[2][2]), flags: s.flags })
            .collect();
        Some((c.objd.2, flags, slots, rated))
    });
    for (inst, flags, slots, rated) in found.into_iter().flatten() {
        if let Some(r) = rated {
            out.ratings.push((inst, r));
        }
        if flags & (SLOT_SIZES | SLOT_SPECIAL | SLOT_UNDER_COUNTER | 1) != 0 {
            out.placement.push((inst, flags));
        }
        if !slots.is_empty() {
            out.surfaces.push((inst, slots));
        }
    }
    out.placement.sort_unstable_by_key(|p| p.0);
    out.placement.dedup_by_key(|p| p.0);
    out.surfaces.sort_by_key(|s| s.0);
    out.surfaces.dedup_by_key(|s| s.0);
    out.ratings.sort_by_key(|r| r.0);
    out.ratings.dedup_by_key(|r| r.0);
    write_value(&g.join("gamedata.bin"), &out).map_err(|e| e.to_string())?;
    Ok(n)
}

/// Encodes RGBA8 as PNG.
fn encode_png(img: &s3formats::dds::Rgba) -> Vec<u8> {
    encode_rgba_png(img.width as u32, img.height as u32, &img.data)
}

/// Encodes RGBA8 pixels (`width` × `height`) as PNG.
pub fn encode_rgba_png(width: u32, height: u32, data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, width, height);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    if let Ok(mut w) = enc.write_header() {
        let _ = w.write_image_data(data);
    }
    out
}

/// The balloons themselves: thought clouds (the second for dreams) with the little bubbles that
/// lead up to them, speech balloons, and the like / dislike marks.
pub const BALLOON_FRAMES: &[&str] = &[
    "thought_balloon",
    "thought_balloon2",
    "thought_balloonLead",
    "speech_balloon",
    "speech_balloon2",
    "sb_like",
    "sb_dislike",
    "t_balloon_routefail",
];

/// Venue glyphs in `ATLAS_MapTagColors_00` (pixel rectangles x0, y0, x1, y1).
const MAP_TAG_GLYPHS: &[(&str, [usize; 4])] = &[
    ("home_active", [395, 512, 435, 547]),
    ("collectible", [232, 242, 262, 262]),
    ("home", [457, 461, 485, 486]),
    ("lot_empty", [344, 406, 373, 432]),
    ("gym", [64, 424, 93, 445]),
    ("library", [175, 463, 205, 485]),
    ("eatery", [14, 139, 31, 170]),
    ("show", [176, 573, 205, 600]),
    ("spa", [119, 459, 150, 490]),
    ("park", [10, 699, 35, 730]),
    ("pool", [61, 369, 95, 387]),
    ("museum", [119, 347, 149, 379]),
    ("cityhall", [285, 570, 320, 603]),
    ("science", [349, 348, 367, 379]),
    ("hospital", [455, 178, 487, 210]),
    ("grocery", [400, 408, 429, 429]),
    ("bookstore", [175, 463, 205, 485]),
    ("school", [61, 588, 96, 616]),
    ("police", [11, 362, 35, 394]),
    ("firestation", [285, 519, 320, 542]),
    ("military", [343, 522, 374, 539]),
    ("business", [17, 20, 48, 45]),
    ("graveyard", [293, 403, 312, 434]),
    ("stadium", [120, 292, 149, 321]),
    ("bar", [73, 304, 85, 342]),
];

/// The sky's textures: cloud noise, the night's stars, the sun and its halo, the moon's halo.
pub const SKY_TEXTURES: &[&str] = &["CloudNoiseBase", "NightSkyStarsFlat", "Sky_Sun", "Sky_SunHalo", "Sky_MoonHalo"];

/// Balloon "icons" that are really the game's pickers, resolved while playing.
pub const SPECIAL_PICKERS: &[&str] = &[
    "GetSpeechBalloonImageForChat",
    "Thumbnail Target",
    "Thumbnail Actor",
    "Actor Career Topic",
    "Target Career Topic",
    "GetSpeechBalloonIconForCareer",
    "GetSpeechBalloonIconForTargetCareer",
];

/// Interface pieces the game draws directly (not named by the tables).
/// The favourites Create a Sim offers besides foods (which are the recipes): music, and
/// colours (as the game's pictures name them).
pub const FAVORITE_MUSIC: [&str; 10] = ["classical", "custom", "electronica", "indie", "kids", "latin", "pop", "rockabilly", "roots", "soul"];
pub const FAVORITE_COLORS: [&str; 20] = [
    "aqua", "black", "blue", "green", "grey", "hotpink", "irishgreen", "lilac", "lime", "orange", "pink", "purple", "red", "seafoam", "spiceberry", "spicebrown",
    "turquoise", "violet", "white", "yellow",
];

const EXTRA_ICONS: &[&str] = &[
    "hud_icon_plumbob_r2",
    "hud_icon_plumbobGlow_r2",
    "moodlet_itsGirl",
    "moodlet_itsTwins",
    "skill_journal_full_star_r2",
    "hud_icon_maptagbase_r2",
    "hud_icon_maptagbase_shell",
    // Notifications with no Sim's face: the game's news, its warnings.
    "tns_icon_bulb",
    "tns_icon_warning",
    // The Buy mode preview's moodlets (the game's `Moodlet` table's icons).
    "moodlet_comfy",
    "moodlet_wellRested",
    "moodlet_enjoyingMusic",
    "skill_journal_empty_star_r2",
    // Wishes.
    "w_tv",
    "w_book",
    "w_chess",
    "w_stereo",
    "w_stove",
    "w_bathtub",
    "w_workout_bench",
    "w_painting",
    "w_guitar",
    "W_computer",
    "w_friend",
    "w_joke_around",
    "w_first_kiss",
    "w_wedding_arch",
    "w_career_cityhall",
    "w_simoleon",
    "w_simoleon_32",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_collection_is_read_as_the_games_are_kept() {
        // (Its name's key in UTF-16, a count and its icon's key, then its objects: OBJD keys and a
        // number each; anything else among them is skipped.)
        let mut d: Vec<u8> = Vec::new();
        let name = "Engine:CaptionEP01";
        d.extend(1u32.to_le_bytes());
        d.extend((name.len() as u32).to_le_bytes());
        d.extend(name.encode_utf16().flat_map(|u| u.to_le_bytes()));
        d.extend(1u32.to_le_bytes());
        d.extend(0x2F7D_0004u32.to_le_bytes());
        d.extend(0u32.to_le_bytes());
        d.extend(0xE4BD_800B_FFBC_7BC1u64.to_le_bytes());
        d.extend(3u32.to_le_bytes());
        for (t, i) in [(s3pkg::types::OBJD, 0x0098_99B1u64), (0x1234_5678, 7), (s3pkg::types::OBJD, 0x0098_977F)] {
            d.extend(t.to_le_bytes());
            d.extend(0x0800_0000u32.to_le_bytes());
            d.extend(i.to_le_bytes());
            d.extend(6u32.to_le_bytes());
        }
        let c = parse_collection(&d).unwrap();
        assert_eq!(c.name_key, name);
        assert_eq!(c.icon, 0xE4BD_800B_FFBC_7BC1);
        assert_eq!(c.objects, vec![0x0098_99B1, 0x0098_977F]);
        assert!(parse_collection(&d[..d.len() - 10]).is_none());
        assert_eq!(collection_icon_name(0xAB), "coll_00000000000000ab");
    }

    #[test]
    fn objects_fit_slots_as_the_premade_lots_have_them() {
        // (A small vase on an end table's small slot, a table lamp on its middle; a medium lamp
        // not in a small one.)
        assert!(slot_fits(0x2000_0008, 0x200C_0008));
        assert!(slot_fits(0x2000_0010, 0x200C_0038));
        assert!(!slot_fits(0x2000_0010, 0x200C_0008));
        // (A computer on a desk, a microwave on a counter, a phone on an end table.)
        assert!(slot_fits(0x1000_0001, 0x000C_0038));
        assert!(slot_fits(0x0004_2020, 0x100C_0038));
        assert!(slot_fits(0x2004_0010, 0x200C_0018));
        // (A sink in a counter's sink slot and nowhere else; nothing else in it; a dishwasher
        // under the counter; a chair at a table, not on it.)
        assert!(slot_fits(0x0000_0410, 0x0004_0418));
        assert!(!slot_fits(0x0000_0410, 0x100C_0038));
        assert!(!slot_fits(0x2000_0008, 0x0004_0418));
        assert!(slot_fits(0x0000_2000, 0x0000_2000));
        assert!(slot_fits(0x0000_0200, 0x0000_0200) && !slot_fits(0x0000_0200, 0x200C_0038));
        // (A sofa fits nowhere.)
        assert!(!slot_fits(0x0000_0001 & 0, 0x200C_0038));
    }

    #[test]
    fn social_topics_offer_their_actions_to_the_sim_with_them_or_others() {
        let xml = "<X><TAA><Cat></Cat><Gr></Gr><FPA></FPA></TAA><TAA><FPA>Stray</FPA></TAA><TAA><Cat>Evil Trait</Cat></TAA><TAA><Gr>Default</Gr></TAA>\
            <TAA><FPA>Mastermind Plot</FPA><SPA>Accuse of Being Evil</SPA></TAA><TAA><Cat>Buff Fired</Cat></TAA><TAA><SPA>Ask About Work</SPA></TAA>\
            <TAA><Cat>HasWornCostumeForLongTime</Cat><Gr>Default</Gr><SPA>Ask To Remove Costume</SPA></TAA></X>";
        let t = social_topics(xml);
        assert_eq!(
            t,
            [
                ("Evil Trait".to_string(), "Mastermind Plot".to_string(), true),
                ("Evil Trait".to_string(), "Accuse of Being Evil".to_string(), false),
                ("Buff Fired".to_string(), "Ask About Work".to_string(), false),
                ("HasWornCostumeForLongTime".to_string(), "Ask To Remove Costume".to_string(), false),
            ]
        );
    }

    #[test]
    fn career_events_are_read_with_their_rows_defaults() {
        let xml = r#"<CareerEvents>
            <Business><EventType></EventType><EventName></EventName><SureShotEvent>0</SureShotEvent><BranchName>All</BranchName><ChanceToWin></ChanceToWin></Business>
            <Business><EventType>BusinessCareer_Memo</EventType><OpportunityName>BusinessCareer_Memo</OpportunityName><Likelihood>0.0875</Likelihood><AvailableLevels>3:5</AvailableLevels></Business>
            <Business><EventType>BusinessCareer_Golf</EventType><EventName>Sims3.Gameplay.Careers.Career+EventChoice, Sims3GameplaySystems</EventName><Description>Golf</Description><YesText>GolfYes</YesText><ChanceToWin>60</ChanceToWin><ChanceModifier1>Mood,30</ChanceModifier1><Likelihood>0.05</Likelihood><AvailableLevels>1,4</AvailableLevels><RewardYes1>RelationshipWithBoss,20</RewardYes1><RewardNo1>CareerPerformance,-10</RewardNo1></Business>
            <Business><EventType>BusinessCareer_Odd</EventType><EventName>Sims3.Gameplay.Careers.Business+ImpromptuMeeting, Sims3GameplaySystems</EventName></Business>
            <Medical><EventType>MedicalCareer_X</EventType><OpportunityName>X</OpportunityName></Medical>
        </CareerEvents>"#;
        let e = career_events(xml, "Business", &|k| if k.is_empty() { String::new() } else { format!("<{k}>") });
        assert_eq!(e.len(), 2, "the game's own classes left out");
        assert_eq!((e[0].kind.as_str(), e[0].levels.clone(), e[0].opportunity.as_str(), e[0].chance), ("Opportunity", vec![3, 4, 5], "BusinessCareer_Memo", 100.0));
        let golf = &e[1];
        assert_eq!((golf.kind.as_str(), golf.text[0].as_str(), golf.text[1].as_str(), golf.yes[0].as_str(), golf.chance, golf.branch.as_str()), ("Choice", "<Golf>", "<Golf_Female>", "<GolfYes>", 60.0, "All"));
        assert_eq!((golf.levels.clone(), golf.modifiers.clone(), golf.rewards_yes.clone(), golf.rewards_no.clone()), (vec![1, 4], vec!["Mood,30".to_string()], vec!["RelationshipWithBoss,20".to_string()], vec!["CareerPerformance,-10".to_string()]));
    }

    #[test]
    fn social_rules_are_read_as_the_game_has_them() {
        let xml = r#"<Social><Action key="Chat" com="Friendly"><SA key="Talk" /><AD val="0x00080512"><Misc ITLA="10" r="6" c="4" /></AD>
            <AA><AGE x="C,T,Y,A,E" y="C,T,Y,A,E" /><Available auto="True" udo="False" /></AA>
            <Rules>
            <RHS com="Friendly" state="friendly"><Anim /><TUN is="True" lvl="20" /></RHS>
            <RHS com="Boring" state="boring"><Anim /><TUN val="80" /><LTRBits val="0x800" rem="0x100" /><Topic teo="Work Pay" /></RHS>
            <LHS com="Boring" val="54" TP="2"><SC /><SE x="None" remX="None" y="None" remY="None" /><AGE x="T,Y,A,E" y="" /><Trait y="~Friendly" /><MAYBE rep="True" /></LHS>
            <LHS com="Friendly" val="53" TP="2"><SC stc="Awkward" val="True" /><Trait /><MAYBE /></LHS>
            <LHS com="Boring" val="52" TP="2"><SC com="Creepy" is="True" /><Trait /><MAYBE /></LHS>
            <LHS com="Awkward" val="1000" ProcTest="SociallyAwkwardChanceTest"><LLTR max="70" /><SC /><MAYBE rep="False" /></LHS>
            <LHS com="Amorous" ltro="5"><LLTR mood="0" min="10" /><SC /><MAYBE /></LHS>
            </Rules></Action></Social>"#;
        let chat = &social_actions(xml, &|k| k.to_string())[0];
        assert_eq!((chat.speech_act.as_str(), chat.chances, chat.recharges), ("Talk", 4, 6));
        assert_eq!(chat.outcomes, vec![
            // (`TUN is="True"`: the game's LearnRandomTrait.)
            SocialOutcome { result: "Friendly".into(), amount: 40.0, bits_add: 0, bits_remove: 0, charisma: -1.0, topics: Default::default(), learn_random: true, teaches: Default::default() },
            SocialOutcome { result: "Boring".into(), amount: 80.0, bits_add: 0x800, bits_remove: 0x100, charisma: -1.0, topics: [String::new(), String::new(), "Work Pay".into()], learn_random: false, teaches: Default::default() },
        ]);
        let r = &chat.rules;
        assert_eq!((r[0].result.as_str(), r[0].spec, r[0].third_party, r[0].repetition), ("Boring", 54.0, 2, 1));
        assert_eq!((r[0].target_traits.clone(), r[0].actor_ages.len()), (vec!["~Friendly".to_string()], 4));
        assert_eq!(r[1].st_context, "Awkward");
        assert_eq!(r[2].st_commodity, "Creepy");
        assert_eq!((r[3].liking, r[3].proc_test.as_str(), r[3].repetition), ((-100.0, 70.0), "SociallyAwkwardChanceTest", -1));
        // (Where the data gives none, the game's own reckoning: 1, +10 for the mood, +3.55 for the liking.)
        assert_eq!((r[4].mood, r[4].ltr_override), (0.0, 5.0));
        assert!((r[4].spec - 14.55).abs() < 1e-4);
        let gr = r#"<Socializing><GR><Key></Key><GC></GC><SpAct>None</SpAct><ThP>0</ThP><STCPos>0</STCPos><Mood>-101</Mood><LTRMin>-100</LTRMin><LTRMax>100</LTRMax><SkillLevel>1</SkillLevel><Spec>0</Spec><Result></Result></GR>
            <GR><Key>GR</Key><GC>Friendly</GC><STCPos>1</STCPos><LTRMin>-19</LTRMin><Spec>1.9</Spec><Result>Friendly</Result></GR>
            <GR><Key>GR</Key><GC>Insulting</GC><Result>Insulting</Result></GR></Socializing>"#;
        let rules = general_rules(gr);
        assert_eq!(rules.len(), 2);
        assert_eq!((rules[0].commodity.as_str(), rules[0].stc_positive, rules[0].liking, rules[0].spec), ("Friendly", 1, (-19.0, 100.0), 1.9));
        assert!((rules[1].spec - 0.9).abs() < 1e-6, "a general rule asking nothing");
    }

    #[test]
    fn social_menus_are_read_by_context_and_relationship() {
        let xml = r#"<SocializingActionAvailability><SAA><Cat></Cat><Gr></Gr><FPA></FPA><SPA></SPA></SAA>
            <SAA><Cat>Flirty</Cat></SAA><SAA><Gr>All</Gr></SAA><SAA><FPA>Wave</FPA></SAA>
            <SAA><Gr>Default</Gr></SAA><SAA><FPA>Flirt</FPA></SAA>
            <SAA><Gr>Partner</Gr></SAA><SAA><Gr>Spouse</Gr></SAA><SAA><FPA>Kiss</FPA></SAA><SAA><FPA>Make Out</FPA></SAA>
            <SAA><Cat>OK</Cat></SAA><SAA><Gr>Default</Gr></SAA><SAA><FPA>Chat</FPA></SAA></SocializingActionAvailability>"#;
        let m = social_menus(xml);
        let of = |stc: &str, g: &str| m.iter().find(|x| x.stc == stc && x.group == g).map(|x| x.socials.clone()).unwrap_or_default();
        assert_eq!(of("Flirty", "All"), vec!["Wave"]);
        assert_eq!(of("Flirty", "Default"), vec!["Flirt"]);
        assert_eq!(of("Flirty", "Partner"), vec!["Kiss", "Make Out"], "consecutive groups share what follows");
        assert_eq!(of("Flirty", "Spouse"), vec!["Kiss", "Make Out"]);
        assert_eq!(of("OK", "Default"), vec!["Chat"]);
    }

    #[test]
    fn stoves_cook_as_tuned() {
        let xml = r#"<base><kStoveTuning><ChanceOfRandomFailureMultiplier value="1.5" /><ApplianceBonusFoodPoints value="0" /><ChanceOfRandomFireAfterFailure value="20" /></kStoveTuning></base>"#;
        assert_eq!(appliance_cooking("StoveCheap", xml), Some(ApplianceCooking { class: "StoveCheap".into(), bonus_points: 0.0, failure: 1.5, fire: 20.0 }));
        assert!(appliance_cooking("Chair", "<base />").is_none());
    }

    #[test]
    fn interaction_tuning_gives_need_changes() {
        let xml = r#"<base><Interaction name="Sims3.Gameplay.Objects.Plumbing.Toilet+UseToilet+Definition" /><Object name="Sims3.Gameplay.Objects.Plumbing.ToiletCheap" /><Output>
            <Change type="Bladder" advertised="200" locked="True" actual="200" updateType="ImmediateDelta" timeDependsOn="False" />
            <Change type="Hygiene" advertised="-10" locked="True" actual="-10" updateType="ImmediateDelta" />
            <Change type="Fun" advertised="5" locked="True" actual="5" updateType="ContinuousFlow" />
            <Change type="SkillLogic" advertised="5" locked="True" actual="5" updateType="ContinuousFlow" />
            <Change type="Energy" advertised="0" locked="True" actual="0" updateType="ContinuousFlow" /></Output></base>"#;
        let r = interaction_rates(xml).unwrap();
        assert_eq!((r.class.as_str(), r.interaction.as_str()), ("ToiletCheap", "UseToilet"));
        assert_eq!(r.once, [0.0, 200.0, 0.0, 0.0, -10.0, 0.0]);
        assert_eq!(r.per_hour, [0.0, 0.0, 0.0, 0.0, 0.0, 5.0]);
        assert!(interaction_rates(r#"<base><Interaction name="A+B+Definition" /><Object name="C" /></base>"#).is_none(), "no need changes");
        let own = interaction_rates(r#"<base><Interaction name="Sims3.Gameplay.Objects.Electronics.PlayComputerGames+Definition" /><Object name="X.ComputerCheap" /><Change type="Fun" advertised="40" locked="False" actual="35" updateType="ContinuousFlow" /></base>"#).unwrap();
        assert_eq!(own.interaction, "PlayComputerGames", "an interaction of its own, not inside the object's class");
    }

    #[test]
    fn repair_tuning_is_read_from_an_objects_tuning() {
        let xml = r#"<base><HoursUnbreakable value="48" /><StartPercentChanceBreak value="6" /><PercentChanceBreakIncrease value="3" /><RepairComplexity value="5" /><MinRepairTime value="25" /><MaxRepairTime value="120" /><ShouldShockInPuddle value="True" /><MinChanceOfElectrocution value="0" /><MaxChanceOfElectrocution value="7" /><RepairSkillGain value="1500" /><UpgradeBoostChannelTuning><SkillGainRate value="5" /></UpgradeBoostChannelTuning><UpgradeUnbreakable><UpgradeTime value="240" /><SkillGainRate value="2640" /></UpgradeUnbreakable></base>"#;
        let t = repair_tuning("TVCheap", xml).unwrap();
        assert_eq!((t.hours_unbreakable, t.start_break, t.break_increase, t.complexity), (48.0, 6.0, 3.0, 5.0));
        assert_eq!((t.min_time, t.max_time, t.min_shock, t.max_shock, t.shock_in_puddle), (25.0, 120.0, 0.0, 7.0, true));
        assert_eq!((t.repair_skill, t.upgrade_skill), (1500.0, 2640.0), "the never-breaks upgrade's, not another's");
        assert!(repair_tuning("Chair", "<base><StartPercentChanceBreak value=\"0\" /></base>").is_none(), "what doesn't break");
    }

    #[test]
    fn equestrian_tables_are_read_from_the_centers_data_sheet() {
        let xml = r#"<EquestrianCenter><Scoring><CompetitionType></CompetitionType><Place></Place></Scoring><Scoring><CompetitionType>CrossCountry</CompetitionType><CompetitionLevel>Advanced</CompetitionLevel><ScoreRequired>370</ScoreRequired><MoneyReward>1200</MoneyReward><Place>1</Place></Scoring><SkillValues><Level></Level></SkillValues><SkillValues><Level>2</Level><RidingSkill>1</RidingSkill><RacingSkill>4</RacingSkill><JumpingSkill>4</JumpingSkill><RidingSkillToneMultiplier>1.1</RidingSkillToneMultiplier></SkillValues></EquestrianCenter>"#;
        let t = equestrian_tables(xml);
        assert_eq!(t.scoring, vec![EquestrianPlace { kind: 2, level: 1, place: 1, score: 370, money: 1200 }]);
        assert_eq!(t.skills, vec![EquestrianSkillRow { level: 2, riding: 1, racing: 4, jumping: 4, tone: 1.1 }]);
    }

    #[test]
    fn horse_jump_tuning_is_read_from_its_class_tuning() {
        let xml = r#"<base><Current_Tuning><kJumpTuning><LowSuccessGain value="75" /><HighSuccessGain value="80" /><HighSuccessChances value="0, 0.3, 0.4" /><LowSuccessChances value="0, 0.2, 0.2" /><FatigueModifiers value="1, 1, 0" /><HatesJumpingModifier value="0.2" /><RiderLowSuccessGain value="20" /><RiderHighSuccessGain value="25" /><RideSkillModifier value="0, 0, 0.05" /><MoodModifier value="0.002" /><HighSuccessAnimAlways value="False" /><SimCatchesFireOnLowSuccess value="True" /></kJumpTuning></Current_Tuning></base>"#;
        let t = horse_jump_tuning("GateJump", xml).unwrap();
        assert_eq!((t.high, t.low, t.ride_skill), (vec![0.0, 0.3, 0.4], vec![0.0, 0.2, 0.2], vec![0.0, 0.0, 0.05]));
        assert_eq!((t.high_gain, t.low_gain, t.rider_high_gain, t.rider_low_gain, t.mood, t.hates_jumping), (80.0, 75.0, 25.0, 20.0, 0.002, 0.2));
        assert!(!t.high_anim_always && t.fire_on_low);
        assert!(horse_jump_tuning("Chair", "<base />").is_none());
    }

    #[test]
    fn topic_infos_take_the_first_rows_defaults() {
        let xml = "<X><ActiveTopic><Name></Name><AvailableForOtherSim>0</AvailableForOtherSim><UsedUpAfterDoneOnce>1</UsedUpAfterDoneOnce><Duration>0</Duration></ActiveTopic>            <ActiveTopic><Name>Birthday</Name><AvailableForOtherSim>1</AvailableForOtherSim><UsedUpAfterDoneOnce>0</UsedUpAfterDoneOnce><Duration>6</Duration></ActiveTopic>            <ActiveTopic><Name>Woken Up</Name><Duration>2</Duration></ActiveTopic></X>";
        let t = topic_infos(xml);
        assert_eq!(t.len(), 2);
        assert_eq!(t[0], TopicInfo { name: "Birthday".into(), hours: 6.0, for_other: true, used_up: false });
        assert_eq!(t[1], TopicInfo { name: "Woken Up".into(), hours: 2.0, for_other: false, used_up: true });
    }

    #[test]
    fn social_actions_are_read_from_the_games_tables() {
        let xml = r#"<Social>
	<Action key="Accuse of Being Evil" com="Insulting">
		<Text key="AccuseofBeingEvil" pvt="BeAccused" />
		<AA>
			<AGE x="T,Y,A,E" y="C,T,Y,A,E" />
			<ALTR min="-19" max="100" />
			<AKTT val="Evil" />
			<ATRA val="Evil" />
			<ATREQ val="Good,BotAngryModeHiddenTrait,EvilChip" />
			<ATR val="Coward" />
			<ATE val="Good" />
			<Available auto="True" udo="False" />
			<ProcTest key="TestSomething" />
		</AA>
		<Jazz>
			<Graph val="social_generic" suite="Accuse" data="BaseGame" x="Bad" y="Bad" />
		</Jazz>
	</Action>
	<Action key="Chat" com="Friendly">
		<AA><AGE x="C,T" y="C,T" /><Available auto="False" udo="True" /></AA>
	</Action>
	<Action key="Ask About Day" com="Friendly">
		<AA oaend="1"><AGE x="T,Y" y="T" /></AA>
	</Action>
</Social>"#;
        let a = social_actions(xml, &|k| if k == "AccuseofBeingEvil" { "Accuse of Being Evil".into() } else { String::new() });
        assert_eq!(a.len(), 3);
        assert_eq!(a[2].actor_ages, ["T", "Y"], "an `<AA>` with attributes read too");
        assert_eq!((a[0].name.as_str(), a[0].tone.as_str()), ("Accuse of Being Evil", "Insulting"));
        assert_eq!(a[0].actor_ages, ["T", "Y", "A", "E"]);
        assert_eq!(a[0].target_ages.len(), 5);
        assert_eq!(a[0].liking, Some((-19.0, 100.0)));
        assert_eq!((a[0].target_traits[0].as_str(), a[0].keen[0].as_str(), a[0].test.as_str()), ("Evil", "Good", "TestSomething"));
        assert_eq!((a[0].restrict_auto.as_slice(), a[0].restrict.as_slice()), (["Evil".to_string()].as_slice(), ["Coward".to_string()].as_slice()));
        assert_eq!(a[0].required, ["Good"], "the robots' own traits left out");
        assert!(a[0].autonomous && !a[0].user_only);
        assert_eq!((a[0].graph.as_str(), a[0].suite.as_str()), ("social_generic", "Accuse"));
        // (No text: its key; no animations: none.)
        assert_eq!(a[1].name, "Chat");
        assert!(a[1].user_only && a[1].suite.is_empty());
    }

    #[test]
    fn idle_rows_group_under_their_name_and_take_the_first_rows_defaults() {
        let xml = "<Idles>            <TraitIdle><Trait></Trait><AnimationName></AnimationName><AnimationProbability>10</AnimationProbability><AgesSpeciesAllowed>T,Y,A,E</AgesSpeciesAllowed><CASOnly>False</CASOnly><TraitRequired>Unknown</TraitRequired></TraitIdle>            <TraitIdle><Trait>Grumpy</Trait><AnimationName>a_idle_grumpy_muttering01_x</AnimationName><AgesSpeciesAllowed>C,T,Y,A,E</AgesSpeciesAllowed><ThoughtBalloon>TraitGrumpy</ThoughtBalloon></TraitIdle>            <TraitIdle><Trait></Trait><AnimationName>a_idle_grumpy_muttering02_x</AnimationName></TraitIdle>            <TraitIdle><Trait>GreenThumb</Trait><AnimationName>a_trait_greenThumb_x</AnimationName><CASOnly>True</CASOnly></TraitIdle>            <TraitIdle><Trait>Neat</Trait><AnimationName>a_start_x,a_loop_x,a_stop_x</AnimationName><TraitRequired>Neat</TraitRequired></TraitIdle>            </Idles>";
        let groups = idle_rows(xml, "TraitIdle", "Trait");
        let names: Vec<&str> = groups.iter().map(|g| g.0.as_str()).collect();
        assert_eq!(names, ["Grumpy", "Neat"], "Create a Sim's alone (GreenThumb) left out");
        let grumpy = &groups[0].1;
        assert_eq!(grumpy.len(), 2, "the unnamed row after Grumpy is Grumpy's too");
        assert_eq!(grumpy[0].ages, ["C", "T", "Y", "A", "E"]);
        assert_eq!(grumpy[1].ages, ["T", "Y", "A", "E"], "left out: the first row's");
        assert_eq!(grumpy[1].probability, 10);
        assert_eq!(grumpy[0].balloon, "TraitGrumpy");
        assert!(grumpy[0].trait_required.is_empty(), "Unknown is no trait");
        assert_eq!(groups[1].1[0].clips, ["a_start_x", "a_loop_x", "a_stop_x"]);
        assert_eq!(groups[1].1[0].trait_required, "Neat");
    }
}
