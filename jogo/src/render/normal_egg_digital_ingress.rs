//! B3A: actual ordinary ticketed App and powered technology; test-only.
//! No global storage ban, no new recipe, no normal egg spawn or save.
use super::*;
use crate::{digital::{self,B3aGuard,B3aRoute,InterfaceMode,Pattern,CraftRequestError},
    tech::{MachineKind,VoltageTier,TECH_TICK_SECS},block::*,item::{ITEM_STONE,ITEM_LOG,ITEM_STICK,ITEM_TORCH,ITEM_COAL,ITEM_STORAGE_CELL_1K}};

struct Net{drive:IVec3,terminal:IVec3,interface:IVec3,cpu:IVec3,cow_chest:IVec3,stone_chest:IVec3}
fn setup(a:&mut App)->Net{
    let at=a.player.pos.block_pos()+IVec3::new(0,2,0);
    let gen=at;let controller=at+IVec3::new(2,0,0);let drive=at+IVec3::new(4,0,0);let terminal=at+IVec3::new(5,0,0);
    let interface=drive+IVec3::new(0,0,1);let cpu=terminal+IVec3::new(1,0,0);
    let cow_chest=interface+IVec3::new(1,0,0);let stone_chest=interface+IVec3::new(0,0,1); // no adjacency to the independent physical conduit
    for p in [gen,controller,drive,terminal,interface,cpu,cow_chest,stone_chest,at+IVec3::new(1,0,0),at+IVec3::new(3,0,0)]{
        assert!(a.world.is_resident(p));
    }
    a.world.set_block_quiet(gen,MachineKind::Generator.block());a.tech.ensure_machine(gen,MachineKind::Generator,VoltageTier::Low);
    // Fixture fuel only; actual tech ticks generate and transport power.
    a.tech.machines.get_mut(&gen).unwrap().fuel=Some(ItemStack::new(&a.items,ITEM_COAL,16));
    for x in [1,3]{let p=at+IVec3::new(x,0,0);a.world.set_block_quiet(p,conduit_block(0));a.tech.ensure_conduit(p);}
    a.world.set_block_quiet(controller,STORAGE_CONTROLLER);a.tech.ensure_machine(controller,MachineKind::StorageController,VoltageTier::Low);
    for(p,b)in [(drive,STORAGE_DRIVE),(terminal,STORAGE_TERMINAL),(interface,STORAGE_INTERFACE),(cpu,CRAFTING_CPU)]{
        a.world.set_block_quiet(p,b);a.tech.ensure_digital_device(p,b);
    }
    for p in [cow_chest,stone_chest]{a.world.set_block_quiet(p,CHEST);a.world.set_block_quiet(p+IVec3::new(0,1,0),AIR);assert!(world_chest_view(&a.world,p).is_some());}
    assert!(a.tech.digital.drives.get_mut(&drive).unwrap().insert_cell_item(ITEM_STORAGE_CELL_1K));
    for _ in 0..8{tick(a);}
    let net=Net{drive,terminal,interface,cpu,cow_chest,stone_chest};powered(a,&net);net
}
fn tick(a:&mut App)->crate::tech::TechTickReport{a.tech.tick(&mut a.world,&mut a.chests,&mut a.furnaces,TECH_TICK_SECS,&a.items)}
fn powered(a:&App,n:&Net){
    let s=a.tech.digital.status_for(&a.world,&a.tech.machines,n.terminal).unwrap();
    assert!(s.powered&&s.active_devices.contains(&n.interface)&&s.active_devices.contains(&n.cpu)&&s.active_devices.contains(&n.drive));
}
fn stack_count(a:&App,n:&Net,id:ItemId)->u32{a.tech.digital.drives[&n.drive].cells.iter().map(|c|c.count(id)).sum()}
fn item_slot(a:&App,id:ItemId,count:u8)->usize{a.survival.inventory.slots.iter().position(|s|s.is_some_and(|s|s.item==id&&s.count==count)).unwrap()}
fn acquire(a:&mut App,id:ItemId,right:bool){
    if id==spawn_egg::COW{catalog_tab(a,CreativeTab::SpawnEggs)}else{catalog_tab(a,CreativeTab::Search)}
    let offers=a.creative_filtered();let index=offers.iter().position(|o|*o==CreativeOffer::Item(id)).unwrap();
    let l=crate::hud::creative_layout(a.aspect());
    for _ in 0..=crate::hud::creative_pages(offers.len()){
        let range=crate::hud::creative_page_range(a.creative_page,offers.len());
        if range.contains(&index){break}
        let before=a.creative_page;ui(a,if index<range.start{l.prev_page}else{l.next_page},false);assert_ne!(a.creative_page,before);
    }
    let range=crate::hud::creative_page_range(a.creative_page,offers.len());assert!(range.contains(&index));
    if !right{a.keys.insert(KeyCode::ShiftLeft);}
    ui(a,l.catalog[index-range.start],right);a.keys.remove(&KeyCode::ShiftLeft);
}
fn arm(a:&App)->B3aGuard{
    assert!(scope_matches(a));digital::b3a_begin(&a.world).expect("private guard from live B3 ticket")
}
fn station(a:&mut App,p:IVec3,cpu:bool){
    a.close_ui();let empty=a.survival.inventory.slots[..9].iter().position(Option::is_none).unwrap();a.select_hotbar(empty);
    // Real ordinary block ray/empty held selection to open the device.
    for z in p.z-3..p.z{for y in p.y-1..=p.y+1{a.world.set_block_quiet(IVec3::new(p.x,y,z),AIR);}}
    super::super::super::aim(a,Vec3::new(p.x as f32+0.5,p.y as f32-1.,p.z as f32-2.5),Vec3::new(p.x as f32+0.5,p.y as f32+0.5,p.z as f32+0.5));
    a.use_right(true);
    if cpu{assert_eq!(a.cpu_open,Some(p));}else{assert_eq!(a.terminal_open,Some(p));}
}
fn shift_deposit(a:&mut App,slot:usize){
    let l=crate::hud::terminal_layout(a.aspect());a.keys.insert(KeyCode::ShiftLeft);ui(a,l.inventory[slot],false);a.keys.remove(&KeyCode::ShiftLeft);
}
fn withdraw_ui(a:&mut App,n:&Net,id:ItemId,right:bool){
    let entries=a.tech.digital.entries(&a.world,&a.tech.machines,n.terminal,"",&a.items);
    let i=entries.iter().position(|e|e.item==id).unwrap();let l=crate::hud::terminal_layout(a.aspect());
    assert!(i<l.rows.len());assert!(a.cursor_stack.is_none());ui(a,l.rows[i],right);
    assert!(a.cursor_stack.is_some_and(|s|s.item==id));
}
fn store_chest(a:&mut App,p:IVec3,slot:usize){
    a.open_chest(p);let(l,_)=a.chest_layout_for(false);ui(a,l.inventory[slot],false);assert!(a.cursor_stack.is_some());ui(a,l.chest[0],false);assert!(a.cursor_stack.is_none());a.close_ui();
}
fn take_chest(a:&mut App,p:IVec3){
    a.open_chest(p);let(l,_)=a.chest_layout_for(false);ui(a,l.chest[0],false);assert!(a.cursor_stack.is_some());a.close_ui();
}
fn mode(a:&mut App,n:&Net,m:InterfaceMode,filter:Option<ItemId>){
    let i=a.tech.digital.interfaces.get_mut(&n.interface).unwrap();i.mode=m;i.filter=filter;
    // A test fixture sets configuration, not source stock. Wait out the
    // actual native interface interval rather than reset elapsed cooldown.
    for _ in 0..16{if a.tech.digital.interfaces[&n.interface].cooldown==0{break}tick(a);}
    assert_eq!(a.tech.digital.interfaces[&n.interface].cooldown,0);
}
fn export_a(name:&str,raw:&[u8]){
    let root=PathBuf::from(std::env::var_os("TC_NORMAL_EGG_B3A_EXPORT").expect("isolated export"));std::fs::create_dir_all(&root).unwrap();std::fs::write(root.join(name),raw).unwrap();
}
#[test]
fn normal_egg_digital_ingress_b3a_actual_process(){
    let Some(root)=std::env::var_os("TC_NORMAL_EGG_B3A_ROOT")else{return};
    let root=PathBuf::from(root).canonicalize().unwrap();let exe=std::env::current_exe().unwrap();
    assert!(real(&root,true)&&root==std::env::current_dir().unwrap().canonicalize().unwrap()&&real(&exe,false)&&exe.parent().unwrap().canonicalize().unwrap()==root);
    assert!(!root.join("mundos").exists());
    let binding=crate::launch_root::select_process().unwrap();assert!(!binding.is_general()&&binding.mode()=="normal");
    assert_eq!(binding.root().canonicalize().unwrap(),root);crate::launch_root::install_process_binding(&binding).unwrap();
    let mut a=create();let path=a.current_world.as_ref().unwrap().save_path.clone();
    let initial=std::fs::read(&path).unwrap();let meta=std::fs::read(path.parent().unwrap().join(shell::WORLD_META_FILE)).unwrap();
    export_a("ordinary-create.dvxl",&initial);normal_hidden(&mut a);let ticket=begin(&mut a,&root).unwrap();
    a.open_ui(2,2);acquire(&mut a,spawn_egg::COW,true);at(&a,Place::Cursor,1);
    let l=crate::hud::creative_layout(a.aspect());let free=a.survival.inventory.slots[..9].iter().position(Option::is_none).unwrap();ui(&mut a,l.inventory[free],false);
    acquire(&mut a,spawn_egg::COW,false);total(&a,65);acquire(&mut a,ITEM_STONE,false);acquire(&mut a,ITEM_LOG,false);
    a.close_ui();a.toggle_mode();assert_eq!(a.survival.mode,GameMode::Survival);
    let n=setup(&mut a);let guard=arm(&a);
    let other=World::new(a.world.seed);assert!(!digital::b3a_refuse(&other,spawn_egg::COW,B3aRoute::Deposit));assert_eq!(guard.stats().deposit,0);
    assert!(digital::is_storable(&stack(&a,1)));assert_eq!(stack_count(&a,&n,spawn_egg::COW),0);
    station(&mut a,n.terminal,false);powered(&a,&n);
    let cow=item_slot(&a,spawn_egg::COW,64);let before=inspect_app(&a);let drive=a.tech.digital.drives[&n.drive].clone();
    shift_deposit(&mut a,cow);assert_eq!(inspect_app(&a),before);assert_eq!(a.tech.digital.drives[&n.drive],drive);assert_eq!(guard.stats().terminal,1);
    let l=crate::hud::terminal_layout(a.aspect());ui(&mut a,l.inventory[cow],false);at(&a,Place::Cursor,64);
    let cursor=inspect_app(&a);ui(&mut a,l.rows[0],false);ui(&mut a,l.search,false);assert_eq!(inspect_app(&a),cursor);
    assert_eq!(a.tech.digital.drives[&n.drive],drive);assert_eq!(guard.stats().terminal,3);
    let original=a.cursor_stack.unwrap();assert_eq!(a.tech.digital.deposit(&a.world,&a.tech.machines,n.terminal,original),Some(original));
    assert_eq!(guard.stats().deposit,1);assert_eq!(inspect_app(&a),cursor);assert_eq!(a.tech.digital.drives[&n.drive],drive);
    ui(&mut a,l.inventory[cow],false);assert!(a.cursor_stack.is_none());assert_eq!(inspect_app(&a),before);
    let stone=item_slot(&a,ITEM_STONE,64);shift_deposit(&mut a,stone);assert_eq!(stack_count(&a,&n,ITEM_STONE),64);
    withdraw_ui(&mut a,&n,ITEM_STONE,false);assert_eq!(a.cursor_stack.unwrap().count,64);assert_eq!(stack_count(&a,&n,ITEM_STONE),0);a.close_ui();total(&a,65);
    // Actual holder UI to two physical faces. Cow first per FACE_OFFSETS,
    // stone second: the same import budget must still move all eight.
    let one=item_slot(&a,spawn_egg::COW,1);store_chest(&mut a,n.cow_chest,one);
    let stone=item_slot(&a,ITEM_STONE,64);store_chest(&mut a,n.stone_chest,stone);
    assert_eq!(a.tech.digital.interfaces[&n.interface].mode,InterfaceMode::Import);
    assert_eq!(a.tech.digital.interfaces[&n.interface].cooldown,0);
    assert!(a.tech.conduits.values().all(|c|c.item_buffer.is_none()));
    let source=a.chests[&n.cow_chest].slots;let r=tick(&mut a);
    assert!(r.digital_networks_powered>0);assert_eq!(r.items_moved,8);assert!(a.tech.conduits.values().all(|c|c.item_buffer.is_none()));assert_eq!(a.chests[&n.cow_chest].slots,source);
    assert_eq!(a.chests[&n.stone_chest].slots[0].unwrap().count,56);assert_eq!(stack_count(&a,&n,ITEM_STONE),8);
    assert_eq!(stack_count(&a,&n,spawn_egg::COW),0);assert!(a.tech.digital.interfaces[&n.interface].buffer.is_none());
    assert_eq!(guard.stats().import,1);total(&a,65);
    mode(&mut a,&n,InterfaceMode::Off,None);take_chest(&mut a,n.cow_chest);take_chest(&mut a,n.stone_chest);
    assert!(a.chests[&n.cow_chest].slots.iter().all(Option::is_none)&&a.chests[&n.stone_chest].slots.iter().all(Option::is_none));
    for p in [n.cow_chest,n.stone_chest]{a.chests.remove(&p);a.world.set_block_quiet(p,AIR);}
    // Actual CPU grid acquisition/Encode blocked before recipe registering.
    station(&mut a,n.cpu,true);let l=crate::hud::cpu_layout(a.aspect());let one=item_slot(&a,spawn_egg::COW,1);
    ui(&mut a,l.inventory[one],false);ui(&mut a,l.grid[0],false);at(&a,Place::CpuGrid(0),1);
    let before=inspect_app(&a);let cp=a.tech.digital.cpus[&n.cpu].clone();ui(&mut a,l.encode,false);
    assert_eq!(guard.stats().encode,1);assert_eq!(inspect_app(&a),before);assert_eq!(a.tech.digital.cpus[&n.cpu],cp);
    ui(&mut a,l.grid[0],false);ui(&mut a,l.inventory[one],false);assert!(a.cursor_stack.is_none());
    // Actual existing log→planks recipe: same UI, non-egg registration,
    // request and powered native CPU ticks remain functional.
    let log=item_slot(&a,ITEM_LOG,64);ui(&mut a,l.inventory[log],false);ui(&mut a,l.grid[0],false);ui(&mut a,l.encode,false);
    assert_eq!(a.tech.digital.cpus[&n.cpu].patterns.len(),1);
    let normal=a.tech.digital.cpus[&n.cpu].patterns[0].clone();assert_eq!(normal.inputs,vec![(ITEM_LOG,1)]);assert_ne!(normal.output,spawn_egg::COW);
    a.close_ui();station(&mut a,n.terminal,false);let log=item_slot(&a,ITEM_LOG,64);shift_deposit(&mut a,log);assert_eq!(stack_count(&a,&n,ITEM_LOG),64);
    station(&mut a,n.cpu,true);let l=crate::hud::cpu_layout(a.aspect());ui(&mut a,l.patterns[0],false);assert!(a.tech.digital.cpus[&n.cpu].job.is_some());a.close_ui();
    for _ in 0..30{tick(&mut a);if a.tech.digital.cpus[&n.cpu].job.is_none(){break}}
    assert!(a.tech.digital.cpus[&n.cpu].job.is_none());assert_eq!(stack_count(&a,&n,ITEM_LOG),63);assert_eq!(stack_count(&a,&n,normal.output),u32::from(normal.output_count));
    // Explicit synthetic *old record* negatives, not real recipe offers.
    // The actual request producer must not aggregate direct/recursive Cow.
    let old_out=Pattern{output:spawn_egg::COW,output_count:1,inputs:vec![(ITEM_STONE,1)]};
    let old_in=Pattern{output:ITEM_STICK,output_count:1,inputs:vec![(spawn_egg::COW,1)]};
    let old_chain=Pattern{output:ITEM_TORCH,output_count:1,inputs:vec![(ITEM_STICK,1)]};
    a.tech.digital.cpus.get_mut(&n.cpu).unwrap().patterns.extend([old_out,old_in.clone(),old_chain]);
    station(&mut a,n.cpu,true);let l=crate::hud::cpu_layout(a.aspect());let cp=a.tech.digital.cpus[&n.cpu].clone();
    let count_before=a.tech.digital.drives[&n.drive].clone();ui(&mut a,l.patterns[1],false);ui(&mut a,l.patterns[2],false);ui(&mut a,l.patterns[3],false);
    assert_eq!(guard.stats().request,3);assert_eq!(a.tech.digital.cpus[&n.cpu],cp);assert_eq!(a.tech.digital.drives[&n.drive],count_before);
    assert!(matches!(a.tech.digital.request_craft(&a.world,&a.tech.machines,n.cpu,ITEM_TORCH,1),Err(CraftRequestError::OwnedEggAggregate)));
    assert_eq!(guard.stats().request,4);a.close_ui();std::mem::drop(guard);
    // A-control on this isolated actual App: existing unguarded producer
    // collapses the real acquired one into legacy counts. Never save it.
    station(&mut a,n.terminal,false);let one=item_slot(&a,spawn_egg::COW,1);shift_deposit(&mut a,one);a.close_ui();
    assert_eq!(stack_count(&a,&n,spawn_egg::COW),1);assert_eq!(inspect_app(&a).total(),64);
    refuse_save(&mut a,&path,&initial,&meta,false);
    // Exact legacy export rollback with all physical endpoints absent.
    // Guard must not touch extract/insert_into rollback or lose the row.
    mode(&mut a,&n,InterfaceMode::Export,Some(spawn_egg::COW));let guard=arm(&a);powered(&a,&n);
    let counts=a.tech.digital.drives[&n.drive].clone();let r=tick(&mut a);assert!(r.digital_networks_powered>0);
    assert!(guard.stats().rollback>0);assert_eq!(a.tech.digital.drives[&n.drive],counts);assert!(a.tech.digital.interfaces[&n.interface].buffer.is_none());
    std::mem::drop(guard);mode(&mut a,&n,InterfaceMode::Off,None);
    // Existing previously requested job holds the actual one; new guard
    // keeps its exact reservation until the actual cancel path refunds.
    station(&mut a,n.cpu,true);let l=crate::hud::cpu_layout(a.aspect());ui(&mut a,l.patterns[2],false);a.close_ui();
    assert!(a.tech.digital.cpus[&n.cpu].job.is_some());tick(&mut a);
    let job=a.tech.digital.cpus[&n.cpu].job.as_ref().unwrap().clone();
    assert!(job.held_amounts().contains(&(spawn_egg::COW,1)));assert_eq!(stack_count(&a,&n,spawn_egg::COW),0);
    let guard=arm(&a);let counts=a.tech.digital.drives[&n.drive].clone();for _ in 0..3{tick(&mut a);}
    assert_eq!(guard.stats().job,3);assert_eq!(a.tech.digital.cpus[&n.cpu].job.as_ref(),Some(&job));assert_eq!(a.tech.digital.drives[&n.drive],counts);
    station(&mut a,n.cpu,true);let l=crate::hud::cpu_layout(a.aspect());ui(&mut a,l.cancel,false);a.close_ui();
    assert!(a.tech.digital.cpus[&n.cpu].job.is_none());assert_eq!(stack_count(&a,&n,spawn_egg::COW),1);
    station(&mut a,n.terminal,false);withdraw_ui(&mut a,&n,spawn_egg::COW,true);assert_eq!(a.cursor_stack.unwrap().count,1);a.close_ui();
    assert_eq!(stack_count(&a,&n,spawn_egg::COW),0);total(&a,65);
    // Existing opaque physical buffer fixture, moved from real acquired
    // stock (not an invented item). No claim that it was newly produced.
    let slot=item_slot(&a,spawn_egg::COW,1);let old=a.survival.inventory.slots[slot].take().unwrap();
    a.tech.digital.interfaces.get_mut(&n.interface).unwrap().buffer=Some(old);
    let buffered=a.tech.digital.interfaces[&n.interface].clone();let counts=a.tech.digital.drives[&n.drive].clone();
    tick(&mut a);assert_eq!(guard.stats().buffer,1);assert_eq!(a.tech.digital.interfaces[&n.interface],buffered);assert_eq!(a.tech.digital.drives[&n.drive],counts);
    let recovered=a.tech.digital.remove_block(n.interface,&a.items);assert_eq!(recovered,vec![old]);
    a.world.set_block_quiet(n.interface,AIR);assert!(a.survival.inventory.add(recovered[0],&a.items).is_none());total(&a,65);
    assert!(a.tech.digital.remove_block(n.cpu,&a.items).is_empty());a.world.set_block_quiet(n.cpu,AIR);
    assert!(inspect_app(&a).aggregate.is_empty()&&inspect_app(&a).references.is_empty());
    std::mem::drop(guard);assert_eq!(std::fs::read(&path).unwrap(),initial);assert_eq!(stack_count(&a,&n,ITEM_STONE),8);
    // Clean all acquired Cow via actual Personal discard, no slot clears.
    a.toggle_mode();assert!(a.survival.mode.is_creative());a.open_ui(2,2);catalog_tab(&mut a,CreativeTab::Personal);
    for i in 0..36{if a.survival.inventory.slots[i].is_some_and(egg){
        let l=a.creative_personal_layout();ui(&mut a,l.items.inventory[i],false);assert!(a.cursor_stack.is_some_and(egg));ui(&mut a,l.discard,false);assert!(a.cursor_stack.is_none());
    }}
    a.close_ui();assert!(!has_stock(&a));std::mem::drop(ticket);a.creative_results=None;
    a.goto(ShellScreen::Paused);menu(&mut a,shell::pause_buttons(16./9.),ButtonId::SaveAndTitle);assert_eq!(a.screen,ShellScreen::Title,"{}",a.error_message);
    let raw=std::fs::read(&path).unwrap();let g=save::game_from_bytes(&raw).unwrap();assert!(exact_ordinary_checkpoint(&raw,&a,&g));
    assert!(inspect_cold(&g,&a.items).rows.is_empty());let drive=&g.tech.digital.drives[&n.drive];assert_eq!(drive.cells[0].count(ITEM_STONE),8);assert_eq!(drive.cells[0].count(ITEM_LOG),63);
    assert_eq!(drive.cells[0].count(normal.output),u32::from(normal.output_count));assert_eq!(drive.cells[0].count(spawn_egg::COW),0);
    export_a("ordinary-clean-digital.dvxl",&raw);let mut cold=open();normal_hidden(&mut cold);assert_eq!(stack_count(&cold,&n,ITEM_STONE),8);assert_eq!(std::fs::read(&path).unwrap(),raw);
    println!("NORMAL_EGG_B3A_ACTUAL_OK real_powered_generator_network=1 actual_terminal_ray_and_pre_take3=1 direct_original_return=1 distinct_world_false=1 non_egg_terminal_roundtrip64=1 import_peek_cow_no_debit=1 same_budget_stone8=1 cpu_encode_early=1 actual_non_egg_recipe_and_craft=1 actual_requests_cow_direct_input_recursive_refused4=1 legacy_A_aggregate1=1 aggregate_save_refused=1 actual_export_rollback=1 old_job_frozen3_cancel_withdraw_exact=1 old_buffer_preserved_remove_recovery=1 stock65_clean_discard=1 clean_ordinary_clock_occupation_digital_cold=1");
}
