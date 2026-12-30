mod aging;
mod anim;
mod appliances;
mod autotest;
mod baked;
mod bait;
mod klepto;
mod ambrosia;
mod seatedtalk;
mod novels;
mod chatonline;
mod shop;
mod balloons;
mod build;
mod buildhud;
mod buildcatalog;
mod buildobjects;
mod covering;
mod burglar;
mod building;
mod buy;
mod buyhistory;
mod camera;
mod careers;
mod cas;
mod cascolour;
mod clock;
mod collecting;
mod data;
mod death;
mod home;
mod icons;
mod ingredients;
mod gardening;
mod fire;
mod ghosts;
mod water;
mod services;
mod fireplace;
mod fishbowl;
mod effects;
mod swim;
mod dates;
mod hud;
mod hudpanels;
mod interact;
mod inventory;
mod life;
mod little;
mod carry;
mod nausea;
mod dropins;
mod schoolfriends;
mod crowding;
mod frontdoor;
mod guests;
mod lessons;
mod repoman;
mod storymoves;
mod stress;
mod loading;
mod layout;
mod livehud;
mod lookat;
mod mail;
mod maptags;
mod mapfilter;
mod coupons;
mod realestate;
mod estatedialog;
mod sabotage;
mod careerrewards;
mod careermetrics;
mod celebrity;
mod collections;
mod basins;
mod dreamfns;
mod dreams;
mod meals;
mod menu;
mod music;
mod nav;
mod objects;
mod opportunities;
mod options;
mod piemenu;
mod buyhud;
mod infopanels;
mod mainmenu;
mod loadscreen;
mod savepics;
mod gamepopup;
mod optionsdialog;
mod gamedialogs;
mod gamenames;
mod grime;
mod dressing;
mod puddles;
mod idles;
mod faces;
mod privacy;
mod decor;
mod disturb;
mod traitmoods;
mod conversation;
mod laundry;
mod reactions;
mod jobpaper;
mod caslook;
mod cashair;
mod casclothing;
mod caschar;
mod casface;
mod casbodyhair;
mod casbrows;
mod casfamily;
mod casstyle;
mod casgenetics;
mod colljournal;
mod familytree;
mod traitpicker;
mod skilljournal;
mod playflow;
mod edittownui;
mod familyinv;
mod popupmenu;
mod portraits;
mod casportraits;
mod props;
mod midlife;
mod household;
mod journal;
mod jog;
mod doorbell;
mod edittown;
mod style;
mod objanim;
mod planner;
mod premade;
mod rabbitholes;
mod relations;
mod roads;
mod save;
mod sim;
mod simpanel;
mod sound;
mod surroundings;
mod simbody;
mod sky;
mod social;
mod topics;
mod tvchannels;
mod jealousy;
mod parties;
mod partypicker;
mod homes;
mod calls;
mod classes;
mod learning;
mod venues;
mod skillbooks;
mod tips;
mod instruments;
mod serenade;
mod daydream;
mod hotdrinks;
mod highchair;
mod lights;
mod careerholes;
mod cheats;
mod rgmmail;
mod surfaces;
mod traitacts;
mod potty;
mod doorlocks;
mod curfew;
mod holidays;
mod terrain;
mod thumbs;
mod town;
mod traffic;
mod visit;
mod wishes;
mod dialog;
mod lifetime;
mod writing;
mod story;
mod chess;
mod blink;
mod world;
mod speedtrees;
mod upgrades;
mod family;
mod terrain_paint;
mod paintings;
mod weather;
mod weather_fx;
mod seasonal;
mod petbath;
mod petcompany;
mod petneeds;
mod pets;
mod horsejumps;
mod equestrian;
mod horsemarket;
mod blocks;
mod petaging;
mod bicycles;
mod petcontrol;
mod petlitters;
mod pethunting;
mod petmoods;
mod hitching;
mod toycrate;
mod walldancer;
mod petcarry;
mod petlap;
mod horsetreats;
mod hopscotch;
mod trainingposts;
mod springriders;
mod seesaw;
mod costumes;
mod strollers;
mod playground;
mod treehouse;
mod petpresent;
mod petstones;
mod ornaments;
mod martialarts;
mod boardbreaker;
mod gnometricks;
mod chinup;
mod snakecharm;
mod nectar;
mod photos;
mod photosubjects;
mod forums;
mod dishwasher;
mod playtag;
mod cityhall;
mod spacerocks;
mod careercelebs;
mod firewatch;
mod urns;
mod alarms;
mod fights;
mod protests;
mod petgarden;
mod pettoys;
mod pettraits;
mod cap;
mod buildterrain;
mod buildcats;
mod pondtool;
mod terrarium;
mod blueprints;
mod riding;
mod dogtricks;
mod planlook;
mod mirrorlook;
mod mirrors;
mod neurotic;
mod toilets;
mod timeoff;
mod charity;
mod bedowners;
mod dollhouse;
mod trashcans;
mod meetups;
mod telescope;
mod groups;
mod moveout;
mod movedialog;
mod servicesdialog;
mod computertraits;
mod pranks;
mod supernatural;

use bevy::prelude::*;
use bevy::window::WindowResolution;

#[derive(States, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum AppState {
    #[default]
    MainMenu,
    CreateHousehold,
    Loading,
    InGame,
}

/// What the player is doing while in a world.
#[derive(SubStates, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[source(AppState = AppState::InGame)]
pub enum PlayMode {
    #[default]
    ChooseLot,
    Live,
}

/// The window's size (`SIMS3_WINDOW=<width>x<height>`: another, for comparing frame rates).
fn window_size() -> WindowResolution {
    let asked = std::env::var("SIMS3_WINDOW").ok().and_then(|v| v.split_once('x').and_then(|(w, h)| Some((w.trim().parse().ok()?, h.trim().parse().ok()?))));
    let (w, h): (u32, u32) = asked.unwrap_or((1600, 900));
    WindowResolution::new(w.max(320), h.max(180))
}

fn main() {
    if let Some(g) = s3bake::load_gamedata(&s3bake::default_root()) {
        careers::install_tracks(&g);
    }
    if let Ok(p) = s3bake::read_value::<s3bake::gamedata::FacePresets>(&s3bake::default_root().global_dir().join("face_presets.bin")) {
        simbody::install_face_presets(p);
    }
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "The Sims 3 — Bevy Edition".into(),
                resolution: window_size(),
                // (SIMS3_PRESENT=novsync|mailbox|fifo: how frames are shown.)
                present_mode: match std::env::var("SIMS3_PRESENT").as_deref() {
                    Ok("novsync") => bevy::window::PresentMode::AutoNoVsync,
                    Ok("mailbox") => bevy::window::PresentMode::Mailbox,
                    Ok("fifo") => bevy::window::PresentMode::Fifo,
                    _ => bevy::window::PresentMode::AutoVsync,
                },
                ..default()
            }),
            ..default()
        }))
        .init_state::<AppState>()
        .add_sub_state::<PlayMode>()
        .init_resource::<objects::ObjectAssets>()
        .init_resource::<objects::Ahead>()
        .add_systems(Update, objects::take_in_ahead.run_if(in_state(AppState::InGame)))
        .insert_resource(ClearColor(Color::srgb(0.53, 0.70, 0.90)))
        .add_plugins((
            data::DataPlugin,
            menu::MenuPlugin,
            loading::LoadingPlugin,
            terrain::TerrainPlugin,
            camera::CameraPlugin,
            autotest::AutoTestPlugin,
        ))
        .add_plugins((
            clock::ClockPlugin,
            sim::SimPlugin,
            nav::NavPlugin,
            interact::InteractPlugin,
            hud::HudPlugin,
            home::HomePlugin,
            buy::BuyPlugin,
            world::WorldPlugin,
            speedtrees::SpeedTreesPlugin,
            anim::AnimPlugin,
            simbody::SimBodyPlugin,
            roads::RoadPlugin,
            building::BuildingPlugin,
            music::MusicPlugin,
            town::TownPlugin,
        ))
        .add_plugins((life::LifePlugin, careers::CareersPlugin, save::SavePlugin, wishes::WishesPlugin, rabbitholes::RabbitHolePlugin, cas::CasPlugin, sound::SoundPlugin, premade::PremadePlugin, aging::AgingPlugin, little::LittlePlugin))
        .add_plugins((options::OptionsPlugin, icons::IconsPlugin, balloons::BalloonsPlugin, portraits::PortraitsPlugin, relations::RelationsPlugin, props::PropsPlugin, meals::MealsPlugin, death::DeathPlugin, mail::MailPlugin, sky::SkyPlugin, (maptags::MapTagsPlugin, mapfilter::MapFilterPlugin, coupons::CouponsPlugin, realestate::RealEstatePlugin, estatedialog::EstateDialogPlugin, sabotage::SabotagePlugin, careerrewards::CareerRewardsPlugin, careermetrics::CareerMetricsPlugin, dreams::DreamsPlugin, basins::BasinsPlugin), opportunities::OpportunitiesPlugin, gardening::GardeningPlugin, build::BuildPlugin, visit::VisitPlugin))
        .add_plugins((collecting::CollectingPlugin, traffic::TrafficPlugin, fire::FirePlugin, burglar::BurglarPlugin, simpanel::SimPanelPlugin, ghosts::GhostsPlugin, water::WaterPlugin, services::ServicesPlugin, fireplace::FireplacePlugin, effects::EffectsPlugin, swim::SwimPlugin, dates::DatesPlugin, dialog::DialogPlugin, lifetime::LifetimePlugin))
        .add_plugins((writing::WritingPlugin, story::StoryPlugin, chess::ChessPlugin, blink::BlinkPlugin, inventory::InventoryPlugin, thumbs::ThumbsPlugin, appliances::AppliancesPlugin, surroundings::SurroundingsPlugin, planner::PlannerPlugin, fishbowl::FishBowlPlugin, lookat::LookAtPlugin, upgrades::UpgradesPlugin, family::FamilyPlugin, terrain_paint::TerrainPaintPlugin, paintings::PaintingsPlugin))
        .add_plugins((midlife::MidLifePlugin, objanim::ObjectAnimPlugin, household::HouseholdPlugin, journal::JournalPlugin, jog::JogPlugin, doorbell::DoorbellPlugin, edittown::EditTownPlugin, style::StylePlugin, weather::WeatherPlugin, seasonal::SeasonalPlugin, pets::PetsPlugin, petneeds::PetNeedsPlugin, supernatural::SupernaturalPlugin, planlook::PlanLookPlugin, mirrorlook::MirrorLookPlugin))
        .add_plugins((mirrors::MirrorsPlugin, groups::GroupsPlugin, computertraits::ComputerTraitsPlugin, pranks::PranksPlugin, neurotic::NeuroticPlugin, toilets::ToiletsPlugin, timeoff::TimeOffPlugin, charity::CharityPlugin, bedowners::BedOwnersPlugin, dollhouse::DollhousePlugin, trashcans::TrashcansPlugin, meetups::MeetupsPlugin, telescope::TelescopePlugin))
        .add_plugins((layout::LayoutPlugin, livehud::LiveHudPlugin, hudpanels::HudPanelsPlugin, piemenu::PieMenuPlugin, buyhud::BuyHudPlugin, infopanels::InfoPanelsPlugin, buildhud::BuildHudPlugin, popupmenu::PopupMenuPlugin, mainmenu::MainMenuPlugin, loadscreen::LoadScreenPlugin, savepics::SavePicsPlugin, gamepopup::GamePopupPlugin, optionsdialog::OptionsDialogPlugin, gamedialogs::GameDialogsPlugin, (caslook::CasLookPlugin, cashair::CasHairPlugin, casclothing::CasClothingPlugin, caschar::CasCharPlugin, casface::CasFacePlugin, casfamily::CasFamilyPlugin, casstyle::CasStylePlugin, skilljournal::SkillJournalPlugin, (casgenetics::CasGeneticsPlugin, casportraits::CasPortraitsPlugin, casbrows::CasBrowsPlugin, casbodyhair::CasBodyHairPlugin, cap::CapPlugin), colljournal::CollJournalPlugin, familytree::FamilyTreePlugin, playflow::PlayFlowPlugin, edittownui::EditTownUiPlugin, familyinv::FamilyInventoryPlugin, (buildobjects::BuildObjectsPlugin, buildterrain::BuildTerrainPlugin, buildcats::BuildCatsPlugin, pondtool::PondToolPlugin, terrarium::TerrariumPlugin, blueprints::BlueprintsPlugin, riding::RidingPlugin, dogtricks::DogTricksPlugin))))
        .add_plugins((jobpaper::JobPaperPlugin, celebrity::CelebrityPlugin, collections::CollectionsPlugin, petcompany::PetCompanyPlugin, petbath::PetBathPlugin, horsejumps::HorseJumpsPlugin, equestrian::EquestrianPlugin, horsemarket::HorseMarketPlugin, blocks::BlocksPlugin, petaging::PetAgingPlugin, bicycles::BicyclesPlugin, petcontrol::PetControlPlugin, petlitters::PetLittersPlugin, pethunting::PetHuntingPlugin, petmoods::PetMoodsPlugin)).add_plugins((hitching::HitchingPlugin, toycrate::ToyCratePlugin, walldancer::WallDancerPlugin, petcarry::PetCarryPlugin, petlap::PetLapPlugin, horsetreats::HorseTreatsPlugin, petgarden::PetGardenPlugin, hopscotch::HopscotchPlugin, trainingposts::TrainingPostsPlugin, springriders::SpringRidersPlugin, seesaw::SeesawPlugin, costumes::CostumesPlugin, strollers::StrollersPlugin, playground::PlaygroundPlugin, treehouse::TreehousePlugin)).add_plugins((petpresent::PetPresentPlugin, petstones::PetStonesPlugin, ornaments::OrnamentsPlugin, martialarts::MartialArtsPlugin, boardbreaker::BoardBreakerPlugin, gnometricks::GnomeTricksPlugin, chinup::ChinUpPlugin, snakecharm::SnakeCharmPlugin, nectar::NectarPlugin, photos::PhotosPlugin, forums::ForumsPlugin, dishwasher::DishwasherPlugin, playtag::PlayTagPlugin, cityhall::CityHallPlugin, (spacerocks::SpaceRocksPlugin, careercelebs::CareerCelebsPlugin, firewatch::FireWatchPlugin, urns::UrnsPlugin, protests::ProtestsPlugin, alarms::AlarmsPlugin)))
        .add_plugins((carry::CarryPlugin, nausea::NauseaPlugin, dropins::DropInsPlugin, schoolfriends::SchoolFriendsPlugin, crowding::CrowdingPlugin, frontdoor::FrontDoorPlugin, repoman::RepomanPlugin, lessons::LessonsPlugin, stress::StressPlugin, cascolour::CasColourPlugin, movedialog::MoveDialogPlugin, servicesdialog::ServicesDialogPlugin))
        .add_plugins((grime::GrimePlugin, dressing::DressingPlugin, puddles::PuddlesPlugin, idles::IdlesPlugin, faces::FacesPlugin, reactions::ReactionsPlugin, laundry::LaundryPlugin, privacy::PrivacyPlugin, topics::TopicsPlugin, holidays::HolidaysPlugin, (decor::DecorPlugin, disturb::DisturbPlugin, traitmoods::TraitMoodsPlugin), tvchannels::TvChannelsPlugin, jealousy::JealousyPlugin, parties::PartiesPlugin))
        .add_plugins((homes::HomesPlugin, calls::CallsPlugin, classes::ClassesPlugin, learning::LearningPlugin, venues::VenuesPlugin, skillbooks::SkillBooksPlugin, tips::TipsPlugin, traitacts::TraitActsPlugin, potty::PottyPlugin, doorlocks::DoorLocksPlugin, curfew::CurfewPlugin, klepto::KleptoPlugin, shop::ShopPlugin, ambrosia::AmbrosiaPlugin, seatedtalk::SeatedTalkPlugin))
        .add_plugins((novels::NovelsPlugin, chatonline::ChatOnlinePlugin, instruments::InstrumentsPlugin, serenade::SerenadePlugin, daydream::DaydreamPlugin, hotdrinks::HotDrinksPlugin, highchair::HighChairPlugin, lights::LightsPlugin, careerholes::CareerHolesPlugin, cheats::CheatsPlugin, rgmmail::RgmMailPlugin))
        .add_systems(OnEnter(PlayMode::Live), home::move_in)
        .add_systems(Startup, load_ui_font)
        .run();
}

/// Uses a system UI font with full Unicode punctuation (§, —, ·) when available.
pub(crate) fn load_ui_font(mut fonts: ResMut<Assets<Font>>) {
    for path in ["C:/Windows/Fonts/segoeui.ttf", "C:/Windows/Fonts/arial.ttf"] {
        if let Ok(bytes) = std::fs::read(path) {
            let _ = fonts.insert(&Handle::<Font>::default(), Font::from_bytes(bytes));
            break;
        }
    }
}
