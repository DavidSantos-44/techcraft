//! Mobs vanilla que faltavam (Java 1.21.1): camelo, farejador
//! (sniffer), bogged (esqueleto do pântano) e creaking com o coração
//! de creaking e o jardim pálido básico (carvalho pálido + musgo
//! pálido). Código e desenho próprios, sem assets.
//!
//! IDs de bloco a partir de 1700 (1200 cavernas, 1300 bastião, 1400
//! monumento, 1500 mansão, 1600 estruturas menores); itens a partir
//! de 1700 em `item.rs`; tiles 1024..=1043 no fim do atlas em
//! `texture.rs` (depois das estruturas restantes, 1009..=1023;
//! mansão 1003..=1008), sem deslocar índice existente.
//!
//! Comportamentos (modelo clássico, contidos ao motor daqui):
//! - Camelo: passivo do deserto e da vila de arenito, senta/levanta,
//!   selável e montável (um jogador — singleplayer; o segundo assento
//!   do clássico não tem quem ocupe), dash com recarga ao montar.
//! - Farejador: nasce do ovo (saque do templo do deserto), fareja e
//!   escava sementes antigas (tocha/flor-tocha e jarro) em solo mole;
//!   as sementes plantam em terra arada e crescem.
//! - Bogged: esqueleto de vida menor que atira flecha de veneno,
//!   nasce à noite perto da água (não há bioma pântano neste mundo;
//!   rio/lago/margem fazem o papel); tesoura tira os cogumelos.
//! - Creaking: só existe à noite, ligado a um coração de creaking
//!   no tronco pálido; congela quando o jogador olha para ele e só
//!   morre quando o coração é quebrado (dano nele não adianta).

use crate::block::{BlockId, DIRT, GRASS};
use crate::item::ItemId;
use crate::math::{IVec3, Vec3};
use crate::world::World;

/// Tronco de carvalho pálido (jardim pálido).
pub const PALE_OAK_LOG: BlockId = BlockId(1700);
/// Folhas de carvalho pálido.
pub const PALE_OAK_LEAVES: BlockId = BlockId(1701);
/// Tábuas de carvalho pálido.
pub const PALE_OAK_PLANKS: BlockId = BlockId(1702);
/// Bloco de musgo pálido (chão do jardim pálido).
pub const PALE_MOSS_BLOCK: BlockId = BlockId(1703);
/// Coração de creaking: nasce dentro do tronco pálido e ancora o
/// creaking à noite; quebrar o coração mata o creaking.
pub const CREAKING_HEART: BlockId = BlockId(1704);
/// Ovo de farejador e suas rachaduras (0 íntegro .. 2 quase).
pub const SNIFFER_EGG_FIRST: BlockId = BlockId(1705);
/// Flor-tocha plantada: estágios 0..=2 (2 = flor madura).
pub const TORCHFLOWER_CROP_FIRST: BlockId = BlockId(1708);
/// Planta-jarro plantada: estágios 0..=2 (2 = jarro maduro).
pub const PITCHER_CROP_FIRST: BlockId = BlockId(1711);
pub const LAST: BlockId = BlockId(1713);

pub fn sniffer_egg(stage: u8) -> BlockId {
    BlockId(SNIFFER_EGG_FIRST.0 + stage.min(2) as u16)
}
pub fn egg_stage(id: BlockId) -> Option<u8> {
    if (SNIFFER_EGG_FIRST.0..SNIFFER_EGG_FIRST.0 + 3).contains(&id.0) {
        Some((id.0 - SNIFFER_EGG_FIRST.0) as u8)
    } else {
        None
    }
}
pub fn torchflower_crop(stage: u8) -> BlockId {
    BlockId(TORCHFLOWER_CROP_FIRST.0 + stage.min(2) as u16)
}
pub fn pitcher_crop(stage: u8) -> BlockId {
    BlockId(PITCHER_CROP_FIRST.0 + stage.min(2) as u16)
}
/// (é flor-tocha?, estágio) de uma cultura antiga plantada.
pub fn ancient_crop(id: BlockId) -> Option<(bool, u8)> {
    if (TORCHFLOWER_CROP_FIRST.0..TORCHFLOWER_CROP_FIRST.0 + 3).contains(&id.0) {
        Some((true, (id.0 - TORCHFLOWER_CROP_FIRST.0) as u8))
    } else if (PITCHER_CROP_FIRST.0..PITCHER_CROP_FIRST.0 + 3).contains(&id.0) {
        Some((false, (id.0 - PITCHER_CROP_FIRST.0) as u8))
    } else {
        None
    }
}
pub fn is_new_mob_block(id: BlockId) -> bool {
    (PALE_OAK_LOG.0..=LAST.0).contains(&id.0)
}

/// Nome vanilla do bloco (loot/modelo dos arquivos do jogador).
pub fn vanilla_name(id: BlockId) -> Option<&'static str> {
    Some(match id {
        PALE_OAK_LOG => "pale_oak_log",
        PALE_OAK_LEAVES => "pale_oak_leaves",
        PALE_OAK_PLANKS => "pale_oak_planks",
        PALE_MOSS_BLOCK => "pale_moss_block",
        CREAKING_HEART => "creaking_heart",
        x if egg_stage(x).is_some() => "sniffer_egg",
        x if ancient_crop(x).is_some_and(|(t, _)| t) => "torchflower_crop",
        x if ancient_crop(x).is_some() => "pitcher_crop",
        _ => return None,
    })
}

// ---- Camelo ---------------------------------------------------------------

pub const CAMEL_HEALTH: f32 = 32.0;
/// Velocidade de passeio; montado anda mais e o dash dispara.
pub const CAMEL_RIDE_SPEED: f32 = 5.2;
pub const CAMEL_DASH_SPEED: f32 = 14.0;
pub const CAMEL_DASH_SECS: f32 = 0.55;
pub const CAMEL_DASH_COOLDOWN_SECS: f32 = 2.75;

// ---- Farejador ------------------------------------------------------------

pub const SNIFFER_HEALTH: f32 = 14.0;
/// Intervalo entre escavações (o clássico fareja, anda até o ponto
/// e escava; aqui o ciclo é contido no lugar, sobre solo mole).
pub const SNIFFER_DIG_MIN_SECS: f32 = 18.0;
pub const SNIFFER_DIG_MAX_SECS: f32 = 36.0;
/// Tempo farejando/escavando parado antes de soltar a semente.
pub const SNIFFER_SNIFF_SECS: f32 = 3.0;

/// Solo onde o farejador escava sementes antigas.
pub fn diggable_soil(id: BlockId) -> bool {
    matches!(id, GRASS | DIRT | PALE_MOSS_BLOCK)
}

/// Semente antiga que sai da escavação (sorteio do chamador).
pub fn dug_seed(roll: u64) -> ItemId {
    if roll % 2 == 0 {
        crate::item::ITEM_TORCHFLOWER_SEEDS
    } else {
        crate::item::ITEM_PITCHER_POD
    }
}

/// Um passo de crescimento da cultura antiga (random tick): sobe um
/// estágio com luz, como o trigo. Devolve se mudou.
pub fn grow_ancient_crop(world: &mut World, pos: IVec3, roll: u64) -> bool {
    let Some((torch, stage)) = ancient_crop(world.get_block(pos)) else {
        return false;
    };
    if stage >= 2 {
        return false;
    }
    let (sky, block) = world.get_light(pos);
    if sky.max(block) < 9 || roll % 3 != 0 {
        return false;
    }
    world.set_block(
        pos,
        if torch {
            torchflower_crop(stage + 1)
        } else {
            pitcher_crop(stage + 1)
        },
    );
    true
}

/// Eclosão do ovo de farejador ao redor do jogador: varredura
/// pequena (1×/s pela casca), cada ovo tem chance de rachar um
/// estágio; no último, nasce o filhote e o ovo some. Devolve as
/// posições alteradas (remesh) e os filhotes para a casca adicionar.
pub fn tick_sniffer_eggs(
    world: &mut World,
    center: IVec3,
    roll: &mut dyn FnMut() -> u64,
) -> (Vec<IVec3>, Vec<crate::mobs::Mob>) {
    let mut changed = Vec::new();
    let mut hatched = Vec::new();
    for dz in -8..=8 {
        for dy in -4..=4 {
            for dx in -8..=8 {
                let pos = IVec3::new(center.x + dx, center.y + dy, center.z + dz);
                let Some(stage) = egg_stage(world.get_block(pos)) else {
                    continue;
                };
                // ~1/6 por segundo: eclosão em dezenas de segundos,
                // mais rápido sobre musgo (o clássico acelera no musgo).
                let below = world.get_block(IVec3::new(pos.x, pos.y - 1, pos.z));
                let odds = if below == PALE_MOSS_BLOCK { 3 } else { 6 };
                if roll() % odds != 0 {
                    continue;
                }
                if stage < 2 {
                    world.set_block(pos, sniffer_egg(stage + 1));
                } else {
                    world.set_block(pos, crate::block::AIR);
                    let seed = roll() | 1;
                    let mut baby = crate::mobs::Mob::new(
                        crate::mobs::MobKind::Sniffer,
                        Vec3::new(pos.x as f32 + 0.5, pos.y as f32, pos.z as f32 + 0.5),
                        seed,
                    );
                    baby.make_juvenile();
                    baby.farm_kept = true;
                    hatched.push(baby);
                }
                changed.push(pos);
            }
        }
    }
    (changed, hatched)
}

// ---- Bogged ---------------------------------------------------------------

pub const BOGGED_HEALTH: f32 = 16.0;
/// Veneno da flecha do bogged (ticks do clássico).
pub const BOGGED_POISON_TICKS: u32 = 80;

// ---- Creaking -------------------------------------------------------------

/// O creaking não morre de dano enquanto o coração existe; a vida
/// é simbólica (o clássico tem 1 de vida e desvia o dano).
pub const CREAKING_HEALTH: f32 = 1.0;
pub const CREAKING_DAMAGE: f32 = 3.0;
/// Além disso do coração ele não persegue (volta para perto).
pub const CREAKING_LEASH: f32 = 32.0;
/// Coseno do ângulo de olhar que congela o creaking (~31°): olhar
/// na direção dele, com linha de vista, basta — como no clássico,
/// não precisa a mira estar exatamente nele.
pub const CREAKING_OBSERVE_COS: f32 = 0.85;

/// O jogador está olhando para o creaking? `look` é a direção da
/// câmera normalizada; a linha de vista é conferida pelo chamador
/// (raycast de bloco), aqui só o ângulo e a distância.
pub fn creaking_observed(player_eye: Vec3, look: Vec3, creaking_pos: Vec3) -> bool {
    let to = creaking_pos + Vec3::new(0.0, 1.4, 0.0) - player_eye;
    let dist = to.length();
    if !(0.1..=CREAKING_LEASH).contains(&dist) {
        return false;
    }
    look.normalized().dot(to * (1.0 / dist)) >= CREAKING_OBSERVE_COS
}

/// Corações de creaking em troncos perto do jogador (colunas da
/// superfície num anel, sem varrer o cubo inteiro): candidatos a
/// ancorar um creaking à noite.
pub fn hearts_near(world: &World, player_pos: Vec3) -> Vec<IVec3> {
    let mut out = Vec::new();
    let (cx, cz) = (player_pos.x.floor() as i32, player_pos.z.floor() as i32);
    for dz in (-24..=24).step_by(2) {
        for dx in (-24..=24).step_by(2) {
            let (x, z) = (cx + dx, cz + dz);
            let ground = world.surface_height(x, z);
            if ground < 1 {
                continue;
            }
            // O coração mora dentro do tronco: a superfície da
            // coluna é o topo da árvore, então varre também abaixo.
            for y in ground - 8..=ground + 4 {
                let pos = IVec3::new(x, y, z);
                if world.get_block(pos) == CREAKING_HEART {
                    out.push(pos);
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_e_nomes_na_faixa_1700() {
        assert_eq!(PALE_OAK_LOG.0, 1700);
        assert_eq!(LAST.0, 1713);
        for raw in 1700..=1713u16 {
            let id = BlockId(raw);
            assert!(is_new_mob_block(id));
            assert!(vanilla_name(id).is_some(), "sem nome vanilla: {raw}");
        }
        assert!(!is_new_mob_block(BlockId(1699)));
        assert_eq!(egg_stage(sniffer_egg(2)), Some(2));
        assert_eq!(ancient_crop(torchflower_crop(2)), Some((true, 2)));
        assert_eq!(ancient_crop(pitcher_crop(0)), Some((false, 0)));
    }

    #[test]
    fn olhar_congela_creaking_so_na_direcao_e_perto() {
        let eye = Vec3::new(0.5, 65.6, 0.5);
        let creaking = Vec3::new(0.5, 64.0, -10.5);
        // Olhando para -Z (na direção dele): observado.
        assert!(creaking_observed(eye, Vec3::new(0.0, 0.0, -1.0), creaking));
        // Olhando para o lado oposto ou de costas: livre.
        assert!(!creaking_observed(eye, Vec3::new(0.0, 0.0, 1.0), creaking));
        assert!(!creaking_observed(eye, Vec3::new(1.0, 0.0, 0.0), creaking));
        // Longe demais não congela mesmo olhando.
        let far = Vec3::new(0.5, 64.0, -60.5);
        assert!(!creaking_observed(eye, Vec3::new(0.0, 0.0, -1.0), far));
    }

    #[test]
    fn solo_de_escavacao_e_sementes() {
        assert!(diggable_soil(GRASS));
        assert!(diggable_soil(DIRT));
        assert!(diggable_soil(PALE_MOSS_BLOCK));
        assert!(!diggable_soil(crate::block::STONE));
        assert_eq!(dug_seed(0), crate::item::ITEM_TORCHFLOWER_SEEDS);
        assert_eq!(dug_seed(1), crate::item::ITEM_PITCHER_POD);
    }

    // ---- comportamento dos 4 mobs novos ----
    use crate::mobs::{
        mob_def, update_mobs_weather_with_look, Mob, MobKind, Spawner,
    };
    use crate::world::World;

    fn arena(floor: BlockId) -> World {
        let mut world = World::new(7);
        for x in -24..=24 {
            for z in -24..=24 {
                world.set_block_quiet(IVec3::new(x, 100, z), floor);
            }
        }
        world
    }

    fn step(
        world: &World,
        mobs: &mut Vec<Mob>,
        player: Vec3,
        sun: f32,
        look: Option<Vec3>,
    ) -> crate::mobs::MobOutcome {
        update_mobs_weather_with_look(
            mobs, world, player, true, sun, 0.05, false, None, None, look, |_| {},
        )
    }

    #[test]
    fn defs_e_drops_dos_quatro() {
        assert_eq!(mob_def(MobKind::Camel).max_health, 32.0);
        assert_eq!(mob_def(MobKind::Sniffer).max_health, 14.0);
        assert_eq!(mob_def(MobKind::Bogged).max_health, 16.0);
        assert_eq!(mob_def(MobKind::Creaking).damage, 3.0);
        let registry = crate::item::ItemRegistry::new();
        // Bogged dropa osso/flecha como esqueleto (0-2 cada).
        let mut viu_osso = false;
        let mut viu_flecha = false;
        for seed in 0..40u64 {
            let mut bogged = Mob::new(MobKind::Bogged, Vec3::ZERO, seed);
            let (stacks, _) = bogged.death_loot_all(&registry);
            for st in stacks {
                assert!(st.count <= 2);
                viu_osso |= st.item == crate::item::ITEM_BONE;
                viu_flecha |= st.item == crate::item::ITEM_ARROW;
            }
        }
        assert!(viu_osso && viu_flecha);
        // Camelo selado devolve a sela ao morrer.
        let mut camel = Mob::new(MobKind::Camel, Vec3::ZERO, 3);
        assert!(camel.saddle_pig());
        let (stacks, _) = camel.death_loot_all(&registry);
        assert!(stacks.iter().any(|st| st.item == crate::item::ITEM_SADDLE));
        // Tesoura no bogged funciona uma vez só.
        let mut bogged = Mob::new(MobKind::Bogged, Vec3::ZERO, 3);
        assert!(bogged.shear_bogged());
        assert!(!bogged.shear_bogged());
    }

    #[test]
    fn creaking_congela_sob_olhar_e_morre_sem_coracao() {
        let mut world = arena(GRASS);
        for y in 101..=107 {
            world.set_block_quiet(IVec3::new(10, y, 0), PALE_OAK_LOG);
        }
        let heart = IVec3::new(10, 104, 0);
        world.set_block_quiet(heart, CREAKING_HEART);
        let player = Vec3::new(0.5, 101.0, 0.5);
        let mut creaking = Mob::new(MobKind::Creaking, Vec3::new(0.5, 101.0, -8.5), 5);
        creaking.set_creaking_heart(heart);
        // Dano direto não mata enquanto o coração existe.
        assert!(!creaking.hurt(100.0, Vec3::new(0.0, 0.0, 1.0)));
        assert!(creaking.health > 0.0);
        let mut mobs = vec![creaking];
        // Olhando para ele (-Z): congelado.
        for _ in 0..20 {
            step(&world, &mut mobs, player, -0.5, Some(Vec3::new(0.0, 0.0, -1.0)));
        }
        assert_eq!(mobs.len(), 1);
        assert!(mobs[0].creaking_observed());
        assert!((mobs[0].pos.z + 8.5).abs() < 0.01, "pos {:?}", mobs[0].pos);
        // Olhando para o outro lado: avança para o jogador.
        for _ in 0..20 {
            step(&world, &mut mobs, player, -0.5, Some(Vec3::new(0.0, 0.0, 1.0)));
        }
        assert!(!mobs[0].creaking_observed());
        assert!(mobs[0].pos.z > -8.0, "pos {:?}", mobs[0].pos);
        // Quebrou o coração: some no próximo passo.
        world.set_block_quiet(heart, crate::block::AIR);
        let outcome = step(&world, &mut mobs, player, -0.5, None);
        assert!(mobs.is_empty());
        assert_eq!(outcome.deaths.len(), 1);
        // Amanhecer também dissolve.
        world.set_block_quiet(heart, CREAKING_HEART);
        let mut creaking = Mob::new(MobKind::Creaking, Vec3::new(0.5, 101.0, -8.5), 6);
        creaking.set_creaking_heart(heart);
        let mut mobs = vec![creaking];
        step(&world, &mut mobs, player, 0.5, None);
        assert!(mobs.is_empty());
    }

    #[test]
    fn creaking_nasce_do_coracao_a_noite() {
        let mut world = arena(GRASS);
        for y in 101..=107 {
            world.set_block_quiet(IVec3::new(10, y, 0), PALE_OAK_LOG);
        }
        world.set_block_quiet(IVec3::new(10, 104, 0), CREAKING_HEART);
        let player = Vec3::new(0.5, 101.0, 0.5);
        // De dia não nasce.
        let mut spawner = Spawner::new(11);
        for _ in 0..40 {
            assert!(spawner
                .tick_difficulty_passivos(&world, &[], player, 0.5, 0.5, 70, true)
                .map_or(true, |m| m.kind != MobKind::Creaking));
        }
        // À noite nasce ligado ao coração, um por coração.
        let mut spawner = Spawner::new(11);
        let mut mobs: Vec<Mob> = Vec::new();
        for _ in 0..60 {
            if let Some(mob) =
                spawner.tick_difficulty_passivos(&world, &mobs, player, -0.5, 0.5, 70, true)
            {
                mobs.push(mob);
            }
        }
        let creakings: Vec<_> = mobs.iter().filter(|m| m.kind == MobKind::Creaking).collect();
        assert_eq!(creakings.len(), 1, "mobs: {:?}", mobs.iter().map(|m| m.kind).collect::<Vec<_>>());
        assert_eq!(creakings[0].creaking_heart(), Some(IVec3::new(10, 104, 0)));
    }

    #[test]
    fn farejador_escava_semente_antiga_e_ovo_eclode() {
        let world = arena(GRASS);
        let player = Vec3::new(0.5, 101.0, 0.5);
        let mut sniffer = Mob::new(MobKind::Sniffer, Vec3::new(2.5, 101.0, 2.5), 9);
        sniffer.set_sniff_cooldown(0.0);
        let mut mobs = vec![sniffer];
        let mut seed = None;
        for _ in 0..200 {
            let outcome = step(&world, &mut mobs, player, 0.5, None);
            if let Some((_, item)) = outcome.dig_drops.first() {
                seed = Some(*item);
                break;
            }
        }
        assert!(matches!(
            seed,
            Some(crate::item::ITEM_TORCHFLOWER_SEEDS) | Some(crate::item::ITEM_PITCHER_POD)
        ));
        // Filhote não escava; pedra não é solo.
        let mut baby = Mob::new(MobKind::Sniffer, Vec3::new(2.5, 101.0, 2.5), 9);
        baby.make_juvenile();
        baby.set_sniff_cooldown(0.0);
        let mut mobs = vec![baby];
        for _ in 0..100 {
            assert!(step(&world, &mut mobs, player, 0.5, None).dig_drops.is_empty());
        }
        let stone = arena(crate::block::STONE);
        let mut adult = Mob::new(MobKind::Sniffer, Vec3::new(2.5, 101.0, 2.5), 9);
        adult.set_sniff_cooldown(0.0);
        let mut mobs = vec![adult];
        for _ in 0..100 {
            assert!(step(&stone, &mut mobs, player, 0.5, None).dig_drops.is_empty());
        }
        // Ovo racha em estágios e eclode filhote.
        let mut world = arena(GRASS);
        let egg = IVec3::new(1, 101, 1);
        world.set_block_quiet(egg, sniffer_egg(0));
        let mut roll = 0u64;
        let mut hatched = Vec::new();
        for _ in 0..200 {
            let (_, babies) = tick_sniffer_eggs(&mut world, IVec3::new(0, 101, 0), &mut || {
                roll += 6;
                roll
            });
            hatched.extend(babies);
            if !hatched.is_empty() {
                break;
            }
        }
        assert_eq!(hatched.len(), 1);
        assert_eq!(hatched[0].kind, MobKind::Sniffer);
        assert!(world.get_block(egg).is_air());
    }

    #[test]
    fn camelo_senta_levanta_e_dash_tem_recarga() {
        let mut world = arena(crate::block::SAND);
        // Cercado para ele não sair da arena passeando.
        for x in -3i32..=3 {
            for z in -3i32..=3 {
                if x.abs() == 3 || z.abs() == 3 {
                    for y in 101..=103 {
                        world.set_block_quiet(IVec3::new(x, y, z), crate::block::STONE);
                    }
                }
            }
        }
        let player = Vec3::new(10.5, 101.0, 10.5);
        let mut mobs = vec![Mob::new(MobKind::Camel, Vec3::new(0.5, 101.0, 0.5), 4)];
        let mut sentou = false;
        for _ in 0..2400 {
            step(&world, &mut mobs, player, 0.5, None);
            if mobs[0].camel_sitting() {
                sentou = true;
                break;
            }
        }
        assert!(sentou, "camelo não sentou");
        let hp = mobs[0].health;
        assert!(!mobs[0].hurt(1.0, Vec3::ZERO)); // hurt devolve "morreu"
        assert!(mobs[0].health < hp);
        assert!(!mobs[0].camel_sitting(), "apanhar levanta o camelo");

        // Dash montado: dispara, e a recarga bloqueia o segundo.
        let world = arena(crate::block::SAND);
        let mut camel = Mob::new(MobKind::Camel, Vec3::new(0.5, 101.0, 0.5), 4);
        assert!(camel.saddle_pig());
        camel.steer_camel(&world, 0.0, 1.0, 0.0, true, 0.05);
        assert!(camel.camel_dashing());
        let start_z = camel.pos.z;
        for _ in 0..10 {
            camel.steer_camel(&world, 0.0, 1.0, 0.0, false, 0.05);
        }
        let dash_dist = start_z - camel.pos.z;
        assert!(dash_dist > 3.0, "dash andou {dash_dist}");
        // Recarga ainda ativa: dash não redispara.
        camel.steer_camel(&world, 0.0, 1.0, 0.0, true, 0.05);
        assert!(!camel.camel_dashing());
    }

    #[test]
    fn bogged_atira_flecha_venenosa() {
        let world = arena(GRASS);
        let player = Vec3::new(0.5, 101.0, 0.5);
        let mut mobs = vec![Mob::new(MobKind::Bogged, Vec3::new(0.5, 101.0, -10.5), 8)];
        let mut effect = None;
        for _ in 0..200 {
            let outcome = step(&world, &mut mobs, player, -0.5, None);
            for proj in outcome.projectiles {
                effect = proj.arrow_effect;
            }
            if effect.is_some() {
                break;
            }
        }
        let effect = effect.expect("bogged não atirou");
        assert_eq!(effect.ticks, BOGGED_POISON_TICKS);
        assert_eq!(effect.kind, crate::alchemy::EffectKind::Poison);
    }

    #[test]
    fn curral_far5_persiste_camelo_e_farejador() {
        use crate::farm_save::{decode, encode, FarmRecord, MAGIC_NEW_MOBS};
        let rec = |id: u64, kind: MobKind| FarmRecord {
            id,
            kind,
            pos: Vec3::new(id as f32, 64.0, -2.0),
            yaw: 1.0,
            health: 4.0,
            juvenile_ticks: 0,
            cooldown_ticks: 0,
            sheared: false,
            wool_color: crate::dye_palette::DyeColor::White,
            egg_seconds_left: None,
            extra: None,
        };
        let mut sheep = rec(1, MobKind::Sheep);
        sheep.wool_color = crate::dye_palette::DyeColor::Red;
        let mut chicken = rec(2, MobKind::Chicken);
        chicken.egg_seconds_left = Some(123.0);
        let rows = vec![
            sheep,
            chicken,
            rec(3, MobKind::Camel),
            rec(4, MobKind::Sniffer),
        ];
        let data = encode(&rows).unwrap();
        assert!(data.starts_with(MAGIC_NEW_MOBS));
        let (back, _) = decode(&data).unwrap();
        assert_eq!(back.len(), 4);
        assert_eq!(back[0].wool_color, crate::dye_palette::DyeColor::Red);
        assert_eq!(back[1].egg_seconds_left, Some(123.0));
        assert_eq!(back[2].kind, MobKind::Camel);
        assert_eq!(back[3].kind, MobKind::Sniffer);
        // Sem mobs novos, o formato antigo continua o mesmo.
        let old = encode(&rows[..2]).unwrap();
        assert!(!old.starts_with(MAGIC_NEW_MOBS));
        assert_eq!(decode(&old).unwrap().0.len(), 2);
    }

    #[test]
    fn jardim_palido_existe_e_e_mais_raro_que_floresta_escura() {
        use crate::biome::{biome_at, Biome};
        let (mut pale, mut dark) = (0usize, 0usize);
        for x in (-3000..3000).step_by(53) {
            for z in (-3000..3000).step_by(59) {
                match biome_at(20261223, x, z) {
                    Biome::PaleGarden => pale += 1,
                    Biome::DarkForest => dark += 1,
                    _ => {}
                }
            }
        }
        assert!(pale > 0, "nenhum jardim pálido na varredura");
        assert!(pale < dark, "pálido {pale} deveria ser mais raro que escura {dark}");
    }

    #[test]
    fn ovo_no_templo_e_plantio_antigo() {
        let registry = crate::item::ItemRegistry::new();
        let mut ovos = 0;
        for i in 0..60 {
            let loot = crate::structures::chest_loot(
                99,
                crate::structures::StructureKind::DesertTemple,
                IVec3::new(i * 17, 64, i * 31),
                &registry,
            );
            ovos += loot.iter().filter(|s| s.item == crate::item::ITEM_SNIFFER_EGG).count();
        }
        assert!(ovos > 0 && ovos < 60, "ovos em 60 baús: {ovos}");
        // Plantar em terra arada e crescer até maduro.
        let mut world = arena(crate::block::FARMLAND);
        let pos = IVec3::new(0, 101, 0);
        assert!(crate::farming::plant_crop(&mut world, pos, crate::item::ITEM_TORCHFLOWER_SEEDS));
        assert_eq!(world.get_block(pos), torchflower_crop(0));
        let mut roll = 0u64;
        for _ in 0..50 {
            roll += 3;
            grow_ancient_crop(&mut world, pos, roll);
        }
        assert_eq!(world.get_block(pos), torchflower_crop(2));
        let pos2 = IVec3::new(2, 101, 0);
        assert!(crate::farming::plant_crop(&mut world, pos2, crate::item::ITEM_PITCHER_POD));
        assert_eq!(world.get_block(pos2), pitcher_crop(0));
    }

    #[test]
    fn vila_de_arenito_tem_um_camelo() {
        use crate::village::{activate_villages, village_plan, VillageState, VillageStyle};
        let seed = 20261223u64;
        let mut found = None;
        'scan: for rz in -30..=30 {
            for rx in -30..=30 {
                if let Some(plan) = village_plan(seed, (rx, rz)) {
                    if plan.style == VillageStyle::Arenito {
                        found = Some(plan);
                        break 'scan;
                    }
                }
            }
        }
        let plan = found.expect("nenhuma vila de arenito em 61x61 regiões");
        let mut world = World::new(seed);
        world.set_block_quiet(plan.center, crate::block::SANDSTONE);
        let mut state = VillageState::default();
        let mut mobs: Vec<Mob> = Vec::new();
        let mut chests = std::collections::HashMap::new();
        let registry = crate::item::ItemRegistry::new();
        let player = Vec3::new(plan.center.x as f32, plan.center.y as f32 + 1.0, plan.center.z as f32);
        activate_villages(seed, &world, &mut state, &mut mobs, &mut chests, player, &registry);
        activate_villages(seed, &world, &mut state, &mut mobs, &mut chests, player, &registry);
        let camels: Vec<_> = mobs.iter().filter(|m| m.kind == MobKind::Camel).collect();
        assert_eq!(camels.len(), 1);
        assert!(camels[0].farm_kept);
    }

    #[test]
    fn save_v112_com_camelo_selado_e_sem_ele_versao_antiga() {
        use crate::farm_save::FarmRecord;
        let rec = |kind: MobKind| FarmRecord {
            id: 42,
            kind,
            pos: Vec3::new(1.0, 64.0, 1.0),
            yaw: 0.0,
            health: 4.0,
            juvenile_ticks: 0,
            cooldown_ticks: 0,
            sheared: false,
            wool_color: crate::dye_palette::DyeColor::White,
            egg_seconds_left: None,
            extra: None,
        };
        let mut world = World::new(7);
        world.set_farm_records(&[rec(MobKind::Camel)]).unwrap();
        assert!(world.set_pig_saddle_ids(&[42]));
        let bytes = crate::save::world_to_bytes(&world);
        assert_eq!(crate::save::save_version_of(&bytes), Some(crate::save::SAVE_VERSION_NEW_MOBS));
        let loaded = crate::save::game_from_bytes(&bytes).unwrap();
        assert_eq!(loaded.world.farm_records()[0].kind, MobKind::Camel);
        assert_eq!(loaded.world.pig_saddle_ids(), &[42]);
        // Sem camelo/farejador, nada de v112.
        let mut world = World::new(7);
        world.set_farm_records(&[rec(MobKind::Pig)]).unwrap();
        let bytes = crate::save::world_to_bytes(&world);
        assert_ne!(crate::save::save_version_of(&bytes), Some(crate::save::SAVE_VERSION_NEW_MOBS));
        assert!(crate::save::game_from_bytes(&bytes).is_ok());
    }

    #[test]
    fn camelo_selvagem_nasce_no_deserto_e_bogged_nao_em_margem_comum() {
        use crate::biome::{biome_at, Biome};
        // Acha uma coluna de deserto para o jogador ficar nela.
        let seed = 20261223u64;
        let mut desert = None;
        'scan: for x in (-6000..6000).step_by(29) {
            for z in (-6000..6000).step_by(31) {
                if biome_at(seed, x, z) == Biome::Desert {
                    desert = Some((x, z));
                    break 'scan;
                }
            }
        }
        let (dx, dz) = desert.expect("sem deserto na varredura");
        let mut world = World::new(seed);
        for x in dx - 48..=dx + 48 {
            for z in dz - 48..=dz + 48 {
                world.set_block_quiet(IVec3::new(x, 100, z), crate::block::SAND);
            }
        }
        let player = Vec3::new(dx as f32 + 0.5, 101.0, dz as f32 + 0.5);
        let mut spawner = Spawner::new(seed);
        let mut mobs: Vec<Mob> = Vec::new();
        for _ in 0..300 {
            if let Some(mob) =
                spawner.tick_difficulty_passivos(&world, &mobs, player, 0.5, 0.5, 70, true)
            {
                mobs.push(mob);
            }
            if mobs.iter().filter(|m| m.kind == MobKind::Camel).count() >= 1 {
                break;
            }
        }
        let camels = mobs.iter().filter(|m| m.kind == MobKind::Camel).count();
        assert!((1..=4).contains(&camels), "camelos selvagens: {camels}");

        // Java 1.21: água próxima não é bioma de pântano.
        // O spawner comum precisa conservar esqueletos normais.
        let mut world = arena(GRASS);
        for x in -4..=4 {
            for z in -4..=4 {
                world.set_block_quiet(IVec3::new(x, 100, z), crate::block::WATER);
            }
        }
        let player = Vec3::new(0.5, 101.0, 8.5);
        let mut spawner = Spawner::new(4242);
        let mut mobs: Vec<Mob> = Vec::new();
        for _ in 0..600 {
            if let Some(mob) =
                spawner.tick_difficulty_passivos(&world, &mobs, player, -0.5, 0.5, 70, true)
            {
                mobs.push(mob);
            }
        }
        assert!(mobs.iter().any(|m| m.kind == MobKind::Skeleton), "controle precisa de esqueletos reais");
        assert!(!mobs.iter().any(|m| m.kind == MobKind::Bogged),
            "Bogged fora de pântano; nasceram: {:?}",
            mobs.iter().map(|m| m.kind).collect::<Vec<_>>());
        println!("MUSE_BOGGED_BIOME_QA_OK ordinary_skeleton=1 bogged_outside_swamp=0");
    }
}
