//! V78: in-flight state, independent of later hit/drop/loot handling.
//! Ordered vectors are preserved; a native or external inner DVXL is
//! recovered byte-for-byte. No owner inference from current mob presence.
use crate::{
    dimension::Dimension,
    endgame::{EndgameState,Projectile,ProjectileKind as K,ProjectileOrigin as O},
    item::ItemId,
    math::{IVec3,Vec3},
    mobs::MobKind,
    save::{SaveError,SaveGame,save_version_of},
    shulker::Bolt,
    texpack::crc32,
};
pub(crate) const VERSION:u32=78;
const FOOTER:&[u8;4]=b"PJF1";
const MAGIC:&[u8;4]=b"PRJ1";
const MAX_PROJECTILES:usize=1024; // normal tick caps flight at 64, allow pre-tick burst.
const PROJECTILE_BYTES:usize=69;
const BOLT_BYTES:usize=41;

fn kind_code(k:K)->u8{
    match k{
        K::BlazeFireball=>1,K::DragonFireball=>2,K::Eye=>3,K::Pearl=>4,K::Egg=>5,
        K::GhastFireball=>6,K::SplashPotion=>7,K::WitherSkull=>8,K::SkeletonArrow=>9,
        K::PlayerArrow=>10,K::DispenserArrow=>11,K::DispenserEgg=>12,K::DispenserSnowball=>13,
        #[cfg(feature="qa-tridente")]
        K::TridenteAfogado=>14,
    }
}
fn kind_from(c:u8)->Option<K>{Some(match c{
    1=>K::BlazeFireball,2=>K::DragonFireball,3=>K::Eye,4=>K::Pearl,5=>K::Egg,
    6=>K::GhastFireball,7=>K::SplashPotion,8=>K::WitherSkull,9=>K::SkeletonArrow,
    10=>K::PlayerArrow,11=>K::DispenserArrow,12=>K::DispenserEgg,13=>K::DispenserSnowball,
    #[cfg(feature="qa-tridente")]
    14=>K::TridenteAfogado,
    _=>return None,
})}
fn put_vec(out:&mut Vec<u8>,v:Vec3){for n in [v.x,v.y,v.z]{out.extend_from_slice(&n.to_le_bytes());}}
fn put_pos(out:&mut Vec<u8>,p:IVec3){for n in [p.x,p.y,p.z]{out.extend_from_slice(&n.to_le_bytes());}}
fn origin_parts(o:O)->(u8,u64,IVec3){
    let zero=IVec3::new(0,0,0);
    match o{
        O::Unknown=>(0,0,zero),O::Player=>(1,0,zero),
        O::Mob{kind:MobKind::Skeleton,id}=>(2,id,zero),
        O::Mob{kind:MobKind::Blaze,id}=>(3,id,zero),
        O::Mob{kind:MobKind::Ghast,id}=>(4,id,zero),
        O::Dispenser{pos}=>(5,0,pos),O::Dragon=>(6,0,zero),O::Wither=>(7,0,zero),
        O::Mob{kind:MobKind::Witch,id}=>(8,id,zero),
        O::Mob{kind:MobKind::Stray,id}=>(9,id,zero),
        #[cfg(feature="qa-tridente")]
        O::Mob{kind:MobKind::Drowned,id}=>(10,id,zero),
        O::Mob{..}=>(255,0,zero), // unsupported producer must fail validation before file write
    }
}
fn valid_block(p:IVec3)->bool{
    (0..crate::chunk::WORLD_HEIGHT).contains(&p.y)&&(-30_000_000..=30_000_000).contains(&p.x)&&(-30_000_000..=30_000_000).contains(&p.z)
}
fn origin_from(code:u8,id:u64,pos:IVec3)->Option<O>{
    let zero=IVec3::new(0,0,0);
    Some(match (code,id,pos){
        (0,0,p) if p==zero=>O::Unknown,
        (1,0,p) if p==zero=>O::Player,
        (2,id,p) if p==zero=>O::Mob{kind:MobKind::Skeleton,id},
        (3,id,p) if p==zero=>O::Mob{kind:MobKind::Blaze,id},
        (8,id,p) if p==zero=>O::Mob{kind:MobKind::Witch,id},
        (9,id,p) if p==zero=>O::Mob{kind:MobKind::Stray,id},
        #[cfg(feature="qa-tridente")]
        (10,id,p) if p==zero=>O::Mob{kind:MobKind::Drowned,id},
        (4,id,p) if p==zero=>O::Mob{kind:MobKind::Ghast,id},
        (5,0,p) if valid_block(p)=>O::Dispenser{pos:p},
        (6,0,p) if p==zero=>O::Dragon,
        (7,0,p) if p==zero=>O::Wither,
        _=>return None,
    })
}
fn valid_projectile(p:Projectile)->bool{
    let valid_origin=match (p.kind,p.origin){
        (_,O::Unknown)=>true, // legacy/dedicated fixture; production producers are explicit
        (K::PlayerArrow|K::Pearl|K::Egg|K::Eye|K::SplashPotion,O::Player)=>true,
        (K::SkeletonArrow,O::Mob{kind:MobKind::Skeleton|MobKind::Stray,..})=>true,
        #[cfg(feature="qa-tridente")]
        (K::TridenteAfogado,O::Mob{kind:MobKind::Drowned,..})=>true,
        (K::BlazeFireball,O::Mob{kind:MobKind::Blaze,..})=>true,
        (K::GhastFireball,O::Mob{kind:MobKind::Ghast,..})=>true,
        (K::SplashPotion,O::Mob{kind:MobKind::Witch,..})=>true,
        (K::DispenserArrow|K::DispenserEgg|K::DispenserSnowball,O::Dispenser{pos})=>valid_block(pos),
        (K::DragonFireball,O::Dragon)|(K::WitherSkull,O::Wither)=>true,
        _=>false,
    };
    valid_origin
        &&[p.pos.x,p.pos.y,p.pos.z,p.vel.x,p.vel.y,p.vel.z,p.damage,p.age,p.lifetime].into_iter().all(f32::is_finite)
        &&p.pos.x.abs()<=30_000_010.&&p.pos.z.abs()<=30_000_010.&&p.pos.y.abs()<=1_000_000.
        &&p.vel.length()<=1000.&&(0.0..=100_000.).contains(&p.damage)
        &&p.lifetime>0.&&p.lifetime<=3600.&&p.age>=0.&&p.age<=p.lifetime
        &&if p.kind==K::SplashPotion{p.item.is_some_and(|item|crate::alchemy::potion_spec(item).is_some_and(|s|s.splash)||(p.origin==O::Player&&crate::lingering::definition(item).is_some()))}else{p.item.is_none()}
}
fn put_projectile(out:&mut Vec<u8>,p:Projectile){
    out.push(kind_code(p.kind));
    let flags=u8::from(p.recoverable)|u8::from(p.creative_owner)<<1;
    #[cfg(feature="qa-ordinary-plain-bow-room")] let flags=flags|if p.ordinary_plain_arrow.is_some()||p.ordinary_plain_pending{0x80}else{0};
    out.push(flags);
    put_vec(out,p.pos);put_vec(out,p.vel);
    for v in [p.damage,p.age,p.lifetime]{out.extend_from_slice(&v.to_le_bytes());}
    out.extend_from_slice(&p.item.map_or(u16::MAX,|i|i.0).to_le_bytes());out.extend_from_slice(&p.egg_roll.to_le_bytes());
    let (tag,id,pos)=origin_parts(p.origin);out.push(tag);out.extend_from_slice(&id.to_le_bytes());put_pos(out,pos);
}
fn put_bolt(out:&mut Vec<u8>,b:Bolt){
    put_vec(out,b.pos);put_vec(out,b.velocity);
    out.extend_from_slice(&b.age.to_le_bytes());out.extend_from_slice(&b.turn.to_le_bytes());
    out.push(u8::from(b.source.is_some()));put_pos(out,b.source.unwrap_or(IVec3::new(0,0,0)));
}

struct Reader<'a>{bytes:&'a[u8],at:usize}
impl<'a> Reader<'a>{
    fn take(&mut self,n:usize)->Result<&'a[u8],SaveError>{
        let end=self.at.checked_add(n).ok_or(SaveError::Truncated)?;
        let got=self.bytes.get(self.at..end).ok_or(SaveError::Truncated)?;self.at=end;Ok(got)
    }
    fn u8(&mut self)->Result<u8,SaveError>{Ok(self.take(1)?[0])}
    fn u16(&mut self)->Result<u16,SaveError>{Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))}
    fn u32(&mut self)->Result<u32,SaveError>{Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))}
    fn u64(&mut self)->Result<u64,SaveError>{Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))}
    fn f32(&mut self)->Result<f32,SaveError>{Ok(f32::from_le_bytes(self.take(4)?.try_into().unwrap()))}
    fn i32(&mut self)->Result<i32,SaveError>{Ok(i32::from_le_bytes(self.take(4)?.try_into().unwrap()))}
    fn vec(&mut self)->Result<Vec3,SaveError>{Ok(Vec3::new(self.f32()?,self.f32()?,self.f32()?))}
    fn pos(&mut self)->Result<IVec3,SaveError>{Ok(IVec3::new(self.i32()?,self.i32()?,self.i32()?))}
    fn projectile(&mut self,marked:bool)->Result<Projectile,SaveError>{
        let kind=kind_from(self.u8()?).ok_or(SaveError::CorruptChunk)?;
        let flags=self.u8()?;
        let allowed=if cfg!(feature="qa-ordinary-plain-bow-room")&&marked{0x83}else{3};
        if flags&!allowed!=0{return Err(SaveError::CorruptChunk);}
        let pos=self.vec()?;let vel=self.vec()?;let damage=self.f32()?;let age=self.f32()?;let lifetime=self.f32()?;
        let item=self.u16()?;let item=(item!=u16::MAX).then_some(ItemId(item));
        let egg_roll=self.u64()?;let tag=self.u8()?;let id=self.u64()?;let anchor=self.pos()?;
        let origin=origin_from(tag,id,anchor).ok_or(SaveError::CorruptChunk)?;
        let p=Projectile{#[cfg(feature="qa-skeleton-trap-arrows")] trap_arrow:None,#[cfg(feature="qa-skeleton-trap-player-bow")] player_gear_arrow:None,#[cfg(feature="qa-skeleton-trap-embedded-arrow")] player_gear_ground:None,#[cfg(feature="qa-ordinary-plain-bow-room")] ordinary_plain_arrow:None,#[cfg(feature="qa-ordinary-plain-bow-room")] ordinary_plain_pending:flags&0x80!=0,kind,origin,pos,vel,damage,age,lifetime,item,arrow_pickup:None,arrow_effect:None,egg_roll,recoverable:flags&1!=0,creative_owner:flags&2!=0};
        valid_projectile(p).then_some(p).ok_or(SaveError::CorruptChunk)
    }
    fn bolt(&mut self)->Result<Bolt,SaveError>{
        let pos=self.vec()?;let velocity=self.vec()?;let age=self.u16()?;let turn=self.u16()?;
        let tag=self.u8()?;let marker=self.pos()?;
        let source=match tag{0 if marker==IVec3::new(0,0,0)=>None,1=>Some(marker),_=>return Err(SaveError::CorruptChunk)};
        let bolt=Bolt{pos,velocity,age,turn,source};bolt.valid_flight().then_some(bolt).ok_or(SaveError::CorruptChunk)
    }
}
/// Direct serialization is infallible (historical API), but invalid
/// flight records are rejected by the reader before the atomic file write.
pub(crate) fn wrap_game<'a>(base:Vec<u8>,states:impl IntoIterator<Item=(Dimension,&'a EndgameState)>)->Vec<u8>{
    wrap_game_inner(base,states,false)
}
#[cfg(feature="qa-ordinary-plain-bow-room")]
pub(crate) fn wrap_plain_bow<'a>(base:Vec<u8>,states:impl IntoIterator<Item=(Dimension,&'a EndgameState)>)->Vec<u8>{
    wrap_game_inner(base,states,true)
}
#[cfg(feature="qa-ordinary-plain-bow-room")]
pub(crate) fn plain_bow_row(p:Projectile)->Vec<u8>{let mut raw=Vec::with_capacity(PROJECTILE_BYTES);put_projectile(&mut raw,p);raw}
fn wrap_game_inner<'a>(mut base:Vec<u8>,states:impl IntoIterator<Item=(Dimension,&'a EndgameState)>,marked:bool)->Vec<u8>{
    let mut rows:Vec<_>=states.into_iter().filter(|(_,s)|!s.projectiles.is_empty()||!s.shulkers.bolts.is_empty()).collect();
    #[cfg(feature="qa-ordinary-plain-bow-room")] if rows.iter().any(|(_,s)|s.projectiles.iter().any(|p|p.ordinary_plain_pending||(!marked&&p.ordinary_plain_arrow.is_some()))){return Vec::new()}
    if rows.is_empty()&&!marked{return base;}
    if marked&&(!cfg!(feature="qa-ordinary-plain-bow-room")||rows.iter().any(|(d,s)|*d!=Dimension::Overworld||s.projectiles.len()>64||!s.shulkers.bolts.is_empty())){return Vec::new()}
    rows.sort_by_key(|(d,_)|d.id());
    let mut payload=MAGIC.to_vec();payload.push(rows.len()as u8|if marked{0x80}else{0});
    for (dim,state) in rows{
        payload.push(dim.id());payload.extend_from_slice(&(state.projectiles.len()as u32).to_le_bytes());
        for &p in &state.projectiles{put_projectile(&mut payload,p);}
        payload.extend_from_slice(&state.shulkers.projectile_clock().to_le_bytes());
        payload.extend_from_slice(&(state.shulkers.bolts.len()as u32).to_le_bytes());
        for &b in &state.shulkers.bolts{put_bolt(&mut payload,b);}
    }
    let inner=save_version_of(&base).expect("DVXL writer");
    base.truncate(base.len()-4);base.extend_from_slice(&payload);base.extend_from_slice(&(payload.len()as u32).to_le_bytes());
    base.extend_from_slice(&inner.to_le_bytes());base.extend_from_slice(FOOTER);
    base[4..8].copy_from_slice(&VERSION.to_le_bytes());
    let crc=crc32(&base);base.extend_from_slice(&crc.to_le_bytes());base
}
pub(crate) fn split_game(data:&[u8])->Result<(Vec<u8>,&[u8]),SaveError>{
    if data.len()<24||save_version_of(data)!=Some(VERSION){return Err(SaveError::CorruptChunk);}
    let (body,crc)=data.split_at(data.len()-4);
    if crc32(body)!=u32::from_le_bytes(crc.try_into().unwrap()){return Err(SaveError::ChecksumMismatch);}
    let f=body.len()-12;
    if &body[f+8..]!=FOOTER{return Err(SaveError::CorruptChunk);}
    let n=u32::from_le_bytes(body[f..f+4].try_into().unwrap())as usize;
    let max=5+3*(13+MAX_PROJECTILES*PROJECTILE_BYTES+crate::shulker::CAP*BOLT_BYTES);
    if n<5||n>max{return Err(SaveError::CorruptChunk);}
    let inner=u32::from_le_bytes(body[f+4..f+8].try_into().unwrap());if inner==VERSION{return Err(SaveError::CorruptChunk);}
    let start=f.checked_sub(n).filter(|&i|i>=8).ok_or(SaveError::CorruptChunk)?;
    let mut base=body[..start].to_vec();base[4..8].copy_from_slice(&inner.to_le_bytes());
    let crc=crc32(&base);base.extend_from_slice(&crc.to_le_bytes());Ok((base,&body[start..f]))
}
pub(crate) fn restore_game(game:&mut SaveGame,payload:&[u8])->Result<(),SaveError>{
    let mut r=Reader{bytes:payload,at:0};if r.take(4)?!=MAGIC{return Err(SaveError::CorruptChunk);}
    let raw_dims=r.u8()?;
    let marked=raw_dims&0x80!=0;
    if marked {
        #[cfg(not(feature="qa-ordinary-plain-bow-room"))] return Err(SaveError::CorruptChunk);
        #[cfg(feature="qa-ordinary-plain-bow-room")] {
            if raw_dims&0x7f>1||game.base_seed!=crate::save::ordinary_plain_bow_profile::SEED||game.dimension!=Dimension::Overworld||game.world.seed!=crate::save::ordinary_plain_bow_profile::SEED||game.world.ordinary_plain_bow_owner||!crate::save::ordinary_plain_bow_profile::claim_inner(){return Err(SaveError::CorruptChunk);}
            game.world.ordinary_plain_bow_owner=true;
        }
    }
    let dims=raw_dims&0x7f;if !marked&&!(1..=3).contains(&dims){return Err(SaveError::CorruptChunk);}
    let mut last=None;
    for _ in 0..dims{
        let id=r.u8()?;if last.is_some_and(|old|old>=id){return Err(SaveError::CorruptChunk);}last=Some(id);
        let dim=Dimension::from_id(id).ok_or(SaveError::CorruptChunk)?;
        if marked&&dim!=Dimension::Overworld{return Err(SaveError::CorruptChunk)}
        let n=r.u32()?as usize;if marked&&n>64{return Err(SaveError::CorruptChunk)}if n>MAX_PROJECTILES||n>(payload.len()-r.at)/PROJECTILE_BYTES{return Err(SaveError::CorruptChunk);}
        let mut shots=Vec::with_capacity(n);for _ in 0..n{
            #[cfg(feature="qa-ordinary-plain-bow-room")] let start=r.at;
            let p=r.projectile(marked)?;
            #[cfg(feature="qa-ordinary-plain-bow-room")] if marked&&plain_bow_row(p).as_slice()!=&payload[start..r.at]{return Err(SaveError::CorruptChunk)}
            shots.push(p);
        }
        let time=r.f32()?;let count=r.u32()?as usize;
        if (marked&&count!=0)||count>crate::shulker::CAP||count>(payload.len()-r.at)/BOLT_BYTES||n==0&&count==0{return Err(SaveError::CorruptChunk);}
        let mut bolts=Vec::with_capacity(count);for _ in 0..count{bolts.push(r.bolt()?);}
        let end=if dim==game.dimension{&mut game.endgame}else{
            &mut game.others.iter_mut().find(|w|w.dimension==dim).ok_or(SaveError::CorruptChunk)?.endgame
        };
        if !end.projectiles.is_empty()||!end.shulkers.bolts.is_empty()||!end.shulkers.restore_projectiles(time,bolts){
            return Err(SaveError::CorruptChunk);
        }
        end.projectiles=shots;
    }
    if r.at!=payload.len(){return Err(SaveError::CorruptChunk);}
    game.versao=VERSION;Ok(())
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::{alchemy::{PotionKind,PotionSpec,PotionVariant,potion_item},save::{self,SaveExtras,PlayerSave},
        survival::SurvivalState,world::World,weather::Weather};
    use std::collections::HashSet;
    fn fixtures()->Vec<Projectile>{
        let kinds=[K::BlazeFireball,K::DragonFireball,K::Eye,K::Pearl,K::Egg,K::GhastFireball,K::SplashPotion,
            K::WitherSkull,K::SkeletonArrow,K::PlayerArrow,K::DispenserArrow,K::DispenserEgg,K::DispenserSnowball];
        kinds.into_iter().enumerate().map(|(i,kind)|{
            let origin=match kind{
                K::BlazeFireball=>O::Mob{kind:MobKind::Blaze,id:0x0102030405060708},
                K::GhastFireball=>O::Mob{kind:MobKind::Ghast,id:0xf102030405060708},
                K::SkeletonArrow=>O::Mob{kind:MobKind::Skeleton,id:0xaa02bbbb0506cccc},
                K::DragonFireball=>O::Dragon,K::WitherSkull=>O::Wither,
                K::DispenserArrow|K::DispenserEgg|K::DispenserSnowball=>O::Dispenser{pos:IVec3::new(-2,150,5)},
                _=>O::Player,
            };
            let mut p=Projectile::new(kind,Vec3::new(i as f32+0.25,150.5,-2.75),Vec3::new(12.25,-1.5,0.125),i as f32*0.25).with_origin(origin);
            p.age=0.25+i as f32*0.03125;p.egg_roll=0xf0e1d2c3b4a59687^i as u64;
            p.recoverable=matches!(kind,K::PlayerArrow|K::DispenserArrow);
            p.creative_owner=kind==K::Pearl;
            if kind==K::SplashPotion{p.item=Some(potion_item(PotionSpec{kind:PotionKind::Water,variant:PotionVariant::Base,splash:true}));}
            assert!(valid_projectile(p));p
        }).collect()
    }
    fn bolt()->Bolt{Bolt{pos:Vec3::new(2.5,150.5,6.25),velocity:Vec3::new(0.1,0.0,-0.01),age:17,turn:3,source:Some(IVec3::new(1,149,6))}}
    #[test]
    fn all_thirteen_projectiles_and_bolt_persist_order_origin_and_exact_inner(){
        let seed=68103;
        let overworld=World::new_dimension(seed,Dimension::Overworld);
        let nether=World::new_dimension(seed,Dimension::Infernal);
        let mut end=World::new_dimension(seed,Dimension::Final);
        // Use a real resident chunk and a persisted floor; writing AIR to
        // already absent air is a no-op and cannot materialise a chunk.
        end.insert_chunk(crate::chunk::Chunk::new(crate::chunk::ChunkPos::new(0,0)));
        end.set_block_quiet(IVec3::new(2,149,6),crate::block::PURPUR_BLOCK);
        for x in 2..=3{end.set_block_quiet(IVec3::new(x,150,6),crate::block::AIR);}
        assert!(end.is_resident(IVec3::new(2,150,6)));
        let mut a=EndgameState::default();let mut b=EndgameState::default();let mut c=EndgameState::default();
        let shots=fixtures();a.projectiles=shots[..5].to_vec();b.projectiles=shots[5..9].to_vec();c.projectiles=shots[9..].to_vec();
        assert!(c.shulkers.restore_projectiles(0.03125,vec![bolt()]));
        let e=SaveExtras{furnaces:&Default::default(),chests:&Default::default(),button_timers:&Default::default(),
            enchanting:&Default::default(),anvils:&Default::default(),brewing:None,tech:None,village:None,endgame:None,structures:None,wither:None,beacons:None};
        let player=PlayerSave::new(Vec3::new(8.,150.,8.),0.,0.,Vec3::new(8.,150.,8.),SurvivalState::new());
        let weather=Weather::new(seed);
        let ea=SaveExtras{endgame:Some(&a),village:None,..e};let eb=SaveExtras{endgame:Some(&b),village:None,..e};let ec=SaveExtras{endgame:Some(&c),village:None,..e};
        let others=[(&nether,&eb),(&end,&ec)];let empty_others=[(&nether,&e),(&end,&e)];
        let baseline=save::game_to_bytes_dimensions_weather(seed,&overworld,Some(&player),&e,&empty_others,&weather);
        let bytes=save::game_to_bytes_dimensions_weather(seed,&overworld,Some(&player),&ea,&others,&weather);
        assert_eq!(save_version_of(&bytes),Some(VERSION));
        let (inner,payload)=split_game(&bytes).unwrap();assert_eq!(inner,baseline);
        assert_eq!(payload.len(),5+3*13+13*PROJECTILE_BYTES+BOLT_BYTES);
        assert_eq!(bytes,save::game_to_bytes_with_discoveries(seed,&overworld,&player,&ea,&others,&weather,None,&Default::default()).unwrap());
        let got=save::game_from_bytes(&bytes).unwrap();assert_eq!(got.versao,VERSION);
        assert_eq!(got.endgame.projectiles,a.projectiles);
        let gb=got.others.iter().find(|d|d.dimension==Dimension::Infernal).unwrap();
        let gc=got.others.iter().find(|d|d.dimension==Dimension::Final).unwrap();
        assert_eq!(gb.endgame.projectiles,b.projectiles);assert_eq!(gc.endgame.projectiles,c.projectiles);
        assert_eq!(gc.endgame.shulkers.bolts.as_slice(),&[bolt()]);assert_eq!(gc.endgame.shulkers.projectile_clock().to_bits(),0.03125f32.to_bits());
        let target=crate::math::Aabb{min:Vec3::new(2.68,150.4,6.1),max:Vec3::new(3.,150.8,6.4)};
        assert!(gc.world.is_resident(IVec3::new(2,150,6)));
        let (mut direct,mut resumed)=(c.shulkers.clone(),gc.endgame.shulkers.clone());
        assert_eq!(direct.advance(&end,Some(target),0.01875),1);
        assert_eq!(resumed.advance(&gc.world,Some(target),0.01875),1);
        assert!(direct.bolts.is_empty()&&resumed.bolts.is_empty());
        assert_eq!(resumed.advance(&gc.world,Some(target),0.05),0);
        println!("PROJECTILE_BOLT_RESUME_OK hit=1 fractional_clock=1 duplicate=0");

        let all=got.endgame.projectiles.iter().chain(&gb.endgame.projectiles).chain(&gc.endgame.projectiles);
        assert_eq!(all.map(|p|kind_code(p.kind)).collect::<HashSet<_>>().len(),13);
        // Actual shooter entities need not be present to recover their original ID/kind.
        assert!(gb.endgame.projectiles.iter().any(|p|p.origin==O::Mob{kind:MobKind::Skeleton,id:0xaa02bbbb0506cccc}));
        let ea2=SaveExtras{endgame:Some(&got.endgame),village:None,..e};let eb2=SaveExtras{endgame:Some(&gb.endgame),village:None,..e};let ec2=SaveExtras{endgame:Some(&gc.endgame),village:None,..e};
        assert_eq!(save::game_to_bytes_dimensions_weather(seed,&got.world,got.player.as_ref(),&ea2,&[(&gb.world,&eb2),(&gc.world,&ec2)],&weather),bytes);
        assert_eq!(save::game_to_bytes_dimensions_weather(seed,&got.world,got.player.as_ref(),&e,&[(&gb.world,&e),(&gc.world,&e)],&weather),baseline);
        let start=bytes.len()-4-12-payload.len();let first=start+10;
        // Each mutation has a fresh outer CRC so structural validation is exercised.
        let reject=|mut bad:Vec<u8>|{
            let n=bad.len()-4;let crc=crc32(&bad[..n]);bad[n..].copy_from_slice(&crc.to_le_bytes());assert!(save::game_from_bytes(&bad).is_err());
        };
        for (offset,value) in [(first,255),(first+1,4),(first+48,255)]{let mut bad=bytes.clone();bad[offset]=value;reject(bad);}
        let mut bad=bytes.clone();bad[first+2..first+6].copy_from_slice(&f32::NAN.to_le_bytes());reject(bad);
        let mut bad=bytes.clone();bad[start+6..start+10].copy_from_slice(&1025u32.to_le_bytes());reject(bad);
        let first_dim=bytes[start+5];let second=start+5+13+5*PROJECTILE_BYTES;
        let mut bad=bytes.clone();bad[second]=first_dim;reject(bad);
        let mut bad=bytes.clone();let f=bad.len()-4-12;bad[f+4..f+8].copy_from_slice(&VERSION.to_le_bytes());reject(bad);
        println!("PROJECTILE_ARCHIVE_V78_OK kinds=13 bolt=1 dimensions=3 origin=1 clock=1 exact=1 legacy=1 corrupt=7");
    }
    #[test]
    fn actual_origins_and_reflected_skeleton_do_not_infer_shooter(){
        let p=crate::dispenser::projectile(crate::item::ITEM_ARROW,IVec3::new(8,150,8),1,42).unwrap();
        assert_eq!(p.origin,O::Dispenser{pos:IVec3::new(8,150,8)});assert!(valid_projectile(p));
        let mut shot=Projectile::skeleton_arrow(Vec3::new(8.,150.,8.),Vec3::new(15.,150.,8.))
            .with_origin(O::Mob{kind:MobKind::Skeleton,id:8844});
        assert!(shot.deflect_skeleton_arrow());assert_eq!(shot.origin,O::Player);assert!(valid_projectile(shot));
        println!("PROJECTILE_ORIGIN_OK dispenser=1 skeleton=1 deflected_player=1");
    }
}
