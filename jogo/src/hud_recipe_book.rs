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
    pub narrow: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BookHit { Toggle, Recipe(usize), Previous, Next, Panel }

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
        book_left = left - 76.*dx;
        let offset = 75.*dx;
        let shift = |rect: &mut Rect| { rect.0+=offset; rect.2+=offset; };
        shift(&mut inventory.panel);
        shift(&mut inventory.output);
        inventory.inventory.iter_mut().for_each(shift);
        inventory.craft.iter_mut().for_each(shift);
        if let Some(equipment)=&mut inventory.equipment { equipment.iter_mut().for_each(shift); }
    } else if narrow {
        book_left = (left+right)*0.5 - 73.5*dx;
    }
    let rect = |x,y,w,h| (book_left+x*dx,top-(y+h)*dy,book_left+(x+w)*dx,top-y*dy);
    let (x,y)=(inventory.panel.0,inventory.panel.3);
    let toggle=(x+104.*dx,y-79.*dy,x+124.*dx,y-61.*dy);
    let layout=BookLayout {
        panel:rect(0.,0.,147.,166.),toggle,narrow,
        recipes:std::array::from_fn(|i|rect(11.+(i%BOOK_COLUMNS) as f32*25.,
            31.+(i/BOOK_COLUMNS) as f32*25.,25.,25.)),
        previous:rect(38.,137.,12.,17.),next:rect(93.,137.,12.,17.),
    };
    (inventory,layout)
}

pub fn recipe_book_hit(layout: &BookLayout, mouse: (f32,f32), open: bool) -> Option<BookHit> {
    let inside=|r:&Rect|mouse.0>=r.0 && mouse.0<r.2 && mouse.1>=r.1 && mouse.1<r.3;
    if (!open || !layout.narrow) && inside(&layout.toggle) { return Some(BookHit::Toggle); }
    if !open { return None; }
    if inside(&layout.previous) { return Some(BookHit::Previous); }
    if inside(&layout.next) { return Some(BookHit::Next); }
    if let Some(i)=layout.recipes.iter().position(inside) { return Some(BookHit::Recipe(i)); }
    if inside(&layout.panel) { return Some(BookHit::Panel); }
    None
}
