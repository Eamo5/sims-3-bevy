//! Burglar alarms and smoke detectors going off, as the game's `BurglarAlarm` and `SmokeDetector`
//! do: a burglar alarm, when the burglar's in its room (out of doors, within ten metres of it:
//! `kDistanceToTriggerOutside`, tuned), its light red (the model's own `redLightOn` state), till
//! it's disarmed; a smoke detector, when a fire starts in its room, for ten minutes
//! (`kSimMinutesAlarmSoundsFor`). Each is heard with its effect's own sound, a red light flashing
//! by it, and wakes everyone within thirty metres (`disturb`).

use bevy::prelude::*;

use crate::PlayMode;
use crate::building::ActiveBuilding;
use crate::interact::GameObject;

pub struct AlarmsPlugin;

impl Plugin for AlarmsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (started, flash, stopped).chain().run_if(in_state(PlayMode::Live)));
    }
}

/// How far off an alarm's heard (`kBurglarAlarmReactionOthersParams`'s radius, tuned).
pub const HEARD: f32 = 30.0;
/// How near a burglar out of doors sets off an alarm out of doors.
const OUTSIDE: f32 = 10.0;
/// How long a smoke detector sounds (game minutes).
pub const SMOKE_MINUTES: f64 = 10.0;

const RED: &str = "redLightOn";
const FLASHES: f32 = 2.0;
const BRIGHT: f32 = 60_000.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Burglar,
    Smoke,
}

impl Kind {
    /// An object's kind of alarm, by its script.
    pub fn of(script: &str) -> Option<Self> {
        if script.contains("BurglarAlarm") {
            Some(Kind::Burglar)
        } else if script.contains("SmokeDetector") {
            Some(Kind::Smoke)
        } else {
            None
        }
    }

    fn sound(self) -> &'static str {
        match self {
            Kind::Burglar => "fx_burglar_alarm",
            Kind::Smoke => "fx_fire_alarm",
        }
    }
}

/// An alarm going off, till when (a burglar alarm, till it's disarmed).
#[derive(Component, Clone, Copy, Debug)]
pub struct Sounding {
    pub kind: Kind,
    pub until: Option<f64>,
}

#[derive(Component)]
struct FlashingLight(Entity);

/// Where something is: its floor, and its room there (none out of doors).
pub fn room_of(building: Option<&ActiveBuilding>, p: Vec3) -> Option<(u8, u16)> {
    let b = building?;
    let level = b.level_at(p.y + 0.3);
    b.room_id(level, p).map(|r| (level, r))
}

/// Whether a burglar at `burglar` sets off an alarm at `alarm`: in the same room, or both out of
/// doors and near enough.
pub fn sets_off(alarm_room: Option<(u8, u16)>, burglar_room: Option<(u8, u16)>, apart: f32) -> bool {
    match (alarm_room, burglar_room) {
        (Some(a), Some(b)) => a == b,
        (None, None) => apart <= OUTSIDE,
        _ => false,
    }
}

/// An alarm gone off: its sound, its flashing light, and a burglar alarm's own light red.
#[allow(clippy::type_complexity)]
fn started(
    mut commands: Commands,
    alarms: Query<(Entity, &Sounding, &GameObject, Option<&crate::objects::Design>), Added<Sounding>>,
    data: Option<Res<crate::baked::Baked>>,
    mut assets: ResMut<crate::objects::ObjectAssets>,
    (mut meshes, mut images, mut mats): (ResMut<Assets<Mesh>>, ResMut<Assets<Image>>, ResMut<Assets<StandardMaterial>>),
) {
    let Some(data) = data else { return };
    for (e, s, o, design) in &alarms {
        commands.entity(e).insert(crate::sound::AmbientSound(s.kind.sound().into()));
        let (at, colour) = match s.kind {
            Kind::Burglar => (Vec3::new(0.0, 1.7, 0.0), Color::srgb(1.0, 0.1, 0.08)),
            Kind::Smoke => (Vec3::new(0.0, 2.4, 0.0), Color::srgb(1.0, 0.25, 0.12)),
        };
        commands.spawn((PointLight { color: colour, intensity: 0.0, range: 7.0, shadow_maps_enabled: false, ..default() }, Transform::from_translation(at), FlashingLight(e), ChildOf(e)));
        if s.kind == Kind::Burglar {
            let mut ctx = crate::objects::AssetCtx { baked: &data.0, meshes: &mut meshes, images: &mut images, materials: &mut mats };
            let parts = assets.object_state_design(&mut ctx, o.objd, Some(s3pkg::fnv32(RED)), design.map(|d| d.0));
            if parts.is_empty() {
                warn!("alarms: no {RED} look for {}", o.name);
            } else {
                crate::objects::reshape_parts(&mut commands, e, &parts);
            }
        }
        info!("alarms: {} goes off", o.name);
    }
}

fn flash(time: Res<Time>, clock: Res<crate::clock::GameClock>, mut commands: Commands, alarms: Query<(Entity, &Sounding)>, mut lights: Query<&mut PointLight, With<FlashingLight>>) {
    let on = (time.elapsed_secs() * FLASHES).fract() < 0.5;
    for mut l in &mut lights {
        l.intensity = if on { BRIGHT } else { 0.0 };
    }
    for (e, s) in &alarms {
        if s.until.is_some_and(|u| clock.minutes >= u) {
            commands.entity(e).remove::<Sounding>();
        }
    }
}

/// Quiet again: no sound, no flashing, the light green.
#[allow(clippy::type_complexity)]
fn stopped(
    mut commands: Commands,
    mut gone: RemovedComponents<Sounding>,
    objects: Query<(&GameObject, Option<&crate::objects::Design>)>,
    lights: Query<(Entity, &FlashingLight)>,
    data: Option<Res<crate::baked::Baked>>,
    mut assets: ResMut<crate::objects::ObjectAssets>,
    (mut meshes, mut images, mut mats): (ResMut<Assets<Mesh>>, ResMut<Assets<Image>>, ResMut<Assets<StandardMaterial>>),
) {
    let Some(data) = data else { return };
    for e in gone.read() {
        for (l, _) in lights.iter().filter(|(_, f)| f.0 == e) {
            commands.entity(l).try_despawn();
        }
        let Ok((o, design)) = objects.get(e) else { continue };
        commands.entity(e).try_remove::<crate::sound::AmbientSound>();
        if data.0.catalog_entry(&o.objd).and_then(|c| Kind::of(&c.script)) == Some(Kind::Burglar) {
            let mut ctx = crate::objects::AssetCtx { baked: &data.0, meshes: &mut meshes, images: &mut images, materials: &mut mats };
            let parts = assets.object_state_design(&mut ctx, o.objd, None, design.map(|d| d.0));
            crate::objects::reshape_parts(&mut commands, e, &parts);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_alarm_goes_off_for_a_burglar_in_its_room_or_near_it_outside() {
        let (hall, bedroom) = (Some((1, 3)), Some((1, 4)));
        assert!(sets_off(hall, hall, 25.0), "anywhere in the room");
        assert!(!sets_off(hall, bedroom, 2.0), "not through a wall");
        assert!(!sets_off(hall, Some((2, 3)), 2.0), "nor from another floor");
        assert!(sets_off(None, None, 9.5) && !sets_off(None, None, 10.5), "out of doors, ten metres");
        assert!(!sets_off(hall, None, 1.0) && !sets_off(None, hall, 1.0));
    }

    #[test]
    fn alarms_are_known_by_their_scripts() {
        assert_eq!(Kind::of("Sims3.Gameplay.Objects.Electronics.BurglarAlarm"), Some(Kind::Burglar));
        assert_eq!(Kind::of("Sims3.Gameplay.Controllers.SmokeDetector"), Some(Kind::Smoke));
        assert_eq!(Kind::of("Sims3.Gameplay.Objects.Electronics.AlarmClockCheap"), None);
    }
}
