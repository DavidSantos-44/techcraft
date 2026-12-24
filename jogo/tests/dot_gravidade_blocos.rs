use jogo_voxel::{
    block::{BlockId,AIR,CHEST,GRAVEL,LAVA,SAND,STONE,STONE_SLAB_BOTTOM,TORCH,WATER},
    chunk::ChunkPos,
    falling_blocks::{FallChanges,FallNotice,FallingBlocks,FallingDrop},
    math::IVec3,
    world::World,
};
fn p(x:i32,y:i32,z:i32)->IVec3{IVec3::new(x,y,z)}
#[derive(Default)]
struct Trace {changes:Vec<IVec3>,drops:Vec<FallingDrop>,void:Vec<BlockId>,ticks:usize}
fn feed(r:&mut Trace,out:FallChanges){
    r.ticks+=1;
    r.changes.extend(out.changed);
    r.drops.extend(out.drops);
    r.void.extend(out.expired_in_void);
}
fn settle(w:&mut World,f:&mut FallingBlocks)->Trace {
    let mut out=Trace::default();
    for _ in 0..500 {
        feed(&mut out,f.tick(w));
        if f.active().is_empty() && f.pending()==0 {return out;}
    }
    panic!("queda não encerrou");
}

#[test]
fn sem_evento_nenhuma_varredura_e_restaurar_apoio_cancela() {
    let (mut w,mut f)=(World::new(5),FallingBlocks::new());
    let source=p(8,95,8);
    let other=p(9,95,8);
    w.set_block_quiet(source,SAND);
    w.set_block_quiet(other,GRAVEL);
    w.set_block_quiet(p(8,87,8),STONE);
    for _ in 0..120 {
        let change=f.tick(&mut w);
        assert!(change.changed.is_empty() && change.drops.is_empty());
    }
    assert_eq!(w.get_block(source),SAND);
    assert_eq!(w.get_block(other),GRAVEL);
    assert_eq!(f.notify_edit(&w,p(8,94,8)),FallNotice::Accepted);
    assert_eq!(f.notify_edit(&w,source),FallNotice::Accepted);
    assert_eq!(f.pending(),1);
    assert!(f.tick(&mut w).changed.is_empty());
    w.set_block_quiet(p(8,94,8),STONE);
    assert!(settle(&mut w,&mut f).changes.is_empty());
    assert_eq!(w.get_block(source),SAND);
    assert!(f.active().is_empty());
}

#[test]
fn atravessa_agua_lava_e_assenta_um_unico_voxel() {
    let (mut w,mut f)=(World::new(5),FallingBlocks::new());
    let source=p(8,93,8);
    let bottom=p(8,81,8);
    let middle=p(8,87,8);
    w.set_block_quiet(p(8,80,8),STONE);
    w.set_block_quiet(bottom,WATER);
    w.set_block_quiet(middle,LAVA);
    w.set_block_quiet(source,SAND);
    f.notify_edit(&w,source);
    let t=settle(&mut w,&mut f);
    assert_eq!(t.changes,vec![source,bottom]);
    assert_eq!(w.get_block(source),AIR);
    assert_eq!(w.get_block(bottom),SAND);
    assert_eq!(w.get_block(middle),LAVA);
    assert!(t.drops.is_empty() && t.void.is_empty());
}
#[test]
fn tocha_laje_e_bau_nao_sao_disturbados_e_drop_e_unico() {
    for obstacle in [TORCH,STONE_SLAB_BOTTOM,CHEST] {
        let (mut w,mut f)=(World::new(5),FallingBlocks::new());
        let source=p(8,101,8);
        let blocker=p(8,81,8);
        w.set_block_quiet(p(8,80,8),STONE);
        w.set_block_quiet(blocker,obstacle);
        w.set_block_quiet(source,GRAVEL);
        f.notify_edit(&w,source);
        let t=settle(&mut w,&mut f);
        assert_eq!(t.changes,vec![source]);
        assert_eq!(t.drops.len(),1);
        assert_eq!(t.drops[0].block,GRAVEL);
        assert_eq!(w.get_block(blocker),obstacle);
        assert!(settle(&mut w,&mut f).drops.is_empty());
    }
}
#[test]
fn cascata_conserva_ordem_e_contagem_sob_orcamento() {
    let (mut w,mut f)=(World::new(5),FallingBlocks::with_limits(2,2,1));
    let ids=[SAND,GRAVEL,SAND,GRAVEL,GRAVEL,SAND,GRAVEL,SAND];
    w.set_block_quiet(p(8,78,8),STONE);
    for (i,id) in ids.into_iter().enumerate(){w.set_block_quiet(p(8,95+i as i32,8),id);}
    f.notify_edit(&w,p(8,94,8));
    let t=settle(&mut w,&mut f);
    assert_eq!(t.changes.len(),16);
    assert!(t.drops.is_empty() && t.void.is_empty());
    for (i,id) in ids.into_iter().enumerate() {
        assert_eq!(w.get_block(p(8,79+i as i32,8)),id);
        assert_eq!(w.get_block(p(8,95+i as i32,8)),AIR);
    }
}
#[test]
fn descarga_pausa_voo_e_pendencia_retorna_sem_edit_offline() {
    let (mut w,mut f)=(World::new(5),FallingBlocks::new());
    let active=p(-1,96,8);
    let waiting=p(0,97,8);
    let ca=ChunkPos::new(-1,0);
    let cw=ChunkPos::new(0,0);
    w.set_block_quiet(active,SAND);
    w.set_block_quiet(waiting,GRAVEL);
    w.set_block_quiet(p(-1,80,8),STONE);
    w.set_block_quiet(p(0,80,8),STONE);
    f.notify_edit(&w,active);
    for _ in 0..6 {let _=f.tick(&mut w);}
    assert_eq!(f.active().len(),1);
    let snapshot=f.active()[0];
    let a=w.remove_chunk(ca).unwrap();
    f.notify_edit(&w,waiting);
    let b=w.remove_chunk(cw).unwrap();
    for _ in 0..10 {
        let delta=f.tick(&mut w);
        assert!(delta.changed.is_empty() && delta.drops.is_empty());
    }
    assert!(w.chunk(ca).is_none() && w.chunk(cw).is_none());
    assert_eq!(f.active(),&[snapshot]);
    assert_eq!(f.pending(),1);
    assert_eq!(b.get(0,97,8),GRAVEL);
    w.insert_chunk(a);
    w.insert_chunk(b);
    f.notify_chunk_loaded(&w,ca);
    f.notify_chunk_loaded(&w,cw);
    let t=settle(&mut w,&mut f);
    assert!(t.drops.is_empty());
    assert_eq!(w.get_block(p(-1,81,8)),SAND);
    assert_eq!(w.get_block(p(0,81,8)),GRAVEL);
    assert_eq!(w.get_block(active),AIR);
    assert_eq!(w.get_block(waiting),AIR);
}
#[test]
fn backpressure_nunca_arranca_voxel_sem_vaga() {
    let (mut w,mut f)=(World::new(5),FallingBlocks::with_limits(1,1,1));
    w.set_block_quiet(p(8,80,8),STONE);
    w.set_block_quiet(p(7,80,8),STONE);
    w.set_block_quiet(p(8,98,8),SAND);
    w.set_block_quiet(p(7,98,8),GRAVEL);
    assert_eq!(f.notify_edit(&w,p(8,98,8)),FallNotice::Accepted);
    assert_eq!(f.notify_edit(&w,p(7,98,8)),FallNotice::RetryRequired);
    assert_eq!(w.get_block(p(7,98,8)),GRAVEL);
    for _ in 0..2 {let _=f.tick(&mut w);}
    assert_eq!(f.active().len(),1);
    assert_eq!(f.notify_edit(&w,p(7,98,8)),FallNotice::Accepted);
    for _ in 0..3 {let _=f.tick(&mut w);}
    assert_eq!(w.get_block(p(7,98,8)),GRAVEL);
    let t=settle(&mut w,&mut f);
    assert!(t.drops.is_empty());
    assert_eq!(w.get_block(p(8,81,8)),SAND);
    assert_eq!(w.get_block(p(7,81,8)),GRAVEL);
}
#[test]
fn vazio_declara_perda_uma_vez_sem_drop_fora_do_mapa() {
    let (mut w,mut f)=(World::new(5),FallingBlocks::new());
    let source=p(8,5,8);
    w.set_block_quiet(source,SAND);
    f.notify_edit(&w,source);
    let t=settle(&mut w,&mut f);
    assert_eq!(t.changes,vec![source]);
    assert_eq!(t.void,vec![SAND]);
    assert!(t.drops.is_empty());
    assert!(settle(&mut w,&mut f).void.is_empty());
}

#[test]
fn obstaculo_colocado_em_voo_nao_e_atravessado_nem_substituido() {
    let (mut w,mut f)=(World::new(5),FallingBlocks::new());
    let source=p(8,95,8);
    w.set_block_quiet(p(8,80,8),STONE);
    w.set_block_quiet(source,SAND);
    f.notify_edit(&w,source);
    for _ in 0..11 {let _=f.tick(&mut w);}
    assert_eq!(f.active().len(),1);
    let y=f.active()[0].y.floor() as i32;
    w.set_block_quiet(p(8,y,8),STONE);
    let t=settle(&mut w,&mut f);
    assert_eq!(t.changes,vec![p(8,y+1,8)]);
    assert_eq!(w.get_block(p(8,y,8)),STONE);
    assert_eq!(w.get_block(p(8,y+1,8)),SAND);
    assert!(t.drops.is_empty());
}
