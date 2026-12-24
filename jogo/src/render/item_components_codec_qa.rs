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
    fn component_armor_supported(&self)->bool{
        #[cfg(not(feature="qa-feather-component-app"))]
        {self.survival.armor.iter().all(Option::is_none)}
        #[cfg(feature="qa-feather-component-app")]
        {self.survival.armor.iter().enumerate().all(|(i,s)|s.is_none_or(|s|{
            if self.items.get(s.item).and_then(|d|d.armor).is_none_or(|a|a.slot as usize!=i){return false;}
            if s.components.is_empty(){return crate::item::persistable_stack(s,&self.items);}
            i==ArmorSlot::Boots as usize&&s.components.qa_bytes()[0]==1
                &&ItemComponents::qa_restore(core(s),s.components.qa_bytes(),&self.items)==Some(s)
        }))}
    }
    fn component_scene_preflight(&self)->bool{
        self.base_seed==codec::SEED&&self.world.seed==codec::SEED&&self.world.dimension==Dimension::Overworld
        &&!self.ui_open&&self.cursor_stack.is_none()&&self.craft_grid.cells.iter().all(Option::is_none)
        &&self.cpu_grid.iter().all(Option::is_none)&&self.trade_session.inputs.iter().all(Option::is_none)
        &&[self.smithing.template,self.smithing.base,self.smithing.addition].into_iter().all(|s|s.is_none())
        &&self.world.drop_records().iter().all(|d|d.stack.components.is_empty())
        &&self.component_armor_supported()&&self.survival.offhand().is_none()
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
        #[cfg(feature="qa-feather-component-app")]
        if let Some(s)=self.survival.armor[ArmorSlot::Boots as usize]{push(Key::Equipment{slot:ArmorSlot::Boots as u8},s)?;}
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
            #[cfg(feature="qa-feather-component-app")]
            Key::Equipment{slot}if slot==ArmorSlot::Boots as u8=>self.survival.armor.get_mut(slot as usize)?.as_mut(),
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
    app.survival.armor[ArmorSlot::Helmet as usize]=Some(d);
    assert!(!app.save_game());assert_eq!(app.survival.armor[ArmorSlot::Helmet as usize],Some(d));
    assert_eq!(fs::read(&path).unwrap(),old);
    app.survival.armor[ArmorSlot::Helmet as usize]=None;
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
    let filter=match mode{
        "T-feather"=>"render::item_components_codec_qa::feather_component_child",
        "T-rod"=>"render::rod_component_app_qa::rod_component_child",
        _=>"render::item_components_codec_qa::component_codec_child",
    };
    cmd.current_dir(root).args(["--exact",filter,"--ignored","--nocapture","--test-threads=1"]);
    for (k,_) in std::env::vars_os(){if k.to_string_lossy().starts_with("TECHCRAFT_"){cmd.env_remove(k);}}
    cmd.env(CHILD,mode).env("TECHCRAFT_UPDATE_URL","off");
    if mode=="T"||mode=="T-feather"||mode=="T-rod"{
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
    #[cfg(feature="qa-rod-component-app")]
    {
        fs::write(&entry.save_path,&native).unwrap();
        let rod=run_child(&exe,&root,&jar,"T-rod");println!("{rod}");
        assert!(rod.contains("ROD_COMPONENT_APP_QA_OK"));
    }
    #[cfg(feature="qa-feather-component-app")]
    {
        // Fresh process and new raw disposable snapshot; no rod/Omen state
        // from the separate storage proof enters the equipped consumer.
        fs::write(&entry.save_path,&native).unwrap();
        let feather=run_child(&exe,&root,&jar,"T-feather");println!("{feather}");
        assert!(feather.contains("FEATHER_COMPONENT_APP_QA_OK"));
    }
}

#[cfg(feature="qa-feather-component-app")]
mod equipped{
    use super::*;
    use crate::{enchant::Enchantment, item::{ITEM_IRON_HELMET,ITEM_IRON_CHESTPLATE,ITEM_IRON_LEGGINGS},
        render::feather_component_app_qa::Source};
    fn center((l,b,r,t):crate::hud::Rect)->(f32,f32){((l+r)*0.5,(b+t)*0.5)}
    pub(super) fn fixture(root:&Path,level:u8,prot:u8)->(App,ItemStack){
        let mut app=App::build(AudioEngine::silent_for_test);
        app.world=World::new(codec::SEED);app.base_seed=codec::SEED;app.inactive.clear();
        app.world.insert_chunk(crate::chunk::Chunk::new(ChunkPos::new(0,0)));
        app.world.set_block_quiet(IVec3::new(2,160,2),crate::block::STONE);
        for y in 160..166 {for z in 1..5{app.world.set_block_quiet(IVec3::new(8,y,z),crate::block::STONE);}}
        app.player=Player::new(Vec3::new(2.5,161.,2.5));app.spawn=app.player.pos;
        app.horses=crate::horse::HorseFleet::new(codec::SEED);app.cod=Default::default();
        app.survival=SurvivalState::new();app.survival.mode=GameMode::Survival;
        // Below natural regeneration threshold; do not mask damage deltas
        // with saturation healing during the ten real update ticks.
        app.survival.hunger=17.;app.survival.saturation=0.;
        app.mobs.clear();app.current_world=Some(make_entry(root));app.screen=ShellScreen::Playing;app.grabbed=true;
        app.eco=None;app.eco_texto=None;app.keys.clear();
        for (i,id) in [ITEM_IRON_HELMET,ITEM_IRON_CHESTPLATE,ITEM_IRON_LEGGINGS].into_iter().enumerate(){
            let mut s=ItemStack::new(&app.items,id,1);s.enchants.set(Enchantment::Protection,prot);
            app.survival.armor[i]=Some(s);
        }
        let mut core=ItemStack::new(&app.items,ITEM_IRON_BOOTS,1);
        core.name=crate::item::ItemName::new("QA Queda Suave");core.durability=Some(77);
        core.enchants.set(Enchantment::Protection,prot);core.enchants.set(Enchantment::Unbreaking,2);
        let boot=ItemComponents::attach(core,1,level,0,&app.items).unwrap();
        app.survival.inventory.slots[0]=Some(boot);(app,boot)
    }
    pub(super) fn equip(app:&mut App,boot:ItemStack){
        app.open_ui(2,2);let layout=crate::hud::java_inventory_layout(1280,720);
        app.mouse_ndc=center(layout.inventory[0]);app.personal_inventory_click(&layout,false);
        assert_eq!(app.cursor_stack,Some(boot));
        let old_helmet=app.survival.armor[0];
        app.mouse_ndc=center(layout.equipment.unwrap()[0]);app.personal_inventory_click(&layout,false);
        assert_eq!(app.cursor_stack,Some(boot));assert_eq!(app.survival.armor[0],old_helmet);
        app.mouse_ndc=center(layout.equipment.unwrap()[3]);app.personal_inventory_click(&layout,false);
        assert!(app.cursor_stack.is_none());assert_eq!(app.survival.armor[3],Some(boot));
        assert!(app.survival.inventory.slots[0].is_none());app.close_ui();
    }
    pub(super) fn unequip(app:&mut App,boot:ItemStack){
        app.open_ui(2,2);let layout=crate::hud::java_inventory_layout(1280,720);
        app.mouse_ndc=center(layout.equipment.unwrap()[3]);app.personal_inventory_click(&layout,false);
        assert_eq!(app.cursor_stack,Some(boot));assert!(app.survival.armor[3].is_none());
        app.mouse_ndc=center(layout.inventory[0]);app.personal_inventory_click(&layout,false);
        assert!(app.cursor_stack.is_none());assert_eq!(app.survival.inventory.slots[0],Some(boot));
        app.close_ui();
    }
    pub(super) fn roundtrip(mut app:App,boot:ItemStack,equipped:bool)->App{
        let path=app.current_world.as_ref().unwrap().save_path.clone();
        let armor=app.survival.armor;
        app.save_and_title();assert_eq!(app.screen,ShellScreen::Title,"{}",app.error_message);
        let bytes=fs::read(&path).unwrap();assert!(save::game_from_bytes(&bytes).is_err());
        let (native,_)=codec::decode(&bytes,&app.items).unwrap();
        let old_reader=save::game_from_bytes(&native).unwrap().player.unwrap().survival;
        assert_eq!(old_reader.armor,armor.map(|s|s.map(core)));
        if !equipped{assert_eq!(old_reader.inventory.slots[0],Some(core(boot)));}
        let mut reopen=App::build(AudioEngine::silent_for_test);reopen.refresh_worlds();
        let shown=reopen.worlds.iter().find(|e|e.slug==codec::SLUG).unwrap().clone();
        reopen.start_loading("Abrir Feather QA",PendingAction::Open(shown));
        for _ in 0..5{reopen.shell_after_draw();}
        assert_eq!(reopen.screen,ShellScreen::Playing,"{}",reopen.error_message);
        reopen.eco=None;reopen.eco_texto=None;
        assert_eq!(reopen.survival.armor,armor);assert!(reopen.feather_component_runtime.outcomes.is_empty());
        if equipped{assert_eq!(reopen.survival.armor[3],Some(boot));assert!(reopen.survival.inventory.slots[0].is_none());}
        else{assert!(reopen.survival.armor[3].is_none());assert_eq!(reopen.survival.inventory.slots[0],Some(boot));}
        reopen
    }
    pub(super) fn land(app:&mut App){
        app.player=Player::new(Vec3::new(2.5,161.2,2.5));app.player.vel.y=-6.;
        app.was_on_ground=false;app.fall_peak_y=169.;app.update(0.05);assert!(app.player.on_ground);
    }
    pub(super) fn pearl(app:&mut App){
        app.player=Player::new(Vec3::new(2.5,161.,2.5));app.player.yaw=-std::f32::consts::FRAC_PI_2;
        app.survival.inventory.slots[0]=Some(ItemStack::new(&app.items,ITEM_ENDER_PEARL,2));app.survival.inventory.selected=0;
        app.use_right(true);assert_eq!(app.survival.inventory.count_item(ITEM_ENDER_PEARL),1);
        assert_eq!(app.endgame.projectiles.len(),1);
        for _ in 0..15{if app.endgame.projectiles.is_empty(){break;}app.tick_projectiles(0.05,false);}
        assert!(app.endgame.projectiles.is_empty());assert!(app.player.pos.x>4.&&app.player.pos.x<9.);
        app.tick_projectiles(0.1,false);assert_eq!(app.survival.inventory.count_item(ITEM_ENDER_PEARL),1);
    }
    pub(super) fn wait_half(app:&mut App){
        app.player=Player::new(Vec3::new(2.5,161.,2.5));app.player.on_ground=true;
        app.was_on_ground=true;app.fall_peak_y=161.;
        for _ in 0..10{app.update(0.05);}
    }
    pub(super) fn near(a:f32,b:f32){assert!((a-b).abs()<1e-4,"{a} != {b}");}
    pub(super) fn level_case(root:&Path,level:u8){
        let (mut app,boot)=fixture(root,level,1);equip(&mut app,boot);
        let path=app.current_world.as_ref().unwrap().save_path.clone();let before=fs::read(&path).unwrap();
        let helmet=app.survival.armor[0];app.survival.armor[0]=Some(boot);
        assert!(!app.save_game());assert_eq!(app.survival.armor[0],Some(boot));assert_eq!(fs::read(&path).unwrap(),before);
        app.survival.armor[0]=helmet;
        app.survival.armor[3]=helmet;assert!(!app.save_game());assert_eq!(app.survival.armor[3],helmet);
        assert_eq!(fs::read(&path).unwrap(),before);app.survival.armor[3]=Some(boot);
        app=roundtrip(app,boot,true);
        assert_eq!(codec::negative_equipment(&fs::read(&path).unwrap(),&app.items),2);
        // Exact unequip and inventory save, then equip via UI again.
        unequip(&mut app,boot);app=roundtrip(app,boot,false);equip(&mut app,boot);
        let armor=app.survival.armor;
        land(&mut app);let outcome=app.feather_component_runtime.outcomes[0];
        assert_eq!((outcome.source,outcome.raw,outcome.admitted),(Source::Landing,5.,5.));
        let reduced=5.*(1.-f32::from(4+3*level)/25.);
        near(outcome.reduced,reduced);near(outcome.health,reduced);near(app.survival.health,20.-reduced);
        assert_eq!(app.survival.armor,armor);
        pearl(&mut app);assert_eq!(app.feather_component_runtime.refused,1);
        assert_eq!(app.feather_component_runtime.outcomes.len(),1);near(app.survival.health,20.-reduced);
        wait_half(&mut app);
        pearl(&mut app);let outcome=app.feather_component_runtime.outcomes[1];
        assert_eq!((outcome.source,outcome.raw,outcome.admitted),(Source::Pearl,5.,5.));
        near(outcome.reduced,reduced);near(outcome.health,reduced);near(app.survival.health,20.-2.*reduced);
        assert_eq!(app.survival.armor,armor);
    }
    pub(super) fn cap_case(root:&Path){
        let (mut app,boot)=fixture(root,4,4);equip(&mut app,boot);
        app.survival.effects.apply(EffectKind::Resistance,0,100.);
        app.survival.effects.apply(EffectKind::Absorption,0,100.);
        assert!(app.survival.restore_absorption(1.));
        app=roundtrip(app,boot,true);near(app.survival.absorption(),1.);
        let armor=app.survival.armor;
        land(&mut app);let outcome=app.feather_component_runtime.outcomes[0];
        near(outcome.reduced,0.8);near(outcome.absorbed,0.8);near(app.survival.health,20.);near(app.survival.absorption(),0.2);
        pearl(&mut app);assert_eq!(app.feather_component_runtime.refused,1);
        wait_half(&mut app);pearl(&mut app);
        let outcome=app.feather_component_runtime.outcomes[1];near(outcome.absorbed,0.2);near(outcome.health,0.6);near(app.survival.health,19.4);
        assert_eq!(app.survival.armor,armor);
    }
    pub(super) fn controls(root:&Path){
        let (mut app,boot)=fixture(root,4,1);
        // Typed boots in inventory are not active protection. Move them
        // away from the hotbar slot used by the actual pearl.
        app.survival.inventory.slots[1]=app.survival.inventory.slots[0].take();
        let armor=app.survival.armor;
        land(&mut app);near(app.survival.health,15.);
        pearl(&mut app);near(app.survival.health,13.);
        assert!(app.feather_component_runtime.outcomes.is_empty());assert_eq!(app.survival.inventory.slots[1],Some(boot));
        assert_eq!(app.survival.armor,armor);
        let (mut app,boot)=fixture(root,4,1);equip(&mut app,boot);
        let marker=make_entry(root).dir.join("qa-item-components.txt");
        fs::write(&marker,b"wrong marker").unwrap();land(&mut app);near(app.survival.health,15.);
        assert!(app.feather_component_runtime.outcomes.is_empty());
        assert_eq!(app.survival.armor[3],Some(boot));fs::write(marker,codec::SCENE_MARKER).unwrap();
    }
}

#[cfg(feature="qa-feather-component-app")]
#[test]
#[ignore="isolated authenticated T consumer"]
fn feather_component_child(){
    if std::env::var(CHILD).as_deref()!=Ok("T-feather"){return;}
    let binding=crate::launch_root::select_process().unwrap();crate::launch_root::install_process_binding(&binding).unwrap();
    assert_eq!(binding.mode(),"T");
    let root=std::env::current_dir().unwrap().canonicalize().unwrap();
    for level in 1..=4{equipped::level_case(&root,level);}
    equipped::cap_case(&root);equipped::controls(&root);
    println!("FEATHER_COMPONENT_APP_QA_OK levels=4 landing=4 pearl=4 shared_window=4 tick10=4 equip=9 unequip=4 menu_reopen=9 wrong_slot=4 nonboots=4 forged_equipment=8 cap=20 resistance=1 absorption_first=1 wear=0 inventory_control=1 marker_control=1");
}
