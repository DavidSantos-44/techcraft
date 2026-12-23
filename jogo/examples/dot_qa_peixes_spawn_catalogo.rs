//! Diagnostic only. Takes the player's exact official local Java client JAR;
//! does not produce a save, spawn a mob, change launcher or extract assets.
fn main(){
    use jogo_voxel::{fish_spawn_qa::{FishSpawnCatalog,species_id},biome::Biome};
    let path=std::env::args_os().nth(1).expect("caminho do client 1.21.1 oficial");
    let c=FishSpawnCatalog::from_local_jar(std::path::Path::new(&path)).expect("catálogo local exato");
    let mut positive=0;let mut entries=0;
    for (id,rows) in c.profiles(){if !rows.is_empty(){positive+=1;entries+=rows.len();
        for r in rows{println!("LOCAL_FISH_ROW biome={id} species={} weight={} group={}-{} any_height={}",species_id(r.species),r.weight,r.min,r.max,c.allows_tropical_any_height(id));}
    }}
    assert_eq!(c.profiles().count(),64);assert_eq!(positive,13);assert_eq!(entries,20);
    assert!(c.river_profile(Biome::River).is_some());assert!(c.river_profile(Biome::Ocean).is_none());assert!(c.river_profile(Biome::DeepOcean).is_none());
    assert!(c.reduced_water_ambient("river")&&c.reduced_water_ambient("frozen_river"));
    assert_eq!(c.profiles().filter(|(id,_)|c.reduced_water_ambient(id)).count(),2);
    println!("SALMON_REDUCED_TAG_OK river=1 frozen=1 all_others=0 veto=0.98");
    println!("FISH_SPAWN_LOCAL_OK biomes=64 positive=13 entries=20 river_equivalent=1 oceans_ambiguous=2 sha256=verified natural=off");
}
