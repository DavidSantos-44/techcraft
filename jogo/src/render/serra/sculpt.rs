use super::{
    super::carving::{Grid, Mesh},
    N,
};
// Half-cell samples relative to the attachment, right / forward / up.
fn field(i: usize, x: i32, y: i32, z: i32, l: usize) -> u8 {
    let hash = (x * 313 + y * 139 + z * 73 + x * y * 17 + z * y * 41).unsigned_abs();
    let (u, v, w) = (x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5);
    let (a, b, c) = (u.abs(), v.abs(), w.abs());
    let wool = if l > 0 {
        2
    } else {
        match hash.wrapping_mul(2654435761) >> 28 {
            0..=3 => 1,
            4..=6 => 3,
            _ => 2,
        }
    };
    let curl = |f: f32| (f.rem_euclid(5.) - 2.5).powi(2);
    let tuft = if l == 2 {
        0.
    } else {
        (1.9 - 0.15 * (curl(u) + curl(v) + curl(w))).max(0.)
    };
    let rounded = |r: f32, s: f32, t: f32, k: f32| {
        (r + k).max(0.).powi(2) + (s + k).max(0.).powi(2) + (t + k).max(0.).powi(2) <= k * k
    };
    if l == 2 {
        // Merge details smaller than the distant cell before aggregation.
        match i {
            0 => return if a < 10. && b < 16. && c < 10. { 2 } else { 0 },
            1 => {
                return if a < 4. && b < 4. && w >= 0. && w < 24. {
                    2
                } else {
                    0
                }
            }
            5..=8 => {
                return if a < 3. && b < 3. && w >= -23. && w < 0. {
                    if z < -20 {
                        6
                    } else {
                        2
                    }
                } else {
                    0
                }
            }
            12 | 13 => return if a < 4. && b < 8. && c < 6. { 12 } else { 0 },
            _ => {}
        }
    }
    match i {
        0 if rounded(
            a - 9.5 - tuft,
            (v + 1.).abs() - 16. - tuft,
            c - 9.5 - tuft,
            3.5,
        ) && a <= 10.5
            && c <= 10.5 =>
        {
            wool
        }
        0 if l < 2
            && a < 12.
            && b < 18.
            && c < 12.
            && b > 12.
            && rounded(a - 10. - tuft, b - 16. - tuft, c - 10. - tuft, 4.) =>
        {
            wool
        }
        1 if w >= -2.
            && w < 24.
            && rounded(
                a - 4.9 - tuft * 0.55,
                (v - 0.3).abs() - 5.3 - tuft * 0.55,
                c - 25.,
                2.8,
            ) =>
        {
            wool
        }
        2 => {
            if a < 6. && v >= 0. && v < 3. && w >= 0. && w < 3. && a > 4. {
                return if z == 2 && y == 2 { 11 } else { 10 };
            }
            if v > 3. && v < 12. && a < 4. && w >= -4. && w < 1. {
                return if y == 11 && ((x == 1 || x == -2) && z >= -1 || z == -3 && a < 2.) {
                    10
                } else {
                    4
                };
            }
            if rounded(a - 5., b - 5.5, c - 5., 2.) {
                wool
            } else {
                0
            }
        }
        3 | 4 if w >= 0. && w < 8. && a < if z == 7 { 1. } else { 2. } && b < 2. => {
            if y == 1 && a < 1. && z > 0 && z < 7 {
                5
            } else {
                wool
            }
        }
        5..=8 if w >= -23. && w < 4. => {
            if z < -20 {
                if a < 3. && (v - 1.).abs() < 4. && !(x == 0 && y >= 1) {
                    6
                } else {
                    0
                }
            } else if a < if z < -10 { 2.8 } else { 3.4 + tuft * 0.5 }
                && b < if z < -10 { 3. } else { 3.6 + tuft * 0.5 }
            {
                wool
            } else {
                0
            }
        }
        9 if (u / 3.).powi(2) + ((v + 3.) / 3.5).powi(2) + ((w + 2.) / 5.).powi(2)
            < 1. + tuft * 0.2 =>
        {
            wool
        }
        10 => {
            let h = (v + 2.).abs();
            if h > 11. || a > 13. || w > 13. {
                return 0;
            }
            if w < -6. {
                return if a > 11. && w >= -10. && (l == 2 || y.rem_euclid(3) != 0) {
                    if y % 2 == 0 {
                        7
                    } else {
                        8
                    }
                } else {
                    0
                };
            }
            if w < 11. && a < 11. {
                return 0;
            }
            let r = h * 0.78 + (w - 2.).abs();
            if h > 10. || w < -5. {
                7
            } else if h > 9. || w < -4. {
                8
            } else if h > 8. || w < -3. {
                9
            } else if l == 2 {
                if r < 4. {
                    8
                } else {
                    7
                }
            } else if r < 1.5 {
                8
            } else if r < 3. {
                11
            } else if r < 4.5 {
                9
            } else if r < 6. {
                8
            } else {
                7
            }
        }
        11 if (w >= 13. && w < 15. && a < 7. && (v - 11.).abs() < 7.) => 9,
        11 if (a >= 6. && a < 7. && w > 0. && w <= 13. && (v - 11.).abs() < 6.)
            || (v >= 17. && v < 19. && a < 2. && w >= 0. && w < 14.) =>
        {
            if z % 9 == 0 {
                8
            } else {
                5
            }
        }
        12 | 13 if a < 4. && b < 8. && c < 6. => {
            if a > 3. && b < 1.5 && c < 2. {
                13
            } else if c > 5. || b > 7. || z == 1 {
                5
            } else if z % 3 == 0 {
                14
            } else {
                12
            }
        }
        14 if w <= 1. && w > -6. && a < 2. - w * 0.3 && b < 2. - w * 0.3 => {
            if z == -5 {
                14
            } else {
                8
            }
        }
        15 if a * a + b * b + c * c < 5. => 15,
        _ => 0,
    }
}
pub(super) fn build(l: usize) -> Mesh {
    let mut mesh = Mesh::default();
    let step = 1 << l;
    for i in 0..N {
        let lo = [-16, -24, -24];
        let hi = [16, 24, 28];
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
                    if g.vox[p] == 0 || matches!(id, 10 | 11 | 12) {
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
