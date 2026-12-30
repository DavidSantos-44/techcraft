use super::super::carving::{Grid, Mesh};
use super::V;
// Materiais 1..86 do evocador, 100..154 do vex. Zero é ar.
fn sample(k: usize, x: i32, y: i32, z: i32) -> u8 {
    let a = x.abs();
    let b = y.abs();
    let t = -z;
    let grain = ((x * 31 + y * 13 + z.div_euclid(3) * 7).rem_euclid(5)) as u8;
    let skin = 60 + grain;
    let gold = 78 + grain;
    let fold = [28, 38, 40, 33, 26, 34][((a + b) % 6) as usize];
    let cloth = if grain == 0 { fold - 2 } else { fold };
    // Cristas verticais interrompidas por pregas na barra.
    if k == 0
        && (10..=41).contains(&z)
        && (a == 5 || a == 7)
        && b == if z < 23 { 7 } else { 6 }
        && z % 13 != 0
    {
        return 38 + grain % 3;
    }
    match k {
        0 => {
            let skirt = z < 23;
            let w = if skirt { 10 } else { 8 };
            let d = if skirt { 6 } else { 5 };
            if !(7..=45).contains(&z) || a > w || b > d || a + b > w + d - 2 {
                return 0;
            }
            if skirt && a <= 1 && z < 16 && y >= 0 {
                return 0;
            }
            if z <= 9 || z >= 43 || y == d && a == 3 {
                return gold;
            }
            if y == d && a < 3 {
                if [18, 27, 36].iter().any(|h| a + (z - h).abs() == 2) {
                    return gold;
                }
                return 13;
            }
            if a == w && b == 1 || b == d && a == 6 {
                return 20;
            }
            return cloth;
        }
        1 => {
            if a <= 2 && (1..=9).contains(&z) && (7..=12).contains(&y) {
                return if z <= 2 { 45 } else { 54 + grain };
            }
            if !(0..=16).contains(&z) || a > 8 || b > 7 || a + b > 14 {
                return 0;
            }
            if y >= 7 {
                if (2..=7).contains(&a) && (9 + a / 3..=11 + a / 3).contains(&z) || a < 2 && z == 9
                {
                    return 9;
                }
                if (7..=8).contains(&z) && (3..=6).contains(&a) {
                    return if a < 5 { 44 } else { 86 };
                }
                if z == 1 && a < 5 || z == 0 && a == 4 {
                    return 46;
                }
            }
            return if z >= 15 { 54 + grain } else { skin };
        }
        2 | 5 => {
            let w = if t >= 7 { 5 } else { 4 };
            if (-2..=17).contains(&t) && a <= w && b <= w && a + b <= 2 * w - 2 {
                return match t {
                    12 | 13 => gold,
                    14.. => 12 + grain,
                    _ => cloth,
                };
            }
        }
        3 | 6 => {
            if (-1..=5).contains(&t) && a <= 3 && b <= 2 {
                return skin;
            }
            if (6..=9).contains(&t) && a <= 3 && a % 2 == 1 && b <= 1 {
                return skin;
            }
            if a == 4 && b <= 1 && (3..=6).contains(&t) {
                return 55;
            }
        }
        4 | 7 => {
            if (0..=27).contains(&t) && a <= 3 && y >= -3 && y <= if t >= 23 { 5 } else { 3 } {
                return if t >= 23 { 2 + grain } else { 22 + grain };
            }
        }
        10 => {
            if a <= 2 && b <= 2 && z >= 0 && z <= 16 && a * 2 + z <= 16 {
                return if z > 4 { 85 } else { 25 };
            }
        }
        11 => {
            if (1..=13).contains(&z) && a <= 6 && b <= 5 && a + b <= 10 {
                if y == 5 {
                    if (2..=4).contains(&a) && (7..=9).contains(&z) {
                        return if z == 8 && a == 3 { 154 } else { 150 };
                    }
                    if a <= 4 && (2..=5).contains(&z) {
                        return if a % 2 == 1 && (z == 2 || z == 5) {
                            148
                        } else {
                            101
                        };
                    }
                }
                return 125 + grain;
            }
            if (-7..=0).contains(&z) && a <= 3 && b <= 2 {
                return 126 + grain;
            }
            if (-13..=-8).contains(&z) && a <= 3 && b <= 1 && t <= 13 - (a * 3 + x).rem_euclid(5) {
                return 130 + grain;
            }
        }
        12 | 14 => {
            if (-1..=8).contains(&t) && a <= 1 && b <= 1 {
                return if t >= 6 { 112 + grain } else { 125 + grain };
            }
        }
        13 | 15 => {
            let u = if k == 13 { -x } else { x };
            if (0..=11).contains(&u) && y == 0 {
                let top = u / 2 + 3;
                let bottom = -6 + u / 3 + u.rem_euclid(3);
                if z >= bottom && z <= top {
                    return if z == top || z == bottom || u == 11 {
                        110
                    } else {
                        133 + grain
                    };
                }
            }
        }
        16 => {
            if z == 3 && a <= 3 && b <= 1 {
                return 123;
            }
            if a <= 1 && b <= 1 && (-3..=2).contains(&z) {
                return 105;
            }
            if a <= 1 && b == 0 && (4..=16).contains(&z) && z + a <= 16 {
                return if x == 0 { 139 } else { 144 };
            }
        }
        _ => {}
    }
    0
}
pub(super) fn build(l: usize) -> Mesh {
    let mut m = Mesh::default();
    let step = 1 << l;
    for k in 0..17 {
        let first = m.indices.len() as u32;
        if k == 8 || k == 9 {
            for i in 0..if k == 8 { 24 } else { 26 } {
                let angle = i as f32 * 2.4;
                let r = if i % 3 == 0 { 4. } else { 7. };
                let s = if i % 4 == 0 { 1.3 } else { 0.85 };
                m.block(
                    V(r * angle.sin(), r * angle.cos(), (i % 9) as f32 - 4.),
                    V(s, s, s),
                    if i % 3 == 0 { 53 } else { 73 },
                );
            }
        } else {
            let (lo, size) = match k {
                0 => ([-12, -8, 4], [24, 16, 44]),
                1 => ([-12, -8, 0], [24, 24, 20]),
                11 => ([-8, -8, -16], [16, 16, 32]),
                13 | 15 => ([-12, -4, -8], [24, 8, 20]),
                10 | 16 => ([-4, -4, -4], [8, 8, 24]),
                _ => ([-8, -8, -28], [16, 16, 32]),
            };
            let dim = size.map(|v| (v / step) as usize);
            let mut g = Grid {
                lo,
                step,
                dim,
                vox: vec![0; dim.iter().product()],
            };
            for z in 0..size[2] {
                for y in 0..size[1] {
                    for x in 0..size[0] {
                        let id = sample(k, x + lo[0], y + lo[1], z + lo[2]);
                        if id == 0 {
                            continue;
                        }
                        let i = g.index([x, y, z].map(|v| (v / step) as usize));
                        let old = g.vox[i];
                        let priority = |v| match v {
                            154 => 5,
                            150 | 44 => 4,
                            148 | 9 | 101 | 78..=82 => 3,
                            0 => 0,
                            _ => 1,
                        };
                        if priority(id) > priority(old) {
                            g.vox[i] = id;
                        }
                    }
                }
            }
            g.greedy(&mut m);
        }
        m.spans.push(first..m.indices.len() as u32);
    }
    m.compact_vertices();
    m
}
