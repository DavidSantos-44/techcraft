//! Source-specific fictional game health admission on actual SurvivalState.
//! Caller supplies the common transient damage window and actual shield
//! decision. Native entity blast motion is separate even when HP is refused.
//! Existing armor/protection/resistance/absorption reductions are reused;
//! missing blast-protection enchant and actual shield/attribute wiring remain.
use crate::{creeper_game_effect::{Receipt as Geometry,Point},damage_window::{DamageWindow,Admission},
    item::ItemRegistry,shell::Difficulty,survival::SurvivalState};
#[derive(Clone,Copy,Debug,PartialEq)]
pub(crate) struct Receipt{
    pub adjusted_raw:f32,pub admission:Option<Admission>,pub reduced:f32,pub absorbed:f32,
    pub health_loss:f32,pub died:bool,pub motion:Point,
}
pub(crate) fn scaled_player_hp(raw:f32,difficulty:Difficulty)->Option<f32>{
    if !raw.is_finite()||raw<=0.{return None;}
    let value=match difficulty{Difficulty::Peaceful=>0.,Difficulty::Easy=>raw.min(raw/2.+1.),
        Difficulty::Normal=>raw,Difficulty::Hard=>raw*3./2.};
    value.is_finite().then_some(value)
}
pub(crate) fn admit_player(geometry:Geometry,player:&mut SurvivalState,items:&ItemRegistry,window:&mut DamageWindow,
    difficulty:Difficulty,shield_blocked:bool)->Option<Receipt>{
    admit_player_raw(geometry.raw_hp,geometry.game_motion,player,items,window,difficulty,shield_blocked)
}
/// Same generic LivingEntity.hurt admission used by the verified
/// non-bypassing contact sources. No fabricated explosion geometry.
#[cfg(feature="qa-player-shared-contact-damage")]
pub(crate) fn admit_player_contact(raw_hp:f32,player:&mut SurvivalState,items:&ItemRegistry,window:&mut DamageWindow,
    difficulty:Difficulty,shield_blocked:bool)->Option<Receipt>{
    admit_player_raw(raw_hp,[0.;3],player,items,window,difficulty,shield_blocked)
}
fn admit_player_raw(raw_hp:f32,motion:Point,player:&mut SurvivalState,items:&ItemRegistry,window:&mut DamageWindow,
    difficulty:Difficulty,shield_blocked:bool)->Option<Receipt>{
    if player.is_dead()||!player.health.is_finite()||player.mode.is_creative()||!motion.into_iter().all(f64::is_finite){return None;}
    let adjusted=scaled_player_hp(raw_hp,difficulty)?;
    let mut receipt=Receipt{adjusted_raw:adjusted,admission:None,reduced:0.,absorbed:0.,health_loss:0.,died:false,motion};
    // Separate explosion motion is returned even when generic damage is
    // shield-blocked or fails the shared hurt-admission window.
    if adjusted<=0.{return Some(receipt);}
    if shield_blocked{
        // A positive source hit reduced to zero by shield is distinct
        // from peaceful zero. It still reaches the Java hurt-window
        // comparison after shield wear; its HP application is zero.
        receipt.admission=window.admit_blocked_zero();
        return Some(receipt);
    }
    let Some(admission)=window.admit(adjusted,false)else{return Some(receipt);};
    receipt.admission=Some(admission);
    let amount=match admission{Admission::Full(n)|Admission::Difference(n)=>n};
    let hp=player.health;let absorb=player.absorption();
    let (reduced,died)=player.damage_reduced_game_accepted(amount,items);
    let absorbed=absorb.min(reduced);
    if reduced>absorbed{player.add_exhaustion(0.1);}
    receipt.reduced=reduced;receipt.absorbed=absorbed;
    receipt.health_loss=(hp-player.health).clamp(0.,hp);receipt.died=died;
    Some(receipt)
}
#[test]
fn creeper_game_damage_scaling_and_actual_common_window(){
    use crate::creeper_game_effect::{from_coverage,Power,Coverage};
    let registry=ItemRegistry::new();
    let geometry=from_coverage(Power::Ordinary,[0.;3],[3.,0.,0.],[3.,1.62,0.],0.,Coverage{visible:45,total:45}).unwrap();
    assert_eq!(geometry.raw_hp,16.75);
    assert_eq!(scaled_player_hp(16.75,Difficulty::Easy),Some(9.375));
    assert_eq!(scaled_player_hp(1.,Difficulty::Easy),Some(1.));
    assert_eq!(scaled_player_hp(16.75,Difficulty::Hard),Some(25.125));
    assert_eq!(scaled_player_hp(16.75,Difficulty::Peaceful),Some(0.));
    let mut s=SurvivalState::new();let mut w=DamageWindow::default();
    let r=admit_player(geometry,&mut s,&registry,&mut w,Difficulty::Normal,false).unwrap();
    assert_eq!(r.admission,Some(Admission::Full(16.75)));assert_eq!(r.health_loss,16.75);assert_eq!(s.health,3.25);assert_eq!(s.exhaustion,0.1);
    let old=w;let r=admit_player(geometry,&mut s,&registry,&mut w,Difficulty::Normal,false).unwrap();
    assert_eq!(r.admission,None);assert_eq!(r.motion,geometry.game_motion);assert_eq!(s.health,3.25);assert_eq!(w,old);assert_eq!(s.exhaustion,0.1);
    let mut s=SurvivalState::new();let mut w=DamageWindow::default();
    assert_eq!(admit_player(geometry,&mut s,&registry,&mut w,Difficulty::Normal,true).unwrap().admission,Some(Admission::Full(0.)));
    assert_eq!(s.health,20.);assert_eq!(w.remaining(),20);assert_eq!(w.last_hurt(),0.);
    let blocked=w;
    assert_eq!(admit_player(geometry,&mut s,&registry,&mut w,Difficulty::Normal,true).unwrap().admission,None);
    assert_eq!(w,blocked);assert_eq!(s.health,20.);assert_eq!(s.exhaustion,0.);
    assert_eq!(admit_player(geometry,&mut s,&registry,&mut w,Difficulty::Normal,false).unwrap().admission,Some(Admission::Difference(16.75)));
    assert_eq!(w.remaining(),20);assert_eq!(w.last_hurt(),16.75);assert_eq!(s.health,3.25);
    for _ in 0..10{w.tick();}
    assert_eq!(admit_player(geometry,&mut s,&registry,&mut w,Difficulty::Normal,true).unwrap().admission,Some(Admission::Full(0.)));
    assert_eq!(w.remaining(),20);assert_eq!(w.last_hurt(),0.);assert_eq!(s.health,3.25);
    let mut s=SurvivalState::new();let mut w=DamageWindow::default();
    assert_eq!(admit_player(geometry,&mut s,&registry,&mut w,Difficulty::Peaceful,false).unwrap().motion,geometry.game_motion);
    assert_eq!(w,DamageWindow::default());assert_eq!(s.health,20.);
    println!("CREEPER_GAME_DAMAGE_WINDOW_OK easy_order=1 hard_order=1 normal_actual_hp=1 refusal_no_hp=1 motion_separate=1 shield_gate=1 shield_zero_window=1 shield_differential=1 peaceful=1 exhaustion=1");
}
#[test]
fn creeper_game_damage_actual_armor_and_absorption_reduction(){
    use crate::{creeper_game_effect::Coverage,item::{ItemStack,ITEM_IRON_HELMET},alchemy::EffectKind};
    let registry=ItemRegistry::new();
    let mut s=SurvivalState::new();s.armor[0]=Some(ItemStack::new(&registry,ITEM_IRON_HELMET,1));
    s.effects.apply(EffectKind::Absorption,0,30.);
    assert!(s.restore_absorption(4.));
    let durability=s.armor[0].unwrap().durability.unwrap();
    let mut w=DamageWindow::default();
    let g=Geometry{coverage:Coverage{visible:45,total:45},distance_fraction:0.5,raw_hp:8.,game_motion:[0.5,0.,0.]};
    let expected=8.*s.damage_factor_for(8.,&registry);
    let r=admit_player(g,&mut s,&registry,&mut w,Difficulty::Normal,false).unwrap();
    assert_eq!(r.reduced,expected);assert_eq!(r.absorbed,4.);assert_eq!(s.absorption(),0.);
    assert!((s.health-(20.-(expected-4.))).abs()<0.00001);
    assert_eq!(s.armor[0].unwrap().durability,Some(durability-2));
    println!("CREEPER_GAME_DAMAGE_GEARED_OK actual_armor=1 wear=2 actual_absorption=1 existing_reduction=1");
}
