//! Mundo descartável para comparar os ícones de oito itens no inventário Criativo.
use jogo_voxel::{
    block::STONE,
    item::{
        ItemRegistry, ItemStack, ITEM_BEETROOT, ITEM_BEETROOT_SEEDS, ITEM_BEETROOT_SOUP,
        ITEM_CHEST, ITEM_COMPARATOR, ITEM_MINECART, ITEM_OAK_BOAT, ITEM_REPEATER, ITEM_SADDLE,
    },
    math::{IVec3, Vec3},
    save::{load_game, save_game, PlayerSave},
    shell::create_world_entry,
    survival::{GameMode, SurvivalState},
    world::World,
};
use std::{collections::HashMap, path::Path};

const TITLE: &str = "QA Icones do Inventario";
const SEED: u64 = 0x4943_4F4E_32;
const FLOOR: i32 = 212;

fn make(path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir(path)?;
    let mut world = World::new(SEED);
    for x in -8..=8 {
        for z in -8..=8 {
            world.set_block_quiet(IVec3::new(x, FLOOR, z), STONE);
        }
    }
    let items = ItemRegistry::new();
    let mut state = SurvivalState::new();
    state.mode = GameMode::Creative;
    // Primeira linha do inventário principal, sem mudar a barra.
    let expected = [
        ITEM_OAK_BOAT,
        ITEM_MINECART,
        ITEM_SADDLE,
        ITEM_BEETROOT,
        ITEM_BEETROOT_SEEDS,
        ITEM_BEETROOT_SOUP,
        ITEM_REPEATER,
        ITEM_COMPARATOR,
        ITEM_CHEST,
    ];
    for (idx, id) in expected.into_iter().enumerate() {
        state.inventory.slots[9 + idx] = Some(ItemStack::new(&items, id, 1));
    }
    let at = Vec3::new(0.5, FLOOR as f32 + 1., 0.5);
    let player = PlayerSave::new(at, 0., 0.25, at, state);
    let entry = create_world_entry(&path.join("mundos"), TITLE, SEED, GameMode::Creative.name())?;
    save_game(&world, &player, &HashMap::new(), &entry.save_path)?;
    let reloaded = load_game(&entry.save_path)?
        .player
        .ok_or("Jogador ausente")?;
    assert_eq!(reloaded.survival.mode, GameMode::Creative);
    let slots = &reloaded.survival.inventory.slots;
    assert!(slots[..9].iter().all(Option::is_none));
    for (idx, id) in expected.into_iter().enumerate() {
        assert_eq!(slots[9 + idx], Some(ItemStack::new(&items, id, 1)));
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let out = args.next().ok_or("uso: dot_qa_icones_menu <pasta nova>")?;
    if args.next().is_some() {
        return Err("informe somente uma pasta nova".into());
    }
    make(Path::new(&out))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bancada_reabre_no_criativo_com_oito_icones_e_um_controle() {
        let out =
            std::env::temp_dir().join(format!("techcraft-icones-menu-{}", std::process::id()));
        make(&out).unwrap();
        assert!(make(&out).is_err());
        std::fs::remove_dir_all(out).unwrap();
    }
}
