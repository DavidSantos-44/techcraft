//! Detached map-space raster geometry and dirty texture upload contract.
//! No held-arm pose, camera transform, decorations, or GPU render hook.
//! Java 1.21.1 documented map raster width 128; this neutral mesh uses
//! map pixel coordinates, independent of the unresolved hand transforms.
use crate::{cartography_core::{MapStore,MapId,SIDE,PIXELS},
    cartography_raster_rgba::{self as rgba,RgbaError,RGBA_BYTES},
    cartography_local_catalog_qa::Catalog,texpack::Image};
pub const ROW_BYTES:usize=SIDE*4;
#[derive(Clone,Copy,Debug,PartialEq)]
struct Vertex{xy:[f32;2],uv:[f32;2]}
const VERTICES:[Vertex;4]=[
    Vertex{xy:[0.,0.],uv:[0.,0.]},
    Vertex{xy:[SIDE as f32,0.],uv:[1.,0.]},
    Vertex{xy:[SIDE as f32,SIDE as f32],uv:[1.,1.]},
    Vertex{xy:[0.,SIDE as f32],uv:[0.,1.]},
];
const INDICES:[u16;6]=[0,1,2,0,2,3];
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
enum BackgroundChoice{Plain,Checker}
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
struct DirtyRows{first:usize,end:usize}
impl DirtyRows{
    const FULL:Self=Self{first:0,end:SIDE};
    fn bytes(self)->std::ops::Range<usize>{self.first*ROW_BYTES..self.end*ROW_BYTES}
}
struct Upload<'a>{origin_y:usize,rows:usize,bytes_per_row:usize,bytes:&'a [u8]}
/// One bounded surface, reusable across maps and local world reopen.
/// The packed color witness, not numeric ID or revision alone, prevents
/// stale pixels when distinct worlds reuse a map identity/revision.
struct Cache{id:Option<MapId>,packed:Box<[u8]>,rgba:Box<[u8]>}
impl Default for Cache{
    fn default()->Self{Self{id:None,packed:vec![0;PIXELS].into_boxed_slice(),rgba:vec![0;RGBA_BYTES].into_boxed_slice()}}
}
struct Surface<'a>{
    vertices:&'static [Vertex;4],indices:&'static [u16;6],
    background:&'a Image,rgba:&'a [u8],upload:Option<Upload<'a>>,
}
impl Cache{
    /// Explicit device loss/root switch must force a complete new upload.
    fn invalidate(&mut self){self.id=None;}
    /// Packed changes are preflighted before altering either buffer. A
    /// changed map ID or explicit invalidation performs full conversion;
    /// same-map changes convert only altered pixels and send one row span.
    fn raster(&mut self,store:&MapStore,id:MapId)->Result<Option<DirtyRows>,RgbaError>{
        let state=store.get(id).ok_or(RgbaError::MissingMap)?;
        let colors=state.colors();
        if self.id!=Some(id){
            rgba::convert_state(state,&mut self.rgba)?;
            self.packed.copy_from_slice(colors);
            self.id=Some(id);
            return Ok(Some(DirtyRows::FULL));
        }
        if self.packed.as_ref()==colors{return Ok(None);}
        let mut dirty:Option<DirtyRows>=None;
        let mut changed_codes=[false;256];
        for (i,(&before,&after)) in self.packed.iter().zip(colors).enumerate(){
            if before==after{continue;}
            changed_codes[after as usize]=true;
            let y=i/SIDE;
            match &mut dirty{Some(r)=>r.end=y+1,None=>dirty=Some(DirtyRows{first:y,end:y+1})}
        }
        if dirty.is_none(){return Ok(None);}
        let mut table=[[0u8;4];256];
        for (code,needed) in changed_codes.into_iter().enumerate(){
            if needed{table[code]=rgba::packed_abgr(code as u8)?.to_le_bytes();}
        }
        for (i,(&before,&after)) in self.packed.iter().zip(colors).enumerate(){
            if before!=after{self.rgba[i*4..i*4+4].copy_from_slice(&table[after as usize]);}
        }
        self.packed.copy_from_slice(colors);
        Ok(dirty)
    }
    /// Local PNGs keep original dimensions and bytes. No background
    /// raster baking/resampling or guessed placement around the map.
    /// Choice is explicit caller input; Java selection rule not claimed.
    fn prepare<'a>(&'a mut self,catalog:&'a Catalog,store:&MapStore,id:MapId,choice:BackgroundChoice)->Result<Surface<'a>,RgbaError>{
        let dirty=self.raster(store,id)?;
        let(plain,checker)=catalog.backgrounds();
        let background=match choice{BackgroundChoice::Plain=>plain,BackgroundChoice::Checker=>checker};
        let upload=dirty.map(|r|Upload{origin_y:r.first,rows:r.end-r.first,bytes_per_row:ROW_BYTES,bytes:&self.rgba[r.bytes()]});
        Ok(Surface{vertices:&VERTICES,indices:&INDICES,background,rgba:&self.rgba,upload})
    }
}
#[test]
fn cartography_raster_surface_local_background_mesh_and_dirty_upload(){
    use crate::dimension::Dimension;
    let dir=std::env::temp_dir().join(format!("tc-map-raster-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&dir).unwrap();struct Clean(std::path::PathBuf);impl Drop for Clean{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}let _guard=Clean(dir.clone());
    let jar=dir.join("synthetic-map.jar");let source=crate::cartography_local_catalog_qa::synthetic_archive();std::fs::write(&jar,&source).unwrap();
    let catalog=crate::vanilla_data::cartography_catalog_from_local(&jar).unwrap();
    let(plain,checker)=catalog.backgrounds();
    let catalog_copy=(plain.clone(),checker.clone());
    assert_ne!(plain.rgba,checker.rgba);
    let mut maps=MapStore::default();let id=maps.create_empty_map_at(0,0,Dimension::Overworld).unwrap();
    let mut cache=Cache::default();let mut simulated_gpu=vec![99;RGBA_BYTES];let mut total=0usize;
    fn apply(s:&Surface<'_>,gpu:&mut [u8])->usize{
        if let Some(p)=&s.upload{
            assert_eq!(p.bytes_per_row,512);assert_eq!(p.bytes_per_row%256,0);
            assert_eq!(p.bytes.len(),p.rows*p.bytes_per_row);assert!(p.origin_y+p.rows<=SIDE);
            gpu[p.origin_y*ROW_BYTES..(p.origin_y+p.rows)*ROW_BYTES].copy_from_slice(p.bytes);
            p.bytes.len()
        }else{0}
    }
    let s=cache.prepare(&catalog,&maps,id,BackgroundChoice::Plain).unwrap();
    assert_eq!(s.indices,&[0,1,2,0,2,3]);assert_eq!(s.vertices[0].xy,[0.,0.]);assert_eq!(s.vertices[2].xy,[128.,128.]);
    // Top-left texture coordinate, all 4 corners, winding and no UV outside.
    for (v,uv) in s.vertices.iter().zip([[0.,0.],[1.,0.],[1.,1.],[0.,1.]]){assert_eq!(v.uv,uv);}
    for tri in s.indices.chunks_exact(3){let[a,b,c]=[s.vertices[tri[0]as usize].xy,s.vertices[tri[1]as usize].xy,s.vertices[tri[2]as usize].xy];assert_eq!((b[0]-a[0])*(c[1]-a[1])-(b[1]-a[1])*(c[0]-a[0]),16384.);}
    assert!(std::ptr::eq(s.background,plain));assert_eq!(s.rgba,&vec![0;RGBA_BYTES]);total+=apply(&s,&mut simulated_gpu);assert_eq!(simulated_gpu,s.rgba);
    let s=cache.prepare(&catalog,&maps,id,BackgroundChoice::Checker).unwrap();assert!(std::ptr::eq(s.background,checker));assert_eq!(apply(&s,&mut simulated_gpu),0);
    maps.update_color(id,Dimension::Overworld,127,19,6).unwrap();
    let s=cache.prepare(&catalog,&maps,id,BackgroundChoice::Plain).unwrap();assert_eq!(s.upload.as_ref().unwrap().origin_y,19);assert_eq!(s.upload.as_ref().unwrap().rows,1);total+=apply(&s,&mut simulated_gpu);
    assert_eq!(simulated_gpu,s.rgba);assert_eq!(&s.rgba[(19*SIDE+127)*4..(19*SIDE+128)*4],&[127,178,56,255]);
    maps.update_color(id,Dimension::Overworld,0,20,50).unwrap();maps.update_color(id,Dimension::Overworld,127,22,10).unwrap();
    let s=cache.prepare(&catalog,&maps,id,BackgroundChoice::Plain).unwrap();assert_eq!(s.upload.as_ref().unwrap().origin_y,20);assert_eq!(s.upload.as_ref().unwrap().rows,3);total+=apply(&s,&mut simulated_gpu);assert_eq!(simulated_gpu,s.rgba);
    let mut exact=vec![0;RGBA_BYTES];rgba::convert_map(&maps,id,&mut exact).unwrap();assert_eq!(simulated_gpu,exact);
    // Unknown code while another changed known pixel exists must refuse
    // atomically and not expose a draw surface. Restoring input works.
    let before=(cache.id,cache.packed.clone(),cache.rgba.clone());
    maps.update_color(id,Dimension::Overworld,0,0,10).unwrap();maps.update_color(id,Dimension::Overworld,0,5,14).unwrap();
    assert!(matches!(cache.prepare(&catalog,&maps,id,BackgroundChoice::Plain),Err(RgbaError::UnknownColor(3))));
    assert_eq!((cache.id,cache.packed.clone(),cache.rgba.clone()),before);
    maps.update_color(id,Dimension::Overworld,0,5,0).unwrap();maps.update_color(id,Dimension::Overworld,0,0,0).unwrap();
    assert!(cache.prepare(&catalog,&maps,id,BackgroundChoice::Plain).unwrap().upload.is_none());
    // Same ID from another world with fresh contents must not hit stale cache.
    let mut foreign=MapStore::default();let foreign_id=foreign.create_empty_map_at(0,0,Dimension::Overworld).unwrap();assert_eq!(id,foreign_id);
    let s=cache.prepare(&catalog,&foreign,foreign_id,BackgroundChoice::Plain).unwrap();assert!(s.upload.is_some());apply(&s,&mut simulated_gpu);assert!(simulated_gpu.iter().all(|&v|v==0));
    assert!(matches!(cache.prepare(&catalog,&MapStore::default(),id,BackgroundChoice::Plain),Err(RgbaError::MissingMap)));
    cache.invalidate();let s=cache.prepare(&catalog,&foreign,foreign_id,BackgroundChoice::Plain).unwrap();assert_eq!(s.upload.as_ref().unwrap().bytes.len(),RGBA_BYTES);
    let second=foreign.create_empty_map_at(0,0,Dimension::Overworld).unwrap();let s=cache.prepare(&catalog,&foreign,second,BackgroundChoice::Plain).unwrap();assert_eq!(s.upload.as_ref().unwrap().bytes.len(),RGBA_BYTES);
    assert_eq!(total,RGBA_BYTES+4*ROW_BYTES);
    assert_eq!((plain.clone(),checker.clone()),catalog_copy);assert_eq!(std::fs::read(&jar).unwrap(),source);
    println!("CARTOGRAPHY_RASTER_SURFACE_OK pixels=16384 mesh_vertices=4 triangles=2 orientation=1 background_local=2 unchanged_upload=0 single_row_bytes=512 span3_bytes=1536 full_bytes=65536 atomic_unknown=1 same_id_world_change=1 invalidation_full=1 map_switch_full=1 missing_refused=1 source_unchanged=1 hand_transform=0 gpu=0 renderer=0");
}
