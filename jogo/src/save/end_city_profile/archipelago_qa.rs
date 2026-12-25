//! Explicitly test-only archive; not a normal-world save or a menu path.
//! One envelope binds the immutable EAP1 terrain plan and native game state.
//! Reopening never substitutes a legacy plan and a stale session cannot
//! overwrite a different archive. The test fixture owns the directory.
use super::{CityProfileError,Result,EndCityWorkerPlan,Dimension,SaveGame,fs,Path,PathBuf,Arc,crc32,game_from_bytes,OpenOptions,Write};
use crate::updater::Sha256;
use std::io::Read;
const MAGIC:[u8;4]=*b"EAW1";
const MAX_PLAN:usize=2*1024*1024;
const MAX_INNER:usize=128*1024*1024;
const FILE:&str="archipelago.eaw";
const TEMP:&str="archipelago.eaw.tmp";

fn pack(inner:&[u8],plan:&[u8])->Result<Vec<u8>>{
    if !(20..=MAX_PLAN).contains(&plan.len())||inner.is_empty()||inner.len()>MAX_INNER{return Err(CityProfileError::ProfileChanged);}
    let mut bytes=Vec::with_capacity(16+inner.len()+plan.len());
    bytes.extend(MAGIC);bytes.extend((plan.len()as u32).to_le_bytes());bytes.extend((inner.len()as u32).to_le_bytes());
    bytes.extend(plan);bytes.extend(inner);bytes.extend(crc32(&bytes).to_le_bytes());
    Ok(bytes)
}
fn unpack(bytes:&[u8])->Result<(&[u8],&[u8])>{
    if bytes.len()<16||bytes[..4]!=MAGIC{return Err(CityProfileError::ProfileChanged);}
    let p=u32::from_le_bytes(bytes[4..8].try_into().unwrap())as usize;
    let i=u32::from_le_bytes(bytes[8..12].try_into().unwrap())as usize;
    if !(20..=MAX_PLAN).contains(&p)||i==0||i>MAX_INNER||bytes.len()!=16+p+i{return Err(CityProfileError::ProfileChanged);}
    let end=bytes.len()-4;
    if bytes[end..]!=crc32(&bytes[..end]).to_le_bytes(){return Err(CityProfileError::ProfileChanged);}
    Ok((&bytes[12+p..end],&bytes[12..12+p]))
}
fn bind(game:&mut SaveGame,plan:&Arc<EndCityWorkerPlan>)->Result<()>{
    if game.world.dimension==Dimension::Final{
        if !game.world.bind_end_city_plan(Arc::clone(plan)){return Err(CityProfileError::ProfileChanged);}
        for at in plan.sentry_chunks(){plan.install_sentries_on_arrival(at,&game.world,&mut game.endgame);}
    }
    for other in &mut game.others{
        if other.world.dimension==Dimension::Final{
            if !other.world.bind_end_city_plan(Arc::clone(plan)){return Err(CityProfileError::ProfileChanged);}
            for at in plan.sentry_chunks(){plan.install_sentries_on_arrival(at,&other.world,&mut other.endgame);}
        }
    }
    Ok(())
}

fn digest(bytes:&[u8])->[u8;32]{let mut sha=Sha256::new();sha.update(bytes);sha.finalize()}
fn file_digest(path:&Path,size:u64)->Result<[u8;32]>{
    let meta=fs::symlink_metadata(path)?;
    if !meta.file_type().is_file()||meta.len()!=size{return Err(CityProfileError::ProfileChanged);}
    let mut f=fs::File::open(path)?;let mut sha=Sha256::new();let mut buf=[0u8;16384];let mut total=0u64;
    loop{let n=f.read(&mut buf)?;if n==0{break;}total+=n as u64;if total>size{return Err(CityProfileError::ProfileChanged);}sha.update(&buf[..n]);}
    if total!=size{return Err(CityProfileError::ProfileChanged);}
    Ok(sha.finalize())
}

pub(crate) struct Session{
    dir:PathBuf,
    base:u64,
    plan:Arc<EndCityWorkerPlan>,
    encoded:Vec<u8>,
    archive_len:u64,
    archive_sha:[u8;32],
}
impl Session{
    /// Creates only a new disposable directory, never adopts a save.
    pub(crate) fn create(dir:&Path,inner:&[u8],plan:&EndCityWorkerPlan)->Result<Self>{
        let mut game=game_from_bytes(inner)?;
        let encoded=plan.to_archipelago_bytes()?;
        let plan=Arc::new(EndCityWorkerPlan::from_archipelago_bytes(&encoded,Dimension::Final.seed_for(game.base_seed))?);
        bind(&mut game,&plan)?;
        let archive=pack(inner,&encoded)?;
        fs::create_dir(dir)?;
        let dir=dir.canonicalize()?;
        let target=dir.join(FILE);let temp=dir.join(TEMP);
        let result=(||->Result<()>{
            let mut file=OpenOptions::new().create_new(true).write(true).open(&temp)?;
            file.write_all(&archive)?;file.sync_all()?;drop(file);
            fs::hard_link(&temp,&target)?;Ok(())
        })();
        let _=fs::remove_file(&temp);
        if let Err(e)=result{let _=fs::remove_dir(&dir);return Err(e);}
        Ok(Self{dir,base:game.base_seed,plan,encoded,archive_len:archive.len()as u64,archive_sha:digest(&archive)})
    }
    pub(crate) fn open(dir:&Path)->Result<(Self,SaveGame)>{
        let dir=dir.canonicalize()?;
        let path=dir.join(FILE);
        let meta=fs::symlink_metadata(&path)?;
        if !meta.file_type().is_file()||meta.len()>((16+MAX_PLAN+MAX_INNER)as u64){return Err(CityProfileError::ProfileChanged);}
        let archive=fs::read(&path)?;
        let (inner,encoded)=unpack(&archive)?;
        let mut game=game_from_bytes(inner)?;
        let plan=Arc::new(EndCityWorkerPlan::from_archipelago_bytes(encoded,Dimension::Final.seed_for(game.base_seed))?);
        bind(&mut game,&plan)?;
        let encoded=encoded.to_vec();
        Ok((Self{dir,base:game.base_seed,plan,encoded,archive_len:archive.len()as u64,archive_sha:digest(&archive)},game))
    }
    pub(crate) fn plan(&self)->Arc<EndCityWorkerPlan>{Arc::clone(&self.plan)}
    pub(crate) fn save(&mut self,inner:&[u8])->Result<()>{
        let mut game=game_from_bytes(inner)?;
        if game.base_seed!=self.base{return Err(CityProfileError::ProfileChanged);}
        bind(&mut game,&self.plan)?;
        let bytes=pack(inner,&self.encoded)?;
        let target=self.dir.join(FILE);let temp=self.dir.join(TEMP);
        let mut file=OpenOptions::new().create_new(true).write(true).open(&temp)?;
        let result=(||->Result<()>{
            if file_digest(&target,self.archive_len)?!=self.archive_sha{return Err(CityProfileError::ProfileChanged);}
            file.write_all(&bytes)?;file.sync_all()?;Ok(())
        })();
        drop(file);
        let result=result.and_then(|()|fs::rename(&temp,&target).map_err(Into::into));
        if result.is_err(){let _=fs::remove_file(&temp);return result;}
        self.archive_len=bytes.len()as u64;self.archive_sha=digest(&bytes);
        Ok(())
    }
    pub(crate) fn path(&self)->PathBuf{self.dir.join(FILE)}
}
