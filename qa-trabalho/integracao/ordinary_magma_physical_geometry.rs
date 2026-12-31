//! Read-only native renderer geometry witness for later foreground Magma QA.
//! Inputs are template labels/coordinates, never a live App or a screen.
use jogo_voxel::{hud::{self,HudVertex,SlotView,HeartStyle,SurvivalHudCache,DebugOverlayCache},
    perf::DebugInfo,shell::{self,WorldRowView}};
use std::collections::BTreeSet;

const NAMES:[&str;7]=["01 Fome","02 Pacifico","03 Nado","04 Toque suave","05 Prata tijolos","06 Prata musgo","07 Magma"];
const MARGIN:f32=0.32;
const F3_COLOR:[f32;4]=[0.92,0.96,1.0,0.95];
const MENU_COLOR:[f32;4]=[0.98,0.97,0.92,1.0];

#[derive(Clone,Copy,Debug)]
struct Rect{x0:f32,y0:f32,x1:f32,y1:f32,c:[f32;4]}
impl Rect {
    fn inside(self,x:f32,y:f32,m:f32)->bool{x>self.x0+m&&x<self.x1-m&&y>self.y0+m&&y<self.y1-m}
    fn overlaps(self,x:f32,y:f32,m:f32)->bool{x>=self.x0-m&&x<=self.x1+m&&y>=self.y0-m&&y<=self.y1+m}
}
fn bounds(v:&[HudVertex],w:u32,h:u32)->Rect{
    let mut r=Rect{x0:f32::INFINITY,y0:f32::INFINITY,x1:f32::NEG_INFINITY,y1:f32::NEG_INFINITY,c:v[0].color};
    for p in v {
        let x=(1.+p.position[0])*w as f32/2.;let y=(1.-p.position[1])*h as f32/2.;
        assert!(x.is_finite()&&y.is_finite());
        r.x0=r.x0.min(x);r.x1=r.x1.max(x);r.y0=r.y0.min(y);r.y1=r.y1.max(y);
    }
    r
}
fn is_quad(v:&[HudVertex])->bool{
    if v.len()!=6||v.iter().any(|p|p.color!=v[0].color){return false;}
    let p=[v[0].position,v[1].position,v[2].position,v[3].position,v[4].position,v[5].position];
    p[0]==p[3]&&p[2]==p[4]&&p[0][0]==p[5][0]&&p[0][1]==p[1][1]&&
    p[1][0]==p[2][0]&&p[2][1]==p[5][1]&&p[0][0]<p[1][0]&&p[0][1]<p[2][1]
}
fn quads(v:&[HudVertex],color:[f32;4],w:u32,h:u32)->Vec<Rect>{
    assert_eq!(v.len()%6,0);
    v.chunks_exact(6).filter(|q|q[0].color==color).map(|q|{
        assert!(is_quad(q),"native text is not expected exact quad geometry");bounds(q,w,h)
    }).collect()
}
fn contains_vertices(full:&[HudVertex],part:&[HudVertex])->bool{
    !part.is_empty()&&full.windows(part.len()).any(|v|v.iter().zip(part).all(|(a,b)|a.position==b.position&&a.color==b.color))
}
fn extent(rects:&[Vec<Rect>],w:u32,h:u32)->(u32,u32,u32,u32){
    let x0=rects.iter().flatten().map(|r|r.x0).fold(f32::INFINITY,f32::min).floor().max(0.) as u32;
    let y0=rects.iter().flatten().map(|r|r.y0).fold(f32::INFINITY,f32::min).floor().max(0.) as u32;
    let x1=rects.iter().flatten().map(|r|r.x1).fold(f32::NEG_INFINITY,f32::max).ceil().min(w as f32) as u32;
    let y1=rects.iter().flatten().map(|r|r.y1).fold(f32::NEG_INFINITY,f32::max).ceil().min(h as f32) as u32;
    assert!(x0<x1&&y0<y1&&x1<=w&&y1<=h,"empty/clipped native text extent");
    (x0,y0,x1,y1)
}
// Only keep pixel centers that all candidate native glyph geometries classify
// unambiguously. 1 = within margin of edge, 2 = strong foreground.
fn glyph_grid(rects:&[Rect],e:(u32,u32,u32,u32))->Vec<u8>{
    let (x0,y0,x1,y1)=e;let stride=(x1-x0)as usize;
    let mut g=vec![0u8;stride*(y1-y0)as usize];
    for r in rects{
        let a=(r.x0-MARGIN).floor().max(x0 as f32) as u32;
        let b=(r.y0-MARGIN).floor().max(y0 as f32) as u32;
        let c=(r.x1+MARGIN).ceil().min(x1 as f32) as u32;
        let d=(r.y1+MARGIN).ceil().min(y1 as f32) as u32;
        for y in b..d{for x in a..c{
            let (px,py)=(x as f32+0.5,y as f32+0.5);
            let v=if r.inside(px,py,MARGIN){2}else if r.overlaps(px,py,MARGIN){1}else{0};
            let i=(y-y0)as usize*stride+(x-x0)as usize;g[i]=g[i].max(v);
        }}
    }
    g
}
fn glyph_masks(tag:&str,rows:&[Vec<Rect>],valid_count:usize,w:u32,h:u32,emit:bool){
    assert!(rows.len()<=128&&valid_count>1&&valid_count<=rows.len());
    assert!(rows[..valid_count].iter().all(|r|!r.is_empty()));
    let e=extent(rows,w,h);let (x0,y0,x1,y1)=e;
    let grids=rows.iter().map(|r|glyph_grid(r,e)).collect::<Vec<_>>();
    let wanted=(1u128<<valid_count)-1;
    let mut seen=vec![0usize;rows.len()];let mut common=0usize;
    let mut points=Vec::new();let mut unique=BTreeSet::new();
    for y in y0..y1{for x in x0..x1{
        let i=(y-y0)as usize*(x1-x0)as usize+(x-x0)as usize;
        if grids.iter().any(|g|g[i]==1){continue;}
        let mask=grids.iter().enumerate().fold(0u128,|m,(n,g)|m|if g[i]==2{1u128<<n}else{0});
        if mask==0{continue;}
        if mask&wanted==wanted{common+=1;}
        for n in 0..rows.len(){if mask>>n&1!=0{seen[n]+=1;}}
        points.push((x,y,mask));unique.insert(mask);
    }}
    assert!(common>=4&&seen[..valid_count].iter().all(|n|*n>=4),"ambiguous/small glyph calibration {tag} {w}x{h}");
    // Distinguish every admitted template from every other admitted and
    // every explicit negative. Negatives need not distinguish each other.
    let mut minimum=usize::MAX;
    for a in 0..valid_count{for b in a+1..rows.len(){
        let distinct=points.iter().filter(|(_,_,m)|((*m>>a)^(*m>>b))&1!=0).count();
        assert!(distinct>=2,"ambiguous glyph templates {tag} {a} {b} {w}x{h}");
        minimum=minimum.min(distinct);
    }}
    if emit{for (x,y,m) in &points{println!("MASK {tag} {x} {y} {m:032x}");}}
    println!("MAGMA_GEOMETRY_GLYPH_OK tag={tag} width={w} height={h} valid={valid_count} negatives={} points={} masks={} common={common} min_pair={minimum} native_only=1",rows.len()-valid_count,points.len(),unique.len());
}
fn position_line(x:f32,y:f32,z:f32,chunk:[i32;2])->Vec<String>{
    DebugInfo{position:[x,y,z],chunk,..DebugInfo::default()}.lines()
}
fn f3_rects(lines:&[String],w:u32,h:u32)->Vec<Rect>{
    assert!(lines.len()>7);
    let aspect=w as f32/h as f32;
    // Actual cache path used by render/mod.rs. Blank other rows are only
    // for isolating its pure native glyph geometry, not a fake screen.
    let mut isolated=vec![String::new();lines.len()];isolated[7]=lines[7].clone();
    let mut full=Vec::new();DebugOverlayCache::default().append(&mut full,aspect,lines);
    let mut sub=Vec::new();DebugOverlayCache::default().append(&mut sub,aspect,&isolated);
    assert!(sub.len()>=6);assert!(contains_vertices(&full,&sub[6..]));
    quads(&sub[6..],F3_COLOR,w,h)
}
fn f3(w:u32,h:u32,emit:bool){
    let mut rows=Vec::new();
    // One-digit X domain. The actual physical room remains within X 6–9.
    // Y text is player.y minus 64, so internal 241 appears as 177.0.
    for n in 0..100{
        let x=n as f32/10.;let lines=position_line(x,241.,8.5,[0,0]);
        assert_eq!(lines[7],format!("POS X {x:.1} Y 177.0 Z 8.5  CHUNK 0 0"));
        rows.push(f3_rects(&lines,w,h));
        if emit{println!("TEMPLATE F3 {n} {}",lines[7]);}
    }
    for (x,y,z,c) in [(8.5,240.9,8.5,[0,0]),(8.5,241.1,8.5,[0,0]),(8.5,241.,8.4,[0,0]),
        (8.5,241.,8.6,[0,0]),(8.5,241.,8.5,[1,0]),(8.5,241.,8.5,[0,-1]),
        (10.0,241.,8.5,[0,0]),(-0.5,241.,8.5,[-1,0])]{
        let lines=position_line(x,y,z,c);if emit{println!("NEGATIVE F3 {} {}",rows.len(),lines[7]);}
        rows.push(f3_rects(&lines,w,h));
    }
    if emit{println!("NEGATIVE F3 {} absent-position-row",rows.len());}
    rows.push(Vec::new()); // overlay absent cannot provide calibrated foreground
    assert_eq!(position_line(8.32,241.,8.5,[0,0])[7],position_line(8.3,241.,8.5,[0,0])[7]);
    assert_eq!(position_line(7.67,241.,8.5,[0,0])[7],position_line(7.7,241.,8.5,[0,0])[7]);
    assert_eq!(position_line(8.49,241.,8.5,[0,0])[7],position_line(8.5,241.,8.5,[0,0])[7]);
    assert_eq!(position_line(8.51,241.,8.5,[0,0])[7],position_line(8.5,241.,8.5,[0,0])[7]);
    glyph_masks("F3",&rows,100,w,h,emit);
}
fn menu(w:u32,h:u32,emit:bool){
    let aspect=w as f32/h as f32;
    assert_eq!(shell::WORLD_ROWS_VISIBLE,6);
    let rects=shell::world_row_rects(aspect);assert_eq!(rects.len(),6);
    let buttons=shell::worlds_buttons(aspect,true);
    for row in 0..6{
        let rect=rects[row];let mut candidates=Vec::new();
        let tag=format!("ROW{row}");
        for (i,name) in NAMES.iter().enumerate(){for active in [false,true]{
            // Native name geometry depends only on active, not hovered,
            // detail, rank/date or the other visible rows.
            let list=(0..6).map(|j|WorldRowView{name:if j==row{(*name).to_owned()}else{NAMES[(i+j+1)%7].to_owned()},
                detail:"survival - seed 197 - native template".into()}).collect::<Vec<_>>();
            let selected=if active{row}else{(row+1)%6};
            let full=shell::build_worlds_screen(aspect,&list,Some(selected),None,&buttons,0,None,None);
            let hover=shell::build_worlds_screen(aspect,&list,Some(selected),Some(row),&buttons,0,None,None);
            let x=rect.x0+if active{0.065}else{0.035}/aspect;
            let px=hud::fit_px_h(name,rect.x1-x-0.03/aspect,0.013,aspect);
            assert!(px>0.&&px.is_finite());
            let mut text=Vec::new();hud::push_text(&mut text,name,x,rect.y1-0.014,px,aspect,MENU_COLOR);
            assert!(contains_vertices(&full,&text)&&contains_vertices(&hover,&text),"native world row label mismatch");
            let q=quads(&text,MENU_COLOR,w,h);
            assert!(q.iter().all(|q|q.x0>(1.+rect.x0)*w as f32/2.&&q.x1<(1.+rect.x1)*w as f32/2.
                &&q.y0>(1.-rect.y1)*h as f32/2.&&q.y1<(1.-rect.y0)*h as f32/2.));
            if emit{println!("TEMPLATE {tag}-A{} {i} name={name}",u8::from(active));}
            candidates.push(q);
        }}
        // Calibration for selected/unselected shifts should not expect
        // an identical common glyph across every active/name combination.
        // See independent same-active/native full-name masks below.
        for active in [false,true]{
            let subset=candidates.iter().skip(active as usize).step_by(2).cloned().collect::<Vec<_>>();
            let mut tests=subset;tests.push(Vec::new());
            if emit{println!("NEGATIVE {tag}-A{} 7 absent-label",u8::from(active));}
            // Distinct seven names at same active state; separately prove
            // selected card/diamond in real foreground, not here.
            glyph_masks(&format!("{tag}-A{}",u8::from(active)),&tests,7,w,h,emit);
        }
    }
    println!("MAGMA_GEOMETRY_MENU_OK visible_rows=6 names=7 active_states=2 scroll_0_1_possible=1 order_read_live_later=1 native_only=1");
}
#[derive(Clone,Copy)]
enum Primitive{Quad(Rect),Other(Rect)}
fn primitives(v:&[HudVertex],w:u32,h:u32)->Vec<Primitive>{
    assert_eq!(v.len()%3,0);let mut p=Vec::new();let mut i=0;
    while i<v.len(){
        if i+6<=v.len()&&is_quad(&v[i..i+6]){p.push(Primitive::Quad(bounds(&v[i..i+6],w,h)));i+=6;}
        else{p.push(Primitive::Other(bounds(&v[i..i+3],w,h)));i+=3;}
    }
    p
}
fn uniform_top(p:&[Primitive],x:f32,y:f32)->Option<[f32;4]>{
    for t in p.iter().rev(){
        let r=match t{Primitive::Quad(r)|Primitive::Other(r)=>*r};
        if !r.overlaps(x,y,MARGIN){continue;}
        return match t{Primitive::Quad(r) if r.inside(x,y,MARGIN)&&r.c[3]>0.=>Some(r.c),_=>None};
    }
    None
}
fn touches(p:&[Primitive],x:f32,y:f32)->bool{
    p.iter().any(|t|match t{Primitive::Quad(r)|Primitive::Other(r)=>r.overlaps(x,y,MARGIN)})
}
fn native_hud(aspect:f32,hp:f32,creative:bool,t:f32)->Vec<HudVertex>{
    let mut split=false;SurvivalHudCache::default().build(aspect,0,[SlotView::default();9],hp,10.,None,creative,0.,0,t,false,0.,0,HeartStyle::Normal,Some(&mut split))
}
fn hud_points(w:u32,h:u32,emit:bool){
    let aspect=w as f32/h as f32;
    let states=(0..=20).map(|hp|primitives(&native_hud(aspect,hp as f32,false,0.),w,h)).collect::<Vec<_>>();
    let later=(0..=20).map(|hp|primitives(&native_hud(aspect,hp as f32,false,1.),w,h)).collect::<Vec<_>>();
    let creative=primitives(&native_hud(aspect,20.,true,0.),w,h);
    let (iw,ih,step,y)=hud::status_row_geometry(aspect);
    let left=-(9.*0.115/aspect+8.*0.008/aspect)/2.;
    let (x0,x1,y0,y1)=((1.+left)*w as f32/2.,(1.+left+9.*step+iw)*w as f32/2.,(1.-y-ih)*h as f32/2.,(1.-y)*h as f32/2.);
    let mut points=Vec::new();let mut common=0;
    for py in y0.ceil()as u32..y1.floor()as u32{for px in x0.ceil()as u32..x1.floor()as u32{
        let (x,y)=(px as f32+0.5,py as f32+0.5);
        let Some(colors)=states.iter().map(|s|uniform_top(s,x,y)).collect::<Option<Vec<_>>>()else{continue;};
        if later.iter().zip(&colors).any(|(s,c)|uniform_top(s,x,y)!=Some(*c))||touches(&creative,x,y){continue;}
        if colors[1][3]==1.&&colors[1..].iter().all(|c|*c==colors[1]){common+=1;}
        points.push((px,py,colors));
    }}
    // The scene contribution after native source-alpha blend is unknown;
    // require disjoint linear intervals for every pair, not guessed RGB.
    let mut minimum=usize::MAX;
    for a in 0..21{for b in a+1..21{
        let n=points.iter().filter(|(_,_,cs)|(0..3).any(|k|{let ca=cs[a];let cb=cs[b];let lo_a=ca[k]*ca[3];let hi_a=lo_a+1.-ca[3];let lo_b=cb[k]*cb[3];let hi_b=lo_b+1.-cb[3];lo_a>hi_b+0.03||lo_b>hi_a+0.03})).count();
        assert!(n>=2,"ambiguous native heart health {a} {b} {w}x{h}");minimum=minimum.min(n);
    }}
    assert!(common>=4);
    if emit{for (x,y,colors) in &points{
        let c=colors.iter().map(|c|c.iter().map(|v|format!("{:08x}",v.to_bits())).collect::<Vec<_>>().join(",")).collect::<Vec<_>>().join(";");
        println!("HEART {x} {y} {c} creative=scene_unknown");
    }}
    println!("MAGMA_GEOMETRY_HEART_OK width={w} height={h} hp_states=21 points={} common={common} min_pair={minimum} blend_bound_disjoint=1 creative_no_native_status_cover=1 creative_scene_unknown=1 native_only=1",points.len());
    let v=native_hud(aspect,20.,false,0.);
    let cross=quads(&v[..60],[1.,1.,1.,0.95],w,h);
    let mut count=0;
    for q in cross{
        let x=((q.x0+q.x1)/2.).floor()as u32;let y=((q.y0+q.y1)/2.).floor()as u32;
        if q.inside(x as f32+0.5,y as f32+0.5,0.1){
            count+=1;if emit{println!("CROSS {x} {y}");}
        }
    }
    assert!(count>=4,"ambiguous native crosshair");
    println!("MAGMA_GEOMETRY_CROSS_OK points={count} native_only=1");
}
fn ui(w:u32,h:u32,emit:bool){
    assert!(w>=800&&h>=600&&w<=3840&&h<=2160&&w as f32/h as f32>=1.25&&w as f32/h as f32<=2.1,"unsupported native client size");
    f3(w,h,emit);menu(w,h,emit);hud_points(w,h,emit);
    println!("MAGMA_PHYSICAL_GEOMETRY_OK width={w} height={h} no_screen_or_app=1");
}
fn main(){
    assert!(jogo_voxel::texpack::global().is_none()&&jogo_voxel::texpack::hud_sprites().is_none(),"procedural witness only");
    let a=std::env::args().collect::<Vec<_>>();
    match a.get(1).map(String::as_str){
        Some("ui")=>{assert_eq!(a.len(),4);ui(a[2].parse().unwrap(),a[3].parse().unwrap(),true);}
        Some("self-test")=>{assert_eq!(a.len(),2);for (w,h) in [(800,600),(1024,768),(1000,700),(1016,731),(1920,1080)]{ui(w,h,false);}}
        _=>panic!("explicit read-only geometry mode"),
    }
}
