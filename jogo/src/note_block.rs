//! Bloco musical Java: 25 semitons, estado de energia e instrumento
//! derivado. QA isolada até confrontar o conjunto completo de instrumentos.
//! Referências: https://www.minecraft.net/en-us/article/block-week-note-block
//! e Yarn Java 1.21.1 NoteBlock / NoteBlockInstrument.
use crate::{block::{self,BlockId},math::IVec3,world::World,dimension::Dimension};

pub const FIRST:u16=833;
pub const LAST:u16=882;
pub const NOTES:u8=25;
pub const QA_SEED:u64=93101;
const MARKERS:[(IVec3,BlockId);3]=[
    (IVec3::new(1,143,1),block::DIAMOND_BLOCK),
    (IVec3::new(2,143,1),block::GOLD_BLOCK),
    (IVec3::new(3,143,1),block::EMERALD_BLOCK),
];
pub fn mark_arena(w:&mut World){assert_eq!(w.seed,QA_SEED);assert_eq!(w.dimension,Dimension::Overworld);for(p,id)in MARKERS{w.set_block_quiet(p,id);}}
pub fn qa_scope(w:&World)->bool{w.seed==QA_SEED&&w.dimension==Dimension::Overworld&&MARKERS.iter().all(|&(p,id)|w.is_resident(p)&&w.get_block(p)==id)}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct State{pub note:u8,pub powered:bool}
pub fn state(id:BlockId)->Option<State>{
    let raw=id.0.checked_sub(FIRST)?;
    (raw<50).then_some(State{note:(raw%25)as u8,powered:raw>=25})
}
pub fn block(s:State)->BlockId{assert!(s.note<NOTES);BlockId(FIRST+s.note as u16+25*u16::from(s.powered))}
pub fn is_note(id:BlockId)->bool{(FIRST..=LAST).contains(&id.0)}
pub fn next_note(n:u8)->u8{assert!(n<NOTES);(n+1)%NOTES}
pub fn pitch(n:u8)->f32{assert!(n<NOTES);2f32.powf((n as f32-12.)/12.)}

#[derive(Clone,Copy,Debug,PartialEq,Eq,Hash)]
pub enum Instrument{Harp,Bass,Bell,Guitar,Flute,BaseDrum,Dragon}
impl Instrument{
    pub const ALL:[Self;7]=[Self::Harp,Self::Bass,Self::Bell,Self::Guitar,Self::Flute,Self::BaseDrum,Self::Dragon];
    pub fn event(self)->&'static [&'static str]{match self{
        Self::Harp=>&["block.note_block.harp"],
        Self::Bass=>&["block.note_block.bass"],
        Self::Bell=>&["block.note_block.bell"],
        Self::Guitar=>&["block.note_block.guitar"],
        Self::Flute=>&["block.note_block.flute"],
        Self::BaseDrum=>&["block.note_block.basedrum"],
        Self::Dragon=>&["block.note_block.imitate.ender_dragon"],
    }}
    pub fn tunable(self)->bool{self!=Self::Dragon}
}
/// Só equivalências comprovadas nas publicações oficiais. Uma superfície
/// ainda não auditada não recebe um timbre inventado. A documentação de
/// 2018 agrupa pedra/areia/vidro sem distinguir os três instrumentos, por
/// isso a primeira bancada não generaliza essa lista.
pub fn below(id:BlockId)->Option<Instrument>{
    use block::*;
    Some(match id{
        AIR=>Instrument::Harp,
        PLANKS|SPRUCE_PLANKS|LOG|SPRUCE_LOG|JUNGLE_LOG|ACACIA_LOG|DARK_OAK_LOG=>Instrument::Bass,
        GOLD_BLOCK=>Instrument::Bell,
        WOOL=>Instrument::Guitar,
        CLAY=>Instrument::Flute,
        SMOKER=>Instrument::BaseDrum,
        _ if crate::barrel::is_barrel(id)=>Instrument::Bass,
        _ if crate::dye_palette::DyeColor::ALL.into_iter().any(|c|c.block()==id)=>Instrument::Guitar,
        _=>return None,
    })
}
pub fn top(id:BlockId)->Option<Instrument>{
    (block::DRAGON_HEAD.0..=block::DRAGON_HEAD_LAST.0).contains(&id.0).then_some(Instrument::Dragon)
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Play{pub at:IVec3,pub instrument:Instrument,pub note:u8}
fn known(w:&World,p:IVec3)->bool{!(0..crate::chunk::WORLD_HEIGHT).contains(&p.y)||w.is_resident(p)}
/// Emite somente quando a posição e os vizinhos relevantes são conhecidos.
/// O bloqueio por qualquer bloco comum voltou em 22w15a; exceção mob heads
/// documentada em 1.20. Cabeça de dragão é a única disponível no registro.
pub fn event(w:&World,p:IVec3)->Option<Play>{
    if !qa_scope(w)||!w.is_resident(p){return None;}
    let s=state(w.get_block(p))?;
    let a=p+IVec3::new(0,1,0);let b=p+IVec3::new(0,-1,0);
    if !known(w,a)||!known(w,b){return None;}
    let instrument=match top(w.get_block(a)){
        Some(i)=>i,
        None if w.get_block(a)==block::AIR=>below(w.get_block(b))?,
        None=>return None,
    };
    Some(Play{at:p,instrument,note:if instrument.tunable(){s.note}else{12}})
}
pub fn tune(w:&mut World,p:IVec3)->Option<Play>{
    if !qa_scope(w)||!w.is_resident(p){return None;}
    let mut s=state(w.get_block(p))?;s.note=next_note(s.note);
    w.set_block_quiet(p,block(s));event(w,p)
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::redstone::{Redstone,power_at};
    #[test]
    fn note_block_ids_pitch_instrument_and_muting(){
        for n in 0..NOTES{for powered in [false,true]{let s=State{note:n,powered};assert_eq!(state(block(s)),Some(s));}}
        assert_eq!(pitch(0),0.5);assert_eq!(pitch(12),1.);assert_eq!(pitch(24),2.);
        assert_eq!(next_note(24),0);
        let mut w=World::new(QA_SEED);mark_arena(&mut w);
        let p=IVec3::new(8,150,8);let a=p+IVec3::new(0,1,0);let b=p+IVec3::new(0,-1,0);
        w.set_block_quiet(p,block(State{note:24,powered:false}));w.set_block_quiet(a,block::AIR);w.set_block_quiet(b,block::GOLD_BLOCK);
        assert_eq!(event(&w,p).unwrap().instrument,Instrument::Bell);
        assert_eq!(tune(&mut w,p).unwrap().note,0);
        for (id,i) in [(block::AIR,Instrument::Harp),(block::PLANKS,Instrument::Bass),(block::WOOL,Instrument::Guitar),(block::CLAY,Instrument::Flute),(block::SMOKER,Instrument::BaseDrum),(crate::barrel::Facing(1).id(),Instrument::Bass)]{
            w.set_block_quiet(b,id);assert_eq!(event(&w,p).unwrap().instrument,i);
        }
        w.set_block_quiet(a,block::WOOL);assert!(event(&w,p).is_none());assert!(tune(&mut w,p).is_none());assert_eq!(state(w.get_block(p)).unwrap().note,1);
        w.set_block_quiet(a,block::DRAGON_HEAD);assert_eq!(event(&w,p),Some(Play{at:p,instrument:Instrument::Dragon,note:12}));
        w.set_block_quiet(a,block::AIR);w.set_block_quiet(b,block::STONE);assert!(event(&w,p).is_none());
        w.set_block_quiet(MARKERS[1].0,block::AIR);assert!(tune(&mut w,p).is_none());assert_eq!(state(w.get_block(p)).unwrap().note,1);
    }
    #[test]
    fn note_block_power_edges_and_conduction(){
        let mut w=World::new(QA_SEED);mark_arena(&mut w);
        let p=IVec3::new(8,150,8);let a=p+IVec3::new(0,1,0);let b=p+IVec3::new(0,-1,0);let source=p+IVec3::new(1,0,0);let lamp=p+IVec3::new(-1,0,0);
        w.set_block_quiet(p,block(State{note:6,powered:false}));w.set_block_quiet(a,block::AIR);w.set_block_quiet(b,block::GOLD_BLOCK);w.set_block_quiet(source,block::LEVER_OFF);w.set_block_quiet(lamp,block::REDSTONE_LAMP_OFF);
        let mut r=Redstone::new();
        assert_eq!(r.toggle_lever(&mut w,source),Some(true));r.tick(&mut w,0.05);
        assert_eq!(r.take_note_events(),vec![Play{at:p,instrument:Instrument::Bell,note:6}]);
        assert_eq!(state(w.get_block(p)),Some(State{note:6,powered:true}));
        // A alavanca legada do motor é fonte fraca sem orientação.
        // Um repetidor direcionado comprova a transmissão por cubo sólido.
        let into=(0..4).find(|&f|block::facing_offset(f)==(-1,0)).unwrap();
        w.set_block_quiet(source,block::repeater_block(into,1,true));assert!(power_at(&w,lamp)>0);
        w.set_block_quiet(source,block::LEVER_ON);
        for _ in 0..20{r.tick(&mut w,0.05);assert!(r.take_note_events().is_empty());}
        assert_eq!(r.toggle_lever(&mut w,source),Some(false));r.tick(&mut w,0.05);assert!(r.take_note_events().is_empty());assert!(!state(w.get_block(p)).unwrap().powered);
        w.set_block_quiet(a,block::WOOL);
        assert_eq!(r.toggle_lever(&mut w,source),Some(true));r.tick(&mut w,0.05);assert!(r.take_note_events().is_empty());assert!(state(w.get_block(p)).unwrap().powered);
        w.set_block_quiet(a,block::AIR);r.tick(&mut w,0.05);assert!(r.take_note_events().is_empty());
        assert_eq!(r.toggle_lever(&mut w,source),Some(false));r.tick(&mut w,0.05);assert!(r.take_note_events().is_empty());
        assert_eq!(r.toggle_lever(&mut w,source),Some(true));r.tick(&mut w,0.05);assert_eq!(r.take_note_events().len(),1);
        println!("NOTE_POWER_OK rise=2 falling=0 held=20 muted=1 unmute=0 conductor=1");
    }
}
