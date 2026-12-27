//! Urso polar (frente muse/urso-polar): comportamento clássico
//! aproximado — neutro (só revida quem o fere), adulto às vezes
//! com 1–2 filhotes, defende o filhote (ataca quem chega perto
//! dele ou o fere), caça raposa e salmão, nada bem e fica em pé
//! ao atacar. Não reproduz com comida (clássico: sem item de
//! reprodução) e dropa peixe cru. Tempos/raios são aproximações
//! declaradas, não medidos no Java.
//!
//! O mundo não tem bioma "planície nevada" nem "oceano
//! congelado" como rótulo: a planície de gelo é a taiga nevada
//! (temperatura < 0,28, neve/gelo na superfície) e o oceano
//! congelado é oceano/oceano profundo com temperatura < 0,28
//! (a geração já põe gelo na superfície dessa água). Blocos/
//! itens 3300..=3399 reservados sem uso (nenhum bloco ou item
//! novo: o urso usa peixe existente).
use crate::biome::Biome;

pub const HEALTH: f32 = 30.0;
pub const HALF_WIDTH: f32 = 0.7;
pub const HEIGHT: f32 = 1.4;
pub const WALK_SPEED: f32 = 1.9;
pub const CHASE_SPEED: f32 = 4.4;
pub const SWIM_SPEED: f32 = 2.8;
/// Dano do golpe (clássico normal; a casca escala por dificuldade).
pub const DAMAGE: f32 = 6.0;
pub const ATTACK_RANGE: f32 = 2.2;
pub const SPAWN_CAP: usize = 4;
/// Adulto reconhece o filhote neste raio (defesa/seguir).
pub const CUB_LINK_RANGE: f32 = 16.0;
/// Jogador a até esta distância do filhote provoca o adulto.
pub const PLAYER_NEAR_CUB_RANGE: f32 = 10.0;
pub const HUNT_RANGE: f32 = 16.0;
/// Nascimento: % de vir com filhote(s) — 1 filhote ou 2.
pub const CUB_ONE_PERCENT: u64 = 20;
pub const CUB_TWO_PERCENT: u64 = 15;
/// Tempo em pé a cada golpe (modelo levanta o tronco).
pub const STAND_SECS: f32 = 0.7;
/// Temperatura abaixo da qual a água congela na geração.
pub const FROZEN_TEMP_MAX: f32 = 0.28;

/// Local de nascimento: taiga nevada (a "planície de gelo" do
/// mundo) ou oceano congelado (oceano frio, gelo na superfície).
pub fn local_de_spawn(biome: Biome, temperature: f32) -> bool {
    match biome {
        Biome::SnowyTaiga => true,
        Biome::Ocean | Biome::DeepOcean => temperature < FROZEN_TEMP_MAX,
        _ => false,
    }
}

/// Quantos filhotes acompanham o adulto sorteado (`roll` 0..100).
pub fn filhotes_do_grupo(roll: u64) -> usize {
    let r = roll % 100;
    if r < CUB_TWO_PERCENT {
        2
    } else if r < CUB_TWO_PERCENT + CUB_ONE_PERCENT {
        1
    } else {
        0
    }
}

/// Presa de caça entre os mobs (salmão vem da frota do bacalhau).
pub fn eh_presa(kind: crate::mobs::MobKind) -> bool {
    kind == crate::mobs::MobKind::Fox
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drops::DroppedItem;
    use crate::item::{ItemRegistry, ITEM_COD, ITEM_SALMON, ITEM_WHEAT};
    use crate::math::{IVec3, Vec3};
    use crate::mobs::{apply_mob_hits, update_mobs_full, Mob, MobKind, MobOutcome, MobState};
    use crate::world::World;

    fn arena() -> World {
        let mut world = World::new(7);
        for x in -40..=40 {
            for z in -40..=40 {
                world.set_block_quiet(IVec3::new(x, 100, z), crate::block::GRASS);
            }
        }
        world
    }

    fn step(world: &World, mobs: &mut Vec<Mob>, player: Vec3,
        ground: &mut Vec<DroppedItem>) -> MobOutcome {
        update_mobs_full(
            mobs, world, player, true, 0.5, 0.05, false, None, None, None, None,
            ground, crate::golfinho::PlayerWater::Dry, false, |_| {},
        )
    }

    #[test]
    fn urso_regra_spawn_drop_e_sem_reproducao() {
        assert!(local_de_spawn(Biome::SnowyTaiga, 0.1));
        assert!(local_de_spawn(Biome::Ocean, 0.2));
        assert!(local_de_spawn(Biome::DeepOcean, 0.27));
        assert!(!local_de_spawn(Biome::Ocean, 0.5));
        assert!(!local_de_spawn(Biome::Plains, 0.1));
        assert!(!local_de_spawn(Biome::Desert, 0.1));
        assert!(!local_de_spawn(Biome::Forest, 0.1));
        // Grupo: maioria só o adulto, às vezes 1–2 filhotes.
        let (mut so, mut um, mut dois) = (0, 0, 0);
        for roll in 0..100u64 {
            match filhotes_do_grupo(roll) {
                0 => so += 1,
                1 => um += 1,
                _ => dois += 1,
            }
        }
        assert_eq!((so, um, dois), (65, 20, 15));
        // Sem reprodução com comida (clássico).
        let mut bear = Mob::new(MobKind::PolarBear, Vec3::new(0.5, 101.0, 0.5), 5);
        assert_eq!(bear.health, HEALTH);
        for item in [ITEM_SALMON, ITEM_COD, ITEM_WHEAT] {
            assert!(!crate::breeding::accepts_food(MobKind::PolarBear, item));
            assert!(!crate::breeding::feed(&mut bear, item, 0));
        }
        // Drop: só peixe cru (bacalhau/salmão 0..=2), filhote nada.
        let registry = ItemRegistry::new();
        let (mut cod, mut salmon, mut vazio) = (false, false, false);
        for seed in 1..=200u64 {
            let mut bear = Mob::new(MobKind::PolarBear, Vec3::ZERO, seed);
            let (stacks, _xp) = bear.death_loot_all(&registry);
            if stacks.is_empty() {
                vazio = true;
            }
            for stack in stacks {
                assert!(stack.count <= 2, "0..=2 por peixe");
                match stack.item {
                    ITEM_COD => cod = true,
                    ITEM_SALMON => salmon = true,
                    outro => panic!("drop inesperado {outro:?}"),
                }
            }
        }
        assert!(cod && salmon && vazio, "bacalhau, salmão e às vezes nada");
        let mut cub = Mob::new(MobKind::PolarBear, Vec3::ZERO, 9);
        cub.make_juvenile();
        let (stacks, xp) = cub.death_loot_all(&registry);
        assert!(stacks.is_empty() && xp == 0, "filhote não dropa");
        println!("URSO_REGRA_OK spawn=3 grupo=65/20/15 sem_reproducao=1 drop_peixe=1");
    }

    #[test]
    fn urso_neutro_mas_defende_filhote_e_revida() {
        let world = arena();
        let mut ground = Vec::new();
        // Adulto sozinho: jogador colado não provoca.
        let bear = Mob::new(MobKind::PolarBear, Vec3::new(0.5, 101.0, 0.5), 11);
        let mut mobs = vec![bear];
        let mut dano = 0.0;
        for _ in 0..100 {
            dano += step(&world, &mut mobs, Vec3::new(3.5, 101.0, 0.5), &mut ground)
                .player_damage;
        }
        assert_eq!(dano, 0.0, "neutro sem filhote não ataca");
        // Com filhote: jogador perto do filhote provoca o adulto,
        // que persegue, fica em pé e bate.
        let adult = Mob::new(MobKind::PolarBear, Vec3::new(3.5, 101.0, 0.5), 101);
        let mut cub = Mob::new(MobKind::PolarBear, Vec3::new(0.5, 101.0, 0.5), 103);
        cub.make_juvenile();
        let mut mobs = vec![adult, cub];
        let (mut dano, mut em_pe) = (0.0, false);
        for _ in 0..200 {
            dano += step(&world, &mut mobs, Vec3::new(-3.5, 101.0, 0.5), &mut ground)
                .player_damage;
            em_pe |= mobs[0].bear_standing();
            if dano > 0.0 {
                break;
            }
        }
        assert!(dano >= DAMAGE, "defendeu o filhote batendo: {dano}");
        assert!(em_pe, "ficou em pé ao atacar");
        // Jogador longe do filhote: adulto calmo de novo.
        let adult = Mob::new(MobKind::PolarBear, Vec3::new(3.5, 101.0, 0.5), 105);
        let mut cub = Mob::new(MobKind::PolarBear, Vec3::new(0.5, 101.0, 0.5), 107);
        cub.make_juvenile();
        let mut mobs = vec![adult, cub];
        let mut dano = 0.0;
        for _ in 0..100 {
            dano += step(&world, &mut mobs, Vec3::new(30.5, 101.0, 0.5), &mut ground)
                .player_damage;
        }
        assert_eq!(dano, 0.0, "jogador longe do filhote não provoca");
        // Ferido pelo jogador, revida (neutro clássico).
        let mut bear = Mob::new(MobKind::PolarBear, Vec3::new(0.5, 101.0, 0.5), 16);
        bear.hurt(2.0, Vec3::new(1.0, 0.0, 0.0));
        let mut mobs = vec![bear];
        let mut dano = 0.0;
        for _ in 0..200 {
            dano += step(&world, &mut mobs, Vec3::new(6.5, 101.0, 0.5), &mut ground)
                .player_damage;
            if dano > 0.0 {
                break;
            }
        }
        assert!(dano >= DAMAGE, "revidou quem o feriu: {dano}");
        // Mob fere o filhote: adulto ataca o agressor.
        let registry = ItemRegistry::new();
        let adult = Mob::new(MobKind::PolarBear, Vec3::new(4.5, 101.0, 0.5), 111);
        let mut cub = Mob::new(MobKind::PolarBear, Vec3::new(0.5, 101.0, 0.5), 113);
        cub.make_juvenile();
        let wolf = Mob::new(MobKind::Wolf, Vec3::new(-2.5, 101.0, 0.5), 115);
        let (cub_id, wolf_id) = (cub.id, wolf.id);
        let mut mobs = vec![adult, cub, wolf];
        apply_mob_hits(&mut mobs, &[(cub_id, 2.0, Vec3::new(1.0, 0.0, 0.0), Some(wolf_id))],
            &registry);
        let wolf_hp = mobs.iter().find(|m| m.id == wolf_id).unwrap().health;
        for _ in 0..300 {
            let out = step(&world, &mut mobs, Vec3::new(30.5, 101.0, 0.5), &mut ground);
            apply_mob_hits(&mut mobs, &out.mob_hits, &registry);
            if mobs.iter().find(|m| m.id == wolf_id)
                .is_none_or(|m| m.health < wolf_hp) {
                break;
            }
        }
        assert!(mobs.iter().find(|m| m.id == wolf_id)
            .is_none_or(|m| m.health < wolf_hp),
            "adulto atacou quem feriu o filhote");
        println!("URSO_DEFESA_OK neutro=1 perto_filhote=1 em_pe=1 revida=1 agressor_mob=1");
    }

    #[test]
    fn urso_caca_raposa_que_foge_e_morde_salmao() {
        // Arena cercada: a raposa foge do urso e encurrala.
        let mut world = arena();
        for i in -14..=14 {
            for y in 101..=103 {
                world.set_block_quiet(IVec3::new(i, y, -14), crate::block::STONE);
                world.set_block_quiet(IVec3::new(i, y, 14), crate::block::STONE);
                world.set_block_quiet(IVec3::new(-14, y, i), crate::block::STONE);
                world.set_block_quiet(IVec3::new(14, y, i), crate::block::STONE);
            }
        }
        let registry = ItemRegistry::new();
        let player = Vec3::new(30.5, 101.0, 0.5);
        let bear = Mob::new(MobKind::PolarBear, Vec3::new(0.5, 101.0, 0.5), 21);
        let fox = Mob::new(MobKind::Fox, Vec3::new(5.5, 101.0, 0.5), 22);
        let mut mobs = vec![bear, fox];
        let mut ground = Vec::new();
        step(&world, &mut mobs, player, &mut ground);
        assert_eq!(mobs[1].state, MobState::Flee, "raposa foge do urso");
        let mut bites = 0;
        for _ in 0..1200 {
            let out = step(&world, &mut mobs, player, &mut ground);
            bites += out.mob_hits.len();
            apply_mob_hits(&mut mobs, &out.mob_hits, &registry);
            if !mobs.iter().any(|m| m.kind == MobKind::Fox) {
                break;
            }
        }
        assert!(bites >= 2, "mordeu até matar (HP10, dano6): {bites}");
        assert!(!mobs.iter().any(|m| m.kind == MobKind::Fox), "raposa caçada morreu");
        // Salmão da frota: a casca publica o peixe mirado e o
        // urso morde (bear_fish_bites).
        let world = arena();
        let bear = Mob::new(MobKind::PolarBear, Vec3::new(0.5, 101.0, 0.5), 23);
        let mut mobs = vec![bear];
        let mut ground = Vec::new();
        let mut fish_bites = Vec::new();
        for _ in 0..200 {
            mobs[0].bear_fish = Some((7, Vec3::new(5.5, 101.2, 0.5)));
            let out = step(&world, &mut mobs, player, &mut ground);
            fish_bites.extend(out.bear_fish_bites);
            if !fish_bites.is_empty() {
                break;
            }
        }
        assert_eq!(fish_bites.first().map(|b| b.0), Some(7), "mordeu o salmão");
        assert!(fish_bites[0].1 >= DAMAGE as u8, "dano da mordida no peixe");
        println!("URSO_CACA_OK raposa_foge=1 raposa_morta=1 mordidas={bites} salmao=1");
    }

    #[test]
    fn urso_nada_sem_afundar_atras_do_agressor() {
        // Piscina: fundo 98, água 99–100, margem na grama 100.
        let mut world = arena();
        for x in -6..=6 {
            for z in -4..=4 {
                world.set_block_quiet(IVec3::new(x, 98, z), crate::block::STONE);
                world.set_block_quiet(IVec3::new(x, 99, z), crate::block::WATER);
                world.set_block_quiet(IVec3::new(x, 100, z), crate::block::WATER);
            }
        }
        let mut bear = Mob::new(MobKind::PolarBear, Vec3::new(0.5, 99.8, 0.5), 31);
        bear.hurt(1.0, Vec3::new(1.0, 0.0, 0.0));
        let mut mobs = vec![bear];
        let mut ground = Vec::new();
        let mut min_y = f32::MAX;
        for _ in 0..400 {
            step(&world, &mut mobs, Vec3::new(10.5, 101.0, 0.5), &mut ground);
            min_y = min_y.min(mobs[0].pos.y);
            if mobs[0].pos.x > 5.0 {
                break;
            }
        }
        assert!(mobs[0].pos.x > 5.0, "nadou até a margem: x={}", mobs[0].pos.x);
        assert!(min_y > 98.8, "não afundou (min_y={min_y})");
        println!("URSO_NADO_OK margem=1 min_y={min_y:.2}");
    }

    #[test]
    fn urso_nasce_no_gelo_as_vezes_com_filhote() {
        use crate::mobs::Spawner;
        // Centro cuja vizinhança de spawn (anel 18..36) é toda
        // local de urso do tipo pedido.
        let ok_em = |x: i32, z: i32| {
            local_de_spawn(
                crate::biome::biome_at(7, x, z),
                crate::biome::climate_at(7, x, z).temperature,
            )
        };
        let centro = |quer_oceano: bool| {
            for cz in (-12288..=12288).step_by(48) {
                for cx in (-12288..=12288).step_by(48) {
                    let biome = crate::biome::biome_at(7, cx, cz);
                    let oceano = matches!(biome, Biome::Ocean | Biome::DeepOcean);
                    if oceano != quer_oceano || !ok_em(cx, cz) {
                        continue;
                    }
                    let anel = [(24, 0), (-24, 0), (0, 24), (0, -24),
                        (17, 17), (-17, 17), (17, -17), (-17, -17)];
                    if anel.iter().all(|&(dx, dz)| ok_em(cx + dx, cz + dz)) {
                        return Some((cx, cz));
                    }
                }
            }
            None
        };
        for quer_oceano in [false, true] {
            let (cx, cz) = centro(quer_oceano).expect("gelo na seed 7");
            let mut world = World::new(7);
            let chao = if quer_oceano { crate::block::ICE } else { crate::block::GRASS };
            for x in cx - 45..=cx + 45 {
                for z in cz - 45..=cz + 45 {
                    world.set_block_quiet(IVec3::new(x, 100, z), chao);
                }
            }
            let player = Vec3::new(cx as f32 + 0.5, 101.0, cz as f32 + 0.5);
            let mut viu_adulto = false;
            let mut viu_filhote = false;
            for seed in 1..=40u64 {
                let mut spawner = Spawner::new(seed);
                let mut mobs: Vec<Mob> = Vec::new();
                for _ in 0..400 {
                    if let Some(mob) = spawner.tick_difficulty_passivos(
                        &world, &mobs, player, 0.5, 0.05, 0, true) {
                        mobs.push(mob);
                    }
                }
                let bears: Vec<_> = mobs.iter()
                    .filter(|m| m.kind == MobKind::PolarBear).collect();
                assert!(bears.len() <= SPAWN_CAP, "teto respeitado");
                assert!(bears.iter().all(|m| m.health == HEALTH));
                viu_adulto |= bears.iter().any(|m| !m.is_juvenile());
                viu_filhote |= bears.iter().any(|m| m.is_juvenile());
                if viu_adulto && viu_filhote {
                    break;
                }
            }
            assert!(viu_adulto, "adulto nasceu no gelo (oceano={quer_oceano})");
            assert!(viu_filhote, "às vezes vem filhote (oceano={quer_oceano})");
        }
        println!("URSO_SPAWN_OK taiga_nevada=1 oceano_congelado=1 filhote_as_vezes=1");
    }
}

/// Source client interpolation is separate from the server body. Source
/// server metadata audit 52046234046: client animation steps +/-1, clamps
/// to [0,6], uses lerp(previous,current,partial)/6. No saved client state.
#[cfg(feature="qa-spawn-egg-polar-bear")]
#[derive(Clone,Copy,Debug,Default)]
pub(crate) struct SourceStandPose{previous:u8,current:u8,fraction:f32}
#[cfg(feature="qa-spawn-egg-polar-bear")]
impl SourceStandPose{
    pub(crate) fn advance(&mut self,standing:bool,ticks:u64,partial:f32){
        if !partial.is_finite()||!(0.0..=1.0).contains(&partial){return;}
        // Same flag sampled for completed client ticks in this frame.
        // Seven steps saturate both endpoints, so larger constant-state
        // batches are equivalent without unbounded work.
        for _ in 0..ticks.min(7){self.previous=self.current;self.current=if standing{(self.current+1).min(6)}else{self.current.saturating_sub(1)};}
        self.fraction=partial;
    }
    pub(crate) fn progress(self)->f32{
        (f32::from(self.previous)+(f32::from(self.current)-f32::from(self.previous))*self.fraction)/6.
    }
}
#[cfg(all(test,feature="qa-spawn-egg-polar-bear"))]
#[test]
fn spawn_egg_polar_bear_client_stand_source_interpolation(){
    let mut p=SourceStandPose::default();assert_eq!(p.progress(),0.);
    p.advance(true,1,0.);assert_eq!(p.progress(),0.);
    p.advance(true,0,0.5);assert_eq!(p.progress(),0.5/6.);
    p.advance(true,5,1.);assert_eq!(p.progress(),1.);
    p.advance(false,1,0.5);assert_eq!(p.progress(),5.5/6.);
    p.advance(false,6,1.);assert_eq!(p.progress(),0.);
    p.advance(true,100,0.2);assert_eq!(p.progress(),1.);
    p.advance(false,100,0.7);assert_eq!(p.progress(),0.);
    println!("SPAWN_EGG_POLAR_BEAR_STAND_OK client_tick6=1 interpolated=1 bounded=1 server_body_independent=1");
}

#[cfg(all(test,feature="qa-spawn-egg-polar-bear"))]
#[test]
fn spawn_egg_polar_bear_native_standing_does_not_change_server_body(){
    use crate::{block::GRASS,math::{IVec3,Vec3},world::World,mobs::{Mob,MobKind,update_mobs_full}};
    let mut w=World::new(7);w.generate_area(crate::chunk::ChunkPos::new(0,0),1);
    for x in -5..=16{for z in -5..=16{for y in 219..=224{w.set_block_quiet(IVec3::new(x,y,z),if y==219{GRASS}else{crate::block::AIR});}}}
    let mut bear=Mob::new(MobKind::PolarBear,Vec3::new(8.5,220.,8.5),71);assert!(bear.mark_egg_spawned());
    bear.hurt(1.,Vec3::ZERO);let mut mobs=vec![bear];let mut drops=Vec::new();let mut seen=false;
    for _ in 0..80{
        update_mobs_full(&mut mobs,&w,Vec3::new(10.0,220.,8.5),true,0.5,0.05,false,None,None,None,None,&mut drops,crate::golfinho::PlayerWater::Dry,false,|_|{});
        let m=&mut mobs[0];m.complete_selected_bear_visual(1,1.);
        assert_eq!(m.def().half_width,0.7);assert_eq!(m.def().height,1.4);
        if m.bear_standing()&&m.bear_stand_progress()>=0.5{seen=true;break}
    }
    assert!(seen,"native bear trigger must advance actual pose");
    println!("SPAWN_EGG_POLAR_BEAR_NATIVE_STAND_OK actual_ai_flag=1 client_animation=1 authoritative_geometry_constant=1");
}
