use jogo_voxel::{crafting::{recipes,CraftingGrid},item::{ItemRegistry,ItemStack,ItemName,ITEM_ARMADILLO_SCUTE,ITEM_WOLF_ARMOR},
    math::Vec3,save::{game_to_bytes,game_from_bytes,save_version_of},world::World,wolf::WolfRecord};
use std::collections::HashMap;
#[test]
fn armor_recipe_and_persistence(){
    let items=ItemRegistry::new();
    for indices in [[0,3,4,5,6,8],[2,3,4,5,6,8]]{
        let mut grid=CraftingGrid::new(3,3);
        for i in indices{grid.cells[i]=Some(ItemStack::new(&items,ITEM_ARMADILLO_SCUTE,1));}
        let armor=grid.craft_once(&recipes(),&items).unwrap();
        assert_eq!(armor.item,ITEM_WOLF_ARMOR);assert_eq!(armor.count,1);assert_eq!(armor.durability,Some(64));
        assert!(grid.cells.iter().all(Option::is_none));
    }
    let mut w=World::new(117);
    let prior=WolfRecord{id:121,rng:9,pos:Vec3::new(8.5,150.,8.5),yaw:0.,health:40.,anger:0.,tamed:true,sitting:true,collar:jogo_voxel::dye_palette::DyeColor::Red,variant:jogo_voxel::wolf_variant::WolfVariant::Pale,armor:None};
    assert!(w.set_wolf_records(&[prior]));let old=game_to_bytes(&w,None,&HashMap::new());
    assert_eq!(save_version_of(&old),Some(76));
    let mut stack=ItemStack::new(&items,ITEM_WOLF_ARMOR,1);stack.durability=Some(39);stack.name=ItemName::new("Guardião");
    let equipped=WolfRecord{armor:Some(stack),..prior};assert!(w.set_wolf_records(&[equipped]));
    let new=game_to_bytes(&w,None,&HashMap::new());
    assert_eq!(save_version_of(&new),Some(88));let mut loaded=game_from_bytes(&new).unwrap();
    assert_eq!(loaded.world.wolf_records(),&[equipped]);
    assert!(loaded.world.set_wolf_records(&[prior]));
    assert_eq!(game_to_bytes(&loaded.world,None,&HashMap::new()),old);
    let tatu=jogo_voxel::armadillo::ArmadilloRecord{id:123,rng:123,pos:prior.pos,yaw:0.,health:12.,roll_left:2.5,juvenile_ticks:0,cooldown_ticks:0};
    assert!(w.set_armadillo_records(&[tatu]));
    let mixed=game_from_bytes(&game_to_bytes(&w,None,&HashMap::new())).unwrap();
    assert_eq!(mixed.versao,88);assert_eq!(mixed.world.wolf_records(),&[equipped]);
    assert_eq!(mixed.world.armadillo_records(),&[tatu]);
    assert!(!w.set_wolf_records(&[WolfRecord{tamed:false,sitting:false,health:8.,..equipped}]));
    assert!(!w.set_wolf_records(&[WolfRecord{armor:Some(ItemStack{durability:Some(65),..stack}),..prior}]));
    assert!(!w.set_wolf_records(&[WolfRecord{armor:Some(ItemStack{count:2,..stack}),..prior}]));
    assert!(!w.set_wolf_records(&[WolfRecord{armor:Some(ItemStack{fish_bucket_health:jogo_voxel::cod::BucketFishHealth::new(2),..stack}),..prior}]));
    println!("WOLF_ARMOR_CODEC_OK v88=1 v76_exact=1 mirrored_recipes=2 cost_each=6 invalid=4");
}
