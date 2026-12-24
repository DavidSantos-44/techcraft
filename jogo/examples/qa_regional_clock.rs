#[cfg(feature="qa-regional-clock-prototype")]
fn main(){
    use jogo_voxel::{launch_root,regional_clock_qa};
    let command=std::env::args().nth(1).unwrap_or_default();
    let result=launch_root::select_process().map_err(|e|format!("binding: {e:?}"))
        .and_then(|binding|launch_root::install_process_binding(&binding).map_err(|e|format!("binding: {e:?}")))
        .and_then(|_|regional_clock_qa::run_authenticated(&command).map_err(|e|format!("regional clock: {e:?}")));
    match result{Ok(report)=>println!("{report}"),Err(e)=>{eprintln!("REGIONAL_CLOCK_PROCESS_REFUSED {e}");std::process::exit(2);}}
}
#[cfg(not(feature="qa-regional-clock-prototype"))]
fn main(){eprintln!("REGIONAL_CLOCK_PROCESS_REFUSED feature off");std::process::exit(2);}
