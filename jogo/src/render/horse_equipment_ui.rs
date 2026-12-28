use super::*;
use crate::horse::{HorseArmor, HorseEquipmentSlot, HorseId, HorseRecord};

impl App {
    fn horse_equipment_target(&self, id: HorseId) -> Option<HorseRecord> {
        if self.world.dimension != Dimension::Overworld {
            return None;
        }
        self.horses.records().iter().copied().find(|horse| {
            let offset = horse.pos - self.player.pos;
            let allowed=true;
            #[cfg(feature="qa-equine-cargo-app")] let allowed=self.horses.equine(id).is_none()||self.horses.native_record(id).is_some_and(|r|r.life.age>=0);
            allowed&&horse.id == id
                && horse.tamed
                && horse.health > 0.0
                && self.world.is_resident(horse.pos.block_pos())
                && offset.dot(offset) <= 64.0
        })
    }

    pub(super) fn open_horse_equipment(&mut self, id: HorseId) -> bool {
        if self.horse_equipment_target(id).is_none() {
            return false;
        }
        self.open_ui(2, 2);
        self.horse_equipment_open = Some(id);
        true
    }

    pub(super) fn open_personal_or_horse_equipment(&mut self) {
        if !self
            .horses
            .ridden()
            .is_some_and(|id| self.open_horse_equipment(id))
        {
            self.open_ui(2, 2);
        }
    }

    pub(super) fn close_invalid_horse_equipment(&mut self) {
        if self
            .horse_equipment_open
            .is_some_and(|id| self.horse_equipment_target(id).is_none())
        {
            self.close_ui();
        }
    }

    fn horse_equipment_layout(&self) -> crate::hud::ChestLayout {
        let (w, h) = self
            .gfx
            .as_ref()
            .map_or((1280, 720), |gfx| (gfx.config.width, gfx.config.height));
        #[cfg(feature="qa-equine-cargo-app")]
        if let Some(variant)=self.horse_equipment_open.and_then(|id|self.horses.equine(id)){return crate::hud::equine_equipment_layout(w,h,variant.slots().is_some());}
        crate::hud::horse_equipment_layout(w, h)
    }

    // Same ordinary HOR+HLF1 identity already used by the native life
    // profile. Stage/foreign paths keep their old behavior. This UI-only
    // check is deliberately outside the frame loop.
    #[cfg(feature="qa-horse-ordinary-shift-atomic")]
    pub(super) fn ordinary_native_horse_shift_scope(&self,id:HorseId)->bool{
        #[cfg(feature="qa-equine-cargo-app")] if self.horses.equine_stage_active()||self.horses.has_equine_variants(){return false;}
        #[cfg(feature="qa-equine-cargo-fleet")] if self.horses.equine(id).is_some(){return false;}
        self.ordinary_armadillo_world()&&self.horses.native_record(id).is_some()
            &&self.current_world.as_ref().is_some_and(|e|horse_life_app::ordinary_path(&e.save_path)
                &&["equine-cargo-cena.cfg","equine-breed-cena.cfg","equine-ride-cena.cfg","donkey-natural-cena.cfg",
                    "ocelot-cena.cfg","ocelot-breed-cena.cfg","ocelot-natural-cena.cfg","parrot-natural-cena.cfg",
                    "parrot-wander-cena.cfg","goat-repeat-cena.cfg"].into_iter().all(|n|
                        matches!(e.dir.join(n).symlink_metadata(),Err(e) if e.kind()==std::io::ErrorKind::NotFound)))
            &&self.horse_equipment_target(id).is_some_and(|b|{
                let p=b.pos.block_pos();self.streamer.is_active(ChunkPos::from_world(p.x,p.z))
            })
    }

    pub(super) fn horse_equipment_click(&mut self, id: HorseId, right: bool) {
        let Some(horse) = self.horse_equipment_target(id) else {
            self.close_ui();
            return;
        };
        let Some(hit) = chest_hit_test(&self.horse_equipment_layout(), self.mouse_ndc) else {
            return;
        };
        let shift = ui_shift_pressed(self.mod_keys()) && self.cursor_stack.is_none();
        #[cfg(feature="qa-equine-cargo-app")]
        if self.horses.equine(id).is_some(){self.equine_equipment_click(id,horse,hit,right,shift);return;}
        match hit {
            ChestHit::Chest(i) if shift => {
                let slot = equipment_slot(i);
                #[cfg(feature="qa-horse-ordinary-shift-atomic")]
                if self.ordinary_native_horse_shift_scope(id){
                    // G72 cargo saddle preflight: reserve actual inventory
                    // space before removing canonical equipment. Same
                    // transaction for the existing armor slot. No fallback
                    // drop or equipment mutation when the pack is full.
                    let item=match slot{
                        HorseEquipmentSlot::Saddle=>horse.saddled.then_some(crate::item::ITEM_SADDLE),
                        HorseEquipmentSlot::Armor=>horse.armor.map(HorseArmor::item),
                    };
                    let Some(stack)=item.map(|id|ItemStack::new(&self.items,id,1))else{return;};
                    let mut inv=self.survival.inventory.clone();
                    if inv.add(stack,&self.items).is_none(){
                        let mut moved=None;
                        if self.horses.exchange_equipment(id,slot,&mut moved,&self.items){
                            debug_assert_eq!(moved,Some(stack));self.survival.inventory=inv;
                        }
                    }
                    return;
                }
                let mut moved = None;
                if self
                    .horses
                    .exchange_equipment(id, slot, &mut moved, &self.items)
                {
                    if let Some(left) = self.survival.inventory.add(moved.unwrap(), &self.items) {
                        let mut put_back = Some(left);
                        if !self
                            .horses
                            .exchange_equipment(id, slot, &mut put_back, &self.items)
                        {
                            self.drop_stack(left, 0.0);
                        }
                    }
                }
            }
            ChestHit::Chest(i) => {
                self.horses.exchange_equipment(
                    id,
                    equipment_slot(i),
                    &mut self.cursor_stack,
                    &self.items,
                );
            }
            ChestHit::Inventory(i) if shift => {
                let mut stack = self.survival.inventory.slots[i];
                let slot = match stack.map(|s| s.item) {
                    Some(crate::item::ITEM_SADDLE) if !horse.saddled => HorseEquipmentSlot::Saddle,
                    Some(item)
                        if horse.armor.is_none() && HorseArmor::from_item(item).is_some() =>
                    {
                        HorseEquipmentSlot::Armor
                    }
                    _ => return,
                };
                if self
                    .horses
                    .exchange_equipment(id, slot, &mut stack, &self.items)
                {
                    self.survival.inventory.slots[i] = stack;
                }
            }
            ChestHit::Inventory(i) => {
                self.cursor_stack = self.survival.inventory.click_slot(
                    i,
                    self.cursor_stack.take(),
                    right,
                    &self.items,
                );
            }
        }
    }

    pub(super) fn horse_equipment_drop(&mut self, id: HorseId, all: bool) -> Option<ItemStack> {
        self.horse_equipment_target(id)?;
        let hit=chest_hit_test(&self.horse_equipment_layout(),self.mouse_ndc)?;
        #[cfg(feature="qa-equine-cargo-app")]
        if self.horses.equine(id).is_some(){return match hit{
            ChestHit::Inventory(i)=>take_for_drop(&mut self.survival.inventory.slots[i],all),
            ChestHit::Chest(0)=>{let mut s=None;self.horses.exchange_equipment(id,HorseEquipmentSlot::Saddle,&mut s,&self.items);s},
            ChestHit::Chest(i)=>self.horses.drop_equine_slot(id,i-1,all,&self.items).ok().flatten(),
        };}
        match hit {
            ChestHit::Inventory(i) => take_for_drop(&mut self.survival.inventory.slots[i], all),
            ChestHit::Chest(i) => {
                let mut stack = None;
                self.horses
                    .exchange_equipment(id, equipment_slot(i), &mut stack, &self.items);
                stack
            }
        }
    }

    pub(super) fn horse_equipment_vertices(&self) -> Vec<HudVertex> {
        let Some(horse) = self
            .horse_equipment_open
            .and_then(|id| self.horse_equipment_target(id))
        else {
            return Vec::new();
        };
        #[cfg(feature="qa-equine-cargo-app")]
        if let Some(v)=self.horses.equine(horse.id){
            use crate::equine_cargo::Species;
            let title=match v.species(){Species::Donkey=>"Burro",Species::Mule=>"Mula",Species::Skeleton=>"Cavalo esqueleto",Species::Zombie=>"Cavalo zumbi"};
            let mut gear=Vec::with_capacity(16);gear.push(self.slot_view(horse.saddled.then(||ItemStack::new(&self.items,crate::item::ITEM_SADDLE,1))));
            if let Some(slots)=v.slots(){gear.extend(slots.iter().map(|s|self.slot_view(*s)));}
            let inv=self.survival.inventory.slots.map(|s|self.slot_view(s));let cursor=self.cursor_stack.map(|s|self.slot_view(Some(s)));
            return crate::hud::build_equine_equipment_ui(self.aspect(),&self.horse_equipment_layout(),&gear,&inv,cursor,self.mouse_ndc,title);
        }
        let gear = [
            horse.saddled.then_some(crate::item::ITEM_SADDLE),
            horse.armor.map(HorseArmor::item),
        ]
        .map(|item| self.slot_view(item.map(|id| ItemStack::new(&self.items, id, 1))));
        let inv = self
            .survival
            .inventory
            .slots
            .map(|stack| self.slot_view(stack));
        let cursor = self.cursor_stack.map(|stack| self.slot_view(Some(stack)));
        crate::hud::build_horse_equipment_ui(
            self.aspect(),
            &self.horse_equipment_layout(),
            gear,
            &inv,
            cursor,
            self.mouse_ndc,
        )
    }
}

fn equipment_slot(i: usize) -> HorseEquipmentSlot {
    match i {
        0 => HorseEquipmentSlot::Saddle,
        1 => HorseEquipmentSlot::Armor,
        _ => unreachable!("a grade tem apenas dois slots"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        block::STONE,
        item::{ITEM_DIAMOND_HORSE_ARMOR, ITEM_GOLDEN_HORSE_ARMOR, ITEM_SADDLE, ITEM_STONE},
    };

    fn fixture() -> App {
        let mut app = App::build(AudioEngine::silent_for_test);
        app.world = World::new(61);
        app.base_seed = 61;
        app.screen = ShellScreen::Playing;
        for x in 5..=12 {
            for z in 5..=14 {
                app.world.set_block_quiet(IVec3::new(x, 79, z), STONE);
            }
        }
        app.player = Player::new(Vec3::new(8.5, 80.0, 11.25));
        app.player.pitch = -0.24;
        app.horses = crate::horse::HorseFleet::new(61);
        assert!(app.horses.restore(&[HorseRecord {
            id: 7,
            pos: Vec3::new(8.5, 80.0, 8.5),
            yaw: 0.0,
            temper: 100,
            tamed: true,
            saddled: true,
            health: 30.0,
            armor: Some(HorseArmor::Gold),
        }]));
        app.survival.mode = GameMode::Survival;
        app
    }

    fn click(app: &mut App, rect: (f32, f32, f32, f32)) {
        let (x0, y0, x1, y1) = rect;
        app.mouse_ndc = ((x0 + x1) * 0.5, (y0 + y1) * 0.5);
        app.ui_click(false);
    }

    #[test]
    fn cavalo_equipamento_abre_montado_e_agachado_sem_mudar_montaria() {
        let mut app = fixture();
        app.use_right(true);
        assert_eq!(app.horses.ridden(), Some(7));
        assert_eq!(app.horse_equipment_open, None);
        app.open_personal_or_horse_equipment();
        assert_eq!(app.horse_equipment_open, Some(7));
        assert!(!app.horse_equipment_vertices().is_empty());
        assert!(app.close_ui_key(KeyCode::Escape));
        assert_eq!(app.horses.ridden(), Some(7));
        app.horses.detach();
        app.player = Player::new(Vec3::new(8.5, 80.0, 11.25));
        app.player.pitch = -0.24;
        app.keys.insert(KeyCode::ControlLeft);
        app.use_right(true);
        assert_eq!(app.horse_equipment_open, Some(7));
        assert_eq!(app.horses.ridden(), None);
    }

    #[test]
    fn cavalo_equipamento_troca_e_escape_devolve_cursor_ao_salvar() {
        let mut app = fixture();
        let diamond = ItemStack::new(&app.items, ITEM_DIAMOND_HORSE_ARMOR, 1);
        let gold = ItemStack::new(&app.items, ITEM_GOLDEN_HORSE_ARMOR, 1);
        app.survival.inventory.slots[0] = Some(diamond);
        app.keys.insert(KeyCode::ControlLeft);
        app.use_right(true);
        app.keys.remove(&KeyCode::ControlLeft);
        let layout = app.horse_equipment_layout();
        click(&mut app, layout.inventory[0]);
        assert_eq!(app.cursor_stack, Some(diamond));
        click(&mut app, layout.chest[1]);
        assert_eq!(app.cursor_stack, Some(gold));
        assert_eq!(app.horses.records()[0].armor, Some(HorseArmor::Diamond));
        assert!(app.close_ui_key(KeyCode::Escape));
        assert_eq!(app.survival.inventory.slots[0], Some(gold));
        let root = std::env::temp_dir().join(format!(
            "tc-horse-ui-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        let entry = crate::shell::create_world_entry(
            &root,
            "QA Equipamento do Cavalo",
            61,
            GameMode::Survival.name(),
        )
        .unwrap();
        app.current_world = Some(entry.clone());
        assert!(app.save_game());
        app.load_save_from(&entry.save_path).unwrap();
        assert_eq!(app.horses.records()[0].armor, Some(HorseArmor::Diamond));
        assert_eq!(app.survival.inventory.slots[0], Some(gold));
        assert_eq!(app.cursor_stack, None);
        assert_eq!(app.horse_equipment_open, None);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn cavalo_equipamento_shift_e_fechamento_distante_nao_perdem_itens() {
        let mut app = fixture();
        assert!(app.open_horse_equipment(7));
        let layout = app.horse_equipment_layout();
        app.keys.insert(KeyCode::ShiftLeft);
        app.survival
            .inventory
            .slots
            .fill(Some(ItemStack::new(&app.items, ITEM_STONE, 64)));
        click(&mut app, layout.chest[0]);
        assert!(app.horses.records()[0].saddled);
        assert!(app.drops.is_empty());
        app.survival.inventory.slots[0] = None;
        click(&mut app, layout.chest[0]);
        let saddle = ItemStack::new(&app.items, ITEM_SADDLE, 1);
        assert_eq!(app.survival.inventory.slots[0], Some(saddle));
        assert!(!app.horses.records()[0].saddled);
        click(&mut app, layout.inventory[0]);
        assert!(app.horses.records()[0].saddled);
        assert!(app.survival.inventory.slots[0].is_none());
        app.keys.remove(&KeyCode::ShiftLeft);
        click(&mut app, layout.chest[0]);
        assert_eq!(app.cursor_stack, Some(saddle));
        app.player.pos.z += 9.0;
        app.close_invalid_horse_equipment();
        assert!(!app.ui_open);
        assert_eq!(app.horse_equipment_open, None);
        assert!(app.survival.inventory.slots.contains(&Some(saddle)));
        assert!(!app.horses.records()[0].saddled);
    }
}

#[cfg(feature="qa-horse-ordinary-shift-proof")]
pub fn horse_ordinary_shift_process_proof()->Result<(),String>{
    use crate::{block::{AIR,STONE},horse_breeding::{Archive,Record,Life,Phenotype,Attributes},
        item::{ITEM_STONE,ITEM_SADDLE,ITEM_GOLDEN_HORSE_ARMOR,ItemName}};
    let root=crate::launch_root::ordinary_end_root().ok_or("ordinary launch required")?;
    let marker=root.join("qa-horse-ordinary-shift-proof.txt");
    if !marker.symlink_metadata().is_ok_and(|m|m.file_type().is_file())
        ||std::fs::read(&marker).ok().as_deref()!=Some(b"TECHCRAFT HORSE ORDINARY SHIFT DISPOSABLE 1\n"){return Err("disposable proof marker required".into());}
    let worlds=root.join("mundos");
    if !std::fs::read_dir(&worlds).is_ok_and(|mut d|d.next().is_none()){return Err("empty disposable worlds required".into());}
    let build=||Box::new(App::build(||AudioEngine::without_output_for_qa(root.join("horse-ordinary-shift-audio.cfg"))));
    let mut a=build();
    if !a.create_world_with_proof(&worlds,"Ordinary horse equipment shift",207,GameMode::Survival,None)?{return Err(a.error_message.clone());}
    let entry=a.current_world.clone().ok_or("world absent")?;
    let cp=ChunkPos::new(0,0);let p=Vec3::new(7.5,250.,7.5);let hay=IVec3::new(12,250,12);
    a.world.generate_area(cp,2);
    for x in 0..16{for z in 0..16{for y in 245..256{
        a.world.set_block_quiet(IVec3::new(x,y,z),if y==249{STONE}else{AIR});
    }}}
    a.world.set_block_quiet(hay,crate::hay_native::block(2));a.world.relight_area(cp);
    let setup=|a:&mut App|{
        a.eco=None;a.eco_texto=None;a.screen=ShellScreen::Playing;a.grabbed=true;a.loading=None;a.ui_open=false;
        a.survival.mode=GameMode::Survival;a.horses.set_native_spawn(false);
        a.player=Player::new(p+Vec3::new(0.,0.,2.5));a.player.on_ground=true;a.keys.clear();
        let d=p+Vec3::new(0.,0.8,0.)-a.player.eye();a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));
        a.reset_streaming_around_player();a.streamer.prime(&mut a.world,cp,2);
    };
    let body=HorseRecord{id:901,pos:p,yaw:0.,temper:100,tamed:true,saddled:true,health:24.,armor:Some(HorseArmor::Gold)};
    let native=Archive{records:vec![Record{id:901,life:Life::default(),phenotype:Phenotype{color:4,markings:2},
        attributes:Attributes{health:24.,jump_strength:0.65,movement_speed:0.18}}],phase:0.};
    setup(&mut a);a.mobs.clear();a.drops.clear();a.orbs.clear();
    assert!(a.horses.restore(&[body])&&a.horses.restore_native(Some(native)));
    assert!(a.update_world_if_playing(0.05));setup(&mut a);
    assert!(a.ordinary_native_horse_shift_scope(901));
    let archived=a.horses.native_archive().unwrap();
    let occupied=a.world.engine_occupation.as_ref().ok_or("ordinary occupation absent")?;
    assert!(occupied.known()&&!occupied.records().is_empty());
    assert_eq!(occupied.sampled_ticks(),a.native_clock.unwrap().simulated_ticks());
    let occupation=occupied.clone();
    let saddle=ItemStack::new(&a.items,ITEM_SADDLE,1);
    let armor=ItemStack::new(&a.items,ITEM_GOLDEN_HORSE_ARMOR,1);
    let named_saddle=ItemStack{name:ItemName::new("Sela de teste"),..saddle};
    let named_armor=ItemStack{name:ItemName::new("Armadura de teste"),..armor};
    a.survival.inventory.slots.fill(Some(ItemStack::new(&a.items,ITEM_STONE,64)));
    a.survival.inventory.slots[2]=Some(named_saddle);a.survival.inventory.slots[3]=Some(named_armor);
    a.survival.inventory.selected=0;
    let open=|a:&mut App|{
        assert_eq!(a.horses.target(&a.world,a.player.eye(),a.player.look_dir(),4.),Some(901));
        a.keys.insert(KeyCode::ControlLeft);a.use_right(true);a.keys.remove(&KeyCode::ControlLeft);
        assert_eq!(a.horse_equipment_open,Some(901));assert_eq!(a.horses.ridden(),None);
        a.keys.insert(KeyCode::ShiftLeft);
    };
    let click=|a:&mut App,rect:(f32,f32,f32,f32)|{a.mouse_ndc=((rect.0+rect.2)*0.5,(rect.1+rect.3)*0.5);a.ui_click(false);};
    open(&mut a);let l=a.horse_equipment_layout();let before=a.survival.inventory.slots;
    let body_before=a.horses.records()[0];
    click(&mut a,l.chest[0]);click(&mut a,l.chest[1]);
    assert_eq!(a.horses.records()[0],body_before);
    assert_eq!(a.survival.inventory.slots,before);assert!(a.drops.is_empty());assert!(a.cursor_stack.is_none());
    a.survival.inventory.slots[0]=None;a.survival.inventory.slots[1]=None;
    click(&mut a,l.chest[0]);click(&mut a,l.chest[1]);
    assert!(!a.horses.records()[0].saddled&&a.horses.records()[0].armor.is_none());
    assert_eq!(a.survival.inventory.slots[0],Some(saddle));assert_eq!(a.survival.inventory.slots[1],Some(armor));
    assert!(a.drops.is_empty()&&a.cursor_stack.is_none());
    // Already-empty slots cannot mint items.
    click(&mut a,l.chest[0]);click(&mut a,l.chest[1]);
    assert_eq!(a.survival.inventory.slots[0],Some(saddle));assert_eq!(a.survival.inventory.slots[1],Some(armor));
    a.keys.remove(&KeyCode::ShiftLeft);assert!(a.close_ui_key(KeyCode::Escape));
    assert!(a.save_game(),"{}",a.error_message);
    let first=save::load_game(&entry.save_path).map_err(|e|e.to_string())?;
    assert_eq!(first.world.horse_life_archive(),Some(&archived));
    assert_eq!(first.world.engine_occupation,Some(occupation.clone()));
    assert_eq!(first.world.get_block(hay),crate::hay_native::block(2));
    assert_eq!(save::save_version_of(&std::fs::read(&entry.save_path).map_err(|e|e.to_string())?),Some(u32::from_le_bytes(*b"HLF1")));
    if let Some(path)=std::env::var_os("TECHCRAFT_HORSE_SHIFT_OUT_WITNESS"){std::fs::copy(&entry.save_path,path).map_err(|e|e.to_string())?;}
    drop(first);drop(a);
    let mut a=build();a.current_world=Some(entry.clone());a.load_save_from(&entry.save_path)?;setup(&mut a);
    assert_eq!(a.horses.native_archive(),Some(archived.clone()));assert_eq!(a.world.engine_occupation,Some(occupation.clone()));
    assert!(!a.horses.records()[0].saddled&&a.horses.records()[0].armor.is_none());
    assert_eq!(a.survival.inventory.slots[0],Some(saddle));assert_eq!(a.survival.inventory.slots[1],Some(armor));
    assert!(a.ordinary_native_horse_shift_scope(901));
    open(&mut a);let l=a.horse_equipment_layout();let before=a.survival.inventory.slots;
    // Existing canonical-only HOR equipment carrier must not erase names.
    click(&mut a,l.inventory[2]);click(&mut a,l.inventory[3]);
    assert_eq!(a.survival.inventory.slots,before);
    assert!(!a.horses.records()[0].saddled&&a.horses.records()[0].armor.is_none());
    click(&mut a,l.inventory[0]);click(&mut a,l.inventory[1]);
    assert!(a.horses.records()[0].saddled);assert_eq!(a.horses.records()[0].armor,Some(HorseArmor::Gold));
    assert!(a.survival.inventory.slots[0].is_none()&&a.survival.inventory.slots[1].is_none());
    assert_eq!(a.survival.inventory.slots[2],Some(named_saddle));assert_eq!(a.survival.inventory.slots[3],Some(named_armor));
    a.keys.remove(&KeyCode::ShiftLeft);assert!(a.close_ui_key(KeyCode::Escape));
    assert!(a.save_game(),"{}",a.error_message);
    if let Some(path)=std::env::var_os("TECHCRAFT_HORSE_SHIFT_IN_WITNESS"){std::fs::copy(&entry.save_path,path).map_err(|e|e.to_string())?;}
    drop(a);
    let mut a=build();a.current_world=Some(entry.clone());a.load_save_from(&entry.save_path)?;setup(&mut a);
    assert_eq!(a.horses.native_archive(),Some(archived));assert_eq!(a.world.engine_occupation,Some(occupation));
    assert!(a.horses.records()[0].saddled);assert_eq!(a.horses.records()[0].armor,Some(HorseArmor::Gold));
    assert_eq!(a.survival.inventory.slots[2],Some(named_saddle));assert_eq!(a.survival.inventory.slots[3],Some(named_armor));
    assert_eq!(a.horses.records().len(),1);assert!(a.drops.is_empty());
    // The ordinary shift adapter refuses foreign signed markers without
    // admitting any EQC species or changing the base HOR+HLF1 reader.
    let foreign=entry.dir.join("equine-cargo-cena.cfg");
    std::fs::write(&foreign,b"foreign scope witness").map_err(|e|e.to_string())?;
    assert!(!a.ordinary_native_horse_shift_scope(901));
    std::fs::remove_file(&foreign).map_err(|e|e.to_string())?;
    println!("HORSE_ORDINARY_SHIFT_OK native_HLF1=1 actual_sneak_ray=1 actual_ui_click=1 full_no_mutation=2 saddle_armor_shift=2 empty_no_mint=1 metadata_refused=2 cold2=1 no_drop=1 mixed_occupation_hay=1 foreign_off=1 no_EQC=1");
    Ok(())
}
#[cfg(all(test,not(feature="qa-horse-ordinary-shift-atomic"),feature="qa-horse-life-native",feature="qa-hay-native",feature="qa-slime-occupation-native"))]
#[test]
fn horse_ordinary_shift_previous_reader_accepts(){
    use crate::item::{ITEM_SADDLE,ITEM_GOLDEN_HORSE_ARMOR,ItemName};
    let items=crate::item::ItemRegistry::new();let saddle=ItemStack::new(&items,ITEM_SADDLE,1);let armor=ItemStack::new(&items,ITEM_GOLDEN_HORSE_ARMOR,1);
    let mut n=0;
    for(key,equipped)in[("TECHCRAFT_HORSE_SHIFT_OUT_WITNESS",false),("TECHCRAFT_HORSE_SHIFT_IN_WITNESS",true)]{
        let Some(path)=std::env::var_os(key)else{continue;};
        let bytes=std::fs::read(path).unwrap();assert_eq!(save::save_version_of(&bytes),Some(u32::from_le_bytes(*b"HLF1")));
        let g=save::game_from_bytes(&bytes).unwrap();
        let body=g.world.horse_records();assert_eq!(body.len(),1);assert_eq!(body[0].id,901);assert_eq!(body[0].saddled,equipped);
        assert_eq!(body[0].armor,equipped.then_some(HorseArmor::Gold));
        let native=g.world.horse_life_archive().unwrap();assert_eq!(native.records.len(),1);assert_eq!(native.records[0].id,901);
        let occ=g.world.engine_occupation.as_ref().unwrap();assert!(occ.known()&&!occ.records().is_empty());
        assert_eq!(occ.sampled_ticks(),g.world.native_clock.unwrap().simulated_ticks());
        assert_eq!(g.world.get_block(IVec3::new(12,250,12)),crate::hay_native::block(2));
        let slots=g.player.unwrap().survival.inventory.slots;
        assert_eq!(slots[0],(!equipped).then_some(saddle));assert_eq!(slots[1],(!equipped).then_some(armor));
        assert_eq!(slots[2],Some(ItemStack{name:ItemName::new("Sela de teste"),..saddle}));
        assert_eq!(slots[3],Some(ItemStack{name:ItemName::new("Armadura de teste"),..armor}));
        assert!(g.world.drop_records().is_empty());n+=1;
    }
    if n>0{assert_eq!(n,2);println!("HORSE_ORDINARY_SHIFT_PREVIOUS_READER_OK HLF1_HOR_OCC1_NWC1=2 hay=1 metadata_exact=1 no_new_format=1");}
}

#[cfg(feature="qa-equine-cargo-app")]
impl App{
    fn equine_equipment_click(&mut self,id:HorseId,horse:HorseRecord,hit:ChestHit,right:bool,shift:bool){
        match (hit,shift){
            (ChestHit::Chest(0),true)=>{
                let Some(s)=horse.saddled.then(||ItemStack::new(&self.items,crate::item::ITEM_SADDLE,1))else{return;};
                let mut inv=self.survival.inventory.clone();
                if inv.add(s,&self.items).is_none(){
                    let mut moved=None;
                    if self.horses.exchange_equipment(id,HorseEquipmentSlot::Saddle,&mut moved,&self.items)&&moved==Some(s){self.survival.inventory=inv;}
                }
            }
            (ChestHit::Chest(0),false)=>{self.horses.exchange_equipment(id,HorseEquipmentSlot::Saddle,&mut self.cursor_stack,&self.items);}
            (ChestHit::Chest(i),true)=>{let _=self.horses.shift_equine_out(id,i-1,&mut self.survival.inventory,&self.items);}
            (ChestHit::Chest(i),false)=>{let _=self.horses.click_equine_cargo(id,i-1,&mut self.cursor_stack,right,&self.items);}
            (ChestHit::Inventory(i),true)=>{
                let source=&mut self.survival.inventory.slots[i];
                if !horse.saddled&&source.is_some_and(|s|s.item==crate::item::ITEM_SADDLE){
                    if self.horses.exchange_equipment(id,HorseEquipmentSlot::Saddle,source,&self.items){return;}
                }
                let _=self.horses.shift_equine_in(id,source,&self.items);
            }
            (ChestHit::Inventory(i),false)=>{self.cursor_stack=self.survival.inventory.click_slot(i,self.cursor_stack.take(),right,&self.items);}
        }
    }
}

#[cfg(all(test,feature="qa-general81-ordinary-composite"))]
#[test]
fn g81_ordinary_horse_package_visible_row_cold(){
    // This test is invoked only on a fresh copied/extracted disposable
    // stage. It never changes launch permissions or normal-world scope.
    if std::env::var("G81_HORSE_MENU_FIXTURE").as_deref()!=Ok("1"){return;}
    let expected=std::env::var_os("G81_HORSE_MENU_EXPECTED_ROOT").expect("fresh disposable root required");
    let expected=std::path::PathBuf::from(expected).canonicalize().unwrap();
    let binding=crate::launch_root::select_process().expect("normal launch binding");
    assert_eq!(binding.mode(),"normal");
    assert_eq!(binding.root().canonicalize().unwrap(),expected);
    assert_eq!(std::env::current_dir().unwrap().canonicalize().unwrap(),expected);
    crate::launch_root::install_process_binding(&binding).unwrap();
    // The route test compiles with the actual RELEASE feature graph,
    // without enabling the debug fixture builder.
    const NAME:&str="Cavalos - sela e equipamentos";
    const ID:u32=901;const OTHER:u32=903;const SEED:u64=207;
    let slug=crate::shell::sanitize_world_name(NAME);
    let all=crate::shell::list_worlds(&expected.join("mundos"));
    let entry=all.iter().find(|e|e.name==NAME&&e.slug==slug&&e.seed==Some(SEED)).expect("authored horse world absent").clone();
    let before:Vec<_>=all.iter().map(|e|(e.save_path.clone(),crate::updater::sha256_hex(&std::fs::read(&e.save_path).unwrap()))).collect();
    let untouched=|include_target:bool|for(p,h)in &before{
        if include_target||p!=&entry.save_path{assert_eq!(crate::updater::sha256_hex(&std::fs::read(p).unwrap()),*h,"save changed unexpectedly");}
    };
    assert!(entry.dir.read_dir().unwrap().all(|r|r.is_ok_and(|e|e.file_name().to_str().is_some_and(|n|!n.starts_with("qa-")&&!n.ends_with("-cena.cfg")))));
    let initial=crate::save::load_game(&entry.save_path).unwrap();
    assert_eq!(initial.world.horse_records().len(),2);
    let native_initial=initial.world.horse_life_archive().unwrap().clone();assert_eq!(native_initial.records.len(),2);
    drop(initial);
    let start=||{
        let mut a=Box::new(App::build(AudioEngine::silent_for_test));
        a.init_shell();assert_eq!(a.screen,ShellScreen::Title);assert!(a.current_world.is_none());
        assert!(!a.shell_key(KeyCode::Enter));assert_eq!(a.screen,ShellScreen::Worlds);
        let n=a.worlds.iter().position(|e|e.name==NAME&&e.slug==slug&&e.save_path.canonicalize().ok()==entry.save_path.canonicalize().ok()).unwrap();
        for _ in 0..a.worlds.len(){
            if a.world_selected==n{break}
            a.shell_wheel(if a.world_selected<n{1}else{-1});
        }
        assert_eq!(a.world_selected,n);
        let row=n-a.worlds_scroll;assert!(row<crate::shell::WORLD_ROWS_VISIBLE);
        a.mouse_ndc=crate::shell::world_row_rects(16./9.)[row].center();
        assert!(!a.shell_click());assert_eq!(a.screen,ShellScreen::Loading);
        assert!(a.current_world.is_none()&&a.loading.is_some());
        for _ in 0..5{a.shell_after_draw();}
        assert_eq!(a.screen,ShellScreen::Playing,"{}",a.error_message);
        assert_eq!(a.current_world.as_ref().unwrap().name,NAME);assert_eq!(a.base_seed,SEED);
        assert!(a.grabbed&&a.loading.is_none()&&!a.ui_open);
        assert!(a.ordinary_armadillo_world());
        assert!(!a.spawn_egg_active()&&!a.equine_egg_active());
        assert!(a.horses.native_record(ID).is_some()&&a.horses.native_record(OTHER).is_some());
        assert!(a.ordinary_native_horse_shift_scope(ID)||a.ordinary_native_horse_shift_scope(OTHER),"no native streamed horse after ordinary row");
        a
    };
    let get=|a:&App,id:u32|*a.horses.records().iter().find(|h|h.id==id).expect("native horse missing");
    let aim=|a:&mut App,id:u32|{
        let pos=get(a,id).pos;
        // Ray setup is only a player camera position in the same region;
        // no session, stream, entity, archive or game mode is modified.
        a.player=Player::new(pos+Vec3::new(0.,0.,2.5));
        a.player.on_ground=true;
        let d=pos+Vec3::new(0.,0.8,0.)-a.player.eye();
        a.player.yaw=(-d.x).atan2(-d.z);a.player.pitch=d.y.atan2(d.x.hypot(d.z));
        assert!(a.ordinary_native_horse_shift_scope(id));
        assert_eq!(a.horses.target(&a.world,a.player.eye(),a.player.look_dir(),4.),Some(id));
    };
    let mut a=start();untouched(true);
    use crate::item::{ItemName,ITEM_SADDLE,ITEM_GOLDEN_HORSE_ARMOR};
    let saddle=ItemStack::new(&a.items,ITEM_SADDLE,1);
    let armor=ItemStack::new(&a.items,ITEM_GOLDEN_HORSE_ARMOR,1);
    let named_saddle=ItemStack{name:ItemName::new("Sela com nome"),..saddle};
    let named_armor=ItemStack{name:ItemName::new("Armadura com nome"),..armor};
    assert_eq!(get(&a,ID).saddled,false);assert_eq!(get(&a,OTHER).armor,Some(HorseArmor::Gold));
    assert!(!a.survival.mode.is_creative());
    assert_eq!(a.survival.inventory.slots[0],Some(saddle));assert_eq!(a.survival.inventory.slots[1],Some(saddle));
    assert_eq!(a.survival.inventory.slots[2],Some(named_saddle));assert_eq!(a.survival.inventory.slots[3],Some(named_armor));
    // Direct ground-level stage starting ray (without repositioning).
    assert_eq!(a.horses.target(&a.world,a.player.eye(),a.player.look_dir(),4.),Some(ID));
    assert!(a.ordinary_native_horse_shift_scope(ID));
    a.survival.inventory.set_selected(2);let inv=a.survival.inventory.slots;
    a.use_right(true);assert_eq!(a.survival.inventory.slots,inv);assert!(!get(&a,ID).saddled);assert!(a.horses.ridden().is_none());
    a.survival.inventory.set_selected(0);a.use_right(true);
    assert!(get(&a,ID).saddled);assert!(a.survival.inventory.slots[0].is_none());
    a.survival.inventory.set_selected(1);a.use_right(true);assert_eq!(a.survival.inventory.slots[1],Some(saddle));assert!(get(&a,ID).saddled);
    // Actual right-click with crouch opens the OTHER native horse UI;
    // no direct use of open_horse_equipment or exchange helpers.
    aim(&mut a,OTHER);a.keys.insert(KeyCode::ControlLeft);a.use_right(true);a.keys.remove(&KeyCode::ControlLeft);
    assert_eq!(a.horse_equipment_open,Some(OTHER));assert!(a.horses.ridden().is_none());
    assert!(a.cursor_stack.is_none());a.keys.insert(KeyCode::ShiftLeft);
    let layout=a.horse_equipment_layout();
    let click=|a:&mut App,r:(f32,f32,f32,f32)|{
        a.mouse_ndc=((r.0+r.2)*0.5,(r.1+r.3)*0.5);a.ui_click(false);
    };
    let free_before=a.survival.inventory.slots;
    click(&mut a,layout.chest[0]);click(&mut a,layout.chest[1]);
    assert!(!get(&a,OTHER).saddled&&get(&a,OTHER).armor.is_none());
    assert!(a.drops.is_empty()&&a.cursor_stack.is_none());
    let out=a.survival.inventory.slots;
    let find=|stack:ItemStack|out.iter().enumerate().find(|(i,s)|free_before[*i].is_none()&&**s==Some(stack)).map(|(i,_)|i).expect("new canonical equipment slot");
    let saddle_ix=find(saddle);let armor_ix=find(armor);
    click(&mut a,layout.chest[0]);click(&mut a,layout.chest[1]);assert_eq!(a.survival.inventory.slots,out);
    click(&mut a,layout.inventory[2]);click(&mut a,layout.inventory[3]);
    assert_eq!(a.survival.inventory.slots,out);assert!(!get(&a,OTHER).saddled&&get(&a,OTHER).armor.is_none());
    click(&mut a,layout.inventory[saddle_ix]);click(&mut a,layout.inventory[armor_ix]);
    assert!(get(&a,OTHER).saddled&&get(&a,OTHER).armor==Some(HorseArmor::Gold));
    assert_eq!(a.survival.inventory.slots,free_before);
    a.keys.remove(&KeyCode::ShiftLeft);assert!(a.close_ui_key(KeyCode::Escape));
    let rows=[get(&a,ID),get(&a,OTHER)];let inv=a.survival.inventory.slots;
    let native=a.horses.native_archive().unwrap();
    assert_eq!(native.records.iter().filter(|r|r.id==ID||r.id==OTHER).cloned().collect::<Vec<_>>(),native_initial.records);
    untouched(true); // interactions are memory only until actual save
    super::equine_egg_app::menu_save_title(&mut a).unwrap();drop(a);
    untouched(false);
    let mut cold=start();
    assert_eq!([get(&cold,ID),get(&cold,OTHER)],rows);
    assert_eq!(cold.survival.inventory.slots,inv);
    assert_eq!(cold.horses.native_archive().unwrap().records.iter().filter(|r|r.id==ID||r.id==OTHER).cloned().collect::<Vec<_>>(),native_initial.records);
    for id in [ID,OTHER]{assert_eq!(cold.horses.records().iter().filter(|h|h.id==id).count(),1);}
    aim(&mut cold,ID);cold.survival.inventory.set_selected(1);cold.use_right(true);
    assert_eq!(cold.survival.inventory.slots[1],Some(saddle));assert!(get(&cold,ID).saddled);
    assert!(cold.drops.is_empty());untouched(false);
    println!("G81_ORDINARY_HORSE_MENU_COLD_OK actual_visible_row=2 current_unset=2 ordinary_scope=1 direct_debit_once=1 named_refused=3 actual_ctrl_shift_ui=1 empty_no_mint=1 native_HLF1_cold=2 no_dup=1 unrelated_saves_unchanged=1");
}
