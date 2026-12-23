use jogo_voxel::{block::{AIR,JUNGLE_LOG,LOG,STONE,BlockId,is_full_cube,shape_boxes},cocoa::{self,State,OFFSETS},math::{IVec3,Vec3},world::World,
    farming::{FarmRng,apply_bone_meal,BoneMealResult},item::{ItemStack,ItemRegistry,ITEM_WHEAT,ITEM_COOKIE,ITEM_DIAMOND_AXE},dye_palette::COCOA_BEANS_ITEM as BEANS,
    crafting::{CraftingGrid,recipes},survival::block_drops_with,vanilla_data::load_from_path,vanilla_loot::{block_state_props,block_vanilla_id}};
#[test]
fn cocoa_four_faces_three_stages_support_drops_and_codec(){
    let mut w=World::new(72);let at=IVec3::new(8,150,8);w.set_block_quiet(at,JUNGLE_LOG);
    let registry=ItemRegistry::new();let mut rng=FarmRng::new(2);
    let mut positions=Vec::new();
    for (face,d) in OFFSETS.into_iter().enumerate(){
        let p=at+IVec3::new(-d.x,-d.y,-d.z);
        assert_eq!(cocoa::place(&mut w,at,IVec3::new(-d.x,-d.y,-d.z)),Some(p));positions.push(p);
        assert_eq!(cocoa::place(&mut w,at,IVec3::new(-d.x,-d.y,-d.z)),None);
        for age in 0..3{
            let s=State{age,facing:face as u8};let id=s.id();assert_eq!(State::from_id(id),Some(s));
            assert_eq!(w.get_block(p),id);assert_eq!(s.support(p),at);
            assert_eq!(cocoa::support(&w,p,s),Some(true));
            assert!(!is_full_cube(id));assert_eq!(shape_boxes(id),vec![s.bounds()]);
            assert_eq!(w.collision_boxes(p).len(),1);
            assert_eq!(block_vanilla_id(id),Some("cocoa"));assert_eq!(block_state_props(id),s.properties());
            assert_eq!(registry.pick_item_for_block(id),Some(BEANS));assert!(registry.get(BEANS).unwrap().food.is_none());
            let mut axe=ItemStack::new(&registry,ITEM_DIAMOND_AXE,1);axe.enchants.set(jogo_voxel::enchant::Enchantment::Fortune,3);
            let wanted=vec![ItemStack::new(&registry,BEANS,s.count())];
            for held in [None,Some(axe)]{assert_eq!(block_drops_with(None,id,w.registry.get(id),p,held,&registry,None,true),wanted);}
            let (a,b)=s.bounds();assert_eq!(b[1],12./16.);assert!(a.iter().zip(b).all(|(a,b)|*a<b));
            // Select through actual pod; the empty corner does not intercept.
            let outward=Vec3::new(-d.x as f32,0.,-d.z as f32);
            let c=Vec3::new(p.x as f32+(a[0]+b[0])/2.,p.y as f32+(a[1]+b[1])/2.,p.z as f32+(a[2]+b[2])/2.);
            let hit=jogo_voxel::raycast::raycast_selection(&w,c+outward*2.,outward*-1.,5.).unwrap();
            assert_eq!(hit.block,p);
            let miss=jogo_voxel::raycast::raycast_selection(&w,c+outward*2.+Vec3::new(0.,0.5,0.),outward*-1.,2.2);
            assert!(miss.is_none_or(|h|h.block!=p));
            if age<2{assert_eq!(apply_bone_meal(&mut w,p,&mut rng),BoneMealResult::Grew(vec![p]));}
            else{assert_eq!(apply_bone_meal(&mut w,p,&mut rng),BoneMealResult::Invalid);}
        }
    }
    assert!(State::from_id(BlockId(cocoa::FIRST.0-1)).is_none());
    assert!(State::from_id(BlockId(cocoa::LAST.0+1)).is_none());
    assert_eq!(cocoa::place(&mut w,at,IVec3::new(0,1,0)),None);
    let wrong=IVec3::new(3,150,3);w.set_block_quiet(wrong,LOG);
    assert_eq!(cocoa::place(&mut w,wrong,IVec3::new(1,0,0)),None);w.set_block_quiet(wrong,STONE);
    assert_eq!(cocoa::place(&mut w,wrong,IVec3::new(1,0,0)),None);
    // Cold neighbor is not free air. Do not manufacture a chunk.
    let edge=IVec3::new(15,150,8);w.set_block_quiet(edge,JUNGLE_LOG);
    assert_eq!(cocoa::place(&mut w,edge,IVec3::new(1,0,0)),None);
    assert!(!w.is_resident(IVec3::new(16,150,8)));
    let root=std::env::temp_dir().join(format!("tc-cocoa-codec-{}",std::process::id()));
    std::fs::create_dir(&root).unwrap();let path=root.join("mundo.dvxl");
    jogo_voxel::save::save_world(&w,&path).unwrap();let saved=std::fs::read(&path).unwrap();
    let mut r=jogo_voxel::save::load_world(&path).unwrap();
    for &p in &positions{assert_eq!(r.get_block(p),w.get_block(p));}
    jogo_voxel::save::save_world(&r,&path).unwrap();assert_eq!(std::fs::read(&path).unwrap(),saved);
    r.set_block(at,AIR);let lost=cocoa::lost_support(&mut r,at);
    assert_eq!(lost.len(),4);assert!(lost.iter().all(|&(p,id)|positions.contains(&p)&&State::from_id(id).unwrap().age==2));
    assert!(cocoa::lost_support(&mut r,at).is_empty());
    std::fs::remove_dir_all(root).unwrap();
    println!("COCOA_STATES_OK states=12 support=4 obstruction=1 cold=1 wrong_log=2 bone_meal=8 mature_refused=4 no_fortune=12 exact_save=1 indirect_removed=4 duplicate=0");
}
#[test]
fn cookie_exact_shape_and_legacy_dye(){
    let r=ItemRegistry::new();let rs=recipes();let stack=|id|Some(ItemStack::new(&r,id,1));
    assert_eq!(r.get(ITEM_COOKIE).unwrap().food.unwrap().hunger,2);assert_eq!(r.get(ITEM_COOKIE).unwrap().food.unwrap().saturation,0.4);assert_eq!(r.max_stack(ITEM_COOKIE),64);
    for row in 0..3{
        let mut g=CraftingGrid::new(3,3);let b=3*row;g.cells[b]=stack(ITEM_WHEAT);g.cells[b+1]=stack(BEANS);g.cells[b+2]=stack(ITEM_WHEAT);
        assert_eq!(g.craft_once(&rs,&r).unwrap(),ItemStack::new(&r,ITEM_COOKIE,8));assert!(g.cells.iter().all(Option::is_none));
    }
    let mut g=CraftingGrid::new(3,3);for (i,id) in [(0,ITEM_WHEAT),(3,BEANS),(6,ITEM_WHEAT)]{g.cells[i]=stack(id);}
    assert!(g.preview(&rs,&r).is_none());
    let mut g=CraftingGrid::new(2,2);g.cells[0]=stack(BEANS);g.cells[1]=stack(ITEM_WHEAT);g.cells[2]=stack(ITEM_WHEAT);assert!(g.preview(&rs,&r).is_none());
    let mut g=CraftingGrid::new(2,2);g.cells[0]=stack(BEANS);
    assert_eq!(g.craft_once(&rs,&r).unwrap().item,jogo_voxel::dye_palette::DyeColor::Brown.dye());
    let rec=rs.iter().find(|r|r.output==ITEM_COOKIE).unwrap();
    let mut inv=jogo_voxel::item::Inventory::new();inv.slots[0]=Some(ItemStack::new(&r,ITEM_WHEAT,2));inv.slots[1]=stack(BEANS);
    let mut g=CraftingGrid::new(3,3);jogo_voxel::crafting::book::place_once(rec,&mut g,&mut inv,&r).unwrap();
    assert!(inv.slots.iter().all(Option::is_none));assert_eq!(g.craft_once(&rs,&r).unwrap(),ItemStack::new(&r,ITEM_COOKIE,8));
    println!("COOKIE_RECIPE_OK horizontal_rows=3 output=8 vertical_refused=1 small_refused=1 brown_dye=1 book=1");
}
#[test]
fn cocoa_local_model_loot_fixture(){
    let root=std::env::temp_dir().join(format!("tc-cocoa-local-{}",std::process::id()));
    let write=|rel:&str,contents:&str|{let p=root.join(rel);std::fs::create_dir_all(p.parent().unwrap()).unwrap();std::fs::write(p,contents).unwrap();};
    // Synthetic asymmetric model, not the original game asset. The local
    // loader must retain the different rotations and stage-specific texture.
    let mut variants=Vec::new();
    for age in 0..3{
        write(&format!("assets/minecraft/models/block/qa_cocoa_{age}.json"),&format!(r##"{{"textures":{{"x":"block/cocoa_stage{age}"}},"elements":[{{"from":[5,2,9],"to":[11,13,14],"faces":{{"north":{{"texture":"#x","uv":[0,0,2,3]}},"south":{{"texture":"#x"}}}}}}]}}"##));
        for (face,rotation) in [("north",180),("south",0),("east",270),("west",90)]{
            variants.push(format!(r#""age={age},facing={face}":{{"model":"minecraft:block/qa_cocoa_{age}","y":{rotation}}}"#));
        }
    }
    write("assets/minecraft/blockstates/cocoa.json",&format!("{{\"variants\":{{{}}}}}",variants.join(",")));
    // Synthetic loot gives one additional cocoa bean from a second
    // conditional pool; exercise state mapping separately from vanilla count.
    write("data/minecraft/loot_table/blocks/cocoa.json",r#"{"type":"minecraft:block","pools":[{"rolls":1,"entries":[{"type":"minecraft:item","name":"minecraft:cocoa_beans"}]},{"rolls":1,"entries":[{"type":"minecraft:item","name":"minecraft:cocoa_beans","conditions":[{"condition":"minecraft:block_state_property","block":"minecraft:cocoa","properties":{"age":"2"}}]}]}]}"#);
    let data=load_from_path(&root).unwrap();let w=World::new(72);let registry=ItemRegistry::new();
    for id in cocoa::FIRST.0..=cocoa::LAST.0{
        let id=BlockId(id);let s=State::from_id(id).unwrap();
        let quads=data.models.quads(id).unwrap();assert_eq!(quads.len(),2);
        assert!(quads.iter().all(|q|q.tile==s.tile()));
        let drops=block_drops_with(Some(&data),id,w.registry.get(id),IVec3::new(8,150,8),None,&registry,None,true);
        assert_eq!(drops.iter().map(|s|s.count as u32).sum::<u32>(),if s.age==2{2}else{1});
    }
    std::fs::remove_dir_all(root).unwrap();println!("COCOA_LOCAL_FIXTURE_OK states=12 mapped_quads=24 local_loot=12 synthetic=1");
}
#[test]
#[ignore="audita arquivo Java original local sem distribuir recursos"]
fn cocoa_reference_actual_local_1211(){
    let path=std::path::PathBuf::from(std::env::var_os("TECHCRAFT_TEST_COCOA_JAVA").unwrap());
    let data=load_from_path(&path).unwrap();let pack=jogo_voxel::texpack::load_from_path(&path).unwrap();let registry=ItemRegistry::new();let w=World::new(72);
    for id in cocoa::FIRST.0..=cocoa::LAST.0{
        let id=BlockId(id);let s=State::from_id(id).unwrap();let quads=data.models.quads(id).unwrap();
        assert_eq!(quads.len(),8);assert!(quads.iter().all(|q|q.tile==s.tile()));
        assert!(pack.tile(s.tile()).is_some());
        let mut axe=ItemStack::new(&registry,ITEM_DIAMOND_AXE,1);axe.enchants.set(jogo_voxel::enchant::Enchantment::Fortune,3);
        for tool in [None,Some(axe)]{
            let loot=block_drops_with(Some(&data),id,w.registry.get(id),IVec3::new(8,150,8),tool,&registry,None,true);
            assert_eq!(loot,vec![ItemStack::new(&registry,BEANS,s.count())]);
        }
    }
    for name in ["biscoito","graos de cacau"]{assert!(pack.item_icon(name).is_some());assert!(pack.inventory_model_sprite(name).is_some());assert!(pack.creative_model_sprite(name).is_some());}
    assert!(data.recipes.iter().any(|r|r.output==ITEM_COOKIE&&r.output_count==8));
    println!("COCOA_REAL_LOCAL_OK states=12 quads_each=8 loot=24 original_sprites=2 recipe=8");
}

#[test]
fn cocoa_random_ticks_grow_in_dark_limited_to_two_transitions(){
    let mut w=World::new(91);
    let log=IVec3::new(8,150,8);
    // Quiet edits and no lighting bake: an underground/dark fixture.
    w.set_block_quiet(log,JUNGLE_LOG);
    let p=IVec3::new(8,150,9);
    w.set_block_quiet(p,State{age:0,facing:0}.id());
    assert_eq!(w.get_light(p),(0,0));
    let mut rng=FarmRng::new(93);
    let mut changes=jogo_voxel::farming::random_tick(&mut w,p,700_000,&mut rng);
    assert_eq!(w.get_block(p),State{age:2,facing:0}.id());
    assert_eq!(changes,vec![p,p]);
    changes=jogo_voxel::farming::random_tick(&mut w,p,100_000,&mut rng);
    assert!(changes.is_empty());assert_eq!(w.get_block(p),State{age:2,facing:0}.id());
    println!("COCOA_RANDOM_TICK_OK dark=1 changes=2 mature_stable=1 own_scheduler=1");
}

#[test]
fn cocoa_flow_breaks_one_pod_without_removing_log(){
    use jogo_voxel::{fluid::FluidSystem,block::{WATER,is_water}};
    let mut w=World::new(72);
    let trunk=IVec3::new(8,150,8);let pod=IVec3::new(8,150,9);let source=pod+IVec3::new(0,1,0);
    for x in 6..=10{for z in 6..=10{w.set_block_quiet(IVec3::new(x,149,z),STONE);}}
    w.set_block_quiet(trunk,JUNGLE_LOG);let mature=State{age:2,facing:0}.id();w.set_block_quiet(pod,mature);
    w.set_block(source,WATER);let mut fluids=FluidSystem::new();fluids.notify(source);
    for _ in 0..20{fluids.tick(&mut w,0.05);}
    assert!(is_water(w.get_block(pod)));assert_eq!(w.get_block(trunk),JUNGLE_LOG);
    assert_eq!(fluids.take_broken_plants(),vec![(pod,mature)]);
    for _ in 0..20{fluids.tick(&mut w,0.05);}
    assert!(fluids.take_broken_plants().is_empty());
    println!("COCOA_FLOW_OK mature=1 log_unchanged=1 duplicate=0");
}

#[test]
fn cocoa_cross_chunk_arrivals_do_not_invent_air_or_duplicate(){
    use jogo_voxel::chunk::{Chunk,ChunkPos};
    let near=ChunkPos::new(0,0);let far=ChunkPos::new(1,0);
    let log=IVec3::new(15,150,8);let pod=IVec3::new(16,150,8);
    let id=State{age:2,facing:3}.id();
    let pair=|with_log:bool|{
        let mut a=Chunk::new(near);let mut b=Chunk::new(far);
        if with_log{a.set(15,150,8,JUNGLE_LOG);}
        b.set(0,150,8,id);(a,b)
    };
    // Valid pairs survive both orderings. Missing chunk is Deferred,
    // never air. No transient creation or new save format is needed.
    for reverse in [false,true]{
        let mut w=World::new(72);let (a,b)=pair(true);
        if reverse{w.insert_chunk(b);assert!(cocoa::lost_on_arrival(&mut w,far).is_empty());assert_eq!(w.get_block(pod),id);w.insert_chunk(a);}
        else{w.insert_chunk(a);assert!(cocoa::lost_on_arrival(&mut w,near).is_empty());w.insert_chunk(b);}
        assert!(cocoa::lost_on_arrival(&mut w,if reverse{near}else{far}).is_empty());assert_eq!(w.get_block(pod),id);
        // A natural pod's chunk can be cold. Remove the actual support
        // and re-insert its unchanged chunk; only now drop the pod.
        let cold=w.remove_chunk(far).expect("candidato natural não editado");
        w.set_block(log,AIR);assert!(cocoa::lost_support(&mut w,log).is_empty());
        w.insert_chunk(cold);assert_eq!(cocoa::lost_on_arrival(&mut w,far),vec![(pod,id)]);assert_eq!(w.get_block(pod),AIR);
        assert!(cocoa::lost_on_arrival(&mut w,far).is_empty());
    }
    // Save/reopen ordering can present pod first with a missing log.
    let mut w=World::new(72);let (a,b)=pair(false);w.insert_chunk(b);
    assert!(cocoa::lost_on_arrival(&mut w,far).is_empty());assert_eq!(w.get_block(pod),id);
    w.insert_chunk(a);assert_eq!(cocoa::lost_on_arrival(&mut w,near),vec![(pod,id)]);assert!(cocoa::lost_on_arrival(&mut w,far).is_empty());
    println!("COCOA_COLD_SUPPORT_OK valid_orders=2 missing_pending=1 removal=3 duplicate=0");
}
