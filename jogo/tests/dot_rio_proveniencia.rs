use jogo_voxel::block::{is_water, AIR, STONE, WATER};
use jogo_voxel::chunk::{Chunk, ChunkPos, WORLD_HEIGHT};
use jogo_voxel::generation::generate_chunk;
use jogo_voxel::geography::{river_at, SEA_LEVEL};
use jogo_voxel::biome::climate_at_height;

#[test]
fn corrente_vem_do_canal_e_nao_e_transferida_ao_balde() {
    let (mut marked, mut cold_marked) = (0, 0);
    let mut examples = Vec::new();
    for (seed, bx, bz) in [(0, -436, -272), (10972397103727567392_u64, -3592, -753)] {
        let base = ChunkPos::from_world(bx, bz);
        for dz in -2..=2 {
            for dx in -2..=2 {
                let mut chunk = generate_chunk(seed, base.offset(dx, dz));
                let (ox, oz) = chunk.pos.origin();
                for z in 0..16 {
                    for x in 0..16 {
                        for y in SEA_LEVEL+1..WORLD_HEIGHT {
                            let dir = chunk.river_surface_current(x,y,z);
                            if dir==0 {continue}
                            assert!((1..=8).contains(&dir) && is_water(chunk.get(x,y,z)));
                            assert!(river_at(seed,ox+x,oz+z).unwrap().current_direction().is_some());
                            assert_eq!(chunk.river_surface_current(x,y-1,z), 0);
                            marked+=1;
                            if climate_at_height(seed,ox+x,oz+z,y).temperature < 0.28 {
                                cold_marked+=1;
                                if examples.len()<3 {examples.push((seed,ox+x,y,oz+z));}
                            }
                            let side_y = WORLD_HEIGHT - 1;
                            let old = chunk.get(x,side_y,z);
                            chunk.set(x,side_y,z,STONE);
                            assert_eq!(chunk.river_surface_current(x,y,z),dir);
                            chunk.set(x,side_y,z,old);
                            chunk.set(x,y,z,AIR);
                            chunk.set(x,y,z,WATER);
                            assert_eq!(chunk.river_surface_current(x,y,z),0);
                        }
                    }
                }
            }
        }
    }
    eprintln!("{marked} colunas marcadas; {cold_marked} frias; exemplos {examples:?}");
    assert!(marked>0 && cold_marked>0);
}

#[test]
fn agua_parada_sem_marca() {
    let mut c = Chunk::new(ChunkPos::from_world(0,0));
    c.set(0,SEA_LEVEL,0,WATER);
    assert_eq!(c.river_surface_current(0,SEA_LEVEL,0),0);
}

#[test]
fn rio_frio_emite_corrente_na_malha_do_streaming() {
    use jogo_voxel::meshing::{mesh_snapshot_sections, ChunkSnapshot};
    use jogo_voxel::world::World;
    let seed=10972397103727567392;
    let pos=ChunkPos::from_world(-3592,-753);
    let positions=(0..9).map(|i|pos.offset(i%3-1,i/3-1)).collect::<Vec<_>>();
    let mut world=World::new(seed);
    world.insert_chunks_batch(positions.into_iter().map(|pos|generate_chunk(seed,pos)).collect());
    let chunk=world.chunk(pos).unwrap();
    let snap=ChunkSnapshot::capture_tinted(chunk, |p|world.get_block(p), |p|world.get_light(p), Some(seed));
    let meshes=mesh_snapshot_sections(&snap,&world.registry);
    let mut moving=0;
    for mesh in &meshes {
        for face in mesh.transparent_vertices.chunks_exact(4) {
            let code=(face[0].tile >> 16)&15;
            if code==0 {continue}
            assert_eq!(face[0].tile & 65535, 11);
            assert!(face.iter().all(|v| ((v.tile>>16)&15)==code));
            if code<=8 { moving+=1; }
        }
        assert!(mesh.vertices.iter().all(|v| (v.tile >> 16)==0));
    }
    eprintln!("rio frio: {moving} quads de superfície com corrente");
    assert!(moving>0);
}

#[test]
fn metadado_de_rio_sobrevive_a_save_e_balde_na_mesma_celula_nao_herda() {
    use jogo_voxel::{math::IVec3, save::{world_to_bytes,world_from_bytes},world::World};
    let pos=ChunkPos::from_world(-3592,-753);
    let mut world=World::new(10972397103727567392);
    let chunk=generate_chunk(world.seed,pos);
    let mut samples=Vec::new();
    for z in 0..16 {for x in 0..16 {for y in SEA_LEVEL+1..WORLD_HEIGHT {
        let d=chunk.river_surface_current(x,y,z);
        if d!=0 {samples.push((x,y,z,d));}
    }}}
    assert!(samples.len()>1);
    let (ox,oz)=pos.origin();
    world.insert_chunk(chunk);
    let (x,y,z,_)=samples.remove(0);
    let p=IVec3::new(ox+x,y,oz+z);
    world.set_block(p,AIR);
    world.set_block(p,WATER);
    let data=world_to_bytes(&world);
    assert_eq!(data,world_to_bytes(&world),"save não determinístico");
    let again=world_from_bytes(&data).unwrap();
    let restored=again.chunk(pos).unwrap();
    assert_eq!(restored.river_surface_current(x,y,z),0);
    for (x,y,z,code) in samples {
        assert_eq!(restored.river_surface_current(x,y,z),code);
    }
    assert_eq!(restored.blocks(),world.chunk(pos).unwrap().blocks());
}
