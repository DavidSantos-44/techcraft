//! Disposable interactive ordinary-identity rooms. A root and exact
//! world-local marker must agree; no automatic activation for ordinary
//! player worlds. Local data are read only from verified 1.21.1 JAR.
use super::*;
use crate::{block::{AIR,STONE,DIRT,SANDSTONE,OBSIDIAN,WATER,BEDROCK},creeper_game_block_commit::TerrainRule,
    creeper_game_loot::DropRule,creeper_game_effect::Power,vanilla_data::VanillaData,
    native_world_clock::{self,Clock},slime_population::EngineOccupation,
    shell::create_world_entry,save::{PlayerSave,SaveExtras,VillageSave}};
use std::io::Write;
const ROOT_FILE:&str="geral58-bancada.cfg";
const WORLD_FILE:&str="geral58-cena.cfg";
const ROOT_SIGN:&[u8]=b"TECHCRAFT GENERAL58 DISPOSABLE ROOT 1\n";
const KEEP_SIGN:&[u8]=b"TECHCRAFT GENERAL58 CREEPER KEEP 1\n";
const CHANGE_SIGN:&[u8]=b"TECHCRAFT GENERAL58 CREEPER CHANGE 1\n";
const KEEP_NAME:&str="Creeper - IA e escudo";
const CHANGE_NAME:&str="Creeper - terreno e drops";
const PLAYER:Vec3=Vec3::new(3.5,250.,8.5);
const BODY:Vec3=Vec3::new(9.5,250.,8.5);
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) enum RoomKind{Keep,Change}
impl RoomKind{
    fn name(self)->&'static str{match self{Self::Keep=>KEEP_NAME,Self::Change=>CHANGE_NAME}}
    fn marker(self)->&'static [u8]{match self{Self::Keep=>KEEP_SIGN,Self::Change=>CHANGE_SIGN}}
    fn seed(self)->u64{match self{Self::Keep=>199,Self::Change=>200}}
    fn body(self)->u64{match self{Self::Keep=>931,Self::Change=>933}}
    fn terrain(self)->TerrainRule{match self{Self::Keep=>TerrainRule::Keep,Self::Change=>TerrainRule::Change}}
}
pub(super) struct PreparedRoom{kind:RoomKind,data:Option<VanillaData>}
fn plain(path:&Path,dir:bool)->bool{
    let Ok(meta)=path.symlink_metadata()else{return false;};
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if meta.file_attributes()&0x400!=0{return false;}}
    if dir{meta.file_type().is_dir()}else{meta.file_type().is_file()}
}
fn marker(path:&Path,expected:&[u8])->bool{
    plain(path,false)&&path.metadata().is_ok_and(|m|m.len()==expected.len()as u64)&&std::fs::read(path).ok().as_deref()==Some(expected)
}
fn write_new(path:&Path,bytes:&[u8])->Result<(),String>{
    if bytes.is_empty(){return Err("serialização vazia".into());}
    let mut f=std::fs::OpenOptions::new().write(true).create_new(true).open(path).map_err(|e|e.to_string())?;
    f.write_all(bytes).and_then(|_|f.sync_all()).map_err(|e|e.to_string())
}
fn scoped_room(path:&Path)->Result<Option<RoomKind>,String>{
    let Some(parent)=path.parent()else{return Ok(None);};
    let room_mark=parent.join(WORLD_FILE);
    // Absent marker is ordinary; malformed/symlink marker is not.
    if matches!(room_mark.symlink_metadata(),Err(e) if e.kind()==std::io::ErrorKind::NotFound){return Ok(None);}
    let root=crate::launch_root::ordinary_end_root().ok_or("Cena Geral 58 exige a raiz descartável normal.")?;
    if !marker(&root.join(ROOT_FILE),ROOT_SIGN)||!plain(&root.join("mundos"),true)
        ||!plain(parent,true)||!plain(path,false)||!java_end_runtime::ordinary_path(path){return Err("Raiz/cena Geral 58 inválida.".into());}
    let slug=parent.file_name().and_then(|s|s.to_str()).ok_or("Slug inválido")?;
    let Some(kind)=[RoomKind::Keep,RoomKind::Change].into_iter().find(|k|
        slug==crate::shell::sanitize_world_name(k.name())&&marker(&room_mark,k.marker()))else{return Err("Marcador ou nome da cena Geral 58 inválido.".into());};
    if path.file_name().and_then(|n|n.to_str())!=Some(crate::shell::WORLD_SAVE_FILE)
        ||parent.canonicalize().ok()!=root.join("mundos").join(slug).canonicalize().ok(){return Err("Save fora da bancada Geral 58.".into());}
    Ok(Some(kind))
}
fn local_loot()->Result<VanillaData,String>{
    if std::env::var("DADOS_MINECRAFT").is_ok_and(|v|v.eq_ignore_ascii_case("off")){
        return Err("A cena de terreno requer Minecraft Java 1.21.1 local. A cena IA e escudo funciona sem os dados.".into());
    }
    let candidates=super::slime_schedule_app::local_catalog_candidates(crate::texpack::java_data_reference(),&crate::texpack::java_roots());
    for path in candidates{
        // Strict version/catalog probe reads only the local JAR's data;
        // no download, no external audio or generated assets.
        let Ok((biomes,structures))=crate::vanilla_data::slime_spawn_catalogs_from_local_jar(&path)else{continue;};
        if biomes.count()!=64||structures.count()!=6{continue;}
        let Ok(loot)=crate::vanilla_data::load_from_path(&path)else{continue;};
        if [STONE,DIRT,SANDSTONE].into_iter().all(|id|loot.block_loot(id).is_some()){return Ok(loot);}
    }
    Err("Minecraft Java 1.21.1 local com tabelas de pedra, terra e arenito não encontrado. Teste IA e escudo primeiro.".into())
}
pub(super) fn prepare_open(path:&Path)->Result<Option<PreparedRoom>,String>{
    let Some(kind)=scoped_room(path)? else{return Ok(None);};
    let data=match kind{RoomKind::Keep=>None,RoomKind::Change=>Some(local_loot()?)};
    Ok(Some(PreparedRoom{kind,data}))
}
impl App{
    pub(super) fn bind_general58_room(&mut self,room:PreparedRoom)->Result<(),String>{
        let kind=room.kind;
        if self.world.dimension!=Dimension::Overworld||self.base_seed!=kind.seed()||self.world.seed!=kind.seed()
            ||self.native_clock.is_none()||self.survival.mode!=GameMode::Survival{return Err("Estado/seed da cena Geral 58 inválido.".into());}
        let mut matched=0;
        for m in self.mobs.iter_mut().filter(|m|crate::creeper_native_archive::confirmed(m)){
            if m.id!=kind.body()||matched!=0||!m.begin_native_creeper_room(1){return Err("Identidade do Creeper descartável inválida.".into());}
            matched+=1;
        }
        // A completed room may be reopened without its one body.
        self.eco=None;self.eco_texto=None;self.slime_scheduler=None;
        let mut effects=super::creeper_terminal_app::TerminalEffects::new(kind.terrain());
        effects.loot=room.data.map(|data|(data,DropRule::Decay(Power::Ordinary)));
        self.creeper_tick_probe=Some(super::creeper_tick_app::Probe::for_room(kind.body(),effects));
        crate::diag::info(match kind{RoomKind::Keep=>"G58 Creeper: IA/escudo, regra de terreno Keep explícita.",RoomKind::Change=>"G58 Creeper: Change, catálogo local 1.21.1."});
        Ok(())
    }
}
fn stage_room(root:&Path,kind:RoomKind)->Result<(),String>{
    let seed=kind.seed();let mut w=World::new(seed);
    w.generate_area(ChunkPos::new(0,0),2);
    let mut touched=std::collections::BTreeSet::new();
    // A broad isolated platform at high Y. Known cells throughout the
    // anticipated normal radius, no container/block-entity/waterlogged.
    for x in -12..=30{for z in -12..=28{
        touched.insert(ChunkPos::from_world(x,z));
        for y in 243..=255{
            let block=if y==246{BEDROCK}
                else if y==249{if kind==RoomKind::Change&&x>=7&&x<=14&&(5..=12).contains(&z){DIRT}else{STONE}}
                else if y==247||y==248{STONE}else{AIR};
            w.set_block_quiet(IVec3::new(x,y,z),block);
        }
        if x==-12||x==30||z==-12||z==28{for y in 250..=253{w.set_block_quiet(IVec3::new(x,y,z),OBSIDIAN);}}
    }}
    if kind==RoomKind::Keep{
        // One pillar and a shallow lane: obstruct sight, step around it,
        // lure the body into verified source water; terrain Keep only.
        for z in 4..=6{for y in 250..=252{w.set_block_quiet(IVec3::new(6,y,z),STONE);}}
        for x in 7..=12{for z in 12..=14{
            w.set_block_quiet(IVec3::new(x,249,z),WATER);
            w.set_block_quiet(IVec3::new(x,248,z),STONE);
        }}
    }else{
        // Known visible samples, ordinary source can remove dirt/
        // sandstone. The obsidian block demonstrates retained material.
        for z in 6..=10{w.set_block_quiet(IVec3::new(11,250,z),SANDSTONE);}
        w.set_block_quiet(IVec3::new(12,250,8),OBSIDIAN);
    }
    for cp in touched{w.relight_chunk(cp);}
    let clock=Clock::from_parts(6000,0,0,false).map_err(|_|"relógio")?;
    if !native_world_clock::prepare_ordinary_preview(&mut w,clock){return Err("clock stage recusado".into());}
    w.engine_occupation=EngineOccupation::new(clock);
    let mut body=Mob::new(MobKind::Creeper,BODY,kind.body());
    assert_eq!(body.id,kind.body(),"reserved odd body identity");
    let mut rng=crate::slime_spawn::SchedulerRandom::for_chunk(seed,11,ChunkPos::new(0,0));
    if !crate::creeper_finalize::apply(&mut body,&mut rng){return Err("Creeper stage recusado".into());}
    body.positive_ordinary_spawn();
    if !crate::creeper_native_archive::confirmed(&body){return Err("Creeper stage sem proveniência".into());}
    let village=crate::village::VillageState::default();let mobs=[body];
    let(f,c,t,e,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
    let extras=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:None,
        village:Some(VillageSave{state:&village,mobs:&mobs}),endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let items=ItemRegistry::new();let mut st=SurvivalState::new();st.mode=GameMode::Survival;
    st.inventory.slots[0]=Some(ItemStack::new(&items,crate::item::ITEM_SHIELD,1));
    st.inventory.slots[1]=Some(ItemStack::new(&items,crate::item::ITEM_FLINT_AND_STEEL,1));
    st.inventory.slots[2]=Some(ItemStack::new(&items,crate::item::ITEM_BREAD,8));
    let player=PlayerSave::new(PLAYER,-std::f32::consts::FRAC_PI_2,0.,PLAYER,st);
    let entry=create_world_entry(&root.join("mundos"),kind.name(),seed,GameMode::Survival.name()).map_err(|e|e.to_string())?;
    let bytes=save::game_to_bytes_extras(&w,Some(&player),&extras);write_new(&entry.save_path,&bytes)?;
    write_new(&entry.dir.join(WORLD_FILE),kind.marker())?;
    let loaded=save::load_game(&entry.save_path).map_err(|e|e.to_string())?;
    assert_eq!(loaded.world.seed,seed);assert!(loaded.world.native_clock.is_some());
    assert!(loaded.village_mobs.iter().any(|m|m.id==kind.body()&&crate::creeper_native_archive::confirmed(m)),"missing staged native body {:?} ID {}",kind,kind.body());
    Ok(())
}
pub fn prepare_general58_stage(root:&Path)->Result<(),String>{
    if !root.is_absolute(){return Err("raiz absoluta nova obrigatória".into());}
    std::fs::create_dir(root).map_err(|e|e.to_string())?;
    write_new(&root.join(ROOT_FILE),ROOT_SIGN)?;
    stage_room(root,RoomKind::Keep)?;stage_room(root,RoomKind::Change)?;
    println!("GENERAL58_STAGE_OK worlds=2 marked_scope=1 one_native_body_each=1 no_assets=1");Ok(())
}

// CI copies the complete package into another disposable directory and
// supplies this additional marker. Synthetic loot stays only in that copy.
pub fn general58_open_proof()->Result<(),String>{
    let root=crate::launch_root::ordinary_end_root().ok_or("ordinary launch")?;
    if !marker(&root.join("qa-general58-open-proof.txt"),b"TECHCRAFT GENERAL58 DISPOSABLE PROCESS 1\n")
        ||!marker(&root.join(ROOT_FILE),ROOT_SIGN){return Err("disposable stage proof required".into());}
    let worlds=crate::shell::list_worlds(&root.join("mundos"));if worlds.len()!=2{return Err("unexpected worlds".into());}
    let keep=worlds.iter().find(|e|e.name==KEEP_NAME).ok_or("Keep absent")?.clone();
    let change=worlds.iter().find(|e|e.name==CHANGE_NAME).ok_or("Change absent")?.clone();
    let build=||Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("g58-audio.cfg"))));
    fn play(a:&mut App){
        a.screen=ShellScreen::Playing;a.grabbed=true;a.loading=None;a.player.on_ground=true;
        a.settings.difficulty=crate::shell::Difficulty::Normal;a.reset_streaming_around_player();
    }
    let mut a=build();a.current_world=Some(keep.clone());a.load_save_from(&keep.save_path)?;play(&mut a);
    assert!(a.creeper_tick_probe.as_ref().unwrap().room_active());
    assert!(a.mobs.iter().any(|m|m.id==931&&m.native_creeper_entity_attached()));
    let hp=a.survival.health;let shield=a.survival.inventory.held().ok_or("no shield")?;
    a.mouse_right=true;a.use_right(true);
    assert!(a.shield.is_active_in_hands(&a.survival));
    let mut moved=false;
    for _ in 0..180{
        a.update(0.05);
        if let Some(m)=a.mobs.iter().find(|m|m.id==931){moved|=m.pos.x<BODY.x-0.5;}
        else{break;}
    }
    assert!(moved);assert!(a.mobs.iter().all(|m|m.id!=931),"actual App update never reached terminal");
    assert_eq!(a.survival.health,hp);let worn=a.survival.inventory.held().ok_or("shield vanished")?;
    assert!(worn.durability<shield.durability);
    assert_eq!(worn.item,crate::item::ITEM_SHIELD);
    let effects=a.creeper_tick_probe.as_ref().unwrap().effects.as_ref().unwrap();
    let accepted=effects.receipts.last().and_then(|r|r.as_ref()).ok_or("no actual terminal receipt")?;
    assert!(accepted.blocked&&accepted.destroyed.is_empty());assert_eq!(accepted.player.as_ref().unwrap().health_loss,0.);
    assert_eq!(a.world.get_block(IVec3::new(9,249,8)),STONE);
    assert!(a.drops.is_empty());a.mouse_right=false;
    assert!(a.save_game(),"{}",a.error_message);
    drop(a);let mut a=build();a.current_world=Some(keep.clone());a.load_save_from(&keep.save_path)?;
    assert!(a.mobs.iter().all(|m|m.id!=931));assert_eq!(a.survival.inventory.held(),Some(worn));
    assert_eq!(a.survival.health,hp);
    // The actual standard loader refuses Change under DADOS_MINECRAFT=off
    // before it touches the currently opened world.
    assert!(a.load_save_from(&change.save_path).is_err());assert_eq!(a.world.seed,RoomKind::Keep.seed());
    assert_eq!(a.survival.inventory.held(),Some(worn));drop(a);

    let original=std::fs::read(&change.save_path).map_err(|e|e.to_string())?;
    let fixture=root.join("ci-authored-loot");let dir=fixture.join("data/minecraft/loot_table/blocks");
    std::fs::create_dir_all(&dir).map_err(|e|e.to_string())?;
    for (key,item) in [("stone","cobblestone"),("dirt","dirt"),("sandstone","sandstone")]{
        let table=format!(r#"{{"type":"minecraft:block","pools":[{{"rolls":1,"entries":[{{"type":"minecraft:item","name":"minecraft:{item}"}}]}}]}}"#);
        std::fs::write(dir.join(format!("{key}.json")),table).map_err(|e|e.to_string())?;
    }
    let open_change=||->Result<Box<App>,String>{
        let mut a=build();a.current_world=Some(change.clone());
        if scoped_room(&change.save_path)?!=Some(RoomKind::Change){return Err("Change path invalid".into());}
        a.load_save_with_phantom_scope(&change.save_path,None,None,None,false)?;
        let data=crate::vanilla_data::load_from_path(&fixture)?;
        a.bind_general58_room(PreparedRoom{kind:RoomKind::Change,data:Some(data)})?;play(&mut a);Ok(a)
    };
    fn manual(a:&mut App){
        a.player.pos=Vec3::new(7.5,250.,8.5);a.player.yaw=-std::f32::consts::FRAC_PI_2;a.player.pitch=0.;
        a.player.on_ground=true;a.survival.inventory.selected=1;a.use_right(true);
        assert_eq!(a.survival.inventory.held().unwrap().durability,Some(63));
        a.survival.inventory.selected=0;a.mouse_right=true;a.use_right(true);
    }
    let mut a=open_change()?;manual(&mut a);
    for _ in 0..60{a.update(0.05);if a.mobs.iter().all(|m|m.id!=RoomKind::Change.body()){break;}}
    assert!(a.mobs.iter().all(|m|m.id!=RoomKind::Change.body()),"actual manual terminal not reached");
    let effects=a.creeper_tick_probe.as_ref().unwrap().effects.as_ref().unwrap();
    let receipt=effects.receipts.last().and_then(|r|r.as_ref()).ok_or("no Change receipt")?;
    assert!(!receipt.destroyed.is_empty());
    assert!(receipt.destroyed.iter().all(|(p,_)|a.world.get_block(*p)==AIR));
    assert_eq!(a.world.get_block(IVec3::new(12,250,8)),OBSIDIAN);
    assert!(!a.drops.is_empty());let saved=a.drops.iter().map(|d|d.stack.count as usize).sum::<usize>();
    a.mouse_right=false;assert!(a.save_game(),"{}",a.error_message);drop(a);
    let a=open_change()?;assert!(a.mobs.iter().all(|m|m.id!=RoomKind::Change.body()));assert_eq!(a.drops.iter().map(|d|d.stack.count as usize).sum::<usize>(),saved);drop(a);
    // Restore only this disposable process's own staged file, then
    // demonstrate failure semantics with an unsupported block.
    std::fs::write(&change.save_path,original).map_err(|e|e.to_string())?;
    let mut a=open_change()?;
    for x in 8..=10{for z in 7..=9{a.world.set_block_quiet(IVec3::new(x,250,z),crate::block::TORCH);}}
    manual(&mut a);let hp=a.survival.health;let shield=a.survival.inventory.held();
    for _ in 0..60{a.update(0.05);if a.screen==ShellScreen::Error{break;}}
    assert_eq!(a.screen,ShellScreen::Error);let body=a.mobs.iter().find(|m|m.id==RoomKind::Change.body()).ok_or("refused terminal ate its body")?;
    assert!(body.native_creeper_fuse_state().is_some());assert_eq!(a.survival.health,hp);assert_eq!(a.survival.inventory.held(),shield);
    assert!(a.drops.is_empty());assert_eq!(a.world.get_block(IVec3::new(9,250,8)),crate::block::TORCH);
    println!("GENERAL58_OPEN_OK actual_update=1 target_pursuit=1 held_shield=1 keep_terrain=1 shield_cold=1 missing_catalog_refused=1 manual_debit=1 real_change=1 authored_ci_only_loot=1 ground_cold=1 unknown_terminal_body_retained=1");
    Ok(())
}
