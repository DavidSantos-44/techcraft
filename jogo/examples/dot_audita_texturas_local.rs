use jogo_voxel::{texture as tex, texpack};
fn main() {
    let path=std::env::args_os().nth(1).expect("JAR");
    let pack=texpack::load_from_path(std::path::Path::new(&path)).unwrap();
    let raw=tex::generate_atlas();
    let mut procedural=raw.clone();
    texpack::apply_pack_for_terrain_ab(&pack,&mut procedural,true);
    let mut imported=raw.clone();
    let count=texpack::apply_pack_to_atlas(&pack,&mut imported);
    assert_eq!(procedural.len(),imported.len());
    let bytes=(tex::TILE_SIZE*tex::TILE_SIZE*4) as usize;
    let changed=procedural.chunks_exact(bytes).zip(imported.chunks_exact(bytes)).filter(|(a,b)|a!=b).count();
    println!("{}x{}, {} layers, {} mip levels, {} bytes in mip 0; {} mapped tiles, {} changed layers.",
        tex::TILE_SIZE,tex::TILE_SIZE,tex::ATLAS_LAYERS,tex::MIP_LEVELS,procedural.len(),count,changed);
    let terrain=[
        ("pedra",tex::TILE_STONE),("terra",tex::TILE_DIRT),("areia",tex::TILE_SAND),
        ("grama topo",tex::TILE_GRASS_TOP),("grama lateral",tex::TILE_GRASS_SIDE),
        ("cascalho",tex::TILE_GRAVEL),("tronco",tex::TILE_LOG_SIDE),("folhas",tex::TILE_LEAVES),
        ("agua",tex::TILE_WATER),
    ];
    for (name,t) in terrain {
        let at=t as usize*bytes;
        println!("{name}: mapped={} pixels_changed={}",
            pack.tile(t).is_some(),procedural[at..at+bytes].chunks_exact(4).zip(imported[at..at+bytes].chunks_exact(4)).filter(|(a,b)|a!=b).count());
    }
}
