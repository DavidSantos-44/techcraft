//! Factual Java 1.21.1 item registry references only, audited server
//! initializer and creative order in run 52037582437. No sprites or source
//! implementation copied; unsupported rows are not registered as items.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct SourceEgg {pub key:&'static str,pub tint:[u32;2],pub creative:Option<u8>}
pub(crate) const SOURCE_EGGS:[SourceEgg;80]=[
    SourceEgg{key:"allay_spawn_egg",tint:[56063,44543],creative:Some(0)},
    SourceEgg{key:"armadillo_spawn_egg",tint:[11366765,8538184],creative:Some(1)},
    SourceEgg{key:"axolotl_spawn_egg",tint:[16499171,10890612],creative:Some(2)},
    SourceEgg{key:"bat_spawn_egg",tint:[4996656,986895],creative:Some(3)},
    SourceEgg{key:"bee_spawn_egg",tint:[15582019,4400155],creative:Some(4)},
    SourceEgg{key:"blaze_spawn_egg",tint:[16167425,16775294],creative:Some(5)},
    SourceEgg{key:"bogged_spawn_egg",tint:[9084018,3231003],creative:Some(6)},
    SourceEgg{key:"breeze_spawn_egg",tint:[11506911,9529055],creative:Some(7)},
    SourceEgg{key:"camel_spawn_egg",tint:[16565097,13341495],creative:Some(8)},
    SourceEgg{key:"cat_spawn_egg",tint:[15714446,9794134],creative:Some(9)},
    SourceEgg{key:"cave_spider_spawn_egg",tint:[803406,11013646],creative:Some(10)},
    SourceEgg{key:"chicken_spawn_egg",tint:[10592673,16711680],creative:Some(11)},
    SourceEgg{key:"cod_spawn_egg",tint:[12691306,15058059],creative:Some(12)},
    SourceEgg{key:"cow_spawn_egg",tint:[4470310,10592673],creative:Some(13)},
    SourceEgg{key:"creeper_spawn_egg",tint:[10592673,894731],creative:Some(14)},
    SourceEgg{key:"dolphin_spawn_egg",tint:[2243405,16382457],creative:Some(15)},
    SourceEgg{key:"donkey_spawn_egg",tint:[5457209,8811878],creative:Some(16)},
    SourceEgg{key:"drowned_spawn_egg",tint:[9433559,7969893],creative:Some(17)},
    SourceEgg{key:"elder_guardian_spawn_egg",tint:[13552826,7632531],creative:Some(18)},
    SourceEgg{key:"enderman_spawn_egg",tint:[14711290,1447446],creative:Some(19)},
    SourceEgg{key:"endermite_spawn_egg",tint:[1447446,7237230],creative:Some(20)},
    SourceEgg{key:"evoker_spawn_egg",tint:[9804699,1973274],creative:Some(21)},
    SourceEgg{key:"fox_spawn_egg",tint:[14005919,13396256],creative:Some(22)},
    SourceEgg{key:"frog_spawn_egg",tint:[13661252,16762748],creative:Some(23)},
    SourceEgg{key:"ghast_spawn_egg",tint:[16382457,12369084],creative:Some(24)},
    SourceEgg{key:"glow_squid_spawn_egg",tint:[611926,8778172],creative:Some(25)},
    SourceEgg{key:"goat_spawn_egg",tint:[10851452,5589310],creative:Some(26)},
    SourceEgg{key:"guardian_spawn_egg",tint:[5931634,15826224],creative:Some(27)},
    SourceEgg{key:"hoglin_spawn_egg",tint:[13004373,6251620],creative:Some(28)},
    SourceEgg{key:"horse_spawn_egg",tint:[12623485,15656192],creative:Some(29)},
    SourceEgg{key:"husk_spawn_egg",tint:[7958625,15125652],creative:Some(30)},
    SourceEgg{key:"iron_golem_spawn_egg",tint:[14405058,7643954],creative:Some(31)},
    SourceEgg{key:"llama_spawn_egg",tint:[12623485,10051392],creative:Some(32)},
    SourceEgg{key:"magma_cube_spawn_egg",tint:[3407872,16579584],creative:Some(33)},
    SourceEgg{key:"mooshroom_spawn_egg",tint:[10489616,12040119],creative:Some(34)},
    SourceEgg{key:"mule_spawn_egg",tint:[1769984,5321501],creative:Some(35)},
    SourceEgg{key:"ocelot_spawn_egg",tint:[15720061,5653556],creative:Some(36)},
    SourceEgg{key:"panda_spawn_egg",tint:[15198183,1776418],creative:Some(37)},
    SourceEgg{key:"parrot_spawn_egg",tint:[894731,16711680],creative:Some(38)},
    SourceEgg{key:"phantom_spawn_egg",tint:[4411786,8978176],creative:Some(39)},
    SourceEgg{key:"pig_spawn_egg",tint:[15771042,14377823],creative:Some(40)},
    SourceEgg{key:"piglin_spawn_egg",tint:[10051392,16380836],creative:Some(41)},
    SourceEgg{key:"piglin_brute_spawn_egg",tint:[5843472,16380836],creative:Some(42)},
    SourceEgg{key:"pillager_spawn_egg",tint:[5451574,9804699],creative:Some(43)},
    SourceEgg{key:"polar_bear_spawn_egg",tint:[15658718,14014157],creative:Some(44)},
    SourceEgg{key:"pufferfish_spawn_egg",tint:[16167425,3654642],creative:Some(45)},
    SourceEgg{key:"rabbit_spawn_egg",tint:[10051392,7555121],creative:Some(46)},
    SourceEgg{key:"ravager_spawn_egg",tint:[7697520,5984329],creative:Some(47)},
    SourceEgg{key:"salmon_spawn_egg",tint:[10489616,951412],creative:Some(48)},
    SourceEgg{key:"sheep_spawn_egg",tint:[15198183,16758197],creative:Some(49)},
    SourceEgg{key:"shulker_spawn_egg",tint:[9725844,5060690],creative:Some(50)},
    SourceEgg{key:"silverfish_spawn_egg",tint:[7237230,3158064],creative:Some(51)},
    SourceEgg{key:"skeleton_spawn_egg",tint:[12698049,4802889],creative:Some(52)},
    SourceEgg{key:"skeleton_horse_spawn_egg",tint:[6842447,15066584],creative:Some(53)},
    SourceEgg{key:"slime_spawn_egg",tint:[5349438,8306542],creative:Some(54)},
    SourceEgg{key:"sniffer_spawn_egg",tint:[8855049,2468720],creative:Some(55)},
    SourceEgg{key:"snow_golem_spawn_egg",tint:[14283506,8496292],creative:Some(56)},
    SourceEgg{key:"spider_spawn_egg",tint:[3419431,11013646],creative:Some(57)},
    SourceEgg{key:"squid_spawn_egg",tint:[2243405,7375001],creative:Some(58)},
    SourceEgg{key:"stray_spawn_egg",tint:[6387319,14543594],creative:Some(59)},
    SourceEgg{key:"strider_spawn_egg",tint:[10236982,5065037],creative:Some(60)},
    SourceEgg{key:"tadpole_spawn_egg",tint:[7164733,1444352],creative:Some(61)},
    SourceEgg{key:"trader_llama_spawn_egg",tint:[15377456,4547222],creative:Some(62)},
    SourceEgg{key:"tropical_fish_spawn_egg",tint:[15690005,16775663],creative:Some(63)},
    SourceEgg{key:"turtle_spawn_egg",tint:[15198183,44975],creative:Some(64)},
    SourceEgg{key:"vex_spawn_egg",tint:[8032420,15265265],creative:Some(65)},
    SourceEgg{key:"villager_spawn_egg",tint:[5651507,12422002],creative:Some(66)},
    SourceEgg{key:"vindicator_spawn_egg",tint:[9804699,2580065],creative:Some(67)},
    SourceEgg{key:"wandering_trader_spawn_egg",tint:[4547222,15377456],creative:Some(68)},
    SourceEgg{key:"warden_spawn_egg",tint:[1001033,3790560],creative:Some(69)},
    SourceEgg{key:"witch_spawn_egg",tint:[3407872,5349438],creative:Some(70)},
    SourceEgg{key:"wither_skeleton_spawn_egg",tint:[1315860,4672845],creative:Some(71)},
    SourceEgg{key:"wolf_spawn_egg",tint:[14144467,13545366],creative:Some(72)},
    SourceEgg{key:"zoglin_spawn_egg",tint:[13004373,15132390],creative:Some(73)},
    SourceEgg{key:"zombie_spawn_egg",tint:[44975,7969893],creative:Some(74)},
    SourceEgg{key:"zombie_horse_spawn_egg",tint:[3232308,9945732],creative:Some(75)},
    SourceEgg{key:"zombie_villager_spawn_egg",tint:[5651507,7969893],creative:Some(76)},
    SourceEgg{key:"zombified_piglin_spawn_egg",tint:[15373203,5009705],creative:Some(77)},
    SourceEgg{key:"ender_dragon_spawn_egg",tint:[1842204,14711290],creative:None},
    SourceEgg{key:"wither_spawn_egg",tint:[1315860,5075616],creative:None},
];
pub(crate) fn find(key:&str)->Option<SourceEgg>{let key=key.strip_prefix("item.minecraft.").unwrap_or(key);SOURCE_EGGS.iter().copied().find(|e|e.key==key)}
#[cfg(test)]
#[test]fn spawn_egg_catalog_complete_factual_reference_no_unsupported_registration(){
    use super::EGGS;
    let mut keys=std::collections::HashSet::new();
    for (i,e) in SOURCE_EGGS.iter().enumerate(){assert!(keys.insert(e.key));assert!(e.tint.iter().all(|&v|v<=0xFFFFFF));
        assert_eq!(e.creative,(i<78).then_some(i as u8));assert_eq!(find(e.key),Some(*e));}
    assert_eq!(SOURCE_EGGS[78].key,"ender_dragon_spawn_egg");assert_eq!(SOURCE_EGGS[79].key,"wither_spawn_egg");
    let mut prev=None;
    for e in EGGS{let reference=find(e.key).unwrap();assert_eq!(reference.tint,e.rgb);let i=reference.creative.unwrap();assert!(prev.is_none_or(|p|p<i));prev=Some(i);}
    let reg=crate::item::ItemRegistry::new();
    for e in SOURCE_EGGS{let enabled=EGGS.iter().any(|actual|actual.key.strip_prefix("item.minecraft.")==Some(e.key));let mapped=reg.ids().filter_map(|id|super::by_item(id)).any(|actual|actual.key.strip_prefix("item.minecraft.")==Some(e.key));assert_eq!(enabled,mapped);}
    println!("SPAWN_EGG_SOURCE_CATALOG_OK factual80=1 creative78=1 operator2=1 enabled_only={} source_tints_exact=1",EGGS.len());
}
