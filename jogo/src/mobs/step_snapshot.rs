//! Coalesced immutable snapshots candidate. No change to target choice,
 //! ordering, health conditions, random draws or default activation.
use super::*;
#[cfg(feature="qa-golem-created-live")]
type Hostile=(u64,Vec3,MobKind);
#[cfg(not(feature="qa-golem-created-live"))]
type Hostile=(u64,Vec3);
#[derive(Debug,Default,PartialEq)]
pub(super) struct Rows{
    pub(super) hostiles:Vec<Hostile>,pub(super) vex_alive:usize,
    pub(super) fauna_snapshot:Vec<(u64,MobKind,Vec3,bool)>,
    pub(super) villagers:Vec<(u64,Vec3)>,pub(super) village_targets:Vec<(u64,Vec3)>,
    pub(super) prey:Vec<(u64,Vec3,MobKind,f32)>,
    pub(super) fox_prey:Vec<(u64,Vec3)>,pub(super) fox_wolves:Vec<Vec3>,
    pub(super) bear_cubs:Vec<(Vec3,Option<u64>,f32)>,pub(super) bear_adults:Vec<Vec3>,
    pub(super) bear_foxes:Vec<(u64,Vec3)>,pub(super) bear_positions:Vec<(u64,Vec3)>,
    pub(super) panda_positions:Vec<(u64,Vec3)>,pub(super) pod:Vec<(u64,Vec3)>,
}
pub(super) fn enabled()->bool{
    static ENABLED:std::sync::OnceLock<bool>=std::sync::OnceLock::new();
    *ENABLED.get_or_init(||std::env::var("TECHCRAFT_PERF_MOB_SNAPSHOTS").as_deref()==Ok("1"))
}
pub(super) fn legacy(mobs:&[Mob])->Rows{
    let hostiles: Vec<_> = mobs
        .iter()
        .filter(|m| m.def().hostile || (m.def().neutral && m.aggro_timer > 0.0))
        .map(|m|{
            #[cfg(feature="qa-golem-created-live")]
            { (m.id,m.pos,m.kind) }
            #[cfg(not(feature="qa-golem-created-live"))]
            { (m.id,m.pos) }
        })
        .collect();
    let vex_alive = mobs.iter().filter(|m| m.kind == MobKind::Vex && m.health > 0.0).count();
    // Retrato p/ a fauna infernal (zoglin ataca tudo, piglin
    // foge de zoglin e caça hoglin, filhotes seguem adultos).
    // Só monta se houver algum deles vivo.
    let fauna_snapshot:Vec<(u64,MobKind,Vec3,bool)>=
        if mobs.iter().any(|m|m.kind.is_fauna_infernal()&&m.health>0.){
            mobs.iter().filter(|m|m.health>0.)
                .map(|m|(m.id,m.kind,m.pos,m.is_juvenile())).collect()
        }else{Vec::new()};
    let villagers: Vec<(u64, Vec3)> = mobs
        .iter()
        .filter(|m| m.kind == MobKind::Villager)
        .map(|m| (m.id, m.pos))
        .collect();
    // Alvos da vila p/ invasor de onda: aldeoes e o golem
    // defensor (cerco.rs); zumbi segue mirando so aldeao.
    let village_targets: Vec<(u64, Vec3)> = mobs
        .iter()
        .filter(|m| matches!(m.kind, MobKind::Villager | MobKind::Golem) && m.health > 0.0)
        .map(|m| (m.id, m.pos))
        .collect();
    // Retrato das presas aquáticas p/ o axolote caçar sem
    // emprestar a lista inteira dentro do retain_mut.
    let prey: Vec<(u64, Vec3, MobKind, f32)> = mobs
        .iter()
        .filter(|m| crate::mobs_restantes::axolotl_prey(m.kind) && m.health > 0.0)
        .map(|m| (m.id, m.pos, m.kind, m.health))
        .collect();
    // Retrato p/ a raposa: presas (galinha/coelho) e predadores
    // dos quais fugir (lobo e urso polar). Só monta se houver
    // raposa viva (custo zero no resto do jogo).
    let (fox_prey,fox_wolves):(Vec<(u64,Vec3)>,Vec<Vec3>)=
        if mobs.iter().any(|m|m.kind==MobKind::Fox&&m.health>0.){
            (mobs.iter()
                .filter(|m|crate::raposa::eh_presa(m.kind)&&m.health>0.)
                .map(|m|(m.id,m.pos)).collect(),
             mobs.iter()
                .filter(|m|matches!(m.kind,MobKind::Wolf|MobKind::PolarBear)
                    &&m.health>0.)
                .map(|m|m.pos).collect())
        }else{(Vec::new(),Vec::new())};
    // Retrato p/ o urso polar: filhotes (defesa), adultos
    // (filhote segue), raposas (caça) e posições p/ resolver o
    // agressor mob. Só monta se houver urso vivo.
    let (bear_cubs,bear_adults,bear_foxes,bear_positions):
        (Vec<(Vec3,Option<u64>,f32)>,Vec<Vec3>,Vec<(u64,Vec3)>,Vec<(u64,Vec3)>)=
        if mobs.iter().any(|m|m.kind==MobKind::PolarBear&&m.health>0.){
            (mobs.iter()
                .filter(|m|m.kind==MobKind::PolarBear&&m.is_juvenile()&&m.health>0.)
                .map(|m|(m.pos,m.bear_anger_mob,m.aggro_timer)).collect(),
             mobs.iter()
                .filter(|m|m.kind==MobKind::PolarBear&&!m.is_juvenile()&&m.health>0.)
                .map(|m|m.pos).collect(),
             mobs.iter()
                .filter(|m|crate::urso::eh_presa(m.kind)&&m.health>0.)
                .map(|m|(m.id,m.pos)).collect(),
             mobs.iter().filter(|m|m.health>0.).map(|m|(m.id,m.pos)).collect())
        }else{(Vec::new(),Vec::new(),Vec::new(),Vec::new())};
    // Posições p/ o panda resolver o agressor mob.
    let panda_positions:Vec<(u64,Vec3)>=
        if mobs.iter().any(|m|m.kind==MobKind::Panda&&m.health>0.){
            mobs.iter().filter(|m|m.health>0.).map(|m|(m.id,m.pos)).collect()
        }else{Vec::new()};
    // Retrato do grupo de golfinhos + revide coletivo: quem feriu
    // um deles apanha do grupo inteiro num raio clássico.
    let pod: Vec<(u64, Vec3)> = mobs
        .iter()
        .filter(|m| m.kind == MobKind::Dolphin && m.health > 0.0)
        .map(|m| (m.id, m.pos))
        .collect();
    Rows{hostiles,vex_alive,fauna_snapshot,villagers,village_targets,prey,fox_prey,fox_wolves,bear_cubs,bear_adults,bear_foxes,bear_positions,panda_positions,pod}
}

pub(super) fn coalesced(mobs:&[Mob])->Rows{
    // Presence prepass keeps the original conditional vectors exactly
    // empty when their consumer is absent. Do not read mutated mobs.
    let mut fauna=false;let mut fox=false;let mut bear=false;let mut panda=false;
    for m in mobs{
        if m.health>0.{
            fauna|=m.kind.is_fauna_infernal();
            fox|=m.kind==MobKind::Fox;
            bear|=m.kind==MobKind::PolarBear;
            panda|=m.kind==MobKind::Panda;
        }
    }
    let mut r=Rows::default();
    for m in mobs{
        let def=m.def();
        if def.hostile||(def.neutral&&m.aggro_timer>0.){
            #[cfg(feature="qa-golem-created-live")]
            r.hostiles.push((m.id,m.pos,m.kind));
            #[cfg(not(feature="qa-golem-created-live"))]
            r.hostiles.push((m.id,m.pos));
        }
        // Legacy villagers and hostiles deliberately include dead
        // entities until retain_mut. Preserve their exact old predicates.
        if m.kind==MobKind::Villager{r.villagers.push((m.id,m.pos));}
        if !(m.health>0.){continue;}
        if m.kind==MobKind::Vex{r.vex_alive+=1;}
        if fauna{r.fauna_snapshot.push((m.id,m.kind,m.pos,m.is_juvenile()));}
        if matches!(m.kind,MobKind::Villager|MobKind::Golem){r.village_targets.push((m.id,m.pos));}
        if crate::mobs_restantes::axolotl_prey(m.kind){r.prey.push((m.id,m.pos,m.kind,m.health));}
        if fox{
            if crate::raposa::eh_presa(m.kind){r.fox_prey.push((m.id,m.pos));}
            if matches!(m.kind,MobKind::Wolf|MobKind::PolarBear){r.fox_wolves.push(m.pos);}
        }
        if bear{
            if m.kind==MobKind::PolarBear{
                if m.is_juvenile(){r.bear_cubs.push((m.pos,m.bear_anger_mob,m.aggro_timer));}
                else{r.bear_adults.push(m.pos);}
            }
            if crate::urso::eh_presa(m.kind){r.bear_foxes.push((m.id,m.pos));}
            r.bear_positions.push((m.id,m.pos));
        }
        if panda{r.panda_positions.push((m.id,m.pos));}
        if m.kind==MobKind::Dolphin{r.pod.push((m.id,m.pos));}
    }
    r
}

#[cfg(test)]
mod tests{
    use super::*;
    use std::{hint::black_box,time::{Duration,Instant}};
    fn fixture(n:usize,mixed:bool)->Vec<Mob>{
        let common=[MobKind::Zombie,MobKind::Cow,MobKind::Villager,MobKind::Sheep,
            MobKind::Skeleton,MobKind::Golem,MobKind::Creeper,MobKind::Chicken,
            MobKind::Rabbit,MobKind::Wolf,MobKind::Pig,MobKind::Spider];
        let extra=[MobKind::Fox,MobKind::PolarBear,MobKind::Panda,MobKind::Piglin,
            MobKind::Vex,MobKind::Dolphin,MobKind::Squid,MobKind::Axolotl,
            MobKind::Hoglin,MobKind::Zoglin,MobKind::Drowned,MobKind::Allay];
        (0..n).map(|i|{
            let kind=if mixed&&i%3==0{extra[(i/3)%extra.len()]}else{common[i%common.len()]};
            let mut m=Mob::new(kind,Vec3::new(2.5+(i%12)as f32,150.,2.5+((i/12)%12)as f32),i as u64*2+1);
            if i%17==3{m.health=0.;}
            if i%11==5{m.aggro_timer=3.25;}
            if matches!(kind,MobKind::PolarBear|MobKind::Cow|MobKind::Hoglin)&&i%2==0{m.make_juvenile();}
            if kind==MobKind::PolarBear&&i%2==0{m.bear_anger_mob=Some(77);}
            m
        }).collect()
    }
    fn witness(r:&Rows)->Vec<u8>{
        fn u(b:&mut Vec<u8>,v:u64){b.extend(v.to_le_bytes());}
        fn f(b:&mut Vec<u8>,v:f32){b.extend(v.to_bits().to_le_bytes());}
        fn v(b:&mut Vec<u8>,p:Vec3){f(b,p.x);f(b,p.y);f(b,p.z);}
        fn ids(b:&mut Vec<u8>,rows:&[(u64,Vec3)]){
            u(b,rows.len()as u64);for &(id,p)in rows{u(b,id);v(b,p);}
        }
        fn pts(b:&mut Vec<u8>,rows:&[Vec3]){
            u(b,rows.len()as u64);for &p in rows{v(b,p);}
        }
        let mut b=Vec::new();u(&mut b,r.hostiles.len()as u64);
        for row in &r.hostiles{
            u(&mut b,row.0);v(&mut b,row.1);
            #[cfg(feature="qa-golem-created-live")] u(&mut b,row.2 as u64);
        }
        u(&mut b,r.vex_alive as u64);
        u(&mut b,r.fauna_snapshot.len()as u64);
        for &(id,kind,p,juvenile) in &r.fauna_snapshot{u(&mut b,id);u(&mut b,kind as u64);v(&mut b,p);u(&mut b,u64::from(juvenile));}
        ids(&mut b,&r.villagers);ids(&mut b,&r.village_targets);
        u(&mut b,r.prey.len()as u64);for &(id,p,kind,hp)in &r.prey{u(&mut b,id);v(&mut b,p);u(&mut b,kind as u64);f(&mut b,hp);}
        ids(&mut b,&r.fox_prey);pts(&mut b,&r.fox_wolves);
        u(&mut b,r.bear_cubs.len()as u64);for &(p,a,t)in &r.bear_cubs{v(&mut b,p);u(&mut b,u64::from(a.is_some()));u(&mut b,a.unwrap_or(0));f(&mut b,t);}
        pts(&mut b,&r.bear_adults);ids(&mut b,&r.bear_foxes);ids(&mut b,&r.bear_positions);ids(&mut b,&r.panda_positions);ids(&mut b,&r.pod);
        b
    }
    #[test]
    fn mob_snapshot_exact_rows_and_real_tick(){
        let mut total=0;let mut bytes=0;
        for n in [0,1,7,24,64,128,512,1024]{
            for mixed in [false,true]{
                let mut bodies=fixture(n,mixed);
                for order in 0..4{
                    if order==1{bodies.reverse();}
                    if order==2&&n>0{bodies.rotate_left(n/2);}
                    if order==3&&n>0{
                        bodies[0].pos.x=f32::from_bits(0x7fc12345);
                        bodies[0].aggro_timer=-0.;
                        if n>1{bodies[1].health=f32::NAN;bodies[1].pos.z=-0.;}
                    }
                    let a=witness(&legacy(&bodies));let b=witness(&coalesced(&bodies));
                    assert_eq!(a,b,"n={n} mixed={mixed} order={order}");total+=1;bytes+=a.len();
                }
            }
        }
        let mut world=World::new(114);
        for x in 0..16{for z in 0..16{
            world.set_block_quiet(IVec3::new(x,149,z),crate::block::GRASS);
            for y in 150..155{world.set_block_quiet(IVec3::new(x,y,z),crate::block::AIR);}
        }}
        let mut actual_ticks=0;
        for mixed in [false,true]{
            let mut a=fixture(48,mixed);let mut b=a.clone();
            let mut ga=Vec::new();let mut gb=Vec::new();
            for tick in 0..12{
                let player=Vec3::new(8.5,150.,8.5);
                let mut ca=Vec::new();let mut cb=Vec::new();
                let oa=super::super::update_mobs_full_impl(&mut a,&world,player,true,-0.3,0.05,false,
                    None,None,None,None,&mut ga,crate::golfinho::PlayerWater::Dry,false,
                    #[cfg(feature="qa-barter-escrow")] None,false,|m|ca.push((m.id,m.pos)));
                let ob=super::super::update_mobs_full_impl(&mut b,&world,player,true,-0.3,0.05,false,
                    None,None,None,None,&mut gb,crate::golfinho::PlayerWater::Dry,false,
                    #[cfg(feature="qa-barter-escrow")] None,true,|m|cb.push((m.id,m.pos)));
                // Full debug repr covers every ordinary finite body and
                // event field. Rows above separately compare raw float bits.
                assert_eq!(format!("{a:?}"),format!("{b:?}"),"bodies tick={tick}");
                assert_eq!(format!("{oa:?}"),format!("{ob:?}"),"outcome tick={tick}");
                assert_eq!(ga,gb);assert_eq!(ca,cb);actual_ticks+=1;
            }
        }
        println!("MOB_SNAPSHOT_EXACT_OK row_cases={total} bytes={bytes} actual_ticks={actual_ticks} order=1 old_predicates=1");
    }
    fn quantiles(mut v:Vec<Duration>)->(f64,f64){
        v.sort_unstable();(v[v.len()/2].as_secs_f64()*1e6,v[(v.len()*95/100).min(v.len()-1)].as_secs_f64()*1e6)
    }
    fn pair(mobs:&[Mob],mixed:bool)->(f64,f64){
        for _ in 0..12{black_box(legacy(black_box(mobs)));black_box(coalesced(black_box(mobs)));}
        let mut a=vec![];let mut b=vec![];
        for i in 0..161{
            for mode in [i%2==0,i%2!=0] {
                let t=Instant::now();
                for _ in 0..24{
                    if mode{black_box(coalesced(black_box(mobs)));}else{black_box(legacy(black_box(mobs)));}
                }
                (if mode{&mut b}else{&mut a}).push(t.elapsed());
            }
        }
        let(a50,a95)=quantiles(a);let(b50,b95)=quantiles(b);
        let gain=(a50-b50)/a50*100.;let p95=(b95-a95)/a95*100.;
        println!("MOB_SNAPSHOT_BENCH n={} mixed={} old_p50_us={:.4} new_p50_us={:.4} old_p95_us={:.4} new_p95_us={:.4} gain={gain:.2} p95_regress={p95:.2}",mobs.len(),u8::from(mixed),a50/24.,b50/24.,a95/24.,b95/24.);
        (gain,p95)
    }
    fn actual_pair(world:&World,fixture:&[Mob],mixed:bool)->(f64,f64){
        let mut old=vec![];let mut new=vec![];
        for i in 0..41{
            for mode in [i%2==0,i%2!=0]{
                let mut mobs=fixture.to_vec();let mut ground=Vec::new();
                let t=Instant::now();
                black_box(super::super::update_mobs_full_impl(&mut mobs,world,Vec3::new(8.5,150.,8.5),true,-0.3,0.05,false,
                    None,None,None,None,&mut ground,crate::golfinho::PlayerWater::Dry,false,
                    #[cfg(feature="qa-barter-escrow")] None,mode,|_|{}));
                (if mode{&mut new}else{&mut old}).push(t.elapsed());
                black_box(mobs);
            }
        }
        let(a50,a95)=quantiles(old);let(b50,b95)=quantiles(new);
        let gain=(a50-b50)/a50*100.;let p95=(b95-a95)/a95*100.;
        println!("MOB_SNAPSHOT_ACTUAL_TICK_BENCH n={} mixed={} old_p50_us={a50:.4} new_p50_us={b50:.4} old_p95_us={a95:.4} new_p95_us={b95:.4} gain={gain:.2} p95_regress={p95:.2}",fixture.len(),u8::from(mixed));
        (gain,p95)
    }
    #[test]
    #[ignore="explicit paired CPU benchmark; not a gameplay or Acer FPS claim"]
    fn mob_snapshot_paired_benchmark(){
        let mut accept=true;
        for n in [24,128,512]{
            for mixed in [false,true]{
                let (gain,p95)=pair(&fixture(n,mixed),mixed);
                accept&=gain>=15.&&p95<=5.;
            }
        }
        let mut world=World::new(114);
        for x in 0..16{for z in 0..16{
            world.set_block_quiet(IVec3::new(x,149,z),crate::block::GRASS);
            for y in 150..155{world.set_block_quiet(IVec3::new(x,y,z),crate::block::AIR);}
        }}
        for mixed in [false,true]{
            let (gain,p95)=actual_pair(&world,&fixture(48,mixed),mixed);
            accept&=gain>=15.&&p95<=5.;
        }
        println!("MOB_SNAPSHOT_BENCH_RESULT decision={} default=off full_tick_threshold=15 p95_limit=5 synthetic_authored=1 acer=0",if accept{"candidate"}else{"veto"});
    }
}
