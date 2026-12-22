use jogo_voxel::{wolf::{self,WolfRecord},math::Vec3,mobs::MobKind,
    farm_save::FarmRecord,dye_palette::DyeColor,world::World,save};
#[test]
fn wolf_record_independent_legacy_and_colored_sheep(){
    let r=WolfRecord{id:701,rng:9,pos:Vec3::new(8.5,150.,8.5),yaw:0.,health:40.,anger:0.,tamed:true,sitting:true,armor:None};
    let wild=WolfRecord{id:703,rng:11,health:7.,anger:15.,tamed:false,sitting:false,..r};
    let rows=[r,wild];let encoded=wolf::encode(&rows).unwrap();assert_eq!(encoded.len(),6+41*2);
    assert_eq!(wolf::decode(&encoded).unwrap(),rows);
    assert!(wolf::encode(&[r,r]).is_none());assert!(wolf::encode(&[WolfRecord{sitting:true,..wild}]).is_none());
    let mut malformed=encoded.clone();malformed[46]|=0x80;assert!(wolf::decode(&malformed).is_none());
    let mut world=World::new(113);
    let sheep=FarmRecord{id:705,kind:MobKind::Sheep,pos:r.pos,yaw:0.,health:8.,juvenile_ticks:0,cooldown_ticks:0,
        sheared:false,wool_color:DyeColor::Blue,egg_seconds_left:None};
    world.set_farm_records(&[sheep]).unwrap();
    let legacy=save::game_to_bytes(&world,None,&std::collections::HashMap::new());
    assert_eq!(save::game_from_bytes(&legacy).unwrap().versao,58);
    assert!(world.set_wolf_records(&rows));let bytes=save::game_to_bytes(&world,None,&std::collections::HashMap::new());
    let restored=save::game_from_bytes(&bytes).unwrap();assert_eq!(restored.versao,76);
    assert_eq!(restored.world.wolf_records(),&rows);assert_eq!(restored.world.farm_records(),vec![sheep]);
    let mut mobs=Vec::new();assert!(wolf::restore(&mut mobs,&rows));assert_eq!(wolf::snapshot(&mobs),rows);
    assert!(world.set_wolf_records(&[]));
    assert_eq!(save::game_to_bytes(&world,None,&std::collections::HashMap::new()),legacy);
    println!("WOLF_SAVE_OK rows=2 row_bytes=41 v76=1 colored_v58=1 legacy_bytes=1 invalid=3");
}
