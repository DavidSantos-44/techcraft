//! Java 1.21.1 slime/magma cube constants audited from client metadata,
//! class descriptors/bytecode and entity loot data (no bundled assets).
//! Natural spawning is deliberately disabled until the Java light/moon,
//! slime-chunk, height and population scheduler can be matched.
use crate::math::Vec3;
use crate::mobs::MobKind;
pub const SMALL_WIDTH:f32=0.52;
pub const BASE_JUMP: f32=8.4;
pub const SIZES:[u8;3]=[1,2,4];
pub fn valid_size(n:u8)->bool{SIZES.contains(&n)}
pub fn max_health(n:u8)->f32{f32::from(n)*f32::from(n)}
pub fn move_attribute(n:u8)->f32{0.2+0.1*f32::from(n)}
pub fn damage(kind:MobKind,n:u8)->f32{
    match kind{MobKind::Slime if n>1=>n as f32,MobKind::MagmaCube=>n as f32+2.,_=>0.}
}
pub fn armor(kind:MobKind,n:u8)->f32{if kind==MobKind::MagmaCube{3.*n as f32}else{0.}}
pub fn jump_delay(kind:MobKind,roll:u32,aggressive:bool)->u16{
    let mut ticks=10+(roll%20)as u16;
    if kind==MobKind::MagmaCube{ticks*=4;}
    if aggressive{ticks/=3;}
    ticks
}
pub fn jump_velocity(kind:MobKind,n:u8)->f32{
    BASE_JUMP+if kind==MobKind::MagmaCube{2.*n as f32}else{0.}
}
pub fn split_count(n:u8,roll:u32)->u8{if n>1{2+(roll%3)as u8}else{0}}
pub fn child_position(parent:Vec3,n:u8,i:u8)->Vec3{
    let half=SMALL_WIDTH*n as f32*0.5;
    parent+Vec3::new((f32::from(i%2)-0.5)*half,0.5,(f32::from(i/2)-0.5)*half)
}
/// Java 1.21.1 non-frog, without Looting, only standard sizes.
pub fn fallback_loot(kind:MobKind,size:u8,roll:u32)->u8{
    match kind{MobKind::Slime if size==1=>(roll%3)as u8,MobKind::MagmaCube if size>=2=>u8::from(roll%4==3),_=>0}
}
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct State{pub size:u8,pub grounded:bool,pub jump_left:u16,pub clock:f32,pub squash:f32}
impl Default for State{fn default()->Self{Self{size:1,grounded:false,jump_left:0,clock:0.,squash:0.}}}
impl State{
    /// Cadence advances on ground only, not on every render frame.
    /// A landing can immediately trigger the next jump if delay expired.
    pub fn advance(&mut self,dt:f32,kind:MobKind,aggressive:bool,mut rng:impl FnMut()->u32)->bool{
        self.clock+=dt.min(0.05);
        if self.clock+1e-6<0.05{return false;}
        self.clock=(self.clock-0.05).max(0.);
        self.squash*=0.6;
        if !self.grounded{return false;}
        if self.jump_left>0{self.jump_left-=1;}
        if self.jump_left==0{
            self.jump_left=jump_delay(kind,rng(),aggressive);self.squash=1.;true
        }else{false}
    }
    pub fn land(&mut self,grounded:bool){if grounded&&!self.grounded{self.squash=-0.5;}self.grounded=grounded;}
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn size_jump_split_loot_rules(){
        for size in SIZES{
            assert_eq!(max_health(size),(size as f32).powi(2));
            assert_eq!(damage(MobKind::MagmaCube,size),size as f32+2.);
            assert_eq!(armor(MobKind::MagmaCube,size),size as f32*3.);
            assert!((move_attribute(size)-(0.2+size as f32*0.1)).abs()<1e-6);
            assert_eq!(damage(MobKind::Slime,size),if size>1{size as f32}else{0.});
            assert_eq!(jump_velocity(MobKind::MagmaCube,size),8.4+2.*size as f32);
            assert_eq!(split_count(size,0),if size==1{0}else{2});
            assert_eq!(split_count(size,2),if size==1{0}else{4});
        }
        assert_eq!(jump_delay(MobKind::Slime,0,false),10);
        assert_eq!(jump_delay(MobKind::Slime,19,false),29);
        assert_eq!(jump_delay(MobKind::Slime,19,true),9);
        assert_eq!(jump_delay(MobKind::MagmaCube,19,false),116);
        assert_eq!(jump_delay(MobKind::MagmaCube,19,true),38);
        let p=Vec3::new(0.,0.,0.);assert_eq!(child_position(p,4,0),Vec3::new(-0.52,0.5,-0.52));
        assert_eq!(child_position(p,4,3),Vec3::new(0.52,0.5,0.52));
        let rolls=(0..12).map(|r|fallback_loot(MobKind::Slime,1,r)).sum::<u8>();assert_eq!(rolls,12);
        assert_eq!((0..12).map(|r|fallback_loot(MobKind::MagmaCube,2,r)).sum::<u8>(),3);
        assert!((0..12).all(|r|fallback_loot(MobKind::Slime,2,r)==0&&fallback_loot(MobKind::MagmaCube,1,r)==0));
        println!("SLIME_RULES_OK sizes=3 split=2..4 slimeball=0..2 magma_cream=1/4 jumps=10..29 magma_delay_x4=1");
    }
}

/// Conditional archive: no slime/cube means no V100 wrapper and the
/// previous DVXL remains byte-for-byte identical. V100 can wrap V95.
use crate::{alchemy::{EffectKind,EffectSet},dimension::Dimension,mobs::Mob,save::{SaveError,SaveGame,save_version_of},texpack::crc32,world::World};
pub(crate) const VERSION:u32=100;
#[derive(Clone,Copy,Debug,PartialEq)]
pub(crate) struct Record{
    pub id:u64,pub rng:u64,pub kind:MobKind,pub state:State,pub effects:EffectSet,
    pub floats:[f32;16],
    #[cfg(feature="qa-slime-origin-native")] pub ordinary:bool,
}
pub(crate) fn snapshot(mobs:&[Mob])->Vec<Record>{mobs.iter().filter_map(|m|m.slime_record()).collect()}
pub(crate) fn valid(records:&[Record])->bool{
    if records.len()>256{return false;}
    let mut ids=std::collections::HashSet::new();
    records.iter().all(|r|{
        #[cfg(feature="qa-slime-origin-native")] if r.ordinary&&r.kind!=MobKind::Slime{return false;}
        r.id!=0&&r.rng!=0&&ids.insert(r.id)&&r.kind.is_slime()&&valid_size(r.state.size)
        &&r.state.clock.is_finite()&&(0. ..0.05).contains(&r.state.clock)
        &&r.state.squash.is_finite()&&(-0.5..=1.).contains(&r.state.squash)
        &&r.state.jump_left<=if r.kind==MobKind::MagmaCube{116}else{29}
        &&r.floats.into_iter().all(f32::is_finite)&&r.floats[0].abs()<=30_000_010.&&r.floats[2].abs()<=30_000_010.
        &&r.floats[1].abs()<=1_000_000.&&r.floats[7]>0.&&r.floats[7]<=max_health(r.state.size)
        &&r.floats[8..14].iter().all(|&v|v>=0.)&&r.effects.iter().all(|e|!e.kind.is_instant()&&e.remaining.is_finite()&&e.remaining>0.&&e.tick_accum.is_finite()&&e.tick_accum>=0.)})
}
pub(crate) fn restore(mobs:&mut Vec<Mob>,records:&[Record])->bool{
    if !valid(records)||records.iter().any(|r|mobs.iter().any(|m|m.id==r.id)){return false;}
    mobs.extend(records.iter().copied().map(Mob::from_slime_record));true
}
fn encode(records:&[Record],out:&mut Vec<u8>){
    out.extend_from_slice(&(records.len()as u16).to_le_bytes());
    for r in records{
        out.extend_from_slice(&r.id.to_le_bytes());out.extend_from_slice(&r.rng.to_le_bytes());
        out.push(u8::from(r.kind==MobKind::MagmaCube));out.push(r.state.size);out.push(u8::from(r.state.grounded));
        out.extend_from_slice(&r.state.jump_left.to_le_bytes());out.extend_from_slice(&r.state.clock.to_le_bytes());out.extend_from_slice(&r.state.squash.to_le_bytes());
        for f in r.floats{out.extend_from_slice(&f.to_le_bytes());}
        out.extend_from_slice(&r.effects.java_periodic_mask().to_le_bytes());out.push(r.effects.len()as u8);
        for e in r.effects.iter(){out.push(e.kind.id());out.push(e.amplifier);out.extend_from_slice(&e.remaining.to_le_bytes());out.extend_from_slice(&e.tick_accum.to_le_bytes());}
    }
}
struct Reader<'a>{bytes:&'a[u8],at:usize}
impl<'a> Reader<'a>{
    fn take(&mut self,n:usize)->Result<&'a[u8],SaveError>{let end=self.at.checked_add(n).ok_or(SaveError::CorruptChunk)?;let b=self.bytes.get(self.at..end).ok_or(SaveError::Truncated)?;self.at=end;Ok(b)}
    fn u8(&mut self)->Result<u8,SaveError>{Ok(self.take(1)?[0])}
    fn u16(&mut self)->Result<u16,SaveError>{Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))}
    fn u32(&mut self)->Result<u32,SaveError>{Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))}
    fn u64(&mut self)->Result<u64,SaveError>{Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))}
    fn f32(&mut self)->Result<f32,SaveError>{Ok(f32::from_le_bytes(self.take(4)?.try_into().unwrap()))}
    fn records(&mut self)->Result<Vec<Record>,SaveError>{
        let n=self.u16()?as usize;if n==0||n>256{return Err(SaveError::CorruptChunk);}
        let mut rows=Vec::with_capacity(n);
        for _ in 0..n{
            let id=self.u64()?;let rng=self.u64()?;
            let kind=match self.u8()?{0=>MobKind::Slime,1=>MobKind::MagmaCube,_=>return Err(SaveError::CorruptChunk)};
            let size=self.u8()?;let grounded=match self.u8()?{0=>false,1=>true,_=>return Err(SaveError::CorruptChunk)};
            let state=State{size,grounded,jump_left:self.u16()?,clock:self.f32()?,squash:self.f32()?};
            let mut floats=[0.;16];for f in &mut floats{*f=self.f32()?;}
            let mask=self.u32()?;let count=self.u8()?;if count>17{return Err(SaveError::CorruptChunk);}
            let mut effects=EffectSet::new();
            for _ in 0..count{
                let k=EffectKind::from_id(self.u8()?).ok_or(SaveError::CorruptChunk)?;let amp=self.u8()?;let dur=self.f32()?;let phase=self.f32()?;
                if k.is_instant()||effects.has(k)||!dur.is_finite()||dur<=0.||!phase.is_finite()||phase<0.{return Err(SaveError::CorruptChunk);}
                effects.restore(k,amp,dur,phase);
            }
            if !effects.restore_java_periodic_mask(mask){return Err(SaveError::CorruptChunk);}
            rows.push(Record{id,rng,kind,state,effects,floats,#[cfg(feature="qa-slime-origin-native")] ordinary:false});
        }
        if !valid(&rows){return Err(SaveError::CorruptChunk);}Ok(rows)
    }
}
pub(crate) fn wrap(mut base:Vec<u8>,worlds:impl IntoIterator<Item=impl std::borrow::Borrow<World>>)->Vec<u8>{
    let mut payload=b"SLM1".to_vec();payload.push(0);let mut n=0;
    for w in worlds{let w=w.borrow();if w.slime_records().is_empty(){continue;}
        n+=1;payload.push(w.dimension.id());encode(w.slime_records(),&mut payload);}
    if n==0{return base;}payload[4]=n;
    let inner=save_version_of(&base).unwrap();
    base.truncate(base.len()-4);base.extend_from_slice(&payload);base.extend_from_slice(&(payload.len()as u32).to_le_bytes());
    base.extend_from_slice(&inner.to_le_bytes());base.extend_from_slice(b"SLF1");base[4..8].copy_from_slice(&VERSION.to_le_bytes());base.extend_from_slice(&crc32(&base).to_le_bytes());base
}
pub(crate) fn split(bytes:&[u8])->Result<(Vec<u8>,&[u8]),SaveError>{
    if bytes.len()<24||save_version_of(bytes)!=Some(VERSION){return Err(SaveError::CorruptChunk);}
    let (body,checksum)=bytes.split_at(bytes.len()-4);
    if crc32(body)!=u32::from_le_bytes(checksum.try_into().unwrap()){return Err(SaveError::ChecksumMismatch);}
    let footer=body.len()-12;if &body[footer+8..]!=b"SLF1"{return Err(SaveError::CorruptChunk);}
    let n=u32::from_le_bytes(body[footer..footer+4].try_into().unwrap())as usize;
    if n<5||n>3*256*300+32{return Err(SaveError::CorruptChunk);}
    let at=footer.checked_sub(n).filter(|&x|x>=8).ok_or(SaveError::CorruptChunk)?;
    let inner=u32::from_le_bytes(body[footer+4..footer+8].try_into().unwrap());if inner==VERSION{return Err(SaveError::CorruptChunk);}
    let mut base=body[..at].to_vec();base[4..8].copy_from_slice(&inner.to_le_bytes());base.extend_from_slice(&crc32(&base).to_le_bytes());
    Ok((base,&body[at..footer]))
}
pub(crate) fn restore_save(game:&mut SaveGame,payload:&[u8])->Result<(),SaveError>{
    let mut r=Reader{bytes:payload,at:0};if r.take(4)?!=b"SLM1"{return Err(SaveError::CorruptChunk);}
    let n=r.u8()?;if !(1..=3).contains(&n){return Err(SaveError::CorruptChunk);}
    let mut seen=std::collections::HashSet::new();
    for _ in 0..n{
        let d=Dimension::from_id(r.u8()?).ok_or(SaveError::CorruptChunk)?;
        if !seen.insert(d.id()){return Err(SaveError::CorruptChunk);}
        let rows=r.records()?;
        let (w,villagers)=if game.dimension==d{(&mut game.world,&game.village_mobs)}
            else{let x=game.others.iter_mut().find(|x|x.dimension==d).ok_or(SaveError::CorruptChunk)?;(&mut x.world,&x.village_mobs)};
        let farm=w.farm_records();
        if rows.iter().any(|r|villagers.iter().any(|m|m.id==r.id)||farm.iter().any(|m|m.id==r.id)
            ||w.squid_records().iter().any(|m|m.id==r.id)||w.wolf_records().iter().any(|m|m.id==r.id)
            ||w.armadillo_records().iter().any(|m|m.id==r.id)||w.witch_records().iter().any(|m|m.id==r.id)){return Err(SaveError::CorruptChunk);}
        if !w.set_slime_records(&rows){return Err(SaveError::CorruptChunk);}
    }
    if r.at!=payload.len(){return Err(SaveError::CorruptChunk);}game.versao=VERSION;Ok(())
}

#[cfg(test)]
#[test]
fn slime_v100_wraps_v95_without_changing_inner(){
    use crate::{save,world::World,mobs::{Mob,MobKind},math::Vec3,witch::Drink};
    let mut w=World::new(901);let mut witch=Mob::new(MobKind::Witch,Vec3::new(5.5,150.,5.5),9501);
    witch.witch.drink.begin(Drink::Healing);assert!(w.set_qa_witches(&[witch]));
    let base=save::game_to_bytes(&w,None,&Default::default());assert_eq!(save_version_of(&base),Some(95));
    let mut s=Mob::new_slime(MobKind::Slime,Vec3::new(7.5,150.,5.5),10001,4).unwrap();
    s.health=10.;s.slime.jump_left=13;s.effects.apply_java_duration(EffectKind::Poison,0,10.);
    let m=Mob::new_slime(MobKind::MagmaCube,Vec3::new(10.5,150.,5.5),10003,2).unwrap();
    assert!(w.set_qa_slimes(&[s,m]));let rows=w.slime_records().to_vec();
    let bytes=save::game_to_bytes(&w,None,&Default::default());assert_eq!(save_version_of(&bytes),Some(100));
    assert_eq!(split(&bytes).unwrap().0,base);
    let got=save::game_from_bytes(&bytes).unwrap();assert_eq!(got.world.slime_records(),rows);
    let mut restored=Vec::new();assert!(restore(&mut restored,&rows));assert_eq!(snapshot(&restored),rows);
    assert!(w.set_qa_slimes(&[]));assert_eq!(save::game_to_bytes(&w,None,&Default::default()),base);
    let mut corrupt=bytes.clone();let at=corrupt.len()-15;corrupt[at]^=2;assert!(save::game_from_bytes(&corrupt).is_err());
    let mut invalid=rows.clone();invalid[0].state.size=3;assert!(!w.set_slime_records(&invalid));
    println!("SLIME_V100_OK prior=95 unchanged=1 records=2 reopens=1 corrupt_refused=1 removal=1");
}

#[cfg(test)]
#[test]
fn slime_local_loot_size_and_unmodeled_frog_only_gate(){
    use crate::{item::{ITEM_SLIME_BALL,ITEM_MAGMA_CREAM,ItemRegistry},vanilla_data::load_from_path};
    let tmp=std::env::temp_dir().join(format!("tc-slime-loot-{}",std::process::id()));
    let root=tmp.join("data/minecraft/loot_table/entities");std::fs::create_dir_all(&root).unwrap();
    struct Remove(std::path::PathBuf);impl Drop for Remove{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let _clean=Remove(tmp.clone());
    // Synthetic fixture deliberately uses our own pool structure, not
    // copied Minecraft files; proves the same predicates and ranges.
    let slime_json=r#"{"type":"minecraft:entity","pools":[{"rolls":1,"conditions":[{"condition":"minecraft:entity_properties","entity":"this","predicate":{"type_specific":{"type":"minecraft:slime","size":1}}}],"entries":[{"type":"minecraft:item","name":"minecraft:slime_ball","functions":[{"function":"minecraft:set_count","count":{"type":"minecraft:uniform","min":0,"max":2}}]}]}]}"#;
    let magma_json=r#"{"type":"minecraft:entity","pools":[{"rolls":1,"entries":[{"type":"minecraft:item","name":"minecraft:magma_cream","conditions":[{"condition":"minecraft:entity_properties","entity":"this","predicate":{"type_specific":{"type":"minecraft:slime","size":{"min":2}}}}],"functions":[{"function":"minecraft:set_count","count":{"type":"minecraft:uniform","min":-2,"max":1}}]},{"type":"minecraft:item","name":"minecraft:pearlescent_froglight","conditions":[{"condition":"minecraft:damage_source_properties","predicate":{"source_entity":{"type":"minecraft:frog","type_specific":{"type":"minecraft:frog","variant":"minecraft:warm"}}}}]}]}]}"#;
    std::fs::write(root.join("slime.json"),slime_json).unwrap();std::fs::write(root.join("magma_cube.json"),magma_json).unwrap();
    let data=load_from_path(&tmp).unwrap();let registry=ItemRegistry::new();
    assert!(data.mob_loot(MobKind::Slime).is_some());assert!(data.mob_loot(MobKind::MagmaCube).is_some());
    let mut totals=[0u32;2];
    for seed in 1..=256u64{
        for (i,(kind,item,right)) in [(MobKind::Slime,ITEM_SLIME_BALL,1),(MobKind::MagmaCube,ITEM_MAGMA_CREAM,2)].into_iter().enumerate(){
            let mut ctx=crate::vanilla_loot::LootContext::new(seed);ctx.slime_size=Some(right);
            let drops=data.roll_loot(data.mob_loot(kind).unwrap(),&ctx,&registry);
            assert!(drops.iter().all(|d|d.item==item&&d.count<=if i==0{2}else{1}));
            totals[i]+=drops.iter().map(|d|u32::from(d.count)).sum::<u32>();
            ctx.slime_size=Some(if right==1{2}else{1});
            assert!(data.roll_loot(data.mob_loot(kind).unwrap(),&ctx,&registry).is_empty());
        }
    }
    assert!(totals[0]>0&&totals[1]>0);
    println!("SLIME_LOCAL_LOOT_OK tables=2 sizes=4 seeds=256 frog_branch=0");
}
