//! Consulta sem escrita: encontra seed de teste para o catálogo local.
use std::path::PathBuf;
fn main() -> Result<(), String> {
    let mut args = std::env::args_os().skip(1);
    let path = PathBuf::from(args.next().ok_or("Indique o JAR local do Minecraft Java")?);
    if args.next().is_some() { return Err("Informe só o caminho do JAR".into()); }
    let catalog = jogo_voxel::end_city::load_baked_catalog(&path)?;
    for seed in 81..=104 {
        if jogo_voxel::generation::find_dry_spawn(seed).is_some()
            && jogo_voxel::end_city_scene::ship_progression::verify_new_world_ship(seed,&catalog).is_ok()
        {
            println!("END_QA_SEED={seed}");
            return Ok(());
        }
    }
    Err("Nenhuma das 24 seeds tem uma rota confirmada neste catálogo Java local.".into())
}
