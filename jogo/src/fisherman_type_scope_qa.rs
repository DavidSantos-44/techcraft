//! Private QA: evidenced birth type and only representable boat listing.
//! No normal profession, fake Farmer, trade transaction or DVXL.
use super::*;
use crate::{biome::{biome_at,Biome},dimension::Dimension,launch_root,
    math::{IVec3,Vec3},mobs::{Mob,MobKind},updater::sha256_hex,world::World};

fn proven_type(b:Biome)->Option<VillagerType>{
    use Biome::*;
    Some(match b{
        Plains|Forest|DarkForest=>VillagerType::Plains,
        Desert=>VillagerType::Desert,SnowyTaiga=>VillagerType::Snow,
        Jungle=>VillagerType::Jungle,Savanna=>VillagerType::Savanna,
        Ocean|DeepOcean|Beach|River|Lake|Mountains|PaleGarden=>return None,
    })
}
#[test]
fn fisherman_type_qa_positive_biome_and_rod_limitations(){
    use Biome::*;
    for (b,t) in [(Plains,VillagerType::Plains),(Forest,VillagerType::Plains),(DarkForest,VillagerType::Plains),
        (Desert,VillagerType::Desert),(SnowyTaiga,VillagerType::Snow),(Jungle,VillagerType::Jungle),(Savanna,VillagerType::Savanna)]{
        assert_eq!(proven_type(b),Some(t));
    }
    for b in [Ocean,DeepOcean,Beach,River,Lake,Mountains,PaleGarden]{assert_eq!(proven_type(b),None);}
    let registry=ItemRegistry::new();let rod=ItemStack::new(&registry,ITEM_FISHING_ROD,1);
    assert_eq!(rod.durability,Some(64));
    assert!(!crate::enchant::can_enchant(rod,crate::enchant::Enchantment::Unbreaking,&registry));
    for ty in VillagerType::ALL{assert_eq!(resolve(CATALOG[8],ty),Err(Blocked::EnchantMetadata));}
    println!("FISHERMAN_TYPE_QA_MAP_OK admitted=7 ambiguous=7 snowy_taiga_snow=1 rod_durability=64 missing_rod_enchants=2 ordinary_rod_enchant_refused=1 no_native_activation=1");
}

// Use actual launcher validation in a separate test process; the
// test-only fixture represents command-spawn, not village structure or
// reproduction. Scope is single non-Astra QA T root, never normal.
#[cfg(not(any(feature="qa-camaras",feature="qa-cidade-ancestral")))]
mod process_scope{
    use super::*;
    use std::{path::{Path,PathBuf},process::Command,fs};
    const SEED:u64=7391;
    const MOB:u64=9301;
    const CHILD:&str="TECHCRAFT_FISHERMAN_FIXTURE_CHILD";
    const SLUG:&str="qa-fisherman-proven-type";
    const RECORD:&str="selection.qa";
    const MARKER:&str="fisherman-origin.qa";
    const SOURCE:&str="02b7a8950fce1411f08af877cd19671e5836a5a0";
    fn find(b:Biome)->IVec3{
        for x in (-4096..=4096).step_by(128){for z in (-4096..=4096).step_by(128){
            if biome_at(SEED,x,z)==b{return IVec3::new(x,160,z);}
        }}
        panic!("fixed seed did not supply explicit biome fixture");
    }
    fn make_mob(origin:IVec3)->Mob{
        let mut mob=Mob::new(MobKind::Villager,Vec3::new(origin.x as f32+0.5,origin.y as f32,origin.z as f32+0.5),MOB);
        mob.id=MOB;
        mob.villager=Some(crate::village::VillagerData::new(None,origin,origin,origin,origin));mob
    }
    fn record_marker(seed:u64,id:u64,origin:IVec3,ty:VillagerType,bytes:&[u8])->String{
        format!("FISHERMAN PRIVATE QA ORIGIN\nseed={seed}\nmob={id}\nspawn={},{},{}\nreason=command-fixture\ntype={}\nrecord_sha256={}\n",
            origin.x,origin.y,origin.z,ty.label(),sha256_hex(bytes))
    }
    fn real(path:&Path,directory:bool)->Option<()>{
        let m=fs::symlink_metadata(path).ok()?;
        if m.file_type().is_symlink(){return None;}
        #[cfg(windows)]{use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return None;}}
        if directory!=m.is_dir()||(!directory&&!m.is_file())||path.canonicalize().ok()?.as_path()!=path{return None;}
        Some(())
    }
    fn bounded_read(path:&Path,max:u64)->Option<Vec<u8>>{
        real(path,false)?;
        if fs::metadata(path).ok()?.len()>max{return None;}
        let data=fs::read(path).ok()?;(data.len() as u64<=max).then_some(data)
    }
    fn load_verified(root:&Path,world:&World,mob:&Mob,spawn:IVec3)->Option<Selection>{
        if launch_root::authenticated_general_root("T")?!=root||world.dimension!=Dimension::Overworld
            ||mob.kind!=MobKind::Villager||mob.villager.as_ref()?.profession.is_some(){return None;}
        let scene=root.join("mundos").join(SLUG);real(&root.join("mundos"),true)?;real(&scene,true)?;
        let ty=proven_type(biome_at(world.seed,spawn.x,spawn.z))?;
        let bytes=bounded_read(&scene.join(RECORD),1024)?;
        let marker=bounded_read(&scene.join(MARKER),1024)?;
        if marker!=record_marker(world.seed,mob.id,spawn,ty,&bytes).as_bytes(){return None;}
        let s=Selection::decode(&bytes,mob.id)?;
        if s.ty!=ty||s.level!=5{return None;}
        Some(s)
    }
    fn selection_fixture(ty:VillagerType)->Selection{
        let mut s=Selection::new(MOB,ty).unwrap();
        for draws in [&[0,0][..],&[0,0][..],&[1,0][..],&[0][..],&[1,0][..]]{s.add_level(draws).unwrap();}
        assert_eq!(s.rows[4].candidate.key,"enchanted_rod");assert_eq!(s.rows[7].candidate.key,"boat_by_type");s
    }
    #[test]
    fn fisherman_type_scope_child(){
        let Ok(mode)=std::env::var(CHILD)else{return;};
        let binding=launch_root::select_process().unwrap();
        launch_root::install_process_binding(&binding).unwrap();
        let root=std::env::current_dir().unwrap().canonicalize().unwrap();
        let spawn=find(Biome::Plains);let world=World::new(SEED);let mut mob=make_mob(spawn);
        if mode=="normal"{assert!(load_verified(&root,&world,&mob,spawn).is_none());println!("FISHERMAN_TYPE_NORMAL_REFUSED");return;}
        assert_eq!(mode,"T");assert_eq!(binding.mode(),"T");
        let initial=load_verified(&root,&world,&mob,spawn).unwrap();
        assert_eq!(initial.ty,VillagerType::Plains);
        let offer=resolve(initial.rows[7].candidate,initial.ty).unwrap();
        assert_eq!((offer.cost_item,offer.cost_count,offer.result_item,offer.result_count,offer.max_uses,offer.xp),
            (ITEM_OAK_BOAT,1,ITEM_EMERALD,1,12,30));
        let reg=ItemRegistry::new();let cost=ItemStack::new(&reg,offer.cost_item,offer.cost_count);
        let result=ItemStack::new(&reg,offer.result_item,offer.result_count);
        assert!(crate::item::persistable_stack(cost,&reg)&&crate::item::persistable_stack(result,&reg));
        assert_eq!(reg.max_stack(cost.item),1);
        assert_eq!(resolve(initial.rows[4].candidate,initial.ty),Err(Blocked::EnchantMetadata));
        let moved=find(Biome::Desert);assert_ne!(spawn,moved);
        mob.pos=Vec3::new(moved.x as f32+0.5,moved.y as f32,moved.z as f32+0.5);
        assert_eq!(proven_type(biome_at(world.seed,moved.x,moved.z)),Some(VillagerType::Desert));
        assert_eq!(load_verified(&root,&world,&mob,spawn),Some(initial.clone()));
        assert!(load_verified(&root,&world,&mob,moved).is_none());
        assert!(load_verified(&root,&World::new(SEED+1),&mob,spawn).is_none());
        mob.id=MOB+1;assert!(load_verified(&root,&world,&mob,spawn).is_none());mob.id=MOB;
        assert!(load_verified(root.parent().unwrap(),&world,&mob,spawn).is_none());
        let scene=root.join("mundos").join(SLUG);
        let initial_bytes=fs::read(scene.join(RECORD)).unwrap();let initial_marker=fs::read(scene.join(MARKER)).unwrap();
        let forged=selection_fixture(VillagerType::Desert).encode().unwrap();
        fs::write(scene.join(RECORD),&forged).unwrap();
        assert!(load_verified(&root,&world,&mob,spawn).is_none()); // digest
        fs::write(scene.join(MARKER),record_marker(SEED,MOB,spawn,VillagerType::Plains,&forged)).unwrap();
        assert!(load_verified(&root,&world,&mob,spawn).is_none()); // valid CRC+digest, wrong birth type
        fs::write(scene.join(RECORD),&initial_bytes).unwrap();
        fs::write(scene.join(MARKER),&initial_marker).unwrap();
        assert_eq!(load_verified(&root,&world,&mob,spawn),Some(initial));
        println!("FISHERMAN_TYPED_AUTH_CHILD_OK T=1 birth_proven=1 moved=1 oak_offer_exact=1 rod_blocked=1 wrong_seed=1 wrong_mob=1 wrong_root=1 wrong_spawn=1 wrong_digest=1 wrong_type_valid_crc=1 reopens=2");
    }
    fn run_child(exe:&Path,root:&Path,jar:&Path,mode:&str)->String{
        let mut cmd=Command::new(exe);
        cmd.current_dir(root).arg("--exact").arg("fisherman_selection_qa::type_scope_qa::process_scope::fisherman_type_scope_child")
            .arg("--nocapture").arg("--test-threads=1");
        for (k,_) in std::env::vars_os(){if k.to_string_lossy().starts_with("TECHCRAFT_"){cmd.env_remove(k);}}
        cmd.env(CHILD,mode).env("TECHCRAFT_UPDATE_URL","off");
        if mode=="T"{
            cmd.env(launch_root::MODE_ENV,"T").env(launch_root::ROOT_ENV,root)
                .env("TECHCRAFT_QA_END_NATIVO_ROOT",root).env("TECHCRAFT_QA_PHANTOM_ROOT",root)
                .env("TECHCRAFT_QA_PHANTOM_TIMING","1").env("TECHCRAFT_QA_PHANTOM_NATURAL","1")
                .env("TECHCRAFT_QA_ICONES","1").env("TECHCRAFT_JAVA_REF",jar);
        }
        let out=cmd.output().unwrap();
        let log=String::from_utf8_lossy(&out.stdout).into_owned();
        assert!(out.status.success(),"{log}\n{}",String::from_utf8_lossy(&out.stderr));log
    }
    #[test]
    fn fisherman_type_authenticated_private_carrier(){
        let package=std::env::temp_dir().join(format!("tc-fisherman-type-qa-{}",std::process::id()));
        fs::create_dir(&package).unwrap();
        struct Guard(PathBuf);impl Drop for Guard{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
        let _guard=Guard(package.clone());let package=package.canonicalize().unwrap();
        let root=package.join("qa-end-nativo");let scene=root.join("mundos").join(SLUG);fs::create_dir_all(&scene).unwrap();
        let exe=package.join("fisherman-qa-probe.exe");fs::copy(std::env::current_exe().unwrap(),&exe).unwrap();
        let exe_hash=sha256_hex(&fs::read(&exe).unwrap());
        fs::write(package.join("previa-manifesto.json"),format!("{{\"tipo\":\"previa-geral-23\",\"fonte\":\"{SOURCE}\",\"sha256\":\"{exe_hash}\"}}")).unwrap();
        fs::write(root.join("techcraft-geral-root.txt"),format!("TECHCRAFT GERAL ROOT 1\nmode=T\ntipo=previa-geral-23\nsource={SOURCE}\nexe_sha256={exe_hash}\nrelative=qa-end-nativo")).unwrap();
        fs::write(root.join("atualizador.txt"),b"off\n").unwrap();
        let jar=package.join("synthetic-launch-identity.jar");fs::write(&jar,b"QA launch identity only, no assets").unwrap();
        let spawn=find(Biome::Plains);let bytes=selection_fixture(VillagerType::Plains).encode().unwrap();
        let marker=record_marker(SEED,MOB,spawn,VillagerType::Plains,&bytes);
        fs::write(scene.join(RECORD),&bytes).unwrap();fs::write(scene.join(MARKER),&marker).unwrap();
        let normal=run_child(&exe,&root,&jar,"normal");assert!(normal.contains("FISHERMAN_TYPE_NORMAL_REFUSED"));
        let qa=run_child(&exe,&root,&jar,"T");assert!(qa.contains("FISHERMAN_TYPED_AUTH_CHILD_OK"));
        assert_eq!(fs::read(scene.join(RECORD)).unwrap(),bytes);assert_eq!(fs::read(scene.join(MARKER)).unwrap(),marker.as_bytes());
        assert!(!scene.join("mundo.dvxl").exists());
        println!("FISHERMAN_TYPED_AUTH_QA_OK actual_process_T=1 normal_refused=1 source_unchanged=2 typed_oak_only=1 no_dvxl=1 no_trade=1");
    }
}
