fn main()->Result<(),String>{
    let mut args=std::env::args_os().skip(1);
    let path=std::path::PathBuf::from(args.next().ok_or("local JAR path required")?);
    if args.next().is_some(){return Err("one local JAR only".into());}
    let p=jogo_voxel::vanilla_data::end_city_region_catalog_from_local(&path)?;
    println!("END_CITY_LOCAL_CATALOG_OK spacing={} separation={} salt={} spread={:?}",p.spacing,p.separation,p.salt,p.spread);
    Ok(())
}
