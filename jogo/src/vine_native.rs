//! Ordinary vine state kernel, separate from cave-vines and glow berries.
//! Five attachment directions are documented in the Java 1.21.1
//! VineBlock API. The narrow support policy below is conservative:
//! proven face anchors and a same-side vine above, no guess across
//! unloaded chunks. Not an exact Java random-growth or face predicate.
use crate::math::IVec3;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
#[repr(u8)]
pub enum Side{North=0,South=1,East=2,West=3,Up=4}
impl Side{
    pub const ALL:[Self;5]=[Self::North,Self::South,Self::East,Self::West,Self::Up];
    pub const fn bit(self)->u8{1<<(self as u8)}
    pub const fn offset(self)->IVec3{
        match self{Self::North=>IVec3::new(0,0,-1),Self::South=>IVec3::new(0,0,1),Self::East=>IVec3::new(1,0,0),Self::West=>IVec3::new(-1,0,0),Self::Up=>IVec3::new(0,1,0)}
    }
    pub const fn name(self)->&'static str{match self{Self::North=>"north",Self::South=>"south",Self::East=>"east",Self::West=>"west",Self::Up=>"up"}}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Vine(u8);
impl Vine{
    pub const fn from_mask(mask:u8)->Option<Self>{if mask>0&&mask<32{Some(Self(mask))}else{None}}
    pub const fn mask(self)->u8{self.0}
    pub const fn has(self,side:Side)->bool{self.0&side.bit()!=0}
    pub const fn with(self,side:Side)->Self{Self(self.0|side.bit())}
    #[cfg(feature="qa-vine-native")]
    pub const fn block(self)->crate::block::BlockId{crate::block::BlockId(3640+self.0 as u16)}
    #[cfg(feature="qa-vine-native")]
    pub const fn from_block(id:crate::block::BlockId)->Option<Self>{
        if id.0>3640&&id.0<=3671{Self::from_mask((id.0-3640)as u8)}else{None}
    }
    pub fn properties(self)->[( &'static str,bool);5]{Side::ALL.map(|s|(s.name(),self.has(s)))}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Evidence{Anchor,Absent,Unloaded}
pub fn side_evidence(side:Side,direct:Evidence,above:Option<Result<Vine,()>>)->Evidence{
    if direct==Evidence::Anchor{return Evidence::Anchor;}
    if side==Side::Up{return direct;}
    match above{
        Some(Ok(v)) if v.has(side)=>Evidence::Anchor,
        Some(Err(()))=>Evidence::Unloaded,
        _=>direct,
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Recheck{Unchanged,Replace(Vine),Remove,Deferred}
/// Only existing attachment bits are retained or removed. Unknown
/// supports defer the entire transaction; a chunk boundary cannot
/// turn a valid vine into a drop or a permanently missing face.
pub fn recheck(state:Vine,mut evidence:impl FnMut(Side)->Evidence)->Recheck{
    let mut keep=0;
    for side in Side::ALL{if state.has(side){
        match evidence(side){Evidence::Anchor=>keep|=side.bit(),Evidence::Absent=>{},Evidence::Unloaded=>return Recheck::Deferred}
    }}
    match Vine::from_mask(keep){Some(s) if s==state=>Recheck::Unchanged,Some(s)=>Recheck::Replace(s),None=>Recheck::Remove}
}
/// Single attachment purchase only when another supported face will be
/// gained; the caller owns the inventory debit after successful commit.
pub fn place(existing:Option<Vine>,side:Side,support:Evidence)->Option<Vine>{
    if support!=Evidence::Anchor||existing.is_some_and(|v|v.has(side)){return None;}
    Vine::from_mask(existing.map_or(0,Vine::mask)|side.bit())
}
/// Known official gameplay: ordinary vines are non-solid/climbable
/// and recoverable using shears. Tool wear and loot are separate App steps.
pub const fn collectible_with_shears(shears:bool)->bool{shears}

#[cfg(test)]
#[test]
fn vine_native_multiface_state_and_unknown_support(){
    assert!(Vine::from_mask(0).is_none());assert!(Vine::from_mask(32).is_none());assert!(Vine::from_mask(255).is_none());
    for m in 1..32{let v=Vine::from_mask(m).unwrap();assert_eq!(v.mask(),m);assert_eq!(v.properties().into_iter().filter(|x|x.1).count(),m.count_ones()as usize);}
    for s in Side::ALL{let v=place(None,s,Evidence::Anchor).unwrap();assert!(v.has(s));assert_eq!(v.mask().count_ones(),1);assert!(place(Some(v),s,Evidence::Anchor).is_none());assert!(place(None,s,Evidence::Absent).is_none());assert!(place(None,s,Evidence::Unloaded).is_none());}
    let a=Vine::from_mask(Side::North.bit()|Side::West.bit()|Side::Up.bit()).unwrap();
    let b=place(Some(a),Side::East,Evidence::Anchor).unwrap();
    assert_eq!(b.mask().count_ones(),4);
    assert_eq!(recheck(b,|s|if s==Side::North||s==Side::Up{Evidence::Anchor}else{Evidence::Absent}),Recheck::Replace(Vine::from_mask(Side::North.bit()|Side::Up.bit()).unwrap()));
    assert_eq!(recheck(b,|s|if s==Side::North{Evidence::Unloaded}else{Evidence::Absent}),Recheck::Deferred);
    assert_eq!(recheck(b,|_|Evidence::Anchor),Recheck::Unchanged);
    assert_eq!(recheck(b,|_|Evidence::Absent),Recheck::Remove);
    assert_eq!(side_evidence(Side::North,Evidence::Absent,Some(Ok(a))),Evidence::Anchor);
    assert_eq!(side_evidence(Side::South,Evidence::Absent,Some(Ok(a))),Evidence::Absent);
    assert_eq!(side_evidence(Side::Up,Evidence::Absent,Some(Ok(a))),Evidence::Absent);
    assert_eq!(side_evidence(Side::West,Evidence::Absent,Some(Err(()))),Evidence::Unloaded);
    assert_eq!(side_evidence(Side::West,Evidence::Anchor,Some(Err(()))),Evidence::Anchor);
    assert!(collectible_with_shears(true));assert!(!collectible_with_shears(false));
    println!("VINE_NATIVE_KERNEL_OK masks=31 direct_faces=5 existing_face_no_debit=1 partial_prune=1 unloaded_deferred=1 chain_same_side=1 shears_only=1");
}


#[cfg(feature="qa-vine-native")]
pub fn selection_bounds(side:Side)->([f32;3],[f32;3]){
    let t=1./16.;match side{
        Side::North=>([0.,0.,0.],[1.,1.,t]),
        Side::South=>([0.,0.,1.-t],[1.,1.,1.]),
        Side::East=>([1.-t,0.,0.],[1.,1.,1.]),
        Side::West=>([0.,0.,0.],[t,1.,1.]),
        Side::Up=>([0.,1.-t,0.],[1.,1.,1.]),
    }
}
#[cfg(feature="qa-vine-native")]
pub fn ray_selection(v:Vine,at:IVec3,origin:crate::math::Vec3,dir:crate::math::Vec3,max:f32)->Option<(f32,Side)>{
    use crate::math::{Aabb,Vec3};
    let offset=Vec3::new(at.x as f32,at.y as f32,at.z as f32);
    Side::ALL.into_iter().filter(|&s|v.has(s)).filter_map(|s|{
        let(a,b)=selection_bounds(s);
        let bounds=Aabb{min:offset+Vec3::new(a[0],a[1],a[2]),max:offset+Vec3::new(b[0],b[1],b[2])};
        crate::endgame::ray_hit_aabb(bounds,origin,dir,max).map(|d|(d,s))
    }).min_by(|a,b|a.0.total_cmp(&b.0))
}

#[cfg(feature="qa-vine-native")]
fn world_evidence(world:&crate::world::World,p:IVec3,side:Side)->Evidence{
    let support=p+side.offset();
    let direct=if !(0..crate::chunk::WORLD_HEIGHT).contains(&support.y){Evidence::Absent}
    else if !world.is_resident(support){Evidence::Unloaded}
    else{
        let id=world.get_block(support);
        if (world.registry.get(id).solid&&crate::block::is_full_cube(id))||crate::block::is_leaves(id){Evidence::Anchor}else{Evidence::Absent}
    };
    let above=p+Side::Up.offset();
    let inherited=if above.y>=crate::chunk::WORLD_HEIGHT{None}
        else if !world.is_resident(above){Some(Err(()))}
        else{Vine::from_block(world.get_block(above)).map(Ok)};
    side_evidence(side,direct,inherited)
}
#[cfg(feature="qa-vine-native")]
pub fn try_attach(world:&mut crate::world::World,p:IVec3,side:Side)->bool{
    if !world.is_resident(p)||!(0..crate::chunk::WORLD_HEIGHT).contains(&p.y){return false;}
    let old=world.get_block(p);let vine=Vine::from_block(old);
    if !old.is_air()&&vine.is_none(){return false;}
    let Some(next)=place(vine,side,world_evidence(world,p,side))else{return false;};
    world.set_block(p,next.block());true
}
#[cfg(feature="qa-vine-native")]
pub fn supported_vine(world:&crate::world::World,p:IVec3)->Option<Vine>{
    let v=Vine::from_block(world.get_block(p))?;
    Side::ALL.into_iter().any(|s|v.has(s)&&world_evidence(world,p,s)==Evidence::Anchor).then_some(v)
}
#[cfg(feature="qa-vine-native")]
pub fn prune_support(world:&mut crate::world::World,edited:IVec3)->Vec<IVec3>{
    let mut changed=Vec::new();
    for side in Side::ALL{
        let d=side.offset();let mut p=IVec3::new(edited.x-d.x,edited.y-d.y,edited.z-d.z);
        while p.y>=0&&p.y<crate::chunk::WORLD_HEIGHT&&world.is_resident(p){
            let Some(v)=Vine::from_block(world.get_block(p))else{break;};
            let next=match recheck(v,|s|world_evidence(world,p,s)){
                Recheck::Replace(v)=>v.block(),Recheck::Remove=>crate::block::AIR,_=>break,
            };
            world.set_block(p,next);changed.push(p);p=IVec3::new(p.x,p.y-1,p.z);
        }
    }
    changed.sort_unstable_by_key(|p|(p.x,p.y,p.z));changed.dedup();changed
}

#[cfg(all(test,feature="qa-vine-native"))]
#[test]
fn vine_native_registry_support_chain_noncollision_and_shears(){
    use crate::{block::{AIR,STONE,WATER,BlockRegistry},item::{ItemRegistry,ItemStack,ITEM_SHEARS,ITEM_VINE},
        math::Vec3,world::World,save,survival::block_drops};
    let reg=BlockRegistry::new();let items=ItemRegistry::new();
    for m in 1..32u8{
        let v=Vine::from_mask(m).unwrap();assert_eq!(Vine::from_block(v.block()),Some(v));
        assert!(!reg.get(v.block()).solid);assert!(!crate::block::is_full_cube(v.block()));
        assert!(crate::block::shape_boxes(v.block()).is_empty());assert_eq!(items.pick_item_for_block(v.block()),Some(ITEM_VINE));
        let mappings=crate::vanilla_model::block_mappings();let row=mappings.iter().find(|r|r.block==v.block()).unwrap();
        assert_eq!(row.blockstate,"vine");assert_eq!(row.state.iter().filter(|(_,v)|*v=="true").count(),m.count_ones()as usize);
    }
    let mut w=World::new(73);let root=IVec3::new(8,153,8);
    for y in 148..=155{for z in 6..=10{for x in 6..=10{w.set_block_quiet(IVec3::new(x,y,z),AIR);}}}
    w.set_block_quiet(root+Side::North.offset(),STONE);
    assert!(try_attach(&mut w,root,Side::North));assert!(!try_attach(&mut w,root,Side::North));
    let lower=IVec3::new(8,152,8);let tail=IVec3::new(8,151,8);
    assert!(try_attach(&mut w,lower,Side::North));assert!(try_attach(&mut w,tail,Side::North));
    assert!(!w.is_solid(tail));assert!(supported_vine(&w,tail).is_some());
    w.set_block_quiet(lower+Side::East.offset(),STONE);assert!(try_attach(&mut w,lower,Side::East));
    w.set_block_quiet(root+Side::North.offset(),AIR);let changed=prune_support(&mut w,root+Side::North.offset());
    assert_eq!(changed.len(),3);assert_eq!(w.get_block(root),AIR);
    assert_eq!(Vine::from_block(w.get_block(lower)).unwrap().mask(),Side::East.bit());assert_eq!(w.get_block(tail),AIR);
    let id=w.get_block(lower);let miss=ray_selection(Vine::from_block(id).unwrap(),lower,Vec3::new(8.5,152.5,10.5),Vec3::new(0.,0.,-1.),5.);
    assert!(miss.is_none());assert!(ray_selection(Vine::from_block(id).unwrap(),lower,Vec3::new(6.5,152.5,8.5),Vec3::new(1.,0.,0.),5.).is_some());
    w.set_block_quiet(root,WATER);assert!(!try_attach(&mut w,root,Side::East));
    let no_tool=block_drops(id,reg.get(id),lower,None,&items,None,false);assert!(no_tool.is_empty());
    let shears=ItemStack::new(&items,ITEM_SHEARS,1);
    assert_eq!(block_drops(id,reg.get(id),lower,Some(shears),&items,None,false),vec![ItemStack::new(&items,ITEM_VINE,1)]);
    let bytes=save::world_to_bytes(&w);let back=save::game_from_bytes(&bytes).unwrap();
    assert_eq!(back.world.get_block(lower),id);assert_eq!(save::world_to_bytes(&back.world),bytes);
    if let Some(path)=std::env::var_os("TECHCRAFT_VINE_WITNESS"){std::fs::write(path,&bytes).unwrap();}
    println!("VINE_NATIVE_REGISTRY_OK states=31 chain_pruned=3 partial_face_preserved=1 no_collision=1 exact_reopen=1 shears_only=1");
}

/// Revisit support across a newly resident chunk boundary, using the
/// existing conservative section ID summaries. Only four touching
/// neighbor columns (faces) and the new chunk itself are examined.
#[cfg(feature="qa-vine-native")]
pub fn recheck_on_arrival(world:&mut crate::world::World,arrival:crate::chunk::ChunkPos)->Vec<IVec3>{
    use crate::chunk::{CHUNK_SIZE,SECTION_HEIGHT,SECTIONS_PER_CHUNK};
    let mut pending=Vec::new();
    for(dx,dz)in [(0,0),(1,0),(-1,0),(0,1),(0,-1)]{
        let pos=arrival.offset(dx,dz);
        let Some(chunk)=world.chunk(pos)else{continue;};let(ox,oz)=pos.origin();
        let xs=if dx==1{0..1}else if dx==-1{CHUNK_SIZE-1..CHUNK_SIZE}else{0..CHUNK_SIZE};
        let zs=if dz==1{0..1}else if dz==-1{CHUNK_SIZE-1..CHUNK_SIZE}else{0..CHUNK_SIZE};
        for section in 0..SECTIONS_PER_CHUNK{
            if !chunk.section_summary(section).any_id(|id|Vine::from_block(id).is_some()){continue;}
            let start=section as i32*SECTION_HEIGHT;
            for z in zs.clone(){for x in xs.clone(){for y in start..start+SECTION_HEIGHT{
                if Vine::from_block(chunk.get(x,y,z)).is_some(){pending.push(IVec3::new(ox+x,y,oz+z));}
            }}}
        }
    }
    pending.sort_unstable_by_key(|p|(std::cmp::Reverse(p.y),p.x,p.z));pending.dedup();
    let mut changed=Vec::new();
    for mut p in pending{
        while p.y>=0&&world.is_resident(p){
            let Some(v)=Vine::from_block(world.get_block(p))else{break;};
            let next=match recheck(v,|s|world_evidence(world,p,s)){
                Recheck::Replace(v)=>v.block(),Recheck::Remove=>crate::block::AIR,_=>break,
            };
            world.set_block(p,next);changed.push(p);p=IVec3::new(p.x,p.y-1,p.z);
        }
    }
    changed.sort_unstable_by_key(|p|(p.x,p.y,p.z));changed.dedup();changed
}
#[cfg(all(test,feature="qa-vine-native"))]
#[test]
fn vine_native_chunk_arrival_does_not_delete_unknown_anchor(){
    use crate::{chunk::{Chunk,ChunkPos},block::{AIR,STONE},world::World};
    let a=ChunkPos::new(0,0);let b=ChunkPos::new(1,0);let p=IVec3::new(15,150,8);
    let v=Vine::from_mask(Side::East.bit()).unwrap();
    let mut w=World::new(73);w.insert_chunk(Chunk::new(a));w.set_block_quiet(p,v.block());
    assert!(!w.is_resident(p+Side::East.offset()));assert!(recheck_on_arrival(&mut w,a).is_empty());assert_eq!(w.get_block(p),v.block());
    let mut q=Chunk::new(b);q.set(0,p.y,8,STONE);w.insert_chunk(q);
    assert!(recheck_on_arrival(&mut w,b).is_empty());assert_eq!(w.get_block(p),v.block());
    let mut missing=World::new(73);missing.insert_chunk(Chunk::new(a));missing.set_block_quiet(p,v.block());
    assert!(recheck_on_arrival(&mut missing,a).is_empty());missing.insert_chunk(Chunk::new(b));
    assert_eq!(recheck_on_arrival(&mut missing,b),vec![p]);assert_eq!(missing.get_block(p),AIR);
    println!("VINE_NATIVE_ARRIVAL_OK unknown_not_removed=1 valid_retained=1 invalid_removed=1 border_only=1");
}
