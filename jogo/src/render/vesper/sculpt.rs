use super::{
    super::carving::{Grid, Mesh},
    N,
};
// Wing coordinates run outwards from the shoulder on both sides.
fn line(x: f32, z: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dz) = (b.0 - a.0, b.1 - a.1);
    let u = (((x - a.0) * dx + (z - a.1) * dz) / (dx * dx + dz * dz)).clamp(0., 1.);
    (x - a.0 - u * dx).hypot(z - a.1 - u * dz)
}
fn field(i: usize, x: i32, y: i32, z: i32, l: usize) -> u8 {
    let h = ((x * 743 ^ y * 157 ^ z * 991) as u32).wrapping_mul(2654435761) >> 24;
    let (x, y, z) = (x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5);
    let (a, b) = (x.abs(), y.abs());
    let g = if l == 0 { h as u8 % 4 } else { 2 };
    let fur = 1 + g;
    match i {
        0 => {
            if (a / 6.4).powi(2) + (b / 5.7).powi(2) + (z / 10.).powi(2) < 1. {
                return if y > 3. && a < 4. && z.abs() < 7. {
                    5 + g % 2
                } else {
                    fur
                };
            }
        }
        1 => {
            if a < 3. && y > 6. && y < 10. && z >= -5. && z < 0. {
                if y > 8. && z >= -2. {
                    return if a > 1. { 12 } else { 15 };
                }
                return 5 + g % 2;
            }
            if a >= 1. && a < 3. && y > 7. && y < 9. && z >= -7. && z < -4. {
                return 17;
            }
            if a < 8.
                && b < 7.
                && z.abs() < 7.
                && a + b < 14.
                && a + z.abs() < 13.
                && b + z.abs() < 13.
            {
                if y > 5. && a >= 2. && a < 6. && z >= 0. && z < 4. {
                    return if a < 3. && z > 3. && l == 0 {
                        11
                    } else if z < 1. || z >= 2. {
                        10
                    } else {
                        14
                    };
                }
                return fur;
            }
        }
        2 | 3 => {
            if z >= -2. && z < 18. && a < 4. && a + 0.43 * z < 9. && b < 2. {
                return if y > 0. && z > 0. && z < 15. && a < 3. {
                    if (z as i32) % 4 == 0 {
                        14
                    } else {
                        13
                    }
                } else {
                    fur
                };
            }
        }
        4 | 5 => {
            if x < 0. || x > 34. || b > 2.5 {
                return 0;
            }
            let wrist = (12., 9.);
            let tips = [
                (34., 6.),
                (32., -3.),
                (29., -11.),
                (19., -16.),
                (7., -16.),
                (0., -11.),
            ];
            if b < 1.8 && line(x, z, (0., -1.), wrist) < 1.8 {
                return fur;
            }
            if b < 1.4 && line(x, z, wrist, (11., 13.)) < 1.1 {
                return 16;
            }
            for pair in tips.windows(2) {
                let (p, q) = (pair[0], pair[1]);
                if b < 1.4 && line(x, z, wrist, p) < 1.05 {
                    return 15;
                }
                let det = |a: (f32, f32), b: (f32, f32)| {
                    (b.0 - a.0) * (z - a.1) - (b.1 - a.1) * (x - a.0)
                };
                if y >= 0.
                    && y < 1.
                    && det(wrist, p) <= 0.
                    && det(p, q) <= 0.
                    && det(q, wrist) <= 0.
                    && line(x, z, p, q)
                        > 1.65
                            * (1.
                                - ((x - p.0).hypot(z - p.1) / ((q.0 - p.0).hypot(q.1 - p.1)) * 2.
                                    - 1.)
                                    .powi(2))
                {
                    return 7 + g % 3;
                }
            }
            if y >= 0. && y < 1. && x < 12. && z < x * 0.83 && z > -11. + 1.67 * x {
                return 8;
            }
        }
        6 | 7 => {
            if a < 1.7 && b < 1.6 && z >= -6. && z < 2. {
                return fur;
            }
            if a < 2.6 && b < 1.6 && z >= -8. && z < -5. && (a > 1. || y > 0.) {
                return 16;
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
        if l == 2 && (2..=5).contains(&i) {
            let start = mesh.indices.len() as u32;
            if i < 4 {
                mesh.face([-4., 0., 0.], [8., 0., 18.], 1, 13);
            } else {
                mesh.face([0., 0., -12.], [34., 0., 18.], 1, 8);
            }
            mesh.spans.push(start..mesh.indices.len() as u32);
            continue;
        }
        let lo = [-12, -12, -20];
        let hi = [36, 12, 20];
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
                    if g.vox[p] == 0 || matches!(id, 10 | 11 | 12) {
                        g.vox[p] = id
                    }
                }
            }
        }
        let start = mesh.indices.len() as u32;
        if l == 0 && matches!(i, 4 | 5) {
            // A shared grid at flexible edges avoids cracks during folding.
            let mut wing = Mesh::default();
            g.greedy(&mut wing);
            for quad in wing.vertices.chunks_exact(4) {
                let axis = quad[0].normal.iter().position(|n| *n != 0.).unwrap();
                if axis != 1 {
                    let b = quad[0].pos.map(|a| a * 32.);
                    mesh.face(
                        b,
                        std::array::from_fn(|k| quad[2].pos[k] * 32. - b[k]),
                        axis,
                        quad[0].material as i16 * quad[0].normal[axis] as i16,
                    );
                    continue;
                }
                let u = (axis + 1) % 3;
                let v = (axis + 2) % 3;
                let p = quad[0].pos.map(|a| a * 32.);
                for x in 0..(quad[2].pos[u] * 32. - p[u]) as usize {
                    for y in 0..(quad[2].pos[v] * 32. - p[v]) as usize {
                        let mut b = p;
                        b[u] += x as f32;
                        b[v] += y as f32;
                        mesh.face(
                            b,
                            [1.; 3],
                            axis,
                            quad[0].material as i16 * quad[0].normal[axis] as i16,
                        );
                    }
                }
            }
        } else {
            g.greedy(&mut mesh);
        }
        mesh.spans.push(start..mesh.indices.len() as u32);
    }
    mesh.compact_vertices();
    mesh
}
