//! Sala descartável: o último cristal natural mirado a partir da plataforma do End.
use jogo_voxel::{
    block::{AIR, END_CRYSTAL},
    chunk::ChunkPos,
    dimension::Dimension,
    endgame::{crystal_positions, EndgameState, FINAL_ARRIVAL},
    item::{ItemRegistry, ItemStack, ITEM_ARROW, ITEM_BOW},
    math::{IVec3, Vec3},
    physics::Player,
    save::{load_game, save_game_dimensions, PlayerSave, SaveExtras},
    shell::create_world_entry,
    survival::{GameMode, SurvivalState},
    world::World,
};
use std::{collections::HashMap, path::PathBuf};

const SEED: u64 = 91;

fn aim_for(world: &World, eye: Vec3, target: IVec3) -> Option<Vec3> {
    let rel = Vec3::new(
        target.x as f32 + 0.5,
        target.y as f32 + 0.5,
        target.z as f32 + 0.5,
    ) - eye;
    let velocity = |t: f32| rel * t.recip() + Vec3::new(0., 6. * (t + 1. / 40.), 0.);
    let n = (6..=400).find(|i| velocity(*i as f32 * 0.01).length() <= 30.)?;
    let (mut lo, mut hi) = ((n - 1) as f32 * 0.01, n as f32 * 0.01);
    for _ in 0..16 {
        let m = (lo + hi) * 0.5;
        if velocity(m).length() > 30. {
            lo = m;
        } else {
            hi = m;
        }
    }
    let dir = velocity(hi).normalized();
    [20., 60., 180.]
        .into_iter()
        .all(|fps| {
            let dt: f32 = 1. / fps;
            let (mut p, mut v) = (eye, dir * 30.);
            (0..(fps * 5.) as usize)
                .find_map(|_| {
                    v.y -= 12. * dt;
                    let delta = v * dt;
                    let hit =
                        jogo_voxel::raycast::raycast_collision(world, p, delta, delta.length());
                    p = p + delta;
                    hit
                })
                .is_some_and(|h| h.block == target)
        })
        .then_some(dir)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let out = PathBuf::from(args.next().ok_or("dot_qa_cristal_flecha <pasta nova>")?);
    if args.next().is_some() {
        return Err("só um destino novo".into());
    }
    std::fs::create_dir(&out)?;
    let mut world = World::new_dimension(SEED, Dimension::Final);
    world.generate_area(ChunkPos::new(1, 0), 3);
    let mut player = Player::new(FINAL_ARRIVAL);
    let crystals = crystal_positions();
    let (idx, crystal, dir) = crystals
        .into_iter()
        .enumerate()
        .find_map(|(i, c)| aim_for(&world, player.eye(), c).map(|d| (i, c, d)))
        .ok_or("nenhum cristal direto com margem nos 3 Hz simulados")?;
    player.yaw = (-dir.x).atan2(-dir.z);
    player.pitch = dir.y.atan2((dir.x * dir.x + dir.z * dir.z).sqrt());
    let mut endgame = EndgameState::default();
    for (i, c) in crystals.into_iter().enumerate() {
        if i != idx {
            world.set_block_quiet(c, AIR);
            endgame.break_crystal(i);
        }
    }
    endgame.ensure_boss();
    endgame.boss.as_mut().unwrap().health = 80.;
    assert_eq!(endgame.crystals_alive(), 1);
    assert_eq!(world.get_block(crystal), END_CRYSTAL);
    let registry = ItemRegistry::new();
    let mut state = SurvivalState::new();
    state.inventory.slots[0] = Some(ItemStack::new(&registry, ITEM_BOW, 1));
    state.inventory.slots[1] = Some(ItemStack::new(&registry, ITEM_ARROW, 8));
    let data = PlayerSave::new(
        FINAL_ARRIVAL,
        player.yaw,
        player.pitch,
        FINAL_ARRIVAL,
        state,
    );
    let ex = SaveExtras {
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
    let entry = create_world_entry(
        &out.join("mundos"),
        "QA Ultimo cristal com flecha",
        SEED,
        GameMode::Survival.name(),
    )?;
    save_game_dimensions(SEED, &world, &data, &ex, &[], &entry.save_path)?;
    let mut check = load_game(&entry.save_path)?;
    assert_eq!(check.player.as_ref(), Some(&data));
    assert_eq!(check.world.dimension, Dimension::Final);
    assert_eq!(check.endgame.crystals_alive(), 1);
    check.world.generate_area(ChunkPos::new(1, 0), 3);
    assert_eq!(check.world.get_block(crystal), END_CRYSTAL);
    assert!(aim_for(&check.world, player.eye(), crystal).is_some());
    std::fs::write(out.join("LEIA-TESTE.txt"),concat!(
        "Mundo descartável de Sobrevivência: QA Ultimo cristal com flecha.\n",
        "1. Não mexa na mira ou no personagem. Segure botão direito até o arco esticar totalmente e solte.\n",
        "2. O último cristal deve explodir e sumir. O Dragão não deve continuar a se curar do cristal. Não é preciso lutar com ele.\n",
        "3. Se quiser, salve e reabra: o cristal deve continuar ausente.\n"
    ))?;
    println!("QA reaberta: cristal {idx} em {crystal:?}, mira calculada e colisão validada em 20/60/180 Hz simulados.");
    Ok(())
}
