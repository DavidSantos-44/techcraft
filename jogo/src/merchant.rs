//! Sessão transitória: duas entradas reais, saída derivada (não é pilha
//! armazenada). A tabela de ofertas anterior é mantida nesta rodada.
//! Contrato de referência: MerchantScreenHandler, MerchantInventory,
//! TradeOffer (Yarn Java 1.21.1). Não copia código nem assets Mojang.

use crate::item::{Inventory,ItemId,ItemRegistry,ItemStack};
use crate::village::{VillagerData,TradeOffer,TradeReceipt,TradeError,trade_quote,record_trade,OFFERS_PER_PROFESSION};

#[derive(Clone,Debug,Default,PartialEq)]
pub struct MerchantSession {
    pub selected: Option<usize>,
    pub inputs: [Option<ItemStack>;2],
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct MerchantQuote {
    pub index: usize,
    pub offer: TradeOffer,
    pub cost: u8,
    /// A primeira entrada pode estar em qualquer dos dois slots.
    pub order: [usize;2],
}

pub(crate) fn plain(s:ItemStack,item:ItemId)->bool{
    s.item==item&&s.name.is_none()&&s.enchants.is_empty()&&s.durability.is_none()&&s.shulker_box.is_none()
}

fn matches_costs(inputs:&[Option<ItemStack>;2],offer:TradeOffer,cost:u8,order:[usize;2])->bool{
    inputs[order[0]].is_some_and(|s|plain(s,offer.cost_item)&&s.count>=cost)
        && match offer.second_cost{
            Some((item,count))=>inputs[order[1]].is_some_and(|s|plain(s,item)&&s.count>=count),
            None=>inputs[order[1]].is_none(),
        }
}

fn consume(slot:&mut Option<ItemStack>,count:u8){
    let s=slot.as_mut().expect("custo confirmado");
    s.count-=count;if s.count==0{*slot=None;}
}

impl MerchantSession {
    /// A lista escolhe e preenche; não efetua nenhuma troca. Se a
    /// devolução das entradas anteriores não cabe, não altera a sessão.
    pub fn select(&mut self, data:&VillagerData,index:usize,inventory:&mut Inventory,registry:&ItemRegistry)->bool{
        if index>=OFFERS_PER_PROFESSION{return false;}
        let mut inv=inventory.clone();
        for stack in self.inputs.into_iter().flatten(){
            if inv.add(stack,registry).is_some(){return false;}
        }
        let mut inputs=[None;2];
        if let Ok((offer,_))=trade_quote(data,index){
            for (i,cost) in [Some(offer.cost_item),offer.second_cost.map(|(item,_)|item)].into_iter().enumerate(){
                if let Some(item)=cost{
                    let count=inv.count_plain_item(item).min(registry.max_stack(item) as u32) as u8;
                    if count>0&&inv.remove_plain_item(item,count.into()){
                        inputs[i]=Some(ItemStack::new(registry,item,count));
                    }
                }
            }
        }
        *inventory=inv;
        self.inputs=inputs;self.selected=Some(index);true
    }

    /// A saída só existe para a oferta elegível cujos dois custos
    /// correspondem às entradas efetivas (sem consultar a mochila).
    pub fn quote(&self,data:&VillagerData)->Option<MerchantQuote>{
        if self.inputs.iter().all(Option::is_none){return None;}
        for index in self.selected.into_iter().chain((0..OFFERS_PER_PROFESSION).filter(|i|self.selected!=Some(*i))){
            let Ok((offer,cost))=trade_quote(data,index)else{continue;};
            for order in [[0,1],[1,0]]{
                if matches_costs(&self.inputs,offer,cost,order){
                    return Some(MerchantQuote{index,offer,cost,order});
                }
            }
        }
        None
    }

    pub fn output(&self,data:&VillagerData,registry:&ItemRegistry)->Option<ItemStack>{
        let q=self.quote(data)?;
        Some(ItemStack::new(registry,q.offer.result_item,q.offer.result_count))
    }

    fn commit(&mut self,data:&mut VillagerData,q:MerchantQuote)->TradeReceipt{
        consume(&mut self.inputs[q.order[0]],q.cost);
        if let Some((_,count))=q.offer.second_cost{consume(&mut self.inputs[q.order[1]],count);}
        record_trade(data,q.index,q.offer,q.cost)
    }

    /// Pega uma negociação completa no cursor (clique direito também
    /// pega todo o lote). Nenhuma entrada/XP/uso muda se não couber.
    pub fn take_cursor(&mut self,data:&mut VillagerData,cursor:&mut Option<ItemStack>,r:&ItemRegistry)->Result<TradeReceipt,TradeError>{
        let q=self.quote(data).ok_or(TradeError::MissingItems)?;
        let result=ItemStack::new(r,q.offer.result_item,q.offer.result_count);
        match cursor{
            None=>*cursor=Some(result),
            Some(existing) if existing.can_merge(&result,r)&&existing.count+result.count<=r.max_stack(result.item)=>existing.count+=result.count,
            _=>return Err(TradeError::NoRoom),
        }
        Ok(self.commit(data,q))
    }

    /// Uma negociação para a mochila. O App repete explicitamente até
    /// o próximo lote deixar de caber, sem auto-consumir outra oferta.
    pub fn take_inventory(&mut self,data:&mut VillagerData,inventory:&mut Inventory,r:&ItemRegistry)->Result<TradeReceipt,TradeError>{
        let q=self.quote(data).ok_or(TradeError::MissingItems)?;
        let result=ItemStack::new(r,q.offer.result_item,q.offer.result_count);
        let mut inv=inventory.clone();
        if inv.add(result,r).is_some(){return Err(TradeError::NoRoom);}
        *inventory=inv;
        Ok(self.commit(data,q))
    }

    pub fn take_drop(&mut self,data:&mut VillagerData,r:&ItemRegistry)->Option<(ItemStack,TradeReceipt)>{
        let q=self.quote(data)?;
        let result=ItemStack::new(r,q.offer.result_item,q.offer.result_count);
        Some((result,self.commit(data,q)))
    }

    pub fn take_inputs(&mut self)->[Option<ItemStack>;2]{
        self.selected=None;
        std::mem::take(&mut self.inputs)
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::{item::{ITEM_WHEAT,ITEM_BOOK,ITEM_EMERALD},math::IVec3,village::{Profession,trade_offers}};
    #[test]
    fn merchant_duas_entradas_aceita_ordem_invertida_e_exige_ambas(){
        let r=ItemRegistry::new();
        let mut offer=trade_offers(Profession::Farmer)[0];
        offer.second_cost=Some((ITEM_BOOK,1));
        let a=ItemStack::new(&r,ITEM_WHEAT,20);
        let b=ItemStack::new(&r,ITEM_BOOK,1);
        assert!(matches_costs(&[Some(a),Some(b)],offer,20,[0,1]));
        assert!(matches_costs(&[Some(b),Some(a)],offer,20,[1,0]));
        assert!(!matches_costs(&[Some(a),None],offer,20,[0,1]));
        let mut simulated=VillagerData::new(Some(Profession::Farmer),IVec3::new(0,0,0),
            IVec3::new(0,0,0),IVec3::new(0,0,0),IVec3::new(0,0,0));
        let mut two=MerchantSession{selected:Some(0),inputs:[Some(b),Some(a)]};
        let receipt=two.commit(&mut simulated,MerchantQuote{index:0,offer,cost:20,order:[1,0]});
        assert!(two.inputs.iter().all(Option::is_none));
        assert_eq!(receipt.result_item,ITEM_EMERALD);
        assert_eq!(simulated.uses[0],1);
        let mut v=VillagerData::new(Some(Profession::Farmer),IVec3::new(0,0,0),IVec3::new(0,0,0),IVec3::new(0,0,0),IVec3::new(0,0,0));
        let mut s=MerchantSession::default();let mut inv=Inventory::new();
        inv.slots[0]=Some(ItemStack::new(&r,ITEM_WHEAT,64));
        assert!(s.select(&v,0,&mut inv,&r));
        assert_eq!(s.output(&v,&r).unwrap().item,ITEM_EMERALD);
        assert_eq!(v.uses[0],0);
        let mut cursor=Some(b);let before=(s.clone(),v,cursor);
        assert_eq!(s.take_cursor(&mut v,&mut cursor,&r),Err(TradeError::NoRoom));
        assert_eq!((s.clone(),v,cursor),before);
        cursor=None;for _ in 0..3{s.take_cursor(&mut v,&mut cursor,&r).unwrap();}
        assert_eq!(cursor.unwrap().count,3);assert_eq!(s.inputs[0].unwrap().count,4);
        assert_eq!(v.uses[0],3);assert!(s.output(&v,&r).is_none());
        println!("MERCHANT_INPUTS_OK slots=2 reversed=1 selected_no_trade=1 paid=3 rejected_cursor=1");
    }
}
