use jogo_voxel::{armadillo::{self,ArmadilloRecord},wolf::WolfRecord,world::World,save,math::Vec3,
    item::{ItemRegistry,ItemStack,ITEM_BRUSH,ITEM_FEATHER,ITEM_COPPER_INGOT,ITEM_STICK},crafting::{self,CraftingGrid}};
#[test]
fn armadillo_nested_save_and_brush_recipe(){
    let mut world=World::new(114);
    let r=ArmadilloRecord{id:901,rng:901,pos:Vec3::new(8.5,150.,8.5),yaw:0.,health:12.,roll_left:2.5,juvenile_ticks:0,cooldown_ticks:0};
    let w=WolfRecord{id:903,rng:903,pos:r.pos,yaw:0.,health:40.,anger:0.,tamed:true,sitting:true,collar:jogo_voxel::dye_palette::DyeColor::Red,variant:jogo_voxel::wolf_variant::WolfVariant::Pale,armor:None};
    assert!(world.set_wolf_records(&[w]));
    let legacy=save::game_to_bytes(&world,None,&std::collections::HashMap::new());
    assert_eq!(save::game_from_bytes(&legacy).unwrap().versao,76);
    assert!(world.set_armadillo_records(&[r]));
    let data=armadillo::encode(&[r]).unwrap();assert_eq!(data.len(),46);assert_eq!(armadillo::decode(&data).unwrap(),vec![r]);
    assert!(armadillo::encode(&[r,r]).is_none());assert!(armadillo::encode(&[ArmadilloRecord{roll_left:4.1,..r}]).is_none());
    let saved=save::game_to_bytes(&world,None,&std::collections::HashMap::new());
    let loaded=save::game_from_bytes(&saved).unwrap();assert_eq!(loaded.versao,81);
    assert_eq!(loaded.world.armadillo_records(),&[r]);assert_eq!(loaded.world.wolf_records(),&[w]);
    let mut mobs=Vec::new();assert!(armadillo::restore(&mut mobs,&[r],0));assert_eq!(armadillo::snapshot(&mobs,0),vec![r]);
    assert!(world.set_armadillo_records(&[]));
    assert_eq!(save::game_to_bytes(&world,None,&std::collections::HashMap::new()),legacy);
    let registry=ItemRegistry::new();
    let mut grid=CraftingGrid::new(3,3);
    for (i,item) in [ITEM_FEATHER,ITEM_COPPER_INGOT,ITEM_STICK].into_iter().enumerate(){
        grid.cells[i*3+1]=Some(ItemStack::new(&registry,item,1));
    }
    let brush=grid.craft_once(&crafting::recipes(),&registry).unwrap();
    assert_eq!(brush.item,ITEM_BRUSH);assert_eq!(brush.durability,Some(64));assert!(grid.cells.iter().all(Option::is_none));
    println!("ARMADILLO_SAVE_RECIPE_OK v81=1 prior_v76=1 record_bytes=40 inner_exact=1 recipe=1 invalid=2");
}

#[test]
fn armadillo_age_codec_exact_downgrade(){
    let mut world=World::new(115);
    let adult=ArmadilloRecord{id:901,rng:901,pos:Vec3::new(8.5,150.,8.5),yaw:0.,health:12.,roll_left:0.,juvenile_ticks:0,cooldown_ticks:0};
    let second=ArmadilloRecord{id:903,rng:903,..adult};
    assert!(world.set_armadillo_records(&[adult,second]));
    let old=save::game_to_bytes(&world,None,&std::collections::HashMap::new());
    assert_eq!(save::game_from_bytes(&old).unwrap().versao,81);
    let rows=[ArmadilloRecord{cooldown_ticks:6000,..adult},ArmadilloRecord{juvenile_ticks:24000,..second}];
    let encoded=armadillo::encode(&rows).unwrap();assert_eq!(encoded.len(),6+44*2);
    assert_eq!(armadillo::decode(&encoded).unwrap(),rows);
    assert!(world.set_armadillo_records(&rows));
    let saved=save::game_to_bytes(&world,None,&std::collections::HashMap::new());
    let loaded=save::game_from_bytes(&saved).unwrap();assert_eq!(loaded.versao,85);
    assert_eq!(loaded.world.armadillo_records(),&rows);
    let mut mobs=vec![];assert!(armadillo::restore(&mut mobs,&rows,700));
    assert_eq!(armadillo::snapshot(&mobs,700),vec![rows[0],rows[1]]);
    assert!(world.set_armadillo_records(&[adult,second]));
    assert_eq!(save::game_to_bytes(&world,None,&std::collections::HashMap::new()),old);
    assert!(armadillo::encode(&[ArmadilloRecord{juvenile_ticks:1,cooldown_ticks:1,..adult}]).is_none());
    assert!(armadillo::encode(&[ArmadilloRecord{juvenile_ticks:24001,..adult}]).is_none());
    assert!(armadillo::encode(&[ArmadilloRecord{cooldown_ticks:6001,..adult}]).is_none());
    let registry=ItemRegistry::new();let mut state=jogo_voxel::survival::SurvivalState::new();
    state.mode=jogo_voxel::survival::GameMode::Survival;
    state.inventory.slots[0]=Some(ItemStack::new(&registry,ITEM_BRUSH,1));
    let child=mobs.iter().find(|m|m.is_juvenile()).unwrap();
    assert!(armadillo::brush_held(child,&mut state,&registry).is_none());
    assert_eq!(state.inventory.held().unwrap().durability,Some(64));
    println!("ARMADILLO_CHILD_BRUSH_QA_REFUSED durability=64 drops=0");
    println!("ARMADILLO_BREED_CODEC_OK v85=1 prior_v81=1 age_bytes=44 grow=24000 cooldown=6000 downgrade_exact=1 invalid=3");
}

#[test]
fn armadillos_in_love_do_not_birth_while_rolled(){
    use jogo_voxel::{breeding,mobs::{Mob,MobKind},math::IVec3,item::ITEM_SPIDER_EYE,block::GRASS};
    let mut world=World::new(117);
    for x in 4..=12{for z in 4..=12{world.set_block_quiet(IVec3::new(x,149,z),GRASS);}}
    let p=Vec3::new(8.5,150.,8.5);let q=p+Vec3::new(1.5,0.,0.);
    let mut mobs=vec![Mob::new(MobKind::Armadillo,p,901),Mob::new(MobKind::Armadillo,q,903)];
    for m in &mut mobs{assert!(breeding::feed(m,ITEM_SPIDER_EYE,0));}
    armadillo::update_threats(&mut mobs,&world,p,true,0.05);
    assert!(mobs.iter().all(Mob::armadillo_rolled));
    assert_eq!(breeding::tick(&mut mobs,&world,60),0);
    for _ in 0..80{armadillo::update_threats(&mut mobs,&world,p,false,0.05);}
    assert!(mobs.iter().all(|m|!m.armadillo_rolled()));
    assert_eq!(breeding::tick(&mut mobs,&world,140),1);assert_eq!(mobs.len(),3);
    assert_eq!(breeding::tick(&mut mobs,&world,141),0);
    println!("ARMADILLO_BREED_THREAT_OK rolled_births=0 clear_births=1 duplicates=0");
}

#[cfg(feature="qa-armadillo-threat-contract")]
#[test]
fn armadillo_undead_families_and_roll_eligibility(){
    use jogo_voxel::{mobs::{Mob,MobKind,MobState},math::IVec3,block::GRASS,vela_corda::LeashAnchor};
    let mut world=World::new(118);
    for x in 2..=13{for z in 2..=13{
        world.set_block_quiet(IVec3::new(x,149,z),GRASS);
        for y in 150..155{world.set_block_quiet(IVec3::new(x,y,z),jogo_voxel::block::AIR);}
    }}
    let p=Vec3::new(8.5,150.,8.5);let near=p+Vec3::new(2.,0.,0.);
    let fresh=||{let mut m=Mob::new(MobKind::Armadillo,p,901);assert!(m.select_armadillo_source_threat_qa());m};
    for kind in [MobKind::Zombie,MobKind::PigZombie,MobKind::Skeleton,MobKind::WitherSkeleton,
        MobKind::Husk,MobKind::Drowned,MobKind::ZombieVillager,MobKind::Stray,MobKind::Bogged,MobKind::Zoglin]{
        let mut mobs=vec![fresh(),Mob::new(kind,near,903)];
        armadillo::update_threats(&mut mobs,&world,p,false,0.05);
        assert!(mobs[0].armadillo_rolled(),"{kind:?}");
        mobs.pop();
        for _ in 0..79{armadillo::update_threats(&mut mobs,&world,p,false,0.05);}
        assert!(mobs[0].armadillo_rolled(),"{kind:?} clear tick79");
        armadillo::update_threats(&mut mobs,&world,p,false,0.05);
        assert!(!mobs[0].armadillo_rolled(),"{kind:?} clear tick80");
    }
    for kind in [MobKind::Creeper,MobKind::Spider,MobKind::CaveSpider,MobKind::Piglin,MobKind::Cow]{
        let mut mobs=vec![fresh(),Mob::new(kind,near,903)];
        armadillo::update_threats(&mut mobs,&world,p,false,0.05);
        assert!(!mobs[0].armadillo_rolled(),"{kind:?}");
    }
    let mut mobs=vec![fresh(),Mob::new(MobKind::Husk,near,903)];
    armadillo::update_threats(&mut mobs,&world,p,false,0.05);
    assert!(mobs[0].armadillo_rolled());
    mobs[0].leash=Some(LeashAnchor::Player);
    armadillo::update_threats(&mut mobs,&world,p,true,0.05);
    assert!(!mobs[0].armadillo_rolled());assert!(mobs[0].leash.is_some());
    mobs[0].leash=None;mobs[0].state=MobState::Flee;
    armadillo::update_threats(&mut mobs,&world,p,true,0.05);
    assert!(!mobs[0].armadillo_rolled());assert_eq!(mobs[0].state,MobState::Flee);
    mobs[0].state=MobState::Idle;mobs[0].pos.y+=2.;
    armadillo::update_threats(&mut mobs,&world,p,true,0.05);
    assert!(!mobs[0].armadillo_rolled());
    mobs[0].pos=p;world.set_block_quiet(p.block_pos(),jogo_voxel::block::WATER);
    armadillo::update_threats(&mut mobs,&world,p,true,0.05);
    assert!(!mobs[0].armadillo_rolled());
    world.set_block_quiet(p.block_pos(),jogo_voxel::block::AIR);
    armadillo::update_threats(&mut mobs,&world,p,true,0.05);
    assert!(mobs[0].armadillo_rolled());
    let r=armadillo::snapshot(&mobs,0);let encoded=armadillo::encode(&r).unwrap();
    assert_eq!(&encoded[..4],b"ARD1");assert_eq!(encoded.len(),46);
    let mut cold=vec![];assert!(armadillo::restore(&mut cold,&armadillo::decode(&encoded).unwrap(),0));
    assert!(cold[0].armadillo_rolled());assert_eq!(armadillo::snapshot(&cold,0),r);
    assert!(!cold[0].armadillo_source_threat_selected());
    let mut unmarked=vec![Mob::new(MobKind::Armadillo,p,909),Mob::new(MobKind::Husk,near,911)];
    armadillo::update_threats(&mut unmarked,&world,p,false,0.05);assert!(!unmarked[0].armadillo_rolled());
    assert!(!unmarked[1].select_armadillo_source_threat_qa());
    assert!(unmarked[0].select_armadillo_source_threat_qa());
    armadillo::update_threats(&mut unmarked,&world,p,false,0.05);assert!(unmarked[0].armadillo_rolled());
    println!("ARMADILLO_THREAT_CONTRACT_OK represented_undead=10 non_undead=5 clear_ticks=80 lead_refused=1 flee_refused=1 air_refused=1 water_refused=1 cold_codec_same=1 ordinary_unchanged=1 cold_marker_clear=1");
}

#[cfg(feature="qa-armadillo-source-shell")]
#[test]
fn armadillo_source_shell_actual_hurt_differential(){
    use jogo_voxel::{mobs::{Mob,MobKind},math::IVec3,block::GRASS};
    let mut w=World::new(120);
    for x in 4..=12{for z in 4..=12{w.set_block_quiet(IVec3::new(x,149,z),GRASS);for y in 150..154{w.set_block_quiet(IVec3::new(x,y,z),jogo_voxel::block::AIR);}}}
    let p=Vec3::new(8.5,150.,8.5);
    let fresh=|selected:bool|{
        let mut m=Mob::new(MobKind::Armadillo,p,901);
        if selected{assert!(m.select_armadillo_source_threat_qa());}
        m
    };
    for raw in [0.25,0.5,1.,1.5,2.,5.,9.]{
        let mut rows=vec![fresh(true),fresh(false)];
        armadillo::update_threats(&mut rows,&w,p,true,0.05);
        assert!(rows.iter().all(Mob::armadillo_rolled));
        let hp=rows[0].health;
        assert!(!rows[0].hurt(raw,Vec3::ZERO));assert!(!rows[1].hurt(raw,Vec3::ZERO));
        assert_eq!(rows[0].health.to_bits(),(hp-((raw-1.)/2.).max(0.)).to_bits());
        assert_eq!(rows[1].health.to_bits(),(hp-raw).to_bits());
        // Unrolled selected body does not receive the shell adjustment.
        let mut open=fresh(true);assert!(!open.armadillo_rolled());assert!(!open.hurt(raw,Vec3::ZERO));
        assert_eq!(open.health.to_bits(),rows[1].health.to_bits());
    }
    let mut rows=vec![fresh(true)];armadillo::update_threats(&mut rows,&w,p,true,0.05);
    let hp=rows[0].health;rows[0].hurt(5.,Vec3::ZERO);
    assert_eq!(rows[0].health,hp-2.);
    let archived=armadillo::snapshot(&rows,0);let bytes=armadillo::encode(&archived).unwrap();
    let mut cold=vec![];assert!(armadillo::restore(&mut cold,&armadillo::decode(&bytes).unwrap(),0));
    assert!(!cold[0].armadillo_source_threat_selected());
    assert_eq!(armadillo::snapshot(&cold,0),archived);
    println!("ARMADILLO_SOURCE_SHELL_OK raw_cases=7 actual_hurt=1 weak_no_hp_loss=1 open_unchanged=1 ordinary_unchanged=1 cold_marker_clear=1");
}
