//! Testes do núcleo de survival: itens/inventário, quebra com ferramenta,
//! crafting, vida/fome/queda, drops no mundo, HUD e save com jogador.

use jogo_voxel::block::{
    BlockRegistry, COAL_ORE, CRAFTING_TABLE, DIAMOND_ORE, DIRT, FURNACE, GRASS, LEAVES, LOG,
    PLANKS, STONE, TORCH,
};
use jogo_voxel::crafting::{find_recipe, recipes, CraftingGrid};
use jogo_voxel::drops::{update_drops, DroppedItem};
use jogo_voxel::hud::{
    build_inventory_ui, build_survival_hud, inventory_hit_test, inventory_layout, SlotView,
    UiHit,
};
use jogo_voxel::item::{
    Inventory, ItemRegistry, ItemStack, ITEM_APPLE, ITEM_COAL, ITEM_COBBLESTONE,
    ITEM_CRAFTING_TABLE, ITEM_DIAMOND, ITEM_DIRT, ITEM_FURNACE, ITEM_LOG, ITEM_PLANKS,
    ITEM_STICK, ITEM_STONE_PICKAXE, ITEM_TORCH, ITEM_WOODEN_PICKAXE,
};
use jogo_voxel::math::{IVec3, Vec3};
use jogo_voxel::save::{game_from_bytes, game_to_bytes, PlayerSave};
use jogo_voxel::survival::{
    block_drop, break_time, can_harvest, damage_held_tool, fall_damage, Breaking, GameMode,
    SurvivalState,
};
use jogo_voxel::world::World;

fn stack(reg: &ItemRegistry, item: jogo_voxel::item::ItemId, count: u8) -> ItemStack {
    ItemStack::new(reg, item, count)
}

#[test]
fn inventario_funde_respeita_limite_e_sobra() {
    let reg = ItemRegistry::new();
    let mut inv = Inventory::new();
    assert!(inv.add(stack(&reg, ITEM_DIRT, 60), &reg).is_none());
    assert!(inv.add(stack(&reg, ITEM_DIRT, 10), &reg).is_none());
    // 64 no primeiro slot, 6 no segundo.
    assert_eq!(inv.slots[0].unwrap().count, 64);
    assert_eq!(inv.slots[1].unwrap().count, 6);
    assert_eq!(inv.count_item(ITEM_DIRT), 70);

    // Ferramenta não empilha: cada uma ocupa um slot.
    let mut inv2 = Inventory::new();
    assert!(inv2.add(stack(&reg, ITEM_WOODEN_PICKAXE, 1), &reg).is_none());
    assert!(inv2.add(stack(&reg, ITEM_WOODEN_PICKAXE, 1), &reg).is_none());
    assert!(inv2.slots[0].is_some() && inv2.slots[1].is_some());

    // Inventário cheio devolve o que não coube.
    let mut full = Inventory::new();
    for _ in 0..36 {
        assert!(full.add(stack(&reg, ITEM_DIRT, 64), &reg).is_none());
    }
    let leftover = full.add(stack(&reg, ITEM_LOG, 5), &reg).expect("não cabe");
    assert_eq!(leftover.count, 5);
    assert_eq!(full.room_for(&stack(&reg, ITEM_LOG, 5), &reg), 0);
}

#[test]
fn clique_no_slot_pega_larga_funde_e_troca() {
    let reg = ItemRegistry::new();
    let mut inv = Inventory::new();
    inv.slots[0] = Some(stack(&reg, ITEM_DIRT, 40));

    // Pega a pilha inteira e larga em outro slot.
    let cursor = inv.click_slot(0, None, false, &reg);
    assert_eq!(cursor.unwrap().count, 40);
    assert!(inv.slots[0].is_none());
    let cursor = inv.click_slot(10, cursor, false, &reg);
    assert!(cursor.is_none());
    assert_eq!(inv.slots[10].unwrap().count, 40);

    // Botão direito pega metade, larga de 1 em 1.
    let cursor = inv.click_slot(10, None, true, &reg);
    assert_eq!(cursor.unwrap().count, 20);
    assert_eq!(inv.slots[10].unwrap().count, 20);
    let cursor = inv.click_slot(11, cursor, true, &reg);
    assert_eq!(inv.slots[11].unwrap().count, 1);
    assert_eq!(cursor.unwrap().count, 19);

    // Funde no mesmo item até o limite, sobra volta pro cursor.
    inv.slots[12] = Some(stack(&reg, ITEM_DIRT, 60));
    let cursor = inv.click_slot(12, cursor, false, &reg);
    assert_eq!(inv.slots[12].unwrap().count, 64);
    assert_eq!(cursor.unwrap().count, 15);

    // Item diferente troca.
    inv.slots[13] = Some(stack(&reg, ITEM_LOG, 3));
    let cursor = inv.click_slot(13, cursor, false, &reg);
    assert_eq!(inv.slots[13].unwrap().item, ITEM_DIRT);
    assert_eq!(cursor.unwrap().item, ITEM_LOG);
}

#[test]
fn quebra_tempo_ferramenta_e_drop_de_minerio() {
    let blocks = BlockRegistry::new();
    let reg = ItemRegistry::new();
    let stone = blocks.get(STONE);
    let hand = break_time(stone, None, &reg, GameMode::Survival).unwrap();
    let wood = break_time(
        stone,
        Some(stack(&reg, ITEM_WOODEN_PICKAXE, 1)),
        &reg,
        GameMode::Survival,
    )
    .unwrap();
    let stone_pick = break_time(
        stone,
        Some(stack(&reg, ITEM_STONE_PICKAXE, 1)),
        &reg,
        GameMode::Survival,
    )
    .unwrap();
    // Pedra: mão lenta sem drop, picareta acelera por tier.
    assert!(hand > wood && wood > stone_pick);
    assert!(!can_harvest(stone, None, &reg));
    assert!(block_drop(stone, IVec3::new(0, 40, 0), None, &reg).is_none());
    let drop = block_drop(
        stone,
        IVec3::new(0, 40, 0),
        Some(stack(&reg, ITEM_WOODEN_PICKAXE, 1)),
        &reg,
    )
    .unwrap();
    assert_eq!(drop.item, ITEM_COBBLESTONE);

    // Carvão colhe com picareta de madeira; diamante exige ferro.
    let coal = blocks.get(COAL_ORE);
    assert_eq!(
        block_drop(coal, IVec3::new(1, 20, 1), Some(stack(&reg, ITEM_WOODEN_PICKAXE, 1)), &reg)
            .unwrap()
            .item,
        ITEM_COAL
    );
    let diamond = blocks.get(DIAMOND_ORE);
    assert!(block_drop(
        diamond,
        IVec3::new(1, 5, 1),
        Some(stack(&reg, ITEM_STONE_PICKAXE, 1)),
        &reg
    )
    .is_none());
    assert_eq!(
        block_drop(
            diamond,
            IVec3::new(1, 5, 1),
            Some(stack(&reg, jogo_voxel::item::ITEM_IRON_PICKAXE, 1)),
            &reg
        )
        .unwrap()
        .item,
        ITEM_DIAMOND
    );

    // Grama dropa terra; tronco quebra na mão; tocha é instantânea;
    // bedrock é inquebrável no survival e instantânea no criativo.
    assert_eq!(
        block_drop(blocks.get(GRASS), IVec3::new(0, 40, 0), None, &reg).unwrap().item,
        ITEM_DIRT
    );
    assert_eq!(
        block_drop(blocks.get(LOG), IVec3::new(0, 40, 0), None, &reg).unwrap().item,
        ITEM_LOG
    );
    assert_eq!(break_time(blocks.get(TORCH), None, &reg, GameMode::Survival), Some(0.0));
    assert_eq!(
        break_time(blocks.get(jogo_voxel::block::BEDROCK), None, &reg, GameMode::Survival),
        None
    );
    assert_eq!(
        break_time(blocks.get(jogo_voxel::block::BEDROCK), None, &reg, GameMode::Creative),
        Some(0.0)
    );
    let _ = LEAVES;
    let _ = DIRT;
}

#[test]
fn quebra_progressiva_e_durabilidade() {
    let blocks = BlockRegistry::new();
    let reg = ItemRegistry::new();
    let mut breaking = Breaking::default();
    let pos = IVec3::new(3, 40, 3);
    // Tronco na mão: 2.0 * 1.5 = 3 s.
    assert!(!breaking.advance(pos, LOG, blocks.get(LOG), None, &reg, GameMode::Survival, 1.0));
    assert!(breaking.progress > 0.3 && breaking.progress < 0.4);
    // Trocar de alvo zera.
    assert!(!breaking.advance(
        IVec3::new(4, 40, 3),
        LOG,
        blocks.get(LOG),
        None,
        &reg,
        GameMode::Survival,
        0.1
    ));
    assert!(breaking.progress < 0.1);
    // Segurar até o fim quebra.
    let mut broke = false;
    for _ in 0..40 {
        if breaking.advance(pos, LOG, blocks.get(LOG), None, &reg, GameMode::Survival, 0.1) {
            broke = true;
            break;
        }
    }
    assert!(broke);

    // Durabilidade gasta e a ferramenta some ao chegar a zero.
    let mut state = SurvivalState::new();
    state.inventory.slots[0] = Some(stack(&reg, ITEM_WOODEN_PICKAXE, 1));
    let before = state.inventory.slots[0].unwrap().durability.unwrap();
    assert!(!damage_held_tool(&mut state, &reg));
    assert_eq!(state.inventory.slots[0].unwrap().durability.unwrap(), before - 1);
    state.inventory.slots[0].as_mut().unwrap().durability = Some(1);
    assert!(damage_held_tool(&mut state, &reg));
    assert!(state.inventory.slots[0].is_none());
}

#[test]
fn crafting_receitas_basicas_e_grade() {
    let reg = ItemRegistry::new();
    let all = recipes();

    // Tábuas sem forma: 1 tronco em qualquer célula do 2x2.
    let mut grid = CraftingGrid::new(2, 2);
    grid.cells[3] = Some(stack(&reg, ITEM_LOG, 2));
    let out = grid.preview(&all, &reg).unwrap();
    assert_eq!((out.item, out.count), (ITEM_PLANKS, 4));
    let out = grid.craft_once(&all, &reg).unwrap();
    assert_eq!(out.count, 4);
    assert_eq!(grid.cells[3].unwrap().count, 1, "consumiu só 1 tronco");

    // Gravetos, bancada e tochas no 2x2.
    let mut grid = CraftingGrid::new(2, 2);
    grid.cells[0] = Some(stack(&reg, ITEM_PLANKS, 1));
    grid.cells[2] = Some(stack(&reg, ITEM_PLANKS, 1));
    assert_eq!(grid.preview(&all, &reg).unwrap().item, ITEM_STICK);

    let mut grid = CraftingGrid::new(2, 2);
    for cell in grid.cells.iter_mut() {
        *cell = Some(stack(&reg, ITEM_PLANKS, 1));
    }
    assert_eq!(grid.preview(&all, &reg).unwrap().item, ITEM_CRAFTING_TABLE);

    let mut grid = CraftingGrid::new(2, 2);
    grid.cells[0] = Some(stack(&reg, ITEM_COAL, 1));
    grid.cells[2] = Some(stack(&reg, ITEM_STICK, 1));
    let out = grid.preview(&all, &reg).unwrap();
    assert_eq!((out.item, out.count), (ITEM_TORCH, 4));

    // Picareta não cabe no 2x2; cabe na bancada 3x3. Fornalha idem.
    let pickaxe_grid: Vec<Option<jogo_voxel::item::ItemId>> = vec![
        Some(ITEM_PLANKS), Some(ITEM_PLANKS), Some(ITEM_PLANKS),
        None, Some(ITEM_STICK), None,
        None, Some(ITEM_STICK), None,
    ];
    assert!(find_recipe(&all, &pickaxe_grid, 3, 3).is_some());
    let mut grid = CraftingGrid::new(3, 3);
    for (i, item) in pickaxe_grid.iter().enumerate() {
        grid.cells[i] = item.map(|id| stack(&reg, id, 1));
    }
    let out = grid.craft_once(&all, &reg).unwrap();
    assert_eq!(out.item, ITEM_WOODEN_PICKAXE);
    assert_eq!(out.durability, Some(59));
    assert!(grid.cells.iter().all(|c| c.is_none()));

    let mut grid = CraftingGrid::new(3, 3);
    for i in [0, 1, 2, 3, 5, 6, 7, 8] {
        grid.cells[i] = Some(stack(&reg, ITEM_COBBLESTONE, 1));
    }
    assert_eq!(grid.preview(&all, &reg).unwrap().item, ITEM_FURNACE);

    // Machado espelhado também casa; grade errada não produz nem consome.
    let mirrored: Vec<Option<jogo_voxel::item::ItemId>> = vec![
        Some(ITEM_PLANKS), Some(ITEM_PLANKS), None,
        Some(ITEM_STICK), Some(ITEM_PLANKS), None,
        Some(ITEM_STICK), None, None,
    ];
    assert!(find_recipe(&all, &mirrored, 3, 3).is_some());
    let mut grid = CraftingGrid::new(2, 2);
    grid.cells[0] = Some(stack(&reg, ITEM_DIRT, 1));
    assert!(grid.craft_once(&all, &reg).is_none());
    assert_eq!(grid.cells[0].unwrap().count, 1);
    let _ = (CRAFTING_TABLE, FURNACE, PLANKS);
}

#[test]
fn vida_fome_comer_queda_e_morte() {
    let reg = ItemRegistry::new();
    let mut state = SurvivalState::new();
    assert_eq!((state.health, state.hunger), (20.0, 20.0));

    // Exaustão drena saturação antes da fome.
    state.add_exhaustion(8.0);
    assert_eq!(state.saturation, 3.0);
    assert_eq!(state.hunger, 20.0);
    state.add_exhaustion(40.0);
    assert!(state.hunger < 20.0);

    // Comer maçã restaura fome; de barriga cheia não come.
    state.hunger = 10.0;
    state.inventory.slots[0] = Some(stack(&reg, ITEM_APPLE, 2));
    assert!(state.eat_selected(&reg));
    assert_eq!(state.hunger, 14.0);
    assert_eq!(state.inventory.slots[0].unwrap().count, 1);
    state.hunger = 20.0;
    assert!(!state.eat_selected(&reg));

    // Regeneração lenta com fome alta sem saturação; sem fome, para em 1.
    state.health = 10.0;
    state.hunger = 20.0;
    state.saturation = 0.0;
    state.tick(4.0);
    assert_eq!(state.health, 11.0);
    state.hunger = 0.0;
    state.health = 2.0;
    state.tick(4.0);
    assert_eq!(state.health, 1.0);
    state.tick(40.0);
    assert_eq!(state.health, 1.0, "fome sozinha não mata nesta fase");
    assert!(!state.can_sprint());

    // Dano de queda no modelo clássico.
    assert_eq!(fall_damage(3.0), 0.0);
    assert_eq!(fall_damage(3.5), 0.0);
    assert_eq!(fall_damage(10.0), 7.0);
    assert!(fall_damage(30.0) >= 20.0);

    // Morte dropa tudo e respawna cheio; criativo não toma dano.
    state.inventory.slots[1] = Some(stack(&reg, ITEM_DIRT, 12));
    assert!(state.damage(5.0));
    let drops = state.die_and_respawn();
    assert_eq!(drops.len(), 2);
    assert_eq!((state.health, state.hunger), (20.0, 20.0));
    assert!(state.inventory.slots.iter().all(|s| s.is_none()));
    state.mode = GameMode::Creative;
    assert!(!state.damage(100.0));
    assert_eq!(state.health, 20.0);
}

#[test]
fn drop_cai_pousa_e_coleta_parcial() {
    let reg = ItemRegistry::new();
    let mut world = World::new(7);
    world.generate_area(jogo_voxel::chunk::ChunkPos::new(0, 0), 1);
    let ground = world.surface_height(8, 8);
    let player = Vec3::new(8.5, ground as f32 + 1.0, 8.5);

    // Drop acima do jogador cai e é coletado ao encostar.
    let mut inv = Inventory::new();
    let mut drops = vec![DroppedItem::new(
        stack(&reg, ITEM_DIRT, 5),
        player + Vec3::new(0.0, 3.0, 0.0),
        Vec3::ZERO,
    )];
    let mut collected = 0;
    for _ in 0..200 {
        collected += update_drops(&mut drops, &world, player, &mut inv, &reg, 0.05);
        if drops.is_empty() {
            break;
        }
    }
    assert_eq!(collected, 5);
    assert_eq!(inv.count_item(ITEM_DIRT), 5);

    // Inventário quase cheio coleta só o que cabe; o resto fica no chão.
    let mut inv = Inventory::new();
    for _ in 0..35 {
        inv.add(stack(&reg, ITEM_LOG, 64), &reg);
    }
    inv.add(stack(&reg, ITEM_DIRT, 60), &reg);
    let mut drops = vec![DroppedItem::new(
        stack(&reg, ITEM_DIRT, 10),
        player + Vec3::new(0.0, 0.9, 0.0),
        Vec3::ZERO,
    )];
    drops[0].pickup_delay = 0.0;
    let collected = update_drops(&mut drops, &world, player, &mut inv, &reg, 0.016);
    assert_eq!(collected, 4);
    assert_eq!(drops[0].stack.count, 6);

    // Drop longe pousa no chão e expira depois da vida útil.
    let far_ground = world.surface_height(20, 8);
    let mut drops = vec![DroppedItem::new(
        stack(&reg, ITEM_DIRT, 1),
        Vec3::new(20.5, far_ground as f32 + 6.0, 8.5),
        Vec3::ZERO,
    )];
    for _ in 0..100 {
        update_drops(&mut drops, &world, player, &mut inv, &reg, 0.05);
    }
    let rest_y = drops[0].pos.y;
    assert!(
        rest_y > far_ground as f32 && rest_y < far_ground as f32 + 3.0,
        "drop pousou em {rest_y}, chão em {far_ground}"
    );
    drops[0].age = 301.0;
    update_drops(&mut drops, &world, player, &mut inv, &reg, 0.016);
    assert!(drops.is_empty());
}

#[test]
fn hud_survival_e_tela_de_inventario() {
    let mut hotbar = [SlotView::default(); 9];
    hotbar[0] = SlotView { color: Some([0.5, 0.4, 0.2, 1.0]), count: 64, durability_frac: None, enchanted: false, ..Default::default() };
    hotbar[1] = SlotView { color: Some([0.6, 0.5, 0.3, 1.0]), count: 1, durability_frac: Some(0.5), enchanted: false, ..Default::default() };
    let full = build_survival_hud(16.0 / 9.0, 0, hotbar, 20.0, 20.0, Some(0.5), false, 0.5, 0);
    let hurt = build_survival_hud(16.0 / 9.0, 0, hotbar, 3.0, 5.0, None, false, 0.0, 0);
    let creative = build_survival_hud(16.0 / 9.0, 0, hotbar, 20.0, 20.0, None, true, 0.0, 0);
    assert!(full.len() > hurt.len(), "barra de quebra e XP desenham mais: {} vs {}", full.len(), hurt.len());
    assert!(creative.len() < hurt.len(), "criativo esconde vida/fome");
    assert!(full.len() < 16384, "cabe no buffer do HUD");

    // Layout: clique no centro de cada área acerta o slot certo.
    let layout = inventory_layout(16.0 / 9.0, 3, 3);
    let center = |r: (f32, f32, f32, f32)| ((r.0 + r.2) / 2.0, (r.1 + r.3) / 2.0);
    assert_eq!(inventory_hit_test(&layout, center(layout.inventory[0])), Some(UiHit::Inventory(0)));
    assert_eq!(inventory_hit_test(&layout, center(layout.inventory[35])), Some(UiHit::Inventory(35)));
    assert_eq!(inventory_hit_test(&layout, center(layout.craft[4])), Some(UiHit::Craft(4)));
    assert_eq!(inventory_hit_test(&layout, center(layout.output)), Some(UiHit::Output));
    assert_eq!(inventory_hit_test(&layout, (0.99, 0.99)), None);

    let ui = build_inventory_ui(
        16.0 / 9.0,
        &layout,
        &[SlotView::default(); 36],
        &[SlotView::default(); 9],
        SlotView { color: Some([0.7, 0.6, 0.3, 1.0]), count: 4, durability_frac: None, enchanted: false, ..Default::default() },
        Some(SlotView { color: Some([0.5, 0.4, 0.2, 1.0]), count: 12, durability_frac: None, enchanted: false, ..Default::default() }),
        (0.1, 0.1),
    );
    assert!(!ui.is_empty() && ui.len() < 16384);
}

#[test]
fn save_v3_com_jogador_e_migracao_v1() {
    let reg = ItemRegistry::new();
    let mut world = World::new(42);
    world.generate_area(jogo_voxel::chunk::ChunkPos::new(0, 0), 1);
    world.set_block(IVec3::new(8, 60, 8), PLANKS);

    let mut survival = SurvivalState::new();
    survival.health = 13.0;
    survival.hunger = 9.0;
    survival.inventory.add(stack(&reg, ITEM_DIRT, 37), &reg);
    survival.inventory.slots[5] = Some(stack(&reg, ITEM_WOODEN_PICKAXE, 1));
    survival.inventory.slots[5].as_mut().unwrap().durability = Some(41);
    survival.inventory.set_selected(5);
    let player = PlayerSave::new(
        Vec3::new(8.5, 61.0, 8.5),
        1.25,
        -0.5,
        Vec3::new(8.5, 50.0, 8.5),
        survival,
    );

    let bytes = game_to_bytes(&world, Some(&player), &std::collections::HashMap::new());
    let loaded = game_from_bytes(&bytes).expect("save v3 carrega");
    assert_eq!(loaded.world.get_block(IVec3::new(8, 60, 8)), PLANKS);
    let p = loaded.player.expect("jogador no save v3");
    assert_eq!(p.pos, Vec3::new(8.5, 61.0, 8.5));
    assert_eq!(p.yaw, 1.25);
    assert_eq!(p.survival.health, 13.0);
    assert_eq!(p.survival.hunger, 9.0);
    assert_eq!(p.survival.inventory.count_item(ITEM_DIRT), 37);
    assert_eq!(p.survival.inventory.selected, 5);
    assert_eq!(p.survival.inventory.slots[5].unwrap().durability, Some(41));

    // Save v1 antigo (só mundo, sem seção do jogador) continua carregando.
    // Monta um v1 de verdade na mão: magic, versão 1, seed e os chunks
    // editados em RLE no volume antigo (128 de altura; o gravador
    // atual é v16 com 256, não dá para fatiar). O marcador em y156
    // (legado y60) tem de pousar de volta em y156 após a migração +96.
    world.set_block(IVec3::new(8, 156, 8), PLANKS);
    let mut v1_body = Vec::new();
    v1_body.extend_from_slice(b"DVXL");
    v1_body.extend_from_slice(&1u32.to_le_bytes());
    v1_body.extend_from_slice(&world.seed.to_le_bytes());
    let mut chunks: Vec<_> = world.chunks().filter(|c| c.edited).collect();
    chunks.sort_by_key(|c| (c.pos.x, c.pos.z));
    v1_body.extend_from_slice(&(chunks.len() as u32).to_le_bytes());
    for chunk in chunks {
        v1_body.extend_from_slice(&chunk.pos.x.to_le_bytes());
        v1_body.extend_from_slice(&chunk.pos.z.to_le_bytes());
        let mut runs: Vec<(u32, u16)> = Vec::new();
        // Fatia legada: y96..223 do chunk atual = y0..127 do formato
        // antigo (32768 células).
        for &b in &chunk.blocks()[96 * 256..224 * 256] {
            match runs.last_mut() {
                Some((count, id)) if *id == b.0 => *count += 1,
                _ => runs.push((1, b.0)),
            }
        }
        v1_body.extend_from_slice(&(runs.len() as u32).to_le_bytes());
        for (count, id) in runs {
            v1_body.extend_from_slice(&count.to_le_bytes());
            v1_body.extend_from_slice(&id.to_le_bytes());
        }
    }
    let crc = {
        let mut crc = 0xFFFF_FFFFu32;
        for &b in &v1_body {
            crc ^= b as u32;
            for _ in 0..8 {
                crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
            }
        }
        !crc
    };
    v1_body.extend_from_slice(&crc.to_le_bytes());
    let loaded = game_from_bytes(&v1_body).expect("save v1 migra");
    assert!(loaded.player.is_none());
    assert_eq!(loaded.world.get_block(IVec3::new(8, 156, 8)), PLANKS);
}

#[test]
fn novos_minerios_esmeralda_e_ardosia() {
    use jogo_voxel::block as b;
    use jogo_voxel::item as it;
    use jogo_voxel::texture as tex;

    let blocks = BlockRegistry::new();
    let reg = ItemRegistry::new();
    // (bloco, item, tile, nome, id vanilla, dureza, tier, drop, min, max, xp)
    let casos = [
        (b::EMERALD_ORE, it::ITEM_EMERALD_ORE, tex::TILE_EMERALD_ORE, "minerio de esmeralda", "emerald_ore", 3.0, 3, it::ITEM_EMERALD, 1, 1, (3, 7)),
        (b::DEEPSLATE_COAL_ORE, it::ITEM_DEEPSLATE_COAL_ORE, tex::TILE_DEEPSLATE_COAL_ORE, "minerio de carvao de ardosia", "deepslate_coal_ore", 4.5, 1, it::ITEM_COAL, 1, 1, (0, 2)),
        (b::DEEPSLATE_COPPER_ORE, it::ITEM_DEEPSLATE_COPPER_ORE, tex::TILE_DEEPSLATE_COPPER_ORE, "minerio de cobre de ardosia", "deepslate_copper_ore", 4.5, 2, it::ITEM_RAW_COPPER, 2, 5, (0, 0)),
        (b::DEEPSLATE_IRON_ORE, it::ITEM_DEEPSLATE_IRON_ORE, tex::TILE_DEEPSLATE_IRON_ORE, "minerio de ferro de ardosia", "deepslate_iron_ore", 4.5, 2, it::ITEM_RAW_IRON, 1, 1, (0, 0)),
        (b::DEEPSLATE_GOLD_ORE, it::ITEM_DEEPSLATE_GOLD_ORE, tex::TILE_DEEPSLATE_GOLD_ORE, "minerio de ouro de ardosia", "deepslate_gold_ore", 4.5, 3, it::ITEM_RAW_GOLD, 1, 1, (0, 0)),
        (b::DEEPSLATE_LAPIS_ORE, it::ITEM_DEEPSLATE_LAPIS_ORE, tex::TILE_DEEPSLATE_LAPIS_ORE, "minerio de lapis de ardosia", "deepslate_lapis_ore", 4.5, 2, it::ITEM_LAPIS, 4, 8, (2, 5)),
        (b::DEEPSLATE_REDSTONE_ORE, it::ITEM_DEEPSLATE_REDSTONE_ORE, tex::TILE_DEEPSLATE_REDSTONE_ORE, "minerio de redstone de ardosia", "deepslate_redstone_ore", 4.5, 3, it::ITEM_REDSTONE, 4, 5, (1, 5)),
        (b::DEEPSLATE_DIAMOND_ORE, it::ITEM_DEEPSLATE_DIAMOND_ORE, tex::TILE_DEEPSLATE_DIAMOND_ORE, "minerio de diamante de ardosia", "deepslate_diamond_ore", 4.5, 3, it::ITEM_DIAMOND, 1, 1, (3, 7)),
        (b::DEEPSLATE_EMERALD_ORE, it::ITEM_DEEPSLATE_EMERALD_ORE, tex::TILE_DEEPSLATE_EMERALD_ORE, "minerio de esmeralda de ardosia", "deepslate_emerald_ore", 4.5, 3, it::ITEM_EMERALD, 1, 1, (3, 7)),
    ];
    // IDs append-only, na ordem: blocos 234..243, itens 584..593,
    // tiles 293..302 (depois de tudo que já existia).
    for (i, (block, item, tile, ..)) in casos.iter().enumerate() {
        assert_eq!(block.0, 234 + i as u16);
        assert_eq!(item.0, 584 + i as u16);
        assert_eq!(*tile, 293 + i as u16);
    }
    for (block, item, tile, name, vanilla, hardness, tier, drop, min, max, xp) in casos {
        let def = blocks.get(block);
        assert_eq!(def.name, name);
        assert!(def.solid && def.opaque && def.breakable);
        assert_eq!(def.tiles, [tile; 3]);
        assert_eq!(def.hardness, hardness);
        assert_eq!(def.preferred_tool, Some(b::ToolKind::Pickaxe));
        assert_eq!(def.min_tool_tier, tier);
        assert_eq!(def.drop, Some((drop, min, max)));
        assert_eq!(def.xp_drop, xp);
        // Item coloca o bloco, espelha nome/tile e é o item do
        // Toque Suave (item_for_block).
        let item_def = reg.get(item).expect("item registrado");
        assert_eq!(item_def.name, name);
        assert_eq!(item_def.places, Some(block));
        assert_eq!(item_def.tile, tile);
        assert_eq!(reg.item_for_block(block), Some(item));
        // Nome oficial + loot table própria da variante.
        assert_eq!(
            jogo_voxel::vanilla_data::vanilla_keys_for(name),
            Some(&[&*format!("block.minecraft.{vanilla}")][..])
        );
        assert_eq!(jogo_voxel::vanilla_loot::block_vanilla_id(block), Some(vanilla));
        // Texpack: tile e ícone isométrico mapeados.
        assert!(jogo_voxel::texpack::TILE_SPECS
            .iter()
            .any(|s| s.tile == tile && s.paths == [format!("block/{vanilla}").as_str()]));
        assert!(jogo_voxel::texpack::ITEM_ICON_SPECS
            .iter()
            .any(|s| s.name == name && s.iso_top == Some(&*format!("block/{vanilla}"))));
        // Ícone procedural é cubo de bloco, não a gema dropada.
        assert_eq!(
            jogo_voxel::hud::classify_icon(jogo_voxel::hud::IconHints {
                name,
                places_block: true,
                tile,
                ..Default::default()
            }),
            jogo_voxel::hud::IconKind::Block
        );
    }
    // Esmeralda (pedra e ardósia) dropa esmeralda com picareta de
    // ferro; picareta de pedra não colhe.
    for block in [b::EMERALD_ORE, b::DEEPSLATE_EMERALD_ORE] {
        let def = blocks.get(block);
        assert!(block_drop(
            def,
            IVec3::new(1, 5, 1),
            Some(stack(&reg, ITEM_STONE_PICKAXE, 1)),
            &reg
        )
        .is_none());
        assert_eq!(
            block_drop(
                def,
                IVec3::new(1, 5, 1),
                Some(stack(&reg, it::ITEM_IRON_PICKAXE, 1)),
                &reg
            )
            .unwrap()
            .item,
            it::ITEM_EMERALD
        );
    }
}

#[test]
fn pegar_bloco_reusa_pilha_e_nao_descarta_item_quando_enche() {
    let reg=ItemRegistry::new();
    let dirt=stack(&reg,ITEM_DIRT,16);
    let log=stack(&reg,ITEM_LOG,1);
    let mut inv=Inventory::new();
    inv.slots.fill(Some(dirt));
    inv.selected=7;
    let full=inv.clone();
    assert!(!inv.pick_block(log,true));
    assert_eq!(inv,full);
    inv.slots[13]=None;
    assert!(inv.pick_block(log,true));
    assert_eq!(inv.held(),Some(log));
    assert_eq!(inv.slots[13],Some(dirt));
    assert_eq!(inv.count_item(ITEM_DIRT),560);
    inv.slots[22]=Some(stack(&reg,ITEM_PLANKS,8));
    assert!(inv.pick_block(stack(&reg,ITEM_PLANKS,1),false));
    assert_eq!(inv.held().unwrap().count,8);
    assert_eq!(inv.slots[22],Some(log));
    assert_eq!(inv.count_item(ITEM_PLANKS),8);
}
