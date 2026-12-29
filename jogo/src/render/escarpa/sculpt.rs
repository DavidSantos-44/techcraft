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
            if round(a - 10., b - 20., c - 10., 6.) {
                return if w > 7. && a < 3. {
                    3
                } else if w < -7. {
                    2
                } else {
                    1
                };
            }
        }
        1 => {
            if a < 7. && v >= 1. && v < 5. && w >= 0. && w < 3. {
                return if l < 2 && z == 1 { 11 } else { 10 };
            }
            if round(a - 6., b - 7., c - 6., 3.) {
                return if w > 4. { 3 } else { 1 };
            }
            if round(a - 5., (v - 8.).abs() - 4., (w + 1.).abs() - 3., 2.) {
                return if v > 10. && a >= 2. && z == -1 { 8 } else { 4 };
            }
        }
        2 => {
            if round(a - 4., (v - 5.).abs() - 5., c - 1., 1.) {
                return 4;
            }
            if a < 3. + w * 0.24 && (v - 6. - w * 0.17).abs() < 1.6 && w < 0. && w > -8. + a {
                return 5;
            }
        }
        3 | 4 => {
            for k in 0..12 {
                let t = k as f32 / 11.;
                let dz = w - (8. * t - 6. * t * t);
                let dy = v + 11. * t * t;
                let dx = u - if i == 3 { -t } else { t };
                if dx * dx + dy * dy + dz * dz < (2.15 - 1.35 * t).powi(2) {
                    return if l < 2 && k % 3 == 1 { 7 } else { 6 };
                }
            }
        }
        5 | 6 => {
            let d = if i == 5 { -u } else { u };
            if oval((d - 3.) / 5., v / 2., (w + d * 0.55) / 2.5) {
                return if v > 0. && d > 1. && d < 6. { 9 } else { 3 };
            }
        }
        7 => {
            if a >= 6. && a < 8. && v >= 0. && v < 5. && w >= -1. && w < 4. {
                return if l < 2 && z == 1 && y == 3 { 11 } else { 12 };
            }
        }
        8 => {
            if a < 3. && v > 4. && v < 11. && w < -3. && w > -4. - v * 0.35 {
                return if w < -5. && v > 8. { 14 } else { 13 };
            }
        }
        9..=20 => match (i - 9) % 3 {
            0 => {
                let r = if i >= 15 { 4.5 } else { 3.5 };
                if round(a - r, b - r, (w + 3.).abs() - 7., 2.) {
                    return if w < -8. { 3 } else { 1 };
                }
            }
            1 => {
                if round(a - 2., b - 2., (w + 3.5).abs() - 4.5, 1.) {
                    return 2;
                }
            }
            _ => {
                if a < 3. && (v - 1.).abs() < 3. && w < 1. && w > -3. && !(v > 2. && a < 1.) {
                    return 8;
                }
            }
        },
        21 => {
            if oval(u / 2.5, (v + w * 0.4) / 2.5, (w - 2.) / 5.) {
                return if w > 3. { 5 } else { 1 };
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
        let lo = [-12, -20, -12];
        let hi = [12, 20, 12];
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
                        let threshold = match i {
                            4 => 465 * 4294967,
                            7 => 895 * 4294967,
                            8 => 795 * 4294967,
                            1 => 5330 * 429496,
                            5 => 5740 * 429496,
                            _ => 5371 * 429496,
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
