//! Arco, munição e flecha do jogador no mundo voxel; sem dependência da UI.

use crate::{
    drops::overlaps_solid,
    block::{is_water, END_CRYSTAL},
    endgame::{ray_hit_aabb, DragonBoss, DragonPhase, Projectile, ProjectileKind},
    item::{Inventory, ItemStack, BOW_MAX_DURABILITY, ITEM_BOW},
    math::{IVec3, Vec3, Aabb},
    mobs::Mob,
    raycast::raycast_collision,
    survival::GameMode,
    world::World,
};

pub const MIN_DRAW_SECS: f32 = 0.15;
pub const FULL_DRAW_SECS: f32 = 1.0;
pub const DRAW_MOVE_FACTOR: f32 = 0.2;

#[derive(Clone, Copy, Debug)]
struct Draw {
    slot: usize,
    stack: ItemStack,
    mode: GameMode,
    elapsed: f32,
}

#[derive(Default)]
pub struct BowDraw(Option<Draw>, #[cfg(feature="qa-skeleton-trap-player-bow")] u64);

impl BowDraw {
    pub fn begin(&mut self, inventory: &Inventory, mode: GameMode) -> bool {
        self.begin_with_offhand(inventory,mode,None)
    }
    pub fn begin_with_offhand(&mut self,inventory:&Inventory,mode:GameMode,_offhand:Option<ItemStack>)->bool{
        if self.0.is_some() {
            return false;
        }
        let slot = inventory.selected;
        let Some(stack) = inventory.slots.get(slot).copied().flatten() else { return false };
        #[cfg(feature="qa-skeleton-trap-player-bow")] let typed=typed_bow_levels(stack).is_some();
        #[cfg(not(feature="qa-skeleton-trap-player-bow"))] let typed=false;
        let ammo=ammo_slot(inventory).is_some()||(typed&&_offhand.is_some_and(|s|crate::tipped_arrow::is_ammo(s.item)&&s.count>0));
        if stack.item != ITEM_BOW || stack.count != 1
            || stack.durability.is_some_and(|d| (d == 0&&!typed) || d > BOW_MAX_DURABILITY)
            || (!mode.is_creative() && !ammo)
        {
            return false;
        }
        self.0 = Some(Draw { slot, stack, mode, elapsed: 0.0 });
        true
    }

    // Private ordinary room only: the same source-selected offhand wins.
    // Unsupported or enchanted stacks are intentionally the old route.
    #[cfg(feature="qa-ordinary-plain-bow-app")]
    pub(crate) fn begin_ordinary_plain(&mut self,inventory:&Inventory,mode:GameMode,offhand:Option<ItemStack>)->bool{
        if mode!=GameMode::Survival||!inventory.held().is_some_and(ordinary_plain_bow)||!selected_ammo(inventory,offhand,false).is_some_and(|(_,s)|ordinary_plain_ammo(s)){
            return self.begin_with_offhand(inventory,mode,offhand)
        }
        if self.0.is_some(){return false}
        let stack=inventory.held().unwrap();
        self.0=Some(Draw{slot:inventory.selected,stack,mode,elapsed:0.});true
    }

    #[cfg(feature="qa-ordinary-plain-bow-app")]
    pub(crate) fn release_ordinary_plain(&mut self,inventory:&mut Inventory,offhand:&mut Option<ItemStack>,mode:GameMode,
        eye:Vec3,look:Vec3,motion:Vec3,on_ground:bool,capacity:usize)->Option<Projectile>{
        let draw=self.0?;
        if mode!=GameMode::Survival||!ordinary_plain_bow(draw.stack)||!selected_ammo(inventory,*offhand,false).is_some_and(|(_,s)|ordinary_plain_ammo(s)){
            return self.release_with_offhand(inventory,offhand,mode,eye,look,motion,on_ground)
        }
        self.0=None;
        if capacity>=64||!still_equipped(&draw,inventory,mode)||draw.elapsed+1e-5<MIN_DRAW_SECS{return None}
        let mut inv=inventory.clone();let mut off=*offhand;let mut rng=self.1;
        let mut p=release_typed_bow(draw,&mut inv,&mut off,eye,look,motion,on_ground,Default::default(),&mut rng)?;
        let flight=p.player_gear_arrow.take()?;
        if flight.ammo.item!=crate::item::ITEM_ARROW||flight.intangible||flight.power!=0||flight.punch!=0||flight.fire_ticks!=0||!flight.fits(&p)||p.player_gear_ground.is_some() {return None;}
        p.ordinary_plain_arrow=Some(crate::endgame::OrdinaryPlainArrow{flight,ground:None});
        *inventory=inv;*offhand=off;self.1=rng;Some(p)
    }

    #[cfg(feature="qa-ordinary-plain-bow-proof")]
    pub(crate) fn ordinary_plain_rng(&self)->u64{self.1}

    pub fn is_drawing(&self) -> bool {
        self.0.is_some()
    }

    pub fn advance(&mut self, dt: f32, inventory: &Inventory, mode: GameMode) {
        if let Some(draw) = &mut self.0 {
            if !still_equipped(draw, inventory, mode) {
                self.cancel();
            } else if dt.is_finite() && dt > 0.0 {
                draw.elapsed = (draw.elapsed + dt).min(FULL_DRAW_SECS);
            }
        }
    }

    pub fn progress(&self) -> f32 {
        self.0.map_or(0.0, |d| d.elapsed / FULL_DRAW_SECS)
    }

    pub fn cancel(&mut self) {
        self.0 = None;
    }

    /// Valida todo o disparo antes de gastar. Criativo não gasta nem
    /// permite recuperar uma flecha gratuita no mundo.
    pub fn release(
        &mut self, inventory: &mut Inventory, mode: GameMode, eye: Vec3, look: Vec3,
    ) -> Option<Projectile> {
        self.release_with_offhand(inventory,&mut None,mode,eye,look,Vec3::ZERO,true)
    }
    pub fn release_with_offhand(&mut self,inventory:&mut Inventory,_offhand:&mut Option<ItemStack>,mode:GameMode,
        eye:Vec3,look:Vec3,_motion:Vec3,_ground:bool)->Option<Projectile>{
        let draw = self.0.take()?;
        if !still_equipped(&draw, inventory, mode) || draw.elapsed + 1e-5 < MIN_DRAW_SECS {
            return None;
        }
        #[cfg(feature="qa-skeleton-trap-player-bow")]
        if let Some(levels)=typed_bow_levels(draw.stack){
            return release_typed_bow(draw,inventory,_offhand,eye,look,_motion,_ground,levels,&mut self.1);
        }
        let len = look.length();
        if !len.is_finite() || len <= 1e-5 || ![eye.x, eye.y, eye.z].iter().all(|v| v.is_finite()) {
            return None;
        }
        let charge = draw.elapsed / FULL_DRAW_SECS;
        let power = (charge * charge + 2.0 * charge) / 3.0;
        let mut arrow = Projectile::new(ProjectileKind::PlayerArrow, eye, look * (30.0 * power / len), 1.0 + 8.0 * power).with_origin(crate::endgame::ProjectileOrigin::Player);
        arrow.creative_owner=mode.is_creative();
        let ammo=ammo_slot(inventory).and_then(|slot|inventory.slots[slot].map(|s|s.item));
        arrow.arrow_effect=ammo.and_then(crate::tipped_arrow::effect);
        // Flecha espectral viaja identificada: no acerto acende
        // o brilho e é ela que se recupera do chão.
        if ammo==Some(crate::fauna_infernal::ITEM_FLECHA_ESPECTRAL)
            &&!mode.is_creative(){
            arrow.arrow_pickup=ammo_slot(inventory)
                .and_then(|slot|inventory.slots[slot])
                .map(|s|ItemStack{count:1,..s});
        }
        if !mode.is_creative() {
            let slot = ammo_slot(inventory)?;
            if !inventory.consume_from(slot, 1) {
                return None;
            }
            let left = draw.stack.durability.unwrap_or(BOW_MAX_DURABILITY);
            inventory.slots[draw.slot] = if left <= 1 { None } else {
                Some(ItemStack { durability: Some(left - 1), ..draw.stack })
            };
            arrow.recoverable = true;
        }
        Some(arrow)
    }
}

#[cfg(feature="qa-skeleton-trap-player-bow")]
fn typed_bow_levels(stack:ItemStack)->Option<crate::horse::skeleton_equipment::Levels>{
    let (gear,levels)=stack.components.skeleton_gear()?;
    (gear==crate::horse::skeleton_equipment::Gear::Bow&&stack.item==ITEM_BOW&&stack.count==1).then_some(levels)
}
#[cfg(feature="qa-skeleton-trap-player-bow")]
#[derive(Clone,Copy)]
enum AmmoPlace{Offhand,Inventory(usize),CreativeDefault}
#[cfg(feature="qa-skeleton-trap-player-bow")]
fn selected_ammo(inventory:&Inventory,offhand:Option<ItemStack>,creative:bool)->Option<(AmmoPlace,ItemStack)>{
    if let Some(s)=offhand.filter(|s|crate::tipped_arrow::is_ammo(s.item)&&s.count>0){return Some((AmmoPlace::Offhand,s))}
    if let Some(i)=ammo_slot(inventory){return Some((AmmoPlace::Inventory(i),inventory.slots[i]?))}
    if creative{Some((AmmoPlace::CreativeDefault,ItemStack{item:crate::item::ITEM_ARROW,count:1,durability:None,enchants:crate::enchant::EnchantSet::new(),name:None,trim:None,
        shulker_box:None,hive_payload:None,fish_bucket_health:None,components:crate::item::ItemComponents::EMPTY}))}else{None}
}
#[cfg(feature="qa-skeleton-trap-player-bow")]
fn release_typed_bow(draw:Draw,inventory:&mut Inventory,offhand:&mut Option<ItemStack>,eye:Vec3,look:Vec3,motion:Vec3,on_ground:bool,
    levels:crate::horse::skeleton_equipment::Levels,rng:&mut u64)->Option<Projectile>{
    use crate::horse::{player_gear_arrow as source,skeleton_equipment::Kind};
    let (place,ammo)=selected_ammo(inventory,*offhand,draw.mode.is_creative())?;
    let ticks=(draw.elapsed*20.+1e-5).floor() as u32;
    let mut next=*rng;let seed=source::next(&mut next);
    let p=source::shot(eye,look,motion,on_ground,ticks,levels,ammo,draw.mode.is_creative(),seed,||source::unit(&mut next))?;
    if !draw.mode.is_creative(){
        let wear=if levels.level(Kind::Unbreaking)==0{true}else{source::wear_bow(levels,source::unit(&mut next))?};
        if !p.player_gear_arrow?.intangible{
            match place{
                AmmoPlace::Inventory(i)=>{if !inventory.consume_from(i,1){return None}},
                AmmoPlace::Offhand=>{if *offhand!=Some(ammo){return None}
                    *offhand=if ammo.count==1{None}else{Some(ItemStack{count:ammo.count-1,..ammo})};},
                AmmoPlace::CreativeDefault=>return None
            }
        }
        if wear{
            let left=draw.stack.durability.unwrap_or(BOW_MAX_DURABILITY);
            inventory.slots[draw.slot]=if left<=1{None}else{Some(ItemStack{durability:Some(left-1),..draw.stack})};
        }
    }
    *rng=next;Some(p)
}

#[cfg(feature="qa-ordinary-plain-bow-app")]
fn ordinary_plain_base(s:ItemStack)->bool{
    s.enchants.is_empty()&&s.components.is_empty()&&s.trim.is_none()&&s.shulker_box.is_none()
        &&s.hive_payload.is_none()&&s.fish_bucket_health.is_none()
}
#[cfg(feature="qa-ordinary-plain-bow-app")]
fn ordinary_plain_bow(s:ItemStack)->bool{
    s.item==ITEM_BOW&&s.count==1&&s.durability.is_none_or(|d|d>0&&d<=BOW_MAX_DURABILITY)&&ordinary_plain_base(s)
        &&crate::item::persistable_stack(s,&crate::item::ItemRegistry::new())
}
#[cfg(feature="qa-ordinary-plain-bow-app")]
fn ordinary_plain_ammo(s:ItemStack)->bool{
    s.item==crate::item::ITEM_ARROW&&s.count>0&&s.durability.is_none()&&ordinary_plain_base(s)
        &&crate::item::persistable_stack(s,&crate::item::ItemRegistry::new())
}

#[cfg(feature="qa-ordinary-plain-bow-app")]
fn project_plain(p:&Projectile)->Option<Projectile>{
    let m=p.ordinary_plain_arrow?;
    if p.ordinary_plain_pending||p.player_gear_arrow.is_some()||p.player_gear_ground.is_some(){return None}
    let mut scratch=*p;scratch.ordinary_plain_arrow=None;scratch.player_gear_arrow=Some(m.flight);scratch.player_gear_ground=m.ground;
    Some(scratch)
}
#[cfg(feature="qa-ordinary-plain-bow-app")]
fn restore_plain(p:&mut Projectile,mut scratch:Projectile)->bool{
    let Some(flight)=scratch.player_gear_arrow.take()else{return false};
    let ground=scratch.player_gear_ground.take();
    scratch.ordinary_plain_arrow=Some(crate::endgame::OrdinaryPlainArrow{flight,ground});
    *p=scratch;true
}
#[cfg(feature="qa-ordinary-plain-bow-app")]
pub(crate) fn step_ordinary_plain(p:&mut Projectile,world:&World,mobs:&[Mob],dragon:Option<&DragonBoss>,
    sentries:&[crate::shulker::Sentry],bolts:&[crate::shulker::Bolt],dt:f32)->ArrowEvent{
    let Some(mut scratch)=project_plain(p)else{return ArrowEvent::Flying};
    let event=step_player_arrow_with_targets(&mut scratch,world,mobs,dragon,sentries,bolts,dt);
    if !restore_plain(p,scratch){return ArrowEvent::Flying}
    event
}
#[cfg(feature="qa-ordinary-plain-bow-app")]
pub(crate) fn pickup_ordinary_plain(p:&Projectile,world:&World,aabb:Aabb,mode:GameMode,inventory:&mut Inventory,items:&crate::item::ItemRegistry)->bool{
    let Some(mut scratch)=project_plain(p)else{return false};
    crate::horse::embedded_arrow::try_pickup(&mut scratch,world,aabb,mode,inventory,items)
}

fn still_equipped(draw: &Draw, inventory: &Inventory, mode: GameMode) -> bool {
    draw.mode == mode && draw.slot == inventory.selected
        && inventory.slots.get(draw.slot).copied().flatten() == Some(draw.stack)
}

fn ammo_slot(inventory: &Inventory) -> Option<usize> {
    inventory.slots.iter().position(|slot| slot.is_some_and(|s| crate::tipped_arrow::is_ammo(s.item) && s.count > 0))
}

pub(crate) fn recovered_arrow_ammo(p:&Projectile,items:&crate::item::ItemRegistry)->ItemStack{
    #[cfg(feature="qa-ordinary-plain-bow-app")] if let Some(m)=p.ordinary_plain_arrow{return m.flight.ammo}
    #[cfg(feature="qa-skeleton-trap-player-bow")] if let Some(m)=p.player_gear_arrow{return m.ammo}
    p.arrow_pickup.unwrap_or_else(||ItemStack::new(items,p.arrow_effect.and_then(|e|e.item).unwrap_or(crate::item::ITEM_ARROW),1))
}
pub(crate) fn spectral_arrow(p:&Projectile)->bool{
    #[cfg(feature="qa-skeleton-trap-player-bow")] if let Some(m)=p.player_gear_arrow{return m.ammo.item==crate::fauna_infernal::ITEM_FLECHA_ESPECTRAL}
    p.arrow_pickup.is_some_and(|s|s.item==crate::fauna_infernal::ITEM_FLECHA_ESPECTRAL)
}
#[derive(Debug, PartialEq)]
pub enum ArrowEvent {
    Flying,
    HitBlock { recoverable: bool },
    HitItemFrame { frame: crate::item_frame::ItemFrame },
    HitPainting { index:usize },
    HitCrystal { pos: IVec3 },
    HitChorusFlower { pos: IVec3, recoverable: bool },
    HitMob { index: usize, damage: f32 },
    HitPlayer { damage:f32 },
    HitDragon { damage: f32 },
    HitShulker { index: usize, damage: f32 },
    HitShulkerBolt { index: usize },
    Expired,
}

/// Resolve o primeiro contato dentro do segmento: bloco tem precedência
/// em empate, alvo morto ou fora de chunk não participa. O jogador não
/// integra a lista de mobs e nunca recebe sua própria flecha.
pub fn step_player_arrow(
    p: &mut Projectile, world: &World, mobs: &[Mob], dt: f32,
) -> ArrowEvent {
    step_player_arrow_with_dragon(p, world, mobs, None, dt)
}

/// Mesmo segmento da flecha comum, com o alvo do chefe se a casca do
/// End o disponibiliza. Blocos e mobs mantêm precedência nos empates.
pub fn step_player_arrow_with_dragon(
    p: &mut Projectile,
    world: &World,
    mobs: &[Mob],
    dragon: Option<&DragonBoss>,
    dt: f32,
) -> ArrowEvent {
    step_player_arrow_with_targets(p,world,mobs,dragon,&[],&[],dt)
}

pub fn step_player_arrow_with_targets(
    p:&mut Projectile, world:&World, mobs:&[Mob], dragon:Option<&DragonBoss>,
    sentries:&[crate::shulker::Sentry], bolts:&[crate::shulker::Bolt], dt:f32,
)->ArrowEvent {
    if p.kind!=ProjectileKind::PlayerArrow{return ArrowEvent::Expired;}
    step_arrow_with_targets(p,world,mobs,dragon,sentries,bolts,None,dt)
}

/// Same nearest-contact sweep as player arrows, but an ownerless arrow
/// can collide with the player and never grants player attribution.
pub fn step_dispenser_arrow(
    p:&mut Projectile,world:&World,mobs:&[Mob],dragon:Option<&DragonBoss>,
    sentries:&[crate::shulker::Sentry],bolts:&[crate::shulker::Bolt],player:Option<Aabb>,dt:f32,
)->ArrowEvent{
    if p.kind!=ProjectileKind::DispenserArrow{return ArrowEvent::Expired;}
    step_arrow_with_targets(p,world,mobs,dragon,sentries,bolts,player,dt)
}
fn step_arrow_with_targets(
    p:&mut Projectile,world:&World,mobs:&[Mob],dragon:Option<&DragonBoss>,
    sentries:&[crate::shulker::Sentry],bolts:&[crate::shulker::Bolt],player:Option<Aabb>,dt:f32,
)->ArrowEvent{
    #[cfg(feature="qa-skeleton-trap-player-bow")] if let Some(meta)=p.player_gear_arrow{
        if !meta.fits(p){return ArrowEvent::Expired}
        #[cfg(feature="qa-skeleton-trap-embedded-arrow")] if p.player_gear_ground.is_some_and(|g|!world.is_resident(g.block)){return ArrowEvent::Flying;}
        let Ok(mut clock)=crate::native_world_clock::Clock::from_parts(0,0,meta.phase,false)else{return ArrowEvent::Expired};
        let Ok(ticks)=clock.advance_completed_frame(dt.min(0.1))else{return ArrowEvent::Expired};
        p.player_gear_arrow.as_mut().unwrap().phase=clock.remainder();
        for _ in 0..ticks{
            // Actual source movement before drag and gravity. Water can
            // extinguish the selected Flame arrow; preserve fire state.
            let wet=crate::fluid::water_contains_point(world,p.pos);
            let fire=&mut p.player_gear_arrow.as_mut().unwrap().fire_ticks;
            *fire=if wet{0}else{fire.saturating_sub(1)};
            #[cfg(feature="qa-skeleton-trap-embedded-arrow")] if p.player_gear_ground.is_some(){
                use crate::horse::embedded_arrow::{self,GroundTick};
                match embedded_arrow::advance(p,world){
                    GroundTick::Embedded=>continue,GroundTick::Unknown=>return ArrowEvent::Flying,GroundTick::Expired=>return ArrowEvent::Expired,GroundTick::Detached=>{}
                }
            }
            let event=step_arrow_segment(p,world,mobs,dragon,sentries,bolts,player,0.05,true);
            if event!=ArrowEvent::Flying{return event}
            #[cfg(feature="qa-skeleton-trap-embedded-arrow")] if p.player_gear_ground.is_some(){continue;}
            let in_water=crate::fluid::water_contains_point(world,p.pos);
            p.vel=p.vel*if in_water{0.6}else{0.99};p.vel.y-=1.;
        }
        return ArrowEvent::Flying
    }
    step_arrow_segment(p,world,mobs,dragon,sentries,bolts,player,dt,false)
}
fn impact_damage(p:&mut Projectile)->f32{
    #[cfg(feature="qa-skeleton-trap-player-bow")] if let Some(m)=&mut p.player_gear_arrow{return m.impact_damage(p.vel.length())}
    p.damage
}
fn step_arrow_segment(p:&mut Projectile,world:&World,mobs:&[Mob],dragon:Option<&DragonBoss>,
    sentries:&[crate::shulker::Sentry],bolts:&[crate::shulker::Bolt],player:Option<Aabb>,dt:f32,selected_native:bool)->ArrowEvent{
    if p.age >= p.lifetime {
        return ArrowEvent::Expired;
    }
    if !dt.is_finite() || dt <= 0.0 {
        return ArrowEvent::Flying;
    }
    let dt = dt.min(0.05);
    p.age += dt;
    if p.age >= p.lifetime {
        return ArrowEvent::Expired;
    }
    if !selected_native{
        if is_water(world.get_block(p.pos.block_pos())) {
            p.vel = p.vel * 0.6_f32.powf(dt * 20.0);
        }else if p.kind==ProjectileKind::DispenserArrow {
            p.vel=p.vel*0.99_f32.powf(dt*20.0);
        }
        p.vel.y += p.gravity() * dt;
        if p.kind==ProjectileKind::DispenserArrow{
            p.damage=(p.vel.length()*0.1).ceil();
        }
    }
    let delta = p.vel * dt;
    let len = delta.length();
    if !len.is_finite() || len <= 1e-6 {
        return ArrowEvent::Flying;
    }
    let dir = delta * len.recip();
    let block = raycast_collision(world, p.pos, dir, len);
    let block_limit = block.map_or(len, |b| b.distance);
    let frame = world.projectile_hanging_hit(p.pos,dir,block_limit)
        .filter(|(_,d)|block.is_none()||*d<block_limit);
    let max = frame.map_or(block_limit,|(_,d)|d);
    let obstructed=block.is_some()||frame.is_some();
    let mut hit = mobs.iter().enumerate().filter(|(_, m)| m.health > 0.0 && world.is_resident(m.pos.block_pos()))
        .filter_map(|(index, m)| {
            ray_hit_aabb(m.aabb(), p.pos, dir, max)
                .filter(|&distance| !obstructed || distance < max)
                .map(|d| (index, d))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1));
    // Sentinel is never used to index mobs; all existing target-order
    // comparisons remain identical when there is no player collider.
    if let Some(distance)=player.and_then(|bb|ray_hit_aabb(bb,p.pos,dir,max))
        .filter(|&d|(!obstructed||d<max)&&hit.is_none_or(|(_,m)|d<m)){
        hit=Some((usize::MAX,distance));
    }
    if !sentries.is_empty() || !bolts.is_empty() {
        let vanilla_limit=hit.map_or(max,|(_,d)|d);
        let dragon_distance=dragon.filter(|d|world.dimension==crate::dimension::Dimension::Final
            && d.health>0. && world.is_resident(d.pos.block_pos()))
            .and_then(|d|ray_hit_aabb(d.aabb(),p.pos,dir,vanilla_limit));
        let limit=dragon_distance.unwrap_or(vanilla_limit);
        let free = hit.is_none() && !obstructed && dragon_distance.is_none();
        let first_new=sentries.iter().enumerate().filter(|(_,s)|s.health>0. && world.is_resident(s.pos))
            .filter_map(|(i,s)|ray_hit_aabb(s.bounds(),p.pos,dir,limit).map(|d|(false,i,d)))
            .chain(bolts.iter().enumerate().filter_map(|(i,b)|ray_hit_aabb(b.bounds(),p.pos,dir,limit).map(|d|(true,i,d))))
            .filter(|(_,_,d)|free || *d<limit).min_by(|a,b|a.2.total_cmp(&b.2));
        if let Some((bolt,i,distance))=first_new {
            if !bolt && sentries[i].is_closed() {
                // A carapaça fechada rebate a flecha, não toma dano.
                p.pos = p.pos + dir * (distance - 0.02).max(0.);
                p.vel = p.vel * -0.25;
                return ArrowEvent::Flying;
            }
            p.pos=p.pos+dir*distance;
            p.age=p.lifetime;
            return if bolt {ArrowEvent::HitShulkerBolt{index:i}} else {ArrowEvent::HitShulker{index:i,damage:impact_damage(p)}};
        }
    }
    if let Some(dragon) = dragon.filter(|dragon| {
        world.dimension == crate::dimension::Dimension::Final
            && dragon.health > 0.0
            && world.is_resident(dragon.pos.block_pos())
    }) {
        let limit = hit.map_or(max, |(_, distance)| distance);
        let clear_end = !obstructed && hit.is_none();
        if let Some(distance) = ray_hit_aabb(dragon.aabb(), p.pos, dir, limit)
            .filter(|&distance| clear_end || distance < limit)
        {
            if dragon.phase == DragonPhase::Perched {
                // Recuar para fora da caixa evita reimpactar no próximo tick.
                // Se a flecha nasceu dentro da caixa, deixe-a sair sem dano.
                if distance > 0.0 {
                    p.pos = p.pos + dir * (distance - 0.02);
                    p.vel = p.vel * -0.25;
                } else {
                    p.pos = p.pos + delta;
                }
                return ArrowEvent::Flying;
            }
            p.pos = p.pos + dir * distance;
            p.age = p.lifetime;
            return ArrowEvent::HitDragon { damage: impact_damage(p) };
        }
    }
    if let Some((index, distance)) = hit {
        p.pos = p.pos + dir * distance;
        p.age = p.lifetime; // impacto terminal mesmo se chamado de novo
        return if index==usize::MAX{ArrowEvent::HitPlayer{damage:impact_damage(p)}}else{ArrowEvent::HitMob { index, damage: impact_damage(p) }};
    }
    if let Some((frame,distance))=frame {
        p.pos=p.pos+dir*distance;
        p.age=p.lifetime;
        return match frame {crate::painting::HangingTarget::Frame(frame)=>ArrowEvent::HitItemFrame{frame},crate::painting::HangingTarget::Painting(index)=>ArrowEvent::HitPainting{index}};
    }
    if let Some(block) = block {
        let contact = p.pos + dir * block.distance;
        if block.id == END_CRYSTAL && world.is_resident(block.block) {
            // Foi o primeiro impacto na caixa do cristal. A flecha
            // desaparece; não se aplica a recuperação de bloco comum.
            p.pos = contact;
            p.age = p.lifetime;
            return ArrowEvent::HitCrystal { pos: block.block };
        }
        #[cfg(feature="qa-skeleton-trap-embedded-arrow")]
        if selected_native&&block.id!=crate::block::CHORUS_FLOWER&&crate::horse::embedded_arrow::embed(p,world,block.block,block.id,contact,dir,block.distance){
            return ArrowEvent::Flying
        }
        let normal = Vec3::new(block.normal.x as f32, block.normal.y as f32, block.normal.z as f32);
        let drop = if p.recoverable && world.is_resident(block.block) {
            [contact + normal * 0.15, contact - dir * 0.18, contact - dir * 0.36]
                .into_iter()
                .find(|spot| {
                    world.is_resident(spot.block_pos()) && !overlaps_solid(world, *spot, 0.12)
                        && raycast_collision(world, *spot, contact - *spot, (contact - *spot).length())
                            .is_none_or(|h| h.distance + 1e-4 >= (contact - *spot).length())
                })
        } else {
            None
        };
        p.pos = drop.unwrap_or(contact);
        p.age = p.lifetime;
        return if block.id == crate::block::CHORUS_FLOWER {
            ArrowEvent::HitChorusFlower { pos: block.block, recoverable: drop.is_some() }
        } else {
            ArrowEvent::HitBlock { recoverable: drop.is_some() }
        };
    }
    p.pos = p.pos + delta;
    ArrowEvent::Flying
}

#[cfg(test)]
mod frame_projectile_gate {
    use super::*;
    use crate::{block::STONE, item_frame::ItemFrame, mobs::MobKind};
    #[test]
    fn swept_frame_collision_has_block_mob_and_side_precedence(){
        let mut world=World::new(81);
        let support=IVec3::new(8,160,8);
        world.set_block_quiet(support,STONE);
        let frame=ItemFrame::placed(support+IVec3::new(0,0,1),IVec3::new(0,0,1)).unwrap();
        assert!(world.place_item_frame(frame));
        let anchor=frame.center();
        let from=anchor+Vec3::new(0.,0.,3.);
        let shot=||Projectile::new(ProjectileKind::PlayerArrow,from,Vec3::new(0.,0.,-75.),4.);
        assert_eq!(step_player_arrow(&mut shot(),&world,&[],0.05),ArrowEvent::HitItemFrame{frame});
        let wall=IVec3::new(8,160,10);
        world.set_block_quiet(wall,STONE);
        assert!(matches!(step_player_arrow(&mut shot(),&world,&[],0.05),ArrowEvent::HitBlock{..}));
        world.set_block_quiet(wall,crate::block::AIR);
        let mob=Mob::new(MobKind::Cow,Vec3::new(anchor.x,anchor.y-0.6,anchor.z+1.5),1);
        assert!(matches!(step_player_arrow(&mut shot(),&world,&[mob],0.05),ArrowEvent::HitMob{index:0,..}));
        let mut side=Projectile::new(ProjectileKind::PlayerArrow,anchor+Vec3::new(2.,0.,0.),Vec3::new(-50.,0.,0.),4.);
        assert_eq!(step_player_arrow(&mut side,&world,&[],0.05),ArrowEvent::HitItemFrame{frame});
        let mut egg=Projectile::new(ProjectileKind::Egg,from,Vec3::new(0.,0.,-75.),0.);
        assert_eq!(crate::endgame::step_projectile(&mut egg,&world,Vec3::ZERO,false,0.05),
            crate::endgame::ProjectileEvent::HitItemFrame(frame));
        world.set_block_quiet(wall,STONE);
        assert!(world.explode_item_frames(from,6.,true).is_empty());
        assert_eq!(world.item_frames(),&[frame]);
        assert_eq!(world.explode_item_frames(from,6.,false),vec![frame]);
        assert!(world.item_frames().is_empty());
        println!("FRAME_PROJECTILE_SWEEP_OK first_frame=1 wall=1 mob=1 side=1 egg=1 cover=1");
    }
}

#[cfg(all(test,feature="qa-skeleton-trap-player-bow"))]
#[test]
fn skeleton_trap_player_gear_bow_actual_inventory_ammo_and_zero(){
    use crate::{horse::skeleton_equipment::{Gear,Kind,Levels,typed_gear_stack},item::{ItemRegistry,ITEM_ARROW,ITEM_BOW}};
    let items=ItemRegistry::new();let mut b=[0;11];b[Kind::Infinity as usize]=1;b[Kind::Power as usize]=5;
    let levels=Levels::from_bytes(Gear::Bow,b).unwrap();let mut inv=Inventory::new();
    inv.slots[0]=Some(typed_gear_stack(ItemStack::new(&items,ITEM_BOW,1),Gear::Bow,levels,&items).unwrap());
    let mut bow=BowDraw::default();let mode=GameMode::Survival;assert!(!bow.begin(&inv,mode));
    inv.slots[1]=Some(ItemStack::new(&items,ITEM_ARROW,3));assert!(bow.begin(&inv,mode));bow.advance(1.,&inv,mode);
    let mut off=Some(ItemStack::new(&items,crate::fauna_infernal::ITEM_FLECHA_ESPECTRAL,2));
    let shot=bow.release_with_offhand(&mut inv,&mut off,mode,Vec3::ZERO,Vec3::new(1.,0.,0.),Vec3::ZERO,true).unwrap();
    assert_eq!(off.unwrap().count,1);assert_eq!(shot.player_gear_arrow.unwrap().ammo.item,crate::fauna_infernal::ITEM_FLECHA_ESPECTRAL);assert!(shot.recoverable);
    assert_eq!(inv.slots[1].unwrap().count,3);assert_eq!(inv.slots[0].unwrap().durability,Some(BOW_MAX_DURABILITY-1));
    assert!(bow.begin(&inv,mode));bow.advance(1.,&inv,mode);let shot=bow.release(&mut inv,mode,Vec3::ZERO,Vec3::new(1.,0.,0.)).unwrap();
    assert!(!shot.recoverable);assert_eq!(inv.slots[1].unwrap().count,3);assert_eq!(inv.slots[0].unwrap().durability,Some(BOW_MAX_DURABILITY-2));
    let mut zero=ItemStack::new(&items,ITEM_BOW,1);zero.durability=Some(0);
    inv.slots[0]=Some(typed_gear_stack(zero,Gear::Bow,Levels::default(),&items).unwrap());
    assert!(bow.begin(&inv,mode));bow.advance(1.,&inv,mode);assert!(bow.release(&mut inv,mode,Vec3::ZERO,Vec3::new(1.,0.,0.)).is_some());
    assert!(inv.slots[0].is_none());assert_eq!(inv.slots[1].unwrap().count,2);
    println!("SKELETON_TRAP_PLAYER_BOW_TRANSACTION_OK actual_inventory=1 infinity_normal=1 offhand_priority=1 spectral_consumed=1 zero_break=1");
}
