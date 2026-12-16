use jogo_voxel::save::{load_game,SaveError};
fn main() {
    let dir=std::path::PathBuf::from(std::env::args_os().nth(1).unwrap());
    let old=dir.join("legado-v29.dvxl");
    let new=dir.join("costura-v30.dvxl");
    assert!(load_game(&old).is_ok());
    let bytes=std::fs::read(&new).unwrap();
    assert!(matches!(load_game(&new),Err(SaveError::UnsupportedVersion(30))));
    assert_eq!(std::fs::read(&new).unwrap(),bytes);
    assert!(!dir.join("costura-v30.dvxl.bak").exists());
    println!("Leitor anterior abriu v29, recusou v30 e preservou {} bytes, sem backup novo",bytes.len());
}
