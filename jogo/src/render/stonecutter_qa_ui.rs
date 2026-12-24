use super::*;
use crate::{stonecutter_core::{Catalog,Station},hud::stonecutter_qa as ui,item::click_stack_slot,storage};
pub(super) struct Session {pub station:Station,catalog:Catalog,pub scroll:ui::Scroll}
impl Session{
    fn total(&self)->usize{self.catalog.for_input(self.station.input).count()}
}
impl App{
    pub(super) fn stonecutter_qa_open(&self)->bool{self.ui_open&&self.stonecutter_qa.is_some()}
    /// Private test-only entry, no game world block registration.
    fn open_stonecutter_qa(&mut self,catalog:Catalog)->bool{
        if catalog.is_empty()||self.screen!=ShellScreen::Playing||self.shulker_session.is_some(){return false;}
        self.open_ui(2,2);
        self.stonecutter_qa=Some(Session{station:Station::default(),catalog,scroll:Default::default()});true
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

const STONECUTTER_SYNTHETIC_PANEL:[u8;1012]=[137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, 73, 72, 68, 82, 0, 0, 1, 0, 0, 0, 1, 0, 8, 6, 0, 0, 0, 92, 114, 168, 102, 0, 0, 3, 187, 73, 68, 65, 84, 120, 156, 237, 206, 33, 1, 192, 64, 16, 4, 177, 245, 175, 234, 156, 245, 101, 12, 104, 64, 120, 118, 119, 31, 240, 79, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 89, 29, 0, 58, 171, 3, 64, 103, 117, 0, 232, 172, 14, 0, 157, 213, 1, 160, 179, 58, 0, 116, 86, 7, 128, 206, 234, 0, 208, 121, 138, 171, 48, 178, 61, 95, 13, 250, 0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130];

#[cfg(all(test,feature="qa-stonecutter-station"))]
impl App {
    pub(super) fn use_stonecutter_station_qa(&mut self,hit:Option<crate::raycast::RayHit>,click:bool)->bool{
        use crate::stonecutter_station_qa as qa;
        let station_held=self.held_stack().is_some_and(|s|s.item==qa::ITEM);
        let station_hit=hit.is_some_and(|h|qa::reserved(h.id));
        if !station_held&&!station_hit{return false;}
        if !click||!self.current_world.as_ref().is_some_and(|e|qa::matches(&e.save_path))||!qa::valid_world(&self.world){return true;}
        let Some(catalog)=qa::catalog()else{return true;};
        let Some(h)=hit else{return true;};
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

#[cfg(all(test,feature="qa-stonecutter-station"))]
#[test]
fn stonecutter_station_real_placement_collision_ui_private_reopen(){
    use crate::stonecutter_station_qa as qa;
    use crate::{chunk::{Chunk,ChunkPos},block::{STONE,AIR},item::{ITEM_PURPUR_BLOCK,ITEM_PURPUR_SLAB}};
    let root=std::env::temp_dir().join(format!("tc-stonecutter-physical-{}",std::process::id()));
    struct Clean(std::path::PathBuf);impl Drop for Clean{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    std::fs::create_dir(&root).unwrap();let _clean=Clean(root.clone());
    let write=|name:&str,bytes:&[u8]|{let p=root.join(name);std::fs::create_dir_all(p.parent().unwrap()).unwrap();std::fs::write(&p,bytes).unwrap();};
    write("STONECUTTER-QA.txt",qa::MARKER.as_bytes());
    write("data/minecraft/recipe/qa_slab.json",br#"{"type":"minecraft:stonecutting","ingredient":{"item":"minecraft:purpur_block"},"result":{"id":"minecraft:purpur_slab","count":2}}"#);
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
    assert_eq!(expanded.len()-prefix.len(),(4*crate::texture::TILE_SIZE*crate::texture::TILE_SIZE*4)as usize);
    let mut a=App::build(AudioEngine::silent_for_test);
    a.world=World::new(qa::SEED);a.base_seed=qa::SEED;a.eco=None;a.screen=ShellScreen::Playing;a.survival.mode=GameMode::Survival;
    a.world.insert_chunk(Chunk::new(ChunkPos::new(0,0)));
    let entry=WorldEntry{name:"Stonecutter QA".into(),slug:"qa-stonecutter-physical".into(),dir:world_dir.clone(),save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None};
    a.current_world=Some(entry.clone());
    for p in qa::positions(){a.world.set_block(IVec3::new(p.x,p.y-1,p.z),STONE);}
    assert!(a.save_game(),"{}",a.error_message);let baseline=std::fs::read(&path).unwrap();assert!(!baseline.starts_with(b"STC1"));
    a.survival.inventory.selected=0;a.survival.inventory.slots[0]=Some(ItemStack::new(&a.items,qa::ITEM,4));
    // Unsaved station items cannot escape into an unversioned carrier.
    assert!(!a.save_game());assert_eq!(std::fs::read(&path).unwrap(),baseline);a.screen=ShellScreen::Playing;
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
        assert!(a.save_game(),"{}",a.error_message);
    }
    let mut corrupt=std::fs::read(&path).unwrap();corrupt[12]^=1;std::fs::write(&path,&corrupt).unwrap();assert!(a.load_save_in_preview_scope(&path,None).is_err());
    std::fs::write(&path,&bytes).unwrap();
    std::fs::remove_file(root.join("STONECUTTER-QA.txt")).unwrap();assert!(a.load_save_in_preview_scope(&path,None).is_err());
    drop(a);drop(scope);assert!(!qa::active());
    assert_eq!(crate::texture::generate_atlas(),prefix);assert!(crate::item::ItemRegistry::new().get(qa::ITEM).is_none());
    println!("STONECUTTER_STATION_APP_OK places=4 collision=9/16 ray=4 blade=0 local_models=4 local_tiles=4 survival_debits=4 ui=2 reopens=2 stripped_refused=1 corrupt_refused=1 unsigned_refused=1 spare_carrier_refused=1 legacy_backup=1 atlas_prefix=1 normal_off=1 synthetic=1");
}
