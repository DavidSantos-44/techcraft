//! Integer samples in the local 1/32 grid. Materials index the supplied palette.
use super::super::carving::{Grid, Mesh};
use super::N;
fn noise(x: i32, y: i32, z: i32) -> i32 {
    let k = ((x * 1381 + y * 3727 + z * 8543) as u32).wrapping_mul(2654435761);
    ((k ^ (k >> 15)) % 100) as i32
}
fn field(i: usize, x: i32, y: i32, z: i32) -> u8 {
    let a = if x < 0 { -1 - x } else { x };
    let b = if y < 0 { -1 - y } else { y };
    let h = noise(x, y, z);
    match i {
        0 => {
            let edge =
                (a - 6).max(0).pow(2) + (b - 13).max(0).pow(2) + ((z + 1).abs() - 6).max(0).pow(2);
            if edge <= 14 && z >= -10 && z < 9 {
                return 89;
            }
            if z >= -12 && z < -9 && a * a + ((y + 1) * 2 / 3).pow(2) < 55 - (z + 10).abs() * 10 {
                return 91;
            }
        }
        1 => {
            if a >= 8 || !(-5..11).contains(&y) || !(-8..8).contains(&z) {
                return 0;
            }
            if y >= 10 && a >= 4 && a <= 7 {
                if matches!(z, 1 | 2) {
                    return if a >= 6 { 1 } else { 93 };
                }
                if z == 3 {
                    return 64;
                }
            }
            if y == 10 && a <= 2 && z == 1 {
                return 95;
            }
            return 89;
        }
        2 => {
            if a < 5 && (-1..5).contains(&y) && (-4..3).contains(&z) {
                if (2..=3).contains(&a) && (-2..=1).contains(&z) && y >= 2 {
                    return if y >= 4 { 0 } else { 33 };
                }
                if y == 4 && (a == 1 || a == 4) && (-2..=1).contains(&z) {
                    return 37;
                }
                if y == 4 {
                    return 98;
                }
                return 78;
            }
        }
        3 | 4 => {
            let u = if i == 3 { -x - 1 } else { x };
            if (-1..6).contains(&u) && (-10..=0).contains(&z) && (y + z / 4).abs() <= 1 {
                return if z <= -9 {
                    59
                } else if y + z / 4 == 1 && u > 0 && u < 5 && z < -1 {
                    74
                } else {
                    90
                };
            }
        }
        5 => {
            if a <= 1 && (-3..=1).contains(&y) && (-1..=1).contains(&z) {
                return 78;
            }
            for j in 0..75 {
                let t = j as f32 / 74.;
                let theta = t * std::f32::consts::TAU * 2.;
                let r = 4.4 - 3.2 * t;
                let dx = x as f32 + 0.5 - r * theta.sin();
                let dz = z as f32 + 0.5 - 4. + r * theta.cos();
                let dy = y as f32 + 2.5 + 4. * t;
                if dx * dx + dz * dz + dy * dy < 1.48 {
                    return if j > 65 { 64 } else { 90 };
                }
            }
        }
        6..=9 => {
            if a < 3 && b < 3 && (-12..=0).contains(&z) {
                if z <= -10 {
                    return if y >= 1 && x == 0 {
                        0
                    } else if a == 0 && y >= 0 {
                        26
                    } else {
                        45
                    };
                }
                return 89;
            }
        }
        10 => {
            if a <= 8
                && (-8..=7).contains(&y)
                && z >= 9
                && z <= if y < -6 {
                    13
                } else if y > 5 {
                    11
                } else {
                    10
                }
            {
                return if z >= 11 { 38 } else { 49 };
            }
            if a <= 1 && y == 6 && (11..=13).contains(&z) {
                return 35;
            }
            if a == 10 && (-7..6).contains(&y) && (0..=7).contains(&z) {
                return 40;
            }
            if a == 11 && (-3..=1).contains(&y) && (-5..=0).contains(&z) {
                return if y == -3 || y == 1 || z == 0 || z == -5 {
                    60
                } else {
                    22
                };
            }
            if b <= 1
                && ((a == 10 && (-11..8).contains(&z))
                    || (a <= 10 && z == -13)
                    || (a >= 9 && a <= 10 && z == -12))
            {
                return 22;
            }
            if a == 9 && (-7..6).contains(&y) && (7..=9).contains(&z) {
                return 44;
            }
        }
        11 | 12 => {
            let head = i == 12;
            let (w, d, height) = if head { (8, 5, 8) } else { (10, 14, 9) };
            let side = a >= w && a <= w + 1 && y.abs() <= d && z.abs() <= 5;
            let top = z >= height && z <= height + 1 && a <= w - 3 && y.abs() <= d;
            if side || top {
                let u = if side { z } else { x };
                let field = (y as f32 * 0.55 + u as f32 * 0.36).sin()
                    + (u as f32 * 0.85 - y as f32 * 0.17).cos();
                let thick = if side { a - w } else { z - height };
                if field > 0.48 + thick as f32 * 0.62 {
                    return if h < 24 { 32 } else { 18 };
                }
            }
        }
        _ => unreachable!(),
    }
    0
}
pub(super) fn build(l: usize) -> Mesh {
    let mut mesh = Mesh::default();
    let step = 1 << l;
    for i in 0..N {
        let (lo, hi) = match i {
            0 | 10 | 11 => ([-12, -20, -16], [12, 20, 16]),
            1 | 12 => ([-12, -8, -8], [12, 12, 12]),
            _ => ([-8, -8, -12], [8, 8, 12]),
        };
        let dim = std::array::from_fn(|k| ((hi[k] - lo[k]) / step) as usize);
        let mut g = Grid {
            lo,
            dim,
            step,
            vox: vec![0; dim.iter().product()],
        };
        for z in lo[2]..hi[2] {
            for y in lo[1]..hi[1] {
                for x in lo[0]..hi[0] {
                    let mut id = field(i, x, y, z);
                    if id == 0 {
                        continue;
                    }
                    let p = g.index(std::array::from_fn(|k| {
                        (([x, y, z][k] - lo[k]) / step) as usize
                    }));
                    if l == 0 && id == 89 {
                        let h = noise(x, y, z);
                        if h < 5 {
                            id = 64
                        } else if h < 19 {
                            id = 97
                        } else if h < 34 {
                            id = 83
                        } else if h < 47 {
                            id = 90
                        }
                    }
                    // Occupancy union with priority for recessed eyes, nostrils and buckle.
                    if l == 0 && id != 89 && noise(x + 113, y, z) < 30 {
                        id = match id {
                            98 => 100,
                            78 => 74,
                            90 => 91,
                            49 => 55,
                            40 => 38,
                            22 => 19,
                            45 => 47,
                            18 => 24,
                            _ => id,
                        };
                    }
                    let old = g.vox[p];
                    if old == 0 || matches!(id, 1 | 33 | 60) || id == 93 && old != 1 {
                        g.vox[p] = id
                    }
                }
            }
        }
        let start = mesh.indices.len() as u32;
        let first = mesh.vertices.len();
        g.greedy(&mut mesh);
        if (6..10).contains(&i) {
            for v in &mut mesh.vertices[first..] {
                v.pos[2] *= 0.96;
            }
        }
        mesh.spans.push(start..mesh.indices.len() as u32);
    }
    mesh.compact_vertices();
    mesh
}
