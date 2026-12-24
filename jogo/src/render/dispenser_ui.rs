use super::*;
use crate::{dispenser::{self,Kind},storage,item::click_stack_slot};
#[cfg(test)] use crate::item::{ITEM_STONE,ITEM_DIAMOND};

#[cfg(feature="qa-minecart-dispenser")]
mod minecart_scope{
    use super::*;
    pub(super) const SEED:u64=103025;
    pub(super) const SLUG:&str="qa-minecart-dispenser";
    const ROOT_MARKER:&str="qa-minecart-dispenser-root.txt";
    const WORLD_MARKER:&str="qa-minecart-dispenser-world.txt";
    const ROOT_MAGIC:&[u8]=b"TECHCRAFT QA MINECART DISPENSER ROOT 1\n";
    const WORLD_MAGIC:&[u8]=b"TECHCRAFT QA MINECART DISPENSER WORLD 1\n";
    fn real(path:&Path,dir:bool)->bool{
        let Ok(m)=path.symlink_metadata()else{return false;};
        #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return false;}}
        !m.file_type().is_symlink()&&if dir{m.is_dir()}else{m.is_file()}
    }
    fn marker(path:&Path,magic:&[u8])->bool{
        real(path,false)&&std::fs::metadata(path).is_ok_and(|m|m.len()==magic.len()as u64)
            &&std::fs::read(path).ok().as_deref()==Some(magic)
    }
    fn authorized_at(app:&App,root:&Path)->bool{
        let Some(entry)=app.current_world.as_ref()else{return false;};
        let worlds=root.join("mundos");let exact=worlds.join(SLUG);
        app.base_seed==SEED&&app.world.seed==SEED&&app.world.dimension==Dimension::Overworld
            &&entry.seed==Some(SEED)&&entry.slug==SLUG&&entry.save_path==entry.dir.join(crate::shell::WORLD_SAVE_FILE)
            &&real(root,true)&&real(&worlds,true)&&real(&entry.dir,true)&&real(&entry.save_path,false)
            &&marker(&root.join(ROOT_MARKER),ROOT_MAGIC)&&marker(&entry.dir.join(WORLD_MARKER),WORLD_MAGIC)
            &&exact.canonicalize().ok().zip(entry.dir.canonicalize().ok()).is_some_and(|(a,b)|a==b)
    }
    #[cfg(test)]
    thread_local!{static TEST_ROOT:std::cell::RefCell<Option<std::path::PathBuf>>=const{std::cell::RefCell::new(None)};}
    pub(super) fn authorized(app:&App)->bool{
        #[cfg(test)]
        if let Some(value)=TEST_ROOT.with(|cell|cell.borrow().as_ref().map(|root|authorized_at(app,root))){return value;}
        crate::launch_root::authenticated_general_root("T").is_some_and(|root|authorized_at(app,root))
    }
    #[cfg(test)]
    pub(super) fn begin_test_root(root:&Path)->TestRoot{
        std::fs::write(root.join(ROOT_MARKER),ROOT_MAGIC).unwrap();
        std::fs::write(root.join("mundos").join(SLUG).join(WORLD_MARKER),WORLD_MAGIC).unwrap();
        TEST_ROOT.with(|cell|{assert!(cell.borrow_mut().replace(root.to_owned()).is_none());});
        TestRoot
    }
    #[cfg(test)]
    pub(super) struct TestRoot;
    #[cfg(test)]
    impl Drop for TestRoot{fn drop(&mut self){TEST_ROOT.with(|cell|{cell.borrow_mut().take();});}}
}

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
        let allowed=|stack:ItemStack| stack.item!=crate::item::ITEM_SHULKER_BOX&&stack.shulker_box.is_none() ||
            stack.item==crate::item::ITEM_SHULKER_BOX&&stack.count==1&&crate::item::persistable_stack(stack,&self.items)
            &&stack.shulker_box.is_some_and(|id|self.shulker_session.as_ref().is_some_and(|s|s.boxes.owner(id)==Some(crate::shulker_box::BoxOwner::Packed)));
        let Some(inv)=self.world.dispensers.inventories.get_mut(&p)else{self.close_ui();return;};
        match hit{
            ChestHit::Chest(i) if shift=>{storage::shift_transfer(&mut inv.slots,i,&mut self.survival.inventory.slots,&self.items);}
            ChestHit::Inventory(i) if shift=>{
                if self.survival.inventory.slots[i].is_some_and(|s|!allowed(s)){return;}
                storage::shift_transfer(&mut self.survival.inventory.slots,i,&mut inv.slots,&self.items);
            }
            ChestHit::Chest(i)=>{
                if self.cursor_stack.is_some_and(|s|!allowed(s)){return;}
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
        if crate::block::is_chest(id)||crate::barrel::is_barrel(id){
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
            }else if from.y==p.y&&(crate::furnace::fuel_burn_secs(one.item)>0.||one.item==crate::item::ITEM_BARREL||one.item==ITEM_BUCKET&&f.fuel.is_none()){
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
                ||!crate::shulker_box::valid_optional_contents(one,&self.items){return Some(false);}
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
            if !self.streamer.is_active(ChunkPos::from_world(p.x,p.z))||!crate::shulker_box::valid_optional_contents(one,&self.items){return Some(false);}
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
        let orphaned=std::mem::take(&mut self.world.dispensers.orphaned);
        for (p,s) in orphaned {
            if s.shulker_box.is_some()&&self.drops.len()>=crate::drops::DROP_ARCHIVE_LIMIT{
                self.world.dispensers.orphaned.push((p,s));
            }else{self.drops.push(DroppedItem::from_block(s,p));}
        }
    }
    // Machine-owned tool transaction reuses the approved animal interactions
    // (including Unbreaking). The temporary inventory is not the player and
    // the random ticket comes from the already persisted dispenser sequence.
    fn machine_tool_carrier(&self,tool:ItemStack,random:u64)->Option<SurvivalState>{
        if tool.count!=1||tool.durability.unwrap_or(0)==0||!crate::shulker_box::valid_contents(tool,&self.items){return None;}
        let mut carrier=SurvivalState::new();carrier.mode=GameMode::Survival;
        carrier.use_counter=random>>1;carrier.inventory.slots[0]=Some(tool);carrier.inventory.selected=0;
        Some(carrier)
    }
    fn dispense_shears(&mut self,target:IVec3,tool:ItemStack,random:u64)->Option<Option<ItemStack>>{
        let mut carrier=self.machine_tool_carrier(tool,random)?;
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
    /// Dispenser armor transfer is not the player right-click swap.
    /// Some(false) is a known empty candidate list (Java fallback ejection).
    /// None conservatively refuses a case whose entity equipment/order is
    /// not represented by TechCraft, rather than consuming or misdirecting.
    fn equip_dispensed_armor(&mut self,target:IVec3,one:ItemStack)->Option<bool>{
        let shield=one.item==crate::item::ITEM_SHIELD;
        let armor_index=if shield{None}else{Some(self.items.get(one.item)?.armor?.slot as usize)};
        if one.count!=1||!crate::shulker_box::valid_contents(one,&self.items){return None;}
        let area=crate::math::Aabb::block(target);
        if self.mobs.iter().any(|m|m.health>0.&&m.aabb().intersects(area)){return None;}
        let player_in_front=!self.survival.is_dead()&&self.player.aabb().intersects(area);
        let stands=self.world.armor_stands();
        if stands.iter().any(|s|s.aabb().intersects(area))&&!crate::armor_stand::qa_scope(&self.world){return None;}
        // ShieldItem registers ArmorItem behavior and selects OFFHAND in
        // Java 1.21.1. Player.canTakeItem requires that slot to be empty;
        // ArmorStand.isDisabled refuses hand slots when arms are hidden.
        // Our stands only represent armless variants. Other living body
        // equipment/order (including horse) cannot be inferred: retain.
        let Some(idx)=armor_index else{
            if self.horses.has_live_body_intersection(area){return None;}
            if player_in_front&&self.survival.offhand().is_none(){
                self.survival.set_offhand(Some(one),&self.items).ok()?;
                return Some(true);
            }
            return Some(false);
        };
        let player=player_in_front&&self.survival.armor[idx].is_none();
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
    /// Java 1.21.1's saddle behavior checks the single front block for
    /// an adult, alive, not-yet-saddled eligible entity. Pig uses a bool
    /// (the supplied stack is ignored by its equip method); horses store
    /// the actual stack. The current horse record only represents a plain
    /// saddle. Unknown entity sorting and named horse gear are fail-closed.
    fn equip_dispensed_saddle(&mut self,target:IVec3,one:ItemStack)->Option<bool>{
        if self.eco.is_some()||one.count!=1||!crate::shulker_box::valid_contents(one,&self.items){return None;}
        let area=crate::math::Aabb::block(target);
        let pig={
            let mut candidates=self.mobs.iter().enumerate().filter(|(_,m)|m.kind==MobKind::Pig
                &&m.health>0.&&!m.is_juvenile()&&!m.pig_saddled()&&m.aabb().intersects(area));
            let first=candidates.next().map(|(i,_)|i);
            if candidates.next().is_some(){return None;}first
        };
        let horse={
            let mut candidates=self.horses.equipment_candidates(area, crate::horse::HorseEquipmentSlot::Saddle);
            let first=candidates.next();
            if candidates.next().is_some(){return None;}first
        };
        if pig.is_some()&&horse.is_some(){return None;}
        if let Some(i)=pig{
            let m=&self.mobs[i];
            if !self.world.is_resident(m.pos.block_pos())||m.eco_id.is_some()
                ||(!m.farm_kept&&self.mobs.iter().filter(|m|m.farm_kept).count()>=crate::farm_save::CAP){return None;}
            if self.mobs[i].saddle_pig(){self.farm_active=true;return Some(true);}
            return None;
        }
        if let Some(h)=horse{
            if !self.world.is_resident(h.pos.block_pos())||one!=ItemStack::new(&self.items,crate::item::ITEM_SADDLE,1){return None;}
            return self.horses.equip_saddle(h.id).then_some(true);
        }
        Some(false)
    }
    /// Same eligible tamed-body-slot transaction as the Java 1.21.1
    /// handler. A horse record stores the armor kind only, so named or
    /// otherwise non-factory stacks cannot be equipped without loss.
    fn equip_dispensed_horse_armor(&mut self,target:IVec3,one:ItemStack,armor:crate::horse::HorseArmor)->Option<bool>{
        if self.eco.is_some()||one.count!=1||!crate::shulker_box::valid_contents(one,&self.items){return None;}
        let area=crate::math::Aabb::block(target);
        let horse={
            let mut candidates=self.horses.equipment_candidates(area,crate::horse::HorseEquipmentSlot::Armor);
            let first=candidates.next();
            if candidates.next().is_some(){return None;}first
        };
        if let Some(h)=horse{
            if !self.world.is_resident(h.pos.block_pos())||one!=ItemStack::new(&self.items,armor.item(),1){return None;}
            return self.horses.equip_armor(h.id,armor).then_some(true);
        }
        Some(false)
    }
    /// Java 1.21.1 ignites the exact front block first, then an eligible
    /// campfire/candle, then TNT. Only the represented dry campfire and
    /// supported portal transition are allowed here. Ordinary fire,
    /// primed TNT and unrepresented lit/waterlogged states are refused
    /// without consuming wear. Reuse the same machine-owned durability
    /// transaction as shears, not the player's Creative/Survival state.
    fn dispense_flint(&mut self,target:IVec3,tool:ItemStack,random:u64)->Option<Option<ItemStack>>{
        let mut carrier=self.machine_tool_carrier(tool,random)?;
        if crate::campfire::set_lit(&mut self.world,target,true){
            self.queue_affected(target);self.campfire_view.refresh(&self.world,target);
            self.redstone.notify(target);self.fluids.notify(target);
        }else if let Some(frame)=crate::dimension::ignite_dispenser_portal_qa(&mut self.world,target){
            let cells=frame.interior_cells();
            self.queue_affected_many(&cells);
            for p in cells{self.redstone.notify(p);self.fluids.notify(p);}
        }else{return None;}
        damage_held_tool(&mut carrier,&self.items);
        Some(carrier.inventory.slots[0])
    }
    // Plain ArmorStand only. Original EntityType config copies custom
    // name/entity components, which our armless Stand record cannot.
    // The exact spawn pose is admitted only in our existing dry signed
    // stand scope and when its full local collision box is representable.
    fn dispense_armor_stand(&mut self,target:IVec3,facing:u8,one:ItemStack)->bool{
        if self.eco.is_some()||!crate::armor_stand::qa_scope(&self.world)
            ||one!=ItemStack::new(&self.items,crate::item::ITEM_ARMOR_STAND,1){return false;}
        let Some(stand)=crate::armor_stand::Stand::from_dispenser_qa(target,facing)else{return false;};
        let area=stand.aabb();
        if self.mobs.iter().any(|m|m.health>0.&&m.aabb().intersects(area))
            ||self.horses.has_live_body_intersection(area)
            ||self.boats.records().any(|b|crate::vehicle::body(b.pos,crate::boat::HALF_WIDTH,crate::boat::HEIGHT).intersects(area))
            ||self.carts.records().any(|c|crate::vehicle::body(c.pos,crate::minecart::HALF_WIDTH,crate::minecart::HEIGHT).intersects(area))
            ||self.wither.as_ref().is_some_and(|boss|boss.aabb().intersects(area))
            ||self.endgame.boss.is_some()||!self.endgame.shulkers.guards.is_empty()
            ||self.world.bees.bees.iter().any(|b|b.phase!=crate::bee::Phase::Inside&&(b.pos-stand.pos).length()<3.){return false;}
        // Existing placement transaction also checks actual block collision
        // (including fluid/residency), player, stands and cap. No adjustment
        // of target Y or invented entity record on failure.
        self.world.place_armor_stand_qa(stand,self.player.aabb())
    }
    #[cfg(feature="qa-minecart-dispenser")]
    fn dispense_minecart_qa(&mut self,p:IVec3,facing:u8,one:ItemStack,random:u64)->bool{
        use crate::minecart::DispensePlan;
        // Only an exact canonical plain rideable cart can survive CRT1.
        if !minecart_scope::authorized(self)||self.eco.is_some()
            ||one!=ItemStack::new(&self.items,crate::item::ITEM_MINECART,1){return false;}
        match crate::minecart::plan_dispense_qa(&self.world,p,facing){
            None=>false,
            Some(DispensePlan::Fallback)=>{
                if self.drops.len()>=crate::drops::DROP_ARCHIVE_LIMIT{return false;}
                self.drops.push(dispenser::ejection(one,p,facing,random));true
            }
            Some(DispensePlan::Spawn{rail,pos})=>{
                let area=crate::vehicle::body(pos,crate::minecart::HALF_WIDTH,crate::minecart::HEIGHT);
                if self.player.aabb().intersects(area)
                    ||self.mobs.iter().any(|m|m.health>0.&&m.aabb().intersects(area))
                    ||self.horses.has_live_body_intersection(area)
                    ||self.world.armor_stands().iter().any(|stand|stand.aabb().intersects(area))
                    ||self.boats.records().any(|b|crate::vehicle::body(b.pos,crate::boat::HALF_WIDTH,crate::boat::HEIGHT).intersects(area))
                    ||self.wither.as_ref().is_some_and(|boss|boss.aabb().intersects(area))
                    ||self.endgame.boss.is_some()||!self.endgame.shulkers.guards.is_empty()
                    ||self.world.bees.bees.iter().any(|b|b.phase!=crate::bee::Phase::Inside&&(b.pos-pos).length()<3.){return false;}
                // No speculative debit, no midpoint adjustment. Existing fleet
                // performs block/vehicle collision, capacity and lane checks.
                if self.carts.dispense_at_qa(&self.world,rail,pos).is_none(){return false;}
                self.flush_cart_detectors();true
            }
        }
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
            if one.item==crate::item::ITEM_SHULKER_BOX || one.shulker_box.is_some(){
                if kind!=Kind::Dropper||one.item!=crate::item::ITEM_SHULKER_BOX||!crate::item::persistable_stack(one,&self.items)
                    ||!one.shulker_box.is_some_and(|id|self.shulker_session.as_ref().is_some_and(|s|s.boxes.owner(id)==Some(crate::shulker_box::BoxOwner::Packed))){continue;}
                let target_id=self.world.get_block(target);
                #[cfg(feature="experimental-jukebox")]
                if target_id==crate::jukebox::JUKEBOX_BLOCK{continue;}
                // Only represented carriers can accept the packed record. In particular,
                // a furnace top or five-slot hopper must not erase the BoxId.
                let accepted=if crate::block::is_chest(target_id)||crate::barrel::is_barrel(target_id)||dispenser::state(target_id).is_some(){
                    self.dropper_insert(target,p,one)==Some(true)
                }else if target_id==crate::block::HOPPER||target_id==crate::block::SHULKER_BOX_QA||target_id==crate::block::BREWING_STAND||FurnaceKind::from_block(target_id).is_some(){
                    false
                }else if self.drops.len()<crate::drops::DROP_ARCHIVE_LIMIT{
                    self.drops.push(dispenser::ejection(one,p,state.facing,random));true
                }else{false};
                if accepted{
                    self.world.dispensers.inventories.get_mut(&p).expect("source machine").consume(slot);
                    self.redstone.notify_furnace_inventory(&self.world,p);
                }
                continue;
            }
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
                            if shot.kind==ProjectileKind::DispenserArrow{
                                let Some(pickup)=dispenser::arrow_pickup_metadata(one,&self.items)else{continue;};
                                shot.arrow_pickup=pickup;
                            }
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
                    }else if one.item==crate::item::ITEM_BONE_MEAL{
                        // Same approved player growth transaction. The front
                        // block is the entire target; valid saplings/crops
                        // consume even when their growth roll/space fails.
                        // Mature/invalid targets do not eject or consume.
                        use crate::farming::{apply_bone_meal,BoneMealResult};
                        let growth=apply_bone_meal(&mut self.world,target,&mut self.farm_rng);
                        if growth.consumes(){
                            self.particles.burst_place(target,crate::texture::TILE_LEAVES);
                            if let BoneMealResult::Grew(changed)=growth{
                                self.queue_affected_many(&changed);
                                for pos in changed{self.redstone.notify(pos);self.fluids.notify(pos);}
                            }
                            true
                        }else{false}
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
                    // Java 1.21.1 registers ElytraItem with the same ArmorItem behavior.
                    }else if one.item==crate::item::ITEM_SHIELD||self.items.get(one.item).is_some_and(|d|d.armor.is_some()){
                        match self.equip_dispensed_armor(target,one){
                            Some(true)=>true,
                            Some(false)=>{self.drops.push(dispenser::ejection(one,p,state.facing,random));true},
                            None=>false,
                        }
                    }else if one.item==crate::item::ITEM_MINECART{
                        #[cfg(feature="qa-minecart-dispenser")]
                        {self.dispense_minecart_qa(p,state.facing,one,random)}
                        #[cfg(not(feature="qa-minecart-dispenser"))]
                        {false}
                    }else if one.item==crate::item::ITEM_ARMOR_STAND{
                        self.dispense_armor_stand(target,state.facing,one)
                    }else if one.item==crate::item::ITEM_SADDLE{
                        match self.equip_dispensed_saddle(target,one){
                            Some(true)=>true,
                            Some(false)=>{self.drops.push(dispenser::ejection(one,p,state.facing,random));true},
                            None=>false,
                        }
                    }else if let Some(armor)=crate::horse::HorseArmor::from_item(one.item){
                        match self.equip_dispensed_horse_armor(target,one,armor){
                            Some(true)=>true,
                            Some(false)=>{self.drops.push(dispenser::ejection(one,p,state.facing,random));true},
                            None=>false,
                        }
                    }else if one.item==crate::item::ITEM_FLINT_AND_STEEL{
                        worn_tool=self.dispense_flint(target,one,random);worn_tool.is_some()
                    }else if dispenser::verified_generic_ejection(one.item){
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
mod projectile_persistence_app_tests{
    use super::*;
    use crate::{endgame::ProjectileOrigin,item::{ITEM_ARROW,ITEM_EGG},save::save_version_of};
    #[test]
    fn flight_v78_real_dispenser_arrow_and_egg_resume_without_duplicate(){
        let mut app=App::build(AudioEngine::silent_for_test);app.world=World::new(92);
        app.screen=ShellScreen::Playing;app.survival.mode=GameMode::Survival;app.grabbed=true;
        app.settings.difficulty=crate::shell::Difficulty::Peaceful;
        app.player=Player::new(Vec3::new(12.5,150.,2.5));app.eco=None;
        for x in 2..=14{for z in 2..=14{app.world.set_block_quiet(IVec3::new(x,149,z),STONE);for y in 150..=153{app.world.set_block_quiet(IVec3::new(x,y,z),crate::block::AIR);}}}
        for y in 150..=152{for z in 3..=10{app.world.set_block_quiet(IVec3::new(8,y,z),STONE);}}
        let install=|a:&mut App,p:IVec3,item|{
            a.world.set_block_quiet(p,dispenser::block(dispenser::State{kind:Kind::Dispenser,facing:2,triggered:false}));
            let lever=p+IVec3::new(0,0,-1);a.world.set_block_quiet(lever,LEVER_OFF);
            a.world.dispensers.inventories.get_mut(&p).unwrap().slots[0]=Some(ItemStack::new(&a.items,item,1));
            assert_eq!(a.redstone.toggle_lever(&mut a.world,lever),Some(true));a.tick_scoped_redstone(0.);
            for _ in 0..3{a.tick_scoped_redstone(0.05);assert!(a.endgame.projectiles.is_empty());}
            lever
        };
        let settle=|a:&mut App|{
            for _ in 0..24{if a.endgame.projectiles.is_empty(){break;}a.tick_projectiles(0.05,false);}
            assert!(a.endgame.projectiles.is_empty());
        };
        let arrows=|a:&App|a.drops.iter().filter(|d|d.stack.item==ITEM_ARROW).map(|d|u32::from(d.stack.count)).sum::<u32>();
        let p=IVec3::new(4,150,4);let _lever=install(&mut app,p,ITEM_ARROW);
        app.tick_scoped_redstone(0.05);assert_eq!(app.endgame.projectiles.len(),1);
        assert!(app.world.dispensers.inventories[&p].slots[0].is_none());
        app.tick_projectiles(0.05,false);assert_eq!(app.endgame.projectiles.len(),1);
        let shot=app.endgame.projectiles[0];assert_eq!(shot.origin,ProjectileOrigin::Dispenser{pos:p});assert!(shot.age>0.);
        let dir=std::env::temp_dir().join(format!("tc-v78-flight-{}",std::process::id()));
        struct Guard(std::path::PathBuf);impl Drop for Guard{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
        std::fs::create_dir(&dir).unwrap();let _guard=Guard(dir.clone());let path=dir.join("mundo.dvxl");
        let entry=WorldEntry{name:"QA".into(),slug:"qa-flight-v78".into(),dir:dir.clone(),save_path:path.clone(),
            seed:None,mode:None,size_bytes:0,modified_unix:None};
        app.current_world=Some(entry.clone());assert!(app.save_game(),"{}",app.error_message);
        let bytes=std::fs::read(&path).unwrap();assert_eq!(save_version_of(&bytes),Some(78));
        let (inner,_)=crate::projectile_archive::split_game(&bytes).unwrap();assert_eq!(save_version_of(&inner),Some(70));
        settle(&mut app);assert_eq!(arrows(&app),1);
        let expected_drop=app.drops.iter().find(|d|d.stack.item==ITEM_ARROW).unwrap().pos;
        let mut reopened=App::build(AudioEngine::silent_for_test);reopened.load_save_in_preview_scope(&path,None).unwrap();reopened.eco=None;
        assert_eq!(reopened.endgame.projectiles.as_slice(),&[shot]);assert_eq!(arrows(&reopened),0);
        settle(&mut reopened);assert_eq!(arrows(&reopened),1);
        assert_eq!(reopened.drops.iter().find(|d|d.stack.item==ITEM_ARROW).unwrap().pos,expected_drop);
        reopened.current_world=Some(entry.clone());assert!(reopened.save_game(),"{}",reopened.error_message);
        assert_eq!(save_version_of(&std::fs::read(&path).unwrap()),Some(70));
        reopened.load_save_in_preview_scope(&path,None).unwrap();reopened.eco=None;
        for _ in 0..8{reopened.tick_scoped_redstone(0.05);reopened.tick_projectiles(0.05,false);}
        assert_eq!(arrows(&reopened),1);assert!(reopened.world.dispensers.inventories[&p].slots[0].is_none());
        // Keep the real egg launch random result; choose a fixture nonce
        // that produces exactly one chick, without changing its flight.
        let egg_at=IVec3::new(4,150,8);let _egg_lever=install(&mut reopened,egg_at,ITEM_EGG);
        let mut prospective=reopened.world.dispensers.clone();prospective.advance(0.05);
        let random=prospective.random(reopened.world.seed,egg_at);
        let nonce=(1..=1024).find(|&n|crate::eggs::hatch_count(crate::eggs::hatch_roll(reopened.base_seed^random,n))==1).unwrap();
        reopened.egg_nonce=nonce-1;reopened.tick_scoped_redstone(0.05);
        assert_eq!(reopened.endgame.projectiles.len(),1);let egg=reopened.endgame.projectiles[0];
        assert_eq!(crate::eggs::hatch_count(egg.egg_roll),1);assert_eq!(egg.origin,ProjectileOrigin::Dispenser{pos:egg_at});
        reopened.tick_projectiles(0.05,false);let mid=reopened.endgame.projectiles[0];
        reopened.current_world=Some(entry.clone());assert!(reopened.save_game(),"{}",reopened.error_message);
        assert_eq!(save_version_of(&std::fs::read(&path).unwrap()),Some(78));
        reopened.load_save_in_preview_scope(&path,None).unwrap();reopened.eco=None;
        assert_eq!(reopened.endgame.projectiles.as_slice(),&[mid]);settle(&mut reopened);
        let chicks=|a:&App|a.mobs.iter().filter(|m|m.kind==MobKind::Chicken).count();
        assert_eq!(chicks(&reopened),1);assert!(reopened.drops.iter().all(|d|d.stack.item!=ITEM_EGG));
        reopened.current_world=Some(entry);assert!(reopened.save_game(),"{}",reopened.error_message);
        assert_eq!(save_version_of(&std::fs::read(&path).unwrap()),Some(70));
        reopened.load_save_in_preview_scope(&path,None).unwrap();reopened.eco=None;
        for _ in 0..8{reopened.tick_scoped_redstone(0.05);reopened.tick_projectiles(0.05,false);}
        assert_eq!(chicks(&reopened),1);assert_eq!(arrows(&reopened),1);
        assert!(reopened.world.dispensers.inventories[&egg_at].slots[0].is_none());
        println!("PROJECTILE_FLIGHT_APP_OK arrow=1 egg=1 exact_drop=1 origin=2 reopens=4 duplicate=0 legacy=2");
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

#[cfg(test)]
mod bone_meal_dispenser_tests{
    use super::*;
    use crate::{block::{AIR,FARMLAND,WHEAT_2,WHEAT_3,BEETROOT_0,SAPLING,LOG},
        item::ITEM_BONE_MEAL,farming::{FarmRng,apply_bone_meal,BoneMealResult}};
    fn install(a:&mut App,p:IVec3,kind:Kind,facing:u8,lever:IVec3,count:u8){
        a.world.set_block_quiet(p,dispenser::block(dispenser::State{kind,facing,triggered:false}));
        a.world.set_block_quiet(lever,LEVER_OFF);
        a.world.dispensers.inventories.get_mut(&p).unwrap().slots[0]=Some(ItemStack::new(&a.items,ITEM_BONE_MEAL,count));
    }
    fn power(a:&mut App,lever:IVec3,on:bool){
        assert_eq!(a.redstone.toggle_lever(&mut a.world,lever),Some(on));
        a.tick_scoped_redstone(0.);
    }
    fn pulse(a:&mut App,lever:IVec3){
        power(a,lever,true);for _ in 0..4{a.tick_scoped_redstone(0.05);}
    }
    fn remaining(a:&App,p:IVec3)->u8{
        a.world.dispensers.inventories[&p].slots[0].map_or(0,|s|s.count)
    }
    #[test]
    fn dispenser_bone_meal_pulse_save_mature_blocked_and_dropper(){
        let mut a=App::build(AudioEngine::silent_for_test);a.world=World::new(92);
        a.screen=ShellScreen::Playing;a.grabbed=true;a.survival.mode=GameMode::Creative;
        a.player=Player::new(Vec3::new(12.5,151.,2.5));a.eco=None;
        let p=IVec3::new(4,150,4);let target=p+IVec3::new(1,0,0);let lever=p+IVec3::new(0,0,-1);
        a.world.set_block_quiet(target+IVec3::new(0,-1,0),FARMLAND);a.world.set_block_quiet(target,WHEAT_2);
        install(&mut a,p,Kind::Dispenser,2,lever,3);let light=a.world.get_light(target);
        power(&mut a,lever,true);for _ in 0..2{a.tick_scoped_redstone(0.05);}
        assert_eq!(remaining(&a,p),3);assert_eq!(a.world.get_block(target),WHEAT_2);
        let dir=std::env::temp_dir().join(format!("tc-qa-bone-dispenser-{}",std::process::id()));
        struct Guard(std::path::PathBuf);impl Drop for Guard{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
        std::fs::create_dir(&dir).unwrap();let _guard=Guard(dir.clone());let path=dir.join("mundo.dvxl");
        let entry=WorldEntry{name:"QA".into(),slug:"qa-bone-dispenser".into(),dir:dir.clone(),save_path:path.clone(),
            seed:None,mode:None,size_bytes:0,modified_unix:None};
        a.current_world=Some(entry.clone());assert!(a.save_game(),"{}",a.error_message);
        assert_eq!(save::save_version_of(&std::fs::read(&path).unwrap()),Some(70));
        a.load_save_in_preview_scope(&path,None).unwrap();a.eco=None;
        let light_reopen=a.world.get_light(target);
        a.tick_scoped_redstone(0.05);assert_eq!(remaining(&a,p),3);
        a.tick_scoped_redstone(0.05);assert_eq!(remaining(&a,p),2);assert_eq!(a.world.get_block(target),WHEAT_3);
        // A Creative player does not grant infinite fertiliser to a machine.
        assert!(a.survival.mode.is_creative());assert_eq!(a.world.get_light(target),light_reopen);
        let _=light;
        for _ in 0..8{a.tick_scoped_redstone(0.05);}assert_eq!(remaining(&a,p),2);
        power(&mut a,lever,false);pulse(&mut a,lever);
        assert_eq!(a.world.get_block(target),WHEAT_3);assert_eq!(remaining(&a,p),2);assert!(a.drops.is_empty());
        // Obstructed sapling remains valid nourishment: consumes one even
        // if the roll/space fails, without modifying a single block.
        let blocked=IVec3::new(8,150,4);let sap=blocked+IVec3::new(1,0,0);let ctrl=blocked+IVec3::new(0,0,-1);
        a.world.set_block_quiet(sap+IVec3::new(0,-1,0),crate::block::DIRT);a.world.set_block_quiet(sap,SAPLING);
        a.world.set_block_quiet(sap+IVec3::new(0,1,0),STONE);
        install(&mut a,blocked,Kind::Dispenser,2,ctrl,2);
        a.farm_rng=FarmRng::new(6);pulse(&mut a,ctrl);
        assert_eq!(remaining(&a,blocked),1);assert_eq!(a.world.get_block(sap),SAPLING);
        assert_eq!(a.world.get_block(sap+IVec3::new(0,1,0)),STONE);assert!(a.drops.is_empty());
        // Downward machine, same real crop transaction; upward blocked
        // target is not fertilizable and keeps the full stack.
        let down=IVec3::new(8,152,8);let dst=down+IVec3::new(0,-1,0);let cd=down+IVec3::new(1,0,0);
        a.world.set_block_quiet(dst+IVec3::new(0,-1,0),FARMLAND);a.world.set_block_quiet(dst,WHEAT_2);
        install(&mut a,down,Kind::Dispenser,5,cd,1);pulse(&mut a,cd);
        assert_eq!(remaining(&a,down),0);assert_eq!(a.world.get_block(dst),WHEAT_3);
        let up=IVec3::new(12,150,4);let u=up+IVec3::new(0,1,0);let cu=up+IVec3::new(1,0,0);
        a.world.set_block_quiet(u,STONE);install(&mut a,up,Kind::Dispenser,4,cu,1);pulse(&mut a,cu);
        assert_eq!(remaining(&a,up),1);assert_eq!(a.world.get_block(u),STONE);assert!(a.drops.is_empty());
        // Ejetor does not apply fertiliser to the plant.
        let dropper=IVec3::new(4,150,10);let plant=dropper+IVec3::new(1,0,0);let c=dropper+IVec3::new(0,0,-1);
        a.world.set_block_quiet(plant+IVec3::new(0,-1,0),FARMLAND);a.world.set_block_quiet(plant,BEETROOT_0);
        install(&mut a,dropper,Kind::Dropper,2,c,1);pulse(&mut a,c);
        assert_eq!(remaining(&a,dropper),0);assert_eq!(a.world.get_block(plant),BEETROOT_0);
        assert_eq!(a.drops.iter().filter(|d|d.stack.item==ITEM_BONE_MEAL).map(|d|d.stack.count).sum::<u8>(),1);
        a.current_world=Some(entry);assert!(a.save_game(),"{}",a.error_message);
        a.load_save_in_preview_scope(&path,None).unwrap();
        assert_eq!(remaining(&a,p),2);assert_eq!(remaining(&a,blocked),1);assert_eq!(remaining(&a,down),0);assert_eq!(remaining(&a,up),1);
        assert_eq!(a.world.get_block(target),WHEAT_3);assert_eq!(a.world.get_block(dst),WHEAT_3);assert_eq!(a.world.get_block(sap),SAPLING);
        for _ in 0..8{a.tick_scoped_redstone(0.05);}
        assert_eq!(a.drops.iter().filter(|d|d.stack.item==ITEM_BONE_MEAL).map(|d|d.stack.count).sum::<u8>(),1);
        println!("DISPENSER_BONE_MEAL_APP_OK delay=4 valid=3 mature=1 blocked_consumed=1 upward_invalid=1 dropper=1 creative=1 reopens=2 duplicate=0");
    }
    #[test]
    fn dispenser_bone_meal_tree_matches_approved_growth_and_light(){
        let seed=92;let p=IVec3::new(9,150,10);let target=p+IVec3::new(1,0,0);let lever=p+IVec3::new(0,0,-1);
        let init=|w:&mut World|{
            for x in 5..=14{for z in 5..=14{for y in 150..=170{w.set_block_quiet(IVec3::new(x,y,z),AIR);}}}
            w.set_block_quiet(target+IVec3::new(0,-1,0),crate::block::DIRT);w.set_block_quiet(target,SAPLING);
            w.set_block_quiet(p,dispenser::block(dispenser::State{kind:Kind::Dispenser,facing:2,triggered:true}));
            w.set_block_quiet(lever,crate::block::LEVER_ON);
        };
        let mut oracle=World::new(seed);init(&mut oracle);
        let changed=match apply_bone_meal(&mut oracle,target,&mut FarmRng::new(6)){
            BoneMealResult::Grew(changed)=>changed,other=>panic!("fixture de árvore: {other:?}"),
        };
        let mut app=App::build(AudioEngine::silent_for_test);app.world=World::new(seed);init(&mut app.world);
        app.screen=ShellScreen::Playing;app.grabbed=true;app.farm_rng=FarmRng::new(6);
        // Replace state without removing the machine inventory.
        install(&mut app,p,Kind::Dispenser,2,lever,1);pulse(&mut app,lever);
        assert_eq!(remaining(&app,p),0);assert_eq!(app.world.get_block(target),LOG);
        let mut checked=0;
        for x in 5..=14{for z in 5..=14{for y in 148..=170{
            let q=IVec3::new(x,y,z);
            assert_eq!(app.world.get_block(q),oracle.get_block(q),"block {q:?}");
            assert_eq!(app.world.get_light(q),oracle.get_light(q),"light {q:?}");
            checked+=1;
        }}}
        for &q in &changed{assert_eq!(app.world.get_block(q),oracle.get_block(q));}
        assert!(app.drops.is_empty());
        println!("DISPENSER_BONE_MEAL_TREE_OK changed={} cells={} exact_block_light=1",changed.len(),checked);
    }
}

#[cfg(test)]
mod audited_generic_dispenser_tests{
    use super::*;
    use crate::{block::{AIR,CHEST},item::{ItemId,ITEM_PAPER,ITEM_HONEYCOMB,ITEM_CHEST,ITEM_FLINT_AND_STEEL,ITEM_FIREWORK_ROCKET,ITEM_BONE_MEAL,ITEM_SHEARS,ITEM_GLASS_BOTTLE,ITEM_ARMOR_STAND,ITEM_OAK_BOAT,ITEM_MINECART,ITEM_ELYTRA,ITEM_SADDLE,ITEM_TNT,ITEM_ARROW}};
    #[test]
    fn all_audited_generics_use_exact_one_item_and_six_exit_origins(){
        let mut a=App::build(AudioEngine::silent_for_test);a.world=World::new(96);
        a.screen=ShellScreen::Playing;a.grabbed=true;a.survival.mode=GameMode::Creative;
        a.player=Player::new(Vec3::new(12.5,151.,2.5));a.eco=None;
        let p=IVec3::new(8,150,8);let lever=p+IVec3::new(0,0,-1);
        a.world.set_block_quiet(p,dispenser::block(dispenser::State{kind:Kind::Dispenser,facing:2,triggered:false}));
        a.world.set_block_quiet(lever,LEVER_OFF);
        let total=(0..1024).map(ItemId).filter(|id|dispenser::verified_generic_ejection(*id)).collect::<Vec<_>>();
        let variants=super::family_generic_dispenser_tests::expected_variants();
        let recent=super::geral20_generic_dispenser_tests::NEW;
        assert_eq!(total.len(),252+variants.len()+recent.len());assert!(total.iter().all(|&id|a.items.get(id).is_some()));
        assert!(variants.iter().chain(recent.iter()).all(|id|total.contains(id)));
        let all=total.into_iter().filter(|id|!variants.contains(id)&&!recent.contains(id)).collect::<Vec<_>>();
        assert_eq!(all.len(),252);assert!(all.iter().all(|&id|a.items.get(id).is_some()));
        // Keep the original 171-case regression intact. The explicitly
        // enumerated 81 additions have their own all-six-pulses App test.
        let added=&super::expanded_generic_dispenser_tests::NEW;
        assert!(added.iter().all(|id|all.contains(id)));
        let items=all.into_iter().filter(|id|!added.contains(id)).collect::<Vec<_>>();
        assert_eq!(items.len(),171);assert!(items.iter().all(|&id|a.items.get(id).is_some()));
        for id in [ITEM_CHEST,ITEM_HONEYCOMB,ITEM_FLINT_AND_STEEL,ITEM_FIREWORK_ROCKET,ITEM_BONE_MEAL,ITEM_SHEARS,ITEM_GLASS_BOTTLE,ITEM_ARMOR_STAND,ITEM_OAK_BOAT,ITEM_MINECART,ITEM_ELYTRA,ITEM_SADDLE,ITEM_TNT,ITEM_BUCKET,ITEM_WATER_BUCKET,ITEM_LAVA_BUCKET,ITEM_ARROW,crate::item::ITEM_EGG,crate::item::ITEM_GLOWSTONE,ItemId(1023)]{assert!(!dispenser::verified_generic_ejection(id),"special {id:?}");}
        let mut faces=[0;6];
        for (i,item) in items.into_iter().enumerate(){
            let facing=(i%6) as u8;faces[facing as usize]+=1;
            a.world.set_block_quiet(p,dispenser::block(dispenser::State{kind:Kind::Dispenser,facing,triggered:false}));
            let qty=a.items.max_stack(item).min(2);assert!(qty>0);
            let original=ItemStack{name:crate::item::ItemName::new("Pilha QA"),..ItemStack::new(&a.items,item,qty)};
            a.world.dispensers.inventories.get_mut(&p).unwrap().slots[0]=Some(original);
            assert_eq!(a.redstone.toggle_lever(&mut a.world,lever),Some(true));a.tick_scoped_redstone(0.);
            for _ in 0..3{a.tick_scoped_redstone(0.05);}assert!(a.drops.is_empty());assert_eq!(a.world.dispensers.inventories[&p].slots[0],Some(original));
            a.tick_scoped_redstone(0.05);assert_eq!(a.drops.len(),1);
            let one=ItemStack{count:1,..original};let random=a.world.dispensers.random(a.world.seed,p);
            let expected=dispenser::ejection(one,p,facing,random);
            assert_eq!(a.drops[0].stack,expected.stack);assert_eq!(a.drops[0].pos,expected.pos);assert_eq!(a.drops[0].vel,expected.vel);
            assert_eq!(a.world.dispensers.inventories[&p].slots[0],(qty>1).then_some(ItemStack{count:qty-1,..original}));
            a.tick_scoped_redstone(0.05);assert_eq!(a.drops.len(),1);
            assert_eq!(a.redstone.toggle_lever(&mut a.world,lever),Some(false));a.tick_scoped_redstone(0.);a.drops.clear();
        }
        assert_eq!(faces,[29,29,29,28,28,28]);
        println!("DISPENSER_GENERIC_CATALOG_OK verified=171 prior=96 extended=75 special_refused=20 faces=6 one_per_pulse=171 exact_stack_origin=171");
    }
    #[test]
    fn generic_dispense_vs_dropper_receiver_reopen_and_special_fail_closed(){
        let mut a=App::build(AudioEngine::silent_for_test);a.world=World::new(97);
        a.screen=ShellScreen::Playing;a.grabbed=true;a.survival.mode=GameMode::Creative;
        a.player=Player::new(Vec3::new(12.5,151.,2.5));a.eco=None;
        let p=IVec3::new(4,150,4);let dp=IVec3::new(10,150,4);let special=IVec3::new(4,150,10);
        let face=IVec3::new(1,0,0);let ctrl=IVec3::new(0,0,-1);
        let paper=ItemStack{name:crate::item::ItemName::new("Folha QA"),..ItemStack::new(&a.items,ITEM_PAPER,3)};
        let honey=ItemStack::new(&a.items,ITEM_HONEYCOMB,3);
        for (at,kind,stack) in [(p,Kind::Dispenser,paper),(dp,Kind::Dropper,paper),(special,Kind::Dispenser,honey)]{
            a.world.set_block_quiet(at+face,if at==special{AIR}else{CHEST});a.world.set_block_quiet(at+ctrl,LEVER_OFF);
            a.world.set_block_quiet(at,dispenser::block(dispenser::State{kind,facing:2,triggered:false}));
            a.world.dispensers.inventories.get_mut(&at).unwrap().slots[0]=Some(stack);
        }
        assert_eq!(a.redstone.toggle_lever(&mut a.world,p+ctrl),Some(true));a.tick_scoped_redstone(0.);for _ in 0..2{a.tick_scoped_redstone(0.05);}
        let dir=std::env::temp_dir().join(format!("tc-qa-generic-dispenser-{}",std::process::id()));
        struct Guard(std::path::PathBuf);impl Drop for Guard{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
        std::fs::create_dir(&dir).unwrap();let _guard=Guard(dir.clone());let path=dir.join("mundo.dvxl");
        let entry=WorldEntry{name:"QA".into(),slug:"qa-generic-dispenser".into(),dir:dir.clone(),save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None};
        a.current_world=Some(entry.clone());assert!(a.save_game(),"{}",a.error_message);a.load_save_in_preview_scope(&path,None).unwrap();
        a.tick_scoped_redstone(0.05);assert!(a.drops.is_empty());a.tick_scoped_redstone(0.05);
        let expected=ItemStack{count:1,..paper};assert_eq!(a.drops.len(),1);assert_eq!(a.drops[0].stack,expected);
        assert_eq!(a.world.dispensers.inventories[&p].slots[0],Some(ItemStack{count:2,..paper}));
        assert!(a.chests.get(&(p+face)).is_none_or(|c|c.slots.iter().all(Option::is_none)));
        for at in [dp,special]{assert_eq!(a.redstone.toggle_lever(&mut a.world,at+ctrl),Some(true));a.tick_scoped_redstone(0.);for _ in 0..4{a.tick_scoped_redstone(0.05);}}
        assert_eq!(a.drops.len(),1);assert_eq!(a.chests[&(dp+face)].slots[0],Some(expected));
        assert_eq!(a.world.dispensers.inventories[&dp].slots[0],Some(ItemStack{count:2,..paper}));assert_eq!(a.world.dispensers.inventories[&special].slots[0],Some(honey));
        a.current_world=Some(entry);assert!(a.save_game(),"{}",a.error_message);a.load_save_in_preview_scope(&path,None).unwrap();
        for _ in 0..8{a.tick_scoped_redstone(0.05);}assert_eq!(a.drops.len(),1);assert_eq!(a.drops[0].stack,expected);
        assert_eq!(a.chests[&(dp+face)].slots[0],Some(expected));assert_eq!(a.world.dispensers.inventories[&special].slots[0],Some(honey));
        assert_eq!(a.world.dispensers.inventories[&p].slots[0],Some(ItemStack{count:2,..paper}));assert_eq!(a.world.dispensers.inventories[&dp].slots[0],Some(ItemStack{count:2,..paper}));
        println!("DISPENSER_GENERIC_RECEIVER_OK dispenser_drop=1 dropper_insert=1 special_retained=1 named=1 pending=1 reopens=2 duplicate=0");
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
#[test]
fn dropper_barrel_recipient_and_adjacent_chest_independent(){
    use super::*;
    use crate::barrel::{self,Facing};
    let mut app=App::build(AudioEngine::silent_for_test);
    app.world=World::new(barrel::QA_SEED);barrel::mark_arena(&mut app.world);app.eco=None;
    let at=IVec3::new(8,150,8);let from=at+IVec3::new(0,0,1);
    let other=at+IVec3::new(1,0,0);
    app.world.set_block_quiet(at,Facing(1).id());
    app.world.set_block_quiet(other,crate::block::CHEST);
    app.world.set_block_quiet(at+IVec3::new(0,1,0),STONE);
    let one=ItemStack::new(&app.items,ITEM_DIAMOND,1);
    assert_eq!(app.dropper_insert(at,from,one),Some(true));
    assert_eq!(app.chests[&at].slots[0],Some(one));assert!(!app.chests.contains_key(&other));
    let full=Some(ItemStack::new(&app.items,ITEM_DIAMOND,64));app.chests.get_mut(&at).unwrap().slots.fill(full);
    assert_eq!(app.dropper_insert(at,from,one),Some(false));assert!(!app.chests.contains_key(&other));
    assert!(app.drops.is_empty());
    println!("BARREL_DROPPER_RECIPIENT_OK covered=1 inserted=1 full_refused=1 adjacent_chest_untouched=1");
}

#[cfg(test)]
mod cumulative_dispenser_tests {
    use super::*;
    use crate::{
        block::{STONE, WATER, FARMLAND, WHEAT_2, WHEAT_3},
        item::{ITEM_BONE_MEAL, ITEM_GLASS_BOTTLE, ITEM_WATER_BOTTLE, ITEM_SHEARS, ITEM_PAPER, ITEM_IRON_HELMET, ITEM_STICK},
        dye_palette::DyeColor,
    };
    #[test]
    fn five_machine_behaviors_share_one_saved_pulse_without_double_dispatch() {
        let seed=crate::armor_stand::QA_SEED;
        let mut a=App::build(AudioEngine::silent_for_test);
        a.base_seed=seed;a.world=World::new(seed);crate::armor_stand::mark_arena(&mut a.world);
        a.screen=ShellScreen::Playing;a.grabbed=true;a.eco=None;a.survival.mode=GameMode::Creative;
        let ps=[IVec3::new(2,150,4),IVec3::new(6,150,4),IVec3::new(10,150,4),IVec3::new(2,150,10),IVec3::new(6,150,10)];
        let face=IVec3::new(1,0,0);let ctrl=IVec3::new(0,0,-1);
        let target=ps.map(|p|p+face);
        let pos=|p:IVec3|Vec3::new(p.x as f32+0.5,p.y as f32,p.z as f32+0.5);
        a.player=Player::new(pos(target[4]));
        for p in target {a.world.set_block_quiet(p+IVec3::new(0,-1,0),STONE);}
        a.world.set_block_quiet(target[0]+IVec3::new(0,-1,0),FARMLAND);
        a.world.set_block_quiet(target[0],WHEAT_2);
        a.world.set_block_quiet(target[1],WATER);
        let mut sheep=Mob::new(MobKind::Sheep,pos(target[2]),123);
        sheep.restore_wool_color(DyeColor::Blue);sheep.farm_kept=true;a.mobs=vec![sheep];
        let mut shears=ItemStack::new(&a.items,ITEM_SHEARS,1);shears.durability=Some(2);
        let paper=ItemStack{name:crate::item::ItemName::new("Papel cumulativo"),..ItemStack::new(&a.items,ITEM_PAPER,2)};
        let helmet=ItemStack::new(&a.items,ITEM_IRON_HELMET,1);
        let stacks=[ItemStack::new(&a.items,ITEM_BONE_MEAL,2),ItemStack::new(&a.items,ITEM_GLASS_BOTTLE,1),shears,paper,helmet];
        let player_stack=ItemStack::new(&a.items,ITEM_STICK,2);a.survival.inventory.slots[0]=Some(player_stack);
        for (p,s) in ps.into_iter().zip(stacks) {
            a.world.set_block_quiet(p,dispenser::block(dispenser::State{kind:Kind::Dispenser,facing:2,triggered:false}));
            a.world.set_block_quiet(p+ctrl,LEVER_OFF);
            a.world.dispensers.inventories.get_mut(&p).unwrap().slots[0]=Some(s);
            assert_eq!(a.redstone.toggle_lever(&mut a.world,p+ctrl),Some(true));a.tick_scoped_redstone(0.);
        }
        for _ in 0..2 {a.tick_scoped_redstone(0.05);}
        assert_eq!(a.drops.len(),0);assert!(a.survival.armor[0].is_none());
        assert_eq!(a.world.get_block(target[0]),WHEAT_2);
        for (p,s) in ps.into_iter().zip(stacks) {assert_eq!(a.world.dispensers.inventories[&p].slots[0],Some(s));}
        let dir=std::env::temp_dir().join(format!("tc-qa-cumulative-dispenser-{}",std::process::id()));
        struct Guard(std::path::PathBuf);impl Drop for Guard{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
        std::fs::create_dir(&dir).unwrap();let _guard=Guard(dir.clone());let path=dir.join("mundo.dvxl");
        let entry=WorldEntry{name:"QA".into(),slug:"qa-cumulative-dispenser".into(),dir:dir.clone(),save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None};
        a.current_world=Some(entry.clone());assert!(a.save_game(),"{}",a.error_message);
        a.load_save_in_preview_scope(&path,None).unwrap();a.eco=None;
        assert!(crate::armor_stand::qa_scope(&a.world));
        a.tick_scoped_redstone(0.05);assert!(a.drops.is_empty()&&a.survival.armor[0].is_none());
        a.tick_scoped_redstone(0.05);
        let check=|a:&App|{
            assert_eq!(a.world.get_block(target[0]),WHEAT_3);assert_eq!(a.world.get_block(target[1]),WATER);
            assert_eq!(a.world.dispensers.inventories[&ps[0]].slots[0],Some(ItemStack{count:1,..stacks[0]}));
            assert_eq!(a.world.dispensers.inventories[&ps[1]].slots[0],Some(ItemStack::new(&a.items,ITEM_WATER_BOTTLE,1)));
            assert_eq!(a.world.dispensers.inventories[&ps[2]].slots[0],Some(ItemStack{durability:Some(1),..shears}));
            assert_eq!(a.world.dispensers.inventories[&ps[3]].slots[0],Some(ItemStack{count:1,..paper}));
            assert_eq!(a.world.dispensers.inventories[&ps[4]].slots[0],None);
            assert_eq!(a.survival.armor[0],Some(helmet));assert_eq!(a.survival.inventory.slots[0],Some(player_stack));
            assert!(a.mobs.iter().any(|m|m.kind==MobKind::Sheep&&m.is_sheared()));
            assert_eq!(a.drops.len(),2);
            assert_eq!(a.drops.iter().filter(|d|d.stack==ItemStack{count:1,..paper}).count(),1);
            assert_eq!(a.drops.iter().filter(|d|d.stack.item==DyeColor::Blue.wool()).count(),1);
        };
        check(&a);
        a.current_world=Some(entry);assert!(a.save_game(),"{}",a.error_message);
        a.load_save_in_preview_scope(&path,None).unwrap();a.eco=None;
        for _ in 0..8 {a.tick_scoped_redstone(0.05);}
        check(&a);
        println!("DISPENSER_CUMULATIVE_APP_OK same_save=1 behaviors=5 pending=5 reopens=2 drops=2 duplicate=0");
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


#[cfg(test)]
pub(super) fn verify_prepared_machine_app(app:&mut App){
    app.eco=None;
    let station=|i:i32|IVec3::new(4+i*4,141,18);
    for (i,item) in [crate::item::ITEM_BONE_MEAL,crate::item::ITEM_GLASS_BOTTLE,crate::item::ITEM_SHEARS,
        crate::item::ITEM_PAPER,crate::item::ITEM_IRON_HELMET,crate::item::ITEM_ELYTRA].into_iter().enumerate(){
        assert_eq!(app.world.dispensers.inventories[&station(i as i32)].slots[0].unwrap().item,item);
    }
    let pulse=|app:&mut App,i:i32|{
        let lever=station(i)+IVec3::new(1,0,0);
        assert_eq!(app.redstone.toggle_lever(&mut app.world,lever),Some(true));app.tick_scoped_redstone(0.);
        for _ in 0..4{app.tick_scoped_redstone(0.05);}
        assert_eq!(app.redstone.toggle_lever(&mut app.world,lever),Some(false));app.tick_scoped_redstone(0.);
    };
    pulse(app,0);
    assert_eq!(app.world.dispensers.inventories[&station(0)].slots[0].unwrap().count,3);
    pulse(app,1);
    assert_eq!(app.world.dispensers.inventories[&station(1)].slots[0].unwrap().item,crate::item::ITEM_WATER_BOTTLE);
    pulse(app,2);
    assert!(app.mobs.iter().any(|m|m.kind==MobKind::Sheep&&m.is_sheared()));
    pulse(app,3);
    assert_eq!(app.drops.iter().filter(|d|d.stack.item==crate::item::ITEM_PAPER).map(|d|d.stack.count as u32).sum::<u32>(),1);
    app.player=Player::new(Vec3::new(20.5,141.,17.5));pulse(app,4);
    assert_eq!(app.survival.armor[0].unwrap().item,crate::item::ITEM_IRON_HELMET);
    app.player=Player::new(Vec3::new(24.5,141.,17.5));pulse(app,5);
    assert_eq!(app.survival.armor[1].unwrap().item,crate::item::ITEM_ELYTRA);
}

#[cfg(test)]
#[test]
#[ignore="requer uma cópia descartável da cena Geral19"]
fn general19_machine_prepared_scene_real_app(){
    let root=std::path::PathBuf::from(std::env::var_os("TECHCRAFT_TEST_GENERAL19_MACHINE_ROOT").unwrap());
    let entries=crate::shell::list_worlds(&root.join("mundos"));
    let entry=entries.iter().find(|e|e.slug=="qa-ejetor-e-dispensador").unwrap();
    let source=std::fs::read(&entry.save_path).unwrap();
    let mut app=App::build(AudioEngine::silent_for_test);
    app.load_save_in_preview_scope(&entry.save_path,None).unwrap();
    verify_prepared_machine_app(&mut app);
    assert_eq!(std::fs::read(&entry.save_path).unwrap(),source);
    println!("GENERAL19_MACHINE_MENU_OK stations=6 growth=1 bottle=1 sheep=1 paper=1 helmet=1 elytra=1 source_unchanged=1");
}

#[cfg(test)]
mod saddle_dispenser_tests {
    use super::*;
    use crate::{horse::HorseRecord,item::ITEM_SADDLE,breeding::AnimalAge};
    #[test]
    fn saddle_machine_adults_and_metadata_preserve_or_refuse_through_save() {
        let seed=74122;let mut a=App::build(AudioEngine::silent_for_test);a.base_seed=seed;a.world=World::new(seed);
        a.screen=ShellScreen::Playing;a.grabbed=true;a.eco=None;a.survival.mode=GameMode::Creative;
        a.player=Player::new(Vec3::new(14.5,150.,14.5));
        let ps=[IVec3::new(2,150,2),IVec3::new(6,150,2),IVec3::new(10,150,2),IVec3::new(2,150,7),IVec3::new(6,150,7),IVec3::new(10,150,7),IVec3::new(2,150,12)];
        let face=IVec3::new(1,0,0);let ctrl=IVec3::new(0,0,-1);let target=ps.map(|p|p+face);
        let pos=|p:IVec3|Vec3::new(p.x as f32+0.5,p.y as f32,p.z as f32+0.5);
        for p in target {a.world.set_block_quiet(p+IVec3::new(0,-1,0),STONE);}
        let plain=ItemStack::new(&a.items,ITEM_SADDLE,1);
        let named=|name:&str|ItemStack{name:crate::item::ItemName::new(name),..plain};
        let stacks=[named("Sela porco"),plain,named("Sela filhote"),named("Sela cavalo"),named("Sela empate"),named("Sela vazia"),named("Sela ejetor")];
        let player_stack=plain;a.survival.inventory.slots[0]=Some(player_stack);
        for (i,p) in [(0,501),(2,502),(4,504),(6,506)]{
            let mut pig=Mob::new(MobKind::Pig,pos(target[i]),p);
            pig.farm_kept=true;if i==2{pig.breeding=AnimalAge::Juvenile{until:1000};}a.mobs.push(pig);
        }
        let horses=[(1,601,true),(2,602,false),(3,603,true),(4,604,true)].map(|(i,id,tamed)|HorseRecord{id,pos:pos(target[i]),yaw:0.,temper:0,tamed,saddled:false,health:20.,armor:None});
        assert!(a.horses.restore(&horses));
        let power=|a:&mut App,p,on|{assert_eq!(a.redstone.toggle_lever(&mut a.world,p+ctrl),Some(on));a.tick_scoped_redstone(0.);};
        for (i,p) in ps.into_iter().enumerate(){
            let kind=if i==6{Kind::Dropper}else{Kind::Dispenser};
            a.world.set_block_quiet(p,dispenser::block(dispenser::State{kind,facing:2,triggered:false}));
            a.world.set_block_quiet(p+ctrl,LEVER_OFF);a.world.dispensers.inventories.get_mut(&p).unwrap().slots[0]=Some(stacks[i]);power(&mut a,p,true);
        }
        for _ in 0..2 {a.tick_scoped_redstone(0.05);}
        assert!(a.mobs.iter().all(|m|!m.pig_saddled())&&a.horses.records().iter().all(|h|!h.saddled)&&a.drops.is_empty());
        let dir=std::env::temp_dir().join(format!("tc-qa-saddle-dispenser-{}",std::process::id()));
        struct Guard(std::path::PathBuf);impl Drop for Guard{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
        std::fs::create_dir(&dir).unwrap();let _guard=Guard(dir.clone());let path=dir.join("mundo.dvxl");
        let entry=WorldEntry{name:"QA".into(),slug:"qa-saddle-dispenser".into(),dir:dir.clone(),save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None};
        a.current_world=Some(entry.clone());assert!(a.save_game(),"{}",a.error_message);
        a.load_save_in_preview_scope(&path,None).unwrap();a.eco=None;
        a.tick_scoped_redstone(0.05);assert!(a.mobs.iter().all(|m|!m.pig_saddled())&&a.drops.is_empty());
        a.tick_scoped_redstone(0.05);
        let check=|a:&App|{
            assert_eq!(a.mobs.iter().filter(|m|m.pig_saddled()).map(|m|m.id).collect::<Vec<_>>(),vec![501]);
            assert_eq!(a.horses.records().iter().filter(|h|h.saddled).map(|h|h.id).collect::<Vec<_>>(),vec![601]);
            for i in [0,1,2,5,6]{assert!(a.world.dispensers.inventories[&ps[i]].slots[0].is_none());}
            for i in [3,4]{assert_eq!(a.world.dispensers.inventories[&ps[i]].slots[0],Some(stacks[i]));}
            for i in [2,5,6]{assert_eq!(a.drops.iter().filter(|d|d.stack==stacks[i]).count(),1);}
            assert!(a.survival.mode.is_creative());assert_eq!(a.survival.inventory.slots[0],Some(player_stack));
        };
        check(&a);assert_eq!(a.drops.len(),3);
        // Vanilla Pig uses boolean saddle state, so its recovered saddle
        // is plain even when the exact consumed input had a custom name.
        let mut pig=*a.mobs.iter().find(|m|m.id==501).unwrap();
        let (loot,_)=pig.death_loot_all(&a.items);
        assert_eq!(loot.iter().filter(|s|s.item==ITEM_SADDLE).copied().collect::<Vec<_>>(),vec![plain]);
        // Already saddled pig is not eligible: default ejection with name.
        power(&mut a,ps[0],false);a.world.dispensers.inventories.get_mut(&ps[0]).unwrap().slots[0]=Some(stacks[0]);power(&mut a,ps[0],true);
        for _ in 0..4{a.tick_scoped_redstone(0.05);}assert_eq!(a.drops.len(),4);assert_eq!(a.drops.iter().filter(|d|d.stack==stacks[0]).count(),1);
        // Occupied horse is not eligible, so even a named saddle falls
        // back to exact item ejection rather than the named equip refusal.
        let occupied_horse=named("Sela cavalo ocupado");
        power(&mut a,ps[1],false);a.world.dispensers.inventories.get_mut(&ps[1]).unwrap().slots[0]=Some(occupied_horse);power(&mut a,ps[1],true);
        for _ in 0..4{a.tick_scoped_redstone(0.05);}assert_eq!(a.drops.len(),5);assert_eq!(a.drops.iter().filter(|d|d.stack==occupied_horse).count(),1);
        a.current_world=Some(entry);assert!(a.save_game(),"{}",a.error_message);
        a.load_save_in_preview_scope(&path,None).unwrap();a.eco=None;
        for _ in 0..8{a.tick_scoped_redstone(0.05);}
        check(&a);assert_eq!(a.drops.len(),5);assert_eq!(a.drops.iter().filter(|d|d.stack==stacks[0]).count(),1);assert_eq!(a.drops.iter().filter(|d|d.stack==occupied_horse).count(),1);
        assert_eq!(a.world.pig_saddle_ids(),&[501]);
        println!("DISPENSER_SADDLE_APP_OK pig=1 horse_plain=1 named_pig_plain_drop=1 juvenile_untamed_drop=1 empty_drop=1 occupied_drop=2 named_horse_retained=1 ambiguous_retained=1 dropper=1 pending=7 reopens=2 duplicate=0");
    }
}

#[cfg(test)]
mod horse_armor_dispenser_tests {
    use super::*;
    use crate::{horse::{HorseRecord,HorseArmor},item::ITEM_STICK};
    #[test]
    fn horse_body_armor_four_variants_and_exact_fallback_or_refuse() {
        let seed=74123;let mut a=App::build(AudioEngine::silent_for_test);a.base_seed=seed;a.world=World::new(seed);
        a.screen=ShellScreen::Playing;a.grabbed=true;a.eco=None;a.survival.mode=GameMode::Creative;
        a.player=Player::new(Vec3::new(14.5,150.,14.5));
        let ps=[IVec3::new(2,150,2),IVec3::new(6,150,2),IVec3::new(10,150,2),IVec3::new(2,150,7),IVec3::new(6,150,7),IVec3::new(10,150,7),IVec3::new(2,150,12),IVec3::new(6,150,12),IVec3::new(10,150,12)];
        let face=IVec3::new(1,0,0);let ctrl=IVec3::new(0,0,-1);let target=ps.map(|p|p+face);
        let pos=|p:IVec3|Vec3::new(p.x as f32+0.5,p.y as f32,p.z as f32+0.5);
        for p in target {a.world.set_block_quiet(p+IVec3::new(0,-1,0),STONE);}
        let types=[HorseArmor::Leather,HorseArmor::Iron,HorseArmor::Gold,HorseArmor::Diamond];
        let plain=|kind:HorseArmor|ItemStack::new(&a.items,kind.item(),1);
        let named=|kind:HorseArmor,name:&str|ItemStack{name:crate::item::ItemName::new(name),..plain(kind)};
        let stacks=[plain(types[0]),plain(types[1]),plain(types[2]),plain(types[3]),named(types[0],"Armadura nomeada"),named(types[1],"Armadura empate"),named(types[2],"Armadura selvagem"),named(types[3],"Armadura sem alvo"),named(types[0],"Armadura porco")];
        let occupied=named(types[3],"Armadura ocupada");
        let player_stack=ItemStack::new(&a.items,ITEM_STICK,2);a.survival.inventory.slots[0]=Some(player_stack);
        let mut pig=Mob::new(MobKind::Pig,pos(target[8]),510);pig.farm_kept=true;a.mobs=vec![pig];
        let horses=[(0,701,true),(1,702,true),(2,703,true),(3,704,true),(4,705,true),(5,706,true),(5,707,true),(6,708,false)].map(|(i,id,tamed)|HorseRecord{id,pos:pos(target[i]),yaw:0.,temper:0,tamed,saddled:false,health:20.,armor:None});
        assert!(a.horses.restore(&horses));
        let power=|a:&mut App,p,on|{assert_eq!(a.redstone.toggle_lever(&mut a.world,p+ctrl),Some(on));a.tick_scoped_redstone(0.);};
        for (i,p) in ps.into_iter().enumerate(){
            a.world.set_block_quiet(p,dispenser::block(dispenser::State{kind:Kind::Dispenser,facing:2,triggered:false}));
            a.world.set_block_quiet(p+ctrl,LEVER_OFF);a.world.dispensers.inventories.get_mut(&p).unwrap().slots[0]=Some(stacks[i]);power(&mut a,p,true);
        }
        for _ in 0..2{a.tick_scoped_redstone(0.05);}
        assert!(a.horses.records().iter().all(|h|h.armor.is_none()));assert!(a.drops.is_empty());
        let dir=std::env::temp_dir().join(format!("tc-qa-horse-armor-dispenser-{}",std::process::id()));
        struct Guard(std::path::PathBuf);impl Drop for Guard{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
        std::fs::create_dir(&dir).unwrap();let _guard=Guard(dir.clone());let path=dir.join("mundo.dvxl");
        let entry=WorldEntry{name:"QA".into(),slug:"qa-horse-armor-dispenser".into(),dir:dir.clone(),save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None};
        a.current_world=Some(entry.clone());assert!(a.save_game(),"{}",a.error_message);
        a.load_save_in_preview_scope(&path,None).unwrap();a.eco=None;
        a.tick_scoped_redstone(0.05);assert!(a.horses.records().iter().all(|h|h.armor.is_none()));assert!(a.drops.is_empty());
        a.tick_scoped_redstone(0.05);
        let check=|a:&App|{
            for (i,k) in types.into_iter().enumerate(){assert_eq!(a.horses.records().iter().find(|h|h.id==701+i as u32).unwrap().armor,Some(k));}
            assert_eq!(a.horses.records().iter().filter(|h|h.armor.is_some()).count(),4);
            for i in [0,1,2,3,6,7,8]{assert!(a.world.dispensers.inventories[&ps[i]].slots[0].is_none());}
            for i in [4,5]{assert_eq!(a.world.dispensers.inventories[&ps[i]].slots[0],Some(stacks[i]));}
            for i in [6,7,8]{assert_eq!(a.drops.iter().filter(|d|d.stack==stacks[i]).count(),1);}
            assert_eq!(a.survival.inventory.slots[0],Some(player_stack));assert!(a.survival.mode.is_creative());
        };
        check(&a);assert_eq!(a.drops.len(),3);
        // Occupied armor slot is no longer eligible, so reject replacement
        // but eject the entire named item intact even with another kind.
        power(&mut a,ps[0],false);a.world.dispensers.inventories.get_mut(&ps[0]).unwrap().slots[0]=Some(occupied);power(&mut a,ps[0],true);
        for _ in 0..4{a.tick_scoped_redstone(0.05);}check(&a);assert_eq!(a.drops.len(),4);assert_eq!(a.drops.iter().filter(|d|d.stack==occupied).count(),1);
        a.current_world=Some(entry);assert!(a.save_game(),"{}",a.error_message);
        a.load_save_in_preview_scope(&path,None).unwrap();a.eco=None;
        for _ in 0..8{a.tick_scoped_redstone(0.05);}
        check(&a);assert_eq!(a.drops.len(),4);assert_eq!(a.drops.iter().filter(|d|d.stack==occupied).count(),1);
        println!("DISPENSER_HORSE_ARMOR_APP_OK variants=4 named_retained=1 ambiguous_retained=1 untamed_drop=1 empty_drop=1 pig_drop=1 occupied_drop=1 pending=9 reopens=2 exact=1 duplicate=0");
    }
}

#[cfg(test)]
mod flint_dispenser_tests{
    use super::*;
    use crate::{block::{AIR,OBSIDIAN,CAMPFIRE_LIT,CAMPFIRE_UNLIT,TNT},
        item::{ITEM_FLINT_AND_STEEL,ITEM_POTATO,ITEM_STICK},dimension::{PortalAxis,PortalFrame},enchant::Enchantment};
    #[test]
    fn machine_flint_lights_exact_portal_and_campfire_after_saved_trigger_and_feed(){
        let seed=74124;let mut a=App::build(AudioEngine::silent_for_test);a.base_seed=seed;a.world=World::new(seed);
        a.screen=ShellScreen::Playing;a.grabbed=true;a.eco=None;a.survival.mode=GameMode::Survival;
        a.player=Player::new(Vec3::new(14.5,150.,14.5));
        let pc=IVec3::new(3,150,3);let camp=pc+IVec3::new(1,0,0);
        let pp=IVec3::new(8,150,7);let ignition=pp+IVec3::new(0,0,1);
        // Horizontal feed: a powered dispenser/dropper directly above would
        // legitimately trigger the lower dispenser via quasi-connectivity.
        let feeder=pp+IVec3::new(0,0,-1);
        let invalid=IVec3::new(12,150,3);let ground=invalid+IVec3::new(1,0,0);
        let tnt=IVec3::new(2,150,11);let charge=tnt+IVec3::new(1,0,0);
        let cc=pc+IVec3::new(0,0,-1);let cp=pp+IVec3::new(-1,0,0);let cf=feeder+IVec3::new(1,0,0);
        let ci=invalid+IVec3::new(0,0,-1);let ct=tnt+IVec3::new(0,0,-1);
        let named=|a:&App,durability,name:&str|ItemStack{durability:Some(durability),name:crate::item::ItemName::new(name),..ItemStack::new(&a.items,ITEM_FLINT_AND_STEEL,1)};
        let tool=named(&a,2,"Fogo QA");let portal_tool=named(&a,1,"Portal QA");let untouched=named(&a,13,"Sem estado");
        let held=ItemStack::new(&a.items,ITEM_STICK,2);a.survival.inventory.slots[0]=Some(held);
        a.world.set_block_quiet(camp,CAMPFIRE_LIT);
        let mut inventory=crate::item::Inventory::new();inventory.slots[0]=Some(ItemStack::new(&a.items,ITEM_POTATO,1));
        assert_eq!(a.campfires.insert(&a.world,camp,&mut inventory,GameMode::Survival,&a.items),Some(0));
        for _ in 0..10{assert!(a.campfires.tick(&a.world,0.05,&a.items).is_empty());}
        let progress=a.campfires.slots_at(camp).unwrap()[0].unwrap();assert!(progress.elapsed>0);
        assert!(crate::campfire::set_lit(&mut a.world,camp,false));
        let frame=PortalFrame{axis:PortalAxis::X,min:ignition,width:4,height:5};
        for i in -1..=frame.interior_width(){for y in -1..=frame.interior_height(){
            let edge=i==-1||i==frame.interior_width()||y==-1||y==frame.interior_height();
            a.world.set_block_quiet(frame.interior_cell(i,y),if edge{OBSIDIAN}else{AIR});
        }}
        assert!(frame.is_valid(&a.world,false));
        a.world.set_block_quiet(ground+IVec3::new(0,-1,0),OBSIDIAN);a.world.set_block_quiet(ground,AIR);
        a.world.set_block_quiet(charge,TNT);
        for (p,kind,facing,lever,stack) in [
            (pc,Kind::Dispenser,2,cc,Some(tool)),(pp,Kind::Dispenser,1,cp,None),
            (feeder,Kind::Dropper,1,cf,Some(portal_tool)),(invalid,Kind::Dispenser,2,ci,Some(untouched)),(tnt,Kind::Dispenser,2,ct,Some(untouched))
        ]{
            a.world.set_block_quiet(p,dispenser::block(dispenser::State{kind,facing,triggered:false}));
            a.world.set_block_quiet(lever,LEVER_OFF);a.world.dispensers.inventories.get_mut(&p).unwrap().slots[0]=stack;
        }
        let power=|a:&mut App,lever,on|{assert_eq!(a.redstone.toggle_lever(&mut a.world,lever),Some(on));a.tick_scoped_redstone(0.);};
        power(&mut a,cc,true);power(&mut a,cf,true);
        for _ in 0..2{a.tick_scoped_redstone(0.05);}
        assert!(!dispenser::state(a.world.get_block(pp)).unwrap().triggered);
        assert!(!a.world.dispensers.records().any(|(p,_,_)|p==pp));
        power(&mut a,cp,true);
        assert!(a.world.dispensers.records().any(|(p,left,_)|p==pp&&left==200000));
        assert_eq!(a.world.get_block(camp),CAMPFIRE_UNLIT);assert!(a.world.get_block(ignition).is_air());
        let dir=std::env::temp_dir().join(format!("tc-qa-flint-dispenser-{}",std::process::id()));
        struct Guard(std::path::PathBuf);impl Drop for Guard{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
        std::fs::create_dir(&dir).unwrap();let _guard=Guard(dir.clone());let path=dir.join("mundo.dvxl");
        let entry=WorldEntry{name:"QA".into(),slug:"qa-flint-dispenser".into(),dir:dir.clone(),save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None};
        a.current_world=Some(entry.clone());assert!(a.save_game(),"{}",a.error_message);
        a.load_save_in_preview_scope(&path,None).unwrap();a.eco=None;
        assert!(frame.is_valid(&a.world,false));assert_eq!(crate::dimension::find_frame(&a.world,ignition),Some(frame));
        assert!(a.world.dispensers.records().any(|(p,left,_)|p==pp&&left==200000));
        a.tick_scoped_redstone(0.05);assert_eq!(a.world.get_block(camp),CAMPFIRE_UNLIT);
        assert!(a.world.dispensers.inventories[&pp].slots[0].is_none());
        a.tick_scoped_redstone(0.05);
        assert_eq!(a.world.get_block(camp),CAMPFIRE_LIT);assert_eq!(a.world.dispensers.inventories[&pc].slots[0],Some(ItemStack{durability:Some(1),..tool}));
        assert!(a.world.dispensers.inventories[&feeder].slots[0].is_none());
        assert_eq!(a.world.dispensers.inventories[&pp].slots[0],Some(portal_tool));assert!(a.world.get_block(ignition).is_air());
        assert_eq!(a.campfires.slots_at(camp).unwrap()[0],Some(progress));
        a.survival.mode=GameMode::Creative;
        a.tick_scoped_redstone(0.05);assert!(a.world.get_block(ignition).is_air());
        a.tick_scoped_redstone(0.05);
        assert_eq!(crate::dimension::portal_frame_at(&a.world,ignition),Some(frame));
        assert!(a.world.dispensers.inventories[&pp].slots[0].is_none());assert!(a.drops.is_empty());
        let pulse=|a:&mut App,lever|{power(a,lever,true);for _ in 0..4{a.tick_scoped_redstone(0.05);}};
        // Already lit never spends another use; ordinary fire and primed
        // TNT are unrepresented and cannot consume a tool or edit a cell.
        power(&mut a,cc,false);pulse(&mut a,cc);
        assert_eq!(a.world.dispensers.inventories[&pc].slots[0],Some(ItemStack{durability:Some(1),..tool}));
        power(&mut a,cp,false);a.world.dispensers.inventories.get_mut(&pp).unwrap().slots[0]=Some(untouched);pulse(&mut a,cp);
        pulse(&mut a,ci);pulse(&mut a,ct);
        for p in [pp,invalid,tnt]{assert_eq!(a.world.dispensers.inventories[&p].slots[0],Some(untouched));}
        assert!(a.world.get_block(ground).is_air());assert_eq!(a.world.get_block(charge),TNT);assert!(a.drops.is_empty());
        power(&mut a,cc,false);assert!(crate::campfire::set_lit(&mut a.world,camp,false));pulse(&mut a,cc);
        assert!(a.world.dispensers.inventories[&pc].slots[0].is_none());assert_eq!(a.world.get_block(camp),CAMPFIRE_LIT);
        a.current_world=Some(entry);assert!(a.save_game(),"{}",a.error_message);
        a.load_save_in_preview_scope(&path,None).unwrap();a.eco=None;
        for _ in 0..8{a.tick_scoped_redstone(0.05);}
        assert_eq!(crate::dimension::portal_frame_at(&a.world,ignition),Some(frame));assert_eq!(a.world.get_block(camp),CAMPFIRE_LIT);
        assert_eq!(a.campfires.slots_at(camp).unwrap()[0],Some(progress));assert_eq!(a.survival.inventory.slots[0],Some(held));
        assert!(a.world.dispensers.inventories[&pc].slots[0].is_none()&&a.world.dispensers.inventories[&feeder].slots[0].is_none());
        for p in [pp,invalid,tnt]{assert_eq!(a.world.dispensers.inventories[&p].slots[0],Some(untouched));}
        assert!(a.world.get_block(ground).is_air()&&a.world.get_block(charge)==TNT&&a.drops.is_empty());
        println!("DISPENSER_FLINT_APP_OK campfire=2 portal=1 feed_dropper=1 delayed=1 break=2 lit_retained=2 unsupported_retained=2 food_exact=1 survival=1 creative_machine=1 reopens=2 duplicate=0");
    }
    #[test]
    fn machine_flint_unbreaking_uses_owned_ticket_and_persists_tool(){
        // Both outcomes occur for this deterministic fixture before and after reopen.
        let seed=74122;let mut a=App::build(AudioEngine::silent_for_test);a.base_seed=seed;a.world=World::new(seed);
        a.screen=ShellScreen::Playing;a.grabbed=true;a.eco=None;a.survival.mode=GameMode::Creative;
        let p=IVec3::new(4,150,4);let c=p+IVec3::new(1,0,0);let lever=p+IVec3::new(0,0,-1);
        a.player=Player::new(Vec3::new(14.5,150.,14.5));
        a.world.set_block_quiet(c,CAMPFIRE_UNLIT);
        a.world.set_block_quiet(p,dispenser::block(dispenser::State{kind:Kind::Dispenser,facing:2,triggered:false}));
        a.world.set_block_quiet(lever,LEVER_OFF);
        let mut tool=ItemStack::new(&a.items,ITEM_FLINT_AND_STEEL,1);tool.enchants.set(Enchantment::Unbreaking,3);tool.name=crate::item::ItemName::new("Pederneira QA");
        let held=ItemStack::new(&a.items,ITEM_FLINT_AND_STEEL,1);a.survival.inventory.slots[0]=Some(held);
        a.world.dispensers.inventories.get_mut(&p).unwrap().slots[0]=Some(tool);
        let dir=std::env::temp_dir().join(format!("tc-qa-flint-unbreaking-{}",std::process::id()));
        struct Guard(std::path::PathBuf);impl Drop for Guard{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
        std::fs::create_dir(&dir).unwrap();let _guard=Guard(dir.clone());let path=dir.join("mundo.dvxl");
        let entry=WorldEntry{name:"QA".into(),slug:"qa-flint-unbreaking".into(),dir:dir.clone(),save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None};
        let mut worn=0;let mut spared=0;
        for i in 0..32{
            assert_eq!(a.redstone.toggle_lever(&mut a.world,lever),Some(true));a.tick_scoped_redstone(0.);
            for _ in 0..4{a.tick_scoped_redstone(0.05);}
            let random=a.world.dispensers.random(a.world.seed,p);
            if crate::survival::unbreaking_spares(3,random>>1){spared+=1;}else{worn+=1;tool.durability=tool.durability.map(|d|d-1);}
            assert_eq!(a.world.dispensers.inventories[&p].slots[0],Some(tool));assert_eq!(a.world.get_block(c),CAMPFIRE_LIT);
            assert_eq!(a.redstone.toggle_lever(&mut a.world,lever),Some(false));a.tick_scoped_redstone(0.);
            assert!(crate::campfire::set_lit(&mut a.world,c,false));
            if i==15{
                a.current_world=Some(entry.clone());assert!(a.save_game(),"{}",a.error_message);
                a.load_save_in_preview_scope(&path,None).unwrap();a.eco=None;
                assert_eq!(a.world.dispensers.inventories[&p].slots[0],Some(tool));assert_eq!(a.world.get_block(c),CAMPFIRE_UNLIT);
            }
        }
        assert!(worn>0&&spared>0);assert_eq!(worn+spared,32);assert_eq!(a.survival.inventory.slots[0],Some(held));assert!(a.drops.is_empty());
        let invalid=ItemStack{durability:Some(0),..tool};
        a.world.dispensers.inventories.get_mut(&p).unwrap().slots[0]=Some(invalid);
        assert_eq!(a.redstone.toggle_lever(&mut a.world,lever),Some(true));a.tick_scoped_redstone(0.);
        for _ in 0..4{a.tick_scoped_redstone(0.05);}
        assert_eq!(a.world.dispensers.inventories[&p].slots[0],Some(invalid));assert_eq!(a.world.get_block(c),CAMPFIRE_UNLIT);
        println!("DISPENSER_FLINT_UNBREAKING_OK samples=32 worn={} spared={} exact=1 player_unchanged=1 invalid_retained=1 reopens=1",worn,spared);
    }
}

#[cfg(test)]
mod arrow_pickup_app_tests{
    use super::*;
    use crate::{endgame::ProjectileOrigin,item::{ITEM_ARROW,ITEM_STICK,ItemName},
        enchant::Enchantment,save::save_version_of};
    #[test]
    fn dispenser_named_arrow_pulse_v98_ground_pickup_full_inventory_and_reopen(){
        let seed=98102;let mut app=App::build(AudioEngine::silent_for_test);
        app.base_seed=seed;app.world=World::new(seed);app.eco=None;
        app.screen=ShellScreen::Playing;app.survival.mode=GameMode::Survival;app.grabbed=true;
        app.settings.difficulty=crate::shell::Difficulty::Peaceful;
        app.player=Player::new(Vec3::new(12.5,150.,2.5));
        for x in 2..=14{for z in 2..=14{
            app.world.set_block_quiet(IVec3::new(x,149,z),STONE);
            for y in 150..=153{app.world.set_block_quiet(IVec3::new(x,y,z),crate::block::AIR);}
        }}
        for y in 150..=152{for z in 3..=10{app.world.set_block_quiet(IVec3::new(8,y,z),STONE);}}
        let p=IVec3::new(4,150,4);let lever=p+IVec3::new(0,0,-1);
        app.world.set_block_quiet(p,dispenser::block(dispenser::State{kind:Kind::Dispenser,facing:2,triggered:false}));
        app.world.set_block_quiet(lever,LEVER_OFF);
        let mut named=ItemStack{name:ItemName::new("Flecha recuperada"),..ItemStack::new(&app.items,ITEM_ARROW,1)};
        named.enchants.set(Enchantment::Unbreaking,2);
        app.world.dispensers.inventories.get_mut(&p).unwrap().slots[0]=Some(ItemStack{count:2,..named});
        let full=ItemStack::new(&app.items,ITEM_STICK,64);app.survival.inventory.slots=[Some(full);36];
        assert_eq!(app.redstone.toggle_lever(&mut app.world,lever),Some(true));app.tick_scoped_redstone(0.);
        for _ in 0..3{app.tick_scoped_redstone(0.05);assert!(app.endgame.projectiles.is_empty());}
        let mut prospective=app.world.dispensers.clone();prospective.advance(0.05);
        let random=prospective.random(app.world.seed,p);
        let expected_plain=dispenser::projectile(ITEM_ARROW,p,2,random).unwrap();
        app.tick_scoped_redstone(0.05);
        assert_eq!(app.world.dispensers.inventories[&p].slots[0],Some(named));
        assert_eq!(app.endgame.projectiles.len(),1);
        let shot=app.endgame.projectiles[0];assert_eq!(shot.arrow_pickup,Some(named));
        let mut physical=shot;physical.arrow_pickup=None;assert_eq!(physical,expected_plain);
        assert_eq!(shot.origin,ProjectileOrigin::Dispenser{pos:p});
        app.tick_projectiles(0.05,false);assert_eq!(app.endgame.projectiles.len(),1);
        let mid=app.endgame.projectiles[0];
        let dir=std::env::temp_dir().join(format!("tc-arrow-pickup-v98-{}",std::process::id()));
        struct Guard(std::path::PathBuf);impl Drop for Guard{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
        std::fs::create_dir(&dir).unwrap();let _guard=Guard(dir.clone());let path=dir.join("mundo.dvxl");
        let entry=WorldEntry{name:"QA".into(),slug:"qa-arrow-pickup-v98".into(),dir:dir.clone(),save_path:path.clone(),
            seed:None,mode:None,size_bytes:0,modified_unix:None};
        app.current_world=Some(entry.clone());assert!(app.save_game(),"{}",app.error_message);
        let bytes=std::fs::read(&path).unwrap();assert_eq!(save_version_of(&bytes),Some(98));
        let settle=|a:&mut App|{
            for _ in 0..24{if a.endgame.projectiles.is_empty(){break;}a.tick_projectiles(0.05,false);}
            assert!(a.endgame.projectiles.is_empty());assert_eq!(a.drops.len(),1);assert_eq!(a.drops[0].stack,named);
        };
        settle(&mut app);let expected=app.drops[0];
        app.load_save_in_preview_scope(&path,None).unwrap();app.current_world=Some(entry.clone());app.eco=None;
        assert_eq!(app.endgame.projectiles.as_slice(),&[mid]);assert!(app.drops.is_empty());
        settle(&mut app);assert_eq!(app.drops[0].pos,expected.pos);assert_eq!(app.drops[0].stack,expected.stack);
        assert!(app.save_game(),"{}",app.error_message);assert_eq!(save_version_of(&std::fs::read(&path).unwrap()),Some(70));
        app.load_save_in_preview_scope(&path,None).unwrap();app.current_world=Some(entry.clone());app.eco=None;
        assert_eq!(app.drops.len(),1);assert_eq!(app.drops[0].stack,named);
        for _ in 0..12{
            let near=app.drops[0].pos-Vec3::new(0.,0.8,0.);
            assert_eq!(update_drops(&mut app.drops,&app.world,near,&mut app.survival.inventory,&app.items,0.05),0);
        }
        assert_eq!(app.survival.inventory.slots,[Some(full);36]);assert_eq!(app.drops[0].stack,named);
        app.survival.inventory.slots[0]=None;
        for _ in 0..12{
            if app.drops.is_empty(){break;}
            let near=app.drops[0].pos-Vec3::new(0.,0.8,0.);
            update_drops(&mut app.drops,&app.world,near,&mut app.survival.inventory,&app.items,0.05);
        }
        assert!(app.drops.is_empty());assert_eq!(app.survival.inventory.slots[0],Some(named));
        assert_eq!(app.world.dispensers.inventories[&p].slots[0],Some(named));
        assert!(app.save_game(),"{}",app.error_message);assert_eq!(save_version_of(&std::fs::read(&path).unwrap()),Some(70));
        app.load_save_in_preview_scope(&path,None).unwrap();app.current_world=Some(entry);app.eco=None;
        for _ in 0..12{app.tick_scoped_redstone(0.05);app.tick_projectiles(0.05,false);}
        assert!(app.drops.is_empty());assert!(app.endgame.projectiles.is_empty());
        assert_eq!(app.survival.inventory.slots[0],Some(named));assert_eq!(app.world.dispensers.inventories[&p].slots[0],Some(named));
        println!("ARROW_PICKUP_V98_APP_OK pulse=4 source_count=2 metadata=1 unchanged_flight=1 exact_ground=1 full_refusal=1 pickup=1 reopens=3 downgrade=70 duplicate=0");
    }
}

#[cfg(test)]
mod expanded_generic_dispenser_tests{
    use super::*;
    use crate::{item::*,enchant::Enchantment};
    pub(super) const NEW:[ItemId;81]=[
        ITEM_BARREL, ITEM_BEEHIVE, ITEM_BEETROOT_SEEDS, ITEM_BEETROOT_SOUP,
        ITEM_BEE_NEST, ITEM_BOOK, ITEM_BOW, ITEM_BROWN_MUSHROOM,
        ITEM_CAKE, ITEM_CARROT, ITEM_CARROT_ON_A_STICK, ITEM_CHORUS_FLOWER,
        ITEM_CHORUS_FRUIT, ITEM_CHORUS_STEM, crate::dye_palette::COCOA_BEANS_ITEM, ITEM_COMPARATOR,
        ITEM_COMPASS, ITEM_COOKIE, ITEM_INFERNAL_FUNGUS, ITEM_DEAD_BUSH,
        ITEM_DIAMOND_AXE, ITEM_DIAMOND_HOE, ITEM_DIAMOND_PICKAXE, ITEM_DIAMOND_SHOVEL,
        ITEM_DIAMOND_SWORD, ITEM_DIRT_PATH, ITEM_DRAGON_BREATH, ITEM_DRAGON_EGG,
        ITEM_ENCHANTED_BOOK, ITEM_EYE_OF_ENDER, ITEM_ENDER_PEARL, ITEM_END_CRYSTAL,
        ITEM_FINAL_FRAME, ITEM_FISHING_ROD, ITEM_GLOW_INK_SAC, ITEM_GLOW_ITEM_FRAME,
        ITEM_HONEY_BOTTLE, ITEM_INK_SAC, ITEM_IRON_AXE, ITEM_IRON_HOE,
        ITEM_IRON_PICKAXE, ITEM_IRON_SHOVEL, ITEM_IRON_SWORD, ITEM_ITEM_FRAME,
        ITEM_JACK_O_LANTERN, ITEM_MELON_BLOCK, ITEM_MELON_SEEDS, ITEM_MILK_BUCKET,
        ITEM_MUSHROOM_STEW, ITEM_INFERNAL_BRICKS, ITEM_NETHER_WART, ITEM_CRIMSON_LEAVES,
        ITEM_WOODEN_DOOR, ITEM_OAK_HANGING_SIGN, ITEM_OAK_SIGN, ITEM_PAINTING,
        ITEM_POISONOUS_POTATO, ITEM_FLOWER, ITEM_POTATO, ITEM_PUMPKIN,
        ITEM_PUMPKIN_PIE, ITEM_PUMPKIN_SEEDS, ITEM_RABBIT_STEW, ITEM_REDSTONE_TORCH,
        ITEM_BED, ITEM_RED_MUSHROOM, ITEM_REPEATER, ITEM_STONE_AXE,
        ITEM_STONE_HOE, ITEM_STONE_PICKAXE, ITEM_PRESSURE_PLATE, ITEM_STONE_SHOVEL,
        ITEM_STONE_SWORD, ITEM_STRING, ITEM_TORCH, ITEM_SEEDS,
        ITEM_WOODEN_AXE, ITEM_WOODEN_HOE, ITEM_WOODEN_PICKAXE, ITEM_WOODEN_SHOVEL,
        ITEM_WOODEN_SWORD,
    ];
    const REFUSED:[ItemId;13]=[
        ITEM_CHEST,ITEM_CARVED_PUMPKIN,ITEM_SHIELD,ITEM_DRAGON_HEAD,
        ITEM_WITHER_SKULL,ITEM_FIREWORK_ROCKET,ITEM_SHULKER_BOX,ITEM_TNT,
        ITEM_GLOWSTONE,ITEM_HONEYCOMB,ITEM_COD_BUCKET,ITEM_OAK_BOAT,ITEM_MINECART,
    ];
    #[test]
    fn audited_generic_252_every_new_item_in_all_six_facings_real_pulse_and_save(){
        let seed=crate::hive_bundle::QA_SEED;
        let mut a=App::build(AudioEngine::silent_for_test);a.base_seed=seed;a.world=World::new(seed);a.eco=None;
        crate::hive_bundle::mark_arena(&mut a.world);
        a.screen=ShellScreen::Playing;a.grabbed=true;a.survival.mode=GameMode::Survival;
        a.player=Player::new(Vec3::new(13.5,150.,13.5));a.settings.difficulty=crate::shell::Difficulty::Peaceful;
        let unique:std::collections::HashSet<_>=NEW.into_iter().collect();assert_eq!(unique.len(),81);
        assert!(NEW.into_iter().all(dispenser::verified_generic_ejection));
        assert!(REFUSED.into_iter().all(|id|!dispenser::verified_generic_ejection(id)));
        let p=IVec3::new(8,150,8);let levers=[IVec3::new(1,0,0),IVec3::new(0,0,-1)];
        let install=|a:&mut App,pos:IVec3,facing:u8,slot:ItemStack|{
            let d=crate::observer::offset(facing);
            let ctrl=if d==levers[1]{levers[0]}else{levers[1]};
            a.world.set_block_quiet(pos,dispenser::block(dispenser::State{kind:Kind::Dispenser,facing,triggered:false}));
            for c in levers{a.world.set_block_quiet(pos+c,if c==ctrl{LEVER_OFF}else{crate::block::AIR});}
            a.world.dispensers.inventories.get_mut(&pos).unwrap().slots[0]=Some(slot);
            let lever=pos+ctrl;assert_eq!(a.redstone.toggle_lever(&mut a.world,lever),Some(true));a.tick_scoped_redstone(0.);
            assert!(a.world.dispensers.records().any(|(p,left,k)|p==pos&&left==200_000&&k==Kind::Dispenser));lever
        };
        let reset=|a:&mut App,lever:IVec3|{
            assert_eq!(a.redstone.toggle_lever(&mut a.world,lever),Some(false));a.tick_scoped_redstone(0.);
        };
        let mut expected=Vec::new();
        let mut tool_count=0;let mut two_count=0;
        for (i,id) in NEW.into_iter().enumerate(){
            for facing in 0..6{
                let mut stack=ItemStack::new(&a.items,id,if a.items.max_stack(id)>1{2}else{1});
                stack.name=ItemName::new(&format!("QA item {i} face {facing}"));
                if stack.count==2{two_count+=1;}
                if let Some(d)=stack.durability{stack.durability=Some(d.saturating_sub(1).max(1));
                    stack.enchants.set(Enchantment::Unbreaking,1);tool_count+=1;}
                if id==ITEM_ENCHANTED_BOOK{stack.enchants.set(Enchantment::Protection,2);}
                let lever=install(&mut a,p,facing,stack);let target=p+crate::observer::offset(facing);
                let original=a.world.get_block(target);
                for _ in 0..3{
                    a.tick_scoped_redstone(0.05);
                    assert_eq!(a.drops.len(),expected.len());assert_eq!(a.world.dispensers.inventories[&p].slots[0],Some(stack));
                }
                let mut prospective=a.world.dispensers.clone();prospective.advance(0.05);
                let random=prospective.random(a.world.seed,p);let one=ItemStack{count:1,..stack};
                let want=dispenser::ejection(one,p,facing,random);a.tick_scoped_redstone(0.05);
                assert_eq!(a.drops.len(),expected.len()+1);assert_eq!(a.drops.last(),Some(&want));
                assert_eq!(a.world.dispensers.inventories[&p].slots[0],(stack.count>1).then(||ItemStack{count:stack.count-1,..stack}));
                assert_eq!(a.world.get_block(target),original);
                expected.push(want);reset(&mut a,lever);
            }
        }
        assert_eq!(expected.len(),486);assert!(tool_count>0&&two_count>0);
        // Unsupported special routes must still neither consume nor eject
        // even when the selected slot contains a valid named instance.
        // Shield still refuses generic classification; its audited
        // specialized handler now has its own App proof, including exact
        // empty-target fallback. The other twelve remain unimplemented.
        let unsupported:Vec<_>=REFUSED.into_iter().filter(|id|*id!=ITEM_SHIELD).collect();
        assert_eq!(unsupported.len(),12);
        for id in unsupported{
            let mut stack=ItemStack::new(&a.items,id,1);stack.name=ItemName::new("QA especial");
            let lever=install(&mut a,p,2,stack);
            for _ in 0..4{a.tick_scoped_redstone(0.05);}
            assert_eq!(a.drops.len(),expected.len());assert_eq!(a.world.dispensers.inventories[&p].slots[0],Some(stack));
            reset(&mut a,lever);
        }
        // Two real packed hive payloads are unique carriers, not factory
        // copies. Transfer from their world block to the machine and drop.
        let mut hives=Vec::new();
        for (i,nest) in [false,true].into_iter().enumerate(){
            let at=IVec3::new(3+i as i32,150,10);
            a.world.set_block_quiet(at,crate::bee::HivePose{nest,facing:0,full:true}.id());
            a.world.bees.hives.get_mut(&at).unwrap().honey=crate::bee::HONEY_MAX;
            let mut stack=crate::hive_bundle::extract(&mut a.world,at,&mut a.survival.hive_bundles,&a.items).unwrap();
            stack.name=ItemName::new(if nest{"Ninho conservado"}else{"Colmeia conservada"});
            let id=stack.hive_payload.unwrap();let payload=a.survival.hive_bundles.get(id).unwrap().clone();
            assert_eq!(payload.honey,crate::bee::HONEY_MAX);
            let lever=install(&mut a,p,2,stack);
            for _ in 0..3{a.tick_scoped_redstone(0.05);}
            let mut prospective=a.world.dispensers.clone();prospective.advance(0.05);
            let want=dispenser::ejection(stack,p,2,prospective.random(a.world.seed,p));a.tick_scoped_redstone(0.05);
            assert_eq!(a.drops.last(),Some(&want));expected.push(want);reset(&mut a,lever);hives.push((id,payload));
        }
        assert_eq!(expected.len(),488);assert_eq!(a.drops,expected);
        // One new pending pulse for each direction; V70 stores the two
        // remaining ticks together with the prior 488 actual drops.
        let positions=[IVec3::new(4,150,4),IVec3::new(8,150,4),IVec3::new(12,150,4),
            IVec3::new(4,150,8),IVec3::new(8,150,8),IVec3::new(12,150,8)];
        let mut pending=Vec::new();
        for (facing,at) in positions.into_iter().enumerate(){
            let mut stack=ItemStack::new(&a.items,NEW[facing],1);
            stack.name=ItemName::new(&format!("QA pendente {facing}"));
            let _=install(&mut a,at,facing as u8,stack);
            pending.push((at,facing as u8,stack));
        }
        for _ in 0..2{a.tick_scoped_redstone(0.05);}
        assert_eq!(a.drops,expected);
        assert_eq!(a.world.dispensers.records().filter(|(_,left,k)|*left==100_000&&*k==Kind::Dispenser).count(),6);
        let dir=std::env::temp_dir().join(format!("tc-qa-generic252-{}",std::process::id()));
        struct Guard(std::path::PathBuf);impl Drop for Guard{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
        std::fs::create_dir(&dir).unwrap();let _guard=Guard(dir.clone());let path=dir.join("mundo.dvxl");
        let entry=WorldEntry{name:"QA".into(),slug:"qa-generic252".into(),dir:dir.clone(),save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None};
        a.current_world=Some(entry.clone());assert!(a.save_game(),"{}",a.error_message);
        assert_eq!(save::save_version_of(&std::fs::read(&path).unwrap()),Some(70));
        a.load_save_in_preview_scope(&path,None).unwrap();a.current_world=Some(entry.clone());a.eco=None;
        assert_eq!(a.drops,expected);
        for &(at,_,stack) in &pending{assert_eq!(a.world.dispensers.inventories[&at].slots[0],Some(stack));}
        assert_eq!(a.world.dispensers.records().filter(|(_,left,k)|*left==100_000&&*k==Kind::Dispenser).count(),6);
        a.tick_scoped_redstone(0.05);assert_eq!(a.drops,expected);
        a.tick_scoped_redstone(0.05);assert_eq!(a.drops.len(),expected.len()+6);
        for &(at,facing,stack) in &pending{
            assert!(a.world.dispensers.inventories[&at].slots[0].is_none());
            let origin=dispenser::ejection(stack,at,facing,0).pos;
            assert_eq!(a.drops.iter().filter(|d|d.stack==stack&&d.pos==origin).count(),1);
        }
        assert_eq!(&a.drops[..expected.len()],expected.as_slice());
        let final_drops=a.drops.clone();
        assert!(a.save_game(),"{}",a.error_message);a.load_save_in_preview_scope(&path,None).unwrap();a.current_world=Some(entry);a.eco=None;
        for _ in 0..8{a.tick_scoped_redstone(0.05);}assert_eq!(a.drops,final_drops);
        for (id,payload) in hives{
            assert_eq!(a.survival.hive_bundles.get(id),Some(&payload));
            assert_eq!(a.drops.iter().filter(|d|d.stack.hive_payload==Some(id)).count(),1);
        }
        println!("DISPENSER_GENERIC_252_APP_OK prior=171 added=81 faces=6 pulses=486 exact=486 tools={tool_count} stacks={two_count} special_retained=12 shield_special=1 hive_payloads=2 pending=6 drops=494 reopens=2 duplicate=0");
    }
}

#[cfg(test)]
mod shield_dispenser_tests{
    use super::*;
    use crate::{armor_stand::{Stand,QA_SEED,mark_arena},item::{ITEM_SHIELD,ITEM_STICK,ITEM_PAPER,ItemName},enchant::Enchantment};
    #[test]
    fn shield_machine_empty_offhand_occupied_armless_conflict_exact_fallback_and_save(){
        let mut a=App::build(AudioEngine::silent_for_test);a.base_seed=QA_SEED;a.world=World::new(QA_SEED);
        mark_arena(&mut a.world);a.eco=None;a.screen=ShellScreen::Playing;a.grabbed=true;
        a.survival.mode=GameMode::Survival;a.settings.difficulty=crate::shell::Difficulty::Peaceful;
        let p=IVec3::new(4,150,4);let s=IVec3::new(8,150,4);let e=IVec3::new(12,150,4);
        let c=IVec3::new(8,150,8);let d=IVec3::new(4,150,8);let h=IVec3::new(12,150,8);
        let face=IVec3::new(1,0,0);let ctrl=IVec3::new(0,0,-1);
        let feet=|at:IVec3|Vec3::new(at.x as f32+0.5,at.y as f32,at.z as f32+0.5);
        a.player=Player::new(Vec3::new(13.5,150.,13.5));
        for at in [p,s,e,c,d,h]{a.world.set_block_quiet(at+face+IVec3::new(0,-1,0),STONE);}
        // Both local stands are armless (empty armor, no hidden hand).
        // The player overlaps the first stand only after valid placement.
        for at in [p,s]{assert!(a.world.place_armor_stand_qa(Stand::new(feet(at+face),0.).unwrap(),a.player.aabb()));}
        a.player=Player::new(feet(p+face));
        let named=|a:&App,name:&str|{
            let mut stack=ItemStack::new(&a.items,ITEM_SHIELD,1);
            stack.name=ItemName::new(name);stack.durability=stack.durability.map(|n|n-7);
            stack.enchants.set(Enchantment::Unbreaking,2);stack
        };
        let player_shield=named(&a,"Escudo jogador");
        let stand_shield=named(&a,"Escudo suporte");
        let empty_shield=named(&a,"Escudo sem alvo");
        let occupied_shield=named(&a,"Escudo ocupado");
        let conflict_shield=named(&a,"Escudo conflito");
        let dropper_shield=named(&a,"Escudo ejetor");
        let horse_shield=named(&a,"Escudo cavalo");
        let full=ItemStack::new(&a.items,ITEM_STICK,64);a.survival.inventory.slots=[Some(full);36];
        let paper=ItemStack{name:ItemName::new("Mao ocupada"),..ItemStack::new(&a.items,ITEM_PAPER,1)};
        let install=|a:&mut App,at:IVec3,kind:Kind,stack:ItemStack|{
            a.world.set_block_quiet(at,dispenser::block(dispenser::State{kind,facing:2,triggered:false}));
            a.world.set_block_quiet(at+ctrl,LEVER_OFF);a.world.dispensers.inventories.get_mut(&at).unwrap().slots[0]=Some(stack);
        };
        let power=|a:&mut App,at:IVec3,on:bool|{
            assert_eq!(a.redstone.toggle_lever(&mut a.world,at+ctrl),Some(on));a.tick_scoped_redstone(0.);
        };
        let pulse=|a:&mut App,at:IVec3|{power(a,at,true);for _ in 0..4{a.tick_scoped_redstone(0.05);}};
        for (at,stack) in [(p,player_shield),(s,stand_shield),(e,empty_shield)]{install(&mut a,at,Kind::Dispenser,stack);power(&mut a,at,true);}
        for _ in 0..2{a.tick_scoped_redstone(0.05);}
        assert!(a.survival.offhand().is_none()&&a.drops.is_empty());
        assert_eq!(a.world.dispensers.records().filter(|(_,left,k)|*left==100_000&&*k==Kind::Dispenser).count(),3);
        let dir=std::env::temp_dir().join(format!("tc-shield-dispenser-{}",std::process::id()));
        struct Guard(std::path::PathBuf);impl Drop for Guard{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
        std::fs::create_dir(&dir).unwrap();let _guard=Guard(dir.clone());let path=dir.join("mundo.dvxl");
        let entry=WorldEntry{name:"QA".into(),slug:"qa-shield-dispenser".into(),dir:dir.clone(),save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None};
        a.current_world=Some(entry.clone());assert!(a.save_game(),"{}",a.error_message);
        a.load_save_in_preview_scope(&path,None).unwrap();a.current_world=Some(entry.clone());a.eco=None;
        assert!(crate::armor_stand::qa_scope(&a.world));
        assert_eq!(a.world.dispensers.records().filter(|(_,left,k)|*left==100_000&&*k==Kind::Dispenser).count(),3);
        a.tick_scoped_redstone(0.05);assert!(a.survival.offhand().is_none()&&a.drops.is_empty());
        a.tick_scoped_redstone(0.05);
        assert_eq!(a.survival.offhand(),Some(player_shield));
        assert_eq!(a.survival.inventory.slots,[Some(full);36]);assert_eq!(a.survival.armor,[None;4]);
        assert!(a.world.armor_stands().iter().all(|s|s.armor==[None;4]));
        assert_eq!(a.drops.len(),2);
        for stack in [stand_shield,empty_shield]{assert_eq!(a.drops.iter().filter(|d|d.stack==stack).count(),1);}
        assert!([p,s,e].into_iter().all(|at|a.world.dispensers.inventories[&at].slots[0].is_none()));
        assert!(a.save_game(),"{}",a.error_message);a.load_save_in_preview_scope(&path,None).unwrap();a.current_world=Some(entry.clone());a.eco=None;
        assert_eq!(a.survival.offhand(),Some(player_shield));assert_eq!(a.survival.inventory.slots,[Some(full);36]);
        // Occupied offhand retains the equipped shield; exact new stack
        // is ejected normally. A non-shield occupant also blocks swapping.
        power(&mut a,p,false);a.world.dispensers.inventories.get_mut(&p).unwrap().slots[0]=Some(occupied_shield);pulse(&mut a,p);
        assert_eq!(a.survival.offhand(),Some(player_shield));assert_eq!(a.drops.iter().filter(|d|d.stack==occupied_shield).count(),1);
        // Move the first shield to a fixture inventory slot, keeping it
        // as the exact same stack while testing a different offhand item.
        a.survival.inventory.slots[0]=a.survival.offhand();a.survival.set_offhand(Some(paper),&a.items).unwrap();
        power(&mut a,p,false);a.world.dispensers.inventories.get_mut(&p).unwrap().slots[0]=Some(occupied_shield);pulse(&mut a,p);
        assert_eq!(a.survival.offhand(),Some(paper));assert_eq!(a.drops.iter().filter(|d|d.stack==occupied_shield).count(),2);
        a.survival.inventory.slots[1]=a.survival.offhand();a.survival.set_offhand(None,&a.items).unwrap();
        // Unmodeled living entity overlap conservatively refuses instead
        // of guessing Java candidate order or inventing an equipment slot.
        a.player=Player::new(feet(c+face));let mob=Mob::new(MobKind::Zombie,feet(c+face),5501);a.mobs.push(mob);
        install(&mut a,c,Kind::Dispenser,conflict_shield);pulse(&mut a,c);
        assert!(a.survival.offhand().is_none());assert_eq!(a.world.dispensers.inventories[&c].slots[0],Some(conflict_shield));
        assert_eq!(a.drops.len(),4);a.mobs.retain(|m|m.id!=5501);
        // Separate horse registry also cannot silently become an eligible
        // hand recipient. Its empty saddle/armor do not imply offhand.
        a.player=Player::new(feet(h+face));
        assert!(a.horses.restore(&[crate::horse::HorseRecord{id:5502,pos:feet(h+face),yaw:0.,temper:0,tamed:true,saddled:false,health:20.,armor:None}]));
        install(&mut a,h,Kind::Dispenser,horse_shield);pulse(&mut a,h);
        assert!(a.survival.offhand().is_none());assert_eq!(a.world.dispensers.inventories[&h].slots[0],Some(horse_shield));assert_eq!(a.drops.len(),4);
        a.player=Player::new(feet(d+face));
        install(&mut a,d,Kind::Dropper,dropper_shield);pulse(&mut a,d);
        assert!(a.survival.offhand().is_none());assert_eq!(a.drops.len(),5);assert_eq!(a.drops.last().unwrap().stack,dropper_shield);
        let final_drops=a.drops.clone();assert!(a.save_game(),"{}",a.error_message);
        a.load_save_in_preview_scope(&path,None).unwrap();a.current_world=Some(entry);a.eco=None;
        for _ in 0..8{a.tick_scoped_redstone(0.05);}
        assert!(a.survival.offhand().is_none());assert_eq!(a.survival.inventory.slots[0],Some(player_shield));
        assert_eq!(a.survival.inventory.slots[1],Some(paper));assert_eq!(a.drops,final_drops);
        assert_eq!(a.world.dispensers.inventories[&c].slots[0],Some(conflict_shield));
        assert_eq!(a.world.dispensers.inventories[&h].slots[0],Some(horse_shield));
        assert!(a.world.armor_stands().iter().all(|s|s.armor==[None;4]));assert_eq!(a.horses.records()[0].id,5502);
        println!("DISPENSER_SHIELD_APP_OK empty_offhand=1 full_inventory=1 armless_overlap=1 armless_drop=1 empty_drop=1 occupied_drop=2 mob_conflict=1 horse_conflict=1 dropper=1 named_wear=1 pending=3 reopens=3 duplicate=0");
    }
}

#[cfg(test)]
mod dispenser_stand_placement_tests{
    use super::*;
    use crate::{armor_stand::{Stand,QA_SEED,mark_arena},item::{ITEM_ARMOR_STAND,ItemName},
        block::{AIR,WATER},enchant::Enchantment};
    #[test]
    fn dispenser_stand_exact_five_poses_and_conservative_obstructions_save(){
        let mut a=App::build(AudioEngine::silent_for_test);a.base_seed=QA_SEED;a.world=World::new(QA_SEED);
        mark_arena(&mut a.world);a.eco=None;a.screen=ShellScreen::Playing;a.grabbed=true;
        a.survival.mode=GameMode::Survival;a.settings.difficulty=crate::shell::Difficulty::Peaceful;
        a.player=Player::new(Vec3::new(14.5,151.,14.5));
        let machines=[IVec3::new(4,151,4),IVec3::new(8,151,4),IVec3::new(12,151,4),
            IVec3::new(4,151,8),IVec3::new(8,150,8),IVec3::new(12,153,8)];
        let rots=[0,8,12,4,12,12];
        let plain=ItemStack::new(&a.items,ITEM_ARMOR_STAND,1);
        let double=ItemStack{count:2,..plain};
        let mut named=ItemStack{name:ItemName::new("Suporte com nome"),..plain};
        named.enchants.set(Enchantment::Unbreaking,1);
        let blocked=IVec3::new(4,151,12);let water=IVec3::new(8,151,12);let special=IVec3::new(12,151,12);
        let occupied=IVec3::new(4,151,16);let mob=IVec3::new(8,151,16);let player=IVec3::new(12,151,16);
        let dropper=IVec3::new(4,151,20);let horse=IVec3::new(8,151,20);
        let face=IVec3::new(1,0,0);let pos=|p:IVec3|Vec3::new(p.x as f32+0.5,p.y as f32,p.z as f32+0.5);
        // Direct conversion is valid for all six orientation values, but
        // down faces an obstacle in ordinary full-block geometry.
        for (i,p) in machines.into_iter().enumerate(){
            let at=p+crate::observer::offset(i as u8);
            let st=Stand::from_dispenser_qa(at,i as u8).unwrap();
            assert_eq!(st.pos,pos(at));assert_eq!(st.rotation,rots[i]);assert_eq!(st.armor,[None;4]);assert_eq!(st.vertical,0.);
            a.world.set_block_quiet(at+IVec3::new(0,-1,0),STONE);
            a.world.set_block_quiet(at,AIR);a.world.set_block_quiet(at+IVec3::new(0,1,0),AIR);
        }
        assert!(Stand::from_dispenser_qa(machines[0],6).is_none());
        for p in [blocked,water,special,occupied,mob,player,dropper,horse]{
            let at=p+face;
            a.world.set_block_quiet(at+IVec3::new(0,-1,0),STONE);
            a.world.set_block_quiet(at,AIR);a.world.set_block_quiet(at+IVec3::new(0,1,0),AIR);
        }
        a.world.set_block_quiet(blocked+face+IVec3::new(0,1,0),STONE);
        a.world.set_block_quiet(water+face,WATER);
        let existing=Stand::new(pos(occupied+face),0.).unwrap();
        assert!(a.world.place_armor_stand_qa(existing.clone(),a.player.aabb()));
        let mut pig=Mob::new(MobKind::Pig,pos(mob+face),7701);pig.farm_kept=true;a.mobs.push(pig);
        assert!(a.horses.restore(&[crate::horse::HorseRecord{id:7702,pos:pos(horse+face),yaw:0.,temper:0,tamed:true,saddled:false,health:20.,armor:None}]));
        a.player=Player::new(pos(player+face));
        let install=|a:&mut App,p:IVec3,facing:u8,kind:Kind,stack:ItemStack|{
            let ctrl=if facing==0{IVec3::new(1,0,0)}else{IVec3::new(0,0,-1)};
            a.world.set_block_quiet(p,dispenser::block(dispenser::State{kind,facing,triggered:false}));
            a.world.set_block_quiet(p+ctrl,LEVER_OFF);
            a.world.dispensers.inventories.get_mut(&p).unwrap().slots[0]=Some(stack);
            assert_eq!(a.redstone.toggle_lever(&mut a.world,p+ctrl),Some(true));a.tick_scoped_redstone(0.);
        };
        for (i,p) in machines.into_iter().enumerate(){install(&mut a,p,i as u8,Kind::Dispenser,double);}
        for p in [blocked,water,occupied,mob,player,horse]{install(&mut a,p,2,Kind::Dispenser,double);}
        install(&mut a,special,2,Kind::Dispenser,named);
        install(&mut a,dropper,2,Kind::Dropper,named);
        for _ in 0..2{a.tick_scoped_redstone(0.05);}
        assert_eq!(a.world.armor_stands(),&[existing.clone()]);assert!(a.drops.is_empty());
        assert_eq!(a.world.dispensers.records().filter(|(_,left,_)|*left==100_000).count(),14);
        let dir=std::env::temp_dir().join(format!("tc-qa-stand-dispense-{}",std::process::id()));
        struct Guard(std::path::PathBuf);impl Drop for Guard{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
        std::fs::create_dir(&dir).unwrap();let _guard=Guard(dir.clone());let path=dir.join("mundo.dvxl");
        let entry=WorldEntry{name:"QA".into(),slug:"qa-stand-dispense".into(),dir:dir.clone(),save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None};
        a.current_world=Some(entry.clone());assert!(a.save_game(),"{}",a.error_message);
        assert_eq!(save::save_version_of(&std::fs::read(&path).unwrap()),Some(70));
        a.load_save_in_preview_scope(&path,None).unwrap();a.current_world=Some(entry.clone());a.eco=None;
        assert!(crate::armor_stand::qa_scope(&a.world));
        assert_eq!(a.world.dispensers.records().filter(|(_,left,_)|*left==100_000).count(),14);
        a.tick_scoped_redstone(0.05);assert_eq!(a.world.armor_stands(),&[existing.clone()]);assert!(a.drops.is_empty());
        a.tick_scoped_redstone(0.05);
        let verify=|a:&App|{
            assert_eq!(a.world.armor_stands().len(),6);
            assert_eq!(a.world.armor_stands().iter().filter(|v|**v==existing).count(),1);
            for (i,p) in machines.into_iter().enumerate().take(5){
                let at=p+crate::observer::offset(i as u8);
                let wanted=Stand::from_dispenser_qa(at,i as u8).unwrap();
                assert_eq!(a.world.armor_stands().iter().filter(|st|**st==wanted).count(),1,"face {i}");
                assert_eq!(a.world.dispensers.inventories[&p].slots[0],Some(plain));
            }
            for p in [machines[5],blocked,water,occupied,mob,player,horse]{
                assert_eq!(a.world.dispensers.inventories[&p].slots[0],Some(double),"retained {p:?}");
            }
            assert_eq!(a.world.dispensers.inventories[&special].slots[0],Some(named));
            assert!(a.world.dispensers.inventories[&dropper].slots[0].is_none());
            assert_eq!(a.drops.len(),1);assert_eq!(a.drops[0].stack,named);
        };
        verify(&a);let before=a.world.armor_stands().to_vec();
        assert!(a.save_game(),"{}",a.error_message);a.load_save_in_preview_scope(&path,None).unwrap();a.current_world=Some(entry);a.eco=None;
        for _ in 0..8{a.tick_scoped_redstone(0.05);}verify(&a);assert_eq!(a.world.armor_stands(),before.as_slice());
        // Unsigned ordinary worlds still have no represented stand state.
        let mut normal=App::build(AudioEngine::silent_for_test);normal.base_seed=42;normal.world=World::new(42);normal.eco=None;
        normal.screen=ShellScreen::Playing;normal.grabbed=true;let p=IVec3::new(4,151,4);
        normal.world.set_block_quiet(p+face+IVec3::new(0,-1,0),STONE);
        install(&mut normal,p,2,Kind::Dispenser,double);
        for _ in 0..4{normal.tick_scoped_redstone(0.05);}
        assert!(normal.world.armor_stands().is_empty()&&normal.drops.is_empty());
        assert_eq!(normal.world.dispensers.inventories[&p].slots[0],Some(double));
        println!("DISPENSER_STAND_APP_OK rotations=6 placed=5 exact_pose=5 down_conflict=1 block=1 fluid=1 stand_conflict=1 mob_conflict=1 player_conflict=1 horse_conflict=1 metadata_retained=1 unsigned_retained=1 dropper=1 pending=14 reopens=2 duplicate=0");
    }
}

#[cfg(test)]
mod family_generic_dispenser_tests{
    use super::*;
    use crate::{item::*,block::{AIR,DIRT}};
    // Independent fixture IDs: palette 689–719 (white wool is old ID),
    // the 31 original proven non-water drink variants, and only the actual
    // 19 Java 1.21.1 discs when their local feature exists.
    pub(super) fn expected_variants()->Vec<ItemId>{
        let mut out:Vec<_>=(689..=719).map(ItemId).collect();
        out.extend([506,512,516,518,522,524,526,528,530,532,534,536,538,540,
            542,544,548,550,554,556,560,562,566,568,570,572,574,576,578,580,582].into_iter().map(ItemId));
        #[cfg(feature="experimental-jukebox")]
        out.extend((744..=762).map(ItemId));
        out
    }
    #[test]
    fn ordinary_color_drink_disc_families_pulse_eject_exact_and_keep_specials(){
        let seed=33301;let mut a=App::build(AudioEngine::silent_for_test);
        a.base_seed=seed;a.world=World::new(seed);a.eco=None;a.screen=ShellScreen::Playing;a.grabbed=true;
        a.survival.mode=GameMode::Survival;a.settings.difficulty=crate::shell::Difficulty::Peaceful;
        a.player=Player::new(Vec3::new(13.5,150.,13.5));
        let variants=expected_variants();let discs=if cfg!(feature="experimental-jukebox"){19}else{0};
        assert_eq!(variants.len(),62+discs);
        assert_eq!(variants.iter().copied().collect::<std::collections::HashSet<_>>().len(),variants.len());
        assert!(variants.iter().all(|&id|a.items.get(id).is_some()&&dispenser::verified_generic_ejection(id)));
        for c in crate::dye_palette::DyeColor::ALL{
            assert!(variants.contains(&c.dye()));if c!=crate::dye_palette::DyeColor::White{assert!(variants.contains(&c.wool()));}
        }
        let all_drink:Vec<_>=crate::alchemy::all_potions().into_iter().filter(|s|!s.splash&&s.kind!=crate::alchemy::PotionKind::Water)
            .map(crate::alchemy::potion_item).collect();
        assert_eq!(all_drink.len(),31+3);
        let turtle_drink=[ItemId(2604),ItemId(2606),ItemId(2608)];
        assert_eq!(all_drink.iter().copied().filter(|id|!variants.contains(id)).collect::<Vec<_>>(),turtle_drink);
        let drink:Vec<_>=all_drink.into_iter().filter(|id|!turtle_drink.contains(id)).collect();
        assert_eq!(drink.len(),31);assert!(drink.iter().all(|id|variants.contains(id)));
        #[cfg(feature="experimental-jukebox")]
        assert_eq!(crate::jukebox::DISC_NAMES,["13","cat","blocks","chirp","far","mall","mellohi","stal","strad",
            "ward","11","wait","pigstep","otherside","5","relic","creator","creator_music_box","precipice"]);
        assert!(!dispenser::verified_generic_ejection(ITEM_WATER_BOTTLE));
        assert!(!dispenser::verified_generic_ejection(ItemId(763))&&!dispenser::verified_generic_ejection(ItemId(764)));
        let p=IVec3::new(8,150,8);let levers=[IVec3::new(1,0,0),IVec3::new(0,0,-1)];
        let install=|a:&mut App,pos:IVec3,facing:u8,stack:ItemStack|{
            let d=crate::observer::offset(facing);let c=if d==levers[1]{levers[0]}else{levers[1]};
            a.world.set_block_quiet(pos+d,AIR);
            a.world.set_block_quiet(pos,dispenser::block(dispenser::State{kind:Kind::Dispenser,facing,triggered:false}));
            for p in levers{a.world.set_block_quiet(pos+p,if p==c{LEVER_OFF}else{AIR});}
            a.world.dispensers.inventories.get_mut(&pos).unwrap().slots[0]=Some(stack);
            let lever=pos+c;assert_eq!(a.redstone.toggle_lever(&mut a.world,lever),Some(true));a.tick_scoped_redstone(0.);
            assert!(a.world.dispensers.records().any(|(p,left,k)|p==pos&&left==200_000&&k==Kind::Dispenser));lever
        };
        let reset=|a:&mut App,lever:IVec3|{assert_eq!(a.redstone.toggle_lever(&mut a.world,lever),Some(false));a.tick_scoped_redstone(0.);};
        let mut expected=Vec::new();let mut dirt_potions=0;
        for (i,id) in variants.iter().copied().enumerate(){
            for facing in 0..6{
                let qty=a.items.max_stack(id).min(2);assert!(qty>0);
                let stack=ItemStack{name:ItemName::new(&format!("QA familia {i} f{facing}")),..ItemStack::new(&a.items,id,qty)};
                let lever=install(&mut a,p,facing,stack);let at=p+crate::observer::offset(facing);
                // Every admitted drinking potion uses the same exact
                // fallback on dirt, including the original water-handler
                // condition's potential block tag. Only water is excluded.
                if drink.contains(&id){a.world.set_block_quiet(at,DIRT);dirt_potions+=1;}
                let prior=a.world.get_block(at);
                for _ in 0..3{a.tick_scoped_redstone(0.05);assert_eq!(a.drops.len(),expected.len());
                    assert_eq!(a.world.dispensers.inventories[&p].slots[0],Some(stack));}
                let one=ItemStack{count:1,..stack};let mut prospective=a.world.dispensers.clone();prospective.advance(0.05);
                let want=dispenser::ejection(one,p,facing,prospective.random(a.world.seed,p));a.tick_scoped_redstone(0.05);
                assert_eq!(a.drops.len(),expected.len()+1);assert_eq!(a.drops.last(),Some(&want));
                assert_eq!(a.world.dispensers.inventories[&p].slots[0],(qty>1).then(||ItemStack{count:qty-1,..stack}));
                assert_eq!(a.world.get_block(at),prior);expected.push(want);reset(&mut a,lever);
            }
        }
        assert_eq!(dirt_potions,186);assert_eq!(expected.len(),variants.len()*6);
        // All actual arremessáveis remain specialized/unimplemented.
        let all_splash:Vec<_>=crate::alchemy::all_potions().into_iter().filter(|s|s.splash).map(crate::alchemy::potion_item).collect();
        assert_eq!(all_splash.len(),32+3);
        let turtle_splash=[ItemId(2605),ItemId(2607),ItemId(2609)];
        assert_eq!(all_splash.iter().copied().filter(|id|id.0>=2600).collect::<Vec<_>>(),turtle_splash);
        let splash:Vec<_>=all_splash.into_iter().filter(|id|!turtle_splash.contains(id)).collect();
        assert_eq!(splash.len(),32);
        for id in splash.iter().copied().chain(std::iter::once(ITEM_WATER_BOTTLE)){
            assert!(!dispenser::verified_generic_ejection(id));
            let stack=ItemStack{name:ItemName::new("QA especial"),..ItemStack::new(&a.items,id,1)};
            let lever=install(&mut a,p,2,stack);let at=p+crate::observer::offset(2);
            a.world.set_block_quiet(at,DIRT);
            for _ in 0..4{a.tick_scoped_redstone(0.05);}
            assert_eq!(a.drops.len(),expected.len());assert_eq!(a.world.dispensers.inventories[&p].slots[0],Some(stack));
            assert_eq!(a.world.get_block(at),DIRT);assert!(a.endgame.projectiles.is_empty());reset(&mut a,lever);
        }
        #[cfg(feature="experimental-jukebox")]
        {
            let disc=ItemStack{name:ItemName::new("Disco nao inserido"),..ItemStack::new(&a.items,crate::jukebox::disc_id("cat").unwrap(),1)};
            let lever=install(&mut a,p,2,disc);let at=p+crate::observer::offset(2);
            a.world.set_block_quiet(at,crate::jukebox::JUKEBOX_BLOCK);
            for _ in 0..3{a.tick_scoped_redstone(0.05);}
            let mut prospective=a.world.dispensers.clone();prospective.advance(0.05);
            let want=dispenser::ejection(disc,p,2,prospective.random(a.world.seed,p));a.tick_scoped_redstone(0.05);
            assert_eq!(a.drops.last(),Some(&want));assert_eq!(a.world.get_block(at),crate::jukebox::JUKEBOX_BLOCK);
            assert!(a.world.jukebox_record(at).is_none());assert!(a.world.dispensers.inventories[&p].slots[0].is_none());
            expected.push(want);reset(&mut a,lever);
        }
        assert_eq!(a.drops,expected);
        let positions=[IVec3::new(4,150,4),IVec3::new(8,150,4),IVec3::new(12,150,4),
            IVec3::new(4,150,8),IVec3::new(8,150,8),IVec3::new(12,150,8)];
        let mut pending=Vec::new();
        // Pending includes colors, drinks and (if enabled) actual disc
        // identifiers, not merely six copies of one synthetic item.
        let sample=[variants[0],variants[15],variants[16],drink[0],drink[30],variants[variants.len()-1]];
        for (facing,at) in positions.into_iter().enumerate(){
            let stack=ItemStack{name:ItemName::new(&format!("QA familia pendente {facing}")),..ItemStack::new(&a.items,sample[facing],1)};
            let _=install(&mut a,at,facing as u8,stack);pending.push((at,facing as u8,stack));
        }
        for _ in 0..2{a.tick_scoped_redstone(0.05);}
        assert_eq!(a.drops,expected);assert_eq!(a.world.dispensers.records().filter(|(_,left,k)|*left==100_000&&*k==Kind::Dispenser).count(),6);
        let dir=std::env::temp_dir().join(format!("tc-qa-generic-families-{}",std::process::id()));
        struct Guard(std::path::PathBuf);impl Drop for Guard{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
        std::fs::create_dir(&dir).unwrap();let _guard=Guard(dir.clone());let path=dir.join("mundo.dvxl");
        let entry=WorldEntry{name:"QA".into(),slug:"qa-generic-families".into(),dir:dir.clone(),save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None};
        a.current_world=Some(entry.clone());assert!(a.save_game(),"{}",a.error_message);
        let bytes=std::fs::read(&path).unwrap();assert_eq!(save::save_version_of(&bytes),Some(70));
        #[cfg(feature="experimental-jukebox")]
        assert_eq!(u32::from_le_bytes(bytes[bytes.len()-12..bytes.len()-8].try_into().unwrap()),67);
        a.load_save_in_preview_scope(&path,None).unwrap();a.current_world=Some(entry.clone());a.eco=None;
        assert_eq!(a.drops,expected);assert_eq!(a.world.dispensers.records().filter(|(_,left,k)|*left==100_000&&*k==Kind::Dispenser).count(),6);
        for &(at,_,stack) in &pending{assert_eq!(a.world.dispensers.inventories[&at].slots[0],Some(stack));}
        a.tick_scoped_redstone(0.05);assert_eq!(a.drops,expected);
        a.tick_scoped_redstone(0.05);assert_eq!(a.drops.len(),expected.len()+6);
        for &(at,facing,stack) in &pending{assert!(a.world.dispensers.inventories[&at].slots[0].is_none());
            let origin=dispenser::ejection(stack,at,facing,0).pos;assert_eq!(a.drops.iter().filter(|d|d.stack==stack&&d.pos==origin).count(),1);}
        assert_eq!(&a.drops[..expected.len()],expected.as_slice());let final_drops=a.drops.clone();
        assert!(a.save_game(),"{}",a.error_message);a.load_save_in_preview_scope(&path,None).unwrap();a.current_world=Some(entry);a.eco=None;
        for _ in 0..8{a.tick_scoped_redstone(0.05);}assert_eq!(a.drops,final_drops);
        println!("DISPENSER_GENERIC_FAMILIES_APP_OK prior=252 total={} dyes=16 colored_wool=15 drinks=31 discs={} faces=6 pulses={} dirt_potions=186 splash_retained=32 water_retained=1 disc_no_insert={} pending=6 drops={} reopens=2 duplicate=0",
            252+variants.len(),discs,variants.len()*6,u8::from(discs>0),a.drops.len());
    }

    #[test]
    fn turtle_master_drinks_eject_six_faces_and_keep_splash_v116() {
        let mut a=App::build(AudioEngine::silent_for_test);
        a.base_seed=33301;a.world=World::new(33301);a.eco=None;a.screen=ShellScreen::Playing;a.grabbed=true;
        a.survival.mode=GameMode::Survival;a.settings.difficulty=crate::shell::Difficulty::Peaceful;
        a.player=Player::new(Vec3::new(13.5,150.,13.5));
        // Exact IDs from the new separate turtle-master catalog. Same
        // PotionItem (not water) uses the already-audited default ejection.
        // Splash remains a specialized path and is not made generic.
        let drink=[ItemId(2604),ItemId(2606),ItemId(2608)];
        let splash=[ItemId(2605),ItemId(2607),ItemId(2609)];
        let p=IVec3::new(8,150,8);
        let install=|a:&mut App,pos:IVec3,f:u8,stack:ItemStack|{
            let d=crate::observer::offset(f);let side=IVec3::new(0,0,-1);
            let lever=pos+if d==side{IVec3::new(1,0,0)}else{side};
            a.world.set_block_quiet(pos+d,DIRT);
            a.world.set_block_quiet(pos,dispenser::block(dispenser::State{kind:Kind::Dispenser,facing:f,triggered:false}));
            a.world.set_block_quiet(lever,LEVER_OFF);
            a.world.dispensers.inventories.get_mut(&pos).unwrap().slots[0]=Some(stack);
            assert_eq!(a.redstone.toggle_lever(&mut a.world,lever),Some(true));a.tick_scoped_redstone(0.);
            assert!(a.world.dispensers.records().any(|(p,left,k)|p==pos&&left==200_000&&k==Kind::Dispenser));
            lever
        };
        let reset=|a:&mut App,lever:IVec3|{assert_eq!(a.redstone.toggle_lever(&mut a.world,lever),Some(false));a.tick_scoped_redstone(0.);a.world.set_block_quiet(lever,AIR);};
        let mut expected=Vec::new();
        for (ids,admit) in [(drink,true),(splash,false)]{
            for id in ids{
                let spec=crate::alchemy::potion_spec(id).unwrap();
                assert_eq!(spec.kind,crate::alchemy::PotionKind::MestreTartaruga);
                assert_eq!(spec.splash,!admit);
                assert_eq!(a.items.max_stack(id),1);
                assert_eq!(dispenser::verified_generic_ejection(id),admit);
                for facing in 0..6{
                    let stack=ItemStack{name:ItemName::new(&format!("QA tartaruga {} f{facing}",id.0)),..ItemStack::new(&a.items,id,1)};
                    let lever=install(&mut a,p,facing,stack);
                    for _ in 0..3{a.tick_scoped_redstone(0.05);assert_eq!(a.drops,expected);assert_eq!(a.world.dispensers.inventories[&p].slots[0],Some(stack));}
                    let mut next=a.world.dispensers.clone();next.advance(0.05);
                    let want=dispenser::ejection(stack,p,facing,next.random(a.world.seed,p));
                    a.tick_scoped_redstone(0.05);
                    if admit{expected.push(want);assert!(a.world.dispensers.inventories[&p].slots[0].is_none());}
                    else{assert_eq!(a.world.dispensers.inventories[&p].slots[0],Some(stack));}
                    assert_eq!(a.drops,expected);
                    assert_eq!(a.world.get_block(p+crate::observer::offset(facing)),DIRT);
                    assert!(a.endgame.projectiles.is_empty());reset(&mut a,lever);
                }
            }
        }
        assert_eq!(expected.len(),18);
        let mut pending=Vec::new();
        for (i,id) in drink.into_iter().enumerate(){
            let at=IVec3::new(4+i as i32*4,150,4);
            let facing=(i*2) as u8;
            let stack=ItemStack{name:ItemName::new(&format!("QA tartaruga pendente {i}")),..ItemStack::new(&a.items,id,1)};
            install(&mut a,at,facing,stack);pending.push((at,facing,stack));
        }
        for _ in 0..2{a.tick_scoped_redstone(0.05);}
        assert_eq!(a.drops,expected);
        let dir=std::env::temp_dir().join(format!("tc-turtle-drinks-{}",std::process::id()));
        struct Guard(std::path::PathBuf);impl Drop for Guard{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
        std::fs::create_dir(&dir).unwrap();let _guard=Guard(dir.clone());let path=dir.join("mundo.dvxl");
        let entry=WorldEntry{name:"QA".into(),slug:"qa-turtle-drinks".into(),dir,save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None};
        a.current_world=Some(entry.clone());assert!(a.save_game(),"{}",a.error_message);
        let bytes=std::fs::read(&path).unwrap();assert_eq!(save::save_version_of(&bytes),Some(116));
        assert_eq!(&bytes[bytes.len()-8..bytes.len()-4],b"TARF");
        assert_eq!(u32::from_le_bytes(bytes[bytes.len()-12..bytes.len()-8].try_into().unwrap()),70);
        a.load_save_in_preview_scope(&path,None).unwrap();a.current_world=Some(entry.clone());a.eco=None;
        assert_eq!(a.drops,expected);
        for &(at,_,stack) in &pending{assert_eq!(a.world.dispensers.inventories[&at].slots[0],Some(stack));}
        a.tick_scoped_redstone(0.05);assert_eq!(a.drops,expected);
        a.tick_scoped_redstone(0.05);assert_eq!(a.drops.len(),21);
        for &(at,facing,stack) in &pending{assert!(a.world.dispensers.inventories[&at].slots[0].is_none());
            let origin=dispenser::ejection(stack,at,facing,0).pos;assert_eq!(a.drops.iter().filter(|d|d.stack==stack&&d.pos==origin).count(),1);}
        assert_eq!(&a.drops[..18],expected.as_slice());let final_drops=a.drops.clone();
        assert!(a.save_game(),"{}",a.error_message);a.load_save_in_preview_scope(&path,None).unwrap();a.current_world=Some(entry);a.eco=None;
        for _ in 0..8{a.tick_scoped_redstone(0.05);}assert_eq!(a.drops,final_drops);
        println!("DISPENSER_TURTLE_DRINKS_APP_OK new_drinks=3 faces=6 ejected=18 splash_retained=18 pending=3 reopens=2 v116=1 duplicate=0");
    }
}

#[cfg(test)]
#[test]
#[ignore="requires disposable prepared scene dot_qa_ejetor_avancado"]
fn general21_machine_prepared_scene_shield_stand_and_dye(){
    use crate::{dye_palette::DyeColor,item::{ITEM_SHIELD,ITEM_ARMOR_STAND}};
    let root=std::path::PathBuf::from(std::env::var_os("TECHCRAFT_TEST_GENERAL_ADV_MACHINE_ROOT").unwrap());
    let entries=crate::shell::list_worlds(&root.join("mundos"));
    let entry=entries.iter().find(|e|e.slug=="qa-ejetor-escudo-e-suporte").unwrap();
    let source=std::fs::read(&entry.save_path).unwrap();
    let mut a=App::build(AudioEngine::silent_for_test);
    a.load_save_in_preview_scope(&entry.save_path,None).unwrap();a.current_world=Some(entry.clone());a.eco=None;
    a.screen=ShellScreen::Playing;a.grabbed=true;a.ui_open=false;
    assert!(crate::armor_stand::qa_scope(&a.world));assert!(a.survival.offhand().is_none());
    let station=|i:i32|IVec3::new(4+i*4,150,4);
    let saved_shield=a.world.dispensers.inventories[&station(0)].slots[0].unwrap();assert_eq!(saved_shield.item,ITEM_SHIELD);
    assert_eq!(a.world.dispensers.inventories[&station(1)].slots[0].unwrap().item,ITEM_ARMOR_STAND);
    let pulse=|a:&mut App,i:i32|{let lever=station(i)+IVec3::new(0,0,-1);
        assert_eq!(a.redstone.toggle_lever(&mut a.world,lever),Some(true));a.tick_scoped_redstone(0.);
        for _ in 0..4{a.tick_scoped_redstone(0.05);}
        assert_eq!(a.redstone.toggle_lever(&mut a.world,lever),Some(false));a.tick_scoped_redstone(0.);
    };
    pulse(&mut a,0);assert_eq!(a.survival.offhand(),Some(saved_shield));
    a.player=Player::new(Vec3::new(8.5,150.,6.5));pulse(&mut a,1);
    assert_eq!(a.world.armor_stands().len(),1);assert_eq!(a.world.armor_stands()[0].pos,Vec3::new(9.5,150.,4.5));
    pulse(&mut a,2);assert_eq!(a.drops.iter().filter(|d|d.stack.item==DyeColor::Red.dye()).count(),1);
    assert_eq!(a.world.dispensers.inventories[&station(2)].slots[0].unwrap().count,1);
    assert_eq!(std::fs::read(&entry.save_path).unwrap(),source);assert!(a.save_game(),"{}",a.error_message);
    a.load_save_in_preview_scope(&entry.save_path,None).unwrap();
    assert_eq!(a.survival.offhand(),Some(saved_shield));assert_eq!(a.world.armor_stands().len(),1);
    assert_eq!(a.drops.iter().filter(|d|d.stack.item==DyeColor::Red.dye()).count(),1);
    assert_eq!(a.world.dispensers.inventories[&station(2)].slots[0].unwrap().count,1);
    println!("GENERAL_ADV_MACHINE_APP_OK shield=1 stand=1 dye=1 retained=1 reopens=1 source_before_save_unchanged=1");
}

#[cfg(test)]
mod geral20_generic_dispenser_tests{
    use super::*;
    use crate::{item::*,block::{AIR,DIRT,LEVER_OFF}};
    pub(super) const NEW:[ItemId;4]=[ItemId(777),ItemId(788),ItemId(791),ItemId(792)];
    const SPECIAL:[ItemId;3]=[ItemId(778),ItemId(781),ItemId(789)];
    #[test]
    fn geral20_new_ordinary_dispenser_four_all_faces(){
        let seed=33701;let mut a=App::build(AudioEngine::silent_for_test);
        a.base_seed=seed;a.world=World::new(seed);a.eco=None;a.screen=ShellScreen::Playing;a.grabbed=true;
        a.survival.mode=GameMode::Survival;a.settings.difficulty=crate::shell::Difficulty::Peaceful;
        a.player=Player::new(Vec3::new(13.5,150.,13.5));
        assert_eq!(NEW,[ITEM_ARMADILLO_SCUTE,ITEM_NOTE_BLOCK,ITEM_SWEET_BERRIES,ITEM_GLOW_BERRIES]);
        assert_eq!(SPECIAL,[ITEM_BRUSH,ITEM_WOLF_ARMOR,ITEM_SALMON_BUCKET]);
        assert!(NEW.iter().all(|&id|a.items.get(id).is_some()&&dispenser::verified_generic_ejection(id)));
        assert!(SPECIAL.iter().all(|&id|a.items.get(id).is_some()&&!dispenser::verified_generic_ejection(id)));
        let total=(0..1024).map(ItemId).filter(|id|dispenser::verified_generic_ejection(*id)).count();
        assert_eq!(total,if cfg!(feature="experimental-jukebox"){337}else{318});
        let p=IVec3::new(8,150,8);let levers=[IVec3::new(1,0,0),IVec3::new(0,0,-1)];
        let install=|a:&mut App,pos:IVec3,facing:u8,stack:ItemStack|{
            let d=crate::observer::offset(facing);let c=if d==levers[1]{levers[0]}else{levers[1]};
            a.world.set_block_quiet(pos+d,AIR);
            a.world.set_block_quiet(pos,dispenser::block(dispenser::State{kind:Kind::Dispenser,facing,triggered:false}));
            for p in levers{a.world.set_block_quiet(pos+p,if p==c{LEVER_OFF}else{AIR});}
            a.world.dispensers.inventories.get_mut(&pos).unwrap().slots[0]=Some(stack);
            let lever=pos+c;assert_eq!(a.redstone.toggle_lever(&mut a.world,lever),Some(true));a.tick_scoped_redstone(0.);
            assert!(a.world.dispensers.records().any(|(p,left,k)|p==pos&&left==200_000&&k==Kind::Dispenser));lever
        };
        let reset=|a:&mut App,lever:IVec3|{assert_eq!(a.redstone.toggle_lever(&mut a.world,lever),Some(false));a.tick_scoped_redstone(0.);};
        let mut expected=Vec::new();
        for id in NEW{
            for facing in 0..6 {
                let stack=ItemStack{name:ItemName::new(&format!("QA item {} f{facing}",id.0)),..ItemStack::new(&a.items,id,2)};
                let lever=install(&mut a,p,facing,stack);let at=p+crate::observer::offset(facing);
                a.world.set_block_quiet(at,DIRT);
                for _ in 0..3{a.tick_scoped_redstone(0.05);assert_eq!(a.drops.len(),expected.len());assert_eq!(a.world.dispensers.inventories[&p].slots[0],Some(stack));}
                let one=ItemStack{count:1,..stack};let mut prospective=a.world.dispensers.clone();prospective.advance(0.05);
                let want=dispenser::ejection(one,p,facing,prospective.random(a.world.seed,p));a.tick_scoped_redstone(0.05);
                assert_eq!(a.drops.len(),expected.len()+1);assert_eq!(a.drops.last(),Some(&want));assert_eq!(a.world.dispensers.inventories[&p].slots[0],Some(one));
                assert_eq!(a.world.get_block(at),DIRT);expected.push(want);reset(&mut a,lever);
            }
        }
        assert_eq!(a.drops,expected);
        // Registered specialized handlers are not inferred from use-right
        // behavior. Preserve the exact stack if a pulse is unsupported.
        for id in SPECIAL{
            let mut stack=ItemStack::new(&a.items,id,1);stack.name=ItemName::new("QA especial");
            if stack.durability.is_some(){stack.durability=Some(3);}
            let lever=install(&mut a,p,2,stack);let at=p+crate::observer::offset(2);a.world.set_block_quiet(at,DIRT);
            for _ in 0..4{a.tick_scoped_redstone(0.05);}
            assert_eq!(a.drops,expected);assert_eq!(a.world.dispensers.inventories[&p].slots[0],Some(stack));assert_eq!(a.world.get_block(at),DIRT);
            reset(&mut a,lever);
        }
        let mut pending=Vec::new();
        for (facing,id) in NEW.into_iter().enumerate(){
            let at=IVec3::new(3+facing as i32*3,150,4);
            let stack=ItemStack{name:ItemName::new(&format!("QA pendente {facing}")),..ItemStack::new(&a.items,id,2)};
            install(&mut a,at,facing as u8,stack);pending.push((at,facing as u8,stack));
        }
        let mut retained=Vec::new();
        for (i,id) in SPECIAL.into_iter().enumerate(){
            let at=IVec3::new(3+i as i32*3,150,10);let mut stack=ItemStack::new(&a.items,id,1);
            stack.name=ItemName::new(&format!("QA especial pendente {i}"));
            if stack.durability.is_some(){stack.durability=Some(3);}
            if id==ITEM_SALMON_BUCKET{stack.fish_bucket_health=crate::cod::BucketFishHealth::new(1);}
            install(&mut a,at,2,stack);retained.push((at,stack));
        }
        for _ in 0..2{a.tick_scoped_redstone(0.05);}
        assert_eq!(a.world.dispensers.records().filter(|(_,left,k)|*left==100_000&&*k==Kind::Dispenser).count(),7);
        let dir=std::env::temp_dir().join(format!("tc-qag20-generic337-{}",std::process::id()));
        struct Guard(std::path::PathBuf);impl Drop for Guard{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
        std::fs::create_dir(&dir).unwrap();let _guard=Guard(dir.clone());let path=dir.join("mundo.dvxl");
        let entry=WorldEntry{name:"QA".into(),slug:"qa-geral20-genericos".into(),dir:dir.clone(),save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None};
        a.current_world=Some(entry.clone());assert!(a.save_game(),"{}",a.error_message);
        a.load_save_in_preview_scope(&path,None).unwrap();a.current_world=Some(entry.clone());a.eco=None;
        assert_eq!(a.drops,expected);assert_eq!(a.world.dispensers.records().filter(|(_,left,k)|*left==100_000&&*k==Kind::Dispenser).count(),7);
        for &(at,stack) in &retained{assert_eq!(a.world.dispensers.inventories[&at].slots[0],Some(stack));}
        for &(at,_,stack) in &pending{assert_eq!(a.world.dispensers.inventories[&at].slots[0],Some(stack));}
        a.tick_scoped_redstone(0.05);assert_eq!(a.drops,expected);a.tick_scoped_redstone(0.05);
        assert_eq!(a.drops.len(),28);
        for &(at,facing,stack) in &pending{
            let one=ItemStack{count:1,..stack};assert_eq!(a.world.dispensers.inventories[&at].slots[0],Some(one));
            assert_eq!(a.drops.iter().filter(|d|d.stack==one&&d.pos==dispenser::ejection(one,at,facing,0).pos).count(),1);
        }
        for &(at,stack) in &retained{assert_eq!(a.world.dispensers.inventories[&at].slots[0],Some(stack));}
        let final_drops=a.drops.clone();assert!(a.save_game(),"{}",a.error_message);
        a.load_save_in_preview_scope(&path,None).unwrap();a.current_world=Some(entry);a.eco=None;
        for _ in 0..8{a.tick_scoped_redstone(0.05);}assert_eq!(a.drops,final_drops);
        for &(at,stack) in &retained{assert_eq!(a.world.dispensers.inventories[&at].slots[0],Some(stack));}
        println!("DISPENSER_GERAL20_ORDINARY_APP_OK added=4 total={total} faces=6 pulses=24 named=24 special_retained=6 pending=7 drops=28 reopens=2 duplicate=0");
    }
}

#[cfg(test)]
mod shulker_carrier_105_tests{
    use crate::block::{AIR,STONE};
    use super::*;
    use crate::{item::{ITEM_SHULKER_BOX,ItemName},shulker_box::{ShulkerBoxes,BoxOwner,BoxAnchor},save::shulker_box_profile::{self,QA_SLUG,MACHINE_VERSION}};
    #[test]
    fn packed_shulker_machine_carrier_app(){
        let root=std::env::temp_dir().join(format!("tc-shulker105-{}",std::process::id()));
        struct Guard(std::path::PathBuf);impl Drop for Guard{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
        std::fs::create_dir(&root).unwrap();let _g=Guard(root.clone());
        let dir=root.join("mundos").join(QA_SLUG);std::fs::create_dir_all(&dir).unwrap();
        let path=dir.join(crate::shell::WORLD_SAVE_FILE);
        let items=ItemRegistry::new();let mut world=World::new(781);
        for x in 2..=13{for z in 2..=13{world.set_block_quiet(IVec3::new(x,149,z),STONE);}}
        let a=IVec3::new(6,150,7);let b=a+IVec3::new(0,0,-1);let c=b+IVec3::new(0,0,-1);
        let lever=a+IVec3::new(-1,0,0);let lever_b=b+IVec3::new(1,0,0);
        for p in [a,b]{world.set_block_quiet(p,dispenser::block(dispenser::State{kind:Kind::Dropper,facing:0,triggered:false}));}
        for p in [lever,lever_b]{world.set_block_quiet(p,crate::block::LEVER_OFF);}
        world.set_block_quiet(c,crate::block::CHEST);
        let hp=IVec3::new(3,150,11);world.set_block_quiet(hp,crate::block::HOPPER);
        let mut boxes=ShulkerBoxes::default();let id=boxes.create_packed().unwrap();
        let other=boxes.create_packed().unwrap();let anchor=BoxAnchor{dimension:world.dimension,pos:IVec3::new(11,150,5)};
        let mut other_stack=ItemStack::new(&items,ITEM_SHULKER_BOX,1);other_stack.shulker_box=Some(other);
        boxes.place_from_slot(&mut world,anchor.pos,&mut Some(other_stack),&items).unwrap();
        let content=std::array::from_fn(|i|Some(ItemStack::new(&items,ITEM_DIAMOND,(i+1)as u8)));
        boxes.records.get_mut(&id).unwrap().chest.slots=content;
        let mut packed=ItemStack::new(&items,ITEM_SHULKER_BOX,1);packed.shulker_box=Some(id);packed.name=ItemName::new("Carga exata");
        let mut s=SurvivalState::new();s.inventory.slots[0]=Some(packed);
        let feet=Vec3::new(8.5,150.,8.5);
        let player=save::PlayerSave::new(feet,0.,-0.1,feet,s);
        let inner=save::game_to_bytes(&world,Some(&player),&HashMap::new());
        let bindings=[shulker_box_profile::Binding::from_slot(shulker_box_profile::Carrier::Inventory(0),Some(packed)).unwrap().unwrap()];
        let file=shulker_box_profile::seal(&inner,&boxes,&bindings,&items).unwrap();
        std::fs::write(&path,&file).unwrap();
        let entry=WorldEntry{name:"QA".into(),slug:QA_SLUG.into(),dir:dir.clone(),save_path:path.clone(),seed:None,mode:None,size_bytes:0,modified_unix:None};
        let open=||{let mut app=App::build(AudioEngine::silent_for_test);app.load_save_in_preview_scopes(&path,None,Some(&root)).unwrap();app.current_world=Some(entry.clone());app};
        let mut app=open();
        let paper=Some(ItemStack::new(&items,crate::item::ITEM_PAPER,13));
        app.tech.ensure_kinetic(hp);app.tech.kinetic.nodes.get_mut(&hp).unwrap().store_hopper_slots_qa([None,None,None,None,paper]);
        let point=|(l,b,r,t):(f32,f32,f32,f32)|((l+r)*0.5,(b+t)*0.5);
        app.open_dispenser(a);app.mouse_ndc=point(app.dispenser_layout().inventory[0]);
        app.keys.insert(KeyCode::ShiftLeft);app.dispenser_click(a,false);app.keys.clear();
        assert!(app.survival.inventory.slots[0].is_none());assert_eq!(app.world.dispensers.inventories[&a].slots[0],Some(packed));
        app.close_ui();
        let full=Some(ItemStack::new(&app.items,ITEM_STONE,64));
        app.world.dispensers.inventories.get_mut(&b).unwrap().slots.fill(full);
        let pulse=|app:&mut App,p:IVec3|{assert_eq!(app.redstone.toggle_lever(&mut app.world,p),Some(true));app.tick_scoped_redstone(0.);
            for _ in 0..4{app.tick_scoped_redstone(0.05);}
            assert_eq!(app.redstone.toggle_lever(&mut app.world,p),Some(false));app.tick_scoped_redstone(0.);};
        pulse(&mut app,lever);
        assert_eq!(app.world.dispensers.inventories[&a].slots[0],Some(packed));assert!(app.drops.is_empty());
        app.world.dispensers.inventories.get_mut(&b).unwrap().slots=[None;9];
        assert_eq!(app.redstone.toggle_lever(&mut app.world,lever),Some(true));app.tick_scoped_redstone(0.);
        app.tick_scoped_redstone(0.05);app.tick_scoped_redstone(0.05);
        assert!(app.save_game(),"{}",app.error_message);
        let bytes=std::fs::read(&path).unwrap();assert_eq!(save::save_version_of(&bytes),Some(MACHINE_VERSION));
        assert!(save::game_from_bytes(&bytes).is_err());let mut corrupted=bytes.clone();corrupted[30]^=1;
        assert!(shulker_box_profile::open(&corrupted,&items).is_err());
        let (model,box_store)=shulker_box_profile::open(&bytes,&items).unwrap();
        assert_eq!(model.world.dispensers.inventories[&a].slots[0],Some(packed));
        assert_eq!(box_store.contents(id).unwrap().slots,content);
        assert_eq!(model.tech.kinetic.nodes[&hp].hopper_slots_qa()[4],paper);
        let mut app=open();
        for _ in 0..2{app.tick_scoped_redstone(0.05);}
        assert!(app.world.dispensers.inventories[&a].slots[0].is_none());assert_eq!(app.world.dispensers.inventories[&b].slots[0],Some(packed));
        assert_eq!(app.redstone.toggle_lever(&mut app.world,lever),Some(false));app.tick_scoped_redstone(0.);
        // Existing correctly represented chest recipient: a full one retains.
        app.chests.entry(c).or_default().slots.fill(full);
        pulse(&mut app,lever_b);assert_eq!(app.world.dispensers.inventories[&b].slots[0],Some(packed));assert!(app.drops.is_empty());
        app.chests.get_mut(&c).unwrap().slots[26]=None;
        pulse(&mut app,lever_b);assert_eq!(app.chests[&c].slots[26],Some(packed));assert!(app.world.dispensers.inventories[&b].slots[0].is_none());
        assert!(app.save_game(),"{}",app.error_message);
        assert_eq!(save::save_version_of(&std::fs::read(&path).unwrap()),Some(37));
        let mut app=open();
        assert_eq!(app.tech.kinetic.nodes[&hp].hopper_slots_qa()[4],paper);
        app.tech.kinetic.nodes.get_mut(&hp).unwrap().store_hopper_slots_qa([None;5]);
        let exact=app.chests.get_mut(&c).unwrap().slots[26].take().unwrap();assert_eq!(exact,packed);
        app.survival.inventory.slots[0]=Some(exact);
        app.open_dispenser(b);app.mouse_ndc=point(app.dispenser_layout().inventory[0]);app.dispenser_click(b,false);
        app.mouse_ndc=point(app.dispenser_layout().chest[3]);app.dispenser_click(b,false);assert!(app.cursor_stack.is_none());app.close_ui();
        assert_eq!(app.world.dispensers.inventories[&b].slots[3],Some(packed));
        app.chests.remove(&c);app.world.set_block_quiet(c,AIR);
        let recipient=app.shulker_session.as_mut().unwrap().boxes.break_into_drop(&mut app.world,anchor.pos,&app.items).unwrap().stack;
        app.shulker_session.as_mut().unwrap().boxes.place_from_slot(&mut app.world,c,&mut Some(recipient),&app.items).unwrap();
        pulse(&mut app,lever_b);assert_eq!(app.world.dispensers.inventories[&b].slots[3],Some(packed));
        assert!(app.shulker_session.as_ref().unwrap().boxes.contents(other).unwrap().slots.iter().all(Option::is_none));
        let recipient=app.shulker_session.as_mut().unwrap().boxes.break_into_drop(&mut app.world,c,&app.items).unwrap().stack;
        app.survival.inventory.slots[1]=Some(recipient);
        app.world.set_block_quiet(c,crate::block::HOPPER);
        pulse(&mut app,lever_b);assert_eq!(app.world.dispensers.inventories[&b].slots[3],Some(packed));
        app.world.set_block_quiet(c,AIR);
        app.drops.resize(crate::drops::DROP_ARCHIVE_LIMIT,DroppedItem::from_block(full.unwrap(),c));
        pulse(&mut app,lever_b);assert_eq!(app.world.dispensers.inventories[&b].slots[3],Some(packed));
        assert_eq!(app.drops.len(),crate::drops::DROP_ARCHIVE_LIMIT);app.drops.clear();
        pulse(&mut app,lever_b);
        assert!(app.world.dispensers.inventories[&b].slots[3].is_none());assert_eq!(app.drops.iter().filter(|d|d.stack==packed).count(),1);
        assert!(app.save_game(),"{}",app.error_message);assert_eq!(save::save_version_of(&std::fs::read(&path).unwrap()),Some(36));
        let mut app=open();assert_eq!(app.drops.iter().filter(|d|d.stack==packed).count(),1);
        assert_eq!(app.shulker_session.as_ref().unwrap().boxes.contents(id).unwrap().slots,content);
        assert_eq!(app.shulker_session.as_ref().unwrap().boxes.owner(id),Some(BoxOwner::Packed));
        let exact=app.drops.pop().unwrap().stack;
        app.world.set_block_quiet(b,dispenser::block(dispenser::State{kind:Kind::Dispenser,facing:0,triggered:false}));
        app.world.dispensers.inventories.get_mut(&b).unwrap().slots[0]=Some(exact);
        pulse(&mut app,lever_b);assert_eq!(app.world.dispensers.inventories[&b].slots[0],Some(packed));
        assert!(app.drops.is_empty());
        // Existing machine edit/orphan transaction keeps BoxId and contents.
        app.world.set_block_quiet(b,AIR);app.drain_dispenser_orphans();assert_eq!(app.drops.iter().filter(|d|d.stack==packed).count(),1);
        assert!(app.save_game(),"{}",app.error_message);let app=open();
        assert_eq!(app.drops.iter().filter(|d|d.stack==packed).count(),1);
        assert_eq!(app.shulker_session.as_ref().unwrap().boxes.contents(id).unwrap().slots,content);
        println!("SHULKER_MACHINE_V105_APP_OK slots=27 named=1 shift=1 click=1 pending=1 machine_full=1 chest_full=1 nested_refused=1 hopper_retained=1 cap_retained=1 dispenser_retained=1 ejection=1 orphan=1 reopens=4 hopper_tail=1 downgrade=37/36 crc=1 duplicate=0");
    }
}

#[cfg(test)]
#[test]
#[ignore="requires disposable prepared scene dot_qa_shulker_maquinas"]
fn general22_shulker_prepared_scene_machine_route(){
    use crate::save::shulker_box_profile::{self,QA_SLUG};
    let source_root=std::path::PathBuf::from(std::env::var_os("TECHCRAFT_TEST_GENERAL_SHULKER_ROOT").unwrap());
    let source=crate::shell::list_worlds(&source_root.join("mundos")).into_iter().find(|e|e.slug==QA_SLUG).unwrap();
    let bytes=std::fs::read(&source.save_path).unwrap();
    let root=std::env::temp_dir().join(format!("tc-g22-shulker-scene-{}",std::process::id()));
    struct Guard(std::path::PathBuf);impl Drop for Guard{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    std::fs::create_dir(&root).unwrap();let _cleanup=Guard(root.clone());
    let dir=root.join("mundos").join(QA_SLUG);std::fs::create_dir_all(&dir).unwrap();
    let path=dir.join(crate::shell::WORLD_SAVE_FILE);std::fs::write(&path,&bytes).unwrap();
    let entry=WorldEntry{dir,save_path:path.clone(),..source.clone()};
    let mut app=App::build(AudioEngine::silent_for_test);
    app.load_save_in_preview_scopes(&path,None,Some(&root)).unwrap();app.current_world=Some(entry.clone());app.eco=None;
    let a=IVec3::new(6,150,7);let b=a+IVec3::new(0,0,-1);let c=b+IVec3::new(0,0,-1);
    let lever_a=a+IVec3::new(-1,0,0);let lever_b=b+IVec3::new(1,0,0);
    let packed=app.survival.inventory.slots[0].unwrap();let id=packed.shulker_box.unwrap();
    let expected=app.shulker_session.as_ref().unwrap().boxes.contents(id).unwrap().slots;
    assert!(expected.iter().all(Option::is_some));assert_eq!(packed.name,crate::item::ItemName::new("Carga exata"));
    app.open_dispenser(a);let(l,bottom,r,t)=app.dispenser_layout().inventory[0];app.mouse_ndc=((l+r)*0.5,(bottom+t)*0.5);
    app.keys.insert(KeyCode::ShiftLeft);app.dispenser_click(a,false);app.keys.clear();app.close_ui();
    assert!(app.survival.inventory.slots[0].is_none());assert_eq!(app.world.dispensers.inventories[&a].slots[0],Some(packed));
    assert!(app.save_game(),"{}",app.error_message);assert_eq!(save::save_version_of(&std::fs::read(&path).unwrap()),Some(shulker_box_profile::MACHINE_VERSION));
    app.load_save_in_preview_scopes(&path,None,Some(&root)).unwrap();app.current_world=Some(entry.clone());
    let pulse=|app:&mut App,p:IVec3|{assert_eq!(app.redstone.toggle_lever(&mut app.world,p),Some(true));app.tick_scoped_redstone(0.);
        for _ in 0..4{app.tick_scoped_redstone(0.05);}
        assert_eq!(app.redstone.toggle_lever(&mut app.world,p),Some(false));app.tick_scoped_redstone(0.);};
    pulse(&mut app,lever_a);assert_eq!(app.world.dispensers.inventories[&b].slots[0],Some(packed));
    pulse(&mut app,lever_b);assert_eq!(app.chests[&c].slots[0],Some(packed));
    assert!(app.world.dispensers.inventories[&a].slots.iter().all(Option::is_none));
    assert!(app.world.dispensers.inventories[&b].slots.iter().all(Option::is_none));
    assert!(app.save_game(),"{}",app.error_message);assert_eq!(save::save_version_of(&std::fs::read(&path).unwrap()),Some(shulker_box_profile::VERSION));
    app.load_save_in_preview_scopes(&path,None,Some(&root)).unwrap();
    assert_eq!(app.chests[&c].slots[0],Some(packed));assert_eq!(app.shulker_session.as_ref().unwrap().boxes.contents(id).unwrap().slots,expected);
    assert!(app.drops.is_empty());assert_eq!(std::fs::read(&source.save_path).unwrap(),bytes);
    println!("GENERAL_SHULKER_MACHINE_SCENE_OK slots=27 named=1 shift=1 pulses=2 chest=1 v105=1 reopens=2 downgraded=36 duplicate=0 source_unchanged=1");
}


#[cfg(all(test,feature="qa-minecart-dispenser"))]
mod minecart_dispenser_app_tests{
    use super::*;
    use crate::{item::ITEM_MINECART,block::{AIR,RAIL,STONE,LEVER_OFF}};
    struct Scratch(std::path::PathBuf);
    impl Drop for Scratch{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    fn setup(a:&mut App,p:IVec3,facing:u8)->IVec3{
        // Dry local fixture; never use main or an existing user's save.
        for x in -3..=3{for y in -3..=3{for z in -3..=3{
            a.world.set_block_quiet(p+IVec3::new(x,y,z),AIR);
        }}}
        let d=crate::observer::offset(facing);let rail=p+d;
        a.world.set_block_quiet(rail+IVec3::new(0,-1,0),STONE);
        a.world.set_block_quiet(rail,RAIL);
        if d.x!=0{
            a.world.set_block_quiet(rail+d+IVec3::new(0,-1,0),STONE);
            a.world.set_block_quiet(rail+d,RAIL);
        }
        a.world.set_block_quiet(p,dispenser::block(dispenser::State{kind:Kind::Dispenser,facing,triggered:false}));
        let ctrl=p+if d.x==0{IVec3::new(1,0,0)}else{IVec3::new(0,0,1)};
        a.world.set_block_quiet(ctrl,LEVER_OFF);
        ctrl
    }
    fn pulse(a:&mut App,ctrl:IVec3,ticks:usize){
        assert_eq!(a.redstone.toggle_lever(&mut a.world,ctrl),Some(true));a.tick_scoped_redstone(0.);
        for _ in 0..ticks{a.tick_scoped_redstone(0.05);}
    }
    fn off(a:&mut App,ctrl:IVec3){
        assert_eq!(a.redstone.toggle_lever(&mut a.world,ctrl),Some(false));a.tick_scoped_redstone(0.);
    }
    #[test]
    fn minecart_dispenser_actual_app_six_faces_and_reopen(){
        let root=std::env::temp_dir().join(format!("tc-minecart-machine-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let dir=root.join("mundos").join(minecart_scope::SLUG);std::fs::create_dir_all(&dir).unwrap();let _scratch=Scratch(root.clone());
        let _signed=minecart_scope::begin_test_root(&root);
        let path=dir.join(crate::shell::WORLD_SAVE_FILE);
        let entry=WorldEntry{name:"QA minecart machine".into(),slug:minecart_scope::SLUG.into(),dir:dir.clone(),save_path:path.clone(),
            seed:Some(minecart_scope::SEED),mode:None,size_bytes:0,modified_unix:None};
        let mut a=App::build(AudioEngine::silent_for_test);a.world=World::new(minecart_scope::SEED);a.base_seed=minecart_scope::SEED;
        a.current_world=Some(entry.clone());a.screen=ShellScreen::Playing;a.grabbed=true;a.survival.mode=GameMode::Creative;
        a.eco=None;a.player=Player::new(Vec3::new(2.5,155.,2.5));a.spawn=a.player.pos;
        let p=IVec3::new(8,150,8);let mut ctrl=setup(&mut a,p,0);
        assert!(a.save_game(),"{}",a.error_message);
        let plain=ItemStack::new(&a.items,ITEM_MINECART,1);
        assert!(minecart_scope::authorized(&a));
        for facing in 0..6{
            if facing!=0{ctrl=setup(&mut a,p,facing);}
            a.world.dispensers.inventories.get_mut(&p).unwrap().slots[0]=Some(plain);
            pulse(&mut a,ctrl,3);
            assert_eq!(a.carts.records().len(),0);
            assert_eq!(a.world.dispensers.inventories[&p].slots[0],Some(plain));
            a.tick_scoped_redstone(0.05);
            let d=crate::observer::offset(facing);
            let want=Vec3::new(8.5+d.x as f32*1.125,(p.y+d.y)as f32+0.1,8.5+d.z as f32*1.125);
            let rows=a.carts.records().collect::<Vec<_>>();
            assert_eq!(rows.len(),1,"face {facing}");
            assert_eq!(rows[0].pos,want);
            assert_eq!(a.world.dispensers.inventories[&p].slots[0],None);
            assert!(a.drops.is_empty());
            a.tick_scoped_redstone(0.05);assert_eq!(a.carts.records().len(),1);
            off(&mut a,ctrl);
            // Same occupied spawn point must refuse; source still exact.
            a.world.dispensers.inventories.get_mut(&p).unwrap().slots[0]=Some(plain);
            pulse(&mut a,ctrl,4);
            assert_eq!(a.carts.records().collect::<Vec<_>>(),rows);
            assert_eq!(a.world.dispensers.inventories[&p].slots[0],Some(plain));
            off(&mut a,ctrl);
            assert_eq!(a.carts.remove(rows[0].id),Some(rows[0]));
            a.world.dispensers.inventories.get_mut(&p).unwrap().slots[0]=None;
        }
        ctrl=setup(&mut a,p,2);
        let named=ItemStack{name:crate::item::ItemName::new("Carrinho QA"),..plain};
        a.world.dispensers.inventories.get_mut(&p).unwrap().slots[0]=Some(named);
        pulse(&mut a,ctrl,4);assert_eq!(a.world.dispensers.inventories[&p].slots[0],Some(named));assert!(a.carts.carts().is_empty()&&a.drops.is_empty());
        off(&mut a,ctrl);
        a.world.dispensers.inventories.get_mut(&p).unwrap().slots[0]=Some(plain);
        let marker=root.join("qa-minecart-dispenser-root.txt");
        let signed=std::fs::read(&marker).unwrap();std::fs::remove_file(&marker).unwrap();
        pulse(&mut a,ctrl,4);assert_eq!(a.world.dispensers.inventories[&p].slots[0],Some(plain));assert!(a.carts.carts().is_empty()&&a.drops.is_empty());
        off(&mut a,ctrl);std::fs::write(&marker,signed).unwrap();
        // Verified default fallback: front air/no lower rail, exact stack.
        let target=p+crate::observer::offset(2);a.world.set_block_quiet(target,AIR);
        pulse(&mut a,ctrl,4);assert_eq!(a.world.dispensers.inventories[&p].slots[0],None);assert!(a.carts.carts().is_empty());
        let want=dispenser::ejection(plain,p,2,a.world.dispensers.random(a.world.seed,p));
        assert_eq!(a.drops.len(),1);assert_eq!(a.drops[0].stack,want.stack);assert_eq!(a.drops[0].pos,want.pos);assert_eq!(a.drops[0].vel,want.vel);
        off(&mut a,ctrl);a.drops.clear();
        ctrl=setup(&mut a,p,2);
        a.world.dispensers.inventories.get_mut(&p).unwrap().slots[0]=Some(plain);
        pulse(&mut a,ctrl,2);
        assert!(a.save_game(),"{}",a.error_message);
        let saved=std::fs::read(&path).unwrap();
        let mut b=App::build(AudioEngine::silent_for_test);b.load_save_in_preview_scope(&path,None).unwrap();b.current_world=Some(entry.clone());
        b.screen=ShellScreen::Playing;b.eco=None;
        assert_eq!(std::fs::read(&path).unwrap(),saved);
        assert_eq!(b.world.dispensers.inventories[&p].slots[0],Some(plain));
        b.tick_scoped_redstone(0.05);assert!(b.carts.carts().is_empty());
        b.tick_scoped_redstone(0.05);assert_eq!(b.carts.records().len(),1);assert_eq!(b.world.dispensers.inventories[&p].slots[0],None);
        let row=b.carts.records().next().unwrap();assert_eq!(row.pos,Vec3::new(9.625,150.1,8.5));
        assert!(b.save_game(),"{}",b.error_message);let saved=std::fs::read(&path).unwrap();
        let mut c=App::build(AudioEngine::silent_for_test);c.load_save_in_preview_scope(&path,None).unwrap();c.current_world=Some(entry);
        c.screen=ShellScreen::Playing;c.eco=None;
        assert_eq!(c.carts.records().collect::<Vec<_>>(),vec![row]);
        assert_eq!(c.world.dispensers.inventories[&p].slots[0],None);
        c.tick_scoped_redstone(0.05);assert_eq!(c.carts.records().collect::<Vec<_>>(),vec![row]);
        assert_eq!(std::fs::read(&path).unwrap(),saved);assert!(c.drops.is_empty());
        println!("MINECART_DISPENSE_APP_OK faces=6 one_per_pulse=6 occupied_refused=6 metadata_refused=1 unsigned_refused=1 fallback=1 pending_reopen=1 final_reopen=1 exact_record=1");
    }

    #[test]
    fn minecart_dispenser_ramp_app_exact_pre_movement_pose(){
        let root=std::env::temp_dir().join(format!("tc-minecart-ramp-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let dir=root.join("mundos").join(minecart_scope::SLUG);std::fs::create_dir_all(&dir).unwrap();let _scratch=Scratch(root.clone());
        let _signed=minecart_scope::begin_test_root(&root);
        let path=dir.join(crate::shell::WORLD_SAVE_FILE);
        let entry=WorldEntry{name:"QA minecart ramp".into(),slug:minecart_scope::SLUG.into(),dir:dir.clone(),save_path:path.clone(),
            seed:Some(minecart_scope::SEED),mode:None,size_bytes:0,modified_unix:None};
        let mut a=App::build(AudioEngine::silent_for_test);a.world=World::new(minecart_scope::SEED);a.base_seed=minecart_scope::SEED;
        a.current_world=Some(entry);a.screen=ShellScreen::Playing;a.grabbed=true;a.survival.mode=GameMode::Creative;
        a.eco=None;a.player=Player::new(Vec3::new(2.5,155.,2.5));a.spawn=a.player.pos;
        let p=IVec3::new(8,150,8);let mut ctrl=setup(&mut a,p,2);
        assert!(a.save_game(),"{}",a.error_message);
        let one=ItemStack::new(&a.items,ITEM_MINECART,1);
        let east=IVec3::new(1,0,0);
        for lower in [false,true]{
            if lower{ctrl=setup(&mut a,p,2);}
            let front=p+east;let rail=front+IVec3::new(0,if lower{-1}else{0},0);
            if lower{
                a.world.set_block_quiet(front,AIR);
                a.world.set_block_quiet(front+east,AIR);
                a.world.set_block_quiet(rail+IVec3::new(0,-1,0),STONE);
                a.world.set_block_quiet(rail,RAIL);
            }
            a.world.set_block_quiet(rail+east,STONE);
            a.world.set_block_quiet(rail+east+IVec3::new(0,1,0),RAIL);
            let want=Vec3::new(9.625,150.+if lower{-0.4}else{0.6},8.5);
            assert_eq!(crate::minecart::plan_dispense_qa(&a.world,p,2),Some(crate::minecart::DispensePlan::Spawn{rail,pos:want}));
            a.world.dispensers.inventories.get_mut(&p).unwrap().slots[0]=Some(one);
            pulse(&mut a,ctrl,4);
            let rows=a.carts.records().collect::<Vec<_>>();
            assert_eq!(rows.len(),1,"lower={lower}");
            assert_eq!(rows[0].pos,want);assert_eq!(a.world.dispensers.inventories[&p].slots[0],None);assert!(a.drops.is_empty());
            off(&mut a,ctrl);assert_eq!(a.carts.remove(rows[0].id),Some(rows[0]));
        }
        // Ejected along X, rail oriented N/S: exact X offset is .125
        // outside the current solver's admission radius. Refuse, never
        // place at the midpoint or mutate the item to fake equivalence.
        ctrl=setup(&mut a,p,2);
        let rail=p+east;
        a.world.set_block_quiet(rail+east,AIR);
        a.world.set_block_quiet(rail+IVec3::new(0,0,1),RAIL);
        a.world.set_block_quiet(rail+IVec3::new(0,-1,1),STONE);
        a.world.dispensers.inventories.get_mut(&p).unwrap().slots[0]=Some(one);
        pulse(&mut a,ctrl,4);assert_eq!(a.world.dispensers.inventories[&p].slots[0],Some(one));assert!(a.carts.carts().is_empty()&&a.drops.is_empty());
        println!("MINECART_RAMP_APP_OK front=1 lower=1 perpendicular_refused=1 exact_spawn=1");
    }

}
