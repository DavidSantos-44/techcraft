//! Integer coordinates in the local 1/32 grid. Indices refer to atlas swatches.
use super::super::carving::{Grid, Mesh};
use super::N;
fn noise(x: i32, y: i32, z: i32) -> i32 {
    let n = ((x * 1349 + y * 7853 + z * 11239) as u32).wrapping_mul(2654435761);
    ((n ^ (n >> 15)) % 100) as i32
}
fn field(i: usize, x: i32, y: i32, z: i32) -> u8 {
    let a = if x < 0 { -1 - x } else { x };
    let b = if y < 0 { -1 - y } else { y };
    match i {
        0 => {
            let d = (a - 3).max(0).pow(2) + (b - 6).max(0).pow(2) + (z.abs() - 3).max(0).pow(2);
            let neck = (5..=12).contains(&y) && a < 4 && (1..=8).contains(&z);
            if d <= 17 || neck {
                return if (z + (x + y).rem_euclid(5) / 3).rem_euclid(4) == 0 {
                    95
                } else {
                    119
                };
            }
        }
        1 => {
            if a < 5 && (-5..=4).contains(&y) && (-6..=5).contains(&z) {
                if a == 4 && (1..=4).contains(&y) && (-1..=2).contains(&z) {
                    return if y == 3 && z == 2 { 131 } else { 1 };
                }
                return 119;
            }
        }
        2 => {
            if a < 4 && (-1..5).contains(&y) && (-2..2).contains(&z) {
                if z == 1 && a == 2 && y == 2 {
                    return 40;
                }
                return if z < -1 {
                    74
                } else if y == 4 {
                    122
                } else {
                    111
                };
            }
        }
        3 => {
            // Five separate peaks above one continuous base.
            if a <= 1 && (-5..=5).contains(&y) {
                let height = match y.abs() {
                    0 => 5,
                    1 | 3 => 2,
                    2 => 4,
                    4 => 3,
                    _ => 1,
                };
                if z >= 0 && z < height {
                    return if z <= 1 { 73 } else { 112 };
                }
            }
        }
        4 => {
            if a <= 2 && (0..=2).contains(&y) && (-3..=3).contains(&z) && !(a == 0 && z < -1) {
                return if z <= -2 { 59 } else { 96 };
            }
        }
        5 | 6 => {
            let u = if i == 5 { -1 - x } else { x };
            if (-9..=0).contains(&z) {
                let row = (-z) / 3;
                let end = -10 - row * 2 + (z + 1).rem_euclid(3);
                let width = if z.rem_euclid(3) == 0 { 2 } else { 1 };
                if (-1..=width).contains(&u) && y >= end && y <= 2 - row {
                    return if z.rem_euclid(3) == 1 || y == end {
                        95
                    } else {
                        119
                    };
                }
            }
        }
        7 => {
            // A central plume and two pairs of shorter lateral feathers.
            for k in -2i32..=2 {
                let length = 11 - 2 * k.abs();
                if z < -1 || z > length {
                    continue;
                }
                let dx = x - k * (2 + z.max(0) / 4);
                let dy = y + z * 3 / 4 - k.abs();
                if dx.abs() <= 1 && dy.abs() <= 1 && !(z == length && dx != 0) {
                    return if dy == 1 || z == length { 95 } else { 119 };
                }
            }
        }
        8 | 9 => {
            if a == 0 && b == 0 && (-9..=0).contains(&z) {
                return 90;
            }
            if z == -10 || z == -9 {
                let finger = if y < 0 {
                    x == 0 && y >= -3
                } else if y < 6 {
                    x == 0
                        || x.abs() == (y + 1) / 2 && y <= 4
                        || (1..=2).contains(&x.abs()) && y == 3
                } else {
                    false
                };
                if finger {
                    return if y == 5 || y == -3 || y == 4 && x != 0 {
                        52
                    } else {
                        97
                    };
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
            0 | 5 | 6 | 7 => ([-12, -16, -12], [12, 16, 12]),
            _ => ([-8, -8, -12], [8, 8, 8]),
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
                    let h = noise(x + 47, y, z);
                    if l == 0 && h < 46 {
                        id = match id {
                            119 => {
                                if h < 18 {
                                    125
                                } else {
                                    108
                                }
                            }
                            95 => 85,
                            112 => 106,
                            73 => 67,
                            96 => 82,
                            111 => 120,
                            90 => 81,
                            97 => 72,
                            _ => id,
                        }
                    }
                    if g.vox[p] == 0 || id == 1 {
                        g.vox[p] = id
                    }
                }
            }
        }
        let start = mesh.indices.len() as u32;
        let first = mesh.vertices.len();
        g.greedy(&mut mesh);
        if i >= 8 {
            let sole = mesh.vertices[first..]
                .iter()
                .map(|v| v.pos[2])
                .fold(0., f32::min);
            for v in &mut mesh.vertices[first..] {
                v.pos[2] *= -0.3 / sole;
            }
        }
        mesh.spans.push(start..mesh.indices.len() as u32);
    }
    mesh.compact_vertices();
    mesh
}
