use super::*;
use crate::horse::{HorseArmor, HorseEquipmentSlot, HorseId, HorseRecord};

impl App {
    fn horse_equipment_target(&self, id: HorseId) -> Option<HorseRecord> {
        if self.world.dimension != Dimension::Overworld {
            return None;
        }
        self.horses.records().iter().copied().find(|horse| {
            let offset = horse.pos - self.player.pos;
            horse.id == id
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
        match chest_hit_test(&self.horse_equipment_layout(), self.mouse_ndc)? {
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
    // A pickup while the horse menu is open can fill the last free slot.
    // Exit must keep the equipped item on the ground, and a real reopen
    // must neither duplicate it nor silently re-equip the horse.
    #[test]
    fn cavalo_equipamento_mochila_cheia_recupera_uma_sela_apos_reabrir() {
        let mut app = fixture();
        let saddle = ItemStack::new(&app.items, ITEM_SADDLE, 1);
        let stone = ItemStack::new(&app.items, ITEM_STONE, 64);
        app.survival.inventory.slots.fill(Some(stone));
        assert!(app.open_horse_equipment(7));
        let layout = app.horse_equipment_layout();
        click(&mut app, layout.chest[0]);
        assert_eq!(app.cursor_stack, Some(saddle));
        assert!(app.close_ui_key(KeyCode::Escape));
        assert_eq!(app.cursor_stack, None);
        assert_eq!(app.drops.len(), 1);
        assert_eq!(app.drops[0].stack, saddle);
        assert!(!app.horses.records()[0].saddled);

        let root = std::env::temp_dir().join(format!(
            "tc-horse-full-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        let entry = crate::shell::create_world_entry(
            &root,
            "QA mochila cheia",
            61,
            GameMode::Survival.name(),
        )
        .unwrap();
        app.current_world = Some(entry.clone());
        assert!(app.save_game());
        app.load_save_from(&entry.save_path).unwrap();
        assert_eq!(app.drops.len(), 1);
        assert_eq!(app.drops[0].stack, saddle);
        assert_eq!(app.survival.inventory.slots, [Some(stone); 36]);
        assert!(
            !app.horses
                .records()
                .iter()
                .find(|h| h.id == 7)
                .unwrap()
                .saddled
        );

        app.survival.inventory.slots[0] = None;
        let mut collected = 0;
        for _ in 0..100 {
            collected += crate::drops::update_drops(
                &mut app.drops,
                &app.world,
                app.player.pos,
                &mut app.survival.inventory,
                &app.items,
                0.05,
            );
        }
        assert_eq!(collected, 1);
        assert!(app.drops.is_empty());
        assert_eq!(app.survival.inventory.slots[0], Some(saddle));
        assert!(app.save_game());
        app.load_save_from(&entry.save_path).unwrap();
        assert!(app.drops.is_empty());
        assert_eq!(app.survival.inventory.slots[0], Some(saddle));
        assert!(
            !app.horses
                .records()
                .iter()
                .find(|h| h.id == 7)
                .unwrap()
                .saddled
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn cavalo_equipamento_recusa_item_renomeado_sem_apagar_o_nome() {
        let mut app = fixture();
        assert!(app.open_horse_equipment(7));
        let mut named = ItemStack::new(&app.items, ITEM_DIAMOND_HORSE_ARMOR, 1);
        named.name = crate::item::ItemName::new("Estrela do Norte");
        app.survival.inventory.slots[0] = Some(named);
        let layout = app.horse_equipment_layout();
        click(&mut app, layout.inventory[0]);
        click(&mut app, layout.chest[1]);
        assert_eq!(app.cursor_stack, Some(named));
        assert_eq!(app.horses.records()[0].armor, Some(HorseArmor::Gold));
        assert!(app.close_ui_key(KeyCode::Escape));
        assert_eq!(app.survival.inventory.slots[0], Some(named));
        assert!(app.drops.is_empty());
    }
}
