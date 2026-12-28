//! QA-only read-only main-thread and worker timers. No scheduler changes.
use std::{cell::{Cell,RefCell},collections::{HashMap,HashSet},sync::{atomic::{AtomicBool,Ordering},Mutex},time::Instant};
pub const N:usize=45;
pub const U:usize=20;
pub const UL:[&str;U]=["pre_input","player_physics","weather_spawn","village_scan","native_farm_pre_ai","mob_ai","mob_outcome","boss_projectiles","environment_survival","interaction_stations","tech_redstone","falling_fluid","random_tick_group","native_clock_eco","audio_portal","ambient_scan","eco_poll","random_tick_kernel","eyeblossom_scan","turtle_egg_scan"];
pub const C:usize=13;
pub const CL:[&str;C]=["completed_update","farm20_ticks","native_clock_ticks","pressure_plate_ticks","random_tick_batches","village_batches","ambient_batches","eco_poll_batches","light_calls","light_requested","light_unique_set","arrival_light_unique","arrival_repeated_members"];
pub const LABELS:[&str;N]=["stream_plan","mesh_collect","insert_main","upload_main","snapshot_submit","fluid_relight","light_positions","arrival_light","surface_acquire","queue_submit_finish","present","script_edit","queue_new","queue_duplicate","queue_inactive","relight_phase1","relight_phase2","p1_reset","p1_sky_seed","p1_emissive_seed","p1_border_seed","p1_sky_bfs","p1_block_bfs","p2_reset","p2_sky_seed","p2_emissive_seed","p2_border_seed","p2_sky_bfs","p2_block_bfs","other_reset","other_sky_seed","other_emissive_seed","other_border_seed","other_sky_bfs","other_block_bfs","arrival_draft_reset","arrival_draft_sky_seed","arrival_draft_emissive_seed","arrival_draft_border_seed","arrival_draft_sky_bfs","arrival_draft_block_bfs","p1_face_capture","arrival_pair_scan","arrival_draft_loop","arrival_pair_setup"];
pub const PLAN:usize=0;pub const COLLECT:usize=1;pub const INSERT:usize=2;pub const UPLOAD:usize=3;pub const SNAPSHOT:usize=4;pub const FLUID:usize=5;pub const LIGHT:usize=6;pub const ARRIVAL:usize=7;pub const ACQUIRE:usize=8;pub const SUBMIT:usize=9;pub const PRESENT:usize=10;pub const EDIT:usize=11;
static ENABLED:AtomicBool=AtomicBool::new(false);
static ACTIVE:AtomicBool=AtomicBool::new(false);
thread_local!{
    static FRAME:Cell<[f64;N]> = Cell::new([0.;N]);
    static UPDATES:Cell<[f64;U]> = Cell::new([0.;U]);
    static COUNTS:Cell<[u64;C]> = Cell::new([0;C]);
    static ARRIVAL_SCOPE:Cell<bool> = Cell::new(false);
    static ARRIVAL_SET:RefCell<HashSet<crate::chunk::ChunkPos>> = RefCell::new(HashSet::new());
    static RELIGHT_SCOPE:Cell<usize> = Cell::new(0);
    static RELIGHT_VOLUME:Cell<[[u64;14];4]> = Cell::new([[0;14];4]);
    static ARRIVAL_VOLUME:Cell<[u64;6]> = Cell::new([0;6]);
    static LEDGER:RefCell<Ledger> = RefCell::new(Ledger::default());
}
static GEN:Mutex<Vec<f64>> = Mutex::new(Vec::new());
static MESH:Mutex<Vec<f64>> = Mutex::new(Vec::new());
pub fn enabled()->bool{ENABLED.load(Ordering::Relaxed)}
pub fn set_enabled(on:bool){ENABLED.store(on,Ordering::Relaxed);}
pub fn begin(on:bool){ACTIVE.store(true,Ordering::Relaxed);FRAME.with(|f|f.set([0.;N]));UPDATES.with(|f|f.set([0.;U]));COUNTS.with(|f|f.set([0;C]));ARRIVAL_SET.with(|s|s.borrow_mut().clear());set_enabled(on);}
pub fn take()->[f64;N]{FRAME.with(|f|f.get())}
pub struct Mark{kind:usize,start:Option<Instant>}
impl Mark{pub fn classify(&mut self,kind:usize){self.kind=kind;}}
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

pub fn active()->bool{ACTIVE.load(Ordering::Relaxed)}
pub fn counts()->[u64;C]{COUNTS.with(|f|f.get())}
pub fn count(i:usize,n:u64){if active(){COUNTS.with(|f|{let mut a=f.get();a[i]+=n;f.set(a);});}}
pub fn updates()->[f64;U]{UPDATES.with(|f|f.get())}
pub struct UpdateTimer{kind:usize,start:Option<Instant>}
pub fn update_timer()->UpdateTimer{UpdateTimer{kind:0,start:enabled().then(Instant::now)}}
impl UpdateTimer{
    pub fn switch(&mut self,next:usize){if let Some(t)=self.start{let now=Instant::now();let us=now.duration_since(t).as_secs_f64()*1e6;UPDATES.with(|f|{let mut a=f.get();a[self.kind]+=us;f.set(a);});self.start=Some(now);}self.kind=next;}
}
impl Drop for UpdateTimer{fn drop(&mut self){if let Some(t)=self.start{let us=t.elapsed().as_secs_f64()*1e6;UPDATES.with(|f|{let mut a=f.get();a[self.kind]+=us;f.set(a);});}}}
pub struct Nested{kind:usize,start:Option<Instant>}
pub fn nested(kind:usize)->Nested{Nested{kind,start:enabled().then(Instant::now)}}
impl Drop for Nested{fn drop(&mut self){if let Some(t)=self.start{let us=t.elapsed().as_secs_f64()*1e6;UPDATES.with(|f|{let mut a=f.get();a[self.kind]+=us;f.set(a);});}}}
pub struct ArrivalGuard{old:bool}
pub fn arrival()->ArrivalGuard{let old=ARRIVAL_SCOPE.with(|a|a.replace(true));ArrivalGuard{old}}
impl Drop for ArrivalGuard{fn drop(&mut self){ARRIVAL_SCOPE.with(|a|a.set(self.old));}}
pub fn light_set(raw:usize,set:&[crate::chunk::ChunkPos]){
    if !active(){return;}
    count(8,1);count(9,raw as u64);count(10,set.len()as u64);
    if ARRIVAL_SCOPE.with(|a|a.get()){
        count(11,set.len()as u64);
        let repeats=ARRIVAL_SET.with(|a|{let mut seen=a.borrow_mut();set.iter().filter(|&&p|!seen.insert(p)).count()});count(12,repeats as u64);
        LEDGER.with(|l|{let mut l=l.borrow_mut();l.arrival_sets+=1;l.arrival_members+=set.len()as u64;l.arrival_repeated+=repeats as u64;l.arrival_hist[set.len().min(8)]+=1;let overlap=set.iter().filter(|p|l.last_arrival_set.contains(*p)).count();l.arrival_overlap_previous+=overlap as u64;l.last_arrival_set.clear();l.last_arrival_set.extend(set.iter().copied());l.arrival_seen.extend(set.iter().copied());});
    }
}
type Key=(u64,u64,crate::chunk::ChunkPos);
static COST_WORKER:Mutex<Vec<(Key,f64)>>=Mutex::new(Vec::new());
pub fn mesh_cost_start()->Option<Instant>{active().then(Instant::now)}
pub fn mesh_cost_finish(key:Key,t:Option<Instant>){if let Some(t)=t{let us=t.elapsed().as_secs_f64()*1e6;COST_WORKER.lock().unwrap().push((key,us));}}
pub fn snapshot_cost(key:Key,us:f64){if active(){LEDGER.with(|l|{let mut l=l.borrow_mut();assert!(l.snapshot_us.insert(key,us).is_none());});}}
fn report_cost(kind:&str,mut a:Vec<[f64;2]>){let n=a.len();let totals=[a.iter().map(|x|x[0]).sum::<f64>(),a.iter().map(|x|x[1]).sum::<f64>()];for i in 0..2{a.sort_by(|x,y|x[i].total_cmp(&y[i]));let(p50,p95)=if n>0{(a[n/2][i],a[n*95/100][i])}else{(0.,0.)};crate::diag::info(&format!("LIVE_MESH_COST kind={kind} cost={} samples={n} sum_us={:.3} p50_us={p50:.3} p95_us={p95:.3}",["snapshot","worker"][i],totals[i]));}}
#[derive(Default)]
struct Ledger{
    states:HashMap<Key,u8>,snapshot_us:HashMap<Key,f64>,finished_cost:HashMap<Key,[f64;2]>,costs:[Vec<[f64;2]>;3],pending_by_pos:HashMap<crate::chunk::ChunkPos,[u64;2]>,
    submitted:u64,completed:u64,accepted:u64,obsolete_collect:u64,obsolete_ready:u64,published:u64,orphan:u64,
    requests:u64,queued_dup:u64,inflight_invalidated:u64,ready_invalidated:u64,inactive_requests:u64,
    light_remesh_input:u64,light_remesh_targets:u64,arrival_sets:u64,arrival_members:u64,arrival_repeated:u64,arrival_hist:[u64;9],arrival_overlap_previous:u64,last_arrival_set:HashSet<crate::chunk::ChunkPos>,arrival_seen:HashSet<crate::chunk::ChunkPos>,
    budget_allowed:[u64;3],budget_denied:[u64;3],budget_ineligible:[u64;3],est_max:[f32;3],est_samples:[Vec<f64>;3],
}
pub fn mesh_submit(epoch:u64,seq:u64,pos:crate::chunk::ChunkPos){
    if active(){LEDGER.with(|l|{let mut l=l.borrow_mut();assert!(l.states.insert((epoch,seq,pos),0).is_none());l.submitted+=1;l.pending_by_pos.entry(pos).or_default()[0]+=1;});}
}
pub fn mesh_collect(epoch:u64,seq:u64,pos:crate::chunk::ChunkPos,accepted:bool){
    if active(){LEDGER.with(|l|{let mut l=l.borrow_mut();let key=(epoch,seq,pos);
        let Some(state)=l.states.remove(&key)else{l.orphan+=1;return;};assert_eq!(state,0);
        let snapshot=l.snapshot_us.remove(&key).expect("snapshot cost for every known submitted job");
        let worker={let mut rows=COST_WORKER.lock().unwrap();let i=rows.iter().position(|r|r.0==key).expect("worker cost for every known submitted job");rows.swap_remove(i).1};
        if accepted{l.finished_cost.insert(key,[snapshot,worker]);}else{l.costs[0].push([snapshot,worker]);}
        l.completed+=1;l.pending_by_pos.get_mut(&pos).unwrap()[0]-=1;
        if accepted{l.accepted+=1;l.states.insert(key,1);l.pending_by_pos.get_mut(&pos).unwrap()[1]+=1;}
        else{l.obsolete_collect+=1;}
    });}
}
pub fn mesh_final(epoch:u64,seq:u64,pos:crate::chunk::ChunkPos,published:bool){
    if active(){LEDGER.with(|l|{let mut l=l.borrow_mut();let key=(epoch,seq,pos);
        let Some(state)=l.states.remove(&key)else{return;};assert_eq!(state,1);l.pending_by_pos.get_mut(&pos).unwrap()[1]-=1;
        let cost=l.finished_cost.remove(&key).expect("accepted cost");l.costs[if published{2}else{1}].push(cost);
        if published{l.published+=1;}else{l.obsolete_ready+=1;}
    });}
}
pub fn queue_request(pos:crate::chunk::ChunkPos,eligible:bool,queued:bool){
    if active(){LEDGER.with(|l|{let mut l=l.borrow_mut();if !eligible{l.inactive_requests+=1;return;}
        l.requests+=1;l.queued_dup+=u64::from(queued);let p=l.pending_by_pos.get(&pos).copied().unwrap_or_default();
        l.inflight_invalidated+=u64::from(p[0]>0);l.ready_invalidated+=u64::from(p[1]>0);
    });}
}
pub fn arrival_remesh(input:usize,targets:usize){if active(){LEDGER.with(|l|{let mut l=l.borrow_mut();l.light_remesh_input+=input as u64;l.light_remesh_targets+=targets as u64;});}}
pub fn budget(queue:usize,eligible:bool,allow:bool){if active(){LEDGER.with(|l|{let mut l=l.borrow_mut();if !eligible{l.budget_ineligible[queue]+=1;}else if allow{l.budget_allowed[queue]+=1;}else{l.budget_denied[queue]+=1;}});}}
pub fn estimates(est:[f32;3]){if active(){LEDGER.with(|l|{let mut l=l.borrow_mut();for(i,e)in est.into_iter().enumerate(){l.est_max[i]=l.est_max[i].max(e);if l.est_samples[i].len()<10000{l.est_samples[i].push(f64::from(e));}}});}}
pub fn report_ledger(){
    report_light_volume();
    LEDGER.with(|l|{let mut l=l.borrow_mut();
        assert!(l.states.is_empty(),"unfinished known jobs {}",l.states.len());assert_eq!(l.submitted,l.completed);
        assert_eq!(l.completed,l.accepted+l.obsolete_collect);assert_eq!(l.accepted,l.published+l.obsolete_ready);
        assert!(l.snapshot_us.is_empty()&&l.finished_cost.is_empty());
        for(i,kind)in ["obsolete_collect","obsolete_ready","published"].into_iter().enumerate(){report_cost(kind,std::mem::take(&mut l.costs[i]));}
        crate::diag::info(&format!("LIVE_MESH_LEDGER submitted={} completed={} accepted={} obsolete_collect={} obsolete_ready={} published={} orphan={} requests={} duplicate_queued={} invalidated_inflight={} invalidated_ready={} inactive_requests={}",l.submitted,l.completed,l.accepted,l.obsolete_collect,l.obsolete_ready,l.published,l.orphan,l.requests,l.queued_dup,l.inflight_invalidated,l.ready_invalidated,l.inactive_requests));
        crate::diag::info(&format!("LIVE_ARRIVAL_LEDGER calls={} unique_members_sum={} repeated_same_frame={} repeated_previous_arrival={} distinct_chunks={} set_hist={:?} dirty_seeds={} remesh_targets={}",l.arrival_sets,l.arrival_members,l.arrival_repeated,l.arrival_overlap_previous,l.arrival_seen.len(),l.arrival_hist,l.light_remesh_input,l.light_remesh_targets));
        for i in 0..3{let a=l.budget_allowed[i];let d=l.budget_denied[i];let x=l.budget_ineligible[i];let max=l.est_max[i];let v=&mut l.est_samples[i];v.sort_by(|a,b|a.total_cmp(b));let p50=v[v.len()/2];let p95=v[v.len()*95/100];
            crate::diag::info(&format!("LIVE_BUDGET_LEDGER queue={i} allowed={a} denied={d} ineligible={x} est_p50_ms={p50:.3} est_p95_ms={p95:.3} est_max_ms={max:.3}"));
        }
    });ACTIVE.store(false,Ordering::Relaxed);
}

pub struct LightScope{old:usize}
pub fn light_scope(kind:usize)->LightScope{let old=RELIGHT_SCOPE.with(|c|c.replace(kind));LightScope{old}}
impl Drop for LightScope{fn drop(&mut self){RELIGHT_SCOPE.with(|c|c.set(self.old));}}
pub fn light_observed()->bool{enabled()&&RELIGHT_SCOPE.with(|c|c.get()>0)}
pub fn light_mark(stage:usize)->Mark{
    let scope=RELIGHT_SCOPE.with(|c|c.get());
    Mark{kind:17+scope.saturating_sub(1)*6+stage,start:(enabled()&&scope>0).then(Instant::now)}
}
pub fn light_volume(i:usize,n:u64){if light_observed(){let k=RELIGHT_SCOPE.with(|c|c.get())-1;RELIGHT_VOLUME.with(|v|{let mut a=v.get();a[k][i]+=n;v.set(a);});}}
pub fn arrival_volume(a:[u64;6]){if enabled(){ARRIVAL_VOLUME.with(|v|{let mut x=v.get();for i in 0..6{x[i]+=a[i];}v.set(x);});}}
pub fn report_light_volume(){
    let labels=["solve_calls","mixed_sections","nonopaque_sections","emissive_sections","sky_seed_count","emissive_seed_count","border_sky_added","border_block_added","sky_bfs_pops","sky_bfs_raises","block_bfs_pops","block_bfs_raises","reset_bytes","border_candidate_cells"];
    let rows=RELIGHT_VOLUME.with(|v|v.get());for(k,a)in rows.into_iter().enumerate(){if k<3{assert_eq!(a[8],a[4]+a[6]+a[9]);}assert_eq!(a[10],a[5]+a[7]+a[11]);crate::diag::info(&format!("LIVE_RELIGHT_VOLUME route={} {:?}",["phase1","phase2","other","arrival_draft"][k],labels.into_iter().zip(a).collect::<Vec<_>>()));}
    crate::diag::info(&format!("LIVE_RELIGHT_ARRIVAL_VOLUME {:?}",["pairs","scanned_cells","nonzero_cells","draft_calls","draft_changed","changed_faces"].into_iter().zip(ARRIVAL_VOLUME.with(|v|v.get())).collect::<Vec<_>>()));
}
