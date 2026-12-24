#![cfg(feature = "qa-tridente")]
//! Porte isolado do PR #158: só tridente + afogado equipado.

use jogo_voxel::{
    block::{STONE, WATER},
    chunk::{Chunk, ChunkPos},
    enchant::Enchantment,
    endgame::ProjectileKind,
    item::{ItemRegistry, ItemStack},
    math::{IVec3, Vec3},
    mobs::{update_mobs, Mob, MobKind},
    save::{game_from_bytes, game_to_bytes_dimensions_weather, save_version_of, PlayerSave, SaveExtras},
    survival::SurvivalState,
    tridente::{self, ITEM_TRIDENTE},
    weather::Weather,
    world::World,
};
use std::collections::HashMap;

fn piscina() -> World {
    let mut world = World::new(1);
    world.insert_chunk(Chunk::new(ChunkPos::new(0, 0)));
    for z in 0..16 {
        for x in 0..16 {
            world.set_block_quiet(IVec3::new(x, 100, z), STONE);
            for y in 101..=106 {
                world.set_block_quiet(IVec3::new(x, y, z), WATER);
            }
        }
    }
    world
}

#[test]
fn afogado_equipado_arremessa_na_agua_e_desarmado_nao() {
    let world = piscina();
    let player = Vec3::new(8.5, 103.0, 13.5);
    // Seed 25 nasce equipado; seed 11, desarmado (determinístico).
    let mut equipado = vec![Mob::new(MobKind::Drowned, Vec3::new(8.5, 103.0, 4.5), 25)];
    assert!(equipado[0].has_trident());
    let mut tiros = 0;
    for _ in 0..200 {
        let out = update_mobs(&mut equipado, &world, player, true, 1.0, 0.05);
        tiros += out
            .projectiles
            .iter()
            .filter(|p| p.kind == ProjectileKind::TridenteAfogado && p.damage == 8.0)
            .count();
    }
    assert!(tiros >= 2, "equipado arremessou {tiros} vezes em 10s");

    let mut desarmado = vec![Mob::new(MobKind::Drowned, Vec3::new(8.5, 103.0, 4.5), 11)];
    assert!(!desarmado[0].has_trident());
    for _ in 0..200 {
        let out = update_mobs(&mut desarmado, &world, player, true, 1.0, 0.05);
        assert!(out.projectiles.is_empty(), "desarmado não arremessa");
    }
}

#[test]
fn afogado_equipado_dropa_tridente_raro() {
    let reg = ItemRegistry::new();
    let mut drops = 0;
    // Seeds variadas que nascem equipadas (id = seed|1).
    let seeds: Vec<u64> = (1..20_000u64)
        .filter(|&seed| tridente::equipado(seed | 1))
        .take(400)
        .collect();
    assert_eq!(seeds.len(), 400);
    for seed in seeds {
        let mut mob = Mob::new(MobKind::Drowned, Vec3::new(8.5, 103.0, 4.5), seed);
        assert!(mob.has_trident());
        let (stacks, _) = mob.death_loot_with(None, &reg, true);
        drops += stacks.iter().filter(|s| s.item == ITEM_TRIDENTE).count();
    }
    // 8,5% esperado: 34 em 400, faixa larga p/ o RNG do mob.
    assert!((10..=70).contains(&drops), "drops {drops}/400");
    // Desarmado nunca dropa tridente.
    for _ in 0..50 {
        let mut mob = Mob::new(MobKind::Drowned, Vec3::new(8.5, 103.0, 4.5), 11);
        let (stacks, _) = mob.death_loot_with(None, &reg, true);
        assert!(stacks.iter().all(|s| s.item != ITEM_TRIDENTE));
    }
}

#[test]
fn save_tridente_envelope_e_sem_claim_intacto() {
    let reg = ItemRegistry::new();
    let furnaces = HashMap::new();
    let chests = HashMap::new();
    let buttons = HashMap::new();
    let enchanting = HashMap::new();
    let anvils = HashMap::new();
    let extras = SaveExtras {
        furnaces: &furnaces,
        chests: &chests,
        button_timers: &buttons,
        enchanting: &enchanting,
        anvils: &anvils,
        tech: None,
        village: None,
        endgame: None,
        structures: None,
        brewing: None,
        wither: None,
        beacons: None,
    };
    let weather = Weather::new(7);

    // Sem claim: nenhum envelope TRI1.
    let world = World::new(7);
    let player = PlayerSave::new(
        Vec3::new(8.5, 100.0, 8.5),
        0.0,
        0.0,
        Vec3::new(8.5, 100.0, 8.5),
        SurvivalState::new(),
    );
    let bytes = game_to_bytes_dimensions_weather(7, &world, Some(&player), &extras, &[], &weather);
    assert_ne!(save_version_of(&bytes), Some(u32::from_le_bytes(*b"TRI1")));
    game_from_bytes(&bytes).expect("save comum reabre");

    // Com tridente encantado no inventário + um em voo: TRI1,
    // reabre com pilha, encantamentos e lançamento intactos.
    let mut world = World::new(7);
    let mut survival = SurvivalState::new();
    let mut stack = ItemStack::new(&reg, ITEM_TRIDENTE, 1);
    stack.enchants.set(Enchantment::Lealdade, 3);
    stack.enchants.set(Enchantment::Empalacao, 5);
    survival.inventory.slots[0] = Some(stack);
    let mut voo = ItemStack::new(&reg, ITEM_TRIDENTE, 1);
    voo.enchants.set(Enchantment::Canalizacao, 1);
    world.tridente.lancado = Some((
        voo,
        tridente::Tiro {
            pos: Vec3::new(8.5, 102.0, 12.5),
            vel: Vec3::new(0.0, 1.0, 20.0),
            voltando: false,
            idade: 0.2,
            criativo: false,
        },
    ));
    let player = PlayerSave::new(
        Vec3::new(8.5, 100.0, 8.5),
        0.0,
        0.0,
        Vec3::new(8.5, 100.0, 8.5),
        survival,
    );
    let bytes = game_to_bytes_dimensions_weather(7, &world, Some(&player), &extras, &[], &weather);
    assert_eq!(save_version_of(&bytes), Some(u32::from_le_bytes(*b"TRI1")));
    let jogo = game_from_bytes(&bytes).expect("save TRI1 reabre");
    let salvo = jogo.player.unwrap().survival.inventory.slots[0].expect("tridente salvo");
    assert_eq!(salvo.item, ITEM_TRIDENTE);
    assert_eq!(salvo.enchants.level(Enchantment::Lealdade), 3);
    assert_eq!(salvo.enchants.level(Enchantment::Empalacao), 5);
    let (voo_salvo, tiro) = jogo.world.tridente.lancado.expect("lançamento salvo");
    assert_eq!(voo_salvo.enchants.level(Enchantment::Canalizacao), 1);
    assert_eq!(tiro.pos, Vec3::new(8.5, 102.0, 12.5));
}
