use std::collections::HashSet;
use jogo_voxel::generation::{tree_shape,TreeSpecies};
#[test]
fn selva_e_carvalho_escuro_tem_quatro_logs_por_camada_alturas_distintas() {
    for seed in [0,21,10972397103727567392,20261212] {
      for x in -32..32 {for z in -32..32 {
        for (species,min,max) in [(TreeSpecies::GiantJungle,16,28),(TreeSpecies::DarkOak,6,9)]{
          let shape=tree_shape(seed,species,x,z);
          assert_eq!(shape.trunk_width,2);
          assert!((min..=max).contains(&shape.trunk_height));
          let logs:HashSet<_>=shape.logs.iter().copied().collect();
          assert_eq!(logs.len(),4*shape.trunk_height as usize);
          assert!((0..shape.trunk_height).all(|y|[(0,y,0),(0,y,1),(1,y,0),(1,y,1)].into_iter().all(|p|logs.contains(&p))));
          let leaves:HashSet<_>=shape.leaves.iter().copied().collect();
          assert_eq!(shape.leaves.len(),leaves.len());assert!(leaves.is_disjoint(&logs));
          assert!(leaves.iter().any(|&(xx,_,zz)|xx==4||zz==4));
          assert!(leaves.iter().any(|&(xx,_,zz)|xx==-3||zz==-3));

        }
      }}
    }
}

#[test]
fn formas_por_bioma_existem_no_mundo_gerado() {
    use jogo_voxel::{biome::{biome_at,Biome},block::{DARK_OAK_LOG,JUNGLE_LOG,SPRUCE_LOG},chunk::ChunkPos,generation::generate_chunk};
    for (biome,log,x,y,z,h,width) in [
        (Biome::DarkForest,DARK_OAK_LOG,2365,130,-1974,7,2),
        (Biome::Jungle,JUNGLE_LOG,966,132,-814,27,2),
        (Biome::SnowyTaiga,SPRUCE_LOG,-90,139,-2301,12,1),
    ] {
        assert_eq!(biome_at(0,x,z),biome);
        let c=generate_chunk(0,ChunkPos::from_world(x,z));
        for dx in 0..width {for dz in 0..width {
            for yy in y..y+h {
                assert_eq!(c.get((x+dx).rem_euclid(16),yy,(z+dz).rem_euclid(16)),log);
            }
            assert_ne!(c.get((x+dx).rem_euclid(16),y+h,(z+dz).rem_euclid(16)),log);
        }}
    }
}

#[test]
fn madeira_escura_preserva_atlas_ids_e_drops() {
    use jogo_voxel::{block::{self,BlockRegistry,DARK_OAK_LOG,DARK_OAK_LEAVES,RAIL},item::{ItemRegistry,ITEM_DARK_OAK_LOG,ITEM_DARK_OAK_LEAVES},texture::*};
    let blocks=BlockRegistry::new();
    let items=ItemRegistry::new();
    assert_eq!((RAIL.0,DARK_OAK_LOG.0,DARK_OAK_LEAVES.0),(271,303,304));
    assert!(block::is_log(DARK_OAK_LOG)&&block::is_full_cube(DARK_OAK_LOG));
    assert!(block::is_leaves(DARK_OAK_LEAVES)&&block::is_full_cube(DARK_OAK_LEAVES));
    assert_eq!(items.item_for_block(DARK_OAK_LOG),Some(ITEM_DARK_OAK_LOG));
    assert_eq!(items.item_for_block(DARK_OAK_LEAVES),Some(ITEM_DARK_OAK_LEAVES));
    assert_eq!(blocks.get(DARK_OAK_LOG).drop,Some((ITEM_DARK_OAK_LOG,1,1)));
    assert_eq!(blocks.get(DARK_OAK_LEAVES).drop,None);
    assert_eq!(TILE_RAIL_CORNER,305); assert_eq!(TILE_DARK_OAK_LOG_TOP, TILE_COD_BUCKET + 1); assert!(ATLAS_LAYERS > u32::from(TILE_DARK_OAK_LEAVES));
    let atlas=generate_atlas();
    let len=(TILE_SIZE*TILE_SIZE*4) as usize;
    let leaves=&atlas[TILE_DARK_OAK_LEAVES as usize*len..(TILE_DARK_OAK_LEAVES as usize+1)*len];
    assert!(leaves.chunks_exact(4).any(|p|p[3]==0));
    assert!(leaves.chunks_exact(4).any(|p|p[3]==255));
}

#[test]
fn pinheiros_da_taiga_tocam_o_solo_sem_apagar_a_neve_das_colunas_vizinhas() {
    use jogo_voxel::{
        biome::{biome_at, Biome},
        block::{GRASS, SNOW_LAYER, SPRUCE_LOG},
        chunk::{ChunkPos, CHUNK_SIZE},
        generation::{generate_chunk, terrain_height},
    };
    let seed = 0;
    let center = ChunkPos::from_world(-90, -2301);
    let mut rooted = 0;
    let mut snow = 0;
    for dz in -1..=1 {
        for dx in -1..=1 {
            let pos = center.offset(dx, dz);
            let chunk = generate_chunk(seed, pos);
            let (ox, oz) = pos.origin();
            for z in 0..CHUNK_SIZE {
                for x in 0..CHUNK_SIZE {
                    let (wx, wz) = (ox+x, oz+z);
                    if biome_at(seed, wx, wz) != Biome::SnowyTaiga { continue; }
                    let y = terrain_height(seed, wx, wz);
                    if chunk.get(x, y, z) != GRASS { continue; }
                    let foot = chunk.get(x, y+1, z);
                    if chunk.get(x, y+2, z) == SPRUCE_LOG {
                        assert_eq!(foot, SPRUCE_LOG, "tronco sem base em ({wx}, {y}, {wz})");
                        rooted += 1;
                    } else if foot == SNOW_LAYER {
                        snow += 1;
                    }
                }
            }
        }
    }
    assert!(rooted >= 3 && snow >= 30, "amostra insuficiente: {rooted} troncos, {snow} colunas com neve");
}
