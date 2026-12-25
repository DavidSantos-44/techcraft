//! Limited native resident-column and pixel square sampler for Overworld maps.
//! Original implementation from Java 1.21.1 observable map rules. This
//! is QA-only: no chunk generation, map clock, broad palette, waterlogged
//! block approximation, renderer, physical item registration or DVXL save.
use crate::{block::{self,BlockId},cartography_core::{MapId,MapStore,Error as MapError},cartography_sampling_core::{self as numeric,MapShade},chunk::{Chunk,ChunkPos,CHUNK_SIZE,WORLD_HEIGHT},dimension::Dimension,world::World};

#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub enum SampleError { WrongDimension, UnsupportedScale, NonResident, UnknownBlock(BlockId), Bounds, OutsideRadius, Store(MapError) }
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub struct ColumnSample { pub base_color:u8, pub height:i32, pub fluid_depth:u32 }

/// Explicit subset. Unknown IDs must fail closed, never fall back to AIR
/// or a generic solid map color (including unknown fluid-containing states).
fn color(id:BlockId)->Result<u8,SampleError>{
    Ok(match id {
        block::AIR|block::GLASS=>0,block::GRASS=>1,block::SAND=>2,block::LEAVES=>7,
        block::DIRT=>10,block::STONE|block::COBBLESTONE|block::BEDROCK=>11,
        block::LOG=>13,block::OAK_LOG_X|block::OAK_LOG_Z=>34,
        id if block::is_water(id)=>12,
        _=>return Err(SampleError::UnknownBlock(id)),
    })
}
/// Equivalent heightmap semantics within the native world vertical range.
/// Do not use `World::surface_height`, which intentionally excludes liquids.
pub fn sample_column(world:&World,x:i32,z:i32)->Result<ColumnSample,SampleError>{
    if world.dimension!=Dimension::Overworld{return Err(SampleError::WrongDimension);}
    let chunk=world.chunk(ChunkPos::from_world(x,z)).ok_or(SampleError::NonResident)?;
    let lx=x.rem_euclid(CHUNK_SIZE);let lz=z.rem_euclid(CHUNK_SIZE);
    sample_resident_column(chunk,lx,lz)
}
fn sample_resident_column(chunk:&Chunk,lx:i32,lz:i32)->Result<ColumnSample,SampleError>{
    let get=|y|chunk.get(lx,y,lz);
    let top=(0..WORLD_HEIGHT).rev().find(|&y|get(y)!=block::AIR);
    // Java samples bedrock if first available height is at most min+1.
    // Unknown states encountered as the highest block remain refused.
    if let Some(y)=top{color(get(y))?;}
    let Some(mut y)=top.filter(|&y|y>0) else{
        return Ok(ColumnSample{base_color:11,height:top.map_or(0,|h|h+1),fluid_depth:0});
    };
    let mut id=get(y);let mut base_color=color(id)?;
    while base_color==0&&y>0{y-=1;id=get(y);base_color=color(id)?;}
    // Java counts the first non-fluid cell, and stops when the decremented
    // cursor reaches min. For uninterrupted water above a normal seabed,
    // this is exactly the number of water cells including the surface one.
    let mut depth=0;
    if y>0&&block::is_water(id){
        let mut cursor=y-1;
        loop{
            let below=get(cursor);color(below)?;
            cursor-=1;depth+=1;
            if cursor<=0||!block::is_water(below){break;}
        }
    }
    Ok(ColumnSample{base_color,height:y,fluid_depth:depth})
}
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct PixelSample {pub base_color:u8,pub average_height:f64,pub average_fluid_depth:u32}
/// One aligned f×f square, f=2^scale, guaranteed to fit a single
/// native chunk. All material states must be resolved; no partial pixel.
/// X is the outer loop and Z the inner loop. Equal final counts preserve
/// the first encountered color, not numeric/color order.
pub fn sample_square(world:&World,x:i32,z:i32,scale:u8)->Result<PixelSample,SampleError>{
    if world.dimension!=Dimension::Overworld{return Err(SampleError::WrongDimension);}
    if scale>4{return Err(SampleError::UnsupportedScale);}
    let f=1i32<<scale;
    if x.rem_euclid(f)!=0||z.rem_euclid(f)!=0||x.checked_add(f-1).is_none()||z.checked_add(f-1).is_none(){return Err(SampleError::Bounds);}
    let chunk=world.chunk(ChunkPos::from_world(x,z)).ok_or(SampleError::NonResident)?;
    let lx=x.rem_euclid(CHUNK_SIZE);let lz=z.rem_euclid(CHUNK_SIZE);
    let mut counts=[0u16;64];let mut first=[u16::MAX;64];let mut height=0i32;let mut depth=0u32;let mut order=0u16;
    for dx in 0..f {for dz in 0..f {
        let sample=sample_resident_column(chunk,lx+dx,lz+dz)?;
        let color=usize::from(sample.base_color);if counts[color]==0{first[color]=order;}counts[color]+=1;
        height+=sample.height;depth+=sample.fluid_depth;order+=1;
    }}
    let mut dominant=0usize;
    for i in 1..64{if counts[i]>counts[dominant]||(counts[i]==counts[dominant]&&first[i]<first[dominant]){dominant=i;}}
    let area=(f*f)as u32;
    // A power-of-two denominator makes this exactly equivalent to the
    // sum of each integral sample divided by the area in Java double.
    Ok(PixelSample{base_color:dominant as u8,average_height:f64::from(height)/f64::from(area),average_fluid_depth:depth/area})
}
/// One admitted pixel, not the Java stripe schedule. Both resident
/// squares must resolve before any change to the actual MapStore.
pub fn update_pixel(store:&mut MapStore,id:MapId,world:&World,x:i32,z:i32,player_x:f64,player_z:f64)->Result<bool,SampleError>{
    let state=store.get(id).ok_or(SampleError::Store(MapError::Missing))?;
    let spec=state.spec();
    if world.dimension!=Dimension::Overworld||spec.dimension!=world.dimension{return Err(SampleError::WrongDimension);}
    if state.locked(){return Err(SampleError::Store(MapError::Locked));}
    if !(0..128).contains(&x)||!(0..128).contains(&z){return Err(SampleError::Bounds);}
    let (cx,cz)=numeric::pixel_cursor(spec,player_x,player_z).ok_or(SampleError::Bounds)?;
    let radius=numeric::update_radius(spec.scale,false).ok_or(SampleError::UnsupportedScale)?;
    if !numeric::pixel_write_admitted(x,z,cx,cz,radius){return Err(SampleError::OutsideRadius);}
    let (wx,wz)=numeric::sample_origin(spec,x,z).ok_or(SampleError::Bounds)?;
    let (px,pz)=numeric::sample_origin(spec,x,z-1).ok_or(SampleError::Bounds)?;
    let current=sample_square(world,wx,wz,spec.scale)?;
    let previous=sample_square(world,px,pz,spec.scale)?;
    let shade:MapShade=if current.base_color==12{numeric::water_shade(current.average_fluid_depth,x,z)}else{numeric::terrain_shade(current.average_height,previous.average_height,spec.scale,x,z)}.ok_or(SampleError::Bounds)?;
    let packed=shade.pack(current.base_color).ok_or(SampleError::Bounds)?;
    store.update_color(id,world.dimension,x as usize,z as usize,packed).map_err(SampleError::Store)
}
#[cfg(test)]
mod tests{
    use super::*;use crate::{chunk::Chunk,cartography_core::{CartographySlots,MapStack,Material,MaterialStack,MapSpec}};use std::num::NonZeroU8;
    fn put(c:&mut Chunk,x:i32,y:i32,z:i32,id:BlockId){c.set(x,y,z,id);}
    fn fixture()->World{
        let mut w=World::new(7);let mut c=Chunk::new(ChunkPos::new(0,0));
        for x in 0..12{put(&mut c,x,100,0,block::STONE);put(&mut c,x,100,1,block::STONE);}
        put(&mut c,0,103,1,block::GRASS);put(&mut c,1,97,1,block::DIRT);put(&mut c,1,100,1,block::AIR);
        put(&mut c,2,100,1,block::SAND);for y in 101..=104{put(&mut c,2,y,1,block::WATER);}
        for y in 101..=110{put(&mut c,3,y,1,block::WATER);}put(&mut c,3,110,1,block::WATER_FALLING);
        put(&mut c,4,0,3,block::DIRT);put(&mut c,5,1,3,block::WATER);put(&mut c,5,2,3,block::WATER);
        put(&mut c,6,102,1,block::LOG);put(&mut c,7,102,1,block::OAK_LOG_X);put(&mut c,8,102,1,block::OAK_LOG_Z);put(&mut c,9,102,1,block::LEAVES);
        put(&mut c,10,105,1,block::DEEPSLATE);put(&mut c,11,105,1,block::WATER);put(&mut c,11,104,1,block::DEEPSLATE);
        put(&mut c,12,100,4,block::STONE);put(&mut c,12,104,4,block::GLASS);
        put(&mut c,13,0,4,block::SAND);put(&mut c,13,2,4,block::GLASS);put(&mut c,14,0,4,block::GLASS);
        put(&mut c,15,100,4,block::DEEPSLATE);put(&mut c,15,103,4,block::GLASS);
        w.insert_chunk(c);w
    }
    #[test]
    fn cartography_world_sample_native_columns(){
        let w=fixture();
        for (x,z,base,height,depth) in [(0,1,1,103,0),(1,1,10,97,0),(2,1,12,104,4),(3,1,12,110,10),(4,3,11,1,0),(5,3,12,2,1),(6,1,13,102,0),(7,1,34,102,0),(8,1,34,102,0),(9,1,7,102,0),(12,3,11,0,0),(12,4,11,100,0),(13,4,2,0,0),(14,4,11,1,0)]{
            assert_eq!(sample_column(&w,x,z),Ok(ColumnSample{base_color:base,height,fluid_depth:depth}));
        }
        assert_eq!(sample_column(&w,10,1),Err(SampleError::UnknownBlock(block::DEEPSLATE)));
        assert_eq!(sample_column(&w,11,1),Err(SampleError::UnknownBlock(block::DEEPSLATE)));
        assert_eq!(sample_column(&w,15,4),Err(SampleError::UnknownBlock(block::DEEPSLATE)));
        assert_eq!(sample_column(&w,-1,1),Err(SampleError::NonResident));
        assert_eq!(sample_column(&World::new_dimension(7,Dimension::Infernal),0,0),Err(SampleError::WrongDimension));
        assert_eq!(w.chunk_count(),1);
        println!("CARTOGRAPHY_WORLD_COLUMN_OK known=14 refusals=5 no_generation=1");
    }
    #[test]
    fn cartography_world_sample_persists_pixel_and_refuses_unknown(){
        let w=fixture();let mut store=MapStore::default();let id=store.create_empty_map_at(0,0,Dimension::Overworld).unwrap();
        // Map center 0. Native x/z at pixel (64+x,65); map parity is odd for x=0.
        for (x,packed) in [(0,6),(1,40),(2,49),(3,48)]{
            assert_eq!(update_pixel(&mut store,id,&w,64+x,65,0.,0.),Ok(true));
            assert_eq!(store.get(id).unwrap().color((64+x) as usize,65),Some(packed));
            assert_eq!(update_pixel(&mut store,id,&w,64+x,65,0.,0.),Ok(false));
        }
        let bytes=store.encode();
        assert_eq!(MapStore::decode(&bytes).unwrap().encode(),bytes);
        assert_eq!(update_pixel(&mut store,id,&w,74,65,0.,0.),Err(SampleError::UnknownBlock(block::DEEPSLATE)));
        assert_eq!(update_pixel(&mut store,id,&w,63,65,0.,0.),Err(SampleError::NonResident));
        assert_eq!(update_pixel(&mut store,id,&w,64,64,0.,0.),Err(SampleError::NonResident));
        assert_eq!(update_pixel(&mut store,id,&w,64,65,1_000_000.,0.),Err(SampleError::OutsideRadius));
        assert_eq!(update_pixel(&mut store,id,&w,-1,65,0.,0.),Err(SampleError::Bounds));
        assert_eq!(store.encode(),bytes);
        let zoom=store.create(MapSpec::from_position(0.,0.,Dimension::Overworld,1).unwrap()).unwrap();
        let nz=NonZeroU8::new(1).unwrap();let mut slots=CartographySlots{input:Some(MapStack{id,count:nz}),material:Some(MaterialStack{kind:Material::GlassPane,count:nz})};
        let preview=slots.preview(&store).unwrap();let mut out=None;slots.take(&mut store,preview,&mut out,NonZeroU8::new(64).unwrap()).unwrap();let locked=out.unwrap().id;
        let before=store.encode();
        assert_eq!(update_pixel(&mut store,zoom,&w,64,65,0.,0.),Err(SampleError::NonResident));
        assert_eq!(update_pixel(&mut store,locked,&w,64,65,0.,0.),Err(SampleError::Store(MapError::Locked)));
        assert_eq!(store.encode(),before);assert_eq!(w.chunk_count(),1);
        println!("CARTOGRAPHY_WORLD_PIXEL_OK real_world=1 exact_pixels=4 idempotent=4 refused=7 codec=1 no_generation=1");
    }
    #[test]
    fn cartography_world_aggregate_exact_order_height_and_depth(){
        for scale in 1..=4{let f=1i32<<scale;let mut w=World::new(71);let mut c=Chunk::new(ChunkPos::new(-1,-1));
            // First encountered SAND is a tie with GRASS despite
            // GRASS having the lower numeric ID.
            for dx in 0..f{for dz in 0..f{let x=16-f+dx;let z=16-f+dz;let is_sand=(dx==0&&dz==0)||(dx*f+dz>=f*f/2+1);let id=if is_sand{block::SAND}else{block::GRASS};put(&mut c,x,100+dx+dz,z,id);}}
            let test_x=-f;let test_z=-f;w.insert_chunk(c);
            let a=sample_square(&w,test_x,test_z,scale).unwrap();assert_eq!(a.base_color,2);assert_eq!(a.average_height,100.+f64::from(f-1));assert_eq!(a.average_fluid_depth,0);
            assert_eq!(sample_square(&w,test_x+1,test_z,scale),Err(SampleError::Bounds));assert_eq!(sample_square(&w,0,0,scale),Err(SampleError::NonResident));
        }
        let mut w=World::new(72);let mut c=Chunk::new(ChunkPos::new(0,0));
        // True X-major versus Z-major witness: first cell stone loses;
        // the first dominant color seen is SAND along Z, GRASS along X.
        let order=[block::STONE,block::SAND,block::GRASS,block::GRASS,block::GRASS,block::SAND,block::GRASS,block::SAND,block::SAND,block::GRASS,block::SAND,block::GRASS,block::SAND,block::GRASS,block::SAND,block::STONE];
        for dx in 0..4{for dz in 0..4{put(&mut c,8+dx,100,8+dz,order[(dx*4+dz)as usize]);}}
        // 2×2: water depths 1,2,4 and zero. Average depth truncates to1,
        // height averages exactly101.75. Three waters dominate dirt.
        for (x,z,d) in [(0,2,1),(0,3,2),(1,2,4),(1,3,0)]{put(&mut c,x,100,z,block::DIRT);for y in 101..=100+d{put(&mut c,x,y,z,block::WATER);}}
        // Previous row entirely stone, and an explicit ordering test where
        // NONE is encountered first but is a final tie with stone.
        for x in 0..2{for z in 0..2{put(&mut c,x,100,z,block::STONE);}}
        for (x,z) in [(2,0),(2,1)]{put(&mut c,x,2,z,block::GLASS);}
        for (x,z) in [(3,0),(3,1)]{put(&mut c,x,1,z,block::STONE);}
        // Unknown in final cell must refuse whole multi-column pixel.
        for x in 4..6{for z in 0..2{put(&mut c,x,100,z,block::STONE);}}
        put(&mut c,5,1,1,block::DEEPSLATE);put(&mut c,5,101,1,block::DEEPSLATE);
        w.insert_chunk(c);
        assert_eq!(sample_square(&w,8,8,2).unwrap().base_color,2);
        let a=sample_square(&w,0,2,1).unwrap();assert_eq!(a,PixelSample{base_color:12,average_height:101.75,average_fluid_depth:1});
        let b=sample_square(&w,2,0,1).unwrap();assert_eq!(b.base_color,0);assert_eq!(b.average_height,0.5);
        assert_eq!(sample_square(&w,4,0,1),Err(SampleError::UnknownBlock(block::DEEPSLATE)));
        let mut maps=MapStore::default();let id=maps.create(MapSpec::from_position(0.,0.,Dimension::Overworld,1).unwrap()).unwrap();
        assert_eq!(update_pixel(&mut maps,id,&w,32,33,0.,0.),Ok(true));assert_eq!(maps.get(id).unwrap().color(32,33),Some(50));
        let bytes=maps.encode();assert_eq!(MapStore::decode(&bytes).unwrap().encode(),bytes);assert_eq!(w.chunk_count(),1);
        println!("CARTOGRAPHY_WORLD_AGGREGATE_OK scales=4 ties=6 water_depth_trunc=1 none_dominant=1 unknown_refused=1 native_pixel=1");
    }

}
