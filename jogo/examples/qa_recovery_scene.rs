fn main()->Result<(),String>{
    let mut args=std::env::args_os().skip(1);
    let root=std::path::PathBuf::from(args.next().ok_or("fresh absolute R destination required")?);
    if args.next().is_some(){return Err("one destination required".into());}
    jogo_voxel::render::recovery_room_prepare(&root)
}
