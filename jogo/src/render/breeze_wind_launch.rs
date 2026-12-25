//! Scoped native launch carrier. Exact observed Java 1.21.1 launch math;
//! no trajectory/impact integration until actual tick/collision ordering
//! is established. The unresolved typed launch survives native reopen.
use super::*;
const MAGIC:&[u8]=b"BWL1";
const ROW:usize=8+1+1+8*15; // owner / difficulty / passenger / pos, aim, samples, velocity
pub(super) const MARK:&str="qa-breeze-wind-process.txt";
pub(super) const MARK_BYTES:&[u8]=b"TECHCRAFT BREEZE WIND PROCESS 1\n";
const SCALE:f64=0.0172275;
const SPEED:f64=0.7f32 as f64;
#[derive(Clone,Copy,Debug,PartialEq)]
pub(super) struct Plan { pub samples:[f64;6],pub passenger:bool }
#[derive(Clone,Copy,Debug,PartialEq)]
pub(super) struct Launch {
    owner:u64,difficulty:u8,passenger:bool,origin:[f64;3],aim:[f64;3],samples:[f64;6],velocity:[f64;3],
}
fn velocity(origin:[f64;3],aim:[f64;3],samples:[f64;6],difficulty:u8)->Option<[f64;3]>{
    if difficulty>3||!origin.iter().chain(&aim).all(|v|v.is_finite()&&v.abs()<30_000_001.)
        ||!samples.iter().all(|v|v.is_finite()&&(0.0..1.0).contains(v)){return None;}
    let dir:[f64;3]=std::array::from_fn(|i|aim[i]-origin[i]);
    let len=dir.iter().map(|x|x*x).sum::<f64>().sqrt();
    if !len.is_finite()||len<=f64::EPSILON{return None;}
    let spread=f64::from(5-4*i32::from(difficulty));
    Some(std::array::from_fn(|i|(dir[i]/len+SCALE*spread*(samples[2*i]-samples[2*i+1]))*SPEED))
}
impl Launch{
    pub(super) fn from_observed(m:&Mob,target:Vec3,target_height:f32,difficulty:u8,p:Plan)->Option<Self>{
        if m.id!=crate::breeze_native_body::ID||m.kind!=MobKind::Breeze||m.health<=0.||!target_height.is_finite()||target_height<=0.{return None;}
        let origin=[f64::from(m.pos.x),f64::from(m.pos.y)+f64::from(crate::breeze_native_body::EYE_HEIGHT)-0.4,f64::from(m.pos.z)];
        let aim=[f64::from(target.x),f64::from(target.y)+f64::from(target_height)*if p.passenger{0.8}else{0.3},f64::from(target.z)];
        let velocity=velocity(origin,aim,p.samples,difficulty)?;
        Some(Self{owner:m.id,difficulty,passenger:p.passenger,origin,aim,samples:p.samples,velocity})
    }
    fn valid(&self)->bool{self.owner==crate::breeze_native_body::ID&&velocity(self.origin,self.aim,self.samples,self.difficulty)==Some(self.velocity)}
    fn bytes(&self)->Vec<u8>{
        let mut out=Vec::with_capacity(ROW);out.extend_from_slice(&self.owner.to_le_bytes());out.push(self.difficulty);out.push(u8::from(self.passenger));
        for d in self.origin.iter().chain(&self.aim).chain(&self.samples).chain(&self.velocity){out.extend_from_slice(&d.to_le_bytes());}
        assert_eq!(out.len(),ROW);out
    }
    fn decode(b:&[u8])->Option<Self>{
        if b.len()!=ROW||b[9]>1{return None;}
        let f=|i:usize|f64::from_le_bytes(b[10+8*i..18+8*i].try_into().unwrap());
        let l=Self{owner:u64::from_le_bytes(b[0..8].try_into().unwrap()),difficulty:b[8],passenger:b[9]==1,
            origin:std::array::from_fn(|i|f(i)),aim:std::array::from_fn(|i|f(3+i)),samples:std::array::from_fn(|i|f(6+i)),velocity:std::array::from_fn(|i|f(12+i))};
        l.valid().then_some(l)
    }
}
pub(super) fn seal(body:&[u8],launch:Launch)->Result<Vec<u8>,String>{
    let (_,m)=crate::breeze_native_body::open(body)?;
    if !launch.valid()||m.is_none(){return Err("BWL1 invalid owner".into());}
    let mut out=Vec::with_capacity(8+body.len()+ROW+64);out.extend_from_slice(MAGIC);out.extend_from_slice(&(body.len()as u32).to_le_bytes());out.extend_from_slice(body);
    out.extend_from_slice(&launch.bytes());out.extend_from_slice(crate::updater::sha256_hex(&out).as_bytes());Ok(out)
}
pub(super) fn open(raw:&[u8])->Result<(save::SaveGame,Option<Mob>,Launch),String>{
    if raw.len()<8+ROW+64||!raw.starts_with(MAGIC){return Err("BWL1 signature".into());}
    let n=u32::from_le_bytes(raw[4..8].try_into().unwrap())as usize;
    if n>64*1024*1024+4096||8+n+ROW+64!=raw.len(){return Err("BWL1 extent".into());}
    let end=raw.len()-64;if crate::updater::sha256_hex(&raw[..end]).as_bytes()!=&raw[end..]{return Err("BWL1 hash".into());}
    let (g,m)=crate::breeze_native_body::open(&raw[8..8+n])?;
    let l=Launch::decode(&raw[8+n..end]).ok_or("BWL1 launch canonical")?;
    if m.is_none(){return Err("BWL1 missing owner".into());}Ok((g,m,l))
}
pub(super) fn is_archive(raw:&[u8])->bool{raw.starts_with(MAGIC)}
pub(super) fn verify(a:&mut App)->Result<(),String>{
    // This harness supplies explicit observed uniform draws, not a claim
    // about Java RNG or new gameplay behavior. Exact nonzero spread stress.
    let m=a.mobs.iter().find(|m|m.kind==MobKind::Breeze).unwrap().pos;
    let path=a.current_world.as_ref().unwrap().save_path.clone();
    a.player.pos=m+Vec3::new(4.,0.,0.);
    a.settings.difficulty=crate::shell::Difficulty::Normal;
    a.survival.mode=GameMode::Survival;a.survival.health=20.;
    let p=Plan{samples:[0.1,0.8,0.2,0.7,0.9,0.3],passenger:false};
    let shots=a.endgame.projectiles.len();
    super::breeze_body_phase::start_wind_proof(a,p)?;
    for _ in 0..16{a.tick_projectiles(0.05,true);}
    assert!(a.breeze_body_session.as_ref().unwrap().wind.is_none());
    a.tick_projectiles(0.05,true);
    let l=a.breeze_body_session.as_ref().unwrap().wind.expect("request owns native launch");
    assert_eq!(l.owner,crate::breeze_native_body::ID);assert_eq!(l.difficulty,2);
    assert_eq!(l.origin,[f64::from(m.x),f64::from(m.y)+f64::from(crate::breeze_native_body::EYE_HEIGHT)-0.4,f64::from(m.z)]);
    assert_eq!(l.aim,[f64::from(m.x)+4.,f64::from(m.y)+f64::from(crate::physics::PLAYER_HEIGHT)*0.3,f64::from(m.z)]);
    assert!(l.valid());assert_eq!(a.endgame.projectiles.len(),shots);
    let resident=a.mobs.iter().find(|m|m.id==l.owner).unwrap();
    let passenger=Launch::from_observed(resident,a.player.pos,crate::physics::PLAYER_HEIGHT,2,Plan{passenger:true,..p}).unwrap();
    assert_eq!(passenger.aim[1],f64::from(a.player.pos.y)+f64::from(crate::physics::PLAYER_HEIGHT)*0.8);
    assert!(!a.breeze_body_can_save(false)); // still charging/recovering
    for _ in 0..16{a.tick_projectiles(0.05,true);}
    assert!(a.breeze_body_can_save(false));assert_eq!(a.breeze_body_session.as_ref().unwrap().wind,Some(l));
    // Explicit source-derived numerical fixtures, not Java RNG sequence.
    let zero=[0.5;6];let v=velocity([0.;3],[1.,0.,0.],zero,2).unwrap();assert_eq!(v,[SPEED,0.,0.]);
    for d in 0..4{let v=velocity([0.;3],[1.,0.,0.],p.samples,d).unwrap();assert_eq!(v[1],SCALE*f64::from(5-4*i32::from(d))*(p.samples[2]-p.samples[3])*SPEED);}
    assert!(velocity([0.;3],[0.;3],zero,0).is_none());assert!(velocity([0.;3],[1.,0.,0.],[1.;6],2).is_none());
    a.save_and_title();assert_eq!(a.screen,ShellScreen::Title);assert!(a.breeze_body_session.is_none());
    let raw=std::fs::read(&path).map_err(|e|e.to_string())?;
    assert!(crate::breeze_native_body::open(&raw).is_err());assert!(save::game_from_bytes(&raw).is_err());
    let (_,_,decoded)=open(&raw)?;assert_eq!(decoded,l);
    // Rehashed forged owner / vector rejects, not merely the digest.
    for off in [0,ROW-1]{
        let mut forged=raw.clone();let end=forged.len()-64;let index=end-ROW+off;forged[index]^=1;
        let h=crate::updater::sha256_hex(&forged[..end]);forged[end..].copy_from_slice(h.as_bytes());assert!(open(&forged).is_err());
    }
    for _ in 0..2{
        a.refresh_worlds();let entry=a.worlds.iter().find(|e|e.slug==crate::breeze_native_body::SLUG).cloned().ok_or("room missing")?;
        a.start_loading("QA native Breeze launch",PendingAction::Open(entry));for _ in 0..8{a.shell_after_draw();}
        assert_eq!(a.screen,ShellScreen::Playing);assert_eq!(a.breeze_body_session.as_ref().unwrap().wind,Some(l));
        assert!(super::breeze_body_phase::start_wind_proof(a,p).is_err()); // no second owner/request
        let mark=path.parent().unwrap().parent().unwrap().parent().unwrap().join(MARK);
        std::fs::write(&mark,b"bad").map_err(|e|e.to_string())?;
        assert!(!a.breeze_body_can_save(false));
        std::fs::write(&mark,MARK_BYTES).map_err(|e|e.to_string())?;
        for _ in 0..40{a.tick_projectiles(0.05,true);}
        assert_eq!(a.breeze_body_session.as_ref().unwrap().wind,Some(l));assert_eq!(a.endgame.projectiles.len(),shots);assert_eq!(a.survival.health,20.);
        a.save_and_title();assert_eq!(a.screen,ShellScreen::Title);
        let saved=std::fs::read(&path).map_err(|e|e.to_string())?;assert_eq!(open(&saved)?.2,l);
    }
    println!("BREEZE_NATIVE_LAUNCH_ARCHIVE_OK native_request=1 typed_owner=1 speed_f32_07=1 spread_difficulty4=1 nonzero_samples=1 aim=1 active_save_refused=1 pending_native_reopen=2 duplicate_refused=2 forged_rehashed_refused=2 marker_refused=2 common_reader_refused=1 trajectory_unimplemented=1 damage_unimplemented=1");
    Ok(())
}
