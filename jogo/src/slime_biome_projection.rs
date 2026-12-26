//! TechCraft's own terrain regions mapped to explicitly represented Java
//! biome names. This does not claim the Java climate/noise sampler.
//! The weighted local catalog is never filtered to "only slime"; no
//! structure override or missing biome is silently treated as plains.
use crate::{biome::{self,Biome},chunk::ChunkPos,dimension::Dimension,math::IVec3,
    slime_biome_catalog::Catalog,world::World};

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Kind{
    Plains,Forest,Desert,SnowyTaiga,Jungle,Savanna,Ocean,DeepOcean,Beach,River,DarkForest,Swamp,
    LushCaves,DripstoneCaves,DeepDark,
}
impl Kind{
    pub const fn local_key(self)->&'static str{
        match self{
            Self::Plains=>"plains",Self::Forest=>"forest",Self::Desert=>"desert",Self::SnowyTaiga=>"snowy_taiga",
            Self::Jungle=>"jungle",Self::Savanna=>"savanna",Self::Ocean=>"ocean",Self::DeepOcean=>"deep_ocean",
            Self::Beach=>"beach",Self::River=>"river",Self::DarkForest=>"dark_forest",Self::Swamp=>"swamp",
            Self::LushCaves=>"lush_caves",Self::DripstoneCaves=>"dripstone_caves",Self::DeepDark=>"deep_dark",
        }
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum StructureOverride{PillagerOutpost,SwampHut,Monument}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Deferred{Unloaded,ForeignDimension,OutOfBounds,WrongChunk,UnknownSurface(Biome),
    UnprovenDeepDark,Structure(StructureOverride)}
fn surface(kind:Biome)->Result<Kind,Deferred>{
    Ok(match kind{
        Biome::Plains=>Kind::Plains,Biome::Forest=>Kind::Forest,Biome::Desert=>Kind::Desert,
        Biome::SnowyTaiga=>Kind::SnowyTaiga,Biome::Jungle=>Kind::Jungle,Biome::Savanna=>Kind::Savanna,
        Biome::Ocean=>Kind::Ocean,Biome::DeepOcean=>Kind::DeepOcean,Biome::Beach=>Kind::Beach,
        Biome::River=>Kind::River,Biome::DarkForest=>Kind::DarkForest,
        #[cfg(feature="qa-swamp-native")] Biome::Swamp=>Kind::Swamp,
        // There is no lake or pale garden biome in Java 1.21.1;
        // Mountains combines multiple distinct reference biomes.
        Biome::Lake|Biome::PaleGarden|Biome::Mountains=>return Err(Deferred::UnknownSurface(kind)),
    })
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct Bounds{kind:StructureOverride,lo:IVec3,hi:IVec3}
impl Bounds{
    fn from(kind:StructureOverride,positions:impl Iterator<Item=IVec3>)->Option<Self>{
        let mut lo=IVec3::new(i32::MAX,i32::MAX,i32::MAX);let mut hi=IVec3::new(i32::MIN,i32::MIN,i32::MIN);
        let mut seen=false;
        for p in positions{seen=true;lo=IVec3::new(lo.x.min(p.x),lo.y.min(p.y),lo.z.min(p.z));
            hi=IVec3::new(hi.x.max(p.x),hi.y.max(p.y),hi.z.max(p.z));}
        seen.then_some(Self{kind,lo,hi})
    }
    fn contains(self,p:IVec3)->bool{
        (self.lo.x..=self.hi.x).contains(&p.x)&&(self.lo.y..=self.hi.y).contains(&p.y)&&(self.lo.z..=self.hi.z).contains(&p.z)
    }
}
/// One bounded read-only projection per resident chunk. Generated
/// terrain is deterministic and independent of player edits. Cache
/// structure bounds once, never scan plans/lock their cache per roll.
/// Actual Java spawn override volumes/metadata are not yet integrated;
/// within the engine's structure envelopes we explicitly defer.
pub struct ProjectionChunk{seed:u64,chunk:ChunkPos,structure:Vec<Bounds>}
impl ProjectionChunk{
    pub fn capture(world:&World,chunk:ChunkPos)->Result<Self,Deferred>{
        if world.dimension!=Dimension::Overworld{return Err(Deferred::ForeignDimension);}
        if world.chunk(chunk).is_none(){return Err(Deferred::Unloaded);}
        let mut structure=Vec::new();
        use crate::estruturas_menores::MinorKind;
        for p in crate::estruturas_menores::plans_intersecting_chunk(world.seed,chunk){
            let kind=match p.kind{MinorKind::PillagerOutpost=>StructureOverride::PillagerOutpost,
                MinorKind::WitchHut=>StructureOverride::SwampHut,_=>continue};
            if let Some(b)=Bounds::from(kind,p.placements.iter().map(|(p,_)|*p)){structure.push(b);}
        }
        for p in crate::monumento::plans_intersecting_chunk(world.seed,chunk){
            if let Some(b)=Bounds::from(StructureOverride::Monument,p.placements.iter().map(|(p,_)|*p)){structure.push(b);}
        }
        Ok(Self{seed:world.seed,chunk,structure})
    }
    pub fn at(&self,world:&World,p:IVec3)->Result<Kind,Deferred>{
        if world.dimension!=Dimension::Overworld{return Err(Deferred::ForeignDimension);}
        if self.seed!=world.seed||self.chunk!=ChunkPos::from_world(p.x,p.z){return Err(Deferred::WrongChunk);}
        if !(0..crate::chunk::WORLD_HEIGHT).contains(&p.y){return Err(Deferred::OutOfBounds);}
        if !world.is_resident(p){return Err(Deferred::Unloaded);}
        if let Some(b)=self.structure.iter().find(|b|b.contains(p)){return Err(Deferred::Structure(b.kind));}
        // Same positive region used by actual generated ancient city
        // gameplay. Old unmarked chunks in its planned footprint aren't
        // mislabeled as either plains or a proven deep dark.
        if crate::cidade_ancestral::ruinas::trevas_profundas(world.seed,p){
            return if world.cidade_qa_em(p){Ok(Kind::DeepDark)}else{Err(Deferred::UnprovenDeepDark)};
        }
        let h=crate::generation::terrain_height(world.seed,p.x,p.z);
        // Same exact vertical interval used by the engine's lush/drip
        // decoration, with generated (not player-edited) height.
        if (10..=(h-5).min(crate::chunk::WORLD_HEIGHT-2)).contains(&p.y){
            match crate::generation::special_cave_region(world.seed,p.x,p.z){
                1=>return Ok(Kind::LushCaves),2=>return Ok(Kind::DripstoneCaves),_=>{}
            }
        }
        let b=crate::generation::water_body_at(world.seed,p.x,p.z)
            .unwrap_or_else(||biome::biome_from(biome::climate_at_height(world.seed,p.x,p.z,h),h));
        surface(b)
    }
}
#[derive(Clone,Debug,PartialEq,Eq)]
pub enum Choice{
    Deferred(Deferred),MissingLocal(Kind),Empty(Kind),InvalidDraw,
    Other{kind:Kind,row:usize,id:String},Costed{kind:Kind,row:usize,id:String},
    SlimeGroup{kind:Kind,row:usize,count:u8},
}
/// Single weighted selection from admitted local metadata. An unsupported
/// entity or costed row is a receipt, not permission to reroll the dice.
/// No spawn side effects, no Java installation required when disabled.
pub fn choose_group(kind:Result<Kind,Deferred>,catalog:&Catalog,mut bounded:impl FnMut(u32)->u32)->Choice{
    let kind=match kind{Ok(k)=>k,Err(e)=>return Choice::Deferred(e)};
    let Some(biome)=catalog.biome(kind.local_key())else{return Choice::MissingLocal(kind);};
    if biome.total_weight()==0{return Choice::Empty(kind);}
    let Some((row,entry))=biome.choose(bounded(biome.total_weight()))else{return Choice::InvalidDraw;};
    if biome.has_cost(&entry.id){return Choice::Costed{kind,row,id:entry.id.clone()};}
    if entry.id!="slime"{return Choice::Other{kind,row,id:entry.id.clone()};}
    let range=u32::from(entry.max-entry.min)+1;let draw=bounded(range);
    if draw>=range{return Choice::InvalidDraw;}
    Choice::SlimeGroup{kind,row,count:entry.min+draw as u8}
}
#[test]
fn slime_biome_projection_exact_selector_no_bias(){
    use crate::slime_biome_catalog::PREFIX;
    let meta=|key:&str,body:&[u8]|(format!("{PREFIX}{key}.json"),body.to_vec());
    let test=br#"{"spawners":{"monster":[{"type":"minecraft:slime","weight":2,"minCount":2,"maxCount":4},{"type":"minecraft:qa_other","weight":5,"minCount":1,"maxCount":1},{"type":"minecraft:slime","weight":3,"minCount":1,"maxCount":1}]},"spawn_costs":{}}"#;
    let empty=br#"{"spawners":{"monster":[]},"spawn_costs":{}}"#;
    let cost=br#"{"spawners":{"monster":[{"type":"minecraft:slime","weight":1,"minCount":1,"maxCount":1}]},"spawn_costs":{"minecraft:slime":{"charge":1,"energy_budget":1}}}"#;
    let c=Catalog::bake(br#"{"id":"1.21.1"}"#,[meta("swamp",test),meta("deep_dark",empty),meta("forest",cost)]).unwrap();
    for (first,second,n) in [(0,0,2),(1,2,4),(7,0,1),(9,0,1)]{
        let mut seq=[first,second].into_iter();let g=choose_group(Ok(Kind::Swamp),&c,|_|seq.next().unwrap());
        let expected=if first<2{0}else{2};assert_eq!(g,Choice::SlimeGroup{kind:Kind::Swamp,row:expected,count:n});assert!(seq.next().is_none());
    }
    for draw in 2..7{let mut calls=0;assert_eq!(choose_group(Ok(Kind::Swamp),&c,|n|{assert_eq!(n,10);calls+=1;draw}),Choice::Other{kind:Kind::Swamp,row:1,id:"qa_other".into()});assert_eq!(calls,1);}
    assert_eq!(choose_group(Ok(Kind::Forest),&c,|_|0),Choice::Costed{kind:Kind::Forest,row:0,id:"slime".into()});
    assert_eq!(choose_group(Ok(Kind::DeepDark),&c,|_|panic!("empty draw")),Choice::Empty(Kind::DeepDark));
    assert_eq!(choose_group(Ok(Kind::Beach),&c,|_|panic!("missing draw")),Choice::MissingLocal(Kind::Beach));
    assert!(matches!(choose_group(Err(Deferred::Structure(StructureOverride::SwampHut)),&c,|_|panic!("override draw")),Choice::Deferred(_)));
    for b in [Biome::Lake,Biome::Mountains,Biome::PaleGarden]{assert_eq!(surface(b),Err(Deferred::UnknownSurface(b)));}
    println!("SLIME_BIOME_PROJECTION_SELECTOR_OK duplicate_rows=2 other_no_reroll=5 cost_refused=1 empty_no_draw=1 missing_no_draw=1 structure_deferred=1");
}
#[test]
fn slime_biome_projection_actual_generated_regions(){
    let seed=73;let mut w=World::new(seed);
    // Generated terrain classification: choose actual admissible
    // region columns away from a city or structure override.
    let mut found=[None;2];
    'search:for cz in -9..=9{for cx in -9..=9{
        let cp=ChunkPos::new(cx,cz);let (ox,oz)=cp.origin();
        for lz in 0..16{for lx in 0..16{
            let x=ox+lx;let z=oz+lz;let region=crate::generation::special_cave_region(seed,x,z);
            if !(1..=2).contains(&region)||found[usize::from(region-1)].is_some(){continue;}
            let y=20;
            if crate::cidade_ancestral::ruinas::trevas_profundas(seed,IVec3::new(x,y,z)){continue;}
            let h=crate::generation::terrain_height(seed,x,z);if h<y+5{continue;}
            found[usize::from(region-1)]=Some((cp,IVec3::new(x,y,z),h));
            if found.iter().all(Option::is_some){break 'search;}
        }}
    }}
    for (i,row) in found.into_iter().enumerate(){
        let (cp,p,h)=row.expect("special region candidate");
        w.insert_generated_chunk(crate::generation::generate_chunk(seed,cp));let before=w.chunk_count();
        let projection=ProjectionChunk::capture(&w,cp).unwrap();
        let expected=if i==0{Kind::LushCaves}else{Kind::DripstoneCaves};
        assert_eq!(projection.at(&w,p),Ok(expected));
        // Adding/removing ordinary player blocks does not change this
        // deterministic region projection or load new chunks.
        w.set_block_quiet(p,crate::block::STONE);assert_eq!(projection.at(&w,p),Ok(expected));
        assert_ne!(projection.at(&w,IVec3::new(p.x,h+1,p.z)),Ok(expected));
        assert_eq!(w.chunk_count(),before);
    }
    let center=crate::cidade_ancestral::ruinas::centro(seed,0,0);
    let p=center+IVec3::new(0,2,0);let cp=ChunkPos::from_world(p.x,p.z);
    let mut old=World::new(seed);old.insert_chunk(crate::chunk::Chunk::new(cp));
    let before=old.chunk_count();let projection=ProjectionChunk::capture(&old,cp).unwrap();
    assert_eq!(projection.at(&old,p),Err(Deferred::UnprovenDeepDark));
    assert_eq!(old.chunk_count(),before);
    old.remove_chunk(cp).unwrap();
    assert_eq!(projection.at(&old,p),Err(Deferred::Unloaded));
    w.insert_generated_chunk(crate::generation::generate_chunk(seed,cp));
    let projection=ProjectionChunk::capture(&w,cp).unwrap();assert_eq!(projection.at(&w,p),Ok(Kind::DeepDark));
    println!("SLIME_BIOME_PROJECTION_WORLD_OK generated_caves=2 edited_unchanged=2 upper_distinct=2 deep_dark_proven=1 unproven_refused=1 unloaded_refused=1 no_load=1");
}
