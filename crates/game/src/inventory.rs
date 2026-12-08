//! Sims' inventories, as the game's: what each Sim carries — the produce they've picked, the
//! fish they've caught, the gems, metals, space rocks and insects they've found — in stacks of
//! a kind, shown on the Sim panel's Inventory tab (with the objects' catalogue pictures) to
//! sell, or, for produce, to eat. The collection journal counts what the household holds.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use crate::hud::BlocksWorld;
use crate::interact::{Action, ActionKind, ActionQueue, Household, Notifications};
use crate::menu::{BTN_HOVER, BTN_NORMAL, PLUMBOB_GREEN, text};
use crate::sim::{HouseholdMember, Selected, Sim};
use crate::PlayMode;

pub struct InventoryPlugin;

impl Plugin for InventoryPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Chosen>().add_systems(Update, (inventory_buttons, migrate_held).run_if(in_state(PlayMode::Live)));
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItemKind {
    Produce,
    Fish,
    /// Gems, metals and space rocks.
    Find,
    /// Butterflies and beetles.
    Insect,
    /// A painting the Sim painted.
    Painting,
    /// A lifetime reward object, to place on the lot.
    Reward,
    /// A catalogue object (one swiped): to place on the lot, or sell.
    Object,
    /// Something kept, by its catalogue object (a Death Flower): sold, if not kept.
    Keepsake,
    /// A coupon clipped from the paper (`coupons`): its store, item and day in its key, its
    /// discount as its quality, the item's price with it as its worth. Not to be sold.
    Coupon,
    /// A doctor's medical journal, the day's (`careermetrics`): to read. Not to be sold.
    Journal,
    /// Bottles of nectar of a batch (`nectar`): its make in the key (`nectar::Bottle::key`), its
    /// nectar quality the quality, worth more as it ages.
    Nectar,
    /// A photograph the Sim took (`photos`): its picture, size and style in the key
    /// (`photos::Photo::key`), its title the name.
    Photo,
    /// A tombstone picked up, as an urn: whose (their id) in the key (`urns`). Not to be sold.
    Urn,
}

/// Items of one kind (and, for produce, one quality).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Stack {
    pub kind: ItemKind,
    /// The collectible's key, or the produce's name.
    pub key: String,
    /// What's shown: "Perfect Tomato", "Ruby".
    pub name: String,
    /// Produce's quality (a tier of the gardening qualities).
    pub quality: u8,
    pub count: u32,
    /// What they're all worth.
    pub worth: i64,
}

impl Stack {
    /// What one of them is worth.
    pub fn each(&self) -> i64 {
        (self.worth as f64 / self.count.max(1) as f64).round() as i64
    }
}

/// What a Sim carries.
#[derive(Component, Clone, Debug, Default, Serialize, Deserialize)]
pub struct Inventory(pub Vec<Stack>);

impl Inventory {
    /// A whole stack put in: with its like, if they've some already.
    pub fn put(&mut self, s: Stack) {
        match self.0.iter_mut().find(|x| x.kind == s.kind && x.key == s.key && x.quality == s.quality) {
            Some(x) => {
                x.count += s.count;
                x.worth += s.worth;
            }
            None => self.0.push(s),
        }
    }

    pub fn add(&mut self, kind: ItemKind, key: &str, name: &str, quality: u8, value: i64) {
        match self.0.iter_mut().find(|s| s.kind == kind && s.key == key && s.quality == quality) {
            Some(s) => {
                s.count += 1;
                s.worth += value;
            }
            None => self.0.push(Stack { kind, key: key.to_string(), name: name.to_string(), quality, count: 1, worth: value }),
        }
    }

    /// Takes one item from a stack: what it's worth.
    pub fn take_one(&mut self, i: usize) -> Option<i64> {
        let s = self.0.get_mut(i)?;
        let v = s.each();
        s.count -= 1;
        s.worth -= v;
        if s.count == 0 {
            self.0.remove(i);
        }
        Some(v)
    }

    /// Reserve a snack before eating begins, so cancelling cannot reuse the same food.
    pub fn consume_produce(&mut self, key: &str, quality: u8) -> bool {
        let Some(i) = self.0.iter().position(|s| s.kind == ItemKind::Produce && s.key == key && s.quality == quality && s.count > 0) else { return false };
        self.take_one(i).is_some()
    }

    /// How many of a collectible they hold.
    pub fn held(&self, key: &str) -> u32 {
        self.0.iter().filter(|s| matches!(s.kind, ItemKind::Fish | ItemKind::Find | ItemKind::Insect) && s.key == key).map(|s| s.count).sum()
    }

    /// Their collectibles (finds, fish and insects): count and worth.
    pub fn collectibles(&self) -> (u32, i64) {
        self.0.iter().filter(|s| matches!(s.kind, ItemKind::Fish | ItemKind::Find | ItemKind::Insect)).fold((0, 0), |(n, w), s| (n + s.count, w + s.worth))
    }
}

/// Puts an item in a Sim's inventory (giving them one if they have none).
pub fn give(commands: &mut Commands, sim: Entity, kind: ItemKind, key: String, name: String, quality: u8, value: i64, count: u32) {
    commands.entity(sim).queue_silenced(move |mut e: EntityWorldMut| {
        if e.get::<Inventory>().is_none() {
            e.insert(Inventory::default());
        }
        if let Some(mut inv) = e.get_mut::<Inventory>() {
            for _ in 0..count {
                inv.add(kind, &key, &name, quality, value);
            }
        }
    });
}

/// The stack picked on the Inventory tab.
#[derive(Resource, Default)]
pub struct Chosen(pub Option<usize>, Option<(ItemKind, String, u8)>);

impl Chosen {
    pub fn select(&mut self, index: usize, stack: &Stack) {
        self.0 = Some(index);
        self.1 = Some((stack.kind, stack.key.clone(), stack.quality));
    }

    fn clear(&mut self) {
        self.0 = None;
        self.1 = None;
    }

    fn reconcile(&mut self, inventory: &Inventory) {
        if let Some((kind, key, quality)) = &self.1 {
            self.0 = inventory.0.iter().position(|s| s.kind == *kind && s.key == *key && s.quality == *quality);
            if self.0.is_none() { self.1 = None; }
        }
    }
}

/// An action on the chosen stack asked for from its pie menu (the game's inventory panel).
#[derive(Resource)]
pub struct DoItem(pub ItemButton, pub Entity, pub Stack);

/// A stack's picture: a painting's own, a reward's or find's catalogue picture, produce's model.
pub fn stack_picture(
    s: &Stack,
    ui: Option<&mut crate::icons::GameUi>,
    pictures: &mut crate::paintings::PaintingImages,
    images: &mut Assets<Image>,
    baked: Option<&crate::baked::Baked>,
    thumbs: &mut crate::thumbs::ModelThumbs,
) -> Option<(Handle<Image>, Option<Rect>)> {
    if s.kind == ItemKind::Painting {
        return crate::paintings::image(pictures, images, &baked?.0, s).map(|(h, r)| (h, Some(r)));
    }
    if s.kind == ItemKind::Photo {
        return crate::photos::image(pictures, images, s).map(|h| (h, None));
    }
    let ui = ui?;
    if matches!(s.kind, ItemKind::Reward | ItemKind::Object | ItemKind::Keepsake | ItemKind::Coupon | ItemKind::Nectar | ItemKind::Urn) {
        let name = match s.kind {
            ItemKind::Coupon => "Coupon",
            ItemKind::Nectar => "NectarBottle",
            ItemKind::Urn => crate::urns::URNSTONE,
            _ => s.key.as_str(),
        };
        let objd = baked?.0.catalog.iter().find(|c| c.instance_name == name)?.objd;
        return ui.icon(images, &s3bake::gamedata::thumb_name(objd.2)).map(|h| (h, None));
    }
    if s.kind == ItemKind::Produce {
        let model = ui.data.plants.iter().find(|p| p.produce == s.key)?.produce_model?;
        return Some((thumbs.get(images, model), None));
    }
    let model = ui.data.collectibles.iter().find(|c| c.key == s.key)?.model.clone();
    let objd = baked?.0.catalog.iter().find(|c| c.instance_name.eq_ignore_ascii_case(&model))?.objd;
    ui.icon(images, &s3bake::gamedata::thumb_name(objd.2)).map(|h| (h, None))
}

/// What can be done with a stack (its pie menu): selling one or all, eating produce, hanging a
/// painting, placing a reward.
pub fn stack_actions(sim: &Sim, s: &Stack) -> Vec<(String, ItemButton)> {
    let mut out = Vec::new();
    if !matches!(s.kind, ItemKind::Reward | ItemKind::Coupon | ItemKind::Journal | ItemKind::Urn) {
        out.push((format!("Sell (§{})", s.each()), ItemButton::SellOne));
        if s.count > 1 {
            out.push((format!("Sell All (§{})", s.worth), ItemButton::SellAll));
        }
    }
    if s.kind == ItemKind::Produce && !sim.age.is_little() {
        out.push((format!("Eat {}", s.name), ItemButton::Eat));
    }
    if matches!(s.kind, ItemKind::Produce | ItemKind::Fish) {
        out.push(("Put in Fridge".to_string(), ItemButton::ToFridge));
    }
    if s.kind == ItemKind::Painting {
        out.push(("Hang on a Wall".to_string(), ItemButton::Hang));
    }
    // (A photograph: hung up, or given a title, `photos`.)
    if s.kind == ItemKind::Photo {
        out.push(("Hang on a Wall".to_string(), ItemButton::Hang));
        out.push((crate::photos::NAME.to_string(), ItemButton::NamePhoto));
    }
    if s.kind == ItemKind::Journal {
        out.push(("Read".to_string(), ItemButton::Read));
    }
    // (A space rock not yet analyzed: looked over, one or the stack, `spacerocks`.)
    if crate::spacerocks::unanalyzed(s) {
        out.push((crate::spacerocks::ANALYZE.to_string(), ItemButton::Analyze(false)));
        if s.count > 1 {
            out.push((crate::spacerocks::ANALYZE_ALL.to_string(), ItemButton::Analyze(true)));
        }
    }
    // (A bottle of nectar: a glass of it, teens and up.)
    if s.kind == ItemKind::Nectar && !sim.age.is_little() && sim.age != crate::sim::Age::Child {
        out.push((crate::nectar::TASTE.to_string(), ItemButton::Taste));
    }
    // (A pet rock: played with, or put down at their feet, `petstones`.)
    if s.kind == ItemKind::Object && crate::petstones::is_stone(&s.key) && crate::petstones::plays(sim.age) {
        out.push((crate::petstones::play_with(&s.name), ItemButton::PlayStone));
        out.push((crate::petstones::put_down(&s.name), ItemButton::PutDownStone));
    }
    if matches!(s.kind, ItemKind::Reward | ItemKind::Object) {
        out.push(("Place on the Lot".to_string(), ItemButton::Hang));
    }
    // (A tombstone put down again: `urns`.)
    if s.kind == ItemKind::Urn {
        out.push((crate::urns::PLACE.to_string(), ItemButton::Hang));
    }
    out
}

#[derive(Component)]
pub struct ItemTile(usize);

#[derive(Component, Clone, Copy, PartialEq, Eq, Debug)]
pub enum ItemButton {
    SellOne,
    SellAll,
    Eat,
    /// Hang a painting on a wall.
    Hang,
    /// Put produce or fish in the fridge, for whoever cooks (`ingredients`).
    ToFridge,
    /// Handed to another of the household, into their inventory (the game's drag onto their
    /// portrait).
    GiveTo(Entity),
    /// Mailed off to be cut, smelted or mounted, one or all of them (`rgmmail`).
    Post(crate::rgmmail::Post, bool),
    /// Read (a doctor's journal).
    Read,
    /// A cat's catch carried to someone and put down at their feet, or dropped somewhere
    /// (`petpresent`).
    PresentTo(Entity),
    DropSomewhere,
    /// A pet rock played with, or put down at their feet (`petstones`).
    PlayStone,
    PutDownStone,
    /// A glass of a bottle of nectar poured and drunk (`nectar`'s "Taste Nectar").
    Taste,
    /// A photograph given a title (`photos`, the game's `NameImageObject`).
    NamePhoto,
    /// Space rocks analyzed, one or the stack (`spacerocks`).
    Analyze(bool),
    /// A camera's default size or mode set (`photos::Size`, `photos::Style` as numbers), its
    /// photos sold or erased (asked first).
    CameraSize(u8),
    CameraStyle(u8),
    SellPhotos,
    ErasePhotos,
}

/// The tile's colour for produce, by quality (grey for the worst, gold for perfect).
fn quality_color(q: u8) -> Color {
    let t = q as f32 / 9.0;
    Color::srgb(0.35 + t * 0.55, 0.45 + t * 0.35, 0.55 - t * 0.35)
}

/// The Inventory tab: a tile for each stack (the object's picture and how many), and what can
/// be done with the one picked.
pub fn draw_tab(
    p: &mut ChildSpawnerCommands,
    sim: &Sim,
    inv: Option<&Inventory>,
    chosen: Option<usize>,
    mut picture: impl FnMut(&Stack) -> Option<(Handle<Image>, Option<Rect>)>,
) {
    let stacks = inv.map(|i| i.0.as_slice()).unwrap_or_default();
    if stacks.is_empty() {
        p.spawn(text(
            format!("{}'s inventory is empty. Produce picked, fish caught and things found go here.", sim.first),
            13.0,
            Color::srgb(0.8, 0.85, 0.95),
        ));
        return;
    }
    p.spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: Val::Px(6.0), row_gap: Val::Px(6.0), max_width: Val::Px(450.0), ..default() }).with_children(|grid| {
        for (i, s) in stacks.iter().enumerate() {
            let bg = match s.kind {
                ItemKind::Produce => quality_color(s.quality),
                ItemKind::Painting => Color::srgb(0.85, 0.75, 0.55),
                ItemKind::Nectar => Color::srgb(0.78, 0.62, 0.78),
                _ => Color::srgba(1.0, 1.0, 1.0, 0.85),
            };
            grid.spawn((
                Button,
                ItemTile(i),
                BlocksWorld,
                Node {
                    width: Val::Px(52.0),
                    height: Val::Px(52.0),
                    border: UiRect::all(Val::Px(if chosen == Some(i) { 3.0 } else { 1.0 })),
                    border_radius: BorderRadius::all(Val::Px(8.0)),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                BorderColor::all(if chosen == Some(i) { PLUMBOB_GREEN } else { Color::srgba(0.0, 0.0, 0.0, 0.4) }),
                BackgroundColor(bg),
            ))
            .with_children(|t| {
                match picture(s) {
                    // (A painting's picture, in its own shape.)
                    Some((h, Some(r))) => {
                        let k = 46.0 / r.width().max(r.height()).max(1.0);
                        t.spawn((
                            ImageNode { image: h, rect: Some(r), ..default() },
                            Node { width: Val::Px(r.width() * k), height: Val::Px(r.height() * k), ..default() },
                            Pickable::IGNORE,
                        ));
                    }
                    Some((h, None)) => {
                        t.spawn((crate::icons::icon_bundle(h, 44.0), Pickable::IGNORE));
                    }
                    None => {
                        // (Produce and paintings: their name.)
                        let word = if s.kind == ItemKind::Painting { s.name.split_whitespace().next().unwrap_or("") } else { s.key.split_whitespace().next().unwrap_or("") };
                        let word = word.chars().take(9).collect::<String>();
                        t.spawn((text(word, 11.0, Color::BLACK), Pickable::IGNORE));
                    }
                }
                if s.count > 1 {
                    t.spawn((
                        Node { position_type: PositionType::Absolute, right: Val::Px(2.0), bottom: Val::Px(0.0), ..default() },
                        text(format!("{}", s.count), 12.0, Color::BLACK),
                        Pickable::IGNORE,
                    ));
                }
            });
        }
    });
    let total: i64 = stacks.iter().map(|s| s.worth).sum();
    let line = match chosen.and_then(|i| stacks.get(i)) {
        Some(s) => format!("{}{} · §{} each, §{} in all", s.name, if s.count > 1 { format!(" ×{}", s.count) } else { String::new() }, s.each(), s.worth),
        None => format!("{} items worth §{total}. Pick one to sell it{}.", stacks.iter().map(|s| s.count).sum::<u32>(), if stacks.iter().any(|s| s.kind == ItemKind::Produce) { " or eat it" } else { "" }),
    };
    p.spawn(text(line, 13.0, Color::WHITE));
    if let Some(s) = chosen.and_then(|i| stacks.get(i)) {
        p.spawn(Node { column_gap: Val::Px(6.0), ..default() }).with_children(|row| {
            let mut buttons = Vec::new();
            // (Rewards aren't sold.)
            if s.kind != ItemKind::Reward {
                buttons.push((ItemButton::SellOne, format!("Sell (§{})", s.each())));
                if s.count > 1 {
                    buttons.push((ItemButton::SellAll, format!("Sell All (§{})", s.worth)));
                }
            }
            if s.kind == ItemKind::Produce && !sim.age.is_little() {
                buttons.push((ItemButton::Eat, "Eat".to_string()));
            }
            if matches!(s.kind, ItemKind::Painting | ItemKind::Photo) {
                buttons.push((ItemButton::Hang, "Hang on a Wall".to_string()));
            }
            if matches!(s.kind, ItemKind::Reward | ItemKind::Object) {
                buttons.push((ItemButton::Hang, "Place on the Lot".to_string()));
            }
            for (b, label) in buttons {
                row.spawn((
                    Button,
                    b,
                    BlocksWorld,
                    Node { padding: UiRect::axes(Val::Px(10.0), Val::Px(4.0)), border_radius: BorderRadius::all(Val::Px(8.0)), ..default() },
                    BackgroundColor(BTN_NORMAL),
                ))
                .with_children(|b| {
                    b.spawn((text(label, 13.0, Color::WHITE), Pickable::IGNORE));
                });
            }
        });
    }
}

#[allow(clippy::type_complexity)]
fn inventory_buttons(
    mut commands: Commands,
    baked: Option<Res<crate::baked::Baked>>,
    tiles: Query<(&Interaction, &ItemTile), Changed<Interaction>>,
    mut buttons: Query<(&Interaction, &ItemButton, &mut BackgroundColor), Changed<Interaction>>,
    mut chosen: ResMut<Chosen>,
    mut sel: Query<(Entity, &Sim, &mut Inventory, &mut ActionQueue), With<Selected>>,
    mut household: Option<ResMut<Household>>,
    mut notes: ResMut<Notifications>,
    mut play: MessageWriter<crate::sound::PlaySound>,
    selected: Query<Entity, Changed<Selected>>,
    asked: Option<Res<DoItem>>,
    (mut fridge, away): (ResMut<crate::ingredients::Fridge>, Query<(), With<crate::visit::OnLot>>),
    mailboxes: Query<(Entity, &crate::interact::GameObject), Without<crate::visit::LotObject>>,
    mut pets: Query<(&crate::pets::Pet, &mut Inventory), Without<Sim>>,
) {
    // (A different Sim: nothing picked.)
    if !selected.is_empty() {
        chosen.clear();
    }
    if let Ok((_, _, inv, _)) = sel.single() { chosen.reconcile(inv); }
    for (i, t) in &tiles {
        if *i == Interaction::Pressed {
            if chosen.0 == Some(t.0) {
                chosen.clear();
            } else if let Ok((_, _, inv, _)) = sel.single() && let Some(stack) = inv.0.get(t.0) {
                chosen.select(t.0, stack);
            }
        }
    }
    // (Asked for from the stack's pie menu.)
    let from_pie = asked.map(|a| (a.0, Some((a.1, a.2.clone()))));
    if from_pie.is_some() {
        commands.remove_resource::<DoItem>();
    }
    let pressed: Vec<(ItemButton, Option<(Entity, Stack)>)> = buttons
        .iter_mut()
        .filter_map(|(i, b, mut bg)| {
            bg.0 = if *i == Interaction::Hovered { BTN_HOVER } else { BTN_NORMAL };
            (*i == Interaction::Pressed).then_some((*b, None))
        })
        .chain(from_pie)
        .collect();
    for (b, target) in &pressed {
        // (A cat's catch presented to someone, or dropped somewhere: one of it taken up in its
        // mouth, `petpresent`.)
        if let (ItemButton::PresentTo(_) | ItemButton::DropSomewhere, Some((owner, stack))) = (b, target)
            && let Ok((_, mut inv)) = pets.get_mut(*owner)
        {
            let Some(k) = inv.0.iter().position(|s| s.kind == stack.kind && s.key == stack.key && s.quality == stack.quality) else { continue };
            let Some(worth) = inv.take_one(k) else { continue };
            let one = Stack { count: 1, worth, ..stack.clone() };
            let to = if let ItemButton::PresentTo(to) = b { Some(*to) } else { None };
            commands.entity(*owner).insert(crate::petpresent::Presenting::new(to, one, false));
            continue;
        }
        // (A pet's catch handed to one of the family: all a pet's things are for.)
        if let (ItemButton::GiveTo(to), Some((owner, stack))) = (b, target)
            && let Ok((pet, mut inv)) = pets.get_mut(*owner)
        {
            let Some(k) = inv.0.iter().position(|s| s.kind == stack.kind && s.key == stack.key && s.quality == stack.quality) else { continue };
            let s = inv.0.remove(k);
            notes.push(format!("{} gave {}.", pet.name, if s.count > 1 { format!("{} × {}", s.count, s.name) } else { s.name.clone() }));
            let to = *to;
            commands.entity(to).queue_silenced(move |mut w: EntityWorldMut| {
                if w.get::<Inventory>().is_none() {
                    w.insert(Inventory::default());
                }
                if let Some(mut theirs) = w.get_mut::<Inventory>() {
                    theirs.put(s);
                }
            });
            continue;
        }
        let Ok((me, sim, mut inv, mut queue)) = sel.single_mut() else { continue };
        let k = match target {
            Some((owner, stack)) if *owner == me => inv.0.iter().position(|s| s.kind == stack.kind && s.key == stack.key && s.quality == stack.quality),
            Some(_) => None,
            None => chosen.0,
        };
        let Some(k) = k else { continue };
        let Some(s) = inv.0.get(k).cloned() else { continue };
        match b {
            ItemButton::SellOne | ItemButton::SellAll => {
                let n = if *b == ItemButton::SellAll { s.count } else { 1 };
                let mut got = 0;
                for _ in 0..n {
                    got += inv.take_one(k).unwrap_or(0);
                }
                if let Some(h) = household.as_mut() {
                    h.funds += got;
                }
                notes.push(format!("{} sold {} for §{got}.", sim.first, if n > 1 { format!("{n} × {}", s.name) } else { s.name.clone() }));
                play.write(crate::sound::PlaySound::ui("ui_object_sell"));
                chosen.reconcile(&inv);
            }
            ItemButton::Eat => {
                queue.push_player(Action::new(format!("Eat {}", s.name), ActionKind::EatItem { key: s.key.clone(), quality: s.quality }, false));
            }
            ItemButton::Read => {
                queue.push_player(Action::new("Read Medical Journal", ActionKind::ReadJournal, false));
            }
            ItemButton::Analyze(all) => {
                crate::spacerocks::start(&mut commands, me, sim, &mut queue, &s, *all);
            }
            // (A photograph's title: the game's box to type it in, `photos`.)
            ItemButton::NamePhoto => {
                crate::photos::ask_title(&mut commands, me, &s);
            }
            // (A camera's settings, and its photos: `photos`.)
            ItemButton::CameraSize(z) => {
                let (key, z) = (s.key.clone(), *z);
                commands.queue(move |w: &mut World| crate::photos::set_default(w, me, &key, Some(z), None));
            }
            ItemButton::CameraStyle(y) => {
                let (key, y) = (s.key.clone(), *y);
                commands.queue(move |w: &mut World| crate::photos::set_default(w, me, &key, None, Some(y)));
            }
            ItemButton::SellPhotos | ItemButton::ErasePhotos => {
                crate::photos::ask_photos(&mut commands, me, &inv.0, *b == ItemButton::SellPhotos);
            }
            // (A bottle of nectar opened for a glass: the bottle's gone, `nectar`.)
            ItemButton::Taste => {
                let Some(worth) = inv.take_one(k) else { continue };
                crate::nectar::taste(&mut commands, me, &mut queue, Stack { count: 1, worth, ..s.clone() }, sim);
                chosen.reconcile(&inv);
            }
            ItemButton::ToFridge => {
                if away.contains(me) {
                    notes.push(format!("{} isn't home to put the {} in the fridge.", sim.first, s.name));
                    continue;
                }
                inv.0.remove(k);
                let stock = fridge.0.get_or_insert_with(Vec::new);
                match stock.iter_mut().find(|x| x.kind == s.kind && x.key == s.key && x.quality == s.quality) {
                    Some(x) => {
                        x.count += s.count;
                        x.worth += s.worth;
                    }
                    None => stock.push(s.clone()),
                }
                notes.push(format!("{} put the {} in the fridge.", sim.first, if s.count > 1 { format!("{} × {}", s.count, s.name) } else { s.name.clone() }));
                chosen.reconcile(&inv);
            }
            ItemButton::Hang => {
                // Out of the inventory and up to the walls (or onto the lot), in Buy mode (back if
                // it isn't put down).
                let object = baked.as_ref().and_then(|b| match s.kind {
                    ItemKind::Reward | ItemKind::Object => b.0.catalog.iter().find(|c| c.instance_name == s.key).map(|c| (c.objd, None)),
                    ItemKind::Urn => b.0.catalog.iter().find(|c| c.instance_name == crate::urns::URNSTONE).map(|c| (c.objd, None)),
                    ItemKind::Photo => crate::photos::frame(&b.0, &s).map(|o| (o, None)),
                    _ => crate::paintings::object(&b.0.paintings, &s).map(|(o, d)| (o, Some(d))),
                });
                let Some((objd, design)) = object else { continue };
                let Some(each) = inv.take_one(k) else { continue };
                let item = Stack { count: 1, worth: each, ..s.clone() };
                commands.insert_resource(crate::buy::HoldRequest { objd, design, item, from: me });
                chosen.clear();
            }
            // (Off to the household's mailbox to post it: `rgmmail`.)
            ItemButton::Post(what, all) => {
                use crate::interact::{ObjectKind, Special};
                let mailbox = mailboxes.iter().find(|(_, o)| o.kind == ObjectKind::Mailbox).map(|(e, _)| e);
                let (Some(mailbox), false) = (mailbox, away.contains(me)) else {
                    notes.push(format!("{} isn't home to mail it off.", sim.first));
                    continue;
                };
                let def = crate::interact::interactions_for(ObjectKind::Mailbox).iter().position(|d| d.special == Special::PostAway).unwrap_or(0);
                let label = match what {
                    crate::rgmmail::Post::Smelt => "Get Smelted",
                    crate::rgmmail::Post::Mount => "Send Fish to Be Mounted",
                    crate::rgmmail::Post::Cut(_) => crate::rgmmail::GET_CUT,
                };
                commands.entity(me).insert(crate::rgmmail::ToPost { key: s.key.clone(), quality: s.quality, all: *all, what: *what });
                queue.push_player(Action::new(label, ActionKind::Object { target: mailbox, def }, false));
            }
            // (A pet's, never a Sim's.)
            ItemButton::PresentTo(_) | ItemButton::DropSomewhere => {}
            // (A pet rock out of the inventory: put down at their feet, and played with there or
            // left, `petstones`.)
            ItemButton::PlayStone | ItemButton::PutDownStone => {
                if away.contains(me) {
                    continue;
                }
                let Some(worth) = inv.take_one(k) else { continue };
                commands.entity(me).insert(crate::petstones::FromPocket { item: Stack { count: 1, worth, ..s.clone() }, play: *b == ItemButton::PlayStone });
                chosen.reconcile(&inv);
            }
            ItemButton::GiveTo(to) => {
                if *to == me {
                    continue;
                }
                let s = inv.0.remove(k);
                let to = *to;
                notes.push(format!("{} gave {}.", sim.first, if s.count > 1 { format!("{} × {}", s.count, s.name) } else { s.name.clone() }));
                commands.entity(to).queue_silenced(move |mut w: EntityWorldMut| {
                    if w.get::<Inventory>().is_none() {
                        w.insert(Inventory::default());
                    }
                    if let Some(mut theirs) = w.get_mut::<Inventory>() {
                        theirs.put(s);
                    }
                });
                chosen.reconcile(&inv);
            }
        }
    }
}

#[cfg(test)]
mod button_tests {
    use super::*;

    #[test]
    fn a_stack_given_joins_its_like() {
        let mut mine = Inventory::default();
        mine.add(ItemKind::Produce, "Tomato", "Tomato", 3, 10);
        mine.add(ItemKind::Produce, "Tomato", "Tomato", 3, 10);
        let mut theirs = Inventory::default();
        theirs.add(ItemKind::Produce, "Tomato", "Tomato", 3, 10);
        theirs.put(mine.0.remove(0));
        assert_eq!((theirs.0.len(), theirs.0[0].count, theirs.0[0].worth), (1, 3, 30));
        theirs.put(Stack { quality: 5, ..theirs.0[0].clone() });
        assert_eq!(theirs.0.len(), 2, "a finer one stacks apart");
    }

    #[test]
    fn selected_stack_follows_removals_and_never_switches_to_its_neighbor() {
        let mut inv = Inventory::default();
        inv.add(ItemKind::Produce, "Tomato", "Tomato", 3, 10);
        inv.add(ItemKind::Produce, "Apple", "Apple", 3, 20);
        inv.add(ItemKind::Produce, "Apple", "Perfect Apple", 9, 80);
        let mut chosen = Chosen::default();
        chosen.select(1, &inv.0[1]);
        inv.consume_produce("Tomato", 3);
        chosen.reconcile(&inv);
        assert_eq!(chosen.0, Some(0), "the selected apple moved to row zero");
        inv.consume_produce("Apple", 3);
        chosen.reconcile(&inv);
        assert_eq!(chosen.0, None, "the perfect apple must not silently replace the eaten normal apple");
        inv.add(ItemKind::Produce, "Apple", "Apple", 3, 20);
        chosen.reconcile(&inv);
        assert_eq!(chosen.0, None, "a later replacement must not revive stale selection");
    }

    #[test]
    fn eating_consumes_only_the_requested_produce_and_rejects_exhausted_requests() {
        let mut inv = Inventory::default();
        inv.add(ItemKind::Produce, "Tomato", "Normal Tomato", 3, 10);
        inv.add(ItemKind::Produce, "Tomato", "Perfect Tomato", 9, 40);
        inv.add(ItemKind::Find, "Tomato", "Unrelated item", 3, 100);
        assert!(inv.consume_produce("Tomato", 3));
        assert!(!inv.consume_produce("Tomato", 3), "a second queued snack cannot use an exhausted stack or unrelated item");
        assert_eq!(inv.0.len(), 2);
        assert_eq!(inv.0[0].quality, 9);
        assert_eq!(inv.0[0].worth, 40);
        assert_eq!(inv.0[1].kind, ItemKind::Find);
        assert!(inv.consume_produce("Tomato", 9));
        assert_eq!(inv.0.len(), 1);
    }

    #[test]
    fn holding_sell_one_sells_only_once_until_released_and_pressed_again() {
        let mut app = App::new();
        app.init_resource::<Chosen>()
            .init_resource::<Notifications>()
            .init_resource::<crate::ingredients::Fridge>()
            .add_message::<crate::sound::PlaySound>()
            .insert_resource(Household { name: "Test".into(), funds: 100, lot_index: 0, last_bill_day: 0, bills: Vec::new() })
            .add_systems(Update, inventory_buttons);
        let sim = crate::sim::random_sim(&mut rand::rng(), "Test", Some(false), crate::sim::Age::Adult);
        let mut inv = Inventory::default();
        for _ in 0..3 { inv.add(ItemKind::Produce, "Tomato", "Tomato", 3, 10); }
        let me = app.world_mut().spawn((sim, Selected, inv, ActionQueue::default())).id();
        app.update();
        let stack = app.world().get::<Inventory>(me).unwrap().0[0].clone();
        app.world_mut().resource_mut::<Chosen>().select(0, &stack);
        let button = app.world_mut().spawn((Interaction::Pressed, ItemButton::SellOne, BackgroundColor(BTN_NORMAL))).id();
        app.update();
        for _ in 0..5 { app.update(); }
        assert_eq!(app.world().get::<Inventory>(me).unwrap().0[0].count, 2);
        assert_eq!(app.world().resource::<Household>().funds, 110);
        assert_eq!(app.world().resource::<Notifications>().0.len(), 1);
        *app.world_mut().get_mut::<Interaction>(button).unwrap() = Interaction::Hovered;
        app.update();
        *app.world_mut().get_mut::<Interaction>(button).unwrap() = Interaction::Pressed;
        app.update();
        assert_eq!(app.world().get::<Inventory>(me).unwrap().0[0].count, 1);
        assert_eq!(app.world().resource::<Household>().funds, 120);
        // A pie command keeps its original target even if another stack is selected.
        app.world_mut().get_mut::<Inventory>(me).unwrap().add(ItemKind::Produce, "Apple", "Apple", 3, 25);
        let apple = app.world().get::<Inventory>(me).unwrap().0[1].clone();
        app.world_mut().resource_mut::<Chosen>().select(1, &apple);
        app.world_mut().insert_resource(DoItem(ItemButton::SellOne, me, stack));
        app.update();
        let inv = app.world().get::<Inventory>(me).unwrap();
        assert_eq!(inv.0.len(), 1);
        assert_eq!(inv.0[0].key, "Apple");
        assert_eq!(app.world().resource::<Household>().funds, 130);
        assert_eq!(app.world().resource::<Chosen>().0, Some(0));
        let other_sim = app.world_mut().spawn_empty().id();
        app.world_mut().insert_resource(DoItem(ItemButton::SellAll, other_sim, apple));
        app.update();
        assert_eq!(app.world().get::<Inventory>(me).unwrap().0.len(), 1, "another Sim's stale menu must not sell the selected Sim's items");
        assert_eq!(app.world().resource::<Household>().funds, 130);
    }
}

/// Finds held in the old household-wide collection go to a household member's inventory.
fn migrate_held(
    mut commands: Commands,
    mut collection: ResMut<crate::collecting::Collection>,
    members: Query<Entity, With<HouseholdMember>>,
    selected: Query<Entity, (With<HouseholdMember>, With<Selected>)>,
    ui: Option<Res<crate::icons::GameUi>>,
) {
    if collection.held.is_empty() {
        return;
    }
    let (Some(who), Some(ui)) = (selected.iter().next().or_else(|| members.iter().next()), ui) else { return };
    for (key, (n, worth)) in std::mem::take(&mut collection.held) {
        let Some(c) = ui.data.collectibles.iter().find(|c| c.key == key) else { continue };
        let kind = match c.kind {
            s3bake::gamedata::CollectKind::Fish => ItemKind::Fish,
            s3bake::gamedata::CollectKind::Butterfly | s3bake::gamedata::CollectKind::Beetle => ItemKind::Insect,
            _ => ItemKind::Find,
        };
        let each = worth / n.max(1) as i64;
        give(&mut commands, who, kind, key, c.name.clone(), 0, each, n);
    }
}
