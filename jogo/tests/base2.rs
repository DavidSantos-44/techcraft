//! Testes da segunda etapa da base: streaming, remesh localizado,
//! AO/translúcido no meshing, ciclo dia/noite e HUD.

use jogo_voxel::block::{BlockRegistry, AIR, GLASS, GRASS, STONE, WATER};
use jogo_voxel::chunk::{Chunk, ChunkPos};
use jogo_voxel::hud::build_hud;
use jogo_voxel::math::IVec3;
use jogo_voxel::meshing::{affected_chunks, mesh_chunk};
use jogo_voxel::sky::DayCycle;
use jogo_voxel::streaming::{ChunkStreamer, StreamConfig};
use jogo_voxel::world::World;

fn streamer(radius: i32, budget: usize) -> ChunkStreamer {
    ChunkStreamer::new(StreamConfig { radius, unload_margin: 1, load_budget: budget })
}

#[test]
fn streaming_respeita_orcamento_e_carrega_do_mais_perto() {
    let mut world = World::new(42);
    let mut st = streamer(3, 2); // área 7x7 = 49 chunks
    let first = st.update(&mut world, ChunkPos::new(0, 0));
    assert_eq!(first.loaded.len(), 2, "orçamento por frame tem que segurar");
    assert_eq!(first.loaded[0], ChunkPos::new(0, 0), "chunk do jogador primeiro");
    assert_eq!(first.pending, 47);

    // Chamando de novo (frames seguintes), completa sem passar do orçamento.
    let mut total = first.loaded.len();
    for _ in 0..100 {
        let report = st.update(&mut world, ChunkPos::new(0, 0));
        assert!(report.loaded.len() <= 2);
        total += report.loaded.len();
        if report.pending == 0 {
            break;
        }
    }
    assert_eq!(total, 49);
    assert_eq!(st.active_count(), 49);
    assert_eq!(world.chunk_count(), 49);
    // Sem mudança de centro, nada novo carrega.
    assert!(st.update(&mut world, ChunkPos::new(0, 0)).loaded.is_empty());
}

#[test]
fn streaming_descarrega_longe_com_histerese() {
    let mut world = World::new(42);
    let mut st = streamer(2, 100);
    st.update(&mut world, ChunkPos::new(0, 0));
    assert_eq!(st.active_count(), 25);

    // Anda 1 chunk: quem está a raio+margem (3) continua ativo (histerese),
    // então nada descarrega ainda.
    let report = st.update(&mut world, ChunkPos::new(1, 0));
    assert!(report.unloaded.is_empty(), "histerese: {:?}", report.unloaded);
    assert!(st.is_active(ChunkPos::new(-2, 0)));

    // Anda para longe: tudo do centro antigo sai e é apagado do mundo
    // (chunk só gerado a seed recria), e a área nova carrega.
    let report = st.update(&mut world, ChunkPos::new(20, 0));
    assert!(!report.unloaded.is_empty());
    assert!(!st.is_active(ChunkPos::new(0, 0)));
    assert!(!world.contains_chunk(ChunkPos::new(0, 0)));
    assert!(st.is_active(ChunkPos::new(20, 0)));
    assert!(world.contains_chunk(ChunkPos::new(20, 0)));
}

#[test]
fn streaming_preserva_chunk_editado_fora_do_raio() {
    let mut world = World::new(42);
    let mut st = streamer(2, 100);
    st.update(&mut world, ChunkPos::new(0, 0));
    world.set_block(IVec3::new(3, 60, 3), GLASS); // edição do jogador

    st.update(&mut world, ChunkPos::new(30, 30)); // vai embora
    assert!(!st.is_active(ChunkPos::new(0, 0)));
    assert!(world.contains_chunk(ChunkPos::new(0, 0)), "editado fica guardado");
    assert_eq!(world.get_block(IVec3::new(3, 60, 3)), GLASS);

    st.update(&mut world, ChunkPos::new(0, 0)); // volta
    assert!(st.is_active(ChunkPos::new(0, 0)));
    assert_eq!(
        world.get_block(IVec3::new(3, 60, 3)),
        GLASS,
        "voltar não pode regenerar por cima da edição"
    );
}

#[test]
fn remesh_localizado_so_chunks_afetados() {
    // Meio do chunk: só ele.
    assert_eq!(affected_chunks(IVec3::new(8, 40, 8)), vec![ChunkPos::new(0, 0)]);
    // Borda: ele + vizinho do outro lado.
    let mut edge = affected_chunks(IVec3::new(15, 40, 8));
    edge.sort();
    assert_eq!(edge, vec![ChunkPos::new(0, 0), ChunkPos::new(1, 0)]);
    // Canto: 4 chunks.
    assert_eq!(affected_chunks(IVec3::new(0, 40, 0)).len(), 4);
    // Coordenada negativa: bloco (-1,-1) é o canto do chunk (-1,-1).
    let mut neg = affected_chunks(IVec3::new(-1, 40, -1));
    neg.sort();
    assert_eq!(
        neg,
        vec![
            ChunkPos::new(-1, -1),
            ChunkPos::new(-1, 0),
            ChunkPos::new(0, -1),
            ChunkPos::new(0, 0)
        ]
    );
}

#[test]
fn meshing_ao_escurece_canto_e_translucido_separa() {
    let registry = BlockRegistry::new();

    // Bloco isolado: topo com brilho cheio (cor da face, sem desconto).
    let mut chunk = Chunk::new(ChunkPos::new(0, 0));
    chunk.set(8, 40, 8, GRASS);
    jogo_voxel::light::compute_chunk_light(&mut chunk, &registry, |_| (AIR, 0, 0));
    let mesh = mesh_chunk(&chunk, &registry, |_| AIR, |_| (15, 0));
    let top = mesh
        .vertices
        .iter()
        .find(|v| v.normal == [0.0, 1.0, 0.0])
        .expect("tem face de topo");
    // Cor do vértice agora é só sombreamento+AO (a cor vem da textura):
    // topo livre = brilho 1.0, e luz do céu cheia registrada no vértice.
    assert!((top.color[0] - 1.0).abs() < 0.001, "AO livre não escurece");
    assert!(top.light[0] > 0.99 && top.light[1] < 0.1, "luz do céu cheia: {:?}", top.light);
    assert_eq!(top.tile, jogo_voxel::texture::TILE_GRASS_TOP as u32);
    assert_eq!(top.color[3], 1.0);

    // Mesmo bloco encostado numa parede alta: algum vértice do topo fica
    // mais escuro que o brilho cheio (AO agindo).
    let mut chunk = Chunk::new(ChunkPos::new(0, 0));
    chunk.set(8, 40, 8, GRASS);
    for y in 41..44 {
        chunk.set(9, y, 8, STONE);
        chunk.set(8, y, 9, STONE);
    }
    let mesh = mesh_chunk(&chunk, &registry, |_| AIR, |_| (15, 0));
    let darkest_top = mesh
        .vertices
        .iter()
        .filter(|v| v.normal == [0.0, 1.0, 0.0] && v.position[1] == 41.0)
        .map(|v| v.color[0])
        .fold(f32::MAX, f32::min);
    assert!(darkest_top < 0.9, "AO tinha que escurecer: {darkest_top}");

    // Água e vidro vão para o passe translúcido, pedra fica no opaco.
    let mut chunk = Chunk::new(ChunkPos::new(0, 0));
    chunk.set(4, 40, 4, WATER);
    chunk.set(8, 40, 8, GLASS);
    chunk.set(12, 40, 12, STONE);
    let mesh = mesh_chunk(&chunk, &registry, |_| AIR, |_| (15, 0));
    assert_eq!(mesh.indices.len() / 6, 6, "só a pedra no opaco");
    assert_eq!(mesh.transparent_indices.len() / 6, 12, "água + vidro no translúcido");
    assert!(mesh.transparent_vertices.iter().all(|v| v.color[3] < 1.0));
}

#[test]
fn ciclo_dia_noite_cores_e_avanco() {
    let mut day = DayCycle { time_of_day: 0.25, ..DayCycle::default() };
    let noon_sky = day.sky_color();
    let noon_light = day.light_color();
    assert!(day.is_day());
    assert!(day.sun_elevation() > 0.99);

    day.time_of_day = 0.75; // meia-noite
    let night_sky = day.sky_color();
    let night_light = day.light_color();
    assert!(!day.is_day());
    assert!(night_sky[2] < noon_sky[2] * 0.5, "céu da noite bem mais escuro");
    assert!(night_light[0] < noon_light[0] * 0.6, "luz da noite bem mais fraca");

    // Avança e dá a volta no relógio; pausado não anda.
    day.time_of_day = 0.99;
    day.day_length_secs = 100.0;
    day.advance(2.0);
    assert!((day.time_of_day - 0.01).abs() < 0.001, "{}", day.time_of_day);
    day.paused = true;
    day.advance(50.0);
    assert!((day.time_of_day - 0.01).abs() < 0.001);
}

#[test]
fn hud_mira_central_e_hotbar_selecionado() {
    let colors = [[0.5, 0.5, 0.5, 1.0]; 9];
    let hud = build_hud(16.0 / 9.0, 3, colors);
    assert!(!hud.is_empty());
    assert_eq!(hud.len() % 6, 0, "só triângulos completos");
    // Mira: os 4 primeiros quads (contorno + cruz) são simétricos ao redor
    // do centro (0,0) e pequenos.
    let cross = &hud[..24];
    let (min_x, max_x) = (
        cross.iter().map(|v| v.position[0]).fold(f32::MAX, f32::min),
        cross.iter().map(|v| v.position[0]).fold(f32::MIN, f32::max),
    );
    let (min_y, max_y) = (
        cross.iter().map(|v| v.position[1]).fold(f32::MAX, f32::min),
        cross.iter().map(|v| v.position[1]).fold(f32::MIN, f32::max),
    );
    assert!((min_x + max_x).abs() < 0.001 && (min_y + max_y).abs() < 0.001);
    assert!(max_x < 0.03 && max_y < 0.03);
    // Hotbar na parte de baixo da tela.
    assert!(hud.iter().any(|v| v.position[1] < -0.85));
    // Tudo dentro da tela.
    assert!(hud.iter().all(|v| v.position[0].abs() <= 1.0 && v.position[1].abs() <= 1.0));

    // Trocar o selecionado muda a geometria (destaque anda de slot) e o
    // destaque amarelo aparece.
    let hud0 = build_hud(16.0 / 9.0, 0, colors);
    assert_ne!(hud, hud0);
    // Destaque dourado do selecionado (moldura nova): canal vermelho
    // alto, verde médio-alto, azul baixo.
    assert!(hud.iter().any(|v| v.color[0] > 0.9 && v.color[1] > 0.6 && v.color[2] < 0.4));
}
