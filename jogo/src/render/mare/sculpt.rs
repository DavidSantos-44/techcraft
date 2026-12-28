use super::{
    super::carving::{Grid, Mesh},
    N,
};
fn field(i: usize, x: i32, y: i32, z: i32, l: usize) -> u8 {
    let a = x.max(-x - 1);
    let b = y.max(-y - 1);
    let h = ((x * 743 ^ y * 157 ^ z * 991) as u32).wrapping_mul(2654435761) >> 24;
    let skin = if l == 0 {
        [16, 16, 18, 18, 18, 20, 20, 17][h as usize % 8]
    } else {
        18
    };
    let pigment = if h < 5 && l < 2 { 33 } else { skin };
    match i {
        0 => {
            if !(0..35).contains(&z) {
                return 0;
            }
            let layer = (z * 15 / 35) as usize;
            let r = [13, 12, 12, 12, 11, 11, 10, 10, 9, 8, 7, 6, 5, 4, 2][layer];
            let ridge = a == 0 && b == r && z > 3;
            if ridge {
                return 29;
            }
            if a >= r || b >= r || a + b > r * 3 / 2 {
                return 0;
            }
            if z == 0 {
                7
            } else {
                pigment
            }
        }
        1 => {
            if (4..11).contains(&a) && (9..12).contains(&y) && (-4..3).contains(&z) {
                return if (6..9).contains(&a) && (-2..1).contains(&z) {
                    2
                } else {
                    50
                };
            }
            if !(-8..8).contains(&z) || a > 10 || b > 10 || a + b > 17 {
                return 0;
            }
            pigment
        }
        _ => {
            if !(-8..1).contains(&z) {
                return 0;
            }
            let r = if i < 5 { 2 } else { 1 };
            if l < 2 && x == -r - 1 && b < 1 && matches!(z, -2 | -3 | -6 | -7) {
                return 43;
            }
            if a >= r || b >= r {
                return 0;
            }
            if l == 2 {
                18
            } else if h < 9 {
                33
            } else {
                skin
            }
        }
    }
}
pub(super) fn build(l: usize) -> Mesh {
    let mut mesh = Mesh::default();
    let step = 1 << l;
    for i in 0..N {
        let lo = [-16, -16, -12];
        let hi = [16, 16, 40];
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
                    if g.vox[p] == 0 || (g.vox[p] != 2 && matches!(id, 2 | 50 | 43)) {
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
