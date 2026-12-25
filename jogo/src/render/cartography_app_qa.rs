//! Actual App test-only map use session. No runtime executable can
//! construct this field, select the room, or register these fixture IDs.
//! Native save remains explicitly refused pending a real signed carrier.
use super::*;
use crate::{cartography_core::{MapId,MapStore,Preview},cartography_item_carrier::{self as native,MapItemIds,MapHand,MapDelivery,EmptyMapUse},
    cartography_local_catalog_qa::Catalog,updater::sha256_hex,save::cartography_native_qa as carrier};
use std::{fs,path::{Path,PathBuf}};

const SEED:u64=434301;
const APP_CRAFT_TABLE:IVec3=IVec3::new(6,150,6);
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
    root:PathBuf,path:PathBuf,old_sha:String,ids:MapItemIds,catalog:Catalog,maps:MapStore,rgba:Vec<u8>,last:Option<MapId>,uses:u32,persistence:bool,source:Option<(PathBuf,String)>,
    table_open:bool,table_preview:Option<Preview>,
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
    fn source_marker(sha:&str)->String{format!("TECHCRAFT MCQ1 APP SOURCE 1\nsha256={sha}\n")}
    fn source_hash(path:&Path)->Option<String>{
        if !real(path,false)||path.metadata().ok()?.len()>64*1024*1024{return None;}
        fs::read(path).ok().map(|b|sha256_hex(&b))
    }
    fn source_valid(&self)->bool{
        match &self.source{
            None=>!self.persistence,
            Some((path,sha))=>self.persistence&&path.parent()==Some(self.root.as_path())
                &&marker(&self.root.join("qa-map-persist-source.txt"),Self::source_marker(sha).as_bytes())
                &&Self::source_hash(path).as_deref()==Some(sha.as_str()),
        }
    }
    fn world_scope(&self,w:&World)->bool{if self.persistence{carrier::app_world_scope(w)}else{world_scope(w)}}
    fn expected_path(&self)->Option<PathBuf>{
        if self.persistence{carrier::app_room_path(&self.root)}else{Self::paths(&self.root)}
    }
    pub(super) fn matches(&self,a:&App)->bool{
        profile_ok()&&self.source_valid()&&a.gfx.is_none()&&a.base_seed==(if self.persistence{carrier::APP_SEED}else{SEED})&&self.world_scope(&a.world)
            &&a.current_world.as_ref().is_some_and(|e|e.save_path==self.path)
            &&self.expected_path().as_ref()==Some(&self.path)
            &&fs::read(&self.path).ok().is_some_and(|b|sha256_hex(&b)==self.old_sha)
    }
    pub(super) fn allows_open(&self,a:&App,path:&Path)->bool{
        self.persistence&&profile_ok()&&self.source_valid()&&a.gfx.is_none()&&self.path==path
            &&self.expected_path().as_ref()==Some(&self.path)
            &&fs::read(path).ok().is_some_and(|b|sha256_hex(&b)==self.old_sha)
    }
    pub(super) fn load_app(&self,a:&App,path:&Path)->Result<carrier::AppLoaded,String>{
        if !self.allows_open(a,path){return Err("Mapa QA: troca/reabertura recusada fora da sala persistente".into());}
        carrier::app_open(&self.root,path,&self.old_sha,&a.items,self.ids).map_err(|e|format!("{e:?}"))
    }
    pub(super) fn restore_map_state(&mut self,maps:MapStore){
        self.maps=maps;self.last=None;self.rgba.clear();self.uses=0;self.close_table();
    }
    pub(super) fn save_preflight(&self,a:&App)->bool{
        self.persistence&&self.matches(a)&&!self.table_open&&!a.ui_open&&a.cursor_stack.is_none()
            &&a.craft_grid.cells.iter().all(Option::is_none)&&a.cpu_grid.iter().all(Option::is_none)
            &&a.eco.is_none()&&a.eco_texto.is_none()&&a.shulker_session.is_none()&&a.city_profile.is_none()
            &&a.phantom_timing.is_none()&&a.advancement_session.is_none()
    }
    pub(super) fn projection(&self,a:&App)->Result<carrier::AppProjection,String>{
        let player=save::PlayerSave::new(a.player.pos,a.player.yaw,a.player.pitch,a.spawn,a.survival.clone());
        carrier::project_app(&a.world,&player,&a.chests,&a.drops,&self.maps,&a.items,self.ids).map_err(|e|format!("{e:?}"))
    }
    pub(super) fn persist_native(&self,path:&Path,native:&[u8],projection:&carrier::AppProjection,items:&ItemRegistry)->Result<String,String>{
        if !self.persistence||self.path!=path{return Err("Not a map persistence scope".into());}
        let bytes=projection.encode_app(native,&self.maps,items,self.ids).map_err(|e|format!("{e:?}"))?;
        carrier::app_persist(&self.root,path,&self.old_sha,&bytes,items,self.ids).map_err(|e|format!("{e:?}"))
    }
    pub(super) fn committed(&mut self,sha:String){self.old_sha=sha;}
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
        a.cartography_test=Some(Self{root:root.to_owned(),path,old_sha:sha256_hex(&old),ids,catalog,maps:MapStore::default(),rgba:vec![],last:None,uses:0,persistence:false,source:None,table_open:false,table_preview:None});
        Ok(())
    }
    fn authorize_persist(root:&Path,jar:&Path,a:&mut App)->Result<(),String>{
        if !profile_ok()||a.gfx.is_some()||a.cartography_test.is_some(){return Err("Invalid map persistence App".into());}
        let path=carrier::app_room_path(root).ok_or("Invalid map persistence root")?;
        if !real(jar,false)||jar.parent()!=Some(root){return Err("Test JAR outside disposable root".into());}
        let old=fs::read(&path).map_err(|e|e.to_string())?;let old_sha=sha256_hex(&old);
        let jar_sha=Self::source_hash(jar).ok_or("Map source unreadable")?;
        if !marker(&root.join("qa-map-persist-source.txt"),Self::source_marker(&jar_sha).as_bytes()){return Err("Map source marker mismatch".into());}
        let catalog=crate::vanilla_data::cartography_catalog_from_local(jar)?;
        let(reg,ids)=ItemRegistry::cartography_test_registry();
        if a.items.get(ids.empty).is_some()||a.items.get(ids.filled).is_some(){return Err("Fixture collision".into());}
        // The parsed local recipe is admitted only to this isolated App.
        // Refuse if ordinary recipes already claim its output or pattern.
        let recipe=catalog.fixture_recipe(ids,&reg)?;
        if a.recipes.iter().any(|r|r.output==ids.empty||r.output==ids.filled)
            ||crate::crafting::find_recipe(&a.recipes,&recipe.pattern,3,3).is_some(){return Err("Map recipe collision".into());}
        // Validate the exact existing file before changing App identity.
        carrier::app_open(root,&path,&old_sha,&reg,ids).map_err(|e|format!("{e:?}"))?;
        a.items=reg;a.recipes.push(recipe);
        a.cartography_test=Some(Self{root:root.to_path_buf(),path,old_sha,ids,catalog,maps:MapStore::default(),rgba:vec![],last:None,uses:0,persistence:true,source:Some((jar.to_path_buf(),jar_sha)),table_open:false,table_preview:None});
        Ok(())
    }
}
impl Session{
    pub(super) fn table_open(&self)->bool{self.table_open}
    pub(super) fn close_table(&mut self){self.table_open=false;self.table_preview=None;}
}
impl App{
    /// Explicit diagnostic entry to a real App slot event path. No
    /// existing ordinary block is treated as a cartography table.
    fn cartography_test_open_table(&mut self)->bool{
        if !self.cartography_test.as_ref().is_some_and(|s|s.persistence&&s.matches(self))
            ||self.screen!=ShellScreen::Playing||self.ui_open||self.survival.mode.is_creative(){return false;}
        self.open_ui(1,2);
        let s=self.cartography_test.as_mut().unwrap();s.table_open=true;s.table_preview=None;true
    }
    pub(super) fn cartography_table_click(&mut self,right:bool){
        if !self.ui_open||self.craft_grid.width!=1||self.craft_grid.height!=2
            ||!self.cartography_test.as_ref().is_some_and(|s|s.table_open&&s.persistence&&s.matches(self)){return;}
        // Diagnostic generic rects only, no Java GUI skin/placement.
        let layout=self.personal_inventory_base_layout();
        let Some(hit)=inventory_hit_test(&layout,self.mouse_ndc)else{return;};
        let shift=ui_shift_pressed(self.mod_keys());
        let s=self.cartography_test.as_mut().unwrap();
        match hit{
            UiHit::Inventory(slot)=>self.cursor_stack=self.survival.inventory.click_slot(slot,self.cursor_stack.take(),right,&self.items),
            UiHit::Craft(i) if i<2=>{
                if let Some(cursor)=self.cursor_stack{
                    let valid=if i==0{s.ids.read_map(cursor,&s.maps,&self.items).is_ok()}else{s.ids.read_material(cursor,&self.items).is_ok()};
                    if !valid{return;}
                }
                self.cursor_stack=crate::item::click_stack_slot(&mut self.craft_grid.cells[i],self.cursor_stack,right,&self.items);
                s.table_preview=native::NativeTable{input:self.craft_grid.cells[0],material:self.craft_grid.cells[1]}.preview(&s.maps,&self.items,s.ids).ok();
            }
            UiHit::Output=>{
                // Only left-click take is certified here. Quick-move,
                // right take, hotbar swap, sound and Java screen visuals
                // await exact source/real block implementation.
                if right||shift{return;}
                let Some(expected)=s.table_preview else{return;};
                let mut table=native::NativeTable{input:self.craft_grid.cells[0],material:self.craft_grid.cells[1]};
                if table.take(&mut s.maps,&self.items,s.ids,expected,&mut self.cursor_stack).is_ok(){
                    self.craft_grid.cells[0]=table.input;self.craft_grid.cells[1]=table.material;
                }
                s.table_preview=table.preview(&s.maps,&self.items,s.ids).ok();
            }
            _=>{}
        }
    }
    pub(super) fn cartography_test_use(&mut self,initial_click:bool){
        // Restrict the test to air use with main empty-map or, only if the
        // main hand is empty, offhand empty-map. No disputed block/mob use,
        // special renderer, sound/stat, creative cloning or placement rule.
        if !initial_click||self.ui_open||self.screen!=ShellScreen::Playing{return;}
        if !self.cartography_test.as_ref().is_some_and(|s|s.matches(self)){return;}
        if let Some(h)=raycast(&self.world,self.player.eye(),self.player.look_dir(),6.){
            if self.cartography_test.as_ref().is_some_and(|s|s.persistence){
                if h.block==carrier::APP_CHEST&&crate::block::is_chest(h.id){
                    self.open_chest(h.block);
                }else if h.block==APP_CRAFT_TABLE&&h.id==crate::block::CRAFTING_TABLE{
                    self.open_ui(3,3);
                }
            }
            return;
        }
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

#[test]
fn cartography_app_mcq1_native_save_and_reopen_real(){
    let root=std::env::temp_dir().join(format!("tc-mcq1-app-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    fs::create_dir(&root).unwrap();let root=root.canonicalize().unwrap();struct Clean(PathBuf);impl Drop for Clean{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}let _guard=Clean(root.clone());
    let entry=crate::shell::create_world_entry(&root.join("mundos"),carrier::APP_SLUG,carrier::APP_SEED,GameMode::Survival.name()).unwrap();
    let path=entry.save_path.clone();let mut world=World::new(carrier::APP_SEED);
    world.insert_chunk(crate::chunk::Chunk::new(ChunkPos::new(0,0)));
    for x in 0..16{for z in 0..16{world.set_block_quiet(IVec3::new(x,149,z),crate::block::STONE);}}
    for &(p,b)in &carrier::APP_MARK{world.set_block_quiet(p,b);}
    world.set_block_quiet(carrier::APP_CHEST,crate::block::CHEST);
    let normal=ItemRegistry::new();let mut chest=ChestState::new();chest.slots[0]=Some(ItemStack::new(&normal,crate::item::ITEM_STONE,7));
    let chests=HashMap::from([(carrier::APP_CHEST,chest)]);
    let(furnaces,button_timers,enchanting,anvils)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
    let extras=save::SaveExtras{furnaces:&furnaces,chests:&chests,button_timers:&button_timers,enchanting:&enchanting,anvils:&anvils,
        tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let position=Vec3::new(3.5,150.,3.5);let mut state=SurvivalState::new();state.inventory.slots[6]=Some(ItemStack::new(&normal,crate::item::ITEM_STONE,4));
    let plain=save::game_to_bytes_extras(&world,Some(&save::PlayerSave::new(position,0.,0.,position,state)),&extras);
    fs::write(&path,&plain).unwrap();fs::write(root.join("qa-map-persist-root.txt"),carrier::APP_ROOT_MARK).unwrap();
    let roommark=entry.dir.join("qa-map-persist-world.txt");fs::write(&roommark,carrier::APP_WORLD_MARK).unwrap();
    let jar=root.join("synthetic-map-persist.jar");let assets=crate::cartography_local_catalog_qa::synthetic_archive();fs::write(&jar,&assets).unwrap();
    let source_mark=root.join("qa-map-persist-source.txt");let source_bytes=Session::source_marker(&sha256_hex(&assets));fs::write(&source_mark,source_bytes.as_bytes()).unwrap();
    let make=||Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("mcq1-app-audio.cfg"))));
    let mut a=make();assert!(a.load_save_from(&path).is_err());assert!(a.cartography_test.is_none());
    // Ordinary loader can still read the original plain DVXL; marked
    // App room never opens in an unbound App test session.
    assert!(save::load_game(&path).is_ok());
    assert!(Session::authorize_persist(&root.join("foreign"),&jar,&mut a).is_err());
    Session::authorize_persist(&root,&jar,&mut a).unwrap();let ids=a.cartography_test.as_ref().unwrap().ids;
    let reopen=|a:&mut App|{
        a.start_loading("Abrir MCQ1 App QA",super::shell_ui::PendingAction::Open(entry.clone()));for _ in 0..5{a.shell_after_draw();}
        assert_eq!(a.screen,ShellScreen::Playing,"{}",a.error_message);assert_eq!(a.base_seed,carrier::APP_SEED);
    };
    reopen(&mut a);
    let create=|a:&mut App,slot:usize|{
        a.player.pitch=1.5;a.grabbed=true;a.survival.inventory.selected=slot;
        assert!(a.survival.inventory.slots[slot].is_none());
        a.survival.inventory.slots[slot]=Some(ItemStack::new(&a.items,ids.empty,1));
        a.use_right(true);let stack=a.survival.inventory.slots[slot].unwrap();assert_eq!(stack.item,ids.filled);stack
    };
    let chest_map=create(&mut a,0);assert!(a.cartography_test_sample_last(65,65).unwrap());
    let aim_chest=|a:&mut App|{
        let p=carrier::APP_CHEST;let d=Vec3::new(p.x as f32+0.5,p.y as f32+0.5,p.z as f32+0.5)-a.player.eye();
        a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));a.grabbed=true;a.use_right(true);
        assert!(a.ui_open&&a.chest_open==Some(p));
    };
    let click=|a:&mut App,r:crate::hud::Rect|{a.mouse_ndc=((r.0+r.2)*0.5,(r.1+r.3)*0.5);a.ui_click(false);};
    aim_chest(&mut a);let(l,_)=a.chest_layout_for(false);
    click(&mut a,l.inventory[0]);assert_eq!(a.cursor_stack,Some(chest_map));click(&mut a,l.chest[2]);assert!(a.cursor_stack.is_none());
    a.close_ui();assert_eq!(a.chests[&carrier::APP_CHEST].slots[2],Some(chest_map));
    let held_map=create(&mut a,1);assert!(a.cartography_test_sample_last(66,65).unwrap());
    a.survival.inventory.selected=8;a.survival.set_offhand(Some(ItemStack::new(&a.items,ids.empty,1)),&a.items).unwrap();a.use_right(true);
    let off_map=a.survival.offhand().unwrap();assert_eq!(off_map.item,ids.filled);assert!(a.cartography_test_sample_last(67,65).unwrap());
    let drop_map=create(&mut a,4);a.drop_key();assert!(a.survival.inventory.slots[4].is_none());
    a.survival.inventory.selected=6;a.drop_key();assert_eq!(a.drops.len(),2);assert_eq!(a.drops[0].stack,drop_map);
    assert_eq!(a.drops[1].stack.item,crate::item::ITEM_STONE);assert_eq!(a.survival.inventory.slots[6].unwrap().count,3);
    // Blank stock has no MapId; exercise existing UI transfer and Q drop.
    let blank=ItemStack::new(&a.items,ids.empty,8);
    a.survival.inventory.slots[5]=Some(blank);
    aim_chest(&mut a);let(l,_)=a.chest_layout_for(false);
    click(&mut a,l.inventory[5]);click(&mut a,l.chest[3]);assert!(a.cursor_stack.is_none());a.close_ui();
    a.survival.inventory.slots[5]=Some(ItemStack::new(&a.items,ids.empty,3));a.survival.inventory.selected=5;a.drop_key();
    assert_eq!(a.drops.len(),3);assert_eq!(a.drops[2].stack,ItemStack::new(&a.items,ids.empty,1));
    assert_eq!(a.survival.inventory.slots[5],Some(ItemStack::new(&a.items,ids.empty,2)));
    let initial_maps=a.cartography_test.as_ref().unwrap().maps.encode();
    assert_eq!(a.cartography_test.as_ref().unwrap().maps.len(),4);
    let initial_inv=a.survival.inventory.clone();let initial_chests=a.chests.clone();let initial_drops=a.drops.clone();
    // Raw filled map, fixture pane and named blank cannot silently become
    // another item or lose metadata; restore scratch slots after refusal.
    for bad in [ItemStack::new(&a.items,ids.filled,1),ItemStack::new(&a.items,ids.glass_pane,1),
        ItemStack{name:crate::item::ItemName::new("named blank"),..blank},ItemStack{count:65,..blank}]{
        a.survival.inventory.slots[7]=Some(bad);
        assert!(!a.save_game());assert_eq!(fs::read(&path).unwrap(),plain);assert_eq!(a.survival.inventory.slots[7],Some(bad));
        a.survival.inventory.slots[7]=None;a.screen=ShellScreen::Playing;
    }
    a.survival.armor[0]=Some(held_map);
    assert!(!a.save_game());assert_eq!(fs::read(&path).unwrap(),plain);assert_eq!(a.survival.armor[0],Some(held_map));
    a.survival.armor[0]=None;a.screen=ShellScreen::Playing;
    fs::write(&source_mark,b"wrong source").unwrap();assert!(!a.save_game());assert_eq!(fs::read(&path).unwrap(),plain);
    fs::write(&source_mark,source_bytes.as_bytes()).unwrap();a.screen=ShellScreen::Playing;
    // Tampered marker and occupied temp file are failures without disk or
    // live map loss. They also demonstrate no silent legacy fallback.
    fs::write(&roommark,b"bad marker").unwrap();assert!(!a.save_game());assert_eq!(fs::read(&path).unwrap(),plain);fs::write(&roommark,carrier::APP_WORLD_MARK).unwrap();
    a.screen=ShellScreen::Playing;let temp=path.with_extension("mcq1-tmp");fs::write(&temp,b"occupied").unwrap();
    assert!(!a.save_game());assert_eq!(fs::read(&path).unwrap(),plain);assert_eq!(fs::read(&temp).unwrap(),b"occupied");fs::remove_file(&temp).unwrap();
    a.screen=ShellScreen::Playing;
    a.save_and_title();assert_eq!(a.screen,ShellScreen::Title,"{}",a.error_message);
    let sealed=fs::read(&path).unwrap();assert!(sealed.starts_with(b"MCQ1"));assert!(save::load_game(&path).is_err());
    assert_eq!(a.survival.inventory,initial_inv);assert_eq!(a.survival.offhand(),Some(off_map));assert_eq!(a.chests,initial_chests);assert_eq!(a.drops,initial_drops);
    assert_eq!(a.cartography_test.as_ref().unwrap().maps.encode(),initial_maps);
    // Untrusted rewrite of an already persisted file is refused (no
    // overwrite). Restore exact fixture bytes for the intended reopen.
    let mut foreign=sealed.clone();foreign[4]^=1;fs::write(&path,&foreign).unwrap();
    assert!(!a.save_game());assert_eq!(fs::read(&path).unwrap(),foreign);fs::write(&path,&sealed).unwrap();
    drop(a);
    let mut b=make();assert!(b.load_save_from(&path).is_err());
    let mut changed_source=assets.clone();changed_source.push(0);fs::write(&jar,&changed_source).unwrap();
    assert!(Session::authorize_persist(&root,&jar,&mut b).is_err());assert!(b.cartography_test.is_none()&&b.items.get(ids.empty).is_none());
    fs::write(&jar,&assets).unwrap();
    Session::authorize_persist(&root,&jar,&mut b).unwrap();reopen(&mut b);
    assert_eq!(b.survival.inventory.slots,initial_inv.slots);assert_eq!(b.survival.offhand(),Some(off_map));assert_eq!(b.chests,initial_chests);
    assert_eq!(b.drops,initial_drops);assert!(b.drops.iter().zip(&initial_drops).all(|(a,b)|carrier::drop_bits_equal(a,b)));assert_eq!(b.cartography_test.as_ref().unwrap().maps.encode(),initial_maps);
    assert_eq!(b.survival.inventory.slots[1],Some(held_map));
    // Move the chest map through the real UI after reopen and persist
    // again. It exists in exactly one location after the second reopen.
    aim_chest(&mut b);let(l,_)=b.chest_layout_for(false);
    click(&mut b,l.chest[2]);assert_eq!(b.cursor_stack,Some(chest_map));click(&mut b,l.inventory[9]);assert!(b.cursor_stack.is_none());b.close_ui();
    assert_eq!(b.chests[&carrier::APP_CHEST].slots[2],None);assert_eq!(b.survival.inventory.slots[9],Some(chest_map));
    b.save_and_title();assert_eq!(b.screen,ShellScreen::Title,"{}",b.error_message);let sealed2=fs::read(&path).unwrap();assert_ne!(sealed2,sealed);drop(b);
    let mut c=make();Session::authorize_persist(&root,&jar,&mut c).unwrap();reopen(&mut c);
    assert_eq!(c.survival.inventory.slots[1],Some(held_map));assert_eq!(c.survival.inventory.slots[9],Some(chest_map));assert_eq!(c.survival.offhand(),Some(off_map));
    assert_eq!(c.chests[&carrier::APP_CHEST].slots[2],None);assert_eq!(c.chests[&carrier::APP_CHEST].slots[0],chests[&carrier::APP_CHEST].slots[0]);assert_eq!(c.drops,initial_drops);assert!(c.drops.iter().zip(&initial_drops).all(|(a,b)|carrier::drop_bits_equal(a,b)));
    assert_eq!(c.cartography_test.as_ref().unwrap().maps.encode(),initial_maps);
    let claims:Vec<_>=c.survival.inventory.slots.iter().copied().flatten().chain(c.survival.offhand())
        .chain(c.chests.values().flat_map(|b|b.slots.iter().copied().flatten())).chain(c.drops.iter().map(|d|d.stack))
        .filter_map(|s|s.components.map_payload()).collect();
    assert_eq!(claims.len(),4);let unique:std::collections::HashSet<_>=claims.iter().copied().collect();assert_eq!(unique.len(),4);
    // MapStore allocation resumes, no old map identity overwritten.
    let created=create(&mut c,3);assert!(!unique.contains(&created.components.map_payload().unwrap()));
    assert_eq!(c.cartography_test.as_ref().unwrap().maps.len(),5);assert!(c.save_game());
    assert!(fs::read(&path).unwrap().starts_with(b"MCQ1"));assert!(save::load_game(&path).is_err());assert_eq!(fs::read(&jar).unwrap(),assets);
    // Transfer the filled offhand into an empty inventory slot and preserve
    // new blank offhand stock through a third native reopen.
    c.survival.inventory.slots[7]=Some(c.survival.offhand().unwrap());
    let off_blank=ItemStack::new(&c.items,ids.empty,3);
    c.survival.set_offhand(Some(off_blank),&c.items).unwrap();
    c.save_and_title();assert_eq!(c.screen,ShellScreen::Title,"{}",c.error_message);drop(c);
    let mut d=make();Session::authorize_persist(&root,&jar,&mut d).unwrap();reopen(&mut d);
    assert_eq!(d.survival.offhand(),Some(off_blank));assert_eq!(d.survival.inventory.slots[7],Some(off_map));
    assert_eq!(d.survival.inventory.slots[5],Some(ItemStack::new(&d.items,ids.empty,2)));
    assert_eq!(d.chests[&carrier::APP_CHEST].slots[3],Some(blank));assert_eq!(d.drops,initial_drops);
    assert_eq!(d.cartography_test.as_ref().unwrap().maps.len(),5);
    d.survival.inventory.selected=5;d.player.pitch=1.5;d.grabbed=true;d.use_right(true);
    assert_eq!(d.survival.inventory.slots[5],Some(ItemStack::new(&d.items,ids.empty,1)));
    assert_eq!(d.cartography_test.as_ref().unwrap().maps.len(),6);assert!(d.save_game());
    println!("CARTOGRAPHY_APP_MCQ1_BLANK_OK inventory=2 chest=8 drop=1 offhand=3 reopens=3 used_after_reopen=1 maps_created=1 raw_filled_refused=1 pane_refused=1 named_refused=1 overcap_refused=1");
    if let Some(out)=std::env::var_os("TECHCRAFT_QA_MCQ1_APP_OUT"){
        use std::io::Write;
        let out=PathBuf::from(out);assert!(out.is_absolute()&&!out.exists());
        let mut f=fs::OpenOptions::new().create_new(true).write(true).open(out).unwrap();f.write_all(&fs::read(&path).unwrap()).unwrap();
    }
    println!("CARTOGRAPHY_APP_MCQ1_PERSIST_OK headless=1 inventory=2 offhand=1 chest_move=1 drop_map=1 ordinary_drop=1 unique_claims=4 maps=5 native_reopens=2 native_pipeline=1 stale_refused=1 marker_refused=1 raw_filled_refused=1 typed_armor_refused=1 temp_refused=1 ordinary_refused=1 source_mismatch_refused=2 source_unchanged=1 physical_bits_exact=1 production_registry=0 renderer=0");
}

#[test]
fn cartography_app_mcq1_local_recipe_actual_crafting_clicks(){
    use crate::item::{ITEM_PAPER,ITEM_COMPASS,ITEM_STONE};
    let root=std::env::temp_dir().join(format!("tc-map-craft-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    fs::create_dir(&root).unwrap();let root=root.canonicalize().unwrap();struct Clean(PathBuf);impl Drop for Clean{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}let _guard=Clean(root.clone());
    let entry=crate::shell::create_world_entry(&root.join("mundos"),carrier::APP_SLUG,carrier::APP_SEED,GameMode::Survival.name()).unwrap();
    let path=entry.save_path.clone();let mut world=World::new(carrier::APP_SEED);world.insert_chunk(crate::chunk::Chunk::new(ChunkPos::new(0,0)));
    for x in 0..16{for z in 0..16{world.set_block_quiet(IVec3::new(x,149,z),crate::block::STONE);}}
    for &(p,b)in &carrier::APP_MARK{world.set_block_quiet(p,b);}
    world.set_block_quiet(APP_CRAFT_TABLE,crate::block::CRAFTING_TABLE);
    let normal=ItemRegistry::new();let position=Vec3::new(3.5,150.,3.5);
    let mut state=SurvivalState::new();state.inventory.slots[0]=Some(ItemStack::new(&normal,ITEM_PAPER,16));state.inventory.slots[1]=Some(ItemStack::new(&normal,ITEM_COMPASS,2));state.inventory.slots[2]=Some(ItemStack::new(&normal,ITEM_STONE,1));
    let plain=save::game_to_bytes(&world,Some(&save::PlayerSave::new(position,0.,0.,position,state)),&HashMap::new());
    fs::write(&path,&plain).unwrap();fs::write(root.join("qa-map-persist-root.txt"),carrier::APP_ROOT_MARK).unwrap();
    let roommark=entry.dir.join("qa-map-persist-world.txt");fs::write(&roommark,carrier::APP_WORLD_MARK).unwrap();
    let jar=root.join("synthetic-map-craft.jar");let source=crate::cartography_local_catalog_qa::synthetic_archive();fs::write(&jar,&source).unwrap();
    let source_mark=root.join("qa-map-persist-source.txt");let source_bytes=Session::source_marker(&sha256_hex(&source));fs::write(&source_mark,source_bytes.as_bytes()).unwrap();
    let make=||Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("mcq1-craft-audio.cfg"))));
    let reopen=|a:&mut App|{
        a.start_loading("Abrir MCQ1 crafting QA",super::shell_ui::PendingAction::Open(entry.clone()));for _ in 0..5{a.shell_after_draw();}
        assert_eq!(a.screen,ShellScreen::Playing,"{}",a.error_message);
    };
    let mut a=make();let ordinary_recipes=a.recipes.len();let paper_compass=[Some(ITEM_PAPER),Some(ITEM_PAPER),Some(ITEM_PAPER),Some(ITEM_PAPER),Some(ITEM_COMPASS),Some(ITEM_PAPER),Some(ITEM_PAPER),Some(ITEM_PAPER),Some(ITEM_PAPER)];
    assert!(crate::crafting::find_recipe(&a.recipes,&paper_compass,3,3).is_none());
    fs::write(&source_mark,b"misbound").unwrap();assert!(Session::authorize_persist(&root,&jar,&mut a).is_err());assert_eq!(a.recipes.len(),ordinary_recipes);
    fs::write(&source_mark,source_bytes.as_bytes()).unwrap();
    Session::authorize_persist(&root,&jar,&mut a).unwrap();let ids=a.cartography_test.as_ref().unwrap().ids;assert_eq!(a.recipes.len(),ordinary_recipes+1);
    assert_eq!(crate::crafting::find_recipe(&a.recipes,&paper_compass,3,3).unwrap().output,ids.empty);assert!(Session::authorize_persist(&root,&jar,&mut a).is_err());
    reopen(&mut a);
    // Real raycast and App use path, not direct grid opening.
    let p=APP_CRAFT_TABLE;let delta=Vec3::new(p.x as f32+0.5,p.y as f32+0.5,p.z as f32+0.5)-a.player.eye();
    a.player.yaw=(-delta.x).atan2(-delta.z);a.player.pitch=delta.y.atan2(delta.x.hypot(delta.z));a.grabbed=true;a.use_right(true);
    assert!(a.ui_open&&a.craft_grid.width==3&&a.craft_grid.height==3);
    let layout=a.personal_inventory_layout();let click=|a:&mut App,r:crate::hud::Rect,right|{a.mouse_ndc=((r.0+r.2)*0.5,(r.1+r.3)*0.5);a.ui_click(right);};
    click(&mut a,layout.inventory[0],false);
    for i in 0..9{if i!=4{click(&mut a,layout.craft[i],true);click(&mut a,layout.craft[i],true);}}
    assert!(a.cursor_stack.is_none());assert!(a.craft_grid.preview(&a.recipes,&a.items).is_none());
    click(&mut a,layout.inventory[1],false);click(&mut a,layout.craft[4],false);assert!(a.cursor_stack.is_none());
    let full=a.craft_grid.clone();let preview=a.craft_grid.preview(&a.recipes,&a.items).unwrap();assert_eq!(preview,ItemStack::new(&a.items,ids.empty,1));
    // No debit just for preview; occupied cursor and stale local marker
    // both refuse without changing the grid or producing a private stack.
    assert_eq!(a.craft_grid,full);assert!(a.cartography_test.as_ref().unwrap().maps.is_empty());
    click(&mut a,layout.inventory[2],false);click(&mut a,layout.output,false);assert_eq!(a.craft_grid,full);assert_eq!(a.cursor_stack.unwrap().item,ITEM_STONE);
    click(&mut a,layout.inventory[2],false);fs::write(&roommark,b"wrong room").unwrap();
    click(&mut a,layout.output,false);assert_eq!(a.craft_grid,full);assert!(a.cursor_stack.is_none());fs::write(&roommark,carrier::APP_WORLD_MARK).unwrap();
    click(&mut a,layout.output,false);assert_eq!(a.cursor_stack,Some(preview));assert!(a.craft_grid.cells.iter().flatten().all(|s|s.count==1));
    click(&mut a,layout.output,false);let two=ItemStack::new(&a.items,ids.empty,2);assert_eq!(a.cursor_stack,Some(two));assert!(a.craft_grid.cells.iter().all(Option::is_none));
    click(&mut a,layout.output,false);assert_eq!(a.cursor_stack,Some(two));click(&mut a,layout.inventory[3],false);assert!(a.cursor_stack.is_none());a.close_ui();
    assert_eq!(a.survival.inventory.slots[3],Some(two));assert_eq!(a.survival.inventory.count_item(ITEM_PAPER),0);assert_eq!(a.survival.inventory.count_item(ITEM_COMPASS),0);assert!(a.drops.is_empty());
    assert!(a.cartography_test.as_ref().unwrap().maps.is_empty());a.save_and_title();assert_eq!(a.screen,ShellScreen::Title,"{}",a.error_message);drop(a);
    let mut b=make();assert_eq!(b.recipes.len(),ordinary_recipes);Session::authorize_persist(&root,&jar,&mut b).unwrap();reopen(&mut b);
    assert_eq!(b.survival.inventory.slots[3],Some(two));b.survival.inventory.selected=3;b.player.pitch=1.5;b.grabbed=true;b.use_right(true);
    let one=ItemStack::new(&b.items,ids.empty,1);assert_eq!(b.survival.inventory.slots[3],Some(one));assert_eq!(b.cartography_test.as_ref().unwrap().maps.len(),1);
    let map=b.survival.inventory.slots.iter().flatten().find(|s|s.item==ids.filled).copied().unwrap();assert!(map.components.map_payload().is_some());b.save_and_title();assert_eq!(b.screen,ShellScreen::Title,"{}",b.error_message);drop(b);
    let mut c=make();Session::authorize_persist(&root,&jar,&mut c).unwrap();reopen(&mut c);
    assert_eq!(c.survival.inventory.slots[3],Some(one));assert!(c.survival.inventory.slots.contains(&Some(map)));assert_eq!(c.cartography_test.as_ref().unwrap().maps.len(),1);
    c.survival.inventory.selected=3;c.player.pitch=1.5;c.grabbed=true;c.use_right(true);
    assert_eq!(c.cartography_test.as_ref().unwrap().maps.len(),2);assert_eq!(c.survival.inventory.count_item(ids.empty),0);
    let claims:Vec<_>=c.survival.inventory.slots.iter().flatten().filter_map(|s|s.components.map_payload()).collect();
    assert_eq!(claims.len(),2);assert_ne!(claims[0],claims[1]);assert!(c.save_game());
    assert!(save::load_game(&path).is_err());assert_eq!(fs::read(&jar).unwrap(),source);
    println!("CARTOGRAPHY_APP_LOCAL_CRAFT_OK raycast_table=1 real_ui=1 paper_debit=16 compass_debit=2 preview_no_debit=1 cursor_refused=1 marker_refused=1 repeated_output_noop=1 source_refused=1 crafted_blank=2 native_reopens=2 maps_created=2 unique=2 ordinary_recipe_unchanged=1 production_registry=0");
}

#[test]
fn cartography_app_mcq1_table_cloning_zoom_lock_ui(){
    use crate::{cartography_core::{Operation,Error as MapError},item::{ITEM_PAPER,ITEM_STONE}};
    let root=std::env::temp_dir().join(format!("tc-map-table-ui-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    fs::create_dir(&root).unwrap();let root=root.canonicalize().unwrap();struct Clean(PathBuf);impl Drop for Clean{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}let _guard=Clean(root.clone());
    let entry=crate::shell::create_world_entry(&root.join("mundos"),carrier::APP_SLUG,carrier::APP_SEED,GameMode::Survival.name()).unwrap();
    let path=entry.save_path.clone();let mut world=World::new(carrier::APP_SEED);world.insert_chunk(crate::chunk::Chunk::new(ChunkPos::new(0,0)));
    for x in 0..16{for z in 0..16{world.set_block_quiet(IVec3::new(x,149,z),crate::block::STONE);}}
    for &(p,b)in &carrier::APP_MARK{world.set_block_quiet(p,b);}
    let normal=ItemRegistry::new();let position=Vec3::new(3.5,150.,3.5);
    let mut state=SurvivalState::new();state.inventory.slots[0]=Some(ItemStack::new(&normal,ITEM_PAPER,2));state.inventory.slots[1]=Some(ItemStack::new(&normal,ITEM_STONE,1));
    let plain=save::game_to_bytes(&world,Some(&save::PlayerSave::new(position,0.,0.,position,state)),&HashMap::new());
    fs::write(&path,&plain).unwrap();fs::write(root.join("qa-map-persist-root.txt"),carrier::APP_ROOT_MARK).unwrap();
    let roommark=entry.dir.join("qa-map-persist-world.txt");fs::write(&roommark,carrier::APP_WORLD_MARK).unwrap();
    let jar=root.join("synthetic-map-table.jar");let source=crate::cartography_local_catalog_qa::synthetic_archive();fs::write(&jar,&source).unwrap();
    fs::write(root.join("qa-map-persist-source.txt"),Session::source_marker(&sha256_hex(&source))).unwrap();
    let make=||Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("mcq1-table-audio.cfg"))));
    let reopen=|a:&mut App|{
        a.start_loading("Abrir MCQ1 table QA",super::shell_ui::PendingAction::Open(entry.clone()));for _ in 0..5{a.shell_after_draw();}
        assert_eq!(a.screen,ShellScreen::Playing,"{}",a.error_message);
    };
    let mut a=make();assert!(!a.cartography_test_open_table());
    Session::authorize_persist(&root,&jar,&mut a).unwrap();let ids=a.cartography_test.as_ref().unwrap().ids;reopen(&mut a);
    // Existing private fixture stock only. No pane physical block or new ID.
    a.survival.inventory.slots[2]=Some(ItemStack::new(&a.items,ids.empty,3));
    a.survival.inventory.slots[8]=Some(ItemStack::new(&a.items,ids.glass_pane,1));
    a.survival.inventory.selected=2;a.player.pitch=1.5;a.grabbed=true;a.use_right(true);
    assert_eq!(a.survival.inventory.slots[2].unwrap().count,2);
    let find_map=|a:&App,id:MapId|a.survival.inventory.slots.iter().position(|s|s.is_some_and(|s|s.components.map_payload()==Some([4,id.value()as u8,(id.value()>>8)as u8,(id.value()>>16)as u8]))).unwrap();
    let original_id=a.cartography_test.as_ref().unwrap().last.unwrap();assert!(a.cartography_test_sample_last(65,65).unwrap());
    let original_slot=find_map(&a,original_id);assert_eq!(original_slot,3);
    let original=a.survival.inventory.slots[original_slot].unwrap();
    assert!(a.cartography_test_open_table());let layout=a.personal_inventory_base_layout();
    let click=|a:&mut App,r:crate::hud::Rect,right:bool|{a.mouse_ndc=((r.0+r.2)*0.5,(r.1+r.3)*0.5);a.ui_click(right);};
    // Invalid input and material cursor rejected; blank cannot mint a map
    // from paper alone in the Java cartography handler.
    click(&mut a,layout.inventory[1],false);click(&mut a,layout.craft[0],false);assert!(a.craft_grid.cells[0].is_none());assert_eq!(a.cursor_stack.unwrap().item,ITEM_STONE);
    click(&mut a,layout.craft[1],false);assert!(a.craft_grid.cells[1].is_none());click(&mut a,layout.inventory[1],false);
    click(&mut a,layout.inventory[0],false);click(&mut a,layout.craft[1],false);assert!(a.cartography_test.as_ref().unwrap().table_preview.is_none());
    click(&mut a,layout.output,false);assert!(a.cursor_stack.is_none());assert_eq!(a.craft_grid.cells[1].unwrap().count,2);
    click(&mut a,layout.craft[1],false);click(&mut a,layout.inventory[0],false);
    // Clone #1: one source map + one blank yields two sharing original ID.
    click(&mut a,layout.inventory[original_slot],false);click(&mut a,layout.craft[0],false);
    click(&mut a,layout.inventory[2],false);click(&mut a,layout.craft[1],true);click(&mut a,layout.inventory[2],false);
    let expected=a.cartography_test.as_ref().unwrap().table_preview.unwrap();
    assert_eq!(expected.operation,Operation::Clone);assert_eq!(expected.result.id,original_id);assert_eq!(expected.result.count.get(),2);
    let before=a.craft_grid.clone();let before_map=a.cartography_test.as_ref().unwrap().maps.encode();
    click(&mut a,layout.inventory[1],false);click(&mut a,layout.output,false);assert_eq!(a.craft_grid,before);assert_eq!(a.cartography_test.as_ref().unwrap().maps.encode(),before_map);
    click(&mut a,layout.inventory[1],false);
    // Stale map revision: one click declines and recomputes preview; next
    // click uses the new revision, never debits twice.
    a.cartography_test.as_mut().unwrap().maps.update_color(original_id,Dimension::Overworld,10,11,47).unwrap();
    click(&mut a,layout.output,false);assert!(a.cursor_stack.is_none());assert_eq!(a.craft_grid,before);
    click(&mut a,layout.output,true);assert!(a.cursor_stack.is_none());a.keys.insert(KeyCode::ShiftLeft);click(&mut a,layout.output,false);a.keys.remove(&KeyCode::ShiftLeft);assert!(a.cursor_stack.is_none());
    click(&mut a,layout.output,false);assert_eq!(a.cursor_stack,Some(ItemStack{count:2,..original}));assert!(a.craft_grid.cells.iter().all(Option::is_none));assert_eq!(a.cartography_test.as_ref().unwrap().maps.len(),1);
    click(&mut a,layout.output,false);assert_eq!(a.cursor_stack,Some(ItemStack{count:2,..original}));click(&mut a,layout.inventory[original_slot],false);
    // Clone #2: take one copy into input, consume last blank; merge
    // result into original inventory stack -> exactly three shared copies.
    click(&mut a,layout.inventory[original_slot],true);click(&mut a,layout.craft[0],false);
    click(&mut a,layout.inventory[2],false);click(&mut a,layout.craft[1],false);
    click(&mut a,layout.output,false);assert_eq!(a.cursor_stack,Some(ItemStack{count:2,..original}));click(&mut a,layout.inventory[original_slot],false);
    assert_eq!(a.survival.inventory.slots[original_slot],Some(ItemStack{count:3,..original}));assert_eq!(a.survival.inventory.count_item(ids.empty),0);
    // Prepare zoom then close before take; real close cleanup returns
    // one map and paper, no allocations or debit. Open fresh for actual take.
    let one_map=|a:&mut App|{
        click(a,layout.inventory[original_slot],true);click(a,layout.craft[0],true);if a.cursor_stack.is_some(){click(a,layout.inventory[original_slot],false);}
    };
    one_map(&mut a);click(&mut a,layout.inventory[0],false);click(&mut a,layout.craft[1],true);click(&mut a,layout.inventory[0],false);
    assert_eq!(a.cartography_test.as_ref().unwrap().table_preview.unwrap().operation,Operation::Zoom);let maps_before=a.cartography_test.as_ref().unwrap().maps.encode();
    assert!(!a.save_game());assert_eq!(fs::read(&path).unwrap(),plain);a.screen=ShellScreen::Playing;
    a.close_ui();assert!(!a.cartography_test.as_ref().unwrap().table_open());assert_eq!(a.survival.inventory.slots[original_slot],Some(ItemStack{count:3,..original}));assert_eq!(a.survival.inventory.count_item(ITEM_PAPER),2);assert_eq!(a.cartography_test.as_ref().unwrap().maps.encode(),maps_before);
    assert!(a.cartography_test_open_table());one_map(&mut a);
    click(&mut a,layout.inventory[0],false);click(&mut a,layout.craft[1],true);click(&mut a,layout.inventory[0],false);
    let zoom=a.cartography_test.as_ref().unwrap().table_preview.unwrap();assert_eq!(zoom.operation,Operation::Zoom);assert_eq!(a.cartography_test.as_ref().unwrap().maps.len(),1);
    click(&mut a,layout.output,false);let zoomed=a.cursor_stack.unwrap();assert_ne!(zoomed.components,original.components);click(&mut a,layout.inventory[4],false);
    {let s=a.cartography_test.as_ref().unwrap();let z=s.maps.get(zoom.result.id).unwrap();assert_eq!(z.spec().scale,1);assert!(z.colors().iter().all(|&v|v==0));assert_eq!(s.maps.get(original_id).unwrap().color(10,11),Some(47));}
    // Lock one remaining original copy, consuming the exact pane fixture.
    one_map(&mut a);click(&mut a,layout.inventory[8],false);click(&mut a,layout.craft[1],false);
    let lock=a.cartography_test.as_ref().unwrap().table_preview.unwrap();assert_eq!(lock.operation,Operation::Lock);
    click(&mut a,layout.output,false);let locked=a.cursor_stack.unwrap();assert_ne!(locked.components,original.components);assert_ne!(locked.components,zoomed.components);click(&mut a,layout.inventory[5],false);
    assert!(a.craft_grid.cells.iter().all(Option::is_none));assert_eq!(a.survival.inventory.count_item(ids.glass_pane),0);assert_eq!(a.survival.inventory.count_item(ITEM_PAPER),1);
    let s=a.cartography_test.as_mut().unwrap();assert_eq!(s.maps.len(),3);assert!(s.maps.get(lock.result.id).unwrap().locked());assert!(!s.maps.get(original_id).unwrap().locked());
    assert_eq!(s.maps.get(lock.result.id).unwrap().color(10,11),Some(47));s.maps.update_color(original_id,Dimension::Overworld,10,11,46).unwrap();
    assert_eq!(s.maps.update_color(lock.result.id,Dimension::Overworld,10,11,46),Err(MapError::Locked));assert_eq!(s.maps.get(lock.result.id).unwrap().color(10,11),Some(47));
    // Locked-map zoom invalid; no output, input/paper returns on close.
    click(&mut a,layout.inventory[5],false);click(&mut a,layout.craft[0],false);
    click(&mut a,layout.inventory[0],false);click(&mut a,layout.craft[1],false);
    assert!(a.cartography_test.as_ref().unwrap().table_preview.is_none());click(&mut a,layout.output,false);assert!(a.cursor_stack.is_none());a.close_ui();
    assert_eq!(a.survival.inventory.count_item(ITEM_PAPER),1);assert_eq!(a.survival.inventory.count_item(ids.filled),3);
    let maps=a.cartography_test.as_ref().unwrap().maps.encode();let inv=a.survival.inventory.clone();
    a.save_and_title();assert_eq!(a.screen,ShellScreen::Title,"{}",a.error_message);drop(a);
    let mut b=make();Session::authorize_persist(&root,&jar,&mut b).unwrap();reopen(&mut b);
    assert_eq!(b.survival.inventory.slots,inv.slots);assert_eq!(b.cartography_test.as_ref().unwrap().maps.encode(),maps);
    assert!(!b.cartography_test.as_ref().unwrap().table_open());assert!(b.survival.inventory.slots.contains(&Some(original)));assert!(b.survival.inventory.slots.contains(&Some(zoomed)));assert!(b.survival.inventory.slots.contains(&Some(locked)));
    b.save_and_title();assert_eq!(b.screen,ShellScreen::Title,"{}",b.error_message);drop(b);
    let mut c=make();Session::authorize_persist(&root,&jar,&mut c).unwrap();reopen(&mut c);
    assert_eq!(c.survival.inventory.slots,inv.slots);assert_eq!(c.cartography_test.as_ref().unwrap().maps.encode(),maps);assert!(save::load_game(&path).is_err());assert_eq!(fs::read(&jar).unwrap(),source);
    println!("CARTOGRAPHY_APP_TABLE_UI_OK diagnostic_open=1 three_slots=1 clone_transactions=2 shared_copies=3 zoom=1 locked=1 map_ids=3 paper_debit=1 blank_debit=2 pane_debit=1 stale_refused=1 cursor_refused=1 invalid_slot_refused=2 locked_zoom_refused=1 no_paper_only_map=1 close_returns=2 open_save_refused=1 native_reopens=2 original_preserved=1 locked_pixels_exact=1 zoom_blank=1 new_block=0 renderer=0 production_registry=0");
}
