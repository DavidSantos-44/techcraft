//! A caixa do inventário pessoal usa a skin da instalação local.
//! As poses são preparadas uma vez; o mouse só escolhe um sprite.
use super::{HudSpriteMesh, Source, texture_rel};
use crate::math::Vec3;
use crate::mob_model::{self, EntitySheet, Feature, MobPart, PartTex};
use crate::vanilla_model::BakedQuad;

const YAW: [f32; 13] = [-60., -50., -40., -30., -20., -10., 0., 10., 20., 30., 40., 50., 60.];
const PITCH: [f32; 7] = [-30., -20., -10., 0., 10., 20., 30.];

#[derive(Clone, Debug)]
pub struct InventoryPortrait {
    poses: Vec<HudSpriteMesh>,
}

impl InventoryPortrait {
    /// A posição normalizada é relativa ao centro da caixa.
    pub fn sprite(&self, x: f32, y: f32) -> &HudSpriteMesh {
        let index = |v: f32, step: f32, half: usize| {
            let v = if v.is_finite() { v } else { 0. };
            (v.atan().to_degrees() / step + half as f32)
                .round().clamp(0., (2*half) as f32) as usize
        };
        &self.poses[index(y, 10., 3)*YAW.len()+index(x, 10., 6)]
    }
}

pub(super) fn load(source: &Source) -> Option<InventoryPortrait> {
    // A skin wide vanilla vem do Java local, sem baixar nem embutir arte.
    let skin = source.read_image(&texture_rel("entity/player/wide/steve")).ok()?;
    if skin.width != skin.height || skin.width < 64 { return None; }
    let skin = skin.scaled_nearest(64,64);
    let px = |p: [f32; 3]| Vec3::new(p[0]/16.,p[1]/16.,p[2]/16.);
    let mut poses = Vec::with_capacity(YAW.len()*PITCH.len());
    for pitch in PITCH {
        for yaw in YAW {
            let mut quads = Vec::with_capacity(72);
            // Coordenadas do corpo em pixels, centradas na metade da altura.
            for (lo, hi, base_uv, outer_uv, is_head) in [
                ([-4., 8.,-4.],[ 4.,16.,4.],[0.,0.],  [32.,0.], true),
                ([-4.,-4.,-2.],[ 4., 8.,2.],[16.,16.],[16.,32.],false),
                ([-8.,-4.,-2.],[-4., 8.,2.],[40.,16.],[40.,32.],false),
                ([ 4.,-4.,-2.],[ 8., 8.,2.],[32.,48.],[48.,48.],false),
                ([-4.,-16.,-2.],[0.,-4.,2.],[0.,16.], [0.,32.],false),
                ([ 0.,-16.,-2.],[4.,-4.,2.],[16.,48.],[0.,48.],false),
            ] {
                let size = std::array::from_fn(|i| hi[i]-lo[i]);
                for (uv, margin) in [(base_uv,0.), (outer_uv,if is_head { 0.5 } else { 0.25 })] {
                    let part = MobPart {
                        min:px(lo.map(|p|p-margin)), max:px(hi.map(|p|p+margin)),
                        tile:0, front_tile:0,
                        // UV da caixa compartilhado por folhas 64x64.
                        tex:PartTex::Sheet { sheet:EntitySheet::Chest, uv, size, mirror:false },
                        paint:[255;3], feature:Feature::None, pivot:px([0.,8.,0.]),
                        pitch:if is_head { (pitch*0.60_f32).to_radians() } else { 0. },
                        yaw:if is_head { (yaw*0.20_f32).to_radians() } else { 0. },roll:0.,
                    };
                    quads.extend(mob_model::part_faces(&part).map(|face| BakedQuad {
                        corners:face.corners.map(|p| [0.5+p.x,0.5+p.y,0.5+p.z]),uv:face.uvs,
                        tile:0,normal:[face.normal.x,face.normal.y,face.normal.z],shade:face.shade,
                        cull:None,tinted:false,unshaded:false,
                    }));
                }
            }
            let image = super::inventory_models::raster_image(quads,
                [[-pitch*0.25,180.+yaw*0.80,0.],[0.,-0.015,0.],[0.38;3]],
                &[&skin],None,49,70)?;
            poses.push(HudSpriteMesh::bake(&image));
        }
    }
    poses.iter().any(|m| !m.rects.is_empty()).then_some(InventoryPortrait { poses })
}
