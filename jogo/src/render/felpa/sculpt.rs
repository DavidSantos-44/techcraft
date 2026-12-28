use super::{
    super::carving::{Grid, Mesh},
    N,
};
// Coat zones 1 fur, 2 stripe, 3 pale, 4 points. Fixed details 5..12.
fn field(i: usize, x: i32, y: i32, z: i32, l: usize) -> u8 {
    let (u, v, w) = (x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5);
    let (a, b, c) = (u.abs(), v.abs(), w.abs());
    let rounded = |p: f32, q: f32, r: f32, k: f32| {
        (p + k).max(0.).powi(2) + (q + k).max(0.).powi(2) + (r + k).max(0.).powi(2) <= k * k
    };
    let stripe = |n: i32| if n.rem_euclid(6) < 2 { 2 } else { 1 };
    let paw = |h: f32| {
        if a <= 2.5 && (v - 1.).abs() <= 3. && h.abs() < 1.6 && !(y == 3 && a < 1.) {
            3
        } else {
            0
        }
    };
    match i {
        0 if rounded(a - 6.5, b - 14.8, c - 7., 3.5) => {
            if w < -4. || v > 10. && w < 2. {
                3
            } else if w > -2. {
                stripe(y + ((a + w) * 0.21) as i32)
            } else {
                1
            }
        }
        1 => {
            if l < 2 && y == 7 && a >= 3. && a < 12. && matches!(z, -5 | -3 | -1) {
                return 11;
            }
            if v >= 8. && v < 11. && a < 1.5 && z == -2 {
                return 8;
            }
            if v >= 6. && v < 10. && a < 4. && w >= -5. && w < -1. {
                return 3;
            }
            if v >= 6. && v < 8. && a > 1. && a < 6. && w >= -1. && w < 3. {
                return if a == 2.5 && z == 2 {
                    7
                } else if a == 3.5 {
                    6
                } else {
                    5
                };
            }
            if rounded(a - 8., b - 7., c - 7., 2.4) {
                if w < -3. {
                    3
                } else if w > 3. && a < 4. && a > 2. {
                    2
                } else if v > 4. {
                    4
                } else {
                    1
                }
            } else {
                0
            }
        }
        2 | 3 if w >= -2. && w < 5. && a < 3.2 - 0.47 * w && b < if l == 2 { 1. } else { 2. } => {
            if y == 1 && a < 2. - 0.42 * w && w > 0. {
                8
            } else {
                4
            }
        }
        4 | 5 => {
            if z < -9 {
                paw(w + 10.5)
            } else if z < 4 && a < 2.4 && b < 2.6 {
                if z < -6 {
                    4
                } else {
                    stripe(z)
                }
            } else {
                0
            }
        }
        6 | 7 if rounded(a - 3.3, b - 5.2, (w - 0.6).abs() - 5.6, 2.6) => stripe(z),
        8 | 9 if a < 2. && b < 2. && w <= 1. && w >= -8. => 4,
        10 | 11 if z >= -1 => paw(w),
        12..=15 if a < 2. && c < 2. && v < 1. && v >= -7. => {
            if i == 15 && y < -3 {
                3
            } else {
                stripe(y)
            }
        }
        16 if z >= -1
            && z < 1
            && a < 8.
            && b < 8.
            && a * a + b * b <= 63.
            && a * a + b * b > 28. =>
        {
            9
        }
        16 if a < 1.6 && v < -1. && v > -5. && w > -10. && w < -6. => 10,
        _ => 0,
    }
}
pub(super) fn build(l: usize) -> Mesh {
    let mut mesh = Mesh::default();
    let step = 1 << l;
    for i in 0..N {
        let lo = [-16, -16, -12];
        let hi = [16, 16, 12];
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
                    let id = field(i, x, y, z, l);
                    let id = if l == 0 && (1..=4).contains(&id) {
                        id + 16
                            * ((x * 51 + y * 83 + z * 19 + x * y * 47 + y * z * 13)
                                .unsigned_abs()
                                .wrapping_mul(2654435761)
                                >> 31) as u8
                    } else {
                        id
                    };
                    if id == 0 {
                        continue;
                    }
                    let p = g.index(std::array::from_fn(|k| {
                        (([x, y, z][k] - lo[k]) / step) as usize
                    }));
                    if g.vox[p] == 0 || matches!(id, 6 | 8 | 10 | 11) {
                        g.vox[p] = id
                    }
                }
            }
        }
        let start = mesh.indices.len() as u32;
        g.greedy(&mut mesh);
        mesh.spans.push(start..mesh.indices.len() as u32);
    }
    // Thin each whisker about its own centre line, independent of face orientation.
    if l == 0 {
        for vertex in &mut mesh.vertices {
            if vertex.material == 11 {
                let z = vertex.pos[2] * 32.;
                let centre = if z <= -4. {
                    -4.5
                } else if z <= -2. {
                    -2.5
                } else {
                    -0.5
                };
                vertex.pos[2] = (centre
                    + (z - centre) * 0.30
                    + (centre + 2.5) * (vertex.pos[0].abs() - 0.10) * 1.5)
                    / 32.;
                vertex.pos[1] = 0.239 + (vertex.pos[1] - 0.239) * 0.38;
            }
        }
    }
    mesh.compact_vertices();
    mesh
}
