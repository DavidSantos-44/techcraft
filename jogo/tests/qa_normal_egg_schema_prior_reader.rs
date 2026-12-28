use jogo_voxel::{save,farm_save};
#[test]
fn prior_exact_g81_ordinary_egg_schema_refusal(){
    let Some(root)=std::env::var_os("TC_NORMAL_EGG_SCHEMA_EXPORT") else{return};
    let root=std::path::PathBuf::from(root);
    let original=std::fs::read(root.join("old-positive.dvxl")).unwrap();
    let g=save::game_from_bytes(&original).unwrap();
    let (f,c,t,e,a)=(std::collections::HashMap::new(),std::collections::HashMap::new(),std::collections::HashMap::new(),std::collections::HashMap::new(),std::collections::HashMap::new());
    let e=save::SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let others:Vec<_>=g.others.iter().map(|d|(&d.world,&e)).collect();
    let old_writer=save::game_to_bytes_with_discoveries(g.base_seed,&g.world,g.player.as_ref().unwrap(),&e,&others,&g.weather,g.ecossistema.as_deref(),&g.recipe_discovery).unwrap();
    assert_eq!(original,old_writer,"prior ordinary writer bytes changed");
    for n in ["outer-live.dvxl","stripped-live.dvxl","outer-zero.dvxl","stripped-zero.dvxl","outer-empty.dvxl","stripped-empty.dvxl"]{
        let bytes=std::fs::read(root.join(n)).unwrap();assert!(save::game_from_bytes(&bytes).is_err(),"{n} was silently accepted");
    }
    assert!(farm_save::decode(&std::fs::read(root.join("tag13-only.bin")).unwrap()).is_err());
    println!("NORMAL_EGG_SCHEMA_PRIOR_OK exact_G81=1 ordinary_positive=1 prior_writer_byte_exact=1 outer_negative3=1 stripped_negative3=1 bare_tag13=1");
}
