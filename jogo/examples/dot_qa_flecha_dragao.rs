//! Bancada descartável: o Dragão mantém o voo natural, restando o último golpe.
use jogo_voxel::{
    block::AIR,
    bow::{step_player_arrow_with_dragon, ArrowEvent},
    chunk::ChunkPos,
    dimension::Dimension,
    endgame::{
        crystal_positions, update_dragon, DragonBoss, EndgameState, Projectile, ProjectileKind,
        FINAL_ARRIVAL,
    },
    item::{ItemRegistry, ItemStack, ITEM_ARROW, ITEM_BOW},
    math::Vec3,
    physics::Player,
    save::{load_game, save_game_dimensions, PlayerSave, SaveExtras},
    shell::create_world_entry,
    survival::{GameMode, SurvivalState},
    world::World,
};
use std::{collections::HashMap, path::PathBuf};
const SEED: u64 = 91;
const DT: f32 = 0.05;

fn clear_trajectory(world: &World, eye: Vec3, initial: DragonBoss) -> Option<usize> {
    let mut prediction = initial;
    for n in 1..=60 {
        update_dragon(&mut prediction, 0, FINAL_ARRIVAL, false, DT);
        let t = n as f32 * DT;
        let v = (prediction.pos - eye) * t.recip() + Vec3::new(0., 6. * (t + DT), 0.);
        if (v.length() - 30.).abs() > 4. {
            continue;
        }
        let mut p = Projectile::new(ProjectileKind::PlayerArrow, eye, v.normalized() * 30., 9.);
        let mut flying = initial;
        for tick in 1..=60 {
            update_dragon(&mut flying, 0, FINAL_ARRIVAL, false, DT);
            match step_player_arrow_with_dragon(&mut p, world, &[], Some(&flying), DT) {
                ArrowEvent::HitDragon { damage } if damage == 9. => return Some(tick),
                ArrowEvent::Flying => {}
                _ => break,
            }
        }
    }
    None
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let out = PathBuf::from(args.next().ok_or("dot_qa_flecha_dragao <pasta nova>")?);
    if args.next().is_some() {
        return Err("só um destino novo".into());
    }
    std::fs::create_dir(&out)?;
    let mut w = World::new_dimension(SEED, Dimension::Final);
    w.generate_area(ChunkPos::new(1, 0), 3);
    let mut state = EndgameState::default();
    for (i, p) in crystal_positions().into_iter().enumerate() {
        w.set_block_quiet(p, AIR);
        state.break_crystal(i);
    }
    state.ensure_boss();
    state.boss.as_mut().unwrap().health = 9.;
    let mut player = Player::new(FINAL_ARRIVAL);
    let d = state.boss.unwrap().pos - player.eye();
    player.yaw = (-d.x).atan2(-d.z);
    player.pitch = d.y.atan2((d.x * d.x + d.z * d.z).sqrt());
    let reg = ItemRegistry::new();
    let mut survival = SurvivalState::new();
    survival.inventory.slots[0] = Some(ItemStack::new(&reg, ITEM_BOW, 1));
    survival.inventory.slots[1] = Some(ItemStack::new(&reg, ITEM_ARROW, 32));
    let saved = PlayerSave::new(
        FINAL_ARRIVAL,
        player.yaw,
        player.pitch,
        FINAL_ARRIVAL,
        survival,
    );
    let extras = SaveExtras {
        furnaces: &HashMap::new(),
        chests: &HashMap::new(),
        button_timers: &HashMap::new(),
        enchanting: &HashMap::new(),
        anvils: &HashMap::new(),
        tech: None,
        village: None,
        endgame: Some(&state),
        structures: None,
        brewing: None,
        wither: None,
        beacons: None,
    };
    let entry = create_world_entry(
        &out.join("mundos"),
        "QA Flecha no Dragao em voo",
        SEED,
        GameMode::Survival.name(),
    )?;
    save_game_dimensions(SEED, &w, &saved, &extras, &[], &entry.save_path)?;
    let mut reopened = load_game(&entry.save_path)?;
    reopened.world.generate_area(ChunkPos::new(1, 0), 3);
    assert_eq!(reopened.player.as_ref(), Some(&saved));
    assert_eq!(reopened.world.dimension, Dimension::Final);
    assert_eq!(reopened.endgame.crystals_alive(), 0);
    assert!(!reopened.endgame.exit_portal_built);
    let mut boss = reopened.endgame.boss.unwrap();
    assert_eq!(boss.health, 9.);
    assert_eq!(boss.pos, DragonBoss::new().pos);
    for _ in 0..20 {
        update_dragon(&mut boss, 0, FINAL_ARRIVAL, false, DT);
    }
    let steps = clear_trajectory(&reopened.world, player.eye(), boss)
        .ok_or("a mira inicial é alcançável com arco de carga cheia")?;
    std::fs::write(out.join("LEIA-TESTE.txt"),concat!(
        "Mundo descartável de Sobrevivência: QA Flecha no Dragao em voo.\n",
        "1. Você já está na plataforma com arco e flechas. O Dragão voa normalmente, mas está ferido e sem cristais para curá-lo.\n",
        "2. Estique o arco até o fim, acompanhe o Dragão com a câmera e solte mirando um pouco à frente do voo. Evite atirar através de um pilar.\n",
        "3. Uma flecha de carga completa que acertar deve derrotá-lo e abrir a saída no centro da ilha. Não é necessário lutar com espada.\n"
    ))?;
    println!("QA reabriu: Dragão voando, 9 HP sem cristais. Após 1s, trajetória alcançável da plataforma em {steps} passos simulados.");
    Ok(())
}
