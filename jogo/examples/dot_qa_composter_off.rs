//! Non-test executable: same feature build still has no permission to
//! open V114; old data remains intact; stripped native IDs fail closed.
use jogo_voxel::save::{game_from_bytes,game_to_bytes,save_version_of,SaveError};
fn main(){
    let root=std::path::PathBuf::from(std::env::args_os().nth(1).expect("disposable fixture dir"));
    let read=|name|std::fs::read(root.join(name)).unwrap();
    let legacy=read("legacy.dvxl");let native=read("v114.dvxl");let stripped=read("stripped.dvxl");
    let got=game_from_bytes(&legacy).unwrap();assert_eq!(game_to_bytes(&got.world,got.player.as_ref(),&std::collections::HashMap::new()),legacy);
    assert_eq!(save_version_of(&native),Some(114));assert!(matches!(game_from_bytes(&native),Err(SaveError::UnsupportedVersion(114))));
    assert!(matches!(game_from_bytes(&stripped),Err(SaveError::CorruptChunk)));
    assert_eq!(read("legacy.dvxl"),legacy);assert_eq!(read("v114.dvxl"),native);assert_eq!(read("stripped.dvxl"),stripped);
    println!("COMPOSTER_V114_OFF_OK feature={} legacy_exact=1 refused=2 source_unchanged=3",u8::from(cfg!(feature="qa-composter-state")));
}
