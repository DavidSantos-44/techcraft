//! Testes da rodada de construção/armazenamento/redstone: baú, cama,
//! porta, laje/escada, propagação de redstone, pistão e save v4.

use std::collections::HashMap;

use jogo_voxel::block::{
    door_info, is_bed, piston_info, shape_boxes, slab_info, wire_block, wire_power, AIR, CHEST,
    LEVER_OFF, LEVER_ON, PLANKS, REDSTONE_LAMP_OFF, REDSTONE_LAMP_ON, REDSTONE_TORCH_ON, STONE,
    WOOD_SLAB_BOTTOM, WOOD_SLAB_DOUBLE, WOOD_SLAB_TOP, WOOD_STAIRS,
};
use jogo_voxel::building::{
    bed_exists_near, bed_other_half, bed_spawn, door_other_half, place_bed, place_door,
    slab_placement, toggle_door, try_merge_slab, try_sleep, SleepResult,
};
use jogo_voxel::chunk::{Chunk, ChunkPos};
use jogo_voxel::crafting::{find_recipe, recipes};
use jogo_voxel::hud::{build_chest_ui, chest_hit_test, chest_layout, ChestHit, SlotView};
use jogo_voxel::item::{
    Inventory, ItemRegistry, ItemStack, ITEM_BED, ITEM_CHEST, ITEM_COBBLESTONE, ITEM_LEVER,
    ITEM_PISTON, ITEM_PLANKS, ITEM_REDSTONE, ITEM_REDSTONE_LAMP, ITEM_REDSTONE_TORCH, ITEM_STONE,
    ITEM_STONE_BUTTON, ITEM_STONE_SLAB, ITEM_STONE_STAIRS, ITEM_WOODEN_DOOR, ITEM_WOOD_SLAB,
    ITEM_WOOD_STAIRS, ITEM_WOOL,
};
use jogo_voxel::math::{IVec3, Vec3};
use jogo_voxel::meshing::mesh_chunk;
use jogo_voxel::physics::Player;
use jogo_voxel::redstone::{power_at, Redstone};
use jogo_voxel::save::{game_from_bytes, game_to_bytes_extras, PlayerSave, SaveExtras};
use jogo_voxel::sky::DayCycle;
use jogo_voxel::storage::{shift_transfer, ChestState};
use jogo_voxel::survival::SurvivalState;
use jogo_voxel::world::World;

fn stack(reg: &ItemRegistry, item: jogo_voxel::item::ItemId, count: u8) -> ItemStack {
    ItemStack::new(reg, item, count)
}

/// Mundo plano de laboratório: chão de pedra em y=40, ar acima.
fn flat_world() -> World {
    let mut world = World::new(7);
    for cx in -2..=2 {
        for cz in -2..=2 {
            let mut chunk = Chunk::new(ChunkPos::new(cx, cz));
            for x in 0..16 {
                for z in 0..16 {
                    chunk.set(x, 40, z, STONE);
                }
            }
            chunk.edited = true;
            world.insert_chunk(chunk);
        }
    }
    world
}

fn recipe_output(grid: &[Option<jogo_voxel::item::ItemId>], w: usize, h: usize) -> Option<(jogo_voxel::item::ItemId, u8)> {
    let all = recipes();
    find_recipe(&all, grid, w, h).map(|r| (r.output, r.output_count))
}

#[test]
fn bau_slots_clique_shift_e_receita() {
    let reg = ItemRegistry::new();
    // Receita: anel de 8 tábuas.
    let p = Some(ITEM_PLANKS);
    let n: Option<jogo_voxel::item::ItemId> = None;
    assert_eq!(
        recipe_output(&[p, p, p, p, n, p, p, p, p], 3, 3),
        Some((ITEM_CHEST, 1))
    );

    let mut chest = ChestState::new();
    assert!(chest.is_empty());
    // Adicionar funde com pilha igual e respeita o limite.
    assert!(chest.add(stack(&reg, ITEM_PLANKS, 64), &reg).is_none());
    assert!(chest.add(stack(&reg, ITEM_PLANKS, 10), &reg).is_none());
    assert_eq!(chest.slots[0].unwrap().count, 64);
    assert_eq!(chest.slots[1].unwrap().count, 10);
    // Clique pega, metade com direito, larga de volta.
    let cursor = chest.click_slot(0, None, false, &reg);
    assert_eq!(cursor.unwrap().count, 64);
    let cursor = chest.click_slot(0, cursor, true, &reg);
    assert_eq!(cursor.unwrap().count, 63);
    assert_eq!(chest.slots[0].unwrap().count, 1);
    let cursor = chest.click_slot(2, cursor, false, &reg);
    assert!(cursor.is_none());
    assert_eq!(chest.slots[2].unwrap().count, 63);

    // Shift-clique move a pilha inteira nos dois sentidos; o que não
    // cabe fica onde estava.
    let mut inventory = Inventory::new();
    inventory.slots[0] = Some(stack(&reg, ITEM_STONE, 32));
    assert!(shift_transfer(
        &mut inventory.slots,
        0,
        &mut chest.slots,
        &reg
    ));
    assert!(inventory.slots[0].is_none());
    assert_eq!(chest.slots[3].unwrap().item, ITEM_STONE);
    assert!(shift_transfer(
        &mut chest.slots,
        3,
        &mut inventory.slots,
        &reg
    ));
    assert_eq!(inventory.slots[0].unwrap().count, 32);
    // Baú cheio: nada se move, nada some.
    let mut full = ChestState::new();
    for slot in full.slots.iter_mut() {
        *slot = Some(stack(&reg, ITEM_PLANKS, 64));
    }
    assert!(!shift_transfer(&mut inventory.slots, 0, &mut full.slots, &reg));
    assert_eq!(inventory.slots[0].unwrap().count, 32);

    // Quebrar dropa o conteúdo.
    let contents = chest.take_contents();
    assert_eq!(contents.iter().map(|s| s.count as u32).sum::<u32>(), 64 + 10);
    assert!(chest.is_empty());

    // UI do baú: layout, hit test e geometria.
    let layout = chest_layout(16.0 / 9.0);
    let center = |r: (f32, f32, f32, f32)| ((r.0 + r.2) / 2.0, (r.1 + r.3) / 2.0);
    assert_eq!(chest_hit_test(&layout, center(layout.chest[0])), Some(ChestHit::Chest(0)));
    assert_eq!(
        chest_hit_test(&layout, center(layout.inventory[0])),
        Some(ChestHit::Inventory(0))
    );
    assert_eq!(chest_hit_test(&layout, (0.99, 0.99)), None);
    let views = [SlotView::default(); 27];
    let inv_views = [SlotView::default(); 36];
    let verts = build_chest_ui(16.0 / 9.0, &layout, &views, &inv_views, None, (0.0, 0.0));
    assert!(verts.len() > 100);
}

#[test]
fn cama_colocar_dormir_spawn_e_receita() {
    let reg = ItemRegistry::new();
    let _ = reg;
    // Receita: 3 lã + 3 tábuas.
    let w = Some(ITEM_WOOL);
    let p = Some(ITEM_PLANKS);
    assert_eq!(recipe_output(&[w, w, w, p, p, p], 3, 2), Some((ITEM_BED, 1)));

    let mut world = flat_world();
    let foot = IVec3::new(8, 41, 8);
    // Direção leste (2): cabeça em x+1.
    assert!(place_bed(&mut world, foot, 2));
    assert!(is_bed(world.get_block(foot)));
    assert!(is_bed(world.get_block(IVec3::new(9, 41, 8))));
    assert_eq!(bed_other_half(&world, foot), Some(IVec3::new(9, 41, 8)));
    // Não coloca por cima de bloco nem sem apoio.
    assert!(!place_bed(&mut world, foot, 2));
    assert!(!place_bed(&mut world, IVec3::new(8, 45, 8), 2));
    // Spawn é o centro do pé, em cima da cama; cama existe perto dele.
    let spawn = bed_spawn(&world, IVec3::new(9, 41, 8)).expect("spawn da cama");
    assert_eq!(spawn.x, 8.5);
    assert!(bed_exists_near(&world, spawn));
    assert!(!bed_exists_near(&world, Vec3::new(30.5, 41.0, 30.5)));

    // Dormir: de dia não, de noite com monstro não, de noite limpa sim
    // e acorda de manhã.
    let mut day = DayCycle { time_of_day: 0.25, ..DayCycle::default() };
    assert_eq!(try_sleep(&mut day, false), SleepResult::Daytime);
    day.time_of_day = 0.75; // meia-noite
    assert_eq!(try_sleep(&mut day, true), SleepResult::MonstersNearby);
    assert_eq!(day.time_of_day, 0.75);
    assert_eq!(try_sleep(&mut day, false), SleepResult::Slept);
    assert!(day.is_day(), "acordou de manhã: {}", day.time_of_day);
}

#[test]
fn porta_colocar_abrir_fechar_colisao_e_receita() {
    let p = Some(ITEM_PLANKS);
    let n: Option<jogo_voxel::item::ItemId> = None;
    assert_eq!(
        recipe_output(&[p, p, p, p, p, p], 2, 3),
        Some((ITEM_WOODEN_DOOR, 3))
    );
    let _ = n;

    let mut world = flat_world();
    let lower = IVec3::new(8, 41, 8);
    assert!(place_door(&mut world, lower, 0)); // virada para o norte
    let upper = IVec3::new(8, 42, 8);
    assert_eq!(door_info(world.get_block(lower)), Some((false, false, 0)));
    assert_eq!(door_info(world.get_block(upper)), Some((true, false, 0)));
    assert_eq!(door_other_half(&world, upper), Some(lower));
    // Sem apoio / sem espaço não coloca.
    assert!(!place_door(&mut world, IVec3::new(8, 45, 8), 0));
    assert!(!place_door(&mut world, lower, 0));

    // Fechada colide (painel fino na borda norte); aberta gira e libera
    // a passagem pelo meio da célula.
    let closed = world.collision_boxes(lower);
    assert_eq!(closed.len(), 1);
    assert!(closed[0].max.z - closed[0].min.z < 0.25, "painel fino");
    assert_eq!(toggle_door(&mut world, upper), Some(true));
    assert_eq!(door_info(world.get_block(lower)), Some((false, true, 0)));
    let open = world.collision_boxes(lower);
    assert!(open[0].max.x - open[0].min.x < 0.25, "aberta encosta na lateral");
    assert_eq!(toggle_door(&mut world, lower), Some(false));

    // Jogador atravessa a porta aberta e é barrado pela fechada.
    let mut player = Player::new(Vec3::new(8.5, 41.0, 10.5));
    player.yaw = 0.0; // olhando para -Z (a porta está em z=8)
    for _ in 0..60 {
        player.update(&world, Vec3::new(0.0, 0.0, -1.0), false, false, 1.0 / 60.0);
    }
    assert!(player.pos.z > 8.4, "porta fechada barrou: z={}", player.pos.z);
    toggle_door(&mut world, lower);
    for _ in 0..90 {
        player.update(&world, Vec3::new(0.0, 0.0, -1.0), false, false, 1.0 / 60.0);
    }
    assert!(player.pos.z < 7.5, "porta aberta deixou passar: z={}", player.pos.z);
}

#[test]
fn laje_escada_forma_colocacao_e_degrau() {
    let p = Some(ITEM_PLANKS);
    let st = Some(ITEM_STONE);
    let c = Some(ITEM_COBBLESTONE);
    let n: Option<jogo_voxel::item::ItemId> = None;
    assert_eq!(recipe_output(&[p, p, p], 3, 1), Some((ITEM_WOOD_SLAB, 6)));
    assert_eq!(recipe_output(&[st, st, st], 3, 1), Some((ITEM_STONE_SLAB, 6)));
    assert_eq!(
        recipe_output(&[p, n, n, p, p, n, p, p, p], 3, 3),
        Some((ITEM_WOOD_STAIRS, 4))
    );
    assert_eq!(
        recipe_output(&[c, n, n, c, c, n, c, c, c], 3, 3),
        Some((ITEM_STONE_STAIRS, 4))
    );

    // Colocação da laje pela face/altura do clique.
    assert_eq!(slab_placement(1, 0.9), 0);
    assert_eq!(slab_placement(-1, 0.1), 1);
    assert_eq!(slab_placement(0, 0.8), 1);
    assert_eq!(slab_placement(0, 0.2), 0);

    let mut world = flat_world();
    let pos = IVec3::new(8, 41, 8);
    world.set_block(pos, WOOD_SLAB_BOTTOM);
    // Fundir clicando no topo vira dupla; clicar embaixo não funde.
    assert!(!try_merge_slab(&mut world, pos, false, -1, 0.1));
    assert!(try_merge_slab(&mut world, pos, false, 1, 0.9));
    assert_eq!(world.get_block(pos), WOOD_SLAB_DOUBLE);
    assert_eq!(slab_info(world.get_block(pos)), Some((false, 2)));
    // Laje de cima: forma na metade superior.
    world.set_block(pos, WOOD_SLAB_TOP);
    let boxes = shape_boxes(WOOD_SLAB_TOP);
    assert_eq!(boxes[0].0[1], 0.5);

    // Auto-step: jogador sobe laje e escada andando, sem pular.
    world.set_block(pos, WOOD_SLAB_BOTTOM);
    let mut player = Player::new(Vec3::new(8.5, 41.0, 10.5));
    for _ in 0..90 {
        player.update(&world, Vec3::new(0.0, 0.0, -1.0), false, false, 1.0 / 60.0);
    }
    assert!(player.pos.z < 7.5, "atravessou a laje: z={}", player.pos.z);

    // Escada virada para o norte sobe para o norte; jogador sobe nela.
    world.set_block(pos, WOOD_STAIRS); // direção 0 = norte
    let mut player = Player::new(Vec3::new(8.5, 41.0, 10.5));
    let mut max_y = 41.0f32;
    for _ in 0..90 {
        player.update(&world, Vec3::new(0.0, 0.0, -1.0), false, false, 1.0 / 60.0);
        max_y = max_y.max(player.pos.y);
    }
    assert!(max_y >= 41.9, "subiu a escada até o topo: y={max_y}");
    assert!(player.pos.z < 7.5, "passou da escada: z={}", player.pos.z);

    // Meshing de forma especial gera faces (não some no greedy).
    let chunk = world.chunk(ChunkPos::new(0, 0)).unwrap();
    let mesh = mesh_chunk(chunk, &world.registry, |p| world.get_block(p), |p| world.get_light(p));
    assert!(mesh.quad_count() > 0);
}

#[test]
fn redstone_propagacao_queda_fontes_e_saidas() {
    // Receitas básicas.
    let r = Some(ITEM_REDSTONE);
    let s = Some(jogo_voxel::item::ITEM_STICK);
    assert_eq!(recipe_output(&[r, s], 1, 2), Some((ITEM_REDSTONE_TORCH, 1)));
    assert_eq!(
        recipe_output(&[s, Some(ITEM_COBBLESTONE)], 1, 2),
        Some((ITEM_LEVER, 1))
    );
    assert_eq!(
        recipe_output(&[Some(ITEM_STONE)], 1, 1),
        Some((ITEM_STONE_BUTTON, 1))
    );
    let _ = (ITEM_PISTON, ITEM_REDSTONE_LAMP);

    let mut world = flat_world();
    let mut redstone = Redstone::new();
    // Linha: alavanca em x=2, fio de x=3 até x=20, lâmpada em x=21.
    let lever = IVec3::new(2, 41, 8);
    world.set_block(lever, LEVER_OFF);
    for x in 3..=20 {
        world.set_block(IVec3::new(x, 41, 8), wire_block(0));
    }
    let lamp = IVec3::new(21, 41, 8);
    world.set_block(lamp, REDSTONE_LAMP_OFF);
    redstone.notify(lever);
    for _ in 0..10 {
        redstone.tick(&mut world, 0.05);
    }
    assert_eq!(world.get_block(lamp), REDSTONE_LAMP_OFF, "desligada sem sinal");

    // Liga a alavanca: fio recebe 15 e cai 1 por bloco; a lâmpada no fim
    // de 18 fios não acende (sinal morre antes).
    assert_eq!(redstone.toggle_lever(&mut world, lever), Some(true));
    assert_eq!(world.get_block(lever), LEVER_ON);
    for _ in 0..10 {
        redstone.tick(&mut world, 0.05);
    }
    assert_eq!(wire_power(world.get_block(IVec3::new(3, 41, 8))), Some(15));
    assert_eq!(wire_power(world.get_block(IVec3::new(4, 41, 8))), Some(14));
    assert_eq!(wire_power(world.get_block(IVec3::new(17, 41, 8))), Some(1));
    assert_eq!(wire_power(world.get_block(IVec3::new(18, 41, 8))), Some(0));
    assert_eq!(world.get_block(lamp), REDSTONE_LAMP_OFF);
    assert_eq!(power_at(&world, IVec3::new(3, 42, 8)), 15);

    // Lâmpada perto da fonte acende e apaga junto.
    let lamp2 = IVec3::new(5, 41, 9);
    world.set_block(lamp2, REDSTONE_LAMP_OFF);
    redstone.notify(lamp2);
    for _ in 0..10 {
        redstone.tick(&mut world, 0.05);
    }
    assert_eq!(world.get_block(lamp2), REDSTONE_LAMP_ON);
    assert_eq!(redstone.toggle_lever(&mut world, lever), Some(false));
    for _ in 0..10 {
        redstone.tick(&mut world, 0.05);
    }
    assert_eq!(wire_power(world.get_block(IVec3::new(3, 41, 8))), Some(0));
    assert_eq!(world.get_block(lamp2), REDSTONE_LAMP_OFF);

    // Tocha de redstone é fonte constante de 15.
    let torch = IVec3::new(2, 41, 12);
    world.set_block(torch, REDSTONE_TORCH_ON);
    world.set_block(IVec3::new(3, 41, 12), wire_block(0));
    redstone.notify(torch);
    for _ in 0..10 {
        redstone.tick(&mut world, 0.05);
    }
    assert_eq!(wire_power(world.get_block(IVec3::new(3, 41, 12))), Some(15));

    // Botão: aperta, acende a lâmpada vizinha e desliga sozinho em 1 s.
    let button = IVec3::new(2, 41, 14);
    let lamp3 = IVec3::new(3, 41, 14);
    world.set_block(button, jogo_voxel::block::BUTTON_OFF);
    world.set_block(lamp3, REDSTONE_LAMP_OFF);
    assert!(redstone.press_button(&mut world, button));
    for _ in 0..5 {
        redstone.tick(&mut world, 0.05);
    }
    assert_eq!(world.get_block(lamp3), REDSTONE_LAMP_ON);
    for _ in 0..30 {
        redstone.tick(&mut world, 0.05);
    }
    assert_eq!(world.get_block(button), jogo_voxel::block::BUTTON_OFF);
    assert_eq!(world.get_block(lamp3), REDSTONE_LAMP_OFF);
    assert_eq!(redstone.pending(), 0, "fila drenou, sem loop infinito");
}

#[test]
fn redstone_pistao_empurra_e_recolhe() {
    let mut world = flat_world();
    let mut redstone = Redstone::new();
    // Pistão virado para leste (2), pedra na frente, alavanca atrás.
    let piston = IVec3::new(8, 41, 8);
    let stone = IVec3::new(9, 41, 8);
    let beyond = IVec3::new(10, 41, 8);
    let lever = IVec3::new(7, 41, 8);
    world.set_block(piston, jogo_voxel::block::piston_block(0, 2));
    world.set_block(stone, STONE);
    world.set_block(lever, LEVER_OFF);
    redstone.notify(piston);
    for _ in 0..10 {
        redstone.tick(&mut world, 0.05);
    }
    assert_eq!(piston_info(world.get_block(piston)), Some((0, 2)));

    redstone.toggle_lever(&mut world, lever);
    for _ in 0..10 {
        redstone.tick(&mut world, 0.05);
    }
    assert_eq!(piston_info(world.get_block(piston)), Some((1, 2)), "estendeu");
    assert_eq!(piston_info(world.get_block(stone)), Some((2, 2)), "cabeça na frente");
    assert_eq!(world.get_block(beyond), STONE, "pedra empurrada 1 bloco");

    // Desliga: recolhe a cabeça, a pedra fica onde foi empurrada.
    redstone.toggle_lever(&mut world, lever);
    for _ in 0..10 {
        redstone.tick(&mut world, 0.05);
    }
    assert_eq!(piston_info(world.get_block(piston)), Some((0, 2)));
    assert!(world.get_block(stone).is_air());
    assert_eq!(world.get_block(beyond), STONE);

    // Bloqueado (pedra contra parede de bedrock): não estende.
    world.set_block(IVec3::new(11, 41, 8), jogo_voxel::block::BEDROCK);
    world.set_block(stone, STONE);
    // Empurra a pedra de x=10 de volta? Não: coloca outra em x=9 e a de
    // x=10 encosta no bedrock de x=11, então não há para onde empurrar.
    redstone.toggle_lever(&mut world, lever);
    for _ in 0..10 {
        redstone.tick(&mut world, 0.05);
    }
    assert_eq!(piston_info(world.get_block(piston)), Some((0, 2)), "bloqueado não estende");
    assert_eq!(world.get_block(stone), STONE);
}

#[test]
fn redstone_orcamento_por_tick() {
    let mut world = flat_world();
    let mut redstone = Redstone::new();
    redstone.budget_per_tick = 4;
    let lever = IVec3::new(2, 41, 8);
    world.set_block(lever, LEVER_OFF);
    for x in 3..=17 {
        world.set_block(IVec3::new(x, 41, 8), wire_block(0));
    }
    redstone.toggle_lever(&mut world, lever);
    // Um tick só não propaga a linha inteira (orçamento), mas a fila
    // continua nos ticks seguintes até convergir e drenar.
    redstone.tick(&mut world, 0.05);
    assert!(redstone.pending() > 0, "sobrou trabalho para o próximo tick");
    for _ in 0..200 {
        redstone.tick(&mut world, 0.05);
        if redstone.pending() == 0 {
            break;
        }
    }
    assert_eq!(redstone.pending(), 0);
    assert_eq!(wire_power(world.get_block(IVec3::new(17, 41, 8))), Some(1));
}

#[test]
fn save_v4_baus_botoes_e_migracao_v3() {
    let reg = ItemRegistry::new();
    let mut world = flat_world();
    // Baú com conteúdo, fio energizado e botão apertado no mundo.
    let chest_pos = IVec3::new(8, 41, 8);
    world.set_block(chest_pos, CHEST);
    world.set_block(IVec3::new(10, 41, 8), wire_block(13));
    world.set_block(IVec3::new(11, 41, 8), REDSTONE_LAMP_ON);
    let mut chest = ChestState::new();
    chest.slots[0] = Some(stack(&reg, ITEM_PLANKS, 64));
    chest.slots[26] = Some(stack(&reg, ITEM_REDSTONE, 7));
    let mut chests = HashMap::new();
    chests.insert(chest_pos, chest);
    let furnaces = HashMap::new();
    let mut buttons = HashMap::new();
    buttons.insert(IVec3::new(12, 41, 8), 0.6f32);
    let player = PlayerSave::new(
        Vec3::new(8.5, 41.0, 10.5),
        0.0,
        0.0,
        Vec3::new(8.5, 41.6, 8.5),
        SurvivalState::new(),
    );
    let bytes = game_to_bytes_extras(
        &world,
        Some(&player),
        &SaveExtras { furnaces: &furnaces, chests: &chests, button_timers: &buttons, enchanting: &HashMap::new(), anvils: &HashMap::new(), tech: None, village: None, endgame: None, structures: None, brewing: None, wither: None, beacons: None },
    );
    let loaded = game_from_bytes(&bytes).expect("save v4 carrega");
    let loaded_chest = loaded.chests.get(&chest_pos).expect("baú no save");
    assert_eq!(loaded_chest.slots[0].unwrap().count, 64);
    assert_eq!(loaded_chest.slots[26].unwrap().item, ITEM_REDSTONE);
    assert_eq!(loaded.button_timers.get(&IVec3::new(12, 41, 8)), Some(&0.6));
    // Estado de redstone persiste na variante do bloco.
    assert_eq!(wire_power(loaded.world.get_block(IVec3::new(10, 41, 8))), Some(13));
    assert_eq!(loaded.world.get_block(IVec3::new(11, 41, 8)), REDSTONE_LAMP_ON);
    assert_eq!(loaded.world.get_block(chest_pos), CHEST);

    // Migração: save v3 (sem baús/botões, slot no formato antigo de
    // 5 bytes) continua carregando. Monta um v3 mínimo à mão.
    let mut v3_body = Vec::new();
    v3_body.extend_from_slice(b"DVXL");
    v3_body.extend_from_slice(&3u32.to_le_bytes());
    v3_body.extend_from_slice(&777u64.to_le_bytes()); // seed
    v3_body.extend_from_slice(&0u32.to_le_bytes()); // chunks
    v3_body.push(1); // tem jogador
    v3_body.push(0); // survival
    for v in [20.0f32, 20.0, 5.0, 8.5, 41.0, 8.5, 0.0, 0.0, 8.5, 41.0, 8.5] {
        v3_body.extend_from_slice(&v.to_le_bytes());
    }
    v3_body.push(0); // slot selecionado
    for i in 0..36 {
        if i == 0 {
            v3_body.extend_from_slice(&ITEM_PLANKS.0.to_le_bytes());
            v3_body.push(12);
            v3_body.extend_from_slice(&0xFFFFu16.to_le_bytes());
        } else {
            v3_body.extend_from_slice(&0u16.to_le_bytes());
            v3_body.push(0);
            v3_body.extend_from_slice(&0xFFFFu16.to_le_bytes());
        }
    }
    for v in [5u32, 10, 100] {
        v3_body.extend_from_slice(&v.to_le_bytes()); // XP nível/pontos/total
    }
    v3_body.extend_from_slice(&0u32.to_le_bytes()); // fornalhas
    let crc = {
        // Mesmo CRC32 do save.rs, recalculado aqui para o teste.
        let mut crc = 0xFFFF_FFFFu32;
        for &b in &v3_body {
            crc ^= b as u32;
            for _ in 0..8 {
                crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
            }
        }
        !crc
    };
    v3_body.extend_from_slice(&crc.to_le_bytes());
    let loaded_v3 = game_from_bytes(&v3_body).expect("save v3 migra");
    assert!(loaded_v3.chests.is_empty());
    assert!(loaded_v3.button_timers.is_empty());
    assert!(loaded_v3.enchanting.is_empty());
    let player_v3 = loaded_v3.player.expect("jogador v3");
    assert_eq!(player_v3.survival.experience.level, 5);
    assert_eq!(player_v3.survival.inventory.slots[0].unwrap().count, 12);
    assert!(player_v3.survival.armor.iter().all(|a| a.is_none()));
    let _ = AIR;
    let _ = PLANKS;
}
