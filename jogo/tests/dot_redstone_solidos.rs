use jogo_voxel::{block::{repeater_block, wire_block, wire_power, AIR, GLASS, LEVER_OFF,
    LEVER_ON, REDSTONE_LAMP_OFF, REDSTONE_LAMP_ON, STONE},chunk::ChunkPos,math::IVec3,
    redstone::{power_at,Redstone},world::World};
fn at(x:i32,z:i32)->IVec3 { IVec3::new(x,81,z) }
fn fixture()->World {
    let mut w=World::new(19);
    for x in -18..-10 {
        for z in 4..13 { w.set_block_quiet(IVec3::new(x,80,z),STONE); }
    }
    w
}
fn settle(w:&mut World,r:&mut Redstone) {
    for _ in 0..60 {
        r.tick(w,0.05);
        if r.pending()==0 { return; }
    }
    panic!("fila não convergiu: {}",r.pending());
}
fn source(w:&mut World) {
    w.set_block_quiet(at(-18,8),LEVER_OFF);
    w.set_block_quiet(at(-17,8),repeater_block(2,2,false));
    w.set_block_quiet(at(-16,8),STONE);
    w.set_block_quiet(at(-15,8),wire_block(0));
    w.set_block_quiet(at(-16,9),REDSTONE_LAMP_OFF);
}
#[test]
fn forte_carrega_po_lampada_descarrega_e_retorna_no_limite_negativo() {
    let (mut w,mut r)=(fixture(),Redstone::new());
    source(&mut w);
    r.toggle_lever(&mut w,at(-18,8));
    settle(&mut w,&mut r);
    assert_eq!(wire_power(w.get_block(at(-15,8))),Some(15));
    assert_eq!(w.get_block(at(-16,9)),REDSTONE_LAMP_ON);
    let cp=ChunkPos::new(-2,0);
    let saved=w.remove_chunk(cp).unwrap();
    r.revalidate_powered_rails(&w,cp);
    settle(&mut w,&mut r);
    assert_eq!(wire_power(w.get_block(at(-15,8))),Some(0));
    assert_eq!(w.get_block(at(-16,9)),REDSTONE_LAMP_OFF);
    assert!(w.chunk(cp).is_none());
    w.insert_chunk(saved);
    r.revalidate_powered_rails(&w,cp);
    settle(&mut w,&mut r);
    assert_eq!(wire_power(w.get_block(at(-15,8))),Some(15));
    assert_eq!(w.get_block(at(-16,9)),REDSTONE_LAMP_ON);
    w.set_block_quiet(at(-16,8),GLASS);
    r.notify(at(-16,8));
    settle(&mut w,&mut r);
    assert_eq!(wire_power(w.get_block(at(-15,8))),Some(0));
    assert_eq!(w.get_block(at(-16,9)),REDSTONE_LAMP_OFF);
    w.set_block_quiet(at(-16,8),STONE);
    r.notify(at(-16,8));
    settle(&mut w,&mut r);
    assert_eq!(wire_power(w.get_block(at(-15,8))),Some(15));
    r.toggle_lever(&mut w,at(-18,8));
    settle(&mut w,&mut r);
    assert_eq!(wire_power(w.get_block(at(-15,8))),Some(0));
    assert_eq!(w.get_block(at(-16,9)),REDSTONE_LAMP_OFF);
}
#[test]
fn fraco_so_em_componente_nao_po_nem_pedra_dupla() {
    let (mut w,mut r)=(fixture(),Redstone::new());
    w.set_block_quiet(at(-18,8),LEVER_OFF);
    w.set_block_quiet(at(-17,8),wire_block(0));
    w.set_block_quiet(at(-16,8),STONE);
    w.set_block_quiet(at(-15,8),REDSTONE_LAMP_OFF);
    w.set_block_quiet(at(-16,9),wire_block(0));
    w.set_block_quiet(at(-16,7),STONE);
    w.set_block_quiet(at(-16,6),REDSTONE_LAMP_OFF);
    r.toggle_lever(&mut w,at(-18,8));
    settle(&mut w,&mut r);
    assert_eq!(w.get_block(at(-15,8)),REDSTONE_LAMP_ON);
    assert_eq!(wire_power(w.get_block(at(-16,9))),Some(0));
    assert_eq!(w.get_block(at(-16,6)),REDSTONE_LAMP_OFF);
    r.toggle_lever(&mut w,at(-18,8));
    settle(&mut w,&mut r);
    assert_eq!(w.get_block(at(-15,8)),REDSTONE_LAMP_OFF);
    for _ in 0..20 { assert!(r.tick(&mut w,0.05).is_empty()); }
    assert_eq!(r.pending(),0);
}
#[test]
fn desvio_do_po_interrompe_fraco_sem_mudar_forca_no_cruzamento() {
    let (mut w,mut r)=(fixture(),Redstone::new());
    w.set_block_quiet(at(-18,8),LEVER_ON);
    w.set_block_quiet(at(-17,8),wire_block(15));
    w.set_block_quiet(at(-16,8),STONE);
    w.set_block_quiet(at(-15,8),REDSTONE_LAMP_OFF);
    r.notify(at(-17,8));
    settle(&mut w,&mut r);
    assert_eq!(power_at(&w,at(-15,8)),15);
    w.set_block_quiet(at(-17,7),wire_block(0));
    r.notify(at(-17,7));
    settle(&mut w,&mut r);
    assert_eq!(wire_power(w.get_block(at(-17,8))),Some(15));
    assert_eq!(w.get_block(at(-15,8)),REDSTONE_LAMP_OFF);
    w.set_block_quiet(at(-17,7),AIR);
    r.notify(at(-17,7));
    settle(&mut w,&mut r);
    assert_eq!(w.get_block(at(-15,8)),REDSTONE_LAMP_ON);
}
