use super::*;
use crate::{block::HOPPER,item::click_stack_slot,shulker_box::valid_optional_contents as valid_contents};

impl App {
    fn hopper_qa_resident(&self,pos:IVec3)->bool {
        let allowed=self.shulker_session.is_some();
        #[cfg(any(all(test,feature="qa-composter-hopper-ui"),feature="qa-composter-hopper-runtime"))]
        let allowed=allowed||(self.composter_hopper_active&&self.composter_scope()&&save::composter_hopper_profile::HOPPERS.contains(&pos));
        #[cfg(feature="qa-common-hopper-runtime")]
        let allowed=allowed||self.tech.kinetic.nodes.get(&pos).is_some_and(|n|n.common_hopper.is_some()&&n.common_hopper_valid(&self.items));
        allowed && crate::block::is_hopper_block(self.world.get_block(pos))
            && self.streamer.is_active(ChunkPos::from_world(pos.x,pos.z))
    }

    #[cfg(feature="qa-common-hopper-runtime")]
    pub(super) fn common_hopper_ui_eligible(&self,pos:IVec3)->bool{
        crate::block::is_hopper_block(self.world.get_block(pos))&&self.streamer.is_active(ChunkPos::from_world(pos.x,pos.z))
            &&(self.tech.kinetic.nodes.get(&pos).is_some_and(|n|n.common_hopper.is_some())
                ||[pos+IVec3::new(0,1,0),pos+IVec3::new(0,-1,0)].iter().any(|&p|self.world.get_block(p)==crate::block::COMPOSTER)
                ||self.common_hopper_furnace_seed(pos)||self.common_hopper_chest_seed(pos))
    }
    #[cfg(feature="qa-common-hopper-runtime")]
    pub(super) fn open_common_hopper(&mut self,pos:IVec3){
        if !self.common_hopper_ui_eligible(pos){return;}
        self.tech.ensure_kinetic(pos);
        let n=self.tech.kinetic.nodes.get_mut(&pos).unwrap();
        if n.common_hopper.is_none()&&!n.claim_common_hopper(&self.items){return;}
        self.open_hopper_qa(pos);
    }

    pub(super) fn open_hopper_qa(&mut self,pos:IVec3) {
        if !self.hopper_qa_resident(pos) {return;}
        self.close_ui();
        self.tech.ensure_kinetic(pos);
        self.hopper_qa_open=Some(pos);
        self.ui_open=true;
        self.mouse_left=false;
        self.mouse_right=false;
        self.breaking.reset();
        self.set_grab(false);
    }

    pub(super) fn hopper_qa_layout(&self) -> crate::hud::ChestLayout {
        let (w,h)=self.gfx.as_ref().map_or((1280,720),|gfx|(gfx.config.width,gfx.config.height));
        crate::hud::java_hopper_layout(w,h)
    }

    pub(super) fn hopper_qa_click(&mut self,pos:IVec3,right_button:bool) {
        if !self.hopper_qa_resident(pos) {self.close_ui();return;}
        let Some(hit)=chest_hit_test(&self.hopper_qa_layout(),self.mouse_ndc) else {return;};
        let shift=ui_shift_pressed(self.mod_keys());
        #[cfg(any(all(test,feature="qa-composter-hopper-ui"),feature="qa-composter-hopper-runtime"))]
        let cps3=self.composter_hopper_active;
        #[cfg(not(any(all(test,feature="qa-composter-hopper-ui"),feature="qa-composter-hopper-runtime")))]
        let cps3=false;
        let Some(node)=self.tech.kinetic.nodes.get_mut(&pos) else {return;};
        #[cfg(feature="qa-common-hopper-runtime")]
        let ordinary=node.common_hopper_slots();
        #[cfg(not(feature="qa-common-hopper-runtime"))]
        let ordinary:Option<[Option<ItemStack>;5]>=None;
        let accept=|s|{
            #[cfg(feature="qa-common-hopper-runtime")]
            if ordinary.is_some(){return crate::common_hopper::safe_stack(s,&self.items);}
            if cps3{crate::item::persistable_stack(s,&self.items)}else{valid_contents(s,&self.items)}
        };
        let before=ordinary.unwrap_or_else(||node.hopper_slots_qa());
        let mut slots=before;
        match hit {
            ChestHit::Chest(i) if shift && self.cursor_stack.is_none() => {
                if let Some(item)=slots[i] {
                    slots[i]=self.survival.inventory.add(item,&self.items);
                }
            }
            ChestHit::Inventory(i) if shift && self.cursor_stack.is_none() => {
                if let Some(item)=self.survival.inventory.slots[i].filter(|&s|accept(s)) {
                    self.survival.inventory.slots[i]=crate::item::add_to_slots(&mut slots,item,&self.items);
                }
            }
            ChestHit::Chest(i) => {
                if self.cursor_stack.is_none_or(accept) {
                    self.cursor_stack=click_stack_slot(&mut slots[i],self.cursor_stack.take(),right_button,&self.items);
                }
            }
            ChestHit::Inventory(i) => {
                self.cursor_stack=self.survival.inventory.click_slot(i,self.cursor_stack.take(),right_button,&self.items);
            }
        }
        if slots!=before {
            #[cfg(feature="qa-common-hopper-runtime")]
            if ordinary.is_some(){assert!(node.replace_common_hopper_slots(slots,&self.items));}else{node.store_hopper_slots_qa(slots);}
            #[cfg(not(feature="qa-common-hopper-runtime"))]
            node.store_hopper_slots_qa(slots);
            self.redstone.notify_furnace_inventory(&self.world,pos);
        }
    }

    pub(super) fn hopper_qa_drop(&mut self,pos:IVec3,all:bool)->Option<ItemStack> {
        if !self.hopper_qa_resident(pos) {return None;}
        match chest_hit_test(&self.hopper_qa_layout(),self.mouse_ndc)? {
            ChestHit::Inventory(i) => take_for_drop(&mut self.survival.inventory.slots[i],all),
            ChestHit::Chest(i) => {
                let node=self.tech.kinetic.nodes.get_mut(&pos)?;
                #[cfg(feature="qa-common-hopper-runtime")]
                let ordinary=node.common_hopper_slots();
                #[cfg(not(feature="qa-common-hopper-runtime"))]
                let ordinary:Option<[Option<ItemStack>;5]>=None;
                let mut slots=ordinary.unwrap_or_else(||node.hopper_slots_qa());
                let taken=take_for_drop(&mut slots[i],all)?;
                #[cfg(feature="qa-common-hopper-runtime")]
                if ordinary.is_some(){assert!(node.replace_common_hopper_slots(slots,&self.items));}else{node.store_hopper_slots_qa(slots);}
                #[cfg(not(feature="qa-common-hopper-runtime"))]
                node.store_hopper_slots_qa(slots);
                self.redstone.notify_furnace_inventory(&self.world,pos);
                Some(taken)
            }
        }
    }

    pub(super) fn hopper_qa_vertices(&self)->Vec<HudVertex> {
        let Some(pos)=self.hopper_qa_open.filter(|&pos|self.hopper_qa_resident(pos)) else {return Vec::new();};
        let Some(node)=self.tech.kinetic.nodes.get(&pos) else {return Vec::new();};
        let layout=self.hopper_qa_layout();
        #[cfg(feature="qa-common-hopper-runtime")]
        let raw=node.common_hopper_slots().unwrap_or_else(||node.hopper_slots_qa());
        #[cfg(not(feature="qa-common-hopper-runtime"))]
        let raw=node.hopper_slots_qa();
        let slots=raw.map(|s|self.slot_view(s));
        let inv=self.survival.inventory.slots.map(|s|self.slot_view(s));
        let cursor=self.cursor_stack.map(|item|self.slot_view(Some(item)));
        let aspect=self.aspect();
        crate::texpack::global().and_then(|pack|crate::hud::build_java_named_chest_ui(
            aspect,&layout,&slots,&inv,cursor,self.mouse_ndc,pack,"Funil"
        )).unwrap_or_else(||build_chest_ui(aspect,&layout,&slots,&inv,cursor,self.mouse_ndc))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        block::{comparator_block,comparator_state,STONE},
        item::{ITEM_CHEST,ITEM_DIAMOND,ITEM_SHULKER_SHELL},
        save::shulker_box_profile::{self,Binding,Carrier,QA_SLUG},
        shulker_box::ShulkerBoxes,
    };

    #[test]
    fn funil_abre_cinco_slots_com_shift_q_bloqueio_da_caixa_e_save_real() {
        let root=std::env::temp_dir().join(format!("tc-hopper-ui-{}-{}",std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let dir=root.join("mundos").join(QA_SLUG);
        std::fs::create_dir_all(&dir).unwrap();
        let path=dir.join(crate::shell::WORLD_SAVE_FILE);
        let p=IVec3::new(4,210,4);
        let cmp=p+IVec3::new(1,0,0);
        let items=ItemRegistry::new();
        let mut world=World::new(51);
        for x in 3..=6 { for z in 3..=8 {world.set_block_quiet(IVec3::new(x,209,z),STONE);} }
        world.set_block_quiet(p,HOPPER);
        world.set_block_quiet(cmp,comparator_block(2,false,0));
        let mut boxes=ShulkerBoxes::default();
        let mut input=[Some(ItemStack::new(&items,ITEM_SHULKER_SHELL,1)),
                       Some(ItemStack::new(&items,ITEM_CHEST,1)),
                       Some(ItemStack::new(&items,ITEM_SHULKER_SHELL,1))];
        let boxed=boxes.craft_packed(&mut input,&items).unwrap();
        let boxed_id=boxed.shulker_box.unwrap();
        let mut state=SurvivalState::new();
        state.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_DIAMOND,6));
        state.inventory.slots[1]=Some(boxed);
        let feet=Vec3::new(4.5,210.,7.5);
        let player=save::PlayerSave::new(feet,0.,-0.36,feet,state);
        let inner=save::game_to_bytes(&world,Some(&player),&HashMap::new());
        let file=shulker_box_profile::seal(&inner,&boxes,&[Binding {carrier:Carrier::Inventory(1),box_id:boxed_id}],&items).unwrap();
        assert_eq!(save::save_version_of(&file),Some(36));
        std::fs::write(&path,file).unwrap();
        let mut app=App::build(AudioEngine::silent_for_test);
        app.load_save_in_preview_scopes(&path,None,Some(&root)).unwrap();
        app.current_world=Some(WorldEntry {name:"QA".into(),slug:QA_SLUG.into(),dir,
            save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None});
        app.use_right(true);
        assert_eq!(app.hopper_qa_open,Some(p));
        let layout=app.hopper_qa_layout();
        assert_eq!(layout.chest_len,5);
        assert!(!app.hopper_qa_vertices().is_empty());
        let aim=|(x0,y0,x1,y1):(f32,f32,f32,f32)|((x0+x1)/2.,(y0+y1)/2.);
        let settle=|app:&mut App| {
            for _ in 0..5 {let _=app.tick_scoped_redstone(0.1);}
            comparator_state(app.world.get_block(cmp)).unwrap().output
        };
        app.mouse_ndc=aim(layout.inventory[0]);
        app.ui_click(false);
        assert_eq!(app.cursor_stack.unwrap().count,6);
        app.mouse_ndc=aim(layout.chest[4]);
        app.drop_key();
        assert!(app.drops.is_empty(), "Q não cai no slot com cursor carregado");
        app.ui_click(false);
        assert_eq!(settle(&mut app),1);
        app.drop_key();
        assert_eq!(app.drops.len(),1);
        assert_eq!(app.drops[0].stack.count,1);
        assert_eq!(app.tech.kinetic.nodes[&p].hopper_slots_qa()[4].unwrap().count,5);
        app.keys.insert(KeyCode::ShiftLeft);
        app.ui_click(false);
        app.keys.remove(&KeyCode::ShiftLeft);
        assert_eq!(settle(&mut app),0);
        assert_eq!(app.survival.inventory.slots[0].unwrap().count,5);
        app.mouse_ndc=aim(layout.inventory[1]);
        app.keys.insert(KeyCode::ShiftLeft);
        app.ui_click(false);
        app.keys.remove(&KeyCode::ShiftLeft);
        assert_eq!(app.survival.inventory.slots[1],Some(boxed));
        app.ui_click(false);
        app.mouse_ndc=aim(layout.chest[4]);
        app.ui_click(false);
        assert_eq!(app.cursor_stack,Some(boxed));
        app.mouse_ndc=aim(layout.inventory[1]);
        app.ui_click(false);
        app.mouse_ndc=aim(layout.inventory[0]);
        app.ui_click(false);
        app.mouse_ndc=aim(layout.chest[4]);
        app.ui_click(false);
        assert_eq!(settle(&mut app),1);
        assert!(app.save_game());
        assert_eq!(save::save_version_of(&std::fs::read(&path).unwrap()),Some(37));
        app.load_save_in_preview_scopes(&path,None,Some(&root)).unwrap();
        assert_eq!(app.hopper_qa_open,None);
        assert_eq!(app.tech.kinetic.nodes[&p].hopper_slots_qa()[4].unwrap().count,5);
        assert_eq!(app.survival.inventory.slots[1].unwrap().shulker_box,Some(boxed_id));
        assert_eq!(settle(&mut app),1);
        std::fs::remove_dir_all(root).unwrap();
    }
}

impl App {
    pub(super) fn tick_scoped_tech(&mut self,dt:f32)->Vec<IVec3>{
            // Only the signed CPS3 test owns these two nodes. Never tick
            // ordinary single-slot tech a second time, even if the room
            // marker or block is invalidated mid-session.
            #[cfg(any(all(test,feature="qa-composter-hopper-app"),feature="qa-composter-hopper-runtime"))]
            if self.composter_hopper_active&&self.world.qa_composter.is_some(){return Vec::new();}
            let mut tech = std::mem::replace(&mut self.tech, TechState::new());
            let report = if let Some(session)=&mut self.shulker_session {
                tech.tick_shulker_qa(&mut self.world,&mut self.chests,&mut session.boxes,dt.min(0.1),&self.items,
                    |cp|self.streamer.is_active(cp))
            } else if crate::barrel::qa_scope(&self.world) {
                let mut no_boxes=crate::shulker_box::ShulkerBoxes::default();
                tech.tick_shulker_qa(&mut self.world,&mut self.chests,&mut no_boxes,dt.min(0.1),&self.items,
                    |cp|self.streamer.is_active(cp))
            } else {
                tech.tick(&mut self.world,&mut self.chests,&mut self.furnaces,dt.min(0.1),&self.items)
            };
            self.tech = tech;
            let mut dirty=report.changed_inventories;
            dirty.sort_unstable_by_key(|p|(p.x,p.y,p.z));
            dirty.dedup();
            for &pos in &dirty { self.redstone.notify_chest_inventory(&self.world,pos); }
            for pos in report.changed_blocks {
                self.queue_affected(pos);
                self.redstone.notify(pos);
                self.fluids.notify(pos);
            }
            if report.fuses_burned > 0 {
                println!(
                    "Sobrecarga: {} fusivel(is) queimado(s). Maquina de tier baixo em voltagem alta recusa energia (sem explosao); troque com fio de cobre.",
                    report.fuses_burned
                );
            }
            dirty
    }

}

#[cfg(test)]
mod machine_hopper_app_tests{
    use super::*;
    use crate::{
        block::{HOPPER,LEVER_ON,LEVER_OFF,STONE,comparator_block,comparator_state},
        dispenser::{self,Kind},item::{ITEM_PAPER,ITEM_CHEST,ITEM_SHULKER_SHELL},
        save::shulker_box_profile::{self,QA_SLUG},shulker_box::ShulkerBoxes,
    };
    #[test]
    fn qa_hopper_machine_notifications_and_pending_pulse_survive_reopen(){
        let root=std::env::temp_dir().join(format!("tc-hopper-machine-{}",std::process::id()));
        struct Guard(std::path::PathBuf);impl Drop for Guard{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
        std::fs::create_dir(&root).unwrap();let _guard=Guard(root.clone());
        let dir=root.join("mundos").join(QA_SLUG);std::fs::create_dir_all(&dir).unwrap();
        let path=dir.join(crate::shell::WORLD_SAVE_FILE);
        let items=ItemRegistry::new();let mut world=World::new(784);
        for x in 2..=13{for z in 2..=13{world.set_block_quiet(IVec3::new(x,148,z),STONE);}}
        let ma=IVec3::new(8,150,8);let ha=ma+IVec3::new(0,1,0);let out=ma+IVec3::new(0,-1,0);
        let mb=IVec3::new(4,150,4);let hb=mb+IVec3::new(0,1,0);
        let lock=hb+IVec3::new(-1,0,0);let trigger=mb+IVec3::new(0,0,-1);
        let comp=ma+IVec3::new(0,0,1);let observer=comp+IVec3::new(1,0,0);
        for p in [ha,hb,out]{world.set_block_quiet(p,HOPPER);}
        for p in [ma,mb]{world.set_block_quiet(p,dispenser::block(dispenser::State{kind:Kind::Dispenser,facing:2,triggered:false}));}
        world.set_block_quiet(comp+IVec3::new(0,-1,0),STONE);world.set_block_quiet(comp,comparator_block(1,false,0));
        world.set_block_quiet(observer,crate::observer::block(3,false));
        world.set_block_quiet(lock,LEVER_ON);world.set_block_quiet(trigger,LEVER_OFF);
        let mut boxes=ShulkerBoxes::default();let mut ingredients=[Some(ItemStack::new(&items,ITEM_SHULKER_SHELL,1)),
            Some(ItemStack::new(&items,ITEM_CHEST,1)),Some(ItemStack::new(&items,ITEM_SHULKER_SHELL,1))];
        let mut packed=Some(boxes.craft_packed(&mut ingredients,&items).unwrap());
        let box_pos=IVec3::new(12,150,12);world.set_block_quiet(box_pos+IVec3::new(0,-1,0),STONE);
        let box_id=boxes.place_from_slot(&mut world,box_pos,&mut packed,&items).unwrap();
        let feet=Vec3::new(11.5,150.,4.5);
        let player=save::PlayerSave::new(feet,0.,-0.1,feet,SurvivalState::new());
        let inner=save::game_to_bytes(&world,Some(&player),&HashMap::new());
        let bytes=shulker_box_profile::seal(&inner,&boxes,&[],&items).unwrap();assert_eq!(save::save_version_of(&bytes),Some(36));
        std::fs::write(&path,bytes).unwrap();
        let entry=WorldEntry{name:"QA".into(),slug:QA_SLUG.into(),dir:dir.clone(),save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None};
        let mut a=App::build(AudioEngine::silent_for_test);
        a.load_save_in_preview_scopes(&path,None,Some(&root)).unwrap();a.current_world=Some(entry.clone());
        assert!(a.streamer.is_active(ChunkPos::from_world(ma.x,ma.z)));
        a.tech.ensure_kinetic(ha);a.tech.ensure_kinetic(hb);
        let named=|name:&str|ItemStack{name:crate::item::ItemName::new(name),..ItemStack::new(&items,ITEM_PAPER,1)};
        let paper_a=named("Papel comparador");let paper_b=named("Papel pulso");
        a.tech.kinetic.nodes.get_mut(&ha).unwrap().store_hopper_slots_qa([None,None,None,None,Some(paper_a)]);
        a.tech.kinetic.nodes.get_mut(&hb).unwrap().store_hopper_slots_qa([None,None,None,None,Some(paper_b)]);
        let signal=|a:&App|comparator_state(a.world.get_block(comp)).unwrap().output;
        let watching=|a:&App|a.world.get_block(observer)==crate::observer::block(3,true);
        for _ in 0..8{a.tick_scoped_redstone(0.05);}
        assert_eq!(signal(&a),0);assert!(!watching(&a));
        // Actual App tech tick notifies precisely the changed endpoint and
        // hopper. The locked second hopper never contributes a notification.
        assert_eq!(a.tick_scoped_tech(0.05),vec![ma,ha]);
        assert_eq!(a.world.dispensers.inventories[&ma].slots[0],Some(paper_a));
        assert!(a.world.dispensers.inventories[&mb].slots[0].is_none());
        let settle=|a:&mut App|{
            let(mut seen,mut was)=(0,false);
            for _ in 0..12{a.tick_scoped_redstone(0.05);let now=watching(a);if now&&!was{seen+=1;}was=now;}
            assert!(!was);seen
        };
        assert_eq!(settle(&mut a),1);assert_eq!(signal(&a),1);
        for _ in 0..12{assert!(a.tick_scoped_tech(0.05).is_empty());a.tick_scoped_redstone(0.05);assert!(!watching(&a));}
        // Pull out the same named stack via a real hopper beneath the
        // dispenser; comparator falls to zero and observer pulses once.
        a.tech.ensure_kinetic(out);
        assert_eq!(a.tick_scoped_tech(0.05),vec![out,ma]);
        assert_eq!(a.tech.kinetic.nodes[&out].hopper_slots_qa()[0],Some(paper_a));
        assert!(a.world.dispensers.inventories[&ma].slots[0].is_none());
        assert_eq!(settle(&mut a),1);assert_eq!(signal(&a),0);
        for _ in 0..12{assert!(a.tick_scoped_tech(0.05).is_empty());a.tick_scoped_redstone(0.05);assert!(!watching(&a));}
        // Dispenser chooses at its four-tick deadline, not at activation.
        // An adjacent lock above the machine also powers the dispenser
        // through vanilla quasi-connectivity. Release it first and settle
        // the falling edge without a kinetic tick; the actual slot5 item
        // remains untouched. Then create a new independent pulse.
        assert_eq!(a.redstone.toggle_lever(&mut a.world,lock),Some(false));a.tick_scoped_redstone(0.);
        for _ in 0..4{a.tick_scoped_redstone(0.05);}
        assert!(!dispenser::state(a.world.get_block(mb)).unwrap().triggered);
        assert!(!a.world.dispensers.records().any(|(p,_,_)|p==mb));
        assert_eq!(a.tech.kinetic.nodes[&hb].hopper_slots_qa()[4],Some(paper_b));
        // Save at t2 with the item still in slot5.
        assert_eq!(a.redstone.toggle_lever(&mut a.world,trigger),Some(true));a.tick_scoped_redstone(0.);
        assert!(a.world.dispensers.records().any(|(p,left,k)|p==mb&&left==200_000&&k==Kind::Dispenser));
        for _ in 0..2{a.tick_scoped_redstone(0.05);}
        assert!(a.drops.is_empty()&&a.world.dispensers.inventories[&mb].slots[0].is_none());
        assert!(a.world.dispensers.records().any(|(p,left,k)|p==mb&&left==100_000&&k==Kind::Dispenser));
        assert_eq!(a.tech.kinetic.nodes[&hb].hopper_slots_qa()[4],Some(paper_b));
        assert!(a.save_game(),"{}",a.error_message);assert_eq!(save::save_version_of(&std::fs::read(&path).unwrap()),Some(37));
        a.load_save_in_preview_scopes(&path,None,Some(&root)).unwrap();a.current_world=Some(entry.clone());
        assert_eq!(a.tech.kinetic.nodes[&hb].hopper_slots_qa()[4],Some(paper_b));
        assert!(a.world.dispensers.records().any(|(p,left,k)|p==mb&&left==100_000&&k==Kind::Dispenser));
        assert_eq!(a.tick_scoped_tech(0.05),vec![mb,hb]);a.tick_scoped_redstone(0.05);
        assert!(a.drops.is_empty());assert_eq!(a.world.dispensers.inventories[&mb].slots[0],Some(paper_b));
        assert!(a.tick_scoped_tech(0.05).is_empty());a.tick_scoped_redstone(0.05);
        assert!(a.world.dispensers.inventories[&mb].slots[0].is_none());assert_eq!(a.drops.len(),1);assert_eq!(a.drops[0].stack,paper_b);
        assert!(a.save_game(),"{}",a.error_message);assert_eq!(save::save_version_of(&std::fs::read(&path).unwrap()),Some(36));
        a.load_save_in_preview_scopes(&path,None,Some(&root)).unwrap();a.current_world=Some(entry.clone());
        for _ in 0..12{assert!(a.tick_scoped_tech(0.05).is_empty());a.tick_scoped_redstone(0.05);}
        assert_eq!(a.drops.len(),1);assert_eq!(a.drops[0].stack,paper_b);
        assert_eq!(a.tech.kinetic.nodes[&out].hopper_slots_qa()[0],Some(paper_a));
        assert!(a.world.dispensers.inventories[&ma].slots[0].is_none()&&a.world.dispensers.inventories[&mb].slots[0].is_none());
        assert!(a.shulker_session.as_ref().unwrap().boxes.contents(box_id).is_some());assert_eq!(signal(&a),0);
        println!("HOPPER_MACHINE_APP_OK push=2 pull=1 slot5=1 comparator_rise=1 comparator_fall=1 observer_pulses=2 idle_no_notice=1 pending=1 reopens=2 v37_to36=1 exact_stack=1 duplicate=0");
        // Geral19: mesmo App e envelope de caixa após a prova anterior.
        // Mais três máquinas compartilham o pulso real, com a pederneira
        // chegando pelo quinto slot após reabrir a metade do prazo.
        use crate::{horse::{HorseRecord,HorseArmor},item::{ITEM_SADDLE,ITEM_FLINT_AND_STEEL},
            block::{CAMPFIRE_LIT,CAMPFIRE_UNLIT}};
        a.eco=None;
        let mp=IVec3::new(3,150,12);let mh=IVec3::new(10,150,12);let mf=IVec3::new(13,150,8);
        let face=IVec3::new(1,0,0);let lever=IVec3::new(0,0,-1);let hf=mf+IVec3::new(0,1,0);
        let feet=|p:IVec3|Vec3::new(p.x as f32+0.5,p.y as f32,p.z as f32+0.5);
        let saddle=ItemStack::new(&items,ITEM_SADDLE,1);
        let armor=ItemStack::new(&items,HorseArmor::Diamond.item(),1);
        let flint=ItemStack{name:crate::item::ItemName::new("Pederneira da união"),durability:Some(3),
            ..ItemStack::new(&items,ITEM_FLINT_AND_STEEL,1)};
        for p in [mp,mh,mf]{
            a.world.set_block_quiet(p+face+IVec3::new(0,-1,0),STONE);
            a.world.set_block_quiet(p,dispenser::block(dispenser::State{kind:Kind::Dispenser,facing:2,triggered:false}));
            a.world.set_block_quiet(p+lever,LEVER_OFF);
        }
        let mut pig=Mob::new(MobKind::Pig,feet(mp+face),9101);pig.farm_kept=true;a.mobs.push(pig);
        assert!(a.horses.restore(&[HorseRecord{id:9102,pos:feet(mh+face),yaw:0.,temper:0,tamed:true,saddled:false,health:20.,armor:None}]));
        a.world.set_block_quiet(mf+face,CAMPFIRE_UNLIT);a.world.set_block_quiet(hf,HOPPER);a.tech.ensure_kinetic(hf);
        a.world.dispensers.inventories.get_mut(&mp).unwrap().slots[0]=Some(saddle);
        a.world.dispensers.inventories.get_mut(&mh).unwrap().slots[0]=Some(armor);
        a.tech.kinetic.nodes.get_mut(&hf).unwrap().store_hopper_slots_qa([None,None,None,None,Some(flint)]);
        for p in [mp,mh,mf]{
            assert_eq!(a.redstone.toggle_lever(&mut a.world,p+lever),Some(true));a.tick_scoped_redstone(0.);
        }
        for _ in 0..2{a.tick_scoped_redstone(0.05);}
        assert_eq!(a.world.dispensers.records().filter(|(p,left,k)|[mp,mh,mf].contains(p)&&*left==100_000&&*k==Kind::Dispenser).count(),3);
        assert!(!a.mobs.iter().find(|m|m.id==9101).unwrap().pig_saddled());assert_eq!(a.horses.records()[0].armor,None);
        assert!(a.save_game(),"{}",a.error_message);assert_eq!(save::save_version_of(&std::fs::read(&path).unwrap()),Some(37));
        a.load_save_in_preview_scopes(&path,None,Some(&root)).unwrap();a.current_world=Some(entry.clone());a.eco=None;
        assert_eq!(a.world.dispensers.records().filter(|(p,left,k)|[mp,mh,mf].contains(p)&&*left==100_000&&*k==Kind::Dispenser).count(),3);
        assert_eq!(a.tech.kinetic.nodes[&hf].hopper_slots_qa()[4],Some(flint));
        assert_eq!(a.tick_scoped_tech(0.05),vec![mf,hf]);a.tick_scoped_redstone(0.05);
        assert_eq!(a.world.get_block(mf+face),CAMPFIRE_UNLIT);assert!(!a.mobs.iter().find(|m|m.id==9101).unwrap().pig_saddled());
        assert!(a.tick_scoped_tech(0.05).is_empty());a.tick_scoped_redstone(0.05);
        let verify=|a:&App|{
            assert!(a.mobs.iter().find(|m|m.id==9101).unwrap().pig_saddled());
            assert_eq!(a.horses.records()[0].armor,Some(HorseArmor::Diamond));
            assert_eq!(a.world.get_block(mf+face),CAMPFIRE_LIT);
            assert_eq!(a.world.dispensers.inventories[&mf].slots[0],Some(ItemStack{durability:Some(2),..flint}));
            assert!(a.world.dispensers.inventories[&mp].slots[0].is_none()&&a.world.dispensers.inventories[&mh].slots[0].is_none());
            assert_eq!(a.drops.len(),1);assert_eq!(a.drops[0].stack,paper_b);
            assert_eq!(a.tech.kinetic.nodes[&out].hopper_slots_qa()[0],Some(paper_a));
            assert!(a.shulker_session.as_ref().unwrap().boxes.contents(box_id).is_some());
        };
        verify(&a);
        assert!(a.save_game(),"{}",a.error_message);assert_eq!(save::save_version_of(&std::fs::read(&path).unwrap()),Some(36));
        a.load_save_in_preview_scopes(&path,None,Some(&root)).unwrap();a.current_world=Some(entry);a.eco=None;
        for _ in 0..12{a.tick_scoped_redstone(0.05);}verify(&a);
        println!("GENERAL19_MACHINE_EXTENSION_OK same_save=1 hopper=1 pig=1 horse_armor=1 flint=1 pending=3 reopens=2 named_wear=1 previous_paper=2 preserved_box=1 v37_to36=1 duplicate=0");

    }
}

#[cfg(all(test,feature="qa-common-hopper-runtime"))]
#[test]
fn common_hopper_actual_app_ui_fifth_slot_shift_drop_and_reopen(){
    use crate::{block::{AIR,COMPOSTER,HOPPER,comparator_block,comparator_state},item::{ITEM_STONE,ITEM_DIAMOND},save::PlayerSave};
    use std::collections::HashMap;
    let root=std::env::temp_dir().join(format!("tc-common-hopper-ui-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    struct Clean(std::path::PathBuf);impl Drop for Clean{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}let _clean=Clean(root.clone());
    let dir=root.join("mundos/ordinary");std::fs::create_dir_all(&dir).unwrap();let path=dir.join("mundo.dvxl");
    let p=IVec3::new(5,150,8);let cmp=p+IVec3::new(1,0,0);let comp=p+IVec3::new(0,-1,0);let mut world=World::new(139);
    for x in 2..=9{for z in 4..=11{for y in 148..=154{world.set_block_quiet(IVec3::new(x,y,z),if y==148{STONE}else{AIR});}}}
    world.set_block_quiet(p,HOPPER);world.set_block_quiet(comp,COMPOSTER);world.set_block_quiet(cmp,comparator_block(2,false,0));
    let items=ItemRegistry::new();let mut sv=crate::survival::SurvivalState::new();sv.inventory.slots[0]=Some(ItemStack::new(&items,ITEM_STONE,6));sv.inventory.slots[1]=Some(ItemStack::new(&items,ITEM_DIAMOND,3));
    let spawn=Vec3::new(5.5,149.,5.5);let player=PlayerSave::new(spawn,0.,0.,spawn,sv);
    std::fs::write(&path,save::game_to_bytes(&world,Some(&player),&HashMap::new())).unwrap();
    let entry=crate::shell::WorldEntry{name:"ordinary".into(),slug:"ordinary".into(),dir:dir.clone(),save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None};
    let open=||{let mut a=Box::new(App::build(AudioEngine::silent_for_test));a.current_world=Some(entry.clone());a.load_save_from(&path).unwrap();a.screen=ShellScreen::Playing;a.eco=None;a};
    let mut a=open();let aim=|a:&mut App|{let d=Vec3::new(5.5,150.8,8.5)-a.player.eye();a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));};
    aim(&mut a);assert_eq!(raycast(&a.world,a.player.eye(),a.player.look_dir(),4.5).unwrap().block,p);a.use_right(true);
    assert_eq!(a.hopper_qa_open,Some(p));assert_eq!(a.hopper_qa_layout().chest_len,5);
    let layout=a.hopper_qa_layout();let center=|(x0,y0,x1,y1):(f32,f32,f32,f32)|((x0+x1)/2.,(y0+y1)/2.);
    a.mouse_ndc=center(layout.inventory[0]);a.ui_click(false);assert_eq!(a.cursor_stack.unwrap().count,6);
    a.mouse_ndc=center(layout.chest[4]);a.ui_click(false);assert_eq!(a.tech.kinetic.nodes[&p].common_hopper_slots().unwrap()[4].unwrap().count,6);
    a.drop_key();assert_eq!(a.drops.last().unwrap().stack.count,1);assert_eq!(a.tech.kinetic.nodes[&p].common_hopper_slots().unwrap()[4].unwrap().count,5);
    for _ in 0..8{a.tick_scoped_redstone(0.05);}assert_eq!(comparator_state(a.world.get_block(cmp)).unwrap().output,1);
    let active=|cp|a.streamer.is_active(cp);
    assert!(a.redstone.cycle_comparator_with_common_hoppers(&mut a.world,cmp,&a.furnaces,&a.chests,&a.items,None,&a.tech.kinetic,&active));
    assert_eq!(comparator_state(a.world.get_block(cmp)).unwrap().output,1);
    a.mouse_ndc=center(layout.inventory[1]);a.keys.insert(KeyCode::ShiftLeft);a.ui_click(false);a.keys.remove(&KeyCode::ShiftLeft);
    assert_eq!(a.tech.kinetic.nodes[&p].common_hopper_slots().unwrap()[0].unwrap().item,ITEM_DIAMOND);
    assert!(a.save_game(),"{}",a.error_message);drop(a);
    let mut a=open();assert_eq!(a.tech.kinetic.nodes[&p].common_hopper_slots().unwrap()[4].unwrap().count,5);assert_eq!(a.hopper_qa_open,None);
    aim(&mut a);a.use_right(true);assert_eq!(a.hopper_qa_open,Some(p));a.mouse_ndc=center(a.hopper_qa_layout().chest[4]);a.keys.insert(KeyCode::ShiftLeft);a.ui_click(false);a.keys.remove(&KeyCode::ShiftLeft);
    assert_eq!(a.survival.inventory.count_item(ITEM_STONE),5);assert!(a.tech.kinetic.nodes[&p].common_hopper_slots().unwrap()[4].is_none());
    println!("COMMON_HOPPER_NATIVE_UI_OK ordinary_seed=139 slots=5 real_ray=1 shift=2 q_drop=1 reopen=1 comparator=1");
}
