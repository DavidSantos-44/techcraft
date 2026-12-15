use jogo_voxel::{
    block::{AIR, OBSIDIAN, STONE},
    chunk::ChunkPos,
    dimension::{
        create_portal, find_existing_portal, ignite_portal, travel_target, Dimension, PortalAxis,
        PortalFrame,
    },
    generation::generate_chunk,
    item::{ItemRegistry, ItemStack, ITEM_FLINT_AND_STEEL, ITEM_IRON_INGOT},
    math::{IVec3, Vec3},
    physics::Player,
    raycast::raycast_selection,
    save::{load_game, save_game, PlayerSave},
    shell::create_world_entry,
    survival::{GameMode, SurvivalState},
    world::World,
};
use std::{collections::HashMap, path::PathBuf};
const SEED: u64 = 91;
const Y: i32 = 152;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let out = PathBuf::from(
        args.next()
            .ok_or("dot_qa_travessia_nether <diretorio novo>")?,
    );
    if args.next().is_some() {
        return Err("informe só um diretório novo".into());
    }
    std::fs::create_dir(&out)?;
    let cp = ChunkPos::new(0, 0);
    let mut world = World::new(SEED);
    world.insert_chunk(generate_chunk(SEED, cp));
    for x in 3..14 {
        for z in 3..14 {
            world.set_block_quiet(IVec3::new(x, Y - 1, z), STONE);
            for y in Y..=Y + 6 {
                world.set_block_quiet(IVec3::new(x, y, z), AIR);
            }
        }
    }
    let source = PortalFrame {
        axis: PortalAxis::X,
        min: IVec3::new(8, Y, 8),
        width: 4,
        height: 5,
    };
    for i in -1..=2 {
        for j in -1..=3 {
            if i == -1 || i == 2 || j == -1 || j == 3 {
                world.set_block_quiet(source.interior_cell(i, j), OBSIDIAN);
            }
        }
    }
    world.relight_chunk(cp);
    let feet = Vec3::new(8.5, Y as f32, 8.5);
    let mut player = Player::new(feet);
    player.pitch = -1.55;
    let reg = ItemRegistry::new();
    let mut inv = SurvivalState::new();
    inv.inventory.slots[0] = Some(ItemStack::new(&reg, ITEM_FLINT_AND_STEEL, 1));
    inv.inventory.slots[1] = Some(ItemStack::new(&reg, ITEM_IRON_INGOT, 7));
    let saved = PlayerSave::new(feet, player.yaw, player.pitch, feet, inv);
    let entry = create_world_entry(
        &out.join("mundos"),
        "QA Ida e volta Nether",
        SEED,
        GameMode::Survival.name(),
    )?;
    save_game(&world, &saved, &HashMap::new(), &entry.save_path)?;
    let mut reopened = load_game(&entry.save_path)?;
    assert_eq!(reopened.player.as_ref(), Some(&saved));
    let hit = raycast_selection(&reopened.world, player.eye(), player.look_dir(), 4.).unwrap();
    assert_eq!(hit.place_pos(), source.min);
    assert!(ignite_portal(&mut reopened.world, hit.place_pos()).is_some());
    let mut nether = World::new_dimension(SEED, Dimension::Infernal);
    let landing = create_portal(&mut nether, travel_target(Dimension::Overworld, feet)).center();
    let direction = [-1, 1]
        .into_iter()
        .find(|&dz| {
            [2, 3].into_iter().all(|step| {
                let q = landing.block_pos() + IVec3::new(0, 0, dz * step);
                nether.get_block(q).is_air()
                    && nether.get_block(q + IVec3::new(0, 1, 0)).is_air()
                    && nether.is_solid(q + IVec3::new(0, -1, 0))
            })
        })
        .expect("um lado do portal deve abrir para o terreno natural");
    let back = find_existing_portal(
        &reopened.world,
        travel_target(Dimension::Infernal, landing),
        32,
    )
    .unwrap();
    assert_eq!(back.min, source.min);
    let (go, ret) = if direction < 0 {
        ("W", "S")
    } else {
        ("S", "W")
    };
    std::fs::write(out.join("LEIA-TESTE.txt"),format!(
        "QA Ida e volta Nether (mundo descartável).\n1. A mira já está na base: clique direito com o isqueiro e fique dentro por 4 segundos.\n\
         2. Ao chegar, levante a mira para ver a paisagem, sem girar para o lado. Ande alguns passos com {go}; a saída tem passagem para o terreno natural, sem quebrar parede.\n\
         3. Volte com {ret}, espere dentro por 4 segundos. Você deve retornar à moldura original com os 7 ferros na barra.\n\
         Se mover a mira na horizontal, volte pelo lado por onde saiu (as teclas dependem da direção da câmera).\n"
    ))?;
    println!(
        "ida {:?}; saída {go}; retorno para {:?}",
        landing,
        source.center()
    );
    Ok(())
}
