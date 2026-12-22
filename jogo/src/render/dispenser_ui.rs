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
    // Machine-owned tool transaction reuses the approved animal interactions
    // (including Unbreaking). The temporary inventory is not the player and
    // the random ticket comes from the already persisted dispenser sequence.
    fn dispense_shears(&mut self,target:IVec3,tool:ItemStack,random:u64)->Option<Option<ItemStack>>{
        if tool.count!=1||tool.durability.unwrap_or(0)==0{return None;}
        let mut carrier=SurvivalState::new();carrier.mode=GameMode::Survival;
        carrier.use_counter=random>>1;carrier.inventory.slots[0]=Some(tool);carrier.inventory.selected=0;
        // The audited Java 1.21.1 activation tries the hive before a living
        // entity, and gives emergency release no player attacker.
        if crate::bee::HivePose::from_id(self.world.get_block(target)).is_some_and(|h|h.full){
            let mut colony=std::mem::take(&mut self.world.bees);
            let harvested=colony.harvest_dispenser(&mut self.world,target);self.world.bees=colony;
            if !harvested{return None;}
            damage_held_tool(&mut carrier,&self.items);
            self.drops.push(DroppedItem::from_block(ItemStack::new(&self.items,crate::item::ITEM_HONEYCOMB,crate::bee::QA_SHEAR_COUNT),target));
            self.queue_affected(target);self.redstone.notify(target);
            return Some(carrier.inventory.slots[0]);
        }
        if self.eco.is_some(){return None;}
        let min=Vec3::new(target.x as f32,target.y as f32,target.z as f32);
        let box_=crate::math::Aabb{min,max:min+Vec3::new(1.,1.,1.)};
        let capacity=self.mobs.iter().filter(|m|m.farm_kept).count()<crate::farm_save::CAP;
        for mob in &mut self.mobs{
            if !(mob.farm_kept||capacity)||!mob.aabb().intersects(box_){continue;}
            let loot=if mob.kind==MobKind::Sheep{
                crate::shearing::shear_held(mob,&mut carrier,&self.items).map(|c|c.wool)
            }else if mob.kind.is_mooshroom(){crate::mooshroom::shear(mob,&mut carrier,&self.items)}else{None};
            if let Some(loot)=loot{
                mob.farm_kept=true;self.farm_active=true;
                self.drops.push(DroppedItem::new(loot,mob.pos+Vec3::new(0.,0.6,0.),Vec3::new(0.,2.,0.)));
                return Some(carrier.inventory.slots[0]);
            }
        }
        None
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
            let mut worn_tool=None;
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
                    }else if one.item==crate::item::ITEM_GLASS_BOTTLE{
                        if crate::bee::HivePose::from_id(self.world.get_block(target)).is_some_and(|h|h.full){
                            let mut colony=std::mem::take(&mut self.world.bees);
                            let harvested=colony.harvest_dispenser(&mut self.world,target);self.world.bees=colony;
                            if harvested{
                                replacement=Some(crate::item::ITEM_HONEY_BOTTLE);
                                self.queue_affected(target);self.redstone.notify(target);true
                            }else{false}
                        }else if crate::block::is_water(self.world.get_block(target)){
                            // Fluids in the water tag, including moving water,
                            // fill bottles without draining any voxel.
                            replacement=Some(crate::item::ITEM_WATER_BOTTLE);true
                        }else{
                            // Java's unsuccessful bottle action falls back
                            // to ordinary ejection, unlike bone meal/shears.
                            self.drops.push(dispenser::ejection(one,p,state.facing,random));true
                        }
                    }else if one.item==crate::item::ITEM_SHEARS{
                        worn_tool=self.dispense_shears(target,one,random);worn_tool.is_some()
                    }else if matches!(one.item,ITEM_STONE|ITEM_COBBLESTONE|ITEM_DIRT|ITEM_DIAMOND|ITEM_REDSTONE|ITEM_STICK){
                        self.drops.push(dispenser::ejection(one,p,state.facing,random));true
                    }else{false}
                }
            };
            if used{
                let inv=self.world.dispensers.inventories.get_mut(&p).unwrap();
                if let Some(tool)=worn_tool{inv.slots[slot]=tool;}else{inv.consume(slot);}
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
mod shears_dispenser_tests{
    use super::*;
    use crate::{item::{ITEM_SHEARS,ITEM_RED_MUSHROOM},dye_palette::DyeColor,breeding::AnimalAge};
    #[test]
    fn machine_shears_one_adult_in_front_and_persists_tool(){
        let mut a=App::build(AudioEngine::silent_for_test);a.world=World::new(93);
        a.screen=ShellScreen::Playing;a.grabbed=true;a.survival.mode=GameMode::Creative;
        a.player=Player::new(Vec3::new(12.5,151.,2.5));a.eco=None;
        let p=IVec3::new(4,150,4);let lever=p+IVec3::new(0,0,-1);
        a.world.set_block_quiet(p,dispenser::block(dispenser::State{kind:Kind::Dispenser,facing:2,triggered:false}));
        a.world.set_block_quiet(lever,LEVER_OFF);
        let original=ItemStack{durability:Some(2),name:crate::item::ItemName::new("Tesoura QA"),..ItemStack::new(&a.items,ITEM_SHEARS,1)};
        a.world.dispensers.inventories.get_mut(&p).unwrap().slots[0]=Some(original);
        let player=ItemStack::new(&a.items,ITEM_SHEARS,1);a.survival.inventory.slots[0]=Some(player);
        let mut baby=Mob::new(MobKind::Sheep,Vec3::new(5.5,150.,4.5),91);
        baby.breeding=AnimalAge::Juvenile{until:1000};baby.farm_kept=true;let babyid=baby.id;
        let mut sheep=Mob::new(MobKind::Sheep,Vec3::new(5.5,150.,4.5),93);sheep.restore_wool_color(DyeColor::Blue);let sheepid=sheep.id;
        let mushroom=Mob::new(MobKind::MooshroomRed,Vec3::new(5.5,150.,4.5),95);let mushroomid=mushroom.id;
        let mut outside=Mob::new(MobKind::Sheep,Vec3::new(7.5,150.,4.5),97);outside.farm_kept=true;let outid=outside.id;
        a.mobs=vec![baby,sheep,mushroom,outside];
        let pulse=|a:&mut App|{assert_eq!(a.redstone.toggle_lever(&mut a.world,lever),Some(true));a.tick_scoped_redstone(0.);for _ in 0..4{a.tick_scoped_redstone(0.05);}};
        let unpower=|a:&mut App|{assert_eq!(a.redstone.toggle_lever(&mut a.world,lever),Some(false));a.tick_scoped_redstone(0.);};
        pulse(&mut a);assert_eq!(a.world.dispensers.inventories[&p].slots[0],Some(ItemStack{durability:Some(1),..original}));
        assert!(a.mobs[1].is_sheared());assert_eq!(a.mobs[2].kind,MobKind::MooshroomRed);assert!(!a.mobs[0].is_sheared()&&!a.mobs[3].is_sheared());
        assert_eq!(a.drops.len(),1);assert_eq!(a.drops[0].stack.item,DyeColor::Blue.wool());assert!((1..=3).contains(&a.drops[0].stack.count));let wool=a.drops[0].stack.count;
        for _ in 0..8{a.tick_scoped_redstone(0.05);}assert_eq!(a.drops.len(),1);assert_eq!(a.survival.inventory.slots[0],Some(player));
        // Pending second pulse is saved halfway through its four-tick delay.
        unpower(&mut a);assert_eq!(a.redstone.toggle_lever(&mut a.world,lever),Some(true));a.tick_scoped_redstone(0.);
        for _ in 0..2{a.tick_scoped_redstone(0.05);}a.mobs[2].farm_kept=true;
        let dir=std::env::temp_dir().join(format!("tc-qa-shears-dispenser-{}",std::process::id()));
        struct Guard(std::path::PathBuf);impl Drop for Guard{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
        std::fs::create_dir(&dir).unwrap();let _guard=Guard(dir.clone());let path=dir.join("mundo.dvxl");
        let entry=WorldEntry{name:"QA".into(),slug:"qa-shears-dispenser".into(),dir:dir.clone(),save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None};
        a.current_world=Some(entry.clone());assert!(a.save_game(),"{}",a.error_message);a.load_save_in_preview_scope(&path,None).unwrap();a.eco=None;
        assert!(a.mobs.iter().find(|m|m.id==sheepid).unwrap().is_sheared());
        a.tick_scoped_redstone(0.05);assert_eq!(a.world.dispensers.inventories[&p].slots[0],Some(ItemStack{durability:Some(1),..original}));
        a.tick_scoped_redstone(0.05);assert!(a.world.dispensers.inventories[&p].slots[0].is_none());
        assert_eq!(a.mobs.iter().find(|m|m.id==mushroomid).unwrap().kind,MobKind::Cow);
        for id in [babyid,outid]{assert!(!a.mobs.iter().find(|m|m.id==id).unwrap().is_sheared());}
        let total=|a:&App,i|a.drops.iter().filter(|d|d.stack.item==i).map(|d|d.stack.count).sum::<u8>();
        assert_eq!(total(&a,ITEM_RED_MUSHROOM),5);assert_eq!(total(&a,DyeColor::Blue.wool()),wool);
        // A new tool should not wear if only a juvenile, shorn sheep, cow or outside animal remains.
        a.world.dispensers.inventories.get_mut(&p).unwrap().slots[0]=Some(original);
        unpower(&mut a);pulse(&mut a);assert_eq!(a.world.dispensers.inventories[&p].slots[0],Some(original));
        a.current_world=Some(entry);assert!(a.save_game(),"{}",a.error_message);a.load_save_in_preview_scope(&path,None).unwrap();
        for _ in 0..8{a.tick_scoped_redstone(0.05);}assert_eq!(total(&a,ITEM_RED_MUSHROOM),5);assert_eq!(total(&a,DyeColor::Blue.wool()),wool);
        assert_eq!(a.world.dispensers.inventories[&p].slots[0],Some(original));assert_eq!(a.survival.inventory.slots[0],Some(player));
        println!("DISPENSER_SHEARS_APP_OK sheep=1 mooshroom=1 wool_color=1 tool_broke=1 juvenile=0 outside=0 ineffective_wear=0 player_unchanged=1 reopens=2 duplicate=0");
    }
    #[test]
    fn machine_shears_full_hive_before_animal_without_anger(){
        use crate::bee::{HivePose,Phase};
        let mut a=App::build(AudioEngine::silent_for_test);a.world=World::new(94);
        a.screen=ShellScreen::Playing;a.grabbed=true;a.survival.mode=GameMode::Creative;
        a.player=Player::new(Vec3::new(12.5,151.,2.5));a.eco=None;
        let p=IVec3::new(6,150,6);let hive=p+IVec3::new(1,0,0);let lever=p+IVec3::new(0,0,-1);
        let pose=HivePose{nest:false,facing:2,full:true};a.world.set_block_quiet(hive,pose.id());
        assert!(a.world.bees.add_inside_qa(hive));assert!(a.world.bees.add_inside_qa(hive));
        a.world.bees.bees[0].nectar=true;
        // A nearby sheep overlaps the target cube's broad phase; full hive wins.
        let sheep=Mob::new(MobKind::Sheep,Vec3::new(7.5,150.,6.5),71);a.mobs.push(sheep);
        a.world.set_block_quiet(p,dispenser::block(dispenser::State{kind:Kind::Dispenser,facing:2,triggered:false}));a.world.set_block_quiet(lever,LEVER_OFF);
        let tool=ItemStack{durability:Some(4),..ItemStack::new(&a.items,ITEM_SHEARS,1)};
        a.world.dispensers.inventories.get_mut(&p).unwrap().slots[0]=Some(tool);
        assert_eq!(a.redstone.toggle_lever(&mut a.world,lever),Some(true));a.tick_scoped_redstone(0.);for _ in 0..4{a.tick_scoped_redstone(0.05);}
        assert_eq!(a.world.get_block(hive),HivePose{full:false,..pose}.id());assert_eq!(a.world.bees.hives[&hive].honey,0);
        assert_eq!(a.world.bees.bees.len(),2);assert!(a.world.bees.bees.iter().all(|b|b.phase==Phase::Seek&&b.hive==Some(hive)));
        assert!(a.world.bees.bees[0].nectar);assert!(!a.mobs[0].is_sheared());
        assert_eq!(a.world.dispensers.inventories[&p].slots[0],Some(ItemStack{durability:Some(3),..tool}));
        assert_eq!(a.drops.len(),1);assert_eq!(a.drops[0].stack.item,crate::item::ITEM_HONEYCOMB);assert_eq!(a.drops[0].stack.count,3);
        // Holding high does not cut another time, and a low-honey hive without
        // a valid living target does not consume durability on the next pulse.
        a.mobs.clear();for _ in 0..8{a.tick_scoped_redstone(0.05);}
        assert_eq!(a.redstone.toggle_lever(&mut a.world,lever),Some(false));a.tick_scoped_redstone(0.);
        assert_eq!(a.redstone.toggle_lever(&mut a.world,lever),Some(true));a.tick_scoped_redstone(0.);for _ in 0..4{a.tick_scoped_redstone(0.05);}
        assert_eq!(a.world.dispensers.inventories[&p].slots[0],Some(ItemStack{durability:Some(3),..tool}));assert_eq!(a.drops.len(),1);
        println!("DISPENSER_HIVE_SHEARS_OK combs=3 bees=2 emergency=1 angry=0 precedence=1 nectar=1 ineffective_wear=0");
    }
}

#[cfg(test)]
mod bottle_dispenser_tests{
    use super::*;
    use crate::{block::{WATER,WATER_FLOWING,STONE,LAVA},item::{ITEM_GLASS_BOTTLE,ITEM_WATER_BOTTLE,ITEM_HONEY_BOTTLE},bee::{HivePose,Phase}};
    #[test]
    fn machine_bottles_water_hive_fallback_and_overflow_reopen(){
        let mut a=App::build(AudioEngine::silent_for_test);a.world=World::new(95);
        a.screen=ShellScreen::Playing;a.grabbed=true;a.survival.mode=GameMode::Creative;
        a.player=Player::new(Vec3::new(12.5,151.,2.5));a.eco=None;
        let p=IVec3::new(4,150,4);let flow=IVec3::new(8,150,4);let overflow=IVec3::new(12,150,4);
        let stone=IVec3::new(4,150,8);let lava=IVec3::new(8,150,8);let dropper=IVec3::new(12,150,8);
        let hive=IVec3::new(4,150,12);let face=IVec3::new(1,0,0);let control=IVec3::new(0,0,-1);
        let pose=HivePose{nest:false,facing:2,full:true};
        for (at,kind,block,count) in [(p,Kind::Dispenser,WATER,1),(flow,Kind::Dispenser,WATER_FLOWING,2),(overflow,Kind::Dispenser,WATER,2),
            (stone,Kind::Dispenser,STONE,1),(lava,Kind::Dispenser,LAVA,1),(dropper,Kind::Dropper,WATER,1),(hive,Kind::Dispenser,pose.id(),1)]{
            a.world.set_block_quiet(at+face,block);a.world.set_block_quiet(at+control,LEVER_OFF);
            a.world.set_block_quiet(at,dispenser::block(dispenser::State{kind,facing:2,triggered:false}));
            let slots=&mut a.world.dispensers.inventories.get_mut(&at).unwrap().slots;
            slots[0]=Some(ItemStack::new(&a.items,ITEM_GLASS_BOTTLE,count));
            if at==overflow{*slots=[Some(ItemStack::new(&a.items,ITEM_GLASS_BOTTLE,2));9];}
        }
        assert!(a.world.bees.add_inside_qa(hive+face));
        let pulse=|a:&mut App,at|{assert_eq!(a.redstone.toggle_lever(&mut a.world,at+control),Some(true));a.tick_scoped_redstone(0.);for _ in 0..4{a.tick_scoped_redstone(0.05);}};
        let count=|a:&App,at,item|a.world.dispensers.inventories[&at].slots.iter().flatten().filter(|s|s.item==item).map(|s|s.count).sum::<u8>();
        for at in [p,flow,overflow,stone,lava,dropper]{pulse(&mut a,at);}
        assert_eq!(count(&a,p,ITEM_WATER_BOTTLE),1);assert_eq!(count(&a,p,ITEM_GLASS_BOTTLE),0);
        assert_eq!(count(&a,flow,ITEM_WATER_BOTTLE),1);assert_eq!(count(&a,flow,ITEM_GLASS_BOTTLE),1);
        assert_eq!(count(&a,overflow,ITEM_WATER_BOTTLE),0);assert_eq!(count(&a,overflow,ITEM_GLASS_BOTTLE),17);
        let total=|a:&App,item|a.drops.iter().filter(|d|d.stack.item==item).map(|d|d.stack.count).sum::<u8>();
        assert_eq!(total(&a,ITEM_WATER_BOTTLE),1);assert_eq!(total(&a,ITEM_GLASS_BOTTLE),3);
        for at in [stone,lava,dropper]{assert_eq!(count(&a,at,ITEM_GLASS_BOTTLE),0);}
        assert_eq!(a.world.get_block(p+face),WATER);assert_eq!(a.world.get_block(flow+face),WATER_FLOWING);assert_eq!(a.world.get_block(dropper+face),WATER);
        // Save in the middle of the honey pulse; no premature bottle or anger.
        assert_eq!(a.redstone.toggle_lever(&mut a.world,hive+control),Some(true));a.tick_scoped_redstone(0.);for _ in 0..2{a.tick_scoped_redstone(0.05);}
        assert_eq!(a.world.bees.hives[&(hive+face)].honey,5);assert_eq!(a.world.bees.bees[0].phase,Phase::Inside);
        let dir=std::env::temp_dir().join(format!("tc-qa-bottle-dispenser-{}",std::process::id()));
        struct Guard(std::path::PathBuf);impl Drop for Guard{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
        std::fs::create_dir(&dir).unwrap();let _guard=Guard(dir.clone());let path=dir.join("mundo.dvxl");
        let entry=WorldEntry{name:"QA".into(),slug:"qa-bottle-dispenser".into(),dir:dir.clone(),save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None};
        a.current_world=Some(entry.clone());assert!(a.save_game(),"{}",a.error_message);a.load_save_in_preview_scope(&path,None).unwrap();
        a.tick_scoped_redstone(0.05);assert_eq!(count(&a,hive,ITEM_GLASS_BOTTLE),1);a.tick_scoped_redstone(0.05);
        assert_eq!(count(&a,hive,ITEM_HONEY_BOTTLE),1);assert_eq!(count(&a,hive,ITEM_GLASS_BOTTLE),0);
        assert_eq!(a.world.bees.hives[&(hive+face)].honey,0);assert_eq!(a.world.bees.bees[0].phase,Phase::Seek);
        for _ in 0..8{a.tick_scoped_redstone(0.05);}assert_eq!(count(&a,hive,ITEM_HONEY_BOTTLE),1);assert_eq!(total(&a,ITEM_HONEY_BOTTLE),0);
        a.current_world=Some(entry);assert!(a.save_game(),"{}",a.error_message);a.load_save_in_preview_scope(&path,None).unwrap();
        assert_eq!(count(&a,p,ITEM_WATER_BOTTLE),1);assert_eq!(count(&a,flow,ITEM_WATER_BOTTLE),1);assert_eq!(count(&a,overflow,ITEM_GLASS_BOTTLE),17);
        assert_eq!(total(&a,ITEM_WATER_BOTTLE),1);assert_eq!(total(&a,ITEM_GLASS_BOTTLE),3);assert_eq!(count(&a,hive,ITEM_HONEY_BOTTLE),1);
        println!("DISPENSER_BOTTLE_APP_OK source=1 flowing=1 honey=1 split=1 overflow=1 fallback=2 dropper=1 reopens=2 anger=0 duplicate=0");
    }
}
