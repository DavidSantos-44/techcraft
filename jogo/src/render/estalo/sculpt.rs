// Estalo, escultura local em unidades de 1/32. Zero é ar.
use super::super::carving::{Grid, Mesh};
use super::V;

fn bark(x: i32, y: i32, z: i32) -> u8 {
    let hash = |x: i32, y: i32, z: i32| {
        ((x * 179 + y * 317 + z * 811) as u32).wrapping_mul(2654435761) >> 24
    };
    let grain = hash(x, y, z.div_euclid(7));
    if grain < 18 {
        return 9;
    }
    let base = if grain < 58 {
        20
    } else if grain > 213 {
        49
    } else {
        32
    };
    base + (hash(x.div_euclid(2), y.div_euclid(2), z.div_euclid(3)) % 12) as u8
}
fn wood(k: usize, x: i32, y: i32, z: i32) -> u8 {
    let a = x.abs();
    let b = y.abs();
    let color = if k == 10 {
        bark(x, y, z)
    } else {
        // Fibras finas nas peças articuladas, com lascas mais claras.
        let grain = bark(x, y, z);
        if grain > 9 {
            grain + (x * 17 + y * 11 + z.div_euclid(2) * 7).rem_euclid(5) as u8
        } else {
            grain
        }
    };
    let amber = if z % 5 == 0 { 83 } else { 76 };
    let zig = [0, 1, 1, 2, 3, 2, 1, -1, -2, -1][z.rem_euclid(10) as usize];
    match k {
        0 => {
            if (26..=31).contains(&z) && a <= 3 && b <= 2 {
                return color;
            }
            if (0..=26).contains(&z) {
                let w = if z < 6 {
                    7
                } else if z < 14 {
                    6
                } else {
                    8
                };
                if (a == w + 1 || a == w + 2) && b < 2 && (z == 4 || z == 25) {
                    return 20;
                }
                if a <= w && b <= 4 && a + b <= w + 3 {
                    let vein = x - zig;
                    if b == 4
                        && (vein.abs() <= i32::from(z % 4 == 0)
                            || (x + z - 13).abs() == 0 && z >= 13 && z <= 19
                            || x == z - 13 && z > 13 && z < 20)
                    {
                        return amber;
                    }
                    if b == 4 && vein == 1 {
                        return 2;
                    }
                    return color;
                }
                if b == 5 && (a == 4 || a == w - 2) && color >= 45 {
                    return color;
                }
            }
            if (-3..=1).contains(&z) && a <= 6 && b <= 3 {
                return color;
            }
        }
        1 => {
            if a >= 3
                && b <= 1
                && (((a + 6..=a + 7).contains(&z) && a <= 6)
                    || ((a - 1..=a).contains(&z) && a <= 8))
            {
                return 23;
            }
            if (-1..=12).contains(&z) && a <= 5 && b <= 5 && a + b <= 9 && a + (z - 6).abs() <= 10 {
                if y >= 4 {
                    for (u, v) in [(-3, 9), (3, 9), (0, 5)] {
                        let r = (x - u).abs().max((z - v).abs());
                        if r == 0 {
                            return 84;
                        }
                        if r == 1 {
                            return if x >= u && z >= v { 83 } else { 1 };
                        }
                    }
                    if z == 1 && a <= 2 || a == 2 && (6..=8).contains(&z) {
                        return 1;
                    }
                    if x == 4 && z >= 9 || x == 1 && z == 0 {
                        return amber;
                    }
                }
                return color;
            }
        }
        10 => {
            let u = if a >= b { y } else { x };
            let d = a.max(b);
            if d >= 15 {
                let r = (u * 2).abs() + z.abs();
                if r < 5 {
                    return 84;
                }
                if r < 13 + (zig + 1) || u == zig && z.abs() < 15 {
                    return amber;
                }
                if r < 17 {
                    return 10;
                }
            }
            if z.abs() >= 15 {
                return if (x * x + y * y) % 37 < 7 { 19 } else { 46 };
            }
            return color;
        }
        _ => {
            let right = if k >= 6 { 1 } else { -1 };
            let arm = matches!(k, 2 | 3 | 6 | 7);
            let lower = k % 2 == 1;
            let t = -z;
            if arm && !lower && t < 0 && a <= 6 && b <= 1 && (-t == a + 2 || -t == a + 1) {
                return 19;
            }
            if arm && lower && (15..=27).contains(&t) {
                let finger = 2 + (t - 15) / 5;
                if ((a == finger || t % 5 == 0 && a == finger - 1) && b == 0)
                    || (a == 0 && b <= 1 && t <= 24)
                {
                    return color;
                }
            }
            if !arm
                && lower
                && (18..=21).contains(&t)
                && a <= 2
                && (-2..=5).contains(&y)
                && (y <= 2 || a % 2 == 0 && t >= 20)
            {
                return color;
            }
            let r = match (arm, lower) {
                (true, false) if t <= 3 => 3,
                (true, true) if t < 13 => 1,
                (false, true) => 1,
                _ => 2,
            };
            if (-2..=18).contains(&t) && a <= r && b <= r && a + b <= 2 * r - i32::from(r >= 3) {
                if b == r
                    && (3..=13).contains(&t)
                    && x == right * (zig / 2)
                    && (!lower || t % 4 != 0)
                {
                    return amber;
                }
                return color;
            }
            if a == r + 1 && b <= 1 && (t == 5 || t == 6 || t == 14) {
                return color;
            }
        }
    }
    0
}
pub(super) fn build(level: usize) -> Mesh {
    let mut mesh = Mesh::default();
    for k in 0..12 {
        let start = mesh.indices.len() as u32;
        if k == 11 {
            mesh.block(V(0., 0., 0.), V(1., 1., 1.), 76);
        } else {
            let step = if k == 10 { 1 } else { 1 << level };
            let (lo, size) = match k {
                0 => ([-12, -8, -4], [24, 16, 32]),
                1 => ([-12, -8, -4], [24, 16, 20]),
                10 => ([-16; 3], [32; 3]),
                _ => ([-8, -8, -28], [16, 16, 40]),
            };
            let dim = size.map(|s| (s / step) as usize);
            let mut grid = Grid {
                lo,
                dim,
                step,
                vox: vec![0; dim.iter().product()],
            };
            for z in 0..size[2] {
                for y in 0..size[1] {
                    for x in 0..size[0] {
                        let id = wood(k, x + lo[0], y + lo[1], z + lo[2]);
                        if id == 0 {
                            continue;
                        }
                        let idx = grid.index([x, y, z].map(|v| (v / step) as usize));
                        let p = &mut grid.vox[idx];
                        if *p == 0 || id >= 70 && id > *p {
                            *p = id;
                        }
                    }
                }
            }
            grid.greedy(&mut mesh);
        }
        mesh.spans.push(start..mesh.indices.len() as u32);
    }
    mesh
}
