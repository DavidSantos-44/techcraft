//! Verificação do atlas procedural: nenhuma arte externa é lida ou distribuída.
fn main(){
    use jogo_voxel::texture::{generate_atlas,ATLAS_LAYERS,TILE_SALMON_BUCKET,TILE_SALMON_SHEET,TILE_COOKIE,TILE_SIZE};
    assert_eq!(TILE_SALMON_BUCKET,TILE_COOKIE+1);
    assert_eq!(TILE_SALMON_SHEET,TILE_SALMON_BUCKET+1);
    assert_eq!(ATLAS_LAYERS,u32::from(TILE_SALMON_SHEET)+1);
    let path=std::env::args_os().nth(1).expect("arquivo descartável de saída");
    let atlas=generate_atlas();
    let n=TILE_SALMON_BUCKET as usize*TILE_SIZE as usize*TILE_SIZE as usize*4;
    let prefix=&atlas[..n];std::fs::write(path,prefix).unwrap();
    println!("G19_ATLAS_PREFIX layers={} bytes={} crc={:08x} appended=2",TILE_SALMON_BUCKET,n,jogo_voxel::texpack::crc32(prefix));
}
