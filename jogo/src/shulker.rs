//! Sentinela ancorado e projétil em recorte de QA do End.
use crate::{
    block::is_full_cube,
    endgame::ray_hit_aabb,
    math::{Aabb, IVec3, Vec3},
    raycast::raycast_collision,
    world::World,
};

pub const HP: f32 = 30.;
pub const PLAYER_DEATH_XP: u32 = 5;
pub const HIT_DAMAGE: f32 = 4.;
pub const LEVITATION_SECS: f32 = 10.;
const STEP: f32 = 0.05;
const STEP_SPEED: f32 = 0.26;
pub(crate) const CAP: usize = 32;
const FALLBACK_Y: [i32; 6] = [0, -1, 1, -2, 2, -3];
const SIDES: [IVec3; 6] = [
    IVec3::new(0, -1, 0),
    IVec3::new(0, 1, 0),
    IVec3::new(0, 0, -1),
    IVec3::new(0, 0, 1),
    IVec3::new(-1, 0, 0),
    IVec3::new(1, 0, 0),
];
fn as_vec(p: IVec3) -> Vec3 {
    Vec3::new(p.x as f32, p.y as f32, p.z as f32)
}

#[derive(Clone, Debug)]
pub struct Sentry {
    marker: IVec3,
    pub pos: IVec3,
    pub attached: IVec3,
    pub health: f32,
    pub peek: f32,
    aimed: bool,
    cooldown: u16,
    #[cfg(feature="visual-shulker-astra")] pub(crate) tint:u8,
    #[cfg(feature="visual-shulker-astra")] flash:u8,
    #[cfg(feature="visual-shulker-astra")] lost_support:bool,
    #[cfg(feature="visual-shulker-astra")] owner:Option<(i8,u8)>,
    #[cfg(feature="visual-shulker-astra")] pub(crate) burst:Option<Vec3>,
    #[cfg(feature="visual-shulker-astra")] pub(crate) death:f32,
    sequence: u32,
}

impl Sentry {
    fn grounded(world: &World, marker: IVec3, pos: IVec3) -> Option<Self> {
        if !valid_pos(pos) || !world.is_resident(pos) || !world.get_block(pos).is_air() {
            return None;
        }
        let attached = SIDES.into_iter().find(|&d| {
            let id = world.get_block(pos + d);
            valid_pos(pos + d) && world.is_resident(pos + d) && world.registry.get(id).solid && is_full_cube(id)
        })?;
        Some(Self {
            marker,
            pos,
            attached,
            health: HP,
            peek: 0.,
            aimed: false,
            cooldown: 20,
            #[cfg(feature="visual-shulker-astra")] owner:None,
            #[cfg(feature="visual-shulker-astra")] tint:10,
            #[cfg(feature="visual-shulker-astra")] flash:0,
            #[cfg(feature="visual-shulker-astra")] lost_support:false,
            #[cfg(feature="visual-shulker-astra")] burst:None,
            #[cfg(feature="visual-shulker-astra")] death:0.,
            sequence:0,
        })
    }
    #[cfg(feature = "render")]
    pub(crate) fn loot_seed(&self, world_seed: u64) -> u64 {
        let p = self.marker;
        world_seed
            ^ (p.x as u64).wrapping_mul(0xd6e8_feb8_6659_fd93)
            ^ (p.y as u64).wrapping_mul(0xa5a3_564e_27f8_8625)
            ^ (p.z as u64).wrapping_mul(0x9e37_79b1_85eb_ca87)
    }

    pub fn center(&self) -> Vec3 {
        as_vec(self.pos) + Vec3::new(0.5, 0.5, 0.5)
    }
    pub fn outward(&self) -> Vec3 {
        as_vec(self.attached) * -1.
    }
    pub fn bounds(&self) -> Aabb {
        let mut a = Aabb::block(self.pos);
        let shift = self.outward() * self.peek * 0.5;
        a.min = a.min + Vec3::new(shift.x.min(0.), shift.y.min(0.), shift.z.min(0.));
        a.max = a.max + Vec3::new(shift.x.max(0.), shift.y.max(0.), shift.z.max(0.));
        a
    }
    pub fn is_closed(&self) -> bool {
        !self.aimed
    }

    pub fn hurt(&mut self, amount: f32, arrow: bool) -> bool {
        if !amount.is_finite() || amount <= 0. || self.health <= 0. {
            return false;
        }
        if !self.aimed && arrow {
            return false;
        }
        let armor = if self.aimed { 0. } else { 20. };
        let reduction = (armor - amount * 0.5).max(armor * 0.2).min(20.);
        self.health = (self.health - amount * (1. - reduction / 25.)).max(0.);
        true
    }
    #[cfg(feature="visual-shulker-astra")]
    pub(crate) fn display(&self)->(f32,f32){
        let k=self.flash as f32;
        let close=if k>5.{(k-5.)/5.}else{1.-k/5.};
        (self.peek*close,if k>0.{close.min(1.)*(k/5.).min(1.)}else{(1.-self.cooldown as f32/9.).max(0.)})
    }
    fn step(&mut self, world: &World, player: Option<Aabb>) -> Option<Bolt> {
        if self.health <= 0. || !world.is_resident(self.pos) {
            return None;
        }
        #[cfg(feature="visual-shulker-astra")] {
            // An unloaded dependency is not a destroyed support.
            self.flash=self.flash.saturating_sub(1);
            self.lost_support=false;
        }
        let support = self.pos + self.attached;
        let id = world.get_block(support);
        if !world.is_resident(support) || !world.get_block(self.pos).is_air()
            || !world.registry.get(id).solid || !is_full_cube(id) {
            self.aimed = false;
            self.peek = 0.;
            #[cfg(feature="visual-shulker-astra")] {self.lost_support=world.is_resident(support);}
            return None;
        }
        let center = self.center();
        let from = center + self.outward() * 0.55;
        let target = player.map(|a| (a.min + a.max) * 0.5);
        let target = target.filter(|&p| {
            let v = p - from;
            let distance = v.length();
            distance < 20.
                && (distance < 1e-5 || raycast_collision(world, from, v, distance).is_none())
        });
        let Some(p) = target else {
            self.aimed = false;
            self.peek = (self.peek - 0.05).max(0.);
            self.cooldown = 20;
            return None;
        };
        self.aimed = true;
        self.peek = (self.peek + 0.05).min(1.);
        self.cooldown = self.cooldown.saturating_sub(1);
        if self.cooldown != 0 {
            return None;
        }
        #[cfg(feature="visual-shulker-astra")] {self.flash=10;}
        self.sequence = self.sequence.wrapping_add(1);
        let n = (world.seed
            ^ (self.pos.x as u64).rotate_left(13)
            ^ (self.pos.z as u64).rotate_left(27)
            ^ u64::from(self.sequence))
        .wrapping_mul(0x9e3779b97f4a7c15);
        self.cooldown = 20 + 10 * ((n >> 32) % 10) as u16;
        Some(Bolt {
            pos: from,
            source:Some(self.marker),
            velocity: (p - from).normalized() * STEP_SPEED,
            age: 0,
            turn: 0,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bolt {
    pub pos: Vec3,
    pub(crate) source: Option<IVec3>,
    pub(crate) velocity: Vec3,
    pub(crate) age: u16,
    pub(crate) turn: u16,
}
impl Bolt {
    pub(crate) fn valid_flight(self)->bool{
        [self.pos.x,self.pos.y,self.pos.z,self.velocity.x,self.velocity.y,self.velocity.z].into_iter().all(f32::is_finite)
            &&self.pos.x.abs()<=30_000_010.&&self.pos.z.abs()<=30_000_010.&&self.pos.y.abs()<=1_000_000.
            &&self.velocity.length()<=STEP_SPEED+0.001&&self.age<=120&&self.turn<=5
            &&self.source.is_none_or(valid_pos)
    }
    pub fn bounds(self) -> Aabb {
        let r = Vec3::new(0.16, 0.16, 0.16);
        Aabb {
            min: self.pos - r,
            max: self.pos + r,
        }
    }
    fn step(&mut self, world: &World, target: Aabb) -> u8 {
        self.age += 1;
        if self.age > 120 || !world.is_resident(self.pos.block_pos()) {
            return 0;
        }
        let aim = (target.min + target.max) * 0.5 - self.pos;
        if self.turn > 0 {
            self.turn -= 1;
        } else if aim.length() > 1e-5 {
            self.velocity = (self.velocity * 0.6 + aim.normalized() * STEP_SPEED * 0.4)
                .normalized()
                * STEP_SPEED;
        }
        let delta = self.velocity;
        let len = delta.length();
        if len < 1e-6 {
            return 0;
        }
        let dir = delta * len.recip();
        let hit_block = raycast_collision(world, self.pos, dir, len);
        let r = Vec3::new(0.12, 0.12, 0.12);
        let expanded = Aabb {
            min: target.min - r,
            max: target.max + r,
        };
        if let Some(hit) = ray_hit_aabb(expanded, self.pos, dir, len) {
            if hit_block.is_none_or(|block| hit < block.distance) {
                return 2;
            }
        }
        if hit_block.is_some() {
            // Se o alvo tomou cobertura, tenta um eixo livre de cada
            // vez. Não atravessa a forma sólida nem imita a busca Java.
            let axes = [
                (aim.x, Vec3::new(1., 0., 0.)),
                (aim.y, Vec3::new(0., 1., 0.)),
                (aim.z, Vec3::new(0., 0., 1.)),
            ];
            let any = axes
                .into_iter()
                .flat_map(|(component, axis)| {
                    [axis * component.signum(), axis * -component.signum()]
                })
                .filter(|v| v.length() > 0.9)
                .find(|v| raycast_collision(world, self.pos, *v, 0.6).is_none());
            let Some(axis) = any else { return 0 };
            self.velocity = axis * STEP_SPEED;
            self.turn = 5;
            return 1;
        }
        self.pos = self.pos + delta;
        1
    }
}

fn valid_pos(p: IVec3) -> bool {
    (0..crate::chunk::WORLD_HEIGHT).contains(&p.y)
        && (-30_000_000..=30_000_000).contains(&p.x)
        && (-30_000_000..=30_000_000).contains(&p.z)
}

/// Posição/apoio iniciais escolhidos pelo gerador, sem estado de combate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SentryPlacement {
    pub marker: IVec3,
    pub dy: i8,
    pub side: u8,
}

impl SentryPlacement {
    pub(crate) fn resolve(marker: IVec3, registry: &crate::block::BlockRegistry,
        mut get: impl FnMut(IVec3) -> crate::block::BlockId) -> Option<Self> {
        if !valid_pos(marker) { return None; }
        for dy in FALLBACK_Y {
            let pos=marker+IVec3::new(0,dy,0);
            if !valid_pos(pos) || !get(pos).is_air() { continue; }
            for (side,d) in SIDES.into_iter().enumerate() {
                let support=pos+d;
                if !valid_pos(support) { continue; }
                let id=get(support);
                if registry.get(id).solid && is_full_cube(id) {
                    return Some(Self {marker,dy:dy as i8,side:side as u8});
                }
            }
        }
        None
    }

    pub(crate) fn cells(self) -> Option<(IVec3, IVec3)> {
        if !valid_pos(self.marker) || !FALLBACK_Y.contains(&i32::from(self.dy)) { return None; }
        let pos=self.marker+IVec3::new(0,i32::from(self.dy),0);
        let support=pos+*SIDES.get(self.side as usize)?;
        (valid_pos(pos) && valid_pos(support)).then_some((pos,support))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SentryRecord {
    pub marker: IVec3,
    pub dy: i8,
    pub side: u8,
    pub health: f32,
    pub cooldown: u16,
    pub sequence: u32,
}

// Approved search order unchanged; only SHK2/ESL2 know lateral codes.
#[cfg(feature="visual-shulker-astra")]
const NEIGHBORS:[(i32,i32);8]=[(1,0),(-1,0),(0,1),(0,-1),(1,1),(-1,1),(1,-1),(-1,-1)];
#[cfg(feature="visual-shulker-astra")]
fn offset(code:i8)->Option<IVec3>{
    if FALLBACK_Y.contains(&(code as i32)){return Some(IVec3::new(0,code as i32,0))}
    if !(64..112).contains(&code){return None}
    let n=code as usize-64;let (x,z)=NEIGHBORS[n/6];
    Some(IVec3::new(x,FALLBACK_Y[n%6],z))
}
#[cfg(feature="visual-shulker-astra")]
fn encode_offset(g:&Sentry)->i8{
    let p=IVec3::new(g.pos.x-g.marker.x,g.pos.y-g.marker.y,g.pos.z-g.marker.z);
    if p.x==0&&p.z==0{return p.y as i8}
    (64..112).find(|&n|offset(n)==Some(p)).expect("destino local")
}
#[cfg(feature="visual-shulker-astra")]
fn key(p:IVec3)->(i32,i32,i32){(p.x,p.y,p.z)}
impl SentryRecord {
    pub(crate) fn cells(self)->Option<(IVec3,IVec3)>{
        SentryPlacement{marker:self.marker,dy:self.dy,side:self.side}.cells()
    }
    fn restore(self) -> Option<Sentry> {
        let (pos,support)=self.cells()?;
        if !(0. ..=HP).contains(&self.health) || !(1..=110).contains(&self.cooldown){return None;}
        Some(Sentry{
            marker:self.marker,pos,attached:IVec3::new(support.x-pos.x,support.y-pos.y,support.z-pos.z),health:self.health,cooldown:self.cooldown,
            sequence:self.sequence,peek:0.,aimed:false,
            #[cfg(feature="visual-shulker-astra")] owner:None,
            #[cfg(feature="visual-shulker-astra")] tint:10,
            #[cfg(feature="visual-shulker-astra")] flash:0,
            #[cfg(feature="visual-shulker-astra")] lost_support:false,
            #[cfg(feature="visual-shulker-astra")] burst:None,
            #[cfg(feature="visual-shulker-astra")] death:0.,
        })
    }
}
/// Versioned optional SHK2/ESL2 map. Generation owner and combat
/// receipt remain the ordinary 24-byte canonical record.
#[cfg(feature="visual-shulker-astra")]
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct SentryExtension{
    pub marker:IVec3,
    pub offset:i8,
    pub side:u8,
    pub tint:u8,
}
#[cfg(feature="visual-shulker-astra")]
impl SentryExtension{
    pub const WIDTH:usize=16;
    pub(crate) fn cells(self,row:SentryRecord)->Option<(IVec3,IVec3)>{
        if self.marker!=row.marker||self.tint>=16{return None;}
        let (owner_pos,owner_support)=row.cells()?;
        let pos=self.marker+offset(self.offset)?;
        let support=pos+*SIDES.get(self.side as usize)?;
        if !valid_pos(pos)||!valid_pos(support){return None;}
        if self.tint==10&&pos==owner_pos&&support==owner_support{return None;}
        Some((pos,support))
    }
    pub(crate) fn write(self,out:&mut Vec<u8>){
        for v in [self.marker.x,self.marker.y,self.marker.z]{out.extend(v.to_le_bytes());}
        out.extend([self.offset as u8,self.side,self.tint,0]);
    }
    pub(crate) fn read(bytes:&[u8])->Option<Self>{
        if bytes.len()!=Self::WIDTH||bytes[15]!=0{return None;}
        let coord=|i:usize|i32::from_le_bytes(bytes[i..i+4].try_into().unwrap());
        Some(Self{marker:IVec3::new(coord(0),coord(4),coord(8)),offset:bytes[12] as i8,side:bytes[13],tint:bytes[14]})
    }
    fn apply(self,row:SentryRecord,guard:&mut Sentry)->Option<()>{
        let (pos,support)=self.cells(row)?;
        guard.pos=pos;guard.attached=IVec3::new(support.x-pos.x,support.y-pos.y,support.z-pos.z);guard.tint=self.tint;guard.owner=Some((row.dy,row.side));Some(())
    }
}
#[cfg(feature="visual-shulker-astra")]
impl Sentry{
    fn owner(&self)->(i8,u8){
        self.owner.unwrap_or_else(||((self.pos.y-self.marker.y)as i8,SIDES.iter().position(|&s|s==self.attached).expect("âncora cardinal")as u8))
    }
    fn extension(&self)->Option<SentryExtension>{
        let (dy,side)=self.owner();
        let e=SentryExtension{marker:self.marker,offset:encode_offset(self),side:SIDES.iter().position(|&s|s==self.attached).expect("âncora cardinal")as u8,tint:self.tint};
        (e.offset!=dy||e.side!=side||e.tint!=10).then_some(e)
    }
}
#[derive(Clone, Debug, Default)]
pub struct Sentries {
    pub guards: Vec<Sentry>,
    pub bolts: Vec<Bolt>,
    time: f32,
    #[cfg(feature="visual-shulker-astra")] dormant:std::collections::BTreeMap<(i32,i32,i32),IVec3>,
}
impl Sentries {
    #[cfg(feature="visual-shulker-astra")]
    pub(crate) fn reset_dormant(&mut self,rows:impl IntoIterator<Item=(IVec3,IVec3)>){
        self.dormant=rows.into_iter().map(|(marker,pos)|(key(pos),marker)).collect();
    }
    #[cfg(feature="visual-shulker-astra")]
    pub(crate) fn dormant_owner(&self,pos:IVec3)->Option<IVec3>{self.dormant.get(&key(pos)).copied()}
    #[cfg(feature="visual-shulker-astra")]
    pub(crate) fn reserve_dormant(&mut self,marker:IVec3,pos:IVec3)->bool{
        if self.dormant_owner(pos).is_some_and(|old|old!=marker){return false;}
        self.dormant.insert(key(pos),marker);true
    }
    #[cfg(feature="visual-shulker-astra")]
    fn release_dormant(&mut self,marker:IVec3,pos:IVec3){
        if self.dormant_owner(pos)==Some(marker){self.dormant.remove(&key(pos));}
    }
    #[cfg(feature="visual-shulker-astra")]
    pub(crate) fn relocate(&mut self,i:usize,world:&World)->bool{
        let Some(guard)=self.guards.get(i)else{return false;};
        if world.dimension!=crate::dimension::Dimension::Final||guard.health<=0.||!world.is_resident(guard.pos)||!world.is_resident(guard.pos+guard.attached){return false;}
        let marker=guard.marker;let owner=guard.owner();
        for code in FALLBACK_Y.map(|y|y as i8).into_iter().chain(64..112){
            let p=marker+offset(code).unwrap();
            if self.guards.iter().any(|g|g.pos==p)||self.dormant_owner(p).is_some(){continue}
            if let Some(g)=Sentry::grounded(world,marker,p){
                let old=&mut self.guards[i];old.owner=Some(owner);old.burst=Some(old.center());
                old.pos=p;old.attached=g.attached;old.peek=0.;old.aimed=false;old.cooldown=20;old.flash=0;
                old.lost_support=false;return true
            }
        }
        false
    }
    #[cfg(feature="visual-shulker-astra")]
    pub(crate) fn extensions(&self)->Vec<SentryExtension>{
        let mut out=self.guards.iter().filter_map(Sentry::extension).collect::<Vec<_>>();
        out.sort_by_key(|r|key(r.marker));out
    }
    #[cfg(feature="visual-shulker-astra")]
    pub(crate) fn restore_extended(rows:impl IntoIterator<Item=SentryRecord>,ext:&[SentryExtension])->Option<Self>{
        if ext.is_empty()||ext.len()>CAP||ext.windows(2).any(|p|key(p[0].marker)>=key(p[1].marker)){return None;}
        let mut s=Self::default();let mut matched=0;
        let mut owners=std::collections::BTreeSet::new();
        for row in rows{
            let mut guard=row.restore()?;
            if !owners.insert(key(guard.pos)){return None;}
            if let Ok(i)=ext.binary_search_by_key(&key(row.marker),|x|key(x.marker)){
                ext[i].apply(row,&mut guard)?;matched+=1;
            }
            if s.guards.len()>=CAP||s.guards.iter().any(|old|old.marker==guard.marker||old.pos==guard.pos){return None;}
            s.guards.push(guard);
        }
        (matched==ext.len()).then_some(s)
    }
    pub(crate) fn projectile_clock(&self)->f32{self.time}
    pub(crate) fn restore_projectiles(&mut self,time:f32,bolts:Vec<Bolt>)->bool{
        if !time.is_finite()||!(0.0..STEP).contains(&time)||bolts.len()>CAP
            ||bolts.iter().any(|b|!b.valid_flight()){return false;}
        self.time=time;self.bolts=bolts;true
    }
    pub(crate) fn records(&self) -> impl ExactSizeIterator<Item = SentryRecord> + '_ {
        self.guards.iter().map(|g| {
            #[cfg(feature="visual-shulker-astra")] let (dy,side)=g.owner();
            #[cfg(not(feature="visual-shulker-astra"))] let (dy,side)=((g.pos.y-g.marker.y)as i8,SIDES.iter().position(|&s|s==g.attached).expect("âncora cardinal")as u8);
            SentryRecord{marker:g.marker,dy,side,health:g.health,cooldown:g.cooldown,sequence:g.sequence}
        })
    }

    pub(crate) fn restore(rows: impl IntoIterator<Item = SentryRecord>) -> Option<Self> {
        let mut sentries = Self::default();
        for row in rows {
            let guard = row.restore()?;
            if sentries.guards.len() >= CAP || sentries.guards.iter().any(|old|
                old.marker == guard.marker || old.pos == guard.pos)
            {
                return None;
            }
            sentries.guards.push(guard);
        }
        Some(sentries)
    }

    pub(crate) fn register_planned(&mut self, world: &World, placement: SentryPlacement) -> bool {
        if world.dimension != crate::dimension::Dimension::Final || self.guards.len() >= CAP {
            return false;
        }
        let Some((pos,support))=placement.cells() else { return false; };
        #[cfg(feature="visual-shulker-astra")] if self.dormant_owner(pos).is_some(){return false;}
        // Guardas a 0 HP também ocupam sua identidade no save.
        if self.guards.iter().any(|g|g.marker==placement.marker || g.pos==pos)
            || !world.is_resident(pos) || !world.is_resident(support)
            || !world.get_block(pos).is_air() { return false; }
        let id=world.get_block(support);
        if !world.registry.get(id).solid || !is_full_cube(id) { return false; }
        let Some(guard)=(SentryRecord {marker:placement.marker,dy:placement.dy,side:placement.side,
            health:HP,cooldown:20,sequence:0}).restore() else { return false; };
        self.guards.push(guard);
        true
    }

    #[cfg(any(all(test,feature="qa-end-city-region-catalog"),feature="qa-end-java-runtime"))]
    pub(crate) fn qa_valid_record(row:SentryRecord)->bool{row.restore().is_some()}

    #[cfg(any(all(test,feature="qa-end-city-region-catalog"),feature="qa-end-java-runtime"))]
    pub(crate) fn qa_register_region_record(&mut self,world:&World,row:SentryRecord,limit:usize)->bool{
        if world.dimension!=crate::dimension::Dimension::Final||self.guards.len()>=limit||row.health<=0.0{return false;}
        #[cfg(feature="visual-shulker-astra")]
        {return self.qa_register_region_extended(world,row,None,limit);}
        #[cfg(not(feature="visual-shulker-astra"))] {
            let Some(guard)=row.restore()else{return false;};
            let (pos,support)=(guard.pos,guard.pos+guard.attached);
            if self.guards.iter().any(|g|g.marker==row.marker||g.pos==pos)
                ||!world.is_resident(pos)||!world.is_resident(support)||!world.get_block(pos).is_air(){return false;}
            let id=world.get_block(support);
            if !world.registry.get(id).solid||!is_full_cube(id){return false;}
            self.guards.push(guard);true
        }
    }
    #[cfg(all(feature="visual-shulker-astra",any(all(test,feature="qa-end-city-region-catalog"),feature="qa-end-java-runtime")))]
    pub(crate) fn qa_register_region_extended(&mut self,world:&World,row:SentryRecord,ext:Option<SentryExtension>,limit:usize)->bool{
        if world.dimension!=crate::dimension::Dimension::Final||self.guards.len()>=limit||row.health<=0.0{return false;}
        let Some(mut guard)=row.restore()else{return false;};
        if let Some(ext)=ext{if ext.apply(row,&mut guard).is_none(){return false;}}
        let (pos,support)=(guard.pos,guard.pos+guard.attached);
        if self.guards.iter().any(|g|g.marker==row.marker||g.pos==pos)||self.dormant_owner(pos).is_some_and(|m|m!=row.marker)
            ||!world.is_resident(pos)||!world.is_resident(support)||!world.get_block(pos).is_air(){return false;}
        let id=world.get_block(support);
        if !world.registry.get(id).solid||!is_full_cube(id){return false;}
        self.release_dormant(row.marker,pos);self.guards.push(guard);true
    }

    /// Capture all changed state before removing dormant/dead entries.
    /// The isolated procedural profile owns the returned records.
    #[cfg(any(all(test,feature="qa-end-city-region-catalog"),feature="qa-end-java-runtime"))]
    pub(crate) fn qa_capture_region_records(&mut self,world:&World)->Vec<SentryRecord>{
        self.qa_capture_region_records_where(world,|_|true)
    }
    #[cfg(any(all(test,feature="qa-end-city-region-catalog"),feature="qa-end-java-runtime"))]
    pub(crate) fn qa_capture_region_records_where(&mut self,world:&World,mut active:impl FnMut(crate::chunk::ChunkPos)->bool)->Vec<SentryRecord>{
        let records=self.records().collect::<Vec<_>>();
        self.guards.retain(|g|{
            let support=g.pos+g.attached;
            g.health>0.0&&world.is_resident(g.pos)&&world.is_resident(support)
                &&active(crate::chunk::ChunkPos::from_world(g.pos.x,g.pos.z))
                &&active(crate::chunk::ChunkPos::from_world(support.x,support.z))
        });
        records
    }

    pub fn register(&mut self, world: &World, marker: IVec3) -> bool {
        if world.dimension != crate::dimension::Dimension::Final || self.guards.len() >= CAP
            || !valid_pos(marker) || self.guards.iter().any(|g| g.marker == marker)
        {
            return false;
        }
        for dy in FALLBACK_Y {
            let at = marker + IVec3::new(0, dy, 0);
            if let Some(s) = Sentry::grounded(world, marker, at) {
                #[cfg(feature="visual-shulker-astra")] if self.dormant_owner(s.pos).is_some(){return false;}
                if self.guards.iter().any(|old| old.pos == s.pos) {
                    return false;
                }
                self.guards.push(s);
                return true;
            }
        }
        false
    }
    /// Retorna quantidade de contatos da bala, não aplica efeito quando
    /// a casca rejeitar dano. Pausa sem entidade/alvo (orçamento).
    pub fn advance(&mut self, world: &World, target: Option<Aabb>, dt: f32) -> u32 {
        if self.guards.is_empty() && self.bolts.is_empty() {
            return 0;
        }
        if target.is_none() {
            self.bolts.clear();
        }
        self.time += dt.clamp(0., 0.1);
        let mut hits = 0;
        while self.time + 1e-6 >= STEP {
            self.time = (self.time - STEP).max(0.);
            for guard in &mut self.guards {
                if let Some(p) = guard.step(world, target) {
                    if self.bolts.len() < CAP {
                        self.bolts.push(p);
                    }
                }
            }
            #[cfg(feature="visual-shulker-astra")]
            for i in 0..self.guards.len(){
                if self.guards[i].health>0.&&self.guards[i].lost_support{self.relocate(i,world);}
            }
            if let Some(target) = target {
                self.bolts
                    .retain_mut(|bolt| match bolt.step(world, target) {
                        2 => {
                            hits += 1;
                            false
                        }
                        1 => true,
                        _ => false,
                    });
            }
        }
        hits
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        block::{AIR, PURPUR_BLOCK},
        chunk::ChunkPos,
        dimension::Dimension,
        endgame::{Projectile, ProjectileKind},
    };

    fn arena() -> (World, Sentries, Aabb) {
        let mut w = World::new_dimension(9, Dimension::Final);
        w.insert_chunk(crate::chunk::Chunk::new(ChunkPos::new(0, 0)));
        let at = IVec3::new(7, 160, 7);
        w.set_block_quiet(IVec3::new(7, 159, 7), PURPUR_BLOCK);
        let mut s = Sentries::default();
        assert!(s.register(&w, at));
        assert!(!s.register(&w, at));
        let t = crate::physics::Player::new(Vec3::new(11.5, 160., 7.5)).aabb();
        (w, s, t)
    }

    #[test]
    #[cfg(feature="visual-shulker-astra")]
    fn shulker_geodo(){
        let (mut w,mut r,_)=arena();
        w.set_block_quiet(IVec3::new(8,161,7),PURPUR_BLOCK);
        assert!(r.relocate(0,&w));
        assert_eq!(r.guards[0].attached,IVec3::new(1,0,0));
        for tint in 0..16{
            r.guards[0].tint=tint;
            let row=r.records().next().unwrap();assert_eq!((row.dy,row.side,row.cooldown),(0,0,20));
            let copy=Sentries::restore_extended(r.records(),&r.extensions()).unwrap();
            assert_eq!(copy.guards[0].tint,tint);
            assert_eq!(copy.guards[0].pos,r.guards[0].pos);
        }
    }
    #[test]
    fn shulker_so_dispara_aos_vinte_ticks_e_acerta_uma_vez() {
        let (w, mut r, body) = arena();
        let before = r.guards[0].health;
        assert_eq!(before, 30.);
        assert!(!r.guards[0].hurt(8., true));
        assert_eq!(r.guards[0].health, before);
        for _ in 0..19 {
            assert_eq!(r.advance(&w, Some(body), 0.05), 0);
        }
        assert!(r.bolts.is_empty());
        assert!(r.guards[0].peek > 0.9);
        r.advance(&w, Some(body), 0.05);
        assert_eq!(r.bolts.len(), 1);
        assert!((20..=110).contains(&r.guards[0].cooldown));
        let mut hits = 0;
        for _ in 0..20 {
            hits += r.advance(&w, Some(body), 0.05);
        }
        assert_eq!(hits, 1);
        assert!(r.guards[0].hurt(8., true));
        assert_eq!(r.guards[0].health, 22.);
    }

    #[test]
    fn shulker_parede_e_sem_alvo_nao_dispara() {
        let (mut w, mut r, body) = arena();
        for y in 159..=163 {
            w.set_block_quiet(IVec3::new(9, y, 7), PURPUR_BLOCK);
        }
        for _ in 0..60 {
            assert_eq!(r.advance(&w, Some(body), 0.05), 0);
        }
        assert!(r.bolts.is_empty() && r.guards[0].is_closed());
        for y in 159..=163 {
            w.set_block_quiet(IVec3::new(9, y, 7), AIR);
        }
        for _ in 0..20 {
            r.advance(&w, Some(body), 0.05);
        }
        assert_eq!(r.bolts.len(), 1);
        assert_eq!(r.advance(&w, None, 0.05), 0);
        assert!(r.bolts.is_empty());
    }

    #[test]
    fn shulker_flecha_real_rebate_fechado_e_tem_alvo_quando_aberto() {
        use crate::bow::{step_player_arrow_with_targets as step, ArrowEvent};
        let (w, mut r, body) = arena();
        let make = || {
            Projectile::new(
                ProjectileKind::PlayerArrow,
                Vec3::new(9., 160.55, 7.5),
                Vec3::new(-26., 0., 0.),
                7.,
            )
        };
        let mut p = make();
        assert_eq!(
            step(&mut p, &w, &[], None, &r.guards, &[], 0.05),
            ArrowEvent::Flying
        );
        assert!(p.vel.x > 0.);
        r.advance(&w, Some(body), 0.05);
        let mut p = make();
        assert_eq!(
            step(&mut p, &w, &[], None, &r.guards, &[], 0.05),
            ArrowEvent::HitShulker {
                index: 0,
                damage: 7.
            }
        );
    }

    #[test]
    fn shulker_dano_de_casca_e_levitacao_usam_o_corpo_real() {
        let (mut w, _, _) = arena();
        let mut player = crate::physics::Player::new(Vec3::new(11.5, 160., 7.5));
        w.set_block_quiet(IVec3::new(11, 159, 7), PURPUR_BLOCK);
        player.levitation_speed = 1.;
        for _ in 0..20 {
            player.update(&w, Vec3::ZERO, false, false, 0.05);
        }
        assert!((0.7..1.1).contains(&(player.pos.y - 160.)));
        let mut effects = crate::alchemy::EffectSet::new();
        effects.apply(crate::alchemy::EffectKind::Levitation, 0, LEVITATION_SECS);
        assert_eq!(
            effects.amplifier(crate::alchemy::EffectKind::Levitation),
            Some(0)
        );
    }
    #[cfg(feature="visual-shulker-astra")]
    #[test]
    fn shulker_geodo_relocation_rejects_dormant_and_unloaded(){
        let mut w=World::new_dimension(9,Dimension::Final);
        w.insert_chunk(crate::chunk::Chunk::new(ChunkPos::new(0,0)));
        w.insert_chunk(crate::chunk::Chunk::new(ChunkPos::new(1,0)));
        let marker=IVec3::new(15,160,7);let dest=IVec3::new(16,160,7);
        let floor=marker+IVec3::new(0,-1,0);
        w.set_block_quiet(floor,PURPUR_BLOCK);let mut r=Sentries::default();assert!(r.register(&w,marker));
        w.set_block_quiet(floor,AIR);w.set_block_quiet(dest+IVec3::new(1,0,0),PURPUR_BLOCK);
        let original=r.records().next().unwrap();
        assert!(r.reserve_dormant(IVec3::new(19,160,7),dest));
        assert!(!r.relocate(0,&w));assert_eq!(r.guards[0].pos,marker);assert_eq!(r.records().next().unwrap(),original);
        r.reset_dormant(std::iter::empty());
        assert!(r.relocate(0,&w));assert_eq!(r.guards[0].pos,dest);
        assert_eq!(r.records().next().unwrap(),original);assert_eq!(r.extensions()[0].offset,64);
        // Source is now on the neighboring chunk; removal is not a
        // support destruction event and must not move the stored body.
        assert!(w.remove_chunk(ChunkPos::new(1,0)).is_some());
        r.advance(&w,None,0.05);assert_eq!(r.guards[0].pos,dest);
        assert!(!r.relocate(0,&w));
        println!("SHULKER_GEODO_RELOCATE_OK dormant_veto=1 atomic_refusal=1 canonical_owner=1 exact_search=1 unloaded_no_relocation=1");
    }
    #[test]
    fn shulker_bala_se_destroi_com_flecha_e_nao_atravessa_barreira() {
        use crate::bow::{step_player_arrow_with_targets as step, ArrowEvent};
        let (mut w, _, target) = arena();
        let bolt = Bolt {
            pos: Vec3::new(8.9, 160.9, 7.5),
            source:None,
            velocity: Vec3::new(STEP_SPEED, 0., 0.),
            age: 0,
            turn: 0,
        };
        let mut arrow = Projectile::new(
            ProjectileKind::PlayerArrow,
            Vec3::new(8.2, 160.9, 7.5),
            Vec3::new(24., 0., 0.),
            5.,
        );
        assert_eq!(
            step(&mut arrow, &w, &[], None, &[], &[bolt], 0.05),
            ArrowEvent::HitShulkerBolt { index: 0 }
        );
        for y in 157..=165 {
            for z in 3..=12 {
                w.set_block_quiet(IVec3::new(9, y, z), PURPUR_BLOCK);
            }
        }
        let mut stopped = bolt;
        assert_ne!(stopped.step(&w, target), 2);
        assert_eq!(stopped.pos, bolt.pos);
        assert!(!w.is_solid(stopped.pos.block_pos()));
    }
}
