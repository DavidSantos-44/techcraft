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
    let rot = i >= 20;
    let wound = if (x * 17 + z * 19 + y * 11).rem_euclid(5) < 2 {
        9
    } else {
        10
    };
    let bone = if rot { 11 } else { 1 };
    let gap = l == 2;
    match i % 20 {
        0 if !rot => {
            // Spine and processes, shoulder blades and paired pelvic wings.
            if b < 20. && a < 2. && (w - 7.).abs() < 2. {
                return 2;
            }
            if b < 20. && y.rem_euclid(4) != 0 && a < 3. && w > 5. && w < 11. {
                return 1;
            }
            if round(
                (a - 6.).abs() - 2.,
                (v - 13.).abs() - 4.,
                (w - 2.).abs() - 7.,
                2.,
            ) || oval((a - 5.) / 4., (v + 14.) / 6., (w - 3.) / 7.)
            {
                return 1;
            }
            if a < 7. && (v + 14.).abs() < 3. && w > 2. && w < 6. {
                return 2;
            }
            if b < 12. && a < 2. && w < -7. && w > -10. {
                return 1;
            }
            let step = if gap { 8. } else { 4. };
            let band = (v + 12. + 0.18 * w).rem_euclid(step);
            let arc = (u / 9.).powi(2) + ((w + 0.5) / 8.5).powi(2);
            if b <= 12. && band < if gap { 3. } else { 2. } && (arc - 1.).abs() < 0.25 {
                return bone;
            }
        }
        0 => {
            let flank = oval(0., (v - 1.) / 9., w / 6.);
            if flank && a >= 9. && a < 11. && y >= -7 && y < 9 && y.rem_euclid(4) == 2 && c < 5. {
                return 11;
            }
            if round(a - 10., b - 21., c - 10., 6.) {
                if flank
                    || oval(0., (v + 15.) / 4., (w - 2.) / 3.)
                    || (w < -5. && v < -5. && v > -11.)
                {
                    return wound;
                }
                return if w < -6. {
                    12
                } else if w > 7. {
                    2
                } else {
                    1
                };
            }
            if w < -7.
                && a > 5.
                && a < 8.
                && b < 11.
                && y.rem_euclid(6) < 2
                && w > -13. - v.sin() * 2.
            {
                return 9;
            }
        }
        1 => {
            let t = ((v * 12. + w * 17.) / 433.).clamp(0., 1.);
            let d = (u * u + (v - 12. * t).powi(2) + (w - 17. * t).powi(2)).sqrt();
            if rot {
                if d < 6. - t {
                    return if (w - 9.).abs() < 3. && v > 4. && v < 9. {
                        wound
                    } else {
                        1
                    };
                }
                if a < 2. && w > 0. && w < 20. && v < w * 0.7 && v > w * 0.7 - 9. + (z % 4) as f32 {
                    return 13;
                }
            } else {
                if d < 2.4 || d < 3.8 && z.rem_euclid(4) != 0 {
                    return bone;
                }
                if a < 1.
                    && v < w * 0.7
                    && v > w * 0.7 - 6.
                    && w >= 0.
                    && w < 17.
                    && z.rem_euclid(4) < 2
                {
                    return 2;
                }
            }
        }
        2 => {
            if round(a - 5., b - 6., c - 6., 3.)
                || round(a - 4., (v - 9.).abs() - 7., (w + 1.).abs() - 4., 2.)
            {
                if (v - 2.).abs() < 2. && w >= 0. && w < 4. && a >= 3.
                    || v > 12. && a >= 2. && z == 0
                {
                    return 3;
                }
                if rot && v > 4. && v < 8. && w < 0. {
                    return wound;
                }
                return if w > 4. { 2 } else { 1 };
            }
            if !gap && w < -4. && w > -7. && a >= 2. && a < 4. && v > 6. && v < 15. && y % 3 != 0 {
                return bone;
            }
        }
        3 => {
            if round(a - 4., (v - 8.).abs() - 8., (w + 2.).abs() - 1.5, 1.) {
                return if rot { 2 } else { 1 };
            }
            if !gap && w >= -1. && w < 1. && a < 4. && a >= 2. && v > 6. && v < 16. && y % 3 != 1 {
                return bone;
            }
        }
        4 | 5 => {
            if oval(u / 1.7, (v + w * 0.45) / 2., (w - 1.) / 3.) {
                return if rot { 2 } else { 1 };
            }
        }
        6 => {
            if w <= 2. && w > -23. {
                let dy = v - 0.25 * w;
                if rot {
                    if (dy + 3. * u.sin()).abs() < 1.8 && a < 3. && w > -23. + a * 2. {
                        return 13;
                    }
                } else if a < 1. && dy.abs() < 1. || a < 2. && dy.abs() < 2. && z.rem_euclid(4) != 0
                {
                    return 1;
                }
            }
        }
        7..=18 => {
            let part = (i % 20 - 7) % 3;
            if part == 2 {
                if round(a - 3., (v - 1.).abs() - 4., (w + 1.).abs() - 2., 1.) {
                    return 4;
                }
            } else {
                let len = if part == 0 { 13.5 } else { 12. };
                let r = if rot && part == 0 {
                    4. + w * 0.11
                } else if rot {
                    2.3
                } else {
                    1.5
                };
                if round(a - r, b - r, (w + len * 0.5).abs() - len * 0.5 - 1., 1.)
                    || oval(u / 2.7, v / 2.7, (w + len) / 2.5)
                    || oval(u / 3., v / 3., w / 3.)
                {
                    return if rot && z > -8 && z < -4 && v > 0. {
                        wound
                    } else if part == 0 {
                        1
                    } else {
                        2
                    };
                }
            }
        }
        19 => {
            if round(a - 9., b - 9., c - 2., 1.) || a < 9. && b > 7. && b < 10. && w >= 0. && w < 4.
            {
                return if rot && u > 2. && v > 2. { 6 } else { 5 };
            }
            if a >= 9. && a < 12. && b < 7. && w < 1. && w > -7. {
                return if rot && v < 0. && w < -3. { 6 } else { 5 };
            }
            if b < 2.
                && ((a >= 10. && a < 12. && w > -22. && w < 0.)
                    || (w > -23. && w < -21. && a < 11.))
            {
                return 6;
            }
            if a >= 12.
                && a < 13.
                && w > -16.
                && w < -4.
                && b < 2.
                && (w > -11. || w < -15. || b > 1.)
            {
                return if w > -11. { 5 } else { 7 };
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
        if matches!(i, 29 | 32 | 35 | 38) {
            mesh.spans.push(mesh.spans[i - 20].clone());
            continue;
        }
        let lo = [-16, -24, -24];
        let hi = [16, 24, 24];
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
                            0 => 8671,
                            1..=18 => 8663,
                            19 if id == 6 => 5920,
                            19 => 5876,
                            21 => 5822,
                            20..=38 => 5802,
                            _ => 5754,
                        } * 429496;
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
