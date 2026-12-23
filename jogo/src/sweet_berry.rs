//! Arbusto de bagas doces, Java 1.21.1; geração natural não ativada.
use crate::{block::{BlockId,AIR,DIRT,GRASS,FARMLAND},item::{ItemRegistry,ItemStack,ITEM_SWEET_BERRIES},math::{Aabb,IVec3,Vec3},world::World};
pub const FIRST:BlockId=BlockId(883);
pub const LAST:BlockId=BlockId(886);
pub fn age(id:BlockId)->Option<u8>{(FIRST.0..=LAST.0).contains(&id.0).then(||(id.0-FIRST.0) as u8)}
pub fn id(age:u8)->BlockId{BlockId(FIRST.0+u16::from(age.min(3)))}
pub fn tile(age:u8)->u16{crate::texture::TILE_SWEET_BERRY_FIRST+u16::from(age.min(3))}
pub fn bounds(age:u8)->([f32;3],[f32;3]){match age{
    0=>([3./16.,0.,3./16.],[13./16.,8./16.,13./16.]),
    1|2=>([1./16.,0.,1./16.],[15./16.,1.,15./16.]),
    _=>([0.;3],[1.;3]),
}}
/// Somente equivalentes existentes de #dirt + farmland.
pub fn support(w:&World,p:IVec3)->bool{
    let below=p+IVec3::new(0,-1,0);
    w.is_resident(p)&&w.is_resident(below)&&matches!(w.get_block(below),DIRT|GRASS|FARMLAND)
}
pub fn place(w:&mut World,p:IVec3)->bool{
    if !support(w,p)||w.get_block(p)!=AIR{return false}
    w.set_block(p,id(0));true
}
pub fn grow(w:&mut World,p:IVec3)->bool{
    let Some(a)=age(w.get_block(p))else{return false};
    if a==3||!support(w,p){return false}
    w.set_block_quiet(p,id(a+1));true
}
pub fn randomly_grow(w:&mut World,p:IVec3,roll:u64)->bool{
    if age(w.get_block(p)).is_none_or(|a|a==3)||roll%5!=0{return false}
    let above=p+IVec3::new(0,1,0);if !w.is_resident(above){return false}
    let (sky,block)=w.get_light(above);sky.max(block)>=9&&grow(w,p)
}
/// Uso manual (sem fortuna) versus quebra: mesmo intervalo original,
/// mas colher preserva o arbusto na idade um.
pub fn harvest(w:&mut World,p:IVec3,roll:u64)->Option<u8>{
    let a=age(w.get_block(p))?;if a<2||!support(w,p){return None}
    w.set_block_quiet(p,id(1));Some(a-1+(roll%2) as u8)
}
pub fn fallback_drops(a:u8,seed:u64,fortune:u16,items:&ItemRegistry)->Vec<ItemStack>{
    if a<2{return Vec::new()}
    let bonus=((seed>>24)%(u64::from(fortune.min(3))+1)) as u8;
    vec![ItemStack::new(items,ITEM_SWEET_BERRIES,a-1+(seed%2)as u8+bonus)]
}
/// Entidade intersecta a célula, não a caixa de seleção. Idade zero
/// freia mas não fere. Evitar varrer células quando não há contato.
pub fn contact(w:&World,body:Aabb)->Option<u8>{
    let lo=body.min.block_pos();let hi=(body.max-Vec3::new(0.00001,0.00001,0.00001)).block_pos();
    let mut highest=None;
    for y in lo.y..=hi.y{for z in lo.z..=hi.z{for x in lo.x..=hi.x{
        if let Some(a)=age(w.get_block(IVec3::new(x,y,z))){
            highest=Some(highest.map_or(a,|b:u8|b.max(a)));
            if a>0{return highest}
        }
    }}}
    highest
}
/// Java verifica deslocamento horizontal em um tick, não a intenção.
pub fn movement_hurts(a:Option<u8>,delta:Vec3)->bool{a.is_some_and(|a|a>0)&&(delta.x.abs()>=0.003||delta.z.abs()>=0.003)}
