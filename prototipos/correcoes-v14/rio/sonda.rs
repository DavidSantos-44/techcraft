#![allow(dead_code)]
mod biome;
mod geography;
mod generation {
    pub use crate::geography::{terrain_height, water_body_at, SEA_LEVEL};
}
use geography::*;
fn main() {
    let mut paths = 0;
    let mut points = 0;
    let mut canonical_up = 0;
    let mut falls = 0;
    let mut raised = 0;
    let mut rise = 0;
    let mut base_rise = 0;
    let mut introduced = 0;
    let mut removed = 0;
    let mut compared = 0;
    let mut missing = 0;
    let mut example = None;
    for seed in 0..16 {
        for path in rivers_near(seed, 0, 0)
            .into_iter()
            .filter(|p| p.mouth == RiverMouth::Sea)
        {
            paths += 1;
            canonical_up += path
                .points
                .windows(2)
                .filter(|w| w[1].level > w[0].level + 0.001)
                .count();
            let mut prev = None;
            for w in path.points.windows(2) {
                let a = w[0];
                let b = w[1];
                let steps = (b.x - a.x).hypot(b.z - a.z).ceil().max(1.) as usize;
                for s in 0..steps {
                    let t = s as f32 / steps as f32;
                    let x = (a.x + (b.x - a.x) * t).round() as i32;
                    let z = (a.z + (b.z - a.z) * t).round() as i32;
                    if prev.is_some_and(|(px, pz, _, _)| px == x && pz == z) {
                        continue;
                    }
                    points += 1;
                    let Some(info) = river_at(seed, x, z).filter(|i| i.in_channel() && !i.lake)
                    else {
                        missing += 1;
                        prev = None;
                        continue;
                    };
                    let h = terrain_height(seed, x, z);
                    let base = (info.level.floor() as i32).max(SEA_LEVEL.min(h));
                    let mut top = base;
                    if info.fall {
                        falls += 1;
                        top = top.max((info.level + 4.0).floor() as i32);
                        if top > base {
                            raised += 1;
                            if example.is_none() && h < base {
                                example = Some((seed, path.id, x, z, h, base, top));
                            }
                        }
                    }
                    if let Some((_, _, previous, base_prev)) = prev {
                        compared += 1;
                        if top > previous {
                            rise += 1;
                        }
                        if base > base_prev {
                            base_rise += 1;
                            if base_rise <= 8 {
                                eprintln!("seed={seed} id={:?} x={x} z={z} base_prev={base_prev} base={base} atual={:.3} esperado={:.3} distancia={:.3}",path.id,info.level,a.level+(b.level-a.level)*t,info.distance);
                            }
                        }
                        if top > previous && base <= base_prev {
                            introduced += 1;
                        }
                        if top <= previous && base > base_prev {
                            removed += 1;
                        }
                    }
                    prev = Some((x, z, top, base));
                }
            }
        }
    }
    println!("paths={paths} canonical_up={canonical_up} points={points} non_channel_or_lake={missing} falls={falls} raised={raised} upward_pairs={rise}/{compared} base_up={base_rise} introduced={introduced} masked={removed} first={example:?}");
}
