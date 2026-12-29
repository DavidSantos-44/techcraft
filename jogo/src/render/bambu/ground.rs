// Extremes of each vertical column are sufficient for any linear transform.
// Build once from near geometry. Raised paws must not sink during a roll.
use super::*;
use std::sync::OnceLock;
const STEPS: usize = 128;
static OFFSETS: OnceLock<[[f32; STEPS + 1]; 4]> = OnceLock::new();
pub(super) fn init(mesh: &super::super::carving::Mesh) {
    OFFSETS.get_or_init(|| {
        let mut extremes = Vec::new();
        for (i, range) in mesh.spans.iter().take(10).enumerate() {
            let mut columns = std::collections::BTreeMap::new();
            for &j in &mesh.indices[range.start as usize..range.end as usize] {
                let [x, y, z] = mesh.vertices[j as usize].pos;
                let pair = columns.entry((x.to_bits(), y.to_bits())).or_insert((z, z));
                pair.0 = pair.0.min(z);
                pair.1 = pair.1.max(z);
            }
            for ((x, y), (lo, hi)) in columns {
                for z in [lo, hi] {
                    extremes.push((i, [f32::from_bits(x), f32::from_bits(y), z]));
                }
            }
        }
        let mut frame = Frame::default();
        std::array::from_fn(|which| {
            std::array::from_fn(|n| {
                frame.clear();
                let phase = n as f32 / STEPS as f32;
                let mut m = Motion {
                    baby: which % 2 == 1,
                    ..Default::default()
                };
                if which < 2 {
                    m.roll = phase
                } else {
                    m.sleep = phase
                }
                frame.pose(Vec3::ZERO, 0., [1., 0.], 0, m);
                let mut bottom = f32::MAX;
                for &(i, [x, y, z]) in &extremes {
                    let part = &frame.items[CAP * i];
                    bottom = bottom.min(
                        part.origin[1]
                            + x * part.basis[0][1]
                            + y * part.basis[1][1]
                            + z * part.basis[2][1],
                    );
                }
                -bottom
            })
        })
    });
}
pub(super) fn offset(m: Motion) -> f32 {
    let Some(all) = OFFSETS.get() else { return 0. };
    let (index, t) = if m.sleep > 0.001 {
        (2, m.sleep)
    } else if m.roll > 0. {
        (0, m.roll)
    } else {
        return 0.;
    };
    let samples = &all[index + m.baby as usize];
    let x = t.clamp(0., 1.) * STEPS as f32;
    let i = (x as usize).min(STEPS - 1);
    samples[i] + (samples[i + 1] - samples[i]) * (x - i as f32)
}
