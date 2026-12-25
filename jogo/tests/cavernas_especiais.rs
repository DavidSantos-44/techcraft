//! Cavernas especiais: geodo de ametista, lush e dripstone na
//! geração normal por seed (antes: 0 ocorrências), crescimento de
//! cristal, dano de estalagmite e receitas/drops.
use jogo_voxel::{
    block::{BlockId, BlockRegistry, AIR, STONE, WATER},
    cavernas as cv,
    chunk::{ChunkPos, CHUNK_SIZE, WORLD_HEIGHT},
    crafting::recipes,
    enchant::Enchantment,
    generation::generate_chunk,
    item::{
        ItemRegistry, ItemStack, ITEM_AMETHYST_BLOCK, ITEM_AMETHYST_CLUSTER,
        ITEM_AMETHYST_SHARD, ITEM_DRIPSTONE_BLOCK, ITEM_HANGING_ROOTS, ITEM_IRON_PICKAXE,
        ITEM_MOSS_CARPET, ITEM_ROOTED_DIRT, ITEM_SPYGLASS, ITEM_TINTED_GLASS,
    },
    math::IVec3,
    survival::block_drops_with,
    world::World,
};

fn count_in_grid(seed: u64, half: i32) -> [u64; 6] {
    // [geodo, cristais, lush, dripstone, pontiagudo, azaleia superficie]
    let mut counts = [0u64; 6];
    for cz in -half..half {
        for cx in -half..half {
            let chunk = generate_chunk(seed, ChunkPos::new(cx, cz));
            for lz in 0..CHUNK_SIZE {
                for lx in 0..CHUNK_SIZE {
                    for y in 0..WORLD_HEIGHT {
                        let id = chunk.get(lx, y, lz);
                        match id {
                            cv::SMOOTH_BASALT | cv::CALCITE | cv::AMETHYST_BLOCK
                            | cv::BUDDING_AMETHYST => counts[0] += 1,
                            cv::MOSS_BLOCK | cv::MOSS_CARPET | cv::HANGING_ROOTS
                            | cv::SPORE_BLOSSOM => counts[2] += 1,
                            cv::DRIPSTONE_BLOCK => counts[3] += 1,
                            cv::AZALEA_LEAVES | cv::FLOWERING_AZALEA_LEAVES
                            | cv::ROOTED_DIRT | cv::AZALEA | cv::FLOWERING_AZALEA => {
                                counts[5] += 1
                            }
                            _ => {
                                if cv::Bud::from_id(id).is_some() {
                                    counts[1] += 1;
                                } else if cv::Pointed::from_id(id).is_some() {
                                    counts[4] += 1;
                                } else if cv::BigDripleaf::from_id(id).is_some()
                                    || cv::stem_facing(id).is_some()
                                    || cv::SmallDripleaf::from_id(id).is_some()
                                    || jogo_voxel::cave_vine::State::from_id(id).is_some()
                                {
                                    counts[2] += 1;
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    counts
}

#[test]
fn geracao_por_seed_geodo_lush_dripstone() {
    // Antes desta frente: 0 de cada um em jogo/src. Agora a geração
    // normal (generate_chunk, sem opt-in) produz os três sistemas.
    for seed in [12345u64, 42, 31337] {
        let c = count_in_grid(seed, 6);
        println!(
            "CAVERNAS seed={seed} geodo={} cristais={} lush={} dripstone={} pontiagudo={} azaleia={}",
            c[0], c[1], c[2], c[3], c[4], c[5]
        );
        assert!(c[0] > 100, "geodo seed {seed}: {c:?}");
        assert!(c[1] > 0, "cristais seed {seed}: {c:?}");
        assert!(c[2] > 100, "lush seed {seed}: {c:?}");
        assert!(c[3] > 50, "dripstone seed {seed}: {c:?}");
        assert!(c[4] > 50, "pontiagudo seed {seed}: {c:?}");
        assert!(c[5] > 0, "azaleia seed {seed}: {c:?}");
    }
    // Determinístico: mesmo chunk regenerado é idêntico bloco a bloco.
    let a = generate_chunk(12345, ChunkPos::new(2, -3));
    let b = generate_chunk(12345, ChunkPos::new(2, -3));
    for lz in 0..CHUNK_SIZE {
        for lx in 0..CHUNK_SIZE {
            for y in 0..WORLD_HEIGHT {
                assert_eq!(a.get(lx, y, lz), b.get(lx, y, lz));
            }
        }
    }
}

#[test]
fn crescimento_de_cristal_e_drops() {
    let items = ItemRegistry::new();
    let mut w = World::new(42);
    let p = IVec3::new(8, 150, 8);
    let up = IVec3::new(0, 1, 0);
    w.set_block_quiet(p, cv::BUDDING_AMETHYST);
    w.set_block_quiet(p + up, AIR);
    // roll 20: 20% acerta e a face sorteada é cima.
    for stage in 0..=3u8 {
        assert_eq!(cv::grow_bud(&mut w, p, 20), Some(p + up));
        let bud = cv::Bud::from_id(w.get_block(p + up)).unwrap();
        assert_eq!((bud.stage, bud.facing), (stage, 4));
    }
    // Aglomerado não cresce mais; bloco comum nunca brota.
    assert_eq!(cv::grow_bud(&mut w, p, 20), None);
    w.set_block_quiet(p, cv::AMETHYST_BLOCK);
    w.set_block_quiet(p + up, AIR);
    assert_eq!(cv::grow_bud(&mut w, p, 20), None);
    assert_eq!(w.get_block(p + up), AIR);
    // Roll que erra os 20% não faz nada.
    w.set_block_quiet(p, cv::BUDDING_AMETHYST);
    assert_eq!(cv::grow_bud(&mut w, p, 21), None);

    // Drop do aglomerado: 4 fragmentos com picareta, nada na mão,
    // item do aglomerado com Toque Suave. Broto não dropa.
    let cluster = cv::Bud { stage: 3, facing: 4 }.id();
    let def = *w.registry.get(cluster);
    let pick = ItemStack::new(&items, ITEM_IRON_PICKAXE, 1);
    let drops = block_drops_with(None, cluster, &def, p, Some(pick), &items, None, true);
    assert_eq!(drops.len(), 1);
    assert_eq!((drops[0].item, drops[0].count), (ITEM_AMETHYST_SHARD, 4));
    assert!(block_drops_with(None, cluster, &def, p, None, &items, None, true).is_empty());
    let mut silk = pick;
    silk.enchants.set(Enchantment::SilkTouch, 1);
    let drops = block_drops_with(None, cluster, &def, p, Some(silk), &items, None, true);
    assert_eq!(drops[0].item, ITEM_AMETHYST_CLUSTER);
    let bud = cv::Bud { stage: 1, facing: 4 }.id();
    let def = *w.registry.get(bud);
    assert!(block_drops_with(None, bud, &def, p, Some(pick), &items, None, true).is_empty());
    // Brotante não dropa nem com Toque Suave.
    let def = *w.registry.get(cv::BUDDING_AMETHYST);
    assert!(
        block_drops_with(None, cv::BUDDING_AMETHYST, &def, p, Some(silk), &items, None, true)
            .is_empty()
    );
    // Emissão por estágio (1/2/4/5).
    for (stage, emission) in [(0u8, 1u8), (1, 2), (2, 4), (3, 5)] {
        let id = cv::Bud { stage, facing: 0 }.id();
        assert_eq!(w.registry.get(id).emission, emission);
    }
}

#[test]
fn dano_de_estalagmite_e_suporte() {
    // Java: multiplicador 2 além da distância segura de 3.
    assert_eq!(cv::stalagmite_fall_damage(3.0), 0.0);
    assert_eq!(cv::stalagmite_fall_damage(4.0), 2.0);
    assert_eq!(cv::stalagmite_fall_damage(6.0), 6.0);
    assert_eq!(cv::stalagmite_fall_damage(10.0), 14.0);
    // Estados ida e volta.
    for raw in cv::POINTED_FIRST.0..=cv::POINTED_LAST.0 {
        let id = BlockId(raw);
        assert_eq!(cv::Pointed::from_id(id).unwrap().id(), id);
    }
    // Coluna perde o apoio: cai inteira na reconciliação.
    let mut w = World::new(42);
    let base = IVec3::new(8, 150, 8);
    w.set_block_quiet(base, STONE);
    for (i, thickness) in [
        cv::Thickness::Base,
        cv::Thickness::Frustum,
        cv::Thickness::Tip,
    ]
    .into_iter()
    .enumerate()
    {
        w.set_block_quiet(
            base + IVec3::new(0, 1 + i as i32, 0),
            cv::Pointed { up: true, thickness }.id(),
        );
    }
    assert!(cv::supported(&w, base + IVec3::new(0, 3, 0)));
    w.set_block_quiet(base, AIR);
    let lost = cv::reconcile_edit(&mut w, base);
    assert_eq!(lost.len(), 3);
    assert_eq!(w.get_block(base + IVec3::new(0, 1, 0)), AIR);
}

#[test]
fn gotejamento_cresce_com_agua_sobre_dripstone() {
    let mut w = World::new(42);
    let top = IVec3::new(8, 160, 8);
    w.set_block_quiet(top + IVec3::new(0, 1, 0), WATER);
    w.set_block_quiet(top, cv::DRIPSTONE_BLOCK);
    w.set_block_quiet(
        top + IVec3::new(0, -1, 0),
        cv::Pointed { up: false, thickness: cv::Thickness::Tip }.id(),
    );
    w.set_block_quiet(top + IVec3::new(0, -2, 0), AIR);
    // roll múltiplo de 88 acerta a chance do Java.
    let changed = cv::grow_dripstone(&mut w, top + IVec3::new(0, -1, 0), 88);
    assert_eq!(changed.len(), 2);
    assert_eq!(
        cv::Pointed::from_id(w.get_block(top + IVec3::new(0, -2, 0))).unwrap().thickness,
        cv::Thickness::Tip
    );
    // Sem água em cima, não cresce.
    w.set_block_quiet(top + IVec3::new(0, 1, 0), AIR);
    assert!(cv::grow_dripstone(&mut w, top + IVec3::new(0, -2, 0), 88).is_empty());
}

#[test]
fn receitas_registro_e_vidro_fume() {
    let registry = BlockRegistry::new();
    assert_eq!(registry.len(),jogo_voxel::endgame::fortaleza::porta(true,true).0 as usize+1);
    assert_eq!((cv::SMOOTH_BASALT.0,cv::LAST.0),(1200,1276));
    for raw in cv::SMOOTH_BASALT.0..=cv::LAST.0{
        assert!(!matches!(registry.get(jogo_voxel::block::BlockId(raw)).name,"ar"|"reserva isolada"),"cave block {raw} not registered");
    }
    // Vidro fumê: translúcido mas bloqueia a luz por completo.
    let tinted = registry.get(cv::TINTED_GLASS);
    assert!(!tinted.opaque && tinted.alpha < 1.0);
    assert_eq!(tinted.light_attenuation, 15);
    let outputs: Vec<_> = recipes().iter().map(|r| r.output).collect();
    for expected in [
        ITEM_AMETHYST_BLOCK,
        ITEM_TINTED_GLASS,
        ITEM_SPYGLASS,
        ITEM_MOSS_CARPET,
        ITEM_DRIPSTONE_BLOCK,
        ITEM_ROOTED_DIRT,
    ] {
        assert!(outputs.contains(&expected), "receita {expected:?}");
    }
    let items = ItemRegistry::new();
    for item in [ITEM_AMETHYST_SHARD, ITEM_SPYGLASS, ITEM_HANGING_ROOTS] {
        assert!(items.get(item).is_some());
    }
    // Farinha de osso no musgo espalha; folha grande inclina nos tempos.
    let mut w = World::new(42);
    let p = IVec3::new(8, 150, 8);
    for dz in -2..=2 {
        for dx in -2..=2 {
            w.set_block_quiet(p + IVec3::new(dx, 0, dz), STONE);
            w.set_block_quiet(p + IVec3::new(dx, 1, dz), AIR);
        }
    }
    w.set_block_quiet(p, cv::MOSS_BLOCK);
    let changed = cv::bonemeal_moss(&mut w, p, 1234567);
    assert!(!changed.is_empty());
    assert_eq!(cv::dripleaf_tilt_after_standing(0.4), 0);
    assert_eq!(cv::dripleaf_tilt_after_standing(0.5), 1);
    assert_eq!(cv::dripleaf_tilt_after_standing(1.0), 2);
    assert_eq!(cv::dripleaf_tilt_after_standing(1.5), 3);
}
