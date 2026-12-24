//! Optional CPU wall-clock decomposition for the authenticated M A/B.
use std::time::Instant;
pub(crate) const WARMUP:usize=60;
pub(crate) const SAMPLES:usize=120;
const STAGES:usize=5;
const COLUMNS:usize=7; // five stages, accounted, external draw
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct Sample(pub(crate) [u64;STAGES]);
impl Sample{
    fn total(self)->u64 {self.0.iter().sum()}
}
/// No allocation or clock at all when disabled; exactly six Instant reads
/// for a valid draw. No GPU timestamp queries or polling.
pub(crate) struct Timer {
    last:Option<Instant>, next:usize, ns:[u64;STAGES],
}
impl Timer{
    #[inline]
    pub(crate) fn new(enabled:bool)->Self{
        Self{last:enabled.then(Instant::now),next:0,ns:[0;STAGES]}
    }
    #[inline]
    pub(crate) fn mark(&mut self){
        if self.last.is_some(){self.mark_at(Instant::now());}
    }
    #[inline]
    fn mark_at(&mut self,now:Instant){
        if let Some(last)=self.last {
            if self.next<STAGES{
                self.ns[self.next]=now.saturating_duration_since(last).as_nanos().min(u64::MAX as u128) as u64;
                self.next+=1;self.last=Some(now);
            }
        }
    }
    #[inline]
    pub(crate) fn finish(self)->Option<Sample>{
        (self.next==STAGES&&self.last.is_some()).then_some(Sample(self.ns))
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq,Default)]
pub(crate) struct Calibration{
    pub(crate) overhead_p50_ns:u64,
    pub(crate) overhead_p95_ns:u64,
    pub(crate) enabled_p50_ns:u64,
}
/// One short warmup/calibration before measurements begin. Not inside
/// a frame, and not used to subtract a guessed cost from reported stages.
pub(crate) fn calibrate()->Calibration{
    const PAIRS:usize=16;
    const N:usize=1024;
    let run=|enabled| {
        let start=Instant::now();
        for _ in 0..N {
            let mut t=Timer::new(std::hint::black_box(enabled));
            for _ in 0..STAGES{t.mark();}
            std::hint::black_box(t.finish());
        }
        (start.elapsed().as_nanos()/N as u128) as u64
    };
    run(false);run(true);
    let mut overhead=[0;PAIRS];let mut enabled=[0;PAIRS];
    for i in 0..PAIRS {
        let(a,b)=if i%2==0{(run(false),run(true))}else{let b=run(true);(run(false),b)};
        enabled[i]=b;overhead[i]=b.saturating_sub(a);
    }
    overhead.sort_unstable();enabled.sort_unstable();
    Calibration{overhead_p50_ns:overhead[PAIRS/2-1],overhead_p95_ns:overhead[(PAIRS*95).div_ceil(100)-1],enabled_p50_ns:enabled[PAIRS/2-1]}
}
pub(crate) struct Steady{
    warm:usize,len:usize,rows:[[u64;COLUMNS];SAMPLES],
}
impl Default for Steady{
    fn default()->Self{Self{warm:0,len:0,rows:[[0;COLUMNS];SAMPLES]}}
}
impl Steady{
    pub(crate) fn ready(&self)->bool{self.len==SAMPLES}
    pub(crate) fn observe(&mut self,ready:bool,sample:Option<Sample>,external_draw_ms:f32){
        if self.ready(){return;}
        let Some(sample)=sample.filter(|_|ready&&external_draw_ms.is_finite()&&external_draw_ms>=0.)else{
            self.warm=0;self.len=0;return;
        };
        if self.warm<WARMUP{self.warm+=1;return;}
        let row=&mut self.rows[self.len];row[..STAGES].copy_from_slice(&sample.0);
        row[5]=sample.total();
        row[6]=(external_draw_ms as f64*1e6).round().min(u64::MAX as f64) as u64;
        self.len+=1;
    }
    pub(crate) fn summarize(&self)->Option<[[u64;2];COLUMNS]>{
        if !self.ready(){return None;}
        Some(std::array::from_fn(|column|{
            let mut values:[u64;SAMPLES]=std::array::from_fn(|i|self.rows[i][column]);
            values.sort_unstable();
            [values[(SAMPLES*50).div_ceil(100)-1],values[(SAMPLES*95).div_ceil(100)-1]]
        }))
    }
}
pub(crate) fn permitted(root:&std::path::Path,authenticated:Option<&std::path::Path>)->bool{
    authenticated.is_some_and(|p|p==root)
}
pub(crate) fn report(steady:&Steady,calibration:Calibration)->Option<String>{
    let cols=steady.summarize()?;
    let names=["write_buffers","acquire","encode_finish","submit","present","accounted","outer_draw"];
    let mut s=String::from("DRAW_CPU_BREAKDOWN_OK samples=120 warmup=60 gpu=0");
    use std::fmt::Write as _;
    for (name,[p50,p95]) in names.into_iter().zip(cols){
        let _=write!(s," {name}_p50_ms={:.6} {name}_p95_ms={:.6}",p50 as f64/1e6,p95 as f64/1e6);
    }
    let _=write!(s," timer_overhead_p50_ns={} timer_overhead_p95_ns={} timer_enabled_p50_ns={}",
        calibration.overhead_p50_ns,calibration.overhead_p95_ns,calibration.enabled_p50_ns);
    Some(s)
}
#[cfg(test)]
mod tests{
    use super::*;
    use std::time::Duration;
    #[test]
    fn draw_breakdown_disabled_and_timing_edges(){
        let mut disabled=Timer::new(false);
        for _ in 0..10{disabled.mark();}
        assert_eq!(disabled.next,0);assert!(disabled.finish().is_none());
        let zero=Instant::now();
        let mut t=Timer{last:Some(zero),next:0,ns:[0;STAGES]};
        for n in 1..=5{t.mark_at(zero+Duration::from_nanos(n*n*100));}
        assert_eq!(t.finish(),Some(Sample([100,300,500,700,900])));
        assert!(Timer::new(true).finish().is_none()); // invalid/aborted surface
        assert!(!permitted(std::path::Path::new("qa"),None));
        assert!(!permitted(std::path::Path::new("qa"),Some(std::path::Path::new("other"))));
        assert!(permitted(std::path::Path::new("qa"),Some(std::path::Path::new("qa"))));
    }
    #[test]
    fn draw_breakdown_real_report_steady_and_reset(){
        let mut s=Steady::default();
        for _ in 0..75{s.observe(true,Some(Sample([1;5])),1.);}
        assert!(!s.ready());s.observe(false,None,0.);
        assert_eq!((s.warm,s.len),(0,0));
        for i in 0..WARMUP+SAMPLES{let n=i as u64;s.observe(true,Some(Sample([n,n*2,n*3,n*4,n*5])),n as f32/1e6);}
        assert!(s.ready());let p=s.summarize().unwrap();assert_eq!(p[0],[119,173]);
        assert_eq!(p[5],[119*15,173*15]);assert_eq!(p[6],[119,173]);
        let r=report(&s,Calibration{overhead_p50_ns:10,overhead_p95_ns:20,enabled_p50_ns:30}).unwrap();
        assert!(r.contains("DRAW_CPU_BREAKDOWN_OK samples=120 warmup=60 gpu=0"));
        assert!(r.contains("timer_overhead_p95_ns=20"));println!("{r}");
    }
    #[test]
    #[ignore="release timer overhead, no GPU"]
    fn draw_breakdown_calibration_gate(){
        let c=calibrate();
        println!("DRAW_TIMER_CALIBRATION_OK overhead_p50_ns={} overhead_p95_ns={} enabled_p50_ns={}",
            c.overhead_p50_ns,c.overhead_p95_ns,c.enabled_p50_ns);
        assert!(c.overhead_p95_ns<=10_000,"instrumentation exceeds 0.010 ms/frame");
    }
}
