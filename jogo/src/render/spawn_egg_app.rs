//! Signed first five actual native spawn eggs; user can use the normal
//! creative tab and survival hotbar. No positive room state leaks elsewhere.
use super::*;
use crate::{spawn_egg,spawn_egg_farm::{self,Site},save::PlayerSave,shell::create_world_entry};
use std::io::Write;
const ROOT:&str="spawn-egg-bancada.cfg";const SCENE:&str="spawn-egg-cena.cfg";
const ROOT_SIGN:&[u8]=b"TECHCRAFT SPAWN EGG DISPOSABLE ROOT 1\n";const SCENE_SIGN:&[u8]=b"TECHCRAFT SPAWN EGG ROOM 1\n";
const NAME:&str="Ovos de geração - animais";
const SEED:u64=crate::save::spawn_egg_profile::SEED;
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
pub(super) fn claims(path:&Path)->bool{path.parent().is_some_and(|p|p.join(SCENE).symlink_metadata().is_ok())||save::spawn_egg_header(path)}
pub(super) fn signed(path:&Path)->bool{
    let Some(parent)=path.parent()else{return false};let Some(root)=crate::launch_root::ordinary_end_root()else{return false};let slug=crate::shell::sanitize_world_name(NAME);
    marker(&root.join(ROOT),ROOT_SIGN)&&marker(&parent.join(SCENE),SCENE_SIGN)&&plain(&root.join("mundos"),true)&&plain(parent,true)&&plain(path,false)
        &&java_end_runtime::ordinary_path(path)&&parent.file_name().and_then(|n|n.to_str())==Some(slug.as_str())
        &&path.file_name().and_then(|n|n.to_str())==Some(crate::shell::WORLD_SAVE_FILE)
        &&parent.canonicalize().ok()==root.join("mundos").join(slug).canonicalize().ok()
        &&!["equine-egg-cena.cfg","skeleton-trap-cena.cfg","equine-cargo-cena.cfg","equine-breed-cena.cfg","donkey-natural-cena.cfg","equine-ride-cena.cfg","ocelot-cena.cfg","ocelot-breed-cena.cfg","ocelot-natural-cena.cfg","parrot-cena.cfg","parrot-natural-cena.cfg","parrot-wander-cena.cfg","goat-ram-cena.cfg","goat-repeat-cena.cfg","goat-horn-cena.cfg","geral58-cena.cfg","geral59-cena.cfg","geral60-cena.cfg","geral61-cena.cfg","geral62-cena.cfg","armadillo-scute-cena.cfg","armadillo-growth-cena.cfg"].into_iter().any(|n|parent.join(n).symlink_metadata().is_ok())
}
pub(super) fn visual_root_authenticated()->bool{crate::launch_root::ordinary_end_root().is_some_and(|r|marker(&r.join(ROOT),ROOT_SIGN))}
pub(super) fn prepare_open(path:&Path)->Result<bool,String>{
    #[cfg(feature="qa-normal-cow-playable-room")]
    if crate::save::normal_egg_profile::app_fixture_playable()&&(!crate::save::normal_egg_profile::app_fixture_owns(path)||!crate::save::normal_egg_profile::header(path)){
        return Err("Use apenas a sala vaca normal descartável autorizada".into())
    }
    #[cfg(feature="qa-normal-egg-owner-schema")]
    if crate::save::normal_egg_profile::header(path){
        #[cfg(all(any(test,feature="qa-normal-cow-playable-room"),feature="qa-normal-egg-cow-fixture"))]
        {return crate::save::normal_egg_profile::app_fixture_read(path).map(|_|false).map_err(|e|e.to_string());}
        #[cfg(not(all(any(test,feature="qa-normal-cow-playable-room"),feature="qa-normal-egg-cow-fixture")))]
        {return Err("Origem de ovo normal ainda exige fixture explícita".into());}
    }
    #[cfg(feature="qa-skeleton-egg-app")] if equine_egg_app::claims(path){return equine_egg_app::prepare_open(path);}
    if !claims(path){return Ok(false)}
    if !signed(path){return Err("SEG1 fora da bancada descartável assinada".into())}
    let g=save::game_from_bytes(&std::fs::read(path).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
    #[cfg(all(feature="qa-spawn-egg-spawner-profile",not(feature="qa-spawn-egg-spawner-app")))] if !g.world.egg_spawner_clocks.is_empty(){return Err("Gerador selecionado exige executável de gerador".into())}
    #[cfg(feature="qa-spawn-egg-spawner-app")] if !g.world.egg_spawner_clocks.is_empty(){let Some(clock)=g.world.native_clock else{return Err("Gerador sem relógio nativo".into())};if g.world.egg_spawner_clocks.values().any(|c|c.last_tick!=clock.simulated_ticks()){return Err("Gerador e relógio sem a mesma fronteira concluída".into())}}
    #[cfg(feature="qa-parrot-egg-native")] if !crate::save::spawn_egg_profile::parrot_claims_valid(&g){return Err("Papagaio com identidade fora dos ovos nativos".into());}
    if g.base_seed!=SEED||g.world.seed!=SEED||g.dimension!=Dimension::Overworld||g.player.is_none(){
        return Err("Estado incompatível com a bancada dos ovos".into());
    }
    #[cfg(feature="qa-ocelot-egg-native")] if !crate::save::spawn_egg_profile::ocelot_claims_valid(&g){return Err("Jaguatirica de ovo fora do contador assinado".into());}
    Ok(true)
}
fn room_origin()->(i32,i32){
    for n in 0..64{
        let x=n*64;let z=0;let biome=crate::biome::biome_at(SEED,x+20,z+8);
        if biome==crate::biome::Biome::Mountains{continue;}
        #[cfg(feature="qa-spawn-egg-extended-stations")]
        if matches!(biome,crate::biome::Biome::Ocean|crate::biome::Biome::DeepOcean)
            ||matches!(crate::biome::biome_at(SEED,x+32,z+8),crate::biome::Biome::Ocean|crate::biome::Biome::DeepOcean){continue;}
        return(x,z)
    }
    (0,0)
}
fn p(x:f32,y:f32,z:f32)->Vec3{let(a,b)=room_origin();Vec3::new(x+a as f32,y,z+b as f32)}
fn cell(x:i32,y:i32,z:i32)->IVec3{let(a,b)=room_origin();IVec3::new(x+a,y,z+b)}
fn aim(a:&mut App,feet:Vec3,target:Vec3){
    a.player.pos=feet;let d=target-a.player.eye();a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));a.player.vel=Vec3::ZERO;a.player.on_ground=true;
}
pub(super) fn signed_room_item(id:crate::item::ItemId)->bool{
    #[cfg(feature="qa-mycelium-native")]
    if id==crate::mycelium_native::ITEM{return true}
    spawn_egg::catalog_by_item(id).is_some()
}
impl App{
    pub(super) fn qa_room_item_visible(&self,id:crate::item::ItemId)->bool{
        #[cfg(all(test,feature="qa-normal-egg-acquisition"))]
        if spawn_egg::catalog_by_item(id).is_some()&&normal_egg_holder_census::acquisition::active(self){return id==spawn_egg::COW}
        #[cfg(feature="qa-skeleton-egg-app")] if id==spawn_egg::SKELETON_HORSE{return self.equine_egg_active()}
        !signed_room_item(id)||self.spawn_egg_active()
    }
    pub(super) fn egg_tab_active(&self)->bool{
        #[cfg(all(test,feature="qa-normal-egg-acquisition"))]
        if normal_egg_holder_census::acquisition::active(self){return true}
        #[cfg(feature="qa-skeleton-egg-app")] if self.equine_egg_active(){return true;}
        self.spawn_egg_active()
    }
    pub(super) fn spawn_egg_active(&self)->bool{
        self.base_seed==SEED&&self.world.dimension==Dimension::Overworld&&self.spawn_egg_room.as_ref().is_some_and(|r|self.current_world.as_ref().is_some_and(|e|&e.save_path==r))
    }
    pub(super) fn bind_spawn_egg_room(&mut self,path:&Path,active:bool)->Result<(),String>{
        self.spawn_egg_room=None;self.creative_results=None;
        #[cfg(feature="qa-spawn-egg-spawner-app")] self.egg_spawner_spin.clear();
        if self.creative_tab==crate::hud::CreativeTab::SpawnEggs{self.switch_creative_tab(crate::hud::CreativeTab::Building,false);}
        if !active{return Ok(())}
        #[cfg(feature="qa-skeleton-egg-app")] if equine_egg_app::claims(path){
            if !equine_egg_app::signed(path)||self.base_seed!=crate::save::equine_egg_profile::SEED||self.world.dimension!=Dimension::Overworld||!self.horses.equine_stage_active(){return Err("Bancada de ovo de equino inválida".into())}
            self.spawn_egg_room=Some(path.to_path_buf());self.eco=None;self.eco_texto=None;self.slime_scheduler=None;return Ok(());
        }
        if self.base_seed!=SEED||self.world.dimension!=Dimension::Overworld||!signed(path){return Err("Bancada dos ovos inválida".into())}
        if self.gfx.as_ref().is_some_and(|g|g.rabbit_egg_atlas_start.is_none()){
            crate::diag::warn("Ovos: folha selecionada sem margem; a mecânica e o corpo nativo continuam disponíveis.");
        }
        self.spawn_egg_room=Some(path.to_path_buf());self.eco=None;self.eco_texto=None;
        #[cfg(feature="qa-slime-scheduler-native")] {self.slime_scheduler=None;}
        #[cfg(feature="qa-ocelot-egg-native")] self.bind_ocelot_egg(path)?;
        Ok(())
    }
    pub(super) fn spawn_egg_save_scope(&self)->bool{
        #[cfg(all(test,feature="qa-normal-egg-finalized-app"))]
        let finalized_attempt=self.b4c_save_attempt_active();
        #[cfg(not(all(test,feature="qa-normal-egg-finalized-app")))]
        let finalized_attempt=false;
        #[cfg(all(test,feature="qa-normal-egg-acquisition"))]
        if !normal_egg_holder_census::acquisition::can_save(self){
            #[cfg(all(test,feature="qa-normal-egg-stock-checkpoint"))]
            if !self.b3b_save_attempt_active()&&!finalized_attempt{return false}
            #[cfg(not(all(test,feature="qa-normal-egg-stock-checkpoint")))]
            return false;
        }
        #[cfg(all(any(test,feature="qa-normal-cow-playable-room"),feature="qa-normal-egg-cow-fixture"))]
        if crate::save::normal_egg_profile::app_fixture_active(){return self.normal_cow_fixture_can_save()}
        #[cfg(feature="qa-normal-egg-cow-fixture")]
        if !finalized_attempt&&self.mobs.iter().chain(self.inactive.iter().flat_map(|d|&d.mobs)).any(|m|m.normal_cow_marker().is_some()){return false}

        let owned=self.spawn_egg_room.as_ref().is_some_and(|path|self.current_world.as_ref().is_some_and(|e|&e.save_path==path));
        if owned{
            #[cfg(feature="qa-skeleton-egg-app")] if self.equine_egg_active(){return self.current_world.as_ref().is_some_and(|e|equine_egg_app::signed(&e.save_path))}
            #[cfg(feature="qa-creeper-egg-direct")] if self.inactive.iter().any(|d|d.mobs.iter().any(Mob::creeper_egg_body)){return false;}
            #[cfg(feature="qa-general79-composite")] if self.mobs.iter().any(|m|m.creeper_egg_body()&&!crate::save::spawn_egg_profile::parrot_id(m.id,self.survival.use_counter)){return false;}
            #[cfg(feature="qa-spawn-egg-spawner-app")] if !self.world.egg_spawner_valid()||self.world.egg_spawner_clocks.values().any(|c|self.native_clock.is_none_or(|n|c.last_tick!=n.simulated_ticks()))||self.inactive.iter().any(|d|!d.world.egg_spawner_clocks.is_empty()){return false}
            return self.spawn_egg_active()&&self.current_world.as_ref().is_some_and(|e|signed(&e.save_path))
        }
        #[cfg(feature="qa-spawn-egg-spawner-app")] if !self.world.egg_spawner_clocks.is_empty()||self.inactive.iter().any(|d|!d.world.egg_spawner_clocks.is_empty()){return false;}
        #[cfg(feature="qa-creeper-egg-direct")]
        if self.mobs.iter().chain(self.inactive.iter().flat_map(|d|&d.mobs)).any(Mob::creeper_egg_body){return false;}
        #[cfg(feature="qa-mycelium-native")]
        if !crate::save::mycelium_profile::voxels(&self.world).is_some_and(|v|v.is_empty())
            ||self.inactive.iter().any(|d|!crate::save::mycelium_profile::voxels(&d.world).is_some_and(|v|v.is_empty())){return false}
        !self.mobs.iter().chain(self.inactive.iter().flat_map(|d|&d.mobs)).any(Mob::egg_spawned)
            &&!self.survival.inventory.slots.iter().flatten().any(|s|{
                #[cfg(all(test,feature="qa-normal-egg-stock-checkpoint"))]
                if s.item==spawn_egg::COW&&(self.b3b_save_attempt_active()||finalized_attempt){return false}
                signed_room_item(s.item)
            })
            &&!self.survival.offhand().is_some_and(|s|{
                #[cfg(all(test,feature="qa-normal-egg-stock-checkpoint"))]
                if s.item==spawn_egg::COW&&(self.b3b_save_attempt_active()||finalized_attempt){return false}
                signed_room_item(s.item)
            })
    }
    #[cfg(feature="qa-spawn-egg-dispenser")]
    pub(super) fn dispense_spawn_egg(&mut self,p:IVec3,slot:usize,one:ItemStack)->bool{
        if !self.spawn_egg_active(){return false}
        let Some(counter)=self.survival.use_counter.checked_add(1).filter(|&v|v<(1u64<<45))else{return false};
        let id=0x0000_6800_0000_0001u64+(counter<<1);
        let mut draw=crate::slime_spawn::SchedulerRandom::for_chunk(self.base_seed^id,self.farm_clock,ChunkPos::from_world(p.x,p.z));
        if spawn_egg_farm::dispenser_body(&self.world,&mut self.mobs,p,slot,one,id,self.farm_clock,256,&mut draw).is_ok(){self.survival.use_counter=counter;true}else{false}
    }
    pub(super) fn use_spawn_egg_crosshair(&mut self){
        #[cfg(all(test,feature="qa-normal-egg-finalized-app"))]
        if self.b4c_use_click(){return}
        #[cfg(all(test,feature="qa-normal-egg-acquisition"))]
        if normal_egg_holder_census::acquisition::observe_click(self){return}
        #[cfg(all(test,feature="qa-normal-egg-placement-contract"))]
        if self.b4a_observe_click(){return}
        #[cfg(all(any(test,feature="qa-normal-cow-playable-room"),feature="qa-normal-egg-cow-fixture"))]
        if crate::save::normal_egg_profile::app_fixture_active(){self.normal_cow_fixture_click();return;}

        #[cfg(feature="qa-skeleton-egg-app")] if self.held_stack().is_some_and(|s|s.item==spawn_egg::SKELETON_HORSE){if self.equine_egg_active(){self.use_equine_egg_crosshair();}return}
        if !self.spawn_egg_active(){return}
        let Ok(site)=spawn_egg_farm::ray_site(&self.world,&self.mobs,self.survival.mode,self.player.eye(),self.player.look_dir())else{return};
        #[cfg(feature="qa-spawn-egg-spawner-app")]
        if let Site::Block{clicked,..}=site{if self.world.get_block(clicked)==crate::block::EGG_CONFIGURED_SPAWNER{
            let key=World::egg_spawner_key(clicked);if let Some(mut c)=self.world.egg_spawner_clocks.get(&key).copied(){if c.configure(&self.world,&mut self.survival.inventory,self.survival.mode){self.world.egg_spawner_clocks.insert(key,c);}}return;
        }}
        let Some(counter)=self.survival.use_counter.checked_add(1).filter(|&v|v<(1u64<<45))else{return};
        let id=0x0000_6800_0000_0001u64+(counter<<1);
        let at=match site{Site::Block{clicked,..}=>clicked,Site::LiquidSource(at)=>at,Site::Offspring{parent}=>match self.mobs.iter().find(|m|m.id==parent){Some(m)=>m.pos.block_pos(),None=>return},#[cfg(feature="qa-spawn-egg-dispenser")] Site::Dispenser{..}=>return};
        let mut draw=crate::slime_spawn::SchedulerRandom::for_chunk(self.base_seed^id,self.farm_clock,ChunkPos::from_world(at.x,at.z));
        #[cfg(feature="qa-creeper-egg-direct")]
        if self.survival.inventory.held().is_some_and(|s|s.item==spawn_egg::CREEPER){
            if spawn_egg_farm::use_creeper_egg(&self.world,&mut self.mobs,&mut self.survival.inventory,self.survival.mode,site,id,256,&mut draw).is_ok(){
                self.survival.use_counter=counter;
            }
            return;
        }
        if let Ok(receipt)=spawn_egg_farm::use_egg(&self.world,&mut self.mobs,&mut self.survival.inventory,self.survival.mode,site,id,self.farm_clock,256,&mut draw){
            self.survival.use_counter=counter;if receipt.baby{self.farm_active=true;}
        }
    }
}
pub fn prepare_spawn_egg_stage(root:&Path)->Result<(),String>{
    if !root.is_absolute(){return Err("raiz absoluta nova".into())}
    std::fs::create_dir(root).map_err(|e|e.to_string())?;put(&root.join(ROOT),ROOT_SIGN)?;
    let(a,b)=room_origin();let mut w=World::new(SEED);w.generate_area(ChunkPos::from_world(a+16,b+16),3);
    for x in 0..40{for z in 0..40{for y in 217..227{w.set_block_quiet(cell(x,y,z),if y==219{crate::block::GRASS}else{crate::block::AIR});}}}
    w.set_block_quiet(cell(12,219,8),crate::block::STONE_SLAB_BOTTOM);
    for x in 15..18{for z in 5..10{for y in 218..222{w.set_block_quiet(cell(x,y,z),if y==218{crate::block::STONE}else{crate::block::WATER});}}}
    for z in 4..11{for y in 218..222{w.set_block_quiet(cell(14,y,z),crate::block::STONE);w.set_block_quiet(cell(18,y,z),crate::block::STONE);}}
    for x in 15..18{for y in 218..222{w.set_block_quiet(cell(x,y,4),crate::block::STONE);w.set_block_quiet(cell(x,y,10),if y<=220{crate::block::STONE}else{crate::block::AIR});}}
    #[cfg(feature="qa-spawn-egg-spawner-app")]
    {
        let clock=crate::native_world_clock::Clock::from_parts(6000,0,0,true).map_err(|_|"relógio do gerador")?;
        if !crate::native_world_clock::prepare_ordinary_preview(&mut w,clock){return Err("relógio inválido".into())}
        if !w.place_egg_spawner_qa(cell(32,220,8),clock.simulated_ticks()){return Err("gerador nativo não criado".into())}
    }
    #[cfg(feature="qa-spawn-egg-dispenser")]
    {
        let machine=cell(24,220,8);let lever=cell(24,220,9);w.set_block_quiet(machine,crate::dispenser::block(crate::dispenser::State{kind:crate::dispenser::Kind::Dispenser,facing:0,triggered:false}));w.set_block_quiet(lever,crate::block::LEVER_OFF);
        let reg=ItemRegistry::new();if !crate::dispenser::prepare_inventory_slot_qa(&mut w,machine,0,ItemStack::new(&reg,spawn_egg::PIG,2),&reg){return Err("ejetor de ovos não preparado".into())}
    }
    w.relight_area(ChunkPos::from_world(a+16,b+16));
    let reg=crate::item::ItemRegistry::new();let mut st=SurvivalState::new();st.mode=GameMode::Survival;
    for(i,id)in [spawn_egg::COW,spawn_egg::SHEEP,spawn_egg::CHICKEN,spawn_egg::RABBIT,spawn_egg::PIG].into_iter().enumerate(){st.inventory.slots[i]=Some(ItemStack::new(&reg,id,5));}
    #[cfg(feature="qa-spawn-egg-mooshroom")] {st.inventory.slots[6]=Some(ItemStack::new(&reg,spawn_egg::MOOSHROOM,5));}
    #[cfg(feature="qa-spawn-egg-polar-bear")] {st.inventory.slots[7]=Some(ItemStack::new(&reg,spawn_egg::POLAR_BEAR,5));}
    #[cfg(feature="qa-spawn-egg-goat-native")] {st.inventory.slots[8]=Some(ItemStack::new(&reg,spawn_egg::GOAT,5));}
    #[cfg(feature="qa-parrot-egg-native")] {st.inventory.slots[13]=Some(ItemStack::new(&reg,spawn_egg::PARROT,5));}
    #[cfg(feature="qa-ocelot-egg-native")] {st.inventory.slots[14]=Some(ItemStack::new(&reg,spawn_egg::OCELOT,5));}
    #[cfg(feature="qa-creeper-egg-direct")] {st.inventory.slots[15]=Some(ItemStack::new(&reg,spawn_egg::CREEPER,5));}
    let feet=p(8.5,220.,10.5);let d=p(8.5,219.99,8.5)-(feet+Vec3::new(0.,1.62,0.));
    let player=PlayerSave::new(feet,(-d.x).atan2(-d.z),d.y.atan2(d.x.hypot(d.z)),feet,st);
    let e=create_world_entry(&root.join("mundos"),NAME,SEED,GameMode::Survival.name()).map_err(|e|e.to_string())?;
    let bytes=save::game_to_bytes(&w,Some(&player),&HashMap::new());save::game_from_bytes(&bytes).map_err(|e|e.to_string())?;
    put(&e.save_path,&bytes)?;put(&e.dir.join(SCENE),SCENE_SIGN)?;
    #[cfg(feature="qa-general75-combined")]
    {let(a,b)=room_origin();let guide=format!("Sala Ovos de geração - animais\nGerador de criaturas: X={} Y=220 Z={}\nEjetor: X={} Y=220 Z={} (alavanca Z={})\nColoque ovo de vaca/porco no gerador; aproxime-se 16 blocos e aguarde a onda.\nOvo de coguvaca no slot 7; clique no chão e depois no adulto.\nOvo de urso polar em 8 e cabra em 9 quando disponíveis.\n",a+32,b+8,a+24,b+8,b+9);put(&root.join("OVOS-COORDENADAS.txt"),guide.as_bytes())?;}
    println!("SPAWN_EGG_STAGE_OK actual_world=1 actual_held5=1 pool_and_slab=1");Ok(())
}
fn mid(r:(f32,f32,f32,f32))->(f32,f32){((r.0+r.2)*0.5,(r.1+r.3)*0.5)}
pub fn spawn_egg_open_proof()->Result<(),String>{
    let root=crate::launch_root::ordinary_end_root().ok_or("ordinary root")?;
    if !marker(&root.join("qa-spawn-egg-proof.txt"),b"TECHCRAFT SPAWN EGG DISPOSABLE PROCESS 1\n"){return Err("disposable marker required".into())}
    let e=crate::shell::list_worlds(&root.join("mundos")).into_iter().find(|e|e.name==NAME).ok_or("room missing")?;
    let open=||->Result<Box<App>,String>{let mut a=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("spawn-egg-audio.cfg"))));
        assert!(!a.spawn_egg_active());a.current_world=Some(e.clone());a.load_save_from(&e.save_path)?;a.screen=ShellScreen::Playing;a.grabbed=true;a.loading=None;a.ui_open=false;a.player.on_ground=true;a.reset_streaming_around_player();Ok(a)};
    let mut a=open()?;assert!(a.spawn_egg_active());assert!(a.mobs.is_empty());
    let counter=a.survival.use_counter;let initial=a.survival.inventory.held().unwrap().count;
    aim(&mut a,p(8.5,220.,10.5),p(8.5,219.99,8.5));a.use_right(true);
    assert_eq!(a.mobs.len(),1);assert_eq!(a.mobs[0].kind,MobKind::Cow);assert_eq!(a.mobs[0].pos,p(8.5,220.,8.5));assert_eq!(a.survival.inventory.held().unwrap().count,initial-1);
    let parent=a.mobs[0].pos;aim(&mut a,p(8.5,220.,10.5),parent+Vec3::new(0.,0.7,0.));a.use_right(true);
    assert_eq!(a.mobs.len(),2);assert!(a.mobs[1].is_juvenile());assert_eq!(a.mobs[1].pos,parent);assert_eq!(a.survival.use_counter,counter+2);
    a.use_right(false);assert_eq!(a.mobs.len(),2);
    a.toggle_mode();assert!(a.survival.mode.is_creative());a.open_ui(2,2);
    let layout=creative_layout(a.aspect());a.mouse_ndc=mid(crate::hud::CreativeTab::SpawnEggs.rect(layout.panel));a.creative_click(false);
    assert_eq!(a.creative_tab,crate::hud::CreativeTab::SpawnEggs);let offers=a.creative_filtered();assert_eq!(offers.len(),spawn_egg::EGGS.len());
    let pig=offers.iter().position(|o|*o==CreativeOffer::Item(spawn_egg::PIG)).ok_or("porco na aba")?;a.mouse_ndc=mid(layout.catalog[pig]);a.creative_click(false);assert_eq!(a.cursor_stack.unwrap().item,spawn_egg::PIG);assert_eq!(a.cursor_stack.unwrap().count,64);
    a.mouse_ndc=mid(layout.inventory[5]);a.creative_click(false);assert_eq!(a.survival.inventory.slots[5].unwrap().count,64);a.close_ui();a.survival.inventory.set_selected(5);
    aim(&mut a,p(12.5,220.,10.5),p(12.5,219.49,8.5));a.use_right(true);
    assert_eq!(a.mobs.len(),3);assert_eq!(a.mobs[2].kind,MobKind::Pig);assert_eq!(a.mobs[2].pos,p(12.5,219.5,8.5));assert_eq!(a.survival.inventory.held().unwrap().count,64);
    aim(&mut a,p(16.5,220.,11.5),p(16.5,221.5,8.5));let site=spawn_egg_farm::ray_site(&a.world,&a.mobs,a.survival.mode,a.player.eye(),a.player.look_dir()).map_err(|e|format!("pool ray {e:?}"))?;
    assert!(matches!(site,Site::LiquidSource(_)),"actual pool source {site:?}");a.use_right(true);assert_eq!(a.mobs.len(),4);assert_eq!(a.survival.inventory.held().unwrap().count,64);
    a.toggle_mode();a.survival.inventory.set_selected(3);aim(&mut a,p(20.5,220.,10.5),p(20.5,219.99,8.5));a.use_right(true);
    assert_eq!(a.mobs.len(),5);let rabbit=a.mobs[4].egg_rabbit_variant().ok_or("native rabbit variant missing")?;
    #[cfg(feature="qa-spawn-egg-mooshroom")]
    {a.survival.inventory.set_selected(6);aim(&mut a,p(22.5,220.,10.5),p(22.5,219.99,8.5));a.use_right(true);let pos=a.mobs.last().ok_or("coguvaca ausente")?.pos;assert_eq!(a.mobs.last().unwrap().kind,MobKind::MooshroomRed);
        aim(&mut a,p(22.5,220.,10.5),pos+Vec3::new(0.,0.7,0.));a.use_right(true);assert!(a.mobs.last().is_some_and(|m|m.kind.is_mooshroom()&&m.is_juvenile()));assert_eq!(a.survival.inventory.held().unwrap().count,3);println!("SPAWN_EGG_MOOSHROOM_APP_OK actual_red_adult=1 same_type_child=1");}
    #[cfg(feature="qa-mooshroom-egg-stew")]
    {a=mooshroom_egg_stew_app(a,&open,None,None)?;}
    #[cfg(feature="qa-spawn-egg-polar-bear")]
    {
        a.survival.inventory.set_selected(7);aim(&mut a,p(28.5,220.,22.5),p(28.5,219.99,20.5));a.use_right(true);
        let bear=a.mobs.last().ok_or("urso polar ausente")?;let pos=bear.pos;assert_eq!(bear.kind,MobKind::PolarBear);assert_eq!(bear.def().half_width,0.7);assert_eq!(bear.def().height,1.4);
        aim(&mut a,p(28.5,220.,22.5),pos+Vec3::new(0.,0.7,0.));a.use_right(true);
        let child=a.mobs.last().ok_or("filhote de urso polar ausente")?;assert!(child.kind==MobKind::PolarBear&&child.is_juvenile());assert_eq!(child.def().half_width,0.35);assert_eq!(child.def().height,0.7);
        assert_eq!(a.survival.inventory.held().unwrap().count,3);
        println!("SPAWN_EGG_POLAR_BEAR_APP_OK actual_adult=1 actual_child=1 survival_debit=2 authoritative_body=1");
    }
    #[cfg(feature="qa-spawn-egg-goat-native")]
    {
        a.survival.inventory.set_selected(8);aim(&mut a,p(30.5,220.,29.5),p(30.5,219.99,27.5));a.use_right(true);
        let goat=a.mobs.last().ok_or("cabra ausente")?;let pos=goat.pos;assert_eq!(goat.kind,MobKind::Goat);assert!(matches!(goat.goat_source_horn_mask(),Some(1|2|3)));
        aim(&mut a,p(30.5,220.,29.5),pos+Vec3::new(0.,0.65,0.));a.use_right(true);
        let child=a.mobs.last().ok_or("filhote de cabra ausente")?;assert!(child.kind==MobKind::Goat&&child.is_juvenile());assert_eq!(child.goat_source_horn_mask(),Some(0));assert_eq!(child.def().damage,1.);
        assert_eq!(a.survival.inventory.held().unwrap().count,3);
        println!("SPAWN_EGG_GOAT_APP_OK actual_adult=1 actual_child=1 source_side_and_age=1 survival_debit=2");
    }
    let before=crate::farm_save::snapshot(&a.mobs,a.farm_clock);let inv=a.survival.inventory.slots;let count=a.survival.use_counter;
    assert!(a.save_game(),"{}",a.error_message);drop(a);let mut a=open()?;
    assert_eq!(crate::farm_save::snapshot(&a.mobs,a.farm_clock),before);assert_eq!(a.survival.inventory.slots,inv);assert_eq!(a.survival.use_counter,count);assert_eq!(a.mobs.iter().find(|m|m.kind==MobKind::Rabbit).unwrap().egg_rabbit_variant(),Some(rabbit));
    #[cfg(feature="qa-spawn-egg-dispenser")] {
        use crate::dispenser::{self,Kind,State};
        let machine=cell(24,220,8);let lever=cell(24,220,9);
        assert_eq!(a.world.get_block(machine),dispenser::block(State{kind:Kind::Dispenser,facing:0,triggered:false}));assert_eq!(a.world.get_block(lever),crate::block::LEVER_OFF);
        assert_eq!(a.world.dispensers.inventories[&machine].slots[0].unwrap().count,2);
        assert_eq!(a.redstone.toggle_lever(&mut a.world,lever),Some(true));a.tick_scoped_redstone(0.05);
        let old=a.mobs.len();assert!(a.save_game(),"{}",a.error_message);drop(a);a=open()?;
        for _ in 0..5{a.tick_scoped_redstone(0.05);}
        assert_eq!(a.mobs.len(),old+1);assert_eq!(a.world.dispensers.inventories[&machine].slots[0].unwrap().count,1);
        for _ in 0..6{a.tick_scoped_redstone(0.05);}assert_eq!(a.mobs.len(),old+1);
        assert!(a.save_game(),"{}",a.error_message);drop(a);a=open()?;assert_eq!(a.mobs.len(),old+1);assert_eq!(a.world.dispensers.inventories[&machine].slots[0].unwrap().count,1);
        println!("SPAWN_EGG_DISPENSER_APP_OK actual_powered_machine=1 cold_pending=1 one_native_body=1 one_debit=1 no_replay=1");
    }
    #[cfg(feature="qa-spawn-egg-spawner-app")] {a=spawner_app_proof(a,&open)?;}
    #[cfg(feature="qa-spawn-egg-extended-stations")]
    {a=extended_station_app_proof(a,&open)?;}
    #[cfg(feature="qa-parrot-egg-native")] {
        if a.survival.mode.is_creative(){a.toggle_mode();}
        a.survival.inventory.slots.swap(5,13);a.survival.inventory.set_selected(5);
        aim(&mut a,p(10.5,220.,32.5),p(10.5,219.99,30.5));let seq=a.survival.use_counter;
        a.use_right(true);let bird=a.mobs.last().ok_or("papagaio ausente")?;
        assert_eq!(bird.kind,MobKind::Parrot);assert!(!bird.is_juvenile());assert!(!bird.farm_kept);assert!(!bird.parrot_tamed);
        assert_eq!(a.survival.use_counter,seq+1);assert_eq!(a.survival.inventory.held().unwrap().count,4);
        let id=bird.id;let pos=bird.pos;let variant=bird.parrot_variant;
        aim(&mut a,p(10.5,220.,32.5),pos+Vec3::new(0.,0.45,0.));a.use_right(true);
        assert_eq!(a.survival.use_counter,seq+1);assert_eq!(a.survival.inventory.held().unwrap().count,4);
        assert!(a.save_game(),"{}",a.error_message);drop(a);a=open()?;
        let birds=crate::parrot_archive::snapshot(&a.mobs);assert_eq!(birds.len(),1);assert_eq!(birds[0].body.id,id);assert_eq!(birds[0].variant,variant);
        assert_eq!(a.survival.inventory.held().unwrap().count,4);assert_eq!(a.survival.use_counter,seq+1);
        println!("PARROT_EGG_APP_OK direct_adult=1 exact_variant=1 one_debit=1 offspring_refused=1 cold_native_identity=1");
    }
    #[cfg(feature="qa-ocelot-egg-native")] {
        a.survival.inventory.slots.swap(5,14);a.survival.inventory.set_selected(5);
        aim(&mut a,p(16.5,220.,32.5),p(16.5,219.99,30.5));let seq=a.survival.use_counter;
        a.use_right(true);let cat=a.mobs.last().ok_or("jaguatirica ausente")?;assert_eq!(cat.kind,MobKind::Ocelot);assert!(!cat.ocelot_trusting&&!cat.farm_kept&&!cat.is_juvenile());
        assert_eq!(a.survival.use_counter,seq+1);assert_eq!(a.survival.inventory.held().unwrap().count,4);let id=cat.id;let pos=cat.pos;
        let mut mesh=Vec::new();a.mob_vertices(&mut mesh,cat);assert!(!mesh.is_empty());
        aim(&mut a,p(16.5,220.,32.5),pos+Vec3::new(0.,0.35,0.));a.use_right(true);assert_eq!(a.survival.use_counter,seq+1);assert_eq!(a.survival.inventory.held().unwrap().count,4);
        a.toggle_mode();assert!(a.survival.mode.is_creative());a.open_ui(2,2);let layout=creative_layout(a.aspect());a.mouse_ndc=mid(crate::hud::CreativeTab::SpawnEggs.rect(layout.panel));a.creative_click(false);
        let index=a.creative_filtered().iter().position(|o|*o==CreativeOffer::Item(spawn_egg::OCELOT)).ok_or("jaguatirica na aba")?;a.mouse_ndc=mid(layout.catalog[index]);a.creative_click(false);assert_eq!(a.cursor_stack.unwrap().item,spawn_egg::OCELOT);a.mouse_ndc=mid(layout.inventory[5]);a.creative_click(false);a.close_ui();a.survival.inventory.set_selected(5);
        let held=a.survival.inventory.held();aim(&mut a,p(20.5,220.,32.5),p(20.5,219.99,30.5));a.use_right(true);assert_eq!(a.mobs.last().unwrap().kind,MobKind::Ocelot);assert_eq!(a.survival.use_counter,seq+2);assert_eq!(a.survival.inventory.held(),held);
        a.toggle_mode();let cats=crate::ocelot_record::snapshot(&a.mobs);assert_eq!(cats.len(),2);assert!(cats.iter().any(|c|c.body.id==id));assert!(a.save_game(),"{}",a.error_message);drop(a);a=open()?;assert_eq!(crate::ocelot_record::snapshot(&a.mobs),cats);assert_eq!(a.survival.use_counter,seq+2);
        println!("OCELOT_EGG_APP_OK actual_adult=1 actual_creative=1 exact_debit=1 native_mesh=1 offspring_refused=1 cold_native_identity=2");
    }
    let raw=std::fs::read(&e.save_path).map_err(|e|e.to_string())?;
    #[cfg(feature="qa-spawn-egg-spawner-app")] assert_eq!(save::save_version_of(&raw),Some(crate::save::egg_spawner_profile::VERSION));
    #[cfg(not(feature="qa-spawn-egg-spawner-app"))] assert_eq!(save::save_version_of(&raw),Some(crate::save::spawn_egg_profile::VERSION));
    let foreign=root.join("foreign-egg-proof.dvxl");put(&foreign,&raw)?;assert!(a.load_save_from(&foreign).is_err());assert_eq!(std::fs::read(&foreign).map_err(|e|e.to_string())?,raw);std::fs::remove_file(foreign).map_err(|e|e.to_string())?;
    #[cfg(feature="qa-creeper-egg-direct")]
    {
        a=creeper_egg_app_proof(a,&open)?;
        let raw=std::fs::read(&e.save_path).map_err(|e|e.to_string())?;
        assert_eq!(save::save_version_of(&raw),Some(crate::save::creeper_egg_profile::VERSION));
        let foreign=root.join("foreign-creeper-egg-proof.dvxl");put(&foreign,&raw)?;
        assert!(a.load_save_from(&foreign).is_err());assert_eq!(std::fs::read(&foreign).map_err(|e|e.to_string())?,raw);
        std::fs::remove_file(foreign).map_err(|e|e.to_string())?;
    }
    #[cfg(feature="qa-mycelium-app")]
    {a=mycelium_app_proof(a,&open)?;
        #[cfg(feature="qa-mycelium-small-mushroom")] {a=mycelium_small_mushroom_proof(a,&open)?;}
        #[cfg(feature="qa-mycelium-mooshroom-station")] {a=mycelium_mooshroom_station_app(a,&open)?;}
        let raw=std::fs::read(&e.save_path).map_err(|e|e.to_string())?;
        assert_eq!(save::save_version_of(&raw),Some(crate::save::mycelium_profile::VERSION));
        let foreign=root.join("foreign-mycelium-proof.dvxl");put(&foreign,&raw)?;assert!(a.load_save_from(&foreign).is_err());assert_eq!(std::fs::read(&foreign).map_err(|e|e.to_string())?,raw);std::fs::remove_file(foreign).map_err(|e|e.to_string())?;
    }
    // Native blank world is valid and cannot see or pick any egg in creative.
    let control=create_world_entry(&root.join("mundos"),"Egg scope control",SEED+1,GameMode::Creative.name()).map_err(|e|e.to_string())?;
    let mut st=SurvivalState::new();st.mode=GameMode::Creative;let player=PlayerSave::new(p(8.5,220.,10.5),0.,0.,p(8.5,220.,10.5),st);
    let raw=save::game_to_bytes(&World::new(SEED+1),Some(&player),&HashMap::new());put(&control.save_path,&raw)?;
    a.current_world=Some(control.clone());a.load_save_from(&control.save_path)?;assert!(!a.spawn_egg_active());a.screen=ShellScreen::Playing;a.open_ui(2,2);a.switch_creative_tab(crate::hud::CreativeTab::Search,true);
    assert!(!a.creative_filtered().iter().any(|o|matches!(o,CreativeOffer::Item(id) if signed_room_item(*id))));
    let index=crate::hud::CREATIVE_TABS.iter().position(|t|*t==crate::hud::CreativeTab::SpawnEggs).unwrap();assert!(a.creative_tab_icons()[index].color.is_none());
    println!("SPAWN_EGG_APP_OK actual_creative_tab_and_hotbar=1 survival_debit=3 creative_no_debit=2 same_parent_baby=1 real_block_slab_pool=1 rabbit_variant=1 cold_SEG1=1 foreign_refused=1 ordinary_hidden=1");Ok(())
}

#[cfg(feature="qa-mooshroom-egg-stew")]
fn mooshroom_egg_stew_app(mut a:Box<App>,open:&impl Fn()->Result<Box<App>,String>,parent_override:Option<u64>,witness:Option<&Path>)->Result<Box<App>,String>{
    use crate::{slime_spawn::{SchedulerRandom,NaturalDraws},breeding::AnimalAge,farm_save::FarmExtra};
    assert!(a.spawn_egg_active()&&!a.survival.mode.is_creative());
    let red=a.mobs.iter().find(|m|m.kind==MobKind::MooshroomRed&&!m.is_juvenile()&&parent_override.is_none_or(|id|m.id==id)).ok_or("actual red parent missing")?;
    let pid=red.id;let parent=red.pos;let old=a.survival.use_counter;
    let at=parent.block_pos();let cp=ChunkPos::from_world(at.x,at.z);
    // Deterministic fixture selects a real source draw with rare mutation.
    // No branch result or body injected into the actual egg route.
    let num=(old+1..old+65536).find(|&n|{
        let id=0x0000_6800_0000_0001u64+(n<<1);
        let mut rng=SchedulerRandom::for_chunk(a.base_seed^id,a.farm_clock,cp);
        rng.bounded(crate::mooshroom::MUTATION_CHANCE)==Some(0)
    }).ok_or("fixture did not find source mutation")?;
    a.survival.use_counter=num-1;let id=0x0000_6800_0000_0001u64+(num<<1);
    a.survival.inventory.set_selected(6);let stock=a.survival.inventory.held().ok_or("egg missing")?.count;
    aim(&mut a,p(22.5,220.,10.5),parent+Vec3::new(0.,0.9,0.));
    let ray=spawn_egg_farm::ray_site(&a.world,&a.mobs,a.survival.mode,a.player.eye(),a.player.look_dir()).map_err(|e|format!("mutation ray {e:?}"))?;
    assert!(matches!(ray,Site::Offspring{parent} if parent==pid));
    a.use_right(true);assert_eq!(a.survival.use_counter,num);assert_eq!(a.survival.inventory.held().unwrap().count,stock-1);
    let i=|a:&App|a.mobs.iter().position(|m|m.id==id).expect("actual brown body");
    let child=a.mobs[i(&a)];assert_eq!(child.kind,MobKind::MooshroomBrown);assert!(child.egg_spawned()&&child.is_juvenile());
    let until=match child.breeding{AnimalAge::Juvenile{until}=>until,_=>return Err("child age missing".into())};
    // Test fixture positions the actual born animal in a clear pen, then
    // drives the real farm age transition at its before/at boundary.
    let pos=p(25.5,220.,16.5);let idx=i(&a);a.mobs[idx].pos=pos;
    let flower=crate::vela_corda::flower_item(6);
    a.survival.inventory.slots[1]=Some(ItemStack::new(&a.items,flower,2));a.survival.inventory.set_selected(1);
    aim(&mut a,p(25.5,220.,18.5),pos+Vec3::new(0.,0.4,0.));a.use_right(true);
    assert_eq!(a.survival.inventory.held().unwrap().count,2);assert_eq!(a.mobs[i(&a)].mooshroom_stew,None);
    #[cfg(feature="qa-bovine-juvenile-feed")]
    let until={
        let initial=until-a.farm_clock;assert_eq!(initial,24000);
        a.survival.inventory.slots[3]=Some(ItemStack::new(&a.items,crate::item::ITEM_WHEAT,2));
        a.survival.inventory.set_selected(3);
        aim(&mut a,p(25.5,220.,18.5),pos+Vec3::new(0.,0.4,0.));
        a.use_right(true);
        let grown=match a.mobs[i(&a)].breeding{AnimalAge::Juvenile{until}=>until,_=>return Err("wheat prematurely matured calf".into())};
        assert_eq!(grown-a.farm_clock,21600);
        assert_eq!(a.survival.inventory.held().unwrap().count,1);
        assert!(a.mobs[i(&a)].egg_spawned()&&a.mobs[i(&a)].mooshroom_stew.is_none());
        a.survival.inventory.set_selected(1);
        assert_eq!(a.survival.inventory.held().unwrap().count,2);
        println!("MOOSHROOM_EGG_JUVENILE_WHEAT_OK actual_native_egg_body=1 one_debit=1 age_24000_21600=1 origin_preserved=1 juvenile_flower_refused=1");
        grown
    };
    a.farm_clock=until-1;a.tick_livestock_births();assert!(a.mobs[i(&a)].is_juvenile());
    a.farm_clock=until;a.tick_livestock_births();assert!(!a.mobs[i(&a)].is_juvenile());
    aim(&mut a,p(25.5,220.,18.5),pos+Vec3::new(0.,0.8,0.));a.use_right(true);
    assert_eq!(a.survival.inventory.held().unwrap().count,1);
    let item=a.mobs[i(&a)].mooshroom_stew.ok_or("native pending stew missing")?;
    assert_eq!(crate::vela_corda::stew_effect(item).unwrap().0,crate::alchemy::EffectKind::Regeneration);
    assert!(a.save_game(),"{}",a.error_message);
    #[cfg(not(feature="qa-general79-composite"))] let _=witness;
    #[cfg(feature="qa-general79-composite")]
    if let Some(path)=witness{
        let e=a.current_world.as_ref().ok_or("actual current egg world missing")?;
        let raw=std::fs::read(&e.save_path).map_err(|e|e.to_string())?;
        assert_eq!(save::save_version_of(&raw),Some(crate::save::mycelium_profile::VERSION));
        put(path,&raw)?;
    }
    drop(a);
    let mut a=open()?;assert!(a.mobs[i(&a)].egg_spawned());assert_eq!(a.mobs[i(&a)].mooshroom_stew,Some(item));
    assert!(a.world.farm_records().iter().any(|r|r.id==id&&r.extra==Some(FarmExtra::MooshroomEggStew{item})));
    a.survival.inventory.slots[2]=Some(ItemStack::new(&a.items,crate::item::ITEM_BOWL,2));a.survival.inventory.set_selected(2);
    aim(&mut a,p(25.5,220.,18.5),pos+Vec3::new(0.,0.8,0.));a.use_right(true);
    assert_eq!(a.survival.inventory.count_item(item),1);assert_eq!(a.mobs[i(&a)].mooshroom_stew,None);assert!(a.mobs[i(&a)].egg_spawned());
    assert!(a.save_game(),"{}",a.error_message);drop(a);
    let mut a=open()?;assert!(a.mobs[i(&a)].egg_spawned());assert_eq!(a.mobs[i(&a)].mooshroom_stew,None);
    assert!(a.world.farm_records().iter().any(|r|r.id==id&&r.extra==Some(FarmExtra::SpawnEgg)));
    a.survival.inventory.set_selected(2);aim(&mut a,p(25.5,220.,18.5),pos+Vec3::new(0.,0.8,0.));a.use_right(true);
    assert_eq!(a.survival.inventory.count_item(item),1);assert_eq!(a.survival.inventory.count_item(crate::item::ITEM_MUSHROOM_STEW),1);
    println!("MOOSHROOM_EGG_STEW_APP_OK actual_red_parent_click=1 scripted_source_counter=1 brown_native_child=1 age_boundary=1 flower_juvenile_refused=1 adult_debit=1 FAR6_SEG1_cold=1 egg_origin_preserved=1 no_replay=1");
    Ok(a)
}
pub(super) fn rabbit_vertices(out:&mut Vec<GpuVertex>,mob:&Mob,params:&crate::mob_model::MobModelParams,base:Vec3,scale:f32,light:[f32;2],tint:[f32;3],start:u32){
    if mob.egg_rabbit_variant().is_none(){return}
    let(sin,cos)=mob.yaw.sin_cos();let rot=|v:Vec3|Vec3::new(v.x*cos+v.z*sin,v.y,-v.x*sin+v.z*cos);
    for part in crate::mob_model::live_mob_parts(mob,params){
        let color=crate::mob_model::wool_part_tint(mob,&part);let tint=std::array::from_fn::<_,3,_>(|i|tint[i]*color[i]);
        for face in crate::mob_model::part_faces(&part){
            let n=rot(face.normal);let tile=crate::mob_model::rabbit_egg_face_tile(mob,face.tile,Some(start));
            for &i in &[0usize,1,2,0,2,3]{let p=base+rot(face.corners[i]*scale);
                out.push(GpuVertex{position:[p.x,p.y,p.z],normal:[n.x,n.y,n.z],color:[tint[0]*face.shade,tint[1]*face.shade,tint[2]*face.shade,1.],uv:face.uvs[i],tile,light});
            }
        }
    }
}
#[cfg(test)]
#[test]
fn spawn_egg_rabbit_actual_mesh_variant_isolation(){
    use crate::spawn_egg_farm::RabbitVariant;
    let mut variants=Vec::new();for i in 0..6{let mut m=Mob::new(MobKind::Rabbit,Vec3::ZERO,77);assert!(m.mark_egg_rabbit(RabbitVariant::from_byte(i).unwrap()));
        let mut out=Vec::new();rabbit_vertices(&mut out,&m,&crate::mob_model::MobModelParams::idle(),m.pos,m.visual_scale(),[1.,0.],[1.;3],1300);
        assert!(!out.is_empty());assert!(out.iter().all(|v|v.tile==1300+u32::from(i)&&v.uv.iter().all(|u|u.is_finite()&&*u>=0.&&*u<=1.)));
        variants.push(out);}
    for v in &variants[1..]{assert_eq!(v.len(),variants[0].len());assert!(v.iter().zip(&variants[0]).all(|(a,b)|a.position==b.position&&a.uv==b.uv));}
    println!("SPAWN_EGG_RABBIT_MESH_OK actual_app_builder=1 six_variant_layers=1 identical_geometry_uv=1");
}
#[cfg(test)]
#[test]
#[ignore="actual software GPU render, not Acer performance or user screen"]
fn spawn_egg_rabbit_actual_gpu(){
    use wgpu::*;use crate::{math::{mat_mul,perspective,view_matrix},spawn_egg_farm::RabbitVariant};
    let mut u=Uniforms::zeroed();u.fog_color=[0.09,0.055,0.15,300.];u.light_color=[1.;4];u.sun_dir=[-0.5,0.77,0.39,0.];
    u.anim_params=[0.,1.,0.,0.];u.water_sprite_layers=water_sprite_layers(0);
    let eye=Vec3::new(1.1,0.60,-1.5);let target=Vec3::new(0.,0.25,0.);
    u.mvp=mat_mul(perspective(0.72,1.,0.1,40.),view_matrix(eye,(target-eye).normalized()));u.light_mvp=u.mvp;u.camera_pos=[eye.x,eye.y,eye.z,160.];
    let sheets=crate::texpack::fallback_rabbit_egg_sheets();let start=crate::texture::atlas_layers();
    let rig_test::Scene{device,queue,format,opaque,ib,..}=rig_test::scene_with_extra(&u,&sheets);
    let width=256u32;let height=256u32;
    let texture=device.create_texture(&TextureDescriptor{label:None,size:Extent3d{width,height,depth_or_array_layers:1},mip_level_count:1,sample_count:1,dimension:TextureDimension::D2,format,usage:TextureUsages::RENDER_ATTACHMENT|TextureUsages::COPY_SRC,view_formats:&[]});
    let view=texture.create_view(&Default::default());let depth=Gfx::make_depth(&device,width,height);
    let vb=device.create_buffer(&BufferDescriptor{label:None,size:65536,usage:BufferUsages::VERTEX|BufferUsages::COPY_DST,mapped_at_creation:false});let mut images=Vec::new();
    for i in 0..6{let mut m=Mob::new(MobKind::Rabbit,Vec3::ZERO,77);assert!(m.mark_egg_rabbit(RabbitVariant::from_byte(i).unwrap()));
        let mut verts=Vec::new();rabbit_vertices(&mut verts,&m,&crate::mob_model::MobModelParams::idle(),m.pos,m.visual_scale(),[1.,0.],[1.;3],start);
        assert!(verts.iter().all(|v|v.tile==start+u32::from(i)));
        queue.write_buffer(&vb,0,bytemuck::cast_slice(&verts));let mut e=device.create_command_encoder(&Default::default());
        {let mut pass=e.begin_render_pass(&RenderPassDescriptor{label:None,color_attachments:&[Some(RenderPassColorAttachment{view:&view,resolve_target:None,ops:Operations{load:LoadOp::Clear(Color::BLACK),store:StoreOp::Store}})],depth_stencil_attachment:Some(RenderPassDepthStencilAttachment{view:&depth,depth_ops:Some(Operations{load:LoadOp::Clear(1.),store:StoreOp::Store}),stencil_ops:None}),timestamp_writes:None,occlusion_query_set:None});
            pass.set_pipeline(&opaque);pass.set_bind_group(0,&ib,&[]);pass.set_vertex_buffer(0,vb.slice(..));pass.draw(0..verts.len()as u32,0..1);}
        let b=device.create_buffer(&BufferDescriptor{label:None,size:u64::from(width*height*4),usage:BufferUsages::MAP_READ|BufferUsages::COPY_DST,mapped_at_creation:false});
        e.copy_texture_to_buffer(ImageCopyTexture{texture:&texture,mip_level:0,origin:Origin3d::ZERO,aspect:TextureAspect::All},ImageCopyBuffer{buffer:&b,layout:ImageDataLayout{offset:0,bytes_per_row:Some(width*4),rows_per_image:Some(height)}},Extent3d{width,height,depth_or_array_layers:1});
        queue.submit([e.finish()]);let(tx,rx)=std::sync::mpsc::channel();b.slice(..).map_async(MapMode::Read,move|r|tx.send(r).unwrap());device.poll(Maintain::Wait);rx.recv().unwrap().unwrap();
        let image=b.slice(..).get_mapped_range().to_vec();b.unmap();let pixels=image.chunks_exact(4).filter(|p|p[0]!=0||p[1]!=0||p[2]!=0).count();assert!(pixels>100);assert!(images.iter().all(|p|p!=&image));images.push(image);
    }
    println!("SPAWN_EGG_RABBIT_GPU_OK actual_app_mesh=1 six_distinct_rendered_layers=1 world_shader=1 original_fallback=1 no_Acer_claim=1");
}

#[cfg(feature="qa-spawn-egg-spawner-app")]
impl App{
    pub(super) fn complete_egg_spawner_ticks(&mut self,before:u64,clock:crate::native_world_clock::Clock){
        if !self.spawn_egg_active(){return}
        #[cfg(feature="qa-spawn-egg-polar-bear")]
        {
            let partial=clock.remainder()as f32/1_000_000_000.;let ticks=clock.simulated_ticks().saturating_sub(before);
            for mob in &mut self.mobs{mob.complete_selected_bear_visual(ticks,partial);}
        }
        #[cfg(feature="qa-spawn-egg-goat-native")]
        {
            let ticks=clock.simulated_ticks().saturating_sub(before);
            if ticks>0{for mob in &mut self.mobs{let p=mob.pos.block_pos();if self.world.is_resident(p)&&self.streamer.is_active(ChunkPos::from_world(p.x,p.z)){mob.complete_selected_goat_memory(ticks);}}}
        }
        if self.world.egg_spawner_clocks.is_empty(){return}
        let mut rows=std::mem::take(&mut self.world.egg_spawner_clocks);let mut sequence=self.survival.use_counter;
        for tick in before.saturating_add(1)..=clock.simulated_ticks(){
            for (&key,c) in &mut rows{
                let cp=ChunkPos::from_world(c.anchor.x,c.anchor.z);
                let active=self.streamer.is_active(cp)&&self.world.is_resident(c.anchor);
                let center=Vec3::new(c.anchor.x as f32+0.5,c.anchor.y as f32+0.5,c.anchor.z as f32+0.5);
                let player=active.then_some(self.player.pos);
                let seed=self.base_seed^(c.anchor.x as i64 as u64).rotate_left(13)^(c.anchor.z as i64 as u64).rotate_left(29)^(c.anchor.y as i64 as u64).rotate_left(37);
                let mut draw=crate::slime_spawn::SchedulerRandom::for_chunk(seed,tick,cp);
                #[cfg(not(feature="qa-mycelium-mooshroom-station"))]
                crate::egg_spawner_clock::tick_native(c,&self.world,tick,player,false,&mut self.mobs,&mut sequence,256,&mut draw);
                #[cfg(feature="qa-mycelium-mooshroom-station")]
                {
                    let day=if clock.daylight(){clock.day_ticks().saturating_sub(clock.simulated_ticks()-tick)}else{clock.day_ticks()};
                    let rain=if matches!(self.weather.kind,WeatherKind::Rain|WeatherKind::Thunder){self.weather.intensity}else{0.};
                    let thunder=if self.weather.kind==WeatherKind::Thunder{rain}else{0.};
                    let sky=crate::phantom_attempt::java_overworld_sky_darken(day,rain,thunder).unwrap_or(15);
                    crate::egg_spawner_clock::tick_native_with_sky(c,&self.world,tick,player,false,&mut self.mobs,&mut sequence,256,sky,&mut draw);
                }
                if active&&(self.player.pos-center).length()<16.{
                    let spin=self.egg_spawner_spin.entry(key).or_insert(0.0);
                    *spin=(*spin+1000.0/f64::from(i16::max(c.remaining,0)+200)).rem_euclid(360.0);
                }
            }
        }
        self.egg_spawner_spin.retain(|k,_|rows.contains_key(k));
        self.world.egg_spawner_clocks=rows;self.survival.use_counter=sequence;
    }
    /// Visual-only miniature cached geometry. Source client spin cadence is
    /// factual; miniature fit is selected approximation until local client
    /// renderer fidelity is checked. Never an actual Mob or spawned body.
    pub(super) fn egg_spawner_display_vertices(&self,out:&mut Vec<GpuVertex>,view:Option<&Frustum>){
        if !self.spawn_egg_active(){return}
        let meshes=egg_spawner_display_meshes();
        for (&k,c) in &self.world.egg_spawner_clocks{
            let base=Vec3::new(c.anchor.x as f32+0.5,c.anchor.y as f32+0.22,c.anchor.z as f32+0.5);
            if (base-self.player.pos).length()>32.||!self.streamer.is_active(ChunkPos::from_world(c.anchor.x,c.anchor.z))||view.is_some_and(|v|outside_entity_sides(v,base,1.)){continue}
            let Some(i)=spawn_egg::EGGS.iter().position(|e|e.item==c.entity)else{continue};let(m,scale)=&meshes[i];
            let angle=(self.egg_spawner_spin.get(&k).copied().unwrap_or(0.)*10.).to_radians()as f32;let(sn,cs)=angle.sin_cos();let light=self.light_at(base);
            for v in m{
                let rot=|[x,y,z]:[f32;3]|[x*cs+z*sn,y,-x*sn+z*cs];let pos=rot(v.position);let mut vertex=*v;
                vertex.position=[base.x+pos[0]*scale,base.y+pos[1]*scale,base.z+pos[2]*scale];vertex.normal=rot(v.normal);vertex.light=light;out.push(vertex);
            }
        }
    }
}
#[cfg(feature="qa-spawn-egg-spawner-app")]
fn egg_spawner_display_meshes()->&'static [(Vec<GpuVertex>,f32);crate::spawn_egg::EGGS.len()]{
    static MESHES:std::sync::OnceLock<[(Vec<GpuVertex>,f32);crate::spawn_egg::EGGS.len()]>=std::sync::OnceLock::new();
    MESHES.get_or_init(||std::array::from_fn(|i|{
        let e=spawn_egg::EGGS[i];
        #[cfg(feature="qa-ocelot-egg-native")] if e.item==spawn_egg::OCELOT{return (Vec::new(),0.);}
        #[cfg(feature="qa-parrot-egg-native")] if e.item==spawn_egg::PARROT{return (Vec::new(),0.);}
        let m=Mob::new(e.kind,Vec3::ZERO,1);let mut out=Vec::new();let b=m.aabb();let max=(b.max.x-b.min.x).max(b.max.y-b.min.y).max(b.max.z-b.min.z).max(1.);
        for part in crate::mob_model::live_mob_parts(&m,&crate::mob_model::MobModelParams::idle()){
            let color=crate::mob_model::wool_part_tint(&m,&part);
            for face in crate::mob_model::part_faces(&part){for &j in &[0usize,1,2,0,2,3]{let p=face.corners[j];let n=face.normal;
                out.push(GpuVertex{position:[p.x,p.y,p.z],normal:[n.x,n.y,n.z],color:[color[0]*face.shade,color[1]*face.shade,color[2]*face.shade,1.],uv:face.uvs[j],tile:face.tile as u32,light:[1.,0.]});}}
        }(out,0.53125/max)
    }))
}
#[cfg(feature="qa-spawn-egg-spawner-app")]
fn spawner_app_proof(mut a:Box<App>,open:&impl Fn()->Result<Box<App>,String>)->Result<Box<App>,String>{
    let anchor=cell(32,220,8);let k=World::egg_spawner_key(anchor);let initial=a.world.egg_spawner_clocks.get(&k).copied().ok_or("gerador ausente")?;
    assert_eq!(initial.remaining,20);assert_eq!(initial.entity,spawn_egg::PIG);
    a.survival.inventory.set_selected(0);let count=a.survival.inventory.held().ok_or("ovo vaca ausente")?.count;
    aim(&mut a,p(32.5,220.,11.5),p(32.5,220.5,8.5));a.use_right(true);
    let c=a.world.egg_spawner_clocks[&k];assert_eq!(c.entity,spawn_egg::COW);assert_eq!(c.remaining,20);assert_eq!(a.survival.inventory.held().unwrap().count,count-1);
    // Outside source player range keeps timer, completed ticks still update
    // the persisted anti-replay frontier.
    aim(&mut a,p(8.5,220.,10.5),p(8.5,220.,8.5));for _ in 0..5{assert!(a.update_world_if_playing(0.05));}
    assert_eq!(a.world.egg_spawner_clocks[&k].remaining,20);
    aim(&mut a,p(30.5,220.,11.5),p(32.5,220.5,8.5));for _ in 0..5{assert!(a.update_world_if_playing(0.05));}
    let clock=a.world.egg_spawner_clocks[&k];assert_eq!(clock.remaining,15);assert_eq!(clock.last_tick,a.native_clock.unwrap().simulated_ticks());
    assert!(a.save_game(),"{}",a.error_message);drop(a);a=open()?;assert_eq!(a.world.egg_spawner_clocks[&k],clock);
    a.screen=ShellScreen::Paused;assert!(!a.update_world_if_playing(0.1));assert_eq!(a.world.egg_spawner_clocks[&k],clock);
    a.screen=ShellScreen::Playing;let before=a.mobs.len();let seq=a.survival.use_counter;
    for _ in 0..120{assert!(a.update_world_if_playing(0.05));if a.world.egg_spawner_clocks[&k].remaining>=200{break}}
    let n=a.mobs.len()-before;assert!((1..=4).contains(&n),"native configured wave missing or oversized: {n}");
    let after=a.world.egg_spawner_clocks[&k];assert!((200..800).contains(&after.remaining));assert_eq!(a.survival.use_counter,seq+n as u64);
    assert!(a.mobs.iter().skip(before).all(|b|b.kind==MobKind::Cow&&b.egg_spawned()&&b.farm_kept));
    let ids:Vec<_>=a.mobs.iter().map(|m|m.id).collect();
    assert!(a.save_game(),"{}",a.error_message);drop(a);a=open()?;
    assert_eq!(a.world.egg_spawner_clocks[&k],after);assert_eq!(a.mobs.iter().map(|m|m.id).collect::<Vec<_>>(),ids);
    for _ in 0..5{assert!(a.update_world_if_playing(0.05));}assert_eq!(a.mobs.len(),ids.len());
    assert!(a.world.egg_spawner_valid());
    println!("SPAWN_EGG_SPAWNER_APP_OK actual_cage_configure=1 real_survival_debit=1 near_range16=1 native_ticks_pause_cold=1 actual_native_wave={n} exact_delay=1 cold_SPS2=1 no_replay=1");Ok(a)
}
#[cfg(all(test,feature="qa-spawn-egg-spawner-app"))]
#[test]fn spawn_egg_spawner_display_cached_five_native_models(){
    let a=egg_spawner_display_meshes();let b=egg_spawner_display_meshes();assert!(std::ptr::eq(a,b));
    for (i,(mesh,scale)) in a.iter().enumerate(){
        #[cfg(feature="qa-ocelot-egg-native")] if spawn_egg::EGGS[i].item==spawn_egg::OCELOT{assert!(mesh.is_empty());assert_eq!(*scale,0.);continue;}
        #[cfg(feature="qa-parrot-egg-native")] if spawn_egg::EGGS[i].item==spawn_egg::PARROT{assert!(mesh.is_empty());assert_eq!(*scale,0.);continue;}
        let _=i;assert!(!mesh.is_empty());assert!(*scale>0.&&*scale<=0.53125);assert!(mesh.iter().all(|v|v.position.iter().all(|p|p.is_finite())));}
    println!("SPAWN_EGG_SPAWNER_DISPLAY_OK cache_selected=1 actual_native_models=1 no_actor=1");
}

#[cfg(all(test,feature="qa-spawn-egg-goat-native",feature="qa-spawn-egg-polar-bear"))]
#[test]
#[ignore="actual software GPU render, not Acer or source client art"]
fn spawn_egg_goat_bear_actual_gpu(){
    use wgpu::*;use crate::{math::{mat_mul,perspective,view_matrix},goat_egg_traits::Traits};
    let mut u=Uniforms::zeroed();u.fog_color=[0.09,0.055,0.15,300.];u.light_color=[1.;4];u.sun_dir=[-0.5,0.77,0.39,0.];u.anim_params=[0.,1.,0.,0.];u.water_sprite_layers=water_sprite_layers(0);
    let eye=Vec3::new(1.5,1.1,-2.5);let target=Vec3::new(0.,0.6,0.);
    u.mvp=mat_mul(perspective(0.82,1.,0.1,40.),view_matrix(eye,(target-eye).normalized()));u.light_mvp=u.mvp;u.camera_pos=[eye.x,eye.y,eye.z,160.];
    let rig_test::Scene{device,queue,format,opaque,ib,..}=rig_test::scene_with_extra(&u,&[]);
    let width=256u32;let height=256u32;
    let texture=device.create_texture(&TextureDescriptor{label:None,size:Extent3d{width,height,depth_or_array_layers:1},mip_level_count:1,sample_count:1,dimension:TextureDimension::D2,format,usage:TextureUsages::RENDER_ATTACHMENT|TextureUsages::COPY_SRC,view_formats:&[]});
    let view=texture.create_view(&Default::default());let depth=Gfx::make_depth(&device,width,height);
    let vb=device.create_buffer(&BufferDescriptor{label:None,size:262144,usage:BufferUsages::VERTEX|BufferUsages::COPY_DST,mapped_at_creation:false});
    let app=Box::new(App::build(AudioEngine::silent_for_test));
    let mut images=Vec::new();
    for (kind,mask,baby) in [(MobKind::Goat,1u8,false),(MobKind::Goat,2,false),(MobKind::Goat,3,false),(MobKind::Goat,0,true),(MobKind::PolarBear,0,false),(MobKind::PolarBear,0,true)]{
        let mut m=Mob::new(kind,Vec3::ZERO,79);m.yaw=0.;if baby{m.make_juvenile();}
        if kind==MobKind::Goat{assert!(m.mark_goat_source(Traits{horns:mask,baby,screaming:false,long_jump:600,ram:600}));}else{assert!(m.mark_egg_spawned());}
        let mut verts=Vec::new();app.mob_vertices(&mut verts,&m);assert!(!verts.is_empty());
        if kind==MobKind::Goat{
            let n=verts.iter().filter(|v|v.tile==crate::texture::TILE_GOAT_HORN as u32).count();
            assert_eq!(n,mask.count_ones()as usize*72);
        }
        for v in &mut verts{v.light=[1.;2];}
        assert!(bytemuck::cast_slice::<GpuVertex,u8>(&verts).len()<262144);
        queue.write_buffer(&vb,0,bytemuck::cast_slice(&verts));let mut e=device.create_command_encoder(&Default::default());
        {let mut pass=e.begin_render_pass(&RenderPassDescriptor{label:None,color_attachments:&[Some(RenderPassColorAttachment{view:&view,resolve_target:None,ops:Operations{load:LoadOp::Clear(Color::BLACK),store:StoreOp::Store}})],depth_stencil_attachment:Some(RenderPassDepthStencilAttachment{view:&depth,depth_ops:Some(Operations{load:LoadOp::Clear(1.),store:StoreOp::Store}),stencil_ops:None}),timestamp_writes:None,occlusion_query_set:None});
            pass.set_pipeline(&opaque);pass.set_bind_group(0,&ib,&[]);pass.set_vertex_buffer(0,vb.slice(..));pass.draw(0..verts.len()as u32,0..1);}
        let b=device.create_buffer(&BufferDescriptor{label:None,size:u64::from(width*height*4),usage:BufferUsages::MAP_READ|BufferUsages::COPY_DST,mapped_at_creation:false});
        e.copy_texture_to_buffer(ImageCopyTexture{texture:&texture,mip_level:0,origin:Origin3d::ZERO,aspect:TextureAspect::All},ImageCopyBuffer{buffer:&b,layout:ImageDataLayout{offset:0,bytes_per_row:Some(width*4),rows_per_image:Some(height)}},Extent3d{width,height,depth_or_array_layers:1});
        queue.submit([e.finish()]);let(tx,rx)=std::sync::mpsc::channel();b.slice(..).map_async(MapMode::Read,move|r|tx.send(r).unwrap());device.poll(Maintain::Wait);rx.recv().unwrap().unwrap();
        let image=b.slice(..).get_mapped_range().to_vec();b.unmap();let pixels=image.chunks_exact(4).filter(|p|p[0]!=0||p[1]!=0||p[2]!=0).count();assert!(pixels>100);assert!(images.iter().all(|p|p!=&image));images.push(image);
    }
    println!("SPAWN_EGG_GOAT_BEAR_GPU_OK actual_app_mesh=1 four_goat_states=4 adult_cub_bear=2 original_fallback=1 no_Acer_claim=1");
}

#[cfg(feature="qa-mycelium-app")]
fn mycelium_app_proof(mut a:Box<App>,open:&impl Fn()->Result<Box<App>,String>)->Result<Box<App>,String>{
    use crate::mycelium_native as m;
    if a.survival.mode.is_creative(){a.toggle_mode();}
    a.survival.inventory.slots[2]=Some(ItemStack::new(&a.items,m::ITEM,2));a.survival.inventory.set_selected(2);
    let placed=cell(4,220,28);
    assert_eq!(a.world.get_block(placed),crate::block::AIR);
    aim(&mut a,p(4.5,220.,30.5),p(4.5,219.99,28.5));a.use_right(true);
    assert_eq!(a.world.get_block(placed),m::DRY);assert_eq!(a.survival.inventory.held().unwrap().count,1);
    // Snow updates are real world block transitions, not a separate
    // rendering flag. The bed is explicit disposable fixture terrain.
    a.world.set_block(placed+IVec3::new(0,1,0),crate::block::SNOW_LAYER);assert_eq!(a.world.get_block(placed),m::SNOWY);
    for x in 1..16{for z in 24..39{
        let at=cell(x,219,z);
        a.world.set_block_quiet(at,if (x+z)%2==0{m::DRY}else{crate::block::DIRT});
    }}
    let first=ChunkPos::from_world(cell(1,219,24).x,cell(1,219,24).z);
    let last=ChunkPos::from_world(cell(15,219,38).x,cell(15,219,38).z);
    for z in first.z..=last.z{for x in first.x..=last.x{a.world.relight_area(ChunkPos::new(x,z));}}
    let count=|a:&App|crate::save::mycelium_profile::voxels(&a.world).unwrap().len();
    let initial=count(&a);let mut positive=0;
    let before=a.native_clock.unwrap().simulated_ticks();let chunks=a.world.chunk_count();
    a.screen=ShellScreen::Paused;a.advance_native_world_clock(0.1);assert_eq!(a.native_clock.unwrap().simulated_ticks(),before);assert_eq!(count(&a),initial);
    a.screen=ShellScreen::Playing;
    for tick in 1..=500{a.advance_native_world_clock(0.05);if count(&a)>initial{positive=tick;break;}}
    assert!(positive>0,"actual completed section clock must spread onto a dirt cell");
    assert_eq!(a.world.chunk_count(),chunks);
    let rows=crate::save::mycelium_profile::voxels(&a.world).unwrap();
    let clock=a.native_clock.unwrap();
    assert!(a.save_game(),"{}",a.error_message);drop(a);a=open()?;
    assert_eq!(crate::save::mycelium_profile::voxels(&a.world).unwrap(),rows);
    assert_eq!(a.native_clock.unwrap(),clock);assert_eq!(a.survival.inventory.slots[2].unwrap().count,1);
    assert_eq!(a.world.get_block(placed),m::SNOWY);
    println!("MYCELIUM_APP_OK real_survival_place=1 debit=1 snow_neighbor=1 paused=1 native_section_spread_tick={positive} cold_exact=1 no_load=1");
    Ok(a)
}

#[cfg(feature="qa-mycelium-mooshroom-station")]
fn mycelium_mooshroom_station_app(mut a:Box<App>,open:&impl Fn()->Result<Box<App>,String>)->Result<Box<App>,String>{
    let anchor=cell(32,220,8);let k=World::egg_spawner_key(anchor);
    if a.survival.mode.is_creative(){a.toggle_mode();}
    a.survival.inventory.set_selected(6);let count=a.survival.inventory.held().ok_or("ovo coguvaca ausente")?.count;
    let before=a.world.egg_spawner_clocks[&k];
    aim(&mut a,p(32.5,222.,8.5),p(32.5,220.99,8.5));a.use_right(true);
    let changed=a.world.egg_spawner_clocks[&k];assert_eq!(changed.entity,spawn_egg::MOOSHROOM);assert_eq!(changed.remaining,before.remaining);assert_eq!(a.survival.inventory.held().unwrap().count,count-1);
    for x in 27..38{for z in 3..14{a.world.set_block_quiet(cell(x,219,z),crate::mycelium_native::DRY);}}
    let lo=cell(27,219,3);let hi=cell(37,219,13);let lo=ChunkPos::from_world(lo.x,lo.z);let hi=ChunkPos::from_world(hi.x,hi.z);
    for z in lo.z..=hi.z{for x in lo.x..=hi.x{a.world.relight_area(ChunkPos::new(x,z));}}
    a.toggle_mode();a.player.pos=p(32.5,220.,15.5);a.player.vel=Vec3::ZERO;
    let initial=a.mobs.iter().filter(|m|m.kind.is_mooshroom()).count();
    let max=u32::from(changed.remaining.max(0)as u16)+180;
    for _ in 0..max{assert!(a.update_world_if_playing(0.05));if a.mobs.iter().filter(|m|m.kind.is_mooshroom()).count()>initial{break;}}
    let n=a.mobs.iter().filter(|m|m.kind.is_mooshroom()).count();assert!(n>initial);
    let rows=crate::farm_save::snapshot(&a.mobs,a.farm_clock);let c=a.world.egg_spawner_clocks[&k];
    assert!(a.save_game(),"{}",a.error_message);drop(a);a=open()?;
    assert_eq!(a.world.egg_spawner_clocks[&k],c);assert_eq!(crate::farm_save::snapshot(&a.mobs,a.farm_clock),rows);
    println!("MYCELIUM_MOOSHROOM_APP_OK native_config_debit=1 preserved_delay=1 actual_wave={} cold_exact=1",n-initial);Ok(a)
}

#[cfg(feature="qa-spawn-egg-extended-stations")]
fn extended_station_app_proof(mut a:Box<App>,open:&impl Fn()->Result<Box<App>,String>)->Result<Box<App>,String>{
    let anchor=cell(32,220,8);let k=World::egg_spawner_key(anchor);
    for (slot,egg,kind) in [(8,spawn_egg::GOAT,MobKind::Goat),(7,spawn_egg::POLAR_BEAR,MobKind::PolarBear)]{
        if a.survival.mode.is_creative(){a.toggle_mode();}
        a.survival.inventory.set_selected(slot);let count=a.survival.inventory.held().ok_or("ovo estendido ausente")?.count;
        let before=a.world.egg_spawner_clocks[&k];let target=p(32.5,220.99,8.5);
        aim(&mut a,p(32.5,222.,8.5),target);let site=spawn_egg_farm::ray_site(&a.world,&a.mobs,a.survival.mode,a.player.eye(),a.player.look_dir()).map_err(|e|format!("mira no gerador estendido {e:?}"))?;
        assert!(matches!(site,Site::Block{clicked,..} if clicked==anchor));
        a.use_right(true);
        let changed=a.world.egg_spawner_clocks[&k];assert_eq!(changed.entity,egg);assert_eq!(changed.remaining,before.remaining);assert_eq!(a.survival.inventory.held().unwrap().count,count-1);
        a.toggle_mode();a.player.pos=p(32.5,220.,15.5);a.player.vel=Vec3::ZERO;
        let initial=a.mobs.iter().filter(|m|m.kind==kind).count();
        let max=u32::from(changed.remaining.max(0) as u16)+180;
        for _ in 0..max{assert!(a.update_world_if_playing(0.05));if a.mobs.iter().filter(|m|m.kind==kind).count()>initial{break;}}
        let now=a.mobs.iter().filter(|m|m.kind==kind).count();assert!(now>initial,"source native wave missing {:?}",kind);
        assert!((200..800).contains(&a.world.egg_spawner_clocks[&k].remaining));
        let rows=crate::farm_save::snapshot(&a.mobs,a.farm_clock);let c=a.world.egg_spawner_clocks[&k];assert!(a.save_game(),"{}",a.error_message);
        drop(a);a=open()?;assert_eq!(a.world.egg_spawner_clocks[&k],c);assert_eq!(crate::farm_save::snapshot(&a.mobs,a.farm_clock),rows);
    }
    println!("SPAWN_EGG_EXTENDED_STATIONS_APP_OK real_goat_config=1 real_bear_config=1 preserved_delay=2 native_waves=2 cold=2");
    Ok(a)
}


#[cfg(feature="qa-general78-candidate")]
pub fn prepare_station_focus_stage(root:&Path)->Result<(),String>{
    prepare_spawn_egg_stage(root)?;
    let e=crate::shell::list_worlds(&root.join("mundos")).into_iter().find(|e|e.name==NAME).ok_or("sala assinada ausente")?;
    let raw=std::fs::read(&e.save_path).map_err(|e|e.to_string())?;
    let mut g=save::game_from_bytes(&raw).map_err(|e|e.to_string())?;
    let m=crate::mycelium_native::DRY;
    let tick=g.world.native_clock.ok_or("relógio ausente")?.simulated_ticks();
    for x in 27..39{for z in 27..39{g.world.set_block_quiet(cell(x,219,z),m);}}
    let snow=cell(28,220,28);g.world.set_block_quiet(snow,crate::block::SNOW_LAYER);
    let anchor=cell(32,220,32);
    if !g.world.place_egg_spawner_qa(anchor,tick){return Err("segundo gerador inválido".into())}
    let lo=cell(27,219,27);let hi=cell(38,219,38);let lo=ChunkPos::from_world(lo.x,lo.z);let hi=ChunkPos::from_world(hi.x,hi.z);
    for z in lo.z..=hi.z{for x in lo.x..=hi.x{g.world.relight_area(ChunkPos::new(x,z));}}
    let reg=ItemRegistry::new();let player=g.player.as_mut().ok_or("jogador ausente")?;
    player.survival.inventory.slots[9]=Some(ItemStack::new(&reg,crate::mycelium_native::ITEM,32));
    player.survival.inventory.slots[10]=Some(ItemStack::new(&reg,crate::item::ITEM_DIRT,32));
    player.survival.inventory.slots[11]=Some(ItemStack::new(&reg,crate::item::ITEM_BROWN_MUSHROOM,16));
    player.survival.inventory.slots[12]=Some(ItemStack::new(&reg,crate::item::ITEM_RED_MUSHROOM,16));
    // G81-only signed stage supplies actual food/eggs for the next manual
    // round rather than mutating an existing G80 stage. No ordinary loot.
    #[cfg(feature="qa-general81-common-egg-feed")]
    for (slot,item,count) in [(16,spawn_egg::PIG,4),(17,spawn_egg::SHEEP,4),(18,spawn_egg::CHICKEN,4),(19,spawn_egg::COW,4),(20,crate::item::ITEM_CARROT,8),(21,crate::item::ITEM_WHEAT,8),(22,crate::item::ITEM_SEEDS,8),(23,crate::item::ITEM_WHEAT,8),(24,crate::item::ITEM_WHEAT,8)]{
        player.survival.inventory.slots[slot]=Some(ItemStack::new(&reg,item,count));
    }
    let raw=save::game_to_bytes(&g.world,g.player.as_ref(),&HashMap::new());
    let reopened=save::game_from_bytes(&raw).map_err(|e|e.to_string())?;
    if reopened.world.egg_spawner_clocks.len()!=2{return Err("dois geradores não persistiram".into())}
    std::fs::write(&e.save_path,&raw).map_err(|e|e.to_string())?;
    let(a,b)=room_origin();
    let guide=format!("NOVOS TESTES — uma sala só\n1. Gerador em X={} Y=220 Z={} sobre grama: use o ovo de cabra (atalho 9) ou urso polar (8); chegue perto e aguarde a onda.\n2. Segundo gerador em X={} Y=220 Z={} sobre micélio: use o ovo de coguvaca (7), aproxime-se e aguarde.\n3. Micélio e terra estão no inventário pessoal. Coloque blocos de micélio ao lado da terra; de dia aguarde alguns minutos. A neve acima muda a lateral. Cogumelos marrom e vermelho no inventário: plante sobre micélio ao sol (não sobre grama clara).\n4. Salve e reabra: os dois geradores, seus tipos, os blocos e os animais devem permanecer.\nUtilize somente este mundo descartável. As coordenadas são da sala preparada.\n",a+32,b+8,a+32,b+32);
    #[cfg(all(feature="qa-parrot-egg-native",not(feature="qa-general79-composite")))]
    let guide=guide+"\n5. Ovo de papagaio no inventário pessoal: mova à barra de atalhos, clique no chão e confirme o papagaio adulto. Salve e reabra; a mesma variante deve persistir. Não funciona ainda no gerador.\n";
    #[cfg(feature="qa-general79-composite")]
    let guide=guide+"\n5. Ovos de papagaio, jaguatirica e creeper no inventário pessoal: mova um por vez à barra de atalhos, clique no chão e confirme o animal adulto. Salve e reabra; os três devem persistir sem duplicar. Estes ovos são de uso direto; não funcionam no gerador, ejetor ou para criar filhotes.\n";
    #[cfg(feature="qa-general81-common-egg-feed")]
    let guide=guide+"\n6. Filhotes dos ovos: no inventário pessoal há ovos de porco, ovelha, galinha e vaca e alimentos (cenoura, trigo, sementes); há trigo extra para cabra. Clique com um ovo no chão, depois com o mesmo tipo de ovo no adulto. Alimente o filhote com o alimento correspondente: consome um no Sobrevivência, não consome no Criativo. Salve e reabra; o filhote não deve duplicar.\n";
    put(&root.join("ESTACOES-NOVAS.txt"),guide.as_bytes())?;
    println!("GENERAL78_STATION_FOCUS_STAGE_OK actual_two_cages=1 native_mycelium=1 exact_cold=1");Ok(())
}
#[cfg(feature="qa-general78-candidate")]
pub fn station_focus_open_proof()->Result<(),String>{
    let root=crate::launch_root::ordinary_end_root().ok_or("ordinary root")?;
    if !marker(&root.join("qa-station-focus-proof.txt"),b"TECHCRAFT STATION FOCUS DISPOSABLE PROCESS 1\n"){return Err("disposable marker required".into())}
    let e=crate::shell::list_worlds(&root.join("mundos")).into_iter().find(|e|e.name==NAME).ok_or("room missing")?;
    let open=||->Result<Box<App>,String>{
        let mut a=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("station-focus-audio.cfg"))));
        #[cfg(feature="qa-general80-equine-combined")]
        {equine_egg_app::menu_open(&mut a,NAME,&e.save_path)?;assert!(a.spawn_egg_active());return Ok(a);}
        #[cfg(not(feature="qa-general80-equine-combined"))]
        {
            a.open_world(e.clone());
            if a.screen!=ShellScreen::Playing||!a.spawn_egg_active(){return Err(format!("normal station row: {}",a.error_message));}
            a.grabbed=true;a.loading=None;a.ui_open=false;a.player.on_ground=true;a.reset_streaming_around_player();Ok(a)
        }
    };
    let mut a=open()?;assert!(a.spawn_egg_active());assert!(a.mobs.is_empty());assert_eq!(a.world.egg_spawner_clocks.len(),2);
    #[cfg(feature="qa-general80-equine-combined")] {assert!(!a.equine_egg_active()&&!a.qa_room_item_visible(spawn_egg::SKELETON_HORSE));}
    assert_eq!(a.world.get_block(cell(28,219,28)),crate::mycelium_native::SNOWY);
    assert_eq!(a.survival.inventory.slots[9].unwrap().item,crate::mycelium_native::ITEM);
    let anchor=cell(32,220,32);let key=World::egg_spawner_key(anchor);let first=World::egg_spawner_key(cell(32,220,8));
    a.survival.inventory.set_selected(6);let count=a.survival.inventory.held().unwrap().count;let before=a.world.egg_spawner_clocks[&key];
    aim(&mut a,p(32.5,222.,32.5),p(32.5,220.99,32.5));a.use_right(true);
    let c=a.world.egg_spawner_clocks[&key];assert_eq!(c.entity,spawn_egg::MOOSHROOM);assert_eq!(c.remaining,before.remaining);
    assert_eq!(a.survival.inventory.held().unwrap().count,count-1);assert_eq!(a.world.egg_spawner_clocks[&first].entity,spawn_egg::PIG);
    a.toggle_mode();a.player.pos=p(32.5,220.,38.5);a.player.vel=Vec3::ZERO;
    for _ in 0..(u32::from(c.remaining.max(0)as u16)+180){assert!(a.update_world_if_playing(0.05));if a.mobs.iter().any(|m|m.kind==MobKind::MooshroomRed){break;}}
    assert!(a.mobs.iter().any(|m|m.kind==MobKind::MooshroomRed&&m.egg_spawned()));
    let clocks=a.world.egg_spawner_clocks.clone();let voxels=crate::save::mycelium_profile::voxels(&a.world).unwrap();
    let mobs=crate::farm_save::snapshot(&a.mobs,a.farm_clock);#[cfg(feature="qa-general80-equine-combined")] equine_egg_app::menu_save_title(&mut a)?;
        #[cfg(not(feature="qa-general80-equine-combined"))] assert!(a.save_game(),"{}",a.error_message);
        drop(a);a=open()?;
    assert_eq!(a.world.egg_spawner_clocks,clocks);assert_eq!(crate::save::mycelium_profile::voxels(&a.world).unwrap(),voxels);
    assert_eq!(crate::farm_save::snapshot(&a.mobs,a.farm_clock),mobs);
    #[cfg(feature="qa-parrot-egg-native")] {
        if a.survival.mode.is_creative(){a.toggle_mode();}
        assert_eq!(a.survival.inventory.slots[13].unwrap().item,spawn_egg::PARROT);
        let seq=a.survival.use_counter;
        a.survival.inventory.slots.swap(5,13);a.survival.inventory.set_selected(5);
        aim(&mut a,p(10.5,220.,32.5),p(10.5,219.99,30.5));a.use_right(true);
        let bird=a.mobs.last().ok_or("papagaio ausente")?;
        assert_eq!(bird.kind,MobKind::Parrot);assert!(!bird.farm_kept&&!bird.is_juvenile()&&!bird.parrot_tamed);
        assert_eq!(a.survival.use_counter,seq+1);assert_eq!(a.survival.inventory.held().unwrap().count,4);
        assert!(crate::save::spawn_egg_profile::parrot_id(bird.id,seq+1));let pos=bird.pos;
        #[cfg(feature="qa-general79-composite")] {let mut mesh=Vec::new();a.mob_vertices(&mut mesh,bird);assert!(!mesh.is_empty());}
        let birds=crate::parrot_archive::snapshot(&a.mobs);
        aim(&mut a,p(10.5,220.,32.5),pos+Vec3::new(0.,0.45,0.));a.use_right(true);
        assert_eq!(a.survival.inventory.held().unwrap().count,4);assert_eq!(a.survival.use_counter,seq+1);
        #[cfg(feature="qa-general79-composite")] {
            aim(&mut a,p(32.5,222.,8.5),p(32.5,220.99,8.5));
            assert!(matches!(spawn_egg_farm::ray_site(&a.world,&a.mobs,a.survival.mode,a.player.eye(),a.player.look_dir()),Ok(Site::Block{clicked,..}) if clicked==cell(32,220,8)));
            a.use_right(true);assert_eq!(a.world.egg_spawner_clocks,clocks);
            assert_eq!(a.survival.use_counter,seq+1);assert_eq!(a.survival.inventory.held().unwrap().count,4);
        }
        #[cfg(feature="qa-general80-equine-combined")] equine_egg_app::menu_save_title(&mut a)?;
        #[cfg(not(feature="qa-general80-equine-combined"))] assert!(a.save_game(),"{}",a.error_message);
        drop(a);a=open()?;
        assert_eq!(crate::parrot_archive::snapshot(&a.mobs),birds);
        assert_eq!(crate::farm_save::snapshot(&a.mobs,a.farm_clock),mobs);
        assert_eq!(a.world.egg_spawner_clocks,clocks);assert_eq!(crate::save::mycelium_profile::voxels(&a.world).unwrap(),voxels);
        assert_eq!(a.survival.inventory.slots[9].unwrap().item,crate::mycelium_native::ITEM);
        assert_eq!(a.survival.use_counter,seq+1);
        #[cfg(feature="qa-general79-composite")] {
            assert_eq!(a.survival.inventory.slots[14].unwrap().item,spawn_egg::OCELOT);
            assert_eq!(a.survival.inventory.slots[15].unwrap().item,spawn_egg::CREEPER);
            let prior=a.survival.use_counter;
            for (slot,egg,kind,x,z) in [(14,spawn_egg::OCELOT,MobKind::Ocelot,16.5,30.5),(15,spawn_egg::CREEPER,MobKind::Creeper,23.5,26.5)] {
                a.survival.inventory.slots.swap(5,slot);a.survival.inventory.set_selected(5);
                let count=a.survival.inventory.held().unwrap().count;assert_eq!(a.survival.inventory.held().unwrap().item,egg);
                let before=a.survival.use_counter;let n=a.mobs.len();
                aim(&mut a,p(x,220.,z+2.),p(x,219.99,z));a.use_right(true);
                let body=a.mobs.last().unwrap();assert_eq!(body.kind,kind);assert!(!body.farm_kept&&!body.is_juvenile());
                let id=body.id;let pos=body.pos;assert!(crate::save::spawn_egg_profile::parrot_id(id,before+1));
                assert_eq!(a.mobs.len(),n+1);assert_eq!(a.survival.use_counter,before+1);assert_eq!(a.survival.inventory.held().unwrap().count,count-1);
                if kind==MobKind::Creeper {assert!(body.creeper_egg_body()&&!crate::creeper_native_archive::confirmed(body));}
                let mut mesh=Vec::new();a.mob_vertices(&mut mesh,body);assert!(!mesh.is_empty());
                aim(&mut a,p(x,220.,z+2.),pos+Vec3::new(0.,if kind==MobKind::Creeper{0.7}else{0.35},0.));a.use_right(true);
                assert_eq!(a.survival.use_counter,before+1);assert_eq!(a.survival.inventory.held().unwrap().count,count-1);
                aim(&mut a,p(32.5,222.,8.5),p(32.5,220.99,8.5));
                let site=spawn_egg_farm::ray_site(&a.world,&a.mobs,a.survival.mode,a.player.eye(),a.player.look_dir()).unwrap();
                assert!(matches!(site,Site::Block{clicked,..} if clicked==cell(32,220,8)));
                a.use_right(true);assert_eq!(a.world.egg_spawner_clocks,clocks);
                assert_eq!(a.survival.use_counter,before+1);assert_eq!(a.survival.inventory.held().unwrap().count,count-1);
            }
            let cats=crate::ocelot_record::snapshot(&a.mobs);let creepers=crate::creeper_native_archive::snapshot(Dimension::Overworld,&a.mobs).unwrap();
            assert_eq!(cats.len(),1);assert_eq!(creepers.iter().filter(|r|r.egg).count(),1);
            let inventory=a.survival.inventory.slots;
            #[cfg(feature="qa-general80-equine-combined")] equine_egg_app::menu_save_title(&mut a)?;
        #[cfg(not(feature="qa-general80-equine-combined"))] assert!(a.save_game(),"{}",a.error_message);
        drop(a);a=open()?;
            assert_eq!(crate::parrot_archive::snapshot(&a.mobs),birds);
            assert_eq!(crate::ocelot_record::snapshot(&a.mobs),cats);assert_eq!(crate::creeper_native_archive::snapshot(Dimension::Overworld,&a.mobs).unwrap(),creepers);
            assert_eq!(crate::farm_save::snapshot(&a.mobs,a.farm_clock),mobs);assert_eq!(a.world.egg_spawner_clocks,clocks);
            assert_eq!(crate::save::mycelium_profile::voxels(&a.world).unwrap(),voxels);
            assert_eq!(a.survival.inventory.slots,inventory);assert_eq!(a.survival.use_counter,prior+2);
            println!("GENERAL79_COMPOSITE_FOCUS_APP_OK direct_parrot=1 direct_ocelot=1 direct_creeper=1 native_mesh=3 exact_cold=3 old_farm=1 two_cages=1 mycelium=1 direct_cage_refused=3");
            #[cfg(all(feature="qa-mooshroom-egg-stew",feature="qa-common-juvenile-feed"))]
            {
                let prior_raw=std::fs::read(&e.save_path).map_err(|e|e.to_string())?;
                put(&root.join("g80-before-native-stew.dvxl"),&prior_raw)?;
                a.survival.inventory.set_selected(6);
                let n=a.mobs.len();let count=a.survival.inventory.held().ok_or("mooshroom egg missing")?.count;
                assert_eq!(a.survival.inventory.held().unwrap().item,spawn_egg::MOOSHROOM);
                aim(&mut a,p(22.5,220.,10.5),p(22.5,219.99,8.5));a.use_right(true);
                assert_eq!(a.mobs.len(),n+1);assert_eq!(a.survival.inventory.held().unwrap().count,count-1);
                let parent=a.mobs.last().unwrap();assert_eq!(parent.kind,MobKind::MooshroomRed);assert!(parent.egg_spawned()&&!parent.is_juvenile());let parent_id=parent.id;
                let witness=root.join("g80-pending-native-stew.dvxl");
                a=mooshroom_egg_stew_app(a,&open,Some(parent_id),Some(&witness))?;
                assert_eq!(crate::parrot_archive::snapshot(&a.mobs),birds);
                assert_eq!(crate::ocelot_record::snapshot(&a.mobs),cats);
                assert_eq!(crate::creeper_native_archive::snapshot(Dimension::Overworld,&a.mobs).unwrap(),creepers);
                assert_eq!(a.world.egg_spawner_clocks,clocks);
                assert_eq!(crate::save::mycelium_profile::voxels(&a.world).unwrap(),voxels);
                println!("G80_BOVINE_COMPOSITE_APP_OK direct_adult_parent=1 actual_juvenile_wheat=1 pending_FAR6_cold=1 old_native_adults_exact=3 two_cages_exact=1 mycelium_exact=1 normal_menu=1");
            }
            #[cfg(feature="qa-general81-goat-feed")]
            {a=goat_egg_juvenile_app(a,&open,&root)?;}
            #[cfg(feature="qa-general81-common-egg-feed")]
            {a=common_egg_juvenile_app(a,&open,&root)?;}
        }
        let raw=std::fs::read(&e.save_path).map_err(|e|e.to_string())?;
        assert_eq!(save::save_version_of(&raw),Some(crate::save::mycelium_profile::VERSION));
        let foreign=root.join("foreign-station-parrot.dvxl");put(&foreign,&raw)?;assert!(a.load_save_from(&foreign).is_err());assert_eq!(std::fs::read(&foreign).map_err(|e|e.to_string())?,raw);std::fs::remove_file(foreign).map_err(|e|e.to_string())?;
        println!("GENERAL79_PARROT_FOCUS_APP_OK actual_two_stations=1 native_mycelium=1 old_native_bodies=1 direct_parrot=1 one_debit=1 offspring_refused=1 cold_variant=1 foreign_refused=1");
    }
    println!("GENERAL78_STATION_FOCUS_APP_OK actual_signed_open=1 two_cages=1 second_config=1 native_wave=1 cold_exact=1");Ok(())
}

#[cfg(feature="qa-mycelium-small-mushroom")]
fn mycelium_small_mushroom_proof(mut a:Box<App>,open:&impl Fn()->Result<Box<App>,String>)->Result<Box<App>,String>{
    use crate::mycelium_native as m;
    if a.survival.mode.is_creative(){a.toggle_mode();}
    let brown=cell(6,220,28);let red=cell(8,220,28);let grass=cell(3,220,23);
    for at in [brown,red]{
        assert_eq!(a.world.get_block(at+IVec3::new(0,-1,0)),m::DRY);
        assert_eq!(a.world.get_block(at),crate::block::AIR);assert!(a.world.get_light(at).0>=13);
    }
    assert_eq!(a.world.get_block(grass+IVec3::new(0,-1,0)),crate::block::GRASS);assert!(a.world.get_light(grass).0>=13);
    a.survival.inventory.slots[3]=Some(ItemStack::new(&a.items,crate::item::ITEM_BROWN_MUSHROOM,2));
    a.survival.inventory.set_selected(3);aim(&mut a,p(6.5,220.,30.5),p(6.5,219.99,28.5));a.use_right(true);
    assert_eq!(a.world.get_block(brown),crate::block::BROWN_MUSHROOM);assert_eq!(a.survival.inventory.held().unwrap().count,1);
    aim(&mut a,p(3.5,220.,25.5),p(3.5,219.99,23.5));a.use_right(true);
    assert_eq!(a.world.get_block(grass),crate::block::AIR);assert_eq!(a.survival.inventory.held().unwrap().count,1);
    a.survival.inventory.slots[4]=Some(ItemStack::new(&a.items,crate::item::ITEM_RED_MUSHROOM,2));
    a.survival.inventory.set_selected(4);aim(&mut a,p(8.5,220.,30.5),p(8.5,219.99,28.5));a.use_right(true);
    assert_eq!(a.world.get_block(red),crate::block::RED_MUSHROOM);assert_eq!(a.survival.inventory.held().unwrap().count,1);
    assert!(a.save_game(),"{}",a.error_message);drop(a);a=open()?;
    assert_eq!(a.world.get_block(brown),crate::block::BROWN_MUSHROOM);assert_eq!(a.world.get_block(red),crate::block::RED_MUSHROOM);
    assert_eq!(a.survival.inventory.slots[3].unwrap().count,1);assert_eq!(a.survival.inventory.slots[4].unwrap().count,1);
    println!("MYCELIUM_SMALL_MUSHROOM_APP_OK actual_brown_red=2 exact_debit=2 bright_grass_refused=1 cold_exact=1");Ok(a)
}

#[cfg(feature="qa-creeper-egg-direct")]
fn creeper_egg_app_proof(mut a:Box<App>,open:&impl Fn()->Result<Box<App>,String>)->Result<Box<App>,String>{
    use crate::{creeper_native_archive,creeper_finalize,slime_spawn::SchedulerRandom,slime_population::Persistence};
    if !a.survival.mode.is_creative(){a.toggle_mode();}
    a.open_ui(2,2);let layout=creative_layout(a.aspect());
    a.mouse_ndc=mid(crate::hud::CreativeTab::SpawnEggs.rect(layout.panel));a.creative_click(false);
    let offers=a.creative_filtered();let i=offers.iter().position(|o|*o==CreativeOffer::Item(spawn_egg::CREEPER)).ok_or("ovo de creeper ausente da aba")?;
    assert_eq!(i,2);
    // Disposable input slot; create actual held stack via the real UI.
    a.survival.inventory.slots[2]=None;
    a.mouse_ndc=mid(layout.catalog[i]);a.creative_click(false);
    assert_eq!(a.cursor_stack.unwrap().item,spawn_egg::CREEPER);assert_eq!(a.cursor_stack.unwrap().count,64);
    a.mouse_ndc=mid(layout.inventory[2]);a.creative_click(false);a.close_ui();a.survival.inventory.set_selected(2);
    assert_eq!(a.survival.inventory.held().unwrap().count,64);
    a.toggle_mode();assert!(!a.survival.mode.is_creative());
    let before=a.survival.use_counter;let count=a.mobs.len();
    let id=0x0000_6800_0000_0001u64+((before+1)<<1);
    let clicked=cell(24,219,30);
    let mut rng=SchedulerRandom::for_chunk(a.base_seed^id,a.farm_clock,ChunkPos::from_world(clicked.x,clicked.z));
    let (yaw,traits)=creeper_finalize::sample(None,&mut rng).ok_or("creeper source draw")?;
    aim(&mut a,p(24.5,220.,32.5),p(24.5,219.99,30.5));
    assert!(matches!(spawn_egg_farm::ray_site(&a.world,&a.mobs,a.survival.mode,a.player.eye(),a.player.look_dir()),Ok(Site::Block{clicked:c,..}) if c==clicked));
    a.use_right(true);
    assert_eq!(a.survival.use_counter,before+1);assert_eq!(a.survival.inventory.held().unwrap().count,63);assert_eq!(a.mobs.len(),count+1);
    let m=a.mobs.last().unwrap();
    assert_eq!(m.id,id);assert_eq!(m.kind,MobKind::Creeper);assert_eq!(m.pos,p(24.5,220.,30.5));
    assert_eq!(m.native_creeper_traits(),Some(traits));assert_eq!(m.yaw,(std::f32::consts::PI-yaw.to_radians()).rem_euclid(std::f32::consts::TAU));
    assert_eq!(m.def().aggro_range,traits.follow_range()as f32);
    assert!(m.creeper_egg_body()&&!m.egg_spawned()&&!m.farm_kept&&!creeper_native_archive::confirmed(m));
    assert_eq!(m.native_census_persistence(),Persistence::Unknown);
    // A same-type direct entity interaction never fabricates offspring.
    aim(&mut a,p(24.5,220.,32.5),p(24.5,220.7,30.5));
    assert!(matches!(spawn_egg_farm::ray_site(&a.world,&a.mobs,a.survival.mode,a.player.eye(),a.player.look_dir()),Ok(Site::Offspring{parent}) if parent==id));
    a.use_right(true);assert_eq!(a.mobs.len(),count+1);assert_eq!(a.survival.inventory.held().unwrap().count,63);assert_eq!(a.survival.use_counter,before+1);
    #[cfg(feature="qa-spawn-egg-spawner-app")]
    {
        let anchor=cell(32,220,8);let k=World::egg_spawner_key(anchor);let original=a.world.egg_spawner_clocks[&k];
        aim(&mut a,p(32.5,222.,8.5),p(32.5,220.99,8.5));
        assert!(matches!(spawn_egg_farm::ray_site(&a.world,&a.mobs,a.survival.mode,a.player.eye(),a.player.look_dir()),Ok(Site::Block{clicked,..}) if clicked==anchor));
        a.use_right(true);assert_eq!(a.world.egg_spawner_clocks[&k],original);
        assert_eq!(a.survival.inventory.held().unwrap().count,63);assert_eq!(a.survival.use_counter,before+1);
    }
    #[cfg(feature="qa-spawn-egg-dispenser")]
    {
        let machine=cell(24,220,8);let lever=cell(24,220,9);
        // The earlier actual machine proof left the lever on. Power down,
        // prepare a disposable one-item stack, and send a real new pulse.
        assert_eq!(a.redstone.toggle_lever(&mut a.world,lever),Some(false));
        for _ in 0..6{a.tick_scoped_redstone(0.05);}
        let one=ItemStack::new(&a.items,spawn_egg::CREEPER,1);
        a.world.dispensers.inventories.get_mut(&machine).unwrap().slots[0]=Some(one);
        let n=a.mobs.len();let sequence=a.survival.use_counter;
        assert_eq!(a.redstone.toggle_lever(&mut a.world,lever),Some(true));
        for _ in 0..8{a.tick_scoped_redstone(0.05);}
        assert_eq!(a.world.dispensers.inventories[&machine].slots[0],Some(one));
        assert_eq!(a.mobs.len(),n);assert_eq!(a.survival.use_counter,sequence);
        println!("CREEPER_EGG_DISPENSER_REFUSED_OK real_powered_machine=1 stack_retained=1 no_body=1");
    }
    a.toggle_mode();assert!(a.survival.mode.is_creative());
    aim(&mut a,p(26.5,220.,32.5),p(26.5,219.99,30.5));a.use_right(true);
    assert_eq!(a.survival.inventory.held().unwrap().count,63);assert_eq!(a.survival.use_counter,before+2);assert_eq!(a.mobs.len(),count+2);
    assert!(a.mobs.last().is_some_and(|m|m.creeper_egg_body()));
    let before_tick=a.mobs.iter().find(|m|m.id==id).unwrap().age;
    // Real existing Mob update, not a pose-only preview. The direct-egg
    // slice does not claim the complete native fuse/AI special-scene path.
    assert!(a.update_world_if_playing(0.05));
    assert!(a.mobs.iter().find(|m|m.id==id).unwrap().age>before_tick);
    let rows=creeper_native_archive::snapshot(Dimension::Overworld,&a.mobs).unwrap();
    assert_eq!(rows.iter().filter(|r|r.egg).count(),2);
    assert!(!crate::farm_save::snapshot(&a.mobs,a.farm_clock).iter().any(|r|r.kind==MobKind::Creeper));
    let sequence=a.survival.use_counter;assert!(a.save_game(),"{}",a.error_message);drop(a);a=open()?;
    assert_eq!(creeper_native_archive::snapshot(Dimension::Overworld,&a.mobs).unwrap(),rows);
    assert_eq!(a.mobs.iter().filter(|m|m.creeper_egg_body()).count(),2);
    assert!(a.mobs.iter().filter(|m|m.creeper_egg_body()).all(|m|!creeper_native_archive::confirmed(m)&&m.native_census_persistence()==Persistence::Unknown));
    assert!(!a.world.farm_records().iter().any(|r|r.kind==MobKind::Creeper));
    assert_eq!(a.survival.use_counter,sequence);assert_eq!(a.survival.inventory.slots[2].unwrap().count,63);
    println!("CREEPER_EGG_APP_OK real_ui=1 survival_ray_debit=1 creative_ray_no_debit=1 no_offspring=1 no_cage=1 live_tick=1 exact_NCR1_CGE1_cold=2 no_farm=1 no_natural=1");
    Ok(a)
}



// Actual staged normal-menu proof: no fake goat or pre-seeded body. Test
// fixture separates the just-born overlapping child from its live parent.
#[cfg(feature="qa-general81-goat-feed")]
fn goat_egg_juvenile_app(mut a:Box<App>,open:&impl Fn()->Result<Box<App>,String>,root:&Path)->Result<Box<App>,String>{
    use crate::{breeding::AnimalAge,farm_save::FarmExtra};
    let remaining=|m:&Mob,now:u64|match m.breeding{AnimalAge::Juvenile{until}=>until-now,_=>0};
    assert!(a.spawn_egg_active());
    if a.survival.mode.is_creative(){a.toggle_mode();}
    a.survival.inventory.set_selected(8);
    assert_eq!(a.survival.inventory.held().unwrap().item,spawn_egg::GOAT);
    let stock=a.survival.inventory.held().unwrap().count;let initial=a.survival.use_counter;
    let body_count=a.mobs.len();
    aim(&mut a,p(6.5,220.,26.5),p(6.5,219.99,24.5));a.use_right(true);
    let parent=a.mobs.last().ok_or("actual goat parent missing")?;
    assert_eq!(a.mobs.len(),body_count+1);assert!(parent.egg_spawned()&&!parent.is_juvenile()&&parent.kind==MobKind::Goat);
    let parent_id=parent.id;let parent_pos=parent.pos;
    aim(&mut a,p(6.5,220.,26.5),parent_pos+Vec3::new(0.,0.65,0.));
    assert!(matches!(spawn_egg_farm::ray_site(&a.world,&a.mobs,a.survival.mode,a.player.eye(),a.player.look_dir()),Ok(Site::Offspring{parent}) if parent==parent_id));
    a.use_right(true);assert_eq!(a.survival.use_counter,initial+2);assert_eq!(a.survival.inventory.held().unwrap().count,stock-2);
    let child=a.mobs.last().ok_or("actual goat child missing")?;
    let id=child.id;assert_eq!(a.mobs.len(),body_count+2);assert!(child.kind==MobKind::Goat&&child.egg_spawned()&&child.is_juvenile());
    assert_eq!(remaining(child,a.farm_clock),24000);
    let traits=child.goat_source_traits_for_age(true).ok_or("typed goat traits missing")?;
    assert_eq!(traits.horns,0);assert_eq!(child.def().damage,1.);
    let index=|a:&App|a.mobs.iter().position(|m|m.id==id).expect("actual minted goat");
    let pos=p(6.5,220.,18.5);let i=index(&a);a.mobs[i].pos=pos;
    #[cfg(not(feature="qa-general81-common-egg-feed"))] {a.survival.inventory.slots[3]=Some(ItemStack::new(&a.items,crate::item::ITEM_WHEAT,2));}
    #[cfg(feature="qa-general81-common-egg-feed")] {assert_eq!(a.survival.inventory.slots[24].unwrap().item,crate::item::ITEM_WHEAT);a.survival.inventory.slots.swap(3,24);}
    let wheat_stock=a.survival.inventory.slots[3].unwrap().count;
    a.survival.inventory.set_selected(3);
    aim(&mut a,p(6.5,220.,20.5),pos+Vec3::new(0.,0.35,0.));
    assert!(nearest_mob_hit(&a.mobs,a.player.eye(),a.player.look_dir(),4.).is_some_and(|(i,_)|a.mobs[i].id==id));
    a.use_right(true);
    assert_eq!(remaining(&a.mobs[index(&a)],a.farm_clock),21600);
    assert_eq!(a.survival.inventory.held().unwrap().count,wheat_stock-1);assert_eq!(a.survival.use_counter,initial+2);
    assert_eq!(a.mobs[index(&a)].goat_source_traits_for_age(true),Some(traits));
    let save_entry=a.current_world.as_ref().ok_or("signed goat path missing")?.save_path.clone();
    equine_egg_app::menu_save_title(&mut a)?;drop(a);
    let raw=std::fs::read(&save_entry).map_err(|e|e.to_string())?;
    assert_eq!(save::save_version_of(&raw),Some(crate::save::mycelium_profile::VERSION));
    put(&root.join("g81-juvenile-goat.dvxl"),&raw)?;
    let foreign=root.join("g81-foreign-juvenile-goat.dvxl");put(&foreign,&raw)?;
    let mut a=open()?;assert!(a.load_save_from(&foreign).is_err());assert_eq!(std::fs::read(&foreign).map_err(|e|e.to_string())?,raw);std::fs::remove_file(&foreign).map_err(|e|e.to_string())?;
    assert_eq!(remaining(&a.mobs[index(&a)],a.farm_clock),21600);
    assert_eq!(a.mobs[index(&a)].goat_source_traits_for_age(true),Some(traits));
    let row=a.world.farm_records().into_iter().find(|r|r.id==id).ok_or("cold goat row missing")?;
    assert_eq!(row.juvenile_ticks,21600);assert_eq!(row.extra,Some(FarmExtra::GoatSource{traits}));
    assert_eq!(a.survival.inventory.held().unwrap().count,wheat_stock-1);
    // In Creative the same real wheat route shortens remaining age but has
    // no inventory debit. No RNG, new body or additional egg receipt.
    a.toggle_mode();assert!(a.survival.mode.is_creative());
    aim(&mut a,p(6.5,220.,20.5),pos+Vec3::new(0.,0.35,0.));a.use_right(true);
    assert_eq!(remaining(&a.mobs[index(&a)],a.farm_clock),19440);
    assert_eq!(a.survival.inventory.held().unwrap().count,wheat_stock-1);assert_eq!(a.survival.use_counter,initial+2);
    let mut legacy=Mob::new(MobKind::Goat,pos,791);legacy.breeding=AnimalAge::Juvenile{until:a.farm_clock+24000};
    assert!(!crate::breeding::feed(&mut legacy,crate::item::ITEM_WHEAT,a.farm_clock));
    assert_eq!(remaining(&legacy,a.farm_clock),24000);
    let until=match a.mobs[index(&a)].breeding{AnimalAge::Juvenile{until}=>until,_=>unreachable!()};
    // Accelerate test clock only, then run the normal native age scheduler.
    a.farm_clock=until-1;a.tick_livestock_births();
    assert!(a.mobs[index(&a)].is_juvenile());assert_eq!(a.mobs[index(&a)].goat_source_horn_mask(),Some(0));
    assert!(a.update_world_if_playing(0.05));assert!(!a.mobs[index(&a)].is_juvenile());
    let adult=a.mobs[index(&a)].goat_source_traits_for_age(false).unwrap();
    assert_eq!(adult.horns,3);assert!(!adult.baby);assert_eq!(adult.screaming,traits.screaming);
    assert_eq!(a.mobs[index(&a)].def().damage,2.);
    let count=a.mobs.iter().filter(|m|m.id==id).count();assert_eq!(count,1);
    equine_egg_app::menu_save_title(&mut a)?;drop(a);let mut a=open()?;
    assert_eq!(a.mobs[index(&a)].goat_source_traits_for_age(false),Some(adult));
    assert_eq!(a.mobs[index(&a)].def().damage,2.);assert_eq!(a.survival.use_counter,initial+2);
    for _ in 0..12{assert!(a.update_world_if_playing(0.05));}
    assert_eq!(a.mobs.iter().filter(|m|m.id==id).count(),1);
    assert_eq!(a.mobs[index(&a)].goat_source_horn_mask(),Some(3));assert_eq!(a.survival.use_counter,initial+2);
    equine_egg_app::menu_save_title(&mut a)?;drop(a);let a=open()?;
    println!("G81_GOAT_EGG_WHEAT_OK actual_title_menu=3 actual_ground_adult=1 actual_same_parent_child=1 survival_debit=1 creative_no_debit=1 age_24000_21600_19440=1 cold_GCT1=1 native_age_boundary=1 horns_0_3=1 damage_1_2=1 old_legacy_refused=1 foreign_refused=1 no_replay_tick=12");
    Ok(a)
}


// Common species already use the exact shared age formula. This proof
// augments the same staged normal-menu room, never the default worlds.
#[cfg(feature="qa-general81-common-egg-feed")]
fn common_egg_juvenile_app(mut a:Box<App>,open:&impl Fn()->Result<Box<App>,String>,root:&Path)->Result<Box<App>,String>{
    use crate::{breeding::AnimalAge,farm_save::FarmExtra,item::{ITEM_CARROT,ITEM_WHEAT,ITEM_SEEDS}};
    let remaining=|m:&Mob,now:u64|match m.breeding{AnimalAge::Juvenile{until}=>until-now,_=>0};
    let body=|a:&App,id:u64|a.mobs.iter().position(|m|m.id==id).expect("actual minted common juvenile");
    let seq=a.survival.use_counter;let mut ids=Vec::new();
    let before_birds=crate::parrot_archive::snapshot(&a.mobs);
    let before_cats=crate::ocelot_record::snapshot(&a.mobs);
    let before_creepers=crate::creeper_native_archive::snapshot(Dimension::Overworld,&a.mobs).unwrap();
    let cages=a.world.egg_spawner_clocks.clone();let voxels=crate::save::mycelium_profile::voxels(&a.world).unwrap();
    let goat_rows:Vec<_>=crate::farm_save::snapshot(&a.mobs,a.farm_clock).into_iter().filter(|r|r.kind==MobKind::Goat).collect();
    let species=[(16,20,spawn_egg::PIG,MobKind::Pig,ITEM_CARROT,3.5f32),(17,21,spawn_egg::SHEEP,MobKind::Sheep,ITEM_WHEAT,9.5),
                 (18,22,spawn_egg::CHICKEN,MobKind::Chicken,ITEM_SEEDS,23.5),(19,23,spawn_egg::COW,MobKind::Cow,ITEM_WHEAT,36.5)];
    assert!(a.spawn_egg_active()&&!a.equine_egg_active());
    for (egg_slot,food_slot,egg,kind,food,x) in species {
        if a.survival.mode.is_creative(){a.toggle_mode();}
        assert_eq!(a.survival.inventory.slots[egg_slot].unwrap().item,egg);
        a.survival.inventory.slots.swap(0,egg_slot);a.survival.inventory.set_selected(0);
        let stock=a.survival.inventory.held().unwrap().count;let before=a.survival.use_counter;let count=a.mobs.len();
        aim(&mut a,p(x,220.,7.5),p(x,219.99,5.5));a.use_right(true);
        let parent=a.mobs.last().ok_or("actual common adult missing")?;
        assert!(parent.kind==kind&&parent.egg_spawned()&&!parent.is_juvenile());assert_eq!(a.mobs.len(),count+1);
        let (pid,pos,height)=(parent.id,parent.pos,parent.def().height);
        aim(&mut a,p(x,220.,7.5),pos+Vec3::new(0.,height*0.5,0.));
        assert!(matches!(spawn_egg_farm::ray_site(&a.world,&a.mobs,a.survival.mode,a.player.eye(),a.player.look_dir()),Ok(Site::Offspring{parent}) if parent==pid));
        a.use_right(true);assert_eq!(a.mobs.len(),count+2);assert_eq!(a.survival.use_counter,before+2);assert_eq!(a.survival.inventory.held().unwrap().count,stock-2);
        let child=a.mobs.last().ok_or("actual common child missing")?;
        assert!(child.kind==kind&&child.egg_spawned()&&child.is_juvenile());assert_eq!(remaining(child,a.farm_clock),24000);
        let id=child.id;let h=child.def().height;let dest=p(x,220.,1.5);let i=body(&a,id);a.mobs[i].pos=dest;
        assert_eq!(a.survival.inventory.slots[food_slot].unwrap().item,food);
        a.survival.inventory.slots.swap(3,food_slot);a.survival.inventory.set_selected(3);
        let food_count=a.survival.inventory.held().unwrap().count;
        aim(&mut a,p(x,220.,3.5),dest+Vec3::new(0.,h*0.5,0.));
        assert!(nearest_mob_hit(&a.mobs,a.player.eye(),a.player.look_dir(),4.).is_some_and(|(i,_)|a.mobs[i].id==id));
        a.use_right(true);assert_eq!(remaining(&a.mobs[body(&a,id)],a.farm_clock),21600);
        assert_eq!(a.survival.inventory.held().unwrap().count,food_count-1);assert_eq!(a.survival.use_counter,before+2);
        a.toggle_mode();assert!(a.survival.mode.is_creative());
        a.use_right(true);assert_eq!(remaining(&a.mobs[body(&a,id)],a.farm_clock),19440);
        assert_eq!(a.survival.inventory.held().unwrap().count,food_count-1);assert_eq!(a.survival.use_counter,before+2);
        ids.push((kind,pid,id));
        a.survival.inventory.slots.swap(3,food_slot);a.survival.inventory.slots.swap(0,egg_slot);
    }
    // Save codec canonicalizes by stable body ID. Compare every field in
    // that canonical order, not incidental current Vec insertion order.
    let canonical_farm=|a:&App|{let mut rows=crate::farm_save::snapshot(&a.mobs,a.farm_clock);rows.sort_by_key(|r|r.id);rows};
    let farm=canonical_farm(&a);let inv=a.survival.inventory.slots;
    assert_eq!(a.survival.use_counter,seq+8);let path=a.current_world.as_ref().ok_or("signed common path missing")?.save_path.clone();
    equine_egg_app::menu_save_title(&mut a)?;drop(a);let mut a=open()?;
    assert_eq!(canonical_farm(&a),farm);assert_eq!(a.survival.inventory.slots,inv);
    assert_eq!(a.survival.use_counter,seq+8);
    for &(kind,pid,id) in &ids{
        let adult=&a.mobs[body(&a,pid)];let child=&a.mobs[body(&a,id)];
        assert!(adult.kind==kind&&adult.egg_spawned()&&!adult.is_juvenile());
        assert!(child.kind==kind&&child.egg_spawned()&&child.is_juvenile());assert_eq!(remaining(child,a.farm_clock),19440);
        assert!(a.world.farm_records().iter().any(|r|r.id==id&&r.juvenile_ticks==19440&&r.extra==Some(FarmExtra::SpawnEgg)));
    }
    assert_eq!(crate::parrot_archive::snapshot(&a.mobs),before_birds);
    assert_eq!(crate::ocelot_record::snapshot(&a.mobs),before_cats);
    assert_eq!(crate::creeper_native_archive::snapshot(Dimension::Overworld,&a.mobs).unwrap(),before_creepers);
    assert_eq!(a.world.egg_spawner_clocks,cages);
    assert_eq!(crate::save::mycelium_profile::voxels(&a.world).unwrap(),voxels);
    assert_eq!(crate::farm_save::snapshot(&a.mobs,a.farm_clock).into_iter().filter(|r|r.kind==MobKind::Goat).collect::<Vec<_>>(),goat_rows);
    let raw=std::fs::read(&path).map_err(|e|e.to_string())?;
    assert_eq!(save::save_version_of(&raw),Some(crate::save::mycelium_profile::VERSION));
    put(&root.join("g81-common-juveniles.dvxl"),&raw)?;
    let foreign=root.join("g81-foreign-common-juveniles.dvxl");put(&foreign,&raw)?;
    assert!(a.load_save_from(&foreign).is_err());assert_eq!(std::fs::read(&foreign).map_err(|e|e.to_string())?,raw);std::fs::remove_file(foreign).map_err(|e|e.to_string())?;
    for _ in 0..12{assert!(a.update_world_if_playing(0.05));}
    for &(_,pid,id) in &ids{assert_eq!(a.mobs.iter().filter(|m|m.id==pid).count(),1);assert_eq!(a.mobs.iter().filter(|m|m.id==id).count(),1);assert_eq!(remaining(&a.mobs[body(&a,id)],a.farm_clock),19428);}
    assert_eq!(a.survival.use_counter,seq+8);
    equine_egg_app::menu_save_title(&mut a)?;drop(a);let a=open()?;
    for &(_,pid,id) in &ids{assert_eq!(a.mobs.iter().filter(|m|m.id==pid).count(),1);assert_eq!(a.mobs.iter().filter(|m|m.id==id).count(),1);assert_eq!(remaining(&a.mobs[body(&a,id)],a.farm_clock),19428);}
    assert_eq!(a.survival.use_counter,seq+8);
    println!("G81_COMMON_EGG_JUVENILES_OK actual_ground_adults=4 actual_parent_children=4 source_foods=4 survival_one_debit=4 creative_no_debit=4 age_24000_21600_19440=4 exact_cold_FARM_origin=4 foreign_refused=1 no_replay_tick=12 true_stage_food_stocks=1 other_native_scope_exact=1 normal_title_menu=3");
    Ok(a)
}

#[cfg(feature="qa-normal-egg-origin-census")]
#[path="normal_egg_origin_census.rs"] mod normal_egg_origin_census;

#[cfg(all(test,feature="qa-normal-egg-holder-census"))]
#[path="normal_egg_holder_census.rs"] mod normal_egg_holder_census;
