//! Cria uma prévia descartável em pasta nova. Execute dentro de jogo/.
use jogo_voxel::{
    block::*,
    chunk::ChunkPos,
    endgame::{fortaleza::*, *},
    generation::generate_chunk,
    item::*,
    math::Vec3,
    save::*,
    shell::create_world_entry,
    structures::*,
    survival::{GameMode, SurvivalState},
    world::World,
};
use std::{collections::HashMap, path::PathBuf};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let pasta = PathBuf::from(std::env::args_os().nth(1).ok_or("informe uma pasta nova")?);
    let seed = 7;
    let c = centros(seed)[3];
    let mut w = World::new(seed);
    let mut chunks = vec![];
    let origem = ChunkPos::from_world(c.x, c.z);
    for z in -2..=2 {
        for x in -2..=2 {
            let mut ch = generate_chunk(seed, origem.offset(x, z));
            ch.edited = true;
            chunks.push(ch);
        }
    }
    w.insert_chunks_batch(chunks);
    for (p, _) in baus(c) {
        assert_eq!(w.get_block(p), CHEST);
    }
    let r = ItemRegistry::new();
    let mut p = SurvivalState::new();
    p.mode = GameMode::Survival;
    for (k, (id, n)) in [
        (ITEM_EYE_OF_ENDER, 16),
        (ITEM_TORCH, 32),
        (ITEM_BREAD, 12),
        (ITEM_DIAMOND_PICKAXE, 1),
    ]
    .into_iter()
    .enumerate()
    {
        p.inventory.slots[k] = Some(ItemStack::new(&r, id, n))
    }
    let inicio = Vec3::new(c.x as f32 + 0.5, c.y as f32 + 1., c.z as f32 + 17.5);
    let player = PlayerSave::new(inicio, 0., 0., inicio, p);
    let mut state = StructureState::default();
    let mut chests = HashMap::new();
    // Mesma entrada do App: o saque das fortalezas não é entregue pelo
    // ativador genérico de templos/naufrágios. Exigir os cinco baús reais.
    assert_eq!(jogo_voxel::fortalezas::activate_stronghold_chests(
        seed, &w, &mut chests, &mut state, &r, inicio.x, inicio.z, |_| {}
    ), 5);
    let extras = SaveExtras {
        furnaces: &HashMap::new(),
        chests: &chests,
        button_timers: &HashMap::new(),
        enchanting: &HashMap::new(),
        anvils: &HashMap::new(),
        tech: None,
        village: None,
        endgame: None,
        structures: Some(&state),
        brewing: None,
        wither: None,
        beacons: None,
    };
    std::fs::create_dir(&pasta)?;
    let e = create_world_entry(
        &pasta.join("mundos"),
        "Fortaleza das quatro alas",
        seed,
        GameMode::Survival.name(),
    )?;
    save_game_extras(&w, &player, &extras, &e.save_path)?;
    let j = load_game(&e.save_path)?;
    for (p, _) in baus(c) {
        assert!(j.structures.delivered.contains(&p));
        assert!(j.chests[&p].slots.iter().any(Option::is_some));
    }
    assert_eq!(
        final_portal_eye_count(&j.world, c),
        stronghold_prefilled_eyes(seed, c).len()
    );
    let guia=format!("Seed 7. Portal em X {} Z {}.\n1. Entrada sul junto à fonte. Arremesse um olho para o norte e siga o corredor.\n2. Contorne a lava. A biblioteca fica no leste, a escada do altar no oeste.\n3. Teste os botões da prisão ao norte.\n4. Coloque um olho, salve e reabra. Complete a moldura e confira o portal.\n",c.x,c.z);
    println!("{guia}");
    std::fs::write(pasta.join("ROTEIRO.txt"), guia)?;
    let t = std::time::Instant::now();
    for _ in 0..1000 {
        std::hint::black_box(stronghold_placements(seed, stronghold_centers(seed)[0]));
    }
    println!("plano ampliado debug {} ns", t.elapsed().as_nanos() / 1000);
    Ok(())
}
