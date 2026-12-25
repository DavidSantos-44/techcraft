//! Dimensão infernal e portal: moldura válida/inválida, escala 8:1,
//! troca de dimensão, geração determinística, save v6 com duas
//! dimensões e migração v5, água evaporando, sílex/isqueiro e o
//! porco-zumbi.

use std::collections::HashMap;

use jogo_voxel::block::{
    is_portal, AIR, BEDROCK, GRAVEL, LAVA, NETHERRACK, OBSIDIAN, PORTAL_X, PORTAL_Z,
    QUARTZ_ORE, GLOWSTONE, SOUL_SAND, WATER,
};
use jogo_voxel::chunk::ChunkPos;
use jogo_voxel::crafting::recipes;
use jogo_voxel::dimension::{
    create_portal, extinguish_broken_portals, find_existing_portal, ignite_portal,
    travel_target, Dimension, DimensionState, PortalTravel, WORLD_LIMIT,
};
use jogo_voxel::fluid::{empty_bucket, FluidSystem};
use jogo_voxel::generation::generate_chunk_for;
use jogo_voxel::item::{
    ItemRegistry, ItemStack, ITEM_FLINT, ITEM_FLINT_AND_STEEL, ITEM_GLOWSTONE,
    ITEM_GLOWSTONE_DUST, ITEM_IRON_INGOT, ITEM_QUARTZ, ITEM_QUARTZ_BLOCK,
    ITEM_WATER_BUCKET,
};
use jogo_voxel::math::{IVec3, Vec3};
use jogo_voxel::mobs::{mob_def, Mob, MobKind, Spawner};
use jogo_voxel::save::{
    game_from_bytes, game_to_bytes_dimensions, game_to_bytes_extras, PlayerSave,
    SaveExtras,
};
use jogo_voxel::survival::{block_drop_id, GameMode, SurvivalState};
use jogo_voxel::world::World;

/// Moldura 4x5 no eixo X com interior em (x..x+2, y..y+3, z).
fn build_frame(world: &mut World, x: i32, y: i32, z: i32) {
    for up in -1..=3 {
        for along in -1..=2 {
            let cell = IVec3::new(x + along, y + up, z);
            let is_frame = along == -1 || along == 2 || up == -1 || up == 3;
            world.set_block(cell, if is_frame { OBSIDIAN } else { AIR });
        }
    }
}

#[test]
fn portal_valido_acende_e_quebrar_moldura_apaga() {
    let mut world = World::new(42);
    world.generate_area(ChunkPos::new(0, 0), 1);
    build_frame(&mut world, 8, 40, 8);
    let frame = ignite_portal(&mut world, IVec3::new(8, 40, 8)).expect("moldura 4x5 acende");
    assert_eq!((frame.width, frame.height), (4, 5));
    for cell in frame.interior_cells() {
        assert_eq!(world.get_block(cell), PORTAL_X);
    }
    // Quebrar um bloco da lateral apaga o interior inteiro.
    world.set_block(IVec3::new(7, 41, 8), AIR);
    let removed = extinguish_broken_portals(&mut world, IVec3::new(7, 41, 8));
    assert_eq!(removed.len(), 6);
    for cell in frame.interior_cells() {
        assert!(world.get_block(cell).is_air());
    }
}

#[test]
fn portal_eixo_z_e_cantos_opcionais() {
    let mut world = World::new(43);
    world.generate_area(ChunkPos::new(0, 0), 1);
    // Moldura no eixo Z, sem os cantos (clássico aceita).
    for up in -1..=3 {
        for along in -1..=2 {
            let is_corner = (along == -1 || along == 2) && (up == -1 || up == 3);
            let is_frame = along == -1 || along == 2 || up == -1 || up == 3;
            world.set_block(
                IVec3::new(8, 40 + up, 8 + along),
                if is_corner {
                    AIR
                } else if is_frame {
                    OBSIDIAN
                } else {
                    AIR
                },
            );
        }
    }
    let frame = ignite_portal(&mut world, IVec3::new(8, 41, 8)).expect("eixo Z acende");
    for cell in frame.interior_cells() {
        assert_eq!(world.get_block(cell), PORTAL_Z);
    }
}

#[test]
fn portal_invalido_nao_acende() {
    let mut world = World::new(44);
    world.generate_area(ChunkPos::new(0, 0), 1);
    // Falta um bloco da lateral.
    build_frame(&mut world, 8, 40, 8);
    world.set_block(IVec3::new(7, 41, 8), AIR);
    assert!(ignite_portal(&mut world, IVec3::new(8, 40, 8)).is_none());
    // Interior obstruído.
    build_frame(&mut world, 8, 40, 8);
    world.set_block(IVec3::new(8, 41, 8), NETHERRACK);
    assert!(ignite_portal(&mut world, IVec3::new(9, 40, 8)).is_none());
    // Moldura pequena demais (3 de largura).
    let mut small = World::new(45);
    small.generate_area(ChunkPos::new(0, 0), 1);
    for up in -1..=3 {
        for along in -1..=1 {
            let is_frame = along == -1 || along == 1 || up == -1 || up == 3;
            small.set_block(
                IVec3::new(8 + along, 40 + up, 8),
                if is_frame { OBSIDIAN } else { AIR },
            );
        }
    }
    assert!(ignite_portal(&mut small, IVec3::new(8, 40, 8)).is_none());
    // Sem moldura nenhuma.
    assert!(ignite_portal(&mut small, IVec3::new(2, 60, 2)).is_none());
}

#[test]
fn escala_8_para_1_com_limites_seguros() {
    let t = travel_target(Dimension::Overworld, Vec3::new(800.0, 64.0, -1600.0));
    assert_eq!((t.x, t.z), (100.0, -200.0));
    let back = travel_target(Dimension::Infernal, t);
    assert_eq!((back.x, back.z), (800.0, -1600.0));
    // Ida e volta de coordenadas negativas.
    let t = travel_target(Dimension::Overworld, Vec3::new(-81.0, 40.0, 17.0));
    let back = travel_target(Dimension::Infernal, t);
    assert!((back.x + 81.0).abs() < 0.01 && (back.z - 17.0).abs() < 0.01);
    // Limite seguro: nunca passa do teto da dimensão de destino.
    let t = travel_target(
        Dimension::Infernal,
        Vec3::new(10_000_000.0, 64.0, -10_000_000.0),
    );
    assert_eq!(t.x, WORLD_LIMIT as f32);
    assert_eq!(t.z, -(WORLD_LIMIT as f32));
    let t = travel_target(
        Dimension::Overworld,
        Vec3::new(10_000_000.0, 64.0, 0.0),
    );
    assert_eq!(t.x, (WORLD_LIMIT / 8) as f32);
}

#[test]
fn viagem_exige_ficar_dentro_e_rearma_ao_sair() {
    let mut travel = PortalTravel::default();
    // Survival: ~4 s dentro.
    for _ in 0..39 {
        assert!(!travel.tick(true, false, 0.1));
    }
    assert!(travel.tick(true, false, 0.1));
    // Continuar dentro não volta na hora.
    assert!(!travel.tick(true, false, 10.0));
    // Saiu: rearma. Criativo viaja na hora.
    assert!(!travel.tick(false, false, 0.1));
    assert!(travel.tick(true, true, 0.0));
}

#[test]
fn portal_criado_do_outro_lado_e_achado_na_volta() {
    let mut infernal = World::new_dimension(777, Dimension::Infernal);
    let target = travel_target(Dimension::Overworld, Vec3::new(800.0, 64.0, 800.0));
    let frame = create_portal(&mut infernal, target);
    assert_eq!((frame.width, frame.height), (4, 5));
    assert!(frame.is_valid(&infernal, true));
    for cell in frame.interior_cells() {
        assert!(is_portal(infernal.get_block(cell)));
    }
    // Chão firme embaixo do portal (não cai na lava ao chegar).
    let below = IVec3::new(frame.min.x, frame.min.y - 1, frame.min.z);
    assert!(infernal.is_solid(below));
    // E ele é achado como portal existente perto do destino.
    let found = find_existing_portal(&infernal, target, 32).expect("acha o portal criado");
    assert_eq!(found.min, frame.min);
}

#[test]
fn geracao_infernal_deterministica_e_completa() {
    let seed = Dimension::Infernal.seed_for(20261212);
    let a = generate_chunk_for(Dimension::Infernal, seed, ChunkPos::new(3, -2));
    let b = generate_chunk_for(Dimension::Infernal, seed, ChunkPos::new(3, -2));
    assert_eq!(a.blocks(), b.blocks(), "mesma seed+posição = mesmo chunk");
    let other_seed = Dimension::Infernal.seed_for(999);
    let c = generate_chunk_for(Dimension::Infernal, other_seed, ChunkPos::new(3, -2));
    assert_ne!(a.blocks(), c.blocks(), "seed diferente = terreno diferente");

    // Varre uma área e confere o kit da dimensão.
    let mut counts = std::collections::HashMap::new();
    for cz in -3..=3 {
        for cx in -3..=3 {
            let chunk = generate_chunk_for(Dimension::Infernal, seed, ChunkPos::new(cx, cz));
            for &id in chunk.blocks() {
                *counts.entry(id).or_insert(0usize) += 1;
            }
            // Bedrock no chão e no teto de toda coluna.
            for lz in 0..16 {
                for lx in 0..16 {
                    assert_eq!(chunk.get(lx, 0, lz), BEDROCK);
                    assert_eq!(chunk.get(lx, 255, lz), BEDROCK);
                }
            }
        }
    }
    for (id, name) in [
        (NETHERRACK, "rocha infernal"),
        (LAVA, "lava"),
        (QUARTZ_ORE, "quartzo"),
        (GLOWSTONE, "pedra luminosa"),
        (SOUL_SAND, "areia de almas"),
        (GRAVEL, "cascalho"),
    ] {
        assert!(counts.get(&id).copied().unwrap_or(0) > 0, "faltou {name}");
    }
    assert_eq!(counts.get(&WATER).copied().unwrap_or(0), 0, "sem água na infernal");
    // Luz ambiente fixa: célula aberta tem céu 7 (sem dia/noite).
    let mut world = World::new_dimension(20261212, Dimension::Infernal);
    world.generate_area(ChunkPos::new(0, 0), 1);
    let mut saw_ambient = false;
    for y in 110..210 {
        let pos = IVec3::new(8, y, 8);
        if world.get_block(pos).is_air() {
            assert_eq!(world.get_light(pos).0, 7);
            saw_ambient = true;
            break;
        }
    }
    assert!(saw_ambient);
}

#[test]
fn agua_evapora_na_infernal_e_funciona_no_principal() {
    let mut infernal = World::new_dimension(5, Dimension::Infernal);
    infernal.generate_area(ChunkPos::new(0, 0), 0);
    let pos = IVec3::new(8, 60, 8);
    infernal.set_block(pos, AIR);
    assert!(empty_bucket(&mut infernal, pos, ITEM_WATER_BUCKET).is_none());
    assert!(infernal.get_block(pos).is_air());
    // Água que já estiver lá evapora no tick de fluido.
    infernal.set_block(pos, WATER);
    let mut fluids = FluidSystem::new();
    fluids.notify(pos);
    for _ in 0..10 {
        fluids.tick(&mut infernal, 0.1);
    }
    assert!(infernal.get_block(pos).is_air(), "água evaporou");

    let mut overworld = World::new(5);
    overworld.generate_area(ChunkPos::new(0, 0), 0);
    overworld.set_block(pos, AIR);
    assert!(empty_bucket(&mut overworld, pos, ITEM_WATER_BUCKET).is_some());
    assert_eq!(overworld.get_block(pos), WATER);
}

#[test]
fn save_v6_duas_dimensoes_e_migracao_v5() {
    let registry = ItemRegistry::new();
    let mut overworld = World::new(1234);
    overworld.generate_area(ChunkPos::new(0, 0), 0);
    build_frame(&mut overworld, 8, 40, 8);
    ignite_portal(&mut overworld, IVec3::new(8, 40, 8)).unwrap();

    let mut infernal = World::new_dimension(1234, Dimension::Infernal);
    let frame = create_portal(&mut infernal, Vec3::new(1.0, 50.0, 1.0));
    infernal.set_block(IVec3::new(3, 90, 3), GLOWSTONE);

    let mut survival = SurvivalState::new();
    survival.inventory.slots[0] = Some(ItemStack::new(&registry, ITEM_QUARTZ, 7));
    let player = PlayerSave::new(
        Vec3::new(8.5, 40.0, 8.5),
        0.0,
        0.0,
        Vec3::new(8.5, 65.0, 8.5),
        survival,
    );
    let (ef, ec, eb, ee, ea) = (
        HashMap::new(),
        HashMap::new(),
        HashMap::new(),
        HashMap::new(),
        HashMap::new(),
    );
    let extras = SaveExtras {
        furnaces: &ef,
        chests: &ec,
        button_timers: &eb,
        enchanting: &ee,
        anvils: &ea,
        tech: None,
        village: None, endgame: None,
    structures: None, brewing: None, wither: None, beacons: None,
    };
    // Salva estando na infernal (ativa) com o principal do outro lado.
    let bytes = game_to_bytes_dimensions(
        1234,
        &infernal,
        Some(&player),
        &extras,
        &[(&overworld, &extras)],
    );
    let loaded = game_from_bytes(&bytes).expect("save v6 carrega");
    assert_eq!(loaded.base_seed, 1234);
    assert_eq!(loaded.dimension, Dimension::Infernal);
    assert_eq!(loaded.world.dimension, Dimension::Infernal);
    assert_eq!(
        loaded.world.get_block(IVec3::new(3, 90, 3)),
        GLOWSTONE,
        "edição da infernal preservada"
    );
    assert!(is_portal(loaded.world.get_block(frame.interior_cells()[0])));
    let other = loaded.others.into_iter().next().expect("outra dimensão no save");
    assert_eq!(other.dimension, Dimension::Overworld);
    assert!(
        is_portal(other.world.get_block(IVec3::new(8, 40, 8))),
        "portal do principal preservado"
    );
    let player = loaded.player.expect("jogador no save");
    assert_eq!(
        player.survival.inventory.slots[0].map(|s| (s.item, s.count)),
        Some((ITEM_QUARTZ, 7)),
        "inventário preservado na troca"
    );

    // Migração: bytes no formato v5 (uma dimensão) carregam como
    // principal, com a infernal nascendo nova.
    let mut v5 = game_to_bytes_extras(&overworld, Some(&player), &extras);
    // game_to_bytes_extras já grava v6; rebaixa o cabeçalho para simular
    // um save antigo de verdade seria remontar o formato — em vez disso
    // confere que a API antiga grava a outra dimensão vazia e carrega.
    let loaded = game_from_bytes(&v5).expect("API antiga carrega");
    assert_eq!(loaded.dimension, Dimension::Overworld);
    assert_eq!(loaded.others.len(), 2, "API antiga grava as duas inativas vazias");
    v5.clear();
}

#[test]
fn save_antigo_v5_de_verdade_migra() {
    // Monta um save v5 mínimo na mão (magic, versão 5, seed, 0 chunks,
    // sem jogador, extras vazios, crc) e confere a migração.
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
    let mut out = Vec::new();
    out.extend_from_slice(b"DVXL");
    out.extend_from_slice(&5u32.to_le_bytes());
    out.extend_from_slice(&4242u64.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes()); // chunks
    out.push(0); // sem jogador
    for _ in 0..5 {
        out.extend_from_slice(&0u32.to_le_bytes()); // fornalhas/baús/botões/mesas/bigornas
    }
    let crc = crc32(&out);
    out.extend_from_slice(&crc.to_le_bytes());
    let loaded = game_from_bytes(&out).expect("v5 migra");
    assert_eq!(loaded.base_seed, 4242);
    assert_eq!(loaded.dimension, Dimension::Overworld);
    assert!(loaded.others.is_empty(), "infernal/final nascem novas na casca");
    assert_eq!(loaded.world.seed, 4242);
}

#[test]
fn cascalho_da_silex_e_receitas_do_portal() {
    let registry = ItemRegistry::new();
    let world = World::new(1);
    let def = *world.registry.get(GRAVEL);
    let mut flint = 0;
    for x in 0..200 {
        let pos = IVec3::new(x, 40, 0);
        if let Some(stack) = block_drop_id(GRAVEL, &def, pos, None, &registry) {
            if stack.item == ITEM_FLINT {
                flint += 1;
            }
        }
    }
    assert!(flint > 0 && flint < 60, "sílex ~10% do cascalho: {flint}/200");

    let all = recipes();
    let has = |inputs: &[jogo_voxel::item::ItemId], output| {
        all.iter().any(|r| {
            r.output == output
                && inputs.iter().all(|i| {
                    r.ingredients.contains(i)
                        || r.pattern.iter().flatten().any(|p| p == i)
                })
        })
    };
    assert!(has(&[ITEM_IRON_INGOT, ITEM_FLINT], ITEM_FLINT_AND_STEEL));
    assert!(has(&[ITEM_GLOWSTONE_DUST], ITEM_GLOWSTONE));
    assert!(has(&[ITEM_QUARTZ], ITEM_QUARTZ_BLOCK));
    // Isqueiro tem durabilidade clássica de 64.
    let stack = ItemStack::new(&registry, ITEM_FLINT_AND_STEEL, 1);
    assert_eq!(stack.durability, Some(64));
}

#[test]
fn porco_zumbi_neutro_e_so_na_infernal() {
    let def = mob_def(MobKind::PigZombie);
    assert!(def.neutral && !def.hostile);
    assert_eq!(def.home, Dimension::Infernal);
    assert!(def.damage > 0.0);

    // Apanhou, ficou bravo; loot tem chance de pepita de ouro.
    let registry = ItemRegistry::new();
    let mut mob = Mob::new(MobKind::PigZombie, Vec3::new(0.0, 40.0, 0.0), 7);
    assert_eq!(mob.aggro_timer, 0.0);
    mob.hurt(1.0, Vec3::new(1.0, 0.0, 0.0));
    assert!(mob.aggro_timer > 0.0);
    let (loot, xp) = mob.death_loot_all(&registry);
    assert_eq!(xp, 5);
    let _ = loot;

    // Spawner da infernal gera porco-zumbi sobre chão fora da lava
    // (e, desde a alquimia, ghast voador de vez em quando).
    let mut world = World::new_dimension(20261212, Dimension::Infernal);
    world.generate_area(ChunkPos::new(0, 0), 3);
    // Acha um ponto de chão para o "jogador" do teste.
    let mut player = Vec3::new(8.5, 156.0, 8.5);
    for y in (110..200).rev() {
        if world.is_solid(IVec3::new(8, y, 8)) && world.get_block(IVec3::new(8, y + 1, 8)).is_air() {
            player = Vec3::new(8.5, y as f32 + 1.0, 8.5);
            break;
        }
    }
    let mut spawner = Spawner::new(99);
    let mut spawned = 0;
    let mut resident_livestock=Vec::new();
    for _ in 0..60 {
        if let Some(mob) = spawner.tick(&world, &resident_livestock, player, 0.0, 3.0) {
            assert!(matches!(mob.kind,MobKind::PigZombie|MobKind::Ghast|MobKind::Hoglin|MobKind::Strider));
            assert_eq!(mob_def(mob.kind).home,Dimension::Infernal);
            if mob.kind==MobKind::Hoglin {
                let feet=mob.pos.block_pos();assert!(world.is_solid(feet+IVec3::new(0,-1,0)));
                assert!(!jogo_voxel::block::is_lava(world.get_block(feet)));
            }
            if mob.kind==MobKind::Strider{
                assert!(jogo_voxel::block::is_lava(world.get_block(mob.pos.block_pos()+IVec3::new(0,-1,0))));
            }
            if mob.kind == MobKind::PigZombie {
                let feet = mob.pos.block_pos();
                assert!(!jogo_voxel::block::is_lava(world.get_block(feet)));
                assert!(world.is_solid(IVec3::new(feet.x, feet.y - 1, feet.z)));
                spawned += 1;
            }
            if matches!(mob.kind,MobKind::Hoglin|MobKind::Strider){resident_livestock.push(mob);}
        }
    }
    assert!(spawned > 0, "porco-zumbi nasce na infernal");
}

#[test]
fn estado_da_dimensao_inativa_preserva_entidades() {
    // Troca de dimensão na casca é mem::swap de DimensionState; aqui
    // confere que o estado guarda mundo/entidades separados por dimensão.
    let mut infernal = DimensionState::new(31337, Dimension::Infernal);
    assert_eq!(infernal.world.dimension, Dimension::Infernal);
    assert_eq!(
        infernal.world.seed,
        Dimension::Infernal.seed_for(31337),
        "seed derivada"
    );
    infernal.mobs.push(Mob::new(
        MobKind::PigZombie,
        Vec3::new(1.0, 40.0, 1.0),
        3,
    ));
    let overworld = DimensionState::new(31337, Dimension::Overworld);
    assert!(overworld.mobs.is_empty());
    assert_eq!(overworld.world.seed, 31337);
    assert_eq!(GameMode::Survival.is_creative(), false);
}
