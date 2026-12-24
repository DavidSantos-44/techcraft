//! Gera uma raiz QA nova e confirma a reabertura pelo codec do jogo.
use jogo_voxel::{
    chunk::ChunkPos,
    cidade_ancestral::{
        ruinas::{baus, centro},
        FRAGMENTO, GRITADOR, ITEM_GRITADOR, ITEM_SENSOR, SENSOR,
    },
    generation::generate_cidade_qa_chunk,
    item::*,
    math::{IVec3, Vec3},
    save::{load_game, save_game_extras, PlayerSave, SaveExtras},
    shell::create_world_entry,
    sign::SignPose,
    structures::{activate_structures, StructureState},
    survival::{GameMode, SurvivalState},
    world::World,
};
use std::{collections::HashMap, path::PathBuf};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let raiz = PathBuf::from(args.next().ok_or("uso: astra_cidade <pasta-nova>")?);
    if args.next().is_some() {
        return Err("informe somente a pasta".into());
    }
    std::fs::create_dir(&raiz)?;
    let seed = 7;
    let c = centro(seed, 0, 0);
    let cp = ChunkPos::from_world(c.x, c.z);
    let mut w = World::new(seed);
    let mut chunks = Vec::new();
    for x in -2..=2 {
        for z in -2..=2 {
            let mut chunk = generate_cidade_qa_chunk(seed, cp.offset(x, z));
            chunk.edited = true;
            chunks.push(chunk)
        }
    }
    w.insert_chunks_batch(chunks);
    let placa = c + IVec3::new(0, 1, 33);
    let pose = SignPose::Standing(8);
    assert!(w.place_sign(placa, pose));
    for side in 0..2 {
        assert!(w.set_sign_text(
            placa,
            pose.id(),
            side,
            [
                "Agache na la",
                "Corra no piso",
                "4 gritos: fuja",
                "Bau na torre"
            ]
            .map(str::to_owned)
        ));
    }
    let feet = Vec3::new(c.x as f32 + 1.5, c.y as f32 + 1., c.z as f32 + 35.5);
    let mut s = SurvivalState::new();
    s.mode = GameMode::Survival;
    let items = ItemRegistry::new();
    for (slot, (item, n)) in [
        (ITEM_WOOL, 24),
        (ITEM_DIAMOND_SWORD, 1),
        (ITEM_BREAD, 8),
        (ITEM_BOW, 1),
        (ITEM_ARROW, 24),
        (ITEM_SENSOR, 1),
        (ITEM_GRITADOR, 1),
        (ITEM_REDSTONE_LAMP, 1),
    ]
    .into_iter()
    .enumerate()
    {
        s.inventory.slots[slot] = Some(ItemStack::new(&items, item, n));
    }
    let player = PlayerSave::new(feet, 0., 0., feet, s);
    let mut estruturas = StructureState::default();
    let mut baus_qa = HashMap::new();
    activate_structures(
        seed,
        &w,
        &mut baus_qa,
        &mut estruturas,
        &items,
        feet.x,
        feet.z,
    );
    let extras = SaveExtras {
        chests: &baus_qa,
        structures: Some(&estruturas),
        furnaces: &HashMap::new(),
        button_timers: &HashMap::new(),
        enchanting: &HashMap::new(),
        anvils: &HashMap::new(),
        tech: None,
        village: None,
        endgame: None,
        brewing: None,
        wither: None,
        beacons: None,
    };
    let e = create_world_entry(
        &raiz.join("mundos"),
        "QA Cidade do Silencio",
        seed,
        GameMode::Survival.name(),
    )?;
    save_game_extras(&w, &player, &extras, &e.save_path)?;
    let g = load_game(&e.save_path)?;
    assert_eq!(g.player.unwrap().pos, feet);
    assert!(g.world.sign_texts().contains_key(&placa));
    assert_eq!(g.world.get_block(c + IVec3::new(3, 1, 30)), SENSOR);
    assert_eq!(g.world.get_block(c + IVec3::new(-3, 1, 30)), GRITADOR);
    for p in baus(c) {
        assert!(g.structures.delivered.contains(&p));
        let slots = &g.chests[&p].slots;
        assert_eq!(slots[1].unwrap().item, FRAGMENTO);
        assert!(
            slots[0]
                .unwrap()
                .enchants
                .level(jogo_voxel::enchant::Enchantment::PassoVelado)
                > 0
        );
    }
    println!("CIDADE_OK centro={c:?} entrada={feet:?} baus=4 reabertura=1");
    Ok(())
}
