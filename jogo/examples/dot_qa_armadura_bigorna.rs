//! Mundo descartável de Sobrevivência: o inventário pessoal mostra o retrato.
use std::{collections::HashMap, path::Path};
use jogo_voxel::{
    block::{AIR, ANVIL, STONE}, chunk::ChunkPos, generation::generate_chunk, enchant::{AnvilState, Enchantment},
    item::{ItemRegistry, ItemStack, ITEM_ENCHANTED_BOOK, ITEM_IRON_BOOTS, ITEM_IRON_CHESTPLATE, ITEM_IRON_HELMET,
           ITEM_IRON_LEGGINGS, ITEM_IRON_SWORD},
    math::{IVec3, Vec3}, physics::Player, raycast::raycast,
    save::{load_game, save_game, PlayerSave}, shell::create_world_entry,
    survival::{GameMode, SurvivalState}, world::World,
};

const TITLE: &str = "QA Armadura e Bigorna";
const SEED: u64 = 20261218;

fn make(out: &Path) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir(out)?;
    let mut world = World::new(SEED);
    let chunk = ChunkPos::new(0, 0);
    world.insert_chunk(generate_chunk(SEED, chunk));
    let floor = (5..=11).flat_map(|x| (5..=11).map(move |z| (x,z)))
        .map(|(x,z)| world.surface_height(x,z)).max().unwrap() + 3;
    for x in 5..=11 {
        for z in 5..=11 {
            for y in floor..=floor+4 {
                world.set_block_quiet(IVec3::new(x,y,z), if y == floor { STONE } else { AIR });
            }
        }
    }
    let anvil = IVec3::new(8, floor+1, 7);
    world.set_block(anvil, ANVIL);
    world.relight_positions(&[chunk]);

    let reg = ItemRegistry::new();
    let mut state = SurvivalState::new();
    state.mode = GameMode::Survival;
    state.experience.add(160);
    for (slot, item) in [
        (0, ITEM_IRON_SWORD), (9, ITEM_IRON_HELMET), (10, ITEM_IRON_CHESTPLATE),
        (11, ITEM_IRON_LEGGINGS), (12, ITEM_IRON_BOOTS),
    ] {
        state.inventory.slots[slot] = Some(ItemStack::new(&reg, item, 1));
    }
    let mut book = ItemStack::new(&reg, ITEM_ENCHANTED_BOOK, 1);
    book.enchants.set(Enchantment::Sharpness, 2);
    state.inventory.slots[1] = Some(book);
    let start = Vec3::new(8.5, (floor+1) as f32, 9.6);
    let entry = create_world_entry(&out.join("mundos"), TITLE, SEED, GameMode::Survival.name())?;
    let p = PlayerSave::new(start, 0., -0.48, start, state);
    save_game(&world, &p, &HashMap::new(), &entry.save_path)?;
    let session = load_game(&entry.save_path)?;
    let mut loaded = session.player.ok_or("jogador ausente")?;
    let mut body = Player::new(loaded.pos);
    body.pitch = loaded.pitch;
    assert_eq!(raycast(&session.world, body.eye(), body.look_dir(), 6.).unwrap().block, anvil);
    assert_eq!(loaded.survival.mode, GameMode::Survival);
    assert!(loaded.survival.armor.iter().all(Option::is_none));
    assert_eq!(loaded.survival.inventory.count_item(ITEM_IRON_SWORD), 1);
    assert!(loaded.survival.experience.level >= 5);
    for (i, id) in [ITEM_IRON_HELMET, ITEM_IRON_CHESTPLATE, ITEM_IRON_LEGGINGS, ITEM_IRON_BOOTS]
        .into_iter().enumerate()
    {
        let stack = loaded.survival.inventory.slots[9 + i].take().unwrap();
        assert_eq!(stack.item, id);
        assert_eq!(reg.get(id).unwrap().armor.unwrap().slot as usize, i);
        loaded.survival.armor[i] = Some(stack);
    }
    assert_eq!(loaded.survival.inventory.slots[1], Some(book));
    let mut anvil_check = AnvilState {
        left: loaded.survival.inventory.slots[0].take(),
        right: loaded.survival.inventory.slots[1].take(),
        ..AnvilState::new()
    };
    let before_xp = loaded.survival.experience.level;
    let preview = anvil_check.preview(&reg).ok_or("livro sem saída na bigorna")?;
    assert!(preview.level_cost > 0 && preview.level_cost <= before_xp);
    let sword = anvil_check.apply(&mut loaded.survival.experience, false, &reg)
        .ok_or("falha de aplicação na bigorna")?;
    assert_eq!(sword.item, ITEM_IRON_SWORD);
    assert_eq!(sword.enchants.level(Enchantment::Sharpness), 2);
    assert_eq!(loaded.survival.experience.level, before_xp - preview.level_cost);
    assert!(anvil_check.left.is_none() && anvil_check.right.is_none());
    loaded.survival.inventory.slots[0] = Some(sword);
    // Round-trip num segundo arquivo. A entrada que o jogador abre continua
    // com a armadura na mochila, de modo que possa ver a troca no retrato.
    let checked = out.join("armadura-verificacao.dvxl");
    save_game(&session.world, &loaded, &HashMap::new(), &checked)?;
    let after = load_game(&checked)?.player.ok_or("jogador ausente")?;
    assert_eq!(loaded.survival.armor, after.survival.armor);
    assert!(after.survival.inventory.slots[9..13].iter().all(Option::is_none));
    assert_eq!(after.survival.inventory.slots[0], Some(sword));
    assert!(after.survival.inventory.slots[1].is_none());
    std::fs::remove_file(checked)?;
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let out = args.next().ok_or("uso: dot_qa_armadura_bigorna <pasta nova>")?;
    if args.next().is_some() { return Err("informe somente uma pasta nova".into()); }
    make(Path::new(&out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gera_armadura_e_bigorna_sem_abrir_criativo_nem_reusar_pasta() {
        let out = std::env::temp_dir().join(format!("tc-armadura-bigorna-{}", std::process::id()));
        make(&out).unwrap();
        assert!(make(&out).is_err());
        std::fs::remove_dir_all(out).unwrap();
    }
}
