//! Prova de compatibilidade em pasta de fixtures nova, não em saves de usuário.
use std::{collections::HashMap, path::Path};
use jogo_voxel::{
    block::{BlockId,STONE}, furnace::FurnaceState,
    item::{ItemId,ItemRegistry,ItemStack,ITEM_COAL,ITEM_RAW_BEEF},
    math::{IVec3,Vec3}, save::{load_game,save_game,save_version_of,PlayerSave,SaveError},
    survival::SurvivalState, world::World,
};
fn main() {
    let args:Vec<_>=std::env::args().collect();
    let dir=Path::new(&args[1]);
    match args[2].as_str() {
        "gera"=>{
            let mut w=World::new(7);
            let at=IVec3::new(8,100,8);
            w.set_block_quiet(at,STONE);
            let p=Vec3::new(8.5,101.,8.5);
            let mut player=PlayerSave::new(p,0.,0.,p,SurvivalState::new());
            let items=ItemRegistry::new();
            let item=ItemId(646);
            let block=BlockId(490);
            assert!(items.get(item).is_some());
            player.survival.inventory.slots[0]=Some(ItemStack::new(&items,item,1));
            let item_file=dir.join("item-v27.dvxl");
            save_game(&w,&player,&HashMap::new(),&item_file).unwrap();
            player.survival.inventory.slots[0]=None;
            w.set_block_quiet(at,block);
            let state=FurnaceState {
                input:Some(ItemStack::new(&items,ITEM_RAW_BEEF,2)),
                fuel:Some(ItemStack::new(&items,ITEM_COAL,1)),
                ..FurnaceState::new()
            };
            let block_file=dir.join("bloco-v27.dvxl");
            save_game(&w,&player,&HashMap::from([(at,state)]),&block_file).unwrap();
            for file in [item_file,block_file] {
                assert_eq!(save_version_of(&std::fs::read(&file).unwrap()),Some(27));
                assert!(load_game(&file).is_ok());
            }
            println!("Novo leitor reabre item sem bloco e bloco com FUR, ambos v27.");
        }
        "anterior" => {
            let items=ItemRegistry::new();
            let w=World::new(7);
            assert!(items.get(ItemId(646)).is_none());
            assert!(!w.registry.get(BlockId(490)).solid);
            let p=Vec3::new(8.5,101.,8.5);
            let player=PlayerSave::new(p,0.,0.,p,SurvivalState::new());
            for name in ["item-v27.dvxl","bloco-v27.dvxl"] {
                let dst=dir.join(name);
                assert_eq!(dst.parent(),Some(dir));
                let bytes=std::fs::read(&dst).unwrap();
                assert_eq!(save_version_of(&bytes),Some(27));
                assert!(matches!(load_game(&dst),Err(SaveError::UnsupportedVersion(27))));
                assert!(matches!(save_game(&w,&player,&HashMap::new(),&dst),Err(SaveError::UnsupportedVersion(27))));
                assert_eq!(std::fs::read(&dst).unwrap(),bytes);
            }
            println!("Anterior recusa leitura e sobrescrita do item e do bloco v27; bytes idênticos.");
        }
        _=>panic!("use gera ou anterior em diretório sintético"),
    }
}
