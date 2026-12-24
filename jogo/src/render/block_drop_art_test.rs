use super::*;
use crate::{block::{AIR, FURNACE, GRASS, LOG}, chunk::Chunk, item::{ITEM_FURNACE, ITEM_GRASS, ITEM_LOG},
    texture::{TILE_DIRT, TILE_GRASS_TOP, TILE_LOG_SIDE, TILE_LOG_TOP},
    vanilla_data::parse_json, vanilla_model::bake_models};

#[test]
fn drop_de_tronco_repete_materiais_das_faces_do_bloco_colocado() {
    let app = App::build(AudioEngine::silent_for_test);
    let mut local = Chunk::new(ChunkPos::new(0,0));
    local.set(3, 70, 3, LOG);
    let placed = crate::meshing::mesh_chunk_with_models(
        &local, &app.world.registry, |_| AIR, |_| (15,0), None,
    );
    assert!(!placed.vertices.is_empty());
    let mut out = Vec::new();
    let tiles = |vertices: &[GpuVertex]| vertices.iter().map(|v|v.tile).collect::<std::collections::BTreeSet<_>>();
    let push = |out: &mut Vec<_>, id|
        push_dropped_item(out, app.items.get(id), &app.world.registry, None,
            Vec3::ZERO, 0., [1.,0.]);
    push(&mut out, ITEM_LOG);
    let world_tiles = placed.vertices.iter().map(|v|v.tile).collect::<std::collections::BTreeSet<_>>();
    assert_eq!(tiles(&out), std::collections::BTreeSet::from([u32::from(TILE_LOG_TOP), u32::from(TILE_LOG_SIDE)]));
    assert!(tiles(&out).is_subset(&world_tiles));
    assert_eq!(out.len(),36);

    out.clear();
    push(&mut out, ITEM_GRASS);
    assert_eq!(out.len(),36);
    assert_eq!(out.iter().find(|v|v.normal[1] > 0.9).unwrap().tile, u32::from(TILE_GRASS_TOP));
    assert_eq!(out.iter().find(|v|v.normal[1] < -0.9).unwrap().tile, u32::from(TILE_DIRT));
    assert_eq!(app.items.get(ITEM_GRASS).unwrap().places, Some(GRASS));


}

#[test]
fn drop_respeita_uv_e_tamanho_de_um_modelo_local_compacto() {
    let app = App::build(AudioEngine::silent_for_test);
    let states = std::collections::HashMap::from([("furnace".into(),
        parse_json(br#"{"variants":{"facing=north,lit=false":{"model":"minecraft:block/mock_furnace"}}}"#).unwrap())]);
    let models = std::collections::HashMap::from([("block/mock_furnace".into(),parse_json(br##"{
        "textures":{"front":"minecraft:block/stone"},
        "elements":[{"from":[0,0,1],"to":[16,8,15],
            "faces":{"north":{"texture":"#front","uv":[2,3,8,9]}}}]
    }"##).unwrap())]);
    let baked = bake_models(&states, &models, app.world.registry.len());
    let quad = baked.quads(FURNACE).unwrap()[0];
    let at = Vec3::new(3.,2.,1.);
    let mut out = Vec::new();
    push_dropped_item(&mut out, app.items.get(ITEM_FURNACE), &app.world.registry, Some(&baked),
        at, 0., [0.8,0.3]);
    assert_eq!(out.len(),6);
    for (vertex, idx) in out.iter().zip([0,1,2,0,2,3]) {
        assert_eq!(vertex.uv, quad.uv[idx]);
        assert_eq!(vertex.tile, u32::from(quad.tile));
        assert_eq!(vertex.position[1], at.y + (quad.corners[idx][1] - 0.5) * 0.28);
        assert_eq!(vertex.light,[0.8,0.3]);
    }
}

// Roda isolado: cargo test --features render,audio --lib sonda_queda -- --ignored --nocapture
#[test]
#[ignore = "sonda de CPU, não é um limite de FPS"]
fn sonda_queda_compara_a_mesma_cena_de_512_blocos() {
    use std::hint::black_box;
    use std::time::Instant;
    let items = crate::item::ItemRegistry::new();
    let blocks = crate::block::BlockRegistry::new();
    let ids = [ITEM_LOG, ITEM_GRASS, crate::item::ITEM_DARK_OAK_LOG, crate::item::ITEM_PUMPKIN];
    let mut out = Vec::with_capacity(512*36);
    let initial_capacity = out.capacity();
    let scene = |legacy: bool, out: &mut Vec<_>| {
        out.clear();
        for i in 0..512 {
            let def = items.get(ids[i%ids.len()]).unwrap();
            let center = Vec3::new((i%32) as f32, 70., (i/32) as f32);
            let yaw = i as f32 * 0.1;
            if legacy {
                push_box(out,center,Vec3::new(-0.14,-0.14,-0.14),Vec3::new(0.14,0.14,0.14),
                    yaw,def.tile,def.tile,[1.;3],[1.,0.]);
            } else {
                push_dropped_item(out,Some(def),&blocks,None,center,yaw,[1.,0.]);
            }
        }
        black_box(out.as_slice());
    };
    for _ in 0..20 { scene(true, &mut out); scene(false, &mut out); }
    let mut runs = [Vec::new(),Vec::new()];
    for i in 0..100 {
        for index in [i%2,1-i%2] {
            let clock = Instant::now();
            scene(index==0,&mut out);
            runs[index].push(clock.elapsed().as_micros());
            assert_eq!(out.len(),512*36);
            assert_eq!(out.capacity(),initial_capacity);
        }
    }
    for (i, samples) in runs.iter_mut().enumerate() {
        samples.sort_unstable();
        println!("DROP_512 {} mediana_us={} p95_us={}",["legado","faces"][i],samples[50],samples[94]);
    }
}

#[test]
fn drop_de_laje_sem_modelo_preserva_meia_altura_e_recorte_da_lateral() {
    use crate::{item::ITEM_STONE_SLAB,texture::{TILE_SMOOTH_STONE,TILE_SMOOTH_STONE_SLAB_SIDE}};
    let items=crate::item::ItemRegistry::new();
    let blocks=crate::block::BlockRegistry::new();
    let mut out=Vec::new();
    push_dropped_item(&mut out,items.get(ITEM_STONE_SLAB),&blocks,None,
        Vec3::ZERO,0.,[1.,0.]);
    assert_eq!(out.len(),36);
    assert!(out.iter().all(|v|v.position[1].abs()<=0.07));
    assert!(out[..12].iter().all(|v|v.tile==u32::from(TILE_SMOOTH_STONE)));
    assert!(out[12..].iter().all(|v|v.tile==u32::from(TILE_SMOOTH_STONE_SLAB_SIDE) && v.uv[1]>=0.5));
}

#[test]
fn drops_de_aparelhos_apagados_preservam_frente_e_laterais() {
    use crate::{item::{ITEM_FURNACE,ITEM_SMOKER},texture::*};
    let items=crate::item::ItemRegistry::new();
    let blocks=crate::block::BlockRegistry::new();
    for (item,tiles) in [
        (ITEM_FURNACE,[TILE_FURNACE_TOP,TILE_FURNACE_TOP,TILE_FURNACE,TILE_FURNACE_SIDE]),
        (ITEM_SMOKER,[TILE_SMOKER_TOP,TILE_SMOKER_BOTTOM,TILE_SMOKER_FRONT,TILE_SMOKER_SIDE]),
    ] {
        let mut out=Vec::new();
        push_dropped_item(&mut out,items.get(item),&blocks,None,Vec3::ZERO,1.2,[1.,0.]);
        assert_eq!(out.len(),36);
        for (face,vertices) in out.chunks_exact(6).enumerate(){
            assert!(vertices.iter().all(|v|v.tile==u32::from(tiles[face.min(3)])));
        }
    }
}

#[test]
fn escadas_dropadas_preservam_degrau_do_bloco_e_os_uvs_sem_modelo() {
    use crate::{block::{STONE_STAIRS, WOOD_STAIRS}, item::{ITEM_STONE_STAIRS, ITEM_WOOD_STAIRS}};
    let items = crate::item::ItemRegistry::new();
    let blocks = crate::block::BlockRegistry::new();
    for (item, placed) in [(ITEM_WOOD_STAIRS, WOOD_STAIRS), (ITEM_STONE_STAIRS, STONE_STAIRS)] {
        let mesh = crate::meshing::mesh_inventory_block(placed, &blocks);
        let mut dropped = Vec::new();
        push_dropped_item(&mut dropped, items.get(item), &blocks, None, Vec3::ZERO, 0., [0.8,0.3]);
        assert!((37..=72).contains(&dropped.len()), "uma escada não pode ser um cubo");
        assert_eq!(dropped.len(), mesh.indices.len());
        assert!(dropped.iter().any(|v| v.position[1] == 0. && v.normal[1] > 0.9));
        for (v, &idx) in dropped.iter().zip(&mesh.indices) {
            let placed = mesh.vertices[idx as usize];
            assert_eq!(v.position, placed.position.map(|axis| (axis-0.5)*0.28));
            assert_eq!(v.normal, placed.normal);
            assert_eq!(v.uv, placed.uv);
            assert_eq!(v.tile, placed.tile);
            assert_eq!(v.light, [0.8, 0.3]);
        }
    }
}

#[test]
fn escada_dropada_retem_modelo_local_com_mais_de_seis_faces() {
    use crate::block::WOOD_STAIRS;
    let items = crate::item::ItemRegistry::new();
    let blocks = crate::block::BlockRegistry::new();
    let mapping = crate::vanilla_model::block_mappings().into_iter()
        .find(|mapping| mapping.block == WOOD_STAIRS).unwrap();
    let key = mapping.state.iter().map(|(k,v)| format!("{k}={v}")).collect::<Vec<_>>().join(",");
    let states = std::collections::HashMap::from([("oak_stairs".into(),
        parse_json(format!(r#"{{"variants":{{"{key}":{{"model":"minecraft:block/mock_stairs"}}}}}}"#)
            .as_bytes()).unwrap())]);
    let faces = r##"{
        "up":{"texture":"#front","uv":[2,3,6,7]},
        "down":{"texture":"#front"},"north":{"texture":"#front"},"south":{"texture":"#front"},
        "east":{"texture":"#front"},"west":{"texture":"#front"}
    }"##;
    let model = format!(r#"{{"textures":{{"front":"block/stone"}},"elements":[
        {{"from":[0,0,0],"to":[16,8,16],"faces":{faces}}},
        {{"from":[0,8,0],"to":[16,16,8],"faces":{faces}}}
    ]}}"#);
    let models = std::collections::HashMap::from([("block/mock_stairs".into(),parse_json(model.as_bytes()).unwrap())]);
    let baked = bake_models(&states, &models, blocks.len());
    let quads = baked.quads(WOOD_STAIRS).unwrap();
    assert_eq!(quads.len(),12);
    let mut dropped = Vec::new();
    push_dropped_item(&mut dropped, items.get(crate::item::ITEM_WOOD_STAIRS), &blocks, Some(&baked),
        Vec3::ZERO, 0., [1., 0.]);
    assert_eq!(dropped.len(),72);
    assert!(dropped.iter().all(|v| v.tile == crate::texture::TILE_STONE as u32));
    for (v, uv) in dropped.iter().zip(quads.iter().flat_map(|q| [0,1,2,0,2,3].map(|i|q.uv[i]))) {
        assert_eq!(v.uv, uv);
    }
}

#[test]
fn drop_da_porta_usa_sprite_nos_dois_lados_nao_meia_porta_em_caixa() {
    use crate::{item::ITEM_WOODEN_DOOR,texture::TILE_OAK_DOOR_DROP};
    let items = crate::item::ItemRegistry::new();
    let blocks = crate::block::BlockRegistry::new();
    let mut out = Vec::new();
    let at = Vec3::new(3., 2., 1.);
    push_dropped_item(&mut out, items.get(ITEM_WOODEN_DOOR), &blocks, None,
        at, std::f32::consts::FRAC_PI_2, [0.8, 0.3]);
    assert_eq!(out.len(), 12);
    for (i, face) in out.chunks_exact(6).enumerate() {
        let normal = if i == 0 { 1. } else { -1. };
        assert!(face.iter().all(|v| (v.position[0] - at.x).abs() < 1e-6
            && v.tile == u32::from(TILE_OAK_DOOR_DROP) && v.light == [0.8,0.3]
            && v.normal[0] == normal));
        let uv = [[0.,1.],[1.,1.],[1.,0.],[0.,0.]];
        assert!(uv.iter().all(|wanted| face.iter().any(|v| v.uv == *wanted)));
        let a = face[0].position;
        let b = face[1].position;
        let c = face[2].position;
        assert!(((b[1]-a[1])*(c[2]-a[2])-(b[2]-a[2])*(c[1]-a[1])) * normal > 0.);
    }
}

#[test]
fn escada_de_mao_e_alcapao_dropados_nao_viram_cubos() {
    use crate::{item::{ITEM_LADDER, ITEM_OAK_TRAPDOOR}, texture::{TILE_LADDER, TILE_OAK_TRAPDOOR}};
    let items = crate::item::ItemRegistry::new();
    let blocks = crate::block::BlockRegistry::new();
    let light = [0.85, 0.2];
    let mut geometry = Vec::new();
    push_dropped_item(&mut geometry, items.get(ITEM_LADDER), &blocks, None,
        Vec3::ZERO, 0.0, light);
    assert_eq!(geometry.len(), 12);
    assert!(geometry.iter().all(|v| v.position[2] == 0.0 && v.normal[0] == 0.0 &&
        v.normal[1] == 0.0 && v.tile == u32::from(TILE_LADDER) && v.light == light));
    assert!(geometry[..6].iter().all(|v| v.normal[2] == 1.0));
    assert!(geometry[6..].iter().all(|v| v.normal[2] == -1.0));

    geometry.clear();
    push_dropped_item(&mut geometry, items.get(ITEM_OAK_TRAPDOOR), &blocks, None,
        Vec3::ZERO, 0.8, light);
    assert_eq!(geometry.len(), 36);
    let height = 0.28 * (3.0 / 16.0);
    let (first, rest) = geometry.split_at(12);
    assert!(geometry.iter().all(|v| v.position[1].abs() == height / 2.0 &&
        v.tile == u32::from(TILE_OAK_TRAPDOOR) && v.light == light));
    assert!(first.iter().any(|v| v.uv[1] == 0.0), "tampa usa imagem inteira");
    assert!(rest.iter().all(|v| (13.0/16.0..=1.0).contains(&v.uv[1])));
}

#[test]
fn tochas_e_quatro_trilhos_dropados_usam_sprite_de_item_neutro() {
    use crate::{item::*, texture::*};
    let items = ItemRegistry::new();
    let blocks = crate::block::BlockRegistry::new();
    let pos = Vec3::new(13.25, 49.5, -71.5);
    let yaw: f32 = 0.83;
    let normal = [yaw.sin(), 0.0, yaw.cos()];
    let light = [0.3, 0.8];
    let mut vertices = Vec::new();
    for (item, tile) in [
        (ITEM_TORCH,TILE_TORCH), (ITEM_REDSTONE_TORCH,TILE_REDSTONE_TORCH),
        (ITEM_RAIL,TILE_RAIL), (ITEM_POWERED_RAIL,TILE_POWERED_RAIL_OFF),
        (ITEM_DETECTOR_RAIL,TILE_DETECTOR_RAIL_OFF), (ITEM_ACTIVATOR_RAIL,TILE_ACTIVATOR_RAIL_OFF),
    ] {
        vertices.clear();
        push_dropped_item(&mut vertices, items.get(item), &blocks, None, pos, yaw, light);
        assert_eq!(vertices.len(), 12, "dois lados de um único plano por item");
        assert!(vertices.iter().all(|v| v.tile == u32::from(tile) && v.light == light));
        for (i,v) in vertices.iter().enumerate() {
            let [x,y,z] = v.position;
            let plane = (x-pos.x)*normal[0] + (z-pos.z)*normal[2];
            assert!(plane.abs() < 0.00001);
            assert!(((y-pos.y).abs()-0.14).abs() < 0.00001);
            assert_eq!(v.normal, if i < 6 {normal} else {normal.map(|c| -c)});
        }
        assert!(vertices.iter().any(|v| v.uv == [0.0,0.0]));
        assert!(vertices.iter().any(|v| v.uv == [1.0,1.0]));
    }
}

#[test]
fn portao_dropado_preserva_postes_travessas_e_uv_sem_pacote() {
    use crate::{block::FENCE_GATE_CLOSED, item::ITEM_OAK_FENCE_GATE};
    let items = ItemRegistry::new();
    let blocks = crate::block::BlockRegistry::new();
    let mesh = crate::meshing::mesh_inventory_block(FENCE_GATE_CLOSED, &blocks);
    let mut out = Vec::with_capacity(48 * 6);
    let at = Vec3::new(2., 3., 4.);
    let yaw: f32 = 0.7;
    let (sin, cos) = yaw.sin_cos();
    let rotate = |v: [f32; 3]| [v[0] * cos + v[2] * sin, v[1], -v[0] * sin + v[2] * cos];
    push_dropped_item(&mut out, items.get(ITEM_OAK_FENCE_GATE), &blocks, None,
        at, yaw, [0.7, 0.2]);
    assert!((37..=48 * 6).contains(&out.len()), "portão não pode ser um cubo");
    assert_eq!(out.len(), mesh.indices.len());
    let top = mesh.vertices.iter().filter(|v| v.position[1] == 1.0).collect::<Vec<_>>();
    assert!(top.iter().any(|v| v.position[0] <= 0.125));
    assert!(top.iter().any(|v| v.position[0] >= 0.875));
    assert!(top.iter().all(|v| v.position[0] <= 0.125 || v.position[0] >= 0.875));
    for (v, &index) in out.iter().zip(&mesh.indices) {
        let placed = mesh.vertices[index as usize];
        let p = rotate(placed.position.map(|coord| (coord - 0.5) * 0.28));
        assert_eq!(v.position, [at.x + p[0], at.y + p[1], at.z + p[2]]);
        assert_eq!(v.normal, rotate(placed.normal));
        assert_eq!(v.uv, placed.uv);
        assert_eq!(v.tile, placed.tile);
        assert_eq!(v.light, [0.7,0.2]);
    }
    assert_eq!(out.capacity(), 48 * 6);
}

#[test]
fn cerca_e_muro_dropados_leem_modelo_do_item_em_vez_do_blockstate() {
    use crate::{block::{COBBLESTONE_WALL, OAK_FENCE}, item::{ITEM_COBBLESTONE_WALL, ITEM_OAK_FENCE}};
    let items = ItemRegistry::new();
    let blocks = crate::block::BlockRegistry::new();
    let mut models = std::collections::HashMap::new();
    let json = |value: &str| parse_json(value.as_bytes()).unwrap();
    models.insert("block/item_fixture".into(), json(r##"{
       "elements":[
         {"from":[1,0,6],"to":[15,3,10],"faces":{"south":{"texture":"#face","uv":[1,13,15,16]}}},
         {"from":[6,0,6],"to":[10,16,10],"faces":{"south":{"texture":"#face","uv":[6,0,10,16]}}}
       ]
    }"##));
    models.insert("item/oak_fence".into(), json(r#"{"parent":"minecraft:block/item_fixture",
        "textures":{"face":"minecraft:block/oak_planks"}}"#));
    models.insert("item/cobblestone_wall".into(), json(r#"{"parent":"minecraft:block/item_fixture",
        "textures":{"face":"minecraft:block/cobblestone"}}"#));
    let baked = bake_models(&Default::default(), &models, blocks.len());
    for (item, block, expected_tile) in [
        (ITEM_OAK_FENCE, OAK_FENCE, crate::texture::TILE_PLANKS),
        (ITEM_COBBLESTONE_WALL, COBBLESTONE_WALL, crate::texture::TILE_COBBLESTONE),
    ] {
        assert!(baked.quads(block).is_none(), "fixture não tem blockstate");
        let asset = baked.connector_drop(block).unwrap();
        let mut vertices = Vec::new();
        push_dropped_item(&mut vertices,items.get(item),&blocks,Some(&baked),
            Vec3::ZERO,0.,[0.7,0.2]);
        assert_eq!(vertices.len(),12);
        for (vertex, (quad, index)) in vertices.iter().zip(
            asset.iter().flat_map(|q| [0usize,1,2,0,2,3].map(|i| (q,i)))
        ) {
            assert_eq!(vertex.tile, u32::from(expected_tile));
            assert_eq!(vertex.uv, quad.uv[index]);
            assert_eq!(vertex.position, quad.corners[index].map(|x| (x - 0.5)*0.28));
        }
        vertices.clear();
        push_dropped_item(&mut vertices,items.get(item),&blocks,None,Vec3::ZERO,0.,[0.7,0.2]);
        assert!(!vertices.is_empty());
        assert!(vertices.iter().all(|vertex| vertex.position[0].abs() < 0.14));
    }
}


#[test]
fn drops_de_itens_usam_sprite_em_vez_de_minerio_lã_ou_plantacao() {
    use crate::item::{
        ITEM_APPLE, ITEM_BREAD, ITEM_CAKE, ITEM_DIAMOND, ITEM_ENCHANTED_BOOK, ITEM_IRON_INGOT,
        ITEM_IRON_SWORD, ITEM_REDSTONE, ITEM_WHEAT,
    };
    let registry = crate::item::ItemRegistry::new();
    let blocks = crate::block::BlockRegistry::new();
    let atlas = crate::viewmodel::sprite_atlas();
    let check_local_jar = std::env::var_os("TECHCRAFT_VERIFY_DROP_LOCAL_JAVA").is_some();
    if check_local_jar {
        let mut local = 0;
        let mut without_local = Vec::new();
        for def in registry.all().iter().filter(|def| def.places.is_none()) {
            if crate::texpack::item_icon(def.name).is_some() {
                local += 1;
            } else {
                without_local.push(def.name);
            }
        }
        println!("DROP_ART_LOCAL {local} itens; demais sem ícone direto: {without_local:?}");
    }
    let mut out = Vec::new();
    for id in [ITEM_DIAMOND, ITEM_WHEAT, ITEM_BREAD, ITEM_APPLE, ITEM_IRON_SWORD,
        ITEM_IRON_INGOT, ITEM_ENCHANTED_BOOK, ITEM_REDSTONE, ITEM_CAKE]
    {
        let def = registry.get(id).unwrap();
        let sprite = atlas.itens.get(&id).expect(def.name);
        assert_ne!(sprite.camada, u32::from(def.tile), "{}", def.name);
        out.clear();
        push_dropped_item(&mut out, Some(def), &blocks, None, Vec3::ZERO, 0.3, [0.7, 0.1]);
        assert_eq!(out.len(), 12, "{}: dois lados, sem cubo", def.name);
        assert!(out.iter().all(|v| v.tile == sprite.camada && v.light == [0.7, 0.1]));
        assert!(out[..6].iter().zip(&out[6..]).all(|(a,b)| a.normal == b.normal.map(|x|-x)));
        if check_local_jar {
            let png = crate::texpack::item_icon(def.name).expect(def.name);
            let offset = (sprite.camada - atlas.primeira_camada) as usize * 64 * 64 * 4;
            let mut transparent = false;
            let mut opaque = false;
            for y in 0..64u32 {
                for x in 0..64u32 {
                    let i = offset + ((y * 64 + x) as usize) * 4;
                    let expected = png.pixel(x * png.width / 64, y * png.height / 64);
                    assert_eq!(&atlas.camadas[i..i+4], &expected, "{}", def.name);
                    transparent |= expected[3] == 0;
                    opaque |= expected[3] == 255;
                }
            }
            assert!(transparent && opaque, "{}: sem a máscara do item", def.name);
        }
    }
}

#[test]
fn drop_exclusivo_reusa_pixels_locais_sem_deslocar_atlas_da_mao() {
    let atlas = crate::viewmodel::sprite_atlas();
    let registry = crate::item::ItemRegistry::new();
    let blocks = crate::block::BlockRegistry::new();
    let verify = std::env::var_os("TECHCRAFT_VERIFY_DROP_LOCAL_JAVA").is_some();
    let Some(pack) = crate::texpack::global() else {
        assert!(!verify, "teste explícito precisa do JAR original");
        assert!(atlas.drop_layers.is_empty());
        return;
    };
    if verify {
        use crate::item::*;
        for id in [ITEM_OAK_BOAT,ITEM_MINECART,ITEM_BEETROOT,ITEM_BEETROOT_SEEDS,ITEM_BEETROOT_SOUP,
            ITEM_SADDLE,ITEM_COD_BUCKET,ITEM_COOKED_COD,ITEM_RABBIT_HIDE,ITEM_CARROT_ON_A_STICK,
            ITEM_DRAGON_BREATH,ITEM_REPEATER,ITEM_COMPARATOR,ITEM_CAMPFIRE,ITEM_LANTERN,ITEM_SHULKER_BOX,
            ITEM_RABBIT_STEW,ITEM_PUMPKIN_PIE,ITEM_POISONOUS_POTATO,ITEM_COOKIE,ITEM_SWEET_BERRIES,
            ITEM_GLOW_BERRIES,crate::dye_palette::COCOA_BEANS_ITEM]{
            assert!(atlas.drop_layers.contains_key(&id),"JAR local sem sprite obrigatório: {id:?}");
        }
        assert_eq!(atlas.drop_layers.len(),pack.drop_icons.len());
    }
    let mut out = Vec::new();
    for (id, image) in &pack.drop_icons {
        let Some(layer) = atlas.drop_layers.get(id).copied() else {
            assert!(!verify);
            continue;
        };
        assert!(u32::from(layer) > atlas.uv_debug_camada);
        let i = (u32::from(layer) - atlas.primeira_camada) as usize * 64 * 64 * 4;
        assert_eq!(&atlas.camadas[i..i+64*64*4], &image.scaled_nearest(64, 64).rgba);
        out.clear();
        push_dropped_item(&mut out, registry.get(*id), &blocks, None, Vec3::ZERO, 0.8, [0.7, 0.1]);
        assert_eq!(out.len(), if *id == crate::item::ITEM_SHULKER_BOX { 60 } else { 12 }, "{id:?}");
        assert!(out.iter().all(|v| v.tile == u32::from(layer)));
        out.clear();
        push_dropped_item_bounded(&mut out, registry.get(*id), &blocks, None, Vec3::ZERO,
            0.8, [0.7, 0.1], atlas.uv_debug_camada + 1);
        assert!(!out.is_empty());
        assert!(out.iter().all(|v| v.tile <= atlas.uv_debug_camada));
    }
}


#[test]
fn caixa_shulker_fechada_sem_faces_internas_ou_sobrepostas() {
    use crate::mob_model::closed_shulker_box_outer_faces;
    let faces = closed_shulker_box_outer_faces().collect::<Vec<_>>();
    assert_eq!(faces.len(), 10);
    assert_eq!(faces.iter().filter(|f| f.normal.y.abs() == 1.0).count(), 2);
    for side in faces.iter().filter(|f| f.normal.y == 0.) {
        let lo = side.corners.iter().map(|v|v.y).reduce(f32::min).unwrap();
        let hi = side.corners.iter().map(|v|v.y).reduce(f32::max).unwrap();
        assert!((lo == -0.5 && hi == -0.25) || (lo == -0.25 && hi == 0.5));
        assert!(side.uvs.iter().flatten().all(|&coord| (0.0..=1.0).contains(&coord)));
    }
}

#[test]
fn flora_food_drop_is_item_sprite_not_placed_plant(){
    use crate::item::{ITEM_SWEET_BERRIES,ITEM_GLOW_BERRIES,ITEM_BROWN_MUSHROOM,ITEM_RED_MUSHROOM};
    let registry=crate::item::ItemRegistry::new();let blocks=crate::block::BlockRegistry::new();
    let atlas=crate::viewmodel::sprite_atlas();let mut out=Vec::new();
    for id in [ITEM_SWEET_BERRIES,ITEM_GLOW_BERRIES,ITEM_BROWN_MUSHROOM,ITEM_RED_MUSHROOM]{
        let def=registry.get(id).unwrap();assert_eq!(def.places.is_some(),id!=ITEM_GLOW_BERRIES);
        let tile=atlas.drop_layers.get(&id).copied().map(u32::from)
            .unwrap_or_else(||atlas.itens.get(&id).unwrap().camada);
        out.clear();push_dropped_item(&mut out,Some(def),&blocks,None,Vec3::ZERO,0.3,[0.7,0.1]);
        assert_eq!(out.len(),12,"{}",def.name);
        assert!(out.iter().all(|v|v.tile==tile&&v.light==[0.7,0.1]));
        assert!(out[..6].iter().zip(&out[6..]).all(|(a,b)|a.normal==b.normal.map(|x|-x)));
    }
    println!("FLORA_FOOD_DROP_OK species=4 faces=2 plant_unchanged=1");
}
