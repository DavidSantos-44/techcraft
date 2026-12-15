//! Bancada descartável na mesma chegada natural usada pelo portal do End.
use jogo_voxel::{
    chunk::ChunkPos,
    dimension::Dimension,
    endgame::{ray_hit_aabb, update_dragon, DragonBoss, FINAL_ARRIVAL},
    physics::Player,
    raycast::raycast_collision,
    save::{load_game, save_game_dimensions, PlayerSave, SaveExtras},
    shell::create_world_entry,
    survival::{GameMode, SurvivalState},
    world::World,
};
use std::{collections::HashMap, path::PathBuf};
const SEED: u64 = 91;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let out = PathBuf::from(args.next().ok_or("dot_qa_dragao_altura <diretório novo>")?);
    if args.next().is_some() {
        return Err("só um destino novo".into());
    }
    std::fs::create_dir(&out)?;
    let world = World::new_dimension(SEED, Dimension::Final);
    let mut player = Player::new(FINAL_ARRIVAL);
    let initial = DragonBoss::new();
    let d = initial.pos - player.eye();
    player.yaw = (-d.x).atan2(-d.z);
    player.pitch = d.y.atan2((d.x * d.x + d.z * d.z).sqrt());
    let entry = create_world_entry(
        &out.join("mundos"),
        "QA Voo inicial do Dragao no End",
        SEED,
        GameMode::Survival.name(),
    )?;
    let data = PlayerSave::new(
        FINAL_ARRIVAL,
        player.yaw,
        player.pitch,
        FINAL_ARRIVAL,
        SurvivalState::new(),
    );
    let ex = SaveExtras {
        furnaces: &HashMap::new(),
        chests: &HashMap::new(),
        button_timers: &HashMap::new(),
        enchanting: &HashMap::new(),
        anvils: &HashMap::new(),
        tech: None,
        village: None,
        endgame: None,
        structures: None,
        brewing: None,
        wither: None,
        beacons: None,
    };
    save_game_dimensions(SEED, &world, &data, &ex, &[], &entry.save_path)?;
    let mut reopened = load_game(&entry.save_path)?;
    assert_eq!(reopened.world.dimension, Dimension::Final);
    assert_eq!(reopened.player.as_ref(), Some(&data));
    assert!(
        reopened.endgame.boss.is_none(),
        "não pregrava um chefe posado"
    );
    reopened.world.generate_area(
        ChunkPos::from_world(FINAL_ARRIVAL.x as i32, FINAL_ARRIVAL.z as i32),
        2,
    );
    assert!(reopened.endgame.ensure_boss());
    let boss = reopened.endgame.boss.as_mut().unwrap();
    update_dragon(boss, 10, FINAL_ARRIVAL, true, 0.05);
    assert!(boss.pos.y > 170.);
    let hit = ray_hit_aabb(boss.aabb(), player.eye(), player.look_dir(), 48.).unwrap();
    assert!(raycast_collision(&reopened.world, player.eye(), player.look_dir(), hit).is_none());
    std::fs::write(out.join("LEIA-TESTE.txt"),concat!(
        "Mundo descartável de Sobrevivência: QA Voo inicial do Dragao no End.\n",
        "1. Abra e olhe para a ilha da plataforma de chegada. A câmera já aponta para onde o Dragão começa a voar.\n",
        "2. Veja o Dragão no céu logo no início e acompanhando a curva acima da ilha, em vez de sumir embaixo do chão. Não precisa lutar, disparar ou mudar de modo.\n"
    ))?;
    println!(
        "QA reabriu sem chefe pré-gravado; primeiro voo y={:.2}, mira livre da chegada natural.",
        boss.pos.y
    );
    Ok(())
}
