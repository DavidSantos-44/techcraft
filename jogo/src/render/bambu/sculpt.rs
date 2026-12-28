use super::{
    super::carving::{Grid, Mesh},
    N,
};
// Samples at voxel centres. White and black are recoloured at draw time.
fn field(i: usize, x: i32, y: i32, z: i32, l: usize) -> u8 {
    let (u, v, w) = (x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5);
    let (a, b, c) = (u.abs(), v.abs(), w.abs());
    let round = |x: f32, y: f32, z: f32, r: f32| {
        (x + r).max(0.).powi(2) + (y + r).max(0.).powi(2) + (z + r).max(0.).powi(2) <= r * r
    };
    match i {
        0 if round(a - 12.9, b - 17.8, c - 12.7, 10.) => {
            let border = 4.4 + (u * 0.54 + w * 0.8).sin() * 0.75 + 0.14 * w;
            if v > border && v < 13. && w > -7. {
                2
            } else {
                1
            }
        }
        1 => {
            if a < 2.1 && v >= 8. && v <= 11. && w >= -3. && w < 0. {
                return 3;
            }
            if a < 4. && v >= 7. && v <= 10. && w >= -5. && w < -1. {
                return 1;
            }
            if !round(a - 10.6, b - 9., c - 8.9, 5.2) {
                return 0;
            }
            if v > 5. {
                let p = a - 5.;
                let q = w - 1.7;
                if l < 2 && p.abs() < 1.6 && q.abs() < 1.6 {
                    return if a == 4.5 && z == 2 { 4 } else { 3 };
                }
                if if l == 2 {
                    p.abs() < 3. && q.abs() < 3.
                } else {
                    ((p + q * 0.32) / 3.1).powi(2) + (q / 3.6).powi(2) < 1.
                } {
                    return 2;
                }
            }
            1
        }
        2 if round(a - 4.8, (v - 5.).abs() - 4.7, c - 1.85, 1.6) => 1,
        3 | 4 if a * a + c * c < 17. && b < 2.6 => {
            if v > 1. && a * a + c * c < 6. {
                5
            } else {
                2
            }
        }
        5..=8 => {
            let arm = i <= 6;
            let low = if arm { -20. } else { -19. };
            let h = if arm { 4.85 } else { 5.65 };
            if w >= low && w < low + 3. && v > 5. && v < 7. && a < h - 0.6 && x.rem_euclid(3) != 0 {
                return 5;
            }
            if round(
                a - h,
                (v - 1.6).abs() - 5.,
                (w - low - 3.2).abs() - 3.2,
                1.7,
            ) || round(
                a - h,
                b - h,
                (w + 6.).abs() - if arm { 12. } else { 13. },
                h - 0.3,
            ) {
                2
            } else {
                0
            }
        }
        9 if a * a + b * b + c * c < 15. => 1,
        10 | 11 if l < 2 && a < 3.2 && b < 1.2 && c < 1. => 2,
        12 | 13 if a < 2. && b < 1. && c < 1. => 1,
        14 if round(a - 2.2, (v - 1.5).abs() - 2.9, c - 1.2, 1.) => 6,
        15 if a < 3. && (v - 1.5).abs() < 1.1 && (z == 0 || z == -1 || z == -2 && a > 1.) => 4,
        16 | 17 if l < 2 && a < 1. && b < 1. && w < 0. && w > -3. => 9,
        18 if a < 1. && b < 1. && w > -3. && w < 16. => {
            if z.rem_euclid(5) == 1 {
                8
            } else {
                7
            }
        }
        18 if y == 0 && z >= 10 && z < 15 && (a - (w - 10.)).abs() < 1.5 => 7,
        _ => 0,
    }
}
pub(super) fn build(l: usize) -> Mesh {
    let mut mesh = Mesh::default();
    let step = 1 << l;
    for i in 0..N {
        let lo = match i {
            0 => [-16, -20, -16],
            1 => [-12, -12, -12],
            5..=8 => [-8, -8, -20],
            18 => [-8, -4, -4],
            _ => [-8, -8, -8],
        };
        let hi = match i {
            0 => [16, 20, 16],
            1 => [12, 12, 12],
            5..=8 => [8, 8, 8],
            18 => [8, 4, 16],
            _ => [8, 12, 8],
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
                    let id = field(i, x, y, z, l);
                    // Stable flecks on the small layers keep their individual colour runs.
                    let id = if i >= 10 && l == 0 && id != 0 {
                        let seed = [6, 6, 6, 6, 13, 19, 5, 5, 15][i - 10];
                        let hash = ((x * 51 + y * 83 + z * 19) as u32)
                            .wrapping_add(seed)
                            .wrapping_mul(2654435761)
                            .rotate_left(12);
                        let bright = if i == 18 {
                            hash > 0xbfffffff
                        } else {
                            hash.wrapping_mul(2246822519) > 0xabffffff
                        };
                        id + 16 * bright as u8
                    } else {
                        id
                    };
                    let id = if i < 10 && l == 0 && (1..=2).contains(&id) {
                        id + 16
                            * (((x * 51 + y * 83 + z * 19 + x * y * 47 + y * z * 13)
                                .unsigned_abs()
                                .wrapping_mul(2654435761)
                                .wrapping_add(179012215)
                                > 2637326294) as u8
                                + 2 * ((x * 23 + y * 3 + z * 73)
                                    .unsigned_abs()
                                    .wrapping_mul(2246822519)
                                    > 2637326294) as u8)
                    } else {
                        id
                    };
                    if id == 0 {
                        continue;
                    }
                    let p = g.index(std::array::from_fn(|k| {
                        (([x, y, z][k] - lo[k]) / step) as usize
                    }));
                    if g.vox[p] == 0 || matches!(id, 3 | 4 | 6) {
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
