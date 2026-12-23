//! Narrow signed QA path: real splash magic against player and one
//! persistent Witch. Other sources/entities retain the existing motor.
use crate::{alchemy::{EffectKind,InstantOutcome,InstantSource},damage_window::{Admission,DamageWindow},endgame::ProjectileOrigin,mobs::{Mob,MobKind},survival::SurvivalState,math::{IVec3,Vec3},world::World,block::{BlockId,GOLD_BLOCK,EMERALD_BLOCK,DIAMOND_BLOCK}};
pub const SEED:u64=910109;
pub const WITCH_ID:u64=91010901;
const MARKERS:[(IVec3,BlockId);3]=[(IVec3::new(1,141,1),GOLD_BLOCK),(IVec3::new(2,141,1),EMERALD_BLOCK),(IVec3::new(3,141,1),DIAMOND_BLOCK)];
pub fn mark(w:&mut World){assert_eq!(w.seed,SEED);for(p,b)in MARKERS{w.set_block_quiet(p,b);}}
pub fn scope(w:&World)->bool{w.seed==SEED&&w.dimension==crate::dimension::Dimension::Overworld&&MARKERS.iter().all(|&(p,b)|w.is_resident(p)&&w.get_block(p)==b)}
pub const WORLD_SLUG:&str="qa-janela-de-dano-magico";
pub const ROOT_MARKER:&str="qa-magic-root.txt";
pub const WORLD_MARKER:&str="qa-magic-world.txt";
const ROOT_MAGIC:&[u8]=b"TECHCRAFT QA MAGIC ROOT 1\n";
const WORLD_MAGIC:&[u8]=b"TECHCRAFT QA MAGIC WORLD 1\n";
use std::path::Path;
fn real(path:&Path,dir:bool)->bool{
    let Ok(m)=std::fs::symlink_metadata(path) else{return false;};
    #[cfg(windows)]
    {use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return false;}}
    !m.file_type().is_symlink() && if dir{m.is_dir()}else{m.is_file()}
}
fn marker(path:&Path,magic:&[u8])->bool{
    real(path,false) && std::fs::metadata(path).is_ok_and(|m|m.len()==magic.len()as u64)
        && std::fs::read(path).ok().as_deref()==Some(magic)
}
pub fn sign_new(root:&Path,path:&Path)->std::io::Result<()>{
    use std::{fs::OpenOptions,io::Write};
    let dir=path.parent().ok_or(std::io::ErrorKind::InvalidInput)?;
    if dir!=root.join("mundos").join(WORLD_SLUG) || path.file_name().and_then(|n|n.to_str())!=Some(crate::shell::WORLD_SAVE_FILE){
        return Err(std::io::ErrorKind::InvalidInput.into());
    }
    let mut r=OpenOptions::new().write(true).create_new(true).open(root.join(ROOT_MARKER))?;
    r.write_all(ROOT_MAGIC)?;
    let mut m=OpenOptions::new().write(true).create_new(true).open(dir.join(WORLD_MARKER))?;
    m.write_all(WORLD_MAGIC)
}
/// Entry boundary only: validates the exact signed room inside the
/// separately authenticated T root. Never called every frame.
pub fn open_for_root(root:&Path,path:&Path,w:&World)->Option<Trial>{
    let dir=root.join("mundos").join(WORLD_SLUG);
    if !real(root,true)||!real(&root.join("mundos"),true)||!real(&dir,true)||!real(path,false){return None;}
    let (Ok(expected),Ok(actual))=(dir.join(crate::shell::WORLD_SAVE_FILE).canonicalize(),path.canonicalize())else{return None;};
    if expected!=actual||!marker(&root.join(ROOT_MARKER),ROOT_MAGIC)||!marker(&dir.join(WORLD_MARKER),WORLD_MAGIC)||!scope(w){return None;}
    Some(Trial::default())
}
pub fn open_authenticated(path:&Path,w:&World)->Option<Trial>{
    open_for_root(crate::launch_root::authenticated_general_root("T")?,path,w)
}
#[derive(Clone,Copy,Debug,Default)]
pub struct Trial{pub player:DamageWindow,pub witch:DamageWindow,clock:f32,credit:u8}
#[derive(Clone,Copy,Debug,Default,PartialEq)]
pub struct Report{pub admitted:bool,pub applied:f32,pub died:bool,pub player_credit:bool,pub player_cause:bool}
fn amount(a:Admission)->f32{match a{Admission::Full(v)|Admission::Difference(v)=>v}}
pub fn resistance(amount:f32,amp:Option<u8>)->f32{
    let Some(amp)=amp else{return amount;};
    (amount*(25-5*(i32::from(amp)+1)) as f32/25.).max(0.)
}
fn protection(amount:f32,epf:u32)->f32{amount*(1.-epf.min(20) as f32/25.)}
fn player_owner(source:InstantSource)->bool{source==InstantSource::IndirectMagic{owner:ProjectileOrigin::Player}}
impl Trial{
    pub fn tick(&mut self,dt:f32){
        if !dt.is_finite()||dt<=0.{return;}self.clock+=dt.min(0.25);
        while self.clock+1e-6>=0.05{self.clock=(self.clock-0.05).max(0.);self.player.tick();self.witch.tick();self.credit=self.credit.saturating_sub(1);}
    }
    pub fn apply_player(&mut self,s:&mut SurvivalState,outcome:InstantOutcome)->Report{
        if s.mode.is_creative()||s.is_dead(){return Report::default();}
        if let InstantOutcome::Heal(n)=outcome{s.health=(s.health+n).min(crate::survival::MAX_HEALTH);return Report::default();}
        let Some(hit)=self.player.admit_magic(outcome)else{return Report::default();};
        let epf=s.armor.iter().flatten().map(|a|u32::from(a.enchants.level(crate::enchant::Enchantment::Protection))).sum();
        let applied=protection(resistance(amount(hit.admission),s.effects.amplifier(EffectKind::Resistance)),epf);
        let died=s.damage(applied);Report{admitted:true,applied,died,..Report::default()}
    }
    pub fn apply_witch(&mut self,m:&mut Mob,outcome:InstantOutcome)->Report{
        if m.kind!=MobKind::Witch||m.id!=WITCH_ID||m.health<=0.{return Report::default();}
        if let InstantOutcome::Heal(n)=outcome{m.health=(m.health+n).min(m.def().max_health);return Report::default();}
        let Some(hit)=self.witch.admit_magic(outcome)else{return Report::default();};
        let player_cause=player_owner(hit.source);
        if player_cause{self.credit=100;}
        let own=matches!(hit.source,InstantSource::IndirectMagic{owner:ProjectileOrigin::Mob{kind:MobKind::Witch,id}} if id==m.id);
        let applied=if own{0.}else{resistance(amount(hit.admission),m.effects.amplifier(EffectKind::Resistance))*0.15};
        let died=m.hurt(applied,Vec3::ZERO);
        Report{admitted:true,applied,died,player_credit:self.credit>0,player_cause}
    }
}
#[cfg(test)]
#[test]
fn magic_qa_player_witch_core(){
    use crate::alchemy::{EffectKind::Harming,instant_outcome};
    let src=InstantSource::IndirectMagic{owner:ProjectileOrigin::Player};
    let outcome=|level|instant_outcome(Harming,level,1.,false,src).unwrap();
    let mut p=SurvivalState::new();p.effects.apply(EffectKind::Resistance,0,10.);
    let mut t=Trial::default();let first=t.apply_player(&mut p,outcome(0));
    assert!((first.applied-4.8).abs()<1e-5);assert_eq!(t.apply_player(&mut p,outcome(0)),Report::default());
    let second=t.apply_player(&mut p,outcome(1));assert!((second.applied-4.8).abs()<1e-5);
    for _ in 0..10{t.tick(0.05);}assert!((t.apply_player(&mut p,outcome(0)).applied-4.8).abs()<1e-5);
    let mut w=Mob::new(MobKind::Witch,Vec3::ZERO,WITCH_ID);
    let r=t.apply_witch(&mut w,outcome(1));assert!((r.applied-1.8).abs()<1e-5&&r.player_credit&&r.player_cause);
    for _ in 0..10{t.tick(0.05);}
    let unknown=instant_outcome(Harming,0,1.,false,InstantSource::IndirectMagic{owner:ProjectileOrigin::Unknown}).unwrap();
    let r=t.apply_witch(&mut w,unknown);assert!((r.applied-0.9).abs()<1e-5&&r.player_credit&&!r.player_cause);
    for _ in 0..100{t.tick(0.05);}assert!(!t.apply_witch(&mut w,unknown).player_credit);
    println!("MAGIC_QA_CORE_OK resistance=4.8 difference=4.8 witch=1.8 credit100=1 unknown=1");
}

#[cfg(test)]
#[test]
fn magic_scope_requires_exact_signed_root_and_room(){
    let root=std::env::temp_dir().join(format!("tc-magic-scope-{}-{}",std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    struct Cleanup(std::path::PathBuf);impl Drop for Cleanup{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let _cleanup=Cleanup(root.clone());
    let room=root.join("mundos").join(WORLD_SLUG);std::fs::create_dir_all(&room).unwrap();
    let save=room.join(crate::shell::WORLD_SAVE_FILE);std::fs::write(&save,b"scope fixture").unwrap();
    let mut world=World::new(SEED);mark(&mut world);
    assert!(open_for_root(&root,&save,&world).is_none());
    sign_new(&root,&save).unwrap();
    assert!(open_for_root(&root,&save,&world).is_some());
    assert!(open_authenticated(&save,&world).is_none());
    let wrong=root.join("mundos").join("outro");std::fs::create_dir_all(&wrong).unwrap();
    let other=wrong.join(crate::shell::WORLD_SAVE_FILE);std::fs::copy(&save,&other).unwrap();
    std::fs::copy(room.join(WORLD_MARKER),wrong.join(WORLD_MARKER)).unwrap();
    assert!(open_for_root(&root,&other,&world).is_none());
    std::fs::write(room.join(WORLD_MARKER),b"alterado").unwrap();
    assert!(open_for_root(&root,&save,&world).is_none());
    std::fs::write(room.join(WORLD_MARKER),WORLD_MAGIC).unwrap();
    world.set_block_quiet(MARKERS[0].0,BlockId::AIR);
    assert!(open_for_root(&root,&save,&world).is_none());
    println!("MAGIC_SCOPE_OK signed=1 ordinary_off=1 missing=1 wrong_room=1 bad_marker=1 wrong_world=1");
}
