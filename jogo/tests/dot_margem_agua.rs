use jogo_voxel::{
    block::{fluid_info, BlockId, FluidKind},
    chunk::{Chunk, ChunkPos},
    generation::generate_chunk,
    geography::{river_at, terrain_height},
};
use std::{collections::BTreeMap, time::Instant};
#[derive(Default, Debug)]
struct Count {
    wet: usize,
    lake: usize,
    dry_edge: usize,
    margem_externa: usize,
    wet_drop: usize,
    seam: usize,
    max: i32,
}
#[test]
fn sonda_margens_na_geracao_real() {
    let cases: [(u64, i32, i32); 4] = [
        (4548004504486115676, -5, 6),
        (0, -436, -272),
        (0, 0, 0),
        (20261212, 0, 0),
    ];
    let mut sum = Count::default();
    let t = Instant::now();
    let mut chunks = 0;
    for (seed, x, z) in cases {
        let cx = x.div_euclid(16);
        let cz = z.div_euclid(16);
        let mut cached = BTreeMap::<(i32, i32), Chunk>::new();
        for dx in -3..=3 {
            for dz in -3..=3 {
                cached.insert(
                    (cx + dx, cz + dz),
                    generate_chunk(seed, ChunkPos::new(cx + dx, cz + dz)),
                );
                chunks += 1;
            }
        }
        let col = |x: i32, z: i32| (x.div_euclid(16), z.div_euclid(16));
        let read =
            |x: i32, y: i32, z: i32| cached[&col(x, z)].get(x.rem_euclid(16), y, z.rem_euclid(16));
        let water = |b| matches!(fluid_info(b), Some((FluidKind::Water, _, _)));
        let is_air = |b: BlockId| b.is_air();
        let mut levels = BTreeMap::new();
        for x in (cx - 3) * 16..(cx + 4) * 16 {
            for z in (cz - 3) * 16..(cz + 4) * 16 {
                let h = terrain_height(seed, x, z);
                let w = (h + 1..256).rev().find(|&y| water(read(x, y, z)));
                levels.insert((x, z), (h, w));
            }
        }
        let mut c = Count::default();

        for x in (cx - 2) * 16..(cx + 3) * 16 {
            for z in (cz - 2) * 16..(cz + 3) * 16 {
                let Some(r) = river_at(seed, x, z).filter(|r| r.in_channel()) else {
                    continue;
                };
                let (_, Some(y)) = levels[&(x, z)] else {
                    continue;
                };
                if r.lake {
                    c.lake += 1;
                } else {
                    c.wet += 1;
                }
                for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let (nx, nz) = (x + dx, z + dz);
                    let (nh, nw) = levels[&(nx, nz)];
                    if nw.is_none() && y > nh && is_air(read(nx, y, nz)) {
                        c.dry_edge += 1;
                        c.margem_externa +=
                            usize::from(!river_at(seed, nx, nz).is_some_and(|n| n.in_channel()));
                        c.max = c.max.max(y - nh);
                        c.seam += usize::from(col(x, z) != col(nx, nz));
                    }
                    if nw.is_some_and(|v| y > v + 1) && is_air(read(nx, y, nz)) {
                        c.wet_drop += 1;
                    }
                }
            }
        }
        assert_eq!(
            c.margem_externa, 0,
            "fonte em parede na margem seca externa seed {seed}"
        );
        assert_eq!(
            c.wet_drop, 0,
            "degrau adicional entre colunas molhadas seed {seed}"
        );
        if (seed, x, z) == (4548004504486115676, -5, 6) {
            assert_eq!(c.dry_edge, 0, "a cena do David ainda tem água suspensa");
            assert!(
                c.wet >= 694 && c.lake >= 2213,
                "não vale secar o leito para sumir com a parede"
            );
        }
        println!("CASO seed={seed} x={x} z={z} {c:?}");
        sum.wet += c.wet;
        sum.lake += c.lake;
        sum.dry_edge += c.dry_edge;
        sum.wet_drop += c.wet_drop;
        sum.seam += c.seam;
        sum.max = sum.max.max(c.max);
    }
    println!("TOTAL {sum:?} chunks={chunks} tempo={:?}", t.elapsed());
}
