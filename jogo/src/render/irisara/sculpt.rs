use super::{
    super::carving::{Grid, Mesh},
    N,
};
// Material zones map to rows of the shared palette.
fn field(i: usize, x: i32, y: i32, z: i32, l: usize) -> u8 {
    let h = ((x * 743 ^ y * 157 ^ z * 991) as u32).wrapping_mul(2654435761) >> 24;
    let (x, y, z) = (x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5);
    let a = x.abs();
    let grain = if l == 0 { (h % 4) as u8 } else { 2 };
    let feather = if l == 0 && (z + 0.32 * a).rem_euclid(5.) < 1. {
        1
    } else {
        2 + grain
    };
    let oval = |u: f32, v: f32, w: f32| u * u + v * v + w * w < 1.;
    match i {
        0 => {
            if oval(x / (8.6 - z * 0.06), (y - 0.08 * z) / 9., z / 16.) {
                return feather;
            }
        }
        1 => {
            if oval(x / 7.1, y / 7., z / 8.) {
                if a > 3. && y > 0. && z > -5. && z < 3. {
                    if z >= 2. && y < 6. {
                        return 9;
                    }
                    return 10;
                }
                return feather;
            }
        }
        2 => {
            let tip = if z < -1. { (z + 1.) * 0.16 } else { 0. };
            if y >= 5.
                && y < 12. + tip
                && z < 3. - (y - 6.) * 0.55
                && z > -9.
                && z > -3. - (y - 8.) * 2.4
                && a < 3.6 + z * 0.24
            {
                if a > 2. && y > 8. && y < 9. && z > 0. && z < 1. {
                    return 11;
                }
                return 13 + grain % 2;
            }
        }
        3 => {
            if oval(x / 3.3, (y - 7.) / 3.1, (z + 4.) / 3.) {
                return 15;
            }
        }
        4 | 5 => {
            let u = z + 9.;
            if oval(x / 3.1, (y - 0.23 * u) / 5.9, u / 11.8) {
                return if feather == 1 { 1 } else { 6 + grain % 2 };
            }
        }
        6 | 7 => {
            if l == 2 {
                return if x >= 0. && x < 1. && z < -12. && z > -28. && y > -12. && y < -4. {
                    16
                } else {
                    0
                };
            }
            if z < -13.
                && z > -28.
                && a < 1.7
                && (y - 0.37 * z - 1.).abs() < 4.5 + 0.1 * (z + 15.)
                && z > -28. + (y + 9.).abs() + (y.rem_euclid(3.) < 1.) as u8 as f32 * 2.
            {
                return if z > -20. { 8 } else { 16 + grain % 2 };
            }
        }
        8 => {
            if l == 2 {
                return if y >= -1. && y < 0. && z <= 0. && z > -28. && a < 4. {
                    if z < -20. {
                        18
                    } else {
                        3
                    }
                } else {
                    0
                };
            }
            if z < 1. && z > -27. && a < 5.8 + z * 0.13 && (y - 0.1 * z).abs() < 1.6 {
                return if z < -19. { 18 } else { feather };
            }
        }
        9 | 10 => {
            let z = z - 8.;
            if z < 7. && z > -14. && a < 1.1 && y.abs() < 1.1 {
                return 19;
            }
            if z >= -14. && z < -12. && y.abs() < 5. && (a - 1. - y.abs() * 0.29).abs() < 0.8 {
                return if y.abs() > 4. { 11 } else { 19 };
            }
        }
        11 => {
            if z >= 5. && z < 12. - 0.55 * a && a < 3. && (y + 1.17 * (z - 4.)).abs() < 3. {
                return feather;
            }
        }
        12 => {
            if a >= 5. && a < 7. && y > 2. && y < 6. && z >= -2. && z < 2. {
                return if y > 4. && z > 1. && l == 0 { 12 } else { 11 };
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
        let lo = [-12, -16, -28];
        let hi = [12, 16, 20];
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
