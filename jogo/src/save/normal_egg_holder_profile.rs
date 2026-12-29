//! Isolated B2 owned-holder save profile (NEO3/NEO4). The only scope
//! constructor is test-only. No App dispatch, acquisition, transfer,
//! body admission or normal-world activation. Uses existing FAR7 stamp.
use super::*;
use crate::{save::spawn_egg_profile as eggs,spawn_egg,storage, drops::DroppedItem};
use std::{cell::RefCell,collections::BTreeMap};
pub(in crate::save) const VERSION:u32=u32::from_le_bytes(*b"NEO3");
const FOOT:&[u8;4]=b"NEO4";
const MAX_ROWS:usize=4096;
const MAX_PAYLOAD:usize=1024*1024;
fn fail()->SaveError{SaveError::CorruptChunk}
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord)]
enum Locator{Main(u16),Offhand,Chest(u8,[i32;3],u8),Drop(u8,u16),
    #[cfg(all(test,feature="qa-normal-egg-hopper-durable"))] Hopper(u8,[i32;3],u8),
}
impl Locator{
    fn valid(self)->bool{match self{
        Self::Main(i)=>i<36,Self::Offhand=>true,
        Self::Chest(d,[x,y,z],i)=>Dimension::from_id(d).is_some()&&i<27&&(0..crate::chunk::WORLD_HEIGHT).contains(&y)
            &&x.abs_diff(0)<=30_000_000&&z.abs_diff(0)<=30_000_000,
        Self::Drop(d,i)=>Dimension::from_id(d).is_some()&&usize::from(i)<crate::drops::DROP_ARCHIVE_LIMIT,
        #[cfg(all(test,feature="qa-normal-egg-hopper-durable"))]
        Self::Hopper(d,[x,y,z],i)=>d==Dimension::Overworld.id()&&i<5&&(0..crate::chunk::WORLD_HEIGHT).contains(&y)
            &&x.abs_diff(0)<=30_000_000&&z.abs_diff(0)<=30_000_000,
    }}
    fn encode(self,out:&mut Vec<u8>){match self{
        Self::Main(i)=>{out.push(1);out.extend(i.to_le_bytes())},
        Self::Offhand=>out.push(2),
        Self::Chest(d,p,i)=>{out.extend([3,d]);for v in p{out.extend(v.to_le_bytes())}out.push(i)},
        Self::Drop(d,i)=>{out.extend([4,d]);out.extend(i.to_le_bytes())},
        #[cfg(all(test,feature="qa-normal-egg-hopper-durable"))]
        Self::Hopper(d,p,i)=>{out.extend([5,d]);for v in p{out.extend(v.to_le_bytes())}out.push(i)},
    }}
    fn decode(r:&mut Reader<'_>)->Result<Self,SaveError>{
        let loc=match r.u8()?{
            1=>Self::Main(r.u16()?),2=>Self::Offhand,
            3=>{let d=r.u8()?;let mut p=[0i32;3];for v in &mut p{*v=i32::from_le_bytes(r.take(4)?.try_into().unwrap());}Self::Chest(d,p,r.u8()?)},
            4=>Self::Drop(r.u8()?,r.u16()?),
            #[cfg(all(test,feature="qa-normal-egg-hopper-durable"))]
            5 if finalized::hopper_scope()=>{let d=r.u8()?;let mut p=[0i32;3];for v in &mut p{*v=i32::from_le_bytes(r.take(4)?.try_into().unwrap());}Self::Hopper(d,p,r.u8()?)},
            _=>return Err(fail())
        };
        if loc.valid(){Ok(loc)}else{Err(fail())}
    }
}
#[derive(Clone,Debug,PartialEq,Eq)]
struct OwnedRow{loc:Locator,stack:ItemStack,drop:Option<[u32;8]>}
fn egg(s:ItemStack)->bool{spawn_egg::catalog_by_item(s.item).is_some()}
fn valid_stack(s:ItemStack,items:&ItemRegistry)->bool{
    s.item==spawn_egg::COW&&(1..=64).contains(&s.count)&&s==ItemStack::new(items,s.item,s.count)&&crate::item::persistable_stack(s,items)
}
fn drop_bits(v:&DroppedItem)->[u32;8]{[v.pos.x.to_bits(),v.pos.y.to_bits(),v.pos.z.to_bits(),v.vel.x.to_bits(),v.vel.y.to_bits(),v.vel.z.to_bits(),v.age.to_bits(),v.pickup_delay.to_bits()]}
fn bits_valid(v:[u32;8])->bool{
    let s=v.map(f32::from_bits);
    crate::drops::ground_state_valid(Vec3::new(s[0],s[1],s[2]),Vec3::new(s[3],s[4],s[5]),s[6],s[7])
}
impl OwnedRow{
    fn valid(&self,items:&ItemRegistry)->bool{
        self.loc.valid()&&valid_stack(self.stack,items)&&match self.loc{
            Locator::Drop(..)=>self.drop.is_some_and(bits_valid),_=>self.drop.is_none()
        }
    }
    fn encode(&self,out:&mut Vec<u8>,items:&ItemRegistry)->Result<(),SaveError>{
        if !self.valid(items){return Err(fail())}
        #[cfg(all(test,feature="qa-normal-egg-hopper-durable"))]
        if matches!(self.loc,Locator::Hopper(..))&&!finalized::hopper_scope(){return Err(fail())}
        self.loc.encode(out);if let Some(v)=self.drop{for n in v{out.extend(n.to_le_bytes());}}
        let mut b=vec![];write_slot(&mut b,Some(self.stack));
        out.extend((u16::try_from(b.len()).map_err(|_|fail())?).to_le_bytes());out.extend(b);Ok(())
    }
    fn decode(r:&mut Reader<'_>,items:&ItemRegistry)->Result<Self,SaveError>{
        let loc=Locator::decode(r)?;
        let drop=if matches!(loc,Locator::Drop(..)){let mut v=[0u32;8];for x in &mut v{*x=u32::from_le_bytes(r.take(4)?.try_into().unwrap());}Some(v)}else{None};
        let n=r.u16()? as usize;if n!=10{return Err(fail())}
        let raw=r.take(n)?;let mut rr=Reader{data:raw,at:0};let stack=rr.slot(5)?.ok_or_else(fail)?;
        let mut reencoded=Vec::new();if !valid_stack(stack,items){return Err(fail())}write_slot(&mut reencoded,Some(stack));
        let out=Self{loc,stack,drop};if rr.at!=n||raw!=reencoded.as_slice()||!out.valid(items){return Err(fail())}Ok(out)
    }
}
#[derive(Clone,Debug,PartialEq,Eq)]
struct HolderLedger{body:Ledger,rows:Vec<OwnedRow>}
impl HolderLedger{
    fn valid(&self)->Result<(),SaveError>{
        self.body.validate()?;
        if self.body.pending.is_some()||self.rows.len()>MAX_ROWS{return Err(fail())}
        #[cfg(all(test,feature="qa-normal-egg-hopper-durable"))]
        {
            let h:Vec<_>=self.rows.iter().filter(|r|matches!(r.loc,Locator::Hopper(..))).collect();
            if !h.is_empty()&&(!finalized::hopper_scope()||h.len()!=1||h[0].stack.count!=1
                ||self.body.highwater!=1||self.body.claims.len()!=1||!matches!(self.rows.len(),4|5)
                ||self.rows.iter().map(|r|u32::from(r.stack.count)).sum::<u32>()!=64){return Err(fail())}
        }
        let items=ItemRegistry::new();let mut prev=None;
        for row in &self.rows{if !row.valid(&items)||prev.is_some_and(|p|p>=row.loc){return Err(fail())}prev=Some(row.loc);}
        Ok(())
    }
    fn bytes(&self)->Result<Vec<u8>,SaveError>{
        self.valid()?;let mut out=self.body.bytes()?;out.extend((self.rows.len()as u16).to_le_bytes());
        let items=ItemRegistry::new();for row in &self.rows{row.encode(&mut out,&items)?;}
        if out.len()>MAX_PAYLOAD{return Err(fail())}Ok(out)
    }
    fn parse(data:&[u8])->Result<Self,SaveError>{
        if data.len()<28||data.len()>MAX_PAYLOAD{return Err(fail())}
        let count=u16::from_le_bytes(data[24..26].try_into().unwrap())as usize;
        if count>MAX_CLAIMS{return Err(fail())}
        let body_n=26+17*count;if data.len()<body_n+2{return Err(fail())}
        let body=Ledger::from_bytes(&data[..body_n])?;
        let mut r=Reader{data,at:body_n};let n=r.u16()? as usize;if n>MAX_ROWS{return Err(fail())}
        let items=ItemRegistry::new();let mut rows=Vec::with_capacity(n);
        for _ in 0..n{rows.push(OwnedRow::decode(&mut r,&items)?);}
        let out=Self{body,rows};out.valid()?;
        if r.at!=data.len()||out.bytes()?.as_slice()!=data{return Err(fail())}Ok(out)
    }
}
struct DimView<'a>{world:&'a World,slots:VanillaSavedSlots<'a>,tech:Option<&'a TechState>,mobs:&'a [Mob],end:Option<&'a EndgameState>}
fn item_is_egg(id:ItemId)->bool{spawn_egg::catalog_by_item(id).is_some()}
fn no_hidden_egg(t:&TechState)->bool{
    // Physical buffers are included by collect_dim. Aggregate cell/job
    // ownership and future producers are not stacks and must not vanish
    // into the witness or permit claimed transfer through them.
    for drive in t.digital.drives.values(){for cell in &drive.cells{if cell.contents.keys().any(|id|item_is_egg(*id)){return false}}}
    for i in t.digital.interfaces.values(){if i.filter.is_some_and(item_is_egg){return false}}
    for cpu in t.digital.cpus.values(){
        if cpu.patterns.iter().any(|p|item_is_egg(p.output)||p.inputs.iter().any(|(id,_)|item_is_egg(*id))){return false}
        if let Some(j)=&cpu.job{
            if item_is_egg(j.output)||j.inputs.iter().chain(&j.missing).chain(&j.reserved).any(|(id,_)|item_is_egg(*id))
                ||j.output_buffer.is_some_and(|(id,_)|item_is_egg(id))
                ||j.steps.iter().any(|s|item_is_egg(s.output)||s.inputs.iter().chain(&s.reserved).any(|(id,_)|item_is_egg(*id))||s.output_buffer.is_some_and(|(id,_)|item_is_egg(id))){return false}
        }
    }
    #[cfg(feature="qa-normal-egg-holder-clock")]
    for node in t.kinetic.nodes.values(){
        // HPC1 slots 1..4 do not appear in the legacy generic collector.
        // Slot0 mirrors hopper_buffer; any egg in any native slot is
        // refused, never projected into the owned physical table twice.
        if node.common_hopper_slots().is_some_and(|slots|slots.into_iter().flatten().any(egg)){
            #[cfg(all(test,feature="qa-normal-egg-hopper-durable"))]
            if finalized::hopper_scope(){continue;}
            return false
        }
    }
    true
}
fn collect(p:Option<&PlayerSave>,dims:&[DimView<'_>])->Result<Vec<OwnedRow>,SaveError>{
    let p=p.ok_or_else(fail)?;let reg=ItemRegistry::new();let mut found=BTreeMap::new();
    let mut insert=|loc,stack:Option<ItemStack>,drop|->Result<(),SaveError>{
        let Some(stack)=stack.filter(|s|egg(*s))else{return Ok(())};
        let row=OwnedRow{loc,stack,drop};if !row.valid(&reg)||found.len()>=MAX_ROWS||found.insert(loc,row).is_some(){return Err(fail())}Ok(())
    };
    let mut all=Vec::new();
    // Canonical physical player slots. Unsupported armor, ender or any
    // nested owner cannot be admitted by equality of totals alone.
    for (i,&s) in p.survival.inventory.slots.iter().enumerate(){insert(Locator::Main(i as u16),s,None)?;}
    insert(Locator::Offhand,p.survival.offhand(),None)?;
    collect_survival_component_claims(&p.survival,&mut all,|_|true);
    for dim in dims{
        let w=dim.world;let d=w.dimension.id();
        if !eggs::rows(w).is_empty()||dim.tech.is_some_and(|t|!no_hidden_egg(t)){return Err(fail())}
        for (&pos,c) in dim.slots.chests{
            for (i,&s) in c.slots.iter().enumerate(){
                if s.is_some_and(egg)&&(!w.is_resident(pos)||storage::automation_chest_view(w,pos).is_none()){#[cfg(test)] eprintln!("B2_DIAG invalid chest dim={d} pos={pos:?} resident={} block={:?}",w.is_resident(pos),w.get_block(pos));return Err(fail())}
                insert(Locator::Chest(d,[pos.x,pos.y,pos.z],i as u8),s,None)?;
            }
        }
        for (i,row) in w.drop_records().iter().enumerate(){
            if egg(row.stack){let i=u16::try_from(i).map_err(|_|fail())?;insert(Locator::Drop(d,i),Some(row.stack),Some(drop_bits(row)))?;}
        }
        eggs::collect_dim(w,&dim.slots,dim.tech,dim.mobs,dim.end,&mut all,|_|true);
        #[cfg(all(test,feature="qa-normal-egg-hopper-durable"))]
        if finalized::hopper_scope(){
            if let Some(t)=dim.tech {for (&pos,node) in &t.kinetic.nodes {
                let Some(slots)=node.common_hopper_slots()else{continue};
                if !slots.iter().flatten().any(|s|egg(*s)){continue}
                if d!=Dimension::Overworld.id()||!common_hopper_profile::h2_resident(w,pos)||!node.common_hopper_valid(&reg){return Err(fail())}
                for (i,&stack) in slots.iter().enumerate(){
                    if let Some(s)=stack.filter(|s|egg(*s)){
                        if !valid_stack(s,&reg)||s.count!=1{return Err(fail())}
                        insert(Locator::Hopper(d,[pos.x,pos.y,pos.z],i as u8),Some(s),None)?;
                        // Generic collect_dim enumerates actual hopper_buffer (slot0).
                        // Only authenticated physical tails extend that multiset.
                        if i>0{all.push(s);}
                    }
                }
            }}
        }
    }
    // Packed SHK/nested boxes are a separate scope. Unknown nested
    // ownership is never assumed empty; ordinary unscoped parser and
    // writer are unchanged and keep supporting their existing formats.
    if all.iter().any(|s|s.shulker_box.is_some()||s.item==crate::item::ITEM_SHULKER_BOX){return Err(fail())}
    let claims:Vec<_>=all.into_iter().filter(|s|egg(*s)).collect();
    if claims.iter().any(|s|!valid_stack(*s,&reg)){return Err(fail())}
    let rows:Vec<_>=found.into_values().collect();
    let physical:Vec<_>=rows.iter().map(|r|r.stack).collect();
    // Multiset is a cross-check for unsupported physical holder leaks;
    // exact locator/slot/ground-state bytes are the actual witness.
    if eggs::stack_bytes(&claims)?!=eggs::stack_bytes(&physical)?{#[cfg(test)] eprintln!("B2_DIAG multiset claims={claims:?} physical={physical:?}");return Err(fail())}
    Ok(rows)
}
fn live_rows(p:Option<&PlayerSave>,w:&World,e:&SaveExtras<'_>,others:&[(&World,&SaveExtras<'_>)])->Result<Vec<OwnedRow>,SaveError>{
    let dims:Vec<_>=std::iter::once((w,e)).chain(others.iter().copied()).map(|(w,e)|DimView{
        world:w,slots:VanillaSavedSlots::from(e),tech:e.tech,mobs:e.village.as_ref().map_or(&[],|v|v.mobs),end:e.endgame}).collect();
    collect(p,&dims)
}
fn loaded_rows(g:&SaveGame)->Result<Vec<OwnedRow>,SaveError>{
    let mut dims=vec![DimView{world:&g.world,slots:VanillaSavedSlots{furnaces:&g.furnaces,chests:&g.chests,enchanting:&g.enchanting,anvils:&g.anvils,brewing:Some(&g.brewing)},tech:Some(&g.tech),mobs:&g.village_mobs,end:Some(&g.endgame)}];
    for d in &g.others{dims.push(DimView{world:&d.world,slots:VanillaSavedSlots{furnaces:&d.furnaces,chests:&d.chests,enchanting:&d.enchanting,anvils:&d.anvils,brewing:Some(&d.brewing)},tech:Some(&d.tech),mobs:&d.village_mobs,end:Some(&d.endgame)});}
    collect(g.player.as_ref(),&dims)
}
#[cfg(all(test,feature="qa-normal-egg-hopper-durable"))]
fn h2_loaded_rows(g:&SaveGame,tech:&[TechState])->Result<Vec<OwnedRow>,SaveError>{
    if tech.len()!=1+g.others.len(){return Err(fail())}
    let mut dims=vec![DimView{world:&g.world,slots:VanillaSavedSlots{furnaces:&g.furnaces,chests:&g.chests,enchanting:&g.enchanting,anvils:&g.anvils,brewing:Some(&g.brewing)},tech:Some(&tech[0]),mobs:&g.village_mobs,end:Some(&g.endgame)}];
    for (i,d) in g.others.iter().enumerate(){dims.push(DimView{world:&d.world,slots:VanillaSavedSlots{furnaces:&d.furnaces,chests:&d.chests,enchanting:&d.enchanting,anvils:&d.anvils,brewing:Some(&d.brewing)},tech:Some(&tech[i+1]),mobs:&d.village_mobs,end:Some(&d.endgame)});}
    collect(g.player.as_ref(),&dims)
}
fn validate(g:&SaveGame,l:&HolderLedger)->Result<(),SaveError>{
    l.valid()?;
    if g.player.is_none()||g.ecossistema.is_some(){return Err(fail())}
    if let Err(e)=validate_body_rows(g,&l.body){
        #[cfg(test)] eprintln!("B2_DIAG body projection rejected: {e:?}, active={:?}, dims={:?}",g.dimension,g.others.iter().map(|d|d.dimension).collect::<Vec<_>>());
        return Err(e)
    }
    let rows=loaded_rows(g).map_err(|e|{#[cfg(test)] eprintln!("B2_DIAG loaded holder collection rejected: {e:?}");e})?;
    if rows!=l.rows{#[cfg(test)] eprintln!("B2_DIAG holder mismatch got={rows:?} expected={:?}",l.rows);return Err(fail())}
    Ok(())
}
thread_local!{
    static SCOPE:Cell<Option<u128>>=const{Cell::new(None)};
    static READ:RefCell<Option<HolderLedger>>=const{RefCell::new(None)};
    static WRITE:RefCell<Option<HolderLedger>>=const{RefCell::new(None)};
}
fn scoped(i:u128)->bool{fixture_access()&&SCOPE.with(|v|v.get()==Some(i))}
#[cfg(all(test,feature="qa-normal-egg-stock-checkpoint"))]
thread_local!{static B3B_OCC_SCOPE:Cell<bool>=const{Cell::new(false)};}
#[cfg(all(test,feature="qa-normal-egg-stock-checkpoint"))]
fn b3b_occupation_required()->bool{B3B_OCC_SCOPE.with(Cell::get)}
#[cfg(all(test,feature="qa-normal-egg-stock-checkpoint"))]
fn b3b_exact_occupation<'a>(worlds:impl IntoIterator<Item=&'a World>)->bool{
    let mut found=0;
    for w in worlds{
        if let Some(occ)=&w.engine_occupation{
            let Some(clock)=w.native_clock else{return false};
            if w.dimension!=Dimension::Overworld||!occ.known()
                ||crate::slime_population::EngineOccupation::restore(clock,true,occ.sampled_ticks(),&occ.records()).as_ref()!=Some(occ){return false}
            found+=1;
        }
    }
    found==1
}
#[cfg(feature="qa-normal-egg-holder-clock")]
thread_local!{static CLOCK_SCOPE:Cell<bool>=const{Cell::new(false)};}
#[cfg(feature="qa-normal-egg-holder-clock")]
fn clock_required()->bool{CLOCK_SCOPE.with(Cell::get)}
#[cfg(not(feature="qa-normal-egg-holder-clock"))]
fn clock_required()->bool{false}
#[cfg(all(test,feature="qa-normal-egg-holder-clock"))]
struct ClockScopeGuard{_base:ScopeGuard}
#[cfg(all(test,feature="qa-normal-egg-holder-clock"))]
impl Drop for ClockScopeGuard{fn drop(&mut self){CLOCK_SCOPE.with(|v|v.set(false));}}
#[cfg(all(test,feature="qa-normal-egg-holder-clock"))]
fn begin_clock_scope(instance:u128)->Result<ClockScopeGuard,SaveError>{
    if clock_required(){return Err(fail())}let base=begin_scope(instance)?;
    CLOCK_SCOPE.with(|v|v.set(true));Ok(ClockScopeGuard{_base:base})
}
#[cfg(feature="qa-normal-egg-holder-clock")]
fn exact_clock_worlds<'a>(worlds:impl IntoIterator<Item=&'a World>)->bool{
    if !clock_required(){return true}
    let mut found=0;
    for w in worlds{
        if let Some(c)=w.native_clock{
            if w.dimension!=Dimension::Overworld||crate::native_world_clock::Clock::from_parts(c.day_ticks(),c.simulated_ticks(),c.remainder(),c.daylight()).is_err(){return false}
            found+=1;
        }
    }
    found==1
}

#[cfg(test)]
struct ScopeGuard{_base:Flag}
#[cfg(test)]
impl Drop for ScopeGuard{fn drop(&mut self){SCOPE.with(|v|v.set(None));}}
#[cfg(test)]
fn begin_scope(i:u128)->Result<ScopeGuard,SaveError>{
    if i==0||SCOPE.with(|v|v.get().is_some()){return Err(fail())}
    let base=fixture()?;SCOPE.with(|v|v.set(Some(i)));Ok(ScopeGuard{_base:base})
}
struct Expected(&'static std::thread::LocalKey<RefCell<Option<HolderLedger>>>);
impl Drop for Expected{fn drop(&mut self){self.0.with(|v|*v.borrow_mut()=None);}}
fn expect(key:&'static std::thread::LocalKey<RefCell<Option<HolderLedger>>>,l:&HolderLedger)->Result<Expected,SaveError>{
    if !scoped(l.body.instance)||key.with(|v|v.borrow().is_some()){return Err(fail())}
    l.valid()?;key.with(|v|*v.borrow_mut()=Some(l.clone()));Ok(Expected(key))
}
pub(in crate::save) fn exact_inner(g:&SaveGame)->bool{
    #[cfg(all(test,feature="qa-normal-egg-cow-traits-carrier"))]
    if finalized::scope_instance().is_some(){return finalized::exact_inner(g)}
    if !decoding_inner(){return false}
    READ.with(|v|v.borrow().as_ref().is_some_and(|l|scoped(l.body.instance)&&validate(g,l).is_ok()))
}
pub(in crate::save) fn inner_write(p:Option<&PlayerSave>,w:&World,e:&SaveExtras<'_>,others:&[(&World,&SaveExtras<'_>)],packed:bool)->Option<bool>{
    #[cfg(all(test,feature="qa-normal-egg-cow-traits-carrier"))]
    if finalized::scope_instance().is_some(){return Some(finalized::write_exact(p,w,e,others,packed))}

    WRITE.with(|v|v.borrow().as_ref().map(|l|{
        #[cfg(feature="qa-normal-egg-holder-clock")]
        if !exact_clock_worlds(std::iter::once(w).chain(others.iter().map(|(w,_)|*w))){return false}
        #[cfg(all(test,feature="qa-normal-egg-stock-checkpoint"))]
        if b3b_occupation_required()&&(!b3b_exact_occupation(std::iter::once(w).chain(others.iter().map(|(w,_)|*w)))||l.body.highwater!=0||!l.body.claims.is_empty()){return false}
        scoped(l.body.instance)&&!packed&&live_rows(p,w,e,others).is_ok_and(|r|r==l.rows)
    }))
}
// Only the existing supported numeric ordinary inner layout is within
// this codec fixture. No signed/private ASCII-version wrapper chains
// (including NEO1/SEG1/SHK) or new normal-world enrollment.
fn ordinary_inner(v:u32)->bool{matches!(v,SAVE_VERSION|SAVE_VERSION_ECO|SAVE_VERSION_OFFHAND|SAVE_VERSION_CHEST_POSE|SAVE_VERSION_DISCOVERY|SAVE_VERSION_ENDER_STORAGE|SAVE_VERSION_BARREL|SAVE_VERSION_NEW_MOBS)&&supported_disk_version(v)}
// Inspect only length/footer/CRC/version chain. The existing NWC1 and
// HPC1 parsers still own semantic validation and restoration. No generic
// supported wrapper transit and no reverse/private nested chain.
#[cfg(feature="qa-normal-egg-holder-clock")]
fn strip_native(raw:&[u8],version:u32,footer:&[u8;4],min:usize,max:usize)->Result<Vec<u8>,SaveError>{
    if raw.len()<8+16+min||save_version_of(raw)!=Some(version){return Err(fail())}
    let end=raw.len()-4;if crc32(&raw[..end]).to_le_bytes()!=raw[end..]{return Err(SaveError::ChecksumMismatch)}
    let f=end-12;if &raw[f+8..end]!=footer{return Err(fail())}
    let n=u32::from_le_bytes(raw[f..f+4].try_into().unwrap())as usize;
    let inner=u32::from_le_bytes(raw[f+4..f+8].try_into().unwrap());
    if !(min..=max).contains(&n)||inner==version||!supported_disk_version(inner){return Err(fail())}
    let start=f.checked_sub(n).filter(|&i|i>=8).ok_or_else(fail)?;
    let mut base=raw[..start].to_vec();base[4..8].copy_from_slice(&inner.to_le_bytes());let crc=crc32(&base);base.extend(crc.to_le_bytes());Ok(base)
}
fn owned_inner(raw:&[u8])->bool{
    #[cfg(feature="qa-normal-egg-holder-clock")]
    if clock_required(){
        #[cfg(all(test,feature="qa-normal-egg-stock-checkpoint"))]
        let occupancy;
        #[cfg(all(test,feature="qa-normal-egg-stock-checkpoint"))]
        let raw=if b3b_occupation_required(){
            occupancy=match strip_native(raw,occupation_profile::VERSION,b"OCCF",13,13+crate::slime_population::MAX_OCCUPIED_ROWS*16){Ok(v)=>v,Err(_)=>return false};
            if save_version_of(&occupancy)!=Some(native_clock_profile::VERSION){return false}
            occupancy.as_slice()
        }else{raw};
        let Ok(inner)=strip_native(raw,native_clock_profile::VERSION,b"NWCF",21,21)else{return false};
        if save_version_of(&inner)==Some(common_hopper_profile::VERSION){
            // HPC1 existing CAP 65,536, 13-byte address + 4 native slots,
            // each bounded by its real decoder, 4-byte row count.
            let Ok(base)=strip_native(&inner,common_hopper_profile::VERSION,b"HPCF",4+13+40,65_536*(13+4*50)+4)else{return false};
            return save_version_of(&base).is_some_and(ordinary_inner)
        }
        return save_version_of(&inner).is_some_and(ordinary_inner)
    }
    save_version_of(raw).is_some_and(ordinary_inner)
}

fn split(raw:&[u8])->Result<(Vec<u8>,HolderLedger),SaveError>{
    if save_version_of(raw)!=Some(VERSION)||raw.len()<8+4+12+28{return Err(fail())}
    let end=raw.len()-4;if crc32(&raw[..end]).to_le_bytes()!=raw[end..]{return Err(SaveError::ChecksumMismatch)}
    let foot=end-12;if &raw[foot+8..end]!=FOOT{return Err(fail())}
    let n=u32::from_le_bytes(raw[foot..foot+4].try_into().unwrap())as usize;
    let v=u32::from_le_bytes(raw[foot+4..foot+8].try_into().unwrap());
    if n>MAX_PAYLOAD{return Err(fail())}
    let start=foot.checked_sub(n).filter(|&x|x>=8).ok_or_else(fail)?;
    let l=HolderLedger::parse(&raw[start..foot])?;
    let mut base=raw[..start].to_vec();base[4..8].copy_from_slice(&v.to_le_bytes());let crc=crc32(&base);base.extend(crc.to_le_bytes());if !owned_inner(&base){return Err(fail())}Ok((base,l))
}
fn raw_wrap(base:&[u8],l:&HolderLedger)->Result<Vec<u8>,SaveError>{
    let v=save_version_of(base).ok_or_else(fail)?;if !owned_inner(base){return Err(fail())}
    if base.len()<12||crc32(&base[..base.len()-4]).to_le_bytes()!=base[base.len()-4..]{return Err(fail())}
    let p=l.bytes()?;let mut out=base[..base.len()-4].to_vec();out[4..8].copy_from_slice(&VERSION.to_le_bytes());
    out.extend(&p);out.extend((p.len()as u32).to_le_bytes());out.extend(v.to_le_bytes());out.extend(FOOT);let crc=crc32(&out);out.extend(crc.to_le_bytes());Ok(out)
}
fn read_owned(raw:&[u8])->Result<(SaveGame,HolderLedger),SaveError>{
    #[cfg(all(test,feature="qa-normal-egg-cow-traits-carrier"))]
    if finalized::scope_instance().is_some(){return Err(fail())}
    if decoding_inner()||SCOPE.with(|v|v.get().is_none()){return Err(fail())}
    let (base,l)=split(raw)?;if !scoped(l.body.instance){return Err(fail())}
    let _inner=begin(&INNER)?;let _expected=expect(&READ,&l)?;
    let mut g=game_from_bytes(&base).map_err(|e|{#[cfg(test)] eprintln!("B2_DIAG native dispatch header={:?} error={e:?}",save_version_of(&base));e})?;validate(&g,&l)?;
    #[cfg(feature="qa-normal-egg-holder-clock")]
    if !exact_clock_worlds(std::iter::once(&g.world).chain(g.others.iter().map(|d|&d.world))){return Err(fail())}
    #[cfg(all(test,feature="qa-normal-egg-stock-checkpoint"))]
    if b3b_occupation_required()&&(!b3b_exact_occupation(std::iter::once(&g.world).chain(g.others.iter().map(|d|&d.world)))||l.body.highwater!=0||!l.body.claims.is_empty()){return Err(fail())}
    if raw_wrap(&base,&l)?.as_slice()!=raw{return Err(fail())}g.versao=VERSION;Ok((g,l))
}
pub(in crate::save) fn decode(raw:&[u8])->Result<SaveGame,SaveError>{read_owned(raw).map(|v|v.0)}
#[cfg(test)]
fn wrap(base:&[u8],l:&HolderLedger)->Result<Vec<u8>,SaveError>{eprintln!("B2_DIAG base header={:?} len={} supported_numeric={}",save_version_of(base),base.len(),owned_inner(base));let bytes=raw_wrap(base,l).map_err(|e|{eprintln!("B2_DIAG raw wrap error={e:?}");e})?;read_owned(&bytes)?;Ok(bytes)}
#[cfg(test)]
fn persist(path:&Path,base:&[u8],l:&HolderLedger)->Result<(),SaveError>{
    let bytes=wrap(base,l)?;checked_save_write_in_scope(path,&bytes,&[VERSION])
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::{block::{self,AIR,CHEST,STORAGE_DRIVE},chunk::{Chunk,ChunkPos},storage::{ChestState,ChestPose,ChestFacing,ChestHalf},tech::{MachineKind,VoltageTier}};
    const INSTANCE:u128=0x1fd9_f642_3ac7_79f2_9973_4fb1_1d46_cab5;
    const POS:Vec3=Vec3::new(4.5,220.,4.5);
    fn cow(id:u64,stamp:Option<(u128,u64)>)->FarmRecord{FarmRecord{id,kind:MobKind::Cow,pos:POS,yaw:0.,health:7.,juvenile_ticks:0,cooldown_ticks:0,
        sheared:false,wool_color:crate::dye_palette::DyeColor::White,egg_seconds_left:None,extra:stamp.map(|(instance,token)|FarmExtra::NormalEggCow{instance,token})}}
    fn stack(n:u8)->ItemStack{ItemStack::new(&ItemRegistry::new(),spawn_egg::COW,n)}
    fn body(live:bool,highwater:u64)->Ledger{
        Ledger{instance:INSTANCE,highwater,claims:if live{vec![Claim{token:highwater,dimension:Dimension::Infernal.id(),id:313}]}else{vec![]},pending:None}
    }
    fn xy(x:i32,z:i32)->IVec3{IVec3::new(x,220,z)}
    fn mk_world(seed:u64,d:Dimension)->World{
        let mut w=World::new_dimension(seed,d);let mut chunk=Chunk::new(ChunkPos::new(0,0));chunk.edited=true;w.insert_chunk(chunk);w
    }
    fn drop(stack:ItemStack,pos:Vec3,vel:Vec3)->DroppedItem{let mut d=DroppedItem::new(stack,pos,vel);d.age=5.25;d.pickup_delay=0.75;d}
    #[derive(Clone,Copy)]
    enum Case{Exact,Relocated,DropMoved,ForeignEgg,Named,Armor,Ender,Unsupported,Digital,StaleChest,ForeignBody,WrongAnchor,WrongDim,Zero}
    struct Material{
        ow:World,nether:World,end:World,player:PlayerSave,
        chest:HashMap<IVec3,ChestState>,foreign:HashMap<IVec3,ChestState>,
        tech:TechState,anvils:HashMap<IVec3,AnvilState>,
    }
    impl Material{
        fn new(case:Case)->Self{
            let seed=197;let mut ow=mk_world(seed,Dimension::Overworld);let mut nether=mk_world(seed,Dimension::Infernal);let end=mk_world(seed,Dimension::Final);
            let zero=matches!(case,Case::Zero);let mut normal_rows=vec![];
            if !zero{normal_rows.push(cow(81,None));}
            let anchor=if matches!(case,Case::WrongAnchor){INSTANCE+1}else{INSTANCE};
            ow.set_normal_egg_farm_schema(&normal_rows,Some(anchor)).unwrap();
            if !zero{
                let stamp=if matches!(case,Case::ForeignBody){INSTANCE+1}else{INSTANCE};
                if matches!(case,Case::WrongDim){normal_rows.push(cow(313,Some((stamp,9))));ow.set_normal_egg_farm_schema(&normal_rows,Some(anchor)).unwrap();}
                else{nether.set_normal_egg_farm_schema(&[cow(313,Some((stamp,9)))],None).unwrap();}
            }
            let reg=ItemRegistry::new();let mut player=SurvivalState::new();
            let mut chest=HashMap::new();let mut foreign=HashMap::new();let mut tech=TechState::new();let mut anvils=HashMap::new();
            let (left,right,barrel,ordinary)=(xy(4,4),xy(5,4),xy(4,6),xy(7,4));
            ow.set_block_quiet(left,storage::chest_block(ChestPose{facing:ChestFacing::North,half:ChestHalf::Left}));
            ow.set_block_quiet(right,storage::chest_block(ChestPose{facing:ChestFacing::North,half:ChestHalf::Right}));
            ow.set_block_quiet(barrel,crate::barrel::Facing(1).id());
            ow.set_block_quiet(ordinary,CHEST);nether.set_block_quiet(left,CHEST);
            let mut c=ChestState::new();c.slots[1]=Some(ItemStack::new(&reg,crate::item::ITEM_STONE,13));chest.insert(ordinary,c);
            let drive=xy(8,8);ow.set_block_quiet(drive,STORAGE_DRIVE);tech.ensure_digital_device(drive,STORAGE_DRIVE);
            let drv=tech.digital.drives.get_mut(&drive).unwrap();assert!(drv.insert_cell_item(crate::item::ITEM_STORAGE_CELL_1K));assert_eq!(drv.cells[0].insert(crate::item::ITEM_STONE,29),0);
            let gen=xy(10,8);ow.set_block_quiet(gen,MachineKind::Generator.block());tech.ensure_machine(gen,MachineKind::Generator,VoltageTier::Low);
            tech.machines.get_mut(&gen).unwrap().fuel=Some(ItemStack::new(&reg,crate::item::ITEM_COAL,3));
            if !zero{
                player.inventory.slots[0]=Some(stack(7));player.inventory.slots[9]=Some(stack(11));player.set_offhand(Some(stack(3)),&reg).unwrap();
                for (p,n) in [(left,4),(right,4),(barrel,2)]{let mut c=ChestState::new();c.slots[0]=Some(stack(n));chest.insert(p,c);}
                let mut c=ChestState::new();c.slots[0]=Some(stack(5));foreign.insert(left,c);
                let dpos=if matches!(case,Case::DropMoved){POS+Vec3::new(0.25,0.,0.)}else{POS};
                ow.set_drop_records(&[drop(stack(6),dpos,Vec3::new(0.25,0.,0.))],&reg).unwrap();
                nether.set_drop_records(&[drop(stack(1),POS,Vec3::ZERO)],&reg).unwrap();
            }
            match case{
                Case::Relocated=>player.inventory.slots.swap(0,1),
                Case::ForeignEgg=>player.inventory.slots[0]=Some(ItemStack::new(&reg,spawn_egg::PIG,7)),
                Case::Named=>{let mut v=stack(7);v.name=crate::item::ItemName::new("other");player.inventory.slots[0]=Some(v);},
                Case::Armor=>{player.armor[0]=Some(stack(1));},
                Case::Ender=>{player.replace_ender_slot(0,Some(stack(1)),&reg).unwrap();},
                Case::Unsupported=>{let p=xy(12,4);ow.set_block_quiet(p,block::ANVIL);let mut a=AnvilState::default();a.left=Some(stack(1));anvils.insert(p,a);},
                Case::Digital=>{tech.digital.drives.get_mut(&drive).unwrap().cells[0].insert(spawn_egg::COW,9);},
                Case::StaleChest=>{ow.set_block_quiet(left,AIR);},
                _=>{}
            }
            let player=PlayerSave::new(POS,0.,0.,POS,player);
            Self{ow,nether,end,player,chest,foreign,tech,anvils}
        }
        /// Real existing serializer under exact private WRITE expectation.
        /// Negative reader controls use the actual native BODY serializer
        /// only in tests (same independent negative technique as NEO1).
        fn materialize(&self,l:&HolderLedger,writer:bool)->Result<Vec<u8>,SaveError>{
            let(f,t,e,empty,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
            let extras=SaveExtras{furnaces:&f,chests:&self.chest,button_timers:&t,enchanting:&e,anvils:&self.anvils,tech:Some(&self.tech),village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
            let other=SaveExtras{furnaces:&f,chests:&self.foreign,button_timers:&t,enchanting:&e,anvils:&a,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
            let clean=SaveExtras{furnaces:&f,chests:&empty,button_timers:&t,enchanting:&e,anvils:&a,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
            let others=[(&self.nether,&other),(&self.end,&clean)];
            if writer{
                let _guard=expect(&WRITE,l)?;
                game_to_bytes_with_discoveries(197,&self.ow,&self.player,&extras,&others,&Weather::new(197),None,&Default::default())
            }else{Ok(game_to_bytes_body(197,&self.ow,Some(&self.player),&extras,&others,&Weather::new(197),None,None,true))}
        }
        fn ledger(&self,live:bool,highwater:u64)->HolderLedger{
            let(f,t,e,empty,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
            let extras=SaveExtras{furnaces:&f,chests:&self.chest,button_timers:&t,enchanting:&e,anvils:&self.anvils,tech:Some(&self.tech),village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
            let other=SaveExtras{furnaces:&f,chests:&self.foreign,button_timers:&t,enchanting:&e,anvils:&a,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
            let clean=SaveExtras{furnaces:&f,chests:&empty,button_timers:&t,enchanting:&e,anvils:&a,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
            let rows=live_rows(Some(&self.player),&self.ow,&extras,&[(&self.nether,&other),(&self.end,&clean)]).unwrap();
            HolderLedger{body:body(live,highwater),rows}
        }
    }
    struct Clean(std::path::PathBuf);impl Drop for Clean{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    fn temp()->Clean{
        let n=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let p=std::env::temp_dir().join(format!("tc-holder-b2-{}-{n}",std::process::id()));std::fs::create_dir(&p).unwrap();Clean(p)
    }
    fn export(name:&str,b:&[u8]){if let Some(root)=std::env::var_os("TC_NORMAL_EGG_HOLDER_B2_EXPORT"){let p=std::path::PathBuf::from(root);std::fs::create_dir_all(&p).unwrap();std::fs::write(p.join(name),b).unwrap();}}
    #[test]
    fn normal_egg_holder_b2_codec_actual_owned_rows_and_zero(){
        let scope=begin_scope(INSTANCE).unwrap();
        let m=Material::new(Case::Exact);let l=m.ledger(true,9);
        assert_eq!(l.rows.len(),9);
        assert_eq!(l.rows.iter().map(|r|u32::from(r.stack.count)).sum::<u32>(),43);
        assert_eq!(l.rows[0].loc,Locator::Main(0));assert_eq!(l.rows[1].loc,Locator::Main(9));assert_eq!(l.rows[2].loc,Locator::Offhand);
        assert!(l.rows.iter().any(|r|r.loc==Locator::Chest(0,[4,220,4],0)&&r.stack==stack(4)));
        assert!(l.rows.iter().any(|r|r.loc==Locator::Chest(0,[5,220,4],0)&&r.stack==stack(4)));
        assert!(l.rows.iter().any(|r|r.loc==Locator::Chest(1,[4,220,4],0)&&r.stack==stack(5)));
        assert_eq!(HolderLedger::parse(&l.bytes().unwrap()).unwrap(),l);
        let base=m.materialize(&l,true).unwrap();assert!(!base.is_empty());let full=wrap(&base,&l).unwrap();
        assert!(game_from_bytes(&base).is_err());let (g,back)=read_owned(&full).unwrap();assert_eq!(back,l);
        assert_eq!(loaded_rows(&g).unwrap(),l.rows);
        assert_eq!(g.tech.digital.drives[&xy(8,8)].cells[0].count(crate::item::ITEM_STONE),29);
        assert_eq!(g.tech.machines[&xy(10,8)].fuel.unwrap().count,3);
        assert_eq!(g.chests[&xy(7,4)].slots[1].unwrap().count,13);
        assert!(g.others.iter().find(|d|d.dimension==Dimension::Infernal).unwrap().world.farm_records().iter().any(|r|r.extra==Some(FarmExtra::NormalEggCow{instance:INSTANCE,token:9})));
        let root=temp();let path=root.0.join("mundo.dvxl");persist(&path,&base,&l).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(),full);assert_eq!(loaded_rows(&load_game(&path).unwrap()).unwrap(),l.rows);
        let z=Material::new(Case::Zero);let zero=z.ledger(false,0);assert_eq!(zero.body.highwater,0);assert!(zero.rows.is_empty());
        let bare_zero=z.materialize(&zero,true).unwrap();let full_zero=wrap(&bare_zero,&zero).unwrap();
        persist(&path,&bare_zero,&zero).unwrap();let gz=load_game(&path).unwrap();assert!(loaded_rows(&gz).unwrap().is_empty());
        assert_eq!(farm_save::decode_normal(gz.world.farm_archive()).unwrap().1,Some(INSTANCE));assert!(gz.world.farm_records().is_empty());
        assert!(game_from_bytes(&bare_zero).is_err());
        let retired=z.ledger(false,9);let full_retired=wrap(&z.materialize(&retired,true).unwrap(),&retired).unwrap();
        assert_eq!(read_owned(&full_retired).unwrap().1.body.highwater,9);
        export("holder-outer-full.dvxl",&full);export("holder-stripped-full.dvxl",&base);export("holder-outer-zero.dvxl",&full_zero);export("holder-stripped-zero.dvxl",&bare_zero);
        export("holder-outer-retired.dvxl",&full_retired);export("holder-stripped-retired.dvxl",&split(&full_retired).unwrap().0);
        std::mem::drop(scope);assert!(game_from_bytes(&full).is_err());assert!(game_from_bytes(&full_zero).is_err());
        let _foreign=begin_scope(INSTANCE+1).unwrap();assert!(game_from_bytes(&full).is_err());assert!(game_from_bytes(&full_zero).is_err());
        println!("NORMAL_EGG_HOLDER_B2_CODEC_OK actual_writer_reader=1 physical_rows9_total43=1 double_chest_equal_distinct=1 active_inactive=1 offhand=1 exact_drop_bits=1 unrelated_machine_cell_chest=1 native_body_marker=1 atomic_cold=2 zero_anchor=1 retired_highwater9=1 bare_unscoped_foreign_refused=1");
    }
    #[test]
    fn normal_egg_holder_b2_malformed_relocated_aggregate_refusals(){
        let _scope=begin_scope(INSTANCE).unwrap();
        let m=Material::new(Case::Exact);let l=m.ledger(true,9);
        let base=m.materialize(&l,true).unwrap();let full=wrap(&base,&l).unwrap();
        let root=temp();let path=root.0.join("mundo.dvxl");persist(&path,&base,&l).unwrap();
        let native_control=m.materialize(&l,false).unwrap();assert!(wrap(&native_control,&l).is_ok(),"native negative fixture needs same-path positive control");
        for case in [Case::Relocated,Case::DropMoved,Case::ForeignEgg,Case::Named,Case::Armor,Case::Ender,Case::Unsupported,Case::Digital,Case::StaleChest]{
            let wrong=Material::new(case);assert!(wrong.materialize(&l,true).map_or(true,|b|b.is_empty()),"writer accepted incompatible holders");
            let raw=wrong.materialize(&l,false).unwrap();let forged=raw_wrap(&raw,&l).unwrap();
            assert!(game_from_bytes(&forged).is_err(),"reader accepted incompatible holders");
            assert_eq!(std::fs::read(&path).unwrap(),full);
        }
        for case in [Case::ForeignBody,Case::WrongAnchor,Case::WrongDim]{
            let bad=Material::new(case);let raw=bad.materialize(&l,false).unwrap();let forged=raw_wrap(&raw,&l).unwrap();
            assert!(game_from_bytes(&forged).is_err());assert!(persist(&path,&raw,&l).is_err());assert_eq!(std::fs::read(&path).unwrap(),full);
        }
        // Actual separately supported SHK projection/owner with ordinary content.
        let reg=ItemRegistry::new();let mut boxes=crate::shulker_box::ShulkerBoxes::default();let id=boxes.create_packed().unwrap();
        boxes.records.get_mut(&id).unwrap().chest.slots[0]=Some(ItemStack::new(&reg,crate::item::ITEM_STONE,3));
        assert!(!crate::shulker_box::optional_contents_supported(stack(1)));
        let mut packed=ItemStack::new(&reg,crate::item::ITEM_SHULKER_BOX,1);packed.shulker_box=Some(id);
        let mut p=PlayerSave::new(POS,0.,0.,POS,SurvivalState::new());p.survival.inventory.slots[0]=Some(packed);
        let ordinary=World::new(197);let(f,c,t,e,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
        let ex=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
        let projection=game_to_bytes_shulker_projection(197,&ordinary,&p,&ex,&[],&Weather::new(197),None,&Default::default()).unwrap();
        let bindings=[shulker_box_profile::Binding{carrier:shulker_box_profile::Carrier::Inventory(0),box_id:id}];
        let shk=shulker_box_profile::seal(&projection,&boxes,&bindings,&reg).unwrap();assert!(shulker_box_profile::open(&shk,&reg).is_ok());assert!(raw_wrap(&shk,&l).is_err());
        let mut bad=l.clone();bad.rows.push(bad.rows[0].clone());assert!(bad.bytes().is_err());
        let mut bad=l.clone();bad.rows.swap(0,1);assert!(bad.bytes().is_err());
        let mut bad=l.clone();bad.rows[0].loc=Locator::Main(1);assert!(wrap(&base,&bad).is_err());
        let mut bad=l.clone();bad.rows[0].stack=stack(6);bad.rows[1].stack=stack(12);assert!(wrap(&base,&bad).is_err());
        let payload=l.bytes().unwrap();let offset=26+17*l.body.claims.len()+2;
        for raw in [{let mut b=payload.clone();b[offset]=5;b},{let mut b=payload.clone();b.push(0);b},{let mut b=payload.clone();b[offset+1]=99;b}]{
            assert!(HolderLedger::parse(&raw).is_err());
        }
        let mut broken=full.clone();let n=broken.len();broken[n-5]^=1;assert!(game_from_bytes(&broken).is_err());
        assert!(raw_wrap(&full,&l).is_err());assert_eq!(std::fs::read(&path).unwrap(),full);
        println!("NORMAL_EGG_HOLDER_B2_REFUSALS_OK actual_writer_reader9=1 foreign_body_anchor_dim=3 duplicate_order_unknown_temp_trailing=1 relocated_same_total=1 stale_drop=1 digital_aggregate=1 actual_SHK_positive_B2_inner_refused=1 native_raw_positive=1 crc=1 prior_file_unchanged=1");
    }
    #[cfg(feature="qa-normal-egg-holder-clock")]
    fn clock_value()->crate::native_world_clock::Clock{
        crate::native_world_clock::Clock::from_parts(96_008,24_077,321_234_567,false).unwrap()
    }
    #[cfg(feature="qa-normal-egg-holder-clock")]
    fn hopper_pos()->IVec3{xy(11,8)}
    #[cfg(feature="qa-normal-egg-holder-clock")]
    fn hopper_stock(reg:&ItemRegistry)->[Option<ItemStack>;5]{
        [Some(ItemStack::new(reg,crate::item::ITEM_STONE,2)),Some(ItemStack::new(reg,crate::item::ITEM_SEEDS,5)),
         Some(ItemStack::new(reg,crate::item::ITEM_BONE_MEAL,13)),Some(ItemStack::new(reg,crate::item::ITEM_WHEAT,4)),
         Some(ItemStack::new(reg,crate::item::ITEM_COAL,1))]
    }
    #[cfg(feature="qa-normal-egg-holder-clock")]
    impl Material{
        fn with_clock(&mut self,hpc:bool,egg_slot:Option<usize>){
            self.ow.native_clock=Some(clock_value());
            if hpc{
                let p=hopper_pos();self.ow.set_block_quiet(p,block::HOPPER);self.tech.ensure_kinetic(p);
                let reg=ItemRegistry::new();let mut slots=hopper_stock(&reg);
                if let Some(i)=egg_slot{slots[i]=Some(stack(3));}
                let node=self.tech.kinetic.nodes.get_mut(&p).unwrap();
                assert!(node.claim_common_hopper(&reg));assert!(node.replace_common_hopper_slots(slots,&reg));node.hopper_cooldown=6;
            }
        }
        fn clock_bytes(&self,l:&HolderLedger,active:Dimension,writer:bool,reverse:bool)->Result<Vec<u8>,SaveError>{
            let(f,t,e,empty,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
            let ex=SaveExtras{furnaces:&f,chests:&self.chest,button_timers:&t,enchanting:&e,anvils:&self.anvils,tech:Some(&self.tech),village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
            let other=SaveExtras{furnaces:&f,chests:&self.foreign,button_timers:&t,enchanting:&e,anvils:&a,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
            let clean=SaveExtras{furnaces:&f,chests:&empty,button_timers:&t,enchanting:&e,anvils:&a,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
            let (w,x,others)=if active==Dimension::Overworld{(&self.ow,&ex,[(&self.nether,&other),(&self.end,&clean)])}
                else{assert_eq!(active,Dimension::Infernal);(&self.nether,&other,[(&self.ow,&ex),(&self.end,&clean)])};
            if writer{
                let _expect=expect(&WRITE,l)?;
                game_to_bytes_with_discoveries(197,w,&self.player,x,&others,&Weather::new(197),None,&Default::default())
            }else{
                // Negative fixture native body + the two real existing
                // wrappers, not a production route or validation bypass.
                let numeric=game_to_bytes_body(197,w,Some(&self.player),x,&others,&Weather::new(197),None,None,true);
                if reverse{Ok(common_hopper_profile::wrap(native_clock_profile::wrap(numeric,w,&others),w,x,&others))}
                else{Ok(native_clock_profile::wrap(common_hopper_profile::wrap(numeric,w,x,&others),w,&others))}
            }
        }
    }
    #[cfg(feature="qa-normal-egg-holder-clock")]
    fn assert_clock_game(g:&SaveGame,l:&HolderLedger,hpc:bool){
        assert_eq!(loaded_rows(g).unwrap(),l.rows);
        let (w,t)=if g.dimension==Dimension::Overworld{(&g.world,&g.tech)}else{
            assert!(g.world.native_clock.is_none());let o=g.others.iter().find(|o|o.dimension==Dimension::Overworld).unwrap();(&o.world,&o.tech)};
        assert_eq!(w.native_clock,Some(clock_value()));
        if hpc{
            let node=&t.kinetic.nodes[&hopper_pos()];assert_eq!(node.common_hopper_slots(),Some(hopper_stock(&ItemRegistry::new())));assert_eq!(node.hopper_cooldown,6);
        }else{assert!(t.kinetic.nodes.values().all(|n|n.common_hopper_slots().is_none()));}
        assert_eq!(farm_save::decode_normal(w.farm_archive()).unwrap().1,Some(INSTANCE));
        assert_eq!(t.digital.drives[&xy(8,8)].cells[0].count(crate::item::ITEM_STONE),29);
    }
    #[cfg(feature="qa-normal-egg-holder-clock")]
    fn export_clock(name:&str,b:&[u8]){
        if let Some(root)=std::env::var_os("TC_NORMAL_EGG_HOLDER_CLOCK_EXPORT"){
            let p=std::path::PathBuf::from(root);std::fs::create_dir_all(&p).unwrap();std::fs::write(p.join(name),b).unwrap();
        }
    }
    #[cfg(feature="qa-normal-egg-holder-clock")]
    fn forge_base(base:&[u8],l:&HolderLedger)->Vec<u8>{
        // Test-only CRC-valid malformed outer. Actual native bytes and
        // exact ledger are preserved; the incorrect inner shape is the
        // only thing bypassing the constructor in this negative proof.
        let v=save_version_of(base).unwrap();let p=l.bytes().unwrap();let mut out=base[..base.len()-4].to_vec();
        out[4..8].copy_from_slice(&VERSION.to_le_bytes());out.extend(&p);out.extend((p.len()as u32).to_le_bytes());out.extend(v.to_le_bytes());out.extend(FOOT);
        let crc=crc32(&out);out.extend(crc.to_le_bytes());out
    }
    #[cfg(feature="qa-normal-egg-holder-clock")]
    #[test]
    fn normal_egg_holder_b2c_clock_hpc_actual_active_inactive_and_zero(){
        let scope=begin_clock_scope(INSTANCE).unwrap();let mut m=Material::new(Case::Exact);m.with_clock(false,None);let l=m.ledger(true,9);
        let base=m.clock_bytes(&l,Dimension::Overworld,true,false).unwrap();assert_eq!(save_version_of(&base),Some(native_clock_profile::VERSION));
        let numeric=strip_native(&base,native_clock_profile::VERSION,b"NWCF",21,21).unwrap();assert!(save_version_of(&numeric).is_some_and(ordinary_inner));
        let full=wrap(&base,&l).unwrap();let g=read_owned(&full).unwrap().0;assert_eq!(g.dimension,Dimension::Overworld);assert_clock_game(&g,&l,false);
        assert!(game_from_bytes(&base).is_err());assert!(game_from_bytes(&forge_base(&numeric,&l)).is_err());assert!(raw_wrap(&numeric,&l).is_err());
        let root=temp();let path=root.0.join("mundo.dvxl");persist(&path,&base,&l).unwrap();assert_clock_game(&load_game(&path).unwrap(),&l,false);
        export_clock("clock-outer-active.dvxl",&full);export_clock("clock-stripped-active.dvxl",&base);
        let mut mixed=Material::new(Case::Exact);mixed.with_clock(true,None);let ml=mixed.ledger(true,9);assert_eq!(ml,l);
        let base_mixed=mixed.clock_bytes(&ml,Dimension::Infernal,true,false).unwrap();assert_eq!(save_version_of(&base_mixed),Some(native_clock_profile::VERSION));
        let hpc=strip_native(&base_mixed,native_clock_profile::VERSION,b"NWCF",21,21).unwrap();assert_eq!(save_version_of(&hpc),Some(common_hopper_profile::VERSION));
        let numeric_hpc=strip_native(&hpc,common_hopper_profile::VERSION,b"HPCF",4+13+40,65_536*(13+4*50)+4).unwrap();assert!(save_version_of(&numeric_hpc).is_some_and(ordinary_inner));
        let full_mixed=wrap(&base_mixed,&ml).unwrap();persist(&path,&base_mixed,&ml).unwrap();
        let g=load_game(&path).unwrap();assert_eq!(g.dimension,Dimension::Infernal);assert_clock_game(&g,&ml,true);
        assert!(g.world.farm_records().iter().any(|r|r.extra==Some(FarmExtra::NormalEggCow{instance:INSTANCE,token:9})));
        assert!(raw_wrap(&hpc,&ml).is_err());assert!(game_from_bytes(&forge_base(&hpc,&ml)).is_err());
        export_clock("clock-outer-inactive.dvxl",&full_mixed);export_clock("clock-stripped-inactive.dvxl",&base_mixed);
        let mut z=Material::new(Case::Zero);z.with_clock(true,None);let zl=z.ledger(false,0);
        let base_zero=z.clock_bytes(&zl,Dimension::Infernal,true,false).unwrap();let full_zero=wrap(&base_zero,&zl).unwrap();persist(&path,&base_zero,&zl).unwrap();
        let gz=load_game(&path).unwrap();assert_clock_game(&gz,&zl,true);assert!(loaded_rows(&gz).unwrap().is_empty());assert_eq!(read_owned(&full_zero).unwrap().1.body.highwater,0);
        assert!(game_from_bytes(&base_zero).is_err());
        export_clock("clock-outer-zero.dvxl",&full_zero);export_clock("clock-stripped-zero.dvxl",&base_zero);
        std::mem::drop(scope);assert!(game_from_bytes(&full).is_err());
        let _legacy_scope=begin_scope(INSTANCE).unwrap();assert!(game_from_bytes(&full).is_err());assert!(game_from_bytes(&full_mixed).is_err());assert!(game_from_bytes(&full_zero).is_err());
        println!("NORMAL_EGG_HOLDER_B2C_CLOCK_OK active_NWC1=1 inactive_NWC1_HPC1=1 exact_clock_remainder=1 all_hopper_slots5_cooldown=1 holder9_total43=1 body_dim=1 actual_atomic_cold=3 zero_anchor=1 stripped_clock_regenerated_refused=2 old_numeric_scope_refused=3");
    }
    #[cfg(feature="qa-normal-egg-holder-clock")]
    #[test]
    fn normal_egg_holder_b2c_hidden_hopper_and_reversed_chain_refusal(){
        let _scope=begin_clock_scope(INSTANCE).unwrap();let mut good=Material::new(Case::Exact);good.with_clock(true,None);let l=good.ledger(true,9);
        let base=good.clock_bytes(&l,Dimension::Overworld,true,false).unwrap();let full=wrap(&base,&l).unwrap();let root=temp();let path=root.0.join("mundo.dvxl");persist(&path,&base,&l).unwrap();
        let native_positive=good.clock_bytes(&l,Dimension::Overworld,false,false).unwrap();assert!(wrap(&native_positive,&l).is_ok(),"same native wrapper path must pass");
        for slot in 0..5{
            let mut bad=Material::new(Case::Exact);bad.with_clock(true,Some(slot));
            assert!(bad.clock_bytes(&l,Dimension::Overworld,true,false).map_or(true,|b|b.is_empty()),"writer accepted egg HPC slot {slot}");
            let native=bad.clock_bytes(&l,Dimension::Overworld,false,false).unwrap();
            assert!(owned_inner(&native),"actual native NWC/HPC wrapper must exist");
            let forged=raw_wrap(&native,&l).unwrap();assert!(game_from_bytes(&forged).is_err(),"reader accepted egg HPC slot {slot}");
            assert!(persist(&path,&native,&l).is_err());assert_eq!(std::fs::read(&path).unwrap(),full);
        }
        let reversed=good.clock_bytes(&l,Dimension::Overworld,false,true).unwrap();
        assert_eq!(save_version_of(&reversed),Some(common_hopper_profile::VERSION));assert!(raw_wrap(&reversed,&l).is_err());
        assert!(game_from_bytes(&forge_base(&reversed,&l)).is_err());
        let mut invalid=base.clone();let at=invalid.len()-16-21+16;invalid[at..at+4].copy_from_slice(&u32::MAX.to_le_bytes());
        let n=invalid.len();let crc=crc32(&invalid[..n-4]);invalid[n-4..].copy_from_slice(&crc.to_le_bytes());
        assert!(owned_inner(&invalid));assert!(game_from_bytes(&raw_wrap(&invalid,&l).unwrap()).is_err());
        // Existing valid signed SEG1 hidden under an actual NWC1 wrapper
        // is not an owned ordinary chain even with correct outer CRC.
        let mut p=PlayerSave::new(POS,0.,0.,POS,SurvivalState::new());p.survival.inventory.slots[0]=Some(stack(1));
        let sw=World::new(eggs::SEED);let signed=game_to_bytes(&sw,Some(&p),&HashMap::new());assert_eq!(save_version_of(&signed),Some(eggs::VERSION));assert!(game_from_bytes(&signed).is_ok());
        let private=native_clock_profile::wrap(signed,&good.ow,&[]);assert_eq!(save_version_of(&private),Some(native_clock_profile::VERSION));
        assert!(raw_wrap(&private,&l).is_err());assert!(game_from_bytes(&forge_base(&private,&l)).is_err());
        let no_clock=Material::new(Case::Exact);assert!(no_clock.clock_bytes(&l,Dimension::Overworld,true,false).map_or(true,|b|b.is_empty()));
        assert_eq!(std::fs::read(&path).unwrap(),full);
        println!("NORMAL_EGG_HOLDER_B2C_REFUSALS_OK all_hopper_egg_slots5_writer_reader=1 same_native_positive_control=1 reversed_HPC_NWC_refused=1 invalid_native_remainder=1 NWC_SEG1_private_refused=1 missing_clock_writer_refused=1 prior_file_unchanged=1");
    }

}

#[cfg(all(test,feature="qa-normal-egg-holder-clock"))]
include!("../../qa/normal_egg_holder_clock_prior.rs");

// B3B actual App stock witness/commit, entirely private test feature.
#[cfg(all(test,feature="qa-normal-egg-stock-checkpoint"))]
mod b3b_stock {
    use super::*;
    #[derive(Clone,Copy,Debug,PartialEq,Eq)]
    pub(crate) enum B3bPlace{Main(u16),Offhand,Chest(u8,[i32;3],u8),Drop(u8,u16),
        #[cfg(feature="qa-normal-egg-hopper-durable")] Hopper(u8,[i32;3],u8),
    }
    #[derive(Clone,Debug,PartialEq,Eq)]
    pub(crate) struct B3bWitness(Vec<OwnedRow>);
    impl B3bWitness{
        pub(crate) fn new(rows:Vec<(B3bPlace,ItemStack,Option<[u32;8]>)>)->Result<Self,SaveError>{
            let mut out=vec![];let items=ItemRegistry::new();
            for (p,stack,drop) in rows{
                let loc=match p{B3bPlace::Main(i)=>Locator::Main(i),B3bPlace::Offhand=>Locator::Offhand,
                    B3bPlace::Chest(d,p,i)=>Locator::Chest(d,p,i),B3bPlace::Drop(d,i)=>Locator::Drop(d,i),
                    #[cfg(feature="qa-normal-egg-hopper-durable")] B3bPlace::Hopper(..)=>return Err(fail())};
                let row=OwnedRow{loc,stack,drop};if !row.valid(&items){return Err(fail())}out.push(row);
            }
            out.sort_by_key(|r|r.loc);
            if out.len()>MAX_ROWS||out.windows(2).any(|w|w[0].loc==w[1].loc){return Err(fail())}
            Ok(Self(out))
        }
        #[cfg(feature="qa-normal-egg-hopper-durable")]
        pub(crate) fn h2_new(rows:Vec<(B3bPlace,ItemStack,Option<[u32;8]>)>)->Result<Self,SaveError>{
            let mut out=vec![];let items=ItemRegistry::new();
            for (p,stack,drop) in rows{
                let loc=match p{B3bPlace::Main(i)=>Locator::Main(i),B3bPlace::Offhand=>Locator::Offhand,
                    B3bPlace::Chest(d,p,i)=>Locator::Chest(d,p,i),B3bPlace::Drop(d,i)=>Locator::Drop(d,i),
                    B3bPlace::Hopper(d,p,i)=>Locator::Hopper(d,p,i)};
                let row=OwnedRow{loc,stack,drop};if !row.valid(&items){return Err(fail())}out.push(row);
            }
            out.sort_by_key(|r|r.loc);
            let h:Vec<_>=out.iter().filter(|r|matches!(r.loc,Locator::Hopper(..))).collect();
            if !matches!(out.len(),4|5)||out.windows(2).any(|w|w[0].loc==w[1].loc)||h.len()>1
                ||h.first().is_some_and(|r|r.stack.count!=1)||out.iter().map(|r|u32::from(r.stack.count)).sum::<u32>()!=64{return Err(fail())}
            Ok(Self(out))
        }
        pub(crate) fn total(&self)->u32{self.0.iter().map(|r|u32::from(r.stack.count)).sum()}
        pub(crate) fn len(&self)->usize{self.0.len()}
        #[cfg(feature="qa-normal-egg-finalized-app")]
        pub(super) fn owned_rows(&self)->&[OwnedRow]{&self.0}
    }
    pub(crate) struct B3bScope{_clock:ClockScopeGuard}
    impl Drop for B3bScope{fn drop(&mut self){B3B_OCC_SCOPE.with(|v|v.set(false));}}
    pub(crate) fn b3b_scope(instance:u128)->Result<B3bScope,SaveError>{
        if B3B_OCC_SCOPE.with(Cell::get){return Err(fail())}
        let clock=begin_clock_scope(instance)?;B3B_OCC_SCOPE.with(|v|v.set(true));Ok(B3bScope{_clock:clock})
    }
    fn zero(instance:u128,witness:&B3bWitness)->Result<HolderLedger,SaveError>{
        if !b3b_occupation_required()||!scoped(instance){return Err(fail())}
        let l=HolderLedger{body:Ledger{instance,highwater:0,claims:vec![],pending:None},rows:witness.0.clone()};l.valid()?;Ok(l)
    }
    pub(crate) fn b3b_read(raw:&[u8],instance:u128)->Result<(B3bWitness,Vec<u8>),SaveError>{
        if !b3b_occupation_required()||!scoped(instance){return Err(fail())}
        let (g,l)=read_owned(raw)?;if l.body.instance!=instance||g.dimension!=Dimension::Overworld||l.body.highwater!=0||!l.body.claims.is_empty(){return Err(fail())}
        Ok((B3bWitness(l.rows),g.world.farm_archive().to_vec()))
    }
    pub(crate) fn b3b_strip(raw:&[u8],instance:u128)->Result<Vec<u8>,SaveError>{
        b3b_read(raw,instance)?;split(raw).map(|v|v.0)
    }
    pub(crate) fn b3b_refusal_controls(raw:&[u8],instance:u128)->Result<(),SaveError>{
        b3b_read(raw,instance)?;let(base,l)=split(raw)?;
        let clock=strip_native(&base,occupation_profile::VERSION,b"OCCF",13,13+crate::slime_population::MAX_OCCUPIED_ROWS*16)?;
        fn forge(inner:&[u8],l:&HolderLedger)->Vec<u8>{
            let v=save_version_of(inner).unwrap();let p=l.bytes().unwrap();let mut out=inner[..inner.len()-4].to_vec();
            out[4..8].copy_from_slice(&VERSION.to_le_bytes());out.extend(&p);out.extend((p.len()as u32).to_le_bytes());out.extend(v.to_le_bytes());out.extend(FOOT);
            let c=crc32(&out);out.extend(c.to_le_bytes());out
        }
        // Exact same native bytes/ledger with mandatory OCC removed,
        // including valid refabricated outer CRC, must not be legal.
        assert!(raw_wrap(&clock,&l).is_err());assert!(game_from_bytes(&forge(&clock,&l)).is_err());
        // Reverse the two genuine native envelope payloads for a
        // CRC-valid malformed negative; never a production call.
        fn payload(raw:&[u8])->(&[u8],usize){let f=raw.len()-16;let n=u32::from_le_bytes(raw[f..f+4].try_into().unwrap())as usize;(&raw[f-n..f],n)}
        fn envelope(base:&[u8],v:u32,foot:&[u8;4],p:&[u8])->Vec<u8>{
            let inner=save_version_of(base).unwrap();let mut out=base[..base.len()-4].to_vec();
            out[4..8].copy_from_slice(&v.to_le_bytes());out.extend(p);out.extend((p.len()as u32).to_le_bytes());out.extend(inner.to_le_bytes());out.extend(foot);
            let c=crc32(&out);out.extend(c.to_le_bytes());out
        }
        let core=strip_native(&clock,native_clock_profile::VERSION,b"NWCF",21,21)?;
        let reversed=envelope(&envelope(&core,occupation_profile::VERSION,b"OCCF",payload(&base).0),native_clock_profile::VERSION,b"NWCF",payload(&clock).0);
        assert!(raw_wrap(&reversed,&l).is_err());assert!(game_from_bytes(&forge(&reversed,&l)).is_err());
        let mut damaged=base.clone();let f=damaged.len()-16;let n=payload(&base).1;damaged[f-n]=2;
        let end=damaged.len()-4;let c=crc32(&damaged[..end]);damaged[end..].copy_from_slice(&c.to_le_bytes());
        assert!(game_from_bytes(&raw_wrap(&damaged,&l)?).is_err());
        let mut foreign=l.clone();foreign.body.instance=instance+1;assert!(game_from_bytes(&raw_wrap(&base,&foreign)?).is_err());
        if !l.rows.is_empty(){
            let mut drift=l.clone();let r=&mut drift.rows[0];r.stack.count=if r.stack.count==64{63}else{r.stack.count+1};
            assert!(game_from_bytes(&raw_wrap(&base,&drift)?).is_err());
        }
        println!("NORMAL_EGG_B3B_CHAIN_REFUSALS_OK stripped_regenerated=1 reversed=1 invalid_occupation=1 foreign_instance=1 physical_drift_when_nonzero=1");
        Ok(())
    }
    /// The only projection path. Called from actual serializer under the
    /// exact B3B WRITE witness, never by an ordinary/older codec path.
    pub(crate) fn b3b_projected_farm(w:&World,others:&[(&World,&SaveExtras<'_>)])->Result<Option<Vec<u8>>,SaveError>{
        if !b3b_occupation_required(){return Ok(None)}
        let l=WRITE.with(|v|v.borrow().clone()).ok_or_else(fail)?;
        if !scoped(l.body.instance)||l.body.highwater!=0||!l.body.claims.is_empty()||l.body.pending.is_some()
            ||w.dimension!=Dimension::Overworld||others.len()!=2{return Err(fail())}
        let mut seen=std::collections::BTreeSet::new();let mut projected=None;
        for world in std::iter::once(w).chain(others.iter().map(|(w,_)|*w)){
            if !seen.insert(world.dimension.id()){return Err(fail())}
            let raw=world.farm_archive();
            let rows=if raw.is_empty(){vec![]}else if farm_save::normal_header(raw){
                let (rows,anchor,n)=farm_save::decode_normal(raw).map_err(|_|fail())?;
                if n!=raw.len()||world.dimension!=Dimension::Overworld||anchor!=Some(l.body.instance){return Err(fail())}rows
            }else{
                let (rows,n)=farm_save::decode(raw).map_err(|_|fail())?;if n!=raw.len(){return Err(fail())}rows
            };
            if rows.iter().any(|r|matches!(r.extra,Some(FarmExtra::NormalEggCow{..}))){return Err(fail())}
            if world.dimension==Dimension::Overworld{
                let bytes=farm_save::encode_normal(&rows,Some(l.body.instance)).map_err(|_|fail())?;
                if farm_save::legacy_payload(&bytes)!=farm_save::legacy_payload(raw){return Err(fail())}
                projected=Some(bytes);
            }
        }
        projected.map(Some).ok_or_else(fail)
    }
    #[derive(Clone,Debug)]
    pub(crate) struct B3bCommit{pub bytes:Vec<u8>,pub anchor:Vec<u8>,pub prior_farm:Vec<u8>,pub witness:B3bWitness}
    fn regular(p:&Path)->bool{
        let Ok(m)=p.symlink_metadata()else{return false};
        #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return false}}
        m.file_type().is_file()
    }
    fn unchanged(path:&Path,prior:&[u8])->bool{
        regular(path)&&std::fs::read(path).is_ok_and(|b|b==prior)
            &&matches!(path.with_extension("tmp").symlink_metadata(),Err(e) if e.kind()==std::io::ErrorKind::NotFound)
    }
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn b3b_persist_actual(path:&Path,prior:&[u8],instance:u128,witness:&B3bWitness,
        base_seed:u64,w:&World,p:&PlayerSave,e:&SaveExtras<'_>,others:&[(&World,&SaveExtras<'_>)],
        weather:&Weather,progress:&DiscoverySave)->Result<B3bCommit,SaveError>{
        let l=zero(instance,witness)?;
        if !unchanged(path,prior)||base_seed!=197||w.dimension!=Dimension::Overworld
            ||!live_rows(Some(p),w,e,others).is_ok_and(|rows|rows==l.rows){return Err(fail())}
        let previous=save_version_of(prior).ok_or_else(fail)?;
        if previous!=occupation_profile::VERSION&&previous!=VERSION{return Err(fail())}
        if previous!=VERSION{
            let backup=version_backup_path(path,previous);
            if backup.symlink_metadata().is_ok()&&(!regular(&backup)||!std::fs::read(&backup).is_ok_and(|b|b==prior)){return Err(fail())}
        }
        let prior_farm=w.farm_archive().to_vec();
        let _write=expect(&WRITE,&l)?;
        let anchor=b3b_projected_farm(w,others)?.ok_or_else(fail)?;
        let native=game_to_bytes_with_discoveries(base_seed,w,p,e,others,weather,None,progress)?;
        let bytes=wrap(&native,&l)?;
        let (g,decoded)=read_owned(&bytes)?;
        if decoded!=l||g.world.farm_archive()!=anchor.as_slice()||g.world.native_clock!=w.native_clock
            ||g.world.engine_occupation!=w.engine_occupation||w.farm_archive()!=prior_farm.as_slice()||!unchanged(path,prior){return Err(fail())}
        checked_save_write_in_scope(path,&bytes,&[VERSION])?;
        Ok(B3bCommit{bytes,anchor,prior_farm,witness:witness.clone()})
    }
}
#[cfg(all(test,feature="qa-normal-egg-stock-checkpoint"))]
pub(crate) use b3b_stock::{B3bPlace,B3bWitness,B3bScope,B3bCommit,b3b_scope,b3b_read,b3b_strip,b3b_refusal_controls,b3b_projected_farm,b3b_persist_actual};

#[cfg(all(test,feature="qa-normal-egg-cow-traits-carrier"))]
#[path="normal_egg_finalized_profile.rs"] pub(crate) mod finalized;
