//! Verificação do atlas procedural: nenhuma arte externa é lida ou distribuída.
fn main(){
    use jogo_voxel::texture::{generate_atlas,ATLAS_LAYERS,TILE_PUFFERFISH_BUCKET,TILE_PUFFERFISH_SHEET,TILE_SALMON_SHEET,TILE_SIZE};
    assert_eq!(TILE_PUFFERFISH_BUCKET,TILE_SALMON_SHEET+1);
    assert_eq!(TILE_PUFFERFISH_SHEET,TILE_PUFFERFISH_BUCKET+1);
    assert_eq!(ATLAS_LAYERS,u32::from(TILE_PUFFERFISH_SHEET)+1);
    let path=std::env::args_os().nth(1).expect("arquivo descartável de saída");
    let atlas=generate_atlas();
    let n=TILE_PUFFERFISH_BUCKET as usize*TILE_SIZE as usize*TILE_SIZE as usize*4;
    let prefix=&atlas[..n];std::fs::write(path,prefix).unwrap();
    println!("V96_ATLAS_PREFIX layers={} bytes={} crc={:08x} appended=2",TILE_PUFFERFISH_BUCKET,n,jogo_voxel::texpack::crc32(prefix));
}
