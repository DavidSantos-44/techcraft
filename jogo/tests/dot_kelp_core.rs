use jogo_voxel::item::{ItemRegistry,ITEM_KELP,ITEM_DRIED_KELP,ITEM_DRIED_KELP_BLOCK};

#[cfg(not(all(feature="experimental-kelp-core",not(feature="render"))))]
#[test]
fn kelp_normal_unchanged(){
    let r=ItemRegistry::new();
    for id in [ITEM_KELP,ITEM_DRIED_KELP,ITEM_DRIED_KELP_BLOCK]{assert!(r.get(id).is_none());}
    assert!(!jogo_voxel::crafting::recipes().iter().any(|x|[ITEM_KELP,ITEM_DRIED_KELP,ITEM_DRIED_KELP_BLOCK].contains(&x.output)));
    assert_eq!(jogo_voxel::furnace::furnace_fuel_burn_secs(ITEM_DRIED_KELP_BLOCK),0.);
    println!("KELP_NORMAL_DISABLED_OK items=3 recipes=0 fuel=0");
}

#[cfg(all(feature="experimental-kelp-core",not(feature="render")))]
#[test]
fn kelp_core_processing_and_bounded_growth(){
    use jogo_voxel::{kelp_core::*,item::ItemStack,block::{BlockId,CAMPFIRE_LIT},eating::EatingUse,
        crafting::{self,CraftingGrid},furnace::{FurnaceKind,FurnaceState,furnace_fuel_burn_secs,fuel_burn_secs},
        survival::{SurvivalState,GameMode},campfire::Campfires,world::World,math::IVec3};
    let r=ItemRegistry::new();
    for id in [ITEM_KELP,ITEM_DRIED_KELP,ITEM_DRIED_KELP_BLOCK]{
        let def=r.get(id).unwrap();assert_eq!(def.max_stack,64);assert!(def.places.is_none());
    }
    assert!(r.get(ITEM_KELP).unwrap().food.is_none());
    // The stage reserves, but does not register, the 28 BlockIds.
    let blocks=jogo_voxel::block::BlockRegistry::new();
    assert!(blocks.len()<=947);assert_eq!(blocks.get(BlockId(947)).name,blocks.get(BlockId(0)).name);assert_eq!(blocks.get(BlockId(974)).name,blocks.get(BlockId(0)).name);
    for age in 0..=25{
        let state=State::Head(age);
        assert_eq!(State::decode(state.id().unwrap()),Some(state));
        assert_eq!(placement_age(age),if age==25{None}else{Some(state)});
        for water in [WaterTarget::Source,WaterTarget::Falling,WaterTarget::Horizontal]{
            let grow=random_growth(state,water,0.13999);
            if age==25{assert!(grow.is_none());}else{
                assert_eq!(grow,Some(Growth{previous:State::Body,next:State::Head(age+1),source_water:true}));
            }
            assert!(random_growth(state,water,0.14).is_none());
        }
        for water in [WaterTarget::Dry,WaterTarget::Unknown]{
            assert!(random_growth(state,water,0.0).is_none());
        }
    }
    assert_eq!(State::decode(State::Body.id().unwrap()),Some(State::Body));
    assert_eq!(State::decode(BlockId(974)),None);assert!(State::Head(26).id().is_none());
    assert!(random_growth(State::Body,WaterTarget::Source,0.).is_none());
    assert!(random_growth(State::Head(0),WaterTarget::Source,f64::NAN).is_none());
    let mut parts=vec![State::Body;25];parts.push(State::Head(25));
    for i in 0..26{assert_eq!(drops_above(&parts,i),Some(26-i));}
    assert_eq!(drops_above(&parts,26),None);
    assert_eq!(COMPOST_KELP_CHANCE,0.30);
    // Fixture only: intentionally distinctive XP values, not claims about Java originals.
    let root=std::env::temp_dir().join(format!("tc-kelp-core-{}",std::process::id()));
    std::fs::create_dir(&root).unwrap();let data=root.join("data/minecraft/recipe");std::fs::create_dir_all(&data).unwrap();
    for (name,kind,ticks,xp) in [("furnace","smelting",200,0.25),("smoker","smoking",100,0.5),("campfire","campfire_cooking",600,0.75)]{
        let content=format!(r#"{{"type":"minecraft:{kind}","ingredient":{{"item":"minecraft:kelp"}},"result":{{"id":"minecraft:dried_kelp"}},"cookingtime":{ticks},"experience":{xp}}}"#);
        std::fs::write(data.join(format!("{name}.json")),content).unwrap();
    }
    std::env::set_var("DADOS_MINECRAFT",&root);
    let local=jogo_voxel::vanilla_data::global().expect("fixture");
    assert_eq!(local.smelt_recipe(ITEM_KELP).unwrap().xp,0.25);
    assert_eq!(local.kelp_smoking.unwrap().xp,0.5);
    assert_eq!(local.campfire_recipe(ITEM_KELP).unwrap().ticks,600);
    let bad=root.join("invalid/data/minecraft/recipe");std::fs::create_dir_all(&bad).unwrap();
    std::fs::write(bad.join("no_xp.json"),br#"{"type":"minecraft:smelting","ingredient":{"item":"minecraft:kelp"},"result":{"id":"minecraft:dried_kelp"},"cookingtime":200}"#).unwrap();
    std::fs::write(bad.join("wrong_time.json"),br#"{"type":"minecraft:smoking","ingredient":{"item":"minecraft:kelp"},"result":{"id":"minecraft:dried_kelp"},"experience":0.1,"cookingtime":200}"#).unwrap();
    std::fs::write(bad.join("wrong_count.json"),br#"{"type":"minecraft:campfire_cooking","ingredient":{"item":"minecraft:kelp"},"result":{"id":"minecraft:dried_kelp","count":0},"experience":0.1,"cookingtime":600}"#).unwrap();
    // Add an unrelated valid recipe so the source loads despite the three rejections.
    std::fs::write(bad.join("control.json"),br#"{"type":"minecraft:smelting","ingredient":{"item":"minecraft:raw_iron"},"result":{"id":"minecraft:iron_ingot"},"experience":0.7,"cookingtime":200}"#).unwrap();
    let bad_data=jogo_voxel::vanilla_data::load_from_path(&root.join("invalid")).expect("controle local convertido");
    assert!(bad_data.smelt_recipe(jogo_voxel::item::ITEM_RAW_IRON).is_some());
    assert!(bad_data.smelt_recipe(ITEM_KELP).is_none());assert!(bad_data.kelp_smoking.is_none());
    assert!(bad_data.campfire_recipe(ITEM_KELP).is_none());
    assert!(!valid_cooking(Machine::Furnace,ITEM_KELP,ITEM_DRIED_KELP,1,200.,None));
    assert!(!valid_cooking(Machine::Smoker,ITEM_KELP,ITEM_DRIED_KELP,1,200.,Some(0.1)));
    assert!(!valid_cooking(Machine::Campfire,ITEM_KELP,ITEM_DRIED_KELP,0,600.,Some(0.1)));
    assert!(jogo_voxel::furnace::own_smelt_recipe(ITEM_KELP).is_none());
    assert_eq!(furnace_fuel_burn_secs(ITEM_DRIED_KELP_BLOCK),200.);
    assert_eq!(fuel_burn_secs(ITEM_DRIED_KELP_BLOCK),0.);
    assert_eq!(furnace_fuel_burn_secs(ITEM_KELP),0.);
    for kind in [FurnaceKind::Furnace,FurnaceKind::Smoker]{
        let seconds=if kind==FurnaceKind::Furnace{200.}else{100.};
        let mut f=FurnaceState{input:Some(ItemStack::new(&r,ITEM_KELP,21)),fuel:Some(ItemStack::new(&r,ITEM_DRIED_KELP_BLOCK,1)),..Default::default()};
        assert_eq!(f.tick_for(kind,seconds,&r),20);
        assert_eq!(f.input.unwrap().count,1);assert_eq!(f.output.unwrap(),ItemStack::new(&r,ITEM_DRIED_KELP,20));assert!(f.fuel.is_none());
        assert_eq!(f.xp_pending,if kind==FurnaceKind::Furnace{5.}else{10.});
    }
    let at=IVec3::new(8,150,8);let mut world=World::new(471);
    world.set_block_quiet(at,CAMPFIRE_LIT);let mut camp=Campfires::default();
    let mut p=SurvivalState::new();p.inventory.slots[0]=Some(ItemStack::new(&r,ITEM_KELP,1));
    assert_eq!(camp.insert(&world,at,&mut p.inventory,GameMode::Survival,&r),Some(0));
    for _ in 0..599{assert!(camp.tick(&world,0.05,&r).is_empty());}
    let result=camp.tick(&world,0.05,&r);assert_eq!(result.len(),1);assert_eq!(result[0].stack,ItemStack::new(&r,ITEM_DRIED_KELP,1));
    assert!(camp.tick(&world,0.05,&r).is_empty());
    let mut grid=CraftingGrid::new(3,3);grid.cells.fill(Some(ItemStack::new(&r,ITEM_DRIED_KELP,1)));
    let out=grid.craft_once(&crafting::recipes(),&r).unwrap();assert_eq!(out,ItemStack::new(&r,ITEM_DRIED_KELP_BLOCK,1));
    assert!(grid.cells.iter().all(Option::is_none));
    p.inventory.slots[0]=Some(ItemStack::new(&r,ITEM_DRIED_KELP,2));p.hunger=18.;p.saturation=0.;
    let mut eat=EatingUse::default();assert!(eat.begin(&p,&r));
    for _ in 0..15{assert!(eat.advance(0.05,true,&mut p,&r).is_none());}
    assert_eq!(p.hunger,18.);assert!(eat.advance(0.05,true,&mut p,&r).is_some());
    assert_eq!(p.hunger,19.);assert!((p.saturation-0.6).abs()<1e-6);assert_eq!(p.inventory.held().unwrap().count,1);
    assert!(eat.advance(0.05,true,&mut p,&r).is_none());
    std::env::remove_var("DADOS_MINECRAFT");std::fs::remove_dir_all(root).unwrap();
    println!("KELP_CORE_QA_OK ages=26 body=1 growth_chance=0.14 chain=26 recipes=3 invalid=3 fixture_xp=1 furnace=20 smoker=20 campfire=600 compact=9 eat=16 no_placement_save=1");
}

#[cfg(all(feature="experimental-kelp-core",not(feature="render")))]
#[test]
#[ignore="requer somente o JAR original local do jogador; não baixa nada"]
fn kelp_real_java_1211_recipes(){
    use jogo_voxel::{crafting::CraftingGrid,item::ItemStack};
    let path=std::env::var_os("TECHCRAFT_JAVA_REF").expect("JAR local");
    let d=jogo_voxel::vanilla_data::load_from_path(std::path::Path::new(&path)).unwrap();
    let r=ItemRegistry::new();
    let furnace=d.smelt_recipe(ITEM_KELP).expect("smelting local convertido");
    let smoker=d.kelp_smoking.expect("smoking local convertido");
    let camp=d.campfire_recipe(ITEM_KELP).expect("campfire local convertido");
    assert_eq!(furnace.output,ITEM_DRIED_KELP);assert_eq!(smoker.output,ITEM_DRIED_KELP);
    assert_eq!((camp.output,camp.ticks),(ITEM_DRIED_KELP,600));
    // Receita inversa só entra se a fonte original trouxer; não há fallback.
    let mut g=CraftingGrid::new(2,2);
    g.cells[0]=Some(ItemStack::new(&r,ITEM_DRIED_KELP_BLOCK,1));
    assert_eq!(g.craft_once(&d.recipes,&r),Some(ItemStack::new(&r,ITEM_DRIED_KELP,9)));
    println!("KELP_LOCAL_SOURCE_OK smelt_xp={} smoker_xp={} campfire={} decompress=9",furnace.xp,smoker.xp,camp.ticks);
}
