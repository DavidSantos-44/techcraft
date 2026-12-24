use jogo_voxel::{block::is_water,chunk::ChunkPos,generation::generate_chunk,geography::{river_at,terrain_height,SEA_LEVEL},math::IVec3,world::World};
use jogo_voxel::{meshing::{mesh_snapshot_sections,ChunkSnapshot},texture::TILE_WATER};

#[test]
fn margem_seca_nao_fica_um_bloco_abaixo_do_rio() {
    let mut raised_total = 0;
    for (seed, x0,z0) in [(10972397103727567392u64,383,-232),(7,-129,110),(10972397103727567392,-3603,-754),(15519864123447623592,-339,-328),(0,-436,-272)] {
        let center=ChunkPos::from_world(x0,z0); let mut w=World::new(seed);
        w.insert_chunks_batch((-2..=2).flat_map(|z|(-2..=2).map(move|x|center.offset(x,z))).map(|p|generate_chunk(seed,p)).collect());
        let mut count=0; let mut edges=0; let mut raised=0; let mut high=0; let mut floating=0;
        let mut example=None;
        for z in z0-19..=z0+19 { for x in x0-19..=x0+19 {
            if !river_at(seed,x,z).is_some_and(|r|r.in_channel()&&!r.lake) { continue; }
            let wet = |x,y,z| is_water(w.get_block(IVec3::new(x,y,z)));
            let Some(y)=(SEA_LEVEL+1..250).rev().find(|&y|wet(x,y,z)) else{continue};
            count+=1;
            let bottom=(SEA_LEVEL..y).rev().find(|&dy| !wet(x,dy,z));
            if bottom.is_some_and(|b| !w.is_solid(IVec3::new(x,b,z))) {floating+=1;}
            for (dx,dz) in [(1,0),(-1,0),(0,1),(0,-1)] {
                let (nx,nz)=(x+dx,z+dz);
                if river_at(seed,nx,nz).is_some_and(|r|r.in_channel()) {continue;}
                edges+=1;
                let bank=terrain_height(seed,nx,nz);
                if y>bank {raised+=1; high=high.max(y-bank); example.get_or_insert((x,y,z,nx,bank,nz));}
            }
        }}
        assert!(count >= 45 && edges > 0, "amostra perdeu a margem molhada: {seed}:{x0},{z0}");
        assert_eq!(floating, 0, "coluna de água sem leito: {seed}:{x0},{z0}");
        raised_total += raised;
        println!("seed={seed} X={x0} Z={z0} molhadas={count} bordas={edges} altas={raised} max={high} suspensas={floating} exemplo={example:?}");
    }
    assert_eq!(raised_total,0,"trechos com água acima da margem seca");
}

#[test]
fn bordo_da_neve_nao_tem_face_visivel_acima_do_piso() {
    let seed=10972397103727567392;
    let (x, z)=(-3598,-755);
    let center=ChunkPos::from_world(x,z);
    let mut w=World::new(seed);
    w.insert_chunks_batch((-1..=1).flat_map(|dz|(-1..=1).map(move|dx|center.offset(dx,dz)))
        .map(|p|generate_chunk(seed,p)).collect());
    let bank_top=terrain_height(seed,x-1,z);
    let top=(bank_top-5..=bank_top+5).rev().find(|&y|is_water(w.get_block(IVec3::new(x,y,z))))
        .expect("margem perdeu a água");
    assert_eq!(top,bank_top,"água precisa chegar à margem sem passar do chão");
    let snap=ChunkSnapshot::capture_world(w.chunk(center).unwrap(),&w,None);
    let meshes=mesh_snapshot_sections(&snap,&w.registry);
    let exposed = meshes.iter().flat_map(|m|m.transparent_vertices.chunks_exact(4)).filter(|q| {
        if !q.iter().all(|v| v.tile & 65535 == u32::from(TILE_WATER)
            && v.normal == [-1.,0.,0.] && v.position[0] == x as f32) {return false;}
        let ext = |axis:usize| q.iter().fold((f32::INFINITY,f32::NEG_INFINITY), |(a,b),v|
            (a.min(v.position[axis]), b.max(v.position[axis])));
        let (z0,z1) = ext(2); let (y0,y1) = ext(1);
        z0 < (z+1) as f32 && z1 > z as f32 && y0 < (bank_top+2) as f32 && y1 > (bank_top+1) as f32
    }).map(|q| q.iter().map(|v|v.position).collect::<Vec<_>>()).collect::<Vec<_>>();
    assert!(exposed.is_empty(), "mesh tem parede de água visível acima da margem: {exposed:?}");
}
