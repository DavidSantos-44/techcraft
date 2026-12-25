//! Actual App test-only map use session. No runtime executable can
//! construct this field, select the room, or register these fixture IDs.
//! Native save remains explicitly refused pending a real signed carrier.
use super::*;
use crate::{cartography_core::{MapId,MapStore},cartography_item_carrier::{self as native,MapItemIds,MapHand,MapDelivery,EmptyMapUse},
    cartography_local_catalog_qa::Catalog,updater::sha256_hex};
use std::{fs,path::{Path,PathBuf}};

const SEED:u64=434301;
const SLUG:&str="qa-map-app";
const ROOT_MARK:&[u8]=b"TECHCRAFT MAP APP TEST ROOT 1\n";
const WORLD_MARK:&[u8]=b"TECHCRAFT MAP APP TEST WORLD 1\nseed=434301\n";
const MARK:[(IVec3,crate::block::BlockId);3]=[
    (IVec3::new(1,149,1),crate::block::STONE),
    (IVec3::new(2,149,1),crate::block::SAND),
    (IVec3::new(3,149,1),crate::block::DEEPSLATE)];
fn real(p:&Path,dir:bool)->bool{
    let Ok(m)=p.symlink_metadata()else{return false;};
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return false;}}
    !m.file_type().is_symlink()&&if dir{m.is_dir()}else{m.is_file()}
}
fn marker(p:&Path,bytes:&[u8])->bool{real(p,false)&&p.metadata().is_ok_and(|m|m.len()==bytes.len()as u64)&&fs::read(p).ok().as_deref()==Some(bytes)}
fn world_scope(w:&World)->bool{w.seed==SEED&&w.dimension==Dimension::Overworld&&MARK.iter().all(|&(p,b)|w.is_resident(p)&&w.get_block(p)==b)}
fn profile_ok()->bool{
    !cfg!(feature="qa-camaras")&&!cfg!(feature="qa-cidade-ancestral")&&!cfg!(feature="qa-stonecutter-runtime")
        &&!cfg!(feature="qa-recovery-compass-runtime")&&!cfg!(feature="qa-chiseled-bookshelf-runtime")&&!cfg!(feature="qa-g38-perf-companion")
}
pub(super) struct Session{
    root:PathBuf,path:PathBuf,old_sha:String,ids:MapItemIds,catalog:Catalog,maps:MapStore,rgba:Vec<u8>,last:Option<MapId>,uses:u32,
}
impl Session{
    fn paths(root:&Path)->Option<PathBuf>{
        let worlds=root.join("mundos");let room=worlds.join(SLUG);let file=room.join("mundo.dvxl");
        if !root.is_absolute()||!real(root,true)||root.canonicalize().ok()?.as_path()!=root||!real(&worlds,true)||!real(&room,true)||!real(&file,false)
            ||file.canonicalize().ok()?.as_path()!=file||!marker(&root.join("qa-map-app-root.txt"),ROOT_MARK)
            ||!marker(&room.join("qa-map-app-world.txt"),WORLD_MARK){return None;}
        let entries=fs::read_dir(&worlds).ok()?.collect::<Result<Vec<_>,_>>().ok()?;
        if entries.len()!=1||entries[0].path()!=room{return None;}
        Some(file)
    }
    fn matches(&self,a:&App)->bool{
        profile_ok()&&a.gfx.is_none()&&a.base_seed==SEED&&world_scope(&a.world)
            &&a.current_world.as_ref().is_some_and(|e|e.save_path==self.path)
            &&Self::paths(&self.root).as_ref()==Some(&self.path)
            &&fs::read(&self.path).ok().is_some_and(|b|sha256_hex(&b)==self.old_sha)
    }
    fn authorize(root:&Path,jar:&Path,a:&mut App)->Result<(),String>{
        if !profile_ok()||a.gfx.is_some()||a.cartography_test.is_some()||a.base_seed!=SEED||!world_scope(&a.world){return Err("Invalid test App scope".into());}
        let path=Self::paths(root).ok_or("Invalid disposable map root")?;
        if !a.current_world.as_ref().is_some_and(|e|e.save_path==path){return Err("Wrong currently loaded room".into());}
        if !real(jar,false)||jar.parent()!=Some(root){return Err("Test JAR outside disposable root".into());}
        let old=fs::read(&path).map_err(|e|e.to_string())?;
        let loaded=save::game_from_bytes(&old).map_err(|e|e.to_string())?;
        if loaded.base_seed!=SEED||!world_scope(&loaded.world){return Err("Wrong native room snapshot".into());}
        let catalog=crate::vanilla_data::cartography_catalog_from_local(jar)?;
        let(reg,ids)=ItemRegistry::cartography_test_registry();
        if a.items.get(ids.empty).is_some()||a.items.get(ids.filled).is_some(){return Err("Fixture collision".into());}
        a.items=reg;
        a.cartography_test=Some(Self{root:root.to_owned(),path,old_sha:sha256_hex(&old),ids,catalog,maps:MapStore::default(),rgba:vec![],last:None,uses:0});
        Ok(())
    }
}
impl App{
    pub(super) fn cartography_test_use(&mut self,initial_click:bool){
        // Restrict the test to air use with main empty-map or, only if the
        // main hand is empty, offhand empty-map. No disputed block/mob use,
        // special renderer, sound/stat, creative cloning or placement rule.
        if !initial_click||self.ui_open||self.screen!=ShellScreen::Playing{return;}
        if !self.cartography_test.as_ref().is_some_and(|s|s.matches(self)){return;}
        if raycast(&self.world,self.player.eye(),self.player.look_dir(),6.).is_some(){return;}
        let mut off=self.survival.offhand();
        let Some(s)=self.cartography_test.as_mut()else{return;};
        let hand=match self.survival.inventory.held(){
            Some(stack) if stack.item==s.ids.empty=>MapHand::Main,
            None if off.is_some_and(|st|st.item==s.ids.empty)=>MapHand::Off,
            _=>return,
        };
        let p=self.player.pos.block_pos();
        let result=native::use_empty_map(&mut s.maps,&self.items,s.ids,&mut self.survival.inventory,&mut off,hand,false,self.survival.mode.is_creative(),p.x,p.z,self.world.dimension);
        if let Ok(EmptyMapUse::ServerConsume{map_id,delivery})=result{
            *self.survival.offhand_slot_mut()=off;
            // New map starts empty, convert the actual created map state
            // without claiming Java inventory tick scheduling.
            let(_,_,rgba)=s.catalog.held_inputs(&s.maps,map_id).expect("empty map raster");
            s.rgba=rgba;s.last=Some(map_id);s.uses+=1;
            if let MapDelivery::Drop(stack)=delivery{self.drop_stack(stack,0.);}
        }
    }
    fn cartography_test_sample_last(&mut self,x:i32,z:i32)->Result<bool,String>{
        if !self.cartography_test.as_ref().is_some_and(|s|s.matches(self)){return Err("Invalid map sample scope".into());}
        let s=self.cartography_test.as_mut().unwrap();let id=s.last.ok_or("No created map")?;
        // Explicit diagnostic sample only. No automatic tick/Java schedule
        // asserted. Calls the actual terrain sampler and app store.
        let changed=crate::cartography_world_sample::update_pixel(&mut s.maps,id,&self.world,x,z,
            f64::from(self.player.pos.x),f64::from(self.player.pos.z)).map_err(|e|format!("{e:?}"))?;
        let(_,_,rgba)=s.catalog.held_inputs(&s.maps,id)?;s.rgba=rgba;Ok(changed)
    }
}
#[test]
fn cartography_app_qa_native_empty_map_use_and_save_refused(){
    let root=std::env::temp_dir().join(format!("tc-cartography-app-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    fs::create_dir(&root).unwrap();let root=root.canonicalize().unwrap();struct Clean(PathBuf);impl Drop for Clean{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}let _guard=Clean(root.clone());
    let entry=crate::shell::create_world_entry(&root.join("mundos"),SLUG,SEED,GameMode::Survival.name()).unwrap();assert_eq!(entry.slug,SLUG);
    let path=entry.save_path.clone();let mut world=World::new(SEED);
    world.insert_chunk(crate::chunk::Chunk::new(ChunkPos::new(0,0)));
    for x in 0..16{for z in 0..16{world.set_block_quiet(IVec3::new(x,149,z),crate::block::STONE);}}
    for &(p,b)in &MARK{world.set_block_quiet(p,b);}
    let position=Vec3::new(3.5,150.,3.5);
    let plain=save::game_to_bytes(&world,Some(&save::PlayerSave::new(position,0.,0.,position,SurvivalState::new())),&HashMap::new());
    fs::write(&path,&plain).unwrap();fs::write(root.join("qa-map-app-root.txt"),ROOT_MARK).unwrap();
    let roommark=entry.dir.join("qa-map-app-world.txt");fs::write(&roommark,WORLD_MARK).unwrap();
    let jar=root.join("synthetic-map-app.jar");let assets=crate::cartography_local_catalog_qa::synthetic_archive();fs::write(&jar,&assets).unwrap();
    let mut a=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("map-app-audio.cfg"))));
    assert!(a.items.get(crate::item::ItemId(65000)).is_none()&&a.cartography_test.is_none());
    a.start_loading("Abrir mapa App QA",super::shell_ui::PendingAction::Open(entry.clone()));for _ in 0..5{a.shell_after_draw();}
    assert_eq!(a.screen,ShellScreen::Playing);assert_eq!(a.base_seed,SEED);assert!(a.gfx.is_none());
    assert!(Session::authorize(&root.join("foreign"),&jar,&mut a).is_err());assert!(a.cartography_test.is_none());
    Session::authorize(&root,&jar,&mut a).unwrap();let ids=a.cartography_test.as_ref().unwrap().ids;
    a.player.pitch=1.5;a.grabbed=true;a.survival.inventory.selected=0;
    a.survival.inventory.slots[0]=Some(ItemStack::new(&a.items,ids.empty,1));
    let before=a.survival.inventory.clone();a.use_right(false);assert_eq!(a.survival.inventory,before);
    assert!(a.cartography_test.as_ref().unwrap().maps.is_empty());
    // A real block hit is deliberately not intercepted in this air-only
    // contract. Tampered scope also causes a no-op.
    a.player.pitch=-1.5;a.use_right(true);assert!(a.cartography_test.as_ref().unwrap().maps.is_empty());a.player.pitch=1.5;
    fs::write(&roommark,b"tampered").unwrap();a.use_right(true);assert_eq!(a.survival.inventory,before);assert!(a.cartography_test.as_ref().unwrap().maps.is_empty());fs::write(&roommark,WORLD_MARK).unwrap();
    a.use_right(true);let s=a.cartography_test.as_ref().unwrap();let id=s.last.unwrap();
    assert_eq!(s.uses,1);assert_eq!(s.maps.len(),1);assert!(s.rgba.iter().all(|&b|b==0));assert_eq!(s.rgba.len(),65536);
    let filled=a.survival.inventory.slots[0].unwrap();assert_eq!(filled.item,ids.filled);assert!(filled.components.map_payload().is_some());
    let spec=s.maps.get(id).unwrap().spec();assert_eq!((spec.center_x,spec.center_z,spec.scale),(0,0,0));
    a.use_right(true);assert_eq!(a.cartography_test.as_ref().unwrap().maps.len(),1); // filled use no new map
    assert!(a.cartography_test_sample_last(65,65).unwrap());
    let s=a.cartography_test.as_ref().unwrap();let packed=s.maps.get(id).unwrap().color(65,65).unwrap();let offset=(65*128+65)*4;
    assert_ne!(packed,0);assert_eq!(&s.rgba[offset..offset+4],&crate::cartography_raster_rgba::packed_abgr(packed).unwrap().to_le_bytes());
    // Actual App inventory clicks, not direct map-ID reassignment.
    a.open_ui(2,2);let l=a.personal_inventory_base_layout();
    let click=|a:&mut App,r:crate::hud::Rect|{a.mouse_ndc=((r.0+r.2)*0.5,(r.1+r.3)*0.5);a.ui_click(false);};
    click(&mut a,l.inventory[0]);assert_eq!(a.cursor_stack,Some(filled));click(&mut a,l.inventory[9]);assert!(a.cursor_stack.is_none());
    assert_eq!(a.survival.inventory.slots[9],Some(filled));a.close_ui();a.grabbed=true;
    // Offhand with truly empty main hand, no fabricated general precedence.
    a.survival.inventory.selected=8;a.survival.set_offhand(Some(ItemStack::new(&a.items,ids.empty,1)),&a.items).unwrap();
    a.use_right(true);let s=a.cartography_test.as_ref().unwrap();assert_eq!(s.maps.len(),2);assert_ne!(s.last,Some(id));
    let off=a.survival.offhand().unwrap();assert_eq!(off.item,ids.filled);assert_ne!(off.components,filled.components);
    // Full inventory + stack of two empty maps: actual world drop is
    // materialized by App::drop_stack, preserving the distinct typed ID.
    a.survival.inventory.slots.fill(Some(ItemStack::new(&a.items,crate::item::ITEM_STONE,64)));
    a.survival.inventory.selected=4;a.survival.inventory.slots[4]=Some(ItemStack::new(&a.items,ids.empty,2));
    let count=a.drops.len();a.use_right(true);let s=a.cartography_test.as_ref().unwrap();assert_eq!(s.maps.len(),3);assert_eq!(s.uses,3);
    assert_eq!(a.survival.inventory.slots[4].unwrap().count,1);assert_eq!(a.drops.len(),count+1);
    let drop=a.drops.last().unwrap();assert_eq!(drop.stack.item,ids.filled);assert_ne!(drop.stack.components,off.components);assert_eq!(drop.pickup_delay,1.);
    assert!(crate::drops::ground_state_valid(drop.pos,drop.vel,drop.age,drop.pickup_delay));
    let maps=s.maps.encode();let inventory=a.survival.inventory.clone();
    assert!(!a.save_game());assert_eq!(fs::read(&path).unwrap(),plain);assert_eq!(a.survival.inventory,inventory);assert_eq!(a.cartography_test.as_ref().unwrap().maps.encode(),maps);
    assert!(!a.save_game_native(None,#[cfg(feature="qa-feather-runtime-room")] None));assert_eq!(fs::read(&path).unwrap(),plain);
    assert!(a.load_save_from(&path).is_err());a.swap_to_dimension(Dimension::Final);assert_eq!(a.world.dimension,Dimension::Overworld);
    a.create_world();assert_eq!(a.screen,ShellScreen::Error);assert_eq!(fs::read(&path).unwrap(),plain);assert_eq!(fs::read(&jar).unwrap(),assets);
    println!("CARTOGRAPHY_APP_TEST_SCOPE_OK headless=1 main=1 offhand=1 full_drop=1 identities=3 ui_clicks=2 blank_rgba=65536 sampled_color={packed} held_repeat_noop=1 initial_noop=1 tamper_noop=1 block_hit_noop=1 save_refused=2 foreign_load_refused=1 create_refused=1 dimension_refused=1 native_bytes_unchanged=1 local_jar_unchanged=1 production_registry=0 renderer=0");
}
