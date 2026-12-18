use jogo_voxel::{
    block::{AIR, CHEST, CRAFTING_TABLE, ENDER_CHEST, GLASS, GLOWSTONE, GOLD_BLOCK, STONE},
    chunk::ChunkPos,
    item::{
        ItemRegistry, ItemStack, ITEM_DIAMOND, ITEM_ENDER_CHEST, ITEM_EYE_OF_ENDER, ITEM_OBSIDIAN,
    },
    math::{IVec3, Vec3},
    save::{load_game, save_game, PlayerSave, SAVE_VERSION_ENDER_STORAGE},
    shell::create_world_entry,
    survival::{GameMode, SurvivalState},
    world::World,
};
use std::{collections::HashMap, path::Path};

const NAME: &str = "QA Baú do Ender";
const Y: i32 = 210;
fn p(x: i32, y: i32, z: i32) -> IVec3 {
    IVec3::new(x, Y + y, z)
}

fn make(root: &Path) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir(root)?;
    let seed = 21833;
    let mut world = World::new(seed);
    for x in -24_i32..=24 {
        for z in -24_i32..=24 {
            let edge = x.abs() == 24 || z.abs() == 24;
            for h in -5..=-2 {
                world.set_block_quiet(p(x, h, z), STONE);
            }
            world.set_block_quiet(
                p(x, -1, z),
                if x % 8 == 0 && z % 8 == 0 {
                    GLOWSTONE
                } else {
                    STONE
                },
            );
            for h in 0..=2 {
                world.set_block_quiet(p(x, h, z), if edge { GLASS } else { AIR });
            }
        }
    }
    for x in [-3, 3] {
        world.set_block_quiet(p(x, -1, 0), GOLD_BLOCK);
        world.set_block_quiet(p(x, 0, 0), ENDER_CHEST);
    }
    world.set_block_quiet(p(0, 0, 0), CHEST);
    world.set_block_quiet(p(6, 0, 0), CRAFTING_TABLE);
    world.relight_area(ChunkPos::new(0, 0));
    let feet = Vec3::new(0.5, Y as f32, -3.5);
    let items = ItemRegistry::new();
    let mut state = SurvivalState::new();
    for (slot, item, count) in [
        (0, ITEM_DIAMOND, 3),
        (1, ITEM_ENDER_CHEST, 1),
        (2, ITEM_OBSIDIAN, 8),
        (3, ITEM_EYE_OF_ENDER, 1),
    ] {
        state.inventory.slots[slot] = Some(ItemStack::new(&items, item, count));
    }
    let player = PlayerSave::new(feet, std::f32::consts::PI, -0.25, feet, state);
    let entry = create_world_entry(&root.join("mundos"), NAME, seed, GameMode::Survival.name())?;
    save_game(&world, &player, &HashMap::new(), &entry.save_path)?;
    let reopened = load_game(&entry.save_path)?;
    assert_eq!(reopened.versao, SAVE_VERSION_ENDER_STORAGE);
    assert_eq!(reopened.world.get_block(p(-3, 0, 0)), ENDER_CHEST);
    assert_eq!(reopened.world.get_block(p(3, 0, 0)), ENDER_CHEST);
    assert_eq!(reopened.world.get_block(p(0, 0, 0)), CHEST);
    assert!(reopened.chests.is_empty());
    let alive = reopened.player.unwrap().survival;
    assert_eq!(alive.inventory.count_item(ITEM_DIAMOND), 3);
    assert_eq!(alive.inventory.count_item(ITEM_ENDER_CHEST), 1);
    assert!(alive.ender_storage().is_none());
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let out = args.next().ok_or("uso: dot_qa_bau_ender <pasta-nova>")?;
    if args.next().is_some() {
        return Err("informe só uma pasta nova".into());
    }
    make(Path::new(&out))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cenario_isolado_reabre_e_nao_sobrescreve() {
        let tmp = std::env::temp_dir().join(format!(
            "techcraft-bau-ender-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        make(&tmp).unwrap();
        assert!(make(&tmp).is_err());
        std::fs::remove_dir_all(tmp).unwrap();
    }
}
