use super::{
    super::carving::{Grid, Mesh},
    N,
};
// Local coordinates in 32nds of a block. Only the material changes with LOD.
fn field(i: usize, x: i32, y: i32, z: i32, l: usize) -> u8 {
    let (u, v, w) = (x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5);
    let a = u.abs();
    let oval = |cx: f32, cy: f32, cz: f32, r: f32, s: f32, h: f32| {
        ((u - cx) / r).powi(2) + ((v - cy) / s).powi(2) + ((w - cz) / h).powi(2)
    };
    let grain = (x * 37 + y * 73 + z * 31 + x * y * 5 + y * z * 7).rem_euclid(23);
    match i {
        0 => {
            let edge = 10. + 3. * (v * 0.48 + u * 0.13).sin() + 2. * (u * 0.64).cos()
                - if (y + 2 * x.signum()).rem_euclid(17) < 3 {
                    4.
                } else {
                    0.
                };
            let moss = w > edge;
            let bump = if moss && l == 0 {
                grain as f32 * 0.006
            } else {
                0.
            };
            if (a / 21.5).powi(4) + (v / 33.5).powi(4) + (w / 20.).powi(4) < 1. + bump {
                return if moss {
                    match grain {
                        0..=3 => 6,
                        4..=6 => 7,
                        _ => 5,
                    }
                } else if w < -11. {
                    4
                } else {
                    1
                };
            }
        }
        1 => {
            if oval(0., -7., 0., 3., 5., 4.) < 1. {
                return 5;
            } else if a < 2. && v < 0. && v > -8. && w.abs() < 2. {
                return 1;
            }
        }
        2 => {
            let hole = (a - 5.3).abs() < 2.6 && (w + 6.).abs() < 2.6;
            if a < 10.
                && v > 10.
                && v < 23.
                && w > -11.
                && w < 2.
                && (a - 8.).max(0.) + (w + 9.).min(0.).abs() < 3.
            {
                return if hole && v > 19. {
                    if v < 22. {
                        11
                    } else {
                        0
                    }
                } else if w > 0. || v > 22. {
                    9
                } else {
                    8
                };
            }
            if (a / 14.).powi(4) + ((v - 4.) / 12.).powi(4) + (w / 13.).powi(4) < 1. {
                return if l < 2 && a > 9. && v > 10. && v < 14. && w > 0. && w < 3. {
                    11
                } else if w > 10. {
                    2
                } else {
                    1
                };
            }
        }
        3 => {
            if a < 9. && v > 0. && v < 22. && w.abs() < 2. {
                return if v > 12. { 9 } else { 3 };
            }
        }
        4 | 5 => {
            if (a - 3.5).abs() < 1. && w.abs() < 4. || a < 4. && (w.abs() - 3.5).abs() < 1. {
                if v.abs() < 1.1 {
                    return 8;
                }
            }
        }
        6 | 7 => {
            if oval(if i == 6 { -4. } else { 4. }, 0., -6., 4., 6., 10.) < 1. {
                return if w < -11. { 7 } else { 5 };
            }
        }
        _ => match (i - 8) % 3 {
            0 => {
                if (a / 5.8).powi(4) + (v / 6.).powi(4) + ((w + 4.) / 9.).powi(4) < 1. {
                    return 1;
                }
            }
            1 => {
                if a < 4. && v.abs() < 4. && w <= 2. && w > -11. {
                    return 3;
                }
            }
            _ => {
                if w >= -4. && w < 2. && a < 5. && v >= -4. && v < 7. {
                    return if l < 2 && v >= 5. && w < -1. && x.rem_euclid(3) != 0 {
                        11
                    } else {
                        10
                    };
                }
            }
        },
    }
    0
}
pub(super) fn build(l: usize) -> Mesh {
    let mut mesh = Mesh::default();
    let step = 1 << l;
    for i in 0..N {
        let r = match i {
            0 => [24, 36, 24],
            2 => [16, 28, 16],
            3 => [12, 28, 8],
            _ => [12, 12, 16],
        };
        let lo = r.map(|x| -x);
        let hi = r;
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
                    let id = if l == 0 && (1..=14).contains(&id) {
                        let grain = (x * 51 + y * 83 + z * 19 + x * y * 47 + y * z * 13)
                            .unsigned_abs()
                            .wrapping_mul(2654435761)
                            .wrapping_add(179012215);
                        // Density of coat shading per surface, tuned to the export budget.
                        let threshold = (if i == 0 { 5873u32 } else { 5876u32 }) * 429496;
                        if grain > threshold {
                            id + 16 * (1 + (grain % 6) as u8)
                        } else {
                            id
                        }
                    } else {
                        id
                    };
                    if id == 0 {
                        continue;
                    }
                    let p = g.index(std::array::from_fn(|k| {
                        (([x, y, z][k] - lo[k]) / step) as usize
                    }));
                    if g.vox[p] == 0 || matches!(id, 10 | 11) {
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
