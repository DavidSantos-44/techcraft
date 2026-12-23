//! Processo QA descartável S3: cria ou reabre um único envelope SPR3.
fn main(){
    let args:Vec<_>=std::env::args().skip(1).collect();
    if args.len()!=3{eprintln!("uso: create|restore|create-full|restore-full|advance-full|abort-advance-full|restore-advanced seed world_id_hex");std::process::exit(2);}
    let (Ok(seed),Ok(world))=(args[1].parse::<u64>(),u128::from_str_radix(&args[2],16))else{std::process::exit(2);};
    if let Err(e)=jogo_voxel::spring_runtime_session::run_persistence_probe(seed,world,&args[0]){
        eprintln!("SPRING_S3_PROCESS_REFUSED {e}");std::process::exit(1);
    }
}
