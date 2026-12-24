use std::collections::HashMap;

use jogo_voxel::{
    drops::{update_drops, DropArchiveError, DroppedItem},
    fishing::{award_catch, Catch},
    item::{ItemName, ItemRegistry, ItemStack, ITEM_COD, ITEM_FISHING_ROD, ITEM_STONE},
    math::Vec3,
    save::{game_from_bytes, game_to_bytes, PlayerSave},
    survival::SurvivalState,
    world::World,
};

#[test]
fn vara_63_de_64_e_captura_com_inventario_lotado_reabrem_uma_vez() {
    let registry = ItemRegistry::new();
    let def = registry.get(ITEM_FISHING_ROD).unwrap();
    // Regressão: vara usa desgaste próprio, sem ser ferramenta de mineração.
    assert!(def.tool.is_none() && def.armor.is_none());
    assert_eq!(def.max_durability(), Some(64));
    let mut survival = SurvivalState::new();
    survival
        .inventory
        .slots
        .fill(Some(ItemStack::new(&registry, ITEM_STONE, 64)));
    let mut rod = ItemStack::new(&registry, ITEM_FISHING_ROD, 1);
    rod.name = ItemName::new("Vara da margem");
    survival.inventory.slots[0] = Some(rod);
    let fish = award_catch(Catch::Fish, &mut survival, &registry).expect("inventário cheio → drop");
    assert_eq!((fish.item, fish.count), (ITEM_COD, 1));
    assert_eq!(survival.inventory.count_item(ITEM_COD), 0);
    assert_eq!(survival.experience.total, 1);
    let worn = survival.inventory.slots[0].take().unwrap();
    assert_eq!(worn.durability, Some(63));
    let mut world = World::new(18);
    world.set_block_quiet(
        jogo_voxel::math::IVec3::new(0, 90, 0),
        jogo_voxel::block::STONE,
    );
    let player = Vec3::new(0.5, 91.0, 0.5);
    let center = player + Vec3::new(0.0, 0.9, 0.0);
    let drops = [
        DroppedItem::new(worn, center, Vec3::ZERO),
        DroppedItem::new(fish, center, Vec3::ZERO),
    ];
    let mut too_high = drops[0];
    too_high.stack.durability = Some(65);
    assert_eq!(
        world.set_drop_records(&[too_high], &registry),
        Err(DropArchiveError::InvalidRecord)
    );
    world.set_drop_records(&drops, &registry).unwrap();

    let player_save = PlayerSave::new(player, 0.0, 0.0, player, survival);
    let bytes = game_to_bytes(&world, Some(&player_save), &HashMap::new());
    let mut reopened = game_from_bytes(&bytes).unwrap();
    let mut inventory = reopened.player.take().unwrap().survival.inventory;
    let mut actual_drops = reopened.world.take_drop_records();
    assert_eq!(actual_drops, drops);
    assert!(reopened.world.take_drop_records().is_empty());
    assert_eq!(inventory.count_item(ITEM_FISHING_ROD), 0);
    assert_eq!(
        update_drops(
            &mut actual_drops,
            &reopened.world,
            player,
            &mut inventory,
            &registry,
            0.05
        ),
        0
    );
    assert_eq!(actual_drops[0].stack.durability, Some(63));
    // Disponibilize dois slots e passe a proteção de coleta.
    inventory.slots[1] = None;
    for _ in 0..11 {
        update_drops(
            &mut actual_drops,
            &reopened.world,
            player,
            &mut inventory,
            &registry,
            0.05,
        );
    }
    assert!(actual_drops.is_empty());
    assert_eq!(inventory.count_item(ITEM_FISHING_ROD), 1);
    assert_eq!(inventory.count_item(ITEM_COD), 1);
    assert!(inventory.slots.iter().flatten().any(|s| *s == worn));
}
