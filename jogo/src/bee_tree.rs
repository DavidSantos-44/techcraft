//! Candidata restrita a mundo QA: Java 1.15.2 documenta 5% de ninho
//! em carvalho/bétula cultivados com flor a até 2 blocos no mesmo Y.
//! https://www.minecraft.net/pt-br/article/minecraft-java-edition-1-15-2
//! O TechCraft só tem muda/carvalho nesta frente. Métrica diagonal,
//! posição/facing do decorador e 3 ocupantes são escolhas QA, não
//! equivalência medida em Java 1.21.1. Nenhuma geração ampla ativada.
use crate::{bee::{HivePose,CAPACITY,MAX_BEES,MAX_HIVES},block::{BlockId,FLOWER,DANDELION,LOG,LEAVES,GOLD_BLOCK,DIAMOND_BLOCK,EMERALD_BLOCK},dimension::Dimension,math::IVec3,world::World};
pub const QA_SEED:u64=58101;
const MARKERS:[(IVec3,BlockId);3]=[
    (IVec3::new(1,140,1),GOLD_BLOCK),
    (IVec3::new(2,140,1),DIAMOND_BLOCK),
    (IVec3::new(3,140,1),EMERALD_BLOCK),
];
pub fn mark_arena(w:&mut World){
    assert_eq!(w.seed,QA_SEED);assert_eq!(w.dimension,Dimension::Overworld);
    for (p,id) in MARKERS{w.set_block_quiet(p,id);}
}
pub fn in_scope(w:&World)->bool{
    w.seed==QA_SEED&&w.dimension==Dimension::Overworld&&MARKERS.iter().all(|&(p,id)|w.is_resident(p)&&w.get_block(p)==id)
}
pub fn near_flower(w:&World,p:IVec3)->bool{
    // Mesma altura e raio euclidiano 2. A documentação não descreve
    // diagonais do detalhe Java 1.21.1; este contorno fica só QA.
    for dz in -2..=2{for dx in -2..=2{
        if dx*dx+dz*dz>4{continue;}
        let at=p+IVec3::new(dx,0,dz);
        if w.is_resident(at)&&matches!(w.get_block(at),FLOWER|DANDELION){return true;}
    }}
    false
}
pub fn chance_qa(draw:u64)->bool{draw%20==0}
pub fn candidate(w:&World,root:IVec3,tree:&[(IVec3,BlockId)])->Option<(IVec3,HivePose)>{
    if !in_scope(w)||!near_flower(w,root)||w.bees.hives.len()>=MAX_HIVES
        ||w.bees.bees.len()+CAPACITY>MAX_BEES||w.bees.next_id>u32::MAX-CAPACITY as u32{return None;}
    let future=|p:IVec3|tree.iter().find(|(at,_)|*at==p).map_or_else(||w.get_block(p),|(_,id)|*id);
    let mut trunk:Vec<_>=tree.iter().filter_map(|&(p,id)|(id==LOG).then_some(p)).collect();
    trunk.sort_by_key(|p|std::cmp::Reverse(p.y));
    for log in trunk{
        for face in [1u8,0,2,3]{
            let(dx,dz)=crate::block::facing_offset(face);
            let p=log+IVec3::new(dx,0,dz);
            let pose=HivePose{nest:true,facing:face,full:false};
            let exit=pose.exit(p);let overhead=p+IVec3::new(0,1,0);
            if w.is_resident(p)&&w.is_resident(exit)&&w.is_resident(overhead)
                &&future(p).is_air()&&future(exit).is_air()&&future(overhead)==LEAVES{
                return Some((p,pose));
            }
        }
    }
    None
}
