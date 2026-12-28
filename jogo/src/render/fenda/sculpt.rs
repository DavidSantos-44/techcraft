//! Integer coordinates in the local 1/32 grid. Indices refer to atlas swatches.
use super::super::carving::{Grid, Mesh};
use super::N;
fn noise(x: i32, y: i32, z: i32) -> i32 {
    let n = ((x * 1349 + y * 7853 + z * 11239) as u32).wrapping_mul(2654435761);
    ((n ^ (n >> 15)) % 100) as i32
}
fn field(i: usize, x: i32, y: i32, z: i32) -> u8 {
    let a = if x < 0 { -1 - x } else { x };
    let grain = noise(x + i as i32 * 247, y, z);
    if i < 6 {
        let r = [5, 6, 6, 6, 5, 4][i];
        let h = [5, 5, 6, 5, 5, 4][i];
        let b = if y < 0 { -1 - y } else { y };
        let depth = if i >= 4 { 4 } else { 5 };
        let bevel = (a - r + 3).max(0) + (z.abs() - h + 2).max(0) + (b - depth + 3).max(0);
        if z == h + 1 && a < r - 2 && b < depth - 2 {
            return 23 + (grain % 5) as u8;
        }
        if a >= r || b >= depth || z.abs() > h || bevel > 3 {
            return 0;
        }
        if i == 0 && (2..=3).contains(&a) && y >= 4 && (0..=1).contains(&z) {
            return 53;
        }
        if i > 0 && y == depth - 2 {
            return 51;
        }
        if z >= h - 1 && b < depth - 1 {
            return 19 + (grain % 3) as u8;
        }
        return if z < -2 {
            3 + (grain % 3) as u8
        } else {
            8 + (grain % 3) as u8
        };
    }
    let left = match i {
        6 | 7 => true,
        8 | 9 => false,
        _ => i % 2 == 0,
    };
    if (x < 0) != left {
        return 0;
    }
    let points = match i {
        6 | 8 => [[3, 2, 3], [5, 5, 7], [8, 7, 9], [11, 9, 6]],
        7 | 9 => [[3, 3, -2], [5, 6, -4], [5, 9, -5], [2, 12, -5]],
        _ => [
            [3, 0, -2],
            [7, 0, -3],
            [9, -1, -5],
            [
                10,
                -2,
                -(super::BACK[1 + (i - 10) / 2].1 * 32.).round() as i32,
            ],
        ],
    };
    let r = if matches!(i, 6 | 8) {
        0.94
    } else if i < 10 {
        1.17
    } else {
        0.92
    };
    for w in points.windows(2) {
        let v = |p: [i32; 3]| super::V(p[0] as f32, p[1] as f32, p[2] as f32);
        let d = v(w[1]) - v(w[0]);
        let q = v([a, y, z]) - v(w[0]);
        let t = (q.dot(d) / d.dot(d)).clamp(0., 1.);
        if (q - d * t).length() <= r {
            return if grain < 6 { 19 } else { 12 };
        }
    }
    0
}
pub(super) fn build(l: usize) -> Mesh {
    let mut mesh = Mesh::default();
    let step = 1 << l;
    for i in 0..N {
        let (lo, hi) = ([-12, -8, -12], [12, 16, 12]);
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
                    let id = field(i, x, y, z);
                    if id == 0 {
                        continue;
                    }
                    let p = g.index(std::array::from_fn(|k| {
                        (([x, y, z][k] - lo[k]) / step) as usize
                    }));
                    if g.vox[p] == 0 || id >= 50 {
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
