use jogo_voxel::save;
#[test]
fn normal_egg_acquisition_b3_prior_g81(){
    let root=std::path::PathBuf::from(std::env::var_os("TC_NORMAL_EGG_B3_EXPORT").unwrap());
    for name in ["ordinary-create.dvxl","ordinary-clean.dvxl"]{
        let raw=std::fs::read(root.join(name)).unwrap();
        let g=save::game_from_bytes(&raw).unwrap();assert_eq!(g.base_seed,197);assert_eq!(g.versao,u32::from_le_bytes(*b"OCC1"));
        let f=raw.len()-16;assert_eq!(&raw[f+4..f+8],b"NWC1");assert_eq!(&raw[f+8..f+12],b"OCCF");
        let n=u32::from_le_bytes(raw[f..f+4].try_into().unwrap())as usize;let start=f-n;assert!(n>=13);assert_eq!(&raw[start-4..start],b"NWCF");
        let p=g.player.as_ref().unwrap();assert!(!p.survival.inventory.slots.iter().flatten().any(|s|s.item.0==5001));
        assert!(!p.survival.offhand().is_some_and(|s|s.item.0==5001));
        for chest in g.chests.values(){assert!(!chest.slots.iter().flatten().any(|s|s.item.0==5001));}
        assert!(!g.world.drop_records().iter().any(|d|d.stack.item.0==5001));
    }
    println!("NORMAL_EGG_B3_PRIOR_G81_OK fresh_occupation_clock_and_clean2=1 no_cow_stock=1");
}
