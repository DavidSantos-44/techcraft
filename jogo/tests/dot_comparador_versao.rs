use std::collections::HashMap;
use jogo_voxel::{
    block::{comparator_block,BlockId,AIR,SAND,STONE},chunk::{Chunk,ChunkPos},
    dimension::Dimension,falling_blocks::{FallRecord,FallingBlocks},
    math::{IVec3,Vec3},save::{game_from_bytes,game_to_bytes_dimensions,load_game,save_game,
        save_version_of,version_backup_path,world_to_bytes,PlayerSave,SaveError,SaveExtras,
        SAVE_VERSION_COMPARATOR,SAVE_VERSION_FALLING},survival::SurvivalState,world::World,
};
fn p(x:i32,z:i32)->IVec3{IVec3::new(x,81,z)}
fn flying(world:&mut World)->Vec<FallRecord>{
    let mut sim=FallingBlocks::new();
    let source=IVec3::new(8,102,8);
    world.set_block_quiet(p(8,8),STONE);
    world.set_block_quiet(source,SAND);
    sim.notify_edit(world,source);
    for _ in 0..8 {let _=sim.tick(world);}
    assert_eq!(sim.active().len(),1);
    let rows=sim.saved_records(world).unwrap();
    assert!(world.set_falling_records(&rows));
    rows
}
#[test]
fn voo_v24_intacto_v25_coexiste_e_remover_volta_aos_bytes_exatos(){
    let mut w=World::new(5);
    let rows=flying(&mut w);
    // Fixe chunk e célula na base para a ida/volta ser byte a byte.
    w.set_block_quiet(p(10,8),STONE);
    let before=world_to_bytes(&w);
    assert_eq!(save_version_of(&before),Some(SAVE_VERSION_FALLING));
    let id=comparator_block(2,true,15);
    w.set_block_quiet(p(10,8),id);
    let yes=world_to_bytes(&w);
    assert_eq!(save_version_of(&yes),Some(SAVE_VERSION_COMPARATOR));
    let mut reopened=game_from_bytes(&yes).unwrap().world;
    assert_eq!(reopened.get_block(p(10,8)),id);
    assert_eq!(reopened.falling_records(),rows.as_slice());
    reopened.set_block_quiet(p(10,8),STONE);
    assert_eq!(world_to_bytes(&reopened),before);
}
#[test]
fn comparador_so_na_dimensao_inativa_e_fal1_em_outra(){
    let mut a=World::new(31);
    let bdim=Dimension::Overworld.other();
    let mut b=World::new_dimension(31,bdim);
    let flights=flying(&mut a);
    let id=comparator_block(3,false,10);
    b.set_block_quiet(p(-1,8),id);
    let empty=SaveExtras{
        furnaces:&HashMap::new(),chests:&HashMap::new(),button_timers:&HashMap::new(),
        enchanting:&HashMap::new(),anvils:&HashMap::new(),tech:None,village:None,
        endgame:None,structures:None,brewing:None,wither:None,beacons:None,
    };
    let bytes=game_to_bytes_dimensions(31,&a,None,&empty,&[(&b,&empty)]);
    assert_eq!(save_version_of(&bytes),Some(SAVE_VERSION_COMPARATOR));
    let restored=game_from_bytes(&bytes).unwrap();
    assert_eq!(restored.world.falling_records(),flights.as_slice());
    assert!(restored.others[0].world.falling_records().is_empty());
    assert_eq!(restored.others[0].dimension,bdim);
    assert_eq!(restored.others[0].world.get_block(p(-1,8)),id);
}
#[test]
fn so_chunk_editado_promove_versao_e_ultimo_comparador_baixa(){
    let mut w=World::new(7);
    let mut synthetic=Chunk::new(ChunkPos::new(0,0));
    synthetic.set(6,81,8,comparator_block(0,false,0));
    assert!(!synthetic.edited);
    w.insert_chunk(synthetic);
    assert_eq!(save_version_of(&world_to_bytes(&w)),Some(16));
    w.set_block_quiet(p(8,8),STONE); // agora esse chunk vai no save
    assert_eq!(save_version_of(&world_to_bytes(&w)),Some(25));
    w.set_block_quiet(p(6,8),AIR);
    assert_eq!(save_version_of(&world_to_bytes(&w)),Some(16));
}
fn crc32(bytes:&[u8])->u32{
    let mut crc=!0u32;
    for &byte in bytes{
        crc^=u32::from(byte);
        for _ in 0..8{crc=(crc>>1)^(0xedb8_8320 & 0u32.wrapping_sub(crc&1));}
    }
    !crc
}
fn remap_version(bytes:&[u8],v:u32)->Vec<u8>{
    let mut out=bytes[..bytes.len()-4].to_vec();
    out[4..8].copy_from_slice(&v.to_le_bytes());
    let crc=crc32(&out);
    out.extend_from_slice(&crc.to_le_bytes());
    out
}
#[test]
fn rejeita_v25_forjado_e_protege_previa_antiga_na_regravacao(){
    let mut w=World::new(1);
    w.set_block_quiet(p(8,8),STONE);
    let mut legacy=world_to_bytes(&w);
    let mut other=World::new(22);
    flying(&mut other); // v24 has the same modern layout but no comparator.
    let no_cmp=remap_version(&world_to_bytes(&other),25);
    assert!(matches!(game_from_bytes(&no_cmp),Err(SaveError::CorruptChunk)));
    let id=BlockId(362);
    // Build the genuine layout of the earlier preview: its writer
    // put an unguarded block ID in a v16 RLE run, without a v25 flag.
    let n=u32::from_le_bytes(legacy[29..33].try_into().unwrap()) as usize;
    let run=(0..n).map(|i|33+6*i+4).find(|&at|
        u16::from_le_bytes(legacy[at..at+2].try_into().unwrap())==STONE.0).unwrap();
    legacy[run..run+2].copy_from_slice(&id.0.to_le_bytes());
    let prior_preview=remap_version(&legacy,16);
    let restored=game_from_bytes(&prior_preview).unwrap().world;
    assert_eq!(restored.get_block(p(8,8)),id);
    assert_eq!(save_version_of(&world_to_bytes(&restored)),Some(25));
}
#[test]
fn arquivo_backup_v24_e_v25_sao_exatos(){
    let mut w=World::new(26);
    flying(&mut w);
    w.set_block_quiet(p(10,8),STONE);
    let dir=std::env::temp_dir().join(format!("dot-comparador-v25-{}",std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let path=dir.join("prova.dvxl");
    let feet=Vec3::new(8.5,83.,8.5);
    let player=PlayerSave::new(feet,0.,0.,feet,SurvivalState::new());
    save_game(&w,&player,&HashMap::new(),&path).unwrap();
    let bytes24=std::fs::read(&path).unwrap();
    w.set_block_quiet(p(10,8),comparator_block(1,true,3));
    save_game(&w,&player,&HashMap::new(),&path).unwrap();
    let bytes25=std::fs::read(&path).unwrap();
    assert_eq!(save_version_of(&bytes25),Some(25));
    assert_eq!(std::fs::read(version_backup_path(&path,24)).unwrap(),bytes24);
    let mut reloaded=load_game(&path).unwrap().world;
    reloaded.set_block_quiet(p(10,8),STONE);
    save_game(&reloaded,&player,&HashMap::new(),&path).unwrap();
    assert_eq!(std::fs::read(version_backup_path(&path,25)).unwrap(),bytes25);
    assert_eq!(std::fs::read(&path).unwrap(),bytes24);
    std::fs::remove_dir_all(dir).unwrap();
}
