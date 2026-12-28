// Occupancy masks in 1/32 units. The two boundaries of the shell are
// independent so the bubbles can be composited between them.
use super::super::carving::{Grid, Mesh};
fn field(k: usize, x: i32, y: i32, z: i32) -> u8 {
    let abs = |v: i32| (2 * v + 1).abs() / 2;
    let (a, b, c) = (abs(x), abs(y), abs(z));
    let hash = ((x * 1349 + y * 7853 + z * 11239) as u32).wrapping_mul(2654435761);
    let h = (hash ^ (hash >> 15)) % 100;
    let rounded = |r: i32| {
        [a, b, c]
            .iter()
            .map(|v| (v - r + 4).max(0).pow(2))
            .sum::<i32>()
            <= 10
    };
    match k {
        0 => {
            if y >= 9
                && y < 11
                && ((a >= 3 && a <= 5 && (-2..5).contains(&z))
                    || (a <= 4 && (-6..-3).contains(&z))
                    || (a >= 3 && a <= 4 && z == -7))
            {
                return 1;
            }
            if a < 10 && b < 10 && (-11..8).contains(&z) && a + b < 18 {
                if h < 24 {
                    6
                } else if h > 76 {
                    17
                } else {
                    11
                }
            } else {
                0
            }
        }
        1 if rounded(16) => {
            let tone = if z > 9 {
                58
            } else if z < -8 {
                34
            } else {
                45
            };
            if h < 25 {
                tone + 4
            } else if h > 76 {
                tone - 4
            } else {
                tone
            }
        }
        1 if h < 1
            && a.max(b).max(c) == 16
            && a + b + c < 36
            && z >= -16
            && !(y > 0 && a < 10 && c < 10)
            && [a, b, c].iter().filter(|&&u| u > 12).count() == 1 =>
        {
            67
        }
        2 if rounded(13) => {
            if h < 17 {
                47
            } else {
                44
            }
        }
        3 => 66,
        _ => 0,
    }
}
pub(super) fn build(l: usize) -> Mesh {
    let mut m = Mesh::default();
    for k in 0..4 {
        let start = m.indices.len() as u32;
        if l == 2 && k == 1 {
            m.block(super::V(0., 0., 0.), super::V(16., 16., 16.), 45);
        } else if k == 3 {
            m.block(super::V(0., 0., 0.), super::V(16., 16., 16.), 66);
        } else if !(k == 2 && l == 2) {
            let step = 1 << l;
            let r = if k == 0 { 12 } else { 20 };
            let n = (2 * r / step) as usize;
            let mut grid = Grid {
                step,
                lo: [-r; 3],
                dim: [n; 3],
                vox: vec![0; n * n * n],
            };
            for z in -r..r {
                for y in -r..r {
                    for x in -r..r {
                        let id = field(k, x, y, z);
                        if id == 0 {
                            continue;
                        }
                        let p = grid.index([x, y, z].map(|u| ((u + r) / step) as usize));
                        if grid.vox[p] == 0 || id == 1 {
                            grid.vox[p] = id;
                        }
                    }
                }
            }
            let first = m.vertices.len();
            grid.greedy(&mut m);
            for v in &mut m.vertices[first..] {
                if k == 2 && l == 1 {
                    for p in &mut v.pos {
                        *p *= 13. / 14.;
                    }
                }
                if k == 0 && l == 2 {
                    for p in &mut v.pos {
                        *p *= 0.84;
                    }
                }
            }
        }
        m.spans.push(start..m.indices.len() as u32);
    }
    m.compact_vertices();
    m
}
