use super::{
    super::carving::{Grid, Mesh},
    N,
};
// Coordinates in 32nds relative to the pivot. Wide roots overlap at full curvature.
fn field(i: usize, x: i32, y: i32, z: i32, l: usize) -> u8 {
    let (u, v, w) = (x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5);
    let a = u.abs();
    match i {
        0 => {
            if (u / 6.).powi(2) + (v / 9.).powi(2) + (w / 4.8).powi(2) < 1. {
                return if w < 0. { 7 } else { 5 };
            }
        }
        1..=9 => {
            let end = (i as f32 - 5.).abs();
            let outer = end == 4.;
            let along = if i < 5 { v } else { -v };
            let r = 8.6 - end * 0.34;
            let height = 6.2 - 0.115 * end * end;
            let groove = along > 0. && along < 1.;
            let cap = if groove { 0.80 } else { 1. };
            if w >= -5.
                && (v.abs() < 3. || outer && along < 4. && along > 0. && w < 3.)
                && (a / r).powi(2) + (w.max(0.) / height).powi(2) < cap
                && (!outer || w < 3. || along < 2.)
            {
                return if groove || w < -4. {
                    4
                } else if (x + z + i as i32).rem_euclid(5) == 0 {
                    3
                } else if w > 4. {
                    2
                } else {
                    1
                };
            }
        }
        10 => {
            if (a / 4.5).powi(2) + ((v - 1.) / 5.).powi(2) + (w / 4.).powi(2) < 1. {
                return if l < 2 && a > 2. && v > 2. && v < 5. && w > 0. && w < 2. {
                    10
                } else if w > 2. {
                    1
                } else {
                    5
                };
            }
            if v >= 3. && v < 9. && a < (10. - v) * 0.45 + 0.8 && (w + 1.5).abs() < 1.9 {
                return if v > 7. { 10 } else { 6 };
            }
        }
        11 | 12 => {
            if w >= -1. && w < 5. && a < 2. && v.abs() < 1. {
                return if v > 0. && a < 1. && w < 4. { 8 } else { 5 };
            }
        }
        13 | 15 | 17 | 19 => {
            if a < 2. && v.abs() < 2. && w > -6. && w < 2. {
                return 5;
            }
        }
        14 | 16 | 18 | 20 => {
            if a < 2.5 && v >= -2. && v < 4. && w >= -3. && w < 1. {
                return if l < 2 && v > 2. && x.rem_euclid(2) == 0 {
                    9
                } else {
                    6
                };
            }
        }
        _ => {
            if v < 1. && v > -4. && a < if i == 23 { 1. } else { 2. } && w.abs() < 1.6 {
                return if y == -2 { 4 } else { 1 };
            }
        }
    }
    0
}
pub(super) fn build(l: usize) -> Mesh {
    let mut mesh = Mesh::default();
    let step = 1 << l;
    for i in 0..N {
        let r = [12, 12, 12];
        let lo = r.map(|x| -x);
        let hi = r;
        let dim = std::array::from_fn(|k| ((hi[k] - lo[k]) / step) as usize);
        let mut g = Grid {
            lo,
            dim,
            step,
            vox: vec![0; dim.iter().product()],
        };
        let mut low = [i32::MAX; 3];
        let mut high = [i32::MIN; 3];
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
                        let threshold = (if i <= 9 { 6210u32 } else { 5945u32 }) * 429496;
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
                    for (k, c) in [x, y, z].into_iter().enumerate() {
                        low[k] = low[k].min(c);
                        high[k] = high[k].max(c + 1);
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
        let first = mesh.vertices.len();
        g.greedy(&mut mesh);
        // Restore the authored envelope after a partial 2x or 4x cell expands.
        // This runs once per mesh, not during the pose transition.
        for vertex in &mut mesh.vertices[first..] {
            let p = &mut vertex.pos;
            for k in 0..3 {
                let a = low[k].div_euclid(step) * step;
                let b = (high[k] + step - 1).div_euclid(step) * step;
                p[k] = (low[k] as f32
                    + (p[k] * 32. - a as f32) * (high[k] - low[k]) as f32 / (b - a) as f32)
                    / 32.;
            }
            match i {
                0 => {
                    p[1] *= 0.81;
                }
                1..=9 => {
                    // Rounded rims keep the corners of the low resolution plates inside the shell.
                    let r = p[0].hypot(p[1].hypot(p[2] + 0.08));
                    let f = (0.30 / r).min(1.);
                    p[0] *= f;
                    p[1] *= f;
                    p[2] = (p[2] + 0.08) * f - 0.08;
                    if i == 1 || i == 9 {
                        if l == 0 {
                            p[0] *= 1.05;
                        }
                        let sign = if i == 1 { 1. } else { -1. };
                        p[2] = (p[2] * 0.99).min((0.1443 - sign * p[1] * 0.515502) / 0.85689);
                    }
                }
                10 => {
                    if l > 0 && p[1] > 0.16 {
                        p[0] *= 0.55;
                        p[2] *= 0.65;
                    }
                    p[1] *= 0.84;
                    if l > 0 && p[1] < 0.14 {
                        let f = (0.145 / p[0].hypot(p[1].hypot(p[2]))).min(1.);
                        for c in p {
                            *c *= f;
                        }
                    }
                }
                11 | 12 => {
                    p[2] *= 0.86;
                }
                13..=20 => {
                    // Taper the upper joint toward the belly and round the toes.
                    let side = if matches!(i, 13 | 14 | 17 | 18) {
                        -1.
                    } else {
                        1.
                    };
                    let front = if i <= 16 { 1. } else { -1. };
                    p[0] = p[0] * 0.78 - side * 0.032;
                    if i % 2 == 1 {
                        p[1] = p[1] * 0.65 + front * 0.032;
                        p[2] = p[2].min(p[2] * 0.3);
                    } else {
                        p[1] *= if p[1] < 0. { 0.50 } else { 0.78 };
                    }
                }
                _ => {}
            }
        }
        mesh.spans.push(start..mesh.indices.len() as u32);
    }
    mesh.compact_vertices();
    mesh
}
