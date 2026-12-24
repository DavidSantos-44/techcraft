// The Java 1.21.1 Foods initialization was audited locally before this test.
// This table is a behavioral assertion, not distributed game data or assets.
use jogo_voxel::item::*;

#[test]
fn existing_food_registry_matches_1211_reference(){
    let r=ItemRegistry::new();
    let core:&[(ItemId,u8,f32,u8,Option<ItemId>)]=&[
        (ITEM_APPLE,4,2.4,64,None),(ITEM_BAKED_POTATO,5,6.,64,None),
        (ITEM_RAW_BEEF,3,1.8,64,None),(ITEM_BEETROOT,1,1.2,64,None),
        (ITEM_BEETROOT_SOUP,6,7.2,1,Some(ITEM_BOWL)),(ITEM_BREAD,5,6.,64,None),
        (ITEM_CARROT,3,3.6,64,None),(ITEM_RAW_CHICKEN,2,1.2,64,None),
        (ITEM_CHORUS_FRUIT,4,2.4,64,None),(ITEM_COD,2,0.4,64,None),
        (ITEM_COOKED_BEEF,8,12.8,64,None),(ITEM_COOKED_CHICKEN,6,7.2,64,None),
        (ITEM_COOKED_COD,5,6.,64,None),(ITEM_COOKED_MUTTON,6,9.6,64,None),
        (ITEM_COOKED_PORK,8,12.8,64,None),(ITEM_COOKED_RABBIT,5,6.,64,None),
        (ITEM_COOKED_SALMON,6,9.6,64,None),(ITEM_COOKIE,2,0.4,64,None),
        (ITEM_GOLDEN_APPLE,4,9.6,64,None),(ITEM_GOLDEN_CARROT,6,14.4,64,None),
        (ITEM_HONEY_BOTTLE,6,1.2,16,None),(ITEM_MELON_SLICE,2,1.2,64,None),
        (ITEM_MUSHROOM_STEW,6,7.2,1,Some(ITEM_BOWL)),(ITEM_RAW_MUTTON,2,1.2,64,None),
        (ITEM_POISONOUS_POTATO,2,1.2,64,None),(ITEM_RAW_PORK,3,1.8,64,None),
        (ITEM_POTATO,1,0.6,64,None),(ITEM_PUFFERFISH,1,0.2,64,None),
        (ITEM_PUMPKIN_PIE,8,4.8,64,None),(ITEM_RAW_RABBIT,3,1.8,64,None),
        (ITEM_RABBIT_STEW,10,12.,1,Some(ITEM_BOWL)),(ITEM_ROTTEN_FLESH,4,0.8,64,None),
        (ITEM_SALMON,2,0.4,64,None),(ITEM_SPIDER_EYE,2,3.2,64,None),
        (ITEM_SWEET_BERRIES,2,0.4,64,None),(ITEM_TROPICAL_FISH,1,0.2,64,None),
    ];
    let optional=[(ItemId(792),2,0.4,64,None),(ItemId(797),4,9.6,64,None)];
    let require_complete=std::env::var_os("TECHCRAFT_EXPECT_COMPLETE_FOOD_QA").is_some();
    let check=|&(id,hunger,saturation,stack,remainder):&(ItemId,u8,f32,u8,Option<ItemId>)|{
        let def=r.get(id).unwrap_or_else(||panic!("item obrigatório ausente: {id:?}"));
        let food=def.food.unwrap_or_else(||panic!("item sem alimento: {}",def.name));
        assert_eq!(food.hunger,hunger,"{}",def.name);
        assert!((food.saturation-saturation).abs()<1e-6,"{}",def.name);
        assert_eq!(def.max_stack,stack,"{}",def.name);
        assert_eq!(r.food_remainder(id),remainder,"{}",def.name);
    };
    for row in core{check(row);}
    let mut checked=core.len();
    for row in &optional{
        if r.get(row.0).is_some(){check(row);checked+=1;}
        else if require_complete {panic!("Geral integrada sem item QA {:?}",row.0);}
    }
    assert_eq!(r.crafting_remainder(ITEM_HONEY_BOTTLE),Some(ITEM_GLASS_BOTTLE));
    println!("FOOD_REFERENCE_REGISTRY_OK core={} checked={} integrated={}",core.len(),checked,usize::from(require_complete));
}
