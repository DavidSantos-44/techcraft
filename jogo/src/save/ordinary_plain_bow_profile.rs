//! Private stage-one OBP1 codec only. No ordinary loader or App admission.
//! PRJ1 carries an owner anchor even at zero; the historical V78 reader rejects it.
use super::*;
use crate::{
    endgame::{OrdinaryPlainArrow,Projectile},
    horse::{embedded_arrow::EmbeddedArrow,player_gear_arrow::PlayerGearArrow},
    item::{ItemRegistry,ITEM_ARROW},
};
pub(crate) const SEED:u64=82820602;
pub(crate) const VERSION:u32=u32::from_le_bytes(*b"OBP1");
const FOOT:&[u8;4]=b"OBPF";
const MAX:usize=64;
const MAX_PAYLOAD:usize=14+MAX*400;
fn err()->SaveError{SaveError::CorruptChunk}
#[cfg(all(feature="qa-ordinary-plain-bow-proof",debug_assertions))]
pub(super) fn trace_bytes(stage:&str,bytes:&[u8]){
    let version=save_version_of(bytes);
    eprintln!("OBP_TRACE {stage} len={} version={version:?} le={:?}",bytes.len(),version.map(u32::to_le_bytes));
}
#[cfg(all(feature="qa-ordinary-plain-bow-proof",debug_assertions))]
pub(super) fn trace_write(seed:u64,w:&World,e:&SaveExtras<'_>,others:&[(&World,&SaveExtras<'_>)],valid:bool){
    let items=ItemRegistry::new();
    eprintln!("OBP_TRACE valid_write={valid} seed={seed} owner={} world_seed={} dim={:?} rows={} others={}",w.ordinary_plain_bow_owner,w.seed,w.dimension,slots(e).len(),others.len());
    for(i,p)in slots(e).iter().enumerate(){eprintln!("OBP_TRACE row={i} owner={} pending={} typed={} age={} life={} fits={:?}",p.ordinary_plain_arrow.is_some(),p.ordinary_plain_pending,typed(p),p.age,p.lifetime,p.ordinary_plain_arrow.map(|m|fits(p,m,w,&items)));}
}
thread_local!{static READ:std::cell::Cell<u8>=const{std::cell::Cell::new(0)};}
pub(crate) fn decoding_inner()->bool{READ.with(|v|v.get()!=0)}
pub(crate) fn claim_inner()->bool{READ.with(|v|{if v.get()!=1{return false}v.set(2);true})}
struct Reset;
impl Drop for Reset{fn drop(&mut self){READ.with(|v|v.set(0));}}
fn scope(w:&World)->bool{w.seed==SEED&&w.dimension==Dimension::Overworld}
fn typed(p:&Projectile)->bool{p.player_gear_arrow.is_some()||p.player_gear_ground.is_some()
    // The feature graph can compile without the native trap arrow.
    ||trap(p)}
fn trap(_p:&Projectile)->bool{
    #[cfg(feature="qa-skeleton-trap-arrows")] {return _p.trap_arrow.is_some();}
    #[cfg(not(feature="qa-skeleton-trap-arrows"))] false
}
fn fits(p:&Projectile,m:OrdinaryPlainArrow,w:&World,items:&ItemRegistry)->bool{
    let a=m.flight;
    if typed(p)||a.power!=0||a.punch!=0||a.fire_ticks!=0||a.intangible||a.ammo.item!=ITEM_ARROW
        ||a.ammo.enchants!=crate::enchant::EnchantSet::new()||p.creative_owner||p.arrow_effect.is_some()||p.egg_roll!=0||p.lifetime!=3600.||p.age>=p.lifetime||!crate::item::persistable_stack(a.ammo,items)
        ||!a.fits(p){return false}
    // Temporary typed-shaped copy, never inserted into live or persisted carrier.
    let mut scratch=*p;scratch.ordinary_plain_arrow=None;scratch.ordinary_plain_pending=false;
    scratch.player_gear_arrow=Some(a);scratch.player_gear_ground=m.ground;
    m.ground.is_none_or(|g|g.potion_ticks==0&&g.fits(&scratch,w)&&w.registry.get(g.state).solid)
}
fn slots<'a>(e:&SaveExtras<'a>)->&'a [Projectile]{e.endgame.map_or(&[],|s|s.projectiles.as_slice())}
pub(super) fn valid_write(seed:u64,w:&World,player:Option<&PlayerSave>,e:&SaveExtras<'_>,others:&[(&World,&SaveExtras<'_>)])->bool{
    if others.iter().any(|(o,s)|o.ordinary_plain_bow_owner||slots(s).iter().any(|p|p.ordinary_plain_pending||p.ordinary_plain_arrow.is_some())){return false}
    let ps=slots(e);
    if !w.ordinary_plain_bow_owner{return ps.iter().all(|p|!p.ordinary_plain_pending&&p.ordinary_plain_arrow.is_none())}
    if seed!=SEED||!scope(w)||player.is_none()||ps.len()>MAX||e.endgame.is_some_and(|s|!s.shulkers.bolts.is_empty())
        ||others.iter().any(|(_,s)|s.endgame.is_some_and(|s|!s.projectiles.is_empty()||!s.shulkers.bolts.is_empty())){return false}
    let items=ItemRegistry::new();
    ps.iter().all(|p|!p.ordinary_plain_pending&&!typed(p)&&p.arrow_effect.is_none()&&p.arrow_pickup.is_none()
        &&p.ordinary_plain_arrow.is_none_or(|m|fits(p,m,w,&items)))
}
fn canon(a:ItemStack)->Vec<u8>{let mut b=Vec::new();write_slot(&mut b,Some(a));b}
fn digest(raw:&[u8])->[u8;32]{
    let hex=crate::updater::sha256_hex(raw);
    std::array::from_fn(|i|u8::from_str_radix(&hex[2*i..2*i+2],16).expect("sha256 hex"))
}
fn row_hash(p:Projectile)->[u8;32]{digest(&crate::projectile_archive::plain_bow_row(p))}
fn peel<'a>(bytes:&'a [u8],version:u32,footer:&[u8;4],limit:usize)->Result<(Vec<u8>,&'a [u8]),SaveError>{
    if bytes.len()<24||save_version_of(bytes)!=Some(version){return Err(err())}
    let end=bytes.len()-4;let f=end-12;
    if crc32(&bytes[..end]).to_le_bytes()!=bytes[end..]{return Err(SaveError::ChecksumMismatch)}
    if &bytes[f+8..end]!=footer{return Err(err())}
    let n=u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;
    let inner=u32::from_le_bytes(bytes[f+4..f+8].try_into().unwrap());
    if n>limit||inner==version{return Err(err())}
    let start=f.checked_sub(n).filter(|&v|v>=8).ok_or_else(err)?;
    let mut base=bytes[..start].to_vec();base[4..8].copy_from_slice(&inner.to_le_bytes());base.extend(crc32(&base).to_le_bytes());
    Ok((base,&bytes[start..f]))
}
#[cfg(all(feature="qa-ordinary-plain-bow-proof",debug_assertions))]
fn trace_legacy_footer<'a>(bytes:&'a[u8],stage:&str,expected:u32)->Option<(Vec<u8>,&'a[u8])>{
    if bytes.len()<20||save_version_of(bytes)!=Some(expected){return None}
    let end=bytes.len()-4;let foot=end-8;
    if crc32(&bytes[..end]).to_le_bytes()!=bytes[end..]{eprintln!("OBP_TRACE {stage} crc=false");return None}
    let n=u32::from_le_bytes(bytes[foot..foot+4].try_into().ok()?)as usize;
    let inner=u32::from_le_bytes(bytes[foot+4..foot+8].try_into().ok()?);
    eprintln!("OBP_TRACE {stage} payload_len={n} inner={inner} inner_le={:?}",inner.to_le_bytes());
    if n>4096{return None}
    let start=foot.checked_sub(n).filter(|&i|i>=8)?;
    let mut next=bytes[..start].to_vec();next[4..8].copy_from_slice(&inner.to_le_bytes());next.extend(crc32(&next).to_le_bytes());
    Some((next,&bytes[start..foot]))
}
#[cfg(all(feature="qa-ordinary-plain-bow-proof",debug_assertions))]
fn trace_actual_alz_msr(base:&[u8]){
    if save_version_of(base)!=Some(u32::from_le_bytes(*b"ALZ1")){return}
    let Some((next,p))=trace_legacy_footer(base,"ALZ1",u32::from_le_bytes(*b"ALZ1"))else{return};
    if p.len()==15{
        let ids=u32::from_le_bytes(p[..4].try_into().unwrap());
        let timer=f32::from_le_bytes(p[4..8].try_into().unwrap());
        let rodada=u32::from_le_bytes(p[8..12].try_into().unwrap());
        eprintln!("OBP_TRACE ALZ1 timer_only_shape=1 infected_count={ids} timer_finite={} timer_range={} timer_nondefault={} round_zero={} visitor_absent={} leader_absent={} llama_count={}",timer.is_finite(),(0.0..=1.0).contains(&timer),timer!=0.5,rodada==0,p[12]==0,p[13]==255,p[14]);
    }else{eprintln!("OBP_TRACE ALZ1 timer_only_shape=0");}
    trace_bytes("after_ALZ1_diagnostic_only",&next);
    if save_version_of(&next)==Some(u32::from_le_bytes(*b"MSR1")){
        if let Some((inner,p))=trace_legacy_footer(&next,"MSR1",u32::from_le_bytes(*b"MSR1")){
            if p.len()==7{
                eprintln!("OBP_TRACE MSR1 empty_shape=1 generators={} fish={} records={}",u32::from_le_bytes(p[..4].try_into().unwrap()),p[4],u16::from_le_bytes(p[5..7].try_into().unwrap()));
            }else{eprintln!("OBP_TRACE MSR1 empty_shape=0")}
            trace_bytes("after_MSR1_diagnostic_only",&inner);
        }
    }
}
// Exactly the existing ordinary ALZ1/MSR1 footer shape, not a generic
// inner-version admission. Only the private app can claim these two
// narrowly verified no-body records.
#[cfg(feature="qa-ordinary-plain-bow-app")]
fn peel_ordinary_empty<'a>(bytes:&'a[u8],version:u32,n:usize)->Result<(Vec<u8>,&'a[u8]),SaveError>{
    if bytes.len()<8+n+12||save_version_of(bytes)!=Some(version){return Err(err())}
    let end=bytes.len()-4;let f=end-8;
    if crc32(&bytes[..end]).to_le_bytes()!=bytes[end..]{return Err(SaveError::ChecksumMismatch)}
    if u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize!=n{return Err(err())}
    let inner=u32::from_le_bytes(bytes[f+4..f+8].try_into().unwrap());
    let start=f.checked_sub(n).filter(|&i|i>=8).ok_or_else(err)?;
    let mut b=bytes[..start].to_vec();b[4..8].copy_from_slice(&inner.to_le_bytes());b.extend(crc32(&b).to_le_bytes());
    Ok((b,&bytes[start..f]))
}
fn marked_chain(mut base:Vec<u8>)->Result<u8,SaveError>{
    #[allow(unused_mut)] let mut mask=0u8;
    #[cfg(feature="qa-ordinary-plain-bow-app")] let mut saw_clock=false;
    #[cfg(all(feature="qa-ordinary-plain-bow-proof",debug_assertions))] trace_bytes("chain_start",&base);
    // Stage1: optional OCC1/NWC1 -> PRJ1. Stage2: only the ordered,
    // factual ALZ1 timer and MSR1 empty markers beneath a real clock.
    // No signed or other envelope can be hidden here.
    #[cfg(feature="qa-slime-occupation-native")]
    if save_version_of(&base)==Some(occupation_profile::VERSION){
        let (next,_)=peel(&base,occupation_profile::VERSION,b"OCCF",17+16*crate::slime_population::MAX_OCCUPIED_ROWS)?;
        if save_version_of(&next)!=Some(native_clock_profile::VERSION){#[cfg(all(feature="qa-ordinary-plain-bow-proof",debug_assertions))] trace_bytes("chain_OCC1_wrong_inner",&next);return Err(err())}base=next;
        #[cfg(all(feature="qa-ordinary-plain-bow-proof",debug_assertions))] trace_bytes("chain_after_OCC1",&base);
    }
    #[cfg(feature="qa-native-world-clock")]
    if save_version_of(&base)==Some(native_clock_profile::VERSION){
        let (next,_)=peel(&base,native_clock_profile::VERSION,b"NWCF",21)?;base=next;
        #[cfg(feature="qa-ordinary-plain-bow-app")] {saw_clock=true;}
        #[cfg(all(feature="qa-ordinary-plain-bow-proof",debug_assertions))] trace_bytes("chain_after_NWC1",&base);
    }
    #[cfg(all(feature="qa-ordinary-plain-bow-proof",debug_assertions))] trace_actual_alz_msr(&base);
    #[cfg(all(feature="qa-ordinary-plain-bow-app",feature="qa-aldeia"))]
    if save_version_of(&base)==Some(aldeia::VERSAO){
        if !saw_clock{return Err(err())}
        let (inner,p)=peel_ordinary_empty(&base,aldeia::VERSAO,15)?;
        let espera=f32::from_le_bytes(p[4..8].try_into().unwrap());
        if p[..4]!=[0;4]||!(0.0..=1.0).contains(&espera)||espera==0.5
            ||p[8..12]!=[0;4]||p[12..]!=[0,255,0]{return Err(err())}
        let next=save_version_of(&inner);
        if next!=Some(crate::projectile_archive::VERSION)&&next!=Some(u32::from_le_bytes(*b"MSR1")){return Err(err())}
        mask|=1;base=inner;
    }
    #[cfg(all(feature="qa-ordinary-plain-bow-app",feature="qa-masmorra"))]
    if save_version_of(&base)==Some(masmorra::VERSAO){
        if !saw_clock{return Err(err())}
        let (inner,p)=peel_ordinary_empty(&base,masmorra::VERSAO,7)?;
        if p!=&[0;7]||save_version_of(&inner)!=Some(crate::projectile_archive::VERSION){return Err(err())}
        mask|=2;base=inner;
    }
    let (inner,payload)=crate::projectile_archive::split_game(&base)?;
    #[cfg(all(feature="qa-ordinary-plain-bow-proof",debug_assertions))] {trace_bytes("chain_PRJ1_primitive",&inner);eprintln!("OBP_TRACE chain_PRJ1_payload={} dims={:?}",payload.len(),payload.get(4));}
    if !native_save_version(save_version_of(&inner).ok_or_else(err)?)||payload.get(..4)!=Some(b"PRJ1")||!matches!(payload.get(4),Some(&0x80)|Some(&0x81)){return Err(err())}
    Ok(mask)
}
pub(super) fn wrap(mut base:Vec<u8>,w:&World,e:&SaveExtras<'_>)->Vec<u8>{
    if !w.ordinary_plain_bow_owner{return base}
    let chain=marked_chain(base.clone());
    #[cfg(all(feature="qa-ordinary-plain-bow-proof",debug_assertions))] eprintln!("OBP_TRACE writer_marked_chain={chain:?}");
    let Ok(mask)=chain else{return Vec::new()};
    let rows:Vec<_>=slots(e).iter().enumerate().filter_map(|(i,p)|p.ordinary_plain_arrow.map(|m|(i,*p,m))).collect();
    let mut out=Vec::new();out.push(if mask==0{1}else{2});out.extend(SEED.to_le_bytes());out.push(Dimension::Overworld.id());out.extend((rows.len()as u32).to_le_bytes());
    if mask!=0{out.push(mask);out.extend(digest(&base));}
    for(i,p,m)in rows{
        out.extend((i as u32).to_le_bytes());out.extend(row_hash(p));out.push(u8::from(m.flight.critical));
        out.extend(m.flight.phase.to_le_bytes());out.extend(m.flight.rng.to_le_bytes());
        let ammo=canon(m.flight.ammo);out.extend((ammo.len()as u16).to_le_bytes());out.extend(ammo);
        out.push(u8::from(m.ground.is_some()));
        if let Some(g)=m.ground{
            for v in [g.block.x,g.block.y,g.block.z]{out.extend(v.to_le_bytes())}
            out.extend(g.state.0.to_le_bytes());out.extend(g.life.to_le_bytes());out.push(g.shake);
        }
    }
    let Some(inner)=save_version_of(&base)else{return Vec::new()};
    base.truncate(base.len()-4);base.extend(&out);base.extend((out.len()as u32).to_le_bytes());base.extend(inner.to_le_bytes());base.extend(FOOT);
    base[4..8].copy_from_slice(&VERSION.to_le_bytes());base.extend(crc32(&base).to_le_bytes());
    let reopened=open_scoped(&base);
    #[cfg(all(feature="qa-ordinary-plain-bow-proof",debug_assertions))] eprintln!("OBP_TRACE writer_open_scoped={:?}",reopened.as_ref().map(|g|(g.endgame.projectiles.len(),g.world.ordinary_plain_bow_owner)));
    if reopened.is_err(){return Vec::new()}base
}
// Only the separate scoped entry may use this decoder; generic dispatch
// remains refused even with the private room feature.
#[cfg(feature="qa-ordinary-plain-bow-app")]
pub(crate) fn persist_scoped(path:&Path,bytes:&[u8])->Result<(),SaveError>{
    if !crate::ordinary_plain_bow_scope::matches(path){return Err(err())}
    let old=std::fs::read(path).map_err(SaveError::Io)?;
    open_scoped(&old)?;open_scoped(bytes)?;
    checked_save_write_in_scope(path,bytes,&[VERSION])
}
pub(crate) fn open_scoped(bytes:&[u8])->Result<SaveGame,SaveError>{
    if decoding_inner(){return Err(err())}
    let (inner,payload)=peel(bytes,VERSION,FOOT,MAX_PAYLOAD)?;
    let mask=marked_chain(inner.clone())?;
    let mut r=Reader{data:payload,at:0};
    let schema=r.u8()?;
    if r.u64()?!=SEED||r.u8()?!=Dimension::Overworld.id(){return Err(err())}
    let count=r.u32()?as usize;if count>MAX{return Err(err())}
    if schema==1 {
        if mask!=0{return Err(err())}
    } else if cfg!(feature="qa-ordinary-plain-bow-app")&&schema==2&&mask!=0 {
        let claimed=r.u8()?;
        let witness:[u8;32]=r.take(32)?.try_into().unwrap();
        if claimed!=mask||witness!=digest(&inner){return Err(err())}
    }else{return Err(err())}
    READ.with(|v|v.set(1));let _reset=Reset;
    let game=game_from_bytes(&inner);
    #[cfg(all(feature="qa-ordinary-plain-bow-proof",debug_assertions))] eprintln!("OBP_TRACE inner_generic={:?}",game.as_ref().map(|g|(g.endgame.projectiles.len(),g.world.ordinary_plain_bow_owner)));
    let mut game=game?;
    if READ.with(|v|v.get())!=2||!game.world.ordinary_plain_bow_owner||game.base_seed!=SEED||!scope(&game.world)||game.dimension!=Dimension::Overworld||game.player.is_none()
        ||game.endgame.projectiles.len()>MAX||game.others.iter().any(|o|o.world.ordinary_plain_bow_owner||!o.endgame.projectiles.is_empty()||!o.endgame.shulkers.bolts.is_empty())
        ||!game.endgame.shulkers.bolts.is_empty(){return Err(err())}
    let items=ItemRegistry::new();let mut prev=None;
    for _ in 0..count{
        let i=r.u32()?as usize;if i>=MAX||prev.is_some_and(|v|v>=i){return Err(err())}prev=Some(i);
        let hash:[u8;32]=r.take(32)?.try_into().unwrap();
        let critical=match r.u8()?{0=>false,1=>true,_=>return Err(err())};
        let phase=r.u32()?;let rng=r.u64()?;
        let len=r.u16()?as usize;if !(10..=265).contains(&len){return Err(err())}
        let raw=r.take(len)?;let mut sr=Reader{data:raw,at:0};let ammo=sr.slot(5)?.ok_or_else(err)?;
        if sr.at!=len||canon(ammo)!=raw{return Err(err())}
        let ground=match r.u8()?{
            0=>None,1=>Some(EmbeddedArrow{block:IVec3::new(r.i32()?,r.i32()?,r.i32()?),state:BlockId(r.u16()?),life:r.u16()?,shake:r.u8()?,potion_ticks:0}),_=>return Err(err())};
        let p=game.endgame.projectiles.get_mut(i).ok_or_else(err)?;
        let m=OrdinaryPlainArrow{flight:PlayerGearArrow{power:0,punch:0,fire_ticks:0,critical,intangible:false,phase,rng,ammo},ground};
        #[cfg(all(feature="qa-ordinary-plain-bow-proof",debug_assertions))] eprintln!("OBP_TRACE row_decode i={i} pending={} hash_exact={} carrier_fits={}",p.ordinary_plain_pending,hash==row_hash(*p),fits(p,m,&game.world,&items));
        if !p.ordinary_plain_pending||p.ordinary_plain_arrow.is_some()||hash!=row_hash(*p)||!fits(p,m,&game.world,&items){return Err(err())}
        p.ordinary_plain_pending=false;p.ordinary_plain_arrow=Some(m);
    }
    if r.at!=payload.len()||game.endgame.projectiles.iter().any(|p|p.ordinary_plain_pending||typed(p)||p.arrow_effect.is_some()||p.arrow_pickup.is_some()){return Err(err())}
    game.versao=VERSION;Ok(game)
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::{horse::{player_gear_arrow::shot,skeleton_equipment::Levels},math::Vec3,item::ItemName};
    fn seal(mut b:Vec<u8>,payload:&[u8])->Vec<u8>{
        let v=save_version_of(&b).unwrap();b.truncate(b.len()-4);b.extend(payload);b.extend((payload.len()as u32).to_le_bytes());b.extend(v.to_le_bytes());b.extend(FOOT);
        b[4..8].copy_from_slice(&VERSION.to_le_bytes());b.extend(crc32(&b).to_le_bytes());b
    }
    fn fixture(w:&mut World)->(EndgameState,PlayerSave){
        let items=ItemRegistry::new();let eye=Vec3::new(8.5,230.,8.5);
        w.insert_chunk(crate::chunk::Chunk::new(crate::chunk::ChunkPos::new(0,0)));
        for x in 4..15{for z in 4..15{for y in 225..235{w.set_block_quiet(IVec3::new(x,y,z),if y==225||x==10{crate::block::STONE}else{crate::block::AIR});}}}
        let ammo=ItemStack{name:ItemName::new("Flecha comum QA"),..ItemStack::new(&items,ITEM_ARROW,1)};
        let mut flight=shot(eye,Vec3::new(0.,0.,1.),Vec3::ZERO,true,20,Levels::default(),ammo,false,77,||0.5).unwrap();
        flight.player_gear_arrow.as_mut().unwrap().phase=720_000_000;
        let mut ground=shot(eye,Vec3::new(1.,0.,0.),Vec3::ZERO,true,20,Levels::default(),ammo,false,78,||0.5).unwrap();
        assert_eq!(crate::bow::step_player_arrow(&mut ground,w,&[],0.05),crate::bow::ArrowEvent::Flying);
        ground.player_gear_ground.as_mut().unwrap().life=309;ground.player_gear_ground.as_mut().unwrap().shake=2;
        for p in [&mut flight,&mut ground]{p.ordinary_plain_arrow=Some(OrdinaryPlainArrow{flight:p.player_gear_arrow.take().unwrap(),ground:p.player_gear_ground.take()});}
        let legacy=Projectile::new(crate::endgame::ProjectileKind::PlayerArrow,eye,Vec3::new(5.,0.,0.),1.).with_origin(crate::endgame::ProjectileOrigin::Player);
        let mut state=EndgameState::default();state.projectiles=vec![flight,legacy,ground];
        (state,PlayerSave::new(eye,0.,0.,eye,SurvivalState::new()))
    }
    fn encode(w:&World,state:&EndgameState,p:&PlayerSave)->Vec<u8>{
        let(f,c,t,e,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
        let ex=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:None,village:None,endgame:Some(state),structures:None,brewing:None,wither:None,beacons:None};
        game_to_bytes_dimensions(w.seed,w,Some(p),&ex,&[])
    }
    #[test]
    fn ordinary_plain_bow_stage1_codec_zero_marked_cold_and_legacy(){
        let mut w=World::new(SEED);assert!(!w.ordinary_plain_bow_owner);let(mut state,p)=fixture(&mut w);
        assert!(encode(&w,&state,&p).is_empty());
        let mut legacy=state.clone();for q in &mut legacy.projectiles{q.ordinary_plain_arrow=None;}
        let legacy_bytes=encode(&w,&legacy,&p);
        assert_eq!(save_version_of(&legacy_bytes),Some(crate::projectile_archive::VERSION));
        let g=game_from_bytes(&legacy_bytes).unwrap();assert_eq!(g.endgame.projectiles,legacy.projectiles);assert_eq!(encode(&g.world,&g.endgame,g.player.as_ref().unwrap()),legacy_bytes);
        w.ordinary_plain_bow_owner=true;let empty=EndgameState::default();
        let zero=encode(&w,&empty,&p);assert_eq!(save_version_of(&zero),Some(VERSION));
        let g=open_scoped(&zero).unwrap();assert!(g.world.ordinary_plain_bow_owner&&g.endgame.projectiles.is_empty());assert_eq!(encode(&g.world,&g.endgame,g.player.as_ref().unwrap()),zero);
        let (zero_inner,zp)=peel(&zero,VERSION,FOOT,MAX_PAYLOAD).unwrap();
        let (_,raw)=crate::projectile_archive::split_game(&zero_inner).unwrap();assert_eq!(raw,b"PRJ1\x80");
        assert_eq!(zp.len(),14);
        let marked=encode(&w,&state,&p);assert_eq!(save_version_of(&marked),Some(VERSION));
        let g=open_scoped(&marked).unwrap();assert_eq!(g.endgame.projectiles,state.projectiles);assert!(g.world.ordinary_plain_bow_owner);
        assert_eq!(encode(&g.world,&g.endgame,g.player.as_ref().unwrap()),marked);
        let (inner,payload)=peel(&marked,VERSION,FOOT,MAX_PAYLOAD).unwrap();
        let (_,raw)=crate::projectile_archive::split_game(&inner).unwrap();
        assert_eq!(raw[4],0x81);assert_eq!(raw[11]&0x80,0x80);assert_eq!(raw[11+69]&0x80,0);assert_eq!(raw[11+2*69]&0x80,0x80);
        for bytes in [&zero,&zero_inner,&marked,&inner]{assert!(game_from_bytes(bytes).is_err());}
        assert!(open_scoped(&zero_inner).is_err()&&open_scoped(&inner).is_err()&&open_scoped(&legacy_bytes).is_err());
        // CRC-correct outer payload tampering: owner/seed/row count, raw witness,
        // invalid flags/phase, duplicate and reordered indices.
        let first_len=4+32+1+4+8+2+u16::from_le_bytes(payload[14+49..14+51].try_into().unwrap())as usize+1;
        let start2=14+first_len;
        let raw_hash=|row:&[u8]| {let hex=crate::updater::sha256_hex(row);std::array::from_fn::<u8,32,_>(|i|u8::from_str_radix(&hex[2*i..2*i+2],16).unwrap())};
        assert_eq!(&payload[18..50],&raw_hash(&raw[10..79]));assert_eq!(&payload[start2+4..start2+36],&raw_hash(&raw[10+2*69..10+3*69]));
        for(at,value)in [(0,2),(1,0),(9,1),(10,3),(14,1),(18,payload[18]^1),(50,2),(start2,0)]{
            let mut bad=payload.to_vec();bad[at]=value;assert!(open_scoped(&seal(inner.clone(),&bad)).is_err(),"at {at}");}
        let mut reordered=payload[..14].to_vec();reordered.extend(&payload[start2..]);reordered.extend(&payload[14..start2]);assert!(open_scoped(&seal(inner.clone(),&reordered)).is_err());
        // Independently exercise the old row-bit rejection, not just the owner
        // header: CRC-correct inner with ONLY the owner count bit removed.
        let mut row_only=inner.clone();let re=row_only.len()-4;let rf=re-12;let rs=rf-u32::from_le_bytes(row_only[rf..rf+4].try_into().unwrap())as usize;
        assert_eq!(row_only[rs+4],0x81);row_only[rs+4]=1;
        let sum=crc32(&row_only[..re]).to_le_bytes();row_only[re..].copy_from_slice(&sum);
        assert!(game_from_bytes(&row_only).is_err());assert!(open_scoped(&row_only).is_err());
        let mut forged=inner.clone();let end=forged.len()-4;let f=end-12;let start=f-u32::from_le_bytes(forged[f..f+4].try_into().unwrap())as usize;
        forged[start+11]&=0x7f;let crc=crc32(&forged[..end]).to_le_bytes();forged[end..].copy_from_slice(&crc);assert!(open_scoped(&seal(forged,payload)).is_err());
        let mut badzero=zp.to_vec();badzero[10]=1;assert!(open_scoped(&seal(zero_inner.clone(),&badzero)).is_err());
        // Error resets private RAII scope; next scoped positive still succeeds.
        assert!(!decoding_inner());assert!(open_scoped(&marked).is_ok());
        let original=state.projectiles[0];state.projectiles[0].ordinary_plain_arrow.as_mut().unwrap().flight.power=1;assert!(encode(&w,&state,&p).is_empty());state.projectiles[0]=original;
        state.projectiles[0].player_gear_arrow=Some(original.ordinary_plain_arrow.unwrap().flight);assert!(encode(&w,&state,&p).is_empty());state.projectiles[0]=original;
        let mut foreign=World::new(SEED+1);foreign.ordinary_plain_bow_owner=true;assert!(encode(&foreign,&empty,&p).is_empty());
        let mut foreign=World::new_dimension(SEED,Dimension::Infernal);foreign.ordinary_plain_bow_owner=true;assert!(encode(&foreign,&empty,&p).is_empty());
        #[cfg(feature="qa-native-world-clock")] {
            let clock=crate::native_world_clock::Clock::from_parts(24_001,123,39,false).unwrap();w.native_clock=Some(clock);
            let clocked=encode(&w,&state,&p);let g=open_scoped(&clocked).unwrap();assert_eq!(g.world.native_clock,Some(clock));assert_eq!(g.endgame.projectiles,state.projectiles);assert_eq!(encode(&g.world,&g.endgame,g.player.as_ref().unwrap()),clocked);
            let (stripped,_)=peel(&clocked,VERSION,FOOT,MAX_PAYLOAD).unwrap();assert!(game_from_bytes(&stripped).is_err());
            #[cfg(feature="qa-slime-occupation-native")] {
                w.engine_occupation=Some(crate::slime_population::EngineOccupation::restore(clock,false,123,&[]).unwrap());
                let occupied=encode(&w,&empty,&p);let g=open_scoped(&occupied).unwrap();assert_eq!(g.world.engine_occupation,w.engine_occupation);assert_eq!(encode(&g.world,&g.endgame,g.player.as_ref().unwrap()),occupied);
                let (stripped,_)=peel(&occupied,VERSION,FOOT,MAX_PAYLOAD).unwrap();assert!(game_from_bytes(&stripped).is_err());
                println!("ORDINARY_PLAIN_BOW_CLOCK_CHAIN_OK NWC1=1 OCC1_zero=1 cold=2 stripped_refused=2");
            }
        }
        if let Some(dir)=std::env::var_os("TECHCRAFT_OBP_WITNESS"){
            let dir=std::path::Path::new(&dir);std::fs::create_dir_all(dir).unwrap();
            for(name,bytes)in [("zero.obp",&zero),("zero.inner",&zero_inner),("marked.obp",&marked),("marked.inner",&inner),("marked.rowonly",&row_only),("legacy.dvxl",&legacy_bytes)]{std::fs::write(dir.join(name),bytes).unwrap();}
        }
        println!("ORDINARY_PLAIN_BOW_CODEC_OK zero_anchor=1 flight=1 embedded=1 legacy=1 native_fields_separate=1 raw_marked_sha256=2 exact_cold=2 unscoped_refused=4 malformed=11 foreign=2 mixed=1");
    }
    #[cfg(all(feature="qa-ordinary-plain-bow-app",feature="qa-aldeia",feature="qa-masmorra"))]
    #[test]
    fn ordinary_plain_bow_stage2_exact_ordinary_empty_carriers(){
        fn timer(w:&mut World,p:&PlayerSave){
            let mut a=std::mem::take(&mut w.aldeia);
            assert!(a.ciclo(w,p.pos,0.001,false).is_none());
            assert!(a.espera!=0.5&&a.rodada==0&&a.visita.is_none()&&a.lider.is_none()&&a.lhamas.is_empty());
            w.aldeia=a;
        }
        fn native_clock(w:&mut World){w.native_clock=Some(crate::native_world_clock::Clock::from_parts(6000,0,0,true).unwrap());}
        fn legacy(state:&EndgameState)->EndgameState{let mut e=state.clone();for p in &mut e.projectiles{p.ordinary_plain_arrow=None;}e}
        fn legacy_layer(mut b:Vec<u8>,version:u32,payload:&[u8])->Vec<u8>{
            let inner=save_version_of(&b).unwrap();b.truncate(b.len()-4);b.extend(payload);b.extend((payload.len()as u32).to_le_bytes());b.extend(inner.to_le_bytes());
            b[4..8].copy_from_slice(&version.to_le_bytes());b.extend(crc32(&b).to_le_bytes());b
        }
        fn nwc(mut b:Vec<u8>,payload:&[u8])->Vec<u8>{
            let inner=save_version_of(&b).unwrap();b.truncate(b.len()-4);b.extend(payload);b.extend((payload.len()as u32).to_le_bytes());b.extend(inner.to_le_bytes());b.extend(b"NWCF");
            b[4..8].copy_from_slice(&native_clock_profile::VERSION.to_le_bytes());b.extend(crc32(&b).to_le_bytes());b
        }
        fn check(w:&World,state:&EndgameState,p:&PlayerSave,mask:u8)->(Vec<u8>,Vec<u8>){
            let bytes=encode(w,state,p);let g=open_scoped(&bytes).unwrap();
            let (inner,payload)=peel(&bytes,VERSION,FOOT,MAX_PAYLOAD).unwrap();
            assert_eq!(payload[0],2);assert_eq!(payload[14],mask);assert_eq!(&payload[15..47],&digest(&inner));
            assert_eq!(marked_chain(inner.clone()).unwrap(),mask);
            assert_eq!(g.world.aldeia,w.aldeia);
            assert_eq!(g.world.masmorra.perfil,w.masmorra.perfil);
            assert!(g.world.masmorra.geradores.is_empty()&&g.world.masmorra.peixes.is_empty()&&g.world.masmorra.registros.is_empty());
            assert_eq!(g.endgame.projectiles,state.projectiles);
            assert_eq!(encode(&g.world,&g.endgame,g.player.as_ref().unwrap()),bytes);
            assert!(game_from_bytes(&bytes).is_err()&&game_from_bytes(&inner).is_err());
            (bytes,inner)
        }
        fn check_legacy(w:&World,state:&EndgameState,p:&PlayerSave)->Vec<u8>{
            let bytes=encode(w,state,p);let g=game_from_bytes(&bytes).unwrap();
            assert!(!g.world.ordinary_plain_bow_owner);assert_eq!(g.world.aldeia,w.aldeia);
            assert_eq!(g.world.masmorra.perfil,w.masmorra.perfil);
            assert_eq!(encode(&g.world,&g.endgame,g.player.as_ref().unwrap()),bytes);bytes
        }
        // Independent canonical source ALZ1 timer, not a forged payload.
        let mut a=World::new(SEED);let (state,player)=fixture(&mut a);native_clock(&mut a);timer(&mut a,&player);
        assert!(!a.masmorra.perfil);let clean=legacy(&state);
        let old_alz=check_legacy(&a,&clean,&player);
        a.ordinary_plain_bow_owner=true;let (alz,alz_inner)=check(&a,&state,&player,1);
        // Independent real generated MSR1 marker: existing chunk indexing
        // finds a natural generator; no active body or generator spawned.
        let mut w=World::new(SEED);let (state,p)=fixture(&mut w);native_clock(&mut w);
        for radius in 2..=6{
            if w.masmorra.perfil{break}
            w.generate_area(crate::chunk::ChunkPos::new(0,0),radius);
        }
        assert!(w.masmorra.perfil,"actual generated empty dungeon profile");
        assert!(w.masmorra.geradores.is_empty()&&w.masmorra.peixes.is_empty()&&w.masmorra.registros.is_empty());
        assert_eq!(w.aldeia,crate::aldeia_zumbi::Estado::default());
        let clean=legacy(&state);let old_msr=check_legacy(&w,&clean,&p);
        w.ordinary_plain_bow_owner=true;let (msr,msr_inner)=check(&w,&state,&p,2);
        timer(&mut w,&p);
        w.ordinary_plain_bow_owner=false;let old_both=check_legacy(&w,&clean,&p);w.ordinary_plain_bow_owner=true;
        let (both,inner)=check(&w,&state,&p,3);let (zero,zero_inner)=check(&w,&EndgameState::default(),&p,3);
        let (_,payload)=peel(&both,VERSION,FOOT,MAX_PAYLOAD).unwrap();
        let (alz_raw,clock_payload)=peel(&inner,native_clock_profile::VERSION,b"NWCF",21).unwrap();
        let (msr_raw,alz_payload)=peel_ordinary_empty(&alz_raw,aldeia::VERSAO,15).unwrap();
        let (prj,msr_payload)=peel_ordinary_empty(&msr_raw,masmorra::VERSAO,7).unwrap();
        assert_eq!(save_version_of(&prj),Some(crate::projectile_archive::VERSION));
        // Exact committed chain claim retained while reconstructing CRCs.
        let rebuild=|al:&[u8],ms:&[u8]|nwc(legacy_layer(legacy_layer(prj.clone(),masmorra::VERSAO,ms),aldeia::VERSAO,al),clock_payload);
        for changed in [
            nwc(msr_raw.clone(),clock_payload), // missing ALZ1
            nwc(legacy_layer(prj.clone(),aldeia::VERSAO,alz_payload),clock_payload), // missing MSR1
            nwc(prj.clone(),clock_payload), // both missing
            nwc(legacy_layer(legacy_layer(prj.clone(),aldeia::VERSAO,alz_payload),masmorra::VERSAO,msr_payload),clock_payload), // reorder
            nwc(legacy_layer(alz_raw.clone(),aldeia::VERSAO,alz_payload),clock_payload), // repeat
            nwc(legacy_layer(msr_raw.clone(),u32::MAX,alz_payload),clock_payload), // unknown
        ]{assert!(open_scoped(&seal(changed,payload)).is_err())}
        for(at,value)in [(0,1),(8,1),(12,1),(13,0),(14,1)]{
            let mut bad=alz_payload.to_vec();bad[at]=value;assert!(open_scoped(&seal(rebuild(&bad,msr_payload),payload)).is_err());}
        let mut bad=alz_payload.to_vec();bad[4..8].copy_from_slice(&f32::NAN.to_le_bytes());assert!(open_scoped(&seal(rebuild(&bad,msr_payload),payload)).is_err());
        let mut changed=alz_payload.to_vec();changed[4..8].copy_from_slice(&0.25f32.to_le_bytes());
        let valid_shape=rebuild(&changed,msr_payload);assert_eq!(marked_chain(valid_shape.clone()).unwrap(),3);
        assert!(open_scoped(&seal(valid_shape,payload)).is_err(),"retained whole-inner witness");
        for at in [0,4,5]{let mut bad=msr_payload.to_vec();bad[at]=1;assert!(open_scoped(&seal(rebuild(alz_payload,&bad),payload)).is_err());}
        for(at,value)in[(0,1),(14,0),(14,1),(14,4),(15,payload[15]^1)]{
            let mut bad=payload.to_vec();bad[at]=value;assert!(open_scoped(&seal(inner.clone(),&bad)).is_err());}
        // Actual valid ordinary active writer shapes are not private room
        // claims. Existing old codecs can still read them in unowned saves.
        let ordinary_timer=w.aldeia.clone();
        assert!(w.aldeia.chegar(p.pos,w.seed));assert!(w.aldeia.visita.is_some());
        assert!(encode(&w,&state,&p).is_empty());w.ordinary_plain_bow_owner=false;
        assert!(game_from_bytes(&encode(&w,&clean,&p)).is_ok());
        w.aldeia=ordinary_timer;w.ordinary_plain_bow_owner=true;
        let spawner=IVec3::new(6,229,6);w.set_block_quiet(spawner,crate::masmorra::GERADOR);
        assert!(!w.masmorra.geradores.is_empty());
        assert!(encode(&w,&state,&p).is_empty());w.ordinary_plain_bow_owner=false;
        assert!(game_from_bytes(&encode(&w,&clean,&p)).is_ok());
        if let Some(dir)=std::env::var_os("TECHCRAFT_OBP_WITNESS"){
            let dir=Path::new(&dir);
            for(name,bytes)in [("alz.obp",&alz),("alz.inner",&alz_inner),("msr.obp",&msr),("msr.inner",&msr_inner),("both.obp",&both),("both.inner",&inner),("both-zero.obp",&zero),("both-zero.inner",&zero_inner),("legacy-alz.dvxl",&old_alz),("legacy-msr.dvxl",&old_msr),("legacy-alz-msr.dvxl",&old_both)]{std::fs::write(dir.join(name),bytes).unwrap();}
        }
        println!("ORDINARY_PLAIN_BOW_SCHEMA2_OK native_timer_only=1 native_generated_empty=1 mask1=1 mask2=1 mask3=1 zero=1 whole_inner_sha=1 current_unscoped=1 retained_claim_rejected=1 malformed_claims=1 old_active_unchanged=1 old_ordinary_exact=3");
    }

}
