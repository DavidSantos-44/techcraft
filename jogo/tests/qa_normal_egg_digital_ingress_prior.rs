use jogo_voxel::save;
#[test]
fn normal_egg_digital_ingress_b3a_prior_g81(){
    let root=std::path::PathBuf::from(std::env::var_os("TC_NORMAL_EGG_B3A_EXPORT").unwrap());
    for name in ["ordinary-create.dvxl","ordinary-clean-digital.dvxl"]{
        let raw=std::fs::read(root.join(name)).unwrap();
        let g=save::game_from_bytes(&raw).unwrap();assert_eq!(g.base_seed,197);assert_eq!(g.versao,u32::from_le_bytes(*b"OCC1"));
        let f=raw.len()-16;assert_eq!(&raw[f+4..f+8],b"NWC1");assert_eq!(&raw[f+8..f+12],b"OCCF");
        let n=u32::from_le_bytes(raw[f..f+4].try_into().unwrap())as usize;let start=f-n;assert!(n>=13);assert_eq!(&raw[start-4..start],b"NWCF");
        let p=g.player.as_ref().unwrap();assert!(!p.survival.inventory.slots.iter().flatten().any(|s|s.item.0==5001));assert!(!p.survival.offhand().is_some_and(|s|s.item.0==5001));
        assert!(!g.chests.values().flat_map(|c|c.slots.iter().flatten()).any(|s|s.item.0==5001));assert!(!g.world.drop_records().iter().any(|d|d.stack.item.0==5001));
        assert!(g.tech.digital.drives.values().all(|d|d.cells.iter().all(|c|c.contents.keys().all(|i|i.0!=5001))));
        assert!(g.tech.digital.interfaces.values().all(|d|d.buffer.is_none_or(|s|s.item.0!=5001)));
        assert!(g.tech.digital.cpus.values().all(|c|c.job.is_none()&&c.patterns.iter().all(|p|p.output.0!=5001&&p.inputs.iter().all(|(i,_)|i.0!=5001))));
        if name=="ordinary-clean-digital.dvxl"{
            assert_eq!(g.tech.digital.drives.len(),1);
            let cells=&g.tech.digital.drives.values().next().unwrap().cells;
            assert_eq!(cells.iter().map(|c|c.count(jogo_voxel::item::ITEM_STONE)).sum::<u32>(),8);
            assert_eq!(cells.iter().map(|c|c.count(jogo_voxel::item::ITEM_LOG)).sum::<u32>(),63);
        }
    }
    println!("NORMAL_EGG_B3A_PRIOR_G81_OK ordinary_fresh_clean2=1 no_egg_aggregate_or_stock=1 non_egg_cell_stone8_log63=1");
}
