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
        // Other known block inventories must not be treated as empty air.
        // Their sided insertion rules require a later integration.
        if id==crate::block::HOPPER||id==crate::block::SHULKER_BOX_QA||id==crate::block::BREWING_STAND{return Some(false);}
        None
    }
    pub(super) fn drain_dispenser_orphans(&mut self){
        self.drops.extend(std::mem::take(&mut self.world.dispensers.orphaned).into_iter().map(|(p,s)|DroppedItem::from_block(s,p)));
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
                    if matches!(one.item,ITEM_WATER_BUCKET|ITEM_LAVA_BUCKET){
                        if crate::block::cauldron_level(self.world.get_block(target)).is_none()&&crate::fluid::pour_bucket(&mut self.world,target,one.item).is_some(){
                            replacement=Some(ITEM_BUCKET);self.queue_affected(target);self.fluids.notify(target);self.redstone.notify(target);
                            true
                        }else{self.drops.push(dispenser::ejection(one,p,state.facing,random));true}
                    }else if one.item==ITEM_BUCKET{
                        if let Some(item)=(crate::block::cauldron_level(self.world.get_block(target)).is_none()).then(||crate::fluid::fill_bucket(&mut self.world,target)).flatten(){
                            replacement=Some(item);self.queue_affected(target);self.fluids.notify(target);self.redstone.notify(target);true
                        }else{self.drops.push(dispenser::ejection(one,p,state.facing,random));true}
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
