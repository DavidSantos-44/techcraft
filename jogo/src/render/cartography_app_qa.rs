//! Test-owned map-only QA room. Recipe metadata is the previously
//! verified G43 contract, not a newly checked Java asset/catalog.
use super::*;
use crate::{cartography_core::{MapId,MapStore},cartography_item_carrier::{self as native,MapItemIds,MapHand,MapDelivery,EmptyMapUse},
    updater::sha256_hex,save::cartography_native_qa as carrier};
use std::{fs,path::{Path,PathBuf}};
const TABLE:IVec3=IVec3::new(6,150,6);
const RECIPE_FACTS:&[u8]=b"G43 Java1.21.1 map recipe metadata only: PPP/PCP/PPP -> 1 blank map; synthetic catalog verified, real local JAR unverified\n";
fn real(p:&Path,dir:bool)->bool{
    let Ok(m)=p.symlink_metadata()else{return false;};
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return false;}}
    !m.file_type().is_symlink()&&if dir{m.is_dir()}else{m.is_file()}
}
fn marked(p:&Path,bytes:&[u8])->bool{real(p,false)&&p.metadata().is_ok_and(|m|m.len()==bytes.len()as u64)&&fs::read(p).ok().as_deref()==Some(bytes)}
fn profile_ok()->bool{
    !cfg!(feature="main-consolidada")&&!cfg!(feature="qa-camaras")&&!cfg!(feature="qa-cidade-ancestral")
    &&!cfg!(feature="qa-stonecutter-runtime")&&!cfg!(feature="qa-recovery-compass-runtime")
    &&!cfg!(feature="qa-chiseled-bookshelf-runtime")&&!cfg!(feature="qa-composter-runtime")
    &&!cfg!(feature="qa-spawn-egg-app")&&!cfg!(feature="qa-spawn-egg-profile")
    &&!cfg!(feature="qa-skeleton-egg-app")&&!cfg!(feature="qa-skeleton-trap-items")
    &&!cfg!(feature="qa-armadillo-scute-app")&&!cfg!(feature="qa-goat-native-ram-app")
    &&!cfg!(feature="qa-omen-app")&&!cfg!(feature="qa-player-snowball-runtime")
    &&!cfg!(feature="qa-feather-runtime-room")&&!cfg!(feature="qa-rod-runtime-room")
}
fn hash_file(p:&Path)->Option<String>{if !real(p,false)||p.metadata().ok()?.len()>64*1024*1024{return None;}fs::read(p).ok().map(|b|sha256_hex(&b))}
fn recipe(ids:MapItemIds)->crate::crafting::Recipe{
    use crate::item::{ITEM_PAPER,ITEM_COMPASS};
    crate::crafting::Recipe{name:"TEST mapa vazio",pattern:(0..9).map(|i|Some(if i==4{ITEM_COMPASS}else{ITEM_PAPER})).collect(),width:3,height:3,ingredients:vec![],output:ids.empty,output_count:1,initial_planks:None}
}
pub(super) struct Session{root:PathBuf,path:PathBuf,old_sha:String,ids:MapItemIds,maps:MapStore,last:Option<MapId>,uses:u32}
impl Session{
    fn source_valid(&self)->bool{marked(&self.root.join("qa-map2-recipe-facts.txt"),RECIPE_FACTS)}
    fn path_valid(&self)->bool{carrier::app_room_path(&self.root).as_ref()==Some(&self.path)&&hash_file(&self.path).as_deref()==Some(self.old_sha.as_str())&&self.source_valid()}
    pub(super) fn worlds_path(&self)->PathBuf{self.root.join("mundos")}
    pub(super) fn matches(&self,a:&App)->bool{
        profile_ok()&&a.gfx.is_none()&&a.base_seed==carrier::APP_SEED&&carrier::app_world_scope(&a.world)
        &&a.current_world.as_ref().is_some_and(|e|e.save_path==self.path)&&self.path_valid()
        &&a.world.get_block(TABLE)==crate::block::CRAFTING_TABLE
    }
    pub(super) fn allows_open(&self,a:&App,path:&Path)->bool{profile_ok()&&a.gfx.is_none()&&path==self.path&&self.path_valid()}
    pub(super) fn load_app(&self,a:&App,path:&Path)->Result<carrier::AppLoaded,String>{
        if !self.allows_open(a,path){return Err("Unbound Map2 room".into());}
        carrier::app_open(&self.root,path,&self.old_sha,&a.items,self.ids).map_err(|e|format!("{e:?}"))
    }
    pub(super) fn restore_map_state(&mut self,maps:MapStore){self.maps=maps;self.last=None;self.uses=0;}
    pub(super) fn save_preflight(&self,a:&App)->bool{
        self.matches(a)&&!a.ui_open&&a.cursor_stack.is_none()&&a.craft_grid.cells.iter().all(Option::is_none)&&a.cpu_grid.iter().all(Option::is_none)
        &&a.eco.is_none()&&a.eco_texto.is_none()&&a.shulker_session.is_none()&&a.city_profile.is_none()&&a.phantom_timing.is_none()&&a.advancement_session.is_none()
    }
    pub(super) fn projection(&self,a:&App)->Result<carrier::AppProjection,String>{
        let player=save::PlayerSave::new(a.player.pos,a.player.yaw,a.player.pitch,a.spawn,a.survival.clone());
        carrier::project_app(&a.world,&player,&a.chests,&a.drops,&self.maps,&a.items,self.ids).map_err(|e|format!("{e:?}"))
    }
    pub(super) fn persist_native(&self,path:&Path,native:&[u8],projection:&carrier::AppProjection,items:&ItemRegistry)->Result<String,String>{
        if self.path!=path||!self.path_valid(){return Err("Map2 scope stale".into());}
        let bytes=projection.encode_app(native,&self.maps,items,self.ids).map_err(|e|format!("{e:?}"))?;
        carrier::app_persist(&self.root,path,&self.old_sha,&bytes,items,self.ids).map_err(|e|format!("{e:?}"))
    }
    pub(super) fn committed(&mut self,sha:String){self.old_sha=sha;}
    fn authorize(root:&Path,a:&mut App)->Result<(),String>{
        if !profile_ok()||a.gfx.is_some()||a.map2_session.is_some()||a.current_world.is_some(){return Err("Not detached initial map2 App".into());}
        let path=carrier::app_room_path(root).ok_or("Invalid detached map2 root")?;
        if !marked(&root.join("qa-map2-recipe-facts.txt"),RECIPE_FACTS){return Err("Map2 source metadata mismatch".into());}
        let old_sha=hash_file(&path).ok_or("Map2 file hash unavailable")?;
        let(reg,ids)=ItemRegistry::cartography_test_registry();
        if a.items.get(ids.empty).is_some()||a.items.get(ids.filled).is_some(){return Err("Map2 ID collision".into());}
        let recipe=recipe(ids);
        if a.recipes.iter().any(|r|r.output==ids.empty||r.output==ids.filled)||crate::crafting::find_recipe(&a.recipes,&recipe.pattern,3,3).is_some(){return Err("Map2 recipe collision".into());}
        let loaded=carrier::app_open(root,&path,&old_sha,&reg,ids).map_err(|e|format!("{e:?}"))?;
        if loaded.game.world.get_block(TABLE)!=crate::block::CRAFTING_TABLE{return Err("Wrong map2 workbench".into());}
        a.items=reg;a.recipes.push(recipe);
        a.map2_session=Some(Self{root:root.to_path_buf(),path,old_sha,ids,maps:MapStore::default(),last:None,uses:0});
        a.refresh_worlds();
        Ok(())
    }
}
impl App{
    pub(super) fn map2_use(&mut self,initial_click:bool){
        if !initial_click||self.ui_open||self.screen!=ShellScreen::Playing{return;}
        if !self.map2_session.as_ref().is_some_and(|s|s.matches(self)){return;}
        if let Some(h)=raycast(&self.world,self.player.eye(),self.player.look_dir(),6.){
            if h.block==TABLE&&h.id==crate::block::CRAFTING_TABLE{self.open_ui(3,3);}
            return;
        }
        let mut off=self.survival.offhand();let mut inv=self.survival.inventory.clone();
        let Some(s)=self.map2_session.as_mut()else{return;};
        let hand=match inv.held(){Some(st)if st.item==s.ids.empty=>MapHand::Main,None if off.is_some_and(|st|st.item==s.ids.empty)=>MapHand::Off,_=>return};
        let p=self.player.pos.block_pos();let mut maps=s.maps.clone();
        let result=native::use_empty_map(&mut maps,&self.items,s.ids,&mut inv,&mut off,hand,false,self.survival.mode.is_creative(),p.x,p.z,self.world.dimension);
        if let Ok(EmptyMapUse::ServerConsume{map_id,delivery})=result{
            // Preflight the actual App::drop_stack physical state and cap
            // before publishing any map or inventory debit.
            if matches!(delivery,MapDelivery::Drop(_)){
                let dir=self.player.look_dir();let pos=self.player.eye()+dir*0.5;let vel=Vec3::new(0.,1.5,0.);
                if self.drops.len()>=crate::drops::DROP_ARCHIVE_LIMIT||!crate::drops::ground_state_valid(pos,vel,0.,1.){return;}
            }
            let Some(uses)=s.uses.checked_add(1)else{return};
            s.maps=maps;s.last=Some(map_id);s.uses=uses;self.survival.inventory=inv;*self.survival.offhand_slot_mut()=off;
            if let MapDelivery::Drop(stack)=delivery{self.drop_stack(stack,0.);}
        }
    }
}
#[test]
fn cartography_map2_app_menu_craft_use_and_cold_projection(){
    use crate::item::{ITEM_PAPER,ITEM_COMPASS,ITEM_STONE};
    use winit::keyboard::KeyCode;
    let root=std::env::temp_dir().join(format!("tc-map2-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    fs::create_dir(&root).unwrap();let root=root.canonicalize().unwrap();
    struct Clean(PathBuf);impl Drop for Clean{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}let _guard=Clean(root.clone());
    let entry=crate::shell::create_world_entry(&root.join("mundos"),carrier::APP_SLUG,carrier::APP_SEED,GameMode::Survival.name()).unwrap();
    let path=entry.save_path.clone();let mut world=World::new(carrier::APP_SEED);world.insert_chunk(crate::chunk::Chunk::new(ChunkPos::new(0,0)));
    for x in 0..16{for z in 0..16{world.set_block_quiet(IVec3::new(x,149,z),crate::block::STONE);}}
    for &(p,b)in &carrier::APP_MARK{world.set_block_quiet(p,b);}
    world.set_block_quiet(TABLE,crate::block::CRAFTING_TABLE);
    let normal=ItemRegistry::new();let position=Vec3::new(3.5,150.,3.5);
    let mut state=SurvivalState::new();state.inventory.slots[0]=Some(ItemStack::new(&normal,ITEM_PAPER,16));state.inventory.slots[1]=Some(ItemStack::new(&normal,ITEM_COMPASS,2));state.inventory.slots[2]=Some(ItemStack::new(&normal,ITEM_STONE,1));
    let plain=save::game_to_bytes(&world,Some(&save::PlayerSave::new(position,0.,0.,position,state)),&HashMap::new());
    assert!(save::game_from_bytes(&plain).is_ok());fs::write(&path,&plain).unwrap();
    fs::write(root.join("qa-map2-persist-root.txt"),carrier::APP_ROOT_MARK).unwrap();let roommark=entry.dir.join("qa-map2-persist-world.txt");fs::write(&roommark,carrier::APP_WORLD_MARK).unwrap();
    let source_mark=root.join("qa-map2-recipe-facts.txt");fs::write(&source_mark,RECIPE_FACTS).unwrap();
    let make=||Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("map2-audio.cfg"))));
    let reopen=|a:&mut App|{a.goto(ShellScreen::Title);a.menu_nav.selected=0;a.shell_key(KeyCode::Enter);
        assert_eq!(a.screen,ShellScreen::Worlds);assert_eq!(a.worlds.len(),1);assert_eq!(a.worlds[0].save_path,path);
        a.world_selected=0;a.shell_key(KeyCode::Enter);assert_eq!(a.screen,ShellScreen::Loading);
        for _ in 0..5{a.shell_after_draw();}assert_eq!(a.screen,ShellScreen::Playing,"{}",a.error_message);
        assert_eq!(a.current_world.as_ref().unwrap().save_path,path);
    };
    let mut a=make();let ordinary_recipes=a.recipes.len();
    let paper_compass=[Some(ITEM_PAPER),Some(ITEM_PAPER),Some(ITEM_PAPER),Some(ITEM_PAPER),Some(ITEM_COMPASS),Some(ITEM_PAPER),Some(ITEM_PAPER),Some(ITEM_PAPER),Some(ITEM_PAPER)];
    assert!(crate::crafting::find_recipe(&a.recipes,&paper_compass,3,3).is_none());
    assert!(a.load_save_from(&path).is_err());assert!(a.map2_session.is_none());assert_eq!(fs::read(&path).unwrap(),plain);
    fs::write(&source_mark,b"misbound").unwrap();assert!(Session::authorize(&root,&mut a).is_err());assert_eq!(a.recipes.len(),ordinary_recipes);
    fs::write(&source_mark,RECIPE_FACTS).unwrap();Session::authorize(&root,&mut a).unwrap();let ids=a.map2_session.as_ref().unwrap().ids;
    assert_eq!(a.recipes.len(),ordinary_recipes+1);assert_eq!(crate::crafting::find_recipe(&a.recipes,&paper_compass,3,3).unwrap().output,ids.empty);
    assert!(Session::authorize(&root,&mut a).is_err());reopen(&mut a);
    let p=TABLE;let delta=Vec3::new(p.x as f32+0.5,p.y as f32+0.5,p.z as f32+0.5)-a.player.eye();
    a.player.yaw=(-delta.x).atan2(-delta.z);a.player.pitch=delta.y.atan2(delta.x.hypot(delta.z));a.grabbed=true;a.use_right(true);
    assert!(a.ui_open&&a.craft_grid.width==3&&a.craft_grid.height==3);
    let layout=a.personal_inventory_layout();let click=|a:&mut App,r:crate::hud::Rect,right|{a.mouse_ndc=((r.0+r.2)*0.5,(r.1+r.3)*0.5);a.ui_click(right);};
    click(&mut a,layout.inventory[0],false);for i in 0..9{if i!=4{click(&mut a,layout.craft[i],true);click(&mut a,layout.craft[i],true);}}
    assert!(a.cursor_stack.is_none());assert!(a.craft_grid.preview(&a.recipes,&a.items).is_none());
    click(&mut a,layout.inventory[1],false);click(&mut a,layout.craft[4],false);assert!(a.cursor_stack.is_none());
    let full=a.craft_grid.clone();let preview=a.craft_grid.preview(&a.recipes,&a.items).unwrap();assert_eq!(preview,ItemStack::new(&a.items,ids.empty,1));assert_eq!(a.craft_grid,full);
    click(&mut a,layout.inventory[2],false);click(&mut a,layout.output,false);assert_eq!(a.craft_grid,full);assert_eq!(a.cursor_stack.unwrap().item,ITEM_STONE);
    click(&mut a,layout.inventory[2],false);fs::write(&roommark,b"wrong").unwrap();click(&mut a,layout.output,false);assert_eq!(a.craft_grid,full);assert!(a.cursor_stack.is_none());fs::write(&roommark,carrier::APP_WORLD_MARK).unwrap();
    click(&mut a,layout.output,false);assert_eq!(a.cursor_stack,Some(preview));assert!(a.craft_grid.cells.iter().flatten().all(|s|s.count==1));
    click(&mut a,layout.output,false);let two=ItemStack::new(&a.items,ids.empty,2);assert_eq!(a.cursor_stack,Some(two));assert!(a.craft_grid.cells.iter().all(Option::is_none));
    click(&mut a,layout.output,false);assert_eq!(a.cursor_stack,Some(two));click(&mut a,layout.inventory[3],false);a.close_ui();
    assert_eq!(a.survival.inventory.slots[3],Some(two));assert_eq!(a.survival.inventory.count_item(ITEM_PAPER),0);assert_eq!(a.survival.inventory.count_item(ITEM_COMPASS),0);assert!(a.drops.is_empty());assert!(a.map2_session.as_ref().unwrap().maps.is_empty());
    a.save_and_title();assert_eq!(a.screen,ShellScreen::Title,"{}",a.error_message);let sealed1=fs::read(&path).unwrap();drop(a);
    assert!(sealed1.starts_with(b"MCQ2"));let stripped=carrier::stripped_projection(&sealed1).unwrap();assert_eq!(save::save_version_of(&stripped),Some(carrier::ORIGIN_VERSION));assert!(save::game_from_bytes(&sealed1).is_err()&&save::game_from_bytes(&stripped).is_err());
    let mut b=make();assert_eq!(b.recipes.len(),ordinary_recipes);Session::authorize(&root,&mut b).unwrap();reopen(&mut b);
    assert_eq!(b.survival.inventory.slots[3],Some(two));b.survival.inventory.selected=3;b.player.pitch=1.5;b.grabbed=true;b.use_right(true);
    let one=ItemStack::new(&b.items,ids.empty,1);assert_eq!(b.survival.inventory.slots[3],Some(one));assert_eq!(b.map2_session.as_ref().unwrap().maps.len(),1);
    let map=b.survival.inventory.slots.iter().flatten().find(|s|s.item==ids.filled).copied().unwrap();let payload=map.components.map_payload().unwrap();assert_eq!(payload[0],6);
    b.use_right(false);assert_eq!(b.map2_session.as_ref().unwrap().maps.len(),1);b.save_and_title();assert_eq!(b.screen,ShellScreen::Title,"{}",b.error_message);drop(b);
    let mut c=make();Session::authorize(&root,&mut c).unwrap();reopen(&mut c);
    assert_eq!(c.survival.inventory.slots[3],Some(one));assert!(c.survival.inventory.slots.contains(&Some(map)));assert_eq!(c.map2_session.as_ref().unwrap().maps.len(),1);
    c.survival.inventory.selected=3;c.player.pitch=1.5;c.grabbed=true;c.use_right(true);
    assert_eq!(c.map2_session.as_ref().unwrap().maps.len(),2);assert_eq!(c.survival.inventory.count_item(ids.empty),0);
    let second=c.survival.inventory.slots[3].unwrap();assert_ne!(second.components.map_payload(),Some(payload));
    // Actual full inventory route, with no capacity for a new drop first.
    // Fixture creates a further blank stack to exercise the same admitted
    // use rule; the initial two crafted maps above came only from output clicks.
    for slot in &mut c.survival.inventory.slots{if slot.is_none(){*slot=Some(ItemStack::new(&c.items,ITEM_STONE,64));}}
    c.survival.inventory.slots[4]=Some(two);c.survival.inventory.selected=4;
    let normal_drop=DroppedItem::new(ItemStack::new(&c.items,ITEM_STONE,1),c.player.pos,Vec3::ZERO);
    c.drops=vec![normal_drop;crate::drops::DROP_ARCHIVE_LIMIT];
    let inv=c.survival.inventory.clone();let maps=c.map2_session.as_ref().unwrap().maps.encode();c.use_right(true);
    assert_eq!(c.survival.inventory,inv);assert_eq!(c.map2_session.as_ref().unwrap().maps.encode(),maps);assert_eq!(c.drops.len(),crate::drops::DROP_ARCHIVE_LIMIT);
    c.drops=vec![normal_drop];c.use_right(true);assert_eq!(c.survival.inventory.slots[4],Some(one));assert_eq!(c.map2_session.as_ref().unwrap().maps.len(),3);assert_eq!(c.drops.len(),2);
    let dropped=c.drops[1];assert_eq!(dropped.stack.item,ids.filled);assert_ne!(dropped.stack.components.map_payload(),map.components.map_payload());assert_ne!(dropped.stack.components.map_payload(),second.components.map_payload());
    // Native rejected raw unregistered item outside supported map claims.
    let old=fs::read(&path).unwrap();let slot=c.survival.inventory.slots[6];
    let raw_filled=ItemStack::new(&c.items,ids.filled,1);
    assert!(crate::item::ItemComponents::restore_map(raw_filled,[4,0,0,0],ids.filled,&c.items,&c.map2_session.as_ref().unwrap().maps).is_none());
    c.survival.inventory.slots[6]=Some(raw_filled);assert!(!c.save_game());assert_eq!(fs::read(&path).unwrap(),old);c.goto(ShellScreen::Playing);
    c.survival.inventory.slots[6]=Some(ItemStack::new(&c.items,crate::item::ItemId(65010),1));
    assert!(!c.save_game());assert_eq!(fs::read(&path).unwrap(),old);c.survival.inventory.slots[6]=slot;c.goto(ShellScreen::Playing);
    let inventory=c.survival.inventory.clone();let maps=c.map2_session.as_ref().unwrap().maps.encode();let drops=c.drops.clone();
    let temp=path.with_extension("mcq2-tmp");fs::write(&temp,b"occupied").unwrap();assert!(!c.save_game());assert_eq!(fs::read(&path).unwrap(),old);assert_eq!(fs::read(&temp).unwrap(),b"occupied");fs::remove_file(&temp).unwrap();c.goto(ShellScreen::Playing);
    let mut stale=old.clone();stale.push(0);fs::write(&path,&stale).unwrap();assert!(!c.save_game());assert_eq!(fs::read(&path).unwrap(),stale);assert_eq!(c.survival.inventory,inventory);assert_eq!(c.map2_session.as_ref().unwrap().maps.encode(),maps);fs::write(&path,&old).unwrap();c.goto(ShellScreen::Playing);
    assert!(c.save_game(),"{}",c.error_message);let final_bytes=fs::read(&path).unwrap();let stripped=carrier::stripped_projection(&final_bytes).unwrap();assert!(save::game_from_bytes(&final_bytes).is_err()&&save::game_from_bytes(&stripped).is_err());drop(c);
    let mut bad=final_bytes.clone();bad[24]^=1;fs::write(&path,&bad).unwrap();let mut reject=make();assert!(Session::authorize(&root,&mut reject).is_err());assert!(reject.items.get(ids.filled).is_none());fs::write(&path,&final_bytes).unwrap();drop(reject);
    let mut d=make();Session::authorize(&root,&mut d).unwrap();reopen(&mut d);
    assert_eq!(d.survival.inventory,inventory);assert_eq!(d.map2_session.as_ref().unwrap().maps.encode(),maps);assert_eq!(d.drops,drops);assert!(d.drops.iter().zip(&drops).all(|(a,b)|carrier::drop_bits_equal(a,b)));
    assert_eq!(fs::read(&source_mark).unwrap(),RECIPE_FACTS);assert_eq!(fs::read(&path).unwrap(),final_bytes);
    if let Some(out)=std::env::var_os("TECHCRAFT_QA_MAP2_WITNESSES"){let out=PathBuf::from(out);assert!(out.is_absolute()&&out.is_dir());for(name,bytes)in [("positive-native.dvxl",&plain),("outer.mcq2",&final_bytes),("stripped.dvxl",&stripped)]{use std::io::Write;let mut f=fs::OpenOptions::new().create_new(true).write(true).open(out.join(name)).unwrap();f.write_all(bytes).unwrap();}}
    println!("CARTOGRAPHY_MAP2_APP_OK title_menu=4 raycast_workbench=1 crafted_blank=2 exact_paper_debit=16 exact_compass_debit=2 cursor_refused=1 marker_refused=1 stale_source_refused=1 native_unique_maps=3 full_drop_cap_atomic=1 full_drop_live=1 raw_unknown_refused=1 raw_filled_refused=1 old_tag4_refused=1 stale_save_refused=1 occupied_temp_refused=1 corruption_refused=1 cold_reopens=3 mixed_ordinary_drop=1 exact_physical_bits=1 current_outer_refused=1 current_stripped_refused=1 production_registry=0 renderer=0");
}
