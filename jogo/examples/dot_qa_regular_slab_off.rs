//! Non-test process must preserve legacy registry/recipe/bytes and reject
//! V115 even if compiled with the QA feature.
use jogo_voxel::{block::{BlockRegistry,AIR,STONE_SLAB_BOTTOM},item::{ItemRegistry,ITEM_STONE,ITEM_STONE_SLAB},regular_stone_slab::{ITEM,BOTTOM,enabled},
    crafting::{recipes,find_recipe},save::{game_from_bytes,game_to_bytes,SaveError}};
fn main(){
    let root=std::path::PathBuf::from(std::env::args_os().nth(1).expect("disposable root"));
    let read=|n|std::fs::read(root.join(n)).unwrap();
    assert!(!enabled());let reg=BlockRegistry::new();let items=ItemRegistry::new();
    assert_eq!(reg.len(),941);assert_eq!(reg.get(BOTTOM),reg.get(AIR));assert!(items.get(ITEM).is_none());
    assert_eq!(items.pick_item_for_block(STONE_SLAB_BOTTOM),Some(ITEM_STONE_SLAB));
    assert_eq!(find_recipe(&recipes(),&[Some(ITEM_STONE);3],3,1).unwrap().output,ITEM_STONE_SLAB);
    let legacy=read("legacy.dvxl");let mixed=read("mixed.dvxl");let si=read("item-stripped.dvxl");let sb=read("block-stripped.dvxl");
    let g=game_from_bytes(&legacy).unwrap();assert_eq!(game_to_bytes(&g.world,g.player.as_ref(),&std::collections::HashMap::new()),legacy);
    assert!(matches!(game_from_bytes(&mixed),Err(SaveError::UnsupportedVersion(115))));
    assert!(game_from_bytes(&si).is_err());assert!(game_from_bytes(&sb).is_err());
    assert_eq!(read("legacy.dvxl"),legacy);assert_eq!(read("mixed.dvxl"),mixed);assert_eq!(read("item-stripped.dvxl"),si);assert_eq!(read("block-stripped.dvxl"),sb);
    println!("REGULAR_SLAB_OFF_OK feature={} registry=941 item_absent=1 legacy_recipe=1 exact=1 refused=3 source_unchanged=4",u8::from(cfg!(feature="qa-regular-stone-slab")));
}
