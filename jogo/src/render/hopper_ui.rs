use super::*;
use crate::{block::HOPPER,item::click_stack_slot,shulker_box::valid_optional_contents as valid_contents};

impl App {
    fn hopper_qa_resident(&self,pos:IVec3)->bool {
        self.shulker_session.is_some() && self.world.get_block(pos)==HOPPER
            && self.streamer.is_active(ChunkPos::from_world(pos.x,pos.z))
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
        let Some(node)=self.tech.kinetic.nodes.get_mut(&pos) else {return;};
        let before=node.hopper_slots_qa();
        let mut slots=before;
        match hit {
            ChestHit::Chest(i) if shift && self.cursor_stack.is_none() => {
                if let Some(item)=slots[i] {
                    slots[i]=self.survival.inventory.add(item,&self.items);
                }
            }
            ChestHit::Inventory(i) if shift && self.cursor_stack.is_none() => {
                if let Some(item)=self.survival.inventory.slots[i].filter(|&s|valid_contents(s,&self.items)) {
                    self.survival.inventory.slots[i]=crate::item::add_to_slots(&mut slots,item,&self.items);
                }
            }
            ChestHit::Chest(i) => {
                if self.cursor_stack.is_none_or(|s|valid_contents(s,&self.items)) {
                    self.cursor_stack=click_stack_slot(&mut slots[i],self.cursor_stack.take(),right_button,&self.items);
                }
            }
            ChestHit::Inventory(i) => {
                self.cursor_stack=self.survival.inventory.click_slot(i,self.cursor_stack.take(),right_button,&self.items);
            }
        }
        if slots!=before {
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
                let mut slots=node.hopper_slots_qa();
                let taken=take_for_drop(&mut slots[i],all)?;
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
        let slots=node.hopper_slots_qa().map(|s|self.slot_view(s));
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
