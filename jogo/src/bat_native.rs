//! Private native bat room. No global spawn or farm/cat/equine identity.
use crate::{math::{Vec3,IVec3},mobs::{Mob,MobKind},world::World,save,dimension::Dimension,vehicle};
pub const SEED:u64=910161;
pub const SLUG:&str="qa-morcego-nativo";
pub const NAME:&str="QA Morcego Nativo";
pub const ID:u64=91016101;
pub const ROOT_MARK:&str="qa-bat-root.txt";
pub const ROOM_MARK:&str="qa-bat-world.txt";
pub const ROOT_BYTES:&[u8]=b"TECHCRAFT BAT QA ROOT 1\n";
pub const ROOM_BYTES:&[u8]=b"TECHCRAFT BAT QA ROOM 1\n";
const MAGIC:&[u8]=b"BTQ1";
const MAX:usize=64*1024*1024;
const ROW:usize=25;
pub fn roost(world:&World,anchor:IVec3)->Option<Mob>{
    let pos=Vec3::new(anchor.x as f32+0.5,anchor.y as f32-0.9,anchor.z as f32+0.5);
    if !world.is_resident(anchor)||!world.is_solid(anchor)||vehicle::blocked(world,vehicle::body(pos,0.25,0.9),true){return None;}
    let mut mob=Mob::new(MobKind::Bat,pos,ID);mob.bat_roosting=true;Some(mob)
}
pub(crate) fn step(m:&mut Mob,w:&World,player:Vec3,targetable:bool,dt:f32){
    if !dt.is_finite()||dt<=0.||!vehicle::finite(player)||!w.is_resident(m.pos.block_pos()){return;}
    let anchor=(m.pos+Vec3::new(0.,0.92,0.)).block_pos();
    let support=w.is_resident(anchor)&&w.is_solid(anchor);
    let disturbed=targetable&&(m.pos-player).length()<5.;
    let waking=m.bat_roosting;
    if waking&&support&&!disturbed&&m.hurt_timer<=0.{return;}
    m.bat_roosting=false;
    let dir=if waking{Vec3::new(0.,-1.,0.)}else{
        let t=m.age;
        let heading=t+0.83*(3.7*t).sin()+0.24*(9.3*t).sin();
        Vec3::new(heading.cos(),0.46*(2.7*t).sin()+0.21*(6.1*t).sin(),heading.sin())
    };
    let next=m.pos+dir*(1.7*dt.min(0.05));
    if !vehicle::blocked(w,vehicle::body(next,0.25,0.9),true){m.pos=next;if !waking{m.yaw=(-dir.x).atan2(-dir.z);}}
    if !disturbed&&w.is_resident(anchor)&&w.is_solid(anchor)&&m.age%1.<dt{
        if let Some(r)=roost(w,anchor){if (r.pos-m.pos).length()<0.35 {m.pos=r.pos;m.bat_roosting=true;}}
    }
}
fn valid(m:&Mob)->bool{
    m.kind==MobKind::Bat&&m.id==ID&&vehicle::finite(m.pos)&&m.pos.x.abs()<30_000_000.
        &&m.pos.z.abs()<30_000_000.&&(0.0..crate::chunk::WORLD_HEIGHT as f32).contains(&m.pos.y)
        &&m.age.is_finite()&&m.age>=0.&&m.health.is_finite()&&m.health>0.&&m.health<=6.&&m.yaw.is_finite()&&m.eco_id.is_none()
        &&m.leash.is_none()&&!m.farm_kept&&m.effects.is_empty()
}
fn checked_game(base:&[u8])->Result<save::SaveGame,String>{
    let g=save::game_from_bytes(base).map_err(|e|e.to_string())?;
    if g.base_seed!=SEED||g.world.seed!=SEED||g.dimension!=Dimension::Overworld||g.player.is_none()||g.village_mobs.iter().any(|m|m.id==ID)
        ||g.world.farm_records().iter().any(|m|m.id==ID)
        ||g.world.squid_records().iter().any(|m|m.id==ID)||g.world.wolf_records().iter().any(|m|m.id==ID)
        ||g.world.armadillo_records().iter().any(|m|m.id==ID)||g.world.witch_records().iter().any(|m|m.id==ID)
        ||g.world.slime_records().iter().any(|m|m.id==ID)||g.world.husk_records().iter().any(|m|m.id==ID)
        ||g.world.cave_spider_records().iter().any(|m|m.id==ID)||g.world.stray_records().iter().any(|m|m.body.id==ID){return Err("BTQ1 foreign scene".into());}
    Ok(g)
}
pub fn seal(base:&[u8],bat:Option<&Mob>)->Result<Vec<u8>,String>{
    checked_game(base)?;
    if base.len()>MAX||bat.is_some_and(|m|!valid(m)){return Err("BTQ1 malformed record".into());}
    let mut out=Vec::with_capacity(9+base.len()+ROW+64);
    out.extend_from_slice(MAGIC);out.extend_from_slice(&(base.len()as u32).to_le_bytes());out.push(u8::from(bat.is_some()));
    out.extend_from_slice(base);
    if let Some(m)=bat{for b in [m.pos.x,m.pos.y,m.pos.z,m.yaw,m.health,m.age]{out.extend_from_slice(&b.to_le_bytes());} out.push(u8::from(m.bat_roosting));}
    out.extend_from_slice(crate::updater::sha256_hex(&out).as_bytes());Ok(out)
}
pub fn open(raw:&[u8])->Result<(save::SaveGame,Option<Mob>),String>{
    if raw.len()<73||!raw.starts_with(MAGIC){return Err("BTQ1 signature".into());}
    let n=u32::from_le_bytes(raw[4..8].try_into().unwrap())as usize;
    let c=raw[8] as usize;
    if n>MAX||c>1||9+n+ROW*c+64!=raw.len(){return Err("BTQ1 extent".into());}
    let end=raw.len()-64;if crate::updater::sha256_hex(&raw[..end]).as_bytes()!=&raw[end..]{return Err("BTQ1 hash".into());}
    let g=checked_game(&raw[9..9+n])?;
    let bat=if c==1{
        let row=&raw[9+n..end];let f=|i:usize|f32::from_le_bytes(row[i..i+4].try_into().unwrap());
        let mut m=Mob::new(MobKind::Bat,Vec3::new(f(0),f(4),f(8)),ID);m.yaw=f(12);m.health=f(16);m.age=f(20);
        if row[24]>1||!m.age.is_finite()||m.age<0.{return Err("BTQ1 invalid pose".into());}
        m.bat_roosting=row[24]==1;if !valid(&m){return Err("BTQ1 invalid record".into());}Some(m)
    }else{None};Ok((g,bat))
}
