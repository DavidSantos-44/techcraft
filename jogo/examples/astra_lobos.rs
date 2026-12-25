//! Disposable scene, reusing the fenced clearing and camera from the wolf QA.
#[allow(dead_code)]
#[path = "dot_qa_lobo.rs"]
mod clearing;
use jogo_voxel::{
    math::Vec3,
    save::{load_game, save_game},
    shell::create_world_entry,
    survival::GameMode,
    wolf,
};
use std::{collections::HashMap, path::PathBuf};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = PathBuf::from(std::env::args_os().nth(1).ok_or("informe uma pasta nova")?);
    std::fs::create_dir(&root)?;
    let (mut world, player) = clearing::scene();
    let seed = world.wolf_records()[0];
    let mut rows = [seed; 3];
    rows[0].tamed = true;
    rows[0].sitting = true;
    rows[0].health = wolf::TAMED_HEALTH;
    rows[1].tamed = true;
    rows[1].health = wolf::TAMED_HEALTH;
    rows[1].pos = rows[1].pos + Vec3::new(-5., 0., -3.);
    rows[2].pos = rows[2].pos + Vec3::new(4., 0., -5.);
    rows[2].anger = 20.;
    for (i, row) in rows.iter_mut().enumerate() {
        row.id += i as u64;
        row.rng += i as u64;
        row.yaw = std::f32::consts::PI;
    }
    assert!(world.set_wolf_records(&rows));
    let entry = create_world_entry(
        &root.join("mundos"),
        "Astra lobos",
        clearing::SEED,
        GameMode::Survival.name(),
    )?;
    save_game(&world, &player, &HashMap::new(), &entry.save_path)?;
    let loaded = load_game(&entry.save_path)?;
    assert_eq!(loaded.world.wolf_records(), rows);
    let mut mobs = vec![];
    assert!(wolf::restore(&mut mobs, &rows));
    assert!(
        mobs[0].wolf_sitting()
            && mobs[1].wolf_tamed()
            && !mobs[1].wolf_sitting()
            && mobs[2].wolf_angered()
    );
    println!("{} v{}", entry.save_path.display(), loaded.versao);
    Ok(())
}
