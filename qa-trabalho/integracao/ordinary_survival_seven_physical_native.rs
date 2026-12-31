//! Disposable Windows physical QA read-only native UI/archive witness.
//! Copied by CI into isolated current/prior examples; never a player binary.
use jogo_voxel::{block::{AIR,MOSSY_COBBLESTONE,STONE,MAGMA},dimension::Dimension,
    estruturas_menores::MOSSY_STONE_BRICKS,masmorra::infestada,
    hud::{self,HudVertex,SlotView},math::{IVec3,Vec3},native_world_clock,
    save,shell::{self,Difficulty,SettingId,Settings},survival::GameMode};
use std::{fs,path::{Path,PathBuf}};
const SLUGS:[&str;7]=["01-fome","02-pacifico","03-nado","04-toque-suave","05-prata-tijolos","06-prata-musgo","07-magma"];
const NAMES:[&str;7]=["01 Fome","02 Pacifico","03 Nado","04 Toque suave","05 Prata tijolos","06 Prata musgo","07 Magma"];
const ROOT_MARKER:&str="qa-survival-infestation-root.txt";
const ROOT_SIGN:&[u8]=b"TECHCRAFT SURVIVAL INFESTATION AUTHOR 1\n";
fn plain(p:&Path,dir:bool){
    let m=fs::symlink_metadata(p).unwrap();
    assert!(!m.file_type().is_symlink()&&if dir{m.is_dir()}else{m.is_file()}, "{p:?}");
    #[cfg(windows)]{use std::os::windows::fs::MetadataExt;assert_eq!(m.file_attributes()&0x400,0);}
}
fn rooted(p:&str)->PathBuf{
    let root=PathBuf::from(p);assert!(root.is_absolute());plain(&root,true);let root=root.canonicalize().unwrap();
    plain(&root.join(ROOT_MARKER),false);assert_eq!(fs::read(root.join(ROOT_MARKER)).unwrap(),ROOT_SIGN);
    plain(&root.join("mundos"),true);root
}
fn worlds(root:&Path)->Vec<shell::WorldEntry>{
    let rows=shell::list_worlds(&root.join("mundos"));assert_eq!(rows.len(),7);
    for slug in SLUGS{
        let e=rows.iter().find(|e|e.slug==slug).unwrap();let i=SLUGS.iter().position(|s|*s==slug).unwrap();
        assert_eq!((e.name.as_str(),e.seed,e.mode.as_deref()),(NAMES[i],Some(197),Some("survival")));
        assert_eq!(e.dir,root.join("mundos").join(slug));plain(&e.dir,true);
        for f in ["meta.cfg","mundo.dvxl","qa-survival-infestation-room.txt"]{plain(&e.dir.join(f),false);}
        assert_eq!(fs::read(e.dir.join("qa-survival-infestation-room.txt")).unwrap(),format!("TECHCRAFT SURVIVAL INFESTATION INITIAL 1 {slug}\n").as_bytes());
    }
    rows
}
fn order(root:&Path){
    for (i,e) in worlds(root).iter().enumerate(){
        println!("SURV_PHYSICAL_MENU_ROW rank={i} slug={} seed={} name={}",e.slug,e.seed.unwrap(),e.name);
    }
    println!("SURV_PHYSICAL_MENU_ORDER_OK native_seven=7 read_only=1");
}
#[derive(Clone,Copy)]
struct PixelRect{x0:f32,y0:f32,x1:f32,y1:f32,c:[f32;4]}
fn quads(v:&[HudVertex],w:u32,h:u32)->Vec<PixelRect>{
    assert_eq!(v.len()%6,0);
    v.chunks_exact(6).filter_map(|q|{
        if !q.iter().all(|v|v.color==q[0].color){return None;}
        let mut x0=f32::INFINITY;let mut x1=f32::NEG_INFINITY;
        let mut y0=f32::INFINITY;let mut y1=f32::NEG_INFINITY;
        for v in q{
            let x=(1.+v.position[0])*w as f32/2.;
            let y=(1.-v.position[1])*h as f32/2.;
            x0=x0.min(x);x1=x1.max(x);y0=y0.min(y);y1=y1.max(y);
        }
        Some(PixelRect{x0,y0,x1,y1,c:q[0].color})
    }).collect()
}
fn interior(q:PixelRect,x:f32,y:f32,m:f32)->bool{x>=q.x0+m&&x<=q.x1-m&&y>=q.y0+m&&y<=q.y1-m}
fn overlaps(q:PixelRect,x:f32,y:f32,m:f32)->bool{x>=q.x0-m&&x<=q.x1+m&&y>=q.y0-m&&y<=q.y1+m}
fn ui(w:u32,h:u32){
    assert!(w>=800&&h>=600);let aspect=w as f32/h as f32;
    let row=shell::settings_row_rects(aspect);assert_eq!(row.len(),11);
    assert_eq!(SettingId::ALL[9],SettingId::Difficulty);
    let [x0,x1,y0,y1]=[(1.+row[9].x0)*w as f32/2.,(1.+row[9].x1)*w as f32/2.,
        (1.-row[9].y1)*h as f32/2.,(1.-row[9].y0)*h as f32/2.];
    let states=[Difficulty::Peaceful,Difficulty::Easy,Difficulty::Normal,Difficulty::Hard];
    let all:Vec<Vec<PixelRect>>=states.iter().map(|d|{
        let mut settings=Settings::default();settings.difficulty=*d;
        let rows:Vec<_>=SettingId::ALL.iter().map(|id|(id.label().to_string(),format!("< {} >",settings.value_text(*id)))).collect();
        let back=shell::settings_buttons(aspect).remove(0);
        let full=shell::build_settings_screen(aspect,&rows,9,None,&back,false);
        let (label_box,value_box,px_h)=shell::settings_row_text_boxes(aspect,row[9],&rows[9].0,&rows[9].1);
        // Exact native shell::build_settings_screen value text call.
        let top_y=label_box.y1-2.0*(5.0*px_h/7.0);
        let mut value=Vec::new();
        hud::push_text(&mut value,&rows[9].1,value_box.x0,top_y,px_h,aspect,[0.98,0.85,0.45,1.]);
        assert!(full.windows(value.len()).any(|s|s.iter().zip(&value).all(|(a,b)|a.position==b.position&&a.color==b.color)));
        quads(&value,w,h).into_iter()
            .filter(|q|q.c==[0.98,0.85,0.45,1.]&&q.x0>(x0+x1)/2.&&q.x1<x1&&q.y0>y0&&q.y1<y1).collect()
    }).collect();
    assert!(all.iter().all(|x|!x.is_empty()));
    let mut masks=[0usize;16];
    // Exact native text geometry, sample only where every candidate is
    // safely inside or outside its actual glyph rectangles.
    for y in y0.ceil() as u32..y1.floor() as u32{for x in ((x0+x1)/2.).ceil() as u32..x1.floor() as u32{
        let (px,py)=(x as f32+0.5,y as f32+0.5);let mut mask=0u32;let mut valid=true;
        for (i,qs) in all.iter().enumerate(){
            if qs.iter().any(|q|interior(*q,px,py,0.7)){mask|=1<<i;}
            else if qs.iter().any(|q|overlaps(*q,px,py,0.7)){valid=false;break;}
        }
        if valid&&mask!=0{masks[mask as usize]+=1;println!("DIFFPOINT {x} {y} {mask}");}
    }}
    assert!(masks[15]>=4,"missing common glyph calibration");
    for a in 0..4{for b in a+1..4{
        assert!((1..15).any(|m|masks[m]>0&&((m>>a)&1)!=((m>>b)&1)),"ambiguous glyph pair");
    }}
    // Active row's exact native COLOR_GOLD strip is left 0.012/aspect.
    for (i,r) in row.iter().enumerate(){
        let x=((1.+r.x0+0.006/aspect)*w as f32/2.).floor() as u32;
        let cy=(1.-(r.y0+r.y1)/2.)*h as f32/2.;
        for dy in [-2.,0.,2.]{println!("ROWPOINT {i} {x} {}",(cy+dy).floor() as u32);}
    }
    // Playing readiness: actual native Survival HUD geometry, no artwork
    // required. First heart is fully filled in every non-dead room.
    let hud=quads(&hud::build_survival_hud(aspect,0,[SlotView::default();9],20.,20.,None,false,0.,0),w,h);
    let (iw,ih,_,y)=hud::status_row_geometry(aspect);
    let left=-(9.0*0.115/aspect+8.*0.008/aspect)/2.;
    let (hx0,hx1,hy0,hy1)=((1.+left)*w as f32/2.,(1.+left+iw)*w as f32/2.,(1.-y-ih)*h as f32/2.,(1.-y)*h as f32/2.);
    let mut heart=0;
    for py in hy0.ceil() as u32..hy1.floor() as u32{for px in hx0.ceil() as u32..hx1.floor() as u32{
        let (x,y)=(px as f32+0.5,py as f32+0.5);
        if let Some(q)=hud.iter().rev().find(|q|overlaps(**q,x,y,0.)){
            if interior(*q,x,y,0.65)&&q.c[3]==1.&&q.c[0]>q.c[1]+0.2&&q.c[0]>q.c[2]+0.2{
                println!("HEARTPOINT {px} {py} {} {} {}",q.c[0],q.c[1],q.c[2]);heart+=1;
            }
        }
    }}
    assert!(heart>=4,"native opaque heart sample unavailable");
    let mut cross=0;
    for q in hud.iter().filter(|q|q.c==[1.,1.,1.,0.95]&&q.x0>w as f32*0.45&&q.x1<w as f32*0.55&&q.y0>h as f32*0.45&&q.y1<h as f32*0.55){
        let x=((q.x0+q.x1)/2.).floor() as u32;let y=((q.y0+q.y1)/2.).floor() as u32;
        if interior(*q,x as f32+0.5,y as f32+0.5,0.1){println!("CROSSPOINT {x} {y}");cross+=1;}
    }
    assert!(cross>=4,"crosshair native geometry too small");
    println!("SURV_PHYSICAL_UI_GEOMETRY_OK width={w} height={h} states=4 row_points=33 heart_points={heart} cross_points={cross}");
}
fn read_case(pristine:&Path,root:&Path,slug:&str,phase:&str){
    let n=SLUGS.iter().position(|s|*s==slug).unwrap();
    let init=worlds(pristine).into_iter().find(|e|e.slug==slug).unwrap();
    let e=worlds(root).into_iter().find(|e|e.slug==slug).unwrap();
    let cfg=root.join("configuracoes.cfg");plain(&cfg,false);
    let expected=if phase=="order-normal"{assert_eq!(n,0);Difficulty::Normal}else if n==0{Difficulty::Easy}else if n==1{Difficulty::Peaceful}else{Difficulty::Normal};
    let settings=Settings::load(&cfg);assert_eq!(settings.difficulty,expected);
    let audio=root.join("audio.cfg");plain(&audio,false);
    assert_eq!(fs::read_to_string(audio).unwrap(),settings.audio_config().to_text());
    let initial=fs::read(&init.save_path).unwrap();let raw=fs::read(&e.save_path).unwrap();assert_ne!(initial,raw);
    let before=save::game_from_bytes(&initial).unwrap();let g=save::game_from_bytes(&raw).unwrap();
    assert_eq!((g.base_seed,g.world.seed,g.dimension),(197,197,Dimension::Overworld));
    assert_eq!(g.others.len(),2);for(d,dim)in g.others.iter().zip([Dimension::Infernal,Dimension::Final]){
        assert_eq!((d.dimension,d.world.dimension,d.world.seed),(dim,dim,dim.seed_for(197)));
        assert!(d.world.masmorra.peixes.is_empty()&&d.world.farm_records().is_empty()&&d.world.drop_records().is_empty());
    }
    let p=g.player.as_ref().unwrap();let b=before.player.as_ref().unwrap();let s=&p.survival;
    assert_eq!(s.mode,GameMode::Survival);assert!(s.effects.is_empty()&&s.armor.iter().all(Option::is_none));
    assert_eq!((p.spawn,p.yaw,p.pitch),(b.spawn,b.yaw,b.pitch));
    assert_eq!(p.pos.x,b.pos.x);assert_eq!(p.pos.z,b.pos.z);
    assert_eq!(s.inventory,b.survival.inventory);assert_eq!(s.offhand(),b.survival.offhand());
    assert_eq!((s.hunger,s.saturation,s.exhaustion),(b.survival.hunger,b.survival.saturation,b.survival.exhaustion));
    assert!(g.world.masmorra.peixes.is_empty()&&g.world.farm_records().is_empty()&&g.world.drop_records().is_empty());
    let clock=native_world_clock::archived(&g.world).unwrap();
    assert!(clock.daylight()&&clock.simulated_ticks()>0&&clock.day_ticks()==6000+clock.simulated_ticks());
    if phase=="order-normal"{assert!(s.health>=1.&&s.health<11.);}
    else if n==0{assert!((10.0..=11.0).contains(&s.health));}
    else if n==1{assert!((9.0..=20.0).contains(&s.health));}
    else{assert_eq!(s.health,20.);}
    if n==2{
        assert!(p.pos.y>221.&&p.pos.y<=b.pos.y&&s.air_timer>0.&&s.air_timer<15.);
    }else{
        assert!((p.pos.y-b.pos.y).abs()<0.03);assert_eq!(s.air_timer,15.);
    }
    if (3..=5).contains(&n){
        assert_eq!(g.world.get_block(IVec3::new(8,151,8)),infestada(if n==3{3}else{0}));
        if (4..=5).contains(&n){assert_eq!(g.world.get_block(IVec3::new(9,151,8)),if n==4{MOSSY_STONE_BRICKS}else{MOSSY_COBBLESTONE});}
        assert_ne!(g.world.get_block(IVec3::new(8,151,8)),AIR);
    }
    if n==6{
        use jogo_voxel::alchemy::{PotionSpec,PotionKind,PotionVariant,EffectKind};
        let spec=PotionSpec{kind:PotionKind::Effect(EffectKind::FireResistance),variant:PotionVariant::Base,splash:false};
        assert_eq!(spec.item_id().0,542);assert_eq!(spec.effect(),Some((EffectKind::FireResistance,0,180.)));
        assert_eq!((p.pos,p.spawn,p.yaw,p.pitch),(Vec3::new(6.5,241.,8.5),Vec3::new(6.5,241.,8.5),-std::f32::consts::FRAC_PI_2,0.));
        assert_eq!((s.health,s.hunger,s.saturation,s.exhaustion,s.air_timer,s.fire_timer,s.absorption()),(20.,10.,0.,0.,15.,0.,0.));
        assert_eq!(s.use_counter,0);assert!(s.offhand().is_none());assert!(s.effects.is_empty());
        let reg=jogo_voxel::item::ItemRegistry::new();let mut expected=s.inventory.clone();expected.slots.fill(None);expected.slots[0]=Some(jogo_voxel::item::ItemStack::new(&reg,spec.item_id(),1));
        assert_eq!(s.inventory.selected,0);assert_eq!(s.inventory,expected);
        for x in 2..=13{for z in 2..=13{for y in 240..=247{
            let at=IVec3::new(x,y,z);assert!(g.world.is_resident(at));
            assert_eq!(g.world.get_block(at),if y>240{AIR}else if x==8&&z==8{MAGMA}else{STONE});
        }}}
        assert_eq!(g.world.collision_top(IVec3::new(6,240,8)),Some(241.));
        assert_eq!(g.world.collision_top(IVec3::new(8,240,8)),Some(241.));
        println!("SURV_SEVEN_MAGMA_INITIAL_ARCHIVE_OK phase={phase} safe_spawn=1 potion_542=1 no_effect=1 air15=1 untouched_magma=1");
    }
    assert_eq!(fs::read(&e.save_path).unwrap(),raw);assert_eq!(fs::read(&init.save_path).unwrap(),initial);
    println!("SURV_PHYSICAL_ARCHIVE_OK slug={slug} phase={phase} difficulty={:?} health={} hunger={} sat={} effort={} air={} x={} y={} z={} ticks={} fish=0 actual_stock=1 native_read_only=1",
        expected,s.health,s.hunger,s.saturation,s.exhaustion,s.air_timer,p.pos.x,p.pos.y,p.pos.z,clock.simulated_ticks());
}
fn main(){
    let a:Vec<_>=std::env::args().collect();
    match a[1].as_str(){
        "ui"=>{assert_eq!(a.len(),4);ui(a[2].parse().unwrap(),a[3].parse().unwrap());}
        "order"=>{assert_eq!(a.len(),3);order(&rooted(&a[2]));}
        "case"=>{assert_eq!(a.len(),6);read_case(&rooted(&a[2]),&rooted(&a[3]),&a[4],&a[5]);}
        _=>panic!("explicit read-only witness mode"),
    }
}
