//! The game's sounds: the clips' sound cues (object sounds, Simlish voices, footsteps), UI
//! clicks, stings, ambience, mode music and the radio stations. Samples are converted once:
//! EALayer3 is rewrapped losslessly as MP3, a format the game's audio decoder plays directly;
//! EA-XAS is kept as it is (a quarter the size of the samples decoded) and decoded to 16-bit WAV
//! as it's first played ([`playable`]). `sounds.bin` maps each sound name to its variants.

use std::collections::{HashMap, HashSet};

use s3formats::audio::{self, SoundProps};
use s3pkg::PackageSet;
use serde::{Deserialize, Serialize};

use crate::bake::{BakeRoot, Progress, par_map};
use crate::pack::{PackReader, PackWriter, write_value};

pub const SOUNDS_VERSION: u32 = 34;

/// Sample file formats in `sounds.pack`.
pub const FORMAT_MP3: u8 = 0;
pub const FORMAT_WAV: u8 = 1;
/// EA-XAS as the game has it: its header's length (u32), the header, then its stream if apart.
pub const FORMAT_XAS: u8 = 2;

/// A sample from `sounds.pack` as a file the audio decoder plays.
pub fn playable(format: u8, bytes: Vec<u8>) -> Option<Vec<u8>> {
    if format != FORMAT_XAS {
        return Some(bytes);
    }
    let n = u32::from_le_bytes(bytes.get(..4)?.try_into().ok()?) as usize;
    let head = bytes.get(4..4 + n)?;
    let snr = audio::Snr::parse(head)?;
    let body = if snr.kind == 0 { head.get(snr.header_len..)? } else { bytes.get(4 + n..)? };
    let pcm = audio::decode_xas(&snr, &audio::blocks(body));
    Some(audio::wav(&pcm, snr.channels as u16, snr.sample_rate))
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct SoundDef {
    /// Variants (sample instance ids in `sounds.pack`); one is picked at random.
    pub samples: Vec<u64>,
    /// Linear gain.
    pub gain: f32,
    /// Full volume within `min_distance`, silent beyond `max_distance` (metres; 0 = not 3D).
    pub min_distance: f32,
    pub max_distance: f32,
    pub looping: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct SampleInfo {
    pub format: u8,
    pub channels: u8,
    pub sample_rate: u32,
    pub duration: f32,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct SoundBank {
    pub version: u32,
    /// By FNV-64 of the lowercased sound name.
    pub sounds: HashMap<u64, SoundDef>,
    pub samples: HashMap<u64, SampleInfo>,
}

impl SoundBank {
    pub fn get(&self, name: &str) -> Option<&SoundDef> {
        self.sounds.get(&s3pkg::fnv64(name)).filter(|d| !d.samples.is_empty())
    }
}

/// Adult voices (female/male, three pitches) and children's, appended to `vo_` cues.
pub const ADULT_VOICES: [&str; 6] = ["fa", "fb", "fc", "ma", "mb", "mc"];
pub const CHILD_VOICES: [&str; 3] = ["ca", "cb", "cc"];
/// Footstep surfaces and shoes (`foot_step_<surface>_<shoe>`).
pub const SURFACES: [&str; 8] = ["wood", "cpet", "lino", "marble", "cment", "grass", "gravel", "dirt"];
pub const SHOES: [&str; 5] = ["rub", "bare", "leath", "heel", "sand"];
/// Seat materials (`sit_sofa_scoot_<material>`).
pub const SEATS: [&str; 4] = ["cloth", "leath", "wood", "cment"];

/// Sounds the game plays outside animations.
pub const EXTRA_SOUNDS: &[&str] = &[
    // A pet rock dropped and broken.
    "sting_pet_stone_sad",
    // A board breaker's boards: a miss's thud, a break's crack (by the stack), a space rock's.
    "bbreaker_fail_foam",
    "bbreaker_fail_balsa",
    "bbreaker_fail_oak",
    "bbreaker_fail_stonea",
    "bbreaker_fail_stoneb",
    "fx_bbreaker_break_foam_a",
    "fx_bbreaker_break_foam_b",
    "fx_bbreaker_break_foam_c",
    "fx_bbreaker_break_foam_d",
    "fx_bbreaker_break_balsa_a",
    "fx_bbreaker_break_balsa_b",
    "fx_bbreaker_break_balsa_c",
    "fx_bbreaker_break_balsa_d",
    "fx_bbreaker_break_oak_a",
    "fx_bbreaker_break_oak_b",
    "fx_bbreaker_break_oak_c",
    "fx_bbreaker_break_oak_d",
    "fx_bbreaker_break_stone_a",
    "fx_bbreaker_break_stone_b",
    "fx_bbreaker_break_stone_c",
    "fx_bbreaker_break_stone_d",
    "fx_bbreaker_break_stone",
    // A snake charmer's pungi tunes (the middling and the expert's), and the snake rising.
    "snake_pungi_med_lp",
    "snake_pungi_exp_lp",
    "snake_vox_trans_appear",
    // A burglar come, and the burglar and smoke alarms going off (their effects' sounds).
    "sting_burglar_arrive",
    "fx_burglar_alarm",
    "fx_fire_alarm",
    "fx_fire_alarm01",
    // A nectar maker pressing its fruit.
    "nectar_maker_proc_lp",
    // A photo taken: a phone's, and a camera's (cheap, middling, expensive).
    "ui_camera_photo",
    "ui_photo_take_chp",
    "ui_photo_take_med",
    "ui_photo_take_exp",
    // A camera's size and mode changed, and a spoilt shot's sting.
    "ui_photo_size",
    "ui_photo_type",
    "ui_photo_sting_bad",
    // A photography collection completed.
    "sting_obj_collect_piece_final",
    // The cell phone's ringtones (the game's `Ringtones` table's sounds, as heard by the player).
    "phone_ring_normal_ui",
    "phone_ring_celb_ui",
    "phone_ring_celc_ui",
    "phone_ring_celd_ui",
    "phone_ring_cele_ui",
    // Play Tag: the laugh as they run (a grown-up's, a child's).
    "vo_playtag_runA",
    "vo_playtag_runC",
    // A dishwasher running and done, and a silent one's.
    "dwasher_running_lp_chp",
    "dwasher_running_lp_exp",
    "dwasher_done_chp",
    "dwasher_done_exp",
    // A treehouse's pretend games about it (`PlayPretendSoundLoopName`, `...PListName`).
    "thouse_pretend_castle_loop",
    "thouse_pretend_castle_plist",
    "thouse_pretend_pirates_loop",
    "thouse_pretend_pirates_plist",
    "thouse_pretend_space_loop",
    "thouse_pretend_space_plist",
    // A shower's water, and singing in it (the shower's script starts them).
    "shower_running_lp",
    "vo_shower_singA",
    "vo_shower_singC",
    // Interface.
    "ui_piemenu_primary",
    "ui_primary_button",
    "ui_button_fw",
    "ui_button_ffw",
    "ui_button_zoom_in",
    "ui_button_zoom_out",
    "ui_object_plop",
    "ui_build_flooring_plop",
    "ui_build_wallcovering_plop",
    "ui_build_design_tool_open",
    "ui_build_wall_mdown",
    "ui_build_wall_mup",
    "ui_build_walldelete_section",
    "ui_build_delete_tool_mdown",
    "ui_build_door_plop",
    "ui_build_flooring_mdown",
    "ui_build_flooring_section",
    "ui_build_stair_plop",
    "ui_build_roof_mup",
    "ui_object_sell",
    "ui_cart_add_to",
    "ui_text_notification_open",
    "ui_text_notification_close",
    "ui_hud_panel_open",
    "ui_hud_panel_close",
    "ui_hardwindow_open",
    "ui_hardwindow_close",
    "ui_cas_trait_add",
    "ui_cas_exit",
    "ui_cas_save_success",
    "ui_cas_randomizesub_mup",
    "ui_dream_open",
    "ui_dream_deny",
    "ui_page_turn",
    "ui_style_plop",
    // Stings.
    "sting_career_positive",
    "sting_career_grade_hi",
    "sting_career_grade_lo",
    "sting_career_fail",
    "sting_career_max",
    "sting_job_completion",
    "sting_promise_satisfy",
    "sting_make_wish",
    "sting_lifetime_wish_success",
    "sting_lifetime_achievement",
    "sting_life_great",
    "sting_life_sucks",
    "sting_death",
    "sting_agetrans_b_p",
    "sting_agetrans_p_c",
    "sting_agetrans_c_t",
    "sting_agetrans_t_h",
    "sting_agetrans_h_a",
    "sting_agetrans_a_e",
    "sting_baby_conception",
    "sting_propose",
    "sting_wedding_cake",
    "sting_wedding_anniversary",
    "sting_good_event",
    "sting_bad_event",
    "sting_neutral_event",
    "sting_sm_good_event",
    "sting_sm_bad_event",
    "sting_generic_great",
    "sting_generic_tragic",
    "sting_motive_failure",
    "sting_opp_presented",
    "sting_school_level_up",
    "sting_new_profession",
    "sting_retirement",
    "sting_give_gift_accept",
    "sting_loveletter_accept",
    "sting_masterpiece",
    // Ambience.
    "amb_birds_allday",
    "amb_birds_midday",
    "amb_birds_dusk",
    "amb_world_bird_day",
    "amb_insects_nite",
    "amb_owl_nite",
    "amb_dogs_day",
    "amb_dogs_nite",
    "amb_birds_ocean",
    "amb_ocean_oneshot",
    // The seasons' ambience.
    "amb_summer_birds_morn",
    "amb_summer_birds_midday",
    "amb_summer_birds_dusk",
    "amb_summer_insects_night",
    "amb_fall_birds_morn",
    "amb_fall_birds_midday",
    "amb_fall_birds_dusk",
    "amb_fall_owl_night",
    "amb_winter_birds_morn",
    "amb_winter_birds_midday",
    "amb_winter_birds_dusk",
    "amb_winter_owl_night",
    "amb_spring_birds_morn",
    "amb_spring_birds_midday",
    "amb_spring_birds_dusk",
    "amb_spring_insects_night",
    // Weather.
    "rain_light_lp",
    "rain_medium_lp",
    "rain_heavy_lp",
    "snow_light_lp",
    "snow_medium_lp",
    "snow_heavy_lp",
    "hail_lp",
    "wind_light_lp",
    "wind_medium_lp",
    "wind_heavy_lp",
    "thunder_near",
    "thunder_medium",
    "thunder_far",
    "fx_lightning_strike",
    // Phone.
    "phone_ring_cela",
    "phone_ring_cela_ui",
    "phone_dial_onehand",
    "phone_make_call",
    "phone_talk_chat_hia",
    "phone_talk_chat_tota",
    // Music for game modes.
    "music_theme",
    "music_load",
    "music_mode_buy",
    "music_mode_build",
    "music_mode_cas",
    "music_mode_map",
    "music_mode_edit_town",
    // Machines running, fires burning (their scripts' `ObjectSound`s).
    "washer_running_loop_chp",
    "washer_running_loop_exp",
    "washer_buzzer_chp",
    "washer_buzzer_exp",
    "dryer_running_loop_chp",
    "dryer_running_loop_exp",
    "dryer_buzzer_chp",
    "dryer_buzzer_exp",
    "comp_run_cheap_lp",
    "comp_run_exp_lp",
    "comp_ltop_run_lp",
    "fireplace_fire_small_lp",
    "fireplace_fire_large_lp",
    // (A game of hopscotch won.)
    "sting_hopscotch_win",
    // (Spring riders' tunes while they're ridden.)
    "pground_loop_rocket",
    "pground_loop_pirate",
    "pground_loop_seahorse",
    "pground_loop_bumblebee",
    "pground_loop_future_car",
    "pground_loop_future_bike",
    // Named by the game's scripts for what's done here (stings, the interface's sounds, the
    // equestrian competitions', Create a Sim's voice lines, fountains' and fountain jets' water).
    "fountain_run_asia_lp",
    "fountain_run_francea_lp",
    "fountain_run_franceb_lp",
    "fx_fountain_aztec_lp",
    "fx_fountain_future_lp",
    "fx_fountain_lounge_lp",
    "fx_fountain_science_loop",
    "rhole_eques_comp_start",
    "sting_agetrans_adult_cat_to_elder_cat",
    "sting_agetrans_adult_horse_to_elder_horse",
    "sting_agetrans_adult_ldog_to_elder_ldog",
    "sting_agetrans_adult_sdog_to_elder_sdog",
    "sting_agetrans_foal_to_adult_horse",
    "sting_agetrans_kitten_to_adult_cat",
    "sting_agetrans_puppy_to_adult_dog",
    "sting_dream_fullfill",
    "sting_eques_poor_finish",
    "sting_eques_standard_finish",
    "sting_eques_victory_finish",
    "sting_holiday_fall",
    "sting_holiday_spring",
    "sting_holiday_summer",
    "sting_holiday_winter",
    "sting_new_profession",
    "sting_pet_adopt",
    "sting_pet_baby_born",
    "sting_pet_pregnant",
    "sting_repoman_arrive",
    "sting_snow_day",
    "sting_winter_holiday_bonus",
    "ui_build_deck_section",
    "ui_build_pool_mdown",
    "ui_build_pool_mup",
    "ui_build_rail_plop",
    "ui_cas_trait_remove",
    "ui_object_buy",
    "ui_panel_shift",
    "ui_queue",
    "ui_secondary_button",
    "ui_tertiary_button",
    "vo_cas_flavor_checkaA",
    "vo_cas_flavor_checkbA",
    "vo_cas_flavor_greetA",
    "vo_cas_trait_artA",
    "vo_cas_trait_compA",
    "vo_cas_trait_famA",
    "vo_cas_trait_friendlyA",
    "vo_cas_trait_goodA",
    "vo_cas_trait_hydroA",
    "vo_cas_trait_impA",
    "vo_cas_trait_kisserA",
    "vo_cas_trait_lsleepA",
    "vo_cas_trait_luckyA",
    "vo_cas_trait_moochA",
    "vo_cas_trait_schmA",
    "vo_cas_trait_tphobeA",
    "vo_cas_trait_unflirtyA",
    "vo_cas_trait_unluckyA",
    "vo_cas_trait_vegA",
    "vo_cas_trait_workA",
    "vo_shower_singA",
    "vo_shower_singC",
    "fountainjet2tierlg",
    "fountainjet2tiermed",
    "fountainjet2tiersm",
    "fountainjetspreadlg",
    "fountainjetspreadmed",
    "fountainjetspreadsm",
    "fountainjetuplg",
    "fountainjetupmed",
    "fountainjetupsm",
    "fountainjetanglelg",
    "fountainjetanglemed",
    "fountainjetanglesm",
];

/// Radio stations (each a playlist of songs).
pub const STATIONS: &[&str] = &[
    "stereo_pop",
    "stereo_rock",
    "stereo_classical",
    "stereo_country",
    "stereo_kids",
    "stereo_latin",
    "stereo_electronica",
    "stereo_hiphop",
    "stereo_indie",
    "stereo_rnb",
    "stereo_rap",
    "stereo_soul",
    "stereo_disco",
    "stereo_darkwave",
    "stereo_geekrock",
    "stereo_songwriter",
    "stereo_roots",
    "stereo_rockabilly",
    "stereo_islandlife",
    "stereo_beachparty",
    "stereo_future",
    "stereo_horror",
    "stereo_superhero",
    "stereo_china",
    "stereo_egypt",
    "stereo_france",
];

/// The instruments' music, as the game's `BandInstrument` plays it: practising, a loop for each
/// skill level (`guitar_playa_group` to `guitar_playk_group`: `GetLoopForSkillLevel`); performed,
/// the compositions learned from level six (`guitar_playga`... `guitar_playkc`) and the master
/// tracks (`guitar_mastera`...). By each instrument's `GetLoopForSkillLevelPrefix`.
pub const INSTRUMENTS: [&str; 5] = ["guitar", "piano", "drums", "bass", "theremin"];

/// The names of the instruments' music.
pub fn instrument_sounds() -> Vec<String> {
    let mut out = Vec::new();
    for p in INSTRUMENTS {
        for l in 'a'..='k' {
            out.push(format!("{p}_play{l}_group"));
        }
        for l in 'g'..='k' {
            for v in 'a'..='d' {
                out.push(format!("{p}_play{l}{v}"));
            }
        }
        for v in 'a'..='e' {
            out.push(format!("{p}_master{v}"));
        }
    }
    out
}

/// The concrete sound names a clip cue may stand for.
pub fn expand_cue(name: &str) -> Vec<String> {
    let mut out = vec![name.to_string(), format!("{name}_lp")];
    if name.starts_with("vo_") {
        let voices: &[&str] = if name.to_ascii_lowercase().ends_with('c') { &CHILD_VOICES } else { &ADULT_VOICES };
        out.extend(voices.iter().map(|v| format!("{name}_{v}")));
    }
    if name.starts_with("foot_") {
        for s in SURFACES {
            for h in SHOES {
                out.push(format!("{name}_{s}_{h}"));
            }
        }
    }
    if name.starts_with("sit_") {
        out.extend(SEATS.iter().map(|m| format!("{name}_{m}")));
    }
    out
}

pub fn sounds_ready(root: &BakeRoot) -> bool {
    let g = root.global_dir();
    crate::PackReader::current(&g.join("sounds.pack"))
        && crate::pack::read_value::<SoundBank>(&g.join("sounds.bin")).is_ok_and(|b| b.version == SOUNDS_VERSION)
}

/// One sample converted to a playable file.
fn convert_sample(pkgs: &PackageSet, id: u64) -> Option<(SampleInfo, Vec<u8>)> {
    let head = pkgs.read_ti(audio::T_SNR, id)?;
    let snr = audio::Snr::parse(&head)?;
    let stream;
    let body: &[u8] = if snr.kind == 0 {
        head.get(snr.header_len..)?
    } else {
        stream = pkgs.read_ti(audio::T_SNS, id)?;
        &stream
    };
    let blocks = audio::blocks(body);
    let info = |format| SampleInfo { format, channels: snr.channels, sample_rate: snr.sample_rate, duration: snr.duration() };
    match snr.codec {
        audio::CODEC_EALAYER3_V1 => {
            let mp3 = audio::ealayer3_to_mp3(&snr, &blocks).ok()?;
            Some((info(FORMAT_MP3), mp3.data))
        }
        audio::CODEC_XAS1 => {
            // (Kept compressed: decoded as it's played.)
            let mut out = (head.len() as u32).to_le_bytes().to_vec();
            out.extend_from_slice(&head);
            if snr.kind != 0 {
                out.extend_from_slice(body);
            }
            Some((info(FORMAT_XAS), out))
        }
        audio::CODEC_PCM16BE => {
            let pcm: Vec<i16> = blocks.iter().flat_map(|b| b.1.chunks_exact(2).map(|c| i16::from_be_bytes([c[0], c[1]]))).collect();
            Some((info(FORMAT_WAV), audio::wav(&pcm, snr.channels as u16, snr.sample_rate)))
        }
        _ => None,
    }
}

/// Bakes the sound bank: every sound the clips in `clips.pack` ask for plus [`EXTRA_SOUNDS`]
/// and [`STATIONS`].
pub fn bake_sounds(root: &BakeRoot, pkgs: &PackageSet, progress: Progress) -> Result<usize, String> {
    progress("Converting: sounds…");
    let gdir = root.global_dir();
    // Sound property records, merged across packs (expansions add songs to stations).
    let mut records: HashMap<u64, Vec<SoundProps>> = HashMap::new();
    for k in pkgs.keys_of_type(audio::T_SOUND_PROPS) {
        if let Some(d) = pkgs.read(k) {
            records.entry(k.i).or_default().push(SoundProps::parse(&d));
        }
    }
    // The cues of the baked clips.
    let mut names: Vec<String> = Vec::new();
    if let (Ok(reader), Ok(clip_names)) = (PackReader::open(&gdir.join("clips.pack")), crate::pack::read_value::<Vec<String>>(&gdir.join("clip_names.bin"))) {
        let mut cues = HashSet::new();
        for n in &clip_names {
            let Some(bytes) = reader.get::<Vec<u8>>(&crate::clips::clip_key(n)) else { continue };
            let Ok(raw) = lz4_flex::decompress_size_prepended(&bytes) else { continue };
            let Ok(clip) = postcard::from_bytes::<s3formats::sim::Clip>(&raw) else { continue };
            cues.extend(clip.sounds.into_iter().map(|s| s.name));
        }
        for c in cues {
            names.extend(expand_cue(&c));
        }
    }
    names.extend(EXTRA_SOUNDS.iter().flat_map(|s| expand_cue(s)));
    names.extend(STATIONS.iter().map(|s| s.to_string()));
    names.extend(instrument_sounds());
    names.sort();
    names.dedup();

    // Resolve each name through its parent chain.
    let first = |id: u64, f: &dyn Fn(&SoundProps) -> Option<f32>| -> Option<f32> {
        let mut cur = Some(id);
        for _ in 0..8 {
            let recs = records.get(&cur?)?;
            if let Some(v) = recs.iter().find_map(f) {
                return Some(v);
            }
            cur = recs.iter().find_map(|r| r.parent());
        }
        None
    };
    let mut sounds = HashMap::new();
    for name in &names {
        let id = s3pkg::fnv64(name);
        let Some(recs) = records.get(&id) else { continue };
        let mut samples: Vec<u64> = recs.iter().flat_map(|r| r.samples().iter().copied()).collect();
        let mut cur = recs.iter().find_map(|r| r.parent());
        for _ in 0..8 {
            if !samples.is_empty() {
                break;
            }
            let Some(p) = cur.and_then(|p| records.get(&p)) else { break };
            samples = p.iter().flat_map(|r| r.samples().iter().copied()).collect();
            cur = p.iter().find_map(|r| r.parent());
        }
        samples.dedup();
        if samples.is_empty() {
            continue;
        }
        let int = |h: u32| move |r: &SoundProps| match r.get(h) {
            Some(audio::PropValue::Int(v)) => Some(*v as f32),
            _ => None,
        };
        sounds.insert(
            id,
            SoundDef {
                samples,
                gain: first(id, &|r| r.float(audio::P_GAIN)).unwrap_or(1.0),
                min_distance: first(id, &|r| r.float(audio::P_MIN_DISTANCE)).unwrap_or(0.0),
                max_distance: first(id, &|r| r.float(audio::P_MAX_DISTANCE)).unwrap_or(0.0),
                looping: first(id, &int(audio::P_LOOPING)).is_some_and(|v| v != 0.0),
            },
        );
    }
    // Convert the samples.
    let mut ids: Vec<u64> = sounds.values().flat_map(|d| d.samples.iter().copied()).collect();
    ids.sort();
    ids.dedup();
    progress(&format!("Converting: {} sounds with {} samples…", sounds.len(), ids.len()));
    // (Those converted for the last bank kept as they were, the rest converted.)
    let old_bank = crate::pack::read_value::<SoundBank>(&gdir.join("sounds.bin")).ok();
    let old_pack = PackReader::open(&gdir.join("sounds.pack")).ok();
    let kept = |id: u64| -> Option<(SampleInfo, Vec<u8>)> {
        // (Those the bank would still keep so: rewrapped as MP3.)
        let info = old_bank.as_ref()?.samples.get(&id).filter(|i| i.format == FORMAT_MP3)?.clone();
        Some((info, old_pack.as_ref()?.get::<Vec<u8>>(&(audio::T_SNR, 0, id))?))
    };
    let converted = par_map(&ids, |&id| kept(id).or_else(|| convert_sample(pkgs, id)));
    let converted: Vec<_> = converted;
    // (Let go of the old pack before it's replaced.)
    drop(old_pack);
    let tmp = gdir.join("sounds.pack.tmp");
    let mut w = PackWriter::create(&tmp).map_err(|e| e.to_string())?;
    if std::env::var_os("SOUND_STATS").is_some() {
        let size: HashMap<u64, (usize, u8, f32)> =
            ids.iter().zip(&converted).filter_map(|(id, c)| c.as_ref().map(|(i, d)| (*id, (d.len(), i.format, i.duration)))).collect();
        let mut by_cat: std::collections::BTreeMap<String, (usize, usize, usize, f32)> = Default::default();
        for name in &names {
            let Some(d) = sounds.get(&s3pkg::fnv64(name)) else { continue };
            let cat = name.split('_').take(2).collect::<Vec<_>>().join("_");
            let e = by_cat.entry(cat).or_default();
            for s in &d.samples {
                if let Some((n, f, dur)) = size.get(s) {
                    if *f == FORMAT_MP3 { e.0 += n } else { e.1 += n }
                    e.2 += 1;
                    e.3 += dur;
                }
            }
        }
        let mut v: Vec<_> = by_cat.into_iter().collect();
        v.sort_by_key(|x| std::cmp::Reverse(x.1.0 + x.1.1));
        for (c, (m, wv, n, dur)) in v.iter().take(40) {
            println!("{c:30} mp3 {:6} KB  wav {:6} KB  {n} samples {dur:.0}s", m / 1000, wv / 1000);
        }
    }
    let mut samples = HashMap::new();
    let (mut mp3, mut xas, mut wav, mut failed, mut bytes) = (0, 0, 0, 0, 0usize);
    for (id, c) in ids.iter().zip(converted) {
        let c: Option<(SampleInfo, Vec<u8>)> = c;
        match c {
            Some((info, data)) => {
                match info.format {
                    FORMAT_MP3 => mp3 += 1,
                    FORMAT_XAS => xas += 1,
                    _ => wav += 1,
                }
                bytes += data.len();
                w.add((audio::T_SNR, 0, *id), &data).map_err(|e| e.to_string())?;
                samples.insert(*id, info);
            }
            None => failed += 1,
        }
    }
    w.finish().map_err(|e| e.to_string())?;
    for d in sounds.values_mut() {
        d.samples.retain(|s| samples.contains_key(s));
    }
    sounds.retain(|_, d| !d.samples.is_empty());
    std::fs::rename(&tmp, gdir.join("sounds.pack")).map_err(|e| e.to_string())?;
    let n = sounds.len();
    write_value(&gdir.join("sounds.bin"), &SoundBank { version: SOUNDS_VERSION, sounds, samples }).map_err(|e| e.to_string())?;
    progress(&format!("Converting: {n} sounds ({mp3} MP3, {xas} XAS, {wav} WAV, {failed} unsupported samples, {} MB)", bytes / 1_000_000));
    Ok(n)
}
