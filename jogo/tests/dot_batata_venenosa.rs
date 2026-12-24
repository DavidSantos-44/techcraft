use jogo_voxel::{block::{crop_block,POTATO_0,POTATO_LAST,FARMLAND},item::{ItemRegistry,ITEM_POISONOUS_POTATO,ITEM_POTATO},
    math::IVec3,world::World,survival::block_drops_with,vanilla_data::load_from_path,vanilla_loot::{block_state_props,block_vanilla_id}};
#[test]
fn local_potato_loot_extra_only_mature_fallback_unchanged(){
    let r=ItemRegistry::new();let mut world=World::new(7);
    let dir=std::env::temp_dir().join(format!("techcraft-potato-loot-{}",std::process::id()));
    let path=dir.join("data/minecraft/loot_table/blocks/potatoes.json");std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    // Synthetic fixture deliberately contains ONE regular drop so we test the
    // local loader/extra-pool conditions, not copy the game's entire loot table.
    std::fs::write(&path,r#"{"type":"minecraft:block","pools":[
        {"rolls":1,"entries":[{"type":"minecraft:item","name":"minecraft:potato"}]},
        {"rolls":1,"conditions":[{"condition":"minecraft:block_state_property","block":"minecraft:potatoes","properties":{"age":"7"}}],
         "entries":[{"type":"minecraft:item","name":"minecraft:poisonous_potato","conditions":[{"condition":"minecraft:random_chance","chance":0.02}]}]}
        ]}"#).unwrap();
    let data=load_from_path(&dir).unwrap();assert!(data.block_loot(POTATO_LAST).is_some());
    let mut poison=0;
    for stage in 0..4{
        let b=crop_block(POTATO_0,stage);assert_eq!(block_vanilla_id(b),Some("potatoes"));
        assert_eq!(block_state_props(b),vec![("age",if stage==3{"7"}else{"0"})]);
        for x in 0..4096{
            let p=IVec3::new(x,81,-8);
            let loot=block_drops_with(Some(&data),b,world.registry.get(b),p,None,&r,None,true);
            assert_eq!(loot.iter().filter(|s|s.item==ITEM_POTATO).map(|s|s.count as u32).sum::<u32>(),1);
            let n=loot.iter().filter(|s|s.item==ITEM_POISONOUS_POTATO).map(|s|s.count as u32).sum::<u32>();
            if stage==3{assert!(n<=1);poison+=n;}else{assert_eq!(n,0);}
            let fallback=block_drops_with(None,b,world.registry.get(b),p,None,&r,None,true);
            assert!(fallback.iter().all(|s|s.item==ITEM_POTATO));let count=fallback[0].count;
            assert!((1..=4).contains(&count));if stage<3{assert_eq!(count,1);}
        }
    }
    assert!((40..130).contains(&poison),"poisonous drops {poison}/4096");
    world.set_block_quiet(IVec3::new(8,80,8),FARMLAND);
    assert!(!jogo_voxel::farming::plant_crop(&mut world,IVec3::new(8,81,8),ITEM_POISONOUS_POTATO));
    std::fs::remove_dir_all(dir).unwrap();
    println!("POISONOUS_POTATO_LOOT_OK stages=4 mature_only=1 local_table=1 chance=2 own_rng_samples=4096 fallback_unchanged=1 cannot_plant=1 observed={poison}");
}
