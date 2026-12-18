//! Gate isolado: antecipa o planejamento de mundos novos sem ativá-lo
//! no menu ou criar/alterar saves. Entrada local ou sintética.
use std::path::PathBuf;
use jogo_voxel::{dimension::Dimension, end_city::load_baked_catalog,
    end_city_scene::{ship_progression::verify_new_world_ship, EndCityWorkerPlan}};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let local = PathBuf::from(args.next().ok_or("use <JAR local> <seed inicial> <quantidade até 64>")?);
    let from: u64 = args.next().ok_or("seed inicial ausente")?.to_string_lossy().parse()?;
    let count: u64 = args.next().ok_or("quantidade ausente")?.to_string_lossy().parse()?;
    if !(1..=64).contains(&count) || args.next().is_some() { return Err("argumentos inválidos".into()); }
    let cat = load_baked_catalog(&local)?;
    let mut passed = 0;
    for seed in from..from.checked_add(count).ok_or("overflow da seed")? {
        match verify_new_world_ship(seed, &cat) {
            Ok(plan) => {
                assert!(plan.ship_rewards_only());
                assert!(EndCityWorkerPlan::from_persisted_bytes(&plan.to_persisted_bytes().unwrap(),
                    Dimension::Final.seed_for(seed)).is_ok());
                passed += 1;
                println!("END_PLAN_OK seed={seed}");
            }
            Err(err) => eprintln!("END_KEEP_LEGACY seed={seed}: {err}"),
        }
    }
    println!("END_PLAN_SUMMARY verificados={passed} amostra={count}");
    if passed == 0 { return Err("nenhuma seed passou; não ativar o plano".into()); }
    Ok(())
}
