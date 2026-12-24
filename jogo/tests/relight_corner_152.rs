use jogo_voxel::{block::{AIR,GLOWSTONE},chunk::{Chunk,ChunkPos},world::World,math::IVec3,fluid::FluidSystem};
fn fixture() -> World {
    let mut w = World::new(7);
    let mut chunks = Vec::new();
    for z in 0..2 {for x in 0..2 {
        let mut c = Chunk::new(ChunkPos::new(x,z));
        if x==0 && z==0 {c.set(15,128,15,GLOWSTONE);}
        chunks.push(c);
    }}
    w.insert_chunks_batch(chunks);
    w
}
fn differences(w:&World,source:bool)->usize {
    let mut n=0;
    for y in 0i32..256 {for z in 0i32..32 {for x in 0i32..32 {
        let want=if source{15i32.saturating_sub((x-15).abs()+(y-128).abs()+(z-15).abs()).max(0) as u8}else{0};
        n+=usize::from(w.get_light(IVec3::new(x,y,z)).1!=want);
    }}}
    n
}
#[test] fn diagonal_red_or_green(){
    let enabled=cfg!(feature="qa-light-boundary-closure")&&std::env::var("TECHCRAFT_QA_LIGHT_CLOSURE").as_deref()==Ok("1");
    for budget in [1,4,8] {
        let mut w=fixture();
        let corner=IVec3::new(16,128,16);
        let mut f=FluidSystem::new();
        let all=[IVec3::new(15,128,15),IVec3::new(16,128,15),IVec3::new(15,128,16),corner];
        f.notify_external_voxel_light(&mut w,&all);
        let start=std::time::Instant::now();
        let mut steps=0;
        while f.light_backlog()!=0 {f.process_light_units(&mut w,None,budget);steps+=1;assert!(steps<1000);}
        println!("CORNER enabled={enabled} budget={budget} want=13 got={} differing={} backlog={} calls={steps} ms={:.3}",w.get_light(corner).1,differences(&w,true),f.light_backlog(),start.elapsed().as_secs_f64()*1000.);
        assert_eq!(w.get_light(corner).1,if enabled{13}else{0});
        assert_eq!(differences(&w,true),if enabled{0}else{819});
        assert_eq!(w.get_light(IVec3::new(16,128,15)).1,14);
        w.set_block_quiet(all[0],AIR);
        // Só região editada; não inclua diagonal artificialmente.
        f.notify_external_voxel_light(&mut w,&all[..1]);
        let mut steps=0;let mut seen_zero=false;
        while f.light_backlog()!=0 {
            f.process_light_units(&mut w,None,budget);steps+=1;assert!(steps<1000);
            let val=w.get_light(IVec3::new(16,128,15)).1;
            if val==0 {seen_zero=true;} else {assert!(!seen_zero,"luz ressuscitou")}
        }
        assert!(seen_zero);
        assert_eq!(differences(&w,false),0);
        #[cfg(feature="qa-light-boundary-closure")]
        println!("CLOSURE_METRICS enabled={enabled} {:?}",f.boundary_repair_metrics());
    }
}
#[test] fn sky_corner_cavity() {
    use jogo_voxel::block::STONE;
    let enabled=cfg!(feature="qa-light-boundary-closure")&&std::env::var("TECHCRAFT_QA_LIGHT_CLOSURE").as_deref()==Ok("1");
    for budget in [1,4,8] {
        let mut w=World::new(7);
        let mut chunks=Vec::new();
        for z in 0..2 {for x in 0..2 {
            let mut c=Chunk::new(ChunkPos::new(x,z));
            for lz in 0..16 {for lx in 0..16 {
                if !(x==0&&z==0&&lx==15&&lz==15){c.set(lx,129,lz,STONE);}
            }}
            chunks.push(c);
        }}
        w.insert_chunks_batch(chunks);
        let mut f=FluidSystem::new();
        let points=[IVec3::new(15,128,15),IVec3::new(16,128,15),IVec3::new(15,128,16),IVec3::new(16,128,16)];
        f.notify_external_voxel_light(&mut w,&points);
        while f.light_backlog()!=0 { f.process_light_units(&mut w,None,budget); }
        let mut differences=0;
        for y in 0..=128 {for z in 0i32..32 {for x in 0i32..32 {
            let expected=(15-(x-15).abs()-(z-15).abs()).max(0) as u8;
            differences+=usize::from(w.get_light(IVec3::new(x,y,z)).0!=expected);
        }}}
        println!("SKY_CORNER enabled={enabled} budget={budget} got={} expected13 differences={differences}",w.get_light(points[3]).0);
        assert_eq!(w.get_light(points[3]).0,if enabled{13}else{0});
        if enabled {assert_eq!(differences,0);}
        w.set_block_quiet(IVec3::new(15,129,15),STONE);
        f.notify_external_voxel_light(&mut w,&[IVec3::new(15,129,15)]);
        let mut calls=0;
        let mut seen_zero=false;
        while f.light_backlog()!=0 {
            f.process_light_units(&mut w,None,budget);calls+=1;assert!(calls<1000);
            let v=w.get_light(points[1]).0;
            if v==0 {seen_zero=true;}else{assert!(!seen_zero)}
        }
        if enabled {
            for y in 0..=128 {for z in 0..32 {for x in 0..32 {assert_eq!(w.get_light(IVec3::new(x,y,z)).0,0);}}}
            assert!(seen_zero);
        }
    }
}

#[test] fn source_removed_during_pending_or_reentry_without_resurrection() {
    let enabled=cfg!(feature="qa-light-boundary-closure")&&std::env::var("TECHCRAFT_QA_LIGHT_CLOSURE").as_deref()==Ok("1");
    for reload in [false,true] {
        let mut w=World::new(7);
        let a=ChunkPos::new(0,0);let b=ChunkPos::new(1,0);
        w.insert_chunk(Chunk::new(a));w.insert_chunk(Chunk::new(b));
        let source=IVec3::new(15,128,8);let neighbor=IVec3::new(16,128,8);
        w.set_block(source,GLOWSTONE);
        assert_eq!(w.get_light(neighbor).1,14);
        let mut f=FluidSystem::new();
        f.notify_external_voxel_light(&mut w,&[source]);
        f.process_light_units_for_mesh(&mut w,Some(b),1);
        if reload {
            let mut chunk=w.remove_chunk(a).unwrap();
            chunk.set(15,128,8,AIR);w.insert_chunk(chunk);
        } else {w.set_block(source,AIR);}
        assert_eq!(w.get_light(neighbor).1,0);
        // Mesmo se fila de fluidos estiver vazia, World pode ter reparos
        // de chegada síncrona; App chama process_light todo frame.
        for i in 0..128 {
            f.process_light_units_for_mesh(&mut w,Some(b),1);
            assert_eq!(w.get_light(neighbor).1,0,"rascunho ressuscitou em frame {i} reload={reload}");
            if f.light_backlog()==0 {break;}
        }
        assert_eq!(f.light_backlog(),0);
        println!("NO_RESURRECTION enabled={enabled} reload={reload} before=14 after=0 backlog=0");
    }
}
