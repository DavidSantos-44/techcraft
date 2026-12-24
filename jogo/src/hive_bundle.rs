//! Componente de colônia transportável (candidata QA).
//! Java 1.20.5 documenta minecraft:bees, ticks_in_hive e aplicação
//! do componente ao colocar ninho/colmeia; 1.15.2 confirma Toque Suave
//! sem agressão. Preserva mel e dados de ocupantes sem código Mojang.
//! https://www.minecraft.net/ja-jp/article/minecraft-java-edition-1-20-5
//! https://www.minecraft.net/pt-br/article/minecraft-java-edition-1-15-2
use crate::{bee::{Bee,BeeAge,HivePose,Phase,CAPACITY,MAX_BEES,MAX_HIVES,HONEY_MAX},
    breeding::{AnimalAge,LOVE_TICKS,COOLDOWN_TICKS,GROW_TICKS},dimension::Dimension,
    item::{ItemId,ItemRegistry,ItemStack,ITEM_BEE_NEST,ITEM_BEEHIVE},
    math::{IVec3,Vec3},world::World,block::AIR};
use std::{collections::{BTreeMap,HashSet},num::NonZeroU16};
pub const MAX_PACKED_HIVES:usize=4096;
pub const QA_SEED:u64=60101;
const MARKERS:[(IVec3,crate::block::BlockId);3]=[
    (IVec3::new(1,140,1),crate::block::EMERALD_BLOCK),
    (IVec3::new(2,140,1),crate::block::DIAMOND_BLOCK),
    (IVec3::new(3,140,1),crate::block::GOLD_BLOCK),
];
pub fn mark_arena(w:&mut World){
    assert_eq!(w.seed,QA_SEED);assert_eq!(w.dimension,Dimension::Overworld);
    for (p,id) in MARKERS{w.set_block_quiet(p,id);}
}
pub fn qa_scope(w:&World)->bool{
    w.seed==QA_SEED&&w.dimension==Dimension::Overworld&&MARKERS.iter().all(|&(p,id)|w.is_resident(p)&&w.get_block(p)==id)
}

#[derive(Clone,Copy,Debug,PartialEq,Eq,Hash,PartialOrd,Ord)]
pub struct HiveBundleId(NonZeroU16);
impl HiveBundleId{
    pub fn new(raw:u16)->Option<Self>{if raw==u16::MAX{None}else{NonZeroU16::new(raw).map(Self)}}
    pub const fn get(self)->u16{self.0.get()}
}
pub fn hive_item(item:ItemId)->bool{matches!(item,ITEM_BEE_NEST|ITEM_BEEHIVE)}
#[derive(Clone,Debug,PartialEq)]
pub struct PackedBee{
    pub nectar:bool,pub timer:u16,pub health:f32,pub yaw:f32,pub flower:Option<IVec3>,
    pub crop_cooldown:u16,pub fertilized:u8,pub age:Option<BeeAge>,
}
impl PackedBee{
    fn valid(&self)->bool{
        self.health.is_finite()&&(0.<self.health&&self.health<=10.)&&self.yaw.is_finite()&&self.fertilized<=10
            &&self.flower.is_none_or(|p|p.y>=0&&p.y<crate::chunk::WORLD_HEIGHT&&p.x.abs_diff(0)<30_000_000&&p.z.abs_diff(0)<30_000_000)
            &&self.age.is_none_or(|a|{
                let (until,max)=match a.state{
                    AnimalAge::InLove{until}=>(until,LOVE_TICKS),AnimalAge::Cooldown{until}=>(until,COOLDOWN_TICKS),
                    AnimalAge::Juvenile{until}=>(until,GROW_TICKS),AnimalAge::Adult=>return false};
                until>a.clock&&until-a.clock<=max
            })
    }
}
#[derive(Clone,Debug,PartialEq)]
pub struct PackedHive{
    pub nest:bool,pub honey:u8,pub source:Dimension,pub bees:Vec<PackedBee>,
}
impl PackedHive{
    pub fn item(&self)->ItemId{if self.nest{ITEM_BEE_NEST}else{ITEM_BEEHIVE}}
    fn valid(&self)->bool{self.honey<=HONEY_MAX&&self.bees.len()<=CAPACITY&&self.bees.iter().all(PackedBee::valid)}
}
#[derive(Clone,Debug,PartialEq)]
pub struct HiveBundles{
    pub(crate) next:u32,pub(crate) records:BTreeMap<HiveBundleId,PackedHive>,
}
impl Default for HiveBundles{fn default()->Self{Self{next:1,records:BTreeMap::new()}}}
impl HiveBundles{
    pub fn has_archive(&self)->bool{self.next!=1||!self.records.is_empty()}
    pub fn len(&self)->usize{self.records.len()}
    pub fn get(&self,id:HiveBundleId)->Option<&PackedHive>{self.records.get(&id)}
    fn can_reserve(&self)->bool{self.records.len()<MAX_PACKED_HIVES&&(1..u16::MAX as u32).contains(&self.next)}
    fn reserve(&mut self,bundle:PackedHive)->Option<HiveBundleId>{
        if !self.can_reserve()||!bundle.valid(){return None;}
        let id=HiveBundleId::new(self.next as u16)?;if self.records.contains_key(&id){return None;}self.next+=1;
        self.records.insert(id,bundle);Some(id)
    }
    pub fn valid_claim(&self,stack:ItemStack)->bool{
        let Some(id)=stack.hive_payload else{return true;};
        self.records.get(&id).is_some_and(|b|b.item()==stack.item&&stack.count==1&&stack.durability.is_none()
            &&stack.shulker_box.is_none()&&stack.enchants.is_empty()&&!stack.name.is_some_and(|n|n.is_empty()))
    }
    pub fn validate(&self)->bool{
        (1..=u16::MAX as u32).contains(&self.next)&&self.records.len()<=MAX_PACKED_HIVES
            &&self.records.iter().all(|(id,b)|(id.get()as u32)<self.next&&b.valid()&&(b.honey>0||!b.bees.is_empty()))
    }
    /// Registros não referenciados são mantidos inacessíveis, nunca
    /// reutilizados automaticamente. Um item destruído não ressuscita.
    pub fn validate_claims(&self,stacks:impl IntoIterator<Item=ItemStack>)->bool{
        if !self.validate(){return false;}
        let mut seen=HashSet::new();
        stacks.into_iter().all(|s|self.valid_claim(s)&&s.hive_payload.is_none_or(|id|seen.insert(id)))
    }
}
/// Transação: primeiro prova registro/capacidade, então retira ocupantes
/// e rompe o bloco. Abelhas fora do ninho não se tornam agressivas.
pub fn extract(world:&mut World,at:IVec3,bundles:&mut HiveBundles,items:&ItemRegistry)->Option<ItemStack>{
    let pose=HivePose::from_id(world.get_block(at))?;
    let h=*world.bees.hives.get(&at)?;
    if pose.full!=(h.honey==HONEY_MAX){return None;}
    let mut occupants=Vec::new();let mut ids=HashSet::new();
    for b in world.bees.bees.iter().filter(|b|b.hive==Some(at)&&b.phase==Phase::Inside){
        if !ids.insert(b.id){return None;}
        occupants.push(PackedBee{nectar:b.nectar,timer:b.timer,health:b.health,yaw:b.yaw,flower:b.flower,
            crop_cooldown:b.crop_cooldown,fertilized:b.fertilized,age:world.bees.ages.get(&b.id).copied()});
    }
    let bundle=PackedHive{nest:pose.nest,honey:h.honey,source:world.dimension,bees:occupants};
    if !bundle.valid(){return None;}
    let item=bundle.item();
    let payload=if bundle.honey!=0||!bundle.bees.is_empty(){Some(bundles.reserve(bundle)?)}else{None};
    world.bees.bees.retain(|b|!ids.contains(&b.id));
    world.bees.ages.retain(|id,_|!ids.contains(id));
    // Remove vínculo externo sem agressão de Toque Suave.
    for b in &mut world.bees.bees{if b.hive==Some(at){b.hive=None;}}
    world.bees.hives.remove(&at);
    let name=world.bees.hive_names.remove(&at);
    world.set_block(at,AIR);
    let mut stack=ItemStack::new(items,item,1);stack.hive_payload=payload;stack.name=name;Some(stack)
}
/// Colocar consome exatamente uma identidade; atribui IDs locais novos
/// para evitar colisões entre dimensões. Retira do depósito só após êxito.
pub fn place(world:&mut World,at:IVec3,facing:u8,stack:ItemStack,bundles:&mut HiveBundles)->bool{
    let Some(id)=stack.hive_payload else{return false;};
    if !bundles.valid_claim(stack)||facing>=4||!world.is_resident(at)||!world.get_block(at).is_air()
        ||world.bees.hives.contains_key(&at)||world.bees.hive_names.contains_key(&at){return false;}
    let Some(bundle)=bundles.get(id).cloned()else{return false;};
    if world.bees.hives.len()>=MAX_HIVES||world.bees.bees.len()+bundle.bees.len()>MAX_BEES
        ||world.bees.next_id>u32::MAX-bundle.bees.len()as u32{return false;}
    let pose=HivePose{nest:bundle.nest,facing,full:bundle.honey==HONEY_MAX};
    world.set_block(at,pose.id());
    if world.get_block(at)!=pose.id(){return false;}
    let Some(h)=world.bees.hives.get_mut(&at)else{world.set_block(at,AIR);return false;};
    h.honey=bundle.honey;
    if let Some(name)=stack.name{world.bees.hive_names.insert(at,name);}
    for packed in bundle.bees{
        let id=world.bees.next_id;world.bees.next_id+=1;
        world.bees.bees.push(Bee{id,pos:Vec3::new(at.x as f32+0.5,at.y as f32+0.5,at.z as f32+0.5),hive:Some(at),
            flower:if world.dimension==bundle.source{packed.flower}else{None},phase:Phase::Inside,nectar:packed.nectar,timer:packed.timer,
            health:packed.health,yaw:packed.yaw,crop_cooldown:packed.crop_cooldown,fertilized:packed.fertilized});
        if let Some(age)=packed.age{world.bees.ages.insert(id,age);}
    }
    bundles.records.remove(&id);true
}
pub fn encode(store:&HiveBundles)->Vec<u8>{
    let mut out=b"HVB1".to_vec();out.extend_from_slice(&store.next.to_le_bytes());out.extend_from_slice(&(store.records.len()as u32).to_le_bytes());
    for (&id,h) in &store.records{
        out.extend_from_slice(&id.get().to_le_bytes());out.extend_from_slice(&[u8::from(h.nest),h.honey,h.source.id(),h.bees.len()as u8]);
        for b in &h.bees{
            out.push(u8::from(b.nectar));out.extend_from_slice(&b.timer.to_le_bytes());
            out.extend_from_slice(&b.health.to_le_bytes());out.extend_from_slice(&b.yaw.to_le_bytes());
            out.push(u8::from(b.flower.is_some()));if let Some(p)=b.flower{for x in [p.x,p.y,p.z]{out.extend_from_slice(&x.to_le_bytes());}}
            out.extend_from_slice(&b.crop_cooldown.to_le_bytes());out.push(b.fertilized);
            if let Some(age)=b.age{
                let (tag,until)=match age.state{AnimalAge::InLove{until}=>(1,until),AnimalAge::Cooldown{until}=>(2,until),AnimalAge::Juvenile{until}=>(3,until),AnimalAge::Adult=>(0,0)};
                out.push(tag);out.extend_from_slice(&age.clock.to_le_bytes());out.extend_from_slice(&until.to_le_bytes());
            }else{out.push(0);}
        }
    }
    out
}
pub fn decode(data:&[u8])->Option<HiveBundles>{
    struct R<'a>{s:&'a[u8]}
    impl R<'_>{
        fn take<const N:usize>(&mut self)->Option<[u8;N]>{let a=self.s.get(..N)?.try_into().ok()?;self.s=&self.s[N..];Some(a)}
        fn u8(&mut self)->Option<u8>{Some(self.take::<1>()?[0])}
        fn u16(&mut self)->Option<u16>{Some(u16::from_le_bytes(self.take()?))}
        fn u32(&mut self)->Option<u32>{Some(u32::from_le_bytes(self.take()?))}
        fn u64(&mut self)->Option<u64>{Some(u64::from_le_bytes(self.take()?))}
        fn i32(&mut self)->Option<i32>{Some(i32::from_le_bytes(self.take()?))}
        fn f32(&mut self)->Option<f32>{Some(f32::from_le_bytes(self.take()?))}
        fn flag(&mut self)->Option<bool>{match self.u8()?{0=>Some(false),1=>Some(true),_=>None}}
    }
    let mut r=R{s:data};if &r.take::<4>()?!=b"HVB1"{return None;}
    let next=r.u32()?;let count=r.u32()?as usize;if count>MAX_PACKED_HIVES{return None;}
    let mut store=HiveBundles{next,records:BTreeMap::new()};let mut last=0;
    for _ in 0..count{
        let raw=r.u16()?;if raw<=last{return None;}last=raw;let id=HiveBundleId::new(raw)?;
        let nest=r.flag()?;let honey=r.u8()?;let source=Dimension::from_id(r.u8()?)?;
        let n=r.u8()?as usize;if n>CAPACITY{return None;}
        let mut bees=Vec::with_capacity(n);
        for _ in 0..n{
            let nectar=r.flag()?;let timer=r.u16()?;let health=r.f32()?;let yaw=r.f32()?;
            let flower=if r.flag()?{Some(IVec3::new(r.i32()?,r.i32()?,r.i32()?))}else{None};
            let crop_cooldown=r.u16()?;let fertilized=r.u8()?;
            let tag=r.u8()?;let age=if tag==0{None}else{
                let clock=r.u64()?;let until=r.u64()?;let state=match tag{1=>AnimalAge::InLove{until},2=>AnimalAge::Cooldown{until},3=>AnimalAge::Juvenile{until},_=>return None};
                Some(BeeAge{clock,state})
            };
            bees.push(PackedBee{nectar,timer,health,yaw,flower,crop_cooldown,fertilized,age});
        }
        store.records.insert(id,PackedHive{nest,honey,source,bees});
    }
    if !r.s.is_empty()||!store.validate(){return None;}
    Some(store)
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::{block::STONE,item::{Inventory,ItemName,ITEM_BEE_NEST},save::{self,PlayerSave,SaveExtras,SAVE_VERSION_HIVE_BUNDLES},
        survival::{SurvivalState,GameMode},storage::ChestState,weather::Weather,tech::TechState};
    use std::collections::HashMap;
    fn pack(w:&mut World,p:IVec3,store:&mut HiveBundles,items:&ItemRegistry)->ItemStack{
        w.set_block_quiet(p,HivePose{nest:true,facing:1,full:false}.id());
        w.bees.hives.get_mut(&p).unwrap().honey=3;
        assert!(w.bees.add_inside_qa(p));assert!(w.bees.add_inside_qa(p));
        let n=w.bees.bees.len();let id=w.bees.bees[n-2].id;
        w.bees.bees[n-2].nectar=true;w.bees.bees[n-2].timer=821;w.bees.bees[n-2].health=7.5;
        w.bees.bees[n-2].flower=Some(p+IVec3::new(1,0,0));
        w.bees.ages.insert(id,BeeAge{clock:17,state:AnimalAge::Juvenile{until:24000}});
        w.bees.hive_names.insert(p,ItemName::new("Ninho do Açude").unwrap());
        extract(w,p,store,items).unwrap()
    }
    #[test]
    fn colmeia_toque_suave_qa_colonia_id_e_dimensao(){
        let items=ItemRegistry::new();let mut w=World::new(QA_SEED);mark_arena(&mut w);
        let mut store=HiveBundles::default();let p=IVec3::new(8,160,8);
        let stack=pack(&mut w,p,&mut store,&items);let id=stack.hive_payload.unwrap();
        assert!(w.get_block(p).is_air());assert!(w.bees.bees.is_empty());
        let record=store.get(id).unwrap();assert_eq!(record.honey,3);assert_eq!(record.bees.len(),2);
        assert_eq!(record.bees[0].timer,821);assert_eq!(record.bees[0].health,7.5);
        let archive=encode(&store);assert_eq!(decode(&archive).unwrap(),store);
        assert!(decode(&archive[..archive.len()-1]).is_none());
        assert!(!store.validate_claims([stack,stack]));
        assert!(!store.validate_claims([ItemStack{count:2,..stack}]));
        assert!(!store.validate_claims([ItemStack{item:ITEM_BEEHIVE,..stack}]));
        let mut inv=Inventory::new();inv.slots[0]=Some(ItemStack::new(&items,ITEM_BEE_NEST,64));
        assert!(inv.add(stack,&items).is_none());assert_eq!(inv.slots[0].unwrap().count,64);assert_eq!(inv.slots[1],Some(stack));
        let mut destination=World::new_dimension(QA_SEED,Dimension::Infernal);
        let at=IVec3::new(8,160,8);destination.set_block_quiet(at+IVec3::new(0,-1,0),STONE);
        let prior=IVec3::new(9,160,8);destination.set_block_quiet(prior,HivePose{nest:false,facing:0,full:false}.id());destination.bees.add_inside_qa(prior);
        assert!(place(&mut destination,at,2,stack,&mut store));
        assert_eq!(destination.bees.hives[&at].honey,3);assert_eq!(destination.bees.bees.len(),3);
        assert_eq!(destination.bees.bees[1].health,7.5);assert_eq!(destination.bees.bees[1].timer,821);assert_eq!(destination.bees.bees[1].flower,None);
        assert_eq!(destination.bees.ages[&1].clock,17);
        assert_eq!(destination.bees.hive_names[&at].as_str(),"Ninho do Açude");
        let mut state=SurvivalState::new();state.hive_bundles=store.clone();
        let pos=Vec3::new(at.x as f32+0.5,at.y as f32+1.,at.z as f32+0.5);
        let player=PlayerSave::new(pos,0.,0.,pos,state);
        let bytes=save::game_to_bytes(&destination,Some(&player),&HashMap::new());
        let restored=save::game_from_bytes(&bytes).unwrap();
        assert_eq!(restored.world.bees.hive_names,destination.bees.hive_names);
        assert_eq!(restored.world.bees.ages,destination.bees.ages);
        assert_eq!(destination.bees.bees[0].hive,Some(prior));
        assert!(!place(&mut destination,at+IVec3::new(0,0,1),2,stack,&mut store));assert!(store.get(id).is_none());
        // A nova extração recebe identidade inédita e mantém nome/idade.
        let next=extract(&mut destination,at,&mut store,&items).unwrap();assert_ne!(next.hive_payload,Some(id));
        assert_eq!(next.name,stack.name);assert_eq!(store.get(next.hive_payload.unwrap()).unwrap().bees[0].age.unwrap().clock,17);
        println!("HIVE_BUNDLE_CORE_OK bees=2 honey=3 age=1 dims=2 name=1 duplicate_rejected=3");
    }

    fn extras<'a>(f:&'a HashMap<IVec3,crate::furnace::FurnaceState>,ch:&'a HashMap<IVec3,ChestState>,
        buttons:&'a HashMap<IVec3,f32>,enc:&'a HashMap<IVec3,crate::enchant::EnchantingState>,anv:&'a HashMap<IVec3,crate::enchant::AnvilState>,
        tech:Option<&'a TechState>)->SaveExtras<'a>{
        SaveExtras{furnaces:f,chests:ch,button_timers:buttons,enchanting:enc,anvils:anv,tech,village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None}
    }
    #[test]
    fn colmeia_toque_suave_qa_v60_portadores_dimensao_e_falha_atomica(){
        let items=ItemRegistry::new();let mut w=World::new(QA_SEED);mark_arena(&mut w);
        let mut store=HiveBundles::default();
        let stacks:Vec<_>=(0..8).map(|i|pack(&mut w,IVec3::new(5+i,160,8),&mut store,&items)).collect();
        let mut st=SurvivalState::new();st.mode=GameMode::Survival;st.hive_bundles=store;
        st.inventory.slots[0]=Some(stacks[0]);st.set_offhand(Some(stacks[1]),&items).unwrap();
        st.replace_ender_slot(0,Some(stacks[2]),&items).unwrap();
        // Chão, moldura, chest da outra dimensão, bigorna e buffer cinético.
        w.set_drop_records(&[crate::drops::DroppedItem::from_block(stacks[3],IVec3::new(8,160,10))],&items).unwrap();
        let support=IVec3::new(8,160,11);w.set_block_quiet(support,STONE);
        let frame=crate::item_frame::ItemFrame::placed(support+IVec3::new(0,0,1),IVec3::new(0,0,1)).unwrap();
        assert!(w.place_item_frame(frame));assert!(w.insert_frame_item(frame,stacks[4],&items));
        let mut other=World::new_dimension(QA_SEED,Dimension::Infernal);let chest_pos=IVec3::new(8,160,8);
        other.set_block_quiet(chest_pos,crate::block::CHEST);let mut chest=ChestState::new();chest.slots[0]=Some(stacks[5]);
        let mut other_ch=HashMap::new();other_ch.insert(chest_pos,chest);
        let anvil_pos=IVec3::new(9,160,8);w.set_block_quiet(anvil_pos,crate::block::ANVIL);
        let mut anv=HashMap::new();let mut a=crate::enchant::AnvilState::new();a.left=Some(stacks[6]);anv.insert(anvil_pos,a);
        let hopper_pos=IVec3::new(10,160,10);w.set_block_quiet(hopper_pos,crate::block::HOPPER);
        let mut tech=TechState::new();tech.kinetic.ensure_node(hopper_pos).hopper_buffer=Some(stacks[7]);
        let f=HashMap::new();let ch=HashMap::new();let buttons=HashMap::new();let enc=HashMap::new();let empty_anv=HashMap::new();
        let extra=extras(&f,&ch,&buttons,&enc,&anv,Some(&tech));let oe=extras(&f,&other_ch,&buttons,&enc,&empty_anv,None);
        let pos=Vec3::new(8.5,161.,10.5);let mut player=PlayerSave::new(pos,0.,0.,pos,st);
        let bytes=save::game_to_bytes_dimensions(QA_SEED,&w,Some(&player),&extra,&[(&other,&oe)]);
        assert_eq!(save::save_version_of(&bytes),Some(SAVE_VERSION_HIVE_BUNDLES));
        let back=save::game_from_bytes(&bytes).unwrap();let p=back.player.as_ref().unwrap();
        assert_eq!(p.survival.hive_bundles,player.survival.hive_bundles);
        assert_eq!(p.survival.inventory.slots[0],Some(stacks[0]));assert_eq!(p.survival.offhand(),Some(stacks[1]));
        assert_eq!(p.survival.ender_storage().unwrap().slots[0],Some(stacks[2]));
        assert_eq!(back.world.drop_records()[0].stack,stacks[3]);assert_eq!(back.world.item_frames()[0].content,Some(stacks[4]));
        assert_eq!(back.others[0].chests[&chest_pos].slots[0],Some(stacks[5]));assert_eq!(back.anvils[&anvil_pos].left,Some(stacks[6]));
        assert_eq!(back.tech.kinetic.nodes[&hopper_pos].hopper_buffer,Some(stacks[7]));
        let path=std::env::temp_dir().join(format!("tc-hive-qa-{}-v60.dvxl",std::process::id()));
        let _=std::fs::remove_file(&path);
        save::save_game_dimensions_weather(QA_SEED,&w,&player,&extra,&[(&other,&oe)],&Weather::new(QA_SEED),&path).unwrap();
        let before=std::fs::read(&path).unwrap();
        player.survival.inventory.slots[1]=Some(stacks[3]); // referência também está no chão
        assert!(save::save_game_dimensions_weather(QA_SEED,&w,&player,&extra,&[(&other,&oe)],&Weather::new(QA_SEED),&path).is_err());
        assert_eq!(std::fs::read(&path).unwrap(),before);
        std::fs::remove_file(&path).unwrap();
        println!("HIVE_BUNDLE_SAVE_OK carriers=8 dims=2 version=60 reopened=1 duplicate_rejected=1 prior_unchanged=1");
    }
}

#[cfg(test)]
#[test]
fn colmeia_toque_suave_qa_caixa_shulker_funil_e_metadados(){
    use crate::{item::{ItemName,Inventory},shulker_box::{ShulkerBoxes,BoxAnchor},save::{self,PlayerSave,SaveExtras,shulker_box_profile::{self,HopperExtension}},
        survival::SurvivalState,tech::TechState,block::STONE};
    use std::collections::HashMap;
    let items=ItemRegistry::new();let mut w=World::new(QA_SEED);mark_arena(&mut w);
    let mut store=HiveBundles::default();
    let make=|w:&mut World,store:&mut HiveBundles,p:IVec3|{
        w.set_block_quiet(p,HivePose{nest:true,facing:1,full:false}.id());
        w.bees.add_inside_qa(p);extract(w,p,store,&items).unwrap()
    };
    let a=make(&mut w,&mut store,IVec3::new(6,160,6));
    let b=make(&mut w,&mut store,IVec3::new(7,160,6));
    // Metadados únicos nunca fundem nem entram em agregação digital.
    let mut plain=Some(ItemStack::new(&items,ITEM_BEE_NEST,1));
    assert_eq!(crate::tech::insert_into_slot(&mut plain,a,&items),0);
    let mut occupied=Some(a);assert_eq!(crate::tech::insert_into_slot(&mut occupied,plain.unwrap(),&items),0);
    assert!(!crate::digital::is_storable(&a));
    assert_eq!(crate::hud::creative_pick(Some(a),&items,ITEM_BEE_NEST,false),Some(a));
    let mut inv=Inventory::new();assert!(!inv.pick_block(a,true));
    let named=crate::enchant::anvil_preview(a,None,"Ninho da casa",&items).unwrap().output;
    assert_eq!(named.hive_payload,a.hive_payload);assert_eq!(named.name,ItemName::new("Ninho da casa"));
    // Caixa empacotada com colônia e extensão do funil v37 no mesmo arquivo.
    let mut boxes=ShulkerBoxes::default();let box_id=boxes.create_packed().unwrap();
    let p=IVec3::new(8,160,8);w.set_block_quiet(p+IVec3::new(0,-1,0),STONE);
    let mut box_stack=Some(ItemStack{shulker_box:Some(box_id),..ItemStack::new(&items,crate::item::ITEM_SHULKER_BOX,1)});
    boxes.place_from_slot(&mut w,p,&mut box_stack,&items).unwrap();
    let anchor=BoxAnchor{dimension:w.dimension,pos:p};assert!(boxes.insert(anchor,named,&items).is_none());
    let drop=boxes.break_into_drop(&mut w,p,&items).unwrap();
    let mut st=SurvivalState::new();st.hive_bundles=store;st.inventory.slots[0]=Some(drop.stack);
    let pos=Vec3::new(8.5,161.,10.5);let player=PlayerSave::new(pos,0.,0.,pos,st);
    let hopper=IVec3::new(9,160,8);w.set_block_quiet(hopper,crate::block::HOPPER);
    let mut tech=TechState::new();tech.kinetic.ensure_node(hopper);
    let f=HashMap::new();let ch=HashMap::new();let buttons=HashMap::new();let enc=HashMap::new();let anv=HashMap::new();
    let extras=SaveExtras{furnaces:&f,chests:&ch,button_timers:&buttons,enchanting:&enc,anvils:&anv,tech:Some(&tech),
        village:None,endgame:None,structures:None,brewing:None,wither:None,beacons:None};
    let bytes=save::game_to_bytes_extras(&w,Some(&player),&extras);
    let bindings=shulker_box_profile::collect_bindings(&player,[(&w,&ch)]).unwrap();
    let rows=[HopperExtension{dimension:w.dimension.id(),pos:hopper,tail:[Some(b),None,None,None]}];
    let profile=shulker_box_profile::seal_with_hoppers(&bytes,&boxes,&bindings,&rows,&items).unwrap();
    let (back,stored)=shulker_box_profile::open(&profile,&items).unwrap();
    assert_eq!(stored.contents(box_id).unwrap().slots[0],Some(named));
    assert_eq!(back.tech.kinetic.nodes[&hopper].hopper_slots_qa()[1],Some(b));
    assert_eq!(back.player.unwrap().survival.hive_bundles,player.survival.hive_bundles);
    let duplicated=[HopperExtension{dimension:w.dimension.id(),pos:hopper,tail:[Some(named),None,None,None]}];
    assert!(shulker_box_profile::seal_with_hoppers(&bytes,&boxes,&bindings,&duplicated,&items).is_err());
    println!("HIVE_BUNDLE_CARRIERS_OK shulker=1 hopper_tail=1 digital_refused=1 merge_refused=2 creative_guard=1 rename=1 duplicates=1");
}

#[cfg(test)]
#[test]
fn colmeia_toque_suave_qa_identidade_compacta(){
    #[allow(dead_code)]
    struct LegacyStack{
        item:crate::item::ItemId,count:u8,durability:Option<u16>,
        enchants:crate::enchant::EnchantSet,name:Option<crate::item::ItemName>,
        shulker_box:Option<crate::shulker_box::BoxId>,
    }
    assert_eq!(std::mem::size_of::<Option<HiveBundleId>>(),2);
    #[allow(dead_code)]
    struct CommonStack{
        item:crate::item::ItemId,count:u8,durability:Option<u16>,
        enchants:crate::enchant::EnchantSet,name:Option<crate::item::ItemName>,
        trim:Option<crate::ferraria::Trim>,shulker_box:Option<crate::shulker_box::BoxId>,
        hive_payload:Option<HiveBundleId>,fish_bucket_health:Option<crate::cod::BucketFishHealth>,
    }
    let old=std::mem::size_of::<LegacyStack>();let common=std::mem::size_of::<CommonStack>();let new=std::mem::size_of::<ItemStack>();
    // Keep the pre-Feather common-layout limit unchanged. The deliberately
    // QA-only typed carrier must pay exactly its own four bytes, no more.
    assert!(common<=old+4);
    #[cfg(feature="qa-item-components-live")]
    {
        assert_eq!(std::mem::size_of::<crate::item::ItemComponents>(),4);
        assert_eq!(new,common+4,"unexpected typed-carrier layout growth");
    }
    #[cfg(not(feature="qa-item-components-live"))]
    assert_eq!(new,common);
    println!("HIVE_BUNDLE_SIZE_OK old={} new={} option=2",old,new);
    println!("HIVE_BUNDLE_TYPED_LAYOUT_OK common={} typed_delta={} ordinary_limit={}",common,new-common,old+4);
}

#[cfg(test)]
#[test]
fn silk_touch_detaches_without_group_anger_with_or_without_smoke() {
    use crate::block::{CAMPFIRE_LIT,AIR};
    let items=ItemRegistry::new();
    let p=IVec3::new(8,160,8);
    for smoke in [false,true] {
        let mut w=World::new(QA_SEED);
        w.set_block_quiet(p,HivePose{nest:true,facing:1,full:false}.id());
        if smoke { w.set_block_quiet(p+IVec3::new(0,-2,0),CAMPFIRE_LIT); }
        for _ in 0..3 {assert!(w.bees.add_inside_qa(p));}
        let mut outside=w.bees.bees[2];
        outside.phase=Phase::Seek;
        outside.pos=Vec3::new(10.5,160.5,8.5);
        w.bees.bees[2]=outside;
        // Another nearby bee not associated with this hive should not
        // receive anger either; preserve phase/identity when breaking Silk.
        let other=p+IVec3::new(3,0,0);
        w.set_block_quiet(other,HivePose{nest:false,facing:0,full:false}.id());
        assert!(w.bees.add_inside_qa(other));
        w.bees.bees[3].phase=Phase::Seek;
        let nearby=w.bees.bees[3];
        let mut store=HiveBundles::default();
        let stack=extract(&mut w,p,&mut store,&items).unwrap();
        assert!(w.get_block(p).is_air());
        assert_eq!(store.get(stack.hive_payload.unwrap()).unwrap().bees.len(),2);
        let mut expected=outside;expected.hive=None;
        assert_eq!(w.bees.bees,[expected,nearby]);
        // Normal destruction still releases occupant(s) and reacts to
        // smoke, including group anger for the now detached nearby bee.
        w.set_block_quiet(other,AIR);
        assert_eq!(w.bees.bees[0].phase,Phase::Angry);
        assert!(w.bees.bees.iter().all(|b|b.hive.is_none()));
    }
    println!("HIVE_SILK_NO_GROUP_ANGER_OK smoke_variants=2 normal_anger=2 preserved_nearby=2");
}
