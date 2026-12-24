//! Actual App storage/save/title/load in a disposable authenticated T root.
//! No runtime item mint, no new normal registration.
use super::*;
use crate::{item::{ArmorSlot,ItemComponents,ITEM_IRON_BOOTS,ITEM_FISHING_ROD},
    save::item_component_codec_qa::{self as codec,Key,Rows,Session},camara_desafio::PRESSAGIO};
use std::{fs,path::{Path,PathBuf},process::Command};
fn core(s:ItemStack)->ItemStack{ItemStack{components:ItemComponents::EMPTY,..s}}
fn tech_empty(t:&TechState)->bool{
    t.machines.is_empty()&&t.conduits.is_empty()&&t.kinetic.nodes.is_empty()
        &&t.digital.drives.is_empty()&&t.digital.interfaces.is_empty()&&t.digital.cpus.is_empty()
}
fn world_supported(w:&World)->bool{
    w.item_frames().is_empty()&&w.armor_stands().is_empty()&&w.campfire_records().is_empty()
        &&w.farm_records().is_empty()&&w.wolf_records().is_empty()&&w.villager_farm.is_none()
        &&w.villager_breed.is_none()&&w.dispensers.orphaned.is_empty()
        && {
            #[cfg(feature="experimental-jukebox")] {w.jukeboxes.occupied.is_empty()}
            #[cfg(not(feature="experimental-jukebox"))] {true}
        }
}
fn inactive_supported(d:&DimensionState)->bool{
    world_supported(&d.world)&&tech_empty(&d.tech)&&d.world.dispensers.inventories.is_empty()
        &&d.chests.is_empty()&&d.drops.is_empty()&&d.world.drop_records().is_empty()
        &&d.furnaces.is_empty()&&d.enchanting.is_empty()&&d.anvils.is_empty()&&d.brewing.is_empty()
        &&d.campfires.records().len()==0&&d.mobs.is_empty()&&d.endgame.projectiles.is_empty()
}
impl App{
    fn component_scene_preflight(&self)->bool{
        self.base_seed==codec::SEED&&self.world.seed==codec::SEED&&self.world.dimension==Dimension::Overworld
        &&!self.ui_open&&self.cursor_stack.is_none()&&self.craft_grid.cells.iter().all(Option::is_none)
        &&self.cpu_grid.iter().all(Option::is_none)&&self.trade_session.inputs.iter().all(Option::is_none)
        &&[self.smithing.template,self.smithing.base,self.smithing.addition].into_iter().all(|s|s.is_none())
        &&self.world.drop_records().iter().all(|d|d.stack.components.is_empty())
        &&self.survival.armor.iter().all(Option::is_none)&&self.survival.offhand().is_none()
        &&self.survival.ender_storage().is_none_or(|c|c.slots.iter().all(Option::is_none))
        &&!self.survival.hive_bundles.has_archive()&&self.shulker_session.is_none()
        &&self.city_profile.is_none()&&self.phantom_timing.is_none()&&self.advancement_session.is_none()
        &&self.eco.is_none()&&self.eco_texto.is_none()
        &&!self.bow_draw.is_drawing()&&!self.eating.is_active()&&self.drink.is_none()&&self.fishing.bobber().is_none()
        &&world_supported(&self.world)&&tech_empty(&self.tech)&&self.mobs.is_empty()
        &&self.endgame.projectiles.is_empty()&&self.furnaces.is_empty()&&self.enchanting.is_empty()
        &&self.anvils.is_empty()&&self.brewing.is_empty()&&self.campfires.records().len()==0
        &&self.inactive.iter().all(inactive_supported)
    }
    fn component_rows(&self)->Option<Rows>{
        if !self.component_scene_preflight(){return None;}
        let mut rows=Rows::new();
        let mut push=|key:Key,s:ItemStack|->Option<()>{
            if s.components.is_empty(){return Some(());}
            if ItemComponents::qa_restore(core(s),s.components.qa_bytes(),&self.items)!=Some(s){return None;}
            if rows.insert(key,s).is_some(){return None;}Some(())
        };
        for (i,s) in self.survival.inventory.slots.iter().enumerate(){if let Some(s)=s{push(Key::Inventory(i as u16),*s)?;}}
        let dim=self.world.dimension.id();
        for (&p,c) in &self.chests{for (i,s) in c.slots.iter().enumerate(){if let Some(s)=s{
            push(Key::Chest{dim,pos:[p.x,p.y,p.z],slot:i as u8},*s)?;
        }}}
        for (i,d) in self.drops.iter().enumerate(){push(Key::Drop{dim,row:u16::try_from(i).ok()?},d.stack)?;}
        for (&p,c) in &self.world.dispensers.inventories{for (i,s) in c.slots.iter().enumerate(){if let Some(s)=s{
            push(Key::Machine{dim,pos:[p.x,p.y,p.z],slot:i as u8},*s)?;
        }}}
        (rows.len()<=1024).then_some(rows)
    }
    fn component_live_slot(&mut self,key:Key)->Option<&mut ItemStack>{
        let dim=self.world.dimension.id();
        match key{
            Key::Inventory(i)=>self.survival.inventory.slots.get_mut(i as usize)?.as_mut(),
            Key::Chest{dim:d,pos:[x,y,z],slot}if d==dim=>self.chests.get_mut(&IVec3::new(x,y,z))?.slots.get_mut(slot as usize)?.as_mut(),
            Key::Drop{dim:d,row}if d==dim=>Some(&mut self.drops.get_mut(row as usize)?.stack),
            Key::Machine{dim:d,pos:[x,y,z],slot}if d==dim=>self.world.dispensers.inventories.get_mut(&IVec3::new(x,y,z))?.slots.get_mut(slot as usize)?.as_mut(),
            _=>None,
        }
    }
    pub(super) fn save_typed_component_scene(&mut self)->bool{
        let Some(path)=self.current_world.as_ref().map(|e|e.save_path.clone())else{return false;};
        let Some(session)=Session::authorize(&path)else{return false;};
        let Some(rows)=self.component_rows()else{return false;};
        // No world clone. The main thread owns all four storage maps while
        // running the original App save. No simulation/update is invoked.
        // Check every path before first mutation; restore after any early
        // Result-based return from the original save body.
        for (&key,&s) in &rows{if self.component_live_slot(key).copied()!=Some(s){return false;}}
        for (&key,&s) in &rows{*self.component_live_slot(key).expect("preflight stable")=core(s);}
        let saved=self.save_game_native(None,Some((&session,&rows)));
        for (&key,&s) in &rows{
            let live=self.component_live_slot(key).expect("save must not transfer supported slots");
            assert_eq!(*live,core(s),"save must not modify projected stack");
            *live=s;
        }
        saved
    }
}

const CHILD:&str="TC_COMPONENT_CODEC_CHILD";
fn make_entry(root:&Path)->WorldEntry{
    let dir=root.join("mundos").join(codec::SLUG);
    WorldEntry{name:"Component QA".into(),slug:codec::SLUG.into(),save_path:dir.join(crate::shell::WORLD_SAVE_FILE),
        dir,seed:Some(codec::SEED),mode:None,size_bytes:0,modified_unix:None}
}
#[test]
#[ignore="must run in isolated authenticated process"]
fn component_codec_child(){
    let Ok(mode)=std::env::var(CHILD)else{return;};
    let selection=crate::launch_root::select_process();
    let root=std::env::current_dir().unwrap().canonicalize().unwrap();
    let entry=make_entry(&root);
    let path=entry.save_path.clone();
    let old=fs::read(&path).unwrap();
    if mode=="normal"{
        // Astra dual test executable itself cannot launch normally.
        assert!(matches!(selection,Err(crate::launch_root::Error::Flags)));
        assert!(Session::authorize(&path).is_none());
        let mut app=App::build(AudioEngine::silent_for_test);
        assert!(!Session::is_file(&path));
        assert!(app.load_save_from(&path).is_err()); // private envelope
        assert_eq!(fs::read(&path).unwrap(),old);
        println!("ITEM_COMPONENT_CODEC_NORMAL_REFUSED");return;
    }
    let binding=selection.unwrap();
    crate::launch_root::install_process_binding(&binding).unwrap();
    assert_eq!(binding.mode(),"T");
    let mut app=App::build(AudioEngine::silent_for_test);
    app.world=World::new(codec::SEED);app.base_seed=codec::SEED;app.inactive.clear();
    app.player=Player::new(Vec3::new(8.5,81.,10.5));app.spawn=app.player.pos;
    app.horses=crate::horse::HorseFleet::new(codec::SEED);app.cod=Default::default();
    app.survival=SurvivalState::new();app.mobs.clear();app.current_world=Some(entry.clone());
    app.screen=ShellScreen::Playing;app.eco=None;app.eco_texto=None;
    let p=IVec3::new(8,81,8);let m=IVec3::new(10,81,8);
    app.world.set_block_quiet(p,crate::storage::chest_block(crate::storage::ChestPose{facing:ChestFacing::North,half:crate::storage::ChestHalf::Single}));
    app.world.set_block_quiet(p+IVec3::new(0,1,0),crate::block::AIR);
    app.world.set_block_quiet(m,crate::dispenser::block(crate::dispenser::State{kind:crate::dispenser::Kind::Dropper,facing:0,triggered:false}));
    let raw=ItemStack::new(&app.items,PRESSAGIO,6);
    let mut rod=ItemStack::new(&app.items,ITEM_FISHING_ROD,1);
    rod.durability=Some(45);rod.name=crate::item::ItemName::new("QA vara");
    rod.enchants.set(crate::enchant::Enchantment::Unbreaking,2);
    let mut boots=ItemStack::new(&app.items,ITEM_IRON_BOOTS,1);
    boots.durability=Some(77);boots.name=crate::item::ItemName::new("QA botas");
    boots.enchants.set(crate::enchant::Enchantment::Protection,2);
    let a=ItemComponents::attach(raw,3,0,0,&app.items).unwrap();
    let b=ItemComponents::attach(raw,3,4,0,&app.items).unwrap();
    let c=ItemComponents::attach(rod,2,3,1,&app.items).unwrap();
    let d=ItemComponents::attach(boots,1,4,0,&app.items).unwrap();
    app.survival.inventory.slots[0]=Some(a);app.survival.inventory.slots[1]=Some(a);
    app.chests.entry(p).or_default().slots[0]=Some(b);
    app.world.dispensers.inventories.entry(m).or_default().slots[0]=Some(c);
    app.drops.push(DroppedItem::new(d,Vec3::new(8.5,82.,10.5),Vec3::ZERO));
    let rows=app.component_rows().expect("restricted scene preflight");assert_eq!(rows.len(),5);
    // Unsupported carrier refusal before any write. Exact live value and old file retained.
    app.survival.armor[ArmorSlot::Boots as usize]=Some(d);
    assert!(!app.save_game());assert_eq!(app.survival.armor[ArmorSlot::Boots as usize],Some(d));
    assert_eq!(fs::read(&path).unwrap(),old);
    app.survival.armor[ArmorSlot::Boots as usize]=None;
    let marker=entry.dir.join("qa-item-components.txt");
    fs::write(&marker,b"wrong marker").unwrap();
    assert!(!app.save_game());assert_eq!(fs::read(&path).unwrap(),old);
    fs::write(&marker,codec::SCENE_MARKER).unwrap();
    app.save_and_title();assert_eq!(app.screen,ShellScreen::Title,"{}",app.error_message);
    assert_eq!(app.component_rows().unwrap(),rows);
    let first=fs::read(&path).unwrap();assert_ne!(first,old);
    assert!(save::game_from_bytes(&first).is_err());
    let (inner,game)=codec::decode(&first,&app.items).unwrap();
    assert_eq!(codec::negative_matrix(&first,&app.items),5);
    assert!(save::game_from_bytes(&inner).is_ok());assert_eq!(game.player.unwrap().survival.inventory.slots[0],Some(a));
    // Corrupt exact file rejected by real loader without touching source.
    let mut bad=first.clone();bad[8]^=1;fs::write(&path,&bad).unwrap();
    assert!(app.load_save_from(&path).is_err());assert_eq!(fs::read(&path).unwrap(),bad);
    fs::write(&path,&first).unwrap();
    let mut reopened=App::build(AudioEngine::silent_for_test);
    reopened.refresh_worlds();
    let shown=reopened.worlds.iter().find(|e|e.slug==codec::SLUG).expect("visible in real worlds list").clone();
    reopened.start_loading("Abrir QA",PendingAction::Open(shown));
    for _ in 0..5{reopened.shell_after_draw();}
    assert_eq!(reopened.screen,ShellScreen::Playing,"{}",reopened.error_message);
    reopened.eco=None;reopened.eco_texto=None;
    assert_eq!(reopened.component_rows().unwrap(),rows);
    reopened.screen=ShellScreen::Playing;
    reopened.save_and_title();assert_eq!(reopened.screen,ShellScreen::Title,"{}",reopened.error_message);
    let second=fs::read(&path).unwrap();let (inner2,_)=codec::decode(&second,&reopened.items).unwrap();
    // Native bytes can include time/discovery updates across real App reopen.
    // Each native inner is exact, legacy decodable and bound to its own rows.
    assert!(save::game_from_bytes(&inner2).is_ok());assert!(save::game_from_bytes(&second).is_err());
    let shown=reopened.worlds.iter().find(|e|e.slug==codec::SLUG).expect("visible on second title").clone();
    reopened.start_loading("Reabrir QA",PendingAction::Open(shown));
    for _ in 0..5{reopened.shell_after_draw();}
    assert_eq!(reopened.screen,ShellScreen::Playing,"{}",reopened.error_message);reopened.eco=None;
    assert_eq!(reopened.component_rows().unwrap(),rows);
    println!("ITEM_COMPONENT_CODEC_APP_OK inventory=2 chest=1 dpt1=1 drop=1 save_title=2 menu_reopen=2 old_reader_refused=2 corrupt_refused=1 forged_crc=5 unsupported_refused=1 wrong_marker=1 live_restored=1 no_world_clone=1");
}
fn run_child(exe:&Path,root:&Path,jar:&Path,mode:&str)->String{
    let mut cmd=Command::new(exe);
    cmd.current_dir(root).args(["--exact","render::item_components_codec_qa::component_codec_child","--ignored","--nocapture","--test-threads=1"]);
    for (k,_) in std::env::vars_os(){if k.to_string_lossy().starts_with("TECHCRAFT_"){cmd.env_remove(k);}}
    cmd.env(CHILD,mode).env("TECHCRAFT_UPDATE_URL","off");
    if mode=="T"{
        cmd.env(crate::launch_root::MODE_ENV,"T").env(crate::launch_root::ROOT_ENV,root)
            .env("TECHCRAFT_QA_END_NATIVO_ROOT",root).env("TECHCRAFT_QA_PHANTOM_ROOT",root)
            .env("TECHCRAFT_QA_PHANTOM_TIMING","1").env("TECHCRAFT_QA_PHANTOM_NATURAL","1")
            .env("TECHCRAFT_QA_ICONES","1").env("TECHCRAFT_JAVA_REF",jar);
    }
    let out=cmd.output().unwrap();let log=String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(out.status.success(),"{log}\n{}",String::from_utf8_lossy(&out.stderr));log
}
#[test]
fn component_codec_authenticated_app(){
    let package=std::env::temp_dir().join(format!("tc-component-codec-{}",std::process::id()));fs::create_dir(&package).unwrap();
    struct Guard(PathBuf);impl Drop for Guard{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
    let _guard=Guard(package.clone());let package=package.canonicalize().unwrap();
    let root=package.join("qa-end-nativo");let entry=make_entry(&root);fs::create_dir_all(&entry.dir).unwrap();
    let exe=package.join("component-qa-probe.exe");fs::copy(std::env::current_exe().unwrap(),&exe).unwrap();
    let hash=crate::updater::sha256_hex(&fs::read(&exe).unwrap());
    let source="1111111111111111111111111111111111111111";
    let normal="2222222222222222222222222222222222222222222222222222222222222222";
    fs::write(package.join("previa-manifesto.json"),format!("{{\"tipo\":\"previa-geral-27\",\"fonte\":\"{source}\",\"sha256\":\"{normal}\",\"sha256_qa\":\"{hash}\"}}")).unwrap();
    fs::write(root.join("techcraft-geral-root.txt"),format!("TECHCRAFT GERAL ROOT 1\nmode=T\ntipo=previa-geral-27\nsource={source}\nexe_sha256={hash}\nrelative=qa-end-nativo")).unwrap();
    fs::write(root.join("atualizador.txt"),b"off\n").unwrap();
    fs::write(root.join("qa-astra-root.txt"),b"TECHCRAFT QA ASTRA ROOT 1\n").unwrap();
    fs::write(root.join("qa-end-procedural.txt"),b"TECHCRAFT QA END PROCEDURAL 1\n").unwrap();
    for slug in ["qa-camara-da-patina","qa-cidade-do-silencio","qa-end-procedural"]{
        let dir=root.join("mundos").join(slug);fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("meta.cfg"),b"synthetic launch identity only\n").unwrap();
        fs::write(dir.join("mundo.dvxl"),b"synthetic launch identity only\n").unwrap();
    }
    fs::write(entry.dir.join("qa-item-components.txt"),codec::SCENE_MARKER).unwrap();
    let p=Vec3::new(8.,80.,8.);
    let player=save::PlayerSave::new(p,0.,0.,p,SurvivalState::new());
    let native=save::game_to_bytes(&World::new(codec::SEED),Some(&player),&HashMap::new());
    assert!(save::game_from_bytes(&native).is_ok());
    fs::write(&entry.save_path,&native).unwrap();
    let jar=package.join("synthetic-launch-identity.jar");fs::write(&jar,b"QA identity only; no assets").unwrap();
    let log=run_child(&exe,&root,&jar,"T");println!("{log}");
    assert!(log.contains("ITEM_COMPONENT_CODEC_APP_OK"));
    let after=fs::read(&entry.save_path).unwrap();
    // Same executable may start normally with no T binding, but cannot load private data.
    let normal=run_child(&exe,&root,&jar,"normal");assert!(normal.contains("ITEM_COMPONENT_CODEC_NORMAL_REFUSED"));
    assert_eq!(fs::read(&entry.save_path).unwrap(),after);
    println!("ITEM_COMPONENT_CODEC_AUTH_QA_OK actual_T=1 normal_refused=1 old_file_untouched=1");
}
