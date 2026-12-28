//! Dedicated signed equine spawn-egg room, not a farm-body approximation.
use super::*;
use crate::{save::{PlayerSave,equine_egg_profile as profile},spawn_egg,spawn_egg_farm::{self,Site},shell::create_world_entry};
use std::io::Write;
const ROOT:&str="equine-egg-bancada.cfg";const SCENE:&str="equine-egg-cena.cfg";
const ROOT_SIGN:&[u8]=b"TECHCRAFT EQUINE EGG DISPOSABLE ROOT 1\n";const SCENE_SIGN:&[u8]=b"TECHCRAFT SKELETON HORSE EGG ROOM 1\n";
const NAME:&str="Ovos de geração - cavalo-esqueleto";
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
pub(super) fn claims(p:&Path)->bool{p.parent().is_some_and(|d|d.join(SCENE).symlink_metadata().is_ok())||profile::header(p)}
pub(super) fn visual_root_authenticated()->bool{crate::launch_root::ordinary_end_root().is_some_and(|r|marker(&r.join(ROOT),ROOT_SIGN))}
pub(super) fn signed(p:&Path)->bool{
    let Some(root)=crate::launch_root::ordinary_end_root()else{return false};let Some(dir)=p.parent()else{return false};let slug=crate::shell::sanitize_world_name(NAME);
    marker(&root.join(ROOT),ROOT_SIGN)&&marker(&dir.join(SCENE),SCENE_SIGN)&&plain(&root.join("mundos"),true)&&plain(dir,true)&&plain(p,false)
        &&java_end_runtime::ordinary_path(p)&&dir.file_name().and_then(|n|n.to_str())==Some(slug.as_str())
        &&p.file_name().and_then(|n|n.to_str())==Some(crate::shell::WORLD_SAVE_FILE)
        &&dir.canonicalize().ok()==root.join("mundos").join(slug).canonicalize().ok()
        &&!["spawn-egg-cena.cfg","equine-cargo-cena.cfg","equine-breed-cena.cfg","equine-ride-cena.cfg","donkey-natural-cena.cfg","skeleton-trap-cena.cfg","parrot-cena.cfg","parrot-natural-cena.cfg","parrot-wander-cena.cfg","ocelot-cena.cfg","ocelot-breed-cena.cfg","ocelot-natural-cena.cfg","goat-ram-cena.cfg","goat-repeat-cena.cfg","goat-horn-cena.cfg","geral58-cena.cfg","geral59-cena.cfg","geral60-cena.cfg","geral61-cena.cfg","geral62-cena.cfg","armadillo-scute-cena.cfg","armadillo-growth-cena.cfg"].into_iter().any(|n|dir.join(n).symlink_metadata().is_ok())
}
pub(super) fn prepare_open(p:&Path)->Result<bool,String>{
    if !claims(p){return Ok(false)}
    if !signed(p)||!profile::header(p){return Err("EGE1 exige bancada de equino assinada".into())}
    let g=save::game_from_bytes(&std::fs::read(p).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
    if !profile::valid_scope(&g){return Err("Corpos de equino ou contador não pertencem à bancada".into())}Ok(true)
}
impl App{
    pub(super) fn equine_egg_active(&self)->bool{
        self.base_seed==profile::SEED&&self.world.dimension==Dimension::Overworld&&self.horses.equine_stage_active()
            &&self.spawn_egg_room.as_ref().is_some_and(|r|self.current_world.as_ref().is_some_and(|e|&e.save_path==r))
    }
    pub(super) fn use_equine_egg_crosshair(&mut self){
        if !self.equine_egg_active()||self.survival.is_dead()||!self.current_world.as_ref().is_some_and(|e|signed(&e.save_path)){return}
        let Some(stack)=self.held_stack().filter(|s|s.item==spawn_egg::SKELETON_HORSE&&spawn_egg_farm::plain(*s))else{return};
        #[cfg(feature="qa-item-components-live")] if !stack.components.is_empty(){return}
        let eye=self.player.eye();let dir=self.player.look_dir().normalized();
        let Ok(Site::Block{clicked,face})=spawn_egg_farm::ray_site(&self.world,&self.mobs,self.survival.mode,eye,dir)else{return};
        if face!=IVec3::new(0,1,0){return}
        // Entity ray reach and actual authoritative equine AABB; never
        // interpret clicking an adult horse as an unrelated block spawn.
        let block_reach=if self.survival.mode.is_creative(){5.}else{4.5};
        let entity_reach=if self.survival.mode.is_creative(){5.}else{3.};
        let Some(hit)=crate::raycast::raycast_selection(&self.world,eye,dir,block_reach)else{return};
        let unknown=crate::raycast::spawn_egg_unknown_distance(&self.world,eye,dir,block_reach).unwrap_or(f32::INFINITY);
        let limit=hit.distance.min(entity_reach).min(unknown);
        if self.horses.records().iter().filter(|b|b.health>0.).any(|b|crate::endgame::ray_hit_aabb(self.horses.body_for(b),eye,dir,limit).is_some()){return}
        let Some(counter)=self.survival.use_counter.checked_add(1)else{return};let Some(id)=profile::minted_id(counter)else{return};
        // Prepare inventory debit on detached copy before mutating native
        // horse fleet; after successful body admission all commits are infallible.
        let selected=self.survival.inventory.selected;let mut next=self.survival.inventory.clone();
        if next.held()!=Some(stack)||(!self.survival.mode.is_creative()&&!next.consume_from(selected,1)){return}
        let mut rng=crate::end_city_region_qa::Java48::new(self.base_seed^u64::from(id)^self.farm_clock);
        let yaw=rng.bits(24) as f32/16_777_216.;
        let jump=||((u64::from(rng.bits(26))<<27)+u64::from(rng.bits(27)))as f64/9_007_199_254_740_992.;
        if self.horses.admit_selected_skeleton_egg(&self.world,clicked,face,id,||Some(yaw),jump).is_some(){
            self.survival.inventory=next;self.survival.use_counter=counter;
        }
    }
}
fn aim(a:&mut App,feet:Vec3,target:Vec3){
    a.player.pos=feet;let d=target-a.player.eye();a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));a.player.vel=Vec3::ZERO;a.player.on_ground=true;
}
pub fn prepare_equine_egg_stage(root:&Path)->Result<(),String>{
    if !root.is_absolute(){return Err("raiz nova absoluta".into())}
    std::fs::create_dir(root).map_err(|e|e.to_string())?;put(&root.join(ROOT),ROOT_SIGN)?;
    let mut w=World::new(profile::SEED);w.generate_area(ChunkPos::new(0,0),3);
    for x in 0..32{for z in 0..32{for y in 217..228{w.set_block_quiet(IVec3::new(x,y,z),if y==219{crate::block::GRASS}else{crate::block::AIR});}}}
    w.set_block_quiet(IVec3::new(18,219,10),crate::block::STONE_SLAB_BOTTOM);
    let clock=crate::native_world_clock::Clock::from_parts(6000,0,0,false).map_err(|_|"clock")?;
    if !crate::native_world_clock::prepare_ordinary_preview(&mut w,clock){return Err("relógio inválido".into())}
    w.relight_area(ChunkPos::new(0,0));
    let reg=crate::item::ItemRegistry::new();let mut st=SurvivalState::new();st.mode=GameMode::Survival;
    st.inventory.slots[0]=Some(ItemStack::new(&reg,spawn_egg::SKELETON_HORSE,3));
    let feet=Vec3::new(8.5,220.,12.5);let target=Vec3::new(8.5,219.99,10.5);let d=target-(feet+Vec3::new(0.,1.62,0.));
    let p=PlayerSave::new(feet,(-d.x).atan2(-d.z),d.y.atan2(d.x.hypot(d.z)),feet,st);
    let e=create_world_entry(&root.join("mundos"),NAME,profile::SEED,GameMode::Survival.name()).map_err(|e|e.to_string())?;
    let _writer=profile::begin_room_write().ok_or("writer scope busy")?;
    let raw=save::game_to_bytes(&w,Some(&p),&HashMap::new());
    if save::save_version_of(&raw)!=Some(profile::VERSION){return Err("EGE1 stage failed".into())}
    put(&e.save_path,&raw)?;put(&e.dir.join(SCENE),SCENE_SIGN)?;
    println!("EQUINE_EGG_STAGE_OK no_preplaced=1 exact_item=1 full_top_only=1");Ok(())
}
fn mid(r:(f32,f32,f32,f32))->(f32,f32){((r.0+r.2)*0.5,(r.1+r.3)*0.5)}
// This is the real title Play button, Worlds keyboard selection and
// OpenWorld action, with normal pending loading frames. In particular
// current_world is deliberately unset; the shell owns its assignment.
pub(super) fn menu_open(a:&mut App,name:&str,expected:&Path)->Result<(),String>{menu_open_impl(a,name,expected,true)}
fn menu_open_impl(a:&mut App,name:&str,expected:&Path,fresh:bool)->Result<(),String>{
    assert_eq!(a.screen,ShellScreen::Title);let prior=a.current_world.as_ref().map(|e|e.save_path.clone());if fresh{assert!(prior.is_none());}
    let expected=expected.canonicalize().map_err(|e|e.to_string())?;
    a.refresh_worlds();let update=a.updater.button_label();
    let buttons=crate::shell::title_buttons_with_update(a.aspect(),!a.worlds.is_empty(),update.as_ref().map(|(label,enabled)|(label.as_str(),*enabled)));
    let play=buttons.iter().find(|b|b.id==crate::shell::ButtonId::Play&&b.enabled).ok_or("botão Jogar ausente")?;
    a.mouse_ndc=play.rect.center();assert!(!a.shell_click());assert_eq!(a.screen,ShellScreen::Worlds);
    let target=a.worlds.iter().position(|e|e.name==name&&e.save_path.canonicalize().ok().as_ref()==Some(&expected)).ok_or("mundo assinado ausente no menu real")?;
    for _ in 0..a.worlds.len(){if a.world_selected==target{break;}let key=if a.world_selected<target{KeyCode::ArrowDown}else{KeyCode::ArrowUp};assert!(!a.shell_key(key));}
    assert_eq!(a.world_selected,target);assert_eq!(a.current_world.as_ref().map(|e|e.save_path.clone()),prior);
    assert!(!a.shell_key(KeyCode::Enter));assert_eq!(a.screen,ShellScreen::Loading);assert!(a.loading.is_some());assert_eq!(a.current_world.as_ref().map(|e|e.save_path.clone()),prior);
    for _ in 0..8{a.shell_after_draw();}
    if a.screen!=ShellScreen::Playing{return Err(format!("menu abriu {:?}: {}",a.screen,a.error_message))}
    assert!(a.loading.is_none()&&a.grabbed);
    assert_eq!(a.current_world.as_ref().and_then(|e|e.save_path.canonicalize().ok()),Some(expected));
    Ok(())
}
pub(super) fn menu_save_title(a:&mut App)->Result<(),String>{
    a.set_grab(false);a.goto(ShellScreen::Paused);
    let buttons=crate::shell::pause_buttons(a.aspect());
    let save=buttons.iter().find(|b|b.id==crate::shell::ButtonId::SaveAndTitle&&b.enabled).ok_or("Salvar e sair ausente")?;
    a.mouse_ndc=save.rect.center();assert!(!a.shell_click());
    if a.screen!=ShellScreen::Title{return Err(format!("Salvar e sair falhou: {}",a.error_message))}
    Ok(())
}
pub fn equine_egg_open_proof()->Result<(),String>{
    let root=crate::launch_root::ordinary_end_root().ok_or("ordinary root")?;
    if !marker(&root.join("qa-equine-egg-proof.txt"),b"TECHCRAFT EQUINE EGG DISPOSABLE PROCESS 1\n"){return Err("disposable marker required".into())}
    let entry=crate::shell::list_worlds(&root.join("mundos")).into_iter().find(|e|e.name==NAME).ok_or("room missing")?;
    let open=||->Result<Box<App>,String>{let mut a=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("equine-egg-audio.cfg"))));
        assert!(!a.equine_egg_active());menu_open(&mut a,NAME,&entry.save_path)?;assert!(a.equine_egg_active());Ok(a)};
    let mut a=open()?;assert!(a.equine_egg_active());assert!(a.horses.records().is_empty());
    let counter=a.survival.use_counter;
    aim(&mut a,Vec3::new(8.5,220.,12.5),Vec3::new(8.5,219.99,10.5));a.use_right(true);
    let h=a.horses.records()[0];assert_eq!(h.id,profile::minted_id(counter+1).unwrap());assert_eq!(h.pos,Vec3::new(8.5,220.,10.5));
    assert_eq!(a.horses.equine(h.id).unwrap().species(),crate::equine_cargo::Species::Skeleton);assert!(!h.tamed&&!h.saddled&&h.armor.is_none());
    assert_eq!(a.survival.inventory.held().unwrap().count,2);assert_eq!(a.survival.use_counter,counter+1);
    aim(&mut a,Vec3::new(8.5,220.,12.5),h.pos+Vec3::new(0.,0.8,0.));a.use_right(true);assert_eq!(a.horses.records().len(),1);assert_eq!(a.survival.inventory.held().unwrap().count,2);assert_eq!(a.survival.use_counter,counter+1);
    aim(&mut a,Vec3::new(18.5,220.,12.5),Vec3::new(18.5,219.49,10.5));a.use_right(true);assert_eq!(a.horses.records().len(),1);assert_eq!(a.survival.inventory.held().unwrap().count,2);
    a.toggle_mode();assert!(a.survival.mode.is_creative());a.open_ui(2,2);let layout=creative_layout(a.aspect());a.mouse_ndc=mid(crate::hud::CreativeTab::SpawnEggs.rect(layout.panel));a.creative_click(false);
    let entries=a.creative_filtered();assert_eq!(entries.as_ref(),&[CreativeOffer::Item(spawn_egg::SKELETON_HORSE)]);
    a.mouse_ndc=mid(layout.catalog[0]);a.creative_click(false);assert_eq!(a.cursor_stack.unwrap().item,spawn_egg::SKELETON_HORSE);
    a.mouse_ndc=mid(layout.inventory[1]);a.creative_click(false);a.close_ui();a.survival.inventory.set_selected(1);
    let held=a.survival.inventory.held();
    aim(&mut a,Vec3::new(12.5,220.,12.5),Vec3::new(12.5,219.99,10.5));a.use_right(true);
    assert_eq!(a.horses.records().len(),2);assert_eq!(a.survival.use_counter,counter+2);assert_eq!(a.survival.inventory.held(),held);a.toggle_mode();
    let bodies=a.horses.records().to_vec();let traits=a.horses.native_archive();let variants=a.horses.equine_archive(&a.items).map_err(|e|format!("{e:?}"))?;
    menu_save_title(&mut a)?;drop(a);let mut a=open()?;
    assert_eq!(a.horses.records(),bodies);assert_eq!(a.horses.native_archive(),traits);assert_eq!(a.horses.equine_archive(&a.items).unwrap(),variants);
    assert_eq!(a.survival.use_counter,counter+2);assert!(a.mobs.iter().all(|m|!m.egg_spawned()));
    // Paused update cannot advance the real native clock. Continue through
    // the real pause keyboard handler, then run the ordinary completed
    // world ticks after cold menu open. No body/counter/scope replay.
    let before_tick=a.native_clock.ok_or("relógio nativo ausente")?.simulated_ticks();
    a.goto(ShellScreen::Paused);assert!(!a.update_world_if_playing(0.1));
    assert_eq!(a.native_clock.unwrap().simulated_ticks(),before_tick);
    assert!(!a.shell_key(KeyCode::Escape));assert_eq!(a.screen,ShellScreen::Playing);
    for _ in 0..12{assert!(a.update_world_if_playing(0.05));}
    let completed=a.native_clock.unwrap().simulated_ticks()-before_tick;assert!(completed>0);
    let ids:Vec<_>=bodies.iter().map(|b|b.id).collect();
    assert_eq!(a.horses.records().iter().map(|b|b.id).collect::<Vec<_>>(),ids);
    assert_eq!(a.survival.use_counter,counter+2);assert!(a.equine_egg_active());
    assert_eq!(a.horses.equine_archive(&a.items).unwrap(),variants);
    let ticked_traits=a.horses.native_archive();assert_eq!(ticked_traits.as_ref().map(|x|&x.records),traits.as_ref().map(|x|&x.records));
    let ticked_bodies=a.horses.records().to_vec();
    // Fixture explicitly empties the selected stacks after verified real debit above.
    // This is not a gameplay trash simulation; it tests the living body remains
    // under EGE1 even when no item witness survives.
    for slot in &mut a.survival.inventory.slots{if slot.is_some_and(|s|s.item==spawn_egg::SKELETON_HORSE){*slot=None;}}
    menu_save_title(&mut a)?;drop(a);let mut a=open()?;assert_eq!(a.horses.records(),ticked_bodies);assert_eq!(a.horses.native_archive(),ticked_traits);assert_eq!(a.horses.equine_archive(&a.items).unwrap(),variants);assert_eq!(a.survival.use_counter,counter+2);assert_eq!(a.native_clock.unwrap().simulated_ticks(),before_tick+completed);
    let raw=std::fs::read(&entry.save_path).map_err(|e|e.to_string())?;assert_eq!(save::save_version_of(&raw),Some(profile::VERSION));
    let f=raw.len()-16;let n=u32::from_le_bytes(raw[f..f+4].try_into().unwrap())as usize;let mut stripped=raw[..f-n].to_vec();stripped[4..8].copy_from_slice(&raw[f+4..f+8]);stripped.extend(crate::texpack::crc32(&stripped).to_le_bytes());assert_eq!(save::save_version_of(&stripped),Some(u32::from_le_bytes(*b"EQE1")));assert!(save::game_from_bytes(&stripped).is_err());
    put(&root.join("actual-equine-egg.ege1"),&raw)?;put(&root.join("stripped-equine-egg.eqe1"),&stripped)?;
    let f=stripped.len()-16;let n=u32::from_le_bytes(stripped[f..f+4].try_into().unwrap())as usize;let mut twice=stripped[..f-n].to_vec();twice[4..8].copy_from_slice(&stripped[f+4..f+8]);twice.extend(crate::texpack::crc32(&twice).to_le_bytes());assert_eq!(save::save_version_of(&twice),Some(u32::from_le_bytes(*b"EQC1")));assert!(save::game_from_bytes(&twice).is_err());
    let foreign=root.join("foreign-equine-egg.dvxl");put(&foreign,&raw)?;assert!(a.load_save_from(&foreign).is_err());assert_eq!(std::fs::read(&foreign).map_err(|e|e.to_string())?,raw);std::fs::remove_file(foreign).map_err(|e|e.to_string())?;
    let control=create_world_entry(&root.join("mundos"),"Equine egg control",profile::SEED+1,GameMode::Creative.name()).map_err(|e|e.to_string())?;
    let mut st=SurvivalState::new();st.mode=GameMode::Creative;let pos=Vec3::new(8.5,220.,12.5);let p=PlayerSave::new(pos,0.,0.,pos,st);put(&control.save_path,&save::game_to_bytes(&World::new(profile::SEED+1),Some(&p),&HashMap::new()))?;
    drop(a);let mut a=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("equine-egg-audio.cfg"))));menu_open(&mut a,"Equine egg control",&control.save_path)?;assert!(!a.equine_egg_active());a.open_ui(2,2);a.switch_creative_tab(crate::hud::CreativeTab::Search,true);assert!(!a.creative_filtered().contains(&CreativeOffer::Item(spawn_egg::SKELETON_HORSE)));
    println!("EQUINE_EGG_APP_OK actual_ray=2 survival_debit=1 creative_no_debit=1 native_EQC1_cold=2 same_body_refused=1 slab_refused=1 stripped_refused=1 foreign_refused=1 ordinary_hidden=1 actual_title_menu=4 real_save_title=2 paused_clock=1 no_replay_tick={completed}");Ok(())
}

#[cfg(feature="qa-general80-equine-combined")]
pub fn general80_combined_open_proof()->Result<(),String>{
    let root=crate::launch_root::ordinary_end_root().ok_or("ordinary root")?;
    if !marker(&root.join("qa-general80-combined-proof.txt"),b"TECHCRAFT GENERAL80 COMBINED DISPOSABLE PROCESS 1\n"){return Err("disposable marker required".into())}
    let entries=crate::shell::list_worlds(&root.join("mundos"));
    let farm=entries.iter().find(|e|e.name=="Ovos de geração - animais").ok_or("animal room ausente")?.clone();
    let equine=entries.iter().find(|e|e.name==NAME).ok_or("equine room ausente")?.clone();
    if !super::spawn_egg_app::signed(&farm.save_path)||!signed(&equine.save_path)||super::spawn_egg_app::signed(&equine.save_path)||signed(&farm.save_path){return Err("autoridades de ovos misturadas".into())}
    let read=|p:&Path|std::fs::read(p).map_err(|e|e.to_string());
    let untouched:Vec<_>=entries.iter().filter(|e|e.save_path!=farm.save_path&&e.save_path!=equine.save_path).map(|e|Ok((e.save_path.clone(),read(&e.save_path)?))).collect::<Result<_,String>>()?;
    let eq_initial=read(&equine.save_path)?;
    super::spawn_egg_app::station_focus_open_proof()?;
    assert_eq!(read(&equine.save_path)?,eq_initial);
    let farm_positive=read(&farm.save_path)?;
    assert_eq!(save::save_version_of(&farm_positive),Some(crate::save::mycelium_profile::VERSION));
    let f=farm_positive.len()-16;let n=u32::from_le_bytes(farm_positive[f..f+4].try_into().unwrap())as usize;
    let mut stripped=farm_positive[..f-n].to_vec();stripped[4..8].copy_from_slice(&farm_positive[f+4..f+8]);stripped.extend(crate::texpack::crc32(&stripped).to_le_bytes());
    assert_eq!(save::save_version_of(&stripped),Some(u32::from_le_bytes(*b"CGE1")));assert!(save::game_from_bytes(&stripped).is_err());
    put(&root.join("actual-composite-myc1.dvxl"),&farm_positive)?;put(&root.join("stripped-composite-cge1.dvxl"),&stripped)?;
    equine_egg_open_proof()?;
    assert_eq!(read(&farm.save_path)?,farm_positive);

    // Real same-process menu switch with the prior committed entry retained
    // until the shell opens a distinct world. No manual current_world
    // seeding; exact original scope must be discarded at each transition.
    let mut a=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("equine-composite-audio.cfg"))));
    menu_open(&mut a,NAME,&equine.save_path)?;assert!(a.equine_egg_active()&&!a.spawn_egg_active());
    #[cfg(feature="qa-general81-ordinary-composite")] {assert!(!a.ordinary_armadillo_world()&&!a.ordinary_armadillo_leash_allowed());}
    let equine_ids:Vec<_>=a.horses.records().iter().map(|h|h.id).collect();assert_eq!(equine_ids.len(),2);
    assert!(a.mobs.iter().all(|m|!matches!(m.kind,MobKind::Parrot|MobKind::Ocelot|MobKind::Creeper)));
    menu_save_title(&mut a)?;let eq_before_farm=read(&equine.save_path)?;
    menu_open_impl(&mut a,&farm.name,&farm.save_path,false)?;assert!(a.spawn_egg_active()&&!a.equine_egg_active());
    #[cfg(feature="qa-general81-ordinary-composite")] {assert!(!a.ordinary_armadillo_world()&&!a.ordinary_armadillo_leash_allowed());}
    assert!(a.horses.equine_archive(&a.items).unwrap().is_empty());assert!(a.horses.records().iter().all(|h|!equine_ids.contains(&h.id)));
    assert_eq!(a.mobs.iter().filter(|m|m.kind==MobKind::Parrot).count(),1);
    assert_eq!(a.mobs.iter().filter(|m|m.kind==MobKind::Ocelot).count(),1);
    assert_eq!(a.mobs.iter().filter(|m|m.kind==MobKind::Creeper&&m.creeper_egg_body()).count(),1);
    assert_eq!(a.world.egg_spawner_clocks.len(),2);assert!(!crate::save::mycelium_profile::voxels(&a.world).unwrap().is_empty());
    assert!(!a.qa_room_item_visible(spawn_egg::SKELETON_HORSE));
    menu_save_title(&mut a)?;assert_eq!(read(&equine.save_path)?,eq_before_farm);let farm_before_equine=read(&farm.save_path)?;
    menu_open_impl(&mut a,NAME,&equine.save_path,false)?;assert!(a.equine_egg_active()&&!a.spawn_egg_active());
    #[cfg(feature="qa-general81-ordinary-composite")] {assert!(!a.ordinary_armadillo_world()&&!a.ordinary_armadillo_leash_allowed());}
    assert_eq!(a.horses.records().iter().map(|h|h.id).collect::<Vec<_>>(),equine_ids);
    assert!(a.mobs.iter().all(|m|!matches!(m.kind,MobKind::Parrot|MobKind::Ocelot|MobKind::Creeper)));
    assert!(a.world.egg_spawner_clocks.is_empty()&&crate::save::mycelium_profile::voxels(&a.world).unwrap().is_empty());
    assert!(!a.qa_room_item_visible(spawn_egg::PARROT)&&!a.qa_room_item_visible(spawn_egg::OCELOT)&&!a.qa_room_item_visible(spawn_egg::CREEPER));
    menu_save_title(&mut a)?;assert_eq!(read(&farm.save_path)?,farm_before_equine);
    for (path,bytes) in untouched{assert_eq!(read(&path)?,bytes);}
    #[cfg(feature="qa-general81-ordinary-composite")]
    {
        // Existing ordinary control was created by the equine process,
        // sharing the installed root's signed marker files. No signed
        // roots alone may deny ordinary use. Exercise real shell switching
        // and ensure old cached admission does not survive a new room.
        let control=crate::shell::list_worlds(&root.join("mundos")).into_iter()
            .find(|e|e.name=="Equine egg control").ok_or("ordinary control ausente")?;
        let farm_before=read(&farm.save_path)?;let equine_before=read(&equine.save_path)?;
        menu_open_impl(&mut a,&control.name,&control.save_path,false)?;
        assert!(!a.spawn_egg_active()&&!a.equine_egg_active());
        assert!(a.ordinary_armadillo_world()&&a.ordinary_armadillo_leash_allowed());
        menu_save_title(&mut a)?;
        menu_open_impl(&mut a,&farm.name,&farm.save_path,false)?;
        assert!(a.spawn_egg_active()&&!a.equine_egg_active());
        assert!(!a.ordinary_armadillo_world()&&!a.ordinary_armadillo_leash_allowed());
        // Only open the farm for this scope witness; do not rewrite it.
        assert_eq!(read(&equine.save_path)?,equine_before);
        assert_eq!(read(&farm.save_path)?,farm_before);
        println!("G81_ORDINARY_SCOPE_MENU_OK signed_off=4 shared_root_ordinary_on=1 cached_boundary=1 sibling_save_exact=2");
    }
    println!("GENERAL80_COMBINED_MENU_SCOPE_OK shared_root=1 actual_farm_three_adults=3 actual_equine=2 same_app_switch=2 two_cages=1 mycelium=1 prior_room_unchanged=1 untouched_rooms=1 original_animal_authority_distinct=1");Ok(())
}
