use jogo_voxel::{
    block::FINAL_FRAME,
    chunk::ChunkPos,
    endgame::{final_frame_positions, final_portal_eye_count, insert_eye, stronghold_centers},
    item::{ItemRegistry, ItemStack, ITEM_EYE_OF_ENDER, ITEM_IRON_INGOT},
    math::{IVec3, Vec3},
    physics::Player,
    raycast::raycast,
    save::{load_game, save_game, PlayerSave},
    shell::create_world_entry,
    survival::{GameMode, SurvivalState},
    world::World,
};
use std::{collections::HashMap, path::PathBuf};
const SEED: u64 = 91;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let out = PathBuf::from(args.next().ok_or("dot_qa_entrada_end <pasta nova>")?);
    if args.next().is_some() {
        return Err("só um destino novo".into());
    }
    std::fs::create_dir(&out)?;
    let c = stronghold_centers(SEED)[0];
    let mut world = World::new(SEED);
    world.generate_area(ChunkPos::from_world(c.x, c.z), 1);
    let frames = final_frame_positions(c);
    let last = IVec3::new(c.x, c.y + 2, c.z + 2);
    if world.get_block(last) != FINAL_FRAME {
        world.set_block_quiet(last, FINAL_FRAME);
    }
    for p in frames {
        if p != last && world.get_block(p) == FINAL_FRAME {
            assert!(insert_eye(&mut world, p).is_some());
        }
    }
    assert_eq!(final_portal_eye_count(&world, c), 11);
    let feet = Vec3::new(c.x as f32 + 0.5, c.y as f32 + 2.8125, c.z as f32 - 1.5);
    let mut player = Player::new(feet);
    player.yaw = std::f32::consts::PI;
    player.pitch = ((last.y as f32 + 0.5 - player.eye().y) / 4.).atan();
    let reg = ItemRegistry::new();
    let mut state = SurvivalState::new();
    state.inventory.slots[0] = Some(ItemStack::new(&reg, ITEM_EYE_OF_ENDER, 1));
    state.inventory.slots[1] = Some(ItemStack::new(&reg, ITEM_IRON_INGOT, 7));
    let data = PlayerSave::new(feet, player.yaw, player.pitch, feet, state);
    let entry = create_world_entry(
        &out.join("mundos"),
        "QA Ultimo olho e entrada no End",
        SEED,
        GameMode::Survival.name(),
    )?;
    save_game(&world, &data, &HashMap::new(), &entry.save_path)?;
    let mut check = load_game(&entry.save_path)?;
    assert_eq!(check.player.as_ref(), Some(&data));
    check.world.generate_area(ChunkPos::from_world(c.x, c.z), 1);
    let hit = raycast(&check.world, player.eye(), player.look_dir(), 6.).unwrap();
    assert_eq!((hit.block, hit.id), (last, FINAL_FRAME));
    assert_eq!(final_portal_eye_count(&check.world, c), 11);
    assert!(insert_eye(&mut check.world, hit.block).unwrap().activated);
    std::fs::write(out.join("LEIA-TESTE.txt"),concat!(
        "Mundo descartável de Sobrevivência: QA Ultimo olho e entrada no End.\n",
        "1. Sem mover a câmera, clique direito uma vez. O último olho desaparece da barra e o portal acende.\n",
        "2. Dê um passo para a frente com W e solte quando aparecer a tela de viagem. Você deve entrar sem ficar esperando em cima do portal nem cair na lava.\n",
        "3. Confira a chegada na plataforma de pedra do End com bordas de obsidiana com os 7 ferros na barra. Não é necessário lutar com o Dragão.\n"
    ))?;
    println!("QA reabriu com 11 olhos e mira no último {last:?}; 12º ativou a lâmina.");
    Ok(())
}
