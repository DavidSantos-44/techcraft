use jogo_voxel::{
    block::{
        dragon_head_block, AIR, ENDER_CHEST, GLASS, GLOWSTONE, GOLD_BLOCK, PURPUR_BLOCK,
        PURPUR_PILLAR_Y, VOID_STONE,
    },
    chunk::ChunkPos,
    dimension::Dimension,
    endgame::EndgameState,
    item::{ItemRegistry, ItemStack, ITEM_IRON_PICKAXE, ITEM_PURPUR_BLOCK},
    math::{IVec3, Vec3},
    save::{load_game, save_game_dimensions, PlayerSave, SaveExtras, SAVE_VERSION_DRAGON_TROPHY},
    shell::create_world_entry,
    survival::{GameMode, SurvivalState},
    world::World,
};
use std::{collections::HashMap, path::Path};

const NAME: &str = "QA Troféu do Dragão";
const SEED: u64 = 37210;
const X: i32 = 160;
const Y: i32 = 210;
const Z: i32 = 160;

fn p(x: i32, y: i32, z: i32) -> IVec3 {
    IVec3::new(X + x, Y + y, Z + z)
}

fn make(root: &Path) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir(root)?;
    let mut world = World::new_dimension(SEED, Dimension::Final);
    for z in -10_i32..=8 {
        let bow = if z < -4 { 6 - (-4 - z) / 2 } else { 6 };
        for x in -bow..=bow {
            world.set_block_quiet(p(x, -2, z), VOID_STONE);
            let edge = x.abs() == bow || z == -10 || z == 8;
            world.set_block_quiet(
                p(x, -1, z),
                if x % 4 == 0 && z % 3 == 0 {
                    GLOWSTONE
                } else {
                    PURPUR_BLOCK
                },
            );
            for y in 0..=2 {
                world.set_block_quiet(p(x, y, z), if edge { GLASS } else { AIR });
            }
        }
    }
    let head = dragon_head_block(true, 1);
    for (pos, id) in [
        (p(0, -1, -1), GOLD_BLOCK),
        (p(0, 0, -2), PURPUR_BLOCK),
        (p(0, 1, -2), PURPUR_PILLAR_Y),
        (p(0, 1, -1), head),
        (p(3, 0, 0), ENDER_CHEST),
        (p(-3, 0, 0), PURPUR_BLOCK),
        (p(-3, 1, 0), PURPUR_PILLAR_Y),
    ] {
        world.set_block_quiet(pos, id);
    }
    world.relight_area(ChunkPos::from_world(X, Z));
    let feet = Vec3::new(X as f32 + 0.5, Y as f32, Z as f32 + 3.5);
    let mut survival = SurvivalState::new();
    let items = ItemRegistry::new();
    survival.inventory.slots[0] = Some(ItemStack::new(&items, ITEM_IRON_PICKAXE, 1));
    survival.inventory.slots[1] = Some(ItemStack::new(&items, ITEM_PURPUR_BLOCK, 16));
    let player = PlayerSave::new(feet, 0., 0., feet, survival);
    let endgame = EndgameState {
        boss_defeated: true,
        ..EndgameState::default()
    };
    let extra = SaveExtras {
        furnaces: &HashMap::new(),
        chests: &HashMap::new(),
        button_timers: &HashMap::new(),
        enchanting: &HashMap::new(),
        anvils: &HashMap::new(),
        tech: None,
        village: None,
        endgame: Some(&endgame),
        structures: None,
        brewing: None,
        wither: None,
        beacons: None,
    };
    let entry = create_world_entry(&root.join("mundos"), NAME, SEED, GameMode::Survival.name())?;
    save_game_dimensions(SEED, &world, &player, &extra, &[], &entry.save_path)?;
    let back = load_game(&entry.save_path)?;
    assert_eq!(back.versao, SAVE_VERSION_DRAGON_TROPHY);
    assert_eq!(back.dimension, Dimension::Final);
    assert!(back.endgame.boss_defeated);
    assert_eq!(back.world.get_block(p(0, 1, -1)), head);
    assert_eq!(back.world.get_block(p(3, 0, 0)), ENDER_CHEST);
    assert_eq!(back.player.as_ref(), Some(&player));
    assert!(back.world.drop_records().is_empty());
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let out = args
        .next()
        .ok_or("uso: dot_qa_trofeu_dragao <pasta-nova>")?;
    if args.next().is_some() {
        return Err("informe só uma pasta nova".into());
    }
    make(Path::new(&out))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn convés_abre_em_sobrevivencia_sem_dragao_e_sem_sobrescrever_pasta() {
        let tmp = std::env::temp_dir().join(format!(
            "tc-trofeu-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        make(&tmp).unwrap();
        let list = std::fs::read_dir(tmp.join("mundos")).unwrap().count();
        assert_eq!(list, 1);
        assert!(make(&tmp).is_err());
        std::fs::remove_dir_all(tmp).unwrap();
    }
}
