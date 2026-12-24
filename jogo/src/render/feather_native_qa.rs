//! Native V120 persistence fixture for the signed App. No normal GUI route.
use super::*;
use crate::{save::feather_profile::{self as native,Claims,Locator,Scope},
    feather_falling_core::{Identity,Profile},damage_window::DamageWindow,
    pearl_kinematics::{apply_fall_damage_qa,FallDamage}};
pub(super) struct Session{pub profile:Profile,pub claims:Claims,scope:Scope,window:DamageWindow}
impl Session{
    pub(super) fn persist(&self,path:&Path,bytes:Vec<u8>)->Result<(),String>{
        if !self.scope.matches(path){return Err("Identidade QA: mundo diferente".into());}
        native::write(&self.scope,&self.profile,bytes,&self.claims).map_err(|e|e.to_string())
    }
}
impl App{
    pub(super) fn open_feather_native_test(&self,path:&Path)->Result<Option<(Session,save::SaveGame)>,String>{
        let Some((root,source))=self.feather_native_test_root.as_ref()else{return Ok(None);};
        let scope=Scope::test_root(root,path).ok_or("Bancada Passos leves sem assinatura")?;
        let profile=crate::vanilla_data::qa_feather_profile_from_local(source).ok_or("Dados locais Feather Falling invalidos")?;
        let native::Loaded{game,claims,..}=native::load(&scope,&profile).map_err(|e|e.to_string())?;
        Ok(Some((Session{scope,profile,claims,window:DamageWindow::default()},game)))
    }
    fn feather_native_move(&mut self,from:Locator,to:Locator)->bool{
        let Some(session)=self.feather_native.as_mut()else{return false;};
        session.claims.move_to_empty(from,to,&session.profile,&mut self.survival)
    }
    fn feather_native_fall(&mut self,raw:f32)->Option<FallDamage>{
        let session=self.feather_native.as_mut()?;
        if !session.profile.fall_source_eligible("minecraft:fall")||!session.claims.valid(&session.profile,&self.survival){return None;}
        let level=session.claims.get(Locator::Feet).and_then(|id|id.feather).map_or(0,|v|v.get());
        apply_fall_damage_qa(&mut self.survival,&mut session.window,raw,level)
    }
}
#[test]
fn feather_v120_real_app_reopen_save_and_refuse_carriers(){
    use crate::{block::{GOLD_BLOCK,EMERALD_BLOCK,DIAMOND_BLOCK},chunk::Chunk,
        item::{ITEM_IRON_BOOTS,ITEM_ENCHANTED_BOOK,ItemName},enchant::Enchantment,
        feather_falling_core::Level,save::PlayerSave};
    let root=std::env::temp_dir().join(format!("tc-v120-real-app-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&root).unwrap();
    struct Clean(std::path::PathBuf);impl Drop for Clean{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}let _clean=Clean(root.clone());
    let local=root.join("local");std::fs::create_dir(&local).unwrap();
    for (name,text) in crate::feather_falling_core::synthetic_files(){let p=local.join(name);std::fs::create_dir_all(p.parent().unwrap()).unwrap();std::fs::write(p,text).unwrap();}
    let profile=crate::vanilla_data::qa_feather_profile_from_local(&local).unwrap();
    let entry=crate::shell::create_world_entry(&root.join("mundos"),"QA passos leves",native::SEED,GameMode::Survival.name()).unwrap();
    let mut w=World::new(native::SEED);w.insert_chunk(Chunk::new(ChunkPos::new(0,0)));
    for(p,b)in [(IVec3::new(3,149,3),GOLD_BLOCK),(IVec3::new(4,149,3),EMERALD_BLOCK),(IVec3::new(5,149,3),DIAMOND_BLOCK)]{w.set_block_quiet(p,b);}
    let reg=ItemRegistry::new();let mut boots=ItemStack::new(&reg,ITEM_IRON_BOOTS,1);boots.name=ItemName::new("Bota dupla");boots.durability=Some(70);boots.enchants.set(Enchantment::Protection,4);
    let book=ItemStack::new(&reg,ITEM_ENCHANTED_BOOK,1);
    let mut s=SurvivalState::new();s.inventory.slots.fill(None);s.armor.fill(None);s.inventory.slots[0]=Some(boots);s.inventory.slots[1]=Some(boots);s.inventory.slots[2]=Some(book);
    let p=Vec3::new(8.5,150.,8.5);let player=PlayerSave::new(p,0.,0.,p,s.clone());
    save::save_game(&w,&player,&HashMap::new(),&entry.save_path).unwrap();let legacy=std::fs::read(&entry.save_path).unwrap();
    let mut claims=Claims::default();let id=|stack,level|Identity{stack,feather:Level::new(level)};
    let (l0,l1,l2)=(Locator::Inventory(0),Locator::Inventory(1),Locator::Inventory(2));
    assert!(claims.insert(l0,id(boots,1),&profile,&s));assert!(claims.insert(l1,id(boots,4),&profile,&s));assert!(claims.insert(l2,id(book,3),&profile,&s));
    std::fs::write(root.join("qa-feather-root.txt"),b"TECHCRAFT QA FEATHER ROOT 1\n").unwrap();
    std::fs::write(entry.dir.join("qa-feather-world.txt"),b"TECHCRAFT QA FEATHER WORLD 1\n").unwrap();
    let scope=Scope::test_root(&root,&entry.save_path).unwrap();native::write(&scope,&profile,legacy.clone(),&claims).unwrap();
    let input=std::fs::read(&entry.save_path).unwrap();
    let mut normal=App::build(AudioEngine::silent_for_test);
    assert!(normal.load_save_in_preview_scope(&entry.save_path,None).is_err());assert!(normal.feather_native.is_none());drop(normal);
    let open=||{
        let mut app=App::build(AudioEngine::silent_for_test);app.feather_native_test_root=Some((root.clone(),local.clone()));
        app.load_save_in_preview_scope(&entry.save_path,None).unwrap();app.current_world=Some(entry.clone());app.eco=None;app.screen=ShellScreen::Playing;app
    };
    let mut app=open();assert_eq!(app.feather_native.as_ref().unwrap().claims,claims);
    app.survival.inventory.selected=1;let before=app.drops.len();app.drop_key();assert_eq!(app.drops.len(),before);assert_eq!(app.survival.inventory.slots[1],Some(boots));
    app.open_ui(2,2);assert!(!app.ui_open);app.use_right(true);assert_eq!(app.survival.inventory.slots[1],Some(boots));app.swap_secondary();assert_eq!(app.survival.inventory.slots[1],Some(boots));assert!(!app.pick_look_block());assert!(!app.attack_tick());
    assert!(!app.feather_native_move(l2,Locator::Feet));assert!(!app.feather_native_move(l0,l1));
    assert!(app.feather_native_move(l1,Locator::Feet));assert_eq!(app.survival.armor[3],Some(boots));
    let damage=app.feather_native_fall(5.).unwrap();assert!((damage.health_lost-1.8).abs()<1e-5);assert_eq!(app.survival.armor[3],Some(boots));
    assert!(app.save_game(),"{}",app.error_message);let first=std::fs::read(&entry.save_path).unwrap();assert_ne!(first,input);drop(app);
    let mut app=open();assert_eq!(app.feather_native.as_ref().unwrap().claims.get(l0),Some(id(boots,1)));
    assert_eq!(app.feather_native.as_ref().unwrap().claims.get(Locator::Feet),Some(id(boots,4)));
    assert_eq!(app.feather_native.as_ref().unwrap().claims.get(l2),Some(id(book,3)));
    assert!(app.feather_native_move(Locator::Feet,l1));assert!(app.survival.armor[3].is_none());
    assert!(app.save_game(),"{}",app.error_message);let second=std::fs::read(&entry.save_path).unwrap();assert_ne!(first,second);drop(app);
    let mut app=open();assert_eq!(app.feather_native.as_ref().unwrap().claims,claims);
    assert_eq!(app.survival.inventory.slots[0],Some(boots));assert_eq!(app.survival.inventory.slots[1],Some(boots));assert_eq!(app.survival.inventory.slots[2],Some(book));
    // A mutation outside the supported transfer gate must fail closed.
    app.survival.inventory.slots[1]=None;
    assert!(!app.save_game());assert_eq!(std::fs::read(&entry.save_path).unwrap(),second);
    assert_eq!(std::fs::read(save::version_backup_path(&entry.save_path,save::save_version_of(&legacy).unwrap())).unwrap(),legacy);
    for(name,text)in crate::feather_falling_core::synthetic_files(){assert_eq!(std::fs::read_to_string(local.join(name)).unwrap(),text);}
    println!("FEATHER_V120_APP_OK ordinary_refused=1 app_save=2 app_reopen=2 equal_stacks=2 book=1 moves=2 blocked_ui_drop_use_swap_pick_attack=6 loss_refused=1 original_backup=1 source_unchanged=1 damage18=1");
}
