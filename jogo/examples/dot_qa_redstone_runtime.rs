//! Real non-cfg(test) library, separate processes for QA and common mode.
//! Only synthetic disposable fixture data; no local Java assets required.
use jogo_voxel::{block::{self,BlockRegistry,BlockId,AIR,REDSTONE_BLOCK},item::{ItemRegistry,ITEM_REDSTONE_BLOCK},
    crafting,texture,texpack,world::World,math::IVec3,save};
use std::{path::PathBuf,fs};
fn main(){
    let args:Vec<_>=std::env::args_os().collect();
    assert_eq!(args.len(),4,"<on|off> <fixture> <prefix>");
    let expected=args[1]=="on";assert!(expected||args[1]=="off");
    let fixture=PathBuf::from(&args[2]);let prefix=PathBuf::from(&args[3]);
    // Registry initialization is the first authorization read.
    let blocks=BlockRegistry::new();let items=ItemRegistry::new();
    assert_eq!(block::qa_redstone_block_enabled(),expected);
    assert_eq!(items.get(ITEM_REDSTONE_BLOCK).is_some(),expected);
    assert_eq!(items.item_for_block(REDSTONE_BLOCK),expected.then_some(ITEM_REDSTONE_BLOCK));
    assert_eq!(crafting::recipes().iter().filter(|r|r.output==ITEM_REDSTONE_BLOCK).count(),usize::from(expected));
    assert_eq!(blocks.len(),if expected{947}else{941});
    for id in 941..=945{assert_eq!(blocks.get(BlockId(id)),blocks.get(AIR));}
    assert_eq!(jogo_voxel::redstone::is_source_on(REDSTONE_BLOCK),expected);
    assert_eq!(texpack::tile_for_texture_path("block/redstone_block"),expected.then_some(texture::TILE_REDSTONE_BLOCK));
    let atlas=texture::generate_atlas();let stride=(texture::TILE_SIZE*texture::TILE_SIZE*4)as usize;
    let prior=texture::ATLAS_LAYERS as usize*stride;
    assert_eq!(texture::atlas_layers(),texture::ATLAS_LAYERS+u32::from(expected));
    assert_eq!(atlas.len(),prior+usize::from(expected)*stride);
    fs::write(&prefix,&atlas[..prior]).unwrap();
    let p=IVec3::new(8,150,8);
    if expected{
        let mut w=World::new(28315);w.set_block(p,REDSTONE_BLOCK);
        let bytes=save::world_to_bytes(&w);
        assert_eq!(save::save_version_of(&bytes),Some(111));
        assert_eq!(save::game_from_bytes(&bytes).unwrap().world.get_block(p),REDSTONE_BLOCK);
        fs::write(&fixture,&bytes).unwrap();
    }else{
        let bytes=fs::read(&fixture).unwrap();
        assert!(matches!(save::game_from_bytes(&bytes),Err(save::SaveError::UnsupportedVersion(111))));
        assert_eq!(blocks.get(REDSTONE_BLOCK),blocks.get(AIR));
    }
    // OnceLock fixes authorization even if the process environment changes.
    std::env::set_var("TECHCRAFT_QA_REDSTONE_BLOCK",if expected{"0"}else{"1"});
    assert_eq!(block::qa_redstone_block_enabled(),expected);
    println!("REDSTONE_RUNTIME_OK on={} blocks={} item={} recipe={} layers={} prefix_crc={:08x} v111={} immutable=1",
        u8::from(expected),blocks.len(),u8::from(items.get(ITEM_REDSTONE_BLOCK).is_some()),
        u8::from(expected),texture::atlas_layers(),texpack::crc32(&atlas[..prior]),if expected{"accepted"}else{"refused"});
}
