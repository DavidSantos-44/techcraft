use jogo_voxel::{sweet_berry as berry,block::{AIR,DIRT,GRASS,FARMLAND,STONE,shape_boxes,is_full_cube},
    math::{Aabb,IVec3,Vec3},world::World,item::{ItemRegistry,ItemStack,ITEM_SWEET_BERRIES,ITEM_DIAMOND_AXE},
    survival::{SurvivalState,GameMode,block_drops_with},farming::{FarmRng,apply_bone_meal,BoneMealResult},
    vanilla_loot::{block_vanilla_id,block_state_props},enchant::Enchantment};

#[test]
fn berry_four_states_support_grow_harvest_loot_and_codec(){
    let mut w=World::new(791);let r=ItemRegistry::new();let p=IVec3::new(8,150,8);let under=p+IVec3::new(0,-1,0);
    w.set_block_quiet(p,AIR);w.set_block_quiet(under,STONE);assert!(!berry::place(&mut w,p));
    for support in [DIRT,GRASS,FARMLAND]{
        w.set_block_quiet(p,AIR);w.set_block_quiet(under,support);assert!(berry::place(&mut w,p));assert!(!berry::place(&mut w,p));
        for a in 0..=3{
            let id=berry::id(a);assert_eq!(w.get_block(p),id);assert_eq!(berry::age(id),Some(a));
            assert!(!is_full_cube(id));assert!(w.collision_boxes(p).is_empty());assert_eq!(shape_boxes(id),vec![berry::bounds(a)]);
            assert_eq!(r.pick_item_for_block(id),Some(ITEM_SWEET_BERRIES));assert_eq!(block_vanilla_id(id),Some("sweet_berry_bush"));
            assert_eq!(block_state_props(id),vec![("age",["0","1","2","3"][a as usize])]);
            let mut tool=ItemStack::new(&r,ITEM_DIAMOND_AXE,1);tool.enchants.set(Enchantment::Fortune,3);
            for x in 0..128{for held in [None,Some(tool)]{
                let stacks=block_drops_with(None,id,w.registry.get(id),IVec3::new(x,150,8),held,&r,None,true);
                let n=stacks.iter().map(|s|u32::from(s.count)).sum::<u32>();
                if a<2{assert_eq!(n,0)}else{assert!((u32::from(a-1)..=u32::from(a)+if held.is_some(){3}else{0}).contains(&n));}
            }}
            let mut rng=FarmRng::new(1);
            if a<3{assert_eq!(apply_bone_meal(&mut w,p,&mut rng),BoneMealResult::Grew(vec![p]));}
            else{assert_eq!(apply_bone_meal(&mut w,p,&mut rng),BoneMealResult::Invalid);}
        }
    }
    for a in [2,3]{for roll in [0,1]{
        w.set_block_quiet(p,berry::id(a));assert_eq!(berry::harvest(&mut w,p,roll),Some(a-1+roll as u8));
        assert_eq!(w.get_block(p),berry::id(1));assert_eq!(berry::harvest(&mut w,p,roll),None);
    }}
    let bytes=jogo_voxel::save::world_to_bytes(&w);let back=jogo_voxel::save::game_from_bytes(&bytes).unwrap();
    assert_eq!(back.world.get_block(p),berry::id(1));assert_eq!(jogo_voxel::save::world_to_bytes(&back.world),bytes);
    let d=r.get(ITEM_SWEET_BERRIES).unwrap();assert_eq!(d.food.unwrap().hunger,2);assert_eq!(d.food.unwrap().saturation,0.4);assert_eq!(d.max_stack,64);
    println!("SWEET_BERRY_CORE_OK stages=4 supports=3 wrong_refused=1 bone_meal=9 mature_refused=3 manual_ranges=4 zero_immature=1 fortune=3 exact_save=1");
}

#[test]
fn berry_contact_and_damage_tick(){
    let mut w=World::new(791);let r=ItemRegistry::new();let p=IVec3::new(8,150,8);
    w.set_block_quiet(p,berry::id(0));
    let body=Aabb{min:Vec3::new(7.9,150.,8.4),max:Vec3::new(8.2,151.,8.8)};
    assert_eq!(berry::contact(&w,body),Some(0));let mut s=SurvivalState::new();
    let moving=Vec3::new(0.02,0.,0.);assert_eq!(s.tick_sweet_berry(Some(0),moving,0.05,&r),0.);
    w.set_block_quiet(p,berry::id(2));let contact=berry::contact(&w,body);assert_eq!(contact,Some(2));
    for dt in [0.05,0.05,0.05]{assert_eq!(s.tick_sweet_berry(contact,Vec3::new(0.,0.8,0.),dt,&r),0.);}
    assert_eq!(s.tick_sweet_berry(contact,moving,0.025,&r),0.);
    assert_eq!(s.tick_sweet_berry(contact,moving,0.025,&r),1.);
    assert_eq!(s.health,19.);
    for _ in 0..9{assert_eq!(s.tick_sweet_berry(contact,moving,0.05,&r),0.);}
    assert_eq!(s.tick_sweet_berry(contact,moving,0.05,&r),1.);
    s.mode=GameMode::Creative;for _ in 0..20{assert_eq!(s.tick_sweet_berry(contact,moving,0.05,&r),0.);}
    assert_eq!(s.health,18.);
    let touching=Aabb{min:Vec3::new(7.,150.,8.),max:Vec3::new(8.,151.,8.5)};assert_eq!(berry::contact(&w,touching),None);
    println!("SWEET_BERRY_DAMAGE_OK immature=0 vertical=0 stationary=0 moving=2 split_tick=1 cooldown_ticks=10 creative=0 tangent=0");
}

#[test]
#[ignore="requer JAR Java original local"]
fn berry_real_local_reference_1211(){
    let path=std::path::PathBuf::from(std::env::var_os("TECHCRAFT_TEST_BERRY_JAVA").unwrap());
    let data=jogo_voxel::vanilla_data::load_from_path(&path).unwrap();
    let p=IVec3::new(7,150,8);let w=World::new(791);let reg=ItemRegistry::new();
    for a in 0..=3{let id=berry::id(a);let quads=data.models.quads(id).unwrap();assert!(!quads.is_empty());assert!(quads.iter().all(|q|q.tile==berry::tile(a)));
        assert!(data.block_loot(id).is_some());
        for x in 0..64{let p=IVec3::new(x,p.y,p.z);let n:u32=block_drops_with(Some(&data),id,w.registry.get(id),p,None,&reg,None,true).iter().map(|s|s.count as u32).sum();
            if a<2{assert_eq!(n,0)}else{assert!((u32::from(a-1)..=u32::from(a)).contains(&n));}}
    }
    println!("SWEET_BERRY_REAL_LOCAL_OK states=4 loot=256");
}


#[test]
fn berry_random_tick_checks_light_above(){
    use jogo_voxel::chunk::{Chunk,ChunkPos};
    let mut w=World::new_dimension(791,jogo_voxel::dimension::Dimension::Infernal);let p=IVec3::new(8,150,8);
    let mut c=Chunk::new(ChunkPos::new(0,0));c.set(8,149,8,DIRT);c.set(8,150,8,berry::id(0));w.insert_chunk(c);
    assert!(!berry::randomly_grow(&mut w,p,0));
    w.set_block(IVec3::new(9,151,8),jogo_voxel::block::GLOWSTONE);
    assert!(w.get_light(p+IVec3::new(0,1,0)).1>=9);
    for roll in 1..=4{assert!(!berry::randomly_grow(&mut w,p,roll));}
    for roll in [0,5,10]{assert!(berry::randomly_grow(&mut w,p,roll));}
    assert_eq!(w.get_block(p),berry::id(3));assert!(!berry::randomly_grow(&mut w,p,0));
    println!("SWEET_BERRY_RANDOM_OK dark_refused=1 wrong_rolls=4 grows=3 mature_refused=1");
}

#[test]
fn berry_synthetic_local_loot_and_model_states(){
    let root=std::env::temp_dir().join(format!("tc-berry-loot-{}",std::process::id()));
    let write=|rel:&str,contents:&str|{let p=root.join(rel);std::fs::create_dir_all(p.parent().unwrap()).unwrap();std::fs::write(p,contents).unwrap();};
    let mut variants=Vec::new();
    for a in 0..=3{
        variants.push(format!(r#""age={a}":{{"model":"minecraft:block/qa_berry_{a}"}}"#));
        write(&format!("assets/minecraft/models/block/qa_berry_{a}.json"),&format!(r##"{{"textures":{{"b":"block/sweet_berry_bush_stage{a}"}},"elements":[{{"from":[3,1,3],"to":[11,9,11],"faces":{{"north":{{"texture":"#b"}}}}}}]}}"##));
    }
    write("assets/minecraft/blockstates/sweet_berry_bush.json",&format!("{{\"variants\":{{{}}}}}",variants.join(",")));
    // Synthetic two conditional pools, not a copy of the original table.
    write("data/minecraft/loot_table/blocks/sweet_berry_bush.json",r#"{"type":"minecraft:block","pools":[{"rolls":1,"entries":[{"type":"minecraft:item","name":"minecraft:sweet_berries","conditions":[{"condition":"minecraft:block_state_property","block":"minecraft:sweet_berry_bush","properties":{"age":"2"}}]}]},{"rolls":2,"entries":[{"type":"minecraft:item","name":"minecraft:sweet_berries","conditions":[{"condition":"minecraft:block_state_property","block":"minecraft:sweet_berry_bush","properties":{"age":"3"}}]}]}]}"#);
    let data=jogo_voxel::vanilla_data::load_from_path(&root).unwrap();let w=World::new(791);let r=ItemRegistry::new();
    for a in 0..=3{let id=berry::id(a);let q=data.models.quads(id).unwrap();assert_eq!(q.len(),1);assert_eq!(q[0].tile,berry::tile(a));
        let count:u32=block_drops_with(Some(&data),id,w.registry.get(id),IVec3::new(4,150,3),None,&r,None,true).iter().map(|s|u32::from(s.count)).sum();
        assert_eq!(count,u32::from(a.saturating_sub(1)));
    }
    std::fs::remove_dir_all(root).unwrap();println!("SWEET_BERRY_LOCAL_OK states=4 quads=4 loot=4 synthetic=1");
}
