//! Integer coordinates relative to the common pivot, +Y faces the player.
use super::super::carving::{Grid, Mesh};
use super::{N, V};
fn paint(i: usize, x: i32, y: i32, z: i32) -> u8 {
    let a = x.max(-x - 1);
    let b = y.max(-y - 1);
    let d = a.max(b);
    let n = ((x * 271 + y * 313 + z * 727) as u32).wrapping_mul(2654435761) >> 24;
    if i == 6 {
        if x.abs() > 13 || y.abs() > 13 || z.abs() > 13 {
            return 0;
        }
        let heat =
            (x as f32 * 0.52 + z as f32 * 0.22).sin() + (y as f32 * 0.65 - z as f32 * 0.61).cos();
        return if n < 11 {
            51
        } else if heat > 1.62 {
            9
        } else if heat < -1.15 {
            65
        } else if heat < 0.2 {
            58
        } else {
            45
        };
    }
    if i == 0
        && y == 15
        && (((5..=11).contains(&a) && (6..=12).contains(&z)) || (a <= 8 && (2..=4).contains(&z)))
    {
        return 1;
    }
    if i == 1 && d >= 15 {
        return 0;
    }
    if (d == 15 && z == 15 && n < 60) || (a == 15 && b == 15 && n < 110) {
        return 0;
    }
    let (u, v) = if z == 15 || z == -16 {
        (x, y)
    } else if b >= a {
        (x, z)
    } else {
        (y, z)
    };
    let (u, v) = (u as f32, v as f32);
    let fissure = (u + 2.1 * (v * 0.44).sin() + 1.3 * (v * 0.8).cos() + v * 0.36).rem_euclid(14.);
    let cross = (v + 2.6 * (u * 0.38).cos() + u * 0.34).rem_euclid(19.);
    let k = fissure.min(14. - fissure).min(cross.min(19. - cross)) + n as f32 * 0.003;
    if k < 0.24 {
        return 64;
    }
    if k < 0.86 {
        return 57;
    }
    if k < 1.32 {
        return 34;
    }
    if n < 15 {
        22
    } else if n < 100 {
        12
    } else {
        4 + (n % 2) as u8
    }
}
pub(super) fn build(l: usize) -> Mesh {
    let mut mesh = Mesh::default();
    let step = 1 << l;
    for i in 0..N {
        let start = mesh.indices.len() as u32;
        if i >= 7 {
            mesh.block(V(0., 0., 0.), V(1., 1., 1.), if i == 7 { 58 } else { 70 });
        } else if l != 2 || i == 0 {
            let dim = [(32 / step) as usize; 3];
            let mut g = Grid {
                lo: [-16; 3],
                step,
                dim,
                vox: vec![0; dim.iter().product()],
            };
            for z in -16..16 {
                for y in -16..16 {
                    for x in -16..16 {
                        let part = if z >= 2 {
                            0
                        } else if z >= -6 {
                            1
                        } else {
                            2 + (x >= 0) as usize + 2 * (y < 0) as usize
                        };
                        if l != 2 && i != 6 && part != i {
                            continue;
                        }
                        let id = paint(i, x, y, z);
                        if id == 0 {
                            continue;
                        }
                        let idx = g.index([x, y, z].map(|a| ((a + 16) / step) as usize));
                        let old = g.vox[idx];
                        if old == 0
                            || id == 1
                            || (old != 1
                                && id >= 29
                                && old < 29
                                && (l < 2 || x % 2 == 0 && z % 2 == 0))
                        {
                            g.vox[idx] = id;
                        }
                    }
                }
            }
            g.greedy(&mut mesh);
        }
        mesh.spans.push(start..mesh.indices.len() as u32);
    }
    mesh.compact_vertices();
    mesh
}
