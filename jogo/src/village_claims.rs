//! Reivindicações de POI derivadas dos aldeões persistidos. Um bloco
//! válido pode ter um só dono, inclusive no tick de aquisição/reabertura.
//! Sem varrer blocos por frame: candidatos de aquisição filtram seções
//! pela máscara de IDs e percorrem só seções possíveis, no relógio de
//! busca. Não carrega chunks nem altera o codec de aldeões.
use std::collections::HashMap;
use crate::{
    block::{bed_block,bed_facing,facing_offset,is_bed,is_bed_head,BlockId},
    chunk::{ChunkPos,CHUNK_SIZE,SECTION_HEIGHT,WORLD_HEIGHT},
    math::{IVec3,Vec3},mobs::{Mob,MobKind},village::{Profession,VillagerData,OFFERS_PER_PROFESSION},
    world::World,
};

/// FindPointOfInterestTask.POI_SORTING_RADIUS (Yarn Java 1.21.1).
pub const POI_RADIUS:i32=48;
// Limite de busca nesta adaptação. O retry/backoff e a agenda Java
// completa ainda não foram portados; não é a duração de um turno.
const SEARCH_DELAY:f32=2.0;
// Quem não chegou a ser examinado retorna antes dos pedidos já
// atendidos; evita que IDs prioritários sem caminho monopolizem a fila.
const BUDGET_RETRY:f32=0.25;
pub const MAX_POI_SEARCHES_PER_TICK:u32=4;
pub const MAX_POI_CELLS_PER_TICK:u32=32_768;
const MAX_CANDIDATES:usize=8;

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Probe<T>{Valid(T),Missing,Cold}
fn block_probe(world:&World,p:IVec3)->Probe<BlockId>{
    if !(0..WORLD_HEIGHT).contains(&p.y){Probe::Missing}
    else if !world.is_resident(p){Probe::Cold}
    else{Probe::Valid(world.get_block(p))}
}
/// Identidade da cama é a cabeça, mesmo quando memória antiga guarda
/// os pés. A outra metade precisa corresponder na mesma orientação.
pub fn bed_head(world:&World,p:IVec3)->Probe<IVec3>{
    let id=match block_probe(world,p){
        Probe::Valid(id) if is_bed(id)=>id,
        Probe::Cold=>return Probe::Cold,
        _=>return Probe::Missing,
    };
    let facing=bed_facing(id);let(dx,dz)=facing_offset(facing);
    let sign=if is_bed_head(id){-1}else{1};
    let Some(x)=p.x.checked_add(dx*sign)else{return Probe::Missing;};
    let Some(z)=p.z.checked_add(dz*sign)else{return Probe::Missing;};
    let other=IVec3::new(x,p.y,z);
    match block_probe(world,other){
        Probe::Valid(q) if q==bed_block(!is_bed_head(id),facing)=>
            Probe::Valid(if is_bed_head(id){p}else{other}),
        Probe::Cold=>Probe::Cold,
        _=>Probe::Missing,
    }
}

fn workstation_probe(world:&World,data:&VillagerData)->Probe<IVec3>{
    let Some(profession)=data.profession else{return Probe::Missing;};
    match block_probe(world,data.workstation){
        Probe::Valid(id) if profession.matches_workstation(id)=>Probe::Valid(data.workstation),
        Probe::Cold=>Probe::Cold,
        _=>Probe::Missing,
    }
}

#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct SearchStats{pub sections_considered:u32,pub sections_scanned:u32,pub cells_scanned:u32}
#[derive(Default)]
pub struct Claims {
    beds:HashMap<IVec3,u64>,
    work:HashMap<IVec3,(u64,u32)>,
    pub search:SearchStats,
    pub searches:u32,
    pub nav:crate::village_nav::NavBudget,
}
impl Claims {
    pub fn bed_owner(&self,head:IVec3)->Option<u64>{self.beds.get(&head).copied()}
    pub fn work_owner(&self,pos:IVec3)->Option<u64>{self.work.get(&pos).map(|x|x.0)}
    pub fn owns_work(&self,id:u64,data:&VillagerData)->bool{
        data.profession.is_some()&&self.work_owner(data.workstation)==Some(id)
    }
    pub fn bed_for(&self,world:&World,id:u64,data:&VillagerData)->Option<IVec3>{
        match bed_head(world,data.bed){
            Probe::Valid(head) if self.bed_owner(head)==Some(id)=>Some(head),
            _=>None,
        }
    }
}

fn distance_sq(a:IVec3,b:IVec3)->i64{
    let x=i64::from(a.x)-i64::from(b.x);let y=i64::from(a.y)-i64::from(b.y);let z=i64::from(a.z)-i64::from(b.z);
    // Só se aplica aos cubos do raio de busca.
    x*x+y*y+z*z
}

#[derive(Clone,Copy)]
enum Search {Bed,Work(Option<Profession>)}
fn matches_search(id:BlockId,search:Search)->bool{
    match search{
        Search::Bed=>is_bed_head(id),
        Search::Work(locked)=>Profession::from_workstation(id).is_some_and(|p|locked.is_none_or(|q|q==p)),
    }
}

/// The POI predicates enumerate exact IDs. A high unrelated block ID
/// must not consume the entire conservative scan budget for a low ID.
/// For an actual high POI ID, retain the summary's conservative fallback.
fn section_matches_search(summary:&crate::chunk::SectionSummary,search:Search)->bool{
    let may=|id:BlockId|{
        let word=usize::from(id.0)/64;
        summary.id_mask.get(word).map_or(summary.has_unknown_id,
            |bits|bits&(1u64<<(id.0%64))!=0)
    };
    match search{
        Search::Bed=>(0..4).any(|facing|may(bed_block(true,facing))),
        Search::Work(Some(profession))=>may(profession.workstation()),
        Search::Work(None)=>Profession::ALL.into_iter().any(|p|may(p.workstation())),
    }
}

/// Procura num raio de 48 blocos, sem gerar chunks. A máscara é
/// conservadora: IDs obsoletos só causam leitura extra, nunca falso
/// candidato. O resultado é revalidado do bloco real antes da reserva.
/// Desempate espacial determinístico da adaptação, não o pathfinding Java.
fn candidates(world:&World,center:IVec3,search:Search,claims:&Claims)->(Vec<(IVec3,BlockId)>,SearchStats){
    let min=ChunkPos::from_world(center.x.saturating_sub(POI_RADIUS),center.z.saturating_sub(POI_RADIUS));
    let max=ChunkPos::from_world(center.x.saturating_add(POI_RADIUS),center.z.saturating_add(POI_RADIUS));
    let low=(center.y.saturating_sub(POI_RADIUS)).max(0);
    let high=(center.y.saturating_add(POI_RADIUS)).min(WORLD_HEIGHT-1);
    let mut stats=SearchStats::default();let mut best:Vec<((i64,i32,i32,i32),IVec3,BlockId)>=Vec::with_capacity(MAX_CANDIDATES);
    let cells_left=MAX_POI_CELLS_PER_TICK.saturating_sub(claims.search.cells_scanned);
    if low>high||cells_left==0{return (Vec::new(),stats);}
    let center_chunk=ChunkPos::from_world(center.x,center.z);
    let mut chunks=Vec::new();
    for cz in min.z..=max.z{for cx in min.x..=max.x{
        if world.chunk(ChunkPos::new(cx,cz)).is_some(){chunks.push(ChunkPos::new(cx,cz));}
    }}
    chunks.sort_unstable_by_key(|p|((i64::from(p.x)-i64::from(center_chunk.x)).pow(2)+(i64::from(p.z)-i64::from(center_chunk.z)).pow(2),p.x,p.z));
    'scan: for cp in chunks{
        let Some(chunk)=world.chunk(cp)else{continue;};
        let(ox,oz)=chunk.pos.origin();
        for sy in (low/SECTION_HEIGHT)..=(high/SECTION_HEIGHT){
            stats.sections_considered+=1;
            if !section_matches_search(&chunk.section_summary(sy as usize),search){continue;}
            stats.sections_scanned+=1;
            for y in (sy*SECTION_HEIGHT).max(low)..=((sy+1)*SECTION_HEIGHT-1).min(high){
                for z in 0..CHUNK_SIZE{for x in 0..CHUNK_SIZE{
                    if stats.cells_scanned>=cells_left{break 'scan;}
                    stats.cells_scanned+=1;
                    let id=chunk.get(x,y,z);if !matches_search(id,search){continue;}
                    let p=IVec3::new(ox+x,y,oz+z);let dist=distance_sq(center,p);
                    if dist>i64::from(POI_RADIUS).pow(2){continue;}
                    let available=match search{
                        Search::Bed=>!claims.beds.contains_key(&p)&&bed_head(world,p)==Probe::Valid(p),
                        Search::Work(_)=>!claims.work.contains_key(&p),
                    };
                    if !available{continue;}
                    let key=(dist,p.x,p.y,p.z);
                    if best.len()<MAX_CANDIDATES||best.last().is_some_and(|b|key<b.0){
                        best.push((key,p,id));best.sort_unstable_by_key(|b|b.0);best.truncate(MAX_CANDIDATES);
                    }
                }}
            }
        }
    }
    (best.into_iter().map(|(_,p,id)|(p,id)).collect(),stats)
}
fn add_stats(total:&mut SearchStats,x:SearchStats){
    total.sections_considered=total.sections_considered.saturating_add(x.sections_considered);
    total.sections_scanned=total.sections_scanned.saturating_add(x.sections_scanned);
    total.cells_scanned=total.cells_scanned.saturating_add(x.cells_scanned);
}
fn alive(m:&Mob)->bool{m.kind==MobKind::Villager&&m.health.is_finite()&&m.health>0.&&m.villager.is_some()}

/// Reconstrução determinística das reivindicações a partir das posições
/// persistidas. O experiente tem prioridade na disputa de estação;
/// IDs desempataram apenas para manter a adaptação repetível. Reservas
/// novas entram no mapa imediatamente, antes do próximo aldeão.
pub fn reconcile(world:&World,mobs:&mut[Mob],player:Vec3,is_day:bool,dt:f32)->Claims{
    let mut claims=Claims::default();
    for m in mobs.iter().filter(|m|alive(m)){
        let d=m.villager.unwrap();
        if let Probe::Valid(p)=bed_head(world,d.bed){
            let owner=claims.beds.entry(p).or_insert(m.id);*owner=(*owner).min(m.id);
        }
        if let Probe::Valid(p)=workstation_probe(world,&d){
            if m.is_juvenile(){continue;}
            let winner=claims.work.entry(p).or_insert((m.id,d.xp));
            if d.xp>winner.1||(d.xp==winner.1&&m.id<winner.0){*winner=(m.id,d.xp);}
        }
    }
    // Registros fora do alcance continuam donos, mas não buscam/trocam
    // profissão enquanto a IA está congelada. Um chunk frio não é AIR.
    let mut pending=Vec::new();
    for (i,m) in mobs.iter_mut().enumerate(){
        if !alive(m)||!world.is_resident(m.pos.block_pos())||(m.pos-player).length()>80.{continue;}
        let juvenile=m.is_juvenile();
        let Some(d)=m.villager.as_mut()else{continue;};
        d.claim_timer=(d.claim_timer-dt.max(0.)).max(0.);
        if d.claim_timer>0.{continue;}
        let bed=bed_head(world,d.bed);let work=workstation_probe(world,d);
        let need_bed=match bed{Probe::Cold=>false,Probe::Missing=>true,Probe::Valid(p)=>claims.bed_owner(p)!=Some(m.id)};
        let need_work=is_day&&!juvenile&&match work{Probe::Cold=>false,Probe::Missing=>true,Probe::Valid(p)=>claims.work_owner(p)!=Some(m.id)};
        if need_bed||need_work{
            d.claim_timer=SEARCH_DELAY;
            pending.push((i,need_bed,need_work,d.xp,m.id));
        }
    }
    pending.sort_unstable_by(|a,b|b.3.cmp(&a.3).then_with(||a.4.cmp(&b.4)));
    for (i,need_bed,need_work,_,id) in pending{
        let m=&mut mobs[i];let d=m.villager.as_mut().unwrap();let center=m.pos.block_pos();
        use crate::village_nav::{plan,Purpose,Plan};
        let mut budget_deferred=false;
        if need_bed&&claims.searches<MAX_POI_SEARCHES_PER_TICK&&!claims.nav.exhausted()&&claims.search.cells_scanned<MAX_POI_CELLS_PER_TICK{
            claims.searches+=1;
            let (candidate,s)=candidates(world,center,Search::Bed,&claims);add_stats(&mut claims.search,s);
            let points:Vec<_>=candidate.iter().map(|(p,_)|*p).collect();
            if let Plan::Found(route)=plan(world,m.pos,&points,Purpose::Bed,&mut claims.nav){
                d.bed=route.target;claims.beds.insert(route.target,id);
                if !is_day{d.poi_route=Some(route);d.poi_route_retry=0.;}
            }
        }else if need_bed{budget_deferred=true;}
        if need_work{
            if d.xp==0{
                d.profession=None;d.uses=[0;OFFERS_PER_PROFESSION];d.restock_timer=0.;
            }
            if claims.searches<MAX_POI_SEARCHES_PER_TICK&&!claims.nav.exhausted()&&claims.search.cells_scanned<MAX_POI_CELLS_PER_TICK{
                claims.searches+=1;
                let (candidate,s)=candidates(world,center,Search::Work(d.profession),&claims);add_stats(&mut claims.search,s);
                let points:Vec<_>=candidate.iter().map(|(p,_)|*p).collect();
                if let Plan::Found(route)=plan(world,m.pos,&points,Purpose::Work,&mut claims.nav){
                    d.profession=Profession::from_workstation(world.get_block(route.target));d.workstation=route.target;
                    claims.work.insert(route.target,(id,d.xp));
                    d.poi_route=Some(route);d.poi_route_retry=0.;
                }
            }else{budget_deferred=true;}
            d.target=None;
        }
        if budget_deferred{d.claim_timer=BUDGET_RETRY;}
    }
    claims
}

/// Procura vaga real para a criança, reaproveitando identidade da cama,
/// orçamento residente e pathfinder. Não altera reivindicação dos pais.
pub fn vacant_bed_for_birth(world:&World,mobs:&[Mob],parent:Vec3,budget:&mut crate::village_nav::NavBudget)->crate::village_nav::Plan{
    let mut claims=Claims::default();
    for m in mobs.iter().filter(|m|alive(m)){
        if let Probe::Valid(p)=bed_head(world,m.villager.unwrap().bed){
            claims.beds.entry(p).or_insert(m.id);
        }
    }
    let (candidates,stats)=candidates(world,parent.block_pos(),Search::Bed,&claims);
    let points:Vec<_>=candidates.into_iter().filter_map(|(p,_)|crate::villager_breed::bed_clear(world,p).then_some(p)).collect();
    let result=crate::village_nav::plan(world,parent,&points,crate::village_nav::Purpose::Bed,budget);
    if matches!(result,crate::village_nav::Plan::NoPath)&&stats.cells_scanned>=MAX_POI_CELLS_PER_TICK{
        crate::village_nav::Plan::Deferred
    }else{result}
}

#[cfg(test)]
#[test]
fn villager_claims_reopen_loser_gets_second_poi_headless(){
    use crate::{block::{STONE,AIR,COMPOSTER},save::{world_to_bytes,world_from_bytes},mobs::update_mobs,village_restock::DayStamp};
    let mut w=World::new(7401);
    let work=IVec3::new(8,160,7);let bed=IVec3::new(8,160,10);
    let other_work=IVec3::new(12,160,7);let other_bed=IVec3::new(12,160,10);
    for x in 5..=14{for z in 5..=14{for y in 159..=163{w.set_block_quiet(IVec3::new(x,y,z),if y==159{STONE}else{AIR});}}}
    w.set_block_quiet(work,COMPOSTER);assert!(crate::building::place_bed(&mut w,bed,0));
    let Probe::Valid(head)=bed_head(&w,bed)else{panic!("bed");};
    w.restock_clock=DayStamp::new(5,0.25);
    let mut w=world_from_bytes(&world_to_bytes(&w)).unwrap();
    // App reset_streaming_around_player primes radius 2 on reopen.
    w.generate_area(ChunkPos::new(0,0),2);
    let unknown=w.chunks().map(|c|c.section_summaries().iter().filter(|s|s.has_unknown_id).count()).sum::<usize>();
    assert_eq!(w.chunks().count(),25);
    assert!(unknown>0);
    // Both villager memories intentionally reference a shared bed/work
    // after the initial trades, with the exact original App positions.
    let mut mobs=Vec::new();
    for (id,x,b,xp,uses) in [(91,8.5,bed,4,2),(92,10.5,head,2,1)]{
        let mut m=Mob::new(MobKind::Villager,Vec3::new(x,160.,8.5),id);m.id=id;
        let mut d=VillagerData::new(Some(Profession::Farmer),b,b,work,b);d.xp=xp;d.uses[0]=uses;
        m.villager=Some(d);mobs.push(m);
    }
    let player=Vec3::new(8.5,160.,11.5);
    update_mobs(&mut mobs,&w,player,false,1.,0.05);
    w.set_block_quiet(other_work,COMPOSTER);assert!(crate::building::place_bed(&mut w,other_bed,0));
    for m in &mut mobs{m.villager.as_mut().unwrap().claim_timer=0.;}
    let c=reconcile(&w,&mut mobs,player,true,0.);
    assert!(c.search.cells_scanned<MAX_POI_CELLS_PER_TICK);
    assert_eq!(c.searches,2);
    let beds=[c.bed_for(&w,91,&mobs[0].villager.unwrap()).unwrap(),c.bed_for(&w,92,&mobs[1].villager.unwrap()).unwrap()];
    assert_ne!(beds[0],beds[1]);
    println!("POI_EXACT_SUMMARY_REOPEN_OK resident=25 unknown_sections={unknown} scanned={} cells={} searches={} nav_nodes={} nav_probes={}",c.search.sections_scanned,c.search.cells_scanned,c.searches,c.nav.nodes,c.nav.probes);
    assert_eq!(c.work_owner(work),Some(91));assert_eq!(c.work_owner(other_work),Some(92));
}

#[cfg(test)]
#[test]
fn poi_exact_summary_does_not_match_unrelated_high_ids(){
    let mut chunk=crate::chunk::Chunk::new(ChunkPos::new(0,0));
    chunk.set(1,160,1,BlockId(3000));
    let summary=chunk.section_summary(160usize/SECTION_HEIGHT as usize);
    assert!(summary.has_unknown_id);
    assert!(summary.any_id(is_bed_head)); // generic conservative contract unchanged
    assert!(!section_matches_search(&summary,Search::Bed));
    assert!(!section_matches_search(&summary,Search::Work(None)));
    for facing in 0..4{
        chunk.set(1+facing as i32,160,2,bed_block(true,facing));
    }
    for (i, p) in Profession::ALL.into_iter().enumerate(){
        chunk.set(1+i as i32,160,3,p.workstation());
    }
    let summary=chunk.section_summary(160usize/SECTION_HEIGHT as usize);
    assert!(section_matches_search(&summary,Search::Bed));
    assert!(section_matches_search(&summary,Search::Work(None)));
    for p in Profession::ALL {assert!(section_matches_search(&summary,Search::Work(Some(p))));}
}
