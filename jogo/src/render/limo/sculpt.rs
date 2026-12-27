//! Local coordinates in 1/32 blocks. Clothing is a separate surface with torn openings.
use super::super::carving::{Grid, Mesh};
use super::N;
fn hash(x: i32, y: i32, z: i32) -> i32 {
    let n = (x * 7237 + y * 12907 + z * 4391) as u32;
    let n = n.wrapping_mul(0x9e3779b9);
    ((n ^ (n >> 16)) % 100) as i32
}
fn wound(x: i32, y: i32, z: i32, front: i32) -> u8 {
    let d = x * x * 2 + z * z;
    if y == front + 2 && x.abs() <= 2 && (x.abs() == z.abs() || x.abs() == (z - 3).abs()) {
        9
    } else if d <= 10 && y <= front + 1 {
        7
    } else if d <= 16 && y <= front {
        8
    } else {
        0
    }
}
fn voxel(i: usize, x: i32, y: i32, z: i32) -> u8 {
    let a = x.abs();
    let b = y.abs();
    let h = hash(x, y, z);
    let ring = |w: i32, d: i32| a <= w && b <= d && (a == w || b == d);
    let patch = |u, v, f| if y >= f { wound(x - u, y, z - v, f) } else { 0 };
    match i {
        0 => {
            if !(0..15).contains(&z) {
                return 0;
            }
            let scar = patch(-5, 12, 7);
            if scar != 0 {
                return scar;
            }
            if z >= 13 && a == 7 && y < 2 && h < 24 {
                return 0;
            }
            if a > 7 || b > 7 || a + b > 13 {
                return 0;
            }
            if y >= 5 && (2..=5).contains(&a) && (7..=9).contains(&z) {
                return if y > 5 {
                    0
                } else if z == 8 {
                    6
                } else {
                    5
                };
            }
            if y >= 5 && a <= 5 && (2..=5).contains(&z) {
                return if y == 7
                    && ((z == 5 && matches!(x, -4 | -1 | 0 | 3))
                        || (z == 2 && matches!(x, -3 | 2 | 4)))
                {
                    10
                } else if y == 5 {
                    5
                } else {
                    0
                };
            }
            if y >= 7 && a <= 1 && z == 6 {
                return 8;
            }
            if z >= 13 && y < 4 && h < 80 {
                return 2;
            }
            1
        }
        1 => {
            if z < 0
                && y == 5
                && ((x == 5 && z >= -5) || (x == 1 && z >= -3) || (x == -6 && z >= -4))
            {
                return 3;
            }
            if !(0..22).contains(&z) {
                return 0;
            }
            let scar = patch(-3, 12, 4);
            if scar != 0 {
                return scar;
            }
            let hole = y > 0
                && ((x + 3).pow(2) + (z - 12).pow(2) < 22 || (x - 4).pow(2) + (z - 5).pow(2) < 10);
            if ring(8, 5) && !hole && z >= (x + 9).rem_euclid(4) && !(z >= 19 && a < 4) {
                3
            } else if a <= 7 && b <= 4 && a + b <= 10 {
                if z < 2 {
                    4
                } else {
                    1
                }
            } else {
                0
            }
        }
        2..=9 => {
            let arm = i < 6;
            let lower = i % 2 == 1;
            let w = if arm { 2 } else { 3 };
            if z > 0 || z < -if lower { 13 } else { 12 } {
                return 0;
            }
            if lower && z <= -10 {
                if arm {
                    return if a <= 2 && b <= 2 && (z >= -11 || x % 2 == 0 || y == 2) {
                        1
                    } else {
                        0
                    };
                }
                return if a <= 3 && (-3..=5).contains(&y) && (y < 5 || x % 2 == 0) {
                    1
                } else {
                    0
                };
            }
            let scar = match i {
                2 => patch(-1, -8, w),
                5 => patch(0, -4, w),
                6 => patch(-1, -9, w),
                9 => patch(1, -6, w),
                7 if a < 2 && (-5..=-2).contains(&z) && y == w => 8,
                _ => 0,
            };
            if scar != 0 {
                return scar;
            }
            if ring(w + 1, w + 1)
                && ((arm && !lower && z > -6 + x % 3)
                    || (!arm
                        && !lower
                        && z > -12 + (x + i as i32).rem_euclid(4)
                        && !(i == 6 && y > 0 && a < 3 && z < -4)))
            {
                return if arm { 3 } else { 4 };
            }
            if a <= w && b <= w && a + b < 2 * w {
                1
            } else {
                0
            }
        }
        10..=15 => {
            let (w, d, lo, hi) = match i {
                10 => (8, 8, 0, 15),
                11 => (9, 6, -2, 22),
                12 | 14 => (4, 4, -12, 1),
                _ => (5, 5, -12, 1),
            };
            let u = z + (x + 9) / 3;
            if ring(w, d)
                && z >= lo
                && z < hi
                && !(i == 10 && y > 0 && z < 10 && a < 7)
                && !(i == 11 && y > 0 && x < 1 && (8..16).contains(&z))
            {
                if u.rem_euclid(5) == 0 {
                    0
                } else if u.rem_euclid(5) == 1 {
                    12
                } else {
                    11
                }
            } else if i == 11 && y == 7 && (10..=12).contains(&(z - x)) && a <= 9 {
                11
            } else if x == w && b <= 1 && z >= lo - 5 && z < lo {
                12
            } else {
                0
            }
        }
        16..=19 => {
            let (w, d, top) = match i {
                16 => (8, 8, 14),
                17 => (9, 6, 21),
                _ => (4, 4, 0),
            };
            if i <= 17
                && y >= d
                && y <= d + 1
                && ((x - 5).pow(2) + (z - top + 2).pow(2) <= 4
                    || (x - 2).pow(2) + (z - top + 1).pow(2) <= 1)
            {
                return 14;
            }
            if z > top || z < top - 29 {
                return 0;
            }
            if z == top && a <= w && b < d && y <= 0 {
                return 13;
            }
            for (n, p) in [-3, 0, 3].into_iter().enumerate() {
                let u = a - w - (z / 5).rem_euclid(2);
                if z > top - 28 + 5 * n as i32
                    && (y - p).abs() <= 1
                    && (u == 0 || u == 1 && z.rem_euclid(6) < 3)
                {
                    return 13;
                }
            }
            0
        }
        20 => {
            if a <= 1 && (7..=11).contains(&y) && (3..=7).contains(&z) {
                1
            } else {
                0
            }
        }
        21 => {
            if (ring(9, 6) && z >= -9 + x.rem_euclid(5) && z < 21)
                || (a <= 9 && y == 7 && z >= -8 && z < 20 && x % 3 != 0)
            {
                15
            } else {
                0
            }
        }
        22 => {
            if (ring(9, 9) && z >= 7 && z <= 15 && (y < 8 || z >= 11 || a > 6))
                || (z == 15 && a <= 9 && b <= 9)
            {
                16
            } else {
                0
            }
        }
        23 => {
            if ring(10, 8) && (2..22).contains(&z) || z == 22 && a >= 5 && a <= 10 && b <= 8 {
                16
            } else {
                0
            }
        }
        24 | 25 => {
            if ring(6, 6) && (-12..=0).contains(&z) {
                16
            } else {
                0
            }
        }
        26 => {
            if (x.abs() <= 1 && (-13..=-10).contains(&z) && (-5..=20).contains(&y))
                || (a <= 4 && y == 4 && (-13..=-10).contains(&z))
            {
                if y < 4 {
                    15
                } else {
                    16
                }
            } else {
                0
            }
        }
        _ => 0,
    }
}
pub(super) fn build(l: usize) -> Mesh {
    let mut mesh = Mesh::default();
    let step = 1 << l;
    for i in 0..N {
        let (lo, hi) = match i {
            0 | 10 | 20 | 22 => ([-12, -12, -4], [12, 16, 20]),
            1 | 11 | 17 | 21 | 23 => ([-12, -12, -12], [12, 12, 24]),
            16 => ([-12, -12, -16], [12, 12, 20]),
            18 | 19 => ([-8, -8, -32], [8, 8, 4]),
            26 => ([-8, -8, -16], [8, 24, 4]),
            _ => ([-8, -8, -20], [8, 12, 4]),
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
                    let mut id = voxel(i, x, y, z);
                    if id == 0 {
                        continue;
                    }
                    let p = g.index(std::array::from_fn(|k| {
                        (([x, y, z][k] - lo[k]) / step) as usize
                    }));
                    if l == 0 {
                        let h = hash(x, y, z);
                        if id == 1 && h < 9 {
                            id = 2
                        } else if h < if i < 2 {
                            33
                        } else if i < 10 {
                            26
                        } else {
                            15
                        } && id != 6
                        {
                            id += 32;
                        }
                    }
                    // Retain thin fabric and silhouette, prioritizing eyes and stitches in each cluster.
                    let prev = g.vox[p];
                    if prev != 6 && (id == 6 || prev != 9 && id >= prev) {
                        g.vox[p] = id
                    }
                }
            }
        }
        let start = mesh.indices.len() as u32;
        let first = mesh.vertices.len();
        g.greedy(&mut mesh);
        if i == 7 || i == 9 {
            let sole = mesh.vertices[first..]
                .iter()
                .map(|p| p.pos[2])
                .fold(0., f32::min);
            for p in &mut mesh.vertices[first..] {
                p.pos[2] *= -0.4 / sole;
            }
        }
        mesh.spans.push(start..mesh.indices.len() as u32);
    }
    mesh.compact_vertices();
    mesh
}
