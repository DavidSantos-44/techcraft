
use std::sync::{OnceLock,atomic::{AtomicU64,Ordering}};
pub(crate) const MAX_SPANS:usize=64;
pub(crate) fn enabled()->bool{
    static FLAG:OnceLock<bool>=OnceLock::new();
    *FLAG.get_or_init(||std::env::var_os("TECHCRAFT_PERF_HUD_IDS").as_deref()==Some(std::ffi::OsStr::new("1")))
}
// Nunca reciclar um ID, mesmo ao fechar/trocar mundo. Saturação
// deixa de anotar revisões em vez de aceitar uma igualdade incerta.
pub(super) fn fresh()->u64{
    static NEXT:AtomicU64=AtomicU64::new(1);
    NEXT.fetch_update(Ordering::Relaxed,Ordering::Relaxed,|v|v.checked_add(1)).unwrap_or(0)
}
#[derive(Clone,Copy,Default,Debug,PartialEq,Eq)]
pub(crate) struct Span{
    pub start:usize,pub end:usize,pub revision:u64,
}
#[derive(Clone)]
pub(crate) struct Map{
    spans:[Span;MAX_SPANS],
    len:usize,pub valid:bool,
}
impl Default for Map {
    fn default()->Self{Self{spans:[Span::default();MAX_SPANS],len:0,valid:true}}
}
impl Map{
    pub(crate) fn clear(&mut self){self.len=0;self.valid=true;}
    pub(crate) fn spans(&self)->&[Span]{&self.spans[..self.len]}
    pub(crate) fn record(&mut self,start:usize,len:usize,id:u64){
        if !self.valid||id==0||len==0{return;}
        let Some(end)=start.checked_add(len)else{self.valid=false;return;};
        if self.len==MAX_SPANS||self.spans().last().is_some_and(|s|s.end>start){
            self.valid=false;return;
        }
        self.spans[self.len]=Span{start,end,revision:id};self.len+=1;
    }
}
