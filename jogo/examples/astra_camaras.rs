use jogo_voxel::{
    camara_desafio::{plano, BASE, CHAVE, MACA, MATRIZ, PRESSAGIO, SOMBRIA},
    generation::generate_chunk,
    item::{ItemId, ItemRegistry, ItemStack, ITEM_BREAD, ITEM_DIAMOND_SWORD, ITEM_HONEYCOMB},
    math::{IVec3, Vec3},
    save::{load_game, save_game, PlayerSave},
    shell::create_world_entry,
    sign::SignPose,
    survival::{GameMode, SurvivalState},
    world::World,
};
use std::{collections::HashMap, path::PathBuf};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let dir = PathBuf::from(args.next().ok_or("indique uma pasta nova")?);
    let escuro = match args.next().as_deref().and_then(|a| a.to_str()) {
        None => false,
        Some("eclipse") => true,
        _ => return Err("use eclipse ou omita o modo".into()),
    };
    std::fs::create_dir(&dir)?;
    let seed = 7;
    let (p, y, espelho) = plano(seed, 0, 0);
    let mut w = World::new(seed);
    let mut chunk = generate_chunk(seed, p);
    jogo_voxel::camara_desafio::gerar(seed, &mut chunk);
    chunk.edited = true;
    w.insert_chunk(chunk);
    let (x, z) = (p.x * 16, p.z * 16);
    let placa = IVec3::new(x + 8, y + 3, z + 12);
    let pose = SignPose::Standing(8);
    assert!(w.place_sign(placa, pose));
    for side in 0..2 {
        assert!(w.set_sign_text(
            placa,
            pose.id(),
            side,
            [
                "Desca a escada",
                "Venca as ondas",
                "Pegue a chave",
                "Abra o cofre"
            ]
            .map(str::to_owned)
        ));
    }
    w.camaras.pressagio = escuro;
    let mut s = SurvivalState::new();
    s.mode = GameMode::Survival;
    let r = ItemRegistry::new();
    for (i, id) in [
        ITEM_DIAMOND_SWORD,
        MACA,
        ITEM_BREAD,
        PRESSAGIO,
        CHAVE,
        SOMBRIA,
        ItemId(BASE + 16),
        ItemId(BASE + 24),
        ITEM_HONEYCOMB,
    ]
    .into_iter()
    .enumerate()
    {
        s.inventory.slots[i] = Some(ItemStack::new(&r, id, if i == 2 { 16 } else { 1 }));
    }
    let feet = Vec3::new(x as f32 + 8.5, (y + 3) as f32, z as f32 + 14.);
    let player = PlayerSave::new(feet, 0., 0., feet, s);
    let e = create_world_entry(
        &dir.join("mundos"),
        "QA Camara da Patina",
        seed,
        GameMode::Survival.name(),
    )?;
    save_game(&w, &player, &HashMap::new(), &e.save_path)?;
    let g = load_game(&e.save_path)?;
    assert_eq!(
        g.world
            .get_block(IVec3::new(x + if espelho { 7 } else { 8 }, y + 1, z + 5)),
        MATRIZ
    );
    assert_eq!(g.world.camaras.pressagio, escuro);
    assert!(g.world.sign_texts().contains_key(&placa));
    assert_eq!(
        g.player.unwrap().survival.inventory.slots[1].unwrap().item,
        MACA
    );
    println!("Camara reaberta em {feet:?}, eclipse={escuro}");
    Ok(())
}
