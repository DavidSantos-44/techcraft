use jogo_voxel::{
    chunk::ChunkPos,
    dimension::Dimension,
    endgame::{crystal_positions, update_dragon, DragonBoss, DragonPhase, EndgameState},
    item::{ItemRegistry, ItemStack, ITEM_ARROW, ITEM_BOW, ITEM_IRON_SWORD},
    math::{IVec3, Vec3},
    save::{load_game, save_game_dimensions, PlayerSave, SaveExtras},
    shell::create_world_entry,
    survival::{GameMode, SurvivalState},
    world::World,
};
use std::{collections::HashMap, path::PathBuf};

const SEED: u64 = 91;
const TITLE: &str = "QA Pouso do dragão";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let out = PathBuf::from(args.next().ok_or("dot_qa_pouso_dragao <pasta nova>")?);
    if args.next().is_some() {
        return Err("só um destino novo".into());
    }
    std::fs::create_dir(&out)?;
    let mut world = World::new_dimension(SEED, Dimension::Final);
    world.generate_area(ChunkPos::new(0, 0), 3);
    let surface = (145..=165).rev()
        .find(|&y| world.is_solid(IVec3::new(0, y, 4))).ok_or("sem piso do teste")?;
    let feet = Vec3::new(0.5, (surface + 1) as f32, 4.5);
    for pos in crystal_positions() {
        world.set_block_quiet(pos, jogo_voxel::block::AIR);
    }
    let mut endgame = EndgameState::default();
    assert!(endgame.ensure_boss());
    endgame.crystal_mask = 0;
    let boss = endgame.boss.as_mut().unwrap();
    *boss = DragonBoss::new();
    boss.pos = Vec3::new(0.5, 172.0, -2.0);
    boss.vel = Vec3::ZERO;
    boss.phase = DragonPhase::Approach;
    boss.phase_timer = 8.0;
    boss.age = 17.0;
    boss.health = 100.0;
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
    let items = ItemRegistry::new();
    survival.inventory.slots[0] = Some(ItemStack::new(&items, ITEM_BOW, 1));
    survival.inventory.slots[1] = Some(ItemStack::new(&items, ITEM_IRON_SWORD, 1));
    survival.inventory.slots[2] = Some(ItemStack::new(&items, ITEM_ARROW, 16));
    let eye = jogo_voxel::physics::Player::new(feet).eye();
    let pitch = ((165.0 - eye.y) / 4.0).atan();
    let p = PlayerSave::new(feet, 0.0, pitch, Vec3::new(0.5, 180.0, 0.5), survival);
    let entry = create_world_entry(&out.join("mundos"), TITLE, SEED, GameMode::Survival.name())?;
    save_game_dimensions(SEED, &world, &p, &extras, &[], &entry.save_path)?;
    let restored = load_game(&entry.save_path)?;
    assert_eq!(restored.world.dimension, Dimension::Final);
    assert_eq!(restored.player.as_ref(), Some(&p));
    let mut boss = restored.endgame.boss.unwrap();
    assert_eq!(boss.phase, DragonPhase::Approach);
    for _ in 0..120 {
        update_dragon(&mut boss, 0, feet, false, 0.05);
        if boss.phase == DragonPhase::Perched { break; }
    }
    assert_eq!(boss.phase, DragonPhase::Perched);
    assert_eq!(boss.health, 100.0);
    std::fs::write(out.join("LEIA-TESTE.txt"), concat!(
        "Abra QA Pouso do dragão. Você começa em Sobrevivência, perto do centro da ilha.\n",
        "Espere parar sobre o centro. Sem mexer na mira, use o arco no slot 1. A flecha deve voltar, sem baixar a barra do chefe.\n",
        "Troque para a espada (slot 2) e ataque enquanto ele estiver parado. A barra deve baixar. Se decolar, aguarde a próxima descida.\n"
    ))?;
    println!("Cena reabriu em aproximação e pousou sem perder vida.");
    Ok(())
}
