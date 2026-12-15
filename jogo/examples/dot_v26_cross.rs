use std::{collections::HashMap,path::Path};
use jogo_voxel::{
    block::{SAND,STONE},falling_blocks::FallingBlocks,item::{ItemId,ItemRegistry,ItemStack},
    math::{IVec3,Vec3},save::{load_game,save_game,save_version_of,SaveError,PlayerSave},
    storage::{chest_block,ChestFacing,ChestHalf,ChestPose},survival::SurvivalState,world::World,
};
const ID: ItemId = ItemId(645);
fn crc32(bytes:&[u8])->u32 {
    let mut c=!0u32;
    for &b in bytes { c^=u32::from(b);for _ in 0..8 { c=(c>>1)^(0xedb8_8320&0u32.wrapping_sub(c&1)); }}
    !c
}
fn retag(mut bytes:Vec<u8>,v:u32)->Vec<u8> {
    bytes.truncate(bytes.len()-4);
    bytes[4..8].copy_from_slice(&v.to_le_bytes());
    let crc=crc32(&bytes);
    bytes.extend_from_slice(&crc.to_le_bytes());bytes
}
fn main(){
    let args:Vec<_>=std::env::args().collect();
    let dir=Path::new(&args[1]);let mode=&args[2];
    let feet=Vec3::new(8.5,83.,8.5);
    let p=IVec3::new(7,81,8);
    let mut w=World::new(77);w.set_block_quiet(p,STONE);
    let empty=PlayerSave::new(feet,0.,0.,feet,SurvivalState::new());
    let furnaces=HashMap::new();
    if mode=="legacy-v24" {
        let unguarded=dir.join("legado-item16.dvxl");
        assert_eq!(load_game(&unguarded).unwrap().player.unwrap().survival.inventory.slots[0].unwrap().item,ID);
        assert!(ItemRegistry::new().get(ID).is_none());
        let protected=dir.join("novo-item26.dvxl");
        let before=std::fs::read(&protected).unwrap();
        assert!(matches!(load_game(&protected),Err(SaveError::UnsupportedVersion(26))));
        assert!(matches!(save_game(&w,&empty,&furnaces,&protected),Err(SaveError::UnsupportedVersion(26))));
        assert_eq!(std::fs::read(&protected).unwrap(),before);
        println!("Leitor v24 aceita ID 645 desconhecido em v16; recusa ler/gravar v26 e não altera o arquivo.");
        return;
    }
    for ver in [16,23,24] {
        if ver==23 {
            w.set_block_quiet(p,chest_block(ChestPose{facing:ChestFacing::North,half:ChestHalf::Single}));
        } else if ver==24 {
            let source=IVec3::new(8,102,8); w.set_block_quiet(source,SAND);
            let mut falling=FallingBlocks::new(); falling.notify_edit(&w,source);
            for _ in 0..8 { let _=falling.tick(&mut w); }
            assert!(w.set_falling_records(&falling.saved_records(&w).unwrap()));
        }
        let base=dir.join(format!("{mode}-base{ver}.dvxl"));
        save_game(&w,&empty,&furnaces,&base).unwrap();
        assert_eq!(save_version_of(&std::fs::read(&base).unwrap()),Some(ver));
    }
    let mut player=empty;
    player.survival.inventory.slots[0]=Some(ItemStack::new(&ItemRegistry::new(),ID,7));
    // Reconstrói a mesma base v16; voo fica no exemplar sem itens v24.
    let modern=w;
    let mut w=World::new(77);w.set_block_quiet(p,STONE);
    if mode=="legado" {
        let unguarded=dir.join("legado-item16.dvxl");
        save_game(&w,&player,&furnaces,&unguarded).unwrap();
        let bytes=std::fs::read(&unguarded).unwrap();
        assert_eq!(save_version_of(&bytes),Some(16));
        let modern_path=dir.join("legado-item24.dvxl");
        save_game(&modern,&player,&furnaces,&modern_path).unwrap();
        let modern_bytes=std::fs::read(&modern_path).unwrap();
        assert_eq!(save_version_of(&modern_bytes),Some(24));
        let tagged=dir.join("ingenuo-item25.dvxl");
        std::fs::write(&tagged,retag(modern_bytes,25)).unwrap();
        assert!(matches!(load_game(&tagged),Err(SaveError::CorruptChunk)));
        let before=std::fs::read(&tagged).unwrap();
        save_game(&w,&player,&furnaces,&tagged).unwrap();
        assert_ne!(std::fs::read(&tagged).unwrap(),before);
        assert_eq!(save_version_of(&std::fs::read(&tagged).unwrap()),Some(16));
        println!("v25 antigo escreve item em v16. Item-only retag v25: leitor recusa, mas escritor SOBRESCREVE como v16.");
    } else if mode=="novo" {
        let old=load_game(&dir.join("legado-item16.dvxl")).unwrap();
        let p=old.player.unwrap();
        assert_eq!(p.survival.inventory.slots[0].unwrap().count,7);
        let qualified=dir.join("novo-item26.dvxl");
        save_game(&old.world,&p,&furnaces,&qualified).unwrap();
        assert_eq!(save_version_of(&std::fs::read(&qualified).unwrap()),Some(26));
        assert_eq!(load_game(&qualified).unwrap().player.unwrap().survival.inventory.slots[0].unwrap().item,ID);
        println!("novo importa v16 e reabre v26 com item; bases v16/v23/v24 gravadas.");
    } else {
        let qualified=dir.join("novo-item26.dvxl");
        let before=std::fs::read(&qualified).unwrap();
        assert!(matches!(load_game(&qualified),Err(SaveError::UnsupportedVersion(26))));
        assert!(matches!(save_game(&w,&player,&furnaces,&qualified),Err(SaveError::UnsupportedVersion(26))));
        assert_eq!(std::fs::read(&qualified).unwrap(),before);
        println!("v25 real não lê nem escreve o v26; bytes intactos.");
    }
}
