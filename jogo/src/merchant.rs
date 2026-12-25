//! Sessão transitória: duas entradas reais, saída derivada (não é pilha
//! armazenada). A tabela de ofertas anterior é mantida nesta rodada.
//! Contrato de referência: MerchantScreenHandler, MerchantInventory,
//! TradeOffer (Yarn Java 1.21.1). Não copia código nem assets Mojang.

use crate::item::{Inventory,ItemId,ItemRegistry,ItemStack};
use crate::village::{VillagerData,TradeOffer,TradeReceipt,TradeError,trade_quote,trade_offers,record_trade,OFFERS_PER_PROFESSION};

pub const VISIBLE_OFFERS:usize=7;
#[cfg(feature="qa-trader-native-menu")]
mod trader;

#[derive(Clone,Debug,Default,PartialEq)]
pub struct MerchantSession {
    /// Heroi da vila ativo: desconto no custo (cerco.rs).
    pub heroi: bool,
    pub selected: Option<usize>,
    pub inputs: [Option<ItemStack>;2],
    pub scroll_offset:usize,
    pub scrolling:bool,
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct MerchantQuote {
    pub index: usize,
    pub offer: TradeOffer,
    pub cost: u8,
    /// A primeira entrada pode estar em qualquer dos dois slots.
    pub order: [usize;2],
}

fn plain(s:ItemStack,item:ItemId)->bool{
    #[cfg(feature="qa-item-components-live")]
    if !s.components.is_empty(){return false;}
    s.item==item&&s.name.is_none()&&s.enchants.is_empty()&&s.durability.is_none()&&s.shulker_box.is_none()&&s.fish_bucket_health.is_none()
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
    pub fn available(data:&VillagerData)->usize{
        data.profession.map_or(0,|p|trade_offers(p).iter().filter(|offer|offer.level<=data.level).count())
    }
    pub fn limit(data:&VillagerData)->usize{Self::available(data).saturating_sub(VISIBLE_OFFERS)}
    pub fn offset(&self,data:&VillagerData)->usize{self.scroll_offset.min(Self::limit(data))}
    pub fn scroll_by(&mut self,data:&VillagerData,lines:i32){
        self.scroll_offset=(self.offset(data) as i32).saturating_add(lines).clamp(0,Self::limit(data) as i32) as usize;
    }
    pub fn scroll_fraction(&mut self,data:&VillagerData,fraction:f32){
        if fraction.is_finite(){self.scroll_offset=(fraction.clamp(0.,1.)*Self::limit(data) as f32).round() as usize;}
    }
    pub fn offer_at(&self,data:&VillagerData,row:usize)->Option<usize>{
        if row>=VISIBLE_OFFERS{return None;}
        let p=data.profession?;
        trade_offers(p).iter().enumerate().filter(|(_,offer)|offer.level<=data.level)
            .nth(self.offset(data)+row).map(|(index,_)|index)
    }
    pub fn selected_row(&self,data:&VillagerData)->Option<usize>{
        let selection=self.selected?;
        let p=data.profession?;
        trade_offers(p).iter().enumerate().filter(|(_,offer)|offer.level<=data.level)
            .skip(self.offset(data)).take(VISIBLE_OFFERS).position(|(index,_)|index==selection)
    }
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
            let cost=crate::cerco::preco(cost,self.heroi);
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
        self.selected=None;self.scroll_offset=0;self.scrolling=false;
        std::mem::take(&mut self.inputs)
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::{item::{ITEM_WHEAT,ITEM_BOOK,ITEM_EMERALD},math::IVec3,village::{Profession,trade_offers}};
    #[test]
    fn merchant_scroll_rows_real_offer_indices(){
        use crate::hud::{trade_layout,trade_hit_test,trade_scroll_fraction,TradeHit};
        let mut data=VillagerData::new(Some(Profession::Farmer),IVec3::new(0,0,0),IVec3::new(0,0,0),IVec3::new(0,0,0),IVec3::new(0,0,0));
        let mut session=MerchantSession::default();
        assert_eq!(MerchantSession::available(&data),2);
        assert_eq!(session.offer_at(&data,0),Some(0));assert_eq!(session.offer_at(&data,2),None);
        session.scroll_by(&data,i32::MAX);assert_eq!(session.scroll_offset,0);
        data.level=5;
        assert_eq!(MerchantSession::available(&data),10);
        session.scroll_fraction(&data,1.);
        assert_eq!(session.scroll_offset,3);assert_eq!(session.offer_at(&data,6),Some(9));
        assert_eq!(session.offer_at(&data,7),None);
        session.selected=Some(0);assert_eq!(session.selected_row(&data),None);
        session.scroll_by(&data,i32::MIN);assert_eq!(session.scroll_offset,0);
        assert_eq!(session.selected_row(&data),Some(0));
        for aspect in [16./9.,4./3.,650./900.,320./240.]{
            let l=trade_layout(aspect);let t=l.scroll_track;
            let x=(t.0+t.2)*0.5;
            assert_eq!(trade_hit_test(&l,(x,(t.1+t.3)*0.5)),Some(TradeHit::Scrollbar));
            assert_eq!(trade_scroll_fraction(&l,t.3),0.);assert_eq!(trade_scroll_fraction(&l,t.1),1.);
            for (i,r) in l.rows.iter().enumerate(){
                assert_eq!(trade_hit_test(&l,((r.0+r.2)*0.5,(r.1+r.3)*0.5)),Some(TradeHit::Offer(i)));
                assert!(((r.2-r.0)/(r.3-r.1)*aspect-88./20.).abs()<0.001);
            }
        }
        println!("MERCHANT_SCROLL_ROWS_OK visible=7 novice=2 master=10 clamp=2 aspects=4");
    }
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
        let mut two=MerchantSession{selected:Some(0),inputs:[Some(b),Some(a)],..Default::default()};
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
