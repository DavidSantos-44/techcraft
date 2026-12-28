use jogo_voxel::{dimension::Dimension,save};
#[test]
fn ordinary_owner_checkpoint_readable_by_prior_exact_package(){
    let Some(root)=std::env::var_os("TC_OWNER_LIFECYCLE_EXPORT")else{return};
    let root=std::path::PathBuf::from(root);
    for (name,dim,eco) in [("ordinary.dvxl",Dimension::Infernal,false),("eco.dvxl",Dimension::Overworld,true)]{
        let raw=std::fs::read(root.join(name)).unwrap();
        let g=save::game_from_bytes(&raw).unwrap();
        assert_eq!(g.base_seed,197);assert_eq!(g.dimension,dim);
        assert_eq!(g.ecossistema.is_some(),eco);
        let overworld=if g.dimension==Dimension::Overworld{&g.world}else{&g.others.iter().find(|d|d.dimension==Dimension::Overworld).unwrap().world};
        let nether=if g.dimension==Dimension::Infernal{&g.world}else{&g.others.iter().find(|d|d.dimension==Dimension::Infernal).unwrap().world};
        let cow=overworld.farm_records();let pig=nether.farm_records();
        assert_eq!(cow.iter().filter(|r|r.id==81).count(),1);
        assert_eq!(pig.iter().filter(|r|r.id==83).count(),1);
        assert_eq!(overworld.horse_records().iter().filter(|r|r.id==81).count(),1);
    }
    println!("NORMAL_EGG_LIFECYCLE_PRIOR_READER_OK exact_G81=1 ordinary=1 dormant_ECO=1 native_owner_records=2 typed_horse_overlap=1");
}
