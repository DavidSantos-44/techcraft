
use super::{HudVertex,HUD_CAPACITY};
const VERTEX_BYTES:usize=std::mem::size_of::<HudVertex>();
const BLOCK_BYTES:usize=256*VERTEX_BYTES;
const MAX_RANGES:usize=4;
const BROAD_LIMIT:u8=3;
const COOLDOWN:u8=12;

pub(super) fn enabled()->bool{
    static FLAG:std::sync::OnceLock<bool>=std::sync::OnceLock::new();
    *FLAG.get_or_init(||std::env::var_os("TECHCRAFT_PERF_HUD_UPLOAD").as_deref()==Some(std::ffi::OsStr::new("1")))
}
fn hud_bytes(hud:&[HudVertex])->&[u8]{
    bytemuck::cast_slice(&hud[..hud.len().min(HUD_CAPACITY)])
}
#[derive(Debug,Clone,Copy,Default,PartialEq,Eq)]
pub(super) struct UploadStats{
    pub bytes:usize,
    pub calls:usize,
    pub full:bool,
    pub skipped:bool,
    pub cooldown:bool,
}
pub(super) fn full(queue:&wgpu::Queue,buffer:&wgpu::Buffer,hud:&[HudVertex])->UploadStats{
    let bytes=hud_bytes(hud);
    if bytes.is_empty(){return UploadStats::default();}
    queue.write_buffer(buffer,0,bytes);
    UploadStats{bytes:bytes.len(),calls:1,full:true,..Default::default()}
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
enum Plan{
    Skip,
    Full,
    Ranges{ranges:[(usize,usize);MAX_RANGES],len:usize,bytes:usize},
}
fn plan(old:&[u8],src:&[u8])->Plan{
    if src.is_empty(){return Plan::Skip;}
    if old.is_empty(){return Plan::Full;}
    // O prefixo completo é exatamente o que será desenhado, mesmo
    // quando o quadro atual encolhe. Cauda antiga nunca é desenhada.
    if old.get(..src.len())==Some(src){return Plan::Skip;}
    let mut ranges=[(0,0);MAX_RANGES];
    let mut len=0;
    let mut bytes=0;
    for start in (0..src.len()).step_by(BLOCK_BYTES){
        let end=(start+BLOCK_BYTES).min(src.len());
        if old.get(start..end)==Some(&src[start..end]){continue;}
        bytes+=end-start;
        // Não trocar um upload grande por muitos pequenos nem gastar
        // tempo preservando poucos bytes. Fallback sem perda de dados.
        if bytes>=src.len()-src.len()/4{return Plan::Full;}
        if len>0&&ranges[len-1].1==start{ranges[len-1].1=end;}
        else{
            if len==MAX_RANGES{return Plan::Full;}
            ranges[len]=(start,end);len+=1;
        }
    }
    if len==0{Plan::Skip}else{Plan::Ranges{ranges,len,bytes}}
}
/// Estado vinculado exclusivamente ao buffer do Gfx. Pausa a detecção
/// quando quadros dinâmicos repetidamente exigem envio completo; voltar
/// a ligar é sempre com upload full, nunca assumindo bytes não escritos.
#[derive(Default)]
pub(super) struct State{
    snapshot:Vec<u8>,
    broad:u8,
    cooldown:u8,
}
impl State{
    pub fn invalidate(&mut self){
        self.snapshot=Vec::new();self.broad=0;self.cooldown=0;
    }
    pub fn upload(&mut self,queue:&wgpu::Queue,buffer:&wgpu::Buffer,hud:&[HudVertex])->UploadStats{
        self.write(hud_bytes(hud),|offset,bytes|queue.write_buffer(buffer,offset as u64,bytes))
    }
    fn write(&mut self,src:&[u8],mut upload:impl FnMut(usize,&[u8]))->UploadStats{
        if src.is_empty(){self.invalidate();return UploadStats::default();}
        debug_assert_eq!(src.len()%VERTEX_BYTES,0);
        if self.cooldown>0{
            self.cooldown-=1;
            upload(0,src);
            return UploadStats{bytes:src.len(),calls:1,full:true,cooldown:true,..Default::default()};
        }
        let cold=self.snapshot.is_empty();
        match plan(&self.snapshot,src){
            Plan::Skip=>{
                self.snapshot.truncate(src.len());self.broad=0;
                UploadStats{skipped:true,..Default::default()}
            }
            Plan::Full=>{
                upload(0,src);
                self.broad=if cold{0}else{self.broad.saturating_add(1)};
                self.snapshot.clear();
                if self.broad>=BROAD_LIMIT{
                    self.cooldown=COOLDOWN;self.broad=0;
                }else{
                    self.snapshot.reserve_exact(src.len());
                    self.snapshot.extend_from_slice(src);
                }
                UploadStats{bytes:src.len(),calls:1,full:true,..Default::default()}
            }
            Plan::Ranges{ranges,len,bytes}=>{
                self.broad=0;
                if self.snapshot.capacity()<src.len(){self.snapshot.reserve_exact(src.len()-self.snapshot.len());}
                self.snapshot.resize(src.len(),0);
                for &(start,end) in &ranges[..len]{
                    upload(start,&src[start..end]);
                    self.snapshot[start..end].copy_from_slice(&src[start..end]);
                }
                UploadStats{bytes,calls:len,..Default::default()}
            }
        }
    }
}

#[cfg(test)]
mod tests;
