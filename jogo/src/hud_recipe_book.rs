//! Hitboxes do livro de receitas separadas do estado de fabricação.
//! Coordenadas em pixels lógicos da interface Java.
use super::{InventoryLayout, Rect};

pub const BOOK_ROWS: usize = 4;
pub const BOOK_COLUMNS: usize = 5;
pub const BOOK_PAGE_SIZE: usize = BOOK_ROWS * BOOK_COLUMNS;

#[derive(Debug, Clone, PartialEq)]
pub struct BookLayout {
    pub panel: Rect,
    pub toggle: Rect,
    pub recipes: [Rect; BOOK_PAGE_SIZE],
    pub previous: Rect,
    pub next: Rect,
    pub filter: Rect,
    pub search: Rect,
    pub tabs: [Rect;5],
    pub narrow: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BookHit { Toggle, Recipe(usize), Previous, Next, Filter, Search, Tab(usize), Panel }

/// Usa a mesma escala do inventário. Na janela estreita, o livro
/// fica centralizado e captura cliques em vez de acertar slots atrás.
pub fn recipe_book_layout(width: u32, inventory: &InventoryLayout, open: bool) -> (InventoryLayout, BookLayout) {
    let mut inventory = inventory.clone();
    let (left,bottom,right,top)=inventory.panel;
    let dx=(right-left)/176.;
    let dy=(top-bottom)/166.;
    let narrow = width<379 || dx*379.>2.;
    let mut book_left = left;
    if open && !narrow {
        // Centraliza o conjunto livro + inventário.
        book_left = left - 65.*dx;
        let offset = 86.*dx;
        let shift = |rect: &mut Rect| { rect.0+=offset; rect.2+=offset; };
        shift(&mut inventory.panel);
        shift(&mut inventory.output);
        inventory.inventory.iter_mut().for_each(shift);
        inventory.craft.iter_mut().for_each(shift);
        if let Some(equipment)=&mut inventory.equipment { equipment.iter_mut().for_each(shift); }
    } else if narrow {
        book_left = (left+right)*0.5 - 61.*dx;
    }
    let rect = |x,y,w,h| (book_left+x*dx,top-(y+h)*dy,book_left+(x+w)*dx,top-y*dy);
    let (x,y)=(inventory.panel.0,inventory.panel.3);
    let [bx,by]=if inventory.java_crafting { [5.,34.] } else { [104.,61.] };
    let toggle=(x+bx*dx,y-(by+18.)*dy,x+(bx+20.)*dx,y-by*dy);
    let layout=BookLayout {
        panel:rect(0.,0.,147.,166.),toggle,narrow,
        recipes:std::array::from_fn(|i|rect(11.+(i%BOOK_COLUMNS) as f32*25.,
            31.+(i/BOOK_COLUMNS) as f32*25.,25.,25.)),
        previous:rect(38.,137.,12.,17.),next:rect(93.,137.,12.,17.),filter:rect(114.,6.,24.,18.),search:rect(12.,6.,98.,18.),
        tabs:std::array::from_fn(|i|rect(-25.,7.+28.*i as f32,25.,26.)),
    };
    (inventory,layout)
}

pub fn recipe_book_hit(layout: &BookLayout, mouse: (f32,f32), open: bool) -> Option<BookHit> {
    recipe_book_hit_tabs(layout,mouse,open,false)
}

pub fn recipe_book_hit_tabs(layout: &BookLayout, mouse: (f32,f32), open: bool,tabs:bool) -> Option<BookHit> {
    let inside=|r:&Rect|mouse.0>=r.0 && mouse.0<r.2 && mouse.1>=r.1 && mouse.1<r.3;
    if (!open || !layout.narrow) && inside(&layout.toggle) { return Some(BookHit::Toggle); }
    if !open { return None; }
    if tabs {
        if let Some(i)=layout.tabs.iter().position(inside) { return Some(BookHit::Tab(i)); }
    }
    if inside(&layout.filter) { return Some(BookHit::Filter); }
    if inside(&layout.search) { return Some(BookHit::Search); }
    if inside(&layout.previous) { return Some(BookHit::Previous); }
    if inside(&layout.next) { return Some(BookHit::Next); }
    if let Some(i)=layout.recipes.iter().position(inside) { return Some(BookHit::Recipe(i)); }
    if inside(&layout.panel) { return Some(BookHit::Panel); }
    None
}

use super::{HudVertex, SlotView, push_baked_hud_sprite, push_java_inventory_item,
    push_quad, push_text_centered_fitted};
use crate::texpack::TexturePack;

pub fn push_book_toggle(v:&mut Vec<HudVertex>, layout:&BookLayout, aspect:f32, pack:&TexturePack) {
    if let Some(sprite)=&pack.hud().recipe_book_toggle {
        push_baked_hud_sprite(v,layout.toggle,sprite);
    } else {
        // Pacote opcional incompleto: preserve um botão legível.
        let (l,b,r,t)=layout.toggle;
        push_quad(v,l,b,r,t,[0.36,0.40,0.32,1.]);
        push_text_centered_fitted(v,"+",(l+r)*0.5,t-0.007,0.012,(r-l)*0.8,aspect,[1.;4]);
    }
}

pub fn push_book_panel(v:&mut Vec<HudVertex>, layout:&BookLayout, aspect:f32, pack:&TexturePack,
    entries:&[SlotView], page:usize, pages:usize, mouse:(f32,f32), cursor:Option<SlotView>,
    presentation: Option<(&[bool],bool)>, search:&str, focused:bool,
) {
    let (l,b,r,t)=layout.panel;
    let w=r-l;
    let h=t-b;
    if let Some(sprite)=&pack.hud().recipe_book_panel {
        push_baked_hud_sprite(v,layout.panel,sprite);
    } else {
        push_quad(v,l,b,r,t,[0.72,0.72,0.72,1.]);
    }
    let text=[0.15,0.15,0.15,1.];
    let only= presentation.is_none_or(|(_,flag)|flag);
    let (sl,sb,sr,st)=layout.search;
    push_quad(v,sl,sb,sr,st,if focused {[0.14,0.18,0.14,1.]} else {[0.23,0.25,0.23,1.]});
    let label=if search.is_empty() {"Buscar..."} else {search};
    super::push_text_fitted(v,label,sl+w*0.024,st-h*0.03,0.008,sr-sl-w*0.05,aspect,
        if search.is_empty() {[0.73,0.75,0.73,1.]} else {[0.98,0.98,0.98,1.]});
    let (fl,fb,fr,ft)=layout.filter;
    if let Some(sprite)=&pack.hud().recipe_book_filters[usize::from(only)] {
        push_baked_hud_sprite(v,layout.filter,sprite);
    } else {
        push_quad(v,fl,fb,fr,ft,if only {[0.56,0.70,0.48,1.]} else {[0.62,0.62,0.62,1.]});
        push_text_centered_fitted(v,if only {"SIM"} else {"TODAS"},
            (fl+fr)*0.5,ft-h*0.026,0.006,(fr-fl)*0.95,aspect,text);
    }
    let mut hovered=None;
    let hit=recipe_book_hit(layout,mouse,true);
    for (i,(&outer,&view)) in layout.recipes.iter().zip(entries).enumerate() {
        let margin_x=w*0.011;
        let margin_y=h*0.010;
        let (l,b,r,t)=(outer.0+margin_x,outer.1+margin_y,outer.2-margin_x,outer.3-margin_y);
        let hover=hit==Some(BookHit::Recipe(i));
        push_quad(v,l,b,r,t,[0.45,0.48,0.44,1.]);
        push_quad(v,l+margin_x,b+margin_y,r,t-margin_y,
            if hover { [0.68,0.77,0.63,1.] } else { [0.62,0.65,0.60,1.] });
        push_java_inventory_item(v,(l+margin_x*2.,b+margin_y*2.,r-margin_x*2.,t-margin_y*2.),view,aspect,pack);
        if presentation.and_then(|(list,_)|list.get(i)).is_some_and(|&ready|!ready) {
            push_quad(v,l,b,r,t,[0.10,0.08,0.07,0.40]);
        }
        if hover { hovered=view.name; }
    }
    if entries.is_empty() {
        let empty=if !search.is_empty() {"Nenhum resultado"} else if only {"Sem materiais"} else {"Nenhuma receita"};
        push_text_centered_fitted(v,empty,(l+r)*0.5,t-h*0.42,0.009,w*0.8,aspect,text);
    }
    if pages>1 {
        for (rect,label,active) in [(layout.previous,"<",page>0),(layout.next,">",page+1<pages)] {
            let (l,b,r,t)=rect;
            push_quad(v,l,b,r,t,[0.53,0.55,0.50,1.]);
            push_text_centered_fitted(v,label,(l+r)*0.5,t-0.004,0.009,(r-l)*0.8,aspect,
                if active { text } else { [0.35,0.35,0.35,1.] });
        }
        let label=format!("{}/{}",page+1,pages);
        push_text_centered_fitted(v,&label,(l+r)*0.5,t-h*0.87,0.008,w*0.30,aspect,text);
    }
    if let Some(name)=hovered {
        let name=crate::vanilla_data::own_display_name(name).unwrap_or(name);
        push_text_centered_fitted(v,name,(l+r)*0.5,t-h*0.96,0.006,w*0.90,aspect,text);
    }
    if let Some(view)=cursor.filter(|_| layout.narrow) {
        let (x,y)=mouse;
        let half=h*8./166.;
        push_java_inventory_item(v,(x-half/aspect,y-half,x+half/aspect,y+half),view,aspect,pack);
    }
}

pub const BOOK_CATEGORIES:[Option<crate::vanilla_data::RecipeBookCategory>;5]={
    use crate::vanilla_data::RecipeBookCategory::*;
    [None,Some(Building),Some(Equipment),Some(Redstone),Some(Misc)]
};

pub fn push_book_tabs(v:&mut Vec<HudVertex>,layout:&BookLayout,aspect:f32,pack:&TexturePack,
    icons:[SlotView;5],active:Option<crate::vanilla_data::RecipeBookCategory>)
{
    for (i,(&rect,icon)) in layout.tabs.iter().zip(icons).enumerate() {
        let (l,b,r,t)=rect;
        let selected=BOOK_CATEGORIES[i]==active;
        if let Some(sprite)=&pack.hud().recipe_book_tabs[usize::from(selected)] {
            push_baked_hud_sprite(v,rect,sprite);
        } else {
            let color=if selected {[0.67,0.76,0.56,1.]} else {[0.47,0.51,0.43,1.]};
            push_quad(v,l,b,r,t,color);
        }
        let dx=(r-l)*0.19;
        let dy=(t-b)*0.19;
        push_java_inventory_item(v,(l+dx,b+dy,r-dx,t-dy),icon,aspect,pack);
    }
}

pub const RECIPE_NOTICE_SECONDS:f32=3.5;

/// Mostra uma notificação só para uma descoberta nova no inventário.
pub fn push_recipe_notice(v:&mut Vec<HudVertex>,aspect:f32,elapsed:f32,pack:Option<&TexturePack>) {
    if !elapsed.is_finite() || !(0. ..RECIPE_NOTICE_SECONDS).contains(&elapsed) { return; }
    let width=(0.52/aspect.max(0.1)).min(0.9);
    let phase=(elapsed.min(RECIPE_NOTICE_SECONDS-elapsed)/0.24).clamp(0.,1.);
    let ease=phase*phase*(3.-2.*phase);
    let right=1.0+width*(1.-ease);
    let left=right-width;
    let (top,bottom)=(0.96,0.85);
    if let Some(sprite)=pack.and_then(|p|p.hud().recipe_toast.as_ref()) {
        push_baked_hud_sprite(v,(left,bottom,right,top),sprite);
    } else {
        push_quad(v,left,bottom,right,top,[0.16,0.16,0.16,0.98]);
    }
    let x=left+width*0.18;
    let limit=width*0.76;
    super::push_text_fitted(v,"Nova receita!",x,top-0.018,0.008,limit,aspect,[1.,0.89,0.43,1.]);
    super::push_text_fitted(v,"Veja o livro de receitas",x,top-0.059,0.006,limit,aspect,[0.98,0.98,0.98,1.]);
}

/// Toast de avanços, etapa QA. Yarn Java 1.21.1 define 5 posições,
/// altura 32, duração 5000 ms e transição 600 ms. Texto/arte traduzidos
/// em runtime; a curva de animação e layout visual ainda pedem tela.
const ADV_TOAST_SECONDS:f32=5.0;
const ADV_SLIDE_SECONDS:f32=0.6;
const ADV_SLOTS:usize=5;
const ADV_PENDING:usize=32;
pub(crate) struct AdvancementToast{
    label:String,
    title:String,
    icon:Option<crate::texpack::HudSpriteMesh>,
    challenge:bool,
}
impl AdvancementToast{
    pub(crate) fn from_local(a:&crate::advancement::Advancement,data:&crate::vanilla_data::VanillaData,
        items:&crate::item::ItemRegistry,pack:&TexturePack)->Option<Self>{
        use crate::advancement::Frame;
        if !a.toast||pack.hud().advancement_toast.is_none(){return None;}
        let label_key=match a.frame{Frame::Task=>"advancements.toast.task",Frame::Goal=>"advancements.toast.goal",Frame::Challenge=>"advancements.toast.challenge"};
        let label=data.display_name(label_key)?.to_string();
        let title=data.display_name(a.title_key.as_deref()?)?.to_string();
        let icon=a.icon.and_then(|id|items.get(id)).and_then(|d|pack.item_icon(d.name))
            .map(|image|crate::texpack::HudSpriteMesh::bake(&image.scaled_nearest(16,16)))
            .or_else(||a.icon_key.as_deref().and_then(|key|data.advancement_visual(key)).cloned());
        Some(Self{label,title,icon,challenge:a.frame==Frame::Challenge})
    }
}
struct VisibleToast{toast:AdvancementToast,started:std::time::Instant}
#[derive(Default)]
pub(crate) struct AdvancementToasts{
    slots:[Option<VisibleToast>;ADV_SLOTS],
    pending:std::collections::VecDeque<AdvancementToast>,
}
impl AdvancementToasts{
    pub(crate) fn clear(&mut self){*self=Self::default();}
    pub(crate) fn is_empty(&self)->bool{self.pending.is_empty()&&self.slots.iter().all(Option::is_none)}
    fn advance(&mut self,now:std::time::Instant){
        for slot in &mut self.slots{
            if slot.as_ref().is_some_and(|s|now.saturating_duration_since(s.started).as_secs_f32()>=ADV_TOAST_SECONDS+2.*ADV_SLIDE_SECONDS){*slot=None;}
            if slot.is_none(){*slot=self.pending.pop_front().map(|toast|VisibleToast{toast,started:now});}
        }
    }
    pub(crate) fn push(&mut self,toast:AdvancementToast,now:std::time::Instant){
        self.advance(now);
        if let Some(slot)=self.slots.iter_mut().find(|s|s.is_none()){*slot=Some(VisibleToast{toast,started:now});}
        else if self.pending.len()<ADV_PENDING{self.pending.push_back(toast);}
    }
    pub(crate) fn draw(&mut self,v:&mut Vec<HudVertex>,width:u32,height:u32,now:std::time::Instant,pack:Option<&TexturePack>){
        if self.is_empty(){return;}
        self.advance(now);
        let Some(background)=pack.and_then(|p|p.hud().advancement_toast.as_ref())else{return;};
        self.draw_with_background(v,width,height,now,background);
    }
    fn draw_with_background(&self,v:&mut Vec<HudVertex>,width:u32,height:u32,now:std::time::Instant,background:&crate::texpack::HudSpriteMesh){
        let width=width.max(1);let height=height.max(1);
        let scale=(width/320).min(height/240).max(1)as f32;
        let dx=2.*scale/width as f32;let dy=2.*scale/height as f32;let aspect=width as f32/height as f32;
        for(i,s)in self.slots.iter().enumerate(){
            let Some(s)=s else{continue;};
            let elapsed=now.saturating_duration_since(s.started).as_secs_f32();
            let phase=(elapsed.min(ADV_TOAST_SECONDS+2.*ADV_SLIDE_SECONDS-elapsed)/ADV_SLIDE_SECONDS).clamp(0.,1.);
            let slide=phase*phase*(3.-2.*phase);
            let right=1.+160.*dx*(1.-slide);let left=right-160.*dx;
            let top=1.-i as f32*32.*dy;let bottom=top-32.*dy;
            push_baked_hud_sprite(v,(left,bottom,right,top),background);
            if let Some(icon)=&s.toast.icon{push_baked_hud_sprite(v,(left+8.*dx,top-24.*dy,left+24.*dx,top-8.*dy),icon);}
            let color=if s.toast.challenge{[0.95,0.65,0.98,1.]}else{[1.,1.,0.,1.]};
            super::push_text_fitted(v,&s.toast.label,left+30.*dx,top-7.*dy,1.4*dy,124.*dx,aspect,color);
            super::push_text_fitted(v,&s.toast.title,left+30.*dx,top-18.*dy,1.4*dy,124.*dx,aspect,[1.,1.,1.,1.]);
        }
    }
}

#[cfg(test)]
#[test]
fn advancement_toast_queue_5_slots_5000ms_local_geometry(){
    use std::time::{Instant,Duration};
    use crate::texpack::{HudSpriteMesh,SpriteRect};
    let now=Instant::now();let mut toasts=AdvancementToasts::default();
    let sprite=HudSpriteMesh{width:160,height:32,rects:vec![SpriteRect{xyxy:[0,0,160,32],color:[32,42,53,255]}]};
    for i in 0..6{toasts.push(AdvancementToast{label:"Avanço de teste".into(),title:format!("Objetivo {i}"),icon:None,challenge:i==5},now);}
    assert_eq!(toasts.slots.iter().flatten().count(),5);assert_eq!(toasts.pending.len(),1);
    let mut v=Vec::new();toasts.draw_with_background(&mut v,1280,720,now+Duration::from_millis(700),&sprite);
    assert!(!v.is_empty());
    assert!(v.iter().all(|q|q.position[0].is_finite()&&q.position[1].is_finite()));
    toasts.advance(now+Duration::from_millis(6201));
    assert_eq!(toasts.slots.iter().flatten().count(),1);assert!(toasts.pending.is_empty());
    toasts.clear();assert!(toasts.is_empty());
    println!("ADVANCEMENT_TOAST_QA_OK slots=5 duration_ms=5000 transition_ms=600 queued=1 cleared=1");
}
