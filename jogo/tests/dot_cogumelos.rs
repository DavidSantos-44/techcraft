use jogo_voxel::{
    block::{is_cross_plant, is_full_cube, is_leaves, shape_boxes, water_breaks_plant, BlockRegistry, BROWN_MUSHROOM, GRASS, RED_MUSHROOM, STONE, STONE_SLAB_BOTTOM, WATER},
    chunk::{ChunkPos, CHUNK_SIZE, WORLD_HEIGHT},
    crafting::{recipes, CraftingGrid},
    farming::{can_plant_small_mushroom, mushroom_has_support, needs_support},
    generation::generate_chunk,
    item::{ItemRegistry, ItemStack, ITEM_BOWL, ITEM_BROWN_MUSHROOM, ITEM_MUSHROOM_STEW, ITEM_PLANKS, ITEM_RED_MUSHROOM, ITEM_SPRUCE_PLANKS, ITEM_STONE},
    math::IVec3,
    save::{world_from_bytes, world_to_bytes},
    survival::{block_drops_with, GameMode, SurvivalState},
    texture::{generate_atlas, ATLAS_LAYERS, TILE_BOWL, TILE_BROWN_MUSHROOM, TILE_MUSHROOM_STEW, TILE_RED_MUSHROOM, TILE_SIZE},
    world::World,
};

const SEED: u64 = 20261212;
const BED: IVec3 = IVec3::new(8, 80, 8);
const TOP: IVec3 = IVec3::new(8, 81, 8);

#[test]
fn tigelas_misturam_tabuas_e_ensopado_sem_forma_exige_ambos_no_classico() {
    let reg = ItemRegistry::new();
    let mut grid = CraftingGrid::new(3, 3);
    for (slot, item) in [(0, ITEM_PLANKS), (2, ITEM_SPRUCE_PLANKS), (4, ITEM_PLANKS)] {
        grid.cells[slot] = Some(ItemStack::new(&reg, item, 1));
    }
    let r = recipes();
    let bowl = grid.craft_once_with_remainders(&r, &reg).unwrap().output;
    assert_eq!((bowl.item, bowl.count), (ITEM_BOWL, 4));
    assert!(grid.cells.iter().all(Option::is_none));
    let mut grid = CraftingGrid::new(2, 2);
    grid.cells[0] = Some(ItemStack::new(&reg, ITEM_BROWN_MUSHROOM, 1));
    grid.cells[1] = Some(ItemStack::new(&reg, ITEM_BOWL, 1));
    grid.cells[3] = Some(ItemStack::new(&reg, ITEM_BROWN_MUSHROOM, 1));
    assert!(grid.preview(&r, &reg).is_none());
    grid.cells[3] = Some(ItemStack::new(&reg, ITEM_RED_MUSHROOM, 1));
    let stew = grid.craft_once_with_remainders(&r, &reg).unwrap();
    assert_eq!((stew.output.item, stew.output.count), (ITEM_MUSHROOM_STEW, 1));
    assert!(grid.cells.iter().all(Option::is_none));
    assert!(stew.overflow.is_empty());
}

#[test]
fn comer_troca_ensopado_por_tigela_na_mesma_vaga_cheia_uma_vez() {
    let reg = ItemRegistry::new();
    let mut p = SurvivalState::new();
    p.inventory.slots.fill(Some(ItemStack::new(&reg, ITEM_STONE, 64)));
    p.inventory.set_selected(4);
    p.inventory.slots[4] = Some(ItemStack::new(&reg, ITEM_MUSHROOM_STEW, 1));
    let before = p.inventory.clone();
    assert!(!p.eat_selected(&reg), "com fome cheia não consome");
    assert_eq!(p.inventory, before);
    p.hunger = 9.0;
    p.saturation = 0.0;
    p.mode = GameMode::Creative;
    assert!(!p.eat_selected(&reg));
    assert_eq!(p.inventory, before);
    p.mode = GameMode::Survival;
    assert!(p.eat_selected(&reg));
    assert_eq!(p.hunger, 15.0);
    assert!((p.saturation - 7.2).abs() < 1e-6);
    assert_eq!(p.inventory.slots[4].unwrap().item, ITEM_BOWL);
    for (i, slot) in p.inventory.slots.iter().enumerate() {
        if i != 4 { assert_eq!(*slot, before.slots[i]); }
    }
    assert!(!p.eat_selected(&reg));
    assert_eq!(p.inventory.count_item(ITEM_BOWL), 1);
    assert_eq!(reg.get(ITEM_MUSHROOM_STEW).unwrap().max_stack, 1);
}

#[test]
fn plantio_exige_sombra_apoio_firme_e_ar() {
    let mut w = World::new(SEED);
    assert!(!can_plant_small_mushroom(&w, TOP));
    w.set_block_quiet(BED, STONE);
    w.relight_positions(&[ChunkPos::new(0, 0)]);
    assert_eq!(w.get_light(TOP).0, 15);
    assert!(!can_plant_small_mushroom(&w, TOP));
    for x in 2..15 {
        for z in 2..15 {
            w.set_block_quiet(IVec3::new(x, 84, z), STONE);
        }
    }
    w.relight_positions(&[ChunkPos::new(0, 0)]);
    assert!(w.get_light(TOP).0 < 13);
    assert!(can_plant_small_mushroom(&w, TOP));
    w.set_block_quiet(TOP, WATER);
    assert!(!can_plant_small_mushroom(&w, TOP));
    w.set_block_quiet(BED, STONE_SLAB_BOTTOM);
    assert!(!mushroom_has_support(&w, TOP));
}

#[test]
fn geracao_deterministica_rara_em_coluna_com_copa_sem_ocupar_outros_biomas() {
    let mut count = [0, 0];
    let mut first = None;
    for cz in -3..=3 {
        for cx in -3..=3 {
            let cp = ChunkPos::new(cx, cz);
            let c = generate_chunk(SEED, cp);
            for z in 0..CHUNK_SIZE {
                for x in 0..CHUNK_SIZE {
                    for y in 1..WORLD_HEIGHT {
                        let id = c.get(x, y, z);
                        if !matches!(id, BROWN_MUSHROOM | RED_MUSHROOM) { continue; }
                        assert_eq!(c.get(x, y - 1, z), GRASS);
                        assert!((1..=6).any(|dy| is_leaves(c.get(x, y + dy, z))));
                        count[usize::from(id == RED_MUSHROOM)] += 1;
                        first.get_or_insert((cp, x, y, z, id));
                    }
                }
            }
        }
    }
    assert!(count.iter().all(|&n| n > 0), "{count:?}");
    assert!(count.iter().sum::<usize>() < 13 * 49, "sem saturar superfície: {count:?}");
    let (q, x, y, z, id) = first.unwrap();
    assert_eq!(generate_chunk(SEED, q).get(x, y, z), id);
}

#[test]
fn cross_drop_contiguo_save_e_atlas_sem_renomear_preexistentes() {
    let mut w = World::new(SEED);
    let reg = ItemRegistry::new();
    let blocks = BlockRegistry::new();
    assert!(usize::from(RED_MUSHROOM.0) < blocks.len());
    assert_ne!(blocks.get(BROWN_MUSHROOM).name, blocks.get(RED_MUSHROOM).name);
    assert_eq!((BROWN_MUSHROOM.0, RED_MUSHROOM.0), (283, 284));
    assert_eq!((ITEM_BROWN_MUSHROOM.0, ITEM_RED_MUSHROOM.0, ITEM_BOWL.0, ITEM_MUSHROOM_STEW.0), (622, 623, 624, 625));
    for (id, item, tile, x) in [
        (BROWN_MUSHROOM, ITEM_BROWN_MUSHROOM, TILE_BROWN_MUSHROOM, 8),
        (RED_MUSHROOM, ITEM_RED_MUSHROOM, TILE_RED_MUSHROOM, 9),
    ] {
        let pos = IVec3::new(x, TOP.y, TOP.z);
        let def = blocks.get(id);
        assert!(is_cross_plant(id) && !is_full_cube(id) && !def.solid);
        assert!(needs_support(id) && water_breaks_plant(id));
        assert!(shape_boxes(id)[0].1[1] < 0.5);
        assert_eq!(reg.get(item).unwrap().places, Some(id));
        assert_eq!(def.face_tile(0), tile);
        assert_eq!(block_drops_with(None, id, def, pos, None, &reg, None, true), vec![ItemStack::new(&reg, item, 1)]);
        w.set_block_quiet(pos, id);
    }
    let w = world_from_bytes(&world_to_bytes(&w)).unwrap();
    assert_eq!(w.get_block(TOP), BROWN_MUSHROOM);
    assert_eq!(w.get_block(IVec3::new(9, TOP.y, TOP.z)), RED_MUSHROOM);
    let atlas = generate_atlas();
    let stride = (TILE_SIZE * TILE_SIZE * 4) as usize;
    assert_eq!(atlas.len(), jogo_voxel::texture::atlas_layers() as usize * stride);
    let tile = |t: u16| &atlas[t as usize * stride..(t as usize + 1) * stride];
    assert_ne!(tile(TILE_RED_MUSHROOM), tile(TILE_BROWN_MUSHROOM));
    assert_ne!(tile(TILE_BOWL), tile(TILE_MUSHROOM_STEW));
}

#[test]
#[ignore="usa somente o JAR Java local fornecido pelo jogador"]
fn mushroom_stew_real_local_recipe_1211(){
    let path=std::path::PathBuf::from(std::env::var_os("TECHCRAFT_TEST_STEW_JAVA").unwrap());
    let data=jogo_voxel::vanilla_data::load_from_path(&path).unwrap();let r=ItemRegistry::new();
    let recipe=data.recipes.iter().find(|recipe|recipe.output==ITEM_MUSHROOM_STEW).unwrap();
    assert!(data.local_recipe_keys(recipe).iter().any(|k|k.ends_with("mushroom_stew")));
    let mut placements=0;
    for a in 0..4{for b in 0..4{for c in 0..4{
        if a==b||a==c||b==c{continue}
        let mut g=CraftingGrid::new(2,2);
        for (slot,id) in [(a,ITEM_BROWN_MUSHROOM),(b,ITEM_RED_MUSHROOM),(c,ITEM_BOWL)]{
            g.cells[slot]=Some(ItemStack::new(&r,id,1));
        }
        assert_eq!(g.craft_once(&data.recipes,&r).unwrap(),ItemStack::new(&r,ITEM_MUSHROOM_STEW,1));placements+=1;
    }}}
    assert_eq!(placements,24);println!("MUSHROOM_STEW_REAL_RECIPE_OK placements=24");
}
