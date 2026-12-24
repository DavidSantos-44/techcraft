//! Prévia autocontida. Recusa sobrescrever uma raiz existente.
use jogo_voxel::{
    bastiao::*,
    chunk::ChunkPos,
    dimension::Dimension,
    generation::generate_infernal_chunk,
    item::*,
    math::IVec3,
    save::{load_game, save_game_dimensions, PlayerSave, SaveExtras},
    shell::create_world_entry,
    sign::SignPose,
    structures::StructureState,
    survival::{GameMode, SurvivalState},
    world::World,
};
use std::{collections::HashMap, path::PathBuf};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let raiz = PathBuf::from(std::env::args_os().nth(1).ok_or("informe uma pasta nova")?);
    std::fs::create_dir(&raiz)?;
    let seed = 7;
    let mut w = World::new_dimension(seed, Dimension::Infernal);
    let c = centro(w.seed, Variante::Tesouro);
    let cp = ChunkPos::from_world(c.x, c.z);
    let mut chunks = vec![];
    for x in -2..=2 {
        for z in -2..=2 {
            let mut ch = generate_infernal_chunk(w.seed, cp.offset(x, z));
            ch.edited = true;
            chunks.push(ch);
        }
    }
    w.insert_chunks_batch(chunks);
    let placa = c + IVec3::new(-2, 1, 24);
    let pose = SignPose::Standing(8);
    assert!(w.place_sign(placa, pose));
    for lado in 0..2 {
        assert!(w.set_sign_text(
            placa,
            pose.id(),
            lado,
            ["Q: ouro", "Sela a direita", "Vara na lava", "Bau no centro"].map(str::to_owned)
        ))
    }
    let mut e = Estado::default();
    e.povoar(&w, Variante::Tesouro);
    assert_eq!(e.animais.len(), 4);
    w.bastiao = e;
    let reg = ItemRegistry::new();
    let mut estado = StructureState::default();
    let mut caixas = HashMap::new();
    assert_eq!(
        baus(&w, Variante::Tesouro, &mut estado, &mut caixas, &reg).len(),
        2
    );
    let mut s = SurvivalState::new();
    s.mode = GameMode::Survival;
    s.armor[3] = Some(ItemStack::new(&reg, BOTAS, 1));
    for (i, (id, n)) in [
        (ITEM_GOLD_INGOT, 12),
        (ITEM_SADDLE, 1),
        (VARA, 1),
        (ITEM_DIAMOND_SWORD, 1),
        (ITEM_DIAMOND_PICKAXE, 1),
        (ITEM_GOLDEN_APPLE, 5),
        (ITEM_COOKED_PORK, 16),
    ]
    .into_iter()
    .enumerate()
    {
        s.inventory.slots[i] = Some(ItemStack::new(&reg, id, n));
    }
    let pos = meio(c + IVec3::new(0, 1, 25));
    let jogador = PlayerSave::new(pos, 0., 0., pos, s);
    let entrada = create_world_entry(
        &raiz.join("mundos"),
        "QA Bastiao do Nether",
        seed,
        GameMode::Survival.name(),
    )?;
    let vazio = SaveExtras {
        furnaces: &HashMap::new(),
        chests: &HashMap::new(),
        button_timers: &HashMap::new(),
        enchanting: &HashMap::new(),
        anvils: &HashMap::new(),
        tech: None,
        village: None,
        endgame: None,
        structures: None,
        brewing: None,
        wither: None,
        beacons: None,
    };
    let ativo = SaveExtras {
        village: None,
        structures: Some(&estado),
        chests: &caixas,
        ..vazio
    };
    let superficie = World::new(seed);
    let fim = World::new_dimension(seed, Dimension::Final);
    save_game_dimensions(
        seed,
        &w,
        &jogador,
        &ativo,
        &[(&superficie, &vazio), (&fim, &vazio)],
        &entrada.save_path,
    )?;
    let jogo = load_game(&entrada.save_path)?;
    assert_eq!(jogo.dimension, Dimension::Infernal);
    assert_eq!(jogo.world.bastiao.animais, w.bastiao.animais);
    assert_eq!(jogo.world.get_block(placa), pose.id());
    assert_eq!(jogo.chests.len(), 2);
    assert_eq!(jogo.structures.delivered, estado.delivered);
    assert_eq!(jogo.player.as_ref(), Some(&jogador));
    println!("BASTIAO_OK entrada={pos:?} centro={c:?} baus=2 animais=4");
    Ok(())
}
