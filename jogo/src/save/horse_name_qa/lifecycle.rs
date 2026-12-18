//! Runs the actual horse's equipment transition with an isolated name store.
//! Compiled only as part of the QA codec tests; nothing from App calls it.
use super::*;
use crate::{
    horse::{HorseArmor, HorseFleet, HorseId},
    item::{ItemRegistry, ItemStack},
};

struct BoundGear {
    seed: u64,
    fleet: HorseFleet,
    names: Vec<NamedEquipment>,
}

impl BoundGear {
    fn restore(data: &[u8]) -> Result<Self, SaveError> {
        let (bytes, names) = open(data)?;
        let save = game_from_bytes(&bytes)?;
        let mut fleet = HorseFleet::new(save.base_seed);
        if !fleet.restore(horse_records(&save)) {
            return Err(SaveError::CorruptChunk);
        }
        Ok(Self {
            seed: save.base_seed,
            fleet,
            names,
        })
    }

    fn seal(&self, bytes: &[u8]) -> Result<Vec<u8>, SaveError> {
        let loaded = game_from_bytes(bytes)?;
        if self.seed != loaded.base_seed || self.fleet.records() != horse_records(&loaded) {
            return Err(SaveError::CorruptChunk);
        }
        seal(bytes, &self.names)
    }

    fn equipment(&self, id: HorseId, slot: Slot, items: &ItemRegistry) -> Option<ItemStack> {
        let horse = self
            .fleet
            .records()
            .iter()
            .find(|h| h.id == id && h.health > 0. && h.tamed)?;
        let item = match slot {
            Slot::Saddle => horse.saddled.then_some(ITEM_SADDLE),
            Slot::Armor => horse.armor.map(HorseArmor::item),
        }?;
        let mut stack = ItemStack::new(items, item, 1);
        stack.name = self
            .names
            .iter()
            .find(|m| m.id == id && m.slot == slot && m.item == item)
            .map(|m| m.name);
        Some(stack)
    }

    fn exchange(
        &mut self,
        id: HorseId,
        slot: Slot,
        cursor: &mut Option<ItemStack>,
        items: &ItemRegistry,
    ) -> bool {
        if !self
            .fleet
            .records()
            .iter()
            .any(|h| h.id == id && h.health > 0. && h.tamed)
        {
            return false;
        }
        let mut bare = *cursor;
        if let Some(stack) = &mut bare {
            stack.name = None;
            let proper_slot = match slot {
                Slot::Saddle => stack.item == ITEM_SADDLE,
                Slot::Armor => HorseArmor::from_item(stack.item).is_some(),
            };
            if !proper_slot
                || *stack != ItemStack::new(items, stack.item, 1)
                || cursor
                    .as_ref()
                    .and_then(|s| s.name)
                    .is_some_and(|n| n.is_empty())
            {
                return false;
            }
        }
        let prior = self.equipment(id, slot, items);
        if prior == *cursor {
            return false;
        }
        // Two differently named items of the same material must still
        // exchange. HOR2 is unchanged and only the name binding moves.
        if prior.map(|s| s.item) != bare.map(|s| s.item)
            && !self.fleet.exchange_equipment(id, slot, &mut bare, items)
        {
            return false;
        }
        self.names.retain(|m| !(m.id == id && m.slot == slot));
        if let Some(stack) = *cursor {
            if let Some(name) = stack.name {
                self.names.push(NamedEquipment {
                    id,
                    slot,
                    item: stack.item,
                    name,
                });
                self.names.sort_unstable_by_key(key);
            }
        }
        *cursor = prior;
        true
    }

    fn damage(
        &mut self,
        id: HorseId,
        amount: f32,
        items: &ItemRegistry,
    ) -> Option<[Option<ItemStack>; 2]> {
        let equipment = [
            self.equipment(id, Slot::Saddle, items),
            self.equipment(id, Slot::Armor, items),
        ];
        let death = self.fleet.hurt(id, amount, false)?;
        debug_assert_eq!(death.saddle, equipment[0].is_some());
        debug_assert_eq!(
            death.armor.map(HorseArmor::item),
            equipment[1].map(|s| s.item)
        );
        self.names.retain(|m| m.id != id);
        Some(equipment)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        item::{ITEM_DIAMOND_HORSE_ARMOR, ITEM_GOLDEN_HORSE_ARMOR},
        math::Vec3,
        world::World,
    };

    fn fixture(seed: u64) -> World {
        let mut world = World::new(seed);
        assert!(world.set_horse_records(&[HorseRecord {
            id: 7,
            pos: Vec3::new(8.5, 80., 8.5),
            yaw: 0.,
            health: 30.,
            temper: 100,
            tamed: true,
            saddled: true,
            armor: Some(HorseArmor::Gold),
        }]));
        world
    }

    fn named(items: &ItemRegistry, id: ItemId, name: &str) -> ItemStack {
        let mut stack = ItemStack::new(items, id, 1);
        stack.name = ItemName::new(name);
        stack
    }

    #[test]
    fn cavalo_nome_qa_troca_mesmo_material_e_recupera_uma_vez_apos_reabrir() {
        let mut world = fixture(26);
        let base = super::super::super::world_to_bytes(&world);
        let items = ItemRegistry::new();
        let mut gear = BoundGear::restore(&base).unwrap();
        let selavel = named(&items, ITEM_SADDLE, "Caminhante");
        let ouro = named(&items, ITEM_GOLDEN_HORSE_ARMOR, "Sol");
        let outro_ouro = named(&items, ITEM_GOLDEN_HORSE_ARMOR, "Lua");
        let diamante = named(&items, ITEM_DIAMOND_HORSE_ARMOR, "Norte");

        let mut cursor = Some(selavel);
        assert!(gear.exchange(7, Slot::Saddle, &mut cursor, &items));
        assert_eq!(cursor, Some(ItemStack::new(&items, ITEM_SADDLE, 1)));
        let mut cursor = Some(ouro);
        assert!(gear.exchange(7, Slot::Armor, &mut cursor, &items));
        assert_eq!(
            cursor,
            Some(ItemStack::new(&items, ITEM_GOLDEN_HORSE_ARMOR, 1))
        );
        let mut cursor = Some(outro_ouro);
        assert!(gear.exchange(7, Slot::Armor, &mut cursor, &items));
        assert_eq!(cursor, Some(ouro));
        let mut cursor = Some(diamante);
        assert!(gear.exchange(7, Slot::Armor, &mut cursor, &items));
        assert_eq!(cursor, Some(outro_ouro));

        assert!(gear.seal(&base).is_err(), "registro base ainda com ouro");
        assert!(world.set_horse_records(gear.fleet.records()));
        let changed = super::super::super::world_to_bytes(&world);
        let sealed = gear.seal(&changed).unwrap();
        let mut gear = BoundGear::restore(&sealed).unwrap();
        assert_eq!(gear.equipment(7, Slot::Saddle, &items), Some(selavel));
        assert_eq!(gear.equipment(7, Slot::Armor, &items), Some(diamante));

        let mut cursor = None;
        assert!(gear.exchange(7, Slot::Saddle, &mut cursor, &items));
        assert_eq!(cursor, Some(selavel));
        assert_eq!(gear.equipment(7, Slot::Saddle, &items), None);
        assert!(gear.damage(7, 0.2, &items).is_none());
        assert_eq!(gear.equipment(7, Slot::Armor, &items), Some(diamante));
        assert_eq!(gear.damage(7, 200., &items), Some([None, Some(diamante)]));
        assert!(gear.damage(7, 200., &items).is_none());
        assert!(gear.names.is_empty());
        assert!(world.set_horse_records(gear.fleet.records()));
        let base_dead = super::super::super::world_to_bytes(&world);
        assert_eq!(gear.seal(&base_dead).unwrap(), base_dead);
    }

    #[test]
    fn cavalo_nome_qa_recusa_metadado_incompativel_e_o_mundo_errado() {
        let world = fixture(26);
        let base = super::super::super::world_to_bytes(&world);
        let mut gear = BoundGear::restore(&base).unwrap();
        let items = ItemRegistry::new();
        let mut bad_count = named(&items, ITEM_GOLDEN_HORSE_ARMOR, "Sol");
        bad_count.count = 2;
        let mut bad_damage = named(&items, ITEM_GOLDEN_HORSE_ARMOR, "Sol");
        bad_damage.durability = Some(1);
        let mut bad_name = ItemStack::new(&items, ITEM_GOLDEN_HORSE_ARMOR, 1);
        bad_name.name = Some(ItemName::default());
        for invalid in [
            bad_count,
            bad_damage,
            bad_name,
            named(&items, ITEM_SADDLE, "Lua"),
        ] {
            let mut cursor = Some(invalid);
            assert!(!gear.exchange(7, Slot::Armor, &mut cursor, &items));
            assert_eq!(cursor, Some(invalid));
        }
        assert_eq!(gear.seal(&base).unwrap(), base);
        let unrelated = super::super::super::world_to_bytes(&fixture(27));
        assert!(gear.seal(&unrelated).is_err());
    }
}
