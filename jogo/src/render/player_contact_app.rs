//! Opt-in disposable carrier: actual Zombie melee and identified
//! Skeleton arrow events share the existing Creeper terminal window.
//! Other source families remain on their old path and invalidate this
//! narrow witness rather than silently inheriting unknown history.
use super::*;
use crate::{mobs::MobOutcome,player_contact_damage::{Contact,ContactKind,stage_contact},
    damage_window::Admission,creeper_game_damage::Receipt,shield::ShieldBlock,
    slime_spawn::{SchedulerRandom,NaturalDraws}};
#[derive(Clone,Copy,Debug)]
pub(super) struct Record{pub source:u64,pub contact:ContactKind,pub damage:Receipt,pub blocked:bool}
pub(super) struct Scope{zombie:u64,skeleton:u64,hp:u32,absorption:u32,invalid:bool,sequence:u64,pub records:Vec<Record>}
impl Scope{
    pub(super) fn new(zombie:u64,skeleton:u64,state:&SurvivalState)->Self{Self{zombie,skeleton,hp:state.health.to_bits(),absorption:state.absorption().to_bits(),invalid:false,sequence:0,records:Vec::new()}}
    pub(super) fn check(&mut self,state:&SurvivalState)->bool{
        if !state.health.is_finite()||state.health.to_bits()!=self.hp||state.absorption().to_bits()!=self.absorption{self.invalid=true;}
        !self.invalid
    }
    pub(super) fn witness(&mut self,state:&SurvivalState){self.hp=state.health.to_bits();self.absorption=state.absorption().to_bits();}
}
impl App{
    /// Called before legacy aggregate shield/damage processing. The
    /// body ID is captured by the actual melee producer; fangs, beams,
    /// poison and other contact families are intentionally unclassified.
    pub(super) fn apply_shared_zombie_strikes(&mut self,outcome:&mut MobOutcome){
        if outcome.player_strikes.is_empty()&&outcome.player_damage==0.{return;}
        let Some(mut probe)=self.creeper_tick_probe.take()else{return;};
        self.apply_shared_zombie_strikes_inner(&mut probe,outcome);
        self.creeper_tick_probe=Some(probe);
    }
    fn apply_shared_zombie_strikes_inner(&mut self,probe:&mut super::creeper_tick_app::Probe,outcome:&mut MobOutcome){
        let Some(effects)=probe.effects.as_mut()else{return;};let Some(scope)=effects.contact.as_mut()else{return;};
        if !scope.check(&self.survival){return;}
        if outcome.player_strikes.is_empty()||outcome.player_strikes.len()>32
            ||scope.records.len().saturating_add(outcome.player_strikes.len())>128
            ||outcome.player_damage!=outcome.player_strikes.iter().map(|h|h.damage).sum::<f32>()
            ||outcome.player_wither_secs!=0.||!self.mobs.iter().any(|m|m.id==scope.zombie&&m.kind==MobKind::Zombie&&m.health>0.)
            ||outcome.player_strikes.iter().any(|h|h.identified_zombie!=Some(scope.zombie)||h.husk_unarmed||h.cave_spider_bite||h.wither_secs!=0.){
            scope.invalid=true;return;
        }
        let(mut player,mut shield,mut window)=(self.survival.clone(),self.shield,effects.window);
        let mut staged=Vec::new();let mut sequence=scope.sequence;
        for hit in &outcome.player_strikes{
            sequence+=1;
            let at=hit.source.block_pos();
            let mut rng=SchedulerRandom::for_chunk(self.world.seed^scope.zombie^0x2a810ea1,sequence,ChunkPos::from_world(at.x,at.z));
            let contact=Contact{kind:ContactKind::HostileLivingMelee,raw_hp:hit.damage,source_pos:hit.source};
            let Some(next)=stage_contact(&player,shield,window,&self.items,self.settings.difficulty,self.player.yaw,self.player.pos,contact,||rng.unit())else{scope.invalid=true;return;};
            player=next.player;shield=next.shield;window=next.window;
            staged.push((next.receipt,next.block,hit.knockback));
        }
        self.survival=player;self.shield=shield;effects.window=window;scope.sequence=sequence;scope.witness(&self.survival);
        for(damage,block,motion)in staged{
            let blocked=matches!(block,ShieldBlock::Blocked{..});
            if let ShieldBlock::Blocked{broke}=block{self.audio.play(if broke{Sound::ShieldBreak}else{Sound::ShieldBlock},0.65);}
            // Existing game motion only on the full positive admission;
            // it is not a verified Java contact knockback implementation.
            if matches!(damage.admission,Some(Admission::Full(_))){self.player.knockback=self.player.knockback+motion;}
            scope.records.push(Record{source:scope.zombie,contact:ContactKind::HostileLivingMelee,damage,blocked});
        }
        outcome.player_strikes.clear();outcome.player_damage=0.;outcome.player_knockback=Vec3::ZERO;outcome.player_wither_secs=0.;
    }
    /// Actual projectile collision adapter. Return Some only when this
    /// one signed nonpiercing, non-tipped source has been handled.
    pub(super) fn try_shared_skeleton_arrow(&mut self,p:&crate::endgame::Projectile,before:Vec3)->Option<bool>{
        let mut probe=self.creeper_tick_probe.take()?;
        let result=self.try_shared_skeleton_arrow_inner(&mut probe,p,before);
        self.creeper_tick_probe=Some(probe);result
    }
    fn try_shared_skeleton_arrow_inner(&mut self,probe:&mut super::creeper_tick_app::Probe,p:&crate::endgame::Projectile,before:Vec3)->Option<bool>{
        let effects=probe.effects.as_mut()?;let scope=effects.contact.as_mut()?;
        if !scope.check(&self.survival){return None;}
        if p.kind!=crate::endgame::ProjectileKind::SkeletonArrow||p.origin!=(crate::endgame::ProjectileOrigin::Mob{kind:MobKind::Skeleton,id:scope.skeleton})
            ||p.arrow_effect.is_some()||p.creative_owner||scope.records.len()>=128
            ||!self.mobs.iter().any(|m|m.id==scope.skeleton&&m.kind==MobKind::Skeleton&&m.health>0.){scope.invalid=true;return None;}
        let sequence=scope.sequence+1;let at=before.block_pos();
        let mut rng=SchedulerRandom::for_chunk(self.world.seed^scope.skeleton^0x5e27aaa1,sequence,ChunkPos::from_world(at.x,at.z));
        let contact=Contact{kind:ContactKind::HostileLivingArrowNonPiercing,raw_hp:p.damage,source_pos:before};
        let Some(next)=stage_contact(&self.survival,self.shield,effects.window,&self.items,self.settings.difficulty,
            self.player.yaw,self.player.pos,contact,||rng.unit())else{scope.invalid=true;return None;};
        let blocked=matches!(next.block,ShieldBlock::Blocked{..});
        self.survival=next.player;self.shield=next.shield;effects.window=next.window;scope.sequence=sequence;scope.witness(&self.survival);
        if let ShieldBlock::Blocked{broke}=next.block{self.audio.play(if broke{Sound::ShieldBreak}else{Sound::ShieldBlock},0.65);}
        if matches!(next.receipt.admission,Some(Admission::Full(_)))&&next.receipt.health_loss>0.{
            let dir=Vec3::new(p.vel.x,0.,p.vel.z).normalized();
            self.player.knockback=self.player.knockback+dir*1.8;self.audio.play(Sound::Hurt,0.55);
        }
        scope.records.push(Record{source:scope.skeleton,contact:ContactKind::HostileLivingArrowNonPiercing,damage:next.receipt,blocked});
        Some(blocked)
    }
}

#[cfg(feature="qa-contact-hostile-archive")]
pub(super) fn signed_archive_path(path:&Path)->bool{
    #[cfg(feature="qa-general60-stage")]
    if super::general60_stage::signed_contact_path(path){return true;}

    let Some(root)=crate::launch_root::ordinary_end_root()else{return false;};
    let marker=root.join("qa-player-contact-proof.txt");
    let Ok(meta)=path.symlink_metadata()else{return false;};
    if !meta.file_type().is_file(){return false;}
    #[cfg(windows)] {use std::os::windows::fs::MetadataExt;if meta.file_attributes()&0x400!=0{return false;}}
    marker.symlink_metadata().is_ok_and(|m|m.file_type().is_file())
        &&std::fs::read(&marker).ok().as_deref()==Some(b"TECHCRAFT PLAYER CONTACT DISPOSABLE 1\n")
        &&java_end_runtime::ordinary_path(path)
        &&path.parent().and_then(Path::parent).and_then(|p|p.canonicalize().ok())==root.join("mundos").canonicalize().ok()
}
pub fn player_contact_process_proof()->Result<(),String>{
    use crate::{block::{AIR,STONE},creeper_game_block_commit::TerrainRule,endgame::{Projectile,ProjectileKind,ProjectileOrigin}};
    use super::{creeper_tick_app::Probe,creeper_terminal_app::TerminalEffects};
    let root=crate::launch_root::ordinary_end_root().ok_or("ordinary launch required")?;
    let marker=root.join("qa-player-contact-proof.txt");
    if !marker.symlink_metadata().is_ok_and(|m|m.file_type().is_file())
        ||std::fs::read(&marker).ok().as_deref()!=Some(b"TECHCRAFT PLAYER CONTACT DISPOSABLE 1\n"){return Err("disposable marker required".into());}
    let worlds=root.join("mundos");
    if !std::fs::read_dir(&worlds).is_ok_and(|mut d|d.next().is_none()){return Err("empty disposable worlds required".into());}
    let mut a=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("player-contact-audio.cfg"))));
    if !a.create_world_with_proof(&worlds,"Ordinary shared hostile contact control",219,GameMode::Survival,None)?{return Err(a.error_message.clone());}
    a.eco=None;a.eco_texto=None;a.screen=ShellScreen::Playing;a.grabbed=true;a.loading=None;a.settings.difficulty=crate::shell::Difficulty::Normal;
    a.player=Player::new(Vec3::new(6.5,250.,8.5));a.player.yaw=-std::f32::consts::FRAC_PI_2;a.player.on_ground=true;
    a.reset_streaming_around_player();a.mobs.clear();a.drops.clear();a.orbs.clear();
    for x in 0..16{for z in 0..16{a.world.set_block_quiet(IVec3::new(x,249,z),STONE);
        for y in 250..255{a.world.set_block_quiet(IVec3::new(x,y,z),AIR);}}}
    let center=Vec3::new(8.5,250.,8.5);
    let mut source=Mob::new(MobKind::Creeper,center,931);
    let mut rng=SchedulerRandom::for_chunk(219,11,ChunkPos::new(0,0));assert!(crate::creeper_finalize::apply(&mut source,&mut rng));
    source.positive_ordinary_spawn();assert!(source.begin_native_creeper_room(1));a.mobs.push(source);
    let mut effects=TerminalEffects::new(TerrainRule::Keep);effects.contact=Some(Scope::new(111,113,&a.survival));
    a.creeper_tick_probe=Some(Probe::for_room(931,effects));
    a.survival.inventory.slots[0]=Some(ItemStack::new(&a.items,crate::item::ITEM_SHIELD,1));
    a.survival.inventory.slots[1]=Some(ItemStack::new(&a.items,crate::item::ITEM_FLINT_AND_STEEL,1));
    a.survival.inventory.selected=1;a.use_right(true);assert_eq!(a.survival.inventory.held().unwrap().durability,Some(63));
    for _ in 0..25{a.advance_native_world_clock(0.05);}
    a.player=Player::new(Vec3::new(4.5,250.,8.5));a.player.yaw=-std::f32::consts::FRAC_PI_2;a.player.on_ground=true;
    let mut zombie=Mob::new(MobKind::Zombie,Vec3::new(3.2,250.,8.5),111);zombie.attack_cooldown=0.;
    let mut skeleton=Mob::new(MobKind::Skeleton,Vec3::new(14.5,250.,8.5),113);skeleton.shoot_cooldown=100.;
    #[cfg(feature="qa-contact-hostile-archive")]
    assert!(zombie.mark_contact_hostile_archive()&&skeleton.mark_contact_hostile_archive());
    assert_eq!(zombie.id,111);assert_eq!(skeleton.id,113);a.mobs.extend([zombie,skeleton]);
    let hp=a.survival.health;
    a.update(0.05);
    let scope=a.creeper_tick_probe.as_ref().unwrap().effects.as_ref().unwrap().contact.as_ref().unwrap();
    assert_eq!(scope.records.len(),1,"actual Zombie strike missing: {:?}",scope.records);
    assert_eq!(scope.records[0].source,111);assert_eq!(scope.records[0].contact,ContactKind::HostileLivingMelee);
    assert_eq!(scope.records[0].damage.admission,Some(Admission::Full(3.)));assert!(!scope.records[0].blocked);
    assert_eq!(a.survival.health,hp-3.);
    assert!(!scope.invalid);
    fn fire(a:&mut App,raw:f32,origin:ProjectileOrigin){
        let start=a.player.pos+Vec3::new(1.2,1.0,0.);
        let p=Projectile::new(ProjectileKind::SkeletonArrow,start,Vec3::new(-20.,0.,0.),raw).with_origin(origin);
        a.endgame.projectiles.push(p);a.tick_projectiles(0.1,true);
    }
    let origin=ProjectileOrigin::Mob{kind:MobKind::Skeleton,id:113};
    let kb=a.player.knockback;fire(&mut a,2.,origin);
    let scope=a.creeper_tick_probe.as_ref().unwrap().effects.as_ref().unwrap().contact.as_ref().unwrap();
    assert_eq!(scope.records.len(),2);
    assert_eq!(scope.records[1].source,113);assert_eq!(scope.records[1].contact,ContactKind::HostileLivingArrowNonPiercing);
    assert_eq!(scope.records[1].damage.admission,None);assert_eq!(a.survival.health,hp-3.);assert_eq!(a.player.knockback,kb);

    // Real frontal shield and existing projectile deflection path; no
    // new hurt-window admission from the blocked positive contact.
    a.survival.inventory.selected=0;a.mouse_right=true;a.use_right(true);
    for _ in 0..5{a.shield.advance_hands(&a.survival,0.05);}
    let shield=a.survival.inventory.held().unwrap();fire(&mut a,4.,origin);
    let scope=a.creeper_tick_probe.as_ref().unwrap().effects.as_ref().unwrap().contact.as_ref().unwrap();
    assert_eq!(scope.records.len(),3);assert!(scope.records[2].blocked);assert!(scope.records[2].damage.admission.is_none());
    assert!(a.survival.inventory.held().unwrap().durability<shield.durability);
    assert!(a.endgame.projectiles.iter().any(|p|p.kind==ProjectileKind::PlayerArrow&&p.origin==ProjectileOrigin::Player));
    assert_eq!(a.survival.health,hp-3.);
    a.mouse_right=false;a.survival.inventory.selected=1;a.player.knockback=Vec3::ZERO;
    for _ in 0..5{if a.mobs.iter().all(|m|m.id!=931){break;}a.advance_native_world_clock(0.05);}
    let effects=a.creeper_tick_probe.as_ref().unwrap().effects.as_ref().unwrap();
    let terminal=effects.receipts.last().unwrap().as_ref().ok_or("native terminal refused")?;
    let hit=terminal.player.ok_or("actual terminal geometry missing")?;
    assert!(matches!(hit.admission,Some(Admission::Difference(d)) if d>0.));
    assert_eq!(a.survival.health,hp-3.-hit.health_loss);assert!(!terminal.blocked&&terminal.destroyed.is_empty());
    assert!(a.mobs.iter().all(|m|m.id!=931));assert!(!effects.contact.as_ref().unwrap().invalid);
    assert_eq!(effects.contact.as_ref().unwrap().records.len(),3);
    // External unobserved damage is not silently accepted into that window.
    a.survival.health-=0.25;
    let previous=a.creeper_tick_probe.as_ref().unwrap().effects.as_ref().unwrap().window;
    fire(&mut a,1.,origin);
    let effects=a.creeper_tick_probe.as_ref().unwrap().effects.as_ref().unwrap();
    assert!(effects.contact.as_ref().unwrap().invalid);assert_eq!(effects.window,previous);
    println!("PLAYER_CONTACT_APP_OK actual_zombie_ai=1 actual_arrow_collision=1 weaker_refused=1 shield_deflection_existing=1 actual_terminal_difference=1 external_hp_refused=1 signed_only=1");
    #[cfg(feature="qa-contact-hostile-archive")]
    {
        let entry=a.current_world.clone().ok_or("missing ordinary contact entry")?;
        let before=crate::contact_hostile_archive::snapshot(Dimension::Overworld,&a.mobs).ok_or("marked body snapshot failed")?;
        assert_eq!(before.len(),2);let hp=a.survival.health;
        a.endgame.projectiles.clear();a.mouse_right=false;
        assert!(a.save_game(),"{}",a.error_message);
        assert!(save::contact_hostile_header(&entry.save_path));
        drop(a);
        let mut cold=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("player-contact-audio.cfg"))));
        cold.current_world=Some(entry.clone());
        // Archive is not a generic ordinary-world entry point.
        let moved=marker.with_extension("bak");std::fs::rename(&marker,&moved).map_err(|e|e.to_string())?;
        let refused=cold.load_save_from(&entry.save_path).is_err();
        std::fs::rename(&moved,&marker).map_err(|e|e.to_string())?;
        assert!(refused);
        cold.load_save_from(&entry.save_path)?;
        assert_eq!(crate::contact_hostile_archive::snapshot(Dimension::Overworld,&cold.mobs),Some(before));
        assert_eq!(cold.survival.health,hp);assert!(cold.creeper_tick_probe.is_none());
        println!("CONTACT_HOSTILE_ARCHIVE_APP_OK actual_save=1 signed_path_refused_without_marker=1 cold_bodies=2 hp=1 transient_scope_reset=1");
    }
    Ok(())
}
