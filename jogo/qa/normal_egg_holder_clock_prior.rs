
// Shared test-only control appended unchanged to exact earlier readers.
#[test]
fn normal_egg_holder_b2c_legacy_clock_control(){
    use crate::{block::HOPPER,chunk::{Chunk,ChunkPos},native_world_clock::Clock};
    let seed=197;let pos=Vec3::new(4.5,220.,4.5);let mut world=World::new(seed);
    let nether=World::new_dimension(seed,Dimension::Infernal);let end=World::new_dimension(seed,Dimension::Final);
    let clock=Clock::from_parts(96_008,24_077,321_234_567,false).unwrap();world.native_clock=Some(clock);
    let(f,c,t,e,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
    let empty=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let mut player=PlayerSave::new(pos,0.,0.,pos,SurvivalState::new());let reg=ItemRegistry::new();
    player.survival.inventory.slots[0]=Some(ItemStack::new(&reg,crate::item::ITEM_STONE,3));
    let active=game_to_bytes_with_discoveries(seed,&world,&player,&empty,&[(&nether,&empty),(&end,&empty)],&Weather::new(seed),None,&Default::default()).unwrap();
    assert_eq!(save_version_of(&active),Some(crate::save::native_clock_profile::VERSION));
    let g=game_from_bytes(&active).unwrap();assert_eq!(g.world.native_clock,Some(clock));assert_eq!(g.player.unwrap().survival.inventory.slots[0],player.survival.inventory.slots[0]);
    let mut chunk=Chunk::new(ChunkPos::new(0,0));chunk.edited=true;world.insert_chunk(chunk);
    let p=IVec3::new(4,220,4);world.set_block_quiet(p,HOPPER);
    let mut tech=TechState::new();tech.ensure_kinetic(p);
    let stock=[Some(ItemStack::new(&reg,crate::item::ITEM_STONE,2)),Some(ItemStack::new(&reg,crate::item::ITEM_SEEDS,5)),
         Some(ItemStack::new(&reg,crate::item::ITEM_BONE_MEAL,13)),Some(ItemStack::new(&reg,crate::item::ITEM_WHEAT,4)),
         Some(ItemStack::new(&reg,crate::item::ITEM_COAL,1))];
    let node=tech.kinetic.nodes.get_mut(&p).unwrap();assert!(node.claim_common_hopper(&reg));assert!(node.replace_common_hopper_slots(stock,&reg));node.hopper_cooldown=6;
    let ex=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:Some(&tech),village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let inactive=game_to_bytes_with_discoveries(seed,&nether,&player,&empty,&[(&world,&ex),(&end,&empty)],&Weather::new(seed),None,&Default::default()).unwrap();
    assert_eq!(save_version_of(&inactive),Some(crate::save::native_clock_profile::VERSION));
    let g=game_from_bytes(&inactive).unwrap();assert_eq!(g.dimension,Dimension::Infernal);
    let ow=g.others.iter().find(|d|d.dimension==Dimension::Overworld).unwrap();assert_eq!(ow.world.native_clock,Some(clock));
    let node=&ow.tech.kinetic.nodes[&p];assert_eq!(node.common_hopper_slots(),Some(stock));assert_eq!(node.hopper_cooldown,6);
    if let Some(root)=std::env::var_os("TC_NORMAL_EGG_HOLDER_CLOCK_LEGACY_OUT"){
        let p=std::path::PathBuf::from(root);std::fs::create_dir_all(&p).unwrap();
        for(n,b)in [("legacy-nwc.dvxl",active),("legacy-nwc-hpc.dvxl",inactive)]{std::fs::write(p.join(n),b).unwrap();}
    }
    println!("NORMAL_EGG_HOLDER_B2C_LEGACY_CLOCK_OK NWC1_active=1 NWC1_HPC1_inactive=1 exact_clock=2 all_slots5_cooldown=1");
}
#[test]
fn normal_egg_holder_b2c_prior_refuses_clock(){
    let Some(root)=std::env::var_os("TC_NORMAL_EGG_HOLDER_CLOCK_PRIOR")else{return};
    let root=std::path::PathBuf::from(root);
    #[cfg(feature="qa-normal-egg-holder-schema")]
    let _scope=begin_scope(0x1fd9_f642_3ac7_79f2_9973_4fb1_1d46_cab5u128).unwrap();
    #[cfg(not(feature="qa-normal-egg-holder-schema"))]
    let _scope=fixture().unwrap();
    for label in ["active","inactive","zero"]{for prefix in ["outer","stripped"]{
        let raw=std::fs::read(root.join(format!("clock-{prefix}-{label}.dvxl"))).unwrap();
        assert!(game_from_bytes(&raw).is_err(),"prior accepted {prefix}-{label}");
    }}
    #[cfg(feature="qa-normal-egg-holder-schema")]
    {
        let root=std::path::PathBuf::from(std::env::var_os("TC_NORMAL_EGG_HOLDER_B2_EXPORT").unwrap());
        for label in ["full","zero","retired"]{
            assert!(game_from_bytes(&std::fs::read(root.join(format!("holder-outer-{label}.dvxl"))).unwrap()).is_ok());
            assert!(game_from_bytes(&std::fs::read(root.join(format!("holder-stripped-{label}.dvxl"))).unwrap()).is_err());
        }
        println!("NORMAL_EGG_HOLDER_B2C_PRIOR_NUMERIC_OK B2_positive3_stripped_refused3=1");
    }
    println!("NORMAL_EGG_HOLDER_B2C_PRIOR_CLOCK_OK full_stripped6=1 zero_anchor_refused=1");
}
