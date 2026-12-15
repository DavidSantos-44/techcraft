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
    w.set_block_quiet(IVec3::new(10,83,8),BlockId(491));
    let base=out.join(format!("{mode}-base28.dvxl"));
    save_game(&w,&p,&f,&base).unwrap();
    let original=std::fs::read(&base).unwrap();
    assert_eq!(save_version_of(&original),Some(28));
    let path=out.join("porta-v29.dvxl");
    if mode=="novo" {
        std::fs::write(&path,&original).unwrap();
        let lower=IVec3::new(14,83,8);
        let upper=IVec3::new(14,84,8);
        w.set_block_quiet(lower,BlockId(495)); // direção 2, energizada, fechada.
        w.set_block_quiet(upper,BlockId(499));
        save_game(&w,&p,&f,&path).unwrap();
        let bytes=std::fs::read(&path).unwrap();
        assert_eq!(save_version_of(&bytes),Some(29));
        assert_eq!(std::fs::read(format!("{}.v28.bak",path.display())).unwrap(),original);
        let back=load_game(&path).unwrap();
        assert_eq!((back.world.get_block(lower),back.world.get_block(upper)),(BlockId(495),BlockId(499)));
        assert_eq!(back.world.falling_records(),w.falling_records());
        let down=out.join("porta-removida-v28.dvxl");
        std::fs::write(&down,&bytes).unwrap();
        w.set_block_quiet(lower,BlockId(0));
        w.set_block_quiet(upper,BlockId(0));
        // Usa a cópia reaberta, para checar recuperação real do v28 e seu CRC.
        let plain=load_game(&base).unwrap().world;
        save_game(&plain,&p,&f,&down).unwrap();
        assert_eq!(std::fs::read(format!("{}.v29.bak",down.display())).unwrap(),bytes);
        assert_eq!(std::fs::read(&down).unwrap(),original);
        println!("v29 reabre os dois estados, preserva FAL1; gera backup v28 e, ao remover, recupera bytes exatos e backup v29.");
    } else {
        let before=std::fs::read(&path).unwrap();
        assert!(matches!(load_game(&path),Err(SaveError::UnsupportedVersion(29))));
        assert!(matches!(save_game(&w,&p,&f,&path),Err(SaveError::UnsupportedVersion(29))));
        assert_eq!(std::fs::read(&path).unwrap(),before);
        assert_eq!(load_game(&out.join("porta-removida-v28.dvxl")).unwrap().versao,28);
        println!("v28 real nega ler e sobrescrever v29 sem alterar arquivo; aceita v28 restaurado.");
    }
}
