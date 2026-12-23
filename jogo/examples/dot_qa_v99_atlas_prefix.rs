//! Prefixo procedural anterior: sem ler ou distribuir recursos originais.
fn main(){
    use jogo_voxel::texture::*;
    assert_eq!(TILE_TROPICAL_FISH_BUCKET,TILE_PUFFERFISH_SHEET+1);
    assert_eq!(ATLAS_LAYERS,u32::from(TILE_TROPICAL_FISH_BUCKET)+15);
    let path=std::env::args_os().nth(1).expect("arquivo descartável");
    let atlas=generate_atlas();
    let n=TILE_TROPICAL_FISH_BUCKET as usize*TILE_SIZE as usize*TILE_SIZE as usize*4;
    std::fs::write(path,&atlas[..n]).unwrap();
    println!("V99_ATLAS_PREFIX layers={} bytes={} appended=15",TILE_TROPICAL_FISH_BUCKET,n);
}
