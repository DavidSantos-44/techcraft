use std::collections::{HashMap,HashSet,VecDeque};
use jogo_voxel::{
    block::{AIR,STONE},
    chunk::{Chunk, ChunkPos},
    generation::generate_chunk,
    jobs::MeshRevisions,
    math::IVec3,
    meshing::{mask_is_resident,mesh_snapshot_sections,resident_mask,ChunkSnapshot,Mesh},
    streaming::{topology_mesh_neighbors,ChunkStreamer, StreamConfig},
    world::World,
};

fn snap(world: &World, own: ChunkPos, is_visible: impl Fn(ChunkPos) -> bool) -> Vec<Mesh> {
    let mask = resident_mask(own, is_visible);
    let s = ChunkSnapshot::capture_resident(
        world.chunk(own).unwrap(), |p| world.get_block(p), |p| world.get_light(p),
        |p| mask_is_resident(mask, own, p));
    mesh_snapshot_sections(&s, &world.registry)
}

fn face_area_at_x(mesh: &[Mesh], x: f32, direction: f32) -> f32 {
    let mut area = 0.;
    for section in mesh {
        for ids in section.indices.chunks_exact(3) {
            let v = ids.iter().map(|&i| section.vertices[i as usize]).collect::<Vec<_>>();
            if v.iter().all(|v| v.position[0]==x && v.normal[0] == direction) {
                let a=v[0].position; let b=v[1].position; let c=v[2].position;
                area += ((b[1]-a[1])*(c[2]-a[2]) - (b[2]-a[2])*(c[1]-a[1])).abs()*0.5;
            }
        }
    }
    area
}

#[test]
fn descarregar_vizinho_muda_a_malha_sem_mudar_o_chunk_gerado() {
    // Mesma worldgen e posição, inclusive a pedra abaixo da superfície.
    let seed=20261212; let a=ChunkPos::new(0,0); let b=ChunkPos::new(1,0);
    let mut world=World::new(seed);
    let mut stream=ChunkStreamer::new(StreamConfig{radius:1,unload_margin:0,load_budget:9});
    stream.prime(&mut world,a,1);
    let before=world.chunk(a).unwrap().blocks().to_vec();
    let m0=snap(&world,a,|p|world.contains_chunk(p));
    let area0=face_area_at_x(&m0,16.,1.);
    let p=stream.plan(&mut world,ChunkPos::new(-1,0),0);
    assert!(p.unloaded.contains(&b) && stream.is_active(a));
    let m1=snap(&world,a,|p|world.contains_chunk(p));
    let area1=face_area_at_x(&m1,16.,1.);
    assert_eq!(world.chunk(a).unwrap().blocks(),before);
    assert_eq!(generate_chunk(seed,a).blocks(),before);
    assert!(area1 > area0, "superfície deveria reaparecer depois da descarga");
    assert!(topology_mesh_neighbors(b).contains(&a));
    println!("carga/descarga seed={seed}, A {a:?}, B {b:?}: área face +X {area0}->{area1}, blocos A idênticos={} vizinho ativo incluído na área de remalhagem",before.len());
}

#[test]
fn assimetria_de_vizinho_diagonal_muda_ao_real_do_canto() {
    let mut w=World::new(7);
    let a=ChunkPos::new(0,0);
    let d=ChunkPos::new(1,1);
    let mut central=Chunk::new(a); let mut diagonal=Chunk::new(d);
    central.set(15,70,15,STONE);
    diagonal.set(0,71,0,STONE);
    w.insert_chunk(central);
    let sample=|w:&World| {
       let m=snap(w,a,|p|w.contains_chunk(p));
       m.iter().flat_map(|x|&x.vertices).find(|v|v.position==[16.,71.,16.]&&v.normal==[0.,1.,0.]).copied().expect("vértice +Y canto")
    };
    let open=sample(&w);
    w.insert_chunk(diagonal);
    let occluded=sample(&w);
    println!("AO canto [16,71,16] sem diagonal {:?}; com diagonal {:?}",open.color,occluded.color);
    assert_ne!(open.color,occluded.color);
    assert!(topology_mesh_neighbors(d).contains(&a));
    assert_eq!(w.get_block(IVec3::new(16,71,15)),AIR);
    assert_eq!(w.get_block(IVec3::new(15,71,16)),AIR);
}

#[test]
fn revisao_nova_rejeita_snapshot_de_antes_de_descarregar() {
    let mut w=World::new(7);
    let p=ChunkPos::new(0,0);
    let n=ChunkPos::new(1,0);
    let mut a=Chunk::new(p); a.set(15,70,7,STONE);
    let mut b=Chunk::new(n); b.set(0,70,7,STONE);
    w.insert_chunk(a);
    w.insert_chunk(b);
    let mut want:HashMap<_,u64>=HashMap::new();
    let mut revisions=MeshRevisions::default();
    let old_unique=revisions.invalidate(p);
    // Exatamente a numeração de render/mod.rs:2204/2243/2301.
    let old={let seq=want.entry(p).or_insert(0);*seq+=1;*seq};
    let epoch=9; let old_epoch=epoch;
    let old_mesh=snap(&w,p,|q|w.contains_chunk(q));
    let a=w.remove_chunk(p).unwrap(); w.remove_chunk(n); want.remove(&p);
    revisions.forget(p);
    w.insert_chunk(a);
    let fresh_unique=revisions.invalidate(p);
    let fresh={let seq=want.entry(p).or_insert(0);*seq+=1;*seq};
    let new_mesh=snap(&w,p,|q|w.contains_chunk(q));
    let old_accepted = old_epoch==epoch && old == want.get(&p).copied().unwrap_or(0);
    let (old_face,new_face)=(face_area_at_x(&old_mesh,16.,1.),face_area_at_x(&new_mesh,16.,1.));
    println!("seq antiga={old} nova={fresh}, época={epoch} aceita_antiga={old_accepted}, área +X antiga={old_face} correta={new_face}");
    assert!(old_accepted && old_face==0. && new_face==1.);
    assert!(!revisions.accepts(p,old_unique));
    assert!(revisions.accepts(p,fresh_unique));
    println!("revisões corrigidas antiga={old_unique} nova={fresh_unique}, aceitação antiga=false nova=true");
}

#[test]
fn vizinho_editado_guardado_no_world_nao_oculta_a_face_ativa() {
    let seed=20261212; let a=ChunkPos::new(0,0); let b=ChunkPos::new(1,0);
    let mut world=World::new(seed);
    let mut stream=ChunkStreamer::new(StreamConfig{radius:1,unload_margin:0,load_budget:9});
    stream.prime(&mut world,a,1);
    let p=IVec3::new(16,65,8);
    let edited = if world.get_block(p)==STONE {AIR} else {STONE};
    world.set_block_quiet(p,edited);
    let before=world.chunk(b).unwrap().blocks().to_vec();
    let plan=stream.plan(&mut world,ChunkPos::new(-1,0),0);
    assert!(plan.unloaded.contains(&b)&&stream.is_active(a));
    assert!(!stream.is_active(b) && world.contains_chunk(b));
    assert_eq!(world.chunk(b).unwrap().blocks(),before);
    let legacy=face_area_at_x(&snap(&world,a,|p|world.contains_chunk(p)),16.,1.);
    let current=face_area_at_x(&snap(&world,a,|p|stream.mesh_neighbor_resident(&world,p)),16.,1.);
    assert!(current>legacy);
    println!("vizinho editado inativo preservado no World; área +X {legacy}->{current}");

}

#[test]
fn voo_e_vizinhanca_alternam_pedidos_mas_geracao_fica_igual() {
    let seed=10972397103727567392;
    let mut world=World::new(seed);
    let mut stream=ChunkStreamer::new(StreamConfig{radius:2,unload_margin:1,load_budget:2});
    let mut ing=VecDeque::new();
    let mut known=HashMap::<ChunkPos,Vec<jogo_voxel::block::BlockId>>::new();
    let mut draw=HashSet::new();
    let mut planned=VecDeque::new();
    let mut initial=ChunkPos::new(0,0);
    let(mut holes_peak,mut frames_with_holes,mut repeats,mut peak_loading,mut cancelled,mut let_old,mut uploads)=(0,0,0,0,0,0,0);
    let mut rand=5u64;
    let mut last=None;
    for frame in 0..900 {
        if frame%11==0 && frame<700 {
           rand=rand.wrapping_mul(6364136223846793005).wrapping_add(1);
           let dir=[(-1,0),(1,0),(0,-1),(0,1),(-1,1),(1,-1),(1,1),(-1,-1)][((rand>>32)&7)as usize];
           initial=initial.offset(dir.0,dir.1);stream.set_focus(initial.offset(2*dir.0,2*dir.1));
        }
        let plan=stream.plan(&mut world,initial,2usize.saturating_sub(ing.len()));
        cancelled += plan.cancelled.len();
        for p in plan.unloaded {draw.remove(&p);planned.retain(|&(q,_)|p!=q);}
        for p in plan.load_requests {ing.push_back((p,frame+(1+(rand%13))as usize));}
        peak_loading=peak_loading.max(ing.len());
        for _ in 0..ing.len() {
            let (p,f)=ing.pop_front().unwrap();
            if f>frame {ing.push_back((p,f));continue}
            if !stream.complete_load(p) {let_old+=1;continue}
            let c=generate_chunk(seed,p);
            if let Some(prev)=known.get(&p) {
                assert_eq!(prev,c.blocks(),"geração mudou para o mesmo chunk {p:?}");repeats+=1;
            } else { known.insert(p,c.blocks().to_vec()); }
            world.insert_chunk(c);
            planned.push_back((p,frame+(2+(rand%9))as usize));
        }
        if let Some(&(next,t))=planned.front() {
            if t<=frame {planned.pop_front();if stream.is_active(next) && world.contains_chunk(next){draw.insert(next);uploads+=1;}}
        }
        let holes=(-2..=2).flat_map(|dz|(-2..=2).map(move|dx|initial.offset(dx,dz))).filter(|p|!draw.contains(p)).count();
        if holes>0 {frames_with_holes+=1;holes_peak=holes_peak.max(holes);}
        last=Some(holes);
    }
    println!("voo simulado 900 frames seed={seed}: chunks distintos={}, repetidos={repeats}, descartados={let_old}, cancelados={cancelled}, em voo pico={peak_loading}, uploads={uploads}, frames com faixa sem mesh={frames_with_holes}, pico chunks ausentes={holes_peak}, final={last:?}",known.len());
    assert!(repeats>0 && frames_with_holes>0);
    assert_eq!(last,Some(0));
}
