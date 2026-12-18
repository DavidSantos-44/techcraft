//! Estandarte decorativo de parede da cidade opt-in. Preparação local
//! no carregamento, sem leitura de texturas ou construção de malha por frame.
use super::{GpuVertex, IVec3, Vec3, World};
use crate::chunk::ChunkPos;
use crate::end_city::{BannerDescriptor, BannerOrientation};
use crate::texpack::banner::bake_from_local;
use crate::texpack::Image;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

pub(super) const MAX_TILES: u32 = 16;

#[derive(Default)]
pub(super) struct BannerScene {
    banners: Vec<WallBanner>,
}

struct WallBanner {
    at: IVec3,
    support: IVec3,
    owner: ChunkPos,
    anchor: ChunkPos,
    center: Vec3,
    vertices: Vec<GpuVertex>,
}

fn direction(orientation: BannerOrientation) -> Option<IVec3> {
    use BannerOrientation::*;
    Some(match orientation {
        North => IVec3::new(0, 0, -1),
        East => IVec3::new(1, 0, 0),
        South => IVec3::new(0, 0, 1),
        West => IVec3::new(-1, 0, 0),
        Standing(_) => return None,
    })
}

impl BannerScene {
    pub(super) fn load<'a>(
        path: &Path,
        items: impl Iterator<Item = (IVec3, &'a BannerDescriptor)>,
        first_tile: u32,
        limit: u32,
        mut upload: impl FnMut(u32, &[u8]),
    ) -> Result<Self, String> {
        let entries: Vec<_> = items
            .filter_map(|(at, d)| direction(d.orientation).map(|normal| (at, d, normal)))
            .collect();
        if entries.is_empty() || limit == 0 {
            return Ok(Self::default());
        }
        let layouts: Vec<_> = entries
            .iter()
            .map(|(_, d, _)| (d.block.as_str(), &d.layers))
            .collect();
        let baked = bake_from_local(path, &layouts)?;
        let mut slots = HashMap::new();
        let mut banners = Vec::new();
        for ((at, _, normal), sheet) in entries.into_iter().zip(&baked) {
            let Ok(sheet) = sheet else {
                continue;
            };
            // A folha da geometria usa UVs 64x64. Pacotes 2x mantêm a
            // mesma divisão das faces, máscaras com outro layout não.
            if sheet.width != sheet.height || !matches!(sheet.width, 64 | 128) {
                continue;
            }
            let key = Arc::as_ptr(sheet);
            let tile = if let Some(&tile) = slots.get(&key) {
                tile
            } else {
                if slots.len() as u32 >= limit.min(MAX_TILES) {
                    continue;
                }
                let tile = first_tile + slots.len() as u32;
                let Image { rgba, .. } = sheet.scaled_nearest(64, 64);
                upload(tile, &rgba);
                slots.insert(key, tile);
                tile
            };
            banners.push(WallBanner::new(at, normal, tile));
        }
        Ok(Self { banners })
    }

    pub(super) fn len(&self) -> usize {
        self.banners.len()
    }

    pub(super) fn append_visible(
        &self,
        world: &World,
        eye: Vec3,
        out: &mut Vec<GpuVertex>,
        sample_light: impl Fn(Vec3) -> [f32; 2],
    ) {
        if self.banners.is_empty() || world.dimension != crate::dimension::Dimension::Final {
            return;
        }
        for banner in &self.banners {
            let diff = eye - banner.center;
            if diff.dot(diff) > 48.0 * 48.0 || !banner.visible(world) {
                continue;
            }
            let light = sample_light(banner.center);
            out.extend(banner.vertices.iter().copied().map(|mut v| {
                v.light = light;
                v
            }));
        }
    }
}

impl WallBanner {
    fn new(at: IVec3, direction: IVec3, tile: u32) -> Self {
        let support = IVec3::new(at.x - direction.x, at.y, at.z - direction.z);
        let normal = Vec3::new(direction.x as f32, 0.0, direction.z as f32);
        let up = Vec3::new(0., 1., 0.);
        let right = up.cross(normal);
        let center =
            Vec3::new(at.x as f32 + 0.5, at.y as f32 + 0.88, at.z as f32 + 0.5) - normal * 0.40;
        let mut vertices = Vec::with_capacity(36);
        // Art for the front/back and edge of the 20x40 cloth on the sheet.
        add_quad(
            &mut vertices,
            center,
            right,
            up,
            normal,
            tile,
            [1, 1, 21, 41],
            0.0,
        );
        add_quad(
            &mut vertices,
            center - normal * 0.025,
            right * (-1.),
            up,
            normal * (-1.),
            tile,
            [22, 1, 42, 41],
            0.0,
        );
        // A barra usa a segunda faixa da mesma folha, não o tile de pano.
        add_quad(
            &mut vertices,
            center + up * 0.035 + normal * 0.025,
            right,
            up,
            normal,
            tile,
            [2, 44, 22, 46],
            0.085,
        );
        add_quad(
            &mut vertices,
            center + up * 0.035 - normal * 0.05,
            right * (-1.),
            up,
            normal * (-1.),
            tile,
            [24, 44, 44, 46],
            0.085,
        );
        Self {
            at,
            support,
            owner: ChunkPos::from_world(at.x, at.z),
            anchor: ChunkPos::from_world(support.x, support.z),
            center,
            vertices,
        }
    }

    fn visible(&self, world: &World) -> bool {
        if world.chunk(self.owner).is_none()
            || world.chunk(self.anchor).is_none()
            || !world.get_block(self.at).is_air()
        {
            return false;
        }
        let block = world.get_block(self.support);
        world.registry.get(block).solid && crate::block::is_full_cube(block)
    }
}

fn add_quad(
    out: &mut Vec<GpuVertex>,
    top: Vec3,
    right: Vec3,
    up: Vec3,
    normal: Vec3,
    tile: u32,
    [x0, y0, x1, y1]: [u8; 4],
    bar_height: f32,
) {
    let (half, height) = if bar_height > 0.0 {
        (0.36, bar_height)
    } else {
        (0.34, 1.26)
    };
    let left = top - right * half;
    let right = top + right * half;
    let points = [left - up * height, right - up * height, right, left];
    let uv = [[x0, y1], [x1, y1], [x1, y0], [x0, y0]]
        .map(|[x, y]| [f32::from(x) / 64., f32::from(y) / 64.]);
    for i in [0usize, 1, 2, 0, 2, 3] {
        let p = points[i];
        out.push(GpuVertex {
            position: [p.x, p.y, p.z],
            normal: [normal.x, normal.y, normal.z],
            color: [1.; 4],
            uv: uv[i],
            tile,
            light: [0.; 2],
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::{AIR, PURPUR_BLOCK};
    use crate::dimension::Dimension;
    use crate::vanilla_structure::{BannerLayer, BannerLayers};

    fn png() -> Vec<u8> {
        // PNG RGBA branco, 64², bloco deflate stored; sem recursos externos.
        fn chunk(out: &mut Vec<u8>, kind: [u8; 4], bytes: &[u8]) {
            out.extend((bytes.len() as u32).to_be_bytes());
            let start = out.len();
            out.extend(kind);
            out.extend(bytes);
            out.extend(crate::texpack::crc32(&out[start..]).to_be_bytes());
        }
        let mut png = vec![137, 80, 78, 71, 13, 10, 26, 10];
        chunk(
            &mut png,
            *b"IHDR",
            &[0, 0, 0, 64, 0, 0, 0, 64, 8, 6, 0, 0, 0],
        );
        let len = 64 * (64 * 4 + 1);
        let mut zlib = vec![0x78, 1, 1];
        zlib.extend((len as u16).to_le_bytes());
        zlib.extend((!(len as u16)).to_le_bytes());
        for _ in 0..64 {
            zlib.push(0);
            zlib.extend([255; 64 * 4]);
        }
        let (a, b) = zlib[7..].iter().fold((1u32, 0u32), |(a, b), &n| {
            let a = (a + u32::from(n)) % 65521;
            (a, (b + a) % 65521)
        });
        zlib.extend(((b << 16) | a).to_be_bytes());
        chunk(&mut png, *b"IDAT", &zlib);
        chunk(&mut png, *b"IEND", &[]);
        png
    }

    #[test]
    fn cache_usa_uma_folha_para_duas_rotacoes_e_respeita_apoio_na_costura() {
        let root =
            std::env::temp_dir().join(format!("techcraft-banner-wall-{}", std::process::id()));
        let entity = root.join("assets/minecraft/textures/entity");
        std::fs::create_dir_all(entity.join("banner")).unwrap();
        let file = png();
        for p in [
            "banner_base.png",
            "banner/base.png",
            "banner/stripe_top.png",
        ] {
            std::fs::write(entity.join(p), &file).unwrap();
        }
        let d = |orientation| BannerDescriptor {
            block: "minecraft:magenta_wall_banner".into(),
            orientation,
            layers: BannerLayers::Layers(Box::new([BannerLayer::Modern {
                pattern: "minecraft:stripe_top".into(),
                color: "black".into(),
            }])),
        };
        let a = d(BannerOrientation::West);
        let b = d(BannerOrientation::East);
        let mut missing = d(BannerOrientation::South);
        missing.layers = BannerLayers::Missing;
        let at = IVec3::new(-1, 200, -17);
        let at2 = IVec3::new(0, 200, -15);
        let mut uploads = Vec::new();
        let scene = BannerScene::load(
            &root,
            [(at, &a), (at2, &b), (at2, &missing)].into_iter(),
            400,
            1,
            |tile, data| {
                uploads.push(tile);
                assert_eq!(data.len(), 64 * 64 * 4);
                assert_eq!(&data[..4], &[29, 29, 33, 255]);
            },
        )
        .unwrap();
        std::fs::remove_dir_all(root).unwrap();
        assert_eq!(uploads, vec![400]);
        assert_eq!(scene.len(), 2);
        assert_eq!(scene.banners[0].support, IVec3::new(0, 200, -17));
        assert_ne!(scene.banners[0].owner, scene.banners[0].anchor);
        assert_eq!(scene.banners[0].vertices[0].normal, [-1., 0., 0.]);
        assert_eq!(scene.banners[1].vertices[0].normal, [1., 0., 0.]);
        let mut world = World::new_dimension(4, Dimension::Final);
        let mut out = Vec::new();
        let eye = Vec3::new(-1., 200., -17.);
        let support = scene.banners[0].support;
        world.set_block(support, PURPUR_BLOCK);
        scene.append_visible(&world, eye, &mut out, |_| panic!("sem o chunk dono"));
        assert!(out.is_empty());
        world.ensure_chunk(scene.banners[0].owner);
        scene.append_visible(&world, eye, &mut out, |_| [0.5, 0.7]);
        assert_eq!(out.len(), 24);
        assert!(out.iter().all(|v| v.tile == 400 && v.light == [0.5, 0.7]));
        // A face frontal aponta para o normal e usa só a região de pano.
        let xyz = |v: &GpuVertex| {
            let [x, y, z] = v.position;
            Vec3::new(x, y, z)
        };
        assert!(
            (xyz(&out[1]) - xyz(&out[0]))
                .cross(xyz(&out[2]) - xyz(&out[0]))
                .x
                < 0.
        );
        assert_eq!(out[0].uv, [1. / 64., 41. / 64.]);
        world.set_block(at, PURPUR_BLOCK);
        out.clear();
        scene.append_visible(&world, eye, &mut out, |_| panic!("célula ocupada"));
        assert!(out.is_empty());
        world.set_block(at, AIR);
        world.set_block(support, AIR);
        scene.append_visible(&world, eye, &mut out, |_| panic!("apoio quebrado"));
        assert!(out.is_empty());
    }
}
