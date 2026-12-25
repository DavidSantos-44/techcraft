//! Offline-player QA raster cadence. Java 1.21.1 stripe order and resident
//! placeholder semantics on the verified subset of map colors. No real App
//! tick hook, multiplayer decorations, generation or final render.
use crate::{cartography_core::{MapId,MapStore,Error as MapError},cartography_sampling_core as numeric,cartography_world_sample::{sample_square,SampleError},dimension::Dimension,world::World};
use std::collections::BTreeMap;

#[derive(Default,Debug)]
pub struct RasterSteps {steps:BTreeMap<u32,i32>}
#[derive(Default,Clone,Copy,Debug,Eq,PartialEq)]
pub struct TickReport{pub stepped:bool,pub visited_columns:usize,pub changed:usize,pub unloaded_pixels:usize,pub unresolved_columns:usize}
impl RasterSteps{
    pub fn step(&self,id:MapId)->i32{self.steps.get(&id.value()).copied().unwrap_or(0)}
    /// `active_hand` must be selected slot or the physical offhand slot,
    /// not item equality. Caller is the single offline player; client ticks
    /// and unrelated inventory stacks must not advance raster step.
    pub fn tick(&mut self,store:&mut MapStore,id:MapId,world:&World,player_x:f64,player_z:f64,active_hand:bool,server:bool)->Result<TickReport,SampleError>{
        if !server||!active_hand{return Ok(TickReport::default());}
        let state=store.get(id).ok_or(SampleError::Store(MapError::Missing))?;let spec=state.spec();
        if state.locked()||spec.dimension!=world.dimension{return Ok(TickReport::default());}
        if world.dimension!=Dimension::Overworld{return Err(SampleError::WrongDimension);}
        let (cx,cz)=numeric::pixel_cursor(spec,player_x,player_z).ok_or(SampleError::Bounds)?;
        let radius=numeric::update_radius(spec.scale,false).ok_or(SampleError::UnsupportedScale)?;
        let step=self.step(id).wrapping_add(1);let mut report=TickReport{stepped:true,..Default::default()};
        let mut updates=Vec::new();let mut previous_changed=false;
        let r=i64::from(radius);let cx64=i64::from(cx);let cz64=i64::from(cz);
        // Clip only impossible coordinates, preserving the prior height
        // sample at z=-1. No candidate x outside map can change a pixel.
        let x0=(cx64-r+1).max(0);let x1=(cx64+r).min(128);
        let z0=(cz64-r-1).max(-1);let z1=(cz64+r).min(128);
        for x in x0..x1{let x=x as i32;
            if x&15!=step&15&&!previous_changed{continue;}
            previous_changed=false;report.visited_columns+=1;let mut prev_height=0.;let first_update=updates.len();let mut unresolved=false;
            for z in z0..z1{let z=z as i32;let (wx,wz)=numeric::sample_origin(spec,x,z).ok_or(SampleError::Bounds)?;
                let sample=match sample_square(world,wx,wz,spec.scale){
                    Ok(s)=>s,
                    Err(SampleError::NonResident)=>{report.unloaded_pixels+=1;continue;},
                    // No fabricated color/height. If a column contains an
                    // unsupported material, decline the entire column so
                    // its later height-dependent shades are never guessed.
                    Err(SampleError::UnknownBlock(_))=>{unresolved=true;break;},
                    Err(e)=>return Err(e),
                };
                if z>=0&&numeric::pixel_write_admitted(x,z,cx,cz,radius){
                    let shade=if sample.base_color==12{numeric::water_shade(sample.average_fluid_depth,x,z)}else{numeric::terrain_shade(sample.average_height,prev_height,spec.scale,x,z)}.ok_or(SampleError::Bounds)?;
                    let value=shade.pack(sample.base_color).ok_or(SampleError::Bounds)?;
                    if state.color(x as usize,z as usize)!=Some(value){updates.push((x as usize,z as usize,value));previous_changed=true;}
                }
                // Updated after all valid samples, even outside the write
                // radius and even for z=-1. Missing placeholder preserves it.
                prev_height=sample.average_height;
            }
            if unresolved{updates.truncate(first_update);previous_changed=false;report.unresolved_columns+=1;}
        }
        report.changed=store.update_pixel_batch(id,world.dimension,&updates).map_err(SampleError::Store)?;
        self.steps.insert(id.value(),step);Ok(report)
    }
}
#[cfg(test)]
mod tests{
    use super::*;use crate::{cartography_core::{MapSpec,MapStack,CartographySlots,MaterialStack,Material},chunk::{Chunk,ChunkPos},block::{STONE,SAND,BlockId},math::IVec3};use std::num::NonZeroU8;
    fn spec()->MapSpec{MapSpec::from_position(0.,0.,Dimension::Overworld,4).unwrap()}
    fn tile(w:&mut World,x:i32,z:i32,height:i32,id:crate::block::BlockId){let (wx,wz)=numeric::sample_origin(spec(),x,z).unwrap();let mut c=Chunk::new(ChunkPos::from_world(wx,wz));for dx in 0..16{for dz in 0..16{c.set(dx,height,dz,id);}}w.insert_chunk(c);}
    fn cursor(x:i32,z:i32)->(f64,f64){let (a,b)=numeric::sample_origin(spec(),x,z).unwrap();(f64::from(a),f64::from(b))}
    #[test]
    fn cartography_raster_tick_actual_stripe_propagation_and_missing_rows(){
        let mut w=World::new(7);for x in 65..=67{tile(&mut w,x,64,100,STONE);}
        // x65 z63 exists, z64 follows with equal height, x66 no predecessor.
        tile(&mut w,65,63,100,STONE);
        // Empty resident tile is not a placeholder: fallback bedrock.
        let (wx,wz)=numeric::sample_origin(spec(),67,65).unwrap();w.insert_chunk(Chunk::new(ChunkPos::from_world(wx,wz)));
        let (px,pz)=cursor(64,64);let mut maps=MapStore::default();let id=maps.create(spec()).unwrap();let second=maps.create(spec()).unwrap();let mut steps=RasterSteps::default();
        maps.update_color(id,Dimension::Overworld,66,64,46).unwrap();
        assert_eq!(steps.tick(&mut maps,id,&w,px,pz,false,true),Ok(TickReport::default()));assert_eq!(steps.tick(&mut maps,id,&w,px,pz,true,false),Ok(TickReport::default()));assert_eq!(steps.step(id),0);
        let r=steps.tick(&mut maps,id,&w,px,pz,true,true).unwrap();assert_eq!((r.visited_columns,r.changed),(2,2));assert!(r.unloaded_pixels>0);assert_eq!(steps.step(id),1);assert_eq!(steps.step(second),0);
        assert_eq!(maps.get(id).unwrap().color(65,63),Some(46));assert_eq!(maps.get(id).unwrap().color(65,64),Some(45));assert_eq!(maps.get(id).unwrap().color(67,64),Some(0));
        let r=steps.tick(&mut maps,id,&w,px,pz,true,true).unwrap();assert_eq!((r.visited_columns,r.changed),(1,0));
        let r=steps.tick(&mut maps,id,&w,px,pz,true,true).unwrap();assert_eq!(r.changed,2);assert_eq!(maps.get(id).unwrap().color(67,64),Some(46));assert_eq!(maps.get(id).unwrap().color(67,65),Some(44));assert_eq!(w.chunk_count(),5);
        // Separate map/player step, Java signed overflow exactly.
        steps.steps.insert(second.value(),i32::MAX);let r=steps.tick(&mut maps,second,&w,px,pz,true,true).unwrap();assert!(r.stepped);assert_eq!(steps.step(second),i32::MIN);
        println!("CARTOGRAPHY_RASTER_STRIPE_OK steps=3 propagation=1 stop=1 missing_keeps_height=1 empty_resident=1 signed_wrap=1 independent_map=1");
    }
    #[test]
    fn cartography_raster_tick_zminus_one_hole_unknown_and_locked(){
        let mut w=World::new(9);tile(&mut w,65,-1,100,STONE);tile(&mut w,65,0,100,STONE);tile(&mut w,65,2,100,SAND);
        tile(&mut w,66,0,100,STONE);tile(&mut w,66,1,101,BlockId(65000));
        let (px,pz)=cursor(64,0);let mut maps=MapStore::default();let id=maps.create(spec()).unwrap();let mut steps=RasterSteps::default();
        let r=steps.tick(&mut maps,id,&w,px,pz,true,true).unwrap();assert_eq!(r.changed,2);assert_eq!(r.unresolved_columns,1);assert_eq!(maps.get(id).unwrap().color(65,0),Some(45));assert_eq!(maps.get(id).unwrap().color(65,2),Some(9));assert_eq!(maps.get(id).unwrap().color(66,0),Some(0));
        assert_eq!(maps.get(id).unwrap().color(65,1),Some(0));
        let nz=NonZeroU8::new(1).unwrap();let mut slots=CartographySlots{input:Some(MapStack{id,count:nz}),material:Some(MaterialStack{kind:Material::GlassPane,count:nz})};let p=slots.preview(&maps).unwrap();let mut out=None;slots.take(&mut maps,p,&mut out,NonZeroU8::new(64).unwrap()).unwrap();let locked=out.unwrap().id;
        let before=maps.encode();assert_eq!(steps.tick(&mut maps,locked,&w,px,pz,true,true),Ok(TickReport::default()));assert_eq!(steps.step(locked),0);assert_eq!(maps.encode(),before);
        let infernal=World::new_dimension(9,Dimension::Infernal);assert_eq!(steps.tick(&mut maps,id,&infernal,px,pz,true,true),Ok(TickReport::default()));assert_eq!(maps.encode(),before);assert_eq!(steps.step(id),1);
        // Batch refuses duplicate writes atomically.
        assert_eq!(maps.update_pixel_batch(id,Dimension::Overworld,&[(0,0,1),(0,0,2)]),Err(MapError::InvalidEncoding));assert_eq!(maps.encode(),before);
        assert_eq!(MapStore::decode(&before).unwrap().encode(),before);assert_eq!(w.get_block(IVec3::new(0,100,0)),crate::block::AIR);
        println!("CARTOGRAPHY_RASTER_BOUNDS_OK zminusone_height=1 missing_gap_height=1 unknown_column_rollback=1 locked=1 wrong_dimension=1 batch_atomic=1 codec=1");
    }
}
