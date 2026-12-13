#![allow(dead_code)]
mod biome;
mod eixo;
mod geography;
mod generation {
    pub use crate::geography::{terrain_height, water_body_at, SEA_LEVEL};
}
use std::collections::BTreeMap;

fn main() {
    let mut overlaps = 0;
    let mut rises = 0;
    let mut largest_drop = 0;
    let mut worst_rise = 0;
    let mut example = None;
    let mut measured = 0;
    for seed in 0..16 {
        let mut grid = BTreeMap::<(i32, i32), (i32, i32)>::new();
        let mut courses = Vec::new();
        for river in geography::rivers_near(seed, 0, 0)
            .into_iter()
            .filter(|p| p.mouth == geography::RiverMouth::Sea)
        {
            let input = river
                .points
                .iter()
                .map(|p| [p.x, p.z, p.level])
                .collect::<Vec<_>>();
            let cols = eixo::rasterizar(&input).expect("eixo da amostra");
            for c in &cols {
                grid.entry((c.x, c.z))
                    .and_modify(|pair| {
                        pair.0 = pair.0.min(c.y);
                        pair.1 = pair.1.max(c.y);
                    })
                    .or_insert((c.y, c.y));
            }
            courses.push((river.id, cols));
        }
        overlaps += grid.values().filter(|&&(lo, hi)| lo < hi).count();
        largest_drop = largest_drop.max(grid.values().map(|&(lo, hi)| hi - lo).max().unwrap_or(0));
        for (id, cols) in courses {
            for w in cols.windows(2) {
                let a = w[0];
                let b = w[1];
                let na = grid[&(a.x, a.z)].0;
                let nb = grid[&(b.x, b.z)].0;
                measured += 1;
                if nb > na {
                    rises += 1;
                    worst_rise = worst_rise.max(nb - na);
                    if example.is_none() {
                        example = Some((seed, id, (a.x, a.z, a.y), (b.x, b.z, b.y), (na, nb)));
                    }
                }
            }
        }
    }
    println!("distinct_overlap_cols={overlaps} maximum_merged_cut={largest_drop} uphill={rises}/{measured} maximum_uphill={worst_rise} first={example:?}");
}
