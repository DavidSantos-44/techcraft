//! Execute com uma pasta nova para criar uma prévia independente.
use jogo_voxel::{
    block::*,
    chunk::ChunkPos,
    dye_palette::DyeColor,
    fauna::*,
    generation::generate_chunk,
    horse::HorseFleet,
    item::*,
    math::{IVec3, Vec3},
    save::*,
    shell::create_world_entry,
    survival::{GameMode, SurvivalState},
    world::World,
};
use std::{collections::HashMap, path::PathBuf};
fn p(x: i32, z: i32) -> Vec3 {
    Vec3::new(x as f32 + 0.5, 183., z as f32 + 0.5)
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let pasta = PathBuf::from(std::env::args_os().nth(1).ok_or("informe uma pasta nova")?);
    let seed = 3307;
    let mut w = World::new(seed);
    let mut chunks = vec![];
    for z in 0..2 {
        for x in 0..3 {
            let mut ch = generate_chunk(seed, ChunkPos::new(x, z));
            ch.edited = true;
            chunks.push(ch);
        }
    }
    w.insert_chunks_batch(chunks);
    for x in 1..=38 {
        for z in 1..=25 {
            for y in 182..=191 {
                let id = if y == 182 {
                    if z == 12 && x % 4 == 0 {
                        GLOWSTONE
                    } else {
                        PLANKS
                    }
                } else if y == 183 && (x == 1 || x == 38 || z == 1 || z == 25) {
                    OAK_FENCE
                } else {
                    AIR
                };
                w.set_block_quiet(IVec3::new(x, y, z), id);
            }
        }
    }
    for x in [6, 15, 24, 33] {
        for z in [6, 19] {
            let entrada = if z == 6 { 3 } else { -3 };
            for dx in -4i32..=4 {
                for dz in -3i32..=3 {
                    let borda = dx.abs() == 4 || dz.abs() == 3;
                    if borda {
                        w.set_block_quiet(
                            IVec3::new(x + dx, 183, z + dz),
                            if dx == 0 && dz == entrada {
                                gate_block(false, 0)
                            } else {
                                OAK_FENCE
                            },
                        );
                    }
                    if z == 6 && (x == 6 || x == 15) || z == 19 && x == 24 {
                        if borda {
                            for y in 184..=186 {
                                w.set_block_quiet(
                                    IVec3::new(x + dx, y, z + dz),
                                    if dx == 0 && dz == entrada && y < 186 {
                                        AIR
                                    } else {
                                        GLASS
                                    },
                                );
                            }
                        }
                        w.set_block_quiet(
                            IVec3::new(x + dx, 187, z + dz),
                            if x == 15 { GLASS } else { STONE },
                        );
                    }
                }
            }
        }
    }
    let mut a = Fauna::default();
    a.novo(Tipo::Morcego, p(6, 6) + Vec3::new(0., 3., 0.), 1);
    a.novo(Tipo::Papagaio, p(15, 6) + Vec3::new(0., 1., 0.), 1);
    a.novo(Tipo::Papagaio, p(17, 6) + Vec3::new(0., 1., 0.), 0);
    a.novo(Tipo::Jaguatirica, p(24, 6), 1);
    assert!(a.gato(&w, IVec3::new(33, 183, 6)));
    let mut h = HorseFleet::new(seed);
    let id = h.adicionar(&w, p(5, 19), true).ok_or("burro")?;
    a.registrar(id, Raca::Burro);
    h.adicionar(&w, p(8, 19), true).ok_or("cavalo")?;
    let id = h.adicionar(&w, p(15, 19), true).ok_or("mula")?;
    a.registrar(id, Raca::Mula);
    a.montar(&w, &mut h, p(24, 19), Raca::Esqueleto)
        .ok_or("esqueleto")?;
    a.montar(&w, &mut h, p(33, 19), Raca::Zumbi)
        .ok_or("zumbi")?;
    a.novo(Tipo::Endermite, p(33, 21), 0);
    assert!(w.set_horse_records(h.records()));
    w.fauna = a;
    let r = ItemRegistry::new();
    let mut s = SurvivalState::new();
    s.mode = GameMode::Survival;
    for (k, (id, n)) in [
        (ITEM_SEEDS, 32),
        (ITEM_COD, 32),
        (DyeColor::Blue.dye(), 4),
        (ITEM_CHEST, 3),
        (ITEM_GOLDEN_CARROT, 8),
        (ITEM_BREAD, 12),
        (ITEM_ENDER_PEARL, 12),
        (ITEM_DIAMOND_SWORD, 1),
    ]
    .into_iter()
    .enumerate()
    {
        s.inventory.slots[k] = Some(ItemStack::new(&r, id, n));
    }
    let entrada = p(14, 12);
    let player = PlayerSave::new(entrada, 0., -0.18, entrada, s);
    std::fs::create_dir(&pasta)?;
    let e = create_world_entry(
        &pasta.join("mundos"),
        "Patio da fauna",
        seed,
        GameMode::Survival.name(),
    )?;
    save_game(&w, &player, &HashMap::new(), &e.save_path)?;
    let j = load_game(&e.save_path)?;
    assert_eq!(j.world.fauna, w.fauna);
    assert_eq!(j.world.horse_records(), h.records());
    let guia="Pátio da fauna • seed 3307 • corredor central Z 12\nNorte de oeste para leste — morcego, papagaios, jaguatirica e gato.\nSul — burro com cavalo, mula, armadilha esqueleto e cavalo zumbi com endermite.\n1. Aproxime-se do morcego. Use sementes no papagaio e mão vazia para o ombro. Pule para soltar.\n2. Ofereça peixe aos felinos. Tinja a coleira do gato e clique de mão vazia para sentar ou seguir.\n3. Equipe o baú no burro. Agache e clique com pão para guardar, depois de mão vazia para retirar. Use cenoura dourada no burro e no cavalo.\n4. Aproxime-se da armadilha em sobrevivência com dificuldade ativa. O endermite dura 120 s.\n5. Salve e reabra. Verifique coleira, carga e ombro.\n";
    std::fs::write(pasta.join("ROTEIRO.txt"), guia)?;
    println!(
        "{} animais pequenos, {} gato, {} montarias",
        j.world.fauna.bichos.len(),
        j.world.fauna.gatos.len(),
        j.world.horse_records().len()
    );
    Ok(())
}
