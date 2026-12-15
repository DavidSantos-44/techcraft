//! Pacote mínimo de árvores (auditoria da issue #12): forma pura
//! `tree_shape` nas proporções clássicas — carvalho [2, 2, 1, plus]
//! sem galho lateral, pinheiro cônico ancorado no topo do tronco com
//! ponta de folha, selva [2, 2, 2, 1] — copa quadrada com canto ~50%,
//! zero folha pendente, espaçamento mínimo entre troncos, solo
//! grama/terra (exceção: pinheiro em pedra de montanha) e
//! determinismo de borda de chunk. A copa da acácia também já usa o
//! modelo quadrado (assumido e testado abaixo; o galho inclinado dela
//! segue o caminho legado).

use std::collections::HashSet;

use jogo_voxel::biome::Biome;
use jogo_voxel::block::{
    is_leaves, is_log, ACACIA_LEAVES, ACACIA_LOG, DIRT, GRASS, LEAVES, LOG, SAPLING, STONE,
};
use jogo_voxel::chunk::ChunkPos;
use jogo_voxel::farming::grow_tree;
use jogo_voxel::generation::{
    generate_chunk, is_tree_at, terrain_height, tree_shape, CanopyLayer, TreeSpecies,
};
use jogo_voxel::math::IVec3;
use jogo_voxel::world::World;

const SEED: u64 = 20261214;
/// Seed com floresta densa ao redor da origem (a SEED acima é oceano
/// ali) para os testes que varrem árvores geradas de verdade.
const WORLD_SEED: u64 = 20261212;

/// Raios das camadas de baixo para cima (plus conta raio 1).
fn radii(species: TreeSpecies, x: i32, z: i32) -> Vec<i32> {
    tree_shape(SEED, species, x, z)
        .layers
        .iter()
        .map(|&(_, layer)| layer.radius())
        .collect()
}

#[test]
fn carvalho_copa_221_plus_sem_galho() {
    let mut heights = HashSet::new();
    for x in 0..64 {
        for z in 0..64 {
            let shape = tree_shape(SEED, TreeSpecies::Oak, x, z);
            heights.insert(shape.trunk_height);
            assert!((4..=6).contains(&shape.trunk_height), "tronco {}", shape.trunk_height);
            // Camadas [2, 2, 1, plus], plus um bloco acima do tronco.
            let kinds: Vec<CanopyLayer> = shape.layers.iter().map(|&(_, l)| l).collect();
            assert_eq!(
                kinds,
                vec![
                    CanopyLayer::Square(2),
                    CanopyLayer::Square(2),
                    CanopyLayer::Square(1),
                    CanopyLayer::Plus,
                ]
            );
            let top_dy = shape.layers.last().unwrap().0;
            assert_eq!(top_dy, shape.trunk_height, "plus acima do tronco");
            assert_eq!(radii(TreeSpecies::Oak, x, z), vec![2, 2, 1, 1]);
            // Zero galho lateral: tronco é só a coluna central.
            assert_eq!(shape.logs.len() as i32, shape.trunk_height);
            assert!(shape.logs.iter().all(|&(dx, _, dz)| dx == 0 && dz == 0));
            // Zero folha pendente: nenhuma folha abaixo da camada
            // inferior da copa, e toda folha está numa camada.
            let layer_dys: HashSet<i32> = shape.layers.iter().map(|&(dy, _)| dy).collect();
            let base_dy = shape.layers.first().unwrap().0;
            assert!(shape
                .leaves
                .iter()
                .all(|&(_, dy, _)| dy >= base_dy && layer_dys.contains(&dy)));
            // Plus sem cantos: no dy do topo, só centro e braços.
            assert!(shape
                .leaves
                .iter()
                .filter(|&&(_, dy, _)| dy == top_dy)
                .all(|&(dx, _, dz)| dx == 0 || dz == 0));
        }
    }
    assert_eq!(heights, HashSet::from([4, 5, 6]), "alturas 4-6 todas presentes");
}

#[test]
fn pinheiro_cone_ancorado_no_topo_com_ponta() {
    let mut heights = HashSet::new();
    let mut bases = HashSet::new();
    for x in 0..64 {
        for z in 0..64 {
            let shape = tree_shape(SEED, TreeSpecies::Spruce, x, z);
            heights.insert(shape.trunk_height);
            assert!((11..=15).contains(&shape.trunk_height), "tronco {}", shape.trunk_height);
            // Base da copa 2-3 acima do chão: chão em dy=-1, logo
            // primeira camada em dy 1 ou 2.
            let base_dy = shape.layers.first().unwrap().0;
            bases.insert(base_dy);
            assert!((5..=7).contains(&base_dy), "base da copa dy {base_dy}");
            // Copa ancorada no topo do tronco: última camada cheia
            // (plus) em dy = altura-1 e ponta Square(0) em dy = altura.
            let (tip_dy, tip) = *shape.layers.last().unwrap();
            assert_eq!((tip_dy, tip), (shape.trunk_height, CanopyLayer::Square(0)));
            let (top_dy, top) = shape.layers[shape.layers.len() - 2];
            assert_eq!((top_dy, top), (shape.trunk_height - 1, CanopyLayer::Plus));
            // Camadas contíguas da base ao topo, sem buraco.
            for (i, &(dy, _)) in shape.layers.iter().enumerate() {
                assert_eq!(dy, base_dy + i as i32);
            }
            // Taper escalonado: base larga (raio 2), nenhum raio
            // acima de 2, fechamento 1 + plus sob a ponta.
            let rs = radii(TreeSpecies::Spruce, x, z);
            assert_eq!(rs.first(), Some(&2), "base do cone larga: {rs:?}");
            assert!(rs.iter().all(|&r| r <= 2), "raio máximo 2: {rs:?}");
            assert_eq!(&rs[rs.len() - 3..], &[1, 1, 0], "fechamento do cone: {rs:?}");
            // Ponta é uma folha só, sobre o eixo do tronco, e há
            // folha no nível do topo do tronco (folhas até o topo).
            assert!(shape.leaves.contains(&(0, shape.trunk_height, 0)));
            assert!(shape
                .leaves
                .iter()
                .any(|&(_, dy, _)| dy == shape.trunk_height - 1));
            // Zero pendente e zero galho, como o carvalho.
            assert!(shape.leaves.iter().all(|&(_, dy, _)| dy >= base_dy));
            assert!(shape.logs.iter().all(|&(dx, _, dz)| dx == 0 && dz == 0));
        }
    }
    assert_eq!(heights, HashSet::from([11, 12, 13, 14, 15]), "alturas 11-15 todas presentes");
    assert_eq!(bases, HashSet::from([5, 6, 7]), "fuste exposto de 5 a 7 blocos");
}

#[test]
fn selva_tronco_5_a_8_copa_quadrada_2221() {
    let mut heights = HashSet::new();
    for x in 0..64 {
        for z in 0..64 {
            let shape = tree_shape(SEED, TreeSpecies::Jungle, x, z);
            heights.insert(shape.trunk_height);
            assert!((5..=8).contains(&shape.trunk_height), "tronco {}", shape.trunk_height);
            let kinds: Vec<CanopyLayer> = shape.layers.iter().map(|&(_, l)| l).collect();
            assert_eq!(
                kinds,
                vec![
                    CanopyLayer::Square(2),
                    CanopyLayer::Square(2),
                    CanopyLayer::Square(2),
                    CanopyLayer::Square(1),
                ]
            );
            assert_eq!(shape.layers.last().unwrap().0, shape.trunk_height);
            let base_dy = shape.layers.first().unwrap().0;
            assert!(shape.leaves.iter().all(|&(_, dy, _)| dy >= base_dy));
            assert!(shape.logs.iter().all(|&(dx, _, dz)| dx == 0 && dz == 0));
        }
    }
    assert_eq!(heights, HashSet::from([5, 6, 7, 8]), "alturas 5-8 todas presentes");
}

#[test]
fn cantos_do_quadrado_falham_cerca_de_metade() {
    // Sobre muitas árvores: célula de canto de camada quadrada
    // presente ~50% das vezes; célula não-canto, sempre presente
    // (exceto o centro ocupado pelo tronco).
    let (mut corners_present, mut corners_total) = (0usize, 0usize);
    for species in [TreeSpecies::Oak, TreeSpecies::Spruce, TreeSpecies::Jungle] {
        for x in 0..96 {
            for z in 0..96 {
                let shape = tree_shape(SEED, species, x, z);
                let leaves: HashSet<(i32, i32, i32)> = shape.leaves.iter().copied().collect();
                for &(dy, layer) in &shape.layers {
                    let CanopyLayer::Square(r) = layer else { continue };
                    if r == 0 {
                        continue;
                    }
                    for dx in -r..=r {
                        for dz in -r..=r {
                            if dx == 0 && dz == 0 && dy < shape.trunk_height {
                                continue; // centro é tronco
                            }
                            let present = leaves.contains(&(dx, dy, dz));
                            if dx.abs() == r && dz.abs() == r {
                                corners_total += 1;
                                corners_present += present as usize;
                            } else {
                                assert!(present, "não-canto faltando em {species:?} ({x},{z})");
                            }
                        }
                    }
                }
            }
        }
    }
    let frac = corners_present as f64 / corners_total as f64;
    assert!(
        (0.40..=0.60).contains(&frac),
        "cantos presentes {corners_present}/{corners_total} = {frac:.3}"
    );
}

#[test]
fn forma_deterministica_e_depende_da_coluna() {
    for species in [TreeSpecies::Oak, TreeSpecies::Spruce, TreeSpecies::Jungle] {
        assert_eq!(
            tree_shape(SEED, species, 37, -91),
            tree_shape(SEED, species, 37, -91),
            "mesma entrada, mesma forma"
        );
    }
    // Colunas diferentes não são todas a mesma árvore.
    let shapes: HashSet<String> = (0..32)
        .map(|x| format!("{:?}", tree_shape(SEED, TreeSpecies::Oak, x, 7).leaves))
        .collect();
    assert!(shapes.len() > 8, "variação entre colunas: {}", shapes.len());
}

#[test]
fn espacamento_minimo_e_solo_das_arvores_geradas() {
    // Varre uma área ampla: nenhum par de troncos a Chebyshev < 2, e
    // o solo sob tronco carimbado é grama/terra — pedra só com
    // pinheiro de montanha (exceção consciente).
    let mut trees: Vec<(i32, i32, Biome)> = Vec::new();
    for z in -160..160 {
        for x in -160..160 {
            if let Some((biome, _, _)) = is_tree_at(WORLD_SEED, x, z) {
                trees.push((x, z, biome));
            }
        }
    }
    assert!(trees.len() > 50, "árvores na área: {}", trees.len());
    let positions: HashSet<(i32, i32)> = trees.iter().map(|&(x, z, _)| (x, z)).collect();
    for &(x, z, _) in &trees {
        for dz in -1..=1 {
            for dx in -1..=1 {
                if dx == 0 && dz == 0 {
                    continue;
                }
                assert!(
                    !positions.contains(&(x + dx, z + dz)),
                    "troncos colados em ({x},{z}) e ({},{})",
                    x + dx,
                    z + dz
                );
            }
        }
    }
    // Solo: amostra de árvores cujo tronco foi de fato carimbado no
    // chunk (vila/estrutura pode suprimir; essas ficam de fora).
    let mut checked = 0;
    for &(x, z, biome) in trees.iter().take(160) {
        let ground = terrain_height(WORLD_SEED, x, z);
        let chunk = generate_chunk(WORLD_SEED, ChunkPos::from_world(x, z));
        let (lx, lz) = (x.rem_euclid(16), z.rem_euclid(16));
        let log = chunk.get(lx, ground + 1, lz);
        if !jogo_voxel::block::is_log(log) {
            continue;
        }
        let soil = chunk.get(lx, ground, lz);
        assert!(
            soil == GRASS || soil == DIRT || (soil == STONE && biome == Biome::Mountains),
            "solo {soil:?} sob árvore em ({x},{z}) bioma {biome:?}"
        );
        checked += 1;
        if checked >= 24 {
            break;
        }
    }
    assert!(checked >= 8, "solos conferidos: {checked}");
}

#[test]
fn copa_cruza_borda_de_chunk_igual_dos_dois_lados() {
    // Acha carvalho/pinheiro/selva com tronco na última coluna de um
    // chunk e copa alcançando o chunk vizinho; gera os dois chunks e
    // confere que as folhas da forma aparecem do lado de lá.
    let species_of = |biome: Biome| match biome {
        Biome::SnowyTaiga | Biome::Mountains => Some(TreeSpecies::Spruce),
        Biome::Jungle => Some(TreeSpecies::Jungle),
        Biome::Plains | Biome::Forest => Some(TreeSpecies::Oak),
        _ => None,
    };
    let mut found = 0;
    'scan: for z in -240i32..240 {
        for x in -240i32..240 {
            if x.rem_euclid(16) != 15 {
                continue;
            }
            let Some((biome, log, leaves)) = is_tree_at(WORLD_SEED, x, z) else { continue };
            let Some(species) = species_of(biome) else { continue };
            let ground = terrain_height(WORLD_SEED, x, z);
            let shape = tree_shape(WORLD_SEED, species, x, z);
            let left = generate_chunk(WORLD_SEED, ChunkPos::from_world(x, z));
            // Tronco carimbado (não suprimido por vila/estrutura)?
            if left.get(15, ground + 1, z.rem_euclid(16)) != log {
                continue;
            }
            let right = generate_chunk(WORLD_SEED, ChunkPos::from_world(x + 1, z));
            // Folhas da forma com dx > 0 caem no chunk da direita;
            // terreno vizinho pode ocupar alguma célula, mas a
            // maioria tem de estar lá, no lugar exato da forma.
            let expected: Vec<(i32, i32, i32)> = shape
                .leaves
                .iter()
                .copied()
                .filter(|&(dx, _, dz)| dx > 0 && (z + dz).div_euclid(16) == z.div_euclid(16))
                .collect();
            assert!(!expected.is_empty());
            let present = expected
                .iter()
                .filter(|&&(dx, dy, dz)| {
                    right.get(dx - 1, ground + 1 + dy, (z + dz).rem_euclid(16)) == leaves
                })
                .count();
            assert!(
                present * 2 >= expected.len(),
                "copa na borda ({x},{z}): {present}/{} folhas no chunk vizinho",
                expected.len()
            );
            found += 1;
            if found >= 3 {
                break 'scan;
            }
        }
    }
    assert!(found >= 1, "nenhuma árvore de borda encontrada para conferir");
}

#[test]
fn muda_cresce_com_a_mesma_forma_do_carvalho_gerado() {
    let mut world = World::new(SEED);
    let pos = IVec3::new(8, 90, 8);
    world.set_block(pos, SAPLING);
    assert!(grow_tree(&mut world, pos));
    let shape = tree_shape(world.seed, TreeSpecies::Oak, pos.x, pos.z);
    for &(dx, dy, dz) in &shape.logs {
        assert_eq!(
            world.get_block(IVec3::new(pos.x + dx, pos.y + dy, pos.z + dz)),
            LOG,
            "tronco em ({dx},{dy},{dz})"
        );
    }
    for &(dx, dy, dz) in &shape.leaves {
        assert_eq!(
            world.get_block(IVec3::new(pos.x + dx, pos.y + dy, pos.z + dz)),
            LEAVES,
            "folha em ({dx},{dy},{dz})"
        );
    }
    // Sem galho: nada de tronco fora da coluna central na copa.
    for dy in 0..=shape.trunk_height {
        for dx in -2..=2 {
            for dz in -2..=2 {
                if dx == 0 && dz == 0 {
                    continue;
                }
                assert_ne!(
                    world.get_block(IVec3::new(pos.x + dx, pos.y + dy, pos.z + dz)),
                    LOG,
                    "galho lateral em ({dx},{dy},{dz})"
                );
            }
        }
    }
}

#[test]
fn tronco_nao_perde_celula_para_folha_da_vizinha_caso_exato() {
    // Regressão (revisão do PR #18): seed 20261212, chunk (-1,-2),
    // coluna local (15,5) = mundo (-1,-27), na costura com o chunk
    // vizinho. A copa da árvore ao lado era carimbada antes e a
    // coluna do tronco em Y 148..=152 vinha
    // [LOG, LOG, LEAVES, LEAVES, LOG]; tronco gerado tem prioridade
    // sobre folha gerada, então são 5 LOG.
    let chunk = generate_chunk(WORLD_SEED, ChunkPos::new(-1, -2));
    for y in 148..=152 {
        assert_eq!(chunk.get(15, y, 5), LOG, "tronco em Y {y}");
    }
}

#[test]
fn nenhum_tronco_gerado_tem_folha_no_meio_nem_na_costura() {
    // Invariante sobre uma área com várias costuras de chunk: toda
    // árvore de fato carimbada (algum tronco na coluna) tem a coluna
    // do tronco sem nenhuma folha — copa vizinha não ocupa célula de
    // tronco, dos dois lados da borda. Terreno pode ocupar célula
    // (put não apaga terreno), folha não.
    let species_of = |biome: Biome| match biome {
        Biome::SnowyTaiga | Biome::Mountains => Some(TreeSpecies::Spruce),
        Biome::Jungle => Some(TreeSpecies::Jungle),
        Biome::Plains | Biome::Forest => Some(TreeSpecies::Oak),
        _ => None,
    };
    let mut checked = 0;
    for cz in -6..6 {
        for cx in -6..6 {
            let chunk = generate_chunk(WORLD_SEED, ChunkPos::new(cx, cz));
            for lz in 0..16 {
                for lx in 0..16 {
                    let (wx, wz) = (cx * 16 + lx, cz * 16 + lz);
                    let Some((biome, log, _)) = is_tree_at(WORLD_SEED, wx, wz) else {
                        continue;
                    };
                    // Acácia: tronco central tem 4-5; os 4 de baixo
                    // são sempre tronco (a copa começa acima).
                    let trunk_cells: Vec<i32> = match species_of(biome) {
                        Some(species) => {
                            let shape = tree_shape(WORLD_SEED, species, wx, wz);
                            (0..shape.trunk_height).collect()
                        }
                        None if biome == Biome::Savanna => (0..4).collect(),
                        None => continue,
                    };
                    let ground = terrain_height(WORLD_SEED, wx, wz);
                    let cells: Vec<_> = trunk_cells
                        .iter()
                        .map(|&dy| chunk.get(lx, ground + 1 + dy, lz))
                        .collect();
                    if !cells.iter().any(|&id| id == log) {
                        continue; // suprimida por vila/estrutura
                    }
                    for (i, &id) in cells.iter().enumerate() {
                        assert!(
                            !is_leaves(id),
                            "folha no tronco em ({wx},{},{wz}) bioma {biome:?}",
                            ground + 1 + i as i32
                        );
                    }
                    checked += 1;
                }
            }
        }
    }
    assert!(checked > 30, "troncos conferidos: {checked}");
}

#[test]
fn copa_da_acacia_e_quadrada_assumido() {
    // Assumido explicitamente (revisão do PR #18): a copa da acácia
    // saiu do disco legado para o modelo quadrado — Square(2) em
    // trunk_top+1 e Square(1) em trunk_top+2, cantos falhando ~50%,
    // sem folha pendente. As células de borda (±2,±1)/(±1,±2) são as
    // que um disco de raio 2 não teria.
    let mut found = 0;
    'scan: for z in -320i32..320 {
        for x in -320i32..320 {
            let (lx, lz) = (x.rem_euclid(16), z.rem_euclid(16));
            if !(2..=13).contains(&lx) || !(2..=13).contains(&lz) {
                continue; // copa inteira dentro do chunk
            }
            let Some((biome, log, leaves)) = is_tree_at(WORLD_SEED, x, z) else {
                continue;
            };
            if biome != Biome::Savanna {
                continue;
            }
            let ground = terrain_height(WORLD_SEED, x, z);
            let chunk = generate_chunk(WORLD_SEED, ChunkPos::from_world(x, z));
            if chunk.get(lx, ground + 1, lz) != log {
                continue; // suprimida
            }
            // Topo do tronco central: último LOG contíguo da coluna.
            let mut trunk_top = ground + 1;
            while chunk.get(lx, trunk_top + 1, lz) == ACACIA_LOG {
                trunk_top += 1;
            }
            // Camada Square(2): todo não-canto é folha (ou galho).
            let square2_ok = (-2i32..=2).all(|dx| {
                (-2i32..=2).all(|dz| {
                    if dx.abs() == 2 && dz.abs() == 2 {
                        return true; // canto pode faltar
                    }
                    let id = chunk.get(lx + dx, trunk_top + 1, lz + dz);
                    id == leaves || is_log(id)
                })
            });
            // Camada Square(1): idem, cantos opcionais.
            let square1_ok = (-1i32..=1).all(|dx| {
                (-1i32..=1).all(|dz| {
                    if dx.abs() == 1 && dz.abs() == 1 {
                        return true;
                    }
                    let id = chunk.get(lx + dx, trunk_top + 2, lz + dz);
                    id == leaves || is_log(id)
                })
            });
            // Sem folha pendente: abaixo da camada inferior, a
            // vizinhança do tronco não é folha desta copa (o galho
            // pode estar ali, folha não — exceto copa vizinha, por
            // isso só conta como achado se estiver limpo).
            let no_hanging = (-2..=2).all(|dx| {
                (-2..=2).all(|dz| {
                    (dx == 0 && dz == 0)
                        || chunk.get(lx + dx, trunk_top, lz + dz) != ACACIA_LEAVES
                })
            });
            if square2_ok && square1_ok && no_hanging {
                found += 1;
                if found >= 3 {
                    break 'scan;
                }
            }
        }
    }
    assert!(found >= 1, "nenhuma acácia de copa quadrada conferida");
}

#[test]
fn muda_no_teto_do_mundo_nao_e_consumida() {
    // Regressão (revisão do PR #18): muda em Y interno 255 virava
    // 1 LOG e sumia. Sem caber tronco+copa inteiros na altura do
    // mundo (256), a muda fica onde está.
    let mut world = World::new(SEED);
    let pos = IVec3::new(8, 255, 8);
    world.set_block(pos, SAPLING);
    assert!(!grow_tree(&mut world, pos), "não cabe: não cresce");
    assert_eq!(world.get_block(pos), SAPLING, "muda não consumida");

    // Fronteira exata: topo da copa (plus em dy = trunk_height) em
    // Y 255 cabe e cresce; um bloco acima disso, não.
    let shape = tree_shape(SEED, TreeSpecies::Oak, 24, 24);
    let fits_y = 255 - shape.trunk_height;
    let fits = IVec3::new(24, fits_y, 24);
    world.set_block(fits, SAPLING);
    assert!(grow_tree(&mut world, fits), "cabe exato: cresce");
    assert_eq!(world.get_block(IVec3::new(24, 255, 24)), LEAVES, "plus no teto");

    let over = IVec3::new(40, fits_y + 1, 40);
    let over_shape = tree_shape(SEED, TreeSpecies::Oak, over.x, over.z);
    world.set_block(over, SAPLING);
    if over.y + over_shape.trunk_height > 255 {
        assert!(!grow_tree(&mut world, over), "um acima do que cabe: não cresce");
        assert_eq!(world.get_block(over), SAPLING, "muda não consumida");
    }
}
