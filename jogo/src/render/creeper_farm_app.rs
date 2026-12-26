//! Signed App bridge only. Farm receivers are staged against intact
//! world geometry and published in the same terminal transaction as
//! player effects and terrain. It is not a general Mob::hurt migration.
use super::*;
use crate::{creeper_farm_loot::{Catalog,DeathDraws,FarmCommitReceipt,commit_farm_receivers},
    creeper_game_damage::{FarmReceiver,FarmExplosionAdmission,stage_farm_explosion},
    creeper_game_effect::Power,slime_spawn::{SchedulerRandom,NaturalDraws}};
use std::collections::BTreeMap;

pub(super) struct FarmScope{
    pub receivers:BTreeMap<u64,FarmReceiver>,
    pub catalog:Option<Catalog>,
    pub do_mob_loot:bool,
    pub observed_fire:BTreeMap<u64,bool>,
}
pub(super) struct StagedFarm{
    pub bodies:Vec<Mob>,pub receivers:BTreeMap<u64,FarmReceiver>,
    pub ground:Vec<DroppedItem>,pub orbs:Vec<XpOrb>,pub receipt:FarmCommitReceipt,
}
impl FarmScope{
    pub(super) fn tick_active(&mut self,app:&App){
        for(&id,r)in self.receivers.iter_mut(){
            if app.mobs.iter().find(|m|m.id==id).is_some_and(|m|{
                let p=m.pos.block_pos();app.world.is_resident(p)&&app.streamer.is_active(ChunkPos::from_world(p.x,p.z))
            }){r.active_tick();}
        }
    }
    pub(super) fn prepare(&self,app:&App,power:Power,center:Vec3,source:u64,tick:u64)->Option<StagedFarm>{
        let mut draws=BTreeMap::new();
        // Signed bounded receiver subset only; compute the required
        // immutable draws from actual lethal candidates. Production
        // global sequence ownership is deliberately not inferred.
        if self.receivers.len()>64{return None;}
        for(&id,&r)in &self.receivers{
            let body=app.mobs.iter().find(|m|m.id==id)?;
            let stage=match stage_farm_explosion(&app.world,power,center,body,r){
                FarmExplosionAdmission::Outside=>continue,
                FarmExplosionAdmission::Unknown=>return None,
                FarmExplosionAdmission::Known(s)=>s,
            };
            println!("CREEPER_FARM_ACTUAL_RECEIVER id={id} center={center:?} pos={:?} hp_before={} raw={} hp_after={} died={}",body.pos,body.health,stage.hit.receipt.adjusted_raw,stage.hit.body.health,stage.hit.receipt.died);
            if let Some(death)=stage.death.filter(|_|self.do_mob_loot){
                let p=body.pos.block_pos();
                let mut rng=SchedulerRandom::for_chunk(app.world.seed^source^id^0x8a7f56c1,tick,ChunkPos::from_world(p.x,p.z));
                let a=u64::from(rng.bounded(1<<21)?);let b=u64::from(rng.bounded(1<<21)?);let c=u64::from(rng.bounded(1<<22)?);
                let xp=if death.player_xp_credit_eligible{Some(1+rng.bounded(3)?)}else{None};
                draws.insert(id,DeathDraws{seed:(a<<43)|(b<<22)|c,observed_on_fire:*self.observed_fire.get(&id)?,xp_amount:xp});
            }
        }
        let(mut bodies,mut receivers,mut ground,mut orbs)=(app.mobs.clone(),self.receivers.clone(),app.drops.clone(),app.orbs.clone());
        let receipt=commit_farm_receivers(&app.world,power,center,&mut bodies,&mut receivers,self.catalog.as_ref(),self.do_mob_loot,&draws,&app.items,&mut ground,&mut orbs)?;
        Some(StagedFarm{bodies,receivers,ground,orbs,receipt})
    }
}

pub fn creeper_farm_process_proof()->Result<(),String>{
    use crate::{block::{AIR,STONE,TORCH},creeper_game_block_commit::TerrainRule,creeper_game_damage::AdmittedSource,
        damage_window::DamageWindow};
    use super::{creeper_tick_app::Probe,creeper_terminal_app::TerminalEffects};
    let root=crate::launch_root::ordinary_end_root().ok_or("ordinary launch required")?;
    let marker=root.join("qa-creeper-farm-terminal-proof.txt");
    if !marker.symlink_metadata().is_ok_and(|m|m.file_type().is_file())
        ||std::fs::read(&marker).ok().as_deref()!=Some(b"TECHCRAFT CREEPER FARM TERMINAL DISPOSABLE 1\n"){return Err("disposable marker required".into());}
    let worlds=root.join("mundos");
    if !std::fs::read_dir(&worlds).is_ok_and(|mut d|d.next().is_none()){return Err("empty disposable worlds required".into());}
    let build=||Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("farm-terminal-audio.cfg"))));
    let mut a=build();
    if !a.create_world_with_proof(&worlds,"Ordinary Creeper farm terminal control",201,GameMode::Survival,None)?{return Err(a.error_message.clone());}
    let entry=a.current_world.clone().ok_or("missing ordinary world")?;
    a.eco=None;a.eco_texto=None;a.screen=ShellScreen::Playing;a.settings.difficulty=crate::shell::Difficulty::Normal;
    a.player=Player::new(Vec3::new(9.5,250.,8.5));a.player.yaw=-std::f32::consts::FRAC_PI_2;a.player.pitch=-0.28;
    a.player.on_ground=true;a.reset_streaming_around_player();
    a.mobs.clear();a.drops.clear();a.orbs.clear();
    for x in 0..16{for z in 0..16{a.world.set_block_quiet(IVec3::new(x,249,z),STONE);
        for y in 250..255{a.world.set_block_quiet(IVec3::new(x,y,z),AIR);}}}
    assert!(a.streamer.is_active(ChunkPos::new(0,0)));
    let center=Vec3::new(8.5,250.,8.5);
    let mut cow=Mob::new(MobKind::Cow,Vec3::new(11.5,250.,8.5),101);cow.farm_kept=true;
    let mut sheep=Mob::new(MobKind::Sheep,Vec3::new(8.5,250.,11.5),103);sheep.farm_kept=true;sheep.restore_sheared(true);
    let mut pig=Mob::new(MobKind::Pig,Vec3::new(14.3,250.,8.5),105);pig.farm_kept=true;
    let mut receiver=FarmReceiver::fresh_observed(&cow);
    a.mobs.extend([cow,sheep,pig]);
    // Actual App melee ray, not a synthetic health reduction. This
    // disposable proof owns the fresh window and records that one
    // verified admitted hit. The normal melee loop is not migrated yet.
    a.survival.inventory.selected=8;a.survival.inventory.slots[8]=None;
    assert!(a.attack_tick());let wounded=a.mobs.iter().find(|m|m.id==cow.id).unwrap();
    assert_eq!(wounded.health,cow.health-1.);
    let hit=receiver.window.admit(cow.health-wounded.health,false);
    receiver.recent.observe(hit,AdmittedSource::LocalPlayer);
    assert_eq!(receiver.recent.loot_player_credit(),Some(true));
    let mut scope=FarmScope{
        receivers:BTreeMap::from([(cow.id,receiver),(sheep.id,FarmReceiver::fresh_observed(&sheep)),(pig.id,FarmReceiver::fresh_observed(&pig))]),
        catalog:Some(crate::creeper_farm_loot::signed_process_fixture()?),do_mob_loot:true,
        observed_fire:BTreeMap::from([(cow.id,false),(sheep.id,false),(pig.id,false)]),
    };
    a.player=Player::new(Vec3::new(6.5,250.,8.5));a.player.yaw=-std::f32::consts::FRAC_PI_2;a.player.on_ground=true;
    let before:Vec<_>=a.mobs.iter().map(|m|(m.id,m.health,m.vel)).collect();let before_receivers=scope.receivers.clone();
    let hp=a.survival.health;let mut window=DamageWindow::default();
    let unknown=center.block_pos();a.world.set_block_quiet(unknown,TORCH);
    assert!(a.apply_creeper_terminal_inner(931,center,3,11,&mut window,TerrainRule::Change,None,Some(&mut scope)).is_none());
    assert_eq!(a.mobs.iter().map(|m|(m.id,m.health,m.vel)).collect::<Vec<_>>(),before);
    assert_eq!(scope.receivers,before_receivers);assert_eq!(a.survival.health,hp);
    assert!(a.drops.is_empty()&&a.orbs.is_empty());assert_eq!(a.world.get_block(unknown),TORCH);assert_eq!(window,DamageWindow::default());
    a.world.set_block_quiet(unknown,AIR);
    // Actual native source, real right-click latch and completed clock.
    let mut source=Mob::new(MobKind::Creeper,center,931);
    let mut rng=SchedulerRandom::for_chunk(201,12,ChunkPos::new(0,0));assert!(crate::creeper_finalize::apply(&mut source,&mut rng));
    source.positive_ordinary_spawn();assert!(source.begin_native_creeper_room(1));a.mobs.push(source);
    let mut effects=TerminalEffects::new(TerrainRule::Keep);effects.farm=Some(scope);
    a.creeper_tick_probe=Some(Probe::for_room(931,effects));
    a.survival.inventory.slots[0]=Some(ItemStack::new(&a.items,crate::item::ITEM_SHIELD,1));
    a.survival.inventory.slots[1]=Some(ItemStack::new(&a.items,crate::item::ITEM_FLINT_AND_STEEL,1));
    a.survival.inventory.selected=1;a.use_right(true);assert_eq!(a.survival.inventory.held().unwrap().durability,Some(63));
    a.survival.inventory.selected=0;a.mouse_right=true;a.use_right(true);
    for _ in 0..5{a.shield.advance_hands(&a.survival,0.05);}
    for _ in 0..29{a.advance_native_world_clock(0.05);}
    assert!(a.mobs.iter().any(|m|m.id==931));assert!(a.drops.is_empty()&&a.orbs.is_empty());
    a.advance_native_world_clock(0.05);
    let result=a.creeper_tick_probe.as_ref().unwrap().effects.as_ref().unwrap().receipts.last().unwrap().as_ref().ok_or("actual farm terminal refused")?;
    let farm=result.farm.as_ref().ok_or("no actual farm stage")?;
    assert_eq!(farm.deaths,vec![101,103]);assert_eq!(farm.struck,vec![101,103,105]);assert_eq!(farm.drops,2);
    assert!((1..=3).contains(&farm.xp_points));assert!(result.blocked&&result.destroyed.is_empty());
    assert_eq!(a.survival.health,hp);assert!(a.mobs.iter().all(|m|!matches!(m.id,101|103|931)));
    assert_eq!(a.world.get_block(IVec3::new(8,249,8)),STONE);
    let live=a.mobs.iter().find(|m|m.id==105).ok_or("surviving pig missing")?;
    let remaining=live.health;assert!(remaining>0.&&remaining<pig.health);
    let drops=a.drops.clone();let xp=a.orbs.clone();assert_eq!(drops.len(),2);assert_eq!(xp.iter().map(|o|o.amount).sum::<u32>(),farm.xp_points);
    a.advance_native_world_clock(0.10);assert_eq!(a.drops,drops);assert_eq!(a.orbs,xp);
    a.mouse_right=false;assert!(a.save_game(),"{}",a.error_message);
    drop(a);let mut cold=build();cold.current_world=Some(entry.clone());cold.load_save_from(&entry.save_path)?;
    assert_eq!(cold.drops,drops);assert_eq!(cold.orbs,xp);
    assert!(cold.mobs.iter().all(|m|!matches!(m.id,101|103|931)));
    assert_eq!(cold.mobs.iter().find(|m|m.id==105).ok_or("cold pig missing")?.health,remaining);
    assert!(cold.creeper_tick_probe.is_none());
    println!("CREEPER_FARM_APP_OK actual_melee=1 native_latch_terminal=1 two_deaths=1 one_survivor=1 player_shield=1 actual_ground=1 credited_xp_only=1 terrain_unknown_atomic=1 no_replay=1 cold_save=1 signed_only=1");
    Ok(())
}
