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
