use std::{fs::File,io::{BufWriter,Write}};
use jogo_voxel::{
    block::{repeater_block,wire_block,AIR,GLASS,GLOWSTONE,LEVER_OFF,REDSTONE_LAMP_OFF,REDSTONE_TORCH_ON,STONE},
    chunk::{ChunkPos,CHUNK_SIZE,WORLD_HEIGHT},
    math::IVec3,meshing::{mesh_chunk,Vertex},redstone::Redstone,world::World,
};
const Y:i32=81;
fn p(x:i32,z:i32)->IVec3{IVec3::new(x,Y,z)}
fn u32le(w:&mut impl Write,x:u32)->std::io::Result<()> {w.write_all(&x.to_le_bytes())}
fn vertex(w:&mut impl Write,v:Vertex)->std::io::Result<()> {
    for value in v.position.into_iter().chain(v.normal).chain(v.color).chain(v.uv).chain(v.light) {
        u32le(w,value.to_bits())?;
    }
    u32le(w,v.tile)
}
fn main()->std::io::Result<()> {
    let out=std::env::args_os().nth(1).expect("caminho da captura");
    let mut proof=BufWriter::new(File::create(out)?);
    let mut world=World::new(9);
    let mut rs=Redstone::new();
    for x in 10..22 {
        for z in 5..12 {world.set_block_quiet(p(x,z)+IVec3::new(0,-1,0),STONE);}
    }
    world.set_block_quiet(p(13,7),LEVER_OFF);
    world.set_block_quiet(p(14,7),repeater_block(2,2,false));
    world.set_block_quiet(p(15,7),STONE);
    for x in 16..20 {world.set_block_quiet(p(x,7),wire_block(0));}
    world.set_block_quiet(p(20,7),REDSTONE_LAMP_OFF);
    world.set_block_quiet(p(15,10),REDSTONE_TORCH_ON);
    world.set_block_quiet(p(16,10),GLASS);
    let glowstone=p(21,13);
    world.set_block_quiet(glowstone,GLOWSTONE);
    let chunks=[ChunkPos::new(0,0),ChunkPos::new(1,0)];
    world.relight_positions(&chunks);
    for action in 0..4 {
        rs.toggle_lever(&mut world,p(13,7));
        for phase_tick in 0..24 {
            if action==1 && phase_tick==1 {
                assert_eq!(world.get_light(glowstone).1,15);
                world.set_block(glowstone,AIR);
            }
            let changes=rs.tick(&mut world,0.05);
            u32le(&mut proof,changes.len() as u32)?;
            for v in changes {for a in [v.x,v.y,v.z]{u32le(&mut proof,a as u32)?;}}
            if rs.pending()==0 {break;}
        }
        assert_eq!(rs.pending(),0);
        assert_eq!(world.get_light(p(15,10)).1,7);
        assert_eq!(world.get_light(p(20,7)).1,if action % 2 == 0 {15} else {0});
        if action>0 {
            assert_eq!(world.get_block(glowstone),AIR);
            assert!(world.get_light(glowstone).1 <= 8, "glowstone apagada ressuscitou");
            if action%2==1 { assert_eq!(world.get_light(glowstone).1,0); }
        }
        for cp in chunks {
            let (ox,oz)=cp.origin();
            for y in 0..WORLD_HEIGHT {for z in 0..CHUNK_SIZE {for x in 0..CHUNK_SIZE {
                let pos=IVec3::new(ox+x,y,oz+z);
                proof.write_all(&world.get_block(pos).0.to_le_bytes())?;
                let (sky,block)=world.get_light(pos);
                proof.write_all(&[sky,block])?;
            }}}
            let chunk=world.chunk(cp).unwrap();
            let mesh=mesh_chunk(chunk,&world.registry,|p|world.get_block(p),|p|world.get_light(p));
            for pass in [mesh.vertices,mesh.transparent_vertices] {
                u32le(&mut proof,pass.len() as u32)?;
                for v in pass {vertex(&mut proof,v)?;}
            }
            for pass in [mesh.indices,mesh.transparent_indices] {
                u32le(&mut proof,pass.len() as u32)?;
                for v in pass {u32le(&mut proof,v)?;}
            }
        }
    }
    proof.flush()?;
    Ok(())
}
