//! Evidence-gated plant planning. This module is deliberately not a worldgen
//! hook: chunk decoration ordering and the mature flower representation must
//! be resolved before committing any of its placements to the game.
use crate::{end_city_region_qa::Java48,math::IVec3};
use std::collections::HashMap;

#[derive(Clone,Copy,Debug,Eq,PartialEq)]
enum Cell { Air, EndStone, Other, Stem(u8), Flower(u8) }
const DIR:[IVec3;6]=[
    IVec3::new(0,-1,0),IVec3::new(0,1,0),IVec3::new(0,0,-1),
    IVec3::new(0,0,1),IVec3::new(-1,0,0),IVec3::new(1,0,0)];
const HORIZONTAL:[usize;4]=[2,5,3,4];
const OPPOSITE:[usize;6]=[1,0,3,2,5,4];
// Xoroshiro128++ (public algorithm) with independently verified worldgen
// bit projection and the Java signed-half nextLong contract.
struct DecorationRandom{lo:u64,hi:u64}
fn mix(mut n:u64)->u64{
    n=(n^(n>>30)).wrapping_mul(0xbf58476d1ce4e5b9);
    n=(n^(n>>27)).wrapping_mul(0x94d049bb133111eb);
    n^(n>>31)
}
impl DecorationRandom{
    fn new(seed:u64)->Self{
        let base=seed^0x6a09e667f3bcc909;
        Self{lo:mix(base),hi:mix(base.wrapping_add(0x9e3779b97f4a7c15))}
    }
    fn bits(&mut self,n:u32)->u32{
        let lo=self.lo;let hi=self.hi;
        let result=lo.wrapping_add(hi).rotate_left(17).wrapping_add(lo);
        let diff=lo^hi;
        self.lo=lo.rotate_left(49)^diff^(diff<<21);self.hi=diff.rotate_left(28);
        (result>>(64-n))as u32
    }
    fn next_long(&mut self)->u64{
        let hi=self.bits(32)as i32 as i64;
        let lo=self.bits(32)as i32 as i64;
        (hi<<32).wrapping_add(lo)as u64
    }
    fn bounded(&mut self,n:u32)->Option<u32>{
        if n==0||n>i32::MAX as u32{return None;}
        if n.is_power_of_two(){return Some(((u64::from(n)*u64::from(self.bits(31)))>>31)as u32);}
        loop{let x=self.bits(31);let y=x%n;if x-y<=i32::MAX as u32-(n-1){return Some(y);}}
    }
    fn chorus(world:u64,x:i32,z:i32)->(u64,Self){
        let mut src=Self::new(world);
        let a=src.next_long()|1;let b=src.next_long()|1;
        let dec=(x as i64 as u64).wrapping_mul(a).wrapping_add((z as i64 as u64).wrapping_mul(b))^world;
        // End has only chorus at vegetation step 9 (placed feature index 0).
        (dec,Self::new(dec.wrapping_add(90_000)))
    }
}
trait Draw{fn sample(&mut self,n:u32)->Option<u32>;}
impl Draw for Java48{fn sample(&mut self,n:u32)->Option<u32>{self.bounded(n)}}
impl Draw for DecorationRandom{fn sample(&mut self,n:u32)->Option<u32>{self.bounded(n)}}
fn pipe(cell:Cell)->bool{matches!(cell,Cell::Stem(_)|Cell::Flower(_))}
struct Plan<F>{
    source:F,
    changes:HashMap<IVec3,Cell>,
    trace:Vec<(IVec3,Cell)>,
    root:IVec3,
    radius:i32,
}
impl<F:FnMut(IVec3)->Option<Cell>> Plan<F>{
    fn at(&mut self,p:IVec3)->Option<Cell>{
        if let Some(&v)=self.changes.get(&p){Some(v)}else{(self.source)(p)}
    }
    fn write(&mut self,p:IVec3,v:Cell){
        self.trace.push((p,v));self.changes.insert(p,v);
    }
    fn stem(&mut self,p:IVec3)->Option<()>{
        let mut mask=0;
        for (n,d) in DIR.iter().enumerate(){
            let c=self.at(p+*d)?;
            if pipe(c)||(n==0&&c==Cell::EndStone){mask|=1<<n;}
        }
        self.write(p,Cell::Stem(mask));Some(())
    }
    fn side_clear(&mut self,p:IVec3,skip:Option<usize>)->Option<bool>{
        for n in HORIZONTAL{
            if Some(n)!=skip&&self.at(p+DIR[n])?!=Cell::Air{return Some(false);}
        }
        Some(true)
    }
    fn limb(&mut self,start:IVec3,layer:u8,rng:&mut impl Draw)->Option<()>{
        let length=(rng.sample(4)?+1+u32::from(layer==0))as i32;
        let mut tip=start;
        for y in 1..=length{
            let next=start+IVec3::new(0,y,0);
            if !self.side_clear(next,None)?{return Some(());}
            self.stem(next)?;
            self.stem(tip)?;
            tip=next;
        }
        let mut branched=false;
        if layer<4{
            let attempts=rng.sample(4)?+u32::from(layer==0);
            for _ in 0..attempts{
                let n=HORIZONTAL[rng.sample(4)? as usize];
                let b=tip+DIR[n];
                if (b.x-self.root.x).abs()>=self.radius||(b.z-self.root.z).abs()>=self.radius{continue;}
                if self.at(b)?!=Cell::Air||self.at(b+DIR[0])?!=Cell::Air||!self.side_clear(b,Some(OPPOSITE[n]))?{continue;}
                self.stem(b)?;
                self.stem(tip)?;
                self.limb(b,layer+1,rng)?;
                branched=true;
            }
        }
        if !branched{self.write(tip,Cell::Flower(5));}
        Some(())
    }
}
fn plan(root:IVec3,radius:i32,seed:u64,source:impl FnMut(IVec3)->Option<Cell>)->Option<Vec<(IVec3,Cell)>>{
    if !(1..=8).contains(&radius)||!(1..=230).contains(&root.y){return None;}
    let mut p=Plan{source,changes:HashMap::new(),trace:Vec::new(),root,radius};
    p.stem(root)?;
    p.limb(root,0,&mut Java48::new(seed))?;
    Some(p.trace)
}
#[cfg(test)]
mod tests{
    use super::*;
    use std::fmt::Write;
    fn base(mode:i32,p:IVec3)->Option<Cell>{
        let IVec3{x,y,z}=p;
        Some(if y==0{Cell::EndStone}else if mode==1&&y==3&&x==1&&z==0||mode==2&&y==8&&(x+z).rem_euclid(3)==0||mode==3&&y==2&&x.abs()+z.abs()==2{Cell::Other}else{Cell::Air})
    }
    fn rows()->Vec<String>{
        let mut out=Vec::new();
        for mode in 0..4{for radius in [2,4,8]{for seed in 0..64{
            let p=plan(IVec3::new(0,1,0),radius,seed,|pos|base(mode,pos)).unwrap();
            let mut row=format!("{mode} {radius} {seed} ");
            for (i,(at,v)) in p.iter().enumerate(){
                let (kind,val)=match v{Cell::Stem(m)=>(1,m),Cell::Flower(a)=>(2,a),_=>panic!()};
                if i>0{row.push(';');}
                write!(&mut row,"{},{},{},{kind},{val}",at.x,at.y,at.z).unwrap();
            }
            out.push(row);
        }}}
        out
    }
    #[test]
    fn end_chorus_decoration_rng_digest(){
        let mut result=String::new();let mut total=0;
        for seed in [0,1,42,20261225,u64::MAX,1<<63,i64::MAX as u64,0x123456789abcdef]{
            for x in [0,1024,-1024,2000000]{for z in [-1024,0,4096,-70000]{
                let (dec,mut r)=DecorationRandom::chorus(seed,x,z);
                let n=r.bounded(5).unwrap();write!(&mut result,"{seed} {x} {z} {dec} {n} ").unwrap();
                let mut draws=Vec::new();
                for i in 0..n{
                    draws.push(r.bounded(16).unwrap());draws.push(r.bounded(16).unwrap());
                    for _ in 0..(i+1)*3{draws.push(r.bounded(4).unwrap());}
                }
                writeln!(&mut result,"{}",draws.iter().map(u32::to_string).collect::<Vec<_>>().join(" ")).unwrap();
                total+=1;
            }}
        }
        assert_eq!(total,128);assert_eq!(crate::updater::sha256_hex(result.as_bytes()),include_str!("../qa/end-region/java1211-chorus-decoration-digest.txt").trim());
        println!("END_CHORUS_DECORATION_RNG_OK cases={total} interleaved=1");
    }
    #[test]
    fn end_chorus_java_digest_matrix(){
        let rows=rows();let mut cases=0;let mut writes=0;let mut flowers=0;
        for fixture in include_str!("../qa/end-region/java1211-chorus-digests.txt").lines(){
            let f=fixture.split_whitespace().collect::<Vec<_>>();assert_eq!(f.len(),6);
            let prefix=format!("{} {} ",f[0],f[1]);
            let selected=rows.iter().filter(|s|s.starts_with(&prefix)).collect::<Vec<_>>();
            let mut canonical=String::new();let mut wc=0;let mut fc=0;
            for row in &selected{
                writeln!(&mut canonical,"{row}").unwrap();
                for w in row.splitn(4,' ').nth(3).unwrap().split(';'){
                    let mut parts=w.split(',');let kind=parts.nth(3).unwrap();let v=parts.next().unwrap();
                    wc+=1;if kind=="2"{assert_eq!(v,"5");fc+=1;}
                }
            }
            assert_eq!(selected.len(),f[2].parse::<usize>().unwrap());
            assert_eq!(wc,f[3].parse::<usize>().unwrap());assert_eq!(fc,f[4].parse::<usize>().unwrap());
            assert_eq!(crate::updater::sha256_hex(canonical.as_bytes()),f[5]);
            cases+=selected.len();writes+=wc;flowers+=fc;
        }
        assert_eq!(cases,768);
        assert!(plan(IVec3::new(0,1,0),8,0,|_|None).is_none());
        assert!(plan(IVec3::new(0,1,0),9,0,|_|Some(Cell::Air)).is_none());
        println!("END_CHORUS_JAVA1211_DIGEST_OK cases={cases} writes={writes} mature_flowers={flowers} connection_masks=1 unknown_refused=1");
    }
    #[test]
    #[ignore="requires independently executed reference witness"]
    fn end_chorus_java_direct(){
        let expected=std::fs::read_to_string(std::env::var_os("TECHCRAFT_CHORUS_ORACLE").unwrap()).unwrap();
        let actual=rows();let expected=expected.lines().collect::<Vec<_>>();
        assert_eq!(actual.len(),expected.len());
        for (i,(a,e)) in actual.iter().zip(expected).enumerate(){assert_eq!(a,e,"case {i}");}
        println!("END_CHORUS_JAVA_CORE_DIRECT_OK cases={}",actual.len());
    }
}
