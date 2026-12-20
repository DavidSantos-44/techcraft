//! Diagnóstico de frequência; não lê estado do jogo nem define geração.
use super::*;

const ATTEMPTS:usize=25;
const SIDE:i32=8;
const WINDOWS:[(u64,ChunkPos);5]=[
    (0,ChunkPos{x:7,z:0}),(5,ChunkPos{x:12,z:1}),(7,ChunkPos{x:7,z:1}),
    (7,ChunkPos{x:-12,z:-8}),(23,ChunkPos{x:-3,z:4}),
];

fn next(s:&mut u64)->u32 {
    // PRNG de bancada, não é o RNG de colocação do Java.
    *s=s.wrapping_add(0x9e3779b97f4a7c15);
    let mut z=*s;
    z=(z^(z>>30)).wrapping_mul(0xbf58476d1ce4e5b9);
    z=(z^(z>>27)).wrapping_mul(0x94d049bb133111eb);
    (z^(z>>31)) as u32
}

fn attempts(seed:u64,owner:ChunkPos)->[IVec3;ATTEMPTS] {
    let mut rng=seed ^ (owner.x as u32 as u64).wrapping_mul(0x5b15951f)
        ^ (owner.z as u32 as u64).rotate_left(32);
    let (ox,oz)=owner.origin();
    std::array::from_fn(|_| {
        let x=ox+(next(&mut rng)%16) as i32;
        let z=oz+(next(&mut rng)%16) as i32;
        // Java: faixa inclusiva até 192; a última altura não cabe
        // no intervalo interno 0..WORLD_HEIGHT. Ela não é reamostrada.
        let y=(next(&mut rng)%257) as i32;
        IVec3::new(x,y,z)
    })
}

#[derive(Debug,Default,PartialEq,Eq)]
pub(super) struct Count {
    hits:usize,
    accepted:usize,
    rejected:usize,
    duplicates:usize,
}

fn verify_reinserted(seed:u64,site:Mouth,chunks:&[Arc<Chunk>],proof:&SpringProof,solved:&World)->bool {
    let mut batch:Vec<_>=chunks.iter().map(|c|c.as_ref().clone()).collect();
    let changed:HashSet<_>=proof.writes.iter().map(|&(x,_,z,_,_)|ChunkPos::from_world(x,z)).collect();
    for c in &mut batch {
        if changed.contains(&c.pos) {
            *c=solved.chunk(c.pos).unwrap().clone();
        }
    }
    let mut reopened=loaded(seed,&batch,1);
    let mut fluids=FluidSystem::new();
    for c in batch.iter().rev() {
        fluids.notify_primed_chunk_border(&reopened,c.pos);
        fluids.notify_reopened_chunk_interior(&reopened,c.pos);
    }
    let position=site.origin;
    if reopened.get_block(position)!=WATER {return false;}
    for _ in 0..STEPS { fluids.tick(&mut reopened,0.05); }
    batch.iter().all(|c|c.blocks()==reopened.chunk(c.pos).unwrap().blocks())
}

pub(super) fn audit()->[Count;5] {
    WINDOWS.map(|(seed,start)| {
        let cache:HashMap<_,_>=(-2..SIDE+2).flat_map(|dz|(-2..SIDE+2).map(move |dx|start.offset(dx,dz)))
            .map(|p|(p,Arc::new(generate_chunk(seed,p)))).collect();
        let mut count=Count::default();
        for dz in 0..SIDE { for dx in 0..SIDE {
            let owner=start.offset(dx,dz);
            let halo:Vec<_>=(-2..=2).flat_map(|z|(-2..=2).map(move |x|owner.offset(x,z)))
                .map(|p|Arc::clone(&cache[&p])).collect();
            let read=|p|halo_block(&halo,owner,p);
            let mut seen=HashSet::new();
            for (index,p) in attempts(seed,owner).into_iter().enumerate() {
                if !(17..60).contains(&p.y) || p.y>=terrain_height(seed,p.x,p.z)-12 {continue;}
                let Some(site)=candidate(read,p) else {continue;};
                if !seen.insert(p) {count.duplicates+=1;continue;}
                count.hits+=1;
                match evaluate_site(seed,owner,&halo,site,0,index+1) {
                    Ok((proof,solved)) => {
                        if ![1,2].into_iter().all(|order|
                            evaluate_site(seed,owner,&halo,site,order,index+1).is_ok_and(|(obs,_)|obs==proof)) {
                            count.rejected+=1;
                            println!("SPRING_SAMPLE_REJECT seed={seed} at={p:?} veto=OrderChanged");
                            continue;
                        }
                        if !verify_reinserted(seed,site,&halo,&proof,&solved) {
                            count.rejected+=1;
                            println!("SPRING_SAMPLE_REJECT seed={seed} at={p:?} veto=ReopenDrift");
                            continue;
                        }
                        count.accepted+=1;
                        println!("SPRING_SAMPLE_ACCEPT seed={seed} at={p:?} writes={} ticks={}",
                            proof.writes.len(),proof.ticks);
                    }
                    Err(veto) => {
                        count.rejected+=1;
                        println!("SPRING_SAMPLE_REJECT seed={seed} at={p:?} veto={veto:?}");
                    }
                }
            }
        }}
        println!("SPRING_SAMPLE_WINDOW seed={seed} start={start:?} owners={} attempts={} {count:?}",SIDE*SIDE,
            SIDE as usize*SIDE as usize*ATTEMPTS);
        count
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn duas_nascentes_sobrepostas_precisam_da_mesma_simulacao() {
        let seed=23;
        let owner=ChunkPos::new(0,7);
        let chunks:Vec<_>=chunks_at(seed,owner).into_iter().map(Arc::new).collect();
        let read=|p|halo_block(&chunks,owner,p);
        let pts=[IVec3::new(17,28,107),IVec3::new(14,37,113)];
        let one:[SpringProof;2]=pts.map(|p|evaluate_site(seed,owner,&chunks,candidate(read,p).unwrap(),0,1).unwrap().0);
        let mut sum=HashMap::new();
        let mut overlap=0;
        let mut conflict=0;
        for (x,y,z,_,after) in one.iter().flat_map(|p|p.writes.iter().copied()) {
            if let Some(old)=sum.insert((x,y,z),after) {overlap+=1;conflict+=usize::from(old!=after);}
        }
        assert_eq!((overlap,conflict),(25,25));
        let mut canonical=None;
        for order in [0,1,2] {
            let mut world=loaded(seed,&chunks,order);
            let mut fluid=FluidSystem::new();
            for chunk in &chunks {fluid.notify_primed_chunk_border(&world,chunk.pos);}
            let mut sources=pts;
            if order==1 {sources.reverse();}
            for p in sources {world.set_block_quiet(p,WATER); fluid.notify(p);}
            for _ in 0..STEPS {fluid.tick(&mut world,0.05);}
            let mut exact=HashMap::new();
            let mut altered_background=0;
            for chunk in &chunks {
                let after=world.chunk(chunk.pos).unwrap();
                let (ox,oz)=chunk.pos.origin();
                for (index,(&old,&new)) in chunk.blocks().iter().zip(after.blocks()).enumerate() {
                    if old==new {continue;}
                    let index=index as i32;
                    let x=ox+index%CHUNK_SIZE;
                    let y=index/(CHUNK_SIZE*CHUNK_SIZE);
                    let z=oz+(index/CHUNK_SIZE)%CHUNK_SIZE;
                    exact.insert((x,y,z),new);
                    if old!=AIR && !pts.contains(&IVec3::new(x,y,z)) {altered_background+=1;}
                }
            }
            let union_only=sum.keys().filter(|p|!exact.contains_key(p)).count();
            let new_only=exact.keys().filter(|p|!sum.contains_key(p)).count();
            let different=exact.iter().filter(|(p,v)|sum.get(p).is_some_and(|u|u!=*v)).count();
            assert_eq!((union_only,new_only,different,altered_background),(0,0,12,0));
            if let Some(ref first)=canonical {assert_eq!(&exact,first);}
            else {canonical=Some(exact.clone());}
            println!("SPRING_TWO seed={seed} order={order} singleA={} singleB={} shared={overlap} conflicts={conflict} union={} exact={} missing={union_only} new={new_only} levels_differ={different} alt_background={altered_background}",
                one[0].writes.len(),one[1].writes.len(),sum.len(),exact.len());
        }
    }

    #[test]
    fn amostra_em_ordem_repetivel_inclui_chunks_negativos() {
        let a=ChunkPos::new(-12,-8);
        let observed=attempts(7,a);
        assert_eq!(observed,attempts(7,a));
        assert_ne!(observed,attempts(7,a.offset(1,0)));
        assert!(observed.iter().all(|p|ChunkPos::from_world(p.x,p.z)==a && (0..=256).contains(&p.y)));
    }

    #[test]
    fn cada_boca_amostrada_passou_pelo_mesmo_solver_da_bancada() {
        let windows=audit();
        assert_eq!(windows.each_ref().map(|n|n.hits),[2,2,1,1,4]);
        assert_eq!(windows.each_ref().map(|n|n.accepted),[1,0,1,0,4]);
        assert!(windows.iter().all(|n|n.hits==n.accepted+n.rejected));
    }
}
