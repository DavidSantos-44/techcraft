//! Regressão da geometria de blocos não-cúbicos (fotos do David,
//! 2026-12-12): cacto como painéis ocos, grama alta como riscos,
//! arbusto seco quadriculado e faixa de vidro atravessando a tela.
//!
//! Causas travadas aqui:
//! - winding das 4 faces laterais da caixa de forma invertido (a face
//!   da frente era descartada pelo cull e via-se o interior);
//! - planta desenhada como caixa com sprite nas 6 faces, no passe
//!   translúcido sem depth (planos sobrepostos quadriculando);
//! - alpha médio do mipmap abaixo do discard (planta some em xadrez);
//! - vidro com alpha de vértice 0,35 e verso desenhado (faixa cinza).

use jogo_voxel::block::{
    is_cross_plant, shape_boxes, BlockId, BlockRegistry, AIR, CACTUS, CARROT_3, CHEST,
    DEAD_BUSH, DOOR_LOWER_CLOSED, FLOWER, GLASS, INFERNAL_FUNGUS, MELON_STEM_3, NETHER_WART_3,
    SAPLING, SUGAR_CANE, TALL_GRASS, TORCH, WHEAT_3, WOOD_SLAB_BOTTOM, WOOD_STAIRS,
};
use jogo_voxel::chunk::{Chunk, ChunkPos};
use jogo_voxel::meshing::{mesh_chunk, Mesh, Vertex};
use jogo_voxel::shaders::{world_shader, SHADOW_SHADER};
use jogo_voxel::texture::{
    generate_atlas, tile_mip, TILE_CACTUS_SIDE, TILE_DEAD_BUSH, TILE_FLOWER, TILE_GLASS,
    TILE_SIZE, TILE_SUGAR_CANE, TILE_TALL_GRASS, VARIANT_BASE,
};

fn mesh_of(blocks: &[(i32, i32, i32, BlockId)]) -> Mesh {
    let registry = BlockRegistry::new();
    let mut chunk = Chunk::new(ChunkPos::new(0, 0));
    for &(x, y, z, id) in blocks {
        chunk.set(x, y, z, id);
    }
    mesh_chunk(&chunk, &registry, |_| AIR, |_| (15, 0))
}

fn mesh_single(id: BlockId) -> Mesh {
    mesh_of(&[(8, 40, 8, id)])
}

/// Quads (4 vértices únicos) de uma lista vértices+índices.
fn quads(vertices: &[Vertex], indices: &[u32]) -> Vec<[Vertex; 4]> {
    assert_eq!(indices.len() % 6, 0, "índices não formam quads");
    indices
        .chunks_exact(6)
        .map(|tri| {
            let mut seen: Vec<u32> = Vec::new();
            for &i in tri {
                if !seen.contains(&i) {
                    seen.push(i);
                }
            }
            assert_eq!(seen.len(), 4, "quad sem 4 vértices únicos: {tri:?}");
            // Ordem do primeiro triângulo + o vértice que sobra.
            let order = [tri[0], tri[1], tri[2], *seen.iter().find(|i| !tri[..3].contains(i)).unwrap()];
            order.map(|i| vertices[i as usize])
        })
        .collect()
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// Normal geométrica (pelo winding) e área do quad.
fn geo_normal_area(quad: &[Vertex; 4]) -> ([f32; 3], f32) {
    let n = cross(
        sub(quad[1].position, quad[0].position),
        sub(quad[2].position, quad[0].position),
    );
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    assert!(len > 1e-6, "quad degenerado: {quad:?}");
    ([n[0] / len, n[1] / len, n[2] / len], len)
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[test]
fn caixa_de_forma_winding_aponta_para_fora() {
    // O bug do cacto oco: face lateral com winding invertido é
    // descartada de frente e só aparece vista por dentro.
    for id in [CACTUS, CHEST, TORCH, WOOD_STAIRS, WOOD_SLAB_BOTTOM, DOOR_LOWER_CLOSED] {
        let mesh = mesh_single(id);
        let all = quads(&mesh.vertices, &mesh.indices);
        assert!(!all.is_empty(), "bloco {id:?} sem geometria opaca");
        for quad in &all {
            let (geo, area) = geo_normal_area(quad);
            assert!(area > 0.001, "bloco {id:?}: quad minúsculo {area}");
            assert!(
                dot(geo, quad[0].normal) > 0.99,
                "bloco {id:?}: winding {geo:?} contra a normal {:?} (face vista por dentro)",
                quad[0].normal
            );
        }
    }
}

#[test]
fn cacto_inset_seis_faces_e_empilhado_sem_prateleira() {
    let mesh = mesh_single(CACTUS);
    assert!(mesh.transparent_indices.is_empty(), "cacto não é translúcido");
    let all = quads(&mesh.vertices, &mesh.indices);
    assert_eq!(all.len(), 6, "cacto isolado tem 6 faces");
    let mut normals: Vec<[i32; 3]> = all
        .iter()
        .map(|q| q[0].normal.map(|c| c as i32))
        .collect();
    normals.sort();
    assert_eq!(
        normals,
        vec![[-1, 0, 0], [0, -1, 0], [0, 0, -1], [0, 0, 1], [0, 1, 0], [1, 0, 0]],
        "uma face para cada direção"
    );
    for quad in &all {
        let (_, area) = geo_normal_area(quad);
        let expected = if quad[0].normal[1] != 0.0 { 0.875 * 0.875 } else { 0.875 };
        assert!((area - expected).abs() < 0.01, "área {area} != {expected}");
        for v in quad {
            // Inset de 1/16 em x/z, altura cheia.
            assert!((8.0625..=8.9375).contains(&v.position[0]));
            assert!((8.0625..=8.9375).contains(&v.position[2]));
            assert!((40.0..=41.0).contains(&v.position[1]));
        }
    }
    // Empilhado: nada de face horizontal interna na junta (y=41).
    let stacked = mesh_of(&[(8, 40, 8, CACTUS), (8, 41, 8, CACTUS)]);
    let all = quads(&stacked.vertices, &stacked.indices);
    assert_eq!(all.len(), 10, "2 cactos: 8 laterais + topo + fundo");
    assert!(
        all.iter().all(|q| !q.iter().all(|v| (v.position[1] - 41.0).abs() < 1e-4)),
        "prateleira interna entre segmentos de cacto"
    );
}

#[test]
fn planta_cruzada_dois_planos_dupla_face_no_passe_opaco() {
    let registry = BlockRegistry::new();
    for id in [
        DEAD_BUSH, TALL_GRASS, FLOWER, SUGAR_CANE, SAPLING, WHEAT_3, CARROT_3, NETHER_WART_3,
        MELON_STEM_3, INFERNAL_FUNGUS,
    ] {
        assert!(is_cross_plant(id), "{id:?} deveria ser planta cruzada");
        assert_eq!(registry.get(id).alpha, 1.0, "{id:?}: cutout exige alpha 1");
        let mesh = mesh_single(id);
        assert!(
            mesh.transparent_indices.is_empty(),
            "{id:?} no passe translúcido (blend sem depth quadricula a planta)"
        );
        let all = quads(&mesh.vertices, &mesh.indices);
        assert_eq!(all.len(), 4, "{id:?}: 2 planos × 2 lados");
        let (min, max) = shape_boxes(id)[0];
        let diag = ((max[0] - min[0]).powi(2) + (max[2] - min[2]).powi(2)).sqrt();
        let height = max[1].min(0.97);
        let mut geo_normals = Vec::new();
        for quad in &all {
            assert_eq!(quad[0].normal, [0.0, 1.0, 0.0], "{id:?}: normal para cima");
            assert_eq!(quad[0].color[3], 1.0);
            let (geo, area) = geo_normal_area(quad);
            assert!(
                (area - diag * height).abs() < 0.02,
                "{id:?}: área do plano {area} != diagonal×altura {}",
                diag * height
            );
            geo_normals.push(geo);
            // UV cheio do sprite, base do desenho na base da célula.
            let us: Vec<f32> = quad.iter().map(|v| v.uv[0]).collect();
            let vs: Vec<f32> = quad.iter().map(|v| v.uv[1]).collect();
            assert!(us.contains(&0.0) && us.contains(&1.0), "{id:?}: UV u {us:?}");
            assert!(vs.contains(&0.0) && vs.contains(&1.0), "{id:?}: UV v {vs:?}");
            for v in quad {
                if v.uv[1] == 1.0 {
                    assert!((v.position[1] - 40.0).abs() < 1e-4, "{id:?}: base flutuando");
                }
            }
        }
        // Cada plano aparece nos dois sentidos (frente e verso) e os
        // dois planos são diagonais opostas, não paralelos.
        assert!(dot(geo_normals[0], geo_normals[1]) < -0.99, "{id:?}: verso do plano 1");
        assert!(dot(geo_normals[2], geo_normals[3]) < -0.99, "{id:?}: verso do plano 2");
        assert!(
            dot(geo_normals[0], geo_normals[2]).abs() < 0.01,
            "{id:?}: planos não cruzam em X"
        );
    }
}

#[test]
fn vidro_translucido_sem_face_interna_e_alpha_da_textura() {
    let registry = BlockRegistry::new();
    let alpha = registry.get(GLASS).alpha;
    assert!(alpha < 1.0 && alpha > 0.9, "vidro: alpha de vértice {alpha}");
    let mesh = mesh_single(GLASS);
    assert!(mesh.indices.is_empty(), "vidro não vai no passe opaco");
    let all = quads(&mesh.transparent_vertices, &mesh.transparent_indices);
    assert_eq!(all.len(), 6);
    for quad in &all {
        let (geo, _) = geo_normal_area(quad);
        assert!(dot(geo, quad[0].normal) > 0.99, "vidro com winding invertido");
    }
    // Vidro encostado em vidro: face interna some e o greedy funde.
    let pair = mesh_of(&[(8, 40, 8, GLASS), (9, 40, 8, GLASS)]);
    let all = quads(&pair.transparent_vertices, &pair.transparent_indices);
    assert_eq!(all.len(), 6, "par de vidros funde em 6 quads, sem parede interna");
}

fn tile_pixels(atlas: &[u8], tile: u16) -> Vec<[u8; 4]> {
    let bytes = (TILE_SIZE * TILE_SIZE * 4) as usize;
    let start = tile as usize * bytes;
    atlas[start..start + bytes]
        .chunks_exact(4)
        .map(|p| [p[0], p[1], p[2], p[3]])
        .collect()
}

fn coverage(pixels: &[[u8; 4]]) -> f32 {
    pixels.iter().filter(|p| p[3] > 127).count() as f32 / pixels.len() as f32
}

#[test]
fn textura_de_planta_silhueta_grossa_e_mip_nao_quadricula() {
    let atlas = generate_atlas();
    for (tile, name) in [
        (TILE_DEAD_BUSH, "arbusto seco"),
        (TILE_TALL_GRASS, "grama alta"),
        (TILE_FLOWER, "flor"),
        (TILE_SUGAR_CANE, "cana"),
    ] {
        let px = tile_pixels(&atlas, tile);
        // Alpha binário (cutout limpo, sem meio-tom que o discard morde).
        assert!(
            px.iter().all(|p| p[3] == 0 || p[3] == 255),
            "{name}: alpha não-binário no sprite"
        );
        let cov = coverage(&px);
        assert!(
            (0.10..0.55).contains(&cov),
            "{name}: cobertura {:.0}% fora da silhueta legível",
            cov * 100.0
        );
        // Aterrada: a última linha do desenho tem pixel opaco.
        let side = TILE_SIZE as usize;
        assert!(
            px[(side - 1) * side..].iter().any(|p| p[3] == 255),
            "{name}: sprite flutuando (base transparente)"
        );
        // De longe (mip 2/3) a silhueta continua acima do discard em
        // vez de virar xadrez/sumir.
        for level in [2u32, 3] {
            let (_, mip) = tile_mip(&atlas, tile, level);
            let mip_px: Vec<[u8; 4]> = mip
                .chunks_exact(4)
                .map(|p| [p[0], p[1], p[2], p[3]])
                .collect();
            let mip_cov = coverage(&mip_px);
            assert!(
                mip_cov > cov * 0.35 && mip_cov > 0.03,
                "{name}: mip {level} cobertura {:.0}% vs base {:.0}% (some/quadricula)",
                mip_cov * 100.0,
                cov * 100.0
            );
        }
    }
    // Vidro: moldura opaca, centro quase limpo, e o mip não fica leitoso.
    let glass = tile_pixels(&atlas, TILE_GLASS);
    let side = TILE_SIZE as usize;
    assert_eq!(glass[0][3], 255, "moldura do vidro opaca");
    assert!(glass[32 * side + 32][3] < 30, "centro do vidro limpo");
    let (_, mip) = tile_mip(&atlas, TILE_GLASS, 2);
    let mean_alpha =
        mip.chunks_exact(4).map(|p| p[3] as f32).sum::<f32>() / (mip.len() / 4) as f32;
    assert!(mean_alpha < 90.0, "vidro leitoso no mip: alpha médio {mean_alpha:.0}");
    // Cacto: opaco inteiro, com variação de cor e espinhos claros.
    let cactus = tile_pixels(&atlas, TILE_CACTUS_SIDE);
    assert!(cactus.iter().all(|p| p[3] == 255), "cacto com furo de alpha");
    let mut colors: Vec<[u8; 3]> = cactus.iter().map(|p| [p[0], p[1], p[2]]).collect();
    colors.sort();
    colors.dedup();
    assert!(colors.len() > 24, "cacto chapado: só {} cores", colors.len());
    assert!(
        cactus.iter().any(|p| p[0] > 190 && p[1] > 190),
        "cacto sem areola/espinho claro"
    );
}

#[test]
fn shader_contrato_vidro_cutout_e_variantes() {
    // Base das variantes do shader = VARIANT_BASE do atlas (já esteve
    // 249 vs 253: variante amostrava a camada errada).
    assert!(
        world_shader().contains(&format!("{VARIANT_BASE}u +")),
        "shader não usa VARIANT_BASE={VARIANT_BASE}"
    );
    // Discard de cutout só com alpha de vértice exatamente 1 (vidro
    // 0,99 mantém o centro translúcido).
    assert!(world_shader().contains("in.color.a > 0.995"), "discard de cutout frouxo");
    // Verso do vidro descartado (passe translúcido não tem cull).
    assert!(world_shader().contains("front_facing"), "vidro desenhando o verso");
    // Vento também na cana (tile 65), nos dois shaders.
    assert!(world_shader().contains("65u"), "cana sem vento no shader do mundo");
    assert!(SHADOW_SHADER.contains("65u"), "cana sem vento/exclusão na sombra");
}

#[test]
fn atlas_no_shader_preserva_o_material_das_variantes_e_primeiro_sprite() {
    use jogo_voxel::texture::{variant_tile, VARIANT_TILES, TILE_GRASS_TOP, TILE_LOG_TOP,
        TILE_LEAVES, TILE_POPPED_CHORUS_FRUIT};
    let shader=world_shader();
    let index_source=shader.split_once("fn variant_index").unwrap().1
        .split_once("fn variant_layer").unwrap().0;
    let table:std::collections::HashMap<u16,u16> = index_source.lines().filter_map(|line| {
        let (tile, index) = line.trim().strip_prefix("case ")?.split_once("u: { return ")?;
        Some((tile.parse().unwrap(), index.split_once(';').unwrap().0.parse().unwrap()))
    }).collect();
    assert_eq!(table.len(),VARIANT_TILES.len());
    let shader_base:u16=shader.split_once("let layer = ").unwrap().1
        .split_once("u +").unwrap().0.parse().unwrap();
    assert!(!table.contains_key(&TILE_POPPED_CHORUS_FRUIT));
    let atlas=generate_atlas();
    let mut layers=std::collections::HashSet::new();
    for &tile in VARIANT_TILES {
        for variant in 1..=3u16 {
            let material=shader_base + table[&tile]*3 + variant-1;
            assert_eq!(material,variant_tile(tile,u32::from(variant)));
            assert!(layers.insert(material));
        }
    }
    assert_ne!(shader_base,TILE_POPPED_CHORUS_FRUIT);
    for tile in [TILE_GRASS_TOP,TILE_LEAVES,TILE_LOG_TOP] {
        let wrong=tile_pixels(&atlas,shader_base+table[&tile]*3-1);
        let right=tile_pixels(&atlas,shader_base+table[&tile]*3);
        assert_ne!(wrong,right,"a camada anterior pertence a outro material");
    }
    let module=naga::front::wgsl::parse_str(shader).expect("shader real do executável");
    naga::valid::Validator::new(naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::all()).validate(&module).unwrap();
}
