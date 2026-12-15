use jogo_voxel::{block::{door_block, door_info, LEVER_OFF, LEVER_ON, STONE}, building::toggle_door, math::IVec3, redstone::{power_at,Redstone}, world::World};
const LOWER: IVec3=IVec3::new(15,100,1);
const UPPER: IVec3=IVec3::new(15,101,1);
const SOURCE: IVec3=IVec3::new(16,101,1);
fn setup()->(World,Redstone) {
    let mut w=World::new(22);
    w.set_block(LOWER+IVec3::new(0,-1,0),STONE);
    w.set_block(LOWER,door_block(false,false,1));
    w.set_block(UPPER,door_block(true,false,1));
    w.set_block(SOURCE,LEVER_OFF);
    let mut r=Redstone::new();
    r.notify(SOURCE);r.tick(&mut w,0.05);
    (w,r)
}
fn assert_pair(w:&World,open:bool) {
    assert_eq!(door_info(w.get_block(LOWER)),Some((false,open,1)));
    assert_eq!(door_info(w.get_block(UPPER)),Some((true,open,1)));
}
#[test] fn fonte_de_redstone_na_metade_superior_em_outro_chunk() {
    let (mut w,mut r)=setup();
    w.set_block(SOURCE,LEVER_ON);r.notify(SOURCE);
    assert_eq!(power_at(&w,UPPER),15);
    r.tick(&mut w,0.05);
    assert_pair(&w,true);
    w.set_block(SOURCE,LEVER_OFF);r.notify(SOURCE);r.tick(&mut w,0.05);
    assert_pair(&w,false);
}
#[test] fn manual_aciona_o_par_e_notificacao_sem_energia_respeita_estado() {
    let (mut w,mut r)=setup();
    assert_eq!(toggle_door(&mut w,UPPER),Some(true));
    r.notify(SOURCE);r.notify(UPPER);r.tick(&mut w,0.05);
    assert_pair(&w,true);
}

#[test]
fn fechamento_manual_energizado_sobrevive_save_e_nova_borda() {
    use jogo_voxel::{block::door_powered,save::{world_to_bytes,world_from_bytes,save_version_of}};
    let (mut w,mut r)=setup();
    w.set_block(SOURCE,LEVER_ON);r.notify(SOURCE);r.tick(&mut w,0.05);
    assert_eq!(toggle_door(&mut w,LOWER),Some(false));
    r.notify(UPPER); assert!(r.tick(&mut w,0.05).is_empty()); assert_pair(&w,false);
    assert!(door_powered(w.get_block(LOWER)) && door_powered(w.get_block(UPPER)));
    let before=world_to_bytes(&w); assert_eq!(save_version_of(&before),Some(29));
    let mut w=world_from_bytes(&before).unwrap();
    let mut r=Redstone::new();
    r.revalidate_loaded_powered_rails(&w);r.tick(&mut w,0.05);
    assert_eq!(before,world_to_bytes(&w)); assert_pair(&w,false);
    w.set_block(SOURCE,LEVER_OFF);r.notify(SOURCE);r.tick(&mut w,0.05);
    assert_pair(&w,false);assert!(!door_powered(w.get_block(LOWER)));
    assert_eq!(save_version_of(&world_to_bytes(&w)),Some(16));
    w.set_block(SOURCE,LEVER_ON);r.notify(SOURCE);r.tick(&mut w,0.05);
    assert_pair(&w,true);
}

#[test]
fn descida_espera_fronteira_fria_e_converge_ao_reaparecer() {
    use jogo_voxel::{block::door_powered,chunk::ChunkPos};
    let (mut w,mut r)=setup();
    let cp=ChunkPos::from_world(SOURCE.x,SOURCE.z);
    w.set_block(SOURCE,LEVER_ON);r.notify(SOURCE);r.tick(&mut w,0.05);
    let mut chunk=w.remove_chunk(cp).unwrap();
    r.revalidate_powered_rails(&w,cp); r.tick(&mut w,0.05);
    assert_pair(&w,true);assert!(door_powered(w.get_block(LOWER)));
    chunk.set(0,SOURCE.y,SOURCE.z,LEVER_OFF);
    w.insert_chunk(chunk);
    r.revalidate_powered_rails(&w,cp); r.tick(&mut w,0.05);
    assert_pair(&w,false);assert!(!door_powered(w.get_block(LOWER)));
}

#[test]
fn coloca_energizada_e_quebra_apoio_sem_perder_drop() {
    use jogo_voxel::{block::{door_powered, AIR},building::{place_door,prune_door_at_support}};
    let (mut w, mut r)=setup();
    w.set_block(LOWER,AIR);w.set_block(UPPER,AIR);
    w.set_block(SOURCE,LEVER_ON);assert!(place_door(&mut w,LOWER,1));
    assert_pair(&w,true);assert!(door_powered(w.get_block(LOWER)));
    let floor=LOWER+IVec3::new(0,-1,0);
    w.set_block(floor,AIR);
    let event=prune_door_at_support(&mut w,floor).unwrap();
    assert_eq!((event.lower,event.upper),(LOWER,Some(UPPER)));
    assert!(prune_door_at_support(&mut w,floor).is_none());
    r.notify(SOURCE);r.tick(&mut w,0.05);
    assert_eq!((w.get_block(LOWER),w.get_block(UPPER)),(AIR,AIR));
}

#[test]
fn variantes_preservam_colisao_definicao_e_loot() {
    use jogo_voxel::{block::{door_block_with_power,is_full_cube,shape_boxes,BlockRegistry},vanilla_loot::{block_vanilla_id,block_state_props}};
    let reg=BlockRegistry::new();
    for facing in 0..4 { for open in [false,true] { for upper in [false,true] {
        let a=door_block(upper,open,facing);
        let b=door_block_with_power(upper,open,facing,true);
        assert_eq!(door_info(a),door_info(b));
        assert!(!is_full_cube(b));
        let a_boxes=shape_boxes(a);
        let b_boxes=shape_boxes(b);
        assert_eq!(a_boxes,b_boxes);
        assert_eq!(reg.get(a).tiles,reg.get(b).tiles);
        assert_eq!(block_vanilla_id(a),block_vanilla_id(b));
        assert_eq!(block_state_props(a),block_state_props(b));
    }}}
}
