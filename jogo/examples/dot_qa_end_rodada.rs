use jogo_voxel::{
    block::{AIR, END_GATEWAY, OBSIDIAN, VOID_STONE},
    chunk::ChunkPos,
    dimension::Dimension,
    endgame::{
        build_exit_portal, build_gateway, crystal_positions, gateway_landing, DragonBoss,
        DragonPhase, EndGatewayPair, EndgameState, FINAL_ARRIVAL,
    },
    item::{ItemRegistry, ItemStack, ITEM_ENDER_PEARL, ITEM_GLASS_BOTTLE},
    math::{IVec3, Vec3},
    physics::Player,
    save::{load_game, save_game_dimensions, PlayerSave, SaveExtras},
    shell::create_world_entry,
    survival::{GameMode, SurvivalState},
    world::World,
};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

const SEED: u64 = 91;

fn assemble(root: &Path, perched: bool) -> Result<(), Box<dyn std::error::Error>> {
    let mut world = World::new_dimension(SEED, Dimension::Final);
    world.generate_area(ChunkPos::new(0, 0), 3);
    world.generate_area(ChunkPos::new(3, 0), 1);
    for p in crystal_positions() {
        world.set_block_quiet(p, AIR);
    }
    let mut dragon = DragonBoss::new();
    dragon.health = 100.0;
    dragon.age = 18.0;
    let (title, feet, yaw) = if perched {
        dragon.phase = DragonPhase::Perched;
        dragon.phase_timer = 10.0;
        dragon.pos = Vec3::new(0.5, 165.0, 0.5);
        dragon.vel = Vec3::ZERO;
        let surface = (145..=165)
            .rev()
            .find(|&y| world.is_solid(IVec3::new(0, y, -7)))
            .ok_or("sem piso na cena pousada")?;
        (
            "QA Sopro no pouso",
            Vec3::new(0.5, (surface + 1) as f32, -6.5),
            std::f32::consts::PI,
        )
    } else {
        dragon.pos = Vec3::new(28.5, 170.0, 0.5);
        dragon.vel = Vec3::ZERO;
        dragon.shoot_cooldown = 0.0;
        dragon.phase_timer = 10.0;
        (
            "QA Sopro da bola aérea",
            FINAL_ARRIVAL,
            std::f32::consts::FRAC_PI_2,
        )
    };
    let state = EndgameState {
        boss: Some(dragon),
        crystal_mask: 0,
        ..EndgameState::default()
    };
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
    let items = ItemRegistry::new();
    let mut inventory = SurvivalState::new();
    inventory.inventory.slots[0] = Some(ItemStack::new(&items, ITEM_GLASS_BOTTLE, 4));
    let p = PlayerSave::new(feet, yaw, 0.12, feet, inventory);
    let entry = create_world_entry(&root.join("mundos"), title, SEED, GameMode::Survival.name())?;
    save_game_dimensions(SEED, &world, &p, &extras, &[], &entry.save_path)?;
    let check = load_game(&entry.save_path)?;
    assert_eq!(check.world.dimension, Dimension::Final);
    assert_eq!(check.player.as_ref(), Some(&p));
    assert_eq!(check.endgame.boss.unwrap().phase, dragon.phase);
    assert_eq!(check.endgame.crystals_alive(), 0);
    assert!(world.get_block(Player::new(feet).eye().block_pos()) == AIR);
    println!("{title}: save reabriu com 4 frascos e dragão ativo");
    Ok(())
}

pub(crate) fn gateway_scene(root: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let mut world = World::new_dimension(SEED, Dimension::Final);
    world.generate_area(ChunkPos::new(0, 0), 1);
    build_exit_portal(&mut world);
    let pair = EndGatewayPair::for_seed(world.seed);
    build_gateway(&mut world, pair.inner).ok_or("passagem interna bloqueada")?;
    // Ponte de ensaio (não é colocada no jogo normal).
    let foot = pair.inner + IVec3::new(-3, -1, 0);
    for dx in -6..=0 {
        for dz in -1..=1 {
            let at = pair.inner + IVec3::new(dx, -2, dz);
            world.ensure_chunk(ChunkPos::from_world(at.x, at.z));
            if world.get_block(at).is_air() {
                world.set_block_quiet(at, OBSIDIAN);
            }
        }
    }
    let arrival = gateway_landing(&mut world, pair.outer_landing).ok_or("sem pouso seguro")?;
    assert_eq!(
        world.get_block(arrival.block_pos() + IVec3::new(0, -1, 0)),
        VOID_STONE
    );
    let state = EndgameState {
        boss_defeated: true,
        exit_portal_built: true,
        crystal_mask: 0,
        ..EndgameState::default()
    };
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
    let items = ItemRegistry::new();
    let mut inventory = SurvivalState::new();
    inventory.mode = GameMode::Creative;
    inventory.inventory.slots[0] = Some(ItemStack::new(&items, ITEM_ENDER_PEARL, 5));
    let feet = Vec3::new(foot.x as f32 + 0.5, foot.y as f32, foot.z as f32 + 0.5);
    let player = PlayerSave::new(feet, -std::f32::consts::FRAC_PI_2, -0.07, feet, inventory);
    let entry = create_world_entry(
        &root.join("mundos"),
        "QA Travessia do End",
        SEED,
        GameMode::Creative.name(),
    )?;
    save_game_dimensions(SEED, &world, &player, &extras, &[], &entry.save_path)?;
    let loaded = load_game(&entry.save_path)?;
    assert_eq!(loaded.player.as_ref(), Some(&player));
    assert!(loaded.endgame.boss_defeated && loaded.endgame.exit_portal_built);
    assert_eq!(loaded.world.get_block(pair.inner), END_GATEWAY);
    assert_eq!(loaded.world.get_block(pair.outer), AIR);
    println!(
        "Passagem pronta: início {:?}, chegada {:?}, retorno {:?}",
        feet, arrival, pair.outer
    );
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let out = PathBuf::from(args.next().ok_or("dot_qa_sopro_dragao <pasta nova>")?);
    if args.next().is_some() {
        return Err("só um destino novo".into());
    }
    std::fs::create_dir(&out)?;
    assemble(&out, false)?;
    assemble(&out, true)?;
    gateway_scene(&out)?;
    std::fs::write(out.join("LEIA-TESTE.txt"), concat!(
        "Três mundos descartáveis no mesmo executável; não mexem nos seus saves.\n",
        "1. QA Sopro da bola aérea: fique parado para ver a bola deixar uma nuvem roxa, sem empurrão no contato.\n",
        "2. QA Sopro no pouso: o dragão já está no centro. Assim que aparecer a nuvem roxa, clique com o botão direito para encher um frasco.\n",
        "Você não precisa mirar na nuvem. Confira que a pilha de frascos vazios cai de 4 para 3 e aparece um Bafo de dragão.\n",
        "3. QA Travessia do End: pérola na mão, abertura na mira. Clique com o botão direito; deve cair em chão seguro na ilha externa.\n",
        "Opcional: espere 2 segundos, voe no Criativo (Espaço duas vezes) até a abertura da ilha e lance a pérola para voltar. Não use o portal central.\n"
    ))?;
    Ok(())
}
