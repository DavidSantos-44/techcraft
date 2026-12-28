//! B3B: temporary test-only authority around real ordinary save/load.
//! Physical stock only; no normal body, RNG, placement or user-world migration.
use super::*;
use crate::save::normal_egg_profile::{self as profile,B3bPlace,B3bWitness,B3bScope,B3bCommit};
const INSTANCE:u128=0x1fd9_f642_3ac7_79f2_9973_4fb1_1d46_cab5;
const NEO3:u32=u32::from_le_bytes(*b"NEO3");

#[derive(Clone)]
struct Owner{
    root:PathBuf,path:PathBuf,prior:Vec<u8>,anchor:Option<Vec<u8>>,stock:Option<B3bWitness>,
    app:Option<usize>,permit:Option<usize>,
}
#[derive(Clone)]
struct Attempt{app:usize,path:PathBuf,prior:Vec<u8>,witness:B3bWitness}
thread_local!{
    static STOCK:RefCell<Option<Owner>>=const{RefCell::new(None)};
    static ATTEMPT:RefCell<Option<Attempt>>=const{RefCell::new(None)};
}
struct SessionGuard;
impl Drop for SessionGuard{fn drop(&mut self){STOCK.with(|v|*v.borrow_mut()=None);}}
pub(in crate::render) struct SaveAttempt{_scope:B3bScope}
impl Drop for SaveAttempt{fn drop(&mut self){ATTEMPT.with(|v|*v.borrow_mut()=None);}}
fn state()->Option<Owner>{STOCK.with(|v|v.borrow().clone())}
fn attempt()->Option<Attempt>{ATTEMPT.with(|v|v.borrow().clone())}
fn error(e:impl std::fmt::Debug)->String{format!("{e:?}")}
fn snapshot(a:&App)->Result<B3bWitness,String>{
    let r=inspect_app(a);let(rows,bits)=r.frozen().map_err(error)?;
    let mut out=vec![];
    for (p,s) in rows{
        let loc=match p{
            Place::Main(i)=>B3bPlace::Main(i),Place::Offhand=>B3bPlace::Offhand,
            Place::Chest(d,p,i)=>B3bPlace::Chest(d,p,i),Place::Drop(d,i)=>B3bPlace::Drop(d,i),
            _=>return Err("unsupported physical owner".into()),
        };
        out.push((loc,s,bits.get(&p).copied()));
    }
    B3bWitness::new(out).map_err(error)
}
fn world_ok(a:&App)->bool{
    if a.base_seed!=197||a.world.dimension!=Dimension::Overworld||a.native_clock.is_none()||a.spawn_egg_room.is_some()
        ||a.city_profile.is_some()||a.java_end_runtime.is_some()||a.shulker_session.is_some()
        ||a.eco.is_some()||a.eco_texto.is_some()||a.phantom_timing.is_some()||a.advancement_session.is_some(){return false}
    let mut mixed=false;
    #[cfg(feature="qa-golem-creation-app")] {mixed|=a.golem_creation_session.is_some();}
    #[cfg(feature="qa-bat-native")] {mixed|=a.bat_session.is_some();}
    #[cfg(feature="qa-endermite-native")] {mixed|=a.endermite_session.is_some();}
    #[cfg(feature="qa-player-snowball-runtime")] {mixed|=a.snowball_trial.is_some();}
    #[cfg(any(all(test,feature="qa-pearl-flight-envelope"),feature="qa-pearl-runtime"))] {mixed|=a.pearl_test.is_some();}
    #[cfg(feature="qa-regional-clock-prototype")] {mixed|=a.regional_clock_session.is_some();}
    #[cfg(feature="qa-feather-runtime-room")] {mixed|=a.feather_room_active;}
    #[cfg(feature="qa-skeleton-trap-item-app")] {mixed|=a.skeleton_trap.is_some();}
    #[cfg(feature="qa-goat-native-ram-app")] {mixed|=a.goat_native_session.is_some();}
    #[cfg(feature="qa-ocelot-app")] {mixed|=a.ocelot_session.is_some();}
    #[cfg(feature="qa-parrot-native-app")] {mixed|=a.parrot_room.is_some();}
    #[cfg(feature="qa-omen-app")] {mixed|=a.omen_app.is_some();}
    #[cfg(any(all(test,feature="qa-composter-app"),feature="qa-composter-runtime"))] {mixed|=a.world.qa_composter.is_some();}
    #[cfg(any(all(test,feature="qa-chiseled-bookshelf-app"),feature="qa-chiseled-bookshelf-runtime"))] {mixed|=a.world.qa_shelf.is_some();}
    #[cfg(feature="qa-chiseled-bookshelf-multi-app")] {mixed|=a.world.qa_shelves_multi.is_some();}
    if mixed{return false}
    let Some(clock)=a.native_clock else{return false};
    let Some(occ)=&a.world.engine_occupation else{return false};
    if !occ.known()||crate::slime_population::EngineOccupation::restore(clock,true,occ.sampled_ticks(),&occ.records()).as_ref()!=Some(occ){return false}
    if a.inactive.len()!=2||a.inactive.iter().any(|d|d.world.native_clock.is_some()||d.world.engine_occupation.is_some()){return false}
    if a.mobs.iter().chain(a.inactive.iter().flat_map(|d|&d.mobs)).any(|m|m.egg_spawned()||m.normal_cow_marker().is_some()){return false}
    if std::iter::once(&a.world).chain(a.inactive.iter().map(|d|&d.world)).any(|w|!w.dispensers.orphaned.is_empty()){return false}
    true
}
fn closed(a:&App)->bool{
    !a.ui_open&&a.cursor_stack.is_none()&&a.craft_grid.cells.iter().all(Option::is_none)
        &&a.cpu_grid.iter().all(Option::is_none)&&a.trade_session.inputs.iter().all(Option::is_none)
        &&a.smithing.template.is_none()&&a.smithing.base.is_none()&&a.smithing.addition.is_none()
}
fn path_matches(a:&App,s:&Owner)->bool{
    a.current_world.as_ref().and_then(|e|regular_world(&s.root,&e.save_path)).as_ref()==Some(&s.path)
        &&std::fs::read(&s.path).is_ok_and(|b|b==s.prior)
        &&matches!(s.path.with_extension("tmp").symlink_metadata(),Err(e) if e.kind()==std::io::ErrorKind::NotFound)
}
fn anchor_matches(a:&App,s:&Owner)->bool{
    let raw=a.world.farm_archive();
    if let Some(expected)=&s.anchor{
        if raw!=expected.as_slice(){return false}
        let Ok((rows,anchor,n))=crate::farm_save::decode_normal(raw)else{return false};
        if anchor!=Some(INSTANCE)||n!=raw.len()||rows.iter().any(|r|matches!(r.extra,Some(crate::farm_save::FarmExtra::NormalEggCow{..}))){return false}
    }else if crate::farm_save::normal_header(raw){return false}
    a.inactive.iter().all(|d|!crate::farm_save::normal_header(d.world.farm_archive()))
}
fn begin_session(a:&App)->Result<SessionGuard,String>{
    if !scope_matches(a)||!active(a)||!world_ok(a)||has_stock(a)||!closed(a)||state().is_some(){return Err("fresh explicit B3 ticket required".into())}
    let(root,path,prior)=AUTH.with(|v|{
        let v=v.borrow();let t=v.as_ref().expect("checked B3 ticket");(t.root.clone(),t.path.clone(),t.initial.clone())
    });
    let owner=Owner{root,path,prior,anchor:None,stock:None,app:Some(identity(a)),permit:None};
    if !path_matches(a,&owner){return Err("initial path changed".into())}
    STOCK.with(|v|*v.borrow_mut()=Some(owner));Ok(SessionGuard)
}
impl App{
    #[cfg(feature="qa-normal-egg-placement-contract")]
    pub(in crate::render) fn b4a_checkpoint_authority(&self)->Option<Result<u128,String>>{
        let s=state()?;if s.app!=Some(identity(self)){return None}
        Some((||{
            if self.screen!=ShellScreen::Playing||active(self)||!world_ok(self)||!closed(self)
                ||!path_matches(self,&s)||!anchor_matches(self,&s)||attempt().is_some()||s.anchor.is_none(){
                return Err("stale/unsupported B3B owner".into())
            }
            let witness=snapshot(self)?;
            if s.stock.as_ref()!=Some(&witness)||witness.total()!=65||witness.len()!=4{
                return Err("changed physical stock witness".into())
            }
            let _scope=profile::b3b_scope(INSTANCE).map_err(error)?;
            let (saved,anchor)=profile::b3b_read(&s.prior,INSTANCE).map_err(error)?;
            if saved!=witness||s.anchor.as_ref()!=Some(&anchor){return Err("cold zero ledger mismatch".into())}
            Ok(INSTANCE)
        })())
    }
    pub(in crate::render) fn b3b_begin_save(&self,new_city:bool)->Result<Option<SaveAttempt>,String>{
        let Some(s)=state()else{return Ok(None)};
        if s.app!=Some(identity(self)){
            if self.current_world.as_ref().and_then(|e|regular_world(&s.root,&e.save_path)).as_ref()==Some(&s.path){return Err("checkpoint belongs to a different App".into())}
            return Ok(None)
        }
        if new_city||!matches!(self.screen,ShellScreen::Playing|ShellScreen::Paused)||!world_ok(self)||!closed(self)
            ||!path_matches(self,&s)||!anchor_matches(self,&s)||attempt().is_some(){return Err("stale, temporary or incompatible stock checkpoint".into())}
        let witness=snapshot(self)?;
        if s.stock.as_ref().map_or(witness.total()!=65,|old|witness.total()>old.total()){
            return Err("temporary stock count does not match acquisition/retirement".into())
        }
        // B1 collector is the physical owner proof; explicitly refuse
        // actual native five-slot hopper tails too (B2C cross-check).
        if std::iter::once(&self.tech).chain(self.inactive.iter().map(|d|&d.tech))
            .any(|t|t.kinetic.nodes.values().any(|n|n.common_hopper_slots().is_some_and(|s|s.into_iter().flatten().any(egg)))){
            return Err("unsupported hopper egg owner".into())
        }
        let scope=profile::b3b_scope(INSTANCE).map_err(error)?;
        ATTEMPT.with(|v|*v.borrow_mut()=Some(Attempt{app:identity(self),path:s.path,prior:s.prior,witness}));
        Ok(Some(SaveAttempt{_scope:scope}))
    }
    pub(in crate::render) fn b3b_save_attempt_active(&self)->bool{attempt().is_some_and(|a|a.app==identity(self))}
    pub(in crate::render) fn b3b_attempt_instance(&self)->Option<u128>{self.b3b_save_attempt_active().then_some(INSTANCE)}
    pub(in crate::render) fn b3b_archive_farm(w:&mut World,rows:&[crate::farm_save::FarmRecord],instance:Option<u128>)->Result<(),crate::farm_save::FarmCodecError>{
        if instance==Some(INSTANCE)&&w.dimension==Dimension::Overworld&&crate::farm_save::normal_header(w.farm_archive()){
            let(_,anchor,n)=crate::farm_save::decode_normal(w.farm_archive())?;
            if anchor!=Some(INSTANCE)||n!=w.farm_archive().len()||rows.iter().any(|r|matches!(r.extra,Some(crate::farm_save::FarmExtra::NormalEggCow{..}))){
                return Err(crate::farm_save::FarmCodecError::InvalidRecord)
            }
            w.set_normal_egg_farm_schema(rows,Some(INSTANCE))
        }else{w.set_farm_records(rows)}
    }
    pub(in crate::render) fn b3b_write_stock_checkpoint(&self,path:&Path,p:&save::PlayerSave,e:&save::SaveExtras<'_>,others:&[(&World,&save::SaveExtras<'_>)])->Option<Result<B3bCommit,String>>{
        let attempt=attempt()?;if attempt.app!=identity(self){return Some(Err("wrong App".into()))}
        let Some(s)=state()else{return Some(Err("missing stock session".into()))};
        if regular_world(&s.root,path).as_ref()!=Some(&attempt.path)||!path_matches(self,&s)||!closed(self)
            ||snapshot(self).ok().as_ref()!=Some(&attempt.witness){return Some(Err("stock witness changed before real serialization".into()))}
        Some(profile::b3b_persist_actual(path,&attempt.prior,INSTANCE,&attempt.witness,self.base_seed,&self.world,p,e,others,
            &self.weather,self.recipe_discovery.archived()).map_err(error))
    }
    pub(in crate::render) fn b3b_finish_save(&mut self,c:B3bCommit)->Result<(),String>{
        let at=attempt().ok_or("missing save attempt")?;if at.app!=identity(self){return Err("wrong save owner".into())}
        // The validated native checkpoint is already durable. Record its
        // exact bytes; any unexpected live adoption mismatch must reopen.
        STOCK.with(|v|{
            let mut v=v.borrow_mut();let s=v.as_mut().expect("active stock session");
            s.prior=c.bytes.clone();s.anchor=Some(c.anchor.clone());s.stock=Some(c.witness.clone());
        });
        let adopt=(||->Result<(),String>{
            if c.witness!=at.witness||self.world.farm_archive()!=c.prior_farm.as_slice()
                ||std::fs::read(&at.path).map_err(error)?!=c.bytes||snapshot(self)?!=c.witness{return Err("durable checkpoint needs actual reopen".into())}
            let rows=self.world.farm_records();
            self.world.set_normal_egg_farm_schema(&rows,Some(INSTANCE)).map_err(error)?;
            if self.world.farm_archive()!=c.anchor.as_slice(){return Err("durable anchor needs actual reopen".into())}
            Ok(())
        })();
        if adopt.is_err(){STOCK.with(|v|if let Some(s)=v.borrow_mut().as_mut(){s.app=None;});}
        adopt
    }
    pub(in crate::render) fn b3b_begin_open(&self,path:&Path)->Result<Option<B3bScope>,String>{
        let raw=std::fs::read(path).ok();let neo=raw.as_deref().and_then(save::save_version_of)==Some(NEO3);
        let Some(s)=state()else{return if neo{Err("stock checkpoint requires private cold permit".into())}else{Ok(None)}};
        if s.app==Some(identity(self)){return Err("detach committed App before cold load".into())}
        if s.permit!=Some(identity(self)){return if neo{Err("stock checkpoint requires exact App permit".into())}else{Ok(None)}}
        if !neo||s.app.is_some()||self.current_world.is_some()||self.screen!=ShellScreen::Loading||has_stock(self)
            ||regular_world(&s.root,path).as_ref()!=Some(&s.path)||raw.as_ref()!=Some(&s.prior)||s.anchor.is_none(){return Err("wrong/stale cold permit".into())}
        let scope=profile::b3b_scope(INSTANCE).map_err(error)?;
        let (witness,anchor)=profile::b3b_read(&s.prior,INSTANCE).map_err(error)?;
        if Some(witness)!=s.stock||Some(anchor)!=s.anchor{return Err("cold checkpoint witness mismatch".into())}
        Ok(Some(scope))
    }
}
fn detach(a:&App){
    let s=state().unwrap();
    assert_eq!(s.app,Some(identity(a)));assert_eq!(a.screen,ShellScreen::Title);assert!(closed(a)&&path_matches(a,&s)&&anchor_matches(a,&s));
    assert_eq!(Some(snapshot(a).unwrap()),s.stock);
    STOCK.with(|v|v.borrow_mut().as_mut().unwrap().app=None);
}
fn cold_open(permit:bool)->Box<App>{
    let mut a=Box::new(App::build(AudioEngine::silent_for_test));a.init_shell();assert_eq!(a.screen,ShellScreen::Title);
    if permit{
        let s=state().unwrap();assert!(s.app.is_none()&&s.permit.is_none()&&s.anchor.is_some());assert!(!has_stock(&a));
        STOCK.with(|v|v.borrow_mut().as_mut().unwrap().permit=Some(identity(&a)));
    }
    menu(&mut a,shell::title_buttons(16./9.,true),ButtonId::Play);assert_eq!(a.screen,ShellScreen::Worlds);
    assert_eq!(a.worlds.len(),1);assert!(!a.shell_key(KeyCode::Enter));
    if permit{
        frames(&mut a);
        let s=state().unwrap();assert_eq!(s.permit,Some(identity(&a)));assert!(path_matches(&a,&s)&&anchor_matches(&a,&s)&&world_ok(&a));
        assert_eq!(Some(snapshot(&a).unwrap()),s.stock);
        STOCK.with(|v|{let mut v=v.borrow_mut();let s=v.as_mut().unwrap();s.app=Some(identity(&a));s.permit=None;});
        assert!(!active(&a)&&!a.spawn_egg_active());
    }else{
        for _ in 0..200{if a.screen!=ShellScreen::Loading{break}a.shell_after_draw();}
        assert_eq!(a.screen,ShellScreen::Error);assert!(a.current_world.is_none());no_stock(&a);
    }
    a
}
fn export_b(name:&str,bytes:&[u8]){
    let root=PathBuf::from(std::env::var_os("TC_NORMAL_EGG_B3B_EXPORT").expect("isolated export"));std::fs::create_dir_all(&root).unwrap();std::fs::write(root.join(name),bytes).unwrap();
}
fn verify_checkpoint(a:&App,label:&str,total:u32,rows:usize,hpc:bool){
    let s=state().unwrap();assert!(path_matches(a,&s)&&anchor_matches(a,&s));let witness=snapshot(a).unwrap();
    assert_eq!(witness.total(),total);assert_eq!(witness.len(),rows);assert_eq!(Some(witness.clone()),s.stock);
    assert_eq!(save::save_version_of(&s.prior),Some(NEO3));assert!(save::game_from_bytes(&s.prior).is_err());
    let _scope=profile::b3b_scope(INSTANCE).unwrap();let (loaded,anchor)=profile::b3b_read(&s.prior,INSTANCE).unwrap();assert_eq!(loaded,witness);assert_eq!(Some(anchor),s.anchor);profile::b3b_refusal_controls(&s.prior,INSTANCE).unwrap();
    let stripped=profile::b3b_strip(&s.prior,INSTANCE).unwrap();assert!(save::game_from_bytes(&stripped).is_err());
    assert_eq!(save::save_version_of(&stripped),Some(u32::from_le_bytes(*b"OCC1")));
    let f=stripped.len()-16;let n=u32::from_le_bytes(stripped[f..f+4].try_into().unwrap())as usize;let start=f-n;
    assert_eq!(&stripped[f+4..f+8],b"NWC1");assert_eq!(&stripped[start-4..start],b"NWCF");
    if hpc{assert_eq!(&stripped[start-8..start-4],b"HPC1");}
    else{assert_ne!(&stripped[start-8..start-4],b"HPC1");}
    export_b(&format!("stock-outer-{label}.dvxl"),&s.prior);export_b(&format!("stock-stripped-{label}.dvxl"),&stripped);
}
fn save_title(a:&mut App){
    a.goto(ShellScreen::Paused);menu(a,shell::pause_buttons(16./9.),ButtonId::SaveAndTitle);
    assert_eq!(a.screen,ShellScreen::Title,"{}",a.error_message);
}
fn plain_non_egg_hopper(a:&mut App)->IVec3{
    let p=a.player.pos.block_pos()+IVec3::new(0,3,0);assert!(a.world.is_resident(p));a.world.set_block_quiet(p,crate::block::HOPPER);
    a.tech.ensure_kinetic(p);let n=a.tech.kinetic.nodes.get_mut(&p).unwrap();assert!(n.claim_common_hopper(&a.items));
    let s=[Some(ItemStack::new(&a.items,crate::item::ITEM_STONE,2)),Some(ItemStack::new(&a.items,crate::item::ITEM_SEEDS,5)),
        Some(ItemStack::new(&a.items,crate::item::ITEM_BONE_MEAL,13)),Some(ItemStack::new(&a.items,crate::item::ITEM_WHEAT,4)),Some(ItemStack::new(&a.items,crate::item::ITEM_COAL,1))];
    assert!(n.replace_common_hopper_slots(s,&a.items));n.hopper_cooldown=6;p
}
fn check_hopper(a:&App,p:IVec3){
    let n=&a.tech.kinetic.nodes[&p];assert_eq!(n.common_hopper_slots().unwrap().map(|s|s.unwrap().count),[2,5,13,4,1]);assert_eq!(n.hopper_cooldown,6);
}
#[test]
fn normal_egg_stock_checkpoint_b3b_actual_process(){
    let Some(root)=std::env::var_os("TC_NORMAL_EGG_B3B_ROOT")else{return};
    let root=PathBuf::from(root).canonicalize().unwrap();let exe=std::env::current_exe().unwrap();
    assert!(real(&root,true)&&root==std::env::current_dir().unwrap().canonicalize().unwrap()&&real(&exe,false)&&exe.parent().unwrap().canonicalize().unwrap()==root);
    assert!(!root.join("mundos").exists());
    let binding=crate::launch_root::select_process().unwrap();assert!(!binding.is_general()&&binding.mode()=="normal");
    assert_eq!(binding.root().canonicalize().unwrap(),root);crate::launch_root::install_process_binding(&binding).unwrap();
    let mut a=create();let path=a.current_world.as_ref().unwrap().save_path.clone();
    let initial=std::fs::read(&path).unwrap();let meta=std::fs::read(path.parent().unwrap().join(shell::WORLD_META_FILE)).unwrap();let original_farm=a.world.farm_archive().to_vec();
    export_b("ordinary-create.dvxl",&initial);normal_hidden(&mut a);let ticket=begin(&mut a,&root).unwrap();let session=begin_session(&a).unwrap();
    a.open_ui(2,2);catalog_tab(&mut a,CreativeTab::SpawnEggs);assert_eq!(a.creative_filtered().as_ref(),&[CreativeOffer::Item(spawn_egg::COW)]);
    let l=crate::hud::creative_layout(a.aspect());ui(&mut a,l.catalog[0],true);at(&a,Place::Cursor,1);
    // Actual save with a temporary cursor: no close/settle or archive.
    refuse_save(&mut a,&path,&initial,&meta,false);assert_eq!(a.world.farm_archive(),original_farm.as_slice());
    let one=a.survival.inventory.slots[..9].iter().position(Option::is_none).unwrap();ui(&mut a,l.inventory[one],false);
    a.keys.insert(KeyCode::ShiftLeft);ui(&mut a,l.catalog[0],false);a.keys.remove(&KeyCode::ShiftLeft);total(&a,65);
    a.close_ui();a.toggle_mode();assert_eq!(a.survival.mode,GameMode::Survival);
    let full=select_slot(&a,64);assert!(full<9);a.open_ui(2,2);let l=a.personal_inventory_layout();ui(&mut a,l.inventory[full],true);
    assert_eq!(a.cursor_stack.unwrap().count,32);
    let free=a.survival.inventory.slots[..9].iter().position(Option::is_none).unwrap();ui(&mut a,l.inventory[free],false);a.close_ui();
    a.select_hotbar(free);a.swap_secondary();at(&a,Place::Offhand,32);a.select_hotbar(full);
    let(left,right,_barrel)=physical_fixture(&mut a);let d=a.world.dimension.id();
    let single=select_slot(&a,1);a.open_chest(left);let(l,_)=a.chest_layout_for(true);ui(&mut a,l.inventory[single],false);ui(&mut a,l.chest[27],false);a.close_ui();
    at(&a,Place::Chest(d,xyz(right),0),1);a.drop_key();assert_eq!(a.held_stack().unwrap().count,31);
    total(&a,65);let first=snapshot(&a).unwrap();assert_eq!(first.len(),4);
    // Explicit malformed aggregate old fixture uses the actual Cow one
    // moved from the physical chest, then restores it; no raw grant.
    let old=a.chests.get_mut(&right).unwrap().slots[0].take().unwrap();
    let dp=left+IVec3::new(0,0,-2);a.world.set_block_quiet(dp,crate::block::STORAGE_DRIVE);a.tech.ensure_digital_device(dp,crate::block::STORAGE_DRIVE);
    let drive=a.tech.digital.drives.get_mut(&dp).unwrap();assert!(drive.insert_cell_item(crate::item::ITEM_STORAGE_CELL_1K));assert_eq!(drive.cells[0].insert(old.item,u32::from(old.count)),0);
    refuse_save(&mut a,&path,&initial,&meta,false);assert_eq!(a.world.farm_archive(),original_farm.as_slice());
    let returned=a.tech.digital.remove_block(dp,&a.items);assert!(returned.iter().any(|s|*s==old));a.world.set_block_quiet(dp,crate::block::AIR);
    // Device fixture recovery of the exact same physical item.
    a.chests.get_mut(&right).unwrap().slots[0]=Some(*returned.iter().find(|s|**s==old).unwrap());
    assert_eq!(snapshot(&a).unwrap(),first);
    // Explicit malformed foreign egg locator negative only, restored
    // immediately. Not an acquisition path or native creature body.
    let cow=a.chests.get_mut(&right).unwrap().slots[0].take().unwrap();
    a.chests.get_mut(&right).unwrap().slots[0]=Some(ItemStack::new(&a.items,spawn_egg::PIG,1));
    refuse_save(&mut a,&path,&initial,&meta,false);assert_eq!(a.world.farm_archive(),original_farm.as_slice());
    a.chests.get_mut(&right).unwrap().slots[0]=Some(cow);assert_eq!(snapshot(&a).unwrap(),first);
    // Stale target before save must refuse before changing FARM/stock.
    let moved=path.with_extension("b3b-temporary");std::fs::rename(&path,&moved).unwrap();let w=snapshot(&a).unwrap();
    assert!(!a.save_game());assert_eq!(snapshot(&a).unwrap(),w);assert_eq!(a.world.farm_archive(),original_farm.as_slice());
    std::fs::rename(&moved,&path).unwrap();assert_eq!(std::fs::read(&path).unwrap(),initial);recover_pause(&mut a);
    // Genuine normal SaveAndTitle, projection-only FAR7, atomic commit.
    save_title(&mut a);assert_eq!(snapshot(&a).unwrap(),first);verify_checkpoint(&a,"first",65,4,false);
    let backups=std::fs::read_dir(path.parent().unwrap()).unwrap().filter_map(Result::ok)
        .filter(|e|e.path()!=path&&e.file_type().is_ok_and(|t|t.is_file())&&std::fs::read(e.path()).is_ok_and(|b|b==initial)).count();
    assert_eq!(backups,1,"actual native version backup retains the original OCC1");
    detach(&a);drop(ticket);drop(a);
    let foreign=cold_open(false);drop(foreign);
    let foreign_path=root.join("foreign-stock-copy.dvxl");let bytes=state().unwrap().prior;
    std::fs::write(&foreign_path,&bytes).unwrap();let mut wrong=Box::new(App::build(AudioEngine::silent_for_test));wrong.init_shell();
    menu(&mut wrong,shell::title_buttons(16./9.,true),ButtonId::Play);assert!(!wrong.shell_key(KeyCode::Enter));assert_eq!(wrong.screen,ShellScreen::Loading);
    STOCK.with(|v|v.borrow_mut().as_mut().unwrap().permit=Some(identity(&wrong)));
    assert!(wrong.load_save_from(&foreign_path).is_err());assert!(wrong.current_world.is_none());no_stock(&wrong);
    assert_eq!(std::fs::read(&foreign_path).unwrap(),bytes);
    STOCK.with(|v|v.borrow_mut().as_mut().unwrap().permit=None);std::fs::remove_file(&foreign_path).unwrap();drop(wrong);
    let mut a=cold_open(true);assert_eq!(snapshot(&a).unwrap(),first);
    #[cfg(feature="qa-normal-egg-placement-contract")]
    {
        use crate::render::spawn_egg_app::normal_egg_origin_census::normal_egg_placement_contract as contract;
        let slot=select_slot(&a,31);assert!(slot<9);a.select_hotbar(slot);
        let at=IVec3::new(a.player.pos.block_pos().x,219,a.player.pos.block_pos().z);
        aim_site(&mut a,at,crate::block::STONE);
        let prior=state().unwrap().prior;let farm=a.world.farm_archive().to_vec();let before=snapshot(&a).unwrap();
        contract::exercise(&mut a,at,&path);
        assert_eq!(snapshot(&a).unwrap(),before);assert_eq!(before,first);
        assert_eq!(a.world.farm_archive(),farm.as_slice());assert_eq!(std::fs::read(&path).unwrap(),prior);
        // Native actual save and cold reopens the unchanged 65 physical
        // stock/zero FAR7 authority. Prior readers inspect this first
        // export (overwrites the earlier exact zero-body checkpoint).
        save_title(&mut a);verify_checkpoint(&a,"first",65,4,false);detach(&a);drop(a);
        a=cold_open(true);assert_eq!(snapshot(&a).unwrap(),first);
        let slot=select_slot(&a,31);a.select_hotbar(slot);assert_eq!(a.held_stack().unwrap().count,31);assert!(a.mobs.iter().all(|m|m.normal_cow_marker().is_none()));
        println!("NORMAL_EGG_B4A_COLD_OK actual_save_title_cold=1 stock65_four_holders=1 zero_anchor=1 no_admitted_body=1");
    }

    // Actual cold physical hand/chest/drop. Acquire tab remains hidden.
    a.open_chest(right);let(l,_)=a.chest_layout_for(true);ui(&mut a,l.chest[27],false);a.close_ui();
    for _ in 0..100{if let Some(drop)=a.drops.iter().find(|x|x.stack.item==spawn_egg::COW){a.player.pos=drop.pos;}
        update_drops(&mut a.drops,&a.world,a.player.pos,&mut a.survival.inventory,&a.items,0.05);
        if a.drops.iter().all(|x|x.stack.item!=spawn_egg::COW){break}
    }
    assert!(a.drops.iter().all(|x|x.stack.item!=spawn_egg::COW));total(&a,65);
    let full=a.survival.inventory.slots[..9].iter().position(|s|s.is_some_and(egg)).unwrap();a.select_hotbar(full);a.swap_secondary();
    let hp=plain_non_egg_hopper(&mut a);check_hopper(&a,hp);
    let second=snapshot(&a).unwrap();assert_ne!(second,first);assert!(second.len()>=2);
    save_title(&mut a);verify_checkpoint(&a,"second",65,second.len(),true);detach(&a);drop(a);
    let mut a=cold_open(true);assert_eq!(snapshot(&a).unwrap(),second);check_hopper(&a,hp);
    // Stock retained on actual held Cow right-click, no admitted body.
    let slot=a.survival.inventory.slots[..9].iter().position(|s|s.is_some_and(egg)).unwrap();a.select_hotbar(slot);
    let before=snapshot(&a).unwrap();let bodies=a.mobs.len();let counter=a.survival.use_counter;a.use_right(true);
    assert_eq!(snapshot(&a).unwrap(),before);assert_eq!(a.mobs.len(),bodies);assert_eq!(a.survival.use_counter,counter);
    // Discard actual physical stock through ordinary Personal UI, no raw clears.
    if a.survival.offhand().is_some_and(egg){let free=a.survival.inventory.slots[..9].iter().position(Option::is_none).unwrap();a.select_hotbar(free);a.swap_secondary();}
    a.toggle_mode();assert!(a.survival.mode.is_creative());a.open_ui(2,2);catalog_tab(&mut a,CreativeTab::SpawnEggs);assert_ne!(a.creative_tab,CreativeTab::SpawnEggs);
    catalog_tab(&mut a,CreativeTab::Personal);assert!(a.creative_personal);
    for i in 0..36{if a.survival.inventory.slots[i].is_some_and(egg){
        let l=a.creative_personal_layout();ui(&mut a,l.items.inventory[i],false);assert!(a.cursor_stack.is_some_and(egg));ui(&mut a,l.discard,false);assert!(a.cursor_stack.is_none());
    }}
    a.close_ui();assert!(!has_stock(&a));save_title(&mut a);verify_checkpoint(&a,"zero",0,0,true);detach(&a);drop(a);
    let denied=cold_open(false);drop(denied);let mut a=cold_open(true);assert!(!has_stock(&a));check_hopper(&a,hp);normal_hidden(&mut a);
    assert!(crate::farm_save::normal_header(a.world.farm_archive()));assert!(crate::farm_save::decode_normal(a.world.farm_archive()).unwrap().1==Some(INSTANCE));
    assert!(!active(&a));drop(session);
    println!("NORMAL_EGG_B3B_ACTUAL_OK actual_create_acquisition65=1 first_four_physical_holders=1 temp_aggregate_foreign_stale_refused_unchanged=4 real_save_title_cold3=1 exact_OCC1_NWC1_HPC1_chain=1 zero_FAR7_no_downgrade=1 foreign_default_refused3=1 original_backup_exact=1 actual_cold_move_and_drop_pickup=1 no_regrant_body_debit=1 ordinary_hopper5_cooldown=1 zero_stock_cold=1");
}
