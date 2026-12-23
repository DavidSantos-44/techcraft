//! Mundo: conjunto de chunks + acesso por coordenada de mundo.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use crate::block::{BlockId, BlockRegistry, AIR};
use crate::chunk::{Chunk, ChunkPos, CHUNK_SIZE, WORLD_HEIGHT};
use crate::dimension::Dimension;
use crate::end_city_scene::EndCityWorkerPlan;
use crate::light;
use crate::math::{IVec3,Vec3};

/// Mudança no mundo que invalida âncoras derivadas (copas de
/// partículas ambientes): edição de bloco ou descarregamento de
/// chunk. O render drena a cada frame e invalida só as entradas
/// afetadas, sem segunda varredura — sem isso, âncora de folha
/// quebrada/tapada/descarregada seguia elegível até o próximo
/// tick de coleta a 4 Hz (~250 ms; revisão do dot na v14).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MudancaMundo {
    Edicao(IVec3),
    ChunkDescarregado(ChunkPos),
}

/// Teto do registro entre drenagens: estourou, quem drena recebe
/// o sinal e descarta as âncoras inteiras (coleta refeita no
/// próximo tick) em vez de crescer sem limite em lote de fluidos.
const MAX_MUDANCAS: usize = 16384;

const LIGHT_SIDES: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
type LightDraft = (Vec<u8>, Vec<u8>);
type LightBorders = [Vec<(u8, u8)>; 4];

#[derive(Clone, Copy)]
enum FirstPass<'a> {
    Complete(&'a HashMap<ChunkPos, LightDraft>),
    Borders(&'a HashMap<ChunkPos, LightBorders>),
}

#[derive(Clone, Copy)]
enum BorderDraft<'a> {
    Live,
    Complete(&'a LightDraft),
    Face(&'a [(u8, u8)]),
}

fn light_faces(chunk: &Chunk, group: &HashSet<ChunkPos>) -> LightBorders {
    let sky = chunk.sky_light();
    let block = chunk.block_light();
    let n = CHUNK_SIZE as usize;
    std::array::from_fn(|side| {
        // A face de índice d é lida por quem tem este chunk na direção d.
        let (dx, dz) = LIGHT_SIDES[side];
        if !group.contains(&chunk.pos.offset(-dx, -dz)) {
            return Vec::new();
        }
        let (start, stride) = match side {
            0 => (0, n),
            1 => (n - 1, n),
            2 => (0, 1),
            _ => ((n - 1) * n, 1),
        };
        let mut face = Vec::with_capacity(n * WORLD_HEIGHT as usize);
        for y in 0..WORLD_HEIGHT as usize {
            let row = y * n * n + start;
            for t in 0..n {
                let i = row + t * stride;
                face.push((sky[i], block[i]));
            }
        }
        face
    })
}

pub struct World {
    /// Seed de geração **desta** dimensão (derivada da seed base).
    pub seed: u64,
    /// Qual dimensão este mundo é (principal ou infernal).
    pub dimension: Dimension,
    pub registry: BlockRegistry,
    /// Ativado só pela bancada que grava VRC2; mundo legado fica None.
    pub restock_clock: Option<crate::village_restock::DayStamp>,
    chunks: HashMap<ChunkPos, Chunk>,
    // Estado visual derivado do combustível, não vai para o save.
    lit_furnace_cells: HashMap<ChunkPos, Vec<[i32; 3]>>,
    end_city_plan: Option<Arc<EndCityWorkerPlan>>,
    chorus_pending_support: HashMap<ChunkPos,Vec<IVec3>>,
    #[cfg(feature="qa-natural-cocoa")]
    cocoa_qa:bool,
    // Cópia validada, atualizada só ao salvar/carregar curral.
    // Vazio para saves antigos e para mundo sem animais persistentes.
    farm_archive: Vec<u8>,
    // Instantâneo do chão por dimensão, separado da lista viva da casca.
    drop_archive: Vec<crate::drops::DroppedItem>,
    orb_archive: Vec<crate::drops::XpOrb>,
    boat_archive: Vec<crate::boat::BoatRecord>,
    horse_archive: Vec<crate::horse::HorseRecord>,
    cart_archive: Vec<crate::minecart::CartRecord>,
    cod_archive: Vec<crate::cod::CodRecord>,
    squid_archive:Vec<crate::squid::SquidRecord>,
    campfire_archive: Vec<crate::campfire::CampfireRecord>,
    pub bees:crate::bee::Colony,
    falling_archive: Vec<crate::falling_blocks::FallRecord>,
    item_frames: Vec<crate::item_frame::ItemFrame>,
    paintings: Vec<crate::painting::Painting>,
    sign_texts:HashMap<IVec3,crate::sign::SignText>,
    pub(crate) observers:crate::observer::ObserverQueue,
    ship_treasures: Vec<crate::ship_treasure::ShipTreasure>,
    // Revisões dos relights externos à fila de fluido. Uma ausência
    // tem None; reinserir nunca reutiliza a revisão do chunk anterior.
    external_light_revisions: HashMap<ChunkPos, u64>,
    next_light_revision: u64,
    mudancas: Vec<MudancaMundo>,
    mudancas_estouraram: bool,
}

impl World {
    /// Mundo principal com a seed base.
    pub fn new(seed: u64) -> Self {
        Self::new_dimension(seed, Dimension::Overworld)
    }

    /// Mundo de uma dimensão, com a seed derivada da seed base.
    pub fn new_dimension(base_seed: u64, dimension: Dimension) -> Self {
        Self {
            seed: dimension.seed_for(base_seed),
            dimension,
            registry: BlockRegistry::new(),
            restock_clock: None,
            chunks: HashMap::new(),
            lit_furnace_cells: HashMap::new(),
            end_city_plan: None,
            chorus_pending_support: HashMap::new(),
            #[cfg(feature="qa-natural-cocoa")]
            cocoa_qa:false,
            farm_archive: Vec::new(),
            drop_archive: Vec::new(),
            orb_archive: Vec::new(),
            boat_archive: Vec::new(),
            horse_archive: Vec::new(),
            cart_archive: Vec::new(),
            cod_archive: Vec::new(),
            squid_archive:Vec::new(),
            campfire_archive: Vec::new(),
            bees:Default::default(),
            falling_archive: Vec::new(),
            item_frames: Vec::new(),
            paintings: Vec::new(),
            sign_texts:HashMap::new(),
            observers:Default::default(),
            ship_treasures: Vec::new(),
            external_light_revisions: HashMap::new(),
            next_light_revision: 0,
            mudancas: Vec::new(),
            mudancas_estouraram: false,
        }
    }

    /// Liga o perfil antes da primeira geração, ou logo após reabrir
    /// um save opt-in. Chunks editados do save são autoritativos.
    pub(crate) fn has_ship_only_progression(&self) -> bool {
        self.end_city_plan.as_ref().is_some_and(|plan| plan.ship_rewards_only())
    }

    pub(crate) fn bind_end_city_plan(&mut self, plan: Arc<EndCityWorkerPlan>) -> bool {
        if self.dimension != Dimension::Final || !plan.matches_seed(self.seed) {
            return false;
        }
        if let Some(current) = &self.end_city_plan {
            return Arc::ptr_eq(current, &plan);
        }
        if self.chunks.values().any(|chunk| !chunk.edited) {
            return false;
        }
        for pos in plan.marker_chunks() {
            plan.install_markers_on_arrival(pos, self);
        }
        self.end_city_plan = Some(plan);
        true
    }

    // Só posições derivadas de edição real entram na fila, nunca todos
    // os blocos da borda. A fila fica na instância da dimensão.
    pub(crate) fn defer_chorus_support(&mut self, chunk: ChunkPos, flower: IVec3) {
        if self.chorus_pending_support.len()>=64&&!self.chorus_pending_support.contains_key(&chunk) {
            return; // Prefere esperar uma nova edição a apagar sem dados.
        }
        let list=self.chorus_pending_support.entry(chunk).or_default();
        if list.len()<64&&!list.contains(&flower) { list.push(flower); }
    }

    pub(crate) fn take_chorus_support(&mut self, at: ChunkPos) -> Vec<IVec3> {
        self.chorus_pending_support.remove(&at).unwrap_or_default()
    }

    /// Somente uma bancada pode criar esse perfil. Nenhuma chamada no
    /// launcher normal; nenhum sinal em saves ou na geração padrão.
    #[cfg(feature="qa-natural-cocoa")]
    pub(crate) fn new_cocoa_qa(seed:u64)->Self{
        let mut w=Self::new(seed);w.cocoa_qa=true;w
    }
    /// A bancada já conhece a identidade/seed do mundo recém-criado.
    /// Reabrir só pode restaurar a intenção com voxels editados
    /// autoritativos. A UI normal não chama este método.
    #[cfg(feature="qa-natural-cocoa")]
    pub(crate) fn rebind_cocoa_qa(&mut self,expected_seed:u64)->bool{
        if self.dimension!=Dimension::Overworld||self.seed!=expected_seed
            ||self.chunks.values().any(|c|!c.edited){return false;}
        self.cocoa_qa=true;true
    }
    #[cfg(feature="qa-natural-cocoa")]
    fn accept_cocoa_qa_chunk(&self,c:&Chunk)->bool{
        match c.cocoa_qa_seed{
            Some(seed)=>self.cocoa_qa&&self.dimension==Dimension::Overworld&&self.seed==seed&&c.cocoa_qa_fresh&&!c.edited&&!self.contains_chunk(c.pos),
            None=>!self.cocoa_qa||c.edited,
        }
    }
    /// Processa exclusivamente a chegada, nunca um tick/frame.
    /// Cada célula target conserva preferência ordenada até todas as
    /// opções anteriores serem resolvidas. Não escolhe por ordem do
    /// trabalhador. Edição invalida a intenção; não ressuscitamos.
    #[cfg(feature="qa-natural-cocoa")]
    fn resolve_cocoa_qa_arrival(&mut self,at:ChunkPos){
        for cp in [at,at.offset(1,0),at.offset(-1,0),at.offset(0,1),at.offset(0,-1)]{
            let Some(target)=self.chunks.get_mut(&cp)else{continue;};
            let Some(plan)=target.cocoa_qa_pending.take()else{continue;};
            if target.edited||target.cocoa_qa_seed!=Some(self.seed){continue;}
            let mut pending=Vec::new();
            let mut i=0;
            while i<plan.len(){
                let p=plan[i].0;let mut end=i+1;
                while end<plan.len()&&plan[end].0==p{end+=1;}
                if self.get_block(p)==AIR{
                    for j in i..end{
                        let (_,s)=plan[j];let q=s.support(p);
                        let sc=ChunkPos::from_world(q.x,q.z);
                        let Some(log)=self.chunks.get(&sc)else{
                            // Melhor candidato ainda não resolvido:
                            // não adiantamos um candidato concorrente.
                            pending.extend_from_slice(&plan[j..end]);break;
                        };
                        if log.edited||log.cocoa_qa_seed!=Some(self.seed)||self.get_block(q)!=crate::block::JUNGLE_LOG{continue;}
                        let (x,z)=cp.origin();
                        if let Some(target)=self.chunks.get_mut(&cp){
                            target.set(p.x-x,p.y,p.z-z,s.id());
                            // Não é edição persistente. O relight/mesh
                            // de chegada abrange os dois vizinhos.
                            self.registrar(MudancaMundo::Edicao(p));
                        }
                        break;
                    }
                }
                i=end;
            }
            if !pending.is_empty(){self.chunks.get_mut(&cp).unwrap().cocoa_qa_pending=Some(pending.into_boxed_slice());}
        }
    }

    fn register_end_city_arrival(&mut self, pos: ChunkPos) {
        if let Some(plan) = self.end_city_plan.as_ref().filter(|plan| plan.has_markers_near(pos)).cloned() {
            plan.install_markers_on_arrival(pos, self);
        }
    }

    /// Aceita resultado de geração somente se um portal/streaming ainda
    /// não trouxe o chunk: nunca sobrescreve blocos editados residentes.
    pub fn insert_generated_chunk(&mut self, chunk: Chunk) -> bool {
        #[cfg(feature="qa-natural-cocoa")]
        if !self.accept_cocoa_qa_chunk(&chunk){return false;}
        if self.contains_chunk(chunk.pos) {
            return false;
        }
        self.insert_chunk(chunk);
        true
    }

    pub fn ship_treasures(&self) -> &[crate::ship_treasure::ShipTreasure] {
        &self.ship_treasures
    }

    /// Só o gerador explícito do navio pode registrar um marcador.
    pub fn register_ship_treasure(&mut self,marker:IVec3)->bool {
        let Some(record)=crate::ship_treasure::ShipTreasure::for_marker(self,marker) else { return false; };
        if self.ship_treasures.len()>=crate::ship_treasure::MAX_SHIP_TREASURES {
            return false;
        }
        match self.ship_treasures.binary_search_by_key(&(record.at.x,record.at.y,record.at.z),|r|(r.at.x,r.at.y,r.at.z)) {
            Ok(_) => false,
            Err(i) => { self.ship_treasures.insert(i,record); true }
        }
    }

    pub(crate) fn restore_ship_treasures(&mut self, list:Vec<crate::ship_treasure::ShipTreasure>)->bool {
        if self.dimension!=Dimension::Final || list.len()>crate::ship_treasure::MAX_SHIP_TREASURES
            || !list.iter().all(|r|r.valid())
            || list.windows(2).any(|w|(w[0].at.x,w[0].at.y,w[0].at.z)>=(w[1].at.x,w[1].at.y,w[1].at.z)) {
            return false;
        }
        self.ship_treasures=list;
        true
    }

    pub(crate) fn resolve_ship_treasure(&mut self, at:IVec3) {
        if let Ok(i)=self.ship_treasures.binary_search_by_key(&(at.x,at.y,at.z),|r|(r.at.x,r.at.y,r.at.z)) {
            self.ship_treasures[i].resolved=true;
        }
    }

    pub fn sign_texts(&self)->&HashMap<IVec3,crate::sign::SignText>{&self.sign_texts}
    pub fn valid_sign_records(&self)->bool{
        self.sign_texts.len()<=crate::sign::MAX_SIGNS&&self.sign_texts.iter().all(|(p,t)|
            self.is_resident(*p)&&crate::sign::SignPose::from_id(self.get_block(*p)).is_some()&&t.valid())
    }
    pub fn place_sign(&mut self,at:IVec3,pose:crate::sign::SignPose)->bool{
        if self.sign_texts.len()>=crate::sign::MAX_SIGNS||!self.is_resident(at)||!self.get_block(at).is_air()||!pose.supported(self,at){return false;}
        self.set_block(at,pose.id());true
    }
    pub fn set_sign_text(&mut self,at:IVec3,id:BlockId,side:usize,text:[String;4])->bool{
        if side>1||self.get_block(at)!=id||crate::sign::SignPose::from_id(id).is_none()
            ||!text.iter().all(|s|crate::sign::valid_line(s)){return false;}
        if let Some(sign)=self.sign_texts.get_mut(&at){sign.sides[side]=text;true}else{false}
    }
    pub(crate) fn restore_sign_texts(&mut self,texts:HashMap<IVec3,crate::sign::SignText>)->bool{
        if texts.len()>crate::sign::MAX_SIGNS||texts.iter().any(|(p,t)|
            !self.is_resident(*p)||crate::sign::SignPose::from_id(self.get_block(*p)).is_none()||!t.valid()){return false;}
        self.sign_texts=texts;true
    }
    pub fn unsupported_signs(&self,edited:Option<IVec3>)->Vec<IVec3>{
        self.sign_texts.keys().copied().filter(|p|{
            let Some(pose)=crate::sign::SignPose::from_id(self.get_block(*p))else{return false;};
            !edited.is_some_and(|e|e!=pose.support(*p))&&self.is_resident(pose.support(*p))&&!pose.supported(self,*p)
        }).collect()
    }
    pub fn paintings(&self)->&[crate::painting::Painting]{&self.paintings}
    pub fn place_painting(&mut self,p:crate::painting::Painting)->bool{
        if self.paintings.len()>=crate::painting::MAX_PAINTINGS||!p.supported(self)
            ||self.paintings.iter().any(|q|q.bounds().intersects(p.bounds()))
            ||self.item_frames.iter().any(|f|f.state!=crate::item_frame::FrameState::Removed&&f.bounds().intersects(p.bounds())){return false;}
        self.paintings.push(p);true
    }
    pub(crate) fn restore_paintings(&mut self,mut rows:Vec<crate::painting::Painting>)->bool{
        if rows.len()>crate::painting::MAX_PAINTINGS{return false;}
        let mut accepted:Vec<crate::painting::Painting>=Vec::with_capacity(rows.len());
        rows.sort_by_key(|p|(p.at.x,p.at.y,p.at.z,p.facing));
        for p in rows{
            if !p.valid()||p.all_resident(self)&&!p.supported(self)
                ||accepted.iter().any(|q|q.bounds().intersects(p.bounds()))
                ||self.item_frames.iter().any(|f|f.state!=crate::item_frame::FrameState::Removed&&f.bounds().intersects(p.bounds())){return false;}
            accepted.push(p);
        }
        self.paintings=accepted;true
    }
    pub fn remove_painting(&mut self,p:&crate::painting::Painting)->Option<crate::painting::Painting>{
        let i=self.paintings.iter().position(|q|q==p)?;
        Some(self.paintings.remove(i))
    }
    pub fn prune_paintings(&mut self)->Vec<crate::painting::Painting>{
        let mut lost=Vec::new();let mut i=0;
        while i<self.paintings.len(){
            if self.paintings[i].all_resident(self)&&!self.paintings[i].supported(self){
                lost.push(self.paintings.remove(i));
            }else{i+=1;}
        }
        lost
    }
    pub fn item_frames(&self) -> &[crate::item_frame::ItemFrame] {
        &self.item_frames
    }
    /// Aplica a variante do envelope v54 a um único registro FRM2.
    /// Recusa marcadores do navio, duplicações e identidades ausentes.
    pub(crate) fn restore_glow_frame(&mut self,at:IVec3,facing:u8)->bool{
        if let Some(f)=self.item_frames.iter_mut().find(|f|f.at==at&&f.facing==facing&&!f.ship_marker&&!f.glow){
            f.glow=true;return true;
        }
        false
    }

    /// Marcador do navio: nunca recria loot após retirar ou quebrar.
    pub fn register_ship_frame(&mut self, frame: crate::item_frame::ItemFrame) -> bool {
        use crate::item_frame::{FrameState,MAX_FRAMES};
        if self.dimension != Dimension::Final || !frame.valid() || !frame.ship_marker
            || frame.state != FrameState::Elytra || self.item_frames.len() >= MAX_FRAMES
            || !frame.is_supported(self)
            || self.paintings.iter().any(|p|p.bounds().intersects(frame.bounds()))
            || self.item_frames.iter().any(|f| f.ship_marker&&f.at==frame.at
                || f.state!=FrameState::Removed&&f.bounds().intersects(frame.bounds())) {
            return false;
        }
        self.item_frames.push(frame);
        true
    }

    pub fn place_item_frame(&mut self, frame:crate::item_frame::ItemFrame)->bool {
        use crate::item_frame::{FrameState,MAX_FRAMES};
        if frame.ship_marker || frame.state!=FrameState::Empty || !frame.valid()
            || self.item_frames.len()>=MAX_FRAMES || !frame.is_supported(self)
            || self.paintings.iter().any(|p|p.bounds().intersects(frame.bounds()))
            || self.item_frames.iter().any(|f|f.state!=FrameState::Removed&&f.bounds().intersects(frame.bounds())){
            return false;
        }
        self.item_frames.push(frame);
        true
    }

    pub(crate) fn restore_item_frames(&mut self, frames: Vec<crate::item_frame::ItemFrame>) -> bool {
        use crate::item_frame::{MAX_FRAMES,FrameState};
        let mut active=std::collections::HashSet::new();
        let mut ship_markers=std::collections::HashSet::new();
        let registry=crate::item::ItemRegistry::new();
        if frames.len()>MAX_FRAMES || !frames.iter().all(|f|f.valid()
            && (!f.ship_marker || self.dimension==Dimension::Final&&ship_markers.insert(f.at))
            && (f.state==FrameState::Removed || active.insert((f.at,f.facing)))
            && f.content.is_none_or(|stack|crate::item::persistable_stack(stack,&registry))) {
            return false;
        }
        // Molduras na mesma célula só podem ocupar faces sem interseção.
        let mut per_cell:std::collections::HashMap<IVec3,Vec<crate::item_frame::ItemFrame>>=std::collections::HashMap::new();
        for &frame in &frames {
            if frame.state==FrameState::Removed {continue;}
            let cell=per_cell.entry(frame.at).or_default();
            if cell.iter().any(|f|f.bounds().intersects(frame.bounds())) {return false;}
            cell.push(frame);
        }
        self.item_frames=frames;
        true
    }

    fn frame_index(&self, frame:crate::item_frame::ItemFrame)->Option<usize> {
        self.item_frames.iter().position(|&f|f==frame && f.state!=crate::item_frame::FrameState::Removed && f.is_supported(self))
    }

    pub fn insert_frame_item(&mut self, frame:crate::item_frame::ItemFrame, mut stack:crate::item::ItemStack, items:&crate::item::ItemRegistry)->bool {
        use crate::item_frame::FrameState;
        if frame.state!=FrameState::Empty || stack.count==0 || stack.shulker_box.is_some(){return false;}
        stack.count=1;
        if !crate::item::persistable_stack(stack,items){return false;}
        let Some(index)=self.frame_index(frame) else {return false;};
        self.item_frames[index].state=FrameState::Displayed;
        self.item_frames[index].content=Some(stack);
        true
    }

    pub fn rotate_frame_item(&mut self,frame:crate::item_frame::ItemFrame)->bool {
        if !frame.occupied(){return false;}
        let Some(index)=self.frame_index(frame) else {return false;};
        self.item_frames[index].rotation=(frame.rotation+1)%8;
        true
    }

    // Retorno consistente: snapshot anterior ao golpe. Se cheio, retira
    // só conteúdo; se vazio, remove entidade mas conserva tombstone navio.
    pub fn attack_item_frame(&mut self,frame:crate::item_frame::ItemFrame)->Option<crate::item_frame::ItemFrame>{
        self.damage_item_frame(frame,false)
    }

    /// Golpes não explosivos retiram apenas o conteúdo; a explosão
    /// remove a entidade, mesmo quando o bloco de apoio segue intacto.
    pub fn damage_item_frame(&mut self,frame:crate::item_frame::ItemFrame,explosive:bool)->Option<crate::item_frame::ItemFrame>{
        use crate::item_frame::FrameState;
        let index=self.frame_index(frame)?;
        if frame.occupied()&&!explosive {self.item_frames[index].clear_content();}
        else if frame.ship_marker{
            self.item_frames[index].clear_content();
            self.item_frames[index].state=FrameState::Removed;
        }else{self.item_frames.remove(index);}
        Some(frame)
    }

    /// Mesmo AABB usado pelo golpe manual, sem descartar a colisão
    /// lateral da flecha. O chamador limita o segmento ao primeiro bloco.
    pub fn projectile_frame_hit(&self,origin:Vec3,dir:Vec3,reach:f32)->Option<(crate::item_frame::ItemFrame,f32)>{
        self.item_frames.iter().copied()
            .filter(|f|f.state!=crate::item_frame::FrameState::Removed)
            .filter_map(|f|crate::endgame::ray_hit_aabb(f.bounds(),origin,dir,reach).map(|d|(f,d)))
            .filter(|(f,_)|f.is_supported(self))
            .min_by(|a,b|a.1.total_cmp(&b.1))
    }

    pub fn projectile_hanging_hit(&self,origin:Vec3,dir:Vec3,reach:f32)->Option<(crate::painting::HangingTarget,f32)>{
        use crate::painting::HangingTarget;
        let frame=self.projectile_frame_hit(origin,dir,reach).map(|(f,d)|(HangingTarget::Frame(f),d));
        let max=frame.map_or(reach,|(_,d)|d);
        self.paintings.iter().enumerate().filter_map(|(i,p)|p.hit(origin,dir,max).map(|d|(i,p,d)))
            .filter(|(_,p,d)|p.supported(self)&&(frame.is_none()||*d<max))
            .min_by(|a,b|a.2.total_cmp(&b.2)).map(|(i,_,d)|(HangingTarget::Painting(i),d)).or(frame)
    }
    pub fn explode_paintings(&mut self,center:Vec3,reach:f32,covered:bool)->Vec<crate::painting::Painting>{
        if !reach.is_finite()||reach<=0.{return Vec::new();}
        let reached:Vec<_>=self.paintings.iter().filter(|p|p.supported(self)&&(p.center()-center).length()<=reach)
            .filter(|p|!covered||[-0.25,0.,0.25].into_iter().any(|y|{
                let ray=p.center()+Vec3::new(0.,y,0.)-center;
                crate::raycast::raycast_solid(self,center,ray,ray.length()).is_none()
            })).cloned().collect();
        reached.iter().filter_map(|p|self.remove_painting(p)).collect()
    }

    /// Dano direto da explosão, independente da destruição das células.
    /// Cada snapshot é removido uma vez, inclusive o marcador do navio.
    pub fn explode_item_frames(&mut self,center:Vec3,reach:f32,covered:bool)->Vec<crate::item_frame::ItemFrame>{
        if !reach.is_finite()||reach<=0. {return Vec::new();}
        let reached:Vec<_>=self.item_frames.iter().copied()
            .filter(|f|f.state!=crate::item_frame::FrameState::Removed
                && (f.center()-center).length()<=reach && f.is_supported(self))
            .filter(|f|{
                // O creeper do jogo usa três amostras de visibilidade.
                // Mantém a mesma política, mas dentro da caixa fina
                // da entidade; TNT/cristal/wither mantêm raio puro.
                if !covered{return true;}
                let (_,up)=f.plane();
                [-0.25,0.,0.25].into_iter().any(|offset|{
                    let p=f.center()+up*offset;let ray=p-center;
                    crate::raycast::raycast_solid(self,center,ray,ray.length()).is_none()
                })
            }).collect();
        reached.into_iter().filter_map(|f|self.damage_item_frame(f,true)).collect()
    }

    pub fn take_frame_elytra(&mut self, at: IVec3) -> bool {
        use crate::item_frame::FrameState;
        let Some(frame)=self.item_frames.iter().find(|f|f.at==at&&f.state==FrameState::Elytra).copied() else {return false;};
        self.attack_item_frame(frame).is_some()
    }

    /// Uma edição explícita derruba a moldura. Chunk ausente não mata
    /// a entidade; a perda de apoio é avaliada com ambos residentes.
    pub fn update_frames_at_edit(&mut self, at: IVec3) -> Vec<crate::item_frame::ItemFrame> {
        self.prune_item_frames(Some(at))
    }

    pub fn prune_item_frames(&mut self, edited:Option<IVec3>)->Vec<crate::item_frame::ItemFrame>{
        use crate::item_frame::FrameState;
        let mut lost=Vec::new();
        let mut i=0;
        while i<self.item_frames.len(){
            let f=self.item_frames[i];
            if f.state==FrameState::Removed || edited.is_some_and(|at|f.at!=at&&f.support()!=at
                &&f.at+IVec3::new(0,-1,0)!=at)
                || !self.is_resident(f.at)||!self.is_resident(f.support())||f.is_supported(self){
                i+=1;continue;
            }
            lost.push(f);
            if f.ship_marker{
                self.item_frames[i].clear_content();
                self.item_frames[i].state=FrameState::Removed;
                i+=1;
            }else{self.item_frames.remove(i);}
        }
        lost
    }

    pub fn frame_analog_facing(&self,at:IVec3,facing:u8)->Option<u8>{
        if !self.is_resident(at){return None;}
        let mut hit=None;
        for &frame in &self.item_frames {
            if frame.at!=at||frame.facing!=facing||frame.state==crate::item_frame::FrameState::Removed||!frame.is_supported(self){continue;}
            if hit.is_some(){return None;}
            hit=Some(frame.analog_signal());
        }
        hit
    }

    pub fn falling_records(&self)->&[crate::falling_blocks::FallRecord] {&self.falling_archive}

    pub fn set_falling_records(&mut self,records:&[crate::falling_blocks::FallRecord])->bool {
        use crate::falling_blocks::FallRecord;
        if !crate::falling_blocks::validate_fall_records(records)
            || records.iter().any(|r|matches!(r,FallRecord::Flying{..})
                && self.chunk(r.chunk()).is_none_or(|c|!c.edited))
        {
            return false;
        }
        self.falling_archive.clear();
        self.falling_archive.extend_from_slice(records);
        true
    }

    pub fn take_falling_records(&mut self)->Vec<crate::falling_blocks::FallRecord> {
        std::mem::take(&mut self.falling_archive)
    }

    /// Substitui o instantâneo inteiro (nunca parcialmente).
    pub fn set_drop_records(
        &mut self,
        records: &[crate::drops::DroppedItem],
        registry: &crate::item::ItemRegistry,
    ) -> Result<(), crate::drops::DropArchiveError> {
        crate::drops::validate_archive(records, registry)?;
        self.drop_archive.clear();
        self.drop_archive.extend_from_slice(records);
        Ok(())
    }

    pub fn drop_records(&self) -> &[crate::drops::DroppedItem] {
        &self.drop_archive
    }

    /// Transferência do save ao jogo vivo; chamar só uma vez no load.
    pub fn take_drop_records(&mut self) -> Vec<crate::drops::DroppedItem> {
        std::mem::take(&mut self.drop_archive)
    }

    /// Substitui o instantâneo dos orbes somente após toda a validação.
    pub fn set_orb_records(
        &mut self,
        records: &[crate::drops::XpOrb],
    ) -> Result<(), crate::drops::DropArchiveError> {
        crate::drops::validate_orb_archive(records)?;
        self.orb_archive.clear();
        self.orb_archive.extend_from_slice(records);
        Ok(())
    }

    pub fn orb_records(&self) -> &[crate::drops::XpOrb] {
        &self.orb_archive
    }

    /// Transferência dos orbes reconstruídos para a simulação viva.
    pub fn take_orb_records(&mut self) -> Vec<crate::drops::XpOrb> {
        std::mem::take(&mut self.orb_archive)
    }

    pub fn set_boat_records(
        &mut self, records: &[crate::boat::BoatRecord],
    ) -> Result<(), crate::boat::BoatArchiveError> {
        crate::boat::validate_records(records)?;
        self.boat_archive.clear();
        self.boat_archive.extend_from_slice(records);
        Ok(())
    }

    pub fn boat_records(&self) -> &[crate::boat::BoatRecord] {
        &self.boat_archive
    }

    pub fn take_boat_records(&mut self) -> Vec<crate::boat::BoatRecord> {
        std::mem::take(&mut self.boat_archive)
    }

    pub fn set_horse_records(&mut self, rows: &[crate::horse::HorseRecord]) -> bool {
        if !crate::horse::validate_records(rows) { return false; }
        self.horse_archive.clear();
        self.horse_archive.extend_from_slice(rows);
        true
    }

    pub fn horse_records(&self) -> &[crate::horse::HorseRecord] { &self.horse_archive }

    pub fn take_horse_records(&mut self) -> Vec<crate::horse::HorseRecord> {
        std::mem::take(&mut self.horse_archive)
    }

    pub fn set_cart_records(&mut self, rows: &[crate::minecart::CartRecord]) -> bool {
        if !crate::minecart::validate_records(rows) { return false; }
        self.cart_archive.clear();
        self.cart_archive.extend_from_slice(rows);
        true
    }

    pub fn cart_records(&self) -> &[crate::minecart::CartRecord] {
        &self.cart_archive
    }

    pub fn take_cart_records(&mut self) -> Vec<crate::minecart::CartRecord> {
        std::mem::take(&mut self.cart_archive)
    }

    pub fn set_squid_records(&mut self,rows:&[crate::squid::SquidRecord])->bool{
        if !crate::squid::validate(rows){return false;}
        self.squid_archive=rows.to_vec();true
    }
    pub fn squid_records(&self)->&[crate::squid::SquidRecord]{&self.squid_archive}
    pub fn take_squid_records(&mut self)->Vec<crate::squid::SquidRecord>{std::mem::take(&mut self.squid_archive)}

    pub fn set_cod_records(&mut self, rows:&[crate::cod::CodRecord])->bool {
        if !crate::cod::validate_records(rows) {return false;}
        self.cod_archive.clear();
        self.cod_archive.extend_from_slice(rows);
        true
    }
    pub fn cod_records(&self)->&[crate::cod::CodRecord] {&self.cod_archive}
    pub fn take_cod_records(&mut self)->Vec<crate::cod::CodRecord> {std::mem::take(&mut self.cod_archive)}

    pub fn set_campfire_records(
        &mut self, rows:&[crate::campfire::CampfireRecord], registry:&crate::item::ItemRegistry,
    )->bool{
        if !crate::campfire::validate_records(rows,registry){return false;}
        self.campfire_archive.clear();
        self.campfire_archive.extend_from_slice(rows);
        true
    }

    pub fn campfire_records(&self)->&[crate::campfire::CampfireRecord]{
        &self.campfire_archive
    }

    pub fn take_campfire_records(&mut self)->Vec<crate::campfire::CampfireRecord>{
        std::mem::take(&mut self.campfire_archive)
    }

    pub fn set_farm_records(&mut self, records: &[crate::farm_save::FarmRecord])
        -> Result<(), crate::farm_save::FarmCodecError> {
        self.farm_archive = crate::farm_save::encode(records)?;
        Ok(())
    }

    pub fn farm_records(&self) -> Vec<crate::farm_save::FarmRecord> {
        if self.farm_archive.is_empty() { return Vec::new(); }
        crate::farm_save::decode(&self.farm_archive)
            .expect("arquivo de curral previamente validado").0
    }

    pub(crate) fn farm_archive(&self) -> &[u8] {
        &self.farm_archive
    }

    pub fn chunk_count(&self) -> usize {
        self.chunks.len()
    }

    pub fn chunk(&self, pos: ChunkPos) -> Option<&Chunk> {
        self.chunks.get(&pos)
    }

    /// Progresso volátil de reabertura; não invalida luz, geometria
    /// ou o estado editado do chunk.
    pub(crate) fn advance_reopened_flow(&mut self, pos: ChunkPos, cursor: Option<u16>) -> bool {
        let Some(c) = self.chunks.get_mut(&pos) else { return false; };
        if let Some(cursor) = cursor {
            c.reopened_flow_cursor = cursor;
        } else {
            c.reopened_flow_mask &= c.reopened_flow_mask.wrapping_sub(1);
            c.reopened_flow_cursor = 0;
        }
        c.reopened_flow_mask != 0
    }

    pub(crate) fn restore_aquifer_column(&mut self, pos: ChunkPos, column: u8, mask: u128) -> bool {
        self.chunks.get_mut(&pos).is_some_and(|chunk| chunk.edited && chunk.restore_aquifer_column(column, mask))
    }

    pub(crate) fn restore_river_surface(&mut self, pos: ChunkPos, column: u8, code: u16) -> bool {
        let x = i32::from(column % 16);
        let z = i32::from(column / 16);
        let y = i32::from(code >> 4);
        let direction = (code & 15) as u8;
        let Some(chunk) = self.chunks.get_mut(&pos) else { return false };
        if y <= crate::geography::SEA_LEVEL
            || !(1..=8).contains(&direction)
            || !crate::block::is_water(chunk.get(x,y,z))
            || chunk.river_surface_current(x,y,z) != 0 {
            return false;
        }
        chunk.mark_river_surface(x,y,z,direction);
        true
    }

    /// O chunk desta posição está residente? `get_block` devolve AIR
    /// para chunk ausente — quem não pode confundir ausência com ar
    /// (fluido na fronteira, malha da borda) pergunta aqui antes.
    pub fn is_resident(&self, p: IVec3) -> bool {
        (0..WORLD_HEIGHT).contains(&p.y)
            && self.chunks.contains_key(&ChunkPos::from_world(p.x, p.z))
    }

    pub fn chunks(&self) -> impl Iterator<Item = &Chunk> {
        self.chunks.values()
    }

    /// Constrói apenas o estado de blocos para a bancada de nascentes.
    /// Nunca salvar, renderizar ou inserir seus chunks num mundo vivo
    /// sem reconstruir a iluminação. A fila de fluido só lê blocos.
    #[cfg(feature = "qa-spring-probe")]
    #[doc(hidden)]
    pub fn spring_probe_from_chunks(seed: u64, chunks: Vec<Chunk>) -> Self {
        let mut world = Self::new(seed);
        world.chunks.extend(chunks.into_iter().map(|c| (c.pos, c)));
        world
    }

    pub fn insert_chunk(&mut self, chunk: Chunk) {
        #[cfg(feature="qa-natural-cocoa")]
        if !self.accept_cocoa_qa_chunk(&chunk){return;}
        #[cfg(feature="qa-natural-cocoa")]
        let chunk={let mut chunk=chunk;chunk.cocoa_qa_fresh=false;chunk};
        let pos = chunk.pos;
        self.replace_observer_chunk(&chunk);
        self.chunks.insert(pos, chunk);
        #[cfg(feature="qa-natural-cocoa")]
        if self.cocoa_qa{self.resolve_cocoa_qa_arrival(pos);}
        // A luz atravessa a borda: o chunk novo e os vizinhos recalculam.
        self.relight_area(pos);
        self.register_end_city_arrival(pos);
    }

    /// Insere vários chunks de uma vez com um único relight da união das
    /// áreas. Inserir um a um relightava os mesmos vizinhos repetidos
    /// (4 chunks vizinhos = 20 relights de chunk; em lote, ~8).
    pub fn insert_chunks_batch(&mut self, chunks: Vec<Chunk>) {
        let mut positions: Vec<ChunkPos> = Vec::new();
        for chunk in chunks {
            #[cfg(feature="qa-natural-cocoa")]
            if !self.accept_cocoa_qa_chunk(&chunk){continue;}
            #[cfg(feature="qa-natural-cocoa")]
            let chunk={let mut chunk=chunk;chunk.cocoa_qa_fresh=false;chunk};
            let pos = chunk.pos;
            self.replace_observer_chunk(&chunk);
            self.chunks.insert(pos, chunk);
            for p in [
                pos,
                pos.offset(1, 0),
                pos.offset(-1, 0),
                pos.offset(0, 1),
                pos.offset(0, -1),
            ] {
                if !positions.contains(&p) {
                    positions.push(p);
                }
            }
        }
        #[cfg(feature="qa-natural-cocoa")]
        if self.cocoa_qa{
            for &pos in &positions{if self.contains_chunk(pos){self.resolve_cocoa_qa_arrival(pos);}}
        }
        self.relight_positions(&positions);
        if self.end_city_plan.is_some() {
            for pos in positions { self.register_end_city_arrival(pos); }
        }
    }

    /// Recalcula a luz de um chunk (se existir), semeando das bordas dos
    /// vizinhos já carregados. Vizinho ausente não semeia nada.
    pub fn relight_chunk(&mut self, pos: ChunkPos) {
        if self.chunks.contains_key(&pos) {
            self.bump_external_light_revision(pos);
            self.relight_chunk_inner(pos, None, None);
        }
    }

    pub(crate) fn external_light_revision(&self, pos: ChunkPos) -> Option<u64> {
        self.chunks.contains_key(&pos).then(|| {
            self.external_light_revisions.get(&pos).copied().unwrap_or(0)
        })
    }

    pub(crate) fn bump_external_light_revision(&mut self, pos: ChunkPos) {
        self.next_light_revision += 1;
        self.external_light_revisions.insert(pos, self.next_light_revision);
    }

    /// Fase 1 do relight orçado de um grupo (fluido): recalcula o chunk
    /// semeando só de fora do grupo e devolve o resultado em rascunho,
    /// **sem tocar a luz visível** — a fase 1 é mais escura por
    /// construção (vizinho do grupo não semeia), e expô-la por vários
    /// frames escureceria a tela enquanto o orçamento drena. Quem
    /// chama guarda o rascunho e aplica na fase 2.
    pub fn relight_chunk_phase1(
        &self,
        pos: ChunkPos,
        group: &HashSet<ChunkPos>,
    ) -> Option<(Vec<u8>, Vec<u8>)> {
        let chunk = self.chunks.get(&pos)?;
        let ambient = self.dimension.ambient_sky_light();
        Some(light::draft_chunk_light(
            chunk, self.relight_border(pos, Some(group), None, ambient), ambient,
        ))
    }

    /// Fase 2 do relight orçado: recalcula o chunk semeando das bordas
    /// com os rascunhos da fase 1 dos vizinhos do grupo (e da luz atual
    /// fora dele) e grava o resultado final na luz visível. Semear da
    /// fase 1 basta: luz legítima de dentro do grupo já está no
    /// rascunho do vizinho, e luz fantasma foi apagada lá.
    pub fn relight_chunk_phase2(
        &mut self,
        pos: ChunkPos,
        phase1: &HashMap<ChunkPos, (Vec<u8>, Vec<u8>)>,
    ) {
        self.relight_chunk_inner(pos, None, Some(FirstPass::Complete(phase1)));
    }

    /// Mesma fase 2 com comparação exata antes de publicar. Reusa
    /// os canais descartados pelo chunk, ou o rascunho se nada mudou.
    pub(crate) fn relight_chunk_phase2_compare(
        &mut self,
        pos: ChunkPos,
        phase1: &HashMap<ChunkPos, (Vec<u8>, Vec<u8>)>,
        draft: &mut (Vec<u8>, Vec<u8>),
    ) -> bool {
        let Some(chunk) = self.chunks.get(&pos) else { return true; };
        let ambient = self.dimension.ambient_sky_light();
        light::recompute_draft(chunk, draft, self.relight_border(pos, None, Some(FirstPass::Complete(phase1)), ambient), ambient);
        if chunk.sky_light() == draft.0 && chunk.block_light() == draft.1 {
            return false;
        }
        self.chunks.get_mut(&pos).expect("chunk residente").exchange_light(draft);
        true
    }

    pub(crate) fn external_light_epoch(&self) -> u64 {
        self.next_light_revision
    }

    fn relight_chunk_inner(
        &mut self,
        pos: ChunkPos,
        excluded: Option<&HashSet<ChunkPos>>,
        phase1: Option<FirstPass<'_>>,
    ) {
        let Some(mut chunk) = self.chunks.remove(&pos) else { return };
        let ambient = self.dimension.ambient_sky_light();
        light::compute_chunk_light_ambient(
            &mut chunk, &self.registry,
            self.relight_border(pos, excluded, phase1, ambient), ambient,
        );
        self.chunks.insert(pos, chunk);
    }

    fn relight_border<'a>(
        &'a self,
        pos: ChunkPos,
        excluded: Option<&HashSet<ChunkPos>>,
        phase1: Option<FirstPass<'a>>,
        ambient: Option<u8>,
    ) -> impl Fn(IVec3) -> (BlockId, u8, u8) + 'a {
        // Vizinhos resolvidos uma vez: a borda chama a closure ~15 mil
        // vezes por chunk e lookup de HashMap por chamada era a maior
        // parte do custo do relight (unidade indivisível do orçamento).
        // Direções: 0=+X, 1=-X, 2=+Z, 3=-Z.
        let dirs = LIGHT_SIDES;
        let neighbors: [Option<&Chunk>; 4] =
            dirs.map(|(dx, dz)| self.chunks.get(&pos.offset(dx, dz)));
        let neighbor_excluded: [bool; 4] = dirs.map(|(dx, dz)| {
            excluded.is_some_and(|g| g.contains(&pos.offset(dx, dz)))
        });
        let drafts: [BorderDraft<'_>; 4] = std::array::from_fn(|d| {
            let (dx, dz) = dirs[d];
            let neighbor = pos.offset(dx, dz);
            match phase1 {
                Some(FirstPass::Complete(map)) => map.get(&neighbor)
                    .map_or(BorderDraft::Live, BorderDraft::Complete),
                Some(FirstPass::Borders(map)) => map.get(&neighbor)
                    .map_or(BorderDraft::Live, |faces| BorderDraft::Face(&faces[d])),
                None => BorderDraft::Live,
            }
        });
        move |p| {
            if !(0..WORLD_HEIGHT).contains(&p.y) {
                return (AIR, 0, 0);
            }
            let cp = ChunkPos::from_world(p.x, p.z);
            let dir = match (cp.x - pos.x, cp.z - pos.z) {
                (1, 0) => 0,
                (-1, 0) => 1,
                (0, 1) => 2,
                (0, -1) => 3,
                // Próprio chunk (camadas extremas) ou diagonal: sem
                // semente, como quando o chunk está fora do mapa.
                _ => return (AIR, ambient.unwrap_or(0), 0),
            };
            if neighbor_excluded[dir] {
                return (AIR, ambient.unwrap_or(0), 0);
            }
            match neighbors[dir] {
                Some(c) => {
                    let (lx, lz) = (p.x.rem_euclid(CHUNK_SIZE), p.z.rem_euclid(CHUNK_SIZE));
                    let (sky, block) = match drafts[dir] {
                        BorderDraft::Complete((sky_arr, block_arr)) => {
                            let i = (p.y * CHUNK_SIZE * CHUNK_SIZE + lz * CHUNK_SIZE + lx)
                                as usize;
                            (sky_arr[i], block_arr[i])
                        }
                        BorderDraft::Face(face) => {
                            let t = if dir < 2 { lz } else { lx };
                            face[(p.y * CHUNK_SIZE + t) as usize]
                        }
                        BorderDraft::Live => c.light(lx, p.y, lz),
                    };
                    (c.get(lx, p.y, lz), sky, block)
                }
                None => (AIR, ambient.unwrap_or(0), 0),
            }
        }
    }

    /// Recalcula a luz de um conjunto de chunks em duas fases.
    ///
    /// Fase 1: cada chunk recalcula semeando **só** de fora do conjunto.
    /// É o que apaga luz fantasma: se a tocha da borda foi removida, o
    /// vizinho não pode semear da luz antiga que ele mesmo tinha recebido
    /// dela (senão os dois chunks ficam se realimentando para sempre).
    /// Fase 2: recalcula de novo já semeando dos vizinhos atualizados,
    /// para a luz legítima atravessar a borda dentro do conjunto.
    pub fn relight_positions(&mut self, positions: &[ChunkPos]) {
        let mut set: Vec<ChunkPos> = Vec::new();
        for &pos in positions {
            if self.chunks.contains_key(&pos) && !set.contains(&pos) {
                set.push(pos);
            }
        }
        let group: HashSet<ChunkPos> = set.iter().copied().collect();
        let mut phase1 = HashMap::new();
        for &pos in &set {
            self.bump_external_light_revision(pos);
            self.relight_chunk_inner(pos, Some(&group), None);
            if let Some(chunk) = self.chunks.get(&pos) {
                phase1.insert(pos, light_faces(chunk, &group));
            }
        }
        for pos in set {
            self.relight_chunk_inner(pos, None, Some(FirstPass::Borders(&phase1)));
        }
    }

    /// Recalcula a luz de um chunk e dos 4 vizinhos laterais.
    pub fn relight_area(&mut self, center: ChunkPos) {
        self.relight_positions(&[
            center,
            center.offset(1, 0),
            center.offset(-1, 0),
            center.offset(0, 1),
            center.offset(0, -1),
        ]);
    }

    /// Luz (céu, bloco) numa coordenada de mundo. Chunk não carregado
    /// responde céu aberto (15, 0): a borda do mundo ativo fica atrás da
    /// névoa, e preto seria muito mais visível que claro.
    pub fn get_light(&self, p: IVec3) -> (u8, u8) {
        if p.y >= WORLD_HEIGHT {
            return (self.dimension.ambient_sky_light().unwrap_or(15), 0);
        }
        if p.y < 0 {
            return (0, 0);
        }
        let cp = ChunkPos::from_world(p.x, p.z);
        match self.chunks.get(&cp) {
            Some(c) => c.light(p.x.rem_euclid(CHUNK_SIZE), p.y, p.z.rem_euclid(CHUNK_SIZE)),
            None => (self.dimension.ambient_sky_light().unwrap_or(15), 0),
        }
    }

    pub fn remove_chunk(&mut self, pos: ChunkPos) -> Option<Chunk> {
        let removido = self.chunks.remove(&pos);
        if removido.is_some() {
            self.next_light_revision += 1;
            self.external_light_revisions.remove(&pos);
            if !self.observers.is_empty() {
                if let Some(c)=&removido {for (p,_) in crate::observer::positions(c){self.observers.remove(p);}}
            }
            self.registrar(MudancaMundo::ChunkDescarregado(pos));
        }
        removido
    }

    fn registrar(&mut self, mudanca: MudancaMundo) {
        if self.mudancas.len() >= MAX_MUDANCAS {
            self.mudancas_estouraram = true;
            return;
        }
        self.mudancas.push(mudanca);
    }

    /// Drena as mudanças desde a última drenagem. O `bool` avisa
    /// estouro do registro: nesse caso as âncoras derivadas devem
    /// ser descartadas inteiras, não invalidadas por entrada.
    pub fn drenar_mudancas(&mut self) -> (Vec<MudancaMundo>, bool) {
        let estourou = self.mudancas_estouraram;
        self.mudancas_estouraram = false;
        (std::mem::take(&mut self.mudancas), estourou)
    }

    pub fn contains_chunk(&self, pos: ChunkPos) -> bool {
        self.chunks.contains_key(&pos)
    }

    pub fn chunk_positions(&self) -> Vec<ChunkPos> {
        self.chunks.keys().copied().collect()
    }

    /// Garante que o chunk existe, gerando o terreno se for novo.
    pub fn ensure_chunk(&mut self, pos: ChunkPos) -> &mut Chunk {
        if !self.chunks.contains_key(&pos) {
            #[cfg(feature="qa-natural-cocoa")]
            let chunk=if self.cocoa_qa&&self.dimension==Dimension::Overworld{crate::generation::generate_chunk_cocoa_qa(self.seed,pos)}else{
                EndCityWorkerPlan::generate_for(self.end_city_plan.as_deref(),self.dimension,self.seed,pos)
            };
            #[cfg(not(feature="qa-natural-cocoa"))]
            let chunk=EndCityWorkerPlan::generate_for(self.end_city_plan.as_deref(),self.dimension,self.seed,pos);
            self.insert_chunk(chunk);
        }
        self.chunks.get_mut(&pos).expect("chunk recém-inserido")
    }

    /// Gera uma área quadrada de chunks ao redor de um centro (em chunks).
    pub fn generate_area(&mut self, center: ChunkPos, radius: i32) {
        for dz in -radius..=radius {
            for dx in -radius..=radius {
                self.ensure_chunk(ChunkPos::new(center.x + dx, center.z + dz));
            }
        }
    }

    pub fn get_block(&self, p: IVec3) -> BlockId {
        if !(0..WORLD_HEIGHT).contains(&p.y) {
            return AIR;
        }
        let cp = ChunkPos::from_world(p.x, p.z);
        match self.chunks.get(&cp) {
            Some(c) => c.get(
                p.x.rem_euclid(CHUNK_SIZE),
                p.y,
                p.z.rem_euclid(CHUNK_SIZE),
            ),
            None => AIR,
        }
    }

    fn observer_edit(&mut self,p:IVec3,old:BlockId,id:BlockId) {
        use crate::observer as o;
        let before=o::state(old);
        let after=o::state(id);
        if old==crate::block::BREWING_STAND{self.observers.brewing_edits.remove(&p);}
        // Mudanças de saída avisam também os receptores de um cubo
        // conduzido, inclusive quando quebramos o observador ligado.
        if before!=after{
            if let Some(s)=before.filter(|s|s.powered){self.observers.dirty_outputs.insert(p+o::offset(s.facing^1));}
            if let Some(s)=after.filter(|s|s.powered){self.observers.dirty_outputs.insert(p+o::offset(s.facing^1));}
        }
        if before.map(|s|s.facing)!=after.map(|s|s.facing){
            if before.is_some(){self.observers.remove(p);}
            if let Some(s)=after{
                self.observers.insert(p,s.facing);
                if s.powered{self.observers.schedule(p);}
            }
        }
        // Early out is constant when there are no observers at all.
        self.observer_sensor_edit(p);
    }

    fn observer_sensor_edit(&mut self,p:IVec3){
        use crate::observer as o;
        if self.observers.is_empty(){return;}
        let mut watched=self.observers.watched_faces(p);
        while watched!=0{
            let face=watched.trailing_zeros()as u8;watched&=watched-1;
            let candidate=p+o::offset(face^1);
            if o::state(self.get_block(candidate)).is_some_and(|s|s.facing==face&&!s.powered){
                self.observers.schedule(candidate);
            }
        }
    }

    /// HAS_BOTTLE_0/1/2 são estados booleanos do suporte vanilla. A
    /// troca de inventário permanece separada da atualização do bloco.
    #[cfg(feature="render")]
    pub(crate) fn note_observer_brewing(&mut self,p:IVec3,before:u8,after:u8){
        if before==after||self.get_block(p)!=crate::block::BREWING_STAND{return;}
        let pending=self.observers.brewing_edits.entry(p).or_insert((before,after));
        pending.1=after;
        if pending.0==pending.1{self.observers.brewing_edits.remove(&p);}
    }

    pub(crate) fn flush_observer_brewing(&mut self){
        if self.observers.brewing_edits.is_empty(){return;}
        let mut changes:Vec<_>=std::mem::take(&mut self.observers.brewing_edits).into_keys().collect();
        changes.sort_unstable_by_key(|p|(p.x,p.y,p.z));
        for p in changes{
            if self.get_block(p)==crate::block::BREWING_STAND{self.observer_sensor_edit(p);}
        }
    }

    fn replace_observer_chunk(&mut self,chunk:&Chunk){
        if let Some(old)=self.chunks.get(&chunk.pos){
            if !self.observers.is_empty(){
                for (p,_) in crate::observer::positions(old){self.observers.remove(p);}
            }
        }
        for (p,s) in crate::observer::positions(chunk){self.observers.insert(p,s.facing);}
    }

    /// Coloca bloco; cria o chunk (vazio, sem geração) se ainda não existir,
    /// para edição nunca falhar silenciosamente. Retorna o bloco anterior.
    pub fn set_block(&mut self, p: IVec3, id: BlockId) -> BlockId {
        if !(0..WORLD_HEIGHT).contains(&p.y) {
            return AIR;
        }
        let old = self.get_block(p);
        if old == id {
            return old;
        }
        if crate::bee::HivePose::from_id(old).is_some() && crate::bee::HivePose::from_id(id).is_none(){
            let mut bees=std::mem::take(&mut self.bees);bees.remove(self,p,true);self.bees=bees;
        }else if crate::bee::HivePose::from_id(old).is_none() && crate::bee::HivePose::from_id(id).is_some(){
            if !self.bees.place(p){return old;}
            if crate::bee::HivePose::from_id(id).is_some_and(|h|h.full){self.bees.hives.get_mut(&p).unwrap().honey=crate::bee::HONEY_MAX;}
        }
        if crate::sign::SignPose::from_id(old).is_some(){self.sign_texts.remove(&p);}
        if crate::sign::SignPose::from_id(id).is_some(){self.sign_texts.entry(p).or_default();}
        if matches!(old, crate::block::FURNACE | crate::block::SMOKER) {
            self.set_furnace_lit(p, false);
        }
        if !self.ship_treasures.is_empty() && crate::block::is_chest(old) && !crate::block::is_chest(id) {
            self.resolve_ship_treasure(p);
        }
        let cp = ChunkPos::from_world(p.x, p.z);
        let chunk = self.chunks.entry(cp).or_insert_with(|| Chunk::new(cp));
        chunk.set(p.x.rem_euclid(CHUNK_SIZE), p.y, p.z.rem_euclid(CHUNK_SIZE), id);
        chunk.edited = true;
        #[cfg(feature="qa-natural-cocoa")]
        {chunk.cocoa_qa_seed=None;chunk.cocoa_qa_fresh=false;chunk.cocoa_qa_pending=None;}
        self.observer_edit(p,old,id);
        self.registrar(MudancaMundo::Edicao(p));
        // Luz localizada: chunks afetados + vizinhos deles (a luz anda no
        // máximo 15 blocos, então nunca passa disso), em duas fases para
        // não deixar luz fantasma ao apagar uma fonte na borda.
        let mut positions = Vec::new();
        for pos in crate::meshing::affected_chunks(p) {
            positions.push(pos);
            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                positions.push(pos.offset(dx, dz));
            }
        }
        self.relight_positions(&positions);
        old
    }

    /// Coloca bloco sem recalcular luz (lote de fluidos): quem chama
    /// religa uma vez no fim com `relight_positions`. Sem isso, cada
    /// célula de água espalhando religava vários chunks inteiros.
    pub fn set_block_quiet(&mut self, p: IVec3, id: BlockId) -> BlockId {
        if !(0..WORLD_HEIGHT).contains(&p.y) {
            return AIR;
        }
        let old = self.get_block(p);
        if old == id {
            return old;
        }
        if crate::bee::HivePose::from_id(old).is_some() && crate::bee::HivePose::from_id(id).is_none(){
            let mut bees=std::mem::take(&mut self.bees);bees.remove(self,p,true);self.bees=bees;
        }else if crate::bee::HivePose::from_id(old).is_none() && crate::bee::HivePose::from_id(id).is_some(){
            if !self.bees.place(p){return old;}
            if crate::bee::HivePose::from_id(id).is_some_and(|h|h.full){self.bees.hives.get_mut(&p).unwrap().honey=crate::bee::HONEY_MAX;}
        }
        if crate::sign::SignPose::from_id(old).is_some(){self.sign_texts.remove(&p);}
        if crate::sign::SignPose::from_id(id).is_some(){self.sign_texts.entry(p).or_default();}
        if matches!(old, crate::block::FURNACE | crate::block::SMOKER) {
            self.set_furnace_lit(p, false);
        }
        if !self.ship_treasures.is_empty() && crate::block::is_chest(old) && !crate::block::is_chest(id) {
            self.resolve_ship_treasure(p);
        }
        let cp = ChunkPos::from_world(p.x, p.z);
        let chunk = self.chunks.entry(cp).or_insert_with(|| Chunk::new(cp));
        chunk.set(p.x.rem_euclid(CHUNK_SIZE), p.y, p.z.rem_euclid(CHUNK_SIZE), id);
        chunk.edited = true;
        #[cfg(feature="qa-natural-cocoa")]
        {chunk.cocoa_qa_seed=None;chunk.cocoa_qa_fresh=false;chunk.cocoa_qa_pending=None;}
        self.observer_edit(p,old,id);
        self.registrar(MudancaMundo::Edicao(p));
        old
    }

    pub(crate) fn set_furnace_lit(&mut self, p: IVec3, lit: bool) {
        if !(0..WORLD_HEIGHT).contains(&p.y) { return; }
        let cp = ChunkPos::from_world(p.x, p.z);
        let (ox, oz) = cp.origin();
        let cell = [p.x - ox, p.y, p.z - oz];
        let was_lit=self.lit_furnace_cells.get(&cp).is_some_and(|cells|cells.binary_search(&cell).is_ok());
        if lit {
            let cells = self.lit_furnace_cells.entry(cp).or_default();
            if let Err(index) = cells.binary_search(&cell) {
                cells.insert(index, cell);
            }
        } else if let Some(cells) = self.lit_furnace_cells.get_mut(&cp) {
            if let Ok(index) = cells.binary_search(&cell) { cells.remove(index); }
            if cells.is_empty() { self.lit_furnace_cells.remove(&cp); }
        }
        if was_lit!=lit {self.observer_sensor_edit(p);}
    }

    pub(crate) fn lit_furnace_cells(&self, cp: ChunkPos) -> &[[i32; 3]] {
        self.lit_furnace_cells.get(&cp).map_or(&[], Vec::as_slice)
    }

    #[cfg(feature = "render")]
    pub(crate) fn restore_furnace_lights(&mut self, states: &HashMap<IVec3, crate::furnace::FurnaceState>) {
        self.lit_furnace_cells.clear();
        // Reconstrução de cache após carregar não é alteração de
        // bloco no mundo; não deve disparar um observador.
        for (&p, state) in states {
            if state.is_burning() && (0..WORLD_HEIGHT).contains(&p.y) {
                let cp=ChunkPos::from_world(p.x,p.z);
                let (ox,oz)=cp.origin();
                self.lit_furnace_cells.entry(cp).or_default().push([p.x-ox,p.y,p.z-oz]);
            }
        }
        for cells in self.lit_furnace_cells.values_mut(){cells.sort_unstable();cells.dedup();}
    }

    pub fn is_solid(&self, p: IVec3) -> bool {
        self.registry.get(self.get_block(p)).solid
    }

    /// Caixas de colisão do bloco nesta posição, em coordenadas de mundo
    /// (vazio se não colide). Porta fina, laje, escada, cama e baú colidem
    /// pela forma deles, não pelo cubo inteiro.
    pub fn collision_boxes(&self, p: IVec3) -> Vec<crate::math::Aabb> {
        let mut boxes = self.own_collision_boxes(p);
        // Cerca/muro/portão fechado colidem até 1,5: a metade de
        // cima da caixa mora na célula acima da deles. Sem incluir
        // a extensão do bloco de baixo, quem pula (pés acima da
        // célula da cerca) atravessava — a física só olha as
        // células que o corpo ocupa.
        let below = IVec3::new(p.x, p.y - 1, p.z);
        for shape in self.own_collision_boxes(below) {
            if shape.max.y > p.y as f32 {
                boxes.push(shape);
            }
        }
        boxes
    }

    fn own_collision_boxes(&self, p: IVec3) -> Vec<crate::math::Aabb> {
        let id = self.get_block(p);
        if !self.registry.get(id).solid {
            return Vec::new();
        }
        // Cerca/muro/portão fechado colidem até 1,5 (ver
        // `collision_shape_boxes`); os vizinhos decidem os braços.
        let mut neighbors = [crate::block::AIR; 4];
        let mut opaque_full = [false; 4];
        for facing in 0..4u8 {
            let (dx, dz) = crate::block::facing_offset(facing);
            let neighbor = IVec3::new(p.x + dx, p.y, p.z + dz);
            let nid = self.get_block(neighbor);
            neighbors[facing as usize] = nid;
            opaque_full[facing as usize] =
                self.registry.get(nid).opaque && crate::block::is_full_cube(nid);
        }
        crate::block::collision_shape_boxes(id, neighbors, opaque_full)
            .into_iter()
            .map(|(min, max)| crate::math::Aabb {
                min: crate::math::Vec3::new(p.x as f32 + min[0], p.y as f32 + min[1], p.z as f32 + min[2]),
                max: crate::math::Vec3::new(p.x as f32 + max[0], p.y as f32 + max[1], p.z as f32 + max[2]),
            })
            .collect()
    }

    /// Topo sólido mais alto dentro da célula (para drops pousarem em
    /// laje/escada na altura certa). None se não colide.
    pub fn collision_top(&self, p: IVec3) -> Option<f32> {
        self.collision_boxes(p).iter().map(|b| b.max.y).fold(None, |acc: Option<f32>, y| {
            Some(acc.map_or(y, |a| a.max(y)))
        })
    }

    /// Altura do bloco sólido mais alto na coluna (x, z), ou -1 se não houver.
    pub fn surface_height(&self, x: i32, z: i32) -> i32 {
        let Some(chunk) = self.chunks.get(&ChunkPos::from_world(x, z)) else {
            return -1;
        };
        let lx = x.rem_euclid(CHUNK_SIZE);
        let lz = z.rem_euclid(CHUNK_SIZE);
        chunk.surface_height(lx,lz,&self.registry)
    }
}

#[cfg(all(test,feature="qa-natural-cocoa"))]
mod cocoa_qa_provider_tests{
 use super::*;
 use crate::{cocoa::State,block::JUNGLE_LOG,generation::{generate_chunk_cocoa_qa,generate_cocoa_region_probe},jobs::GenerationPool,streaming::{ChunkStreamer,StreamConfig}};
 fn tagged(seed:u64,cp:ChunkPos,plan:Vec<(IVec3,State)>)->Chunk{
    let mut c=Chunk::new(cp);c.cocoa_qa_seed=Some(seed);c.cocoa_qa_fresh=true;
    if !plan.is_empty(){c.cocoa_qa_pending=Some(plan.into_boxed_slice());}c
 }
 #[test]
 fn cocoa_provider_preference_pending_scope_and_edits(){
    let seed=72u64;let t=ChunkPos::new(1,1);let n=ChunkPos::new(1,0);let wcp=ChunkPos::new(0,1);
    let pod=IVec3::new(16,110,16);let high=State{age:1,facing:0};let low=State{age:2,facing:3};
    let plan=vec![(pod,high),(pod,low)];
    let target=tagged(seed,t,plan.clone());let mut north=tagged(seed,n,vec![]);north.set(0,110,15,JUNGLE_LOG);
    let mut west=tagged(seed,wcp,vec![]);west.set(15,110,0,JUNGLE_LOG);
    let mut ordinary=World::new(seed);assert!(!ordinary.insert_generated_chunk(target.clone()));assert!(!ordinary.contains_chunk(t));
    let mut qa=World::new_cocoa_qa(seed);let wrong_seed=tagged(seed+1,t,plan.clone());assert!(!qa.insert_generated_chunk(wrong_seed));
    assert!(!qa.insert_generated_chunk(Chunk::new(t)));
    // Lower preference arrived first: still awaiting higher priority.
    assert!(qa.insert_generated_chunk(target.clone()));assert!(qa.insert_generated_chunk(west.clone()));
    assert_eq!(qa.get_block(pod),AIR);assert_eq!(qa.chunk(t).unwrap().cocoa_qa_pending.as_ref().unwrap().len(),2);
    assert!(qa.insert_generated_chunk(north.clone()));assert_eq!(qa.get_block(pod),high.id());
    assert!(qa.chunk(t).unwrap().cocoa_qa_pending.is_none());assert!(!qa.chunk(t).unwrap().edited);
    assert!(!qa.insert_generated_chunk(target.clone()));
    // Edited target is authoritative even after another worker sends
    // the old chunk. No intent is saved and no natural duplicate.
    qa.set_block(pod,AIR);assert!(qa.chunk(t).unwrap().edited);
    assert!(!qa.insert_generated_chunk(target.clone()));assert_eq!(qa.get_block(pod),AIR);
    let root=std::env::temp_dir().join(format!("tc-cocoa-provider-save-{}",std::process::id()));std::fs::create_dir(&root).unwrap();
    let path=root.join("mundo.dvxl");crate::save::save_world(&qa,&path).unwrap();
    let saved=std::fs::read(&path).unwrap();let mut reopened=crate::save::load_world(&path).unwrap();
    assert_eq!(reopened.get_block(pod),AIR);assert!(reopened.chunk(t).unwrap().cocoa_qa_seed.is_none());
    assert!(!reopened.rebind_cocoa_qa(seed+1));assert!(reopened.rebind_cocoa_qa(seed));
    assert!(!reopened.insert_generated_chunk(target.clone()));assert!(reopened.insert_generated_chunk(north.clone()));assert!(reopened.insert_generated_chunk(west.clone()));
    assert_eq!(reopened.get_block(pod),AIR);crate::save::save_world(&reopened,&path).unwrap();assert_eq!(std::fs::read(&path).unwrap(),saved);
    std::fs::remove_dir_all(root).unwrap();
    // Higher candidate support was edited before arrival. Wait only
    // until lower candidate can use its still-natural support.
    let mut qa=World::new_cocoa_qa(seed);let mut edited=Chunk::new(n);edited.edited=true;edited.set(0,110,15,JUNGLE_LOG);
    qa.insert_chunk(edited);assert!(qa.insert_generated_chunk(target.clone()));assert_eq!(qa.get_block(pod),AIR);
    assert!(qa.insert_generated_chunk(west.clone()));assert_eq!(qa.get_block(pod),low.id());
    // A target edit cancels queued intentions immediately, before
    // either support even arrives.
    let mut qa=World::new_cocoa_qa(seed);assert!(qa.insert_generated_chunk(target));
    qa.set_block(pod,crate::block::STONE);assert!(qa.chunk(t).unwrap().cocoa_qa_pending.is_none());
    assert!(qa.insert_generated_chunk(north));assert!(qa.insert_generated_chunk(west));assert_eq!(qa.get_block(pod),crate::block::STONE);
    println!("COCOA_PROVIDER_SCOPE_OK default_refused=1 wrong_seed=1 missing_profile=1 priority_wait=1 edited_target=2 edited_support=1 stale_refused=1 reopen=1 exact_save=1 no_resurrection=1");
 }
 #[test]
 fn cocoa_provider_actual_workers_prime_and_edited_border(){
    let seed=20261212;let center=ChunkPos::new(70,34);
    let mut coords=Vec::new();for z in -3..=3{for x in -3..=3{coords.push(center.offset(x,z));}}
    let (expected,expected_seams)=generate_cocoa_region_probe(seed,&coords).unwrap();assert_eq!(expected_seams,3);
    let mut async_world=World::new_cocoa_qa(seed);let mut pool=GenerationPool::with_cocoa_qa_preview(2,seed);
    for &p in &coords{pool.submit_dimension(Dimension::Overworld,seed,p);}
    let deadline=std::time::Instant::now()+std::time::Duration::from_secs(35);
    let mut returned=0;
    while pool.in_flight()>0{
        if let Some((dim,s,c))=pool.try_recv(){
            assert_eq!(dim,Dimension::Overworld);assert_eq!(s,seed);assert!(async_world.insert_generated_chunk(c));returned+=1;
        }else{assert!(std::time::Instant::now()<deadline);std::thread::sleep(std::time::Duration::from_millis(2));}
    }
    assert_eq!(returned,coords.len());drop(pool);
    let mut sync_world=World::new_cocoa_qa(seed);let mut streamer=ChunkStreamer::new(StreamConfig::default());
    assert_eq!(streamer.prime(&mut sync_world,center,3).len(),49);
    // Natural additions remain unedited. Full voxel equality against
    // finite cohort proof holds for arbitrary worker completion order.
    let mut total=0;let mut seam=Vec::new();
    for cp in &coords{
        let a=async_world.chunk(*cp).unwrap();let b=sync_world.chunk(*cp).unwrap();
        assert_eq!(a.blocks(),b.blocks());assert_eq!(a.blocks(),expected[cp].blocks());
        assert!(!a.edited&&!b.edited);let (ox,oz)=cp.origin();
        for y in 0..WORLD_HEIGHT{for z in 0..CHUNK_SIZE{for x in 0..CHUNK_SIZE{
            if let Some(s)=State::from_id(a.get(x,y,z)){
                total+=1;let p=IVec3::new(ox+x,y,oz+z);let q=s.support(p);
                assert_eq!(async_world.get_block(q),JUNGLE_LOG);
                if ChunkPos::from_world(q.x,q.z)!=*cp{seam.push((p,q));}
            }
        }}}
    }
    assert_eq!((total,seam.len()),(64,3));
    // Re-light after the complete resident set, preserving exactly the
    // lighting order in both actual worker and sync prime paths.
    async_world.relight_positions(&coords);sync_world.relight_positions(&coords);
    for cp in &coords{
        let a=async_world.chunk(*cp).unwrap();let b=sync_world.chunk(*cp).unwrap();
        assert_eq!(a.sky_light(),b.sky_light());assert_eq!(a.block_light(),b.block_light());
    }
    let (p,q)=seam[0];
    // A future stale generation of a target is rejected when a saved
    // edit has removed the real support. Never inserts air as source.
    let tc=ChunkPos::from_world(p.x,p.z);let sc=ChunkPos::from_world(q.x,q.z);
    let cached=async_world.remove_chunk(tc).unwrap();async_world.set_block(q,AIR);
    // Uma unidade que já chegou não é uma resposta nova de worker.
    // Cache de intenção não admite chunk que antes resolveu a costura.
    assert!(!async_world.insert_generated_chunk(cached));assert!(!async_world.contains_chunk(tc));
    assert!(async_world.insert_generated_chunk(generate_chunk_cocoa_qa(seed,tc)));
    assert_ne!(async_world.get_block(p),expected[&tc].get(p.x-tc.origin().0,p.y,p.z-tc.origin().1));assert_eq!(async_world.get_block(p),AIR);
    assert_eq!(async_world.get_block(q),AIR);assert!(async_world.chunk(sc).unwrap().edited);
    println!("COCOA_PROVIDER_STREAM_OK workers=2 chunks=49 voxels=3211264 cocoa=64 seam=3 prime_equal=1 full_light_equal=1 edited_support=1 consumed_cache_refused=1 stale_no_regen=1 default_off=1");
 }
}
