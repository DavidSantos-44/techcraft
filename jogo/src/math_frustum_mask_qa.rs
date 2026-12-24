//! Headless QA: exact clipping, insertion order, and cost per synthetic
//! radius-six frame. Uses the same outside-traversal dispatch as Gfx::draw.
use super::*;
use std::{hint::black_box,time::Instant};

fn mix(mut x:u32)->u32{x^=x>>16;x=x.wrapping_mul(0x7feb352d);x^=x>>15;x=x.wrapping_mul(0x846ca68b);x^(x>>16)}

fn sample(kind:u32,view:u32)->(Mat4,Vec<Aabb>){
    let yaw=(view as f32*0.131).sin()*3.14;
    let pitch=(view as f32*0.037).cos()*0.48;
    let eye=Vec3::new(8.+(view as f32*0.23).sin()*12.,106.+(view as f32*0.113).sin()*28.,8.+(view as f32*0.17).cos()*12.);
    let dir=Vec3::new(yaw.sin()*pitch.cos(),pitch.sin(),-yaw.cos()*pitch.cos());
    let matrix=if kind==2{
        light_space_matrix(eye,Vec3::new(0.39+yaw.sin()*0.15,0.8,0.31).normalized(),128.,0.2)
    }else{
        mat_mul(perspective(1.22,16./9.,0.1,180.),view_matrix(eye,dir))
    };
    let mut boxes=Vec::new();
    // Synthetic occupied section bounds in the actual 13×13 chunk radius
    // and 16 vertical sections; no claim of real terrain or FPS.
    for x in -6..=6{for z in -6..=6{
        let top=4+(mix(((x+6)*13+z+6)as u32*61+17)%9)as i32;
        for section in 0..16{
            if section>top || (section<top-2 && mix((x+6)as u32*1009+(z+6)as u32*101+section as u32)%5==0){continue;}
            let lo=Vec3::new(x as f32*16.,section as f32*16.,z as f32*16.);
            boxes.push(Aabb{min:lo,max:lo+Vec3::new(16.,16.,16.)});
        }
    }}
    (matrix,boxes)
}

#[inline(never)]
fn gather(boxes:&[Aabb],out:&mut Vec<usize>,mut check:impl FnMut(Aabb)->bool){
    out.clear();
    for(i,&b) in boxes.iter().enumerate(){if check(b){out.push(i);}}
}
#[inline(never)]
fn old(m:Mat4,boxes:&[Aabb],out:&mut Vec<usize>){
    let f=Frustum::from_view_proj(m);
    gather(boxes,out,|v|f.intersects_aabb(v));
}
#[inline(never)]
fn actual(m:Mat4,enabled:bool,boxes:&[Aabb],out:&mut Vec<usize>){
    let f=Frustum::from_view_proj(m);
    with_full_frustum_mode!(&f,enabled,|clip|gather(boxes,out,|b|clip.intersects_aabb(b)));
}

#[test]
fn qa_frustum_mask_exact(){
    let vals=[f32::NEG_INFINITY,-1e9,-2.,-0.,0.,1.,1e9,f32::INFINITY,f32::NAN];
    let mut special=0;
    for i in 0..vals.len(){for j in 0..vals.len(){for k in 0..vals.len(){
        let f=Frustum{planes:[[vals[i],vals[j],vals[k],-0.];6]};
        let on=PreparedFullFrustum::from_legacy(&f);
        for a in 0..vals.len(){for b in 0..vals.len(){
            let v=Aabb {min:Vec3::new(vals[a],vals[b],vals[(a+b)%vals.len()]),
                max:Vec3::new(vals[b],vals[a],vals[(a*3+b)%vals.len()])};
            let want=f.intersects_aabb(v);
            assert_eq!(with_full_frustum_mode!(&f,false,|clip|clip.intersects_aabb(v)),want);
            assert_eq!(on.intersects_aabb(v),want);
            special+=2;
        }}
    }}}
    // Distinct planes and exact contact, signed zero, reversed/inexact bounds.
    for k in 0..200u32{
        let v=(k as f32-100.)*0.125;let mut f=Frustum{planes:[[1.,0.,0.,-v];6]};
        f.planes[0]=[0.,0.,1.,-v];f.planes[5]=[-1.,0.,0.,v];
        let on=PreparedFullFrustum::from_legacy(&f);
        for d in [0.,f32::EPSILON,-f32::EPSILON,1e-4,-1e-4]{
            let b=Aabb{min:Vec3::new(v+d,v,v-d),max:Vec3::new(v+d,v,v-d)};
            assert_eq!(f.intersects_aabb(b),on.intersects_aabb(b));
            assert_eq!(f.intersects_aabb(b),with_full_frustum_mode!(&f,false,|clip|clip.intersects_aabb(b)));
            special+=2;
        }
    }
    let mut checked=0;let mut visible=0;let mut out=[Vec::new(),Vec::new(),Vec::new()];
    for kind in [0,2]{for view in 0..120{
        let (m,boxes)=sample(kind,view);
        old(m,&boxes,&mut out[0]);actual(m,false,&boxes,&mut out[1]);actual(m,true,&boxes,&mut out[2]);
        assert_eq!(out[0],out[1]);assert_eq!(out[0],out[2]);checked+=boxes.len();visible+=out[0].len();
        // Full six-plane filter and original insertion order are exact.
        // The four-plane Frustum call is deliberately not replaced.
    }}
    assert!(std::mem::size_of::<PreparedFullFrustum>()<=192);
    println!("FRUSTUM_MASK_EXACT_OK special={special} views=240 sections={checked} visible={visible} order=1 legacy=1 side_path=unchanged prepared_bytes={}",std::mem::size_of::<PreparedFullFrustum>());
}

#[test]
fn qa_frustum_mask_runtime_mode(){
    let raw=std::env::var_os("TECHCRAFT_PERF_FRUSTUM_MASK");
    let expected=raw.as_deref().is_some_and(|v|v=="1");
    assert_eq!(qa_frustum_mask_enabled(),expected);
    let f=Frustum::from_view_proj(perspective(1.,1.,0.1,180.));
    let actual=with_full_frustum!(&f,|clip|std::mem::size_of_val(clip));
    assert_eq!(actual,if expected{std::mem::size_of::<PreparedFullFrustum>()}else{std::mem::size_of::<Frustum>()});
    println!("FRUSTUM_MASK_RUNTIME_OK enabled={}",u8::from(expected));
}

fn quant(samples:&mut[f64],q:f64)->f64{
    samples.sort_by(f64::total_cmp);samples[((samples.len()-1)as f64*q).round()as usize]
}

#[ignore="headless CPU proxy, not hardware FPS; run in optimized mode"]
#[test]
fn qa_frustum_mask_cpu_proxy(){
    for kind in [0,2]{
        let scenes=(0..120).map(|v|sample(kind,v)).collect::<Vec<_>>();
        let mut out=[Vec::with_capacity(3000),Vec::with_capacity(3000),Vec::with_capacity(3000)];
        let mut series:[Vec<f64>;3]=std::array::from_fn(|_|Vec::new());
        const ROUNDS:usize=240;
        const REPEATS:usize=20;
        for i in 0..ROUNDS{
            let (m,boxes)=&scenes[(i*37)%scenes.len()];
            // Include plane normalization and mask construction per simulated
            // frame. Rotate A/off/on order to suppress warm-cache bias.
            for j in 0..3{
                let k=(i+j)%3;
                let time=Instant::now();
                for _ in 0..REPEATS{
                    match k {
                        0=>old(black_box(*m),black_box(boxes),black_box(&mut out[0])),
                        _=>actual(black_box(*m),black_box(k==2),black_box(boxes),black_box(&mut out[k])),
                    }
                    black_box(&out[k]);
                }
                series[k].push(time.elapsed().as_nanos()as f64/REPEATS as f64);
            }
            assert_eq!(out[0],out[1]);assert_eq!(out[0],out[2]);
        }
        let p50=series.each_mut().map(|s|quant(s,0.5));let p95=series.each_mut().map(|s|quant(s,0.95));
        println!("FRUSTUM_MASK_CPU scene={} rounds={ROUNDS} includes_construction=1 P50_ns baseline={:.1} off={:.1} on={:.1} P95_ns baseline={:.1} off={:.1} on={:.1} gain_on={:.2}% p95_gain_on={:.2}% gain_off={:.2}% p95_gain_off={:.2}% proxy=1",
            if kind==0{"terrain"}else{"shadow"},p50[0],p50[1],p50[2],p95[0],p95[1],p95[2],
            100.*(p50[0]-p50[2])/p50[0],100.*(p95[0]-p95[2])/p95[0],
            100.*(p50[0]-p50[1])/p50[0],100.*(p95[0]-p95[1])/p95[0]);
    }
}
