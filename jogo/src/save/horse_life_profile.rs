//! HLF1 native life/phenotype attributes augment only identified HOR1/2
//! records: no changed old record layout; old readers refuse new format.
use super::*;
use crate::{dimension::Dimension,horse::CAP,horse_breeding::{Archive,Record,Life,Phenotype,Attributes}};
pub(super) const VERSION:u32=u32::from_le_bytes(*b"HLF1");const FOOT:&[u8;4]=b"HLFF";
const ROW:usize=4+4+2+2+24;const MAX:usize=1+3*(1+8+4+ROW*CAP);
fn err()->SaveError{SaveError::CorruptChunk}
pub(super) fn wrap(mut base:Vec<u8>,world:&World,others:&[(&World,&SaveExtras<'_>)])->Vec<u8>{
    if base.is_empty(){return base;}
    let mut records:Vec<_>=std::iter::once(world).chain(others.iter().map(|(w,_)|*w))
        .filter_map(|w|w.horse_life_archive().map(|s|(w,s))).collect();
    if records.is_empty(){return base;}
    records.sort_by_key(|(w,_)|w.dimension.id());
    if records.len()>3||records.windows(2).any(|w|w[0].0.dimension==w[1].0.dimension)
        ||records.iter().any(|(w,s)|!s.valid(w.horse_records())){return Vec::new();}
    let Some(inner)=save_version_of(&base)else{return Vec::new();};if inner==VERSION||!supported_disk_version(inner){return Vec::new();}
    base.truncate(base.len()-4);let start=base.len();base.push(records.len()as u8);
    for(w,s)in records{
        base.push(w.dimension.id());base.extend(s.phase.to_le_bytes());base.extend((s.records.len()as u32).to_le_bytes());
        for r in &s.records{
            base.extend(r.id.to_le_bytes());base.extend(r.life.age.to_le_bytes());base.extend(r.life.love.to_le_bytes());
            base.extend([r.phenotype.color,r.phenotype.markings]);for v in [r.attributes.health,r.attributes.jump_strength,r.attributes.movement_speed]{base.extend(v.to_le_bytes());}
        }
    }
    base.extend(((base.len()-start)as u32).to_le_bytes());base.extend(inner.to_le_bytes());base.extend(FOOT);
    base[4..8].copy_from_slice(&VERSION.to_le_bytes());base.extend(crc32(&base).to_le_bytes());base
}
thread_local!{static READING:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}
pub(super) fn open(bytes:&[u8])->Result<SaveGame,SaveError>{
    if READING.with(|c|c.get())||bytes.len()<8+1+16||save_version_of(bytes)!=Some(VERSION){return Err(err());}
    let end=bytes.len()-4;if crc32(&bytes[..end]).to_le_bytes()!=bytes[end..]{return Err(SaveError::ChecksumMismatch);}
    let f=end-12;if &bytes[f+8..end]!=FOOT{return Err(err());}
    let n=u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;
    let inner=u32::from_le_bytes(bytes[f+4..f+8].try_into().unwrap());
    if n>MAX||inner==VERSION||!supported_disk_version(inner){return Err(err());}
    let start=f.checked_sub(n).filter(|&x|x>=8).ok_or_else(err)?;
    let mut r=Reader{data:&bytes[start..f],at:0};let count=r.u8()?;if !(1..=3).contains(&count){return Err(err());}
    let mut rows=Vec::with_capacity(count as usize);let mut prev=None;
    for _ in 0..count{
        let d=Dimension::from_id(r.u8()?).ok_or_else(err)?;
        if prev.is_some_and(|p|p>=d.id()){return Err(err());}prev=Some(d.id());
        let phase=f64::from_bits(r.u64()?);let n=r.u32()? as usize;
        if n==0||n>CAP{return Err(err());}let mut records=Vec::with_capacity(n);
        for _ in 0..n{
            let id=r.u32()?;let age=r.i32()?;let love=r.u16()?;let color=r.u8()?;let markings=r.u8()?;
            let health=f64::from_bits(r.u64()?);let jump_strength=f64::from_bits(r.u64()?);let movement_speed=f64::from_bits(r.u64()?);
            records.push(Record{id,life:Life{age,love},phenotype:Phenotype{color,markings},attributes:Attributes{health,jump_strength,movement_speed}});
        }
        rows.push((d,Archive{records,phase}));
    }
    if r.at!=r.data.len(){return Err(err());}
    let mut base=bytes[..start].to_vec();base[4..8].copy_from_slice(&inner.to_le_bytes());base.extend(crc32(&base).to_le_bytes());
    struct Reset;impl Drop for Reset{fn drop(&mut self){READING.with(|v|v.set(false));}}
    READING.with(|v|v.set(true));let _reset=Reset;
    let mut g=game_from_bytes(&base)?;
    if g.world.horse_life_archive().is_some()||g.others.iter().any(|d|d.world.horse_life_archive().is_some()){return Err(err());}
    for(d,s)in rows{
        let w=if g.world.dimension==d{&mut g.world}else{&mut g.others.iter_mut().find(|o|o.world.dimension==d).ok_or_else(err)?.world};
        if !w.set_horse_life_archive(Some(s)){return Err(err());}
    }
    g.versao=VERSION;Ok(g)
}
#[test]
fn horse_life_profile_exact_inner_baby_and_parent(){
    use crate::{horse::{HorseArmor,HorseRecord},math::Vec3};
    let mut w=World::new(73);let mut n=World::new_dimension(73,Dimension::Infernal);
    let h=|id,pos,tamed|HorseRecord{id,pos,yaw:0.,temper:3,tamed,saddled:false,health:20.,armor:None};
    let a=h(1,Vec3::new(3.,80.,3.),false);let mut b=h(2,Vec3::new(5.,80.,3.),true);b.armor=Some(HorseArmor::Iron);
    assert!(w.set_horse_records(&[a,b]));let c=h(3,Vec3::new(4.,80.,3.),true);assert!(n.set_horse_records(&[c]));
    let (f,c,t,e,an)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
    let ex=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&an,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let make=|w:&World,n:&World|game_to_bytes_dimensions(73,n,None,&ex,&[(w,&ex)]);
    let old=make(&w,&n);
    let native=|id,life|Record{id,life,phenotype:Phenotype{color:4,markings:3},attributes:Attributes{health:24.,jump_strength:0.71,movement_speed:0.21}};
    let a=Archive{records:vec![native(1,Life::baby()),native(2,Life{age:0,love:312})],phase:0.021};
    let b=Archive{records:vec![native(3,Life{age:6000,love:0})],phase:0.019};
    assert!(w.set_horse_life_archive(Some(a.clone()))&&n.set_horse_life_archive(Some(b.clone())));
    let bytes=make(&w,&n);assert_eq!(save_version_of(&bytes),Some(VERSION));
    let g=game_from_bytes(&bytes).unwrap();assert_eq!(g.world.horse_life_archive(),Some(&b));assert_eq!(g.others[0].world.horse_life_archive(),Some(&a));assert_eq!(make(&g.others[0].world,&g.world),bytes);
    let end=bytes.len()-4;let f=end-12;let len=u32::from_le_bytes(bytes[f..f+4].try_into().unwrap())as usize;let start=f-len;
    let inner=u32::from_le_bytes(bytes[f+4..f+8].try_into().unwrap());let mut bare=bytes[..start].to_vec();bare[4..8].copy_from_slice(&inner.to_le_bytes());bare.extend(crc32(&bare).to_le_bytes());assert_eq!(bare,old);
    let row=start+1+1+8+4;
    for(at,patch)in [(row,999u32.to_le_bytes().to_vec()),(row+4,(-24001i32).to_le_bytes().to_vec()),
        (row+8,1u16.to_le_bytes().to_vec()),(row+10,vec![7]),(row+12,1.0f64.to_le_bytes().to_vec()),
        (row+ROW,1u32.to_le_bytes().to_vec())]{
        let mut bad=bytes.clone();bad[at..at+patch.len()].copy_from_slice(&patch);let crc=crc32(&bad[..end]).to_le_bytes();bad[end..].copy_from_slice(&crc);assert!(game_from_bytes(&bad).is_err());
    }
    if let Some(path)=std::env::var_os("TECHCRAFT_HORSE_LIFE_WITNESS"){std::fs::write(path,&bytes).unwrap();}
    assert!(w.set_horse_life_archive(None)&&n.set_horse_life_archive(None));assert_eq!(make(&w,&n),old);
    println!("HORSE_LIFE_PROFILE_OK dims=2 child=1 parent=2 fractional=1 attrs=3 exact_inner=1 corrupt=6");
}

#[cfg(all(test,feature="qa-hay-interactions",feature="qa-native-world-clock",feature="visual-creeper-astra"))]
#[test]
fn horse_hay_mixed_archive_preserves_horse_clock_compost_brasa_and_physical_hay(){
    use crate::{horse::HorseRecord,item::{ItemRegistry,ItemStack},math::{Vec3,IVec3},block::COMPOSTER,composter::PlayerUse,native_world_clock::Clock};
    let mut w=World::new(73);let n=World::new_dimension(73,Dimension::Infernal);
    let h=HorseRecord{id:1,pos:Vec3::new(3.,80.,3.),yaw:0.,temper:3,tamed:false,saddled:false,health:20.,armor:None};
    assert!(w.set_horse_records(&[h]));
    let row=Record{id:1,life:Life::baby(),phenotype:Phenotype{color:4,markings:3},attributes:Attributes{health:24.,jump_strength:0.71,movement_speed:0.21}};
    let archive=Archive{records:vec![row],phase:0.021};assert!(w.set_horse_life_archive(Some(archive.clone())));
    let clock=Clock::from_parts(96_008,24_077,321_234_567,false).unwrap();w.native_clock=Some(clock);
    let bale=IVec3::new(5,90,5);w.set_block_quiet(bale,crate::hay_native::block(2));
    let comp=IVec3::new(7,90,7);w.set_block_quiet(comp,COMPOSTER);
    let reg=ItemRegistry::new();let mut stack=Some(ItemStack::new(&reg,crate::hay_native::ITEM,1));
    assert!(matches!(w.common_composter_use(comp,&mut stack,&reg,false,||panic!("first drew RNG")),PlayerUse::Success{raised:Some(true),..}));
    let mut creeper=Mob::new(MobKind::Creeper,Vec3::new(3.,88.,3.),701);creeper.creeper_charged=true;creeper.health=13.;
    let village=crate::village::VillageState::default();
    let (f,c,t,e,a)=(HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new(),HashMap::new());
    let empty=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:None,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    // Both old inner profile and new native outer witness are genuine.
    let mobs=[creeper];
    let encode=|w:&World,mobs:&[Mob]|{
        let ex=SaveExtras{furnaces:&f,chests:&c,button_timers:&t,enchanting:&e,anvils:&a,tech:None,village:Some(VillageSave{state:&village,mobs}),endgame:None,structures:None,brewing:None,wither:None,beacons:None};
        game_to_bytes_dimensions(73,&n,None,&empty,&[(w,&ex)])
    };
    let bytes=encode(&w,&mobs);assert_eq!(save_version_of(&bytes),Some(VERSION));
    let g=game_from_bytes(&bytes).unwrap();let ow=&g.others[0];
    assert_eq!(ow.world.dimension,Dimension::Overworld);
    assert_eq!(ow.world.horse_life_archive(),Some(&archive));assert_eq!(ow.world.native_clock,Some(clock));
    assert_eq!(ow.world.get_block(bale),crate::hay_native::block(2));assert_eq!(ow.world.common_composter_state(comp).unwrap().level(),1);
    assert_eq!(ow.village_mobs.len(),1);assert!(ow.village_mobs[0].creeper_charged);assert_eq!(ow.village_mobs[0].health,13.);
    assert_eq!(encode(&ow.world,&ow.village_mobs),bytes);
    if let Some(p)=std::env::var_os("TECHCRAFT_HORSE_HAY_MIXED_WITNESS"){std::fs::write(p,&bytes).unwrap();}
    println!("HORSE_HAY_ARCHIVE_OK HLF1=1 BRS1=1 NWC1=1 CMP1=1 axis=1 inactive=1 exact_reencode=1");
    #[cfg(feature="qa-slime-origin-native")]
    {
        use crate::{chunk::ChunkPos,slime_population::EngineOccupation};
        let history=EngineOccupation::restore(clock,true,clock.simulated_ticks(),&[(ChunkPos::new(0,0),197)]).unwrap();
        w.engine_occupation=Some(history.clone());
        let mut slime=Mob::new_slime(MobKind::Slime,Vec3::new(10.,88.,3.),807,2).unwrap();slime.positive_ordinary_spawn();
        let records=crate::slime::snapshot(&[slime]);assert!(w.set_slime_records(&records));
        let mixed=encode(&w,&mobs);assert_eq!(save_version_of(&mixed),Some(VERSION));
        let g=game_from_bytes(&mixed).unwrap();let ow=&g.others[0];
        assert_eq!(ow.world.horse_life_archive(),Some(&archive));assert_eq!(ow.world.native_clock,Some(clock));
        assert_eq!(ow.world.engine_occupation,Some(history));assert_eq!(ow.world.slime_records(),records);
        assert_eq!(ow.world.get_block(bale),crate::hay_native::block(2));assert_eq!(ow.world.common_composter_state(comp).unwrap().level(),1);
        assert!(ow.village_mobs[0].creeper_charged);assert_eq!(encode(&ow.world,&ow.village_mobs),mixed);
        #[cfg(feature="qa-pearl-end-transit-native")]
        {
            use crate::{endermite_ordinary,pearl_ordinary_core::{Collection,Snapshot,Row,Clock as PearlClock},pearl_kinematics::Flight};
            let body=Mob::new(MobKind::Endermite,Vec3::new(11.,88.,3.),909);
            let mites=endermite_ordinary::snapshot(&[body]);assert!(w.set_ordinary_endermite_records(&mites));
            let row=Row{id:7,flight:Flight::new([5.5,92.2,4.5],[1.1,-0.035,0.02]).unwrap()};
            let mut flights=Collection::default();assert!(flights.insert_global(Dimension::Overworld,row,0));
            let pearl=Snapshot{flights,clock:PearlClock::restore(0.012).unwrap()};assert!(w.set_native_pearl_archive(Some(pearl.clone())));
            let all=encode(&w,&mobs);assert_eq!(save_version_of(&all),Some(u32::from_le_bytes(*b"PXT1")));
            let g=game_from_bytes(&all).unwrap();let ow=&g.others[0];
            assert_eq!(ow.world.horse_life_archive(),Some(&archive));assert_eq!(ow.world.native_clock,Some(clock));
            assert_eq!(ow.world.engine_occupation,w.engine_occupation);assert_eq!(ow.world.slime_records(),records);
            assert_eq!(ow.world.ordinary_endermite_records(),&mites);assert_eq!(ow.world.native_pearl_archive(),Some(&pearl));
            assert_eq!(ow.world.get_block(bale),crate::hay_native::block(2));assert_eq!(ow.world.common_composter_state(comp).unwrap().level(),1);
            assert!(ow.village_mobs[0].creeper_charged);assert_eq!(encode(&ow.world,&ow.village_mobs),all);
            #[cfg(feature="qa-creeper-archive-native")]{
                let mut native=Mob::new(MobKind::Creeper,Vec3::new(4.,91.,5.),1709);
                let mut rng=crate::slime_spawn::SchedulerRandom::direct_reference_seed(7);
                assert!(crate::creeper_finalize::apply(&mut native,&mut rng));native.positive_ordinary_spawn();native.creeper_charged=true;
                let bodies=[mobs[0],native];let with_native=encode(&w,&bodies);
                assert_eq!(save_version_of(&with_native),Some(u32::from_le_bytes(*b"PXT1")));
                let g=game_from_bytes(&with_native).unwrap();let ow=&g.others[0];
                assert_eq!(ow.village_mobs.len(),2);
                let found=ow.village_mobs.iter().find(|m|crate::creeper_native_archive::confirmed(m)).unwrap();
                assert!(found.creeper_charged);assert_eq!(found.native_creeper_traits(),native.native_creeper_traits());
                assert_eq!(ow.world.horse_life_archive(),Some(&archive));assert_eq!(ow.world.native_clock,Some(clock));
                assert_eq!(ow.world.engine_occupation,w.engine_occupation);assert_eq!(ow.world.slime_records(),records);
                assert_eq!(ow.world.ordinary_endermite_records(),&mites);assert_eq!(ow.world.native_pearl_archive(),Some(&pearl));
                assert_eq!(encode(&ow.world,&ow.village_mobs),with_native);assert_eq!(encode(&w,&mobs),all);
                if let Some(p)=std::env::var_os("TECHCRAFT_CREEPER_COHORT_WITNESS"){std::fs::write(p,&with_native).unwrap();}
                println!("CREEPER_NATIVE_COHORT_OK NCR1=1 PXT1=1 PON1=1 EMD1=1 HLF1=1 BRS1=1 SOP1=1 OCC1=1 NWC1=1 CMP1=1 prior_exact=1");
                #[cfg(feature="qa-creeper-ignite-archive")] {
                    let mut lit=native;assert!(lit.ignite_native_creeper());assert_eq!(lit.native_creeper_fuse_probe(),1);
                    let with_latch=encode(&w,&[mobs[0],lit]);
                    assert_eq!(save_version_of(&with_latch),Some(u32::from_le_bytes(*b"PXT1")));
                    let g=game_from_bytes(&with_latch).unwrap();let ow=&g.others[0];
                    let found=ow.village_mobs.iter().find(|m|crate::creeper_native_archive::confirmed(m)).unwrap();
                    assert!(found.native_creeper_fuse_state().unwrap().ignited);
                    assert_eq!(ow.world.native_pearl_archive(),Some(&pearl));assert_eq!(ow.world.ordinary_endermite_records(),&mites);
                    assert_eq!(ow.world.horse_life_archive(),Some(&archive));assert_eq!(ow.world.engine_occupation,w.engine_occupation);
                    assert_eq!(encode(&ow.world,&ow.village_mobs),with_latch);assert_eq!(encode(&w,&bodies),with_native);
                    println!("CREEPER_IGNITION_COHORT_OK NCI1=1 NCR1=1 PXT1=1 PON1=1 EMD1=1 HLF1=1 BRS1=1 SOP1=1 OCC1=1 NWC1=1 CMP1=1 prior_exact=1");
                }

            }
            assert!(w.set_native_pearl_archive(None));assert!(w.set_ordinary_endermite_records(&[]));assert_eq!(encode(&w,&mobs),mixed);
            if let Some(p)=std::env::var_os("TECHCRAFT_G57_PEARL_MIXED_WITNESS"){std::fs::write(p,&all).unwrap();}
            println!("HORSE_SLIME_PEARL_COHORT_ARCHIVE_OK PXT1=1 PON1=1 EMD1=1 HLF1=1 BRS1=1 SOP1=1 OCC1=1 NWC1=1 CMP1=1 prior_exact=1 reencode=1");
        }
        w.engine_occupation=None;assert!(w.set_slime_records(&[]));assert_eq!(encode(&w,&mobs),bytes);
        if let Some(p)=std::env::var_os("TECHCRAFT_G57_MIXED_WITNESS"){std::fs::write(p,&mixed).unwrap();}
        println!("HORSE_SLIME_COHORT_ARCHIVE_OK HLF1=1 BRS1=1 SOP1=1 OCC1=1 NWC1=1 CMP1=1 exact_g56_without_new=1 mixed_reencode=1");
    }
}
