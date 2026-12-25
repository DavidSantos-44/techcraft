//! Test-only phase accounting for actual synchronous snapshot capture.
//! No layout, scheduling, world or rendering changes.
use std::{cell::RefCell,time::Instant};
#[derive(Clone,Copy,Default,Debug)]
pub(crate) struct Cohort {
    pub count:usize,pub total_ns:u128,pub allocation_ns:u128,pub interior_ns:u128,pub halo_ns:u128,
}
#[derive(Clone,Copy,Default,Debug)]
pub(crate) struct Summary{pub resident:Cohort,pub missing:Cohort}
#[derive(Default)]
struct Current { allocation_ns:u128,interior_ns:u128,halo_ns:u128 }
#[derive(Default)]
struct State {enabled:bool,current:Option<Current>,summary:Summary}
thread_local!{static STATE:RefCell<State>=RefCell::new(State::default());}
pub(crate) fn start(enabled:bool){STATE.with(|s|{let mut s=s.borrow_mut();assert!(s.current.is_none());*s=State{enabled,..Default::default()};});}
pub(crate) fn stop()->Summary{STATE.with(|s|{let mut s=s.borrow_mut();assert!(s.current.is_none());s.enabled=false;std::mem::take(&mut s.summary)})}
pub(super) fn begin_capture()->Option<Instant>{STATE.with(|s|{let mut s=s.borrow_mut();if !s.enabled{return None;}assert!(s.current.is_none());s.current=Some(Current::default());Some(Instant::now())})}
pub(super) fn begin_phase()->Option<Instant>{STATE.with(|s|s.borrow().current.is_some().then(Instant::now))}
pub(super) fn end_phase(which:usize,t:Option<Instant>){if let Some(t)=t{let ns=t.elapsed().as_nanos();STATE.with(|s|{let mut s=s.borrow_mut();let c=s.current.as_mut().expect("active snapshot");match which{0=>c.allocation_ns+=ns,1=>c.interior_ns+=ns,2=>c.halo_ns+=ns,_=>panic!("invalid phase")}})}}
pub(super) fn end_capture(t:Option<Instant>,resident:bool){if let Some(t)=t{let ns=t.elapsed().as_nanos();STATE.with(|s|{let mut s=s.borrow_mut();let c=s.current.take().expect("active capture");assert!(c.allocation_ns+c.interior_ns+c.halo_ns<=ns);let out=if resident{&mut s.summary.resident}else{&mut s.summary.missing};out.count+=1;out.total_ns+=ns;out.allocation_ns+=c.allocation_ns;out.interior_ns+=c.interior_ns;out.halo_ns+=c.halo_ns;})}}
