//! Private QA-only world transaction and complete created-golem record.
//! Deliberately NOT a DVXL version, App hook, scheduler or package feature.
//! A created mob stays inside a private wrapper so it cannot accidentally
//! be written as a legacy village golem without its origin.
use crate::{block::{self,BlockId},dimension::Dimension,golem_creation_plan::{self,Origin,PlacementSearch,TargetGate,TargetType},
    math::{IVec3,Vec3},mobs::{Mob,MobKind},save::{self,SaveGame},world::World};
pub const QA_SEED:u64=910125;
pub const QA_SLUG:&str="qa-criacao-golem";
pub const QA_NAME:&str="QA criacao golem";
pub const QA_ROOT_MARKER:&str="qa-golem-create-root.txt";
pub const QA_WORLD_MARKER:&str="qa-golem-create-world.txt";
pub const QA_ROOT_MAGIC:&[u8]=b"TECHCRAFT QA GOLEM CREATE ROOT 1\n";
pub const QA_WORLD_MAGIC:&[u8]=b"TECHCRAFT QA GOLEM CREATE WORLD 1\n";
const MAGIC:&[u8;4]=b"GQA1";
const HEADER:usize=18; // magic, seed u64, base bytes u32, count u16
const ROW:usize=54; // complete golem record incl explicit origin, home flag and position
const HASH:usize=64; // ASCII SHA256 of all preceding bytes
const CAP:usize=64; // QA budget only; no Java population claim
const MAX_BASE:usize=64*1024*1024;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Error{Scope,Duplicate,Capacity,Pattern,Pending,SnowFirst,Corrupt,Integrity,Legacy,Record}
#[derive(Clone,Copy,Debug)]
pub struct CreatedGolem{mob:Mob,origin:Origin}
impl CreatedGolem{
    pub fn id(&self)->u64{self.mob.id}
    pub fn pos(&self)->Vec3{self.mob.pos}
    pub fn health(&self)->f32{self.mob.health}
    pub fn origin(&self)->Origin{self.origin}
    pub fn target_gate(&self,target:TargetType)->TargetGate{golem_creation_plan::target_gate(self.origin,target)}
    #[cfg(feature="qa-golem-creation-app")]
    pub(crate) fn display_mob(&self)->&Mob{&self.mob}
    #[cfg(feature="qa-golem-created-live")]
    pub(crate) fn into_live(mut self)->Mob{
        self.mob.golem_live_origin=Some(self.origin);self.mob
    }
    #[cfg(feature="qa-golem-created-live")]
    pub(crate) fn from_live(mut mob:Mob)->Option<Self>{
        let origin=mob.golem_live_origin.take()?;Some(Self{mob,origin})
    }
    #[cfg(all(test,feature="qa-golem-created-live"))]
    pub(crate) fn fixture_health(&mut self,hp:f32){self.mob.health=hp;}
    #[cfg(all(test,feature="qa-golem-created-live"))]
    pub(crate) fn fixture_anger(&mut self,seconds:f32){self.mob.aggro_timer=seconds;}
    #[cfg(all(test,feature="qa-golem-created-live"))]
    pub(crate) fn fixture_unsupported_leash(&mut self,active:bool){self.mob.leash=active.then_some(crate::vela_corda::LeashAnchor::Player);}
    #[cfg(all(test,feature="qa-golem-created-live"))]
    pub(crate) fn fixture_unsupported_effect(&mut self,active:bool){
        self.mob.effects=Default::default();
        if active{self.mob.effects.apply(crate::alchemy::EffectKind::Regeneration,0,1.);}
    }
}
fn qa_world(w:&World)->bool{w.seed==QA_SEED&&w.dimension==Dimension::Overworld}
/// Real resident World mutation and owned Mob creation, no mutation on
/// refused states. The caller supplies a unique QA identity, not Java UUID
/// generation. This vector is deliberately separate from ordinary mobs.
pub fn create_in_world(w:&mut World,ordinary:&[Mob],created:&mut Vec<CreatedGolem>,placed:IVec3,previous:BlockId,new:BlockId,id:u64)->Result<[IVec3;9],Error>{
    if !qa_world(w){return Err(Error::Scope);}
    if id==0||ordinary.iter().any(|m|m.id==id)||created.iter().any(|m|m.id()==id){return Err(Error::Duplicate);}
    if created.len()>=CAP{return Err(Error::Capacity);}
    let plan=match golem_creation_plan::search_placement(w,placed,previous,new){
        PlacementSearch::Iron(p)=>p.candidate,
        PlacementSearch::SnowFirst(_)=>return Err(Error::SnowFirst),
        PlacementSearch::MissingResident|PlacementSearch::UnsupportedBoundary=>return Err(Error::Pending),
        _=>return Err(Error::Pattern),
    };
    // The exact Java pose is f64; TechCraft's native Mob position is f32.
    let p=Vec3::new(plan.spawn[0] as f32,plan.spawn[1] as f32,plan.spawn[2] as f32);
    let mut mob=Mob::new(MobKind::Golem,p,id);mob.id=id;mob.pos=p;mob.yaw=plan.yaw;mob.vel=Vec3::ZERO;
    mob.home_center=None;mob.health=mob.def().max_health;
    let entity=CreatedGolem{mob,origin:plan.origin};
    if !valid(&entity){return Err(Error::Record);}
    created.try_reserve(1).map_err(|_|Error::Capacity)?;
    // Search was computed with exclusive access just above. Every cell
    // is resident and representable; AIR writes cannot fail on these
    // exact iron/head/air IDs. No drops or additional item debit here.
    for at in plan.cells{w.set_block(at,block::AIR);}
    created.push(entity);Ok(plan.cells)
}
fn finite_pos(v:Vec3)->bool{
    v.x.is_finite()&&v.z.is_finite()&&v.x.abs()<30_000_000.&&v.z.abs()<30_000_000.
        &&(0.0..crate::chunk::WORLD_HEIGHT as f32).contains(&v.y)
}
fn valid(g:&CreatedGolem)->bool{
    let m=&g.mob;
    #[cfg(feature="qa-golem-created-live")]
    if m.golem_live_origin.is_some()||m.leash.is_some()||!m.effects.is_empty()
        ||m.farm_kept||m.breeding!=crate::breeding::AnimalAge::Adult{return false;}
    #[cfg(feature="qa-masmorra")]
    if m.de_gerador{return false;}
    g.origin==Origin::PlayerCreated&&m.kind==MobKind::Golem&&m.id!=0&&m.eco_id.is_none()
        &&finite_pos(m.pos)&&[m.vel.x,m.vel.y,m.vel.z,m.yaw,m.health].into_iter().all(f32::is_finite)
        &&m.health>0.&&m.health<=m.def().max_health
        &&m.home_center.is_none_or(|p|(0..crate::chunk::WORLD_HEIGHT).contains(&p.y)&&p.x.abs_diff(0)<30_000_000&&p.z.abs_diff(0)<30_000_000)
}
fn verify_legacy(base:&[u8])->Result<SaveGame,Error>{
    if base.len()>MAX_BASE||!base.starts_with(b"DVXL"){return Err(Error::Legacy);}
    save::game_from_bytes(base).map_err(|_|Error::Legacy)
}
fn verify_scope(g:&SaveGame,rows:&[CreatedGolem])->Result<(),Error>{
    // The dedicated session accepts a fully validated ordinary native
    // base (including recipe discovery and other constructions/state);
    // never reinterpret or rewrite its bytes. Created records stay separate.
    if g.base_seed!=QA_SEED||!qa_world(&g.world)||g.dimension!=Dimension::Overworld{
        return Err(Error::Scope);
    }
    let mut ids=std::collections::HashSet::new();
    for (w,mobs) in std::iter::once((&g.world,&g.village_mobs)).chain(g.others.iter().map(|d|(&d.world,&d.village_mobs))){
        ids.extend(mobs.iter().map(|m|m.id));
        ids.extend(w.farm_records().iter().map(|m|m.id));
        ids.extend(w.wolf_records().iter().map(|m|m.id));
        ids.extend(w.armadillo_records().iter().map(|m|m.id));
        ids.extend(w.squid_records().iter().map(|m|m.id));
        ids.extend(w.slime_records().iter().map(|m|m.id));
        ids.extend(w.husk_records().iter().map(|m|m.id));
        ids.extend(w.cave_spider_records().iter().map(|m|m.id));
        ids.extend(w.stray_records().iter().map(|m|m.body.id));
        ids.extend(w.witch_records().iter().map(|m|m.id));
        ids.extend(w.cerco.membros.iter().map(|m|m.id));
        ids.extend(w.cerco.moradores_mansao.iter().map(|m|m.id));
        // G37 native spawner mobs may be stored separately from village bodies.
        #[cfg(feature="qa-masmorra")]
        ids.extend(w.masmorra.registros.iter().map(|(_,m,_)|m.id));
    }
    if rows.iter().any(|r|ids.contains(&r.id())){return Err(Error::Duplicate);}
    Ok(())
}
fn row_bytes(r:&CreatedGolem,out:&mut Vec<u8>){
    let m=&r.mob;out.extend_from_slice(&m.id.to_le_bytes());
    for v in [m.pos.x,m.pos.y,m.pos.z,m.vel.x,m.vel.y,m.vel.z,m.yaw,m.health]{out.extend_from_slice(&v.to_le_bytes());}
    out.push(1); // explicit positive PlayerCreated origin; no inferred flag
    out.push(u8::from(m.home_center.is_some()));
    let p=m.home_center.unwrap_or_default();
    for v in [p.x,p.y,p.z]{out.extend_from_slice(&v.to_le_bytes());}
}
fn bytes<const N:usize>(raw:&[u8],at:usize)->Result<[u8;N],Error>{raw.get(at..at.checked_add(N).ok_or(Error::Corrupt)?).ok_or(Error::Corrupt)?.try_into().map_err(|_|Error::Corrupt)}
fn read_row(raw:&[u8])->Result<CreatedGolem,Error>{
    if raw.len()!=ROW||raw[40]!=1||raw[41]>1{return Err(Error::Record);}
    let id=u64::from_le_bytes(bytes(raw,0)?);
    let f=|i|bytes(raw,i).map(f32::from_le_bytes);
    let p=Vec3::new(f(8)?,f(12)?,f(16)?);
    if id==0||!finite_pos(p){return Err(Error::Record);}
    let mut m=Mob::new(MobKind::Golem,p,id);m.id=id;m.vel=Vec3::new(f(20)?,f(24)?,f(28)?);m.yaw=f(32)?;m.health=f(36)?;
    let home=IVec3::new(i32::from_le_bytes(bytes(raw,42)?),i32::from_le_bytes(bytes(raw,46)?),i32::from_le_bytes(bytes(raw,50)?));
    if raw[41]==0&&home!=IVec3::default(){return Err(Error::Record);}
    m.home_center=(raw[41]==1).then_some(home);
    let r=CreatedGolem{mob:m,origin:Origin::PlayerCreated};
    if !valid(&r){return Err(Error::Record);}
    Ok(r)
}
/// Private tagged envelope around the exact legacy DVXL bytes. With no
/// created golem it returns the original valid native bytes unchanged.
/// A nonempty envelope does not carry the DVXL magic and is rejected by
/// existing normal readers. No global save version allocated.
pub fn seal(base:&[u8],created:&[CreatedGolem])->Result<Vec<u8>,Error>{
    let legacy=verify_legacy(base)?;
    if created.is_empty(){return Ok(base.to_vec());}
    if created.len()>CAP||created.iter().any(|g|!valid(g)){return Err(Error::Record);}
    verify_scope(&legacy,created)?;
    let mut sorted=created.to_vec();sorted.sort_unstable_by_key(CreatedGolem::id);
    if sorted.windows(2).any(|w|w[0].id()==w[1].id()){return Err(Error::Duplicate);}
    let mut out=Vec::with_capacity(HEADER+base.len()+ROW*sorted.len()+HASH);
    out.extend_from_slice(MAGIC);out.extend_from_slice(&QA_SEED.to_le_bytes());
    out.extend_from_slice(&(base.len()as u32).to_le_bytes());out.extend_from_slice(&(sorted.len()as u16).to_le_bytes());
    out.extend_from_slice(base);
    for r in &sorted{row_bytes(r,&mut out);}
    let digest=crate::updater::sha256_hex(&out);out.extend_from_slice(digest.as_bytes());Ok(out)
}
pub struct Opened{pub base:Vec<u8>,pub created:Vec<CreatedGolem>}
#[cfg(feature="qa-golem-creation-app")]
pub(crate) fn scoped_game(opened:&Opened)->Result<SaveGame,Error>{
    let game=verify_legacy(&opened.base)?;verify_scope(&game,&opened.created)?;if game.player.is_none(){return Err(Error::Scope);}Ok(game)
}
pub fn open(raw:&[u8])->Result<Opened,Error>{
    if raw.starts_with(b"DVXL"){verify_legacy(raw)?;return Ok(Opened{base:raw.to_vec(),created:Vec::new()});}
    if raw.len()<HEADER+ROW+HASH||!raw.starts_with(MAGIC){return Err(Error::Corrupt);}
    if u64::from_le_bytes(bytes(raw,4)?)!=QA_SEED{return Err(Error::Scope);}
    let len=u32::from_le_bytes(bytes(raw,12)?)as usize;
    let count=u16::from_le_bytes(bytes(raw,16)?)as usize;
    if count==0||count>CAP||len>MAX_BASE{return Err(Error::Corrupt);}
    let end=HEADER.checked_add(len).and_then(|x|x.checked_add(ROW*count)).ok_or(Error::Corrupt)?;
    if end.checked_add(HASH)!=Some(raw.len()){return Err(Error::Corrupt);}
    if crate::updater::sha256_hex(&raw[..end]).as_bytes()!=&raw[end..]{return Err(Error::Integrity);}
    let base=&raw[HEADER..HEADER+len];let legacy=verify_legacy(base)?;
    let mut created=Vec::with_capacity(count);let mut previous=0;
    for row in raw[HEADER+len..end].chunks_exact(ROW){
        let r=read_row(row)?;
        if r.id()<=previous{return Err(Error::Duplicate);}
        previous=r.id();created.push(r);
    }
    verify_scope(&legacy,&created)?;
    Ok(Opened{base:base.to_vec(),created})
}
#[cfg(test)]
mod tests{
    use super::*;
    use std::collections::HashMap;
    fn scene()->(World,IVec3){
        let mut w=World::new(QA_SEED);let h=IVec3::new(8,150,8);
        w.set_block_quiet(h,block::CARVED_PUMPKIN_FIRST);
        for x in 7..=9{w.set_block_quiet(IVec3::new(x,149,8),block::IRON_BLOCK);}
        w.set_block_quiet(IVec3::new(8,148,8),block::IRON_BLOCK);
        (w,h)
    }
    fn legacy(w:&World,ordinary:&[Mob])->Vec<u8>{
        let v=crate::village::VillageState::default();
        let e=save::SaveExtras{furnaces:&HashMap::new(),chests:&HashMap::new(),button_timers:&HashMap::new(),
            enchanting:&HashMap::new(),anvils:&HashMap::new(),tech:None,village:Some(save::VillageSave{state:&v,mobs:ordinary}),
            endgame:None,structures:None,brewing:None,wither:None,beacons:None};
        save::game_to_bytes_extras(w,None,&e)
    }
    fn rehash(raw:&mut Vec<u8>){raw.truncate(raw.len()-HASH);let digest=crate::updater::sha256_hex(raw);raw.extend_from_slice(digest.as_bytes());}
    #[test]
    fn golem_native_qa_real_transaction_origin_roundtrip_and_refusals(){
        let(mut w,h)=scene();let ordinary=vec![Mob::new(MobKind::Golem,Vec3::new(12.5,150.,12.5),101)];
        let mut created=vec![];
        let before=legacy(&w,&ordinary);
        assert_eq!(save::save_version_of(&before),Some(save::SAVE_VERSION));
        assert_eq!(seal(&before,&[]).unwrap(),before);assert!(open(&before).unwrap().created.is_empty());
        assert_eq!(create_in_world(&mut w,&ordinary,&mut created,h,block::AIR,block::CARVED_PUMPKIN_FIRST,ordinary[0].id),Err(Error::Duplicate));
        assert_eq!(legacy(&w,&ordinary),before);assert!(created.is_empty());
        assert_eq!(create_in_world(&mut w,&ordinary,&mut created,h,block::CARVED_PUMPKIN_FIRST,block::CARVED_PUMPKIN_FIRST,201),Err(Error::Pattern));
        assert_eq!(legacy(&w,&ordinary),before);
        let resident_count=w.chunk_count();
        create_in_world(&mut w,&ordinary,&mut created,h,block::AIR,block::CARVED_PUMPKIN_FIRST,201).unwrap();
        assert_eq!(w.chunk_count(),resident_count);
        assert_eq!(created.len(),1);assert_eq!(created[0].pos(),Vec3::new(8.5,148.05,8.5));
        assert_eq!((created[0].id(),created[0].health(),created[0].origin()),(201,100.,Origin::PlayerCreated));
        assert_eq!(created[0].target_gate(TargetType::Player),TargetGate::Excluded);
        assert_eq!(created[0].target_gate(TargetType::Creeper),TargetGate::Excluded);
        for y in 148..=150{for x in 7..=9{assert_eq!(w.get_block(IVec3::new(x,y,8)),block::AIR);}}
        let after=legacy(&w,&ordinary);assert_ne!(after,before);
        assert_eq!(create_in_world(&mut w,&ordinary,&mut created,h,block::AIR,block::CARVED_PUMPKIN_FIRST,202),Err(Error::Pattern));
        assert_eq!(legacy(&w,&ordinary),after);assert_eq!(created.len(),1);
        // Wounded, moved record proves this isn't a default reconstruction.
        created[0].mob.health=65.;created[0].mob.vel=Vec3::new(0.25,-0.1,0.5);created[0].mob.yaw=1.25;
        let encoded=seal(&after,&created).unwrap();assert!(save::game_from_bytes(&encoded).is_err());
        let got=open(&encoded).unwrap();assert_eq!(got.base,after);assert_eq!(got.created.len(),1);
        let g=&got.created[0];
        assert_eq!((g.id(),g.pos(),g.health(),g.origin()),(201,created[0].pos(),65.,Origin::PlayerCreated));
        assert_eq!((g.mob.vel,g.mob.yaw,g.mob.home_center),(created[0].mob.vel,1.25,None));
        assert_eq!(seal(&got.base,&got.created).unwrap(),encoded);
        assert_eq!(seal(&got.base,&[]).unwrap(),after);
        let base_game=save::game_from_bytes(&got.base).unwrap();assert_eq!(base_game.village_mobs.len(),1);assert_eq!(base_game.village_mobs[0].id,ordinary[0].id);
        for n in [0,4,HEADER,encoded.len()-1]{assert!(open(&encoded[..n]).is_err());}
        let mut bad=encoded.clone();bad[HEADER+after.len()+40]=0;assert_eq!(open(&bad).err(),Some(Error::Integrity));rehash(&mut bad);assert_eq!(open(&bad).err(),Some(Error::Record));
        let mut bad=encoded.clone();bad[HEADER+after.len()+40]=2;rehash(&mut bad);assert_eq!(open(&bad).err(),Some(Error::Record));
        let mut bad=encoded.clone();bad[HEADER+after.len()+36..HEADER+after.len()+40].copy_from_slice(&f32::NAN.to_le_bytes());rehash(&mut bad);assert_eq!(open(&bad).err(),Some(Error::Record));
        let mut bad=encoded.clone();bad[HEADER+after.len()..HEADER+after.len()+8].copy_from_slice(&ordinary[0].id.to_le_bytes());rehash(&mut bad);assert_eq!(open(&bad).err(),Some(Error::Duplicate));
        let mut bad=encoded.clone();bad[16..18].copy_from_slice(&0u16.to_le_bytes());rehash(&mut bad);assert_eq!(open(&bad).err(),Some(Error::Corrupt));
        let mut bad=encoded.clone();bad[4]^=1;rehash(&mut bad);assert_eq!(open(&bad).err(),Some(Error::Scope));
        let mut bad=encoded.clone();bad.push(0);assert_eq!(open(&bad).err(),Some(Error::Corrupt));
        let mut bad=encoded.clone();bad[HEADER+after.len()+41]=2;rehash(&mut bad);assert_eq!(open(&bad).err(),Some(Error::Record));
        let mut bad=encoded.clone();bad[HEADER+after.len()+42]=1;rehash(&mut bad);assert_eq!(open(&bad).err(),Some(Error::Record));
        let mut bad=encoded.clone();bad[HEADER+after.len()..HEADER+after.len()+8].fill(0);rehash(&mut bad);assert_eq!(open(&bad).err(),Some(Error::Record));
        let mut bad=encoded.clone();bad[12..16].copy_from_slice(&u32::MAX.to_le_bytes());rehash(&mut bad);assert_eq!(open(&bad).err(),Some(Error::Corrupt));
        let mut bad=encoded.clone();bad[HEADER]^=1;rehash(&mut bad);assert_eq!(open(&bad).err(),Some(Error::Legacy));
        let mut second=created[0];second.mob.id=202;second.mob.home_center=Some(IVec3::new(-12,149,15));
        let pair=seal(&after,&[second,created[0]]).unwrap();assert_eq!(pair,seal(&after,&[created[0],second]).unwrap());
        let pair_got=open(&pair).unwrap();assert_eq!(pair_got.created.iter().map(CreatedGolem::id).collect::<Vec<_>>(),vec![201,202]);
        assert_eq!(pair_got.created[1].mob.home_center,second.mob.home_center);
        let mut bad=pair.clone();bad[HEADER+after.len()+ROW..HEADER+after.len()+ROW+8].copy_from_slice(&201u64.to_le_bytes());rehash(&mut bad);assert_eq!(open(&bad).err(),Some(Error::Duplicate));
        let mut bad=pair.clone();bad[HEADER+after.len()+ROW..HEADER+after.len()+ROW+8].copy_from_slice(&200u64.to_le_bytes());rehash(&mut bad);assert_eq!(open(&bad).err(),Some(Error::Duplicate));
        let mut bad=encoded.clone();bad[16..18].copy_from_slice(&((CAP+1)as u16).to_le_bytes());rehash(&mut bad);assert_eq!(open(&bad).err(),Some(Error::Corrupt));
        assert_eq!(seal(&after,&[created[0],created[0]]).err(),Some(Error::Duplicate));
        assert_eq!(seal(&legacy(&World::new(123),&[]),&created).err(),Some(Error::Scope));
        let mut snow=World::new(QA_SEED);snow.set_block_quiet(h,block::CARVED_PUMPKIN_FIRST);
        for y in 148..=149{snow.set_block_quiet(IVec3::new(8,y,8),block::SNOW_BLOCK);}
        let snow_before=legacy(&snow,&[]);
        assert_eq!(create_in_world(&mut snow,&[],&mut vec![],h,block::AIR,block::CARVED_PUMPKIN_FIRST,301),Err(Error::SnowFirst));
        assert_eq!(legacy(&snow,&[]),snow_before);
        let cold=IVec3::new(15,150,8);let mut partial=World::new(QA_SEED);partial.set_block_quiet(cold,block::CARVED_PUMPKIN_FIRST);let n=partial.chunk_count();
        assert_eq!(create_in_world(&mut partial,&[],&mut vec![],cold,block::AIR,block::CARVED_PUMPKIN_FIRST,302),Err(Error::Pending));assert_eq!(partial.chunk_count(),n);
        let(mut capacity,at)=scene();let capacity_before=legacy(&capacity,&[]);
        let mut full=vec![created[0];CAP];
        assert_eq!(create_in_world(&mut capacity,&[],&mut full,at,block::AIR,block::CARVED_PUMPKIN_FIRST,999),Err(Error::Capacity));
        assert_eq!(legacy(&capacity,&[]),capacity_before);
        let mut wrong_world=World::new(123);assert_eq!(create_in_world(&mut wrong_world,&[],&mut vec![],h,block::AIR,block::CARVED_PUMPKIN_FIRST,999),Err(Error::Scope));
        assert_eq!(wrong_world.chunk_count(),0);
        println!("GOLEM_NATIVE_QA_OK real_spawn=1 materials_consumed=5 air_cells=9 no_load=1 duplicate_refused=1 repeat_refused=1 origin=1 wounded65=1 velocity_yaw=1 sorted_home_roundtrip=1 byte_exact=1 legacy_empty=1 old_reader_refused=1 corrupt_refused=20 capacity_refused=1 foreign_scope=1 snow_first_refused=1 cold_pending=1 normal_spawn=0 global_version=0");
    }
    #[test]
    fn golem_native_qa_preserves_modern_discovery_and_other_construction(){
        use std::collections::{BTreeSet,BTreeMap};
        use crate::{vanilla_data::recipe_discovery::DiscoverySave,survival::SurvivalState,weather::Weather};
        let(mut w,h)=scene();let mut created=Vec::new();
        create_in_world(&mut w,&[],&mut created,h,block::AIR,block::CARVED_PUMPKIN_FIRST,301).unwrap();
        let control=IVec3::new(4,150,4);w.set_block(control,block::STONE);
        let extras=save::SaveExtras{furnaces:&HashMap::new(),chests:&HashMap::new(),button_timers:&HashMap::new(),enchanting:&HashMap::new(),anvils:&HashMap::new(),tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
        let p=save::PlayerSave::new(Vec3::new(8.5,151.,11.5),0.,0.,Vec3::new(8.5,151.,11.5),SurvivalState::new());
        let progress=DiscoverySave{known:BTreeSet::from(["minecraft:stick".into()]),criteria:BTreeMap::from([("minecraft:recipes/misc/stick".into(),BTreeSet::from(["has_planks".into()]))])};
        let base=save::game_to_bytes_with_discoveries(QA_SEED,&w,&p,&extras,&[],&Weather::new(QA_SEED),None,&progress).unwrap();
        assert_eq!(save::save_version_of(&base),Some(save::SAVE_VERSION_DISCOVERY));
        let wrapped=seal(&base,&created).unwrap();let got=open(&wrapped).unwrap();assert_eq!(got.base,base);
        let game=save::game_from_bytes(&got.base).unwrap();
        assert_eq!(game.recipe_discovery,progress);assert_eq!(game.world.get_block(control),block::STONE);assert_eq!(got.created[0].id(),301);
        assert_eq!(seal(&got.base,&got.created).unwrap(),wrapped);
        println!("GOLEM_NATIVE_MODERN_BASE_OK discovery_v34=1 construction=1 bytes_exact=1 origin_preserved=1");
    }

}
