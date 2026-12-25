//! Cria uma entrada de mundo descartável, usando o mesmo gerador do jogo.
use jogo_voxel::{
    chunk::ChunkPos,
    enchant::Enchantment,
    generation::generate_chunk,
    item::*,
    masmorra::*,
    math::{IVec3, Vec3},
    save::{load_game, save_game, PlayerSave},
    shell::create_world_entry,
    survival::{GameMode, SurvivalState},
    world::World,
};
use std::{collections::HashMap, path::PathBuf};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let pasta = PathBuf::from(std::env::args_os().nth(1).ok_or("informe pasta nova")?);
    let seed = 7;
    let mut mundo = World::new(seed);
    let (mut ch, sala) = (-24..=24)
        .flat_map(|x| (-24..=24).map(move |z| ChunkPos::new(x, z)))
        .filter(|&c| candidata(seed, c))
        .find_map(|c| {
            let (x, z) = c.origin();
            let ch = generate_chunk(seed, c);
            let y = (24..110).find(|&y| ch.get(8, y, 8) == GERADOR)?;
            let s = Sala::nova(seed, IVec3::new(x + 8, y, z + 8));
            s.baus[1].is_some().then_some((ch, s))
        })
        .ok_or("nenhuma sala com dois baús")?;
    let q = sala.p;
    let r = sala.raio;
    // A prévia deve reabrir com a sala residente, mesmo antes do streaming.
    ch.edited = true;
    mundo.insert_chunk(ch);
    let inicio = Vec3::new(q.x as f32 + 0.5, q.y as f32, q.z as f32 + r as f32 - 0.5);
    let reg = ItemRegistry::new();
    let mut estado = SurvivalState::new();
    for (i, (id, n)) in [
        (ITEM_DIAMOND_SWORD, 1),
        (ITEM_TORCH, 24),
        (ITEM_DIAMOND_PICKAXE, 1),
        (ITEM_BREAD, 16),
        (ITEM_DIAMOND_PICKAXE, 1),
    ]
    .into_iter()
    .enumerate()
    {
        let mut pilha = ItemStack::new(&reg, id, n);
        if i == 4 {
            pilha.enchants.set(Enchantment::SilkTouch, 1)
        }
        estado.inventory.slots[i] = Some(pilha);
    }
    let jogador = PlayerSave::new(inicio, 0., -0.25, inicio, estado);
    std::fs::create_dir(&pasta)?;
    let e = create_world_entry(
        &pasta.join("mundos"),
        "Masmorra - sala das brasas",
        seed,
        GameMode::Survival.name(),
    )?;
    save_game(&mundo, &jogador, &HashMap::new(), &e.save_path)?;
    let volta = load_game(&e.save_path)?;
    assert_eq!(volta.world.get_block(q), GERADOR);
    assert!(Gerador::novo(sala.tipo).ativo(&volta.world, q, inicio));
    let roteiro=format!("Gerador em {q:?}. Observe a onda. Ponha tochas junto à grade. Abra os baús nos cantos. Quebre a base da parede lateral no meio e bata no peixe-prata com a mão. Teste Toque Suave no quinto slot. Quebre a grade com a picareta comum.");
    std::fs::write(pasta.join("ROTEIRO.txt"), &roteiro)?;
    println!("{sala:?} {roteiro}");
    Ok(())
}
