//! Native equipped skeletal rider mesh: real item-owned bow and
//! helmet; optional authorized local armor layer and cached item mesh.
//! Selected rider pose is an original engine adaptation.
use super::*;
use crate::{anim::MobPose,mob_model::{MobPart,Feature,part_faces,rotate}};
pub(super) fn mounted_pose(p:&mut MobPose){p.leg_l=1.4137;p.leg_r=1.4137;p.body_y=0.;}
pub(super) fn is_head(p:&MobPart)->bool{p.feature==Feature::Face}
pub(super) fn is_mainhand_arm(p:&MobPart)->bool{p.min.x< -0.25&&p.max.x<= -0.24&&p.min.y>=0.70&&p.max.y<=1.55}
pub(super) fn helmet(out:&mut Vec<GpuVertex>,head:&MobPart,base:Vec3,yaw:f32,scale:f32,tile:Option<u32>,light:[f32;2],tint:[f32;3]){
    let Some(tile)=tile else{
        // Capacity fallback: a simple real open-face cap, not an
        // invisible equipment holder or solid cube over the eyes.
        let iron=crate::texture::TILE_IRON_BLOCK;
        let mut cap=*head;let inflation=Vec3::new(0.0625,0.0625,0.0625);cap.min=cap.min-inflation;cap.max=cap.max+inflation;
        cap.min.y=cap.max.y-0.16;
        cap.tex=crate::mob_model::PartTex::Tile{side:iron,front:iron};
        draw_helmet_box(out,&cap,base,yaw,scale,iron as u32,false,light,tint);return;
    };
    let mut layer=*head;let v=Vec3::new(0.0625,0.0625,0.0625);layer.min=layer.min-v;layer.max=layer.max+v;
    draw_helmet_box(out,&layer,base,yaw,scale,tile,true,light,tint)
}
fn draw_helmet_box(out:&mut Vec<GpuVertex>,p:&MobPart,base:Vec3,yaw:f32,scale:f32,tile:u32,padded:bool,light:[f32;2],tint:[f32;3]){
    for face in part_faces(p){let n=rotate(face.normal,0.,yaw,0.);
        for i in [0usize,1,2,0,2,3]{let v=base+rotate(face.corners[i]*scale,0.,yaw,0.);let mut uv=face.uvs[i];if padded{uv[1]*=0.5;}
            out.push(GpuVertex{position:[v.x,v.y,v.z],normal:[n.x,n.y,n.z],color:[tint[0]*face.shade,tint[1]*face.shade,tint[2]*face.shade,1.],uv,tile,light});}
    }
}
pub(super) fn bow(out:&mut Vec<GpuVertex>,arm:&MobPart,base:Vec3,yaw:f32,scale:f32,limit:u32,light:[f32;2],tint:[f32;3],fallback:u16){
    let hand=Vec3::new((arm.min.x+arm.max.x)*0.5,arm.min.y+0.06,(arm.min.z+arm.max.z)*0.5);
    let local=arm.pivot+rotate(hand-arm.pivot,arm.pitch,arm.yaw,arm.roll);
    let center=base+rotate((local+Vec3::new(0.,0.05,-0.10))*scale,0.,yaw,0.);
    let Some(sprite)=crate::viewmodel::sprite_atlas().itens.get(&crate::item::ITEM_BOW).filter(|s|s.camada<limit)else{
        push_flat_drop(out,center,yaw,fallback,light);return;
    };
    let angle=0.62;let extent=1.45*scale;
    let orient=|v:Vec3|rotate(rotate(v,arm.pitch,arm.yaw,arm.roll+angle),0.,yaw,0.);
    for q in &sprite.malha{
        let n=orient(Vec3::new(q.normal[0],q.normal[1],q.normal[2]));
        for i in [0usize,1,2,0,2,3]{let p=q.corners[i];let v=center+orient(Vec3::new(p[0],p[1],p[2])*extent);
            out.push(GpuVertex{position:[v.x,v.y,v.z],normal:[n.x,n.y,n.z],color:[tint[0]*q.shade,tint[1]*q.shade,tint[2]*q.shade,1.],uv:q.uv[i],tile:sprite.camada,light});}
    }
}
#[test]
fn skeleton_trap_visual_native_head_bow_and_mounted_pose(){
    let mob=Mob::new(MobKind::Skeleton,Vec3::ZERO,71);let mut params=crate::mob_model::MobModelParams::idle();
    mounted_pose(&mut params.pose);assert!(params.pose.leg_l>1.4&&params.pose.leg_r>1.4);assert_eq!(params.pose.body_y,0.);
    let parts=crate::mob_model::live_mob_parts(&mob,&params);
    let head=parts.iter().find(|p|is_head(p)).unwrap();let arm=parts.iter().find(|p|is_mainhand_arm(p)).unwrap();
    let mut h=Vec::new();helmet(&mut h,head,Vec3::ZERO,0.,1.,Some(2000),[1.,0.],[1.;3]);
    assert_eq!(h.len(),36);assert!(h.iter().all(|v|v.tile==2000&&(0.0..=0.5).contains(&v.uv[1])));
    let mut b=Vec::new();bow(&mut b,arm,Vec3::ZERO,0.,1.,u32::MAX,[1.,0.],[1.;3],crate::texture::TILE_WOOL);
    assert!(!b.is_empty());let mut fallback=Vec::new();helmet(&mut fallback,head,Vec3::ZERO,0.,1.,None,[1.,0.],[1.;3]);assert_eq!(fallback.len(),36);
    assert!(h.iter().zip(&fallback).any(|(a,b)|a.position!=b.position));
    println!("SKELETON_TRAP_VISUAL_CORE_OK native_head_layer=1 padded_uv=1 extruded_bow=1 mounted_legs=1 capacity_fallback=1");
}
