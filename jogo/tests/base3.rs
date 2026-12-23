//! Testes da terceira etapa da base: subsolo (cavernas/minérios),
//! iluminação por bloco, texturas procedurais, frustum culling,
//! threads de geração e streaming assíncrono.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use jogo_voxel::block::{
    BlockId, AIR, COAL_ORE, COPPER_ORE, DEEPSLATE, DIAMOND_ORE, GOLD_ORE, GRAVEL, IRON_ORE,
    LAPIS_ORE, LAVA, REDSTONE_ORE, STONE, TORCH,
};
use jogo_voxel::chunk::ChunkPos;
use jogo_voxel::dimension::Dimension;
use jogo_voxel::generation::{generate_chunk, terrain_height};
use jogo_voxel::jobs::GenerationPool;
use jogo_voxel::light::face_brightness;
use jogo_voxel::math::{mat_mul, perspective, view_matrix, Aabb, Frustum, IVec3, Vec3};
use jogo_voxel::streaming::{ChunkStreamer, StreamConfig};
use jogo_voxel::texture::{generate_atlas, tile_mip, ATLAS_LAYERS, MIP_LEVELS, TILE_GLASS, TILE_SIZE, TILE_TORCH};
use jogo_voxel::world::World;

#[test]
fn subsolo_cavernas_minerios_e_ardosia() {
    let seed = 20261212;
    let mut counts: HashMap<BlockId, usize> = HashMap::new();
    let mut cave_air = 0usize;
    let mut max_diamond_y = 0;
    let mut max_gold_y = 0;
    // 7x7 chunks: área suficiente para até o minério raro aparecer.
    for dz in -3..=3 {
        for dx in -3..=3 {
            let chunk = generate_chunk(seed, ChunkPos::new(dx, dz));
            let (ox, oz) = chunk.pos.origin();
            for lz in 0..16 {
                for lx in 0..16 {
                    let surface = terrain_height(seed, ox + lx, oz + lz);
                    // A superfície nunca é furada pela caverna. Vila
                    // pode achatar caminho/piso 1 bloco abaixo da
                    // altura crua do terreno (ar em `surface`, piso
                    // sólido em `surface - 1`): isso é construção,
                    // não caverna — caverna só escava até surface-4.
                    assert!(
                        chunk.get(lx, surface, lz) != AIR
                            || chunk.get(lx, surface - 1, lz) != AIR,
                        "caverna furou a superfície em ({}, {surface}, {})",
                        ox + lx,
                        oz + lz
                    );
                    for y in 0..=surface {
                        let id = chunk.get(lx, y, lz);
                        *counts.entry(id).or_default() += 1;
                        if id == AIR && y >= 3 && y <= surface - 5 {
                            cave_air += 1;
                        }
                        if id == DIAMOND_ORE {
                            max_diamond_y = max_diamond_y.max(y);
                        }
                        if id == GOLD_ORE {
                            max_gold_y = max_gold_y.max(y);
                        }
                        // Bem embaixo, pedra comum não existe mais:
                        // é ardósia, minério, bedrock ou lava de caverna.
                        if y <= 8 && id == STONE {
                            panic!("pedra comum em y={y}, devia ser ardósia");
                        }
                    }
                }
            }
        }
    }
    assert!(cave_air > 2_000, "cavernas de menos: {cave_air} células de ar no subsolo");
    for ore in [COAL_ORE, COPPER_ORE, IRON_ORE, GOLD_ORE, LAPIS_ORE, REDSTONE_ORE, DIAMOND_ORE] {
        assert!(
            counts.get(&ore).copied().unwrap_or(0) > 0,
            "minério {ore:?} não apareceu em 49 chunks"
        );
    }
    // Carvão (raso e comum) tem que ser bem mais frequente que diamante.
    assert!(counts[&COAL_ORE] > counts[&DIAMOND_ORE] * 3);
    assert!(counts.get(&DEEPSLATE).copied().unwrap_or(0) > 5_000);
    assert!(counts.get(&GRAVEL).copied().unwrap_or(0) > 0, "bolsões de cascalho");
    assert!(counts.get(&LAVA).copied().unwrap_or(0) > 0, "lava no fundo de caverna");
    assert!(max_diamond_y <= 80, "diamante alto demais: y={max_diamond_y} (exibido {})", max_diamond_y - 64);
    assert!(max_gold_y <= 96, "ouro alto demais: y={max_gold_y} (exibido {})", max_gold_y - 64);

    // Determinístico: mesma seed, mesmo subsolo; seed diferente, outro.
    let a = generate_chunk(seed, ChunkPos::new(1, 1));
    let b = generate_chunk(seed, ChunkPos::new(1, 1));
    let c = generate_chunk(seed + 1, ChunkPos::new(1, 1));
    assert_eq!(a.blocks(), b.blocks());
    assert_ne!(a.blocks(), c.blocks());
}

#[test]
fn luz_ceu_tocha_e_edicao_localizada() {
    let mut world = World::new(1);
    // Chão de pedra e uma tocha em cima, a céu aberto.
    for x in 0..16 {
        for z in 0..16 {
            world.set_block(IVec3::new(x, 40, z), STONE);
        }
    }
    world.set_block(IVec3::new(8, 41, 8), TORCH);
    let (sky, block) = world.get_light(IVec3::new(8, 41, 8));
    assert_eq!(sky, 15, "céu aberto");
    assert_eq!(block, 14, "tocha emite 14");
    assert_eq!(world.get_light(IVec3::new(9, 41, 8)).1, 13, "perde 1 por bloco");
    assert_eq!(world.get_light(IVec3::new(13, 41, 8)).1, 9);
    assert_eq!(world.get_light(IVec3::new(8, 40, 8)), (0, 0), "dentro da pedra é escuro");

    // Teto de pedra: embaixo dele a luz do céu cai (só entra de lado).
    for x in 4..12 {
        for z in 4..12 {
            world.set_block(IVec3::new(x, 45, z), STONE);
        }
    }
    let under_roof = world.get_light(IVec3::new(8, 44, 8)).0;
    assert!(under_roof < 15, "embaixo do teto não pode ser céu cheio: {under_roof}");

    // Tirar a tocha apaga a luz de bloco (atualização localizada).
    world.set_block(IVec3::new(8, 41, 8), AIR);
    assert_eq!(world.get_light(IVec3::new(8, 41, 8)).1, 0);
    assert_eq!(world.get_light(IVec3::new(13, 41, 8)).1, 0);

    // Caixa fechada: interior sem luz do céu nenhuma.
    let mut world = World::new(1);
    for x in 6..10 {
        for z in 6..10 {
            world.set_block(IVec3::new(x, 40, z), STONE);
            world.set_block(IVec3::new(x, 44, z), STONE);
        }
    }
    for y in 41..44 {
        for i in 6..10 {
            world.set_block(IVec3::new(6, y, i), STONE);
            world.set_block(IVec3::new(9, y, i), STONE);
            world.set_block(IVec3::new(i, y, 6), STONE);
            world.set_block(IVec3::new(i, y, 9), STONE);
        }
    }
    assert_eq!(world.get_light(IVec3::new(7, 42, 7)).0, 0, "caixa fechada é escura");
    // Tocha dentro da caixa acende o interior.
    world.set_block(IVec3::new(7, 41, 7), TORCH);
    assert!(world.get_light(IVec3::new(8, 42, 8)).1 >= 11);
}

#[test]
fn luz_atravessa_borda_do_chunk() {
    let mut world = World::new(1);
    // Garante os dois chunks (vazios, via edição) e põe tocha na borda.
    world.set_block(IVec3::new(16, 40, 8), STONE);
    world.set_block(IVec3::new(15, 41, 8), TORCH);
    assert_eq!(world.get_light(IVec3::new(16, 41, 8)).1, 13, "luz cruza a borda");
    assert_eq!(world.get_light(IVec3::new(18, 41, 8)).1, 11);
    // E apagar a tocha apaga do outro lado também.
    world.set_block(IVec3::new(15, 41, 8), AIR);
    assert_eq!(world.get_light(IVec3::new(16, 41, 8)).1, 0);
}

#[test]
fn brilho_da_face_noite_mantem_tocha() {
    // Meio-dia a céu aberto: brilho cheio.
    let noon = face_brightness(15, 0, 1.0);
    assert!(noon[0] > 0.95);
    // Meia-noite a céu aberto: escuro, mas não preto absoluto.
    let midnight = face_brightness(15, 0, 0.08);
    assert!(midnight[0] < 0.25 && midnight[0] > 0.0);
    // Caverna com tocha perto, de noite: a luz de bloco manda.
    let cave_torch = face_brightness(0, 13, 0.08);
    assert!(cave_torch[0] > 0.7);
    assert!(cave_torch[0] > cave_torch[2], "luz de bloco é quente (R > B)");
    // Caverna sem tocha: quase escuro.
    assert!(face_brightness(0, 0, 1.0)[0] < 0.1);
}

#[test]
fn texturas_procedurais_atlas_e_mips() {
    let atlas = generate_atlas();
    assert_eq!(atlas.len(), (jogo_voxel::texture::atlas_layers() * TILE_SIZE * TILE_SIZE * 4) as usize);
    assert_eq!(atlas, generate_atlas(), "atlas tem que ser determinístico");

    let tile_bytes = (TILE_SIZE * TILE_SIZE * 4) as usize;
    let tile = |t: u16| &atlas[t as usize * tile_bytes..(t as usize + 1) * tile_bytes];
    // Tiles diferentes têm desenhos diferentes.
    assert_ne!(tile(0), tile(2));
    assert_ne!(tile(3), tile(13));
    // Vidro: centro quase transparente, borda opaca.
    let glass = tile(TILE_GLASS);
    let center_alpha = glass[(((TILE_SIZE/2) * TILE_SIZE + TILE_SIZE/2) * 4 + 3) as usize];
    let border_alpha = glass[3];
    assert!(center_alpha < 80 && border_alpha == 255);
    // Tocha: canto transparente, chama opaca.
    let torch = tile(TILE_TORCH);
    assert_eq!(torch[3], 0);
    assert_eq!(torch[(((TILE_SIZE/5) * TILE_SIZE + TILE_SIZE/2) * 4 + 3) as usize], 255);

    // Mipmaps: lado cai pela metade até 1x1.
    for level in 0..MIP_LEVELS {
        let (side, data) = tile_mip(&atlas, 0, level);
        assert_eq!(side, TILE_SIZE >> level);
        assert_eq!(data.len(), (side * side * 4) as usize);
    }
}

#[test]
fn frustum_descarta_chunk_fora_da_tela() {
    // Câmera na origem olhando para -Z (norte), FOV 75°.
    let mvp = mat_mul(
        perspective(75f32.to_radians(), 16.0 / 9.0, 0.1, 200.0),
        view_matrix(Vec3::new(0.0, 40.0, 0.0), Vec3::new(0.0, 0.0, -1.0)),
    );
    let frustum = Frustum::from_view_proj(mvp);
    let chunk_aabb = |ox: f32, oz: f32| Aabb {
        min: Vec3::new(ox, 0.0, oz),
        max: Vec3::new(ox + 16.0, 128.0, oz + 16.0),
    };
    assert!(frustum.intersects_aabb(chunk_aabb(-8.0, -48.0)), "na frente aparece");
    assert!(!frustum.intersects_aabb(chunk_aabb(-8.0, 32.0)), "atrás não desenha");
    assert!(!frustum.intersects_aabb(chunk_aabb(160.0, -48.0)), "longe do lado não desenha");
    assert!(!frustum.intersects_aabb(chunk_aabb(-8.0, -400.0)), "além do far não desenha");
    assert!(frustum.intersects_aabb(chunk_aabb(-8.0, -8.0)), "chunk da câmera aparece");

    // Virando para +X, o que estava na frente sai e o lado entra.
    let mvp = mat_mul(
        perspective(75f32.to_radians(), 16.0 / 9.0, 0.1, 200.0),
        view_matrix(Vec3::new(0.0, 40.0, 0.0), Vec3::new(1.0, 0.0, 0.0)),
    );
    let frustum = Frustum::from_view_proj(mvp);
    assert!(frustum.intersects_aabb(chunk_aabb(32.0, -8.0)));
    assert!(!frustum.intersects_aabb(chunk_aabb(-48.0, -8.0)));
}

#[test]
fn threads_de_geracao_entregam_chunk_igual_ao_sincrono() {
    let mut pool = GenerationPool::new(3);
    assert_eq!(pool.worker_count(), 3);
    let positions = [
        ChunkPos::new(0, 0),
        ChunkPos::new(1, 0),
        ChunkPos::new(-2, 3),
        ChunkPos::new(5, -5),
    ];
    for pos in positions {
        pool.submit(777, pos);
    }
    assert_eq!(pool.in_flight(), 4);
    let mut received: HashMap<ChunkPos, Vec<BlockId>> = HashMap::new();
    let deadline = Instant::now() + Duration::from_secs(30);
    while received.len() < positions.len() {
        if let Some((dimension, seed, chunk)) = pool.try_recv() {
            assert_eq!((dimension, seed), (Dimension::Overworld, 777));
            received.insert(chunk.pos, chunk.blocks().to_vec());
        } else {
            assert!(Instant::now() < deadline, "threads não entregaram a tempo");
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    assert_eq!(pool.in_flight(), 0);
    for pos in positions {
        let expected = generate_chunk(777, pos);
        assert_eq!(
            received[&pos],
            expected.blocks(),
            "chunk da thread tem que ser idêntico ao síncrono"
        );
    }
}

#[test]
fn streaming_assincrono_plano_e_cancelamento() {
    let mut world = World::new(42);
    let mut st = ChunkStreamer::new(StreamConfig {
        radius: 2,
        unload_margin: 1,
        load_budget: 2,
    });
    // Plano pede no máximo o orçamento, do mais perto para o mais longe,
    // sem gerar nada na hora.
    let plan = st.plan(&mut world, ChunkPos::new(0, 0), 3);
    assert_eq!(plan.load_requests.len(), 3);
    assert_eq!(plan.load_requests[0], ChunkPos::new(0, 0));
    assert_eq!(world.chunk_count(), 0, "plano não gera na thread principal");
    assert!(st.is_loading(ChunkPos::new(0, 0)));

    // Entregar ativa; entregar de novo (duplicado) é recusado.
    assert!(st.complete_load(ChunkPos::new(0, 0)));
    assert!(st.is_active(ChunkPos::new(0, 0)));
    assert!(!st.complete_load(ChunkPos::new(0, 0)));

    // Voar para longe cancela os pedidos em voo que ficaram para trás.
    let plan = st.plan(&mut world, ChunkPos::new(40, 40), 3);
    assert_eq!(plan.cancelled.len(), 2, "os 2 em voo restantes cancelam");
    assert!(!st.complete_load(plan.cancelled[0]), "resultado cancelado é descartado");

    // Chunk editado guardado ativa na hora pelo plano, sem pedido de geração.
    let mut world = World::new(42);
    let mut st = ChunkStreamer::new(StreamConfig {
        radius: 1,
        unload_margin: 1,
        load_budget: 2,
    });
    world.set_block(IVec3::new(3, 60, 3), TORCH); // edição no chunk (0,0)
    let plan = st.plan(&mut world, ChunkPos::new(0, 0), 100);
    assert!(plan.loaded.contains(&ChunkPos::new(0, 0)));
    assert!(!plan.load_requests.contains(&ChunkPos::new(0, 0)));
    assert!(st.is_active(ChunkPos::new(0, 0)));
}
