use std::collections::HashMap;
use jogo_voxel::{
    block::{BlockId,AIR,GRAVEL,SAND,STONE,TORCH},
    chunk::ChunkPos,dimension::Dimension,drops::DroppedItem,
    falling_blocks::{FallRecord,FallingBlocks},item::{ItemRegistry,ItemStack,ITEM_GRAVEL},
    math::{IVec3,Vec3},
    save::{game_from_bytes,game_to_bytes_dimensions,load_game,save_game,save_version_of,
        version_backup_path,world_to_bytes,PlayerSave,SaveError,SaveExtras,SAVE_VERSION_FALLING},
    survival::SurvivalState,world::World,
};
fn p(x:i32,y:i32,z:i32)->IVec3 {IVec3::new(x,y,z)}
fn scene(material:BlockId,torch:bool)->(World,FallingBlocks,IVec3) {
    let (mut w,mut f)=(World::new(7),FallingBlocks::new());
    let src=p(16,104,8);
    w.set_block_quiet(p(16,80,8),STONE);
    if torch {w.set_block_quiet(p(16,81,8),TORCH);}
    w.set_block_quiet(src,material);
    f.notify_edit(&w,src);
    (w,f,src)
}
fn take(w:&mut World)->FallingBlocks {
    let rows=w.take_falling_records();
    assert!(w.take_falling_records().is_empty());
    FallingBlocks::restore_records(&rows).unwrap()
}
fn ticks(w:&mut World,f:&mut FallingBlocks,n:usize) {
    for _ in 0..n {let _=f.tick(w);}
}
#[test]
fn arquivo_em_voo_pausa_descarga_reabre_e_aterrissa_uma_vez() {
    let (mut w,mut f,src)=scene(SAND,false);
    let cp=ChunkPos::new(1,0);
    ticks(&mut w,&mut f,10);
    let active=f.active()[0];
    assert!(active.y<src.y as f32 && active.vy<0.);
    assert_eq!(w.get_block(src),AIR);
    // Streaming prático mantém o chunk editado no World, mas não ativo.
    f.notify_chunk_unloaded(cp);
    ticks(&mut w,&mut f,20);
    assert_eq!(f.active(),&[active]);
    let r=f.saved_records(&w).unwrap();
    assert_eq!(r,vec![FallRecord::Flying{piece:active,paused:true}]);
    // Frio no streamer é permitido, fisicamente esquecido não. Este
    // é o ponto em que a casca deve cancelar salvar.
    let removed=w.remove_chunk(cp).unwrap();
    assert!(f.saved_records(&w).is_none());
    assert!(!w.set_falling_records(&r));
    w.insert_chunk(removed);
    assert!(w.set_falling_records(&r));
    let bytes=world_to_bytes(&w);
    assert_eq!(save_version_of(&bytes),Some(SAVE_VERSION_FALLING));
    let mut reopened=game_from_bytes(&bytes).unwrap().world;
    let mut resumed=take(&mut reopened);
    assert_eq!(resumed.active(),&[active]);
    let saved_chunk=reopened.remove_chunk(cp).unwrap();
    ticks(&mut reopened,&mut resumed,20);
    assert_eq!(resumed.active(),&[active]);
    reopened.insert_chunk(saved_chunk);
    ticks(&mut reopened,&mut resumed,5);
    assert_eq!(resumed.active(),&[active]);
    resumed.notify_chunk_loaded(&reopened,cp);
    let mut placements=0;
    for _ in 0..100 {
        let step=resumed.tick(&mut reopened);
        placements+=step.changed.iter().filter(|&&x|x==p(16,81,8)).count();
        assert!(step.drops.is_empty() && step.expired_in_void.is_empty());
    }
    assert_eq!(placements,1);
    assert_eq!(reopened.get_block(src),AIR);
    assert_eq!(reopened.get_block(p(16,81,8)),SAND);
    assert!(reopened.set_falling_records(&resumed.saved_records(&reopened).unwrap()));
    let settled=world_to_bytes(&reopened);
    assert_eq!(save_version_of(&settled),Some(16));
    assert_eq!(game_from_bytes(&settled).unwrap().world.get_block(p(16,81,8)),SAND);
}
#[test]
fn queda_salva_drop_uma_vez_e_nao_revive_no_segundo_save() {
    let (mut w,mut f,src)=scene(GRAVEL,true);
    ticks(&mut w,&mut f,11);
    assert!(w.set_falling_records(&f.saved_records(&w).unwrap()));
    let mut w=game_from_bytes(&world_to_bytes(&w)).unwrap().world;
    let mut f=take(&mut w);
    let mut drops=Vec::new();
    let items=ItemRegistry::new();
    for _ in 0..120 {
        let step=f.tick(&mut w);
        for row in step.drops {
            assert_eq!(row.block,GRAVEL);
            drops.push(DroppedItem::from_block(ItemStack::new(&items,ITEM_GRAVEL,1),row.pos));
        }
    }
    assert_eq!(drops.len(),1);
    assert!(w.set_drop_records(&drops,&items).is_ok());
    assert!(w.set_falling_records(&f.saved_records(&w).unwrap()));
    assert_eq!(save_version_of(&world_to_bytes(&w)),Some(16));
    let mut w=game_from_bytes(&world_to_bytes(&w)).unwrap().world;
    let d=w.take_drop_records();
    assert_eq!(d.len(),1);
    assert_eq!(d[0].stack.count,1);
    assert!(w.take_drop_records().is_empty());
    assert!(w.take_falling_records().is_empty());
    assert_eq!(w.get_block(src),AIR);
    assert_eq!(w.get_block(p(16,81,8)),TORCH);
}
#[test]
fn pendencia_e_fase_exata_em_dimensao_inativa() {
    let w=World::new(7);
    let mut nether=World::new_dimension(7,Dimension::Overworld.other());
    let mut f=FallingBlocks::new();
    let src=p(-1,104,8);
    nether.set_block_quiet(src,GRAVEL);
    nether.set_block_quiet(p(-1,80,8),STONE);
    f.notify_edit(&nether,src);
    ticks(&mut nether,&mut f,1);
    assert!(nether.set_falling_records(&f.saved_records(&nether).unwrap()));
    let extras=SaveExtras {
        furnaces:&HashMap::new(),chests:&HashMap::new(),button_timers:&HashMap::new(),
        enchanting:&HashMap::new(),anvils:&HashMap::new(),tech:None,village:None,
        endgame:None,structures:None,brewing:None,wither:None,beacons:None,
    };
    let bytes=game_to_bytes_dimensions(7,&w,None,&extras,&[(&nether,&extras)]);
    assert_eq!(save_version_of(&bytes),Some(SAVE_VERSION_FALLING));
    let mut back=game_from_bytes(&bytes).unwrap();
    assert!(back.world.falling_records().is_empty());
    let mut inactive=back.others.remove(0).world;
    assert_eq!(inactive.falling_records(),&[FallRecord::Pending{pos:src,ticks_left:1,paused:false}]);
    let mut f=take(&mut inactive);
    assert_eq!(f.tick(&mut inactive).changed,vec![src]);
    ticks(&mut inactive,&mut f,120);
    assert_eq!(inactive.get_block(p(-1,81,8)),GRAVEL);
}
fn crc32(d:&[u8])->u32 {
    let mut crc=!0u32;
    for &byte in d{
        crc^=u32::from(byte);
        for _ in 0..8 {crc=(crc>>1)^(0xedb8_8320 & 0u32.wrapping_sub(crc&1));}
    }
    !crc
}
fn seal(body:&[u8])->Vec<u8> {
    let mut out=body.to_vec();
    out.extend_from_slice(&crc32(body).to_le_bytes());
    out
}
#[test]
fn rejeita_fal1_invalido_truncado_duplicado_e_v24_sem_arquivo() {
    let (mut w,mut f,_)=scene(SAND,false);
    ticks(&mut w,&mut f,5);
    let valid=f.saved_records(&w).unwrap();
    assert!(w.set_falling_records(&valid));
    let bytes=world_to_bytes(&w);
    let body=&bytes[..bytes.len()-4];
    let at=body.windows(4).rposition(|x|x==b"FAL1").unwrap();
    for corrupt in [
        seal(&body[..body.len()-1]),
        seal(&body[..at]),
        seal(&[&body[..],&body[at..]].concat()),
    ] {
        assert!(game_from_bytes(&corrupt).is_err());
    }
    let mut nan=body.to_vec();
    let record=at+4+1+1+4+2;
    nan[record+19..record+23].copy_from_slice(&f32::NAN.to_le_bytes());
    assert!(matches!(game_from_bytes(&seal(&nan)),Err(SaveError::CorruptChunk)));
    let mut legacy=body.to_vec();
    legacy[4..8].copy_from_slice(&23u32.to_le_bytes());
    assert!(matches!(game_from_bytes(&seal(&legacy)),Err(SaveError::CorruptChunk)));
    assert!(!w.set_falling_records(&[valid[0],valid[0]]));
    assert_eq!(w.falling_records(),valid.as_slice());
}
#[test]
fn sem_arquivo_bytes_legados_e_backup_exato_na_troca_de_versao() {
    let (mut w,mut f,_)=scene(SAND,false);
    let legacy=world_to_bytes(&w);
    assert!(w.set_falling_records(&[]));
    assert_eq!(world_to_bytes(&w),legacy);
    let tmp=std::env::temp_dir().join(format!("dot-fal1-{}",std::process::id()));
    std::fs::create_dir(&tmp).unwrap();
    let path=tmp.join("simulado.dvxl");
    let feet=Vec3::new(8.5,82.,8.5);
    let player=PlayerSave::new(feet,0.,0.,feet,SurvivalState::new());
    save_game(&w,&player,&HashMap::new(),&path).unwrap();
    let old=std::fs::read(&path).unwrap();
    ticks(&mut w,&mut f,10);
    assert!(w.set_falling_records(&f.saved_records(&w).unwrap()));
    save_game(&w,&player,&HashMap::new(),&path).unwrap();
    let new=std::fs::read(&path).unwrap();
    assert_eq!(save_version_of(&new),Some(24));
    assert_eq!(std::fs::read(version_backup_path(&path,16)).unwrap(),old);
    let mut back=load_game(&path).unwrap().world;
    let mut f=take(&mut back);
    ticks(&mut back,&mut f,120);
    assert!(back.set_falling_records(&f.saved_records(&back).unwrap()));
    save_game(&back,&player,&HashMap::new(),&path).unwrap();
    assert_eq!(std::fs::read(version_backup_path(&path,24)).unwrap(),new);
    assert_eq!(save_version_of(&std::fs::read(&path).unwrap()),Some(16));
    std::fs::remove_dir_all(tmp).unwrap();
}
