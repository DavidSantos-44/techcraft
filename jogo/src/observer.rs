//! Observador: face sensora oposta à saída, estado na célula e prazo
//! de pulso localizado. Eventos vêm das edições reais, nunca da fila
//! genérica de revalidação de vizinhança / entrada de chunk.
use std::collections::{BTreeSet, HashMap, HashSet};

use crate::{block::BlockId, math::{IVec3,Vec3}};
use crate::chunk::{Chunk,CHUNK_SIZE,WORLD_HEIGHT,SECTION_HEIGHT};

pub const FIRST: BlockId = BlockId(634);
pub const LAST: BlockId = BlockId(645);
pub const DELAY_US: u64 = 100_000;
pub const MAX_RECORDS: usize = 1_000_000;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct State { pub facing:u8, pub powered:bool }

pub fn state(id: BlockId) -> Option<State> {
    let d=id.0.checked_sub(FIRST.0)?;
    (d<12).then_some(State {facing:(d/2) as u8,powered:d&1!=0})
}
pub fn block(facing:u8,powered:bool)->BlockId {
    BlockId(FIRST.0+u16::from(facing%6)*2+u16::from(powered))
}
/// Face sensora. 0/1 Z, 2/3 X, 4/5 Y.
pub fn offset(facing:u8)->IVec3 {
    match facing {0=>IVec3::new(0,0,-1),1=>IVec3::new(0,0,1),2=>IVec3::new(1,0,0),
        3=>IVec3::new(-1,0,0),4=>IVec3::new(0,1,0),_=>IVec3::new(0,-1,0)}
}
pub fn placement(look:Vec3)->BlockId {
    // Vanilla (como o pistão): a face sensora aponta para longe do
    // jogador, para o bloco contra o qual ele coloca; a saída (ponto
    // vermelho) fica voltada para ele. Na vertical inverte: olhar
    // para baixo coloca a face para cima e vice-versa.
    let facing=if look.y.abs()>look.x.abs().max(look.z.abs()) {
        if look.y>0. {5}else{4}
    } else {crate::block::facing_from_look(look)};
    block(facing,false)
}
pub fn output_to(id:BlockId,source:IVec3,target:IVec3)->u8 {
    state(id).filter(|s|s.powered&&source+offset(s.facing^1)==target).map_or(0, |_|15)
}
pub fn face_tile(id:BlockId,axis:usize,sign:i32)->Option<u16> {
    use crate::texture::*;
    let s=state(id)?;
    let n=offset(s.facing);
    let c=[n.x,n.y,n.z];
    Some(if c[axis]==sign {TILE_OBSERVER_FRONT}
        else if c[axis]==-sign {if s.powered{TILE_OBSERVER_BACK_ON}else{TILE_OBSERVER_BACK}}
        else if axis==1||s.facing>=4&&axis==2 {TILE_OBSERVER_TOP}
        else {TILE_OBSERVER_SIDE})
}

/// A carga consulta somente as seções com IDs possivelmente novos. Nada
/// é enfileirado; o save fornece os prazos pendentes separadamente.
pub(crate) fn positions(chunk:&Chunk)->impl Iterator<Item=(IVec3,State)>+'_ {
    let (ox,oz)=chunk.pos.origin();
    chunk.section_summaries().iter().enumerate().filter(|(_,s)|s.has_unknown_id || s.id_mask.get(9).is_some_and(|w|w&(!0u64<<58)!=0) || s.id_mask.get(10).is_some_and(|w|w&0x3f!=0))
        .flat_map(move |(sec,_)|{
            let y0=sec as i32*SECTION_HEIGHT;
            (y0..(y0+SECTION_HEIGHT).min(WORLD_HEIGHT)).flat_map(move |y|
                (0..CHUNK_SIZE).flat_map(move |z|
                    (0..CHUNK_SIZE).filter_map(move |x|state(chunk.get(x,y,z)).map(|s|(IVec3::new(ox+x,y,oz+z),s)))))
        })
}

#[derive(Default,Debug)]
pub(crate) struct ObserverQueue {
    poses: HashMap<IVec3,u8>,
    // Índice reverso: por célula observada, quais faces de até seis
    // vizinhos realmente a leem. Não consulta vizinhos nos milhares de
    // voxels de água/terreno que não têm observador algum perto.
    watching:HashMap<IVec3,u8>,
    pub(crate) dirty_outputs:HashSet<IVec3>,
    // Propriedades do bloco virtualizadas em entidade de bloco. Agrupa
    // a ocupação de frascos dentro do mesmo tick, não alterações de item.
    pub(crate) brewing_edits:HashMap<IVec3,(u8,u8)>,
    pending: HashMap<IVec3,u64>,
    deadlines: BTreeSet<(u64,i32,i32,i32)>,
    seconds:f64,
}
impl ObserverQueue {
    pub fn is_empty(&self)->bool {self.poses.is_empty()}
    pub fn contains(&self,p:IVec3)->bool {self.poses.contains_key(&p)}
    pub fn watched_faces(&self,source:IVec3)->u8{self.watching.get(&source).copied().unwrap_or(0)}
    fn now(&self)->u64 {(self.seconds*1_000_000.).round() as u64}
    pub fn insert(&mut self,p:IVec3,facing:u8){
        if self.poses.get(&p)==Some(&facing){return;}
        self.remove(p);
        self.poses.insert(p,facing);
        *self.watching.entry(p+offset(facing)).or_default()|=1<<facing;
    }
    pub fn remove(&mut self,p:IVec3){
        if let Some(face)=self.poses.remove(&p){
            let source=p+offset(face);
            if let Some(bits)=self.watching.get_mut(&source){
                *bits&=!(1<<face);
                if *bits==0{self.watching.remove(&source);}
            }
        }
        self.cancel(p);
    }
    fn cancel(&mut self,p:IVec3){
        if let Some(at)=self.pending.remove(&p){self.deadlines.remove(&(at,p.x,p.y,p.z));}
    }
    pub fn schedule(&mut self,p:IVec3) {
        if self.contains(p)&&!self.pending.contains_key(&p){
            let at=self.now().saturating_add(DELAY_US);
            self.pending.insert(p,at);self.deadlines.insert((at,p.x,p.y,p.z));
        }
    }
    pub fn advance(&mut self,dt:f32){
        if self.pending.is_empty(){self.seconds=0.;return;}
        if dt.is_finite()&&dt>0.{self.seconds+=f64::from(dt);}
    }
    pub fn take_due(&mut self)->Option<IVec3>{
        let &(at,x,y,z)=self.deadlines.first()?;
        if self.now()<at{return None;}
        let p=IVec3::new(x,y,z);
        self.cancel(p);
        Some(p)
    }
    /// Determinístico, inclusive depois de reabrir no meio de um pulso.
    pub fn records(&self)->impl Iterator<Item=(IVec3,u32)>+'_{
        let now=self.now();
        self.pending.iter().map(move |(&p,&at)|(p,at.saturating_sub(now).min(DELAY_US) as u32))
    }
    pub fn restore(&mut self,p:IVec3,remaining:u32)->bool{
        if !self.contains(p)||self.pending.contains_key(&p)||u64::from(remaining)>DELAY_US {return false;}
        let at=self.now()+u64::from(remaining);
        self.pending.insert(p,at);self.deadlines.insert((at,p.x,p.y,p.z));true
    }
    pub fn valid(&self,get:impl Fn(IVec3)->BlockId)->bool{
        self.pending.len()<=MAX_RECORDS&&self.poses.iter().all(|(&p,&facing)|state(get(p)).is_some_and(|s|s.facing==facing&&(!s.powered||self.pending.contains_key(&p)))
            &&self.watched_faces(p+offset(facing))&(1<<facing)!=0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{block::{AIR,STONE,DIRT,REDSTONE_LAMP_OFF,REDSTONE_LAMP_ON,wire_block},redstone::{Redstone,power_at},world::World};
    fn powered(w:&World,p:IVec3)->bool{state(w.get_block(p)).unwrap().powered}
    fn t(r:&mut Redstone,w:&mut World){r.tick(w,0.05);}

    #[test]
    fn observer_reverse_index_exact_and_bounded(){
        use std::{time::Instant,hint::black_box};
        let mut q=ObserverQueue::default();
        let source=IVec3::new(0,150,0);
        for f in 0..6{q.insert(source+offset(f^1),f);}
        assert_eq!(q.watched_faces(source),0x3f);
        let changed=source+offset(1);q.remove(changed);assert_eq!(q.watched_faces(source),0x3e);
        q.insert(changed,2);assert_eq!(q.watched_faces(source),0x3e);
        assert_eq!(q.watched_faces(changed+offset(2)),4);
        q.remove(changed);assert_eq!(q.watched_faces(changed+offset(2)),0);
        q.insert(changed,0);assert_eq!(q.watched_faces(source),0x3f);
        // Muitos observadores conhecidos, mas a maior parte do terreno
        // editará células sem nenhum sensor. Compare a referência de
        // seis consultas com a nova consulta única, bit por bit.
        for i in 0..2048{
            let p=IVec3::new(100+i*3,150+(i%32),-17);
            q.insert(p,(i%6)as u8);
        }
        let mut edits:Vec<_>=(0..12000).map(|i|IVec3::new(-i*3,100+(i%64),80)).collect();
        let mut sources:Vec<_>=q.poses.iter().map(|(&p,&f)|p+offset(f)).collect();
        sources.sort_unstable_by_key(|p|(p.x,p.y,p.z));
        edits.extend(sources);
        let old=|source|{
            let mut mask=0u8;
            for f in 0..6{
                if q.poses.get(&(source+offset(f^1)))==Some(&f){mask|=1<<f;}
            }
            mask
        };
        let new=|p|q.watched_faces(p);
        let baseline:Vec<_>=edits.iter().map(|&p|old(p)).collect();
        assert_eq!(baseline,edits.iter().map(|&p|new(p)).collect::<Vec<_>>());
        assert!(baseline.iter().any(|b|*b!=0));
        let run=|f:&dyn Fn(IVec3)->u8|->f64{
            let mut values=Vec::new();
            for _ in 0..7{
                let start=Instant::now();let mut sum=0u64;
                for &p in &edits {sum+=u64::from(f(black_box(p)));}
                black_box(sum);values.push(start.elapsed().as_secs_f64()*1000.);
            }
            values.sort_by(f64::total_cmp);values[3]
        };
        let old_ms=run(&old);let new_ms=run(&new);
        println!("OBSERVER_WATCH_INDEX_OK cases={} exact=1 old_lookups={} new_lookups={} old_p50_ms={old_ms:.4} new_p50_ms={new_ms:.4}",edits.len(),edits.len()*6,edits.len());
    }

    #[test]
    fn observer_index_mask_respects_bees_range_and_high_ids(){
        use crate::chunk::ChunkPos;
        let mut chunk=Chunk::new(ChunkPos::new(0,0));
        let hive=crate::bee::HivePose{nest:true,facing:0,full:true}.id();
        chunk.set(3,150,3,hive);
        assert!(positions(&chunk).next().is_none());
        chunk.set(4,150,3,block(0,false));
        chunk.set(5,150,3,block(5,false));
        let result:Vec<_>=positions(&chunk).collect();
        assert_eq!(result.len(),2);
        assert!(result.iter().any(|(p,s)|*p==IVec3::new(4,150,3)&&s.facing==0));
        assert!(result.iter().any(|(p,s)|*p==IVec3::new(5,150,3)&&s.facing==5));
        let summary=chunk.section_summary(150/SECTION_HEIGHT as usize);
        assert!(!summary.has_unknown_id);
        assert_eq!(summary.id_mask.len(),16);
        println!("GENERAL_OBSERVER_MASK_OK bees_ignored=1 observers=2 known_ids=1024");
    }

    #[test]
    fn observer_six_faces_exact_edges_and_coalescing(){
        let p=IVec3::new(8,150,8);
        for face in 0..6{
            let mut w=World::new(21);let mut r=Redstone::new();
            let front=p+offset(face);let back=p+offset(face^1);
            w.set_block_quiet(p,block(face,false));
            w.set_block_quiet(back,REDSTONE_LAMP_OFF);
            // Colocação / notificação genérica nunca arma por si só.
            r.notify(front);r.notify(p);for _ in 0..4{t(&mut r,&mut w)}
            assert!(!powered(&w,p));
            for s in (0..6).filter(|&s|s!=face&&s!=(face^1)){
                w.set_block_quiet(p+offset(s),DIRT);r.notify(p+offset(s));
            }
            for _ in 0..4{t(&mut r,&mut w)}
            assert!(!powered(&w,p));
            w.set_block_quiet(front,DIRT);
            t(&mut r,&mut w);assert!(!powered(&w,p));
            // Voltar antes do pulso não cancela seu prazo.
            w.set_block_quiet(front,AIR);
            t(&mut r,&mut w);assert!(powered(&w,p));
            for output in 0..6{
                assert_eq!(output_to(w.get_block(p),p,p+offset(output)),if output==face^1{15}else{0});
            }
            assert_eq!(w.get_block(back),REDSTONE_LAMP_ON);
            w.set_block_quiet(front,STONE);
            t(&mut r,&mut w);assert!(powered(&w,p));
            w.set_block_quiet(front,AIR);
            t(&mut r,&mut w);assert!(!powered(&w,p));assert_eq!(w.get_block(back),REDSTONE_LAMP_OFF);
            for _ in 0..5{t(&mut r,&mut w)}
            assert!(!powered(&w,p));assert_eq!(power_at(&w,back),0);
        }
        println!("OBSERVER_TIMING_OK faces=6 delay=2 pulse=2 ida_volta=1 no_false=1");
    }

    #[test]
    fn observer_strong_power_through_cube_and_break(){
        let p=IVec3::new(8,150,8);
        for face in 0..6{
            let mut w=World::new(22);let mut r=Redstone::new();
            let front=p+offset(face);let back=p+offset(face^1);
            let terminal=back+offset(face^1);
            w.set_block_quiet(p,block(face,false));w.set_block_quiet(back,STONE);
            w.set_block_quiet(terminal,REDSTONE_LAMP_OFF);w.set_block_quiet(front,DIRT);
            t(&mut r,&mut w);t(&mut r,&mut w);
            assert_eq!(w.get_block(terminal),REDSTONE_LAMP_ON,"face {face}");
            assert_eq!(power_at(&w,terminal),15);
            w.set_block_quiet(p,AIR);r.notify(p);r.tick(&mut w,0.);
            assert_eq!(w.get_block(terminal),REDSTONE_LAMP_OFF,"face {face}");
        }
        // A saída para pó no mesmo nível propaga 15, o outro lado não.
        let mut w=World::new(23);let mut r=Redstone::new();
        w.set_block_quiet(p,block(0,false));
        let wire=p+offset(1);w.set_block_quiet(wire,wire_block(0));
        w.set_block_quiet(wire+offset(5),STONE);w.set_block_quiet(p+offset(0),DIRT);
        t(&mut r,&mut w);t(&mut r,&mut w);
        assert_eq!(crate::block::wire_power(w.get_block(wire)),Some(15));
        println!("OBSERVER_STRONG_OK faces=6 break=6 wire=15");
    }

    #[test]
    fn observer_pair_keeps_pulsing_and_is_bounded_per_tick(){
        let mut w=World::new(92);let mut r=Redstone::new();
        let a=IVec3::new(7,150,8);let b=IVec3::new(8,150,8);
        w.set_block_quiet(a,block(2,false));
        w.set_block_quiet(b,block(3,false));
        let mut transitions=[0usize;2];
        for _ in 0..40{
            let changed=r.tick(&mut w,0.05);
            for (i,p) in [a,b].into_iter().enumerate(){
                let n=changed.iter().filter(|&&q|q==p).count();
                assert!(n<=1);transitions[i]+=n;
            }
        }
        assert!(transitions.iter().all(|&n|n>=4));
        println!("OBSERVER_PAIR_OK ticks=40 ongoing=1 bounded=1");
    }
    #[cfg(feature="render")]
    #[test]
    fn observer_furnace_real_transition_not_cache_restore(){
        let mut w=World::new(31);let mut r=Redstone::new();
        let p=IVec3::new(8,150,8);let f=p+offset(0);
        w.set_block_quiet(f,crate::block::FURNACE);w.set_block_quiet(p,block(0,false));
        let mut state=crate::furnace::FurnaceState::new();state.burn_remaining=3.;
        w.restore_furnace_lights(&HashMap::from([(f,state)]));
        for _ in 0..4{t(&mut r,&mut w)}assert!(!powered(&w,p));
        w.set_furnace_lit(f,false);t(&mut r,&mut w);t(&mut r,&mut w);
        assert!(powered(&w,p));t(&mut r,&mut w);t(&mut r,&mut w);
        assert!(!powered(&w,p));
        // Atualizar duas vezes o mesmo estado não dispara.
        w.set_furnace_lit(f,false);
        for _ in 0..4{t(&mut r,&mut w)}assert!(!powered(&w,p));
        println!("OBSERVER_FURNACE_OK real=1 restore=0 repeat=0");
    }

    #[test]
    fn observer_save_pending_and_on_then_idle_and_cold_border(){
        use crate::{save,chunk::ChunkPos};
        let p=IVec3::new(15,150,8);let front=p+offset(2);
        let mut w=World::new(17);let mut r=Redstone::new();
        w.set_block_quiet(p,block(2,false));
        let border=ChunkPos::from_world(front.x,front.z);
        let mut c=Chunk::new(border);c.set(0,150,8,DIRT);
        w.insert_chunk(c.clone());r.revalidate_powered_rails(&w,border);for _ in 0..4{t(&mut r,&mut w)}
        assert!(!powered(&w,p));
        w.remove_chunk(border);w.insert_chunk(c);r.revalidate_powered_rails(&w,border);
        for _ in 0..4{t(&mut r,&mut w)}assert!(!powered(&w,p));
        w.set_block_quiet(front,STONE);t(&mut r,&mut w);
        let bytes=save::world_to_bytes(&w);
        assert_eq!(save::save_version_of(&bytes),Some(save::SAVE_VERSION_OBSERVER));
        w=save::world_from_bytes(&bytes).unwrap();r=Redstone::new();
        assert_eq!(save::world_to_bytes(&w),bytes);
        assert!(!powered(&w,p));t(&mut r,&mut w);assert!(powered(&w,p));
        t(&mut r,&mut w);
        let bytes=save::world_to_bytes(&w);
        w=save::world_from_bytes(&bytes).unwrap();r=Redstone::new();
        assert_eq!(save::world_to_bytes(&w),bytes);
        assert!(powered(&w,p));t(&mut r,&mut w);assert!(!powered(&w,p));
        for _ in 0..8{t(&mut r,&mut w)}assert!(!powered(&w,p));
        let bytes=save::world_to_bytes(&w);
        w=save::world_from_bytes(&bytes).unwrap();
        assert_eq!(save::world_to_bytes(&w),bytes);
        // Save sem observador não recebe rodapé novo.
        let old=save::world_to_bytes(&World::new(17));
        assert_ne!(save::save_version_of(&old),Some(save::SAVE_VERSION_OBSERVER));
        assert_eq!(old,save::world_to_bytes(&save::world_from_bytes(&old).unwrap()));
        println!("OBSERVER_SAVE_OK wait=1 on=1 idle=1 cold=2 legacy=1");
    }


    #[test]
    fn observer_matrix_placement_rail_barrel_note_brewing_piston(){
        use crate::block::{BREWING_STAND,RAIL,LEVER_OFF,LEVER_ON,piston_block};
        // Colocação vanilla: face para longe do jogador (horizontal),
        // invertida na vertical. Olhar para leste observa leste.
        for (look,face) in [(Vec3::new(0.,0.,-1.),0),(Vec3::new(0.,0.,1.),1),
            (Vec3::new(1.,0.,0.),2),(Vec3::new(-1.,0.,0.),3),
            (Vec3::new(0.,-1.,0.),4),(Vec3::new(0.,1.,0.),5)]{
            assert_eq!(state(placement(look)).unwrap().facing,face,"look {look:?}");
        }
        // Matriz de estados sem troca de ID na célula observada.
        let p=IVec3::new(8,150,8);let front=p+offset(2);let back=p+offset(3);
        let pulse=|w:&mut World,r:&mut Redstone|{
            t(r,w);assert!(!powered(w,p));
            t(r,w);assert!(powered(w,p));
            t(r,w);t(r,w);assert!(!powered(w,p));
        };
        // Trilho: forma muda ao ligar um trilho ao norte.
        {
            let mut w=World::new(41);let mut r=Redstone::new();
            w.set_block_quiet(p,block(2,false));w.set_block_quiet(back,REDSTONE_LAMP_OFF);
            w.set_block_quiet(front,RAIL);w.set_block_quiet(front+offset(2),RAIL);
            for _ in 0..4{t(&mut r,&mut w)}assert!(!powered(&w,p));
            w.set_block_quiet(front+offset(0),RAIL);
            pulse(&mut w,&mut r);
            assert_eq!(w.get_block(back),REDSTONE_LAMP_OFF);
        }
        // Barril: abrir/fechar dispara; baú comum não é estado.
        {
            let mut w=World::new(42);let mut r=Redstone::new();
            w.set_block_quiet(p,block(2,false));
            w.set_block_quiet(front,crate::barrel::Facing(3).id());
            for _ in 0..4{t(&mut r,&mut w)}assert!(!powered(&w,p));
            assert!(w.set_open_barrel(Some(front)));
            pulse(&mut w,&mut r);
            assert!(w.set_open_barrel(None));
            pulse(&mut w,&mut r);
        }
        // Bloco musical: trocar o bloco de baixo muda o instrumento.
        {
            let mut w=World::new(43);let mut r=Redstone::new();
            let note=front+IVec3::new(0,1,0);
            // Observador olha para o bloco musical; a edição é embaixo dele.
            w.set_block_quiet(p+IVec3::new(0,1,0),block(2,false));
            let p2=p+IVec3::new(0,1,0);
            w.set_block_quiet(note,crate::note_block::block(crate::note_block::State{note:0,powered:false}));
            w.set_block_quiet(front,STONE);
            for _ in 0..4{t(&mut r,&mut w)}assert!(!powered(&w,p2));
            w.set_block_quiet(front,crate::block::PLANKS);
            t(&mut r,&mut w);assert!(!powered(&w,p2));
            t(&mut r,&mut w);assert!(powered(&w,p2));
        }
        // Suporte de poções: HAS_BOTTLE dispara; FUEL é BlockEntity e
        // não dispara. Ida/volta antes do pulso continua coalescida.
        {
            let mut w=World::new(44);let mut r=Redstone::new();
            w.set_block_quiet(p,block(2,false));w.set_block_quiet(front,BREWING_STAND);
            for _ in 0..4{t(&mut r,&mut w)}assert!(!powered(&w,p));
            w.note_observer_brewing(front,0,0b001);
            pulse(&mut w,&mut r);
            w.note_observer_brewing(front,0b001,0b001|(20<<3));
            for _ in 0..4{t(&mut r,&mut w);assert!(!powered(&w,p));}
            w.note_observer_brewing(front,0b001|(20<<3),0b001|(19<<3));
            for _ in 0..4{t(&mut r,&mut w);assert!(!powered(&w,p));}
            // Ida/volta antes do pulso: agenda na ida, não cancela.
            w.note_observer_brewing(front,0b001|(19<<3),0b011|(19<<3));
            w.note_observer_brewing(front,0b011|(19<<3),0b001|(19<<3));
            pulse(&mut w,&mut r);
        }
        // Pistão move o observador: ele pulsa depois de movido.
        {
            let mut w=World::new(45);let mut r=Redstone::new();
            let base=IVec3::new(4,150,8);
            w.set_block_quiet(base,piston_block(0,2));
            w.set_block_quiet(base+IVec3::new(-1,0,0),LEVER_OFF);
            w.set_block_quiet(base+IVec3::new(1,0,0),block(2,false));
            w.set_block_quiet(base+IVec3::new(3,0,0),REDSTONE_LAMP_OFF);
            w.set_block_quiet(base+IVec3::new(-1,0,0),LEVER_ON);
            r.notify(base+IVec3::new(-1,0,0));
            let moved=base+IVec3::new(2,0,0);
            let mut saw_on=false;
            for _ in 0..8{
                t(&mut r,&mut w);
                if state(w.get_block(moved)).is_some_and(|s|s.powered){saw_on=true;}
            }
            assert_eq!(state(w.get_block(moved)).unwrap().facing,2);
            assert!(saw_on,"observador movido pelo pistão deve pulsar");
            assert!(!powered(&w,moved));
        }
        println!("OBSERVER_MATRIX_OK placement=6 rail=1 barrel=2 note=1 brewing=1 fuel_no_pulse=2 coalesce=1 piston=1");
    }

    #[test]
    fn observer_recipe_models_and_item_canonical(){
        use crate::{crafting::{recipes,CraftingGrid},item::{ItemRegistry,ItemStack,ITEM_COBBLESTONE,ITEM_REDSTONE,ITEM_QUARTZ,ITEM_OBSERVER},vanilla_model,texture};
        let items=ItemRegistry::new();let mut grid=CraftingGrid::new(3,3);
        let pattern=[ITEM_COBBLESTONE,ITEM_COBBLESTONE,ITEM_COBBLESTONE,ITEM_REDSTONE,ITEM_REDSTONE,ITEM_QUARTZ,ITEM_COBBLESTONE,ITEM_COBBLESTONE,ITEM_COBBLESTONE];
        for (i,item) in pattern.into_iter().enumerate(){grid.cells[i]=Some(ItemStack::new(&items,item,1));}
        assert_eq!(grid.craft_once(&recipes(),&items).unwrap().item,ITEM_OBSERVER);
        assert!(grid.cells.iter().all(|x|x.is_none()));
        let maps=vanilla_model::block_mappings();
        for face in 0..6{
            let p=offset(face);
            assert_eq!(state(placement(Vec3::new(p.x as f32,p.y as f32,p.z as f32))).unwrap().facing,if face>=4{face^1}else{face});
            for power in [false,true]{
                let id=block(face,power);assert_eq!(items.item_for_block(id),Some(ITEM_OBSERVER));
                let m=maps.iter().find(|m|m.block==id).unwrap();
                assert_eq!(m.blockstate,"observer");
                let mut seen_front=0;let mut seen_back=0;
                for axis in 0..3{for sign in [-1,1]{
                    let tile=face_tile(id,axis,sign).unwrap();
                    if tile==texture::TILE_OBSERVER_FRONT{seen_front+=1}
                    if tile==if power{texture::TILE_OBSERVER_BACK_ON}else{texture::TILE_OBSERVER_BACK}{seen_back+=1;}
                }}
                assert_eq!((seen_front,seen_back),(1,1));
            }
        }
        println!("OBSERVER_REGISTRY_OK variants=12 recipe=1 faces=72 local_models=12");
    }
}
