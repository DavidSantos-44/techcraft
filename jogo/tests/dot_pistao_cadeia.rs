use jogo_voxel::{block::{piston_block,BlockId,AIR,BEDROCK,BEACON,CHEST,FURNACE,GENERATOR,
    GLASS,GLOWSTONE,LEVER_OFF,LEVER_ON,OBSIDIAN,PLANKS,STONE},
    chunk::{Chunk,ChunkPos},math::{IVec3,Vec3},physics::Player,
    redstone::{Redstone,PISTON_PUSH_LIMIT},save::{game_from_bytes,world_to_bytes},world::World};

fn p(x:i32)->IVec3 {IVec3::new(x,81,8)}
fn pattern(i:usize)->BlockId {[STONE,PLANKS,GLASS][i%3]}
fn row(base:i32,n:usize)->World {
    let mut w=World::new(5);
    for x in base-1..base+17 {w.set_block_quiet(p(x)+IVec3::new(0,-1,0),STONE);}
    w.set_block_quiet(p(base),piston_block(0,2));
    w.set_block_quiet(p(base-1),LEVER_OFF);
    for i in 0..n {w.set_block_quiet(p(base+1+i as i32),pattern(i));}
    w
}
fn settle(r:&mut Redstone,w:&mut World)->Vec<IVec3> {
    let mut changes=Vec::new();
    for _ in 0..32 {
        changes.extend(r.tick(w,0.05));
        if r.pending()==0 {return changes;}
    }
    panic!("pistão não convergiu");
}
fn turn_on(r:&mut Redstone,w:&mut World,base:i32) {
    w.set_block_quiet(p(base-1),LEVER_ON);
    r.notify(p(base-1));
}
#[test]
fn zero_um_doze_movem_apenas_um_bloco_e_recolher_nao_puxa() {
    assert_eq!(PISTON_PUSH_LIMIT,12);
    for n in [0,1,12] {
        let mut w=row(4,n);
        let mut r=Redstone::new();
        turn_on(&mut r,&mut w,4);
        settle(&mut r,&mut w);
        assert_eq!(w.get_block(p(4)),piston_block(1,2));
        assert_eq!(w.get_block(p(5)),piston_block(2,2));
        for i in 0..n {assert_eq!(w.get_block(p(6+i as i32)),pattern(i));}
        assert_eq!(w.get_block(p(6+n as i32)),AIR);
        assert_eq!(settle(&mut r,&mut w),vec![]);
        r.toggle_lever(&mut w,p(3));
        settle(&mut r,&mut w);
        assert_eq!(w.get_block(p(4)),piston_block(0,2));
        assert_eq!(w.get_block(p(5)),AIR);
        for i in 0..n {assert_eq!(w.get_block(p(6+i as i32)),pattern(i));}
    }
}
#[test]
fn treze_bloqueia_sem_edicao_nem_luz_e_remover_no_fim_acorda() {
    let mut w=row(4,13);
    let mut r=Redstone::new();
    turn_on(&mut r,&mut w,4);
    let _=w.drenar_mudancas();
    assert!(settle(&mut r,&mut w).is_empty());
    assert!(w.drenar_mudancas().0.is_empty());
    assert!(r.piston_edits().is_empty());
    for i in 0..13 {assert_eq!(w.get_block(p(5+i)),pattern(i as usize));}
    assert_eq!(w.get_block(p(18)),AIR);
    // Editar longe da base ainda reavalia o mecanismo energizado.
    w.set_block_quiet(p(17),AIR);
    r.notify(p(17));
    settle(&mut r,&mut w);
    assert_eq!(w.get_block(p(4)),piston_block(1,2));
    assert_eq!(w.get_block(p(17)),pattern(11));
}
#[test]
fn inamoviveis_nao_empurram_prefixo_nem_posicao_de_inventario() {
    for obstacle in [BEDROCK,OBSIDIAN,CHEST,FURNACE,GENERATOR,BEACON] {
        let mut w=row(4,8);
        let mut r=Redstone::new();
        w.set_block_quiet(p(11),obstacle);
        turn_on(&mut r,&mut w,4);
        let _=w.drenar_mudancas();
        assert!(settle(&mut r,&mut w).is_empty(),"{obstacle:?}");
        assert!(w.drenar_mudancas().0.is_empty());
        assert_eq!(w.get_block(p(11)),obstacle);
        assert_eq!(w.get_block(p(4)),piston_block(0,2));
        for i in 0..6 {assert_eq!(w.get_block(p(5+i)),pattern(i as usize));}
    }
}
#[test]
fn fronteira_ausente_nao_gera_chunk_e_carregar_reativa() {
    let mut w=row(-15,12);
    // 12 blocos em -14..-3. A ponta do plano cruza um chunk em -1→0
    // usando a configuração separada abaixo.
    let _=w.remove_chunk(ChunkPos::new(0,0));
    w.set_block_quiet(p(-13),piston_block(0,2));
    w.set_block_quiet(p(-14),LEVER_OFF);
    for i in 0..12 {w.set_block_quiet(p(-12+i),pattern(i as usize));}
    let mut r=Redstone::new();
    turn_on(&mut r,&mut w,-13);
    assert!(settle(&mut r,&mut w).is_empty());
    assert!(w.chunk(ChunkPos::new(0,0)).is_none());
    assert_eq!(w.get_block(p(-13)),piston_block(0,2));
    w.insert_chunk(Chunk::new(ChunkPos::new(0,0)));
    r.revalidate_powered_rails(&w,ChunkPos::new(0,0));
    settle(&mut r,&mut w);
    assert_eq!(w.get_block(p(-13)),piston_block(1,2));
    assert_eq!(w.get_block(p(0)),pattern(11));
}
#[test]
fn relight_move_fonte_uma_vez_e_reabertura_nao_empurra_mais() {
    let mut w=row(14,1);
    let mut r=Redstone::new();
    w.set_block_quiet(p(15),GLOWSTONE);
    w.relight_positions(&[ChunkPos::new(0,0),ChunkPos::new(1,0)]);
    assert_eq!(w.get_light(p(15)).1,15);
    turn_on(&mut r,&mut w,14);
    let changed=settle(&mut r,&mut w);
    assert_eq!(changed,vec![p(16),p(15),p(14)]);
    assert_eq!(w.get_block(p(16)),GLOWSTONE);
    assert_eq!(w.get_light(p(16)).1,15);
    assert!(w.get_light(p(15)).1<15);
    let mut back=game_from_bytes(&world_to_bytes(&w)).unwrap().world;
    let mut fresh=Redstone::new();
    fresh.revalidate_loaded_powered_rails(&back);
    assert!(settle(&mut fresh,&mut back).is_empty());
    assert_eq!(back.get_block(p(14)),piston_block(1,2));
    assert_eq!(back.get_block(p(16)),GLOWSTONE);
    assert_eq!(back.get_block(p(17)),AIR);
    fresh.toggle_lever(&mut back,p(13));
    settle(&mut fresh,&mut back);
    assert_eq!(back.get_block(p(15)),AIR);
    assert_eq!(back.get_block(p(16)),GLOWSTONE);
    assert_eq!(back.get_light(p(16)).1,15);
}
#[test]
fn recolher_remove_apoio_e_jogador_cai_pela_fisica_existente() {
    let mut w=row(4,0);
    let mut r=Redstone::new();
    turn_on(&mut r,&mut w,4);
    settle(&mut r,&mut w);
    let mut player=Player::new(Vec3::new(5.85,82.0,8.50));
    for _ in 0..30 {player.update(&w,Vec3::ZERO,false,false,0.05);}
    assert!(player.on_ground);
    assert!((player.pos.y-82.0).abs()<0.02);
    r.toggle_lever(&mut w,p(3));
    settle(&mut r,&mut w);
    for _ in 0..30 {player.update(&w,Vec3::ZERO,false,false,0.05);}
    assert!(player.on_ground);
    assert!((player.pos.y-81.0).abs()<0.02);
}
#[test]
fn cabeca_preservada_sem_base_residente_e_limpa_no_retorno() {
    let mut w=row(15,0);
    let mut r=Redstone::new();
    turn_on(&mut r,&mut w,15);
    settle(&mut r,&mut w);
    let cp=ChunkPos::new(0,0);
    let mut base=w.remove_chunk(cp).unwrap();
    r.revalidate_powered_rails(&w,cp);
    settle(&mut r,&mut w);
    assert_eq!(w.get_block(p(16)),piston_block(2,2));
    base.set(15,81,8,AIR);
    w.insert_chunk(base);
    r.revalidate_powered_rails(&w,cp);
    settle(&mut r,&mut w);
    assert_eq!(w.get_block(p(16)),AIR);
}

#[test]
fn bloco_movido_atualiza_circuito_distante_e_sinal_fica_apos_recolher() {
    use jogo_voxel::block::{repeater_block,REDSTONE_LAMP_OFF,REDSTONE_LAMP_ON};
    let mut w=row(4,1);
    let mut r=Redstone::new();
    let input=IVec3::new(6,81,6);
    let repeater=IVec3::new(6,81,7);
    let lamp=IVec3::new(6,81,9);
    w.set_block_quiet(input,LEVER_OFF);
    w.set_block_quiet(repeater,repeater_block(1,1,false));
    w.set_block_quiet(lamp,REDSTONE_LAMP_OFF);
    r.toggle_lever(&mut w,input);
    settle(&mut r,&mut w);
    assert_eq!(w.get_block(lamp),REDSTONE_LAMP_OFF);
    turn_on(&mut r,&mut w,4);
    settle(&mut r,&mut w);
    assert_eq!(w.get_block(p(6)),STONE);
    assert_eq!(w.get_block(lamp),REDSTONE_LAMP_ON);
    r.toggle_lever(&mut w,p(3));
    settle(&mut r,&mut w);
    assert_eq!(w.get_block(p(5)),AIR);
    assert_eq!(w.get_block(lamp),REDSTONE_LAMP_ON);
}

#[test]
fn doze_na_costura_so_depois_de_remover_decimo_terceiro_e_sem_extensao_fantasma() {
    let mut w=row(14,13);
    let mut r=Redstone::new();
    turn_on(&mut r,&mut w,14);
    let snapshot=|world:&World| (14..=29).map(|x|world.get_block(p(x))).collect::<Vec<_>>();
    let a=snapshot(&w);
    let _=w.drenar_mudancas();
    assert!(settle(&mut r,&mut w).is_empty());
    assert!(w.drenar_mudancas().0.is_empty());
    assert_eq!(snapshot(&w),a);
    w.set_block_quiet(p(27),OBSIDIAN);
    r.notify(p(27));
    let b=snapshot(&w);
    let _=w.drenar_mudancas();
    assert!(settle(&mut r,&mut w).is_empty());
    assert!(w.drenar_mudancas().0.is_empty());
    assert_eq!(snapshot(&w),b);
    assert_eq!(w.get_block(p(13)),LEVER_ON);
    w.set_block_quiet(p(27),AIR);
    r.notify(p(27));
    settle(&mut r,&mut w);
    assert_eq!(w.get_block(p(14)),piston_block(1,2));
    for i in 0..12 {assert_eq!(w.get_block(p(16+i)),pattern(i as usize));}
    let active=snapshot(&w);
    let mut reopened=game_from_bytes(&world_to_bytes(&w)).unwrap().world;
    let mut rs=Redstone::new();
    rs.revalidate_loaded_powered_rails(&reopened);
    assert!(settle(&mut rs,&mut reopened).is_empty());
    assert_eq!(snapshot(&reopened),active);
    rs.toggle_lever(&mut reopened,p(13));
    settle(&mut rs,&mut reopened);
    let retracted=snapshot(&reopened);
    assert_eq!(retracted[0],piston_block(0,2));
    assert_eq!(retracted[1],AIR);
    assert_eq!(retracted[2..],active[2..]);
    for _ in 0..20 {assert!(rs.tick(&mut reopened,0.05).is_empty());}
    assert_eq!(snapshot(&reopened),retracted);
}
#[test]
fn fonte_de_agua_substituivel_permanece_a_regra_anterior_do_techcraft() {
    use jogo_voxel::block::WATER;
    let mut w=row(4,0);
    let mut r=Redstone::new();
    w.set_block_quiet(p(5),WATER);
    turn_on(&mut r,&mut w,4);
    settle(&mut r,&mut w);
    assert_eq!(w.get_block(p(5)),piston_block(2,2));
    assert_eq!(w.get_block(p(6)),AIR);
}
