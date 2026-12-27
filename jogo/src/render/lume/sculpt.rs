use super::{
    super::carving::{Grid, Mesh},
    N,
};
fn field(i: usize, x: i32, y: i32, z: i32, l: usize) -> u8 {
    let a = x.max(-x - 1);
    let b = y.max(-y - 1);
    let h = ((x * 179 ^ y * 431 ^ z * 151) as u32).wrapping_mul(2654435761) >> 24;
    let grain = |id: u8| match (l, h) {
        (0, 0..=60) => id + 1,
        (0, 61..=123) => id - 2,
        _ => id,
    };
    match i {
        0 => {
            if a >= 10 || b >= 9 || !(-9..9).contains(&z) || a + b > 16 {
                return 0;
            }
            if y == 8 {
                if (2..=7).contains(&a) && (-4..=2).contains(&z) {
                    if z >= 0 && (x == 3 || x == 4 || x == -6 || x == -7) {
                        return 58;
                    }
                    return 1;
                }
                if z == -5 && a < 2 {
                    return 3;
                }
                if z == -6 && a == 0 {
                    return 7;
                }
                if a >= 5 && z < -4 && z >= -6 {
                    return grain(43);
                }
            }
            if z >= 6 || y > 5 && z >= 4 + a % 3 {
                return grain(43);
            }
            grain(if z < -5 { 13 } else { 24 })
        }
        1 => {
            if a < 5 && b < 4 && (-6..5).contains(&z) {
                grain(if y >= 2 && a < 3 && z < 3 { 43 } else { 18 })
            } else {
                0
            }
        }
        2 | 3 => {
            if (-11..1).contains(&z) && a < 2 && b < 2 {
                grain(if z < -8 { 13 } else { 20 })
            } else {
                0
            }
        }
        _ => {
            if (-7..1).contains(&z) && a < 2 && b < if z < -4 { 3 } else { 2 } {
                grain(if z < -4 { 11 } else { 20 })
            } else {
                0
            }
        }
    }
}
// Single surface: back faces use the same coverage, avoiding doubled opacity.
fn wing(m: &mut Mesh, i: usize, step: i32) {
    let start = m.indices.len() as u32;
    let upper = i < 8;
    let width = if upper { 28 } else { 20 };
    for x in (0..width).step_by(step as usize) {
        let u = (x as f32 + step as f32 * 0.5) / width as f32;
        let half = (if upper { 6.4 } else { 4. }) * (1. - (2. * u - 1.).powi(2)).sqrt() + 1.;
        let mid = if upper { u * 7. } else { -u * 9. };
        let a = if i % 2 == 0 { -x - step } else { x };
        let low = ((mid - half) / step as f32).round() as i32 * step;
        let high = ((mid + half) / step as f32).round() as i32 * step;
        for z in (low..high).step_by(step as usize) {
            let id = if z + step == high || z == low {
                52
            } else if (x + z).rem_euclid(7) == 2 {
                48
            } else {
                37
            };
            m.face(
                [a as f32, 0., z as f32],
                [step as f32, 0., step as f32],
                1,
                id,
            );
        }
    }
    m.spans.push(start..m.indices.len() as u32);
}
pub(super) fn build(l: usize) -> Mesh {
    let mut mesh = Mesh::default();
    let step = 1 << l;
    for i in 0..N {
        if i >= 6 {
            wing(&mut mesh, i, step);
            continue;
        }
        let lo = [-12, -12, -12];
        let hi = [12, 12, 12];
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
                    if g.vox[p] == 0 || matches!(id, 1 | 58) {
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
