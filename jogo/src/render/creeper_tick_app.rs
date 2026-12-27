//! Signed, disposable actual App clock adapter. There is intentionally no
//! activation in normal play until native world effect/target acquisition/
//! liquid priorities are complete. Terminal only emits a typed game receipt.
use super::*;
use crate::creeper_fuse_native::{Observation,Event};
#[derive(Default)]
pub(super) struct Probe{
    next_id:i32,primed:u32,stopped_navigation:u32,terminal:Vec<(u64,Vec3,u8)>,
    completed:u64,
    #[cfg(feature="qa-general58-stage")]
    pub(super) room:Option<RoomSession>,

    #[cfg(feature="qa-creeper-ai-app")]
    pub(super) ai:Option<AiProbe>,

    #[cfg(feature="qa-creeper-terminal-app")]
    pub(super) effects:Option<super::creeper_terminal_app::TerminalEffects>,
}
#[cfg(feature="qa-creeper-ai-app")]
#[derive(Default)]
pub(super) struct AiProbe{
    pub records:Vec<(u64,crate::creeper_entity_native::AiReceipt)>,
    pub unknown:u32,
}
#[cfg(feature="qa-general58-stage")]
pub(super) struct RoomSession{pub body_id:u64,pub failed:bool}
#[cfg(feature="qa-general58-stage")]
impl Probe{
    pub(super) fn room_active(&self)->bool{self.room.is_some()}
    #[cfg(feature="qa-creeper-ordinary-ignite-guard")]
    pub(super) fn accepts_signed_manual_ignition(&self,id:u64)->bool{
        self.effects.is_some()&&self.room.as_ref().is_some_and(|room|!room.failed&&room.body_id==id)
    }
    pub(super) fn for_room(body_id:u64,effects:super::creeper_terminal_app::TerminalEffects)->Self{
        Self{next_id:1,room:Some(RoomSession{body_id,failed:false}),ai:Some(AiProbe::default()),effects:Some(effects),..Default::default()}
    }
}
impl App{
    pub(super) fn complete_creeper_probe_tick(&mut self,t:u64){
        let Some(mut probe)=self.creeper_tick_probe.take()else{return;};
        #[cfg(feature="qa-general58-stage")]
        if probe.room.as_ref().is_some_and(|r|r.failed)||probe.room.is_some()&&self.world.dimension!=Dimension::Overworld{
            self.creeper_tick_probe=Some(probe);return;
        }
        probe.completed+=1;
        #[cfg(feature="qa-general58-stage")]
        let room_body=probe.room.as_ref().map(|r|r.body_id);
        #[cfg(feature="qa-general58-stage")]
        let mut room_before=Vec::new();
        #[cfg(feature="qa-general58-stage")]
        let mut room_failed=false;
        #[cfg(feature="qa-creeper-native-visual-clock")]
        let mut primed_at=Vec::new();
        #[cfg(feature="qa-creeper-terminal-app")]
        let first_new_terminal=probe.terminal.len();
        let targetable=self.survival.mode==GameMode::Survival&&!self.survival.is_dead();
        let player_pos=self.player.pos;let player_eye=self.player.eye();
        #[cfg(feature="qa-creeper-ai-app")]
        let ai_targetable=targetable&&self.settings.difficulty!=crate::shell::Difficulty::Peaceful;
        #[cfg(feature="qa-creeper-ai-app")]
        let ai_sneaking=self.player.sneaking;
        #[cfg(feature="qa-creeper-ai-app")]
        let ai_armor=self.survival.armor.iter().flatten().count()as u8;
        #[cfg(feature="qa-creeper-ai-app")]
        let signed_ai=probe.ai.is_some();
        #[cfg(not(feature="qa-creeper-ai-app"))]
        let signed_ai=false;
        // One local player identity for this one signed process. Mob IDs
        // are distinct transient runtime allocation ordinals, not seeds.
        let world=&self.world;let streamer=&self.streamer;
        self.mobs.retain_mut(|m|{
            #[cfg(feature="qa-general58-stage")]
            if room_body.is_some_and(|id|id!=m.id){return true;}
            if !crate::creeper_native_archive::confirmed(m)||m.health<=0.||!m.health.is_finite()
                ||!world.is_resident(m.pos.block_pos())||!streamer.is_active(ChunkPos::from_world(m.pos.block_pos().x,m.pos.block_pos().z)){return true;}
            #[cfg(feature="qa-general58-stage")]
            let rollback=room_body.map(|_|*m);
            let bb=m.aabb();
            // Disallow high-priority floating movement in this dry-room
            // slice. Exact liquid depth and float-selection need a separate
            // source-backed integration, not an asserted result here.
            let dry=!crate::fluid::water_contact(world,bb,false).0
                &&!crate::block::is_lava(world.get_block(m.pos.block_pos()));
            if !signed_ai&&!dry{return true;}
            if !m.native_creeper_entity_attached(){
                probe.next_id=probe.next_id.checked_add(1).expect("bounded disposable runtime IDs");
                if !m.attach_native_creeper_entity(probe.next_id){return true;}
            }
            let delta=player_pos-m.pos;
            let ds=f64::from(delta.x).powi(2)+f64::from(delta.y).powi(2)+f64::from(delta.z).powi(2);
            let mob_eye=m.pos+Vec3::new(0.,m.def().height*0.85,0.);
            let sight=player_eye-mob_eye;
            let hit=crate::raycast::raycast_collision(world,mob_eye,sight,sight.length());
            let visible=hit.is_none();
            let observed=targetable.then_some(Observation{identity:1,distance_sq:ds,visible});
            // Current selection uses the existing actual positive native
            // follow range, while the cached goal retains the old target.
            // This is not the final Java acquisition selector.
            let current=observed.filter(|o|o.distance_sq<=f64::from(m.def().aggro_range).powi(2));
            #[cfg(feature="qa-creeper-ai-app")]
            let received=if let Some(ai)=probe.ai.as_mut(){
                use crate::{creeper_target_native::{Candidate,Observation as ActualTarget},creeper_entity_native::AiInput};
                let contact=crate::creeper_float_native::actual_simple_contact(world,bb);
                if contact.is_none(){ai.unknown+=1;return true;}
                let candidate=if !world.is_resident(mob_eye.block_pos())||!world.is_resident(player_eye.block_pos())
                    ||hit.as_ref().is_some_and(|h|!world.is_resident(h.block)){Candidate::Unknown}
                else{Candidate::Known(ActualTarget{identity:1,can_attack:ai_targetable,distance_sq:ds,visible,
                    visibility:crate::creeper_target_native::visibility(ai_sneaking,false,ai_armor,false).unwrap()})};
                // Signed local deterministic stream, not a claim about
                // Java's global/per-entity RNG state in ordinary worlds.
                let mut rng=crate::slime_spawn::SchedulerRandom::for_chunk(world.seed^m.id^0x2ac734e1,t,ChunkPos::from_world(m.pos.block_pos().x,m.pos.block_pos().z));
                let input=AiInput{candidate,contact,current_follow:m.native_creeper_traits().unwrap().follow_range(),
                    eye_height:f64::from(m.def().height*0.85),target_control:true,move_control:true,jump_control:true};
                let Some(r)=m.native_creeper_ai_step(t,input,&mut rng)else{ai.unknown+=1;return true;};
                #[cfg(feature="qa-general58-stage")]
                if room_body.is_some()&&ai.records.len()>=64{ai.records.remove(0);}
                ai.records.push((m.id,r));Some(r.base)
            }else{m.native_creeper_entity_step(t,current,observed,true,true)};
            #[cfg(not(feature="qa-creeper-ai-app"))]
            let received=m.native_creeper_entity_step(t,current,observed,true,true);
            let Some(receipt)=received else{return true;};
            if receipt.goal.halt_navigation{probe.stopped_navigation+=1;}
            match receipt.event{
                Event::Primed=>{
                    probe.primed+=1;
                    #[cfg(feature="qa-creeper-native-visual-clock")]
                    primed_at.push(m.pos);
                },
                Event::Terminal{game_power}=>{
                    probe.terminal.push((m.id,m.pos,game_power));
                    #[cfg(feature="qa-general58-stage")]
                    if let Some(prev)=rollback{room_before.push(prev);return true;}
                    // Discard this actual body once, with no normal death/
                    // loot. No destructive world operation in this proof.
                    return false;
                }
                Event::AlreadyTerminal=>unreachable!("native terminal carrier must be removed"),
                Event::Silent=>{}
            }
            true
        });
        #[cfg(feature="qa-creeper-native-visual-clock")]
        for pos in primed_at{let (listener,right)=(self.player.eye(),self.right_vec());self.audio.play_at(Sound::CreeperFuse,listener,right,pos);}
        #[cfg(feature="qa-creeper-terminal-app")]
        if let Some(effects)=probe.effects.as_mut(){
            effects.window.tick();
            #[cfg(feature="qa-creeper-farm-terminal")]
            if let Some(scope)=effects.farm.as_mut(){scope.tick_active(self);}
            for &(id,pos,power) in &probe.terminal[first_new_terminal..]{
                let loot=effects.loot.as_ref().map(|(data,rule)|(data,*rule));
                #[cfg(feature="qa-player-contact-app")]
                let admitted=effects.contact.as_mut().is_none_or(|scope|scope.check(&self.survival));
                #[cfg(not(feature="qa-player-contact-app"))]
                let admitted=true;
                let result=if admitted{
                    #[cfg(feature="qa-creeper-farm-terminal")]
                    let value=self.apply_creeper_terminal_inner(id,pos,power,t,&mut effects.window,effects.rule,loot,effects.farm.as_mut(),
                        #[cfg(feature="qa-creeper-torch-terminal-app")] effects.torch_support);
                    #[cfg(not(feature="qa-creeper-farm-terminal"))]
                    let value=self.apply_creeper_terminal_probe(id,pos,power,t,&mut effects.window,effects.rule,loot);
                    value
                }else{None};
                #[cfg(feature="qa-player-contact-app")]
                if result.is_some(){if let Some(scope)=effects.contact.as_mut(){scope.witness(&self.survival);}}
                #[cfg(feature="qa-creeper-native-visual-clock")]
                if result.is_some(){let (listener,right)=(self.player.eye(),self.right_vec());self.audio.play_at(Sound::Explosion,listener,right,pos);}
                #[cfg(feature="qa-general58-stage")]
                if room_body==Some(id){
                    if result.is_some(){self.mobs.retain(|m|m.id!=id);}
                    else if let Some(prev)=room_before.iter().find(|m|m.id==id){
                        // The terminal was staged; a refused effect leaves
                        // the real body at its pre-terminal snapshot. No
                        // terrain/HP/drop publication and no hidden death.
                        if let Some(body)=self.mobs.iter_mut().find(|m|m.id==id){*body=*prev;}
                        room_failed=true;
                    }
                }
                effects.receipts.push(result);
            }
        }
        #[cfg(feature="qa-general58-stage")]
        if room_failed{
            if let Some(room)=probe.room.as_mut(){room.failed=true;}
            self.show_error("CREEPER: TESTE INTERROMPIDO",
                "Celula, receptor ou tabela local fora do subconjunto validado. O Creeper ficou intacto; reabra a copia de teste.".into(),ShellScreen::Paused);
            self.settings_from_pause=true;
        }
        self.creeper_tick_probe=Some(probe);
    }
}
pub fn creeper_tick_process_proof()->Result<(),String>{
    let root=crate::launch_root::ordinary_end_root().ok_or("Ordinary launch required")?;
    let marker=root.join("qa-creeper-tick-proof.txt");
    if !marker.symlink_metadata().is_ok_and(|m|m.file_type().is_file())
        ||std::fs::read(&marker).ok().as_deref()!=Some(b"TECHCRAFT CREEPER TICK DISPOSABLE 1\n"){return Err("Disposable marker required".into());}
    let worlds=root.join("mundos");
    if !std::fs::read_dir(&worlds).is_ok_and(|mut d|d.next().is_none()){return Err("Empty disposable worlds required".into());}
    let build=||Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("creeper-tick-audio.cfg"))));
    let mut a=build();
    if !a.create_world_with_proof(&worlds,"Ordinary Creeper clock control",199,GameMode::Survival,None)?{return Err(a.error_message.clone());}
    let entry=a.current_world.clone().ok_or("No ordinary world")?;
    a.eco=None;a.eco_texto=None;a.screen=ShellScreen::Playing;
    a.player=Player::new(Vec3::new(2.5,250.,4.5));a.player.yaw=-std::f32::consts::FRAC_PI_2;a.player.pitch=0.;a.player.on_ground=true;
    a.reset_streaming_around_player();a.mobs.clear();
    assert!(a.streamer.is_active(ChunkPos::new(0,0)));
    for x in -6..10{for z in 1..10{
        a.world.set_block_quiet(IVec3::new(x,249,z),crate::block::STONE);
        for y in 250..254{a.world.set_block_quiet(IVec3::new(x,y,z),crate::block::AIR);}
    }}
    let at=Vec3::new(5.,250.,4.5);
    let mut m=Mob::new(MobKind::Creeper,at,931);
    let mut rng=crate::slime_spawn::SchedulerRandom::for_chunk(199,11,ChunkPos::new(0,0));
    assert!(crate::creeper_finalize::apply(&mut m,&mut rng));m.positive_ordinary_spawn();m.creeper_charged=true;
    a.mobs.push(m);
    a.creeper_tick_probe=Some(Probe::default());
    let state=|a:&App|a.mobs.iter().find(|m|m.id==931).unwrap().native_creeper_entity_snapshot();
    #[cfg(feature="qa-creeper-native-visual-clock")]
    let sfx=a.audio.native_creeper_sfx_counter();
    a.advance_native_world_clock(0.025);assert_eq!(state(&a),None);
    a.advance_native_world_clock(0.025);assert_eq!(state(&a),Some((1,1,0,true)));
    assert_eq!(a.creeper_tick_probe.as_ref().unwrap().stopped_navigation,1);
    a.advance_native_world_clock(0.025);assert_eq!(state(&a),Some((1,1,0,true)));
    a.advance_native_world_clock(0.025);assert_eq!(state(&a),Some((1,2,1,true)));
    assert_eq!(a.creeper_tick_probe.as_ref().unwrap().primed,1);
    #[cfg(feature="qa-creeper-native-visual-clock")]
    {
        assert_eq!(a.audio.native_creeper_sfx_counter(),sfx+1);
        a.advance_native_world_clock(0.025);
        let mob=a.mobs.iter().find(|m|m.id==931).unwrap();
        assert!((a.creeper_native_visual(mob).unwrap()-0.5/28.).abs()<0.000001);
        assert_eq!(a.audio.native_creeper_sfx_counter(),sfx+1);
        println!("CREEPER_NATIVE_PRESENTATION_OK actual_clock_half_fraction=1 actual_prime_sfx_once=1");
    }
    let wall=IVec3::new(4,251,4);a.world.set_block_quiet(wall,crate::block::STONE);
    #[cfg(feature="qa-creeper-native-visual-clock")]
    a.advance_native_world_clock(0.025);
    #[cfg(not(feature="qa-creeper-native-visual-clock"))]
    a.advance_native_world_clock(0.05);
    assert_eq!(state(&a).unwrap().2,2);
    a.advance_native_world_clock(0.05);assert_eq!(state(&a).unwrap().2,1); // prior direction leads one tick
    a.player.pos.x=-3.5;
    for _ in 0..3{a.advance_native_world_clock(0.05);}assert_eq!(state(&a).unwrap().2,0);assert!(!state(&a).unwrap().3);
    a.world.set_block_quiet(wall,crate::block::AIR);a.player.pos.x=2.5;
    let snap=state(&a);let clock=a.native_clock;
    a.screen=ShellScreen::Paused;a.advance_native_world_clock(0.1);assert_eq!(state(&a),snap);assert_eq!(a.native_clock,clock);
    a.screen=ShellScreen::Playing;
    a.survival.inventory.selected=0;a.survival.inventory.slots[0]=Some(ItemStack::new(&a.items,crate::item::ITEM_FLINT_AND_STEEL,1));
    a.use_right(true);assert_eq!(a.survival.inventory.held().unwrap().durability,Some(63));
    for _ in 0..5{a.advance_native_world_clock(0.05);}
    assert_eq!(state(&a).unwrap().2,5);
    assert!(a.save_game(),"{}",a.error_message);drop(a);
    let mut cold=build();cold.current_world=Some(entry.clone());cold.load_save_from(&entry.save_path)?;
    cold.eco=None;cold.eco_texto=None;cold.screen=ShellScreen::Playing;
    let restored=cold.mobs.iter().find(|m|m.id==931).unwrap();
    assert!(restored.native_creeper_fuse_state().unwrap().ignited);assert_eq!(restored.native_creeper_entity_snapshot(),None);
    assert_eq!(cold.survival.inventory.held().unwrap().durability,Some(63));
    cold.reset_streaming_around_player();cold.creeper_tick_probe=Some(Probe::default());
    // Manual ignition remains active regardless of current visible target.
    cold.player.pos.x=-3.5;
    for i in 1..30{cold.advance_native_world_clock(0.05);assert_eq!(state(&cold).unwrap().2,i);assert!(cold.creeper_tick_probe.as_ref().unwrap().terminal.is_empty());}
    cold.advance_native_world_clock(0.05);
    assert!(cold.mobs.iter().all(|m|m.id!=931));assert_eq!(cold.creeper_tick_probe.as_ref().unwrap().terminal,vec![(931,at,6)]);
    cold.advance_native_world_clock(0.1);assert_eq!(cold.creeper_tick_probe.as_ref().unwrap().terminal.len(),1);
    assert_eq!(cold.world.get_block(IVec3::new(5,249,4)),crate::block::STONE);
    println!("CREEPER_TICK_APP_OK completed_clock=1 half_ticks=1 pause=1 actual_wall=1 pre_ai_order=1 retained_target=1 move_receipt=1 manual_cold=1 terminal6_once=1 terrain_unchanged_probe=1");
    Ok(())
}

#[cfg(all(test,feature="qa-creeper-ordinary-ignite-guard"))]
#[test]
fn creeper_ordinary_ignite_guard_exact_terminal_capability(){
    use crate::creeper_game_block_commit::TerrainRule;
    let mut probe=Probe::for_room(931,super::creeper_terminal_app::TerminalEffects::new(TerrainRule::Keep));
    assert!(probe.accepts_signed_manual_ignition(931));
    assert!(!probe.accepts_signed_manual_ignition(933));
    probe.room.as_mut().unwrap().failed=true;assert!(!probe.accepts_signed_manual_ignition(931));
    probe.room.as_mut().unwrap().failed=false;probe.effects=None;assert!(!probe.accepts_signed_manual_ignition(931));
    assert!(!Probe::default().accepts_signed_manual_ignition(931));
    println!("CREEPER_IGNITE_GUARD_CAPABILITY_OK exact_body=1 foreign_refused=1 failed_refused=1 no_effects_refused=1 no_room_refused=1");
}
