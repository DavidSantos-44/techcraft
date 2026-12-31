//! Read-only ordinary Fome archive and native death geometry witness.
//! CI copies into current and detached exact c1 examples; no player binary.
use jogo_voxel::{block::{AIR,STONE},dimension::Dimension,
    hud::HudVertex,item::{ItemRegistry,ItemStack,ITEM_STONE,ITEM_TORCH},
    math::{IVec3,Vec3},native_world_clock,save,shell::{self,ButtonId,Difficulty,Settings},survival::GameMode};
use std::{collections::BTreeSet,fs,path::{Path,PathBuf}};
const SLUGS:[&str;6]=["01-fome","02-pacifico","03-nado","04-toque-suave","05-prata-tijolos","06-prata-musgo"];
const NAMES:[&str;6]=["01 Fome","02 Pacifico","03 Nado","04 Toque suave","05 Prata tijolos","06 Prata musgo"];
fn plain(p:&Path,dir:bool){
    let m=fs::symlink_metadata(p).unwrap();
    assert!(!m.file_type().is_symlink()&&if dir{m.is_dir()}else{m.is_file()}, "{p:?}");
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;assert_eq!(m.file_attributes()&0x400,0);}
}
fn rooted(p:&str)->PathBuf{
    let root=PathBuf::from(p);assert!(root.is_absolute());plain(&root,true);let root=root.canonicalize().unwrap();
    let mark=root.join("qa-survival-infestation-root.txt");plain(&mark,false);assert_eq!(fs::read(mark).unwrap(),b"TECHCRAFT SURVIVAL INFESTATION AUTHOR 1\n");
    plain(&root.join("mundos"),true);root
}
fn target(root:&Path)->PathBuf{
    let rows=shell::list_worlds(&root.join("mundos"));assert_eq!(rows.len(),6);
    for (i,slug) in SLUGS.iter().enumerate(){
        let e=rows.iter().find(|e|e.slug==*slug).unwrap();
        assert_eq!((e.name.as_str(),e.seed,e.mode.as_deref()),(NAMES[i],Some(197),Some("survival")));
        assert_eq!(e.dir,root.join("mundos").join(slug));plain(&e.dir,true);
        for f in ["meta.cfg","mundo.dvxl","qa-survival-infestation-room.txt"]{plain(&e.dir.join(f),false);}
        assert_eq!(fs::read(e.dir.join("qa-survival-infestation-room.txt")).unwrap(),format!("TECHCRAFT SURVIVAL INFESTATION INITIAL 1 {slug}\n").as_bytes());
    }
    rows.iter().find(|e|e.slug=="01-fome").unwrap().save_path.clone()
}
#[derive(Clone,Copy)]
struct PixelRect{x0:f32,y0:f32,x1:f32,y1:f32,c:[f32;4]}
fn quads(v:&[HudVertex],w:u32,h:u32)->Vec<PixelRect>{
    assert_eq!(v.len()%6,0);
    v.chunks_exact(6).filter_map(|q|{
        if !q.iter().all(|v|v.color==q[0].color){return None;}
        let (mut x0,mut y0,mut x1,mut y1)=(f32::INFINITY,f32::INFINITY,f32::NEG_INFINITY,f32::NEG_INFINITY);
        for v in q{
            let x=(1.+v.position[0])*w as f32/2.;
            let y=(1.-v.position[1])*h as f32/2.;
            x0=x0.min(x);x1=x1.max(x);y0=y0.min(y);y1=y1.max(y);
        }
        Some(PixelRect{x0,y0,x1,y1,c:q[0].color})
    }).collect()
}
fn inside(q:PixelRect,x:f32,y:f32,m:f32)->bool{x>=q.x0+m&&x<=q.x1-m&&y>=q.y0+m&&y<=q.y1-m}
fn death_ui(w:u32,h:u32){
    assert!(w>=800&&h>=600&&w<=3840&&h<=2160&&w as f32/h as f32>=1.25&&w as f32/h as f32<=2.1);
    let a=w as f32/h as f32;
    let b=shell::death_buttons(a);
    assert_eq!(b.len(),2);
    assert_eq!(b[0].id,ButtonId::Respawn);assert_eq!(b[1].id,ButtonId::SaveAndTitle);
    assert_eq!(b[0].label,"RENASCER");assert_eq!(b[1].label,"SALVAR E SAIR");
    assert!(b.iter().all(|v|v.enabled));
    // Exact native card rectangles; same R8 body/selected-gold sampling
    // geometry, but only the two actual death buttons.
    for (row,v) in b.iter().enumerate(){
        let r=v.rect;let cy=(1.-(r.y0+r.y1)/2.)*h as f32/2.;
        let body=((1.+r.x1)*w as f32/2.-0.012*h as f32).floor() as i32;
        let diamond=((1.+r.x1+0.034/a)*w as f32/2.).round() as i32;
        let y=cy.round() as i32;
        assert!(h as f32*0.015/2.>3.);
        for dx in [-2,0,2]{for dy in [-2,0,2]{println!("DEATH_BODY {row} {} {}",body+dx,y+dy);}}
        for dx in [-1,0,1]{for dy in [-1,0,1]{println!("DEATH_GOLD {row} {} {}",diamond+dx,y+dy);}}
        println!("DEATH_CENTER {row} {} {}",((1.+(r.x0+r.x1)/2.)*w as f32/2.).floor() as i32,cy.floor() as i32);
    }
    // Color of the native title glyph only; verify both selected-state
    // screens have the same opaque title interior pixels. The live
    // subtitle lies below this title and cannot contribute these quads.
    let q0=quads(&shell::build_death_screen(a,"",&b,0,None),w,h);
    let q1=quads(&shell::build_death_screen(a,"",&b,1,None),w,h);
    let color=[1.,0.62,0.52,1.];
    let mut points=BTreeSet::new();
    for q in q0.iter().filter(|q|q.c==color&&q.y1<h as f32*0.23){
        let x=((q.x0+q.x1)/2.).floor() as u32;let y=((q.y0+q.y1)/2.).floor() as u32;
        let (px,py)=(x as f32+0.5,y as f32+0.5);
        if inside(*q,px,py,0.6)
            && q0.iter().rev().find(|v|inside(**v,px,py,0.)).is_some_and(|v|v.c==color)
            && q1.iter().rev().find(|v|inside(**v,px,py,0.)).is_some_and(|v|v.c==color){
            points.insert((y,x));
        }
    }
    assert!(points.len()>=12);
    for &(y,x) in &points{println!("DEATH_TITLE {x} {y}");}
    println!("FOME_DEATH_UI_OK width={w} height={h} cards=2 title_points={} native_only=1",points.len());
}
fn read_case(pristine:&Path,root:&Path,phase:&str){
    let expected=match phase{
        "easy-first"|"easy-cold"=>Difficulty::Easy,
        "normal-floor"=>Difficulty::Normal,
        "hard-death-save"|"hard-death-cold"|"hard-respawn-save"|"hard-respawn-cold"=>Difficulty::Hard,
        _=>panic!("explicit physical Fome phase"),
    };
    let init=target(pristine);let current=target(root);
    assert_ne!(init,current);
    let cfg=root.join("configuracoes.cfg");plain(&cfg,false);
    let settings=Settings::load(&cfg);assert_eq!(settings.difficulty,expected);
    let audio=root.join("audio.cfg");plain(&audio,false);assert_eq!(fs::read_to_string(audio).unwrap(),settings.audio_config().to_text());
    let initial=fs::read(&init).unwrap();let raw=fs::read(&current).unwrap();assert_ne!(initial,raw);
    let before=save::game_from_bytes(&initial).unwrap();let g=save::game_from_bytes(&raw).unwrap();
    assert_eq!((g.base_seed,g.world.seed,g.dimension),(197,197,Dimension::Overworld));
    assert_eq!(g.others.len(),2);
    for (d,dim) in g.others.iter().zip([Dimension::Infernal,Dimension::Final]){
        assert_eq!((d.dimension,d.world.dimension,d.world.seed),(dim,dim,dim.seed_for(197)));
        assert!(d.world.masmorra.peixes.is_empty()&&d.world.farm_records().is_empty()&&d.world.drop_records().is_empty()&&d.world.orb_records().is_empty());
    }
    let p=g.player.as_ref().unwrap();let b=before.player.as_ref().unwrap();let s=&p.survival;
    assert_eq!(s.mode,GameMode::Survival);assert!(s.effects.is_empty()&&s.armor.iter().all(Option::is_none));
    assert_eq!(s.absorption(),0.);assert_eq!(s.use_counter,0);assert_eq!(s.experience.total,0);
    assert_eq!((p.spawn,p.yaw,p.pitch),(b.spawn,b.yaw,b.pitch));
    assert_eq!(p.pos.x,b.pos.x);assert_eq!(p.pos.z,b.pos.z);assert!((p.pos.y-b.pos.y).abs()<0.03);
    assert_eq!(s.air_timer,15.);
    assert!(g.world.masmorra.peixes.is_empty()&&g.world.farm_records().is_empty()&&g.world.orb_records().is_empty());
    for x in 2..=13{for z in 2..=13{
        assert_eq!(g.world.get_block(IVec3::new(x,240,z)),STONE);assert_eq!(g.world.get_block(IVec3::new(x,241,z)),AIR);
    }}
    let clock=native_world_clock::archived(&g.world).unwrap();
    assert!(clock.daylight()&&clock.simulated_ticks()>0&&clock.day_ticks()==6000+clock.simulated_ticks());
    let reg=ItemRegistry::new();
    let stone=ItemStack::new(&reg,ITEM_STONE,3);let torch=ItemStack::new(&reg,ITEM_TORCH,2);
    assert_eq!(b.survival.inventory.slots[0],Some(stone));assert_eq!(b.survival.offhand(),Some(torch));
    let drops=g.world.drop_records();let mut total=[0u32;2];let mut ground=[0u32;2];
    fn credit(a:&mut[u32;2],st:&ItemStack,reg:&ItemRegistry){
        let index=if st.item==ITEM_STONE{0}else if st.item==ITEM_TORCH{1}else{panic!("unexpected item")};
        assert_eq!(*st,ItemStack::new(reg,st.item,st.count));a[index]+=u32::from(st.count);
    }
    for st in s.inventory.slots.iter().flatten(){credit(&mut total,st,&reg);}
    if let Some(st)=s.offhand(){credit(&mut total,&st,&reg);}
    let inv=total;
    for d in drops{credit(&mut total,&d.stack,&reg);credit(&mut ground,&d.stack,&reg);}
    assert_eq!(total,[3,2]);
    if matches!(phase,"easy-first"|"easy-cold"|"normal-floor"){
        assert_eq!(s.inventory,b.survival.inventory);assert_eq!(s.offhand(),b.survival.offhand());assert!(drops.is_empty());
        assert_eq!((s.hunger,s.saturation,s.exhaustion),(0.,0.,0.));
        assert_eq!(s.health,if phase=="normal-floor"{1.}else{10.});
    }else{
        assert_eq!((s.health,s.hunger),(20.,20.));assert_eq!(s.saturation,5.);
        assert_eq!(s.exhaustion,0.);
        if phase=="hard-death-save"{
            // The Death UI freezes native row motion. Save from that UI
            // before any live respawn frame, so exact original two rows.
            assert!(s.inventory.slots.iter().all(Option::is_none)&&s.offhand().is_none());
            assert_eq!(drops.len(),2);
            assert_eq!(drops[0].stack,stone);assert_eq!(drops[1].stack,torch);
            for d in drops{
                assert_eq!((d.pos.x,d.pos.z),(p.spawn.x,p.spawn.z));assert!((d.pos.y-(p.spawn.y+0.5)).abs()<0.03);assert_eq!(d.pos,drops[0].pos);assert_eq!(d.vel,Vec3::new(0.,2.,0.));
                assert_eq!((d.age,d.pickup_delay),(0.,1.));
            }
        }else{
            // Actual rendered cold/Respawn frames may legitimately pick
            // up rows at the same spawn. Conservation, never row fiction.
            assert!(drops.len()<=2);assert_eq!(inv[0]+ground[0],3);assert_eq!(inv[1]+ground[1],2);
        }
    }
    assert_eq!(fs::read(&current).unwrap(),raw);assert_eq!(fs::read(&init).unwrap(),initial);
    println!("FOME_PHYSICAL_ARCHIVE_OK phase={phase} difficulty={:?} health={} hunger={} sat={} effort={} ticks={} ground_rows={} inv_stone={} inv_torch={} ground_stone={} ground_torch={} exact_total=1 native_read_only=1",
        expected,s.health,s.hunger,s.saturation,s.exhaustion,clock.simulated_ticks(),drops.len(),inv[0],inv[1],ground[0],ground[1]);
}
fn main(){
    let a:Vec<_>=std::env::args().collect();
    match a.get(1).map(String::as_str){
        Some("ui")=>{assert_eq!(a.len(),4);death_ui(a[2].parse().unwrap(),a[3].parse().unwrap());}
        Some("case")=>{assert_eq!(a.len(),5);read_case(&rooted(&a[2]),&rooted(&a[3]),&a[4]);}
        _=>panic!("explicit read-only Fome witness mode"),
    }
}
