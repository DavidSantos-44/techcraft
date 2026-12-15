use std::collections::HashMap;
use jogo_voxel::{
    block::{FURNACE, SMOKER, STONE, comparator_block, comparator_state},
    crafting::{recipes, CraftingGrid},
    furnace::{FurnaceKind, FurnaceState},
    item::{ItemRegistry, ItemStack, ITEM_ACACIA_LOG, ITEM_BUCKET, ITEM_COAL, ITEM_COOKED_BEEF,
        ITEM_DARK_OAK_LOG, ITEM_FURNACE, ITEM_LAVA_BUCKET, ITEM_LOG, ITEM_PLANKS, ITEM_RAW_BEEF,
        ITEM_RAW_IRON, ITEM_SMOKER, ITEM_SPRUCE_LOG},
    math::IVec3, redstone::Redstone,
    save::{game_from_bytes,game_to_bytes},
    texture::{generate_atlas,ATLAS_LAYERS,TILE_SIZE,TILE_SMOKER_SIDE},
    world::World,
};

fn stocked(r: &ItemRegistry, input: jogo_voxel::item::ItemId, fuel: jogo_voxel::item::ItemId) -> FurnaceState {
    FurnaceState {
        input: Some(ItemStack::new(r,input,16)),
        fuel: Some(ItemStack::new(r,fuel,1)),
        ..FurnaceState::new()
    }
}

#[test]
fn bancada_com_troncos_mistos_e_id_proprio_sem_trocar_fornalha() {
    let r = ItemRegistry::new();
    let mut grid = CraftingGrid::new(3,3);
    for (i,id) in [(1,ITEM_LOG),(3,ITEM_SPRUCE_LOG),(4,ITEM_FURNACE),(5,ITEM_ACACIA_LOG),(7,ITEM_DARK_OAK_LOG)] {
        grid.cells[i] = Some(ItemStack::new(&r,id,1));
    }
    let mut wrong = grid.clone();
    wrong.cells[7] = Some(ItemStack::new(&r,ITEM_PLANKS,1));
    assert!(wrong.craft_once(&recipes(),&r).is_none());
    assert_eq!(grid.craft_once(&recipes(),&r),Some(ItemStack::new(&r,ITEM_SMOKER,1)));
    assert!(grid.cells.iter().all(Option::is_none));
    assert_eq!(r.get(ITEM_SMOKER).unwrap().places,Some(SMOKER));
    let w = World::new(1);
    assert_eq!(w.registry.get(SMOKER).drop,Some((ITEM_SMOKER,1,1)));
    assert_eq!(w.registry.get(FURNACE).drop,Some((ITEM_FURNACE,1,1)));
}

#[test]
fn cozinha_em_cinco_s_rejeita_minerio_e_carvao_rende_o_mesmo() {
    let r = ItemRegistry::new();
    let mut smoke = stocked(&r,ITEM_RAW_BEEF,ITEM_COAL);
    assert_eq!(smoke.tick_for(FurnaceKind::Smoker,4.875,&r),0);
    assert_eq!(smoke.tick_for(FurnaceKind::Smoker,0.125,&r),1);
    assert_eq!(smoke.output.unwrap().item,ITEM_COOKED_BEEF);
    assert_eq!(smoke.tick_for(FurnaceKind::Smoker,35.,&r),7);
    assert!(!smoke.is_burning());
    assert_eq!(smoke.output.unwrap().count,8);
    let mut regular = stocked(&r,ITEM_RAW_BEEF,ITEM_COAL);
    assert_eq!(regular.tick(5.,&r),0);
    assert_eq!(regular.tick(75.,&r),8);
    assert_eq!(regular,smoke);

    let unchanged = stocked(&r,ITEM_RAW_IRON,ITEM_COAL);
    let mut wrong = unchanged;
    assert_eq!(wrong.tick_for(FurnaceKind::Smoker,100.,&r),0);
    assert_eq!(wrong, unchanged);
    assert_eq!(wrong.tick(10.,&r),1);

    let mut lava = stocked(&r,ITEM_RAW_BEEF,ITEM_LAVA_BUCKET);
    assert_eq!(lava.tick_for(FurnaceKind::Smoker,5.,&r),1);
    assert_eq!(lava.fuel.unwrap().item,ITEM_BUCKET);
    assert_eq!(lava.burn_remaining,990.);
}

#[test]
fn save_reabre_receita_parcial_estoque_e_xp_sem_mudar_fornalha() {
    let r = ItemRegistry::new();
    let mut w = World::new(1);
    let p = IVec3::new(8,100,8);
    w.set_block(p,SMOKER);
    let mut smoke = stocked(&r,ITEM_RAW_BEEF,ITEM_COAL);
    smoke.fuel.as_mut().unwrap().count = 2;
    assert_eq!(smoke.tick_for(FurnaceKind::Smoker,7.5,&r),1);
    let encoded = game_to_bytes(&w,None,&HashMap::from([(p,smoke)]));
    let saved = game_from_bytes(&encoded).unwrap();
    assert_eq!(saved.world.get_block(p),SMOKER);
    assert_eq!(saved.furnaces[&p],smoke);
    let mut back = saved.furnaces[&p];
    assert_eq!(back.tick_for(FurnaceKind::Smoker,2.375,&r),0);
    assert_eq!(back.tick_for(FurnaceKind::Smoker,0.125,&r),1);
    assert_eq!(back.output.unwrap().count,2);
    assert_eq!(back.xp_pending,0.70);
    let carry = back.take_contents();
    assert_eq!(carry.iter().map(|item| item.count as usize).sum::<usize>(),17);
    assert!(back.take_contents().is_empty());
}

#[test]
fn comparador_e_atlas_do_defumador_tem_saida_propria() {
    let r = ItemRegistry::new();
    let mut w = World::new(1);
    let storage = IVec3::new(8,100,8);
    let meter = IVec3::new(9,100,8);
    w.set_block(storage,SMOKER);
    w.set_block(IVec3::new(9,99,8),STONE);
    w.set_block(meter,comparator_block(2,false,0));
    let smoke = stocked(&r,ITEM_RAW_BEEF,ITEM_COAL);
    let mut logic = Redstone::new();
    logic.notify_furnace_inventory(&w,storage);
    let furnaces = HashMap::from([(storage,smoke)]);
    for _ in 0..8 { logic.tick_for_furnaces(&mut w,0.05,&furnaces,&r); }
    assert_eq!(comparator_state(w.get_block(meter)).unwrap().output,smoke.analog_signal(&r));
    assert!(smoke.analog_signal(&r)>0);
    let atlas = generate_atlas();
    let area = (TILE_SIZE * TILE_SIZE * 4) as usize;
    assert_eq!(atlas.len(), area * ATLAS_LAYERS as usize);
    let i = usize::from(TILE_SMOKER_SIDE) * area;
    assert!(atlas[i..i+area].chunks_exact(4).all(|p|p[3]==255));
}
