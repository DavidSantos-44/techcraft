//! Bancada exclusiva para voo, combate e uso da membrana.
use jogo_voxel::{
    block::{ANVIL, GLASS, GLOWSTONE, GOLD_BLOCK, STONE},
    chunk::ChunkPos,
    item::{ItemRegistry, ItemStack, ITEM_DIAMOND_SWORD, ITEM_ELYTRA, ITEM_PHANTOM_MEMBRANE},
    math::{IVec3, Vec3},
    phantom_attempt::{JavaChunkOccupation, JavaWorldClock, NaturalPhantomPlan, NaturalPhantomPlanner, NaturalPhantomTick},
    phantom_flight::{LivingPhantom, SpawnPlayer},
    shell::Difficulty,
    phantom_arena::{
        arena_state, clock_state, is_arena_save, is_clock_save, stamp_clock_signature,
        stamp_signature, ArenaState, CLOCK_NAME, CLOCK_SEED, CLOCK_SLUG, FLOOR_Y, NAME,
        PLAYER_FEET, SEED, SLUG,
    },
    save::{game_to_bytes, load_game, load_natural_phantom, save_game, wrap_natural_phantom, PhantomNaturalSnapshot, PlayerSave},
    shell::create_world_entry,
    survival::{GameMode, SurvivalState},
    world::World,
};
use std::{collections::HashMap, path::Path};

fn make(root: &Path, clock: bool, natural: bool) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir(root)?;
    let root = root.canonicalize()?;
    let (name, seed) = if clock { (CLOCK_NAME, CLOCK_SEED) } else { (NAME, SEED) };
    let mut world = World::new(seed);
    for z in -8..=25 {
        for x in -8..=25 {
            world.set_block_quiet(IVec3::new(x, FLOOR_Y - 1, z), STONE);
            let floor = if (x + 8) % 8 == 0 && (z + 8) % 8 == 0 {
                GLOWSTONE
            } else {
                STONE
            };
            world.set_block_quiet(IVec3::new(x, FLOOR_Y, z), floor);
            if x == -8 || x == 25 || z == -8 || z == 25 {
                for dy in 1..=2 {
                    world.set_block_quiet(IVec3::new(x, FLOOR_Y + dy, z), GLASS);
                }
            }
        }
    }
    world.set_block_quiet(IVec3::new(8, FLOOR_Y, 12), GOLD_BLOCK);
    world.set_block_quiet(IVec3::new(12, FLOOR_Y, 13), GOLD_BLOCK);
    world.set_block_quiet(IVec3::new(12, FLOOR_Y + 1, 13), ANVIL);
    assert!(if clock { stamp_clock_signature(&mut world) } else { stamp_signature(&mut world) });
    world.relight_area(ChunkPos::new(0, 0));
    let items = ItemRegistry::new();
    let mut survival = SurvivalState::new();
    survival.inventory.slots[0] = Some(ItemStack::new(&items, ITEM_DIAMOND_SWORD, 1));
    let mut elytra = ItemStack::new(&items, ITEM_ELYTRA, 1);
    elytra.durability = Some(216);
    survival.inventory.slots[1] = Some(elytra);
    survival.experience.add(80);
    let (yaw, pitch) = if clock {
        survival.phantom_rest.advance(3600.0);
        survival.phantom_rest.advance(0.05);
        (-std::f32::consts::FRAC_PI_2, 1.17)
    } else {
        (0., 0.26)
    };
    let entry = create_world_entry(&root.join("mundos"), name, seed, GameMode::Survival.name())?;
    if natural {
        survival.phantom_rest.advance(2_000_000.);
        let snapshot = prepare_natural_flock(&world, &survival)?;
        let aim = snapshot.flock[0].flight.center - (PLAYER_FEET + Vec3::new(0.,1.62,0.));
        let player = PlayerSave::new(PLAYER_FEET, (-aim.x).atan2(-aim.z),
            aim.y.atan2(aim.x.hypot(aim.z)), PLAYER_FEET, survival);
        let save = wrap_natural_phantom(game_to_bytes(&world, Some(&player), &HashMap::new()), &snapshot)?;
        let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&entry.save_path)?;
        std::io::Write::write_all(&mut file, &save)?;
        file.sync_all()?;
        let (_, restored) = load_natural_phantom(&entry.save_path,&root)?;
        assert_eq!(restored.flock, snapshot.flock);
        assert_eq!(restored.visual_day_fraction,snapshot.visual_day_fraction);
        println!("PHANTOM_NATURAL_PREPARED count={}", restored.flock.len());
        return Ok(());
    }
    let player = PlayerSave::new(PLAYER_FEET, yaw, pitch, PLAYER_FEET, survival);
    save_game(&world, &player, &HashMap::new(), &entry.save_path)?;
    check_arena(&root, clock)?;
    let loaded = load_game(&entry.save_path)?;
    let state = if clock { clock_state(&loaded.world) } else { arena_state(&loaded.world) };
    assert_eq!(state, Some(ArenaState::Ready));
    assert_eq!(
        loaded.world.get_block(IVec3::new(12, FLOOR_Y + 1, 13)),
        ANVIL
    );
    let inventory = loaded
        .player
        .ok_or("jogador QA ausente")?
        .survival
        .inventory;
    assert_eq!(inventory.slots[1], Some(elytra));
    assert_eq!(inventory.count_item(ITEM_PHANTOM_MEMBRANE), 0);
    Ok(())
}

/// Usa o planejador real para preparar uma captura jogável com pelo
/// menos dois phantoms. Não força local, tamanho ou sorteio durante o jogo.
fn prepare_natural_flock(world: &World, survival: &SurvivalState)
    -> Result<PhantomNaturalSnapshot, Box<dyn std::error::Error>>
{
    let mut planner = NaturalPhantomPlanner::seeded(world.seed);
    let occupied = JavaChunkOccupation::default();
    let mut timing = JavaWorldClock::from_ticks(2_000_000,2_000_000);
    let phase = 0.70;
    for _ in 0..70_000 {
        timing.advance(1, true);
        let plan = planner.tick(world,NaturalPhantomTick {
            running:true,visual_ready:true,difficulty:Difficulty::Normal,
            player:SpawnPlayer {feet:PLAYER_FEET,mode:GameMode::Survival,dark:false,
                hostile_spawns:true,insomnia_spawns:true},
            rest:&survival.phantom_rest,timing,occupied:&occupied,
            visual_day_fraction:phase,rain:0.,thunder:0.,
        });
        if let NaturalPhantomPlan::Flock(flights) = plan {
            if flights.len() < 2 { continue; }
            let flock = flights.into_iter().map(|flight| LivingPhantom {flight, health:20.,burn_ticks:0}).collect();
            return Ok(PhantomNaturalSnapshot { clock:timing, visual_day_fraction:phase, occupied, planner, flock });
        }
    }
    Err("nenhum bando natural elegível para a prévia".into())
}

fn check_natural(root: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let path = root.join("mundos").join(CLOCK_SLUG).join(jogo_voxel::shell::WORLD_SAVE_FILE);
    let bytes = std::fs::read(&path)?;
    if jogo_voxel::save::save_version_of(&bytes) != Some(48) {
        return Err("o mundo desta previa precisa do save natural v48".into());
    }
    load_natural_phantom(&path, root)?;
    Ok(())
}

fn check_arena(root: &Path, clock: bool) -> Result<(), Box<dyn std::error::Error>> {
    let slug = if clock { CLOCK_SLUG } else { SLUG };
    let path = root.join("mundos").join(slug).join(jogo_voxel::shell::WORLD_SAVE_FILE);
    let scoped = if clock { is_clock_save(&path, root) } else { is_arena_save(&path, root) };
    if !scoped {
        return Err("save da arena ausente ou fora da pasta da previa".into());
    }
    let world = load_game(&path)?.world;
    let state = if clock { clock_state(&world) } else { arena_state(&world) };
    if state.is_none() {
        return Err("save sem assinatura da arena do phantom".into());
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let out = args
        .next()
        .ok_or("uso: dot_qa_phantom [--clock | --natural] <pasta nova> ou --check[-clock|-natural] <jar local> <raiz QA>")?;
    if out == "--check" || out == "--check-clock" || out == "--check-natural" {
        let jar = args.next().ok_or("informe o JAR local do Minecraft Java")?;
        let root = args.next().ok_or("informe a pasta da previa")?;
        if args.next().is_some() {
            return Err("argumentos a mais".into());
        }
        jogo_voxel::phantom_arena::check_java_sheet(Path::new(&jar))
            .map_err(|e| format!("textura local do phantom invalida: {e}"))?;
        if out == "--check-natural" { return check_natural(Path::new(&root)); }
        return check_arena(Path::new(&root), out == "--check-clock");
    }
    let natural = out == "--natural";
    let clock = out == "--clock" || natural;
    let dir = if clock { args.next().ok_or("informe uma pasta nova")? } else { out };
    if args.next().is_some() {
        return Err("informe somente uma pasta nova".into());
    }
    make(Path::new(&dir), clock, natural)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bancada_do_relogio_tem_pasta_assinatura_e_insônia_separadas() {
        let out = std::env::temp_dir().join(format!(
            "techcraft-phantom-clock-example-{}", std::process::id()
        ));
        make(&out, true, false).unwrap();
        assert!(make(&out, true, false).is_err());
        assert!(check_arena(&out, false).is_err());
        check_arena(&out, true).unwrap();
        let save = out.join("mundos").join(CLOCK_SLUG).join(jogo_voxel::shell::WORLD_SAVE_FILE);
        let game = load_game(&save).unwrap();
        assert!(arena_state(&game.world).is_none());
        let rest = game.player.unwrap().survival.phantom_rest;
        assert_eq!(rest.elapsed().as_millis(), 3_600_050);
        std::fs::remove_dir_all(out).unwrap();
    }

    #[test]
    fn bancada_natural_partilha_bando_noturno_e_nao_inclui_membrana() {
        let out = std::env::temp_dir().join(format!("techcraft-phantom-natural-example-{}",std::process::id()));
        make(&out,true,true).unwrap();
        check_natural(&out).unwrap();
        assert!(check_arena(&out,true).is_err());
        let (game, state) = load_natural_phantom(&out.join("mundos").join(CLOCK_SLUG).join("mundo.dvxl"),&out).unwrap();
        assert!((2..=3).contains(&state.flock.len()));
        assert!(state.visual_day_fraction >= 0.65);
        assert_eq!(game.player.unwrap().survival.inventory.count_item(ITEM_PHANTOM_MEMBRANE),0);
        std::fs::remove_dir_all(out).unwrap();
    }

    #[test]
    fn arena_reabre_sem_membrana_precolocada_e_sem_sobrescrever() {
        let out =
            std::env::temp_dir().join(format!("techcraft-phantom-arena-{}", std::process::id()));
        make(&out, false, false).unwrap();
        assert!(make(&out, false, false).is_err());
        assert!(check_arena(&out, false).is_ok());
        assert!(check_arena(&out.join("outra-pasta"), false).is_err());
        let save = out.join("mundos/qa-phantom/mundo.dvxl");
        std::fs::write(&save, b"invalido").unwrap();
        assert!(check_arena(&out, false).is_err());
        assert_eq!(std::fs::read(&save).unwrap(), b"invalido");
        std::fs::remove_dir_all(out).unwrap();
    }
}
