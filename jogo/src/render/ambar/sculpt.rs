use super::super::carving::{Grid, Mesh};
// One double-sided sheet. Closed voxel boxes would blend twice.
fn wing(m: &mut Mesh, i: usize, l: usize) {
    let start = m.indices.len() as u32;
    let step = (1 << l) as usize;
    for x in (0..28).step_by(step) {
        for y in (-24i32..12).step_by(step) {
            let u = x as f32 + step as f32 * 0.5;
            let v = y as f32 + step as f32 * 0.5 + u * 0.49;
            let d = ((u - 13.) / 14.).powi(2) + (v / (4. + u * 0.14)).powi(2);
            if d > 1. {
                continue;
            }
            let id = if l == 2 {
                74
            } else if d > 0.76 || v.abs() < 0.6 {
                51
            } else {
                [56, 74, 78, 84][(x * 3 + y.unsigned_abs() as usize) % 4]
            };
            let s = step as f32;
            m.face(
                [
                    if i == 12 { -(x as f32) - s } else { x as f32 },
                    y as f32,
                    0.,
                ],
                [s, s, 0.],
                2,
                id,
            );
        }
    }
    m.spans.push(start..m.indices.len() as u32);
}
fn field(i: usize, x: i32, y: i32, z: i32, l: usize) -> u8 {
    let h = ((x * 743 ^ y * 157 ^ z * 991) as u32).wrapping_mul(2654435761) >> 24;
    let (x, y, z) = (x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5);
    let a = x.abs();
    let gold = if l == 0 {
        [115, 119, 126, 136, 143, 143][h as usize % 6]
    } else {
        136
    };
    let black = if l == 0 {
        [10, 16, 19, 24, 30, 36][h as usize % 6]
    } else {
        16
    };
    match i {
        0 => {
            if a > 9. || y.abs() > 8. || z.abs() > 8. || a + y.abs() + z.abs() > 23. {
                return 0;
            }
            if a >= 3. && y >= 6. && z >= -4. && z <= 4. {
                return if a >= 4. && a <= 7. && z >= 1. {
                    122
                } else {
                    2
                };
            }
            if y > 6. && a > 2. && (z - 4. - (a - 3.) * 0.43).abs() < 0.85 {
                return 43;
            }
            if y > 7. && a < 2. && z == -4.5 {
                return 12;
            }
            gold
        }
        1 => {
            let r = (10.2 - (0.224 * (-y - 6.).max(0.)).powf(1.42)).max(2.);
            if !(-27. ..11.).contains(&y)
                || (x / r).powi(2) + (z / (r * 0.94)).powi(2)
                    > 1. + if l == 0 { h as f32 * 0.00042 } else { 0. }
            {
                return 0;
            }
            if (-5. ..0.).contains(&y) || (-15. ..-10.).contains(&y) || (-23. ..-20.).contains(&y) {
                black
            } else {
                gold
            }
        }
        2 | 3 => {
            let u = if i == 2 { -x } else { x };
            if z >= -1.
                && z < 8.
                && (y - z * 0.45).abs() < 1.6
                && (u - (z - 3.).max(0.) * 1.05).abs() < if z > 5. { 2. } else { 1.2 }
            {
                black
            } else {
                0
            }
        }
        4 => {
            if y >= -5. && y < 8. && x * x + (z - y * 0.18).powi(2) < ((y + 6.) * 0.28).powi(2) {
                black
            } else {
                0
            }
        }
        5..=10 => {
            let u = if i % 2 == 1 { -x } else { x };
            if z < 4.
                && z >= -11.
                && (u - 1.8 + 0.46 * (z + 5.).abs()).abs() < 1.35
                && (y + 0.48 * (z + 6.).abs() - 1.).abs() < 1.4
            {
                black
            } else {
                0
            }
        }
        _ => {
            if [
                (9., -7., -12., 3.1),
                (9., -3., -2., 2.4),
                (8., -12., 2., 2.3),
                (5., -16., 5., 2.2),
                (8., 0., 6., 1.8),
                (3., -6., 9., 2.1),
            ]
            .iter()
            .any(|&(b, c, d, r)| (a - b).powi(2) + (y - c).powi(2) + (z - d).powi(2) < r * r)
            {
                if l == 0 && h < 100 {
                    134
                } else {
                    111
                }
            } else {
                0
            }
        }
    }
}
pub(super) fn build(l: usize) -> Mesh {
    let mut mesh = Mesh::default();
    let step = 1 << l;
    for i in 0..12 {
        let lo = [-16, -32, -20];
        let hi = [16, 20, 16];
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
                    if g.vox[p] == 0 || (g.vox[p] != 2 && matches!(id, 2 | 122)) {
                        g.vox[p] = id
                    }
                }
            }
        }
        let start = mesh.indices.len() as u32;
        g.greedy(&mut mesh);
        mesh.spans.push(start..mesh.indices.len() as u32);
    }
    for i in 12..14 {
        wing(&mut mesh, i, l);
    }
    for i in 12..14 {
        mesh.spans.push(mesh.spans[i].clone());
    }
    mesh.compact_vertices();
    mesh
}
