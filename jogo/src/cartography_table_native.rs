//! Exclusive transient native cartography-table carrier. Placement/menu proof
//! only, no Java art/recipe/loot/shape parity or durable new-ID save.
use crate::{block::{BlockDef,BlockId,BlockRegistry,AIR,STONE},chunk::{Chunk,ChunkPos},dimension::Dimension,
    item::{ItemDef,ItemId,ItemRegistry,ItemStack,ITEM_STONE},math::{IVec3,Vec3},save::{self,PlayerSave},
    survival::{GameMode,SurvivalState},texture,world::World};
use std::collections::HashMap;
pub const SEED:u64=815432;
pub const BLOCK:BlockId=BlockId(4206);
pub const ITEM:ItemId=ItemId(4206);
pub const TARGET:IVec3=IVec3::new(5,150,5);
pub const SUPPORT:IVec3=IVec3::new(5,149,5);
pub const CP:ChunkPos=ChunkPos{x:0,z:0};
pub const TOP:u16=texture::ATLAS_LAYERS as u16+22;
pub const SIDE:u16=TOP+1;
pub const BOTTOM:u16=TOP+2;
pub const PRIVATE_ATLAS:u32=texture::ATLAS_LAYERS+25;
pub const MARKED:u32=u32::from_le_bytes(*b"MCO1");
const HEADER:usize=91;
const MAX:usize=64*1024*1024;
pub fn start()->Vec3{Vec3::new(5.5,150.,2.5)}
pub fn pitch()->f32{-(1.62f32/3.).atan()}
pub fn yaw()->f32{std::f32::consts::PI}
pub(crate) fn block_def()->BlockDef{
    // Only the represented placement/ray/render behavior. Mining is
    // explicitly inaccessible in this transient proof; no invented loot.
    BlockDef{name:"bancada de cartografia QA",solid:true,opaque:true,breakable:false,colors:[[0.68,0.56,0.35],[0.39,0.28,0.17],[0.42,0.31,0.20]],alpha:1.,emission:0,light_attenuation:15,
        tiles:[TOP,SIDE,BOTTOM],hardness:-1.,preferred_tool:None,min_tool_tier:0,drop:None,xp_drop:(0,0)}
}
pub(crate) fn item_def()->ItemDef{
    ItemDef{id:ITEM,name:"bancada de cartografia QA",max_stack:64,places:Some(BLOCK),tool:None,armor:None,food:None,color:[0.68,0.56,0.35],tile:TOP}
}
pub(crate) fn atlas(mut base:Vec<u8>)->Result<Vec<u8>,String>{
    let stride=(texture::TILE_SIZE*texture::TILE_SIZE*4)as usize;
    if texture::atlas_layers()!=texture::ATLAS_LAYERS||base.len()!=texture::ATLAS_LAYERS as usize*stride{return Err("MCT atlas conflict".into());}
    base.resize(TOP as usize*stride,0);
    let n=texture::TILE_SIZE;
    for k in 0..3{for y in 0..n{for x in 0..n{
        let v=(((x/4)*19)^((y/4)*37)^(k*13))%17;
        // Deliberately original procedural workspace, not copied client art.
        let c=match k{0 if x>9&&x<54&&y>9&&y<54=>[164+v,145+v,101+v,255],
            0=>[82+v,60+v,36+v,255],
            1 if y/8%2==0=>[92+v,66+v,39+v,255],
            1=>[119+v,85+v,53+v,255],
            _=>[103+v,74+v,44+v,255]};
        base.extend(c.map(|q|q as u8));
    }}}
    if base.len()!=PRIVATE_ATLAS as usize*stride{return Err("MCT private atlas length".into());}Ok(base)
}
pub(crate) fn world_shape(w:&World,placed:bool)->bool{
    if w.seed!=SEED||w.dimension!=Dimension::Overworld||w.chunk_count()!=1{return false;}
    let Some(c)=w.chunk(CP)else{return false;};
    c.blocks().iter().enumerate().all(|(i,&id)|{
        let x=(i%16)as i32;let z=((i/16)%16)as i32;let y=(i/256)as i32;
        let expected=if y==149{STONE}else if placed&&IVec3::new(x,y,z)==TARGET{BLOCK}else{AIR};
        id==expected
    })
}
pub(crate) fn stock(s:&SurvivalState,reg:&ItemRegistry,placed:bool)->bool{
    s.mode==GameMode::Survival&&!s.is_dead()&&s.inventory.selected==0&&s.offhand().is_none()
        &&s.armor.iter().all(Option::is_none)
        &&s.inventory.slots.iter().enumerate().all(|(i,x)|*x==match i{
            0 if !placed=>Some(ItemStack::new(reg,ITEM,1)),1=>Some(ItemStack::new(reg,ITEM_STONE,1)),_=>None})
}
fn crc(b:&[u8])->u32{
    let mut crc=!0u32;for &x in b{crc^=u32::from(x);for _ in 0..8{crc=if crc&1!=0{(crc>>1)^0xedb88320}else{crc>>1};}}!crc
}
fn crc_ok(b:&[u8])->bool{b.len()>=4&&crc(&b[..b.len()-4]).to_le_bytes()==b[b.len()-4..]}
fn mark_version(mut b:Vec<u8>,v:u32)->Result<Vec<u8>,String>{
    if b.len()<12||b.get(..4)!=Some(b"DVXL")||!crc_ok(&b){return Err("MCT invalid native marker source".into());}
    b.truncate(b.len()-4);b[4..8].copy_from_slice(&v.to_le_bytes());b.extend(crc(&b).to_le_bytes());Ok(b)
}
struct Witness{plain:Vec<u8>,marked:Vec<u8>,outer:Vec<u8>}
fn witness()->Result<Witness,String>{
    let mut w=World::new(SEED);
    let mut c=Chunk::new(CP);
    for z in 0..16{for x in 0..16{c.set(x,149,z,STONE);}}
    c.edited=true;w.insert_chunk(c);
    if !world_shape(&w,false){return Err("MCT authored geometry".into());}
    let reg=ItemRegistry::new();let mut s=SurvivalState::new();
    s.inventory.slots[1]=Some(ItemStack::new(&reg,ITEM_STONE,1));
    let p=PlayerSave::new(start(),yaw(),pitch(),start(),s);
    let plain=save::game_to_bytes(&w,Some(&p),&HashMap::new());
    let v=save::save_version_of(&plain).filter(|&v|v!=MARKED&&save::native_save_version(v)).ok_or("MCT exact native version")?;
    let marked=mark_version(plain.clone(),MARKED)?;
    let mut outer=Vec::new();outer.extend(b"MCT1");outer.extend(1u16.to_le_bytes());outer.extend(SEED.to_le_bytes());outer.extend(v.to_le_bytes());outer.extend((marked.len()as u32).to_le_bytes());
    outer.extend(0u16.to_le_bytes());outer.extend(ITEM.0.to_le_bytes());outer.push(1);outer.extend(crate::updater::sha256_hex(&marked).as_bytes());
    if outer.len()!=HEADER{return Err("MCT input header".into());}
    outer.extend(&marked);outer.extend(b"MCTF");outer.extend(crc(&outer).to_le_bytes());
    Ok(Witness{plain,marked,outer})
}
pub fn author(kind:&str)->Result<Vec<u8>,String>{
    let w=witness()?;match kind{"plain"=>Ok(w.plain),"marked"=>Ok(w.marked),"outer"=>Ok(w.outer),#[cfg(feature="qa-cartography-table-native-durable")] "durable-initial"=>durable_expected(0),_=>Err("MCT witness kind".into())}
}
pub(crate) struct Initial{pub world:World,pub player:PlayerSave,pub registry:ItemRegistry}
pub(crate) fn open_exact(bytes:&[u8],permit:&crate::launch_root::cartography_table_native::Permit)->Result<Initial,String>{
    let w=witness()?;
    if bytes.len()>MAX||bytes!=w.outer||!crc_ok(bytes)||bytes.len()<HEADER+8||&bytes[..4]!=b"MCT1"||&bytes[bytes.len()-8..bytes.len()-4]!=b"MCTF"{return Err("MCT signed pristine bytes".into());}
    let u16_at=|i|u16::from_le_bytes(bytes[i..i+2].try_into().unwrap());
    let u32_at=|i|u32::from_le_bytes(bytes[i..i+4].try_into().unwrap());
    let len=u32_at(18)as usize;
    if u16_at(4)!=1||u64::from_le_bytes(bytes[6..14].try_into().unwrap())!=SEED||u16_at(22)!=0||u16_at(24)!=ITEM.0||bytes[26]!=1||HEADER.checked_add(len).and_then(|v|v.checked_add(8))!=Some(bytes.len()){return Err("MCT input row".into());}
    let marked=&bytes[HEADER..HEADER+len];
    if marked!=w.marked||crate::updater::sha256_hex(marked).as_bytes()!=&bytes[27..HEADER]||save::save_version_of(marked)!=Some(MARKED){return Err("MCT marked origin".into());}
    let plain=mark_version(marked.to_vec(),u32_at(14))?;
    if plain!=w.plain{return Err("MCT plain origin".into());}
    // Old ordinary body contains no new voxel/slot ID. Only this exact
    // pristine typed row is restored, once, after the private permit.
    let mut g=save::game_from_bytes(&plain).map_err(|e|e.to_string())?;
    if !world_shape(&g.world,false)||g.base_seed!=SEED||g.others.iter().any(|d|d.world.chunk_count()!=0){return Err("MCT native ordinary body".into());}
    let mut player=g.player.take().ok_or("MCT missing player")?;
    if player.pos!=start()||player.spawn!=start()||player.yaw!=yaw()||player.pitch!=pitch()||player.survival.inventory.slots[0].is_some(){return Err("MCT pristine player".into());}
    let registry=ItemRegistry::mct_private(permit)?;
    g.world.registry=BlockRegistry::mct_private(permit)?;
    player.survival.inventory.slots[0]=Some(ItemStack::new(&registry,ITEM,bytes[26]));
    if !stock(&player.survival,&registry,false){return Err("MCT private stock".into());}
    Ok(Initial{world:g.world,player,registry})
}
#[cfg(test)]
#[test]
fn mct_registry_holes_and_signed_origin(){
    let permit=crate::launch_root::cartography_table_native::test_permit();
    let ordinary=BlockRegistry::new();let items=ItemRegistry::new();
    let blocks=BlockRegistry::mct_private(&permit).unwrap();let reg=ItemRegistry::mct_private(&permit).unwrap();
    assert_eq!(ordinary.len(),3634);assert_eq!(blocks.len(),4207);assert!(items.get(ITEM).is_none());assert_eq!(reg.get(ITEM).unwrap().places,Some(BLOCK));
    for raw in 0..3634{assert_eq!(ordinary.get(BlockId(raw)),blocks.get(BlockId(raw)));}
    for raw in 3634..4206{assert_eq!(blocks.get(BlockId(raw)),ordinary.get(AIR));}
    assert_eq!(blocks.get(BLOCK),&block_def());
    let before=texture::generate_atlas();let a=atlas(before.clone()).unwrap();let stride=(texture::TILE_SIZE*texture::TILE_SIZE*4)as usize;
    assert_eq!(&a[..before.len()],&before);assert!(a[before.len()..TOP as usize*stride].iter().all(|&b|b==0));
    assert_ne!(&a[TOP as usize*stride..(TOP as usize+1)*stride],&a[SIDE as usize*stride..(SIDE as usize+1)*stride]);
    let w=witness().unwrap();assert!(matches!(save::game_from_bytes(&w.outer),Err(save::SaveError::BadMagic)));assert!(matches!(save::game_from_bytes(&w.marked),Err(save::SaveError::UnsupportedVersion(MARKED))));
    let g=save::game_from_bytes(&w.plain).unwrap();assert_eq!(save::game_to_bytes(&g.world,g.player.as_ref(),&g.furnaces),w.plain);
    let mut init=open_exact(&w.outer,&permit).unwrap();assert!(world_shape(&init.world,false));assert!(stock(&init.player.survival,&init.registry,false));
    let mut p=crate::physics::Player::new(init.player.pos);p.yaw=init.player.yaw;p.pitch=init.player.pitch;
    let hit=crate::raycast::raycast(&init.world,p.eye(),p.look_dir(),6.).unwrap();assert_eq!(hit.block,SUPPORT);assert_eq!(hit.normal,IVec3::new(0,1,0));assert_eq!(hit.place_pos(),TARGET);
    // All holes are rejected from the room even though the registry's
    // underlying fallback definition is AIR. This is fixture proof only.
    for raw in 3634..4206{init.world.set_block_quiet(TARGET,BlockId(raw));assert!(!world_shape(&init.world,false)&&!world_shape(&init.world,true));}
    init.world.set_block_quiet(TARGET,AIR);assert!(world_shape(&init.world,false));
    for i in [0,6,22,24,26,27,HEADER, w.outer.len()-8]{let mut x=w.outer.clone();x[i]^=1;assert!(open_exact(&x,&permit).is_err());}
    assert!(open_exact(&w.plain,&permit).is_err()&&open_exact(&w.marked,&permit).is_err());
    println!("MCT_REGISTRY_ORIGIN_OK baseline=3634 private=4207 holes=572 holes_refused=572 prefix=1 atlas_suffix=3 native_positive=1 full_marked_refused=2 ray=1 no_ordinary=1");
}


// MCD: the ordinary body never contains private block or item IDs. It is
// exactly the canonical already-debited ordinary projection; only the
// bounded typed envelope distinguishes stock A from placed B.
#[cfg(any(feature="qa-cartography-table-native-durable",feature="qa-cartography-table-native-zoom"))]
pub(crate) const DURABLE_MARKED:u32=u32::from_le_bytes(*b"MCO2");
#[cfg(any(feature="qa-cartography-table-native-durable",feature="qa-cartography-table-native-zoom"))]
fn durable_encode(plain:&[u8],stage:u8,prior:&str)->Result<Vec<u8>,String>{
    let witness=witness()?;
    if plain!=witness.plain||stage>1||prior.len()!=64{return Err("MCD noncanonical ordinary projection".into());}
    let version=save::save_version_of(plain).filter(|&v|save::native_save_version(v)).ok_or("MCD native version")?;
    let marked=mark_version(plain.to_vec(),DURABLE_MARKED)?;
    let mut out=Vec::new();
    out.extend(b"MCT2");out.extend(2u16.to_le_bytes());out.push(stage);out.push(stage);
    out.extend(SEED.to_le_bytes());out.extend(version.to_le_bytes());out.extend((marked.len()as u32).to_le_bytes());
    out.extend(crate::updater::sha256_hex(&witness.outer).as_bytes());out.extend(prior.as_bytes());
    out.extend(crate::updater::sha256_hex(&marked).as_bytes());
    out.extend(0u16.to_le_bytes());out.extend(ITEM.0.to_le_bytes());out.push(1);out.push(1-stage);
    for coord in [TARGET.x,TARGET.y,TARGET.z]{out.extend(coord.to_le_bytes());}
    out.extend(AIR.0.to_le_bytes());out.extend((if stage==0{AIR}else{BLOCK}).0.to_le_bytes());
    if out.len()!=238{return Err("MCD typed header length".into());}
    out.extend(marked);out.extend(b"MCDF");out.extend(crc(&out).to_le_bytes());Ok(out)
}
#[cfg(any(feature="qa-cartography-table-native-durable",feature="qa-cartography-table-native-zoom"))]
fn durable_expected(stage:u8)->Result<Vec<u8>,String>{
    let plain=witness()?.plain;
    let a=durable_encode(&plain,0,&"0".repeat(64))?;
    match stage{0=>Ok(a),1=>durable_encode(&plain,1,&crate::updater::sha256_hex(&a)),_=>Err("MCD bad stage".into())}
}
#[cfg(any(feature="qa-cartography-table-native-durable",feature="qa-cartography-table-native-zoom"))]
pub(crate) struct DurableLoaded{pub initial:Initial,pub stage:u8}
#[cfg(any(feature="qa-cartography-table-native-durable",feature="qa-cartography-table-native-zoom"))]
pub(crate) fn durable_open(bytes:&[u8],permit:&crate::launch_root::cartography_table_native::Permit)->Result<DurableLoaded,String>{
    if bytes.len()>MAX||bytes.len()<246||&bytes[..4]!=b"MCT2"||&bytes[bytes.len()-8..bytes.len()-4]!=b"MCDF"||!crc_ok(bytes){return Err("MCD envelope".into());}
    let stage=bytes[6];
    if bytes!=durable_expected(stage)?{return Err("MCD noncanonical typed row or receipt".into());}
    let len=u32::from_le_bytes(bytes[20..24].try_into().unwrap())as usize;
    if 238usize.checked_add(len).and_then(|n|n.checked_add(8))!=Some(bytes.len()){return Err("MCD native range".into());}
    let marked=&bytes[238..238+len];
    if save::save_version_of(marked)!=Some(DURABLE_MARKED)||crate::updater::sha256_hex(marked).as_bytes()!=&bytes[152..216]{return Err("MCD marked origin".into());}
    let native_version=u32::from_le_bytes(bytes[16..20].try_into().unwrap());
    let plain=mark_version(marked.to_vec(),native_version)?;
    if plain!=witness()?.plain{return Err("MCD canonical ordinary body".into());}
    let mut g=save::game_from_bytes(&plain).map_err(|e|e.to_string())?;
    if !world_shape(&g.world,false)||g.base_seed!=SEED||g.others.iter().any(|d|d.world.chunk_count()!=0){return Err("MCD ordinary world".into());}
    let mut player=g.player.take().ok_or("MCD ordinary player")?;
    if player.pos!=start()||player.spawn!=start()||player.yaw!=yaw()||player.pitch!=pitch()||player.survival.inventory.slots[0].is_some(){return Err("MCD ordinary player/stock".into());}
    let registry=ItemRegistry::mct_private(permit)?;
    g.world.registry=BlockRegistry::mct_private(permit)?;
    if stage==0{player.survival.inventory.slots[0]=Some(ItemStack::new(&registry,ITEM,1));}
    else{g.world.set_block_quiet(TARGET,BLOCK);}
    if !world_shape(&g.world,stage==1)||!stock(&player.survival,&registry,stage==1){return Err("MCD typed restore".into());}
    Ok(DurableLoaded{initial:Initial{world:g.world,player,registry},stage})
}
#[cfg(feature="qa-cartography-table-native-durable")]
pub(crate) struct DurableReceipt{prior:String}
#[cfg(feature="qa-cartography-table-native-durable")]
pub(crate) fn durable_receipt(w:&World,s:&SurvivalState,reg:&ItemRegistry,prior:&str)->Result<DurableReceipt,String>{
    if !world_shape(w,true)||!stock(s,reg,true)||prior!=crate::updater::sha256_hex(&durable_expected(0)?){return Err("MCD actual placement receipt".into());}
    Ok(DurableReceipt{prior:prior.to_owned()})
}
#[cfg(feature="qa-cartography-table-native-durable")]
pub(crate) fn durable_committed_bytes(plain:&[u8],receipt:&DurableReceipt,prior:&str)->Result<Vec<u8>,String>{
    if receipt.prior!=prior||prior!=crate::updater::sha256_hex(&durable_expected(0)?){return Err("MCD stale or replayed receipt".into());}
    let b=durable_encode(plain,1,prior)?;
    if b!=durable_expected(1)?{return Err("MCD committed exact witness".into());}Ok(b)
}
#[cfg(any(feature="qa-cartography-table-native-durable",feature="qa-cartography-table-native-zoom"))]
pub(crate) fn durable_weather()->Result<crate::weather::Weather,String>{
    Ok(save::game_from_bytes(&witness()?.plain).map_err(|e|e.to_string())?.weather)
}
#[cfg(all(test,feature="qa-cartography-table-native-durable"))]
#[test]
fn mcd_stage_codec_exact(){
    let permit=crate::launch_root::cartography_table_native::test_permit();
    let w=witness().unwrap();let a=durable_expected(0).unwrap();let prior=crate::updater::sha256_hex(&a);
    let mut native=durable_open(&a,&permit).unwrap();
    assert_eq!(native.stage,0);assert!(stock(&native.initial.player.survival,&native.initial.registry,false));
    assert!(durable_receipt(&native.initial.world,&native.initial.player.survival,&native.initial.registry,&prior).is_err());
    native.initial.world.set_block_quiet(TARGET,BLOCK);native.initial.player.survival.inventory.slots[0]=None;
    let receipt=durable_receipt(&native.initial.world,&native.initial.player.survival,&native.initial.registry,&prior).unwrap();
    let b=durable_committed_bytes(&w.plain,&receipt,&prior).unwrap();assert_eq!(b,durable_expected(1).unwrap());
    let cold=durable_open(&b,&permit).unwrap();assert_eq!(cold.stage,1);assert!(world_shape(&cold.initial.world,true)&&stock(&cold.initial.player.survival,&cold.initial.registry,true));
    assert!(durable_committed_bytes(&w.plain,&receipt,&crate::updater::sha256_hex(&b)).is_err());
    for data in [&a,&b]{
        let len=u32::from_le_bytes(data[20..24].try_into().unwrap())as usize;
        let marked=&data[238..238+len];
        assert!(matches!(save::game_from_bytes(data),Err(save::SaveError::BadMagic)));
        assert!(matches!(save::game_from_bytes(marked),Err(save::SaveError::UnsupportedVersion(DURABLE_MARKED))));
        assert!(open_exact(data,&permit).is_err()&&open_exact(marked,&permit).is_err());
        for i in [4,6,7,8,16,20,24,88,152,216,218,220,221,222,226,230,234,236,238,data.len()-8]{
            let mut bad=data.clone();bad[i]^=1;bad.truncate(bad.len()-4);bad.extend(crc(&bad).to_le_bytes());assert!(durable_open(&bad,&permit).is_err(),"mutation {i}");
        }
        let mut duplicate=data.clone();duplicate.splice(238..238,[0u8;22]);duplicate.truncate(duplicate.len()-4);duplicate.extend(crc(&duplicate).to_le_bytes());assert!(durable_open(&duplicate,&permit).is_err());
    }
    assert!(durable_open(&w.outer,&permit).is_err()&&durable_open(&w.marked,&permit).is_err()&&durable_open(&w.plain,&permit).is_err());
    let p=save::game_from_bytes(&w.plain).unwrap();assert_eq!(save::game_to_bytes(&p.world,p.player.as_ref(),&p.furnaces),w.plain);
    println!("MCD_CODEC_OK canonical_stages=2 receipt_bound=1 replay_refused=1 crc_correct_refusals=42 prior_mct_refused=1 ordinary_exact=1 no_raw_private=1");
}


#[cfg(all(test,feature="qa-cartography-table-native-durable"))]
#[test]
#[ignore="requires exact actual disposable OS-created MCD witnesses"]
fn mcd_actual_committed_reader(){
    let root=std::path::PathBuf::from(std::env::var_os("TC_MCD_WITNESSES").unwrap());
    let permit=crate::launch_root::cartography_table_native::test_permit();
    let plain=author("plain").unwrap();
    for (name,stage) in [("actual-a.mctd",0),("actual-b.mctd",1)]{
        let path=root.join(name);let bytes=std::fs::read(&path).unwrap();
        assert_eq!(bytes,durable_expected(stage).unwrap());
        let native=durable_open(&bytes,&permit).unwrap();assert_eq!(native.stage,stage);
        assert!(world_shape(&native.initial.world,stage==1)&&stock(&native.initial.player.survival,&native.initial.registry,stage==1));
        let len=u32::from_le_bytes(bytes[20..24].try_into().unwrap())as usize;
        let body=mark_version(bytes[238..238+len].to_vec(),u32::from_le_bytes(bytes[16..20].try_into().unwrap())).unwrap();assert_eq!(body,plain);
        assert_eq!(std::fs::read(path).unwrap(),bytes);
        assert!(open_exact(&bytes,&permit).is_err());
    }
    println!("MCD_ACTUAL_READER_OK a_b_exact=2 native_table_stock_exact=2 ordinary_body_exact=2 unchanged=2 old_mct_refused=2");
}
