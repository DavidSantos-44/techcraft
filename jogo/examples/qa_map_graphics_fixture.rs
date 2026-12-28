// Writes only to stdout; the CI harness creates its own disposable file.
fn main(){use std::io::Write;assert!(std::env::args_os().len()==1);std::io::stdout().lock().write_all(&jogo_voxel::launch_root::map_graphics::fixture_bytes()).unwrap();}
