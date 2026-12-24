use jogo_voxel::{
    block::{BlockId, AIR, GLASS, STONE, STONE_SLAB_BOTTOM, TORCH, WATER},
    chunk::{Chunk, ChunkPos, WORLD_HEIGHT},
    dimension::Dimension,
    generation::generate_chunk,
    math::IVec3,
    world::World,
};

fn reference(world: &World, x: i32, z: i32) -> i32 {
    for y in (0..WORLD_HEIGHT).rev() {
        if world.is_solid(IVec3::new(x, y, z)) {
            return y;
        }
    }
    -1
}

fn populated() -> World {
    let mut world = World::new(61);
    let chunks = (-2..=1)
        .flat_map(|z| (-1..=2).map(move |x| generate_chunk(61, ChunkPos::new(x, z))))
        .collect();
    world.insert_chunks_batch(chunks);
    world
}

#[test]
fn altura_igual_ao_acesso_antigo_em_terreno_real_e_chunks_ausentes() {
    let world = populated();
    for z in -34..34 {
        for x in -18..50 {
            assert_eq!(
                world.surface_height(x, z),
                reference(&world, x, z),
                "{x},{z}"
            );
        }
    }
}

#[test]
fn altura_distingue_solido_de_opaco_e_nao_fica_velha_em_edicao() {
    for dimension in Dimension::ALL {
        let mut world = World::new_dimension(7, dimension);
        let p = |y| IVec3::new(-16, y, -1);
        assert_eq!(world.surface_height(-16, -1), -1);
        world.insert_chunk(Chunk::new(ChunkPos::from_world(-16, -1)));
        assert_eq!(world.surface_height(-16, -1), -1);
        for (y, block) in [
            (0, STONE),
            (31, GLASS),
            (32, STONE_SLAB_BOTTOM),
            (191, TORCH),
            (224, WATER),
            (253, BlockId(u16::MAX)),
            (255, GLASS),
            (255, AIR),
            (32, AIR),
            (31, AIR),
            (0, AIR),
        ] {
            world.set_block_quiet(p(y), block);
            assert_eq!(world.surface_height(-16, -1), reference(&world, -16, -1));
            assert_eq!(world.surface_height(-15, -1), -1);
        }
        let key = ChunkPos::from_world(-16, -1);
        world.set_block_quiet(p(255), STONE);
        let chunk = world.remove_chunk(key).unwrap();
        assert_eq!(world.surface_height(-16, -1), -1);
        world.insert_chunk(chunk);
        assert_eq!(world.surface_height(-16, -1), 255);
    }
}

#[test]
#[ignore = "benchmark local da consulta CPU; não mede FPS"]
fn mede_altura_superficie_mesmas_colunas() {
    use std::{hint::black_box, time::Instant};
    let world = populated();
    // Batches mix resident and missing columns near actual chunk boundaries.
    let cols: Vec<_> = (-34..34)
        .flat_map(|z| (-18..50).map(move |x| (x, z)))
        .collect();
    let mut old_ns = Vec::new();
    let mut new_ns = Vec::new();
    let run = |read: fn(&World, i32, i32) -> i32| {
        let started = Instant::now();
        let mut sum = 0;
        for &(x, z) in black_box(&cols) {
            sum += black_box(read(black_box(&world), x, z));
        }
        (started.elapsed().as_nanos(), sum)
    };
    let (_, warm) = run(reference);
    assert_eq!(run(World::surface_height).1, warm);
    for i in 0..24 {
        let (a, b) = if i % 2 == 0 {
            (run(reference), run(World::surface_height))
        } else {
            let b = run(World::surface_height);
            (run(reference), b)
        };
        assert_eq!(a.1, b.1);
        old_ns.push(a.0);
        new_ns.push(b.0);
    }
    old_ns.sort_unstable();
    new_ns.sort_unstable();
    println!(
        "{} lotes com {} colunas, P50 antigo {} ns, novo {} ns; P95 antigo {} ns, novo {} ns",
        old_ns.len(),
        cols.len(),
        old_ns[12],
        new_ns[12],
        old_ns[22],
        new_ns[22]
    );
}

/// O oráculo é a busca otimizada anterior (resumos de seção), não a
/// varredura ingênua usada no benchmark antigo.
fn previous_surface(world:&World,x:i32,z:i32)->i32{
    use jogo_voxel::chunk::{CHUNK_SIZE,SECTION_HEIGHT};
    let Some(chunk)=world.chunk(ChunkPos::from_world(x,z))else{return -1;};
    let lx=x.rem_euclid(CHUNK_SIZE);let lz=z.rem_euclid(CHUNK_SIZE);
    for (section,summary) in chunk.section_summaries().iter().enumerate().rev(){
        if summary.non_air==0{continue;}
        let bottom=section as i32*SECTION_HEIGHT;
        for y in (bottom..bottom+SECTION_HEIGHT).rev(){
            if world.registry.get(chunk.get(lx,y,lz)).solid{return y;}
        }
    }
    -1
}

#[test]
fn cache_altura_coluna_precipitacao_edicoes_e_reconstrucao_exatos(){
    use std::{hint::black_box,time::Instant};
    let mut world=populated();
    // Mesmas amostras determinísticas de x,z da composição de chuva.
    let mut columns=Vec::new();
    for pose in [(0.5f32,0.5f32),(15.9,15.9),(-15.9,-15.9),(8.2,7.6)]{
        for i in 0..260u64{
            let h=i.wrapping_mul(0x9E37_79B9_7F4A_7C15)^0xCA11_2026;
            let x=pose.0+((h%2000) as f32/2000.-0.5)*36.;
            let z=pose.1+(((h>>16)%2000) as f32/2000.-0.5)*36.;
            columns.push((x.floor() as i32,z.floor() as i32));
        }
    }
    let expected:Vec<_>=columns.iter().map(|&(x,z)|previous_surface(&world,x,z)).collect();
    assert_eq!(columns.iter().map(|&(x,z)|world.surface_height(x,z)).collect::<Vec<_>>(),expected);
    let mut old=Vec::new();let mut new=Vec::new();
    let sample=|read:fn(&World,i32,i32)->i32| {
        let start=Instant::now();
        let values:Vec<_>=black_box(&columns).iter().map(|&(x,z)|black_box(read(&world,x,z))).collect();
        (start.elapsed().as_nanos(),values)
    };
    for round in 0..24 {
        let (a,b)=if round%2==0{(sample(previous_surface),sample(World::surface_height))}
            else{let b=sample(World::surface_height);(sample(previous_surface),b)};
        assert_eq!(a.1,b.1);assert_eq!(a.1,expected);
        old.push(a.0);new.push(b.0);
    }
    old.sort_unstable();new.sort_unstable();
    let cp=ChunkPos::new(0,0);
    // Direct chunk edit, World edit, clone, chunk replacement and
    // removal/reinsertion must never leave stale cached values.
    for (x,z) in [(0,0),(15,15),(2,6)] {
        let original=world.surface_height(x,z);
        for (y,id) in [(255,GLASS),(254,STONE),(255,AIR),(254,AIR),(253,TORCH),(252,WATER)] {
            world.ensure_chunk(cp).set(x,y,z,id);
            assert_eq!(world.surface_height(x,z),previous_surface(&world,x,z));
        }
        assert_eq!(world.surface_height(x,z),original);
        world.set_block_quiet(IVec3::new(x,255,z),STONE);
        assert_eq!(world.surface_height(x,z),255);
    }
    let chunk=world.remove_chunk(cp).unwrap();
    assert_eq!(world.surface_height(0,0),-1);
    world.insert_chunk(chunk.clone());
    assert_eq!(world.surface_height(0,0),255);
    let rebuilt=Chunk::from_blocks(cp,chunk.blocks().to_vec()).unwrap();
    world.insert_chunk(rebuilt);
    assert_eq!(world.surface_height(0,0),255);
    assert_eq!(world.surface_height(0,0),previous_surface(&world,0,0));
    println!("SURFACE_COLUMN_CACHE_OK positions=4 queries={} rounds=24 exact=1 edits=18 replace=2 old_p50_ns={} new_p50_ns={} old_p95_ns={} new_p95_ns={}",
        columns.len(),old[12],new[12],old[22],new[22]);
}
