//! Preparador descartável: somente uma pasta inédita, sem sessão normal.
#[cfg(feature="qa-native-end-procedural")]
fn main()->Result<(),Box<dyn std::error::Error>>{
    let mut args=std::env::args_os().skip(1);
    let root=std::path::PathBuf::from(args.next().ok_or("informe uma pasta nova e descartável")?);
    if args.next().is_some(){return Err("informe somente a pasta nova".into());}
    let entry=jogo_voxel::end_city::prepare_native_end_qa_save(&root,42)?;
    println!("NATIVE_END_PREPARED_SAVE_OK seed=42 mode=survival legacy_tombstones=8 path={}",entry.save_path.display());
    Ok(())
}
#[cfg(not(feature="qa-native-end-procedural"))]
fn main(){eprintln!("Necessário perfil experimental qa-native-end-procedural.");std::process::exit(2);}
