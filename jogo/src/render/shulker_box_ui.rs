use super::*;
use crate::{block::SHULKER_BOX_QA,shulker_box::BoxAnchor};

impl App {
    pub(super) fn tick_scoped_redstone(&mut self,dt:f32) -> Vec<IVec3> {
        let active=|p|self.streamer.is_active(p);
        let scoped=self.shulker_session.as_ref().map(|s|crate::redstone::BoxComparator {
            boxes:&s.boxes,kinetic:Some(&self.tech.kinetic),active:&active,
        });
        #[cfg(any(all(test,feature="qa-composter-hopper-ui"),feature="qa-composter-hopper-runtime"))]
        let empty=crate::shulker_box::ShulkerBoxes::default();
        #[cfg(any(all(test,feature="qa-composter-hopper-ui"),feature="qa-composter-hopper-runtime"))]
        let admitted=self.composter_hopper_active&&self.composter_scope()
            &&save::composter_hopper_profile::live_allowed(&self.world,&self.tech,&self.chests,&self.items);
        #[cfg(any(all(test,feature="qa-composter-hopper-ui"),feature="qa-composter-hopper-runtime"))]
        let scoped=scoped.or_else(||admitted.then_some(crate::redstone::BoxComparator{boxes:&empty,kinetic:Some(&self.tech.kinetic),active:&active}));
        #[cfg(feature="qa-common-hopper-brewing")]
        let changed=self.redstone.tick_with_common_brewing(&mut self.world,dt,&self.furnaces,&self.chests,&self.items,scoped,&self.tech.kinetic,&active,&self.brewing);
        #[cfg(all(feature="qa-common-hopper-runtime",not(feature="qa-common-hopper-brewing")))]
        let changed=self.redstone.tick_with_common_hoppers(&mut self.world,dt,&self.furnaces,&self.chests,&self.items,scoped,&self.tech.kinetic,&active);
        #[cfg(not(feature="qa-common-hopper-runtime"))]
        let changed=self.redstone.tick_with_shulker_boxes(&mut self.world,dt,&self.furnaces,&self.chests,&self.items,scoped);
        self.perform_dispense_events();
        for event in self.redstone.take_note_events(){self.play_note_event(event);}
        changed
    }

    fn shulker_anchor(&self,pos:IVec3) -> BoxAnchor { BoxAnchor {dimension:self.world.dimension,pos} }

    pub(super) fn open_shulker_box(&mut self,pos:IVec3) {
        if self.world.get_block(pos)!=SHULKER_BOX_QA || self.world.is_solid(pos+IVec3::new(0,1,0))
            || !self.shulker_session.as_ref().is_some_and(|s|s.boxes.at(self.shulker_anchor(pos)).is_some())
        { return; }
        self.close_ui();
        self.shulker_box_open=Some(pos);
        // Java: abrir a caixa de shulker dispara observador.
        self.world.notify_observer_sensor(pos);
        self.ui_open=true;
        self.mouse_left=false;
        self.mouse_right=false;
        self.breaking.reset();
        self.set_grab(false);
        self.play_at_block(Sound::Chest,pos);
    }

    pub(super) fn place_shulker_box(&mut self,pos:IVec3) {
        if self.player.aabb().intersects(Aabb::block(pos)) { return; }
        let Some(session)=self.shulker_session.as_mut() else { return; };
        let selected=self.survival.inventory.selected;
        if session.boxes.place_from_slot(&mut self.world,pos,&mut self.survival.inventory.slots[selected],&self.items).is_ok() {
            self.queue_affected(pos);
            self.redstone.notify(pos);
            self.fluids.notify(pos);
            self.play_at_block(Sound::BlockPlace(material_for_block(SHULKER_BOX_QA)),pos);
        }
    }

    pub(super) fn break_shulker_box(&mut self,pos:IVec3) {
        let Some(session)=self.shulker_session.as_mut() else { return; };
        if let Ok(drop)=session.boxes.break_into_drop(&mut self.world,pos,&self.items) {
            self.drops.push(drop);
            self.queue_affected(pos);
            self.redstone.notify(pos);
            self.fluids.notify(pos);
            self.pop_unsupported(pos);
        }
    }

    pub(super) fn shulker_box_click(&mut self,pos:IVec3,right_button:bool) {
        let anchor=self.shulker_anchor(pos);
        if self.world.get_block(pos)!=SHULKER_BOX_QA { self.close_ui(); return; }
        let (layout,_)=self.chest_layout_for(false);
        let shift=ui_shift_pressed(self.mod_keys());
        let Some(hit)=chest_hit_test(&layout,self.mouse_ndc) else { return; };
        let Some(session)=self.shulker_session.as_mut() else { return; };
        let changed=match hit {
            ChestHit::Chest(slot) if shift && self.cursor_stack.is_none() => {
                let Some(id)=session.boxes.at(anchor) else { return; };
                let Some(stack)=session.boxes.contents(id).and_then(|c|c.slots.get(slot)).copied().flatten()
                    else { return; };
                let remainder=self.survival.inventory.add(stack,&self.items);
                let moved=stack.count-remainder.map_or(0,|s|s.count);
                for _ in 0..moved { let _=session.boxes.extract_one(anchor,slot); }
                moved!=0
            }
            ChestHit::Inventory(slot) if shift && self.cursor_stack.is_none() => {
                let Some(stack)=self.survival.inventory.slots[slot] else { return; };
                let remainder=session.boxes.insert(anchor,stack,&self.items);
                self.survival.inventory.slots[slot]=remainder;
                remainder!=Some(stack)
            }
            ChestHit::Chest(slot) => {
                let old=self.cursor_stack.take();
                self.cursor_stack=session.boxes.click(anchor,slot,old,right_button,&self.items);
                self.cursor_stack!=old
            }
            ChestHit::Inventory(slot) => {
                self.cursor_stack=self.survival.inventory.click_slot(slot,self.cursor_stack.take(),right_button,&self.items);
                false
            }
        };
        if changed { self.redstone.notify_furnace_inventory(&self.world,pos); }
    }

    pub(super) fn shulker_box_drop(&mut self,pos:IVec3,all:bool) -> Option<ItemStack> {
        if self.world.get_block(pos)!=SHULKER_BOX_QA { self.close_ui(); return None; }
        let (layout,_)=self.chest_layout_for(false);
        match chest_hit_test(&layout,self.mouse_ndc)? {
            ChestHit::Chest(slot) => {
                let anchor=self.shulker_anchor(pos);
                let chest=self.shulker_session.as_mut()?.boxes.placed_chest_mut(anchor)?;
                let stack=take_for_drop(chest.slots.get_mut(slot)?,all)?;
                self.redstone.notify_furnace_inventory(&self.world,pos);
                Some(stack)
            }
            ChestHit::Inventory(slot) => take_for_drop(&mut self.survival.inventory.slots[slot],all),
        }
    }

    pub(super) fn expire_shulker_drops(&mut self,dt:f32) {
        let Some(session)=self.shulker_session.as_mut() else { return; };
        self.drops.retain(|drop| {
            let Some(id)=drop.stack.shulker_box else { return true; };
            if drop.age+dt.min(0.05)>crate::drops::DROP_LIFETIME_SECS || drop.pos.y < -128. {
                !session.boxes.discard_packed(id)
            } else { true }
        });
    }

    pub(super) fn shulker_recipe_slots(&self) -> Option<[usize;3]> {
        use crate::item::{ITEM_CHEST,ITEM_SHULKER_SHELL};
        if self.shulker_session.is_none() || (self.craft_grid.width,self.craft_grid.height)!=(3,3) {
            return None;
        }
        (0..3).find_map(|col| {
            let positions=[col,col+3,col+6];
            self.craft_grid.cells.iter().enumerate().all(|(i,stack)| {
                if let Some(row)=positions.iter().position(|&p|p==i) {
                    stack.is_some_and(|s|s.item==[ITEM_SHULKER_SHELL,ITEM_CHEST,ITEM_SHULKER_SHELL][row]
                        && crate::shulker_box::valid_contents(s,&self.items))
                } else { stack.is_none() }
            }).then_some(positions)
        })
    }

    /// Uma identidade é criada só quando há destino para o item.
    pub(super) fn take_shulker_recipe(&mut self,shift:bool) {
        if self.cursor_stack.is_some() { return; }
        while let Some(positions)=self.shulker_recipe_slots() {
            let free=if shift {
                let Some(i)=self.survival.inventory.slots.iter().position(Option::is_none) else { return; };
                Some(i)
            } else { None };
            let Some(session)=self.shulker_session.as_mut() else { return; };
            let mut inputs=positions.map(|i|self.craft_grid.cells[i]);
            let Ok(stack)=session.boxes.craft_packed(&mut inputs,&self.items) else { return; };
            for (i,input) in positions.into_iter().zip(inputs) { self.craft_grid.cells[i]=input; }
            if let Some(i)=free { self.survival.inventory.slots[i]=Some(stack); }
            else {
                self.cursor_stack=Some(stack);
                return;
            }
        }
    }

    pub(super) fn shulker_box_vertices(&self) -> Vec<HudVertex> {
        let Some(pos)=self.shulker_box_open else { return Vec::new(); };
        let anchor=self.shulker_anchor(pos);
        let Some(contents)=self.shulker_session.as_ref().and_then(|s|s.boxes.at(anchor)
            .and_then(|id|s.boxes.contents(id))) else { return Vec::new(); };
        let (layout,pack)=self.chest_layout_for(false);
        let chest=contents.slots.map(|s|self.slot_view(s));
        let inventory=self.survival.inventory.slots.map(|s|self.slot_view(s));
        let cursor=self.cursor_stack.map(|s|self.slot_view(Some(s)));
        let aspect=self.aspect();
        pack.and_then(|pack|crate::hud::build_java_named_chest_ui(
            aspect,&layout,&chest,&inventory,cursor,self.mouse_ndc,pack,"Caixa de shulker",
        )).unwrap_or_else(|| build_chest_ui(aspect,&layout,&chest,&inventory,cursor,self.mouse_ndc))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        item::{ITEM_CHEST,ITEM_DIAMOND,ITEM_SHULKER_BOX,ITEM_SHULKER_SHELL},
        save::shulker_box_profile::{self,QA_SLUG},
        shulker_box::ShulkerBoxes,
    };

    #[test]
    fn q_e_ctrl_q_na_caixa_removem_um_item_e_a_pilha_sem_duplicar() {
        use std::{fs, time::{SystemTime, UNIX_EPOCH}};
        struct Temp(std::path::PathBuf);
        impl Drop for Temp {fn drop(&mut self) { let _=fs::remove_dir_all(&self.0); }}
        let temp=Temp(std::env::temp_dir().join(format!("tc-shulker-q-{}-{}",std::process::id(),
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos())));
        let dir=temp.0.join("mundos").join(QA_SLUG);
        fs::create_dir_all(&dir).unwrap();
        let path=dir.join(crate::shell::WORLD_SAVE_FILE);
        let items=ItemRegistry::new();
        let mut world=World::new(97);
        let pos=IVec3::new(4,210,4);
        let feet=Vec3::new(4.5,210.,7.5);
        for x in 3..=7 {for z in 3..=9 {
            world.set_block_quiet(IVec3::new(x,209,z),crate::block::STONE);
        }}
        let mut boxes=ShulkerBoxes::default();
        let input_stack=ItemStack::new(&items,ITEM_DIAMOND,8);
        let mut ingredients=[Some(ItemStack::new(&items,ITEM_SHULKER_SHELL,1)),
            Some(ItemStack::new(&items,ITEM_CHEST,1)), Some(ItemStack::new(&items,ITEM_SHULKER_SHELL,1))];
        let packed=boxes.craft_packed(&mut ingredients,&items).unwrap();
        let id=packed.shulker_box.unwrap();
        let anchor=BoxAnchor {dimension:world.dimension,pos};
        boxes.place_from_slot(&mut world,pos,&mut Some(packed),&items).unwrap();
        assert!(boxes.insert(anchor,input_stack,&items).is_none());
        let cmp=pos+IVec3::new(-1,0,0);
        world.set_block_quiet(cmp,crate::block::comparator_block(3,false,15));
        let mut survival=SurvivalState::new();
        let other=ItemStack::new(&items,ITEM_CHEST,3);
        survival.inventory.slots[0]=Some(other);
        let player=save::PlayerSave::new(feet,0.,-0.36,feet,survival);
        let bytes=save::game_to_bytes(&world,Some(&player),&HashMap::new());
        fs::write(&path,shulker_box_profile::seal(&bytes,&boxes,&[],&items).unwrap()).unwrap();

        let mut app=App::build(AudioEngine::silent_for_test);
        app.load_save_in_preview_scopes(&path,None,Some(&temp.0)).unwrap();
        app.current_world=Some(WorldEntry {name:"QA Q na caixa".into(),slug:QA_SLUG.into(),dir,
            save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None});
        app.use_right(true);
        assert_eq!(app.shulker_box_open,Some(pos));
        let (l,b,r,t)=app.chest_layout_for(false).0.chest[0];
        app.mouse_ndc=((l+r)*0.5,(b+t)*0.5);
        let count=|app:&App|app.shulker_session.as_ref().unwrap().boxes.contents(id).unwrap()
            .slots[0].map_or(0,|s|s.count);
        let signal=|app:&mut App| {
            for _ in 0..6 {let _=app.tick_scoped_redstone(0.1);}
            crate::block::comparator_state(app.world.get_block(cmp)).unwrap().output
        };
        assert_eq!(signal(&mut app),1);
        app.cursor_stack=Some(other);
        app.drop_key();
        assert_eq!(count(&app),8);
        assert!(app.drops.is_empty());
        app.cursor_stack=None;

        app.drop_key();
        assert_eq!(count(&app),7);
        assert_eq!(app.drops.iter().map(|d|d.stack).collect::<Vec<_>>(),
            vec![ItemStack {count:1,..input_stack}]);
        app.keys.insert(KeyCode::ControlLeft);
        app.drop_key();
        app.drop_key(); // caixa vazia, nunca recai no slot 0 da mochila
        app.keys.remove(&KeyCode::ControlLeft);
        assert_eq!(count(&app),0);
        assert_eq!(signal(&mut app),0);
        assert_eq!(app.survival.inventory.slots[0],Some(other));
        assert!(app.save_game());
        app.load_save_in_preview_scopes(&path,None,Some(&temp.0)).unwrap();
        assert_eq!(count(&app),0);
        assert_eq!(app.world.get_block(pos),SHULKER_BOX_QA);
        assert_eq!(app.drops.iter().map(|d|d.stack).collect::<Vec<_>>(),
            vec![ItemStack {count:1,..input_stack},ItemStack {count:7,..input_stack}]);
        assert_eq!(app.survival.inventory.slots[0],Some(other));
        println!("SHULKER_Q_DROP_OK one=1 rest=7 comparator=0 reopened=1");
    }

    #[test]
    fn app_caixa_abre_27_slots_quebra_recoloca_reabre_e_isola_mundo_real() {
        let root = std::env::temp_dir().join(format!("tc-shulker-app-{}-{}",std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let dir = root.join("mundos").join(QA_SLUG);
        std::fs::create_dir_all(&dir).unwrap();
        let path=dir.join(crate::shell::WORLD_SAVE_FILE);
        let items=ItemRegistry::new();
        let mut world=World::new(96);
        let first=IVec3::new(4,210,4);
        let second=IVec3::new(5,210,4);
        for x in 3..=7 {
            for z in 3..=9 { world.set_block_quiet(IVec3::new(x,209,z),crate::block::STONE); }
        }
        let mut boxes=ShulkerBoxes::default();
        let mut input=[Some(ItemStack::new(&items,ITEM_SHULKER_SHELL,1)),
                       Some(ItemStack::new(&items,ITEM_CHEST,1)),
                       Some(ItemStack::new(&items,ITEM_SHULKER_SHELL,1))];
        let stack=boxes.craft_packed(&mut input,&items).unwrap();
        let id=stack.shulker_box.unwrap();
        boxes.place_from_slot(&mut world,first,&mut Some(stack),&items).unwrap();
        let anchor=BoxAnchor {dimension:world.dimension,pos:first};
        let cmp=first+IVec3::new(-1,0,0);
        world.set_block_quiet(cmp,crate::block::comparator_block(3,false,15));
        let diamond=ItemStack::new(&items,ITEM_DIAMOND,2);
        assert!(boxes.insert(anchor,diamond,&items).is_none());
        let feet=Vec3::new(4.5,210.,7.5);
        let player=save::PlayerSave::new(feet,0.,-0.36,feet,SurvivalState::new());
        let inner=save::game_to_bytes(&world,Some(&player),&HashMap::new());
        let file=shulker_box_profile::seal(&inner,&boxes,&[],&items).unwrap();
        std::fs::write(&path,&file).unwrap();
        let original=root.join("mundo-pessoal.dvxl");
        std::fs::write(&original,&inner).unwrap();

        let mut app=App::build(AudioEngine::silent_for_test);
        assert!(app.load_save_in_preview_scopes(&path,None,None).is_err());
        app.load_save_in_preview_scopes(&path,None,Some(&root)).unwrap();
        app.current_world=Some(WorldEntry {name:"QA".into(),slug:QA_SLUG.into(),dir,
            save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None});
        assert_eq!(app.world.get_block(first),SHULKER_BOX_QA);
        let settle=|app:&mut App| {
            for _ in 0..6 { let _=app.tick_scoped_redstone(0.1); }
            crate::block::comparator_state(app.world.get_block(cmp)).unwrap().output
        };
        assert_eq!(settle(&mut app),1);
        app.use_right(true);
        assert_eq!(app.shulker_box_open,Some(first));
        assert!(!app.shulker_box_vertices().is_empty());
        let layout=app.chest_layout_for(false).0;
        assert_eq!(layout.chest_len,27);
        let slot=layout.chest[0];
        app.mouse_ndc=((slot.0+slot.2)/2.,(slot.1+slot.3)/2.);
        app.ui_click(false);
        assert_eq!(app.cursor_stack,Some(diamond));
        assert_eq!(settle(&mut app),0);
        app.ui_click(false);
        assert!(app.cursor_stack.is_none());
        assert_eq!(settle(&mut app),1);
        app.keys.insert(KeyCode::ShiftLeft);
        app.ui_click(false);
        assert_eq!(settle(&mut app),0);
        let inv=layout.inventory[0];
        app.mouse_ndc=((inv.0+inv.2)/2.,(inv.1+inv.3)/2.);
        app.ui_click(false);
        app.keys.remove(&KeyCode::ShiftLeft);
        assert_eq!(settle(&mut app),1);
        app.close_ui();
        app.break_shulker_box(first);
        assert_eq!(app.world.get_block(first),crate::block::AIR);
        assert_eq!(app.drops.len(),1);
        assert_eq!(app.drops[0].stack.item,ITEM_SHULKER_BOX);
        assert!(app.save_game());
        app.load_save_in_preview_scopes(&path,None,Some(&root)).unwrap();
        assert_eq!(app.drops.len(),1);
        assert_eq!(app.drops[0].stack.shulker_box,Some(id));
        app.drops[0].pickup_delay=0.;
        let center=app.drops[0].pos-Vec3::new(0.,0.9,0.);
        assert_eq!(update_drops(&mut app.drops,&app.world,center,&mut app.survival.inventory,&app.items,0.01),1);
        app.place_shulker_box(second);
        assert_eq!(app.world.get_block(second),SHULKER_BOX_QA);
        assert!(app.save_game());
        app.load_save_in_preview_scopes(&path,None,Some(&root)).unwrap();
        let contents=app.shulker_session.as_ref().unwrap().boxes.contents(id).unwrap();
        assert_eq!(contents.slots[0],Some(diamond));
        app.ui_open=true;
        app.craft_grid=crate::crafting::CraftingGrid::new(3,3);
        for (idx,item) in [(1,ITEM_SHULKER_SHELL),(4,ITEM_CHEST),(7,ITEM_SHULKER_SHELL)] {
            app.craft_grid.cells[idx]=Some(ItemStack::new(&items,item,1));
        }
        let craft=app.personal_inventory_base_layout();
        let out=craft.output;
        app.mouse_ndc=((out.0+out.2)/2.,(out.1+out.3)/2.);
        app.personal_inventory_click(&craft,false);
        let created=app.cursor_stack.unwrap();
        assert_eq!(created.item,ITEM_SHULKER_BOX);
        assert!(created.shulker_box.is_some() && created.shulker_box!=Some(id));
        assert!(app.craft_grid.cells.iter().all(Option::is_none));
        assert!(app.save_game()); // devolve cursor antes de fechar
        app.load_save_in_preview_scopes(&path,None,Some(&root)).unwrap();
        assert!(app.survival.inventory.slots.iter().flatten().any(|s|s.shulker_box==created.shulker_box));
        let hopper=IVec3::new(6,210,4);
        app.world.set_block_quiet(hopper,crate::block::HOPPER);
        app.tech.ensure_kinetic(hopper);
        let tail=[Some(diamond),None,Some(ItemStack::new(&items,ITEM_CHEST,1)),None];
        app.tech.kinetic.nodes.get_mut(&hopper).unwrap().hopper_extra_qa=Some(Box::new(tail));
        assert!(app.save_game());
        assert_eq!(save::save_version_of(&std::fs::read(&path).unwrap()),Some(37));
        app.load_save_in_preview_scopes(&path,None,Some(&root)).unwrap();
        assert_eq!(app.tech.kinetic.nodes[&hopper].hopper_extra_qa.as_deref(),Some(&tail));
        assert_eq!(std::fs::read(&original).unwrap(),inner);
        app.load_save_in_preview_scopes(&original,None,Some(&root)).unwrap();
        assert!(app.shulker_session.is_none());
        std::fs::remove_dir_all(root).unwrap();
    }
}
