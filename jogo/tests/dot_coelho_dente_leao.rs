//! Existing rabbit food routing, timer and FAR compatibility.
use jogo_voxel::{
    breeding::{self,AnimalAge},
    dye_palette::DANDELION_ITEM,
    item::{ITEM_CARROT,ITEM_GOLDEN_CARROT,ITEM_FLOWER,ITEM_WHEAT},
    math::Vec3,mobs::{Mob,MobKind},farm_save,
};
#[test]
fn rabbit_food_growth_boundaries_and_other_species_unchanged() {
    for food in [DANDELION_ITEM,ITEM_CARROT,ITEM_GOLDEN_CARROT] {
        assert!(breeding::accepts_food(MobKind::Rabbit,food));
        assert!(breeding::is_livestock_food(food));
        let mut rabbit=Mob::new(MobKind::Rabbit,Vec3::new(8.5,150.,8.5),17);
        assert!(breeding::feed(&mut rabbit,food,100));
        assert!(!breeding::feed(&mut rabbit,food,100));
        for (remaining,reduced) in [(24000,2400),(21600,2160),(219,20),(199,0)] {
            rabbit.breeding=AnimalAge::Juvenile{until:100+remaining};
            assert!(breeding::feed(&mut rabbit,food,100));
            assert_eq!(rabbit.breeding,AnimalAge::Juvenile{until:100+remaining-reduced});
            let records=farm_save::snapshot(&[rabbit],100);
            assert_eq!(records[0].juvenile_ticks,u16::try_from(remaining-reduced).unwrap());
            let mut restored=Vec::new();
            farm_save::restore(&mut restored,&records,0);
            assert_eq!(restored[0].breeding,AnimalAge::Juvenile{until:remaining-reduced});
        }
    }
    assert!(!breeding::accepts_food(MobKind::Rabbit,ITEM_FLOWER));
    assert!(!breeding::accepts_food(MobKind::Sheep,DANDELION_ITEM));
    let mut sheep=Mob::new(MobKind::Sheep,Vec3::new(8.5,150.,8.5),19);
    sheep.breeding=AnimalAge::Juvenile{until:24000};
    assert!(!breeding::feed(&mut sheep,ITEM_WHEAT,0));
    println!("RABBIT_FOOD_TIMER_OK foods=3 boundaries=4 other_species_unchanged=1 restore=12");
}
