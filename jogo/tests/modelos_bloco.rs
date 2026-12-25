//! Modelos de bloco reais (v-modelos-bloco): parser/resolvedor de
//! model JSON (parent, texturas, elements, UV, rotação, cullface),
//! blockstate variants/multipart, fallback inteiro por bloco e
//! integração com o meshing. Fixtures 100% sintéticas no formato
//! público — nenhum asset real no repo. A validação no arquivo real
//! do David é opcional via `TECHCRAFT_ASSETS_REAIS`.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use jogo_voxel::block::{
    door_block, is_full_cube, piston_block, shape_boxes, stairs_block, wire_block, BlockId,
    BlockRegistry, ANVIL, CHEST, COMPOSTER, FURNACE, GRINDSTONE, STONE, TORCH, WOOD_SLAB_BOTTOM,
};
use jogo_voxel::chunk::{Chunk, ChunkPos};
use jogo_voxel::meshing::mesh_chunk_with_models;
use jogo_voxel::shaders::world_shader;
use jogo_voxel::texture::{
    TILE_FURNACE, TILE_PISTON_BOTTOM, TILE_PISTON_FRONT, TILE_PLANKS, TILE_STONE,
};
use jogo_voxel::vanilla_data::{load_from_path, parse_json, Json};
use jogo_voxel::vanilla_model::{bake_models, block_mappings, known_fallbacks, ModelBake};

fn json(text: &str) -> Json {
    parse_json(text.as_bytes()).expect("json da fixture")
}

/// Modelos sintéticos: cubo, escada, laje, fornalha orientável,
/// composteira multipart, fio e tocha cruzada.
fn fixture_models() -> HashMap<String, Json> {
    let mut models = HashMap::new();
    let mut add = |name: &str, text: &str| {
        models.insert(name.to_string(), json(text));
    };
    add(
        "block/cube",
        r##"{"elements":[{"from":[0,0,0],"to":[16,16,16],"faces":{
            "down":{"texture":"#down","cullface":"down"},
            "up":{"texture":"#up","cullface":"up"},
            "north":{"texture":"#north","cullface":"north"},
            "south":{"texture":"#south","cullface":"south"},
            "west":{"texture":"#west","cullface":"west"},
            "east":{"texture":"#east","cullface":"east"}}}]}"##,
    );
    add(
        "block/cube_all",
        r##"{"parent":"block/cube","textures":{"particle":"#all","down":"#all","up":"#all","north":"#all","east":"#all","south":"#all","west":"#all"}}"##,
    );
    add(
        "block/orientable",
        r##"{"parent":"block/cube","textures":{"particle":"#front","down":"#top","up":"#top","north":"#front","east":"#side","south":"#side","west":"#side"}}"##,
    );
    add(
        "block/furnace",
        r##"{"parent":"block/orientable","textures":{"front":"block/furnace_front","side":"block/furnace_side","top":"block/furnace_top"}}"##,
    );
    // Escada: base inteira + degrau alto no leste (+x).
    add(
        "block/stairs",
        r##"{"textures":{"particle":"#side"},"elements":[
            {"from":[0,0,0],"to":[16,8,16],"faces":{
                "down":{"texture":"#bottom","cullface":"down"},
                "up":{"texture":"#top"},
                "north":{"texture":"#side","cullface":"north"},
                "south":{"texture":"#side","cullface":"south"},
                "west":{"texture":"#side","cullface":"west"},
                "east":{"texture":"#side","cullface":"east"}}},
            {"from":[8,8,0],"to":[16,16,16],"faces":{
                "up":{"texture":"#top","cullface":"up"},
                "north":{"texture":"#side","cullface":"north"},
                "south":{"texture":"#side","cullface":"south"},
                "west":{"texture":"#side"},
                "east":{"texture":"#side","cullface":"east"}}}]}"##,
    );
    add(
        "block/oak_stairs",
        r##"{"parent":"block/stairs","textures":{"bottom":"block/oak_planks","side":"block/oak_planks","top":"block/oak_planks"}}"##,
    );
    add(
        "block/cobblestone_stairs",
        r##"{"parent":"block/stairs","textures":{"bottom":"block/cobblestone","side":"block/cobblestone","top":"block/cobblestone"}}"##,
    );
    add(
        "block/slab",
        r##"{"elements":[{"from":[0,0,0],"to":[16,8,16],"faces":{
            "down":{"texture":"#bottom","cullface":"down"},
            "up":{"texture":"#top"},
            "north":{"texture":"#side","cullface":"north"},
            "south":{"texture":"#side","cullface":"south"},
            "west":{"texture":"#side","cullface":"west"},
            "east":{"texture":"#side","cullface":"east"}}}]}"##,
    );
    add(
        "block/oak_slab",
        r##"{"parent":"block/slab","textures":{"bottom":"block/oak_planks","side":"block/oak_planks","top":"block/oak_planks"}}"##,
    );
    // Composteira: paredes + conteúdo (multipart por nível).
    add(
        "block/composter",
        r##"{"textures":{"side":"block/composter_side","inside":"block/composter_bottom"},"elements":[
            {"from":[0,0,0],"to":[16,2,16],"faces":{"up":{"texture":"#inside"},"down":{"texture":"#side","cullface":"down"}}},
            {"from":[0,0,0],"to":[2,16,16],"faces":{"west":{"texture":"#side","cullface":"west"},"east":{"texture":"#inside"}}},
            {"from":[14,0,0],"to":[16,16,16],"faces":{"east":{"texture":"#side","cullface":"east"},"west":{"texture":"#inside"}}}]}"##,
    );
    add(
        "block/composter_contents4",
        r##"{"textures":{"inside":"block/composter_compost"},"elements":[
            {"from":[2,0,2],"to":[14,9,14],"faces":{"up":{"texture":"#inside"}}}]}"##,
    );
    // Fio: ponto central + braço lateral (metade norte).
    add(
        "block/redstone_dust_dot",
        r##"{"ambientocclusion":false,"textures":{"line":"block/redstone_dust_dot","overlay":"block/redstone_dust_overlay"},"elements":[
            {"from":[0,0.25,0],"to":[16,0.25,16],"shade":false,"faces":{
                "up":{"uv":[0,0,16,16],"texture":"#line","tintindex":0},
                "down":{"uv":[0,16,16,0],"texture":"#line","tintindex":0}}}]}"##,
    );
    add(
        "block/redstone_dust_side",
        r##"{"ambientocclusion":false,"textures":{"overlay":"block/redstone_dust_overlay"},"elements":[
            {"from":[0,0.25,0],"to":[16,0.25,8],"shade":false,"faces":{
                "up":{"uv":[0,0,16,8],"texture":"#line","tintindex":0},
                "down":{"uv":[0,8,16,0],"texture":"#line","tintindex":0}}}]}"##,
    );
    // Tocha: planos cruzados com rotação de element + rescale.
    add(
        "block/template_torch",
        r##"{"ambientocclusion":false,"textures":{"particle":"#torch"},"elements":[
            {"from":[7,0,7],"to":[9,10,9],"shade":false,"faces":{
                "down":{"uv":[7,13,9,15],"texture":"#torch"},
                "up":{"uv":[7,6,9,8],"texture":"#torch"}}},
            {"from":[7,0,0],"to":[9,16,16],"shade":false,"faces":{
                "west":{"uv":[0,0,16,16],"texture":"#torch"},
                "east":{"uv":[0,0,16,16],"texture":"#torch"}}},
            {"from":[0,0,7],"to":[16,16,9],"shade":false,"faces":{
                "north":{"uv":[0,0,16,16],"texture":"#torch"},
                "south":{"uv":[0,0,16,16],"texture":"#torch"}}}]}"##,
    );
    add(
        "block/torch",
        r##"{"parent":"block/template_torch","textures":{"torch":"block/torch"}}"##,
    );
    // Pistão recolhido: plataforma no norte do modelo, fundo no sul.
    add(
        "block/piston",
        r##"{"textures":{"platform":"block/piston_top","side":"block/piston_side","bottom":"block/piston_bottom"},"elements":[
            {"from":[0,0,0],"to":[16,16,16],"faces":{
                "down":{"texture":"#side","cullface":"down","rotation":180},
                "up":{"texture":"#side","cullface":"up"},
                "north":{"texture":"#platform","cullface":"north"},
                "south":{"texture":"#bottom","cullface":"south"},
                "west":{"texture":"#side","cullface":"west","rotation":270},
                "east":{"texture":"#side","cullface":"east","rotation":90}}}]}"##,
    );
    models
}

fn fixture_blockstates() -> HashMap<String, Json> {
    let mut states = HashMap::new();
    let mut add = |name: &str, text: &str| {
        states.insert(name.to_string(), json(text));
    };
    add(
        "oak_stairs",
        r#"{"variants":{
            "facing=east,half=bottom,shape=straight":{"model":"block/oak_stairs"},
            "facing=south,half=bottom,shape=straight":{"model":"block/oak_stairs","y":90,"uvlock":true},
            "facing=north,half=bottom,shape=straight":{"model":"block/oak_stairs","y":270,"uvlock":true},
            "facing=west,half=bottom,shape=straight":{"model":"block/oak_stairs","y":180,"uvlock":true}}}"#,
    );
    add(
        "cobblestone_stairs",
        r#"{"variants":{
            "facing=east,half=bottom,shape=straight":{"model":"block/cobblestone_stairs"},
            "facing=south,half=bottom,shape=straight":{"model":"block/cobblestone_stairs","y":90},
            "facing=north,half=bottom,shape=straight":{"model":"block/cobblestone_stairs","y":270},
            "facing=west,half=bottom,shape=straight":{"model":"block/cobblestone_stairs","y":180}}}"#,
    );
    add(
        "oak_slab",
        r#"{"variants":{"type=bottom":{"model":"block/oak_slab"},"type=top":{"model":"block/oak_slab","x":180}}}"#,
    );
    add(
        "furnace",
        r#"{"variants":{"facing=north,lit=false":{"model":"block/furnace"}}}"#,
    );
    add(
        "composter",
        r#"{"multipart":[
            {"apply":{"model":"block/composter"}},
            {"apply":{"model":"block/composter_contents4"},"when":{"level":"4"}}]}"#,
    );
    add(
        "redstone_wire",
        r#"{"multipart":[
            {"apply":{"model":"block/redstone_dust_dot"},
             "when":{"OR":[{"east":"none","north":"none","south":"none","west":"none"}]}}]}"#,
    );
    add("torch", r#"{"variants":{"":{"model":"block/torch"}}}"#);
    add(
        "piston",
        r#"{"variants":{
            "extended=false,facing=north":{"model":"block/piston"},
            "extended=false,facing=east":{"model":"block/piston","y":90},
            "extended=false,facing=south":{"model":"block/piston","y":180},
            "extended=false,facing=west":{"model":"block/piston","y":270}}}"#,
    );
    states
}

fn fixture_bake() -> ModelBake {
    bake_models(
        &fixture_blockstates(),
        &fixture_models(),
        BlockRegistry::new().len(),
    )
}

fn bbox(quads: &[jogo_voxel::vanilla_model::BakedQuad]) -> ([f32; 3], [f32; 3]) {
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for quad in quads {
        for corner in quad.corners {
            for axis in 0..3 {
                min[axis] = min[axis].min(corner[axis]);
                max[axis] = max[axis].max(corner[axis]);
            }
        }
    }
    (min, max)
}

#[test]
fn parent_texturas_e_winding() {
    let bake = fixture_bake();
    // Fornalha: frente (norte) com tile da frente, lados com lateral.
    let furnace = bake.quads(FURNACE).expect("fornalha converte");
    assert_eq!(furnace.len(), 6);
    let north = furnace
        .iter()
        .find(|q| q.normal == [0.0, 0.0, -1.0])
        .expect("face norte");
    assert_eq!(north.tile, TILE_FURNACE);
    assert_eq!(north.cull, Some((2, -1)));
    // Winding CCW de fora em todos os quads da fixture.
    for mapping in block_mappings() {
        if let Some(quads) = bake.quads(mapping.block) {
            for quad in quads {
                let a = [
                    quad.corners[1][0] - quad.corners[0][0],
                    quad.corners[1][1] - quad.corners[0][1],
                    quad.corners[1][2] - quad.corners[0][2],
                ];
                let b = [
                    quad.corners[2][0] - quad.corners[0][0],
                    quad.corners[2][1] - quad.corners[0][1],
                    quad.corners[2][2] - quad.corners[0][2],
                ];
                let cross = [
                    a[1] * b[2] - a[2] * b[1],
                    a[2] * b[0] - a[0] * b[2],
                    a[0] * b[1] - a[1] * b[0],
                ];
                let dot = cross[0] * quad.normal[0]
                    + cross[1] * quad.normal[1]
                    + cross[2] * quad.normal[2];
                assert!(dot > 0.0, "winding invertido em {:?}", quad.normal);
            }
        }
    }
}

#[test]
fn blockstate_rotacao_escada_e_laje() {
    let bake = fixture_bake();
    // Escada leste: degrau alto em +x (topo y=1 só na metade leste).
    let east = bake.quads(stairs_block(false, 2)).expect("escada leste");
    let top_east = east
        .iter()
        .filter(|q| q.normal[1] > 0.99 && q.corners[0][1] > 0.99)
        .count();
    assert_eq!(top_east, 1);
    let high = east
        .iter()
        .find(|q| q.normal[1] > 0.99 && q.corners[0][1] > 0.99)
        .unwrap();
    assert!(high.corners.iter().all(|c| c[0] >= 0.5 - 0.001));
    // Escada sul (y=90): degrau alto vai para +z.
    let south = bake.quads(stairs_block(false, 1)).expect("escada sul");
    let high = south
        .iter()
        .find(|q| q.normal[1] > 0.99 && q.corners[0][1] > 0.99)
        .unwrap();
    assert!(
        high.corners.iter().all(|c| c[2] >= 0.5 - 0.001),
        "degrau alto da escada sul tem que ficar em +z: {:?}",
        high.corners
    );
    // Laje de baixo: altura 0,5 e tile de tábuas.
    let slab = bake.quads(WOOD_SLAB_BOTTOM).expect("laje");
    let (_, max) = bbox(slab);
    assert!((max[1] - 0.5).abs() < 0.001);
    assert!(slab.iter().all(|q| q.tile == TILE_PLANKS));
}

#[test]
fn pistao_plataforma_na_direcao_e_eixo_das_estacoes() {
    let bake = fixture_bake();
    // Pistão para leste (y=90): plataforma (+x) com tile da frente,
    // fundo (-x) com tile do fundo — rotação do blockstate no
    // sentido certo (norte -> leste -> sul).
    let piston = bake.quads(piston_block(0, 2)).expect("pistão leste");
    let east = piston
        .iter()
        .find(|q| q.normal[0] > 0.99)
        .expect("face leste");
    assert_eq!(east.tile, TILE_PISTON_FRONT);
    let west = piston
        .iter()
        .find(|q| q.normal[0] < -0.99)
        .expect("face oeste");
    assert_eq!(west.tile, TILE_PISTON_BOTTOM);
    // Lateral norte (face oeste do modelo, rotation=270): a faixa
    // de madeira do topo da textura (v pequeno) fica encostada na
    // plataforma (borda leste, x=1), não no fundo.
    let north = piston
        .iter()
        .find(|q| q.normal[2] < -0.99)
        .expect("face norte");
    for (corner, uv) in north.corners.iter().zip(north.uv.iter()) {
        if corner[0] > 0.99 {
            assert!(uv[1] < 0.01, "faixa na plataforma: canto {corner:?} uv {uv:?}");
        } else {
            assert!(uv[1] > 0.99, "fundo sem faixa: canto {corner:?} uv {uv:?}");
        }
    }
    // Bigorna/rebolo sem estado de direção nosso: o mapa escolhe o
    // facing que põe o eixo longo do modelo em X, igual à colisão.
    for block in [ANVIL, GRINDSTONE] {
        let mapping = block_mappings()
            .into_iter()
            .find(|m| m.block == block)
            .expect("estação no mapa");
        assert!(
            mapping.state.contains(&("facing", "east")),
            "eixo longo em X para {block:?}: {:?}",
            mapping.state
        );
    }
    // Vento: topo da planta do modelo (y inteiro, uv.y=0) tem peso
    // cheio no shader, senão a planta cross parava de balançar.
    assert!(world_shader().contains("uv_y < 0.001"));
}

#[test]
fn multipart_composteira_e_bracos_do_fio() {
    let bake = fixture_bake();
    // Multipart: paredes + conteúdo do nível 4 (topo em 9/16).
    let composter = bake.quads(COMPOSTER).expect("composteira");
    assert!(composter
        .iter()
        .any(|q| (q.corners[0][1] - 9.0 / 16.0).abs() < 0.001));
    // Fio: ponto central bakeado + braços nas 4 direções.
    assert!(bake.quads(wire_block(15)).is_some());
    let arms = bake.wire_arms.as_ref().expect("braços do fio");
    let (min_n, max_n) = bbox(&arms.arms[0]); // norte: z 0..0,5
    assert!(min_n[2].abs() < 0.001 && (max_n[2] - 0.5).abs() < 0.001);
    let (min_e, max_e) = bbox(&arms.arms[2]); // leste: x 0,5..1
    assert!((min_e[0] - 0.5).abs() < 0.001 && (max_e[0] - 1.0).abs() < 0.001);
    let (min_s, max_s) = bbox(&arms.arms[1]); // sul: z 0,5..1
    assert!((min_s[2] - 0.5).abs() < 0.001 && (max_s[2] - 1.0).abs() < 0.001);
}

#[test]
fn fallback_inteiro_sem_equivalente() {
    // Textura sem tile nosso, parent ausente e modelo sem elements:
    // nenhum converte pela metade; todos caem no fallback contado.
    let mut models = fixture_models();
    models.insert(
        "block/furnace".to_string(),
        json(r##"{"parent":"block/orientable","textures":{"front":"block/textura_que_nao_temos","side":"block/furnace_side","top":"block/furnace_top"}}"##),
    );
    models.insert(
        "block/torch".to_string(),
        json(r#"{"parent":"block/nao_existe"}"#),
    );
    let bake = bake_models(&fixture_blockstates(), &models, BlockRegistry::new().len());
    assert!(bake.quads(FURNACE).is_none(), "textura sem tile = fallback");
    assert!(bake.quads(TORCH).is_none(), "parent ausente = fallback");
    assert!(bake
        .fallback_reasons
        .iter()
        .any(|r| r.contains("furnace")));
    // Baú/cama estão no fallback conhecido (entidade no vanilla).
    assert!(known_fallbacks().iter().any(|(id, _)| *id == CHEST));
    // Mapa tem cobertura ampla e determinística.
    let maps=block_mappings();
    assert_eq!(maps.len(),482); // expanded G46 catalog
    let current_blocks=BlockRegistry::new().len();
    assert!(maps.iter().all(|m|(m.block.0 as usize)<current_blocks));
    assert_eq!(maps.iter().map(|m|m.block).collect::<std::collections::HashSet<_>>().len(),maps.len());
    for color in jogo_voxel::dye_palette::DyeColor::ALL {
        assert!(block_mappings().iter().any(|m|m.block==color.block()&&m.blockstate==color.art().block_id));
    }
}

#[test]
fn meshing_com_modelo_cull_luz_e_bracos() {
    let bake = fixture_bake();
    let registry = BlockRegistry::new();
    // Fornalha encostada em pedra ao norte: face norte some (cull),
    // e a luz vem da célula vizinha (a dela é 0 por ser opaca).
    let mut chunk = Chunk::new(ChunkPos::new(0, 0));
    chunk.set(8, 64, 8, FURNACE);
    chunk.set(8, 64, 7, STONE);
    // Céu aberto em tudo, menos nas células opacas (luz 0 nelas).
    for value in chunk.sky_light_mut().iter_mut() {
        *value = 15;
    }
    let furnace_index = jogo_voxel::chunk::Chunk::cell_index(8, 64, 8);
    chunk.sky_light_mut()[furnace_index] = 0;
    let mesh = mesh_chunk_with_models(&chunk, &registry, |_| jogo_voxel::block::AIR, |_| (15, 0), Some(&bake));
    let furnace_quads = mesh
        .vertices
        .chunks_exact(4)
        .filter(|quad| {
            quad.iter().all(|v| {
                (8.0..=9.0).contains(&v.position[0])
                    && (64.0..=65.0).contains(&v.position[1])
                    && (8.0..=9.0).contains(&v.position[2])
            })
        })
        .count();
    assert_eq!(furnace_quads, 5, "face contra pedra tem que sumir");
    assert!(
        mesh.vertices.iter().all(|v| v.light[0] > 0.9),
        "luz do céu tem que vir do vizinho, não da célula opaca"
    );
    // Fio isolado x fio com vizinho: braço aparece.
    let mut solo = Chunk::new(ChunkPos::new(0, 0));
    solo.set(8, 64, 8, wire_block(15));
    let solo_mesh =
        mesh_chunk_with_models(&solo, &registry, |_| jogo_voxel::block::AIR, |_| (15, 0), Some(&bake));
    let mut pair = Chunk::new(ChunkPos::new(0, 0));
    pair.set(8, 64, 8, wire_block(15));
    pair.set(9, 64, 8, wire_block(12));
    let pair_mesh =
        mesh_chunk_with_models(&pair, &registry, |_| jogo_voxel::block::AIR, |_| (15, 0), Some(&bake));
    assert!(
        pair_mesh.quad_count() > solo_mesh.quad_count() + 2,
        "braços do fio: solo {} vs par {}",
        solo_mesh.quad_count(),
        pair_mesh.quad_count()
    );
    // Sem modelos, o mesmo chunk usa a geometria própria (não some).
    let fallback_mesh =
        mesh_chunk_with_models(&solo, &registry, |_| jogo_voxel::block::AIR, |_| (15, 0), None);
    assert!(fallback_mesh.quad_count() > 0);
    let _ = (door_block(false, false, 1), piston_block(0, 2), TILE_STONE, BlockId(0));
}

#[test]
fn is_full_cube_equivale_shape_boxes() {
    let registry = BlockRegistry::new();
    let mut differences=Vec::new();
    for id in 0..registry.len() as u16 {
        let block = BlockId(id);
        let full = shape_boxes(block) == vec![([0.0, 0.0, 0.0], [1.0, 1.0, 1.0])];
        // A idade madura do arbusto tem seleção unitária em Java,
        // mas o bloco não tem colisão/oclusão e continua sendo planta.
        if jogo_voxel::sweet_berry::age(block)==Some(3)||block==jogo_voxel::block::COBWEB{
            assert!(full);assert!(!registry.get(block).solid);assert!(!is_full_cube(block));continue;
        }
        if is_full_cube(block)!=full{differences.push((id,registry.get(block).name,is_full_cube(block),full));}
    }
    assert!(differences.is_empty(),"divergências: {differences:?}");
}

fn temp_dir(label: &str) -> PathBuf {
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!(
        "techcraft-modelos-{label}-{}-{n}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("criar pasta temporária");
    dir
}

#[test]
fn pasta_com_assets_carrega_modelos() {
    let dir = temp_dir("pasta");
    let write = |rel: &str, content: &str| {
        let path = dir.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    };
    // Só alguns arquivos: o resto do mapa cai no fallback, sem erro.
    write(
        "assets/minecraft/blockstates/torch.json",
        r#"{"variants":{"":{"model":"block/torch"}}}"#,
    );
    write(
        "assets/minecraft/models/block/torch.json",
        r##"{"parent":"block/template_torch","textures":{"torch":"block/torch"}}"##,
    );
    write(
        "assets/minecraft/models/block/template_torch.json",
        r##"{"elements":[{"from":[7,0,0],"to":[9,16,16],"shade":false,"faces":{"west":{"uv":[0,0,16,16],"texture":"#torch"},"east":{"uv":[0,0,16,16],"texture":"#torch"}}}]}"##,
    );
    let data = load_from_path(&dir).expect("pasta com models carrega");
    assert!(data.models.quads(TORCH).is_some());
    assert!(data.source.contains("modelos de bloco"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Validação no arquivo real do David (opcional, fora do repo):
/// `TECHCRAFT_ASSETS_REAIS=~/workspace/user/files/assets.zip cargo
/// test --release --test modelos_bloco reais -- --nocapture`
#[test]
fn reais_opcional() {
    if let Ok(path) = std::env::var("TECHCRAFT_ASSETS_REAIS") {
        let data = load_from_path(&PathBuf::from(&path)).expect("carga do arquivo real");
        println!(
            "modelos reais: {}/{} convertidos, {} quads, {} arquivos, bake {}ms, fallback {:?}",
            data.models.converted,
            data.models.mapped,
            data.models.quads_total,
            data.models.files_read,
            data.bake_ms,
            data.models.fallback_reasons
        );
        assert_eq!(data.models.converted, data.models.mapped);
        assert!(data.models.quads_total > 900);
        assert!(data.models.wire_arms.is_some());
    }
}

#[test]
fn laje_de_pedra_tem_lateral_propria_no_modelo_e_no_chao_sem_modelo() {
    use jogo_voxel::block::{AIR,STONE_SLAB_BOTTOM,STONE_SLAB_DOUBLE,STONE_SLAB_TOP};
    use jogo_voxel::texture::{TILE_SMOOTH_STONE,TILE_SMOOTH_STONE_SLAB_SIDE};
    let registry=BlockRegistry::new();
    let mut models=fixture_models();
    models.insert("block/smooth_stone_slab".into(),json(r##"{
      "parent":"block/slab",
      "textures":{"bottom":"block/smooth_stone","side":"block/smooth_stone_slab_side","top":"block/smooth_stone"}
    }"##));
    let states=HashMap::from([("smooth_stone_slab".into(),json(r#"{
      "variants":{"type=bottom":{"model":"block/smooth_stone_slab"}}
    }"#))]);
    let bake=bake_models(&states,&models,registry.len());
    let quads=bake.quads(STONE_SLAB_BOTTOM).expect("laje do modelo local");
    assert_eq!(quads.len(),6);
    for q in quads {
        assert_eq!(q.tile,if q.normal[1]==0. {TILE_SMOOTH_STONE_SLAB_SIDE} else {TILE_SMOOTH_STONE});
    }
    for id in [STONE_SLAB_BOTTOM,STONE_SLAB_TOP,STONE_SLAB_DOUBLE] {
        let mut world=Chunk::new(ChunkPos::new(0,0));
        world.set(3,55,3,id);
        let mesh=mesh_chunk_with_models(&world,&registry,|_|AIR,|_|(15,0),None);
        assert_eq!(mesh.vertices.len(),24);
        let sides=|normal:[f32;3]|normal[1]==0. && id!=STONE_SLAB_DOUBLE;
        for v in mesh.vertices {
            let expected=if sides(v.normal) {TILE_SMOOTH_STONE_SLAB_SIDE} else {TILE_SMOOTH_STONE};
            assert_eq!(v.tile,u32::from(expected));
        }
    }
}

#[test]
fn aparelhos_apagados_mesmo_material_por_face_com_e_sem_modelo() {
    use jogo_voxel::{block::{AIR,SMOKER},texture::*};
    let registry = BlockRegistry::new();
    let mut models = fixture_models();
    let mut states = HashMap::new();
    for (name, bottom) in [("furnace","furnace_top"), ("smoker","smoker_bottom")] {
        models.insert(format!("block/test_{name}"),json(&format!(r##"{{
            "parent":"block/cube","textures":{{
                "north":"block/{name}_front","south":"block/{name}_side",
                "east":"block/{name}_side","west":"block/{name}_side",
                "up":"block/{name}_top","down":"block/{bottom}"
            }}
        }}"##)));
        states.insert(name.into(),json(&format!(r#"{{"variants":{{
            "facing=north,lit=false":{{"model":"block/test_{name}"}}
        }}}}"#)));
    }
    let bake = bake_models(&states,&models,registry.len());
    for (id,top,bottom,front,side) in [
        (FURNACE,TILE_FURNACE_TOP,TILE_FURNACE_TOP,TILE_FURNACE,TILE_FURNACE_SIDE),
        (SMOKER,TILE_SMOKER_TOP,TILE_SMOKER_BOTTOM,TILE_SMOKER_FRONT,TILE_SMOKER_SIDE),
    ] {
        assert_eq!(bake.quads(id).unwrap().len(),6);
        let mut chunk = Chunk::new(ChunkPos::new(0,0));
        chunk.set(3,55,3,id);
        for model in [None,Some(&bake)] {
            let mesh=mesh_chunk_with_models(&chunk,&registry,|_|AIR,|_|(15,0),model);
            assert_eq!(mesh.vertices.len(),24);
            let mut counts = [0;4];
            for v in mesh.vertices {
                let (tile,i) = if v.normal[1]>0.5 {(top,0)} else if v.normal[1]< -0.5 {(bottom,1)}
                    else if v.normal[2]< -0.5 {(front,2)} else {(side,3)};
                assert_eq!(v.tile,u32::from(tile));
                counts[i]+=1;
            }
            assert_eq!(counts,[4,4,4,12]);
        }
    }
}

#[test]
fn observer_maps_all_twelve_local_states_with_correct_faces(){
    use jogo_voxel::{observer as o,texture::*};
    let mut models=fixture_models();
    let mut variants=Vec::new();
    let names=["north","south","east","west","up","down"];
    // Modelos da fixture são próprios: textura identificável em cada
    // normal, sem copiar JSON ou PNG da instalação. Cada estado recebe
    // um modelo explicitamente orientado para provar o resolvedor.
    let normals=[(2,-1),(2,1),(0,1),(0,-1),(1,1),(1,-1)];
    for face in 0..6{
        for on in [false,true]{
            let id=o::block(face,on);let name=format!("block/test_observer_{}_{}",face,on);
            let tiles=normals.iter().map(|&(axis,sign)| match o::face_tile(id,axis,sign).unwrap(){
                TILE_OBSERVER_FRONT=>"observer_front",TILE_OBSERVER_BACK=>"observer_back",
                TILE_OBSERVER_BACK_ON=>"observer_back_on",TILE_OBSERVER_TOP=>"observer_top",_=>"observer_side",
            }).collect::<Vec<_>>();
            let textures=names.iter().zip(tiles).map(|(side,t)|format!(r#""{side}":"block/{t}""#)).collect::<Vec<_>>().join(",");
            models.insert(name.clone(),json(&format!(r#"{{"parent":"block/cube","textures":{{{textures}}}}}"#)));
            variants.push(format!(r#""facing={},powered={on}":{{"model":"{name}"}}"#,names[face as usize]));
        }
    }
    let states=HashMap::from([("observer".into(),json(&format!(r#"{{"variants":{{{}}}}}"#,variants.join(","))))]);
    let registry=BlockRegistry::new();let baked=bake_models(&states,&models,registry.len());
    for face in 0..6{
        for on in [false,true]{
            let id=o::block(face,on);let quads=baked.quads(id).unwrap();
            assert_eq!(quads.len(),6);
            for q in quads {
                let axis=q.normal.iter().position(|n|n.abs()>0.5).unwrap();
                let expected=o::face_tile(id,axis,q.normal[axis] as i32).unwrap();
                assert_eq!(q.tile,expected);
            }
            let mut chunk=Chunk::new(ChunkPos::new(0,0));chunk.set(8,150,8,id);
            for models in [None,Some(&baked)]{
                let mesh=mesh_chunk_with_models(&chunk,&registry,|_|jogo_voxel::block::AIR,|_|(15,0),models);
                assert_eq!(mesh.vertices.len(),24);
                for v in mesh.vertices{
                    let axis=v.normal.iter().position(|n|n.abs()>0.5).unwrap();
                    assert_eq!(v.tile,u32::from(o::face_tile(id,axis,v.normal[axis] as i32).unwrap()));
                }
            }
        }
    }
    println!("OBSERVER_MODEL_MESH_OK states=12 quads=144 fallback=12");
}

#[test]
fn mel_modelo_local_duas_camadas_e_tiles_relativos(){
    use jogo_voxel::{block::{HONEY_BLOCK,BlockRegistry},texture as t,texpack::tile_for_texture_path};
    let mut states=HashMap::new();states.insert("honey_block".to_string(),json(r#"{"variants":{"":{"model":"minecraft:block/honey_block"}}}"#));
    let mut models=HashMap::new();
    // Fixture própria, sem extrair assets: prova que o loader conserva
    // os dois elementos de um modelo translúcido e todas as faces.
    models.insert("block/honey_block".to_string(),json(r##"{
        "textures":{"top":"block/honey_block_top","side":"block/honey_block_side","bottom":"block/honey_block_bottom"},
        "elements":[
            {"from":[0,0,0],"to":[16,16,16],"faces":{"up":{"texture":"#top"},"down":{"texture":"#bottom"},"north":{"texture":"#side"},"south":{"texture":"#side"},"east":{"texture":"#side"},"west":{"texture":"#side"}}},
            {"from":[2,1,2],"to":[14,15,14],"faces":{"up":{"texture":"#top"},"down":{"texture":"#bottom"},"north":{"texture":"#side"},"south":{"texture":"#side"},"east":{"texture":"#side"},"west":{"texture":"#side"}}}
        ]}"##));
    let reg=BlockRegistry::new();let baked=bake_models(&states,&models,reg.len());
    let q=baked.quads(HONEY_BLOCK).expect("modelo de mel carregado");assert_eq!(q.len(),12);
    assert!(q.iter().any(|q|q.tile==t::TILE_HONEY_BLOCK_TOP));assert!(q.iter().any(|q|q.tile==t::TILE_HONEY_BLOCK_BOTTOM));
    assert_eq!(tile_for_texture_path("block/honey_block_side"),Some(t::TILE_HONEY_BLOCK_SIDE));
    assert_eq!(reg.get(HONEY_BLOCK).tiles,[t::TILE_HONEY_BLOCK_TOP,t::TILE_HONEY_BLOCK_SIDE,t::TILE_HONEY_BLOCK_BOTTOM]);
    assert!(reg.get(HONEY_BLOCK).alpha<1.&&!reg.get(HONEY_BLOCK).opaque&&reg.get(HONEY_BLOCK).solid);
    let atlas=t::generate_atlas();assert_eq!(atlas.len(),(t::atlas_layers()*t::TILE_SIZE*t::TILE_SIZE*4)as usize);
    let offset=t::TILE_HONEY_BLOCK_TOP as usize*(t::TILE_SIZE*t::TILE_SIZE*4)as usize;
    assert!(atlas[offset+3]>0&&atlas[offset+3]<255);
    println!("HONEY_LOCAL_MODEL_OK layers=2 quads=12 tiles=3 alpha=1 atlas_append=1");
}

#[test]
fn corrente_modelo_local_eixos_textura_e_atlas(){
    use jogo_voxel::{block::{CHAIN_X,CHAIN_Y,CHAIN_Z,BlockRegistry},texture as t,texpack::tile_for_texture_path};
    let mut states=HashMap::new();
    states.insert("chain".to_string(),json(r#"{"variants":{
        "axis=y":{"model":"minecraft:block/chain"},
        "axis=x":{"model":"minecraft:block/chain","x":90,"y":90},
        "axis=z":{"model":"minecraft:block/chain","x":90}
    }}"#));
    let mut models=HashMap::new();
    // Modelo sintético estreito; não distribui o JSON original.
    models.insert("block/chain".to_string(),json(r##"{"textures":{"chain":"block/chain"},"elements":[
        {"from":[6.5,0,6.5],"to":[9.5,16,9.5],"faces":{"north":{"texture":"#chain"},"south":{"texture":"#chain"},"west":{"texture":"#chain"},"east":{"texture":"#chain"},"up":{"texture":"#chain"},"down":{"texture":"#chain"}}}
    ]}"##));
    let reg=BlockRegistry::new();let bake=bake_models(&states,&models,reg.len());
    for (axis,id) in [CHAIN_X,CHAIN_Y,CHAIN_Z].into_iter().enumerate(){
        let q=bake.quads(id).expect("modelo local da corrente");
        assert_eq!(q.len(),6);assert!(q.iter().all(|q|q.tile==t::TILE_CHAIN_BLOCK));
        let (lo,hi)=bbox(q);println!("axis={axis} lo={lo:?} hi={hi:?}");for i in 0..3{let d=hi[i]-lo[i];assert!((d-if i==axis{1.}else{3./16.}).abs()<0.0001);}
    }
    assert_eq!(tile_for_texture_path("block/chain"),Some(t::TILE_CHAIN_BLOCK));
    assert_eq!(tile_for_texture_path("item/chain"),Some(t::TILE_CHAIN_ITEM));
    let atlas=t::generate_atlas();assert_eq!(atlas.len(),(t::atlas_layers()*t::TILE_SIZE*t::TILE_SIZE*4)as usize);
    for tile in [t::TILE_CHAIN_BLOCK,t::TILE_CHAIN_ITEM]{
        let offset=tile as usize*(t::TILE_SIZE*t::TILE_SIZE*4)as usize;
        let bytes=&atlas[offset..offset+(t::TILE_SIZE*t::TILE_SIZE*4)as usize];
        assert!(bytes.chunks_exact(4).any(|c|c[3]==0));assert!(bytes.chunks_exact(4).any(|c|c[3]==255));
    }
    println!("CHAIN_LOCAL_MODEL_OK axes=3 quads_each=6 tiles=2 alpha=1 atlas_append=1");
}

#[test]
fn carvalho_descascado_modelo_local_eixos(){
    use jogo_voxel::{block::{LOG,OAK_LOG_X,OAK_LOG_Z,STRIPPED_OAK_X,STRIPPED_OAK_Y,STRIPPED_OAK_Z,BlockRegistry},texture as t,texpack::tile_for_texture_path};
    let mut states=HashMap::new();let mut models=HashMap::new();
    for name in ["oak_log","stripped_oak_log"] {
        states.insert(name.to_string(),json(&format!(r#"{{"variants":{{"axis=y":{{"model":"minecraft:block/{name}"}},"axis=x":{{"model":"minecraft:block/{name}","x":90,"y":90}},"axis=z":{{"model":"minecraft:block/{name}","x":90}}}}}}"#)));
        models.insert(format!("block/{name}"),json(&format!(r##"{{"textures":{{"side":"block/{name}","end":"block/{name}_top"}},"elements":[{{"from":[4,0,4],"to":[12,16,12],"faces":{{"north":{{"texture":"#side"}},"south":{{"texture":"#side"}},"west":{{"texture":"#side"}},"east":{{"texture":"#side"}},"up":{{"texture":"#end"}},"down":{{"texture":"#end"}}}}}}]}}"##)));
    }
    let bake=bake_models(&states,&models,BlockRegistry::new().len());assert!(bake.quads(LOG).is_none());
    for (axis,id,top,side) in [(0,OAK_LOG_X,t::TILE_LOG_TOP,t::TILE_LOG_SIDE),(2,OAK_LOG_Z,t::TILE_LOG_TOP,t::TILE_LOG_SIDE),(0,STRIPPED_OAK_X,t::TILE_STRIPPED_OAK_TOP,t::TILE_STRIPPED_OAK_SIDE),(1,STRIPPED_OAK_Y,t::TILE_STRIPPED_OAK_TOP,t::TILE_STRIPPED_OAK_SIDE),(2,STRIPPED_OAK_Z,t::TILE_STRIPPED_OAK_TOP,t::TILE_STRIPPED_OAK_SIDE)] {
        let q=bake.quads(id).unwrap();assert_eq!(q.len(),6);
        assert_eq!(q.iter().filter(|q|q.tile==top).count(),2);assert_eq!(q.iter().filter(|q|q.tile==side).count(),4);
        let (lo,hi)=bbox(q);for i in 0..3{assert!(((hi[i]-lo[i])-if i==axis{1.}else{0.5}).abs()<0.0001);}
    }
    assert_eq!(tile_for_texture_path("block/stripped_oak_log"),Some(t::TILE_STRIPPED_OAK_SIDE));
    assert_eq!(tile_for_texture_path("block/stripped_oak_log_top"),Some(t::TILE_STRIPPED_OAK_TOP));
    assert_eq!(t::generate_atlas().len(),(t::atlas_layers()*t::TILE_SIZE*t::TILE_SIZE*4)as usize);
    println!("OAK_LOCAL_MODEL_OK states=5 quads_each=6 distinct_end_side=1 old_log_unmapped=1 atlas_append=1");
}

#[test]
fn vaso_qa_modelos_locais_variantes(){
    use jogo_voxel::{block::{BlockRegistry,CLAY},flower_pot::Pot,texture as t,texpack::tile_for_texture_path};
    let mut states=HashMap::new();let mut models=HashMap::new();
    for n in 0..=8u8{let p=Pot(n);let name=p.model();
        states.insert(name.to_string(),json(&format!(r#"{{"variants":{{"":{{"model":"minecraft:block/{name}"}}}}}}"#)));
        // Synthetic fixture; no Minecraft JSON/assets stored.
        let plant=if n==0{""}else{r##",{"from":[7,6,7],"to":[9,14,9],"faces":{"north":{"texture":"#plant"},"south":{"texture":"#plant"}}}"##};
        models.insert(format!("block/{name}"),json(&format!(r##"{{"textures":{{"pot":"block/flower_pot","plant":"block/poppy"}},"elements":[{{"from":[5,0,5],"to":[11,6,11],"faces":{{"north":{{"texture":"#pot"}},"south":{{"texture":"#pot"}},"west":{{"texture":"#pot"}},"east":{{"texture":"#pot"}},"up":{{"texture":"#pot"}},"down":{{"texture":"#pot"}}}}}}{plant}]}}"##)));
    }
    let bake=bake_models(&states,&models,BlockRegistry::new().len());
    for n in 0..=8u8{let q=bake.quads(Pot(n).id()).unwrap();assert_eq!(q.len(),if n==0{6}else{8});assert_eq!(q.iter().filter(|q|q.tile==t::TILE_FLOWER_POT).count(),6);}
    assert_eq!(tile_for_texture_path("block/flower_pot"),Some(t::TILE_FLOWER_POT));
    assert_eq!(tile_for_texture_path("block/clay"),Some(t::TILE_CLAY));
    assert!(BlockRegistry::new().get(CLAY).solid);
    assert_eq!(t::generate_atlas().len(),(t::atlas_layers()*t::TILE_SIZE*t::TILE_SIZE*4)as usize);
    println!("FLOWER_POT_LOCAL_MODEL_QA_OK states=9 empty_quads=6 filled_quads=8 clay=1 atlas_append=1");
}

#[test]
fn dropper_dispenser_all_24_local_states_and_fallback(){
    use jogo_voxel::{dispenser as d,texture::*};
    let mut models=fixture_models();let mut states=HashMap::new();
    let names=["north","south","east","west","up","down"];
    let normals=[(2,-1),(2,1),(0,1),(0,-1),(1,1),(1,-1)];
    let kinds=[(d::Kind::Dropper,"dropper"),(d::Kind::Dispenser,"dispenser")];
    for (kind,base) in kinds{
        let mut variants=Vec::new();
        for facing in 0..6{for triggered in [false,true]{
            let id=d::block(d::State{kind,facing,triggered});let name=format!("block/test_{}_{}_{}",base,facing,triggered);
            let tex_names=normals.iter().map(|&(axis,sign)|match d::face_tile(id,axis,sign).unwrap(){
                TILE_DROPPER_FRONT=>"dropper_front",TILE_DROPPER_VERTICAL=>"dropper_front_vertical",
                TILE_DISPENSER_FRONT=>"dispenser_front",TILE_DISPENSER_VERTICAL=>"dispenser_front_vertical",
                TILE_FURNACE_TOP=>"furnace_top",_=>"furnace_side",
            }).collect::<Vec<_>>();
            let textures=names.iter().zip(tex_names).map(|(side,t)|format!(r#""{side}":"block/{t}""#)).collect::<Vec<_>>().join(",");
            models.insert(name.clone(),json(&format!(r#"{{"parent":"block/cube","textures":{{{textures}}}}}"#)));
            variants.push(format!(r#""facing={},triggered={triggered}":{{"model":"{name}"}}"#,names[facing as usize]));
        }}
        states.insert(base.to_string(),json(&format!(r#"{{"variants":{{{}}}}}"#,variants.join(","))));
    }
    let registry=BlockRegistry::new();let baked=bake_models(&states,&models,registry.len());
    for (kind,_) in kinds{for facing in 0..6{for triggered in [false,true]{
        let id=d::block(d::State{kind,facing,triggered});
        let quads=baked.quads(id).unwrap();assert_eq!(quads.len(),6);
        for q in quads{
            let axis=q.normal.iter().position(|n|n.abs()>0.5).unwrap();
            assert_eq!(q.tile,d::face_tile(id,axis,q.normal[axis]as i32).unwrap());
        }
        let mut chunk=Chunk::new(ChunkPos::new(0,0));chunk.set(8,150,8,id);
        for models in [None,Some(&baked)]{
            let m=mesh_chunk_with_models(&chunk,&registry,|_|jogo_voxel::block::AIR,|_|(15,0),models);
            assert_eq!(m.vertices.len(),24);
            for v in m.vertices{
                let axis=v.normal.iter().position(|n|n.abs()>0.5).unwrap();
                assert_eq!(v.tile,u32::from(d::face_tile(id,axis,v.normal[axis]as i32).unwrap()));
            }
        }
    }}}
    println!("DROPPER_MODEL_OK states=24 quads=144 fallback=24");
}

#[test]
fn barrel_open_models_six_faces(){
 use jogo_voxel::{barrel::Facing,texture as t,texpack::tile_for_texture_path};
 let mut models=fixture_models();let mut variants=Vec::new();
 let normals=[(2,-1),(2,1),(0,1),(0,-1),(1,1),(1,-1)];
 for i in 0..6{
    let f=Facing(i);let name=format!("block/test_barrel_{i}");
    let texs=normals.iter().map(|&(a,s)|match f.tile(a,s){t::TILE_BARREL_TOP=>"barrel_top",t::TILE_BARREL_BOTTOM=>"barrel_bottom",_=>"barrel_side"});
    let texs=Facing::NAMES.iter().zip(texs).map(|(face,t)|format!(r#""{face}":"block/{t}""#)).collect::<Vec<_>>().join(",");
    models.insert(name.clone(),json(&format!(r#"{{"parent":"block/cube","textures":{{{texs}}}}}"#)));
    variants.push(format!(r#""facing={},open=false":{{"model":"{name}"}}"#,f.name()));
    let open_name=format!("block/test_barrel_open_{i}");
    models.insert(open_name.clone(),json(&format!(r#"{{"parent":"block/cube","textures":{{{}}}}}"#,texs.replace("barrel_top","barrel_top_open"))));
    variants.push(format!(r#""facing={},open=true":{{"model":"{open_name}"}}"#,f.name()));

 }
 let states=HashMap::from([("barrel".into(),json(&format!(r#"{{"variants":{{{}}}}}"#,variants.join(","))))]);
 let registry=BlockRegistry::new();let bake=bake_models(&states,&models,registry.len());
 for i in 0..6{
    let f=Facing(i);let q=bake.quads(f.id()).unwrap();assert_eq!(q.len(),6);
    for q in q{let axis=q.normal.iter().position(|x|x.abs()>0.5).unwrap();assert_eq!(q.tile,f.tile(axis,q.normal[axis] as i32));}
    let open=bake.barrel_open(f.id()).unwrap();assert_eq!(open.len(),6);
    for q in open{let axis=q.normal.iter().position(|x|x.abs()>0.5).unwrap();let expected=f.tile(axis,q.normal[axis] as i32);assert_eq!(q.tile,if expected==t::TILE_BARREL_TOP{t::TILE_BARREL_OPEN}else{expected});}

 }
 assert_eq!(tile_for_texture_path("block/barrel_top"),Some(t::TILE_BARREL_TOP));
 assert_eq!(tile_for_texture_path("block/barrel_side"),Some(t::TILE_BARREL_SIDE));
 assert_eq!(tile_for_texture_path("block/barrel_bottom"),Some(t::TILE_BARREL_BOTTOM));
 assert_eq!(t::generate_atlas().len(),(t::atlas_layers()*t::TILE_SIZE*t::TILE_SIZE*4)as usize);
 assert_eq!(tile_for_texture_path("block/barrel_top_open"),Some(t::TILE_BARREL_OPEN));
 println!("BARREL_LOCAL_MODEL_OK states=6 quads_each=6 tiles=3 atlas_append=1");
 println!("BARREL_OPEN_MODELS_OK poses=6 open_faces=6 total_models=12 local_texture=1");

}

#[test]
fn note_block_all_states_alias_one_local_model(){
    use jogo_voxel::{note_block as note,texture as t,texpack::tile_for_texture_path};
    let models=HashMap::from([
      ("block/cube_all".into(),json(r##"{"parent":"block/cube","textures":{"down":"#all","up":"#all","north":"#all","south":"#all","west":"#all","east":"#all"}}"##)),
      ("block/cube".into(),fixture_models()["block/cube"].clone()),
      ("block/note_block".into(),json(r#"{"parent":"block/cube_all","textures":{"all":"block/note_block"}}"#))]);
    let states=HashMap::from([("note_block".into(),json(r#"{"variants":{"":{"model":"block/note_block"}}}"#))]);
    let bake=bake_models(&states,&models,BlockRegistry::new().len());
    let base=bake.quads(BlockId(note::FIRST)).unwrap();assert_eq!(base.len(),6);assert!(base.iter().all(|q|q.tile==t::TILE_NOTE_BLOCK));
    for id in note::FIRST..=note::LAST{assert_eq!(bake.quads(BlockId(id)).unwrap(),base);}
    assert_eq!(tile_for_texture_path("block/note_block"),Some(t::TILE_NOTE_BLOCK));
    println!("NOTE_LOCAL_MODEL_OK states=50 shared=1 quads=6 fixture_only=1");
}
