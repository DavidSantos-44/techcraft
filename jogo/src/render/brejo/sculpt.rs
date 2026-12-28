use super::{
    super::carving::{Grid, Mesh},
    N,
};
fn field(i: usize, x: i32, y: i32, z: i32, l: usize) -> u8 {
    let h = ((x * 743 ^ y * 157 ^ z * 991) as u32).wrapping_mul(2654435761) >> 24;
    let (x, y, z) = (x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5);
    let a = x.abs();
    let e = |cy: f32, cz: f32, w: f32, d: f32, r: f32| {
        (x / w).powi(2) + ((y - cy) / d).powi(2) + ((z - cz) / r).powi(2) <= 1.
    };
    let skin = if l == 0 {
        [12, 14, 17, 17, 19, 19][h as usize % 6]
    } else {
        17
    };
    let spot = if l == 2 { skin } else { 43 };
    let u = if i % 2 == 0 { -x } else { x };
    match i {
        0 => {
            if l < 2
                && z > 6.
                && [
                    (-7., -6.),
                    (6., -9.),
                    (0., -11.),
                    (3., -5.),
                    (-3., -2.),
                    (9., -3.),
                ]
                .iter()
                .any(|&(b, c)| (x - b).powi(2) + (y - c).powi(2) + (z - 8.).powi(2) < 6.)
            {
                return spot;
            }
            if e(-3., 0., 14., 17., 10.5) {
                return if z < -3. {
                    if h < 60 && l == 0 {
                        52
                    } else {
                        57
                    }
                } else {
                    skin
                };
            }
        }
        1 => {
            if a <= 15.
                && y.abs() <= 11.
                && z.abs() <= 6.
                && a + y.abs() < 24.
                && a + z.abs() < 20.
                && y.abs() + z.abs() < 17.
            {
                return if (z == -1.5 && y > 9.) || (a > 4. && a < 6. && z > 2. && z < 4. && y > 9.)
                {
                    2
                } else if z < -2. {
                    57
                } else {
                    skin
                };
            }
        }
        2 | 3 => {
            if a < 5. && y.abs() < 5. && z.abs() < 5. && (l == 2 || a + y.abs() < 9.) {
                return if z > 3. || y < -1. {
                    skin
                } else if y > 3. && a < 3. && z.abs() < 3. {
                    if x == 1.5 && z == 1.5 && l < 2 {
                        88
                    } else {
                        2
                    }
                } else if a > 4. {
                    83
                } else {
                    87
                };
            }
        }
        4 | 5 => {
            if z >= -11. && z < 1. && x * x + (y + z * 0.28).powi(2) < 5. {
                return skin;
            }
            if z >= -11.
                && z < -9.
                && y > 1.
                && y < 9.
                && (if l == 2 {
                    a < 3.
                } else {
                    (0..4).any(|k| (x - (k as f32 - 1.5) * y * 0.43).abs() < 1.)
                })
            {
                return if y > 7. { 68 } else { skin };
            }
        }
        6 | 7 => {
            if e(0., -1., 7.5, 12., 7.5) {
                return if z > 4. && y < -2. { spot } else { skin };
            }
        }
        8 | 9 => {
            if e(6., 0., 3., 10., 2.9) {
                return skin;
            }
            if z >= -3.
                && z < -1.
                && y > 10.
                && y < 20.
                && (if l == 2 {
                    a < 3.
                } else {
                    (0..5).any(|k| (u - (k as f32 - 2.) * (y - 9.) * 0.33).abs() < 1.)
                })
            {
                return if y > 18. { 68 } else { skin };
            }
        }
        10 => {
            if (y >= 0. && y < 30. && x * x + z * z < 3.) || e(30., 0., 3., 4., 2.5) {
                return if y > 27. { 77 } else { 71 };
            }
        }
        11 => {
            if e(0., 0., 6., 7., 5.) {
                return if a > 4. && y > 1. && z.abs() < 2. {
                    2
                } else {
                    36
                };
            }
        }
        12 => {
            if e(-7., 0., 1.6, 10., 4.) {
                return 29;
            }
        }
        13 => {
            if e(0., 0., 1.6, 1.6, 1.6) {
                return 2;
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
        let lo = [-20, -24, -16];
        let hi = [20, 36, 16];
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
                    if g.vox[p] == 0 || matches!(id, 2 | 88) {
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
