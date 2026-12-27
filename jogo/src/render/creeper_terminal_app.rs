//! Signed terminal effect adapter, not linked into normal game.
//! The entire known plan and player exposure are computed before edits.
#[cfg(feature="qa-creeper-ordinary-receiver-preflight")]
#[path="creeper_ordinary_receivers.rs"]
mod ordinary_receivers;
use super::*;
use crate::{creeper_game_loot::{Prepared,DropRule},vanilla_data::VanillaData,creeper_game_effect::{self as geometry,Power,Admission},creeper_game_block_effect as cells,creeper_game_block_commit::{self as commit,TerrainRule},creeper_game_damage as damage,damage_window::DamageWindow,slime_spawn::{NaturalDraws,SchedulerRandom}};
#[derive(Debug)]
pub(super) struct TerminalResult{
    pub destroyed:Vec<(IVec3,crate::block::BlockId)>,
    pub player:Option<damage::Receipt>,
    pub blocked:bool,
    #[cfg(feature="qa-creeper-farm-terminal")]
    pub farm:Option<crate::creeper_farm_loot::FarmCommitReceipt>,
    #[cfg(feature="qa-creeper-torch-terminal-app")]
    pub support:Option<Vec<crate::creeper_torch_support::Removal>>,
    #[cfg(feature="qa-creeper-falling-support")]
    pub falling_scheduled:Vec<IVec3>,
}
pub(super) struct TerminalEffects{
    pub rule:TerrainRule,
    pub window:DamageWindow,
    pub receipts:Vec<Option<TerminalResult>>,
    pub loot:Option<(VanillaData,DropRule)>,
    #[cfg(feature="qa-creeper-farm-terminal")]
    pub farm:Option<super::creeper_farm_app::FarmScope>,
    #[cfg(feature="qa-creeper-torch-terminal-app")]
    pub torch_support:bool,
    #[cfg(feature="qa-player-contact-app")]
    pub contact:Option<super::player_contact_app::Scope>,
}
impl TerminalEffects{
    pub(super) fn new(rule:TerrainRule)->Self{Self{rule,window:DamageWindow::default(),receipts:Vec::new(),loot:None,
        #[cfg(feature="qa-creeper-farm-terminal")]farm:None,
        #[cfg(feature="qa-creeper-torch-terminal-app")]torch_support:false,
        #[cfg(feature="qa-player-contact-app")]contact:None}}
}
impl App{
    /// Signed survival proof only. Future normal binding needs the actual
    /// shared window, other entities and exact loot rules. No fallback sphere
    /// for unknown material or unloaded world.
    pub(super) fn apply_creeper_terminal_probe(&mut self,id:u64,pos:Vec3,game_power:u8,tick:u64,
        window:&mut DamageWindow,rule:TerrainRule,loot:Option<(&VanillaData,DropRule)>)->Option<TerminalResult>{
        self.apply_creeper_terminal_inner(id,pos,game_power,tick,window,rule,loot,
            #[cfg(feature="qa-creeper-farm-terminal")] None,
            #[cfg(feature="qa-creeper-torch-terminal-app")] false)
    }
    pub(super) fn apply_creeper_terminal_inner(&mut self,id:u64,pos:Vec3,game_power:u8,tick:u64,
        window:&mut DamageWindow,rule:TerrainRule,loot:Option<(&VanillaData,DropRule)>,
        #[cfg(feature="qa-creeper-farm-terminal")] mut farm:Option<&mut super::creeper_farm_app::FarmScope>,
        #[cfg(feature="qa-creeper-torch-terminal-app")] torch_support:bool)->Option<TerminalResult>{
        if self.world.dimension!=Dimension::Overworld||self.survival.mode!=GameMode::Survival||self.survival.is_dead()||!self.survival.health.is_finite(){return None;}
        let power=match game_power{3=>Power::Ordinary,6=>Power::Charged,_=>return None};
        let player=match geometry::classify_actual_geometry(&self.world,power,pos,self.player.pos,self.player.eye().y,self.player.aabb(),0.){
            Admission::Known(r)=>Some(r),Admission::Outside|Admission::CoincidentDirection=>None,Admission::Unknown=>return None,
        };
        // Stage actual held/offhand and survival state on a disposable
        // snapshot first. A stale/missing cell or loot table must not
        // publish shield wear, health, or a new damage window.
        let stage=if let Some(g)=player{
            let mut state=self.survival.clone();let mut held=self.shield;let mut w=*window;
            let adjusted=damage::scaled_player_hp(g.raw_hp,self.settings.difficulty)?;
            let at=pos.block_pos();
            let mut rng=SchedulerRandom::for_chunk(self.world.seed^id^0xa33108ef,tick,ChunkPos::from_world(at.x,at.z));
            let result=held.block_game_explosion_in_hands(&mut state,self.player.yaw,self.player.pos,pos,adjusted,||rng.unit())?;
            let blocked=matches!(result,crate::shield::ShieldBlock::Blocked{..});
            let receipt=damage::admit_player(g,&mut state,&self.items,&mut w,self.settings.difficulty,blocked)?;
            Some((state,held,w,result,receipt))
        }else{None};
        // Signed farm bodies, item drops and XP are staged on snapshots
        // before committing the terrain. No mutation to the real
        // collections if the world plan or local catalog is refused.
        #[cfg(feature="qa-creeper-farm-terminal")]
        let mut farm_stage=match farm.as_deref_mut(){Some(scope)=>Some(scope.prepare(self,power,pos,id,tick)?),None=>None};
        #[cfg(feature="qa-creeper-torch-terminal-app")]
        let mut support_removals=None;
        #[cfg(feature="qa-creeper-falling-support")]
        let mut falling_scheduled=Vec::new();
        #[cfg(feature="qa-creeper-torch-terminal-app")]
        if torch_support&&(rule!=TerrainRule::Change||loot.is_none()){return None;}
        let edit=if rule==TerrainRule::Keep{commit::Receipt::default()}else{
            let point=[f64::from(pos.x),f64::from(pos.y),f64::from(pos.z)];
            let at=pos.block_pos();
            let mut rng=SchedulerRandom::for_chunk(self.world.seed^id,tick,ChunkPos::from_world(at.x,at.z));
            let plan=cells::select(power,point,|p|cells::actual_cell(&self.world,p),||rng.unit())?;
            if let Some((catalog,drop_rule))=loot{
                // Signed fixture stream; the final Java world RNG and
                // damage context are still outside this isolated path.
                let drop_rule=match drop_rule{DropRule::Decay(_)=>DropRule::Decay(power),other=>other};
                #[cfg(feature="qa-creeper-torch-terminal-app")]
                let ordered=if torch_support{Some(crate::creeper_torch_support::source_shuffle_order(&plan,|n|rng.bounded(n))?)}else{None};
                let mut seed=||{
                    let a=u64::from(rng.bounded(1<<21)?);let b=u64::from(rng.bounded(1<<21)?);let c=u64::from(rng.bounded(1<<22)?);
                    Some((a<<43)|(b<<22)|c)
                };
                #[cfg(feature="qa-creeper-farm-terminal")]
                let target=if let Some(staged)=farm_stage.as_mut(){&mut staged.ground}else{&mut self.drops};
                #[cfg(not(feature="qa-creeper-farm-terminal"))]
                let target=&mut self.drops;
                #[cfg(feature="qa-creeper-torch-terminal-app")]
                let result=if let Some(order)=ordered{
                    let prepared=crate::creeper_torch_support::PreparedSupportLoot::prepare(&self.world,&plan,&order,&self.items,catalog,drop_rule,&mut seed)?;
                    support_removals=Some(prepared.removals().to_vec());
                    #[cfg(feature="qa-creeper-falling-support")]
                    let committed={
                        falling_scheduled=prepared.falling_notices().iter().map(|(p,_)|*p).collect();
                        let streamer=&self.streamer;
                        prepared.commit_with_falling(&mut self.world,&self.items,target,&mut self.falling,|cp|streamer.is_active(cp))?
                    };
                    #[cfg(not(feature="qa-creeper-falling-support"))]
                    let committed=prepared.commit(&mut self.world,&self.items,target)?;
                    committed
                }else{Prepared::prepare(&self.world,&plan,&self.items,catalog,drop_rule,true,&mut seed)?.commit(&mut self.world,target,&self.items)?};
                #[cfg(not(feature="qa-creeper-torch-terminal-app"))]
                let result=Prepared::prepare(&self.world,&plan,&self.items,catalog,drop_rule,true,&mut seed)?.commit(&mut self.world,target,&self.items)?;
                result
            }else{commit::commit_known(&mut self.world,&plan,rule)?}
        };
        // Receiver geometry is from intact cells, and a known outside
        // receiver does not veto the actual terrain transaction.
        let mut blocked=false;
        let r=if let Some((state,held,w,shield_result,r))=stage{
            self.survival=state;self.shield=held;*window=w;
            blocked=matches!(shield_result,crate::shield::ShieldBlock::Blocked{..});
            if let crate::shield::ShieldBlock::Blocked{broke}=shield_result{
                self.audio.play(if broke{Sound::ShieldBreak}else{Sound::ShieldBlock},0.65);
            }
            let impulse=Vec3::new((r.motion[0]*20.) as f32,(r.motion[1]*20.) as f32,(r.motion[2]*20.) as f32);
            self.player.knockback.x+=impulse.x;self.player.knockback.z+=impulse.z;
            if impulse.y>0.{self.player.knockback.y+=impulse.y;}else{self.player.vel.y+=impulse.y;}
            Some(r)
        }else{None};
        self.fluids.notify_external_voxel_light(&mut self.world,&edit.changed);
        self.queue_affected_many(&edit.changed);
        for p in edit.changed{self.redstone.notify(p);self.fluids.notify(p);}
        #[cfg(feature="qa-creeper-farm-terminal")]
        let farm_receipt=farm_stage.map(|staged|{
            // All publication after a successful terrain commit is
            // infallible: these vectors already passed archive checks.
            self.mobs=staged.bodies;self.drops=staged.ground;self.orbs=staged.orbs;
            farm.as_mut().expect("farm scope exists").publish(staged.receivers,&self.mobs);
            staged.receipt
        });
        Some(TerminalResult{destroyed:edit.destroyed,player:r,blocked,
            #[cfg(feature="qa-creeper-farm-terminal")]farm:farm_receipt,
            #[cfg(feature="qa-creeper-torch-terminal-app")]support:support_removals,
            #[cfg(feature="qa-creeper-falling-support")]falling_scheduled})
    }
}

pub fn creeper_terminal_process_proof()->Result<(),String>{
    use crate::{block::{AIR,GLASS,DIRT,OBSIDIAN,TORCH,STONE},world::MudancaMundo};
    let root=crate::launch_root::ordinary_end_root().ok_or("Ordinary launch required")?;
    let marker=root.join("qa-creeper-terminal-proof.txt");
    if !marker.symlink_metadata().is_ok_and(|m|m.file_type().is_file())
        ||std::fs::read(&marker).ok().as_deref()!=Some(b"TECHCRAFT CREEPER TERMINAL DISPOSABLE 1\n"){return Err("Disposable marker required".into());}
    let worlds=root.join("mundos");
    if !std::fs::read_dir(&worlds).is_ok_and(|mut d|d.next().is_none()){return Err("Empty disposable worlds required".into());}
    let build=||Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("creeper-terminal-audio.cfg"))));
    let mut a=build();
    if !a.create_world_with_proof(&worlds,"Ordinary Creeper terminal control",199,GameMode::Survival,None)?{return Err(a.error_message.clone());}
    let entry=a.current_world.clone().ok_or("No ordinary world")?;
    a.eco=None;a.eco_texto=None;a.screen=ShellScreen::Playing;
    a.settings.difficulty=crate::shell::Difficulty::Easy;
    a.player=Player::new(Vec3::new(5.5,248.,8.5));
    a.player.yaw=-std::f32::consts::FRAC_PI_2;a.player.pitch=0.;a.player.on_ground=true;
    a.reset_streaming_around_player();a.mobs.clear();a.drops.clear();
    assert!(a.streamer.is_active(ChunkPos::new(0,0)));
    for x in 0..16{for z in 0..16{for y in 239..257{
        a.world.set_block_quiet(IVec3::new(x,y,z),AIR);
    }}}
    let at=Vec3::new(8.,248.,8.5);
    let glass=IVec3::new(8,248,9);let dirt=IVec3::new(8,247,8);let obsidian=IVec3::new(9,248,8);
    let floor=IVec3::new(5,247,8);
    for (p,b) in [(glass,GLASS),(dirt,DIRT),(obsidian,OBSIDIAN),(floor,STONE)]{a.world.set_block_quiet(p,b);}
    // Unknown data at the source must not change health, world or window.
    a.world.set_block_quiet(at.block_pos(),TORCH);
    let _=a.world.drenar_mudancas();let hp=a.survival.health;let mut w=DamageWindow::default();
    assert!(a.apply_creeper_terminal_probe(931,at,3,30,&mut w,TerrainRule::Change,None).is_none());
    assert_eq!(a.survival.health,hp);assert_eq!(w,DamageWindow::default());
    assert_eq!(a.world.get_block(glass),GLASS);assert!(a.world.drenar_mudancas().0.is_empty());
    a.world.set_block_quiet(at.block_pos(),AIR);
    // The explicit non-destructive rule engages actual player effects but
    // does not write terrain. Reset the test player before the clock run.
    let keep=a.apply_creeper_terminal_probe(931,at,3,30,&mut w,TerrainRule::Keep,None).ok_or("Keep effect refused")?;
    assert!(keep.destroyed.is_empty()&&keep.player.as_ref().is_some_and(|r|r.health_loss>0.));
    assert_eq!(a.world.get_block(glass),GLASS);assert_eq!(a.world.get_block(dirt),DIRT);
    a.survival=crate::survival::SurvivalState::new();a.player.knockback=Vec3::ZERO;
    a.player.vel=Vec3::ZERO;let hp=a.survival.health;
    // A dead source receipt may have no player inside the effect; terrain
    // is still independently eligible. Test a nonresident distant body.
    let feet=a.player.pos;a.player.pos.x=40.5;let mut far_window=DamageWindow::default();
    let far=a.apply_creeper_terminal_probe(931,at,3,30,&mut far_window,TerrainRule::Change,None).ok_or("Far player vetoed terrain")?;
    assert!(far.player.is_none());assert_eq!(a.survival.health,hp);assert_eq!(far_window,DamageWindow::default());
    assert!(far.destroyed.contains(&(glass,GLASS))&&far.destroyed.contains(&(dirt,DIRT)));assert!(a.drops.is_empty());
    for (p,b) in far.destroyed{a.world.set_block_quiet(p,b);}
    a.player.pos=feet;
    // Complete local synthetic tables are fixture-only, not bundled
    // Java yields. Missing table refuses before either HP or edits.
    let catalog_root=root.join("fixture-local");let catalog_dir=catalog_root.join("data/minecraft/loot_table/blocks");
    std::fs::create_dir_all(&catalog_dir).map_err(|e|e.to_string())?;
    let table=|name:&str|format!(r#"{{"type":"minecraft:block","pools":[{{"rolls":1,"entries":[{{"type":"minecraft:item","name":"minecraft:{name}"}}]}}]}}"#);
    std::fs::write(catalog_dir.join("dirt.json"),table("dirt")).map_err(|e|e.to_string())?;
    let missing=crate::vanilla_data::load_from_path(&catalog_root)?;
    let _=a.world.drenar_mudancas();let mut denied=DamageWindow::default();
    assert!(a.apply_creeper_terminal_probe(931,at,3,30,&mut denied,TerrainRule::Change,Some((&missing,DropRule::Full))).is_none());
    assert!(a.drops.is_empty()&&a.world.drenar_mudancas().0.is_empty());assert_eq!(a.survival.health,hp);assert_eq!(denied,DamageWindow::default());
    for name in ["glass","stone"]{std::fs::write(catalog_dir.join(format!("{name}.json")),table(name)).map_err(|e|e.to_string())?;}
    let data=crate::vanilla_data::load_from_path(&catalog_root)?;
    let mut m=Mob::new(MobKind::Creeper,at,931);
    let mut rng=crate::slime_spawn::SchedulerRandom::for_chunk(199,11,ChunkPos::new(0,0));
    assert!(crate::creeper_finalize::apply(&mut m,&mut rng));m.positive_ordinary_spawn();
    a.mobs.push(m);
    let mut probe=super::creeper_tick_app::Probe::default();
    let mut effects=TerminalEffects::new(TerrainRule::Change);effects.loot=Some((data,DropRule::Full));probe.effects=Some(effects);a.creeper_tick_probe=Some(probe);
    a.survival.inventory.selected=0;a.survival.inventory.slots[0]=Some(ItemStack::new(&a.items,crate::item::ITEM_FLINT_AND_STEEL,1));
    a.use_right(true);assert_eq!(a.survival.inventory.held().unwrap().durability,Some(63));
    let _=a.world.drenar_mudancas();
    a.mesh_queue.clear();a.mesh_queued.clear();
    let light=a.world.external_light_revision(ChunkPos::new(0,0)).unwrap();
    #[cfg(feature="qa-creeper-native-visual-clock")] let sfx=a.audio.native_creeper_sfx_counter();
    for _ in 0..29{a.advance_native_world_clock(0.05);}
    assert_eq!(a.survival.health,hp);assert_eq!(a.world.get_block(glass),GLASS);
    assert!(a.creeper_tick_probe.as_ref().unwrap().effects.as_ref().unwrap().receipts.is_empty());
    a.advance_native_world_clock(0.05);
    #[cfg(feature="qa-creeper-native-visual-clock")] assert_eq!(a.audio.native_creeper_sfx_counter(),sfx+2);
    let got=a.creeper_tick_probe.as_ref().unwrap().effects.as_ref().unwrap();
    assert_eq!(got.receipts.len(),1);let r=got.receipts[0].as_ref().ok_or("Actual terminal effect refused")?;
    let hit=r.player.as_ref().ok_or("No player effect")?;
    assert!(hit.health_loss>0.&&hit.health_loss<hp);assert_eq!(a.survival.health,hp-hit.health_loss);
    assert!(a.player.knockback.x<0.&&a.player.knockback.y>0.);
    assert!(r.destroyed.contains(&(glass,GLASS))&&r.destroyed.contains(&(dirt,DIRT)));
    assert_eq!(a.world.get_block(glass),AIR);assert_eq!(a.world.get_block(dirt),AIR);
    assert_eq!(a.world.get_block(obsidian),OBSIDIAN);assert!(a.mobs.iter().all(|m|m.id!=931));
    let(journal,overflow)=a.world.drenar_mudancas();assert!(!overflow);
    let edits:Vec<_>=journal.into_iter().filter_map(|m|if let MudancaMundo::Edicao(p)=m{Some(p)}else{None}).collect();
    assert_eq!(edits,r.destroyed.iter().map(|x|x.0).collect::<Vec<_>>());assert!(a.redstone.pending()>0);
    assert!(a.world.external_light_revision(ChunkPos::new(0,0)).unwrap()>light);
    assert!(a.mesh_queued.contains(&ChunkPos::new(0,0)));assert!(a.fluids.light_backlog()>0);
    let drops:Vec<_>=a.drops.iter().map(|d|(d.stack.item,d.stack.count)).collect();
    assert_eq!(drops.len(),r.destroyed.len());
    assert!(drops.contains(&(crate::item::ITEM_DIRT,1)));
    assert!(drops.contains(&(crate::item::ITEM_GLASS,1)));
    let hp=a.survival.health;
    a.advance_native_world_clock(0.1);assert_eq!(a.survival.health,hp);
    #[cfg(feature="qa-creeper-native-visual-clock")] {assert_eq!(a.audio.native_creeper_sfx_counter(),sfx+2);println!("CREEPER_NATIVE_TERMINAL_SFX_OK prime1=1 terminal1=1 no_replay=1");}
    assert_eq!(a.creeper_tick_probe.as_ref().unwrap().effects.as_ref().unwrap().receipts.len(),1);
    assert_eq!(a.drops.len(),drops.len());
    assert!(a.save_game(),"{}",a.error_message);drop(a);
    let mut cold=build();cold.current_world=Some(entry.clone());cold.load_save_from(&entry.save_path)?;
    assert_eq!(cold.world.get_block(glass),AIR);assert_eq!(cold.world.get_block(dirt),AIR);assert_eq!(cold.world.get_block(obsidian),OBSIDIAN);
    assert_eq!(cold.survival.health,hp);assert!(cold.mobs.iter().all(|m|m.id!=931));assert!(cold.creeper_tick_probe.is_none());
    assert_eq!(cold.drops.iter().map(|d|(d.stack.item,d.stack.count)).collect::<Vec<_>>(),drops);
    // A second actual body and offhand raise after reopening. Keep
    // preserves terrain; a raised frontal shield wears, receives the
    // zero-hurt window and separate game motion, without receiving HP.
    cold.eco=None;cold.eco_texto=None;cold.screen=ShellScreen::Playing;cold.settings.difficulty=crate::shell::Difficulty::Easy;
    cold.survival=crate::survival::SurvivalState::new();cold.player=Player::new(feet);
    cold.player.yaw=-std::f32::consts::FRAC_PI_2;cold.player.on_ground=true;cold.reset_streaming_around_player();cold.mobs.clear();
    let mut m=Mob::new(MobKind::Creeper,at,933);
    assert_eq!(m.id,933);
    let mut rng=crate::slime_spawn::SchedulerRandom::for_chunk(199,12,ChunkPos::new(0,0));
    assert!(crate::creeper_finalize::apply(&mut m,&mut rng));m.positive_ordinary_spawn();cold.mobs.push(m);
    let mut probe=super::creeper_tick_app::Probe::default();probe.effects=Some(TerminalEffects::new(TerrainRule::Keep));cold.creeper_tick_probe=Some(probe);
    cold.survival.inventory.selected=0;cold.survival.inventory.slots[0]=Some(ItemStack::new(&cold.items,crate::item::ITEM_FLINT_AND_STEEL,1));
    cold.use_right(true);assert_eq!(cold.survival.inventory.held().unwrap().durability,Some(63));
    let shield=ItemStack::new(&cold.items,crate::item::ITEM_SHIELD,1);
    *cold.survival.offhand_slot_mut()=Some(shield);
    cold.survival.inventory.selected=1;cold.player.pitch=1.2;
    cold.use_right(true);assert_eq!(cold.shield.hand(),Some(crate::shield::ShieldHand::Off));
    for _ in 0..5{cold.shield.advance_hands(&cold.survival,0.05);}
    cold.player.pitch=0.;assert!(cold.shield.is_blocking_in_hands(&cold.survival));
    let g=geometry::actual_geometry(&cold.world,Power::Ordinary,at,cold.player.pos,cold.player.eye().y,cold.player.aabb(),0.).unwrap();
    let raw=damage::scaled_player_hp(g.raw_hp,cold.settings.difficulty).unwrap();let wear=raw.floor()as u16+1;
    let hp=cold.survival.health;
    for _ in 0..30{cold.advance_native_world_clock(0.05);}
    let effects=cold.creeper_tick_probe.as_ref().unwrap().effects.as_ref().unwrap();
    assert_eq!(effects.receipts.len(),1);let receipt=effects.receipts[0].as_ref().ok_or("Shield terminal refused")?;
    assert!(receipt.blocked);let hit=receipt.player.as_ref().ok_or("Shield player missing")?;
    assert_eq!(hit.admission,Some(crate::damage_window::Admission::Full(0.)));
    assert_eq!(hit.health_loss,0.);assert_eq!(cold.survival.health,hp);assert_eq!(effects.window.remaining(),20);assert_eq!(effects.window.last_hurt(),0.);
    assert_eq!(cold.survival.offhand().unwrap().durability,Some(shield.durability.unwrap()-wear));
    assert!(cold.player.knockback.x<0.&&cold.player.knockback.y>0.);assert!(cold.mobs.iter().all(|m|m.id!=933));assert!(receipt.destroyed.is_empty());
    println!("CREEPER_TERMINAL_SHIELD_APP_OK actual_offhand_raise=1 actual_clock=1 zero_hp=1 actual_wear=1 zero_window20=1 separate_motion=1");
    println!("CREEPER_TERMINAL_LOOT_APP_OK far_player_no_veto=1 missing_catalog_no_mutation=1 actual_drop_once=1 ground_cold=1");
    println!("CREEPER_TERMINAL_APP_OK actual_clock=1 actual_use=1 terrain_keep=1 unknown_no_mutation=1 actual_hp_motion=1 cell_edits_journal=1 relight_mesh_notify=1 no_replay=1 cold=1");
    Ok(())
}
