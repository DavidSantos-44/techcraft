use super::{
    super::carving::{Grid, Mesh},
    N,
};
fn field(i: usize, x: i32, y: i32, z: i32, l: usize) -> u8 {
    let noise = ((x * 37 + y * 139 + z * 337) as u32).wrapping_mul(2654435761) >> 28;
    let grain = |id: u8| match (l, noise) {
        (0, 0..=3) => id + 1,
        (0, 4..=7) => id - 1,
        _ => id,
    };
    let a = x.max(-1 - x);
    let b = y.max(-1 - y);
    match i {
        0 | 1 => {
            let b = if i == 1 { (y - 16).max(15 - y) } else { b };
            let r = a.max(b);
            let u = a.min(b);
            if r >= 16 || !(0..16).contains(&z) {
                return 0;
            }
            let h = if i == 1 { 15 - z } else { z };
            if r < 13 && h >= 3 {
                return 0;
            }
            if l == 2 {
                return 28;
            }
            if h < 2 && i == 1 {
                let d = (a + b).min(16);
                if h == 0 && !matches!(d, 0..=2 | 6 | 7 | 12 | 13) && r < 15 {
                    return 0;
                }
                return grain(if matches!(d, 4 | 5 | 9..=11) { 6 } else { 29 });
            }
            if r == 15 && (u == 15 && (3..13).contains(&h) || u == 14 && (5..11).contains(&h)) {
                return 0;
            }
            if h >= 14 || h < 2 || u >= 13 {
                return grain(if h == 15 { 16 } else { 28 });
            }
            let v = (h - 8).abs();
            let d = u + v * 2;
            if r == 15 && u < 12 && v < 6 && !matches!(d,0..=2|7..=9) {
                return 0;
            }
            grain(if d <= 2 {
                33
            } else if (7..=9).contains(&d) {
                31
            } else if d < 12 {
                6
            } else if u == 12 || v == 6 {
                22
            } else {
                27
            })
        }
        2 => {
            if a < 4 && b < 4 && (-9..0).contains(&z) {
                return 41;
            }
            if a > 7 || b > 7 || !(0..14).contains(&z) {
                return 0;
            }
            if y == 7 && ((3..=5).contains(&a) && (6..=9).contains(&z) || a < 2 && z == 3) {
                return 1;
            }
            if noise < 4 && l == 0 {
                55
            } else {
                59
            }
        }
        3..=8 => {
            if !(-12..0).contains(&z) {
                return 0;
            }
            let k = -z;
            let r = if k < 6 {
                2
            } else if k < 10 {
                1
            } else {
                0
            };
            if a <= r && (y - k * k / 18).abs() <= r {
                return grain(if k % 4 == 0 { 11 } else { 22 });
            }
            0
        }
        9 => {
            let d = a * a + b * b;
            if a.max(b).max(z.max(-1 - z)) <= 2 {
                58
            } else if (20..=42).contains(&d)
                && (-1..1).contains(&z)
                && (a < 1 || b < 1 || (a - b).abs() < 2)
            {
                50
            } else {
                0
            }
        }
        _ => {
            if a.max(b).max(z.max(-1 - z)) == 0 {
                54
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
        let lo = [-16, -16, -12];
        let hi = [16, 32, 16];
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
                    if g.vox[p] == 0 || matches!(id, 1 | 6 | 31) {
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
