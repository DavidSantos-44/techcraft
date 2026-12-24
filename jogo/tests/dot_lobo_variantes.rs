use jogo_voxel::{wolf_variant::{WolfVariant as V,WolfSkin as S},dye_palette::DyeColor as C,biome::Biome,
    world::World,save,wolf::{self,WolfRecord},math::Vec3};
#[test]
fn nine_variants_rules_and_exact_legacy_save(){
    assert_eq!(V::natural(Biome::Forest),Some(V::Woods));
    assert_eq!(V::natural(Biome::SnowyTaiga),Some(V::Ashen));
    for b in [Biome::Plains,Biome::DarkForest,Biome::Desert,Biome::Jungle,Biome::Savanna,Biome::Ocean,
        Biome::DeepOcean,Biome::Beach,Biome::River,Biome::Lake,Biome::Mountains]{assert_eq!(V::natural(b),None);}
    assert_eq!(V::summoned(Biome::Jungle),Some(V::Rusty));assert_eq!(V::summoned(Biome::Savanna),Some(V::Spotted));
    assert_eq!(V::Snowy.pack(),(1,1));assert_eq!(V::Spotted.pack(),(4,8));assert_eq!(V::Black.pack(),(2,4));
    let mut layers=std::collections::HashSet::new();
    for variant in V::ALL{
        assert!(layers.insert(variant.entity_layer(S::Wild,C::Red)));
        assert!(layers.insert(variant.entity_layer(S::Angry,C::Red)));
        for color in C::ALL{assert!(layers.insert(variant.entity_layer(S::Tame,color)));}
    }
    assert_eq!(layers.len(),162);assert_eq!(layers.iter().copied().max(),Some(161));
    let base=WolfRecord{id:700,rng:9,pos:Vec3::new(8.5,150.,8.5),yaw:0.,health:40.,anger:0.,tamed:true,sitting:true,collar:C::Red,variant:V::Pale,armor:None};
    let mut w=World::new(114);
    let mut old=Vec::new();
    for collar in C::ALL{
        assert!(w.set_wolf_records(&[WolfRecord{collar,..base}]));
        let bytes=save::game_to_bytes(&w,None,&std::collections::HashMap::new());
        assert_eq!(save::game_from_bytes(&bytes).unwrap().versao,if collar==C::Red{76}else{79});
        old.push(bytes);
    }
    for variant in V::ALL{for collar in C::ALL{
        let r=WolfRecord{variant,collar,..base};
        let data=wolf::encode(&[r]).unwrap();
        assert_eq!(data.len(),if variant==V::Pale{47}else{48});
        assert_eq!(wolf::decode(&data).unwrap(),vec![r]);
        assert!(w.set_wolf_records(&[r]));
        let bytes=save::game_to_bytes(&w,None,&std::collections::HashMap::new());
        let loaded=save::game_from_bytes(&bytes).unwrap();
        assert_eq!(loaded.versao,if variant!=V::Pale{82}else if collar!=C::Red{79}else{76});
        assert_eq!(loaded.world.wolf_records(),&[r]);
        assert!(w.set_wolf_records(&[WolfRecord{variant:V::Pale,..r}]));
        assert_eq!(save::game_to_bytes(&w,None,&std::collections::HashMap::new()),old[collar as usize]);
    }}
    let mut bad=wolf::encode(&[WolfRecord{variant:V::Woods,..base}]).unwrap();
    bad[47]=9;assert!(wolf::decode(&bad).is_none());bad[47]=0;assert!(wolf::decode(&bad).is_none());
    println!("WOLF_VARIANTS_CODEC_OK variants=9 colors=16 cases=144 layers=162 exact_biomes=2 summoned_extensions=2 downgrade=144 invalid=2");
}
