use jogo_voxel::{item::{ItemRegistry,ItemStack,ITEM_CARROT,ITEM_FISHING_ROD,ITEM_CARROT_ON_A_STICK},
    math::Vec3,mobs::MobKind,dye_palette::DyeColor,farm_save::FarmRecord,world::World,
    crafting::{CraftingGrid,recipes},save};
#[test]
fn pig_saddle_archive_keeps_legacy_and_colored_farm(){
    let r=ItemRegistry::new();
    assert_eq!(ITEM_CARROT_ON_A_STICK.0,770);
    let mut grid=CraftingGrid::new(2,2);
    grid.cells[0]=Some(ItemStack::new(&r,ITEM_FISHING_ROD,1));
    grid.cells[3]=Some(ItemStack::new(&r,ITEM_CARROT,1));
    assert_eq!(grid.craft_once(&recipes(),&r).unwrap(),ItemStack::new(&r,ITEM_CARROT_ON_A_STICK,1));
    let mut world=World::new(103);
    let pig=FarmRecord{id:507,kind:MobKind::Pig,pos:Vec3::new(8.5,150.,8.5),yaw:0.,health:10.,
        juvenile_ticks:0,cooldown_ticks:0,sheared:false,wool_color:DyeColor::White,egg_seconds_left:None, extra:None,};
    let sheep=FarmRecord{id:509,kind:MobKind::Sheep,health:8.,wool_color:DyeColor::Blue,..pig};
    world.set_farm_records(&[pig,sheep]).unwrap();
    let legacy=save::game_to_bytes(&world,None,&std::collections::HashMap::new());
    let reopened=save::game_from_bytes(&legacy).unwrap();assert_eq!(reopened.versao,58);
    assert!(reopened.world.pig_saddle_ids().is_empty());assert_eq!(reopened.world.farm_records(),vec![pig,sheep]);
    assert!(!world.set_pig_saddle_ids(&[509]));assert!(!world.set_pig_saddle_ids(&[507,507]));
    assert!(world.set_pig_saddle_ids(&[507]));
    let bytes=save::game_to_bytes(&world,None,&std::collections::HashMap::new());
    let reopened=save::game_from_bytes(&bytes).unwrap();
    assert_eq!(reopened.versao,73);assert_eq!(reopened.world.pig_saddle_ids(),&[507]);
    assert_eq!(reopened.world.farm_records(),vec![pig,sheep]);
    assert!(world.set_pig_saddle_ids(&[]));
    assert_eq!(save::game_to_bytes(&world,None,&std::collections::HashMap::new()),legacy);
    println!("PIG_SADDLE_SAVE_OK v73=1 mixed_v58=1 legacy_bytes=1 invalid_ids=2 craft=1");
}
