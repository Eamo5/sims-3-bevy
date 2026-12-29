//! Who wins a fight, as the game's `SocialCallback.DecideWinnerOfFightGeneral` has it: one who
//! knows martial arts beats one who doesn't; else a Loser loses to anyone who isn't one, a Body
//! Builder beats anyone who isn't; else it's even, tipped by how much more athletic one is (8% a
//! level, `kAthleticSkillFightModifier`), by the traits of a fighter (the Brave, Evil and
//! Mean-Spirited: 40% either way, `kTraitSimFightModifier`) and, against a burglar, by being the
//! police (25%, `kPoliceFightModifier`). (The tuned values.)

use bevy::prelude::*;

use crate::interact::Skills;
use crate::life::Trait;
use crate::sim::Sim;

const ATHLETIC: f32 = 0.08;
const TRAITS: f32 = 0.4;
const POLICE: f32 = 0.25;

/// How long a fight lasts (`kFightTimeMinMax`, game minutes).
pub const MINUTES: std::ops::Range<f64> = 5.0..10.0;

/// The fight's clips (`x` whoever started it, `y` the other), the same ones in the same order
/// for both.
pub fn clip(side: char) -> crate::anim::ActionClip {
    let mut c = crate::anim::ActionClip::new(Some("a2a_soc_Bad_Fight_Start"), &["a2a_soc_Bad_Fight_Grapple_Loop", "a2a_soc_Bad_Fight_HeadLock_Loop", "a2a_soc_Bad_Fight_TackleDodge_Loop"]);
    c.side = Some(side);
    c.in_order = true;
    c
}

/// What counts of someone in a fight.
#[derive(Clone, Debug, Default)]
pub struct Fighter {
    pub traits: Vec<Trait>,
    pub athletic: u32,
    pub martial_arts: u32,
    pub body_builder: bool,
    pub police: bool,
}

impl Fighter {
    pub fn of(w: &World, e: Entity) -> Self {
        let skills = w.get::<Skills>(e);
        let level = |s: &str| skills.map_or(0, |k| k.level(s) as u32);
        Self {
            traits: w.get::<Sim>(e).map(|s| s.traits.clone()).unwrap_or_default(),
            athletic: level("Athletic"),
            martial_arts: level("MartialArts"),
            body_builder: crate::journal::earned(w.get::<crate::journal::SkillJournal>(e), "Body Builder"),
            police: w.get::<crate::burglar::Officer>(e).is_some(),
        }
    }

    fn has(&self, t: Trait) -> bool {
        self.traits.contains(&t)
    }

    fn fierce(&self) -> bool {
        self.has(Trait::Brave) || self.has(Trait::Evil) || self.has(Trait::MeanSpirited)
    }
}

/// The chance the one who started it wins.
pub fn win_chance(me: &Fighter, them: &Fighter) -> f64 {
    let sure = |mine: bool, theirs: bool| (mine != theirs).then_some(if mine { 1.0 } else { 0.0 });
    if let Some(p) = sure(me.martial_arts > 0, them.martial_arts > 0)
        .or_else(|| sure(them.has(Trait::Loser), me.has(Trait::Loser)))
        .or_else(|| sure(me.body_builder, them.body_builder))
    {
        return p;
    }
    let mut p = 0.5 + (me.athletic as f32 - them.athletic as f32) * ATHLETIC;
    if me.fierce() {
        p += TRAITS;
    }
    if them.fierce() {
        p -= TRAITS;
    }
    if me.police {
        p += POLICE;
    }
    p.clamp(0.0, 1.0) as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(traits: &[Trait]) -> Fighter {
        Fighter { traits: traits.to_vec(), ..Default::default() }
    }

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-5
    }

    #[test]
    fn fights_go_as_the_games_tuning_has_them() {
        let plain = Fighter::default();
        assert!(near(win_chance(&plain, &plain), 0.5));
        assert!(near(win_chance(&Fighter { athletic: 5, ..plain.clone() }, &plain), 0.9), "8% a level");
        assert!(near(win_chance(&with(&[Trait::Brave]), &plain), 0.9));
        assert!(near(win_chance(&with(&[Trait::Brave, Trait::Evil]), &with(&[Trait::MeanSpirited])), 0.5), "once each, and they cancel out");
        assert!(near(win_chance(&Fighter { police: true, ..plain.clone() }, &plain), 0.75), "the police against a burglar");
    }

    #[test]
    fn martial_artists_beat_the_rest_and_losers_lose() {
        let plain = Fighter::default();
        let artist = Fighter { martial_arts: 1, ..plain.clone() };
        assert_eq!(win_chance(&artist, &Fighter { athletic: 10, ..plain.clone() }), 1.0);
        assert_eq!(win_chance(&plain, &artist), 0.0);
        assert_eq!(win_chance(&with(&[Trait::Loser]), &plain), 0.0);
        assert_eq!(win_chance(&plain, &with(&[Trait::Loser])), 1.0);
        assert!(near(win_chance(&with(&[Trait::Loser]), &with(&[Trait::Loser])), 0.5));
        assert_eq!(win_chance(&Fighter { body_builder: true, ..plain.clone() }, &plain), 1.0);
    }
}
