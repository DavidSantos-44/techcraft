//! Local End-city region placement catalog, separate from terrain and
//! piece assembly. No defaults or embedded Minecraft metadata. The
//! Mathematical bounded spread and Java 48-bit PRNG. The region mixer
//! is independently corroborated by Cubiomes, and verified against
//! java.util.Random with a synthetic catalog (not a real-game seed audit).
use crate::{chunk::{ChunkPos,CHUNK_SIZE},math::IVec3,
    vanilla_data::{parse_json,Json},end_outer_archipelago_qa::{self as arch,IslandKind}};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Spread{Linear,Triangular}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Placement{pub spacing:i32,pub separation:i32,pub salt:i32,pub spread:Spread}
fn fields<'a>(v:&'a Json,allowed:&[&str])->Option<&'a Json>{
    let mut seen=std::collections::HashSet::new();
    if !v.as_obj()?.iter().all(|(k,_)|allowed.contains(&k.as_str())&&seen.insert(k.as_str())){return None;}
    Some(v)
}
fn int(v:&Json)->Option<i32>{
    let n=v.as_f64()?;
    (n.is_finite()&&n.fract()==0.&&n>=0.&&n<=f64::from(i32::MAX)).then_some(n as i32)
}
fn named(v:&Json,name:&str)->bool{v.as_str().is_some_and(|s|s==name||s.strip_prefix("minecraft:")==Some(name))}
impl Placement{
    pub fn from_local(bytes:&[u8])->Option<Self>{
        if bytes.len()>64*1024{return None;}
        let j=parse_json(bytes).ok()?;
        fields(&j,&["placement","structures"])?;
        let structures=j.get("structures")?.as_arr()?;
        if structures.len()!=1{return None;}
        let row=fields(&structures[0],&["structure","weight"])?;
        if !named(row.get("structure")?,"end_city")||int(row.get("weight")?)?!=1{return None;}
        let p=fields(j.get("placement")?,&["type","spacing","separation","salt","spread_type","frequency","frequency_reduction_method","locate_offset"])?;
        if !named(p.get("type")?,"random_spread"){return None;}
        if p.get("frequency").is_some_and(|v|v.as_f64()!=Some(1.)){return None;}
        if p.get("frequency_reduction_method").is_some_and(|v|v.as_str()!=Some("default")){return None;}
        if let Some(v)=p.get("locate_offset"){
            let xyz=v.as_arr()?;if xyz.len()!=3||xyz.iter().any(|n|n.as_f64()!=Some(0.)){return None;}
        }
        let spacing=int(p.get("spacing")?)?;let separation=int(p.get("separation")?)?;let salt=int(p.get("salt")?)?;
        if !(1..=4096).contains(&spacing)||separation>=spacing{return None;}
        let spread=match p.get("spread_type").map(Json::as_str){None|Some(Some("linear"))=>Spread::Linear,Some(Some("triangular"))=>Spread::Triangular,_=>return None};
        Some(Self{spacing,separation,salt,spread})
    }
    /// Same owner region for every chunk, including negative coordinates.
    pub fn region(self,at:ChunkPos)->(i32,i32){(at.x.div_euclid(self.spacing),at.z.div_euclid(self.spacing))}
    /// Uses one draw per axis for linear and two per axis for triangular
    /// spread. Out-of-range samples fail closed; arithmetic checked at
    /// world bounds. Caller owns exact seed mixing; never assumes parity.
    pub fn start_with_draws(self,region:(i32,i32),mut next:impl FnMut(u32)->Option<u32>)->Option<ChunkPos>{
        if !(1..=4096).contains(&self.spacing)||!(0..self.spacing).contains(&self.separation){return None;}
        let bound=(self.spacing-self.separation)as u32;
        let mut offset=||{
            let a=next(bound)?;if a>=bound{return None;}
            match self.spread{
                Spread::Linear=>Some(a),
                Spread::Triangular=>{let b=next(bound)?;(b<bound).then_some((a+b)/2)}
            }
        };
        let x=i64::from(region.0)*i64::from(self.spacing)+i64::from(offset()?);
        let z=i64::from(region.1)*i64::from(self.spacing)+i64::from(offset()?);
        let max=i64::from(crate::dimension::WORLD_LIMIT/CHUNK_SIZE);
        if x.abs()>max||z.abs()>max{return None;}
        Some(ChunkPos::new(x as i32,z as i32))
    }
    /// JDK Random-compatible bounded draws from a supplied seed. In
    /// particular, no implicit world->region seed formula is invented.
    pub fn start_from_region_seed(self,region:(i32,i32),region_seed:u64)->Option<ChunkPos>{
        let mut random=Java48::new(region_seed);self.start_with_draws(region,|b|random.bounded(b))
    }
    /// Region coordinates are signed before wrapping in the 64-bit domain.
    /// Supply the *base world* seed, not the derived TechCraft terrain seed.
    /// The salt is read from the selected local structure-set catalog.
    pub fn start_from_world_seed(self,world:u64,region:(i32,i32))->Option<ChunkPos>{
        if self.salt<0{return None;}
        let mixed=world
            .wrapping_add((i64::from(region.0)as u64).wrapping_mul(341_873_128_712))
            .wrapping_add((i64::from(region.1)as u64).wrapping_mul(132_897_987_541))
            .wrapping_add(self.salt as u64);
        self.start_from_region_seed(region,mixed)
    }
    /// Enumerate only regions which can contribute a start within the
    /// specified Chebyshev distance. Reach must be bounded separately
    /// by the resolved layout; this is a candidate query, not stamping.
    pub fn nearby_starts(self,world:u64,center:ChunkPos,reach:i32)->Option<Vec<((i32,i32),ChunkPos)>>{
        let max=crate::dimension::WORLD_LIMIT/CHUNK_SIZE;
        if !(1..=4096).contains(&self.spacing)||!(0..=64).contains(&reach)
            ||!(-max..=max).contains(&center.x)||!(-max..=max).contains(&center.z){return None;}
        let (x0,x1)=((center.x-reach).max(-max),(center.x+reach).min(max));
        let (z0,z1)=((center.z-reach).max(-max),(center.z+reach).min(max));
        let (rx0,rz0)=self.region(ChunkPos::new(x0,z0));
        let (rx1,rz1)=self.region(ChunkPos::new(x1,z1));
        let count=(i64::from(rx1)-i64::from(rx0)+1)*(i64::from(rz1)-i64::from(rz0)+1);
        if count>81{return None;}
        let mut out=Vec::with_capacity(count as usize);
        for rx in rx0..=rx1{for rz in rz0..=rz1{
            if let Some(at)=self.start_from_world_seed(world,(rx,rz)){
                if (x0..=x1).contains(&at.x)&&(z0..=z1).contains(&at.z){out.push(((rx,rz),at));}
            }
        }}
        Some(out)
    }
}
pub(crate) struct Java48(u64);
impl Java48{
    const MASK:u64=(1<<48)-1;
    const A:u64=0x5deece66d;
    pub(crate) fn new(seed:u64)->Self{Self((seed^Self::A)&Self::MASK)}
    pub(crate) fn bits(&mut self,n:u32)->u32{
        self.0=self.0.wrapping_mul(Self::A).wrapping_add(11)&Self::MASK;
        (self.0>>(48-n))as u32
    }
    fn bits31(&mut self)->u32{self.bits(31)}
    pub(crate) fn next_long(&mut self)->u64{
        let high=i64::from(self.bits(32) as i32);
        let low=i64::from(self.bits(32) as i32);
        (high.wrapping_shl(32).wrapping_add(low))as u64
    }
    pub(crate) fn bounded(&mut self,b:u32)->Option<u32>{
        if b==0||b>i32::MAX as u32{return None;}
        if b.is_power_of_two(){return Some(((u64::from(b)*u64::from(self.bits31()))>>31)as u32);}
        loop{let bits=self.bits31();let n=bits%b;if bits-n<=i32::MAX as u32-(b-1){return Some(n);}}
    }
}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Footprint{pub at:IVec3,pub dims:[i32;2],pub fills:Vec<(IVec3,i32)>}
/// Original QA footprint against actual archipelago column field. Start
/// chunk may be ocean/void/small island; never force it onto a large
/// island in another region and never bridge across air. No building
/// block is stamped. Gateway access remains reserved.
pub fn foundation(seed:u64,start:ChunkPos,dims:[i32;2])->Option<Footprint>{
    let [w,h]=dims;
    if !(1..=CHUNK_SIZE).contains(&w)||!(1..=CHUNK_SIZE).contains(&h){return None;}
    let near=arch::nearby(seed,start)?;let (ox,oz)=start.origin();let gateway=arch::gateway_pair(seed);
    let mut tops=[None;256];
    for z in 0..CHUNK_SIZE{for x in 0..CHUNK_SIZE{
        tops[(z*CHUNK_SIZE+x)as usize]=arch::column(seed,ox+x,oz+z,&near).filter(|c|c.kind==IslandKind::Highland&&c.chorus).map(|c|c.top);
    }}
    let height=|x,z|tops[(z*CHUNK_SIZE+x)as usize];
    let mut best=None;
    for z in 0..=CHUNK_SIZE-h{'candidate:for x in 0..=CHUNK_SIZE-w{
        if gateway.is_some_and(|g|[g.outer,g.outer_landing].iter().any(|p|
            (ox+x-5..ox+x+w+5).contains(&p.x)&&(oz+z-5..oz+z+h+5).contains(&p.z))){continue;}
        let (mut min,mut max,mut sum)=(i32::MAX,i32::MIN,0);
        for dz in 0..h{for dx in 0..w{
            let Some(y)=height(x+dx,z+dz)else{continue 'candidate;};
            min=min.min(y);max=max.max(y);sum+=y;
            if max-min>2{continue 'candidate;}
        }}
        let score=(w*h*max-sum,(x+w/2-8).pow(2)+(z+h/2-8).pow(2),z,x);
        if best.is_none_or(|(old,_)|score<old){best=Some((score,max+1));}
    }}
    let ((_,_,z,x),y)=best?;
    let mut fills=Vec::new();
    for dz in 0..h{for dx in 0..w{
        let low=height(x+dx,z+dz)?+1;
        if low<y{fills.push((IVec3::new(ox+x+dx,low,oz+z+dz),y));}
    }}
    Some(Footprint{at:IVec3::new(ox+x,y,oz+z),dims,fills})
}
#[cfg(test)]
mod tests{
    use super::*;
    fn sample()->Vec<u8>{br#"{"placement":{"type":"minecraft:random_spread","spacing":20,"separation":11,"salt":17,"spread_type":"triangular"},"structures":[{"structure":"minecraft:end_city","weight":1}]}"#.to_vec()}
    #[test]fn end_city_region_catalog_local_parameters_and_spread(){
        let p=Placement::from_local(&sample()).unwrap();assert_eq!(p,Placement{spacing:20,separation:11,salt:17,spread:Spread::Triangular});
        assert_eq!(p.region(ChunkPos::new(-1,-20)),(-1,-1));
        let mut draws=[0,8,1,5].into_iter();
        assert_eq!(p.start_with_draws((-2,3),|b|{assert_eq!(b,9);draws.next()}),Some(ChunkPos::new(-36,63)));
        assert!(draws.next().is_none());
        assert!(p.start_with_draws((0,0),|_|Some(9)).is_none());
        assert!(p.start_with_draws((i32::MAX,0),|_|Some(0)).is_none());
        let q=Placement{spread:Spread::Linear,..p};
        let mut values=[4,8].into_iter();
        assert_eq!(q.start_with_draws((0,0),|_|values.next()),Some(ChunkPos::new(4,8)));
        assert!(values.next().is_none());
        let mut r=Java48::new(0);
        assert_eq!((r.bounded(100),r.bounded(100),r.bounded(100)),(Some(60),Some(48),Some(29)));
        let s=p.start_from_region_seed((10,-10),0);
        assert_eq!(s,p.start_from_region_seed((10,-10),1<<48));
        let raw=String::from_utf8(sample()).unwrap();
        for bad in [raw.replace("\"spacing\":20","\"spacing\":11"),raw.replace("\"salt\":17","\"salt\":-1"),raw.replace("\"salt\":17","\"salt\":17,\"salt\":18"),raw.replace("triangular","unknown"),raw.replace("end_city","village"),raw.replace("\"weight\":1","\"weight\":2"),raw.replace("\"salt\":17","\"salt\":17,\"frequency\":0.5"),raw.replace("\"salt\":17","\"salt\":17,\"exclusion_zone\":{}")]{
            assert!(Placement::from_local(bad.as_bytes()).is_none());
        }
        println!("END_CITY_REGION_CATALOG_QA_OK negative_floor=1 triangular_draws=4 linear_draws=2 java48=3 bound_refused=1 malformed=8 upper_seed_ignored=1 no_default=1");
    }
    #[test]
    #[ignore="requires fresh JDK math oracle"]
    fn end_city_region_world_seed_compared_to_java_and_local_query(){
        let path=std::env::var_os("TECHCRAFT_TEST_END_REGION_ORACLE").expect("fresh Java oracle required");
        let data=std::fs::read_to_string(path).unwrap();
        let mut rows=0;let mut rejected=0;
        for line in data.lines(){
            let v=line.split_whitespace().collect::<Vec<_>>();assert_eq!(v.len(),8);
            let seed=v[0].parse::<i64>().unwrap()as u64;let rx=v[1].parse().unwrap();let rz=v[2].parse().unwrap();
            let bound=v[3].parse::<i32>().unwrap();let salt=v[4].parse().unwrap();
            let spread=if v[5]=="T"{Spread::Triangular}else{assert_eq!(v[5],"L");Spread::Linear};
            let p=Placement{spacing:bound+11,separation:11,salt,spread};
            let q=p.start_from_world_seed(seed,(rx,rz));
            let expected=ChunkPos::new(v[6].parse().unwrap(),v[7].parse().unwrap());
            let max=crate::dimension::WORLD_LIMIT/CHUNK_SIZE;
            if expected.x.abs()>max||expected.z.abs()>max{assert!(q.is_none());rejected+=1;}else{assert_eq!(q,Some(expected));}
            assert_eq!(q,p.start_from_world_seed(seed^(0x9821u64<<48),(rx,rz)));
            rows+=1;
        }
        assert_eq!(rows,8*7*7*6*3*2);assert!(rejected>0&&rows-rejected>10000);
        let p=Placement::from_local(&sample()).unwrap();
        let mut queries=0;let mut starts=0;
        for seed in [0,42,123456,u64::MAX]{
            for center in [ChunkPos::new(0,0),ChunkPos::new(-1,-20),ChunkPos::new(20,19),ChunkPos::new(1200,-1000),ChunkPos::new(-900,800)]{
                for reach in [0,1,10,32,64]{
                    let received=p.nearby_starts(seed,center,reach).unwrap();
                    // Independent wider enumeration; query can't omit any start.
                    let (rx,rz)=p.region(center);
                    let mut oracle=Vec::new();
                    for x in rx-5..=rx+5{for z in rz-5..=rz+5{
                        let s=p.start_from_world_seed(seed,(x,z)).unwrap();
                        if (s.x-center.x).abs()<=reach&&(s.z-center.z).abs()<=reach{oracle.push(((x,z),s));}
                    }}
                    assert_eq!(received,oracle);starts+=received.len();queries+=1;
                }
            }
        }
        assert!(p.nearby_starts(42,ChunkPos::new(i32::MAX,0),64).is_none());
        assert!(p.nearby_starts(42,ChunkPos::new(0,0),65).is_none());
        assert!(Placement{spacing:1,separation:0,..p}.nearby_starts(42,ChunkPos::new(0,0),64).is_none());
        println!("END_CITY_REGION_WORLD_SEED_QA_OK java_rows={rows} out_of_world={rejected} queries={queries} candidates={starts} upper_seed_ignored=1 negative_regions=1 local_salt=1 query_bound=81 no_stamp=1");
    }
    #[test]fn end_city_region_foundation_highland_only(){
        let p=Placement::from_local(&sample()).unwrap();let seed=42;let mut accepted=0;let mut refused=0;
        for rz in -11i32..=11{for rx in -11i32..=11{
            // Synthetic independently provided region seeds; not a Java
            // world->region parity claim.
            let rs=(rx as i64 as u64).wrapping_mul(0x1234567)^(rz as i64 as u64).wrapping_mul(0xabcdef);
            let start=p.start_from_region_seed((rx,rz),rs).unwrap();
            let Some(f)=foundation(seed,start,[10,10])else{refused+=1;continue;};accepted+=1;
            let chunk=arch::generate(seed,start).unwrap();
            let (ox,oz)=start.origin();
            for dz in 0..10{for dx in 0..10{
                let x=f.at.x+dx;let z=f.at.z+dz;
                let c=arch::column(seed,x,z,&arch::nearby(seed,start).unwrap()).unwrap();
                assert_eq!(c.kind,IslandKind::Highland);assert!(c.chorus);
                assert!((f.at.y-1-c.top)>=0&&(f.at.y-1-c.top)<=2);
                assert_eq!(chunk.get(x-ox,c.top,z-oz),crate::block::VOID_STONE);
            }}
            assert_eq!(foundation(seed,start,[10,10]),Some(f));
        }}
        assert!(accepted>10&&refused>100);
        assert!(foundation(seed,ChunkPos::new(0,0),[10,10]).is_none());
        println!("END_CITY_REGION_FOUNDATION_QA_OK accepted={accepted} refused={refused} highland_only=1 support_verified=1 deterministic=1 no_city_stamped=1");
    }
}
