//! Isolated multi-position native composter state carrier. No normal save,
//! block registry, App clock or machine scheduler changes.
use std::{collections::{BTreeMap,BTreeSet},path::Path};
use crate::{block::COMPOSTER,composter::{State,PlayerUse,ManualExtract,ExtractRolls,Attempt,HopperInput,HopperOutput},dimension::Dimension,drops::DroppedItem,item::{ItemRegistry,ItemStack},math::IVec3,world::World};
type Key=(i32,i32,i32);
const LIMIT:usize=4096;
const MAX_NATIVE:usize=128*1024*1024;
pub const SEED:u64=180424;
const ROOT:&[u8]=b"TECHCRAFT CPS1 QA ROOT\n";
const ROOM:&[u8]=b"TECHCRAFT CPS1 QA ROOM\n";
fn key(p:IVec3)->Key{(p.x,p.y,p.z)}
fn pos((x,y,z):Key)->IVec3{IVec3::new(x,y,z)}
fn scope(w:&World)->bool{w.seed==SEED&&w.dimension==Dimension::Overworld}
fn resident(w:&World,p:IVec3)->bool{scope(w)&&w.is_resident(p)&&w.get_block(p)==COMPOSTER}
#[derive(Clone,Debug,Default,PartialEq,Eq)]
pub struct Rack{rows:BTreeMap<Key,State>,pending:BTreeSet<Key>,
    #[cfg(feature="qa-composter-world-rack")]
    binding:Option<(u64,Dimension)>,
}
#[derive(Debug,Default,PartialEq,Eq)]
pub struct Tick{pub ready:Vec<IVec3>,pub stale:Vec<IVec3>,pub blocked:usize}
impl Rack{
    /// Opt-in native domain; the legacy rack retains its original fixed
    /// QA seed and Overworld only.
    #[cfg(feature="qa-composter-world-rack")]
    pub(crate) fn for_dimension(base_seed:u64,dimension:Dimension)->Self{
        Self{binding:Some((dimension.seed_for(base_seed),dimension)),..Self::default()}
    }
    pub(crate) fn admitted_world(&self,w:&World)->bool{
        #[cfg(feature="qa-composter-world-rack")]
        if let Some((seed,dimension))=self.binding{return w.seed==seed&&w.dimension==dimension;}
        scope(w)
    }
    fn has_cell(&self,w:&World,p:IVec3)->bool{self.admitted_world(w)&&w.is_resident(p)&&w.get_block(p)==COMPOSTER}
    #[cfg(feature="qa-composter-world-rack")]
    pub(crate) fn scoped_rows(&self,w:&World)->Option<Vec<(IVec3,State)>>{
        (self.binding.is_some()&&self.valid(w)).then(||self.rows.iter().map(|(&k,&s)|(pos(k),s)).collect())
    }
    #[cfg(feature="qa-composter-world-rack")]
    pub(crate) fn restore_scoped(base_seed:u64,w:&World,rows:&[(IVec3,State)])->Option<Self>{
        let mut out=Self::for_dimension(base_seed,w.dimension);
        if !out.admitted_world(w)||rows.len()>LIMIT{return None;}
        let mut previous=None;
        for &(p,s) in rows{let k=key(p);if previous.is_some_and(|x|k<=x)||s.level()==0||!out.has_cell(w,p){return None;}out.put(k,s);previous=Some(k);}
        out.valid(w).then_some(out)
    }
    fn put(&mut self,k:Key,s:State){
        if s.level()==0{self.rows.remove(&k);}else{self.rows.insert(k,s);}
        if s.level()==7{self.pending.insert(k);}else{self.pending.remove(&k);}
    }
    fn state(&self,w:&World,p:IVec3)->Option<State>{
        if !self.has_cell(w,p){return None;}
        Some(self.rows.get(&key(p)).copied().unwrap_or_default())
    }
    pub fn analog(&self,w:&World,p:IVec3)->Option<u8>{self.state(w,p).map(State::comparator_signal)}
    pub fn pending_ticks(&self,w:&World,p:IVec3)->Option<u8>{self.state(w,p).map(State::pending_ticks)}
    fn begin(&self,w:&World,p:IVec3)->Option<State>{
        let s=self.state(w,p)?;
        if s.level()==0&&self.rows.len()>=LIMIT{return None;}
        Some(s)
    }
    pub fn use_item(&mut self,w:&World,p:IVec3,slot:&mut Option<ItemStack>,reg:&ItemRegistry,client:bool,creative:bool,roll:impl FnOnce()->f64)->PlayerUse{
        let Some(mut s)=self.begin(w,p)else{return PlayerUse::Refused;};
        let r=s.player_use_item(w,p,slot,reg,client,creative,roll);
        if !client{self.put(key(p),s);}r
    }
    pub fn extract(&mut self,w:&World,p:IVec3,reg:&ItemRegistry,drops:&mut Vec<DroppedItem>,client:bool,roll:impl FnOnce()->ExtractRolls)->ManualExtract{
        let Some(mut s)=self.state(w,p)else{return ManualExtract::Refused;};
        let r=s.player_use_empty(w,p,reg,drops,client,roll);
        // Client visual result is not authority for this native rack.
        if !client{self.put(key(p),s);}r
    }
    pub fn hopper_in(&mut self,w:&World,p:IVec3,face:IVec3,view:&mut HopperInput,src:&mut Option<ItemStack>,reg:&ItemRegistry,roll:impl FnOnce()->f64)->Attempt{
        let Some(mut s)=self.begin(w,p)else{return Attempt::Refused;};
        let r=view.transfer(&mut s,w,p,face,src,reg,roll);self.put(key(p),s);r
    }
    pub fn hopper_out(&mut self,w:&World,p:IVec3,face:IVec3,view:&mut HopperOutput,dst:&mut Option<ItemStack>,reg:&ItemRegistry)->bool{
        let Some(mut s)=self.state(w,p)else{return false;};
        let r=view.transfer(&mut s,w,p,face,dst,reg);self.put(key(p),s);r
    }
    /// Called by a future admitted mutation hook BEFORE replacement, not by
    /// a search across all blocks. Explicitly invalidates even a same-ID
    /// replace/re-place event, so a new composter cannot inherit old contents.
    pub fn removed(&mut self,w:&World,p:IVec3)->bool{
        if !self.has_cell(w,p){return false;}
        let k=key(p);self.pending.remove(&k);self.rows.remove(&k).is_some()
    }
    /// Exactly one caller-supplied active game tick. Unknown/unloaded
    /// locations are frozen, never generated nor assumed to catch up.
    pub fn tick(&mut self,w:&World)->Option<Tick>{self.tick_where(w,|_|true)}
    // Caller can distinguish edited-but-inactive chunks from resident
    // simulation chunks. Legacy CPS1/2/3 retain their prior all-resident
    // signed-room cadence via the fixed true predicate.
    pub(crate) fn tick_where(&mut self,w:&World,active:impl Fn(crate::chunk::ChunkPos)->bool)->Option<Tick>{
        if !self.admitted_world(w){return None;}
        let mut out=Tick::default();
        let pending:Vec<_>=self.pending.iter().copied().collect();
        for k in pending{
            let p=pos(k);
            if !w.is_resident(p)||!active(crate::chunk::ChunkPos::from_world(p.x,p.z)){out.blocked+=1;continue;}
            if !self.has_cell(w,p){self.put(k,State::default());out.stale.push(p);continue;}
            let mut s=self.rows[&k];
            if s.tick(){out.ready.push(p);}
            self.put(k,s);
        }
        Some(out)
    }
    #[cfg(any(all(test,feature="qa-composter-mesh"),feature="qa-composter-runtime"))]
    pub(crate) fn mesh_cells(&self,w:&World,c:crate::chunk::ChunkPos)->Vec<([i32;3],u8)>{
        let (x,z)=c.origin();
        let lo=(x,i32::MIN,i32::MIN);let hi=(x+crate::chunk::CHUNK_SIZE,i32::MIN,i32::MIN);
        self.rows.range(lo..hi).filter_map(|(&k,s)|{
            let p=pos(k);
            (p.z>=z&&p.z<z+crate::chunk::CHUNK_SIZE&&self.has_cell(w,p)).then_some(([p.x-x,p.y,p.z-z],s.level()))
        }).collect()
    }
    #[cfg(feature="qa-composter-lifecycle")]
    pub(crate) fn may_place_empty(&self,w:&World,p:IVec3)->bool{self.admitted_world(w)&&w.is_resident(p)&&w.get_block(p)==crate::block::AIR&&!self.rows.contains_key(&key(p))}
    fn valid(&self,w:&World)->bool{
        self.admitted_world(w)&&self.rows.len()<=LIMIT&&self.rows.iter().all(|(&k,s)|s.level()!=0&&self.has_cell(w,pos(k)))
            &&self.pending.iter().copied().eq(self.rows.iter().filter_map(|(&k,s)|(s.level()==7).then_some(k)))
    }
}
// Private envelope around unchanged canonical native bytes, not a new DVXL
// version. No call in ordinary save/open. Restrict to exact signed room and
// native seed/dimension. The hash binds both native bytes and claims; CRC
// catches incidental corruption. Neither is a secret authentication key.
fn admitted(native:&[u8])->Option<crate::save::SaveGame>{
    if native.len()>MAX_NATIVE||!native.starts_with(b"DVXL"){return None;}
    let g=crate::save::game_from_bytes(native).ok()?;
    (g.base_seed==SEED&&g.dimension==Dimension::Overworld&&scope(&g.world)&&g.others.iter().all(|d|d.world.dimension!=Dimension::Overworld&&d.world.chunks().next().is_none()&&d.world.drop_records().is_empty())).then_some(g)
}
pub(crate) fn encode(native:&[u8],rack:&Rack)->Option<Vec<u8>>{
    #[cfg(feature="qa-composter-world-rack")]
    if rack.binding.is_some(){return None;}
    let game=admitted(native)?;
    if !rack.valid(&game.world){return None;}
    let mut b=b"CPS1".to_vec();
    b.extend_from_slice(&(native.len() as u32).to_le_bytes());b.extend_from_slice(native);
    b.extend_from_slice(&(rack.rows.len() as u32).to_le_bytes());
    for (&(x,y,z),s) in &rack.rows{
        for n in [x,y,z]{b.extend_from_slice(&n.to_le_bytes());}
        b.push(s.level());b.push(s.pending_ticks());
    }
    b.extend_from_slice(crate::updater::sha256_hex(&b).as_bytes());
    b.extend_from_slice(&crate::texpack::crc32(&b).to_le_bytes());Some(b)
}
fn take<'a>(b:&mut &'a[u8],n:usize)->Option<&'a[u8]>{let(a,r)=b.split_at_checked(n)?;*b=r;Some(a)}
fn u32le(b:&mut &[u8])->Option<u32>{Some(u32::from_le_bytes(take(b,4)?.try_into().ok()?))}
pub(crate) fn decode(bytes:&[u8])->Option<(Vec<u8>,crate::save::SaveGame,Rack)>{
    let (hashed,crc)=bytes.split_at_checked(bytes.len().checked_sub(4)?)?;
    if crate::texpack::crc32(hashed)!=u32::from_le_bytes(crc.try_into().ok()?){return None;}
    let (mut b,digest)=hashed.split_at_checked(hashed.len().checked_sub(64)?)?;
    if crate::updater::sha256_hex(b).as_bytes()!=digest{return None;}
    if take(&mut b,4)?!=b"CPS1"{return None;}
    let n=u32le(&mut b)? as usize;if n>MAX_NATIVE{return None;}
    let native=take(&mut b,n)?;
    let game=admitted(native)?;
    let count=u32le(&mut b)? as usize;
    if count>LIMIT||b.len()!=count*14{return None;}
    let mut rack=Rack::default();let mut prev=None;
    for _ in 0..count{
        let k=(u32le(&mut b)? as i32,u32le(&mut b)? as i32,u32le(&mut b)? as i32);
        let n=take(&mut b,2)?;let s=State::checked(n[0],n[1])?;
        if s.level()==0||prev.is_some_and(|p|k<=p)||!resident(&game.world,pos(k)){return None;}
        rack.put(k,s);prev=Some(k);
    }
    if !b.is_empty()||!rack.valid(&game.world){return None;}
    Some((native.to_vec(),game,rack))
}
pub(crate) fn matches(root:&Path,path:&Path)->bool{
    let Ok(root)=root.canonicalize()else{return false;};
    let want=root.join("mundos/qa-compoteira/mundo.dvxl");
    let Some(dir)=path.parent()else{return false;};
    if path.file_name()!=want.file_name()||dir.canonicalize().ok().as_deref()!=want.parent(){return false;}
    if path.exists()&&path.canonicalize().ok().as_deref()!=Some(want.as_path()){return false;}
    for (p,marker) in [(root.join("qa-compoteira-root.txt"),ROOT),(dir.join("qa-compoteira-world.txt"),ROOM)]{
        let Ok(m)=std::fs::symlink_metadata(&p)else{return false;};
        if !m.file_type().is_file()||m.len()!=marker.len() as u64||std::fs::read(p).ok().as_deref()!=Some(marker){return false;}
    }
    true
}
pub fn open(root:&Path,path:&Path)->Result<(Vec<u8>,crate::save::SaveGame,Rack),String>{
    if !matches(root,path){return Err("unsigned CPS1 room".into());}
    let m=std::fs::metadata(path).map_err(|e|e.to_string())?;
    if m.len() as usize>MAX_NATIVE+LIMIT*14+80{return Err("oversize CPS1 room".into());}
    decode(&std::fs::read(path).map_err(|e|e.to_string())?).ok_or_else(||"invalid CPS1 room".into())
}
pub fn persist(root:&Path,path:&Path,native:&[u8],rack:&Rack)->Result<(),String>{
    if !matches(root,path){return Err("unsigned CPS1 room".into());}
    if path.exists(){open(root,path)?;}
    let bytes=encode(native,rack).ok_or("invalid CPS1 snapshot")?;
    decode(&bytes).ok_or("invalid CPS1 encoded snapshot")?;
    let temp=path.with_extension("cps-tmp");
    use std::io::Write;
    let mut file=std::fs::OpenOptions::new().write(true).create_new(true).open(&temp).map_err(|e|e.to_string())?;
    let result=(||{file.write_all(&bytes)?;file.sync_all()?;drop(file);std::fs::rename(&temp,path)})();
    if result.is_err(){let _=std::fs::remove_file(&temp);}
    result.map_err(|e|e.to_string())
}

#[cfg(test)]mod tests{
    use super::*;
    use crate::{block::STONE,chunk::ChunkPos,item::{ITEM_SEEDS,ITEM_BONE_MEAL,ITEM_STONE},save::{self,PlayerSave},survival::SurvivalState,math::Vec3};
    const A:IVec3=IVec3::new(1,150,1);const B:IVec3=IVec3::new(17,150,1);const C:IVec3=IVec3::new(2,150,1);
    fn fixture()->World{let mut w=World::new(SEED);for p in [A,B,C]{w.set_block_quiet(p,COMPOSTER);}w}
    fn fill(r:&mut Rack,w:&World,p:IVec3,slot:&mut Option<ItemStack>,reg:&ItemRegistry){for _ in 0..7{assert!(matches!(r.use_item(w,p,slot,reg,false,false,||0.),PlayerUse::Success{debit:true,raised:Some(true),..}));}}
    #[test]fn composter_rack_native_tick_independence_and_remove(){
        let mut w=fixture();let reg=ItemRegistry::new();let mut slot=Some(ItemStack::new(&reg,ITEM_SEEDS,32));let mut r=Rack::default();
        fill(&mut r,&w,A,&mut slot,&reg);for _ in 0..5{assert!(r.tick(&w).unwrap().ready.is_empty());}
        fill(&mut r,&w,B,&mut slot,&reg);
        assert_eq!((r.pending_ticks(&w,A),r.pending_ticks(&w,B)),(Some(15),Some(20)));
        assert_eq!(r.use_item(&w,C,&mut slot,&reg,true,false,||panic!()),PlayerUse::Success{debit:false,raised:None,item_used_stat:false,level_event_1500:None});
        let mut view=HopperInput::default();assert_eq!(r.hopper_in(&w,C,IVec3::new(0,1,0),&mut view,&mut slot,&reg,||panic!()),Attempt::Accepted{raised:true});
        assert_eq!(r.analog(&w,C),Some(1));assert_eq!(slot.unwrap().count,17);
        let n=w.chunks().count();let removed=w.remove_chunk(ChunkPos::from_world(B.x,B.z)).unwrap();
        for _ in 0..14{let t=r.tick(&w).unwrap();assert_eq!(t.blocked,1);assert!(t.ready.is_empty());}
        assert_eq!(r.tick(&w).unwrap(),Tick{ready:vec![A],stale:vec![],blocked:1});
        assert_eq!(w.chunks().count(),n-1);assert_eq!(r.analog(&w,B),None);
        assert!(encode(&save::world_to_bytes(&w),&r).is_none()); // incomplete native snapshot
        w.insert_chunk(removed);assert_eq!(r.pending_ticks(&w,B),Some(20));
        let mut out=None;let mut view=HopperOutput::default();
        assert!(r.hopper_out(&w,A,IVec3::new(0,-1,0),&mut view,&mut out,&reg));assert_eq!(out.unwrap().item,ITEM_BONE_MEAL);
        assert!(!r.hopper_out(&w,A,IVec3::new(0,-1,0),&mut view,&mut out,&reg));
        assert!(r.removed(&w,C));w.set_block_quiet(C,STONE);w.set_block_quiet(C,COMPOSTER);assert_eq!(r.analog(&w,C),Some(0));
        w.set_block_quiet(B,STONE);assert_eq!(r.tick(&w).unwrap().stale,vec![B]);w.set_block_quiet(B,COMPOSTER);
        assert_eq!(r.analog(&w,B),Some(0));assert!(r.rows.is_empty());assert!(r.pending.is_empty());
        assert!(r.tick(&World::new(SEED+1)).is_none());
        println!("COMPOSTER_RACK_TICK_OK positions=3 independent=1 active_frozen=20 missing_generated=0 ready_once=1 stale_pending_removed=1 replace_reset=1 hopper_bone_meal=1");
    }
    fn signed()->(std::path::PathBuf,std::path::PathBuf){
        let root=std::env::temp_dir().join(format!("techcraft-cps1-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let dir=root.join("mundos/qa-compoteira");std::fs::create_dir_all(&dir).unwrap();std::fs::write(root.join("qa-compoteira-root.txt"),ROOT).unwrap();std::fs::write(dir.join("qa-compoteira-world.txt"),ROOM).unwrap();
        (root,dir.join("mundo.dvxl"))
    }
    fn rehash(mut body:Vec<u8>)->Vec<u8>{body.extend_from_slice(crate::updater::sha256_hex(&body).as_bytes());body.extend_from_slice(&crate::texpack::crc32(&body).to_le_bytes());body}
    #[test]fn composter_rack_cps1_native_inventory_and_drop_reopens(){
        let mut w=fixture();let reg=ItemRegistry::new();let mut slot=Some(ItemStack::new(&reg,ITEM_SEEDS,32));let mut r=Rack::default();
        fill(&mut r,&w,A,&mut slot,&reg);for _ in 0..20{r.tick(&w).unwrap();}
        fill(&mut r,&w,B,&mut slot,&reg);for _ in 0..7{r.tick(&w).unwrap();}
        let mut drops=Vec::new();let rolls=||ExtractRolls{offset:[0.5;3],motion:[0.5;2]};
        assert!(matches!(r.extract(&w,A,&reg,&mut drops,false,rolls),ManualExtract::Success{spawned:true,..}));
        assert!(matches!(r.extract(&w,A,&reg,&mut drops,false,rolls),ManualExtract::Pass));
        w.set_drop_records(&drops,&reg).unwrap();
        let mut sv=SurvivalState::new();sv.inventory.slots[0]=slot;sv.inventory.slots[1]=Some(ItemStack::new(&reg,ITEM_STONE,2));
        let p=Vec3::new(1.5,151.,1.5);let player=PlayerSave::new(p,0.,0.,p,sv);
        let native=save::game_to_bytes(&w,Some(&player),&Default::default());
        let game=save::game_from_bytes(&native).unwrap();assert_eq!(game.world.drop_records().len(),1);
        let (root,path)=signed();persist(&root,&path,&native,&r).unwrap();let original=std::fs::read(&path).unwrap();
        assert!(save::game_from_bytes(&original).is_err());
        let (a,g,mut loaded)=open(&root,&path).unwrap();assert_eq!(a,native);assert_eq!(r,loaded);
        assert_eq!(loaded.pending_ticks(&g.world,B),Some(13));assert_eq!(g.player.as_ref().unwrap().survival.inventory.slots[0],slot);
        assert_eq!(g.world.drop_records()[0].stack.item,ITEM_BONE_MEAL);
        for _ in 0..12{assert!(loaded.tick(&g.world).unwrap().ready.is_empty());}
        assert_eq!(loaded.tick(&g.world).unwrap().ready,vec![B]);assert_eq!(loaded.analog(&g.world,A),Some(0));
        persist(&root,&path,&native,&loaded).unwrap();let (a,g2,rr)=open(&root,&path).unwrap();assert_eq!(a,native);assert_eq!(rr,loaded);
        assert_eq!(rr.analog(&g2.world,B),Some(8));assert_eq!(g2.world.drop_records().len(),1);
        // Corrupt yet correctly rehashed rows, ordering, count, zero-state,
        // unknown block, premature readiness, and native payload linkage.
        let body=original[..original.len()-68].to_vec();let row=8+native.len()+4;
        let mut bad=Vec::new();
        for (off,val) in [(row+12,0),(row+12,9),(row+13,0),(row+13,21),(row,99)]{let mut b=body.clone();b[off]=val;bad.push(rehash(b));}
        let mut duplicate=body.clone();duplicate[8+native.len()..row].copy_from_slice(&2u32.to_le_bytes());duplicate.extend_from_slice(&body[row..]);bad.push(rehash(duplicate));
        let mut stale=original.clone();stale[12]^=1;let n=stale.len();let crc=crate::texpack::crc32(&stale[..n-4]);stale[n-4..].copy_from_slice(&crc.to_le_bytes());bad.push(stale);
        let mut changed=body.clone();changed[8]^=1;bad.push(rehash(changed));
        for b in &bad{assert!(decode(b).is_none());}
        let current=std::fs::read(&path).unwrap();let marker=root.join("qa-compoteira-root.txt");std::fs::write(&marker,b"bad").unwrap();
        assert!(open(&root,&path).is_err());assert!(persist(&root,&path,&native,&r).is_err());assert_eq!(std::fs::read(&path).unwrap(),current);
        std::fs::write(marker,ROOT).unwrap();std::fs::write(path.with_extension("cps-tmp"),b"foreign").unwrap();
        assert!(persist(&root,&path,&native,&r).is_err());assert_eq!(std::fs::read(&path).unwrap(),current);
        assert_eq!(std::fs::read(path.with_extension("cps-tmp")).unwrap(),b"foreign");
        std::fs::remove_dir_all(root).unwrap();
        println!("COMPOSTER_CPS1_NATIVE_OK reopens=2 inventory_exact=1 drops=1 native_exact=1 pending13_to_ready=1 corrupt_refused={} marker_refused=1 temp_refused=1 legacy_refused=1 no_app=1",bad.len());
    }
}
