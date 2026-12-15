use jogo_voxel::{
    block::{repeater_block,LEVER_OFF,REDSTONE_LAMP_OFF,REDSTONE_LAMP_ON,REDSTONE_TORCH_OFF,REDSTONE_TORCH_ON,STONE},
    math::IVec3,redstone::{power_at,Redstone},world::World,
};
const SUPPORT:IVec3=IVec3::new(15,100,8);
const TORCH:IVec3=IVec3::new(15,101,8);
const REPEATER:IVec3=IVec3::new(16,100,8);
const LEVER:IVec3=IVec3::new(17,100,8);
const LAMP:IVec3=IVec3::new(14,101,8);
fn fixture()->(World,Redstone) {
    let mut w=World::new(11);
    for (p,id) in [(SUPPORT,STONE),(TORCH,REDSTONE_TORCH_ON),
        (REPEATER,repeater_block(3,1,false)),(LEVER,LEVER_OFF),(LAMP,REDSTONE_LAMP_OFF)] {
        w.set_block(p,id);
    }
    let mut r=Redstone::new();
    r.notify(TORCH);r.tick(&mut w,0.05);
    (w,r)
}
#[test] fn acesa_ilumina_lado_mas_nao_emite_no_apoio() {
    let (w,_)=fixture();
    assert_eq!(w.get_block(LAMP),REDSTONE_LAMP_ON);
    assert_eq!(power_at(&w,SUPPORT),0);
}
#[test] fn bloco_alimentado_pelo_repetidor_inverte_tocha_apos_dois_ticks() {
    let (mut w,mut r)=fixture();
    assert_eq!(r.toggle_lever(&mut w,LEVER),Some(true));
    r.tick(&mut w,0.05); // agenda repetidor
    r.tick(&mut w,0.05); // repetidor espera 1 tick
    r.tick(&mut w,0.05); // repetidor emite para o apoio
    assert_eq!(w.get_block(REPEATER),repeater_block(3,1,true));
    assert_eq!(w.get_block(TORCH),REDSTONE_TORCH_ON);
    r.tick(&mut w,0.05); assert_eq!(w.get_block(TORCH),REDSTONE_TORCH_ON);
    r.tick(&mut w,0.05); assert_eq!(w.get_block(TORCH),REDSTONE_TORCH_OFF);
    assert_eq!(w.get_block(LAMP),REDSTONE_LAMP_OFF);
    assert_eq!(r.toggle_lever(&mut w,LEVER),Some(false));
    for _ in 0..5 { r.tick(&mut w,0.05); }
    assert_eq!(w.get_block(TORCH),REDSTONE_TORCH_ON);
    assert_eq!(w.get_block(LAMP),REDSTONE_LAMP_ON);
}

#[test]
fn forte_so_acima_repassa_para_po_sem_laco_no_apoio_e_atualiza_luz() {
    use jogo_voxel::block::{wire_block,wire_power,AIR};
    let (mut w,mut r)=fixture();
    w.set_block(LAMP,AIR); // Isola a luz da tocha; a lâmpada emite 15.
    w.set_block(TORCH+IVec3::new(0,1,0),STONE);
    let wire=TORCH+IVec3::new(0,2,0);
    w.set_block(wire,wire_block(0));
    r.notify(TORCH);
    r.tick(&mut w,0.05);
    assert_eq!(wire_power(w.get_block(wire)),Some(15));
    assert_eq!(power_at(&w,SUPPORT),0);
    assert_eq!(w.get_light(TORCH).1,7);
    assert_eq!(r.toggle_lever(&mut w,LEVER),Some(true));
    for _ in 0..5 { r.tick(&mut w,0.05); }
    assert_eq!(wire_power(w.get_block(wire)),Some(0));
    assert_eq!(w.get_light(TORCH).1,0);
    assert_eq!(r.pending(),0);
}

#[test]
fn pendencia_do_apoio_desfeito_nao_ressuscita_tocha() {
    use jogo_voxel::block::AIR;
    let (mut w,mut r)=fixture();
    w.set_block(REPEATER,repeater_block(3,1,true));
    r.notify(REPEATER); r.tick(&mut w,0.05);
    assert_ne!(r.pending(),0);
    w.set_block(SUPPORT,AIR);
    // Mesma remoção de dependência que a casca faz em pop_unsupported.
    w.set_block(TORCH,AIR);r.notify(SUPPORT);r.notify(TORCH);
    for _ in 0..5 { r.tick(&mut w,0.05); }
    assert_eq!(w.get_block(TORCH),AIR);
    assert_eq!(w.get_block(LAMP),REDSTONE_LAMP_OFF);
    assert_eq!(r.pending(),0);
}

#[test]
fn reabre_sem_timer_e_reconstroi_transicao_v16() {
    use jogo_voxel::save::{world_to_bytes,world_from_bytes,save_version_of};
    let (mut w,mut r)=fixture();
    assert_eq!(r.toggle_lever(&mut w,LEVER),Some(true));
    for _ in 0..3 { r.tick(&mut w,0.05); }
    assert_eq!(w.get_block(TORCH),REDSTONE_TORCH_ON);
    let bytes=world_to_bytes(&w);
    assert_eq!(save_version_of(&bytes),Some(16));
    let mut w=world_from_bytes(&bytes).unwrap();let mut r=Redstone::new();
    r.revalidate_loaded_powered_rails(&w);
    r.tick(&mut w,0.05);r.tick(&mut w,0.05);
    assert_eq!(w.get_block(TORCH),REDSTONE_TORCH_ON);
    r.tick(&mut w,0.05);
    assert_eq!(w.get_block(TORCH),REDSTONE_TORCH_OFF);
    assert_eq!(w.get_block(LAMP),REDSTONE_LAMP_OFF);
    assert_eq!(r.pending(),0);
}

#[test]
fn fonte_em_chunk_frio_nao_reacende_e_se_reconcilia_ao_voltar() {
    use jogo_voxel::chunk::ChunkPos;
    let (mut w,mut r)=fixture();
    assert_eq!(r.toggle_lever(&mut w,LEVER),Some(true));
    for _ in 0..5 {r.tick(&mut w,0.05);}
    assert_eq!(w.get_block(TORCH),REDSTONE_TORCH_OFF);
    let cp=ChunkPos::new(1,0);
    let mut east=w.remove_chunk(cp).unwrap();
    r.revalidate_powered_rails(&w,cp);
    for _ in 0..6 {r.tick(&mut w,0.05);}
    assert_eq!(w.get_block(TORCH),REDSTONE_TORCH_OFF);
    east.set(0,REPEATER.y,REPEATER.z,repeater_block(3,1,false));
    east.set(1,LEVER.y,LEVER.z,LEVER_OFF);
    w.insert_chunk(east);
    r.revalidate_powered_rails(&w,cp);
    for _ in 0..3 {r.tick(&mut w,0.05);}
    assert_eq!(w.get_block(TORCH),REDSTONE_TORCH_ON);
    assert_eq!(w.get_block(LAMP),REDSTONE_LAMP_ON);
}
