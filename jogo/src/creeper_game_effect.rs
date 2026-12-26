//! Isolated fictional voxel-game effect: source-backed Java 1.21.1 raw
//! entity health-point and motion receipt with real engine collision
//! geometry. No application to player, mobs, terrain or inventory yet.
//! Source double-coordinate exposure traversal on the engine's actual
//! collision boxes. The boxes are still the current TechCraft shapes.
use crate::math::{Aabb,Vec3};
use crate::world::World;
pub(crate) type Point=[f64;3];
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum Power{Ordinary,Charged}
impl Power{fn diameter(self)->f64{match self{Self::Ordinary=>6.,Self::Charged=>12.}}}
#[derive(Clone,Copy,Debug,PartialEq)]
pub(crate) struct Coverage{pub visible:u32,pub total:u32}
impl Coverage{
    pub(crate) fn fraction(self)->f32{self.visible as f32/self.total as f32}
}
#[derive(Clone,Copy,Debug,PartialEq)]
pub(crate) struct Receipt{pub coverage:Coverage,pub distance_fraction:f64,pub raw_hp:f32,pub game_motion:Point}
fn finite(p:Point)->bool{p.into_iter().all(f64::is_finite)}
fn vec64(v:Vec3)->Point{[f64::from(v.x),f64::from(v.y),f64::from(v.z)]}
fn sub(a:Point,b:Point)->Point{std::array::from_fn(|i|a[i]-b[i])}
fn norm(a:Point)->f64{(a[0]*a[0]+a[1]*a[1]+a[2]*a[2]).sqrt()}
/// The sample grid uses the actual entity bounding box. Iterate original
/// floating steps (do not use an integer endpoint approximation). Missing
/// collision evidence is distinct from a known blocked sample.
pub(crate) fn sample_coverage(min:Point,max:Point,mut visible:impl FnMut(Point)->Option<bool>)->Option<Coverage>{
    if !finite(min)||!finite(max){return None;}
    let span=sub(max,min);
    // The current game's supported entities are small. Reject malformed
    // inputs rather than allow unbounded sample work in a voxel frame.
    if span.into_iter().any(|d|!(0.0..=16.).contains(&d)){return None;}
    let step=span.map(|d|1./(d*2.+1.));
    let offset=step.map(|d|(1.-(1./d).floor()*d)/2.);
    let mut out=Coverage{visible:0,total:0};
    let mut x=0.;
    while x<=1. {
        let mut y=0.;
        while y<=1. {
            let mut z=0.;
            while z<=1. {
                let p=[min[0]+x*span[0]+offset[0],min[1]+y*span[1],min[2]+z*span[2]+offset[2]];
                out.visible+=u32::from(visible(p)?);out.total+=1;z+=step[2];
            }
            y+=step[1];
        }
        x+=step[0];
    }
    (out.total>0).then_some(out)
}
/// The source damage calculator returns fractional f32 health points,
/// not an integer-truncated value. The entity loop admits distance<=1
/// and nonzero eye-direction; resistance affects motion only.
pub(crate) fn from_coverage(power:Power,center:Point,feet:Point,eye:Point,resistance:f64,coverage:Coverage)->Option<Receipt>{
    if !finite(center)||!finite(feet)||!finite(eye)||!resistance.is_finite()||!(0.0..=1.0).contains(&resistance)
        ||coverage.total==0||coverage.visible>coverage.total{return None;}
    let distance=norm(sub(feet,center))/power.diameter();
    let vector=sub(eye,center);let len=norm(vector);
    if !distance.is_finite()||distance>1.||len==0.||!len.is_finite(){return None;}
    let factor=(1.-distance)*f64::from(coverage.fraction());
    let raw=((factor*factor+factor)/2.*7.*power.diameter()+1.) as f32;
    Some(Receipt{coverage,distance_fraction:distance,raw_hp:raw,
        game_motion:vector.map(|v|v/len*factor*(1.-resistance))})
}
/// Source 1.21.1 shape clipping: first a 0.001 probe for an inside
/// hit, then entry faces with strict segment parameter 0<t<1 and a
/// 1e-7 transverse tolerance. In particular, a solid floor touched
/// only at the blast endpoint must not obstruct entity exposure.
fn clip_box_open(a:Aabb,start:Point,delta:Point)->bool{
    let min=vec64(a.min);let max=vec64(a.max);
    let probe:Point=std::array::from_fn(|i|start[i]+delta[i]*0.001);
    if (0..3).all(|i|min[i]<=probe[i]&&probe[i]<max[i]){return true;}
    const TOL:f64=1e-7;
    for axis in 0..3{
        let face=if delta[axis]>TOL{min[axis]}else if delta[axis]< -TOL{max[axis]}else{continue;};
        let t=(face-start[axis])/delta[axis];
        if !(t>0.&&t<1.){continue;}
        if (0..3).filter(|&i|i!=axis).all(|i|{
            let p=start[i]+t*delta[i];min[i]-TOL<p&&p<max[i]+TOL
        }){return true;}
    }
    false
}
/// Source traversal uses a slight extension at both endpoints to
/// enumerate candidate voxels, but intersects their shapes against
/// the *original* segment. Missing resident data remains unknown.
fn exposure_visible(world:&World,start:Point,end:Point)->Option<bool>{
    if !finite(start)||!finite(end){return None;}
    let delta=sub(end,start);
    if delta==[0.;3]{return Some(true);}
    let length_squared=delta.iter().map(|x|x*x).sum::<f64>();
    if length_squared>32.*32.{return None;}
    let from:Point=std::array::from_fn(|i|start[i]-delta[i]*1e-7);
    let to:Point=std::array::from_fn(|i|end[i]+delta[i]*1e-7);
    let span=sub(to,from);
    let mut at=from.map(|v|v.floor() as i32);
    let step:[i32;3]=std::array::from_fn(|i|if span[i]>0.{1}else if span[i]<0.{-1}else{0});
    let stride:Point=std::array::from_fn(|i|if step[i]==0{f64::INFINITY}else{f64::from(step[i])/span[i]});
    let mut next:Point=std::array::from_fn(|i|{
        if step[i]==0{return f64::INFINITY;}
        let frac=from[i]-f64::from(at[i]);
        stride[i]*if step[i]>0{1.-frac}else{frac}
    });
    for _ in 0..128{
        let cell=crate::math::IVec3::new(at[0],at[1],at[2]);
        if !world.is_resident(cell){return None;}
        if length_squared>=1e-7
            &&world.collision_boxes(cell).into_iter().any(|b|clip_box_open(b,start,delta)){return Some(false);}
        let axis=if next[0]<next[1]&&next[0]<next[2]{0}else if next[1]<next[2]{1}else{2};
        if next[axis]>1.{return Some(true);}
        at[axis]=at[axis].checked_add(step[axis])?;next[axis]+=stride[axis];
    }
    None
}

/// Distinguish an entity definitively outside the fictional game effect
/// from unknown collision evidence. The former must not veto terrain
/// processing or another entity's receipt.
#[derive(Clone,Copy,Debug,PartialEq)]
pub(crate) enum Admission { Outside, CoincidentDirection, Known(Receipt), Unknown }
pub(crate) fn classify_actual_geometry(world:&World,power:Power,center:Vec3,feet:Vec3,eye_y:f32,bounds:Aabb,resistance:f64)->Admission{
    if !crate::vehicle::finite(center)||!crate::vehicle::finite(feet)||!eye_y.is_finite()
        ||!resistance.is_finite()||!(0.0..=1.).contains(&resistance)||!world.is_resident(center.block_pos()){return Admission::Unknown;}
    let min=vec64(bounds.min);let max=vec64(bounds.max);
    if !finite(min)||!finite(max)||sub(max,min).into_iter().any(|d|!(0.0..=16.).contains(&d)){return Admission::Unknown;}
    let center64=vec64(center);let feet64=vec64(feet);let eye=vec64(Vec3::new(feet.x,eye_y,feet.z));
    if norm(sub(feet64,center64))>power.diameter(){return Admission::Outside;}
    if norm(sub(eye,center64))==0.{return Admission::CoincidentDirection;}
    let Some(coverage)=sample_coverage(min,max,|p|exposure_visible(world,p,center64))else{return Admission::Unknown;};
    match from_coverage(power,center64,feet64,eye,resistance,coverage){
        Some(r)=>Admission::Known(r),None=>Admission::Unknown,
    }
}
pub(crate) fn actual_geometry(world:&World,power:Power,center:Vec3,feet:Vec3,eye_y:f32,bounds:Aabb,resistance:f64)->Option<Receipt>{
    match classify_actual_geometry(world,power,center,feet,eye_y,bounds,resistance){Admission::Known(r)=>Some(r),_=>None}
}

#[test]
fn creeper_game_effect_grid_and_raw_fractional_hp(){
    let mut points=Vec::new();
    let coverage=sample_coverage([-0.3,0.,-0.3],[0.3,1.8,0.3],|p|{points.push(p);Some(true)}).unwrap();
    assert_eq!(coverage,Coverage{visible:45,total:45});
    assert!(points[0][0]>-0.3&&points[0][1]==0.&&points[0][2]>-0.3);
    let center=[0.,0.,0.];let feet=[3.,0.,0.];let eye=[3.,1.62,0.];
    let r=from_coverage(Power::Ordinary,center,feet,eye,0.,coverage).unwrap();
    assert_eq!(r.raw_hp,16.75);assert_eq!(r.distance_fraction,0.5);
    assert!((norm(r.game_motion)-0.5).abs()<1e-10);
    let r=from_coverage(Power::Charged,center,feet,eye,0.5,coverage).unwrap();
    assert_eq!(r.raw_hp,56.125);assert!((norm(r.game_motion)-0.375).abs()<1e-10);
    let blocked=Coverage{visible:0,total:45};
    let r=from_coverage(Power::Ordinary,center,feet,eye,0.,blocked).unwrap();assert_eq!(r.raw_hp,1.);assert_eq!(r.game_motion,[0.;3]);
    assert!(from_coverage(Power::Ordinary,center,[6.01,0.,0.],eye,0.,coverage).is_none());
    assert_eq!(from_coverage(Power::Ordinary,center,[6.,0.,0.],[6.,1.,0.],0.,coverage).unwrap().raw_hp,1.);
    assert!(from_coverage(Power::Ordinary,center,feet,center,0.,coverage).is_none());
    assert!(sample_coverage([0.;3],[1.;3],|_|None).is_none());
    println!("CREEPER_GAME_EFFECT_GRID_OK samples45=1 source_f32_fractional=1 distance_feet=1 eye_direction=1 resistance_motion_only=1 boundary=1");
}
#[test]
fn creeper_game_effect_actual_collision_cover_and_missing(){
    use crate::{block::{AIR,STONE,STONE_SLAB_BOTTOM},chunk::ChunkPos,math::IVec3};
    let mut w=World::new(73);w.ensure_chunk(ChunkPos::new(0,0));
    for x in 3..11{for z in 2..8{for y in 249..254{
        w.set_block_quiet(IVec3::new(x,y,z),if y==249{STONE}else{AIR});
    }}}
    let center=Vec3::new(5.5,250.1,4.5);let feet=Vec3::new(8.5,250.,4.5);
    let bounds=Aabb{min:feet-Vec3::new(0.3,0.,0.3),max:feet+Vec3::new(0.3,1.8,0.3)};
    let clear=actual_geometry(&w,Power::Ordinary,center,feet,251.62,bounds,0.).unwrap();assert_eq!(clear.coverage.visible,clear.coverage.total);
    for z in 3..=5{w.set_block_quiet(IVec3::new(7,250,z),STONE_SLAB_BOTTOM);}
    let partial=actual_geometry(&w,Power::Ordinary,center,feet,251.62,bounds,0.).unwrap();
    assert!(partial.coverage.visible>0&&partial.coverage.visible<clear.coverage.visible);
    for z in 3..=5{for y in 250..=252{w.set_block_quiet(IVec3::new(7,y,z),STONE);}}
    let blocked=actual_geometry(&w,Power::Ordinary,center,feet,251.62,bounds,0.).unwrap();
    assert_eq!(blocked.coverage.visible,0);assert_eq!(blocked.raw_hp,1.);
    assert!(partial.raw_hp>blocked.raw_hp&&partial.raw_hp<clear.raw_hp);
    // Cached world coverage: a missing target chunk cannot be assumed clear.
    let far=Vec3::new(17.5,250.,4.5);
    let bounds=Aabb{min:far-Vec3::new(0.3,0.,0.3),max:far+Vec3::new(0.3,1.8,0.3)};
    assert!(actual_geometry(&w,Power::Charged,Vec3::new(12.5,250.,4.5),far,251.62,bounds,0.).is_none());
    println!("CREEPER_GAME_EFFECT_WORLD_OK actual_clear={} partial={} full={} missing_refused=1 no_terrain_write_by_calculator=1",clear.coverage.visible,partial.coverage.visible,blocked.coverage.visible);
}

#[test]
fn creeper_game_effect_actual_entity_admission_distinguishes_outside_and_unknown(){
    use crate::{block::AIR,chunk::ChunkPos,math::IVec3};
    let mut w=World::new(73);w.ensure_chunk(ChunkPos::new(0,0));
    for x in 0..16{for z in 0..16{for y in 249..253{w.set_block_quiet(IVec3::new(x,y,z),AIR);}}}
    let center=Vec3::new(8.5,250.,8.5);
    let box_at=|feet:Vec3|Aabb{min:feet-Vec3::new(0.3,0.,0.3),max:feet+Vec3::new(0.3,1.8,0.3)};
    let boundary=Vec3::new(14.5,250.,8.5);
    let Admission::Known(on)=classify_actual_geometry(&w,Power::Ordinary,center,boundary,251.62,box_at(boundary),0.)else{panic!("boundary not admitted")};
    assert_eq!(on.raw_hp,1.);assert_eq!(on.game_motion,[0.;3]);
    let outside=Vec3::new(20.5,250.,8.5);
    assert_eq!(classify_actual_geometry(&w,Power::Ordinary,center,outside,251.62,box_at(outside),0.),Admission::Outside);
    // Same actual body is inside charged radius, but its chunk is absent.
    assert_eq!(classify_actual_geometry(&w,Power::Charged,center,outside,251.62,box_at(outside),0.),Admission::Unknown);
    assert_eq!(classify_actual_geometry(&w,Power::Ordinary,center,center,250.,box_at(center),0.),Admission::CoincidentDirection);
    assert_eq!(classify_actual_geometry(&w,Power::Ordinary,outside,center,251.62,box_at(center),0.),Admission::Unknown);
    assert_eq!(classify_actual_geometry(&w,Power::Ordinary,center,boundary,251.62,box_at(boundary),f64::NAN),Admission::Unknown);
    println!("CREEPER_GAME_ENTITY_ADMISSION_OK boundary_hp1=1 outside_no_query=1 charged_unknown=1 coincident_no_effect=1 missing_center_unknown=1");
}

#[test]
fn creeper_game_effect_source_open_endpoint_floor_and_known_obstruction(){
    use crate::{block::{AIR,STONE},world::World,chunk::ChunkPos,math::IVec3};
    let mut w=World::new(73);w.ensure_chunk(ChunkPos::new(0,0));
    for x in 2..14{for z in 2..14{for y in 249..254{
        w.set_block_quiet(IVec3::new(x,y,z),if y==249{STONE}else{AIR});
    }}}
    let center=[5.5,250.,8.5];
    assert_eq!(exposure_visible(&w,[8.5,251.3,8.5],center),Some(true));
    assert_eq!(exposure_visible(&w,[8.5,251.3,8.5],[5.5,249.999,8.5]),Some(false));
    assert_eq!(exposure_visible(&w,[8.5,250.,8.5],center),Some(true));
    let body=crate::mobs::Mob::new(crate::mobs::MobKind::Cow,Vec3::new(8.5,250.,8.5),101);
    let r=actual_geometry(&w,Power::Ordinary,Vec3::new(5.5,250.,8.5),body.pos,251.3,body.aabb(),0.).unwrap();
    assert_eq!(r.coverage.visible,r.coverage.total);assert_eq!(r.raw_hp,16.75);
    for z in 7..=9{for y in 250..=252{w.set_block_quiet(IVec3::new(7,y,z),STONE);}}
    let blocked=actual_geometry(&w,Power::Ordinary,Vec3::new(5.5,250.,8.5),body.pos,251.3,body.aabb(),0.).unwrap();
    assert_eq!(blocked.coverage.visible,0);assert_eq!(blocked.raw_hp,1.);
    assert_eq!(exposure_visible(&w,[7.5,251.,8.5],center),Some(false));
    assert_eq!(exposure_visible(&w,[15.5,251.,8.5],[17.5,250.,8.5]),None);
    println!("CREEPER_GAME_EFFECT_ENDPOINT_OK exact_floor=1 inside_floor_blocked=1 real_clear_cow=1 wall=1 inside=1 absent_refused=1");
}
