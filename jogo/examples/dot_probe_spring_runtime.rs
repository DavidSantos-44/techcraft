//! Processo de prova, não é launcher do jogo.
fn main(){
    let mut args=std::env::args().skip(1);
    let Some(seed)=args.next().and_then(|x|x.parse::<u64>().ok())else{std::process::exit(2);};
    let abort=match args.next().as_deref(){None=>false,Some("--abort")=>true,_=>{std::process::exit(2)}};
    if args.next().is_some(){std::process::exit(2);}
    if let Err(e)=jogo_voxel::spring_runtime_session::run_process_probe(seed,abort){
        eprintln!("SPRING_S2_PROCESS_REFUSED {e:?}");std::process::exit(1);
    }
}
