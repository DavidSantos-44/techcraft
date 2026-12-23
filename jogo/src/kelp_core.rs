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
/// é permitido pelo predicado Blocks.WATER da classe específica;
/// não há writes, ticks ou geração comum no planner.
pub fn random_growth(head:State,target:WaterTarget,draw:f64)->Option<Growth>{
    let State::Head(age)=head else {return None};
    if age>=MAX_AGE || !matches!(target,WaterTarget::Source|WaterTarget::Falling|WaterTarget::Horizontal) || !draw.is_finite()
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

/// Prova de água/apoio isolada: possui World novo e mapa separado de
/// alga, sem registrar BlockId, chamar save ou expor World mutável.
/// Não se conecta ao solver nem a mundos do jogo.
pub struct KelpWaterQa {
    world:crate::world::World,
    plants:std::collections::HashMap<crate::math::IVec3,State>,
}
use crate::{block::{self,FluidKind,WATER},math::IVec3};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum PlacementReject {Cold,Occupied,Water,Support,Magma,UnknownSupport,Age,Bounds}
impl KelpWaterQa {
    pub fn new(seed:u64)->Self{
        Self{world:crate::world::World::new(seed),plants:Default::default()}
    }
    /// Edita exclusivamente o World descartável criado acima.
    pub fn fixture_set(&mut self,p:IVec3,id:BlockId){
        // Uma edição externa substitui a parte virtual: não podemos
        // colher novamente um segmento que deixou de existir.
        if id!=WATER{self.plants.remove(&p);}
        self.world.set_block_quiet(p,id);
    }
    pub fn fixture_block(&self,p:IVec3)->Option<BlockId>{
        self.world.is_resident(p).then(||self.world.get_block(p))
    }
    pub fn plant(&self,p:IVec3)->Option<State>{self.plants.get(&p).copied()}
    pub fn water_target(&self,p:IVec3)->WaterTarget{
        let Some(id)=self.fixture_block(p) else{return WaterTarget::Unknown};
        match block::fluid_info(id){
            Some((FluidKind::Water,0,false))=>WaterTarget::Source,
            Some((FluidKind::Water,_,true))=>WaterTarget::Falling,
            Some((FluidKind::Water,_,false))=>WaterTarget::Horizontal,
            _=>WaterTarget::Dry,
        }
    }
    fn offset_y(p:IVec3,n:i32)->Option<IVec3>{
        let y=p.y.checked_add(n)?;
        (0..crate::chunk::WORLD_HEIGHT).contains(&y).then_some(IVec3::new(p.x,y,p.z))
    }
    /// Java: primeiro canAttachTo (exclui magma), então caule ou face
    /// superior sturdy. Mapear TODO para toda a tabela Java não é
    /// necessário nesta prova; aceitamos a testemunha sólida conhecida
    /// e vetamos qualquer ID não comprovado, sem inventar equivalência.
    fn validate_support(&self,p:IVec3)->Result<(),PlacementReject>{
        let below=Self::offset_y(p,-1).ok_or(PlacementReject::Bounds)?;
        let id=self.fixture_block(below).ok_or(PlacementReject::Cold)?;
        if id==block::MAGMA{return Err(PlacementReject::Magma);}
        if self.plant(below).is_some() && id==WATER{return Ok(());}
        match id{
            block::STONE|block::COBBLESTONE|block::DIRT|block::GRASS|block::SAND|block::GRAVEL|block::BEDROCK=>{
                let def=self.world.registry.get(id);
                if def.solid && block::is_full_cube(id){Ok(())}else{Err(PlacementReject::UnknownSupport)}
            }
            block::AIR|block::WATER|block::WATER_FALLING=>Err(PlacementReject::Support),
            _ if block::is_fluid(id)=>Err(PlacementReject::Support),
            _=>Err(PlacementReject::UnknownSupport),
        }
    }
    /// Colocação manual Java requer tag água e amount 8 (em nosso
    /// registro: fonte ou queda); água lateral pertence ao caminho
    /// de crescimento, não à colocação manual.
    pub fn place(&mut self,p:IVec3,draw:u8)->Result<State,PlacementReject>{
        let above=Self::offset_y(p,1).ok_or(PlacementReject::Bounds)?;
        if self.fixture_block(p).is_none()||self.fixture_block(above).is_none(){return Err(PlacementReject::Cold);}
        if self.plant(p).is_some(){return Err(PlacementReject::Occupied);}
        if !eligible_target(self.water_target(p)){return Err(PlacementReject::Water);}
        self.validate_support(p)?;
        let state=if self.plant(above).is_some(){State::Body}else{placement_age(draw).ok_or(PlacementReject::Age)?};
        self.world.set_block_quiet(p,WATER);self.plants.insert(p,state);
        let below=Self::offset_y(p,-1).ok_or(PlacementReject::Bounds)?;
        if self.plant(below).is_some(){self.plants.insert(below,State::Body);}
        Ok(state)
    }
    /// Crescimento Java consulta Blocks.WATER, não o filtro de colocação.
    /// Portanto fonte, queda e lateral são alvos possíveis. A célula
    /// virtual recebe planta e a célula real de QA passa a ser fonte.
    pub fn grow(&mut self,p:IVec3,draw:f64)->Option<Growth>{
        let above=Self::offset_y(p,1)?;
        if self.fixture_block(p)!=Some(WATER)||self.plant(above).is_some()||self.validate_support(p).is_err(){return None;}
        let head=self.plant(p)?;
        let t=self.water_target(above);
        if !matches!(t,WaterTarget::Source|WaterTarget::Falling|WaterTarget::Horizontal){return None;}
        // Alimenta o planner com o alvo comprovadamente água.
        let result=random_growth(head,t,draw)?;
        self.world.set_block_quiet(above,WATER);self.plants.insert(p,result.previous);self.plants.insert(above,result.next);
        Some(result)
    }
    /// Quebra de baixo para cima: só os segmentos contíguos já
    /// materializados no overlay; queda/lateral já foram convertidas a
    /// fonte e a água real permanece. Edição externa prevalece: não
    /// reescreve pedra/ar que a fixture colocou no lugar.
    pub fn break_chain(&mut self,p:IVec3,new_head_draw:u8)->Option<usize>{
        if !self.world.is_resident(p)||!self.plants.contains_key(&p){return None;}
        let mut cells=Vec::new();let mut at=p;
        loop {
            if !self.world.is_resident(at){return None;}
            if !self.plants.contains_key(&at){break;}
            cells.push(at);match Self::offset_y(at,1){Some(n)=>at=n,None=>break}
        }
        let lower=Self::offset_y(p,-1);
        let new_head=if lower.is_some_and(|q|self.plant(q)==Some(State::Body)&&self.fixture_block(q)==Some(WATER)){
            Some(placement_age(new_head_draw)?)
        }else{None};
        for q in &cells{self.plants.remove(q);}
        if let (Some(q),Some(state))=(lower,new_head){self.plants.insert(q,state);}
        Some(cells.len())
    }
    /// A atualização de suporte é explícita, sem scheduler global.
    pub fn on_support_changed(&mut self,p:IVec3,new_head_draw:u8)->Option<usize>{
        let plant=Self::offset_y(p,1)?;
        if !self.plants.contains_key(&plant){return None;}
        match self.validate_support(plant){
            Err(PlacementReject::Support|PlacementReject::Magma)=>self.break_chain(plant,new_head_draw),
            _=>None
        }
    }
}
