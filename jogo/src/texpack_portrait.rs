//! A caixa do inventário pessoal usa a skin da instalação local.
//! As poses são preparadas uma vez; o mouse só escolhe um sprite.
use super::{HudSpriteMesh, Image, Source, texture_rel};
use crate::math::Vec3;
use crate::mob_model::{self, EntitySheet, Feature, MobPart, PartTex};
use crate::vanilla_model::BakedQuad;

const YAW: [f32; 13] = [-60., -50., -40., -30., -20., -10., 0., 10., 20., 30., 40., 50., 60.];
const PITCH: [f32; 7] = [-30., -20., -10., 0., 10., 20., 30.];

#[derive(Clone, Debug)]
pub struct InventoryPortrait {
    poses: Vec<HudSpriteMesh>,
    iron: [Vec<HudSpriteMesh>;4],
    #[cfg(feature="qa-parrot-shoulder-portrait")] shoulders:std::sync::Arc<ShoulderArtwork>,
}

impl InventoryPortrait {
    /// A posição normalizada é relativa ao centro da caixa.
    fn index(x:f32,y:f32)->usize {
        let index = |v: f32, step: f32, half: usize| {
            let v = if v.is_finite() { v } else { 0. };
            (v.atan().to_degrees() / step + half as f32)
                .round().clamp(0., (2*half) as f32) as usize
        };
        index(y,10.,3)*YAW.len()+index(x,10.,6)
    }

    pub fn sprite(&self,x:f32,y:f32)->&HudSpriteMesh { &self.poses[Self::index(x,y)] }

    pub fn iron_sprite(&self,x:f32,y:f32,slot:usize)->Option<&HudSpriteMesh> {
        self.iron.get(slot)?.get(Self::index(x,y)).filter(|m|!m.rects.is_empty())
    }
}

fn iron_sheet(source:&Source,leggings:bool)->Option<Image> {
    let paths=if leggings {
        ["entity/equipment/humanoid_leggings/iron","models/armor/iron_layer_2"]
    } else { ["entity/equipment/humanoid/iron","models/armor/iron_layer_1"] };
    for path in paths {
        let Ok(image)=source.read_image(&texture_rel(path)) else { continue; };
        if image.width < 64 { continue; }
        if image.width/2==image.height && image.width%2==0 {
            let mut image=image.scaled_nearest(64,32);
            image.rgba.resize(64*64*4,0);
            image.height=64;
            return Some(image);
        }
        if image.width==image.height { return Some(image.scaled_nearest(64,64)); }
    }
    None
}

fn overlay_delta(base:&Image,mut composed:Image)->HudSpriteMesh {
    for (before,after) in base.rgba.chunks_exact(4).zip(composed.rgba.chunks_exact_mut(4)) {
        if before==after { after.fill(0); }
    }
    HudSpriteMesh::bake(&composed)
}

pub(super) fn load(source: &Source) -> Option<InventoryPortrait> {
    // A skin wide vanilla vem do Java local, sem baixar nem embutir arte.
    let skin = source.read_image(&texture_rel("entity/player/wide/steve")).ok()?;
    if skin.width != skin.height || skin.width < 64 { return None; }
    let skin = skin.scaled_nearest(64,64);
    let iron=[iron_sheet(source,false),iron_sheet(source,true)];
    let mut poses = Vec::with_capacity(YAW.len()*PITCH.len());
    let mut overlays:[Vec<HudSpriteMesh>;4]=std::array::from_fn(|_|Vec::new());
    for pitch in PITCH {
        for yaw in YAW {
            let (quads,armor)=portrait_geometry(pitch,yaw,[iron[0].is_some(),iron[1].is_some()]);
            let transform=portrait_transform(pitch,yaw);
            let image=super::inventory_models::raster_image(quads.clone(),transform,&[&skin],None,49,70)?;
            for (slot,mut overlay) in armor.into_iter().enumerate() {
                let Some(sheet)=iron[usize::from(slot==2)].as_ref() else { continue; };
                let mut composited=quads.clone();
                composited.append(&mut overlay);
                let with=super::inventory_models::raster_image(composited,transform,&[&skin,sheet],None,49,70)?;
                overlays[slot].push(overlay_delta(&image,with));
            }
            poses.push(HudSpriteMesh::bake(&image));
        }
    }
    poses.iter().any(|m| !m.rects.is_empty()).then_some(InventoryPortrait { poses,iron:overlays,
        #[cfg(feature="qa-parrot-shoulder-portrait")] shoulders:std::sync::Arc::new(ShoulderArtwork::new(skin,iron,super::parrot_sheets_from_source(source).ok().or_else(||super::java_data_reference().and_then(|p|super::load_local_parrot_sheets(&p).ok())).unwrap_or_else(super::fallback_parrot_sheets))),
    })
}

fn portrait_geometry(pitch:f32,yaw:f32,iron_available:[bool;2])->(Vec<BakedQuad>,[Vec<BakedQuad>;4]){
    let px = |p: [f32; 3]| Vec3::new(p[0]/16.,p[1]/16.,p[2]/16.);
    let mut quads = Vec::with_capacity(72);
    let mut armor:[Vec<BakedQuad>;4]=std::array::from_fn(|_|Vec::new());
    // Coordenadas do corpo em pixels, centradas na metade da altura.
    for (index,(lo,hi,base_uv,outer_uv,is_head)) in [
        ([-4., 8.,-4.],[ 4.,16.,4.],[0.,0.],  [32.,0.], true),
        ([-4.,-4.,-2.],[ 4., 8.,2.],[16.,16.],[16.,32.],false),
        ([-8.,-4.,-2.],[-4., 8.,2.],[40.,16.],[40.,32.],false),
        ([ 4.,-4.,-2.],[ 8., 8.,2.],[32.,48.],[48.,48.],false),
        ([-4.,-16.,-2.],[0.,-4.,2.],[0.,16.], [0.,32.],false),
        ([ 0.,-16.,-2.],[4.,-4.,2.],[16.,48.],[0.,48.],false),
    ].into_iter().enumerate() {
        let size = std::array::from_fn(|i| hi[i]-lo[i]);
        let part_quads = |uv,margin,mirror,tile| {
            let part = MobPart {
                min:px(lo.map(|p|p-margin)), max:px(hi.map(|p|p+margin)),
                tile:0, front_tile:0,
                // UV da caixa compartilhado por folhas 64x64.
                tex:PartTex::Sheet { sheet:EntitySheet::Chest, uv, size, mirror },
                paint:[255;3], feature:Feature::None, pivot:px([0.,8.,0.]),
                pitch:if is_head { (pitch*0.60_f32).to_radians() } else { 0. },
                yaw:if is_head { (yaw*0.20_f32).to_radians() } else { 0. },roll:0.,
            };
            mob_model::part_faces(&part).map(|face| BakedQuad {
                corners:face.corners.map(|p| [0.5+p.x,0.5+p.y,0.5+p.z]),uv:face.uvs,
                tile,normal:[face.normal.x,face.normal.y,face.normal.z],shade:face.shade,
                cull:None,tinted:false,unshaded:false,
            })
        };
        quads.extend(part_quads(base_uv,0.,false,0));
        quads.extend(part_quads(outer_uv,if is_head { 0.5 } else { 0.25 },false,0));
        let uv=if index==3 { [40.,16.] } else if index==5 { [0.,16.] } else { base_uv };
        for (slot,body) in [(0,&[0][..]),(1,&[1,2,3][..]),(2,&[1,4,5][..]),(3,&[4,5][..])] {
            if body.contains(&index) && iron_available[usize::from(slot==2)] {
                armor[slot].extend(part_quads(uv,if slot==2 { 0.5 } else { 1.0 },
                    index==3 || index==5,1));
            }
        }
    }

    (quads,armor)
}
fn portrait_transform(pitch:f32,yaw:f32)->[[f32;3];3]{[[-pitch*0.25,180.+yaw*0.80,0.],[0.,-0.015,0.],[0.38;3]]}

#[cfg(feature="qa-parrot-shoulder-portrait")]
type ShoulderKey=(usize,[Option<u8>;2],u8);
#[cfg(feature="qa-parrot-shoulder-portrait")]
#[derive(Debug)]
struct ShoulderArtwork{
    skin:Image,iron:[Option<Image>;2],birds:[Image;5],
    cache:std::sync::Mutex<std::collections::VecDeque<(ShoulderKey,std::sync::Arc<HudSpriteMesh>)>>,
}
#[cfg(feature="qa-parrot-shoulder-portrait")]
impl ShoulderArtwork{
    fn new(skin:Image,iron:[Option<Image>;2],birds:[Image;5])->Self{
        Self{skin,iron,birds,cache:Default::default()}
    }
    fn image(&self,pose:usize,slots:[Option<u8>;2],mask:u8)->Option<Image>{
        if pose>=YAW.len()*PITCH.len()||slots.iter().flatten().any(|&v|v>=5){return None;}
        let pitch=PITCH[pose/YAW.len()];let yaw=YAW[pose%YAW.len()];
        let (mut quads,armor)=portrait_geometry(pitch,yaw,[self.iron[0].is_some(),self.iron[1].is_some()]);
        for (i,mut parts) in armor.into_iter().enumerate(){
            if mask&(1<<i)!=0{
                for p in &mut parts{p.tile=if i==2{2}else{1};}
                quads.extend(parts);
            }
        }
        // Use the same original perched body and the same UV face emitter
        // as the native world renderer, not flat item icons. Offset follows
        // the humanoid arm anchor, and the rasterizer handles mutual depth.
        for (slot,variant) in slots.into_iter().enumerate(){
            let Some(variant)=variant else{continue;};
            let x=if slot==0{0.39}else{-0.39};
            let anchor=Vec3::new(x,0.50,0.0);
            for part in mob_model::parrot_local_parts(false,true,0.){
                for face in mob_model::part_faces(&part){
                    quads.push(BakedQuad{
                        corners:face.corners.map(|p|{let p=p+anchor;[0.5+p.x,0.5+p.y,0.5+p.z]}),
                        uv:face.uvs,tile:3+u16::from(variant),normal:[face.normal.x,face.normal.y,face.normal.z],
                        shade:face.shade,cull:None,tinted:false,unshaded:false,
                    });
                }
            }
        }
        let materials=[&self.skin,self.iron[0].as_ref().unwrap_or(&self.skin),self.iron[1].as_ref().unwrap_or(&self.skin),
            &self.birds[0],&self.birds[1],&self.birds[2],&self.birds[3],&self.birds[4]];
        super::inventory_models::raster_image(quads,portrait_transform(pitch,yaw),&materials,None,49,70)
    }
    fn sprite(&self,pose:usize,slots:[Option<u8>;2],mask:u8)->Option<std::sync::Arc<HudSpriteMesh>>{
        if slots.iter().all(Option::is_none){return None;}
        let key=(pose,slots,mask&15);
        let mut cache=self.cache.lock().ok()?;
        if let Some(i)=cache.iter().position(|(k,_)|*k==key){
            let item=cache.remove(i)?;let out=item.1.clone();cache.push_back(item);return Some(out);
        }
        let image=self.image(pose,slots,mask&15)?;
        let sprite=std::sync::Arc::new(HudSpriteMesh::bake(&image));
        if sprite.rects.is_empty(){return None;}
        // At most twelve inventory-only pose/slot/equipment combinations,
        // not 91×all combinations, and no work in the world render loop.
        while cache.len()>=12{cache.pop_front();}
        cache.push_back((key,sprite.clone()));Some(sprite)
    }
}
#[cfg(feature="qa-parrot-shoulder-portrait")]
impl InventoryPortrait{
    pub(crate) fn shoulder_sprite(&self,x:f32,y:f32,slots:[Option<u8>;2],armor_mask:u8)->Option<std::sync::Arc<HudSpriteMesh>>{
        self.shoulders.sprite(Self::index(x,y),slots,armor_mask)
    }
}
#[cfg(all(test,feature="qa-parrot-shoulder-portrait"))]
#[test]
fn parrot_inventory_shoulder_pose_depth_and_bounded_cache(){
    let skin=Image{width:64,height:64,rgba:[179u8,146,109,255].repeat(64*64)};
    let armor=Image{width:64,height:64,rgba:[150u8,160,169,255].repeat(64*64)};
    let art=ShoulderArtwork::new(skin,[Some(armor.clone()),Some(armor)],super::fallback_parrot_sheets());
    let i=InventoryPortrait::index(0.,0.);
    let plain=art.image(i,[None,None],0).unwrap();
    let l=art.image(i,[Some(0),None],0).unwrap();let r=art.image(i,[None,Some(0)],0).unwrap();
    let both=art.image(i,[Some(0),Some(3)],0).unwrap();let green=art.image(i,[Some(2),None],0).unwrap();
    assert_ne!(plain.rgba,l.rgba);assert_ne!(l.rgba,r.rgba);assert_ne!(both.rgba,l.rgba);assert_ne!(green.rgba,l.rgba);
    let delta=plain.rgba.chunks_exact(4).zip(l.rgba.chunks_exact(4)).filter(|(a,b)|a!=b).count();
    assert!(delta>20&&delta<500,"visible shoulder body, not replacement of entire portrait: {delta}");
    assert_ne!(art.image(i,[Some(0),Some(3)],15).unwrap().rgba,both.rgba);
    let x=art.sprite(i,[Some(0),None],0).unwrap();let y=art.sprite(i,[Some(0),None],0).unwrap();
    assert!(std::sync::Arc::ptr_eq(&x,&y));assert!(art.sprite(i,[None,None],0).is_none());
    for p in 0..20{assert!(art.sprite(p,[Some(0),None],0).is_some());}
    assert_eq!(art.cache.lock().unwrap().len(),12);
    println!("PARROT_SHOULDER_PORTRAIT_OK shared_native_parts=1 depth_composite=1 left_right_variant=1 armor=1 cached_pose=1 bounded12=1 synthetic_only=1");
}
