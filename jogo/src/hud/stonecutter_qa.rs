//! Java1.21.1 Yarn constant values: list 4x3, entry16x18,
//! offset52/14, scroll area54, thumb15x12.
//! Input/output candidate rects are QA-only; no world block is enabled.
use super::*;
pub const COLUMNS:usize=4;pub const ROWS:usize=3;pub const VISIBLE:usize=COLUMNS*ROWS;
#[derive(Clone)]
pub(crate) struct Layout{
    pub panel:Rect,pub input:Rect,pub output:Rect,pub inventory:[Rect;36],
    pub recipes:[Rect;VISIBLE],pub track:Rect,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Hit{Input,Output,Inventory(usize),Recipe(usize),Scroll}
pub fn layout(w:u32,h:u32)->Layout{
    let inv=java_inventory_layout(w,h);let p=inv.panel;
    Layout{panel:p,inventory:inv.inventory,input:java_panel_rect(p,20.,33.,16.,16.),output:java_panel_rect(p,143.,33.,16.,16.),
        recipes:std::array::from_fn(|i|java_panel_rect(p,52.+(i%COLUMNS)as f32*16.,14.+(i/COLUMNS)as f32*18.,16.,18.)),
        track:java_panel_rect(p,119.,14.,12.,54.)}
}
impl Layout{
    pub fn hit(&self,point:(f32,f32))->Option<Hit>{
        if inside_rect(&self.input,point){return Some(Hit::Input);}
        if inside_rect(&self.output,point){return Some(Hit::Output);}
        if inside_rect(&self.track,point){return Some(Hit::Scroll);}
        if let Some(i)=self.recipes.iter().position(|r|inside_rect(r,point)){return Some(Hit::Recipe(i));}
        self.inventory.iter().position(|r|inside_rect(r,point)).map(Hit::Inventory)
    }
    pub fn scroll_fraction(&self,y:f32)->f32{
        let h=self.track.3-self.track.1;((self.track.3-y-h*15./108.)/(h*(54.-15.)/54.)).clamp(0.,1.)
    }
}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct Scroll{row:usize,pub drag:bool}
impl Scroll{
    pub fn max(total:usize)->usize{total.div_ceil(COLUMNS).saturating_sub(ROWS)}
    pub fn index(self,total:usize)->usize{self.row.min(Self::max(total))*COLUMNS}
    pub fn lines(&mut self,lines:i32,total:usize){self.row=self.row.saturating_add_signed(lines as isize).min(Self::max(total));}
    pub fn fraction(&mut self,f:f32,total:usize){self.row=(f.clamp(0.,1.)*Self::max(total)as f32).round()as usize;}
    pub fn thumb(self,total:usize,layout:&Layout)->Rect{
        let t=layout.track;let height=(t.3-t.1)*15./54.;let max=Self::max(total);
        let y=t.3-(t.3-t.1-height)*(if max==0{0.}else{self.row.min(max)as f32/max as f32});
        (t.0,y-height,t.2,y)
    }
}
#[allow(clippy::too_many_arguments)]
pub(crate) fn vertices(aspect:f32,l:&Layout,player:&[SlotView;36],input:SlotView,output:SlotView,
    recipes:&[(SlotView,bool)],total:usize,scroll:Scroll,cursor:Option<SlotView>,mouse:(f32,f32),pack:Option<&crate::texpack::TexturePack>)->Vec<HudVertex>{
    let mut v=Vec::new();push_screen_veil(&mut v);
    let panel=pack.and_then(|p|p.hud().stonecutter_panel.as_ref());
    if let Some(panel)=panel{push_baked_hud_sprite(&mut v,l.panel,panel);}
    else{push_quad(&mut v,l.panel.0,l.panel.1,l.panel.2,l.panel.3,[0.76,0.76,0.76,1.]);}
    if let Some(p)=pack{
        push_java_inventory_label(&mut v,l.panel,aspect,&p.hud().inventory_font,"Cortador de pedra",[8.,6.]);
        push_java_inventory_label(&mut v,l.panel,aspect,&p.hud().inventory_font,"Inventário",[8.,73.]);
    }
    let slots=player.iter().copied().zip(l.inventory).chain([(input,l.input),(output,l.output)]);
    for (view,rect) in slots{
        if let Some(p)=pack{push_java_inventory_item(&mut v,rect,view,aspect,p);}
        else{push_slot(&mut v,rect,view,aspect,false);}
        if contains_slot(rect,mouse){push_quad(&mut v,rect.0,rect.1,rect.2,rect.3,[1.,1.,1.,0.4]);}
    }
    for ((view,selected),rect) in recipes.iter().copied().zip(l.recipes){
        let c=if selected{[0.96,0.82,0.39,1.]}else{[0.54,0.54,0.54,1.]};
        push_quad(&mut v,rect.0,rect.1,rect.2,rect.3,c);
        if let Some(p)=pack{push_java_inventory_item(&mut v,rect,view,aspect,p);}else{push_slot(&mut v,rect,view,aspect,selected);}
    }
    let thumb=scroll.thumb(total,l);push_quad(&mut v,thumb.0,thumb.1,thumb.2,thumb.3,[0.4,0.4,0.4,1.]);
    if let Some(view)=cursor{
        let hw=(l.input.2-l.input.0)*0.5;let hh=(l.input.3-l.input.1)*0.5;
        let rect=(mouse.0-hw,mouse.1-hh,mouse.0+hw,mouse.1+hh);
        if let Some(p)=pack{push_java_inventory_item(&mut v,rect,view,aspect,p);}else{push_slot(&mut v,rect,view,aspect,false);}
    }
    v
}
#[test]
fn stonecutter_ui_layout_and_scroll_bounds(){
    let l=layout(1280,720);let center=|r:Rect|((r.0+r.2)/2.,(r.1+r.3)/2.);
    for i in 0..VISIBLE{assert_eq!(l.hit(center(l.recipes[i])),Some(Hit::Recipe(i)));}
    assert_eq!(l.hit(center(l.input)),Some(Hit::Input));assert_eq!(l.hit(center(l.output)),Some(Hit::Output));
    assert_eq!(l.hit(center(l.track)),Some(Hit::Scroll));
    let mut s=Scroll::default();s.lines(99,17);assert_eq!(s.index(17),8);s.lines(-1,17);assert_eq!(s.index(17),4);
    s.fraction(1.,17);assert_eq!(s.index(17),8);s.fraction(0.,17);assert_eq!(s.index(17),0);s.lines(99,3);assert_eq!(s.index(3),0);
    for n in [0,1,3,12,13,17,100]{let t=s.thumb(n,&l);assert!(t.1>=l.track.1-1e-6&&t.3<=l.track.3+1e-6);}
    println!("STONECUTTER_LAYOUT_OK columns=4 rows=3 buttons=12 scroll_clamp=1 synthetic_17=1 input_output_qa=1");
}
