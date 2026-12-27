//! PGE1 physical embedded arrow state. Exact SPB1 ammunition/flight
//! remains the inner; no new item drop or duplicated actor on cold open.
use super::*;
use crate::{endgame::Projectile,horse::embedded_arrow::EmbeddedArrow,block::BlockId};
pub(super) const VERSION:u32=u32::from_le_bytes(*b"PGE1");
const FOOT:&[u8;4]=b"PGEF";const MAX:usize=1024;const ROW:usize=4+12+2+2+1+36;
fn err()->SaveError{SaveError::CorruptChunk}
fn witness(p:&Projectile)->[u32;9]{[p.pos.x,p.pos.y,p.pos.z,p.vel.x,p.vel.y,p.vel.z,p.damage,p.age,p.lifetime].map(f32::to_bits)}
pub(super) fn wrap(mut base:Vec<u8>,world:&World,extras:&SaveExtras<'_>,others:&[(&World,&SaveExtras<'_>)])->Vec<u8>{
    if base.is_empty(){return base}
    let mut rows=Vec::new();
    for(w,e)in std::iter::once((world,extras)).chain(others.iter().copied()){
        let Some(s)=e.endgame else{continue};
        for(i,p)in s.projectiles.iter().enumerate(){if let Some(g)=p.player_gear_ground{
            if w.seed!=956||w.dimension!=Dimension::Overworld||i>=MAX||!g.fits(p,w)||p.age>=p.lifetime{return Vec::new()}
            rows.push((i as u32,*p,g));
        }}
    }
    if rows.is_empty(){return base}
    if rows.len()>MAX||rows.windows(2).any(|r|r[0].0>=r[1].0){return Vec::new()}
    let Some(inner)=save_version_of(&base).filter(|v|*v==player_gear_arrow_profile::VERSION)else{return Vec::new()};
    let mut payload=Vec::new();payload.extend((rows.len()as u32).to_le_bytes());
    for(i,p,g)in rows{payload.extend(i.to_le_bytes());for n in [g.block.x,g.block.y,g.block.z]{payload.extend(n.to_le_bytes());}
        payload.extend(g.state.0.to_le_bytes());payload.extend(g.life.to_le_bytes());payload.push(g.shake);
        for n in witness(&p){payload.extend(n.to_le_bytes());}}
    base.truncate(base.len()-4);base.extend(&payload);base.extend((payload.len()as u32).to_le_bytes());base.extend(inner.to_le_bytes());base.extend(FOOT);
    base[4..8].copy_from_slice(&VERSION.to_le_bytes());base.extend(crc32(&base).to_le_bytes());
    if game_from_bytes(&base).is_err(){return Vec::new()}base
}
pub(super) fn open(bytes:&[u8])->Result<SaveGame,SaveError>{
    if bytes.len()<24||save_version_of(bytes)!=Some(VERSION){return Err(err())}
    let end=bytes.len()-4;if crc32(&bytes[..end]).to_le_bytes()!=bytes[end..]{return Err(SaveError::ChecksumMismatch)}
    let f=end-12;if &bytes[f+8..end]!=FOOT{return Err(err())}
    let n=u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;let inner=u32::from_le_bytes(bytes[f+4..f+8].try_into().unwrap());
    if n>4+MAX*ROW||inner!=player_gear_arrow_profile::VERSION{return Err(err())}
    let start=f.checked_sub(n).filter(|&v|v>=8).ok_or_else(err)?;
    let mut base=bytes[..start].to_vec();base[4..8].copy_from_slice(&inner.to_le_bytes());base.extend(crc32(&base).to_le_bytes());
    let mut game=game_from_bytes(&base)?;
    if game.base_seed!=956||game.dimension!=Dimension::Overworld||game.world.seed!=956{return Err(err())}
    let mut r=Reader{data:&bytes[start..f],at:0};let count=r.u32()?as usize;if count==0||count>MAX||n!=4+count*ROW{return Err(err())}
    let mut prev=None;
    for _ in 0..count{
        let i=r.u32()?as usize;if i>=MAX||prev.is_some_and(|v|v>=i){return Err(err())}prev=Some(i);
        let block=IVec3::new(r.i32()?,r.i32()?,r.i32()?);let state=BlockId(r.u16()?);let life=r.u16()?;let shake=r.u8()?;
        let mut w=[0;9];for v in &mut w{*v=r.u32()?;}
        let g=EmbeddedArrow{block,state,life,shake,potion_ticks:0};let p=game.endgame.projectiles.get_mut(i).ok_or_else(err)?;
        if p.player_gear_ground.is_some()||w!=witness(p)||!g.fits(p,&game.world)||p.age>=p.lifetime{return Err(err())}
        p.player_gear_ground=Some(g);
    }
    if r.at!=n{return Err(err())}game.versao=VERSION;Ok(game)
}
#[test]
fn skeleton_trap_embedded_arrow_profile_cold_exact_spb_inner(){
    use crate::{horse::{player_gear_arrow::shot,skeleton_equipment::Levels},math::Vec3,item::{ItemRegistry,ItemStack,ITEM_ARROW}};
    let items=ItemRegistry::new();let p=Vec3::new(8.5,230.,8.5);let mut w=World::new(956);
    w.insert_chunk(crate::chunk::Chunk::new(crate::chunk::ChunkPos::new(0,0)));
    for x in 4..15{for z in 4..15{for y in 225..235{w.set_block_quiet(IVec3::new(x,y,z),if y==225||x==10{crate::block::STONE}else{crate::block::AIR});}}}
    let mut arrow=shot(p,Vec3::new(1.,0.,0.),Vec3::ZERO,true,20,Levels::default(),ItemStack::new(&items,ITEM_ARROW,1),false,55,||0.5).unwrap();
    assert_eq!(crate::bow::step_player_arrow(&mut arrow,&w,&[],0.05),crate::bow::ArrowEvent::Flying);
    arrow.player_gear_ground.as_mut().unwrap().life=77;arrow.player_gear_ground.as_mut().unwrap().shake=2;
    let mut state=EndgameState::default();state.projectiles.push(arrow);let player=PlayerSave::new(p,0.,0.,p,SurvivalState::new());
    let(f,c,t,e,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
    let encode=|state:&EndgameState|{let ex=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:None,village:None,endgame:Some(state),structures:None,brewing:None,wither:None,beacons:None};game_to_bytes_dimensions(956,&w,Some(&player),&ex,&[])};
    let bytes=encode(&state);assert_eq!(save_version_of(&bytes),Some(VERSION));let g=game_from_bytes(&bytes).unwrap();assert_eq!(g.endgame.projectiles,state.projectiles);
    let end=bytes.len()-4;let foot=end-12;let start=foot-u32::from_le_bytes(bytes[foot..foot+4].try_into().unwrap())as usize;
    let mut bare=bytes[..start].to_vec();bare[4..8].copy_from_slice(&bytes[foot+4..foot+8]);bare.extend(crc32(&bare).to_le_bytes());
    let mut legacy=state.clone();legacy.projectiles[0].player_gear_ground=None;assert_eq!(bare,encode(&legacy));
    for(at,val)in[(start+4,1),(start+20,0),(start+23,255),(start+24,255)]{
        let mut bad=bytes.clone();bad[at]=val;let sum=crc32(&bad[..end]).to_le_bytes();bad[end..].copy_from_slice(&sum);assert!(game_from_bytes(&bad).is_err(),"malformed {at}");
    }
    if let Some(path)=std::env::var_os("TECHCRAFT_PGE_WITNESS"){std::fs::write(path,&bytes).unwrap();}
    let tipped=crate::tipped_arrow::item_for_key("slowness").unwrap();
    let mut potion=shot(p,Vec3::new(1.,0.,0.),Vec3::ZERO,true,20,Levels::default(),ItemStack::new(&items,tipped,1),false,56,||0.5).unwrap();
    assert_eq!(crate::bow::step_player_arrow(&mut potion,&w,&[],0.05),crate::bow::ArrowEvent::Flying);
    potion.player_gear_ground.as_mut().unwrap().life=777;potion.player_gear_ground.as_mut().unwrap().potion_ticks=599;
    let mut tipped_state=EndgameState::default();tipped_state.projectiles.push(potion);
    let g=game_from_bytes(&encode(&tipped_state)).unwrap();let cold=g.endgame.projectiles[0];
    assert_eq!(cold.player_gear_ground.unwrap().life,777);assert_eq!(cold.player_gear_ground.unwrap().potion_ticks,0);
    assert_eq!(cold.arrow_effect,potion.arrow_effect);assert_eq!(cold.player_gear_arrow.unwrap().ammo,potion.player_gear_arrow.unwrap().ammo);
    println!("SKELETON_TRAP_EMBEDDED_TIPPED_COLD_OK life_saved=1 inGroundTime_transient=1 potion_preserved=1");
    println!("SKELETON_TRAP_EMBEDDED_PROFILE_OK PGE1=1 SPB1_inner_exact=1 life=1 shake=1 malformed=4");
}
