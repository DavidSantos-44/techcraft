// Sample the occupied volume once. Greedy emits only air-facing boundaries,
// so the uploaded shell has no internal faces.
use super::super::carving::{Grid, Mesh};
use super::N;
fn hash(x: i32, y: i32, z: i32) -> u32 {
    let n = ((x * 1349 + y * 7853 + z * 11239) as u32).wrapping_mul(2654435761);
    (n ^ (n >> 15)) % 100
}
fn field(i: usize, x: i32, y: i32, z: i32) -> u8 {
    let a = (2 * x + 1).abs() / 2;
    let b = (2 * y + 1).abs() / 2;
    let c = (2 * z + 1).abs() / 2;
    let h = hash(x, y, z);
    match i {
        0 => {
            let round = |d: i32| (d - 51).max(0).pow(2);
            if round(a) + round(b) + round(c) > 40 {
                return 0;
            }
            if a.max(b).max(c) < 51 {
                return 106;
            }
            let (u, v) = if a >= 55 {
                (y, z)
            } else if b >= 55 {
                (x, z)
            } else {
                (x, y)
            };
            let cell = u.div_euclid(27);
            let vein = u.rem_euclid(27)
                == 13
                    + (v + cell * 9).rem_euclid(17).abs_diff(8) as i32 / 2
                    + (v.div_euclid(4)).rem_euclid(2)
                && hash(cell, v.div_euclid(18), 9) < 27;
            if vein {
                40
            } else if h < 5 {
                90
            } else if h > 95 {
                121
            } else if hash(x >> 3, y >> 3, z >> 3) < 16 {
                102
            } else {
                114
            }
        }
        1 | 2 => {
            let eye = (a - 26).abs();
            let line = 15 + (a - 26) / 4;
            let depth = y - 58;
            if i == 1 {
                if eye <= 15 && (z - line).abs() <= 2 && depth < 3 {
                    return 1;
                }
                if a <= 15 && (z + 12 + a / 4).abs() <= 2 && depth < 3 {
                    return 3;
                }
            } else {
                if eye <= 12 && (z - 15).abs() <= 11 && depth < 3 {
                    return if eye < 4 && (z - 15).abs() < 4 {
                        128
                    } else if eye > 10 {
                        70
                    } else {
                        100
                    };
                }
                if a <= 26 && (z + 20).abs() <= 21 && depth < 3 {
                    return if a >= 23 || (z + 20).abs() > 18 {
                        70
                    } else if h < 14 {
                        29
                    } else {
                        18
                    };
                }
            }
            if i == 2 {
                return 0;
            }
            let drop = (a - 26).pow(2) + (z + 42).pow(2) + (depth - 2).pow(2);
            if drop < 34 || (eye <= 3 && z < line - 2 && z >= -42 && depth < 4) {
                if eye >= 3 {
                    25
                } else if h < 16 {
                    56
                } else {
                    37
                }
            } else {
                0
            }
        }
        3 if (2 * a + 1).pow(2) + (2 * b + 1).pow(2) + (2 * c + 1).pow(2) < 37 * 37 => {
            if h < 8 {
                124
            } else if h < 20 {
                127
            } else if h < 34 {
                89
            } else {
                118
            }
        }
        4 | 5 => 1,
        6..=9 => {
            let tip = i == 8;
            let ring = (-z).rem_euclid(12) < 2;
            let radius = if i == 9 {
                6
            } else {
                [9, 8, 6][i - 6] - if tip && z < -20 { (-20 - z) / 3 } else { 0 }
            };
            if a >= radius || b >= radius || a + b >= 2 * radius - 2 {
                return 0;
            }
            if ring {
                if h < 20 {
                    57
                } else {
                    81
                }
            } else if h < 10 {
                94
            } else if h > 95 {
                119
            } else {
                112
            }
        }
        _ => 0,
    }
}
pub(super) fn build(l: usize) -> Mesh {
    let mut mesh = Mesh::default();
    for i in 0..N {
        let step = if i == 4 || i == 5 { 1 } else { 1 << l };
        let (lo, hi) = match i {
            0 => ([-58; 3], [58; 3]),
            1 | 2 => ([-44, 58, -48], [44, 66, 32]),
            3 => ([-20; 3], [20; 3]),
            4 | 5 => ([-1; 3], [1; 3]),
            9 => ([-8, -8, -80], [8, 8, 4]),
            _ => ([-12, -12, -28], [12, 12, 4]),
        };
        let dim = std::array::from_fn(|k| ((hi[k] - lo[k]) / step) as usize);
        let mut grid = Grid {
            lo,
            dim,
            step,
            vox: vec![0; dim.iter().product()],
        };
        if (i < 6) || (l == 2) == (i == 9) {
            for z in lo[2]..hi[2] {
                for y in lo[1]..hi[1] {
                    for x in lo[0]..hi[0] {
                        let id = field(i, x, y, z);
                        if id == 0 {
                            continue;
                        }
                        let p = grid.index(std::array::from_fn(|k| {
                            (([x, y, z][k] - lo[k]) / step) as usize
                        }));
                        if grid.vox[p] == 0 || id == 128 || id == 1 {
                            grid.vox[p] = id;
                        }
                    }
                }
            }
        }
        let start = mesh.indices.len() as u32;
        if grid.vox.iter().any(|&v| v != 0) {
            grid.greedy(&mut mesh);
        }
        mesh.spans.push(start..mesh.indices.len() as u32);
    }
    mesh.compact_vertices();
    mesh
}
