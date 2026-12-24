use jogo_voxel::{
    block::CAMPFIRE_LIT,
    campfire::{Campfires, COOK_TICKS},
    hud::{creative_tab_offers, CreativeOffer, CreativeTab},
    item::{Inventory, ItemRegistry, ItemStack, ITEM_COOKED_SALMON, ITEM_SALMON, ITEM_TROPICAL_FISH},
    math::IVec3,
    survival::GameMode,
    texture::{generate_atlas, TILE_SIZE, TILE_SALMON, TILE_COOKED_SALMON, TILE_SMOKER_LIT, TILE_TROPICAL_FISH},
    world::World,
};

#[test]
fn salmao_na_fogueira_sai_uma_vez_e_nao_cozinha_de_novo() {
    let items = ItemRegistry::new();
    let mut world = World::new(1);
    let pos = IVec3::new(3, 110, 3);
    world.set_block(pos, CAMPFIRE_LIT);
    let mut fire = Campfires::default();
    let mut inv = Inventory::new();
    inv.slots[0] = Some(ItemStack::new(&items, ITEM_SALMON, 1));
    assert_eq!(fire.insert(&world, pos, &mut inv, GameMode::Survival, &items), Some(0));
    assert!(inv.held().is_none());
    for _ in 1..COOK_TICKS {
        assert!(fire.tick(&world, 0.05, &items).is_empty());
    }
    let output = fire.tick(&world, 0.05, &items);
    assert_eq!(output.len(), 1);
    inv.slots[0] = Some(output[0].stack);
    assert_eq!(inv.held(), Some(ItemStack::new(&items, ITEM_COOKED_SALMON, 1)));
    assert!(fire.insert(&world, pos, &mut inv, GameMode::Survival, &items).is_none());
    assert!(fire.tick(&world, 0.05, &items).is_empty());
}

#[test]
fn criativo_acha_os_peixes_e_atlas_tem_fallback_proprio() {
    let items = ItemRegistry::new();
    let atlas = generate_atlas();
    let bytes = (TILE_SIZE * TILE_SIZE * 4) as usize;
    assert_eq!(TILE_SALMON, TILE_SMOKER_LIT + 1);
    assert_eq!(TILE_COOKED_SALMON, TILE_SALMON + 1);
    assert_eq!(TILE_TROPICAL_FISH, TILE_COOKED_SALMON + 1);
    let layer = |tile: u16| &atlas[usize::from(tile) * bytes..(usize::from(tile) + 1) * bytes];
    assert_ne!(layer(TILE_SALMON), layer(TILE_COOKED_SALMON));
    assert_ne!(layer(TILE_TROPICAL_FISH), layer(TILE_SALMON));
    for (id, tile, search) in [(ITEM_SALMON, TILE_SALMON, "salmao"),
        (ITEM_COOKED_SALMON, TILE_COOKED_SALMON, "salmao"),
        (ITEM_TROPICAL_FISH, TILE_TROPICAL_FISH, "peixe tropical")] {
        assert_eq!(items.get(id).unwrap().tile, tile);
        assert!(layer(tile).chunks_exact(4).any(|p| p[3] == 255));
        assert!(layer(tile).chunks_exact(4).any(|p| p[3] == 0));
        for (tab, query) in [(CreativeTab::Food, ""), (CreativeTab::Search, search)] {
            let offers = creative_tab_offers(&items, tab, query, &str::trim);
            assert!(offers.contains(&CreativeOffer::Item(id)), "{query:?} não encontrou {id:?}");
        }
    }
}

#[test]
fn pacote_local_sobrescreve_apenas_tres_camadas_de_peixe_e_le_o_idioma() {
    use std::{fs, path::PathBuf, time::{SystemTime, UNIX_EPOCH}};
    struct Scratch(PathBuf);
    impl Drop for Scratch {
        fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
    }
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let root = Scratch(std::env::temp_dir().join(format!("tc-salmon-{}-{stamp}", std::process::id())));
    let base = root.0.join("assets").join("minecraft");
    let item = base.join("textures").join("item");
    let lang = base.join("lang");
    fs::create_dir(&root.0).unwrap();
    fs::create_dir_all(&item).unwrap();
    fs::create_dir_all(&lang).unwrap();
    // Fixture PNG 1×1 sintética, apenas para reconhecer os pixels de cada arquivo.
    let png = |rgba: [u8; 4]| {
        fn append_chunk(png: &mut Vec<u8>, tag: &[u8; 4], bytes: &[u8]) {
            png.extend_from_slice(&(bytes.len() as u32).to_be_bytes());
            png.extend_from_slice(tag);
            png.extend_from_slice(bytes);
            let mut crc = u32::MAX;
            for byte in tag.iter().chain(bytes) {
                crc ^= u32::from(*byte);
                for _ in 0..8 { crc = if crc & 1 != 0 { (crc >> 1) ^ 0xedb88320 } else { crc >> 1 }; }
            }
            png.extend_from_slice(&(!crc).to_be_bytes());
        }
        let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
        append_chunk(&mut png, b"IHDR", &[0,0,0,1,0,0,0,1,8,6,0,0,0]);
        let mut zlib = vec![0x78, 0x01, 1, 5, 0, 250, 255, 0];
        zlib.extend_from_slice(&rgba);
        let (mut a, mut b) = (1u32, 1u32); // Byte inicial é o filtro 0.
        for x in rgba { a += u32::from(x); b += a; }
        zlib.extend_from_slice(&((b << 16) | a).to_be_bytes());
        append_chunk(&mut png, b"IDAT", &zlib);
        append_chunk(&mut png, b"IEND", &[]);
        png
    };
    let raw = [210, 77, 32, 255];
    let cooked = [251, 143, 102, 255];
    let tropical = [101, 55, 173, 255];
    fs::write(item.join("salmon.png"), png(raw)).unwrap();
    fs::write(item.join("cooked_salmon.png"), png(cooked)).unwrap();
    fs::write(item.join("tropical_fish.png"), png(tropical)).unwrap();
    fs::write(lang.join("pt_br.json"), r#"{"item.minecraft.salmon":"Peixe cru de teste","item.minecraft.cooked_salmon":"Peixe assado de teste","item.minecraft.tropical_fish":"Tropical de teste"}"#).unwrap();
    let pack = jogo_voxel::texpack::load_from_path(&root.0).unwrap();
    let pack_data = jogo_voxel::vanilla_data::load_from_path(&root.0).unwrap();
    assert_eq!(pack_data.display_name("salmão cru"), Some("Peixe cru de teste"));
    assert_eq!(pack_data.display_name("salmão assado"), Some("Peixe assado de teste"));
    assert_eq!(pack_data.display_name("peixe tropical"), Some("Tropical de teste"));
    let mut atlas = generate_atlas();
    let bytes = (TILE_SIZE * TILE_SIZE * 4) as usize;
    let prefix = atlas[..usize::from(TILE_SALMON) * bytes].to_vec();
    jogo_voxel::texpack::apply_pack_to_atlas(&pack, &mut atlas);
    assert_eq!(atlas[..prefix.len()], prefix);
    for (name, tile, rgba) in [("salmão cru", TILE_SALMON, raw), ("salmão assado", TILE_COOKED_SALMON, cooked), ("peixe tropical", TILE_TROPICAL_FISH, tropical)] {
        assert_eq!(pack.item_icon(name).unwrap().pixel(0, 0), rgba);
        assert_eq!(pack.inventory_icon(name).unwrap().pixel(0, 0), rgba);
        let at = usize::from(tile) * bytes;
        assert!(atlas[at..at+bytes].chunks_exact(4).all(|p| p == rgba));
    }
    println!("SALMON_LOCAL_ASSETS_OK textures=2 atlas_bytes={} names=2", 2 * bytes);
    println!("FISH_LOCAL_ASSETS_OK textures=3 atlas_bytes={} names=3", 3 * bytes);
}
