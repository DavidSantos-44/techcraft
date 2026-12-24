//! Real menu selection of the copied prepared room, not a synthetic mob injection.
use super::*;
use crate::golem_repair::{SLUG,ROOT_MARKER,WORLD_MARKER};
use crate::item::ITEM_IRON_INGOT;
mod fixture{
    use crate as jogo_voxel;
    include!("../../examples/dot_qa_golem_repair.rs");
}
struct Scratch(PathBuf);
impl Drop for Scratch{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
#[test]
fn golem_repair_prepared_menu_entry_and_native_reopen(){
    let work=std::env::temp_dir().join(format!("tc-golem-menu-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&work).unwrap();let _clean=Scratch(work.clone());
    let stage=work.join("stage");let prepared=fixture::prepare(&stage).unwrap();
    assert!(fixture::prepare(&stage).is_err());
    let root=work.join("qa-end-nativo");let worlds=root.join("mundos");let room=worlds.join(SLUG);std::fs::create_dir_all(&room).unwrap();
    let rel=[ROOT_MARKER.to_owned(),format!("mundos/{SLUG}/{WORLD_MARKER}"),format!("mundos/{SLUG}/meta.cfg"),format!("mundos/{SLUG}/mundo.dvxl")];
    let before:Vec<_>=rel.iter().map(|p|std::fs::read(stage.join(p)).unwrap()).collect();
    for (p,bytes)in rel.iter().zip(&before){std::fs::copy(stage.join(p),root.join(p)).unwrap();assert_eq!(&std::fs::read(root.join(p)).unwrap(),bytes);}
    let neighbor=crate::shell::create_world_entry(&worlds,"Controle",123,GameMode::Survival.name()).unwrap();
    let save=crate::save::PlayerSave::new(Vec3::new(1.5,150.,1.5),0.,0.,Vec3::new(1.5,150.,1.5),SurvivalState::new());
    crate::save::save_game(&World::new(123),&save,&HashMap::new(),&neighbor.save_path).unwrap();
    let ctrl=std::fs::read(&neighbor.save_path).unwrap();
    let mut app=App::build(AudioEngine::silent_for_test);
    let open=|a:&mut App|{
        a.refresh_worlds_at(&worlds,None,None);assert_eq!(a.worlds.len(),2);
        a.goto(ShellScreen::Worlds);a.world_selected=a.worlds.iter().position(|e|e.slug==SLUG).unwrap();
        assert!(!a.shell_key(KeyCode::Enter));for _ in 0..8{a.shell_after_draw();}
        assert_eq!(a.screen,ShellScreen::Playing,"{}",a.error_message);assert_eq!(a.current_world.as_ref().unwrap().slug,SLUG);
        assert!(a.eco.is_none());
    };
    open(&mut app);
    let index=|a:&App|a.mobs.iter().position(|m|m.id==fixture::ID).unwrap();
    assert_eq!(app.mobs[index(&app)].health,40.);assert_eq!(app.survival.inventory.count_item(ITEM_IRON_INGOT),4);
    assert!(!app.golem_repair_scope());app.use_right(true);assert_eq!(app.mobs[index(&app)].health,40.);
    app.golem_repair_test_root=Some(root.clone());assert!(app.golem_repair_scope());
    app.use_right(true);assert_eq!(app.mobs[index(&app)].health,65.);assert_eq!(app.survival.inventory.count_item(ITEM_IRON_INGOT),3);
    app.save_and_title();assert_eq!(app.screen,ShellScreen::Title,"{}",app.error_message);
    open(&mut app);assert!(app.golem_repair_scope());assert_eq!(app.mobs[index(&app)].health,65.);assert_eq!(app.survival.inventory.count_item(ITEM_IRON_INGOT),3);
    for hp in [90.,100.]{app.use_right(true);assert_eq!(app.mobs[index(&app)].health,hp);}
    assert_eq!(app.survival.inventory.count_item(ITEM_IRON_INGOT),1);app.use_right(true);assert_eq!(app.survival.inventory.count_item(ITEM_IRON_INGOT),1);
    app.save_and_title();assert_eq!(app.screen,ShellScreen::Title,"{}",app.error_message);open(&mut app);assert_eq!(app.mobs[index(&app)].health,100.);
    assert_eq!(app.survival.inventory.count_item(ITEM_IRON_INGOT),1);
    for (p,bytes)in rel.iter().zip(&before){assert_eq!(&std::fs::read(stage.join(p)).unwrap(),bytes);}
    assert_eq!(std::fs::read(neighbor.save_path).unwrap(),ctrl);assert_eq!(std::fs::read(prepared.save_path).unwrap(),before[3]);
    println!("GOLEM_REPAIR_MENU_OK world_list=2 real_enter=3 hp40_65_90_100=1 iron4_3_2_1=1 reopens=2 normal_off=1 stage_unchanged=4 neighbor_unchanged=1");
}
