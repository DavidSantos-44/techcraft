//! Testes da rodada de aldeões/vila/comércio: geração determinística
//! sem costura, trocas/preço/descanso sem duplicação, rotina simples,
//! proteção (fuga + golem) e save v11 com migração da v10.

use std::collections::HashMap;

use jogo_voxel::block::{
    door_info, is_bed, BlockId, CHEST, COMPOSTER, DIRT, DIRT_PATH, FARMLAND, GRASS,
    WATER,
};
use jogo_voxel::chunk::{Chunk, ChunkPos};
use jogo_voxel::generation::generate_chunk;
use jogo_voxel::hud::{build_trade_ui, trade_hit_test, trade_layout, SlotView, TradeHit, TradeOfferView};
use jogo_voxel::item::{
    Inventory, ItemId, ItemRegistry, ItemStack, ITEM_BOOK, ITEM_BREAD, ITEM_COAL, ITEM_EMERALD,
    ITEM_IRON_PICKAXE, ITEM_WHEAT,
};
use jogo_voxel::math::{IVec3, Vec3};
use jogo_voxel::mobs::{apply_mob_hits, update_mobs, Mob, MobKind, MobState};
use jogo_voxel::save::{game_from_bytes, game_to_bytes_extras, SaveExtras, SAVE_VERSION, VillageSave};
use jogo_voxel::village::{
    activate_villages, chest_loot, effective_cost, execute_trade, level_for_xp, nearest_village,
    tick_restock, trade_offers, village_plan, Profession, TradeError, VillagerData, VillageState,
};
use jogo_voxel::world::World;

const SEED: u64 = 20261212;

fn stack(reg: &ItemRegistry, item: ItemId, count: u8) -> ItemStack {
    ItemStack::new(reg, item, count)
}

fn find_plan() -> jogo_voxel::village::VillagePlan {
    for rz in -3..=3 {
        for rx in -3..=3 {
            if let Some(plan) = village_plan(SEED, (rx, rz)) {
                return plan;
            }
        }
    }
    panic!("nenhuma vila nas regiões ao redor do spawn da seed padrão");
}

fn flat_world() -> World {
    let mut world = World::new(99);
    for cx in -2..=2 {
        for cz in -2..=2 {
            let mut chunk = Chunk::new(ChunkPos::new(cx, cz));
            for x in 0..16 {
                for z in 0..16 {
                    chunk.set(x, 39, z, DIRT);
                    chunk.set(x, 40, z, GRASS);
                }
            }
            chunk.edited = true;
            world.insert_chunk(chunk);
        }
    }
    world
}

fn villager_at(pos: Vec3, profession: Profession) -> Mob {
    let mut mob = Mob::new(MobKind::Villager, pos, 4242);
    mob.villager = Some(VillagerData::new(
        Some(profession),
        IVec3::new(8, 40, 8),
        IVec3::new(7, 41, 7),
        IVec3::new(9, 41, 7),
        IVec3::new(8, 40, 8),
    ));
    mob.home_center = Some(IVec3::new(8, 40, 8));
    mob
}

#[test]
fn vila_deterministica_rara_e_achavel() {
    let plan = find_plan();
    // Mesmo plano, bloco a bloco, em chamadas repetidas.
    assert_eq!(plan, village_plan(SEED, plan.region).unwrap());
    // Estrutura completa: 6–10 casas com porta/cama/baú (estação só
    // nos templates de profissão), praça com poço e caminhos.
    assert!((6..=10).contains(&plan.houses.len()), "casas: {}", plan.houses.len());
    let blocks: Vec<BlockId> = plan.placements.iter().map(|(_, b)| *b).collect();
    for house in &plan.houses {
        assert!(plan.placements.contains(&(house.chest, CHEST)));
        if let (Some(ws), Some(profession)) = (house.workstation, house.profession) {
            assert!(plan.placements.contains(&(ws, profession.workstation())));
        } else {
            assert!(house.workstation.is_none() && house.profession.is_none());
            assert_eq!(house.beds.len(), 2, "casa genérica com 2 camas");
        }
        assert!(plan
            .placements
            .iter()
            .any(|(pos, b)| *pos == house.bed && is_bed(*b)));
        assert!(plan
            .placements
            .iter()
            .any(|(_, b)| door_info(*b).is_some()));
    }
    let professions: Vec<Profession> =
        plan.houses.iter().filter_map(|h| h.profession).collect();
    for profession in Profession::ALL {
        assert!(professions.contains(&profession), "falta {profession:?}");
    }
    assert!(blocks.contains(&DIRT_PATH), "caminhos");
    assert!(blocks.contains(&jogo_voxel::block::LANTERN), "postes de lanterna (v13)");
    assert!(blocks.contains(&FARMLAND), "plantação");
    assert!(blocks.contains(&WATER), "poço/canal");
    assert!(blocks.contains(&COMPOSTER));

    // Raridade: em 12×12 regiões, vila é exceção, não regra.
    let mut count = 0;
    for rz in -6..6 {
        for rx in -6..6 {
            if village_plan(SEED, (rx, rz)).is_some() {
                count += 1;
            }
        }
    }
    println!("vilas em 144 regiões: {count}");
    assert!(count >= 8 && count < 72, "vila rara mas existe: {count}/144");

    // Achável a partir do spawn (F3 mostra centro/distância).
    let (center, dist) = nearest_village(SEED, 8, 8).expect("vila perto do spawn");
    println!("vila mais perto do spawn: centro {center:?} dist {dist:.0}");
    assert!(dist < 700.0, "vila longe demais do spawn: {dist:.0}");
}

#[test]
fn vila_sem_costura_de_chunk() {
    let plan = find_plan();
    // Gera os chunks da área da vila em duas ordens e confere que cada
    // bloco do plano aparece igual (casa/caminho cruzando borda incluso).
    let center_chunk = ChunkPos::from_world(plan.center.x, plan.center.z);
    let mut world = World::new(SEED);
    world.generate_area(center_chunk, 3);
    for (pos, block) in &plan.placements {
        let chunk_pos = ChunkPos::from_world(pos.x, pos.z);
        if world.contains_chunk(chunk_pos) {
            assert_eq!(
                world.get_block(*pos),
                *block,
                "bloco do plano diferente no mundo em {pos:?}"
            );
        }
    }
    // Chunk gerado isolado é idêntico ao gerado na área (ordem não importa).
    let isolated = generate_chunk(SEED, center_chunk);
    let in_area = world.chunk(center_chunk).unwrap();
    assert_eq!(isolated.blocks(), in_area.blocks());
}

#[test]
fn ativacao_sem_duplicar_aldeao_nem_saque() {
    let reg = ItemRegistry::new();
    let plan = find_plan();
    let mut world = World::new(SEED);
    world.generate_area(ChunkPos::from_world(plan.center.x, plan.center.z), 3);
    let mut state = VillageState::default();
    let mut mobs: Vec<Mob> = Vec::new();
    let mut chests: HashMap<IVec3, jogo_voxel::storage::ChestState> = HashMap::new();
    let player = Vec3::new(plan.center.x as f32, plan.center.y as f32 + 1.0, plan.center.z as f32);

    let first = activate_villages(SEED, &world, &mut state, &mut mobs, &mut chests, player, &reg);
    assert_eq!(first.villagers_spawned, plan.houses.len());
    assert_eq!(first.golems_spawned, 1);
    assert_eq!(first.chests_filled, plan.chests().len());
    assert_eq!(
        mobs.iter().filter(|m| m.kind == MobKind::Villager).count(),
        plan.houses.len()
    );
    for house in &plan.houses {
        let chest = chests.get(&house.chest).expect("saque entregue");
        assert!(!chest.is_empty(), "baú de saque modesto, mas não vazio");
        assert_eq!(
            chest.slots.iter().flatten().map(|s| s.count as u32).sum::<u32>(),
            chest_loot(SEED, house.chest, &reg).iter().map(|s| s.count as u32).sum::<u32>()
        );
    }
    // Segunda ativação (sair e voltar): nada nasce nem reenche de novo.
    let second = activate_villages(SEED, &world, &mut state, &mut mobs, &mut chests, player, &reg);
    assert_eq!(second.villagers_spawned, 0);
    assert_eq!(second.golems_spawned, 0);
    assert_eq!(second.chests_filled, 0);
    assert_eq!(mobs.len(), plan.houses.len() + 1); // aldeões + golem
    // Esvaziar um baú não faz o saque voltar.
    let chest_pos = plan.houses[0].chest;
    chests.get_mut(&chest_pos).unwrap().take_contents();
    let third = activate_villages(SEED, &world, &mut state, &mut mobs, &mut chests, player, &reg);
    assert_eq!(third.chests_filled, 0);
    assert!(chests.get(&chest_pos).unwrap().is_empty());
}

#[test]
fn comercio_vender_comprar_preco_e_descanso() {
    let reg = ItemRegistry::new();
    let mut data = VillagerData::new(
        Some(Profession::Farmer),
        IVec3::new(0, 40, 0),
        IVec3::new(0, 41, 0),
        IVec3::new(1, 41, 0),
        IVec3::new(0, 40, 0),
    );
    let mut inv = Inventory::new();
    inv.add(stack(&reg, ITEM_WHEAT, 64), &reg);
    inv.add(stack(&reg, ITEM_WHEAT, 64), &reg);

    // Vender trigo rende esmeralda; preço sobe com o uso (demanda).
    let offers = trade_offers(Profession::Farmer);
    assert_eq!(effective_cost(&data, 0, &offers[0]), 20);
    for _ in 0..3 {
        let receipt = execute_trade(&mut data, 0, &mut inv, &reg).expect("venda de trigo");
        assert_eq!(receipt.result_item, ITEM_EMERALD);
    }
    assert_eq!(inv.count_plain_item(ITEM_EMERALD), 3);
    assert_eq!(inv.count_plain_item(ITEM_WHEAT), 128 - 60);
    assert_eq!(effective_cost(&data, 0, &offers[0]), 21, "preço subiu com uso");

    // Comprar comida com esmeralda.
    let receipt = execute_trade(&mut data, 1, &mut inv, &reg).expect("comprar pão");
    assert_eq!(receipt.result_item, ITEM_BREAD);
    assert_eq!(inv.count_plain_item(ITEM_BREAD), 6);
    assert_eq!(inv.count_plain_item(ITEM_EMERALD), 2);

    // Oferta de nível alto trancada; sem item não mexe em nada.
    let before = inv.clone();
    assert_eq!(
        execute_trade(&mut data, 8, &mut inv, &reg),
        Err(TradeError::LockedLevel)
    );
    assert_eq!(inv, before);
    let mut empty = Inventory::new();
    assert_eq!(
        execute_trade(&mut data, 0, &mut empty, &reg),
        Err(TradeError::MissingItems)
    );
    assert_eq!(empty.count_plain_item(ITEM_EMERALD), 0);

    // Esgotar e descansar: só de dia e perto da estação.
    data.uses[0] = offers[0].max_uses;
    assert_eq!(
        execute_trade(&mut data, 0, &mut inv, &reg),
        Err(TradeError::SoldOut)
    );
    data.restock_timer = 0.0;
    assert!(!tick_restock(&mut data, 1.0, false, true), "longe da estação não descansa");
    assert!(!tick_restock(&mut data, 1.0, true, false), "de noite não descansa");
    assert!(tick_restock(&mut data, 1.0, true, true), "de dia na estação descansa");
    assert_eq!(data.uses[0], 0);
    assert_eq!(effective_cost(&data, 0, &offers[0]), 20, "preço voltou ao base");

    // Nível sobe com XP de comércio e destrava ofertas.
    assert_eq!(level_for_xp(0), 1);
    assert_eq!(level_for_xp(10), 2);
    assert_eq!(level_for_xp(150), 5);
    data.xp = 9;
    data.level = 1;
    let receipt = execute_trade(&mut data, 0, &mut inv, &reg).expect("venda que sobe nível");
    assert!(receipt.leveled_up);
    assert_eq!(data.level, 2);
}

#[test]
fn comercio_sem_duplicar_com_inventario_cheio() {
    let reg = ItemRegistry::new();
    let mut data = VillagerData::new(
        Some(Profession::Smith),
        IVec3::new(0, 40, 0),
        IVec3::new(0, 41, 0),
        IVec3::new(1, 41, 0),
        IVec3::new(0, 40, 0),
    );
    // Inventário cheio de carvão: vender carvão abre espaço? Não para a
    // esmeralda se o custo sair de pilha que continua ocupando slot —
    // aqui o custo esvazia exatamente um slot, então cabe.
    let mut inv = Inventory::new();
    for slot in inv.slots.iter_mut() {
        *slot = Some(stack(&reg, ITEM_COAL, 64));
    }
    inv.slots[0] = Some(stack(&reg, ITEM_COAL, 15));
    let total_before: u32 = inv.slots.iter().flatten().map(|s| s.count as u32).sum();
    let receipt = execute_trade(&mut data, 0, &mut inv, &reg).expect("venda com inventário cheio");
    assert_eq!(receipt.result_item, ITEM_EMERALD);
    assert_eq!(inv.count_plain_item(ITEM_EMERALD), 1);
    let total_after: u32 = inv.slots.iter().flatten().map(|s| s.count as u32).sum();
    assert_eq!(total_after, total_before - 15 + 1, "contagem conserva");

    // Comprar ferramenta (não empilha) sem espaço: recusa sem mexer.
    data.uses = [0; 10];
    let mut full = Inventory::new();
    for slot in full.slots.iter_mut() {
        *slot = Some(stack(&reg, ITEM_COAL, 64));
    }
    // Esmeraldas sobram na pilha: nenhum slot abre para a ferramenta.
    full.slots[0] = Some(stack(&reg, ITEM_EMERALD, 64));
    let before = full.clone();
    assert_eq!(
        execute_trade(&mut data, 1, &mut full, &reg),
        Err(TradeError::NoRoom)
    );
    assert_eq!(full, before, "nada sumiu nem duplicou");
    assert_eq!(data.uses[1], 0, "uso não contou em troca recusada");

    // Com espaço, a ferramenta entra com durabilidade cheia.
    full.slots[1] = None;
    execute_trade(&mut data, 1, &mut full, &reg).expect("comprar picareta");
    assert_eq!(full.count_item(ITEM_IRON_PICKAXE), 1);
    assert_eq!(full.count_plain_item(ITEM_EMERALD), 61);

    // Bibliotecário vende livro; clérigo compra carne podre.
    let mut librarian = VillagerData::new(
        Some(Profession::Librarian),
        IVec3::new(0, 40, 0),
        IVec3::new(0, 41, 0),
        IVec3::new(1, 41, 0),
        IVec3::new(0, 40, 0),
    );
    let mut inv2 = Inventory::new();
    inv2.add(stack(&reg, ITEM_EMERALD, 2), &reg);
    execute_trade(&mut librarian, 1, &mut inv2, &reg).expect("comprar livro");
    assert_eq!(inv2.count_plain_item(ITEM_BOOK), 1);
}

#[test]
fn rotina_dia_noite_fuga_e_golem() {
    let reg = ItemRegistry::new();
    let mut world = flat_world();
    world.set_block(IVec3::new(9, 41, 7), COMPOSTER);
    let player = Vec3::new(30.5, 41.0, 30.5);

    // Noite: aldeão longe da cama volta para casa; perto, dorme.
    let mut mobs = vec![villager_at(Vec3::new(20.5, 41.0, 8.5), Profession::Farmer)];
    let start_x = mobs[0].pos.x;
    for _ in 0..40 {
        update_mobs(&mut mobs, &world, player, true, -0.8, 0.05);
    }
    assert!(mobs[0].pos.x < start_x - 1.0, "voltou em direção à cama");
    assert!(matches!(mobs[0].state, MobState::Home | MobState::Sleep));
    mobs[0].pos = Vec3::new(7.5, 41.0, 7.5);
    update_mobs(&mut mobs, &world, player, true, -0.8, 0.05);
    assert_eq!(mobs[0].state, MobState::Sleep);

    // Dia: passeia/trabalha (não dorme, não foge sem ameaça).
    let mut mobs = vec![villager_at(Vec3::new(8.5, 41.0, 8.5), Profession::Farmer)];
    let mut saw_day_state = false;
    for _ in 0..200 {
        update_mobs(&mut mobs, &world, player, true, 0.8, 0.05);
        if matches!(
            mobs[0].state,
            MobState::Wander | MobState::Work | MobState::Idle
        ) {
            saw_day_state = true;
        }
        assert_ne!(mobs[0].state, MobState::Sleep);
    }
    assert!(saw_day_state);

    // Fuga: zumbi perto faz o aldeão correr para longe dele.
    let mut mobs = vec![
        villager_at(Vec3::new(8.5, 41.0, 8.5), Profession::Farmer),
        Mob::new(MobKind::Zombie, Vec3::new(12.5, 41.0, 8.5), 777),
    ];
    let dist_before = (mobs[0].pos - mobs[1].pos).length();
    update_mobs(&mut mobs, &world, player, true, -0.8, 0.05);
    assert_eq!(mobs[0].state, MobState::Flee);
    for _ in 0..20 {
        update_mobs(&mut mobs, &world, player, true, -0.8, 0.05);
    }
    let dist_after = (mobs[0].pos - mobs[1].pos).length();
    assert!(dist_after > dist_before, "fugiu do zumbi: {dist_before:.1} -> {dist_after:.1}");

    // Golem ataca o zumbi; zumbi mira aldeão mais perto que o jogador.
    let mut golem = Mob::new(MobKind::Golem, Vec3::new(10.5, 41.0, 8.5), 31337);
    golem.home_center = Some(IVec3::new(8, 40, 8));
    let mut mobs = vec![
        golem,
        Mob::new(MobKind::Zombie, Vec3::new(12.0, 41.0, 8.5), 888),
        villager_at(Vec3::new(8.5, 41.0, 12.5), Profession::Smith),
    ];
    let zombie_health = mobs[1].health;
    let mut hit = false;
    for _ in 0..60 {
        let outcome = update_mobs(&mut mobs, &world, player, true, -0.8, 0.05);
        if !outcome.mob_hits.is_empty() {
            apply_mob_hits(&mut mobs, &outcome.mob_hits, &reg);
            hit = true;
        }
        if mobs.iter().find(|m| m.kind == MobKind::Zombie).map(|m| m.health).unwrap_or(0.0)
            < zombie_health
        {
            break;
        }
    }
    assert!(hit, "golem/zumbi trocaram golpes mob→mob");
    let zombie = mobs.iter().find(|m| m.kind == MobKind::Zombie);
    assert!(
        zombie.map(|m| m.health).unwrap_or(0.0) < zombie_health,
        "golem machucou o zumbi"
    );

    // Longe do jogador, aldeão/golem não dão despawn (congelam).
    let mut mobs = vec![villager_at(Vec3::new(8.5, 41.0, 8.5), Profession::Farmer)];
    update_mobs(&mut mobs, &world, Vec3::new(500.0, 41.0, 500.0), true, 0.8, 0.05);
    assert_eq!(mobs.len(), 1, "aldeão persiste longe");
}

#[test]
fn tela_de_comercio_layout_e_clique() {
    let layout = trade_layout(16.0 / 9.0);
    let row = layout.rows[0];
    let center = ((row.0 + row.2) / 2.0, (row.1 + row.3) / 2.0);
    assert_eq!(trade_hit_test(&layout, center), Some(TradeHit::Offer(0)));
    let slot = layout.inventory[0];
    let center = ((slot.0 + slot.2) / 2.0, (slot.1 + slot.3) / 2.0);
    assert_eq!(trade_hit_test(&layout, center), Some(TradeHit::Inventory(0)));
    let offers: Vec<TradeOfferView> = (0..10)
        .map(|i| TradeOfferView {
            cost: SlotView { color: Some([0.9, 0.8, 0.3, 1.0]), count: 20, ..Default::default() },
            result: SlotView { color: Some([0.1, 0.85, 0.42, 1.0]), count: 1, ..Default::default() },
            label: "20 TRIGO = 1 ESMERALDA".to_string(),
            uses: i as u8,
            max_uses: 16,
            locked: i >= 2,
            affordable: i == 0,
        })
        .collect();
    let inventory = [SlotView::default(); 36];
    let verts = build_trade_ui(
        16.0 / 9.0,
        &layout,
        "FAZENDEIRO - NÍVEL 1 NOVATO",
        "XP de comércio 0",
        &offers,
        &inventory,
        None,
        (0.0, 0.0),
    );
    assert!(verts.len() > 1000);
    assert!(verts.iter().all(|v| v.position[0].abs() <= 1.0 && v.position[1].abs() <= 1.0));
}

#[test]
fn save_v11_preserva_aldeoes_e_v10_migra() {
    assert_eq!(SAVE_VERSION, 16);
    let reg = ItemRegistry::new();
    let plan = find_plan();
    let mut world = World::new(SEED);
    world.generate_area(ChunkPos::from_world(plan.center.x, plan.center.z), 3);
    // Construção do jogador dentro da vila: chunk editado preserva.
    let marker = IVec3::new(plan.center.x, plan.center.y + 6, plan.center.z);
    world.set_block(marker, COMPOSTER);

    let mut state = VillageState::default();
    let mut mobs: Vec<Mob> = Vec::new();
    let mut chests: HashMap<IVec3, jogo_voxel::storage::ChestState> = HashMap::new();
    let player = Vec3::new(plan.center.x as f32, plan.center.y as f32 + 1.0, plan.center.z as f32);
    activate_villages(SEED, &world, &mut state, &mut mobs, &mut chests, player, &reg);
    // Comercia com o fazendeiro para gravar nível/usos.
    let farmer_index = mobs
        .iter()
        .position(|m| {
            m.villager.and_then(|v| v.profession) == Some(Profession::Farmer)
        })
        .expect("fazendeiro na vila");
    let mut inv = Inventory::new();
    inv.add(stack(&reg, ITEM_WHEAT, 64), &reg);
    {
        let mut data = mobs[farmer_index].villager.unwrap();
        execute_trade(&mut data, 0, &mut inv, &reg).expect("troca antes de salvar");
        mobs[farmer_index].villager = Some(data);
    }
    let farmer_id = mobs[farmer_index].id;

    let furnaces = HashMap::new();
    let buttons = HashMap::new();
    let enchanting = HashMap::new();
    let anvils = HashMap::new();
    let bytes = game_to_bytes_extras(
        &world,
        None,
        &SaveExtras {
            furnaces: &furnaces,
            chests: &chests,
            button_timers: &buttons,
            enchanting: &enchanting,
            anvils: &anvils,
            tech: None,
            village: Some(VillageSave { state: &state, mobs: &mobs }),
            endgame: None,
        structures: None, brewing: None, wither: None, beacons: None,
        },
    );
    let loaded = game_from_bytes(&bytes).expect("save v11 carrega");
    assert_eq!(loaded.world.get_block(marker), COMPOSTER, "construção preservada");
    assert_eq!(loaded.village_mobs.len(), plan.houses.len() + 1);
    assert_eq!(loaded.village_state.spawned.len(), plan.houses.len() + 1);
    assert_eq!(loaded.village_state.claimed_chests.len(), plan.chests().len());
    let farmer = loaded
        .village_mobs
        .iter()
        .find(|m| m.id == farmer_id)
        .expect("fazendeiro restaurado");
    let data = farmer.villager.expect("dados do aldeão");
    assert_eq!(data.profession, Some(Profession::Farmer));
    assert_eq!(data.uses[0], 1);
    assert_eq!(data.xp, 2);
    assert!(loaded
        .village_mobs
        .iter()
        .any(|m| m.kind == MobKind::Golem));

    // Migração: save v10 montado na mão (extras v10, sem seção de vila)
    // carrega com população vazia nas duas dimensões.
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
    // Extras v10 vazios: fornalhas, baús, botões, mesas, bigornas,
    // máquinas, conduítes, drives, interfaces, CPUs, terminais, cinética
    // = 12 contagens.
    let mut out = Vec::new();
    out.extend_from_slice(b"DVXL");
    out.extend_from_slice(&10u32.to_le_bytes());
    out.extend_from_slice(&SEED.to_le_bytes());
    out.push(0);
    out.extend_from_slice(&0u32.to_le_bytes());
    out.push(0);
    for _ in 0..12 {
        out.extend_from_slice(&0u32.to_le_bytes());
    }
    out.push(1);
    out.extend_from_slice(&0u32.to_le_bytes());
    for _ in 0..12 {
        out.extend_from_slice(&0u32.to_le_bytes());
    }
    let crc = crc32(&out);
    out.extend_from_slice(&crc.to_le_bytes());
    let loaded = game_from_bytes(&out).expect("v10 migra");
    assert!(loaded.village_mobs.is_empty());
    assert!(loaded.village_state.spawned.is_empty());
    assert!(loaded.others[0].village_mobs.is_empty());
}

#[test]
fn telhado_alinhado_apoiado_e_caminho_sem_fosso() {
    // Regressão das fotos de 2026-12-12: telhado desalinhado/flutuando
    // e fosso no caminho da praça.
    use jogo_voxel::block::{shape_boxes, stairs_info, AIR, LOG, SPRUCE_PLANKS, WOOD_SLAB_BOTTOM};
    use std::collections::HashMap;
    let plan = find_plan();
    let map: HashMap<IVec3, BlockId> = plan.placements.iter().copied().collect();
    for house in &plan.houses {
        // Só fazendeiro e casa pequena são 5×5 de parede 3 com o
        // anel clássico; ferraria/biblioteca/igreja/dois andares/L
        // têm telhado próprio do template.
        if !matches!(
            house.template,
            jogo_voxel::village::HouseTemplate::Farmer
                | jogo_voxel::village::HouseTemplate::Small
        ) {
            continue;
        }
        let c = house.center;
        // Telhado em quadril concêntrico: anéis 7x7/5x5/3x3 de escadas
        // subindo para o centro + cumeeira, tudo centrado na casa.
        for (level, r) in [(4, 3), (5, 2), (6, 1)] {
            let mut stairs = 0;
            for dz in -r..=r {
                for dx in -r..=r {
                    let pos = IVec3::new(c.x + dx, c.y + level, c.z + dz);
                    let block = map.get(&pos).copied().unwrap_or(AIR);
                    if dx.abs() == r || dz.abs() == r {
                        // Canto do beiral pode ser viga de tronco.
                        assert!(
                            stairs_info(block).is_some() || block == LOG,
                            "anel do telhado furado em {pos:?}: {block:?}"
                        );
                        if stairs_info(block).is_some() {
                            stairs += 1;
                        }
                    } else {
                        assert!(block == SPRUCE_PLANKS || block == LOG, "forro do telhado em {pos:?}: {block:?}");
                    }
                    // Apoio: anéis superiores assentam no forro/anel de
                    // baixo; o beiral (nível 4, r=3) é overhang de 1
                    // bloco sobre a calçada, preso ao anel das paredes.
                    let below = map
                        .get(&IVec3::new(pos.x, pos.y - 1, pos.z))
                        .copied()
                        .unwrap_or(AIR);
                    if level > 4 || r < 3 {
                        assert!(
                            below != AIR,
                            "bloco de telhado flutuando em {pos:?} (abaixo: ar)"
                        );
                    }
                }
            }
            assert!(stairs >= 4, "anel nível {level} sem escadas");
        }
        assert_eq!(
            map.get(&IVec3::new(c.x, c.y + 7, c.z)).copied(),
            Some(WOOD_SLAB_BOTTOM),
            "cumeeira centrada"
        );
        // Forro fecha o teto do interior.
        assert!(!shape_boxes(map[&IVec3::new(c.x, c.y + 4, c.z)]).is_empty());
    }
    // Caminho: colunas de DIRT_PATH fora da praça/casas têm fundação
    // embaixo e vizinhas ao longo do braço diferem no máximo 1.
    let center = plan.center;
    for (pos, block) in &plan.placements {
        if *block != DIRT_PATH {
            continue;
        }
        let below = map.get(&IVec3::new(pos.x, pos.y - 1, pos.z)).copied();
        assert!(
            below.is_some() && below != Some(AIR),
            "caminho sem fundação em {pos:?}"
        );
    }
    for (axis_x, sign) in [(true, 1), (true, -1), (false, 1), (false, -1)] {
        let mut prev: Option<i32> = None;
        for d in 5..=21 {
            let (x, z) = if axis_x {
                (center.x + sign * d, center.z)
            } else {
                (center.x, center.z + sign * d)
            };
            // A coluna do caminho é a que tem DIRT_PATH com ar acima.
            let y = (-8..=8)
                .map(|dy| center.y + dy)
                .find(|y| map.get(&IVec3::new(x, *y, z)) == Some(&DIRT_PATH));
            if let (Some(y), Some(p)) = (y, prev) {
                assert!((y - p).abs() <= 1, "degrau de caminho >1 em ({x},{z}): {p}->{y}");
            }
            if y.is_some() {
                prev = y;
            }
        }
    }
    // Poço: água no nível do anel e telhadinho apoiado nos postes.
    assert_eq!(map.get(&IVec3::new(center.x, center.y + 1, center.z)).copied(), Some(WATER));
    assert_eq!(
        map.get(&IVec3::new(center.x, center.y + 5, center.z)).copied(),
        Some(WOOD_SLAB_BOTTOM)
    );
    for (dx, dz) in [(-5, -5), (5, -5), (-5, 5), (5, 5)] {
        let lamp = plan
            .placements
            .iter()
            .filter(|(pos, b)| pos.x == center.x + dx && pos.z == center.z + dz && *b == jogo_voxel::block::LANTERN)
            .count();
        assert_eq!(lamp, 1, "poste de lanterna em ({dx},{dz})");
    }
}
