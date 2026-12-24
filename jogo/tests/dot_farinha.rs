use std::collections::HashSet;

use jogo_voxel::{
    block::{
        crop_block, crop_stage, wheat_block, wheat_stage, BlockId, AIR, CARROT_0, DIRT, FARMLAND,
        LEAVES, LOG, MELON_BLOCK, MELON_STEM_0, NETHER_WART_0, SAPLING, SOUL_SAND, STONE, SUGAR_CANE,
    },
    chunk::ChunkPos,
    crafting::{recipes, CraftingGrid},
    farming::{apply_bone_meal, BoneMealResult, FarmRng},
    generation::{tree_shape, TreeSpecies},
    item::{ItemRegistry, ItemStack, ITEM_BONE, ITEM_BONE_MEAL},
    math::IVec3,
    texture::{generate_atlas, ATLAS_LAYERS, TILE_ARROW, TILE_BONE_MEAL, TILE_SIZE},
    world::World,
};

const POS: IVec3 = IVec3::new(8, 81, 8);
const BELOW: IVec3 = IVec3::new(8, 80, 8);

fn plant(base: BlockId, soil: BlockId) -> World {
    let mut world = World::new(42);
    world.set_block_quiet(BELOW, soil);
    world.set_block_quiet(POS, base);
    world
}

#[test]
fn osso_em_qualquer_slot_do_inventario_vira_tres() {
    let reg = ItemRegistry::new();
    assert_eq!(ITEM_BONE.0, 490);
    assert_eq!(ITEM_BONE_MEAL.0, 618);
    assert_eq!(reg.get(ITEM_BONE_MEAL).unwrap().tile, TILE_BONE_MEAL);
    let mut grid = CraftingGrid::new(2, 2);
    grid.cells[3] = Some(ItemStack::new(&reg, ITEM_BONE, 2));
    let result = grid.craft_once_with_remainders(&recipes(), &reg).unwrap();
    assert_eq!((result.output.item, result.output.count), (ITEM_BONE_MEAL, 3));
    assert_eq!(grid.cells[3].as_ref().unwrap().count, 1);
    assert!(result.overflow.is_empty());
}

#[test]
fn tres_culturas_crescem_em_uma_celula_e_nao_gastam_maduras() {
    for &base in &[wheat_block(0), CARROT_0, MELON_STEM_0] {
        let mut world = plant(base, FARMLAND);
        let neighbor = IVec3::new(9, 81, 8);
        let soil = IVec3::new(9, 80, 8);
        world.set_block_quiet(soil, DIRT);
        let mut rng = FarmRng::new(10);
        let mut stage = 0;
        while stage < 3 {
            let result = apply_bone_meal(&mut world, POS, &mut rng);
            assert!(result.consumes());
            assert_eq!(result, BoneMealResult::Grew(vec![POS]));
            let id = world.get_block(POS);
            let now = wheat_stage(id).or_else(|| crop_stage(id).map(|(_, n)| n)).unwrap();
            assert!(now > stage && now - stage <= 2 && now <= 3);
            stage = now;
        }
        let result = apply_bone_meal(&mut world, POS, &mut rng);
        assert_eq!(result, BoneMealResult::Invalid);
        assert!(!result.consumes());
        assert_eq!(world.get_block(neighbor), AIR, "não cria fruto em clique maduro");
        assert_eq!(world.get_block(soil), DIRT);
    }
}

#[test]
fn alvos_invalidos_e_apoio_errado_nao_editam_ou_gastam() {
    for (id, support) in [
        (STONE, DIRT), (AIR, FARMLAND), (SUGAR_CANE, DIRT),
        (NETHER_WART_0, SOUL_SAND), (wheat_block(0), STONE),
        (crop_block(CARROT_0, 1), DIRT), (SAPLING, STONE), (MELON_BLOCK, DIRT),
    ] {
        let mut world = plant(id, support);
        assert_eq!(apply_bone_meal(&mut world, POS, &mut FarmRng::new(10)), BoneMealResult::Invalid);
        assert_eq!(world.get_block(POS), id);
        assert_eq!(world.get_block(BELOW), support);
    }
}

#[test]
fn muda_pode_falhar_gastando_e_depois_germina_sem_apagar_vizinhos() {
    let mut world = plant(SAPLING, DIRT);
    let shape = tree_shape(world.seed, TreeSpecies::Oak, POS.x, POS.z);
    let at = |(x, y, z)| IVec3::new(POS.x + x, POS.y + y, POS.z + z);
    let &leaf = shape.leaves.iter().find(|&&(x, _, z)| x != 0 || z != 0).unwrap();
    let rock = at(leaf);
    world.set_block_quiet(rock, STONE);
    let neighbor_tree = IVec3::new(10, 81, 8);
    world.set_block_quiet(neighbor_tree, LOG);
    let mut blocked_roll = false;
    for seed in 0..100 {
        match apply_bone_meal(&mut world, POS, &mut FarmRng::new(seed)) {
            BoneMealResult::ConsumedNoGrowth => {
                blocked_roll = true;
                assert_eq!(world.get_block(POS), SAPLING);
            }
            BoneMealResult::Grew(changed) => {
                assert!(blocked_roll, "cena deve pegar ao menos uma falha antes de crescer");
                let expected: HashSet<_> = shape.logs.iter().chain(&shape.leaves)
                    .copied().map(at).filter(|&p| p != rock && p != neighbor_tree).collect();
                assert_eq!(expected.len(), changed.len());
                assert_eq!(changed.into_iter().collect::<HashSet<_>>(), expected);
                assert_eq!(world.get_block(POS), LOG);
                assert_eq!(world.get_block(rock), STONE);
                assert_eq!(world.get_block(neighbor_tree), LOG);
                assert!(shape.leaves.iter().any(|&p| world.get_block(at(p)) == LEAVES));
                return;
            }
            BoneMealResult::Invalid => panic!("muda válida rejeitada"),
        }
    }
    panic!("nenhuma germinação");
}

#[test]
fn muda_bloqueada_ou_chunk_ausente_nao_muda_mundo_parcialmente() {
    let mut world = plant(SAPLING, DIRT);
    let rock = IVec3::new(POS.x, POS.y + 1, POS.z);
    world.set_block_quiet(rock, STONE);
    for seed in 0..24 {
        assert_eq!(apply_bone_meal(&mut world, POS, &mut FarmRng::new(seed)), BoneMealResult::ConsumedNoGrowth);
    }
    assert_eq!(world.get_block(POS), SAPLING);
    assert_eq!(world.get_block(rock), STONE);
    let edge = IVec3::new(15, 81, 8);
    world.set_block_quiet(IVec3::new(15, 80, 8), DIRT);
    world.set_block_quiet(edge, SAPLING);
    for seed in 0..24 {
        assert_eq!(apply_bone_meal(&mut world, edge, &mut FarmRng::new(seed)), BoneMealResult::ConsumedNoGrowth);
    }
    assert_eq!(world.get_block(edge), SAPLING);
    assert!(world.chunk(ChunkPos::new(1, 0)).is_none());
}

#[test]
fn sprite_proprio_anexado_sem_mover_flecha() {
    let atlas = generate_atlas();
    let layer_size = (TILE_SIZE * TILE_SIZE * 4) as usize;
    assert_eq!(atlas.len(), ATLAS_LAYERS as usize * layer_size);
    assert_eq!(TILE_BONE_MEAL, TILE_ARROW + 1);
    let start = TILE_BONE_MEAL as usize * layer_size;
    let pixels = &atlas[start..start + layer_size];
    assert!(pixels.chunks_exact(4).any(|p| p[3] == 0));
    assert!(pixels.chunks_exact(4).any(|p| p[3] == 255));
}
