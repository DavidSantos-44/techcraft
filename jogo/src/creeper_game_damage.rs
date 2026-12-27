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

/// Staged receiver for the simple unarmored farm bodies. The caller
/// must already have classified this body's collision geometry and must
/// own its shared transient damage window. No player scaling, implicit
/// attacker, XP, item drops or generic melee knockback are fabricated.
/// A lethal stage is not a removal; the eventual death adapter must
/// handle source attribution and loot before publishing it.
#[derive(Clone,Copy,Debug)]
pub(crate) struct PassiveStage {
    pub body:crate::mobs::Mob,
    pub window:DamageWindow,
    pub receipt:Receipt,
}
pub(crate) fn stage_unarmored_farm(geometry:Geometry,original:&crate::mobs::Mob,
    window:DamageWindow)->Option<PassiveStage>{
    stage_unarmored_raw(geometry.raw_hp,geometry.game_motion,original,window)
}
fn stage_unarmored_raw(raw_hp:f32,game_motion:Point,original:&crate::mobs::Mob,
    window:DamageWindow)->Option<PassiveStage>{
    use crate::{mobs::MobKind,math::Vec3,alchemy::EffectKind};
    // Exclude equipment-bearing, ecological projection, mount and
    // absorption-bearing bodies. Their state is not this contract.
    if !matches!(original.kind,MobKind::Cow|MobKind::Sheep|MobKind::Pig|MobKind::Chicken|MobKind::Rabbit)
        ||original.eco_id.is_some()||original.pig_saddled()||original.effects.has(EffectKind::Absorption)
        ||!original.health.is_finite()||original.health<=0.||original.health>original.def().max_health
        ||!crate::vehicle::finite(original.vel)
        ||!raw_hp.is_finite()||raw_hp<=0.
        ||!game_motion.into_iter().all(f64::is_finite){return None;}
    let mut body=*original;let mut window=window;
    let admission=window.admit(raw_hp,false);
    let amount=match admission{Some(Admission::Full(n)|Admission::Difference(n))=>n,None=>0.};
    // Java 1.21.1 LivingEntity.getDamageAfterMagicAbsorb: perform
    // the multiplication before division in f32, not a rounded factor.
    // This narrow receipt handles only unarmored farm bodies.
    let reduced=match body.effects.amplifier(EffectKind::Resistance){
        Some(level)=>(amount*(25-5*(i32::from(level)+1))as f32/25.).max(0.),
        None=>amount,
    };
    if !reduced.is_finite()||reduced<0.{return None;}
    body.health=(body.health-reduced).max(0.);
    if matches!(admission,Some(Admission::Full(_))){
        body.hurt_timer=0.35; // existing engine presentation, not Java ticks
    }
    // The engine stores motion per second. No generic Mob::hurt call:
    // that would add a second, unrelated melee knockback and flash.
    let move_by=game_motion.map(|v|(v*20.)as f32);
    body.vel=body.vel+Vec3::new(move_by[0],move_by[1],move_by[2]);
    if !crate::vehicle::finite(body.vel){return None;}
    let receipt=Receipt{adjusted_raw:raw_hp,admission,reduced,absorbed:0.,
        health_loss:original.health-body.health,died:body.health==0.,motion:game_motion};
    Some(PassiveStage{body,window,receipt})
}

/// Signed ordinary melee input against a registered farm receiver.
/// The same window handles admission and Resistance as the explosion.
/// On a full positive hit preserve the existing engine's contact
/// knockback exactly once; differential hits do not reapply it.
/// Java contact-motion parity and other sources remain separate.
#[cfg(feature="qa-creeper-farm-terminal")]
pub(crate) fn stage_farm_player_contact(raw_hp:f32,original:&crate::mobs::Mob,
    window:DamageWindow,dir:crate::math::Vec3)->Option<PassiveStage>{
    if !crate::vehicle::finite(dir){return None;}
    let mut staged=stage_unarmored_raw(raw_hp,[0.;3],original,window)?;
    if matches!(staged.receipt.admission,Some(Admission::Full(_)))&&staged.receipt.reduced>0.{
        let mut legacy=*original;
        legacy.hurt_physical(staged.receipt.reduced,dir);
        staged.body.vel=legacy.vel;
    }
    crate::vehicle::finite(staged.body.vel).then_some(staged)
}

#[test]
fn creeper_game_damage_farm_receivers_stage_actual_bodies(){
    use crate::{mobs::{Mob,MobKind},math::Vec3,alchemy::EffectKind,creeper_game_effect::Coverage};
    let g=|raw_hp|Geometry{coverage:Coverage{visible:45,total:45},distance_fraction:0.5,
        raw_hp,game_motion:[0.25,0.125,-0.25]};
    for kind in [MobKind::Cow,MobKind::Sheep,MobKind::Pig,MobKind::Chicken,MobKind::Rabbit]{
        let original=Mob::new(kind,Vec3::new(7.,250.,8.),31);
        let hp=original.health;
        let first=stage_unarmored_farm(g(1.),&original,DamageWindow::default()).unwrap();
        assert_eq!(first.body.id,original.id);assert_eq!(first.body.kind,kind);
        assert_eq!(first.receipt.adjusted_raw,1.);assert_eq!(first.receipt.health_loss,1.);
        assert_eq!(first.receipt.admission,Some(Admission::Full(1.)));
        assert_eq!(first.body.health,hp-1.);
        assert_eq!(first.body.vel,original.vel+Vec3::new(5.,2.5,-5.));
        assert_eq!(original.health,hp);assert_eq!(original.vel,Vec3::ZERO);
        assert_eq!(first.body.hurt_timer,0.35);
        let mut body=first.body;body.hurt_timer=0.1;
        let second=stage_unarmored_farm(g(1.),&body,first.window).unwrap();
        assert_eq!(second.receipt.admission,None);assert_eq!(second.body.health,body.health);
        assert_eq!(second.body.hurt_timer,0.1);assert_eq!(second.window,first.window);
        assert_eq!(second.body.vel,body.vel+Vec3::new(5.,2.5,-5.));
        let third=stage_unarmored_farm(g(2.),&body,first.window).unwrap();
        assert_eq!(third.receipt.admission,Some(Admission::Difference(1.)));
        assert_eq!(third.body.health,hp-2.);assert_eq!(third.body.hurt_timer,0.1);
        let lethal=stage_unarmored_farm(g(100.),&original,DamageWindow::default()).unwrap();
        assert!(lethal.receipt.died);assert_eq!(lethal.body.health,0.);assert_eq!(lethal.receipt.health_loss,hp);
        assert_eq!(original.health,hp); // caller has not removed or attributed death
    }
    let mut cow=Mob::new(MobKind::Cow,Vec3::ZERO,32);
    cow.effects.apply(EffectKind::Resistance,0,30.);
    let result=stage_unarmored_farm(g(5.),&cow,DamageWindow::default()).unwrap();
    assert_eq!(result.receipt.reduced,4.);assert_eq!(result.body.health,cow.health-4.);
    cow.effects.apply(EffectKind::Absorption,0,30.);
    assert!(stage_unarmored_farm(g(5.),&cow,DamageWindow::default()).is_none());
    let zombie=Mob::new(MobKind::Zombie,Vec3::ZERO,33);
    assert!(stage_unarmored_farm(g(5.),&zombie,DamageWindow::default()).is_none());
    let mut pig=Mob::new(MobKind::Pig,Vec3::ZERO,34);assert!(pig.saddle_pig());
    assert!(stage_unarmored_farm(g(5.),&pig,DamageWindow::default()).is_none());
    let pig=Mob::new(MobKind::Pig,Vec3::ZERO,35);
    assert!(stage_unarmored_farm(g(f32::NAN),&pig,DamageWindow::default()).is_none());
    println!("CREEPER_GAME_FARM_STAGE_OK bodies=5 raw_unscaled=1 hurt_difference=1 motion_independent=1 no_duplicate_melee=1 resistance=1 lethal_not_removed=1 unsupported_refused=1");
}

/// Source facts from actual Java 1.21.1 EntityType registry and the
/// Cow/Chicken juvenile overrides. Width/height scale by 0.5 for young
/// animals, while these two eye-height overrides are not adult*0.5.
pub(crate) fn source_farm_dimensions(kind:crate::mobs::MobKind,juvenile:bool)->Option<(f32,f32,f32)>{
    use crate::mobs::MobKind;
    let (width,height,eye):(f32,f32,f32)=match kind{
        MobKind::Cow=>(0.9,1.4,1.3),
        #[cfg(feature="qa-spawn-egg-mooshroom")]
        MobKind::MooshroomRed|MobKind::MooshroomBrown=>(0.9,1.4,1.3),
        MobKind::Sheep=>(0.9,1.3,1.235),
        MobKind::Pig=>(0.9,0.9,0.9f32*0.85),
        MobKind::Chicken=>(0.4,0.7,0.644),
        MobKind::Rabbit=>(0.4,0.5,0.5f32*0.85),
        _=>return None,
    };
    Some(if juvenile{(width*0.5,height*0.5,match kind{MobKind::Cow=>0.665,#[cfg(feature="qa-spawn-egg-mooshroom")] MobKind::MooshroomRed|MobKind::MooshroomBrown=>0.665,MobKind::Chicken=>0.2975,_=>eye*0.5})}
        else{(width,height,eye)})
}

/// Adult source dimensions from Java 1.21.1 EntityType registration.
/// Never replace an engine body AABB just for a damage calculation:
/// an unmatched collision shape or age is explicitly unsupported.
pub(crate) fn adult_farm_geometry(world:&crate::world::World,power:crate::creeper_game_effect::Power,
    center:crate::math::Vec3,body:&crate::mobs::Mob)->crate::creeper_game_effect::Admission{
    use crate::creeper_game_effect::{Admission as Geometric, classify_actual_geometry};
    let Some((width,height,eye))=source_farm_dimensions(body.kind,false)else{return Geometric::Unknown;};
    let def=body.def();
    if body.is_juvenile()||def.half_width!=width*0.5||def.height!=height{return Geometric::Unknown;}
    // Default knockback-resistance is zero for the supported body kinds.
    classify_actual_geometry(world,power,center,body.pos,body.pos.y+eye,body.aabb(),0.)
}
/// The juvenile carrier requires the actual opt-in collision/visual
/// dimensions, not an invented smaller sampling box.
#[cfg(feature="qa-creeper-juvenile-farm-death")]
fn farm_geometry(world:&crate::world::World,power:crate::creeper_game_effect::Power,
    center:crate::math::Vec3,body:&crate::mobs::Mob)->crate::creeper_game_effect::Admission{
    use crate::creeper_game_effect::{Admission as Geometric,classify_actual_geometry};
    if !body.is_juvenile(){return adult_farm_geometry(world,power,center,body);}
    if !body.source_farm_dimensions_selected(){return Geometric::Unknown;}
    let Some((width,height,eye))=source_farm_dimensions(body.kind,true)else{return Geometric::Unknown;};
    let def=body.def();
    if def.half_width!=width*0.5||def.height!=height{return Geometric::Unknown;}
    classify_actual_geometry(world,power,center,body.pos,body.pos.y+eye,body.aabb(),0.)
}
#[test]
fn creeper_game_damage_adult_farm_geometry_real_body_dimensions(){
    use crate::{mobs::{Mob,MobKind},math::{Vec3,IVec3},world::World,chunk::ChunkPos,
        creeper_game_effect::{Power,Admission as Geometric},block::AIR};
    let mut w=World::new(73);w.ensure_chunk(ChunkPos::new(0,0));
    for x in 3..13{for z in 3..13{for y in 248..254{w.set_block_quiet(IVec3::new(x,y,z),AIR);}}}
    let center=Vec3::new(5.5,250.,8.5);let feet=Vec3::new(8.5,250.,8.5);
    for (kind,eye) in [(MobKind::Cow,1.3f32),(MobKind::Sheep,1.235),(MobKind::Pig,0.9*0.85),(MobKind::Chicken,0.644)]{
        let mut body=Mob::new(kind,feet,101);
        let Geometric::Known(r)=adult_farm_geometry(&w,Power::Ordinary,center,&body)else{panic!("actual adult body unmatched: {kind:?}")};
        assert_eq!(r.coverage.visible,r.coverage.total);
        assert_eq!(r.raw_hp,16.75);
        let expected=crate::creeper_game_effect::from_coverage(Power::Ordinary,[5.5,250.,8.5],[8.5,250.,8.5],
            [8.5,f64::from(250.+eye),8.5],0.,r.coverage).unwrap();
        assert_eq!(r,expected);
        body.make_juvenile();
        assert_eq!(adult_farm_geometry(&w,Power::Ordinary,center,&body),Geometric::Unknown);
    }
    // The legacy rabbit has width 0.5; the separate native collision
    // candidate makes its real width 0.4. No fabricated AABB is used.
    let rabbit=Mob::new(MobKind::Rabbit,feet,102);
    assert_eq!(adult_farm_geometry(&w,Power::Ordinary,center,&rabbit),Geometric::Unknown);
    #[cfg(feature="qa-farm-source-dimensions")]
    {
        let mut selected=rabbit;
        assert!(selected.select_source_farm_dimensions());
        assert!(matches!(adult_farm_geometry(&w,Power::Ordinary,center,&selected),Geometric::Known(_)));
        assert!(!rabbit.source_farm_dimensions_selected());
    }
    println!("CREEPER_GAME_FARM_GEOMETRY_OK source_eye_height=1 actual_aabb=1 juvenile_death_scope_refused=4 native_rabbit={}",u8::from(cfg!(feature="qa-farm-source-dimensions")));
}

/// One local-player attribution clock. It is deliberately transient:
/// a loaded/legacy body is unknown until all possible recent credit
/// has expired, or an admitted local-player source establishes it.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum RecentPlayer {
    Unknown{ticks_left:u8},
    Known{ticks_left:u8, has_local_player:bool},
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum AdmittedSource {
    LocalPlayer,
    LocalPlayerOwnedWolf,
    OtherKnown,
    Unknown,
}
impl RecentPlayer {
    pub(crate) fn fresh_observed()->Self{Self::Known{ticks_left:0,has_local_player:false}}
    pub(crate) fn from_unknown_history()->Self{Self::Unknown{ticks_left:100}}
    pub(crate) fn observe(&mut self,admission:Option<Admission>,source:AdmittedSource){
        if admission.is_none(){return;}
        match source{
            AdmittedSource::LocalPlayer|AdmittedSource::LocalPlayerOwnedWolf=>{
                *self=Self::Known{ticks_left:100,has_local_player:true};
            }
            AdmittedSource::OtherKnown=>{}
            AdmittedSource::Unknown=>*self=Self::from_unknown_history(),
        }
    }
    /// Called only by the active entity world's completed tick. The
    /// reference persists on the tick that decrements 1 to 0, but that
    /// zero timer does not satisfy the loot or XP gate.
    pub(crate) fn active_tick(&mut self){
        match self{
            Self::Known{ticks_left,has_local_player}=>{
                if *ticks_left>0{*ticks_left-=1;}else{*has_local_player=false;}
            }
            Self::Unknown{ticks_left}=>{
                if *ticks_left>0{*ticks_left-=1;}
                if *ticks_left==0{*self=Self::fresh_observed();}
            }
        }
    }
    pub(crate) fn loot_player_credit(self)->Option<bool>{
        match self{
            Self::Unknown{..}=>None,
            Self::Known{ticks_left:0,..}=>Some(false),
            Self::Known{has_local_player:true,..}=>Some(true),
            Self::Known{..}=>None,
        }
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct FarmDeathAttribution{
    pub cause:crate::vanilla_loot::LootDamageCause,
    pub recent_player_loot:bool,
    pub loot_eligible:bool,
    pub player_xp_credit_eligible:bool,
    pub advancement_player_cause:bool,
}
impl FarmDeathAttribution{
    #[cfg(feature="qa-creeper-juvenile-farm-death")]
    fn juvenile_creeper()->Self{
        // Java LivingEntity.shouldDropLoot and shouldDropExperience
        // both return !isBaby(). The ageable farm kinds have no override
        // granting unconditional experience. No loot context or XP draw
        // is needed, even with recent player credit.
        use crate::{vanilla_loot::{LootDamageCause,LootActor},mobs::MobKind};
        let actor=LootActor::Mob(MobKind::Creeper);
        Self{cause:LootDamageCause{attacker:Some(actor),direct:Some(actor)},recent_player_loot:false,
            loot_eligible:false,player_xp_credit_eligible:false,advancement_player_cause:false}
    }
    fn creeper(history:RecentPlayer)->Option<Self>{
        use crate::{vanilla_loot::{LootDamageCause,LootActor},mobs::MobKind};
        let recent=history.loot_player_credit()?;
        let actor=LootActor::Mob(MobKind::Creeper);
        Some(Self{cause:LootDamageCause{attacker:Some(actor),direct:Some(actor)},
            recent_player_loot:recent,loot_eligible:true,player_xp_credit_eligible:recent,advancement_player_cause:false})
    }
}
/// Actual body identity and shared window. Admission from other sources
/// has to be observed by the caller on this same window; this type does
/// not assume the legacy Mob::hurt path obeys that policy.
#[derive(Clone,Copy,Debug,PartialEq)]
pub(crate) struct FarmReceiver{
    pub body_id:u64,
    pub window:DamageWindow,
    pub recent:RecentPlayer,
}
impl FarmReceiver{
    pub(crate) fn fresh_observed(body:&crate::mobs::Mob)->Self{
        Self{body_id:body.id,window:DamageWindow::default(),recent:RecentPlayer::fresh_observed()}
    }
    pub(crate) fn active_tick(&mut self){self.window.tick();self.recent.active_tick();}
}
#[derive(Clone,Copy,Debug)]
pub(crate) struct FarmExplosionStage{
    pub hit:PassiveStage,
    pub receiver:FarmReceiver,
    pub death:Option<FarmDeathAttribution>,
}
#[derive(Clone,Copy,Debug)]
pub(crate) enum FarmExplosionAdmission{Outside,Unknown,Known(FarmExplosionStage)}
/// Actual collision, HP, motion, hurt window and source are staged
/// together. A lethal result with unknown player history is withheld.
/// A known death is a typed intent, not removal or a loot roll.
pub(crate) fn stage_farm_explosion(world:&crate::world::World,power:crate::creeper_game_effect::Power,
    center:crate::math::Vec3,body:&crate::mobs::Mob,receiver:FarmReceiver)->FarmExplosionAdmission{
    use crate::creeper_game_effect::Admission as Geo;
    if body.id!=receiver.body_id{return FarmExplosionAdmission::Unknown;}
    #[cfg(feature="qa-creeper-juvenile-farm-death")]
    let geo=farm_geometry(world,power,center,body);
    #[cfg(not(feature="qa-creeper-juvenile-farm-death"))]
    let geo=adult_farm_geometry(world,power,center,body);
    let g=match geo{
        Geo::Outside|Geo::CoincidentDirection=>return FarmExplosionAdmission::Outside,
        Geo::Unknown=>return FarmExplosionAdmission::Unknown,
        Geo::Known(g)=>g,
    };
    let Some(hit)=stage_unarmored_farm(g,body,receiver.window)else{return FarmExplosionAdmission::Unknown;};
    let death=if hit.receipt.died{
        #[cfg(feature="qa-creeper-juvenile-farm-death")]
        let attribution=if body.is_juvenile(){Some(FarmDeathAttribution::juvenile_creeper())}else{FarmDeathAttribution::creeper(receiver.recent)};
        #[cfg(not(feature="qa-creeper-juvenile-farm-death"))]
        let attribution=FarmDeathAttribution::creeper(receiver.recent);
        let Some(attribution)=attribution else{return FarmExplosionAdmission::Unknown;};
        Some(attribution)
    }else{None};
    let receiver=FarmReceiver{window:hit.window,..receiver};
    FarmExplosionAdmission::Known(FarmExplosionStage{hit,receiver,death})
}
#[test]
fn creeper_game_damage_recent_player_clock_and_actual_death_attribution(){
    use crate::{mobs::{Mob,MobKind},math::{Vec3,IVec3},world::World,chunk::ChunkPos,
        creeper_game_effect::Power,block::AIR,vanilla_loot::LootActor};
    let mut world=World::new(109);world.ensure_chunk(ChunkPos::new(0,0));
    for x in 3..13{for z in 3..13{for y in 248..254{world.set_block_quiet(IVec3::new(x,y,z),AIR);}}}
    let center=Vec3::new(5.5,250.,8.5);let body=Mob::new(MobKind::Cow,Vec3::new(8.5,250.,8.5),101);
    let mut seen=FarmReceiver::fresh_observed(&body);
    let known=|state|match stage_farm_explosion(&world,Power::Ordinary,center,&body,state){
        FarmExplosionAdmission::Known(s)=>s,_=>panic!("no actual stage"),
    };
    let fresh=known(seen);assert!(fresh.hit.receipt.died);assert_eq!(body.health,10.);
    let death=fresh.death.unwrap();assert!(!death.recent_player_loot&&!death.player_xp_credit_eligible&&!death.advancement_player_cause);
    assert_eq!(death.cause.attacker,Some(LootActor::Mob(MobKind::Creeper)));
    assert_eq!(death.cause.direct,death.cause.attacker);
    // Use the real common window admission for an observed player hit.
    let admitted=seen.window.admit(2.,false);
    seen.recent.observe(admitted,AdmittedSource::LocalPlayer);
    for _ in 0..99{seen.active_tick();}
    assert_eq!(seen.recent,RecentPlayer::Known{ticks_left:1,has_local_player:true});
    let credited=known(seen).death.unwrap();
    assert!(credited.recent_player_loot&&credited.player_xp_credit_eligible);
    assert!(!credited.advancement_player_cause);assert_eq!(credited.cause,death.cause);
    seen.recent.observe(None,AdmittedSource::LocalPlayer);
    assert_eq!(seen.recent,RecentPlayer::Known{ticks_left:1,has_local_player:true});
    seen.active_tick();assert_eq!(seen.recent,RecentPlayer::Known{ticks_left:0,has_local_player:true});
    assert_eq!(known(seen).death,Some(death));seen.active_tick();
    assert_eq!(seen.recent,RecentPlayer::fresh_observed());
    let admitted=seen.window.admit(3.,false);
    seen.recent.observe(admitted,AdmittedSource::LocalPlayerOwnedWolf);
    assert_eq!(seen.recent.loot_player_credit(),Some(true));
    let higher=seen.window.admit(4.,false);assert_eq!(higher,Some(Admission::Difference(1.)));
    seen.recent.observe(higher,AdmittedSource::OtherKnown);assert_eq!(seen.recent.loot_player_credit(),Some(true));
    let higher=seen.window.admit(5.,false);seen.recent.observe(higher,AdmittedSource::Unknown);
    assert_eq!(seen.recent.loot_player_credit(),None);
    assert!(matches!(stage_farm_explosion(&world,Power::Ordinary,center,&body,seen),FarmExplosionAdmission::Unknown));
    for _ in 0..99{seen.active_tick();}
    assert!(matches!(stage_farm_explosion(&world,Power::Ordinary,center,&body,seen),FarmExplosionAdmission::Unknown));
    seen.active_tick();assert_eq!(known(seen).death,Some(death));
    let wrong=FarmReceiver{body_id:103,..seen};
    assert!(matches!(stage_farm_explosion(&world,Power::Ordinary,center,&body,wrong),FarmExplosionAdmission::Unknown));
    println!("CREEPER_GAME_FARM_CREDIT_OK actual_body=1 active100=1 ref_lingers_zero=1 rejected_no_refresh=1 wolf_owner=1 unknown_hold=1 source_creeper=1 no_player_advancement=1 no_implicit_removal=1");
}

#[cfg(feature="qa-creeper-farm-terminal")]
#[test]
fn creeper_game_damage_farm_melee_shared_receiver_window(){
    use crate::{mobs::{Mob,MobKind},math::Vec3};
    let original=Mob::new(MobKind::Cow,Vec3::ZERO,101);
    let first=stage_farm_player_contact(4.,&original,DamageWindow::default(),Vec3::new(1.,0.,0.)).unwrap();
    assert_eq!(first.receipt.admission,Some(Admission::Full(4.)));assert_eq!(first.body.health,6.);
    let weaker=stage_farm_player_contact(2.,&first.body,first.window,Vec3::new(0.,0.,1.)).unwrap();
    assert_eq!(weaker.receipt.admission,None);assert_eq!(weaker.body.health,6.);
    assert_eq!(weaker.body.vel,first.body.vel);assert_eq!(weaker.body.hurt_timer,first.body.hurt_timer);
    let higher=stage_farm_player_contact(6.,&first.body,first.window,Vec3::new(0.,0.,1.)).unwrap();
    assert_eq!(higher.receipt.admission,Some(Admission::Difference(2.)));assert_eq!(higher.body.health,4.);
    assert_eq!(higher.body.vel,first.body.vel);assert_eq!(higher.body.hurt_timer,first.body.hurt_timer);
    let geometry=Geometry{coverage:crate::creeper_game_effect::Coverage{visible:45,total:45},distance_fraction:0.5,raw_hp:6.,game_motion:[0.,0.,0.25]};
    let after=stage_unarmored_farm(geometry,&higher.body,higher.window).unwrap();
    assert_eq!(after.receipt.admission,None);assert_eq!(after.body.health,4.);
    assert_eq!(after.body.vel,higher.body.vel+Vec3::new(0.,0.,5.));
    assert_eq!(original.health,10.);
    println!("CREEPER_GAME_FARM_MELEE_WINDOW_OK real_body=1 rejected_no_motion=1 differential_no_repeat_contact=1 same_explosion_window=1 source_motion_separate=1");
}

#[cfg(feature="qa-farm-source-dimensions")]
#[test]
fn creeper_game_damage_farm_source_dimensions_actual_collision_and_presentation(){
    use crate::{mobs::{Mob,MobKind},math::Vec3};
    let points=[
        (MobKind::Cow,0.9f32,1.4f32,1.3f32,0.665f32),
        (MobKind::Pig,0.9,0.9,0.9f32*0.85,0.9f32*0.85*0.5),
        (MobKind::Sheep,0.9,1.3,1.235,1.235f32*0.5),
        (MobKind::Chicken,0.4,0.7,0.644,0.2975),
        (MobKind::Rabbit,0.4,0.5,0.425,0.2125),
    ];
    for(kind,width,height,eye,baby_eye)in points{
        let mut m=Mob::new(kind,Vec3::ZERO,231);
        assert!(!m.source_farm_dimensions_selected());
        let mut legacy_baby=m;legacy_baby.make_juvenile();assert_eq!(legacy_baby.visual_scale(),0.55);
        assert!(m.select_source_farm_dimensions());
        assert_eq!(source_farm_dimensions(kind,false),Some((width,height,eye)));
        assert_eq!(m.def().half_width,width*0.5);assert_eq!(m.def().height,height);assert_eq!(m.visual_scale(),1.);
        let b=m.aabb();assert_eq!(b.min.x,-width*0.5);assert_eq!(b.max.x,width*0.5);assert_eq!(b.max.y,height);
        m.make_juvenile();
        assert_eq!(source_farm_dimensions(kind,true),Some((width*0.5,height*0.5,baby_eye)));
        assert_eq!(m.def().half_width,width*0.25);assert_eq!(m.def().height,height*0.5);assert_eq!(m.visual_scale(),0.5);
        let b=m.aabb();assert_eq!(b.max.x,width*0.25);assert_eq!(b.max.y,height*0.5);
    }
    let mut wolf=Mob::new(MobKind::Wolf,Vec3::ZERO,233);let def=wolf.def();wolf.make_juvenile();
    assert_eq!(wolf.visual_scale(),0.55);assert_eq!(wolf.def().height,def.height*0.55);
    println!("CREEPER_GAME_FARM_SOURCE_DIMENSIONS_OK adults=5 juveniles=5 actual_aabb=10 visual_scale=1 explicit_baby_eyes=2 unrelated_wolf_unchanged=1 ordinary_babies_unchanged=5");
}
