//! Source-audited Java 1.21.1 composter shape semantics. Original Rust;
//! no models/assets. Outline level, collision/support and interaction are
//! separate shapes. No general/normal registration.
use crate::math::{Aabb,IVec3,Vec3};
pub const HEIGHTS:[u8;9]=[2,3,5,7,9,11,13,15,15];
pub fn fill_top(level:u8)->Option<f32>{HEIGHTS.get(level as usize).map(|&n|f32::from(n)/16.)}
pub fn outline(at:IVec3,level:u8)->Option<[Aabb;5]>{
    let h=fill_top(level)?;
    let base=Vec3::new(at.x as f32,at.y as f32,at.z as f32);
    let mk=|lo:[f32;3],hi:[f32;3]|Aabb{min:base+Vec3::new(lo[0],lo[1],lo[2]),max:base+Vec3::new(hi[0],hi[1],hi[2])};
    Some([
        mk([0.,0.,0.],[1.,h,1.]),
        mk([0.,h,0.],[0.125,1.,1.]),
        mk([0.875,h,0.],[1.,1.,1.]),
        mk([0.125,h,0.],[0.875,1.,0.125]),
        mk([0.125,h,0.875],[0.875,1.,1.]),
    ])
}
pub fn collision(at:IVec3)->[Aabb;5]{outline(at,0).unwrap()}
pub fn support(at:IVec3)->[Aabb;5]{collision(at)}
pub fn interaction(at:IVec3)->Aabb{Aabb::block(at)}
/// Outside-origin selection adapter. Java's interaction shape overrides
/// only the face when strictly closer, never the actual outline distance.
/// Exact Java interior/tie handling and double-coordinate edge precision
/// are not claimed by this native f32 helper.
pub fn selection_ray(at:IVec3,level:u8,o:Vec3,d:Vec3,max:f32)->Option<(f32,IVec3)>{
    fn face(b:Aabb,o:Vec3,d:Vec3,t:f32)->Option<IVec3>{
        let p=o+d*t;
        [(d.x,p.x-b.min.x,IVec3::new(-1,0,0)),(-d.x,p.x-b.max.x,IVec3::new(1,0,0)),
        (d.y,p.y-b.min.y,IVec3::new(0,-1,0)),(-d.y,p.y-b.max.y,IVec3::new(0,1,0)),
        (d.z,p.z-b.min.z,IVec3::new(0,0,-1)),(-d.z,p.z-b.max.z,IVec3::new(0,0,1))]
        .into_iter().filter(|(a,e,_)|*a>0.&&e.abs()<1e-5).max_by(|a,b|a.0.total_cmp(&b.0)).map(|r|r.2)
    }
    let boxes=outline(at,level)?;
    if boxes.iter().any(|b|o.x>b.min.x&&o.x<b.max.x&&o.y>b.min.y&&o.y<b.max.y&&o.z>b.min.z&&o.z<b.max.z){return None;}
    let (dist,b)=boxes.into_iter().filter_map(|b|crate::endgame::ray_hit_aabb(b,o,d,max).map(|t|(t,b))).min_by(|a,b|a.0.total_cmp(&b.0))?;
    let mut normal=face(b,o,d,dist)?;
    let full=interaction(at);
    if let Some(other)=crate::endgame::ray_hit_aabb(full,o,d,max){
        if other<dist {if let Some(f)=face(full,o,d,other){normal=f;}}
    }
    Some((dist,normal))
}
/// Data for Java level event 1500; no claim actual client particle
/// renderer/sound is attached. Gaussian draws are caller-supplied.
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Particle{pub position:[f64;3],pub motion:[f64;3]}
#[derive(Clone,Debug,PartialEq)]
pub struct FillFeedback{pub sound:&'static str,pub volume:f32,pub pitch:f32,pub particles:[Particle;10]}
pub fn feedback(at:IVec3,level:u8,success:bool,mut gaussian:impl FnMut()->f64,mut uniform:impl FnMut()->f32)->Option<FillFeedback>{
    let top=f64::from(fill_top(level)?)+0.03125;
    let mut particles=[Particle{position:[0.;3],motion:[0.;3]};10];
    for p in &mut particles{
        let g=[gaussian(),gaussian(),gaussian()];
        let r=[uniform(),uniform(),uniform()];
        if g.iter().any(|x|!x.is_finite())||r.iter().any(|x|!(0.0..1.0).contains(x)){return None;}
        p.motion=g.map(|x|0.02*x);
        // Java source uses promoted float constants and nextFloat;
        // verified exact double literals, not approximated decimal.
        p.position=[f64::from(at.x)+0.13124999403953552+0.737500011920929*f64::from(r[0]),
            f64::from(at.y)+top+(1.-top)*f64::from(r[1]),
            f64::from(at.z)+0.13124999403953552+0.737500011920929*f64::from(r[2])];
    }
    Some(FillFeedback{sound:if success{"block.composter.fill_success"}else{"block.composter.fill"},volume:1.,pitch:1.,particles})
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn composter_shape_nine_outline_collision_support_and_feedback(){
        let p=IVec3::new(-12,150,8);
        let c=collision(p);assert_eq!(c,support(p));assert_eq!(interaction(p),Aabb::block(p));
        for i in 0..=8{
            let o=outline(p,i).unwrap();let h=f32::from(HEIGHTS[i as usize])/16.;
            assert_eq!(o[0].max.y,150.+h);
            let volume=|b:&Aabb|(b.max.x-b.min.x)*(b.max.y-b.min.y)*(b.max.z-b.min.z);
            assert_eq!(o.iter().map(volume).sum::<f32>(),1.-0.75*0.75*(1.-h));
            assert!(o.iter().skip(1).all(|b|b.max.y==151.));
            for success in [false,true]{
                let calls=std::cell::RefCell::new(Vec::new());
                let f=feedback(p,i,success,||{calls.borrow_mut().push('g');0.5},||{calls.borrow_mut().push('u');0.5}).unwrap();
                assert_eq!(calls.into_inner(),['g','g','g','u','u','u'].repeat(10));
                assert_eq!(f.particles.len(),10);assert_eq!((f.volume,f.pitch),(1.,1.));
                assert_eq!(f.sound,if success{"block.composter.fill_success"}else{"block.composter.fill"});
                assert_eq!(f.particles[0].motion,[0.01;3]);
                let top=f64::from(h)+0.03125;
                assert_eq!(f.particles[0].position[1],150.+top+(1.-top)*0.5);
            }
        }
        assert_eq!(outline(p,7),outline(p,8));assert!(outline(p,9).is_none());
        assert!(feedback(p,0,true,||f64::NAN,||0.5).is_none());assert!(feedback(p,0,true,||0.,||1.).is_none());
        println!("COMPOSTER_SHAPE_FEEDBACK_OK outlines=9 collision_constant=1 support_constant=1 interaction_full=1 particles=180 draw_order=1 invalid_samples_refused=2 no_render_audio=1");
    }
}
#[cfg(all(test,feature="qa-composter-shape"))]
#[test]
fn composter_shape_actual_rays_and_collision_constant(){
    use crate::{block::COMPOSTER,composter_rack::{Rack,SEED},composter::PlayerUse,item::{ItemRegistry,ItemStack,ITEM_PUMPKIN_PIE},math::Vec3};
    let mut w=crate::world::World::new(SEED);let p=IVec3::new(4,150,4);
    w.set_block_quiet(p,COMPOSTER);
    let ordinary=w.collision_boxes(p);assert_ne!(ordinary,collision(p));
    let mut r=Rack::default();let reg=ItemRegistry::new();let mut slot=Some(ItemStack::new(&reg,ITEM_PUMPKIN_PIE,16));
    let origin=Vec3::new(4.5,152.,4.5);let down=Vec3::new(0.,-1.,0.);
    for level in 0..=8{
        if level==8{for _ in 0..20{r.tick(&w);}}
        w.qa_composter=Some(r);
        let outline_hit=crate::raycast::raycast_selection(&w,origin,down,3.).unwrap();
        let solid=crate::raycast::raycast_collision(&w,origin,down,3.).unwrap();
        assert_eq!(outline_hit.block,p);assert_eq!(outline_hit.normal,IVec3::new(0,1,0));
        assert_eq!(outline_hit.distance,2.-fill_top(level).unwrap());
        assert_eq!(solid.block,p);assert_eq!(solid.distance,1.875);
        assert_eq!(w.collision_boxes(p),collision(p));
        r=w.qa_composter.take().unwrap();
        if level<7{assert!(matches!(r.use_item(&w,p,&mut slot,&reg,false,false,||0.),PlayerUse::Success{debit:true,..}));}
    }
    // Enter through the top opening then hit the inside east wall. True
    // wall distance retained; nearer full-cube hit overrides face to UP.
    let from=Vec3::new(4.25,151.25,4.5);
    let direction=Vec3::new(0.6,-0.8,0.);
    let (t,n)=selection_ray(p,0,from,direction,3.).unwrap();
    let expected=(4.875-4.25)/0.6;
    assert!((t-expected).abs()<1e-5);assert_eq!(n,IVec3::new(0,1,0));
    // Miss outline from cavity interior when pointing upward: full-cube
    // interaction alone cannot create a hit.
    assert!(selection_ray(p,0,Vec3::new(4.5,150.5,4.5),Vec3::new(0.,1.,0.),1.).is_none());
    w.qa_composter=None;assert_eq!(w.collision_boxes(p),ordinary);
    println!("COMPOSTER_ACTUAL_RAY_SHAPE_OK outline_distances=9 collision_constant=9 face_override_only=1 outline_miss=1 normal_control_exact=1 inside_ties_not_claimed=1");
}
