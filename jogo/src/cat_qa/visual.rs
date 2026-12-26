//! Geometria própria usada pela arena descartável de QA.
use std::path::Path;

#[path = "atlas.rs"]
pub mod atlas;

use super::Cat;
use crate::math::Vec3;
use crate::texpack::Image;

const PARTS: usize = 11;
const FACE_COUNT: usize = PARTS * 6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vertex {
    pub position: Vec3,
    pub normal: Vec3,
    pub uv: [f32; 2],
}

#[derive(Debug, Default)]
pub struct CatMesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u16>,
}

#[derive(Clone, Copy)]
struct Part {
    center: Vec3,
    half: Vec3,
    pitch: f32,
    /// U/V e dimensões da caixa no desdobramento 64×32.
    region: [u8; 5],
}

fn part(center: [f32; 3], half: [f32; 3], pitch: f32, region: [u8; 5]) -> Part {
    let as_vec = |[x, y, z]: [f32; 3]| Vec3::new(x, y, z);
    Part {
        center: as_vec(center),
        half: as_vec(half),
        pitch,
        region,
    }
}

fn pieces(sitting: bool) -> [Part; PARTS] {
    let h = if sitting { 0.47 } else { 0.54 };
    let body = if sitting { 0.30 } else { 0.35 };
    let rump = if sitting { 0.11 } else { 0.23 };
    let rear_y = if sitting { 0.10 } else { 0.135 };
    let fore_y = if sitting { 0.115 } else { 0.14 };
    let hip = if sitting { 0.18 } else { 0.22 };
    [
        part(
            [0., body, 0.03],
            [0.116, 0.24, 0.105],
            if sitting {
                2.04
            } else {
                std::f32::consts::FRAC_PI_2
            },
            [20, 0, 4, 16, 6],
        ),
        part([0., h, -0.25], [0.138, 0.11, 0.138], 0., [0, 0, 5, 4, 5]),
        part(
            [0., h - 0.032, -0.389],
            [0.076, 0.045, 0.047],
            0.,
            [0, 24, 3, 2, 2],
        ),
        part(
            [-0.104, h + 0.108, -0.25],
            [0.028, 0.042, 0.056],
            0.,
            [0, 10, 1, 1, 2],
        ),
        part(
            [0.104, h + 0.108, -0.25],
            [0.028, 0.042, 0.056],
            0.,
            [6, 10, 1, 1, 2],
        ),
        part(
            [-0.074, fore_y, -0.163],
            [0.046, fore_y, 0.046],
            0.,
            [40, 0, 2, 10, 2],
        ),
        part(
            [0.074, fore_y, -0.163],
            [0.046, fore_y, 0.046],
            0.,
            [40, 0, 2, 10, 2],
        ),
        part(
            [-0.079, rear_y, hip],
            [0.05, rear_y, 0.051],
            0.,
            [8, 13, 2, 6, 2],
        ),
        part(
            [0.079, rear_y, hip],
            [0.05, rear_y, 0.051],
            0.,
            [8, 13, 2, 6, 2],
        ),
        part(
            [0., rump, 0.37],
            [0.026, 0.12, 0.026],
            1.5,
            [0, 15, 1, 8, 1],
        ),
        part(
            [0., rump + 0.014, 0.58],
            [0.024, 0.11, 0.024],
            1.57,
            [4, 15, 1, 8, 1],
        ),
    ]
}

fn boxes(part: Part) -> [([usize; 4], [f32; 4]); 6] {
    let [u, v, w, h, d] = part.region.map(f32::from);
    [
        ([2, 6, 7, 3], [u + d, v, u + d + w, v + d]), // topo
        ([0, 1, 5, 4], [u + d + w, v, u + d + 2. * w, v + d]), // base
        ([0, 2, 3, 1], [u + d, v + d, u + d + w, v + d + h]), // frente
        (
            [5, 7, 6, 4],
            [u + 2. * d + w, v + d, u + 2. * d + 2. * w, v + d + h],
        ), // traseira
        ([4, 6, 2, 0], [u, v + d, u + d, v + d + h]), // esquerda
        ([1, 3, 7, 5], [u + d + w, v + d, u + 2. * d + w, v + d + h]), // direita
    ]
}

fn transform(p: Vec3, pitch: f32, yaw: f32) -> Vec3 {
    let (s, c) = pitch.sin_cos();
    let q = Vec3::new(p.x, p.y * c - p.z * s, p.y * s + p.z * c);
    let (s, c) = yaw.sin_cos();
    Vec3::new(q.x * c + q.z * s, q.y, -q.x * s + q.z * c)
}

/// Carrega uma vez na preparação da bancada, sem fallback ou downloads.
/// O pacote precisa ser o da instalação selecionada pelo chamador.
pub fn local_tabby(path: &Path) -> Result<Image, String> {
    let sheet = crate::texpack::load_local_cat_sheet(path)?;
    for part in [
        pieces(false)[0],
        pieces(false)[1],
        pieces(false)[5],
        pieces(false)[7],
    ] {
        let (_, [left, top, right, bottom]) = boxes(part)[2];
        if !(top as u32..bottom as u32)
            .any(|y| (left as u32..right as u32).any(|x| sheet.pixel(x, y)[3] >= 128))
        {
            return Err("folha tabby não cobre uma região visível da bancada".into());
        }
    }
    Ok(sheet)
}

/// Emite só quando vivo e carregado segundo o chamador. Não altera a
/// caixa usada na mira; o focinho e a cauda são apenas visuais.
pub fn mesh(cat: &Cat, yaw: f32, resident: bool) -> CatMesh {
    if !cat.alive() || !resident || !yaw.is_finite() {
        return CatMesh::default();
    }
    let sitting = cat.pet().is_some_and(|p| p.ordered_sit);
    mesh_pose(sitting, cat.pos(), yaw)
}

fn mesh_pose(sitting: bool, origin: Vec3, yaw: f32) -> CatMesh {
    mesh_parts(pieces(sitting),origin,yaw)
}
#[cfg(feature="qa-ocelot-visual")]
pub(crate) fn ocelot_mesh(m:&crate::mobs::Mob,resident:bool)->CatMesh{
    if m.kind!=crate::mobs::MobKind::Ocelot||!m.health.is_finite()||m.health<=0.||!resident||!m.yaw.is_finite()||!crate::vehicle::finite(m.pos){return CatMesh::default();}
    let mut parts=pieces(false); // original feline boxes; no sitting/owner cat state
    let gait=(m.walk_phase*1.6).sin()*(m.vel.length()*0.25).min(0.55);
    for (i,sign) in [(5,1.),(6,-1.),(7,-1.),(8,1.)]{parts[i].pitch=gait*sign;}
    // Original tail motion. Client model animation curves not audited.
    parts[9].pitch+=0.08*(m.age*4.).sin();parts[10].pitch+=0.12*(m.age*4.-0.6).sin();
    let mut out=mesh_parts(parts,m.pos,m.yaw);
    let scale=m.visual_scale();if scale!=1.{for v in &mut out.vertices{v.position=m.pos+(v.position-m.pos)*scale;}}
    out
}
fn mesh_parts(parts:[Part;PARTS],origin:Vec3,yaw:f32)->CatMesh{
    let mut out = CatMesh {
        vertices: Vec::with_capacity(FACE_COUNT * 4),
        indices: Vec::with_capacity(FACE_COUNT * 6),
    };
    for part in parts {
        let h = part.half;
        let corners = [
            Vec3::new(-h.x, -h.y, -h.z),
            Vec3::new(h.x, -h.y, -h.z),
            Vec3::new(-h.x, h.y, -h.z),
            Vec3::new(h.x, h.y, -h.z),
            Vec3::new(-h.x, -h.y, h.z),
            Vec3::new(h.x, -h.y, h.z),
            Vec3::new(-h.x, h.y, h.z),
            Vec3::new(h.x, h.y, h.z),
        ];
        for (indices, [left, top, right, bottom]) in boxes(part) {
            let [a, b, c, d] = indices
                .map(|i| transform(transform(corners[i], part.pitch, 0.) + part.center, 0., yaw));
            let normal = (b - a).cross(c - a).normalized();
            // Meio texel evita vazar para outra face em filtragem próxima.
            let (l, r) = ((left + 0.25) / 64., (right - 0.25) / 64.);
            let (t, bottom) = ((top + 0.25) / 32., (bottom - 0.25) / 32.);
            let base = out.vertices.len() as u16;
            for (position, uv) in
                [a, b, c, d]
                    .into_iter()
                    .zip([[l, bottom], [l, t], [r, t], [r, bottom]])
            {
                out.vertices.push(Vertex {
                    position: position + origin,
                    normal,
                    uv,
                });
            }
            out.indices.extend([0u16, 1, 2, 0, 2, 3].map(|i| base + i));
        }
    }
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{
        block::{AIR, STONE},
        cat_qa::{use_cat, CatUse, PlayerUse},
        chunk::{Chunk, ChunkPos},
        item::{Inventory, ItemRegistry, ItemStack, ITEM_COD},
        math::IVec3,
        survival::GameMode,
        world::World,
    };
    use std::num::{NonZeroU32, NonZeroU64};
    use std::path::PathBuf;

    pub(super) fn setup() -> (World, Cat) {
        let p = IVec3::new(3, 20, 4);
        let mut world = World::new(0);
        world.insert_chunk(Chunk::new(ChunkPos::new(0, 0)));
        world.set_block_quiet(IVec3::new(3, 19, 4), STONE);
        assert_eq!(world.get_block(p), AIR);
        let cat = Cat::spawn(&world, NonZeroU32::new(7).unwrap(), p).unwrap();
        (world, cat)
    }

    #[test]
    fn cat_visual_malha_indexada_roda_sem_mudar_caixa_e_omite_morto() {
        let (_, mut cat) = setup();
        let a = mesh(&cat, 0., true);
        let b = mesh(&cat, std::f32::consts::FRAC_PI_2, true);
        assert_eq!((a.vertices.len(), a.indices.len()), (264, 396));
        let min_y = a
            .vertices
            .iter()
            .map(|v| v.position.y)
            .reduce(f32::min)
            .unwrap();
        assert_eq!(min_y, cat.pos().y);
        assert_eq!(a.indices, b.indices);
        let bounds = cat.bounds();
        for (u, v) in a.vertices.iter().zip(&b.vertices) {
            assert!(u.uv[0] > 0. && u.uv[0] < 1. && u.uv[1] > 0. && u.uv[1] < 1.);
            assert_eq!(u.uv, v.uv);
            let d = u.position - cat.pos();
            let e = v.position - cat.pos();
            assert!((e - Vec3::new(d.z, d.y, -d.x)).length() < 1e-5);
        }
        for tri in b.indices.chunks_exact(3) {
            let a = b.vertices[tri[0] as usize];
            let p = b.vertices[tri[1] as usize].position - a.position;
            let q = b.vertices[tri[2] as usize].position - a.position;
            let cross = p.cross(q);
            assert!(cross.length() > 0.001);
            assert!(cross.normalized().dot(a.normal) > 0.999);
        }
        assert_eq!(cat.bounds().min, bounds.min);
        assert_eq!(cat.bounds().max, bounds.max);
        assert!(mesh(&cat, 0., false).indices.is_empty());
        assert!(mesh(&cat, f32::NAN, true).indices.is_empty());
        cat.hurt(10);
        assert!(mesh(&cat, 0., true).indices.is_empty());
    }

    #[test]
    fn cat_visual_mira_altera_pose_sem_alargar_hitbox() {
        let (mut world, cat) = setup();
        let mut cats = [cat];
        let mut inv = Inventory::new();
        inv.slots[0] = Some(ItemStack::new(&ItemRegistry::new(), ITEM_COD, 2));
        let user = PlayerUse {
            player: NonZeroU64::new(7).unwrap(),
            mode: GameMode::Survival,
            eye: Vec3::new(3.5, 20.45, 1.5),
            direction: Vec3::new(0., 0., 1.),
            reach: 4.,
        };
        let before = mesh(&cats[0], 0., true);
        world.set_block_quiet(IVec3::new(3, 20, 3), STONE);
        assert_eq!(
            use_cat(&world, &mut cats, &mut inv, user, || 0),
            CatUse::Ignored
        );
        assert_eq!(inv.slots[0].unwrap().count, 2);
        world.set_block_quiet(IVec3::new(3, 20, 3), AIR);
        assert_eq!(
            use_cat(&world, &mut cats, &mut inv, user, || 0),
            CatUse::Tamed(cat.id())
        );
        assert_eq!(inv.slots[0].unwrap().count, 1);
        let after = mesh(&cats[0], 0., true);
        assert_ne!(before.vertices, after.vertices);
        assert_eq!(before.indices, after.indices);
        assert_eq!(cats[0].bounds().min, cat.bounds().min);
        assert_eq!(cats[0].bounds().max, cat.bounds().max);
        assert!(after
            .vertices
            .iter()
            .all(|v| v.position.y >= cat.pos().y - 1e-5));
        inv.slots[0] = None;
        assert_eq!(
            use_cat(&world, &mut cats, &mut inv, user, || 0),
            CatUse::OrderedSit(false)
        );
        assert_eq!(mesh(&cats[0], 0., true).vertices, before.vertices);
    }

    pub(crate) const SHEET: &str = "assets/minecraft/textures/entity/cat/tabby.png";
    pub(crate) fn png(width: u32, height: u32, alpha: u8) -> Vec<u8> {
        fn chunk(out: &mut Vec<u8>, name: &[u8; 4], data: &[u8]) {
            out.extend((data.len() as u32).to_be_bytes());
            let start = out.len();
            out.extend(name);
            out.extend(data);
            out.extend(crate::texpack::crc32(&out[start..]).to_be_bytes());
        }
        let mut header = Vec::new();
        header.extend(width.to_be_bytes());
        header.extend(height.to_be_bytes());
        header.extend([8, 6, 0, 0, 0]);
        let mut raw = Vec::new();
        for y in 0..height {
            raw.push(0);
            for x in 0..width {
                raw.extend([x as u8, y as u8, 42, alpha]);
            }
        }
        let checksum = raw.iter().fold((1u32, 0u32), |(a, b), &x| {
            let a = (a + u32::from(x)) % 65521;
            (a, (a + b) % 65521)
        });
        let mut z = vec![0x78, 1, 1];
        let len = raw.len() as u16;
        z.extend(len.to_le_bytes());
        z.extend((!len).to_le_bytes());
        z.extend(raw);
        z.extend(((checksum.1 << 16) | checksum.0).to_be_bytes());
        let mut bytes = vec![137, 80, 78, 71, 13, 10, 26, 10];
        chunk(&mut bytes, b"IHDR", &header);
        chunk(&mut bytes, b"IDAT", &z);
        chunk(&mut bytes, b"IEND", &[]);
        bytes
    }

    pub(crate) struct Scratch(pub(crate) PathBuf);
    impl Scratch {
        pub(crate) fn new(label: &str) -> Self {
            let root =
                std::env::temp_dir().join(format!("techcraft-cat-{}-{label}", std::process::id()));
            std::fs::create_dir(&root).unwrap();
            Self(root)
        }
    }
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn cat_visual_folha_local_e_recusa_ausente_vazia_ou_indecodificavel() {
        let tmp = Scratch::new("folder");
        let path = tmp.0.join(SHEET);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        assert!(local_tabby(&tmp.0).is_err());
        for bad in [
            vec![0; 123],
            png(64, 32, 0),
            png(32, 32, 255),
            vec![0; 256 * 1024 + 1],
        ] {
            std::fs::write(&path, bad).unwrap();
            assert!(local_tabby(&tmp.0).is_err());
        }
        std::fs::write(&path, png(64, 32, 255)).unwrap();
        let sheet = local_tabby(&tmp.0).unwrap();
        assert_eq!(sheet.pixel(6, 26), [6, 26, 42, 255]);
        assert_eq!(sheet.rgba.len(), 64 * 32 * 4);
        std::fs::write(&path, png(128, 64, 255)).unwrap();
        let sheet = local_tabby(&tmp.0).unwrap();
        // Vizinho mais próximo amostra o centro do texel de saída.
        assert_eq!(sheet.pixel(6, 26), [13, 53, 42, 255]);
        assert_eq!(sheet.rgba.len(), 64 * 32 * 4);
    }

    fn stored_jar(content: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let crc = crate::texpack::crc32(content).to_le_bytes();
        let size = (content.len() as u32).to_le_bytes();
        let name = (SHEET.len() as u16).to_le_bytes();
        out.extend([80, 75, 3, 4, 20, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        out.extend(crc);
        out.extend(size);
        out.extend(size);
        out.extend(name);
        out.extend([0, 0]);
        out.extend(SHEET.as_bytes());
        out.extend(content);
        let offset = out.len();
        out.extend([80, 75, 1, 2, 20, 0, 20, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        out.extend(crc);
        out.extend(size);
        out.extend(size);
        out.extend(name);
        out.extend([0; 16]);
        out.extend(SHEET.as_bytes());
        let central = (out.len() - offset) as u32;
        out.extend([80, 75, 5, 6, 0, 0, 0, 0, 1, 0, 1, 0]);
        out.extend(central.to_le_bytes());
        out.extend((offset as u32).to_le_bytes());
        out.extend([0, 0]);
        out
    }

    #[test]
    fn cat_visual_le_somente_a_folha_do_jar_sintetico_e_verifica_crc() {
        let tmp = Scratch::new("jar");
        let path = tmp.0.join("cat-fixture.jar");
        let mut bytes = stored_jar(&png(64, 32, 255));
        std::fs::write(&path, &bytes).unwrap();
        let sheet = local_tabby(&path).unwrap();
        assert_eq!(sheet.pixel(12, 18), [12, 18, 42, 255]);
        bytes[30 + SHEET.len() + 27] ^= 1;
        std::fs::write(&path, &bytes).unwrap();
        assert!(local_tabby(&path).is_err());
    }
}

#[cfg(all(test,feature="qa-ocelot-visual",feature="qa-ocelot-breed-core"))]
#[test]
fn ocelot_baby_visual_half_scale_exact_uv_and_normals(){
    use crate::mobs::Mob;
    let mut m=Mob::new_selected_ocelot(Vec3::ZERO,931001).unwrap();
    let adult=ocelot_mesh(&m,true);m.ocelot_reproduction=crate::ocelot_breed::Lifecycle::baby();
    let baby=ocelot_mesh(&m,true);assert_eq!(adult.indices,baby.indices);
    for (a,b) in adult.vertices.iter().zip(&baby.vertices){
        assert_eq!(a.uv,b.uv);assert_eq!(a.normal,b.normal);assert_eq!(a.position*0.5,b.position);
    }
    println!("OCELOT_BABY_VISUAL_OK same_uv=1 half_size=1 no_cat_alias=1");
}
