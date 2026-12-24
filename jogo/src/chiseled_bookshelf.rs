//! Semantic six-slot QA shelf. Existing common/enchanted ItemStacks only.
//! No new IDs, world block, save schema, GUI or machine scheduler.
use crate::item::{ItemRegistry,ItemStack,ITEM_BOOK,ITEM_ENCHANTED_BOOK,persistable_stack};
pub const SLOTS:usize=6;
fn admitted(s:ItemStack,items:&ItemRegistry)->bool{
    matches!(s.item,ITEM_BOOK|ITEM_ENCHANTED_BOOK)&&persistable_stack(s,items)
}
#[derive(Debug,Clone,PartialEq,Eq,Default)]
pub struct Shelf{slots:[Option<ItemStack>;SLOTS],last:Option<u8>}
impl Shelf{
    /// Explicit positional state. Last-interacted identity survives even
    /// after removal of the last remaining book. No numeric initial signal
    /// claim: no known interaction is represented as None.
    pub fn checked(slots:[Option<ItemStack>;SLOTS],last:Option<u8>,items:&ItemRegistry)->Option<Self>{
        if last.is_some_and(|i|i as usize>=SLOTS)||slots.iter().flatten().any(|s|s.count!=1||!admitted(*s,items)){return None;}
        Some(Self{slots,last})
    }
    pub fn slots(&self)->&[Option<ItemStack>;SLOTS]{&self.slots}
    pub fn last_slot(&self)->Option<usize>{self.last.map(usize::from)}
    /// Verified Java rule after an interaction: slot number, one-based,
    /// top-left to bottom-right. Not total book count.
    pub fn comparator_after_interaction(&self)->Option<u8>{self.last.map(|i|i+1)}
    pub fn insert(&mut self,index:usize,source:&mut Option<ItemStack>,items:&ItemRegistry)->bool {
        let Some(slot)=self.slots.get_mut(index)else{return false;};
        let Some(stack)=*source else{return false;};
        if slot.is_some()||!admitted(stack,items){return false;}
        *slot=Some(ItemStack{count:1,..stack});
        *source=if stack.count==1{None}else{Some(ItemStack{count:stack.count-1,..stack})};
        self.last=Some(index as u8);true
    }
    /// Reserved empty destination; a fuller inventory/hopper transfer is
    /// not represented here. Never overwrite a preexisting stack.
    pub fn remove(&mut self,index:usize,destination:&mut Option<ItemStack>)->bool{
        if destination.is_some(){return false;}
        let Some(slot)=self.slots.get_mut(index)else{return false;};
        let Some(stack)=slot.take()else{return false;};
        *destination=Some(stack);self.last=Some(index as u8);true
    }
    /// Ordering only, as documented for automated input. No side/cooldown/
    /// redstone-lock claims and no invocation of a hopper scheduler.
    pub fn insert_first(&mut self,source:&mut Option<ItemStack>,items:&ItemRegistry)->bool{
        let Some(index)=self.slots.iter().position(Option::is_none)else{return false;};
        self.insert(index,source,items)
    }
    /// The caller already knows destination eligibility. Predicate does not
    /// mutate anything. Actual transfer into a reserved empty slot only.
    pub fn remove_first(&mut self,destination:&mut Option<ItemStack>,eligible:impl Fn(ItemStack)->bool)->bool{
        if destination.is_some(){return false;}
        let Some(index)=self.slots.iter().position(|s|s.is_some_and(&eligible))else{return false;};
        self.remove(index,destination)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{item::{ItemName,ITEM_STONE},enchant::{Enchantment,EnchantSet}};
    fn named_book(items:&ItemRegistry)->ItemStack {ItemStack{name:ItemName::new("livro QA"),..ItemStack::new(items,ITEM_BOOK,6)}}
    fn enchanted(items:&ItemRegistry)->ItemStack {
        let mut enchants=EnchantSet::default();enchants.set(Enchantment::Sharpness,3);
        ItemStack{enchants,name:ItemName::new("encanto QA"),..ItemStack::new(items,ITEM_ENCHANTED_BOOK,1)}
    }
    #[test]
    fn chiseled_bookshelf_java_interactions_and_comparator() {
        let items=ItemRegistry::new();let book=named_book(&items);let magic=enchanted(&items);let mut shelf=Shelf::default();
        assert_eq!(shelf.comparator_after_interaction(),None);
        let mut source=Some(book);
        for index in [5,2,0,4,1] {assert!(shelf.insert(index,&mut source,&items));assert_eq!(shelf.comparator_after_interaction(),Some(index as u8+1));}
        assert_eq!(source,Some(ItemStack{count:1,..book}));
        let mut special=Some(magic);assert!(shelf.insert(3,&mut special,&items));assert!(special.is_none());assert_eq!(shelf.comparator_after_interaction(),Some(4));
        let mut reconstructed=Shelf::checked(*shelf.slots(),shelf.last.map(|i|i),&items).unwrap();assert_eq!(reconstructed,shelf);
        let old=reconstructed.clone();assert!(!reconstructed.insert_first(&mut source,&items));assert_eq!(reconstructed,old);
        let mut destination=None;
        assert!(reconstructed.remove(3,&mut destination));assert_eq!(destination,Some(magic));assert_eq!(reconstructed.comparator_after_interaction(),Some(4));
        for index in [4,2,1,0,5]{destination=None;assert!(reconstructed.remove(index,&mut destination));assert_eq!(destination,Some(ItemStack{count:1,..book}));assert_eq!(reconstructed.comparator_after_interaction(),Some(index as u8+1));}
        assert!(reconstructed.slots().iter().all(Option::is_none));assert_eq!(reconstructed.comparator_after_interaction(),Some(6));
        let empty=Shelf::checked(*reconstructed.slots(),reconstructed.last,&items).unwrap();assert_eq!(empty,reconstructed);
        println!("CHISELED_SHELF_INTERACTIONS_OK slots=6 inserts=6 removes=6 comparator=1..6 final_empty_last=6 real_named_books=5 enchanted_exact=1 reconstructed=2 new_ids=0");
    }
    #[test]
    fn chiseled_bookshelf_java_order_and_refusal() {
        let items=ItemRegistry::new();let mut shelf=Shelf::default();let book=named_book(&items);let magic=enchanted(&items);
        let mut source=Some(book);let mut special=Some(magic);
        assert!(shelf.insert(4,&mut special,&items));assert!(shelf.insert_first(&mut source,&items));assert_eq!(shelf.last_slot(),Some(0));
        assert!(shelf.insert_first(&mut source,&items));assert_eq!(shelf.last_slot(),Some(1));
        let old=shelf.clone();let mut destination=Some(book);
        assert!(!shelf.remove_first(&mut destination,|_|true));assert_eq!(shelf,old);assert_eq!(destination,Some(book));
        let mut destination=None;assert!(!shelf.remove_first(&mut destination,|_|false));assert_eq!(shelf,old);
        assert!(shelf.remove_first(&mut destination,|stack|stack.item==ITEM_ENCHANTED_BOOK));assert_eq!(destination,Some(magic));assert_eq!(shelf.last_slot(),Some(4));
        destination=None;assert!(shelf.remove_first(&mut destination,|_|true));assert_eq!(destination,Some(ItemStack{count:1,..book}));assert_eq!(shelf.last_slot(),Some(0));
        let old=shelf.clone();let mut stone=Some(ItemStack::new(&items,ITEM_STONE,1));let before=stone;
        assert!(!shelf.insert_first(&mut stone,&items));assert_eq!(stone,before);assert_eq!(shelf,old);
        assert!(!shelf.insert(6,&mut source,&items));assert_eq!(shelf,old);assert!(!shelf.remove(7,&mut None));assert_eq!(shelf,old);
        assert!(Shelf::checked([Some(book);6],None,&items).is_none());assert!(Shelf::checked([None;6],Some(6),&items).is_none());assert!(Shelf::checked([before;6],Some(1),&items).is_none());
        println!("CHISELED_SHELF_ORDER_OK first_empty=2 first_eligible=2 full_destination_refused=1 no_match_refused=1 wrong_item_refused=1 invalid_index=2 invalid_restore=3 hopper_scheduler=0");
    }
}
