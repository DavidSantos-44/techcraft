//! Testes da rodada performance/visual: meshing em thread idêntico ao
//! síncrono, occlusion culling conservador, presets, F3/fonte, sombra
//! (matriz da luz) e validação dos shaders WGSL sem GPU.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use jogo_voxel::block::{BlockId, BlockRegistry, AIR, GLASS, GRASS, LEAVES, STONE, TORCH, WATER, WOOD_SLAB_BOTTOM};
use jogo_voxel::chunk::{Chunk, ChunkPos, WORLD_HEIGHT, WORLD_MIN_Y};
use jogo_voxel::light::{compute_chunk_light, compute_chunk_light_ambient};
use jogo_voxel::hud::{build_debug_overlay, push_text};
use jogo_voxel::jobs::MeshPool;
use jogo_voxel::math::{light_space_matrix, transform_point, IVec3, Vec3};
use jogo_voxel::meshing::{
    mesh_chunk, mesh_chunk_sections, mesh_snapshot, mesh_snapshot_sections, ChunkSnapshot,
};
use jogo_voxel::occlusion::{
    chunk_connectivity, connectivity_from, connectivity_with_summaries, faces_connected,
    visible_sections, SectionPos, FULLY_CONNECTED, SECTIONS_PER_CHUNK,
};
use jogo_voxel::perf::{DebugInfo, FpsMeter, GraphicsPreset, SamplerConfig, SamplerFilter};
use jogo_voxel::sky::DayCycle;
use jogo_voxel::world::World;

fn world_with_area() -> World {
    let mut world = World::new(20261212);
    world.generate_area(ChunkPos::new(0, 0), 1);
    world
}

#[test]
fn snapshot_e_thread_geram_mesh_identica_a_sincrona() {
    let world = world_with_area();
    let pos = ChunkPos::new(0, 0);
    let chunk = world.chunk(pos).unwrap();
    let sync_full = mesh_chunk(chunk, &world.registry, |p| world.get_block(p), |p| {
        world.get_light(p)
    });
    let sync_sections = mesh_chunk_sections(chunk, &world.registry, |p| world.get_block(p), |p| {
        world.get_light(p)
    });

    let snapshot = ChunkSnapshot::capture(chunk, |p| world.get_block(p), |p| world.get_light(p));
    assert_eq!(mesh_snapshot(&snapshot, &world.registry), sync_full);
    assert_eq!(mesh_snapshot_sections(&snapshot, &world.registry), sync_sections);
    assert_eq!(sync_sections.len(), SECTIONS_PER_CHUNK);
    // Seções somam pelo menos a mesh inteira (fronteira quebra fusão).
    let section_quads: usize = sync_sections.iter().map(|m| m.quad_count()).sum();
    assert!(section_quads >= sync_full.quad_count());

    // Pela thread de verdade, com sequência: resultado idêntico.
    let mut pool = MeshPool::new(2);
    let snapshot = ChunkSnapshot::capture(chunk, |p| world.get_block(p), |p| world.get_light(p));
    pool.submit(3, 7, snapshot, world.registry.clone());
    let deadline = Instant::now() + Duration::from_secs(10);
    let result = loop {
        if let Some(result) = pool.try_recv() {
            break result;
        }
        assert!(Instant::now() < deadline, "thread de meshing não respondeu");
        std::thread::sleep(Duration::from_millis(1));
    };
    assert_eq!(result.pos, pos);
    assert_eq!(result.seq, 7);
    assert_eq!(result.epoch, 3);
    assert_eq!(result.sections, sync_sections);
    assert_eq!(result.quad_count, section_quads);
    assert_eq!(result.connectivity, chunk_connectivity(chunk, &world.registry));
    assert_eq!(pool.in_flight(), 0);
}

#[test]
fn conectividade_secao_selada_aberta_e_tunel() {
    let registry = BlockRegistry::new();
    // Seção toda de pedra: nenhuma face conecta com nenhuma.
    let mut solid = Chunk::new(ChunkPos::new(0, 0));
    for y in 0..16 {
        for z in 0..16 {
            for x in 0..16 {
                solid.set(x, y, z, STONE);
            }
        }
    }
    let conn = chunk_connectivity(&solid, &registry);
    assert_eq!(conn[0], 0);
    // Seção de cima vazia: tudo conectado.
    assert_eq!(conn[7], FULLY_CONNECTED);

    // Túnel reto oeste-leste no meio da seção selada: só -X/+X ligam.
    let mut tunnel = solid.clone();
    for x in 0..16 {
        tunnel.set(x, 8, 8, AIR);
    }
    let conn = chunk_connectivity(&tunnel, &registry)[0];
    assert!(faces_connected(conn, 0, 1), "oeste liga com leste pelo túnel");
    assert!(faces_connected(conn, 1, 0));
    assert!(!faces_connected(conn, 0, 3), "túnel não liga com o topo");
    assert!(!faces_connected(conn, 2, 3));
}

#[test]
fn occlusion_conservador_nao_some_com_o_visivel() {
    // Mundo plano: grama em y=32 (seção 2), pedra embaixo. Câmera na
    // superfície: seções subterrâneas seladas não podem ser visíveis,
    // mas tudo da superfície para cima tem que estar.
    let registry = BlockRegistry::new();
    let mut active = HashSet::new();
    let mut connectivity = HashMap::new();
    for cz in -1..=1 {
        for cx in -1..=1 {
            let pos = ChunkPos::new(cx, cz);
            active.insert(pos);
            let mut chunk = Chunk::new(pos);
            for y in 0..32 {
                for z in 0..16 {
                    for x in 0..16 {
                        chunk.set(x, y, z, STONE);
                    }
                }
            }
            for z in 0..16 {
                for x in 0..16 {
                    chunk.set(x, 32, z, GRASS);
                }
            }
            for (section, conn) in chunk_connectivity(&chunk, &registry).iter().enumerate() {
                connectivity.insert(SectionPos::new(pos, section), *conn);
            }
        }
    }
    let visible = visible_sections(Vec3::new(8.5, 34.0, 8.5), &connectivity, &active);
    for pos in &active {
        assert!(visible.contains(&SectionPos::new(*pos, 2)), "superfície visível");
        assert!(visible.contains(&SectionPos::new(*pos, 7)), "céu visível");
        assert!(!visible.contains(&SectionPos::new(*pos, 0)), "fundo selado não desenha");
        assert!(!visible.contains(&SectionPos::new(*pos, 1)), "subsolo selado não desenha");
    }

    // Sem dados de conectividade: conservador, tudo visível.
    let visible = visible_sections(Vec3::new(8.5, 34.0, 8.5), &HashMap::new(), &active);
    assert_eq!(visible.len(), active.len() * SECTIONS_PER_CHUNK);

    // Câmera fora do mundo ativo: tudo visível (não arrisca).
    let visible = visible_sections(Vec3::new(5000.0, 34.0, 5000.0), &connectivity, &active);
    assert_eq!(visible.len(), active.len() * SECTIONS_PER_CHUNK);
}

#[test]
fn presets_e_medidor_de_fps() {
    assert_eq!(GraphicsPreset::default(), GraphicsPreset::Bonito);
    let leve = GraphicsPreset::Leve.settings();
    let bonito = GraphicsPreset::Bonito.settings();
    let ultra = GraphicsPreset::Ultra.settings();
    // Recalibrado pelo FPS real (147-180 -> ~100 com raio 7/1536):
    // Bonito volta a raio 6 e sombra 1280, meta >120 FPS.
    assert_eq!(bonito.radius, 6);
    assert_eq!(bonito.shadow_resolution, 1280);
    assert_eq!(leve.shadow_resolution, 0, "Leve sem sombra");
    assert!(leve.radius < bonito.radius && bonito.radius < ultra.radius);
    assert!(ultra.shadow_resolution > bonito.shadow_resolution);
    for settings in [leve, bonito, ultra] {
        assert!(settings.occlusion_culling);
        assert!(settings.fog_start_frac < settings.fog_end_frac);
        assert!(settings.upload_budget > 0 && settings.mesh_in_flight > 0);
    }
    assert_eq!(GraphicsPreset::Leve.next(), GraphicsPreset::Bonito);
    assert_eq!(GraphicsPreset::Ultra.next(), GraphicsPreset::Leve);

    let mut meter = FpsMeter::default();
    for _ in 0..120 {
        meter.update(1.0 / 60.0);
    }
    assert!((meter.fps() - 60.0).abs() < 2.0, "fps {}", meter.fps());
    assert!((meter.frame_ms() - 16.7).abs() < 0.6);
    meter.update(0.1);
    assert!(meter.worst_frame_ms() >= 99.0);
    meter.update(f32::NAN); // não envenena
    assert!(meter.fps().is_finite());
}

#[test]
fn debug_f3_texto_e_fonte() {
    let info = DebugInfo {
        fps: 60.0,
        frame_ms: 16.7,
        chunks_loaded: 169,
        sections_drawn: 300,
        sections_total: 1352,
        quads_drawn: 42_000,
        position: [8.5, 40.0, -3.2],
        biome: "PLANICIE".to_string(),
        seed: 20261212,
        preset: GraphicsPreset::Bonito,
        radius: 6,
        shadow_resolution: 1024,
        ..Default::default()
    };
    let lines = info.lines();
    assert!(lines.iter().any(|l| l.contains("FPS 60")));
    assert!(lines.iter().any(|l| l.contains("PLANICIE")));
    assert!(lines.iter().any(|l| l.contains("BONITO")));
    assert!(lines.iter().any(|l| l.contains("1024")));

    let overlay = build_debug_overlay(16.0 / 9.0, &lines);
    assert!(overlay.len() > 1000, "painel + texto geram geometria");
    assert!(overlay.iter().all(|v| v.position[0] >= -1.0 && v.position[1] <= 1.0));

    // Fonte: texto diferente gera geometria diferente; espaço não desenha.
    let mut a = Vec::new();
    push_text(&mut a, "FPS", -0.9, 0.9, 0.01, 1.0, [1.0; 4]);
    let mut b = Vec::new();
    push_text(&mut b, "   ", -0.9, 0.9, 0.01, 1.0, [1.0; 4]);
    assert!(!a.is_empty());
    assert!(b.is_empty());
}

#[test]
fn matriz_da_luz_e_direcao_do_sol() {
    let day = DayCycle { time_of_day: 0.25, ..DayCycle::default() };
    let sun = day.sun_direction();
    assert!(sun.y > 0.8, "meio-dia sol alto: {sun:?}");
    let night = DayCycle { time_of_day: 0.75, ..DayCycle::default() };
    assert!(night.sun_direction().y < 0.0);
    assert!(night.sun_elevation() < 0.0);

    let center = Vec3::new(100.04, 40.0, -50.0); // fora da fronteira de texel
    let m = light_space_matrix(center, sun, 64.0, 128.0 / 1024.0);
    let clip = transform_point(m, center);
    assert!(clip[0].abs() < 0.05 && clip[1].abs() < 0.05, "centro no meio do mapa: {clip:?}");
    assert!((0.0..1.0).contains(&clip[2]), "profundidade dentro do clip: {clip:?}");
    // Ponto 32 blocos para o lado continua dentro do mapa de raio 64.
    let side = transform_point(m, center + Vec3::new(32.0, 0.0, 0.0));
    assert!(side[0].abs() <= 1.0 && side[1].abs() <= 1.0);
    // Encaixe na grade de texels: andar 1 cm não muda a matriz.
    let m2 = light_space_matrix(center + Vec3::new(0.01, 0.0, 0.0), sun, 64.0, 128.0 / 1024.0);
    assert_eq!(m, m2, "sombra estável em movimento pequeno");
}

#[test]
fn shaders_wgsl_validam_sem_gpu() {
    for (name, source) in [
        ("mundo", jogo_voxel::shaders::world_shader()),
        ("sombra", jogo_voxel::shaders::SHADOW_SHADER),
        ("hud", jogo_voxel::shaders::HUD_SHADER),
    ] {
        let module = naga::front::wgsl::parse_str(source)
            .unwrap_or_else(|e| panic!("shader {name} não parseou: {e}"));
        let mut validator = naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        );
        validator
            .validate(&module)
            .unwrap_or_else(|e| panic!("shader {name} inválido: {e:?}"));
    }
}

#[test]
fn samplers_de_todos_os_presets_sao_validos_no_wgpu() {
    // Regressao da janela branca de 2026-12-12 no Windows do David:
    // atlas com anisotropy_clamp=4 e min_filter=Nearest gerou
    // "Invalid filter mode for minFilter: Nearest. When anisotropic
    // clamp is not 1, all filter modes must be linear" e o processo
    // fechou antes do primeiro frame. Nenhum preset pode voltar a isso.
    for preset in [
        GraphicsPreset::Leve,
        GraphicsPreset::Bonito,
        GraphicsPreset::Ultra,
    ] {
        let settings = preset.settings();
        let atlas = settings.atlas_sampler();
        assert!(atlas.is_valid_wgpu(), "{preset:?} atlas invalido: {atlas:?}");
        // Textura pixelada nitida: Nearest exige anisotropia 1.
        assert_eq!(atlas.mag_filter, SamplerFilter::Nearest);
        assert_eq!(atlas.min_filter, SamplerFilter::Nearest);
        assert_eq!(atlas.anisotropy_clamp, 1, "{preset:?} anisotropia do atlas");

        let shadow = settings.shadow_sampler();
        assert!(shadow.is_valid_wgpu(), "{preset:?} sombra invalida: {shadow:?}");
        assert_eq!(shadow.anisotropy_clamp, 1);
    }

    // A combinacao exata que quebrou continua sendo detectada como
    // invalida pela validacao pura.
    let quebrada = SamplerConfig {
        mag_filter: SamplerFilter::Nearest,
        min_filter: SamplerFilter::Nearest,
        mipmap_filter: SamplerFilter::Linear,
        anisotropy_clamp: 4,
    };
    assert!(!quebrada.is_valid_wgpu());
    // E anisotropia so e valida com tudo Linear.
    let valida = SamplerConfig {
        mag_filter: SamplerFilter::Linear,
        min_filter: SamplerFilter::Linear,
        mipmap_filter: SamplerFilter::Linear,
        anisotropy_clamp: 8,
    };
    assert!(valida.is_valid_wgpu());
}

#[test]
fn cache_de_sombra_reaproveita_e_respeita_matriz() {
    use jogo_voxel::perf::ShadowCache;
    let sun = Vec3::new(0.45, 0.85, 0.28).normalized();
    let base = light_space_matrix(Vec3::new(8.5, 45.0, 8.5), sun, 96.0, 192.0 / 2048.0);
    let mut cache = ShadowCache::default();
    // Primeiro frame desenha; parado, os seguintes reaproveitam com a
    // MESMA matriz (amostrar com matriz nova deslocaria a sombra).
    let (m, redraw) = cache.decide(true, 2048, base, 0.0);
    assert!(redraw && m == base);
    for i in 1..8 {
        let (m, redraw) = cache.decide(true, 2048, base, i as f32 / 80.0);
        assert!(!redraw && m == base, "frame {i} devia reaproveitar");
    }
    // Refresh por idade (vento/sol vivos a 10 Hz).
    let (_, redraw) = cache.decide(true, 2048, base, 0.11);
    assert!(redraw, "idade máxima força redesenho");
    // Andar longe o bastante muda a matriz além do limiar: redesenha
    // mesmo dentro da idade máxima.
    let moved = light_space_matrix(Vec3::new(30.5, 45.0, 8.5), sun, 96.0, 192.0 / 2048.0);
    let (m, redraw) = cache.decide(true, 2048, moved, 0.12);
    assert!(redraw && m == moved);
    // Invalidação (chunk subiu) e troca de resolução forçam.
    cache.invalidate();
    assert!(cache.decide(true, 2048, moved, 0.13).1);
    assert!(cache.decide(true, 1280, moved, 0.14).1);
    // Desligar invalida: religar sempre redesenha.
    assert!(!cache.decide(false, 1280, moved, 0.15).1);
    assert!(cache.decide(true, 1280, moved, 0.16).1);
    assert!(cache.redraws >= 5 && cache.skips >= 7);
}

#[test]
fn cache_de_occlusion_so_recalcula_quando_chave_muda() {
    use jogo_voxel::occlusion::VisibleCache;
    let mut cache = VisibleCache::default();
    let eye = Vec3::new(8.5, 45.0, 8.5);
    let mut computes = 0;
    for _ in 0..10 {
        let visible = cache.get_or_compute(eye, 7, 289, 8, || {
            computes += 1;
            HashSet::new()
        });
        assert!(visible.is_empty());
    }
    assert_eq!(computes, 1, "parado: BFS uma vez só");
    assert_eq!(cache.hits, 9);
    // Versão nova (chunk subiu) recalcula; seção nova também.
    cache.get_or_compute(eye, 8, 289, 8, || {
        computes += 1;
        HashSet::new()
    });
    cache.get_or_compute(Vec3::new(40.5, 45.0, 8.5), 8, 289, 8, || {
        computes += 1;
        HashSet::new()
    });
    assert_eq!(computes, 3);
}

#[test]
fn pior_frame_decai_em_vez_de_travar_no_carregamento() {
    let mut meter = FpsMeter::default();
    meter.update(0.5); // stall de carregamento
    assert!(meter.worst_frame_ms() >= 499.0);
    for _ in 0..240 {
        meter.update(1.0 / 80.0); // 3 s a 80 FPS
    }
    assert!(
        meter.worst_frame_ms() < 130.0,
        "PIOR devia decair, está {}",
        meter.worst_frame_ms()
    );
    assert!(meter.worst_frame_ms() >= 12.5);
}

// ---- Frente B (v8): altura 256 + skip por seção sem mudar resultado ----

#[test]
fn altura_256_e_resumos_por_secao_exatos() {
    assert_eq!(WORLD_HEIGHT, 256);
    assert_eq!(WORLD_MIN_Y, -64);
    assert_eq!(SECTIONS_PER_CHUNK, 16);
    let mut chunk = Chunk::new(ChunkPos::new(0, 0));
    assert!(chunk.section_summaries().iter().all(|s| s.is_empty()));
    chunk.set(1, 20, 1, STONE); // seção 1: opaco cubo cheio
    chunk.set(2, 20, 1, TORCH); // emissivo não-opaco, forma especial
    chunk.set(3, 20, 1, GLASS); // não-opaco cubo cheio
    chunk.set(4, 20, 1, WOOD_SLAB_BOTTOM); // forma especial
    let s = chunk.section_summary(1);
    assert_eq!(s.non_air, 4);
    assert_eq!(s.opaque, 1, "só a pedra é opaca: {s:?}");
    assert_eq!(s.emissive, 1);
    assert_eq!(s.full_cube, 2, "pedra + vidro");
    assert_eq!(s.opaque_full_cube, 1);
    // Remover volta as contagens ao exato (máscara pode guardar bit velho).
    chunk.set(1, 20, 1, AIR);
    chunk.set(2, 20, 1, AIR);
    let s = chunk.section_summary(1);
    assert_eq!((s.non_air, s.opaque, s.emissive), (2, 0, 0));
    // from_blocks recalcula igual.
    let rebuilt = Chunk::from_blocks(ChunkPos::new(0, 0), chunk.blocks().to_vec()).unwrap();
    for (a, b) in chunk.section_summaries().iter().zip(rebuilt.section_summaries()) {
        assert_eq!(
            (a.non_air, a.opaque, a.emissive, a.full_cube, a.opaque_full_cube),
            (b.non_air, b.opaque, b.emissive, b.full_cube, b.opaque_full_cube)
        );
    }
}

#[test]
fn mesh_skip_secao_vazia_e_opaca_cercada_nao_esconde_face() {
    let registry = BlockRegistry::new();
    // Chunk vazio cercado de pedra: borda não cria face nesta seção.
    let empty = Chunk::new(ChunkPos::new(0, 0));
    let sections = mesh_chunk_sections(&empty, &registry, |_| STONE, |_| (0, 0));
    assert!(sections.iter().all(|m| m.is_empty()));
    // Chunk todo pedra cercado de pedra: nenhuma face visível.
    let mut solid = Chunk::new(ChunkPos::new(0, 0));
    for y in 0..WORLD_HEIGHT {
        for z in 0..16 {
            for x in 0..16 {
                solid.set(x, y, z, STONE);
            }
        }
    }
    let sections = mesh_chunk_sections(&solid, &registry, |_| STONE, |_| (0, 0));
    assert!(sections.iter().all(|m| m.is_empty()), "subsolo selado sem quads");
    // No snapshot, y fora do mundo é ar (como sempre foi): só as
    // faces do fundo (y=0) e do topo (y=256) aparecem, 1 quad cada;
    // as seções do meio são puladas igual ao síncrono.
    let snap = ChunkSnapshot::capture(&solid, |_| STONE, |_| (0, 0));
    let snap_sections = mesh_snapshot_sections(&snap, &registry);
    assert_eq!(snap_sections[0].quad_count(), 1, "face do fundo do mundo");
    assert_eq!(snap_sections[SECTIONS_PER_CHUNK - 1].quad_count(), 1, "face do topo");
    assert!(snap_sections[1..SECTIONS_PER_CHUNK - 1]
        .iter()
        .all(|m| m.is_empty()));
    // O mesmo chunk cercado de ar: faces da casca aparecem (skip não esconde).
    let sections = mesh_chunk_sections(&solid, &registry, |_| AIR, |_| (15, 0));
    assert!(sections.iter().all(|m| m.quad_count() > 0));
    // Laje cercada de pedra tem face interna: seção não pode ser pulada.
    let mut slab = solid.clone();
    slab.set(8, 8, 8, WOOD_SLAB_BOTTOM);
    let sections = mesh_chunk_sections(&slab, &registry, |_| STONE, |_| (0, 0));
    assert!(sections[0].quad_count() > 0, "face interna da laje desenhada");
    assert!(sections[1..].iter().all(|m| m.is_empty()));
}

#[test]
fn conectividade_com_resumos_igual_ao_accessor() {
    let registry = BlockRegistry::new();
    let mut chunk = Chunk::new(ChunkPos::new(0, 0));
    // Padrão determinístico misto + extremos (seção 0 selada, topo vazio).
    for y in 0..WORLD_HEIGHT {
        for z in 0..16 {
            for x in 0..16 {
                let id = if y < 16 {
                    STONE
                } else if (x * 7 + y * 13 + z * 29) % 5 == 0 {
                    STONE
                } else if (x + y + z) % 11 == 0 {
                    GLASS
                } else {
                    AIR
                };
                chunk.set(x, y, z, id);
            }
        }
    }
    let via_chunk = chunk_connectivity(&chunk, &registry);
    let via_accessor = connectivity_from(&|x, y, z| chunk.get(x, y, z), &registry);
    let via_summaries = connectivity_with_summaries(
        &|x, y, z| chunk.get(x, y, z),
        &registry,
        chunk.section_summaries(),
    );
    assert_eq!(via_chunk, via_accessor);
    assert_eq!(via_summaries, via_accessor);
    assert_eq!(via_chunk[0], 0);
}

#[test]
fn snapshot_borda_exata_e_resumos() {
    let mut chunk = Chunk::new(ChunkPos::new(2, -3));
    for y in (0..WORLD_HEIGHT).step_by(17) {
        for z in 0..16 {
            for x in 0..16 {
                chunk.set(x, y, z, if (x + z) % 2 == 0 { GRASS } else { STONE });
            }
        }
    }
    let neighbor = |p: IVec3| -> BlockId {
        if (p.x + p.y * 3 + p.z * 7).rem_euclid(3) == 0 { GLASS } else { STONE }
    };
    let neighbor_light = |p: IVec3| ((p.x.rem_euclid(16)) as u8, (p.z.rem_euclid(16)) as u8);
    let snap = ChunkSnapshot::capture(&chunk, neighbor, neighbor_light);
    let (ox, oz) = chunk.pos.origin();
    for y in 0..WORLD_HEIGHT {
        for z in -1..=16 {
            for x in -1..=16 {
                let expected = if (0..16).contains(&x) && (0..16).contains(&z) {
                    chunk.get(x, y, z)
                } else {
                    neighbor(IVec3::new(ox + x, y, oz + z))
                };
                assert_eq!(snap.block_local(x, y, z), expected, "({x},{y},{z})");
            }
        }
    }
    assert_eq!(snap.section_summaries(), chunk.section_summaries());
}

/// Referência célula a célula do algoritmo de luz original (antes
/// do skip por seção), para provar igualdade bit a bit.
fn luz_referencia(
    chunk: &Chunk,
    registry: &BlockRegistry,
    border: &dyn Fn(IVec3) -> (BlockId, u8, u8),
    ambient: Option<u8>,
) -> (Vec<u8>, Vec<u8>) {
    use std::collections::VecDeque;
    let volume = Chunk::volume();
    let (mut sky, mut block) = (vec![0u8; volume], vec![0u8; volume]);
    let (ox, oz) = chunk.pos.origin();
    let mut sky_q: VecDeque<(i32, i32, i32)> = VecDeque::new();
    let mut block_q: VecDeque<(i32, i32, i32)> = VecDeque::new();
    if let Some(ambient) = ambient {
        for y in 0..WORLD_HEIGHT {
            for z in 0..16 {
                for x in 0..16 {
                    if !registry.get(chunk.get(x, y, z)).opaque {
                        sky[Chunk::cell_index(x, y, z)] = ambient;
                    }
                }
            }
        }
    } else {
        for z in 0..16 {
            for x in 0..16 {
                for y in (0..WORLD_HEIGHT).rev() {
                    if registry.get(chunk.get(x, y, z)).opaque {
                        break;
                    }
                    sky[Chunk::cell_index(x, y, z)] = 15;
                    if y == 0 || registry.get(chunk.get(x, y - 1, z)).opaque {
                        sky_q.push_back((x, y, z));
                    }
                }
            }
        }
    }
    const DIRS: [(i32, i32, i32); 6] =
        [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)];
    for y in 0..WORLD_HEIGHT {
        for z in 0..16 {
            for x in 0..16 {
                let def = registry.get(chunk.get(x, y, z));
                if def.emission > 0 {
                    block[Chunk::cell_index(x, y, z)] = def.emission;
                    block_q.push_back((x, y, z));
                }
                if (x == 0 || x == 15 || z == 0 || z == 15) && !def.opaque {
                    for (dx, dy, dz) in DIRS {
                        let (nx, ny, nz) = (x + dx, y + dy, z + dz);
                        if Chunk::in_bounds(nx, ny, nz) {
                            continue;
                        }
                        let (_, nsky, nblock) = border(IVec3::new(ox + nx, ny, oz + nz));
                        let i = Chunk::cell_index(x, y, z);
                        let att = def.light_attenuation.max(1);
                        if nsky.saturating_sub(att) > sky[i] {
                            sky[i] = nsky.saturating_sub(att);
                            sky_q.push_back((x, y, z));
                        }
                        if nblock.saturating_sub(att) > block[i] {
                            block[i] = nblock.saturating_sub(att);
                            block_q.push_back((x, y, z));
                        }
                    }
                }
            }
        }
    }
    for (queue, light, is_sky) in [(&mut sky_q, &mut sky, true), (&mut block_q, &mut block, false)] {
        while let Some((x, y, z)) = queue.pop_front() {
            let level = light[Chunk::cell_index(x, y, z)];
            if level <= 1 {
                continue;
            }
            for (dx, dy, dz) in DIRS {
                let (nx, ny, nz) = (x + dx, y + dy, z + dz);
                if !Chunk::in_bounds(nx, ny, nz) {
                    continue;
                }
                let ndef = registry.get(chunk.get(nx, ny, nz));
                if ndef.opaque {
                    continue;
                }
                let next = if is_sky && dy == -1 && level == 15 {
                    15
                } else {
                    level.saturating_sub(ndef.light_attenuation.max(1))
                };
                let ni = Chunk::cell_index(nx, ny, nz);
                if next > light[ni] {
                    light[ni] = next;
                    queue.push_back((nx, ny, nz));
                }
            }
        }
    }
    (sky, block)
}

#[test]
fn luz_com_skip_igual_a_referencia_celula_a_celula() {
    let registry = BlockRegistry::new();
    let mut chunk = Chunk::new(ChunkPos::new(1, 1));
    // Subsolo selado, caverna com tocha, superfície, lago, copa, torre
    // alta (seções mistas e extremas em várias alturas).
    for y in 0..100 {
        for z in 0..16 {
            for x in 0..16 {
                chunk.set(x, y, z, STONE);
            }
        }
    }
    for x in 0..16 {
        chunk.set(x, 40, 8, AIR);
        chunk.set(x, 41, 8, AIR);
    }
    chunk.set(3, 40, 8, TORCH);
    chunk.set(0, 40, 8, TORCH); // emissivo na borda
    for z in 0..16 {
        for x in 0..16 {
            chunk.set(x, 100, z, GRASS);
        }
    }
    for z in 4..10 {
        for x in 4..10 {
            chunk.set(x, 101, z, WATER);
            chunk.set(x, 110, z, LEAVES);
        }
    }
    for y in 100..200 {
        chunk.set(15, y, 15, STONE);
    }
    chunk.set(15, 200, 15, TORCH);
    let border = |p: IVec3| -> (BlockId, u8, u8) {
        // Vizinho com luz variada, inclusive fora da faixa de y.
        (AIR, (p.y.rem_euclid(16)) as u8, ((p.x + p.z).rem_euclid(16)) as u8)
    };
    for ambient in [None, Some(7)] {
        let (sky, block) = luz_referencia(&chunk, &registry, &border, ambient);
        let mut computed = chunk.clone();
        compute_chunk_light_ambient(&mut computed, &registry, border, ambient);
        for y in 0..WORLD_HEIGHT {
            for z in 0..16 {
                for x in 0..16 {
                    let i = Chunk::cell_index(x, y, z);
                    assert_eq!(
                        computed.light(x, y, z),
                        (sky[i], block[i]),
                        "ambient={ambient:?} ({x},{y},{z})"
                    );
                }
            }
        }
    }
    // E a entrada sem ambiente é a mesma coisa.
    let mut a = chunk.clone();
    let mut b = chunk.clone();
    compute_chunk_light(&mut a, &registry, border);
    compute_chunk_light_ambient(&mut b, &registry, border, None);
    assert_eq!(a.light(8, 101, 8), b.light(8, 101, 8));
}

#[test]
fn cache_debug_f3_preserva_geometria_e_atualiza_no_mesmo_frame() {
    use jogo_voxel::hud::{append_debug_overlay, DebugOverlayCache, HudVertex};
    let mut cache = DebugOverlayCache::default();
    let prefix = HudVertex { position: [0.5, 0.5], color: [1.0; 4] };
    for (aspect, lines, clear) in [
        (16.0 / 9.0, &["FPS 160", "CHUNKS 169", "BIOMA TAIGA NEVADA"][..], false),
        (16.0 / 9.0, &["FPS 175", "CHUNKS 169", "BIOMA TAIGA NEVADA"][..], false),
        (16.0 / 9.0, &["FPS 175", "BIOMA TAIGA NEVADA", ""][..], false),
        (4.0 / 3.0, &["FPS 175", "BIOMA TAIGA NEVADA", ""][..], false),
        (4.0 / 3.0, &["FPS 175", "BIOMA TAIGA NEVADA", "AEIOU Ç, Ñ & Â"][..], false),
        (4.0 / 3.0, &["FPS 175", "BIOMA TAIGA NEVADA", "AEIOU Ç, Ñ & Â"][..], true),
        (4.0 / 3.0, &[][..], false),
        (4.0 / 3.0, &["FPS 175", "CHUNKS 169"][..], false),
    ] {
        if clear {
            cache.clear();
        }
        let lines = lines.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let mut expected = vec![prefix];
        let mut measured = vec![prefix];
        append_debug_overlay(&mut expected, aspect, &lines);
        cache.append(&mut measured, aspect, &lines);
        assert_eq!(expected, measured);
    }
}

#[cfg(feature = "render")]
#[test]
fn hud_envia_o_mesmo_layout_de_24_bytes_sem_copia_intermediaria() {
    use jogo_voxel::hud::HudVertex;
    let vertices = [
        HudVertex { position: [-0.99, 0.99], color: [0.02, 0.02, 0.04, 0.72] },
        HudVertex { position: [0.75, -0.25], color: [0.92, 0.96, 1.0, 0.95] },
    ];
    assert_eq!(std::mem::size_of::<HudVertex>(), 24);
    assert_eq!(std::mem::offset_of!(HudVertex, position), 0);
    assert_eq!(std::mem::offset_of!(HudVertex, color), 8);
    let expected: Vec<_> = vertices.iter()
        .flat_map(|v| v.position.into_iter().chain(v.color).flat_map(f32::to_ne_bytes))
        .collect();
    assert_eq!(bytemuck::cast_slice::<_, u8>(&vertices), &expected[..]);
    assert_eq!(bytemuck::cast_slice::<_, u8>(&vertices[..1]), &expected[..24]);
}
