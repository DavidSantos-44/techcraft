//! Candidate actual interaction path. This feature is not a preview until
//! the native fuse tick and world terminal effect are integrated.
use super::*;
impl App {
    pub(super) fn use_native_creeper_flint(&mut self, eye:Vec3, dir:Vec3)->bool{
        if self.screen!=ShellScreen::Playing||self.loading.is_some()||self.eco.is_some()
            ||self.held_stack().is_none_or(|s|s.item!=crate::item::ITEM_FLINT_AND_STEEL)
            ||!self.ordinary_endermite_scope()||self.survival.is_dead(){return false;}
        // Base Java entity-interaction reach, with existing TechCraft
        // collision geometry (which also terminates at missing chunks).
        let reach=if self.survival.mode.is_creative(){5.}else{3.};
        if !crate::vehicle::finite(eye)||!crate::vehicle::finite(dir){return false;}
        let Some((index,distance))=self.mobs.iter().enumerate()
            .filter(|(_,m)|m.health>0.&&self.world.is_resident(m.pos.block_pos()))
            .filter_map(|(i,m)|crate::mobs::ray_hit_mob(m,eye,dir,reach).map(|d|(i,d)))
            .min_by(|a,b|a.1.total_cmp(&b.1).then_with(||a.0.cmp(&b.0))) else{return false;};
        if crate::raycast::raycast_collision(&self.world,eye,dir,reach).is_some_and(|hit|hit.distance<=distance){return false;}
        if !crate::creeper_native_archive::confirmed(&self.mobs[index]){return false;}
        #[cfg(feature="qa-creeper-ordinary-ignite-guard")]
        {
            // A native body in a normal world has persistent latch
            // storage but no actual terminal consumer. Do not spend
            // the held item, mutate the latch, or fall through to a
            // block behind the entity. Only a bound exact signed
            // room with its selected body and terminal scope can
            // perform the existing transaction.
            let m=&self.mobs[index];
            let admitted=self.world.dimension==Dimension::Overworld&&self.native_clock.is_some()&&
                self.survival.mode==GameMode::Survival&&self.streamer.is_active(ChunkPos::from_world(m.pos.block_pos().x,m.pos.block_pos().z))&&
                self.creeper_tick_probe.as_ref().is_some_and(|p|p.accepts_signed_manual_ignition(m.id));
            if !admitted{
                crate::diag::warn("Ignicao manual de Creeper indisponivel neste mundo; isqueiro preservado.");
                return true; // handled entity click, not a successful ignition
            }
        }
        let Some(_receipt)=crate::creeper_ignite_held::use_flint(&mut self.mobs[index],&mut self.survival,&self.items)else{
            #[cfg(feature="qa-creeper-ordinary-ignite-guard")] {return true;}
            #[cfg(not(feature="qa-creeper-ordinary-ignite-guard"))] return false;
        };
        self.viewmodel.trigger_swing();
        // The native ignition sound is a distinct future local sound
        // event; do not substitute the fuse hiss or another audio asset.
        true
    }
}
pub fn creeper_ignite_process_proof()->Result<(),String>{
    let root=crate::launch_root::ordinary_end_root().ok_or("Ordinary launch required")?;
    let marker=root.join("qa-creeper-ignite-proof.txt");
    if !marker.symlink_metadata().is_ok_and(|m|m.file_type().is_file())
        ||std::fs::read(&marker).ok().as_deref()!=Some(b"TECHCRAFT CREEPER IGNITE DISPOSABLE 1\n"){return Err("Disposable marker required".into());}
    let worlds=root.join("mundos");
    if !std::fs::read_dir(&worlds).is_ok_and(|mut d|d.next().is_none()){return Err("Empty disposable worlds required".into());}
    let mut a=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("creeper-ignite-audio.cfg"))));
    let seed=199;
    if !a.create_world_with_proof(&worlds,"Ordinary ignition control",seed,GameMode::Survival,None)?{return Err(a.error_message.clone());}
    let entry=a.current_world.clone().ok_or("No ordinary world")?;
    a.eco=None;a.eco_texto=None;a.screen=ShellScreen::Playing;a.mobs.clear();
    a.world.ensure_chunk(ChunkPos::new(0,0));
    for x in 1..10{for z in 1..10{
        a.world.set_block_quiet(IVec3::new(x,249,z),crate::block::STONE);
        for y in 250..254{a.world.set_block_quiet(IVec3::new(x,y,z),crate::block::AIR);}
    }}
    a.player=Player::new(Vec3::new(2.5,250.,4.5));a.player.yaw=-std::f32::consts::FRAC_PI_2;a.player.pitch=0.;a.player.on_ground=true;
    a.survival.inventory.selected=0;
    let mut stack=ItemStack::new(&a.items,crate::item::ITEM_FLINT_AND_STEEL,1);stack.durability=Some(3);
    a.survival.inventory.slots[0]=Some(stack);
    let mut m=Mob::new(MobKind::Creeper,Vec3::new(5.5,250.,4.5),913);
    let mut rng=crate::slime_spawn::SchedulerRandom::for_chunk(seed,11,ChunkPos::new(0,0));
    assert!(crate::creeper_finalize::apply(&mut m,&mut rng));m.positive_ordinary_spawn();
    a.mobs.push(m);
    let unlit=|a:&App|!a.mobs[0].native_creeper_fuse_state().unwrap().ignited;
    let wear=|a:&App|a.survival.inventory.held().and_then(|s|s.durability);
    let wall=IVec3::new(4,251,4);a.world.set_block_quiet(wall,crate::block::STONE);
    a.use_right(true);assert!(unlit(&a));assert_eq!(wear(&a),Some(3));a.world.set_block_quiet(wall,crate::block::AIR);
    a.mobs.push(Mob::new(MobKind::Creeper,Vec3::new(4.,250.,4.5),917));a.use_right(true);
    assert!(unlit(&a));assert_eq!(wear(&a),Some(3));a.mobs.pop();
    a.mobs[0].pos.x=6.5;a.use_right(true);assert!(unlit(&a));assert_eq!(wear(&a),Some(3));
    a.mobs[0].pos.x=5.5;a.use_right(false);assert!(unlit(&a));assert_eq!(wear(&a),Some(3));
    #[cfg(feature="qa-creeper-ordinary-ignite-guard")]
    {
        assert!(a.creeper_tick_probe.is_none());
        // Honest disabled interaction: an actual confirmed native
        // Creeper is nearer than the real flint-targetable block.
        // The unhandled fallback would otherwise consume this use.
        let behind=IVec3::new(7,251,4);a.world.set_block_quiet(behind,crate::block::TNT);
        let hp=a.survival.health;let count=a.mobs.len();let drops=a.drops.len();
        a.use_right(true);assert!(unlit(&a));assert_eq!(wear(&a),Some(3));assert_eq!(a.world.get_block(behind),crate::block::TNT);
        a.use_right(false);a.use_right(true);assert!(unlit(&a));assert_eq!(wear(&a),Some(3));
        assert_eq!(a.mobs.len(),count);assert_eq!(a.survival.health,hp);assert_eq!(a.drops.len(),drops);
        a.survival.mode=GameMode::Creative;a.use_right(true);assert!(unlit(&a));assert_eq!(wear(&a),Some(3));assert_eq!(a.world.get_block(behind),crate::block::TNT);
        a.survival.mode=GameMode::Survival;
        // An old saved positive latch is deliberately preserved,
        // never reset as part of this interaction guard.
        assert!(a.mobs[0].ignite_native_creeper());assert!(!unlit(&a));
        a.use_right(true);assert!(!unlit(&a));assert_eq!(wear(&a),Some(3));assert_eq!(a.world.get_block(behind),crate::block::TNT);
        let mut second=Mob::new(MobKind::Creeper,Vec3::new(6.5,250.,8.5),919);
        assert!(crate::creeper_finalize::apply(&mut second,&mut rng));second.positive_ordinary_spawn();a.mobs.push(second);
        assert!(!a.mobs[1].native_creeper_fuse_state().unwrap().ignited);
        assert!(a.save_game(),"{}",a.error_message);drop(a);
        let mut cold=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("creeper-ignite-audio.cfg"))));
        cold.current_world=Some(entry.clone());cold.load_save_from(&entry.save_path)?;
        cold.eco=None;cold.eco_texto=None;cold.screen=ShellScreen::Playing;
        assert!(cold.creeper_tick_probe.is_none());
        let old=cold.mobs.iter().find(|m|m.id==913).ok_or("Old positive native body not restored")?;
        assert!(old.native_creeper_fuse_state().unwrap().ignited);
        let unlit=cold.mobs.iter().find(|m|m.id==919).ok_or("Unlit native body not restored")?;
        assert!(!unlit.native_creeper_fuse_state().unwrap().ignited);
        assert_eq!(wear(&cold),Some(3));assert_eq!(cold.world.get_block(behind),crate::block::TNT);
        cold.use_right(true);assert_eq!(wear(&cold),Some(3));assert_eq!(cold.world.get_block(behind),crate::block::TNT);
        assert!(cold.mobs.iter().find(|m|m.id==913).unwrap().native_creeper_fuse_state().unwrap().ignited);
        println!("CREEPER_ORDINARY_IGNITE_GUARD_OK actual_click=1 wall=1 nearer_mob=1 reach=1 ordinary_survival_wear_zero=1 ordinary_creative_wear_zero=1 latch_unchanged=1 behind_block_intact=1 held_repeat_refused=1 prior_ignited_cold=1 unlit_cold=1 no_probe=1");
        Ok(())
    }
    #[cfg(not(feature="qa-creeper-ordinary-ignite-guard"))]{
    a.use_right(true);assert!(!unlit(&a));assert_eq!(wear(&a),Some(2));
    a.use_right(true);assert_eq!(wear(&a),Some(1));
    let mut creative=Mob::new(MobKind::Creeper,Vec3::new(6.5,250.,4.5),919);
    assert!(crate::creeper_finalize::apply(&mut creative,&mut rng));creative.positive_ordinary_spawn();
    a.mobs[0].pos.z=8.5;a.mobs.push(creative);a.survival.mode=GameMode::Creative;
    assert!(!a.mobs[1].native_creeper_fuse_state().unwrap().ignited);a.use_right(true);
    assert!(a.mobs[1].native_creeper_fuse_state().unwrap().ignited);assert_eq!(wear(&a),Some(1));
    a.mobs.pop();a.survival.mode=GameMode::Survival;a.mobs[0].pos=Vec3::new(5.5,250.,4.5);
    a.use_right(true);assert_eq!(a.survival.inventory.held(),None);
    assert!(a.save_game(),"{}",a.error_message);drop(a);
    let mut cold=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("creeper-ignite-audio.cfg"))));
    cold.current_world=Some(entry.clone());cold.load_save_from(&entry.save_path)?;
    let restored=cold.mobs.iter().find(|m|m.id==913).ok_or("Native body not restored")?;
    assert!(restored.native_creeper_fuse_state().unwrap().ignited);assert!(cold.survival.inventory.held().is_none());
    println!("CREEPER_IGNITE_APP_OK actual_click=1 wall=1 nearer_mob=1 reach=1 held_repeat=1 break=1 creative=1 cold_latch=1 native_body=1");
    Ok(())
    }
}
