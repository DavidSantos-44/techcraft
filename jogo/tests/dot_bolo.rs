use jogo_voxel::{
    block::{cake_bites, cake_block, shape_boxes, AIR, CAKE, STONE},
    building::needs_floor_support,
    cake::{self, HUNGER_PER_SLICE, SATURATION_PER_SLICE, SLICES},
    chunk::{Chunk, ChunkPos},
    crafting::{recipes, CraftingGrid},
    item::{
        Inventory, ItemRegistry, ItemStack, ITEM_BUCKET, ITEM_CAKE, ITEM_EGG, ITEM_MILK_BUCKET,
        ITEM_STONE, ITEM_SUGAR, ITEM_WHEAT,
    },
    math::IVec3,
    meshing::mesh_chunk_with_models,
    save::{game_from_bytes, world_to_bytes},
    survival::{block_drops_with, SurvivalState, MAX_HUNGER},
    texture::{generate_atlas, TILE_CAKE_INNER, TILE_CAKE_TOP, TILE_SIZE, VARIANT_BASE},
    world::World,
};

const TOP: IVec3 = IVec3::new(7, 51, 7);
const BASE: IVec3 = IVec3::new(7, 50, 7);

fn ingredients(registry: &ItemRegistry) -> CraftingGrid {
    let recipe = [
        ITEM_MILK_BUCKET,
        ITEM_MILK_BUCKET,
        ITEM_MILK_BUCKET,
        ITEM_SUGAR,
        ITEM_EGG,
        ITEM_SUGAR,
        ITEM_WHEAT,
        ITEM_WHEAT,
        ITEM_WHEAT,
    ];
    let mut grid = CraftingGrid::new(3, 3);
    grid.cells = recipe
        .into_iter()
        .map(|id| Some(ItemStack::new(registry, id, 1)))
        .collect();
    grid
}

#[test]
fn receita_correta_retorna_tres_baldes_mesmo_com_inventario_cheio() {
    let registry = ItemRegistry::new();
    let mut grid = ingredients(&registry);
    let mut inventory = Inventory::new();
    inventory
        .slots
        .fill(Some(ItemStack::new(&registry, ITEM_STONE, 64)));
    let known = recipes();
    assert_eq!(grid.preview(&known, &registry).unwrap().item, ITEM_CAKE);
    assert_eq!(
        inventory.room_for(&ItemStack::new(&registry, ITEM_CAKE, 1), &registry),
        0
    );
    // Simula o resultado no cursor: não exige vaga no inventário para os restos.
    let cursor = grid.craft_once_with_remainders(&known, &registry).unwrap();
    assert_eq!((cursor.output.item, cursor.output.count), (ITEM_CAKE, 1));
    assert!(cursor.overflow.is_empty());
    assert!(grid.craft_once_with_remainders(&known, &registry).is_none());
    let leftovers = grid.take_all();
    assert_eq!(leftovers.len(), 3);
    let returned = leftovers
        .into_iter()
        .filter_map(|stack| inventory.add(stack, &registry))
        .collect::<Vec<_>>();
    assert_eq!(returned.iter().map(|s| u32::from(s.count)).sum::<u32>(), 3);
    assert!(returned.iter().all(|s| s.item == ITEM_BUCKET));
    assert!(grid.take_all().is_empty());
    assert_eq!(inventory.count_item(ITEM_BUCKET), 0);
    let def = registry.get(ITEM_CAKE).unwrap();
    assert_eq!(def.places, Some(CAKE));
    assert_eq!(def.max_stack, 1);
    assert!(def.food.is_none());
}

#[test]
fn receita_errada_nao_altera_e_overflow_nao_some() {
    let registry = ItemRegistry::new();
    let known = recipes();
    let mut grid = ingredients(&registry);
    grid.cells.swap(3, 4);
    let old = grid.clone();
    assert!(grid.craft_once_with_remainders(&known, &registry).is_none());
    assert_eq!(grid, old);
    grid = ingredients(&registry);
    grid.cells[4].as_mut().unwrap().count = 0;
    let old = grid.clone();
    assert!(grid.craft_once_with_remainders(&known, &registry).is_none());
    assert_eq!(grid, old);
    // Caso limítrofe genérico: ingrediente com recipiente cuja pilha
    // ainda ocupa a célula. Balde de leite normal nunca empilha.
    grid = ingredients(&registry);
    grid.cells[0].as_mut().unwrap().count = 2;
    let old = grid.clone();
    assert!(grid.craft_once(&known, &registry).is_none());
    assert_eq!(grid, old);
    let made = grid.craft_once_with_remainders(&known, &registry).unwrap();
    assert_eq!(made.overflow, [ItemStack::new(&registry, ITEM_BUCKET, 1)]);
    assert_eq!(
        grid.cells[0],
        Some(ItemStack::new(&registry, ITEM_MILK_BUCKET, 1))
    );
    assert_eq!(
        grid.cells[1],
        Some(ItemStack::new(&registry, ITEM_BUCKET, 1))
    );
    assert_eq!(
        grid.cells[2],
        Some(ItemStack::new(&registry, ITEM_BUCKET, 1))
    );
}

#[test]
fn sete_fatias_salvam_progresso_e_bolo_nao_vira_drop() {
    let mut world = World::new(32);
    let mut player = SurvivalState::new();
    assert!(!cake::place(&mut world, TOP));
    world.set_block_quiet(BASE, STONE);
    assert!(cake::place(&mut world, TOP));
    assert!(!cake::place(&mut world, TOP));
    assert_eq!(world.get_block(TOP), CAKE);
    assert!(!cake::eat(&mut world, &mut player, TOP)); // cheio
    assert_eq!(cake_bites(world.get_block(TOP)), Some(0));
    let registry = ItemRegistry::new();
    let mut silk = ItemStack::new(&registry, jogo_voxel::item::ITEM_DIAMOND_PICKAXE, 1);
    silk.enchants
        .set(jogo_voxel::enchant::Enchantment::SilkTouch, 1);
    for bites in 0..SLICES {
        let id = world.get_block(TOP);
        assert_eq!(cake_bites(id), Some(bites));
        assert!(needs_floor_support(id));
        assert!(block_drops_with(
            None,
            id,
            world.registry.get(id),
            TOP,
            None,
            &registry,
            None,
            false
        )
        .is_empty());
        assert!(jogo_voxel::survival::block_drop_id(
            id,
            world.registry.get(id),
            TOP,
            Some(silk),
            &registry
        )
        .is_none());
        player.hunger = 7.0;
        player.saturation = 2.0;
        assert!(cake::eat(&mut world, &mut player, TOP));
        assert_eq!(player.hunger, 7.0 + HUNGER_PER_SLICE);
        assert!((player.saturation - 2.0 - SATURATION_PER_SLICE).abs() <= 1e-6);
        let bytes = world_to_bytes(&world);
        world = game_from_bytes(&bytes).unwrap().world;
    }
    assert_eq!(world.get_block(TOP), AIR);
    player.hunger = 7.0;
    assert!(!cake::eat(&mut world, &mut player, TOP));
    assert_eq!(player.hunger, 7.0);
    assert!(cake::place(&mut world, TOP));
    player.hunger = MAX_HUNGER - 1.0;
    player.saturation = MAX_HUNGER - 0.1;
    assert!(cake::eat(&mut world, &mut player, TOP));
    assert_eq!((player.hunger, player.saturation), (MAX_HUNGER, MAX_HUNGER));
}

#[test]
fn cada_fatia_encurta_malha_e_interior_tem_tile_proprio() {
    let registry = jogo_voxel::block::BlockRegistry::new();
    let mut previous = 0.0;
    for n in 0..SLICES {
        let id = cake_block(n).unwrap();
        let boxes = shape_boxes(id);
        let (lo, hi) = boxes[0];
        assert_eq!(boxes.len(), 1);
        assert!(lo[0] > previous && lo[0] < hi[0]);
        assert_eq!(hi[1], 0.5);
        previous = lo[0];
        let mut chunk = Chunk::new(ChunkPos::new(0, 0));
        chunk.set(7, 51, 7, id);
        let mesh = mesh_chunk_with_models(&chunk, &registry, |_| AIR, |_| (15, 0), None);
        let low_x = mesh
            .vertices
            .iter()
            .map(|v| v.position[0])
            .fold(f32::INFINITY, f32::min);
        assert_eq!(low_x, 7.0 + lo[0]);
        assert!(mesh
            .vertices
            .iter()
            .any(|v| v.tile == u32::from(TILE_CAKE_TOP)));
        assert_eq!(
            mesh.vertices
                .iter()
                .filter(|v| v.tile == u32::from(TILE_CAKE_INNER))
                .count(),
            if n == 0 { 0 } else { 4 }
        );
    }
    let atlas = generate_atlas();
    let bytes = (TILE_SIZE * TILE_SIZE * 4) as usize;
    let layer = |t: u16| &atlas[t as usize * bytes..(t as usize + 1) * bytes];
    assert_ne!(layer(TILE_CAKE_INNER), layer(TILE_CAKE_TOP));
    assert!(jogo_voxel::shaders::world_shader().contains(&format!("let layer = {VARIANT_BASE}u")));
}
