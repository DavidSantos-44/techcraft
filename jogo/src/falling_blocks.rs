//! Queda de blocos acionada por edições e persistida pela casca.
//! A única origem de trabalho é uma edição já confirmada ou a chegada
//! explícita do chunk que retém trabalho pendente, nunca geração/scan.
use std::collections::{HashMap, HashSet, VecDeque};

use crate::{
    block::{self as b,BlockId,AIR,DRAGON_EGG,GRAVEL,SAND},
    chunk::{ChunkPos,WORLD_HEIGHT},
    math::IVec3,
    world::World,
};

pub const FALL_DELAY_TICKS: u64 = 2;
const EGG_DELAY_TICKS: u64 = 5;
const DEFAULT_PENDING_LIMIT: usize = 4096;
const DEFAULT_ACTIVE_LIMIT: usize = 256;
const DEFAULT_ACTIVATIONS_PER_TICK: usize = 32;
const FALL_ACCEL: f32 = 0.04;
const FALL_DRAG: f32 = 0.98;
const FALL_SPEED_LIMIT: f32 = 3.92;

#[derive(Clone,Copy,Debug,PartialEq)]
pub struct FallingBlock {
    pub serial: u64,
    pub block: BlockId,
    pub column: (i32,i32),
    /// Posição da base do cubo em blocos.
    pub y: f32,
    pub vy: f32,
}
impl FallingBlock {
    fn at_y(self,y:i32)->IVec3 {IVec3::new(self.column.0,y,self.column.1)}
    pub fn chunk(self)->ChunkPos {ChunkPos::from_world(self.column.0,self.column.1)}
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FallRecord {
    Flying { piece:FallingBlock, paused:bool },
    Pending { pos:IVec3, ticks_left:u8, paused:bool },
}
pub const FALL_ARCHIVE_CAP: usize=DEFAULT_ACTIVE_LIMIT+DEFAULT_PENDING_LIMIT;

impl FallRecord {
    pub(crate) fn chunk(self)->ChunkPos {
        match self {
            FallRecord::Flying{piece,..}=>piece.chunk(),
            FallRecord::Pending{pos,..}=>ChunkPos::from_world(pos.x,pos.z),
        }
    }
    fn paused(self)->bool {
        match self {FallRecord::Flying{paused,..}|FallRecord::Pending{paused,..}=>paused}
    }
}

pub fn validate_fall_records(records:&[FallRecord])->bool {
    if records.len()>FALL_ARCHIVE_CAP {return false;}
    let mut flying=HashSet::new();
    let mut pending=HashSet::new();
    let mut chunk_status=HashMap::new();
    let legal_xz=|value:i32| (-30_000_000..=30_000_000).contains(&value);
    for &row in records {
        if chunk_status.insert(row.chunk(),row.paused()).is_some_and(|v|v!=row.paused()) {
            return false;
        }
        let valid=match row {
            FallRecord::Flying{piece,..}=>is_falling(piece.block)
                && piece.serial!=0 && piece.serial!=u64::MAX
                && legal_xz(piece.column.0) && legal_xz(piece.column.1)
                && (0.0..WORLD_HEIGHT as f32).contains(&piece.y)
                && (-FALL_SPEED_LIMIT..=0.0).contains(&piece.vy)
                && flying.insert(piece.serial),
            FallRecord::Pending{pos,ticks_left,paused}=>legal_xz(pos.x) && legal_xz(pos.z)
                && (0..WORLD_HEIGHT).contains(&pos.y) && u64::from(ticks_left)<=EGG_DELAY_TICKS
                && (!paused || matches!(u64::from(ticks_left), FALL_DELAY_TICKS | EGG_DELAY_TICKS)) && pending.insert(pos),
        };
        if !valid {return false;}
    }
    flying.len()<=DEFAULT_ACTIVE_LIMIT && pending.len()<=DEFAULT_PENDING_LIMIT
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct FallingDrop {pub block:BlockId,pub pos:IVec3}

#[derive(Default,Debug)]
#[must_use = "the caller must apply drops and refresh changed positions after settling"]
pub struct FallChanges {
    /// Origens removidas e destinos ocupados. Casca futura notifica
    /// luz, malha, fluido e suporte somente depois do lote.
    pub changed: Vec<IVec3>,
    pub drops: Vec<FallingDrop>,
    /// Vazio é perda explícita; não some por descarregamento normal.
    pub expired_in_void: Vec<BlockId>,
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum FallNotice {
    Accepted,
    /// O chamador deve reter a edição e tentar novamente. Nunca remover
    /// o voxel por conta própria para criar capacidade.
    RetryRequired,
}

#[derive(Debug)]
pub struct FallingBlocks {
    tick:u64,
    next_serial:u64,
    sleeping_chunks:HashSet<ChunkPos>,
    limits: (usize,usize,usize),
    ready:VecDeque<(u64,IVec3)>,
    pending:HashSet<IVec3>,
    waiting_chunks:HashMap<ChunkPos,Vec<IVec3>>,
    active:Vec<FallingBlock>,
}
impl Default for FallingBlocks {
    fn default()->Self {Self::new()}
}

fn is_falling(id:BlockId)->bool {
    // Areia/cascalho suspeitos tambem caem; ao pousar quebram e o
    // item escondido se perde (finish_landing nao os recoloca).
    matches!(id,SAND|GRAVEL|DRAGON_EGG) || crate::arqueologia::is_suspicious(id)
}

fn fall_delay(id: BlockId) -> u64 {
    if id == DRAGON_EGG { EGG_DELAY_TICKS } else { FALL_DELAY_TICKS }
}

fn can_replace_landing(id:BlockId)->bool {id==AIR || b::is_fluid(id)}

fn can_traverse(id:BlockId)->bool {
    can_replace_landing(id)
        || matches!(id,b::TORCH|b::REDSTONE_TORCH_ON|b::REDSTONE_TORCH_OFF)
        || b::is_wire(id) || b::is_rail(id)
}

fn solid_full_support(world:&World,id:BlockId)->bool {
    b::is_full_cube(id) && world.registry.get(id).solid && !b::is_fluid(id)
}

fn finish_landing(world:&mut World,piece:FallingBlock,support_y:i32,support:BlockId,out:&mut FallChanges) {
    let destination=piece.at_y(support_y+1);
    if destination.y<WORLD_HEIGHT && solid_full_support(world,support)
        && can_replace_landing(world.get_block(destination))
        && !crate::arqueologia::is_suspicious(piece.block)
    {
        world.set_block_quiet(destination,piece.block);
        out.changed.push(destination);
    } else {
        out.drops.push(FallingDrop{block:piece.block,pos:destination});
    }
}

impl FallingBlocks {
    pub fn new()->Self {
        Self::with_limits(DEFAULT_PENDING_LIMIT,DEFAULT_ACTIVE_LIMIT,DEFAULT_ACTIVATIONS_PER_TICK)
    }
    pub fn with_limits(pending:usize,active:usize,activations_per_tick:usize)->Self {
        Self {tick:0,next_serial:1,sleeping_chunks:HashSet::new(),limits:(pending.max(1),active.max(1),activations_per_tick.max(1)),
            ready:VecDeque::new(),pending:HashSet::new(),waiting_chunks:HashMap::new(),active:Vec::new()}
    }
    pub fn pending(&self)->usize {self.pending.len()}
    pub fn active(&self)->&[FallingBlock] {&self.active}

    fn schedule(&mut self, due: u64, pos: IVec3) {
        if self.ready.back().is_none_or(|(last,_)| *last <= due) {
            self.ready.push_back((due,pos));
        } else {
            let after = self.ready.iter().rposition(|(when,_)| *when <= due).map_or(0, |i| i+1);
            self.ready.insert(after,(due,pos));
        }
    }

    fn offer(&mut self,world:&World,pos:IVec3)->bool {
        let id = world.get_block(pos);
        if self.pending.contains(&pos) || !is_falling(id) {return true;}
        if self.pending.len()>=self.limits.0 {return false;}
        self.pending.insert(pos);
        self.schedule(self.tick.saturating_add(fall_delay(id)),pos);
        true
    }

    /// Notifique somente após a edição estar aplicada. Testa a célula
    /// editada (colocação) e a de cima (mudança de suporte).
    pub fn notify_edit(&mut self,world:&World,pos:IVec3)->FallNotice {
        let first=self.offer(world,pos);
        let second=self.offer(world,IVec3::new(pos.x,pos.y+1,pos.z));
        if first && second {FallNotice::Accepted}else{FallNotice::RetryRequired}
    }

    /// Chamada em saída do streamer, mesmo quando o voxel editado
    /// fica guardado no World para o próximo save.
    pub fn notify_chunk_unloaded(&mut self,cp:ChunkPos) {
        if self.active.iter().any(|piece|piece.chunk()==cp)
            || self.pending.iter().any(|p|ChunkPos::from_world(p.x,p.z)==cp)
        {
            self.sleeping_chunks.insert(cp);
        }
    }

    pub fn notify_chunk_loaded(&mut self,world:&World,cp:ChunkPos) {
        if world.chunk(cp).is_none() {return;}
        self.sleeping_chunks.remove(&cp);
        if let Some(waiting)=self.waiting_chunks.remove(&cp) {
            for pos in waiting {self.schedule(self.tick.saturating_add(fall_delay(world.get_block(pos))),pos);}
        }
    }

    fn suspended(&self,world:&World,cp:ChunkPos)->bool {
        self.sleeping_chunks.contains(&cp) || self.waiting_chunks.contains_key(&cp)
            || world.chunk(cp).is_none()
    }

    /// Um save não pode esquecer o chunk editado de onde o bloco saiu.
    /// O streamer existente mantém chunks editados, mesmo quando frios.
    pub fn saved_records(&self,world:&World)->Option<Vec<FallRecord>> {
        if self.active.iter().any(|piece| world.chunk(piece.chunk()).is_none_or(|c| !c.edited)) {
            return None;
        }
        let mut rows=Vec::with_capacity(self.pending.len()+self.active.len());
        let mut flying:Vec<_>=self.active.iter().copied().collect();
        flying.sort_by_key(|piece|piece.serial);
        for piece in flying {
            rows.push(FallRecord::Flying{piece,paused:self.suspended(world,piece.chunk())});
        }
        for &(due,pos) in &self.ready {
            let paused=self.suspended(world,ChunkPos::from_world(pos.x,pos.z));
            let ticks_left=if paused {fall_delay(world.get_block(pos))} else {due.saturating_sub(self.tick).min(EGG_DELAY_TICKS)};
            rows.push(FallRecord::Pending{pos,ticks_left:ticks_left as u8,paused});
        }
        let mut waiting:Vec<_>=self.waiting_chunks.iter().collect();
        waiting.sort_by_key(|(&cp,_)|cp);
        for (_,positions) in waiting {
            for &pos in positions {
                rows.push(FallRecord::Pending{pos,ticks_left:fall_delay(world.get_block(pos)) as u8,paused:true});
            }
        }
        validate_fall_records(&rows).then_some(rows)
    }

    /// Reconstruir uma vez do arquivo retirado do World. Chunk frio fica
    /// pausado até o streamer confirmar reentrada explícita.
    pub fn restore_records(rows:&[FallRecord])->Option<Self> {
        if !validate_fall_records(rows) {return None;}
        let mut f=Self::new();
        for &row in rows {
            let cp=row.chunk();
            if row.paused() {f.sleeping_chunks.insert(cp);}
            match row {
                FallRecord::Flying{piece,..}=>{
                    f.next_serial=f.next_serial.max(piece.serial+1);
                    f.active.push(piece);
                }
                FallRecord::Pending{pos,ticks_left,paused}=>{
                    f.pending.insert(pos);
                    if paused {f.waiting_chunks.entry(cp).or_default().push(pos);}
                    else {f.ready.push_back((u64::from(ticks_left),pos));}
                }
            }
        }
        f.ready.make_contiguous().sort_by_key(|(due,_)|*due);
        Some(f)
    }

    /// Exatamente um tick de simulação; não passar delta do frame.
    pub fn tick(&mut self,world:&mut World)->FallChanges {
        self.tick=self.tick.saturating_add(1);
        let mut out=FallChanges::default();
        for _ in 0..self.limits.2 {
            if self.active.len()>=self.limits.1 {break;}
            let Some(&(at,pos))=self.ready.front() else {break;};
            if at>self.tick {break;}
            self.ready.pop_front();
            let cp=ChunkPos::from_world(pos.x,pos.z);
            if self.sleeping_chunks.contains(&cp) || world.chunk(cp).is_none() {
                self.waiting_chunks.entry(cp).or_default().push(pos);
                continue;
            }
            self.pending.remove(&pos);
            let id=world.get_block(pos);
            let below=IVec3::new(pos.x,pos.y-1,pos.z);
            if !is_falling(id) || !can_traverse(world.get_block(below)) {continue;}
            let serial=self.next_serial;
            let Some(next_id)=serial.checked_add(1).filter(|_|serial!=u64::MAX-1) else {
                self.pending.insert(pos);
                self.ready.push_front((at,pos));
                break;
            };
            self.next_serial=next_id;
            self.active.push(FallingBlock{serial,block:id,column:(pos.x,pos.z),y:pos.y as f32,vy:0.});
            world.set_block_quiet(pos,AIR);
            out.changed.push(pos);
            // A origem liberou uma vaga antes de admitir o topo. Isso
            // garante que backpressure externo não trunque uma cascata.
            let upper=self.offer(world,IVec3::new(pos.x,pos.y+1,pos.z));
            debug_assert!(upper);
        }

        // A base da coluna assenta antes da peça de cima; nunca deixa
        // duas entidades tentarem substituir o mesmo destino no lote.
        self.active.sort_by(|a,b| a.column.cmp(&b.column).then(a.y.total_cmp(&b.y)).then(a.serial.cmp(&b.serial)));
        let sleeping=&self.sleeping_chunks;
        self.active.retain_mut(|piece| {
            if sleeping.contains(&piece.chunk()) || world.chunk(piece.chunk()).is_none() {return true;}
            let old=piece.y.floor() as i32;
            // Um bloco novo ou outra peça da cascata pode ter ocupado
            // a célula entre ticks. Resolva acima sem sobrescrevê-lo.
            let overlap=world.get_block(piece.at_y(old));
            if !can_traverse(overlap) {
                finish_landing(world,*piece,old,overlap,&mut out);
                return false;
            }
            let next_y=piece.y+piece.vy;
            let next=next_y.floor() as i32;
            piece.vy=((piece.vy-FALL_ACCEL)*FALL_DRAG).max(-FALL_SPEED_LIMIT);
            // Percorre todas as transições de célula, inclusive se a
            // velocidade avançar mais de um bloco neste tick.
            for y in (next..old).rev() {
                if y<0 {out.expired_in_void.push(piece.block);return false;}
                let support_pos=piece.at_y(y);
                let support=world.get_block(support_pos);
                if can_traverse(support) {continue;}
                finish_landing(world,*piece,y,support,&mut out);
                return false;
            }
            piece.y=next_y;
            true
        });
        out
    }
}

/// Ponte da casca: relógio e backpressure sem varrer mundo. A lista de
/// retries é transacional: enquanto não admitir tudo, o save é recusado.
#[derive(Debug, Default)]
pub struct FallingRuntime {
    core: FallingBlocks,
    accumulator: f64,
    retry: VecDeque<IVec3>,
    retries: HashSet<IVec3>,
}

/// A preflighted batch for one signed terrain transaction. Existing
/// due times are not restarted when the same cell is notified twice.
/// Publication cannot discover new work or exhaust the pending limit.
#[cfg(feature="qa-creeper-falling-support")]
pub(crate) struct SignedSupportNotices {tick:u64,due:u64,new:Vec<IVec3>}
impl FallingRuntime {
    pub fn restore(records: &[FallRecord]) -> Option<Self> {
        Some(Self {core:FallingBlocks::restore_records(records)?,..Self::default()})
    }
    pub fn active(&self)->&[FallingBlock] {self.core.active()}

    pub fn suspend_all(&mut self) {
        for piece in &self.core.active { self.core.sleeping_chunks.insert(piece.chunk()); }
        for p in &self.core.pending {
            self.core.sleeping_chunks.insert(ChunkPos::from_world(p.x,p.z));
        }
    }

    pub fn notice(&mut self, world:&World, pos:IVec3, active:bool) {
        let result=self.core.notify_edit(world,pos);
        if result==FallNotice::RetryRequired && self.retries.insert(pos) {
            self.retry.push_back(pos);
        }
        if !active { self.core.notify_chunk_unloaded(ChunkPos::from_world(pos.x,pos.z)); }
    }

    pub fn loaded(&mut self,world:&World,cp:ChunkPos) {self.core.notify_chunk_loaded(world,cp);}
    pub fn unloaded(&mut self,cp:ChunkPos) {self.core.notify_chunk_unloaded(cp);}

    #[cfg(feature="qa-creeper-falling-support")]
    pub(crate) fn prepare_signed_support(&self,world:&World,rows:&[(IVec3,BlockId)],is_active:impl Fn(ChunkPos)->bool)->Option<SignedSupportNotices>{
        let tick=self.core.tick;
        if rows.is_empty(){return Some(SignedSupportNotices{tick,due:tick,new:Vec::new()});}
        if !self.retry.is_empty()||rows.len()>self.core.limits.0{return None;}
        let mut seen=HashSet::new();let mut new=Vec::new();
        for &(pos,id) in rows{
            let cp=ChunkPos::from_world(pos.x,pos.z);
            if !seen.insert(pos)||!matches!(id,SAND|GRAVEL)||!world.is_resident(pos)||world.get_block(pos)!=id
                ||!is_active(cp)||self.core.suspended(world,cp){return None;}
            if !self.core.pending.contains(&pos){new.push(pos);}
        }
        if self.core.pending.len().checked_add(new.len())?>self.core.limits.0{return None;}
        Some(SignedSupportNotices{tick,due:tick.checked_add(FALL_DELAY_TICKS)?,new})
    }
    #[cfg(feature="qa-creeper-falling-support")]
    pub(crate) fn publish_signed_support(&mut self,notices:SignedSupportNotices){
        debug_assert_eq!(self.core.tick,notices.tick);
        debug_assert!(self.core.pending.len()+notices.new.len()<=self.core.limits.0);
        // No intervening runtime call is allowed between preflight and
        // this publication. The terrain transaction owns the exact rows.
        for pos in notices.new{assert!(self.core.pending.insert(pos));self.core.schedule(notices.due,pos);}
    }
    #[cfg(all(test,feature="qa-creeper-falling-support"))]
    pub(crate) fn signed_test_limit(limit:usize)->Self{
        Self{core:FallingBlocks::with_limits(limit,DEFAULT_ACTIVE_LIMIT,DEFAULT_ACTIVATIONS_PER_TICK),..Self::default()}
    }
    pub fn saved_records(&self,world:&World)->Option<Vec<FallRecord>> {
        if !self.retry.is_empty() {return None;}
        self.core.saved_records(world)
    }

    pub fn advance(&mut self,world:&mut World,dt:f32,is_active:impl Fn(ChunkPos)->bool)->FallChanges {
        let mut all=FallChanges::default();
        if (self.core.pending()==0 && self.core.active().is_empty() && self.retry.is_empty())
            || !dt.is_finite() || dt<=0.0
        { self.accumulator=0.; return all; }
        self.accumulator+=f64::from(dt.min(0.1));
        while self.accumulator+1e-9>=0.05 {
            self.accumulator=(self.accumulator-0.05).max(0.);
            let retry_limit=self.retry.len().min(32);
            for _ in 0..retry_limit {
                let Some(pos)=self.retry.pop_front() else {break;};
                self.retries.remove(&pos);
                let loaded=is_active(ChunkPos::from_world(pos.x,pos.z));
                self.notice(world,pos,loaded);
            }
            let mut step=self.core.tick(world);
            all.changed.append(&mut step.changed);
            all.drops.append(&mut step.drops);
            all.expired_in_void.append(&mut step.expired_in_void);
        }
        all
    }
}

#[cfg(test)]
mod dot_ovo_espera {
    use super::*;
    use crate::{block::STONE, chunk::Chunk};

    #[test]
    fn ovo_espera_cinco_ticks_sem_atrasar_areia_ou_cascalho() {
        let mut world = World::new(17);
        world.insert_chunk(Chunk::new(ChunkPos::new(0,0)));
        let egg = IVec3::new(1, 32, 1);
        let sand = IVec3::new(2, 32, 1);
        let gravel = IVec3::new(3, 32, 1);
        world.set_block_quiet(egg, DRAGON_EGG);
        world.set_block_quiet(sand, SAND);
        world.set_block_quiet(gravel, GRAVEL);
        let mut falling = FallingBlocks::new();
        for pos in [egg, sand, gravel] {
            assert_eq!(falling.notify_edit(&world,pos),FallNotice::Accepted);
        }
        assert!(falling.tick(&mut world).changed.is_empty());
        assert_eq!(falling.tick(&mut world).changed,[sand,gravel]);
        assert_eq!(world.get_block(egg),DRAGON_EGG);
        world.set_block_quiet(IVec3::new(1,26,1),STONE);
        assert!(falling.tick(&mut world).changed.is_empty());
        assert!(falling.tick(&mut world).changed.is_empty());
        assert_eq!(falling.tick(&mut world).changed,[egg]);
    }
}
