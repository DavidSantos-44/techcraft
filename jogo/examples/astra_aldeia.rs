//! Gera uma prévia isolada sem modificar mundos existentes.
use jogo_voxel::{
    alchemy::*,
    block::{AIR, COBBLESTONE},
    chunk::ChunkPos,
    generation::generate_chunk,
    item::*,
    math::{IVec3, Vec3},
    save::*,
    shell::create_world_entry,
    survival::{GameMode, SurvivalState},
    village::*,
    world::World,
};
use std::{collections::HashMap, path::PathBuf};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let pasta = PathBuf::from(std::env::args_os().nth(1).ok_or("informe uma pasta nova")?);
    let (seed, plano) = (1..100000)
        .filter(|&s| aldeia_zumbi(s, (0, 0)))
        .find_map(|s| village_plan(s, (0, 0)).map(|v| (s, v)))
        .ok_or("sem aldeia")?;
    let c = plano.center;
    println!("seed {seed} centro {c:?}");
    let mut w = World::new(seed);
    let mut chunks = vec![];
    for z in -2..=2 {
        for x in -2..=2 {
            let mut ch = generate_chunk(seed, ChunkPos::from_world(c.x, c.z).offset(x, z));
            ch.edited = true;
            chunks.push(ch);
        }
    }
    w.insert_chunks_batch(chunks);
    for z in 4..=8 {
        for x in -3..=3 {
            for y in 0..=2 {
                w.set_block_quiet(
                    IVec3::new(c.x + x, c.y + y, c.z + z),
                    if y == 0 { COBBLESTONE } else { AIR },
                );
            }
        }
    }
    let entrada = Vec3::new(c.x as f32 + 0.5, c.y as f32 + 1., c.z as f32 + 7.5);
    assert!(w.aldeia.chegar(entrada - Vec3::new(0., 0., 2.5), seed));
    let reg = ItemRegistry::new();
    let mut p = SurvivalState::new();
    p.mode = GameMode::Survival;
    let fraca = all_potions()
        .into_iter()
        .find(|s| s.splash && s.kind == PotionKind::Effect(EffectKind::Weakness))
        .unwrap()
        .item_id();
    for (k, (id, n)) in [
        (fraca, 1),
        (ITEM_GOLDEN_APPLE, 4),
        (ITEM_EMERALD, 32),
        (ITEM_WHEAT, 6),
        (ITEM_RED_CARPET, 2),
        (crate_cor(), 1),
        (ITEM_CHEST, 2),
        (ITEM_BREAD, 8),
    ]
    .into_iter()
    .enumerate()
    {
        p.inventory.slots[k] = Some(ItemStack::new(&reg, id, n));
    }
    let player = PlayerSave::new(entrada, 0., -0.1, entrada, p);
    let mut state = VillageState::default();
    let mut mobs = vec![];
    let mut chests = HashMap::new();
    activate_villages(seed, &w, &mut state, &mut mobs, &mut chests, entrada, &reg);
    assert!(mobs.iter().any(|m| m.villager.is_some()));
    let extras = SaveExtras {
        furnaces: &HashMap::new(),
        chests: &chests,
        button_timers: &HashMap::new(),
        enchanting: &HashMap::new(),
        anvils: &HashMap::new(),
        tech: None,
        village: Some(VillageSave {
            state: &state,
            mobs: &mobs,
        }),
        endgame: None,
        structures: None,
        brewing: None,
        wither: None,
        beacons: None,
    };
    std::fs::create_dir(&pasta)?;
    let e = create_world_entry(
        &pasta.join("mundos"),
        "Aldeia da nevoa",
        seed,
        GameMode::Survival.name(),
    )?;
    save_game_extras(&w, &player, &extras, &e.save_path)?;
    let j = load_game(&e.save_path)?;
    assert_eq!(j.world.aldeia, w.aldeia);
    assert_eq!(j.village_mobs.len(), mobs.len());
    assert!(j
        .village_mobs
        .iter()
        .all(|m| m.kind == jogo_voxel::mobs::MobKind::ZombieVillager));
    std::fs::write(pasta.join("ROTEIRO.txt"),"Use a compilação com render,qa-aldeia. Abra Aldeia da nevoa.\n1. À luz do dia, clique direito com esmeraldas no ambulante. Mão vazia muda de oferta.\n2. Dê trigo a uma lhama. Antes de instalar baú, tente lã: não deve decorar nem consumir. Use tapete vermelho: consome um e decora; repetir não consome outro. Depois pode usar baú e testar carga.\n3. Procure uma casa com teias. Confira o modelo de aldeão zumbi e a profissão preservada. O tempo de cura ainda não é teste de paridade.\n4. Salve e reabra. Confira estoque, animais e tapete.\n")?;
    let restored=j.player.ok_or("jogador ausente")?.survival;
    assert_eq!(restored.inventory.count_item(ITEM_RED_CARPET),2);
    assert_eq!(restored.inventory.count_item(crate_cor()),1);
    assert!(j.world.aldeia.visita.is_some() && j.world.aldeia.lhamas.len()==2);
    println!("G41_ALDEIA_STAGE_OK native_zombie_villagers={} trader=1 llamas=2 red_carpet=2 wool=1 reopen=1",j.village_mobs.len());
    Ok(())
}
fn crate_cor() -> ItemId {
    jogo_voxel::dye_palette::DyeColor::Red.wool()
}
