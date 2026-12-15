use std::{collections::HashMap,path::Path};
use jogo_voxel::{
    block::{BlockId,comparator_block,SAND,SMOKER,STONE},
    falling_blocks::FallingBlocks,item::{ItemRegistry,ItemStack,ITEM_COMPARATOR},
    math::{IVec3,Vec3},save::{load_game,save_game,save_version_of,PlayerSave,SaveError},
    storage::{chest_block,ChestFacing,ChestHalf,ChestPose},survival::SurvivalState,world::World,
};
fn main(){
    let argv:Vec<_>=std::env::args().collect();
    let out=Path::new(&argv[1]);let mode=&argv[2];
    let mut w=World::new(77);
    let mut p=PlayerSave::new(Vec3::new(7.5,83.,8.5),0.,0.,Vec3::new(7.5,83.,8.5),SurvivalState::new());
    let f=HashMap::new();
    let cell=IVec3::new(7,81,8);
    w.set_block_quiet(cell,STONE);
    for v in [16,23,24,25,26,27] {
        match v {
            23=>{w.set_block_quiet(cell,chest_block(ChestPose{facing:ChestFacing::North,half:ChestHalf::Single}));},
            24=>{
                let q=IVec3::new(11,99,8);
                w.set_block_quiet(q,SAND);
                let mut falling=FallingBlocks::new();falling.notify_edit(&w,q);
                for _ in 0..8 { let _=falling.tick(&mut w); }
                assert!(w.set_falling_records(&falling.saved_records(&w).unwrap()));
            }
            25=>{w.set_block_quiet(IVec3::new(8,81,8),comparator_block(1,true,4));},
            26=>{p.survival.inventory.slots[0]=Some(ItemStack::new(&ItemRegistry::new(),ITEM_COMPARATOR,1));}
            27=>{w.set_block_quiet(IVec3::new(9,81,8),SMOKER);},
            _=>{}
        };
        let path=out.join(format!("{mode}-base{v}.dvxl"));
        save_game(&w,&p,&f,&path).unwrap();
        assert_eq!(save_version_of(&std::fs::read(path).unwrap()),Some(v));
    }
    let path=out.join("placa-v28.dvxl");
    if mode=="novo" {
        let cell=IVec3::new(10,83,8);
        w.set_block_quiet(IVec3::new(10,82,8),STONE);
        w.set_block_quiet(cell,BlockId(492));
        save_game(&w,&p,&f,&path).unwrap();
        let back=load_game(&path).unwrap();
        assert_eq!(back.versao,28);
        assert_eq!(back.world.get_block(cell),BlockId(491));
        assert_eq!(back.world.falling_records(),w.falling_records());
        println!("v28 preserva v27/v26/v25 e FAL1, mas reabre placa não pressionada.");
    } else {
        let before=std::fs::read(&path).unwrap();
        assert!(matches!(load_game(&path),Err(SaveError::UnsupportedVersion(28))));
        assert!(matches!(save_game(&w,&p,&f,&path),Err(SaveError::UnsupportedVersion(28))));
        assert_eq!(std::fs::read(&path).unwrap(),before);
        println!("v27 real nega ler e sobrescrever v28: arquivo idêntico.");
    }
}
