//! CaveSpider Java 1.21.1: successful unblocked bite adds Poison I
//! only on Normal (140 ticks) or Hard (300). Natural spawn disabled.
use crate::shell::Difficulty;
pub fn poison_ticks(applied:bool,difficulty:Difficulty)->u32 {
    if !applied{return 0;}
    match difficulty{Difficulty::Normal=>140,Difficulty::Hard=>300,_=>0}
}
/// Java climb limits converted from blocks/tick to blocks/s.
pub const CLIMB_LIFT:f32=4.;
pub fn clamp_climb(v:crate::math::Vec3)->crate::math::Vec3{
    crate::math::Vec3::new(v.x.clamp(-3.,3.),v.y.max(-3.),v.z.clamp(-3.,3.))
}
use crate::{alchemy::{EffectKind,EffectSet},dimension::Dimension,mobs::Mob,save::{SaveError,SaveGame,save_version_of},texpack::crc32,world::World};
pub(crate) const VERSION:u32=104;
#[derive(Clone,Copy,Debug,PartialEq)]
pub(crate) struct Record{
    pub id:u64,pub rng:u64,pub effects:EffectSet,
    pub floats:[f32;16],
}
pub(crate) fn snapshot(mobs:&[Mob])->Vec<Record>{mobs.iter().filter_map(|m|m.cave_spider_record()).collect()}
pub(crate) fn valid(records:&[Record])->bool{valid_for(records,12.)}
pub(crate) fn valid_for(records:&[Record],max_health:f32)->bool{
    if records.len()>256{return false;}
    let mut ids=std::collections::HashSet::new();
    records.iter().all(|r|r.id!=0&&r.rng!=0&&ids.insert(r.id)
        &&r.floats.into_iter().all(f32::is_finite)&&r.floats[0].abs()<=30_000_010.&&r.floats[2].abs()<=30_000_010.
        &&r.floats[1].abs()<=1_000_000.&&r.floats[7]>0.&&r.floats[7]<=max_health
        &&r.floats[8..14].iter().all(|&v|v>=0.)&&r.effects.iter().all(|e|!e.kind.is_instant()&&e.remaining.is_finite()&&e.remaining>0.&&e.tick_accum.is_finite()&&e.tick_accum>=0.))
}
pub(crate) fn restore(mobs:&mut Vec<Mob>,records:&[Record])->bool{
    if !valid(records)||records.iter().any(|r|mobs.iter().any(|m|m.id==r.id)){return false;}
    mobs.extend(records.iter().copied().map(Mob::from_cave_spider_record));true
}
pub(crate) fn encode(records:&[Record],out:&mut Vec<u8>){
    out.extend_from_slice(&(records.len()as u16).to_le_bytes());
    for r in records{
        out.extend_from_slice(&r.id.to_le_bytes());out.extend_from_slice(&r.rng.to_le_bytes());
        for f in r.floats{out.extend_from_slice(&f.to_le_bytes());}
        out.extend_from_slice(&r.effects.java_periodic_mask().to_le_bytes());out.push(r.effects.len()as u8);
        for e in r.effects.iter(){out.push(e.kind.id());out.push(e.amplifier);out.extend_from_slice(&e.remaining.to_le_bytes());out.extend_from_slice(&e.tick_accum.to_le_bytes());}
    }
}
pub(crate) struct Reader<'a>{pub(crate) bytes:&'a[u8],pub(crate) at:usize}
impl<'a> Reader<'a>{
    fn take(&mut self,n:usize)->Result<&'a[u8],SaveError>{let end=self.at.checked_add(n).ok_or(SaveError::CorruptChunk)?;let b=self.bytes.get(self.at..end).ok_or(SaveError::Truncated)?;self.at=end;Ok(b)}
    fn u8(&mut self)->Result<u8,SaveError>{Ok(self.take(1)?[0])}
    fn u16(&mut self)->Result<u16,SaveError>{Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))}
    fn u32(&mut self)->Result<u32,SaveError>{Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))}
    fn u64(&mut self)->Result<u64,SaveError>{Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))}
    fn f32(&mut self)->Result<f32,SaveError>{Ok(f32::from_le_bytes(self.take(4)?.try_into().unwrap()))}
    fn records(&mut self)->Result<Vec<Record>,SaveError>{self.records_for(12.)}
    pub(crate) fn records_for(&mut self,max_health:f32)->Result<Vec<Record>,SaveError>{
        let n=self.u16()?as usize;if n==0||n>256{return Err(SaveError::CorruptChunk);}
        let mut rows=Vec::with_capacity(n);
        for _ in 0..n{
            let id=self.u64()?;let rng=self.u64()?;
            let mut floats=[0.;16];for f in &mut floats{*f=self.f32()?;}
            let mask=self.u32()?;let count=self.u8()?;if count>17{return Err(SaveError::CorruptChunk);}
            let mut effects=EffectSet::new();
            for _ in 0..count{
                let k=EffectKind::from_id(self.u8()?).ok_or(SaveError::CorruptChunk)?;let amp=self.u8()?;let dur=self.f32()?;let phase=self.f32()?;
                if k.is_instant()||effects.has(k)||!dur.is_finite()||dur<=0.||!phase.is_finite()||phase<0.{return Err(SaveError::CorruptChunk);}
                effects.restore(k,amp,dur,phase);
            }
            if !effects.restore_java_periodic_mask(mask){return Err(SaveError::CorruptChunk);}
            rows.push(Record{id,rng,effects,floats});
        }
        if !valid_for(&rows,max_health){return Err(SaveError::CorruptChunk);}Ok(rows)
    }
}
pub(crate) fn wrap(mut base:Vec<u8>,worlds:impl IntoIterator<Item=impl std::borrow::Borrow<World>>)->Vec<u8>{
    let mut payload=b"CSP1".to_vec();payload.push(0);let mut n=0;
    for w in worlds{let w=w.borrow();if w.cave_spider_records().is_empty(){continue;}
        n+=1;payload.push(w.dimension.id());encode(w.cave_spider_records(),&mut payload);}
    if n==0{return base;}payload[4]=n;
    let inner=save_version_of(&base).unwrap();
    base.truncate(base.len()-4);base.extend_from_slice(&payload);base.extend_from_slice(&(payload.len()as u32).to_le_bytes());
    base.extend_from_slice(&inner.to_le_bytes());base.extend_from_slice(b"CSF1");base[4..8].copy_from_slice(&VERSION.to_le_bytes());base.extend_from_slice(&crc32(&base).to_le_bytes());base
}
pub(crate) fn split(bytes:&[u8])->Result<(Vec<u8>,&[u8]),SaveError>{
    if bytes.len()<24||save_version_of(bytes)!=Some(VERSION){return Err(SaveError::CorruptChunk);}
    let (body,checksum)=bytes.split_at(bytes.len()-4);
    if crc32(body)!=u32::from_le_bytes(checksum.try_into().unwrap()){return Err(SaveError::ChecksumMismatch);}
    let footer=body.len()-12;if &body[footer+8..]!=b"CSF1"{return Err(SaveError::CorruptChunk);}
    let n=u32::from_le_bytes(body[footer..footer+4].try_into().unwrap())as usize;
    if n<5||n>3*256*300+32{return Err(SaveError::CorruptChunk);}
    let at=footer.checked_sub(n).filter(|&x|x>=8).ok_or(SaveError::CorruptChunk)?;
    let inner=u32::from_le_bytes(body[footer+4..footer+8].try_into().unwrap());if inner==VERSION{return Err(SaveError::CorruptChunk);}
    let mut base=body[..at].to_vec();base[4..8].copy_from_slice(&inner.to_le_bytes());base.extend_from_slice(&crc32(&base).to_le_bytes());
    Ok((base,&body[at..footer]))
}
pub(crate) fn restore_save(game:&mut SaveGame,payload:&[u8])->Result<(),SaveError>{
    let mut r=Reader{bytes:payload,at:0};if r.take(4)?!=b"CSP1"{return Err(SaveError::CorruptChunk);}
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
            ||w.armadillo_records().iter().any(|m|m.id==r.id)||w.witch_records().iter().any(|m|m.id==r.id)||w.slime_records().iter().any(|m|m.id==r.id)||w.husk_records().iter().any(|m|m.id==r.id)){return Err(SaveError::CorruptChunk);}
        if !w.set_cave_spider_records(&rows){return Err(SaveError::CorruptChunk);}
    }
    if r.at!=payload.len(){return Err(SaveError::CorruptChunk);}game.versao=VERSION;Ok(())
}


#[cfg(test)]
#[test]
fn cave_poison_duration_exact(){
    for (d,t) in [(Difficulty::Peaceful,0),(Difficulty::Easy,0),(Difficulty::Normal,140),(Difficulty::Hard,300)]{
        assert_eq!(poison_ticks(true,d),t);assert_eq!(poison_ticks(false,d),0);
    }
    println!("CAVE_SPIDER_POISON_OK normal=140 hard=300 easy=0 blocked=0");
}

#[cfg(test)]
#[test]
fn cave_v104_keeps_prior_v103_bytes(){
    use crate::{save,math::Vec3,mobs::MobKind};
    let mut w=World::new(904);
    let h=Mob::new(MobKind::Husk,Vec3::new(5.5,150.,5.5),10301);
    assert!(w.set_qa_husks(&[h]));
    let base=save::game_to_bytes(&w,None,&Default::default());assert_eq!(save_version_of(&base),Some(103));
    let mut c=Mob::new(MobKind::CaveSpider,Vec3::new(7.5,150.,7.5),10401);
    c.health=8.;c.effects.apply_java_duration(EffectKind::Speed,0,9.);
    assert!(w.set_qa_cave_spiders(&[c]));let rows=w.cave_spider_records().to_vec();
    let bytes=save::game_to_bytes(&w,None,&Default::default());assert_eq!(save_version_of(&bytes),Some(104));
    assert_eq!(split(&bytes).unwrap().0,base);
    let got=save::game_from_bytes(&bytes).unwrap();assert_eq!(got.world.cave_spider_records(),rows);
    let mut restored=Vec::new();assert!(restore(&mut restored,&rows));assert_eq!(snapshot(&restored),rows);
    assert!(w.set_qa_cave_spiders(&[]));assert_eq!(save::game_to_bytes(&w,None,&Default::default()),base);
    let mut corrupt=bytes.clone();let at=corrupt.len()-15;corrupt[at]^=2;assert!(save::game_from_bytes(&corrupt).is_err());
    let mut invalid=rows.clone();invalid[0].floats[7]=13.;assert!(!w.set_cave_spider_records(&invalid));
    println!("CAVE_SPIDER_V104_OK prior=103 exact=1 restored=1 corrupt_refused=1 removal=1");
}

#[cfg(test)]
#[test]
fn cave_spider_local_loot_and_player_gate(){
    use crate::{mobs::MobKind,item::{ItemRegistry,ITEM_STRING,ITEM_SPIDER_EYE},vanilla_data::load_from_path};
    let tmp=std::env::temp_dir().join(format!("tc-cave-loot-{}",std::process::id()));
    let root=tmp.join("data/minecraft/loot_table/entities");std::fs::create_dir_all(&root).unwrap();
    struct Remove(std::path::PathBuf);impl Drop for Remove{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let _clean=Remove(tmp.clone());
    let fixture=r#"{"type":"minecraft:entity","pools":[{"rolls":1,"entries":[{"type":"minecraft:item","name":"minecraft:string","functions":[{"function":"minecraft:set_count","count":{"type":"minecraft:uniform","min":0,"max":2}}]}]},{"rolls":1,"conditions":[{"condition":"minecraft:killed_by_player"}],"entries":[{"type":"minecraft:item","name":"minecraft:spider_eye","functions":[{"function":"minecraft:set_count","count":{"type":"minecraft:uniform","min":-1,"max":1}}]}]}]}"#;
    std::fs::write(root.join("cave_spider.json"),fixture).unwrap();
    let data=load_from_path(&tmp).unwrap();let registry=ItemRegistry::new();let table=data.mob_loot(MobKind::CaveSpider).unwrap();
    let mut total=0;for seed in 1..=512{
        let mut ctx=crate::vanilla_loot::LootContext::new(seed);
        assert!(data.roll_loot(table,&ctx,&registry).iter().all(|d|d.item==ITEM_STRING&&d.count<=2));
        ctx.killed_by_player=true;let items=data.roll_loot(table,&ctx,&registry);
        assert!(items.iter().all(|d|d.item==ITEM_STRING&&d.count<=2||d.item==ITEM_SPIDER_EYE&&d.count==1));
        total+=items.iter().filter(|d|d.item==ITEM_SPIDER_EYE).count();
    }
    assert!(total>0);println!("CAVE_SPIDER_LOOT_OK seeds=512 string=0..2 eye_player_only=1");
}
#[cfg(test)]
#[test]
fn cave_spider_immune_to_poison_not_regeneration(){
    use crate::{mobs::MobKind,math::Vec3,alchemy::{PotionSpec,PotionKind,PotionVariant,apply_potion_to_mob}};
    let mut m=Mob::new(MobKind::CaveSpider,Vec3::ZERO,10401);
    for kind in [EffectKind::Poison,EffectKind::Regeneration]{
        assert!(!apply_potion_to_mob(&mut m,PotionSpec{kind:PotionKind::Effect(kind),variant:PotionVariant::Base,splash:true},1.));
    }
    assert!(!m.effects.has(EffectKind::Poison));assert!(m.effects.has(EffectKind::Regeneration));
    println!("CAVE_SPIDER_IMMUNITY_OK poison=0 regeneration=1");
}
