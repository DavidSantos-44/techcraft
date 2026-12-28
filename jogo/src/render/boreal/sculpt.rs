use super::{
    super::carving::{Grid, Mesh},
    N,
};
fn field(i: usize, x: i32, y: i32, z: i32, l: usize) -> u8 {
    let hash = |x: i32, y: i32, z: i32| {
        ((x * 743 ^ y * 157 ^ z * 991) as u32).wrapping_mul(2654435761) >> 24
    };
    let h = hash(x, y, z);
    let patch = hash(x >> 2, y >> 2, z >> 2);
    let (x, y, z) = (x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5);
    let a = x.abs();
    let fur = if l == 2 {
        3
    } else if patch < 25 {
        5
    } else if patch > 235 {
        6
    } else if l == 1 {
        3
    } else {
        [1, 2, 3, 3, 3, 4][h as usize % 6]
    };
    let oval = |cy: f32, cz: f32, w: f32, d: f32, r: f32| {
        (x / w).powi(2) + ((y - cy) / d).powi(2) + ((z - cz) / r).powi(2) <= 1.
    };
    match i {
        0 => {
            let torso = (x / 14.).powi(4) + (y / 25.).powi(4) + (z / 13.).powi(4);
            if torso <= 1. + if l == 0 { h as f32 * 0.0005 } else { 0. }
                || oval(11., 7., 13.5, 14., 10.)
            {
                return fur;
            }
        }
        1 => {
            if a < 11.
                && y.abs() < 10.
                && z.abs() < 10.
                && a + y.abs() < 18.
                && a + z.abs() < 18.
                && y.abs() + z.abs() < 17.
            {
                if y > 7. && a > 5. && a < 8. && z > 1. && z < 4. {
                    return if a < 6. && z > 2. && l == 0 { 4 } else { 10 };
                }
                return fur;
            }
        }
        2 => {
            if y >= 11. && y < 14. && a < 3. && z >= -3. && z < 3. {
                return 10;
            }
            if y >= 0.
                && y < 12.
                && a < 6.8 - y * 0.15
                && z < 4. - y * 0.12
                && z >= if l == 2 { -6. } else { -3. }
            {
                return fur;
            }
        }
        3 => {
            if y >= 0. && y < 12. && a < 5. && z < 0. && z >= -3. {
                return fur;
            }
        }
        4 | 5 => {
            let z = z - 2.;
            if (x / 3.6).powi(2) + (z / 4.).powi(2) < 1. && y.abs() < 2.5 {
                return if y > 1. && x * x + z * z < 7. { 7 } else { fur };
            }
        }
        6 => {
            if oval(-1., 0., 3.6, 4.8, 3.4) {
                return fur;
            }
        }
        7..=10 => {
            if z < 4. && z >= -13. && a < 6. && y.abs() < 6. && a + y.abs() < 10. {
                return fur;
            }
        }
        11..=14 => {
            if z < 3. && z >= -12. && a < 5. && y.abs() < 5. && a + y.abs() < 9. {
                return fur;
            }
        }
        15..=18 => {
            if z >= -5. && z < 2. && a < 6. && y >= -5. && y < 9. && a + y < 13. {
                if y >= 6. && z < -2. && ((x as i32 + 10).rem_euclid(3) == 0) {
                    return 0;
                }
                return fur;
            }
            if y >= 8.
                && y < 10.
                && z >= -5.
                && z < -4.
                && a < 5.
                && ((x as i32 + 10).rem_euclid(3) == 1)
            {
                return 10;
            }
        }
        // Interior and teeth have no instances when the jaw is closed.
        19 => {
            if y > 1. && y < 12. && a < 5. && z >= 0. && z < 1. {
                return if a > 3. && y > 8. {
                    4
                } else if a < 3. && y > 3. {
                    12
                } else {
                    11
                };
            }
        }
        20 => {
            if y > 2. && y < 12. && a < 5. && z < 0. {
                if a > 3. && y > 8. && y < 10. && z > -3. {
                    return 4;
                }
                if z > -1. {
                    return 11;
                }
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
        let lo = [-20, -28, -20];
        let hi = [20, 28, 20];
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
                    if g.vox[p] == 0 || (matches!(id, 10 | 11 | 12)) {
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
