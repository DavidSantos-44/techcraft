//! Signed first five actual native spawn eggs; user can use the normal
//! creative tab and survival hotbar. No positive room state leaks elsewhere.
use super::*;
use crate::{spawn_egg,spawn_egg_farm::{self,Site},save::PlayerSave,shell::create_world_entry};
use std::io::Write;
const ROOT:&str="spawn-egg-bancada.cfg";const SCENE:&str="spawn-egg-cena.cfg";
const ROOT_SIGN:&[u8]=b"TECHCRAFT SPAWN EGG DISPOSABLE ROOT 1\n";const SCENE_SIGN:&[u8]=b"TECHCRAFT SPAWN EGG ROOM 1\n";
const NAME:&str="Ovos de geração - animais";
const SEED:u64=crate::save::spawn_egg_profile::SEED;
fn plain(p:&Path,dir:bool)->bool{
    let Ok(m)=p.symlink_metadata()else{return false};
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return false}}
    if dir{m.file_type().is_dir()}else{m.file_type().is_file()}
}
fn marker(p:&Path,b:&[u8])->bool{plain(p,false)&&p.metadata().is_ok_and(|m|m.len()==b.len()as u64)&&std::fs::read(p).ok().as_deref()==Some(b)}
fn put(p:&Path,b:&[u8])->Result<(),String>{
    if b.is_empty(){return Err("arquivo vazio".into())}let mut f=std::fs::OpenOptions::new().create_new(true).write(true).open(p).map_err(|e|e.to_string())?;
    f.write_all(b).and_then(|_|f.sync_all()).map_err(|e|e.to_string())
}
pub(super) fn claims(path:&Path)->bool{path.parent().is_some_and(|p|p.join(SCENE).symlink_metadata().is_ok())||save::spawn_egg_header(path)}
pub(super) fn signed(path:&Path)->bool{
    let Some(parent)=path.parent()else{return false};let Some(root)=crate::launch_root::ordinary_end_root()else{return false};let slug=crate::shell::sanitize_world_name(NAME);
    marker(&root.join(ROOT),ROOT_SIGN)&&marker(&parent.join(SCENE),SCENE_SIGN)&&plain(&root.join("mundos"),true)&&plain(parent,true)&&plain(path,false)
        &&java_end_runtime::ordinary_path(path)&&parent.file_name().and_then(|n|n.to_str())==Some(slug.as_str())
        &&path.file_name().and_then(|n|n.to_str())==Some(crate::shell::WORLD_SAVE_FILE)
        &&parent.canonicalize().ok()==root.join("mundos").join(slug).canonicalize().ok()
        &&!["skeleton-trap-cena.cfg","equine-cargo-cena.cfg","equine-breed-cena.cfg","donkey-natural-cena.cfg","equine-ride-cena.cfg","ocelot-cena.cfg","ocelot-breed-cena.cfg","ocelot-natural-cena.cfg","parrot-cena.cfg","parrot-natural-cena.cfg","parrot-wander-cena.cfg","goat-ram-cena.cfg","goat-repeat-cena.cfg","goat-horn-cena.cfg","geral58-cena.cfg","geral59-cena.cfg","geral60-cena.cfg","geral61-cena.cfg","geral62-cena.cfg","armadillo-scute-cena.cfg","armadillo-growth-cena.cfg"].into_iter().any(|n|parent.join(n).symlink_metadata().is_ok())
}
pub(super) fn visual_root_authenticated()->bool{crate::launch_root::ordinary_end_root().is_some_and(|r|marker(&r.join(ROOT),ROOT_SIGN))}
pub(super) fn prepare_open(path:&Path)->Result<bool,String>{
    if !claims(path){return Ok(false)}
    if !signed(path){return Err("SEG1 fora da bancada descartável assinada".into())}
    let g=save::game_from_bytes(&std::fs::read(path).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
    if g.base_seed!=SEED||g.world.seed!=SEED||g.dimension!=Dimension::Overworld||g.player.is_none(){
        return Err("Estado incompatível com a bancada dos ovos".into());
    }
    Ok(true)
}
fn room_origin()->(i32,i32){
    for n in 0..64{let x=n*64;let z=0;if crate::biome::biome_at(SEED,x+20,z+8)!=crate::biome::Biome::Mountains{return(x,z)}}
    (0,0)
}
fn p(x:f32,y:f32,z:f32)->Vec3{let(a,b)=room_origin();Vec3::new(x+a as f32,y,z+b as f32)}
fn cell(x:i32,y:i32,z:i32)->IVec3{let(a,b)=room_origin();IVec3::new(x+a,y,z+b)}
fn aim(a:&mut App,feet:Vec3,target:Vec3){
    a.player.pos=feet;let d=target-a.player.eye();a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));a.player.vel=Vec3::ZERO;a.player.on_ground=true;
}
impl App{
    pub(super) fn spawn_egg_active(&self)->bool{
        self.base_seed==SEED&&self.world.dimension==Dimension::Overworld&&self.spawn_egg_room.as_ref().is_some_and(|r|self.current_world.as_ref().is_some_and(|e|&e.save_path==r))
    }
    pub(super) fn bind_spawn_egg_room(&mut self,path:&Path,active:bool)->Result<(),String>{
        self.spawn_egg_room=None;self.creative_results=None;
        if self.creative_tab==crate::hud::CreativeTab::SpawnEggs{self.switch_creative_tab(crate::hud::CreativeTab::Building,false);}
        if !active{return Ok(())}
        if self.base_seed!=SEED||self.world.dimension!=Dimension::Overworld||!signed(path)
            ||self.gfx.as_ref().is_some_and(|g|g.rabbit_egg_atlas_start.is_none()){return Err("Bancada dos ovos inválida ou seis folhas não cabem no atlas".into())}
        self.spawn_egg_room=Some(path.to_path_buf());self.eco=None;self.eco_texto=None;
        #[cfg(feature="qa-slime-scheduler-native")] {self.slime_scheduler=None;}
        Ok(())
    }
    pub(super) fn spawn_egg_save_scope(&self)->bool{
        let owned=self.spawn_egg_room.as_ref().is_some_and(|path|self.current_world.as_ref().is_some_and(|e|&e.save_path==path));
        if owned{return self.spawn_egg_active()&&self.current_world.as_ref().is_some_and(|e|signed(&e.save_path))}
        !self.mobs.iter().chain(self.inactive.iter().flat_map(|d|&d.mobs)).any(Mob::egg_spawned)
            &&!self.survival.inventory.slots.iter().flatten().any(|s|spawn_egg::by_item(s.item).is_some())
            &&!self.survival.offhand().is_some_and(|s|spawn_egg::by_item(s.item).is_some())
    }
    pub(super) fn use_spawn_egg_crosshair(&mut self){
        if !self.spawn_egg_active(){return}
        let Ok(site)=spawn_egg_farm::ray_site(&self.world,&self.mobs,self.survival.mode,self.player.eye(),self.player.look_dir())else{return};
        let Some(counter)=self.survival.use_counter.checked_add(1).filter(|&v|v<(1u64<<45))else{return};
        let id=0x0000_6800_0000_0001u64+(counter<<1);
        let at=match site{Site::Block{clicked,..}=>clicked,Site::LiquidSource(at)=>at,Site::Offspring{parent}=>match self.mobs.iter().find(|m|m.id==parent){Some(m)=>m.pos.block_pos(),None=>return}};
        let mut draw=crate::slime_spawn::SchedulerRandom::for_chunk(self.base_seed^id,self.farm_clock,ChunkPos::from_world(at.x,at.z));
        if let Ok(receipt)=spawn_egg_farm::use_egg(&self.world,&mut self.mobs,&mut self.survival.inventory,self.survival.mode,site,id,self.farm_clock,256,&mut draw){
            self.survival.use_counter=counter;if receipt.baby{self.farm_active=true;}
        }
    }
}
pub fn prepare_spawn_egg_stage(root:&Path)->Result<(),String>{
    if !root.is_absolute(){return Err("raiz absoluta nova".into())}
    std::fs::create_dir(root).map_err(|e|e.to_string())?;put(&root.join(ROOT),ROOT_SIGN)?;
    let(a,b)=room_origin();let mut w=World::new(SEED);w.generate_area(ChunkPos::from_world(a+16,b+16),3);
    for x in 0..40{for z in 0..40{for y in 217..227{w.set_block_quiet(cell(x,y,z),if y==219{crate::block::GRASS}else{crate::block::AIR});}}}
    w.set_block_quiet(cell(12,219,8),crate::block::STONE_SLAB_BOTTOM);
    for x in 15..18{for z in 5..10{for y in 218..222{w.set_block_quiet(cell(x,y,z),if y==218{crate::block::STONE}else{crate::block::WATER});}}}
    for z in 4..11{for y in 218..222{w.set_block_quiet(cell(14,y,z),crate::block::STONE);w.set_block_quiet(cell(18,y,z),crate::block::STONE);}}
    for x in 15..18{for y in 218..222{w.set_block_quiet(cell(x,y,4),crate::block::STONE);w.set_block_quiet(cell(x,y,10),if y<=220{crate::block::STONE}else{crate::block::AIR});}}
    w.relight_area(ChunkPos::from_world(a+16,b+16));
    let reg=crate::item::ItemRegistry::new();let mut st=SurvivalState::new();st.mode=GameMode::Survival;
    for(i,id)in [spawn_egg::COW,spawn_egg::SHEEP,spawn_egg::CHICKEN,spawn_egg::RABBIT,spawn_egg::PIG].into_iter().enumerate(){st.inventory.slots[i]=Some(ItemStack::new(&reg,id,5));}
    let feet=p(8.5,220.,10.5);let d=p(8.5,219.99,8.5)-(feet+Vec3::new(0.,1.62,0.));
    let player=PlayerSave::new(feet,(-d.x).atan2(-d.z),d.y.atan2(d.x.hypot(d.z)),feet,st);
    let e=create_world_entry(&root.join("mundos"),NAME,SEED,GameMode::Survival.name()).map_err(|e|e.to_string())?;
    let bytes=save::game_to_bytes(&w,Some(&player),&HashMap::new());save::game_from_bytes(&bytes).map_err(|e|e.to_string())?;
    put(&e.save_path,&bytes)?;put(&e.dir.join(SCENE),SCENE_SIGN)?;
    println!("SPAWN_EGG_STAGE_OK actual_world=1 actual_held5=1 pool_and_slab=1");Ok(())
}
fn mid(r:(f32,f32,f32,f32))->(f32,f32){((r.0+r.2)*0.5,(r.1+r.3)*0.5)}
pub fn spawn_egg_open_proof()->Result<(),String>{
    let root=crate::launch_root::ordinary_end_root().ok_or("ordinary root")?;
    if !marker(&root.join("qa-spawn-egg-proof.txt"),b"TECHCRAFT SPAWN EGG DISPOSABLE PROCESS 1\n"){return Err("disposable marker required".into())}
    let e=crate::shell::list_worlds(&root.join("mundos")).into_iter().find(|e|e.name==NAME).ok_or("room missing")?;
    let open=||->Result<Box<App>,String>{let mut a=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("spawn-egg-audio.cfg"))));
        assert!(!a.spawn_egg_active());a.current_world=Some(e.clone());a.load_save_from(&e.save_path)?;a.screen=ShellScreen::Playing;a.grabbed=true;a.loading=None;a.ui_open=false;a.player.on_ground=true;a.reset_streaming_around_player();Ok(a)};
    let mut a=open()?;assert!(a.spawn_egg_active());assert!(a.mobs.is_empty());
    let counter=a.survival.use_counter;let initial=a.survival.inventory.held().unwrap().count;
    aim(&mut a,p(8.5,220.,10.5),p(8.5,219.99,8.5));a.use_right(true);
    assert_eq!(a.mobs.len(),1);assert_eq!(a.mobs[0].kind,MobKind::Cow);assert_eq!(a.mobs[0].pos,p(8.5,220.,8.5));assert_eq!(a.survival.inventory.held().unwrap().count,initial-1);
    let parent=a.mobs[0].pos;aim(&mut a,p(8.5,220.,10.5),parent+Vec3::new(0.,0.7,0.));a.use_right(true);
    assert_eq!(a.mobs.len(),2);assert!(a.mobs[1].is_juvenile());assert_eq!(a.mobs[1].pos,parent);assert_eq!(a.survival.use_counter,counter+2);
    a.use_right(false);assert_eq!(a.mobs.len(),2);
    a.toggle_mode();assert!(a.survival.mode.is_creative());a.open_ui(2,2);
    let layout=creative_layout(a.aspect());a.mouse_ndc=mid(crate::hud::CreativeTab::SpawnEggs.rect(layout.panel));a.creative_click(false);
    assert_eq!(a.creative_tab,crate::hud::CreativeTab::SpawnEggs);let offers=a.creative_filtered();assert_eq!(offers.len(),5);
    assert_eq!(offers[2],CreativeOffer::Item(spawn_egg::PIG));a.mouse_ndc=mid(layout.catalog[2]);a.creative_click(false);assert_eq!(a.cursor_stack.unwrap().item,spawn_egg::PIG);assert_eq!(a.cursor_stack.unwrap().count,64);
    a.mouse_ndc=mid(layout.inventory[5]);a.creative_click(false);assert_eq!(a.survival.inventory.slots[5].unwrap().count,64);a.close_ui();a.survival.inventory.set_selected(5);
    aim(&mut a,p(12.5,220.,10.5),p(12.5,219.49,8.5));a.use_right(true);
    assert_eq!(a.mobs.len(),3);assert_eq!(a.mobs[2].kind,MobKind::Pig);assert_eq!(a.mobs[2].pos,p(12.5,219.5,8.5));assert_eq!(a.survival.inventory.held().unwrap().count,64);
    aim(&mut a,p(16.5,220.,11.5),p(16.5,221.5,8.5));let site=spawn_egg_farm::ray_site(&a.world,&a.mobs,a.survival.mode,a.player.eye(),a.player.look_dir()).map_err(|e|format!("pool ray {e:?}"))?;
    assert!(matches!(site,Site::LiquidSource(_)),"actual pool source {site:?}");a.use_right(true);assert_eq!(a.mobs.len(),4);assert_eq!(a.survival.inventory.held().unwrap().count,64);
    a.toggle_mode();a.survival.inventory.set_selected(3);aim(&mut a,p(20.5,220.,10.5),p(20.5,219.99,8.5));a.use_right(true);
    assert_eq!(a.mobs.len(),5);let rabbit=a.mobs[4].egg_rabbit_variant().ok_or("native rabbit variant missing")?;
    let before=crate::farm_save::snapshot(&a.mobs,a.farm_clock);let inv=a.survival.inventory.slots;let count=a.survival.use_counter;
    assert!(a.save_game(),"{}",a.error_message);drop(a);let mut a=open()?;
    assert_eq!(crate::farm_save::snapshot(&a.mobs,a.farm_clock),before);assert_eq!(a.survival.inventory.slots,inv);assert_eq!(a.survival.use_counter,count);assert_eq!(a.mobs.iter().find(|m|m.kind==MobKind::Rabbit).unwrap().egg_rabbit_variant(),Some(rabbit));
    let raw=std::fs::read(&e.save_path).map_err(|e|e.to_string())?;assert_eq!(save::save_version_of(&raw),Some(crate::save::spawn_egg_profile::VERSION));
    let foreign=root.join("foreign-egg-proof.dvxl");put(&foreign,&raw)?;assert!(a.load_save_from(&foreign).is_err());assert_eq!(std::fs::read(&foreign).map_err(|e|e.to_string())?,raw);std::fs::remove_file(foreign).map_err(|e|e.to_string())?;
    // Native blank world is valid and cannot see or pick any egg in creative.
    let control=create_world_entry(&root.join("mundos"),"Egg scope control",SEED+1,GameMode::Creative.name()).map_err(|e|e.to_string())?;
    let mut st=SurvivalState::new();st.mode=GameMode::Creative;let player=PlayerSave::new(p(8.5,220.,10.5),0.,0.,p(8.5,220.,10.5),st);
    let raw=save::game_to_bytes(&World::new(SEED+1),Some(&player),&HashMap::new());put(&control.save_path,&raw)?;
    a.current_world=Some(control.clone());a.load_save_from(&control.save_path)?;assert!(!a.spawn_egg_active());a.screen=ShellScreen::Playing;a.open_ui(2,2);a.switch_creative_tab(crate::hud::CreativeTab::Search,true);
    assert!(!a.creative_filtered().iter().any(|o|matches!(o,CreativeOffer::Item(id) if spawn_egg::by_item(*id).is_some())));
    let index=crate::hud::CREATIVE_TABS.iter().position(|t|*t==crate::hud::CreativeTab::SpawnEggs).unwrap();assert!(a.creative_tab_icons()[index].color.is_none());
    println!("SPAWN_EGG_APP_OK actual_creative_tab_and_hotbar=1 survival_debit=3 creative_no_debit=2 same_parent_baby=1 real_block_slab_pool=1 rabbit_variant=1 cold_SEG1=1 foreign_refused=1 ordinary_hidden=1");Ok(())
}
