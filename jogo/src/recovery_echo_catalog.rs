//! Isolated R-room marginal quantity of echo shards from the selected local
//! Ancient City chest table. This is not a general loot converter: competing
//! entries retain their weights, but their non-echo outputs are deliberately
//! absent from this diagnostic chest. No fallback table, no Java RNG claim.
use crate::vanilla_data::{parse_json,Json};
#[derive(Clone,Debug,PartialEq,Eq)]
struct Entry{weight:u32,count:Option<(u32,u32)>}
#[derive(Clone,Debug,PartialEq,Eq)]
struct Pool{rolls:(u32,u32),total:u32,entries:Vec<Entry>}
#[derive(Clone,Debug,PartialEq,Eq)]
pub(crate) struct Catalog{pools:Vec<Pool>,digest:String}
const PATH:&str="data/minecraft/loot_table/chests/ancient_city.json";
pub(crate) const LOCAL_PATH:&str=PATH;
fn fields(j:&Json,allowed:&[&str])->Result<(),String>{
    let rows=j.as_obj().ok_or("object required")?;
    for(i,(k,_))in rows.iter().enumerate(){
        if !allowed.contains(&k.as_str())||rows[..i].iter().any(|(old,_)|old==k){return Err(format!("unexpected/duplicate field {k}"));}
    }Ok(())
}
fn list<'a>(j:Option<&'a Json>)->Result<&'a[Json],String>{match j{None=>Ok(&[]),Some(j)=>j.as_arr().ok_or("array required".into())}}
fn integer(j:&Json,max:u32)->Result<u32,String>{
    j.as_f64().filter(|n|n.is_finite()&&n.fract()==0.&&(0. ..=f64::from(max)).contains(n)).map(|n|n as u32).ok_or("non-integral or out-of-range number".into())
}
fn range(j:&Json,max:u32)->Result<(u32,u32),String>{
    if let Some(n)=j.as_f64(){let _=n;let n=integer(j,max)?;return Ok((n,n));}
    fields(j,&["type","min","max"])?;
    if j.get("type").and_then(Json::as_str)!=Some("minecraft:uniform"){return Err("unsupported number provider".into());}
    let lo=integer(j.get("min").ok_or("min absent")?,max)?;
    let hi=integer(j.get("max").ok_or("max absent")?,max)?;
    if lo>hi{return Err("reversed interval".into());}Ok((lo,hi))
}
fn no_list(j:&Json,k:&str)->Result<(),String>{
    if !list(j.get(k))?.is_empty(){return Err(format!("unsupported {k}"));}Ok(())
}
fn resource_id(s:&str)->bool{s.strip_prefix("minecraft:").is_some_and(|p|!p.is_empty()&&p.bytes().all(|b|b.is_ascii_lowercase()||b.is_ascii_digit()||matches!(b,b'_'|b'/'|b'.'|b'-')))}
fn non_echo_function(f:&Json)->Result<(),String>{
    // These functions can only change count or non-echo item properties; a
    // book may become an enchanted book, never an echo shard. Do not accept
    // set_item, sequences, table references or unknown functions. This
    // projection does not evaluate/distribute their non-echo results.
    let rows=f.as_obj().ok_or("function object required")?;
    for(i,(k,_))in rows.iter().enumerate(){if rows[..i].iter().any(|(old,_)|old==k){return Err("duplicate function field".into());}}
    let name=f.get("function").and_then(Json::as_str).ok_or("function absent")?;
    if !matches!(name,"minecraft:set_count"|"minecraft:set_damage"|"minecraft:enchant_randomly"|"minecraft:enchant_with_levels"|"minecraft:set_potion"|"minecraft:set_components"){return Err(format!("non-echo function unsupported: {name}"));}
    Ok(())
}
impl Catalog{
    pub(crate) fn from_bytes(bytes:&[u8])->Result<Self,String>{
        let j=parse_json(bytes)?;
        fields(&j,&["type","pools","functions","random_sequence"])?;
        if j.get("type").and_then(Json::as_str)!=Some("minecraft:chest"){return Err("not a chest table".into());}
        if j.get("random_sequence").is_some_and(|x|!x.as_str().is_some_and(resource_id)){return Err("invalid random sequence id".into());}
        no_list(&j,"functions")?;
        let input=list(j.get("pools"))?;if input.is_empty()||input.len()>16{return Err("invalid pool count".into());}
        let mut pools=Vec::new();let mut has_echo=false;let mut max_count=0u32;
        for p in input{
            fields(p,&["rolls","bonus_rolls","entries","conditions","functions"])?;
            no_list(p,"conditions")?;no_list(p,"functions")?;
            // This disposable sample uses luck=0; only a zero bonus provider
            // is admitted so no unsupported random provider is evaluated.
            if p.get("bonus_rolls").is_some_and(|v|v.as_f64()!=Some(0.)){return Err("unsupported bonus rolls".into());}
            let rolls=range(p.get("rolls").ok_or("rolls absent")?,64)?;
            let rows=list(p.get("entries"))?;if rows.is_empty()||rows.len()>256{return Err("invalid entries".into());}
            let mut entries=Vec::new();let mut total=0u32;let mut pool_max=0;
            for e in rows{
                fields(e,&["type","name","weight","quality","conditions","functions"])?;
                no_list(e,"conditions")?;
                let kind=e.get("type").and_then(Json::as_str).ok_or("entry type absent")?;
                let item=match kind{
                    "minecraft:item"=>{let name=e.get("name").and_then(Json::as_str).ok_or("item absent")?;
                        if !resource_id(name){return Err("unverified item id".into());}Some(name)},
                    "minecraft:empty" if e.get("name").is_none()=>None,
                    _=>return Err("unsupported weighted entry (not one item/empty)".into()),
                };
                let weight=e.get("weight").map(|v|integer(v,1_000_000)).transpose()?.unwrap_or(1);
                total=total.checked_add(weight).ok_or("weight overflow")?;
                // Java effective weight=max(0,weight+quality*luck). Only
                // finite integral quality is supported, luck fixed at zero.
                if e.get("quality").is_some_and(|q|!q.as_f64().is_some_and(|n|n.is_finite()&&n.fract()==0.&&n.abs()<=1_000_000.)){return Err("invalid quality".into());}
                let funcs=list(e.get("functions"))?;
                let count=if item==Some("minecraft:echo_shard"){
                    let r=match funcs{
                        []=>(1,1),
                        [f]=>{fields(f,&["function","count","add","conditions"])?;
                            no_list(f,"conditions")?;
                            if f.get("function").and_then(Json::as_str)!=Some("minecraft:set_count")||f.get("add").is_some_and(|v|v.as_bool()!=Some(false)){return Err("unsupported echo function".into());}
                            range(f.get("count").ok_or("echo count absent")?,64)?
                        },
                        _=>return Err("multiple echo functions unsupported".into()),
                    };
                    if weight>0&&r.1>0&&rolls.1>0{has_echo=true;pool_max=pool_max.max(r.1);}Some(r)
                }else{
                    for f in funcs{non_echo_function(f)?;}None
                };
                entries.push(Entry{weight,count});
            }
            if total==0{return Err("zero effective total weight".into());}
            max_count=max_count.checked_add(rolls.1*pool_max).ok_or("count overflow")?;
            if max_count>27*64{return Err("projected chest exceeds capacity".into());}
            pools.push(Pool{rolls,total,entries});
        }
        if !has_echo{return Err("no reachable echo shard entry".into());}
        Ok(Self{pools,digest:crate::updater::sha256_hex(bytes)})
    }
    pub(crate) fn digest(&self)->&str{&self.digest}
    fn pick(p:&Pool,mut ticket:u32)->Option<(u32,u32)>{
        assert!(ticket<p.total);
        for e in &p.entries{if ticket<e.weight{return e.count;}ticket-=e.weight;}
        unreachable!("validated denominator")
    }
    pub(crate) fn count(&self,seed:u64)->u32{
        let mut rng=Rng(seed);let mut count=0;
        for p in &self.pools{
            for _ in 0..rng.range(p.rolls){
                if let Some(r)=Self::pick(p,rng.below(p.total)){count+=rng.range(r);}
            }
        }count
    }
}
struct Rng(u64);
impl Rng{
    fn next(&mut self)->u64{self.0=self.0.wrapping_add(0x9e3779b97f4a7c15);let mut z=self.0;z=(z^(z>>30)).wrapping_mul(0xbf58476d1ce4e5b9);z=(z^(z>>27)).wrapping_mul(0x94d049bb133111eb);z^(z>>31)}
    fn below(&mut self,n:u32)->u32{let n=u64::from(n);let threshold=n.wrapping_neg()%n;loop{let r=self.next();if r>=threshold{return (r%n)as u32;}}}
    fn range(&mut self,(lo,hi):(u32,u32))->u32{if lo==hi{lo}else{lo+self.below(hi-lo+1)}}
}
#[cfg(test)]
mod tests{
    use super::*;
    const SYNTH:&str=r#"{"type":"minecraft:chest","pools":[{"rolls":2,"bonus_rolls":0,"entries":[{"type":"minecraft:item","name":"minecraft:echo_shard","weight":3,"functions":[{"function":"minecraft:set_count","count":{"type":"minecraft:uniform","min":1,"max":2}}]},{"type":"minecraft:item","name":"minecraft:disc_fragment_5","weight":7},{"type":"minecraft:item","name":"minecraft:book","functions":[{"function":"minecraft:enchant_randomly"}]},{"type":"minecraft:empty","weight":5}]}]}"#;
    #[test]
    fn recovery_echo_projection_exact_weights_no_alias(){
        let c=Catalog::from_bytes(SYNTH.as_bytes()).unwrap();
        assert_eq!(c.pools[0].total,16);assert_eq!((0..16).filter(|&n|Catalog::pick(&c.pools[0],n).is_some()).count(),3);
        let sums:Vec<_>=(0..100_000).map(|s|c.count(s)).collect();
        assert!(sums.contains(&0)&&sums.contains(&4));assert!(sums.iter().all(|n|*n<=4));
        // Deterministic statistical sanity, theoretical mean 2*3/16*1.5.
        let mean=sums.iter().sum::<u32>()as f64/sums.len()as f64;assert!((mean-0.5625).abs()<0.02);
        for bad in [SYNTH.replace("minecraft:echo_shard","minecraft:disc_fragment_5"),SYNTH.replace("\"weight\":3","\"weight\":3,\"weight\":4"),SYNTH.replace("\"weight\":3","\"weight\":-3"),SYNTH.replace("minecraft:set_count","minecraft:set_item"),SYNTH.replace("minecraft:enchant_randomly","minecraft:set_item"),SYNTH.replace("minecraft:empty","minecraft:tag"),SYNTH.replace("\"bonus_rolls\":0","\"bonus_rolls\":1"),SYNTH.replace("\"rolls\":2","\"rolls\":2,\"conditions\":[{}]"),SYNTH.replace("\"max\":2","\"max\":65")]{
            assert!(Catalog::from_bytes(bad.as_bytes()).is_err(),"{bad}");
        }
        println!("RECOVERY_ECHO_WEIGHT_PROJECTION_OK denominator=16 echo_tickets=3 non_echo_tickets=13 seeds=100000 rejected=9 mean={mean:.5}");
    }
}
