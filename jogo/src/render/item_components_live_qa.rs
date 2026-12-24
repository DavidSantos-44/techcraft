//! One isolated process: typed movement is real App code, not a persistence
//! format. The monotonic barrier prevents every legacy save after minting.
use super::*;
use crate::{item::{ItemComponents, ITEM_FISHING_ROD, ITEM_IRON_BOOTS},
    camara_desafio::PRESSAGIO, storage::{chest_block,ChestHalf,ChestPose}, dispenser};
fn center((l,b,r,t):crate::hud::Rect)->(f32,f32){((l+r)*0.5,(b+t)*0.5)}
#[test]
#[ignore = "must run alone: monotonic save barrier in this process"]
fn item_components_live_app_isolated(){
    let mut app=App::build(AudioEngine::silent_for_test);
    app.world=World::new(42);
    app.survival=SurvivalState::new();
    app.screen=ShellScreen::Playing;
    let root=std::env::temp_dir().join(format!("tc-components-live-{}",std::process::id()));
    std::fs::create_dir(&root).unwrap();
    struct Scratch(std::path::PathBuf);
    impl Drop for Scratch {fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let _scratch=Scratch(root.clone());
    let path=root.join(crate::shell::WORLD_SAVE_FILE);
    let plain=save::PlayerSave::new(Vec3::new(8.,81.,8.),0.,0.,Vec3::new(8.,81.,8.),app.survival.clone());
    save::save_game(&app.world,&plain,&HashMap::new(),&path).unwrap();
    let old=std::fs::read(&path).unwrap();
    assert!(save::game_from_bytes(&old).is_ok());
    app.current_world=Some(WorldEntry{name:"QA components".into(),slug:"qa-components".into(),dir:root,
        save_path:path.clone(),seed:Some(42),mode:None,size_bytes:0,modified_unix:None});
    let raw=ItemStack::new(&app.items,PRESSAGIO,6);
    let first=ItemComponents::attach(raw,3,0,0,&app.items).unwrap();
    let fifth=ItemComponents::attach(raw,3,4,0,&app.items).unwrap();
    assert_ne!(first,fifth);
    assert!(!first.can_merge(&fifth,&app.items));
    assert!(first.can_merge(&first,&app.items));
    assert!(!crate::digital::is_storable(&first));assert!(crate::digital::is_storable(&raw));
    let mut inv=crate::item::Inventory::new();
    inv.slots[0]=Some(first);inv.slots[1]=Some(raw);
    assert_eq!(inv.count_plain_item(PRESSAGIO),raw.count as u32);
    assert!(!inv.remove_plain_item(PRESSAGIO,raw.count as u32+1));
    assert_eq!(inv.slots[0],Some(first));assert_eq!(inv.slots[1],Some(raw));
    assert!(inv.remove_plain_item(PRESSAGIO,raw.count as u32));
    assert_eq!(inv.slots[0],Some(first));assert!(inv.slots[1].is_none());
    // Terminal deposit's real API rejects identical core value with typed payload.
    // No drive receives it, and the full original is returned.
    let mut digital=crate::digital::DigitalState::new();
    assert_eq!(digital.deposit(&app.world,&HashMap::new(),IVec3::new(0,81,0),first),Some(first));

    assert!(ItemComponents::attach(raw,3,5,0,&app.items).is_none());
    for n in 1..=4 {assert!(ItemComponents::attach(ItemStack::new(&app.items,ITEM_IRON_BOOTS,1),1,n,0,&app.items).is_some());}
    for a in 0..=3{for b in 0..=3{
        let result=ItemComponents::attach(ItemStack::new(&app.items,ITEM_FISHING_ROD,1),2,a,b,&app.items);
        assert_eq!(result.is_some(),a!=0||b!=0);
    }}
    app.survival.inventory.slots[0]=Some(first);
    app.survival.inventory.slots[1]=Some(fifth);
    let chest=IVec3::new(8,81,8);
    app.world.set_block_quiet(chest,chest_block(ChestPose{facing:ChestFacing::North,half:ChestHalf::Single}));
    app.world.set_block_quiet(chest+IVec3::new(0,1,0),crate::block::AIR);
    app.chests.entry(chest).or_default();
    app.ui_open=true;app.chest_open=Some(chest);
    let (layout,_)=app.chest_layout_for(false);
    let view=world_chest_view(&app.world,chest).unwrap();
    app.mouse_ndc=center(layout.inventory[0]);app.chest_click_at(chest,view,&layout,true);
    let half=ItemStack{count:3,..first};
    assert_eq!(app.cursor_stack,Some(half));assert_eq!(app.survival.inventory.slots[0],Some(half));
    app.mouse_ndc=center(layout.chest[0]);app.chest_click_at(chest,view,&layout,false);
    assert_eq!(app.chests[&chest].slots[0],Some(half));
    assert!(app.cursor_stack.is_none());
    app.mouse_ndc=center(layout.inventory[1]);app.chest_click_at(chest,view,&layout,false);
    app.mouse_ndc=center(layout.chest[0]);app.chest_click_at(chest,view,&layout,false);
    assert_eq!(app.chests[&chest].slots[0],Some(fifth));assert_eq!(app.cursor_stack,Some(half));
    app.mouse_ndc=center(layout.inventory[0]);app.chest_click_at(chest,view,&layout,false);
    assert_eq!(app.survival.inventory.slots[0],Some(first));assert!(app.cursor_stack.is_none());
    // Ground drop via actual Q path.
    app.mouse_ndc=center(layout.chest[0]);app.drop_key();
    assert_eq!(app.drops[0].stack,ItemStack{count:1,..fifth});
    assert_eq!(app.chests[&chest].slots[0],Some(ItemStack{count:5,..fifth}));
    // Real pickup: position in pickup radius, mature drop.
    let near=Vec3::new(8.5,81.,10.);
    app.drops[0].pos=near+Vec3::new(0.,0.9,0.);app.drops[0].pickup_delay=0.;
    assert_eq!(crate::drops::update_drops(&mut app.drops,&app.world,near,&mut app.survival.inventory,&app.items,0.),1);
    assert!(app.drops.is_empty());assert_eq!(app.survival.inventory.slots[1],Some(ItemStack{count:1,..fifth}));
    // Real dropper UI path; no machine activation/gameplay semantics.
    let machine=IVec3::new(10,81,8);
    app.world.set_block_quiet(machine,dispenser::block(dispenser::State{kind:dispenser::Kind::Dropper,facing:0,triggered:false}));
    app.world.dispensers.inventories.entry(machine).or_default();
    app.open_dispenser(machine);
    let layout=crate::hud::dispenser_layout(1280,720);
    app.mouse_ndc=center(layout.inventory[1]);app.dispenser_click(machine,false);
    app.mouse_ndc=center(layout.chest[0]);app.dispenser_click(machine,false);
    assert_eq!(app.world.dispensers.inventories[&machine].slots[0],Some(ItemStack{count:1,..fifth}));
    app.mouse_ndc=center(layout.chest[0]);app.dispenser_click(machine,false);
    assert_eq!(app.cursor_stack,Some(ItemStack{count:1,..fifth}));
    // Session refuses App save before closing UI or consuming cursor.
    assert!(!app.save_game());assert_eq!(app.cursor_stack,Some(ItemStack{count:1,..fifth}));
    assert!(app.ui_open);
    let player=save::PlayerSave::new(near,0.,0.,near,app.survival.clone());
    assert!(save::game_to_bytes(&app.world,Some(&player),&HashMap::new()).is_empty());
    assert!(save::save_game(&app.world,&player,&HashMap::new(),&path).is_err());
    assert_eq!(std::fs::read(path).unwrap(),old);
    assert!(!crate::item::persistable_stack(first,&app.items));
    assert!(!crate::shulker_box::optional_contents_supported(first));
    assert_eq!(std::mem::size_of::<ItemComponents>(),4);
    println!("ITEM_COMPONENT_LIVE_APP_QA_OK feather=4 rod=15 omen=2 split=1 merge=1 swap=1 q=1 pickup=1 dropper_ui=1 app_save_refused=1 legacy_vec_refused=1 disk_unchanged=1 nested_refused=1 field_bytes=4 digital_plain_refused=1 stack_bytes={}",std::mem::size_of::<ItemStack>());
}
