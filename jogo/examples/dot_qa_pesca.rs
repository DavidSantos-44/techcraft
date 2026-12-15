//! Cena original de pesca sem carregar nem editar saves do jogador.
use jogo_voxel::{
    block::AIR,
    chunk::ChunkPos,
    fishing::{award_catch, world_cell, Context, Fishing, Reel, Tick},
    generation::{find_dry_spawn, generate_chunk, terrain_height, SEA_LEVEL},
    item::{ItemRegistry, ItemStack, ITEM_FISHING_ROD},
    math::{IVec3, Vec3},
    physics::Player,
    save::{game_from_bytes, save_game, PlayerSave},
    shell::{create_world_entry, list_worlds},
    survival::{GameMode, SurvivalState},
    world::World,
};
use std::{collections::HashMap, env, fs, path::PathBuf};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args_os().skip(1);
    let target = PathBuf::from(args.next().ok_or("use dot_qa_pesca <pasta-nova>")?);
    if args.next().is_some() {
        return Err("informe somente a pasta nova".into());
    }
    fs::create_dir(&target)?;
    let mut choice = None;
    'search: for seed in [0u64, 20261212, 10972397103727567392] {
        let Some((sx, _, sz)) = find_dry_spawn(seed) else {
            continue;
        };
        let p = ChunkPos::from_world(sx, sz);
        let mut world = World::new(seed);
        let chunks = (-3..=3).flat_map(|z| (-3..=3).map(move |x| p.offset(x, z)));
        world.insert_chunks_batch(chunks.map(|p| generate_chunk(seed, p)).collect());
        for r in 0i32..=34 {
            for dz in -r..=r {
                for dx in -r..=r {
                    if dx.abs().max(dz.abs()) != r {
                        continue;
                    }
                    let (x, z) = (sx + dx, sz + dz);
                    let h = terrain_height(seed, x, z);
                    if !(SEA_LEVEL..=SEA_LEVEL + 7).contains(&h)
                        || !world.is_solid(IVec3::new(x, h, z))
                        || world.get_block(IVec3::new(x, h + 1, z)) != AIR
                        || world.get_block(IVec3::new(x, h + 2, z)) != AIR
                    {
                        continue;
                    }
                    let pos = Vec3::new(x as f32 + 0.5, h as f32 + 1., z as f32 + 0.5);
                    for i in 0..16 {
                        let mut player = Player::new(pos);
                        let yaw = i as f32 * std::f32::consts::TAU / 16.0;
                        player.yaw = yaw;
                        for pitch in [-0.12f32, -0.25, -0.45] {
                            player.pitch = pitch;
                            let aim = player.look_dir();
                            let ctx = Context {
                                epoch: 1,
                                actor: pos,
                                rod_held: true,
                            };
                            let mut fishing = Fishing::new(seed);
                            fishing.cast(ctx, player.eye(), aim).unwrap();
                            for t in 1..=40 {
                                match fishing.tick(ctx, |p| world_cell(&world, p)) {
                                    Tick::Landed => {
                                        let bob = fishing.bobber().unwrap();
                                        if (bob - pos).length() < 3.0 {
                                            break;
                                        }
                                        let bite = (1..=600)
                                            .find(|_| {
                                                fishing.tick(ctx, |p| world_cell(&world, p))
                                                    == Tick::Bite
                                            })
                                            .ok_or("boia não mordeu na janela")?;
                                        let Reel::Caught(catch) =
                                            fishing.reel(ctx, |p| world_cell(&world, p))
                                        else {
                                            return Err(
                                                "a recolha da cena não rendeu captura".into()
                                            );
                                        };
                                        assert_eq!(
                                            fishing.reel(ctx, |p| world_cell(&world, p)),
                                            Reel::Idle
                                        );
                                        choice = Some((seed, pos, yaw, pitch, t, bob, bite, catch));
                                        break 'search;
                                    }
                                    Tick::Cancelled => break,
                                    _ => {}
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    let (seed, pos, yaw, pitch, tick, bob, bite, catch) =
        choice.ok_or("nenhuma margem segura com lance verificado")?;
    let base = target.join("mundos");
    let name = "QA pesca na margem";
    let mut state = SurvivalState::new();
    state.mode = GameMode::Creative;
    state.inventory.slots[0] = Some(ItemStack::new(&ItemRegistry::new(), ITEM_FISHING_ROD, 1));
    let mut measured = state.clone();
    measured.mode = GameMode::Survival;
    assert!(award_catch(catch, &mut measured, &ItemRegistry::new()).is_none());
    assert_eq!(measured.inventory.slots[0].unwrap().durability, Some(63));
    assert_eq!(measured.experience.total, 1);
    assert!(measured.inventory.slots[1].is_some());
    println!("Ciclo validado: {tick} ticks de voo + {bite} até a mordida, captura {catch:?}, 63 de 64 usos.");
    let player = PlayerSave::new(pos, yaw, pitch, pos, state);
    let entry = create_world_entry(&base, name, seed, GameMode::Creative.name())?;
    save_game(
        &World::new(seed),
        &player,
        &HashMap::new(),
        &entry.save_path,
    )?;
    let bytes = fs::read(&entry.save_path)?;
    let back = game_from_bytes(&bytes)?;
    assert_eq!(back.player, Some(player));
    assert_eq!(back.world.chunk_count(), 0);
    assert_eq!(list_worlds(&base).len(), 1);
    println!(
        "{name}: seed {seed}, X{:.1} Y{:.1} Z{:.1}, boia em {tick} ticks em {:?}, {} B",
        pos.x,
        pos.y - 64.0,
        pos.z,
        bob,
        bytes.len()
    );
    Ok(())
}
