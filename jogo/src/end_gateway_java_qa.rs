//! Numeric End gateway reference contract for the procedural End profile.
//! No normal App routing, save, terrain decoration or assets.
use crate::{chunk::ChunkPos,math::IVec3,end_city_region_qa::Java48};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum Cell{Air,EndStone,Bedrock,OtherFull,NonFull}
impl Cell{pub(crate) fn full(self)->bool{matches!(self,Self::EndStone|Self::Bedrock|Self::OtherFull)}}
pub(crate) fn order(base:u64)->[u8;20]{
    let mut rng=Java48::new(base);let mut out=std::array::from_fn(|i|i as u8);
    for n in (2..=20).rev(){let i=rng.bounded(n as u32).unwrap()as usize;out.swap(n-1,i);}
    out.reverse();out
}
pub(crate) fn ring(index:u8)->Option<IVec3>{
    if index>=20{return None;}
    let angle=2.0*(-std::f64::consts::PI+(std::f64::consts::PI/20.0)*f64::from(index));
    Some(IVec3::new((96.0*angle.cos()).floor()as i32,75,(96.0*angle.sin()).floor()as i32))
}
#[derive(Clone,Copy,Debug,PartialEq)]
pub(crate) struct Tentative{pub x:f64,pub z:f64}
impl Tentative{pub fn chunk(self)->ChunkPos{ChunkPos::new((self.x/16.0).floor()as i32,(self.z/16.0).floor()as i32)}
    pub fn fallback_center(self)->IVec3{IVec3::new((self.x+0.5).floor()as i32,75,(self.z+0.5).floor()as i32)}}
pub(crate) fn tentative(origin:IVec3,mut empty:impl FnMut(ChunkPos)->Option<bool>)->Option<Tentative>{
    let (x,z)=(f64::from(origin.x),f64::from(origin.z));let norm=(x*x+z*z).sqrt();
    if norm<1e-4{return None;}
    let (nx,nz)=(x/norm,z/norm);
    let mut p=Tentative{x:nx*1024.0,z:nz*1024.0};
    let mut remaining=16;
    loop{
        if empty(p.chunk())?||remaining==0{break;}remaining-=1;
        p.x+=nx*(-16.0);p.z+=nz*(-16.0);
    }
    remaining=16;
    loop{
        if !empty(p.chunk())?||remaining==0{break;}remaining-=1;
        p.x+=nx*16.0;p.z+=nz*16.0;
    }
    Some(p)
}
/// Scan eligible End Stone blocks in this entire chunk. The direct
/// 1.21.1 method retains the mutable betweenClosed cursor when it
/// finds a candidate; the cursor ends at the maximum corner. Preserve
/// that observable quirk (the following tallest-block search finds the
/// true surface), rather than returning an invented immutable copy.
/// The bounds are the min/max of y=30 and highest section's top,
/// matching Java's inclusive BlockPos iteration even on low islands.
pub(crate) fn candidate(at:ChunkPos,highest_section_y:i32,mut cell:impl FnMut(IVec3)->Option<Cell>)->Option<Option<IVec3>>{
    if !(0..256).contains(&highest_section_y)||highest_section_y%16!=0{return None;}
    let (ox,oz)=at.origin();let top=highest_section_y+15;
    let mut best=None;let mut dist=i64::MAX;
    for z in oz..oz+16{for y in 30.min(top)..=30.max(top){for x in ox..ox+16{
        let p=IVec3::new(x,y,z);
        if cell(p)?!=Cell::EndStone||cell(p+IVec3::new(0,1,0))?.full()||cell(p+IVec3::new(0,2,0))?.full(){continue;}
        let d=[x,y,z].into_iter().map(|v|{let n=2*i64::from(v)+1;n*n}).sum::<i64>();
        if d<dist{best=Some(p);dist=d;}
    }}}
    Some(best.map(|_|IVec3::new(ox+15,30.max(top),oz+15)))
}
pub(crate) fn tallest(anchor:IVec3,radius:i32,include_center:bool,mut cell:impl FnMut(IVec3)->Option<Cell>)->Option<IVec3>{
    if !matches!(radius,5|16){return None;}
    let mut best=None;
    for dx in -radius..=radius{for dz in -radius..=radius{
        if dx==0&&dz==0&&!include_center{continue;}
        let lower=best.map_or(0,|p:IVec3|p.y);
        for y in (lower+1..256).rev(){
            let p=IVec3::new(anchor.x.checked_add(dx)?,y,anchor.z.checked_add(dz)?);
            let c=cell(p)?;
            if c.full()&&(include_center||c!=Cell::Bedrock){best=Some(p);break;}
        }
    }}
    Some(best.unwrap_or(anchor))
}
fn blockpos_seed(p:IVec3)->u64{
    ((i64::from(p.x)as u64&0x3ff_ffff)<<38)|((i64::from(p.z)as u64&0x3ff_ffff)<<12)|(i64::from(p.y)as u64&0xfff)
}
/// Original procedural fallback, not the historical eight fixed islands.
/// Ordered positions only; callers must keep edits and persistence explicit.
pub(crate) fn fallback_island(center:IVec3)->Vec<IVec3>{
    let mut rng=Java48::new(blockpos_seed(center));let mut radius=4.0+rng.bounded(3).unwrap()as f32;let mut dy=0;
    let mut out=Vec::new();
    while radius>0.5{
        let lo=(-radius).floor()as i32;let hi=radius.ceil()as i32;
        for x in lo..=hi{for z in lo..=hi{
            if (x*x+z*z)as f32<=(radius+1.0)*(radius+1.0){out.push(center+IVec3::new(x,dy,z));}
        }}
        radius-=0.5+rng.bounded(2).unwrap()as f32;dy-=1;
    }
    out
}
/// 45 writes, including the intentional air cavity.
pub(crate) fn gateway_cells(center:IVec3)->Vec<(IVec3,u8)>{
    let mut out=Vec::with_capacity(45);
    for z in -1i32..=1{for y in -2i32..=2{for x in -1i32..=1{
        let kind=if x==0&&y==0&&z==0{2}else if y==0{0}
            else if y.abs()==2{u8::from(x==0&&z==0)}
            else{u8::from(x==0||z==0)};
        out.push((center+IVec3::new(x,y,z),kind));
    }}}
    out
}
#[cfg(test)]
mod tests{
    use super::*;
    use std::fmt::Write as _;
    fn empty(mode:i32,p:ChunkPos)->bool{
        let (x,z)=(p.x,p.z);
        match mode{0=>true,1=>false,2=>(x+z).rem_euclid(3)!=0,3=>(x*31+z*17).rem_euclid(11)<7,
            4=>x*x+z*z<64*64,_=>x*x+z*z>=64*64}
    }
    fn state(mode:i32,p:IVec3)->Cell{
        if mode==0{return Cell::Air;}
        let top=match mode{1=>60,5=>10,6=>30,_=>40+(p.x*19+p.z*7+mode*13).rem_euclid(47)};
        if p.y==top&&mode>=3&&(p.x*5+p.z*9).rem_euclid(5)==0{return Cell::Bedrock;}
        if p.y==top||p.y==top-1||mode==4&&p.y==top+2{Cell::EndStone}else{Cell::Air}
    }
    fn position(p:Option<IVec3>)->String{p.map_or("none".into(),|p|format!("{} {} {}",p.x,p.y,p.z))}
    pub(super) fn canonical()->String{
        let mut out=String::new();
        for seed in [0,1,42,u64::MAX,1u64<<63,i64::MAX as u64,0x123456789abcdef]{
            write!(&mut out,"R {seed}").unwrap();
            for i in order(seed){write!(&mut out," {i}").unwrap();}out.push('\n');
        }
        for i in 0..20{
            let origin=ring(i).unwrap();writeln!(&mut out,"G {i} {}",position(Some(origin))).unwrap();
            for mode in 0..6{
                let mut probes=Vec::new();
                let p=tentative(origin,|p|{probes.push(format!("{},{}",p.x,p.z));Some(empty(mode,p))}).unwrap();
                writeln!(&mut out,"T {i} {mode} {} {} {}",p.x.to_bits(),p.z.to_bits(),probes.join(";")).unwrap();
            }
        }
        for mode in 0..7{for x in [-65,-1,0,37,96]{for z in [-67,0,63]{
            let anchor=IVec3::new(x,75,z);
            for include in [false,true]{
                let p=tallest(anchor,if include{16}else{5},include,|p|Some(state(mode,p))).unwrap();
                writeln!(&mut out,"H {mode} {x} {z} {} {}",u8::from(include),position(Some(p))).unwrap();
            }
            let highest=match mode{0|5=>0,6=>16,_=>112};
            let p=candidate(ChunkPos::new(x,z),highest,|p|Some(state(mode,p))).unwrap();
            writeln!(&mut out,"S {mode} {x} {z} {}",position(p)).unwrap();
        }}}
        let center=IVec3::new(12,75,-9);
        let cells=gateway_cells(center).into_iter().map(|(p,b)|format!("{},{},{},{b}",p.x-center.x,p.y-center.y,p.z-center.z)).collect::<Vec<_>>();
        writeln!(&mut out,"F {}",cells.join(";")).unwrap();
        for x in [-1024,-1,0,1024]{for z in [-1024,0,1024]{
            let center=IVec3::new(x,75,z);
            let cells=fallback_island(center).into_iter().map(|p|format!("{},{},{}",p.x-x,p.y-75,p.z-z)).collect::<Vec<_>>();
            writeln!(&mut out,"I {x} {z} {}",cells.join(";")).unwrap();
        }}
        out
    }
    #[test]
    fn end_gateway_java1211_digest_matrix(){
        let actual=canonical();let mut total=0;
        for row in include_str!("../qa/end-region/java1211-gateway-digests.txt").lines(){
            let f=row.split_whitespace().collect::<Vec<_>>();assert_eq!(f.len(),3);
            let prefix=format!("{} ",f[0]);let mut canonical=String::new();let mut n=0;
            for l in actual.lines().filter(|l|l.starts_with(&prefix)){writeln!(&mut canonical,"{l}").unwrap();n+=1;}
            assert_eq!(n,f[1].parse::<usize>().unwrap());assert_eq!(crate::updater::sha256_hex(canonical.as_bytes()),f[2]);total+=n;
        }
        assert_eq!(total,475);
        assert_eq!(ring(20),None);assert!(tentative(IVec3::new(0,75,0),|_|Some(true)).is_none());
        assert!(tentative(ring(0).unwrap(),|_|None).is_none());
        let f=gateway_cells(IVec3::new(0,75,0));
        assert_eq!((f.iter().filter(|x|x.1==0).count(),f.iter().filter(|x|x.1==1).count(),f.iter().filter(|x|x.1==2).count()),(32,12,1));
        println!("END_GATEWAY_JAVA1211_DIGEST_OK rows={total} ring_seeds=7 ring_positions=20 tentative=120 tallest=210 spawn=105 island=12 geometry=45 mutable_cursor_exact=1 explicit_air=32");
    }
    #[test]
    #[ignore="requires evidence-only official Java numeric gateway matrix"]
    fn end_gateway_java1211_direct_oracle(){
        let expected=std::fs::read_to_string(std::env::var_os("TECHCRAFT_TEST_END_GATEWAY_ORACLE").unwrap()).unwrap();
        let actual=canonical();
        let e=expected.lines().collect::<Vec<_>>();let a=actual.lines().collect::<Vec<_>>();
        assert_eq!(a.len(),e.len());
        for (i,(a,e)) in a.iter().zip(e.iter()).enumerate(){assert_eq!(a,e,"gateway row {}",i+1);}
        println!("END_GATEWAY_JAVA1211_DIRECT_OK rows={} ring_seeds=7 ring_positions=20 tentative=120 tallest=210 spawn=105 island=12 geometry=45",a.len());
    }
}
