//! Integer coordinates in the local 1/32 grid. Indices refer to atlas swatches.
use super::super::carving::{Grid, Mesh};
use super::N;
fn noise(x: i32, y: i32, z: i32) -> i32 {
    let n = ((x * 1349 + y * 7853 + z * 11239) as u32).wrapping_mul(2654435761);
    ((n ^ (n >> 15)) % 100) as i32
}
fn field(i: usize, x: i32, y: i32, z: i32) -> u8 {
    let (x, y, z) = (x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5);
    let a = x.abs();
    let egg = |u: f32, v: f32, w: f32| u * u + v * v + w * w < 1.;
    let curl = |v: f32| ((v + 3.).rem_euclid(6.) - 3.).powi(2);
    let fleece = |u: f32, v: f32, w: f32| {
        let ridge = (curl(u) + curl(v) + curl(w)).sqrt();
        let d = (u.abs() - 8.).max(0.).powi(2)
            + (v.abs() - 13.).max(0.).powi(2)
            + (w.abs() - 6.).max(0.).powi(2);
        if d.sqrt() + ridge * 0.88 < 8.25 {
            if ridge > 3.22 {
                2
            } else {
                1
            }
        } else {
            0
        }
    };
    match i {
        0 if egg(
            (a - 5.).max(0.) / 5.,
            (y.abs() - 10.).max(0.) / 6.,
            (z.abs() - 4.).max(0.) / 5.,
        ) =>
        {
            3
        }
        1 => fleece(x, y, z),
        2 => {
            if a < 5. && y > 5. && y < 12. && z > -8. && z < -2. {
                if y > 11.
                    && ((a > 2. && a < 4. && z > -5. && z < -3.) || z < -6. && z > -7. && a < 2.)
                {
                    5
                } else {
                    7
                }
            } else if a < 6. && y.abs() < 7. && z.abs() < 7. {
                if y > 6. && a >= 3. && z >= 0. && z < 3. {
                    if a < 4. {
                        6
                    } else {
                        5
                    }
                } else {
                    4
                }
            } else {
                0
            }
        }
        3 if (a < 8. && y.abs() < 7. && z > 5. && z < 10. - (curl(x) + curl(y)) * 0.21)
            || (a >= 6. && a < 8. && y.abs() < 5. && z > -4. && z < 7.) =>
        {
            1
        }
        4 | 5 if (if i == 4 { -x } else { x }) > -1. && a < 9. && y.abs() < 2. && z.abs() < 2. => {
            if y > 1. && a < 8. && z.abs() < 1. {
                7
            } else {
                4
            }
        }
        6 if egg(x / 3., (y + 2.) / 3., (z + 3.) / 6.) => 1,
        7..=10 if z >= -16. && z < 4. => {
            if z < -12. {
                if a <= 3. && y >= -3. && y < 4. && !(a < 1. && y > 1.) {
                    5
                } else {
                    0
                }
            } else if a < 3. && y.abs() < 3. {
                4
            } else {
                0
            }
        }
        _ => 0,
    }
}
pub(super) fn build(l: usize) -> Mesh {
    let mut mesh = Mesh::default();
    let step = 1 << l;
    for i in 0..N {
        let (lo, hi) = match i {
            0 | 1 => ([-16, -20, -16], [16, 20, 16]),
            2..=6 => ([-12, -8, -12], [12, 12, 12]),
            _ => ([-4, -4, -16], [4, 4, 4]),
        };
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
                    let mut id = field(i, x, y, z);
                    if id == 0 {
                        continue;
                    }
                    let p = g.index(std::array::from_fn(|k| {
                        (([x, y, z][k] - lo[k]) / step) as usize
                    }));
                    let h = noise(x + 47, y, z);
                    if l == 0 && h < 19 && matches!(id, 1 | 3 | 4) {
                        id += 7;
                    }
                    if g.vox[p] == 0 || matches!(id, 5 | 6) {
                        g.vox[p] = id;
                    }
                }
            }
        }
        let start = mesh.indices.len() as u32;
        let first = mesh.vertices.len();
        g.greedy(&mut mesh);
        if i >= 7 {
            let sole = mesh.vertices[first..]
                .iter()
                .map(|v| v.pos[2])
                .fold(0., f32::min);
            for v in &mut mesh.vertices[first..] {
                v.pos[2] *= -0.48 / sole;
            }
        }
        mesh.spans.push(start..mesh.indices.len() as u32);
    }
    mesh.compact_vertices();
    mesh
}
