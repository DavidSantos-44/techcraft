//! Ponte de QA para o atlas 64×64; ainda não chamada pelo render normal.
use std::path::Path;

use super::{local_tabby, mesh_pose, Cat, CatMesh, Vertex};
use crate::{math::Vec3, texpack::Image, texture::TILE_SIZE};

const SIDE: usize = TILE_SIZE as usize;
const ROW_BYTES: usize = SIDE * 4;
const LAYER_BYTES: usize = ROW_BYTES * SIDE;

pub struct CatAtlas {
    tile: u16,
    poses: [CatMesh; 2],
}

impl CatAtlas {
    /// Anexa exclusivamente uma camada que já sobrou após os passes
    /// existentes. `tail` é a reserva ainda não anexada (ex. bandeiras);
    /// se não couber ao lado dela, não abre o arquivo nem toca o atlas.
    pub fn append(
        atlas: &mut Vec<u8>,
        max_layers: u32,
        tail: u32,
        qa_enabled: bool,
        local_pack: Option<&Path>,
    ) -> Result<Option<Self>, String> {
        Self::prepare(
            atlas,
            max_layers,
            tail,
            qa_enabled && local_pack.is_some(),
            || local_tabby(local_pack.expect("checado antes de carregar")),
        )
    }

    fn prepare(
        atlas: &mut Vec<u8>,
        max_layers: u32,
        tail: u32,
        allowed: bool,
        load: impl FnOnce() -> Result<Image, String>,
    ) -> Result<Option<Self>, String> {
        if !allowed {
            return Ok(None);
        }
        if atlas.len() % LAYER_BYTES != 0 {
            return Err("atlas termina no meio de uma camada".into());
        }
        let used = u32::try_from(atlas.len() / LAYER_BYTES)
            .map_err(|_| "atlas excede a contagem de camadas")?;
        // O render percorre a contagem total em u16, logo a contagem,
        // e não só o índice do gato, também precisa ser representável.
        let limit = max_layers.min(u32::from(u16::MAX));
        if used.checked_add(tail).is_none_or(|n| n >= limit) {
            return Ok(None);
        }
        let sheet = load()?;
        let half = LAYER_BYTES / 2;
        if sheet.width != TILE_SIZE || sheet.height != TILE_SIZE / 2 || sheet.rgba.len() != half {
            return Err("folha não cabe na metade de uma camada".into());
        }
        let mut poses = [
            mesh_pose(false, Vec3::ZERO, 0.),
            mesh_pose(true, Vec3::ZERO, 0.),
        ];
        for pose in &mut poses {
            for v in &mut pose.vertices {
                v.uv[1] *= 0.5;
            }
        }
        atlas.reserve(LAYER_BYTES);
        atlas.extend_from_slice(&sheet.rgba);
        // Espelha só o preenchimento de baixo: não vaza para os UVs do
        // modelo e evita escurecer a borda nos mips. A média do último
        // mip recebe cada texel original exatamente duas vezes.
        for row in sheet.rgba.chunks_exact(ROW_BYTES).rev() {
            atlas.extend_from_slice(row);
        }
        Ok(Some(Self {
            tile: used as u16,
            poses,
        }))
    }

    pub fn tile(&self) -> u16 {
        self.tile
    }

    /// Poses e UVs já estão cacheados. O chamador pode reutilizar o
    /// buffer dinâmico existente e iterar sem fazer alocação por gato.
    pub fn triangles(
        &self,
        cat: &Cat,
        yaw: f32,
        resident: bool,
    ) -> Option<impl Iterator<Item = Vertex> + '_> {
        if !resident || !cat.alive() || !yaw.is_finite() {
            return None;
        }
        let pose = &self.poses[usize::from(cat.pet().is_some_and(|p| p.ordered_sit))];
        let origin = cat.pos();
        let (sin, cos) = yaw.sin_cos();
        let rotate = move |p: Vec3| Vec3::new(p.x * cos + p.z * sin, p.y, -p.x * sin + p.z * cos);
        Some(pose.indices.iter().map(move |&idx| {
            let v = pose.vertices[usize::from(idx)];
            Vertex {
                position: rotate(v.position) + origin,
                normal: rotate(v.normal),
                ..v
            }
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cat_qa::visual::{
        mesh,
        tests::{png, setup, Scratch, SHEET},
    };
    use crate::{cat_qa::Pet, texture::MipScratch};
    use std::num::NonZeroU64;

    #[test]
    fn cat_atlas_lotado_ou_desligado_nunca_le_a_folha_nem_altera_camadas() {
        let mut atlas = vec![14; LAYER_BYTES * 4];
        let before = atlas.clone();
        // Simula terreno, mão/drops e phantom presentes; dois slots de
        // bandeiras foram reservados e o gato não pode tomá-los.
        assert!(
            CatAtlas::prepare(&mut atlas, 6, 2, true, || panic!("sem vaga"))
                .unwrap()
                .is_none()
        );
        assert!(
            CatAtlas::prepare(&mut atlas, 7, 2, false, || panic!("desligado"))
                .unwrap()
                .is_none()
        );
        assert!(
            CatAtlas::prepare(&mut atlas, u32::MAX, u32::MAX, true, || panic!(
                "reserva inválida"
            ))
            .unwrap()
            .is_none()
        );
        assert!(CatAtlas::append(&mut atlas, 7, 2, true, None)
            .unwrap()
            .is_none());
        let load_err = CatAtlas::prepare(&mut atlas, 7, 2, true, || Err("ausente".into()));
        assert!(load_err.is_err());
        assert_eq!(atlas, before);
        atlas.push(55);
        assert!(CatAtlas::prepare(&mut atlas, 7, 2, true, || panic!("atlas incompleto")).is_err());
        assert_eq!(atlas.len(), before.len() + 1);
    }

    #[test]
    fn cat_atlas_carrega_uma_vez_e_preserva_texels_preexistentes_e_mips() {
        let tmp = Scratch::new("atlas");
        let path = tmp.0.join(SHEET);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, png(64, 32, 255)).unwrap();
        let mut atlas = (0..LAYER_BYTES * 4)
            .map(|i| (i.wrapping_mul(137) >> 7) as u8)
            .collect::<Vec<_>>();
        let before = atlas.clone();
        let model = CatAtlas::append(&mut atlas, 7, 2, true, Some(&tmp.0))
            .unwrap()
            .unwrap();
        std::fs::remove_file(path).unwrap();
        assert_eq!(model.tile(), 4);
        assert_eq!(atlas.len(), before.len() + 16384);
        assert_eq!(&atlas[..before.len()], &before);
        let mut mip = MipScratch::new();
        let mut levels = 0;
        mip.visit(&atlas, model.tile(), |level, side, data| {
            levels += 1;
            let stride = side as usize * 4;
            assert_eq!(data.len(), stride * side as usize);
            assert!(data.chunks_exact(4).all(|p| p[2..] == [42, 255]));
            assert!(data
                .chunks_exact(stride)
                .eq(data.chunks_exact(stride).rev()));
            if level == 0 {
                assert_eq!(
                    &data[26 * stride + 6 * 4..26 * stride + 7 * 4],
                    &[6, 26, 42, 255]
                );
            }
        });
        assert_eq!(levels, crate::texture::MIP_LEVELS);
        let (_, cat) = setup();
        assert_eq!(model.triangles(&cat, 0., true).unwrap().count(), 396);
    }

    #[test]
    fn cat_atlas_extra_fica_depois_da_mao_drops_e_phantom_reais() {
        let mut atlas = crate::texture::generate_atlas();
        let sprites = crate::viewmodel::SpriteAtlas::construir(&atlas);
        atlas.extend_from_slice(&sprites.camadas);
        let old = (atlas.len() / LAYER_BYTES) as u32;
        assert_eq!(old, sprites.total_camadas());
        assert!(sprites.uv_debug_camada < old);
        // Simula uma folha de phantom anexada pelo mesmo ponto de
        // upload. Não corta terreno, mão, drop, debug ou a reserva final.
        atlas.extend(std::iter::repeat_n(178, LAYER_BYTES));
        let before = atlas.clone();
        let phantom_and_other = old + 1;
        let tail = 3;
        let load = || {
            Ok(Image {
                width: 64,
                height: 32,
                rgba: vec![255; 8192],
            })
        };
        assert!(
            CatAtlas::prepare(&mut atlas, phantom_and_other + tail, tail, true, load)
                .unwrap()
                .is_none()
        );
        assert_eq!(atlas, before);
        let page = CatAtlas::prepare(&mut atlas, phantom_and_other + tail + 1, tail, true, load)
            .unwrap()
            .unwrap();
        assert_eq!(u32::from(page.tile()), phantom_and_other);
        assert_eq!(&atlas[..before.len()], &before);
        assert_eq!(atlas.len(), before.len() + LAYER_BYTES);
        println!(
            "CAT_ATLAS_APPEND_OK existing={} layer={} reserve={tail} bytes={LAYER_BYTES}",
            phantom_and_other,
            page.tile()
        );
    }

    #[test]
    fn cat_atlas_reaproveita_duas_poses_e_corrige_v_sem_alocar_no_desenho() {
        let mut atlas = Vec::new();
        let model = CatAtlas::prepare(&mut atlas, 1, 0, true, || {
            Ok(Image {
                width: 64,
                height: 32,
                rgba: vec![255; 8192],
            })
        })
        .unwrap()
        .unwrap();
        let (_, mut cat) = setup();
        for seated in [false, true] {
            cat.pet = Some(Pet {
                owner: NonZeroU64::new(1).unwrap(),
                ordered_sit: seated,
            });
            for yaw in [-2.4, 0., 1.39] {
                let expected = mesh(&cat, yaw, true);
                let count = model
                    .triangles(&cat, yaw, true)
                    .unwrap()
                    .zip(
                        expected
                            .indices
                            .iter()
                            .map(|&i| expected.vertices[usize::from(i)]),
                    )
                    .map(|(a, b)| {
                        assert!((a.position - b.position).length() < 1e-5);
                        assert!((a.normal - b.normal).length() < 1e-5);
                        assert_eq!(a.uv, [b.uv[0], b.uv[1] * 0.5]);
                        assert!((0. ..0.5).contains(&a.uv[1]));
                    })
                    .count();
                assert_eq!(count, 396);
            }
        }
        assert!(model.triangles(&cat, 0., false).is_none());
        cat.hurt(10);
        assert!(model.triangles(&cat, 0., true).is_none());
    }
}
