use jogo_voxel::{
    horse::{HorseArmor, HorseEquipmentSlot as Slot, HorseFleet, HorseRecord},
    item::{
        ItemRegistry, ItemStack, ITEM_DIAMOND_HORSE_ARMOR, ITEM_GOLDEN_HORSE_ARMOR, ITEM_SADDLE,
        ITEM_STONE,
    },
    math::Vec3,
};

fn horse(id: u32, tamed: bool, health: f32) -> HorseRecord {
    HorseRecord {
        id,
        pos: Vec3::new(0.5, 80.0, 0.5),
        yaw: 0.0,
        temper: 60,
        tamed,
        saddled: false,
        health,
        armor: None,
    }
}

#[test]
fn equipa_troca_e_retira_sem_copiar_item() {
    let mut fleet = HorseFleet::new(61);
    assert!(fleet.restore(&[horse(7, true, 30.0)]));
    let items = ItemRegistry::new();
    let saddle = ItemStack::new(&items, ITEM_SADDLE, 1);
    let gold = ItemStack::new(&items, ITEM_GOLDEN_HORSE_ARMOR, 1);
    let diamond = ItemStack::new(&items, ITEM_DIAMOND_HORSE_ARMOR, 1);
    let mut cursor = Some(saddle);
    assert!(fleet.exchange_equipment(7, Slot::Saddle, &mut cursor, &items));
    assert!(cursor.is_none() && fleet.records()[0].saddled);
    assert!(fleet.exchange_equipment(7, Slot::Saddle, &mut cursor, &items));
    assert_eq!(cursor, Some(saddle));
    assert!(!fleet.records()[0].saddled);

    cursor = Some(gold);
    assert!(fleet.exchange_equipment(7, Slot::Armor, &mut cursor, &items));
    assert!(cursor.is_none());
    let mut picked = Some(diamond);
    assert!(fleet.exchange_equipment(7, Slot::Armor, &mut picked, &items));
    assert_eq!(picked, Some(gold));
    assert_eq!(fleet.records()[0].armor, Some(HorseArmor::Diamond));
    assert!(fleet.exchange_equipment(7, Slot::Armor, &mut cursor, &items));
    assert_eq!(cursor, Some(diamond));
    assert_eq!(fleet.records()[0].armor, None);
    let mut empty = None;
    assert!(!fleet.exchange_equipment(7, Slot::Armor, &mut empty, &items));
    assert!(empty.is_none());
}

#[test]
fn slots_rejeitam_item_errado_metadados_e_cavalo_sem_acesso() {
    let mut fleet = HorseFleet::new(61);
    assert!(fleet.restore(&[
        horse(7, true, 30.0),
        horse(8, false, 30.0),
        horse(9, true, 0.0)
    ]));
    let before = fleet.records().to_vec();
    let items = ItemRegistry::new();
    let stone = ItemStack::new(&items, ITEM_STONE, 1);
    let saddle = ItemStack::new(&items, ITEM_SADDLE, 1);
    let mut big = saddle;
    big.count = 2;
    let mut damaged = ItemStack::new(&items, ITEM_GOLDEN_HORSE_ARMOR, 1);
    damaged.durability = Some(1);
    for (id, slot, item) in [
        (7, Slot::Saddle, stone),
        (7, Slot::Armor, stone),
        (7, Slot::Saddle, big),
        (7, Slot::Armor, damaged),
        (8, Slot::Saddle, saddle),
        (9, Slot::Saddle, saddle),
        (10, Slot::Saddle, saddle),
    ] {
        let mut cursor = Some(item);
        assert!(!fleet.exchange_equipment(id, slot, &mut cursor, &items));
        assert_eq!(cursor, Some(item));
        assert_eq!(fleet.records(), &before);
    }
}

#[test]
fn troca_de_armadura_persiste_e_so_equipo_atual_cai() {
    use jogo_voxel::{
        save::{game_from_bytes, game_to_bytes, PlayerSave},
        survival::SurvivalState,
        world::World,
    };
    let items = ItemRegistry::new();
    let mut fleet = HorseFleet::new(61);
    let mut ready = horse(7, true, 30.0);
    ready.armor = Some(HorseArmor::Gold);
    ready.saddled = true;
    assert!(fleet.restore(&[ready]));
    let mut cursor = Some(ItemStack::new(&items, ITEM_DIAMOND_HORSE_ARMOR, 1));
    assert!(fleet.exchange_equipment(7, Slot::Armor, &mut cursor, &items));
    let mut player = SurvivalState::new();
    player.inventory.slots[0] = cursor.take();
    let player = PlayerSave::new(ready.pos, 0.0, 0.0, ready.pos, player);
    let mut world = World::new(61);
    assert!(world.set_horse_records(fleet.records()));
    let loaded = game_from_bytes(&game_to_bytes(&world, Some(&player), &Default::default()))
        .expect("save compatível");
    assert_eq!(loaded.player, Some(player));
    assert!(fleet.restore(loaded.world.horse_records()));
    let death = fleet.hurt(7, 255.0, false).expect("atingiu o cavalo");
    assert!(death.saddle);
    assert_eq!(death.armor, Some(HorseArmor::Diamond));
    assert!(fleet.hurt(7, 255.0, false).is_none());
}
