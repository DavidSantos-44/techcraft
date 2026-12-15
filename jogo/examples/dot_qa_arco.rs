//! Duas pistas de teste originais; não abre mundos pessoais.
use jogo_voxel::{
    block::{AIR, STONE}, bow::{step_player_arrow, ArrowEvent, BowDraw},
    chunk::ChunkPos, generation::generate_chunk,
    item::{ItemRegistry, ItemStack, ITEM_ARROW, ITEM_BOW},
    math::{IVec3, Vec3}, mobs::{Mob, MobKind}, physics::Player,
    save::{load_game, save_game, PlayerSave}, shell::create_world_entry,
    survival::{GameMode, SurvivalState}, world::World,
};
use std::{collections::HashMap, path::PathBuf};

fn terminal(
    mut arrow: jogo_voxel::endgame::Projectile,
    world: &World,
    targets: &[Mob],
) -> Result<ArrowEvent, &'static str> {
    for _ in 0..120 {
        let event = step_player_arrow(&mut arrow, world, targets, 0.05);
        if event != ArrowEvent::Flying { return Ok(event); }
    }
    Err("flecha não encontrou o fim da pista")
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let out = PathBuf::from(args.next().ok_or("use dot_qa_arco <pasta-nova>")?);
    if args.next().is_some() { return Err("informe apenas a pasta nova".into()); }
    std::fs::create_dir(&out)?;
    let seed = 20261215;
    let chunk = ChunkPos::from_world(8, 8);
    let mut world = World::new(seed);
    world.insert_chunk(generate_chunk(seed, chunk));
    for z in 1..=14 { for x in 2..=13 { for y in 140..=145 {
        let wall = (x == 2 || x == 13 || z == 1 || z == 14)
            || (z == 8 && (3..=6).contains(&x));
        world.set_block_quiet(IVec3::new(x, y, z), if y == 140 || y == 145 || wall { STONE } else { AIR });
    } } }
    world.relight_positions(&[chunk]);
    let start = Vec3::new(4.5, 141.0, 11.5);
    let mode = GameMode::Survival;
    let mut player = SurvivalState::new();
    let registry = ItemRegistry::new();
    player.inventory.slots[0] = Some(ItemStack::new(&registry, ITEM_BOW, 1));
    player.inventory.slots[1] = Some(ItemStack::new(&registry, ITEM_ARROW, 4));
    let entry = create_world_entry(&out.join("mundos"), "QA arco e cobertura", seed, mode.name())?;
    save_game(&world, &PlayerSave::new(start, 0.0, -0.1, start, player), &HashMap::new(), &entry.save_path)?;
    let mut back = load_game(&entry.save_path)?;
    let mut player = Player::new(start);
    player.pitch = -0.10;
    let inv = &mut back.player.as_mut().ok_or("sem jogador")?.survival.inventory;
    let mut draw = BowDraw::default();
    assert!(draw.begin(inv, mode));
    draw.advance(0.05, inv, mode);
    assert!(draw.release(inv, mode, player.eye(), player.look_dir()).is_none());
    assert_eq!(inv.slots[1].unwrap().count, 4);
    let target = Mob::new(MobKind::Sheep, Vec3::new(4.5, 141.0, 4.5), 173);
    assert!(draw.begin(inv, mode));
    draw.advance(1.0, inv, mode);
    let arrow = draw.release(inv, mode, player.eye(), player.look_dir()).ok_or("puxada completa não disparou")?;
    assert_eq!(terminal(arrow, &back.world, &[target])?, ArrowEvent::HitBlock { recoverable: true });
    player.pos.x = 10.5;
    let target = Mob::new(MobKind::Sheep, Vec3::new(10.5, 141.0, 4.5), 174);
    assert!(draw.begin(inv, mode));
    draw.advance(1.0, inv, mode);
    let arrow = draw.release(inv, mode, player.eye(), player.look_dir()).ok_or("segundo disparo falhou")?;
    let ArrowEvent::HitMob { index: 0, damage } = terminal(arrow, &back.world, &[target])? else {
        return Err("alvo exposto não foi atingido".into());
    };
    assert!(damage > 0.0);
    assert_eq!(inv.slots[1].unwrap().count, 2);
    assert_eq!(inv.slots[0].unwrap().durability, Some(382));
    println!("QA arco: toque curto sem gasto; parede protegeu; alvo aberto atingido; flechas 4→2 e arco 384→382.");
    Ok(())
}
