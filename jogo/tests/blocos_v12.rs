//! Testes da v12 (v-blocos): cerca, muro, portão, alçapão, lanterna
//! e trilho — registro, receita, loot, conexão automática,
//! abrir/fechar, colisão 1,5, luz da lanterna, criativo e meshing
//! (procedural e com modelos bakeados de fixtures próprias).

use std::collections::HashMap;

use jogo_voxel::block::{
    collision_shape_boxes, connector_boxes, connector_connects, gate_block, gate_info,
    is_full_cube, rail_shape, shape_boxes, trapdoor_block, trapdoor_info, BlockId, BlockRegistry,
    RailShape, ToolKind, AIR, COBBLESTONE_WALL, FENCE_GATE_CLOSED, LANTERN, LANTERN_HANGING,
    OAK_FENCE, PLANKS, RAIL, STONE, TRAPDOOR_BOTTOM_CLOSED,
};
use jogo_voxel::building::{
    lantern_placement, lantern_supported, needs_floor_support, toggle_gate, toggle_trapdoor,
    trapdoor_placement,
};
use jogo_voxel::chunk::{Chunk, ChunkPos};
use jogo_voxel::crafting::{find_recipe, recipes};
use jogo_voxel::hud::creative_catalog;
use jogo_voxel::item::{
    ItemId, ItemRegistry, ITEM_COBBLESTONE, ITEM_COBBLESTONE_WALL, ITEM_IRON_INGOT,
    ITEM_IRON_NUGGET, ITEM_LANTERN, ITEM_OAK_FENCE, ITEM_OAK_FENCE_GATE, ITEM_OAK_TRAPDOOR,
    ITEM_PLANKS, ITEM_RAIL, ITEM_STICK, ITEM_TORCH,
};
use jogo_voxel::math::IVec3;
use jogo_voxel::meshing::{mesh_chunk, mesh_chunk_with_models};
use jogo_voxel::physics::Player;
use jogo_voxel::texture as tex;
use jogo_voxel::vanilla_loot::block_vanilla_id;
use jogo_voxel::vanilla_model::{bake_models, block_mappings};
use jogo_voxel::world::World;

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

fn recipe_output(
    grid: &[Option<ItemId>],
    w: usize,
    h: usize,
) -> Option<(ItemId, u8)> {
    let all = recipes();
    find_recipe(&all, grid, w, h).map(|r| (r.output, r.output_count))
}

#[test]
fn registro_ids_defs_e_itens() {
    let blocks = BlockRegistry::new();
    assert!(usize::from(RAIL.0) < blocks.len());
    // IDs append-only a partir de 243, na ordem da entrega.
    assert_eq!(OAK_FENCE.0, 243);
    assert_eq!(COBBLESTONE_WALL.0, 244);
    assert_eq!(FENCE_GATE_CLOSED.0, 245);
    assert_eq!(TRAPDOOR_BOTTOM_CLOSED.0, 253);
    assert_eq!(LANTERN.0, 269);
    assert_eq!(LANTERN_HANGING.0, 270);
    assert_eq!(RAIL.0, 271);

    let fence = blocks.get(OAK_FENCE);
    assert_eq!(fence.name, "cerca de carvalho");
    assert!(fence.solid && !fence.opaque && fence.breakable);
    assert_eq!(fence.tiles, [tex::TILE_PLANKS; 3]);
    assert_eq!(fence.hardness, 2.0);
    assert_eq!(fence.preferred_tool, Some(ToolKind::Axe));
    assert_eq!(fence.drop, Some((ITEM_OAK_FENCE, 1, 1)));

    let wall = blocks.get(COBBLESTONE_WALL);
    assert_eq!(wall.name, "muro de pedregulho");
    assert!(wall.solid && !wall.opaque);
    assert_eq!(wall.tiles, [tex::TILE_COBBLESTONE; 3]);
    assert_eq!(wall.preferred_tool, Some(ToolKind::Pickaxe));
    assert_eq!(wall.min_tool_tier, 1);
    assert_eq!(wall.drop, Some((ITEM_COBBLESTONE_WALL, 1, 1)));

    for id in 245..253u16 {
        let def = blocks.get(BlockId(id));
        assert_eq!(def.name, "portao de carvalho");
        assert!(def.solid && !def.opaque);
        assert_eq!(def.drop, Some((ITEM_OAK_FENCE_GATE, 1, 1)));
        assert!(gate_info(BlockId(id)).is_some());
    }
    for id in 253..269u16 {
        let def = blocks.get(BlockId(id));
        assert_eq!(def.name, "alcapao de carvalho");
        assert!(def.solid && !def.opaque);
        assert_eq!(def.tiles, [tex::TILE_OAK_TRAPDOOR; 3]);
        assert_eq!(def.hardness, 3.0);
        assert_eq!(def.drop, Some((ITEM_OAK_TRAPDOOR, 1, 1)));
        assert!(trapdoor_info(BlockId(id)).is_some());
    }
    for id in [LANTERN, LANTERN_HANGING] {
        let def = blocks.get(id);
        assert_eq!(def.name, "lanterna");
        assert!(def.solid && !def.opaque);
        assert_eq!(def.emission, 15, "lanterna emite 15");
        assert_eq!(def.drop, Some((ITEM_LANTERN, 1, 1)));
    }
    let rail = blocks.get(RAIL);
    assert_eq!(rail.name, "trilho");
    assert!(!rail.solid && !rail.opaque && rail.breakable);
    assert_eq!(rail.tiles, [tex::TILE_RAIL; 3]);
    assert_eq!(rail.drop, Some((ITEM_RAIL, 1, 1)));

    // Nenhum dos novos é cubo cheio (meshing de forma própria).
    for id in 243..272u16 {
        assert!(!is_full_cube(BlockId(id)), "bloco {id} nao e cubo");
    }

    // Itens 593..599, places na variante canônica, sem colisão.
    let items = ItemRegistry::new();
    let mut seen = std::collections::HashSet::new();
    for id in items.ids() {
        assert!(seen.insert(id), "item duplicado {id:?}");
    }
    for (item, name, places) in [
        (ITEM_OAK_FENCE, "cerca de carvalho", OAK_FENCE),
        (ITEM_COBBLESTONE_WALL, "muro de pedregulho", COBBLESTONE_WALL),
        (ITEM_OAK_FENCE_GATE, "portao de carvalho", FENCE_GATE_CLOSED),
        (ITEM_OAK_TRAPDOOR, "alcapao de carvalho", TRAPDOOR_BOTTOM_CLOSED),
        (ITEM_LANTERN, "lanterna", LANTERN),
        (ITEM_RAIL, "trilho", RAIL),
    ] {
        let def = items.get(item).expect("item registrado");
        assert_eq!(def.name, name);
        assert_eq!(def.places, Some(places));
        assert_eq!(def.max_stack, 64);
        assert_eq!(items.item_for_block(places), Some(item));
    }
    assert_eq!(ITEM_OAK_FENCE.0, 593);
    assert_eq!(ITEM_RAIL.0, 598);
    assert_eq!(ITEM_IRON_NUGGET.0, 599);
    assert_eq!(
        items.get(ITEM_IRON_NUGGET).expect("pepita").name,
        "pepita de ferro"
    );
}

#[test]
fn receitas_classicas() {
    let p = Some(ITEM_PLANKS);
    let s = Some(ITEM_STICK);
    let c = Some(ITEM_COBBLESTONE);
    let i = Some(ITEM_IRON_INGOT);
    let n: Option<ItemId> = None;
    // Cerca: 4 tábuas + 2 gravetos -> 3.
    assert_eq!(
        recipe_output(&[p, s, p, p, s, p], 3, 2),
        Some((ITEM_OAK_FENCE, 3))
    );
    // Portão: 2 tábuas + 4 gravetos -> 1.
    assert_eq!(
        recipe_output(&[s, p, s, s, p, s], 3, 2),
        Some((ITEM_OAK_FENCE_GATE, 1))
    );
    // Alçapão: 6 tábuas -> 2.
    assert_eq!(
        recipe_output(&[p, p, p, p, p, p], 3, 2),
        Some((ITEM_OAK_TRAPDOOR, 2))
    );
    // Muro: 6 pedregulhos -> 6.
    assert_eq!(
        recipe_output(&[c, c, c, c, c, c], 3, 2),
        Some((ITEM_COBBLESTONE_WALL, 6))
    );
    // Lanterna: 8 pepitas de ferro ao redor da tocha.
    let nugget = Some(ITEM_IRON_NUGGET);
    let torch = Some(ITEM_TORCH);
    assert_eq!(
        recipe_output(
            &[nugget, nugget, nugget, nugget, torch, nugget, nugget, nugget, nugget],
            3,
            3
        ),
        Some((ITEM_LANTERN, 1))
    );
    // Trilho: 6 ferros + 1 graveto -> 16.
    assert_eq!(
        recipe_output(&[i, n, i, i, s, i, i, n, i], 3, 3),
        Some((ITEM_RAIL, 16))
    );
    // Pepita: barra desfaz em 9 e 9 refazem a barra.
    assert_eq!(
        recipe_output(&[i], 1, 1),
        Some((ITEM_IRON_NUGGET, 9))
    );
    assert_eq!(
        recipe_output(&[nugget; 9], 3, 3),
        Some((ITEM_IRON_INGOT, 1))
    );
}

#[test]
fn loot_e_nomes_vanilla() {
    // Loot table própria de cada bloco (arquivos do David), todas
    // as variantes incluídas.
    assert_eq!(block_vanilla_id(OAK_FENCE), Some("oak_fence"));
    assert_eq!(block_vanilla_id(COBBLESTONE_WALL), Some("cobblestone_wall"));
    assert_eq!(block_vanilla_id(LANTERN), Some("lantern"));
    assert_eq!(block_vanilla_id(LANTERN_HANGING), Some("lantern"));
    assert_eq!(block_vanilla_id(RAIL), Some("rail"));
    for id in 245..253u16 {
        assert_eq!(block_vanilla_id(BlockId(id)), Some("oak_fence_gate"));
    }
    for id in 253..269u16 {
        assert_eq!(block_vanilla_id(BlockId(id)), Some("oak_trapdoor"));
    }
    // Nome oficial pt-BR via lang dele.
    for (name, key) in [
        ("cerca de carvalho", "block.minecraft.oak_fence"),
        ("muro de pedregulho", "block.minecraft.cobblestone_wall"),
        ("portao de carvalho", "block.minecraft.oak_fence_gate"),
        ("alcapao de carvalho", "block.minecraft.oak_trapdoor"),
        ("lanterna", "block.minecraft.lantern"),
        ("trilho", "block.minecraft.rail"),
        ("pepita de ferro", "item.minecraft.iron_nugget"),
    ] {
        assert_eq!(
            jogo_voxel::vanilla_data::vanilla_keys_for(name),
            Some(&[key][..]),
            "{name}"
        );
    }
    // Drop próprio (sem arquivos): cada variante dropa o item dela.
    let blocks = BlockRegistry::new();
    for id in 243..272u16 {
        assert!(blocks.get(BlockId(id)).drop.is_some(), "bloco {id} sem drop");
    }
}

#[test]
fn conexao_cerca_muro_e_forma_trilho() {
    // Cerca liga em cerca/muro/portão e bloco opaco cheio; não em ar.
    assert!(connector_connects(OAK_FENCE, false, 2));
    assert!(connector_connects(COBBLESTONE_WALL, false, 2));
    assert!(connector_connects(gate_block(false, 0), false, 2));
    assert!(connector_connects(STONE, true, 2));
    assert!(!connector_connects(AIR, false, 2));
    assert!(!connector_connects(RAIL, false, 2));

    // Poste sozinho x com braços: cada vizinho conectado soma
    // travessas (cerca: 2 por braço; muro: 1 por braço).
    let solo = connector_boxes(OAK_FENCE, [AIR; 4], [false; 4]);
    assert_eq!(solo.len(), 1);
    let linha = connector_boxes(
        OAK_FENCE,
        [AIR, AIR, OAK_FENCE, OAK_FENCE],
        [false; 4],
    );
    assert_eq!(linha.len(), 1 + 2 * 2);
    // Braço leste encosta na borda x=1.
    assert!(linha.iter().any(|(_, max)| max[0] == 1.0));
    let muro = connector_boxes(
        COBBLESTONE_WALL,
        [COBBLESTONE_WALL, AIR, AIR, STONE],
        [false, false, false, true],
    );
    assert_eq!(muro.len(), 1 + 2);

    // Forma do trilho pelos vizinhos (norte, sul, leste, oeste).
    assert_eq!(rail_shape([AIR; 4]), RailShape::NorthSouth);
    assert_eq!(rail_shape([RAIL, RAIL, AIR, AIR]), RailShape::NorthSouth);
    assert_eq!(rail_shape([AIR, AIR, RAIL, RAIL]), RailShape::EastWest);
    assert_eq!(rail_shape([RAIL, AIR, RAIL, AIR]), RailShape::Curve(0));
    assert_eq!(rail_shape([AIR, RAIL, RAIL, AIR]), RailShape::Curve(1));
    assert_eq!(rail_shape([AIR, RAIL, AIR, RAIL]), RailShape::Curve(2));
    assert_eq!(rail_shape([RAIL, AIR, AIR, RAIL]), RailShape::Curve(3));
    assert_eq!(rail_shape([AIR, AIR, RAIL, AIR]), RailShape::EastWest);
}

#[test]
fn colisao_um_e_meio_e_trilho_livre() {
    // Colisão de cerca/muro/portão fechado sobe até 1,5; a forma
    // visual continua em 1,0.
    for id in [OAK_FENCE, COBBLESTONE_WALL, gate_block(false, 0)] {
        let boxes = collision_shape_boxes(id, [AIR; 4], [false; 4]);
        assert!(boxes.iter().all(|(_, max)| max[1] == 1.5), "{id:?}");
        assert!(shape_boxes(id).iter().all(|(_, max)| max[1] <= 1.0));
    }
    for facing in 0..4 {
        let id = gate_block(true, facing);
        assert!(!shape_boxes(id).is_empty(), "a aba continua no modelo visual");
        assert!(collision_shape_boxes(id, [AIR; 4], [false; 4]).is_empty());
        let closed = collision_shape_boxes(gate_block(false, facing), [AIR; 4], [false; 4]);
        assert!(!closed.is_empty());
        assert!(closed.iter().all(|(_, max)| max[1] == 1.5));
    }
    // Alçapão fino e trilho sem colisão no mundo.
    let trap = shape_boxes(trapdoor_block(false, false, 0));
    assert_eq!(trap, vec![([0.0, 0.0, 0.0], [1.0, 0.1875, 1.0])]);

    let mut world = flat_world();
    let fence_pos = IVec3::new(8, 41, 8);
    world.set_block(fence_pos, OAK_FENCE);
    let boxes = world.collision_boxes(fence_pos);
    assert!(boxes.iter().any(|b| b.max.y == 42.5), "topo 1,5: {boxes:?}");
    let rail_pos = IVec3::new(10, 41, 8);
    world.set_block(rail_pos, RAIL);
    assert!(world.collision_boxes(rail_pos).is_empty(), "trilho nao colide");

    // Jogador pulando não atravessa a cerca (ápice ~1,13 < 1,5):
    // corre para leste contra a cerca por 2 s e para antes dela.
    let mut player = Player::new(jogo_voxel::math::Vec3::new(6.5, 41.0, 8.5));
    for _ in 0..120 {
        player.update(
            &world,
            jogo_voxel::math::Vec3::new(1.0, 0.0, 0.0),
            true,
            false,
            1.0 / 60.0,
        );
    }
    // Para encostado no poste (x 8,375..8,625, meia-largura 0,3):
    // centro no máximo 8,075, nunca do outro lado.
    assert!(
        player.pos.x > 7.5 && player.pos.x < 8.375,
        "atravessou a cerca: x={}",
        player.pos.x
    );
}

#[test]
fn abrir_fechar_portao_e_alcapao() {
    let mut world = flat_world();
    let gate = IVec3::new(8, 41, 8);
    world.set_block(gate, gate_block(false, 2));
    assert_eq!(toggle_gate(&mut world, gate), Some(true));
    assert_eq!(gate_info(world.get_block(gate)), Some((true, 2)));
    assert_eq!(toggle_gate(&mut world, gate), Some(false));
    assert_eq!(gate_info(world.get_block(gate)), Some((false, 2)));
    assert_eq!(toggle_gate(&mut world, IVec3::new(0, 41, 0)), None);

    let trap = IVec3::new(10, 41, 8);
    world.set_block(trap, trapdoor_block(true, false, 3));
    assert_eq!(toggle_trapdoor(&mut world, trap), Some(true));
    assert_eq!(trapdoor_info(world.get_block(trap)), Some((true, true, 3)));
    // Aberto: painel em pé na borda da dobradiça (oeste).
    let boxes = shape_boxes(world.get_block(trap));
    assert_eq!(boxes, vec![([0.0, 0.0, 0.0], [0.1875, 1.0, 1.0])]);
    assert_eq!(toggle_trapdoor(&mut world, trap), Some(false));
    assert_eq!(toggle_trapdoor(&mut world, gate), None);
}

#[test]
fn colocacao_alcapao_lanterna_e_apoio() {
    // Topo do bloco: metade de baixo, dobradiça longe do jogador
    // (olhando norte=0, dobradiça sul=1).
    assert_eq!(
        trapdoor_info(trapdoor_placement(IVec3::new(0, 1, 0), 0.9, 0)),
        Some((false, false, 1))
    );
    // Embaixo do bloco: metade de cima.
    assert_eq!(
        trapdoor_info(trapdoor_placement(IVec3::new(0, -1, 0), 0.1, 2)),
        Some((true, false, 3))
    );
    // Lateral: metade pela altura, dobradiça no bloco clicado
    // (normal leste -> dobradiça oeste=3).
    assert_eq!(
        trapdoor_info(trapdoor_placement(IVec3::new(1, 0, 0), 0.8, 0)),
        Some((true, false, 3))
    );
    assert_eq!(
        trapdoor_info(trapdoor_placement(IVec3::new(1, 0, 0), 0.2, 0)),
        Some((false, false, 3))
    );
    // Lanterna pendura só clicando embaixo.
    assert_eq!(lantern_placement(-1), LANTERN_HANGING);
    assert_eq!(lantern_placement(1), LANTERN);
    assert_eq!(lantern_placement(0), LANTERN);

    // Apoio: trilho e lanterna em pé precisam de chão; pendurada,
    // de teto.
    assert!(needs_floor_support(RAIL));
    assert!(needs_floor_support(LANTERN));
    assert!(!needs_floor_support(LANTERN_HANGING));
    let mut world = flat_world();
    let standing = IVec3::new(8, 41, 8);
    world.set_block(standing, LANTERN);
    assert!(lantern_supported(&world, standing));
    let floating = IVec3::new(8, 45, 8);
    world.set_block(floating, LANTERN);
    assert!(!lantern_supported(&world, floating));
    let hanging = IVec3::new(10, 41, 8);
    world.set_block(hanging, LANTERN_HANGING);
    assert!(!lantern_supported(&world, hanging), "sem teto");
    world.set_block(IVec3::new(10, 42, 8), PLANKS);
    assert!(lantern_supported(&world, hanging));
}

#[test]
fn lanterna_emite_luz_no_mundo() {
    let mut world = flat_world();
    // Caixa fechada de pedra ao redor para a luz de bloco aparecer
    // sem o céu mascarar.
    for dx in -2i32..=2 {
        for dy in 0..=3 {
            for dz in -2i32..=2 {
                if dx.abs() == 2 || dz.abs() == 2 || dy == 3 {
                    world.set_block(IVec3::new(8 + dx, 41 + dy, 8 + dz), STONE);
                }
            }
        }
    }
    let pos = IVec3::new(8, 41, 8);
    world.set_block(pos, LANTERN);
    world.relight_area(ChunkPos::new(0, 0));
    let (_, block_light) = world.get_light(pos);
    assert_eq!(block_light, 15, "celula da lanterna");
    let (_, neighbor) = world.get_light(IVec3::new(9, 41, 8));
    assert_eq!(neighbor, 14, "vizinho perde 1");
    let (_, far) = world.get_light(IVec3::new(8, 43, 8));
    assert!(far >= 12, "luz sobe: {far}");
}

#[test]
fn criativo_inclui_os_itens() {
    let items = ItemRegistry::new();
    let catalog = creative_catalog(&items);
    for item in [
        ITEM_OAK_FENCE,
        ITEM_COBBLESTONE_WALL,
        ITEM_OAK_FENCE_GATE,
        ITEM_OAK_TRAPDOOR,
        ITEM_LANTERN,
        ITEM_RAIL,
        ITEM_IRON_NUGGET,
    ] {
        assert!(catalog.contains(&item), "{item:?} fora do criativo");
    }
}

#[test]
fn meshing_procedural_conectado() {
    let registry = BlockRegistry::new();
    let mut chunk = Chunk::new(ChunkPos::new(0, 0));
    // Linha de cerca com portão no meio e muro ao lado.
    for x in 4..=6 {
        chunk.set(x, 64, 8, OAK_FENCE);
    }
    chunk.set(7, 64, 8, gate_block(false, 0));
    chunk.set(8, 64, 8, OAK_FENCE);
    for z in 5..=7 {
        chunk.set(12, 64, z, COBBLESTONE_WALL);
    }
    chunk.set(12, 64, 4, trapdoor_block(false, false, 0));
    chunk.set(12, 64, 3, LANTERN);
    // Trilho em L (curva) + reta.
    chunk.set(4, 64, 12, RAIL);
    chunk.set(5, 64, 12, RAIL);
    chunk.set(5, 64, 11, RAIL);
    chunk.set(5, 64, 10, RAIL);
    for value in chunk.sky_light_mut().iter_mut() {
        *value = 15;
    }
    let mesh = mesh_chunk(&chunk, &registry, |_| AIR, |_| (15, 0));
    assert!(mesh.quad_count() > 40, "quads: {}", mesh.quad_count());
    // Cerca conectada tem mais quads que cerca sozinha.
    let mut solo = Chunk::new(ChunkPos::new(0, 0));
    solo.set(8, 64, 8, OAK_FENCE);
    for value in solo.sky_light_mut().iter_mut() {
        *value = 15;
    }
    let solo_mesh = mesh_chunk(&solo, &registry, |_| AIR, |_| (15, 0));
    let mut pair = Chunk::new(ChunkPos::new(0, 0));
    pair.set(8, 64, 8, OAK_FENCE);
    pair.set(9, 64, 8, OAK_FENCE);
    for value in pair.sky_light_mut().iter_mut() {
        *value = 15;
    }
    let pair_mesh = mesh_chunk(&pair, &registry, |_| AIR, |_| (15, 0));
    assert!(
        pair_mesh.quad_count() > solo_mesh.quad_count() * 2,
        "bracos: solo {} par {}",
        solo_mesh.quad_count(),
        pair_mesh.quad_count()
    );
    // Trilho usa os tiles reto/curva.
    let tiles: std::collections::HashSet<u32> =
        mesh.vertices.iter().map(|v| v.tile).collect();
    assert!(tiles.contains(&(tex::TILE_RAIL as u32)));
    assert!(tiles.contains(&(tex::TILE_RAIL_CORNER as u32)));
    assert!(tiles.contains(&(tex::TILE_LANTERN as u32)));
    assert!(tiles.contains(&(tex::TILE_OAK_TRAPDOOR as u32)));
}

/// Fixture mínima de blockstates/models no formato vanilla (dados
/// próprios de teste, não arquivos do David): multipart de
/// cerca/muro, variantes de portão/alçapão/lanterna/trilho.
fn fixture_bake() -> jogo_voxel::vanilla_model::ModelBake {
    let json = |text: &str| jogo_voxel::vanilla_data::parse_json(text.as_bytes()).expect("json");
    let mut blockstates = HashMap::new();
    blockstates.insert(
        "oak_fence".to_string(),
        json(
            r#"{"multipart":[
              {"apply":{"model":"block/oak_fence_post"}},
              {"when":{"north":"true"},"apply":{"model":"block/oak_fence_side"}},
              {"when":{"east":"true"},"apply":{"model":"block/oak_fence_side","y":90}},
              {"when":{"south":"true"},"apply":{"model":"block/oak_fence_side","y":180}},
              {"when":{"west":"true"},"apply":{"model":"block/oak_fence_side","y":270}}
            ]}"#,
        ),
    );
    blockstates.insert(
        "cobblestone_wall".to_string(),
        json(
            r#"{"multipart":[
              {"when":{"up":"true"},"apply":{"model":"block/cobblestone_wall_post"}},
              {"when":{"north":"low"},"apply":{"model":"block/cobblestone_wall_side"}},
              {"when":{"east":"low"},"apply":{"model":"block/cobblestone_wall_side","y":90}},
              {"when":{"south":"low"},"apply":{"model":"block/cobblestone_wall_side","y":180}},
              {"when":{"west":"low"},"apply":{"model":"block/cobblestone_wall_side","y":270}}
            ]}"#,
        ),
    );
    blockstates.insert(
        "oak_fence_gate".to_string(),
        json(
            r#"{"variants":{
              "facing=north,in_wall=false,open=false":{"model":"block/oak_fence_gate"},
              "facing=south,in_wall=false,open=false":{"model":"block/oak_fence_gate","y":180},
              "facing=east,in_wall=false,open=false":{"model":"block/oak_fence_gate","y":90},
              "facing=west,in_wall=false,open=false":{"model":"block/oak_fence_gate","y":270},
              "facing=north,in_wall=false,open=true":{"model":"block/oak_fence_gate_open"},
              "facing=south,in_wall=false,open=true":{"model":"block/oak_fence_gate_open","y":180},
              "facing=east,in_wall=false,open=true":{"model":"block/oak_fence_gate_open","y":90},
              "facing=west,in_wall=false,open=true":{"model":"block/oak_fence_gate_open","y":270}
            }}"#,
        ),
    );
    // Alçapão: gera as 16 variantes como o arquivo real faria.
    let mut variants = String::from("{\"variants\":{");
    let mut first = true;
    for facing in ["north", "south", "east", "west"] {
        for half in ["bottom", "top"] {
            for open in ["false", "true"] {
                if !first {
                    variants.push(',');
                }
                first = false;
                let model = if open == "true" {
                    "block/oak_trapdoor_open"
                } else if half == "top" {
                    "block/oak_trapdoor_top"
                } else {
                    "block/oak_trapdoor_bottom"
                };
                variants.push_str(&format!(
                    "\"facing={facing},half={half},open={open}\":{{\"model\":\"{model}\"}}"
                ));
            }
        }
    }
    variants.push_str("}}");
    blockstates.insert("oak_trapdoor".to_string(), json(&variants));
    blockstates.insert(
        "lantern".to_string(),
        json(
            r#"{"variants":{
              "hanging=false":{"model":"block/lantern"},
              "hanging=true":{"model":"block/lantern_hanging"}
            }}"#,
        ),
    );
    blockstates.insert(
        "rail".to_string(),
        json(
            r#"{"variants":{
              "shape=north_south":{"model":"block/rail_flat"},
              "shape=east_west":{"model":"block/rail_flat","y":90},
              "shape=north_east":{"model":"block/rail_curved"},
              "shape=south_east":{"model":"block/rail_curved","y":90},
              "shape=south_west":{"model":"block/rail_curved","y":180},
              "shape=north_west":{"model":"block/rail_curved","y":270}
            }}"#,
        ),
    );

    let element = |from: &str, to: &str, texture: &str| {
        format!(
            r##"{{"elements":[{{"from":{from},"to":{to},"faces":{{"up":{{"texture":"{texture}"}},"down":{{"texture":"{texture}"}},"north":{{"texture":"{texture}"}},"south":{{"texture":"{texture}"}},"west":{{"texture":"{texture}"}},"east":{{"texture":"{texture}"}}}}}}]}}"##
        )
    };
    let mut models = HashMap::new();
    for (name, from, to, texture) in [
        ("block/oak_fence_post", "[6,0,6]", "[10,16,10]", "block/oak_planks"),
        ("block/oak_fence_side", "[7,6,0]", "[9,15,8]", "block/oak_planks"),
        ("block/cobblestone_wall_post", "[4,0,4]", "[12,16,12]", "block/cobblestone"),
        ("block/cobblestone_wall_side", "[5,0,0]", "[11,14,8]", "block/cobblestone"),
        ("block/oak_fence_gate", "[0,5,6]", "[16,16,10]", "block/oak_planks"),
        ("block/oak_fence_gate_open", "[0,5,0]", "[2,16,16]", "block/oak_planks"),
        ("block/oak_trapdoor_bottom", "[0,0,0]", "[16,3,16]", "block/oak_trapdoor"),
        ("block/oak_trapdoor_top", "[0,13,0]", "[16,16,16]", "block/oak_trapdoor"),
        ("block/oak_trapdoor_open", "[0,0,13]", "[16,16,16]", "block/oak_trapdoor"),
        ("block/lantern", "[5,0,5]", "[11,10,11]", "block/lantern"),
        ("block/lantern_hanging", "[5,6,5]", "[11,16,11]", "block/lantern"),
        ("block/rail_flat", "[0,0,0]", "[16,1,16]", "block/rail"),
        ("block/rail_curved", "[0,0,0]", "[16,1,16]", "block/rail_corner"),
    ] {
        models.insert(name.to_string(), json(&element(from, to, texture)));
    }
    bake_models(&blockstates, &models, BlockRegistry::new().len())
}

#[test]
fn modelos_vanilla_convertidos_e_bracos() {
    // O mapa cobre os 29 blocos novos.
    let mapped: Vec<BlockId> = block_mappings().iter().map(|m| m.block).collect();
    for id in 243..272u16 {
        assert!(mapped.contains(&BlockId(id)), "bloco {id} fora do mapa");
    }
    let bake = fixture_bake();
    for id in 243..272u16 {
        assert!(
            bake.quads(BlockId(id)).is_some(),
            "bloco {id} nao converteu: {:?}",
            bake.fallback_reasons
        );
    }
    let arms = bake.connector_arms.as_ref().expect("bracos");
    assert!(arms.fence.iter().all(|a| !a.is_empty()));
    assert!(arms.wall.iter().all(|a| !a.is_empty()));
    let shapes = bake.rail_shapes.as_ref().expect("formas trilho");
    assert!(!shapes.east_west.is_empty());
    assert!(shapes.curves.iter().all(|c| !c.is_empty()));

    // Meshing com modelos: cerca em linha ganha braços; trilho em
    // curva usa o tile de curva.
    let registry = BlockRegistry::new();
    let mut chunk = Chunk::new(ChunkPos::new(0, 0));
    chunk.set(8, 64, 8, OAK_FENCE);
    chunk.set(9, 64, 8, OAK_FENCE);
    chunk.set(4, 64, 12, RAIL);
    chunk.set(5, 64, 12, RAIL);
    chunk.set(5, 64, 11, RAIL);
    for value in chunk.sky_light_mut().iter_mut() {
        *value = 15;
    }
    let mesh = mesh_chunk_with_models(&chunk, &registry, |_| AIR, |_| (15, 0), Some(&bake));
    // 2 postes (6 quads) + braços (2 cercas × 1 braço × 6) +
    // 3 trilhos (6 cada) = 42.
    assert_eq!(mesh.quad_count(), 42, "quads com modelo");
    let tiles: std::collections::HashSet<u32> =
        mesh.vertices.iter().map(|v| v.tile).collect();
    assert!(tiles.contains(&(tex::TILE_RAIL_CORNER as u32)));
}

#[test]
fn sem_braco_cerca_cai_no_fallback_inteira() {
    // Blockstate da cerca presente mas modelo lateral ausente:
    // cerca/muro não podem ficar só com o poste do modelo.
    let json = |text: &str| jogo_voxel::vanilla_data::parse_json(text.as_bytes()).expect("json");
    let mut blockstates = HashMap::new();
    blockstates.insert(
        "oak_fence".to_string(),
        json(r#"{"multipart":[{"apply":{"model":"block/oak_fence_post"}}]}"#),
    );
    let mut models = HashMap::new();
    models.insert(
        "block/oak_fence_post".to_string(),
        json(
            r##"{"elements":[{"from":[6,0,6],"to":[10,16,10],"faces":{"up":{"texture":"block/oak_planks"}}}]}"##,
        ),
    );
    let bake = bake_models(&blockstates, &models, BlockRegistry::new().len());
    assert!(bake.connector_arms.is_none());
    assert!(bake.quads(OAK_FENCE).is_none(), "fallback procedural inteiro");
    assert!(bake.quads(RAIL).is_none());
}

#[test]
fn cerca_bakeada_na_costura_so_emite_braco_para_ponta_do_portao() {
    let registry = BlockRegistry::new();
    let models = fixture_bake();
    for id in [OAK_FENCE, COBBLESTONE_WALL] {
        let mut c = Chunk::new(ChunkPos::new(0, 0));
        c.set(15, 64, 8, id);
        let mesh_count = |neighbor| mesh_chunk_with_models(&c, &registry,
            |p| if p == IVec3::new(16, 64, 8) { neighbor } else { AIR },
            |_| (15, 0), Some(&models)).quad_count();
        let solo = mesh_count(AIR);
        for open in [false,true] {
            assert_eq!(mesh_count(gate_block(open, 2)), solo);
            assert!(mesh_count(gate_block(open, 0)) > solo);
        }
    }
}
