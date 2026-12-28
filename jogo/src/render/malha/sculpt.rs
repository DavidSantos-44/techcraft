//! Local samples in 1/32 blocks. Indices refer to the supplied 15x15 palette.
use super::super::carving::{Grid, Mesh};
use super::N;
fn noise(x: i32, y: i32, z: i32) -> i32 {
    let n = ((x * 1349 + y * 7853 + z * 11239) as u32).wrapping_mul(2654435761);
    ((n ^ (n >> 15)) % 100) as i32
}
fn mushroom(x: i32, y: i32, z: i32, r: i32, h: i32) -> u8 {
    if z < 0 || z > h + 3 {
        return 0;
    }
    let a = x.abs().max(y.abs());
    if z < h {
        return if a <= r / 3 { 206 } else { 0 };
    }
    let d = z - h;
    if a > r - (d - 1).max(0) || x.abs() + y.abs() > 2 * r - 2 {
        return 0;
    }
    if d == 0 {
        return 168;
    }
    if ((x + 3).rem_euclid(5) < 2 && (y + 1).rem_euclid(5) < 2)
        || ((x + 2 * y).rem_euclid(9) == 0 && d == 2)
    {
        216
    } else {
        154
    }
}
fn field(i: usize, x: i32, y: i32, z: i32) -> u8 {
    let a = if x < 0 { -1 - x } else { x };
    let b = if y < 0 { -1 - y } else { y };
    let h = noise(x, y, z);
    match i {
        0 => {
            let edge = (a - 7).max(0).pow(2) + (b - 15).max(0).pow(2) + (z.abs() - 7).max(0).pow(2);
            if edge <= 15
                || (a <= 6 && b < 13 && (-12..-9).contains(&z))
                || (a < 5 && (15..=20).contains(&y) && (-13..4).contains(&z))
            {
                let f = (y as f32 * 0.21 + x as f32 * 0.16).sin()
                    + (z as f32 * 0.25 - y as f32 * 0.12).cos()
                    + 0.34 * (h as f32 / 100. - 0.5);
                return if f > 0.28 {
                    38
                } else if f > 0.1 {
                    68
                } else {
                    202
                };
            }
        }
        1 => {
            if a < 8 && (-6..10).contains(&y) && (-8..8).contains(&z) {
                if y == 9 && a >= 4 && matches!(z, 0..=2) {
                    return if a >= 5 { 1 } else { 216 };
                }
                if y == 9 && a >= 4 && z == 3 {
                    return 24;
                }
                return if a <= 1 + (z < 0) as i32 && (y > 3 || z == 7) {
                    202
                } else {
                    38
                };
            }
        }
        2 => {
            if a < 6 && (-1..7).contains(&y) && (-3..4).contains(&z) {
                if (2..=4).contains(&a) && (-1..=1).contains(&z) && y >= 4 {
                    return if y == 6 { 0 } else { 42 };
                }
                if z == -3 && y == 6 && a < 5 {
                    return 26;
                }
                return 190;
            }
        }
        3 | 4 => {
            let u = if i == 3 { -x - 1 } else { x };
            if (-4..5).contains(&u) && (-1..=1).contains(&y) && (-2..=1).contains(&z) {
                return if y == 1 && u.abs() < 3 && (-1..=0).contains(&z) {
                    170
                } else {
                    38
                };
            }
        }
        5 | 6 => {
            let u = if i == 5 { -x - 1 } else { x };
            if (-1..7).contains(&z)
                && (u - z / 3).abs() <= if z < 3 { 1 } else { 0 }
                && b <= if z < 5 { 1 } else { 0 }
            {
                return if z > 4 { 212 } else { 144 };
            }
        }
        7 => {
            if a < 5 && b < 6 && (-4..=2).contains(&z) && a + b < 9 {
                return 196;
            }
            if (2..=3).contains(&a) && (2..=3).contains(&b) && (-8..-3).contains(&z) {
                return 160;
            }
        }
        8 => {
            let dy = y + 2 + (-z).max(0) / 7;
            if (-25..=0).contains(&z) && a <= 1 && dy.abs() <= 1 {
                return if z < -18 { 18 } else { 38 };
            }
            if (-26..=-19).contains(&z) && a <= 2 && dy.abs() <= 2 {
                return 18;
            }
        }
        9..=12 => {
            if a <= 3 && b <= 3 && (-11..12).contains(&z) {
                if z <= -8 {
                    return if y >= 2 && x == 0 {
                        0
                    } else if y >= 0 && a == 0 {
                        8
                    } else {
                        24
                    };
                }
                return if z > (i as i32 * 3 % 9) - 1 + (x + y) / 4 {
                    38
                } else {
                    202
                };
            }
        }
        13 => {
            for (dx, dy, r, height) in [
                (0, -5, 7, 7),
                (-6, -14, 4, 4),
                (6, -14, 4, 5),
                (-5, 7, 4, 5),
                (5, 10, 4, 3),
            ] {
                let id = mushroom(x - dx, y - dy, z - 11, r, height);
                if id != 0 {
                    return id;
                }
            }
        }
        14 => return mushroom(x, y, z, 4, 4),
        15 => {
            if a <= 4 && (-1..6).contains(&y) && (-5..-3).contains(&z) {
                return 178;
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
            0 | 13 => ([-12, -20, -16], [12, 24, 24]),
            1 => ([-8, -8, -8], [8, 12, 8]),
            8 => ([-4, -12, -28], [4, 4, 4]),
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
                    if l == 0 {
                        let h = noise(x + 47, y, z);
                        if h < 49 {
                            id = match id {
                                38 => {
                                    if h < 15 {
                                        24
                                    } else {
                                        52
                                    }
                                }
                                202 => {
                                    if h < 14 {
                                        164
                                    } else {
                                        194
                                    }
                                }
                                154 => {
                                    if h < 22 {
                                        112
                                    } else {
                                        130
                                    }
                                }
                                196 => 184,
                                190 => {
                                    if h < 20 {
                                        162
                                    } else {
                                        174
                                    }
                                }
                                144 => 116,
                                18 => 12,
                                24 => 16,
                                206 => 198,
                                _ => id,
                            }
                        }
                    }
                    // Union of occupied samples with preference for eyes, nostrils and spots.
                    if g.vox[p] == 0 || matches!(id, 1 | 42 | 216) && g.vox[p] != 1 {
                        g.vox[p] = id
                    }
                }
            }
        }
        let start = mesh.indices.len() as u32;
        let first = mesh.vertices.len();
        g.greedy(&mut mesh);
        if (9..=12).contains(&i) {
            for v in &mut mesh.vertices[first..] {
                if v.pos[2] < 0. {
                    v.pos[2] *= 0.34 * 32. / (if l == 0 { 11. } else { 12. });
                }
            }
        }
        mesh.spans.push(start..mesh.indices.len() as u32);
    }
    mesh.compact_vertices();
    mesh
}
