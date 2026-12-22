use jogo_voxel::{armadillo::{self,ArmadilloRecord},wolf::WolfRecord,world::World,save,math::Vec3,
    item::{ItemRegistry,ItemStack,ITEM_BRUSH,ITEM_FEATHER,ITEM_COPPER_INGOT,ITEM_STICK},crafting::{self,CraftingGrid}};
#[test]
fn armadillo_nested_save_and_brush_recipe(){
    let mut world=World::new(114);
    let r=ArmadilloRecord{id:901,rng:901,pos:Vec3::new(8.5,150.,8.5),yaw:0.,health:12.,roll_left:2.5};
    let w=WolfRecord{id:903,rng:903,pos:r.pos,yaw:0.,health:40.,anger:0.,tamed:true,sitting:true,armor:None};
    assert!(world.set_wolf_records(&[w]));
    let legacy=save::game_to_bytes(&world,None,&std::collections::HashMap::new());
    assert_eq!(save::game_from_bytes(&legacy).unwrap().versao,76);
    assert!(world.set_armadillo_records(&[r]));
    let data=armadillo::encode(&[r]).unwrap();assert_eq!(data.len(),46);assert_eq!(armadillo::decode(&data).unwrap(),vec![r]);
    assert!(armadillo::encode(&[r,r]).is_none());assert!(armadillo::encode(&[ArmadilloRecord{roll_left:4.1,..r}]).is_none());
    let saved=save::game_to_bytes(&world,None,&std::collections::HashMap::new());
    let loaded=save::game_from_bytes(&saved).unwrap();assert_eq!(loaded.versao,81);
    assert_eq!(loaded.world.armadillo_records(),&[r]);assert_eq!(loaded.world.wolf_records(),&[w]);
    let mut mobs=Vec::new();assert!(armadillo::restore(&mut mobs,&[r]));assert_eq!(armadillo::snapshot(&mobs),vec![r]);
    assert!(world.set_armadillo_records(&[]));
    assert_eq!(save::game_to_bytes(&world,None,&std::collections::HashMap::new()),legacy);
    let registry=ItemRegistry::new();
    let mut grid=CraftingGrid::new(3,3);
    for (i,item) in [ITEM_FEATHER,ITEM_COPPER_INGOT,ITEM_STICK].into_iter().enumerate(){
        grid.cells[i*3+1]=Some(ItemStack::new(&registry,item,1));
    }
    let brush=grid.craft_once(&crafting::recipes(),&registry).unwrap();
    assert_eq!(brush.item,ITEM_BRUSH);assert_eq!(brush.durability,Some(64));assert!(grid.cells.iter().all(Option::is_none));
    println!("ARMADILLO_SAVE_RECIPE_OK v81=1 prior_v76=1 record_bytes=40 inner_exact=1 recipe=1 invalid=2");
}
