//! Sala sintética de escudo na mão secundária, sem saves pessoais.
use jogo_voxel::{
    block::{AIR, STONE}, chunk::ChunkPos,
    endgame::{step_projectile, ProjectileEvent, ProjectileKind},
    generation::generate_chunk,
    item::{ItemRegistry, ItemStack, ITEM_SHIELD, ITEM_WOODEN_SWORD, ITEM_STONE, SHIELD_MAX_DURABILITY},
    math::{IVec3, Vec3}, mobs::{update_mobs_weather, Mob, MobKind},
    save::{load_game, save_game, PlayerSave, SAVE_VERSION_OFFHAND}, shell::create_world_entry,
    shield::{ShieldBlock, ShieldHand, ShieldUse}, survival::{GameMode, SurvivalState}, world::World,
};
use std::{collections::HashMap, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let out = PathBuf::from(args.next().ok_or("use dot_qa_secundaria <pasta-nova>")?);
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
    state.inventory.slots.fill(Some(ItemStack::new(&reg, ITEM_STONE, 64)));
    state.inventory.slots[0] = Some(ItemStack::new(&reg, ITEM_WOODEN_SWORD, 1));
    state.set_offhand(Some(ItemStack::new(&reg, ITEM_SHIELD, 1)), &reg)
        .map_err(|_| "pilha inválida na secundária")?;
    let start = Vec3::new(8.5, 141.0, 11.5);
    let entry = create_world_entry(&out.join("mundos"), "QA secundária e escudo", seed, mode.name())?;
    save_game(&world, &PlayerSave::new(start, 0.0, 0.0, start, state), &HashMap::new(), &entry.save_path)?;
    let back = load_game(&entry.save_path)?;
    assert_eq!(back.versao, SAVE_VERSION_OFFHAND);
    let mut saved = back.player.ok_or("sem jogador")?;
    let state = &mut saved.survival;
    assert!(state.swap_offhand(&reg));
    assert_eq!(state.inventory.slots[0].unwrap().item, ITEM_SHIELD);
    assert!(state.swap_offhand(&reg));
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
    assert!(shield.begin_in_hand(state, ShieldHand::Off));
    for _ in 0..4 { shield.advance_hands(state, 0.05); }
    assert_eq!(shield.block_hit_in_hands(state, front, incoming, arrow.damage), ShieldBlock::Miss);
    shield.advance_hands(state, 0.05);
    assert_eq!(shield.block_hit_in_hands(state, front * -1.0, incoming, arrow.damage), ShieldBlock::Miss);
    assert_eq!(shield.block_hit_in_hands(state, front, incoming, arrow.damage), ShieldBlock::Blocked { broke: false });
    let remain = state.offhand().unwrap().durability.unwrap();
    assert!(remain < SHIELD_MAX_DURABILITY);
    assert_eq!(state.inventory.slots[0].unwrap().item, ITEM_WOODEN_SWORD);
    assert!(state.inventory.slots.iter().all(Option::is_some));
    let archive = out.join("secundaria-qa.sav");
    save_game(&back.world, &saved, &HashMap::new(), &archive)?;
    let reopened = load_game(&archive)?.player.ok_or("não reabriu o jogador")?.survival;
    assert_eq!(reopened.offhand().unwrap().durability, Some(remain));
    assert_eq!(reopened.inventory.slots[0].unwrap().item, ITEM_WOODEN_SWORD);
    println!("QA secundária: mochila 36/36; espada preservada, escudo {SHIELD_MAX_DURABILITY}→{remain}; v18 reabriu as duas mãos.");
    Ok(())
}
