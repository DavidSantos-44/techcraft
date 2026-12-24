//! G29 isolated QA actual App bitset full worker, no normal activation.
use super::*;
use std::time::{Duration,Instant};
    #[cfg(feature="qa-mesh-sections")]
    #[test]
    #[ignore="actual App full mesh job path, bitset QA exact and timing"]
    fn mesh_bitset_app_full_worker_exact(){
        use crate::{streaming::{ChunkStreamer,StreamConfig,FrameBudget},jobs::MeshPool,meshing::{Mesh,Vertex}};
        let(a,center)=crate::mesh_bitset_dense_qa::natural_fixture();let(b,_)=crate::mesh_bitset_dense_qa::natural_fixture();
        let mut control=App::build(AudioEngine::silent_for_test);let mut trial=App::build(AudioEngine::silent_for_test);
        control.world=a;trial.world=b;
        for app in [&mut control,&mut trial]{
            assert_eq!(app.world.chunk_count(),169);
            app.base_seed=7;app.screen=ShellScreen::Playing;app.config.radius=6;
            app.streamer=ChunkStreamer::new(StreamConfig{radius:6,unload_margin:2,load_budget:1});
            #[cfg(feature="experimental-mesh-sections-app")] {app.mesh_partial=None;}
            let(x,z)=center.origin();app.player.pos=Vec3::new(x as f32+8.5,230.,z as f32+8.5);
        }
        control.meshing=MeshPool::new(1);trial.meshing=MeshPool::new_qa_bitset(1);
        let mut positions:Vec<_>=control.world.chunks().map(|c|c.pos).collect();positions.sort_unstable_by_key(|p|(p.chebyshev(center),p.dist2(center),p.x,p.z));
        let mut selected=positions.iter().take(25).copied().collect::<Vec<_>>();selected.extend(positions.iter().rev().take(4).copied());
        for app in [&mut control,&mut trial]{for &p in &selected{assert_eq!(app.streamer.prime(&mut app.world,p,0),vec![p]);}}
        let submit=|app:&mut App,p:ChunkPos|{
            let t=Instant::now();app.queue_mesh(p);let mut budget=FrameBudget::new([false,false,true],[3.5,0.4,1.3]);assert_eq!(app.submit_snapshots(&mut budget),1);t.elapsed().as_secs_f64()*1000.
        };
        let drain=|app:&mut App|{
            let t=Instant::now();while app.meshing.in_flight()>0{app.collect_mesh_results();assert!(t.elapsed()<Duration::from_secs(20));std::thread::sleep(Duration::from_micros(100));}
        };
        let vb=|a:&Vertex,b:&Vertex| a.position.map(f32::to_bits)==b.position.map(f32::to_bits)&&a.normal.map(f32::to_bits)==b.normal.map(f32::to_bits)&&a.color.map(f32::to_bits)==b.color.map(f32::to_bits)&&a.uv.map(f32::to_bits)==b.uv.map(f32::to_bits)&&a.tile==b.tile&&a.light.map(f32::to_bits)==b.light.map(f32::to_bits);
        let eq=|a:&Mesh,b:&Mesh|a.indices==b.indices&&a.transparent_indices==b.transparent_indices&&a.vertices.len()==b.vertices.len()&&a.transparent_vertices.len()==b.transparent_vertices.len()&&a.vertices.iter().zip(&b.vertices).all(|(a,b)|vb(a,b))&&a.transparent_vertices.iter().zip(&b.transparent_vertices).all(|(a,b)|vb(a,b));
        let compare_result=|x:&crate::jobs::MeshJobResult,y:&crate::jobs::MeshJobResult|{
            assert_eq!((x.pos,x.epoch,x.seq,x.quad_count),(y.pos,y.epoch,y.seq,y.quad_count));assert_eq!(x.connectivity,y.connectivity);
            assert_eq!(x.sections.len(),y.sections.len());assert!(x.sections.iter().zip(&y.sections).all(|(a,b)|eq(a,b)));
            let bytes=x.sections.iter().map(|m|(m.vertices.len()+m.transparent_vertices.len())*std::mem::size_of::<Vertex>()+(m.indices.len()+m.transparent_indices.len())*4).sum::<usize>();
            (x.quad_count,bytes,x.worker_elapsed.as_secs_f64()*1000.,y.worker_elapsed.as_secs_f64()*1000.)
        };
        let compare=|a:&App,b:&App|compare_result(a.mesh_ready.front().unwrap(),b.mesh_ready.front().unwrap());
        let upload=|app:&mut App|{let t=Instant::now();let mut b=FrameBudget::new([false,true,false],[3.5,0.4,1.3]);assert_eq!(app.upload_ready(&mut b),1);assert!(app.mesh_ready.is_empty());t.elapsed().as_secs_f64()*1000.};
        let mut old=Vec::new();let mut new=Vec::new();let mut old_cap=Vec::new();let mut new_cap=Vec::new();let mut old_up=Vec::new();let mut new_up=Vec::new();let mut quads=0;let mut bytes=0;
        for (i,&p) in selected.iter().enumerate(){
            if i%2==0{old_cap.push(submit(&mut control,p));drain(&mut control);new_cap.push(submit(&mut trial,p));drain(&mut trial);}
            else{new_cap.push(submit(&mut trial,p));drain(&mut trial);old_cap.push(submit(&mut control,p));drain(&mut control);}
            let(q,b,ot,nt)=compare(&control,&trial);quads+=q;bytes+=b;old.push(ot);new.push(nt);
            old_up.push(upload(&mut control));new_up.push(upload(&mut trial));
        }
        // Actual streamed edit crossing both horizontal halo and
        // section y127/128: preserve exact water/flow/fall geometry.
        let p=selected[0];let east=p.offset(1,0);assert!(selected.contains(&east));
        let(x,z)=p.origin();
        for app in [&mut control,&mut trial]{
            for yy in 127..=129{for zz in 7..=9{for xx in 14..=17{
                let at=IVec3::new(x+xx,yy,z+zz);app.world.set_block(at,crate::block::AIR);app.queue_affected(at);
            }}}
            for (dx,yy,dz,id) in [(15,127,8,crate::block::WATER),(16,127,8,crate::block::WATER_FLOWING),(16,128,8,crate::block::WATER_FALLING),(15,128,8,crate::block::WATER_FLOWING)]{
                let at=IVec3::new(x+dx,yy,z+dz);app.world.set_block(at,id);app.queue_affected(at);
            }
            let candle=IVec3::new(x+14,129,z+9);let copper=IVec3::new(x+17,129,z+9);
            app.world.set_block(candle,crate::vela_corda::candle_block(3,true));app.world.set_candle_color(candle,Some(crate::dye_palette::DyeColor::Red));app.queue_affected(candle);
            app.world.set_block(copper,crate::cobre::alcapao(false,false,0));crate::cobre::aplicar_item(&mut app.world,copper,crate::cobre::item(crate::cobre::Familia::Alcapao,2,true));app.queue_affected(copper);
            assert_eq!(app.world.candle_color(candle),Some(crate::dye_palette::DyeColor::Red));let s=crate::cobre::estado(&app.world,copper).unwrap();assert_eq!(s.stage,2);assert!(s.waxed);
            let deadline=Instant::now()+Duration::from_secs(30);
            while !app.mesh_queue.is_empty()||app.meshing.in_flight()>0{
                let mut b=FrameBudget::new([false,false,true],[3.5,0.4,1.3]);app.submit_snapshots(&mut b);drain(app);
                assert!(Instant::now()<deadline);
            }
        }
        assert_eq!(control.mesh_ready.len(),trial.mesh_ready.len());let halo_jobs=control.mesh_ready.len();assert!(halo_jobs>=2);
        let mut both=[false;2];let mut water_sections=[false;2];
        for (a,b) in control.mesh_ready.iter().zip(&trial.mesh_ready){
            compare_result(a,b);
            if a.pos==p||a.pos==east{
                both[usize::from(a.pos==east)]=true;
                for (i,y) in [7usize,8usize].into_iter().enumerate(){water_sections[i]|=!a.sections[y].transparent_indices.is_empty();}
            }
        }
        assert!(both.into_iter().all(|x|x)&&water_sections.into_iter().all(|x|x));
        for app in [&mut control,&mut trial]{while !app.mesh_ready.is_empty(){let mut b=FrameBudget::new([false,true,false],[3.5,0.4,1.3]);assert!(app.upload_ready(&mut b)>0);}}
        // Actual stale revision must not upload even if worker completed
        // before the edit; replacement publication is compared exactly.
        let p=selected[0];let(x,z)=p.origin();let edit=IVec3::new(x+8,230,z+8);
        for app in [&mut control,&mut trial]{
            submit(app,p);app.world.set_block(edit,crate::block::GLOWSTONE);app.queue_mesh(p);
            drain(app);assert!(app.mesh_ready.is_empty(),"stale revision accepted");
            let mut b=FrameBudget::new([false,false,true],[3.5,0.4,1.3]);assert_eq!(app.submit_snapshots(&mut b),1);drain(app);
        }
        compare(&control,&trial);upload(&mut control);upload(&mut trial);
        assert_eq!(control.meshing.in_flight(),0);assert_eq!(trial.meshing.in_flight(),0);
        let pct=|v:&mut Vec<f64>,p:usize|{v.sort_by(f64::total_cmp);v[((v.len()*p+99)/100).saturating_sub(1).min(v.len()-1)]};
        let ot=old.iter().sum::<f64>();let nt=new.iter().sum::<f64>();
        let old_cpu=ot+old_cap.iter().sum::<f64>()+old_up.iter().sum::<f64>();let new_cpu=nt+new_cap.iter().sum::<f64>()+new_up.iter().sum::<f64>();let gain=1.-new_cpu/old_cpu;
        let cap_old95=pct(&mut old_cap,95);let cap_new95=pct(&mut new_cap,95);let up_old95=pct(&mut old_up,95);let up_new95=pct(&mut new_up,95);
        let op50=pct(&mut old,50);let op95=pct(&mut old,95);let np50=pct(&mut new,50);let np95=pct(&mut new,95);
        println!("MESH_BITSET_APP_FULL_OK jobs=29 sections=464 quads={quads} bytes={bytes} old_worker_total_ms={ot:.3} new_worker_total_ms={nt:.3} old_cpu_total_ms={old_cpu:.3} new_cpu_total_ms={new_cpu:.3} capture_old_p95_ms={cap_old95:.4} capture_new_p95_ms={cap_new95:.4} headless_upload_old_p95_ms={up_old95:.4} headless_upload_new_p95_ms={up_new95:.4} halo_jobs={halo_jobs} water_sections=2 candle_color=1 copper_state=1 old_p50_ms={op50:.4} old_p95_ms={op95:.4} new_p50_ms={np50:.4} new_p95_ms={np95:.4} gain_percent={:.2} threshold15={} exact=1 connectivity=1 fifo=1 stale_rejected=1 final=0/0 headless_upload=1 test_only=1",gain*100.,u8::from(gain>=0.15&&np95<=op95));
    }
