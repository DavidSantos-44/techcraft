//! Bancada descartável: não lê, migra ou sobrescreve mundos existentes.
use jogo_voxel::{
    block::{CHORUS_FLOWER, CHORUS_STEM, GLASS, GLOWSTONE, GOLD_BLOCK, STONE, VOID_STONE},
    chunk::ChunkPos,
    item::{
        ItemRegistry, ItemStack, ITEM_ARROW, ITEM_BOW, ITEM_CHORUS_FLOWER, ITEM_DIAMOND_PICKAXE,
    },
    math::{IVec3, Vec3},
    save::{load_game, save_game, PlayerSave},
    shell::create_world_entry,
    survival::{GameMode, SurvivalState},
    world::World,
};
use std::{collections::HashMap, path::Path};

const TITLE: &str = "QA Flor do Coro";
const SEED: u64 = 314729;
const Y: i32 = 210;
fn at(x: i32, dy: i32, z: i32) -> IVec3 {
    IVec3::new(x, Y + dy, z)
}

fn make(root: &Path) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir(root)?;
    let mut world = World::new(SEED);
    for x in -13_i32..=13 {
        for z in -14_i32..=12 {
            let boundary = x.abs() == 13 || z == -14 || z == 12;
            for y in -3..=-2 {
                world.set_block_quiet(at(x, y, z), STONE);
            }
            world.set_block_quiet(
                at(x, -1, z),
                if x % 6 == 0 && z % 6 == 0 {
                    GLOWSTONE
                } else {
                    STONE
                },
            );
            if boundary {
                for y in 0..=2 {
                    world.set_block_quiet(at(x, y, z), GLASS);
                }
            }
        }
    }
    for (p, id) in [
        // Flor baixa à frente para colher à mão.
        (at(0, -1, 0), VOID_STONE),
        (at(0, 0, 0), CHORUS_FLOWER),
        // Pedra do End vazia com borda dourada à direita para replantar.
        (at(4, -1, 0), VOID_STONE),
        (at(3, -1, 0), GOLD_BLOCK),
        (at(4, -1, 1), GOLD_BLOCK),
        (at(5, -1, 0), GOLD_BLOCK),
        // Atrás da bancada direita: pedestal a quebrar, não a flor.
        (at(4, 0, -5), VOID_STONE),
        (at(4, 1, -5), CHORUS_FLOWER),
        // Alvo alto e livre à esquerda para usar o arco.
        (at(-5, -1, -5), VOID_STONE),
        (at(-5, 0, -5), CHORUS_STEM),
        (at(-5, 1, -5), CHORUS_STEM),
        (at(-5, 2, -5), CHORUS_FLOWER),
    ] {
        world.set_block_quiet(p, id);
    }
    for p in [
        ChunkPos::new(0, 0),
        ChunkPos::new(0, -1),
        ChunkPos::new(-1, -1),
        ChunkPos::new(-1, 0),
    ] {
        world.relight_area(p);
    }
    let spawn = Vec3::new(0.5, Y as f32, 4.5);
    let mut survival = SurvivalState::new();
    let items = ItemRegistry::new();
    for (slot, item, n) in [
        (0, ITEM_BOW, 1),
        (1, ITEM_DIAMOND_PICKAXE, 1),
        (2, ITEM_ARROW, 12),
    ] {
        survival.inventory.slots[slot] = Some(ItemStack::new(&items, item, n));
    }
    let player = PlayerSave::new(spawn, 0., -0.28, spawn, survival);
    let entry = create_world_entry(&root.join("mundos"), TITLE, SEED, GameMode::Survival.name())?;
    save_game(&world, &player, &HashMap::new(), &entry.save_path)?;
    let back = load_game(&entry.save_path)?;
    for p in [at(0, 0, 0), at(4, 1, -5), at(-5, 2, -5)] {
        assert_eq!(back.world.get_block(p), CHORUS_FLOWER);
        assert!(jogo_voxel::farming::chorus_flower_supported(&back.world, p));
    }
    assert_eq!(back.world.get_block(at(4, -1, 0)), VOID_STONE);
    let inventory = back.player.ok_or("jogador QA ausente")?.survival.inventory;
    assert_eq!(inventory.count_item(ITEM_ARROW), 12);
    assert_eq!(inventory.count_item(ITEM_CHORUS_FLOWER), 0);
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let target = args.next().ok_or("use dot_qa_flor_coro <pasta nova>")?;
    if args.next().is_some() {
        return Err("informe somente a pasta nova".into());
    }
    make(Path::new(&target))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn monta_tres_estacoes_reabre_e_nao_sobrescreve_mundo() {
        let path = std::env::temp_dir().join(format!("techcraft-flor-coro-{}", std::process::id()));
        make(&path).unwrap();
        assert!(make(&path).is_err());
        std::fs::remove_dir_all(path).unwrap();
    }
}
