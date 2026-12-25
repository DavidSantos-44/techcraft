fn main()->Result<(),String>{
    let mut args=std::env::args_os().skip(1);
    let root=std::path::PathBuf::from(args.next().ok_or("fresh absolute R destination required")?);
    if let Some(flag)=args.next(){
        if flag!="--echo-local"{return Err("expected --echo-local and local JAR".into());}
        let local=std::path::PathBuf::from(args.next().ok_or("missing local JAR")?);
        if args.next().is_some(){return Err("unexpected argument".into());}
        return jogo_voxel::render::recovery_echo_room_prepare(&root,&local);
    }
    jogo_voxel::render::recovery_room_prepare(&root)
}
