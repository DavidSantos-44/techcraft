//! Private QA prototype for the factual default Java 1.21.1 fisherman
//! candidate table (audit 57f61290). No profession/save IDs, gameplay,
//! Java RNG implementation, inferred villager type or unsupported trade.
use crate::{item::*,village::TradeOffer,texpack::crc32};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum VillagerType { Unknown, Plains, Taiga, Snow, Desert, Jungle, Savanna, Swamp }
impl VillagerType {
    const ALL:[Self;8]=[Self::Unknown,Self::Plains,Self::Taiga,Self::Snow,Self::Desert,Self::Jungle,Self::Savanna,Self::Swamp];
    fn label(self)->&'static str{match self{
        Self::Unknown=>"unknown",Self::Plains=>"plains",Self::Taiga=>"taiga",Self::Snow=>"snow",
        Self::Desert=>"desert",Self::Jungle=>"jungle",Self::Savanna=>"savanna",Self::Swamp=>"swamp",
    }}
    fn parse(s:&str)->Option<Self>{Self::ALL.into_iter().find(|t|t.label()==s)}
    fn boat(self)->Option<&'static str>{match self{
        Self::Unknown=>None,Self::Plains=>Some("oak_boat"),Self::Taiga|Self::Snow=>Some("spruce_boat"),
        Self::Desert|Self::Jungle=>Some("jungle_boat"),Self::Savanna=>Some("acacia_boat"),Self::Swamp=>Some("dark_oak_boat"),
    }}
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Listing {
    Flat(TradeOffer),
    EnchantedRod{base:u8,min_level:u8,max_level:u8,uses:u8,xp:u32},
    BoatByType{uses:u8,xp:u32},
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Candidate {
    // Semantic QA label, not a registry/disk ID; the original listing
    // order is separately captured by CATALOG and explicit sample draws.
    key:&'static str, level:u8, multiplier_percent:u8, listing:Listing,
}
const fn flat(key:&'static str,level:u8,a:ItemId,ac:u8,b:Option<(ItemId,u8)>,out:ItemId,n:u8,uses:u8,xp:u32)->Candidate{
    Candidate{key,level,multiplier_percent:5,listing:Listing::Flat(TradeOffer{level,cost_item:a,cost_count:ac,
        second_cost:b,result_item:out,result_count:n,max_uses:uses,xp})}
}
const CATALOG:[Candidate;12]=[
    flat("string_to_emerald",1,ITEM_STRING,20,None,ITEM_EMERALD,1,16,2),
    flat("coal_to_emerald",1,ITEM_COAL,10,None,ITEM_EMERALD,1,16,2),
    flat("cook_cod",1,ITEM_EMERALD,1,Some((ITEM_COD,6)),ITEM_COOKED_COD,6,16,1),
    flat("cod_bucket",1,ITEM_EMERALD,3,None,ITEM_COD_BUCKET,1,16,1),
    flat("cod_to_emerald",2,ITEM_COD,15,None,ITEM_EMERALD,1,16,10),
    flat("cook_salmon",2,ITEM_EMERALD,1,Some((ITEM_SALMON,6)),ITEM_COOKED_SALMON,6,16,5),
    flat("campfire",2,ITEM_EMERALD,2,None,ITEM_CAMPFIRE,1,12,5),
    flat("salmon_to_emerald",3,ITEM_SALMON,13,None,ITEM_EMERALD,1,16,20),
    Candidate{key:"enchanted_rod",level:3,multiplier_percent:20,
        listing:Listing::EnchantedRod{base:3,min_level:5,max_level:19,uses:3,xp:10}},
    flat("tropical_to_emerald",4,ITEM_TROPICAL_FISH,6,None,ITEM_EMERALD,1,12,30),
    flat("puffer_to_emerald",5,ITEM_PUFFERFISH,4,None,ITEM_EMERALD,1,12,30),
    Candidate{key:"boat_by_type",level:5,multiplier_percent:5,listing:Listing::BoatByType{uses:12,xp:30}},
];
fn candidates(level:u8)->Option<&'static [Candidate]>{Some(match level{1=>&CATALOG[0..4],2=>&CATALOG[4..7],3=>&CATALOG[7..9],4=>&CATALOG[9..10],5=>&CATALOG[10..12],_=>return None})}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Blocked { EnchantMetadata, UnknownVillagerType, BoatVariantUnrepresented(&'static str) }
fn resolve(c:Candidate,ty:VillagerType)->Result<TradeOffer,Blocked>{match c.listing{
    Listing::Flat(offer)=>Ok(offer),
    Listing::EnchantedRod{..}=>Err(Blocked::EnchantMetadata),
    Listing::BoatByType{uses,xp}=>match ty.boat(){
        Some("oak_boat")=>Ok(TradeOffer{level:c.level,cost_item:ITEM_OAK_BOAT,cost_count:1,second_cost:None,
            result_item:ITEM_EMERALD,result_count:1,max_uses:uses,xp}),
        Some(b)=>Err(Blocked::BoatVariantUnrepresented(b)),None=>Err(Blocked::UnknownVillagerType),
    },
}}
// Exactly remove uniformly sampled candidate indexes supplied by caller.
// No modulo/clamping, implicit RNG or reroll for unresolved candidates.
fn select(level:u8,draws:&[usize])->Option<Vec<Candidate>>{
    let mut left=candidates(level)?.to_vec();
    if draws.len()!=left.len().min(2){return None;}
    let mut selected=Vec::new();
    for &draw in draws{if draw>=left.len(){return None;}selected.push(left.remove(draw));}
    Some(selected)
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct Chosen { candidate:Candidate, uses:u8 }
#[derive(Clone,Debug,PartialEq,Eq)]
struct Selection { mob:u64, ty:VillagerType, level:u8, rows:Vec<Chosen> }
impl Selection{
    fn new(mob:u64,ty:VillagerType)->Option<Self>{(mob!=0).then_some(Self{mob,ty,level:0,rows:Vec::new()})}
    fn add_level(&mut self,draws:&[usize])->Option<()> {
        let next=self.level.checked_add(1)?;
        let selected=select(next,draws)?;
        self.rows.extend(selected.into_iter().map(|candidate|Chosen{candidate,uses:0}));
        self.level=next;
        Some(())
    }
    // QA state injection only: no item debit, XP or restock simulation.
    // Real confirmed uses of a representable selection may be recorded;
    // unresolved offers retain their slot and can never be consumed.
    fn restore_confirmed_uses(&mut self,index:usize,uses:u8)->Option<()>{
        let row=self.rows.get_mut(index)?;
        let max=resolve(row.candidate,self.ty).ok()?.max_uses;
        if uses>max{return None;}
        row.uses=uses;Some(())
    }
    fn valid(&self)->bool{
        if self.mob==0||self.level>5{return false;}
        let mut i=0;
        for l in 1..=self.level{
            let c=candidates(l).unwrap();let n=c.len().min(2);
            let Some(rows)=self.rows.get(i..i+n)else{return false;};
            for (j,row) in rows.iter().enumerate(){
                if !c.contains(&row.candidate)||rows[..j].iter().any(|r|r.candidate==row.candidate){return false;}
                let max=resolve(row.candidate,self.ty).map_or(0,|o|o.max_uses);
                if row.uses>max{return false;}
            }
            i+=n;
        }
        i==self.rows.len()
    }
    // Private test record only. A semantic label is not a persistent
    // global offer ID; no DVXL version or user save is recognized.
    fn encode(&self)->Option<Vec<u8>>{
        if !self.valid(){return None;}
        let mut text=format!("fisherman-selection-qa\n{}\n{}\n{}\n",self.mob,self.ty.label(),self.level);
        for row in &self.rows{text.push_str(&format!("{}:{}\n",row.candidate.key,row.uses));}
        let mut bytes=text.into_bytes();bytes.extend_from_slice(&crc32(&bytes).to_le_bytes());Some(bytes)
    }
    fn decode(bytes:&[u8],expected_mob:u64)->Option<Self>{
        if bytes.len()<4||bytes.len()>1024{return None;}
        let (body,tag)=bytes.split_at(bytes.len()-4);
        if crc32(body).to_le_bytes()!=tag{return None;}
        let mut lines=std::str::from_utf8(body).ok()?.lines();
        if lines.next()? != "fisherman-selection-qa"{return None;}
        let mob=lines.next()?.parse().ok()?;
        if mob!=expected_mob{return None;}
        let ty=VillagerType::parse(lines.next()?)?;
        let level=lines.next()?.parse().ok()?;
        let mut rows=Vec::new();
        for line in lines{
            if rows.len()>=9{return None;}
            let (key,uses)=line.split_once(':')?;
            let candidate=*CATALOG.iter().find(|c|c.key==key)?;
            rows.push(Chosen{candidate,uses:uses.parse().ok()?});
        }
        let s=Self{mob,ty,level,rows};
        (s.encode()?.as_slice()==bytes).then_some(s)
    }
}

#[test]
fn fisherman_selection_qa_catalog_and_exhaustive_draws(){
    assert_eq!(CATALOG.iter().map(|c|c.level).collect::<Vec<_>>(),[1,1,1,1,2,2,2,3,3,4,5,5]);
    let items=ItemRegistry::new();
    let expected=[
        (ITEM_STRING,20,None,ITEM_EMERALD,1,16,2),
        (ITEM_COAL,10,None,ITEM_EMERALD,1,16,2),
        (ITEM_EMERALD,1,Some((ITEM_COD,6)),ITEM_COOKED_COD,6,16,1),
        (ITEM_EMERALD,3,None,ITEM_COD_BUCKET,1,16,1),
        (ITEM_COD,15,None,ITEM_EMERALD,1,16,10),
        (ITEM_EMERALD,1,Some((ITEM_SALMON,6)),ITEM_COOKED_SALMON,6,16,5),
        (ITEM_EMERALD,2,None,ITEM_CAMPFIRE,1,12,5),
        (ITEM_SALMON,13,None,ITEM_EMERALD,1,16,20),
        (ITEM_TROPICAL_FISH,6,None,ITEM_EMERALD,1,12,30),
        (ITEM_PUFFERFISH,4,None,ITEM_EMERALD,1,12,30),
    ];
    let concrete:Vec<_>=CATALOG.iter().filter_map(|c|match c.listing{Listing::Flat(o)=>{assert_eq!(c.multiplier_percent,5);Some(o)},_=>None}).collect();
    assert_eq!(concrete.len(),expected.len());
    for (o,(a,n,b,r,k,uses,xp)) in concrete.into_iter().zip(expected){
        assert_eq!((o.cost_item,o.cost_count,o.second_cost,o.result_item,o.result_count,o.max_uses,o.xp),(a,n,b,r,k,uses,xp));
        assert!(items.get(a).is_some()&&items.get(r).is_some()&&b.is_none_or(|(id,_)|items.get(id).is_some()));
    }
    let rod=CATALOG[8];assert_eq!(rod.multiplier_percent,20);
    assert_eq!(rod.listing,Listing::EnchantedRod{base:3,min_level:5,max_level:19,uses:3,xp:10});
    assert_eq!(resolve(rod,VillagerType::Plains),Err(Blocked::EnchantMetadata));
    let boat=CATALOG[11];assert_eq!(boat.multiplier_percent,5);
    assert_eq!(boat.listing,Listing::BoatByType{uses:12,xp:30});
    for (ty,name) in VillagerType::ALL.into_iter().zip([None,Some("oak_boat"),Some("spruce_boat"),Some("spruce_boat"),Some("jungle_boat"),Some("jungle_boat"),Some("acacia_boat"),Some("dark_oak_boat")]){
        assert_eq!(ty.boat(),name);
        match name{
            Some("oak_boat")=>{let o=resolve(boat,ty).unwrap();assert_eq!((o.cost_item,o.cost_count,o.result_item,o.result_count,o.max_uses,o.xp),(ITEM_OAK_BOAT,1,ITEM_EMERALD,1,12,30));}
            Some(other)=>assert_eq!(resolve(boat,ty),Err(Blocked::BoatVariantUnrepresented(other))),
            None=>assert_eq!(resolve(boat,ty),Err(Blocked::UnknownVillagerType)),
        }
    }
    let mut layouts=0;let mut distinct=std::collections::HashSet::new();
    for a in 0..4{for b in 0..3{for c in 0..3{for d in 0..2{for e in 0..2{for f in 0..2{
        let mut s=Selection::new(101,VillagerType::Unknown).unwrap();
        for draws in [&[a,b][..],&[c,d][..],&[e,0][..],&[0][..],&[f,0][..]]{s.add_level(draws).unwrap();}
        assert_eq!(s.rows.len(),9);assert!(s.valid());assert!(distinct.insert(s.rows.iter().map(|r|r.candidate.key).collect::<Vec<_>>()));let bytes=s.encode().unwrap();assert_eq!(Selection::decode(&bytes,101),Some(s));
        layouts+=1;
    }}}}}}
    assert_eq!(layouts,288);assert_eq!(distinct.len(),288);
    assert!(select(0,&[]).is_none()&&select(6,&[]).is_none());
    assert!(select(1,&[4,0]).is_none()&&select(1,&[0,3]).is_none()&&select(2,&[0]).is_none()&&select(4,&[0,0]).is_none());
    println!("FISHERMAN_CATALOG_QA_OK candidates=12 flat=10 levels=4,3,2,1,2 selected=2,2,2,1,2 complete_draw_layouts=288 types=8 native_rng_claim=0 unresolved_retained=1");
}

#[test]
fn fisherman_selection_qa_private_persistence_atomic_and_negative(){
    let mut s=Selection::new(811,VillagerType::Taiga).unwrap();let empty=s.clone();
    assert!(s.add_level(&[3,3]).is_none());assert_eq!(s,empty);
    s.add_level(&[3,1]).unwrap();s.restore_confirmed_uses(0,16).unwrap();
    let original=s.clone();assert!(s.restore_confirmed_uses(0,17).is_none());assert_eq!(s,original);
    // Test reopen between levels: keep order and exhausted stock rather
    // than rerolling when adding the later level.
    let root=std::env::temp_dir().join(format!("tc-fisherman-selection-qa-{}",std::process::id()));
    std::fs::create_dir(&root).unwrap();
    struct Guard(std::path::PathBuf);impl Drop for Guard{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let _guard=Guard(root.clone());let path=root.join("selection.qa");
    let first=s.encode().unwrap();std::fs::write(&path,&first).unwrap();
    s=Selection::decode(&std::fs::read(&path).unwrap(),811).unwrap();assert_eq!(s,original);
    for draws in [&[2,0][..],&[1,0][..],&[0][..],&[1,0][..]]{s.add_level(draws).unwrap();}
    assert_eq!(s.rows[0].uses,16);assert_eq!(s.rows[4].candidate.key,"enchanted_rod");assert_eq!(s.rows[7].candidate.key,"boat_by_type");
    assert!(s.restore_confirmed_uses(4,1).is_none());assert!(s.restore_confirmed_uses(7,1).is_none());
    let full=s.encode().unwrap();std::fs::write(&path,&full).unwrap();
    let again=Selection::decode(&std::fs::read(&path).unwrap(),811).unwrap();assert_eq!(again,s);assert_eq!(again.encode().unwrap(),full);
    assert!(Selection::decode(&full,812).is_none());
    let mut damaged=full.clone();let end=damaged.len()-1;damaged[end]^=1;assert!(Selection::decode(&damaged,811).is_none());
    let body=std::str::from_utf8(&full[..full.len()-4]).unwrap();
    for b in [
        body.replace("taiga","invented"),
        body.replace("cod_bucket:16","cod_bucket:17"),
        body.replace("enchanted_rod:0","enchanted_rod:1"),
        body.replace("boat_by_type:0","boat_by_type:1"),
        body.replace("coal_to_emerald:0","cod_bucket:0"),
        body.replace("coal_to_emerald:0","salmon_to_emerald:0"),
        body.replace("boat_by_type:0\n",""),
        body.replace("811\n","0811\n"),
        body.replace("cod_bucket:16","unknown:16"),
    ]{
        assert_ne!(b,body);
        let mut v=b.into_bytes();v.extend_from_slice(&crc32(&v).to_le_bytes());
        assert!(Selection::decode(&v,811).is_none());
    }
    assert_eq!(std::fs::read(&path).unwrap(),full);
    assert_eq!(crate::village::Profession::ALL.len(),4);assert!(crate::village::Profession::from_id(4).is_none());
    println!("FISHERMAN_PERSISTENCE_QA_OK levels=5 selected=9 reopens=2 uses_exact=1 blocked=2 malformed_crc_valid=9 bad_crc=1 owner_mismatch=1 source_unchanged=1 normal_ids=4 dvxl=none");
}

#[path="fisherman_type_scope_qa.rs"]
mod type_scope_qa;
