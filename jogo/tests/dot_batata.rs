use jogo_voxel::{
    block::{crop_block, crop_stage, is_cross_plant, is_full_cube, water_breaks_plant, AIR, BlockRegistry, DIRT, FARMLAND, POTATO_0, POTATO_LAST, STONE},
    chunk::{ChunkPos, WORLD_HEIGHT},
    farming::{apply_bone_meal, needs_support, plant_crop, random_tick, BoneMealResult, FarmRng},
    furnace::{own_smelt_recipe, FurnaceState},
    item::{ItemRegistry, ItemStack, ITEM_BAKED_POTATO, ITEM_COAL, ITEM_POTATO},
    math::{IVec3, Vec3},
    mobs::{Mob, MobKind},
    save::{world_from_bytes, world_to_bytes},
    survival::{block_drops_with, SurvivalState},
    texture::{generate_atlas, ATLAS_LAYERS, TILE_BAKED_POTATO, TILE_POTATO_CROP_0, TILE_POTATO_ITEM, TILE_SIZE},
    world::World,
};

const SEED: u64 = 47;
const LAND: IVec3 = IVec3::new(8, 80, 8);
const CROP: IVec3 = IVec3::new(8, 81, 8);

#[test]
fn planta_so_em_terra_arada_livre_e_no_mundo() {
    let mut w = World::new(SEED);
    assert!(!plant_crop(&mut w, CROP, ITEM_POTATO));
    w.set_block_quiet(LAND, DIRT);
    assert!(!plant_crop(&mut w, CROP, ITEM_POTATO));
    w.set_block_quiet(LAND, FARMLAND);
    w.set_block_quiet(CROP, STONE);
    assert!(!plant_crop(&mut w, CROP, ITEM_POTATO));
    assert_eq!(w.get_block(CROP), STONE);
    w.set_block_quiet(CROP, AIR);
    assert!(plant_crop(&mut w, CROP, ITEM_POTATO));
    assert_eq!(w.get_block(CROP), POTATO_0);
    w.set_block_quiet(IVec3::new(8, WORLD_HEIGHT - 1, 8), FARMLAND);
    assert!(!plant_crop(&mut w, IVec3::new(8, WORLD_HEIGHT, 8), ITEM_POTATO));
}

#[test]
fn amadurece_com_luz_e_adubo_colhe_e_replanta() {
    let reg = ItemRegistry::new();
    let blocks = BlockRegistry::new();
    let mut w = World::new(SEED);
    w.set_block_quiet(LAND, FARMLAND);
    assert!(plant_crop(&mut w, CROP, ITEM_POTATO));
    let unripe = block_drops_with(None, POTATO_0, blocks.get(POTATO_0), CROP, None, &reg, None, true);
    assert_eq!((unripe[0].item, unripe[0].count), (ITEM_POTATO, 1));
    w.relight_positions(&[ChunkPos::new(0, 0)]);
    // O random tick também pode secar terra sem planta; aqui a planta
    // protege o apoio ao longo da maturação.
    let mut random = FarmRng::new(SEED);
    for _ in 0..8 {
        random_tick(&mut w, CROP, 50_000, &mut random);
    }
    assert_eq!(w.get_block(CROP), POTATO_LAST);
    let grown = block_drops_with(None, POTATO_LAST, blocks.get(POTATO_LAST), CROP, None, &reg, None, true);
    assert_eq!(grown[0].item, ITEM_POTATO);
    assert!((1..=4).contains(&grown[0].count));
    w.set_block_quiet(CROP, AIR);
    assert!(plant_crop(&mut w, CROP, grown[0].item));
    for _ in 0..3 {
        apply_bone_meal(&mut w, CROP, &mut random);
    }
    assert_eq!(w.get_block(CROP), POTATO_LAST);
    assert_eq!(apply_bone_meal(&mut w, CROP, &mut random), BoneMealResult::Invalid);
}

#[test]
fn zumbi_raro_apenas_na_morte_causada_pelo_jogador() {
    let reg = ItemRegistry::new();
    let pos = Vec3::new(8.5, 81.0, 8.5);
    let mut seeds = 0;
    for seed in 0..4096 {
        let mut z = Mob::new(MobKind::Zombie, pos, seed);
        let (natural, _) = z.death_loot_with(None, &reg, false);
        assert!(!natural.iter().any(|i| i.item == ITEM_POTATO));
        let mut z = Mob::new(MobKind::Zombie, pos, seed);
        let (slain, _) = z.death_loot_with(None, &reg, true);
        let tubers: u32 = slain.iter().filter(|i| i.item == ITEM_POTATO).map(|i| i.count as u32).sum();
        assert!(tubers <= 1);
        seeds += tubers;
    }
    assert!((1..100).contains(&seeds));
}

#[test]
fn forno_e_consumo_normais_sem_caminho_especial() {
    let reg = ItemRegistry::new();
    assert_eq!(own_smelt_recipe(ITEM_POTATO).unwrap().output, ITEM_BAKED_POTATO);
    let mut f = FurnaceState::new();
    f.input = Some(ItemStack::new(&reg, ITEM_POTATO, 2));
    f.fuel = Some(ItemStack::new(&reg, ITEM_COAL, 1));
    assert_eq!(f.tick(25.0, &reg), 2);
    assert_eq!((f.output.unwrap().item, f.output.unwrap().count), (ITEM_BAKED_POTATO, 2));
    for (item, food, sat) in [(ITEM_POTATO, 1.0, 0.6), (ITEM_BAKED_POTATO, 5.0, 6.0)] {
        let mut p = SurvivalState::new();
        p.hunger = 8.0;
        p.saturation = 0.0;
        p.inventory.slots[0] = Some(ItemStack::new(&reg, item, 2));
        assert!(p.eat_selected(&reg));
        assert!((p.hunger - (8.0 + food)).abs() < 1e-6);
        assert!((p.saturation - sat).abs() < 1e-6);
        assert_eq!(p.inventory.count_item(item), 1);
    }
}

#[test]
fn save_e_atlas_preservam_ids_e_estagios_distintos() {
    assert_eq!((ITEM_POTATO.0, ITEM_BAKED_POTATO.0), (620, 621));
    assert_eq!((POTATO_0.0, POTATO_LAST.0), (279, 282));
    let reg = BlockRegistry::new();
    assert!(usize::from(POTATO_LAST.0) < reg.len());
    assert_ne!(reg.get(POTATO_LAST).name, reg.get(AIR).name);
    let mut w = World::new(SEED);
    for stage in 0..4 {
        let pos = IVec3::new(8 + i32::from(stage), 81, 8);
        let b = crop_block(POTATO_0, stage);
        assert_eq!(crop_stage(b), Some((POTATO_0, stage)));
        assert!(is_cross_plant(b) && needs_support(b) && water_breaks_plant(b) && !is_full_cube(b));
        assert!(!reg.get(b).solid);
        assert_eq!(reg.get(b).face_tile(0), TILE_POTATO_CROP_0 + u16::from(stage));
        w.set_block_quiet(pos, b);
    }
    let loaded = world_from_bytes(&world_to_bytes(&w)).unwrap();
    for stage in 0..4 {
        assert_eq!(loaded.get_block(IVec3::new(8 + i32::from(stage), 81, 8)), crop_block(POTATO_0, stage));
    }
    let atlas = generate_atlas();
    let bytes = (TILE_SIZE * TILE_SIZE * 4) as usize;
    assert_eq!(atlas.len(), ATLAS_LAYERS as usize * bytes);
    let tile = |id: u16| &atlas[id as usize * bytes..(id as usize + 1) * bytes];
    assert_ne!(tile(TILE_POTATO_CROP_0), tile(TILE_POTATO_CROP_0 + 3));
    assert_ne!(tile(TILE_POTATO_ITEM), tile(TILE_BAKED_POTATO));
}

#[test]
fn loot_local_mapeia_batata_e_substitui_o_pool_fallback() {
    let dir = std::env::temp_dir().join(format!("techcraft-teste-batata-{}", std::process::id()));
    let entities = dir.join("data/minecraft/loot_table/entities");
    std::fs::create_dir_all(&entities).unwrap();
    std::fs::write(entities.join("zombie.json"), r#"{
        "pools":[{"rolls":1,"conditions":[{"condition":"minecraft:killed_by_player"}],
                  "entries":[{"type":"minecraft:item","name":"minecraft:potato"}]}]
    }"#).unwrap();
    let data = jogo_voxel::vanilla_data::load_from_path(&dir).unwrap();
    assert!(data.mob_loot(MobKind::Zombie).is_some());
    let reg = ItemRegistry::new();
    for seed in 0..128 {
        let mut mob = Mob::new(MobKind::Zombie, Vec3::ZERO, seed);
        let (loot, _) = mob.death_loot_with(Some(&data), &reg, true);
        assert_eq!(loot, vec![ItemStack::new(&reg, ITEM_POTATO, 1)]);
        assert!(mob.death_loot_with(Some(&data), &reg, false).0.is_empty());
    }
    std::fs::remove_dir_all(dir).unwrap();
}
