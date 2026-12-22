//! Ensaio A/B de transporte: sete recortes, prime 3×3, ondas de borda
//! com dt fixo escolhido, profundidade e controle superficial separados.
use jogo_voxel::{
    block::{self, AIR}, chunk::ChunkPos, fluid::FluidSystem,
    generation::{generate_chunk, terrain_height}, math::IVec3, world::World,
};
use std::collections::HashMap;

fn execute(seed:u64,x:i32,z:i32,interval:usize,reverse:bool,tag:&str) {
    let cp=ChunkPos::from_world(x,z);
    let mut positions: Vec<_>=(-2..=2).flat_map(|dz| (-2..=2).map(move |dx| cp.offset(dx,dz))).collect();
    positions.sort_by_key(|&p| (p.chebyshev(cp),p.dist2(cp),p.x,p.z));
    if reverse {positions[9..].reverse();}
    let mut initial: HashMap<_,_>=positions.iter().copied().map(|p|(p,generate_chunk(seed,p))).collect();
    let mut w=World::new(seed);
    w.insert_chunks_batch(positions[..9].iter().map(|p|initial[p].clone()).collect());
    let bucket=if tag=="cachoeira"&&std::env::var_os("AQUIFERO_BUCKET_CONTROL").is_some(){
        let down=IVec3::new(0,-1,0);
        let sides=[IVec3::new(0,0,1),IVec3::new(0,0,-1),IVec3::new(1,0,0),IVec3::new(-1,0,0)];
        Some((146..=215).rev().find_map(|y|{
            (x-6..=x+6).flat_map(move |x|(z-6..=z+6).map(move |z|IVec3::new(x,y,z)))
                .find(|&p|w.get_block(p)==AIR&&matches!(w.get_block(p+down),block::STONE|block::DEEPSLATE|block::DIRT|block::SNOW_BLOCK)
                    &&sides.iter().any(|&d|w.get_block(p+d)==AIR&&w.get_block(p+d+down)==AIR&&w.get_block(p+d+down+down)==AIR))
        }).expect("abertura para queda de teste ao lado da cascata"))
    }else{None};
    let mut fluids=FluidSystem::new();
    #[cfg(feature="qa-spring-probe")]
    let tracing=std::env::var_os("AQUIFERO_TRACE").is_some();
    #[cfg(feature="qa-spring-probe")]
    if tracing{assert!(fluids.enable_wake_trace());}
    #[cfg(feature="qa-spring-probe")]
    let mut traced=std::collections::BTreeMap::<(i32,i32,i32),jogo_voxel::fluid::FluidChangeTrace>::new();
    let mut outputs=Vec::new();
    let mut next=9;
    let mut arrival_tick=None;
    let mut t_last=0;
    let mut peak=0;
    let mut t_surface_end=None;
    let mut t_drain=None;
    let mut drain_hash=0xcbf29ce484222325u64;
    let testpoint=IVec3::new(381,176,-239);
    let cutoff=146;
    let mut changes=0;
    let mut sites=Vec::new();
    // Primeiro vazamento em tempo de simulação, não só a região
    // alagada ao fim. O filtro mantém o mesmo recorte do contador final.
    let mut first_deep_flow = None;
    let mut repeats=std::collections::BTreeMap::<(i32,i32,i32), (usize,u16)>::new();
    let horizon = std::env::var("AQUIFERO_HORIZON").ok().and_then(|v|v.parse::<usize>().ok()).unwrap_or(1400);
    let mut tail_bins = [0usize; 12];
    let mut tick_cpu_micros=Vec::new();
    for t in 0..=horizon {
        if (interval==0 && t==0) || (interval>0 && t%interval==0) {
            for _ in 0..if interval==0 {16} else {1} {
                let Some(&p)=positions.get(next) else {break};
                next+=1;
                w.insert_chunk(initial[&p].clone());
                fluids.notify_chunk_border(&w,p);
            }
        }
        if let Some(at)=bucket{
            match t{
                10=>{assert_eq!(w.get_block(at),AIR);w.set_block_quiet(at,block::WATER);fluids.notify(at);}
                180=>{assert_eq!(w.get_block(at),block::WATER);w.set_block_quiet(at,AIR);fluids.notify(at);}
                _=>{}
            }
        }
        peak=peak.max(fluids.pending());
        let st=std::time::Instant::now();
        let mut changed=fluids.tick(&mut w,0.05);
        tick_cpu_micros.push(st.elapsed().as_nanos());
        #[cfg(feature="qa-spring-probe")]
        if tracing{
            for &event in fluids.wake_trace_changes(){
                let p=event.at;
                if (10..=48).contains(&p.y)&&block::is_water(event.next)
                    && initial.get(&ChunkPos::from_world(p.x,p.z)).is_some_and(|base|
                        base.get(p.x.rem_euclid(16),p.y,p.z.rem_euclid(16))==AIR){
                    traced.entry((p.x,p.y,p.z)).or_insert(event);
                }
            }
        }
        tail_bins[(t/500).min(11)] += changed.len();
        if !changed.is_empty(){t_last=t;changes+=changed.len();}
        changed.sort_by_key(|p|(p.x,p.y,p.z)); changed.dedup();
        if arrival_tick.is_none() && changed.contains(&testpoint) { arrival_tick=Some(t); }
        for p in changed {
            let id=w.get_block(p);
            if first_deep_flow.is_none() && (10..=48).contains(&p.y) && block::is_water(id) {
                let cp=ChunkPos::from_world(p.x,p.z);
                if initial.get(&cp).is_some_and(|base|
                    base.get(p.x.rem_euclid(16),p.y,p.z.rem_euclid(16)) == AIR) {
                    first_deep_flow=Some((t,p.x,p.y,p.z,id.0));
                }
            }
            if t >= 800 && tag=="cachoeira" {
                let stat=repeats.entry((p.x,p.y,p.z)).or_default();
                stat.0 += 1; stat.1=id.0;
            }
            if (x-8..=x+8).contains(&p.x)&&(z-8..=z+8).contains(&p.z) && p.y>=cutoff {
                t_surface_end=Some(t);
                outputs.push((t,p.x,p.y,p.z,id.0));
            }
        }
        if next==positions.len()&&fluids.pending()==0 && (bucket.is_none()||t>180) {
            t_drain=Some(t);
            break;
        }
    }
    #[cfg(feature="qa-spring-probe")]
    if tracing{
        let initial_id=|p:IVec3|initial.get(&ChunkPos::from_world(p.x,p.z))
            .map(|c|c.get(p.x.rem_euclid(16),p.y,p.z.rem_euclid(16)).0).unwrap_or(u16::MAX);
        let mut roots=std::collections::BTreeMap::<(i32,i32,i32),(usize,usize,u64)>::new();
        for event in traced.values(){
            let root=event.root_wakeup;let k=(root.x,root.y,root.z);
            let entry=roots.entry(k).or_insert((0,0,event.tick));
            entry.0+=1;entry.1+=usize::from(block::is_water(w.get_block(event.at)));entry.2=entry.2.min(event.tick);
        }
        let mut rank:Vec<_>=roots.into_iter().collect();
        rank.sort_by_key(|(p,(total,_,tick))|(std::cmp::Reverse(*total),*tick,*p));
        println!("AQUIFERO_WAKE_TRACE case={tag} interval={interval} reverse={reverse} unique_dry_births={} retained={} roots={}",traced.len(),
            traced.values().filter(|event|block::is_water(w.get_block(event.at))).count(),rank.len());
        for ((x,y,z),(total,retained,tick)) in rank.iter().take(10){
            let root=IVec3::new(*x,*y,*z);
            println!("AQUIFERO_WAKE_ROOT at={x},{y},{z} initial_id={} births={total} retained={retained} tick={tick}",initial_id(root));
        }
        if let Some(e)=traced.values().min_by_key(|e|e.tick){
            println!("AQUIFERO_WAKE_FIRST tick={} at={},{},{} donor={},{},{} donor_initial={} root={},{},{} root_initial={}",
                e.tick,e.at.x,e.at.y,e.at.z,e.donor.x,e.donor.y,e.donor.z,initial_id(e.donor),
                e.root_wakeup.x,e.root_wakeup.y,e.root_wakeup.z,initial_id(e.root_wakeup));
        }
    }
    for (q,base) in initial.drain() {
        let disk=w.chunk(q).unwrap();
        let (ox,oz)=q.origin();
        for y in 10..=48 {
            for zz in 0..16 {for xx in 0..16 {
                if base.get(xx,y,zz)==AIR && block::is_water(disk.get(xx,y,zz)) {
                    sites.push((ox+xx,y,oz+zz));
                }
            }}
        }
    }
    for (t,xx,y,zz,id) in outputs.iter().copied() {
        for x in [t as u64,xx as u64,y as u64,zz as u64,id as u64] {
            drain_hash=(drain_hash^x).wrapping_mul(0x100000001b3);
        }
    }
    let local=sites.iter().filter(|(xx,_,zz)| (x-8..=x+8).contains(xx)&&(z-8..=z+8).contains(zz)).count();
    if !repeats.is_empty() {
        let mut v=repeats.into_iter().map(|(p,(n,id))|(n,p,id)).collect::<Vec<_>>();
        v.sort_unstable_by(|a,b| b.cmp(a));
        eprintln!("{tag} {interval} after t800 total distinct {} top {:?}",v.len(), &v[..v.len().min(16)]);
    }
    let t0=outputs.first().map_or(0,|v|v.0);
    let shape=outputs.iter().fold(0xcbf29ce484222325u64, |mut h,&(_,xx,y,zz,id)| {
        for v in [xx as u64,y as u64,zz as u64,id as u64] { h=(h^v).wrapping_mul(0x100000001b3);}
        h
    });
    let relative=outputs.iter().fold(0xcbf29ce484222325u64, |mut h,&(t,xx,y,zz,id)| {
        for v in [(t-t0) as u64,xx as u64,y as u64,zz as u64,id as u64] { h=(h^v).wrapping_mul(0x100000001b3);}
        h
    });
    let mut final_hash=0xcbf29ce484222325u64;
    for xx in x-8..=x+8 {for zz in z-8..=z+8 {for yy in cutoff..=220 {
        let id=w.get_block(IVec3::new(xx,yy,zz));
        let cp=ChunkPos::from_world(xx,zz);
        let riv=w.chunk(cp).unwrap().river_surface_current(xx.rem_euclid(16),yy,zz.rem_euclid(16));
        final_hash=(final_hash^(u64::from(id.0)<<8|u64::from(riv))).wrapping_mul(0x100000001b3);
    }}}
    let h=terrain_height(seed,x,z);
    let cpu=tick_cpu_micros.iter().sum::<u128>()/1000;
    tick_cpu_micros.sort_unstable();
    let p95=tick_cpu_micros[(tick_cpu_micros.len()-1)*95/100];
    if std::env::var_os("AQUIFERO_HORIZON").is_some() {
        eprintln!("{tag} {interval} eventos a cada 500 {tail_bins:?} cpu_us={cpu} p95_ns={p95}");
    }
    if std::env::var_os("JAVA_WATER_VERIFY").is_some() {
        assert_eq!(sites.len(),0,"{tag}: alagamento profundo");
        assert!(t_drain.is_some(),"fila sem estabilizar em {tag}");
    }
    if std::env::var_os("AQUIFERO_VERIFY").is_some() {
        assert_eq!(sites.len(),0,"{tag}: alagamento espontâneo profundo");
        if tag=="cachoeira" {
            assert_eq!((outputs.len(),shape,relative,final_hash),
                (718,0x79b1d20f8fd45511,0x98fe85daf650a03a,0xf029e0864431b20c),
                "cascata: mesma geometria, sequência e cadência após início");
            assert!(t_drain.is_some_and(|t|t<=1300));
            assert!(peak<256,"não estoura o orçamento por tick");
        }
        if tag=="neve" {
            assert_eq!((outputs.len(),final_hash),(0,0xd2ccd3b04e7af617));
        }
    }
    if let Some(at)=bucket{
        let falling=outputs.iter().filter(|(t,_,y,_,id)|*t<180&&*y<at.y&&block::is_water(block::BlockId(*id))).count();
        let drain_events=outputs.iter().filter(|(t,_,_,_,_)|*t>=180).count();
        assert!(falling>0&&drain_events>0,"controle não escoou ou não reagiu à retirada");
        println!("AQUIFERO_BUCKET_CONTROL_OK at={},{},{} falling={falling} after_removal={drain_events} deep_births={} source_removed={}",
            at.x,at.y,at.z,sites.len(),(w.get_block(at)!=block::WATER)as u8);
    }
    if let Some((tick,x,y,z,id))=first_deep_flow {
        println!("AQUIFERO_FIRST_FLOW case={tag} interval={interval} reverse={reverse} tick={tick} at={x},{y},{z} id={id}");
    }
    println!("{tag} spread={} local={local} surf={} hash={drain_hash:016x} tick={arrival_tick:?} last={t_last} surf_last={t_surface_end:?} final={final_hash:016x} shape={shape:016x} relative={relative:016x} peak={peak} drain={t_drain:?} changes={changes} h={h} i={interval} rev={reverse}",sites.len(),outputs.len());
}
fn main() {
    let cases=[
        (0,172,55,"agua"),(0,204,58,"caverna"),(91,264,57,"vazamento"),
        (7,-127,111,"costa"),(10972397103727567392,379,-231,"cachoeira"),
        (10972397103727567392,352,-216,"neve"),
    ];
    let selected = std::env::var("AQUIFERO_CASE").ok();
    if let Some(tag)=selected.as_deref() {
        assert!(cases.iter().any(|case| case.3 == tag), "recorte desconhecido: {tag}");
    }
    for (seed,x,z,tag) in cases {
        if let Some(selected)=selected.as_deref() {
            if tag!=selected {continue;}
        } else if std::env::var_os("AQUIFERO_HORIZON").is_some() && tag!="cachoeira" {continue;}
        let only_interval=std::env::var("AQUIFERO_INTERVAL").ok().map(|s|s.parse::<usize>().expect("intervalo"));
        for (i,r) in [(0,false),(1,false),(2,true),(5,false),(10,true)] {
        if only_interval.is_some_and(|value|value!=i){continue;}
        execute(seed,x,z,i,r,tag);
    }}
}
