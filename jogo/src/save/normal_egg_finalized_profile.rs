//! B4B: private raw Cow trait carrier + owned physical stock codec.
//! No actual App placement, debit, source RNG, Cow base attribute or AI.
//! Scope and expectations are separate from every old NEO1/3/FAR7 path.
use super::*;
pub(crate) const VERSION:u32=u32::from_le_bytes(*b"NEO5");
const FOOTER:&[u8;4]=b"NEO6";
// Private Creative mode marker. The old HolderLedger parser reads
// u16 count at offsets 24..26; 0xffff is outside its bounded domain.
#[cfg(feature="qa-normal-egg-creative-app")]
const CREATIVE_PREFIX:&[u8;26]=b"TC-NEO5-CREATIVE-V1\0\0\0\0\0\xff\xff";
#[cfg(feature="qa-normal-egg-creative-app")]
thread_local!{static FINAL_CREATIVE:Cell<bool>=const{Cell::new(false)};}
#[cfg(feature="qa-normal-egg-creative-two")]
const CREATIVE_TWO_PREFIX:&[u8;34]=b"TC-NEO5-CREATIVE-V2\0\0\0\0\0\xff\xff\0\0\0\0\0\0\0\0";
#[cfg(feature="qa-normal-egg-creative-two")]
thread_local!{static FINAL_CREATIVE_TWO:Cell<bool>=const{Cell::new(false)};}
thread_local!{
    static FINAL_SCOPE:Cell<Option<u128>>=const{Cell::new(None)};
    static FINAL_READ:RefCell<Option<HolderLedger>>=const{RefCell::new(None)};
    static FINAL_WRITE:RefCell<Option<HolderLedger>>=const{RefCell::new(None)};
    #[cfg(feature="qa-normal-egg-hopper-durable")]
    static FINAL_HOPPER:Cell<bool>=const{Cell::new(false)};
}
pub(crate) struct FinalizedScope{_clock:ClockScopeGuard}
impl Drop for FinalizedScope{fn drop(&mut self){
    #[cfg(feature="qa-normal-egg-hopper-durable")] FINAL_HOPPER.with(|v|v.set(false));
    #[cfg(feature="qa-normal-egg-creative-app")] FINAL_CREATIVE.with(|v|v.set(false));
    #[cfg(feature="qa-normal-egg-creative-two")] FINAL_CREATIVE_TWO.with(|v|v.set(false));
    FINAL_SCOPE.with(|v|v.set(None));
}}
pub(crate) fn begin_finalized_scope(instance:u128)->Result<FinalizedScope,SaveError>{
    if instance==0||FINAL_SCOPE.with(|v|v.get().is_some()){return Err(fail())}
    let clock=begin_clock_scope(instance)?;
    FINAL_SCOPE.with(|v|v.set(Some(instance)));Ok(FinalizedScope{_clock:clock})
}
#[cfg(feature="qa-normal-egg-hopper-durable")]
pub(crate) fn begin_hopper_scope(instance:u128)->Result<FinalizedScope,SaveError>{
    if instance!=0x1fd9_f642_3ac7_79f2_9973_4fb1_1d46_cab5||FINAL_HOPPER.with(Cell::get){return Err(fail())}
    let scope=begin_finalized_scope(instance)?;FINAL_HOPPER.with(|v|v.set(true));Ok(scope)
}
#[cfg(feature="qa-normal-egg-hopper-durable")]
pub(crate) fn hopper_scope()->bool{FINAL_HOPPER.with(Cell::get)&&scope_instance().is_some()}
#[cfg(feature="qa-normal-egg-hopper-durable")]
pub(in crate::save) fn h2_expected_tail()->bool{
    hopper_scope()&&reading()&&FINAL_READ.with(|v|v.borrow().as_ref().is_some_and(|l|
        l.rows.iter().filter(|r|matches!(r.loc,Locator::Hopper(..))).count()==1))
}
#[cfg(feature="qa-normal-egg-creative-app")]
pub(crate) fn begin_creative_scope(instance:u128)->Result<FinalizedScope,SaveError>{
    if instance!=0x1fd9_f642_3ac7_79f2_9973_4fb1_1d46_cab5||FINAL_CREATIVE.with(Cell::get){return Err(fail())}
    let scope=begin_finalized_scope(instance)?;FINAL_CREATIVE.with(|v|v.set(true));Ok(scope)
}
#[cfg(feature="qa-normal-egg-creative-two")]
pub(crate) fn begin_creative_two_scope(instance:u128)->Result<FinalizedScope,SaveError>{
    if instance!=0x1fd9_f642_3ac7_79f2_9973_4fb1_1d46_cab5||FINAL_CREATIVE_TWO.with(Cell::get){return Err(fail())}
    let scope=begin_finalized_scope(instance)?;FINAL_CREATIVE_TWO.with(|v|v.set(true));Ok(scope)
}
pub(crate) fn creative_two_scope()->bool{
    #[cfg(feature="qa-normal-egg-creative-two")] {return FINAL_CREATIVE_TWO.with(Cell::get)&&scope_instance().is_some();}
    #[cfg(not(feature="qa-normal-egg-creative-two"))] false
}
pub(crate) fn creative_scope()->bool{
    #[cfg(feature="qa-normal-egg-creative-app")] {return (FINAL_CREATIVE.with(Cell::get)||creative_two_scope())&&scope_instance().is_some();}
    #[cfg(not(feature="qa-normal-egg-creative-app"))] false
}
// Exact checked signed native direct/dispenser producer policy, restricted
// by the caller to a private fresh actual counter0 and two admissions.
// This is not an ordinary ID allocator or a reserved global namespace.
#[cfg(feature="qa-normal-egg-creative-two")]
pub(crate) fn two_counter_id(current:u64)->Option<(u64,u64)>{
    let counter=current.checked_add(1).filter(|&v|v<(1u64<<45))?;
    let id=0x0000_6800_0000_0001u64+(counter<<1);
    if id&1==0||id>u64::MAX>>1{return None}
    #[cfg(feature="qa-parrot-egg-native")]
    if !crate::save::spawn_egg_profile::parrot_id(id,counter){return None}
    Some((counter,id))
}
pub(crate) fn scope_instance()->Option<u128>{
    FINAL_SCOPE.with(Cell::get).filter(|i|scoped(*i))
}
pub(in crate::save) fn reading()->bool{
    decoding_inner()&&scope_instance().is_some_and(|i|FINAL_READ.with(|v|v.borrow().as_ref().is_some_and(|l|l.body.instance==i)))
}
pub(in crate::save) fn read_anchor_allowed(anchor:u128)->bool{reading()&&scope_instance()==Some(anchor)}
pub(in crate::save) fn has_worlds(w:&World,others:&[(&World,&SaveExtras<'_>)])->bool{
    #[cfg(feature="qa-normal-egg-finalized-app")]
    if FINAL_PROJECTION.with(|v|v.borrow().is_some()){return true}
    std::iter::once(w).chain(others.iter().map(|(w,_)|*w)).any(|w|farm_save::finalized_header(w.farm_archive()))
}
pub(in crate::save) fn has_game(g:&SaveGame)->bool{
    std::iter::once(&g.world).chain(g.others.iter().map(|d|&d.world)).any(|w|farm_save::finalized_header(w.farm_archive()))
}
fn ledger_valid(l:&HolderLedger)->bool{
    let cap=if creative_two_scope(){2}else{1};
    if creative_scope()&&(l.rows.len()!=4||l.rows.iter().map(|r|u32::from(r.stack.count)).sum::<u32>()!=65
        ||l.body.highwater>cap||l.body.claims.len()!=l.body.highwater as usize){return false}
    #[cfg(feature="qa-normal-egg-creative-two")]
    if creative_two_scope()&&l.body.claims.iter().enumerate().any(|(i,c)|
        two_counter_id(i as u64)!=Some((c.token,c.id))){return false}
    l.valid().is_ok()&&scope_instance()==Some(l.body.instance)&&l.body.pending.is_none()
        // Bounded private Cow carriers only. No ordinary cap selected.
        &&l.body.claims.len()<=cap as usize&&l.body.claims.iter().all(|c|c.dimension==Dimension::Overworld.id())
}
fn validate_worlds<'a>(active:&'a World,others:impl IntoIterator<Item=&'a World>,l:&HolderLedger)->Result<(),SaveError>{validate_worlds_mode(active,others,l,None)}
fn validate_worlds_mode<'a>(active:&'a World,others:impl IntoIterator<Item=&'a World>,l:&HolderLedger,projected:Option<&[u8]>)->Result<(),SaveError>{
    if !ledger_valid(l)||active.dimension!=Dimension::Overworld||active.seed!=197{return Err(fail())}
    let mut dims=std::collections::BTreeSet::new();
    let mut ids=std::collections::BTreeSet::new();let mut found=vec![];let mut anchors=0;
    for w in std::iter::once(active).chain(others){
        if !dims.insert(w.dimension.id())||w.seed!=w.dimension.seed_for(197){return Err(fail())}
        let raw=if w.dimension==Dimension::Overworld{projected.unwrap_or(w.farm_archive())}else{w.farm_archive()};
        if farm_save::normal_header(raw){return Err(fail())}
        let rows=if farm_save::finalized_header(raw){
            let(rows,anchor,n)=farm_save::decode_finalized(raw).map_err(|_|fail())?;
            if w.dimension!=Dimension::Overworld||n!=raw.len()||anchor!=l.body.instance{return Err(fail())}
            anchors+=1;rows
        }else if raw.is_empty(){vec![]}else{
            let(rows,n)=farm_save::decode(raw).map_err(|_|fail())?;
            if n!=raw.len(){return Err(fail())}rows
        };
        for row in rows{
            if !ids.insert(row.id){return Err(fail())}
            match row.extra{
                Some(FarmExtra::NormalEggCowFinalized{instance,token,traits})=>{
                    if w.dimension!=Dimension::Overworld||instance!=l.body.instance||row.kind!=MobKind::Cow
                        ||row.juvenile_ticks!=0||!traits.valid(){return Err(fail())}
                    found.push(Claim{token,dimension:w.dimension.id(),id:row.id});
                },
                Some(FarmExtra::NormalEggCow{..})=>return Err(fail()),
                _=>{}
            }
        }
    }
    found.sort_unstable();
    if dims.len()!=3||anchors!=1||found!=l.body.claims{return Err(fail())}Ok(())
}
fn validate_loaded(g:&SaveGame,l:&HolderLedger)->Result<(),SaveError>{
    if g.base_seed!=197||g.dimension!=Dimension::Overworld||g.player.is_none()||g.ecossistema.is_some(){return Err(fail())}
    if creative_scope()&&!g.player.as_ref().is_some_and(|p|p.survival.mode==GameMode::Creative){return Err(fail())}
    if creative_two_scope()&&!g.player.as_ref().is_some_and(|p|p.survival.use_counter==l.body.highwater){return Err(fail())}
    validate_worlds(&g.world,g.others.iter().map(|d|&d.world),l)?;
    #[cfg(feature="qa-normal-egg-hopper-durable")]
    if hopper_scope(){
        if let Some(projected)=common_hopper_profile::h2_projection(g)?{
            if h2_loaded_rows(g,&projected)?!=l.rows{return Err(fail())}return Ok(())
        }
    }
    if loaded_rows(g)?!=l.rows{return Err(fail())}Ok(())
}
fn native_clock_exact<'a>(worlds:impl IntoIterator<Item=&'a World>+Clone)->bool{
    exact_clock_worlds(worlds.clone())&&b3b_exact_occupation(worlds)
}
pub(in crate::save) fn exact_inner(g:&SaveGame)->bool{
    reading()&&FINAL_READ.with(|v|v.borrow().as_ref().is_some_and(|l|validate_loaded(g,l).is_ok()))
}
pub(in crate::save) fn write_exact(p:Option<&PlayerSave>,w:&World,e:&SaveExtras<'_>,others:&[(&World,&SaveExtras<'_>)],packed:bool)->bool{
    if packed||scope_instance().is_none(){return false}
    if creative_scope()&&!p.is_some_and(|p|p.survival.mode==GameMode::Creative){return false}
    #[cfg(feature="qa-normal-egg-finalized-app")]
    let projection=FINAL_PROJECTION.with(|v|v.borrow().clone());
    #[cfg(feature="qa-normal-egg-finalized-app")]
    if projection.as_ref().is_some_and(|p|p.prior.as_slice()!=w.farm_archive()){return false}
    #[cfg(feature="qa-normal-egg-finalized-app")]
    let projected=projection.as_ref().map(|p|p.next.as_slice());
    #[cfg(not(feature="qa-normal-egg-finalized-app"))]
    let projected=None;
    FINAL_WRITE.with(|v|v.borrow().as_ref().is_some_and(|l|{
        (!creative_two_scope()||p.is_some_and(|p|p.survival.use_counter==l.body.highwater))
            &&validate_worlds_mode(w,others.iter().map(|(w,_)|*w),l,projected).is_ok()
            &&native_clock_exact(std::iter::once(w).chain(others.iter().map(|(w,_)|*w)))
            &&live_rows(p,w,e,others).is_ok_and(|r|r==l.rows)
    }))
}
// Exact existing supported chain only; NEO3, NEO1, SEG1 and every
// other outer remain outside this profile even if their CRC is valid.
fn inner(raw:&[u8])->bool{
    let Ok(occ)=strip_native(raw,occupation_profile::VERSION,b"OCCF",13,13+crate::slime_population::MAX_OCCUPIED_ROWS*16)else{return false};
    if save_version_of(&occ)!=Some(native_clock_profile::VERSION){return false}
    let Ok(clock)=strip_native(&occ,native_clock_profile::VERSION,b"NWCF",21,21)else{return false};
    if save_version_of(&clock)==Some(common_hopper_profile::VERSION){
        let Ok(base)=strip_native(&clock,common_hopper_profile::VERSION,b"HPCF",4+13+40,65_536*(13+4*50)+4)else{return false};
        return save_version_of(&base).is_some_and(ordinary_inner)
    }
    save_version_of(&clock).is_some_and(ordinary_inner)
}
fn split(raw:&[u8])->Result<(Vec<u8>,HolderLedger),SaveError>{
    if save_version_of(raw)!=Some(VERSION)||raw.len()<8+16+28{return Err(fail())}
    let end=raw.len()-4;if crc32(&raw[..end]).to_le_bytes()!=raw[end..]{return Err(SaveError::ChecksumMismatch)}
    let f=end-12;if &raw[f+8..end]!=FOOTER{return Err(fail())}
    let n=u32::from_le_bytes(raw[f..f+4].try_into().unwrap())as usize;
    let v=u32::from_le_bytes(raw[f+4..f+8].try_into().unwrap());
    if !(28..=MAX_PAYLOAD).contains(&n)||v!=occupation_profile::VERSION{return Err(fail())}
    let start=f.checked_sub(n).filter(|&x|x>=8).ok_or_else(fail)?;
    let payload=&raw[start..f];
    #[cfg(feature="qa-normal-egg-creative-two")]
    let payload=if creative_two_scope(){payload.strip_prefix(CREATIVE_TWO_PREFIX.as_slice()).ok_or_else(fail)?}else{payload};
    #[cfg(feature="qa-normal-egg-creative-app")]
    let payload=if creative_scope()&&!creative_two_scope(){payload.strip_prefix(CREATIVE_PREFIX.as_slice()).ok_or_else(fail)?}else{payload};
    let l=HolderLedger::parse(payload)?;
    let mut base=raw[..start].to_vec();base[4..8].copy_from_slice(&v.to_le_bytes());let crc=crc32(&base);base.extend(crc.to_le_bytes());
    if !inner(&base){return Err(fail())}
    #[cfg(feature="qa-normal-egg-hopper-durable")]
    if l.rows.iter().any(|r|matches!(r.loc,Locator::Hopper(..))){
        let occ=strip_native(&base,occupation_profile::VERSION,b"OCCF",13,13+crate::slime_population::MAX_OCCUPIED_ROWS*16)?;
        let clock=strip_native(&occ,native_clock_profile::VERSION,b"NWCF",21,21)?;
        if save_version_of(&clock)!=Some(common_hopper_profile::VERSION){return Err(fail())}
    }
    Ok((base,l))
}
fn raw_wrap(base:&[u8],l:&HolderLedger)->Result<Vec<u8>,SaveError>{
    if !inner(base)||!ledger_valid(l){return Err(fail())}
    let payload=l.bytes()?;
    #[cfg(feature="qa-normal-egg-creative-two")]
    let payload=if creative_two_scope(){
        let mut prefixed=CREATIVE_TWO_PREFIX.to_vec();prefixed.extend(payload);
        if prefixed.len()>MAX_PAYLOAD{return Err(fail())}prefixed
    }else{payload};
    #[cfg(feature="qa-normal-egg-creative-app")]
    let payload=if creative_scope()&&!creative_two_scope(){
        let mut prefixed=CREATIVE_PREFIX.to_vec();prefixed.extend(payload);
        if prefixed.len()>MAX_PAYLOAD{return Err(fail())}prefixed
    }else{payload};
    let v=save_version_of(base).ok_or_else(fail)?;
    let mut out=base[..base.len()-4].to_vec();out[4..8].copy_from_slice(&VERSION.to_le_bytes());
    out.extend(&payload);out.extend((payload.len()as u32).to_le_bytes());out.extend(v.to_le_bytes());out.extend(FOOTER);
    let crc=crc32(&out);out.extend(crc.to_le_bytes());Ok(out)
}
fn read_owned(raw:&[u8])->Result<(SaveGame,HolderLedger),SaveError>{
    if decoding_inner()||scope_instance().is_none(){return Err(fail())}
    let (base,l)=split(raw)?;if !ledger_valid(&l){return Err(fail())}
    let _inner=begin(&INNER)?;let _read=expect(&FINAL_READ,&l)?;
    let mut g=game_from_bytes(&base)?;
    validate_loaded(&g,&l)?;
    if !native_clock_exact(std::iter::once(&g.world).chain(g.others.iter().map(|d|&d.world)))||raw_wrap(&base,&l)?.as_slice()!=raw{return Err(fail())}
    g.versao=VERSION;Ok((g,l))
}
pub(in crate::save) fn decode(raw:&[u8])->Result<SaveGame,SaveError>{read_owned(raw).map(|v|v.0)}
fn materialize(w:&World,p:&PlayerSave,e:&SaveExtras<'_>,others:&[(&World,&SaveExtras<'_>)],l:&HolderLedger)->Result<(Vec<u8>,Vec<u8>),SaveError>{
    materialize_with(w,p,e,others,l,&Weather::new(197),&Default::default())
}
fn materialize_with(w:&World,p:&PlayerSave,e:&SaveExtras<'_>,others:&[(&World,&SaveExtras<'_>)],l:&HolderLedger,weather:&Weather,progress:&DiscoverySave)->Result<(Vec<u8>,Vec<u8>),SaveError>{
    let _expect=expect(&FINAL_WRITE,l)?;
    if !write_exact(Some(p),w,e,others,false){return Err(fail())}
    let base=game_to_bytes_with_discoveries(197,w,p,e,others,weather,None,progress)?;
    let full=raw_wrap(&base,l)?;
    let(g,decoded)=read_owned(&full)?;
    #[cfg(feature="qa-normal-egg-finalized-app")]
    let projection=FINAL_PROJECTION.with(|v|v.borrow().clone());
    #[cfg(feature="qa-normal-egg-finalized-app")]
    let expected=projection.as_ref().map(|p|p.next.as_slice()).unwrap_or(w.farm_archive());
    #[cfg(not(feature="qa-normal-egg-finalized-app"))]
    let expected=w.farm_archive();
    if decoded!=*l||g.world.farm_archive()!=expected||g.world.native_clock!=w.native_clock||g.world.engine_occupation!=w.engine_occupation{return Err(fail())}
    #[cfg(feature="qa-normal-egg-hopper-durable")]
    if hopper_scope(){
        let mut dims=vec![(w,e.tech.ok_or_else(fail)?)];
        for (w,e) in others{dims.push((*w,e.tech.ok_or_else(fail)?));}
        if common_hopper_profile::h2_snapshot(dims)?!=common_hopper_profile::h2_loaded_snapshot(&g)?{return Err(fail())}
    }
    Ok((base,full))
}
fn regular(path:&Path)->bool{
    let Ok(m)=path.symlink_metadata()else{return false};
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return false}}
    m.file_type().is_file()
}
fn unchanged(path:&Path,prior:Option<&[u8]>)->bool{
    matches!(path.with_extension("tmp").symlink_metadata(),Err(e) if e.kind()==std::io::ErrorKind::NotFound)
        &&match prior{Some(b)=>regular(path)&&std::fs::read(path).is_ok_and(|v|v==b),None=>matches!(path.symlink_metadata(),Err(e) if e.kind()==std::io::ErrorKind::NotFound)}
}
fn persist(path:&Path,prior:Option<&[u8]>,raw:&[u8])->Result<(),SaveError>{
    if !unchanged(path,prior){return Err(fail())}
    read_owned(raw)?;
    if !unchanged(path,prior){return Err(fail())}
    checked_save_write_in_scope(path,raw,&[VERSION])
}

#[cfg(feature="qa-normal-egg-finalized-app")]
#[derive(Clone)]
struct Projection{prior:Vec<u8>,next:Vec<u8>}
#[cfg(feature="qa-normal-egg-finalized-app")]
thread_local!{static FINAL_PROJECTION:RefCell<Option<Projection>>=const{RefCell::new(None)};}
#[cfg(feature="qa-normal-egg-finalized-app")]
struct ProjectionGuard;
#[cfg(feature="qa-normal-egg-finalized-app")]
impl Drop for ProjectionGuard{fn drop(&mut self){FINAL_PROJECTION.with(|v|*v.borrow_mut()=None);}}
#[cfg(feature="qa-normal-egg-finalized-app")]
fn projection(prior:&[u8],next:Vec<u8>)->Result<ProjectionGuard,SaveError>{
    if scope_instance().is_none()||FINAL_PROJECTION.with(|v|v.borrow().is_some()){return Err(fail())}
    FINAL_PROJECTION.with(|v|*v.borrow_mut()=Some(Projection{prior:prior.to_vec(),next}));Ok(ProjectionGuard)
}
#[cfg(feature="qa-normal-egg-finalized-app")]
pub(in crate::save) fn projected_farm(w:&World,others:&[(&World,&SaveExtras<'_>)])->Result<Option<Vec<u8>>,SaveError>{
    let Some(p)=FINAL_PROJECTION.with(|v|v.borrow().clone())else{return Ok(None)};
    let l=FINAL_WRITE.with(|v|v.borrow().clone()).ok_or_else(fail)?;
    if p.prior.as_slice()!=w.farm_archive(){return Err(fail())}
    validate_worlds_mode(w,others.iter().map(|(w,_)|*w),&l,Some(&p.next))?;
    Ok(Some(p.next))
}
#[cfg(feature="qa-normal-egg-finalized-app")]
fn witness_from_rows(rows:&[OwnedRow])->Result<B3bWitness,SaveError>{
    #[cfg(feature="qa-normal-egg-hopper-durable")]
    if hopper_scope()&&(rows.len()==5||rows.iter().any(|r|matches!(r.loc,Locator::Hopper(..)))){return h2_from_rows(rows)}
    B3bWitness::new(rows.iter().map(|r|{
        let place=match r.loc{Locator::Main(i)=>B3bPlace::Main(i),Locator::Offhand=>B3bPlace::Offhand,
            Locator::Chest(d,p,i)=>B3bPlace::Chest(d,p,i),Locator::Drop(d,i)=>B3bPlace::Drop(d,i),
            #[cfg(feature="qa-normal-egg-hopper-durable")] Locator::Hopper(d,p,i)=>B3bPlace::Hopper(d,p,i)};
        (place,r.stack,r.drop)
    }).collect())
}
#[cfg(feature="qa-normal-egg-finalized-app")]
pub(crate) fn app_witness_after_debit(before:&B3bWitness,selected:usize,original:ItemStack,next:ItemStack)->Result<B3bWitness,SaveError>{
    if original.item!=spawn_egg::COW||original.count!=31||next.item!=spawn_egg::COW||next.count!=30
        ||before.total()!=65||before.len()!=4||selected>=9{return Err(fail())}
    let mut rows=before.owned_rows().to_vec();
    let r=rows.iter_mut().find(|r|r.loc==Locator::Main(selected as u16)).ok_or_else(fail)?;
    if r.stack!=original{return Err(fail())}r.stack=next;
    let out=witness_from_rows(&rows)?;if out.total()!=64||out.len()!=4{return Err(fail())}Ok(out)
}
#[cfg(feature="qa-normal-egg-creative-app")]
pub(crate) fn app_witness_after_creative(before:&B3bWitness,selected:usize,original:ItemStack,next:ItemStack)->Result<B3bWitness,SaveError>{
    if !creative_scope()||original.item!=spawn_egg::COW||original.count!=31||next!=original
        ||before.total()!=65||before.len()!=4||selected>=9{return Err(fail())}
    if before.owned_rows().iter().filter(|r|r.loc==Locator::Main(selected as u16)&&r.stack==original).count()!=1{return Err(fail())}
    Ok(before.clone())
}
#[cfg(feature="qa-normal-egg-finalized-app")]
use crate::normal_egg_origin_core as origin;
#[cfg(feature="qa-normal-egg-finalized-app")]
fn app_ledger(snapshot:&origin::Snapshot,witness:&B3bWitness)->Result<HolderLedger,SaveError>{app_ledger_mode(snapshot,witness,false)}
#[cfg(feature="qa-normal-egg-finalized-app")]
fn app_ledger_mode(snapshot:&origin::Snapshot,witness:&B3bWitness,retired:bool)->Result<HolderLedger,SaveError>{
    if retired&&(creative_scope()||!cfg!(feature="qa-normal-egg-finalized-retirement")||snapshot.highwater!=1||!snapshot.live.is_empty()){return Err(fail())}
    let stock=if creative_scope(){65}else{65-snapshot.highwater.min(1) as u32};
    let cap=if creative_two_scope(){2}else{1};
    if !snapshot.items.is_empty()||snapshot.highwater>cap||(!retired&&snapshot.live.len()!=snapshot.highwater as usize)
        ||snapshot.issued.len()!=snapshot.live.len()||witness.total()!=stock{return Err(fail())}
    let mut shape=witness.len()==4;
    #[cfg(feature="qa-normal-egg-hopper-durable")]
    if hopper_scope()&&snapshot.highwater==1&&!retired{
        shape=h2_from_rows(witness.owned_rows()).is_ok();
    }
    if !shape{return Err(fail())}
    let claims=snapshot.live.iter().zip(&snapshot.issued).map(|(c,i)|{
        let origin::Key::Mob(id)=c.key else{return Err(fail())};
        if c.token!=i.token||c.key!=i.key||c.kind!=origin::Kind::Mob(MobKind::Cow)||c.dimension!=Dimension::Overworld{return Err(fail())}
        Ok(Claim{token:c.token,dimension:c.dimension.id(),id})
    }).collect::<Result<Vec<_>,_>>()?;
    let l=HolderLedger{body:Ledger{instance:snapshot.instance.raw(),highwater:snapshot.highwater,claims,pending:None},rows:witness.owned_rows().to_vec()};
    if !ledger_valid(&l){return Err(fail())}Ok(l)
}
#[cfg(feature="qa-normal-egg-finalized-app")]
#[derive(Clone,Debug)]
pub(crate) struct AppCheckpoint{
    pub(crate) bytes:Vec<u8>,pub(crate) anchor:Vec<u8>,pub(crate) witness:B3bWitness,pub(crate) body:origin::Snapshot,
    pub(crate) rows:Vec<FarmRecord>,pub(crate) clock:crate::native_world_clock::Clock,
    pub(crate) occupation:crate::slime_population::EngineOccupation,
    #[cfg(feature="qa-normal-egg-hopper-durable")]
    pub(crate) h2_native:Option<H2Native>,
}
#[cfg(feature="qa-normal-egg-finalized-app")]
pub(crate) fn app_read(raw:&[u8],instance:u128)->Result<AppCheckpoint,SaveError>{
    app_read_mode(raw,instance,false)
}
#[cfg(feature="qa-normal-egg-finalized-app")]
pub(crate) fn app_read_mode(raw:&[u8],instance:u128,retired:bool)->Result<AppCheckpoint,SaveError>{
    if scope_instance()!=Some(instance){return Err(fail())}
    let(g,l)=read_owned(raw)?;
    let token_instance=origin::Instance::from_observed(instance).ok_or_else(fail)?;
    let live:Vec<_>=l.body.claims.iter().map(|c|origin::Claim{token:c.token,key:origin::Key::Mob(c.id),
        dimension:Dimension::Overworld,kind:origin::Kind::Mob(MobKind::Cow)}).collect();
    let issued=live.iter().map(|c|origin::Issued{token:c.token,key:c.key}).collect();
    let body=origin::Snapshot{instance:token_instance,highwater:l.body.highwater,issued,live,items:vec![]};
    let witness=witness_from_rows(&l.rows)?;
    if app_ledger_mode(&body,&witness,retired)?!=l{return Err(fail())}
    Ok(AppCheckpoint{bytes:raw.to_vec(),anchor:g.world.farm_archive().to_vec(),rows:g.world.farm_records(),witness,body,
        clock:g.world.native_clock.ok_or_else(fail)?,occupation:g.world.engine_occupation.clone().ok_or_else(fail)?,
        #[cfg(feature="qa-normal-egg-hopper-durable")]
        h2_native:if hopper_scope(){Some(common_hopper_profile::h2_loaded_snapshot(&g)?)}else{None}})
}
#[cfg(feature="qa-normal-egg-finalized-app")]
pub(crate) fn app_strip(raw:&[u8],instance:u128)->Result<Vec<u8>,SaveError>{app_read(raw,instance)?;split(raw).map(|x|x.0)}
#[cfg(feature="qa-normal-egg-finalized-retirement")]
pub(crate) fn app_retired_strip(raw:&[u8],instance:u128)->Result<Vec<u8>,SaveError>{app_read_mode(raw,instance,true)?;split(raw).map(|x|x.0)}
#[cfg(feature="qa-normal-egg-finalized-app")]
pub(crate) fn app_numeric(raw:&[u8],instance:u128)->Result<Vec<u8>,SaveError>{
    let base=app_strip(raw,instance)?;
    let occ=strip_native(&base,occupation_profile::VERSION,b"OCCF",13,13+crate::slime_population::MAX_OCCUPIED_ROWS*16)?;
    let clock=strip_native(&occ,native_clock_profile::VERSION,b"NWCF",21,21)?;
    if save_version_of(&clock)==Some(common_hopper_profile::VERSION){
        strip_native(&clock,common_hopper_profile::VERSION,b"HPCF",4+13+40,65_536*(13+4*50)+4)
    }else{Ok(clock)}
}
#[cfg(feature="qa-normal-egg-finalized-app")]
pub(crate) fn app_forged_old(raw:&[u8],instance:u128)->Result<Vec<u8>,SaveError>{
    app_forged_old_mode(raw,instance,false)
}
#[cfg(feature="qa-normal-egg-finalized-app")]
pub(crate) fn app_forged_old_mode(raw:&[u8],instance:u128,retired:bool)->Result<Vec<u8>,SaveError>{
    app_read_mode(raw,instance,retired)?;let(base,l)=split(raw)?;let p=l.bytes()?;let v=save_version_of(&base).ok_or_else(fail)?;
    let mut o=base[..base.len()-4].to_vec();o[4..8].copy_from_slice(&super::VERSION.to_le_bytes());o.extend(&p);o.extend((p.len()as u32).to_le_bytes());o.extend(v.to_le_bytes());o.extend(b"NEO4");
    let crc=crc32(&o);o.extend(crc.to_le_bytes());Ok(o)
}
#[cfg(feature="qa-normal-egg-finalized-app")]
pub(crate) struct AppCommit{pub(crate) checkpoint:AppCheckpoint,pub(crate) previous_farm:Vec<u8>}
#[cfg(feature="qa-normal-egg-finalized-app")]
#[allow(clippy::too_many_arguments)]
pub(crate) fn app_persist(path:&Path,prior:&[u8],prior_farm:&[u8],rows:&[FarmRecord],body:&origin::Snapshot,witness:&B3bWitness,
    w:&World,p:&PlayerSave,e:&SaveExtras<'_>,others:&[(&World,&SaveExtras<'_>)],weather:&Weather,progress:&DiscoverySave)->Result<AppCommit,SaveError>{
    app_persist_mode(path,prior,prior_farm,rows,body,witness,w,p,e,others,weather,progress,false)
}
#[cfg(feature="qa-normal-egg-finalized-app")]
#[allow(clippy::too_many_arguments)]
pub(crate) fn app_persist_mode(path:&Path,prior:&[u8],prior_farm:&[u8],rows:&[FarmRecord],body:&origin::Snapshot,witness:&B3bWitness,
    w:&World,p:&PlayerSave,e:&SaveExtras<'_>,others:&[(&World,&SaveExtras<'_>)],weather:&Weather,progress:&DiscoverySave,retired:bool)->Result<AppCommit,SaveError>{
    let l=app_ledger_mode(body,witness,retired)?;
    if !unchanged(path,Some(prior))||w.farm_archive()!=prior_farm||farm_save::normal_header(prior_farm){return Err(fail())}
    let previous=save_version_of(prior).ok_or_else(fail)?;
    if previous==occupation_profile::VERSION{
        if body.highwater!=0||farm_save::finalized_header(prior_farm){return Err(fail())}
        if creative_two_scope(){
            let source=game_from_bytes(prior)?;
            if !source.player.as_ref().is_some_and(|p|p.survival.mode==GameMode::Creative&&p.survival.use_counter==0)
                ||p.survival.use_counter!=0{return Err(fail())}
        }
        let backup=version_backup_path(path,previous);
        if backup.symlink_metadata().is_ok()&&(!regular(&backup)||!std::fs::read(&backup).is_ok_and(|b|b==prior)){return Err(fail())}
    }else if previous==VERSION{
        let saved=if retired{app_read(prior,body.instance.raw()).or_else(|_|app_read_mode(prior,body.instance.raw(),true))?}else{app_read(prior,body.instance.raw())?};
        if saved.anchor.as_slice()!=prior_farm||saved.body.highwater>body.highwater{return Err(fail())}
        if creative_two_scope(){
            if retired||p.survival.use_counter!=body.highwater||saved.witness!=*witness{return Err(fail())}
            if body.highwater==saved.body.highwater.checked_add(1).ok_or_else(fail)?{
                if body.highwater>2||body.live.len()!=saved.body.live.len()+1||body.issued.len()!=saved.body.issued.len()+1
                    ||!body.live.starts_with(&saved.body.live)||!body.issued.starts_with(&saved.body.issued)
                    ||rows.len()!=saved.rows.len()+1||saved.rows.iter().any(|r|!rows.contains(r)){return Err(fail())}
                let found=saved.witness.owned_rows().iter().filter_map(|r|match r.loc{
                    Locator::Main(i) if i<9&&r.stack.item==spawn_egg::COW&&r.stack.count==31=>Some((i as usize,r.stack)),_=>None}).collect::<Vec<_>>();
                if found.len()!=1{return Err(fail())}
                #[cfg(feature="qa-normal-egg-creative-two")]
                if app_witness_after_creative(&saved.witness,found[0].0,found[0].1,found[0].1)?!=*witness{return Err(fail())}
            }else if saved.body!=*body||saved.rows.as_slice()!=rows{return Err(fail())}
        }else if saved.body.highwater==0&&body.highwater==1{
            if retired{return Err(fail())}
            let candidates:Vec<_>=saved.witness.owned_rows().iter().filter_map(|r|match r.loc{
                Locator::Main(i) if i<9&&r.stack.item==spawn_egg::COW&&r.stack.count==31=>Some((i as usize,r.stack)),_=>None}).collect();
            if candidates.len()!=1{return Err(fail())}
            let (slot,original)=candidates[0];
            if creative_scope(){
                #[cfg(feature="qa-normal-egg-creative-app")]
                if app_witness_after_creative(&saved.witness,slot,original,original)?!=*witness{return Err(fail())}
                #[cfg(not(feature="qa-normal-egg-creative-app"))] return Err(fail());
            }else{
                let mut next=original;next.count=30;
                if app_witness_after_debit(&saved.witness,slot,original,next)?!=*witness{return Err(fail())}
            }
        }else if retired&&saved.body.highwater==1&&saved.body.live.len()==1{
            if saved.witness!=*witness||!body.live.is_empty()||!body.issued.is_empty(){return Err(fail())}
        }else if saved.body!=*body||saved.witness!=*witness{return Err(fail())}

    }else{return Err(fail())}
    let next=farm_save::encode_finalized(rows,body.instance.raw()).map_err(|_|fail())?;
    let _projection=projection(prior_farm,next.clone())?;
    let(_,full)=materialize_with(w,p,e,others,&l,weather,progress)?;
    let checkpoint=app_read_mode(&full,body.instance.raw(),retired)?;
    if checkpoint.anchor!=next||checkpoint.witness!=*witness||checkpoint.body!=*body||checkpoint.rows!=rows
        ||w.farm_archive()!=prior_farm||!unchanged(path,Some(prior)){return Err(fail())}
    checked_save_write_in_scope(path,&full,&[VERSION])?;
    Ok(AppCommit{checkpoint,previous_farm:prior_farm.to_vec()})
}


#[cfg(feature="qa-normal-egg-hopper-durable")]
pub(crate) type H2Native=common_hopper_profile::H2Native;
#[cfg(feature="qa-normal-egg-hopper-durable")]
pub(crate) fn h2_native_snapshot<'a>(dims:impl IntoIterator<Item=(&'a World,&'a TechState)>)->Result<H2Native,SaveError>{
    common_hopper_profile::h2_snapshot(dims)
}
#[cfg(feature="qa-normal-egg-hopper-durable")]
fn h2_from_rows(rows:&[OwnedRow])->Result<B3bWitness,SaveError>{
    B3bWitness::h2_new(rows.iter().map(|r|{
        let p=match r.loc{Locator::Main(i)=>B3bPlace::Main(i),Locator::Offhand=>B3bPlace::Offhand,
            Locator::Chest(d,p,i)=>B3bPlace::Chest(d,p,i),Locator::Drop(d,i)=>B3bPlace::Drop(d,i),
            Locator::Hopper(d,p,i)=>B3bPlace::Hopper(d,p,i)};
        (p,r.stack,r.drop)
    }).collect())
}
#[cfg(feature="qa-normal-egg-hopper-durable")]
fn h2_locator(p:B3bPlace)->Result<Locator,SaveError>{
    match p{B3bPlace::Main(i)=>Ok(Locator::Main(i)),B3bPlace::Chest(d,p,i) if d==0=>Ok(Locator::Chest(d,p,i)),
        B3bPlace::Hopper(d,p,i) if d==0=>Ok(Locator::Hopper(d,p,i)),_=>Err(fail())}
}
#[cfg(feature="qa-normal-egg-hopper-durable")]
fn h2_predict(before:&B3bWitness,from:B3bPlace,to:B3bPlace)->Result<B3bWitness,SaveError>{
    let source=h2_locator(from)?;let target=h2_locator(to)?;
    if !matches!((source,target),(Locator::Main(_),Locator::Chest(..))|(Locator::Chest(..),Locator::Main(_))
        |(Locator::Main(_),Locator::Hopper(..))|(Locator::Hopper(..),Locator::Main(_))
        |(Locator::Chest(..),Locator::Hopper(..))|(Locator::Hopper(..),Locator::Chest(..))){return Err(fail())}
    h2_from_rows(before.owned_rows())?;
    let mut rows=before.owned_rows().to_vec();let i=rows.iter().position(|r|r.loc==source).ok_or_else(fail)?;
    let mut one=rows[i].stack;one.count=1;
    if rows[i].stack.count==1{rows.remove(i);}else{rows[i].stack.count-=1;}
    if let Some(r)=rows.iter_mut().find(|r|r.loc==target){
        if matches!(target,Locator::Hopper(..))||r.stack.count>=64||!valid_stack(r.stack,&ItemRegistry::new()){return Err(fail())}
        r.stack.count+=1;
    }else{rows.push(OwnedRow{loc:target,stack:one,drop:None});}
    h2_from_rows(&rows)
}
#[cfg(feature="qa-normal-egg-hopper-durable")]
#[derive(Clone,Debug,PartialEq,Eq)]
pub(crate) struct H2Receipt{epoch:u64,ordinal:usize,from:B3bPlace,to:B3bPlace,before:B3bWitness,after:B3bWitness}
#[cfg(feature="qa-normal-egg-hopper-durable")]
impl H2Receipt{pub(crate) fn after(&self)->&B3bWitness{&self.after}}
#[cfg(feature="qa-normal-egg-hopper-durable")]
pub(crate) fn h2_receipt(before:&B3bWitness,from:B3bPlace,to:B3bPlace,epoch:u64,ordinal:usize)->Result<H2Receipt,SaveError>{
    if epoch==0||ordinal>=16{return Err(fail())}
    let after=h2_predict(before,from,to)?;
    Ok(H2Receipt{epoch,ordinal,from,to,before:before.clone(),after})
}
#[cfg(feature="qa-normal-egg-hopper-durable")]
pub(crate) fn h2_chain(start:&B3bWitness,end:&B3bWitness,epoch:u64,receipts:&[H2Receipt])->Result<(),SaveError>{
    if receipts.len()>16{return Err(fail())}
    let mut expected=start;
    for (i,r) in receipts.iter().enumerate(){
        if r.epoch!=epoch||r.ordinal!=i||&r.before!=expected||h2_predict(expected,r.from,r.to)?!=r.after{return Err(fail())}
        expected=&r.after;
    }
    if expected!=end{return Err(fail())}Ok(())
}
#[cfg(feature="qa-normal-egg-hopper-durable")]
#[allow(clippy::too_many_arguments)]
pub(crate) fn app_persist_h2(path:&Path,prior:&[u8],prior_farm:&[u8],rows:&[FarmRecord],body:&origin::Snapshot,witness:&B3bWitness,
    w:&World,p:&PlayerSave,e:&SaveExtras<'_>,others:&[(&World,&SaveExtras<'_>)],weather:&Weather,progress:&DiscoverySave,
    epoch:u64,receipts:&[H2Receipt])->Result<AppCommit,SaveError>{
    if !hopper_scope()||body.highwater!=1||body.live.len()!=1||save_version_of(prior)!=Some(VERSION)
        ||!unchanged(path,Some(prior))||w.farm_archive()!=prior_farm||farm_save::normal_header(prior_farm){return Err(fail())}
    let saved=app_read(prior,body.instance.raw())?;
    if saved.body!=*body||saved.anchor.as_slice()!=prior_farm{return Err(fail())}
    h2_chain(&saved.witness,witness,epoch,receipts)?;
    let l=app_ledger_mode(body,witness,false)?;
    let next=farm_save::encode_finalized(rows,body.instance.raw()).map_err(|_|fail())?;
    let _projection=projection(prior_farm,next.clone())?;
    let (_,full)=materialize_with(w,p,e,others,&l,weather,progress)?;
    let checkpoint=app_read(&full,body.instance.raw())?;
    let mut dims=vec![(w,e.tech.ok_or_else(fail)?)];for (w,e) in others{dims.push((*w,e.tech.ok_or_else(fail)?));}
    if checkpoint.anchor!=next||checkpoint.witness!=*witness||checkpoint.body!=*body||checkpoint.rows!=rows
        ||checkpoint.h2_native.as_ref()!=Some(&h2_native_snapshot(dims)?)
        ||w.farm_archive()!=prior_farm||!unchanged(path,Some(prior)){return Err(fail())}
    checked_save_write_in_scope(path,&full,&[VERSION])?;
    Ok(AppCommit{checkpoint,previous_farm:prior_farm.to_vec()})
}


#[cfg(feature="qa-normal-egg-hopper-durable")]
fn h2_envelope(base:&[u8],version:u32,foot:&[u8;4],payload:&[u8])->Vec<u8>{
    let inner=save_version_of(base).unwrap();let mut out=base[..base.len()-4].to_vec();
    out[4..8].copy_from_slice(&version.to_le_bytes());out.extend(payload);out.extend((payload.len()as u32).to_le_bytes());
    out.extend(inner.to_le_bytes());out.extend(foot);let c=crc32(&out);out.extend(c.to_le_bytes());out
}
#[cfg(feature="qa-normal-egg-hopper-durable")]
fn h2_payload(raw:&[u8])->&[u8]{let f=raw.len()-16;let n=u32::from_le_bytes(raw[f..f+4].try_into().unwrap())as usize;&raw[f-n..f]}
#[cfg(feature="qa-normal-egg-hopper-durable")]
pub(crate) fn h2_codec_refusals(raw:&[u8])->Result<(),SaveError>{
    if !hopper_scope(){return Err(fail())}
    let (base,l)=split(raw)?;let Some(row)=l.rows.last().filter(|r|matches!(r.loc,Locator::Hopper(..)))else{return Err(fail())};
    let Locator::Hopper(d,p,slot)=row.loc else{return Err(fail())};
    assert_eq!(d,0);assert_eq!(row.stack.count,1);
    let original=l.bytes()?;let at=original.len()-27;assert_eq!(original[at],5);assert_eq!(original[at+1],d);assert_eq!(original[at+14],slot);
    let mut cases=vec![];
    for (offset,v) in [(at,3),(at+1,1),(at+14,(slot+1)%5),(at+14,5)]{
        let mut bad=original.clone();bad[offset]=v;cases.push(h2_envelope(&base,VERSION,FOOTER,&bad));
    }
    let mut bad=original.clone();let x=p[0].checked_add(1).ok_or_else(fail)?;bad[at+2..at+6].copy_from_slice(&x.to_le_bytes());cases.push(h2_envelope(&base,VERSION,FOOTER,&bad));
    let mut bad=original.clone();let count_at=26+17*l.body.claims.len();let count=u16::from_le_bytes(bad[count_at..count_at+2].try_into().unwrap());bad[count_at..count_at+2].copy_from_slice(&(count+1).to_le_bytes());bad.extend(&original[at..]);cases.push(h2_envelope(&base,VERSION,FOOTER,&bad));
    let mut corrupt=raw.to_vec();let end=corrupt.len()-1;corrupt[end]^=1;cases.push(corrupt);
    let n=strip_native(&base,occupation_profile::VERSION,b"OCCF",13,13+crate::slime_population::MAX_OCCUPIED_ROWS*16)?;
    let h=strip_native(&n,native_clock_profile::VERSION,b"NWCF",21,21)?;
    let core=strip_native(&h,common_hopper_profile::VERSION,b"HPCF",4+13+40,65_536*(13+4*50)+4)?;
    let chain=|inner:&[u8]|{let n2=h2_envelope(inner,native_clock_profile::VERSION,b"NWCF",h2_payload(&n));let b2=h2_envelope(&n2,occupation_profile::VERSION,b"OCCF",h2_payload(&base));h2_envelope(&b2,VERSION,FOOTER,&original)};
    cases.push(chain(&core)); // actual tag retained, authenticated HPC removed.
    let mut hbad=h2_payload(&h).to_vec();hbad[0..4].copy_from_slice(&0u32.to_le_bytes());
    cases.push(chain(&h2_envelope(&core,common_hopper_profile::VERSION,b"HPCF",&hbad)));
    let mut trailing=h2_payload(&h).to_vec();trailing.push(0);
    cases.push(chain(&h2_envelope(&core,common_hopper_profile::VERSION,b"HPCF",&trailing)));
    // Reencode the actual bounded row payload with one extra/relocated
    // native tail Cow, keeping all enveloping CRCs valid and ledger unchanged.
    let payload=h2_payload(&h);let mut r=Reader{data:payload,at:0};let count=r.u32()?;let mut wrong=vec![];wrong.extend(count.to_le_bytes());let mut changed=false;
    let mut duplicate=vec![];duplicate.extend((count+1).to_le_bytes());
    for _ in 0..count{
        let start=r.at;let dd=r.u8()?;let pos=r.ivec3(0)?;let mut tail=[None;4];for s in &mut tail{*s=r.slot(5)?;}
        let stop=r.at;
        duplicate.extend(&payload[start..stop]);
        if dd==d&&[pos.x,pos.y,pos.z]==p {
            assert!(!changed);changed=true;
            duplicate.extend(&payload[start..stop]); // duplicate ordered address refusal.
            wrong.extend(&payload[start..start+13]);
            if slot>0{assert_eq!(tail[(slot-1)as usize],Some(row.stack));let mut two=row.stack;two.count=2;tail[(slot-1)as usize]=Some(two);}
            else {let t=tail.iter_mut().find(|s|s.is_none()).ok_or_else(fail)?;*t=Some(row.stack);}
            for s in tail{write_slot(&mut wrong,s);}
        }else{wrong.extend(&payload[start..stop]);}
    }
    assert!(changed&&r.at==payload.len());
    cases.push(chain(&h2_envelope(&core,common_hopper_profile::VERSION,b"HPCF",&wrong)));
    cases.push(chain(&h2_envelope(&core,common_hopper_profile::VERSION,b"HPCF",&duplicate)));
    for b in &cases{assert!(game_from_bytes(b).is_err(),"H2 malformed native/tag vector accepted");}
    assert!(game_from_bytes(raw).is_ok());
    println!("NORMAL_EGG_H2_CODEC_REFUSALS_OK slot={} wrong_tag_dim_pos_slot_duplicate=6 invalid_crc=1 missing_HPC=1 native_count_trailing_wrong_tail_duplicate=4",slot);
    Ok(())
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::{block::{self,CHEST,STORAGE_DRIVE},chunk::{Chunk,ChunkPos},tech::{MachineKind,VoltageTier},mobs::{Mob,CowFinalizedTraits}};
    const INSTANCE:u128=0x1fd9_f642_3ac7_79f2_9973_4fb1_1d46_cab5;
    const ID:u64=313;
    const NOW:u64=24_077;
    const POS:Vec3=Vec3::new(4.5,220.,4.5);
    fn traits()->CowFinalizedTraits{CowFinalizedTraits::from_bits((0.11485000000000001f64*0.625).to_bits(),true).unwrap()}
    fn marker()->crate::normal_egg_origin_core::Marker{
        crate::normal_egg_origin_core::Marker{instance:crate::normal_egg_origin_core::Instance::from_observed(INSTANCE).unwrap(),token:1}
    }
    fn native_cow()->Mob{
        let mut m=Mob::new(MobKind::Cow,POS,ID);m.farm_kept=true;m.yaw=-1.25;m.health=7.;
        m.breeding=crate::breeding::AnimalAge::Cooldown{until:NOW+123};
        let old=m.def().aggro_range;
        assert!(m.mark_normal_cow_finalized(marker(),false,traits()));
        assert_eq!(m.def().aggro_range,old);assert!(!m.is_juvenile());assert_eq!(m.normal_cow_finalized_traits(),Some(traits()));m
    }
    fn stack(n:u8)->ItemStack{ItemStack::new(&ItemRegistry::new(),spawn_egg::COW,n)}
    fn xy(x:i32,z:i32)->IVec3{IVec3::new(x,220,z)}
    fn clock()->crate::native_world_clock::Clock{crate::native_world_clock::Clock::from_parts(96_008,NOW,321_234_567,false).unwrap()}
    fn occupation()->crate::slime_population::EngineOccupation{
        crate::slime_population::EngineOccupation::restore(clock(),true,NOW,&[(ChunkPos::new(0,0),13)]).unwrap()
    }
    fn world(seed:u64,d:Dimension)->World{
        let mut w=World::new_dimension(seed,d);let mut c=Chunk::new(ChunkPos::new(0,0));c.edited=true;w.insert_chunk(c);w
    }
    fn hopper_stock()->[Option<ItemStack>;5]{
        let r=ItemRegistry::new();[Some(ItemStack::new(&r,crate::item::ITEM_STONE,2)),Some(ItemStack::new(&r,crate::item::ITEM_SEEDS,5)),
            Some(ItemStack::new(&r,crate::item::ITEM_BONE_MEAL,13)),Some(ItemStack::new(&r,crate::item::ITEM_WHEAT,4)),Some(ItemStack::new(&r,crate::item::ITEM_COAL,1))]
    }
    #[derive(Clone,Copy)]
    enum Case{Zero,Marked,Retired}
    struct Material{
        ow:World,nether:World,end:World,player:PlayerSave,chests:HashMap<IVec3,ChestState>,
        tech:TechState,hpc:bool,marked:Option<Mob>,highwater:u64,
    }
    impl Material{
        fn new(case:Case)->Self{
            let seed=197;let mut ow=world(seed,Dimension::Overworld);let mut nether=world(seed,Dimension::Infernal);let end=world(seed,Dimension::Final);
            ow.native_clock=Some(clock());ow.engine_occupation=Some(occupation());
            let marked=matches!(case,Case::Marked).then(native_cow);
            let rows=farm_save::snapshot(marked.as_slice(),NOW);
            assert_eq!(rows.len(),usize::from(marked.is_some()));
            ow.set_finalized_cow_farm_schema(&rows,INSTANCE).unwrap();
            // Unrelated actual legacy native farm body in inactive world.
            let mut other=Mob::new(MobKind::Pig,POS+Vec3::new(1.,0.,0.),81);other.farm_kept=true;
            nether.set_farm_records(&farm_save::snapshot(&[other],NOW)).unwrap();
            let reg=ItemRegistry::new();let mut p=SurvivalState::new();
            let highwater=u64::from(!matches!(case,Case::Zero));let n=31-highwater as u8;
            p.inventory.slots[0]=Some(stack(n));p.set_offhand(Some(stack(32)),&reg).unwrap();
            let mut chests=HashMap::new();let cp=xy(5,4);ow.set_block_quiet(cp,CHEST);
            let mut chest=ChestState::new();chest.slots[0]=Some(stack(1));chest.slots[1]=Some(ItemStack::new(&reg,crate::item::ITEM_STONE,13));chests.insert(cp,chest);
            let mut drop=DroppedItem::new(stack(1),POS+Vec3::new(2.,0.,0.),Vec3::new(0.25,0.,0.));drop.age=5.25;drop.pickup_delay=0.75;
            ow.set_drop_records(&[drop],&reg).unwrap();
            let mut tech=TechState::new();let dp=xy(8,8);ow.set_block_quiet(dp,STORAGE_DRIVE);tech.ensure_digital_device(dp,STORAGE_DRIVE);
            let drv=tech.digital.drives.get_mut(&dp).unwrap();assert!(drv.insert_cell_item(crate::item::ITEM_STORAGE_CELL_1K));assert_eq!(drv.cells[0].insert(crate::item::ITEM_STONE,29),0);
            let gp=xy(10,8);ow.set_block_quiet(gp,MachineKind::Generator.block());tech.ensure_machine(gp,MachineKind::Generator,VoltageTier::Low);
            tech.machines.get_mut(&gp).unwrap().fuel=Some(ItemStack::new(&reg,crate::item::ITEM_COAL,3));
            let hpc=!matches!(case,Case::Zero);
            if hpc{let hp=xy(11,8);ow.set_block_quiet(hp,block::HOPPER);tech.ensure_kinetic(hp);let node=tech.kinetic.nodes.get_mut(&hp).unwrap();
                assert!(node.claim_common_hopper(&reg));assert!(node.replace_common_hopper_slots(hopper_stock(),&reg));node.hopper_cooldown=6;}
            let player=PlayerSave::new(POS,0.,0.,POS,p);
            Self{ow,nether,end,player,chests,tech,hpc,marked,highwater}
        }
        fn with_extras<R>(&self,f:impl FnOnce(&SaveExtras<'_>,&[(&World,&SaveExtras<'_>)])->R)->R{
            let(fu,empty,t,e,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
            let ex=SaveExtras{furnaces:&fu,chests:&self.chests,button_timers:&t,enchanting:&e,anvils:&a,tech:Some(&self.tech),village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
            let clean=SaveExtras{furnaces:&fu,chests:&empty,button_timers:&t,enchanting:&e,anvils:&a,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
            f(&ex,&[(&self.nether,&clean),(&self.end,&clean)])
        }
        fn ledger(&self)->HolderLedger{
            let rows=self.with_extras(|e,o|live_rows(Some(&self.player),&self.ow,e,o)).unwrap();
            HolderLedger{body:Ledger{instance:INSTANCE,highwater:self.highwater,pending:None,
                claims:if self.marked.is_some(){vec![Claim{token:1,dimension:0,id:ID}]}else{vec![]}},rows}
        }
        fn bytes(&self,l:&HolderLedger)->Result<(Vec<u8>,Vec<u8>),SaveError>{self.with_extras(|e,o|materialize(&self.ow,&self.player,e,o,l))}
        fn check(&self,g:&SaveGame,l:&HolderLedger){
            assert_eq!(loaded_rows(g).unwrap(),l.rows);assert_eq!(g.world.native_clock,Some(clock()));assert_eq!(g.world.engine_occupation,Some(occupation()));
            assert_eq!(g.world.farm_archive(),self.ow.farm_archive());
            assert_eq!(g.others.iter().find(|d|d.dimension==Dimension::Infernal).unwrap().world.farm_archive(),self.nether.farm_archive());
            assert_eq!(g.tech.digital.drives[&xy(8,8)].cells[0].count(crate::item::ITEM_STONE),29);
            assert_eq!(g.tech.machines[&xy(10,8)].fuel.unwrap().count,3);assert_eq!(g.chests[&xy(5,4)].slots[1].unwrap().count,13);
            if self.hpc{let n=&g.tech.kinetic.nodes[&xy(11,8)];assert_eq!(n.common_hopper_slots(),Some(hopper_stock()));assert_eq!(n.hopper_cooldown,6);}
            else{assert!(g.tech.kinetic.nodes.values().all(|n|n.common_hopper_slots().is_none()))}
            let(rows,anchor,n)=farm_save::decode_finalized(g.world.farm_archive()).unwrap();
            assert_eq!(anchor,INSTANCE);assert_eq!(n,g.world.farm_archive().len());
            let mut actual=vec![];farm_save::restore(&mut actual,&rows,NOW);
            if let Some(original)=self.marked{
                assert_eq!(actual.len(),1);let m=actual[0];assert_eq!(m.id,original.id);assert_eq!(m.kind,MobKind::Cow);
                assert_eq!(m.normal_cow_marker(),Some(marker()));assert_eq!(m.normal_cow_finalized_traits(),Some(traits()));
                assert_eq!(m.yaw.to_bits(),original.yaw.to_bits());assert_eq!(m.health.to_bits(),original.health.to_bits());
                assert_eq!(m.pos,original.pos);assert_eq!(m.aabb(),original.aabb());assert!(!m.egg_spawned()&&!m.is_juvenile());
                assert_eq!(m.def().aggro_range,original.def().aggro_range);assert_eq!(farm_save::snapshot(&actual,NOW),rows);
                assert_eq!(rows[0].cooldown_ticks,123);assert_eq!(rows[0].juvenile_ticks,0);
            }else{assert!(actual.is_empty()&&rows.is_empty())}
        }
        fn wrap_native_negative(&self,numeric:Vec<u8>,reverse:bool)->Vec<u8>{
            self.with_extras(|e,o|{
                if reverse{
                    common_hopper_profile::wrap(occupation_profile::wrap(native_clock_profile::wrap(numeric,&self.ow,o),&self.ow,o),&self.ow,e,o)
                }else{
                    occupation_profile::wrap(native_clock_profile::wrap(common_hopper_profile::wrap(numeric,&self.ow,e,o),&self.ow,o),&self.ow,o)
                }
            })
        }
    }
    struct Scratch(std::path::PathBuf);impl Drop for Scratch{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    fn temp()->Scratch{
        let n=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let p=std::env::temp_dir().join(format!("tc-finalized-b4b-{}-{n}",std::process::id()));std::fs::create_dir(&p).unwrap();Scratch(p)
    }
    fn export(name:&str,b:&[u8]){if let Some(root)=std::env::var_os("TC_NORMAL_EGG_B4B_EXPORT"){let p=std::path::PathBuf::from(root);std::fs::create_dir_all(&p).unwrap();std::fs::write(p.join(name),b).unwrap();}}
    fn numeric(base:&[u8])->Vec<u8>{
        let occ=strip_native(base,occupation_profile::VERSION,b"OCCF",13,13+crate::slime_population::MAX_OCCUPIED_ROWS*16).unwrap();
        let clock=strip_native(&occ,native_clock_profile::VERSION,b"NWCF",21,21).unwrap();
        if save_version_of(&clock)==Some(common_hopper_profile::VERSION){
            strip_native(&clock,common_hopper_profile::VERSION,b"HPCF",4+13+40,65_536*(13+4*50)+4).unwrap()
        }else{clock}
    }
    fn crc_again(mut raw:Vec<u8>)->Vec<u8>{let n=raw.len()-4;let crc=crc32(&raw[..n]);raw[n..].copy_from_slice(&crc.to_le_bytes());raw}
    fn forged_new(base:&[u8],l:&HolderLedger)->Vec<u8>{
        let p=l.bytes().unwrap();let v=save_version_of(base).unwrap();
        let mut o=base[..base.len()-4].to_vec();o[4..8].copy_from_slice(&VERSION.to_le_bytes());o.extend(&p);o.extend((p.len()as u32).to_le_bytes());o.extend(v.to_le_bytes());o.extend(FOOTER);
        let crc=crc32(&o);o.extend(crc.to_le_bytes());o
    }
    fn forged_old(base:&[u8],l:&HolderLedger)->Vec<u8>{
        let p=l.bytes().unwrap();let v=save_version_of(base).unwrap();
        let mut o=base[..base.len()-4].to_vec();o[4..8].copy_from_slice(&super::super::VERSION.to_le_bytes());o.extend(&p);o.extend((p.len()as u32).to_le_bytes());o.extend(v.to_le_bytes());o.extend(b"NEO4");
        let crc=crc32(&o);o.extend(crc.to_le_bytes());o
    }
    #[test]
    fn normal_egg_finalized_b4b_codec_native_roundtrip_and_refusals(){
        let mut prior_legacy={let old=b3b_scope(INSTANCE).unwrap();let mut w=World::new(197);w.set_normal_egg_farm_schema(&[],Some(INSTANCE)).unwrap();drop(old);w};
        let legacy_bytes=prior_legacy.farm_archive().to_vec();
        let scope=begin_finalized_scope(INSTANCE).unwrap();assert!(prior_legacy.set_finalized_cow_farm_schema(&[],INSTANCE).is_err());assert_eq!(prior_legacy.farm_archive(),legacy_bytes.as_slice());
        let root=temp();let path=root.0.join("mundo.dvxl");
        let mut prior:Option<Vec<u8>>=None;let mut outputs=vec![];
        for (label,case,total) in [("zero",Case::Zero,65),("marked",Case::Marked,64),("retired",Case::Retired,64)]{
            let m=Material::new(case);let l=m.ledger();assert_eq!(l.rows.len(),4);
            assert_eq!(l.rows.iter().map(|r|u32::from(r.stack.count)).sum::<u32>(),total);
            assert_eq!(l.body.highwater,m.highwater);assert_eq!(l.body.claims.len(),usize::from(m.marked.is_some()));
            let raw_before=m.ow.farm_archive().to_vec();let(base,full)=m.bytes(&l).unwrap();
            assert_eq!(m.ow.farm_archive(),raw_before.as_slice());assert!(inner(&base));
            assert!(game_from_bytes(&base).is_err());assert_eq!(split(&full).unwrap(),(base.clone(),l.clone()));
            assert!(m.with_extras(|e,o|game_to_bytes_with_discoveries(197,&m.ow,&m.player,e,o,&Weather::new(197),None,&Default::default())).is_err());
            persist(&path,prior.as_deref(),&full).unwrap();assert_eq!(std::fs::read(&path).unwrap(),full);
            let g=load_game(&path).unwrap();m.check(&g,&l);
            assert_eq!(read_owned(&full).unwrap().1,l);
            assert!(persist(&path,Some(b"wrong prior"),&full).is_err());assert_eq!(std::fs::read(&path).unwrap(),full);
            // Current reader independent ledger mismatch, wrong physical
            // owner with same total and old wrapper forgery.
            let mut wrong=l.clone();wrong.rows[0].loc=Locator::Main(1);let bad=raw_wrap(&base,&wrong).unwrap();
            assert!(read_owned(&bad).is_err());assert!(persist(&path,Some(&full),&bad).is_err());
            let mut wrong=l.clone();wrong.body.instance+=1;assert!(read_owned(&forged_new(&base,&wrong)).is_err());
            let old=forged_old(&base,&l);assert!(game_from_bytes(&old).is_err());
            assert_eq!(std::fs::read(&path).unwrap(),full);
            export(&format!("finalized-outer-{label}.dvxl"),&full);export(&format!("finalized-stripped-{label}.dvxl"),&base);export(&format!("finalized-forged-old-{label}.dvxl"),&old);
            outputs.push((base,full,old));prior=Some(outputs.last().unwrap().1.clone());
        }
        let m=Material::new(Case::Marked);let l=m.ledger();let(base,full)=m.bytes(&l).unwrap();
        let native=m.ow.farm_archive().to_vec();let rows=m.ow.farm_records();
        let mut wrong=m;let original=wrong.ow.farm_archive().to_vec();
        // Actual writer refuses invalid body marker/species/age, duplicate
        // native identity and old tag13 without changing World's bytes.
        let mut invalid=rows.clone();invalid[0].kind=MobKind::Pig;
        assert!(wrong.ow.set_finalized_cow_farm_schema(&invalid,INSTANCE).is_err());
        invalid=rows.clone();invalid[0].juvenile_ticks=1;assert!(wrong.ow.set_finalized_cow_farm_schema(&invalid,INSTANCE).is_err());
        invalid=rows.clone();invalid[0].extra=Some(FarmExtra::NormalEggCow{instance:INSTANCE,token:1});assert!(wrong.ow.set_finalized_cow_farm_schema(&invalid,INSTANCE).is_err());
        invalid=rows.clone();invalid.push(rows[0]);assert!(wrong.ow.set_finalized_cow_farm_schema(&invalid,INSTANCE).is_err());
        assert_eq!(wrong.ow.farm_archive(),original.as_slice());assert!(wrong.ow.set_farm_records(&[]).is_err());
        assert!(wrong.ow.set_finalized_cow_farm_schema(&rows,INSTANCE+1).is_err());assert!(wrong.ow.set_normal_egg_farm_schema(&[],Some(INSTANCE)).is_err());
        assert!(farm_save::encode_normal(&rows,Some(INSTANCE)).is_err());assert!(farm_save::encode(&rows).is_err());
        assert!(farm_save::decode(farm_save::legacy_payload(&native)).is_err());
        let mut forged_farm7=native.clone();forged_farm7[..4].copy_from_slice(b"FAR7");assert!(farm_save::decode_normal(&forged_farm7).is_err());
        invalid=rows.clone();invalid[0].extra=None;wrong.ow.set_finalized_cow_farm_schema(&invalid,INSTANCE).unwrap();
        assert!(wrong.bytes(&l).is_err());wrong.ow.set_finalized_cow_farm_schema(&rows,INSTANCE).unwrap();
        let mut claim=l.clone();claim.body.claims[0].id+=2;assert!(wrong.bytes(&claim).is_err());assert!(read_owned(&raw_wrap(&base,&claim).unwrap()).is_err());
        let mut dup=l.clone();dup.body.claims.push(dup.body.claims[0]);assert!(wrong.bytes(&dup).is_err());
        // Invalid trait bytes are parsed by the actual finalized FARM
        // reader, and by a full CRC-valid native wrapped numeric save.
        let tag=native.windows(4).position(|w|w==b"ALG1").unwrap()+6+2;
        assert_eq!(native[tag],14);
        let mut bad_rows=vec![];
        for bits in [f64::NAN.to_bits(),f64::INFINITY.to_bits(),0.2f64.to_bits(),(-0.0f64).to_bits()]{
            let mut r=native.clone();r[tag+25..tag+33].copy_from_slice(&bits.to_le_bytes());assert!(farm_save::decode_finalized(&r).is_err());bad_rows.push(r);
            assert!(CowFinalizedTraits::from_bits(bits,false).is_none());
        }
        let mut bad=native.clone();bad[tag+33]=2;assert!(farm_save::decode_finalized(&bad).is_err());bad_rows.push(bad);
        let mut bad=native.clone();bad[tag+17..tag+25].fill(0);assert!(farm_save::decode_finalized(&bad).is_err());bad_rows.push(bad);
        let mut bad=native.clone();bad[tag+1..tag+17].fill(0);assert!(farm_save::decode_finalized(&bad).is_err());bad_rows.push(bad);
        let mut bad=native.clone();bad[4..20].fill(0);assert!(farm_save::decode_finalized(&bad).is_err());bad_rows.push(bad);
        let bare=numeric(&base);let at=bare.windows(native.len()).position(|r|r==native.as_slice()).unwrap();
        for r in bad_rows{
            let mut b=bare.clone();b[at..at+r.len()].copy_from_slice(&r);let b=crc_again(b);
            let wrapped=wrong.wrap_native_negative(b,false);assert!(inner(&wrapped));
            assert!(read_owned(&raw_wrap(&wrapped,&l).unwrap()).is_err());
        }
        let reversed=wrong.wrap_native_negative(bare.clone(),true);assert!(!inner(&reversed));assert!(read_owned(&forged_new(&reversed,&l)).is_err());
        // Unsupported physical owner and actual native five-slot hopper
        // tails fail before write expectation, never collapse egg counts.
        let hp=xy(11,8);
        let held=wrong.player.survival.inventory.slots[0];wrong.player.survival.inventory.slots[0]=Some(ItemStack::new(&ItemRegistry::new(),spawn_egg::PIG,30));assert!(wrong.bytes(&l).is_err());wrong.player.survival.inventory.slots[0]=held;
        wrong.player.survival.armor[0]=Some(stack(1));assert!(wrong.bytes(&l).is_err());wrong.player.survival.armor[0]=None;
        for slot in 0..5{
            let mut s=hopper_stock();s[slot]=Some(stack(1));assert!(wrong.tech.kinetic.nodes.get_mut(&hp).unwrap().replace_common_hopper_slots(s,&ItemRegistry::new()));
            assert!(wrong.bytes(&l).is_err());
        }
        assert!(wrong.tech.kinetic.nodes.get_mut(&hp).unwrap().replace_common_hopper_slots(hopper_stock(),&ItemRegistry::new()));
        assert_eq!(wrong.tech.digital.drives.get_mut(&xy(8,8)).unwrap().cells[0].insert(spawn_egg::COW,1),0);assert!(wrong.bytes(&l).is_err());
        assert_eq!(std::fs::read(&path).unwrap(),prior.unwrap());
        let raw=outputs[1].1.clone();let stripped=outputs[1].0.clone();
        drop(scope);
        assert!(game_from_bytes(&raw).is_err());assert!(game_from_bytes(&stripped).is_err());
        // The exact older scope in the current reader must also reject
        // the new full/stripped and CRC-valid old-wrapper forgery.
        let old=b3b_scope(INSTANCE).unwrap();
        assert!(farm_save::encode_normal(&rows,Some(INSTANCE)).is_err());
        for(base,full,forged)in &outputs{
            assert!(game_from_bytes(base).is_err());assert!(game_from_bytes(full).is_err());assert!(game_from_bytes(forged).is_err());
        }
        drop(old);
        let foreign=begin_finalized_scope(INSTANCE+1).unwrap();assert!(game_from_bytes(&raw).is_err());drop(foreign);
        assert!(farm_save::encode_finalized(&rows,INSTANCE).is_err());
        let mut native_body=Mob::new(MobKind::Cow,POS,ID);native_body.farm_kept=true;
        assert!(!native_body.mark_normal_cow_finalized(marker(),false,traits()));assert!(native_body.normal_cow_marker().is_none());
        println!("NORMAL_EGG_B4B_CODEC_OK actual_native_world_serializer_atomic_cold3=1 cow_raw_trait_bits_hand_yaw_health_age_geometry_identity=1 stock65_64_64_four_owners=1 highwater0_1_1_live0_1_0=1 zero_anchor_distinct=1 exact_OCC_NWC_HPC=1 inactive_legacy_machines=1 no_base_AI_rng_or_App_debit=1");
        println!("NORMAL_EGG_B4B_REFUSALS_OK malformed_trait_bool_marker_anchor8_real_wrapped=1 wrong_claim_holder_species_age_duplicate=1 stripped_old_forgery_scope=1 invalid_hopper5_aggregate=1 reversed_native=1 no_trait_downgrade=1 prior_file_unchanged=1");
    }
}

#[cfg(feature="qa-normal-egg-hopper-durable")]
include!("../../qa/normal_egg_hopper_durable_prior.rs");

#[cfg(feature="qa-normal-egg-hopper-durable")]
#[test]
fn normal_egg_all_hopper_marked_negative_audit(){
    use crate::save::common_hopper_profile::h3_audit as audit;
    use std::cell::Cell;
    let Some(root)=std::env::var_os("TC_NORMAL_EGG_ALL_HOPPER_AUDIT_SOURCE")else{return};
    let root=std::path::PathBuf::from(root);
    let instance=0x1fd9_f642_3ac7_79f2_9973_4fb1_1d46_cab5u128;
    for (label,kind,total) in [("h2-slot4","live",64u32),("zero","zero",65u32)]{
        let path=root.join(format!("app-outer-{label}.dvxl"));let source=std::fs::read(&path).unwrap();
        let (checkpoint,source_numeric,body_ledger)={
            let _scope=begin_hopper_scope(instance).unwrap();
            let c=app_read(&source,instance).unwrap();assert_eq!(c.witness.total(),total);
            let raw=app_numeric(&source,instance).unwrap();
            let (_,l)=split(&source).unwrap();(c,raw,l.body.bytes().unwrap())
        };
        let (rows,anchor,used)=farm_save::decode_finalized(&checkpoint.anchor).unwrap();
        assert_eq!(anchor,instance);assert_eq!(used,checkpoint.anchor.len());assert_eq!(rows,checkpoint.rows);
        if kind=="live"{assert_eq!(checkpoint.body.highwater,1);assert_eq!(checkpoint.body.live.len(),1);}
        else{assert_eq!(checkpoint.body.highwater,0);assert!(checkpoint.body.live.is_empty());assert!(rows.iter().all(|r|!matches!(r.extra,Some(crate::farm_save::FarmExtra::NormalEggCowFinalized{..}))));}
        // Actual captured archive bytes, re-emitted by the existing native
        // writer's FAC1 projection, must exist verbatim at exactly one
        // position in the actual H2 numeric source. No synthetic Cow owner.
        let dummy=World::new(197);let mut section=Vec::new();
        write_farm_archives(&mut section,&dummy,&[],Some(&checkpoint.anchor));
        assert_eq!(&section[..6],b"FAC1\x01\x00");
        assert_eq!(&section[6..],checkpoint.anchor.as_slice());
        assert!(audit::unique(&source_numeric,&section).is_some());
        let slots=if total==64{[None,None,None,None,Some(audit::plain_egg(64))]}
            else{[None,None,None,Some(audit::plain_egg(1)),Some(audit::plain_egg(64))]};
        let actual_time=Some((checkpoint.clock,checkpoint.occupation.clone()));
        let n=audit::native_author(197,slots,actual_time.clone(),None);
        assert!(!n.bytes.is_empty());let g=audit::verify_anchorless(&n);
        assert_eq!(g.world.native_clock,Some(checkpoint.clock));
        assert_eq!(g.world.engine_occupation.as_ref(),Some(&checkpoint.occupation));
        let chain=audit::chain(&n.bytes).unwrap();assert!(chain.clock.is_some()&&chain.occupation.is_some());
        assert!(!farm_save::finalized_header(g.world.farm_archive()));
        assert_eq!(audit::preflight(&n.bytes),Err(audit::Refusal::UnsupportedEggTail));
        // The ordinary/unauthorized real writer cannot emit a marked all-
        // Hopper archive. Detached native author, never an App or user world.
        let marked=audit::native_author(197,slots,actual_time,Some((&rows,instance,&checkpoint.anchor)));
        assert!(marked.bytes.is_empty(),"unauthorized marked all-Hopper writer admitted");
        // Negative only: actual native DRP1 writer supplies the whole unique
        // adjacent section and establishes FAC1's insertion boundary.
        let at=audit::unique(&chain.numeric,&n.ground).expect("exact native DRP1 section");
        assert!(at>=8&&at+n.ground.len()<=chain.numeric.len()-4);
        let old_version=save_version_of(&chain.numeric).unwrap();
        assert!(native_save_version(old_version)&&old_version!=SAVE_VERSION_NEW_MOBS);
        let mut numeric=chain.numeric[..chain.numeric.len()-4].to_vec();
        numeric.splice(at..at,section.iter().copied());
        let new_mobs=farm_save::new_mobs_format(&checkpoint.anchor);
        if new_mobs{
            assert_eq!(save_version_of(&source_numeric),Some(SAVE_VERSION_NEW_MOBS));
            numeric.extend(old_version.to_le_bytes());numeric.extend(NEW_MOBS_FOOTER);
            numeric[4..8].copy_from_slice(&SAVE_VERSION_NEW_MOBS.to_le_bytes());
        }else{assert_ne!(save_version_of(&source_numeric),Some(SAVE_VERSION_NEW_MOBS));}
        numeric.extend(crc32(&numeric).to_le_bytes());
        assert_eq!(audit::unique(&numeric,&section),Some(at));
        assert_eq!(audit::unique(&numeric,&n.ground),Some(at+section.len()));
        // Roundtrip removal must regenerate every byte of the genuine
        // anchorless numeric author; no unrelated byte or stock changed.
        let mut reversed=numeric[..numeric.len()-4].to_vec();
        reversed.drain(at..at+section.len());
        if new_mobs{
            let f=reversed.len()-8;assert_eq!(&reversed[f+4..],NEW_MOBS_FOOTER);
            assert_eq!(&reversed[f..f+4],&old_version.to_le_bytes());
            reversed.truncate(f);reversed[4..8].copy_from_slice(&old_version.to_le_bytes());
        }
        reversed.extend(crc32(&reversed).to_le_bytes());assert_eq!(reversed,chain.numeric);
        let h=audit::envelope(&numeric,common_hopper_profile::VERSION,b"HPCF",&chain.hpc);
        let n2=audit::envelope(&h,native_clock_profile::VERSION,b"NWCF",chain.clock.as_deref().unwrap());
        let stripped=audit::envelope(&n2,occupation_profile::VERSION,b"OCCF",chain.occupation.as_deref().unwrap());
        let rebuilt=audit::chain(&stripped).unwrap();assert_eq!(rebuilt.numeric,numeric);assert_eq!(rebuilt.hpc,chain.hpc);
        assert_eq!(rebuilt.clock,chain.clock);assert_eq!(rebuilt.occupation,chain.occupation);
        // Deliberately unsupported NEO5 ledger: exact real owner body
        // bytes, only the constructed all-Hopper locators, canonical slot
        // bytes. Not a legal H2 writer or an enrollment path.
        let mut invalid=body_ledger;
        let count=slots.iter().flatten().count()as u16;invalid.extend(count.to_le_bytes());
        for (slot,stack) in slots.into_iter().enumerate(){if let Some(stack)=stack{
            invalid.extend([5,Dimension::Overworld.id()]);for v in [audit::POS.x,audit::POS.y,audit::POS.z]{invalid.extend(v.to_le_bytes());}
            invalid.push(slot as u8);let mut b=vec![];write_slot(&mut b,Some(stack));assert_eq!(b.len(),10);
            invalid.extend((b.len()as u16).to_le_bytes());invalid.extend(b);
        }}
        let full=audit::envelope(&stripped,VERSION,FOOTER,&invalid);
        let calls=Cell::new(0);
        assert!(matches!(audit::checked_read(&stripped,&calls),Err(audit::Refusal::UnsupportedEggTail)));
        assert!(matches!(audit::checked_read(&full,&calls),Err(audit::Refusal::PrivateEnvelope)));
        assert_eq!(calls.get(),0);
        for bytes in [&full,&stripped,&numeric]{assert!(game_from_bytes(bytes).is_err(),"unscoped marked {kind}");}
        {let _scope=begin_finalized_scope(instance).unwrap();for bytes in [&full,&stripped,&numeric]{assert!(game_from_bytes(bytes).is_err(),"Plain marked {kind}");}}
        {let _scope=begin_hopper_scope(instance).unwrap();for bytes in [&full,&stripped,&numeric]{assert!(game_from_bytes(bytes).is_err(),"H2 marked {kind}");}
            let prior=app_read(&source,instance).unwrap();assert_eq!(prior.bytes,checkpoint.bytes);assert_eq!(prior.anchor,checkpoint.anchor);
        }
        assert_eq!(std::fs::read(&path).unwrap(),source);
        audit::export(&format!("marked-{kind}-full-negative.dvxl"),&full);
        audit::export(&format!("marked-{kind}-stripped-negative.dvxl"),&stripped);
        audit::export(&format!("marked-{kind}-numeric-negative.dvxl"),&numeric);
        audit::export(&format!("marked-{kind}-anchorless-control.dvxl"),&n.bytes);
        audit::export(&format!("marked-{kind}-actual-source.dvxl"),&source);
        println!("NORMAL_EGG_ALL_HOPPER_MARKED_REFUSED kind={kind} total={total} captured_FAR8_exact=1 native_DRP1_boundary=1 numeric_zero_visible_egg=1 canonical_native_roundtrip=1 unauthorized_writer_refused=1 unscoped_Plain_H2_full_strip_numeric=9 private_preflight_no_decode=1 source_bytes_unchanged=1");
    }
}

#[cfg(feature="qa-normal-egg-creative-app")]
#[test]
fn normal_egg_creative_codec_actual_mode_refusals(){
    let root=std::path::PathBuf::from(std::env::var_os("TC_NORMAL_EGG_CREATIVE_EXPORT").expect("actual Creative export"));
    let prior=std::path::PathBuf::from(std::env::var_os("TC_NORMAL_EGG_CREATIVE_SURVIVAL").expect("actual B4C export"));
    let instance=0x1fd9_f642_3ac7_79f2_9973_4fb1_1d46_cab5;
    assert_eq!(u16::from_le_bytes(CREATIVE_PREFIX[24..26].try_into().unwrap()),u16::MAX);
    assert!(usize::from(u16::MAX)>MAX_CLAIMS);
    let old=std::fs::read(prior.join("app-outer-zero.dvxl")).unwrap();
    let (base,ledger)={let _scope=begin_finalized_scope(instance).unwrap();let (base,l)=split(&old).unwrap();
        let g=game_from_bytes(&old).unwrap();assert_eq!(g.player.unwrap().survival.mode,GameMode::Survival);
        assert_eq!(raw_wrap(&base,&l).unwrap(),old);(base,l)};
    let _scope=begin_creative_scope(instance).unwrap();
    assert!(begin_finalized_scope(instance).is_err());assert!(game_from_bytes(&old).is_err());
    #[cfg(feature="qa-normal-egg-hopper-durable")] assert!(begin_hopper_scope(instance).is_err());
    // Genuine old native zero-stock checkpoint with actual Survival
    // mode. Wrap only for a negative; never write a save to any world.
    let mismatch=raw_wrap(&base,&ledger).unwrap();
    assert!(game_from_bytes(&mismatch).is_err(),"Creative tag cannot authorize Survival native player");
    let mut negatives=0;
    for label in ["zero","marked","marked-update"]{
        let raw=std::fs::read(root.join(format!("app-outer-{label}.dvxl"))).unwrap();
        let (inner,l)=split(&raw).unwrap();assert_eq!(raw_wrap(&inner,&l).unwrap(),raw);
        let f=raw.len()-16;let n=u32::from_le_bytes(raw[f..f+4].try_into().unwrap())as usize;let start=f-n;
        assert_eq!(&raw[start..start+26],CREATIVE_PREFIX);
        for offset in [0,18,19,23,24,25]{
            let mut bad=raw.clone();bad[start+offset]^=1;let end=bad.len()-4;let crc=crc32(&bad[..end]);bad[end..].copy_from_slice(&crc.to_le_bytes());
            assert!(game_from_bytes(&bad).is_err());negatives+=1;
        }
        let mut short=raw[..start+25].to_vec();short.extend(&raw[start+26..]);
        let f=short.len()-16;short[f..f+4].copy_from_slice(&((n-1)as u32).to_le_bytes());
        let end=short.len()-4;let crc=crc32(&short[..end]);short[end..].copy_from_slice(&crc.to_le_bytes());
        assert!(game_from_bytes(&short).is_err());negatives+=1;
        assert_eq!(std::fs::read(root.join(format!("app-outer-{label}.dvxl"))).unwrap(),raw);
    }
    assert_eq!(negatives,21);
    println!("NORMAL_EGG_CREATIVE_CODEC_OK prefix_old_count_impossible=1 actual_old_survival_native_mode_refused=1 malformed_prefix21=1 canonical3=1 unchanged3=1");
}

#[cfg(feature="qa-normal-egg-creative-two")]
#[test]
fn normal_egg_creative_two_exact_codec(){
    let root=std::path::PathBuf::from(std::env::var_os("TC_NORMAL_EGG_CREATIVE_TWO_EXPORT").expect("actual V2 exports"));
    let single=std::path::PathBuf::from(std::env::var_os("TC_NORMAL_EGG_CREATIVE_TWO_V1").expect("actual V1 exports"));
    let instance=0x1fd9_f642_3ac7_79f2_9973_4fb1_1d46_cab5;
    assert_eq!(two_counter_id(0),Some((1,0x0000_6800_0000_0003)));
    assert_eq!(two_counter_id(1),Some((2,0x0000_6800_0000_0005)));
    assert_eq!(two_counter_id((1u64<<45)-2),Some(((1u64<<45)-1,0x0000_a7ff_ffff_ffff)));
    assert!(two_counter_id((1u64<<45)-1).is_none()&&two_counter_id(u64::MAX).is_none());
    assert_eq!(&CREATIVE_TWO_PREFIX[26..34],&0u64.to_le_bytes());
    let read=|r:&std::path::Path,name:&str|std::fs::read(r.join(format!("app-outer-{name}.dvxl"))).unwrap();
    let _scope=begin_creative_two_scope(instance).unwrap();
    assert!(begin_creative_scope(instance).is_err()&&begin_finalized_scope(instance).is_err());
    #[cfg(feature="qa-normal-egg-hopper-durable")] assert!(begin_hopper_scope(instance).is_err());
    assert!(game_from_bytes(&read(&single,"zero")).is_err());
    for (label,n) in [("two-zero",0),("two-first",1),("two-second",2)]{
        let raw=read(&root,label);let (base,l)=split(&raw).unwrap();
        assert_eq!(raw_wrap(&base,&l).unwrap(),raw);assert_eq!(l.body.highwater,n);
        let mut g=game_from_bytes(&raw).unwrap();assert_eq!(g.player.as_ref().unwrap().survival.use_counter,n);
        assert!(validate_loaded(&g,&l).is_ok());
        // Detached semantic validation of an actually decoded native
        // player only; never mutate live App counter or source bytes.
        g.player.as_mut().unwrap().survival.use_counter=n+1;
        assert!(validate_loaded(&g,&l).is_err());
        g.player.as_mut().unwrap().survival.use_counter=n;
        g.player.as_mut().unwrap().survival.mode=GameMode::Survival;
        assert!(validate_loaded(&g,&l).is_err());
        let f=raw.len()-16;let len=u32::from_le_bytes(raw[f..f+4].try_into().unwrap())as usize;let start=f-len;
        assert_eq!(&raw[start..start+34],CREATIVE_TWO_PREFIX);
        for offset in [18,24,25,26,33]{
            let mut bad=raw.clone();bad[start+offset]^=1;let end=bad.len()-4;let crc=crc32(&bad[..end]);bad[end..].copy_from_slice(&crc.to_le_bytes());
            assert!(game_from_bytes(&bad).is_err());
        }
        if n>0{
            let mut bad=l.clone();bad.body.claims[0].id^=2;
            assert!(raw_wrap(&base,&bad).is_err());
        }
        assert_eq!(read(&root,label),raw);
    }
    println!("NORMAL_EGG_CREATIVE_TWO_CODEC_OK actual_V2_canonical3=1 V1_zero_refused=1 counter_range_bounds=1 prefix_base0_bad15=1 wrong_native_id2=1 wrong_native_counter_mode_detached3=1 source_unchanged=1");
}
