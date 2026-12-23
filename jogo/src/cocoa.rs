//! Cacau: idade 0–2 e uma face horizontal de apoio.
//! Java 1.21.1: jungle_logs, random tick 1/5, farinha +1, sem bônus de Fortuna.
//! O único membro de jungle_logs atualmente representado é JUNGLE_LOG.
use crate::{block::{BlockId,AIR,JUNGLE_LOG}, math::IVec3, world::World};

pub const FIRST:BlockId=BlockId(821);
pub const LAST:BlockId=BlockId(832);
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct State{pub age:u8,pub facing:u8}
pub const OFFSETS:[IVec3;4]=[IVec3::new(0,0,-1),IVec3::new(0,0,1),IVec3::new(1,0,0),IVec3::new(-1,0,0)];
pub const AGES:[&str;3]=["0","1","2"];
pub const FACINGS:[&str;4]=["north","south","east","west"];
impl State{
    pub fn from_id(id:BlockId)->Option<Self>{
        let d=id.0.checked_sub(FIRST.0)?;
        (d<12).then_some(Self{age:(d/4)as u8,facing:(d%4)as u8})
    }
    pub fn id(self)->BlockId{
        debug_assert!(self.age<3&&self.facing<4);
        BlockId(FIRST.0+u16::from(self.age)*4+u16::from(self.facing))
    }
    pub fn support(self,p:IVec3)->IVec3{p+OFFSETS[self.facing as usize]}
    pub fn properties(self)->[(&'static str,&'static str);2]{[("age",AGES[self.age as usize]),("facing",FACINGS[self.facing as usize])]}
    pub fn tile(self)->u16{crate::texture::TILE_COCOA_STAGE_0+self.age as u16}
    pub fn count(self)->u8{if self.age==2{3}else{1}}
    // Caixa da vagem, não do pequeno caule visual; a direção aponta
    // para o tronco. Unidades discretas 1/16 conservam as quatro rotações.
    pub fn bounds(self)->([f32;3],[f32;3]){
        let half=[2.,3.,4.][self.age as usize];
        let low=[7.,5.,3.][self.age as usize];let near=1.+2.*half;
        let (a,b)=match self.facing{
            0=>([8.-half,low,1.],[8.+half,12.,near]),
            1=>([8.-half,low,16.-near],[8.+half,12.,15.]),
            2=>([16.-near,low,8.-half],[15.,12.,8.+half]),
            _=>([1.,low,8.-half],[near,12.,8.+half]),
        };
        (a.map(|x|x/16.),b.map(|x|x/16.))
    }
}
pub fn support(w:&World,p:IVec3,s:State)->Option<bool>{
    let q=s.support(p);
    w.is_resident(q).then(||w.get_block(q)==JUNGLE_LOG)
}
/// Colocação pela face horizontal do tronco, sem substituir fluido
/// ou criar chunk remoto. A vagem nasce na idade zero.
pub fn placement(w:&World,log:IVec3,normal:IVec3)->Option<(IVec3,State)>{
    let facing=OFFSETS.iter().position(|&d|d+normal==IVec3::new(0,0,0))? as u8;
    let p=log+normal;
    if !w.is_resident(p)||!w.is_resident(log)||w.get_block(p)!=AIR||w.get_block(log)!=JUNGLE_LOG{return None;}
    Some((p,State{age:0,facing}))
}
pub fn place(w:&mut World,log:IVec3,normal:IVec3)->Option<IVec3>{
    let (p,s)=placement(w,log,normal)?;w.set_block(p,s.id());Some(p)
}
/// Cresce exatamente um estágio, sem requisito de luminosidade.
/// Chunk ausente não é um apoio destruído nem permite crescimento.
pub fn grow(w:&mut World,p:IVec3)->bool{
    if !w.is_resident(p){return false;}
    let Some(s)=State::from_id(w.get_block(p))else{return false;};
    if s.age==2||support(w,p,s)!=Some(true){return false;}
    w.set_block_quiet(p,State{age:s.age+1,..s}.id());true
}
/// Chamado ao mudar o suporte; remove só vagens ligadas a esse bloco.
pub fn lost_support(w:&mut World,p:IVec3)->Vec<(IVec3,BlockId)>{
    if !w.is_resident(p)||w.get_block(p)==JUNGLE_LOG{return Vec::new();}
    let mut lost=Vec::new();
    for d in OFFSETS{
        let at=p+d;if !w.is_resident(at){continue;}
        let id=w.get_block(at);
        if State::from_id(id).is_some_and(|s|s.support(at)==p){
            w.set_block(at,AIR);lost.push((at,id));
        }
    }
    lost
}
