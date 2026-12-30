use std::{path::Path,io::Write};
fn main(){
    let args=std::env::args().skip(1).collect::<Vec<_>>();
    let result=match args.as_slice(){
        [kind,w] if kind=="initial"=>jogo_voxel::launch_root::cartography_table_native::zoom::author_initial(Path::new(w)),
        [kind,w,p]=>jogo_voxel::launch_root::cartography_table_native::zoom::inspect(kind,Path::new(w),Path::new(p)),
        _=>Err("MCZ author usage: initial exact-native-MCD-B OR native/marked exact-native-MCD-B actual-MCZ".into())
    };
    match result{Ok(bytes)=>std::io::stdout().lock().write_all(&bytes).unwrap(),Err(e)=>{eprintln!("MCZ_AUTHOR_REFUSED {e}");std::process::exit(1);}}
}
