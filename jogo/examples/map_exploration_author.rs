// Disposable fixture author: writes only stdout, never opens a save path.
fn main(){use std::io::Write;let args:Vec<_>=std::env::args().skip(1).collect();assert_eq!(args.len(),1);let bytes=jogo_voxel::launch_root::map_runtime::app_exploration::author_witness(&args[0]).expect("validated MGE witness");std::io::stdout().lock().write_all(&bytes).unwrap();}
