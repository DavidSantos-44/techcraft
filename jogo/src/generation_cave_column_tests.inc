
#[cfg(all(test,feature="qa-cave-column-cache"))]
mod cave_cache_exact {
    use super::*;
    use crate::block::AIR;
    use crate::meshing::{mesh_snapshot_sections,ChunkSnapshot,Mesh,Vertex};
    fn bits(v:&Vertex)->Vec<u32>{
        v.position.iter().chain(&v.normal).chain(&v.color).chain(&v.uv).chain(&v.light)
            .map(|x|x.to_bits()).chain([v.tile]).collect()
    }
    fn exact_mesh(a:&[Mesh],b:&[Mesh])->usize{
        assert_eq!(a.len(),b.len());let mut count=0;
        for (a,b) in a.iter().zip(b){
            assert_eq!(a.indices,b.indices);assert_eq!(a.transparent_indices,b.transparent_indices);
            for (a,b) in [(&a.vertices,&b.vertices),(&a.transparent_vertices,&b.transparent_vertices)]{
                assert_eq!(a.len(),b.len());count+=a.len();
                for (a,b) in a.iter().zip(b){assert_eq!(bits(a),bits(b));}
            }
        }count
    }
    #[test]
    fn cave_column_cache_bits(){
        let mut samples=0;
        for (seed,origin) in [(0,(0,0)),(7,(-320,-400)),(u64::MAX,(33520,-32272))]{
            let fields=CaveFields::new(seed,origin);
            for lx in 0..16{for lz in 0..16{
                let mut column=CaveColumn::new::<true>(&fields,lx,lz);
                // Test all y, including revisiting previously evicted bands.
                for y in (0..WORLD_HEIGHT).chain((0..WORLD_HEIGHT).rev()){for field in 0..7{
                    assert_eq!(column.at::<true>(field,y).to_bits(),column.fields[field].at(lx,y,lz).to_bits());
                    samples+=1;
                }}
            }}
        }
        println!("CAVE_CACHE_FIELD_BITS_OK samples={samples}");
    }
    #[test]
    fn cave_column_cache_chunks(){
        let mut vertices=0;let mut voxels=0;let mut wet=0;let mut sources=0;let mut aquifer_border=0;
        let registry=BlockRegistry::new();
        for (seed,points) in [
            (7,[(-20,-25),(-15,-25),(-10,-25),(-20,-30),(-20,-35),(-15,-35),(-10,-35),(-15,-40)]),
            (7,[(-5,0),(-5,5),(-10,10),(-5,10),(0,10),(10,-15),(15,-15),(15,-10)]),
            (0,[(-28,-17),(-27,-17),(-28,-18),(-27,-18),(0,0),(1,0),(0,1),(1,1)]),
            (123456789,[(0,0),(1,0),(-1,0),(0,-1),(0,1),(2,2),(-2,-2),(200,-200)])
        ]{
            for (x,z) in points{
                let p=ChunkPos::new(x,z);let a=generate_chunk_cave_cache(seed,p,false);let b=generate_chunk_cave_cache(seed,p,true);
                let actual=generate_chunk(seed,p);
                assert_eq!(a.section_summaries(),b.section_summaries());assert_eq!(a.section_summaries(),actual.section_summaries());
                assert_eq!((a.dirty,a.edited),(b.dirty,b.edited));
                for y in 0..WORLD_HEIGHT{for z in 0..16{for x in 0..16{
                    let block=a.get(x,y,z);assert_eq!(block,b.get(x,y,z));assert_eq!(a.light(x,y,z),b.light(x,y,z));
                    assert_eq!(a.river_surface_current(x,y,z),b.river_surface_current(x,y,z));
                    assert_eq!(a.generated_aquifer_border(x,y,z),b.generated_aquifer_border(x,y,z));
                    assert_eq!(block,actual.get(x,y,z));assert_eq!(a.light(x,y,z),actual.light(x,y,z));
                    assert_eq!(a.river_surface_current(x,y,z),actual.river_surface_current(x,y,z));
                    assert_eq!(a.generated_aquifer_border(x,y,z),actual.generated_aquifer_border(x,y,z));
                    wet+=usize::from(crate::block::is_water(block));sources+=usize::from(a.river_surface_current(x,y,z)>0);
                    aquifer_border+=usize::from(a.generated_aquifer_border(x,y,z));voxels+=1;
                }}}
                let sa=ChunkSnapshot::capture_tinted(&a,|_|AIR,|_|(15,0),Some(seed));
                let sb=ChunkSnapshot::capture_tinted(&b,|_|AIR,|_|(15,0),Some(seed));
                vertices+=exact_mesh(&mesh_snapshot_sections(&sa,&registry),&mesh_snapshot_sections(&sb,&registry));
            }
        }
        assert!(wet>0&&sources>0&&aquifer_border>0);
        println!("CAVE_CACHE_CHUNKS_EXACT_OK chunks=32 voxels={voxels} wet={wet} current={sources} aquifer_border={aquifer_border} vertices={vertices}");
    }
}
