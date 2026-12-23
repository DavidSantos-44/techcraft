//! V115 guard for reserved BlockIds990–992 / ItemId974. No new gameplay state:
//! inner DVXL carries the actual blocks/stacks; outer certificate protects
//! older executables which otherwise silently interpret new block IDs as air.
use super::*;
const TAG:&[u8;4]=b"SLA1";
const FOOT:&[u8;4]=b"SLAF";
pub(super) const VERSION:u32=115;
#[derive(Debug,PartialEq,Eq)]
struct Claims{blocks:u32,block_sig:u32,items:u32,item_sig:u32,tech_mask:u8}
impl Claims{fn empty(&self)->bool{self.blocks==0&&self.items==0&&self.tech_mask==0}}
fn is_item(s:ItemStack)->bool{s.item==crate::regular_stone_slab::ITEM}
fn block_rows<'a>(worlds:impl Iterator<Item=&'a World>)->(u32,u32){
    let mut rows=Vec::new();
    for w in worlds{
        for c in w.chunks().filter(|c|c.edited){
            for (section,_sum) in c.section_summaries().iter().enumerate().filter(|(_,s)|s.any_id(|id|crate::regular_stone_slab::raw_state(id).is_some())){
                let start=section*crate::chunk::SECTION_VOLUME;
                for (index,&id) in c.blocks()[start..start+crate::chunk::SECTION_VOLUME].iter().enumerate(){
                    if crate::regular_stone_slab::raw_state(id).is_some(){rows.push((w.dimension.id(),c.pos.x,c.pos.z,(start+index)as u32,id.0));}
                }
            }
        }
    }
    rows.sort_unstable();
    let mut bytes=Vec::with_capacity(rows.len()*15);
    for &(dim,x,z,i,id) in &rows{bytes.push(dim);bytes.extend_from_slice(&x.to_le_bytes());bytes.extend_from_slice(&z.to_le_bytes());bytes.extend_from_slice(&i.to_le_bytes());bytes.extend_from_slice(&id.to_le_bytes());}
    (rows.len()as u32,crc32(&bytes))
}
fn signature(rows:(u32,u32),stacks:&[ItemStack],tech_mask:u8)->Claims{
    let(items,item_sig)=fish_bucket_profile::claims_signature(stacks);
    Claims{blocks:rows.0,block_sig:rows.1,items,item_sig,tech_mask}
}
fn live(world:&World,player:Option<&PlayerSave>,extras:&SaveExtras,others:&[(&World,&SaveExtras)])->Claims{
    let rows=block_rows(std::iter::once(world).chain(others.iter().map(|(w,_)|*w)));
    let carriers=fish_bucket_profile::live_claims(player,world,extras,others,is_item);
    let mask=std::iter::once((world,extras)).chain(others.iter().copied()).fold(0u8,|mask,(w,e)|{
        mask|if e.tech.is_some_and(|t|tech_references_item(t,crate::regular_stone_slab::ITEM)){1<<w.dimension.id()}else{0}
    });
    signature(rows,&carriers,mask)
}
fn loaded(g:&SaveGame)->Claims{
    let rows=block_rows(std::iter::once(&g.world).chain(g.others.iter().map(|d|&d.world)));
    let carriers=fish_bucket_profile::loaded_claims(g,is_item);
    let mask=std::iter::once((&g.world,&g.tech)).chain(g.others.iter().map(|d|(&d.world,&d.tech))).fold(0u8,|mask,(w,t)|{
        mask|if tech_references_item(t,crate::regular_stone_slab::ITEM){1<<w.dimension.id()}else{0}
    });
    signature(rows,&carriers,mask)
}
pub(super) fn has_claims(g:&SaveGame)->bool{!loaded(g).empty()}
pub(super) fn wrap(mut base:Vec<u8>,world:&World,player:Option<&PlayerSave>,extras:&SaveExtras,others:&[(&World,&SaveExtras)])->Vec<u8>{
    let claims=live(world,player,extras,others);
    if claims.empty(){return base;}
    let inner=save_version_of(&base).unwrap();
    base.truncate(base.len()-4);base.extend_from_slice(TAG);
    for n in [claims.blocks,claims.block_sig,claims.items,claims.item_sig]{base.extend_from_slice(&n.to_le_bytes());}
    base.push(claims.tech_mask);
    base.extend_from_slice(&21u32.to_le_bytes());base.extend_from_slice(&inner.to_le_bytes());base.extend_from_slice(FOOT);
    base[4..8].copy_from_slice(&VERSION.to_le_bytes());base.extend_from_slice(&crc32(&base).to_le_bytes());base
}
pub(super) fn open(data:&[u8])->Result<SaveGame,SaveError>{
    if data.len()<45||save_version_of(data)!=Some(VERSION){return Err(SaveError::CorruptChunk);}
    let(body,checksum)=data.split_at(data.len()-4);
    if crc32(body)!=u32::from_le_bytes(checksum.try_into().unwrap()){return Err(SaveError::ChecksumMismatch);}
    let f=body.len()-12;
    if &body[f+8..]!=FOOT||u32::from_le_bytes(body[f..f+4].try_into().unwrap())!=21{return Err(SaveError::CorruptChunk);}
    let inner=u32::from_le_bytes(body[f+4..f+8].try_into().unwrap());
    if inner==VERSION||!supported_disk_version(inner){return Err(SaveError::CorruptChunk);}
    let start=f.checked_sub(21).filter(|&n|n>=8).ok_or(SaveError::CorruptChunk)?;
    let mut r=Reader{data:&body[start..f],at:0};
    if r.take(4)?!=TAG{return Err(SaveError::CorruptChunk);}
    let claimed=Claims{blocks:r.u32()?,block_sig:r.u32()?,items:r.u32()?,item_sig:r.u32()?,tech_mask:r.u8()?};
    if claimed.empty()||claimed.tech_mask&!7!=0{return Err(SaveError::CorruptChunk);}
    let mut base=body[..start].to_vec();base[4..8].copy_from_slice(&inner.to_le_bytes());base.extend_from_slice(&crc32(&base).to_le_bytes());
    let mut g=game_from_bytes_before_slab(&base)?;
    if loaded(&g)!=claimed{return Err(SaveError::CorruptChunk);}
    let reg=ItemRegistry::new();
    if fish_bucket_profile::loaded_claims(&g,is_item).into_iter().any(|s|!crate::item::persistable_stack(s,&reg)){return Err(SaveError::CorruptChunk);}
    g.versao=VERSION;Ok(g)
}

#[cfg(all(test,feature="qa-regular-stone-slab"))]
#[test]
fn regular_stone_slab_v115_claims_legacy_and_corruption(){
    use crate::{block::{AIR,STONE_SLAB_BOTTOM,STONE_SLAB_TOP,STONE_SLAB_DOUBLE},item::ItemName,regular_stone_slab::{BOTTOM as REDSTONE_BLOCK,TOP,DOUBLE,ITEM as ITEM_REDSTONE_BLOCK}};
    let items=ItemRegistry::new();let mut w=World::new(28312);let p=IVec3::new(7,150,7);
    let q=p+IVec3::new(1,0,0);let r=q+IVec3::new(1,0,0);
    for (at,id) in [(p,STONE_SLAB_BOTTOM),(q,STONE_SLAB_TOP),(r,STONE_SLAB_DOUBLE)]{w.set_block_quiet(at,id);}
    let mut s=SurvivalState::new();
    let named=ItemStack{name:ItemName::new("QA laje comum"),..ItemStack::new(&items,ITEM_REDSTONE_BLOCK,2)};
    let eye=Vec3::new(7.5,151.,8.5);
    let make=|s:SurvivalState|PlayerSave::new(eye,0.,0.,eye,s);
    let empty=HashMap::new();
    let legacy=game_to_bytes(&w,Some(&make(s.clone())),&empty);
    s.inventory.slots[0]=Some(named);
    let only_item=game_to_bytes(&w,Some(&make(s.clone())),&empty);
    assert_eq!(save_version_of(&only_item),Some(VERSION));
    let got=game_from_bytes(&only_item).unwrap();assert_eq!(got.player.unwrap().survival.inventory.slots[0],Some(named));
    for (at,id) in [(p,REDSTONE_BLOCK),(q,TOP),(r,DOUBLE)]{w.set_block_quiet(at,id);}
    let both=game_to_bytes(&w,Some(&make(s.clone())),&empty);assert_eq!(save_version_of(&both),Some(VERSION));
    let got=game_from_bytes(&both).unwrap();assert_eq!(got.world.get_block(p),REDSTONE_BLOCK);assert_eq!(got.world.get_block(q),TOP);assert_eq!(got.world.get_block(r),DOUBLE);
    assert_eq!(got.player.as_ref().unwrap().survival.inventory.slots[0],Some(named));
    assert_eq!(game_to_bytes(&got.world,got.player.as_ref(),&empty),both);
    let start=both.len()-4-12-21;
    let mut stripped=both[..start].to_vec();
    let inner=u32::from_le_bytes(both[both.len()-12..both.len()-8].try_into().unwrap());
    stripped[4..8].copy_from_slice(&inner.to_le_bytes());stripped.extend_from_slice(&crc32(&stripped).to_le_bytes());
    assert!(game_from_bytes(&stripped).is_err());
    let repair_crc=|mut data:Vec<u8>|{data.truncate(data.len()-4);data.extend_from_slice(&crc32(&data).to_le_bytes());data};
    for offset in [start,start+4,start+8,start+12,start+16,start+20,both.len()-12,both.len()-8]{
        let mut bad=both.clone();bad[offset]^=1;assert!(game_from_bytes(&repair_crc(bad)).is_err(),"offset {offset}");
    }
    let only_block=game_to_bytes(&w,None,&empty);assert_eq!(save_version_of(&only_block),Some(VERSION));
    assert_eq!(game_from_bytes(&only_block).unwrap().world.get_block(p),REDSTONE_BLOCK);
    assert!(!crate::shulker_box::valid_optional_contents(named,&items));
    let mut clear=got.world;
    // Alter native state only while retaining a valid CRC and old claim.
    clear.set_block_quiet(p,TOP);let changed=game_to_bytes(&clear,Some(&make(s.clone())),&empty);
    let changed_start=changed.len()-37;let mut wrong=changed.clone();
    wrong[changed_start..changed_start+21].copy_from_slice(&both[start..start+21]);
    assert!(game_from_bytes(&repair_crc(wrong)).is_err());
    for (at,id) in [(p,STONE_SLAB_BOTTOM),(q,STONE_SLAB_TOP),(r,STONE_SLAB_DOUBLE)]{clear.set_block_quiet(at,id);}
    s.inventory.slots[0]=None;
    assert_eq!(game_to_bytes(&clear,Some(&make(s)),&empty),legacy);
    assert_ne!(REDSTONE_BLOCK,AIR);
    println!("REGULAR_SLAB_V115_OK block_only=1 item_only=1 mixed=1 states=3 exact=1 removed_legacy=1 stripped_refused=1 corrupt=9 unsupported_shulker=1");
}

#[cfg(all(test,feature="qa-regular-stone-slab"))]
#[test]
fn regular_stone_slab_v115_native_carrier_matrix(){
    use crate::{block::{STONE,CHEST,HOPPER},item::ItemName,regular_stone_slab::ITEM as ITEM_REDSTONE_BLOCK};
    let reg=ItemRegistry::new();let mut w=World::new(28314);
    let named=|name:&str,count:u8|ItemStack{name:ItemName::new(name),..ItemStack::new(&reg,ITEM_REDSTONE_BLOCK,count)};
    let chest_at=IVec3::new(4,150,4);let machine=IVec3::new(8,150,4);let hopper=IVec3::new(12,150,4);
    let frame=IVec3::new(4,150,8);
    w.set_block(chest_at,CHEST);w.set_block(machine,crate::dispenser::block(crate::dispenser::State{kind:crate::dispenser::Kind::Dispenser,facing:2,triggered:false}));
    w.set_block(hopper,HOPPER);w.set_block(frame+IVec3::new(0,0,1),STONE);
    let frame_stack=named("quadro",1);
    assert!(w.restore_item_frames(vec![crate::item_frame::ItemFrame{at:frame,facing:0,state:crate::item_frame::FrameState::Displayed,ship_marker:false,glow:false,rotation:0,content:Some(frame_stack)}]));
    w.dispensers.inventories.get_mut(&machine).unwrap().slots[0]=Some(named("maquina",3));
    let drop=named("chao",4);
    w.set_drop_records(&[crate::drops::DroppedItem::from_block(drop,chest_at)],&reg).unwrap();
    let mut chests=HashMap::new();let mut c=ChestState::new();c.slots[7]=Some(named("bau",5));chests.insert(chest_at,c);
    let mut tech=TechState::new();tech.ensure_kinetic(hopper);tech.kinetic.nodes.get_mut(&hopper).unwrap().hopper_buffer=Some(named("funil comum",6));
    let mut s=SurvivalState::new();s.inventory.slots[0]=Some(named("inventario",7));s.replace_ender_slot(9,Some(named("ender",8)),&reg).unwrap();
    let eye=Vec3::new(8.5,151.,8.5);let player=PlayerSave::new(eye,0.,0.,eye,s);
    let furnaces=HashMap::new();let buttons=HashMap::new();let ench=HashMap::new();let anvils=HashMap::new();
    let extras=SaveExtras{furnaces:&furnaces,chests:&chests,button_timers:&buttons,enchanting:&ench,anvils:&anvils,tech:Some(&tech),village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let bytes=game_to_bytes_extras(&w,Some(&player),&extras);assert_eq!(save_version_of(&bytes),Some(VERSION));
    let got=game_from_bytes(&bytes).unwrap();let claims=fish_bucket_profile::loaded_claims(&got,is_item);
    assert_eq!(claims.len(),7);
    for (name,count) in [("quadro",1),("maquina",3),("chao",4),("bau",5),("funil comum",6),("inventario",7),("ender",8)]{
        assert_eq!(claims.iter().filter(|&&s|s==named(name,count)).count(),1);
    }
    let loaded_extra=SaveExtras{furnaces:&got.furnaces,chests:&got.chests,button_timers:&got.button_timers,enchanting:&got.enchanting,anvils:&got.anvils,tech:Some(&got.tech),village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    assert_eq!(game_to_bytes_extras(&got.world,got.player.as_ref(),&loaded_extra),bytes);
    println!("REGULAR_SLAB_CARRIERS_OK slots=7 inventory=1 ender=1 chest=1 machine=1 hopper=1 drop=1 frame=1 exact=1");
}

#[cfg(all(test,feature="qa-regular-stone-slab"))]
#[test]
#[ignore="new disposable root only, real off reader proof"]
fn regular_stone_slab_v115_off_fixture(){
    use crate::{regular_stone_slab::{ITEM,BOTTOM},block::STONE_SLAB_BOTTOM,item::ItemName};
    let root=std::path::PathBuf::from(std::env::var_os("TECHCRAFT_TEST_REGULAR_SLAB_ROOT").unwrap());
    assert!(root.is_absolute());std::fs::create_dir(&root).unwrap();
    let mut w=World::new(28442);let p=IVec3::new(8,150,8);w.set_block_quiet(p,STONE_SLAB_BOTTOM);
    let mut s=SurvivalState::new();let eye=Vec3::new(8.5,151.,9.5);
    let make=|s:SurvivalState|PlayerSave::new(eye,0.,0.,eye,s);
    let empty=HashMap::new();
    let legacy=game_to_bytes(&w,Some(&make(s.clone())),&empty);
    s.inventory.slots[0]=Some(ItemStack{name:ItemName::new("QA slab"),..ItemStack::new(&ItemRegistry::new(),ITEM,2)});
    let item_only=game_to_bytes(&w,Some(&make(s.clone())),&empty);
    w.set_block_quiet(p,BOTTOM);
    let block_only=game_to_bytes(&w,None,&empty);
    let mixed=game_to_bytes(&w,Some(&make(s)),&empty);
    fn strip(bytes:&[u8])->Vec<u8>{
        let f=bytes.len()-16;let start=f-21;
        let mut b=bytes[..start].to_vec();b[4..8].copy_from_slice(&bytes[f+4..f+8]);b.extend_from_slice(&crc32(&b).to_le_bytes());b
    }
    for bytes in [&item_only,&block_only,&mixed]{assert_eq!(save_version_of(bytes),Some(VERSION));assert!(game_from_bytes(bytes).is_ok());assert!(game_from_bytes(&strip(bytes)).is_err());}
    for (name,bytes) in [("legacy.dvxl",legacy),("mixed.dvxl",mixed),("item-stripped.dvxl",strip(&item_only)),("block-stripped.dvxl",strip(&block_only))]{
        std::fs::write(root.join(name),bytes).unwrap();
    }
    println!("REGULAR_SLAB_OFF_FIXTURE_OK files=4 raw_item=1 raw_block=1");
}

#[cfg(all(test,feature="qa-regular-stone-slab",feature="qa-redstone-block"))]
#[test]
fn regular_stone_slab_v115_v111_coexist_and_unwrap_exact(){
    use crate::{block::{AIR,STONE,REDSTONE_BLOCK},item::{ITEM_REDSTONE_BLOCK,ItemName},regular_stone_slab::{ITEM,BOTTOM,TOP,DOUBLE}};
    let reg=ItemRegistry::new();let mut w=World::new(28910);let p=IVec3::new(8,150,8);let mut s=SurvivalState::new();
    let named=ItemStack{name:ItemName::new("QA rubro"),..ItemStack::new(&reg,ITEM_REDSTONE_BLOCK,2)};
    s.inventory.slots[0]=Some(named);w.set_block_quiet(p,REDSTONE_BLOCK);
    for x in 1..=3{w.set_block_quiet(p+IVec3::new(x,0,0),STONE);}
    let eye=Vec3::new(8.5,151.,10.5);let make=|s:SurvivalState|PlayerSave::new(eye,0.,0.,eye,s);
    let empty=HashMap::new();let v111=game_to_bytes(&w,Some(&make(s.clone())),&empty);assert_eq!(save_version_of(&v111),Some(111));
    let slab=ItemStack{name:ItemName::new("QA regular"),..ItemStack::new(&reg,ITEM,4)};s.inventory.slots[1]=Some(slab);
    for (x,id) in [(1,BOTTOM),(2,TOP),(3,DOUBLE)]{w.set_block_quiet(p+IVec3::new(x,0,0),id);}
    let both=game_to_bytes(&w,Some(&make(s)),&empty);assert_eq!(save_version_of(&both),Some(VERSION));
    assert_eq!(u32::from_le_bytes(both[both.len()-12..both.len()-8].try_into().unwrap()),111);
    let got=game_from_bytes(&both).unwrap();assert_eq!(got.world.get_block(p),REDSTONE_BLOCK);
    for (x,id) in [(1,BOTTOM),(2,TOP),(3,DOUBLE)]{assert_eq!(got.world.get_block(p+IVec3::new(x,0,0)),id);}
    assert_eq!(got.player.as_ref().unwrap().survival.inventory.slots[0],Some(named));
    assert_eq!(got.player.as_ref().unwrap().survival.inventory.slots[1],Some(slab));
    assert_eq!(game_to_bytes(&got.world,got.player.as_ref(),&empty),both);
    let f=both.len()-16;let mut stripped=both[..f-21].to_vec();stripped[4..8].copy_from_slice(&111u32.to_le_bytes());stripped.extend_from_slice(&crc32(&stripped).to_le_bytes());
    assert!(game_from_bytes(&stripped).is_err(),"missing V115 even when V111 intact");
    let mut w=got.world;let mut s=got.player.unwrap().survival;
    s.inventory.slots[1]=None;for x in 1..=3{w.set_block_quiet(p+IVec3::new(x,0,0),STONE);}
    assert_eq!(game_to_bytes(&w,Some(&make(s.clone())),&empty),v111);
    // The reserved V113 lava range is not activated by the new registry.
    for raw in 975..=981{assert_eq!(w.registry.get(crate::block::BlockId(raw)),w.registry.get(AIR));}
    println!("REGULAR_SLAB_COEXIST_OK v115=1 inner111=1 states=3 named=2 exact=1 downgrade111=1 stripped_refused=1 lava_holes=7");
}

#[cfg(all(test,feature="qa-regular-stone-slab",feature="qa-redstone-block"))]
#[test]
#[ignore="new disposable root only, authenticated process fixture"]
fn regular_stone_slab_prepare_runtime_scene(){
    use crate::{regular_stone_slab::{ITEM,BOTTOM,TOP,DOUBLE},block::{STONE,AIR,STONE_SLAB_BOTTOM,CRAFTING_TABLE,REDSTONE_BLOCK},
        item::{ITEM_STONE,ITEM_SMOOTH_STONE,ITEM_REDSTONE_BLOCK,ITEM_WOODEN_PICKAXE},shell::create_world_entry,survival::GameMode};
    let root=std::path::PathBuf::from(std::env::var_os("TECHCRAFT_TEST_REGULAR_SLAB_PREP_ROOT").unwrap());
    assert!(root.is_absolute());std::fs::create_dir(&root).unwrap();
    let mut w=World::new(28911);
    for x in 4..=24{for z in 4..=15{for y in 149..=155{w.set_block_quiet(IVec3::new(x,y,z),if y==149{STONE}else{AIR});}}}
    for (x,id) in [(8,BOTTOM),(9,TOP),(10,DOUBLE),(11,STONE_SLAB_BOTTOM),(14,CRAFTING_TABLE)]{w.set_block_quiet(IVec3::new(x,150,8),id);}
    let reg=ItemRegistry::new();let mut s=SurvivalState::new();s.mode=GameMode::Survival;
    s.inventory.slots[0]=Some(ItemStack::new(&reg,ITEM,2));
    s.inventory.slots[1]=Some(ItemStack::new(&reg,ITEM_STONE,3));
    s.inventory.slots[2]=Some(ItemStack::new(&reg,ITEM_SMOOTH_STONE,3));
    s.inventory.slots[3]=Some(ItemStack::new(&reg,ITEM_WOODEN_PICKAXE,1));
    let feet=Vec3::new(8.5,150.,11.5);
    let make=|s:SurvivalState|PlayerSave::new(feet,0.,0.,feet,s);
    let entry=create_world_entry(&root.join("mundos"),"QA lajes pedra",28911,GameMode::Survival.name()).unwrap();
    assert_eq!(entry.slug,"qa-lajes-pedra");save_game(&w,&make(s.clone()),&HashMap::new(),&entry.save_path).unwrap();
    let original=std::fs::read(&entry.save_path).unwrap();assert_eq!(save_version_of(&original),Some(VERSION));
    let got=load_game(&entry.save_path).unwrap();assert_eq!(got.world.get_block(IVec3::new(10,150,8)),DOUBLE);
    assert_eq!(got.player.as_ref().unwrap().survival.inventory.count_item(ITEM),2);
    assert_eq!(std::fs::read(&entry.save_path).unwrap(),original);
    // Mixed sample is a read-only control for capability combinations,
    // never a second gameplay save or launch authority.
    w.set_block_quiet(IVec3::new(13,150,8),REDSTONE_BLOCK);s.inventory.slots[4]=Some(ItemStack::new(&reg,ITEM_REDSTONE_BLOCK,2));
    let mixed=game_to_bytes(&w,Some(&make(s)),&HashMap::new());assert_eq!(save_version_of(&mixed),Some(VERSION));
    assert_eq!(u32::from_le_bytes(mixed[mixed.len()-12..mixed.len()-8].try_into().unwrap()),111);
    assert!(game_from_bytes(&mixed).is_ok());std::fs::write(root.join("qa-lajes-redstone-probe.dvxl"),mixed).unwrap();
    std::fs::write(root.join("qa-regular-slab-root.txt"),"TECHCRAFT QA REGULAR SLAB ROOT 1").unwrap();
    println!("REGULAR_SLAB_PREPARE_OK states=3 old=1 slab=2 stone=3 smooth=3 pick=1 table=1 v115=1 inner111=1 source_unchanged=1");
}
