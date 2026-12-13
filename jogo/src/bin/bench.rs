//! Benchmark headless repetível de geração + meshing + CPU de frame.
//!
//! Mede uma área fixa (seed e raio por argumento) sem janela/GPU, para
//! comparar rodadas de otimização com o mesmo trabalho: geração dos
//! chunks, snapshot, meshing por seção, conectividade do occlusion
//! culling e o custo de CPU por frame em regime (occlusion com/sem
//! cache, montagem do HUD, decisões do cache de sombra). Rode com:
//!
//!   cargo run --release --bin bench            (seed padrão, raio 4, 3 repetições)
//!   cargo run --release --bin bench -- 12345 6 5
//!   TEXTURAS_MINECRAFT=.../textures.zip cargo run --release --bin bench -- 20261212 8 1

use std::collections::{HashMap, HashSet};
use std::time::Instant;

use jogo_voxel::chunk::ChunkPos;
use jogo_voxel::hud::{build_survival_hud, SlotView};
use jogo_voxel::math::{light_space_matrix, Vec3};
use jogo_voxel::meshing::{
    mesh_snapshot_sections, mesh_snapshot_sections_with_models, ChunkSnapshot,
};
use jogo_voxel::occlusion::{
    connectivity_with_summaries, visible_sections, Connectivity, SectionPos, VisibleCache,
    SECTIONS_PER_CHUNK,
};
use jogo_voxel::perf::ShadowCache;
use jogo_voxel::world::World;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let seed: u64 = args.first().and_then(|a| a.parse().ok()).unwrap_or(20261212);
    let radius: i32 = args.get(1).and_then(|a| a.parse().ok()).unwrap_or(4);
    let repeats: usize = args.get(2).and_then(|a| a.parse().ok()).unwrap_or(3).max(1);

    println!("bench: seed={seed} raio={radius} repeticoes={repeats}");
    let mut best_gen = f64::MAX;
    let mut best_mesh = f64::MAX;
    let mut chunks = 0usize;
    let mut quads = 0usize;
    // Última rodada fica para o bench de CPU de frame.
    let mut connectivity: HashMap<SectionPos, Connectivity> = HashMap::new();
    let mut active: HashSet<ChunkPos> = HashSet::new();
    for repeat in 0..repeats {
        if repeat == 0 {
            // Primeira rodada = região fria (traça as bacias do zero);
            // as seguintes são streaming quente com cache LRU.
            jogo_voxel::geography::clear_river_cache();
        }
        let t0 = Instant::now();
        let mut world = World::new(seed);
        world.generate_area(ChunkPos::new(0, 0), radius);
        let gen_secs = t0.elapsed().as_secs_f64();
        chunks = world.chunk_count();

        let positions: Vec<ChunkPos> = world.chunk_positions();
        active = positions.iter().copied().collect();
        connectivity.clear();
        let t1 = Instant::now();
        quads = 0;
        for pos in positions {
            let chunk = world.chunk(pos).expect("chunk gerado");
            // Com tint de bioma, igual ao caminho real do jogo.
            let snapshot = ChunkSnapshot::capture_tinted(
                chunk,
                |p| world.get_block(p),
                |p| world.get_light(p),
                Some(seed),
            );
            let sections = mesh_snapshot_sections(&snapshot, &world.registry);
            let conn = connectivity_with_summaries(
                &|x, y, z| snapshot.block_local(x, y, z),
                &world.registry,
                snapshot.section_summaries(),
            );
            for section in 0..SECTIONS_PER_CHUNK {
                connectivity.insert(SectionPos::new(pos, section), conn[section]);
            }
            quads += sections.iter().map(|m| m.quad_count()).sum::<usize>();
        }
        let mesh_secs = t1.elapsed().as_secs_f64();
        best_gen = best_gen.min(gen_secs);
        best_mesh = best_mesh.min(mesh_secs);
        println!(
            "  rodada {} ({}): geracao {:.1}ms  snapshot+meshing+conectividade {:.1}ms",
            repeat + 1,
            if repeat == 0 { "fria" } else { "quente" },
            gen_secs * 1000.0,
            mesh_secs * 1000.0
        );
    }
    println!(
        "melhor: {chunks} chunks, {quads} quads ({:.0}/chunk), geracao {:.1}ms ({:.2}ms/chunk), meshing {:.1}ms ({:.2}ms/chunk)",
        quads as f64 / chunks.max(1) as f64,
        best_gen * 1000.0,
        best_gen * 1000.0 / chunks.max(1) as f64,
        best_mesh * 1000.0,
        best_mesh * 1000.0 / chunks.max(1) as f64,
    );

    // ---- Modelos de bloco (v-modelos-bloco): mesma cena, com e sem ----
    // DADOS_MINECRAFT=<assets.zip/jar> liga o bake real; sem ele, só a
    // geometria própria é medida. Cena de formas: chunk denso de
    // blocos não-cubo (escada/laje/porta/tocha/planta/estação/fio),
    // o pior caso do caminho de modelos; o mundo gerado acima é o
    // caso típico (quase só cubo no greedy).
    let models = match std::env::var("DADOS_MINECRAFT") {
        Ok(path)
            if !matches!(path.trim().to_ascii_lowercase().as_str(), "" | "nenhum" | "off") =>
        {
            match jogo_voxel::vanilla_data::load_from_path(std::path::Path::new(&path)) {
                Ok(data) => {
                    println!(
                        "modelos: {}/{} convertidos, {} quads bakeados, bake total {}ms",
                        data.models.converted,
                        data.models.mapped,
                        data.models.quads_total,
                        data.bake_ms
                    );
                    Some(data.models)
                }
                Err(error) => {
                    println!("modelos: nao carregou ({error})");
                    None
                }
            }
        }
        _ => None,
    };
    {
        use jogo_voxel::block::*;
        use jogo_voxel::chunk::Chunk;
        let mut chunk = Chunk::new(ChunkPos::new(0, 0));
        let palette: &[BlockId] = &[
            stairs_block(false, 2),
            stairs_block(true, 1),
            WOOD_SLAB_BOTTOM,
            STONE_SLAB_TOP,
            door_block(false, false, 1),
            TORCH,
            LEVER_ON,
            wire_block(15),
            piston_block(0, 2),
            CRAFTING_TABLE,
            FURNACE,
            ENCHANTING_TABLE,
            ANVIL,
            COMPOSTER,
            LECTERN,
            BREWING_STAND,
            HOPPER,
            CAULDRON,
            BEACON,
            wheat_block(3),
            TALL_GRASS,
            SUGAR_CANE,
            CACTUS,
            SNOW_LAYER,
        ];
        for y in 60..68 {
            for z in 0..16 {
                for x in 0..16 {
                    let index = (x + z * 16 + (y - 60) * 256) as usize;
                    chunk.set(x, y, z, palette[index % palette.len()]);
                }
            }
        }
        let registry = BlockRegistry::new();
        let snapshot = ChunkSnapshot::capture_tinted(&chunk, |_| AIR, |_| (15, 0), Some(seed));
        for (label, models_ref) in [("sem modelos", None), ("com modelos", models.as_ref())] {
            if label == "com modelos" && models.is_none() {
                continue;
            }
            const REPS: usize = 60;
            let t = Instant::now();
            let mut scene_quads = 0usize;
            for _ in 0..REPS {
                let sections =
                    mesh_snapshot_sections_with_models(&snapshot, &registry, models_ref);
                scene_quads = sections.iter().map(|m| m.quad_count()).sum();
            }
            let ms = t.elapsed().as_secs_f64() * 1000.0 / REPS as f64;
            println!(
                "cena de formas {label}: {scene_quads} quads, meshing {ms:.2}ms/chunk denso"
            );
        }
    }

    // ---- CPU de frame em regime (jogador parado sobre a floresta) ----
    let (spawn_x, spawn_z) = jogo_voxel::geography::find_spawn(seed);
    let eye = Vec3::new(
        spawn_x as f32 + 0.5,
        jogo_voxel::generation::terrain_height(seed, spawn_x, spawn_z) as f32 + 2.0,
        spawn_z as f32 + 0.5,
    );
    const FRAMES: usize = 600;

    // Occlusion sem cache: reconstruir mapa + BFS todo frame (antes).
    let t = Instant::now();
    let mut visible_count = 0usize;
    for _ in 0..FRAMES {
        let map: HashMap<SectionPos, Connectivity> = connectivity.clone();
        let active_clone = active.clone();
        visible_count = visible_sections(eye, &map, &active_clone).len();
    }
    let occ_uncached_us = t.elapsed().as_secs_f64() * 1e6 / FRAMES as f64;

    // Occlusion com cache: mesma seção/versão = acerto (depois).
    let mut cache = VisibleCache::default();
    let t = Instant::now();
    for _ in 0..FRAMES {
        let visible = cache.get_or_compute(eye, 1, active.len(), radius, || {
            visible_sections(eye, &connectivity, &active)
        });
        visible_count = visible.len();
    }
    let occ_cached_us = t.elapsed().as_secs_f64() * 1e6 / FRAMES as f64;
    println!(
        "frame cpu: occlusion sem cache {:.1}us/frame, com cache {:.2}us/frame ({} secoes visiveis, {} acertos/{} erros)",
        occ_uncached_us, occ_cached_us, visible_count, cache.hits, cache.misses
    );

    // HUD de survival (hotbar vazia, vida/fome cheias): vértices e
    // tempo de montagem. Com TEXTURAS_MINECRAFT apontando p/ o pacote,
    // mede o caminho com sprites vanilla.
    let hotbar = [SlotView::default(); 9];
    let t = Instant::now();
    let mut hud_verts = 0usize;
    for _ in 0..FRAMES {
        hud_verts = build_survival_hud(16.0 / 9.0, 0, hotbar, 20.0, 20.0, None, false, 0.5, 3).len();
    }
    let hud_us = t.elapsed().as_secs_f64() * 1e6 / FRAMES as f64;
    println!("frame cpu: HUD survival {hud_verts} vertices, {hud_us:.1}us/frame p/ montar");

    // Cache de sombra: 600 frames a 80 FPS parado e andando (4,3 b/s).
    // Antes: 600 passes de sombra. Depois: só refresh de 100 ms/mudança.
    for (label, speed) in [("parado", 0.0f32), ("andando", 4.3f32)] {
        let mut shadow = ShadowCache::default();
        let sun = Vec3::new(0.45, 0.85, 0.28).normalized();
        for frame in 0..FRAMES {
            let now = frame as f32 / 80.0;
            let pos = Vec3::new(eye.x + speed * now, eye.y, eye.z);
            let matrix = light_space_matrix(pos, sun, 96.0, 96.0 * 2.0 / 2048.0);
            shadow.decide(true, 2048, matrix, now);
        }
        println!(
            "frame gpu: sombra {label}: {} redesenhos / {} frames ({} pulados)",
            shadow.redraws, FRAMES, shadow.skips
        );
    }
}
