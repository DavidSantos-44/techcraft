//! Java 1.21.1 timed lingering potion contents and AreaEffectCloud.
//! Unsupported instant/custom potion contents remain fail-closed.
use crate::{alchemy::{EffectKind,PotionKind,PotionSpec,PotionVariant},item::ItemId,math::{Aabb,Vec3}};
pub const FIRST:u16=936;
pub const LAST_RESERVED:u16=969;
const NAMES:[&str;30]=[
    "pocao persistente de cura","pocao persistente de cura ii","pocao persistente de dano","pocao persistente de dano ii",
    "pocao persistente de regeneracao","pocao persistente de regeneracao longa","pocao persistente de regeneracao ii",
    "pocao persistente de forca","pocao persistente de forca longa","pocao persistente de forca ii",
    "pocao persistente de velocidade","pocao persistente de velocidade longa","pocao persistente de velocidade ii",
    "pocao persistente de resistencia ao fogo","pocao persistente de resistencia ao fogo longa",
    "pocao persistente de visao noturna","pocao persistente de visao noturna longa",
    "pocao persistente de respiracao aquatica","pocao persistente de respiracao aquatica longa",
    "pocao persistente de fraqueza","pocao persistente de fraqueza longa",
    "pocao persistente de veneno","pocao persistente de veneno longa","pocao persistente de veneno ii",
    "pocao persistente de lentidao","pocao persistente de lentidao longa","pocao persistente de lentidao iv",
    "pocao persistente de salto","pocao persistente de salto longa","pocao persistente de salto ii",
];
pub fn definition(id:ItemId)->Option<&'static crate::tipped_arrow::ArrowDef>{
    crate::tipped_arrow::definition(ItemId(crate::tipped_arrow::FIRST.checked_add(id.0.checked_sub(FIRST)?)?))
}
pub fn name(id:ItemId)->Option<&'static str>{definition(id)?;NAMES.get(id.0.checked_sub(FIRST)? as usize).copied()}
pub fn ids()->impl Iterator<Item=ItemId>{(0..NAMES.len()).map(|i|ItemId(FIRST+i as u16)).filter(|&id|definition(id).is_some())}
pub fn tipped(id:ItemId)->Option<ItemId>{definition(id)?;Some(ItemId(crate::tipped_arrow::FIRST+id.0-FIRST))}
fn variant(d:&crate::tipped_arrow::ArrowDef)->PotionVariant{
    if d.key.starts_with("long_"){PotionVariant::Extended}else if d.key.starts_with("strong_"){PotionVariant::Strong}else{PotionVariant::Base}
}
pub fn splash_equivalent(id:ItemId)->Option<ItemId>{
    let d=definition(id)?;Some(crate::alchemy::potion_item(PotionSpec{kind:PotionKind::Effect(d.kind),variant:variant(d),splash:true}))
}
pub fn from_splash(item:ItemId)->Option<ItemId>{
    let s=crate::alchemy::potion_spec(item)?;if !s.splash{return None;}
    ids().find(|&id|definition(id).is_some_and(|d|s.kind==PotionKind::Effect(d.kind)&&s.variant==variant(d)))
}
pub fn effect(item:ItemId)->Option<(EffectKind,u8,u32)>{
    let d=definition(item)?;Some((d.kind,d.amplifier,d.potion_ticks/4))
}
pub fn item_for_name(n:&str)->Option<ItemId>{ids().find(|&id|name(id)==Some(n))}

pub const WAIT:u16=10;
pub const DURATION:u16=600;
pub const REAPPLY:u16=20;
pub const CHECK:u16=5;
pub const SHRINK:f32=-3./600.;
pub const ON_USE:f32=-0.5;
pub const MIN_RADIUS:f32=0.5;

#[derive(Clone,Debug)]
pub struct Cloud{
    pub pos:Vec3,
    pub item:ItemId,
    pub age:u16,
    pub radius:f32,
    pub removed:bool,
    pub owner:crate::endgame::ProjectileOrigin,
    // Vanilla NBT does not save this victim map. Keep it only while active.
    victims:Vec<(u64,u16)>,
}
impl Cloud{
    pub fn new(pos:Vec3,item:ItemId)->Option<Self>{definition(item)?;Some(Self{pos,item,age:0,radius:3.,removed:false,owner:crate::endgame::ProjectileOrigin::Player,victims:Vec::new()})}
    pub fn alive(&self)->bool{!self.removed}
    pub fn waiting(&self)->bool{self.age<WAIT}
    pub fn tick(&mut self){
        if self.removed{return;}
        self.age+=1;
        if self.age>=WAIT+DURATION{self.removed=true;return;}
        if !self.waiting(){self.radius+=SHRINK;if self.radius<MIN_RADIUS{self.removed=true;}}
        if self.age%CHECK==0{self.victims.retain(|(_,until)|*until>self.age);}
    }
    pub fn bounds(&self)->Aabb{crate::breath::cloud_bounds(self.pos,self.radius)}
    pub fn offer(&self,id:u64,target:Aabb)->bool{
        self.alive()&&!self.waiting()&&self.age%CHECK==0&&!self.victims.iter().any(|(x,until)|*x==id&&*until>self.age)
        &&crate::breath::cloud_contact(self.pos,self.radius,target)
    }
    /// Only an eligible living target consumes radius and gets cooldown.
    pub fn consume(&mut self,id:u64){
        self.victims.push((id,self.age+REAPPLY));self.radius+=ON_USE;
        if self.radius<MIN_RADIUS{self.removed=true;}
    }
}
#[derive(Clone,Debug,Default)]
pub struct Clouds{
    pub clouds:Vec<Cloud>,
    elapsed:f32,
    nonce:u64,
    loaded_flights:bool,
}
impl Clouds{
    pub fn launch_nonce(&mut self)->u64{self.nonce=self.nonce.wrapping_add(1);self.nonce}
    pub fn emit(&mut self,pos:Vec3,item:ItemId)->bool{
        if self.clouds.len()>=64{return false;}
        if let Some(c)=Cloud::new(pos,item){self.clouds.push(c);true}else{false}
    }
    pub fn tick(&mut self,dt:f32,apply:impl FnMut(&mut Cloud)){self.tick_with_visual(dt,apply,|_|{});}
    pub fn tick_with_visual(&mut self,dt:f32,mut apply:impl FnMut(&mut Cloud),mut visual:impl FnMut(&Cloud)){
        if self.clouds.is_empty(){self.elapsed=0.;return;}
        self.elapsed+=dt.clamp(0.,0.25);
        while self.elapsed+1e-6>=0.05{
            self.elapsed=(self.elapsed-0.05).max(0.);
            for c in &mut self.clouds{c.tick();if c.alive(){visual(c);if !c.waiting()&&c.age%CHECK==0{apply(c);}}}
            self.clouds.retain(Cloud::alive);
        }
    }
}

/// ThrowablePotionItem.shootFromRotation: offset −20° in Java's
/// downward-positive pitch, speed .5 blocks/tick, inaccuracy1. Engine
/// coordinates use upward-positive pitch and blocks/s.
pub fn launch_velocity(yaw:f32,pitch:f32,shooter:Vec3,on_ground:bool,mut uniform:impl FnMut()->f64)->Vec3{
    let (sy,cy)=yaw.sin_cos();let cp=pitch.cos();
    let d=Vec3::new(-sy*cp,(pitch+20f32.to_radians()).sin(),-cy*cp).normalized();
    let mut tri=||((uniform()-uniform())*0.0172275)as f32;
    (d+Vec3::new(tri(),tri(),tri()))*10.+Vec3::new(shooter.x,if on_ground{0.}else{shooter.y},shooter.z)
}

/// V108: exact prior DVXL, typed cloud rows and flight count. Java NBT
/// saves age and radius but not per-victim cooldown map.
use crate::{dimension::Dimension,endgame::{EndgameState,ProjectileKind,ProjectileOrigin},save::{SaveGame,SaveError,save_version_of},texpack::crc32};
pub(crate) const VERSION:u32=108;
pub(crate) fn valid_loaded_flight(game:&SaveGame)->bool{
    let valid=|state:&EndgameState|flight_count(state)==0||state.lingering.loaded_flights;
    valid(&game.endgame)&&game.others.iter().all(|d|valid(&d.endgame))
}
fn flight_count(s:&EndgameState)->usize{s.projectiles.iter().filter(|p|p.kind==ProjectileKind::SplashPotion&&p.item.is_some_and(|i|definition(i).is_some())).count()}
pub(crate) fn wrap<'a>(mut base:Vec<u8>,states:impl IntoIterator<Item=(Dimension,&'a EndgameState)>)->Vec<u8>{
    let mut rows:Vec<_>=states.into_iter().filter(|(_,s)|!s.lingering.clouds.is_empty()||flight_count(s)>0).collect();
    if rows.is_empty(){return base;}
    rows.sort_by_key(|(d,_)|d.id());
    let mut payload=b"LNG1".to_vec();payload.push(rows.len()as u8);
    for (dim,s) in rows{
        payload.push(dim.id());payload.extend_from_slice(&(flight_count(s)as u16).to_le_bytes());
        payload.extend_from_slice(&s.lingering.elapsed.to_le_bytes());
        payload.extend_from_slice(&(s.lingering.clouds.len()as u16).to_le_bytes());
        for c in &s.lingering.clouds{
            for v in [c.pos.x,c.pos.y,c.pos.z,c.radius]{payload.extend_from_slice(&v.to_le_bytes());}
            payload.extend_from_slice(&c.item.0.to_le_bytes());payload.extend_from_slice(&c.age.to_le_bytes());
            // Only player-produced clouds for this front. Unsupported
            // producers fail validation rather than acquire a false owner.
            payload.push(u8::from(c.owner==ProjectileOrigin::Player&&!c.removed));
        }
    }
    let inner=save_version_of(&base).unwrap();base.truncate(base.len()-4);
    base.extend_from_slice(&payload);base.extend_from_slice(&(payload.len()as u32).to_le_bytes());
    base.extend_from_slice(&inner.to_le_bytes());base.extend_from_slice(b"LGF1");
    base[4..8].copy_from_slice(&VERSION.to_le_bytes());base.extend_from_slice(&crc32(&base).to_le_bytes());base
}
pub(crate) fn split(bytes:&[u8])->Result<(Vec<u8>,&[u8]),SaveError>{
    if bytes.len()<24||save_version_of(bytes)!=Some(VERSION){return Err(SaveError::CorruptChunk);}
    let (body,checksum)=bytes.split_at(bytes.len()-4);
    if crc32(body)!=u32::from_le_bytes(checksum.try_into().unwrap()){return Err(SaveError::ChecksumMismatch);}
    let footer=body.len()-12;if &body[footer+8..]!=b"LGF1"{return Err(SaveError::CorruptChunk);}
    let n=u32::from_le_bytes(body[footer..footer+4].try_into().unwrap())as usize;
    if n<5||n>3*(64*21+16)+32{return Err(SaveError::CorruptChunk);}
    let at=footer.checked_sub(n).filter(|&x|x>=8).ok_or(SaveError::CorruptChunk)?;
    let inner=u32::from_le_bytes(body[footer+4..footer+8].try_into().unwrap());if inner==VERSION{return Err(SaveError::CorruptChunk);}
    let mut base=body[..at].to_vec();base[4..8].copy_from_slice(&inner.to_le_bytes());base.extend_from_slice(&crc32(&base).to_le_bytes());
    Ok((base,&body[at..footer]))
}
struct Reader<'a>{bytes:&'a[u8],at:usize}
impl<'a> Reader<'a>{
    fn take(&mut self,n:usize)->Result<&'a[u8],SaveError>{let end=self.at.checked_add(n).ok_or(SaveError::CorruptChunk)?;let b=self.bytes.get(self.at..end).ok_or(SaveError::Truncated)?;self.at=end;Ok(b)}
    fn u8(&mut self)->Result<u8,SaveError>{Ok(self.take(1)?[0])}
    fn u16(&mut self)->Result<u16,SaveError>{Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))}
    fn f32(&mut self)->Result<f32,SaveError>{Ok(f32::from_le_bytes(self.take(4)?.try_into().unwrap()))}
}
pub(crate) fn restore_save(game:&mut SaveGame,payload:&[u8])->Result<(),SaveError>{
    let mut r=Reader{bytes:payload,at:0};if r.take(4)?!=b"LNG1"{return Err(SaveError::CorruptChunk);}
    let n=r.u8()?;if !(1..=3).contains(&n){return Err(SaveError::CorruptChunk);}
    let mut seen=std::collections::HashSet::new();
    for _ in 0..n{
        let dim=Dimension::from_id(r.u8()?).ok_or(SaveError::CorruptChunk)?;
        if !seen.insert(dim.id()){return Err(SaveError::CorruptChunk);}
        let state=if dim==game.dimension{&mut game.endgame}else{&mut game.others.iter_mut().find(|d|d.dimension==dim).ok_or(SaveError::CorruptChunk)?.endgame};
        let flights=r.u16()?as usize;let elapsed=r.f32()?;let count=r.u16()?as usize;
        if flights!=flight_count(state)||count>64||count==0&&flights==0||!elapsed.is_finite()||!(0. ..0.05).contains(&elapsed){return Err(SaveError::CorruptChunk);}
        state.lingering.elapsed=elapsed;state.lingering.loaded_flights=flights>0;
        for _ in 0..count{
            let pos=Vec3::new(r.f32()?,r.f32()?,r.f32()?);let radius=r.f32()?;
            let item=ItemId(r.u16()?);let age=r.u16()?;
            if r.u8()?!=1||![pos.x,pos.y,pos.z,radius].into_iter().all(f32::is_finite)||pos.x.abs()>30_000_010.||pos.z.abs()>30_000_010.||pos.y.abs()>1_000_000.
                ||!(MIN_RADIUS..=3.).contains(&radius)||age>=WAIT+DURATION||age<WAIT&&radius!=3.{return Err(SaveError::CorruptChunk);}
            let mut c=Cloud::new(pos,item).ok_or(SaveError::CorruptChunk)?;c.radius=radius;c.age=age;
            state.lingering.clouds.push(c);
        }
    }
    if r.at!=payload.len()||flight_count(&game.endgame)>0&&!seen.contains(&game.dimension.id())||game.others.iter().any(|d|flight_count(&d.endgame)>0&&!seen.contains(&d.dimension.id())){return Err(SaveError::CorruptChunk);}
    game.versao=VERSION;Ok(())
}

#[cfg(test)]
#[test]
fn lingering_java_cloud_rules_and_radius_cadence(){
    use crate::math::Aabb;
    let splash=crate::alchemy::potion_item(PotionSpec{kind:PotionKind::Effect(EffectKind::Slowness),variant:PotionVariant::Base,splash:true});
    let item=from_splash(splash).unwrap();assert_eq!(effect(item),Some((EffectKind::Slowness,0,450)));
    let mut c=Cloud::new(Vec3::new(0.,10.,0.),item).unwrap();
    let inside=Aabb{min:Vec3::new(0.9,10.,-0.1),max:Vec3::new(1.1,11.8,0.1)};
    let far=Aabb{min:Vec3::new(2.9,10.,2.9),max:Vec3::new(3.1,11.8,3.1)};
    let above=Aabb{min:Vec3::new(0.,10.6,0.),max:Vec3::new(0.6,12.4,0.6)};
    for _ in 0..9{c.tick();assert!(!c.offer(1,inside));assert_eq!(c.radius,3.);}
    c.tick();assert!((c.radius-2.995).abs()<1e-6);assert!(c.offer(1,inside));assert!(!c.offer(2,far));assert!(!c.offer(3,above));
    c.consume(1);assert!((c.radius-2.495).abs()<1e-6);assert!(!c.offer(1,inside));
    for _ in 0..19{c.tick();assert!(!c.offer(1,inside));}
    c.tick();assert!(c.offer(1,inside));assert!(c.offer(2,inside));
    c.consume(1);assert!((c.radius-1.895).abs()<1e-4);c.consume(2);
    assert!((c.radius-1.395).abs()<1e-4);
    while c.alive(){c.tick();}
    assert!(c.radius<0.5);
    println!("LINGERING_CLOUD_RULES_OK radius=3 wait=10 duration=600 shrink=.005 use=.5 cooldown=20 check=5 cutoff=.5 effect=450");
}

#[cfg(test)]
#[test]
fn lingering_brew_remainder_and_exact_tipped_recipe(){
    use crate::{alchemy::{BrewingStandState,brew_step},item::{ItemRegistry,ItemStack,ITEM_DRAGON_BREATH,ITEM_GLASS_BOTTLE,ITEM_BLAZE_POWDER,ITEM_ARROW}};
    let reg=ItemRegistry::new();let splash=crate::alchemy::potion_item(PotionSpec{kind:PotionKind::Effect(EffectKind::Slowness),variant:PotionVariant::Base,splash:true});
    let expected=from_splash(splash).unwrap();assert_eq!(brew_step(splash,ITEM_DRAGON_BREATH),Some(expected));
    assert_eq!(brew_step(expected,ITEM_DRAGON_BREATH),None);
    assert_eq!(brew_step(crate::alchemy::potion_item(PotionSpec{kind:PotionKind::Effect(EffectKind::Slowness),variant:PotionVariant::Base,splash:false}),ITEM_DRAGON_BREATH),None);
    let mut stand=BrewingStandState::new();
    stand.ingredient=Some(ItemStack::new(&reg,ITEM_DRAGON_BREATH,2));
    stand.fuel=Some(ItemStack::new(&reg,ITEM_BLAZE_POWDER,1));
    stand.bottles=[Some(ItemStack::new(&reg,splash,1)),Some(ItemStack::new(&reg,splash,1)),None];
    let mut remainder=None;let mut completed=false;
    for _ in 0..410{let (done,left)=stand.tick_with_remainder(0.05);if done{completed=true;remainder=left;break;}}
    assert!(completed);assert_eq!(remainder.unwrap().item,ITEM_GLASS_BOTTLE);assert_eq!(stand.ingredient.unwrap().count,1);
    assert_eq!(stand.bottles[0].unwrap().item,expected);assert_eq!(stand.bottles[1].unwrap().item,expected);
    stand.bottles[0]=Some(ItemStack::new(&reg,splash,1));
    for _ in 0..410{if stand.tick_with_remainder(0.05).0{break;}}
    assert_eq!(stand.ingredient.unwrap().item,ITEM_GLASS_BOTTLE);
    let a=Some(ITEM_ARROW);let grid=[a,a,a,a,Some(expected),a,a,a,a];
    let recipes=crate::crafting::recipes();let r=crate::crafting::find_recipe(&recipes,&grid,3,3).unwrap();
    assert_eq!(r.output,tipped(expected).unwrap());assert_eq!(r.output_count,8);
    let mut wrong=grid;wrong[0]=None;assert!(crate::crafting::find_recipe(&recipes,&wrong,3,3).is_none());
    println!("LINGERING_BREW_CRAFT_OK bottles=2 remainder_drop=1 remainder_slot=1 3x3=1 arrows=8");
}
#[cfg(test)]
#[test]
fn lingering_v108_keeps_v106_exact_and_refuses_corruption(){
    use crate::{save,save::SaveExtras,world::World,mobs::{Mob,MobKind}};
    use std::collections::HashMap;
    fn encode(w:&World,end:&EndgameState)->Vec<u8>{
        let f=HashMap::new();let c=HashMap::new();let b=HashMap::new();let e=HashMap::new();let a=HashMap::new();
        save::game_to_bytes_extras(w,None,&SaveExtras{furnaces:&f,chests:&c,button_timers:&b,enchanting:&e,anvils:&a,tech:None,village:None,endgame:Some(end),structures:None,brewing:None,wither:None,beacons:None})
    }
    let mut w=World::new(908);let mut end=EndgameState::default();let id=ids().next().unwrap();
    assert!(w.set_qa_strays(&[Mob::new(MobKind::Stray,Vec3::new(7.5,150.,7.5),10601)]));
    let base=encode(&w,&end);assert_eq!(save_version_of(&base),Some(106));
    assert!(end.lingering.emit(Vec3::new(5.5,150.,5.5),id));
    for _ in 0..25{end.lingering.tick(0.05,|_|{});}
    let radius=end.lingering.clouds[0].radius;
    let bytes=encode(&w,&end);assert_eq!(save_version_of(&bytes),Some(108));
    let (inner,payload)=split(&bytes).unwrap();assert_eq!(inner,base);
    let got=save::game_from_bytes(&bytes).unwrap();assert_eq!(got.endgame.lingering.clouds[0].radius,radius);
    assert_eq!(got.endgame.lingering.clouds[0].age,25);assert_eq!(encode(&got.world,&got.endgame),bytes);
    let mut bad=bytes.clone();let start=bytes.len()-4-12-payload.len();bad[start+26..start+30].copy_from_slice(&f32::NAN.to_le_bytes());
    let n=bad.len()-4;let crc=crc32(&bad[..n]);bad[n..].copy_from_slice(&crc.to_le_bytes());
    assert!(save::game_from_bytes(&bad).is_err());
    end.lingering.clouds.clear();assert_eq!(encode(&w,&end),base);
    let p=crate::endgame::Projectile::splash(Vec3::new(5.,150.,5.),Vec3::new(9.,2.,0.),id).with_origin(ProjectileOrigin::Player);
    end.projectiles.push(p);let flight=encode(&w,&end);assert_eq!(save_version_of(&flight),Some(108));
    assert_eq!(save::game_from_bytes(&flight).unwrap().endgame.projectiles.as_slice(),&[p]);
    let (stripped,_)=split(&flight).unwrap();assert!(save::game_from_bytes(&stripped).is_err());
    println!("LINGERING_V108_OK prior106=1 exact=1 reopens=1 removal=1 corrupt_refused=1 flight=1");
}
