//! Sala sintética isolada para bloqueio de uma flecha real do jogo.
use jogo_voxel::{
    block::{AIR, STONE}, chunk::ChunkPos,
    endgame::{step_projectile, ProjectileEvent, ProjectileKind},
    generation::generate_chunk,
    item::{ItemRegistry, ItemStack, ITEM_SHIELD, SHIELD_MAX_DURABILITY},
    math::{IVec3, Vec3}, mobs::{update_mobs_weather, Mob, MobKind},
    save::{load_game, save_game, PlayerSave}, shell::create_world_entry,
    shield::{ShieldBlock, ShieldUse}, survival::{GameMode, SurvivalState}, world::World,
};
use std::{collections::HashMap, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let out = PathBuf::from(args.next().ok_or("use dot_qa_escudo <pasta-nova>")?);
    if args.next().is_some() { return Err("informe apenas a pasta nova".into()); }
    std::fs::create_dir(&out)?;
    let seed = 20261215;
    let chunk = ChunkPos::from_world(8, 8);
    let mut world = World::new(seed);
    world.insert_chunk(generate_chunk(seed, chunk));
    for z in 1..=14 { for x in 2..=13 { for y in 140..=145 {
        let shell = y == 140 || y == 145 || x == 2 || x == 13 || z == 1 || z == 14;
        world.set_block_quiet(IVec3::new(x, y, z), if shell { STONE } else { AIR });
    } } }
    world.relight_positions(&[chunk]);
    let mode = GameMode::Survival;
    let reg = ItemRegistry::new();
    let mut state = SurvivalState::new();
    state.inventory.slots[0] = Some(ItemStack::new(&reg, ITEM_SHIELD, 1));
    let start = Vec3::new(8.5, 141.0, 11.5);
    let entry = create_world_entry(&out.join("mundos"), "QA escudo e ataque frontal", seed, mode.name())?;
    save_game(&world, &PlayerSave::new(start, 0.0, 0.0, start, state), &HashMap::new(), &entry.save_path)?;
    let back = load_game(&entry.save_path)?;
    let mut inv = back.player.ok_or("sem jogador")?.survival.inventory;
    let mut mobs = vec![Mob::new(MobKind::Skeleton, Vec3::new(8.5, 141.0, 4.5), 18251)];
    mobs[0].shoot_cooldown = 0.0;
    let mut arrow = (0..100).find_map(|_| {
        update_mobs_weather(&mut mobs, &back.world, start, true, 0.5, 0.05, false)
            .projectiles.into_iter().find(|p| p.kind == ProjectileKind::SkeletonArrow)
    }).ok_or("o esqueleto não disparou")?;
    let mut hit = false;
    for _ in 0..100 {
        match step_projectile(&mut arrow, &back.world, start, true, 0.05) {
            ProjectileEvent::Flying => {}
            ProjectileEvent::HitPlayer => { hit = true; break; }
            _ => break,
        }
    }
    assert!(hit);
    let mut shield = ShieldUse::default();
    let front = Vec3::new(0.0, 0.0, -1.0);
    let incoming = arrow.vel * -1.0;
    assert!(shield.begin(&inv));
    for _ in 0..4 { shield.advance(&inv, 0.05); }
    assert_eq!(shield.block_hit(&mut inv, mode, front, incoming, arrow.damage), ShieldBlock::Miss);
    shield.advance(&inv, 0.05);
    assert_eq!(shield.block_hit(&mut inv, mode, front * -1.0, incoming, arrow.damage), ShieldBlock::Miss);
    assert_eq!(shield.block_hit(&mut inv, mode, front, incoming, arrow.damage), ShieldBlock::Blocked { broke: false });
    let remain = inv.slots[0].unwrap().durability.unwrap();
    assert!(remain < SHIELD_MAX_DURABILITY);
    // Na versão antiga um continue descartava a flecha aqui. A
    // versão nova reaproveita aquele mesmo contato, sem novo drop.
    let contact = arrow.pos;
    assert!(arrow.deflect_skeleton_arrow());
    assert_eq!(arrow.pos,contact);
    assert_eq!(step_projectile(&mut arrow,&back.world,start,true,0.05),ProjectileEvent::Flying);
    assert!(arrow.pos.z < contact.z);
    let landed = (0..40).find_map(|_| {
        let event = jogo_voxel::bow::step_player_arrow(&mut arrow,&back.world,&[],0.05);
        (event != jogo_voxel::bow::ArrowEvent::Flying).then_some(event)
    });
    assert_eq!(landed,Some(jogo_voxel::bow::ArrowEvent::HitBlock{recoverable:false}));
    println!("QA escudo: frente bloqueou no quinto tick; costas e quarto tick não bloquearam; integridade {SHIELD_MAX_DURABILITY}→{remain}; ricocheteou e parou sem drop.");
    Ok(())
}
