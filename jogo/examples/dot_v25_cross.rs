use std::{collections::HashMap,path::Path};
use jogo_voxel::{
 block::{comparator_block,SAND,STONE},falling_blocks::FallingBlocks,math::{IVec3,Vec3},
 save::{game_from_bytes,load_game,save_game,save_version_of,world_to_bytes,PlayerSave,SaveError},
 storage::{chest_block,ChestFacing,ChestHalf,ChestPose},survival::SurvivalState,world::World,
};
fn main(){
    let args:Vec<_>=std::env::args().collect();
    let dir=Path::new(&args[1]);let mode=&args[2];
    let (cell,src)=(IVec3::new(7,81,8),IVec3::new(8,99,8));
    let mut w=World::new(77);
    w.set_block_quiet(cell,STONE);
    std::fs::write(dir.join(format!("{mode}-16.dvxl")),world_to_bytes(&w)).unwrap();
    w.set_block_quiet(cell,chest_block(ChestPose{facing:ChestFacing::North,half:ChestHalf::Single}));
    std::fs::write(dir.join(format!("{mode}-23.dvxl")),world_to_bytes(&w)).unwrap();
    let mut f=FallingBlocks::new();
    w.set_block_quiet(src,SAND);
    f.notify_edit(&w,src);
    for _ in 0..8 {let _=f.tick(&mut w);}
    assert!(w.set_falling_records(&f.saved_records(&w).unwrap()));
    let v24=world_to_bytes(&w);
    assert_eq!(save_version_of(&v24),Some(24));
    std::fs::write(dir.join(format!("{mode}-24.dvxl")),v24).unwrap();
    let protected=dir.join("comparador-25.dvxl");
    if mode=="novo" {
        let id=comparator_block(2,true,7);
        w.set_block_quiet(cell,id);
        let v25=world_to_bytes(&w);
        assert_eq!(save_version_of(&v25),Some(25));
        let decoded=game_from_bytes(&v25).unwrap();
        assert_eq!(decoded.world.get_block(cell),id);
        assert_eq!(decoded.world.falling_records(),w.falling_records());
        std::fs::write(protected,v25).unwrap();
        println!("novo aceita comparador e FAL1, bases v16/v23/v24 emitidas");
    } else {
        let before=std::fs::read(&protected).unwrap();
        assert!(matches!(load_game(&protected),Err(SaveError::UnsupportedVersion(25))));
        let feet=Vec3::new(8.5,83.,8.5);
        let player=PlayerSave::new(feet,0.,0.,feet,SurvivalState::new());
        assert!(matches!(save_game(&w,&player,&HashMap::new(),&protected),Err(SaveError::UnsupportedVersion(25))));
        assert_eq!(std::fs::read(&protected).unwrap(),before);
        println!("legado recusa ler/gravar v25, arquivo idêntico; bases v16/v23/v24 emitidas");
    }
}
