//! Inventário privado de 8 slots (MerchantEntity Java 1.21.1) e
//! uma primeira atividade de cultivo residente: trigo, cenoura, batata.
//! QA explícito por mundo; não altera comércio nem outros mundos.
use std::collections::{HashMap,HashSet};
use crate::{block::{self,BlockId,FARMLAND,AIR},drops::DroppedItem,farming,
    item::{ItemId,ItemStack,ItemRegistry,ITEM_WHEAT,ITEM_SEEDS,ITEM_CARROT,ITEM_POTATO,ITEM_BREAD,ITEM_BEETROOT},
    math::{IVec3,Vec3},mobs::{Mob,MobKind,MobState},village::{Profession,PoiKind},world::World};
pub const SLOTS:usize=8;
pub const MAX_WORKERS:usize=4;
pub const MAX_DROP_PROBES:usize=64;
const MAX_CROP_PROBES:usize=27;
const STEP_SECS:f32=0.25; // orçamento desta adaptação, não duração Java.
const PICKUP_RADIUS:f32=1.25;
const WORK_REACH:f32=1.8;
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct PrivateInventory{pub slots:[Option<ItemStack>;SLOTS]}
impl Default for PrivateInventory{fn default()->Self{Self{slots:[None;SLOTS]}}}
pub fn gatherable(item:ItemId)->bool{matches!(item,ITEM_WHEAT|ITEM_SEEDS|ITEM_CARROT|ITEM_POTATO|ITEM_BREAD|ITEM_BEETROOT)}
pub fn valid_stack(s:ItemStack)->bool{
    #[cfg(feature="qa-item-components-live")]
    if !s.components.is_empty(){return false;}
    gatherable(s.item)&&(1..=64).contains(&s.count)&&s.durability.is_none()
        &&s.enchants.is_empty()&&s.trim.is_none()&&s.shulker_box.is_none()&&s.hive_payload.is_none()&&s.fish_bucket_health.is_none()
}
impl PrivateInventory{
    pub fn is_empty(&self)->bool{self.slots.iter().all(Option::is_none)}
    pub fn valid(&self)->bool{self.slots.iter().flatten().all(|&s|valid_stack(s))}
    pub fn count(&self,item:ItemId)->u32{self.slots.iter().flatten().filter(|s|s.item==item).map(|s|u32::from(s.count)).sum()}
    /// Insere só o que cabe, devolve quantidade real restante na entidade.
    /// Nome distinto preserva pilha distinta; sem copiar metadata.
    pub fn insert(&mut self,mut s:ItemStack)->u8{
        if !valid_stack(s){return s.count;}
        for t in self.slots.iter_mut().flatten(){
            if (ItemStack{count:1,..*t})== (ItemStack{count:1,..s}){
                let n=s.count.min(64-t.count);t.count+=n;s.count-=n;
                if s.count==0{return 0;}
            }
        }
        for slot in &mut self.slots{if slot.is_none(){*slot=Some(s);return 0;}}
        s.count
    }
    fn first_seed(&self)->Option<(usize,ItemId)>{
        self.slots.iter().enumerate().find_map(|(i,s)|s.filter(|s|valid_stack(*s)&&matches!(s.item,ITEM_SEEDS|ITEM_CARROT|ITEM_POTATO)).map(|s|(i,s.item)))
    }
    fn consume(&mut self,i:usize,item:ItemId)->bool{
        let Some(s)=self.slots.get_mut(i).and_then(Option::as_mut)else{return false;};
        if s.item!=item||s.count==0{return false;}
        s.count-=1;if s.count==0{self.slots[i]=None;}true
    }
}
#[derive(Clone,Debug,Default)]
pub struct FarmState{
    pub inventories:HashMap<u64,PrivateInventory>,
    timer:f32,worker_cursor:usize,drop_cursors:HashMap<u64,usize>,
}
#[derive(Clone,Debug,Default)]
pub struct FarmReport{pub changed:Vec<IVec3>,pub picked:u32,pub harvested:u32,pub planted:u32,pub workers:usize,pub crop_probes:usize,pub drop_probes:usize}
fn farmer(m:&Mob,world:&World,player:Vec3)->bool{
    m.kind==MobKind::Villager&&m.health.is_finite()&&m.health>0.&&
    m.villager.is_some_and(|v|v.profession==Some(Profession::Farmer))&&
    world.is_resident(m.pos.block_pos())&&(m.pos-player).length()<80.
}
fn working(m:&Mob)->bool{
    m.state==MobState::Work||(m.state==MobState::Wander&&m.villager.and_then(|v|v.poi).is_some_and(|p|p.kind==PoiKind::Farm))
}
pub fn mature(id:BlockId)->bool{
    block::wheat_stage(id)==Some(3)||matches!(block::crop_stage(id),Some((block::CARROT_0|block::POTATO_0,3)))
}
fn farmland(w:&World,p:IVec3)->bool{
    p.y>0&&w.is_resident(p)&&w.is_resident(p+IVec3::new(0,-1,0))&&w.get_block(p+IVec3::new(0,-1,0))==FARMLAND
}
fn accessible(w:&World,m:&Mob,p:IVec3)->bool{
    let center=Vec3::new(p.x as f32+0.5,p.y as f32+0.5,p.z as f32+0.5);
    let origin=m.pos+Vec3::new(0.,0.9,0.);
    let d=center-origin;
    d.length()<=WORK_REACH&&
        crate::raycast::raycast_solid(w,origin,d,d.length()).is_none_or(|hit|hit.block==p)
}
pub fn harvest(world:&mut World,m:&Mob,p:IVec3,items:&ItemRegistry,drops:&mut Vec<DroppedItem>)->bool{
    if !farmland(world,p)||!accessible(world,m,p){return false;}
    let id=world.get_block(p);
    if !mature(id){return false;}
    // A mesma tabela de loot do bloco quebrado normalmente. Nada é
    // creditado diretamente: o fazendeiro precisa coletar a entidade.
    let def=*world.registry.get(id);
    let stacks=crate::survival::block_drops(id,&def,p,None,items,None,true);
    world.set_block(p,AIR);
    for stack in stacks{if stack.count>0{drops.push(DroppedItem::from_block(stack,p));}}
    true
}
pub fn plant(world:&mut World,m:&Mob,p:IVec3,inv:&mut PrivateInventory)->bool{
    if !farmland(world,p)||world.get_block(p)!=AIR||!accessible(world,m,p){return false;}
    let Some((slot,item))=inv.first_seed()else{return false;};
    let result=if item==ITEM_SEEDS{farming::plant_seeds(world,p)}else{farming::plant_crop(world,p,item)};
    if result{
        // O slot já foi validado nesta transação; não há outro mutator.
        assert!(inv.consume(slot,item));
    }
    result
}
impl FarmState{
    pub fn cleanup(&mut self,mobs:&[Mob]){
        // Só remove registros de moradores realmente ausentes da lista
        // persistente desta dimensão, não chunks frios.
        if self.inventories.is_empty()&&self.drop_cursors.is_empty(){return;}
        let alive:HashSet<_>=mobs.iter().filter(|m|m.kind==MobKind::Villager&&m.health>0.).map(|m|m.id).collect();
        self.inventories.retain(|id,inv|!inv.is_empty()&&alive.contains(id));
        self.drop_cursors.retain(|id,_|alive.contains(id));
    }
    pub fn tick(&mut self,world:&mut World,mobs:&[Mob],drops:&mut Vec<DroppedItem>,items:&ItemRegistry,player:Vec3,is_day:bool,dt:f32)->FarmReport{
        let mut report=FarmReport::default();
        self.timer=(self.timer-dt.max(0.)).max(0.);
        if self.timer>0.{return report;}
        if mobs.is_empty(){self.cleanup(mobs);return report;}
        self.timer=STEP_SECS;
        self.cleanup(mobs);
        // Cursor circular avança inclusive sobre mobs ignorados. Não
        // monopoliza orçamento pelos IDs menores.
        let mut examined=0;
        let mut remaining_drops=MAX_DROP_PROBES;
        while examined<mobs.len()&&report.workers<MAX_WORKERS{
            let i=self.worker_cursor%mobs.len();self.worker_cursor=(i+1)%mobs.len();examined+=1;
            let m=&mobs[i];let a_farmer=farmer(m,world,player);
            let can_breed_pickup=world.villager_breed.is_some()&&m.kind==MobKind::Villager&&!m.is_juvenile()
                &&m.health>0.&&m.villager.is_some()&&world.is_resident(m.pos.block_pos())&&(m.pos-player).length()<80.;
            if !a_farmer&&!can_breed_pickup{continue;}
            report.workers+=1;
            // Cursor por trabalhador evita sincronizar a mesma faixa
            // de entidades com o mesmo ID para sempre. 16 por aldeão,
            // teto compartilhado 64 por passo, inclusive itens alheios.
            let loops=drops.len().min(MAX_DROP_PROBES/MAX_WORKERS).min(remaining_drops);
            let cursor=self.drop_cursors.entry(m.id).or_default();
            for _ in 0..loops{
                if drops.is_empty(){break;}
                let j=*cursor%drops.len();*cursor=j+1;
                remaining_drops-=1;report.drop_probes+=1;
                let d=&drops[j];
                if d.pickup_delay>0.||!valid_stack(d.stack)||
                    (!world.villager_breed.is_some()&&matches!(d.stack.item,ITEM_BREAD|ITEM_BEETROOT))||
                    (!a_farmer&&crate::villager_breed::food_value(d.stack.item)==0)||!world.is_resident(d.pos.block_pos())||
                    (d.pos-(m.pos+Vec3::new(0.,0.5,0.))).length()>PICKUP_RADIUS{continue;}
                let n=d.stack.count;
                let left=self.inventories.entry(m.id).or_default().insert(d.stack);
                report.picked+=u32::from(n-left);
                if left==0{drops.swap_remove(j);*cursor=j;}else{drops[j].stack.count=left;}
            }
            if !is_day||!a_farmer||!working(m){continue;}
            let p=m.pos.block_pos();let mut candidates=[None;MAX_CROP_PROBES];let mut n=0;
            for dy in -1..=1{for dz in -1..=1{for dx in -1..=1{
                let c=p+IVec3::new(dx,dy,dz);report.crop_probes+=1;
                if !farmland(world,c)||!accessible(world,m,c){continue;}
                let id=world.get_block(c);
                if mature(id)||id==AIR{candidates[n]=Some((c,mature(id)));n+=1;}
            }}}
            // Colhe um alvo maduro real; só depois planta em terra
            // vazia. O efeito é serial por trabalhador, não há duas
            // colheitas da mesma cultura no mesmo passo.
            if let Some(c)=candidates.iter().flatten().find_map(|(p,ready)|ready.then_some(*p)){
                if harvest(world,m,c,items,drops){report.harvested+=1;report.changed.push(c);continue;}
            }
            if let Some(inv)=self.inventories.get_mut(&m.id){
                if let Some(c)=candidates.iter().flatten().find_map(|(p,ready)|(!ready).then_some(*p)){
                    if plant(world,m,c,inv){report.planted+=1;report.changed.push(c);}
                }
            }
        }
        self.inventories.retain(|_,v|!v.is_empty());
        report
    }
}
