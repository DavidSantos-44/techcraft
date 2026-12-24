//! Prévia em uma raiz nova, sem modificar mundos do jogador.
use jogo_voxel::{
    block::{AIR, SPRUCE_PLANKS},
    chunk::ChunkPos,
    generation::generate_chunk,
    item::*,
    mansao::*,
    math::IVec3,
    mobs::MobKind,
    save::{load_game, save_game_extras, PlayerSave, SaveExtras, VillageSave},
    shell::create_world_entry,
    sign::SignPose,
    structures::StructureState,
    survival::{GameMode, SurvivalState},
    village::{activate_villages, village_center, VillageState},
    world::World,
};
use std::{collections::HashMap, path::PathBuf};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = PathBuf::from(std::env::args_os().nth(1).ok_or("indique uma pasta nova")?);
    let seed = 1000;
    let c = plano(seed).casa.ok_or("sem mansão")?;
    let v = village_center(seed, (0, 0)).ok_or("sem vila")?;
    println!("mansao={c:?} vila={v:?} posto={:?}", plano(seed).posto);
    assert_eq!((c.x, c.z + 66), (v.x, v.z));
    let mut w = World::new(seed);
    let mut chunks = vec![];
    for x in 0..=4 {
        for z in -1..=7 {
            let mut ch = generate_chunk(seed, ChunkPos::new(x, z));
            ch.edited = true;
            chunks.push(ch)
        }
    }
    w.insert_chunks_batch(chunks);
    // Somente na prévia, limpar uma trilha curta até a borda da vila natural.
    for z in 22..=35 {
        for x in -1..=1 {
            let piso = c + IVec3::new(x, (z - 22) / 10, z);
            w.set_block_quiet(piso, SPRUCE_PLANKS);
            for y in 1..=4 {
                w.set_block_quiet(piso + IVec3::new(0, y, 0), AIR);
            }
        }
    }
    let placa = c + IVec3::new(2, 1, 17);
    let pose = SignPose::Standing(8);
    assert!(w.place_sign(placa, pose));
    for lado in 0..2 {
        assert!(w.set_sign_text(
            placa,
            pose.id(),
            lado,
            [
                "1 Derrote chefe",
                "2 Volte ao sul",
                "3 Toque o sino",
                "4 Defenda vila"
            ]
            .map(str::to_owned)
        ))
    }
    let mut e = Estado::default();
    let mut mobs = vec![];
    let pos = meio(c + IVec3::new(0, 1, 18));
    e.povoar(&w, &mut mobs, pos);
    w.mansao = e;
    let mut vila = VillageState::default();
    let mut caixas = HashMap::new();
    let reg = ItemRegistry::new();
    activate_villages(seed, &w, &mut vila, &mut mobs, &mut caixas, meio(v), &reg);
    let mut estado = StructureState::default();
    let tesouro = tesouros(&w, &mut estado, &mut caixas, &reg);
    assert_eq!(tesouro.len(), 2);
    let mut s = SurvivalState::new();
    s.mode = GameMode::Survival;
    for (i, (id, n)) in [
        (ITEM_DIAMOND_SWORD, 1),
        (ITEM_BOW, 1),
        (ITEM_ARROW, 64),
        (ITEM_GOLDEN_APPLE, 8),
        (ITEM_BREAD, 20),
        (ITEM_WHEAT, 32),
    ]
    .into_iter()
    .enumerate()
    {
        s.inventory.slots[i] = Some(ItemStack::new(&reg, id, n));
    }
    for (i, id) in [
        ITEM_IRON_HELMET,
        ITEM_IRON_CHESTPLATE,
        ITEM_IRON_LEGGINGS,
        ITEM_IRON_BOOTS,
    ]
    .into_iter()
    .enumerate()
    {
        s.armor[i] = Some(ItemStack::new(&reg, id, 1))
    }
    s.set_offhand(Some(ItemStack::new(&reg, TOTEM, 1)), &reg)
        .unwrap();
    let jogador = PlayerSave::new(pos, 0., 0., pos, s);
    std::fs::create_dir(&out)?;
    let entrada = create_world_entry(
        &out.join("mundos"),
        "QA Mansao e invasao",
        seed,
        GameMode::Survival.name(),
    )?;
    let extras = SaveExtras {
        furnaces: &HashMap::new(),
        chests: &caixas,
        button_timers: &HashMap::new(),
        enchanting: &HashMap::new(),
        anvils: &HashMap::new(),
        tech: None,
        village: Some(VillageSave {
            state: &vila,
            mobs: &mobs,
        }),
        endgame: None,
        structures: Some(&estado),
        brewing: None,
        wither: None,
        beacons: None,
    };
    save_game_extras(&w, &jogador, &extras, &entrada.save_path)?;
    let j = load_game(&entrada.save_path)?;
    assert_eq!(j.player.as_ref(), Some(&jogador));
    assert_eq!(j.world.get_block(placa), pose.id());
    assert_eq!(j.world.get_block(sino(v)), SINO);
    assert_eq!(j.world.mansao.guardas, w.mansao.guardas);
    assert!(j.world.mansao.guardas.iter().any(|g| g.capitao));
    assert!(tesouro.iter().all(|p| j.chests.contains_key(p)));
    let vivos = j
        .village_mobs
        .iter()
        .filter(|m| m.kind == MobKind::Villager)
        .count();
    assert!(vivos > 0);
    println!(
        "MANSÃO_OK moradores={vivos} guardas={} entrada={pos:?}",
        j.world.mansao.guardas.len()
    );
    Ok(())
}
