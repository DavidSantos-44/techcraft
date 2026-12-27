//! Integer coordinates in the local 1/32 grid. Indices refer to atlas swatches.
use super::super::carving::{Grid, Mesh};
use super::N;
fn noise(x: i32, y: i32, z: i32) -> i32 {
    let n = ((x * 1349 + y * 7853 + z * 11239) as u32).wrapping_mul(2654435761);
    ((n ^ (n >> 15)) % 100) as i32
}
fn field(i: usize, x: i32, y: i32, z: i32) -> u8 {
    let a = if x < 0 { -1 - x } else { x };
    let grain = noise(x + i as i32 * 17, y, z);
    if i < 8 {
        let r = [6, 8, 8, 8, 7, 7, 6, 5][i];
        let h = [5, 6, 6, 6, 5, 5, 4, 3][i];
        let b = y.max(-y - 1);
        let depth = [5, 5, 5, 5, 5, 4, 4, 3][i];
        if i > 0 && y < 0 && b <= depth && a < r - 1 && z == h + 1 {
            return 38 + (grain % 6) as u8;
        }
        if a >= r || b >= depth || z.abs() > h {
            return 0;
        }
        if (a - r + 3).max(0) + (b - depth + 2).max(0) + (z.abs() - h + 2).max(0) > 4 {
            return 0;
        }
        if i == 0 && a >= r - 2 && y >= 1 && (0..=2).contains(&z) {
            return 1;
        }
        if i > 0 && y >= depth - 2 {
            return if grain < 18 { 9 } else { 6 };
        }
        if z >= h - 2 || a >= r - 2 && z >= -2 {
            return if y == -depth {
                43 + (grain % 8) as u8
            } else {
                33 + (grain % 6) as u8
            };
        }
        if a >= r - 1 {
            return 0;
        }
        return if z < -2 {
            if grain < 18 {
                16
            } else {
                12
            }
        } else {
            20 + (grain % 4) as u8
        };
    }
    if i == 19 {
        return if (0..=1).contains(&x) && (-20..=0).contains(&y) && z == (-y) / 6 {
            26 + (grain % 6) as u8
        } else {
            0
        };
    }
    if (x < 0) != (i % 2 == 0 && i != 20) {
        return 0;
    }
    let points = match i {
        8 | 9 => [[2, 3, 1], [6, 9, 2], [12, 14, 0], [17, 18, -4]],
        18 | 20 => [[1, -1, 0], [4, -7, 1], [7, -12, 2], [10, -17, 3]],
        _ => [
            [4, 0, -2],
            [9, 1, 0],
            [11, 0, -4],
            [
                12,
                -2,
                -(super::BACK[1 + (i - 10) / 2].1 * 32.).round() as i32,
            ],
        ],
    };
    let r = if i < 10 || i >= 18 { 1.12 } else { 1.05 };
    for w in points.windows(2) {
        let v = |p: [i32; 3]| super::V(p[0] as f32, p[1] as f32, p[2] as f32);
        let d = v(w[1]) - v(w[0]);
        let q = v([a, y, z]) - v(w[0]);
        let t = (q.dot(d) / d.dot(d)).clamp(0., 1.);
        if (q - d * t).length() <= r {
            return if i >= 10 && i < 18 {
                if grain < 26 {
                    19
                } else {
                    14
                }
            } else {
                if grain < 29 {
                    31
                } else {
                    25
                }
            };
        }
    }
    0
}
pub(super) fn build(l: usize) -> Mesh {
    let mut mesh = Mesh::default();
    let step = 1 << l;
    for i in 0..N {
        let (lo, hi) = ([-20, -24, -12], [20, 20, 12]);
        if l == 2 && (i == 8 || i == 9 || i >= 18) {
            let sign = if i == 8 || i == 18 {
                -1.
            } else if i == 19 {
                0.
            } else {
                1.
            };
            let (dx, dy) = if i < 10 {
                (17. * sign, 18.)
            } else {
                (10. * sign, -18.)
            };
            let len = f32::hypot(dx, dy);
            let first = mesh.vertices.len();
            let start = mesh.indices.len() as u32;
            mesh.block(super::V(0., 0., 0.), super::V(0.72, len * 0.5, 0.72), 24);
            for v in &mut mesh.vertices[first..] {
                let [x, y, z] = v.pos;
                v.pos = [
                    (x * dy + y * dx) / len + dx / 64.,
                    (y * dy - x * dx) / len + dy / 64.,
                    z,
                ];
                let [x, y, z] = v.normal;
                v.normal = [(x * dy + y * dx) / len, (y * dy - x * dx) / len, z];
            }
            mesh.spans.push(start..mesh.indices.len() as u32);
            continue;
        }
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
                    if g.vox[p] == 0 || id == 1 {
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
