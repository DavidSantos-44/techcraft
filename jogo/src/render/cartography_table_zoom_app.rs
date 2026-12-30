//! MCZ actual native table ray, inventory/cursor, one real zoom and atomic cold.
use super::*;
use crate::{cartography_table_native as table,cartography_core::{CartographySlots,MapStore,Operation,Preview,Material},
    cartography_table_session::Stack,cartography_item_carrier::MapItemIds,
    launch_root::cartography_table_native::zoom::Capability,save::cartography_native_qa as carrier};
use std::num::NonZeroU8;
use wgpu as g;
const TABLE:[crate::hud::Rect;3]=[(-0.55,0.19,-0.35,0.39),(-0.22,0.19,-0.02,0.39),(0.25,0.19,0.45,0.39)];
fn inv_rect(i:usize)->crate::hud::Rect{
    let x=-0.72+(i%9)as f32*0.16;
    let y=if i<9{-0.68}else{-0.49+((i-9)/9)as f32*0.16};
    (x,y,x+0.14,y+0.14)
}
fn hit(r:crate::hud::Rect,p:(f32,f32))->bool{p.0>=r.0&&p.0<r.2&&p.1>=r.1&&p.1<r.3}
struct Receipt{prior:String,store_sha:String,revision:u32}
pub(super) struct Session{
    pub(super) cap:Capability,maps:MapStore,ids:MapItemIds,rows:[Option<ItemStack>;2],menu:bool,
    revision:u32,shown:Option<u32>,shown_preview:Option<Preview>,empty_sha:Option<String>,preview_sha:Option<String>,transactions:u8,saves:u8,
    quads:usize,failure:Option<String>,last_frame:String,receipt:Option<Receipt>,
}
impl Session{
    pub(super) fn wants_capture(&self)->bool{self.menu&&self.shown!=Some(self.revision)}
    fn live_stage(&self)->u8{if self.cap.stage()==1||self.transactions==1{1}else{0}}
    fn changed(&mut self){self.revision+=1;self.shown=None;self.shown_preview=None;self.preview_sha=None;}
    fn core(&self,reg:&ItemRegistry)->Result<CartographySlots,String>{
        let mut out=CartographySlots::default();
        if let Some(x)=self.rows[0]{match self.ids.model_stack(x,&self.maps,reg).map_err(|e|format!("{e:?}"))?{Some(Stack::Map(m))=>out.input=Some(m),_=>return Err("MCZ nonmap input".into())}}
        if let Some(x)=self.rows[1]{match self.ids.model_stack(x,&self.maps,reg).map_err(|e|format!("{e:?}"))?{Some(Stack::Material(m)) if m.kind==Material::Paper=>out.material=Some(m),_=>return Err("MCZ nonpaper input".into())}}
        Ok(out)
    }
    fn preview(&self,reg:&ItemRegistry)->Option<Preview>{
        if self.live_stage()!=0{return None;}
        self.core(reg).ok()?.preview(&self.maps).ok().filter(|p|p.operation==Operation::Zoom)
    }
    fn owners(&self,inv:&crate::item::Inventory,cursor:Option<ItemStack>,rows:[Option<ItemStack>;2],reg:&ItemRegistry)->bool{
        if inv.selected!=0||inv.slots[3..].iter().any(Option::is_some){return false;}
        let stage=self.live_stage();let Some(id)=self.maps.id_from_value(u32::from(stage))else{return false;};
        let Ok(map)=self.ids.filled_stack(id,NonZeroU8::new(1).unwrap(),&self.maps,reg)else{return false;};
        let paper=ItemStack::new(reg,crate::item::ITEM_PAPER,1);let stone=ItemStack::new(reg,crate::item::ITEM_STONE,1);
        if inv.slots[0].is_some_and(|v|v!=map)||inv.slots[1].is_some_and(|v|v!=paper)||inv.slots[2].is_some_and(|v|v!=stone)
            ||rows[0].is_some_and(|v|v!=map||stage!=0)||rows[1].is_some_and(|v|v!=paper||stage!=0){return false;}
        let mut counts=[0u8;3];
        for v in inv.slots.iter().copied().chain(rows).chain([cursor]).flatten(){
            let i=if v==map{0}else if v==paper{1}else if v==stone{2}else{return false;};counts[i]=counts[i].saturating_add(1);
        }
        counts==[1,1-stage,1]
    }
}
fn draw_slot(v:&mut Vec<HudVertex>,r:crate::hud::Rect,view:SlotView,color:[f32;4]){
    crate::hud::push_rect(v,r.0-0.008,r.1-0.008,r.2+0.008,r.3+0.008,[0.68,0.70,0.72,1.]);
    crate::hud::push_rect(v,r.0,r.1,r.2,r.3,color);
    let m=0.025;crate::hud::push_item_icon(v,(r.0+m,r.1+m,r.2-m,r.3-m),view.icon,view.color,view.accent,view.tile);
}
impl App{
    pub(super) fn mcz_menu_active(&self)->bool{self.mcz_session.as_ref().is_some_and(|s|s.menu)}
    pub(super) fn mcz_menu_vertices(&self,aspect:f32)->Vec<HudVertex>{
        let Some(s)=self.mcz_session.as_ref()else{return Vec::new();};
        let mut v=Vec::new();crate::hud::push_rect(&mut v,-0.82,-0.76,0.82,0.72,[0.10,0.12,0.16,1.]);
        crate::hud::push_text_centered(&mut v,"Bancada de cartografia - ampliar",0.,0.62,0.042,aspect,[0.94,0.95,0.96,1.]);
        for i in 0..2{draw_slot(&mut v,TABLE[i],self.slot_view(s.rows[i]),[0.32,0.37,0.42,1.]);}
        let preview=s.preview(&self.items);
        // Preview is not allocated or owned; display the actual source icon.
        let output_view=if preview.is_some(){self.slot_view(s.rows[0])}else{SlotView::default()};
        draw_slot(&mut v,TABLE[2],output_view,if preview.is_some(){[0.19,0.62,0.35,1.]}else{[0.18,0.20,0.25,1.]});
        for (x,name) in [(-0.45,"Mapa"),(-0.12,"Papel"),(0.35,if preview.is_some(){"Escala 1"}else{"Saida"})]{
            crate::hud::push_text_centered(&mut v,name,x,0.11,0.036,aspect,[0.93,0.94,0.95,1.]);}
        for i in 0..36{draw_slot(&mut v,inv_rect(i),self.slot_view(self.survival.inventory.slots[i]),[0.27,0.30,0.35,1.]);}
        if let Some(cursor)=self.cursor_stack{
            let(x,y)=self.mouse_ndc;let sv=self.slot_view(Some(cursor));crate::hud::push_item_icon(&mut v,(x-0.055,y-0.055,x+0.055,y+0.055),sv.icon,sv.color,sv.accent,sv.tile);
        }
        v
    }
    fn mcz_fail(&mut self,e:String){if let Some(s)=self.mcz_session.as_mut(){s.failure=Some(e);}}
    fn mcz_valid(&self)->Result<(),String>{
        let s=self.mcz_session.as_ref().ok_or("MCZ missing owner")?;
        if let Some(e)=&s.failure{return Err(e.clone());}
        s.cap.recheck()?;
        let stage=s.live_stage();
        if s.transactions>1||s.saves>1||s.receipt.is_some()!=(s.transactions==1&&s.cap.stage()==0)||s.cap.stage()==0&&s.saves!=0||s.cap.stage()==1&&s.transactions==1&&s.saves!=1
            ||!table::world_shape(&self.world,true)||self.base_seed!=table::SEED||self.player.pos!=table::start()
            ||self.player.yaw!=table::yaw()||self.player.pitch!=table::pitch()||self.spawn!=table::start()
            ||self.survival.mode!=crate::survival::GameMode::Survival||self.survival.is_dead()
            ||self.survival.offhand().is_some()||self.survival.armor.iter().any(Option::is_some)
            ||self.ui_open!=s.menu||!s.menu&&(self.cursor_stack.is_some()||s.rows.iter().any(Option::is_some))
            ||self.craft_grid.cells.iter().any(Option::is_some)||self.current_world.is_some()
            ||!self.generation.is_dormant_map_readonly()||!self.meshing.is_dormant_map_readonly()||!self.mesh_queue.is_empty()||!self.mesh_ready.is_empty()
            ||s.maps!=carrier::mcz_expected_maps(stage).map_err(|e|e.to_string())?
            ||!s.owners(&self.survival.inventory,self.cursor_stack,s.rows,&self.items){return Err("MCZ native owner/world invariant".into());}
        if !(self.screen==ShellScreen::Playing||self.screen==ShellScreen::Paused&&!s.menu||self.screen==ShellScreen::Title&&s.saves==1&&s.cap.stage()==1&&!s.menu){
            return Err("MCZ screen invariant".into());}
        Ok(())
    }
    pub(super) fn mcz_right_preflight(&mut self,initial:bool)->bool{
        if let Err(e)=self.mcz_valid(){self.mcz_fail(e);return false;}
        if !initial||self.ui_open||self.screen!=ShellScreen::Playing{println!("MCZ_INPUT_REFUSED repeat_or_menu");return false;}
        if !raycast(&self.world,self.player.eye(),self.player.look_dir(),6.).is_some_and(|h|h.id==table::BLOCK&&h.block==table::TARGET){
            println!("MCZ_INPUT_REFUSED ray");return false;}true
    }
    pub(super) fn mcz_open_menu(&mut self,h:crate::raycast::RayHit){
        if h.id!=table::BLOCK||h.block!=table::TARGET||self.ui_open{return;}
        self.open_ui(2,2);let s=self.mcz_session.as_mut().unwrap();s.menu=true;s.empty_sha=None;s.changed();
        println!("MCZ_NATIVE_MENU_OPEN_OK block=4206 ray=1 revision={}",s.revision);
    }
    pub(super) fn mcz_close_preflight(&mut self)->bool{
        let s=self.mcz_session.as_mut().unwrap();
        if s.rows.iter().any(Option::is_some)||self.cursor_stack.is_some(){println!("MCZ_INPUT_REFUSED nonempty_close");return false;}
        s.menu=false;s.changed();println!("MCZ_NATIVE_MENU_CLOSE_OK empty_rows_cursor=1");true
    }
    pub(super) fn mcz_click(&mut self,right:bool){
        if let Err(e)=self.mcz_valid(){self.mcz_fail(e);return;}
        if right||ui_shift_pressed(self.mod_keys()){println!("MCZ_INPUT_REFUSED right_or_shift");return;}
        let point=self.mouse_ndc;
        if hit(TABLE[2],point){if let Err(e)=self.mcz_take(){println!("MCZ_INPUT_REFUSED output {e}");}return;}
        let idx=(0..36).find(|&i|hit(inv_rect(i),point));
        let table_idx=(0..2).find(|&i|hit(TABLE[i],point));
        let Some(s)=self.mcz_session.as_mut()else{return;};
        if let Some(i)=idx.filter(|&i|i<3){
            let mut trial=self.survival.inventory.clone();let result=trial.click_slot(i,self.cursor_stack,false,&self.items);
            if !s.owners(&trial,result,s.rows,&self.items){println!("MCZ_INPUT_REFUSED inventory_ownership");return;}
            let native=self.survival.inventory.click_slot(i,self.cursor_stack,false,&self.items);
            if native!=result||self.survival.inventory!=trial{s.failure=Some("MCZ native inventory divergence".into());return;}
            self.cursor_stack=native;s.changed();println!("MCZ_NATIVE_CLICK_OK inventory={i} revision={}",s.revision);
        }else if let Some(i)=table_idx{
            if s.live_stage()!=0{println!("MCZ_INPUT_REFUSED replay_table");return;}
            let mut rows=s.rows;let result=crate::item::click_stack_slot(&mut rows[i],self.cursor_stack,false,&self.items);
            if !s.owners(&self.survival.inventory,result,rows,&self.items){println!("MCZ_INPUT_REFUSED table_ownership");return;}
            let native=crate::item::click_stack_slot(&mut s.rows[i],self.cursor_stack,false,&self.items);
            if native!=result||s.rows!=rows{s.failure=Some("MCZ native table slot divergence".into());return;}
            self.cursor_stack=native;s.changed();println!("MCZ_NATIVE_CLICK_OK table={i} revision={}",s.revision);
        }else{println!("MCZ_INPUT_REFUSED unsupported_slot");}
    }
    fn mcz_take(&mut self)->Result<(),String>{
        let s=self.mcz_session.as_mut().ok_or("MCZ owner")?;
        s.cap.recheck()?;
        if self.cursor_stack.is_some()||s.live_stage()!=0||s.shown!=Some(s.revision)||s.preview_sha.is_none(){return Err("stale/replay/or cursor".into());}
        let expected=s.shown_preview.ok_or("no presented preview")?;
        if s.preview(&self.items)!=Some(expected){return Err("presented preview revision/allocation changed".into());}
        let mut core=s.core(&self.items)?;let mut maps=s.maps.clone();let mut dst=None;
        let cap=NonZeroU8::new(self.items.max_stack(s.ids.filled)).ok_or("map capacity")?;
        core.take(&mut maps,expected,&mut dst,cap).map_err(|e|format!("{e:?}"))?;
        let row0=core.input.map(|m|s.ids.native_stack(Stack::Map(m),&maps,&self.items)).transpose().map_err(|e|format!("{e:?}"))?;
        let row1=core.material.map(|m|s.ids.native_stack(Stack::Material(m),&maps,&self.items)).transpose().map_err(|e|format!("{e:?}"))?;
        let output=s.ids.native_stack(Stack::Map(dst.ok_or("output missing")?),&maps,&self.items).map_err(|e|format!("{e:?}"))?;
        if row0.is_some()||row1.is_some()||maps!=carrier::mcz_expected_maps(1).map_err(|e|e.to_string())?
            ||self.survival.inventory.slots[0].is_some()||self.survival.inventory.slots[1].is_some()
            ||self.survival.inventory.slots[2]!=Some(ItemStack::new(&self.items,crate::item::ITEM_STONE,1)){return Err("exact atomic output".into());}
        // All fallible work complete; publish the actual native cursor and rows
        // together with the new store. Existing source map remains identical.
        let receipt=Receipt{prior:s.cap.digest().to_owned(),store_sha:crate::updater::sha256_hex(&maps.encode()),revision:s.revision+1};
        s.maps=maps;s.rows=[row0,row1];self.cursor_stack=Some(output);s.transactions=1;s.changed();s.receipt=Some(receipt);
        println!("MCZ_NATIVE_ZOOM_OK actual_output_click=1 map0_unchanged=1 paper_debit=1 map1=1 scale=1 center=64,64 blank_pixels=16384 transactions=1");Ok(())
    }
    fn mcz_upload(&mut self)->Result<(),String>{
        if !table::world_shape(&self.world,true)||!self.mesh_queue.is_empty()||!self.mesh_queued.is_empty(){return Err("MCZ mesh preflight".into());}
        let cp=table::CP;let c=self.world.chunk(cp).ok_or("MCZ resident")?;let snap=ChunkSnapshot::capture_world(c,&self.world,Some(self.base_seed));
        let sections=crate::meshing::mesh_snapshot_sections(&snap,&self.world.registry);
        let connections=crate::occlusion::connectivity_with_summaries(&|x,y,z|snap.block_local(x,y,z),&self.world.registry,snap.section_summaries());
        let quads=sections.iter().map(|m|m.quad_count()).sum::<usize>();
        let top=sections.iter().flat_map(|m|m.vertices.iter()).filter(|v|v.tile==u32::from(table::TOP)).count();
        let side=sections.iter().flat_map(|m|m.vertices.iter()).filter(|v|v.tile==u32::from(table::SIDE)).count();
        if quads!=11||top==0||side==0{return Err("MCZ native table mesh".into());}
        let gfx=self.gfx.as_mut().ok_or("MCZ actual Gfx")?;gfx.upload_chunk(cp,&sections,connections);
        if gfx.chunks.len()!=1{return Err("MCZ mesh resident count".into());}
        self.mcz_session.as_mut().unwrap().quads=quads;
        println!("MCZ_ACTUAL_TABLE_MESH_OK native_block=4206 actual_top_vertices={top} actual_side_vertices={side} quads=11 no_placement_queue=1");Ok(())
    }
    fn mcz_after_frame(&mut self)->Result<(),String>{
        self.mcz_valid()?;
        let gfx=self.gfx.as_mut().ok_or("MCZ actual frame")?;let s=self.mcz_session.as_mut().unwrap();
        if let Some(result)=gfx.mcz_capture_result.take(){
            let sha=result?;if !s.menu||s.shown==Some(s.revision){return Err("MCZ unexpected actual ROI".into());}
            let shown=s.preview(&self.items);
            if shown.is_some(){
                let old=s.empty_sha.as_ref().ok_or("MCZ no actual disabled ROI")?;
                if &sha==old{return Err("MCZ actual preview ROI unchanged".into());}
                s.preview_sha=Some(sha.clone());s.shown_preview=shown;
                println!("MCZ_GPU_PREVIEW_OK revision={} actual_pixels=256 output_distinct=1 no_allocation=1 sha={sha}",s.revision);
            }else if self.cursor_stack.is_none(){s.empty_sha=Some(sha.clone());}
            s.shown=Some(s.revision);
        }
        if self.last_draw.chunks_drawn==0||self.last_draw.quads_drawn==0{return Err("MCZ actual native draw".into());}
        let id=|x:Option<ItemStack>|->i32{x.and_then(|v|v.components.map_payload()).map_or(-1,|b|i32::from_le_bytes([b[1],b[2],b[3],0]))};
        let ray=raycast(&self.world,self.player.eye(),self.player.look_dir(),6.).map_or(0,|h|h.id.0);
        let line=format!("MCZ_FRAME_OK screen={:?} nav={} menu={} shown={} revision={} preview={} map={} paper={} stone={} row0={} row1={} cursor={} cursor_item={} maps={} txn={} durable={} saves={} ray={} drawn={} quads={} size={}x{} save_sha={}",
            self.screen,self.menu_nav.selected,s.menu as u8,(s.shown==Some(s.revision))as u8,s.revision,s.preview(&self.items).is_some()as u8,
            id(self.survival.inventory.slots[0]),self.survival.inventory.slots[1].map_or(0,|v|v.count),self.survival.inventory.slots[2].map_or(0,|v|v.count),
            id(s.rows[0]),s.rows[1].map_or(0,|v|v.count),id(self.cursor_stack),self.cursor_stack.map_or(0,|v|v.item.0),s.maps.len(),s.transactions,s.cap.stage(),s.saves,ray,self.last_draw.chunks_drawn,s.quads,gfx.config.width,gfx.config.height,s.cap.digest());
        if line!=s.last_frame{s.last_frame=line.clone();println!("{line}");}Ok(())
    }
    fn mcz_project_save(&self)->Result<Vec<u8>,String>{
        self.mcz_valid()?;let s=self.mcz_session.as_ref().ok_or("MCZ owner")?;
        let receipt=s.receipt.as_ref().ok_or("MCZ native output receipt missing")?;
        if receipt.prior!=s.cap.digest()||receipt.store_sha!=crate::updater::sha256_hex(&s.maps.encode())||receipt.revision>s.revision{return Err("MCZ stale native output receipt".into());}
        if s.cap.stage()!=0||s.transactions!=1||s.saves!=0||self.screen!=ShellScreen::Paused||self.menu_nav.selected!=2||self.ui_open||self.cursor_stack.is_some(){return Err("MCZ actual selected save after transaction only".into());}
        if !self.drops.is_empty()||!self.orbs.is_empty()||!self.mobs.is_empty()||!self.falling.saved_records(&self.world).is_some_and(|v|v.is_empty())
            ||self.boats.records().next().is_some()||self.carts.records().next().is_some()||!self.horses.records().is_empty()
            ||self.campfires.records().next().is_some()||!self.cod.archive().is_empty()||!self.inactive.is_empty()
            ||!self.furnaces.is_empty()||!self.chests.is_empty()||!self.redstone.button_timers().is_empty()||!self.enchanting.is_empty()
            ||!self.anvils.is_empty()||!self.brewing.is_empty()||!self.tech.machines.is_empty()||!self.tech.conduits.is_empty()
            ||self.wither.is_some()||!self.beacons.is_empty()||self.eco.is_some()||self.eco_texto.is_some(){return Err("MCZ unsupported archives/extras".into());}
        let plain=carrier::mcz_expected_plain(1).map_err(|e|e.to_string())?;let canonical=save::game_from_bytes(&plain).map_err(|e|e.to_string())?;
        let player=save::PlayerSave::new(self.player.pos,self.player.yaw,self.player.pitch,self.spawn,self.survival.clone());
        let world=self.world.mcd_plain_projection(s.cap.permit())?;
        let projection=carrier::mcz_project(&world,&player,&self.chests,&s.maps,&self.items,s.ids).map_err(|e|e.to_string())?;
        if canonical.player.as_ref()!=Some(&projection.player)||!projection.matches_live(&player,&self.chests,&self.drops){return Err("MCZ actual projected player".into());}
        let extras=save::SaveExtras{furnaces:&self.furnaces,chests:&projection.chests,button_timers:self.redstone.button_timers(),
            enchanting:&self.enchanting,anvils:&self.anvils,brewing:Some(&self.brewing),tech:Some(&self.tech),
            village:Some(save::VillageSave{state:&self.village,mobs:&self.mobs}),endgame:Some(&self.endgame),structures:Some(&self.structures),wither:self.wither.as_ref(),beacons:Some(&self.beacons)};
        if canonical.others.len()!=2||canonical.others.iter().any(|d|d.world.chunk_count()!=0){return Err("MCZ inactive dimensions".into());}
        let other_extras:Vec<_>=canonical.others.iter().map(|d|save::SaveExtras{furnaces:&d.furnaces,chests:&d.chests,button_timers:&d.button_timers,enchanting:&d.enchanting,anvils:&d.anvils,brewing:Some(&d.brewing),tech:Some(&d.tech),village:Some(save::VillageSave{state:&d.village_state,mobs:&d.village_mobs}),endgame:Some(&d.endgame),structures:Some(&d.structures),wither:d.wither.as_ref(),beacons:Some(&d.beacons)}).collect();
        let others:Vec<_>=canonical.others.iter().zip(other_extras.iter()).map(|(d,e)|(&d.world,e)).collect();
        let bytes=save::game_to_bytes_with_discoveries(self.base_seed,&world,&projection.player,&extras,&others,&self.weather,self.eco_texto.as_deref(),self.recipe_discovery.archived()).map_err(|e|e.to_string())?;
        if bytes!=plain{return Err("MCZ actual complete native ordinary projection differs".into());}
        projection.encode_zoom(&bytes,&s.maps,&self.items,s.ids).map_err(|e|e.to_string())
    }
    pub(super) fn mcz_save(&mut self)->bool{
        let result=(||{let bytes=self.mcz_project_save()?;let s=self.mcz_session.as_mut().ok_or("MCZ owner")?;s.cap.commit(&bytes)?;s.saves=1;s.receipt=None;
            println!("MCZ_SAVE_OK actual_pause_selected=2 actual_transaction=1 plain_exact=1 raw_private=0 stage=1 saves=1 save_sha={}",s.cap.digest());Ok::<(),String>(())})();
        match result{Ok(())=>true,Err(e) if e.starts_with("POST_RENAME")=>{let msg=format!("MCZ_POST_RENAME_UNCERTAIN committed_or_uncertain=1 no_replay=1 no_rollback=1 {e}");println!("{msg}");self.mcz_fail(msg);false},Err(e)=>{println!("MCZ_SAVE_REFUSED {e}");false}}
    }
}
pub(super) struct Capture{buffer:g::Buffer}
impl Capture{
    pub(super) fn begin(d:&g::Device,e:&mut g::CommandEncoder,f:&g::Texture,w:u32,h:u32)->Result<Self,String>{
        if w<640||h<480{return Err("MCZ surface too small".into());}
        let r=TABLE[2];let x=((1.+(r.0+r.2)/2.)*0.5*w as f32).round()as u32;let y=((1.-(r.1+r.3)/2.)*0.5*h as f32).round()as u32;
        if x<8||y<8||x+8>w||y+8>h{return Err("MCZ ROI bounds".into());}
        let buffer=d.create_buffer(&g::BufferDescriptor{label:Some("MCZ actual output slot pixels"),size:16*256,usage:g::BufferUsages::COPY_DST|g::BufferUsages::MAP_READ,mapped_at_creation:false});
        e.copy_texture_to_buffer(g::ImageCopyTexture{texture:f,mip_level:0,origin:g::Origin3d{x:x-8,y:y-8,z:0},aspect:g::TextureAspect::All},g::ImageCopyBuffer{buffer:&buffer,layout:g::ImageDataLayout{offset:0,bytes_per_row:Some(256),rows_per_image:Some(16)}},g::Extent3d{width:16,height:16,depth_or_array_layers:1});Ok(Self{buffer})
    }
    pub(super) fn finish(self,d:&g::Device)->Result<String,String>{
        let slice=self.buffer.slice(..);let(tx,rx)=std::sync::mpsc::channel();slice.map_async(g::MapMode::Read,move|r|{let _=tx.send(r);});d.poll(g::Maintain::Wait);rx.recv().map_err(|e|e.to_string())?.map_err(|e|e.to_string())?;
        let a=slice.get_mapped_range();let mut bytes=Vec::with_capacity(1024);for y in 0..16{bytes.extend_from_slice(&a[y*256..y*256+64]);}
        drop(a);self.buffer.unmap();Ok(crate::updater::sha256_hex(&bytes))
    }
}
struct NativeApp{app:App,error:Option<String>,blocked_mods:bool}
impl NativeApp{
    fn stop(&mut self,e:&ActiveEventLoop,msg:String){self.error=Some(msg);e.exit();}
    fn safe(&self,event:&WindowEvent)->bool{
        match event{
            WindowEvent::KeyboardInput{event,..}=>{let k=event.physical_key;!event.repeat&&if self.app.screen==ShellScreen::Playing{k==PhysicalKey::Code(KeyCode::Escape)}else if self.app.screen==ShellScreen::Paused{match k{PhysicalKey::Code(KeyCode::Escape)=>true,PhysicalKey::Code(KeyCode::KeyS)=>event.state==ElementState::Released||self.app.menu_nav.selected<2,PhysicalKey::Code(KeyCode::Enter)=>event.state==ElementState::Released||self.app.menu_nav.selected==2,_=>false}}else{false}},
            WindowEvent::MouseInput{button,..}=>!self.blocked_mods&&self.app.screen==ShellScreen::Playing&&(*button==MouseButton::Right||self.app.ui_open&&*button==MouseButton::Left),
            WindowEvent::CloseRequested=>!self.app.ui_open,
            WindowEvent::Focused(_)|WindowEvent::Resized(_)|WindowEvent::ScaleFactorChanged{..}|WindowEvent::CursorMoved{..}|WindowEvent::RedrawRequested=>true,
            _=>false,
        }
    }
}
impl ApplicationHandler for NativeApp{
    fn resumed(&mut self,e:&ActiveEventLoop){
        if self.app.gfx.is_some(){return;}self.app.resumed(e);if self.app.gfx.is_none(){return;}
        self.app.gfx.as_ref().unwrap().window.set_title("TechCraft MCZ QA - ampliar mapa");
        let s=self.app.mcz_session.as_ref().unwrap();
        if !self.app.streamer.activate_mcz_resident(&self.app.world,&s.cap){self.stop(e,"MCZ resident admission".into());return;}
        if let Err(err)=self.app.mcz_upload(){self.stop(e,err);return;}self.app.set_grab(true);
    }
    fn window_event(&mut self,e:&ActiveEventLoop,id:WindowId,event:WindowEvent){
        if let Err(err)=self.app.mcz_valid(){self.stop(e,err);return;}
        if let WindowEvent::ModifiersChanged(ref m)=event{let s=m.state();self.blocked_mods=s.shift_key()||s.control_key()||s.alt_key()||s.super_key();return;}
        if !self.safe(&event){println!("MCZ_INPUT_REFUSED unsupported_native_event");return;}
        let redraw=matches!(&event,WindowEvent::RedrawRequested);let close=matches!(&event,WindowEvent::CloseRequested);let before=self.app.gfx.as_ref().map(|g|g.frames_presented).unwrap_or(0);
        self.app.window_event(e,id,event);
        if let Err(err)=self.app.mcz_valid(){self.stop(e,err);return;}
        if redraw&&self.app.gfx.as_ref().is_some_and(|g|g.frames_presented>before){if let Err(err)=self.app.mcz_after_frame(){self.stop(e,err);return;}}
        if close{let s=self.app.mcz_session.as_ref().unwrap();println!("MCZ_NATIVE_CLOSE_OK durable={} saves={} no_close_write=1",s.cap.stage(),s.saves);}
    }
    fn device_event(&mut self,e:&ActiveEventLoop,_id:DeviceId,_event:DeviceEvent){if let Err(err)=self.app.mcz_valid(){self.stop(e,err);}}
}
pub(crate) fn run(cap:Capability)->Result<(),String>{
    let loaded=cap.load()?;let audio=cap.root().join("mcz-audio.cfg");
    let mut app=App::build_inner(||AudioEngine::without_output_for_qa(audio),Some(loaded.initial));app.weather=table::durable_weather()?;
    app.mcz_session=Some(Session{cap,maps:loaded.maps,ids:loaded.ids,rows:[None;2],menu:false,revision:0,shown:None,shown_preview:None,empty_sha:None,preview_sha:None,transactions:0,saves:0,quads:0,failure:None,last_frame:String::new(),receipt:None});
    app.settings.difficulty=crate::shell::Difficulty::Peaceful;app.screen=ShellScreen::Playing;app.current_world=None;
    app.mcz_valid()?;if app.save_game(){return Err("MCZ initial save guard".into());}
    let event=EventLoop::new().map_err(|e|e.to_string())?;event.set_control_flow(ControlFlow::Poll);
    let mut state=NativeApp{app,error:None,blocked_mods:false};event.run_app(&mut state).map_err(|e|e.to_string())?;
    if let Some(e)=state.error.or(state.app.startup_error){return Err(e);}state.app.mcz_session.as_ref().ok_or("MCZ vanished")?.cap.recheck()
}
