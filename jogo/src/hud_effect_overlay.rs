//! Status effects: artwork baked from the local Java pack, not shipped.
//! The gameplay HUD uses two rows of compact icons; details stay in the inventory.
use super::*;
use crate::{alchemy::{ActiveEffect,EffectSet},texpack::{HudSprites,HudSpriteMesh}};

fn sorted(effects:&EffectSet)->([Option<&ActiveEffect>;22],usize) {
    let mut array=[None;22];
    let mut count=0;
    for e in effects.iter() {
        array[count]=Some(e);
        count+=1;
    }
    array[..count].sort_unstable_by(|a,b| {
        let (a,b)=(a.unwrap(),b.unwrap());
        b.remaining.total_cmp(&a.remaining).then_with(||a.kind.id().cmp(&b.kind.id()))
    });
    (array,count)
}

fn push_mesh_alpha(v:&mut Vec<HudVertex>,r:Rect,m:&HudSpriteMesh,alpha:f32) {
    let start=v.len();
    push_baked_hud_sprite(v,r,m);
    if alpha!=1. {
        for vertex in &mut v[start..] {vertex.color[3]*=alpha;}
    }
}

fn icon(v:&mut Vec<HudVertex>,r:Rect,e:&ActiveEffect,sprites:&HudSprites,alpha:f32) {
    if let Some(mesh)=&sprites.effect_icons[e.kind.id() as usize] {
        push_mesh_alpha(v,r,mesh,alpha);
    } else {
        let c=e.kind.color();
        push_pattern(v,effect_symbol(e.kind.name()),r,[c[0],c[1],c[2],alpha],[1.,1.,1.,alpha],1.);
    }
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct OverlayKey {
    aspect:u32, sprites:usize, order:[u8;22], dim:u32, len:usize
}

/// No allocation or rebuilding on stable frames; the caller appends
/// the same immutable vertex prefix to the combined HUD.
#[derive(Default)]
pub struct EffectOverlayCache {
    key:Option<OverlayKey>,
    vertices:Vec<HudVertex>,
}

impl EffectOverlayCache {
    pub fn build<'a>(&'a mut self,aspect:f32,effects:&EffectSet,blink_on:bool,sprites:&HudSprites)->&'a[HudVertex] {
        let (ordered,len)=sorted(effects);
        let mut key=OverlayKey{aspect:aspect.to_bits(),sprites:sprites as *const HudSprites as usize,order:[0;22],dim:0,len};
        for (i,e) in ordered[..len].iter().flatten().enumerate() {
            key.order[i]=e.kind.id();
            if e.remaining<=10. && !blink_on {key.dim|=1<<i;}
        }
        if self.key==Some(key) {return &self.vertices;}
        self.key=Some(key);self.vertices.clear();
        let aspect=aspect.max(0.1);
        let (_,_,_,slot_h,_)=hotbar_geometry(aspect);
        let py=slot_h/20.;
        let px=py/aspect;
        let max_per_row=((2./px-1.)/25.).floor().max(1.) as usize;
        let mut cols=[0usize;2];
        for (i,e) in ordered[..len].iter().flatten().enumerate() {
            let row=usize::from(e.kind.is_harmful());
            let col=cols[row];cols[row]+=1;
            // Prevent clipping for an unusually narrow window; the
            // detailed inventory remains accessible.
            if col>=max_per_row {continue;}
            let right=1.-(1.+25.*col as f32)*px;
            let top=1.-(1.+26.*row as f32)*py;
            let outer=(right-24.*px,top-24.*py,right,top);
            if let Some(bg)=&sprites.effect_hud_background {push_baked_hud_sprite(&mut self.vertices,outer,bg);}
            else {push_quad(&mut self.vertices,outer.0,outer.1,outer.2,outer.3,[0.18,0.18,0.18,0.92]);}
            icon(&mut self.vertices,(outer.0+3.*px,outer.1+3.*py,outer.2-3.*px,outer.3-3.*py),e,sprites,
                if key.dim&(1<<i)!=0 {0.35}else{1.});
        }
        &self.vertices
    }
}

fn label(e:&ActiveEffect)->String {
    let name=crate::vanilla_data::display_name(e.kind.translation_key()).unwrap_or(e.kind.name());
    let level=match e.amplifier {0=>"",1=>" II",2=>" III",3=>" IV",4=>" V",_=>""};
    if e.amplifier>4 {format!("{} {}",name,u16::from(e.amplifier)+1)}
    else {format!("{name}{level}")}
}

fn timer(e:&ActiveEffect)->String {
    let sec=e.remaining.max(0.).floor() as u32;
    format!("{}:{:02}",sec/60,sec%60)
}

fn text_fit(v:&mut Vec<HudVertex>,label:&str,x:f32,top:f32,px:f32,py:f32,max_width:f32, color:[f32;4],sprites:&HudSprites) {
    let font=&sprites.inventory_font;
    if let Some(width)=inventory_font_width(label,font) {
        let scale=(max_width/width.max(1.)).min(1.);
        push_inventory_font(v,label,(x,top),(px*scale,py),color,font);
    } else {
        let h=py;
        let a=py/px;
        let w=text_width(label,h,a);
        push_text(v,label,x,top,h*(max_width*px/w.max(px)).min(1.),a,color);
    }
}

/// The detailed cards belong outside the personal inventory panel.
/// At narrow widths the small icon card offers a hover tooltip; if
/// even 32 logical pixels are unavailable the panel remains unobstructed.
pub fn push_inventory_effects(v:&mut Vec<HudVertex>,panel:Rect,aspect:f32,effects:&EffectSet,mouse:(f32,f32),sprites:&HudSprites) {
    let (ordered,len)=sorted(effects);
    if len==0 {return;}
    let py=(panel.3-panel.1)/166.;
    let px=py/aspect.max(0.1);
    if !(px>0. && px.is_finite()) {return;}
    let left=panel.2+2.*px;
    let space=(1.-left)/px;
    if space<32. {return;}
    let wide=space>=120.;
    let width=if wide{120.}else{32.};
    let step=if len>5 {132./(len-1) as f32}else{33.};
    let mut hover=None;
    for (i,e) in ordered[..len].iter().flatten().enumerate() {
        let top=panel.3-i as f32*py*step;
        let r=(left,top-32.*py,left+width*px,top);
        let bg=if wide{&sprites.effect_inventory_large}else{&sprites.effect_inventory_small};
        if let Some(b)=bg{push_baked_hud_sprite(v,r,b);}
        else{push_quad(v,r.0,r.1,r.2,r.3,[0.16,0.16,0.18,0.95]);}
        let ir=(left+6.*px,top-25.*py,left+24.*px,top-7.*py);
        icon(v,ir,e,sprites,1.);
        if wide {
            text_fit(v,&label(e),left+28.*px,top-6.*py,px,py,88.,[1.,1.,1.,1.],sprites);
            text_fit(v,&timer(e),left+28.*px,top-16.*py,px,py,88.,[0.72,0.72,0.72,1.],sprites);
        } else if mouse.0>=r.0 && mouse.0<=r.2 && mouse.1>=r.1 && mouse.1<=r.3 {
            hover=Some(e);
        }
    }
    if let Some(e)=hover {
        let name=label(e);let time=timer(e);
        let width=inventory_font_width(&name,&sprites.inventory_font).unwrap_or(6.*name.chars().count() as f32).clamp(24.,116.);
        let x=(mouse.0- (width+8.)*px).max(-1.);
        let top=(mouse.1+24.*py).min(1.);
        push_quad(v,x,top-24.*py,x+(width+8.)*px,top,[0.06,0.015,0.10,0.96]);
        text_fit(v,&name,x+4.*px,top-3.*py,px,py,width,[1.,1.,1.,1.],sprites);
        text_fit(v,&time,x+4.*px,top-13.*py,px,py,width,[0.72,0.72,0.72,1.],sprites);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{alchemy::EffectKind,texpack::SpriteRect};

    fn mesh(width:u32,height:u32,color:[u8;4])->HudSpriteMesh {
        HudSpriteMesh{width,height,rects:vec![SpriteRect{xyxy:[0,0,width,height],color}]}
    }
    fn fixture()->HudSprites {
        let mut s=HudSprites::default();
        s.effect_hud_background=Some(mesh(24,24,[10,10,10,255]));
        s.effect_inventory_large=Some(mesh(120,32,[20,20,20,255]));
        s.effect_inventory_small=Some(mesh(32,32,[30,30,30,255]));
        s.effect_icons[EffectKind::Poison.id() as usize]=Some(mesh(18,18,[11,120,11,255]));
        s.effect_icons[EffectKind::Speed.id() as usize]=Some(mesh(18,18,[11,11,120,255]));
        s.effect_icons[EffectKind::Regeneration.id() as usize]=Some(mesh(18,18,[120,11,11,255]));
        s
    }

    #[test]
    fn two_rows_cache_and_local_alpha() {
        let mut effects=EffectSet::new();
        effects.apply(EffectKind::Poison,0,9.);
        effects.apply(EffectKind::Speed,0,90.);
        effects.apply(EffectKind::Regeneration,1,20.);
        let s=fixture();let mut cache=EffectOverlayCache::default();
        let first=cache.build(16./9.,&effects,true,&s).to_vec();
        assert_eq!(first.len(),36);
        assert_eq!(first[0].position[1],first[12].position[1]);
        assert!(first[24].position[1]<first[0].position[1]);
        for _ in 0..120 {assert_eq!(cache.build(16./9.,&effects,true,&s),first);}
        effects.tick(0.05);
        assert_eq!(cache.build(16./9.,&effects,true,&s),first);
        let dim=cache.build(16./9.,&effects,false,&s).to_vec();
        assert_eq!(&dim[..30],&first[..30]);assert_eq!(dim[30].color[3],0.35);
        assert_ne!(cache.build(4./3.,&effects,true,&s),first);
        effects.clear();assert!(cache.build(16./9.,&effects,true,&s).is_empty());
        println!("EFFECT_OVERLAY_CACHE_OK rows=2 icons=3 stable_frames=120 blink=1 cleared=1");
    }
    #[test]
    fn cards_fit_available_space_and_hover() {
        let s=fixture();let mut effects=EffectSet::new();
        effects.apply(EffectKind::Poison,0,9.);effects.apply(EffectKind::Speed,1,60.);
        for (width,height) in [(1920,1080),(1280,720),(650,480),(360,640),(320,240)] {
            let l=java_inventory_layout(width,height);let a=width as f32/height as f32;
            let mut v=Vec::new();
            push_inventory_effects(&mut v,l.panel,a,&effects,(-2.,-2.),&s);
            assert!(v.iter().all(|p|p.position[0]>=l.panel.2 && p.position[0]<=1.001 &&
                p.position[1]>=-1.001 && p.position[1]<=1.001));
        }
        let panel=(-0.4,-0.5,0.76,0.5);let mut no_hover=Vec::new();let mut hovered=Vec::new();
        push_inventory_effects(&mut no_hover,panel,1.,&effects,(-2.,-2.),&s);
        push_inventory_effects(&mut hovered,panel,1.,&effects,(0.8,0.45),&s);
        assert!(!no_hover.is_empty());assert!(hovered.len()>no_hover.len());
        println!("EFFECT_INVENTORY_LAYOUT_OK windows=5 narrow_hover=1 no_overlap=1");
    }
}

#[cfg(test)]
mod bench {
    use super::*;
    use crate::{alchemy::EffectKind,texpack::{Image,HudSpriteMesh}};
    #[test]
    fn repeated_geometry_cpu_benchmark() {
        use std::{hint::black_box,time::Instant};
        let mut sprites=HudSprites::default();
        for (n,slot) in sprites.effect_icons.iter_mut().enumerate() {
            let mut rgba=Vec::new();
            for y in 0..18 {for x in 0..18 {
                rgba.extend_from_slice(&[((x*13+y*7+n*3)%256) as u8,((y*17+n)%256) as u8,(n*7) as u8,255]);
            }}
            let image=Image{width:18,height:18,rgba};
            *slot=Some(HudSpriteMesh::bake(&image));
        }
        let mut effects=EffectSet::new();
        for kind in [EffectKind::Poison,EffectKind::Speed,EffectKind::Absorption,EffectKind::Regeneration,EffectKind::Hunger] {
            effects.apply(kind,0,60.);
        }
        let mut cold=Vec::new();
        let mut warm=Vec::new();
        let reference=EffectOverlayCache::default().build(16./9.,&effects,true,&sprites).to_vec();
        for _ in 0..5 {
            let t=Instant::now();
            for _ in 0..120 {
                let mut cache=EffectOverlayCache::default();
                let vertices=cache.build(16./9.,&effects,true,&sprites);
                assert_eq!(vertices,reference);
                black_box(vertices);
            }
            cold.push(t.elapsed().as_secs_f64()*1e6/120.);
            let mut cache=EffectOverlayCache::default();
            cache.build(16./9.,&effects,true,&sprites);
            let t=Instant::now();
            for _ in 0..120 {
                let vertices=cache.build(16./9.,&effects,true,&sprites);
                assert_eq!(vertices,reference);
                black_box(vertices);
            }
            warm.push(t.elapsed().as_secs_f64()*1e6/120.);
        }
        cold.sort_by(f64::total_cmp);warm.sort_by(f64::total_cmp);
        println!("EFFECT_OVERLAY_CPU_OK frames=600 runs=5 vertices={} cold_p50_us={:.3} warm_p50_us={:.3}",reference.len(),cold[2],warm[2]);
    }
}
