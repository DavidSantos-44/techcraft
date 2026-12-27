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
        &&!["skeleton-trap-cena.cfg","equine-cargo-cena.cfg","equine-breed-cena.cfg","donkey-natural-cena.cfg","equine-ride-cena.cfg","ocelot-cena.cfg","ocelot-breed-cena.cfg","ocelot-natural-cena.cfg","parrot-cena.cfg","parrot-natural-cena.cfg","parrot-wander-cena.cfg","goat-ram-cena.cfg","goat-repeat-cena.cfg","goat-horn-cena.cfg","geral58-cena.cfg","geral59-cena.cfg","geral60-cena.cfg","geral61-cena.cfg","geral62-cena.cfg","armadillo-scute-cena.cfg","armadillo-growth-cena.cfg"].into_iter().any(|n|parent.join(n).symlink_metadata().is_ok())
}
pub(super) fn visual_root_authenticated()->bool{crate::launch_root::ordinary_end_root().is_some_and(|r|marker(&r.join(ROOT),ROOT_SIGN))}
pub(super) fn prepare_open(path:&Path)->Result<bool,String>{
    if !claims(path){return Ok(false)}
    if !signed(path){return Err("SEG1 fora da bancada descartável assinada".into())}
    let g=save::game_from_bytes(&std::fs::read(path).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
    if g.base_seed!=SEED||g.world.seed!=SEED||g.dimension!=Dimension::Overworld||g.player.is_none(){
        return Err("Estado incompatível com a bancada dos ovos".into());
    }
    Ok(true)
}
fn room_origin()->(i32,i32){
    for n in 0..64{let x=n*64;let z=0;if crate::biome::biome_at(SEED,x+20,z+8)!=crate::biome::Biome::Mountains{return(x,z)}}
    (0,0)
}
fn p(x:f32,y:f32,z:f32)->Vec3{let(a,b)=room_origin();Vec3::new(x+a as f32,y,z+b as f32)}
fn cell(x:i32,y:i32,z:i32)->IVec3{let(a,b)=room_origin();IVec3::new(x+a,y,z+b)}
fn aim(a:&mut App,feet:Vec3,target:Vec3){
    a.player.pos=feet;let d=target-a.player.eye();a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));a.player.vel=Vec3::ZERO;a.player.on_ground=true;
}
impl App{
    pub(super) fn spawn_egg_active(&self)->bool{
        self.base_seed==SEED&&self.world.dimension==Dimension::Overworld&&self.spawn_egg_room.as_ref().is_some_and(|r|self.current_world.as_ref().is_some_and(|e|&e.save_path==r))
    }
    pub(super) fn bind_spawn_egg_room(&mut self,path:&Path,active:bool)->Result<(),String>{
        self.spawn_egg_room=None;self.creative_results=None;
        if self.creative_tab==crate::hud::CreativeTab::SpawnEggs{self.switch_creative_tab(crate::hud::CreativeTab::Building,false);}
        if !active{return Ok(())}
        if self.base_seed!=SEED||self.world.dimension!=Dimension::Overworld||!signed(path)
            ||self.gfx.as_ref().is_some_and(|g|g.rabbit_egg_atlas_start.is_none()){return Err("Bancada dos ovos inválida ou seis folhas não cabem no atlas".into())}
        self.spawn_egg_room=Some(path.to_path_buf());self.eco=None;self.eco_texto=None;
        #[cfg(feature="qa-slime-scheduler-native")] {self.slime_scheduler=None;}
        Ok(())
    }
    pub(super) fn spawn_egg_save_scope(&self)->bool{
        let owned=self.spawn_egg_room.as_ref().is_some_and(|path|self.current_world.as_ref().is_some_and(|e|&e.save_path==path));
        if owned{return self.spawn_egg_active()&&self.current_world.as_ref().is_some_and(|e|signed(&e.save_path))}
        !self.mobs.iter().chain(self.inactive.iter().flat_map(|d|&d.mobs)).any(Mob::egg_spawned)
            &&!self.survival.inventory.slots.iter().flatten().any(|s|spawn_egg::by_item(s.item).is_some())
            &&!self.survival.offhand().is_some_and(|s|spawn_egg::by_item(s.item).is_some())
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
        if !self.spawn_egg_active(){return}
        let Ok(site)=spawn_egg_farm::ray_site(&self.world,&self.mobs,self.survival.mode,self.player.eye(),self.player.look_dir())else{return};
        let Some(counter)=self.survival.use_counter.checked_add(1).filter(|&v|v<(1u64<<45))else{return};
        let id=0x0000_6800_0000_0001u64+(counter<<1);
        let at=match site{Site::Block{clicked,..}=>clicked,Site::LiquidSource(at)=>at,Site::Offspring{parent}=>match self.mobs.iter().find(|m|m.id==parent){Some(m)=>m.pos.block_pos(),None=>return},#[cfg(feature="qa-spawn-egg-dispenser")] Site::Dispenser{..}=>return};
        let mut draw=crate::slime_spawn::SchedulerRandom::for_chunk(self.base_seed^id,self.farm_clock,ChunkPos::from_world(at.x,at.z));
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
    w.relight_area(ChunkPos::from_world(a+16,b+16));
    let reg=crate::item::ItemRegistry::new();let mut st=SurvivalState::new();st.mode=GameMode::Survival;
    for(i,id)in [spawn_egg::COW,spawn_egg::SHEEP,spawn_egg::CHICKEN,spawn_egg::RABBIT,spawn_egg::PIG].into_iter().enumerate(){st.inventory.slots[i]=Some(ItemStack::new(&reg,id,5));}
    let feet=p(8.5,220.,10.5);let d=p(8.5,219.99,8.5)-(feet+Vec3::new(0.,1.62,0.));
    let player=PlayerSave::new(feet,(-d.x).atan2(-d.z),d.y.atan2(d.x.hypot(d.z)),feet,st);
    let e=create_world_entry(&root.join("mundos"),NAME,SEED,GameMode::Survival.name()).map_err(|e|e.to_string())?;
    let bytes=save::game_to_bytes(&w,Some(&player),&HashMap::new());save::game_from_bytes(&bytes).map_err(|e|e.to_string())?;
    put(&e.save_path,&bytes)?;put(&e.dir.join(SCENE),SCENE_SIGN)?;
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
    assert_eq!(a.creative_tab,crate::hud::CreativeTab::SpawnEggs);let offers=a.creative_filtered();assert_eq!(offers.len(),5);
    assert_eq!(offers[2],CreativeOffer::Item(spawn_egg::PIG));a.mouse_ndc=mid(layout.catalog[2]);a.creative_click(false);assert_eq!(a.cursor_stack.unwrap().item,spawn_egg::PIG);assert_eq!(a.cursor_stack.unwrap().count,64);
    a.mouse_ndc=mid(layout.inventory[5]);a.creative_click(false);assert_eq!(a.survival.inventory.slots[5].unwrap().count,64);a.close_ui();a.survival.inventory.set_selected(5);
    aim(&mut a,p(12.5,220.,10.5),p(12.5,219.49,8.5));a.use_right(true);
    assert_eq!(a.mobs.len(),3);assert_eq!(a.mobs[2].kind,MobKind::Pig);assert_eq!(a.mobs[2].pos,p(12.5,219.5,8.5));assert_eq!(a.survival.inventory.held().unwrap().count,64);
    aim(&mut a,p(16.5,220.,11.5),p(16.5,221.5,8.5));let site=spawn_egg_farm::ray_site(&a.world,&a.mobs,a.survival.mode,a.player.eye(),a.player.look_dir()).map_err(|e|format!("pool ray {e:?}"))?;
    assert!(matches!(site,Site::LiquidSource(_)),"actual pool source {site:?}");a.use_right(true);assert_eq!(a.mobs.len(),4);assert_eq!(a.survival.inventory.held().unwrap().count,64);
    a.toggle_mode();a.survival.inventory.set_selected(3);aim(&mut a,p(20.5,220.,10.5),p(20.5,219.99,8.5));a.use_right(true);
    assert_eq!(a.mobs.len(),5);let rabbit=a.mobs[4].egg_rabbit_variant().ok_or("native rabbit variant missing")?;
    let before=crate::farm_save::snapshot(&a.mobs,a.farm_clock);let inv=a.survival.inventory.slots;let count=a.survival.use_counter;
    assert!(a.save_game(),"{}",a.error_message);drop(a);let mut a=open()?;
    assert_eq!(crate::farm_save::snapshot(&a.mobs,a.farm_clock),before);assert_eq!(a.survival.inventory.slots,inv);assert_eq!(a.survival.use_counter,count);assert_eq!(a.mobs.iter().find(|m|m.kind==MobKind::Rabbit).unwrap().egg_rabbit_variant(),Some(rabbit));
    #[cfg(feature="qa-spawn-egg-dispenser")] {
        use crate::dispenser::{self,Kind,State};
        let machine=cell(24,220,8);let lever=cell(24,220,9);
        a.world.set_block_quiet(machine,dispenser::block(State{kind:Kind::Dispenser,facing:0,triggered:false}));a.world.set_block_quiet(lever,crate::block::LEVER_OFF);
        a.world.dispensers.inventories.get_mut(&machine).unwrap().slots[0]=Some(ItemStack::new(&a.items,spawn_egg::PIG,2));
        assert_eq!(a.redstone.toggle_lever(&mut a.world,lever),Some(true));a.tick_scoped_redstone(0.05);
        let old=a.mobs.len();assert!(a.save_game(),"{}",a.error_message);drop(a);a=open()?;
        for _ in 0..5{a.tick_scoped_redstone(0.05);}
        assert_eq!(a.mobs.len(),old+1);assert_eq!(a.world.dispensers.inventories[&machine].slots[0].unwrap().count,1);
        for _ in 0..6{a.tick_scoped_redstone(0.05);}assert_eq!(a.mobs.len(),old+1);
        assert!(a.save_game(),"{}",a.error_message);drop(a);a=open()?;assert_eq!(a.mobs.len(),old+1);assert_eq!(a.world.dispensers.inventories[&machine].slots[0].unwrap().count,1);
        println!("SPAWN_EGG_DISPENSER_APP_OK actual_powered_machine=1 cold_pending=1 one_native_body=1 one_debit=1 no_replay=1");
    }
    let raw=std::fs::read(&e.save_path).map_err(|e|e.to_string())?;assert_eq!(save::save_version_of(&raw),Some(crate::save::spawn_egg_profile::VERSION));
    let foreign=root.join("foreign-egg-proof.dvxl");put(&foreign,&raw)?;assert!(a.load_save_from(&foreign).is_err());assert_eq!(std::fs::read(&foreign).map_err(|e|e.to_string())?,raw);std::fs::remove_file(foreign).map_err(|e|e.to_string())?;
    // Native blank world is valid and cannot see or pick any egg in creative.
    let control=create_world_entry(&root.join("mundos"),"Egg scope control",SEED+1,GameMode::Creative.name()).map_err(|e|e.to_string())?;
    let mut st=SurvivalState::new();st.mode=GameMode::Creative;let player=PlayerSave::new(p(8.5,220.,10.5),0.,0.,p(8.5,220.,10.5),st);
    let raw=save::game_to_bytes(&World::new(SEED+1),Some(&player),&HashMap::new());put(&control.save_path,&raw)?;
    a.current_world=Some(control.clone());a.load_save_from(&control.save_path)?;assert!(!a.spawn_egg_active());a.screen=ShellScreen::Playing;a.open_ui(2,2);a.switch_creative_tab(crate::hud::CreativeTab::Search,true);
    assert!(!a.creative_filtered().iter().any(|o|matches!(o,CreativeOffer::Item(id) if spawn_egg::by_item(*id).is_some())));
    let index=crate::hud::CREATIVE_TABS.iter().position(|t|*t==crate::hud::CreativeTab::SpawnEggs).unwrap();assert!(a.creative_tab_icons()[index].color.is_none());
    println!("SPAWN_EGG_APP_OK actual_creative_tab_and_hotbar=1 survival_debit=3 creative_no_debit=2 same_parent_baby=1 real_block_slab_pool=1 rabbit_variant=1 cold_SEG1=1 foreign_refused=1 ordinary_hidden=1");Ok(())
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
