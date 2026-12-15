use jogo_voxel::{
    block::{is_full_cube, repeater_block, repeater_state, wire_block, wire_power, AIR, LEVER_ON, LEVER_OFF, REDSTONE_LAMP_OFF, REDSTONE_LAMP_ON, STONE},
    crafting::{recipes, CraftingGrid},
    item::{ItemRegistry, ItemStack, ITEM_REDSTONE, ITEM_REDSTONE_TORCH, ITEM_REPEATER, ITEM_STONE},
    math::IVec3,
    redstone::{power_at, repeater_locked, Redstone},
    save::{game_from_bytes, world_to_bytes},
    world::World,
};

fn at(x:i32,z:i32)->IVec3 { IVec3::new(x,81,z) }
fn fixture()->World {
    let mut w=World::new(19);
    for x in 12..20 {
        for z in 5..11 { w.set_block_quiet(IVec3::new(x,80,z),STONE); }
    }
    w
}
fn tick(rs:&mut Redstone,w:&mut World,n:usize) {
    for _ in 0..n { rs.tick(w,0.05); }
}
fn set(w:&mut World,r:&mut Redstone,pos:IVec3,id:jogo_voxel::block::BlockId) {
    w.set_block_quiet(pos,id); r.notify(pos); r.tick(w,0.0);
}
fn lit(w:&World,pos:IVec3)->bool { repeater_state(w.get_block(pos)).unwrap().powered }

#[test]
fn restaura_fio_fraco_a_15_so_para_frente_e_atrasa_ambas_bordas() {
    for delay in 1..=4 {
        let (mut w,mut rs)=(fixture(),Redstone::new());
        let (rep,back,front,side)=(at(15,8),at(14,8),at(16,8),at(15,9));
        w.set_block_quiet(rep,repeater_block(2,delay,false));
        w.set_block_quiet(front,wire_block(0));
        w.set_block_quiet(side,REDSTONE_LAMP_OFF);
        // Potência fraca fica estável com uma segunda ponta forte no
        // início do circuito. Use o circuito diagonal curto desta fixture.
        w.set_block_quiet(at(12,8),LEVER_ON);
        w.set_block_quiet(at(13,8),wire_block(0));
        set(&mut w,&mut rs,back,wire_block(0));
        assert_eq!(wire_power(w.get_block(back)),Some(14));
        tick(&mut rs,&mut w,usize::from(delay)*2-1);
        assert!(!lit(&w,rep));
        tick(&mut rs,&mut w,1);
        assert!(lit(&w,rep));
        assert_eq!(wire_power(w.get_block(front)),Some(15));
        assert_eq!(power_at(&w,side),0);
        assert_eq!(w.get_block(side),REDSTONE_LAMP_OFF);
        set(&mut w,&mut rs,at(12,8),LEVER_OFF);
        tick(&mut rs,&mut w,usize::from(delay)*2-1);
        assert!(lit(&w,rep));
        tick(&mut rs,&mut w,1);
        assert!(!lit(&w,rep));
        assert_eq!(wire_power(w.get_block(front)),Some(0));
        assert_eq!(rs.pending(),0);
    }
}
#[test]
fn trava_so_com_repetidor_lateral_orientado_e_conserva_saida() {
    let (mut w,mut rs)=(fixture(),Redstone::new());
    let (rep,back,front,side)=(at(15,8),at(14,8),at(16,8),at(15,7));
    w.set_block_quiet(rep,repeater_block(2,1,false));
    w.set_block_quiet(front,REDSTONE_LAMP_OFF);
    set(&mut w,&mut rs,side,LEVER_ON);
    assert!(!repeater_locked(&w,rep));
    tick(&mut rs,&mut w,2);
    assert!(!lit(&w,rep));
    set(&mut w,&mut rs,side,repeater_block(2,1,true));
    assert!(!repeater_locked(&w,rep));
    set(&mut w,&mut rs,at(15,6),LEVER_ON);
    set(&mut w,&mut rs,side,repeater_block(1,1,true));
    assert!(repeater_locked(&w,rep));
    set(&mut w,&mut rs,back,LEVER_ON);
    tick(&mut rs,&mut w,8);
    assert!(!lit(&w,rep));
    set(&mut w,&mut rs,side,AIR);
    tick(&mut rs,&mut w,2);
    assert!(lit(&w,rep));
    assert_eq!(w.get_block(front),REDSTONE_LAMP_ON);
    set(&mut w,&mut rs,side,repeater_block(1,1,true));
    set(&mut w,&mut rs,back,LEVER_OFF);
    tick(&mut rs,&mut w,8);
    assert!(lit(&w,rep));
    set(&mut w,&mut rs,side,AIR);
    tick(&mut rs,&mut w,2);
    assert!(!lit(&w,rep));
}
#[test]
fn pulso_curto_tem_saida_e_remocao_cancela_sem_ressuscitar() {
    let (mut w,mut rs)=(fixture(),Redstone::new());
    let (rep,back)=(at(15,8),at(14,8));
    w.set_block_quiet(rep,repeater_block(2,3,false));
    set(&mut w,&mut rs,back,LEVER_ON);
    tick(&mut rs,&mut w,1);
    set(&mut w,&mut rs,back,LEVER_OFF);
    tick(&mut rs,&mut w,5);
    assert!(lit(&w,rep));
    tick(&mut rs,&mut w,5);
    assert!(lit(&w,rep));
    tick(&mut rs,&mut w,1);
    assert!(!lit(&w,rep));
    set(&mut w,&mut rs,back,LEVER_ON);
    set(&mut w,&mut rs,rep,AIR);
    tick(&mut rs,&mut w,12);
    assert_eq!(w.get_block(rep),AIR);
    assert_eq!(rs.pending(),0);
}
#[test]
fn estado_ciclo_save_costura_e_reconciliacao() {
    let (mut w,mut rs)=(fixture(),Redstone::new());
    let rep=at(16,8);
    w.set_block_quiet(rep,repeater_block(2,1,true));
    for delay in [2,3,4,1,2,3,4] {
        assert!(rs.cycle_repeater(&mut w,rep));
        let state=repeater_state(w.get_block(rep)).unwrap();
        assert_eq!((state.facing,state.delay,state.powered),(2,delay,true));
    }
    let mut restored=game_from_bytes(&world_to_bytes(&w)).unwrap().world;
    assert_eq!(restored.get_block(rep),repeater_block(2,4,true));
    let mut runtime=Redstone::new();
    runtime.revalidate_loaded_powered_rails(&restored);
    runtime.tick(&mut restored,0.0);
    tick(&mut runtime,&mut restored,7);
    assert!(lit(&restored,rep));
    tick(&mut runtime,&mut restored,1);
    assert!(!lit(&restored,rep));
    assert_eq!(runtime.pending(),0);
}
#[test]
fn receita_e_ids_apenas_append_e_apoio() {
    let mut w=fixture();
    let floor=at(15,8)+IVec3::new(0,-1,0);
    let supported=jogo_voxel::building::repeater_floor_supported;
    assert!(supported(&w,floor));
    w.set_block_quiet(floor,repeater_block(0,1,false));
    assert!(!supported(&w,floor));
    w.set_block_quiet(floor,AIR);
    assert!(!supported(&w,floor));
    let items=ItemRegistry::new();
    let mut grid=CraftingGrid::new(3,3);
    for (i,item) in [ITEM_REDSTONE_TORCH,ITEM_REDSTONE,ITEM_REDSTONE_TORCH,ITEM_STONE,ITEM_STONE,ITEM_STONE].into_iter().enumerate(){
        grid.cells[i]=Some(ItemStack::new(&items,item,1));
    }
    let all=recipes();
    assert_eq!(grid.craft_once(&all,&items),Some(ItemStack::new(&items,ITEM_REPEATER,1)));
    assert_eq!(w.registry.get(jogo_voxel::block::BlockId(329)).name,"lanterna de abobora");
    for facing in 0..4 {
        for delay in 1..=4 {
            for power in [false,true] {
                let id=repeater_block(facing,delay,power);
                let state=repeater_state(id).unwrap();
                assert_eq!((state.facing,state.delay,state.powered),(facing,delay,power));
                assert!(!is_full_cube(id));
                assert!(jogo_voxel::building::needs_floor_support(id));
                assert_eq!(w.registry.get(id).name,"repetidor de redstone");
            }
        }
    }
}
