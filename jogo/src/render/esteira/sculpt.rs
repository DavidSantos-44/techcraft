use super::{
    super::carving::{Grid, Mesh},
    N,
};
fn field(i: usize, x: i32, y: i32, z: i32, l: usize) -> u8 {
    let h = ((x * 743 ^ y * 157 ^ z * 991) as u32).wrapping_mul(2654435761) >> 24;
    let (x, y, z) = (x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5);
    let a = x.abs();
    let tone = if l == 0 {
        [0, 3, 5, 5, 7, 10][h as usize % 6]
    } else {
        5
    };
    let dark = 4 + tone;
    let side = 33 + tone;
    let pale = if l == 0 && h < 70 { 70 } else { 76 };
    let r;
    match i {
        0..=4 => {
            if i == 1 {
                if y > 4. && y < 17. && a < 4.2 - y * 0.11 && (z + 3.).abs() < 3.3 - y * 0.08 {
                    return if z == -3.5 && l < 2 {
                        2
                    } else if z < -3. {
                        pale
                    } else {
                        side
                    };
                }
                if l < 2 && (1. ..4.).contains(&y) && z.abs() < 1.6 && a > 6. && a < 9. {
                    return if z == 0.5 && y == 2.5 { 80 } else { 2 };
                }
            }
            let (len, base, slope) = [
                (11., 10.4, -0.07),
                (10., 8.9, -0.12),
                (12., 10., 0.09),
                (11., 7.8, 0.22),
                (9., 4.1, 0.18),
            ][i];
            r = base + slope * y;
            let v = if i == 4 { r + 1. } else { r };
            if (x / r).powi(2) + (z / v).powi(2) + (y / len).powi(4) > 1. {
                return 0;
            }
        }
        5 => {
            let u = a / 21.;
            let center = -1. - 9. * u + 2.8 * (-a * 0.5).exp();
            if u > 1.
                || (y - center).abs() > 6. * (1. - u).sqrt()
                || z.abs() > if l == 2 { 1. } else { 2. - u }
            {
                return 0;
            }
            return if z > 0. { dark } else { side };
        }
        6 => {
            let u = (z + 2.) / 14.;
            if !(0. ..1.).contains(&u)
                || a > if l == 2 { 1. } else { 2.1 - u }
                || (y + 5. * u + 6. * u * u).abs() > 7.5 * (1. - u) + 0.7
            {
                return 0;
            }
            return dark;
        }
        _ => {
            let u = if i == 7 { -x } else { x };
            if !(-2. ..15.).contains(&u)
                || (y + 0.66 * u).abs() > 5.5 - 0.26 * u
                || z.abs() > if l == 2 { 1. } else { 1.8 - 0.055 * u }
            {
                return 0;
            }
            return if z < 0. { pale } else { dark };
        }
    }
    let edge = (y * 0.34 + i as f32).sin();
    if z < -0.38 * r + edge {
        pale
    } else if z > 0.36 * r + edge {
        dark
    } else {
        side
    }
}
pub(super) fn build(l: usize) -> Mesh {
    let mut mesh = Mesh::default();
    let step = 1 << l;
    for i in 0..N {
        let lo = [-24, -20, -12];
        let hi = [24, 24, 20];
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
                    if g.vox[p] == 0 || (g.vox[p] != 2 && matches!(id, 2 | 80)) {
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
