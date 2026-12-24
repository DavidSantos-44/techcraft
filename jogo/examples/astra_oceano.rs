use jogo_voxel::{
    block::*,
    boat::BoatFleet,
    chunk::ChunkPos,
    enchant::Enchantment,
    generation::{generate_chunk, SEA_LEVEL},
    item::*,
    math::Vec3,
    oceano::*,
    save::{load_game, save_game, PlayerSave},
    shell::create_world_entry,
    survival::{GameMode, SurvivalState},
    world::World,
};
use std::{collections::HashMap, path::PathBuf};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = PathBuf::from(std::env::args_os().nth(1).ok_or("pasta nova")?);
    let seed = 7;
    let p = plano(seed).ok_or("oceano profundo ausente")?;
    println!("{p:?}");
    let mut world = World::new(seed);
    world.oceano.visitado = true;
    let q = p.centro;
    let cp = ChunkPos::from_world(q.x, q.z);
    world.insert_chunks_batch(
        (-1..=1)
            .flat_map(|a| (-1..=1).map(move |b| generate_chunk(seed, cp.offset(a, b))))
            .collect(),
    );
    for a in -2..=2 {
        for b in -2..=4 {
            world.set_block_quiet(p.em(a, 18, b), if b >= 3 { SPRUCE_PLANKS } else { WATER });
            for y in 19..=21 {
                world.set_block_quiet(p.em(a, y, b), AIR);
            }
        }
    }
    world.relight_area(cp);
    let mut fleet = BoatFleet::default();
    let barco = Vec3::new(q.x as f32 + 0.5, SEA_LEVEL as f32 + 0.6, q.z as f32 + 0.5);
    fleet
        .place(&world, barco, 0.)
        .ok_or("sem espaço para barco")?;
    world
        .set_boat_records(&fleet.records().collect::<Vec<_>>())
        .map_err(|_| "barco inválido")?;
    let r = ItemRegistry::new();
    let mut s = SurvivalState::new();
    for efeito in [
        jogo_voxel::alchemy::EffectKind::WaterBreathing,
        jogo_voxel::alchemy::EffectKind::NightVision,
    ] {
        s.effects.apply(efeito, 0, 360.);
    }
    for (i, (id, n)) in [
        (TRIDENTE, 1),
        (ITEM_DIAMOND_PICKAXE, 1),
        (ItemId(1304), 3),
        (ITEM_BREAD, 12),
        (MAPA, 1),
    ]
    .into_iter()
    .enumerate()
    {
        let mut t = ItemStack::new(&r, id, n);
        if i == 0 {
            t.enchants.set(Enchantment::Lealdade, 3);
            t.enchants.set(Enchantment::Empalacao, 5)
        }
        s.inventory.slots[i] = Some(t);
    }
    let start = barco + Vec3::new(0., 0.4, 3.);
    let player = PlayerSave::new(start, 0., -0.43, start, s);
    std::fs::create_dir(&out)?;
    let e = create_world_entry(
        &out.join("mundos"),
        "Oceano - cais do monumento",
        seed,
        GameMode::Survival.name(),
    )?;
    save_game(&world, &player, &HashMap::new(), &e.save_path)?;
    let mut volta = load_game(&e.save_path)?;
    assert_eq!(volta.world.take_boat_records().len(), 1);
    assert!(volta
        .player
        .as_ref()
        .unwrap()
        .survival
        .effects
        .has(jogo_voxel::alchemy::EffectKind::WaterBreathing));
    assert_eq!(volta.world.get_block(p.em(0, 1, 0)), GOLD_BLOCK);
    let guia=format!("Embarque. Mergulhe sob o barco e derrote o ancião. Recolha a esponja. Ruína em {:?}. Segure o mapa e escave a areia em {:?}.",p.ruina(),p.tesouro());
    std::fs::write(out.join("ROTEIRO.txt"), &guia)?;
    println!("{guia}");
    Ok(())
}
