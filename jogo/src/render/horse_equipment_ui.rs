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
                let mut moved = None;
                let slot = equipment_slot(i);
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
