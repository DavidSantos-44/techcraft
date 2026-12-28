use super::{
    super::carving::{Grid, Mesh},
    N,
};
fn field(i: usize, x: i32, y: i32, z: i32, l: usize) -> u8 {
    let a = x.max(-x - 1);
    let b = y.max(-y - 1);
    let c = z.max(-z - 1);
    let h = ((x * 91 ^ y * 331 ^ z * 151) as u32).wrapping_mul(2654435761) >> 24;
    let rose = if l == 0 {
        [34, 44, 42, 50, 44, 34, 44, 42][h as usize % 8]
    } else {
        44
    };
    match i {
        0 => {
            if a >= 12 || b >= 10 || c >= 7 || a + b > 19 || a + c > 16 || b + c > 14 {
                return 0;
            }
            if y == 9 {
                if (6..10).contains(&a) && (-2..3).contains(&z) {
                    return if z == 1 && (x == 7 || x == -9) { 48 } else { 1 };
                }
                if a < 5 && z == -4 || a == 5 && z == -3 {
                    return 4;
                }
                if a >= 6 && z == -4 {
                    return 29;
                }
            }
            if z < -5 {
                54
            } else {
                rose
            }
        }
        1 => {
            if a >= 9 || b >= 16 || c >= 6 || a + c > 12 || a + b > 21 {
                return 0;
            }
            if z < -3 {
                54
            } else {
                rose
            }
        }
        2 => {
            if !(-19..2).contains(&y) || a + c > 5 + y / 4 {
                return 0;
            }
            rose
        }
        3..=8 => {
            let k = (i - 3) % 3;
            let u = if i < 6 { -1 - x } else { x };
            let v = z;
            let (r, s) = match k {
                0 => (u + v, v - u),
                1 => (u * 2, v * 2),
                _ => (u * 2 - v, -v * 2 - u),
            };
            if !(-2..23).contains(&r) || (y + r / 6).abs() > if l == 2 { 1 } else { 2 } {
                return 0;
            }
            let plume =
                l < 2 && r > 2 && r < 20 && (r - s.abs() / 2).rem_euclid(5) < 3 && s.abs() < 7;
            if s.abs() <= 2 || plume {
                if l == 0 && h < 100 {
                    25
                } else if plume {
                    43
                } else {
                    32
                }
            } else {
                0
            }
        }
        9..=12 => {
            let u = if i % 2 == 1 { -1 - x } else { x };
            if (-6..1).contains(&z) && (u + z / 2).abs() <= 1 && b < 2 {
                return rose;
            }
            if (-8..-5).contains(&z) && (1..7).contains(&u) && b < 2 {
                return 42;
            }
            if (-8..-6).contains(&z)
                && (5..9).contains(&u)
                && matches!(y, -3 | 0 | 3)
                && u + (y.abs() / 3) < 9
            {
                return 44;
            }
            0
        }
        _ => 0,
    }
}
// One sheet through the tail, depth tested against the opaque core.
fn fin(m: &mut Mesh, step: i32) {
    let start = m.indices.len() as u32;
    for y in (-20..4).step_by(step as usize) {
        let t = (y as f32 + step as f32 * 0.5 + 8.) / 12.;
        let r = ((1. - t * t).max(0.).sqrt() * 8. / step as f32).round() as i32 * step;
        for z in (-r..r).step_by(step as usize) {
            let id = if z == -r || z + step == r {
                49
            } else if (z + y).rem_euclid(7) == 0 {
                41
            } else {
                33
            };
            m.face(
                [0., y as f32, z as f32],
                [0., step as f32, step as f32],
                0,
                id,
            )
        }
    }
    m.spans.push(start..m.indices.len() as u32)
}
pub(super) fn build(l: usize) -> Mesh {
    let mut mesh = Mesh::default();
    let step = 1 << l;
    for i in 0..N {
        if i == 13 {
            fin(&mut mesh, step);
            continue;
        }
        let lo = [-16, -20, -12];
        let hi = [16, 16, 16];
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
                    if g.vox[p] == 0 || matches!(id, 1 | 48 | 4) {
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
