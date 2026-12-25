//! O bloco é só ponto de acesso: funis, comparadores e baús comuns não
//! veem o armazenamento pessoal. A interface usa as transações normais.
use super::*;
use crate::block::is_ender_chest;
use crate::item::click_stack_slot;
use crate::storage::CHEST_SLOTS;

impl App {
    pub(super) fn ender_chest_accessible(&self, pos: IVec3) -> bool {
        self.world.is_resident(pos)
            && is_ender_chest(self.world.get_block(pos))
            && !self.world.is_solid(pos + IVec3::new(0, 1, 0))
    }

    pub(super) fn open_ender_chest(&mut self, pos: IVec3) {
        if !self.ender_chest_accessible(pos) {
            return;
        }
        self.close_ui();
        self.ender_chest_open = Some(pos);
        self.ui_open = true;
        self.mouse_left = false;
        self.mouse_right = false;
        self.breaking.reset();
        self.set_grab(false);
        self.play_at_block(Sound::Chest, pos);
    }

    fn ender_slots(&self) -> [Option<ItemStack>; CHEST_SLOTS] {
        self.survival
            .ender_storage()
            .map_or([None; CHEST_SLOTS], |c| c.slots)
    }

    fn ender_slot(&self, slot: usize) -> Option<ItemStack> {
        self.survival.ender_storage().and_then(|c| c.slots[slot])
    }

    pub(super) fn ender_chest_click(&mut self, pos: IVec3, right: bool) {
        if !self.ender_chest_accessible(pos) {
            self.close_ui();
            return;
        }
        let (layout, _) = self.chest_layout_for(false);
        let Some(hit) = chest_hit_test(&layout, self.mouse_ndc) else {
            return;
        };
        let shift = ui_shift_pressed(self.mod_keys()) && self.cursor_stack.is_none();
        match (hit, shift) {
            (ChestHit::Inventory(slot), true) => {
                let Some(stack) = self.survival.inventory.slots[slot] else {
                    return;
                };
                let valid=crate::shulker_box::valid_contents(stack,&self.items);
                #[cfg(feature="qa-mending-native-anvil")]
                let valid=valid||crate::save::native_mending_stack_valid(stack,&self.items);
                if !valid {
                    return;
                }
                let mut slots = self.ender_slots();
                let leftover = crate::item::add_to_slots(&mut slots, stack, &self.items);
                for (i, next) in slots.into_iter().enumerate() {
                    if next != self.ender_slot(i) {
                        self.survival
                            .replace_ender_slot(i, next, &self.items)
                            .expect("transferência de pilha previamente validada");
                    }
                }
                self.survival.inventory.slots[slot] = leftover;
            }
            (ChestHit::Chest(slot), true) => {
                if let Some(stack) = self.ender_slot(slot) {
                    let leftover = self.survival.inventory.add(stack, &self.items);
                    self.survival
                        .replace_ender_slot(slot, leftover, &self.items)
                        .expect("remanescente de pilha válida");
                }
            }
            (ChestHit::Inventory(slot), false) => {
                self.cursor_stack =
                    self.survival
                        .inventory
                        .click_slot(slot, self.cursor_stack, right, &self.items);
            }
            (ChestHit::Chest(slot), false) => {
                let mut next = self.ender_slot(slot);
                let cursor = click_stack_slot(&mut next, self.cursor_stack, right, &self.items);
                if self
                    .survival
                    .replace_ender_slot(slot, next, &self.items)
                    .is_ok()
                {
                    self.cursor_stack = cursor;
                }
            }
        }
    }

    pub(super) fn ender_chest_drop(&mut self, pos: IVec3, all: bool) -> Option<ItemStack> {
        if !self.ender_chest_accessible(pos) {
            self.close_ui();
            return None;
        }
        let (layout, _) = self.chest_layout_for(false);
        match chest_hit_test(&layout, self.mouse_ndc)? {
            ChestHit::Inventory(slot) => {
                take_for_drop(&mut self.survival.inventory.slots[slot], all)
            }
            ChestHit::Chest(slot) => {
                let mut next = self.ender_slot(slot);
                let outgoing = take_for_drop(&mut next, all)?;
                self.survival
                    .replace_ender_slot(slot, next, &self.items)
                    .ok()?;
                Some(outgoing)
            }
        }
    }

    pub(super) fn ender_chest_vertices(&self) -> Vec<HudVertex> {
        if !self
            .ender_chest_open
            .is_some_and(|pos| self.ender_chest_accessible(pos))
        {
            return Vec::new();
        }
        let aspect = self.aspect();
        let (layout, pack) = self.chest_layout_for(false);
        let storage = self.ender_slots().map(|stack| self.slot_view(stack));
        let inventory = self
            .survival
            .inventory
            .slots
            .map(|stack| self.slot_view(stack));
        let cursor = self.cursor_stack.map(|stack| self.slot_view(Some(stack)));
        pack.and_then(|p| {
            crate::hud::build_java_named_chest_ui(
                aspect,
                &layout,
                &storage,
                &inventory,
                cursor,
                self.mouse_ndc,
                p,
                "Baú do Ender",
            )
        })
        .unwrap_or_else(|| {
            build_chest_ui(
                aspect,
                &layout,
                &storage,
                &inventory,
                cursor,
                self.mouse_ndc,
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::{AIR, CHEST, ENDER_CHEST, STONE};
    use crate::item::{
        ITEM_DIAMOND, ITEM_ENDER_CHEST, ITEM_EYE_OF_ENDER, ITEM_OBSIDIAN, ITEM_SHULKER_BOX,
    };

    #[test]
    fn bau_ender_receita_centro_e_separacao_do_registro() {
        let items = ItemRegistry::new();
        let mut grid = crate::crafting::CraftingGrid::new(3, 3);
        for (i, slot) in grid.cells.iter_mut().enumerate() {
            *slot = Some(ItemStack::new(
                &items,
                if i == 4 {
                    ITEM_EYE_OF_ENDER
                } else {
                    ITEM_OBSIDIAN
                },
                1,
            ));
        }
        let recipes = crate::crafting::recipes();
        assert_eq!(
            grid.preview(&recipes, &items).unwrap().item,
            ITEM_ENDER_CHEST
        );
        grid.cells.swap(0, 4);
        assert!(grid.preview(&recipes, &items).is_none());
        assert!(!crate::block::is_chest(ENDER_CHEST));
        assert!(!crate::block::is_full_cube(ENDER_CHEST));
        assert_eq!(
            items.get(ITEM_ENDER_CHEST).unwrap().places,
            Some(ENDER_CHEST)
        );
        let mut state = SurvivalState::new();
        state.inventory.slots[0] = Some(ItemStack::new(&items, ITEM_ENDER_CHEST, 1));
        let pos = Vec3::new(4.5, 120., 7.5);
        let player = save::PlayerSave::new(pos, 0., 0., pos, state);
        let encoded = save::game_to_bytes(&World::new(51), Some(&player), &HashMap::new());
        assert_eq!(
            save::save_version_of(&encoded),
            Some(save::SAVE_VERSION_ENDER_STORAGE)
        );
        assert_eq!(
            save::game_from_bytes(&encoded).unwrap().player,
            Some(player)
        );
    }

    #[test]
    fn bau_ender_dois_acessos_troca_dimensao_quebra_e_reabre_sem_duplicar() {
        let dir = std::env::temp_dir().join(format!("tc-ender-app-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("world.dvxl");
        let mut world = World::new(51);
        let first = IVec3::new(4, 210, 5);
        let second = IVec3::new(5, 210, 5);
        let normal = IVec3::new(6, 210, 5);
        for x in 3..=6 {
            for z in 3..=8 {
                world.set_block_quiet(IVec3::new(x, 209, z), STONE);
            }
        }
        for (p, id) in [(first, ENDER_CHEST), (second, ENDER_CHEST), (normal, CHEST)] {
            world.set_block_quiet(p, id);
            world.set_block_quiet(p + IVec3::new(0, 1, 0), AIR);
        }
        let items = ItemRegistry::new();
        let mut state = SurvivalState::new();
        state.inventory.slots[0] = Some(ItemStack::new(&items, ITEM_DIAMOND, 7));
        let feet = Vec3::new(4.5, 210., 7.5);
        let player = save::PlayerSave::new(feet, 0., -0.36, feet, state);
        let bytes = save::game_to_bytes(&world, Some(&player), &HashMap::new());
        assert_eq!(
            save::save_version_of(&bytes),
            Some(save::SAVE_VERSION_ENDER_STORAGE)
        );
        std::fs::write(&path, bytes).unwrap();
        let mut app = App::build(AudioEngine::silent_for_test);
        app.load_save_in_preview_scopes(&path, None, None).unwrap();
        app.current_world = Some(WorldEntry {
            name: "QA".into(),
            slug: "qa-bau-ender".into(),
            dir: dir.clone(),
            save_path: path.clone(),
            seed: None,
            mode: None,
            size_bytes: 0,
            modified_unix: None,
        });

        app.use_right(true);
        assert_eq!(app.ender_chest_open, Some(first));
        assert!(!app.ender_chest_vertices().is_empty());
        let layout = app.chest_layout_for(false).0;
        let aim = |(x0, y0, x1, y1): (f32, f32, f32, f32)| ((x0 + x1) / 2., (y0 + y1) / 2.);
        app.mouse_ndc = aim(layout.inventory[0]);
        app.keys.insert(KeyCode::ShiftLeft);
        app.ui_click(false);
        app.keys.remove(&KeyCode::ShiftLeft);
        assert!(app.survival.inventory.slots[0].is_none());
        app.open_ender_chest(second);
        assert_eq!(app.ender_slot(0).unwrap().count, 7);
        app.mouse_ndc = aim(layout.chest[0]);
        let portable = ItemStack::new(&items, ITEM_SHULKER_BOX, 1);
        app.cursor_stack = Some(portable);
        app.ui_click(false);
        assert_eq!(app.cursor_stack, Some(portable));
        app.cursor_stack = None;
        app.drop_key();
        assert_eq!(app.drops.len(), 1);
        assert_eq!(app.drops[0].stack.count, 1);
        assert_eq!(app.ender_slot(0).unwrap().count, 6);

        app.open_chest(normal);
        assert_eq!(app.ender_chest_open, None);
        assert!(app.chests.get(&normal).unwrap().is_empty());
        app.close_ui();
        app.survival.mode = GameMode::Creative;
        app.grabbed = true;
        app.mouse_left = true;
        app.break_tick(0.1);
        app.mouse_left = false;
        assert_eq!(app.world.get_block(first), AIR);
        assert_eq!(app.drops.len(), 1);

        app.open_ender_chest(second);
        app.swap_to_dimension(Dimension::Final);
        assert_eq!(app.ender_chest_open, None);
        let remote = IVec3::new(4, 210, 5);
        let west = crate::storage::ender_chest_block(ChestFacing::West);
        app.world.set_block_quiet(remote, west);
        app.world.set_block_quiet(remote + IVec3::new(0, 1, 0), AIR);
        app.open_ender_chest(remote);
        assert_eq!(app.ender_slot(0).unwrap().count, 6);
        assert!(app.save_game());
        app.load_save_in_preview_scopes(&path, None, None).unwrap();
        assert_eq!(app.world.dimension, Dimension::Final);
        assert_eq!(app.world.get_block(remote), west);
        app.open_ender_chest(remote);
        assert_eq!(app.ender_chest_open, Some(remote));
        assert_eq!(app.ender_slot(0).unwrap().count, 6);
        assert!(app.chests.is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
