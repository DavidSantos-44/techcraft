//! Pure native left X-prefix geometry for bounded ordinary physical sprint/swim QA.
//! No App, no screenshot, no input, no save, no production changes.
use jogo_voxel::{hud::{HudVertex,DebugOverlayCache},perf::DebugInfo};
use std::collections::{BTreeMap,BTreeSet};
const MARGIN:f32=0.32;
const F3_COLOR:[f32;4]=[0.92,0.96,1.0,0.95];
const PANEL_COLOR:[f32;4]=[0.02,0.02,0.04,0.72];
const VALID:usize=140;
const NONNEG:usize=1000;
const PREFIX:usize=12;
const SIZES:[(u32,u32);6]=[(800,600),(1024,768),(1000,700),(1016,731),(1920,1080),(1000,711)];
#[derive(Clone,Copy,Debug,PartialEq)]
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

fn shadow_color()->[f32;4]{[0.,0.,0.,0.55*F3_COLOR[3]]}
fn native_lines(x:f32,variant:usize)->Vec<String>{
    let (y,z,c)=match variant{
        0=>(241.,8.5,[0,0]),
        1=>(244.5,8.5,[0,0]),
        2=>(239.7,-123.4,[-1,12]),
        3=>(1.,12345.,[99,-99]),
        4=>(10000.,-0.01,[123456,-9876]),
        _=>panic!("unsupported suffix variant"),
    };
    let mut info=DebugInfo{position:[x,y,z],chunk:c,..DebugInfo::default()};
    if variant>0{
        info.fps=1234.5;
        info.biome=match variant{1=>"montanhas".into(),2=>"floresta de pinheiros".into(),3=>"oceano gelado".into(),4=>"Água, montanhas e bioma mais longo".into(),_=>unreachable!()};
        info.digital="REDE - OUTRA LINHA LONGA NO OVERLAY NATIVO".into();
    }
    let lines=info.lines();
    assert!(lines.len()>8);
    assert_eq!(lines[7],format!("POS X {x:.1} Y {:.1} Z {z:.1}  CHUNK {} {}",y-64.,c[0],c[1]));
    lines
}
fn isolated_lines(lines:&[String],row:String)->Vec<String>{
    let mut out=vec![String::new();lines.len()];
    out[7]=row;out
}
fn native_overlay(lines:&[String],w:u32,h:u32)->Vec<HudVertex>{
    let mut v=Vec::new();
    DebugOverlayCache::default().append(&mut v,w as f32/h as f32,lines);
    assert!(v.len()>=6&&is_quad(&v[..6])&&v[0].color==PANEL_COLOR);
    v
}
#[derive(Clone)]
struct Witness{prefix:String,fg:Vec<Rect>,shadow:Vec<Rect>,panel:Rect,suffix_min_x:f32,above_bottom:f32,below_top:f32}
fn witness(lines:&[String],w:u32,h:u32)->Witness{
    let native_line=lines[7].clone();
    assert!(native_line.is_ascii()&&native_line.len()>=PREFIX);
    let prefix=native_line[..PREFIX].to_owned();
    let full=native_overlay(lines,w,h);
    let row=native_overlay(&isolated_lines(lines,native_line),w,h);
    let part=native_overlay(&isolated_lines(lines,prefix.clone()),w,h);
    // Exact full native cached row, not a second renderer or inferred font.
    let row_index=full.windows(row.len()-6).position(|slice|slice.iter().zip(&row[6..]).all(|(a,b)|a.position==b.position&&a.color==b.color)).expect("exact full native row absent");
    assert!(row_index>=6&&row_index%6==0);
    let row_end=row_index+row.len()-6;
    let fg=quads(&part[6..],F3_COLOR,w,h);
    let shadow=quads(&part[6..],shadow_color(),w,h);
    let all_fg=quads(&row[6..],F3_COLOR,w,h);
    let all_shadow=quads(&row[6..],shadow_color(),w,h);
    assert!(!fg.is_empty()&&!shadow.is_empty()&&contains_vertices(&row,&part[6..6+shadow.len()*6]));
    // Native line uses one shadow pass and one foreground pass. Their
    // actual prefix rectangles must equal the two independent truncated
    // passes exactly (cached fixed advance, no suffix-dependent fitting).
    assert!(all_fg.starts_with(&fg)&&all_shadow.starts_with(&shadow),"native prefix changed within full row");
    assert_eq!(row.len()-6,(all_fg.len()+all_shadow.len())*6);
    assert_eq!(part.len()-6,(fg.len()+shadow.len())*6);
    let suffix_min_x=all_fg[fg.len()..].iter().chain(&all_shadow[shadow.len()..])
        .map(|r|r.x0).fold(f32::INFINITY,f32::min);
    let others_above=&full[6..row_index];
    let others_below=&full[row_end..];
    let above_bottom=others_above.chunks_exact(6).map(|q|bounds(q,w,h).y1).fold(f32::NEG_INFINITY,f32::max);
    let below_top=others_below.chunks_exact(6).map(|q|bounds(q,w,h).y0).fold(f32::INFINITY,f32::min);
    Witness{prefix,fg,shadow,panel:bounds(&full[..6],w,h),suffix_min_x,above_bottom,below_top}
}
fn all_candidates()->Vec<f32>{
    let mut v=(0..NONNEG).map(|n|n as f32/10.).collect::<Vec<_>>();
    // Native sign, wider integer, non-finite and absent controls. Every
    // ordinary nonnegative one-/two-digit tenth is covered exhaustively;
    // these extra controls are representative, not all finite f32 values.
    v.extend([-0.0,-0.1,-1.0,-4.5,-8.5,-9.9,-10.0,-13.9,-99.9,
        100.0,109.9,110.1,130.0,139.9,999.9,1000.0,1234.5,123456.7,
        f32::NAN,f32::INFINITY,f32::NEG_INFINITY]);
    v
}
fn mask_hex(words:&[u64])->String{
    words.iter().rev().map(|v|format!("{v:016x}")).collect::<Vec<_>>().join("")
}

fn numeric_cells(base:&[Witness],w:u32,h:u32)->[(u32,u32);3]{
    let mut cells=[(0,0);3];
    for k in 6..=8{
        let alphabet=base.iter().map(|b|b.prefix.as_bytes()[k]as char).collect::<BTreeSet<_>>();
        let mut native=BTreeMap::new();
        for c in alphabet{
            // Native cache geometry of one isolated character at its
            // actual fixed cell. The full native prefixes below must
            // contain exactly these rectangles first--not guessed OCR.
            let row=format!("{}{}{}"," ".repeat(k),c," ".repeat(PREFIX-k-1));
            let lines=isolated_lines(&native_lines(0.,0),row);
            let v=native_overlay(&lines,w,h);
            native.insert(c,quads(&v[6..],F3_COLOR,w,h));
        }
        let lo=native.values().flatten().map(|r|r.x0).fold(f32::INFINITY,f32::min);
        let hi=native.values().flatten().map(|r|r.x1).fold(f32::NEG_INFINITY,f32::max);
        assert!(lo<hi);
        for b in base{
            let local=b.fg.iter().filter(|r|r.x1>lo&&r.x0<hi).copied().collect::<Vec<_>>();
            assert!(local.iter().all(|r|r.x0>=lo&&r.x1<=hi),"adjacent glyph entered a native numeric cell");
            assert_eq!(&local,&native[&(b.prefix.as_bytes()[k]as char)],"numeric cell depends on neighbors");
        }
        let a=(lo-0.5).ceil()as u32;let b=(hi-0.5).floor()as u32;
        assert!(a<=b&&b<w);
        cells[k-6]=(a,b);
        println!("CELL {k} {a} {b}");
    }
    assert!(cells.windows(2).all(|p|p[0].1<p[1].0));
    cells
}
fn numeric_guard(points:&[(u32,u32,Vec<u64>)],cells:[(u32,u32);3])->usize{
    let distinct=|a:usize,b:usize,k:usize|->usize{
        let (lo,hi)=cells[k-6];
        points.iter().filter(|(x,_,m)|*x>=lo&&*x<=hi&&
            ((m[a/64]>>(a%64))^(m[b/64]>>(b%64)))&1!=0).count()
    };
    let mut minimum=usize::MAX;
    for a in 0..VALID{
        // Any native negative starts sign at cell6; NaN/inf start N/i.
        for b in [NONNEG,NONNEG+18,NONNEG+19]{
            minimum=minimum.min(distinct(a,b,6));
        }
        // Any >=3 integer digits has a digit at BOTH cells7 and8,
        // unlike every admitted decimal: short has dot at7, long at8.
        // Native cell-local geometry above proves no dependence on neighbors.
        for d in 0..10{
            let (k,b)=if a<100{(7,100+10*d)}else{(8,d)};
            minimum=minimum.min(distinct(a,b,k));
        }
    }
    assert!(minimum>=2,"native numeric width/sign guard ambiguous");
    minimum
}
fn ui(w:u32,h:u32){
    assert!(SIZES.contains(&(w,h)),"unsupported native client size");
    let values=all_candidates();assert_eq!(values.len(),1021);
    let mut variants=Vec::new();let mut base=Vec::new();
    for (n,&x) in values.iter().enumerate(){
        let lines=native_lines(x,0);let b=witness(&lines,w,h);
        if n<NONNEG{
            let expect=format!("POS X {:.1} Y ",n as f32/10.);
            assert_eq!(b.prefix,&expect[..PREFIX]);
        }
        println!("ROW {} {} {}",n,if n<VALID{"V"}else{"N"},b.prefix.as_bytes().iter().map(|c|format!("{c:02x}")).collect::<Vec<_>>().join(""));
        // Every admitted X witnesses four different full native Y/Z/chunk
        // suffixes and overlay widths. Explicit negative cohort also has
        // its own full native row, not guessed synthetic glyphs. Every extra
        // negative and four edge/out-of-range tenths also vary suffix.
        if n<VALID||n>=NONNEG||[140,149,199,999].contains(&n){
            for i in 1..=4{
                let z=witness(&native_lines(x,i),w,h);
                assert_eq!(z.prefix,b.prefix);
                assert_eq!(z.fg,b.fg,"foreground depends on suffix");
                assert_eq!(z.shadow,b.shadow,"shadow depends on suffix");
                variants.push(z);
            }
        }
        base.push(b);
    }
    assert_eq!(variants.len(),660);
    println!("ROW {} N absent",base.len());
    let cells=numeric_cells(&base,w,h);
    let mut rows=base.iter().map(|v|v.fg.clone()).collect::<Vec<_>>();
    rows.push(Vec::new());
    let (x0,y0,x1,y1)=extent(&rows,w,h);
    // Strict global panel and suffix guard for every native row and every
    // varied admitted suffix. No pixel after the earliest prefix cut,
    // no text from another row, and no panel edge enters the samples.
    let mut panel=base[0].panel;
    let mut left=f32::INFINITY;
    for z in base.iter().chain(&variants){
        assert_eq!(z.panel.c,PANEL_COLOR);
        panel.x0=panel.x0.max(z.panel.x0);panel.y0=panel.y0.max(z.panel.y0);
        panel.x1=panel.x1.min(z.panel.x1);panel.y1=panel.y1.min(z.panel.y1);
        assert!(z.suffix_min_x>x1 as f32-0.5+MARGIN,"suffix intersects fixed prefix mask");
        assert!(z.above_bottom<y0 as f32+0.5-MARGIN&&z.below_top>y1 as f32-0.5+MARGIN,"adjacent native row overlaps prefix");
        left=left.min(z.fg.iter().chain(&z.shadow).map(|r|r.x0).fold(f32::INFINITY,f32::min));
    }
    assert!(panel.inside(x0 as f32+0.5,y0 as f32+0.5,MARGIN)&&panel.inside(x1 as f32-0.5,y1 as f32-0.5,MARGIN),"prefix clipped by native panel");
    let mut pads=BTreeSet::new();
    for x in 0..x0{
        for k in 0..5u32{
            let y=y0+(y1-y0-1)*k/4;
            if panel.inside(x as f32+0.5,y as f32+0.5,MARGIN)&&x as f32+0.5+MARGIN<left{
                pads.insert((x,y));
            }
        }
    }
    assert!(pads.len()>=4);
    for (x,y) in &pads{println!("PAD {x} {y}");}
    let grid=rows.iter().map(|r|glyph_grid(r,(x0,y0,x1,y1))).collect::<Vec<_>>();
    let words=rows.len().div_ceil(64);
    let mut points:Vec<(u32,u32,Vec<u64>)>=Vec::new();let mut common=0usize;
    let mut seen=vec![0usize;rows.len()];
    for y in y0..y1{for x in x0..x1{
        let i=(y-y0)as usize*(x1-x0)as usize+(x-x0)as usize;
        if grid.iter().any(|g|g[i]==1){continue;}
        let mut mask=vec![0u64;words];
        for (n,g) in grid.iter().enumerate(){
            if g[i]==2{mask[n/64]|=1u64<<(n%64);seen[n]+=1;}
        }
        if (0..VALID).all(|n|mask[n/64]>>(n%64)&1!=0){common+=1;}
        // Include native background-only strong pixels as well. An
        // unexpected foreground at a proven blank cannot be ignored.
        points.push((x,y,mask));
    }}
    assert!(common>=4&&seen[..VALID].iter().all(|&n|n>=4));
    let mut signatures=vec![vec![0u64;points.len().div_ceil(64)];rows.len()];
    for (i,(_,_,m)) in points.iter().enumerate(){
        for (n,s) in signatures.iter_mut().enumerate(){
            s[i/64]|=((m[n/64]>>(n%64))&1)<<(i%64);
        }
    }
    let mut min_pair=usize::MAX;
    for a in 0..VALID{for b in a+1..rows.len(){
        let count=signatures[a].iter().zip(&signatures[b]).map(|(a,b)|(a^b).count_ones()as usize).sum::<usize>();
        assert!(count>=2,"ambiguity in native X prefix {a} vs {b}");
        min_pair=min_pair.min(count);
    }}
    let numeric_min=numeric_guard(&points,cells);
    for (x,y,m) in &points{println!("MASK {x} {y} {}",mask_hex(m));}
    println!("MOVEMENT_X_GEOMETRY_OK width={w} height={h} valid={VALID} negatives={} suffix_variants={} points={} pads={} common={common} min_pair={min_pair} numeric_min_pair={numeric_min} words={words} rows=1022 prefix_chars=12 native_only=1 no_screen=1",rows.len()-VALID,variants.len(),points.len(),pads.len());
}
fn main(){
    assert!(jogo_voxel::texpack::global().is_none()&&jogo_voxel::texpack::hud_sprites().is_none(),"procedural witness only");
    let a=std::env::args().collect::<Vec<_>>();
    assert_eq!(a.len(),4);assert_eq!(a[1],"ui");
    ui(a[2].parse().unwrap(),a[3].parse().unwrap());
}
