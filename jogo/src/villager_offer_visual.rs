//! Comércio visual: a oferta mostrada na mão é apenas uma descrição,
//! nunca ItemStack real, mochila, drop ou resultado de uma transação.
//! Java 1.21.1 HoldTradeOffersTask OFFER_SHOWING_INTERVAL=40.
//! A adaptação usa elegibilidade das ofertas e alcance de interação
//! já existentes; não se afirma agenda/alcance completos do Java.
use crate::{item::{ItemId,ItemStack},village::{self,Profession,VillagerData,OFFERS_PER_PROFESSION}};
use std::{collections::HashSet,sync::OnceLock};
pub const SHOW_TICKS:u8=40;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct ShownOffer{pub villager:u64,pub offer:usize,pub result:ItemId,pub count:u8}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct Choice{index:usize,result:ItemId,count:u8}
#[derive(Default,Clone,Debug)]
pub struct OfferVisual{
    focus:Option<(u64,ItemId)>,
    choices:[Option<Choice>;OFFERS_PER_PROFESSION],
    len:usize,
    cursor:usize,
    elapsed:u8,
}
/// Evita raycast quando o item na mão não é custo de nenhuma oferta
/// atual. Catálogo estático do projeto, montado uma vez por processo.
pub fn is_possible_cost(item:ItemId)->bool{
    static COSTS:OnceLock<HashSet<ItemId>>=OnceLock::new();
    COSTS.get_or_init(||Profession::ALL.into_iter().flat_map(village::trade_offers)
        .filter(|o|o.second_cost.is_none()).map(|o|o.cost_item).collect()).contains(&item)
}
impl OfferVisual{
    pub fn clear(&mut self){*self=Self::default();}
    pub fn shown(&self)->Option<ShownOffer>{
        let (villager,_)=self.focus?;let c=self.choices.get(self.cursor).copied().flatten()?;
        Some(ShownOffer{villager,offer:c.index,result:c.result,count:c.count})
    }
    /// Um passo 20Hz. Mostrar é informar a possibilidade pelo tipo
    /// de item, sem exigir a quantidade toda na mão; o custo e estoque
    /// são verificados de novo somente quando o jogador negocia.
    pub fn step(&mut self,target:Option<(u64,&VillagerData)>,held:Option<ItemStack>)->Option<ShownOffer>{
        let (Some((id,data)),Some(held))=(target,held)else{self.clear();return None;};
        if held.count==0||!crate::merchant::plain(held,held.item)||!is_possible_cost(held.item){self.clear();return None;}
        let mut choices=[None;OFFERS_PER_PROFESSION];let mut len=0;
        for i in 0..OFFERS_PER_PROFESSION{
            let Ok((offer,_cost))=village::trade_quote(data,i)else{continue;};
            // Escopo verificável: uma entrada. Oferta com segunda
            // entrada futura não será anunciada como troca simples.
            if offer.cost_item!=held.item||offer.second_cost.is_some(){continue;}
            choices[len]=Some(Choice{index:i,result:offer.result_item,count:offer.result_count});len+=1;
        }
        if len==0{self.clear();return None;}
        if self.focus!=Some((id,held.item))||self.choices!=choices{
            self.focus=Some((id,held.item));self.choices=choices;self.len=len;self.cursor=0;self.elapsed=0;
        }else{
            self.elapsed+=1;
            if self.elapsed>=SHOW_TICKS{self.elapsed=0;self.cursor=(self.cursor+1)%self.len;}
        }
        self.shown()
    }
}
