//! B3: private test-only acquisition ticket, never available in a game binary.
//! The actual ordinary Create/menu and NWC1 producer remain unchanged.
//! No persistent egg stock, no authority token issuance, no RNG or body insert.
use super::*;
use std::{cell::RefCell,path::{Path,PathBuf}};
use crate::{spawn_egg_farm::{self,Site},shell::{self,ButtonId},hud::CreativeTab};

#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
struct RayLog{valid:u32,refused:u32,last:Option<IVec3>}
struct Ticket{app:usize,root:PathBuf,path:PathBuf,seed:u64,initial:Vec<u8>,ray:RayLog}
thread_local!{static AUTH:RefCell<Option<Ticket>>=const{RefCell::new(None)};}
struct Guard;
impl Drop for Guard{fn drop(&mut self){AUTH.with(|v|*v.borrow_mut()=None);}}
fn identity(a:&App)->usize{a as *const App as usize}
fn owned(a:&App)->bool{AUTH.with(|v|v.borrow().as_ref().is_some_and(|t|t.app==identity(a)))}
fn real(p:&Path,dir:bool)->bool{
    let Ok(m)=p.symlink_metadata()else{return false};
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return false}}
    if dir{m.file_type().is_dir()}else{m.file_type().is_file()}
}
fn regular_world(root:&Path,path:&Path)->Option<PathBuf>{
    if !real(root,true)||!real(&root.join("mundos"),true)||!real(path,false){return None}
    let parent=path.parent()?;if !real(parent,true)||!real(&parent.join(shell::WORLD_META_FILE),false){return None}
    if path.file_name().and_then(|n|n.to_str())!=Some(shell::WORLD_SAVE_FILE){return None}
    let parent=parent.canonicalize().ok()?;let worlds=root.join("mundos").canonicalize().ok()?;
    if parent.parent()!=Some(worlds.as_path())||super::super::claims(path){return None}
    path.canonicalize().ok()
}
fn has_stock(a:&App)->bool{
    let r=inspect_app(a);
    if !r.rows.is_empty()||!r.aggregate.is_empty()||!r.references.is_empty(){return true}
    // B1 legacy hopper projection omitted actual HPC tails. Do not permit
    // a temporary acquisition ticket to save any egg in any native slot.
    std::iter::once(&a.tech).chain(a.inactive.iter().map(|d|&d.tech))
        .any(|t|t.kinetic.nodes.values().any(|n|n.common_hopper_slots().is_some_and(|s|s.into_iter().flatten().any(egg))))
}
fn scope_matches(a:&App)->bool{
    AUTH.with(|v|v.borrow().as_ref().is_some_and(|t|{
        if t.app!=identity(a)||a.base_seed!=t.seed||a.world.dimension!=Dimension::Overworld
            ||a.spawn_egg_room.is_some()||a.city_profile.is_some()||a.native_clock.is_none()
            ||a.java_end_runtime.is_some()||a.eco.is_some()||a.eco_texto.is_some(){return false}
        let Some(path)=a.current_world.as_ref().map(|w|w.save_path.as_path())else{return false};
        regular_world(&t.root,path).as_ref()==Some(&t.path)&&std::fs::read(&t.path).is_ok_and(|b|b==t.initial)
    }))
}
pub(in crate::render::spawn_egg_app) fn active(a:&App)->bool{
    a.screen==ShellScreen::Playing&&a.survival.mode.is_creative()&&scope_matches(a)
}
pub(in crate::render::spawn_egg_app) fn can_save(a:&App)->bool{
    // A stale ticket must not turn into permission to save temporary egg
    // stock. All unowned/default/other App saves keep the old policy.
    !owned(a)||!has_stock(a)
}
fn exact_ordinary_checkpoint(raw:&[u8],a:&App,g:&SaveGame)->bool{
    // Ordinary G81 create initializes the existing known occupation
    // even with zero rows. OCC1 requires NWC1 as its immediate inner;
    // native game_from_bytes has already verified full CRC/semantics.
    let header=save::save_version_of(raw);
    let clock=g.world.native_clock==a.native_clock&&a.native_clock.is_some();
    let occupation=g.world.engine_occupation==a.world.engine_occupation&&a.world.engine_occupation.is_some();
    let actual=(||{
        let f=raw.len().checked_sub(16)?;
        let n=u32::from_le_bytes(raw.get(f..f+4)?.try_into().ok()?)as usize;
        let start=f.checked_sub(n)?;
        let inner=raw.get(f+4..f+8)?;
        let footer=raw.get(f+8..f+12)?;
        let clock_footer=raw.get(start.checked_sub(4)?..start)?;
        let clock_len=u32::from_le_bytes(raw.get(start.checked_sub(12)?..start.checked_sub(8)?)?.try_into().ok()?);
        let occ=a.world.engine_occupation.as_ref()?;
        let expected=13usize.checked_add(occ.records().len().checked_mul(16)?)?;
        Some(header==Some(u32::from_le_bytes(*b"OCC1"))&&inner==b"NWC1"&&footer==b"OCCF"&&clock_footer==b"NWCF"
            &&clock_len==21&&n==expected)
    })().unwrap_or(false);
    eprintln!("NORMAL_EGG_B3_CHECKPOINT header={header:?} ascii={:?} chain={actual} seed={} dims={:?} clock_equal={clock} occupation_equal={occupation}",raw.get(4..8),g.base_seed,g.dimension);
    actual&&clock&&occupation
}
fn begin(a:&mut App,root:&Path)->Result<Guard,String>{
    if AUTH.with(|v|v.borrow().is_some())||a.screen!=ShellScreen::Playing||a.base_seed!=197
        ||!a.survival.mode.is_creative()||a.spawn_egg_room.is_some()||a.city_profile.is_some()||a.native_clock.is_none()
        ||a.java_end_runtime.is_some()||!inspect_app(a).blockers.is_empty()||has_stock(a){
        return Err("fresh ordinary capability unavailable".into())
    }
    let root=root.canonicalize().map_err(|e|e.to_string())?;
    if crate::launch_root::ordinary_end_root().and_then(|p|p.canonicalize().ok()).as_ref()!=Some(&root){
        return Err("actual ordinary process root required".into())
    }
    let path=regular_world(&root,&a.current_world.as_ref().ok_or("no real current world")?.save_path).ok_or("not a regular ordinary world")?;
    let initial=std::fs::read(&path).map_err(|e|e.to_string())?;
    let g=save::game_from_bytes(&initial).map_err(|e|format!("{e:?}"))?;
    if g.base_seed!=a.base_seed||g.dimension!=Dimension::Overworld||!exact_ordinary_checkpoint(&initial,a,&g)
        ||!inspect_cold(&g,&a.items).rows.is_empty(){
        return Err("actual first ordinary clock checkpoint unavailable".into())
    }
    let t=Ticket{app:identity(a),root,path,seed:a.base_seed,initial,ray:RayLog::default()};
    AUTH.with(|v|*v.borrow_mut()=Some(t));a.creative_results=None;Ok(Guard)
}
fn ray_geometry(a:&App)->Option<IVec3>{
    if !scope_matches(a)||a.screen!=ShellScreen::Playing||a.survival.is_dead()||a.player.seated
        ||!a.survival.inventory.held().is_some_and(|s|plain_cow(s,&a.items)){return None}
    let Site::Block{clicked,face}=spawn_egg_farm::ray_site(&a.world,&a.mobs,a.survival.mode,a.player.eye(),a.player.look_dir()).ok()? else{return None};
    if face!=IVec3::new(0,1,0)||!a.world.is_resident(clicked)||spawn_egg_farm::station(&a.world,a.world.get_block(clicked)){return None}
    let base=Vec3::new(clicked.x as f32,clicked.y as f32,clicked.z as f32);
    let boxes=a.world.collision_boxes(clicked);
    if boxes.len()!=1||boxes[0].min!=base||boxes[0].max!=base+Vec3::new(1.,1.,1.){return None}
    // Same already-verified source dimensions as detached Phase A. The
    // temporary local geometry is not an admitted body or RNG source.
    let pos=base+Vec3::new(0.5,1.,0.5);
    let mut geom=Mob::new(MobKind::Cow,pos,1);
    if !geom.select_source_farm_dimensions(){return None}
    let bb=geom.aabb();let swept=Aabb{min:bb.min,max:bb.max+Vec3::new(0.,1.,0.)};
    if crate::vehicle::blocked(&a.world,swept,true)||a.player.aabb().intersects(bb)
        ||a.mobs.iter().filter(|m|m.health>0.).any(|m|m.aabb().intersects(bb))
        ||a.horses.records().iter().filter(|h|h.health>0.).any(|h|a.horses.body_for(h).intersects(bb)){return None}
    // This is only the actual ray/full-top geometry receipt, not a proof
    // of all native owner admission or species finalization.
    Some(clicked)
}
pub(in crate::render::spawn_egg_app) fn observe_click(a:&App)->bool{
    if !owned(a){return false}
    let site=ray_geometry(a);
    AUTH.with(|v|if let Some(t)=v.borrow_mut().as_mut(){
        t.ray.last=site;if site.is_some(){t.ray.valid+=1}else{t.ray.refused+=1}
    });true
}
fn log()->RayLog{AUTH.with(|v|v.borrow().as_ref().unwrap().ray)}
fn ui(a:&mut App,r:crate::hud::Rect,right:bool){a.mouse_ndc=mid(r);a.ui_click(right);}
fn menu(a:&mut App,buttons:Vec<shell::MenuButton>,id:ButtonId){
    let b=buttons.iter().find(|b|b.id==id&&b.enabled).unwrap_or_else(||panic!("missing enabled {id:?} on {:?}: {:?}",a.screen,buttons.iter().map(|b|(b.id,b.enabled)).collect::<Vec<_>>()));a.mouse_ndc=b.rect.center();assert!(!a.shell_click());
}
fn frames(a:&mut App){
    for _ in 0..200{if a.screen!=ShellScreen::Loading{break}a.shell_after_draw();std::thread::yield_now();}
    assert_eq!(a.screen,ShellScreen::Playing,"{}",a.error_message);
}
fn create()->Box<App>{
    let mut a=Box::new(App::build(AudioEngine::silent_for_test));
    a.init_shell();assert_eq!(a.screen,ShellScreen::Title);
    assert!(a.worlds.is_empty());
    // Pristine title intentionally disables Play: the actual first-world
    // entry is its enabled New World button, not the old world picker.
    menu(&mut a,shell::title_buttons(16./9.,false),ButtonId::NewWorld);
    assert_eq!(a.screen,ShellScreen::Create);
    for key in [KeyCode::KeyB,KeyCode::Digit3,KeyCode::Space,KeyCode::KeyC,KeyCode::KeyO,KeyCode::KeyW,KeyCode::Enter,
        KeyCode::Digit1,KeyCode::Digit9,KeyCode::Digit7,KeyCode::Enter,KeyCode::Enter,KeyCode::ArrowDown,KeyCode::Enter]{assert!(!a.shell_key(key));}
    assert_eq!(a.screen,ShellScreen::Loading);assert!(a.current_world.is_none());frames(&mut a);
    assert_eq!(a.base_seed,197);assert!(a.survival.mode.is_creative());assert!(a.native_clock.is_some());a
}
fn open()->Box<App>{
    let mut a=Box::new(App::build(AudioEngine::silent_for_test));a.init_shell();assert_eq!(a.screen,ShellScreen::Title);
    menu(&mut a,shell::title_buttons(16./9.,true),ButtonId::Play);assert_eq!(a.screen,ShellScreen::Worlds);
    assert_eq!(a.worlds.len(),1);assert!(!a.shell_key(KeyCode::Enter));frames(&mut a);a
}
fn catalog_tab(a:&mut App,tab:CreativeTab){
    let panel=if a.creative_personal{a.creative_personal_layout().items.panel}else{crate::hud::creative_layout(a.aspect()).panel};ui(a,tab.rect(panel),false);
}
fn normal_hidden(a:&mut App){
    a.open_ui(2,2);catalog_tab(a,CreativeTab::SpawnEggs);assert_ne!(a.creative_tab,CreativeTab::SpawnEggs);
    catalog_tab(a,CreativeTab::Search);assert!(!a.creative_filtered().iter().any(|o|matches!(o,CreativeOffer::Item(id) if *id==spawn_egg::COW)));
    a.close_ui();no_stock(a);
}
fn recover_pause(a:&mut App){
    assert_eq!(a.screen,ShellScreen::Error);assert!(!a.shell_key(KeyCode::Enter));assert_eq!(a.screen,ShellScreen::Paused);
    assert!(!a.shell_key(KeyCode::Escape));assert_eq!(a.screen,ShellScreen::Playing);
}
fn refuse_save(a:&mut App,path:&Path,initial:&[u8],meta:&[u8],title:bool){
    let before=inspect_app(a);
    if title{
        a.goto(ShellScreen::Paused);menu(a,shell::pause_buttons(16./9.),ButtonId::SaveAndTitle);
    }else{assert!(!a.save_game());}
    assert_eq!(inspect_app(a),before);assert_eq!(std::fs::read(path).unwrap(),initial);
    assert_eq!(std::fs::read(path.parent().unwrap().join(shell::WORLD_META_FILE)).unwrap(),meta);recover_pause(a);
}
fn select_slot(a:&App,n:u8)->usize{a.survival.inventory.slots.iter().position(|s|s.is_some_and(|s|s.item==spawn_egg::COW&&s.count==n)).unwrap()}
fn aim_site(a:&mut App,at:IVec3,block:crate::block::BlockId){
    for x in at.x-1..=at.x+1{for z in at.z-1..=at.z+3{for y in 220..=224{a.world.set_block_quiet(IVec3::new(x,y,z),crate::block::AIR);}}}
    assert!(a.world.is_resident(at));a.world.set_block_quiet(at,block);
    let feet=Vec3::new(at.x as f32+0.5,220.,at.z as f32+2.5);
    super::super::aim(a,feet,Vec3::new(at.x as f32+0.5,if block==crate::block::STONE_SLAB_BOTTOM{219.49}else{219.99},at.z as f32+0.5));
}
fn export_b3(name:&str,raw:&[u8]){
    let root=PathBuf::from(std::env::var_os("TC_NORMAL_EGG_B3_EXPORT").expect("isolated export"));std::fs::create_dir_all(&root).unwrap();std::fs::write(root.join(name),raw).unwrap();
}

#[test]
fn normal_egg_acquisition_b3_actual_ui_process(){
    let Some(root)=std::env::var_os("TC_NORMAL_EGG_B3_ROOT")else{return};
    let root=PathBuf::from(root).canonicalize().unwrap();
    assert!(real(&root,true)&&root==std::env::current_dir().unwrap().canonicalize().unwrap());
    let exe=std::env::current_exe().unwrap();assert!(real(&exe,false)&&exe.parent().unwrap().canonicalize().unwrap()==root);
    assert!(!root.join("mundos").exists());
    // The actual ordinary process root validator, not a fake Binding or
    // disabled normal world generation/clock. This test runs alone.
    let binding=crate::launch_root::select_process().unwrap();assert!(!binding.is_general()&&binding.mode()=="normal");
    assert_eq!(binding.root().canonicalize().unwrap(),root);crate::launch_root::install_process_binding(&binding).unwrap();
    let mut a=create();let path=a.current_world.as_ref().unwrap().save_path.clone();
    let initial=std::fs::read(&path).unwrap();let meta=std::fs::read(path.parent().unwrap().join(shell::WORLD_META_FILE)).unwrap();
    export_b3("ordinary-create.dvxl",&initial);normal_hidden(&mut a);
    let _ticket=begin(&mut a,&root).unwrap();assert!(active(&a));assert!(!a.spawn_egg_active()&&a.spawn_egg_room.is_none());
    // Actual normal open of the identical ordinary path in another App
    // cannot borrow the process-local ticket by name/seed/path alone.
    let mut foreign=open();assert!(!active(&foreign));normal_hidden(&mut foreign);drop(foreign);
    assert_eq!(std::fs::read(&path).unwrap(),initial);
    a.open_ui(2,2);catalog_tab(&mut a,CreativeTab::SpawnEggs);assert_eq!(a.creative_tab,CreativeTab::SpawnEggs);
    let offers=a.creative_filtered();assert_eq!(offers.as_ref(),&[CreativeOffer::Item(spawn_egg::COW)]);
    let layout=crate::hud::creative_layout(a.aspect());ui(&mut a,layout.catalog[0],true);at(&a,Place::Cursor,1);total(&a,1);
    refuse_save(&mut a,&path,&initial,&meta,false);
    if !a.ui_open{a.open_ui(2,2);catalog_tab(&mut a,CreativeTab::SpawnEggs);}
    let slot=a.survival.inventory.slots[..9].iter().position(Option::is_none).unwrap();
    ui(&mut a,layout.inventory[slot],false);at(&a,Place::Main(slot as u16),1);assert!(a.cursor_stack.is_none());
    a.keys.insert(KeyCode::ShiftLeft);ui(&mut a,layout.catalog[0],false);a.keys.remove(&KeyCode::ShiftLeft);
    total(&a,65);assert!(a.cursor_stack.is_none());assert!(a.survival.inventory.slots.iter().flatten().any(|s|s.item==spawn_egg::COW&&s.count==64));
    a.close_ui();a.toggle_mode();assert_eq!(a.survival.mode,GameMode::Survival);
    let slot=select_slot(&a,64);assert!(slot<9);a.select_hotbar(slot);
    a.swap_secondary();at(&a,Place::Offhand,64);a.swap_secondary();at(&a,Place::Main(slot as u16),64);
    let(left,right,barrel)=physical_fixture(&mut a);let d=a.world.dimension.id();
    a.open_chest(left);let(layout,_)=a.chest_layout_for(true);
    ui(&mut a,layout.inventory[slot],false);at(&a,Place::Cursor,64);
    ui(&mut a,layout.chest[27],false);at(&a,Place::Chest(d,xyz(right),0),64);a.close_ui();total(&a,65);
    refuse_save(&mut a,&path,&initial,&meta,true);
    a.open_chest(right);let(layout,_)=a.chest_layout_for(true);
    ui(&mut a,layout.chest[27],false);ui(&mut a,layout.chest[0],false);at(&a,Place::Chest(d,xyz(left),0),64);
    ui(&mut a,layout.chest[0],false);ui(&mut a,layout.inventory[slot],false);a.close_ui();at(&a,Place::Main(slot as u16),64);
    let one=select_slot(&a,1);a.open_chest(barrel);let(layout,_)=a.chest_layout_for(false);
    ui(&mut a,layout.inventory[one],false);ui(&mut a,layout.chest[0],false);a.close_ui();at(&a,Place::Chest(d,xyz(barrel),0),1);
    a.select_hotbar(slot);a.drop_key();assert_eq!(a.held_stack().unwrap().count,63);total(&a,65);
    let drop=a.drops.iter().position(|v|v.stack.item==spawn_egg::COW).unwrap();
    assert_eq!(inspect_app(&a).frozen().unwrap().1[&Place::Drop(d,drop as u16)],drop_bits(&a.drops[drop]));
    refuse_save(&mut a,&path,&initial,&meta,false);
    for _ in 0..100{
        if let Some(drop)=a.drops.iter().find(|v|v.stack.item==spawn_egg::COW){a.player.pos=drop.pos;}
        update_drops(&mut a.drops,&a.world,a.player.pos,&mut a.survival.inventory,&a.items,0.05);
        if a.drops.iter().all(|v|v.stack.item!=spawn_egg::COW){break}
    }
    assert!(a.drops.iter().all(|v|v.stack.item!=spawn_egg::COW));total(&a,65);
    let at=IVec3::new(a.player.pos.block_pos().x,219,a.player.pos.block_pos().z+2);
    aim_site(&mut a,at,crate::block::STONE);let before=inspect_app(&a);let counter=a.survival.use_counter;let bodies:Vec<_>=a.mobs.iter().map(|m|(m.id,m.kind,m.pos,m.health)).collect();
    a.use_right(true);assert_eq!(log(),RayLog{valid:1,refused:0,last:Some(at)});
    a.use_right(false);assert_eq!(log().valid,1);aim_site(&mut a,at,crate::block::STONE_SLAB_BOTTOM);a.use_right(true);
    assert_eq!(log(),RayLog{valid:1,refused:1,last:None});
    // Stale on-disk authority must refuse actual ray even when geometry
    // is otherwise valid. Rename only our disposable file, restore exact.
    aim_site(&mut a,at,crate::block::STONE);let moved=path.with_extension("b3-temporary");
    assert!(!moved.exists());std::fs::rename(&path,&moved).unwrap();a.use_right(true);std::fs::rename(&moved,&path).unwrap();
    assert_eq!(log(),RayLog{valid:1,refused:2,last:None});assert_eq!(std::fs::read(&path).unwrap(),initial);
    assert_eq!(inspect_app(&a),before);assert_eq!(a.survival.use_counter,counter);assert_eq!(a.mobs.iter().map(|m|(m.id,m.kind,m.pos,m.health)).collect::<Vec<_>>(),bodies);
    // Return physical barrel stock via the ordinary UI, then explicitly
    // discard all acquired stock in Creative Personal. No slot resets.
    a.open_chest(barrel);let(layout,_)=a.chest_layout_for(false);ui(&mut a,layout.chest[0],false);assert!(a.cursor_stack.is_some());
    a.close_ui();total(&a,65);a.toggle_mode();assert!(a.survival.mode.is_creative());
    a.open_ui(2,2);catalog_tab(&mut a,CreativeTab::Personal);assert!(a.creative_personal);
    for i in 0..36{
        if a.survival.inventory.slots[i].is_some_and(egg){
            let layout=a.creative_personal_layout();ui(&mut a,layout.items.inventory[i],false);assert!(a.cursor_stack.is_some_and(egg));
            ui(&mut a,layout.discard,false);assert!(a.cursor_stack.is_none());
        }
    }
    a.close_ui();assert!(!has_stock(&a));no_stock(&a);
    assert_eq!(std::fs::read(&path).unwrap(),initial);
    std::mem::drop(_ticket);a.creative_results=None;
    a.goto(ShellScreen::Paused);menu(&mut a,shell::pause_buttons(16./9.),ButtonId::SaveAndTitle);assert_eq!(a.screen,ShellScreen::Title,"{}",a.error_message);
    let final_raw=std::fs::read(&path).unwrap();export_b3("ordinary-clean.dvxl",&final_raw);
    assert_ne!(save::save_version_of(&final_raw),Some(save::spawn_egg_profile::VERSION));
    assert!(!save::normal_egg_profile::header(&path));let loaded=save::game_from_bytes(&final_raw).unwrap();
    assert!(exact_ordinary_checkpoint(&final_raw,&a,&loaded));assert!(inspect_cold(&loaded,&a.items).rows.is_empty());
    let mut cold=open();assert_eq!(cold.base_seed,197);assert!(cold.native_clock.is_some());normal_hidden(&mut cold);assert!(!active(&cold));
    assert_eq!(std::fs::read(&path).unwrap(),final_raw);
    println!("NORMAL_EGG_B3_UI_OK actual_title_create_playing=1 normal_process_clock_occupation=1 default_hidden_before_after=2 foreign_same_path_hidden=1 creative_right1_shift64=1 physical_offhand_doublechest_barrel=1 actual_drop_pickup=1 save_cursor_chest_drop_refused_unchanged=3 actual_ray_full_top=1 slab_refused=1 stale_file_refused=1 held_repeat=1 no_body_debit_rng=1 actual_discard=65 clean_save_title_cold=1");
}

#[cfg(feature="qa-normal-egg-digital-ingress")]
#[path="normal_egg_digital_ingress.rs"] mod digital_ingress;

#[cfg(feature="qa-normal-egg-stock-checkpoint")]
#[path="normal_egg_stock_checkpoint.rs"] mod stock_checkpoint;

#[cfg(feature="qa-normal-egg-finalized-app")]
#[path="normal_egg_finalized_app.rs"] mod finalized_app;
