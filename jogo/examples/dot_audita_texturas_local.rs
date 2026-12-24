use jogo_voxel::{texture as tex, texpack};
fn main() {
    let path=std::env::args_os().nth(1).expect("JAR");
    let start=std::time::Instant::now();
    let pack=texpack::load_from_path(std::path::Path::new(&path)).unwrap();
    println!("Ler/decodificar instalação: {:.1} ms (CPU, uma vez)",start.elapsed().as_secs_f64()*1000.);
    let raw=tex::generate_atlas();
    let mut procedural=raw.clone();
    texpack::apply_pack_for_terrain_ab(&pack,&mut procedural,true);
    let mut imported=raw.clone();
    let count=texpack::apply_pack_to_atlas(&pack,&mut imported);
    assert_eq!(procedural.len(),imported.len());
    let bytes=(tex::TILE_SIZE*tex::TILE_SIZE*4) as usize;
    let differences=procedural.chunks_exact(bytes).zip(imported.chunks_exact(bytes)).enumerate()
        .filter_map(|(i,(a,b))|(a!=b).then_some(i as u16)).collect::<Vec<_>>();
    let changed=differences.len();
    let mut allowed=vec![
        tex::TILE_STONE,tex::TILE_DIRT,tex::TILE_SAND,tex::TILE_GRAVEL,tex::TILE_GRASS_TOP,
        tex::TILE_GRASS_SIDE,tex::TILE_LOG_SIDE,tex::TILE_LOG_TOP,tex::TILE_LEAVES,tex::TILE_WATER,
    ];
    for t in allowed.clone() {
        if let Some(index)=tex::VARIANT_TILES.iter().position(|&tile|tile==t) {
            let start=tex::VARIANT_BASE as u16+index as u16*3;
            allowed.extend(start..start+3);
        }
    }
    allowed.extend(tex::TILE_WATER_STILL_BASE..tex::TILE_WATER_FLOW_BASE+tex::WATER_ANIM_FRAMES);
    assert!(changed>0 && differences.iter().all(|layer|allowed.contains(layer)));
    assert!(differences.iter().any(|&layer|layer==tex::TILE_STONE));
    println!("{}x{}, {} layers, {} mip levels, {} bytes in mip 0; {} mapped tiles, {} changed layers.",
        tex::TILE_SIZE,tex::TILE_SIZE,tex::atlas_layers(),tex::MIP_LEVELS,procedural.len(),count,changed);
    let terrain=[
        ("pedra",tex::TILE_STONE),("terra",tex::TILE_DIRT),("areia",tex::TILE_SAND),
        ("grama topo",tex::TILE_GRASS_TOP),("grama lateral",tex::TILE_GRASS_SIDE),
        ("cascalho",tex::TILE_GRAVEL),("tronco",tex::TILE_LOG_SIDE),("folhas",tex::TILE_LEAVES),
        ("agua",tex::TILE_WATER),
    ];
    for (name,t) in terrain {
        assert!(pack.tile(t).is_some(), "faltou {name}");
        let at=t as usize*bytes;
        println!("{name}: mapped={} pixels_changed={}",
            pack.tile(t).is_some(),procedural[at..at+bytes].chunks_exact(4).zip(imported[at..at+bytes].chunks_exact(4)).filter(|(a,b)|a!=b).count());
    }
}
