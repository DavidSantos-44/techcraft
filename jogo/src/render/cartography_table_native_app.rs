//! MCT actual transient native table placement and read-only menu. No
//! durable state, ordinary activation, recipe, mining or Java GUI parity.
use super::*;
use crate::{cartography_table_native as table,cartography_table_session as model,cartography_core::MapStore,
    launch_root::cartography_table_native::Capability};
use std::num::NonZeroU8;
use wgpu as g;

pub(super) struct Session{
    pub(super) cap:Capability,placed:bool,pending_place:bool,menu:Option<model::Session>,menu_proven:bool,
    serial:u32,failure:Option<String>,quads:usize,last_frame:String,
    #[cfg(feature="qa-cartography-table-native-durable")] receipt:Option<table::DurableReceipt>,
    #[cfg(feature="qa-cartography-table-native-durable")] saves:u32,
}
impl Session{
    fn new(cap:Capability)->Self{
        #[cfg(feature="qa-cartography-table-native-durable")] let placed=cap.is_durable()&&cap.durable_stage()==1;
        #[cfg(not(feature="qa-cartography-table-native-durable"))] let placed=false;
        Self{cap,placed,pending_place:false,menu:None,menu_proven:false,serial:0,failure:None,quads:0,last_frame:String::new(),
            #[cfg(feature="qa-cartography-table-native-durable")] receipt:None,
            #[cfg(feature="qa-cartography-table-native-durable")] saves:0}
    }
    pub(super) fn wants_capture(&self)->bool{self.menu.is_some()&&!self.menu_proven}
}
impl App{
    pub(super) fn mct_menu_active(&self)->bool{self.mct_session.as_ref().is_some_and(|s|s.menu.is_some())}
    pub(super) fn mct_menu_vertices(&self,aspect:f32)->Vec<HudVertex>{
        // Own actual native HUD, not a copied Java screen. Existing
        // cartography Session is read-only here; no map or output lease.
        let mut v=Vec::new();
        crate::hud::push_rect(&mut v,-0.67,-0.48,0.67,0.48,[0.09,0.11,0.15,1.]);
        crate::hud::push_text_centered(&mut v,"Bancada de cartografia QA",0.,0.40,0.052,aspect,[0.91,0.92,0.94,1.]);
        for (i,r) in SLOTS.iter().enumerate(){
            let c=if i<2{[0.36,0.41,0.48,1.]}else{[0.16,0.18,0.22,1.]};
            crate::hud::push_rect(&mut v,r.0-0.012,r.1-0.012,r.2+0.012,r.3+0.012,[0.65,0.68,0.72,1.]);
            crate::hud::push_rect(&mut v,r.0,r.1,r.2,r.3,c);
        }
        crate::hud::push_text_centered(&mut v,"Mapa",-0.42,0.00,0.043,aspect,[0.88,0.90,0.92,1.]);
        crate::hud::push_text_centered(&mut v,"Material",-0.15,0.00,0.043,aspect,[0.88,0.90,0.92,1.]);
        crate::hud::push_text_centered(&mut v,"Saida bloqueada",0.35,0.00,0.040,aspect,[0.75,0.78,0.81,1.]);
        crate::hud::push_text_centered(&mut v,"Somente leitura - ESC fecha",0.,-0.32,0.041,aspect,[0.82,0.84,0.87,1.]);
        v
    }
    fn mct_fail(&mut self,msg:impl Into<String>){let msg=msg.into();if let Some(s)=self.mct_session.as_mut(){s.failure=Some(msg);}}
    fn mct_valid(&self)->Result<(),String>{
        let s=self.mct_session.as_ref().ok_or("MCT no private session")?;
        #[cfg(feature="qa-cartography-table-native-durable")]
        if s.cap.is_durable(){if let Some(e)=&s.failure{if e.starts_with("POST_RENAME"){return Err(e.clone());}}}
        s.cap.recheck()?;
        if let Some(e)=&s.failure{return Err(e.clone());}
        #[cfg(feature="qa-cartography-table-native-durable")]
        let screen_ok=if s.cap.is_durable(){
            match self.screen{ShellScreen::Playing=>true,ShellScreen::Paused=>s.menu.is_none()&&!self.ui_open,
                ShellScreen::Title=>s.cap.durable_stage()==1&&s.saves==1&&s.menu.is_none()&&!self.ui_open,_=>false}
        }else{self.screen==ShellScreen::Playing};
        #[cfg(not(feature="qa-cartography-table-native-durable"))] let screen_ok=self.screen==ShellScreen::Playing;
        if s.pending_place||!table::world_shape(&self.world,s.placed)||!table::stock(&self.survival,&self.items,s.placed)
            ||self.world.registry.len()!=4207||self.items.get(table::ITEM).and_then(|d|d.places)!=Some(table::BLOCK)
            ||self.base_seed!=table::SEED||self.current_world.is_some()||!screen_ok
            ||self.player.pos!=table::start()||!self.player.yaw.is_finite()||!self.player.pitch.is_finite()
            ||self.player.flying||self.player.seated||!self.inactive.is_empty()||self.eco.is_some()||self.eco_texto.is_some()
            ||!self.generation.is_dormant_map_readonly()||!self.meshing.is_dormant_map_readonly()
            ||self.streamer.active_count()!=1||!self.streamer.is_active(table::CP)||self.streamer.pending_count()!=0
            ||!self.mesh_queue.is_empty()||!self.mesh_queued.is_empty()||!self.mesh_ready.is_empty()
            ||self.ui_open!=s.menu.is_some()||self.cursor_stack.is_some()||self.craft_grid.cells.iter().any(Option::is_some)
            ||!self.recipes.is_empty()||!self.drops.is_empty()||!self.mobs.is_empty()||!self.furnaces.is_empty()||!self.chests.is_empty()||!self.worlds.is_empty(){return Err("MCT private world, stock, UI or lifecycle changed".into());}
        if let Some(menu)=&s.menu{
            if !s.placed||menu.closed()||menu.cursor().is_some()||menu.inputs()!=crate::cartography_core::CartographySlots::default()||menu.preview(&MapStore::default()).is_ok(){return Err("MCT nonempty table transaction".into());}
        }
        Ok(())
    }
    pub(super) fn mct_preflight_right(&mut self,initial:bool)->bool{
        if let Err(e)=self.mct_valid(){self.mct_fail(e);return false;}
        if !initial||self.ui_open||self.screen!=ShellScreen::Playing{println!("MCT_INPUT_REFUSED repeat_or_menu");return false;}
        let s=self.mct_session.as_ref().unwrap();
        let hit=raycast(&self.world,self.player.eye(),self.player.look_dir(),6.0);
        let allowed=if s.placed{
            hit.is_some_and(|h|h.id==table::BLOCK&&h.block==table::TARGET)
        }else{
            hit.is_some_and(|h|h.id==crate::block::STONE&&h.block==table::SUPPORT&&h.normal==IVec3::new(0,1,0)&&h.place_pos()==table::TARGET)
                &&self.world.get_block(table::TARGET)==crate::block::AIR&&!self.player.aabb().intersects(Aabb::block(table::TARGET))
        };
        if !allowed{println!("MCT_INPUT_REFUSED wrong_native_ray");return false;}
        if !s.placed{self.mct_session.as_mut().unwrap().pending_place=true;}
        true
    }
    pub(super) fn mct_after_right(&mut self){
        if self.mct_session.as_ref().is_some_and(|s|s.pending_place){
            if !table::world_shape(&self.world,true)||!table::stock(&self.survival,&self.items,true){self.mct_fail("MCT native placement did not conserve stock/world");return;}
            let s=self.mct_session.as_mut().unwrap();s.pending_place=false;s.placed=true;
            if let Err(e)=self.mct_upload(true,true){self.mct_fail(e);return;}
            #[cfg(feature="qa-cartography-table-native-durable")]
            if self.mcd_is_durable(){
                let result=(||{let s=self.mct_session.as_ref().ok_or("MCD missing placement owner")?;
                    if s.cap.durable_stage()!=0||s.receipt.is_some(){return Err("MCD repeat native placement receipt".into());}
                    table::durable_receipt(&self.world,&self.survival,&self.items,s.cap.durable_digest().ok_or("MCD missing prior digest")?)
                })();
                match result{Ok(receipt)=>{self.mct_session.as_mut().unwrap().receipt=Some(receipt);println!("MCD_NATIVE_RECEIPT_OK actual_native_place=1 debit=1 prior_stage=0 mesh=1");},
                    Err(e)=>{self.mct_fail(e);return;}}
            }
            println!("MCT_NATIVE_PLACE_OK support=stone actual_voxel=4206 target=5,150,5 survival_debit=1 sentinel=1 no_save=1");
        }
        if let Err(e)=self.mct_valid(){self.mct_fail(e);}
    }
    pub(super) fn mct_open_menu(&mut self,hit:crate::raycast::RayHit){
        if !self.mct_session.as_ref().is_some_and(|s|s.placed&&s.menu.is_none())||hit.id!=table::BLOCK||hit.block!=table::TARGET||self.ui_open{return;}
        self.open_ui(2,2);
        let cap=NonZeroU8::new(64).unwrap();let s=self.mct_session.as_mut().unwrap();
        s.menu=Some(model::Session::new(model::Caps{map:cap,material:cap}));s.menu_proven=false;s.serial+=1;
        println!("MCT_NATIVE_MENU_OPEN_OK block=4206 ray=1 serial={} typed_inputs=2 output_disabled=1 readonly=1",s.serial);
    }
    pub(super) fn mct_close_menu(&mut self){
        if let Some(s)=self.mct_session.as_mut(){
            if let Some(menu)=s.menu.take(){
                if menu.cursor().is_some()||menu.inputs()!=crate::cartography_core::CartographySlots::default(){s.failure=Some("MCT unexpected menu rows".into());}
                s.menu_proven=false;println!("MCT_MENU_CLOSE_OK serial={} no_transaction=1",s.serial);
            }
        }
    }
    pub(super) fn mct_refuse_menu_click(&mut self){
        println!("MCT_INPUT_REFUSED readonly_menu_click");
        if let Err(e)=self.mct_valid(){self.mct_fail(e);}
    }
    fn mct_upload(&mut self,placed:bool,after_placement:bool)->Result<(),String>{
        if !table::world_shape(&self.world,placed)||!self.generation.is_dormant_map_readonly()||!self.meshing.is_dormant_map_readonly()||!self.mesh_ready.is_empty(){return Err("MCT mesh preflight".into());}
        let cp=table::CP;
        if after_placement{
            if !placed||self.mesh_queue.len()!=1||self.mesh_queue.front()!=Some(&cp)||self.mesh_queued.len()!=1||!self.mesh_queued.contains(&cp){return Err("MCT missing native placement remesh request".into());}
            self.mesh_queue.pop_front();self.mesh_queued.remove(&cp);
        }else if !self.mesh_queue.is_empty()||!self.mesh_queued.is_empty(){return Err("MCT initial mesh queue".into());}
        let c=self.world.chunk(cp).ok_or("MCT missing resident")?;
        let snap=ChunkSnapshot::capture_world(c,&self.world,Some(self.base_seed));
        let sections=crate::meshing::mesh_snapshot_sections(&snap,&self.world.registry);
        let connections=crate::occlusion::connectivity_with_summaries(&|x,y,z|snap.block_local(x,y,z),&self.world.registry,snap.section_summaries());
        let quads=sections.iter().map(|m|m.quad_count()).sum::<usize>();
        let top=sections.iter().flat_map(|m|m.vertices.iter()).filter(|v|v.tile==u32::from(table::TOP)).count();
        let side=sections.iter().flat_map(|m|m.vertices.iter()).filter(|v|v.tile==u32::from(table::SIDE)).count();
        if quads==0||(!placed&&(top!=0||side!=0))||(placed&&(top==0||side==0)){return Err("MCT native table mesh faces".into());}
        let s=self.mct_session.as_mut().ok_or("MCT mesh owner")?;
        let prior=s.quads;if after_placement&&prior==quads{return Err("MCT native mesh did not change".into());}
        let gfx=self.gfx.as_mut().ok_or("MCT no real Gfx")?;
        gfx.upload_chunk(cp,&sections,connections);if gfx.chunks.len()!=1{return Err("MCT uploaded resident count".into());}
        s.quads=quads;
        println!("MCT_NATIVE_MESH_OK placed={} prior_quads={prior} quads={quads} actual_top_vertices={top} actual_side_vertices={side} residents=1 workers=0",placed as u8);
        Ok(())
    }
    fn mct_after_frame(&mut self)->Result<(),String>{
        self.mct_valid()?;
        let gfx=self.gfx.as_mut().ok_or("MCT missing actual frame")?;
        let s=self.mct_session.as_mut().unwrap();
        if let Some(report)=gfx.mct_capture_result.take(){
            let report=report?;
            if s.menu.is_none()||s.menu_proven{return Err("MCT foreign GPU menu capture".into());}
            s.menu_proven=true;
            println!("MCT_MENU_GPU_OK serial={} pixels=256 input_equal=1 output_distinct=1 panel_distinct=1 sha={}",s.serial,report.sha);
        }
        if self.last_draw.chunks_drawn==0||self.last_draw.quads_drawn==0{return Err("MCT actual resident draw missing".into());}
        let ray=raycast(&self.world,self.player.eye(),self.player.look_dir(),6.).map_or(0,|h|h.id.0);
        let line=format!("MCT_FRAME_OK placed={} menu={} menu_proven={} serial={} stock={} ray={} yaw={:.5} pitch={:.5} mesh={} resident={} drawn={} quads={} size={}x{} saves=0 input_sha={} source={}",
            s.placed as u8,s.menu.is_some()as u8,s.menu_proven as u8,s.serial,self.survival.inventory.slots[0].map_or(0,|x|x.count),ray,self.player.yaw,self.player.pitch,s.quads,self.world.chunk_count(),self.last_draw.chunks_drawn,self.last_draw.quads_drawn,gfx.config.width,gfx.config.height,s.cap.input_sha(),s.cap.source());
        #[cfg(feature="qa-cartography-table-native-durable")]
        let line=if s.cap.is_durable(){format!("MCD_FRAME_OK screen={:?} nav={} placed={} menu={} menu_proven={} serial={} stock={} ray={} yaw={:.5} pitch={:.5} mesh={} resident={} drawn={} quads={} size={}x{} durable={} saves={} receipt={} input_sha={} save_sha={} source={}",
            self.screen,self.menu_nav.selected,s.placed as u8,s.menu.is_some()as u8,s.menu_proven as u8,s.serial,self.survival.inventory.slots[0].map_or(0,|x|x.count),ray,self.player.yaw,self.player.pitch,s.quads,self.world.chunk_count(),self.last_draw.chunks_drawn,self.last_draw.quads_drawn,gfx.config.width,gfx.config.height,s.cap.durable_stage(),s.saves,s.receipt.is_some()as u8,s.cap.input_sha(),s.cap.durable_digest().ok_or("MCD missing frame digest")?,s.cap.source())}else{line};
        if line!=s.last_frame{s.last_frame=line.clone();println!("{line}");}
        Ok(())
    }
}
const SLOTS:[crate::hud::Rect;3]=[(-0.50,0.08,-0.34,0.26),(-0.23,0.08,-0.07,0.26),(0.27,0.08,0.43,0.26)];
pub(super) struct Capture{buffer:g::Buffer}
pub(super) struct CaptureReport{pub(super) sha:String}
impl Capture{
    pub(super) fn begin(device:&g::Device,enc:&mut g::CommandEncoder,frame:&g::Texture,w:u32,h:u32)->Result<Self,String>{
        if w<640||h<480{return Err("MCT surface too small".into());}
        let points=[(-0.42,0.17),(-0.15,0.17),(0.35,0.17),(0.55,-0.22)];
        let buffer=device.create_buffer(&g::BufferDescriptor{label:Some("MCT actual read-only native HUD pixels"),size:4*8*256,usage:g::BufferUsages::COPY_DST|g::BufferUsages::MAP_READ,mapped_at_creation:false});
        for(i,(x,y))in points.into_iter().enumerate(){
            let x=((x+1.)*0.5*w as f32).round()as u32;let y=((1.-y)*0.5*h as f32).round()as u32;
            if x<4||y<4||x+4>w||y+4>h{return Err("MCT menu ROI bounds".into());}
            enc.copy_texture_to_buffer(g::ImageCopyTexture{texture:frame,mip_level:0,origin:g::Origin3d{x:x-4,y:y-4,z:0},aspect:g::TextureAspect::All},
                g::ImageCopyBuffer{buffer:&buffer,layout:g::ImageDataLayout{offset:(i*8*256)as u64,bytes_per_row:Some(256),rows_per_image:Some(8)}},g::Extent3d{width:8,height:8,depth_or_array_layers:1});
        }
        Ok(Self{buffer})
    }
    pub(super) fn finish(self,device:&g::Device)->Result<CaptureReport,String>{
        let slice=self.buffer.slice(..);let(tx,rx)=std::sync::mpsc::channel();
        slice.map_async(g::MapMode::Read,move |r|{let _=tx.send(r);});device.poll(g::Maintain::Wait);rx.recv().map_err(|e|e.to_string())?.map_err(|e|e.to_string())?;
        let actual=slice.get_mapped_range();let mut bytes=Vec::new();let mut colors=[[0u8;4];4];
        for i in 0..4{
            let base=i*8*256;colors[i].copy_from_slice(&actual[base..base+4]);
            for y in 0..8{for x in 0..8{let j=base+y*256+x*4;if actual[j..j+4]!=colors[i]{return Err("MCT nonuniform actual menu ROI".into());}bytes.extend_from_slice(&actual[j..j+4]);}}
        }
        drop(actual);self.buffer.unmap();
        if colors[0]!=colors[1]||colors[0]==colors[2]||colors[0]==colors[3]||colors[2]==colors[3]{return Err(format!("MCT actual menu slot/panel mismatch {colors:?}"));}
        Ok(CaptureReport{sha:crate::updater::sha256_hex(&bytes)})
    }
}
struct NativeApp{app:App,error:Option<String>}
impl NativeApp{
    fn stop(&mut self,e:&ActiveEventLoop,msg:String){self.error=Some(msg);e.exit();}
    fn safe(&self,event:&WindowEvent)->bool{
        #[cfg(feature="qa-cartography-table-native-durable")]
        if self.app.mcd_is_durable(){
            return match event{
                WindowEvent::KeyboardInput{event,..}=>{
                    let key=event.physical_key;
                    if self.app.screen==ShellScreen::Playing{key==PhysicalKey::Code(KeyCode::Escape)&&!event.repeat}
                    else if self.app.screen==ShellScreen::Paused{
                        let release=event.state==ElementState::Released;
                        !event.repeat&&match key{
                            PhysicalKey::Code(KeyCode::Escape)=>true,
                            PhysicalKey::Code(KeyCode::KeyS)=>release||self.app.menu_nav.selected<2,
                            PhysicalKey::Code(KeyCode::Enter)=>release||self.app.menu_nav.selected==2,
                            _=>false,
                        }
                    }else{false}
                }
                WindowEvent::MouseInput{button,..}=>self.app.screen==ShellScreen::Playing&&(*button==MouseButton::Right||self.app.ui_open&&*button==MouseButton::Left),
                WindowEvent::CloseRequested=>!self.app.ui_open,
                WindowEvent::Focused(_)|WindowEvent::Resized(_)|WindowEvent::ScaleFactorChanged{..}|WindowEvent::CursorMoved{..}|WindowEvent::RedrawRequested=>true,
                _=>false,
            };
        }
        match event{
            WindowEvent::KeyboardInput{event,..}=>event.physical_key==PhysicalKey::Code(KeyCode::Escape)&&(event.state==ElementState::Released||self.app.ui_open),
            WindowEvent::MouseInput{button,..}=>*button==MouseButton::Right||self.app.ui_open&&*button==MouseButton::Left,
            WindowEvent::MouseWheel{..}=>false,
            WindowEvent::CloseRequested=>!self.app.ui_open,
            WindowEvent::Focused(_)|WindowEvent::Resized(_)|WindowEvent::ScaleFactorChanged{..}|WindowEvent::CursorMoved{..}|WindowEvent::RedrawRequested=>true,
            _=>false,
        }
    }
}
impl ApplicationHandler for NativeApp{
    fn resumed(&mut self,e:&ActiveEventLoop){
        if self.app.gfx.is_some(){return;}
        self.app.resumed(e);
        if self.app.gfx.is_none(){return;}
        #[cfg(feature="qa-cartography-table-native-durable")] let title=if self.app.mcd_is_durable(){"TechCraft MCD QA - bancada duravel"}else{"TechCraft MCT QA - bancada nativa"};
        #[cfg(not(feature="qa-cartography-table-native-durable"))] let title="TechCraft MCT QA - bancada nativa";
        if let Some(gfx)=self.app.gfx.as_ref(){gfx.window.set_title(title);}
        let s=self.app.mct_session.as_ref().unwrap();
        let placed=s.placed;
        #[cfg(feature="qa-cartography-table-native-durable")]
        let admitted=if s.cap.is_durable()&&placed{self.app.streamer.activate_mcd_cold_resident(&self.app.world,&s.cap)}
            else{self.app.streamer.activate_mct_resident(&self.app.world,s.cap.permit())};
        #[cfg(not(feature="qa-cartography-table-native-durable"))]
        let admitted=self.app.streamer.activate_mct_resident(&self.app.world,s.cap.permit());
        if !admitted{self.stop(e,"MCT/MCD exact resident admission".into());return;}
        if let Err(err)=self.app.mct_upload(placed,false){self.stop(e,err);return;}
        #[cfg(feature="qa-cartography-table-native-durable")]
        if self.app.mcd_is_durable()&&placed{println!("MCD_COLD_MESH_OK native_table=1 stock=0 no_placement_queue=1 no_regrant=1");}
        self.app.set_grab(true);
    }
    fn window_event(&mut self,e:&ActiveEventLoop,id:WindowId,event:WindowEvent){
        if let Err(err)=self.app.mct_valid(){self.stop(e,err);return;}
        if !self.safe(&event){
            println!("MCT_INPUT_REFUSED unsupported_native_event");return;
        }
        let redraw=matches!(&event,WindowEvent::RedrawRequested);
        let close=matches!(&event,WindowEvent::CloseRequested);
        let before=self.app.gfx.as_ref().map(|g|g.frames_presented).unwrap_or(0);
        self.app.window_event(e,id,event);
        if let Err(err)=self.app.mct_valid(){self.stop(e,err);return;}
        if redraw&&self.app.gfx.as_ref().is_some_and(|g|g.frames_presented>before){
            if let Err(err)=self.app.mct_after_frame(){self.stop(e,err);}
        }
        if close{
            #[cfg(feature="qa-cartography-table-native-durable")]
            if self.app.mcd_is_durable(){let s=self.app.mct_session.as_ref().unwrap();println!("MCD_NATIVE_CLOSE_OK durable={} saves={} no_close_write=1",s.cap.durable_stage(),s.saves);return;}
            println!("MCT_NATIVE_CLOSE_OK pristine_unchanged=1 saves=0");
        }
    }
    fn device_event(&mut self,e:&ActiveEventLoop,id:DeviceId,event:DeviceEvent){
        if let Err(err)=self.app.mct_valid(){self.stop(e,err);return;}
        if self.app.screen==ShellScreen::Playing&&!self.app.ui_open&&matches!(event,DeviceEvent::MouseMotion{..}){self.app.device_event(e,id,event);}
    }
}
pub(crate) fn run(cap:Capability)->Result<(),String>{
    let initial=cap.load()?;
    let audio=cap.root().join("mct-audio.cfg");
    let mut app=App::build_inner(||AudioEngine::without_output_for_qa(audio),Some(initial));
    #[cfg(feature="qa-cartography-table-native-durable")]
    if cap.is_durable(){app.weather=table::durable_weather()?;}
    app.mct_session=Some(Session::new(cap));app.settings.difficulty=crate::shell::Difficulty::Peaceful;
    app.screen=ShellScreen::Playing;app.current_world=None;
    // Direct private playing room, no shell initialization, no ordinary
    // world list, no persisted settings or audio.
    if app.save_game(){return Err("MCT save guard failed".into());}
    let event=EventLoop::new().map_err(|e|e.to_string())?;event.set_control_flow(ControlFlow::Poll);
    let mut state=NativeApp{app,error:None};event.run_app(&mut state).map_err(|e|e.to_string())?;
    if let Some(e)=state.error.or(state.app.startup_error){return Err(e);}
    state.app.mct_session.as_ref().ok_or("MCT session vanished")?.cap.recheck()?;
    Ok(())
}

#[cfg(test)]
#[test]
fn mct_ordinary_crafting_route_unchanged(){
    let plain=table::author("plain").unwrap();let mut g=save::game_from_bytes(&plain).unwrap();
    g.world.set_block_quiet(table::TARGET,crate::block::CRAFTING_TABLE);
    let initial=table::Initial{world:g.world,player:g.player.take().unwrap(),registry:ItemRegistry::new()};
    let mut a=App::build_inner(||AudioEngine::without_output_for_qa(std::path::PathBuf::from("unused-mct-audio.cfg")),Some(initial));
    a.screen=ShellScreen::Playing;
    assert!(a.mct_session.is_none()&&a.items.get(table::ITEM).is_none());
    let hit=raycast(&a.world,a.player.eye(),a.player.look_dir(),6.).unwrap();assert_eq!(hit.id,crate::block::CRAFTING_TABLE);
    a.use_right(true);assert!(a.ui_open&&a.craft_grid.width==3&&a.craft_grid.height==3&&!a.mct_menu_active());
    a.close_ui();assert!(!a.ui_open&&a.world.get_block(table::TARGET)==crate::block::CRAFTING_TABLE);
    println!("MCT_ORDINARY_CRAFT_CONTROL_OK actual_native_ray=1 ordinary_grid=3x3 no_private_registry=1");
}


#[cfg(feature="qa-cartography-table-native-durable")]
impl App{
    pub(super) fn mcd_is_durable(&self)->bool{self.mct_session.as_ref().is_some_and(|s|s.cap.is_durable())}
    fn mcd_project(&self)->Result<Vec<u8>,String>{
        self.mct_valid()?;
        let s=self.mct_session.as_ref().ok_or("MCD no owner")?;
        if !s.cap.is_durable()||s.cap.durable_stage()!=0||!s.placed||s.receipt.is_none()||s.saves!=0
            ||self.screen!=ShellScreen::Paused||self.menu_nav.selected!=2||self.ui_open||s.menu.is_some(){
            return Err("MCD only one actual paused SaveAndTitle after placement".into());}
        // The ordinary native App writer would archive these live lists.
        // Nothing may disappear in this closed fixture projection.
        if !self.drops.is_empty()||!self.orbs.is_empty()||!self.mobs.is_empty()||!self.falling.saved_records(&self.world).is_some_and(|v|v.is_empty())
            ||self.boats.records().next().is_some()||self.carts.records().next().is_some()||!self.horses.records().is_empty()
            ||self.campfires.records().next().is_some()||!self.cod.archive().is_empty()||!self.inactive.is_empty()
            ||!self.furnaces.is_empty()||!self.chests.is_empty()||!self.redstone.button_timers().is_empty()||!self.enchanting.is_empty()
            ||!self.anvils.is_empty()||!self.brewing.is_empty()||!self.tech.machines.is_empty()||!self.tech.conduits.is_empty()
            ||self.wither.is_some()||!self.beacons.is_empty()||self.eco.is_some()||self.eco_texto.is_some(){
            return Err("MCD unsupported live archive or extras".into());}
        let plain=table::author("plain")?;
        let canonical=save::game_from_bytes(&plain).map_err(|e|e.to_string())?;
        let player=save::PlayerSave::new(self.player.pos,self.player.yaw,self.player.pitch,self.spawn,self.survival.clone());
        if canonical.player.as_ref()!=Some(&player){return Err("MCD actual ordinary player differs from canonical after debit".into());}
        let projected=self.world.mcd_plain_projection(s.cap.permit())?;
        let extras=save::SaveExtras{furnaces:&self.furnaces,chests:&self.chests,button_timers:self.redstone.button_timers(),
            enchanting:&self.enchanting,anvils:&self.anvils,brewing:Some(&self.brewing),tech:Some(&self.tech),
            village:Some(save::VillageSave{state:&self.village,mobs:&self.mobs}),endgame:Some(&self.endgame),
            structures:Some(&self.structures),wither:self.wither.as_ref(),beacons:Some(&self.beacons)};
        // The signed native body contained two exact empty inactive
        // dimensions; the private App never instantiates their workers.
        // Retain their actual canonical decoded world/extras, not defaults.
        if canonical.others.len()!=2||canonical.others.iter().any(|d|d.world.chunk_count()!=0){return Err("MCD canonical inactive dimensions".into());}
        let other_extras:Vec<_>=canonical.others.iter().map(|d|save::SaveExtras{
            furnaces:&d.furnaces,chests:&d.chests,button_timers:&d.button_timers,enchanting:&d.enchanting,anvils:&d.anvils,
            brewing:Some(&d.brewing),tech:Some(&d.tech),village:Some(save::VillageSave{state:&d.village_state,mobs:&d.village_mobs}),
            endgame:Some(&d.endgame),structures:Some(&d.structures),wither:d.wither.as_ref(),beacons:Some(&d.beacons)}).collect();
        let others:Vec<_>=canonical.others.iter().zip(other_extras.iter()).map(|(d,e)|(&d.world,e)).collect();
        let bytes=save::game_to_bytes_with_discoveries(self.base_seed,&projected,&player,&extras,&others,&self.weather,
            self.eco_texto.as_deref(),self.recipe_discovery.archived()).map_err(|e|e.to_string())?;
        if bytes!=plain{return Err(format!("MCD actual complete native projection differs len={} expected={} sha={}",bytes.len(),plain.len(),crate::updater::sha256_hex(&bytes)));}
        let opened=save::game_from_bytes(&bytes).map_err(|e|e.to_string())?;
        if !table::world_shape(&opened.world,false)||opened.player.as_ref()!=Some(&player)
            ||save::game_to_bytes(&opened.world,opened.player.as_ref(),&opened.furnaces)!=bytes{return Err("MCD ordinary reader/reencode mismatch".into());}
        Ok(bytes)
    }
    pub(super) fn mcd_save(&mut self)->bool{
        let result=(||{
            let bytes=self.mcd_project()?;
            let body_sha=crate::updater::sha256_hex(&bytes);
            let s=self.mct_session.as_mut().ok_or("MCD missing native receipt owner")?;
            let receipt=s.receipt.as_ref().ok_or("MCD missing native receipt")?;
            let prior=s.cap.durable_digest().ok_or("MCD missing prior digest")?.to_owned();
            s.cap.durable_commit(&bytes,receipt)?;
            s.receipt=None;s.saves+=1;
            println!("MCD_SAVE_OK actual_pause_selected=2 actual_native_receipt=1 plain_exact=1 raw_private=0 stage=1 saves=1 prior_sha={prior} body_sha={body_sha} save_sha={}",s.cap.durable_digest().ok_or("POST_RENAME MCD missing committed digest")?);
            Ok::<(),String>(())
        })();
        match result{
            Ok(())=>true,
            Err(e) if e.starts_with("POST_RENAME")=>{
                println!("MCD_POST_RENAME_UNCERTAIN committed_or_uncertain=1 no_replay=1 no_rollback=1 error={e}");
                self.mct_fail(e);false
            }
            Err(e)=>{println!("MCD_SAVE_REFUSED {e}");false}
        }
    }
}
