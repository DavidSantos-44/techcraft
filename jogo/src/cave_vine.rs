//! Trepadeira de bagas luminosas do Java 1.21.1. Sem geração natural.
use crate::{block::{BlockId,AIR},math::IVec3,world::World};
pub const FIRST:BlockId=BlockId(887);
pub const LAST:BlockId=BlockId(940);
pub const MAX_AGE:u8=25;
const DOWN:IVec3=IVec3::new(0,-1,0);
const UP:IVec3=IVec3::new(0,1,0);
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct State{pub age:Option<u8>,pub berries:bool}
impl State{
    pub fn from_id(id:BlockId)->Option<Self>{
        if !(FIRST.0..=LAST.0).contains(&id.0){return None}
        let n=id.0-FIRST.0;
        Some(Self{age:if n<52{Some((n/2)as u8)}else{None},berries:n%2==1})
    }
    pub fn id(self)->BlockId{BlockId(FIRST.0+self.age.map_or(52,|a|u16::from(a.min(MAX_AGE))*2)+u16::from(self.berries))}
    pub fn tile(self)->u16{crate::texture::TILE_CAVE_VINE_FIRST+if self.age.is_some(){0}else{2}+u16::from(self.berries)}
    pub fn model(self)->&'static str{if self.age.is_some(){"cave_vines"}else{"cave_vines_plant"}}
    pub fn berry_property(self)->&'static str{if self.berries{"true"}else{"false"}}
    pub fn emission(self)->u8{if self.berries{14}else{0}}
    pub fn bounds(self)->([f32;3],[f32;3]){([1./16.,0.,1./16.],[15./16.,1.,15./16.])}
    pub fn body(self)->Self{Self{age:None,..self}}
    pub fn head(self,roll:u64)->Self{Self{age:Some((roll%25)as u8),..self}}
}
/// Face inferior cheia, ou outro segmento. Não confunde chunk ausente
/// com ar. Sólidos parciais sem uma caixa de face inteira são recusados.
pub fn supported(w:&World,p:IVec3)->bool{
    let above=p+UP;
    if !w.is_resident(p)||!w.is_resident(above){return false}
    let id=w.get_block(above);
    State::from_id(id).is_some()||(w.registry.get(id).solid&&(crate::block::is_full_cube(id)
        ||crate::block::shape_boxes(id).iter().any(|(lo,hi)|*lo==[0.;3]&&hi[0]==1.&&hi[2]==1.)))
}
/// Reluz em lote uma coluna de edição, inclusive a costura horizontal.
fn relight(w:&mut World,changed:&[IVec3]){
    use crate::{chunk::ChunkPos,meshing::affected_chunks};
    let Some(&p)=changed.first()else{return};
    debug_assert!(changed.iter().all(|q|q.x==p.x&&q.z==p.z));
    let mut chunks:Vec<ChunkPos>=Vec::new();
    // Toda a operação é uma coluna; calcule os chunks afetados uma
    // vez, independentemente do comprimento da trepadeira.
    for cp in affected_chunks(p){
        for q in [cp,cp.offset(1,0),cp.offset(-1,0),cp.offset(0,1),cp.offset(0,-1)]{
            if !chunks.contains(&q){chunks.push(q);}
        }
    }
    w.relight_positions(&chunks);
}
/// Colocação manual: o novo estado é ponta, a menos que haja segmento
/// abaixo. Quando havia ponta acima, ela vira corpo, preservando fruto.
pub fn place(w:&mut World,p:IVec3,roll:u64)->Vec<IVec3>{
    if !supported(w,p)||w.get_block(p)!=AIR{return Vec::new()}
    let s=State{age:None,berries:false};
    let placed=if State::from_id(w.get_block(p+DOWN)).is_some(){s}else{s.head(roll)};
    let mut changed=vec![p];w.set_block_quiet(p,placed.id());
    if let Some(a)=State::from_id(w.get_block(p+UP)).filter(|s|s.age.is_some()){
        w.set_block_quiet(p+UP,a.body().id());changed.push(p+UP);
    }
    // Ambos estados antigos preservam a emissão; a nova célula sem
    // fruta tem atenuação igual a AIR, mas notificamos malha/observador.
    changed
}
/// Crescimento Java: sorteio de chance do tick e do fruto são separados.
pub fn can_grow(w:&World,p:IVec3)->bool{
    State::from_id(w.get_block(p)).and_then(|s|s.age).is_some_and(|a|a<MAX_AGE)
      &&supported(w,p)&&w.is_resident(p+DOWN)&&w.get_block(p+DOWN)==AIR
}
pub fn grow(w:&mut World,p:IVec3,grow_roll:u64,fruit_roll:u64)->Vec<IVec3>{
    if grow_roll%10!=0||!can_grow(w,p){return Vec::new()}
    let old=State::from_id(w.get_block(p)).unwrap();
    let new=State{age:Some(old.age.unwrap()+1),berries:fruit_roll%100<11};
    w.set_block_quiet(p,old.body().id());w.set_block_quiet(p+DOWN,new.id());
    let changed=vec![p,p+DOWN];
    if new.berries{relight(w,&changed);}
    changed
}
pub fn bonemeal(w:&mut World,p:IVec3)->bool{
    let Some(s)=State::from_id(w.get_block(p))else{return false};
    if s.berries||!supported(w,p){return false}
    w.set_block(p,State{berries:true,..s}.id());true
}
pub fn harvest(w:&mut World,p:IVec3)->bool{
    let Some(s)=State::from_id(w.get_block(p))else{return false};
    if !s.berries||!supported(w,p){return false}
    w.set_block(p,State{berries:false,..s}.id());true
}
pub fn trim(w:&mut World,p:IVec3)->bool{
    let Some(s)=State::from_id(w.get_block(p))else{return false};
    if s.age.is_none_or(|a|a>=MAX_AGE)||!supported(w,p){return false}
    w.set_block_quiet(p,State{age:Some(MAX_AGE),..s}.id());true
}
/// A mudança pode derrubar coluna sem sustentação abaixo e converter
/// corpo acima em ponta. Voxel causador já foi alterado pelo chamador,
/// portanto não é removido novamente e não duplica o loot dele.
pub fn reconcile_edit(w:&mut World,p:IVec3,roll:u64)->(Vec<IVec3>,Vec<(IVec3,BlockId)>){
    let mut changed=Vec::new();let mut lost=Vec::new();
    let mut q=p+DOWN;let mut lit=false;
    while w.is_resident(q){
        let id=w.get_block(q);let Some(s)=State::from_id(id)else{break};
        if supported(w,q){break}
        lit|=s.berries;w.set_block_quiet(q,AIR);lost.push((q,id));changed.push(q);q=q+DOWN;
    }
    if let Some(s)=State::from_id(w.get_block(p+UP)).filter(|s|s.age.is_none()){
        if State::from_id(w.get_block(p)).is_none(){
            w.set_block_quiet(p+UP,s.head(roll).id());changed.push(p+UP);
        }
    }
    if lit{relight(w,&changed);}
    (changed,lost)
}
