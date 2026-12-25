//! Candidate deterministic composition planner; no geometry stamping or
//! default registration. Piece sizes are supplied by the local catalog.
//! Cross-check reference: independent Cubiomes e61f90580 (MIT), End City
//! placement and recursive composition. Official dedicated Java 1.21.1
//! code confirms two attachment differences and includeAir policy.
//! No C code or Minecraft material is compiled into this Rust module.
//! Terrain height and actual local template compatibility remain separate.
use crate::{chunk::ChunkPos,math::IVec3,end_city_region_qa::Java48};

const LIMIT:usize=512;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum Kind{Base,BaseRoof,BridgeEnd,Gentle,Bridge,Steep,FatBase,FatMiddle,FatTop,
    Second1,Second2,SecondRoof,Ship,Third1,Third2,ThirdRoof,TowerBase,TowerPiece,TowerTop}
impl Kind{
    pub(crate) const ALL:[Self;19]=[Self::Base,Self::BaseRoof,Self::BridgeEnd,Self::Gentle,Self::Bridge,Self::Steep,
        Self::FatBase,Self::FatMiddle,Self::FatTop,Self::Second1,Self::Second2,Self::SecondRoof,Self::Ship,
        Self::Third1,Self::Third2,Self::ThirdRoof,Self::TowerBase,Self::TowerPiece,Self::TowerTop];
    /// Audited from the official 1.21.1 EndCityPieces call sites and
    /// observed placement processors, using synthetic-size templates.
    pub(crate) fn java_include_air(self)->bool{
        !matches!(self,Self::Second1|Self::Second2|Self::SecondRoof|Self::Third1|Self::Third2)
    }
    pub(crate) fn name(self)->&'static str{match self{
        Self::Base=>"base_floor",Self::BaseRoof=>"base_roof",Self::BridgeEnd=>"bridge_end",
        Self::Gentle=>"bridge_gentle_stairs",Self::Bridge=>"bridge_piece",Self::Steep=>"bridge_steep_stairs",
        Self::FatBase=>"fat_tower_base",Self::FatMiddle=>"fat_tower_middle",Self::FatTop=>"fat_tower_top",
        Self::Second1=>"second_floor_1",Self::Second2=>"second_floor_2",Self::SecondRoof=>"second_roof",
        Self::Ship=>"ship",Self::Third1=>"third_floor_1",Self::Third2=>"third_floor_2",Self::ThirdRoof=>"third_roof",
        Self::TowerBase=>"tower_base",Self::TowerPiece=>"tower_piece",Self::TowerTop=>"tower_top"
    }}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct Piece{
    pub kind:Kind,pub turn:u8,pub anchor:IVec3,pub lo:IVec3,pub hi:IVec3,group:i32,
}
fn rotate(p:IVec3,turn:u8)->IVec3{
    match turn&3{0=>p,1=>IVec3::new(-p.z,p.y,p.x),2=>IVec3::new(-p.x,p.y,-p.z),_=>IVec3::new(p.z,p.y,-p.x)}
}
impl Piece{
    fn overlaps(self,b:Self)->bool{
        self.lo.x<=b.hi.x&&self.hi.x>=b.lo.x&&self.lo.y<=b.hi.y&&self.hi.y>=b.lo.y&&
            self.lo.z<=b.hi.z&&self.hi.z>=b.lo.z
    }
}
#[derive(Clone,Copy)]
enum Branch{Tower,Bridge,House(i32),FatTower}
#[derive(Clone,Copy,PartialEq,Eq)]
enum Source{Java1211,IndependentReference}
struct Planner<F>{rng:Java48,size:F,ship_claimed:bool,issued:usize,source:Source}
impl<F:Fn(Kind)->Option<[i32;3]>> Planner<F>{
    fn pick(&mut self,b:u32)->u32{self.rng.bounded(b).expect("constant bounded draw")}
    fn coin(&mut self)->bool{self.rng.bits(1)!=0}
    fn piece(&mut self,kind:Kind,turn:u8,anchor:IVec3,group:i32)->Option<Piece>{
        let [x,y,z]=(self.size)(kind)?;
        if ![x,y,z].iter().all(|v|(1..=64).contains(v)){return None;}
        let end=anchor+rotate(IVec3::new(x-1,y-1,z-1),turn);
        self.issued+=1;if self.issued>LIMIT*16{return None;}
        Some(Piece{kind,turn,anchor,lo:IVec3::new(anchor.x.min(end.x),anchor.y,end.z.min(anchor.z)),
            hi:IVec3::new(anchor.x.max(end.x),end.y,end.z.max(anchor.z)),group})
    }
    fn add(&mut self,list:&mut Vec<Piece>,parent:Piece,kind:Kind,turn:u8,offset:[i32;3])->Option<Piece>{
        let [x,y,z]=offset;
        let p=self.piece(kind,turn&3,parent.anchor+rotate(IVec3::new(x,y,z),parent.turn),0)?;
        if list.len()>=LIMIT{return None;}list.push(p);Some(p)
    }
    fn add_same(&mut self,list:&mut Vec<Piece>,parent:Piece,kind:Kind,offset:[i32;3])->Option<Piece>{
        self.add(list,parent,kind,parent.turn,offset)
    }
    /// Each recursive proposal is a transaction. A failed overlap does
    /// not commit pieces, while consumed RNG and the ship latch remain
    /// part of the layout sequence. Overlap is against the first
    /// intersecting existing piece in its parent's committed list.
    fn propose(&mut self,out:&mut Vec<Piece>,parent:Piece,depth:u32,branch:Branch)->Option<bool>{
        if depth>8{return Some(false);}
        let mut local=Vec::new();
        let success=match branch{
            Branch::Tower=>self.tower(&mut local,parent,depth)?,
            Branch::Bridge=>self.bridge(&mut local,parent,depth)?,
            Branch::House(dy)=>self.house(&mut local,parent,depth,dy)?,
            Branch::FatTower=>self.fat(&mut local,parent,depth)?,
        };
        if !success{return Some(false);}
        let group=self.rng.bits(32)as i32;
        for p in &mut local{
            p.group=group;
            if out.iter().find(|q|q.overlaps(*p)).is_some_and(|q|q.group!=parent.group){return Some(false);}
        }
        if out.len()+local.len()>LIMIT{return None;}
        out.extend(local);Some(true)
    }
    fn exits(&mut self,list:&mut Vec<Piece>,parent:Piece,depth:u32,wide:bool)->Option<()>{
        let sockets=if wide{[(0,[4,-1,0]),(1,[12,-1,4]),(3,[0,-1,8]),(2,[8,-1,12])]}
            else{[(0,[1,-1,0]),(1,[6,-1,1]),(3,[0,-1,5]),(2,[5,-1,6])]};
        for (delta,offset) in sockets{
            if self.coin(){
                let edge=self.add(list,parent,Kind::BridgeEnd,parent.turn+delta,offset)?;
                self.propose(list,edge,depth+1,Branch::Bridge)?;
            }
        }
        Some(())
    }
    fn tower(&mut self,list:&mut Vec<Piece>,parent:Piece,depth:u32)->Option<bool>{
        let dx=3+self.pick(2)as i32;let dz=3+self.pick(2)as i32;
        let bottom=self.add_same(list,parent,Kind::TowerBase,[dx,-3,dz])?;
        let mut tip=self.add_same(list,bottom,Kind::TowerPiece,[0,7,0])?;
        let mut bridge_floor=(self.pick(3)==0).then_some(tip);
        let n=1+self.pick(3);
        for step in 0..n{
            tip=self.add_same(list,tip,Kind::TowerPiece,[0,4,0])?;
            if step+1<n&&self.coin(){bridge_floor=Some(tip);}
        }
        if let Some(floor)=bridge_floor{
            // Java attaches to the selected intermediate floor; the
            // independent reference uses the tip. Keep both auditable.
            self.exits(list,if self.source==Source::Java1211{floor}else{tip},depth,false)?;
        }
        else if depth!=7{return self.propose(list,tip,depth+1,Branch::FatTower);}
        self.add_same(list,tip,Kind::TowerTop,[-1,4,-1])?;Some(true)
    }
    fn bridge(&mut self,list:&mut Vec<Piece>,parent:Piece,depth:u32)->Option<bool>{
        let n=1+self.pick(4);
        let mut tip=self.add_same(list,parent,Kind::Bridge,[0,0,-4])?;
        let mut rise=0;
        for _ in 0..n{
            let (kind,length,new_rise)=if self.coin(){(Kind::Bridge,4,0)}
                else if self.coin(){(Kind::Steep,4,4)}else{(Kind::Gentle,8,4)};
            tip=self.add_same(list,tip,kind,[0,rise,-length])?;rise=new_rise;
        }
        if !self.ship_claimed&&self.pick(10-depth)==0{
            let x=-8+self.pick(8)as i32;let z=-70+self.pick(10)as i32;
            let ship=self.add_same(list,tip,Kind::Ship,[x,rise,z])?;
            // Java does not move the bridge end to the ship's far pivot.
            if self.source==Source::IndependentReference{tip=ship;}
            self.ship_claimed=true;
        }else if !self.propose(list,tip,depth+1,Branch::House(rise+1))?{return Some(false);}
        self.add(list,tip,Kind::BridgeEnd,tip.turn+2,[4,rise,0])?;Some(true)
    }
    fn house(&mut self,list:&mut Vec<Piece>,parent:Piece,depth:u32,rise:i32)->Option<bool>{
        let base=self.add_same(list,parent,Kind::Base,[-3,rise,-11])?;
        let level=self.pick(3);
        if level==0{self.add_same(list,base,Kind::BaseRoof,[-1,4,-1])?;return Some(true);}
        let second=self.add_same(list,base,Kind::Second2,[-1,0,-1])?;
        let crown=if level==1{self.add_same(list,second,Kind::SecondRoof,[-1,8,-1])?}
            else{let third=self.add_same(list,second,Kind::Third2,[-1,4,-1])?;self.add_same(list,third,Kind::ThirdRoof,[-1,8,-1])?};
        self.propose(list,crown,depth+1,Branch::Tower)?;Some(true)
    }
    fn fat(&mut self,list:&mut Vec<Piece>,parent:Piece,depth:u32)->Option<bool>{
        let base=self.add_same(list,parent,Kind::FatBase,[-3,4,-3])?;
        let mut tip=self.add_same(list,base,Kind::FatMiddle,[0,4,0])?;
        for _ in 0..2{
            if self.pick(3)==0{break;}
            tip=self.add_same(list,tip,Kind::FatMiddle,[0,8,0])?;
            self.exits(list,tip,depth,true)?;
        }
        self.add_same(list,tip,Kind::FatTop,[-2,8,-2])?;Some(true)
    }
}
/// Source-corroborated layout independent of terrain. The pivot and
/// vertical zero are deliberately relative; ground validation is separate.
pub(crate) fn compose(world:u64,start:ChunkPos,size:impl Fn(Kind)->Option<[i32;3]>)->Option<Vec<Piece>>{
    compose_with(world,start,size,Source::Java1211)
}
fn compose_reference(world:u64,start:ChunkPos,size:impl Fn(Kind)->Option<[i32;3]>)->Option<Vec<Piece>>{
    compose_with(world,start,size,Source::IndependentReference)
}
fn chunk_rng(world:u64,start:ChunkPos)->Java48{
    let mut seed=Java48::new(world);
    let a=seed.next_long();let b=seed.next_long();
    Java48::new(a.wrapping_mul(i64::from(start.x)as u64)^b.wrapping_mul(i64::from(start.z)as u64)^world)
}
pub(crate) fn start_turn(world:u64,start:ChunkPos)->u8{chunk_rng(world,start).bounded(4).unwrap()as u8}
pub(crate) fn compose_at_java_anchor(world:u64,start:ChunkPos,anchor:IVec3,size:impl Fn(Kind)->Option<[i32;3]>)->Option<Vec<Piece>>{
    if anchor.x!=start.x.checked_mul(16)?.checked_add(7)?||anchor.z!=start.z.checked_mul(16)?.checked_add(7)?{return None;}
    compose_at(world,start,anchor,size,Source::Java1211)
}
fn compose_with(world:u64,start:ChunkPos,size:impl Fn(Kind)->Option<[i32;3]>,source:Source)->Option<Vec<Piece>>{
    compose_at(world,start,IVec3::new(start.x.checked_mul(16)?.checked_add(8)?,0,start.z.checked_mul(16)?.checked_add(8)?),size,source)
}
fn compose_at(world:u64,start:ChunkPos,anchor:IVec3,size:impl Fn(Kind)->Option<[i32;3]>,source:Source)->Option<Vec<Piece>>{
    let max=crate::dimension::WORLD_LIMIT/16;
    if !(-max..=max).contains(&start.x)||!(-max..=max).contains(&start.z){return None;}
    let mut p=Planner{rng:chunk_rng(world,start),size,ship_claimed:false,issued:0,source};
    let turn=p.pick(4)as u8;
    let root=p.piece(Kind::Base,turn,anchor,0)?;
    let mut out=vec![root];
    let second=p.add_same(&mut out,root,Kind::Second1,[-1,0,-1])?;
    let third=p.add_same(&mut out,second,Kind::Third1,[-1,4,-1])?;
    let roof=p.add_same(&mut out,third,Kind::ThirdRoof,[-1,8,-1])?;
    p.propose(&mut out,roof,1,Branch::Tower)?;
    Some(out)
}

#[cfg(test)]
pub(crate) mod tests{
    use super::*;
    pub(crate) fn fixture(k:Kind)->Option<[i32;3]>{
        // Synthetic dimensions from the independent reference's bounding boxes.
        Some(match k{
            Kind::Base=>[10,4,10],Kind::BaseRoof=>[12,2,12],Kind::BridgeEnd=>[5,6,2],Kind::Gentle=>[5,7,8],
            Kind::Bridge=>[5,6,4],Kind::Steep=>[5,7,4],Kind::FatBase=>[13,4,13],Kind::FatMiddle=>[13,8,13],
            Kind::FatTop=>[17,6,17],Kind::Second1|Kind::Second2=>[12,8,12],Kind::SecondRoof=>[14,2,14],
            Kind::Ship=>[13,24,29],Kind::Third1|Kind::Third2=>[14,8,14],Kind::ThirdRoof=>[16,2,16],
            Kind::TowerBase=>[7,7,7],Kind::TowerPiece=>[7,4,7],Kind::TowerTop=>[9,5,9]
        })
    }
    #[test]
    fn end_city_composition_reference_digests(){
        use std::fmt::Write as _;
        let data=include_str!("../qa/end-region/cubiomes-e61f90580-layout-digests.txt");
        let(mut cases,mut pieces,mut ships,mut no_ship)=(0,0,0,0);
        for row in data.lines(){
            let v=row.split_whitespace().collect::<Vec<_>>();assert_eq!(v.len(),5);
            let seed=v[0].parse::<u64>().unwrap();let start=ChunkPos::new(v[1].parse().unwrap(),v[2].parse().unwrap());
            let expected=v[3].parse::<usize>().unwrap();let plan=compose_reference(seed,start,fixture).unwrap();
            assert_eq!(plan.len(),expected);let mut canonical=String::new();
            for p in &plan{writeln!(&mut canonical,"P {} {} {} {} {} {} {} {} {} {} {}",p.kind.name(),p.turn,
                p.anchor.x,p.anchor.y,p.anchor.z,p.lo.x,p.lo.y,p.lo.z,p.hi.x,p.hi.y,p.hi.z).unwrap();}
            assert_eq!(crate::updater::sha256_hex(canonical.as_bytes()),v[4],"seed {seed} start {start:?}");
            let count=plan.iter().filter(|p|p.kind==Kind::Ship).count();assert!(count<=1);
            ships+=count;no_ship+=usize::from(count==0);cases+=1;pieces+=plan.len();
        }
        assert_eq!((cases,pieces,ships,no_ship),(64,3740,37,27));
        assert!(compose_reference(0,ChunkPos::new(0,0),|_|None).is_none());
        assert!(compose_reference(0,ChunkPos::new(i32::MAX,0),fixture).is_none());
        assert!(compose_reference(0,ChunkPos::new(0,0),|_|Some([0,3,3])).is_none());
        println!("END_CITY_COMPOSITION_DIGEST_OK cases={cases} pieces={pieces} ships={ships} no_ship={no_ship} exact_boxes=1 missing_catalog_refused=1 bounds_refused=1 no_stamp=1");
    }
    #[test]
    fn end_city_composition_java1211_digest_matrix(){
        use std::fmt::Write as _;
        let data=include_str!("../qa/end-region/java1211-layout-digests.txt");
        let(mut cases,mut pieces,mut ships,mut no_ship,mut divergences)=(0,0,0,0,0);
        for row in data.lines(){
            let v=row.split_whitespace().collect::<Vec<_>>();assert_eq!(v.len(),5);
            let seed=v[0].parse::<u64>().unwrap();let start=ChunkPos::new(v[1].parse().unwrap(),v[2].parse().unwrap());
            let expected=v[3].parse::<usize>().unwrap();let plan=compose(seed,start,fixture).unwrap();
            assert_eq!(plan.len(),expected);let mut canonical=String::new();
            for p in &plan{writeln!(&mut canonical,"P {} {} {} {} {} {} {} {} {} {} {} {}",p.kind.name(),p.turn,
                p.anchor.x,p.anchor.y,p.anchor.z,p.lo.x,p.lo.y,p.lo.z,p.hi.x,p.hi.y,p.hi.z,i32::from(p.kind.java_include_air())).unwrap();}
            assert_eq!(crate::updater::sha256_hex(canonical.as_bytes()),v[4],"seed {seed} start {start:?}");
            let count=plan.iter().filter(|p|p.kind==Kind::Ship).count();assert!(count<=1);
            ships+=count;no_ship+=usize::from(count==0);cases+=1;pieces+=plan.len();
            if compose_reference(seed,start,fixture).unwrap()!=plan{divergences+=1;}
        }
        assert_eq!((cases,pieces,ships,no_ship),(256,14259,142,114));
        assert!(divergences>0);
        println!("END_CITY_COMPOSITION_JAVA1211_DIGEST_OK cases={cases} pieces={pieces} ships={ships} no_ship={no_ship} direct_reference_corrected=1 exact_include_air=1 no_assets=1");
    }
    #[test]
    #[ignore="requires fresh official dedicated Java 1.21.1 numeric oracle"]
    fn end_city_composition_java1211_reference(){
        let data=std::fs::read_to_string(std::env::var_os("TECHCRAFT_TEST_END_JAVA1211_ORACLE").unwrap()).unwrap();
        let mut lines=data.lines();let(mut cases,mut pieces,mut ships,mut no_ship)=(0,0,0,0);
        while let Some(line)=lines.next(){
            let fields=line.split_whitespace().collect::<Vec<_>>();assert_eq!(fields[0],"S");
            let seed=fields[1].parse::<u64>().unwrap();let start=ChunkPos::new(fields[2].parse().unwrap(),fields[3].parse().unwrap());
            let n=fields[4].parse::<usize>().unwrap();let plan=compose(seed,start,fixture).unwrap();
            assert_eq!(plan.len(),n,"seed={seed} start={start:?}");
            for (i,p) in plan.iter().enumerate(){
                let row=lines.next().unwrap().split_whitespace().collect::<Vec<_>>();
                assert_eq!(p.kind.name(),row[1],"piece {i} seed {seed} start {start:?}");
                let values=row[2..].iter().map(|v|v.parse::<i32>().unwrap()).collect::<Vec<_>>();
                assert_eq!(values,[p.turn as i32,p.anchor.x,p.anchor.y,p.anchor.z,p.lo.x,p.lo.y,p.lo.z,p.hi.x,p.hi.y,p.hi.z,i32::from(p.kind.java_include_air())],"piece {i} seed {seed} start {start:?}");
            }
            let count=plan.iter().filter(|p|p.kind==Kind::Ship).count();assert!(count<=1);
            ships+=count;no_ship+=usize::from(count==0);cases+=1;pieces+=n;
        }
        assert!(cases==64||cases==256);
        println!("END_CITY_COMPOSITION_JAVA1211_OK cases={cases} pieces={pieces} ships={ships} no_ship={no_ship} exact_order=1 exact_boxes=1 exact_include_air=1 synthetic_sizes=1");
    }
    #[test]
    #[ignore="requires fresh independent reference layout rows"]
    fn end_city_composition_reference(){
        let path=std::env::var_os("TECHCRAFT_TEST_END_LAYOUT_ORACLE").unwrap();
        let source=std::fs::read_to_string(path).unwrap();
        let mut lines=source.lines();let(mut cases,mut pieces,mut ships,mut no_ship)=(0,0,0,0);
        while let Some(line)=lines.next(){
            let fields=line.split_whitespace().collect::<Vec<_>>();assert_eq!(fields[0],"S");
            let seed=fields[1].parse::<u64>().unwrap();let start=ChunkPos::new(fields[2].parse().unwrap(),fields[3].parse().unwrap());
            let n=fields[4].parse::<usize>().unwrap();
            let plan=compose_reference(seed,start,fixture).unwrap();
            assert_eq!(plan.len(),n,"seed={seed} start={start:?}");
            for (i,p) in plan.iter().enumerate(){
                let row=lines.next().unwrap().split_whitespace().collect::<Vec<_>>();
                assert_eq!(row[0],"P");assert_eq!(p.kind.name(),row[1],"piece {i} seed {seed} start {start:?}");
                let values=row[2..].iter().map(|v|v.parse::<i32>().unwrap()).collect::<Vec<_>>();
                assert_eq!(values,[p.turn as i32,p.anchor.x,p.anchor.y,p.anchor.z,p.lo.x,p.lo.y,p.lo.z,p.hi.x,p.hi.y,p.hi.z],"piece {i} seed {seed} start {start:?}");
            }
            let count=plan.iter().filter(|p|p.kind==Kind::Ship).count();assert!(count<=1);
            ships+=count;no_ship+=usize::from(count==0);cases+=1;pieces+=n;
            assert_eq!(compose_reference(seed,start,fixture),Some(plan));
        }
        assert_eq!(cases,64);assert!(ships>0&&no_ship>0&&pieces>1000);
        println!("END_CITY_COMPOSITION_REFERENCE_OK cases={cases} pieces={pieces} ships={ships} no_ship={no_ship} exact_order=1 exact_boxes=1 no_catalog_assets=1");
    }
}
