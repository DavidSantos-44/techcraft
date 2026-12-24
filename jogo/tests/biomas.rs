//! Biomas/clima/estruturas: determinismo e transição sem costura,
//! vegetação por bioma, clima (chuva/tempestade/neve e efeitos),
//! templo do deserto + navio naufragado (saque uma vez, armadilha
//! contida) e save v13 com migração v12.

use std::collections::{HashMap, HashSet};

use jogo_voxel::biome::{biome_at, biome_from, climate_at, vegetation_tint, Biome};
use jogo_voxel::block::{
    BlockId, BlockRegistry, ACACIA_LEAVES, ACACIA_LOG, AIR, BEDROCK, CACTUS, CAULDRON,
    CAULDRON_WATER, CHEST, DARK_OAK_LOG, DARK_OAK_LEAVES, DEAD_BUSH, FLOWER, GRASS, ICE, JUNGLE_LEAVES, JUNGLE_LOG, LEAVES,
    LOG, PRESSURE_PLATE, SAND, SANDSTONE, SNOW_LAYER, SPRUCE_LEAVES, SPRUCE_LOG, TALL_GRASS,
    TNT, WATER,
};
use jogo_voxel::chunk::{ChunkPos, CHUNK_SIZE, WORLD_HEIGHT};
use jogo_voxel::crafting::{find_recipe, recipes};
use jogo_voxel::dimension::Dimension;
use jogo_voxel::fluid::{empty_bucket, fill_bucket};
use jogo_voxel::generation::{find_spawn, generate_chunk, terrain_height, SEA_LEVEL};
use jogo_voxel::item::{
    ItemRegistry, ItemStack, ITEM_BUCKET, ITEM_CAULDRON, ITEM_GUNPOWDER, ITEM_SAND,
    ITEM_SANDSTONE, ITEM_SNOWBALL, ITEM_SNOW_BLOCK, ITEM_SPRUCE_LOG, ITEM_SPRUCE_PLANKS,
    ITEM_STONE, ITEM_TNT, ITEM_WATER_BUCKET,
};
use jogo_voxel::math::IVec3;
use jogo_voxel::meshing::{mesh_chunk_tinted, mesh_snapshot, ChunkSnapshot};
use jogo_voxel::mobs::{update_mobs_weather, Mob, MobKind};
use jogo_voxel::save::{
    game_from_bytes, game_to_bytes_dimensions_weather, PlayerSave, SaveExtras, SAVE_VERSION,
};
use jogo_voxel::structures::{
    activate_structures_with_chest_events, chest_loot, explode, nearest_structure,
    structure_center, structure_plan, chest_loot_role, ChestRole, StructureKind, StructureState,
};
use jogo_voxel::survival::SurvivalState;
use jogo_voxel::texture::{generate_atlas, ATLAS_LAYERS, TILE_SIZE};
use jogo_voxel::weather::{
    precipitation_at, rain_fill_cauldron, Precipitation, Weather, WeatherKind,
};
use jogo_voxel::world::World;

const SEED: u64 = 20261212;

#[test]
fn registros_bioma_ids_append_only_e_receitas() {
    let blocks = BlockRegistry::new();
    // IDs novos são faixa nova (196..216), sem reutilizar número velho.
    let names: Vec<&str> = (196..216).map(|id| blocks.get(BlockId(id)).name).collect();
    assert_eq!(names[0], "bloco de neve");
    assert_eq!(names[3], "cacto");
    assert_eq!(names[11], "arenito");
    assert_eq!(names[12], "tnt");
    assert_eq!(names[19], "flor");
    // TILE_COUNT cobre terreno e variantes; alguns blocos (ex.: laje
    // lisa e defumador) apontam a camadas anexadas ao atlas completo.
    let atlas = generate_atlas();
    let stride = (TILE_SIZE * TILE_SIZE * 4) as usize;
    assert_eq!(atlas.len(), jogo_voxel::texture::atlas_layers() as usize * stride);
    for id in 0..blocks.len() {
        let def = blocks.get(BlockId(u16::try_from(id).unwrap()));
        for &tile in &def.tiles {
            let begin = tile as usize * stride;
            assert!(atlas.get(begin..begin + stride).is_some(),
                "bloco {id} ({}) aponta para camada {tile} fora do atlas", def.name);
        }
    }
    let items = ItemRegistry::new();
    let mut seen = HashSet::new();
    for id in items.ids() {
        assert!(seen.insert(id), "item duplicado {id:?}");
    }
    assert_eq!(
        items.get(ITEM_CAULDRON).unwrap().places,
        Some(CAULDRON),
        "places explícito, sem colisão bloco/item"
    );
    assert_eq!(items.max_stack(jogo_voxel::item::ITEM_SNOWBALL), 16);

    let all = recipes();
    let craft = |grid: &[Option<jogo_voxel::item::ItemId>], w: usize, h: usize| {
        find_recipe(&all, grid, w, h).map(|r| (r.output, r.output_count))
    };
    let sand = Some(ITEM_SAND);
    assert_eq!(
        craft(&[sand, sand, sand, sand], 2, 2),
        Some((ITEM_SANDSTONE, 1)),
        "arenito 2x2 de areia"
    );
    let ball = Some(ITEM_SNOWBALL);
    assert_eq!(
        craft(&[ball, ball, ball, ball], 2, 2),
        Some((ITEM_SNOW_BLOCK, 1)),
        "bloco de neve 2x2 de bolas"
    );
    assert_eq!(
        craft(&[Some(ITEM_SPRUCE_LOG), None, None, None], 2, 2),
        Some((ITEM_SPRUCE_PLANKS, 4)),
        "tronco de pinheiro vira tábua de pinheiro"
    );
    // A grade do chamador informa todas as células; a versão otimizada
    // do matcher rejeita tamanhos incompatíveis, sem inferir slots.
    assert_eq!(craft(&[Some(ITEM_SPRUCE_LOG)],2,2),None);
    let (g, st) = (Some(ITEM_GUNPOWDER), Some(ITEM_STONE));
    assert_eq!(
        craft(
            &[g, sand, g, sand, g, sand, g, sand, g],
            3,
            3
        ),
        Some((ITEM_TNT, 1)),
        "TNT pólvora/areia alternadas"
    );
    assert_eq!(
        craft(&[st, st, None, None], 2, 2),
        Some((jogo_voxel::item::ITEM_PRESSURE_PLATE, 1)),
        "placa de pressão de 2 pedras"
    );
    let iron = Some(jogo_voxel::item::ITEM_IRON_INGOT);
    assert_eq!(
        craft(
            &[iron, None, iron, iron, None, iron, iron, iron, iron],
            3,
            3
        ),
        Some((ITEM_CAULDRON, 1)),
        "caldeirão em U de ferro"
    );
}

#[test]
fn bioma_deterministico_todos_existem_e_spawn_seguro() {
    // Mesma seed+posição = mesmo bioma/clima, sempre.
    for (x, z) in [(0, 0), (100, -50), (-777, 1234), (8, 8)] {
        assert_eq!(biome_at(SEED, x, z), biome_at(SEED, x, z));
        assert_eq!(climate_at(SEED, x, z), climate_at(SEED, x, z));
    }
    // Spawn seguro da geografia: terra firme fora de rio/lago/mar.
    let (sx, sz) = jogo_voxel::geography::find_spawn(SEED);
    assert!(terrain_height(SEED, sx, sz) > SEA_LEVEL + 1);
    assert!(jogo_voxel::geography::water_body_at(SEED, sx, sz).is_none());
    // Todos os biomas aparecem numa área grande da seed padrão.
    let mut found = HashSet::new();
    for z in (-1600..1600).step_by(8) {
        for x in (-1600..1600).step_by(8) {
            found.insert(biome_at(SEED, x, z));
        }
    }
    for biome in [
        Biome::Plains,
        Biome::Forest,
        Biome::Desert,
        Biome::SnowyTaiga,
        Biome::Jungle,
        Biome::Savanna,
        Biome::Ocean,
        Biome::DeepOcean,
        Biome::Beach,
    ] {
        assert!(found.contains(&biome), "bioma ausente: {biome:?}");
    }
    // Oceano profundo é fundo de verdade; praia encosta no nível do mar.
    let mut deep = 0;
    for z in (-1600..1600).step_by(8) {
        for x in (-1600..1600).step_by(8) {
            match biome_at(SEED, x, z) {
                Biome::DeepOcean => {
                    deep += 1;
                    assert!(terrain_height(SEED, x, z) <= SEA_LEVEL - 18);
                }
                Biome::Beach => {
                    let h = terrain_height(SEED, x, z);
                    assert!((SEA_LEVEL..=SEA_LEVEL + 1).contains(&h));
                }
                Biome::Ocean => assert!(terrain_height(SEED, x, z) < SEA_LEVEL),
                _ => {}
            }
        }
    }
    assert!(deep > 0);
}

#[test]
fn transicao_suave_sem_costura_de_chunk() {
    // Clima muda aos poucos: vizinhos a 16 blocos diferem pouco.
    for x in (-800..800).step_by(37) {
        let a = climate_at(SEED, x, 123);
        let b = climate_at(SEED, x + 16, 123);
        assert!((a.temperature - b.temperature).abs() < 0.12);
        assert!((a.humidity - b.humidity).abs() < 0.12);
    }
    // Tint contínuo: sem degrau brusco de cor na fronteira.
    let t0 = vegetation_tint(climate_at(SEED, 0, 0));
    let t1 = vegetation_tint(climate_at(SEED, 16, 0));
    for i in 0..3 {
        assert!((t0[i] - t1[i]).abs() < 0.15);
    }
    // Chunk gerado duas vezes é idêntico e a copa/planta da borda não
    // depende da ordem: gerar o vizinho não muda este chunk.
    let a = generate_chunk(SEED, ChunkPos::new(3, -2));
    let _neighbor = generate_chunk(SEED, ChunkPos::new(4, -2));
    let b = generate_chunk(SEED, ChunkPos::new(3, -2));
    assert_eq!(a.blocks(), b.blocks());
    // Meshing tingido síncrono = snapshot tingido (thread de trabalho).
    let mut world = World::new(SEED);
    let (sx, sz) = find_spawn(SEED);
    let spawn_chunk = ChunkPos::from_world(sx, sz);
    world.generate_area(spawn_chunk, 1);
    let chunk = world.chunk(spawn_chunk).unwrap();
    let sync = mesh_chunk_tinted(
        chunk,
        &world.registry,
        |p| world.get_block(p),
        |p| world.get_light(p),
        SEED,
    );
    let snapshot = ChunkSnapshot::capture_tinted(
        chunk,
        |p| world.get_block(p),
        |p| world.get_light(p),
        Some(SEED),
    );
    assert_eq!(mesh_snapshot(&snapshot, &world.registry), sync);
    // E o tint realmente muda a cor de alguma face de grama/folha.
    assert!(sync
        .vertices
        .iter()
        .any(|v| (v.color[0] - v.color[1]).abs() > 0.01));
}

/// Procura uma coluna do bioma pedido varrendo o mapa (determinístico).
/// Passo 16: bioma é região de centenas de blocos, e passo 4 fazia a
/// varredura custar minutos com a selva restrita ao núcleo
/// quente+úmido (2026-12-12).
fn find_biome(biome: Biome) -> (i32, i32) {
    for z in (-2400..2400).step_by(16) {
        for x in (-2400..2400).step_by(16) {
            if biome_at(SEED, x, z) == biome {
                return (x, z);
            }
        }
    }
    panic!("bioma não encontrado: {biome:?}");
}

/// Conta blocos de um tipo gerando os chunks ao redor de um ponto.
fn count_near(center: (i32, i32), radius_chunks: i32, wanted: &[BlockId]) -> usize {
    let (cx, cz) = (center.0.div_euclid(16), center.1.div_euclid(16));
    let mut total = 0;
    for dz in -radius_chunks..=radius_chunks {
        for dx in -radius_chunks..=radius_chunks {
            let chunk = generate_chunk(SEED, ChunkPos::new(cx + dx, cz + dz));
            total += chunk.blocks().iter().filter(|b| wanted.contains(b)).count();
        }
    }
    total
}

#[test]
fn vegetacao_e_superficie_por_bioma() {
    // Deserto: areia/arenito, cacto e arbusto seco, sem árvore comum.
    let desert = find_biome(Biome::Desert);
    assert!(count_near(desert, 3, &[SAND]) > 200);
    assert!(count_near(desert, 4, &[CACTUS]) > 0, "cacto no deserto");
    assert!(count_near(desert, 4, &[DEAD_BUSH]) > 0, "arbusto seco");
    assert!(count_near(desert, 2, &[SANDSTONE]) > 0, "arenito sob a areia");
    // Taiga nevada: pinheiro + camada de neve (+ gelo na água perto).
    let taiga = find_biome(Biome::SnowyTaiga);
    assert!(count_near(taiga, 3, &[SPRUCE_LOG]) > 0, "pinheiro na taiga");
    assert!(count_near(taiga, 3, &[SPRUCE_LEAVES]) > 0);
    assert!(count_near(taiga, 3, &[SNOW_LAYER]) > 50, "neve no chão");
    // Selva: tronco/folhas próprios e grama alta.
    let jungle = find_biome(Biome::Jungle);
    assert!(count_near(jungle, 3, &[JUNGLE_LOG]) > 0, "árvore de selva");
    assert!(count_near(jungle, 3, &[JUNGLE_LEAVES]) > 0);
    assert!(count_near(jungle, 2, &[TALL_GRASS]) > 0);
    // Savana: acácia.
    let savanna = find_biome(Biome::Savanna);
    assert!(count_near(savanna, 4, &[ACACIA_LOG]) > 0, "acácia na savana");
    assert!(count_near(savanna, 4, &[ACACIA_LEAVES]) > 0);
    // Planície/floresta: carvalho, grama alta e flor.
    let plains = find_biome(Biome::Plains);
    assert!(count_near(plains, 3, &[GRASS]) > 100);
    assert!(count_near(plains, 4, &[FLOWER]) + count_near(plains, 4, &[TALL_GRASS]) > 0);
    let forest = find_biome(Biome::Forest);
    assert!(count_near(forest, 3, &[LOG]) > 0);
    assert!(count_near(forest, 3, &[LEAVES]) > 0);
    // Oceano: água sobre o fundo, sem árvore.
    let ocean = find_biome(Biome::DeepOcean);
    assert!(count_near(ocean, 1, &[WATER]) > 100);
    // Gelo existe em algum lugar frio com água (varredura ampla).
    let mut ice = 0;
    for rz in -20..20 {
        for rx in -20..20 {
            let chunk = generate_chunk(SEED, ChunkPos::new(rx * 7, rz * 7));
            ice += chunk.blocks().iter().filter(|b| **b == ICE).count();
        }
    }
    assert!(ice > 0, "gelo em água de bioma frio");
    // Classificação pura: altura manda no oceano/praia.
    let hot_dry = jogo_voxel::biome::Climate {
        temperature: 0.9,
        humidity: 0.1,
        continentalness: 0.9,
        erosion: 0.5,
        weirdness: 0.0,
    };
    assert_eq!(biome_from(hot_dry, SEA_LEVEL - 20), Biome::DeepOcean);
    assert_eq!(biome_from(hot_dry, SEA_LEVEL + 5), Biome::Desert);
}

#[test]
fn clima_ciclo_deterministico_e_precipitacao_por_bioma() {
    // Mesma seed + mesma sequência de ticks = mesmo clima.
    let run = || {
        let mut weather = Weather::new(SEED);
        let mut kinds = Vec::new();
        for _ in 0..4000 {
            let events = weather.tick(1.0);
            if events.changed {
                kinds.push(weather.kind);
            }
        }
        (kinds, weather.kind, weather.remaining)
    };
    assert_eq!(run(), run());
    // Em ~1h de jogo chove e volta a abrir (não fica preso).
    let (kinds, _, _) = run();
    assert!(kinds.contains(&WeatherKind::Rain) || kinds.contains(&WeatherKind::Thunder));
    assert!(kinds.contains(&WeatherKind::Clear));
    // Precipitação por bioma: deserto seco, taiga neve, resto chuva.
    assert_eq!(
        precipitation_at(WeatherKind::Rain, Biome::Desert),
        Precipitation::None
    );
    assert_eq!(
        precipitation_at(WeatherKind::Thunder, Biome::SnowyTaiga),
        Precipitation::Snow
    );
    assert_eq!(
        precipitation_at(WeatherKind::Rain, Biome::Plains),
        Precipitation::Rain
    );
    assert_eq!(
        precipitation_at(WeatherKind::Clear, Biome::Plains),
        Precipitation::None
    );
    // Intensidade sobe suave e o céu escurece mais na tempestade.
    let mut weather = Weather::from_save(WeatherKind::Thunder, 100.0, 42);
    weather.intensity = 0.0;
    weather.tick(1.0);
    assert!(weather.intensity > 0.0 && weather.intensity < 0.5, "sem corte seco");
    for _ in 0..30 {
        weather.tick(1.0);
    }
    assert!(weather.darkness() > 0.5);
    // Raio acontece na tempestade (clarão visual).
    let mut weather = Weather::from_save(WeatherKind::Thunder, 600.0, 7);
    let mut lightning = 0;
    for _ in 0..1200 {
        if weather.tick(0.5).lightning {
            lightning += 1;
        }
    }
    assert!(lightning > 0, "tempestade tem raio");
    assert!(weather.flash >= 0.0 && weather.flash <= 1.0);
}

#[test]
fn chuva_apaga_fogo_encha_caldeirao_e_hostil_nao_queima() {
    let items = ItemRegistry::new();
    // Fogo no jogador apaga na chuva exposta.
    let mut survival = SurvivalState::new();
    survival.fire_timer = 10.0;
    survival.tick_environment_rain(0.1, false, false, false, true, false, &items);
    assert_eq!(survival.fire_timer, 0.0);
    // Sem chuva, continua queimando.
    survival.fire_timer = 10.0;
    survival.tick_environment_rain(0.1, false, false, false, false, false, &items);
    assert!(survival.fire_timer > 9.0);
    // Cacto espeta.
    let health = survival.health;
    for _ in 0..4 {
        survival.tick_environment_rain(0.5, false, false, false, false, true, &items);
    }
    assert!(survival.health < health);

    // Caldeirão: chuva enche exposto; coberto não; balde tira e põe.
    let mut world = World::new(SEED);
    world.generate_area(ChunkPos::new(0, 0), 1);
    let ground = world.surface_height(8, 8);
    let pos = IVec3::new(8, ground + 1, 8);
    for y in (ground + 1)..=(ground + 12) {
        world.set_block(IVec3::new(8, y, 8), AIR);
    }
    world.set_block(pos, CAULDRON);
    for level in 1..=3 {
        assert!(rain_fill_cauldron(&mut world, pos, true));
        assert_eq!(jogo_voxel::block::cauldron_level(world.get_block(pos)), Some(level));
    }
    assert!(!rain_fill_cauldron(&mut world, pos, true));
    assert_eq!(fill_bucket(&mut world, pos), Some(ITEM_WATER_BUCKET));
    assert_eq!(world.get_block(pos), CAULDRON);
    assert_eq!(
        empty_bucket(&mut world, pos, ITEM_WATER_BUCKET),
        Some(ITEM_BUCKET)
    );
    assert_eq!(world.get_block(pos), CAULDRON_WATER);
    // Coberto por bloco opaco, a chuva não enche.
    world.set_block(pos, CAULDRON);
    world.set_block(IVec3::new(8, ground + 3, 8), jogo_voxel::block::STONE);
    assert!(!rain_fill_cauldron(&mut world, pos, true));
    assert_eq!(world.get_block(pos), CAULDRON);

    // Zumbi de dia: queima sem chuva, não queima chovendo (planície).
    let zombie_health = |raining: bool| {
        let mut world = World::new(SEED);
        world.generate_area(ChunkPos::new(0, 0), 2);
        let ground = world.surface_height(8, 8);
        let mut mobs = vec![Mob::new(
            MobKind::Zombie,
            jogo_voxel::math::Vec3::new(8.5, ground as f32 + 1.0, 8.5),
            999,
        )];
        let start = mobs[0].health;
        for _ in 0..60 {
            update_mobs_weather(
                &mut mobs,
                &world,
                jogo_voxel::math::Vec3::new(8.5, ground as f32 + 1.0, 40.5),
                true,
                0.9,
                0.05,
                raining,
            );
        }
        (start, mobs.first().map(|m| m.health).unwrap_or(0.0))
    };
    let (start, dry) = zombie_health(false);
    assert!(dry < start, "zumbi queima de dia sem chuva");
    let (_, wet) = zombie_health(true);
    assert_eq!(wet, start, "zumbi não queima sob chuva");
}

#[test]
fn estruturas_deterministicas_bioma_certo_e_saque_uma_vez() {
    // Existem templo e navio na seed padrão e são determinísticos.
    let mut temple = None;
    let mut ship = None;
    for rz in -8..8 {
        for rx in -8..8 {
            if temple.is_none() {
                temple = structure_plan(SEED, (rx, rz), StructureKind::DesertTemple)
                    .map(|plan| ((rx, rz), plan));
            }
            if ship.is_none() {
                ship = structure_plan(SEED, (rx, rz), StructureKind::Shipwreck)
                    .map(|plan| ((rx, rz), plan));
            }
        }
    }
    let (temple_region, temple) = temple.expect("templo existe na seed padrão");
    let (ship_region, ship) = ship.expect("navio existe na seed padrão");
    assert_eq!(biome_at(SEED, temple.center.x, temple.center.z), Biome::Desert);
    assert!(matches!(
        biome_at(SEED, ship.center.x, ship.center.z),
        Biome::Ocean | Biome::DeepOcean
    ));
    assert!(ship.center.y < SEA_LEVEL, "navio no fundo do oceano");
    let temple_again =
        structure_plan(SEED, temple_region, StructureKind::DesertTemple).unwrap();
    assert_eq!(temple.placements, temple_again.placements);
    assert_eq!(temple.chests.len(), 4);
    assert_eq!(temple.chest_roles, vec![ChestRole::Temple;4]);
    assert_eq!(temple.chests.iter().copied().collect::<HashSet<_>>().len(),4);
    let ship_again=structure_plan(SEED, ship_region, StructureKind::Shipwreck).unwrap();
    assert_eq!(ship.chests, ship_again.chests);
    assert_eq!(ship.placements, ship_again.placements);
    assert_eq!(ship.chests.len(), 3);
    assert_eq!(ship.chest_roles, [ChestRole::ShipMap,ChestRole::ShipTreasure,ChestRole::ShipSupply]);
    assert_eq!(ship.chests.iter().copied().collect::<HashSet<_>>().len(),3);
    // Armadilha do templo: placa sobre TNT enterrada.
    assert!(temple.placements.iter().any(|(_, id)| *id == PRESSURE_PLATE));
    assert!(temple.placements.iter().filter(|(_, id)| *id == TNT).count() >= 9);
    assert!(temple.placements.iter().any(|(_, id)| *id == SANDSTONE));
    // Navio: pinheiro + musgo.
    assert!(ship
        .placements
        .iter()
        .any(|(_, id)| *id == jogo_voxel::block::SPRUCE_PLANKS));
    assert!(ship
        .placements
        .iter()
        .any(|(_, id)| *id == jogo_voxel::block::MOSSY_COBBLESTONE));
    // Localizador do F3 acha alguma estrutura perto do spawn.
    assert!(nearest_structure(SEED, 8, 8).is_some());
    assert!(structure_center(SEED, temple_region, StructureKind::DesertTemple).is_some());

    // Saque uma vez só: ativa, esvazia, ativa de novo e não reenche;
    // baú quebrado antes de abrir também não reenche ao recolocar.
    let items = ItemRegistry::new();
    let loot = chest_loot(SEED, StructureKind::DesertTemple, temple.chests[0], &items);
    assert!(!loot.is_empty() && loot.len() <= 7, "saque modesto");
    for (plan, expected) in [(&temple,4),(&ship,3)] {
        let mut world = World::new(SEED);
        let center_chunk = ChunkPos::from_world(plan.center.x, plan.center.z);
        world.generate_area(center_chunk, 2);
        for chest in &plan.chests { assert_eq!(world.get_block(*chest), CHEST); }
        let mut chests: HashMap<IVec3, jogo_voxel::storage::ChestState> = HashMap::new();
        let mut state = StructureState::default();
        let mut events = Vec::new();
        let delivered = activate_structures_with_chest_events(
            SEED, &world, &mut chests, &mut state, &items,
            plan.center.x as f32, plan.center.z as f32, |pos| events.push(pos),
        );
        assert_eq!(delivered, expected);
        assert_eq!(events.len(), expected);
        assert_eq!(events.iter().copied().collect::<HashSet<_>>().len(),expected);
        assert!(plan.chests.iter().all(|p| events.contains(p)));
        for (&p,&role) in plan.chests.iter().zip(&plan.chest_roles) {
            let expected_loot=chest_loot_role(SEED,role,p,&items);
            assert!(!expected_loot.is_empty());
            assert_eq!(chests[&p].slots.iter().flatten().copied().collect::<Vec<_>>(),expected_loot);
            if role==ChestRole::ShipMap {
                assert!(expected_loot.iter().any(|s|s.item==jogo_voxel::item::ITEM_TREASURE_MAP));
            }
        }
        for chest in chests.values_mut() { chest.slots = [None; jogo_voxel::storage::CHEST_SLOTS]; }
        let again = activate_structures_with_chest_events(
            SEED, &world, &mut chests, &mut state, &items,
            plan.center.x as f32, plan.center.z as f32, |pos| events.push(pos),
        );
        assert_eq!(again,0,"saque não reenche");
        assert_eq!(events.len(),expected,"saque já entregue não notifica de novo");
        assert!(chests.values().all(|c| c.slots.iter().all(|s| s.is_none())));
    }
}

#[test]
fn explosao_contida_preserva_bau_e_bedrock() {
    let mut world = World::new(SEED);
    world.generate_area(ChunkPos::new(0, 0), 1);
    let center = IVec3::new(8, 40, 8);
    for dz in -2..=2 {
        for dx in -2..=2 {
            world.set_block(
                IVec3::new(8 + dx, 40, 8 + dz),
                jogo_voxel::block::STONE,
            );
        }
    }
    world.set_block(center, TNT);
    world.set_block(IVec3::new(10, 40, 8), CHEST);
    world.set_block(IVec3::new(6, 40, 8), BEDROCK);
    world.set_block(IVec3::new(8, 40, 12), jogo_voxel::block::STONE);
    let changed = explode(&mut world, center, 3);
    assert!(!changed.is_empty());
    assert_eq!(world.get_block(center), AIR);
    assert_eq!(world.get_block(IVec3::new(10, 40, 8)), CHEST, "baú preservado");
    assert_eq!(world.get_block(IVec3::new(6, 40, 8)), BEDROCK);
    assert_eq!(
        world.get_block(IVec3::new(8, 40, 12)),
        jogo_voxel::block::STONE,
        "fora do raio fica"
    );
}

#[test]
fn save_v13_clima_estruturas_e_migracao_v12() {
    assert_eq!(SAVE_VERSION, 16);
    let items = ItemRegistry::new();
    let mut world = World::new(SEED);
    world.generate_area(ChunkPos::new(0, 0), 1);
    // Edita um chunk (só editado vai para o save).
    world.set_block(IVec3::new(8, 60, 8), CAULDRON);
    let player = PlayerSave::new(
        jogo_voxel::math::Vec3::new(8.5, 40.0, 8.5),
        0.0,
        0.0,
        jogo_voxel::math::Vec3::new(8.5, 40.0, 8.5),
        SurvivalState::new(),
    );
    let furnaces = HashMap::new();
    let chests = HashMap::new();
    let buttons = HashMap::new();
    let enchanting = HashMap::new();
    let anvils = HashMap::new();
    let mut structures = StructureState::default();
    structures.delivered.insert(IVec3::new(100, 35, -50));
    structures.delivered.insert(IVec3::new(-20, 22, 300));
    let extras = SaveExtras {
        furnaces: &furnaces,
        chests: &chests,
        button_timers: &buttons,
        enchanting: &enchanting,
        anvils: &anvils,
        tech: None,
        village: None,
        endgame: None,
        structures: Some(&structures), brewing: None, wither: None, beacons: None,
    };
    let weather = Weather::from_save(WeatherKind::Thunder, 77.0, 0xABCD_1234);
    let bytes = game_to_bytes_dimensions_weather(SEED, &world, Some(&player), &extras, &[], &weather);
    let loaded = game_from_bytes(&bytes).expect("save v13 carrega");
    assert_eq!(loaded.weather.kind, WeatherKind::Thunder);
    assert_eq!(loaded.weather.remaining, 77.0);
    assert_eq!(loaded.weather.rng_state(), 0xABCD_1234);
    assert_eq!(loaded.structures.delivered, structures.delivered);
    assert_eq!(loaded.world.get_block(IVec3::new(8, 60, 8)), CAULDRON);
    let _ = items;
    let _ = ItemStack::new(&items, ITEM_TNT, 1);

    // Migração v12 montada à mão: mesmo layout sem estruturas/clima.
    // Constrói um v13 e rebaixa? Não: monta os bytes do zero seguindo
    // o layout documentado (magic, versão, seed, dimensão, chunks,
    // jogador, extras vazios, inativas) com CRC próprio.
    let v12 = build_v12_save();
    let loaded = game_from_bytes(&v12).expect("save v12 migra");
    assert_eq!(loaded.weather.kind, WeatherKind::Clear);
    assert!(loaded.structures.delivered.is_empty());
    assert_eq!(loaded.base_seed, SEED);
    assert_eq!(loaded.world.dimension, Dimension::Overworld);
}

/// Save v12 mínimo montado à mão (sem jogador, sem extras, 0 inativas
/// não existe na v12 — ela traz contagem; aqui 2 inativas vazias).
fn build_v12_save() -> Vec<u8> {
    fn crc32(data: &[u8]) -> u32 {
        let mut crc = 0xFFFF_FFFFu32;
        for &b in data {
            crc ^= b as u32;
            for _ in 0..8 {
                crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
            }
        }
        !crc
    }
    fn empty_extras(out: &mut Vec<u8>) {
        // fornalhas, baús, botões, mesas, bigornas, máquinas, conduítes,
        // drives, interfaces, CPUs, terminais, cinética, aldeões,
        // estado da vila (nascidos, baús) — contagens zeradas na ordem
        // do formato; depois o estado final da v12.
        for _ in 0..15 {
            out.extend_from_slice(&0u32.to_le_bytes());
        }
        out.push(0); // chefe não derrotado
        out.push(0); // portal de saída não construído
        out.extend_from_slice(&0x03FFu16.to_le_bytes()); // cristais vivos
        out.push(0); // sem chefe vivo gravado
    }
    let mut out = Vec::new();
    out.extend_from_slice(b"DVXL");
    out.extend_from_slice(&12u32.to_le_bytes());
    out.extend_from_slice(&SEED.to_le_bytes());
    out.push(0); // dimensão ativa: principal
    out.extend_from_slice(&0u32.to_le_bytes()); // chunks editados
    out.push(0); // sem jogador
    empty_extras(&mut out);
    out.push(2); // duas inativas
    for dim in [1u8, 2] {
        out.push(dim);
        out.extend_from_slice(&0u32.to_le_bytes());
        empty_extras(&mut out);
    }
    let crc = crc32(&out);
    out.extend_from_slice(&crc.to_le_bytes());
    out
}

#[test]
fn selva_so_nucleo_quente_umido_e_distribuicao() {
    // Feedback 2026-12-12: tronco de selva em floresta comum. A causa
    // era a classificação (quente + umidade ≥ 0,45 = selva, 14,5% da
    // terra firme medidos em 5 seeds). Selva agora é só o núcleo
    // quente E úmido; ao redor, floresta de transição e savana.
    let clima = |temperature: f32, humidity: f32| jogo_voxel::biome::Climate {
        temperature,
        humidity,
        continentalness: 0.9,
        erosion: 0.5,
        weirdness: 0.0,
    };
    let terra = SEA_LEVEL + 5;
    assert_eq!(biome_from(clima(0.85, 0.75), terra), Biome::Jungle);
    // Quente e úmido, mas sem o extremo dos dois: floresta, não selva.
    assert_eq!(biome_from(clima(0.70, 0.75), terra), Biome::Forest);
    assert_eq!(biome_from(clima(0.85, 0.55), terra), Biome::Forest);
    // Quente e meio-seco: savana. Quente e seco: deserto (inalterado).
    assert_eq!(biome_from(clima(0.85, 0.48), terra), Biome::Savanna);
    assert_eq!(biome_from(clima(0.85, 0.30), terra), Biome::Desert);
    // O cenário temperado úmido com weirdness baixo é floresta negra.
    assert_eq!(biome_from(clima(0.50, 0.75), terra), Biome::DarkForest);
    assert_eq!(biome_from(clima(0.50, 0.70), terra), Biome::Forest);
    assert_eq!(biome_from(clima(0.50, 0.40), terra), Biome::Plains);
    assert_eq!(biome_from(clima(0.20, 0.75), terra), Biome::SnowyTaiga);
    assert_eq!(biome_from(clima(0.85, 0.75), SEA_LEVEL + 1), Biome::Beach);
    assert_eq!(biome_from(clima(0.85, 0.30), SEA_LEVEL + 1), Biome::Desert);

    // Distribuição em grade ampla (2 seeds, ±3200 a cada 32 blocos):
    // selva é região distinta e minoritária, sem dominar a floresta;
    // deserto/savana/taiga continuam presentes em faixa sã.
    let (mut land, mut jungle, mut forest, mut desert, mut savanna, mut taiga) =
        (0usize, 0usize, 0usize, 0usize, 0usize, 0usize);
    for seed in [SEED, 42] {
        for z in (-3200..3200).step_by(32) {
            for x in (-3200..3200).step_by(32) {
                if terrain_height(seed, x, z) <= SEA_LEVEL + 1 {
                    continue;
                }
                land += 1;
                match biome_at(seed, x, z) {
                    Biome::Jungle => jungle += 1,
                    Biome::Forest | Biome::DarkForest => forest += 1,
                    Biome::Desert => desert += 1,
                    Biome::Savanna => savanna += 1,
                    Biome::SnowyTaiga => taiga += 1,
                    _ => {}
                }
            }
        }
    }
    let pct = |n: usize| 100.0 * n as f64 / land as f64;
    assert!(
        (2.5..9.0).contains(&pct(jungle)),
        "selva {:.1}% da terra (antes: 14,5%)",
        pct(jungle)
    );
    assert!(forest > jungle * 2, "floresta domina a selva, não o contrário");
    assert!((8.0..20.0).contains(&pct(desert)), "deserto {:.1}%", pct(desert));
    assert!((5.0..15.0).contains(&pct(savanna)), "savana {:.1}%", pct(savanna));
    assert!((12.0..28.0).contains(&pct(taiga)), "taiga {:.1}%", pct(taiga));
}

// Same stamp order as generate_chunk_river, after the natural trees.
// Classification requires exact world XYZ *and* final BlockId, never a
// structure radius or relaxed biome. Includes overwritten cells in order.
fn stamped_cells(seed:u64,pos:ChunkPos)->HashMap<IVec3,BlockId> {
    let mut stamp=HashMap::new();let (ox,oz)=pos.origin();
    let mut add=|(p,id):(IVec3,BlockId)| {
        if ChunkPos::from_world(p.x,p.z)==pos && (0..WORLD_HEIGHT).contains(&p.y) {
            stamp.insert(p,id);
        }
    };
    macro_rules! plans {($module:ident)=>{for plan in jogo_voxel::$module::plans_intersecting_chunk(seed,pos) {
        for &cell in &plan.placements {add(cell);}
    }};}
    plans!(village);
    plans!(structures);
    for center in jogo_voxel::endgame::stronghold_centers(seed) {
        if jogo_voxel::endgame::stronghold_intersects_chunk(center,(ox,oz)) {
            for cell in jogo_voxel::endgame::stronghold_placements(seed,center){add(cell);}
        }
    }
    plans!(mineshaft);
    plans!(monumento);
    plans!(estruturas_menores);
    plans!(mansao);
    plans!(estruturas_restantes);
    plans!(arqueologia);
    stamp
}

#[test]
fn tronco_de_suporte_mina_nao_e_arvore_natural() {
    // Previously misclassified in the broad biome sweep: two dark oak
    // support blocks in a desert mineshaft, not a natural dark-oak tree.
    let seed=42;let (x,z)=(-474,-475);let pos=ChunkPos::from_world(x,z);
    assert_eq!(biome_at(seed,x,z),Biome::Desert);
    let chunk=generate_chunk(seed,pos);let (ox,oz)=pos.origin();let stamp=stamped_cells(seed,pos);
    for y in [95,96] {
        let p=IVec3::new(x,y,z);
        assert_eq!(chunk.get(x-ox,y,z-oz),DARK_OAK_LOG);
        assert_eq!(stamp.get(&p),Some(&DARK_OAK_LOG));
        assert!(jogo_voxel::mineshaft::plans_intersecting_chunk(seed,pos).iter().any(|plan|plan.placements.contains(&(p,DARK_OAK_LOG))));
    }
}

#[test]
fn especie_estrita_tronco_so_no_bioma_da_arvore() {
    // Varredura de chunks/seeds: tronco de selva/pinheiro/acácia só
    // em coluna do próprio bioma (galho incluso); copa pode cruzar a
    // fronteira, mas só até o raio da espécie: 3 para fuste 2×2 e
    // 2 para pinheiro/acácia. Só se excluem blocos que correspondem
    // ao carimbo final exato de uma estrutura, não árvores naturais.
    let mut biome_cache: HashMap<(u64, i32, i32), Biome> = HashMap::new();
    let biome_of = |seed: u64, x: i32, z: i32, cache: &mut HashMap<(u64, i32, i32), Biome>| {
        *cache.entry((seed, x, z)).or_insert_with(|| biome_at(seed, x, z))
    };
    let (mut jungle_logs, mut spruce_logs, mut acacia_logs, mut jungle_na_fronteira) =
        (0usize, 0usize, 0usize, 0usize);
    for seed in [SEED, 42, 777] {
        for cz in (-42..=42).step_by(6) {
            for cx in (-42..=42).step_by(6) {
                let pos = ChunkPos::new(cx, cz);
                let chunk = generate_chunk(seed, pos);
                let (ox, oz) = pos.origin();
                let structure_stamps=stamped_cells(seed,pos);
                for lz in 0..CHUNK_SIZE {
                    for lx in 0..CHUNK_SIZE {
                        let (wx, wz) = (ox + lx, oz + lz);
                        for y in 0..WORLD_HEIGHT {
                            let id=chunk.get(lx,y,lz);
                            if structure_stamps.get(&IVec3::new(wx,y,wz))==Some(&id){continue;}
                            let (log_biome, leaf_biome) = match id {
                                JUNGLE_LOG => {
                                    jungle_logs += 1;
                                    (Some(Biome::Jungle), None)
                                }
                                ACACIA_LOG => {
                                    acacia_logs += 1;
                                    (Some(Biome::Savanna), None)
                                }
                                SPRUCE_LOG => {
                                    spruce_logs += 1;
                                    (Some(Biome::SnowyTaiga), None)
                                }
                                DARK_OAK_LOG => (Some(Biome::DarkForest), None),
                                DARK_OAK_LEAVES => (None, Some(Biome::DarkForest)),
                                JUNGLE_LEAVES => (None, Some(Biome::Jungle)),
                                ACACIA_LEAVES => (None, Some(Biome::Savanna)),
                                SPRUCE_LEAVES => (None, Some(Biome::SnowyTaiga)),
                                _ => continue,
                            };
                            if let Some(want) = log_biome {
                                let got = biome_of(seed, wx, wz, &mut biome_cache);
                                assert!(
                                    got == want
                                        || (want == Biome::SnowyTaiga
                                            && got == Biome::Mountains),
                                    "tronco fora do bioma: seed {seed} coluna ({wx},{wz})"
                                );
                                // Prova de que a varredura pegou fronteira:
                                // tronco de selva com outro bioma a 4 blocos.
                                if want == Biome::Jungle
                                    && [(4, 0), (-4, 0), (0, 4), (0, -4)].iter().any(|(dx, dz)| {
                                        biome_of(seed, wx + dx, wz + dz, &mut biome_cache)
                                            != Biome::Jungle
                                    })
                                {
                                    jungle_na_fronteira += 1;
                                }
                            }
                            if let Some(want) = leaf_biome {
                                let radius = if matches!(want, Biome::Jungle | Biome::DarkForest) { 3 } else { 2 };
                                let near = (-radius..=radius).any(|dx| {
                                    (-radius..=radius).any(|dz| {
                                        let b = biome_of(seed, wx + dx, wz + dz, &mut biome_cache);
                                        b == want
                                            || (want == Biome::SnowyTaiga
                                                && b == Biome::Mountains)
                                    })
                                });
                                assert!(
                                    near,
                                    "folha longe do bioma: seed {seed} coluna ({wx},{wz})"
                                );
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(jungle_logs > 0 && spruce_logs > 0 && acacia_logs > 0,
        "varredura achou as três espécies: selva {jungle_logs}, pinheiro {spruce_logs}, acácia {acacia_logs}");
    assert!(jungle_na_fronteira > 0, "varredura cobriu fronteira de selva");
}
