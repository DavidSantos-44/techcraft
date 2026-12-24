use jogo_voxel::{
    block::{AIR,GLOWSTONE,GRAVEL,SAND,STONE,TORCH},
    chunk::{Chunk,ChunkPos},
    falling_blocks::FallingRuntime,
    fluid::FluidSystem,
    math::IVec3,
    save::{game_from_bytes,world_to_bytes},
    world::World,
};
fn p(x:i32,y:i32,z:i32)->IVec3{IVec3::new(x,y,z)}

#[test]
fn casca_retoma_voo_real_e_produz_drop_uma_vez() {
    let (mut w,mut runtime)=(World::new(7),FallingRuntime::default());
    let src=p(16,104,8);
    let support=p(16,103,8);
    let base=p(16,80,8);
    let cold=ChunkPos::new(1,0);
    w.set_block_quiet(src,GRAVEL);
    w.set_block_quiet(support,STONE);
    w.set_block_quiet(base,STONE);
    w.set_block_quiet(p(16,81,8),TORCH);
    w.set_block(support,AIR);
    runtime.notice(&w,support,true);
    for _ in 0..10 {let _=runtime.advance(&mut w,0.05,|_|true);}
    let flying=runtime.active()[0];
    assert!(flying.y<src.y as f32);
    runtime.unloaded(cold);
    for _ in 0..10 {let _=runtime.advance(&mut w,0.05,|_|false);}
    assert_eq!(runtime.active(),&[flying]);
    assert!(w.set_falling_records(&runtime.saved_records(&w).unwrap()));
    let mut world=game_from_bytes(&world_to_bytes(&w)).unwrap().world;
    let mut restored=FallingRuntime::restore(&world.take_falling_records()).unwrap();
    assert_eq!(restored.active(),&[flying]);
    restored.suspend_all();
    restored.loaded(&world,cold);
    let mut drops=Vec::new();
    for _ in 0..100 {
        drops.extend(restored.advance(&mut world,0.05,|_|true).drops);
    }
    assert_eq!(drops.len(),1);
    assert_eq!(drops[0].block,GRAVEL);
    assert_eq!(world.get_block(src),AIR);
    assert_eq!(world.get_block(p(16,81,8)),TORCH);
    assert!(restored.saved_records(&world).unwrap().is_empty());
}
#[test]
fn relight_orcado_nao_ressuscita_rascunho_antigo_e_preserva_luz_final() {
    let (mut w,mut runtime,mut fluids)=(World::new(7),FallingRuntime::default(),FluidSystem::new());
    let a=ChunkPos::new(0,0);
    let b=ChunkPos::new(1,0);
    w.insert_chunk(Chunk::new(a));w.insert_chunk(Chunk::new(b));
    let glow=p(15,79,8);
    let src=p(16,84,8);
    let base=p(16,78,8);
    w.set_block_quiet(glow,GLOWSTONE);
    w.set_block_quiet(src,SAND);
    w.set_block_quiet(base,STONE);
    w.relight_positions(&[a,b]);
    assert_eq!(w.get_light(glow).1,15);
    fluids.notify_external_voxel_light(&mut w,&[glow]);
    fluids.process_light_units_for_mesh(&mut w,Some(b),1);
    w.set_block_quiet(glow,AIR);
    fluids.notify_external_voxel_light(&mut w,&[glow]);
    runtime.notice(&w,src,true);
    for _ in 0..80 {
        let step=runtime.advance(&mut w,0.05,|_|true);
        fluids.notify_external_voxel_light(&mut w,&step.changed);
        fluids.process_light_units_for_mesh(&mut w,Some(b),1);
    }
    assert_eq!(fluids.light_backlog(),0);
    assert_eq!(w.get_block(p(16,79,8)),SAND);
    assert_eq!(w.get_light(glow).1,0);
    let sample=|w:&World| (14..=17).flat_map(|x|(77..86).map(move|y|w.get_light(p(x,y,8)))).collect::<Vec<_>>();
    let deferred=sample(&w);
    w.relight_positions(&[a,b]);
    assert_eq!(sample(&w),deferred);
}
#[test]
fn relogio_fixo_independe_dos_tres_fps() {
    for hz in [60,120,180] {
        let (mut w,mut r)=(World::new(7),FallingRuntime::default());
        let src=p(7,90,8);
        let dest=p(7,81,8);
        w.set_block_quiet(p(7,80,8),STONE);
        w.set_block_quiet(src,SAND);
        r.notice(&w,src,true);
        let mut changed=Vec::new();
        for _ in 0..hz*2 {
            changed.extend(r.advance(&mut w,1./hz as f32,|_|true).changed);
        }
        assert_eq!(changed,vec![src,dest]);
        assert_eq!(w.get_block(dest),SAND);
    }
}
