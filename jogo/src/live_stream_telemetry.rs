//! QA-only read-only main-thread and worker timers. No scheduler changes.
use std::{cell::Cell,sync::{atomic::{AtomicBool,Ordering},Mutex},time::Instant};
pub const N:usize=12;
pub const LABELS:[&str;N]=["stream_plan","mesh_collect","insert_main","upload_main","snapshot_submit","fluid_relight","light_positions","arrival_light","surface_acquire","queue_submit_finish","present","script_edit"];
pub const PLAN:usize=0;pub const COLLECT:usize=1;pub const INSERT:usize=2;pub const UPLOAD:usize=3;pub const SNAPSHOT:usize=4;pub const FLUID:usize=5;pub const LIGHT:usize=6;pub const ARRIVAL:usize=7;pub const ACQUIRE:usize=8;pub const SUBMIT:usize=9;pub const PRESENT:usize=10;pub const EDIT:usize=11;
static ENABLED:AtomicBool=AtomicBool::new(false);
thread_local!{static FRAME:Cell<[f64;N]> = Cell::new([0.;N]);}
static GEN:Mutex<Vec<f64>> = Mutex::new(Vec::new());
static MESH:Mutex<Vec<f64>>=Mutex::new(Vec::new());
pub fn enabled()->bool{ENABLED.load(Ordering::Relaxed)}
pub fn set_enabled(on:bool){ENABLED.store(on,Ordering::Relaxed);}
pub fn begin(on:bool){FRAME.with(|f|f.set([0.;N]));set_enabled(on);}
pub fn take()->[f64;N]{FRAME.with(|f|f.get())}
pub struct Mark{kind:usize,start:Option<Instant>}
pub fn mark(kind:usize)->Mark{Mark{kind,start:enabled().then(Instant::now)}}
impl Drop for Mark{
    fn drop(&mut self){if let Some(t)=self.start{let d=t.elapsed().as_secs_f64()*1e6;
        FRAME.with(|f|{let mut a=f.get();a[self.kind]+=d;f.set(a);});}}
}
pub fn worker_start()->Option<Instant>{enabled().then(Instant::now)}
pub fn worker_finish(mesh:bool,start:Option<Instant>){
    if let Some(t)=start{let elapsed=t.elapsed().as_secs_f64()*1e6;
        let mut v=if mesh{MESH.lock().unwrap()}else{GEN.lock().unwrap()};
        if v.len()<100_000{v.push(elapsed);}
    }
}
pub fn worker_samples()->[Vec<f64>;2]{[std::mem::take(&mut *GEN.lock().unwrap()),std::mem::take(&mut *MESH.lock().unwrap())]}
