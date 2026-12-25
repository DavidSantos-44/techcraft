//! Signed, isolated T room for the native merchant menu adapter. The
//! four existing QA offers are unchanged. No synthetic villager ID,
//! catalogue promotion, new save field, asset or parallel UI layout.
use super::*;

#[cfg(not(feature="qa-trader-native-menu"))]
impl App{
    pub(super)fn trader_menu_active(&self)->bool{false}
    pub(super)fn trader_menu_click(&mut self,_right:bool){}
    pub(super)fn trader_menu_drop(&mut self,_all:bool)->Option<ItemStack>{None}
    pub(super)fn trader_menu_hud(&self,_aspect:f32)->Vec<HudVertex>{Vec::new()}
}

#[cfg(feature="qa-trader-native-menu")]
mod active{
use super::*;
use std::path::PathBuf;
use crate::aldeia_zumbi::trader_menu_scope::{SLUG,SEED as TRADER_SEED,ROOT_MARKER,ROOM_MARKER,ROOT_MAGIC,ROOM_MAGIC};
#[derive(Debug)]
pub struct Identity{path:PathBuf,round:u32}
fn real(path:&Path,dir:bool)->bool{
    let Ok(m)=path.symlink_metadata()else{return false;};
    #[cfg(windows)]{
        use std::os::windows::fs::MetadataExt;
        if m.file_attributes()&0x400!=0{return false;}
    }
    !m.file_type().is_symlink()&&if dir{m.is_dir()}else{m.is_file()}
}
fn marker(path:&Path,magic:&[u8])->bool{
    real(path,false)&&std::fs::metadata(path).is_ok_and(|m|m.len()==magic.len()as u64)
        &&std::fs::read(path).ok().as_deref()==Some(magic)
}
fn authorized_room(root:&Path,path:&Path,slug:&str,root_marker:&str,room_marker:&str,root_magic:&[u8],room_magic:&[u8])->bool{
    let worlds=root.join("mundos");let room=worlds.join(slug);
    let expected=room.join(crate::shell::WORLD_SAVE_FILE);
    real(root,true)&&real(&worlds,true)&&real(&room,true)&&real(path,false)
        &&path.file_name()==expected.file_name()
        &&path.parent().and_then(|p|p.file_name()).and_then(|s|s.to_str())==Some(slug)
        &&path.canonicalize().ok().zip(expected.canonicalize().ok()).is_some_and(|(a,b)|a==b)
        &&marker(&root.join(root_marker),root_magic)&&marker(&room.join(room_marker),room_magic)
}
fn authorized(root:&Path,path:&Path)->bool{
    authorized_room(root,path,SLUG,ROOT_MARKER,ROOM_MARKER,ROOT_MAGIC,ROOM_MAGIC)
}

impl App{
    fn trader_root(&self)->Option<&Path>{
        #[cfg(test)]if let Some(root)=self.trader_menu_test_root.as_deref(){return Some(root);}
        crate::launch_root::authenticated_general_root("T")
    }
    pub(in crate::render) fn trader_menu_requested(&self)->bool{
        self.trader_root().is_some()&&self.current_world.as_ref().is_some_and(|e|e.slug==SLUG)
    }
    #[cfg(feature="qa-llama-player-lead")]
    pub(in crate::render) fn llama_lead_scope_path(&self,path:&Path,seed:u64)->bool{
        use crate::aldeia_zumbi::llama_lead_scope::*;
        seed==SEED&&self.trader_root().is_some_and(|root|authorized_room(root,path,SLUG,ROOT_MARKER,ROOM_MARKER,ROOT_MAGIC,ROOM_MAGIC))
    }
    #[cfg(feature="qa-llama-player-lead")]
    pub(in crate::render) fn llama_lead_requested(&self)->bool{
        use crate::aldeia_zumbi::llama_lead_scope::*;
        self.current_world.as_ref().is_some_and(|e|e.slug==SLUG&&e.seed==Some(SEED))
            &&self.base_seed==SEED
    }
    #[cfg(feature="qa-llama-player-lead")]
    pub(in crate::render) fn llama_lead_scope(&self)->bool{
        self.llama_lead_requested()&&self.world.dimension==Dimension::Overworld
            &&self.world.seed==self.base_seed&&self.current_world.as_ref().is_some_and(|e|self.llama_lead_scope_path(&e.save_path,self.base_seed))
    }
    fn trader_scope(&self)->bool{
        let Some(entry)=self.current_world.as_ref()else{return false;};
        entry.slug==SLUG&&entry.seed==Some(TRADER_SEED)&&self.base_seed==TRADER_SEED
            &&self.world.dimension==Dimension::Overworld&&self.world.seed==TRADER_SEED
            &&self.trader_root().is_some_and(|root|authorized(root,&entry.save_path))
    }
    pub(in crate::render) fn trader_menu_active(&self)->bool{self.trader_menu.is_some()}
    fn trader_menu_valid(&self)->bool{
        self.trader_menu.as_ref().zip(self.current_world.as_ref()).is_some_and(|(id,e)|{
            e.save_path==id.path&&e.slug==SLUG&&self.base_seed==TRADER_SEED&&self.world.seed==TRADER_SEED
                &&self.world.dimension==Dimension::Overworld&&!self.survival.is_dead()
                &&self.world.aldeia.rodada==id.round
                &&self.world.aldeia.visita.as_ref().is_some_and(|v|!v.invisivel
                    &&(v.pos-self.player.pos).length()<8.&&self.world.is_resident(v.pos.block_pos()))
        })
    }
    /// On marked-room request a missing/invalid capability refuses the
    /// click instead of falling into the old immediate-purchase path.
    pub(in crate::render) fn try_open_trader_menu(&mut self)->bool{
        if !self.trader_menu_requested(){return false;}
        if !self.trader_scope()||self.world.aldeia.visita.as_ref().is_none_or(|v|v.invisivel)
            ||self.survival.is_dead(){return true;}
        self.close_ui();
        self.trade_session.heroi=false; // no villager hero discount
        debug_assert!(self.trade_session.inputs.iter().all(Option::is_none));
        self.trader_menu=Some(Identity{path:self.current_world.as_ref().unwrap().save_path.clone(),
            round:self.world.aldeia.rodada});
        self.ui_open=true;self.mouse_left=false;self.mouse_right=false;
        self.breaking.reset();self.set_grab(false);true
    }
    pub(in crate::render) fn reconcile_trader_menu(&mut self){
        if self.trader_menu_active()&&!self.trader_menu_valid(){self.close_ui();}
    }
    pub(in crate::render) fn trader_menu_click(&mut self,right:bool){
        if !self.trader_menu_valid()||!self.trader_scope(){self.close_ui();return;}
        let Some(hit)=trade_hit_test(&trade_layout(self.aspect()),self.mouse_ndc)else{return;};
        let shift=!right&&ui_shift_pressed(self.mod_keys())&&self.cursor_stack.is_none();
        match hit{
            TradeHit::Offer(row)=>{
                let v=self.world.aldeia.visita.as_ref().unwrap();
                self.trade_session.trader_select(v,row,&mut self.survival.inventory,&self.items);
            }
            TradeHit::Scrollbar=>{} // exactly 4 legacy rows; none to scroll
            TradeHit::Inventory(slot)=>{
                if shift{
                    let inv=&mut self.survival.inventory;
                    if let Some(stack)=inv.slots[slot].take(){
                        let dest=if slot<9{&mut inv.slots[9..]}else{&mut inv.slots[..9]};
                        inv.slots[slot]=crate::item::add_to_slots(dest,stack,&self.items);
                    }
                }else{
                    let cursor=self.cursor_stack.take();
                    self.cursor_stack=self.survival.inventory.click_slot(slot,cursor,right,&self.items);
                }
            }
            TradeHit::Input(i)=>{
                if shift{
                    if let Some(stack)=self.trade_session.inputs[i].take(){
                        self.trade_session.inputs[i]=self.survival.inventory.add(stack,&self.items);
                    }
                }else{
                    let mut stack=self.trade_session.inputs[i];self.loose_slot_click(&mut stack,right,|_|true);
                    self.trade_session.inputs[i]=stack;
                }
            }
            TradeHit::Output=>{
                let v=self.world.aldeia.visita.as_mut().unwrap();let pos=v.pos;
                let mut paid=false;
                if shift{
                    let Some(q)=self.trade_session.trader_quote(v,&self.items)else{return;};
                    for _ in 0..q.offer.max_uses{
                        if self.trade_session.trader_quote(v,&self.items).map(|x|x.index)!=Some(q.index){break;}
                        if self.trade_session.trader_take_inventory(v,&mut self.survival.inventory,&self.items).is_err(){break;}
                        paid=true;
                    }
                }else{
                    paid=self.trade_session.trader_take_cursor(v,&mut self.cursor_stack,&self.items).is_ok();
                }
                // Confirmation is once per admitted UI operation, not
                // every internal unit of a shift batch or an unpaid quote.
                if paid{let listener=self.player.eye();let right=self.right_vec();
                    self.audio.play_at(Sound::WanderingTraderYes,listener,right,pos);}

            }
        }
    }
    pub(in crate::render) fn trader_menu_drop(&mut self,all:bool)->Option<ItemStack>{
        if !self.trader_menu_valid()||!self.trader_scope(){self.close_ui();return None;}
        match trade_hit_test(&trade_layout(self.aspect()),self.mouse_ndc)?{
            TradeHit::Input(i)=>take_for_drop(&mut self.trade_session.inputs[i],all),
            TradeHit::Inventory(i)=>take_for_drop(&mut self.survival.inventory.slots[i],all),
            TradeHit::Output=>{
                let v=self.world.aldeia.visita.as_mut().unwrap();let pos=v.pos;
                let out=self.trade_session.trader_take_drop(v,&self.items);
                if out.is_some(){let listener=self.player.eye();let right=self.right_vec();
                    self.audio.play_at(Sound::WanderingTraderYes,listener,right,pos);}
                out
            },
            TradeHit::Offer(_)|TradeHit::Scrollbar=>None,
        }
    }
    pub(in crate::render) fn trader_menu_hud(&self,aspect:f32)->Vec<HudVertex>{
        if !self.trader_menu_valid(){return Vec::new();}
        let v=self.world.aldeia.visita.as_ref().unwrap();let layout=trade_layout(aspect);
        let inventory_views:[SlotView;36]=self.survival.inventory.slots.map(|s|self.slot_view(s));
        let views:Vec<TradeOfferView>=v.ofertas().iter().enumerate().map(|(i,offer)|{
            let cost_name=self.items.get(offer.cost_item).map(|d|nome_exibido(d.name)).unwrap_or("item");
            let result_name=self.items.get(offer.result_item).map(|d|nome_exibido(d.name)).unwrap_or("item");
            TradeOfferView{cost:self.slot_view(Some(ItemStack::new(&self.items,offer.cost_item,offer.cost_count))),
                result:self.slot_view(Some(ItemStack::new(&self.items,offer.result_item,offer.result_count))),
                label:format!("{} {} = {} {}",offer.cost_count,cost_name.to_uppercase(),offer.result_count,result_name.to_uppercase()),
                uses:v.usos[i],max_uses:offer.max_uses,locked:false,
                affordable:self.trade_session.trader_affordable(&self.survival.inventory,*offer,&self.items)}
        }).collect();
        let trade=TradeSlotsView{selected:self.trade_session.selected,scroll_offset:0,offer_total:views.len(),
            input:self.trade_session.inputs.map(|s|self.slot_view(s)),
            output:self.slot_view(self.trade_session.trader_output(v,&self.items))};
        build_merchant_ui_with_pack(aspect,&layout,"COMERCIANTE AMBULANTE","Ofertas da previa QA - selecione e retire o resultado",
            &views,&inventory_views,self.cursor_stack.map(|s|self.slot_view(Some(s))),self.mouse_ndc,crate::texpack::global(),trade)
    }
}
#[cfg(test)]
#[test]
fn g42_native_trader_menu_signed_app_and_reopen(){
    use crate::{item::*,aldeia_zumbi::CompraEstado};
    struct Temp(PathBuf);
    impl Drop for Temp{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let temp=Temp(std::env::temp_dir().join(format!("tc-g42-trader-menu-{}",std::process::id())));
    let mut a=App::build(AudioEngine::silent_for_test);
    a.world=World::new(TRADER_SEED);a.base_seed=TRADER_SEED;a.inactive.clear();
    a.world.insert_chunk(crate::chunk::Chunk::new(ChunkPos::new(0,0)));
    a.screen=ShellScreen::Playing;a.eco=None;a.grabbed=true;a.ui_open=false;
    let pos=Vec3::new(8.5,150.,8.5);
    a.spawn=pos+Vec3::new(0.,0.,2.5);a.world_spawn=a.spawn;a.player=Player::new(a.spawn);
    a.survival=SurvivalState::new();a.survival.mode=GameMode::Survival;
    assert!(a.world.aldeia.chegar(pos,TRADER_SEED));
    a.survival.inventory.slots[0]=Some(ItemStack::new(&a.items,ITEM_EMERALD,18));
    a.survival.inventory.slots[2]=Some(ItemStack::new(&a.items,ITEM_BOOK,1));
    let entry=crate::shell::create_world_entry(&temp.0.join("mundos"),SLUG,TRADER_SEED,GameMode::Survival.name()).unwrap();
    assert_eq!(entry.slug,SLUG);a.current_world=Some(entry.clone());
    assert!(a.save_game(),"{}",a.error_message);
    a.trader_menu_test_root=Some(temp.0.clone());
    // The reserved slug does not fall back to instant purchase when
    // the dedicated room markers are missing.
    let pre=a.survival.inventory.clone();
    a.use_right(true);assert!(!a.trader_menu_active());assert_eq!(a.survival.inventory,pre);
    assert_eq!(a.world.aldeia.visita.as_ref().unwrap().usos,[0;4]);
    std::fs::write(temp.0.join(ROOT_MARKER),ROOT_MAGIC).unwrap();
    std::fs::write(entry.dir.join(ROOM_MARKER),ROOM_MAGIC).unwrap();
    a.use_right(true);
    assert!(a.ui_open&&a.trader_menu_active());assert!(a.trade_open.is_none());
    assert_eq!(a.survival.inventory,pre);assert!(a.trade_session.inputs.iter().all(Option::is_none));
    assert!(!a.trader_menu_hud(a.aspect()).is_empty());
    let layout=trade_layout(a.aspect());
    let point=|r:(f32,f32,f32,f32)|((r.0+r.2)*0.5,(r.1+r.3)*0.5);
    let click=|a:&mut App,r,right|{a.mouse_ndc=point(r);a.ui_click(right);};
    click(&mut a,layout.rows[0],false);
    assert_eq!(a.trade_session.inputs[0].unwrap().count,18);
    assert_eq!(a.survival.inventory.count_item(ITEM_EMERALD),0);
    assert_eq!(a.world.aldeia.visita.as_ref().unwrap().usos,[0;4]);
    assert_eq!(a.trade_session.trader_output(a.world.aldeia.visita.as_ref().unwrap(),&a.items).unwrap().item,ITEM_SAPLING);
    click(&mut a,layout.inventory[2],false);
    let before=(a.trade_session.clone(),a.world.aldeia.visita.clone(),a.cursor_stack);
    click(&mut a,layout.output,false);
    assert_eq!((a.trade_session.clone(),a.world.aldeia.visita.clone(),a.cursor_stack),before);
    click(&mut a,layout.inventory[2],false);
    assert!(a.cursor_stack.is_none());
    assert!(!a.audio.drain_test_events().contains(&Sound::WanderingTraderYes));
    click(&mut a,layout.output,true);
    assert_eq!(a.cursor_stack,Some(ItemStack::new(&a.items,ITEM_SAPLING,1)));
    assert_eq!(a.trade_session.inputs[0].unwrap().count,15);
    assert_eq!(a.world.aldeia.visita.as_ref().unwrap().usos,[1,0,0,0]);
    assert_eq!(a.audio.drain_test_events().into_iter().filter(|s|*s==Sound::WanderingTraderYes).count(),1);
    click(&mut a,layout.inventory[3],false);
    click(&mut a,layout.rows[1],false);
    assert_eq!(a.trade_session.selected,Some(1));assert_eq!(a.trade_session.inputs[0].unwrap().count,15);
    assert_eq!(a.world.aldeia.visita.as_ref().unwrap().usos,[1,0,0,0]);
    click(&mut a,layout.rows[0],false);
    let inv_before=a.survival.inventory.clone();
    a.survival.inventory.slots.fill(Some(ItemStack::new(&a.items,ITEM_STONE,64)));
    a.keys.insert(KeyCode::ShiftLeft);
    let blocked=(a.trade_session.clone(),a.world.aldeia.visita.clone(),a.survival.inventory.clone());
    click(&mut a,layout.output,false);
    assert_eq!((a.trade_session.clone(),a.world.aldeia.visita.clone(),a.survival.inventory.clone()),blocked);
    assert!(!a.audio.drain_test_events().contains(&Sound::WanderingTraderYes));
    a.survival.inventory=inv_before; // restore disposable full-inventory probe
    click(&mut a,layout.output,false);a.keys.clear();
    assert_eq!(a.world.aldeia.visita.as_ref().unwrap().usos,[5,0,0,0]);
    assert_eq!(a.survival.inventory.count_item(ITEM_SAPLING),5);
    assert_eq!(a.audio.drain_test_events().into_iter().filter(|s|*s==Sound::WanderingTraderYes).count(),1);
    assert_eq!(a.trade_session.inputs[0].unwrap().count,3);
    assert!(a.trade_session.trader_output(a.world.aldeia.visita.as_ref().unwrap(),&a.items).is_none());
    click(&mut a,layout.output,false);assert!(a.cursor_stack.is_none());
    assert!(!a.audio.drain_test_events().contains(&Sound::WanderingTraderYes));
    assert_eq!(a.trade_session.inputs[0].unwrap().count,3); // never buys a different offer
    assert!(a.save_game(),"{}",a.error_message); // existing save closes/returns real escrow
    assert!(!a.trader_menu_active());assert!(a.trade_session.inputs.iter().all(Option::is_none));
    assert_eq!(a.survival.inventory.count_item(ITEM_EMERALD),3);
    let mut b=App::build(AudioEngine::silent_for_test);b.current_world=Some(entry.clone());
    b.trader_menu_test_root=Some(temp.0.clone());
    b.load_save_in_preview_scope(&entry.save_path,None).unwrap();
    assert_eq!(b.world.aldeia.visita.as_ref().unwrap().usos,[5,0,0,0]);
    assert_eq!(b.survival.inventory.count_item(ITEM_EMERALD),3);
    assert_eq!(b.survival.inventory.count_item(ITEM_SAPLING),5);
    b.world.insert_chunk(crate::chunk::Chunk::new(ChunkPos::new(0,0)));
    b.player=Player::new(a.spawn);b.screen=ShellScreen::Playing;b.grabbed=true;b.ui_open=false;
    b.use_right(true);assert!(b.trader_menu_active());
    click(&mut b,layout.rows[0],false);
    assert!(b.trade_session.inputs.iter().all(Option::is_none));
    click(&mut b,layout.rows[2],false);
    assert_eq!(b.trade_session.inputs[0].unwrap().count,3);
    b.mouse_ndc=point(layout.output);b.drop_key();
    assert_eq!(b.audio.drain_test_events().into_iter().filter(|s|*s==Sound::WanderingTraderYes).count(),1);
    assert_eq!(b.drops.iter().filter(|d|d.stack.item==ITEM_CACTUS).map(|d|u32::from(d.stack.count)).sum::<u32>(),1);
    assert_eq!(b.world.aldeia.visita.as_ref().unwrap().usos,[5,0,1,0]);
    assert_eq!(b.trade_session.inputs[0].unwrap().count,1);
    assert!(b.save_game(),"{}",b.error_message);
    b.load_save_in_preview_scope(&entry.save_path,None).unwrap();
    assert_eq!(b.world.aldeia.visita.as_ref().unwrap().usos,[5,0,1,0]);
    assert_eq!(b.survival.inventory.count_item(ITEM_EMERALD),1);
    assert_eq!(b.survival.inventory.count_item(ITEM_SAPLING),5);
    assert_eq!(b.drops.iter().filter(|d|d.stack.item==ITEM_CACTUS).map(|d|u32::from(d.stack.count)).sum::<u32>(),1);
    // Expiry invalidates the session and returns the unpaid input.
    b.world.insert_chunk(crate::chunk::Chunk::new(ChunkPos::new(0,0)));
    b.player=Player::new(a.spawn);b.screen=ShellScreen::Playing;b.grabbed=true;b.ui_open=false;
    b.use_right(true);assert!(b.trader_menu_active());click(&mut b,layout.rows[1],false);
    assert_eq!(b.trade_session.inputs[0].unwrap().count,1);
    b.world.aldeia.visita.as_mut().unwrap().restante=0.0001;
    b.day.paused=false;let dt=b.day.day_length_secs.max(1.)*0.001;b.tick_aldeia(dt);
    assert!(b.world.aldeia.visita.is_none());assert!(!b.trader_menu_active());
    assert!(b.trade_session.inputs.iter().all(Option::is_none));
    assert_eq!(b.survival.inventory.count_item(ITEM_EMERALD),1);
    // A fresh non-room visitor keeps the prior direct feedback semantics.
    let mut legacy=crate::aldeia_zumbi::Estado::default();assert!(legacy.chegar(pos,TRADER_SEED));
    let v=legacy.visita.as_ref().unwrap();
    assert_eq!(v.estado_compra(&b.survival.inventory,&b.items),CompraEstado::SemSaldo);
    assert!(!b.audio.drain_test_events().contains(&Sound::WanderingTraderYes));
    println!("G42_TRADER_MENU_AUDIO_APP_OK cursor=1 shift_batch=1 q=1 blocked_and_selection_silent=1 expiry_silent=1 native_reopens=2");
    println!("G42_TRADER_MENU_APP_OK missing_markers_refused=1 real_hud=1 selection_no_debit=1 cursor_blocked=1 cursor_paid=1 shift_full_refused=1 shift_paid=4 no_fallback=1 q_paid=1 native_reopens=2 expiry_refund=1 emerald_remaining=1");
}

}
#[cfg(feature="qa-trader-native-menu")]
pub(super)use active::Identity;
