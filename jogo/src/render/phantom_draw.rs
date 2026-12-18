//! Modelo articulado provisório de QA. Usa apenas a folha local, com
//! UV em pixels da grade 64². Asa e cauda não ampliam a caixa de combate.
use super::{App, GpuVertex, Vec3};
use crate::phantom_flight::{Flight, Phase};

pub(super) const ROOT_ENV: &str = "TECHCRAFT_QA_PHANTOM_ROOT";
pub(super) const VERTICES: usize = 7 * 36;

#[derive(Clone, Copy)]
struct BoxPart {
    min: Vec3,
    max: Vec3,
    pivot: Vec3,
    roll: f32,
    pitch: f32,
    /// U,V de origem do desdobramento, largura, altura, profundidade.
    uv: [u8; 5],
    mirror: bool,
}

fn part(
    min: [f32; 3],
    max: [f32; 3],
    pivot: Vec3,
    roll: f32,
    pitch: f32,
    uv: [u8; 5],
    mirror: bool,
) -> BoxPart {
    let v = |[x, y, z]: [f32; 3]| Vec3::new(x, y, z);
    BoxPart {
        min: v(min),
        max: v(max),
        pivot,
        roll,
        pitch,
        uv,
        mirror,
    }
}

fn rotate_z(v: Vec3, t: f32) -> Vec3 {
    let (s, c) = t.sin_cos();
    Vec3::new(c * v.x - s * v.y, s * v.x + c * v.y, v.z)
}
fn rotate_x(v: Vec3, t: f32) -> Vec3 {
    let (s, c) = t.sin_cos();
    Vec3::new(v.x, c * v.y - s * v.z, s * v.y + c * v.z)
}
fn rotate_y(v: Vec3, t: f32) -> Vec3 {
    let (s, c) = t.sin_cos();
    Vec3::new(c * v.x + s * v.z, v.y, c * v.z - s * v.x)
}

fn append(out: &mut Vec<GpuVertex>, flight: &Flight, time: f32, tile: u32, light: [f32; 2]) {
    let flight_direction = flight.velocity;
    let yaw = if flight_direction.length() > 0.01 {
        (-flight_direction.x).atan2(-flight_direction.z)
    } else {
        0.
    };
    let pitch = flight_direction
        .y
        .atan2((flight_direction.x.powi(2) + flight_direction.z.powi(2)).sqrt())
        .clamp(-0.8, 0.8);
    let phase = if time.is_finite() {
        time.rem_euclid(16.)
    } else {
        0.
    };
    let dive = flight.phase == Phase::Swoop;
    let flap = (phase * 8.0).sin() * (if dive { 0.16 } else { 0.48 });
    let tail = 0.16 * (phase * 8.0 - 0.7).sin();
    let v = Vec3::new;
    let parts = [
        part(
            [-0.20, -0.10, -0.21],
            [0.20, 0.10, 0.37],
            Vec3::ZERO,
            0.,
            0.,
            [0, 8, 5, 3, 9],
            false,
        ),
        part(
            [-0.16, -0.09, -0.46],
            [0.16, 0.12, -0.19],
            Vec3::ZERO,
            0.,
            0.,
            [0, 0, 3, 2, 2],
            false,
        ),
        part(
            [-0.08, -0.05, 0.33],
            [0.08, 0.04, 0.82],
            v(0., 0., 0.33),
            0.,
            tail,
            [3, 20, 3, 2, 6],
            false,
        ),
        part(
            [0.16, -0.035, -0.18],
            [0.78, 0.04, 0.32],
            v(0.16, 0., 0.04),
            flap,
            0.,
            [23, 12, 6, 1, 8],
            false,
        ),
        part(
            [-0.78, -0.035, -0.18],
            [-0.16, 0.04, 0.32],
            v(-0.16, 0., 0.04),
            -flap,
            0.,
            [23, 12, 6, 1, 8],
            true,
        ),
        part(
            [0.77, -0.02, -0.08],
            [1.23, 0.035, 0.35],
            v(0.77, 0., 0.04),
            0.6 * flap - 0.12,
            0.,
            [16, 24, 6, 1, 7],
            false,
        ),
        part(
            [-1.23, -0.02, -0.08],
            [-0.77, 0.035, 0.35],
            v(-0.77, 0., 0.04),
            -0.6 * flap + 0.12,
            0.,
            [16, 24, 6, 1, 7],
            true,
        ),
    ];
    for (i, p) in parts.into_iter().enumerate() {
        // A ponta acompanha a articulação da raiz, não solta quando bate.
        let root = match i {
            5 => Some((v(0.16, 0., 0.04), flap)),
            6 => Some((v(-0.16, 0., 0.04), -flap)),
            _ => None,
        };
        for_box(out, p, tile, light, |q, normal| {
            let q = if normal { q } else { q - p.pivot };
            let q = rotate_x(rotate_z(q, p.roll), p.pitch);
            let q = if normal { q } else { q + p.pivot };
            let q = match root {
                Some((pivot, t)) if !normal => rotate_z(q - pivot, t) + pivot,
                Some((_, t)) => rotate_z(q, t),
                None => q,
            };
            let aligned = rotate_y(rotate_x(q, pitch), yaw);
            if normal {
                aligned
            } else {
                aligned + flight.center
            }
        });
    }
}

fn for_box(
    out: &mut Vec<GpuVertex>,
    p: BoxPart,
    tile: u32,
    light: [f32; 2],
    pose: impl Fn(Vec3, bool) -> Vec3,
) {
    let [u, v, w, h, d] = p.uv.map(f32::from);
    let (x0, y0, z0) = (p.min.x, p.min.y, p.min.z);
    let (x1, y1, z1) = (p.max.x, p.max.y, p.max.z);
    let c = [
        Vec3::new(x0, y0, z0),
        Vec3::new(x1, y0, z0),
        Vec3::new(x0, y1, z0),
        Vec3::new(x1, y1, z0),
        Vec3::new(x0, y0, z1),
        Vec3::new(x1, y0, z1),
        Vec3::new(x0, y1, z1),
        Vec3::new(x1, y1, z1),
    ];
    for (idx, [left, top, right, bottom], shade) in [
        ([2, 6, 7, 3], [u + d, v, u + d + w, v + d], 1.0),
        ([0, 1, 5, 4], [u + d + w, v, u + d + 2. * w, v + d], 0.62),
        ([0, 2, 3, 1], [u + d, v + d, u + d + w, v + d + h], 0.90),
        (
            [5, 7, 6, 4],
            [u + 2. * d + w, v + d, u + 2. * d + 2. * w, v + d + h],
            0.83,
        ),
        ([4, 6, 2, 0], [u, v + d, u + d, v + d + h], 0.80),
        (
            [1, 3, 7, 5],
            [u + d + w, v + d, u + 2. * d + w, v + d + h],
            0.73,
        ),
    ] {
        let [a, b, c, d] = idx.map(|i| c[i]);
        let n = pose((b - a).cross(c - a).normalized(), true);
        let l = left + 0.25;
        let r = right - 0.25;
        let t = top + 0.25;
        let btm = bottom - 0.25;
        let uvs = [[l, btm], [l, t], [r, t], [r, btm]];
        for i in [0usize, 1, 2, 0, 2, 3] {
            let q = pose([a, b, c, d][i], false);
            let [mut s, t] = uvs[i];
            if p.mirror {
                s = l + r - s;
            }
            out.push(GpuVertex {
                position: [q.x, q.y, q.z],
                normal: [n.x, n.y, n.z],
                color: [shade, shade, shade, 1.],
                uv: [s / 64., t / 64.],
                tile,
                light,
            });
        }
    }
}

impl App {
    pub(super) fn append_phantom_qa_vertices(&self, out: &mut Vec<GpuVertex>, time: f32) {
        let Some(encounter) = self.phantom_qa.as_ref() else {
            return;
        };
        let Some(tile) = self.gfx.as_ref().and_then(|gfx| gfx.phantom_tile) else {
            return;
        };
        let Some(flight) = encounter.visible_flight(&self.world) else {
            return;
        };
        let diff = flight.center - self.player.pos;
        if diff.dot(diff) <= 64. * 64. {
            append(out, flight, time, tile, self.light_at(flight.center));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chunk::{Chunk, ChunkPos};
    use crate::world::World;

    fn blank_png(alpha: u8) -> Vec<u8> {
        fn chunk(out: &mut Vec<u8>, kind: [u8; 4], bytes: &[u8]) {
            out.extend((bytes.len() as u32).to_be_bytes());
            let start = out.len();
            out.extend(kind);
            out.extend(bytes);
            out.extend(crate::texpack::crc32(&out[start..]).to_be_bytes());
        }
        let mut out = vec![137, 80, 78, 71, 13, 10, 26, 10];
        chunk(
            &mut out,
            *b"IHDR",
            &[0, 0, 0, 64, 0, 0, 0, 64, 8, 6, 0, 0, 0],
        );
        let len: u16 = 64 * (1 + 64 * 4);
        let mut z = vec![0x78, 1, 1];
        z.extend(len.to_le_bytes());
        z.extend((!len).to_le_bytes());
        for _ in 0..64 {
            z.push(0);
            for _ in 0..64 {
                z.extend([34, 65, 125, alpha]);
            }
        }
        let (a, b) = z[7..].iter().fold((1u32, 0u32), |(a, b), &n| {
            let a = (a + u32::from(n)) % 65521;
            (a, (b + a) % 65521)
        });
        z.extend(((b << 16) | a).to_be_bytes());
        chunk(&mut out, *b"IDAT", &z);
        chunk(&mut out, *b"IEND", &[]);
        out
    }

    #[test]
    fn folha_local_vazia_ou_ausente_nao_habilita_tile() {
        let root =
            std::env::temp_dir().join(format!("techcraft-phantom-uv-{}", std::process::id()));
        let path = root.join("assets/minecraft/textures/entity/phantom.png");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        assert!(crate::texpack::load_local_phantom_sheet(&root).is_err());
        std::fs::write(&path, blank_png(0)).unwrap();
        assert!(crate::texpack::load_local_phantom_sheet(&root).is_err());
        std::fs::write(&path, blank_png(255)).unwrap();
        let img = crate::texpack::load_local_phantom_sheet(&root).unwrap();
        assert_eq!(img.pixel(7, 19), [34, 65, 125, 255]);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn asa_articulada_tem_uv_e_frente_sem_alterar_caixa_de_combate() {
        let mut world = World::new(1);
        world.insert_chunk(Chunk::new(ChunkPos::new(0, 0)));
        let mut flight = Flight::new(&world, Vec3::new(8., 120., 8.), 0).unwrap();
        flight.velocity = Vec3::new(1., -0.75, -0.4);
        let body = flight.bounds();
        let build = |time| {
            let mut verts = Vec::new();
            append(&mut verts, &flight, time, 500, [0.2, 0.9]);
            verts
        };
        let a = build(0.);
        let b = build(0.18);
        let xyz = |[x, y, z]: [f32; 3]| Vec3::new(x, y, z);
        assert_eq!(a.len(), VERTICES);
        assert_eq!(a[0].position, b[0].position);
        assert_ne!(a[36 * 4 + 2].position, b[36 * 4 + 2].position);
        assert_eq!(flight.bounds(), body);
        for t in b.chunks_exact(3) {
            let cross = (xyz(t[1].position) - xyz(t[0].position))
                .cross(xyz(t[2].position) - xyz(t[0].position));
            assert!(cross.dot(xyz(t[0].normal)) > 0.000001);
            assert!(t.iter().all(|v| v.tile == 500
                && v.light == [0.2, 0.9]
                && v.uv.into_iter().all(|u| u > 0. && u < 1.)));
        }
    }
}
