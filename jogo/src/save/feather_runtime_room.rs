//! Authenticated disposable T Feather room; single atomic private file.
//! Not a DVXL version or common item schema. Real executable QA only.
use super::*;
use crate::{item::{ItemComponents,ItemRegistry,ItemStack},updater::sha256_hex};
use std::{collections::BTreeMap,fs,io::Write,path::{Path,PathBuf}};

pub(crate) const SLUG:&str="qa-feather-falling";
pub(crate) const SEED:u64=291211;
const ROOT_MARKER:&str="qa-feather-root.txt";
const ROOM_MARKER:&str="qa-feather-room.txt";
const ROOT_MAGIC:&[u8]=b"TECHCRAFT QA FEATHER ROOT 1\n";
const ROOM_MAGIC:&[u8]=b"TECHCRAFT QA FEATHER ROOM 1\nseed=291211\n";
const MARK:[(IVec3,crate::block::BlockId);3]=[
    (IVec3::new(1,159,1),crate::block::GOLD_BLOCK),
    (IVec3::new(2,159,1),crate::block::EMERALD_BLOCK),
    (IVec3::new(3,159,1),crate::block::DIAMOND_BLOCK)];
pub(crate) fn scope_world(w:&World)->bool{
    w.seed==SEED&&w.dimension==Dimension::Overworld&&MARK.iter().all(|&(p,b)|w.is_resident(p)&&w.get_block(p)==b)
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) enum Room { Feather, #[cfg(feature="qa-rod-runtime-room")] Rod }
impl Room {
    pub(crate) fn seed(self)->u64{match self{Self::Feather=>SEED,#[cfg(feature="qa-rod-runtime-room")] Self::Rod=>291212}}
    pub(crate) fn slug(self)->&'static str{match self{Self::Feather=>SLUG,#[cfg(feature="qa-rod-runtime-room")] Self::Rod=>"qa-rod-fishing"}}
    fn root_marker(self)->(&'static str,&'static [u8]){match self{Self::Feather=>(ROOT_MARKER,ROOT_MAGIC),#[cfg(feature="qa-rod-runtime-room")] Self::Rod=>("qa-rod-root.txt",b"TECHCRAFT QA ROD ROOT 1\n")}}
    fn world_marker(self)->(&'static str,&'static [u8]){match self{Self::Feather=>(ROOM_MARKER,ROOM_MAGIC),#[cfg(feature="qa-rod-runtime-room")] Self::Rod=>("qa-rod-room.txt",b"TECHCRAFT QA ROD ROOM 1\nseed=291212\n")}}
    fn manifest(self)->&'static str{match self{Self::Feather=>"qa-feather-copy-manifest.json",#[cfg(feature="qa-rod-runtime-room")] Self::Rod=>"qa-rod-copy-manifest.json"}}
    fn root(self)->Option<&'static Path>{match self{
        Self::Feather=>crate::launch_root::authenticated_feather_root(),
        #[cfg(feature="qa-rod-runtime-room")]Self::Rod=>crate::launch_root::authenticated_rod_root()
    }}
    pub(crate) fn world(self,w:&World)->bool{
        if w.seed!=self.seed()||w.dimension!=Dimension::Overworld{return false;}
        match self{Self::Feather=>scope_world(w),
            #[cfg(feature="qa-rod-runtime-room")]Self::Rod=>[
                (IVec3::new(1,158,1),crate::block::GOLD_BLOCK),(IVec3::new(2,158,1),crate::block::EMERALD_BLOCK),
                (IVec3::new(3,158,1),crate::block::DIAMOND_BLOCK)].iter().all(|&(p,b)|w.is_resident(p)&&w.get_block(p)==b)}
    }
    pub(crate) fn restore(self,core:ItemStack,b:[u8;4],items:&ItemRegistry)->Option<ItemStack>{
        match self{Self::Feather=>ItemComponents::restore_feather(core,b,items),
            #[cfg(feature="qa-rod-runtime-room")]Self::Rod=>ItemComponents::restore_rod(core,b,items)}
    }
    pub(crate) fn permits_equipment(self)->bool{self==Self::Feather}
}
fn marker(path:&Path,bytes:&[u8])->bool{
    real(path,false)&&fs::metadata(path).is_ok_and(|m|m.len()==bytes.len() as u64)
        &&fs::read(path).ok().as_deref()==Some(bytes)
}
const MAGIC:&[u8;4]=b"ICM1";
const MAX_BYTES:usize=128*1024*1024;
const MAX_ROWS:usize=1024;

fn real(path:&Path,dir:bool)->bool{
    let Ok(m)=path.symlink_metadata()else{return false;};
    #[cfg(windows)] {use std::os::windows::fs::MetadataExt;if m.file_attributes()&0x400!=0{return false;}}
    !m.file_type().is_symlink()&&if dir{m.is_dir()}else{m.is_file()}
}
fn authorized_path(path:&Path,room:Room)->Option<PathBuf>{
    let root=room.root()?;
    let worlds=root.join("mundos");let scene=worlds.join(room.slug());
    let expected=scene.join(crate::shell::WORLD_SAVE_FILE);
    if !real(root,true)||!real(&worlds,true)||!real(&scene,true)||!real(&expected,false)
        ||!real(path,false)||path.canonicalize().ok()?!=expected||expected.canonicalize().ok()?!=expected
        ||!marker(&root.join(room.root_marker().0),room.root_marker().1)||!marker(&scene.join(room.world_marker().0),room.world_marker().1){return None;}
    Some(expected)
}
fn bounded_read(path:&Path)->Option<Vec<u8>>{
    if !real(path,false)||fs::metadata(path).ok()?.len()>MAX_BYTES as u64{return None;}
    let b=fs::read(path).ok()?;(b.len()<=MAX_BYTES).then_some(b)
}
/// No public constructor. Captures old bytes' digest to refuse stale write.
pub(crate) struct Session{path:PathBuf,old_hash:String,room:Room}
impl Session{
    pub(crate) fn authorize(path:&Path)->Option<Self>{
        let room=Self::room(path)?;let path=authorized_path(path,room)?;let old=bounded_read(&path)?;
        Some(Self{path,old_hash:sha256_hex(&old),room})
    }
    pub(crate) fn matches(&self,path:&Path)->bool{authorized_path(path,self.room).as_ref()==Some(&self.path)}
    pub(crate) fn room(path:&Path)->Option<Room>{
        if authorized_path(path,Room::Feather).is_some(){return Some(Room::Feather);}
        #[cfg(feature="qa-rod-runtime-room")]
        if authorized_path(path,Room::Rod).is_some(){return Some(Room::Rod);}
        None
    }
    pub(crate) fn scope_authorized(path:&Path)->bool{Self::room(path).is_some()}
    pub(crate) fn open(path:&Path,items:&ItemRegistry)->Result<SaveGame,SaveError>{
        let session=Self::authorize(path).ok_or(SaveError::CorruptChunk)?;
        let bytes=bounded_read(&session.path).ok_or(SaveError::CorruptChunk)?;
        let (_,game)=decode_room(&bytes,items,session.room)?;Ok(game)
    }
    pub(crate) fn is_file(path:&Path)->bool{
        use std::io::Read;
        Self::room(path).and_then(|r|authorized_path(path,r)).and_then(|p|fs::File::open(p).ok()).is_some_and(|mut f|{
            let mut b=[0u8;4];f.read_exact(&mut b).is_ok()&&&b==MAGIC
        })
    }
}

#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord)]
pub(crate) enum Key{
    Inventory(u16), Chest{dim:u8,pos:[i32;3],slot:u8},
    Drop{dim:u8,row:u16}, Machine{dim:u8,pos:[i32;3],slot:u8},
    Equipment{slot:u8},
}
impl Key{
    fn write(self,out:&mut Vec<u8>){
        match self{
            Self::Inventory(i)=>{out.push(0);out.extend(i.to_le_bytes());}
            Self::Chest{dim,pos,slot}|Self::Machine{dim,pos,slot}=>{
                out.extend([if matches!(self,Self::Chest{..}){1}else{3},dim]);
                for n in pos{out.extend(n.to_le_bytes());}out.push(slot);
            }
            Self::Drop{dim,row}=>{out.extend([2,dim]);out.extend(row.to_le_bytes());}
                    Self::Equipment{slot}=>out.extend([4,slot]),
        }
    }
    fn read(r:&mut Reader<'_>)->Result<Self,SaveError>{
        let tag=r.u8()?;Ok(match tag{
            0=>Self::Inventory(r.u16()?),
            1|3=>{let dim=r.u8()?;let pos=[r.i32()?,r.i32()?,r.i32()?];let slot=r.u8()?;
                if tag==1{Self::Chest{dim,pos,slot}}else{Self::Machine{dim,pos,slot}}}
            2=>Self::Drop{dim:r.u8()?,row:r.u16()?},
                    4=>Self::Equipment{slot:r.u8()?},
            _=>return Err(SaveError::CorruptChunk),
        })
    }
}
pub(crate) type Rows=BTreeMap<Key,ItemStack>;
fn canonical(core:ItemStack)->Vec<u8>{let mut bytes=Vec::new();write_slot(&mut bytes,Some(core));bytes}
fn core(stack:ItemStack)->ItemStack{ItemStack{components:ItemComponents::EMPTY,..stack}}
fn target<'a>(game:&'a mut SaveGame,key:Key,room:Room)->Option<&'a mut ItemStack>{
    // This first scene only certifies Overworld. Other dimensions explicitly fail closed.
    if game.base_seed!=room.seed()||!room.world(&game.world){return None;}
    let dim=game.dimension.id();
    match key{
        Key::Inventory(i)=>game.player.as_mut()?.survival.inventory.slots.get_mut(i as usize)?.as_mut(),
        Key::Chest{dim:d,pos:[x,y,z],slot} if d==dim=>{
            let p=IVec3::new(x,y,z);if !game.world.is_resident(p)||!(crate::block::is_chest(game.world.get_block(p))||crate::barrel::is_barrel(game.world.get_block(p))){return None;}
            game.chests.get_mut(&p)?.slots.get_mut(slot as usize)?.as_mut()
        },
        Key::Machine{dim:d,pos:[x,y,z],slot} if d==dim=>{
            let p=IVec3::new(x,y,z);if !game.world.is_resident(p)||crate::dispenser::state(game.world.get_block(p)).is_none(){return None;}
            game.world.dispensers.inventories.get_mut(&p)?.slots.get_mut(slot as usize)?.as_mut()
        },
        Key::Drop{dim:d,row} if d==dim=>Some(&mut game.world.feather_room_drop_rows_mut().get_mut(row as usize)?.stack),
            Key::Equipment{slot} if room.permits_equipment()&&slot==crate::item::ArmorSlot::Boots as u8=>
            game.player.as_mut()?.survival.armor.get_mut(slot as usize)?.as_mut(),
        _=>None,
    }
}
fn validate_rows(native:&[u8],rows:&Rows,items:&ItemRegistry,room:Room)->Result<SaveGame,SaveError>{
    if rows.len()>MAX_ROWS||native.len()>MAX_BYTES{return Err(SaveError::CorruptChunk);}
    let mut g=game_from_bytes(native)?;
    if g.base_seed!=room.seed()||!room.world(&g.world){return Err(SaveError::CorruptChunk);}
    for (&key,&stack) in rows{
        if stack.components.is_empty(){return Err(SaveError::CorruptChunk);}
            if matches!(key,Key::Equipment{..})&&stack.components.bytes()[0]!=1{return Err(SaveError::CorruptChunk);}
        let dest=target(&mut g,key,room).ok_or(SaveError::CorruptChunk)?;
        if *dest!=core(stack)||room.restore(*dest,stack.components.bytes(),items)!=Some(stack){return Err(SaveError::CorruptChunk);}
        *dest=stack;
    }
    Ok(g)
}
fn encode(native:&[u8],rows:&Rows,items:&ItemRegistry,room:Room)->Result<Vec<u8>,SaveError>{
    validate_rows(native,rows,items,room)?;
    let mut bytes=MAGIC.to_vec();bytes.extend((native.len() as u32).to_le_bytes());
    bytes.extend(sha256_hex(native).as_bytes());bytes.extend((rows.len() as u16).to_le_bytes());
    bytes.extend(native);
    for (&key,&stack) in rows{
        key.write(&mut bytes);
        let slot=canonical(core(stack));bytes.extend((slot.len()as u16).to_le_bytes());bytes.extend(slot);
        bytes.extend(stack.components.bytes());
    }
    let sum=crc32(&bytes);bytes.extend(sum.to_le_bytes());
    if bytes.len()>MAX_BYTES{return Err(SaveError::CorruptChunk);}Ok(bytes)
}
pub(crate) fn decode(bytes:&[u8],items:&ItemRegistry)->Result<(Vec<u8>,SaveGame),SaveError>{decode_room(bytes,items,Room::Feather)}
pub(crate) fn decode_room(bytes:&[u8],items:&ItemRegistry,room:Room)->Result<(Vec<u8>,SaveGame),SaveError>{
    if bytes.len()<4+4+64+2+4||bytes.len()>MAX_BYTES{return Err(SaveError::CorruptChunk);}
    let(body,tail)=bytes.split_at(bytes.len()-4);
    if crc32(body).to_le_bytes()!=tail{return Err(SaveError::ChecksumMismatch);}
    let mut r=Reader{data:body,at:0};
    if r.take(4)?!=MAGIC{return Err(SaveError::BadMagic);}
    let len=r.u32()? as usize;let hash=r.take(64)?;let n=r.u16()? as usize;
    if n>MAX_ROWS||len>MAX_BYTES{return Err(SaveError::CorruptChunk);}
    let native=r.take(len)?;
    if sha256_hex(native).as_bytes()!=hash{return Err(SaveError::CorruptChunk);}
    let mut rows=Rows::new();let mut prev=None;
    for _ in 0..n{
        let key=Key::read(&mut r)?;
        if prev.is_some_and(|p|p>=key){return Err(SaveError::CorruptChunk);}prev=Some(key);
        let count=r.u16()? as usize;if !(10..=265).contains(&count){return Err(SaveError::CorruptChunk);}
        let bytes=r.take(count)?;let mut slot=Reader{data:bytes,at:0};
        let plain=slot.slot(5)?.ok_or(SaveError::CorruptChunk)?;
        if slot.at!=bytes.len()||canonical(plain)!=bytes{return Err(SaveError::CorruptChunk);}
        let component:[u8;4]=r.take(4)?.try_into().map_err(|_|SaveError::CorruptChunk)?;
        let stack=room.restore(plain,component,items).ok_or(SaveError::CorruptChunk)?;
        if rows.insert(key,stack).is_some(){return Err(SaveError::CorruptChunk);}
    }
    if r.at!=body.len(){return Err(SaveError::CorruptChunk);}
    let game=validate_rows(native,&rows,items,room)?;
    if encode(native,&rows,items,room)?.as_slice()!=bytes{return Err(SaveError::CorruptChunk);}
    Ok((native.to_vec(),game))
}
/// Called only after the App removes supported components from all native
/// slots. The native writer's typed-claim guard is intact; this private function
/// holds the path-bound session and validates the legacy inner before write.
#[allow(clippy::too_many_arguments)]
pub(crate) fn write_projection(session:&Session,path:&Path,rows:&Rows,base_seed:u64,world:&World,
    player:&PlayerSave,extras:&SaveExtras,others:&[(&World,&SaveExtras)],weather:&Weather,progress:&DiscoverySave,
    items:&ItemRegistry)->Result<(),SaveError>{
    let room=session.room;
    if !session.matches(path)||base_seed!=room.seed()||!room.world(world){return Err(SaveError::CorruptChunk);}
    let old=bounded_read(&session.path).ok_or(SaveError::CorruptChunk)?;
    if sha256_hex(&old)!=session.old_hash{return Err(SaveError::CorruptChunk);}
    if old.starts_with(MAGIC){decode_room(&old,items,room)?;}else{
        let g=game_from_bytes(&old)?;if g.base_seed!=room.seed()||!room.world(&g.world){return Err(SaveError::CorruptChunk);}
    }
    let native=game_to_bytes_with_discoveries(base_seed,world,player,extras,others,weather,None,progress)?;
    let sealed=encode(&native,rows,items,room)?;
    let (inner,_)=decode_room(&sealed,items,room)?;if inner!=native||game_from_bytes(&sealed).is_ok(){return Err(SaveError::CorruptChunk);}
    let tmp=session.path.with_extension("icm1-tmp");
    let mut f=fs::OpenOptions::new().create_new(true).write(true).open(&tmp)?;
    let result=(||{
        f.write_all(&sealed)?;f.sync_all()?;drop(f);
        if !session.matches(path)||bounded_read(&session.path).is_none_or(|b|sha256_hex(&b)!=session.old_hash){
            return Err(SaveError::CorruptChunk);
        }
        fs::rename(&tmp,&session.path)?;Ok(())
    })();
    if result.is_err(){let _=fs::remove_file(&tmp);}result
}



fn create(path:&Path,bytes:&[u8])->std::io::Result<()>{
    let mut f=fs::OpenOptions::new().write(true).create_new(true).open(path)?;
    f.write_all(bytes)?;f.sync_all()
}
/// Standalone preparer only: requires a new absolute destination. No live
/// package, installed binding, inherited env or existing world is consulted.
pub(crate) fn prepare_fresh_stage(root:&Path)->Result<(),String>{prepare_fresh_stage_for(root,Room::Feather)}
pub(crate) fn prepare_fresh_stage_for(root:&Path,room:Room)->Result<(),String>{
    if !root.is_absolute()||root.symlink_metadata().is_ok()
        ||root.components().any(|c|matches!(c,std::path::Component::ParentDir|std::path::Component::CurDir))
        ||root.parent().is_none_or(|p|!real(p,true)){return Err("Fresh absolute QA stage required".into());}
    fs::create_dir(root).map_err(|e|e.to_string())?;
    let result=(||{fs::create_dir(root.join("mundos")).map_err(|e|e.to_string())?;prepare(root,room)})();
    if result.is_err(){let _=fs::remove_dir_all(root);}
    result
}
fn prepare(root:&Path,room:Room)->Result<(),String>{
    let worlds=root.join("mundos");let dir=worlds.join(room.slug());
    let manifest=root.join(room.manifest());
    let (root_marker,root_magic)=room.root_marker();let (world_marker,world_magic)=room.world_marker();
    if !real(root,true)||!real(&worlds,true)||[&dir,&root.join(root_marker),&manifest].into_iter().any(|p|p.symlink_metadata().is_ok()){
        return Err("Sala Queda suave já existe ou raiz inválida; nenhum save alterado".into());
    }
    let items=ItemRegistry::new();
    let (w,player,rows)=match room{
        Room::Feather=>{
    let mut w=World::new(SEED);
    w.insert_chunk(crate::chunk::Chunk::new(ChunkPos::new(0,0)));
    for x in 0..16{for z in 0..16{w.set_block_quiet(IVec3::new(x,160,z),crate::block::STONE);}}
    for (p,b) in MARK{w.set_block_quiet(p,b);}
    for y in 161..167{for z in 1..5{w.set_block_quiet(IVec3::new(8,y,z),crate::block::STONE);}}
    // Stair up to eight-block landing test, with separate wall/pearl lane.
    for step in 0..8{for z in 11..14{for y in 161..=161+step{w.set_block_quiet(IVec3::new(3+step,y,z),crate::block::STONE);}}}
    for x in 10..14{for z in 10..14{w.set_block_quiet(IVec3::new(x,168,z),crate::block::STONE);}}
    let p=Vec3::new(2.5,161.,2.5);let mut state=SurvivalState::new();state.mode=crate::survival::GameMode::Survival;state.hunger=17.;state.saturation=0.;
    let mut rows=Rows::new();
    for level in 1..=4u8{
        let mut b=ItemStack::new(&items,crate::item::ITEM_IRON_BOOTS,1);
        b.name=crate::item::ItemName::new(&format!("Queda suave {level}"));b.durability=Some(77);
        b.enchants.set(crate::enchant::Enchantment::Protection,1);
        b.enchants.set(crate::enchant::Enchantment::Unbreaking,2);
        let typed=ItemComponents::restore_feather(b,[1,level,0,0],&items).ok_or("Bota de fábrica inválida")?;
        let slot=(level-1)as usize;state.inventory.slots[slot]=Some(b);rows.insert(Key::Inventory(slot as u16),typed);
    }
    state.inventory.slots[4]=Some(ItemStack::new(&items,crate::item::ITEM_ENDER_PEARL,16));
    state.inventory.slots[5]=Some(ItemStack::new(&items,crate::item::ITEM_BREAD,32));
    let player=PlayerSave::new(p,-std::f32::consts::FRAC_PI_2,0.,p,state);
    (w,player,rows)
        },
        #[cfg(feature="qa-rod-runtime-room")]Room::Rod=>rod_fixture(&items)?,
    };
    let native=game_to_bytes(&w,Some(&player),&HashMap::new());
    let sealed=encode(&native,&rows,&items,room).map_err(|e|e.to_string())?;
    let (inner,_)=decode_room(&sealed,&items,room).map_err(|e|e.to_string())?;
    if inner!=native||game_from_bytes(&sealed).is_ok(){return Err("Codec Queda suave inválido".into());}
    fs::create_dir(&dir).map_err(|e|e.to_string())?;
    let mut root_created=false;let mut manifest_created=false;
    let result=(||->Result<(),String>{
        let save=dir.join(crate::shell::WORLD_SAVE_FILE);
        create(&save,&sealed).map_err(|e|e.to_string())?;
        let meta=match room{Room::Feather=>format!("# QA Feather room\nname=QA Queda suave I-IV\nseed={SEED}\nmode=survival\n"),#[cfg(feature="qa-rod-runtime-room")]Room::Rod=>format!("# QA Rod room\nname=QA Pesca encantada I-III\nseed={}\nmode=survival\n",room.seed())};
        create(&dir.join("meta.cfg"),meta.as_bytes()).map_err(|e|e.to_string())?;
        create(&dir.join(world_marker),world_magic).map_err(|e|e.to_string())?;
        let instructions=match room{Room::Feather=>b"QA Queda suave: equipe as quatro botas (slots 1-4) uma por vez no inventario pessoal. Suba a escada de blocos, salte para o piso; teste a perola (slot 5) na parede. Salve e saia ao titulo, reabra e confira nome/desgaste e nivel. Somente esta sala T, sem portais/estacoes nao certificadas.\n".as_slice(),#[cfg(feature="qa-rod-runtime-room")]Room::Rod=>b"QA Pesca encantada: use as varas nomeadas dos slots 1-6 (Luck/Lure I-III), mire no lago a leste; aguarde mordida e recolha. Compare desgaste e XP, salve e reabra. Ceu aberto e tempo seco; recompensas sem suporte explicitamente recusadas (nao troque por outra). Sem portais ou estacoes nao certificadas.\n".as_slice()};
        create(&dir.join("LEIA-TESTE.txt"),instructions).map_err(|e|e.to_string())?;
        create(&root.join(root_marker),root_magic).map_err(|e|e.to_string())?;root_created=true;
        let slug=room.slug();let paths=[root_marker.to_owned(),format!("mundos/{slug}/mundo.dvxl"),format!("mundos/{slug}/meta.cfg"),
            format!("mundos/{slug}/{world_marker}"),format!("mundos/{slug}/LEIA-TESTE.txt")];
        let mut json=format!("{{\"schema\":1,\"room\":\"{slug}\",\"files\":[");
        for (i,path) in paths.iter().enumerate(){
            if i>0{json.push(',');}
            let data=fs::read(root.join(path)).map_err(|e|e.to_string())?;
            json.push_str(&format!("{{\"path\":\"{path}\",\"bytes\":{},\"sha256\":\"{}\"}}",data.len(),sha256_hex(&data)));
        }
        json.push_str("]}\n");create(&manifest,json.as_bytes()).map_err(|e|e.to_string())?;manifest_created=true;
        Ok(())
    })();
    if result.is_err(){
        // Only paths created by this failed staging action; existing files
        // were rejected before creation.
        let _=fs::remove_dir_all(&dir);if root_created{let _=fs::remove_file(root.join(root_marker));}
        if manifest_created{let _=fs::remove_file(&manifest);}
    }
    result?;
    match room{Room::Feather=>println!("FEATHER_RUNTIME_STAGE_OK seed={SEED} boots=4 pearls=16 files=5 new_room=1 copy_manifest=1"),#[cfg(feature="qa-rod-runtime-room")]Room::Rod=>println!("ROD_RUNTIME_STAGE_OK seed=291212 rods=6 reserve=1 pool=1 files=5 new_room=1 copy_manifest=1")};
    Ok(())
}

#[cfg(feature="qa-rod-runtime-room")]
fn rod_fixture(items:&ItemRegistry)->Result<(World,PlayerSave,Rows),String>{
    use crate::block::*;
    let room=Room::Rod;let mut w=World::new(room.seed());w.insert_chunk(crate::chunk::Chunk::new(ChunkPos::new(0,0)));
    for x in 0..16{for z in 0..16{
        w.set_block_quiet(IVec3::new(x,158,z),STONE);
        if (3..15).contains(&x)&&(1..15).contains(&z){
            w.set_block_quiet(IVec3::new(x,159,z),WATER);w.set_block_quiet(IVec3::new(x,160,z),WATER);
        }else{w.set_block_quiet(IVec3::new(x,159,z),STONE);w.set_block_quiet(IVec3::new(x,160,z),STONE);}
    }}
    for (p,b) in [(IVec3::new(1,158,1),GOLD_BLOCK),(IVec3::new(2,158,1),EMERALD_BLOCK),(IVec3::new(3,158,1),DIAMOND_BLOCK)]{w.set_block_quiet(p,b);}
    let mut state=SurvivalState::new();state.mode=crate::survival::GameMode::Survival;state.hunger=17.;state.saturation=0.;
    let mut rows=Rows::new();
    for (i,(luck,lure)) in [(0,1),(0,2),(0,3),(1,0),(2,0),(3,0)].into_iter().enumerate(){
        let mut r=ItemStack::new(items,crate::item::ITEM_FISHING_ROD,1);r.durability=Some(45);
        r.name=crate::item::ItemName::new(&format!("Sorte {luck} / Isca {lure}"));
        let typed=room.restore(r,[2,luck,lure,0],items).ok_or("Invalid rod component")?;
        state.inventory.slots[i]=Some(r);rows.insert(Key::Inventory(i as u16),typed);
    }
    // Named ordinary control, same wear, no component.
    let mut plain=ItemStack::new(items,crate::item::ITEM_FISHING_ROD,1);plain.durability=Some(45);plain.name=crate::item::ItemName::new("Vara comum");
    state.inventory.slots[6]=Some(plain);
    state.inventory.slots[7]=Some(ItemStack::new(items,crate::item::ITEM_BREAD,32));
    // Mixed typed levels plus ordinary Unbreaking remain exact across all
    // menu reopens; this control does not alter six primary rod draws.
    let mut spare=ItemStack::new(items,crate::item::ITEM_FISHING_ROD,1);spare.durability=Some(31);
    spare.name=crate::item::ItemName::new("Reserva: Sorte I / Isca III");
    spare.enchants.set(crate::enchant::Enchantment::Unbreaking,2);
    let typed=room.restore(spare,[2,1,3,0],items).ok_or("Invalid named enchanted spare")?;
    state.inventory.slots[9]=Some(spare);rows.insert(Key::Inventory(9),typed);
    let p=Vec3::new(2.5,161.,8.5);
    Ok((w,PlayerSave::new(p,-std::f32::consts::FRAC_PI_2,-0.35,p,state),rows))
}

#[cfg(all(test,feature="qa-mending-native-rod-save",feature="qa-rod-runtime-room"))]
#[test]
fn mending_native_rod_save_nested_signed_legacy_rows(){
    use crate::{extended_enchant::{ExtendedEnchantments,ExtendedKind},enchant::Enchantment};
    let items=ItemRegistry::new();let (w,mut p,rows)=rod_fixture(&items).unwrap();
    let mut rod=ItemStack::new(&items,crate::item::ITEM_FISHING_ROD,1);rod.durability=Some(7);rod.enchants.set(Enchantment::Unbreaking,3);
    let mut e=ExtendedEnchantments::EMPTY;e.set(ExtendedKind::Mending,1);e.set(ExtendedKind::LuckOfTheSea,3);e.set(ExtendedKind::Lure,2);rod.enchants.set_extended_fixture(e);
    assert!(p.survival.inventory.slots[10].is_none());p.survival.inventory.slots[10]=Some(rod);
    let native=game_to_bytes(&w,Some(&p),&std::collections::HashMap::new());assert_eq!(save_version_of(&native),Some(u32::from_le_bytes(*b"XEN1")));
    let sealed=encode(&native,&rows,&items,Room::Rod).unwrap();assert!(game_from_bytes(&sealed).is_err());assert!(decode(&sealed,&items).is_err());
    let (inner,g)=decode_room(&sealed,&items,Room::Rod).unwrap();assert_eq!(inner,native);let restored=g.player.unwrap();
    assert_eq!(restored.survival.inventory.slots[10],Some(rod));
    for (&key,&stack) in &rows{let Key::Inventory(i)=key else{panic!("unexpected fixture row")};assert_eq!(restored.survival.inventory.slots[i as usize],Some(stack));}
    assert_eq!(encode(&inner,&rows,&items,Room::Rod).unwrap(),sealed);
    println!("MENDING_NATIVE_ROD_SAVE_NESTED_ICM1_OK legacy_rows={} native_rod=1 exact_inner=1 wrong_room_refused=1",rows.len());
}
