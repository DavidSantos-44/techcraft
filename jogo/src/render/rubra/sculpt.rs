use super::{
    super::carving::{Grid, Mesh},
    N,
};
fn field(i: usize, x: i32, y: i32, z: i32, l: usize) -> u8 {
    let h = ((x * 743 ^ y * 157 ^ z * 991) as u32).wrapping_mul(2654435761) >> 24;
    let (x, y, z) = (x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5);
    let a = x.abs();
    let gold = if l == 0 {
        [1, 2, 3, 3, 4, 5][h as usize % 6]
    } else {
        3
    };
    let white = if l == 0 && h < 74 { 7 } else { 8 };
    let sock = if l == 0 && h < 110 { 11 } else { 10 };
    match i {
        0 => {
            if a < 4. && y > 7. && y < 16. && z < 0. && z > -13. + a {
                return white;
            }
            if y.abs() > 18. || a > 8. || z.abs() > 8. || a + z.abs() > 13. || a + y.abs() > 24. {
                return 0;
            }
            if z < -3. + (h % 3) as f32 || y > 12. {
                white
            } else {
                gold
            }
        }
        1 | 12 => {
            if a > 9. || z.abs() > 8. || y.abs() > 8. || a + z.abs() > 14. || a + y.abs() > 15. {
                return 0;
            }
            if a >= 4. && a < 8. && y > 5. {
                if i == 12 && z == 0.5 {
                    return 12;
                }
                if i == 1 && z >= -1. && z < 3. {
                    return if z > 1. && a < 6. { 13 } else { 12 };
                }
            }
            if z < -5. + a * 0.36 {
                white
            } else {
                gold
            }
        }
        2 => {
            if y < -1. || y > 12. || a > 5. - 0.24 * y || z.abs() > 4. - 0.14 * y {
                return 0;
            }
            if y > 9. && z > -1. {
                14
            } else if z < 0. {
                white
            } else {
                gold
            }
        }
        3 | 4 => {
            if z < -1. || z > 13. || a > 4.3 - 0.23 * z || y.abs() > 2.6 - 0.07 * z {
                return 0;
            }
            if z > 8. || y < -1. && z > 5. {
                sock
            } else if y > 0. && a < 2.6 - 0.13 * z {
                23
            } else {
                gold
            }
        }
        5..=8 => {
            if z < -18. || z > 4. {
                return 0;
            }
            if z < -14. && a < 3. && y >= -2. && y < 5. && !(y > 3. && a < 1.) {
                return sock;
            }
            let r = if i >= 7 && z > -9. { 4.8 } else { 2.6 };
            if a > r || y.abs() > r + 0.5 {
                return 0;
            }
            if z < -11. {
                sock
            } else {
                gold
            }
        }
        9 | 10 => {
            if l == 2 && i == 10 {
                return 0;
            }
            let end = if l == 2 {
                38.
            } else if i == 9 {
                21.
            } else {
                20.
            };
            if y > 3. || y < -end {
                return 0;
            }
            let r = if l == 2 {
                7.
            } else if i == 9 {
                (5.5 - y * 0.38).min(9.5)
            } else {
                (9.5 + (y + 10.).min(0.) * 0.54).max(3.)
            };
            if x * x + z * z > r * r + if l == 0 { (h % 9) as f32 } else { 0. } {
                return 0;
            }
            if (i == 10 && y < -3. + (h % 7) as f32) || (l == 2 && y < -18.) {
                white
            } else {
                gold
            }
        }
        11 => {
            if z > -1. && z < 3. && a < 4. && y.abs() < 2. {
                17
            } else if (a - 1.6).powi(2) + y * y + (z + 2.).powi(2) < 8.
                || x * x + y * y + (z + 5.).powi(2) < 5.
            {
                if h < 100 {
                    16
                } else {
                    15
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
        let lo = [-16, -44, -20];
        let hi = [16, 20, 16];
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
                    if g.vox[p] == 0 || (matches!(id, 12 | 13 | 14)) {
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
