//! Independent native upper label-mask witness for the ordinary 7-world menu.
//! No App, input, screen, save, or generated asset. Original full-mask witness remains unchanged.
//! Source contract: shell::build_worlds_screen draws name first, then detail
//! at rect.y0+.050 with fit_px_h(...,.0095,...). hud::font_pixel_h=5*px/7,
//! push_glyph_rows row 0 is highest (top+2*fp); accents start 0 or 9;
//! push_text shadow is shifted DOWN one fp. Thus any detail text (all
//! timestamps, modes, sizes, lengths and Unicode) is bounded above by
//! text_rect at maximum .0095, independent of width or actual contents.
//! The CI pins/extracts these native source functions from current and c1.
use jogo_voxel::{hud::{self,HudVertex},shell::{self,WorldRowView}};
use std::collections::BTreeSet;
const NAMES:[&str;7]=["01 Fome","02 Pacifico","03 Nado","04 Toque suave","05 Prata tijolos","06 Prata musgo","07 Magma"];
const MARGIN:f32=0.32;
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

fn masks(tag:&str,rows:&[Vec<Rect>],w:u32,h:u32,cutoff:u32){
    assert_eq!(rows.len(),8);
    let e=extent(rows,w,h);let (x0,y0,x1,y1)=e;
    let grids=rows.iter().map(|r|glyph_grid(r,e)).collect::<Vec<_>>();
    let mut points=Vec::new();let mut unique=BTreeSet::new();let mut common=0usize;let mut seen=[0usize;8];
    for y in y0..y1{for x in x0..x1{
        if y>cutoff{continue;}
        let i=(y-y0)as usize*(x1-x0)as usize+(x-x0)as usize;
        if grids.iter().any(|g|g[i]==1){continue;}
        let bits=grids.iter().enumerate().fold(0u128,|m,(n,g)|m|if g[i]==2{1u128<<n}else{0});
        if bits==0{continue;}
        assert!(bits<=127);
        if bits==127{common+=1;}
        for n in 0..8{if bits>>n&1!=0{seen[n]+=1;}}
        points.push((x,y,bits));unique.insert(bits);
    }}
    assert!(common>=4&&seen[..7].iter().all(|n|*n>=4)&&seen[7]==0,"safe glyph calibration");
    let mut min=usize::MAX;
    for a in 0..7{for b in a+1..8{
        let distinct=points.iter().filter(|(_,_,m)|((*m>>a)^(*m>>b))&1!=0).count();
        assert!(distinct>=2,"safe native name pair {tag} {a} {b} {w}x{h}");
        min=min.min(distinct);
    }}
    for (x,y,bits) in &points{println!("SAFE_MASK {tag} {x} {y} {bits:032x}");}
    println!("SAFE_GLYPH tag={tag} valid=7 negatives=1 points={} masks={} common={common} min_pair={min}",points.len(),unique.len());
}

fn ui(w:u32,h:u32){
    assert!(matches!((w,h),(800,600)|(1024,768)|(1000,700)|(1016,731)|(1920,1080)|(1000,711)),
            "unsupported safe menu client size");
    let aspect=w as f32/h as f32;
    assert_eq!(shell::WORLD_ROWS_VISIBLE,6);
    let rects=shell::world_row_rects(aspect);assert_eq!(rects.len(),6);
    let buttons=shell::worlds_buttons(aspect,true);
    // Empty, actual-style details, accent/highest glyph, and width-fit
    // stress. The algebraic max above covers *any* other content; native
    // full vertex checks below also witness drawing order and later cards/
    // buttons across every canonical label, state and row.
    let long="sobrevivência ÀÉÇgij 9223372036854775807 - 9999/99/99 99:99 999999.99 GB ".repeat(8);
    let details=["","survival - seed 197 - 31/12/2026 03:59 - 128.2 KB","ÁÀÉÍÓÚÃÕÇgj",long.as_str()];
    println!("SEVEN_SAFE_NATIVE_START width={w} height={h}");
    for row in 0..6{
        let rect=rects[row];
        let detail_top=rect.y0+0.050;
        // fit_px_h returns max or (max*inner_width)/natural with
        // natural>inner_width. Two rounded positive normal f32 operations
        // cannot exceed the max by more than two max ULPs; use that
        // conservative envelope instead of assuming exact real arithmetic.
        let px_cap=f32::from_bits(0.0095_f32.to_bits()+2);
        let max_col_top=hud::text_rect("Á",0.,detail_top,px_cap,aspect).3;
        assert_eq!(max_col_top,detail_top+2.0*(5.0*px_cap/7.0));
        let top_px=(1.+(-max_col_top))*h as f32/2.;
        // The 1px guard is more conservative than the native glyph edge
        // margin (.32). Strict inequality includes no touching bound.
        let cutoff=(0..h).filter(|y|*y as f32+0.5+1.0<top_px).max().unwrap();
        assert!(cutoff<h-1&&(cutoff+1)as f32+0.5+1.0>=top_px);
        println!("SAFE_ROW row={row} cutoff={cutoff} detail_top_bits={:08x}",top_px.to_bits());
        for active in [false,true]{
            let tag=format!("ROW{row}-A{}",u8::from(active));
            let text_x=rect.x0+if active{0.065}else{0.035}/aspect;
            let inner_w=rect.x1-text_x-0.03/aspect;
            let mut candidates=Vec::new();
            for (i,name) in NAMES.iter().enumerate(){
                let px=hud::fit_px_h(name,inner_w,0.013,aspect);assert!(px.is_finite()&&px>0.);
                let mut text=Vec::new();
                hud::push_text(&mut text,name,text_x,rect.y1-0.014,px,aspect,MENU_COLOR);
                let q=quads(&text,MENU_COLOR,w,h);
                assert!(!q.is_empty());
                for detail in details {
                    let list=(0..6).map(|j|WorldRowView{name:if j==row{(*name).to_owned()}else{NAMES[(i+j+1)%7].to_owned()},
                        detail:detail.to_owned()}).collect::<Vec<_>>();
                    let selected=if active{row}else{(row+1)%6};
                    let dx=hud::fit_px_h(detail,inner_w,0.0095,aspect);
                    assert!(dx.is_finite()&&dx>=0.&&dx<=px_cap);
                    let mut dt=Vec::new();
                    if dx>0.&&!detail.is_empty(){
                        hud::push_text(&mut dt,detail,text_x,detail_top,dx,aspect,if active{[0.88,0.96,0.86,1.0]}else{[0.70,0.82,0.88,1.0]});
                    }
                    for (hover_row,button,hover_button) in [(None,0,None),(Some(row),buttons.len()-1,Some(buttons.len()-1)),
                                                            (Some((row+1)%6),0,Some(0))] {
                        let full=shell::build_worlds_screen(aspect,&list,Some(selected),hover_row,&buttons,button,hover_button,None);
                        let mut locations=full.windows(text.len()).enumerate().filter(|(_,v)|v.iter().zip(&text).all(|(a,b)|a.position==b.position&&a.color==b.color));
                        let at=locations.next().expect("native full name vertices").0;
                        assert!(locations.next().is_none(),"ambiguous name draw");
                        let after=&full[at+text.len()..];
                        assert!(after.len()>=dt.len());
                        assert!(after[..dt.len()].iter().zip(&dt).all(|(a,b)|a.position==b.position&&a.color==b.color),
                                "actual later native detail sequence");
                        // No later primitive can cross above its topmost
                        // vertex. All later details, cards and current
                        // button variants wholly below the sampled band.
                        assert!(after.iter().all(|v|(1.-v.position[1])*h as f32/2.>cutoff as f32+0.5+1.),
                                "later native vertex touches safe band {tag} {w}x{h} name={name}");
                    }
                }
                println!("SAFE_TEMPLATE {tag} {i} name={name}");
                candidates.push(q);
            }
            println!("SAFE_NEGATIVE {tag} 7 absent-label");
            candidates.push(Vec::new());
            masks(&tag,&candidates,w,h,cutoff);
        }
    }
    println!("SEVEN_SAFE_NATIVE_OK width={w} height={h} rows=6 active_states=2 names=7 detail_variants=4 hover_variants=3 later_vertices_clear=1 source_top_bound=1 guard_px=1 no_screen=1");
}
fn main(){
    assert!(jogo_voxel::texpack::global().is_none()&&jogo_voxel::texpack::hud_sprites().is_none(),"procedural only");
    let a=std::env::args().collect::<Vec<_>>();
    assert_eq!(a.len(),4);assert_eq!(a[1],"ui");
    ui(a[2].parse().unwrap(),a[3].parse().unwrap());
}
