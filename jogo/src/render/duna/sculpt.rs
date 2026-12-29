use super::{
    super::carving::{Grid, Mesh},
    N,
};
fn field(i: usize, x: i32, y: i32, z: i32, l: usize) -> u8 {
    let (u, v, w) = (x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5);
    let (a, b, c) = (u.abs(), v.abs(), w.abs());
    let round = |x: f32, y: f32, z: f32, r: f32| {
        (x + r).max(0.).powi(2) + (y + r).max(0.).powi(2) + (z + r).max(0.).powi(2) <= r * r
    };
    let oval = |x: f32, y: f32, z: f32| x * x + y * y + z * z <= 1.;
    match i {
        0 => {
            if oval(u / 9., (b - 11.) / 10., (w - 8.) / 10.) {
                return if w > 16. { 3 } else { 1 };
            }
            if round(a - 12., b - 26., (w + 1.).abs() - 12., 8.) {
                return if w < -9. { 2 } else { 1 };
            }
        }
        1 | 2 => {
            let (h, d, r) = if i == 1 {
                (13.44, 9.6, 5.5)
            } else {
                (12.8, 0.96, 4.5)
            };
            let t = ((w * h + v * d) / (h * h + d * d)).clamp(0., 1.);
            if oval(u / r, (v - t * d) / r, (w - t * h) / r) {
                return if v - t * d > 3. { 2 } else { 1 };
            }
        }
        3 => {
            if a < 6. && v >= 0. && v < 3. && w > 0. && w < 3. {
                return if y == 2 && z == 2 { 10 } else { 11 };
            }
            if round(a - 5., b - 6., c - 5., 3.) {
                return 1;
            }
            if round(a - 4., (v - 9.).abs() - 6., (w + 1.).abs() - 3., 2.) {
                return if l < 2 && ((a > 2. && v > 11. && z == 0) || (a < 1. && v > 13. && z < 0)) {
                    7
                } else {
                    4
                };
            }
        }
        4 => {
            if round(a - 3., (v - 7.).abs() - 7., c - 1., 1.) {
                return if v > 11. && z == 0 { 7 } else { 2 };
            }
        }
        5 | 6 => {
            if oval(u / 2., v / 1.6, (w - 1.5) / 2.5) {
                return if v > 0. && a < 1. { 5 } else { 1 };
            }
        }
        7..=18 => match (i - 7) % 3 {
            0 => {
                let r = if i >= 13 { 5. } else { 4. } + w.min(0.) * 0.09;
                if round(a - r, b - r, (w + 6.).abs() - 11., 2.) {
                    return if w < -14. { 5 } else { 1 };
                }
            }
            1 => {
                if round(a - 2., b - 2., (w + 7.).abs() - 9., 1.) {
                    return if w > -2. { 5 } else { 3 };
                }
            }
            _ => {
                if round(a - 3., (v - 2.).abs() - 5., (w + 1.5).abs() - 2.5, 1.5)
                    && !(v > 4. && a < 1.)
                {
                    return if v > 5. || z == -4 { 5 } else { 1 };
                }
            }
        },
        19 => {
            if a < 1. && b < 1. && w < 1. && w > -12. {
                return 3;
            }
        }
        20 => {
            if oval(u / 2.5, v / 2.5, (w + 4.) / 6.) {
                return 7;
            }
        }
        21 => {
            if b < 2.
                && ((a < 13. && w < -24. && w > -27.)
                    || (a >= 11. && a < 13. && w > -26. && w < 0.))
            {
                return 7;
            }
            if a >= 14. && a < 16. && b < 3. && w < 0. && w > -19. {
                if w > -13. {
                    return if w < -7. && w > -11. && l < 2 { 10 } else { 6 };
                }
                if b > 2. || w < -18. {
                    return 10;
                }
            }
            if b < 13.
                && ((a >= 12. && a < 14. && w >= -16. && w < 0.) || (a < 13. && w >= -2. && w < 0.))
            {
                return if b > 11. || w < -14. { 9 } else { 8 };
            }
            if round(a - 9., b - 8., (w - 2.).abs() - 4., 2.) {
                return if w > 4. { 6 } else { 7 };
            }
            if (v < -6. && v > -9. && a < 7. || v > 6. && v < 9. && a < 2.) && w > 3. && w < 9. {
                return 7;
            }
        }
        _ => {}
    }
    0
}
pub(super) fn build(l: usize) -> Mesh {
    let mut mesh = Mesh::default();
    let step = 1 << l;
    for i in 0..N {
        let lo = [-16, -28, -28];
        let hi = [16, 28, 20];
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
                    let id = if l == 0 && (1..=10).contains(&id) {
                        let grain = (x * 51 + y * 83 + z * 19 + x * y * 47 + y * z * 13)
                            .unsigned_abs()
                            .wrapping_mul(2654435761)
                            .wrapping_add(179012215);
                        // Density of coat shading per surface, tuned to the export budget.
                        let threshold = match i {
                            21 => 1_717_986_800,
                            1 | 2 => 1_885_000_000,
                            _ => 1_895_800_000,
                        };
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
