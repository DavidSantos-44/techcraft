use super::*;
use crate::{dispenser::{self,Kind},storage,item::{click_stack_slot,ITEM_STONE,ITEM_COBBLESTONE,ITEM_DIRT,ITEM_DIAMOND,ITEM_REDSTONE,ITEM_STICK}};

impl App{
    pub(super) fn open_dispenser(&mut self,p:IVec3){
        if !self.world.dispensers.inventories.contains_key(&p){return;}
        self.close_ui();self.dispenser_open=Some(p);self.ui_open=true;
        self.mouse_left=false;self.mouse_right=false;self.breaking.reset();self.set_grab(false);
    }
    fn dispenser_layout(&self)->crate::hud::ChestLayout{
        let (w,h)=self.gfx.as_ref().map_or((1280,720),|g|(g.config.width,g.config.height));
        crate::hud::dispenser_layout(w,h)
    }
    pub(super) fn dispenser_click(&mut self,p:IVec3,right:bool){
        let Some(hit)=chest_hit_test(&self.dispenser_layout(),self.mouse_ndc)else{return;};
        let shift=ui_shift_pressed(self.mod_keys())&&self.cursor_stack.is_none();
        let Some(inv)=self.world.dispensers.inventories.get_mut(&p)else{self.close_ui();return;};
        match hit{
            ChestHit::Chest(i) if shift=>{storage::shift_transfer(&mut inv.slots,i,&mut self.survival.inventory.slots,&self.items);}
            ChestHit::Inventory(i) if shift=>{
                // Packed shulker identity is not supported by the v70 footer.
                if self.survival.inventory.slots[i].is_some_and(|s|s.shulker_box.is_some()){return;}
                storage::shift_transfer(&mut self.survival.inventory.slots,i,&mut inv.slots,&self.items);
            }
            ChestHit::Chest(i)=>{
                if self.cursor_stack.is_some_and(|s|s.shulker_box.is_some()){return;}
                self.cursor_stack=click_stack_slot(&mut inv.slots[i],self.cursor_stack.take(),right,&self.items);
            }
            ChestHit::Inventory(i)=>{self.cursor_stack=self.survival.inventory.click_slot(i,self.cursor_stack.take(),right,&self.items);}
        }
        self.redstone.notify_furnace_inventory(&self.world,p);
    }
    pub(super) fn dispenser_drop(&mut self,p:IVec3,all:bool)->Option<ItemStack>{
        let hit=chest_hit_test(&self.dispenser_layout(),self.mouse_ndc)?;
        match hit{
            ChestHit::Chest(i)=>{
                let s=take_for_drop(&mut self.world.dispensers.inventories.get_mut(&p)?.slots[i],all)?;
                self.redstone.notify_furnace_inventory(&self.world,p);Some(s)
            }
            ChestHit::Inventory(i)=>take_for_drop(&mut self.survival.inventory.slots[i],all)
        }
    }
    pub(super) fn dispenser_vertices(&self)->Vec<HudVertex>{
        let Some(p)=self.dispenser_open else{return Vec::new();};
        let Some(inv)=self.world.dispensers.inventories.get(&p)else{return Vec::new();};
        let layout=self.dispenser_layout();
        let items=inv.slots.map(|s|self.slot_view(s));
        let player=self.survival.inventory.slots.map(|s|self.slot_view(s));
        let cursor=self.cursor_stack.map(|s|self.slot_view(Some(s)));
        let title=if dispenser::state(self.world.get_block(p)).is_some_and(|s|s.kind==Kind::Dropper){"Ejetor"}else{"Dispensador"};
        crate::texpack::global().and_then(|pack|crate::hud::build_java_named_chest_ui(self.aspect(),&layout,&items,&player,cursor,self.mouse_ndc,pack,title))
            .unwrap_or_else(||build_chest_ui(self.aspect(),&layout,&items,&player,cursor,self.mouse_ndc))
    }
    // None means no block inventory; false means a real container rejected the item.
    fn dropper_insert(&mut self,p:IVec3,from:IVec3,one:ItemStack)->Option<bool>{
        let id=self.world.get_block(p);
        #[cfg(feature="experimental-jukebox")]
        if id==crate::jukebox::JUKEBOX_BLOCK{
            self.drain_jukebox_removals();
            let mut slot=Some(one);
            let Some(event)=self.world.jukebox_automation_insert(p,&mut slot)else{return Some(false);};
            debug_assert!(slot.is_none());
            self.queue_jukebox_event(event);self.redstone.notify(p);
            return Some(true);
        }
        if crate::block::is_chest(id){
            let Some(view)=storage::automation_chest_view(&self.world,p)else{return Some(false);};
            for slot in 0..view.len(){
                let (pos,i)=view.locate(slot).unwrap();
                if dispenser::insert_one(&mut self.chests.entry(pos).or_default().slots[i],one,&self.items){
                    self.redstone.notify_chest_inventory(&self.world,pos);return Some(true);
                }
            }
            return Some(false);
        }
        if dispenser::state(id).is_some(){
            let ok=self.world.dispensers.inventories.get_mut(&p).is_some_and(|i|i.insert_one(one,&self.items));
            if ok{self.redstone.notify_furnace_inventory(&self.world,p);}return Some(ok);
        }
        if let Some(kind)=FurnaceKind::from_block(id){
            let f=self.furnaces.entry(p).or_default();
            let slot=if from.y>p.y{
                &mut f.input
            }else if from.y==p.y&&(crate::furnace::fuel_burn_secs(one.item)>0.||one.item==ITEM_BUCKET&&f.fuel.is_none()){
                &mut f.fuel
            }else{return Some(false);};
            let ok=dispenser::insert_one(slot,one,&self.items);
            if ok{self.redstone.notify_furnace_inventory(&self.world,p);}
            let _=kind;return Some(ok);
        }
        if id==crate::block::HOPPER{
            // Five-slot hopper currently exists only in the signed QA profile.
            // Receiving from another block is independent of the hopper's
            // own redstone lock (which stops its pull/push).
            if self.shulker_session.is_none()||!self.streamer.is_active(ChunkPos::from_world(p.x,p.z))
                ||!crate::shulker_box::valid_contents(one,&self.items){return Some(false);}
            self.tech.ensure_kinetic(p);
            let node=self.tech.kinetic.nodes.get_mut(&p).unwrap();
            let mut slots=node.hopper_slots_qa();let empty=slots.iter().all(Option::is_none);
            if !slots.iter_mut().any(|slot|dispenser::insert_one(slot,one,&self.items)){return Some(false);}
            node.store_hopper_slots_qa(slots);
            if empty&&node.hopper_cooldown<=8{node.hopper_cooldown=8;}
            self.redstone.notify_furnace_inventory(&self.world,p);
            return Some(true);
        }
        if id==crate::block::SHULKER_BOX_QA{
            if !self.streamer.is_active(ChunkPos::from_world(p.x,p.z))||!crate::shulker_box::valid_contents(one,&self.items){return Some(false);}
            let Some(session)=self.shulker_session.as_mut()else{return Some(false);};
            let anchor=crate::shulker_box::BoxAnchor{dimension:self.world.dimension,pos:p};
            let Some(chest)=session.boxes.placed_chest_mut(anchor)else{return Some(false);};
            let ok=chest.slots.iter_mut().any(|slot|dispenser::insert_one(slot,one,&self.items));
            if ok{self.redstone.notify_furnace_inventory(&self.world,p);}
            return Some(ok);
        }
        if id==crate::block::BREWING_STAND{
            // Top: reagent. Horizontal: bottles and fuel. Bottom exposes
            // bottles and reagent, not fuel. Bottles accept one at most,
            // including stackable empty glass bottles.
            let before=self.brewing_observer_mask(p);
            let stand=self.brewing.entry(p).or_default();
            let top=from.y>p.y;let bottom=from.y<p.y;
            let ok=if !top&&crate::alchemy::is_bottle(one.item){
                stand.bottles.iter_mut().find(|slot|slot.is_none()).is_some_and(|slot|{*slot=Some(one);true})
            }else if (top||bottom)&&crate::alchemy::is_brewing_ingredient(one.item){
                dispenser::insert_one(&mut stand.ingredient,one,&self.items)
            }else if !top&&!bottom&&one.item==crate::item::ITEM_BLAZE_POWDER{
                dispenser::insert_one(&mut stand.fuel,one,&self.items)
            }else{false};
            if ok{self.notify_brewing_observer_mask(p,before);self.redstone.notify_furnace_inventory(&self.world,p);}
            return Some(ok);
        }
        None
    }
    pub(super) fn drain_dispenser_orphans(&mut self){
        self.drops.extend(std::mem::take(&mut self.world.dispensers.orphaned).into_iter().map(|(p,s)|DroppedItem::from_block(s,p)));
    }
    /// Dispenser armor transfer is not the player right-click swap.
    /// Some(false) is a known empty candidate list (Java fallback ejection).
    /// None conservatively refuses a case whose entity equipment/order is
    /// not represented by TechCraft, rather than consuming or misdirecting.
    fn equip_dispensed_armor(&mut self,target:IVec3,one:ItemStack)->Option<bool>{
        let idx=self.items.get(one.item)?.armor?.slot as usize;
        if one.count!=1||!crate::shulker_box::valid_contents(one,&self.items){return None;}
        let area=crate::math::Aabb::block(target);
        if self.mobs.iter().any(|m|m.health>0.&&m.aabb().intersects(area)){return None;}
        let player=!self.survival.is_dead()&&self.player.aabb().intersects(area)&&self.survival.armor[idx].is_none();
        let stands=self.world.armor_stands();
        if stands.iter().any(|s|s.aabb().intersects(area))&&!crate::armor_stand::qa_scope(&self.world){return None;}
        let mut eligible=stands.iter().enumerate().filter(|(_,s)|self.world.is_resident(s.pos.block_pos())&&s.aabb().intersects(area)&&s.armor[idx].is_none());
        let stand=eligible.next().map(|(i,_)|i);
        // Cross-type or multiple candidate ordering is not represented by
        // the common entity registry; don't invent the first recipient.
        if eligible.next().is_some()||(player&&stand.is_some()){return None;}
        if player{self.survival.armor[idx]=Some(one);return Some(true);}
        if let Some(i)=stand{
            let mut held=Some(one);
            if self.world.armor_stands_mut()[i].interact_qa(&mut held,1.,false,&self.items)&&held.is_none(){return Some(true);}
            return None;
        }
        Some(false)
    }
    pub(super) fn perform_dispense_events(&mut self){
        self.drain_dispenser_orphans();
        for (p,kind) in self.redstone.take_dispense_events(){
            let Some(state)=dispenser::state(self.world.get_block(p))else{continue;};
            if state.kind!=kind{continue;}
            let target=p+crate::observer::offset(state.facing);
            if !self.world.is_resident(target){
                // Delay remains pending on inaccessible chunk; never synthesize air.
                self.world.dispensers.restore(p,0,kind);continue;
            }
            let random=self.world.dispensers.random(self.world.seed,p);
            let Some((slot,one))=self.world.dispensers.inventories.get(&p).and_then(|inv|{
                let slot=inv.choose(random)?;Some((slot,inv.one(slot)?))
            })else{continue;};
            if one.shulker_box.is_some(){continue;}
            let mut replacement=None;
            let used=match kind{
                Kind::Dropper=>match self.dropper_insert(target,p,one){
                    Some(ok)=>ok,None=>{self.drops.push(dispenser::ejection(one,p,state.facing,random));true}
                },
                Kind::Dispenser=>{
                    // Verified bucket behavior uses existing fluid implementation.
                    // Do not consume a special item whose behavior is not yet implemented.
                    if let Some(mut shot)=dispenser::projectile(one.item,p,state.facing,random){
                        if self.endgame.projectiles.len()>=64{
                            // Existing engine cap: leave the item in place
                            // rather than silently consume a lost projectile.
                            false
                        }else{
                            if shot.kind==ProjectileKind::DispenserEgg{
                                self.egg_nonce=self.egg_nonce.wrapping_add(1);
                                shot.egg_roll=crate::eggs::hatch_roll(self.base_seed^random,self.egg_nonce);
                            }
                            self.endgame.projectiles.push(shot);true
                        }
                    }else if matches!(one.item,ITEM_WATER_BUCKET|ITEM_LAVA_BUCKET){
                        if crate::block::cauldron_level(self.world.get_block(target)).is_none()&&crate::fluid::pour_bucket(&mut self.world,target,one.item).is_some(){
                            replacement=Some(ITEM_BUCKET);self.queue_affected(target);self.fluids.notify(target);self.redstone.notify(target);
                            true
                        }else{self.drops.push(dispenser::ejection(one,p,state.facing,random));true}
                    }else if one.item==ITEM_BUCKET{
                        if let Some(item)=(crate::block::cauldron_level(self.world.get_block(target)).is_none()).then(||crate::fluid::fill_bucket(&mut self.world,target)).flatten(){
                            replacement=Some(item);self.queue_affected(target);self.fluids.notify(target);self.redstone.notify(target);true
                        }else{self.drops.push(dispenser::ejection(one,p,state.facing,random));true}
                    // Java 1.21.1 ElytraItem registers the same ArmorItem dispenser behavior.
                    }else if matches!(one.item,crate::item::ITEM_IRON_HELMET|crate::item::ITEM_IRON_CHESTPLATE|crate::item::ITEM_IRON_LEGGINGS|crate::item::ITEM_IRON_BOOTS|crate::item::ITEM_ELYTRA){
                        match self.equip_dispensed_armor(target,one){
                            Some(true)=>true,
                            Some(false)=>{self.drops.push(dispenser::ejection(one,p,state.facing,random));true},
                            None=>false,
                        }
                    }else if matches!(one.item,ITEM_STONE|ITEM_COBBLESTONE|ITEM_DIRT|ITEM_DIAMOND|ITEM_REDSTONE|ITEM_STICK){
                        self.drops.push(dispenser::ejection(one,p,state.facing,random));true
                    }else{false}
                }
            };
            if used{
                let inv=self.world.dispensers.inventories.get_mut(&p).unwrap();
                inv.consume(slot);
                if let Some(item)=replacement{
                    let stack=ItemStack::new(&self.items,item,1);
                    if inv.slots[slot].is_none(){inv.slots[slot]=Some(stack);}
                    else if let Some(left)=inv.add(stack,&self.items){self.drops.push(dispenser::ejection(left,p,state.facing,random));}
                }
                self.redstone.notify_furnace_inventory(&self.world,p);
            }
        }
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn dropper_app_button_ui_transfer_save_and_bucket(){
        let mut app=App::build(AudioEngine::silent_for_test);
        app.world=World::new(811);app.survival.mode=GameMode::Survival;app.screen=ShellScreen::Playing;app.grabbed=true;
        let p=IVec3::new(8,150,8);let b=p+IVec3::new(1,0,0);let target=p+IVec3::new(0,0,1);
        let id=dispenser::block(dispenser::State{kind:Kind::Dropper,facing:1,triggered:false});
        app.world.set_block_quiet(p,id);app.world.set_block_quiet(b,BUTTON_OFF);app.world.set_block_quiet(target,CHEST);
        // Lid blocked: automated transfer is not a UI open.
        app.world.set_block_quiet(target+IVec3::new(0,1,0),STONE);
        app.player=Player::new(Vec3::new(8.5,149.,6.5));
        let delta=Vec3::new(8.5,150.5,8.5)-app.player.eye();
        app.player.yaw=(-delta.x).atan2(-delta.z);app.player.pitch=delta.y.atan2(delta.x.hypot(delta.z));
        app.use_right(true);let l=app.dispenser_layout();
        assert_eq!(l.chest_len,9);assert_eq!(app.dispenser_open,Some(p));
        app.cursor_stack=Some(ItemStack::new(&app.items,ITEM_DIAMOND,3));
        let center=|r:crate::hud::Rect|((r.0+r.2)*0.5,(r.1+r.3)*0.5);
        app.mouse_ndc=center(l.chest[8]);app.ui_click(false);
        assert_eq!(app.world.dispensers.inventories[&p].slots[8].unwrap().count,3);assert!(app.cursor_stack.is_none());
        app.close_ui();
        assert!(app.redstone.press_button(&mut app.world,b));
        app.tick_scoped_redstone(0.);
        for _ in 0..2{app.tick_scoped_redstone(0.05);}
        assert!(app.chests.get(&target).is_none());assert_eq!(app.world.dispensers.inventories[&p].slots[8].unwrap().count,3);
        let dir=std::env::temp_dir().join(format!("tc-dropper-app-{}",std::process::id()));
        struct Guard(std::path::PathBuf);impl Drop for Guard{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
        std::fs::create_dir(&dir).unwrap();let _guard=Guard(dir.clone());let path=dir.join("mundo.dvxl");
        let entry=crate::shell::WorldEntry{name:"QA ejetor".into(),slug:"qa-ejetor".into(),dir:dir.clone(),save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None};
        app.current_world=Some(entry.clone());assert!(app.save_game());
        assert_eq!(crate::save::save_version_of(&std::fs::read(&path).unwrap()),Some(70));
        let mut app=App::build(AudioEngine::silent_for_test);app.load_save_in_preview_scope(&path,None).unwrap();
        app.tick_scoped_redstone(0.05);assert!(app.chests.get(&target).is_none());
        app.tick_scoped_redstone(0.05);
        assert_eq!(app.chests[&target].slots[0].unwrap().count,1);
        assert_eq!(app.world.dispensers.inventories[&p].slots[8].unwrap().count,2);
        // Holding the power does not dispense continuously.
        for _ in 0..25{app.tick_scoped_redstone(0.05);}
        assert_eq!(app.chests[&target].slots[0].unwrap().count,1);
        assert_eq!(app.world.get_block(b),BUTTON_OFF);
        // Saturated destination preserves source. No ground item.
        let full=Some(ItemStack::new(&app.items,ITEM_DIAMOND,64));
        app.chests.get_mut(&target).unwrap().slots.fill(full);
        assert!(app.redstone.press_button(&mut app.world,b));app.tick_scoped_redstone(0.);
        for _ in 0..4{app.tick_scoped_redstone(0.05);}
        assert_eq!(app.world.dispensers.inventories[&p].slots[8].unwrap().count,2);
        assert!(app.drops.is_empty());
        for _ in 0..25{app.tick_scoped_redstone(0.05);}
        app.world.set_block_quiet(target,crate::block::AIR);
        assert!(app.redstone.press_button(&mut app.world,b));app.tick_scoped_redstone(0.);
        for _ in 0..4{app.tick_scoped_redstone(0.05);}
        assert_eq!(app.drops.len(),1);assert_eq!(app.drops[0].stack.count,1);
        assert_eq!(app.world.dispensers.inventories[&p].slots[8].unwrap().count,1);
        // Dispenser bucket physically writes source and returns empty.
        let d=IVec3::new(11,150,8);let lever=d+IVec3::new(1,0,0);let water=d+IVec3::new(0,0,1);
        app.world.set_block_quiet(d,dispenser::block(dispenser::State{kind:Kind::Dispenser,facing:1,triggered:false}));
        app.world.set_block_quiet(lever,crate::block::LEVER_OFF);
        app.world.dispensers.inventories.get_mut(&d).unwrap().slots[0]=Some(ItemStack::new(&app.items,ITEM_WATER_BUCKET,1));
        app.redstone.toggle_lever(&mut app.world,lever);app.tick_scoped_redstone(0.);
        for _ in 0..4{app.tick_scoped_redstone(0.05);}
        assert_eq!(app.world.get_block(water),crate::block::WATER);
        assert_eq!(app.world.dispensers.inventories[&d].slots[0].unwrap().item,ITEM_BUCKET);
        app.redstone.toggle_lever(&mut app.world,lever);app.tick_scoped_redstone(0.);
        app.redstone.toggle_lever(&mut app.world,lever);app.tick_scoped_redstone(0.);
        for _ in 0..4{app.tick_scoped_redstone(0.05);}
        assert_eq!(app.world.get_block(water),crate::block::AIR);
        assert_eq!(app.world.dispensers.inventories[&d].slots[0].unwrap().item,ITEM_WATER_BUCKET);
        app.chests.remove(&target);app.current_world=Some(entry);assert!(app.save_game());
        let mut app=App::build(AudioEngine::silent_for_test);app.load_save_in_preview_scope(&path,None).unwrap();
        assert_eq!(app.world.dispensers.inventories[&p].slots[8].unwrap().count,1);
        assert_eq!(app.world.dispensers.inventories[&d].slots[0].unwrap().item,ITEM_WATER_BUCKET);
        assert_eq!(app.drops.len(),1);
        println!("DROPPER_DISPENSER_APP_OK slots=9 delay=4 blocked=1 chest=1 world_drop=1 bucket=2 reopens=2");
    }
}

#[cfg(test)]
mod recipient_tests{
    use super::*;
    use crate::{item::{ITEM_CHEST,ITEM_SHULKER_SHELL,ITEM_WATER_BOTTLE,ITEM_GLASS_BOTTLE,
        ITEM_NETHER_WART,ITEM_BLAZE_POWDER},save::shulker_box_profile::{self,QA_SLUG},
        shulker_box::{ShulkerBoxes,BoxAnchor},block::{HOPPER,LEVER_OFF,BREWING_STAND}};
    #[test]
    fn dropper_recipients_qa_faces_observer_pending_and_save(){
        let root=std::env::temp_dir().join(format!("tc-dropper-recipient-{}",std::process::id()));
        struct Guard(std::path::PathBuf);impl Drop for Guard{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
        std::fs::create_dir(&root).unwrap();let _g=Guard(root.clone());
        let dir=root.join("mundos").join(QA_SLUG);std::fs::create_dir_all(&dir).unwrap();
        let path=dir.join(crate::shell::WORLD_SAVE_FILE);
        let items=ItemRegistry::new();let mut world=World::new(781);
        for x in 2..=13{for z in 2..=13{world.set_block_quiet(IVec3::new(x,149,z),STONE);}}
        let hp=IVec3::new(4,150,4);let bx=IVec3::new(12,150,4);let brew=IVec3::new(8,150,11);
        world.set_block_quiet(hp,HOPPER);world.set_block_quiet(brew,BREWING_STAND);
        let observe=brew+IVec3::new(0,0,-1);
        world.set_block_quiet(observe,crate::observer::block(1,false));
        let mut boxes=ShulkerBoxes::default();let mut craft=[Some(ItemStack::new(&items,ITEM_SHULKER_SHELL,1)),
            Some(ItemStack::new(&items,ITEM_CHEST,1)),Some(ItemStack::new(&items,ITEM_SHULKER_SHELL,1))];
        let mut box_stack=Some(boxes.craft_packed(&mut craft,&items).unwrap());
        let box_id=boxes.place_from_slot(&mut world,bx,&mut box_stack,&items).unwrap();
        let source=|p:IVec3|p+IVec3::new(0,0,1);
        let controls=[source(hp)+IVec3::new(-1,0,0),source(bx)+IVec3::new(1,0,0),source(brew)+IVec3::new(1,0,0)];
        for (p,item) in [(hp,ITEM_STONE),(bx,ITEM_DIAMOND),(brew,ITEM_WATER_BOTTLE)]{
            let at=source(p);world.set_block_quiet(at,dispenser::block(dispenser::State{kind:Kind::Dropper,facing:0,triggered:false}));
            world.dispensers.inventories.get_mut(&at).unwrap().slots[0]=Some(ItemStack::new(&items,item,if p==brew{1}else{2}));
        }
        for p in controls{world.set_block_quiet(p,LEVER_OFF);}
        let feet=Vec3::new(8.5,150.,8.5);
        let player=save::PlayerSave::new(feet,0.,-0.1,feet,SurvivalState::new());
        let inner=save::game_to_bytes(&world,Some(&player),&HashMap::new());
        assert_eq!(save::save_version_of(&inner),Some(70));
        let file=shulker_box_profile::seal(&inner,&boxes,&[],&items).unwrap();
        assert_eq!(save::save_version_of(&file),Some(36));std::fs::write(&path,file).unwrap();
        let entry=WorldEntry{name:"QA".into(),slug:QA_SLUG.into(),dir:dir.clone(),save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None};
        let mut app=App::build(AudioEngine::silent_for_test);
        app.load_save_in_preview_scopes(&path,None,Some(&root)).unwrap();app.current_world=Some(entry.clone());
        assert!(app.streamer.is_active(ChunkPos::from_world(hp.x,hp.z)));
        app.tech.ensure_kinetic(hp);
        // Four occupied physical slots force insertion into the fifth
        // (stored by the existing QA hopper extension, v37).
        let full=Some(ItemStack::new(&app.items,ITEM_DIAMOND,64));
        app.tech.kinetic.nodes.get_mut(&hp).unwrap().store_hopper_slots_qa([full,full,full,full,None]);
        let pulse=|a:&mut App,p:IVec3|{
            assert_eq!(a.redstone.toggle_lever(&mut a.world,p),Some(true));a.tick_scoped_redstone(0.);
            for _ in 0..4{a.tick_scoped_redstone(0.05);}
            assert_eq!(a.redstone.toggle_lever(&mut a.world,p),Some(false));a.tick_scoped_redstone(0.);
        };
        pulse(&mut app,controls[0]);
        assert_eq!(app.tech.kinetic.nodes[&hp].hopper_slots_qa()[4].unwrap().count,1);
        assert_eq!(app.world.dispensers.inventories[&source(hp)].slots[0].unwrap().count,1);
        let full_stone=Some(ItemStack::new(&app.items,ITEM_STONE,64));
        app.tech.kinetic.nodes.get_mut(&hp).unwrap().store_hopper_slots_qa([full,full,full,full,full_stone]);
        pulse(&mut app,controls[0]);assert_eq!(app.world.dispensers.inventories[&source(hp)].slots[0].unwrap().count,1);
        // Restore only the test's synthetic filler, keep the actual inserted item.
        app.tech.kinetic.nodes.get_mut(&hp).unwrap().store_hopper_slots_qa([full,full,full,full,Some(ItemStack::new(&app.items,ITEM_STONE,1))]);
        pulse(&mut app,controls[1]);
        let anchor=BoxAnchor{dimension:app.world.dimension,pos:bx};
        assert_eq!(app.shulker_session.as_ref().unwrap().boxes.contents(box_id).unwrap().slots[0].unwrap().count,1);
        assert_eq!(app.world.dispensers.inventories[&source(bx)].slots[0].unwrap().count,1);
        app.shulker_session.as_mut().unwrap().boxes.placed_chest_mut(anchor).unwrap().slots.fill(full);
        pulse(&mut app,controls[1]);assert_eq!(app.world.dispensers.inventories[&source(bx)].slots[0].unwrap().count,1);
        let shulker=app.shulker_session.as_mut().unwrap().boxes.placed_chest_mut(anchor).unwrap();
        shulker.slots=[None;27];shulker.slots[0]=Some(ItemStack::new(&app.items,ITEM_DIAMOND,1));
        pulse(&mut app,controls[2]);
        assert_eq!(app.brewing[&brew].bottles[0].unwrap().item,ITEM_WATER_BOTTLE);
        assert!(app.world.dispensers.inventories[&source(brew)].slots[0].is_none());
        // The real bottle property change reaches the observer once.
        assert_eq!(app.world.get_block(observe),crate::observer::block(1,false));
        app.tick_scoped_redstone(0.05);app.tick_scoped_redstone(0.05);
        assert_eq!(app.world.get_block(observe),crate::observer::block(1,true));
        app.tick_scoped_redstone(0.1);assert_eq!(app.world.get_block(observe),crate::observer::block(1,false));
        let above=brew+IVec3::new(0,1,0);let below=brew+IVec3::new(0,-1,0);let side=source(brew);
        let wart=ItemStack::new(&app.items,ITEM_NETHER_WART,1);
        let bottle=ItemStack::new(&app.items,ITEM_GLASS_BOTTLE,1);
        let powder=ItemStack::new(&app.items,ITEM_BLAZE_POWDER,1);
        let top_lever=above+IVec3::new(-1,0,0);
        let bottom_lever=below+IVec3::new(-1,0,0);
        for (pos,facing,lever) in [(above,5,top_lever),(below,4,bottom_lever)]{
            app.world.set_block_quiet(pos,dispenser::block(dispenser::State{kind:Kind::Dropper,facing,triggered:false}));
            app.world.set_block_quiet(lever,LEVER_OFF);
        }
        let fill=|a:&mut App,pos:IVec3,stack:ItemStack|{
            a.world.dispensers.inventories.get_mut(&pos).unwrap().slots[0]=Some(stack);
        };
        // Positive and negative tests use physically placed emitters in
        // each of the three faces, not synthetic direction flags.
        fill(&mut app,above,bottle);pulse(&mut app,top_lever);
        assert_eq!(app.world.dispensers.inventories[&above].slots[0],Some(bottle));
        fill(&mut app,side,wart);pulse(&mut app,controls[2]);
        assert_eq!(app.world.dispensers.inventories[&side].slots[0],Some(wart));
        fill(&mut app,above,wart);pulse(&mut app,top_lever);
        assert!(app.world.dispensers.inventories[&above].slots[0].is_none());
        fill(&mut app,below,wart);pulse(&mut app,bottom_lever);
        assert!(app.world.dispensers.inventories[&below].slots[0].is_none());
        fill(&mut app,below,powder);pulse(&mut app,bottom_lever);
        assert_eq!(app.world.dispensers.inventories[&below].slots[0],Some(powder));
        fill(&mut app,below,bottle);pulse(&mut app,bottom_lever);
        assert!(app.world.dispensers.inventories[&below].slots[0].is_none());
        fill(&mut app,side,bottle);pulse(&mut app,controls[2]);
        assert!(app.world.dispensers.inventories[&side].slots[0].is_none());
        fill(&mut app,side,bottle);pulse(&mut app,controls[2]);
        assert_eq!(app.world.dispensers.inventories[&side].slots[0],Some(bottle));
        assert_eq!(app.brewing[&brew].ingredient.unwrap().count,2);
        assert_eq!(app.brewing[&brew].bottles.iter().flatten().count(),3);
        app.tick_scoped_redstone(0.);app.tick_scoped_redstone(0.1);app.tick_scoped_redstone(0.1);
        assert_eq!(app.world.get_block(observe),crate::observer::block(1,false));
        // Save the pending fuel transfer before the deadline; the observer
        // must not pulse when only fuel changes after reloading.
        app.world.dispensers.inventories.get_mut(&source(brew)).unwrap().slots[0]=Some(powder);
        assert_eq!(app.redstone.toggle_lever(&mut app.world,controls[2]),Some(true));app.tick_scoped_redstone(0.);
        app.tick_scoped_redstone(0.05);app.tick_scoped_redstone(0.05);
        assert!(app.brewing[&brew].fuel.is_none());assert!(app.save_game());
        assert_eq!(save::save_version_of(&std::fs::read(&path).unwrap()),Some(37));
        let mut app=App::build(AudioEngine::silent_for_test);app.load_save_in_preview_scopes(&path,None,Some(&root)).unwrap();
        app.current_world=Some(entry);
        assert_eq!(app.tech.kinetic.nodes[&hp].hopper_slots_qa()[4].unwrap().count,1);
        assert_eq!(app.shulker_session.as_ref().unwrap().boxes.contents(box_id).unwrap().slots[0].unwrap().count,1);
        app.tick_scoped_redstone(0.05);assert!(app.brewing[&brew].fuel.is_none());
        app.tick_scoped_redstone(0.05);assert_eq!(app.brewing[&brew].fuel.unwrap().item,ITEM_BLAZE_POWDER);
        assert!(app.world.dispensers.inventories[&source(brew)].slots[0].is_none());
        for _ in 0..4{app.tick_scoped_redstone(0.05);assert_eq!(app.world.get_block(observe),crate::observer::block(1,false));}
        assert!(app.drops.is_empty());assert!(app.save_game());
        app.load_save_in_preview_scopes(&path,None,Some(&root)).unwrap();
        assert_eq!(app.brewing[&brew].fuel.unwrap().count,1);
        assert_eq!(app.world.dispensers.inventories[&source(hp)].slots[0].unwrap().count,1);
        assert_eq!(app.world.dispensers.inventories[&source(bx)].slots[0].unwrap().count,1);
        println!("DROPPER_RECIPIENTS_QA_OK hopper_slot=5 shulker=1 bottles=3 reagent=2 fuel=1 full=2 observer=1 pending=1 reopens=2 drops=0");
    }
}

#[cfg(test)]
mod projectile_app_tests{
    use super::*;
    use crate::{item::{ITEM_ARROW,ITEM_EGG,ITEM_SNOWBALL},block::{LEVER_OFF,AIR}};
    #[test]
    fn dispenser_projectiles_real_app_consumption_target_and_reopen(){
        let mut a=App::build(AudioEngine::silent_for_test);a.world=World::new(92);
        a.screen=ShellScreen::Playing;a.survival.mode=GameMode::Survival;a.grabbed=true;
        a.settings.difficulty=crate::shell::Difficulty::Peaceful;
        for x in 2..=14{for z in 2..=14{a.world.set_block_quiet(IVec3::new(x,149,z),STONE);}}
        a.player=Player::new(Vec3::new(12.5,150.,2.5));
        let p=IVec3::new(4,150,4);
        let install=|a:&mut App,p:IVec3,kind:Kind,facing:u8,item:crate::item::ItemId,n:u8|{
            a.world.set_block_quiet(p,dispenser::block(dispenser::State{kind,facing,triggered:false}));
            let lever=p+IVec3::new(0,0,-1);a.world.set_block_quiet(lever,LEVER_OFF);
            a.world.dispensers.inventories.get_mut(&p).unwrap().slots[0]=Some(ItemStack::new(&a.items,item,n));
            lever
        };
        let lever=install(&mut a,p,Kind::Dispenser,2,ITEM_ARROW,2);
        for y in 150..=152{for z in 3..=5{a.world.set_block_quiet(IVec3::new(8,y,z),STONE);}}
        let power=|a:&mut App,lever:IVec3,on:bool|{
            assert_eq!(a.redstone.toggle_lever(&mut a.world,lever),Some(on));a.tick_scoped_redstone(0.);
        };
        let charge=|a:&mut App,lever:IVec3|{
            power(a,lever,true);
            for _ in 0..3{a.tick_scoped_redstone(0.05);assert!(a.endgame.projectiles.is_empty());}
            a.tick_scoped_redstone(0.05);
        };
        let settle=|a:&mut App,targetable:bool|{
            for _ in 0..24{if a.endgame.projectiles.is_empty(){break;}a.tick_projectiles(0.05,targetable);}
            assert!(a.endgame.projectiles.is_empty());
        };
        charge(&mut a,lever);
        assert_eq!(a.endgame.projectiles.len(),1);
        assert_eq!(a.world.dispensers.inventories[&p].slots[0].unwrap().count,1);
        assert_eq!(a.endgame.projectiles[0].kind,ProjectileKind::DispenserArrow);
        assert!(a.endgame.projectiles[0].vel.x>0.);
        for _ in 0..8{a.tick_scoped_redstone(0.05);assert_eq!(a.endgame.projectiles.len(),1);}
        settle(&mut a,false);
        let arrows=|a:&App|a.drops.iter().filter(|d|d.stack.item==ITEM_ARROW).map(|d|u32::from(d.stack.count)).sum::<u32>();
        assert_eq!(arrows(&a),1);
        power(&mut a,lever,false);power(&mut a,lever,true);
        for _ in 0..2{a.tick_scoped_redstone(0.05);}
        assert!(a.endgame.projectiles.is_empty());
        let dir=std::env::temp_dir().join(format!("tc-dispenser-projectiles-{}",std::process::id()));
        struct Guard(std::path::PathBuf);impl Drop for Guard{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
        std::fs::create_dir(&dir).unwrap();let _g=Guard(dir.clone());let path=dir.join("mundo.dvxl");
        let entry=WorldEntry{name:"QA".into(),slug:"qa-projeteis-dispensador".into(),dir:dir.clone(),save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None};
        a.current_world=Some(entry.clone());assert!(a.save_game());
        let mut a=App::build(AudioEngine::silent_for_test);a.load_save_in_preview_scope(&path,None).unwrap();
        a.settings.difficulty=crate::shell::Difficulty::Peaceful;
        a.player=Player::new(Vec3::new(5.8,150.,4.5));
        let hp=a.survival.health;
        assert_eq!(arrows(&a),1);
        a.tick_scoped_redstone(0.05);assert!(a.endgame.projectiles.is_empty());
        a.tick_scoped_redstone(0.05);assert_eq!(a.endgame.projectiles.len(),1);
        assert!(a.world.dispensers.inventories[&p].slots[0].is_none());
        settle(&mut a,true);
        assert!(a.survival.health<hp);assert_eq!(arrows(&a),1);
        power(&mut a,lever,false);
        // Ambient arrow kills a mob, but no player-credit XP.
        let p2=IVec3::new(4,150,8);let l2=install(&mut a,p2,Kind::Dispenser,2,ITEM_ARROW,1);
        let mut pig=Mob::new(MobKind::Pig,Vec3::new(5.9,150.,8.5),2);pig.health=1.;
        a.mobs=vec![pig];charge(&mut a,l2);settle(&mut a,false);
        assert!(a.mobs.is_empty());assert!(a.orbs.is_empty());assert_eq!(arrows(&a),1);
        power(&mut a,l2,false);
        // Egg hits an actual mob, not an item drop. Existing hatch
        // resolver decides 0/1/4; no second attempt on later ticks.
        let pe=IVec3::new(4,150,11);let le=install(&mut a,pe,Kind::Dispenser,2,ITEM_EGG,1);
        a.mobs=vec![Mob::new(MobKind::Pig,Vec3::new(5.9,150.,11.5),3)];
        let pig_hp=a.mobs[0].health;charge(&mut a,le);
        assert_eq!(a.endgame.projectiles[0].kind,ProjectileKind::DispenserEgg);
        let expected=usize::from(crate::eggs::hatch_count(a.endgame.projectiles[0].egg_roll));
        settle(&mut a,false);assert_eq!(a.mobs[0].health,pig_hp);assert!(a.mobs[0].vel.length()>0.);
        assert_eq!(a.mobs.iter().filter(|m|m.kind==MobKind::Chicken).count(),expected);
        for _ in 0..4{a.tick_projectiles(0.05,false);}
        assert_eq!(a.mobs.iter().filter(|m|m.kind==MobKind::Chicken).count(),expected);
        assert!(a.drops.iter().all(|d|d.stack.item!=ITEM_EGG));power(&mut a,le,false);
        // Snowball uses a real projectile: Blaze loses health, the
        // ordinary target is merely knocked back. No item is ejected.
        let ps=IVec3::new(10,150,11);let ls=install(&mut a,ps,Kind::Dispenser,2,ITEM_SNOWBALL,2);
        a.mobs=vec![Mob::new(MobKind::Blaze,Vec3::new(11.9,150.,11.5),4)];
        let blaze_hp=a.mobs[0].health;charge(&mut a,ls);
        assert_eq!(a.endgame.projectiles[0].kind,ProjectileKind::DispenserSnowball);
        settle(&mut a,false);assert_eq!(a.mobs[0].health,blaze_hp-3.);power(&mut a,ls,false);
        a.mobs=vec![Mob::new(MobKind::Pig,Vec3::new(11.9,150.,11.5),5)];
        let pig_hp=a.mobs[0].health;charge(&mut a,ls);settle(&mut a,false);
        assert_eq!(a.mobs[0].health,pig_hp);assert!(a.mobs[0].vel.length()>0.);
        assert!(a.world.dispensers.inventories[&ps].slots[0].is_none());
        assert!(a.drops.iter().all(|d|d.stack.item!=ITEM_SNOWBALL));power(&mut a,ls,false);
        // Same consumable in a dropper is always a grounded item.
        let pd=IVec3::new(10,150,5);let ld=install(&mut a,pd,Kind::Dropper,2,ITEM_ARROW,1);
        power(&mut a,ld,true);for _ in 0..4{a.tick_scoped_redstone(0.05);}
        assert!(a.endgame.projectiles.is_empty());assert_eq!(arrows(&a),2);
        assert!(a.world.dispensers.inventories[&pd].slots[0].is_none());
        power(&mut a,ld,false);
        a.mobs.clear();a.current_world=Some(entry);assert!(a.save_game());
        a.load_save_in_preview_scope(&path,None).unwrap();
        assert_eq!(arrows(&a),2);assert!(a.endgame.projectiles.is_empty());
        for _ in 0..8{a.tick_scoped_redstone(0.05);a.tick_projectiles(0.05,true);}
        assert_eq!(arrows(&a),2);assert!(a.world.dispensers.inventories[&p].slots[0].is_none());
        let _=AIR;println!("DISPENSER_PROJECTILE_APP_OK arrow_wall=1 player=1 ambient_mob=1 egg=1 snowball=2 dropper=1 delay=4 pending=1 reopens=2 duplicate=0");
    }
}

#[cfg(test)]
mod general_machine_painting_tests{
    use super::*;
    use crate::{item::{ITEM_ARROW,ITEM_SNOWBALL,ITEM_PAINTING},painting::{Painting,Variant}};
    #[test]
    fn machine_projectiles_hit_painting_before_support_without_creative_owner(){
        let mut app=App::build(AudioEngine::silent_for_test);app.world=World::new(63);
        // An environmental projectile must still drop a painting while
        // the current player happens to be Creative.
        app.survival.mode=GameMode::Creative;
        let support=IVec3::new(8,150,8);app.world.set_block_quiet(support,STONE);
        let normal=IVec3::new(-1,0,0);let painting=Painting::new(support+normal,normal,&Variant{id:"test_own".into(),width:1,height:1}).unwrap();
        let p=IVec3::new(6,150,8);let lever=p+IVec3::new(0,0,-1);
        app.world.set_block_quiet(p,dispenser::block(dispenser::State{kind:Kind::Dispenser,facing:2,triggered:false}));
        app.world.set_block_quiet(lever,crate::block::LEVER_OFF);
        for (i,(item,kind)) in [(ITEM_ARROW,ProjectileKind::DispenserArrow),(ITEM_SNOWBALL,ProjectileKind::DispenserSnowball)].into_iter().enumerate(){
            assert!(app.world.place_painting(painting.clone()));
            app.world.dispensers.inventories.get_mut(&p).unwrap().slots[0]=Some(ItemStack::new(&app.items,item,1));
            assert_eq!(app.redstone.toggle_lever(&mut app.world,lever),Some(true));app.tick_scoped_redstone(0.);
            for _ in 0..4{app.tick_scoped_redstone(0.05);}
            assert_eq!(app.endgame.projectiles.len(),1);assert_eq!(app.endgame.projectiles[0].kind,kind);
            for _ in 0..8{if app.endgame.projectiles.is_empty(){break;}app.tick_projectiles(0.05,false);}
            assert!(app.endgame.projectiles.is_empty());assert!(app.world.paintings().is_empty());
            assert_eq!(app.world.get_block(support),STONE);
            assert_eq!(app.drops.iter().filter(|d|d.stack.item==ITEM_PAINTING).count(),i+1);
            assert!(app.drops.iter().all(|d|d.stack.item!=item));
            assert_eq!(app.redstone.toggle_lever(&mut app.world,lever),Some(false));app.tick_scoped_redstone(0.);
        }
        println!("GENERAL_MACHINE_PAINTING_HIT_OK arrow=1 snowball=1 drops=2 support=1 creative_owner=0");
    }
}

#[cfg(test)]
mod armor_dispenser_tests{
    use super::*;
    use crate::{armor_stand::{QA_SEED,mark_arena,Stand},item::{ITEM_IRON_HELMET,ITEM_IRON_CHESTPLATE,ITEM_IRON_BOOTS,ITEM_IRON_LEGGINGS,ITEM_STICK},enchant::Enchantment};
    #[test]
    fn armor_dispense_player_and_stand_empty_slot_fallback_and_reopen(){
        // A signed QA world must persist its real base seed, not App::build's default.
        let mut a=App::build(AudioEngine::silent_for_test);a.base_seed=QA_SEED;a.world=World::new(QA_SEED);mark_arena(&mut a.world);
        a.screen=ShellScreen::Playing;a.grabbed=true;a.survival.mode=GameMode::Creative;a.eco=None;
        let p=IVec3::new(4,150,4);let sp=IVec3::new(8,150,8);let mp=IVec3::new(4,150,12);let empty=IVec3::new(12,150,8);let eject=IVec3::new(12,150,4);
        let face=IVec3::new(1,0,0);let ctrl=IVec3::new(0,0,-1);
        let center=|at:IVec3|Vec3::new(at.x as f32+0.5,at.y as f32,at.z as f32+0.5);
        a.player=Player::new(center(p+face));
        for at in [p,sp,mp,empty,eject]{a.world.set_block_quiet(at+face+IVec3::new(0,-1,0),STONE);}
        assert!(a.world.place_armor_stand_qa(Stand::new(center(sp+face),0.).unwrap(),a.player.aabb()));
        let named=|a:&App,item|{let mut st=ItemStack::new(&a.items,item,1);st.durability=st.durability.map(|d|d-7);st.name=crate::item::ItemName::new("Armadura QA");st.enchants.set(Enchantment::Protection,2);st};
        let helmet=named(&a,ITEM_IRON_HELMET);let chest=named(&a,ITEM_IRON_CHESTPLATE);let boots=named(&a,ITEM_IRON_BOOTS);let leggings=named(&a,ITEM_IRON_LEGGINGS);
        let backpack=ItemStack::new(&a.items,ITEM_STICK,2);a.survival.inventory.slots[0]=Some(backpack);
        for (at,kind,stack) in [(p,Kind::Dispenser,helmet),(sp,Kind::Dispenser,chest),(mp,Kind::Dispenser,leggings),(empty,Kind::Dispenser,boots),(eject,Kind::Dropper,boots)]{
            a.world.set_block_quiet(at,dispenser::block(dispenser::State{kind,facing:2,triggered:false}));a.world.set_block_quiet(at+ctrl,LEVER_OFF);
            a.world.dispensers.inventories.get_mut(&at).unwrap().slots[0]=Some(stack);
        }
        let pulse=|a:&mut App,at|{assert_eq!(a.redstone.toggle_lever(&mut a.world,at+ctrl),Some(true));a.tick_scoped_redstone(0.);for _ in 0..4{a.tick_scoped_redstone(0.05);}};
        let reset=|a:&mut App,at|{assert_eq!(a.redstone.toggle_lever(&mut a.world,at+ctrl),Some(false));a.tick_scoped_redstone(0.);};
        // Real save mid-pulse; equipment not applied before tick four.
        assert_eq!(a.redstone.toggle_lever(&mut a.world,p+ctrl),Some(true));a.tick_scoped_redstone(0.);for _ in 0..2{a.tick_scoped_redstone(0.05);}
        assert!(a.survival.armor[0].is_none());assert_eq!(a.world.dispensers.inventories[&p].slots[0],Some(helmet));
        let dir=std::env::temp_dir().join(format!("tc-qa-armor-dispenser-{}",std::process::id()));
        struct Guard(std::path::PathBuf);impl Drop for Guard{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
        std::fs::create_dir(&dir).unwrap();let _guard=Guard(dir.clone());let path=dir.join("mundo.dvxl");
        let entry=WorldEntry{name:"QA".into(),slug:"qa-armor-dispenser".into(),dir:dir.clone(),save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None};
        a.current_world=Some(entry.clone());assert!(a.save_game(),"{}",a.error_message);a.load_save_in_preview_scope(&path,None).unwrap();a.eco=None;
        assert_eq!((a.base_seed,a.world.seed),(QA_SEED,QA_SEED));assert!(crate::armor_stand::qa_scope(&a.world));
        assert_eq!(a.world.armor_stands()[0].pos,center(sp+face));assert!(a.world.is_resident(sp+face));
        a.tick_scoped_redstone(0.05);assert!(a.survival.armor[0].is_none());a.tick_scoped_redstone(0.05);
        assert_eq!(a.survival.armor[0],Some(helmet));assert!(a.world.dispensers.inventories[&p].slots[0].is_none());assert!(a.drops.is_empty());
        assert!(a.survival.mode.is_creative());assert_eq!(a.survival.inventory.slots[0],Some(backpack));
        // The occupied helmet slot must not be swapped or discarded. Java
        // default fallback dispenses the second exact item into the world.
        let helmet2=ItemStack{durability:Some(13),..helmet};a.world.dispensers.inventories.get_mut(&p).unwrap().slots[0]=Some(helmet2);
        reset(&mut a,p);pulse(&mut a,p);assert_eq!(a.survival.armor[0],Some(helmet));assert_eq!(a.drops[0].stack,helmet2);
        pulse(&mut a,sp);assert_eq!(a.world.armor_stands()[0].armor[1],Some(chest));assert!(a.world.dispensers.inventories[&sp].slots[0].is_none());
        let chest2=ItemStack{durability:Some(17),..chest};a.world.dispensers.inventories.get_mut(&sp).unwrap().slots[0]=Some(chest2);
        reset(&mut a,sp);pulse(&mut a,sp);assert_eq!(a.world.armor_stands()[0].armor[1],Some(chest));assert_eq!(a.drops[1].stack,chest2);
        // Unsupported living target: retain, never pretend to equip or fall
        // back past the mob. Known empty cell: normal item ejection.
        a.mobs.push(Mob::new(MobKind::Zombie,center(mp+face),101));pulse(&mut a,mp);
        assert_eq!(a.world.dispensers.inventories[&mp].slots[0],Some(leggings));assert_eq!(a.drops.len(),2);
        pulse(&mut a,empty);assert_eq!(a.drops[2].stack,boots);assert!(a.world.dispensers.inventories[&empty].slots[0].is_none());
        // Global ordering of two equally eligible cross-type recipients is
        // not represented: conservative retention, no invented assignment.
        a.player=Player::new(center(sp+face));
        a.world.dispensers.inventories.get_mut(&sp).unwrap().slots[0]=Some(leggings);
        reset(&mut a,sp);pulse(&mut a,sp);
        assert_eq!(a.world.dispensers.inventories[&sp].slots[0],Some(leggings));
        assert!(a.survival.armor[2].is_none()&&a.world.armor_stands()[0].armor[2].is_none());assert_eq!(a.drops.len(),3);
        // Same boots and an empty player slot, but ejetor has no equip action.
        a.player=Player::new(center(eject+face));pulse(&mut a,eject);assert!(a.survival.armor[3].is_none());assert_eq!(a.drops[3].stack,boots);
        assert_eq!(a.survival.inventory.slots[0],Some(backpack));assert_eq!(a.drops.len(),4);
        a.current_world=Some(entry);assert!(a.save_game(),"{}",a.error_message);a.load_save_in_preview_scope(&path,None).unwrap();
        assert_eq!((a.base_seed,a.world.seed),(QA_SEED,QA_SEED));assert!(crate::armor_stand::qa_scope(&a.world));
        for _ in 0..8{a.tick_scoped_redstone(0.05);}
        assert_eq!(a.survival.armor[0],Some(helmet));assert_eq!(a.world.armor_stands()[0].armor[1],Some(chest));assert!(a.survival.armor[3].is_none());
        assert_eq!(a.survival.inventory.slots[0],Some(backpack));assert_eq!(a.world.dispensers.inventories[&mp].slots[0],Some(leggings));
        assert_eq!(a.drops.iter().filter(|d|d.stack==helmet2).count(),1);assert_eq!(a.drops.iter().filter(|d|d.stack==chest2).count(),1);assert_eq!(a.drops.iter().filter(|d|d.stack==boots).count(),2);assert_eq!(a.drops.len(),4);
        println!("DISPENSER_ARMOR_APP_OK player=1 stand=1 occupied_drop=2 empty_drop=1 unmodeled_retained=1 ambiguous_retained=1 dropper=1 named_enchanted=1 pending=1 reopens=2 duplicate=0");
    }
}

#[cfg(test)]
mod elytra_dispenser_tests {
    use super::*;
    use crate::{armor_stand::{QA_SEED,mark_arena,Stand},item::{ITEM_ELYTRA,ITEM_IRON_CHESTPLATE,ITEM_STICK},enchant::Enchantment};
    #[test]
    fn elytra_equips_empty_chest_slot_not_inventory_and_preserves_wear_in_save() {
        let mut a=App::build(AudioEngine::silent_for_test);a.base_seed=QA_SEED;a.world=World::new(QA_SEED);mark_arena(&mut a.world);
        a.screen=ShellScreen::Playing;a.grabbed=true;a.survival.mode=GameMode::Survival;a.eco=None;
        let ps=[IVec3::new(4,150,4),IVec3::new(8,150,8),IVec3::new(12,150,4),IVec3::new(4,150,12)];
        let face=IVec3::new(1,0,0);let ctrl=IVec3::new(0,0,-1);let target=ps.map(|p|p+face);
        let pos=|p:IVec3|Vec3::new(p.x as f32+0.5,p.y as f32,p.z as f32+0.5);
        a.player=Player::new(pos(target[0]));
        for p in target {a.world.set_block_quiet(p+IVec3::new(0,-1,0),STONE);}
        assert!(a.world.place_armor_stand_qa(Stand::new(pos(target[1]),0.).unwrap(),a.player.aabb()));
        let sticks=ItemStack::new(&a.items,ITEM_STICK,64);a.survival.inventory.slots.fill(Some(sticks));
        let mut wings=ItemStack::new(&a.items,ITEM_ELYTRA,1);wings.durability=Some(1);
        wings.name=crate::item::ItemName::new("Elitros gastos");wings.enchants.set(Enchantment::Unbreaking,2);
        let stand_wings=ItemStack{durability:Some(101),..wings};
        let ordinary=ItemStack{durability:Some(432),..wings};
        assert_eq!(a.items.get(ITEM_ELYTRA).unwrap().armor.unwrap().slot,crate::item::ArmorSlot::Chestplate);
        for p in ps {
            a.world.set_block_quiet(p,dispenser::block(dispenser::State{kind:Kind::Dispenser,facing:2,triggered:false}));
            a.world.set_block_quiet(p+ctrl,LEVER_OFF);
        }
        let put=|a:&mut App,p,stack|{a.world.dispensers.inventories.get_mut(&p).unwrap().slots[0]=Some(stack);};
        let power=|a:&mut App,p,on|{assert_eq!(a.redstone.toggle_lever(&mut a.world,p+ctrl),Some(on));a.tick_scoped_redstone(0.);};
        let pulse=|a:&mut App,p|{power(a,p,true);for _ in 0..4 {a.tick_scoped_redstone(0.05);}};
        for (p,s) in ps.into_iter().take(3).zip([wings,stand_wings,ordinary]){put(&mut a,p,s);power(&mut a,p,true);}
        for _ in 0..2 {a.tick_scoped_redstone(0.05);}
        assert!(a.survival.armor[1].is_none()&&a.world.armor_stands()[0].armor[1].is_none()&&a.drops.is_empty());
        let dir=std::env::temp_dir().join(format!("tc-qa-elytra-dispenser-{}",std::process::id()));
        struct Guard(std::path::PathBuf);impl Drop for Guard{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
        std::fs::create_dir(&dir).unwrap();let _guard=Guard(dir.clone());let path=dir.join("mundo.dvxl");
        let entry=WorldEntry{name:"QA".into(),slug:"qa-elytra-dispenser".into(),dir:dir.clone(),save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None};
        a.current_world=Some(entry.clone());assert!(a.save_game(),"{}",a.error_message);
        a.load_save_in_preview_scope(&path,None).unwrap();a.eco=None;assert!(crate::armor_stand::qa_scope(&a.world));
        a.tick_scoped_redstone(0.05);assert!(a.survival.armor[1].is_none()&&a.drops.is_empty());
        a.tick_scoped_redstone(0.05);
        assert_eq!(a.survival.armor[1],Some(wings));assert!(!a.elytra_equipped_usable());
        assert_eq!(a.world.armor_stands()[0].armor[1],Some(stand_wings));
        assert_eq!(a.survival.inventory.slots,[Some(sticks);36]);assert_eq!(a.drops.len(),1);assert_eq!(a.drops[0].stack,ordinary);
        // An occupied chest slot refuses replacement; default item ejection retains exact components.
        let replacement=ItemStack{durability:Some(331),..wings};
        power(&mut a,ps[0],false);put(&mut a,ps[0],replacement);pulse(&mut a,ps[0]);
        assert_eq!(a.survival.armor[1],Some(wings));assert_eq!(a.drops.len(),2);assert_eq!(a.drops[1].stack,replacement);
        let chestplate=ItemStack::new(&a.items,ITEM_IRON_CHESTPLATE,1);a.survival.armor[1]=Some(chestplate);
        power(&mut a,ps[0],false);put(&mut a,ps[0],replacement);pulse(&mut a,ps[0]);
        assert_eq!(a.survival.armor[1],Some(chestplate));assert_eq!(a.drops.len(),3);assert_eq!(a.drops[2].stack,replacement);
        // Zero durability is not a valid stored stack in TechCraft. The
        // corrupted in-memory input is rejected, never consumed or ejected;
        // remaining durability one is legal equipment, but prevents flight.
        a.player=Player::new(pos(target[3]));a.survival.armor[1]=None;
        let invalid=ItemStack{durability:Some(0),..wings};put(&mut a,ps[3],invalid);pulse(&mut a,ps[3]);
        assert_eq!(a.world.dispensers.inventories[&ps[3]].slots[0],Some(invalid));
        assert!(a.survival.armor[1].is_none());assert_eq!(a.drops.len(),3);
        power(&mut a,ps[3],false);let usable=ItemStack{durability:Some(2),..wings};put(&mut a,ps[3],usable);pulse(&mut a,ps[3]);
        assert_eq!(a.survival.armor[1],Some(usable));assert!(a.elytra_equipped_usable());
        a.current_world=Some(entry);assert!(a.save_game(),"{}",a.error_message);
        a.load_save_in_preview_scope(&path,None).unwrap();a.eco=None;
        for _ in 0..8{a.tick_scoped_redstone(0.05);}
        assert_eq!(a.survival.armor[1],Some(usable));assert!(a.elytra_equipped_usable());assert_eq!(a.survival.inventory.slots,[Some(sticks);36]);
        assert_eq!(a.world.armor_stands()[0].armor[1],Some(stand_wings));assert!(ps.into_iter().all(|p|a.world.dispensers.inventories[&p].slots[0].is_none()));
        assert_eq!(a.drops.len(),3);assert_eq!(a.drops.iter().filter(|d|d.stack==ordinary).count(),1);
        assert_eq!(a.drops.iter().filter(|d|d.stack==replacement).count(),2);
        println!("DISPENSER_ELYTRA_APP_OK player=2 stand=1 full_inventory=1 occupied=2 empty_drop=1 worn_1=1 usable_2=1 invalid_0_retained=1 exact=1 reopens=2 duplicate=0");
    }
}
