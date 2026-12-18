//! Before/after at the same position in a real seed-0 cave.
//! No option, scene generator, or intervention is compiled into the game.
#[cfg(not(test))]
#[path = "../tests/support/aquifero_transacao.rs"]
mod aquifero_transacao;
#[cfg(not(test))]
#[path = "../tests/support/aquifero_util.rs"]
mod aquifero_util;

#[cfg(not(test))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use aquifero_util::{delta_allowed, snapshot, wet_budget_box};
    use jogo_voxel::{
        block::{fluid_info, AIR, TORCH},
        fluid::FluidSystem,
        math::{IVec3, Vec3},
        physics::Player,
        raycast::raycast,
        save::{game_from_bytes, save_game, PlayerSave},
        shell::{create_world_entry, list_worlds},
        survival::{GameMode, SurvivalState},
    };
    use std::{collections::HashMap, env, fs, path::PathBuf};

    let mut args = env::args_os().skip(1);
    let root = PathBuf::from(args.next().ok_or("use dot_qa_aquifero <pasta-nova>")?);
    if args.next().is_some() {
        return Err("informe somente a pasta nova".into());
    }
    fs::create_dir(&root)?;

    let (mut before, mut after, chunks) = aquifero_transacao::worlds_for_visual_compare();
    let shaft = IVec3::new(240, 29, 25);
    let pocket = wet_budget_box(&before, shaft);
    let feet = Vec3::new(241.5, 26., 24.5);
    let foot = IVec3::new(241, 26, 24);
    let face = IVec3::new(240, 28, 25);
    let pos = Vec3::new(240.5, 28.55, 25.5);
    let target_delta = pos - Player::new(feet).eye();
    let yaw = (-target_delta.x).atan2(-target_delta.z);
    let pitch = (target_delta.y / target_delta.length()).asin();

    // Identical fixture lamps on natural dry floor, beyond the entire
    // horizontal trial box. A lamp is never itself part of the water delta.
    let original_before = snapshot(&before, &chunks);
    let original_after = snapshot(&after, &chunks);
    let mut lamps = Vec::new();
    for y in 24..=29 {
        for x in 237..=245 {
            for z in 22..=29 {
                let p = IVec3::new(x, y, z);
                if (238..=242).contains(&x) && (23..=27).contains(&z) {
                    continue;
                }
                if p == foot || p == foot + IVec3::new(0, 1, 0) {
                    continue;
                }
                if [&before, &after]
                    .iter()
                    .all(|w| w.get_block(p) == AIR && w.is_solid(p + IVec3::new(0, -1, 0)))
                {
                    lamps.push(p);
                }
            }
        }
    }
    lamps.sort_by_key(|p| (p.x - face.x).abs() + (p.y - face.y).abs() + (p.z - face.z).abs());
    lamps.truncate(2);
    assert!(!lamps.is_empty(), "sem piso seco para as tochas QA");
    for &p in &lamps {
        assert_eq!(before.set_block(p, TORCH), AIR);
        assert_eq!(after.set_block(p, TORCH), AIR);
    }

    let a = snapshot(&before, &chunks);
    let b = snapshot(&after, &chunks);
    for (original, now) in [(&original_before, &a), (&original_after, &b)] {
        assert_eq!(
            original.iter().zip(now).filter(|(x, y)| x != y).count(),
            lamps.len()
        );
    }
    assert_eq!(a.iter().zip(&b).filter(|(x, y)| x != y).count(), 12);
    assert!(delta_allowed(&after, &chunks, &a, &pocket));

    let base = root.join("mundos");
    let mut state = SurvivalState::new();
    state.mode = GameMode::Creative;
    let player = PlayerSave::new(feet, yaw, pitch, feet, state);
    let mut camera = Player::new(feet);
    camera.yaw = yaw;
    camera.pitch = pitch;
    for (name, world, want, falling) in [
        ("QA Aquifero 1 Antes", before, a, false),
        ("QA Aquifero 2 Depois", after, b, true),
    ] {
        let entry = create_world_entry(&base, name, 0, GameMode::Creative.name())?;
        save_game(&world, &player, &HashMap::new(), &entry.save_path)?;
        let mut reopened = game_from_bytes(&fs::read(&entry.save_path)?)?;
        assert_eq!(reopened.player, Some(player.clone()));
        let absent = chunks
            .iter()
            .filter(|c| !reopened.world.contains_chunk(c.pos))
            .cloned()
            .collect();
        reopened.world.insert_chunks_batch(absent);
        let mut fluid = FluidSystem::new();
        for c in &chunks {
            fluid.notify_primed_chunk_border(&reopened.world, c.pos);
            fluid.notify_reopened_chunk_interior(&reopened.world, c.pos);
        }
        for _ in 0..320 {
            fluid.tick(&mut reopened.world, 0.05);
        }
        let actual = snapshot(&reopened.world, &chunks);
        assert_eq!(
            actual.iter().zip(&want).filter(|(x, y)| x != y).count(),
            0,
            "{name} muda ao reabrir"
        );
        let hit = raycast(
            &reopened.world,
            camera.eye(),
            camera.look_dir(),
            target_delta.length(),
        );
        if falling {
            assert!(hit.is_some_and(|h| fluid_info(h.id).is_some_and(|(_, _, falls)| falls)));
        } else {
            assert!(hit.is_none());
        }
        let (_, light) = reopened.world.get_light(face);
        assert!(
            light >= 5,
            "{name}: iluminação QA fraca ({light}); tochas {lamps:?}"
        );
        println!("{name}: 9 chunks idênticos após reabrir e 320 ticks, luz {light}/15.");
    }
    assert_eq!(list_worlds(&base).len(), 2);
    println!("Comparação: exatamente 12 mudanças ar → água; tochas QA {lamps:?} em ambos.");
    Ok(())
}
