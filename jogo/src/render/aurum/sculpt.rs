//! Coordinates in 1/32 blocks, relative to each joint. Material indices address the original swatches.
use super::super::carving::{Grid, Mesh};
use super::N;
fn field(i: usize, x: i32, y: i32, z: i32, l: usize) -> u8 {
    let a = x.max(-1 - x);
    let b = y.max(-1 - y);
    let hash = ((x * 509 + y * 131 + z * 337) as u32).wrapping_mul(2654435761);
    let n = ((hash ^ (hash >> 14)) % 100) as u8;
    // Percentage of dark and light flecks per material group, tuned for the mesh budget.
    let grain = match i {
        0 => 28,
        2..=9 => 27,
        10..=13 => 29,
        14..=17 => 19,
        _ => 30,
    };
    let tint = |base, mid, high| {
        if n < grain {
            mid
        } else if n > 99 - grain {
            high
        } else {
            base
        }
    };
    let skin = tint(70, 61, 79);
    let gold = tint(74, 57, 87);
    let hide = tint(16, 12, 21);
    let f = |lo, hi| z >= lo && z < hi;
    match i {
        0 => {
            if a >= 9 && a <= 14 && b <= 2 {
                let tip = if x < 0 {
                    15 - (a - 9)
                } else {
                    11 - 2 * (a - 9)
                };
                if z <= tip && z >= tip - 6 {
                    return if y >= 1 && z < tip - 1 {
                        tint(49, 53, 62)
                    } else {
                        skin
                    };
                }
            }
            if a < 4 && b < 4 && (z == 15 || z == 16 && n < 36) {
                return tint(43, 37, 49);
            }
            if l < 2 && a >= 5 && a <= 6 && y >= 9 && y <= 12 && f(2, 7) && (z <= 3 || a == 6) {
                return 84;
            }
            if a < 5 && y >= 8 && y <= 13 && f(2, 8) {
                return if y == 13 && (2..4).contains(&a) && f(4, 7) {
                    4
                } else {
                    tint(62, 53, 77)
                };
            }
            if a < 10 && b < 9 && f(0, 15) && ((a < 9 || b < 8) && (z != 14 || a < 9)) {
                if y >= 8 && z >= 9 && z < 11 && (4..=6).contains(&a) {
                    return if x >= 0 || a == 4 { 85 } else { 1 };
                }
                if l < 2 && x >= 2 && x <= 8 && y >= 8 && (z - x - 4).abs() <= 1 {
                    return 40;
                }
                if y == 8 && z == 11 && a >= 3 && a < 8 {
                    return 37;
                }
                return skin;
            }
        }
        1 => {
            if a < 10 && b < 6 && f(-4, 21) {
                if f(1, 6) {
                    return if y >= 5 && a <= 3 && (a == 3 || z == 1 || z == 5) {
                        gold
                    } else {
                        4
                    };
                }
                if z < 1 && a % 3 == 0 && z < -1 {
                    return 0;
                }
                if z >= 16 && a >= 6 {
                    return tint(30, 25, 16);
                }
                if z >= 9 && y >= 5 && a < 2 + (z - 9) / 3 {
                    return skin;
                }
                return hide;
            }
            if a < 12 && b < 6 && a >= 8 && f(16, 22) && z >= 16 + a % 3 {
                return tint(25, 30, 21);
            }
        }
        2..=5 => {
            if a < 3 && b < 3 && f(-12, 1) {
                if i % 2 == 0 && z >= -4 {
                    return hide;
                }
                if l < 2 && i % 2 == 1 && f(-8, -5) {
                    return gold;
                }
                return skin;
            }
        }
        6..=9 => {
            if a < 4 && b < 4 && f(-13, 1) {
                if i % 2 == 0 && z > -5 {
                    return hide;
                }
                if i % 2 == 1 {
                    if z < -10 {
                        return tint(7, 5, 10);
                    }
                    if z < -9 && l < 2 {
                        return gold;
                    }
                }
                return skin;
            }
        }
        10 => {
            if a < 1 && b < 2 && f(-13, -4) {
                return tint(24, 28, 31);
            }
            if a < 2 && b < 5 && f(-15, -13) {
                return gold;
            }
            if a < 1 && b < 3 && f(-33, -15) && b <= z + 33 {
                return if b == 2 { 89 } else { gold };
            }
        }
        11 => {
            if a < 1 && b < 2 && f(-23, 0) {
                return tint(24, 28, 31);
            }
            if a < 12 && b < 1 && (z + 18 - a / 4).abs() <= 1 {
                return 30;
            }
            if a < 12 && y == 0 && z == -11 - a / 3 {
                return 71;
            }
            if a < 1 && y == 2 && f(-24, -8) {
                return 59;
            }
        }
        12 => {
            if a < 1 && b < 2 && f(-30, -3) {
                return tint(26, 29, 32);
            }
            if a < 2 && f(-31, -20) && y >= -4 && y <= 9 && (y < 6 || z < -21) {
                return if y >= 8 { 89 } else { gold };
            }
        }
        13 => {
            if x >= -8 && x < 2 && b < 2 && f(-14, -9) {
                return gold;
            }
        }
        14 => {
            if a < 11 && b < 10 && f(5, 17) && (z >= 15 || a >= 10 || y < -9 || z >= 13 && y >= 9) {
                return gold;
            }
        }
        15 => {
            if a < 11 && b < 7 && f(7, 20) && (a == 10 || b == 6) && !(y > 0 && a < 3 && z >= 17) {
                return gold;
            }
        }
        16 | 17 => {
            if a < 5 && b < 5 && f(-13, -5) && (a == 4 || b == 4) {
                return gold;
            }
        }
        18 => {
            if a < 10 && y == 6 && (z - x * 2 / 3 - 13).abs() <= 1 {
                return gold;
            }
        }
        19 | 20 => {
            if a < 4 && b < 4 && f(-10, -3) && (a == 3 || b == 3) {
                return if z == -7 { gold } else { tint(2, 1, 4) };
            }
        }
        _ => {}
    }
    0
}
pub(super) fn build(l: usize) -> Mesh {
    let mut mesh = Mesh::default();
    let step = 1 << l;
    for i in 0..N {
        let lo = [-16, -12, -36];
        let hi = [16, 16, 24];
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
                    if g.vox[p] == 0 || matches!(id, 1 | 85 | 40 | 84 | 4) {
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
