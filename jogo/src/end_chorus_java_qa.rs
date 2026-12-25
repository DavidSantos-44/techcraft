//! Evidence-gated plant planning. This module is deliberately not a worldgen
//! hook: chunk decoration ordering and the mature flower representation must
//! be resolved before committing any of its placements to the game.
use crate::{end_city_region_qa::Java48,math::IVec3};
use std::collections::HashMap;
mod stage;
pub(crate) mod state_id;
#[cfg(feature="qa-end-small-islands")]
pub(crate) mod native_view;

#[derive(Clone,Copy,Debug,Eq,PartialEq)]
enum Cell { Air, EndStone, Other, Stem(u8), Flower(u8) }
const DIR:[IVec3;6]=[
    IVec3::new(0,-1,0),IVec3::new(0,1,0),IVec3::new(0,0,-1),
    IVec3::new(0,0,1),IVec3::new(-1,0,0),IVec3::new(1,0,0)];
const HORIZONTAL:[usize;4]=[2,5,3,4];
const OPPOSITE:[usize;6]=[1,0,3,2,5,4];
use crate::end_decoration_random_qa::{DecorationRandom,zoom_seed,zoom_quart};
trait Draw{fn sample(&mut self,n:u32)->Option<u32>;}
impl Draw for Java48{fn sample(&mut self,n:u32)->Option<u32>{self.bounded(n)}}
impl Draw for DecorationRandom{fn sample(&mut self,n:u32)->Option<u32>{self.bounded(n)}}
// Integer texel-space geometry. Boxes are disjoint; their union, rather
// than the reference's particular box partition, is the physical contract.
type Box16=[u8;6];
fn shape(cell:Cell,support:bool)->Option<Vec<Box16>>{
    match cell{
        Cell::Stem(mask) if mask<64=>{
            let mut boxes=vec![[3,3,3,13,13,13]];
            let arms=[[3,0,3,13,3,13],[3,13,3,13,16,13],
                [3,3,0,13,13,3],[3,3,13,13,13,16],
                [0,3,3,3,13,13],[13,3,3,16,13,13]];
            for (i,arm) in arms.into_iter().enumerate(){if mask&(1<<i)!=0{boxes.push(arm);}}
            Some(boxes)
        }
        Cell::Flower(age) if age<=5=>Some(vec![if support{[1,0,1,15,15,15]}else{[0,0,0,16,16,16]}]),
        _=>None,
    }
}
fn foundation(c:Cell)->bool{matches!(c,Cell::Stem(_)|Cell::EndStone)}
fn survives(cell:Cell,at:IVec3,mut get:impl FnMut(IVec3)->Option<Cell>)->Option<bool>{
    let below=get(at+DIR[0])?;
    match cell{
        Cell::Stem(mask) if mask<64=>{
            let capped=below!=Cell::Air&&get(at+DIR[1])?!=Cell::Air;
            for dir in HORIZONTAL{
                let side=at+DIR[dir];
                if matches!(get(side)?,Cell::Stem(_)){
                    if capped{return Some(false);}
                    if foundation(get(side+DIR[0])?){return Some(true);}
                }
            }
            Some(foundation(below))
        }
        Cell::Flower(age) if age<=5=>{
            if foundation(below){return Some(true);}
            if below!=Cell::Air{return Some(false);}
            let mut stem=false;
            for dir in HORIZONTAL{
                match get(at+DIR[dir])?{
                    Cell::Air=>{},
                    Cell::Stem(_) if !stem=>stem=true,
                    _=>return Some(false),
                }
            }
            Some(stem)
        }
        _=>None
    }
}
#[derive(Debug,PartialEq,Eq)]
struct NeighborUpdate{state:Cell,tick:Option<u8>}
fn neighbor_update(cell:Cell,at:IVec3,dir:usize,neighbor:Cell,get:impl FnMut(IVec3)->Option<Cell>)->Option<NeighborUpdate>{
    if dir>=6{return None;}
    match cell{
        Cell::Stem(mask) if mask<64=>{
            if !survives(cell,at,get)?{return Some(NeighborUpdate{state:cell,tick:Some(1)});}
            let bit=1<<dir;
            let connected=pipe(neighbor)||(dir==0&&neighbor==Cell::EndStone);
            Some(NeighborUpdate{state:Cell::Stem(if connected{mask|bit}else{mask&!bit}),tick:None})
        }
        Cell::Flower(age) if age<=5=>{
            // The upper neighbor is irrelevant to flower survival.
            let tick=if dir!=1&&!survives(cell,at,get)?{Some(1)}else{None};
            Some(NeighborUpdate{state:cell,tick})
        }
        _=>None
    }
}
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
type Writes=Vec<(IVec3,Cell)>;
fn plan_with(root:IVec3,radius:i32,rng:&mut impl Draw,source:impl FnMut(IVec3)->Option<Cell>)->Option<Writes>{
    if !(1..=8).contains(&radius)||!(1..=230).contains(&root.y){return None;}
    let mut p=Plan{source,changes:HashMap::new(),trace:Vec::new(),root,radius};
    p.stem(root)?;
    p.limb(root,0,rng)?;
    Some(p.trace)
}
fn plan(root:IVec3,radius:i32,seed:u64,source:impl FnMut(IVec3)->Option<Cell>)->Option<Writes>{
    plan_with(root,radius,&mut Java48::new(seed),source)
}
fn feature_plan(root:IVec3,rng:&mut impl Draw,mut source:impl FnMut(IVec3)->Option<Cell>)->Option<Option<Writes>>{
    if source(root)?!=Cell::Air||source(root+DIR[0])?!=Cell::EndStone{return Some(None);}
    Some(Some(plan_with(root,8,rng,source)?))
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Outcome{Biome,Rejected,Placed}
#[derive(Debug,PartialEq,Eq)]
struct Decoration{candidates:Vec<(IVec3,Outcome)>,writes:Writes}
// Earlier writes are non-motion-blocking. If they replaced the actual
// highest blocker, descend against the prior terrain rather than treating
// height as a stale fixed value. No approximation for unknown other blocks.
fn adjusted_height(x:i32,z:i32,mut y:i32,mut overwritten:impl FnMut(IVec3)->bool,
    mut motion:impl FnMut(IVec3)->Option<bool>)->Option<i32>{
    if !(0..=256).contains(&y){return None;}
    if y==0||!overwritten(IVec3::new(x,y-1,z)){return Some(y);}
    while y>0{
        let p=IVec3::new(x,y-1,z);
        if !overwritten(p)&&motion(p)?{break;}y-=1;
    }
    Some(y)
}
/// Ordered within a source chunk. The supplied heightmap and motion
/// predicate reflect previously committed owners. Later roots see earlier
/// writes, including across chunk boundaries. No visible partial mutation.
fn decorate(world:u64,ox:i32,oz:i32,mut height:impl FnMut(i32,i32)->Option<i32>,
    mut highlands:impl FnMut(IVec3)->Option<bool>,mut source:impl FnMut(IVec3)->Option<Cell>,
    mut motion:impl FnMut(IVec3)->Option<bool>)->Option<Decoration>{
    if ox.rem_euclid(16)!=0||oz.rem_euclid(16)!=0||ox.abs_diff(0)>30_000_000||oz.abs_diff(0)>30_000_000{return None;}
    let (_,mut rng)=DecorationRandom::feature(world,ox,oz,9,0);
    let mut result=Decoration{candidates:Vec::new(),writes:Vec::new()};
    let mut overlay=HashMap::new();
    for _ in 0..rng.sample(5)?{
        let x=ox+rng.sample(16)? as i32;let z=oz+rng.sample(16)? as i32;
        let y=adjusted_height(x,z,height(x,z)?,|p|overlay.contains_key(&p),&mut motion)?;
        if y<=0{continue;}
        if y>=256{return None;}
        let at=IVec3::new(x,y,z);
        if !highlands(at)?{result.candidates.push((at,Outcome::Biome));continue;}
        match feature_plan(at,&mut rng,|p|overlay.get(&p).copied().or_else(||source(p)))?{
            None=>result.candidates.push((at,Outcome::Rejected)),
            Some(writes)=>{
                result.candidates.push((at,Outcome::Placed));
                for (p,v) in writes{overlay.insert(p,v);result.writes.push((p,v));}
            }
        }
    }
    Some(result)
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
    fn placed_base(mode:i32,p:IVec3)->Option<Cell>{
        let IVec3{x,y,z}=p;
        if mode==2&&(x*3+z).rem_euclid(11)==0{return Some(Cell::Air);}
        let h=if mode==1{6+(x+2*z).rem_euclid(5)}else{6};
        Some(if y==h&&mode==3&&(x+z).rem_euclid(3)==0{Cell::Other}
            else if (0..=h).contains(&y){Cell::EndStone}else{Cell::Air})
    }
    fn decoration_rows()->Vec<String>{
        let mut output=Vec::new();
        for mode in 0..4 {for seed in 0..64{
            let ox=(seed%3-1)*16;let oz=(seed%5-2)*16;
            let d=decorate(seed as u64,ox,oz,|x,z|Some(if mode==2&&(x*3+z).rem_euclid(11)==0{0}
                else if mode==1{7+(x+2*z).rem_euclid(5)}else{7}),
                |p|Some(mode!=2||(p.x+2*p.z).rem_euclid(3)!=0),|p|placed_base(mode,p),|p|Some(matches!(placed_base(mode,p)?,Cell::EndStone|Cell::Other))).unwrap();
            let mut row=format!("{mode} {seed} {ox} {oz} ");
            for (i,(p,o)) in d.candidates.iter().enumerate(){
                if i>0{row.push(';');}
                write!(&mut row,"{},{},{},{}",p.x,p.y,p.z,match o{Outcome::Biome=>"B",Outcome::Rejected=>"N",Outcome::Placed=>"Y"}).unwrap();
            }
            row.push_str(" | ");
            for (i,(p,v)) in d.writes.iter().enumerate(){
                if i>0{row.push(';');}
                let(k,a)=match v{Cell::Stem(m)=>(1,m),Cell::Flower(a)=>(2,a),_=>panic!()};
                write!(&mut row,"{},{},{},{k},{a}",p.x,p.y,p.z).unwrap();
            }
            output.push(row);
        }}
        output
    }
    fn witness_cell(id:u32)->Cell{
        match id{0=>Cell::Air,1=>Cell::Stem(0),2=>Cell::EndStone,3=>Cell::Flower(5),4=>Cell::Other,_=>panic!()}
    }
    const WITNESS_DIRS:[usize;6]=[0,1,2,5,3,4];
    fn witness_get(cells:&[u32;10],root:IVec3,p:IVec3)->Option<Cell>{
        for (i,n) in WITNESS_DIRS.iter().copied().enumerate(){
            if p==root+DIR[n]{return Some(witness_cell(cells[i]));}
        }
        for (i,n) in WITNESS_DIRS[2..].iter().copied().enumerate(){
            if p==root+DIR[n]+DIR[0]{return Some(witness_cell(cells[6+i]));}
        }
        Some(Cell::Air)
    }
    fn witness_string(cells:&[u32;10])->String{cells.iter().map(|x|char::from(b'0'+*x as u8)).collect()}
    #[test]
    fn end_chorus_survival_digest(){
        let root=IVec3::new(0,10,0);let mut out=String::new();let mut count=0;let(mut stem_count,mut flower_count)=(0,0);
        let mut witness=|cells:[u32;10]|{
            let s=survives(Cell::Stem(0),root,|p|witness_get(&cells,root,p)).unwrap();
            let f=survives(Cell::Flower(5),root,|p|witness_get(&cells,root,p)).unwrap();
            writeln!(&mut out,"{} {} {}",witness_string(&cells),u8::from(s),u8::from(f)).unwrap();
            count+=1;stem_count+=usize::from(s);flower_count+=usize::from(f);
        };
        let mut rng=Java48::new(7531);
        for _ in 0..10000{witness(std::array::from_fn(|_|rng.sample(5).unwrap()));}
        for bottom in 0..5 {for top in 0..5 {for side in 0..5 {for support in 0..5 {
            let mut cells=[0;10];cells[0]=bottom;cells[1]=top;cells[2]=side;cells[6]=support;witness(cells);
        }}}}
        assert_eq!(count,10625);
        assert_eq!(crate::updater::sha256_hex(out.as_bytes()),include_str!("../qa/end-region/java1211-chorus-survival-digest.txt").trim());
        assert!(survives(Cell::Stem(0),root,|_|None).is_none());
        assert!(survives(Cell::Flower(5),root,|_|None).is_none());
        println!("END_CHORUS_SURVIVAL_OK cases={count} stem_supported={stem_count} flower_supported={flower_count} unknown_refused=1");
    }
    #[test]
    fn end_chorus_neighbor_update_digest(){
        let root=IVec3::new(0,10,0);let mut out=String::new();let mut count=0;
        let(mut stem_ticks,mut flower_ticks)=(0,0);let mut rng=Java48::new(4531);
        for _ in 0..512{
            let cells=std::array::from_fn(|_|rng.sample(5).unwrap());
            let mask=rng.sample(64).unwrap()as u8;let age=rng.sample(6).unwrap()as u8;
            for d in 0..6{
                let dir=WITNESS_DIRS[d];let neighbor=witness_cell(cells[d]);
                let s=neighbor_update(Cell::Stem(mask),root,dir,neighbor,|p|witness_get(&cells,root,p)).unwrap();
                let f=neighbor_update(Cell::Flower(age),root,dir,neighbor,|p|witness_get(&cells,root,p)).unwrap();
                let Cell::Stem(n)=s.state else{panic!()};let Cell::Flower(a)=f.state else{panic!()};
                writeln!(&mut out,"{} {mask} {age} {d} {n} {} {a} {}",witness_string(&cells),s.tick.unwrap_or(0),f.tick.unwrap_or(0)).unwrap();
                count+=1;stem_ticks+=usize::from(s.tick.is_some());flower_ticks+=usize::from(f.tick.is_some());
            }
        }
        assert_eq!(count,3072);
        assert_eq!(crate::updater::sha256_hex(out.as_bytes()),include_str!("../qa/end-region/java1211-chorus-update-digest.txt").trim());
        assert_eq!(neighbor_update(Cell::Flower(5),root,1,Cell::Air,|_|None),Some(NeighborUpdate{state:Cell::Flower(5),tick:None}));
        assert!(neighbor_update(Cell::Stem(0),root,0,Cell::Air,|_|None).is_none());
        println!("END_CHORUS_NEIGHBOR_UPDATE_OK cases={count} stem_ticks={stem_ticks} flower_ticks={flower_ticks} one_tick_delay=1");
    }
    #[test]
    fn end_chorus_placed_digest_matrix(){
        let actual=decoration_rows();let(mut cases,mut accepted,mut rejected,mut biome,mut writes)=(0,0,0,0,0);
        for line in include_str!("../qa/end-region/java1211-chorus-placed-digests.txt").lines(){
            let f=line.split_whitespace().collect::<Vec<_>>();assert_eq!(f.len(),7);
            let prefix=format!("{} ",f[0]);let mut canon=String::new();let(mut n,mut y,mut r,mut b,mut w)=(0,0,0,0,0);
            for row in actual.iter().filter(|s|s.starts_with(&prefix)){
                writeln!(&mut canon,"{row}").unwrap();n+=1;
                let (candidates,trace)=row.split_once(" | ").unwrap();
                for c in candidates.splitn(5,' ').nth(4).unwrap().split(';').filter(|s|!s.is_empty()){
                    match c.rsplit_once(',').unwrap().1{"Y"=>y+=1,"N"=>r+=1,"B"=>b+=1,_=>panic!()}
                }
                w+=trace.split(';').filter(|s|!s.is_empty()).count();
            }
            assert_eq!([n,y,r,b,w],std::array::from_fn::<_,5,_>(|i|f[i+1].parse::<usize>().unwrap()));
            assert_eq!(crate::updater::sha256_hex(canon.as_bytes()),f[6]);
            cases+=n;accepted+=y;rejected+=r;biome+=b;writes+=w;
        }
        assert_eq!(cases,256);
        // Unknown terrain anywhere refuses the whole plan, and neither
        // rejected placement nor nonexistent height consumes branch draws.
        assert!(decorate(0,-16,-32,|_,_|Some(7),|_|Some(true),|_|None,|_|None).is_none());
        assert!(decorate(0,-15,-32,|_,_|Some(7),|_|Some(true),|_|Some(Cell::Air),|_|Some(false)).is_none());
        let mut rng=Java48::new(42);let mut untouched=Java48::new(42);
        assert_eq!(feature_plan(IVec3::new(0,1,0),&mut rng,|_|Some(Cell::Other)),Some(None));
        assert_eq!(rng.sample(4),untouched.sample(4));
        assert_eq!(feature_plan(IVec3::new(0,1,0),&mut rng,|_|Some(Cell::Air)),Some(None));
        assert_eq!(rng.sample(4),untouched.sample(4));
        assert_eq!(adjusted_height(0,0,9,|p|p.y==8,|p|Some(p.y==5)),Some(6));
        assert_eq!(adjusted_height(0,0,9,|p|p.y==8,|_|None),None);
        assert_eq!(adjusted_height(0,0,9,|_|false,|_|None),Some(9));
        println!("END_CHORUS_PLACED_DIGEST_OK chunks={cases} accepted={accepted} rejected={rejected} biome_refused={biome} writes={writes} atomic_unknown=1");
    }
    #[test]
    fn end_chorus_shape_digest(){
        let mut bytes=Vec::new();
        for i in 0..70{
            let cell=if i<64{Cell::Stem(i)}else{Cell::Flower(i-64)};
            for support in [false,false,true]{
                let mut occupied=[0u8;4096];
                for [x0,y0,z0,x1,y1,z1] in shape(cell,support).unwrap(){
                    for y in y0..y1{for z in z0..z1{for x in x0..x1{
                        let idx=y as usize*256+z as usize*16+x as usize;
                        assert_eq!(occupied[idx],0,"internal overlap");occupied[idx]=1;
                    }}}
                }
                bytes.extend(occupied);
            }
            bytes.push(0); // Both are ignored by MOTION_BLOCKING.
        }
        let expected=include_str!("../qa/end-region/java1211-chorus-shape-digest.txt").split_whitespace().collect::<Vec<_>>();
        assert_eq!(expected[0],"70");assert_eq!(bytes.len(),expected[1].parse::<usize>().unwrap());
        assert_eq!(crate::updater::sha256_hex(&bytes),expected[2]);
        assert!(shape(Cell::Stem(64),false).is_none()&&shape(Cell::Flower(6),false).is_none());
        println!("END_CHORUS_SHAPES_OK states=70 union_cells={} shape_collision_support=1 non_motion_blocking=1 disjoint=1",bytes.len());
    }
    #[test]
    #[ignore="requires official executable evidence fixture"]
    fn end_chorus_placed_direct(){
        let expected=std::fs::read_to_string(std::env::var_os("TECHCRAFT_CHORUS_PLACED_ORACLE").unwrap()).unwrap();
        let actual=decoration_rows();
        assert_eq!(actual.len(),expected.lines().count());
        for (i,(a,e)) in actual.iter().zip(expected.lines()).enumerate(){assert_eq!(a,e,"row {i}");}
        println!("END_CHORUS_PLACED_DIRECT_OK rows={}",actual.len());
    }
    #[test]
    fn end_chorus_biome_zoom_digest(){
        let mut out=String::new();let mut n=0;let mut changed=0;
        for seed in [0,1,42,20261225,u64::MAX,1<<63,i64::MAX as u64,0x123456789abcdef]{
            let zoom=zoom_seed(seed);writeln!(&mut out,"S {seed} {zoom}").unwrap();
            for x in [-1000000,-1025,-65,-17,-4,-2,-1,0,1,2,3,4,15,16,31,63,1024,999999]{
                for y in [0,1,2,3,16,63,64,95,127,250]{
                    for z in [-1025,-16,-3,0,1,2,3,15,64,1025]{
                        let p=zoom_quart(zoom,IVec3::new(x,y,z)).unwrap();
                        n+=1;changed+=usize::from(p!=IVec3::new(x.div_euclid(4),y.div_euclid(4),z.div_euclid(4)));
                        writeln!(&mut out,"{x} {y} {z} {} {} {}",p.x,p.y,p.z).unwrap();
                    }
                }
            }
        }
        assert_eq!(n,14400);assert!(changed>0);
        assert_eq!(crate::updater::sha256_hex(out.as_bytes()),include_str!("../qa/end-region/java1211-chorus-biome-zoom-digest.txt").trim());
        println!("END_CHORUS_BIOME_ZOOM_OK samples={n} changed_from_plain_quart={changed} seed_hash=1");
    }
    #[test]
    fn end_chorus_decoration_rng_digest(){
        let mut result=String::new();let mut total=0;
        for seed in [0,1,42,20261225,u64::MAX,1<<63,i64::MAX as u64,0x123456789abcdef]{
            for x in [0,1024,-1024,2000000]{for z in [-1024,0,4096,-70000]{
                let (dec,mut r)=DecorationRandom::feature(seed,x,z,9,0);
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
