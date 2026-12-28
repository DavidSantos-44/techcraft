
#[test]
fn ordinary_plain_bow_previous_scoped_schema1_exact_schema2_refused(){
    let dir=std::env::var_os("TECHCRAFT_OBP_WITNESS").expect("actual witnesses");
    let dir=std::path::Path::new(&dir);
    for name in ["zero.obp","marked.obp"]{
        let bytes=std::fs::read(dir.join(name)).unwrap();
        let g=open_scoped(&bytes).unwrap();assert!(g.world.ordinary_plain_bow_owner);
        let(f,c,t,e,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
        let ex=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:None,village:None,endgame:Some(&g.endgame),structures:None,brewing:None,wither:None,beacons:None};
        assert_eq!(game_to_bytes_dimensions(g.base_seed,&g.world,g.player.as_ref(),&ex,&[]),bytes);
        // Independent schema-byte refusal with an otherwise valid old
        // marked chain and CRC; no new outer/inner scope needed to reject.
        let mut bad=bytes.clone();let n=bad.len()-4;let f=n-12;
        let size=u32::from_le_bytes(bad[f..f+4].try_into().unwrap())as usize;
        bad[f-size]=2;let crc=crc32(&bad[..n]).to_le_bytes();bad[n..].copy_from_slice(&crc);
        assert!(open_scoped(&bad).is_err());
    }
    for name in ["alz.obp","alz.inner","msr.obp","msr.inner","both.obp","both.inner","both-zero.obp","both-zero.inner"]{
        let bytes=std::fs::read(dir.join(name)).unwrap();assert!(open_scoped(&bytes).is_err(),"{name}");
        assert!(game_from_bytes(&bytes).is_err());
    }
    println!("ORDINARY_PLAIN_BOW_PREVIOUS_SCOPED_OK schema1_exact=2 schema2_full_stripped_refused=8 schema_byte_refused=2");
}
