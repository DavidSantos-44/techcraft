//! Dedicated T skin-independent equipped armor repair; no global activation.
use super::*;
const SEED:u64=910124;
const SLUG:&str="qa-reparo-armadura-lobo";
const ROOT_MARKER:&str="qa-wolf-repair-root.txt";
const WORLD_MARKER:&str="qa-wolf-repair-world.txt";
const ROOT_MAGIC:&[u8]=b"TECHCRAFT QA WOLF REPAIR ROOT 1\n";
const WORLD_MAGIC:&[u8]=b"TECHCRAFT QA WOLF REPAIR WORLD 1\n";
fn real(p:&Path,dir:bool)->bool{
    let Ok(m)=p.symlink_metadata()else{return false;};
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return false;}}
    !m.file_type().is_symlink()&&if dir{m.is_dir()}else{m.is_file()}
}
fn marker(p:&Path,magic:&[u8])->bool{
    real(p,false)&&std::fs::metadata(p).is_ok_and(|m|m.len()==magic.len()as u64)&&std::fs::read(p).ok().as_deref()==Some(magic)
}
impl App{
    pub(super)fn wolf_repair_scope(&self)->bool{
        if self.base_seed!=SEED||self.world.seed!=SEED||self.world.dimension!=Dimension::Overworld||self.eco.is_some(){return false;}
        #[cfg(test)]let root=self.wolf_repair_test_root.as_deref().or_else(||crate::launch_root::authenticated_wolf_care_root());
        #[cfg(not(test))]let root=crate::launch_root::authenticated_wolf_care_root();
        let (Some(root),Some(entry))=(root,self.current_world.as_ref())else{return false;};
        let worlds=root.join("mundos");let expected=worlds.join(SLUG);
        entry.slug==SLUG&&entry.seed==Some(SEED)&&real(root,true)&&real(&worlds,true)
            &&real(&expected,true)&&real(&entry.dir,true)
            &&expected.canonicalize().ok().zip(entry.dir.canonicalize().ok()).is_some_and(|(a,b)|a==b)
            &&entry.save_path==entry.dir.join(crate::shell::WORLD_SAVE_FILE)&&real(&entry.save_path,false)
            &&marker(&root.join(ROOT_MARKER),ROOT_MAGIC)&&marker(&entry.dir.join(WORLD_MARKER),WORLD_MAGIC)
    }
}
#[cfg(feature="qa-wolf-health-care")]
pub fn wolf_care_process_probe()->Result<(),String>{
    use crate::item::{ITEM_ARMADILLO_SCUTE,ITEM_COD,ITEM_COOKED_BEEF,ITEM_COOKED_PORK,
        ITEM_WOLF_ARMOR,ItemName};
    use crate::{dye_palette::DyeColor,wolf_variant::WolfVariant};
    let root=crate::launch_root::authenticated_wolf_care_root().ok_or("Lobo exige G31 T autenticado")?;
    let path=root.join("mundos").join(SLUG).join(crate::shell::WORLD_SAVE_FILE);
    let original=std::fs::read(&path).map_err(|e|e.to_string())?;
    let mut app=App::build(||AudioEngine::without_output_for_qa(root.join("wolf-care-probe-audio.cfg")));
    fn open(app:&mut App)->Result<(),String>{
        app.refresh_worlds();let entry=app.worlds.iter().find(|e|e.slug==SLUG).ok_or("Sala lobo ausente")?.clone();
        app.start_loading("Abrir cuidado do lobo",PendingAction::Open(entry));for _ in 0..5{app.shell_after_draw();}
        if app.screen!=ShellScreen::Playing{return Err(app.error_message.clone());}
        app.grabbed=true;app.ui_open=false;
        if !app.wolf_repair_scope(){return Err("Lobo fora do escopo autenticado".into());}
        Ok(())
    }
    fn reopen(app:&mut App)->Result<(),String>{
        app.save_and_title();if app.screen!=ShellScreen::Title{return Err(app.error_message.clone());}open(app)
    }
    let id=91012401;
    let verify=|a:&App,hp:f32,armor_hp:u16,beef:u32,scutes:u32,sit:bool|{
        let m=a.mobs.iter().find(|m|m.id==id).expect("lobo preparado");
        let armor=m.wolf_armor().expect("armadura equipada");
        assert_eq!(m.health,hp);assert_eq!(m.wolf_sitting(),sit);
        assert_eq!((m.wolf_collar(),m.wolf_variant()),(DyeColor::Blue,WolfVariant::Woods));
        assert_eq!(armor.item,ITEM_WOLF_ARMOR);assert_eq!(armor.durability,Some(armor_hp));
        assert_eq!(armor.name,ItemName::new("Guardiao QA"));
        assert_eq!(a.survival.inventory.count_item(ITEM_COOKED_BEEF),beef);
        assert_eq!(a.survival.inventory.count_item(ITEM_ARMADILLO_SCUTE),scutes);
        assert_eq!(a.survival.inventory.count_item(ITEM_COOKED_PORK),1);
        assert_eq!(a.survival.inventory.count_item(ITEM_COD),1);
    };
    open(&mut app)?;
    verify(&app,10.,46,2,4,false);
    let marker_path=path.parent().unwrap().join(WORLD_MARKER);
    let signed=std::fs::read(&marker_path).map_err(|e|e.to_string())?;
    std::fs::write(&marker_path,b"wrong marker").map_err(|e|e.to_string())?;
    app.use_right(true);verify(&app,10.,46,2,4,false);
    std::fs::write(&marker_path,signed).map_err(|e|e.to_string())?;
    // Actual interaction in Survival, including the last-unit component fallback.
    app.use_right(true);verify(&app,26.,46,1,4,false);
    assert_eq!(std::fs::read(&path).unwrap(),original);
    reopen(&mut app)?;verify(&app,26.,46,1,4,false);
    app.survival.inventory.selected=0;app.use_right(true);verify(&app,28.,46,0,4,false);
    app.survival.inventory.selected=2;app.use_right(true);verify(&app,28.,46,0,4,false);
    app.survival.mode=GameMode::Creative;app.survival.inventory.selected=1;
    app.use_right(true);verify(&app,40.,46,0,4,false);
    app.use_right(true);verify(&app,40.,46,0,4,false);
    app.survival.mode=GameMode::Survival;
    // Sitting is required for equipped armor repair, not for health care.
    app.survival.inventory.selected=3;app.use_right(true);verify(&app,40.,46,0,4,false);
    app.survival.inventory.selected=4;app.use_right(true);verify(&app,40.,46,0,4,true);
    app.survival.inventory.selected=3;app.use_right(true);verify(&app,40.,54,0,3,true);
    reopen(&mut app)?;verify(&app,40.,54,0,3,true);
    app.survival.mode=GameMode::Creative;app.survival.inventory.selected=3;
    app.use_right(true);verify(&app,40.,62,0,2,true);app.use_right(true);verify(&app,40.,64,0,1,true);
    app.use_right(true);verify(&app,40.,64,0,1,true);
    app.survival.mode=GameMode::Survival;reopen(&mut app)?;verify(&app,40.,64,0,1,true);
    assert_eq!(save::load_game(&path).unwrap().versao,save::SAVE_VERSION_WOLF_ARMOR);
    println!("WOLF_CARE_PROCESS_OK T=1 hp10_26_28_40=1 armor46_54_62_64=1 creative_food_retained=1 creative_repair_debit2=1 fish_refused=1 standing_repair_refused=1 full_refused=2 native_v88=1 menu_reopens=3 marker_refused=1 metadata=1");
    Ok(())
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::{block::AIR,item::{ITEM_WOLF_ARMOR,ITEM_ARMADILLO_SCUTE,ItemName},wolf::{WolfRecord,TAMED_HEALTH},
        wolf_variant::WolfVariant,dye_palette::DyeColor};
    struct Scratch(std::path::PathBuf);
    impl Drop for Scratch{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    #[test]
    fn wolf_armor_repair_app_seated_creative_exact_native_reopens(){
        let root=std::env::temp_dir().join(format!("tc-wolf-armor-repair-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&root).unwrap();let _clean=Scratch(root.clone());
        std::fs::write(root.join(ROOT_MARKER),ROOT_MAGIC).unwrap();
        let entry=crate::shell::create_world_entry(&root.join("mundos"),"QA reparo armadura lobo",SEED,GameMode::Survival.name()).unwrap();
        assert_eq!(entry.slug,SLUG);std::fs::write(entry.dir.join(WORLD_MARKER),WORLD_MAGIC).unwrap();
        let mut world=World::new(SEED);let pos=Vec3::new(8.5,150.,8.5);let feet=Vec3::new(8.5,150.,11.);
        for x in 5..=11{for z in 5..=12{
            world.set_block_quiet(IVec3::new(x,149,z),STONE);
            for y in 150..=153{world.set_block_quiet(IVec3::new(x,y,z),AIR);}
        }}
        let r=ItemRegistry::new();let mut armor=ItemStack::new(&r,ITEM_WOLF_ARMOR,1);armor.durability=Some(46);armor.name=ItemName::new("Guardiao QA");
        let id=91012401;
        let record=WolfRecord{id,rng:9,pos,yaw:0.,health:TAMED_HEALTH,anger:0.,tamed:true,sitting:true,collar:DyeColor::Blue,variant:WolfVariant::Woods,armor:Some(armor)};
        assert!(world.set_wolf_records(&[record]));
        let mut player=SurvivalState::new();player.inventory.slots[0]=Some(ItemStack::new(&r,ITEM_ARMADILLO_SCUTE,4));
        let camera=Player::new(feet);let d=pos+Vec3::new(0.,0.4,0.)-camera.eye();
        let ps=save::PlayerSave::new(feet,(-d.x).atan2(-d.z),d.y.atan2(d.x.hypot(d.z)),feet,player);
        save::save_game(&world,&ps,&HashMap::new(),&entry.save_path).unwrap();
        let original=std::fs::read(&entry.save_path).unwrap();
        assert_eq!(save::load_game(&entry.save_path).unwrap().versao,save::SAVE_VERSION_WOLF_ARMOR);
        let mut app=App::build(AudioEngine::silent_for_test);
        let open=|a:&mut App|{
            a.load_save_in_preview_scope(&entry.save_path,None).unwrap();a.current_world=Some(entry.clone());
            a.eco=None;a.screen=ShellScreen::Playing;a.grabbed=true;a.ui_open=false;
        };
        open(&mut app);
        let i=|a:&App|a.mobs.iter().position(|m|m.id==id).unwrap();
        let verify=|a:&App,hp,count|{
            let m=&a.mobs[i(a)];let mut expected=armor;expected.durability=Some(hp);
            assert_eq!(m.wolf_armor(),Some(expected));assert_eq!(m.health,TAMED_HEALTH);
            assert_eq!((m.wolf_collar(),m.wolf_variant()),(DyeColor::Blue,WolfVariant::Woods));
            assert_eq!(a.survival.inventory.count_item(ITEM_ARMADILLO_SCUTE),count);
        };
        assert!(!app.wolf_repair_scope());app.use_right(true);verify(&app,46,4);
        app.wolf_repair_test_root=Some(root.clone());assert!(app.wolf_repair_scope());
        app.survival.inventory.selected=1;app.use_right(true);assert!(!app.mobs[i(&app)].wolf_sitting());
        app.survival.inventory.selected=0;app.use_right(true);verify(&app,46,4);
        app.survival.inventory.selected=1;app.use_right(true);assert!(app.mobs[i(&app)].wolf_sitting());
        app.survival.inventory.selected=0;
        for y in 150..=152{app.world.set_block_quiet(IVec3::new(8,y,10),STONE);}
        app.use_right(true);verify(&app,46,4);
        for y in 150..=152{app.world.set_block_quiet(IVec3::new(8,y,10),AIR);}
        app.use_right(true);verify(&app,54,3);
        assert_eq!(std::fs::read(&entry.save_path).unwrap(),original);
        assert!(app.save_game(),"{}",app.error_message);
        open(&mut app);assert!(app.wolf_repair_scope());verify(&app,54,3);
        app.survival.mode=GameMode::Creative;
        app.use_right(true);verify(&app,62,2);
        app.use_right(true);verify(&app,64,1);
        app.use_right(true);verify(&app,64,1);
        app.survival.mode=GameMode::Survival;
        assert!(app.save_game(),"{}",app.error_message);
        open(&mut app);verify(&app,64,1);
        assert_eq!(save::load_game(&entry.save_path).unwrap().versao,save::SAVE_VERSION_WOLF_ARMOR);
        std::fs::remove_file(entry.dir.join(WORLD_MARKER)).unwrap();assert!(!app.wolf_repair_scope());
        println!("WOLF_REPAIR_APP_OK normal_off=1 standing_refused=1 wall_refused=1 survival_debit=1 creative_debits=2 full_no_debit=1 nondefault54=1 reopens=2 name_variant_collar_preserved=1 marker_refused=1 source_unchanged=1 native_v88=1");
    }

    #[cfg(feature="qa-wolf-health-care")]
    #[test]
    fn wolf_health_app_meat_last_unit_creative_and_native_reopen(){
        use crate::item::{ITEM_COOKED_BEEF,ITEM_COOKED_PORK,ITEM_COD};
        let root=std::env::temp_dir().join(format!("tc-wolf-health-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&root).unwrap();let _clean=Scratch(root.clone());
        std::fs::write(root.join(ROOT_MARKER),ROOT_MAGIC).unwrap();
        let entry=crate::shell::create_world_entry(&root.join("mundos"),"QA reparo armadura lobo",SEED,GameMode::Survival.name()).unwrap();
        assert_eq!(entry.slug,SLUG);std::fs::write(entry.dir.join(WORLD_MARKER),WORLD_MAGIC).unwrap();
        let mut world=World::new(SEED);let pos=Vec3::new(8.5,150.,8.5);let feet=Vec3::new(8.5,150.,11.);
        for x in 5..=11{for z in 5..=12{
            world.set_block_quiet(IVec3::new(x,149,z),STONE);
            for y in 150..=153{world.set_block_quiet(IVec3::new(x,y,z),AIR);}
        }}
        let r=ItemRegistry::new();let mut armor=ItemStack::new(&r,ITEM_WOLF_ARMOR,1);
        armor.durability=Some(46);armor.name=ItemName::new("Guardiao QA");
        let id=91012401;
        let record=WolfRecord{id,rng:9,pos,yaw:0.,health:10.,anger:0.,tamed:true,sitting:false,collar:DyeColor::Blue,variant:WolfVariant::Woods,armor:Some(armor)};
        assert!(world.set_wolf_records(&[record]));
        let mut player=SurvivalState::new();
        let mut steak=ItemStack::new(&r,ITEM_COOKED_BEEF,2);steak.name=ItemName::new("Carne QA");
        player.inventory.slots[0]=Some(steak);
        player.inventory.slots[1]=Some(ItemStack::new(&r,ITEM_COOKED_PORK,1));
        player.inventory.slots[2]=Some(ItemStack::new(&r,ITEM_COD,1));
        let camera=Player::new(feet);let d=pos+Vec3::new(0.,0.4,0.)-camera.eye();
        let ps=save::PlayerSave::new(feet,(-d.x).atan2(-d.z),d.y.atan2(d.x.hypot(d.z)),feet,player);
        save::save_game(&world,&ps,&HashMap::new(),&entry.save_path).unwrap();
        let original=std::fs::read(&entry.save_path).unwrap();
        let mut app=App::build(AudioEngine::silent_for_test);
        let open=|a:&mut App|{
            a.load_save_in_preview_scope(&entry.save_path,None).unwrap();a.current_world=Some(entry.clone());
            a.eco=None;a.screen=ShellScreen::Playing;a.grabbed=true;a.ui_open=false;
        };
        let verify=|a:&App,hp:f32,count:u8|{
            let m=a.mobs.iter().find(|m|m.id==id).unwrap();
            assert_eq!(m.health,hp);assert_eq!(m.wolf_armor(),Some(armor));assert!(!m.wolf_sitting());
            assert_eq!((m.wolf_collar(),m.wolf_variant()),(DyeColor::Blue,WolfVariant::Woods));
            let mut expected=steak;expected.count=count;
            assert_eq!(a.survival.inventory.slots[0],(count>0).then_some(expected));
            assert_eq!(a.survival.inventory.count_item(ITEM_COOKED_PORK),1);
            assert_eq!(a.survival.inventory.count_item(ITEM_COD),1);
        };
        open(&mut app);assert!(!app.wolf_repair_scope());app.use_right(true);verify(&app,10.,2);
        app.wolf_repair_test_root=Some(root.clone());assert!(app.wolf_repair_scope());
        app.use_right(true);verify(&app,26.,1);assert_eq!(std::fs::read(&entry.save_path).unwrap(),original);
        assert!(app.save_game(),"{}",app.error_message);open(&mut app);assert!(app.wolf_repair_scope());verify(&app,26.,1);
        app.use_right(true);verify(&app,28.,0);
        app.survival.inventory.selected=2;app.use_right(true);verify(&app,28.,0);
        app.survival.mode=GameMode::Creative;app.survival.inventory.selected=1;
        app.use_right(true);verify(&app,40.,0);app.use_right(true);verify(&app,40.,0);
        app.survival.mode=GameMode::Survival;
        assert!(app.save_game(),"{}",app.error_message);open(&mut app);verify(&app,40.,0);
        assert_eq!(save::load_game(&entry.save_path).unwrap().versao,save::SAVE_VERSION_WOLF_ARMOR);
        std::fs::remove_file(entry.dir.join(WORLD_MARKER)).unwrap();assert!(!app.wolf_repair_scope());
        println!("WOLF_HEALTH_APP_OK normal_off=1 standing=1 health10_26_28_40=1 last_unit2=1 creative_retains=1 fish_refused=1 full_no_debit=1 metadata=1 reopens=2 native_v88=1 marker_refused=1 source_unchanged=1");
    }

    #[cfg(feature="qa-wolf-armor-absorb")]
    #[test]
    fn wolf_armor_absorb_app_melee_break_and_reopen(){
        use crate::item::ITEM_IRON_SWORD;
        let root=std::env::temp_dir().join(format!("tc-wolf-absorb-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&root).unwrap();let _clean=Scratch(root.clone());
        std::fs::write(root.join(ROOT_MARKER),ROOT_MAGIC).unwrap();
        let entry=crate::shell::create_world_entry(&root.join("mundos"),"QA reparo armadura lobo",SEED,GameMode::Survival.name()).unwrap();
        assert_eq!(entry.slug,SLUG);std::fs::write(entry.dir.join(WORLD_MARKER),WORLD_MAGIC).unwrap();
        let mut world=World::new(SEED);let pos=Vec3::new(8.5,150.,8.5);let feet=Vec3::new(8.5,150.,11.);
        for x in 5..=11{for z in 5..=12{
            world.set_block_quiet(IVec3::new(x,149,z),STONE);
            for y in 150..=153{world.set_block_quiet(IVec3::new(x,y,z),AIR);}
        }}
        let r=ItemRegistry::new();let mut armor=ItemStack::new(&r,ITEM_WOLF_ARMOR,1);
        armor.durability=Some(3);armor.name=ItemName::new("Escudo QA");
        let id=91012401;let record=WolfRecord{id,rng:9,pos,yaw:0.,health:10.,anger:0.,tamed:true,sitting:true,
            collar:DyeColor::Blue,variant:WolfVariant::Woods,armor:Some(armor)};
        assert!(world.set_wolf_records(&[record]));
        let mut player=SurvivalState::new();let sword=ItemStack::new(&r,ITEM_IRON_SWORD,1);
        player.inventory.slots[1]=Some(sword);
        let camera=Player::new(feet);let d=pos+Vec3::new(0.,0.4,0.)-camera.eye();
        let ps=save::PlayerSave::new(feet,(-d.x).atan2(-d.z),d.y.atan2(d.x.hypot(d.z)),feet,player);
        save::save_game(&world,&ps,&HashMap::new(),&entry.save_path).unwrap();
        let original=std::fs::read(&entry.save_path).unwrap();
        let mut app=App::build(AudioEngine::silent_for_test);
        let open=|a:&mut App|{
            a.load_save_in_preview_scope(&entry.save_path,None).unwrap();a.current_world=Some(entry.clone());
            a.eco=None;a.screen=ShellScreen::Playing;a.grabbed=true;a.ui_open=false;a.attack_cooldown=0.;
        };
        let verify=|a:&App,hp:f32,left:Option<u16>|{
            let m=a.mobs.iter().find(|m|m.id==id).unwrap();assert_eq!(m.health,hp);
            assert_eq!(m.wolf_armor(),left.map(|d|{let mut s=armor;s.durability=Some(d);s}));
            assert_eq!((m.wolf_collar(),m.wolf_variant()),(DyeColor::Blue,WolfVariant::Woods));
        };
        open(&mut app);assert!(!app.wolf_repair_scope());assert!(app.attack_tick());verify(&app,9.,Some(3));
        assert_eq!(std::fs::read(&entry.save_path).unwrap(),original);
        open(&mut app);app.wolf_repair_test_root=Some(root.clone());assert!(app.wolf_repair_scope());
        #[cfg(feature="qa-camaras")]
        {
            // Unsupported specialized mace source remains fail-closed in this
            // signed melee slice rather than silently using plain damage.
            let mace=ItemStack::new(&app.items,crate::camara_desafio::MACA,1);
            app.survival.inventory.slots[3]=Some(mace);app.survival.inventory.selected=3;
            assert!(app.attack_tick());verify(&app,10.,Some(3));
            assert_eq!(app.survival.inventory.slots[3],Some(mace));assert_eq!(app.attack_cooldown,0.);
            app.survival.inventory.slots[3]=None;app.survival.inventory.selected=0;
            println!("WOLF_ARMOR_MIXED_MACE_REFUSED intact=1 debit0=1 cooldown0=1");
        }
        assert!(app.attack_tick());verify(&app,10.,Some(2));assert!(!app.mobs.iter().find(|m|m.id==id).unwrap().wolf_sitting());
        assert!(app.save_game(),"{}",app.error_message);open(&mut app);verify(&app,10.,Some(2));
        assert_eq!(save::load_game(&entry.save_path).unwrap().versao,save::SAVE_VERSION_WOLF_ARMOR);
        app.survival.inventory.selected=1;
        assert!(attack_damage(app.held_stack(),&app.items)>2.);
        assert!(app.attack_tick());verify(&app,10.,None);
        assert_eq!(app.survival.inventory.slots[1].unwrap().durability,sword.durability.map(|d|d-1));
        assert!(app.save_game(),"{}",app.error_message);open(&mut app);verify(&app,10.,None);
        app.survival.inventory.selected=0;assert!(app.attack_tick());verify(&app,9.,None);
        assert!(app.save_game(),"{}",app.error_message);open(&mut app);verify(&app,9.,None);
        assert!(save::load_game(&entry.save_path).unwrap().world.wolf_records()[0].armor.is_none());
        std::fs::remove_file(entry.dir.join(WORLD_MARKER)).unwrap();assert!(!app.wolf_repair_scope());
        println!("WOLF_ARMOR_ABSORB_APP_OK normal_off=1 hand3_2=1 hp10=2 final_break=1 overflow0=1 sword_wear=1 stands=1 unarmored_hp9=1 reopens=3 native_v88=1 metadata=1 marker_refused=1 source_unchanged=1");
    }
}
