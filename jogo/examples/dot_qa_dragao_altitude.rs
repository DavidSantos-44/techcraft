use jogo_voxel::{
    chunk::ChunkPos,
    dimension::Dimension,
    endgame::{update_dragon, EndgameState, FINAL_ARRIVAL},
    math::Vec3,
    save::{load_game, save_game_dimensions, PlayerSave, SaveExtras},
    shell::create_world_entry,
    survival::{GameMode, SurvivalState},
    world::World,
};
use std::{collections::HashMap, path::PathBuf};

const SEED: u64 = 91;
const TITLE: &str = "QA Dragão do End";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let out = PathBuf::from(args.next().ok_or("dot_qa_dragao_altitude <pasta nova>")?);
    if args.next().is_some() {
        return Err("só um destino novo".into());
    }
    std::fs::create_dir(&out)?;
    let mut world = World::new_dimension(SEED, Dimension::Final);
    world.generate_area(ChunkPos::from_world(48, 0), 1);
    let mut endgame = EndgameState::default();
    assert!(endgame.ensure_boss());
    let boss = endgame.boss.as_mut().unwrap();
    boss.pos.y = 104.0; // Reprodução de um mundo salvo com a prévia anterior.
    let extras = SaveExtras {
        furnaces: &HashMap::new(),
        chests: &HashMap::new(),
        button_timers: &HashMap::new(),
        enchanting: &HashMap::new(),
        anvils: &HashMap::new(),
        tech: None,
        village: None,
        endgame: Some(&endgame),
        structures: None,
        brewing: None,
        wither: None,
        beacons: None,
    };
    let mut survival = SurvivalState::new();
    survival.mode = GameMode::Creative;
    let p = PlayerSave::new(FINAL_ARRIVAL, 1.38, 0.53, Vec3::new(0.5, 180.0, 0.5), survival);
    let entry = create_world_entry(&out.join("mundos"), TITLE, SEED, GameMode::Creative.name())?;
    save_game_dimensions(SEED, &world, &p, &extras, &[], &entry.save_path)?;
    let restored = load_game(&entry.save_path)?;
    assert_eq!(restored.world.dimension, Dimension::Final);
    assert_eq!(restored.player.as_ref(), Some(&p));
    let mut boss = restored.endgame.boss.unwrap();
    assert_eq!(boss.pos.y, 104.0);
    update_dragon(&mut boss, 10, FINAL_ARRIVAL, false, 0.05);
    assert!(boss.aabb().min.y > FINAL_ARRIVAL.y);
    std::fs::write(out.join("LEIA-TESTE.txt"), concat!(
        "Abra QA Dragão do End. Você já começa na plataforma, em Criativo.\n",
        "Olhe para cima e para o centro da ilha; veja o dragão completar uma volta.\n",
        "Ele pode descer na direção da plataforma, mas não deve sumir embaixo da ilha.\n"
    ))?;
    println!("QA do End abriu com dragão antigo em Y=104; a correção o trouxe a Y={}.", boss.pos.y);
    Ok(())
}
