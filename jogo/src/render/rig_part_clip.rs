//! G78 proof-only post-pack side rejection. Static or bounded fract-only
//! spans; any active trig branch is retained because WGSL sin/cos accuracy
//! is only guaranteed for [-pi,pi]. No shader, pose, track or CAP changes.
use super::{carving::Mesh,carving::Vertex};
use crate::math::Mat4;
const EPS:f64=f32::EPSILON as f64;
const COORD:f64=65_536.;
const LOCAL:f64=64.;
const BASIS:f64=64.;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) enum Rig {Brasa,Trama,Forja,Alazao}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) enum Side {Left,Right,Bottom,Top}
impl Side{
    fn pairs(self)->(usize,f64){match self{Self::Left=>(0,1.),Self::Right=>(0,-1.),Self::Bottom=>(1,1.),Self::Top=>(1,-1.)}}
}
#[derive(Clone,Copy,Debug)]
struct Interval{lo:f64,hi:f64}
impl Interval{
    fn point(v:f64)->Self{Self{lo:v,hi:v}}
    fn union(self,b:Self)->Self{Self{lo:self.lo.min(b.lo),hi:self.hi.max(b.hi)}}
    fn mul(self,b:f64)->Self{if b>=0.{Self{lo:self.lo*b,hi:self.hi*b}}else{Self{lo:self.hi*b,hi:self.lo*b}}}
    fn add(self,b:Self)->Self{Self{lo:self.lo+b.lo,hi:self.hi+b.hi}}
    fn abs(self)->f64{self.lo.abs().max(self.hi.abs())}
    fn pad(self,e:f64)->Self{Self{lo:self.lo-e,hi:self.hi+e}}
}
#[derive(Clone,Copy,Debug)]
pub(super) struct Instance{pub basis:[[f32;4];3],pub origin:[f32;4],pub style:[f32;4]}
#[derive(Clone)]
pub(super) struct Bounds{
    rig:Rig,local:[Interval;3],kinds:u16,
    // Immutable referenced positions/materials, only for independent proof validation.
    witness:Vec<([f32;3],u32)>,
}
fn kind(r:Rig,m:u32)->u32{match r{Rig::Forja=>(m&63)%10,_=>m%16}}
fn local_ok(p:[f32;3])->bool{p.into_iter().all(|v|v.is_finite()&&(v as f64).abs()<=LOCAL)}
fn valid_i(i:Instance)->bool{
    i.origin.into_iter().chain(i.style).all(|v|v.is_finite()&&(v as f64).abs()<=COORD)
    &&i.basis.into_iter().flatten().all(|v|v.is_finite()&&(v as f64).abs()<=BASIS)
}
fn valid_m(m:&Mat4)->bool{m.iter().flatten().all(|v|v.is_finite()&&(*v as f64).abs()<=COORD)}
fn ik(k:u32)->u16{1u16<<k}
fn has(kinds:u16,k:u32)->bool{kinds&ik(k)!=0}
impl Bounds{
    pub(super) fn from_mesh(mesh:&Mesh,rig:Rig)->Vec<Option<Self>>{
        mesh.spans.iter().map(|span|{
            let mut witness=Vec::with_capacity(span.len());
            let mut bound:Option<[Interval;3]>=None;let mut kinds=0u16;
            for idx in span.clone(){
                let v:&Vertex=mesh.vertices.get(*mesh.indices.get(idx as usize)? as usize)?;
                if !local_ok(v.pos){return None;}
                kinds|=ik(kind(rig,v.material));
                let p=v.pos.map(|x|Interval::point(x as f64));
                bound=Some(if let Some(b)=bound{std::array::from_fn(|j|b[j].union(p[j]))}else{p});
                witness.push((v.pos,v.material));
            }
            Some(Self{rig,local:bound?,kinds,witness})
        }).collect()
    }
}
// The proof may retain more than necessary. An active trig operation
// is unconditionally ineligible. This avoids assuming bounded results
// outside the WGSL accuracy interval; no approximation of unknown math.
// Every permitted displacement is exact static or finite fract-only.
// Finite inputs bounded here keep x-floor(x) in [0,1], including 1 due
// to rounding allowed by WGSL; local q operation gets outward padding.
fn local_envelope(r:Rig,k:u16,i:Instance,mut p:[Interval;3])->Option<[Interval;3]>{
    if !valid_i(i){return None;}
    let trig=match r{
        Rig::Brasa=>has(k,9)||has(k,11)||(i.basis[1][3]==0.&&(has(k,3)||has(k,4))),
        Rig::Trama=>i.basis[1][3]==0.&&has(k,8),
        Rig::Forja=>(4..=7).any(|x|has(k,x)),
        Rig::Alazao=>has(k,6)||(has(k,2)&&(i.basis[0][3]==1.||i.basis[0][3]==3.)),
    };
    if trig{return None;}
    // Source constants explicitly represented as f32. Local addition
    // roundoff is bounded by 32 ulps of a conservative magnitude.
    let z=match r{
        Rig::Brasa if has(k,10)=>Interval{lo:0.,hi:0.48f32 as f64},
        Rig::Trama if i.basis[1][3]==0.&&has(k,10)=>Interval{lo:-(0.095f32 as f64),hi:0.},
        _=>Interval::point(0.),
    };
    if z.lo!=0.||z.hi!=0.{
        p[2]=p[2].add(z).pad(64.*EPS*(p[2].abs()+2.*z.abs()).max(1.));
    }
    Some(p)
}
fn world_bounds(p:[Interval;3],i:Instance)->[Interval;3]{
    // Shader is column-major mat3(x.xyz,y.xyz,z.xyz)*q + origin.
    std::array::from_fn(|j|{
        let mut w=Interval::point(i.origin[j] as f64);
        let mut s=w.abs();
        for k in 0..3{
            let a=i.basis[k][j] as f64;let q=p[k].mul(a);
            w=w.add(q);s+=q.abs();
        }
        // At most three products, three adds plus origin; 32 EPS
        // covers the sum of term magnitudes with ample conservative
        // budget for permitted regrouping/fusion/rounding and FTZ.
        w.pad(32.*EPS*s.max(1.))
    })
}
fn side_upper(w:[Interval;3],m:&Mat4,side:Side)->(f64,f64){
    let (axis,sign)=side.pairs();
    let mut hi=m[3][3] as f64+sign*m[3][axis] as f64;
    let mut magnitude=(m[3][3] as f64).abs()+(m[3][axis] as f64).abs();
    for k in 0..3{
        let c=(m[k][3] as f64)+sign*(m[k][axis] as f64);
        hi+=w[k].mul(c).hi;
        magnitude+=((m[k][3] as f64).abs()+(m[k][axis] as f64).abs())*w[k].abs();
    }
    // Independent camera-dot component error; strict outside margin.
    // Clip z adjustments in the four immutable shaders do not enter
    // either homogeneous side formula.
    (hi,(32.*EPS*magnitude.max(1.)).max(0.002))
}
impl Bounds{
    pub(super) fn reject(&self,i:Instance,m:&Mat4)->Option<Side>{
        if !valid_m(m){return None;}
        let p=local_envelope(self.rig,self.kinds,i,self.local)?;
        let w=world_bounds(p,i);
        if w.iter().any(|v|v.abs()>COORD){return None;}
        [Side::Left,Side::Right,Side::Bottom,Side::Top].into_iter().find(|&side|{
            let (hi,e)=side_upper(w,m,side);
            hi.is_finite()&&e.is_finite()&&hi < -e
        })
    }
    /// Independent per-index witness. Unlike candidate's aggregate
    /// span AABB, enumerate every referenced vertex's local displacement
    /// corner box, transformed to world interval, then enumerate world
    /// corners and evaluate clip components separately.
    pub(super) fn prove_rejected(&self,i:Instance,m:&Mat4,side:Side)->bool{
        if !valid_m(m)||!valid_i(i)||self.witness.is_empty(){return false;}
        let (axis,sign)=side.pairs();
        for (vertex,mat) in &self.witness{
            // Independent shader position branches for this actual
            // indexed material. Do not reuse aggregate eligibility or
            // local/world interval implementation from the candidate.
            let material=*mat;let b=i.basis;
            let kind16=material%16;
            let mut z0=vertex[2] as f64;let mut z1=z0;
            match self.rig{
                Rig::Brasa=>{
                    if kind16==9||kind16==11||((kind16==3||kind16==4)&&b[1][3]==0.){return false;}
                    if kind16==10{z1+=0.48f32 as f64;let e=32.*EPS*(z0.abs().max(z1.abs())+0.48).max(1.);z0-=e;z1+=e;}
                },
                Rig::Trama=>{
                    if kind16==8&&b[1][3]==0.{return false;}
                    if kind16==10&&b[1][3]==0.{z0-=0.095f32 as f64;let e=32.*EPS*(z0.abs().max(z1.abs())+0.095).max(1.);z0-=e;z1+=e;}
                },
                Rig::Forja=>{if (4..=7).contains(&((material&63)%10)){return false;}},
                Rig::Alazao=>{
                    if kind16==6||(kind16==2&&(b[0][3]==1.||b[0][3]==3.)){return false;}
                }
            }
            for z in [z0,z1]{
                let q=[vertex[0] as f64,vertex[1] as f64,z];
                let mut center=[0.;3];let mut error=[0.;3];
                for row in 0..3{
                    let terms=[i.origin[row] as f64,b[0][row] as f64*q[0],b[1][row] as f64*q[1],b[2][row] as f64*q[2]];
                    center[row]=terms.iter().sum();
                    error[row]=32.*EPS*terms.iter().map(|x|x.abs()).sum::<f64>().max(1.);
                    if center[row].abs()+error[row]>COORD{return false;}
                }
                for corner in 0..8{
                    let q:[f64;4]=[
                        center[0]+if corner&1!=0{error[0]}else{-error[0]},
                        center[1]+if corner&2!=0{error[1]}else{-error[1]},
                        center[2]+if corner&4!=0{error[2]}else{-error[2]},1.];
                    let clip=|row:usize| -> (f64,f64) {
                        let terms:[f64;4]=std::array::from_fn(|k|m[k][row] as f64*q[k]);
                        (terms.iter().sum(),terms.iter().map(|x|x.abs()).sum())
                    };
                    let (cw,sw)=clip(3);let(cx,sx)=clip(axis);
                    let max=32.*EPS*(sw+sx).max(1.);
                    if !cw.is_finite()||!cx.is_finite()||cw+sign*cx>=-max.max(0.002){return false;}
                }
            }
        }
        true
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    fn inst(x:f32,y:f32,z:f32)->Instance{Instance{basis:[[1.,0.,0.,0.],[0.,1.,0.,0.],[0.,0.,1.,0.]],origin:[x,y,z,0.],style:[0.;4]}}
    fn mat()->Mat4{[[1.,0.,0.,0.],[0.,1.,0.,0.],[0.,0.,1.,0.],[0.,0.,0.,1.]]}
    fn bounds(rig:Rig,k:u32)->Bounds{
        let v=[-0.1,0.,0.];
        Bounds{rig,local:v.map(|x|Interval{lo:x as f64,hi:x as f64+0.1}),kinds:ik(k),witness:vec![(v,k)]}
    }
    #[test]fn static_edges_and_fail_closed(){
        for rig in [Rig::Brasa,Rig::Trama,Rig::Forja,Rig::Alazao]{
            let b=bounds(rig,1);
            assert_eq!(b.reject(inst(0.,0.,0.),&mat()),None);
            assert_eq!(b.reject(inst(1.05,0.,0.),&mat()),None);
            let i=inst(3.,0.,0.);assert_eq!(b.reject(i,&mat()),Some(Side::Right));
            assert!(b.prove_rejected(i,&mat(),Side::Right));
            assert_eq!(b.reject(inst(f32::NAN,0.,0.),&mat()),None);
            assert_eq!(b.reject(inst(65_537.,0.,0.),&mat()),None);
        }
        for(r,k)in [(Rig::Brasa,9),(Rig::Brasa,11),(Rig::Brasa,3),(Rig::Trama,8),(Rig::Forja,4),(Rig::Alazao,6)]{
            assert_eq!(bounds(r,k).reject(inst(100.,0.,0.),&mat()),None);
        }
        let mut h=inst(100.,0.,0.);h.basis[0][3]=3.;
        assert_eq!(bounds(Rig::Alazao,2).reject(h,&mat()),None);
        for rig in [Rig::Brasa,Rig::Trama]{
            let b=bounds(rig,10);
            let i=inst(-3.,0.,0.);assert_eq!(b.reject(i,&mat()),Some(Side::Left));assert!(b.prove_rejected(i,&mat(),Side::Left));
        }
    }
}

#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub(super) struct Report{
    pub source_instances:usize,pub kept_instances:usize,
    pub source_indices:usize,pub kept_indices:usize,
    pub checked_rejections:usize,pub rejected_instances:usize,
    pub used_clip:bool,
}
