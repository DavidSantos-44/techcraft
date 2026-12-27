use super::*;
use crate::{stonecutter_core::{Catalog,Station},hud::stonecutter_qa as ui,item::click_stack_slot,storage};
pub(super) struct Session {pub station:Station,catalog:Catalog,pub scroll:ui::Scroll,#[cfg(feature="qa-stonecutter-native")]pub owner:Option<(IVec3,Dimension)>}
impl Session{
    fn total(&self)->usize{self.catalog.for_input(self.station.input).count()}
}
impl App{
    pub(super) fn stonecutter_qa_open(&self)->bool{self.ui_open&&self.stonecutter_qa.is_some()}
    /// Private test-only entry, no game world block registration.
    fn open_stonecutter_qa(&mut self,catalog:Catalog)->bool{
        if catalog.is_empty()||self.screen!=ShellScreen::Playing||self.shulker_session.is_some(){return false;}
        self.open_ui(2,2);
        self.stonecutter_qa=Some(Session{station:Station::default(),catalog,scroll:Default::default(),#[cfg(feature="qa-stonecutter-native")]owner:None});true
    }
    fn stonecutter_qa_layout(&self)->ui::Layout{
        let (w,h)=self.gfx.as_ref().map_or((1280,720),|g|(g.config.width,g.config.height));ui::layout(w,h)
    }
    pub(super) fn stonecutter_qa_scroll(&mut self,lines:i32){
        if let Some(s)=self.stonecutter_qa.as_mut(){let total=s.total();s.scroll.lines(lines,total);}
    }
    pub(super) fn stonecutter_qa_drag(&mut self){
        let layout=self.stonecutter_qa_layout();let f=layout.scroll_fraction(self.mouse_ndc.1);
        if let Some(s)=self.stonecutter_qa.as_mut().filter(|s|s.scroll.drag){let total=s.total();s.scroll.fraction(f,total);}
    }
    pub(super) fn stonecutter_qa_click(&mut self,right:bool){
        #[cfg(feature="qa-stonecutter-native")]
        if self.native_stonecutter_session_invalid()||self.stonecutter_qa.as_ref().is_some_and(|s|s.owner.is_some())&&!self.ordinary_stonecutter_scope(){self.close_ui();return;}
        let layout=self.stonecutter_qa_layout();let Some(hit)=layout.hit(self.mouse_ndc)else{return;};
        let shift=ui_shift_pressed(self.mod_keys())&&self.cursor_stack.is_none();
        let Some(s)=self.stonecutter_qa.as_mut()else{return;};
        let before=s.station.input.map(|x|x.item);
        match hit{
            ui::Hit::Recipe(i) if !right=>{
                let Some(row)=s.catalog.for_input(s.station.input).nth(s.scroll.index(s.total())+i)else{return;};
                s.station.choose(&s.catalog,row);
            }
            ui::Hit::Scroll if !right=>{let total=s.total();s.scroll.drag=ui::Scroll::max(total)>0;s.scroll.fraction(layout.scroll_fraction(self.mouse_ndc.1),total);}
            ui::Hit::Output if shift=>{s.station.shift_to_inventory(&s.catalog,&self.items,&mut self.survival.inventory);}
            ui::Hit::Output if !right=>{s.station.take_cursor(&s.catalog,&self.items,&mut self.cursor_stack);}
            ui::Hit::Input if shift=>{
                let mut slot=[s.station.input];storage::shift_transfer(&mut slot,0,&mut self.survival.inventory.slots,&self.items);s.station.input=slot[0];
            }
            ui::Hit::Input=>{
                // The slot may hold arbitrary plain/named items, but only
                // exact supported ingredients can select/materialize output.
                // Reject unique carriers conservatively, never lose identity.
                if self.cursor_stack.is_some_and(|x|x.shulker_box.is_some()||x.hive_payload.is_some()||x.fish_bucket_health.is_some()||x.trim.is_some()){return;}
                self.cursor_stack=click_stack_slot(&mut s.station.input,self.cursor_stack.take(),right,&self.items);
            }
            ui::Hit::Inventory(i) if shift=>{
                if self.survival.inventory.slots[i].is_some_and(|x|s.catalog.for_input(Some(x)).next().is_some()){
                    let mut slot=[s.station.input];storage::shift_transfer(&mut self.survival.inventory.slots,i,&mut slot,&self.items);s.station.input=slot[0];
                }
            }
            ui::Hit::Inventory(i)=>{self.cursor_stack=self.survival.inventory.click_slot(i,self.cursor_stack.take(),right,&self.items);}
            _=>{}
        }
        if before!=s.station.input.map(|x|x.item){s.station.reset_selection();s.scroll=Default::default();}
    }
    pub(super) fn stonecutter_qa_vertices(&self)->Vec<HudVertex>{self.stonecutter_qa_vertices_with_pack(crate::texpack::global())}
    fn stonecutter_qa_vertices_with_pack(&self,pack:Option<&crate::texpack::TexturePack>)->Vec<HudVertex>{
        let Some(s)=self.stonecutter_qa.as_ref()else{return vec![];};
        let layout=self.stonecutter_qa_layout();let total=s.total();
        let list:Vec<_>=s.catalog.for_input(s.station.input).skip(s.scroll.index(total)).take(ui::VISIBLE)
            .map(|r|(self.slot_view(Some(r.stack(&self.items))),s.station.selected()==Some(r))).collect();
        ui::vertices(self.aspect(),&layout,&self.survival.inventory.slots.map(|v|self.slot_view(v)),
            self.slot_view(s.station.input),self.slot_view(s.station.preview(&s.catalog,&self.items)),&list,total,s.scroll,
            self.cursor_stack.map(|x|self.slot_view(Some(x))),self.mouse_ndc,pack)
    }
}

#[test]
fn stonecutter_ui_real_app_local_click_shift_and_save(){
    use crate::item::{ITEM_PURPUR_BLOCK,ITEM_PURPUR_SLAB,ITEM_STONE,ITEM_PURPUR_STAIRS};
    let root=std::env::temp_dir().join(format!("tc-stonecutter-app-{}",std::process::id()));
    struct Clean(std::path::PathBuf);impl Drop for Clean{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    std::fs::create_dir(&root).unwrap();let _clean=Clean(root.clone());
    let data_path=root.join("data/minecraft/recipe");std::fs::create_dir_all(&data_path).unwrap();
    let mut source=Vec::new();
    for (name,target,count) in [("a","purpur_slab",2),("b","purpur_stairs",1),("c","purpur_pillar",1)]{
        let path=data_path.join(format!("{name}.json"));
        let json=if count==1{format!(r#"{{"type":"minecraft:stonecutting","ingredient":{{"item":"minecraft:purpur_block"}},"result":{{"id":"minecraft:{target}"}}}}"#)}
            else{format!(r#"{{"type":"minecraft:stonecutting","ingredient":{{"item":"minecraft:purpur_block"}},"result":{{"id":"minecraft:{target}","count":{count}}}}}"#)};
        std::fs::write(&path,json.as_bytes()).unwrap();source.push((path,json.into_bytes()));
    }
    let art_path=root.join("assets/minecraft/textures/gui/container/stonecutter.png");std::fs::create_dir_all(art_path.parent().unwrap()).unwrap();
    // Synthetic one-color panel, generated in QA, not Mojang art.
    let panel=STONECUTTER_SYNTHETIC_PANEL;
    std::fs::write(&art_path,panel).unwrap();
    let pack=crate::texpack::load_from_path(&root).unwrap();assert!(pack.hud().stonecutter_panel.is_some());
    let data=crate::vanilla_data::load_from_path(&root).unwrap();let catalog=data.stonecutting;
    let mut a=App::build(AudioEngine::silent_for_test);let seed=28700;
    a.world=World::new(seed);a.base_seed=seed;a.eco=None;a.screen=ShellScreen::Playing;a.survival.mode=GameMode::Survival;
    let empty=Catalog::default();assert!(!a.open_stonecutter_qa(empty));assert!(!a.stonecutter_qa_open());
    a.survival.mode=GameMode::Creative;assert!(a.open_stonecutter_qa(catalog.clone()));assert!(!a.creative_inventory_open());a.survival.mode=GameMode::Survival;
    let l=a.stonecutter_qa_layout();let point=|r:crate::hud::Rect|((r.0+r.2)/2.,(r.1+r.3)/2.);
    let click=|a:&mut App,r:crate::hud::Rect,right:bool|{a.mouse_ndc=point(r);a.ui_click(right);};
    a.survival.inventory.slots[0]=Some(ItemStack::new(&a.items,ITEM_PURPUR_BLOCK,5));
    click(&mut a,l.inventory[0],false);assert_eq!(a.cursor_stack.unwrap().count,5);
    click(&mut a,l.input,false);assert!(a.cursor_stack.is_none());
    let s=a.stonecutter_qa.as_ref().unwrap();assert_eq!(s.total(),3);assert!(s.station.preview(&s.catalog,&a.items).is_none());
    let slab_index=s.catalog.for_input(s.station.input).position(|r|r.stack(&a.items).item==ITEM_PURPUR_SLAB).unwrap();
    let stair_index=s.catalog.for_input(s.station.input).position(|r|r.stack(&a.items).item==ITEM_PURPUR_STAIRS).unwrap();
    click(&mut a,l.recipes[slab_index],false);let s=a.stonecutter_qa.as_ref().unwrap();assert_eq!(s.station.input.unwrap().count,5);
    assert_eq!(s.station.preview(&s.catalog,&a.items).unwrap().count,2);
    let vertices=a.stonecutter_qa_vertices_with_pack(Some(&pack));assert!(!vertices.is_empty());
    assert!(vertices.iter().all(|v|v.position.iter().all(|f|f.is_finite())));
    click(&mut a,l.output,false);assert_eq!(a.cursor_stack.unwrap().count,2);assert_eq!(a.stonecutter_qa.as_ref().unwrap().station.input.unwrap().count,4);
    click(&mut a,l.recipes[stair_index],false);click(&mut a,l.output,false);assert_eq!(a.cursor_stack.unwrap().count,2);
    click(&mut a,l.inventory[1],false);assert!(a.cursor_stack.is_none());assert_eq!(a.survival.inventory.count_item(ITEM_PURPUR_SLAB),2);
    click(&mut a,l.recipes[slab_index],false);
    a.keys.insert(KeyCode::ShiftLeft);click(&mut a,l.output,false);a.keys.remove(&KeyCode::ShiftLeft);
    assert_eq!(a.survival.inventory.count_item(ITEM_PURPUR_SLAB),10);assert!(a.stonecutter_qa.as_ref().unwrap().station.input.is_none());
    a.scroll_wheel(MouseScrollDelta::LineDelta(0.,-20.));assert_eq!(a.stonecutter_qa.as_ref().unwrap().scroll.index(3),0);
    assert!(a.close_ui_key(KeyCode::KeyE));assert!(!a.stonecutter_qa_open());
    // Reopen, shift input, test full inventory/partial output and save
    // while input is still borrowed by the menu. Actual save closes it.
    a.survival.inventory.slots.fill(Some(ItemStack::new(&a.items,ITEM_STONE,64)));
    a.survival.inventory.slots[0]=Some(ItemStack::new(&a.items,ITEM_PURPUR_BLOCK,2));
    a.survival.inventory.slots[1]=Some(ItemStack::new(&a.items,ITEM_PURPUR_SLAB,63));
    assert!(a.open_stonecutter_qa(catalog));a.keys.insert(KeyCode::ShiftLeft);click(&mut a,l.inventory[0],false);a.keys.clear();
    assert_eq!(a.stonecutter_qa.as_ref().unwrap().station.input.unwrap().count,2);
    // Fill the now empty slot; exactly one output could fit, not a pair.
    a.survival.inventory.slots[0]=Some(ItemStack::new(&a.items,ITEM_STONE,64));
    click(&mut a,l.recipes[slab_index],false);a.keys.insert(KeyCode::ShiftLeft);click(&mut a,l.output,false);a.keys.clear();
    assert_eq!(a.stonecutter_qa.as_ref().unwrap().station.input.unwrap().count,2);assert_eq!(a.survival.inventory.count_item(ITEM_PURPUR_SLAB),63);
    let dir=root.join("world");std::fs::create_dir(&dir).unwrap();let path=dir.join("mundo.dvxl");
    let entry=WorldEntry{name:"QA".into(),slug:"qa-stonecutter".into(),dir:dir.clone(),save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None};
    a.current_world=Some(entry.clone());assert!(a.save_game(),"{}",a.error_message);
    assert!(!a.stonecutter_qa_open());assert_eq!(a.drops.iter().filter(|d|d.stack.item==ITEM_PURPUR_BLOCK).map(|d|d.stack.count as u32).sum::<u32>(),2);
    let v=save::save_version_of(&std::fs::read(&path).unwrap()).unwrap();assert_ne!(v,118);
    for _ in 0..2{
        a.load_save_in_preview_scope(&path,None).unwrap();a.current_world=Some(entry.clone());a.eco=None;
        assert_eq!(a.survival.inventory.count_item(ITEM_PURPUR_SLAB),63);
        assert_eq!(a.drops.iter().filter(|d|d.stack.item==ITEM_PURPUR_BLOCK).map(|d|d.stack.count as u32).sum::<u32>(),2);
        assert!(!a.stonecutter_qa_open());
    }
    for (p,b) in source{assert_eq!(std::fs::read(p).unwrap(),b);}assert_eq!(std::fs::read(art_path).unwrap(),panel);
    println!("STONECUTTER_APP_OK local_recipes=3 select_no_debit=1 cursor=2 shift=8 partial_refused=1 close_drop=2 reopens=2 source_unchanged=4 no_v118=1 panel_synthetic=1");
}

#[cfg(test)]
const STONECUTTER_SYNTHETIC_PANEL:[u8;1012]=[137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 1, 0, 0, 0, 1, 0, 8, 6, 0, 0, 0, 92, 114, 168, 102, 0, 0, 3, 187, 73, 68, 65, 84, 120, 156, 237, 206, 33, 1, 192, 64, 16, 4, 177, 245, 175, 234, 156, 245, 101, 12, 104, 64, 120, 118, 119, 31, 240, 79, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 121, 138, 171, 48, 178, 61, 95, 13, 250, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130];

#[cfg(all(feature="qa-stonecutter-station",any(test,feature="qa-stonecutter-runtime")))]
impl App {
    pub(super) fn use_stonecutter_station_qa(&mut self,hit:Option<crate::raycast::RayHit>,click:bool)->bool{
        use crate::stonecutter_station_qa as qa;
        let station_held=self.held_stack().is_some_and(|s|s.item==qa::ITEM);
        let station_hit=hit.is_some_and(|h|qa::reserved(h.id));
        if !station_held&&!station_hit{return false;}
        if !click||!self.current_world.as_ref().is_some_and(|e|qa::matches(&e.save_path))||!qa::valid_world(&self.world){return true;}
        let Some(catalog)=qa::catalog()else{return true;};
        let Some(h)=hit else{return true;};
        if station_held&&h.id==crate::block::CRAFTING_TABLE&&!sneak_pressed(self.mod_keys()){return false;}
        if station_hit&&!sneak_pressed(self.mod_keys()) {let _=self.open_stonecutter_qa(catalog);return true;}
        if !station_held||!self.held_stack().is_some_and(qa::plain){return true;}
        let p=h.place_pos();let Some(id)=qa::placement(self.player.yaw)else{return true;};
        if !qa::allowed(p)||!self.world.is_resident(p)||!self.world.get_block(p).is_air(){return true;}
        let a=qa::shape_at(id,p).unwrap();
        if a.intersects(self.player.aabb())||self.mobs.iter().any(|m|m.health>0.&&m.aabb().intersects(a)){return true;}
        self.world.set_block(p,id);
        if self.world.get_block(p)==id {
            if self.survival.mode==GameMode::Survival{self.survival.inventory.consume_from(self.survival.inventory.selected,1);}
            self.queue_affected(p);self.redstone.notify(p);self.fluids.notify(p);
        }
        true
    }
}

#[cfg(all(feature="qa-stonecutter-station",any(test,feature="qa-stonecutter-runtime")))]
#[test]
fn stonecutter_station_real_placement_collision_ui_private_reopen(){
    use crate::stonecutter_station_qa as qa;
    use crate::{chunk::{Chunk,ChunkPos},block::{STONE,AIR},item::{ITEM_PURPUR_BLOCK,ITEM_PURPUR_SLAB,ITEM_IRON_INGOT,ITEM_STONE,ITEM_WOODEN_PICKAXE}};
    let root=std::env::temp_dir().join(format!("tc-stonecutter-physical-{}",std::process::id()));
    struct Clean(std::path::PathBuf);impl Drop for Clean{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    std::fs::create_dir(&root).unwrap();let _clean=Clean(root.clone());
    let write=|name:&str,bytes:&[u8]|{let p=root.join(name);std::fs::create_dir_all(p.parent().unwrap()).unwrap();std::fs::write(&p,bytes).unwrap();};
    write("STONECUTTER-QA.txt",qa::MARKER.as_bytes());
    write("data/minecraft/recipe/stonecutter.json",br#"{"type":"minecraft:crafting_shaped","pattern":[" I ","SSS"],"key":{"I":{"item":"minecraft:iron_ingot"},"S":{"item":"minecraft:stone"}},"result":{"id":"minecraft:stonecutter","count":1}}"#);
    write("data/minecraft/recipe/qa_slab.json",br#"{"type":"minecraft:stonecutting","ingredient":{"item":"minecraft:purpur_block"},"result":{"id":"minecraft:purpur_slab","count":2}}"#);
    write("data/minecraft/loot_table/blocks/stonecutter.json",br#"{"type":"minecraft:block","pools":[{"bonus_rolls":0,"rolls":1,"conditions":[{"condition":"minecraft:survives_explosion"}],"entries":[{"type":"minecraft:item","name":"minecraft:stonecutter"}]}],"random_sequence":"minecraft:blocks/stonecutter"}"#);
    write("data/minecraft/tags/block/mineable/pickaxe.json",br#"{"values":["minecraft:stonecutter"]}"#);
    for tag in ["mineable/axe","mineable/hoe","mineable/shovel","needs_stone_tool","needs_iron_tool","needs_diamond_tool"]{write(&format!("data/minecraft/tags/block/{tag}.json"),br#"{"values":[]}"#);}
    write("assets/minecraft/textures/gui/container/stonecutter.png",&STONECUTTER_SYNTHETIC_PANEL);
    for (_,name) in qa::TILES {write(&format!("assets/minecraft/textures/{name}.png"),&STONECUTTER_SYNTHETIC_PANEL);}
    // Deliberately synthetic asymmetric test model, not original art or proof of appearance.
    write("assets/minecraft/blockstates/stonecutter.json",br#"{"variants":{"facing=north":{"model":"minecraft:block/stonecutter"},"facing=east":{"model":"minecraft:block/stonecutter","y":90},"facing=south":{"model":"minecraft:block/stonecutter","y":180},"facing=west":{"model":"minecraft:block/stonecutter","y":270}}}"#);
    write("assets/minecraft/models/block/stonecutter.json",br##"{"textures":{"top":"minecraft:block/stonecutter_top","side":"minecraft:block/stonecutter_side","bottom":"minecraft:block/stonecutter_bottom","saw":"minecraft:block/stonecutter_saw"},"elements":[{"from":[0,0,0],"to":[16,9,16],"faces":{"up":{"texture":"#top"},"down":{"texture":"#bottom"},"north":{"texture":"#side"},"south":{"texture":"#side"},"west":{"texture":"#side"},"east":{"texture":"#side"}}},{"from":[2,9,4],"to":[6,12,12],"faces":{"east":{"texture":"#saw"},"west":{"texture":"#saw"}}}]}"##);
    let world_dir=root.join("world");std::fs::create_dir(&world_dir).unwrap();let path=world_dir.join("mundo.dvxl");
    let prefix=crate::texture::generate_atlas();
    assert!(crate::block::BlockRegistry::new().get(crate::block::BlockId(3700)).name==crate::block::BlockRegistry::new().get(AIR).name);
    assert!(qa::Scope::enter(&root.join("missing")).is_err());
    let missing=root.join("assets/minecraft/textures/block/stonecutter_saw.png");
    std::fs::remove_file(&missing).unwrap();assert!(qa::Scope::enter(&root).is_err());assert!(!qa::active());
    write("assets/minecraft/textures/block/stonecutter_saw.png",&STONECUTTER_SYNTHETIC_PANEL);
    let scope=qa::Scope::enter(&root).unwrap();
    let expanded=crate::texture::generate_atlas();assert_eq!(&expanded[..prefix.len()],prefix.as_slice());
    assert_eq!(expanded.len()-prefix.len(),(4u32.saturating_sub(crate::texture::qa_atlas_extra())*crate::texture::TILE_SIZE*crate::texture::TILE_SIZE*4)as usize);
    let mut a=App::build(AudioEngine::silent_for_test);
    a.world=World::new(qa::SEED);a.base_seed=qa::SEED;a.eco=None;a.screen=ShellScreen::Playing;a.survival.mode=GameMode::Survival;
    a.world.insert_chunk(Chunk::new(ChunkPos::new(0,0)));
    let entry=WorldEntry{name:"Stonecutter QA".into(),slug:"qa-stonecutter-physical".into(),dir:world_dir.clone(),save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None};
    a.current_world=Some(entry.clone());
    for p in qa::positions(){a.world.set_block(IVec3::new(p.x,p.y-1,p.z),STONE);}
    assert!(a.save_game(),"{}",a.error_message);let baseline=std::fs::read(&path).unwrap();assert!(!baseline.starts_with(b"STC1"));
    // Real crafting grid + shift-output: five complete iron+3 stone recipes.
    a.open_ui(3,3);a.craft_grid.cells[1]=Some(ItemStack::new(&a.items,ITEM_IRON_INGOT,5));
    for i in 3..6{a.craft_grid.cells[i]=Some(ItemStack::new(&a.items,ITEM_STONE,5));}
    let (x0,y0,x1,y1)=inventory_layout(16./9.,3,3).output;a.mouse_ndc=((x0+x1)/2.,(y0+y1)/2.);
    a.keys.insert(KeyCode::ShiftLeft);a.ui_click(false);a.keys.clear();
    assert!(a.craft_grid.cells.iter().all(Option::is_none));assert_eq!(a.survival.inventory.count_item(qa::ITEM),5);
    a.close_ui();a.survival.inventory.selected=0;
    a.player.pos=Vec3::new(2.5,90.,6.5);a.player.yaw=0.;a.player.pitch=0.;
    a.drop_selected(false);assert_eq!(a.survival.inventory.count_item(qa::ITEM),4);
    let ground=a.drops.iter().find(|d|d.stack.item==qa::ITEM).unwrap().clone();
    assert_eq!(ground.stack.count,1);
    assert!(a.save_game(),"{}",a.error_message);
    let only_carriers=std::fs::read(&path).unwrap();assert!(only_carriers.starts_with(b"STC1"));
    assert!(save::game_from_bytes(&only_carriers[8..only_carriers.len()-4]).is_err(),"raw Item3700 refused");
    for _ in 0..2{
        a.load_save_in_preview_scope(&path,None).unwrap();a.current_world=Some(entry.clone());a.eco=None;
        assert_eq!(a.survival.inventory.count_item(qa::ITEM),4);assert_eq!(qa::block_count(&a.world),0);
        let d=a.drops.iter().find(|d|d.stack.item==qa::ITEM).unwrap();assert_eq!(d.stack,ground.stack);assert_eq!(d.pos,ground.pos);assert_eq!(d.vel,ground.vel);assert_eq!(d.pickup_delay,ground.pickup_delay);
    }
    // Named/custom piles and additional carriers are still fail-closed.
    let prior=a.survival.inventory.slots[0].unwrap();
    a.survival.inventory.slots[0]=Some(ItemStack{name:crate::item::ItemName::new("QA nome"),..prior});
    assert!(!a.save_game());assert_eq!(std::fs::read(&path).unwrap(),only_carriers);
    a.survival.inventory.slots[0]=Some(prior);a.screen=ShellScreen::Playing;
    let chest=IVec3::new(14,90,6);a.world.set_block(chest,crate::block::CHEST);
    let mut storage=crate::storage::ChestState::default();storage.slots[0]=Some(ItemStack::new(&a.items,qa::ITEM,1));a.chests.insert(chest,storage);
    assert!(!a.save_game());assert_eq!(std::fs::read(&path).unwrap(),only_carriers);
    a.chests.remove(&chest);a.world.set_block(chest,AIR);a.screen=ShellScreen::Playing;
    for (p,(yaw,expected)) in qa::positions().into_iter().zip([(0.,3701),(90.,3702),(180.,3700),(-90.,3703)]){
        a.player.pos=Vec3::new(p.x as f32+0.5,p.y as f32+2.,p.z as f32+0.5);a.player.yaw=f32::to_radians(yaw);a.player.pitch=-std::f32::consts::FRAC_PI_2;
        a.use_right(true);
        assert_eq!(a.world.get_block(p),crate::block::BlockId(expected));
        let boxes=a.world.collision_boxes(p);assert_eq!(boxes.len(),1);assert_eq!(boxes[0].max.y,p.y as f32+9./16.);
        let hit=crate::raycast::raycast(&a.world,Vec3::new(p.x as f32+0.5,p.y as f32+2.,p.z as f32+0.5),Vec3::new(0.,-1.,0.),4.).unwrap();
        assert_eq!(hit.id,crate::block::BlockId(expected));assert!((hit.distance-(2.-9./16.)).abs()<1e-4);
        let skip=crate::raycast::raycast(&a.world,Vec3::new(p.x as f32-0.1,p.y as f32+0.75,p.z as f32+0.1),Vec3::new(1.,0.,0.),1.2);
        assert!(skip.is_none(),"blade must not collide or be selected");
    }
    assert!(a.survival.inventory.slots[0].is_none());
    a.use_right(true);assert!(a.stonecutter_qa_open(),"right-click actual station");
    let l=a.stonecutter_qa_layout();
    a.survival.inventory.slots[0]=Some(ItemStack::new(&a.items,ITEM_PURPUR_BLOCK,2));
    let click=|a:&mut App,r:crate::hud::Rect|{a.mouse_ndc=((r.0+r.2)/2.,(r.1+r.3)/2.);a.ui_click(false);};
    click(&mut a,l.inventory[0]);click(&mut a,l.input);click(&mut a,l.recipes[0]);click(&mut a,l.output);click(&mut a,l.inventory[1]);
    assert_eq!(a.survival.inventory.count_item(ITEM_PURPUR_SLAB),2);
    assert!(a.save_game(),"{}",a.error_message);
    let bytes=std::fs::read(&path).unwrap();assert!(bytes.starts_with(b"STC1"));assert_eq!(std::fs::read(path.with_extension("before-stc")).unwrap(),baseline);
    assert!(save::game_from_bytes(&bytes).is_err());
    assert!(save::game_from_bytes(&bytes[8..bytes.len()-4]).is_err(),"stripped claim must fail even while station scope registered");
    for _ in 0..2{
        a.load_save_in_preview_scope(&path,None).unwrap();a.current_world=Some(entry.clone());a.eco=None;
        assert_eq!(qa::block_count(&a.world),4);
        for(p,expected)in qa::positions().into_iter().zip([3701,3702,3700,3703]){assert_eq!(a.world.get_block(p),crate::block::BlockId(expected));}
        assert_eq!(a.survival.inventory.count_item(ITEM_PURPUR_SLAB),2);assert_eq!(a.survival.inventory.count_item(ITEM_PURPUR_BLOCK),1);
        assert_eq!(a.drops.iter().filter(|d|d.stack.item==qa::ITEM).map(|d|u32::from(d.stack.count)).sum::<u32>(),1);
        assert!(a.save_game(),"{}",a.error_message);
    }
    // Real mining path: Java evidence 3.5 hardness, any pickaxe,
    // no extra Fortune/Silk output; existing mining solver/tool wear.
    let p=qa::positions()[0];a.player.pos=Vec3::new(p.x as f32+0.5,p.y as f32+2.,p.z as f32+0.5);a.player.pitch=-std::f32::consts::FRAC_PI_2;
    a.survival.inventory.selected=2;a.survival.inventory.slots[2]=Some(ItemStack::new(&a.items,ITEM_WOODEN_PICKAXE,1));
    let wear=a.survival.inventory.slots[2].unwrap().durability.unwrap();
    a.grabbed=true;a.mouse_left=true;
    for _ in 0..100{a.break_tick(0.05);if a.world.get_block(p).is_air(){break;}}
    a.mouse_left=false;assert!(a.world.get_block(p).is_air());assert_eq!(a.survival.inventory.slots[2].unwrap().durability,Some(wear-1));
    let count_drops=|a:&App|a.drops.iter().filter(|d|d.stack.item==qa::ITEM).map(|d|u32::from(d.stack.count)).sum::<u32>();
    assert_eq!(count_drops(&a),2,"one prior tossed item + exactly one recovered block");
    // Wrong tool breaks without output (Java requires correct tool).
    let p=qa::positions()[1];a.player.pos=Vec3::new(p.x as f32+0.5,p.y as f32+2.,p.z as f32+0.5);a.survival.inventory.selected=3;
    assert!(a.held_stack().is_none());a.mouse_left=true;
    for _ in 0..190{a.break_tick(0.1);if a.world.get_block(p).is_air(){break;}}
    a.mouse_left=false;assert!(a.world.get_block(p).is_air());assert_eq!(count_drops(&a),2);
    // Creative mining must not materialize a dropped item.
    let p=qa::positions()[2];a.player.pos=Vec3::new(p.x as f32+0.5,p.y as f32+2.,p.z as f32+0.5);a.survival.mode=GameMode::Creative;
    a.mouse_left=true;a.break_tick(0.05);a.mouse_left=false;assert!(a.world.get_block(p).is_air());assert_eq!(count_drops(&a),2);a.survival.mode=GameMode::Survival;
    assert!(a.save_game(),"{}",a.error_message);
    for _ in 0..2{a.load_save_in_preview_scope(&path,None).unwrap();a.current_world=Some(entry.clone());a.eco=None;assert_eq!(qa::block_count(&a.world),1);assert_eq!(count_drops(&a),2);}
    // Actual common dropped-item subsystem: let the pickup delay elapse,
    // stay near each item while its normal velocity/age advance.
    for _ in 0..80{
        let Some(d)=a.drops.iter().find(|d|d.stack.item==qa::ITEM)else{break;};
        let near=d.pos-Vec3::new(0.,0.9,0.);
        crate::drops::update_drops(&mut a.drops,&a.world,near,&mut a.survival.inventory,&a.items,0.05);
    }
    assert_eq!(count_drops(&a),0);assert_eq!(a.survival.inventory.count_item(qa::ITEM),2);
    assert!(a.save_game(),"{}",a.error_message);
    a.load_save_in_preview_scope(&path,None).unwrap();a.current_world=Some(entry.clone());a.eco=None;
    assert_eq!(a.survival.inventory.count_item(qa::ITEM),2);assert_eq!(count_drops(&a),0);
    let mut corrupt=std::fs::read(&path).unwrap();corrupt[12]^=1;std::fs::write(&path,&corrupt).unwrap();assert!(a.load_save_in_preview_scope(&path,None).is_err());
    std::fs::write(&path,&bytes).unwrap();
    std::fs::remove_file(root.join("STONECUTTER-QA.txt")).unwrap();assert!(a.load_save_in_preview_scope(&path,None).is_err());
    drop(a);drop(scope);assert!(!qa::active());
    assert_eq!(crate::texture::generate_atlas(),prefix);assert!(crate::item::ItemRegistry::new().get(qa::ITEM).is_none());
    println!("STONECUTTER_CARRIERS_APP_OK places=4 collision=9/16 ray=4 blade=0 local_models=4 local_tiles=4 survival_debits=4 ui=2 reopens=2 stripped_refused=1 corrupt_refused=1 unsigned_refused=1 item_craft=5 item_inventory_reopens=2 item_ground_reopens=2 named_refused=1 chest_refused=1 wood_pick_drop=1 wrong_tool_drop=0 creative_drop=0 recovered_pickup=2 recovery_reopens=3 legacy_backup=1 atlas_prefix=1 normal_off=1 synthetic=1");
}

#[cfg(feature="qa-stonecutter-runtime")]
pub fn stonecutter_process_proof()->Result<(),String>{
    use crate::stonecutter_station_qa as qa;
    use crate::item::{ITEM_IRON_INGOT,ITEM_STONE,ITEM_WOODEN_PICKAXE,ITEM_STONE_BRICKS};
    if !qa::runtime_active(){return Err("runtime off".into());}
    if !crate::launch_root::stonecutter_process_proof_allowed(){return Err("Dedicated disposable C process proof marker required".into());}
    let (root,_) = crate::launch_root::authenticated_stonecutter_scope().ok_or("auth missing")?;
    let dir=root.join("mundos/qa-cortador-pedra");let path=dir.join("mundo.dvxl");
    let entry=WorldEntry{name:"QA Cortador Pedra".into(),slug:"qa-cortador-pedra".into(),dir:dir.clone(),save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None};
    let mut app=App::build(AudioEngine::silent_for_test);
    app.current_world=Some(entry.clone());app.load_save_from(&path)?;
    app.current_world=Some(entry.clone());app.eco=None;app.screen=ShellScreen::Playing;app.grabbed=true;
    assert_eq!(app.survival.inventory.count_item(ITEM_IRON_INGOT),8);
    assert_eq!(app.survival.inventory.count_item(ITEM_STONE),24);
    assert!(qa::room_valid(&app.world));assert!(app.recipes.iter().any(|r|r.output==qa::ITEM));
    // Ordinary item placement, including sneak-click at the table,
    // must not mutate the signed room or consume the held stack.
    app.survival.inventory.selected=1;app.player.pos=Vec3::new(2.5,92.,6.5);app.player.pitch=-std::f32::consts::FRAC_PI_2;
    app.use_right(true);assert!(app.world.get_block(qa::positions()[0]).is_air());
    app.player.pos=Vec3::new(3.5,92.,3.5);app.keys.insert(KeyCode::ControlLeft);app.use_right(true);app.keys.clear();
    assert!(qa::room_valid(&app.world));assert_eq!(app.survival.inventory.count_item(ITEM_STONE),24);assert!(!app.ui_open);
    // Actual right-click crafting table, real cursor clicks, no fixture
    // insertion of Item3700 or ingredients into the crafting grid.
    app.player.pos=Vec3::new(3.5,92.,3.5);app.player.pitch=-std::f32::consts::FRAC_PI_2;app.player.yaw=0.;
    app.use_right(true);assert!(app.ui_open);assert_eq!(app.craft_grid.width,3);
    let layout=app.personal_inventory_base_layout();
    let click=|a:&mut App,r:crate::hud::Rect,right:bool|{a.mouse_ndc=((r.0+r.2)/2.,(r.1+r.3)/2.);a.ui_click(right);};
    click(&mut app,layout.inventory[0],false);click(&mut app,layout.craft[1],true);click(&mut app,layout.inventory[0],false);
    click(&mut app,layout.inventory[1],false);for n in 3..6{click(&mut app,layout.craft[n],true);}click(&mut app,layout.inventory[1],false);
    click(&mut app,layout.output,false);assert!(app.cursor_stack.is_some_and(|s|s.item==qa::ITEM&&s.count==1));
    app.personal_equipment_click(None,false);assert!(app.cursor_stack.is_some_and(|s|s.item==qa::ITEM));assert!(app.survival.offhand().is_none());
    click(&mut app,layout.inventory[4],false);app.close_ui();assert_eq!(app.survival.inventory.count_item(qa::ITEM),1);
    assert_eq!(app.survival.inventory.count_item(ITEM_IRON_INGOT),7);assert_eq!(app.survival.inventory.count_item(ITEM_STONE),21);
    app.survival.inventory.selected=4;app.swap_secondary();assert!(app.survival.offhand().is_none());assert_eq!(app.survival.inventory.count_item(qa::ITEM),1);
    app.toggle_mode();assert_eq!(app.survival.mode,GameMode::Survival);
    app.create_world();assert_eq!(app.screen,ShellScreen::Error);assert_eq!(app.error_title,"CRIAÇÃO BLOQUEADA");app.screen=ShellScreen::Playing;app.grabbed=true;
    assert!(app.load_save_from(&root.join("foreign/mundo.dvxl")).is_err());
    let p=qa::positions()[0];app.player.pos=Vec3::new(p.x as f32+0.5,p.y as f32+2.,p.z as f32+0.5);app.player.pitch=-std::f32::consts::FRAC_PI_2;app.player.yaw=0.;
    app.use_right(true);assert!(qa::reserved(app.world.get_block(p)));assert_eq!(app.survival.inventory.count_item(qa::ITEM),0);
    app.use_right(true);assert!(app.stonecutter_qa_open());
    let cut=app.stonecutter_qa_layout();
    click(&mut app,cut.inventory[1],false);click(&mut app,cut.input,true);click(&mut app,cut.inventory[1],false);
    let menu=app.stonecutter_qa.as_ref().unwrap();assert_eq!(menu.station.input.unwrap().count,1);
    let idx=menu.catalog.for_input(menu.station.input).position(|r|r.stack(&app.items).item==ITEM_STONE_BRICKS).unwrap();
    click(&mut app,cut.recipes[idx],false);assert_eq!(app.stonecutter_qa.as_ref().unwrap().station.input.unwrap().count,1);
    click(&mut app,cut.output,false);click(&mut app,cut.inventory[5],false);app.close_ui();
    assert_eq!(app.survival.inventory.count_item(ITEM_STONE),20);assert_eq!(app.survival.inventory.count_item(ITEM_STONE_BRICKS),1);
    // Actual common App ticks while the scoped process is live; room
    // and station remain exact even with streaming workers running.
    app.screen=ShellScreen::Playing;app.grabbed=true;
    for _ in 0..20{app.update(0.05);}
    assert!(qa::room_valid(&app.world));assert!(qa::reserved(app.world.get_block(p)));
    assert_eq!(app.survival.inventory.count_item(ITEM_STONE_BRICKS),1);
    assert!(app.save_game(),"{}",app.error_message);
    app.load_save_from(&path)?;app.current_world=Some(entry.clone());app.eco=None;
    assert!(qa::reserved(app.world.get_block(p)));assert_eq!(app.survival.inventory.count_item(ITEM_STONE_BRICKS),1);
    app.survival.inventory.selected=2;assert!(app.held_stack().is_some_and(|s|s.item==ITEM_WOODEN_PICKAXE));let durability=app.held_stack().unwrap().durability.unwrap();
    app.player.pos=Vec3::new(p.x as f32+0.5,p.y as f32+2.,p.z as f32+0.5);app.player.pitch=-std::f32::consts::FRAC_PI_2;app.grabbed=true;app.mouse_left=true;
    for _ in 0..100{app.break_tick(0.05);if app.world.get_block(p).is_air(){break;}}
    app.mouse_left=false;assert!(app.world.get_block(p).is_air());assert_eq!(app.held_stack().unwrap().durability,Some(durability-1));
    assert_eq!(app.drops.iter().filter(|d|d.stack.item==qa::ITEM).map(|d|u32::from(d.stack.count)).sum::<u32>(),1);
    assert!(app.save_game(),"{}",app.error_message);
    let bytes=std::fs::read(&path).map_err(|e|e.to_string())?;assert!(bytes.starts_with(b"STC1"));assert!(save::game_from_bytes(&bytes[8..bytes.len()-4]).is_err());
    for _ in 0..2{app.load_save_from(&path)?;app.current_world=Some(entry.clone());app.eco=None;assert_eq!(app.drops.iter().filter(|d|d.stack.item==qa::ITEM).map(|d|u32::from(d.stack.count)).sum::<u32>(),1);assert!(app.save_game(),"{}",app.error_message);}
    assert!(qa::room_valid(&app.world));assert!(std::fs::read_dir(root.join("mundos")).map_err(|e|e.to_string())?.count()==1);
    println!("STONECUTTER_PROCESS_APP_OK craft=1 actual_ui=1 placed=1 cut=1 break=1 wooden_wear=1 ground_reopens=2 raw_refused=1 offhand_refused=2 creative_refused=1 foreign_refused=1 create_refused=1 ordinary_place_refused=2 room=1 ticks=20");
    Ok(())
}

#[cfg(feature="qa-stonecutter-native")]
impl App{
    fn ordinary_stonecutter_scope(&self)->bool{
        self.current_world.as_ref().is_some_and(|e|!e.slug.starts_with("qa-")&&java_end_runtime::ordinary_path(&e.save_path)
            &&std::fs::read_dir(&e.dir).is_ok_and(|mut d|d.all(|e|e.is_ok_and(|e|!e.file_name().to_string_lossy().starts_with("qa-")))))
    }
    fn native_stonecutter_reachable(&self,at:IVec3,dimension:Dimension)->bool{
        let p=Vec3::new(at.x as f32+0.5,at.y as f32+0.5,at.z as f32+0.5);
        let d=self.player.pos-p;
        dimension==self.world.dimension&&!self.survival.is_dead()&&self.world.is_resident(at)&&d.dot(d)<=64.
            &&crate::stonecutter_native::state(self.world.get_block(at)).is_some()
    }
    pub(super) fn native_stonecutter_session_invalid(&self)->bool{
        self.stonecutter_qa.as_ref().and_then(|s|s.owner).is_some_and(|(at,dim)|!self.native_stonecutter_reachable(at,dim))
    }
    pub(super) fn use_native_stonecutter(&mut self,hit:Option<crate::raycast::RayHit>,click:bool)->bool{
        use crate::stonecutter_native as n;
        let held=self.held_stack().is_some_and(|s|s.item==n::ITEM);
        let target=hit.is_some_and(|h|n::state(h.id).is_some());
        if !held&&!target{return false;}
        if !click||!self.ordinary_stonecutter_scope()||self.survival.is_dead(){return true;}
        let Some(h)=hit else{return true;};
        if held&&h.id==crate::block::CRAFTING_TABLE&&!sneak_pressed(self.mod_keys()){return false;}
        if target&&!sneak_pressed(self.mod_keys()){
            let dim=self.world.dimension;
            if self.native_stonecutter_reachable(h.block,dim)&&self.open_stonecutter_qa(n::catalog()){
                self.stonecutter_qa.as_mut().unwrap().owner=Some((h.block,dim));
            }
            return true;
        }
        if !held{return true;}
        let at=h.place_pos();let Some(id)=n::placement(self.player.yaw)else{return true;};
        if !self.world.is_resident(at)||!self.world.get_block(at).is_air(){return true;}
        let a=n::shape_at(id,at).unwrap();
        if a.intersects(self.player.aabb())||self.mobs.iter().any(|m|m.health>0.&&m.aabb().intersects(a)){return true;}
        self.world.set_block(at,id);
        if self.world.get_block(at)==id {
            if self.survival.mode==GameMode::Survival{self.survival.inventory.consume_from(self.survival.inventory.selected,1);}
            self.queue_affected(at);self.redstone.notify(at);self.fluids.notify(at);
        }
        true
    }
    pub(super) fn native_stonecutter_drop(&mut self){
        if self.stonecutter_qa.as_ref().and_then(|s|s.owner).is_none(){return;}
        if self.native_stonecutter_session_invalid()||!self.ordinary_stonecutter_scope(){self.close_ui();return;}
        if self.cursor_stack.is_some()||self.drops.len()>=crate::drops::DROP_ARCHIVE_LIMIT{return;}
        let hit=self.stonecutter_qa_layout().hit(self.mouse_ndc);
        let all=sneak_pressed(self.mod_keys());
        let stack=match hit{
            Some(ui::Hit::Inventory(i))=>take_for_drop(&mut self.survival.inventory.slots[i],all),
            Some(ui::Hit::Input)=>self.stonecutter_qa.as_mut().and_then(|s|{let result=take_for_drop(&mut s.station.input,all);if s.station.input.is_none(){s.station.reset_selection();s.scroll=Default::default();}result}),
            _=>None,
        };
        if let Some(s)=stack{self.drop_stack(s,3.);}
    }
}

#[cfg(feature="qa-stonecutter-native")]
pub fn native_stonecutter_process_proof()->Result<(),String>{
    use crate::{stonecutter_native as n,block::{STONE,AIR,BlockId},item::{ITEM_IRON_INGOT,ITEM_STONE,ITEM_PURPUR_BLOCK,ITEM_PURPUR_SLAB,ITEM_WOODEN_PICKAXE}};
    use std::fs;
    let root=crate::launch_root::ordinary_end_root().ok_or("Ordinary launch required")?;
    let marker=root.join("qa-stonecutter-native-process.txt");let expected=b"TECHCRAFT NATIVE STONECUTTER DISPOSABLE PROCESS 1\n";
    if !marker.symlink_metadata().is_ok_and(|m|m.file_type().is_file()&&m.len()==expected.len()as u64)||fs::read(marker).ok().as_deref()!=Some(expected){return Err("Disposable proof marker required".into());}
    let worlds=root.join("mundos");
    if !fs::read_dir(&worlds).is_ok_and(|mut d|d.next().is_none()){return Err("Empty disposable worlds required".into());}
    let mut a=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("native-stonecutter-audio.cfg"))));
    if !a.create_world_with_proof(&worlds,"Ordinary stonecutter",193,GameMode::Survival,None)?{return Err(a.error_message.clone());}
    let entry=a.current_world.clone().ok_or("New world absent")?;
    a.eco=None;a.eco_texto=None;a.mobs.clear();a.drops.clear();a.orbs.clear();a.survival=SurvivalState::new();a.survival.mode=GameMode::Survival;a.screen=ShellScreen::Playing;
    let cp=ChunkPos::from_world(a.player.pos.x.floor()as i32,a.player.pos.z.floor()as i32);
    let locs=[2,5,8,11].map(|x|IVec3::new(cp.x*16+x,150,cp.z*16+6));
    for p in locs{if !a.world.is_resident(p){return Err("Proof column absent".into());}
        for x in p.x-1..=p.x+1{for z in p.z-1..=p.z+1{
            a.world.set_block_quiet(IVec3::new(x,149,z),STONE);
            for y in 150..=154{a.world.set_block_quiet(IVec3::new(x,y,z),AIR);}
        }}
    }
    assert!(a.ordinary_stonecutter_scope());
    a.open_ui(3,3);a.craft_grid.cells[1]=Some(ItemStack::new(&a.items,ITEM_IRON_INGOT,4));
    for i in 3..6{a.craft_grid.cells[i]=Some(ItemStack::new(&a.items,ITEM_STONE,4));}
    let (x0,y0,x1,y1)=inventory_layout(16./9.,3,3).output;a.mouse_ndc=((x0+x1)/2.,(y0+y1)/2.);
    a.keys.insert(KeyCode::ShiftLeft);a.ui_click(false);a.keys.clear();
    assert_eq!(a.survival.inventory.count_item(n::ITEM),4);assert!(a.craft_grid.cells.iter().all(Option::is_none));a.close_ui();a.survival.inventory.selected=0;
    for (p,(yaw,expected)) in locs.into_iter().zip([(0.,4195),(90.,4196),(180.,4194),(-90.,4197)]){
        a.player.pos=Vec3::new(p.x as f32+0.5,p.y as f32+2.,p.z as f32+0.5);a.player.yaw=f32::to_radians(yaw);a.player.pitch=-std::f32::consts::FRAC_PI_2;
        a.grabbed=true;a.use_right(true);
        assert_eq!(a.world.get_block(p),BlockId(expected));
        let cb=a.world.collision_boxes(p);assert_eq!(cb.len(),1);assert_eq!(cb[0].max.y,p.y as f32+9./16.);
        assert!(crate::raycast::raycast(&a.world,Vec3::new(p.x as f32-0.1,p.y as f32+0.75,p.z as f32+0.1),Vec3::new(1.,0.,0.),1.2).is_none());
    }
    assert_eq!(a.survival.inventory.count_item(n::ITEM),0);a.use_right(true);assert!(a.stonecutter_qa_open());
    let l=a.stonecutter_qa_layout();a.survival.inventory.slots[0]=Some(ItemStack::new(&a.items,ITEM_PURPUR_BLOCK,3));
    let click=|a:&mut App,r:crate::hud::Rect|{a.mouse_ndc=((r.0+r.2)/2.,(r.1+r.3)/2.);a.ui_click(false);};
    click(&mut a,l.inventory[0]);click(&mut a,l.input);
    let s=a.stonecutter_qa.as_ref().unwrap();let i=s.catalog.for_input(s.station.input).position(|r|r.stack(&a.items).item==ITEM_PURPUR_SLAB).unwrap();
    click(&mut a,l.recipes[i]);click(&mut a,l.output);click(&mut a,l.inventory[1]);click(&mut a,l.output);click(&mut a,l.inventory[1]);
    assert_eq!(a.survival.inventory.count_item(ITEM_PURPUR_SLAB),4);
    assert!(a.stonecutter_qa.as_ref().unwrap().station.input.is_some());
    // Closing automatically after the station was removed returns its input.
    let p=locs[3];a.world.set_block_quiet(p,AIR);click(&mut a,l.output);
    assert!(!a.stonecutter_qa_open());assert_eq!(a.survival.inventory.count_item(ITEM_PURPUR_BLOCK),1);
    a.world.set_block_quiet(p,BlockId(4197));
    assert!(a.save_game());let bytes=fs::read(&entry.save_path).map_err(|e|e.to_string())?;
    assert!(!bytes.starts_with(b"STC1"));
    let mut cold=Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("native-stonecutter-audio.cfg"))));
    cold.current_world=Some(entry.clone());cold.load_save_from(&entry.save_path)?;cold.screen=ShellScreen::Playing;
    for (p,raw) in locs.into_iter().zip([4195,4196,4194,4197]){assert_eq!(cold.world.get_block(p),BlockId(raw));}
    assert_eq!(cold.survival.inventory.count_item(ITEM_PURPUR_SLAB),4);assert_eq!(cold.survival.inventory.count_item(ITEM_PURPUR_BLOCK),1);
    let p=locs[0];cold.player.pos=Vec3::new(p.x as f32+0.5,p.y as f32+2.,p.z as f32+0.5);cold.player.pitch=-std::f32::consts::FRAC_PI_2;
    cold.survival.inventory.selected=2;cold.survival.inventory.slots[2]=Some(ItemStack::new(&cold.items,ITEM_WOODEN_PICKAXE,1));
    let wear=cold.survival.inventory.slots[2].unwrap().durability.unwrap();cold.grabbed=true;cold.mouse_left=true;
    for _ in 0..100{cold.break_tick(0.05);if cold.world.get_block(p).is_air(){break;}}
    cold.mouse_left=false;assert!(cold.world.get_block(p).is_air());assert_eq!(cold.survival.inventory.slots[2].unwrap().durability,Some(wear-1));
    assert_eq!(cold.drops.iter().filter(|d|d.stack.item==n::ITEM).map(|d|u32::from(d.stack.count)).sum::<u32>(),1);
    assert!(cold.save_game());if let Some(path)=std::env::var_os("TECHCRAFT_STONECUTTER_NATIVE_WITNESS"){fs::write(path,fs::read(&entry.save_path).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;}
    println!("STONECUTTER_NATIVE_ACTUAL_PROCESS_OK craft=4 cardinal=4 collision=9/16 slabs=4 return_input=1 reopen=1 correct_tool_drop=1 wear=1 no_private_envelope=1");
    Ok(())
}

#[cfg(all(test,feature="qa-stonecutter-native"))]
#[test]
fn native_stonecutter_local_exact_art_and_catalog(){
    use crate::{stonecutter_native as n,item::{ITEM_PURPUR_BLOCK,ITEM_PURPUR_SLAB}};
    let root=std::env::temp_dir().join(format!("tc-stonecutter-native-art-{}",std::process::id()));
    struct Cleanup(std::path::PathBuf);impl Drop for Cleanup{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    std::fs::create_dir(&root).unwrap();let _clean=Cleanup(root.clone());
    let write=|name:&str,bytes:&[u8]|{let p=root.join(name);std::fs::create_dir_all(p.parent().unwrap()).unwrap();std::fs::write(p,bytes).unwrap();};
    write("data/minecraft/recipe/synthetic_slab.json",br#"{"type":"minecraft:stonecutting","ingredient":"minecraft:purpur_block","result":{"id":"minecraft:purpur_slab","count":2}}"#);
    write("assets/minecraft/textures/gui/container/stonecutter.png",&STONECUTTER_SYNTHETIC_PANEL);
    for (_,name) in n::TILES{write(&format!("assets/minecraft/textures/{name}.png"),&STONECUTTER_SYNTHETIC_PANEL);}
    write("assets/minecraft/blockstates/stonecutter.json",br#"{"variants":{"facing=north":{"model":"minecraft:block/stonecutter"},"facing=east":{"model":"minecraft:block/stonecutter","y":90},"facing=south":{"model":"minecraft:block/stonecutter","y":180},"facing=west":{"model":"minecraft:block/stonecutter","y":270}}}"#);
    // Asymmetric synthetic model validates all four dispatches without
    // sharing or embedding any original game texture/model bytes.
    write("assets/minecraft/models/block/stonecutter.json",br##"{"textures":{"top":"minecraft:block/stonecutter_top","side":"minecraft:block/stonecutter_side","bottom":"minecraft:block/stonecutter_bottom","saw":"minecraft:block/stonecutter_saw"},"elements":[{"from":[0,0,0],"to":[16,9,16],"faces":{"up":{"texture":"#top"},"down":{"texture":"#bottom"},"north":{"texture":"#side"},"south":{"texture":"#side"},"west":{"texture":"#side"},"east":{"texture":"#side"}}},{"from":[2,9,4],"to":[6,12,12],"faces":{"east":{"texture":"#saw"},"west":{"texture":"#saw"}}}]}"##);
    write("assets/minecraft/models/item/stonecutter.json",br#"{"parent":"minecraft:block/stonecutter"}"#);
    let pack=crate::texpack::load_from_path(&root).unwrap();assert!(pack.hud().stonecutter_panel.is_some());
    assert!(pack.inventory_model_sprite("cortador de pedra").is_some());
    assert_eq!(crate::viewmodel::categoria(ItemRegistry::new().get(n::ITEM).unwrap()),crate::viewmodel::Categoria::Bloco);
    for (t,name) in n::TILES{assert_eq!(crate::texpack::tile_for_texture_path(name),Some(t));assert!(pack.tile(t).is_some());}
    let data=crate::vanilla_data::load_from_path(&root).unwrap();
    let items=ItemRegistry::new();let input=ItemStack::new(&items,ITEM_PURPUR_BLOCK,1);
    let row=data.stonecutting.for_input(Some(input)).next().unwrap();assert_eq!(row.stack(&items).item,ITEM_PURPUR_SLAB);assert_eq!(row.stack(&items).count,2);
    let mut orientations=Vec::new();
    for (id,_) in n::MAPPINGS{let q=data.models.quads(id).unwrap();assert_eq!(q.len(),8);assert!(q.iter().all(|q|n::TILES.iter().any(|(t,_)|*t==q.tile)));
        let saw=q.iter().find(|q|q.tile==n::TILES[3].0).unwrap();
        orientations.push(saw.corners);
    }
    for i in 0..4{for j in i+1..4{assert_ne!(orientations[i],orientations[j]);}}
    let blocks=crate::block::BlockRegistry::new();
    let mut local=Vec::new();push_native_stonecutter_item(&mut local,&blocks,Some(&data.models),Vec3::ZERO,[0.;3],1.,[1.,1.]);
    assert_eq!(local.len(),48);assert!(local.iter().any(|v|v.tile==u32::from(n::TILES[3].0)));
    let mut fallback=Vec::new();push_native_stonecutter_item(&mut fallback,&blocks,None,Vec3::ZERO,[0.;3],1.,[1.,1.]);
    assert!(!fallback.is_empty()&&fallback.len()<=72);assert!(fallback.iter().any(|v|v.tile==u32::from(n::TILES[3].0)));
    // Actual first-person and ground entry points, not only the helper.
    let mut a=App::build(AudioEngine::silent_for_test);
    let stack=ItemStack::new(&a.items,n::ITEM,1);a.survival.inventory.slots[0]=Some(stack);
    a.survival.inventory.selected=0;
    let (held,_)=a.viewmodel_vertices(16./9.,0.);
    assert!(held.iter().any(|v|v.tile==u32::from(n::TILES[3].0)),"held blade");
    let mut off=Vec::new();a.push_secondary_viewmodel(&mut off,stack,[1.,1.]);
    assert!(off.iter().any(|v|v.tile==u32::from(n::TILES[3].0)),"offhand blade");
    let mut drop=Vec::new();push_dropped_item(&mut drop,a.items.get(n::ITEM),&a.world.registry,Some(&data.models),Vec3::ZERO,0.,[1.,1.]);
    assert!(drop.iter().any(|v|v.tile==u32::from(n::TILES[3].0)),"dropped blade");
    println!("STONECUTTER_NATIVE_LOCAL_ART_OK models=4 exact_tiles=4 panel=1 compact_recipe=1 icon=1 item_local=1 item_fallback=1 authored_fixture=1");
}
