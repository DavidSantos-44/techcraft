//! Java 1.21.1 EyeOfEnder: one independent unbiased roll at launch,
//! homing tick and terminal decision. V116 preserves TechCraft flights
//! through reload; it does not repurpose V78's egg/arrow fields.
use crate::{math::{Vec3,IVec3},endgame::{Projectile,ProjectileKind,ProjectileOrigin,EndgameState},
    dimension::Dimension,save::{SaveGame,SaveError,save_version_of},texpack::crc32};
pub const VERSION:u32=116;
pub const TERMINAL_TICKS:u8=81;
pub const LIFETIME:f32=81./20.;
const SALT:u64=0x454e_4445_5245_5945;
fn raw(seed:u64,ordinal:u64)->u64{
    let mut z=seed^SALT^ordinal.wrapping_mul(0x9e3779b97f4a7c15);
    z=(z^(z>>30)).wrapping_mul(0xbf58476d1ce4e5b9);z=(z^(z>>27)).wrapping_mul(0x94d049bb133111eb);z^(z>>31)
}
/// Exactly five equally sized buckets in 0..u64::MAX; reject the
/// final integer instead of accepting the slight modulo bias.
pub fn survives_roll(value:u64)->Option<bool>{(value!=u64::MAX).then(||value%5!=0)}
fn roll(seed:u64,counter:&mut u64)->Option<(u64,bool)>{
    let mut n=*counter;
    loop{n=n.checked_add(1)?;if let Some(s)=survives_roll(raw(seed,n)){*counter=n;return Some((n,s));}}
}
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Flight{
    pub target:[f64;3],pub exact_pos:[f64;3],pub velocity_tick:[f64;3],
    pub life:u8,pub phase:f32,pub survives:bool,pub ordinal:u64,pub name:Option<crate::item::ItemName>,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Step{Flying,Drop,Break,Expired}
fn vec3(a:[f64;3])->Vec3{Vec3::new(a[0]as f32,a[1]as f32,a[2]as f32)}
fn mirrored_velocity(a:[f64;3])->Vec3{vec3(a.map(|v|v*20.))}
pub fn launch(seed:u64,counter:&mut u64,from:Vec3,target:IVec3,held:crate::item::ItemStack)->Option<Projectile>{
    if held.item!=crate::item::ITEM_EYE_OF_ENDER||held.count==0||held.count>64||held.durability.is_some()||!held.enchants.is_empty()
        ||held.shulker_box.is_some()||held.hive_payload.is_some()||held.fish_bucket_health.is_some(){return None;}
    let exact_pos=[f64::from(from.x),f64::from(from.y),f64::from(from.z)];
    if !valid_pos(exact_pos){return None;}
    let mut t=[f64::from(target.x),f64::from(target.y),f64::from(target.z)];
    let dx=t[0]-exact_pos[0];let dz=t[2]-exact_pos[2];let d=(dx*dx+dz*dz).sqrt();
    if d>12.{t=[exact_pos[0]+dx/d*12.,exact_pos[1]+8.,exact_pos[2]+dz/d*12.];}
    let (ordinal,survives)=roll(seed,counter)?;
    let mut p=Projectile::new(ProjectileKind::Eye,from,Vec3::ZERO,0.).with_origin(ProjectileOrigin::Player);
    p.lifetime=LIFETIME;p.eye_flight=Some(Flight{target:t,exact_pos,velocity_tick:[0.;3],life:0,phase:0.,survives,ordinal,name:held.name});Some(p)
}
fn valid_pos(v:[f64;3])->bool{v.into_iter().all(f64::is_finite)&&v[0].abs()<=30_000_010.&&v[2].abs()<=30_000_010.&&v[1].abs()<=1_000_000.}
fn one_tick(f:&mut Flight){
    let old=f.exact_pos;let v=f.velocity_tick;let next=[old[0]+v[0],old[1]+v[1],old[2]+v[2]];
    let dx=f.target[0]-next[0];let dz=f.target[2]-next[2];let distance=(dx*dx+dz*dz).sqrt() as f32;
    // Java uses float distance/angle, then double movement. Rust atan2
    // is not a bit-for-bit port of Mth's trig approximation.
    let angle=f64::from(dz.atan2(dx) as f32);
    let horizontal=(v[0]*v[0]+v[2]*v[2]).sqrt();
    let mut speed=horizontal+0.0025*(f64::from(distance)-horizontal);let mut vy=v[1];
    if distance<1.{speed*=0.8;vy*=0.8;}
    let sign=if old[1]<f.target[1]{1.}else{-1.};
    f.velocity_tick=[angle.cos()*speed,vy+(sign-vy)*f64::from(0.015f32),angle.sin()*speed];
    f.exact_pos=next;f.life+=1;
}
/// Block/entity collision is not part of Java EyeOfEnder movement.
/// At the TechCraft archive cap defer a surviving eye's terminal tick
/// instead of losing its item or producing an unsavable archive.
pub fn step(p:&mut Projectile,dt:f32,room_for_drop:bool)->Option<Step>{
    let f=p.eye_flight.as_mut()?;
    if f.life>=TERMINAL_TICKS{return Some(Step::Expired);}
    if !dt.is_finite()||dt<=0.{return Some(Step::Flying);}
    f.phase+=dt.min(0.25);
    while f.phase+1e-6>=0.05{
        if f.life==TERMINAL_TICKS-1&&f.survives&&!room_for_drop{f.phase=0.;break;}
        f.phase=(f.phase-0.05).max(0.);one_tick(f);
        if f.life==TERMINAL_TICKS{
            p.pos=vec3(f.exact_pos);p.vel=mirrored_velocity(f.velocity_tick);p.age=LIFETIME;
            return Some(if f.survives{Step::Drop}else{Step::Break});
        }
    }
    p.pos=vec3(f.exact_pos);p.vel=mirrored_velocity(f.velocity_tick);p.age=f32::from(f.life)/20.+f.phase;
    Some(Step::Flying)
}

fn valid(p:&Projectile,f:Flight,seed:u64,counter:u64)->bool{
    p.kind==ProjectileKind::Eye&&p.origin==ProjectileOrigin::Player&&p.item.is_none()&&p.damage==0.&&p.lifetime==LIFETIME
    &&f.life<TERMINAL_TICKS&&f.phase.is_finite()&&(0. ..0.05).contains(&f.phase)
    &&f.ordinal>0&&f.ordinal<=counter&&survives_roll(raw(seed,f.ordinal))==Some(f.survives)
    &&valid_pos(f.target)&&valid_pos(f.exact_pos)&&f.velocity_tick.into_iter().all(|x|x.is_finite()&&x.abs()<=10.)
    &&p.pos==vec3(f.exact_pos)&&p.vel==mirrored_velocity(f.velocity_tick)&&p.age==f32::from(f.life)/20.+f.phase
}
/// One Overworld stream. Metadata stays outside the byte-exact V78
/// archive, with an index into its ordered projectile vector.
pub(crate) fn wrap<'a>(mut base:Vec<u8>,states:impl Iterator<Item=(Dimension,&'a EndgameState)>)->Vec<u8>{
    let states:Vec<_>=states.collect();
    let has=|s:&EndgameState|s.eye_counter!=0||s.projectiles.iter().any(|p|p.eye_flight.is_some());
    let invalid=states.iter().any(|(d,s)|*d!=Dimension::Overworld&&has(s));
    let selected=states.iter().find(|(d,s)|*d==Dimension::Overworld&&has(s));
    if !invalid&&selected.is_none(){return base;}
    let fallback=EndgameState::default();let state=selected.map(|(_,s)|*s).unwrap_or(&fallback);
    let start=base.len();base.extend_from_slice(b"EYE1");base.extend_from_slice(&(if invalid{0}else{state.eye_counter}).to_le_bytes());
    let rows:Vec<_>=state.projectiles.iter().enumerate().filter(|(_,p)|p.kind==ProjectileKind::Eye||p.eye_flight.is_some()).collect();
    base.extend_from_slice(&(rows.len()as u16).to_le_bytes());
    for (i,p) in rows{
        base.extend_from_slice(&(i as u16).to_le_bytes());
        let Some(f)=p.eye_flight else{base.push(0);continue;};base.push(1);
        base.extend_from_slice(&f.ordinal.to_le_bytes());base.push(u8::from(f.survives));base.push(f.life);base.extend_from_slice(&f.phase.to_le_bytes());
        for v in f.target.into_iter().chain(f.exact_pos).chain(f.velocity_tick){base.extend_from_slice(&v.to_le_bytes());}
        let name=f.name.as_ref().map_or("",|n|n.as_str()).as_bytes();base.push(name.len()as u8);base.extend_from_slice(name);
    }
    let n=(base.len()-start)as u32;let inner:[u8;4]=base[4..8].try_into().unwrap();base.extend_from_slice(&n.to_le_bytes());base.extend_from_slice(&inner);base.extend_from_slice(b"EYF1");
    base[4..8].copy_from_slice(&VERSION.to_le_bytes());let crc=crc32(&base);base.extend_from_slice(&crc.to_le_bytes());base
}
pub(crate) fn split(bytes:&[u8])->Result<(Vec<u8>,&[u8]),SaveError>{
    if bytes.len()<30||save_version_of(bytes)!=Some(VERSION){return Err(SaveError::CorruptChunk);}
    let (body,crc)=bytes.split_at(bytes.len()-4);if crc32(body)!=u32::from_le_bytes(crc.try_into().unwrap()){return Err(SaveError::ChecksumMismatch);}
    let end=body.len()-12;if &body[end+8..]!=b"EYF1"{return Err(SaveError::CorruptChunk);}
    let size=u32::from_le_bytes(body[end..end+4].try_into().unwrap())as usize;
    if !(14..=14+64*114).contains(&size){return Err(SaveError::CorruptChunk);}
    let start=end.checked_sub(size).filter(|&x|x>=8).ok_or(SaveError::CorruptChunk)?;
    let mut base=body[..start].to_vec();base[4..8].copy_from_slice(&body[end+4..end+8]);
    if base.len()<12{return Err(SaveError::CorruptChunk);}
    // Inner byte stream already contains its checksum to be checked by
    // the existing decoder; restored header makes it byte-identical.
    Ok((base,&body[start..end]))
}
struct Reader<'a>{b:&'a[u8],i:usize}
impl<'a> Reader<'a>{
    fn take<const N:usize>(&mut self)->Result<[u8;N],SaveError>{let end=self.i.checked_add(N).ok_or(SaveError::CorruptChunk)?;let got=self.b.get(self.i..end).ok_or(SaveError::Truncated)?;self.i=end;Ok(got.try_into().unwrap())}
    fn triple(&mut self)->Result<[f64;3],SaveError>{Ok([f64::from_le_bytes(self.take()?),f64::from_le_bytes(self.take()?),f64::from_le_bytes(self.take()?)])}
}
pub(crate) fn restore(game:&mut SaveGame,payload:&[u8])->Result<(),SaveError>{
    let mut r=Reader{b:payload,i:0};if &r.take::<4>()?!=b"EYE1"{return Err(SaveError::CorruptChunk);}
    let counter=u64::from_le_bytes(r.take()?);let count=u16::from_le_bytes(r.take()?)as usize;
    if counter==0||count>64{return Err(SaveError::CorruptChunk);}
    let (seed,state)=if game.dimension==Dimension::Overworld{(game.world.seed,&mut game.endgame)}
        else{let d=game.others.iter_mut().find(|d|d.dimension==Dimension::Overworld).ok_or(SaveError::CorruptChunk)?;(d.world.seed,&mut d.endgame)};
    if count!=state.projectiles.iter().filter(|p|p.kind==ProjectileKind::Eye).count(){return Err(SaveError::CorruptChunk);}
    let mut seen=std::collections::HashSet::new();let mut ord=std::collections::HashSet::new();
    for _ in 0..count{
        let i=u16::from_le_bytes(r.take()?)as usize;
        if !seen.insert(i){return Err(SaveError::CorruptChunk);}
        let p=state.projectiles.get_mut(i).ok_or(SaveError::CorruptChunk)?;
        if p.kind!=ProjectileKind::Eye{return Err(SaveError::CorruptChunk);}
        match r.take::<1>()?[0]{0=>continue,1=>{},_=>return Err(SaveError::CorruptChunk)}
        let ordinal=u64::from_le_bytes(r.take()?);
        let survives=match r.take::<1>()?[0]{0=>false,1=>true,_=>return Err(SaveError::CorruptChunk)};
        let life=r.take::<1>()?[0];let phase=f32::from_le_bytes(r.take()?);
        let target=r.triple()?;let exact_pos=r.triple()?;let velocity_tick=r.triple()?;
        let n=r.take::<1>()?[0]as usize;if n>crate::item::ITEM_NAME_BYTES{return Err(SaveError::CorruptChunk);}
        let end=r.i.checked_add(n).ok_or(SaveError::CorruptChunk)?;let text=std::str::from_utf8(r.b.get(r.i..end).ok_or(SaveError::Truncated)?).map_err(|_|SaveError::CorruptChunk)?;r.i=end;
        let name=if n==0{None}else{let name=crate::item::ItemName::new(text).ok_or(SaveError::CorruptChunk)?;if name.as_str()!=text{return Err(SaveError::CorruptChunk);}Some(name)};
        let f=Flight{target,exact_pos,velocity_tick,life,phase,survives,ordinal,name};
        if !ord.insert(ordinal)||!valid(p,f,seed,counter){return Err(SaveError::CorruptChunk);}
        p.eye_flight=Some(f);
    }
    if r.i!=payload.len(){return Err(SaveError::CorruptChunk);}
    state.eye_counter=counter;game.versao=VERSION;Ok(())
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::{item::{ItemRegistry,ItemStack,ITEM_EYE_OF_ENDER,ItemName},world::World,save::{SaveExtras,game_to_bytes_extras,game_from_bytes}};
    use std::collections::HashMap;
    fn eye()->ItemStack{let mut s=ItemStack::new(&ItemRegistry::new(),ITEM_EYE_OF_ENDER,3);s.name=ItemName::new("Meu olho");s}
    #[test]
    fn roll_five_buckets_and_flight(){
        for group in 0..1024u64{assert_eq!((0..5).filter(|i|survives_roll(group*5+i)==Some(false)).count(),1);}
        assert_eq!(survives_roll(u64::MAX),None);assert_eq!(u64::MAX%5,0);
        let mut counter=0;let mut broken=0;
        for _ in 0..100_000{broken+=usize::from(!roll(81,&mut counter).unwrap().1);}
        assert!((19_600..=20_400).contains(&broken));assert!(counter>=100_000);
        let mut counter=0;let mut p=launch(81,&mut counter,Vec3::new(0.,100.,0.),IVec3::new(100,40,0),eye()).unwrap();
        let f=p.eye_flight.unwrap();assert_eq!(f.target,[12.,108.,0.]);assert_eq!(p.vel,Vec3::ZERO);
        assert_eq!(step(&mut p,0.05,true),Some(Step::Flying));let f=p.eye_flight.unwrap();
        assert_eq!(f.exact_pos,[0.,100.,0.]);assert!((f.velocity_tick[0]-0.03).abs()<1e-10);assert_eq!(f.life,1);
        for _ in 1..80{assert_eq!(step(&mut p,0.05,true),Some(Step::Flying));}
        assert_eq!(p.eye_flight.unwrap().life,80);
        let expected=if p.eye_flight.unwrap().survives{Step::Drop}else{Step::Break};
        assert_eq!(step(&mut p,0.05,true),Some(expected));assert_eq!(p.eye_flight.unwrap().life,81);assert_eq!(step(&mut p,0.05,true),Some(Step::Expired));
        let near=launch(81,&mut counter,Vec3::new(0.,100.,0.),IVec3::new(7,40,0),eye()).unwrap();
        assert_eq!(near.eye_flight.unwrap().target,[7.,40.,0.]);
        println!("EYE_ROLL_FLIGHT_OK groups=1024 reject_max=1 sample=100000 broken={broken} far12_y8=1 near_exact=1 life81=1");
    }
    fn bytes(world:&World,end:&EndgameState)->Vec<u8>{
        let furnaces=HashMap::new();let chests=HashMap::new();let buttons=HashMap::new();let enchanting=HashMap::new();let anvils=HashMap::new();
        let extra=SaveExtras{furnaces:&furnaces,chests:&chests,button_timers:&buttons,enchanting:&enchanting,anvils:&anvils,tech:None,village:None,endgame:Some(end),structures:None,brewing:None,wither:None,beacons:None};
        game_to_bytes_extras(world,None,&extra)
    }
    #[test]
    fn v116_preserves_old_flight_and_roll_and_name(){
        let world=World::new(81);let mut end=EndgameState::default();
        let mut legacy=Projectile::new(ProjectileKind::Eye,Vec3::new(2.,100.,2.),Vec3::new(1.,2.,0.),0.);legacy.egg_roll=11;legacy.recoverable=true;
        end.projectiles.push(legacy);let old=bytes(&world,&end);assert_eq!(save_version_of(&old),Some(78));
        let loaded=game_from_bytes(&old).unwrap();assert_eq!(loaded.endgame.projectiles,[legacy]);assert_eq!(loaded.endgame.eye_counter,0);
        let mut p=launch(world.seed,&mut end.eye_counter,Vec3::new(1.,100.,2.),IVec3::new(100,40,2),eye()).unwrap();
        step(&mut p,0.075,true);end.projectiles.push(p);
        let v=bytes(&world,&end);assert_eq!(save_version_of(&v),Some(VERSION));
        let (inner,_)=split(&v).unwrap();
        let mut bare=end.clone();bare.eye_counter=0;bare.projectiles[1].eye_flight=None;
        assert_eq!(bytes(&world,&bare),inner);
        let mut g=game_from_bytes(&v).unwrap();assert_eq!(g.endgame.projectiles,end.projectiles);assert_eq!(g.endgame.eye_counter,end.eye_counter);
        let same=bytes(&g.world,&g.endgame);assert_eq!(same,v);g=game_from_bytes(&same).unwrap();
        assert_eq!(g.endgame.projectiles[1].eye_flight.unwrap().name.unwrap().as_str(),"Meu olho");
        let ordinal=g.endgame.eye_counter;g.endgame.projectiles.remove(1);
        let next=launch(g.world.seed,&mut g.endgame.eye_counter,Vec3::new(1.,100.,2.),IVec3::new(100,40,2),eye()).unwrap();
        assert!(next.eye_flight.unwrap().ordinal>ordinal);
        g.endgame.projectiles.push(next);
        let serial=g.endgame.eye_counter;g.endgame.projectiles.clear();
        let settled=bytes(&g.world,&g.endgame);assert_eq!(save_version_of(&settled),Some(VERSION));
        let settled=game_from_bytes(&settled).unwrap();assert!(settled.endgame.projectiles.is_empty());assert_eq!(settled.endgame.eye_counter,serial);
        let bad=mutate(v.clone(),|data,offset|data[offset+28]=2);assert!(game_from_bytes(&bad).is_err());
        println!("EYE_V116_OK prior78=1 inner_exact=1 legacy=1 named=1 reopens=2 new_roll=1 corrupt_refused=1");
    }
    fn mutate(mut data:Vec<u8>,f:impl Fn(&mut Vec<u8>,usize))->Vec<u8>{
        let end=data.len()-16;let n=u32::from_le_bytes(data[end..end+4].try_into().unwrap())as usize;let at=end-n;f(&mut data,at);
        let crc=crc32(&data[..data.len()-4]);let i=data.len()-4;data[i..].copy_from_slice(&crc.to_le_bytes());data
    }
    #[cfg(feature="qa-redstone-block")]
    #[test]
    fn eye_v116_and_v111_coexist(){
        let mut world=World::new(91);let at=IVec3::new(8,150,8);
        world.set_block(at,crate::block::REDSTONE_BLOCK);
        let mut state=EndgameState::default();
        let p=launch(world.seed,&mut state.eye_counter,Vec3::new(0.,100.,0.),IVec3::new(100,40,0),eye()).unwrap();
        state.projectiles.push(p);let both=bytes(&world,&state);let(inner,_)=split(&both).unwrap();assert_eq!(save_version_of(&inner),Some(111));
        let got=game_from_bytes(&both).unwrap();assert_eq!(got.world.get_block(at),crate::block::REDSTONE_BLOCK);
        assert_eq!(got.endgame.projectiles,state.projectiles);assert_eq!(got.endgame.eye_counter,state.eye_counter);
        assert_eq!(bytes(&got.world,&got.endgame),both);
        println!("EYE_V116_V111_OK inner111=1 block=1 flight=1 counter=1 exact=1");
    }
    #[test]
    fn terminal_cap_retains_one_surviving_eye(){
        let mut counter=0;let mut p=loop{let p=launch(81,&mut counter,Vec3::new(0.,100.,0.),IVec3::new(100,40,0),eye()).unwrap();if p.eye_flight.unwrap().survives{break p;}};
        for _ in 0..80{assert_eq!(step(&mut p,0.05,true),Some(Step::Flying));}
        let before=p;for _ in 0..20{assert_eq!(step(&mut p,0.05,false),Some(Step::Flying));}
        assert_eq!(before,p);assert_eq!(step(&mut p,0.05,true),Some(Step::Drop));
        println!("EYE_CAP_OK deferred=20 preserved=1 released=1");
    }
}
