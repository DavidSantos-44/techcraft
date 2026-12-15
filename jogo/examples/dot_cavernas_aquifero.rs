use jogo_voxel::{
    block::{AIR, LAVA, WATER},
    chunk::ChunkPos,
    generation::{generate_chunk, terrain_height, SEA_LEVEL},
    geography::{base_height, find_spawn},
};
use std::{collections::VecDeque, time::Instant};
const S: usize = 64;
const H: usize = 234;
const PL: usize = S * S;
const BANDS: [(usize, usize); 6] = [(8, 9), (10, 19), (20, 31), (32, 47), (48, 63), (64, 79)];
fn main() {
    println!("seed,regiao,lo,hi,total,ar,agua,lava,comp_ar,maior_ar,rota_surface,comp_agua,maior_agua,gen_us,bloco_hash,agua_mar_hash");
    let inland = std::env::var_os("CAVE_INLAND").is_some();
    for seed in 0..12 {
        for mar in [false, true] {
            let (cx, cz) = if mar {
                (-4i32..=4)
                    .flat_map(|x| (-4..=4).map(move |z| (x * 160, z * 160)))
                    .min_by_key(|&(x, z)| {
                        ((base_height(seed, x, z) * 128.) as i32, x.abs() + z.abs())
                    })
                    .unwrap()
            } else if inland {
                let mut land = (-6i32..=6)
                    .flat_map(|x| (-6..=6).map(move |z| (x * 160, z * 160)))
                    .map(|(x, z)| (terrain_height(seed, x, z), x, z))
                    .filter(|(h, _, _)| *h >= SEA_LEVEL + 32)
                    .collect::<Vec<_>>();
                land.sort_unstable();
                match land.get(land.len() / 3) {
                    Some(&(_, x, z)) => (x, z),
                    None => find_spawn(seed),
                }
            } else {
                find_spawn(seed)
            };
            let (px, pz) = (cx.div_euclid(16) - 2, cz.div_euclid(16) - 2);
            let mut v = vec![0u8; H * PL];
            let mut bed = [0; PL];
            let mut time = 0;
            let mut solid = 0u64;
            let mut water = 0u64;
            for zc in 0..4 {
                for xc in 0..4 {
                    let t = Instant::now();
                    let c = generate_chunk(seed, ChunkPos::new(px + xc, pz + zc));
                    time += t.elapsed().as_micros();
                    for z in 0..16 {
                        for x in 0..16 {
                            let col = (xc * 16 + x) as usize + (zc * 16 + z) as usize * S;
                            let h = terrain_height(seed, (px + xc) * 16 + x, (pz + zc) * 16 + z)
                                as usize;
                            bed[col] = h;
                            for y in 0..H {
                                let i = y * PL + col;
                                let id = c.get(x, y as i32, z);
                                v[i] = match id {
                                    AIR => 1,
                                    WATER => 2,
                                    LAVA => 3,
                                    _ => 0,
                                };
                                if v[i] == 0 || id == LAVA {
                                    solid = solid.rotate_left(13)
                                        ^ (id.0 as u64).wrapping_mul(i as u64 + 1);
                                }
                                if id == WATER && (h <= SEA_LEVEL as usize || y >= h) {
                                    water = water.rotate_left(13) ^ i as u64;
                                }
                            }
                        }
                    }
                }
            }
            let interior = |i: usize| i / PL < bed[i % PL];
            let sel = |i: usize| (bed[i % PL] <= SEA_LEVEL as usize) == mar;
            let band = |y: usize| BANDS.iter().position(|&(a, b)| (a..=b).contains(&y));
            let mut m = [[0usize; 9]; 6];
            let mut visited = vec![false; v.len()];
            let mut q = VecDeque::new();
            for i in 0..v.len() {
                if !interior(i) {
                    continue;
                }
                let typ = v[i];
                if sel(i) {
                    if let Some(b) = band(i / PL) {
                        m[b][0] += 1;
                        if typ > 0 {
                            m[b][typ as usize] += 1;
                        }
                    }
                }
                if !(typ == 1 || typ == 2) || visited[i] {
                    continue;
                }
                visited[i] = true;
                q.push_back(i);
                let mut counts = [0usize; 6];
                let mut outside = false;
                while let Some(j) = q.pop_front() {
                    let (x, y, z) = (j % S, j / PL, j / S % S);
                    if sel(j) {
                        if let Some(b) = band(y) {
                            counts[b] += 1;
                        }
                    }
                    let mut visit = |n: usize| {
                        if v[n] != typ {
                            return;
                        }
                        if !interior(n) {
                            if n / PL >= bed[n % PL] && bed[n % PL] > SEA_LEVEL as usize {
                                outside = true;
                            }
                            return;
                        }
                        if !visited[n] {
                            visited[n] = true;
                            q.push_back(n);
                        }
                    };
                    if x > 0 {
                        visit(j - 1);
                    }
                    if x + 1 < S {
                        visit(j + 1);
                    }
                    if z > 0 {
                        visit(j - S);
                    }
                    if z + 1 < S {
                        visit(j + S);
                    }
                    if y > 0 {
                        visit(j - PL);
                    }
                    if y + 1 < H {
                        visit(j + PL);
                    }
                }
                for (b, n) in counts.into_iter().enumerate() {
                    if n == 0 {
                        continue;
                    }
                    let k = &mut m[b];
                    if typ == 1 {
                        k[4] += 1;
                        k[5] = k[5].max(n);
                        if outside {
                            k[6] += n;
                        }
                    } else {
                        k[7] += 1;
                        k[8] = k[8].max(n);
                    }
                }
            }
            for (b, (lo, hi)) in BANDS.into_iter().enumerate() {
                let [n, a, w, l, ca, ma, acc, cw, mw] = m[b];
                println!("{seed},{},{},{},{n},{a},{w},{l},{ca},{ma},{acc},{cw},{mw},{time},{solid},{water}",if mar{"mar"}else{"terra"},lo as i32-64,hi as i32-64);
            }
        }
    }
}
