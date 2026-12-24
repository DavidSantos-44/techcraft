use std::{collections::HashMap, path::PathBuf};

use jogo_voxel::{
    block::{AIR, GLOWSTONE, SAND, STONE},
    chunk::ChunkPos,
    falling_blocks::FallingRuntime,
    generation::generate_chunk,
    item::{ItemRegistry, ItemStack, ITEM_IRON_PICKAXE, ITEM_IRON_SHOVEL},
    math::{IVec3, Vec3},
    physics::Player,
    raycast::{raycast_selection, RayHit},
    save::{load_game, save_game, PlayerSave},
    shell::create_world_entry,
    survival::{Breaking, GameMode, SurvivalState},
    world::World,
};

fn break_at(w: &mut World, hit: RayHit, held: Option<ItemStack>, r: &ItemRegistry) {
    let mut mining = Breaking::default();
    for _ in 0..120 {
        if mining.advance(
            hit.block,
            hit.id,
            w.registry.get(hit.id),
            held,
            r,
            GameMode::Survival,
            0.05,
        ) {
            w.set_block(hit.block, AIR);
            return;
        }
    }
    panic!("bloco sem quebra no roteiro: {hit:?}");
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .ok_or("use dot_qa_sufoco_caverna <pasta-nova>")?,
    );
    std::fs::create_dir(&out)?;
    let seed = 20261215;
    let cp = ChunkPos::new(0, 0);
    let r = ItemRegistry::new();
    for (name, two) in [
        ("QA 1 - areia cobre a cabeca", true),
        ("QA 2 - areia cobre so os pes", false),
    ] {
        let mut w = World::new(seed);
        w.insert_chunk(generate_chunk(seed, cp));
        let floor = (5..=11)
            .flat_map(|x| (5..=11).map(move |z| (x, z)))
            .map(|(x, z)| w.surface_height(x, z))
            .max()
            .unwrap()
            + 3;
        let support = IVec3::new(8, floor + 6, 8);
        for z in 5..=11 {
            for x in 5..=11 {
                for y in floor..=floor + 11 {
                    let id = if y == floor && (x + z) % 5 == 0 {
                        GLOWSTONE
                    } else if y == floor
                        || x == 5
                        || x == 11
                        || z == 5
                        || z == 11
                        || y == floor + 10
                    {
                        STONE
                    } else {
                        AIR
                    };
                    w.set_block_quiet(IVec3::new(x, y, z), id);
                }
            }
        }
        w.set_block(support, STONE);
        w.set_block(support + IVec3::new(0, 1, 0), SAND);
        if two {
            w.set_block(support + IVec3::new(0, 2, 0), SAND);
        }
        w.relight_positions(&[cp]);
        let start = Vec3::new(8.5, (floor + 1) as f32, 8.5);
        let safe = Vec3::new(9.5, (floor + 1) as f32, 9.5);
        let mut state = SurvivalState::new();
        state.hunger = 14.;
        state.saturation = 0.;
        state.inventory.slots[0] = Some(ItemStack::new(&r, ITEM_IRON_PICKAXE, 1));
        state.inventory.slots[1] = Some(ItemStack::new(&r, ITEM_IRON_SHOVEL, 1));
        let entry = create_world_entry(&out.join("mundos"), name, seed, GameMode::Survival.name())?;
        save_game(
            &w,
            &PlayerSave::new(start, 0., 1.55, safe, state),
            &HashMap::new(),
            &entry.save_path,
        )?;

        let mut loaded = load_game(&entry.save_path)?;
        let saved = loaded.player.take().unwrap();
        let mut p = Player::new(saved.pos);
        p.yaw = saved.yaw;
        p.pitch = saved.pitch;
        let mut s = saved.survival;
        let mut runtime = FallingRuntime::default();
        let hit = raycast_selection(&loaded.world, p.eye(), p.look_dir(), 4.)
            .ok_or("mira inicial não acertou")?;
        assert_eq!(hit.block, support);
        break_at(&mut loaded.world, hit, s.inventory.held(), &r);
        runtime.notice(&loaded.world, hit.block, true);
        let mut hits = Vec::new();
        for frame in 1..=170 {
            let dt = 1. / 60.;
            p.update(&loaded.world, Vec3::ZERO, false, false, dt);
            s.tick_environment(dt, p.in_water, p.head_in_water, p.in_lava, &r);
            if s.tick_suffocation(&loaded.world, &p, dt) > 0. {
                hits.push(frame);
            }
            for cell in runtime.advance(&mut loaded.world, dt, |_| true).changed {
                runtime.notice(&loaded.world, cell, true);
            }
        }
        assert_eq!(loaded.world.get_block(p.pos.block_pos()), SAND);
        if two {
            assert_eq!(hits, [67, 97, 127, 157]);
            let trapped = raycast_selection(&loaded.world, p.eye(), p.look_dir(), 4.)
                .ok_or("mira na cabeça não acertou")?;
            assert_eq!(trapped.block, p.eye().block_pos());
            s.inventory.selected = 1;
            break_at(&mut loaded.world, trapped, s.inventory.held(), &r);
            runtime.notice(&loaded.world, trapped.block, true);
            for _ in 0..60 {
                let dt = 1. / 60.;
                p.update(&loaded.world, Vec3::ZERO, false, false, dt);
                assert_eq!(s.tick_suffocation(&loaded.world, &p, dt), 0.);
            }
            assert_eq!(s.health, 16.);
        } else {
            assert!(hits.is_empty());
            assert_eq!(s.health, 20.);
        }
        assert_eq!(s.air_timer, 15.);
        println!("{name}: golpes {hits:?}; vida {:.0}; fôlego {:.0}; recuperação por mineração no caso de cabeça.",s.health,s.air_timer);
    }
    Ok(())
}
