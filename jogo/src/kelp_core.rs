//! Núcleo de alga Java 1.21.1, exclusivamente QA headless.
//! Nenhum BlockId entra no registro, mundo ou save nesta etapa.
//! Regras de corpo/cabeça vêm da auditoria local de GrowingPlantHeadBlock
//! e dos limites GROWTH_CHANCE/MAX_AGE do Yarn 1.21.1. Suporte e condições
//! específicas de bonemeal ainda não são inferidos.
use crate::{block::BlockId,item::{ItemId,ITEM_KELP,ITEM_DRIED_KELP}};

pub const FIRST_RESERVED:BlockId=BlockId(947);
pub const LAST_RESERVED:BlockId=BlockId(974);
pub const MAX_AGE:u8=25;
pub const GROWTH_CHANCE:f64=0.14;
pub const DRIED_EAT_TICKS:u32=16;
pub const DRIED_BLOCK_BURN_SECS:f32=200.;
pub const COMPOST_KELP_CHANCE:f64=0.30;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum State { Head(u8), Body }
impl State {
    pub fn id(self)->Option<BlockId>{
        match self {
            State::Head(age) if age<=MAX_AGE=>Some(BlockId(FIRST_RESERVED.0+u16::from(age))),
            State::Body=>Some(BlockId(FIRST_RESERVED.0+26)),
            _=>None,
        }
    }
    pub fn decode(id:BlockId)->Option<Self>{
        let n=id.0.checked_sub(FIRST_RESERVED.0)?;
        match n {0..=25=>Some(State::Head(n as u8)),26=>Some(State::Body),_=>None}
    }
}

/// Fonte e queda são confirmadas no artigo oficial de kelp. Não
/// aceita lateral, ar, lava ou desconhecido. Não consulta/escreve World.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum WaterTarget { Source, Falling, Horizontal, Dry, Unknown }
pub fn eligible_target(target:WaterTarget)->bool {
    matches!(target,WaterTarget::Source|WaterTarget::Falling)
}
/// Estado de cabeça aleatório: draw é o resultado de nextInt(25),
/// sem afirmar que o RNG do TechCraft tem a sequência de Java.
pub fn placement_age(draw:u8)->Option<State>{
    (draw<MAX_AGE).then_some(State::Head(draw))
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Growth {pub previous:State,pub next:State,pub source_water:bool}
/// Recorte verificável: quando o chamador tiver provado suporte e o
/// alvo de água (fonte/queda), o sorteio Java de cabeça elegível
/// converte a anterior em corpo e a nova em cabeça +1. O alvo lateral
/// fica bloqueado nesta etapa; não há writes, ticks ou geração comum.
pub fn random_growth(head:State,target:WaterTarget,draw:f64)->Option<Growth>{
    let State::Head(age)=head else {return None};
    if age>=MAX_AGE || !eligible_target(target) || !draw.is_finite()
        || !(0.0..GROWTH_CHANCE).contains(&draw) {return None}
    Some(Growth{previous:State::Body,next:State::Head(age+1),source_water:true})
}

/// Contagem de quebra em cadeia vertical confirmada no artigo oficial;
/// cada parte acima da quebrada é alga. Limite/proveniência de chunks
/// será requisito antes de aplicar a mutação no mundo.
pub fn drops_above(parts:&[State],broken:usize)->Option<usize>{
    if broken>=parts.len()||parts.iter().any(|s|s.id().is_none()){return None}
    Some(parts.len()-broken)
}

/// Forno/defumador/fogueira só entram com a receita local exata.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Machine {Furnace,Smoker,Campfire}
impl Machine{
    pub const fn ticks(self)->u16{match self{Self::Furnace=>200,Self::Smoker=>100,Self::Campfire=>600}}
}
pub fn valid_cooking(machine:Machine,input:ItemId,output:ItemId,count:u8,ticks:f64,xp:Option<f64>)->bool{
    input==ITEM_KELP && output==ITEM_DRIED_KELP && count==1
        && ticks==f64::from(machine.ticks())
        && match machine {Machine::Campfire=>xp.is_none_or(|v|v.is_finite()&&(0.0..=100.).contains(&v)),
            Machine::Furnace|Machine::Smoker=>xp.is_some_and(|v|v.is_finite()&&(0.0..=100.).contains(&v))}
}
