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
    if player.is_dead()||!player.health.is_finite()||player.mode.is_creative()||!geometry.game_motion.into_iter().all(f64::is_finite){return None;}
    let adjusted=scaled_player_hp(geometry.raw_hp,difficulty)?;
    let mut receipt=Receipt{adjusted_raw:adjusted,admission:None,reduced:0.,absorbed:0.,health_loss:0.,died:false,motion:geometry.game_motion};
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
    let (reduced,died)=player.damage_reduced_game_explosion(amount,items);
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
    use crate::{mobs::MobKind,math::Vec3,alchemy::EffectKind};
    // Exclude equipment-bearing, ecological projection, mount and
    // absorption-bearing bodies. Their state is not this contract.
    if !matches!(original.kind,MobKind::Cow|MobKind::Sheep|MobKind::Pig|MobKind::Chicken|MobKind::Rabbit)
        ||original.eco_id.is_some()||original.pig_saddled()||original.effects.has(EffectKind::Absorption)
        ||!original.health.is_finite()||original.health<=0.||original.health>original.def().max_health
        ||!crate::vehicle::finite(original.vel)
        ||!geometry.raw_hp.is_finite()||geometry.raw_hp<=0.
        ||!geometry.game_motion.into_iter().all(f64::is_finite){return None;}
    let mut body=*original;let mut window=window;
    let admission=window.admit(geometry.raw_hp,false);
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
    let move_by=geometry.game_motion.map(|v|(v*20.)as f32);
    body.vel=body.vel+Vec3::new(move_by[0],move_by[1],move_by[2]);
    if !crate::vehicle::finite(body.vel){return None;}
    let receipt=Receipt{adjusted_raw:geometry.raw_hp,admission,reduced,absorbed:0.,
        health_loss:original.health-body.health,died:body.health==0.,motion:geometry.game_motion};
    Some(PassiveStage{body,window,receipt})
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

/// Adult source dimensions from Java 1.21.1 EntityType registration.
/// Never replace an engine body AABB just for a damage calculation:
/// an unmatched collision shape or age is explicitly unsupported.
pub(crate) fn adult_farm_geometry(world:&crate::world::World,power:crate::creeper_game_effect::Power,
    center:crate::math::Vec3,body:&crate::mobs::Mob)->crate::creeper_game_effect::Admission{
    use crate::{mobs::MobKind,creeper_game_effect::{Admission as Geometric, classify_actual_geometry}};
    let (width,height,eye):(f32,f32,f32)=match body.kind{
        MobKind::Cow=>(0.9,1.4,1.3),
        MobKind::Sheep=>(0.9,1.3,1.235),
        MobKind::Pig=>(0.9,0.9,0.9f32*0.85),
        MobKind::Chicken=>(0.4,0.7,0.644),
        MobKind::Rabbit=>(0.4,0.5,0.5f32*0.85),
        _=>return Geometric::Unknown,
    };
    let def=body.def();
    if body.is_juvenile()||def.half_width!=width*0.5||def.height!=height{return Geometric::Unknown;}
    // Default knockback-resistance is zero for the supported body kinds.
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
    // Rabbit's current collision width is 0.5, but source is 0.4.
    // A fake narrower receipt must not masquerade as actual geometry.
    let rabbit=Mob::new(MobKind::Rabbit,feet,102);
    assert_eq!(adult_farm_geometry(&w,Power::Ordinary,center,&rabbit),Geometric::Unknown);
    println!("CREEPER_GAME_FARM_GEOMETRY_OK adults=4 source_eye_height=1 actual_aabb=1 juvenile_mismatch_refused=4 rabbit_width_mismatch_refused=1");
}
