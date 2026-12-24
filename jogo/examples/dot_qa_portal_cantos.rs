//! Gera duas molduras 4x5 de Sobrevivência em saves descartáveis.
use std::{collections::HashMap, path::PathBuf};

use jogo_voxel::{
    block::{AIR, OBSIDIAN, STONE},
    chunk::ChunkPos,
    dimension::{ignite_portal, portal_frame_at, PortalAxis, PortalFrame},
    generation::generate_chunk,
    item::{ItemRegistry, ItemStack, ITEM_FLINT_AND_STEEL},
    math::{IVec3, Vec3},
    physics::Player,
    raycast::raycast_selection,
    save::{load_game, save_game, PlayerSave},
    shell::create_world_entry,
    survival::{GameMode, SurvivalState},
    world::World,
};

const SEED: u64 = 20261215;
const Y: i32 = 152;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let out = PathBuf::from(args.next().ok_or("dot_qa_portal_cantos <pasta nova>")?);
    if args.next().is_some() {
        return Err("só um destino novo".into());
    }
    std::fs::create_dir(&out)?;
    let worlds = out.join("mundos");
    for (axis, label) in [
        (PortalAxis::X, "QA 1 Portal X com cantos de pedra"),
        (PortalAxis::Z, "QA 2 Portal Z sem cantos"),
    ] {
        let cp = ChunkPos::new(0, 0);
        let mut world = World::new(SEED);
        world.insert_chunk(generate_chunk(SEED, cp));
        for x in 3..14 {
            for z in 3..14 {
                // Um bloco abaixo da base da moldura (inclusive cantos).
                world.set_block_quiet(IVec3::new(x, Y - 2, z), STONE);
                for y in Y - 1..=Y + 7 {
                    world.set_block_quiet(IVec3::new(x, y, z), AIR);
                }
            }
        }
        let frame = PortalFrame {
            axis,
            min: IVec3::new(8, Y, 8),
            width: 4,
            height: 5,
        };
        for i in 0..2 {
            for j in [-1, 3] {
                world.set_block_quiet(frame.interior_cell(i, j), OBSIDIAN);
            }
        }
        for j in 0..3 {
            for i in [-1, 2] {
                world.set_block_quiet(frame.interior_cell(i, j), OBSIDIAN);
            }
        }
        if axis == PortalAxis::X {
            for (i, j) in [(-1, -1), (2, -1), (-1, 3), (2, 3)] {
                world.set_block_quiet(frame.interior_cell(i, j), STONE);
            }
        }
        world.relight_chunk(cp);
        let registry = ItemRegistry::new();
        let mut survival = SurvivalState::new();
        survival.inventory.slots[0] = Some(ItemStack::new(&registry, ITEM_FLINT_AND_STEEL, 1));
        let mut camera = Player::new(Vec3::new(8.5, Y as f32, 8.5));
        camera.pitch = -1.55;
        let player = PlayerSave::new(camera.pos, camera.yaw, camera.pitch, camera.pos, survival);
        let entry = create_world_entry(&worlds, label, SEED, GameMode::Survival.name())?;
        save_game(&world, &player, &HashMap::new(), &entry.save_path)?;
        let mut reopened = load_game(&entry.save_path)?;
        assert_eq!(reopened.player.as_ref(), Some(&player));
        let hit = raycast_selection(&reopened.world, camera.eye(), camera.look_dir(), 4.).unwrap();
        assert_eq!(hit.id, OBSIDIAN);
        assert_eq!(hit.place_pos(), frame.min);
        assert!(ignite_portal(&mut reopened.world, hit.place_pos()).is_some());
        assert_eq!(
            portal_frame_at(&reopened.world, frame.min).unwrap().axis,
            axis
        );
        println!("{label}: reabriu, mira na base, acendeu 6 células");
    }
    std::fs::write(out.join("LEIA-TESTE.txt"), concat!(
        "Dois mundos descartáveis de Sobrevivência; não substitua seus mundos.\n",
        "1. Abra QA 1 Portal X com cantos de pedra. Você já mira a obsidiana da base com isqueiro na mão: clique direito. ",
        "O portal acende e mantém os quatro cantos de pedra. Fique dentro cerca de 4 s se quiser testar a travessia.\n",
        "2. Abra QA 2 Portal Z sem cantos. Faça o mesmo: o portal também acende.\n",
        "Não é necessário construir a moldura, mudar o modo ou mover a câmera.\n",
    ))?;
    Ok(())
}
