//! Prototype for dimension-local composter ownership, not a normal save.
//! Reuses the exact Rack transitions, no new BlockId/ItemId. Explicit
//! native-world binding supports all three dimensions and arbitrary base
//! seeds; the CPS4 technical envelope never alters CPS1/2/3 or DVXL.
//! Unknown chunks freeze and refuse a save instead of losing their rows.
use std::path::Path;
use crate::{composter::State,composter_rack::Rack,dimension::Dimension,math::IVec3,save::SaveGame,world::World};
const MAX_NATIVE:usize=128*1024*1024;
const MAX_ROWS:usize=3*4096;
const ROW_BYTES:usize=15;
const MAX_FILE:usize=MAX_NATIVE+MAX_ROWS*ROW_BYTES+128;
const ROOT:&[u8]=b"TECHCRAFT CPS4 QA WORLD ROOT\n";
const ROOM:&[u8]=b"TECHCRAFT CPS4 QA WORLD ROOM\n";

#[derive(Clone,Debug,PartialEq,Eq)]
pub struct WorldRacks{base_seed:u64,racks:[Rack;3]}
impl WorldRacks{
    pub fn new(base_seed:u64)->Self{Self{base_seed,racks:Dimension::ALL.map(|d|Rack::for_dimension(base_seed,d))}}
    #[cfg(feature="qa-composter-world-clock")]
    pub(crate) fn base_seed(&self)->u64{self.base_seed}
    pub fn rack(&self,w:&World)->Option<&Rack>{let r=&self.racks[w.dimension.id()as usize];r.admitted_world(w).then_some(r)}
    pub(crate) fn rack_mut(&mut self,w:&World)->Option<&mut Rack>{let r=&mut self.racks[w.dimension.id()as usize];r.admitted_world(w).then_some(r)}
    /// Generic native player admission. Only an admitted nonzero server
    /// state pins the existing chunk; refused/client calls do not.
    pub fn player_use(&mut self,w:&mut World,p:IVec3,slot:&mut Option<crate::item::ItemStack>,items:&crate::item::ItemRegistry,client:bool,creative:bool,roll:impl FnOnce()->f64)->crate::composter::PlayerUse{
        let Some(r)=self.rack_mut(w)else{return crate::composter::PlayerUse::Refused;};
        let result=r.use_item(w,p,slot,items,client,creative,roll);
        if !client&&matches!(result,crate::composter::PlayerUse::Success{..})&&r.analog(w,p).is_some_and(|v|v>0){
            assert!(w.retain_composter_cell_qa(p),"admitted composter cell vanished during detached transaction");
        }result
    }
    pub fn hopper_input(&mut self,w:&mut World,p:IVec3,face:IVec3,view:&mut crate::composter::HopperInput,slot:&mut Option<crate::item::ItemStack>,items:&crate::item::ItemRegistry,roll:impl FnOnce()->f64)->crate::composter::Attempt{
        let Some(r)=self.rack_mut(w)else{return crate::composter::Attempt::Refused;};
        let result=r.hopper_in(w,p,face,view,slot,items,roll);
        if matches!(result,crate::composter::Attempt::Accepted{..})&&r.analog(w,p).is_some_and(|v|v>0){assert!(w.retain_composter_cell_qa(p));}result
    }
    /// One admitted fixed game tick for the actual active set. Edited
    /// chunks retained for save but outside the active simulation freeze.
    pub fn tick_active(&mut self,w:&World,stream:&crate::streaming::ChunkStreamer)->Option<crate::composter_rack::Tick>{
        self.rack_mut(w)?.tick_where(w,|c|stream.is_active(c))
    }
}
fn worlds(g:&SaveGame)->Option<[&World;3]>{
    if g.others.len()!=2{return None;}
    let mut rows=[None;3];
    for (dim,w) in std::iter::once((g.dimension,&g.world)).chain(g.others.iter().map(|d|(d.dimension,&d.world))){
        let id=dim.id()as usize;
        if w.dimension!=dim||w.seed!=dim.seed_for(g.base_seed)||rows[id].is_some(){return None;}
        rows[id]=Some(w);
    }
    Some([rows[0]?,rows[1]?,rows[2]?])
}
fn native_game(native:&[u8])->Option<SaveGame>{
    if native.len()>MAX_NATIVE||!native.starts_with(b"DVXL"){return None;}
    let g=crate::save::game_from_bytes(native).ok()?;worlds(&g)?;Some(g)
}
fn protect(b:&mut Vec<u8>){
    b.extend_from_slice(crate::updater::sha256_hex(b).as_bytes());
    b.extend_from_slice(&crate::texpack::crc32(b).to_le_bytes());
}
pub fn seal(native:&[u8],rack:&WorldRacks)->Option<Vec<u8>>{
    let g=native_game(native)?;if g.base_seed!=rack.base_seed{return None;}
    let mut rows=Vec::new();for w in worlds(&g)?{let dim=w.dimension.id();for (p,s) in rack.rack(w)?.scoped_rows(w)?{rows.push((dim,p,s));}}
    if rows.len()>MAX_ROWS{return None;}
    let mut b=b"CPS4".to_vec();b.extend_from_slice(&u32::try_from(native.len()).ok()?.to_le_bytes());b.extend_from_slice(native);
    b.extend_from_slice(&u32::try_from(rows.len()).ok()?.to_le_bytes());
    for (dim,p,s) in rows{b.push(dim);for x in [p.x,p.y,p.z]{b.extend_from_slice(&x.to_le_bytes());}b.push(s.level());b.push(s.pending_ticks());}
    protect(&mut b);(b.len()<=MAX_FILE).then_some(b)
}
fn take<'a>(b:&mut &'a[u8],n:usize)->Option<&'a[u8]>{let(a,r)=b.split_at_checked(n)?;*b=r;Some(a)}
fn u32le(b:&mut &[u8])->Option<u32>{Some(u32::from_le_bytes(take(b,4)?.try_into().ok()?))}
pub fn open_bytes(bytes:&[u8])->Option<(Vec<u8>,SaveGame,WorldRacks)>{
    if bytes.len()>MAX_FILE{return None;}
    let (hashed,crc)=bytes.split_at_checked(bytes.len().checked_sub(4)?)?;
    if crate::texpack::crc32(hashed)!=u32::from_le_bytes(crc.try_into().ok()?){return None;}
    let (mut b,digest)=hashed.split_at_checked(hashed.len().checked_sub(64)?)?;
    if crate::updater::sha256_hex(b).as_bytes()!=digest||take(&mut b,4)?!=b"CPS4"{return None;}
    let n=u32le(&mut b)? as usize;if n>MAX_NATIVE{return None;}let native=take(&mut b,n)?;let g=native_game(native)?;
    let count=u32le(&mut b)? as usize;if count>MAX_ROWS||b.len()!=count.checked_mul(ROW_BYTES)?{return None;}
    let mut rows:[Vec<(IVec3,State)>;3]=std::array::from_fn(|_|Vec::new());
    let mut prev=None;
    for _ in 0..count{
        let dim=*take(&mut b,1)?.first()?;Dimension::from_id(dim)?;
        let p=IVec3::new(u32le(&mut b)?as i32,u32le(&mut b)?as i32,u32le(&mut b)?as i32);
        let bits=take(&mut b,2)?;let s=State::checked(bits[0],bits[1])?;
        let k=(dim,p.x,p.y,p.z);if s.level()==0||prev.is_some_and(|q|k<=q){return None;}prev=Some(k);rows[dim as usize].push((p,s));
    }
    let mut state=WorldRacks::new(g.base_seed);
    for w in worlds(&g)?{let i=w.dimension.id()as usize;state.racks[i]=Rack::restore_scoped(g.base_seed,w,&rows[i])?;}
    Some((native.to_vec(),g,state))
}
fn matches(root:&Path,path:&Path)->bool{
    let Ok(root)=root.canonicalize()else{return false;};let want=root.join("mundos/qa-compoteira-dimensoes/mundo.dvxl");
    let Some(dir)=path.parent()else{return false;};
    if path.file_name()!=want.file_name()||dir.canonicalize().ok().as_deref()!=want.parent(){return false;}
    if path.exists()&&path.canonicalize().ok().as_deref()!=Some(want.as_path()){return false;}
    for (p,m) in [(root.join("qa-compoteira-dimensoes-root.txt"),ROOT),(dir.join("qa-compoteira-dimensoes-world.txt"),ROOM)]{
        let Ok(meta)=p.symlink_metadata()else{return false;};
        if !meta.file_type().is_file()||meta.len()!=m.len()as u64||std::fs::read(p).ok().as_deref()!=Some(m){return false;}
    }true
}
pub fn open(root:&Path,path:&Path)->Result<(Vec<u8>,SaveGame,WorldRacks),String>{
    if !matches(root,path){return Err("unsigned CPS4 world room".into());}
    if std::fs::metadata(path).map_err(|e|e.to_string())?.len()>MAX_FILE as u64{return Err("oversize CPS4".into());}
    open_bytes(&std::fs::read(path).map_err(|e|e.to_string())?).ok_or("invalid CPS4 world room".into())
}
pub fn persist(root:&Path,path:&Path,native:&[u8],rack:&WorldRacks)->Result<(),String>{
    if !matches(root,path){return Err("unsigned CPS4 world room".into());}
    if path.exists(){open(root,path)?;}
    let bytes=seal(native,rack).ok_or("invalid CPS4 or unloaded claim")?;
    open_bytes(&bytes).ok_or("invalid encoded CPS4")?;
    let temp=path.with_extension("cps4-tmp");use std::io::Write;
    let mut file=std::fs::OpenOptions::new().write(true).create_new(true).open(&temp).map_err(|e|e.to_string())?;
    let out=(||{file.write_all(&bytes)?;file.sync_all()?;drop(file);std::fs::rename(&temp,path)})();
    if out.is_err(){let _=std::fs::remove_file(temp);}out.map_err(|e|e.to_string())
}
#[cfg(test)]
mod tests{
    use super::*;use crate::{block::{COMPOSTER,AIR},composter::{PlayerUse,ManualExtract,ExtractRolls},item::{ItemRegistry,ItemStack,ITEM_PUMPKIN_PIE,ITEM_BONE_MEAL},save::{self,SaveExtras}};
    use std::collections::HashMap;
    const BASE:u64=0x93f1_2c4d;const P:IVec3=IVec3::new(5,150,5);const Q:IVec3=IVec3::new(37,150,5);
    fn fill(r:&mut Rack,w:&World,p:IVec3,n:u8,items:&ItemRegistry){let mut s=Some(ItemStack::new(items,ITEM_PUMPKIN_PIE,n));for _ in 0..n{assert!(matches!(r.use_item(w,p,&mut s,items,false,false,||0.),PlayerUse::Success{..}));}assert!(s.is_none());}
    fn native(base:u64,w:&[World;3])->Vec<u8>{
        let extras=SaveExtras{furnaces:&HashMap::new(),chests:&HashMap::new(),button_timers:&HashMap::new(),enchanting:&HashMap::new(),anvils:&HashMap::new(),tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
        save::game_to_bytes_dimensions(base,&w[0],None,&extras,&[(&w[1],&extras),(&w[2],&extras)])
    }
    #[test]fn composter_world_rack_three_dimensions_scope_and_native_archive(){
        let items=ItemRegistry::new();let mut w=Dimension::ALL.map(|d|World::new_dimension(BASE,d));
        for a in &mut w{a.set_block_quiet(P,COMPOSTER);}w[0].set_block_quiet(Q,COMPOSTER);
        let mut r=WorldRacks::new(BASE);fill(r.rack_mut(&w[0]).unwrap(),&w[0],P,1,&items);fill(r.rack_mut(&w[0]).unwrap(),&w[0],Q,7,&items);
        fill(r.rack_mut(&w[1]).unwrap(),&w[1],P,7,&items);fill(r.rack_mut(&w[2]).unwrap(),&w[2],P,7,&items);
        for _ in 0..20{r.rack_mut(&w[2]).unwrap().tick(&w[2]);}
        for _ in 0..3{r.rack_mut(&w[1]).unwrap().tick(&w[1]);}
        assert_eq!(r.rack(&w[0]).unwrap().analog(&w[0],P),Some(1));assert_eq!(r.rack(&w[0]).unwrap().pending_ticks(&w[0],Q),Some(20));
        assert_eq!(r.rack(&w[1]).unwrap().pending_ticks(&w[1],P),Some(17));assert_eq!(r.rack(&w[2]).unwrap().analog(&w[2],P),Some(8));
        let wrong=World::new_dimension(BASE+1,Dimension::Infernal);assert!(r.rack_mut(&wrong).is_none());
        let empty=World::new_dimension(BASE,Dimension::Infernal);let before=r.clone();let t=r.rack_mut(&empty).unwrap().tick(&empty).unwrap();assert_eq!(t.blocked,1);assert_eq!(r,before);assert_eq!(empty.chunks().count(),0);
        let n=native(BASE,&w);let b=seal(&n,&r).unwrap();let (nn,mut g,mut rr)=open_bytes(&b).unwrap();assert_eq!(nn,n);assert_eq!(rr,r);
        assert!(seal(&n,&WorldRacks::new(BASE+1)).is_none());assert!(save::game_from_bytes(&b).is_err());assert!(crate::composter_rack::decode(&b).is_none());
        let one=World::new(crate::composter_rack::SEED);let native_legacy=save::world_to_bytes(&one);let legacy=Rack::default();
        assert!(crate::composter_rack::encode(&native_legacy,&legacy).is_some());assert!(crate::composter_rack::encode(&native_legacy,&Rack::for_dimension(crate::composter_rack::SEED,Dimension::Overworld)).is_none());
        // Save cannot silently omit a dormant row whose native chunk is
        // absent. This is a deliberate blocker for general streaming.
        let partial=[World::new_dimension(BASE,Dimension::Overworld),World::new_dimension(BASE,Dimension::Infernal),World::new_dimension(BASE,Dimension::Final)];
        assert!(seal(&native(BASE,&partial),&r).is_none());
        let end=&mut g.others.iter_mut().find(|d|d.dimension==Dimension::Final).unwrap().world;
        let mut drops=Vec::new();let rolls=||ExtractRolls{offset:[0.5;3],motion:[0.5;2]};
        assert!(matches!(rr.rack_mut(end).unwrap().extract(end,P,&items,&mut drops,false,rolls),ManualExtract::Success{spawned:true,..}));
        assert_eq!(drops.len(),1);assert_eq!(drops[0].stack.item,ITEM_BONE_MEAL);assert_eq!(rr.rack(end).unwrap().analog(end,P),Some(0));
        assert!(matches!(rr.rack_mut(end).unwrap().extract(end,P,&items,&mut drops,false,||panic!("duplicate RNG")),ManualExtract::Pass));assert_eq!(drops.len(),1);
        let nether=&mut g.others.iter_mut().find(|d|d.dimension==Dimension::Infernal).unwrap().world;
        for _ in 0..17{rr.rack_mut(nether).unwrap().tick(nether);}assert_eq!(rr.rack(nether).unwrap().analog(nether,P),Some(8));
        assert_eq!(rr.rack(&g.world).unwrap().pending_ticks(&g.world,Q),Some(20));
        // Explicit same-ID replacement and stale block drop cannot carry state.
        assert!(rr.rack_mut(&g.world).unwrap().removed(&g.world,P));g.world.set_block_quiet(P,COMPOSTER);assert_eq!(rr.rack(&g.world).unwrap().analog(&g.world,P),Some(0));
        g.world.set_block_quiet(Q,AIR);let t=rr.rack_mut(&g.world).unwrap().tick(&g.world).unwrap();assert_eq!(t.stale,vec![Q]);
        let body=&b[..b.len()-68];let off=8+n.len()+4;
        let mut bad=Vec::new();let mut z=body.to_vec();z[off]=3;bad.push(z);let mut z=body.to_vec();z[off+13]=9;bad.push(z);let mut z=body.to_vec();z[off+14]=20;bad.push(z);let mut z=body.to_vec();z[off+1..off+5].copy_from_slice(&99999i32.to_le_bytes());bad.push(z);let mut z=body.to_vec();let first=z[off..off+ROW_BYTES].to_vec();z[off+ROW_BYTES..off+2*ROW_BYTES].copy_from_slice(&first);bad.push(z);
        for mut z in bad{protect(&mut z);assert!(open_bytes(&z).is_none());}
        let root=std::env::temp_dir().join(format!("tc-cps4-world-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let dir=root.join("mundos/qa-compoteira-dimensoes");std::fs::create_dir_all(&dir).unwrap();let path=dir.join("mundo.dvxl");
        assert!(persist(&root,&path,&n,&r).is_err());std::fs::write(root.join("qa-compoteira-dimensoes-root.txt"),ROOT).unwrap();std::fs::write(dir.join("qa-compoteira-dimensoes-world.txt"),ROOM).unwrap();
        persist(&root,&path,&n,&r).unwrap();assert_eq!(std::fs::read(&path).unwrap(),b);assert!(open(&root,&path).is_ok());
        assert!(persist(&root,&path,&native(BASE,&partial),&r).is_err());assert_eq!(std::fs::read(&path).unwrap(),b);
        std::fs::remove_dir_all(root).unwrap();
        println!("COMPOSTER_WORLD_RACK_CPS4_OK dimensions=3 same_position_independent=1 chunks=2 inactive_frozen=1 unknown_frozen=1 wrong_seed_refused=1 arbitrary_seed=1 native_exact=1 unload_save_refused=1 output_unique=1 stale_cleared=1 replace_cleared=1 invalid5=1 legacy_refused=2 signed_write=1 previous_unchanged=1");
    }

    #[test]fn composter_world_rack_real_stream_active_retention(){
        use crate::{chunk::{Chunk,ChunkPos},streaming::{ChunkStreamer,StreamConfig},item::ITEM_STONE,composter::{HopperInput,Attempt}};
        let items=ItemRegistry::new();let cp=ChunkPos::new(0,0);let cp2=ChunkPos::new(2,0);
        let mut w=[World::new_dimension(BASE,Dimension::Overworld),World::new_dimension(BASE,Dimension::Infernal),World::new_dimension(BASE,Dimension::Final)];
        for (c,p) in [(cp,P),(cp2,Q)]{let mut ch=Chunk::new(c);ch.set(p.x.rem_euclid(16),p.y,p.z.rem_euclid(16),COMPOSTER);assert!(!ch.edited);w[0].insert_chunk(ch);}
        let original=w[0].chunk(cp).unwrap().blocks().to_vec();let original2=w[0].chunk(cp2).unwrap().blocks().to_vec();
        let mut r=WorldRacks::new(BASE);
        let mut stone=Some(ItemStack::new(&items,ITEM_STONE,1));let before=stone;
        assert_eq!(r.player_use(&mut w[0],Q,&mut stone,&items,false,false,||panic!("invalid draw")),PlayerUse::PassToDefault);assert_eq!(stone,before);assert!(!w[0].chunk(cp2).unwrap().edited);
        let mut client=Some(ItemStack::new(&items,ITEM_PUMPKIN_PIE,1));let before=client;
        assert!(matches!(r.player_use(&mut w[0],Q,&mut client,&items,true,false,||panic!("client draw")),PlayerUse::Success{..}));assert_eq!(client,before);assert_eq!(r.rack(&w[0]).unwrap().analog(&w[0],Q),Some(0));assert!(!w[0].chunk(cp2).unwrap().edited);
        let mut pie=Some(ItemStack::new(&items,ITEM_PUMPKIN_PIE,7));for _ in 0..7{assert!(matches!(r.player_use(&mut w[0],P,&mut pie,&items,false,false,||0.),PlayerUse::Success{..}));}assert!(pie.is_none());
        assert!(w[0].chunk(cp).unwrap().edited);assert_eq!(w[0].chunk(cp).unwrap().blocks(),original.as_slice());
        let mut h=HopperInput::default();let mut pie=Some(ItemStack::new(&items,ITEM_PUMPKIN_PIE,1));
        assert_eq!(r.hopper_input(&mut w[0],Q,IVec3::new(0,1,0),&mut h,&mut pie,&items,||panic!("first hopper draw")),Attempt::Accepted{raised:true});
        assert!(pie.is_none()&&w[0].chunk(cp2).unwrap().edited);assert_eq!(w[0].chunk(cp2).unwrap().blocks(),original2.as_slice());
        let mut stream=ChunkStreamer::new(StreamConfig{radius:0,unload_margin:0,load_budget:1});
        let plan=stream.plan(&mut w[0],cp,1);assert_eq!(plan.loaded,[cp]);assert!(stream.is_active(cp));
        for _ in 0..3{r.tick_active(&w[0],&stream).unwrap();}
        assert_eq!(r.rack(&w[0]).unwrap().pending_ticks(&w[0],P),Some(17));
        let away=stream.plan(&mut w[0],ChunkPos::new(10,10),1);assert!(away.unloaded.contains(&cp));assert!(!stream.is_active(cp)&&w[0].is_resident(P));
        for _ in 0..40{assert_eq!(r.tick_active(&w[0],&stream).unwrap().blocked,1);}
        assert_eq!(r.rack(&w[0]).unwrap().pending_ticks(&w[0],P),Some(17));
        let native=native(BASE,&w);let sealed=seal(&native,&r).expect("edited inactive native chunks remain saveable");let (_,mut reopened,mut rr)=open_bytes(&sealed).unwrap();
        assert_eq!(rr.rack(&reopened.world).unwrap().pending_ticks(&reopened.world,P),Some(17));assert_eq!(rr.rack(&reopened.world).unwrap().analog(&reopened.world,Q),Some(1));
        let plan=stream.plan(&mut reopened.world,cp,1);assert_eq!(plan.loaded,[cp]);assert!(stream.is_active(cp));assert!(!plan.load_requests.contains(&cp));
        for _ in 0..17{rr.tick_active(&reopened.world,&stream).unwrap();}
        assert_eq!(rr.rack(&reopened.world).unwrap().analog(&reopened.world,P),Some(8));assert_eq!(rr.rack(&reopened.world).unwrap().analog(&reopened.world,Q),Some(1));
        println!("COMPOSTER_WORLD_STREAM_OK generated_pin=2 geometry_exact=2 refused_no_pin=1 client_no_pin=1 active3=1 dormant40=1 retained_native_save=1 reactivated17=1 no_generation=1 independent_cell=1");
    }
}
