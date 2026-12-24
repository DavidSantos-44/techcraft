//! Cozinha descartável para testar os recipientes e a bigorna sem montar a cena.
use jogo_voxel::{
    alchemy::BrewingStandState,
    block::{ANVIL, BREWING_STAND, ENCHANTING_TABLE, FURNACE, GLOWSTONE, SMOKER, STONE},
    chunk::{Chunk, ChunkPos},
    enchant::{enchant_options, AnvilState, Enchantment},
    furnace::FurnaceState,
    item::{
        ItemRegistry, ItemStack, ITEM_BLAZE_POWDER, ITEM_COAL, ITEM_COOKED_SALMON, ITEM_IRON_INGOT,
        ITEM_BOOK, ITEM_IRON_SWORD, ITEM_LAPIS, ITEM_RAW_IRON, ITEM_SALMON, ITEM_SUGAR, ITEM_WATER_BOTTLE,
        ITEM_ROTTEN_FLESH, ITEM_SPIDER_EYE, ITEM_MILK_BUCKET,
        ITEM_GOLDEN_APPLE, ITEM_PUFFERFISH, ITEM_ITEM_FRAME, ITEM_STICK, ITEM_IRON_CHESTPLATE,
    },
    math::{IVec3, Vec3},
    physics::Player,
    raycast::raycast_selection,
    save::{load_game, save_game_extras, PlayerSave, SaveExtras},
    shell::create_world_entry,
    survival::{GameMode, SurvivalState},
    world::World,
};
use std::{collections::HashMap, error::Error, fs, path::Path};

const SEED: u64 = 42081;
const FLOOR: i32 = 150;
const NAME: &str = "QA Recipientes e Bigorna";
const STATIONS: [(IVec3, jogo_voxel::block::BlockId); 5] = [
    (IVec3::new(3, FLOOR + 1, 4), FURNACE),
    (IVec3::new(6, FLOOR + 1, 4), SMOKER),
    (IVec3::new(9, FLOOR + 1, 4), BREWING_STAND),
    (IVec3::new(12, FLOOR + 1, 4), ANVIL),
    (IVec3::new(13, FLOOR + 1, 4), ENCHANTING_TABLE),
];

fn prepare(root: &Path) -> Result<(), Box<dyn Error>> {
    fs::create_dir(root)?; // Não reutiliza pasta nem toca em arquivos preexistentes.
    let entry = create_world_entry(&root.join("mundos"), NAME, SEED, GameMode::Survival.name())?;
    let mut world = World::new(SEED);
    world.insert_chunk(Chunk::new(ChunkPos::new(0, 0)));
    for z in 1..=14 {
        for x in 1..=14 {
            let edge = x == 1 || x == 14 || z == 1 || z == 14;
            let illuminated =
                (x, z) == (3, 7) || (x, z) == (6, 7) || (x, z) == (9, 7) || (x, z) == (12, 7);
            world.set_block_quiet(
                IVec3::new(x, FLOOR, z),
                if illuminated { GLOWSTONE } else { STONE },
            );
            if edge {
                for dy in 1..=2 {
                    world.set_block_quiet(IVec3::new(x, FLOOR + dy, z), STONE);
                }
            }
        }
    }
    for (pos, block) in STATIONS {
        world.set_block_quiet(pos, block);
    }
    world.relight_positions(&[ChunkPos::new(0, 0)]);

    let items = ItemRegistry::new();
    let stack = |id, count| Some(ItemStack::new(&items, id, count));
    let mut state = SurvivalState::new();
    state.mode = GameMode::Survival;
    state.experience.add(55);
    // Espaço para experimentar comida contaminada sem esperar perder fome.
    state.hunger = 10.0;
    state.saturation = 0.0;
    for (slot, (id, count)) in [
        (ITEM_IRON_SWORD, 1),
        (ITEM_RAW_IRON, 8),
        (ITEM_COAL, 8),
        (ITEM_SALMON, 8),
        (ITEM_WATER_BOTTLE, 1),
        (ITEM_BLAZE_POWDER, 6),
        (ITEM_BOOK, 1),
        (ITEM_LAPIS, 3),
        (ITEM_ROTTEN_FLESH, 1),
        (ITEM_SPIDER_EYE, 1),
        (ITEM_MILK_BUCKET, 1),
        (ITEM_PUFFERFISH, 1),
        (ITEM_GOLDEN_APPLE, 1),
        (ITEM_MILK_BUCKET, 1),
        (ITEM_ITEM_FRAME, 1),
        (ITEM_STICK, 2),
        (ITEM_IRON_CHESTPLATE, 1),
    ]
    .into_iter()
    .enumerate()
    {
        state.inventory.slots[slot] = stack(id, count);
    }
    // Só neste mundo de QA: escolhe uma oferta de Afiação reproduzível
    // para que o livro possa ser produzido da forma normal e usado na espada.
    state.enchant_seed = (0..256u64).find(|&seed| {
        let mut food_trial = state.clone();
        food_trial.enchant_seed = seed;
        food_trial.inventory.selected = 8;
        food_trial.eat_selected(&items)
            && food_trial.effects.has(jogo_voxel::alchemy::EffectKind::Hunger)
            && enchant_options(seed, STATIONS[4].0, stack(ITEM_BOOK, 1).unwrap(), 0, &items)
                .into_iter().any(|o| o.slot == 0 && o.requirement <= 4
                    && (1..=2).contains(&o.result.level(Enchantment::Sharpness))
                    && o.result.iter().count() == 1)
    }).ok_or("nenhuma oferta simples de Afiação para o mundo de QA")?;
    let spawn = Vec3::new(3.5, (FLOOR + 1) as f32, 8.5);
    let player = PlayerSave::new(spawn, 0., -0.28, spawn, state);
    let furnaces = HashMap::from([
        (
            STATIONS[0].0,
            FurnaceState {
                output: stack(ITEM_IRON_INGOT, 4),
                xp_pending: 3.,
                ..FurnaceState::new()
            },
        ),
        (
            STATIONS[1].0,
            FurnaceState {
                output: stack(ITEM_COOKED_SALMON, 4),
                xp_pending: 3.,
                ..FurnaceState::new()
            },
        ),
    ]);
    let mut potions = BrewingStandState::new();
    potions.fuel = stack(ITEM_BLAZE_POWDER, 6);
    potions.ingredient = stack(ITEM_SUGAR, 4);
    potions.bottles[0] = stack(ITEM_WATER_BOTTLE, 1);
    potions.fuel_charges = 17;
    assert!(
        !potions.can_brew(),
        "o suporte não deve consumir combustível antes do teste"
    );
    let brewing = HashMap::from([(STATIONS[2].0, potions)]);
    let anvils = HashMap::from([(STATIONS[3].0, AnvilState::new())]);
    let extras = SaveExtras {
        furnaces: &furnaces,
        chests: &HashMap::new(),
        button_timers: &HashMap::new(),
        enchanting: &HashMap::new(),
        anvils: &anvils,
        tech: None,
        village: None,
        endgame: None,
        structures: None,
        brewing: Some(&brewing),
        wither: None,
        beacons: None,
    };
    save_game_extras(&world, &player, &extras, &entry.save_path)?;

    let loaded = load_game(&entry.save_path)?;
    assert_eq!(loaded.player, Some(player));
    assert_eq!(loaded.furnaces, furnaces);
    assert_eq!(loaded.brewing, brewing);
    assert_eq!(loaded.world.chunk_count(), 1);
    assert!(loaded
        .anvils
        .get(&STATIONS[3].0)
        .is_none_or(|anvil| anvil.left.is_none()));
    let mut steps = 0u32;
    let mut walking = Player::new(spawn);
    for (pos, id) in STATIONS {
        assert_eq!(loaded.world.get_block(pos), id);
        while walking.pos.x < pos.x as f32 + 0.3 {
            walking.update(&loaded.world, Vec3::new(1., 0., 0.), false, false, 0.05);
            steps += 1;
            assert!(steps < 80 && (walking.pos.y - spawn.y).abs() < 0.01);
            assert!(!walking.in_water && !walking.in_lava && !walking.flying);
        }
        let target = Vec3::new(pos.x as f32 + 0.5, pos.y as f32 + 0.45, pos.z as f32 + 0.5);
        let eye = walking.eye();
        assert_eq!(
            raycast_selection(&loaded.world, eye, target - eye, 4.5).map(|hit| hit.block),
            Some(pos)
        );
    }
    println!("CONTAINER_ROOM_OK seed={SEED} stations=5 chunks=1 steps={steps}");
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args_os().skip(1);
    let root = args.next().ok_or("uso: dot_qa_estacoes PASTA_NOVA")?;
    if args.next().is_some() {
        return Err("argumento inesperado".into());
    }
    prepare(Path::new(&root))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gerador_protege_pasta_existente_e_reabre_as_cinco_estacoes() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root =
            std::env::temp_dir().join(format!("tc-recipientes-{}-{stamp}", std::process::id()));
        prepare(&root).unwrap();
        let entry = jogo_voxel::shell::list_worlds(&root.join("mundos"))
            .pop()
            .unwrap();
        let before = fs::read(&entry.save_path).unwrap();
        assert!(prepare(&root).is_err());
        assert_eq!(fs::read(&entry.save_path).unwrap(), before);
        fs::remove_dir_all(root).unwrap();
        println!("CONTAINER_ROOM_REFUSAL_OK existing_unchanged=1");
    }
}
