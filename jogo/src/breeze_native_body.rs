//! Verified resident identity and base loot only. No Brain, movement,
//! wind projectile, natural spawn, or visual registration. Evidence from
//! earlier c39888549 / 09a4fd1a authored Java1.21.1 fact audit.
use crate::{dimension::Dimension,math::Vec3,mobs::{Mob,MobKind},save,vehicle};
pub const MAX_HEALTH:f32=30.;
pub const WIDTH:f32=0.6;
pub const HEIGHT:f32=1.77;
pub const EYE_HEIGHT:f32=1.3452;
pub const MOVE_ATTRIBUTE:f32=0.63;
pub const FOLLOW_RANGE:f32=24.;
pub const ATTACK_ATTRIBUTE:f32=3.;
pub const XP:u32=10;
pub const SEED:u64=910165;
pub const ID:u64=91016501;
pub const SLUG:&str="qa-brisa-nativa";
pub const NAME:&str="QA Brisa Nativa";
pub const ROOT_MARK:&str="qa-breeze-body-root.txt";
pub const ROOM_MARK:&str="qa-breeze-body-world.txt";
pub const ROOT_BYTES:&[u8]=b"TECHCRAFT BREEZE BODY ROOT 1\n";
pub const ROOM_BYTES:&[u8]=b"TECHCRAFT BREEZE BODY WORLD 1\n";
const MAGIC:&[u8]=b"BRQ1";const MAX:usize=64*1024*1024;const ROW:usize=10*4+8;
// Select a known engine RNG witness for each base-count outcome. This
// is test setup, not Java UUID/RNG or a gameplay spawn probability.
pub fn prepared(pos:Vec3,wanted:Option<u8>)->Mob{
    let mut m=Mob::new(MobKind::Breeze,pos,ID);
    if let Some(wanted)=wanted{
        let rng=(1u64..100).find(|&seed|{
            let mut x=seed;x^=x>>12;x^=x<<25;x^=x>>27;
            1+(x.wrapping_mul(0x2545_F491_4F6C_DD1D)&1)as u8==wanted
        }).expect("1 or2 fixture draw");
        assert!(m.set_breeze_rng(rng));
    }
    m
}
fn valid(m:&Mob)->bool{
    m.kind==MobKind::Breeze&&m.id==ID&&vehicle::finite(m.pos)&&vehicle::finite(m.vel)
        &&m.pos.x.abs()<30_000_000.&&m.pos.z.abs()<30_000_000.&&(0.0..crate::chunk::WORLD_HEIGHT as f32).contains(&m.pos.y)
        &&m.health.is_finite()&&(0.0..=MAX_HEALTH).contains(&m.health)&&m.health>0.
        &&m.yaw.is_finite()&&m.age.is_finite()&&m.age>=0.&&m.hurt_timer.is_finite()&&m.hurt_timer>=0.
        &&m.eco_id.is_none()&&m.leash.is_none()&&!m.farm_kept&&m.effects.is_empty()
        &&m.breeze_rng().is_some_and(|r|r!=0)
}
fn checked_game(base:&[u8])->Result<save::SaveGame,String>{
    let g=save::game_from_bytes(base).map_err(|e|e.to_string())?;
    if g.base_seed!=SEED||g.world.seed!=SEED||g.dimension!=Dimension::Overworld||g.player.is_none()||g.village_mobs.iter().any(|m|m.id==ID)
        ||g.world.farm_records().iter().any(|m|m.id==ID)
        ||g.world.squid_records().iter().any(|m|m.id==ID)||g.world.wolf_records().iter().any(|m|m.id==ID)
        ||g.world.armadillo_records().iter().any(|m|m.id==ID)||g.world.witch_records().iter().any(|m|m.id==ID)
        ||g.world.slime_records().iter().any(|m|m.id==ID)||g.world.husk_records().iter().any(|m|m.id==ID)
        ||g.world.cave_spider_records().iter().any(|m|m.id==ID)||g.world.stray_records().iter().any(|m|m.body.id==ID){return Err("BRQ1 foreign scene".into());}
    Ok(g)
}
pub fn seal(base:&[u8],body:Option<&Mob>)->Result<Vec<u8>,String>{
    checked_game(base)?;
    if base.len()>MAX||body.is_some_and(|m|!valid(m)){return Err("BRQ1 malformed record".into());}
    let mut out=Vec::with_capacity(9+base.len()+ROW+64);
    out.extend_from_slice(MAGIC);out.extend_from_slice(&(base.len()as u32).to_le_bytes());out.push(u8::from(body.is_some()));out.extend_from_slice(base);
    if let Some(m)=body{
        for f in [m.pos.x,m.pos.y,m.pos.z,m.vel.x,m.vel.y,m.vel.z,m.yaw,m.health,m.age,m.hurt_timer]{out.extend_from_slice(&f.to_le_bytes());}
        out.extend_from_slice(&m.breeze_rng().unwrap().to_le_bytes());
    }
    out.extend_from_slice(crate::updater::sha256_hex(&out).as_bytes());Ok(out)
}
pub fn open(raw:&[u8])->Result<(save::SaveGame,Option<Mob>),String>{
    if raw.len()<73||!raw.starts_with(MAGIC){return Err("BRQ1 signature".into());}
    let n=u32::from_le_bytes(raw[4..8].try_into().unwrap())as usize;let c=raw[8] as usize;
    if n>MAX||c>1||9+n+ROW*c+64!=raw.len(){return Err("BRQ1 extent".into());}
    let end=raw.len()-64;if crate::updater::sha256_hex(&raw[..end]).as_bytes()!=&raw[end..]{return Err("BRQ1 hash".into());}
    let g=checked_game(&raw[9..9+n])?;
    let body=if c==1{
        let row=&raw[9+n..end];let f=|i:usize|f32::from_le_bytes(row[i..i+4].try_into().unwrap());
        let mut m=Mob::new(MobKind::Breeze,Vec3::new(f(0),f(4),f(8)),ID);m.vel=Vec3::new(f(12),f(16),f(20));
        m.yaw=f(24);m.health=f(28);m.age=f(32);m.hurt_timer=f(36);
        if !m.set_breeze_rng(u64::from_le_bytes(row[40..48].try_into().unwrap()))||!valid(&m){return Err("BRQ1 invalid record".into());}
        Some(m)
    }else{None};Ok((g,body))
}
