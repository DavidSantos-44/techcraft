
use super::{BufferPair,WorldDrawLists,ChunkPos,SectionPos,Vec3};
use std::{collections::HashSet,rc::Rc,sync::OnceLock};

pub(super) fn enabled()->bool{
    static FLAG:OnceLock<bool>=OnceLock::new();
    *FLAG.get_or_init(||std::env::var_os("TECHCRAFT_PERF_DRAW_BUNDLE").as_deref()==Some(std::ffi::OsStr::new("1")))
}
/// Exatamente a câmera que serviu ao frustum e à distância, e o mesmo
/// conjunto Rc (mantê-lo vivo impede reaproveitamento de endereço).
pub(super) struct Key{
    mvp:[[u32;4];4],camera:[u32;3],version:u64,
    visible:Option<Rc<HashSet<SectionPos>>>,
}
impl Key{
    pub fn new(mvp:[[f32;4];4],camera:Vec3,version:u64,visible:Option<&Rc<HashSet<SectionPos>>>) -> Self {
        Self{mvp:mvp.map(|row|row.map(f32::to_bits)),
            camera:[camera.x.to_bits(),camera.y.to_bits(),camera.z.to_bits()],version,visible:visible.cloned()}
    }
    fn matches(&self,other:&Self)->bool{
        self.mvp==other.mvp&&self.camera==other.camera&&self.version==other.version
            &&match (&self.visible,&other.visible){
                (None,None)=>true,(Some(a),Some(b))=>Rc::ptr_eq(a,b),_=>false,
            }
    }
}
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub(super) enum Decision{Direct,Build,Hit}
pub(super) struct Bundles{
    pub opaque:wgpu::RenderBundle,
    pub transparent:wgpu::RenderBundle,
    pub sections:usize,
    pub opaque_quads:usize,
    pub transparent_quads:usize,
    pub chunks:usize,
}
#[derive(Default)]
pub(super) struct State{
    key:Option<Key>,
    repeats:u8,
    small:bool,
    cached:Option<Bundles>,
}
impl State{
    pub fn invalidate(&mut self){self.key=None;self.repeats=0;self.small=false;self.cached=None;}
    pub fn observe(&mut self,key:Key)->Decision{
        if self.key.as_ref().is_some_and(|old|old.matches(&key)){
            if self.cached.is_some(){return Decision::Hit;}
            if self.small{return Decision::Direct;}
            self.repeats=self.repeats.saturating_add(1);
            if self.repeats>=3{return Decision::Build;}
        }else{
            self.invalidate();
            self.key=Some(key);self.repeats=1;
        }
        Decision::Direct
    }
    pub fn install(&mut self,bundles:Bundles){self.cached=Some(bundles);}
    pub fn avoid_small(&mut self){self.small=true;}
    pub fn bundles(&self)->Option<&Bundles>{self.cached.as_ref()}
}
fn one_bundle<'a>(
    device:&wgpu::Device,format:wgpu::TextureFormat,pipeline:&'a wgpu::RenderPipeline,
    bind:&'a wgpu::BindGroup,buffers:impl Iterator<Item=&'a BufferPair>,
)->wgpu::RenderBundle{
    let mut enc=device.create_render_bundle_encoder(&wgpu::RenderBundleEncoderDescriptor{
        label:Some("world stable draw bundle"),color_formats:&[Some(format)],
        depth_stencil:Some(wgpu::RenderBundleDepthStencil{format:wgpu::TextureFormat::Depth32Float,
            depth_read_only:false,stencil_read_only:true}),sample_count:1,multiview:None,
    });
    enc.set_pipeline(pipeline);enc.set_bind_group(0,bind,&[]);
    for (vb,ib,count) in buffers{
        enc.set_vertex_buffer(0,vb.slice(..));
        enc.set_index_buffer(ib.slice(..),wgpu::IndexFormat::Uint32);
        enc.draw_indexed(0..*count,0,0..1);
    }
    enc.finish(&wgpu::RenderBundleDescriptor{label:Some("world stable commands")})
}
/// Recebe as MESMAS listas já ordenadas do caminho direto. Não muda
/// sorting, empate, visibilidade, frustum, shader, bloco ou capacidade.
pub(super) fn build(
    device:&wgpu::Device,format:wgpu::TextureFormat,
    opaque_pipeline:&wgpu::RenderPipeline,transparent_pipeline:&wgpu::RenderPipeline,
    bind:&wgpu::BindGroup,
    opaque:&[(f32,ChunkPos,&BufferPair)],transparent:&[(f32,&BufferPair)],
)->Bundles{
    let chunks:HashSet<_>=opaque.iter().map(|(_,pos,_)|*pos).collect();
    Bundles{
        opaque:one_bundle(device,format,opaque_pipeline,bind,opaque.iter().map(|r|r.2)),
        transparent:one_bundle(device,format,transparent_pipeline,bind,transparent.iter().map(|r|r.1)),
        sections:opaque.len(),
        opaque_quads:opaque.iter().map(|r|(r.2.2/6) as usize).sum(),
        transparent_quads:transparent.iter().map(|r|(r.1.2/6) as usize).sum(),
        chunks:chunks.len(),
    }
}
// WGPU limpa TODO estado depois do execute_bundles. Restabelecer
// pipeline/bind do mundo antes de entidades, como no caminho antigo.
pub(super) fn execute_opaque(pass:&mut wgpu::RenderPass<'_>,bundle:&Bundles,
    pipeline:&wgpu::RenderPipeline,bind:&wgpu::BindGroup){
    pass.execute_bundles([&bundle.opaque]);
    pass.set_pipeline(pipeline);pass.set_bind_group(0,bind,&[]);
}
pub(super) fn execute_transparent(pass:&mut wgpu::RenderPass<'_>,bundle:&Bundles){
    pass.execute_bundles([&bundle.transparent]);
}
#[cfg(test)]
mod tests;
