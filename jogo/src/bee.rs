//! Colônia de abelhas (frente abelha/mel): comportamento clássico
//! aproximado — capacidade 3, coleta de pólen, saída pela frente,
//! retorno em chuva/noite, polinização, retaliação em grupo e
//! ninho natural em carvalho/bétula com flores perto (geração em
//! generation.rs, registro+abelhas ao inserir o chunk em
//! world.rs). Tempos/raios são aproximações declaradas, não
//! medidos no Java.
//! https://www.minecraft.net/nb-no/article/buzzy-bees-out-now-in-java
//! https://www.minecraft.net/pt-br/article/bee
use crate::{block::{BlockId, FLOWER, CAMPFIRE_LIT},math::{Vec3,IVec3},world::World};
use std::collections::{HashMap,HashSet};
use crate::breeding::{AnimalAge,LOVE_TICKS,COOLDOWN_TICKS,GROW_TICKS,COURT_APPROACH_RANGE,PAIR_RANGE};
pub const HIVE_FIRST:BlockId=BlockId(614);
pub const HIVE_LAST:BlockId=BlockId(629);
pub const MAX_HIVES:usize=1024;
pub const MAX_BEES:usize=3072;
pub const CAPACITY:usize=3;
pub const HONEY_MAX:u8=5;
pub const QA_NECTAR_TICKS:u16=400;
pub const QA_INSIDE_NECTAR:u16=2400;
pub const QA_INSIDE_EMPTY:u16=600;
pub const QA_SHEAR_COUNT:u8=3;
pub const QA_FLOWER_RANGE:i32=5;
pub const QA_SMOKE_RANGE:i32=5;
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct HivePose{pub nest:bool,pub facing:u8,pub full:bool}
impl HivePose{
    pub fn from_id(id:BlockId)->Option<Self>{
        let n=id.0.checked_sub(HIVE_FIRST.0)?;
        (n<16).then(||Self{nest:n<8,facing:(n%4)as u8,full:n%8>=4})
    }
    pub fn id(self)->BlockId{BlockId(HIVE_FIRST.0+if self.nest{0}else{8}+if self.full{4}else{0}+u16::from(self.facing%4))}
    pub fn exit(self,p:IVec3)->IVec3{let(dx,dz)=crate::block::facing_offset(self.facing);p+IVec3::new(dx,0,dz)}
}
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct Hive{pub honey:u8}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
#[repr(u8)]
pub enum Phase{Inside,Seek,Pollinate,Return,Angry,Stung}
impl Phase{pub fn from_u8(v:u8)->Option<Self>{Some(match v{0=>Self::Inside,1=>Self::Seek,2=>Self::Pollinate,3=>Self::Return,4=>Self::Angry,5=>Self::Stung,_=>return None})}}
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct Bee{
    pub id:u32,pub pos:Vec3,pub hive:Option<IVec3>,pub flower:Option<IVec3>,pub phase:Phase,
    pub nectar:bool,pub timer:u16,pub health:f32,pub yaw:f32,pub crop_cooldown:u16,pub fertilized:u8,
}
#[derive(Clone,Debug,Default,PartialEq)]
pub struct Colony{
    pub hives:HashMap<IVec3,Hive>,pub bees:Vec<Bee>,pub next_id:u32,pub tick:u32,
    /// Só estados de idade não adultos; relógio local congela com streaming.
    pub ages:HashMap<u32,BeeAge>,
    pub hive_names:HashMap<IVec3,crate::item::ItemName>,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct BeeAge{pub clock:u64,pub state:AnimalAge}
impl BeeAge{
    fn with(state:AnimalAge)->Self{Self{clock:0,state}}
    pub fn juvenile(self)->bool{matches!(self.state.at(self.clock),AnimalAge::Juvenile{..})}
    fn ready(self)->bool{self.state.ready(self.clock)}
}
#[derive(Default)]
pub struct TickResult{pub changed:Vec<IVec3>,pub stings:u32,pub births:Vec<Vec3>}
fn center(p:IVec3)->Vec3{Vec3::new(p.x as f32+0.5,p.y as f32+0.5,p.z as f32+0.5)}
fn cell(p:Vec3)->IVec3{IVec3::new(p.x.floor()as i32,p.y.floor()as i32,p.z.floor()as i32)}
fn inside_loaded_air(w:&World,p:Vec3)->bool{
    let p=cell(p);w.is_resident(p)&&!w.is_solid(p)&&!crate::block::is_water(w.get_block(p))
}
/// Flores que a abelha usa (pólen): papoula, dente-de-leão, as 11
/// flores novas, flor-olho, azaleia florida e flor-tocha madura.
pub fn is_flower(id:BlockId)->bool{
    matches!(id,FLOWER|crate::block::DANDELION|crate::cavernas::FLOWERING_AZALEA)
        ||crate::vela_corda::is_new_flower(id)
        ||crate::jardim_palido::is_eyeblossom(id)
        ||crate::mobs_novos::ancient_crop(id).is_some_and(|(torch,stage)|torch&&stage==2)
}
fn move_towards(b:&mut Bee,w:&World,target:Vec3)->bool{
    let d=target-b.pos;let dist=d.length();
    if dist<0.13{return true;}
    let step=d*(dist.min(0.10)/dist);
    let next=b.pos+step;
    if inside_loaded_air(w,next){
        b.pos=next;b.yaw=(-d.x).atan2(-d.z);return false;
    }
    // QA route avoids collision; no claim of Java pathfinder equivalence.
    for delta in [Vec3::new(0.,0.1,0.),Vec3::new(step.x,0.,0.),Vec3::new(0.,0.,step.z)]{
        let candidate=b.pos+delta;if delta.length()>0.&&inside_loaded_air(w,candidate){b.pos=candidate;break;}
    }
    false
}
fn flower_near(w:&World,at:IVec3)->Option<IVec3>{
    let mut best=None;
    for dy in -2..=2{for dz in -QA_FLOWER_RANGE..=QA_FLOWER_RANGE{for dx in -QA_FLOWER_RANGE..=QA_FLOWER_RANGE{
        let pos=at+IVec3::new(dx,dy,dz);let dist=dx*dx+dy*dy+dz*dz;
        if w.is_resident(pos)&&is_flower(w.get_block(pos))&&best.is_none_or(|(n,_)|dist<n){best=Some((dist,pos));}
    }}}
    best.map(|(_,p)|p)
}
pub fn smoked(w:&World,p:IVec3)->bool{
    for dy in 1..=QA_SMOKE_RANGE{
        let below=p+IVec3::new(0,-dy,0);
        if !w.is_resident(below){return false;}
        let id=w.get_block(below);
        if id==CAMPFIRE_LIT{return true;}
        if w.is_solid(below){return false;}
    }
    false
}
impl Colony{
    pub fn valid(&self,w:&World)->bool{
        if self.hives.len()>MAX_HIVES||self.bees.len()>MAX_BEES{return false;}
        if self.hives.iter().any(|(&p,h)|!w.is_resident(p)||h.honey>HONEY_MAX||HivePose::from_id(w.get_block(p)).is_none_or(|pose|pose.full!=(h.honey==HONEY_MAX))){return false;}
        let mut ids=HashSet::new();let mut counts=HashMap::new();
        let rows_valid=self.bees.iter().all(|b|{
            let numeric=[b.pos.x,b.pos.y,b.pos.z,b.health,b.yaw].iter().all(|x|x.is_finite())
                &&b.health>0.&&b.health<=10.&&b.fertilized<=10&&b.id<self.next_id
                &&b.pos.y>=0.&&b.pos.y<crate::chunk::WORLD_HEIGHT as f32&&b.pos.x.abs()<30_000_000.&&b.pos.z.abs()<30_000_000.;
            let home=b.hive.is_none_or(|p|self.hives.contains_key(&p));
            let occupancy=if b.phase==Phase::Inside{if let Some(p)=b.hive{let count=counts.entry(p).or_insert(0);*count+=1;*count<=CAPACITY}else{false}}else{true};
            numeric&&home&&occupancy&&ids.insert(b.id)
        });
        rows_valid&&self.hive_names.iter().all(|(p,n)|self.hives.contains_key(p)&&!n.is_empty())&&self.ages.iter().all(|(id,a)|{
            let until=match a.state{AnimalAge::Adult=>return false,AnimalAge::InLove{until}|AnimalAge::Cooldown{until}|AnimalAge::Juvenile{until}=>until};
            ids.contains(id)&&until>a.clock&&until-a.clock<=GROW_TICKS
        })
    }
    pub fn place(&mut self,p:IVec3)->bool{
        if self.hives.len()>=MAX_HIVES||self.hives.contains_key(&p){return false;}
        self.hives.insert(p,Hive::default());true
    }
    pub fn add_inside_qa(&mut self,p:IVec3)->bool{
        if self.bees.len()>=MAX_BEES||self.next_id==u32::MAX||!self.hives.contains_key(&p)||self.bees.iter().filter(|b|b.hive==Some(p)&&b.phase==Phase::Inside).count()>=CAPACITY{return false;}
        self.bees.push(Bee{id:self.next_id,pos:center(p),hive:Some(p),flower:None,phase:Phase::Inside,nectar:false,timer:0,health:10.,yaw:0.,crop_cooldown:0,fertilized:0});self.next_id+=1;true
    }
    pub fn set_level(&mut self,w:&mut World,p:IVec3,level:u8)->bool{
        if level>HONEY_MAX{return false;}let Some(h)=self.hives.get_mut(&p)else{return false;};
        let Some(pose)=HivePose::from_id(w.get_block(p))else{return false;};h.honey=level;
        w.set_block_quiet(p,HivePose{full:level==HONEY_MAX,..pose}.id());true
    }
    /// Remoção normal libera ocupantes; Silk Touch com abelhas deve ser
    /// recusado na QA até as pilhas suportarem o componente minecraft:bees.
    pub fn remove(&mut self,w:&World,p:IVec3,angry:bool){
        // Silk Touch already detached the colony and transferred its
        // contents before removing the voxel. A second removal is not
        // a new attack and must not anger unrelated nearby bees.
        if self.hives.remove(&p).is_none() { return; }
        self.hive_names.remove(&p);
        // Fogueira acesa embaixo acalma também ao quebrar o ninho
        // (fumaça); sem ela, ocupantes, associadas e o grupo perto
        // revidam. Toque Suave (hive_bundle) desvincula antes e
        // não passa por aqui com abelhas associadas.
        let angry=angry&&!smoked(w,p);
        let exit=HivePose::from_id(w.get_block(p)).map_or(p,|pose|pose.exit(p));
        for b in &mut self.bees{
            if b.hive==Some(p){
                if b.phase==Phase::Inside{b.pos=center(exit);b.phase=if angry{Phase::Angry}else{Phase::Seek};}
                else if angry&&b.phase!=Phase::Stung{b.phase=Phase::Angry;}
                b.hive=None;b.timer=0;
            }
        }
        if angry{self.anger_near(center(p));}
    }
    pub fn harvest(&mut self,w:&mut World,p:IVec3)->Option<bool>{
        if self.hives.get(&p)?.honey!=HONEY_MAX{return None;}
        let safe=smoked(w,p);
        if !self.set_level(w,p,0){return None;}
        if !safe{
            let pose=HivePose::from_id(w.get_block(p))?;
            for b in self.bees.iter_mut().filter(|b|b.hive==Some(p)&&b.phase!=Phase::Stung){
                if b.phase==Phase::Inside{let exit=pose.exit(p);b.pos=if w.is_solid(exit){center(p)+Vec3::new(0.,1.,0.)}else{center(exit)};}
                b.phase=Phase::Angry;b.timer=0;
            }
            self.anger_near(center(p));
        }
        Some(safe)
    }
    /// Machine harvest: a full hive releases its occupants with no player
    /// attacker. It does not make external or already-angry bees neutral.
    /// Uses the same emergency exit placement as the approved colony runtime.
    pub fn harvest_dispenser(&mut self,w:&mut World,p:IVec3)->bool{
        let Some(pose)=HivePose::from_id(w.get_block(p))else{return false;};
        if !pose.full||self.hives.get(&p).is_none_or(|h|h.honey!=HONEY_MAX){return false;}
        if !self.set_level(w,p,0){return false;}
        let exit=pose.exit(p);
        let at=if w.is_solid(exit){center(p)+Vec3::new(0.,1.,0.)}else{center(exit)};
        for bee in self.bees.iter_mut().filter(|b|b.hive==Some(p)&&b.phase==Phase::Inside){
            bee.pos=at;bee.phase=Phase::Seek;bee.timer=0;
        }
        true
    }
    pub fn age(&self,id:u32)->AnimalAge{self.ages.get(&id).map_or(AnimalAge::Adult,|a|a.state.at(a.clock))}
    pub fn juvenile(&self,id:u32)->bool{self.ages.get(&id).is_some_and(|a|a.juvenile())}
    /// Item de flor: reproduz/atrai a abelha (mesma lista do pólen).
    pub fn flower_food(item:crate::item::ItemId)->bool{
        matches!(item,crate::item::ITEM_FLOWER|crate::dye_palette::DANDELION_ITEM
            |crate::item::ITEM_TORCHFLOWER|crate::item::ITEM_FLOWERING_AZALEA
            |crate::item::ITEM_CLOSED_EYEBLOSSOM|crate::item::ITEM_OPEN_EYEBLOSSOM)
            ||crate::vela_corda::flower_index_of_item(item).is_some()
    }
    /// Retaliação em grupo: abelhas fora da colmeia num raio de
    /// ~16 blocos do ponto da agressão ficam bravas (clássico).
    /// Quem já ferroou não volta. Devolve quantas bravas novas.
    pub fn anger_near(&mut self,at:Vec3)->usize{
        let mut n=0;
        for b in &mut self.bees{
            if b.phase!=Phase::Inside&&b.phase!=Phase::Stung&&b.phase!=Phase::Angry
                &&(b.pos-at).length()<=16.{
                b.phase=Phase::Angry;b.timer=0;n+=1;
            }
        }
        n
    }
    pub fn feed_qa(&mut self,id:u32,item:crate::item::ItemId)->bool{
        if !Self::flower_food(item)||self.age(id)!=AnimalAge::Adult{return false;}
        if !self.bees.iter().any(|b|b.id==id&&b.health>0.&&!matches!(b.phase,Phase::Inside|Phase::Angry|Phase::Stung)){return false;}
        self.ages.insert(id,BeeAge::with(AnimalAge::InLove{until:LOVE_TICKS}));true
    }
    pub fn tick_qa(&mut self,w:&mut World,day:bool,dry:bool,target:Option<Vec3>)->TickResult{
        self.tick_active_qa(w,day,dry,target,None,|_|true)
    }
    pub fn tick_active_qa(&mut self,w:&mut World,day:bool,dry:bool,target:Option<Vec3>,tempt:Option<Vec3>,active:impl Fn(IVec3)->bool)->TickResult{
        self.tick=self.tick.wrapping_add(1);
        let mut out=TickResult::default();
        if self.bees.is_empty(){return out;}
        let mut occupancy:HashMap<IVec3,usize>=HashMap::new();
        let mut shared_flowers:HashMap<IVec3,IVec3>=HashMap::new();
        for b in &self.bees{
            if let Some(p)=b.hive{
                if b.phase==Phase::Inside{*occupancy.entry(p).or_default()+=1;}
                if let Some(f)=b.flower{if w.is_resident(f)&&is_flower(w.get_block(f)){shared_flowers.entry(p).or_insert(f);}}
            }
        }
        self.advance_ages(&active);
        let busy=if day&&dry{self.court_qa(w,&active,&mut out.births)}else{HashSet::new()};
        let mut completed=Vec::new();
        for b in &mut self.bees{
            if !w.is_resident(cell(b.pos))||!active(cell(b.pos)){continue;}
            b.timer=b.timer.saturating_add(1);
            b.crop_cooldown=b.crop_cooldown.saturating_sub(1);
            if b.phase==Phase::Inside{
                let Some(home)=b.hive else{continue;};
                let Some(pose)=HivePose::from_id(w.get_block(home))else{continue;};
                let delay=if b.nectar{QA_INSIDE_NECTAR}else{QA_INSIDE_EMPTY};
                if !day||!dry||b.timer<delay{continue;}
                let exit=pose.exit(home);
                if !inside_loaded_air(w,center(exit)){continue;}
                if b.nectar{completed.push(home);}
                b.nectar=false;b.fertilized=0;b.phase=Phase::Seek;b.timer=0;b.pos=center(exit);
                let count=occupancy.entry(home).or_default();*count=count.saturating_sub(1);
                continue;
            }
            if b.phase==Phase::Angry{
                if let Some(t)=target{
                    if (t-b.pos).length()<0.75 {out.stings+=1;b.phase=Phase::Stung;b.timer=0;}
                    else{move_towards(b,w,t);}
                }else if b.timer>400{b.phase=Phase::Return;b.timer=0;}
                continue;
            }
            if b.phase==Phase::Stung {
                if b.timer>=1200{b.health=0.;}continue;
            }
            if busy.contains(&b.id){continue;}
            if !day||!dry {b.phase=Phase::Return;}
            else if let Some(t)=tempt.filter(|&t|(t-b.pos).length()<=COURT_APPROACH_RANGE){
                if (t-b.pos).length()>1.5{move_towards(b,w,t);}
                continue;
            }
            match b.phase{
                Phase::Seek=>{
                    if b.flower.is_none_or(|p|!is_flower(w.get_block(p)))&&b.timer%20==1{b.flower=b.hive.and_then(|p|shared_flowers.get(&p).copied()).or_else(||flower_near(w,cell(b.pos)));}
                    if let Some(p)=b.flower{
                        if move_towards(b,w,center(p)+Vec3::new(0.,0.55,0.)){b.phase=Phase::Pollinate;b.timer=0;}
                    }else if b.timer>600{b.phase=Phase::Return;b.timer=0;}
                }
                Phase::Pollinate=>{
                    if b.flower.is_none_or(|p|!is_flower(w.get_block(p))){b.phase=Phase::Seek;b.timer=0;b.flower=None;}
                    else if b.timer>=QA_NECTAR_TICKS{b.nectar=true;b.phase=Phase::Return;b.timer=0;}
                }
                Phase::Return=>{
                    if b.hive.is_none_or(|p|!self.hives.contains_key(&p)||occupancy.get(&p).copied().unwrap_or(0)>=CAPACITY){
                        let best=self.hives.keys().filter(|p|occupancy.get(p).copied().unwrap_or(0)<CAPACITY&&w.is_resident(**p))
                            .min_by_key(|p|((center(**p)-b.pos).length()*100.)as i32).copied();b.hive=best;
                    }
                    let Some(home)=b.hive else{continue;};let Some(pose)=HivePose::from_id(w.get_block(home))else{continue;};
                    let exit=pose.exit(home);if !inside_loaded_air(w,center(exit)){continue;}
                    if move_towards(b,w,center(exit)){
                        b.phase=Phase::Inside;b.pos=center(home);b.timer=0;*occupancy.entry(home).or_default()+=1;
                    }
                }
                _=>{}
            }
            if b.nectar&&b.fertilized<10&&b.crop_cooldown==0{
                let below=cell(b.pos)+IVec3::new(0,-1,0);
                let old=w.get_block(below);
                let next=if let Some(age)=crate::sweet_berry::age(old){
                    (age<3).then(||crate::sweet_berry::id(age+1))
                }else if let Some(stage)=crate::block::wheat_stage(old){
                    (stage<3).then(||crate::block::wheat_block(stage+1))
                }else if let Some((base,stage))=crate::block::crop_stage(old){
                    (stage<3&&base!=crate::block::NETHER_WART_0).then(||crate::block::crop_block(base,stage+1))
                }else{None};
                if let Some(next)=next{w.set_block_quiet(below,next);b.fertilized+=1;b.crop_cooldown=20;out.changed.push(below);}
            }
        }
        let old_count=self.bees.len();self.bees.retain(|b|b.health>0.);
        if self.bees.len()!=old_count&&!self.ages.is_empty(){
            let living:HashSet<_>=self.bees.iter().map(|b|b.id).collect();self.ages.retain(|id,_|living.contains(id));
        }
        for home in completed{
            if let Some(h)=self.hives.get(&home){let level=h.honey+u8::from(h.honey<HONEY_MAX);
                if self.set_level(w,home,level){out.changed.push(home);}
            }
        }
        out
    }
    fn advance_ages(&mut self,active:&impl Fn(IVec3)->bool){
        for b in &self.bees{
            if active(cell(b.pos)){
                if let Some(a)=self.ages.get_mut(&b.id){a.clock=a.clock.saturating_add(1);a.state=a.state.at(a.clock);}
            }
        }
        self.ages.retain(|_,a|a.state!=AnimalAge::Adult);
    }
    fn court_qa(&mut self,w:&World,active:&impl Fn(IVec3)->bool,births:&mut Vec<Vec3>)->HashSet<u32>{
        // Mesma máquina de idade e tempos do curral; voo usa o caminho
        // QA das abelhas, não o navegante terrestre. Sem par através de parede.
        if self.ages.is_empty(){return HashSet::new();}
        use crate::breeding::{COURT_CELL_SIZE,CANDIDATES_PER_CELL};
        let bucket=|p:Vec3|{let p=cell(p);(p.x.div_euclid(COURT_CELL_SIZE),p.y.div_euclid(COURT_CELL_SIZE),p.z.div_euclid(COURT_CELL_SIZE))};
        let mut buckets:HashMap<(i32,i32,i32),Vec<usize>>=HashMap::new();
        let mut candidates=Vec::new();
        for (i,b) in self.bees.iter().enumerate(){
            if active(cell(b.pos))&&!matches!(b.phase,Phase::Inside|Phase::Angry|Phase::Stung)
                &&self.ages.get(&b.id).is_some_and(|a|matches!(a.state.at(a.clock),AnimalAge::InLove{..})){
                let local=buckets.entry(bucket(b.pos)).or_default();
                if local.len()<CANDIDATES_PER_CELL{local.push(i);candidates.push(i);}
            }
        }
        let mut busy=HashSet::new();let mut young=Vec::new();
        for &i in &candidates{
            let a=self.bees[i];
            if busy.contains(&a.id){continue;}
            let (x,y,z)=bucket(a.pos);let mut other:Option<(usize,f32)>=None;
            for dx in -1..=1{for dy in -1..=1{for dz in -1..=1{
                let Some(local)=buckets.get(&(x+dx,y+dy,z+dz))else{continue;};
                for &j in local{
                    if j==i||busy.contains(&self.bees[j].id){continue;}
                    let b=self.bees[j];let d=b.pos-a.pos;let len=d.length();
                    if len>COURT_APPROACH_RANGE||other.is_some_and(|(k,n)|len>n||len==n&&j>=k)||!inside_loaded_air(w,(a.pos+b.pos)*0.5){continue;}
                    if len>0.001&&crate::raycast::raycast_collision(w,a.pos,d*(1./len),len).is_some(){continue;}
                    other=Some((j,len));
                }
            }}}

            let Some((j,dist))=other else{continue;};let b=self.bees[j];
            busy.insert(a.id);busy.insert(b.id);
            let midpoint=(a.pos+b.pos)*0.5;
            if dist<=PAIR_RANGE&&self.ages[&a.id].ready()&&self.ages[&b.id].ready()
                &&self.bees.len()+young.len()<MAX_BEES&&self.next_id<u32::MAX{
                self.ages.insert(a.id,BeeAge::with(AnimalAge::Cooldown{until:COOLDOWN_TICKS}));
                self.ages.insert(b.id,BeeAge::with(AnimalAge::Cooldown{until:COOLDOWN_TICKS}));
                let id=self.next_id;self.next_id+=1;
                young.push(Bee{id,pos:midpoint,hive:None,flower:None,phase:Phase::Seek,nectar:false,timer:0,health:10.,yaw:0.,crop_cooldown:0,fertilized:0});
                self.ages.insert(id,BeeAge::with(AnimalAge::Juvenile{until:GROW_TICKS}));
                births.push(midpoint);
            }else if dist>1.3{
                move_towards(&mut self.bees[i],w,midpoint);move_towards(&mut self.bees[j],w,midpoint);
            }
        }
        self.bees.extend(young);busy
    }
}

/// Arquivo estável por dimensão; sem structs transmutadas.
pub fn encode(c:&Colony)->Vec<u8>{
    let mut out=Vec::new();
    let pos=|out:&mut Vec<u8>,p:Option<IVec3>|{out.push(u8::from(p.is_some()));if let Some(p)=p{for x in [p.x,p.y,p.z]{out.extend_from_slice(&x.to_le_bytes());}}};
    out.extend_from_slice(b"BEE1");
    for v in [c.next_id,c.tick,c.hives.len()as u32,c.bees.len()as u32]{out.extend_from_slice(&v.to_le_bytes());}
    let mut hives:Vec<_>=c.hives.iter().collect();hives.sort_by_key(|(p,_)|(p.x,p.y,p.z));
    for (&p,h) in hives{pos(&mut out,Some(p));out.push(h.honey);}
    let mut bees:Vec<_>=c.bees.iter().collect();bees.sort_by_key(|b|b.id);
    for b in bees{
        out.extend_from_slice(&b.id.to_le_bytes());
        for x in [b.pos.x,b.pos.y,b.pos.z,b.health,b.yaw]{out.extend_from_slice(&x.to_le_bytes());}
        pos(&mut out,b.hive);pos(&mut out,b.flower);
        out.extend_from_slice(&[b.phase as u8,u8::from(b.nectar),b.fertilized]);
        out.extend_from_slice(&b.timer.to_le_bytes());out.extend_from_slice(&b.crop_cooldown.to_le_bytes());
    }
    out
}
pub fn decode(bytes:&[u8],w:&World)->Option<Colony>{
    struct Read<'a>{s:&'a[u8]}
    impl Read<'_>{
        fn take<const N:usize>(&mut self)->Option<[u8;N]>{let b=self.s.get(..N)?.try_into().ok()?;self.s=&self.s[N..];Some(b)}
        fn u8(&mut self)->Option<u8>{Some(self.take::<1>()?[0])}
        fn u16(&mut self)->Option<u16>{Some(u16::from_le_bytes(self.take()?))}
        fn u32(&mut self)->Option<u32>{Some(u32::from_le_bytes(self.take()?))}
        fn f32(&mut self)->Option<f32>{Some(f32::from_le_bytes(self.take()?))}
        fn i32(&mut self)->Option<i32>{Some(i32::from_le_bytes(self.take()?))}
        fn pos(&mut self)->Option<Option<IVec3>>{match self.u8()?{0=>Some(None),1=>Some(Some(IVec3::new(self.i32()?,self.i32()?,self.i32()?))),_=>None}}
    }
    let mut r=Read{s:bytes};if &r.take::<4>()?!=b"BEE1"{return None;}
    let next_id=r.u32()?;let tick=r.u32()?;let h=r.u32()?as usize;let b=r.u32()?as usize;
    if h>MAX_HIVES||b>MAX_BEES{return None;}
    let mut c=Colony{next_id,tick,..Default::default()};
    for _ in 0..h {let p=r.pos()??;let honey=r.u8()?;if c.hives.insert(p,Hive{honey}).is_some(){return None;}}
    for _ in 0..b{
        let id=r.u32()?;let pos=Vec3::new(r.f32()?,r.f32()?,r.f32()?);let health=r.f32()?;let yaw=r.f32()?;
        let hive=r.pos()?;let flower=r.pos()?;let phase=Phase::from_u8(r.u8()?)?;
        let nectar=match r.u8()?{0=>false,1=>true,_=>return None};let fertilized=r.u8()?;
        let timer=r.u16()?;let crop_cooldown=r.u16()?;
        c.bees.push(Bee{id,pos,hive,flower,phase,nectar,timer,health,yaw,crop_cooldown,fertilized});
    }
    if !r.s.is_empty()||!c.valid(w){return None;}
    Some(c)
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::{block::{AIR,STONE,WHEAT_0},save::{game_from_bytes,world_to_bytes,save_version_of,SAVE_VERSION_BEES}};
    fn fixture()->(World,IVec3){
        let mut w=World::new(721);
        let p=IVec3::new(8,150,8);
        w.set_block_quiet(p,HivePose{nest:true,facing:1,full:false}.id());
        w.set_block_quiet(IVec3::new(8,150,12),FLOWER);
        w.set_block_quiet(IVec3::new(8,149,10),WHEAT_0);
        w.set_block_quiet(IVec3::new(8,148,8),CAMPFIRE_LIT);
        (w,p)
    }
    fn advance(w:&mut World,day:bool,dry:bool,n:u32){
        let mut colony=std::mem::take(&mut w.bees);
        for _ in 0..n {colony.tick_qa(w,day,dry,None);}
        w.bees=colony;
    }
    #[test]
    fn abelhas_qa_nascimento_controlado_viagem_lotacao_mel_e_save(){
        let(mut w,p)=fixture();
        for _ in 0..CAPACITY{assert!(w.bees.add_inside_qa(p));}
        assert!(!w.bees.add_inside_qa(p));
        advance(&mut w,false,true,1000);assert!(w.bees.bees.iter().all(|b|b.phase==Phase::Inside));
        advance(&mut w,true,false,50);assert!(w.bees.bees.iter().all(|b|b.phase==Phase::Inside));
        let exit=HivePose::from_id(w.get_block(p)).unwrap().exit(p);
        w.set_block_quiet(exit,STONE);advance(&mut w,true,true,100);assert!(w.bees.bees.iter().all(|b|b.phase==Phase::Inside));
        w.set_block_quiet(exit,AIR);advance(&mut w,true,true,1);assert!(w.bees.bees.iter().all(|b|b.phase==Phase::Seek&&b.pos==center(exit)));
        advance(&mut w,true,true,600);
        assert!(w.bees.bees.iter().all(|b|b.nectar&&b.phase==Phase::Inside));
        let bytes=world_to_bytes(&w);assert_eq!(save_version_of(&bytes),Some(SAVE_VERSION_BEES));
        let mut w2=game_from_bytes(&bytes).unwrap().world;assert_eq!(w2.bees,w.bees);
        advance(&mut w2,true,true,6000);assert_eq!(w2.bees.hives[&p].honey,5);
        assert!(HivePose::from_id(w2.get_block(p)).unwrap().full);
        assert!(crate::block::wheat_stage(w2.get_block(IVec3::new(8,149,10))).unwrap()>0);
        assert!(smoked(&w2,p));
        let mut colony=std::mem::take(&mut w2.bees);
        assert_eq!(colony.harvest(&mut w2,p),Some(true));assert_eq!(colony.harvest(&mut w2,p),None);
        assert_eq!(colony.hives[&p].honey,0);assert!(colony.bees.iter().all(|b|b.phase!=Phase::Angry));
        assert!(colony.set_level(&mut w2,p,5));w2.set_block_quiet(p+IVec3::new(0,-1,0),STONE);
        assert!(!smoked(&w2,p));assert_eq!(colony.harvest(&mut w2,p),Some(false));
        assert!(colony.bees.iter().all(|b|b.phase==Phase::Angry));
        let target=colony.bees[0].pos;
        let before=colony.tick_qa(&mut w2,true,true,Some(target)).stings;
        assert!(before>0);
        let after=colony.bees.iter().filter(|b|b.phase==Phase::Stung).count();
        assert_eq!(after,before as usize);
        let _=colony.tick_qa(&mut w2,true,true,None);
        assert_eq!(colony.bees.iter().filter(|b|b.phase==Phase::Stung).count(),after);
        w2.bees=colony;
        let image=world_to_bytes(&w2);let reopened=game_from_bytes(&image).unwrap().world;
        assert_eq!(reopened.bees,w2.bees);
        let mut damaged=image;let m=damaged.windows(4).position(|s|s==b"BEE1").unwrap();
        damaged[m+12..m+16].copy_from_slice(&u32::MAX.to_le_bytes());let end=damaged.len()-4;
        let crc=crate::texpack::crc32(&damaged[..end]).to_le_bytes();damaged[end..].copy_from_slice(&crc);
        assert!(game_from_bytes(&damaged).is_err()); 
        println!("BEES_QA_CYCLE_OK capacity=3 honey=5 blocked_exit=1 weather=2 smoke=1 unsafe=1 crop=1 reopens=2 corruption=1");
    }
}

/// Sidecar v57: idade/amor/cooldown separados do registro v56 BEE1.
pub fn encode_ages(c:&Colony)->Vec<u8>{
    let mut out=Vec::new();out.extend_from_slice(b"BGR1");out.extend_from_slice(&(c.ages.len()as u32).to_le_bytes());
    let mut records:Vec<_>=c.ages.iter().collect();records.sort_by_key(|(id,_)|**id);
    for (&id,a) in records{
        let (kind,until)=match a.state{AnimalAge::InLove{until}=>(1,until),AnimalAge::Cooldown{until}=>(2,until),AnimalAge::Juvenile{until}=>(3,until),AnimalAge::Adult=>(0,0)};
        out.extend_from_slice(&id.to_le_bytes());out.push(kind);out.extend_from_slice(&a.clock.to_le_bytes());out.extend_from_slice(&until.to_le_bytes());
    }
    out
}
pub fn decode_ages(bytes:&[u8],c:&Colony)->Option<HashMap<u32,BeeAge>>{
    if bytes.get(..4)!=Some(b"BGR1"){return None;}
    let n=u32::from_le_bytes(bytes.get(4..8)?.try_into().ok()?)as usize;
    if n==0||n>MAX_BEES||bytes.len()!=8+21*n{return None;}
    let mut map=HashMap::new();
    for row in bytes[8..].chunks_exact(21){
        let id=u32::from_le_bytes(row[0..4].try_into().ok()?);
        let clock=u64::from_le_bytes(row[5..13].try_into().ok()?);let until=u64::from_le_bytes(row[13..21].try_into().ok()?);
        let (state,max)=match row[4]{1=>(AnimalAge::InLove{until},LOVE_TICKS),2=>(AnimalAge::Cooldown{until},COOLDOWN_TICKS),3=>(AnimalAge::Juvenile{until},GROW_TICKS),_=>return None};
        if until<=clock||until-clock>max||!c.bees.iter().any(|b|b.id==id)||map.insert(id,BeeAge{clock,state}).is_some(){return None;}
    }
    Some(map)
}

#[cfg(test)]
#[test]
fn abelhas_qa_cria_flor_pareamento_idade_e_reabertura(){
    use crate::{block::STONE,item::ITEM_FLOWER,save::{game_from_bytes,world_to_bytes,save_version_of,SAVE_VERSION_BEES,SAVE_VERSION_BEE_AGES}};
    let mut w=World::new(571);
    let at=IVec3::new(8,150,8);
    w.set_block_quiet(at,HivePose{nest:true,facing:1,full:false}.id());
    w.set_block_quiet(IVec3::new(8,149,10),STONE);
    assert!(w.bees.add_inside_qa(at));assert!(w.bees.add_inside_qa(at));
    w.bees.bees[0].phase=Phase::Seek;w.bees.bees[0].pos=Vec3::new(8.5,150.5,10.5);
    w.bees.bees[1].phase=Phase::Seek;w.bees.bees[1].pos=Vec3::new(9.5,150.5,10.5);
    let support=IVec3::new(5,150,8);w.set_block_quiet(support,STONE);
    let frame=crate::item_frame::ItemFrame::placed(support+IVec3::new(0,0,-1),IVec3::new(0,0,-1)).unwrap();
    let items=crate::item::ItemRegistry::new();assert!(w.place_item_frame(frame));
    assert!(w.insert_frame_item(frame,crate::item::ItemStack::new(&items,crate::item::ITEM_HONEYCOMB,1),&items));
    let old=world_to_bytes(&w);assert_eq!(save_version_of(&old),Some(SAVE_VERSION_BEES));
    assert!(game_from_bytes(&old).unwrap().world.bees.ages.is_empty());
    let mut c=std::mem::take(&mut w.bees);
    let lure=Vec3::new(8.5,150.5,13.5);
    let before=(c.bees[0].pos-lure).length();
    for _ in 0..5{c.tick_active_qa(&mut w,true,true,None,Some(lure),|_|true);}
    assert!((c.bees[0].pos-lure).length()<before);
    assert!(c.feed_qa(0,ITEM_FLOWER));assert!(!c.feed_qa(0,ITEM_FLOWER));
    assert!(c.feed_qa(1,ITEM_FLOWER));
    for _ in 0..20{assert!(c.tick_qa(&mut w,true,true,None).births.is_empty());}
    let frozen=c.ages.clone();
    for _ in 0..100{c.tick_active_qa(&mut w,true,true,None,None,|_|false);}
    assert_eq!(c.ages,frozen);
    w.bees=c;
    let mid=world_to_bytes(&w);assert_eq!(save_version_of(&mid),Some(SAVE_VERSION_BEE_AGES));
    let mut w=game_from_bytes(&mid).unwrap().world;assert_eq!(w.bees.ages,frozen);
    let mut c=std::mem::take(&mut w.bees);
    let mut births=0;
    for _ in 0..50{births+=c.tick_qa(&mut w,true,true,None).births.len();}
    assert_eq!(births,1);assert_eq!(c.bees.len(),3);
    assert!(c.juvenile(2));assert!(matches!(c.age(0),AnimalAge::Cooldown{..}));
    assert!(!c.feed_qa(0,ITEM_FLOWER));assert!(!c.feed_qa(2,ITEM_FLOWER));
    // Teste monotônico de maturação, sem depender de frames ou acelerar
    // o cenário real. O relógio da cria já avançou nos ticks restantes.
    let remaining=match c.age(2){AnimalAge::Juvenile{until}=>until-c.ages[&2].clock,_=>unreachable!()};
    for _ in 0..remaining-1{c.advance_ages(&|_|true);}
    assert!(c.juvenile(2));c.advance_ages(&|_|true);assert!(!c.juvenile(2));
    w.bees=c;let final_bytes=world_to_bytes(&w);
    assert_eq!(save_version_of(&final_bytes),Some(SAVE_VERSION_BEES));
    let back=game_from_bytes(&final_bytes).unwrap().world;
    assert_eq!(back.bees.bees.len(),3);assert!(back.bees.ages.is_empty());
    assert_eq!(back.item_frames()[0].content.unwrap().item,crate::item::ITEM_HONEYCOMB);
    let mut corrupt=mid;let m=corrupt.windows(4).position(|s|s==b"BGR1").unwrap();
    corrupt[m+8..m+12].copy_from_slice(&u32::MAX.to_le_bytes());let end=corrupt.len()-4;
    let crc=crate::texpack::crc32(&corrupt[..end]).to_le_bytes();corrupt[end..].copy_from_slice(&crc);
    assert!(game_from_bytes(&corrupt).is_err());
    // Um casal em amor não atravessa parede para procriar.
    let mut wall=World::new(572);
    let nest=IVec3::new(8,150,8);wall.set_block_quiet(nest,HivePose{nest:true,facing:1,full:false}.id());
    wall.set_block_quiet(IVec3::new(9,150,10),STONE);
    wall.bees.add_inside_qa(nest);wall.bees.add_inside_qa(nest);
    for (i,b) in wall.bees.bees.iter_mut().enumerate(){b.phase=Phase::Seek;b.pos=Vec3::new(8.5+i as f32*2.,150.5,10.5);}
    let mut c=std::mem::take(&mut wall.bees);c.feed_qa(0,ITEM_FLOWER);c.feed_qa(1,ITEM_FLOWER);
    for _ in 0..90{assert!(c.tick_qa(&mut wall,true,true,None).births.is_empty());}
    assert_eq!(c.bees.len(),2);
    println!("BEES_BREED_STATE_OK parents=2 baby=1 mature_ticks=24000 frozen=100 reopens=3 corruption=1 lure=1 wall=1");
}

#[cfg(test)]
#[test]
fn abelha_grupo_revida_fogueira_acalma_flores_novas_e_morte_pos_ferroada(){
    use crate::block::{AIR,STONE};
    // Flores novas servem de pólen e de comida/reprodução.
    assert!(is_flower(crate::vela_corda::flower_block(0)));
    assert!(is_flower(crate::cavernas::FLOWERING_AZALEA));
    assert!(Colony::flower_food(crate::vela_corda::flower_item(3)));
    assert!(Colony::flower_food(crate::item::ITEM_TORCHFLOWER));

    let mut w=World::new(31337);
    let p=IVec3::new(8,150,8);
    w.set_block_quiet(p,HivePose{nest:true,facing:1,full:false}.id());
    for _ in 0..3{assert!(w.bees.add_inside_qa(p));}
    // Uma associada fora, perto; outra longe (>16) não revida.
    let mut c=std::mem::take(&mut w.bees);
    c.bees[2].phase=Phase::Seek;c.bees[2].hive=None;c.bees[2].pos=Vec3::new(30.5,150.5,8.5);
    w.bees=c;
    // Quebrar o ninho sem fogueira: ocupantes + grupo perto bravos.
    w.set_block_quiet(p,AIR);
    assert_eq!(w.bees.bees.iter().filter(|b|b.phase==Phase::Angry).count(),2);
    assert_eq!(w.bees.bees[2].phase,Phase::Seek);
    // anger_near direto (ferir uma abelha): só quem está perto.
    let mut w2=World::new(31338);
    w2.set_block_quiet(p,HivePose{nest:false,facing:1,full:false}.id());
    for _ in 0..3{assert!(w2.bees.add_inside_qa(p));}
    let mut c=std::mem::take(&mut w2.bees);
    for (i,b) in c.bees.iter_mut().enumerate(){
        b.phase=Phase::Seek;b.pos=Vec3::new(8.5+i as f32*10.,150.5,10.5);
    }
    assert_eq!(c.anger_near(Vec3::new(8.5,150.5,10.5)),2);
    w2.bees=c;
    // Com fogueira acesa embaixo, quebrar não enfurece ninguém.
    let mut w3=World::new(31339);
    w3.set_block_quiet(p,HivePose{nest:true,facing:1,full:false}.id());
    w3.set_block_quiet(p+IVec3::new(0,-2,0),CAMPFIRE_LIT);
    for _ in 0..3{assert!(w3.bees.add_inside_qa(p));}
    assert!(smoked(&w3,p));
    w3.set_block_quiet(p,AIR);
    assert!(w3.bees.bees.iter().all(|b|b.phase!=Phase::Angry));
    // Fogueira apagada/bloqueada não acalma.
    let mut w4=World::new(31340);
    w4.set_block_quiet(p,HivePose{nest:true,facing:1,full:false}.id());
    w4.set_block_quiet(p+IVec3::new(0,-1,0),STONE);
    w4.set_block_quiet(p+IVec3::new(0,-2,0),CAMPFIRE_LIT);
    for _ in 0..3{assert!(w4.bees.add_inside_qa(p));}
    w4.set_block_quiet(p,AIR);
    assert_eq!(w4.bees.bees.iter().filter(|b|b.phase==Phase::Angry).count(),3);
    // Ferroada: depois de ferroar, a abelha morre (~60 s).
    let mut w5=World::new(31341);
    w5.set_block_quiet(p,HivePose{nest:false,facing:1,full:false}.id());
    assert!(w5.bees.add_inside_qa(p));
    let mut c=std::mem::take(&mut w5.bees);
    c.bees[0].phase=Phase::Angry;c.bees[0].pos=Vec3::new(8.5,150.5,10.5);
    let r=c.tick_qa(&mut w5,true,true,Some(Vec3::new(8.5,150.5,10.5)));
    assert_eq!(r.stings,1);
    assert_eq!(c.bees[0].phase,Phase::Stung);
    for _ in 0..1300{c.tick_qa(&mut w5,true,true,None);}
    assert!(c.bees.is_empty());
    // Polinização acelera baga doce também.
    let mut w6=World::new(31342);
    let berry=IVec3::new(8,149,10);
    w6.set_block_quiet(berry,crate::sweet_berry::id(0));
    w6.set_block_quiet(p,HivePose{nest:false,facing:1,full:false}.id());
    assert!(w6.bees.add_inside_qa(p));
    let mut c=std::mem::take(&mut w6.bees);
    c.bees[0].phase=Phase::Return;c.bees[0].nectar=true;
    c.bees[0].pos=Vec3::new(8.5,150.5,10.5);
    c.tick_qa(&mut w6,true,true,None);
    assert_eq!(crate::sweet_berry::age(w6.get_block(berry)),Some(1));
    println!("ABELHA_GRUPO_OK quebra_sem_fogueira=2 longe_poupada=1 ferir_grupo=2 fogueira_acalma=1 bloqueada_nao=1 ferroada_morte=1 baga_polinizada=1 flores_novas=4");
}
