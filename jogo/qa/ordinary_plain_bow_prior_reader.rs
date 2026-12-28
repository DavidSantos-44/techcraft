#[cfg(test)]
#[test]
fn ordinary_plain_bow_unscoped_reader_refuses_actual_witnesses(){
    let Some(dir)=std::env::var_os("TECHCRAFT_OBP_WITNESS") else{return};
    for file in ["zero.obp","zero.inner","marked.obp","marked.inner","marked.rowonly"] {
        let bytes=std::fs::read(std::path::Path::new(&dir).join(file)).unwrap();
        assert!(game_from_bytes(&bytes).is_err(),"{file} admitted without private scope");
    }
    let bytes=std::fs::read(std::path::Path::new(&dir).join("legacy.dvxl")).unwrap();
    let g=game_from_bytes(&bytes).unwrap();assert_eq!(g.base_seed,82820602);
    let (f,c,t,e,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
    let ex=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:None,village:None,endgame:Some(&g.endgame),structures:None,brewing:None,wither:None,beacons:None};
    assert_eq!(game_to_bytes_dimensions(g.base_seed,&g.world,g.player.as_ref(),&ex,&[]),bytes);
    println!("ORDINARY_PLAIN_BOW_UNSCOPED_REFUSES_OK five_real_witnesses=5 row_only=1 legacy_exact=1");
}
