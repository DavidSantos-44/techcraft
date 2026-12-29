// Disposable witness author/inspector. No path argument or filesystem writes.
fn main(){use std::io::{Read,Write};let args:Vec<_>=std::env::args().skip(1).collect();assert!(args.len()==1||args.len()==2&&args[0]=="inspect");
 let bytes=if args.len()==1{jogo_voxel::launch_root::map_runtime::app_live_craft::author_witness(&args[0])}else{let mut bytes=Vec::new();std::io::stdin().lock().take(64*1024*1024+1).read_to_end(&mut bytes).unwrap();jogo_voxel::launch_root::map_runtime::app_live_craft::inspect_witness(&args[1],&bytes)}.expect("validated MLC witness");
 std::io::stdout().lock().write_all(&bytes).unwrap();}
