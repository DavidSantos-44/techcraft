//! Regressão da retirada da fonte durante relight parcial e chegada
//! diagonal. Usa o mesmo orçamento em unidades, sem esconder luz antiga.
use jogo_voxel::{block::{AIR,GLOWSTONE},chunk::{Chunk,ChunkPos},fluid::FluidSystem,math::IVec3,world::World};

#[test]
fn fonte_de_canto_removida_nao_ressuscita_apos_reluz_interrompido() {
    let mut w=World::new(0);let a=ChunkPos::new(0,0);let east=a.offset(1,0);let south=a.offset(0,1);let diagonal=a.offset(1,1);
    for p in [a,east,south]{w.insert_chunk(Chunk::new(p));}
    let source=IVec3::new(15,80,15);let neighbour=IVec3::new(16,80,15);let corner=IVec3::new(16,80,16);
    w.set_block_quiet(source,GLOWSTONE);w.relight_positions(&[a,east,south]);assert_eq!(w.get_light(neighbour).1,14);
    let mut f=FluidSystem::new();f.notify_external_voxel_light(&mut w,&[source]);
    f.process_light_units_for_mesh(&mut w,Some(diagonal),4); // 3 rascunhos + fase2 parcial
    w.insert_chunk(Chunk::new(diagonal));
    w.set_block_quiet(source,AIR);f.notify_external_voxel_light(&mut w,&[source]);
    for _ in 0..120 {if f.light_backlog()==0{break;}f.process_light_units_for_mesh(&mut w,Some(diagonal),1);}
    assert_eq!(f.light_backlog(),0);
    assert_eq!(w.get_light(source).1,0);assert_eq!(w.get_light(neighbour).1,0);assert_eq!(w.get_light(corner).1,0);
    // A área local não contém outra fonte; nenhuma célula pode receber
    // luz de bloco, nem após o fechamento da fila nem depois de relight.
    let mut before=Vec::new();for z in 0..32{for y in 65..96{for x in 0..32{
        let l=w.get_light(IVec3::new(x,y,z));assert_eq!(l.1,0);before.push(l);
    }}}
    w.relight_positions(&[a,east,south,diagonal]);let mut after=Vec::new();for z in 0..32{for y in 65..96{for x in 0..32{after.push(w.get_light(IVec3::new(x,y,z)));}}}
    assert_eq!(before,after);
    println!("SPRING_RELIGHT_REMOVE_CORNER_OK adjacent=14_to_0 diagonal=0 backlog=0");
}
