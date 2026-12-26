//! Signed terminal effect adapter, not linked into normal game.
//! The entire known plan and player exposure are computed before edits.
use super::*;
use crate::{creeper_game_effect::{self as geometry,Power},creeper_game_block_effect as cells,creeper_game_block_commit::{self as commit,TerrainRule},creeper_game_damage as damage,damage_window::DamageWindow,slime_spawn::{NaturalDraws,SchedulerRandom}};
#[derive(Debug)]
pub(super) struct TerminalResult{
    pub destroyed:Vec<(IVec3,crate::block::BlockId)>,
    pub player:damage::Receipt,
}
pub(super) struct TerminalEffects{
    pub rule:TerrainRule,
    pub window:DamageWindow,
    pub receipts:Vec<Option<TerminalResult>>,
}
impl TerminalEffects{
    fn new(rule:TerrainRule)->Self{Self{rule,window:DamageWindow::default(),receipts:Vec::new()}}
}
impl App{
    /// Signed survival proof only. Future normal binding needs the actual
    /// shared window, other entities, shield and loot. No fallback sphere
    /// for unknown material or unloaded world.
    pub(super) fn apply_creeper_terminal_probe(&mut self,id:u64,pos:Vec3,game_power:u8,tick:u64,
        window:&mut DamageWindow,rule:TerrainRule)->Option<TerminalResult>{
        if self.world.dimension!=Dimension::Overworld||self.survival.mode!=GameMode::Survival||self.survival.is_dead()||!self.survival.health.is_finite(){return None;}
        let power=match game_power{3=>Power::Ordinary,6=>Power::Charged,_=>return None};
        let player=geometry::actual_geometry(&self.world,power,pos,self.player.pos,self.player.eye().y,self.player.aabb(),0.)?;
        let point=[f64::from(pos.x),f64::from(pos.y),f64::from(pos.z)];
        let at=pos.block_pos();
        let mut rng=SchedulerRandom::for_chunk(self.world.seed^id,tick,ChunkPos::from_world(at.x,at.z));
        let plan=cells::select(power,point,|p|cells::actual_cell(&self.world,p),||rng.unit())?;
        let edit=commit::commit_known(&mut self.world,&plan,rule)?;
        // Geometry above was measured on intact cells. Commit is restricted
        // to audited simple blocks; this slice excludes real loot callbacks.
        let r=damage::admit_player(player,&mut self.survival,&self.items,window,self.settings.difficulty,false)?;
        let impulse=Vec3::new((r.motion[0]*20.) as f32,(r.motion[1]*20.) as f32,(r.motion[2]*20.) as f32);
        self.player.knockback.x+=impulse.x;self.player.knockback.z+=impulse.z;
        if impulse.y>0.{self.player.knockback.y+=impulse.y;}else{self.player.vel.y+=impulse.y;}
        self.fluids.notify_external_voxel_light(&mut self.world,&edit.changed);
        self.queue_affected_many(&edit.changed);
        for p in edit.changed{self.redstone.notify(p);self.fluids.notify(p);}
        Some(TerminalResult{destroyed:edit.destroyed,player:r})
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
    a.reset_streaming_around_player();a.mobs.clear();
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
    assert!(a.apply_creeper_terminal_probe(931,at,3,30,&mut w,TerrainRule::Change).is_none());
    assert_eq!(a.survival.health,hp);assert_eq!(w,DamageWindow::default());
    assert_eq!(a.world.get_block(glass),GLASS);assert!(a.world.drenar_mudancas().0.is_empty());
    a.world.set_block_quiet(at.block_pos(),AIR);
    // The explicit non-destructive rule engages actual player effects but
    // does not write terrain. Reset the test player before the clock run.
    let keep=a.apply_creeper_terminal_probe(931,at,3,30,&mut w,TerrainRule::Keep).ok_or("Keep effect refused")?;
    assert!(keep.destroyed.is_empty()&&keep.player.health_loss>0.);
    assert_eq!(a.world.get_block(glass),GLASS);assert_eq!(a.world.get_block(dirt),DIRT);
    a.survival=crate::survival::SurvivalState::new();a.player.knockback=Vec3::ZERO;
    a.player.vel=Vec3::ZERO;let hp=a.survival.health;
    let mut m=Mob::new(MobKind::Creeper,at,931);
    let mut rng=crate::slime_spawn::SchedulerRandom::for_chunk(199,11,ChunkPos::new(0,0));
    assert!(crate::creeper_finalize::apply(&mut m,&mut rng));m.positive_ordinary_spawn();
    a.mobs.push(m);
    let mut probe=super::creeper_tick_app::Probe::default();
    probe.effects=Some(TerminalEffects::new(TerrainRule::Change));a.creeper_tick_probe=Some(probe);
    a.survival.inventory.selected=0;a.survival.inventory.slots[0]=Some(ItemStack::new(&a.items,crate::item::ITEM_FLINT_AND_STEEL,1));
    a.use_right(true);assert_eq!(a.survival.inventory.held().unwrap().durability,Some(63));
    let _=a.world.drenar_mudancas();
    a.mesh_queue.clear();a.mesh_queued.clear();
    let light=a.world.external_light_revision(ChunkPos::new(0,0)).unwrap();
    for _ in 0..29{a.advance_native_world_clock(0.05);}
    assert_eq!(a.survival.health,hp);assert_eq!(a.world.get_block(glass),GLASS);
    assert!(a.creeper_tick_probe.as_ref().unwrap().effects.as_ref().unwrap().receipts.is_empty());
    a.advance_native_world_clock(0.05);
    let got=a.creeper_tick_probe.as_ref().unwrap().effects.as_ref().unwrap();
    assert_eq!(got.receipts.len(),1);let r=got.receipts[0].as_ref().ok_or("Actual terminal effect refused")?;
    assert!(r.player.health_loss>0.&&r.player.health_loss<hp);assert_eq!(a.survival.health,hp-r.player.health_loss);
    assert!(a.player.knockback.x<0.&&a.player.knockback.y>0.);
    assert!(r.destroyed.contains(&(glass,GLASS))&&r.destroyed.contains(&(dirt,DIRT)));
    assert_eq!(a.world.get_block(glass),AIR);assert_eq!(a.world.get_block(dirt),AIR);
    assert_eq!(a.world.get_block(obsidian),OBSIDIAN);assert!(a.mobs.iter().all(|m|m.id!=931));
    let(journal,overflow)=a.world.drenar_mudancas();assert!(!overflow);
    let edits:Vec<_>=journal.into_iter().filter_map(|m|if let MudancaMundo::Edicao(p)=m{Some(p)}else{None}).collect();
    assert_eq!(edits,r.destroyed.iter().map(|x|x.0).collect::<Vec<_>>());assert!(a.redstone.pending()>0);
    assert!(a.world.external_light_revision(ChunkPos::new(0,0)).unwrap()>light);
    assert!(a.mesh_queued.contains(&ChunkPos::new(0,0)));assert!(a.fluids.light_backlog()>0);
    let hp=a.survival.health;
    a.advance_native_world_clock(0.1);assert_eq!(a.survival.health,hp);
    assert_eq!(a.creeper_tick_probe.as_ref().unwrap().effects.as_ref().unwrap().receipts.len(),1);
    assert!(a.save_game(),"{}",a.error_message);drop(a);
    let mut cold=build();cold.current_world=Some(entry.clone());cold.load_save_from(&entry.save_path)?;
    assert_eq!(cold.world.get_block(glass),AIR);assert_eq!(cold.world.get_block(dirt),AIR);assert_eq!(cold.world.get_block(obsidian),OBSIDIAN);
    assert_eq!(cold.survival.health,hp);assert!(cold.mobs.iter().all(|m|m.id!=931));assert!(cold.creeper_tick_probe.is_none());
    println!("CREEPER_TERMINAL_APP_OK actual_clock=1 actual_use=1 terrain_keep=1 unknown_no_mutation=1 actual_hp_motion=1 cell_edits_journal=1 relight_mesh_notify=1 no_replay=1 cold=1");
    Ok(())
}
