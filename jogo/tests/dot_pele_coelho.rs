//! Own synthetic fixture proving the installed-data importer; no copied Java resources.
use jogo_voxel::{dye_palette::DyeColor,farm_save,crafting::{recipes,CraftingGrid},
    item::{ItemRegistry,ItemStack,ITEM_RABBIT_HIDE,ITEM_LEATHER,ITEM_RAW_RABBIT,ITEM_COOKED_RABBIT,ITEM_RABBIT_FOOT},
    math::Vec3,mobs::{Mob,MobKind},vanilla_data::load_from_path,vanilla_loot::LootContext};
#[test]
fn hide_legacy_registry_recipe_runtime_loot_contexts() {
    let r=ItemRegistry::new();
    assert_eq!(ITEM_RABBIT_HIDE.0,768);assert_eq!(r.max_stack(ITEM_RABBIT_HIDE),64);
    assert_eq!(r.ids().filter(|id|*id==ITEM_RABBIT_HIDE).count(),1);
    let mut grid=CraftingGrid::new(2,2);
    for slot in &mut grid.cells{*slot=Some(ItemStack::new(&r,ITEM_RABBIT_HIDE,1));}
    let product=grid.craft_once(&recipes(),&r).unwrap();
    assert_eq!(product,ItemStack::new(&r,ITEM_LEATHER,1));
    assert!(grid.cells.iter().all(Option::is_none));
    let dir=std::env::temp_dir().join(format!("techcraft-hide-loot-{}",std::process::id()));
    let path=dir.join("data/minecraft/loot_table/entities/rabbit.json");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    // Generic project-authored table exercising the relevant functions, not Mojang's JSON.
    std::fs::write(path,r#"{"type":"minecraft:entity","pools":[
        {"rolls":1,"entries":[{"type":"minecraft:item","name":"minecraft:rabbit_hide","functions":[
            {"function":"minecraft:set_count","count":{"type":"minecraft:uniform","min":0,"max":1}},
            {"function":"minecraft:enchanted_count_increase","enchantment":"minecraft:looting","count":1}]}]},
        {"rolls":1,"entries":[{"type":"minecraft:item","name":"minecraft:rabbit","functions":[
            {"function":"minecraft:furnace_smelt","conditions":[{"condition":"minecraft:entity_properties",
            "entity":"this","predicate":{"flags":{"is_on_fire":true}}}]}]}]},
        {"rolls":1,"conditions":[{"condition":"minecraft:killed_by_player"}],"entries":[
            {"type":"minecraft:item","name":"minecraft:rabbit_foot"}]}
    ]}"#).unwrap();
    let data=load_from_path(&dir).unwrap();
    let table=data.mob_loot(MobKind::Rabbit).expect("resolver must map all three item ids");
    let units=|drops:&[ItemStack],id|drops.iter().filter(|s|s.item==id).map(|s|u32::from(s.count)).sum::<u32>();
    let mut seen=[false;2];
    for seed in 1..128{
        let mut ctx=LootContext::new(seed);ctx.has_entity=true;
        let cold=data.roll_loot(table,&ctx,&r);
        let base=units(&cold,ITEM_RABBIT_HIDE);assert!(base<=1);seen[base as usize]=true;
        assert_eq!(units(&cold,ITEM_RAW_RABBIT),1);
        assert_eq!(units(&cold,ITEM_RABBIT_FOOT),0);
        ctx.on_fire=true;ctx.killed_by_player=true;
        let hot=data.roll_loot(table,&ctx,&r);
        assert_eq!(units(&hot,ITEM_RABBIT_HIDE),base);
        assert_eq!(units(&hot,ITEM_COOKED_RABBIT),1);
        assert_eq!(units(&hot,ITEM_RABBIT_FOOT),1);
        ctx.looting=3;
        let bonus=data.roll_loot(table,&ctx,&r);
        assert_eq!(units(&bonus,ITEM_RABBIT_HIDE),base+3);
        let mut babies=Vec::new();
        farm_save::restore(&mut babies,&[farm_save::FarmRecord{id:seed,kind:MobKind::Rabbit,pos:Vec3::new(8.5,150.,8.5),yaw:0.,health:3.,juvenile_ticks:24000,cooldown_ticks:0,sheared:false,wool_color:DyeColor::White,egg_seconds_left:None, extra:None,}],0);
        let mut baby=babies.remove(0);
        assert_eq!(baby.death_loot_with(Some(&data),&r,true),(vec![],0));
        let mut adult=Mob::new(MobKind::Rabbit,Vec3::new(8.5,150.,8.5),seed);
        adult.burn_timer=0.5;
        let (drop,_)=adult.death_loot_with(Some(&data),&r,false);
        assert_eq!(units(&drop,ITEM_COOKED_RABBIT),1);
        assert!(units(&drop,ITEM_RABBIT_HIDE)<=1);
        assert_eq!(units(&drop,ITEM_RABBIT_FOOT),0);
    }
    assert_eq!(seen,[true,true]);
    let mut survival=jogo_voxel::survival::SurvivalState::new();
    survival.inventory.slots[0]=Some(ItemStack::new(&r,ITEM_RABBIT_HIDE,12));
    let p=jogo_voxel::save::PlayerSave::new(Vec3::new(8.5,150.,8.5),0.,0.,Vec3::new(8.5,150.,8.5),survival);
    let bytes=jogo_voxel::save::game_to_bytes(&jogo_voxel::world::World::new(9),Some(&p),&std::collections::HashMap::new());
    let reloaded=jogo_voxel::save::game_from_bytes(&bytes).unwrap();
    assert_eq!(reloaded.player.unwrap().survival.inventory.count_item(ITEM_RABBIT_HIDE),12);
    std::fs::remove_dir_all(dir).unwrap();
    println!("RABBIT_HIDE_DATA_OK cases=127 loot_contexts=3 baby_zero=127 craft=1 reopened=1");
}
