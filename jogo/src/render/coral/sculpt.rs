use super::{
    super::carving::{Grid, Mesh},
    N,
};
fn field(i: usize, x: i32, y: i32, z: i32, l: usize) -> u8 {
    let h = ((x * 7417 ^ y * 4177 ^ z * 1237) as u32).wrapping_mul(2654435761) >> 24;
    let (a, b, c) = ((x as f32 + 0.5).abs(), y as f32 + 0.5, z as f32 + 0.5);
    let grain = |id: u8| match (l, h) {
        (0, 0..=65) => id + 1,
        (0, 66..=121) => id - 1,
        _ => id,
    };
    let green = |id| {
        if l == 0 && h < 4 {
            49
        } else if l < 2 && h > 237 {
            28
        } else {
            grain(id)
        }
    };
    match i {
        0 => {
            let r = ((a / 18.).powi(2) + (b / 22.).powi(2)).sqrt();
            if r > 1. || c < -4.5 {
                return 0;
            }
            if r > 0.86 {
                if c > 0. {
                    return 0;
                }
                let border = (a.atan2(b * 0.77) * 7.).sin().abs() < 0.21;
                return if c < -3. {
                    grain(51)
                } else if border {
                    6
                } else {
                    grain(19)
                };
            }
            let lane = a / (1. - b.abs() * 0.013) + 0.85 * (b * 0.63).cos();
            let seam = (lane - 5.5).abs() < 0.94 || (lane - 13.).abs() < 0.78;
            let row =
                (b + (a * 0.51).cos() * 0.85 + if lane < 5.5 { 20. } else { 25. }).rem_euclid(10.);
            let cut = seam || row < 1.65;
            let top = 9.6 - 12. * r * r - if cut { 0.95 } else { 0. };
            if c > top {
                return 0;
            }
            if cut {
                return grain(3);
            }
            if c < -3. {
                return grain(7);
            }
            green(if row < 5.5 || lane > 13. { 19 } else { 12 })
        }
        1 => {
            if (a / 15.).powi(2) + (b / 20.).powi(2) + (c / 6.).powi(2) > 1. {
                return 0;
            }
            if c < 1. {
                grain(if (a - 5.).abs() < 0.6 || y % 7 == 0 {
                    40
                } else {
                    52
                })
            } else {
                green(13)
            }
        }
        2 => {
            if (a / 5.8).powi(4) + ((b - 7.) / 9.).powi(4) + (c / 5.9).powi(4) > 1. {
                return 0;
            }
            if a > 3. && (9..13).contains(&y) && (-1..3).contains(&z) {
                return if z == 2 && y == 11 { 56 } else { 1 };
            }
            if b > 14. && a > 1. && a < 3. && z == 1 {
                return 1;
            }
            if c < -2. {
                grain(51)
            } else {
                green(17)
            }
        }
        3..=6 => {
            let front = i < 5;
            let u = if i % 2 == 1 {
                -(x as f32 + 0.5)
            } else {
                x as f32 + 0.5
            };
            let t = (u + 2.) / if front { 19. } else { 14. };
            if !(0.0..1.).contains(&t) {
                return 0;
            }
            let v = b + if front { t * 3. + t * t * 6. } else { t * 10. };
            let width = (4. + 3. * (t * 3.14).sin()) * (1. - 0.65 * t);
            if v.abs() > width || (c + t * 3.).abs() > 2.8 - t * 1.6 {
                return 0;
            }
            if c + t * 3. < -0.9 {
                grain(45)
            } else {
                green(if v.abs() > width - 1. { 22 } else { 15 })
            }
        }
        _ => {
            if (-7..1).contains(&y) && a + c.abs() < 3.5 + b * 0.42 {
                green(14)
            } else {
                0
            }
        }
    }
}
pub(super) fn build(l: usize) -> Mesh {
    let mut mesh = Mesh::default();
    let step = 1 << l;
    for i in 0..N {
        let lo = [-24, -24, -12];
        let hi = [24, 24, 12];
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
                    if g.vox[p] == 0 || matches!(id, 1 | 56 | 3) {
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
