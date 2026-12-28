use super::{
    super::carving::{Grid, Mesh},
    N,
};
// Coordinates below are voxel centres relative to the eleven rig pivots.
fn field(i: usize, x: i32, y: i32, z: i32, l: usize) -> u8 {
    let h = ((x * 743 ^ y * 157 ^ z * 991) as u32).wrapping_mul(2654435761) >> 24;
    let (x, y, z) = (x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5);
    let a = x.abs();
    let grain = if i == 10 && l == 0 {
        ((h % 8) == 0) as u8
    } else if l == 0 {
        (h % 4) as u8
    } else {
        2
    };
    let fur = if i >= 6 { 1 + grain.min(2) } else { 1 + grain };
    let soft = 5 + grain % 2;
    let egg = |u: f32, v: f32, w: f32| u * u + v * v + w * w < 1.;
    match i {
        0 => {
            if (x / 9.).powi(3).abs() + (y / 15.).powi(3).abs() + (z / 10.5).powi(3).abs() < 1. {
                return if z < -5. || y > 8. && a < 6. {
                    soft
                } else {
                    fur
                };
            }
        }
        1 => {
            if y >= 6. && y < 9. && a >= 4. && a < 8. && z >= -1. && z < 3. {
                return if a < 5. && z > 2. && l == 0 { 8 } else { 7 };
            }
            if a < 9.
                && y.abs() < 8.
                && z.abs() < 8.
                && a + y.abs() < 15.
                && a + z.abs() < 15.
                && y.abs() + z.abs() < 14.
            {
                return if z < -1. && y > 1. { soft } else { fur };
            }
        }
        2 => {
            if y > 4. && y < 7. && a < 2. && z >= 0. && z < 2. {
                return 9;
            }
            if egg((a - 2.) / 3.4, (y - 2.) / 4., (z + 1.) / 3.) {
                return soft;
            }
        }
        3 => {
            // The dark lip sits behind the two incisors.
            if a < 3. && y >= -2. && y < 1. && z >= -2. && z < 1. {
                return 11;
            }
            if a > 1. && a < 3. && y >= 0. && y < 2. && z >= -4. && z < 1. {
                return 8;
            }
            if a > 3. && a < 8. && y > -5. && y < -2. && z >= 6. + a * 0.36 && z < 8. + a * 0.36 {
                return 11;
            }
        }
        4 | 5 => {
            if l == 2 {
                return if y >= 0. && y < 1. && z > 0. && z < 19. && a < 3. {
                    if x < 0. {
                        10
                    } else {
                        3
                    }
                } else {
                    0
                };
            }
            if z >= -2. && z < 19. && a < 3.5 && a + z < 20. && y.abs() < 2. {
                return if y > 0. && a < 2. && z > 1. && z < 16. {
                    10
                } else {
                    fur
                };
            }
        }
        6 | 7 => {
            if z >= -13. && z < -10. && a < 2.6 && y >= -2. && y < 6. {
                return fur;
            }
            if z >= -11. && z < 2. && a < 2.4 && y.abs() < 2.6 {
                return if y > 1. { soft } else { fur };
            }
        }
        8 | 9 => {
            if z >= -13. && z < -9. && a < 3.6 && y >= -5. && y < 17. && a + y < 19. {
                if y >= 15. && a > 1. && a < 2. && l == 0 {
                    return 0;
                }
                return fur;
            }
            if egg(x / 5.5, (y - 1.) / 8.6, (z + 2.) / 10.4) {
                return fur;
            }
        }
        10 => {
            if egg(x / 5., y / 5., z / 5.) {
                return 12 + grain % 2;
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
        let lo = [-12, -20, -16];
        let hi = [12, 20, 20];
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
                    if g.vox[p] == 0 || (matches!(id, 7 | 8 | 9)) {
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
