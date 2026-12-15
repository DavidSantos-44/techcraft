//! Dois saves sintéticos posicionam a câmera em torres naturais, sem gravar blocos.
use jogo_voxel::{
    chunk::ChunkPos,
    dimension::Dimension,
    endgame::{blaze_spawner_positions, infernal_fortress_center},
    item::{ItemRegistry, ItemStack, ITEM_IRON_SWORD, ITEM_SHIELD},
    math::Vec3,
    mobs::{MobKind, Spawner},
    save::{load_game, save_game_dimensions, PlayerSave, SaveExtras},
    shell::create_world_entry,
    survival::{GameMode, SurvivalState},
    world::World,
};
use std::{collections::HashMap, path::PathBuf};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let out = PathBuf::from(args.next().ok_or("dot_qa_blaze_torres <diretório novo>")?);
    if args.next().is_some() {
        return Err("apenas um diretório novo".into());
    }
    std::fs::create_dir(&out)?;
    let seed = 91;
    let world = World::new_dimension(seed, Dimension::Infernal);
    let extras = SaveExtras {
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
    let registry = ItemRegistry::new();
    let center = infernal_fortress_center(world.seed);
    for (i, sp) in blaze_spawner_positions(center).into_iter().enumerate() {
        let label = if i == 0 {
            "QA 2 Gerador oeste"
        } else {
            "QA 1 Gerador leste"
        };
        let dx = if i == 0 { 2. } else { -2. };
        let pos = Vec3::new(sp.x as f32 + 0.5 + dx, sp.y as f32 - 1., sp.z as f32 + 0.5);
        let yaw = dx.signum() * std::f32::consts::FRAC_PI_2;
        let mut survival = SurvivalState::new();
        survival.inventory.slots[0] = Some(ItemStack::new(&registry, ITEM_IRON_SWORD, 1));
        survival
            .set_offhand(Some(ItemStack::new(&registry, ITEM_SHIELD, 1)), &registry)
            .unwrap();
        let player = PlayerSave::new(pos, yaw, 0.58, pos, survival);
        let entry =
            create_world_entry(&out.join("mundos"), label, seed, GameMode::Survival.name())?;
        save_game_dimensions(seed, &world, &player, &extras, &[], &entry.save_path)?;
        let mut reopened = load_game(&entry.save_path)?;
        assert_eq!(reopened.world.dimension, Dimension::Infernal);
        assert_eq!(reopened.player.as_ref(), Some(&player));
        reopened
            .world
            .generate_area(ChunkPos::from_world(center.x, center.z), 1);
        assert!(reopened.world.get_block(pos.block_pos()).is_air());
        assert!(reopened
            .world
            .is_solid((pos - Vec3::new(0., 1., 0.)).block_pos()));
        let mut spawner = Spawner::new(12345);
        let mobs = (0..80)
            .find_map(|_| {
                spawner
                    .tick_difficulty(&reopened.world, &[], pos, 0., 2., 12)
                    .filter(|m| m.kind == MobKind::Blaze)
            })
            .unwrap();
        assert_eq!(mobs.pos.block_pos().x, sp.x);
        println!("{label}: posição {pos:?}; blaze nasceu na torre {sp:?}");
    }
    std::fs::write(out.join("LEIA-TESTE.txt"),concat!(
        "Dois mundos descartáveis de Sobrevivência no Nether (não use Pacífico).\n",
        "1. Abra QA 1 Gerador leste. Já está dentro da torre, a dois blocos do gerador. Aguarde: o Blaze deve nascer nesta torre, não só na torre do outro lado.\n",
        "2. Abra QA 2 Gerador oeste e faça o mesmo. A espada e o escudo estão disponíveis para testar o combate, se quiser.\n",
        "Os mundos usam a fortaleza gerada pela seed 91; nenhum bloco foi alterado.\n"
    ))?;
    Ok(())
}
