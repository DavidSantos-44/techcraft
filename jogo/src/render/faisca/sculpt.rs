//! Integer coordinates in the local 1/32 grid. Indices refer to atlas swatches.
use super::super::carving::{Grid, Mesh};
use super::N;
fn noise(x: i32, y: i32, z: i32) -> i32 {
    let n = ((x * 1349 + y * 7853 + z * 11239) as u32).wrapping_mul(2654435761);
    ((n ^ (n >> 15)) % 100) as i32
}
// Atlas index zero is reserved for empty space.
fn field(i: usize, x: i32, y: i32, z: i32) -> u8 {
    let a = x.abs_diff(-1 - x) as f32 / 2.;
    let b = (y as f32 + 0.5).abs();
    let h = noise(x, y, z);
    let d = a * a + b * b;
    match i {
        0 if a < 8. && b < 8. && (-8..8).contains(&z) => {
            if y == 7
                && ((a >= 2. && a < 5. && (-1..3).contains(&z))
                    || (a < 3. && (-5..-3).contains(&z)))
            {
                1
            } else if h < 9 {
                65
            } else if h > 93 {
                79
            } else {
                93
            }
        }
        0 if z >= 8 && d < 55. => {
            let peak = 1 + noise(x, y, 77) / 16 - d.sqrt() as i32 / 3;
            if z - 8 < peak {
                if z > 11 {
                    88
                } else {
                    92
                }
            } else {
                0
            }
        }
        1 => {
            let r = (5.9 - (z as f32 - 1.).abs() * 0.32).max(0.);
            let tongue = (x * 7 + y * 13).rem_euclid(11);
            if (d < r * r && z < 10)
                || (d < 53. && d > 18. && tongue < 2 && z.abs() < 3 + noise(x, y, 12) / 10)
            {
                if z > 3 + h / 23 {
                    101
                } else if z >= -3 {
                    if h < 32 {
                        95
                    } else {
                        99
                    }
                } else if z >= -8 {
                    89
                } else {
                    75
                }
            } else {
                0
            }
        }
        2 => {
            let k = (z as f32 + 0.5).abs();
            if k < 6. && d < if k < 2. { 2.6 } else { 1. } {
                match z {
                    -4 | 3 => 11,
                    -6..=-5 => 29,
                    -3..=0 => 59,
                    _ => 81,
                }
            } else if k >= 6. && k < 10. && d < 1. {
                if k > 8. && x == y {
                    0
                } else if k > 9. {
                    101
                } else if k > 7. {
                    99
                } else {
                    75
                }
            } else {
                0
            }
        }
        3 if d + (z as f32 + 0.5).powi(2) < 19. => {
            if h < 17 {
                95
            } else if h < 40 {
                89
            } else {
                75
            }
        }
        4 => 88,
        5 => 1,
        _ => 0,
    }
}
pub(super) fn build(l: usize) -> Mesh {
    let mut mesh = Mesh::default();
    let step = 1 << l;
    for i in 0..N {
        let step = if i >= 4 { 1 } else { step };
        let (lo, hi) = match i {
            0 => ([-8, -8, -8], [8, 8, 16]),
            1 => ([-8, -8, -20], [8, 8, 12]),
            2 => ([-4, -4, -12], [4, 4, 12]),
            3 => ([-8, -8, -8], [8, 8, 8]),
            _ => ([-1, -1, -1], [1, 1, 1]),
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
                    let id = field(i, x, y, z);
                    if id == 0 {
                        continue;
                    }
                    let p = g.index(std::array::from_fn(|k| {
                        (([x, y, z][k] - lo[k]) / step) as usize
                    }));
                    if g.vox[p] == 0 || id == 1 {
                        g.vox[p] = id;
                    }
                }
            }
        }
        let first = mesh.vertices.len();
        let start = mesh.indices.len() as u32;
        g.greedy(&mut mesh);
        // Keep the rod cross-section thin even when the coarse grid spans both sides of the axis.
        if i == 2 {
            for v in &mut mesh.vertices[first..] {
                let width = [0.78, 0.5, 0.26][l];
                v.pos[0] *= width;
                v.pos[1] *= width;
            }
        }
        mesh.spans.push(start..mesh.indices.len() as u32);
    }
    mesh.compact_vertices();
    mesh
}
