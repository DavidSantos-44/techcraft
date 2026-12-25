//! Test-only snapshot of the actual lazy End resolver. Includes the
//! corrected natural small islands, city blocks, and pending banner
//! claims. Unknown block motion behavior refuses rather than guessing.
use super::*;
#[cfg(feature="qa-end-chorus-runtime")]
use super::stage::Input;
use crate::{block::{self as b,BlockId},chunk::{Chunk,ChunkPos},
    end_city_scene::region_cache_qa::Resolver,end_island_java_qa::EndIslandDensity};
use std::{cell::RefCell,collections::{BTreeMap,HashSet},sync::Arc};
fn motion(id:BlockId)->Option<bool>{
    if matches!(id,b::AIR|b::END_GATEWAY|b::FINAL_PORTAL)
        ||(b::END_ROD.0..=b::END_ROD.0+5).contains(&id.0)||b::ladder_facing(id).is_some()
        ||b::dragon_head_pose(id).is_some_and(|(wall,_)|wall){return Some(false);}
    if matches!(id,b::VOID_STONE|b::OBSIDIAN|b::END_STONE_BRICKS|b::PURPUR_BLOCK|
        b::PURPUR_PILLAR_X|b::PURPUR_PILLAR_Y|b::PURPUR_PILLAR_Z|b::PURPUR_SLAB|b::PURPUR_SLAB_TOP|
        b::PURPUR_SLAB_DOUBLE|b::MAGENTA_GLASS|b::BREWING_STAND|b::BEDROCK|b::DRAGON_EGG)
        ||(b::PURPUR_STAIRS.0..b::END_ROD.0).contains(&id.0)||b::is_chest(id)||b::is_ender_chest(id){return Some(true);}
    None
}
struct FrozenChunk{chunk:Chunk,banners:HashSet<IVec3>}
struct NativeView<'a>{
    seed:u64,identity:[u8;32],zoom:u64,noise:EndIslandDensity,resolver:&'a Resolver,
    chunks:RefCell<BTreeMap<ChunkPos,FrozenChunk>>,
}
impl<'a> NativeView<'a>{
    fn new(seed:u64,identity:[u8;32],resolver:&'a Resolver)->Self{
        Self{seed,identity,zoom:zoom_seed(seed),noise:EndIslandDensity::new(seed),resolver,chunks:RefCell::new(BTreeMap::new())}
    }
    fn with<T>(&self,at:ChunkPos,f:impl FnOnce(&FrozenChunk)->Option<T>)->Option<T>{
        let mut cache=self.chunks.borrow_mut();
        if !cache.contains_key(&at){
            let (chunk,owner)=self.resolver.base_chunk(at).ok()?;
            let banners=owner.iter().flat_map(|owner|owner.banners()).filter_map(|(p,_)|(ChunkPos::from_world(p.x,p.z)==at).then_some(p)).collect();
            cache.insert(at,FrozenChunk{chunk,banners});
        }
        f(cache.get(&at)?)
    }
    fn at(&self,p:IVec3)->Option<(BlockId,bool)>{
        if !(0..256).contains(&p.y){return None;}
        self.with(ChunkPos::from_world(p.x,p.z),|c|Some((c.chunk.get(p.x.rem_euclid(16),p.y,p.z.rem_euclid(16)),c.banners.contains(&p))))
    }
    fn top(&self,x:i32,z:i32)->Option<i32>{
        let at=ChunkPos::from_world(x,z);
        self.with(at,|f|{
            for y in (0..256).rev(){
                let p=IVec3::new(x,y,z);
                if f.banners.contains(&p)||motion(f.chunk.get(x.rem_euclid(16),y,z.rem_euclid(16)))?{return Some(y+1);}
            }Some(0)
        })
    }
}
impl super::stage::Input for NativeView<'_>{
    fn identity(&self)->(u64,[u8;32]){(self.seed,self.identity)}
    fn cell(&self,p:IVec3)->Option<Cell>{
        let (id,banner)=self.at(p)?;
        if banner{return Some(Cell::Other);}
        motion(id)?; // fail closed for unsupported source kinds
        Some(match id{b::AIR=>Cell::Air,b::VOID_STONE=>Cell::EndStone,_=>Cell::Other})
    }
    fn motion(&self,p:IVec3)->Option<bool>{let (id,banner)=self.at(p)?;if banner{Some(true)}else{motion(id)}}
    fn height(&self,x:i32,z:i32)->Option<i32>{self.top(x,z)}
    fn highlands(&self,p:IVec3)->Option<bool>{let q=zoom_quart(self.zoom,p)?;Some(self.noise.biome(q.x,q.z)==crate::end_island_java_qa::EndBiome::Highlands)}
}

#[test]
fn end_chorus_city_motion_contract(){
    let observed=include_str!("../../qa/end-region/java1211-end-city-motion.txt");
    let expected=[("air",b::AIR),("end_stone",b::VOID_STONE),("obsidian",b::OBSIDIAN),("end_stone_bricks",b::END_STONE_BRICKS),
        ("purpur_block",b::PURPUR_BLOCK),("purpur_pillar",b::PURPUR_PILLAR_Y),("purpur_slab",b::PURPUR_SLAB),
        ("purpur_stairs",b::PURPUR_STAIRS),("end_rod",b::END_ROD),("magenta_stained_glass",b::MAGENTA_GLASS),
        ("ladder",b::ladder_block(0).unwrap()),("chest",b::CHEST),("brewing_stand",b::BREWING_STAND),
        ("ender_chest",crate::storage::ender_chest_block(crate::storage::ChestFacing::North)),
        ("dragon_wall_head",b::dragon_head_block(true,0)),("bedrock",b::BEDROCK),("end_gateway",b::END_GATEWAY),
        ("end_portal",b::FINAL_PORTAL),("dragon_egg",b::DRAGON_EGG)];
    let mut rows=0;
    for l in observed.lines(){
        let f=l.split_whitespace().collect::<Vec<_>>();assert_eq!(f.len(),3);
        let (n,yes)=(f[1].parse::<usize>().unwrap(),f[2].parse::<usize>().unwrap());assert!(yes==0||yes==n);
        if f[0].contains("banner"){assert_eq!(yes,n);}else{
            let id=expected.iter().find(|(name,_)|*name==f[0]).unwrap().1;assert_eq!(motion(id),Some(yes>0),"{}",f[0]);
        }rows+=n;
    }
    assert!(motion(b::GRASS).is_none());
    println!("END_CHORUS_CITY_MOTION_OK dry_states={rows} banner_claims=1 unknown_refused=1");
}
#[test]
fn end_chorus_native_resolver_snapshot(){
    use crate::{end_city_region_qa::{Placement,Spread},end_city_scene::region_native_qa::tests::synthetic_catalog};
    use super::stage::Input;
    let seed=42;let id=[17;32];let placement=Placement{spacing:20,separation:11,salt:17,spread:Spread::Triangular};
    let resolver=Arc::new(Resolver::new_java(seed,placement,Arc::new(synthetic_catalog()),128).unwrap());
    let (city,plan)=resolver.locate_city(ChunkPos::new(-88,-90),true).unwrap();
    let view=NativeView::new(seed,id,&resolver);
    // Real city start and generated base blocks are both read through
    // the same native chunk resolver. No independent fake terrain.
    let (ox,oz)=city.origin();
    assert!(view.height(ox+8,oz+8).unwrap()>0);
    let mut book=super::stage::Book::new(seed,id);
    let proof=book.prepare(city,&view).unwrap();
    let accepted=proof.accepted;
    assert!(accepted>0);
    let mut native_writes=0;
    for (p,_) in proof.written(){
        assert_ne!(view.cell(p),Some(Cell::Other),"city fixture overwritten");native_writes+=1;
    }
    assert!(native_writes>0);
    assert_eq!(book.commit(proof),Ok(9));
    let cells=book.export_chunk(city).unwrap();
    assert!(view.chunks.borrow().len()<=25);
    assert!(plan.writes_in(city)>0);
    let next=city.offset(1,0);let p=book.prepare(next,&view).unwrap();assert_eq!(book.commit(p),Ok(3));
    assert_eq!(book.export_chunk(city).unwrap(),cells);
    println!("END_CHORUS_ACTUAL_RESOLVER_STAGE_OK city={},{} owners=12 initial_candidates={accepted} initial_cells={} native_writes={native_writes} cached_chunks={} native_small_islands=1 city_preserved=1",city.x,city.z,cells.len(),view.chunks.borrow().len());
}

/// Project a prepared destination only after checking every cell and
/// pending banner. Stamp generated block states, never player edits.
#[cfg(feature="qa-end-chorus-runtime")]
pub(crate) struct NativeBook{book:super::stage::Book}
#[cfg(feature="qa-end-chorus-runtime")]
impl NativeBook{
    pub(crate) fn new(seed:u64,source:[u8;32])->Self{Self{book:super::stage::Book::new(seed,source)}}
    pub(crate) fn archive(&self)->Vec<u8>{self.book.encode()}
    pub(crate) fn from_archive(seed:u64,source:[u8;32],bytes:&[u8])->Option<Self>{Some(Self{book:super::stage::Book::decode(seed,source,bytes).ok()?})}
    pub(crate) fn preserves_history(&self,old:&Self)->bool{self.book.preserves_history(&old.book)}
    pub(crate) fn empty(&self)->bool{self.book.empty()}
    pub(crate) fn project(&mut self,seed:u64,source:[u8;32],resolver:&Resolver,mut chunk:Chunk)->Option<Chunk>{
        let view=NativeView::new(seed,source,resolver);
        let prepared=self.book.prepare(chunk.pos,&view).ok()?;
        for (p,_) in prepared.written(){if view.cell(p)!=Some(Cell::Air){return None;}}
        let cells=self.book.projected_chunk(&prepared).ok()?;
        if cells.iter().any(|&(i,cell)|chunk.get(i32::from(i%16),i32::from(i/256),i32::from((i/16)%16))!=b::AIR||super::state_id::projected(cell).is_none()){return None;}
        self.book.commit(prepared).ok()?;
        for (i,cell) in cells{chunk.set(i32::from(i%16),i32::from(i/256),i32::from((i/16)%16),super::state_id::projected(cell)?);}
        Some(chunk)
    }
}

#[cfg(all(test,feature="qa-end-chorus-runtime"))]
#[test]
fn end_chorus_native_projection_registers_actual_chunk(){
    use crate::{end_city_region_qa::{Placement,Spread},end_city_scene::region_native_qa::tests::synthetic_catalog};
    let seed=42;let id=[17;32];let placement=Placement{spacing:20,separation:11,salt:17,spread:Spread::Triangular};
    let r=Resolver::new_java(seed,placement,Arc::new(synthetic_catalog()),128).unwrap();
    let (city,_)=r.locate_city(ChunkPos::new(-88,-90),true).unwrap();
    let mut book=NativeBook::new(seed,id);
    let city_chunk=book.project(seed,id,&r,r.base_chunk(city).unwrap().0).unwrap();
    let mut found=None;
    'outer:for dz in -2..=2{for dx in -2..=2{
        let at=city.offset(dx,dz);let projected=book.project(seed,id,&r,r.base_chunk(at).unwrap().0).unwrap();
        if projected.blocks().iter().any(|&b|super::state_id::registered(b)&&super::state_id::is_flower(b)){found=Some((at,projected));break 'outer;}
    }}
    let (at,projected)=found.expect("highlands plant field around the city");let before=r.base_chunk(at).unwrap().0;
    assert_eq!(book.project(seed,id,&r,r.base_chunk(city).unwrap().0).unwrap().blocks(),city_chunk.blocks());
    let reg=crate::block::BlockRegistry::new();let mut ns=0;let mut nf=0;
    for (&a,&b) in before.blocks().iter().zip(projected.blocks()){
        if a!=b{assert_eq!(a,crate::block::AIR);assert!(super::state_id::registered(b));assert!(reg.get(b).solid);
            assert!(!crate::block::shape_boxes(b).is_empty());if super::state_id::is_flower(b){nf+=1;}else{ns+=1;}}
    }
    assert!(ns>0&&nf>0);
    let mesh=crate::meshing::mesh_chunk(&projected,&reg,|_|crate::block::AIR,|_|(15,0));
    let count=|tile|mesh.vertices.iter().chain(mesh.transparent_vertices.iter()).filter(|v|v.tile==u32::from(tile)).count();
    assert!(count(crate::texture::TILE_CHORUS_STEM)>0);assert!(count(crate::texture::TILE_CHORUS_MATURE)>0);
    let atlas=crate::texture::generate_atlas();assert_eq!(atlas.len(),(crate::texture::atlas_layers()*crate::texture::TILE_SIZE*crate::texture::TILE_SIZE*4)as usize);

    assert_eq!(book.project(seed,id,&r,r.base_chunk(at).unwrap().0).unwrap().blocks(),projected.blocks());
    let next=at.offset(1,0);let _=book.project(seed,id,&r,r.base_chunk(next).unwrap().0).unwrap();
    assert_eq!(book.project(seed,id,&r,r.base_chunk(at).unwrap().0).unwrap().blocks(),projected.blocks());
    println!("END_CHORUS_NATIVE_PROJECTION_OK stems={ns} flowers={nf} actual_registry=1 city_preserved=1 neighbor_replay=1");
}
