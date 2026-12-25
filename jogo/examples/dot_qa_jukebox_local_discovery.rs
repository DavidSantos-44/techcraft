fn main(){
    let args:Vec<_>=std::env::args_os().skip(1).collect();
    assert_eq!(args.len(),1);
    if args[0]=="--off"||args[0]=="--missing"{
        assert!(jogo_voxel::vanilla_data::load().is_none());
        assert!(jogo_voxel::soundpack::discover_candidates().is_empty());
        if args[0]=="--off"{println!("JUKEBOX_LOCAL_OFF_OK data=1 sound=1");}
        else{println!("JUKEBOX_LOCAL_TAMPERED_PIN_REFUSED data=1 sound=1");}return;
    }
    jogo_voxel::render::local_discovery_probe(std::path::Path::new(&args[0])).unwrap();
}
