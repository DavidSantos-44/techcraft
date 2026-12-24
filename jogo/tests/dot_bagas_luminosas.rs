use jogo_voxel::{cave_vine::{self as vine,State},block::{AIR,STONE,DIRT,shape_boxes,is_full_cube},
    math::IVec3,world::World,item::{ItemRegistry,ITEM_GLOW_BERRIES,ITEM_DIAMOND_AXE,ItemStack},enchant::Enchantment,
    survival::block_drops_with,farming::{FarmRng,apply_bone_meal,BoneMealResult},vanilla_loot::{block_state_props,block_vanilla_id}};
#[test]
fn luminous_vine_states_placement_growth_harvest_and_codec(){
    let r=ItemRegistry::new();let mut w=World::new(792);let p=IVec3::new(8,150,8);
    let up=IVec3::new(0,1,0);let down=IVec3::new(0,-1,0);
    w.set_block_quiet(p,AIR);w.set_block_quiet(p+up,STONE);w.set_block_quiet(p+down,AIR);w.set_block_quiet(p+down+down,AIR);
    for raw in vine::FIRST.0..=vine::LAST.0{
        let id=jogo_voxel::block::BlockId(raw);let s=State::from_id(id).unwrap();assert_eq!(s.id(),id);
        assert_eq!(shape_boxes(id),vec![s.bounds()]);assert!(!is_full_cube(id));assert!(!w.registry.get(id).solid);
        assert_eq!(w.registry.get(id).emission,if s.berries{14}else{0});
        assert_eq!(r.pick_item_for_block(id),Some(ITEM_GLOW_BERRIES));assert_eq!(block_vanilla_id(id),Some(s.model()));
        assert_eq!(block_state_props(id),vec![("berries",s.berry_property())]);
        let mut fortune=ItemStack::new(&r,ITEM_DIAMOND_AXE,1);fortune.enchants.set(Enchantment::Fortune,3);
        for held in [None,Some(fortune)]{let n:u32=block_drops_with(None,id,w.registry.get(id),p,held,&r,None,true).iter().map(|s|u32::from(s.count)).sum();
            assert_eq!(n,u32::from(s.berries));}
    }
    let food=r.get(ITEM_GLOW_BERRIES).unwrap().food.unwrap();assert_eq!(food.hunger,2);assert_eq!(food.saturation,0.4);
    assert_eq!(vine::place(&mut w,p,0),vec![p]);assert_eq!(State::from_id(w.get_block(p)).unwrap().age,Some(0));
    assert_eq!(vine::grow(&mut w,p,1,0),Vec::<IVec3>::new());
    assert_eq!(vine::grow(&mut w,p,0,10),vec![p,p+down]);
    assert_eq!(State::from_id(w.get_block(p)).unwrap(),State{age:None,berries:false});
    assert_eq!(State::from_id(w.get_block(p+down)).unwrap(),State{age:Some(1),berries:true});
    assert!(w.get_light(p+down).1>=14);
    assert!(vine::harvest(&mut w,p+down));assert_eq!(w.get_light(p+down).1,0);
    assert!(!vine::harvest(&mut w,p+down));
    let mut rng=FarmRng::new(792);assert_eq!(apply_bone_meal(&mut w,p,&mut rng),BoneMealResult::Grew(vec![p]));assert_eq!(w.get_light(p).1,14);
    assert_eq!(apply_bone_meal(&mut w,p,&mut rng),BoneMealResult::Invalid);
    assert_eq!(apply_bone_meal(&mut w,p+down,&mut rng),BoneMealResult::Grew(vec![p+down]));assert!(vine::trim(&mut w,p+down));assert!(!vine::trim(&mut w,p+down));
    assert_eq!(State::from_id(w.get_block(p+down)).unwrap().age,Some(25));assert!(vine::grow(&mut w,p+down,0,0).is_empty());
    let bytes=jogo_voxel::save::world_to_bytes(&w);let back=jogo_voxel::save::game_from_bytes(&bytes).unwrap();
    assert_eq!(jogo_voxel::save::world_to_bytes(&back.world),bytes);
    let mut w=back.world;w.set_block(p+down,AIR);
    let (changed,lost)=vine::reconcile_edit(&mut w,p+down,24);assert_eq!(changed,vec![p]);assert!(lost.is_empty());
    assert_eq!(State::from_id(w.get_block(p)).unwrap(),State{age:Some(24),berries:true});assert_eq!(w.get_light(p).1,14);
    w.set_block(p+up,AIR);let (_,lost)=vine::reconcile_edit(&mut w,p+up,2);assert_eq!(lost.len(),1);assert!(vine::reconcile_edit(&mut w,p+up,2).1.is_empty());
    assert_eq!(w.get_block(p),AIR);assert_eq!(w.get_light(p).1,0);
    println!("GLOW_VINE_CORE_OK states=54 food=2 sat=0.4 grow=1 fruit=1 harvest=1 bonemeal=2 trim=1 body_to_head=1 loss=1 duplicate=0 light14_to0=2 exact_save=1");
}
#[test]
fn luminous_vine_light_cross_chunk_and_chain(){
    use jogo_voxel::chunk::{Chunk,ChunkPos};
    let mut w=World::new(792);let p=IVec3::new(15,150,8);let up=IVec3::new(0,1,0);let down=IVec3::new(0,-1,0);
    w.insert_chunk(Chunk::new(ChunkPos::new(0,0)));w.insert_chunk(Chunk::new(ChunkPos::new(1,0)));
    w.set_block(p+up,STONE);assert!(!vine::place(&mut w,p,4).is_empty());
    assert!(!vine::grow(&mut w,p,0,11).is_empty());assert!(!State::from_id(w.get_block(p+down)).unwrap().berries);
    assert!(!vine::grow(&mut w,p+down,0,0).is_empty());let tip=p+down+down;
    let across=tip+IVec3::new(1,0,0);assert_eq!(w.get_light(across).1,13);
    w.set_block(p+up,DIRT);assert!(vine::reconcile_edit(&mut w,p+up,2).1.is_empty());
    w.set_block(p+up,AIR);let (_,lost)=vine::reconcile_edit(&mut w,p+up,1);
    assert_eq!(lost.len(),3);assert_eq!(lost.iter().filter(|(_,id)|State::from_id(*id).unwrap().berries).count(),1);
    assert_eq!(w.get_light(tip).1,0);assert_eq!(w.get_light(across).1,0);assert!(vine::reconcile_edit(&mut w,p+up,1).1.is_empty());
    println!("GLOW_VINE_CHAIN_OK chain=3 berries=1 cross_light13_to0=1 duplicate=0 support_replaced=1");
}

#[test]
fn luminous_vine_synthetic_models_and_local_loot(){
    let root=std::env::temp_dir().join(format!("tc-glow-vine-local-{}",std::process::id()));
    let write=|rel:&str,text:&str|{let p=root.join(rel);std::fs::create_dir_all(p.parent().unwrap()).unwrap();std::fs::write(p,text).unwrap();};
    for (name,base) in [("cave_vines","cave_vines"),("cave_vines_plant","cave_vines_plant")]{
        let mut variants=Vec::new();
        for berries in [false,true]{
            let tile=if berries{format!("{base}_lit")}else{base.into()};
            let model=format!("qa_{tile}");variants.push(format!(r#""berries={berries}":{{"model":"minecraft:block/{model}"}}"#));
            write(&format!("assets/minecraft/models/block/{model}.json"),&format!(r##"{{"textures":{{"b":"block/{tile}"}},"elements":[{{"from":[1,2,1],"to":[9,14,9],"faces":{{"north":{{"texture":"#b"}}}}}}]}}"##));
        }
        write(&format!("assets/minecraft/blockstates/{name}.json"),&format!("{{\"variants\":{{{}}}}}",variants.join(",")));
        // Synthetic single pool conditioned on berry; no asset copied.
        write(&format!("data/minecraft/loot_table/blocks/{name}.json"),&format!(r#"{{"type":"minecraft:block","pools":[{{"rolls":1,"entries":[{{"type":"minecraft:item","name":"minecraft:glow_berries","conditions":[{{"condition":"minecraft:block_state_property","block":"minecraft:{name}","properties":{{"berries":"true"}}}}]}}]}}]}}"#));
    }
    let data=jogo_voxel::vanilla_data::load_from_path(&root).unwrap();let w=World::new(792);let r=ItemRegistry::new();
    for raw in vine::FIRST.0..=vine::LAST.0{
        let id=jogo_voxel::block::BlockId(raw);let s=State::from_id(id).unwrap();let q=data.models.quads(id).unwrap();
        assert_eq!(q.len(),1);assert_eq!(q[0].tile,s.tile());
        let n:u32=block_drops_with(Some(&data),id,w.registry.get(id),IVec3::new(8,150,8),None,&r,None,true).iter().map(|s|u32::from(s.count)).sum();
        assert_eq!(n,u32::from(s.berries));
    }
    std::fs::remove_dir_all(root).unwrap();println!("GLOW_VINE_LOCAL_OK states=54 quads=54 loot=54 synthetic=1");
}
#[test]
#[ignore="JAR original do jogador, não incluído"]
fn luminous_vine_real_local_reference_1211(){
    let path=std::path::PathBuf::from(std::env::var_os("TECHCRAFT_TEST_VINE_JAVA").unwrap());
    let data=jogo_voxel::vanilla_data::load_from_path(&path).unwrap();
    let pack=jogo_voxel::texpack::load_from_path(&path).unwrap();
    let w=World::new(792);let r=ItemRegistry::new();
    for raw in vine::FIRST.0..=vine::LAST.0{
        let id=jogo_voxel::block::BlockId(raw);let s=State::from_id(id).unwrap();let q=data.models.quads(id).unwrap();
        assert!(!q.is_empty()&&q.iter().all(|q|q.tile==s.tile()));assert!(pack.tile(s.tile()).is_some());
        let n:u32=block_drops_with(Some(&data),id,w.registry.get(id),IVec3::new(8,150,8),None,&r,None,true).iter().map(|s|u32::from(s.count)).sum();
        assert_eq!(n,u32::from(s.berries));
    }
    println!("GLOW_VINE_REAL_LOCAL_OK states=54 loot=54");
}
