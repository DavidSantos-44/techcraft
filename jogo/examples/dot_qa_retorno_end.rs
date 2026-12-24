use jogo_voxel::{
    chunk::ChunkPos,
    dimension::Dimension,
    endgame::{build_exit_portal, dragon_victory_orbs, player_in_final_portal, EndgameState, DRAGON_XP, FINAL_ISLAND_TOP_Y},
    generation::find_dry_spawn,
    item::{ItemRegistry, ItemStack, ITEM_IRON_INGOT},
    math::Vec3,
    save::{load_game, save_game_dimensions, PlayerSave, SaveExtras},
    shell::create_world_entry,
    survival::{GameMode, SurvivalState},
    world::World,
};
use std::{collections::HashMap, path::PathBuf};

const SEED: u64 = 91;
const TITLE: &str = "QA Recompensa e saída do End";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let out = PathBuf::from(args.next().ok_or("dot_qa_retorno_end <pasta nova>")?);
    if args.next().is_some() {
        return Err("só um destino novo".into());
    }
    std::fs::create_dir(&out)?;
    let mut world = World::new_dimension(SEED, Dimension::Final);
    world.generate_area(ChunkPos::new(0, 0), 1);
    build_exit_portal(&mut world);
    world.set_orb_records(&dragon_victory_orbs()).map_err(|e| format!("orbes inválidos: {e:?}"))?;
    let endgame = EndgameState { boss_defeated: true, exit_portal_built: true, ..EndgameState::default() };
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
    let reg = ItemRegistry::new();
    survival.inventory.slots[0] = Some(ItemStack::new(&reg, ITEM_IRON_INGOT, 7));
    let (x, y, z) = find_dry_spawn(SEED).ok_or("sem spawn seco")?;
    let spawn = Vec3::new(x as f32 + 0.5, y as f32, z as f32 + 0.5);
    let feet = Vec3::new(1.5, FINAL_ISLAND_TOP_Y as f32 + 1.0, 2.5);
    let p = PlayerSave::new(feet, 0.0, -0.24, spawn, survival);
    let entry = create_world_entry(&out.join("mundos"), TITLE, SEED, GameMode::Survival.name())?;
    save_game_dimensions(SEED, &world, &p, &extras, &[], &entry.save_path)?;
    let restored = load_game(&entry.save_path)?;
    assert_eq!(restored.world.dimension, Dimension::Final);
    assert_eq!(restored.player.as_ref(), Some(&p));
    assert!(restored.endgame.boss_defeated && restored.endgame.exit_portal_built);
    assert!(!player_in_final_portal(&restored.world, feet));
    assert_eq!(restored.world.orb_records().iter().map(|o| o.amount).sum::<u32>(), DRAGON_XP);
    assert!(restored.world.orb_records().iter().all(|o| o.pos.y > feet.y));
    assert!(player_in_final_portal(&restored.world, feet + Vec3::new(0.0, 0.0, -1.0)));
    std::fs::write(out.join("LEIA-TESTE.txt"), concat!(
        "Abra QA Recompensa e saída do End. Você já começa no anel da saída, após a luta.\n",
        "1. Fique parado até pegar XP.\n",
        "2. Sem mexer na mira, avance com W para entrar no portal.\n",
        "3. No mundo principal, confira o XP e os 7 ferros que estavam na barra.\n"
    ))?;
    println!("Cena reabriu com recompensa, portal ativo e 7 ferros.");
    Ok(())
}
