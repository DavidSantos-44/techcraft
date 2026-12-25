//! A bounded independent ZCR1 extension around the existing ALZ1
//! resident certificate. No change to old bytes outside active cures.
use super::*;
use crate::{aldeia_zumbi::infectado,resident_cure::Clock};
pub(super) const VERSION:u32=u32::from_le_bytes(*b"ZCR1");
const FOOT:&[u8;4]=b"ZCRF";
const CAP:usize=4096;
pub(super) fn wrap(mut b:Vec<u8>,world:&World,extras:&SaveExtras,others:&[(&World,&SaveExtras)])->Vec<u8>{
    if b.is_empty(){return b;}
    let mut rows=Vec::new();
    for (w,e) in std::iter::once((world,extras)).chain(others.iter().copied()){
        for m in e.village.iter().flat_map(|v|v.mobs){
            let Some(clock)=m.resident_cure else{continue;};
            if m.health<=0.{continue;}
            if w.dimension!=Dimension::Overworld||!infectado(m)||rows.len()>=CAP{return Vec::new();}
            rows.push((m.id,clock.ticks(),clock.strength_ticks(),clock.rng()));
        }
    }
    if rows.is_empty(){return b;}
    if save_version_of(&b)!=Some(aldeia::VERSAO){return Vec::new();}
    rows.sort_unstable();if rows.windows(2).any(|v|v[0].0==v[1].0){return Vec::new();}
    b.truncate(b.len()-4);let count=rows.len()as u32;
    for (id,tick,boost,rng)in rows{b.extend(id.to_le_bytes());b.extend(tick.to_le_bytes());b.extend(boost.to_le_bytes());b.extend(rng.to_le_bytes());}
    b.extend(count.to_le_bytes());b.extend(FOOT);b[4..8].copy_from_slice(&VERSION.to_le_bytes());b.extend(crc32(&b).to_le_bytes());b
}
pub(super) fn open(bytes:&[u8])->Result<SaveGame,SaveError>{
    let err=||SaveError::CorruptChunk;
    if bytes.len()<8+20+8+4||save_version_of(bytes)!=Some(VERSION){return Err(err());}
    let end=bytes.len()-4;if crc32(&bytes[..end]).to_le_bytes()!=bytes[end..]{return Err(SaveError::ChecksumMismatch);}
    let f=end-8;if &bytes[f+4..end]!=FOOT{return Err(err());}
    let count=u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;
    if count==0||count>CAP{return Err(err());}
    let start=f.checked_sub(count*20).filter(|&p|p>=8).ok_or_else(err)?;
    let mut base=bytes[..start].to_vec();base[4..8].copy_from_slice(&aldeia::VERSAO.to_le_bytes());base.extend(crc32(&base).to_le_bytes());
    let mut game=game_from_bytes(&base)?;
    let (_,mobs)=std::iter::once((&game.world,&mut game.village_mobs)).chain(game.others.iter_mut().map(|d|(&d.world,&mut d.village_mobs))).find(|(w,_)|w.dimension==Dimension::Overworld).ok_or_else(err)?;
    let mut prev=None;
    for row in bytes[start..f].chunks_exact(20){
        let id=u64::from_le_bytes(row[..8].try_into().unwrap());if prev.is_some_and(|n|n>=id){return Err(err());}prev=Some(id);
        let clock=Clock::from_parts(u16::from_le_bytes(row[8..10].try_into().unwrap()),u16::from_le_bytes(row[10..12].try_into().unwrap()),u64::from_le_bytes(row[12..20].try_into().unwrap())).ok_or_else(err)?;
        let mut candidates=mobs.iter_mut().filter(|m|m.id==id);
        let m=candidates.next().filter(|m|m.health>0.&&infectado(m)&&m.resident_cure.is_none()).ok_or_else(err)?;
        if candidates.next().is_some(){return Err(err());}
        m.resident_cure=Some(clock);
        m.effects.remove(crate::alchemy::EffectKind::Weakness);
        if clock.strength_ticks()>0{m.effects.apply(crate::alchemy::EffectKind::Strength,0,f32::from(clock.strength_ticks())/20.);}

    }
    game.versao=VERSION;Ok(game)
}
#[cfg(test)]
#[test]
fn resident_cure_archive_actual_alz1_and_inactive_dimension(){
    let p=IVec3::new(5,150,8);let mut w=World::new(73);
    let mut m=Mob::new(MobKind::ZombieVillager,Vec3::new(5.5,150.,8.5),99);
    m.villager=Some(crate::village::VillagerData::new(Some(crate::village::Profession::Farmer),p,p,p,p));
    m.home_center=Some(p);w.set_block_quiet(p,crate::block::AIR);
    let state=VillageState::default();
    let(f,c,t,e,a)=(Default::default(),Default::default(),Default::default(),Default::default(),Default::default());
    let ex=|mobs|SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:None,
        village:Some(VillageSave{state:&state,mobs}),endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let old=m.clone();let legacy=game_to_bytes_dimensions(73,&w,None,&ex(std::slice::from_ref(&old)),&[]);
    assert_eq!(save_version_of(&legacy),Some(aldeia::VERSAO));m.resident_cure=Clock::from_parts(2177,3000,0x5423abcd);
    let bytes=game_to_bytes_dimensions(73,&w,None,&ex(std::slice::from_ref(&m)),&[]);
    assert_eq!(save_version_of(&bytes),Some(VERSION));
    let loaded=game_from_bytes(&bytes).unwrap();assert_eq!(loaded.village_mobs[0].resident_cure.unwrap().ticks(),2177);assert_eq!(loaded.village_mobs[0].resident_cure.unwrap().rng(),0x5423abcd);assert!(loaded.village_mobs[0].effects.has(crate::alchemy::EffectKind::Strength));
    let n=World::new_dimension(73,Dimension::Infernal);
    let inactive=ex(std::slice::from_ref(&m));let mut active=ex(&[]);active.village=None;
    let multi=game_to_bytes_dimensions(73,&n,None,&active,&[(&w,&inactive)]);
    let g=game_from_bytes(&multi).unwrap();assert_eq!(g.others[0].village_mobs[0].resident_cure.unwrap().ticks(),2177);
    assert_eq!(g.others[0].village_mobs[0].home_center,Some(p));
    // Missing/forged identity or illegal count, with a valid outer CRC.
    for (at,value) in [(bytes.len()-32,100u8),(bytes.len()-12,0u8),(bytes.len()-23,0xffu8)]{
        let mut bad=bytes.clone();bad[at]=value;let end=bad.len()-4;let crc=crc32(&bad[..end]);bad[end..].copy_from_slice(&crc.to_le_bytes());
        assert!(game_from_bytes(&bad).is_err());
    }
    if let Some(path)=std::env::var_os("TECHCRAFT_RESIDENT_CURE_OUT"){std::fs::write(path,&bytes).unwrap();}
    println!("RESIDENT_CURE_ARCHIVE_OK ticks=2177 inactive=1 legacy_alz1=1 crc_valid_forgeries=3 home_preserved=1");
}
