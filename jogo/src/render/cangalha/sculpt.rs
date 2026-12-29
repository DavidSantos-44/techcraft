use super::{
    super::carving::{Grid, Mesh},
    N,
};
// Centre of each cell in the local 32 samples/block coordinate system.
fn field(i: usize, x: i32, y: i32, z: i32, l: usize) -> u8 {
    let (u, v, w) = (x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5);
    let (a, b, c) = (u.abs(), v.abs(), w.abs());
    let seed = (x * 149 + y * 241 + z * 83 + x * y * 29 + y * z * 37)
        .unsigned_abs()
        .wrapping_mul(2654435761);
    let hair = if l == 0 {
        match seed >> 28 {
            0..=1 => 1,
            2..=6 => 2,
            7..=13 => 3,
            _ => 4,
        }
    } else {
        2
    };
    let round = |p: f32, q: f32, r: f32, k: f32| {
        (p + k).max(0.).powi(2) + (q + k).max(0.).powi(2) + (r + k).max(0.).powi(2) <= k * k
    };
    if l == 2 {
        match i {
            0 => {
                return if a < 10. && b < 17. && c < 10. {
                    if w < -6. {
                        5
                    } else {
                        2
                    }
                } else {
                    0
                }
            }
            1 if a < 2. && w >= 0. && w < 16. && (v - w * 0.74 + 6.).abs() < 2. => return 6,
            5..=8 => {
                return if a < 3. && b < 3. && w < 4. {
                    if z < -16 {
                        7
                    } else {
                        2
                    }
                } else {
                    0
                }
            }
            12 => {
                return if (v - 4.).abs() < 1. && a < 11. && c < 11. && (a >= 9. || c >= 9.) {
                    9
                } else {
                    0
                }
            }
            _ => {}
        }
    }
    match i {
        0 if round(a - 9.6, (v + 0.6).abs() - 17.5, c - 10., 4.2) => {
            if w < -6. + (seed % 3) as f32 * 0.4 || v > 14. && w < 1. && a < 6. {
                5
            } else if a < 1. && w > 8. {
                1
            } else {
                hair
            }
        }
        1 => {
            // A sloped column with both ends buried in their neighbouring parts.
            let h = (w / 13.44).clamp(0., 1.);
            let d = v - 9.92 * h;
            if a < 1.8
                && d < -4.
                && d > -9.
                    + if l == 0 {
                        (z.rem_euclid(3) as f32) * 0.65
                    } else {
                        0.
                    }
                && w >= 0.
                && w < 16.
            {
                6
            } else if w >= -3. && w < 16. && round(a - 6. + 1.5 * h, d.abs() - 6.8 + h, c - 18., 3.)
            {
                hair
            } else {
                0
            }
        }
        2 => {
            if a < 6. && a > 4. && v >= 0. && v < 4. && w >= 0. && w < 3. {
                return if y == 0 || z == 2 && y == 1 { 11 } else { 10 };
            }
            if a < 2. && b < 3. && w > 4. && w < 8. {
                return 6;
            }
            if round(a - 4., (v - 9.).abs() - 5., (w + 2.4).abs() - 4.2, 1.6) {
                if z == -4 && y >= 7 {
                    10
                } else if z < -4 && y >= 6 {
                    15
                } else if y >= 12 && (x == 2 || x == -3) && z >= -2 && z < 0 {
                    10
                } else {
                    5
                }
            } else if round(a - 5., (v - 1.).abs() - 7., c - 5., 2.) {
                hair
            } else {
                0
            }
        }
        3 | 4 if w >= 0. && w <= 19. && a < if z > 16 { 1. } else { 2. } && b < 2. => {
            if z >= 16 {
                7
            } else if v > 0. && a < 1. && z >= 2 {
                8
            } else {
                hair
            }
        }
        5..=8 if w >= -20. && w <= 5. => {
            if z < -16 && a < 3. && (v - 0.5).abs() < 3.5 {
                7
            } else if z >= -16
                && a < if z < -6 { 3. } else { 3.7 }
                && b < if z < -6 { 3. } else { 4. }
            {
                if z < -12 {
                    5
                } else {
                    hair
                }
            } else {
                0
            }
        }
        9 if w <= 1. && w >= -19. => {
            let d = (v + 1. + (-w * 0.42).min(5.)).abs();
            if w < -10. && a < 2. && d < 2. {
                6
            } else if a < 1. && d < 1.5 {
                1
            } else {
                0
            }
        }
        10 | 11 => {
            if l < 2 && a > 3. && a < 5. && b < 2. && w >= -3. && w < 0. {
                14
            } else if a < 4. && b < 9. && w >= -6. && w < 7. {
                if l == 2 {
                    12
                } else if b < 1.5 || z == 1 || b > 8. || z == -6 {
                    9
                } else if w > 1. {
                    13
                } else {
                    12
                }
            } else {
                0
            }
        }
        12 => {
            let belt = (v - 4.).abs() < 1.5 && a < 11. && c < 11. && (a >= 9. || c >= 9.);
            let strap =
                v > 4. && v < 18. && (w - 5. + (v - 4.) * 0.7).abs() < 1.6 && a >= 8. && a < 11.;
            if l < 2 && a >= 10. && a < 12. && (v - 5.).abs() < 2. && c < 2. {
                14
            } else if belt || strap || v >= 17. && v < 19. && (w + 4.).abs() < 1.5 && a < 10. {
                9
            } else {
                0
            }
        }
        13 => {
            if a < 7. && b < 9. && w >= 0. && w < if y >= 6 || y <= -7 { 5. } else { 2. } {
                12
            } else if a >= 6. && a < 11. && b < 6. && w >= -7. && w < 2. {
                9
            } else if l < 2 && a >= 10. && a < 12. && b < 3. && w >= -13. && w < -4. {
                if b > 2. || w < -12. {
                    if w < -9. {
                        14
                    } else {
                        12
                    }
                } else {
                    0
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
        let lo = [-16, -20, -20];
        let hi = [16, 20, 20];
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
    mesh.compact_vertices();
    mesh
}
