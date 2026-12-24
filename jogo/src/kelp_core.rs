//! Núcleo de alga Java 1.21.1, exclusivamente QA headless.
//! Nenhum BlockId entra no registro, mundo ou DVXL nesta etapa.
//! Checkpoint KLP1 é exclusivamente da bancada headless e não é V112.
//! Regras de corpo/cabeça vêm da auditoria local de GrowingPlantHeadBlock
//! e dos limites GROWTH_CHANCE/MAX_AGE do Yarn 1.21.1. Suporte e condições
//! específicas de bonemeal ainda não são inferidos.
use crate::{block::BlockId,item::{ItemId,ITEM_KELP,ITEM_DRIED_KELP}};

pub const MAX_AGE:u8=25;
pub const GROWTH_CHANCE:f64=0.14;
pub const DRIED_EAT_TICKS:u32=16;
pub const DRIED_BLOCK_BURN_SECS:f32=200.;
pub const COMPOST_KELP_CHANCE:f64=0.30;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum State { Head(u8), Body }
impl State {
    /// KLP1 semantic code, deliberately unrelated to BlockId allocation.
    pub fn wire(self)->Option<u8>{
        match self {State::Head(age) if age<=MAX_AGE=>Some(age),State::Body=>Some(26),_=>None}
    }
    pub fn from_wire(code:u8)->Option<Self>{
        match code {0..=25=>Some(State::Head(code)),26=>Some(State::Body),_=>None}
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
    if broken>=parts.len()||parts.iter().any(|s|s.wire().is_none()){return None}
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
            if self.fixture_block(at)!=Some(WATER){return None;}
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


// New actions use real inventory/drop types, but remain within the
// existing disposable QA World. There is no App bridge or ordinary
// placement/save activation.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum KelpLiquidReject{CarrierMissing}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum KelpActionReject { Held, InvalidStack, Place(PlacementReject) }
impl KelpWaterQa {
    pub fn place_selected(&mut self,p:IVec3,draw:u8,inventory:&mut crate::item::Inventory,
        mode:crate::survival::GameMode,items:&crate::item::ItemRegistry)->Result<State,KelpActionReject>{
        let slot=inventory.selected;
        let stack=inventory.slots.get(slot).copied().flatten().filter(|s|s.item==ITEM_KELP)
            .ok_or(KelpActionReject::Held)?;
        if !crate::item::persistable_stack(stack,items){return Err(KelpActionReject::InvalidStack);}
        let state=self.place(p,draw).map_err(KelpActionReject::Place)?;
        // Single-owner transaction: the already validated selected stack
        // cannot change during this &mut borrow. Failed placement doesn't debit.
        if !mode.is_creative(){assert!(inventory.consume_from(slot,1));}
        Ok(state)
    }
    /// The caller owns the real dropped stacks. No automatic inventory
    /// insertion, no loss on a full inventory; ordinary drop motion/loot
    /// parity is not claimed. Creative direct break yields no item.
    pub fn harvest_drops(&mut self,p:IVec3,new_head_draw:u8,mode:crate::survival::GameMode,
        items:&crate::item::ItemRegistry)->Option<Vec<crate::drops::DroppedItem>>{
        if items.get(ITEM_KELP).is_none(){return None;}
        let count=self.break_chain(p,new_head_draw)?;
        if mode.is_creative(){return Some(Vec::new());}
        Some(Self::drop_stacks(p,count,items))
    }
    // Environmental support update, independent from a player's direct
    // break mode. The proven support predicate owns the chain removal;
    // output uses the same real bounded stacks as manual harvest.
    pub fn support_drops(&mut self,support:IVec3,new_head_draw:u8,
        items:&crate::item::ItemRegistry)->Option<Vec<crate::drops::DroppedItem>>{
        if items.get(ITEM_KELP).is_none(){return None;}
        let at=Self::offset_y(support,1)?;
        let count=self.on_support_changed(support,new_head_draw)?;
        Some(Self::drop_stacks(at,count,items))
    }
    fn drop_stacks(at:IVec3,count:usize,items:&crate::item::ItemRegistry)->Vec<crate::drops::DroppedItem>{
        let max=usize::from(items.max_stack(ITEM_KELP));
        let mut left=count;let mut out=Vec::new();
        while left>0{
            let n=left.min(max);
            let stack=crate::item::ItemStack::new(items,ITEM_KELP,n as u8);
            out.push(crate::drops::DroppedItem::from_block(stack,at));left-=n;
        }
        out
    }
    /// Use the original drop updater against only this disposable World.
    /// No changes to pickup timing, collisions, water contact, or inventory.
    pub fn update_drops(&self,drops:&mut Vec<crate::drops::DroppedItem>,
        player_pos:crate::math::Vec3,inventory:&mut crate::item::Inventory,
        items:&crate::item::ItemRegistry,dt:f32)->u32{
        crate::drops::update_drops(drops,&self.world,player_pos,inventory,items,dt)
    }
    /// Step only the owned disposable liquid carrier. This is the
    /// original solver, with no plant BlockId, new source rule or global
    /// queue; the overlay remains separate and checkpoint validates it.
    pub fn step_liquid(&mut self,solver:&mut crate::fluid::FluidSystem,dt:f32)->Result<Vec<IVec3>,KelpLiquidReject>{
        if !self.carriers_intact(){return Err(KelpLiquidReject::CarrierMissing);}
        let changed=solver.tick(&mut self.world,dt);
        // Do not invent a plant/drop when an unsupported interaction
        // changes its carrier. Stop this QA path and refuse stale harvest
        // or checkpoint; normal solver behavior is left untouched.
        if !self.carriers_intact(){return Err(KelpLiquidReject::CarrierMissing);}
        Ok(changed)
    }
    fn carriers_intact(&self)->bool{self.plants.keys().all(|&p|self.fixture_block(p)==Some(WATER))}
}

// KLP1 is a bounded, disposable checkpoint for the *overlay* and the
// actual legacy water/support World. It is not a DVXL version or a
// certificate for allocating or placing any BlockId in an ordinary World.
// No item/player/machine archive is invented here.
const KLP_MAGIC:&[u8;4]=b"KLP1";
const KLP_VERSION:u16=1;
const KLP_MAX_BASE:usize=16*1024*1024;
const KLP_MAX_ROWS:usize=4096;
const KLP_MAX_CHUNKS:usize=16;
const KLP_CHUNK_COORD_LIMIT:i32=1024;
const KLP_ROW_BYTES:usize=13;
const KLP_HEADER:usize=14;
#[derive(Debug)]
pub enum KelpCheckpointError { Format, Limit, World, Plant, Native(crate::save::SaveError) }
// This archive does not accept an arbitrary game world or a future ID
// whose old definition happens to behave like air. Only the already
// audited support/control witnesses and ordinary water are admitted.
fn checkpoint_cell(id:BlockId)->bool{
    matches!(id,block::AIR|block::STONE|block::COBBLESTONE|block::DIRT|block::GRASS|block::SAND|
        block::GRAVEL|block::BEDROCK|block::MAGMA|block::GLASS|block::LAVA)
        ||matches!(block::fluid_info(id),Some((FluidKind::Water,_,_)))
}
fn checkpoint_world(w:&crate::world::World)->bool{
    w.dimension==crate::dimension::Dimension::Overworld&&w.chunk_count()<=KLP_MAX_CHUNKS
        &&w.chunks().all(|c|(-KLP_CHUNK_COORD_LIMIT..=KLP_CHUNK_COORD_LIMIT).contains(&c.pos.x)
            &&(-KLP_CHUNK_COORD_LIMIT..=KLP_CHUNK_COORD_LIMIT).contains(&c.pos.z)
            &&c.blocks().iter().all(|&b|checkpoint_cell(b)))
}
// Preflight the bounded, plain V16 World payload before invoking
// the native decoder: an RLE stream with a tiny compressed byte count
// could otherwise allocate unbounded chunks. The canonical empty
// World's tail excludes any player, extras, other dimensions or weather
// claims rather than silently discarding them in world_from_bytes.
fn bounded_native(base:&[u8],seed:u64)->bool{
    let empty=crate::save::world_to_bytes(&crate::world::World::new(seed));
    if base.len()<25||empty.len()<25||crate::save::save_version_of(base)!=Some(crate::save::SAVE_VERSION)
        ||base[..17]!=empty[..17]||empty[17..21]!=0u32.to_le_bytes(){return false;}
    let end=base.len()-4;
    if crate::texpack::crc32(&base[..end])!=u32::from_le_bytes(base[end..].try_into().unwrap()){return false;}
    let chunks=u32::from_le_bytes(base[17..21].try_into().unwrap())as usize;
    if chunks>KLP_MAX_CHUNKS{return false;}
    let mut at=21usize;let mut last_chunk=None;
    for _ in 0..chunks{
        let Some(header)=base.get(at..at+12)else{return false;};
        let x=i32::from_le_bytes(header[..4].try_into().unwrap());
        let z=i32::from_le_bytes(header[4..8].try_into().unwrap());
        let runs=u32::from_le_bytes(header[8..12].try_into().unwrap())as usize;
        if !(-KLP_CHUNK_COORD_LIMIT..=KLP_CHUNK_COORD_LIMIT).contains(&x)
            ||!(-KLP_CHUNK_COORD_LIMIT..=KLP_CHUNK_COORD_LIMIT).contains(&z)
            ||last_chunk.is_some_and(|old|old>=(x,z))||runs==0||runs>crate::chunk::Chunk::volume(){return false;}
        last_chunk=Some((x,z));at+=12;
        let mut volume=0usize;let mut last_id=None;
        for _ in 0..runs{
            let Some(row)=base.get(at..at+6)else{return false;};
            let count=u32::from_le_bytes(row[..4].try_into().unwrap())as usize;
            let id=BlockId(u16::from_le_bytes(row[4..6].try_into().unwrap()));
            if count==0||last_id==Some(id)||!checkpoint_cell(id){return false;}
            let Some(v)=volume.checked_add(count)else{return false;};
            if v>crate::chunk::Chunk::volume(){return false;}
            volume=v;last_id=Some(id);at+=6;
        }
        if volume!=crate::chunk::Chunk::volume(){return false;}
    }
    at<=end&&base[at..end]==empty[21..empty.len()-4]
}
impl KelpWaterQa {
    fn valid_plants(&self)->bool{
        self.plants.iter().all(|(&p,&state)| {
            if state.wire().is_none()||self.fixture_block(p)!=Some(WATER)||self.validate_support(p).is_err(){return false;}
            let above=Self::offset_y(p,1).and_then(|q|self.plant(q));
            matches!((state,above),(State::Body,Some(_))|(State::Head(_),None))
        })
    }
    pub fn checkpoint(&self)->Result<Vec<u8>,KelpCheckpointError>{
        if !checkpoint_world(&self.world){return Err(KelpCheckpointError::World);}
        if self.plants.len()>KLP_MAX_ROWS{return Err(KelpCheckpointError::Limit);}
        if !self.valid_plants(){return Err(KelpCheckpointError::Plant);}
        let base=crate::save::world_to_bytes(&self.world);
        if base.len()>KLP_MAX_BASE{return Err(KelpCheckpointError::Limit);}
        if !bounded_native(&base,self.world.seed){return Err(KelpCheckpointError::World);}
        let mut rows:Vec<_>=self.plants.iter().map(|(&p,&s)|(p.x,p.y,p.z,s.wire().unwrap())).collect();
        rows.sort_unstable();
        let mut out=Vec::with_capacity(KLP_HEADER+base.len()+rows.len()*KLP_ROW_BYTES+4);
        out.extend_from_slice(KLP_MAGIC);out.extend_from_slice(&KLP_VERSION.to_le_bytes());
        out.extend_from_slice(&(base.len()as u32).to_le_bytes());out.extend_from_slice(&(rows.len()as u32).to_le_bytes());
        out.extend_from_slice(&base);
        for(x,y,z,id)in rows{for v in [x,y,z]{out.extend_from_slice(&v.to_le_bytes());}out.push(id);}
        out.extend_from_slice(&crate::texpack::crc32(&out).to_le_bytes());
        Ok(out)
    }
    pub fn reopen_checkpoint(bytes:&[u8],expected_seed:u64)->Result<Self,KelpCheckpointError>{
        if bytes.len()<KLP_HEADER+4||&bytes[..4]!=KLP_MAGIC
            ||u16::from_le_bytes(bytes[4..6].try_into().unwrap())!=KLP_VERSION{return Err(KelpCheckpointError::Format);}
        let base_len=u32::from_le_bytes(bytes[6..10].try_into().unwrap())as usize;
        let n=u32::from_le_bytes(bytes[10..14].try_into().unwrap())as usize;
        if base_len>KLP_MAX_BASE||n>KLP_MAX_ROWS{return Err(KelpCheckpointError::Limit);}
        let rows_at=KLP_HEADER.checked_add(base_len).ok_or(KelpCheckpointError::Limit)?;
        let end=rows_at.checked_add(n.checked_mul(KLP_ROW_BYTES).ok_or(KelpCheckpointError::Limit)?).ok_or(KelpCheckpointError::Limit)?;
        if end.checked_add(4)!=Some(bytes.len())||crate::texpack::crc32(&bytes[..end])!=u32::from_le_bytes(bytes[end..].try_into().unwrap()){
            return Err(KelpCheckpointError::Format);
        }
        let base=&bytes[KLP_HEADER..rows_at];
        if !bounded_native(base,expected_seed){return Err(KelpCheckpointError::World);}
        let world=crate::save::world_from_bytes(base).map_err(KelpCheckpointError::Native)?;
        // World-only canonical native payload; never discard concealed
        // player, extras or another dimension while opening this checkpoint.
        if world.seed!=expected_seed||!checkpoint_world(&world)
            ||crate::save::world_to_bytes(&world)!=base{return Err(KelpCheckpointError::World);}
        let mut plants=std::collections::HashMap::with_capacity(n);let mut last=None;
        for row in bytes[rows_at..end].chunks_exact(KLP_ROW_BYTES){
            let x=i32::from_le_bytes(row[..4].try_into().unwrap());
            let y=i32::from_le_bytes(row[4..8].try_into().unwrap());
            let z=i32::from_le_bytes(row[8..12].try_into().unwrap());
            let key=(x,y,z);
            if !(0..crate::chunk::WORLD_HEIGHT).contains(&y)||last.is_some_and(|p|p>=key){return Err(KelpCheckpointError::Plant);}
            let state=State::from_wire(row[12]).ok_or(KelpCheckpointError::Plant)?;
            last=Some(key);plants.insert(IVec3::new(x,y,z),state);
        }
        let result=Self{world,plants};
        if !result.valid_plants(){return Err(KelpCheckpointError::Plant);}
        // Canonical bytes bind exact ages/cell order and water source
        // payload. Reject partial/projection-only files before returning.
        if result.checkpoint()?!=bytes{return Err(KelpCheckpointError::Format);}
        Ok(result)
    }
}


#[cfg(test)]
#[test]
fn kelp_liquid_missing_carrier_fail_closed(){
    let mut q=KelpWaterQa::new(121110);let items=crate::item::ItemRegistry::new();
    let p=IVec3::new(8,100,8);
    q.fixture_set(IVec3::new(8,99,8),block::STONE);q.fixture_set(p,WATER);
    assert_eq!(q.place(p,0),Ok(State::Head(0)));
    // Simulate an unsupported carrier mutation through the private
    // World (not fixture_set, which deliberately removes the overlay).
    q.world.set_block_quiet(p,block::STONE);
    let mut f=crate::fluid::FluidSystem::new();f.notify(p);
    assert_eq!(q.step_liquid(&mut f,0.05),Err(KelpLiquidReject::CarrierMissing));
    assert!(q.harvest_drops(p,0,crate::survival::GameMode::Survival,&items).is_none());
    assert!(q.checkpoint().is_err());assert_eq!(q.fixture_block(p),Some(block::STONE));
    println!("KELP_CARRIER_MISSING_REFUSED step=1 harvest=1 checkpoint=1 external_edit_unchanged=1");
}
