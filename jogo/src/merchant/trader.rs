//! Explicit QA trader adapter over the existing merchant input/cursor
//! session. Four pre-existing offers are not the Java1.21.1 catalogue.
//! No new item, mob ID, persistent fields or UI geometry.
use super::*;
use crate::aldeia_zumbi::Comerciante;

fn clean(s:ItemStack,item:ItemId,r:&ItemRegistry)->bool{
    (ItemStack{count:1,..s})==ItemStack::new(r,item,1)
}
fn available_clean(inv:&Inventory,item:ItemId,r:&ItemRegistry)->u32{
    inv.slots.iter().flatten().filter(|&&s|clean(s,item,r)).map(|s|u32::from(s.count)).sum()
}
fn take_clean(inv:&mut Inventory,item:ItemId,count:u8,r:&ItemRegistry)->bool{
    if available_clean(inv,item,r)<u32::from(count){return false;}
    let mut left=count;
    for slot in &mut inv.slots{
        if left==0{break;}
        if slot.is_some_and(|s|clean(s,item,r)){
            let s=slot.as_mut().unwrap();let n=s.count.min(left);
            s.count-=n;left-=n;if s.count==0{*slot=None;}
        }
    }
    left==0
}
impl MerchantSession {
    /// The row selects and moves an actual stack into the normal escrow
    /// slots. Previous inputs are returned before selecting another row.
    /// Sold out rows expose no output or cost. Selecting never pays.
    pub(crate) fn trader_select(&mut self,v:&Comerciante,index:usize,inventory:&mut Inventory,r:&ItemRegistry)->bool{
        let offers=v.ofertas();
        let Some(offer)=offers.get(index).copied()else{return false;};
        if v.invisivel{return false;}
        let mut inv=inventory.clone();
        for s in self.inputs.into_iter().flatten(){
            if inv.add(s,r).is_some(){return false;}
        }
        let mut inputs=[None;2];
        if v.usos[index]<offer.max_uses{
            let n=available_clean(&inv,offer.cost_item,r).min(u32::from(r.max_stack(offer.cost_item))) as u8;
            if n>0&&take_clean(&mut inv,offer.cost_item,n,r){inputs[0]=Some(ItemStack::new(r,offer.cost_item,n));}
        }
        *inventory=inv;self.inputs=inputs;self.selected=Some(index);self.scroll_offset=0;self.scrolling=false;true
    }

    /// Same two normal input slots, same full output. Restrict to the
    /// selected row: every legacy offer shares emeralds, so silently
    /// switching to another row could buy an unintended item.
    pub(crate) fn trader_quote(&self,v:&Comerciante,r:&ItemRegistry)->Option<MerchantQuote>{
        if v.invisivel{return None;}
        let index=self.selected?;
        let offer=v.ofertas().get(index).copied()?;
        if v.usos[index]>=offer.max_uses||offer.second_cost.is_some(){return None;}
        let cost=offer.cost_count;
        for order in [[0,1],[1,0]]{
            if matches_costs(&self.inputs,offer,cost,order)
                &&self.inputs[order[0]].is_some_and(|s|clean(s,offer.cost_item,r)){
                return Some(MerchantQuote{index,offer,cost,order});
            }
        }
        None
    }
    pub(crate) fn trader_output(&self,v:&Comerciante,r:&ItemRegistry)->Option<ItemStack>{
        let q=self.trader_quote(v,r)?;
        Some(ItemStack::new(r,q.offer.result_item,q.offer.result_count))
    }
    pub(crate) fn trader_affordable(&self,inv:&Inventory,offer:TradeOffer,r:&ItemRegistry)->bool{
        available_clean(inv,offer.cost_item,r)+self.inputs.iter().flatten()
            .filter(|&&s|clean(s,offer.cost_item,r)).map(|s|u32::from(s.count)).sum::<u32>()
            >=u32::from(offer.cost_count)
    }
    fn trader_commit(&mut self,v:&mut Comerciante,q:MerchantQuote){
        consume(&mut self.inputs[q.order[0]],q.cost);v.usos[q.index]+=1;
    }
    pub(crate) fn trader_take_cursor(&mut self,v:&mut Comerciante,cursor:&mut Option<ItemStack>,r:&ItemRegistry)->Result<(),TradeError>{
        let q=self.trader_quote(v,r).ok_or(TradeError::MissingItems)?;
        let result=ItemStack::new(r,q.offer.result_item,q.offer.result_count);
        match cursor{
            None=>*cursor=Some(result),
            Some(s) if s.can_merge(&result,r)&&u16::from(s.count)+u16::from(result.count)<=u16::from(r.max_stack(result.item)) => s.count+=result.count,
            _=>return Err(TradeError::NoRoom),
        }
        self.trader_commit(v,q);Ok(())
    }
    pub(crate) fn trader_take_inventory(&mut self,v:&mut Comerciante,inv:&mut Inventory,r:&ItemRegistry)->Result<(),TradeError>{
        let q=self.trader_quote(v,r).ok_or(TradeError::MissingItems)?;
        let result=ItemStack::new(r,q.offer.result_item,q.offer.result_count);
        let mut next=inv.clone();if next.add(result,r).is_some(){return Err(TradeError::NoRoom);}
        *inv=next;self.trader_commit(v,q);Ok(())
    }
    pub(crate) fn trader_take_drop(&mut self,v:&mut Comerciante,r:&ItemRegistry)->Option<ItemStack>{
        let q=self.trader_quote(v,r)?;
        let result=ItemStack::new(r,q.offer.result_item,q.offer.result_count);
        self.trader_commit(v,q);Some(result)
    }
}
