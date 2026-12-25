//! Direct Java 1.21.1 city position contract: original chunk pivot at
//! local 7/7, four rotated height samples, threshold 60, official biome
//! tag allows End Highlands and Midlands. No artificial foundation.
use crate::{end_blended_java_qa::EndTerrainDensity,end_city_layout_qa,chunk::ChunkPos,
    math::IVec3,end_island_java_qa::EndBiome};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct Position{pub turn:u8,pub anchor:Option<IVec3>,pub accepted:bool}
pub(crate) fn position(base:u64,start:ChunkPos,terrain:&EndTerrainDensity)->Option<Position>{
    let (x,z)=(start.x.checked_mul(16)?.checked_add(7)?,start.z.checked_mul(16)?.checked_add(7)?);
    let max=crate::dimension::WORLD_LIMIT;
    if x.abs()>max-5||z.abs()>max-5{return None;}
    let turn=end_city_layout_qa::start_turn(base,start);
    let (dx,dz)=match turn{0=>(5,5),1=>(-5,5),2=>(-5,-5),_=>(5,-5)};
    let y=[terrain.top(x,z),terrain.top(x,z+dz),terrain.top(x+dx,z),terrain.top(x+dx,z+dz)].into_iter().min()?;
    if y<60{return Some(Position{turn,anchor:None,accepted:false});}
    let accepted=matches!(terrain.biome(x,z),EndBiome::Highlands|EndBiome::Midlands);
    Some(Position{turn,anchor:Some(IVec3::new(x,y,z)),accepted})
}
#[test]
fn end_city_java1211_position_digest_matrix(){
    use std::fmt::Write as _;
    let chunks=[-2001,-1001,-65,-64,-63,-10,-1,0,10,63,64,65,1001,2001];
    let(mut count,mut surface,mut accepted)=(0,0,0);
    for row in include_str!("../qa/end-region/java1211-city-position-digests.txt").lines(){
        let v=row.split_whitespace().collect::<Vec<_>>();assert_eq!(v.len(),3);
        let base=v[0].parse::<u64>().unwrap();let n=v[1].parse::<usize>().unwrap();assert_eq!(n,chunks.len().pow(2));
        let terrain=EndTerrainDensity::new(base);let mut canonical=String::new();
        for x in chunks{for z in chunks{
            let p=position(base,ChunkPos::new(x,z),&terrain).unwrap();
            let a=p.anchor.unwrap_or(IVec3::new(0,-1,0));
            writeln!(&mut canonical,"{base} {x} {z} {} {} {} {} {}",p.turn,a.x,a.y,a.z,u8::from(p.accepted)).unwrap();
            count+=1;surface+=usize::from(p.anchor.is_some());accepted+=usize::from(p.accepted);
        }}
        assert_eq!(crate::updater::sha256_hex(canonical.as_bytes()),v[2]);
    }
    assert_eq!((count,surface,accepted),(784,55,40));
    println!("END_CITY_JAVA1211_POSITION_DIGEST_OK cases={count} height_pass={surface} biome_pass={accepted} rotation_exact=1 pivot7=1 no_relocation=1");
}
#[test]
#[ignore="requires fresh direct official Java 1.21.1 structure generation position oracle"]
fn end_city_java1211_position_reference(){
    let data=std::fs::read_to_string(std::env::var_os("TECHCRAFT_TEST_END_CITY_POSITION_ORACLE").unwrap()).unwrap();
    let mut sampler=None;let(mut current,mut count,mut surface,mut accepted)=(0,0,0,0);
    for row in data.lines(){
        let v=row.split_whitespace().collect::<Vec<_>>();assert_eq!(v.len(),8);
        let seed=v[0].parse::<u64>().unwrap();let start=ChunkPos::new(v[1].parse().unwrap(),v[2].parse().unwrap());
        if sampler.is_none()||current!=seed{current=seed;sampler=Some(EndTerrainDensity::new(seed));}
        let p=position(seed,start,sampler.as_ref().unwrap()).unwrap();
        assert_eq!(p.turn,v[3].parse::<u8>().unwrap(),"seed {seed} start {start:?}");
        let y=v[5].parse::<i32>().unwrap();
        let expect=(y>=60).then(||IVec3::new(v[4].parse().unwrap(),y,v[6].parse().unwrap()));
        let ok=v[7]=="1";
        assert_eq!((p.anchor,p.accepted),(expect,ok),"seed {seed} start {start:?}");
        count+=1;surface+=usize::from(expect.is_some());accepted+=usize::from(ok);
    }
    assert_eq!((count,surface,accepted),(784,55,40));
    println!("END_CITY_JAVA1211_POSITION_REFERENCE_OK cases={count} height_pass={surface} biome_pass={accepted} rotation_exact=1 pivot7=1 no_relocation=1");
}
