use jogo_voxel::{
    block::{BlockRegistry, TALL_GRASS},
    drops::DroppedItem,
    item::{ItemRegistry, ITEM_SEEDS},
    math::IVec3,
    survival::block_drops_with,
    world::World,
};

#[test]
fn grama_alta_sem_semente_nao_cria_item_invalido_ao_salvar() {
    let items = ItemRegistry::new();
    let blocks = BlockRegistry::new();
    let mut world = World::new(20261212);
    // Posição da primeira pilha vazia reproduzida no mundo QA com
    // streaming: nascente/corrente arranca a planta fora da tela.
    let failing = IVec3::new(-90, 162, -33);
    let roll = |pos| block_drops_with(
        None, TALL_GRASS, blocks.get(TALL_GRASS), pos, None, &items, None, false,
    );
    let rows: Vec<_> = roll(failing).into_iter()
        .map(|stack| DroppedItem::from_block(stack, failing)).collect();
    assert_eq!(world.set_drop_records(&rows, &items), Ok(()));
    assert!(rows.is_empty());
    let legit: Vec<_> = (-110..-70)
        .map(|x| IVec3::new(x, 162, -33))
        .flat_map(|pos| roll(pos).into_iter().map(move |s| DroppedItem::from_block(s, pos)))
        .collect();
    assert!(!legit.is_empty(), "rolagens de uma semente continuam existindo");
    assert!(legit.iter().all(|d| d.stack.item == ITEM_SEEDS && d.stack.count == 1));
    assert_eq!(world.set_drop_records(&legit, &items), Ok(()));
    assert_eq!(world.take_drop_records(), legit);
}
