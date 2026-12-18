//! Bancada exclusiva para voo, combate e uso da membrana.
use jogo_voxel::{
    block::{ANVIL, GLASS, GLOWSTONE, GOLD_BLOCK, STONE},
    chunk::ChunkPos,
    item::{ItemRegistry, ItemStack, ITEM_DIAMOND_SWORD, ITEM_ELYTRA, ITEM_PHANTOM_MEMBRANE},
    math::IVec3,
    phantom_arena::{
        arena_state, is_arena_save, stamp_signature, ArenaState, FLOOR_Y, NAME, PLAYER_FEET, SEED,
    },
    save::{load_game, save_game, PlayerSave},
    shell::create_world_entry,
    survival::{GameMode, SurvivalState},
    world::World,
};
use std::{collections::HashMap, path::Path};

fn make(root: &Path) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir(root)?;
    let root = root.canonicalize()?;
    let mut world = World::new(SEED);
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
    assert!(stamp_signature(&mut world));
    world.relight_area(ChunkPos::new(0, 0));
    let items = ItemRegistry::new();
    let mut survival = SurvivalState::new();
    survival.inventory.slots[0] = Some(ItemStack::new(&items, ITEM_DIAMOND_SWORD, 1));
    let mut elytra = ItemStack::new(&items, ITEM_ELYTRA, 1);
    elytra.durability = Some(216);
    survival.inventory.slots[1] = Some(elytra);
    survival.experience.add(80);
    let player = PlayerSave::new(PLAYER_FEET, 0., 0.26, PLAYER_FEET, survival);
    let entry = create_world_entry(&root.join("mundos"), NAME, SEED, GameMode::Survival.name())?;
    save_game(&world, &player, &HashMap::new(), &entry.save_path)?;
    assert!(is_arena_save(&entry.save_path, &root));
    let loaded = load_game(&entry.save_path)?;
    assert_eq!(arena_state(&loaded.world), Some(ArenaState::Ready));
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

fn check_arena(root: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let path = root.join("mundos/qa-phantom/mundo.dvxl");
    if !is_arena_save(&path, root) {
        return Err("save da arena ausente ou fora da pasta da previa".into());
    }
    if arena_state(&load_game(&path)?.world).is_none() {
        return Err("save sem assinatura da arena do phantom".into());
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let out = args
        .next()
        .ok_or("uso: dot_qa_phantom <pasta nova> ou --check <jar local> <raiz QA>")?;
    if out == "--check" {
        let jar = args.next().ok_or("informe o JAR local do Minecraft Java")?;
        let root = args.next().ok_or("informe a pasta da previa")?;
        if args.next().is_some() {
            return Err("argumentos a mais".into());
        }
        jogo_voxel::phantom_arena::check_java_sheet(Path::new(&jar))
            .map_err(|e| format!("textura local do phantom invalida: {e}"))?;
        return check_arena(Path::new(&root));
    }
    if args.next().is_some() {
        return Err("informe somente uma pasta nova".into());
    }
    make(Path::new(&out))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn arena_reabre_sem_membrana_precolocada_e_sem_sobrescrever() {
        let out =
            std::env::temp_dir().join(format!("techcraft-phantom-arena-{}", std::process::id()));
        make(&out).unwrap();
        assert!(make(&out).is_err());
        assert!(check_arena(&out).is_ok());
        assert!(check_arena(&out.join("outra-pasta")).is_err());
        let save = out.join("mundos/qa-phantom/mundo.dvxl");
        std::fs::write(&save, b"invalido").unwrap();
        assert!(check_arena(&out).is_err());
        assert_eq!(std::fs::read(&save).unwrap(), b"invalido");
        std::fs::remove_dir_all(out).unwrap();
    }
}
