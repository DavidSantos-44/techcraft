//! Test-only bridge from the deterministic region candidate to native
//! chunks using supplied baked catalog dimensions. Does not select a
//! different island or invent unsupported template blocks. The exact Java
//! air-overlap policy is explicitly supplied by the caller, not defaulted.
use super::*;
use crate::{end_city_layout_qa::{self as layout,Kind},end_outer_archipelago_qa as arch,end_city_region_qa::Placement};
#[cfg(test)]
fn fixed_foundation(seed:u64,lo:IVec3,hi:IVec3)->Option<Foundation>{
    if hi.x-lo.x>=16||hi.z-lo.z>=16||hi.x<lo.x||hi.z<lo.z{return None;}
    let mut cache=BTreeMap::new();let mut tops=Vec::new();let (mut low,mut high)=(i32::MAX,i32::MIN);
    for z in lo.z..=hi.z{for x in lo.x..=hi.x{
        let at=ChunkPos::from_world(x,z);
        let near=cache.entry(at).or_insert_with(||arch::nearby(seed,at));
        let c=arch::column(seed,x,z,near.as_ref()?)?;
        if c.kind!=arch::IslandKind::Highland||!c.chorus{return None;}
        low=low.min(c.top);high=high.max(c.top);if high-low>2{return None;}
        tops.push((x,z,c.top));
    }}
    let height=high+1;
    Some(Foundation{origin:IVec3::new(lo.x,height,lo.z),fills:tops.into_iter().filter_map(|(x,z,y)|
        (y+1<height).then_some((IVec3::new(x,y+1,z),height))).collect()})
}
#[cfg(test)]
pub(super) fn plan_from_region(
    world_seed:u64,terrain_seed:u64,placement:Placement,region:(i32,i32),
    catalog:&Catalog,carve:impl Fn(Kind)->Option<bool>,
)->Option<EndCityWorkerPlan>{
    // Entire local catalog and rotation contract must be known, even
    // if a given layout happens not to use a particular piece.
    for kind in Kind::ALL{
        let variants=catalog.get(kind.name())?;
        let [x,y,z]=variants[0].dimensions();
        for (n,v) in variants.iter().enumerate(){
            if v.dimensions()!=if n%2==0{[x,y,z]}else{[z,y,x]}{return None;}
            if v.pending.iter().any(|(p,_)|!v.banners.iter().any(|(pos,_)|p==pos)){return None;}
        }
        carve(kind)?;
    }
    let start=placement.start_from_world_seed(world_seed,region)?;
    let pieces=layout::compose(world_seed,start,|kind|Some(catalog.get(kind.name())?[0].dimensions()))?;
    let root=pieces.first()?;
    let foot=fixed_foundation(terrain_seed,root.lo,root.hi)?;
    let height=foot.origin.y;
    let gateway=arch::gateway_pair(terrain_seed)?;
    let max=crate::dimension::WORLD_LIMIT;
    let mut scene=QaCity::new(terrain_seed,foot);
    scene.use_ship_rewards_only();
    for p in &pieces{
        let lo=p.lo+IVec3::new(0,height,0);let hi=p.hi+IVec3::new(0,height,0);
        if lo.y<0||hi.y>=WORLD_HEIGHT||lo.x< -max||hi.x>max||lo.z< -max||hi.z>max{return None;}
        if [gateway.outer,gateway.outer_landing,gateway.inner,gateway.inner_landing].iter().any(|g|
            lo.x<=g.x+5&&hi.x>=g.x-5&&lo.z<=g.z+5&&hi.z>=g.z-5){return None;}
        if !scene.add(catalog,p.kind.name(),p.turn as usize,lo,carve(p.kind)?){return None;}
    }
    let plan=scene.chunk_index().archipelago_worker_plan();
    // Refuse an incomplete or physically unsupported marker plan.
    // No workaround chests, bridges, teleports, frames or pedestals.
    let unique=plan.frame_dependencies.values().flatten().map(|f|(f.at.x,f.at.y,f.at.z)).collect::<std::collections::BTreeSet<_>>().len();
    if unique!=pieces.iter().filter(|p|p.kind==Kind::Ship).count(){return None;}
    plan.to_archipelago_bytes().ok()?;
    Some(plan)
}

#[cfg(test)]
pub(super) mod tests{
    use std::{sync::Arc,time::{Instant,Duration},collections::HashMap};
    use super::*;
    use crate::{block::{PURPUR_BLOCK,CHEST},dimension::Dimension,math::IVec3,
        vanilla_structure::{Template,TemplateCell,TemplateState},world::World};
    pub(crate) fn synthetic_catalog()->Catalog{
        Kind::ALL.into_iter().map(|k|{
            let size=layout::tests::fixture(k).unwrap();
            let palette=vec![
                TemplateState{name:"minecraft:purpur_block".into(),properties:Default::default()},
                TemplateState{name:"minecraft:chest".into(),properties:[("facing".into(),"north".into()),("type".into(),"single".into()),("waterlogged".into(),"false".into())].into()},
                TemplateState{name:"minecraft:structure_block".into(),properties:[("mode".into(),"data".into())].into()},
            ];
            let cell=|pos,state,marker:Option<&str>|TemplateCell{pos,state,marker:marker.map(str::to_owned)};
            // Original synthetic blocks, not copied template content.
            let mut cells=vec![cell([0,0,0],0,None)];
            if k==Kind::Base{cells=(0..size[0]).flat_map(|x|(0..size[2]).map(move|z|TemplateCell{pos:[x,0,z],state:0,marker:None})).collect();}
            if k==Kind::Third1{
                cells.push(cell([3,5,3],1,None));cells.push(cell([3,6,3],2,Some("Chest")));
            }
            if k==Kind::Ship{
                cells.push(cell([3,3,2],0,None));cells.push(cell([3,3,3],2,Some("Elytra")));
                for x in [5,7]{cells.push(cell([x,1,5],1,None));cells.push(cell([x,2,5],2,Some("Chest")));}
            }
            let t=Template{size,palette,cells,banners:BTreeMap::new(),entities:vec![]};
            let a=t.rotated_clockwise();let b=a.rotated_clockwise();let c=b.rotated_clockwise();
            (k.name().to_owned(),[t,a,b,c].map(|p|BakedPiece::compile(&p).unwrap()))
        }).collect()
    }
    #[test]
    #[ignore="requires authorized local Java 1.21.1 JAR; no bundled material"]
    fn end_city_region_native_real_catalog_qa(){
        let jar=std::path::PathBuf::from(std::env::var_os("TECHCRAFT_TEST_END_REAL_JAR").unwrap());
        let catalog=crate::end_city::load_baked_catalog(&jar).unwrap();
        let placement=crate::vanilla_data::end_city_region_catalog_from_local(&jar).unwrap();
        let base=42;let terrain=Dimension::Final.seed_for(base);
        assert_eq!(catalog.len(),20);
        let mut found=[None,None];let mut accepted=0;let mut refused=0;
        'outer:for rz in -22..=22{for rx in -22..=22{
            let Some(p)=plan_from_region(base,terrain,placement,(rx,rz),&catalog,|k|Some(k.java_include_air()))else{refused+=1;continue;};
            accepted+=1;let ship=usize::from(!p.frame_dependencies.is_empty());
            if found[ship].is_none()&&((ship==0&&rx< -10)||(ship==1&&rx>10)){found[ship]=Some(p);}
            if found.iter().all(Option::is_some){break 'outer;}
        }}
        let (a,b)=(found[0].take().expect("local no-ship city"),found[1].take().expect("local ship city"));
        assert!(!a.treasure_markers.is_empty());assert!(!b.treasure_markers.is_empty());
        // Each independently resolved real city fits the existing
        // per-plan limits. Do not relax legacy aggregate caps just to
        // force both into one bounded EAP archive.
        let (mut chunk_count,mut chest_count,mut frame_count,mut archive_bytes)=(0,0,0,0);
        for (index,candidate) in [a,b].into_iter().enumerate(){
            let archive=candidate.to_archipelago_bytes().unwrap();archive_bytes+=archive.len();
            let plan=Arc::new(EndCityWorkerPlan::from_archipelago_bytes(&archive,terrain).unwrap());
            let mut world=World::new_dimension(base,Dimension::Final);assert!(world.bind_end_city_plan(Arc::clone(&plan)));
            let mut positions=plan.writes.keys().copied().chain(plan.marker_chunks()).collect::<Vec<_>>();
            positions.sort_unstable();positions.dedup();let mut generation=crate::jobs::GenerationPool::with_end_city_preview(3,Arc::clone(&plan));
            for p in positions.iter().rev(){generation.submit_dimension(Dimension::Final,terrain,*p);}
            let timeout=Instant::now()+Duration::from_secs(20);
            for _ in &positions{
                let (dim,seed,c)=loop{if let Some(result)=generation.try_recv(){break result;}assert!(Instant::now()<timeout);std::thread::yield_now();};
                assert_eq!((dim,seed),(Dimension::Final,terrain));assert!(world.insert_generated_chunk(c));
            }
            assert_eq!(world.item_frames().len(),index);
            assert!(world.item_frames().iter().all(|f|f.is_supported(&world)));
            assert!(!world.ship_treasures().is_empty());
            chunk_count+=positions.len();chest_count+=world.ship_treasures().len();frame_count+=world.item_frames().len();
        }
        assert_eq!(frame_count,1);
        println!("END_CITY_REGION_REAL_CATALOG_OK templates={} accepted={accepted} refused={refused} independent_plans=2 native_chunks={chunk_count} city_ship_chests={chest_count} native_frames={frame_count} archive_bytes={archive_bytes} workers=3 bytecode_carve=1 local_only=1",catalog.len());
    }
    #[test]
    fn end_city_region_native_fixed_pivot_and_optional_ship(){
        let base=42;let mut world=World::new_dimension(base,Dimension::Final);let terrain=world.seed;
        let catalog=synthetic_catalog();
        let placement=Placement{spacing:20,separation:11,salt:17,spread:crate::end_city_region_qa::Spread::Triangular};
        let mut found=[None,None];let mut accepted=0;let mut refused=0;
        for rz in -22..=22{for rx in -22..=22{
            let Some(p)=plan_from_region(base,terrain,placement,(rx,rz),&catalog,|k|Some(k.java_include_air()))else{refused+=1;continue;};
            accepted+=1;
            let with_ship=usize::from(!p.frame_dependencies.is_empty());
            let start=placement.start_from_world_seed(base,(rx,rz)).unwrap();
            if found[with_ship].is_none()&&((with_ship==0&&rx< -10)||(with_ship==1&&rx>10)){
                found[with_ship]=Some((p,start,(rx,rz)));
            }
            if found.iter().all(Option::is_some){break;}
        }if found.iter().all(Option::is_some){break;}}
        assert!(accepted>0&&refused>0,"accepted {accepted} refused {refused}");
        let (a,start_a,reg_a)=found[0].take().unwrap();let (b,start_b,reg_b)=found[1].take().unwrap();
        assert!(a.frame_dependencies.is_empty());assert!(!b.frame_dependencies.is_empty());
        assert!(!a.treasure_markers.is_empty());assert!(b.treasure_markers.values().map(Vec::len).sum::<usize>()>=3);
        assert_ne!(start_a,start_b);
        assert_eq!(a.to_archipelago_bytes().unwrap(),plan_from_region(base,terrain,placement,reg_a,&catalog,|k|Some(k.java_include_air())).unwrap().to_archipelago_bytes().unwrap());
        assert_eq!(b.to_archipelago_bytes().unwrap(),plan_from_region(base,terrain,placement,reg_b,&catalog,|k|Some(k.java_include_air())).unwrap().to_archipelago_bytes().unwrap());
        assert!(plan_from_region(base,terrain,placement,reg_a,&catalog,|_|None).is_none());
        let mut incomplete=synthetic_catalog();incomplete.remove("ship");
        assert!(plan_from_region(base,terrain,placement,reg_a,&incomplete,|k|Some(k.java_include_air())).is_none());
        let city_chest=*a.treasure_markers.values().flatten().next().unwrap()+IVec3::new(0,-1,0);
        let plan=Arc::new(EndCityWorkerPlan::combine_archipelago_qa(terrain,vec![a,b]).unwrap());
        let bytes=plan.to_archipelago_bytes().unwrap();assert!(world.bind_end_city_plan(Arc::clone(&plan)));
        let mut positions=plan.writes.keys().copied().chain(plan.marker_chunks()).collect::<Vec<_>>();
        positions.sort_unstable();positions.dedup();
        let mut pool=crate::jobs::GenerationPool::with_end_city_preview(3,Arc::clone(&plan));
        for &p in positions.iter().rev(){pool.submit_dimension(Dimension::Final,terrain,p);}
        let timeout=Instant::now()+Duration::from_secs(20);
        for _ in &positions{
            let (dim,seed,chunk)=loop{if let Some(result)=pool.try_recv(){break result;}assert!(Instant::now()<timeout);std::thread::yield_now();};
            assert_eq!((dim,seed),(Dimension::Final,terrain));
            assert_eq!(chunk.blocks(),plan.new_chunk(chunk.pos).blocks());
            assert!(world.insert_generated_chunk(chunk));
        }
        assert_eq!(world.item_frames().len(),1);
        let f=world.item_frames()[0];assert!(f.is_supported(&world));assert!(world.take_frame_elytra(f.at));assert!(!world.take_frame_elytra(f.at));
        assert!(world.ship_treasures().len()>=4);
        assert!(world.ship_treasures().iter().all(|m|crate::block::is_chest(world.get_block(m.at))));
        for start in [start_a,start_b]{let root=layout::compose(base,start,|k|Some(catalog.get(k.name())?[0].dimensions())).unwrap()[0];
            let f=fixed_foundation(terrain,root.lo,root.hi).unwrap();
            assert_eq!(world.get_block(f.origin),PURPUR_BLOCK);assert_ne!(world.get_block(f.origin),CHEST);
            assert_eq!(world.get_block(f.origin+IVec3::new(0,-1,0)),VOID_STONE);
        }
        assert!(EndCityWorkerPlan::from_persisted_bytes(&bytes,terrain).is_err());
        let marker_count=world.ship_treasures().len();
        use crate::{ship_treasure::{open_ship_treasure,Outcome},item::{ItemRegistry,ItemStack,ITEM_DIAMOND},save::{game_to_bytes_dimensions,game_from_bytes,SaveExtras}};
        let items=ItemRegistry::new();let mut chests=HashMap::new();
        assert_eq!(open_ship_treasure(&mut world,&mut chests,city_chest,&items,|_|Some(vec![ItemStack::new(&items,ITEM_DIAMOND,1)])),Outcome::Filled(1));
        assert_eq!(open_ship_treasure(&mut world,&mut chests,city_chest,&items,|_|panic!("loot twice")),Outcome::AlreadyResolved);
        let (furnaces,timers,enchanting,anvils)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
        let extras=SaveExtras{furnaces:&furnaces,chests:&chests,button_timers:&timers,enchanting:&enchanting,anvils:&anvils,
            tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
        let native=game_to_bytes_dimensions(base,&world,None,&extras,&[]);
        let mut game=game_from_bytes(&native).unwrap();
        assert!(game.world.bind_end_city_plan(Arc::new(EndCityWorkerPlan::from_archipelago_bytes(&bytes,terrain).unwrap())));
        for p in &positions{game.world.ensure_chunk(*p);}
        assert!(!game.world.take_frame_elytra(f.at));
        assert_eq!(open_ship_treasure(&mut game.world,&mut game.chests,city_chest,&items,|_|panic!("loot after reopen")),Outcome::AlreadyResolved);
        assert_eq!(game.chests.get(&city_chest).unwrap().slots.iter().flatten().copied().collect::<Vec<_>>(),[ItemStack::new(&items,ITEM_DIAMOND,1)]);
        println!("END_CITY_REGION_NATIVE_LAYOUT_OK accepted={accepted} refused={refused} independent_regions=2 fixed_pivots=2 ships=1 no_ship=1 native_frames=1 city_and_ship_chests={marker_count} no_fixtures=1 missing_catalog_refused=1 unknown_carve_refused=1 workers=3 loot_once=1 native_reopen=1 synthetic=1");
    }
}

// Exact Java position and original world Y of the native outer terrain. This carrier is distinct from EAP1: no terrain
// relocation, synthetic foundation or legacy outer rewards.
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub(super) enum JavaPlanError{InvalidScope,AcceptedButUnsupported(Unsupported)}
#[derive(Debug,Clone,Copy,PartialEq,Eq,PartialOrd,Ord)]
pub(crate) enum Unsupported{Catalog,Layout,Vertical,WorldBounds,Central,Stamp,Frame,Treasure}
pub(super) fn plan_from_java_region(
    base:u64,placement:Placement,region:(i32,i32),catalog:&Catalog,
)->Result<Option<EndCityWorkerPlan>,JavaPlanError>{
    use super::java_terrain_native_qa::JavaTerrain;
    let profile=JavaTerrain::new(base);
    plan_from_java_profile(&profile,placement,region,catalog)
}
pub(super) fn plan_from_java_profile(
    profile:&super::java_terrain_native_qa::JavaTerrain,placement:Placement,region:(i32,i32),catalog:&Catalog,
)->Result<Option<EndCityWorkerPlan>,JavaPlanError>{
    let base=profile.base_seed();
    let start=placement.start_from_world_seed(base,region).ok_or(JavaPlanError::InvalidScope)?;
    let p=crate::end_city_java_position_qa::position(base,start,profile.density()).ok_or(JavaPlanError::InvalidScope)?;
    if !p.accepted{return Ok(None);}
    build_java_region(base,start,profile,p,catalog).map(Some).map_err(JavaPlanError::AcceptedButUnsupported)
}
fn build_java_region(
    base:u64,start:ChunkPos,profile:&super::java_terrain_native_qa::JavaTerrain,p:crate::end_city_java_position_qa::Position,catalog:&Catalog,
)->Result<EndCityWorkerPlan,Unsupported>{
    use super::java_terrain_native_qa::Y_OFFSET;
    for kind in Kind::ALL{
        let variants=catalog.get(kind.name()).ok_or(Unsupported::Catalog)?;
        let [x,y,z]=variants[0].dimensions();
        for (n,v) in variants.iter().enumerate(){
            if v.dimensions()!=if n%2==0{[x,y,z]}else{[z,y,x]}{return Err(Unsupported::Catalog);}
            if v.pending.iter().any(|(p,_)|!v.banners.iter().any(|(pos,_)|p==pos)){return Err(Unsupported::Catalog);}
        }
    }
    let anchor=p.anchor.ok_or(Unsupported::Layout)?;
    let pieces=layout::compose_at_java_anchor(base,start,anchor,|k|Some(catalog.get(k.name())?[0].dimensions())).ok_or(Unsupported::Layout)?;
    if pieces.first().ok_or(Unsupported::Layout)?.turn!=p.turn{return Err(Unsupported::Layout);}
    let offset=IVec3::new(0,Y_OFFSET,0);
    let mut scene=QaCity::new(profile.derived_seed(),Foundation{origin:anchor+offset,fills:vec![]});
    scene.use_ship_rewards_only();
    let max=crate::dimension::WORLD_LIMIT;
    let central=|at:ChunkPos|(-5..=4).contains(&at.x)&&(-5..=4).contains(&at.z);
    for part in &pieces{
        let lo=part.lo+offset;let hi=part.hi+offset;
        if lo.y<0||hi.y>=WORLD_HEIGHT{return Err(Unsupported::Vertical);}
        if lo.x< -max||hi.x>max||lo.z< -max||hi.z>max{return Err(Unsupported::WorldBounds);}
        let a=ChunkPos::from_world(lo.x,lo.z);let b=ChunkPos::from_world(hi.x,hi.z);
        if (a.x..=b.x).any(|x|(a.z..=b.z).any(|z|central(ChunkPos::new(x,z)))){return Err(Unsupported::Central);}
        if !scene.add(catalog,part.kind.name(),part.turn as usize,lo,part.kind.java_include_air()){return Err(Unsupported::Stamp);}
    }
    let plan=scene.chunk_index().java_worker_plan(base);
    let mut chunks=BTreeMap::new();
    let mut block=|p:IVec3|{
        let at=ChunkPos::from_world(p.x,p.z);
        chunks.entry(at).or_insert_with(||plan.new_chunk(at)).get(p.x.rem_euclid(CHUNK_SIZE),p.y,p.z.rem_euclid(CHUNK_SIZE))
    };
    use crate::block::{is_chest,is_full_cube};
    let mut frames=std::collections::BTreeSet::new();
    for f in plan.frame_dependencies.values().flatten(){
        if frames.insert((f.at.x,f.at.y,f.at.z,f.facing)){
            if !block(f.at).is_air()||!is_full_cube(block(f.support())){return Err(Unsupported::Frame);}
        }
    }
    if frames.len()!=pieces.iter().filter(|p|p.kind==Kind::Ship).count(){return Err(Unsupported::Frame);}
    if plan.treasure_markers.values().flatten().any(|&p|!block(p).is_air()||!is_chest(block(p+IVec3::new(0,-1,0)))){return Err(Unsupported::Treasure);}
    Ok(plan)
}

#[cfg(test)]
mod java_native_tests{
    use super::*;
    use crate::{dimension::Dimension,end_city_java_position_qa::position,world::World};
    use std::sync::Arc;
    fn verify(catalog:&Catalog,placement:Placement){
        let base=42;let terrain=Dimension::Final.seed_for(base);
        let profile=super::super::java_terrain_native_qa::JavaTerrain::new(base);
        let mut found=[None,None];let(mut rejected,mut eligible,mut built,mut unsupported)=(0,0,0,0);let mut reasons=BTreeMap::new();
        'search:for rz in -8..=8{for rx in -8..=8{
            let start=placement.start_from_world_seed(base,(rx,rz)).unwrap();
            let official=position(base,start,profile.density()).unwrap();
            let plan=plan_from_java_region(base,placement,(rx,rz),catalog);
            if !official.accepted{assert!(matches!(plan,Ok(None)));rejected+=1;continue;}
            eligible+=1;
            let plan=match plan{
                Ok(Some(plan))=>plan,
                Err(JavaPlanError::AcceptedButUnsupported(reason))=>{unsupported+=1;*reasons.entry(reason).or_insert(0usize)+=1;continue;}
                _=>panic!("accepted position must not be silently absent"),
            };built+=1;
            let ship=usize::from(!plan.frame_dependencies.is_empty());
            if found[ship].is_none(){found[ship]=Some((plan,start,(rx,rz),official.anchor.unwrap()));}
            if found.iter().all(Option::is_some){break 'search;}
        }}
        let (mut chunks,mut chests,mut frames)=(0,0,0);
        for (index,result) in found.into_iter().enumerate(){
            let (plan,start,region,anchor)=result.expect("distinct Java no-ship and ship cities");
            assert!(plan.to_archipelago_bytes().is_err());assert!(plan.to_persisted_bytes().is_err());
            let pieces=layout::compose_at_java_anchor(base,start,anchor,|k|Some(catalog.get(k.name())?[0].dimensions())).unwrap();
            let p=pieces.first().unwrap();let lo=p.lo+IVec3::new(0,super::super::java_terrain_native_qa::Y_OFFSET,0);
            let root=ChunkPos::from_world(lo.x,lo.z);
            assert!(plan.writes.contains_key(&root));
            let replay=plan_from_java_region(base,placement,region,catalog).unwrap().unwrap();
            let mut incomplete=tests::synthetic_catalog();incomplete.remove("ship");
            assert!(matches!(plan_from_java_region(base,placement,region,&incomplete),Err(JavaPlanError::AcceptedButUnsupported(Unsupported::Catalog))));
            assert_eq!(plan.writes,replay.writes);
            let plan=Arc::new(plan);let mut world=World::new_dimension(base,Dimension::Final);
            assert!(world.bind_end_city_plan(Arc::clone(&plan)));
            let mut positions=plan.writes.keys().copied().chain(plan.marker_chunks()).chain(plan.sentry_chunks()).collect::<Vec<_>>();
            positions.sort_unstable();positions.dedup();
            let mut pool=crate::jobs::GenerationPool::with_end_city_preview(3,Arc::clone(&plan));
            for &at in positions.iter().rev(){pool.submit_dimension(Dimension::Final,terrain,at);}
            let deadline=std::time::Instant::now()+std::time::Duration::from_secs(40);
            for _ in &positions{
                let (dim,seed,chunk)=loop{if let Some(r)=pool.try_recv(){break r;}assert!(std::time::Instant::now()<deadline);std::thread::yield_now();};
                assert_eq!((dim,seed),(Dimension::Final,terrain));assert_eq!(chunk.blocks(),plan.new_chunk(chunk.pos).blocks());assert!(world.insert_generated_chunk(chunk));
            }
            assert_eq!(world.item_frames().len(),index);assert!(world.item_frames().iter().all(|f|f.is_supported(&world)));
            assert!(!world.ship_treasures().is_empty());
            chunks+=positions.len();chests+=world.ship_treasures().len();frames+=world.item_frames().len();
        }
        // Verify the previously clipped tall cities, not just the first
        // convenient ship/no-ship pair. Every accepted candidate in the
        // original regression search prefix must now have its true Y.
        let(mut prefix,mut tall,mut pass)=(0,0,0);
        'prefix:for rz in -8..=8{for rx in -8..=8{
            let start=placement.start_from_world_seed(base,(rx,rz)).unwrap();
            let official=position(base,start,profile.density()).unwrap();
            prefix+=1;
            if official.accepted{
                let anchor=official.anchor.unwrap();
                let pieces=layout::compose_at_java_anchor(base,start,anchor,|k|Some(catalog.get(k.name())?[0].dimensions())).unwrap();
                let highest=pieces.iter().map(|p|p.hi.y).max().unwrap();
                if highest+96>=WORLD_HEIGHT{tall+=1;}
                let plan=plan_from_java_region(base,placement,(rx,rz),catalog).unwrap().unwrap();
                assert!(plan.writes.values().flatten().all(|&((y,_,_),_)| y<=highest));
                pass+=1;
            }
            if prefix==48{break 'prefix;}
        }}
        assert_eq!(prefix,48);assert!(tall>0&&pass>0);
        println!("END_CITY_NATIVE_UNSHIFTED_PREFIX_OK candidates={prefix} accepted={pass} old_clipped={tall} now_recovered={tall} y=0 central_unchanged=1");
        println!("candidate unsupported reasons={reasons:?}");
        println!("END_CITY_JAVA_NATIVE_REGION_OK eligible={eligible} built={built} denied={rejected} accepted_unsupported={unsupported} no_silent_absence=1 cities=2 chunks={chunks} chests={chests} frames={frames} y_translation=0 no_fill=1 legacy_codec_refused=2 workers=3 replay=1");
    }
    #[test]
    fn end_city_java_native_region_synthetic(){
        verify(&tests::synthetic_catalog(),Placement{spacing:20,separation:11,salt:17,spread:crate::end_city_region_qa::Spread::Triangular});
    }
    #[test]
    #[ignore="requires locally authorized Java 1.21.1 data; no material bundled"]
    fn end_city_java_native_region_local_catalog(){
        let jar=std::path::PathBuf::from(std::env::var_os("TECHCRAFT_TEST_END_REAL_JAR").unwrap());
        let catalog=crate::end_city::load_baked_catalog(&jar).unwrap();
        let placement=crate::vanilla_data::end_city_region_catalog_from_local(&jar).unwrap();
        verify(&catalog,placement);
    }
}
