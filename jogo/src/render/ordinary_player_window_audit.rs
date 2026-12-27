//! Audited candidate-only inventory of ordinary player hurt-window
//! owners. Read-only observation and hypothetical comparison of the
//! *existing private* ordinary pearl window; not a new shared owner,
//! not terminal admission, not an ordinary explosion or damage hook.
use super::*;
use crate::damage_window::{Admission,DamageWindow};

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Owner{LegacyNoSharedWindow,PearlPrivate,SignedPrivate,SignedShared,Unknown}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct Source{path:&'static str,owner:Owner}
const INVENTORY:&[Source]=&[
    Source{path:"common mob contact (aggregated MobOutcome), legacy shield block",owner:Owner::LegacyNoSharedWindow},
    Source{path:"Creeper/TNT/End crystal/Wither explosions",owner:Owner::LegacyNoSharedWindow},
    Source{path:"skeleton/player/dispenser arrow and tipped arrow",owner:Owner::LegacyNoSharedWindow},
    Source{path:"blaze/ghast fireball, wither skull, thrown drowned trident",owner:Owner::LegacyNoSharedWindow},
    Source{path:"fall, legacy pearl, void",owner:Owner::LegacyNoSharedWindow},
    Source{path:"guardian thorns, shulker bolt, dragon/wither contact/breath",owner:Owner::LegacyNoSharedWindow},
    Source{path:"bee sting, pufferfish, silverfish, warden, ordinary phantom",owner:Owner::LegacyNoSharedWindow},
    Source{path:"lava/fire, cactus, berry, suffocation, drowning, campfire",owner:Owner::LegacyNoSharedWindow},
    Source{path:"hunger/starvation, poison, wither status",owner:Owner::LegacyNoSharedWindow},
    Source{path:"ordinary potion/splash/lingering/drink/instant arrow",owner:Owner::LegacyNoSharedWindow},
    Source{path:"ordinary source-qualified pearl fall",owner:Owner::PearlPrivate},
    Source{path:"signed pearl process trial",owner:Owner::SignedPrivate},
    Source{path:"signed feather falling room",owner:Owner::SignedPrivate},
    Source{path:"signed magic combat trial",owner:Owner::SignedPrivate},
    Source{path:"signed goat ram session",owner:Owner::SignedPrivate},
    Source{path:"signed Creeper terminal and selected zombie/skeleton contact",owner:Owner::SignedShared},
    Source{path:"unclassified direct/public HP or future producers",owner:Owner::Unknown},
];
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum SignedOwner{PearlTrial,FeatherRoom,MagicTrial,GoatRoom,CreeperProbe}
#[derive(Clone,Debug,PartialEq)]
pub(super) struct Observation{
    pub(super) ordinary_pearl_scope:bool,
    pub(super) pearl_window:DamageWindow,
    pub(super) pearl_phase:f64,
    pub(super) native_ticks:Option<u64>,
    pub(super) native_remainder:Option<u32>,
    signed:Vec<SignedOwner>,
    // The ordinary legacy source paths have no authoritative raw hit
    // history in this owner. No inference from current HP/absorption.
    pub(super) shared_ordinary_ready:bool,
}
#[derive(Clone,Copy,Debug,PartialEq)]
pub(super) struct WindowComparison{
    pub(super) before:DamageWindow,pub(super) hypothetical_after:DamageWindow,
    pub(super) adjusted_raw:f32,pub(super) admission:Option<Admission>
}
impl App{
    pub(super) fn observe_ordinary_player_damage_owner(&self)->Observation{
        let mut signed=Vec::new();
        #[cfg(any(all(test,feature="qa-pearl-kinematics"),feature="qa-pearl-runtime"))]
        if self.pearl_test.is_some(){signed.push(SignedOwner::PearlTrial);}
        #[cfg(feature="qa-feather-runtime-room")]
        if self.feather_room_active{signed.push(SignedOwner::FeatherRoom);}
        if self.magic_qa.is_some(){signed.push(SignedOwner::MagicTrial);}
        #[cfg(feature="qa-goat-native-ram-app")]
        if self.goat_native_session.is_some(){signed.push(SignedOwner::GoatRoom);}
        #[cfg(feature="qa-creeper-tick-app")]
        if self.creeper_tick_probe.is_some(){signed.push(SignedOwner::CreeperProbe);}
        Observation{
            ordinary_pearl_scope:self.ordinary_pearl_scope(),
            pearl_window:self.native_pearl.damage,pearl_phase:self.native_pearl.clock.phase(),
            native_ticks:self.native_clock.map(|c|c.simulated_ticks()),native_remainder:self.native_clock.map(|c|c.remainder()),
            signed,shared_ordinary_ready:false,
        }
    }
    /// Compare a hypothetical already geometry-selected explosion input
    /// against the actual ordinary pearl-private window, without any
    /// state write. Raw HP and shield outcome here are explicit proposed
    /// inputs, NOT an actual receiver, shield/armor or explosion verdict.
    pub(super) fn compare_hypothetical_explosion_window(&self,raw_hp:f32,shield_blocked:bool)->Option<WindowComparison>{
        let owner=self.observe_ordinary_player_damage_owner();
        if !owner.ordinary_pearl_scope||!owner.signed.is_empty()||self.screen!=ShellScreen::Playing||
            self.survival.mode!=GameMode::Survival||self.survival.is_dead()||!self.survival.health.is_finite(){return None;}
        let adjusted_raw=crate::creeper_game_damage::scaled_player_hp(raw_hp,self.settings.difficulty)?;
        let before=owner.pearl_window;let mut hypothetical_after=before;
        let admission=if adjusted_raw<=0.{None}else if shield_blocked{
            hypothetical_after.admit_blocked_zero()
        }else{hypothetical_after.admit(adjusted_raw,false)};
        Some(WindowComparison{before,hypothetical_after,adjusted_raw,admission})
    }
}
#[test]
fn ordinary_player_window_inventory_actual_clock_and_legacy_bypass(){
    use crate::{block::{AIR,STONE},alchemy::EffectKind,native_world_clock::Clock};
    let unique:std::collections::HashSet<_>=INVENTORY.iter().map(|s|s.path).collect();
    assert_eq!(INVENTORY.len(),unique.len());
    assert_eq!(INVENTORY.iter().filter(|s|s.owner==Owner::PearlPrivate).count(),1);
    assert!(INVENTORY.iter().any(|s|s.owner==Owner::Unknown));
    let mut a=Box::new(App::build(AudioEngine::silent_for_test));a.world=World::new(73);a.mobs.clear();a.drops.clear();a.orbs.clear();
    a.eco=None;a.eco_texto=None;a.screen=ShellScreen::Playing;
    a.survival=SurvivalState::new();a.settings.difficulty=crate::shell::Difficulty::Normal;
    a.player=Player::new(Vec3::new(8.5,231.,8.5));a.player.on_ground=true;
    a.world_spawn=Vec3::new(8.5,231.,8.5);a.spawn=a.world_spawn;
    a.streamer=ChunkStreamer::new(StreamConfig::default());a.streamer.prime(&mut a.world,ChunkPos::new(0,0),1);
    for x in 3..14{for z in 3..14{for y in 230..234{
        a.world.set_block_quiet(IVec3::new(x,y,z),if y==230{STONE}else{AIR});
    }}}
    a.native_clock=Some(Clock::fresh());
    // Fixture uses the actual same existing fall-source admission
    // function as ordinary_pearl_impact. Real throw/impact is checked
    // separately by the authenticated executable process proof.
    let actual=apply_fall_damage_qa(&mut a.survival,&mut a.native_pearl.damage,5.,0).unwrap();
    assert_eq!(actual.admitted_raw,5.);assert_eq!(a.survival.health,15.);
    let start=a.observe_ordinary_player_damage_owner();
    assert_eq!(start.pearl_window.remaining(),20);assert_eq!(start.pearl_window.last_hurt(),5.);
    assert_eq!(start.native_ticks,Some(0));assert!(!start.shared_ordinary_ready);
    let snapshot=a.survival.clone();
    assert_eq!(a.observe_ordinary_player_damage_owner(),start);assert_eq!(a.survival,snapshot);
    // Actual App frame path, not independent clock arithmetic:
    // Redraw's raw dt reaches update_world_if_playing; projectile
    // owner ages its 0.25s cap, world owner its 0.1s cap.
    assert!(a.update_world_if_playing(0.2));
    let after=a.observe_ordinary_player_damage_owner();
    assert_eq!(after.native_ticks,Some(2));assert_eq!(after.pearl_window.remaining(),16);
    assert_eq!(after.pearl_window.last_hurt(),5.);
    // A true pause prevents both actual owners from advancing.
    a.screen=ShellScreen::Paused;assert!(!a.update_world_if_playing(0.2));assert_eq!(a.observe_ordinary_player_damage_owner(),after);
    a.screen=ShellScreen::Playing;
    // Real existing legacy producer calls bypass the private pearl
    // owner. This explicitly vetoes treating its receipt as complete
    // shared damage history, even when HP does not change.
    let hp=a.survival.health;a.survival.damage(1.);
    assert_eq!(a.survival.health,hp-1.);assert_eq!(a.native_pearl.damage,after.pearl_window);
    a.survival.effects.apply(EffectKind::Absorption,0,30.);assert!(a.survival.restore_absorption(4.));
    let hp=a.survival.health;a.survival.damage(1.);
    assert_eq!(a.survival.health,hp);assert_eq!(a.survival.absorption(),3.);assert_eq!(a.native_pearl.damage,after.pearl_window);
    let n=a.world.chunk_count();let witness=a.observe_ordinary_player_damage_owner();let state=a.survival.clone();
    assert!(!witness.shared_ordinary_ready);assert_eq!(a.observe_ordinary_player_damage_owner(),witness);assert_eq!(a.survival,state);
    assert_eq!(a.world.chunk_count(),n);
    println!("ORDINARY_PLAYER_DAMAGE_INVENTORY_OK routes={} legacy_unwindowed={} actual_world_ticks=2 actual_pearl_aged=4 pause=1 legacy_direct_bypass=1 fully_absorbed_bypass=1 private_window_unchanged=1 no_shared_ready=1 read_only=1",INVENTORY.len(),INVENTORY.iter().filter(|s|s.owner==Owner::LegacyNoSharedWindow).count());
}
