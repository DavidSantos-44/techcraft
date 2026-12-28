//! Mobs vanilla restantes (Java 1.21.1): allay, axolote e cabra.
//! A lula brilhante já existia completa (mob, tinta brilhante,
//! placa/moldura brilhantes); aqui entram os três que faltavam.
//! Código e desenho próprios, sem assets.
//!
//! IDs: itens a partir de 2000 em `item.rs` (chifre de cabra e
//! balde de axolote; nenhum bloco novo é necessário); tiles
//! 1090..=1098 no fim do atlas em `texture.rs` (depois da
//! arqueologia, 1044..=1089), sem deslocar índice existente.
//!
//! Comportamentos (modelo clássico, contidos ao motor daqui):
//! - Allay: voa; com um item dado pelo jogador, busca itens iguais
//!   no chão num raio grande, coleta e entrega perto do jogador;
//!   dança perto de toca-discos tocando e, dançando, um fragmento
//!   de ametista o duplica (recarga longa). Nasce preso na jaula
//!   do posto de saqueadores, como no clássico.
//! - Axolote: nada em água subterrânea com musgo (lush caves),
//!   caça aquáticos, finge de morto ao apanhar (regenera parado),
//!   cabe num balde de água e, ao matar uma presa, concede
//!   regeneração ao jogador próximo. Reproduz com balde de peixe
//!   tropical (o balde vazio volta).
//! - Cabra: montanha, pula alto, dá cabeçada (prepara e investe);
//!   bater a investida em bloco sólido pode arrancar um chifre;
//!   ordenha com balde e reproduz com trigo. A variante que
//!   berra (rara) investe com mais frequência e empurra mais.

use crate::mobs::MobKind;

// ---- Allay ----------------------------------------------------------------

pub const ALLAY_HEALTH: f32 = 20.0;
/// Raio em que procura itens iguais no chão (clássico: 32).
pub const ALLAY_SEARCH_RANGE: f32 = 32.0;
/// Distância do toca-discos em que dança (contido; o clássico
/// ouve bloco musical a 16).
pub const ALLAY_DANCE_RANGE: f32 = 16.0;
/// Recarga da duplicação com ametista (clássico: 5 min).
pub const ALLAY_DUPLICATE_COOLDOWN_SECS: f32 = 300.0;
pub const ALLAY_FLY_SPEED: f32 = 4.6;
pub const ALLAY_COLLECT_SPEED: f32 = 6.0;

// ---- Axolote --------------------------------------------------------------

pub const AXOLOTL_HEALTH: f32 = 14.0;
pub const AXOLOTL_DAMAGE: f32 = 2.0;
/// Tempo fingindo de morto (clássico: 10 s).
pub const AXOLOTL_PLAY_DEAD_SECS: f32 = 10.0;
/// Regeneração concedida ao jogador ao matar uma presa
/// (clássico: Regeneração I por 5 s; também limpa fadiga de
/// mineração, aplicado pela casca).
pub const AXOLOTL_HELP_REGEN_SECS: f32 = 5.0;
/// Fora d'água sufoca depois disso (clássico: 5 min).
pub const AXOLOTL_AIR_SECS: f32 = 300.0;
/// Variantes de cor: rosa, marrom, dourado, ciano e azul (raro).
pub const AXOLOTL_VARIANTS: u8 = 5;
pub const AXOLOTL_VARIANT_NAMES: [&str; 5] = ["rosa", "marrom", "dourado", "ciano", "azul"];
/// Tint multiplicativo do modelo por variante (tile base rosa).
pub const AXOLOTL_VARIANT_TINTS: [[f32; 3]; 5] = [
    [1.0, 1.0, 1.0],
    [0.72, 0.52, 0.38],
    [1.05, 0.82, 0.30],
    [0.45, 0.85, 0.90],
    [0.35, 0.45, 1.05],
];

/// Variante sorteada no nascimento: as quatro comuns dividem
/// quase tudo; o azul é o raro do clássico (1 em 1200).
pub fn axolotl_variant_from_roll(roll: u64) -> u8 {
    if roll % 1200 == 0 {
        4
    } else {
        (roll % 4) as u8
    }
}

/// Presa aquática do axolote (clássico: lulas, afogado,
/// guardiões; peixes aqui são entidades próprias do cod.rs e
/// ficam fora — limitação assumida).
pub fn axolotl_prey(kind: MobKind) -> bool {
    matches!(
        kind,
        MobKind::Squid
            | MobKind::GlowSquid
            | MobKind::Drowned
            | MobKind::Guardian
            | MobKind::ElderGuardian
    )
}

// ---- Cabra ----------------------------------------------------------------

pub const GOAT_HEALTH: f32 = 10.0;
pub const GOAT_RAM_DAMAGE: f32 = 2.0;
/// Alcance em que decide investir no jogador.
pub const GOAT_RAM_RANGE: f32 = 16.0;
pub const GOAT_RAM_SPEED: f32 = 11.0;
/// Tempo abaixando a cabeça antes de investir.
pub const GOAT_RAM_PREPARE_SECS: f32 = 0.8;
/// Recarga entre investidas (a que berra investe bem mais).
pub const GOAT_RAM_COOLDOWN_SECS: (f32, f32) = (14.0, 30.0);
pub const GOAT_SCREAMING_COOLDOWN_SECS: (f32, f32) = (4.0, 10.0);
/// Chance de nascer berrando (clássico: 2%).
pub fn goat_screaming_from_roll(roll: u64) -> bool {
    roll % 50 == 0
}
/// Chifres ao nascer: quase sempre dois, às vezes um.
pub fn goat_horns_from_roll(roll: u64) -> u8 {
    if roll % 10 == 0 {
        1
    } else {
        2
    }
}
/// Bater a investida em bloco sólido arranca um chifre com esta
/// chance (o clássico garante quando bate em pedra/madeira etc.;
/// aqui metade das batidas, para não zerar os dois de uma vez).
pub fn horn_drops_from_roll(roll: u64) -> bool {
    roll % 2 == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drops::DroppedItem;
    use crate::item::{ItemRegistry, ItemStack, ITEM_AMETHYST_SHARD, ITEM_DIRT, ITEM_STONE};
    use crate::math::{IVec3, Vec3};
    use crate::mobs::{mob_def, update_mobs_full, Mob, MobOutcome, Spawner};
    use crate::world::World;

    fn arena(floor: crate::block::BlockId) -> World {
        let mut world = World::new(7);
        for x in -40..=40 {
            for z in -40..=40 {
                world.set_block_quiet(IVec3::new(x, 100, z), floor);
            }
        }
        world
    }

    #[allow(clippy::too_many_arguments)]
    fn step(
        world: &World,
        mobs: &mut Vec<Mob>,
        player: Vec3,
        sun: f32,
        jukebox: Option<Vec3>,
        ground: &mut Vec<DroppedItem>,
    ) -> MobOutcome {
        update_mobs_full(
            mobs, world, player, true, sun, 0.05, false, None, None, None, jukebox, ground,
            crate::golfinho::PlayerWater::Dry, false, |_| {},
        )
    }

    #[test]
    fn regras_puras_dos_tres() {
        assert_eq!(axolotl_variant_from_roll(0), 4); // azul raro
        assert!(axolotl_variant_from_roll(7) < 4);
        assert!(axolotl_prey(MobKind::GlowSquid));
        assert!(axolotl_prey(MobKind::Drowned));
        assert!(!axolotl_prey(MobKind::Pig));
        assert!(!axolotl_prey(MobKind::Axolotl));
        assert!(goat_screaming_from_roll(100));
        assert!(!goat_screaming_from_roll(101));
        assert_eq!(goat_horns_from_roll(20), 1);
        assert_eq!(goat_horns_from_roll(21), 2);
        assert_eq!(mob_def(MobKind::Allay).max_health, 20.0);
        assert_eq!(mob_def(MobKind::Axolotl).max_health, 14.0);
        assert_eq!(mob_def(MobKind::Goat).max_health, 10.0);
    }

    #[test]
    fn allay_voa_coleta_item_igual_e_entrega_ao_jogador() {
        let world = arena(crate::block::GRASS);
        let registry = ItemRegistry::new();
        let player = Vec3::new(0.5, 101.0, 0.5);
        let mut allay = Mob::new(MobKind::Allay, Vec3::new(0.5, 103.0, 0.5), 5);
        // Sem item dado não coleta nada.
        let mut ground = vec![DroppedItem::new(
            ItemStack::new(&registry, ITEM_DIRT, 3),
            Vec3::new(6.5, 101.3, 0.5),
            Vec3::ZERO,
        )];
        ground[0].pickup_delay = 0.0;
        let mut mobs = vec![allay];
        for _ in 0..40 {
            step(&world, &mut mobs, player, 0.5, None, &mut ground);
        }
        assert_eq!(ground.len(), 1, "sem item dado não coleta");
        // Dá terra ao allay: ele busca a terra no chão (ignora a
        // pedra ao lado) e entrega perto do jogador.
        allay = mobs.remove(0);
        assert!(allay.give_allay_item(ItemStack::new(&registry, ITEM_DIRT, 1), 64));
        assert!(!allay.give_allay_item(ItemStack::new(&registry, ITEM_STONE, 1), 64));
        let mut stone = DroppedItem::new(
            ItemStack::new(&registry, ITEM_STONE, 2),
            Vec3::new(4.5, 101.3, 0.5),
            Vec3::ZERO,
        );
        stone.pickup_delay = 0.0;
        ground.push(stone);
        let mut mobs = vec![allay];
        let mut delivered = false;
        for _ in 0..600 {
            step(&world, &mut mobs, player, 0.5, None, &mut ground);
            if ground.iter().any(|d| {
                d.stack.item == ITEM_DIRT && (d.pos - player).length() < 3.0 && d.pos.x < 3.0
            }) {
                delivered = true;
                break;
            }
        }
        assert!(delivered, "allay não entregou; chão: {:?}", ground.iter().map(|d| (d.stack.item, d.stack.count, d.pos)).collect::<Vec<_>>());
        // A pedra ficou onde estava; a terra entregue é a coletada.
        assert!(ground.iter().any(|d| d.stack.item == ITEM_STONE && d.stack.count == 2));
        assert!(mobs[0].allay_carry().is_none());
        assert_eq!(mobs[0].allay_given().map(|s| s.item), Some(ITEM_DIRT));
        // Mão vazia devolve o item dado.
        let back = mobs[0].take_allay_item().expect("item dado de volta");
        assert_eq!(back.item, ITEM_DIRT);
        assert!(mobs[0].allay_given().is_none());
    }

    #[test]
    fn compact_carrier_allay_real_exchange_colect_and_exact_old_return(){
        use crate::item::{Inventory,ItemName};
        let world=arena(crate::block::GRASS);let reg=ItemRegistry::new();
        let plain=ItemStack::new(&reg,ITEM_DIRT,3);
        let named=ItemStack{name:ItemName::new("Terra nomeada"),..plain};
        let mut allay=Mob::new(MobKind::Allay,Vec3::new(0.5,103.,0.5),510);
        assert!(!allay.give_allay_item(named,64));assert!(allay.allay_given().is_none());
        assert!(allay.give_allay_item(plain,64));let original=allay.allay_given().unwrap();
        let mut inventory=Inventory::new();inventory.slots[0]=Some(named);let before=inventory.slots;
        assert!(allay.exchange_allay_item(&mut inventory,false).is_none());assert_eq!(inventory.slots,before);assert_eq!(allay.allay_given(),Some(original));
        let mut ground=vec![DroppedItem::new(named,Vec3::new(0.5,103.3,0.5),Vec3::ZERO),
            DroppedItem::new(plain,Vec3::new(1.0,103.3,0.5),Vec3::ZERO)];
        for d in &mut ground{d.pickup_delay=0.;}
        let mut mobs=vec![allay];let far=Vec3::new(20.,101.,0.5);
        step(&world,&mut mobs,far,0.5,None,&mut ground);
        assert_eq!(mobs[0].allay_carry(),Some(plain));assert_eq!(ground.len(),1);assert_eq!(ground[0].stack,named);
        // Changing the presented item before delivery cannot merge a
        // different ItemId into the old carried pile.
        let stones=ItemStack::new(&reg,ITEM_STONE,2);inventory.slots[0]=Some(stones);
        assert_eq!(mobs[0].exchange_allay_item(&mut inventory,false),Some(Some(original)));
        assert_eq!(inventory.slots[0],Some(ItemStack{count:1,..stones}));
        let pos=mobs[0].pos+Vec3::new(0.,0.3,0.);
        let mut d=DroppedItem::new(stones,pos,Vec3::ZERO);d.pickup_delay=0.;ground.push(d);
        let near=mobs[0].pos-Vec3::new(0.,0.9,0.);
        step(&world,&mut mobs,near,0.5,None,&mut ground);
        assert!(mobs[0].allay_carry().is_none());assert!(ground.iter().any(|d|d.stack==plain));
        assert!(ground.iter().any(|d|d.stack==stones));assert!(ground.iter().any(|d|d.stack==named));
        // Removing the handed item cannot strand a previous carried one.
        mobs[0].restore_allay_carry(Some(plain));
        assert_eq!(mobs[0].take_allay_item(),Some(ItemStack{count:1,..stones}));
        let near=mobs[0].pos-Vec3::new(0.,0.9,0.);
        let prior=ground.iter().filter(|d|d.stack==plain).count();
        step(&world,&mut mobs,near,0.5,None,&mut ground);
        assert!(mobs[0].allay_carry().is_none());assert_eq!(ground.iter().filter(|d|d.stack==plain).count(),prior+1);
        let prior=inventory.slots;
        assert_eq!(mobs[0].exchange_allay_item(&mut inventory,true),Some(None));assert_eq!(inventory.slots,prior);
        println!("COMPACT_CARRIER_ALLAY_OK reject_given=1 reject_exchange=1 ground_named_exact=1 ordinary_collect=1 old_return=1 mixed_item_refused=1 empty_hand_delivery=1 creative_preserved=1");
    }

    #[test]
    fn allay_danca_com_jukebox_e_duplica_com_ametista() {
        let world = arena(crate::block::GRASS);
        let player = Vec3::new(0.5, 101.0, 0.5);
        let mut mobs = vec![Mob::new(MobKind::Allay, Vec3::new(2.5, 103.0, 0.5), 6)];
        let mut ground = Vec::new();
        // Sem música: não dança, ametista não duplica.
        step(&world, &mut mobs, player, 0.5, None, &mut ground);
        assert!(!mobs[0].allay_dancing());
        assert!(!mobs[0].try_duplicate_allay());
        // Toca-discos tocando perto: dança e duplica uma vez.
        let jukebox = Some(Vec3::new(4.5, 101.5, 0.5));
        step(&world, &mut mobs, player, 0.5, jukebox, &mut ground);
        assert!(mobs[0].allay_dancing());
        assert!(mobs[0].try_duplicate_allay());
        // Recarga longa bloqueia a segunda duplicação.
        assert!(!mobs[0].try_duplicate_allay());
        // Longe do toca-discos não dança.
        let mut far = vec![Mob::new(MobKind::Allay, Vec3::new(35.5, 103.0, 0.5), 7)];
        step(&world, &mut far, player, 0.5, jukebox, &mut ground);
        assert!(!far[0].allay_dancing());
        let _ = ITEM_AMETHYST_SHARD;
    }

    #[test]
    fn allay_morto_devolve_item_dado_e_coletado() {
        let registry = ItemRegistry::new();
        let mut allay = Mob::new(MobKind::Allay, Vec3::ZERO, 8);
        assert!(allay.give_allay_item(ItemStack::new(&registry, ITEM_DIRT, 1), 64));
        allay.restore_allay_carry(Some(ItemStack::new(&registry, ITEM_DIRT, 5)));
        let (stacks, xp) = allay.death_loot_all(&registry);
        assert!(stacks.iter().any(|s| s.item == ITEM_DIRT && s.count == 1));
        assert!(stacks.iter().any(|s| s.item == ITEM_DIRT && s.count == 5));
        assert!((1..=3).contains(&xp));
    }

    fn pool() -> World {
        // Piscina subterrânea com musgo: lush cave contida.
        let mut world = World::new(7);
        for x in -16..=16 {
            for z in -16..=16 {
                world.set_block_quiet(IVec3::new(x, 60, z), crate::cavernas::MOSS_BLOCK);
                for y in 61..=64 {
                    world.set_block_quiet(IVec3::new(x, y, z), crate::block::WATER);
                }
            }
        }
        world
    }

    #[test]
    fn axolote_nada_caca_aquatico_e_concede_regeneracao() {
        let world = pool();
        let player = Vec3::new(0.5, 62.0, 6.5);
        let mut squid = Mob::new(MobKind::GlowSquid, Vec3::new(0.5, 62.0, 0.5), 11);
        squid.health = 2.0; // um golpe do axolote mata
        let mut mobs = vec![
            Mob::new(MobKind::Axolotl, Vec3::new(0.5, 62.0, 3.5), 12),
            squid,
        ];
        let mut ground = Vec::new();
        let mut hits = 0;
        let mut regen = 0.0f32;
        for _ in 0..400 {
            let outcome = step(&world, &mut mobs, player, -0.5, None, &mut ground);
            hits += outcome.mob_hits.iter().filter(|(_, d, _, _)| *d == AXOLOTL_DAMAGE).count();
            regen = regen.max(outcome.player_regen_secs);
            if hits > 0 {
                break;
            }
        }
        assert!(hits > 0, "axolote não atacou a lula brilhante");
        assert_eq!(regen, AXOLOTL_HELP_REGEN_SECS);
        // Continua na água (não afunda para fora da piscina).
        assert!(mobs[0].pos.y > 60.0 && mobs[0].pos.y < 65.5, "pos {:?}", mobs[0].pos);
    }

    #[test]
    fn axolote_finge_de_morto_e_regenera() {
        let world = pool();
        let player = Vec3::new(0.5, 62.0, 6.5);
        // Acha uma seed em que apanhar dispara o fingimento.
        let mut found = None;
        for seed in 1..60u64 {
            let mut ax = Mob::new(MobKind::Axolotl, Vec3::new(0.5, 62.0, 0.5), seed);
            ax.health = 6.0;
            if !ax.hurt(2.0, Vec3::new(0.0, 0.0, 1.0)) && ax.axolotl_playing_dead() {
                found = Some(ax);
                break;
            }
        }
        let ax = found.expect("nenhuma seed fingiu de morto");
        let hp = ax.health;
        let mut mobs = vec![ax];
        let mut ground = Vec::new();
        // Parado fingindo: regenera e não caça.
        for _ in 0..200 {
            let outcome = step(&world, &mut mobs, player, -0.5, None, &mut ground);
            assert!(outcome.mob_hits.is_empty());
            if !mobs[0].axolotl_playing_dead() {
                break;
            }
        }
        assert!(mobs[0].health > hp, "não regenerou: {} -> {}", hp, mobs[0].health);
    }

    #[test]
    fn axolote_fora_da_agua_sufoca_e_drop_eh_nenhum() {
        let world = arena(crate::block::GRASS);
        let player = Vec3::new(0.5, 101.0, 6.5);
        let mut ax = Mob::new(MobKind::Axolotl, Vec3::new(0.5, 101.0, 0.5), 13);
        ax.set_axolotl_air(0.5);
        let mut mobs = vec![ax];
        let mut ground = Vec::new();
        let mut died = false;
        for _ in 0..400 {
            let outcome = step(&world, &mut mobs, player, 0.5, None, &mut ground);
            if outcome.deaths.iter().any(|d| d.kind == MobKind::Axolotl) {
                died = true;
                break;
            }
        }
        assert!(died, "axolote fora d'água não sufocou");
        let registry = ItemRegistry::new();
        let mut ax = Mob::new(MobKind::Axolotl, Vec3::ZERO, 13);
        let (stacks, xp) = ax.death_loot_all(&registry);
        assert!(stacks.is_empty());
        assert!((1..=3).contains(&xp));
    }

    #[test]
    fn cabra_investe_no_jogador_e_bate_chifre_na_pedra() {
        // Arena com parede de pedra atrás do jogador: a investida
        // que erra bate na parede e pode arrancar o chifre.
        let mut world = arena(crate::block::GRASS);
        for y in 101..=104 {
            for x in -4..=4 {
                world.set_block_quiet(IVec3::new(x, y, -6), crate::block::STONE);
            }
        }
        let mut player = Vec3::new(0.5, 101.0, -4.5);
        let mut goat = Mob::new(MobKind::Goat, Vec3::new(0.5, 101.0, 4.5), 21);
        goat.set_goat_ram_cooldown(0.0);
        let horns_before = goat.goat_horns();
        let mut mobs = vec![goat];
        let mut ground = Vec::new();
        let mut struck = false;
        let mut horn_drops = 0usize;
        for _ in 0..1200 {
            let outcome = step(&world, &mut mobs, player, 0.5, None, &mut ground);
            struck |= outcome.player_damage >= GOAT_RAM_DAMAGE;
            horn_drops += outcome.horn_drops.len();
            if struck && horn_drops > 0 {
                break;
            }
            // Depois do primeiro golpe, o jogador desvia durante
            // a carga: a cabra passa direto e bate na parede.
            if struck && mobs[0].goat_ramming() {
                player.x = 8.5;
            } else if !mobs[0].goat_ramming() {
                player.x = 0.5;
                // Recoloca a cabra longe e zera a recarga p/ a
                // próxima investida (senão ela fica colada).
                if !mobs[0].goat_preparing() {
                    mobs[0].pos = Vec3::new(0.5, 101.0, 4.5);
                    mobs[0].set_goat_ram_cooldown(0.0);
                }
            }
        }
        assert!(struck, "cabra não investiu no jogador");
        assert!(horn_drops > 0, "chifre não caiu batendo na pedra");
        assert!(mobs[0].goat_horns() < horns_before);
    }

    #[test]
    fn cabra_sem_chifre_nao_dropa_mais_e_morte_sem_drop() {
        let registry = ItemRegistry::new();
        let mut goat = Mob::new(MobKind::Goat, Vec3::ZERO, 22);
        let (stacks, xp) = goat.death_loot_all(&registry);
        assert!(stacks.is_empty(), "cabra não dropa carne no clássico");
        assert!((1..=3).contains(&xp));
    }

    #[test]
    fn spawn_cabra_na_montanha_e_axolote_na_agua_com_musgo() {
        use crate::biome::{biome_at, Biome};
        // Cabra: coluna de montanha com chão de pedra/grama.
        let seed = 20261223u64;
        let mut mountain = None;
        'scan: for x in (-6000..6000).step_by(29) {
            for z in (-6000..6000).step_by(31) {
                if biome_at(seed, x, z) == Biome::Mountains {
                    mountain = Some((x, z));
                    break 'scan;
                }
            }
        }
        let (mx, mz) = mountain.expect("sem montanha na varredura");
        let mut world = World::new(seed);
        for x in mx - 48..=mx + 48 {
            for z in mz - 48..=mz + 48 {
                world.set_block_quiet(IVec3::new(x, 140, z), crate::block::STONE);
            }
        }
        let player = Vec3::new(mx as f32 + 0.5, 141.0, mz as f32 + 0.5);
        let mut spawner = Spawner::new(seed);
        let mut mobs: Vec<Mob> = Vec::new();
        for _ in 0..400 {
            if let Some(mob) =
                spawner.tick_difficulty_passivos(&world, &mobs, player, 0.5, 0.5, 70, true)
            {
                mobs.push(mob);
            }
            if mobs.iter().any(|m| m.kind == MobKind::Goat) {
                break;
            }
        }
        assert!(
            mobs.iter().any(|m| m.kind == MobKind::Goat),
            "nenhuma cabra; nasceram: {:?}",
            mobs.iter().map(|m| m.kind).collect::<Vec<_>>()
        );

        // Axolote: piscina com musgo ao redor do jogador.
        let world = pool();
        let player = Vec3::new(0.5, 62.0, 0.5);
        let mut spawner = Spawner::new(4242);
        let mut mobs: Vec<Mob> = Vec::new();
        for _ in 0..600 {
            if let Some(mob) =
                spawner.tick_difficulty_passivos(&world, &mobs, player, -0.5, 0.5, 70, true)
            {
                mobs.push(mob);
            }
            if mobs.iter().any(|m| m.kind == MobKind::Axolotl) {
                break;
            }
        }
        assert!(
            mobs.iter().any(|m| m.kind == MobKind::Axolotl),
            "nenhum axolote; nasceram: {:?}",
            mobs.iter().map(|m| m.kind).collect::<Vec<_>>()
        );
    }

    #[test]
    fn curral_far5_persiste_os_tres_com_estado() {
        use crate::farm_save::{decode, encode, FarmExtra, FarmRecord, MAGIC_NEW_MOBS};
        let registry = ItemRegistry::new();
        let rec = |id: u64, kind: MobKind, extra: Option<FarmExtra>| FarmRecord {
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
            extra,
        };
        let rows = vec![
            rec(1, MobKind::Goat, Some(FarmExtra::Goat { horns: 1, screaming: true })),
            rec(2, MobKind::Axolotl, Some(FarmExtra::Axolotl { variant: 4 })),
            rec(
                3,
                MobKind::Allay,
                Some(FarmExtra::Allay {
                    given: Some(ItemStack::new(&registry, ITEM_DIRT, 1)),
                    carry: Some(ItemStack::new(&registry, ITEM_DIRT, 5)),
                }),
            ),
        ];
        let data = encode(&rows).unwrap();
        assert!(data.starts_with(MAGIC_NEW_MOBS));
        let (back, _) = decode(&data).unwrap();
        assert_eq!(back.len(), 3);
        assert_eq!(back[0].extra, rows[0].extra);
        assert_eq!(back[1].extra, rows[1].extra);
        assert_eq!(back[2].extra, rows[2].extra);
    }
}

/// Source Java 1.21.1 snaps_goat_horn contains fourteen block names:
/// stone, packed ice, four non-deepslate ores and eight unstripped logs.
/// The engine currently represents six of those log species. Treat oak
/// axis states as the same original block; do not substitute pale oak,
/// stripped wood, cobble, deepslate, or an unrepresented log.
#[cfg(feature="qa-goat-ordinary-horn")]
pub(crate) fn ordinary_source_horn_block(id:crate::block::BlockId)->bool{
    use crate::block::*;
    matches!(id,STONE|LOG|OAK_LOG_X|OAK_LOG_Z|SPRUCE_LOG|JUNGLE_LOG|ACACIA_LOG|DARK_OAK_LOG
        |COAL_ORE|COPPER_ORE|IRON_ORE|EMERALD_ORE)
        ||id==crate::betula::LOG||id==crate::estruturas_restantes::PACKED_ICE
}
/// Source ram contact queries the block one normalized horizontal
/// direction ahead of the body and the block above it. Use the actual
/// engine motion vector as the adapter input, without a general
/// horizontal AABB collision substituting for the tag predicate.
/// The absent chunk is never loaded here.
#[cfg(feature="qa-goat-ordinary-horn")]
pub(crate) fn ordinary_source_horn_contact(world:&crate::world::World,pos:crate::math::Vec3,velocity:crate::math::Vec3)->Option<crate::math::IVec3>{
    use crate::math::IVec3;
    if !crate::vehicle::finite(pos)||!crate::vehicle::finite(velocity){return None;}
    let(dx,dz)=(f64::from(velocity.x),f64::from(velocity.z));
    let length=(dx*dx+dz*dz).sqrt();
    if !length.is_finite()||length<1.0e-4{return None;}
    let x=(f64::from(pos.x)+dx/length).floor();let y=f64::from(pos.y).floor();let z=(f64::from(pos.z)+dz/length).floor();
    if x.abs()>30_000_000.||z.abs()>30_000_000.||y<0.||y>=f64::from(crate::chunk::WORLD_HEIGHT){return None;}
    let at=IVec3::new(x as i32,y as i32,z as i32);
    [at,at+IVec3::new(0,1,0)].into_iter().find(|&p|world.is_resident(p)&&ordinary_source_horn_block(world.get_block(p)))
}
#[cfg(all(test,feature="qa-goat-ordinary-horn"))]
#[test]
fn ordinary_goat_source_horn_exact_tags_and_vector(){
    use crate::{block::*,math::{IVec3,Vec3},world::World};
    for id in [STONE,LOG,OAK_LOG_X,OAK_LOG_Z,SPRUCE_LOG,JUNGLE_LOG,ACACIA_LOG,DARK_OAK_LOG,COAL_ORE,COPPER_ORE,IRON_ORE,EMERALD_ORE,crate::betula::LOG,crate::estruturas_restantes::PACKED_ICE]{assert!(ordinary_source_horn_block(id));}
    for id in [DIRT,GLASS,COBBLESTONE,DEEPSLATE_IRON_ORE,SMOOTH_STONE,STRIPPED_OAK_Y,crate::mobs_novos::PALE_OAK_LOG]{assert!(!ordinary_source_horn_block(id));}
    let mut w=World::new(9);let p=Vec3::new(-0.5,101.,0.5);let v=Vec3::new(-20.,5.,0.);
    let first=IVec3::new(-2,101,0);let above=first+IVec3::new(0,1,0);
    w.set_block_quiet(first,DIRT);w.set_block_quiet(above,STONE);
    assert_eq!(ordinary_source_horn_contact(&w,p,v),Some(above));
    w.set_block_quiet(first,IRON_ORE);assert_eq!(ordinary_source_horn_contact(&w,p,v),Some(first));
    w.set_block_quiet(first,GLASS);w.set_block_quiet(above,COBBLESTONE);
    assert_eq!(ordinary_source_horn_contact(&w,p,v),None);
    assert_eq!(ordinary_source_horn_contact(&w,p,Vec3::new(0.,10.,0.)),None);
    let n=w.chunk_count();assert_eq!(ordinary_source_horn_contact(&w,Vec3::new(4000.,101.,4000.),v),None);assert_eq!(w.chunk_count(),n);
    println!("GOAT_SOURCE_HORN_GEOMETRY_OK mapped14_states=1 wrong_materials_refused=1 normalized_horizontal=1 candidate_and_above=1 negative_coord=1 no_load=1");
}

/// Stage one actual ground-item record before the retained goat loses
/// a horn. Engine archive capacity is a safety guard, not a Java rule.
#[cfg(feature="qa-goat-ordinary-horn")]
pub(crate) fn stage_ordinary_source_horn_drop(world:&crate::world::World,pos:crate::math::Vec3,
    drops:&mut Vec<crate::drops::DroppedItem>,registry:&crate::item::ItemRegistry)->bool{
    use crate::{drops::{DroppedItem,DROP_ARCHIVE_LIMIT,validate_archive},item::{ItemStack,ITEM_GOAT_HORN},math::Vec3};
    if drops.len()>=DROP_ARCHIVE_LIMIT||!crate::vehicle::finite(pos)||!world.is_resident(pos.block_pos()){return false;}
    if validate_archive(drops,registry).is_err(){return false;}
    let item=DroppedItem::new(ItemStack::new(registry,ITEM_GOAT_HORN,1),pos,Vec3::new(0.,1.6,0.));
    if validate_archive(std::slice::from_ref(&item),registry).is_err(){return false;}
    drops.push(item);true
}

/// Source Java 1.21.1 snaps_goat_horn contains fourteen block names:
/// stone, packed ice, four non-deepslate ores and eight unstripped logs.
/// The engine currently represents six of those log species. Treat oak
/// axis states as the same original block; do not substitute pale oak,
/// stripped wood, cobble, deepslate, or an unrepresented log.
#[cfg(feature="qa-goat-source-horn")]
pub(crate) fn source_horn_block(id:crate::block::BlockId)->bool{
    use crate::block::*;
    matches!(id,STONE|LOG|OAK_LOG_X|OAK_LOG_Z|SPRUCE_LOG|JUNGLE_LOG|ACACIA_LOG|DARK_OAK_LOG
        |COAL_ORE|COPPER_ORE|IRON_ORE|EMERALD_ORE)
        ||id==crate::betula::LOG||id==crate::estruturas_restantes::PACKED_ICE
}
/// Source ram contact queries the block one normalized horizontal
/// direction ahead of the body and the block above it. Use the actual
/// engine motion vector as the adapter input, without a general
/// horizontal AABB collision substituting for the tag predicate.
/// The absent chunk is never loaded here.
#[cfg(feature="qa-goat-source-horn")]
pub(crate) fn source_horn_contact(world:&crate::world::World,pos:crate::math::Vec3,velocity:crate::math::Vec3)->Option<crate::math::IVec3>{
    use crate::math::IVec3;
    if !crate::vehicle::finite(pos)||!crate::vehicle::finite(velocity){return None;}
    let(dx,dz)=(f64::from(velocity.x),f64::from(velocity.z));
    let length=(dx*dx+dz*dz).sqrt();
    if !length.is_finite()||length<1.0e-4{return None;}
    let x=(f64::from(pos.x)+dx/length).floor();let y=f64::from(pos.y).floor();let z=(f64::from(pos.z)+dz/length).floor();
    if x.abs()>30_000_000.||z.abs()>30_000_000.||y<0.||y>=f64::from(crate::chunk::WORLD_HEIGHT){return None;}
    let at=IVec3::new(x as i32,y as i32,z as i32);
    [at,at+IVec3::new(0,1,0)].into_iter().find(|&p|world.is_resident(p)&&source_horn_block(world.get_block(p)))
}
#[cfg(all(test,feature="qa-goat-source-horn"))]
#[test]
fn goat_source_horn_exact_tags_and_vector(){
    use crate::{block::*,math::{IVec3,Vec3},world::World};
    for id in [STONE,LOG,OAK_LOG_X,OAK_LOG_Z,SPRUCE_LOG,JUNGLE_LOG,ACACIA_LOG,DARK_OAK_LOG,COAL_ORE,COPPER_ORE,IRON_ORE,EMERALD_ORE,crate::betula::LOG,crate::estruturas_restantes::PACKED_ICE]{assert!(source_horn_block(id));}
    for id in [DIRT,GLASS,COBBLESTONE,DEEPSLATE_IRON_ORE,SMOOTH_STONE,STRIPPED_OAK_Y,crate::mobs_novos::PALE_OAK_LOG]{assert!(!source_horn_block(id));}
    let mut w=World::new(9);let p=Vec3::new(-0.5,101.,0.5);let v=Vec3::new(-20.,5.,0.);
    let first=IVec3::new(-2,101,0);let above=first+IVec3::new(0,1,0);
    w.set_block_quiet(first,DIRT);w.set_block_quiet(above,STONE);
    assert_eq!(source_horn_contact(&w,p,v),Some(above));
    w.set_block_quiet(first,IRON_ORE);assert_eq!(source_horn_contact(&w,p,v),Some(first));
    w.set_block_quiet(first,GLASS);w.set_block_quiet(above,COBBLESTONE);
    assert_eq!(source_horn_contact(&w,p,v),None);
    assert_eq!(source_horn_contact(&w,p,Vec3::new(0.,10.,0.)),None);
    let n=w.chunk_count();assert_eq!(source_horn_contact(&w,Vec3::new(4000.,101.,4000.),v),None);assert_eq!(w.chunk_count(),n);
    println!("GOAT_SOURCE_HORN_GEOMETRY_OK mapped14_states=1 wrong_materials_refused=1 normalized_horizontal=1 candidate_and_above=1 negative_coord=1 no_load=1");
}

/// Stage one actual ground-item record before the selected goat loses
/// a horn. Engine archive capacity is a safety guard, not a Java rule.
#[cfg(feature="qa-goat-horn-atomic")]
pub(crate) fn stage_source_horn_drop(world:&crate::world::World,pos:crate::math::Vec3,
    drops:&mut Vec<crate::drops::DroppedItem>)->bool{
    use crate::{drops::{DroppedItem,DROP_ARCHIVE_LIMIT,validate_archive},item::{ItemRegistry,ItemStack,ITEM_GOAT_HORN},math::Vec3};
    if drops.len()>=DROP_ARCHIVE_LIMIT||!crate::vehicle::finite(pos)||!world.is_resident(pos.block_pos()){return false;}
    let registry=ItemRegistry::new();
    if validate_archive(drops,&registry).is_err(){return false;}
    let item=DroppedItem::new(ItemStack::new(&registry,ITEM_GOAT_HORN,1),pos,Vec3::new(0.,1.6,0.));
    if validate_archive(std::slice::from_ref(&item),&registry).is_err(){return false;}
    drops.push(item);true
}

// Source-backed numerical ram policy; the current generic movement and
// legacy goat state stay untouched until the corresponding App gate.
// Evidence: 51986385570 and 51986976497 (numeric source facts only).
#[cfg(feature="qa-goat-ram-timing")]
pub(crate) mod ram_policy{
    pub const MIN_RUNUP:i32=4;
    pub const MAX_RUNUP:i32=7;
    pub const PREPARE_TICKS:u16=20;
    pub const PREPARE_TIMEOUT:u16=160;
    pub const RAM_TIMEOUT:u16=200;
    pub const PREPARE_SPEED_MULTIPLIER:f32=1.25;
    pub const RAM_SPEED_MULTIPLIER:f32=3.0;
    pub const ADULT_KNOCKBACK_FORCE:f32=2.5;
    pub const BABY_KNOCKBACK_FORCE:f32=1.0;
    pub const SPEED_FORCE_FACTOR:f32=1.65;
    pub fn cooldown_bounds(screaming:bool)->(u16,u16){if screaming{(100,300)}else{(600,6000)}}
    pub fn sample_cooldown(screaming:bool,mut bounded:impl FnMut(u32)->Option<u32>)->Option<u16>{
        let(lo,hi)=cooldown_bounds(screaming);
        let size=u32::from(hi-lo)+1;
        let n=bounded(size)?;
        if n>=size{return None;}Some(lo+n as u16)
    }
    /// Engine adapter contract: accept each actual completed tick once.
    /// Save remaining delay with the engine clock, never wall time or RNG.
    /// No implicit skipping of missing game ticks.
    #[derive(Clone,Copy,Debug,PartialEq,Eq)]
    pub struct Delay{last:u64,remaining:u16}
    impl Delay{
        pub fn restore(last:u64,remaining:u16)->Option<Self>{
            (remaining<=6000).then_some(Self{last,remaining})
        }
        pub fn remaining(self)->u16{self.remaining}
        pub fn last(self)->u64{self.last}
        pub fn tick(&mut self,tick:u64)->Option<bool>{
            if self.last.checked_add(1)!=Some(tick){return None;}
            self.last=tick;self.remaining=self.remaining.saturating_sub(1);Some(self.remaining==0)
        }
    }
    /// Wind-up timestamp only after navigation has reached its validated
    /// starting block. A caller must clear/replan on target movement;
    /// no claim about Java's pathfinder or selection is made here.
    #[derive(Clone,Copy,Debug,PartialEq,Eq)]
    pub struct Windup{reached:u64}
    impl Windup{
        pub fn at_validated_start(tick:u64)->Self{Self{reached:tick}}
        pub fn ready(self,tick:u64)->Option<bool>{Some(tick.checked_sub(self.reached)?>=u64::from(PREPARE_TICKS))}
    }
}
#[cfg(all(test,feature="qa-goat-ram-timing"))]
#[test]
fn goat_ram_timing_source_numeric_and_completed_clock(){
    use ram_policy::*;
    let mut n=0;
    for screaming in [false,true]{
        let(lo,hi)=cooldown_bounds(screaming);
        assert_eq!((lo,hi),if screaming{(100,300)}else{(600,6000)});
        for pick in 0..=u32::from(hi-lo){
            let mut calls=0;
            let delay=sample_cooldown(screaming,|bound|{calls+=1;assert_eq!(bound,u32::from(hi-lo)+1);Some(pick)});
            assert_eq!(delay,Some(lo+pick as u16));assert_eq!(calls,1);n+=1;
        }
        assert!(sample_cooldown(screaming,|bound|Some(bound)).is_none());
        assert!(sample_cooldown(screaming,|_|None).is_none());
    }
    let mut clock=Delay::restore(200,600).unwrap();
    assert_eq!(clock.tick(200),None);assert_eq!(clock.tick(202),None);
    for t in 201..=500{assert_eq!(clock.tick(t),Some(false));}
    assert_eq!(clock.remaining(),300);
    let mut restored=Delay::restore(clock.last(),clock.remaining()).unwrap();
    assert_eq!(restored,clock);
    for t in 501..800{assert_eq!(restored.tick(t),Some(false));}
    assert_eq!(restored.remaining(),1);assert_eq!(restored.tick(800),Some(true));
    assert_eq!(restored.tick(800),None);assert_eq!(restored.tick(801),Some(true));
    assert!(Delay::restore(0,6001).is_none());assert_eq!(Delay::restore(u64::MAX,1).unwrap().tick(0),None);
    let w=Windup::at_validated_start(1000);
    assert_eq!(w.ready(999),None);
    for t in 1000..1020{assert_eq!(w.ready(t),Some(false));}
    assert_eq!(w.ready(1020),Some(true));assert_eq!(w.ready(1021),Some(true));
    assert_eq!((MIN_RUNUP,MAX_RUNUP,PREPARE_TIMEOUT,RAM_TIMEOUT),(4,7,160,200));
    assert_eq!((PREPARE_SPEED_MULTIPLIER,RAM_SPEED_MULTIPLIER,ADULT_KNOCKBACK_FORCE,BABY_KNOCKBACK_FORCE,SPEED_FORCE_FACTOR),(1.25,3.,2.5,1.,1.65));
    println!("GOAT_RAM_TIMING_CORE_OK exact_draws={n} duplicate_tick_refused=1 skipped_tick_refused=1 exact_restore=1 source_prepare20=1 source_timeouts160_200=1 no_runtime_activation=1");
}

// Original bounded flat-terrain adapter for the source run-up contract:
// cardinal candidate lengths 4..7, stable reachable path, nearest
// candidate first. It deliberately refuses other elevations and unknown
// chunks. No Java pathfinder parity or normal AI activation is claimed.
#[cfg(feature="qa-goat-runup-geometry")]
pub(crate) mod goat_runup_geometry{
    use super::ram_policy::{MIN_RUNUP,MAX_RUNUP};
    use crate::{math::{IVec3,Vec3},world::World,vehicle,mobs::{mob_def,MobKind}};
    use std::collections::VecDeque;
    const R:i32=12;const SIDE:usize=(R*2+1)as usize;const N:usize=SIDE*SIDE;
    const MAX_EXPANDED:usize=256;
    const DIRS:[(i32,i32);4]=[(0,-1),(1,0),(0,1),(-1,0)];
    #[derive(Clone,Debug,PartialEq)]
    pub struct Plan{pub target:IVec3,pub start:IVec3,pub route:Vec<Vec3>}
    fn center(p:IVec3)->Vec3{Vec3::new(p.x as f32+0.5,p.y as f32,p.z as f32+0.5)}
    fn walkable(w:&World,p:Vec3,active:&mut impl FnMut(IVec3)->bool)->bool{
        let def=mob_def(MobKind::Goat);
        let foot=p-Vec3::new(0.,0.03,0.);
        if !p.x.is_finite()||!p.y.is_finite()||!p.z.is_finite()||!active(p.block_pos())||!active(foot.block_pos())
            ||!w.is_resident(foot.block_pos())||!w.is_resident(p.block_pos())||crate::block::is_water(w.get_block(p.block_pos()))
            ||vehicle::blocked(w,vehicle::body(p,def.half_width,def.height),true){return false;}
        let support=vehicle::body(foot,0.15,0.03);
        w.collision_boxes(foot.block_pos()).into_iter().any(|b|b.intersects(support))
    }
    fn sweep(w:&World,a:Vec3,b:Vec3,active:&mut impl FnMut(IVec3)->bool)->bool{
        let n=((b-a).length()*8.).ceil().max(1.)as usize;
        (1..=n).all(|i|walkable(w,a+(b-a)*(i as f32/n as f32),active))
    }
    fn reachable(w:&World,goat:Vec3,dest:IVec3,active:&mut impl FnMut(IVec3)->bool)->Option<Vec<Vec3>>{
        let origin=goat.block_pos();if origin.y!=dest.y||(goat.y-origin.y as f32).abs()>0.05{return None;}
        let start=center(origin);
        if !walkable(w,goat,active)||!sweep(w,goat,start,active){return None;}
        let idx=|x:i32,z:i32|((z+R)as usize)*SIDE+(x+R)as usize;
        let p=|x:i32,z:i32|start+Vec3::new(x as f32,0.,z as f32);
        let root=idx(0,0);let mut parents=[usize::MAX;N];parents[root]=root;
        let mut queue=VecDeque::from([(0,0)]);let mut expanded=0;
        while let Some((x,z))=queue.pop_front(){
            if expanded>=MAX_EXPANDED{return None;}expanded+=1;
            let at=p(x,z);let node=idx(x,z);
            if at.block_pos()==dest{
                let mut path=VecDeque::new();let mut k=node;
                while k!=root{path.push_front(p((k%SIDE)as i32-R,(k/SIDE)as i32-R));k=parents[k];}
                if (goat-start).length()>0.001{path.push_front(start);}
                return Some(path.into_iter().collect());
            }
            for (dx,dz) in DIRS{
                let xx=x+dx;let zz=z+dz;if xx.abs()>R||zz.abs()>R{continue;}
                let i=idx(xx,zz);if parents[i]!=usize::MAX||!sweep(w,at,p(xx,zz),active){continue;}
                parents[i]=node;queue.push_back((xx,zz));
            }
        }
        None
    }
    #[cfg(feature="qa-goat-runup-movement")]
    pub(crate) fn checked_step(w:&World,a:Vec3,b:Vec3,active:&mut impl FnMut(IVec3)->bool)->bool{
        walkable(w,a,active)&&sweep(w,a,b,active)
    }
    pub fn plan(w:&World,goat:Vec3,target:IVec3,mut active:impl FnMut(IVec3)->bool)->Option<Plan>{
        if goat.block_pos().y!=target.y||!walkable(w,center(target),&mut active){return None;}
        let mut candidates=Vec::with_capacity(4);
        for (dx,dz) in DIRS{
            let mut last=None;let mut prev=center(target);
            for d in 1..=MAX_RUNUP{
                let p=IVec3::new(target.x.checked_add(dx*d)?,target.y,target.z.checked_add(dz*d)?);
                let now=center(p);
                if !sweep(w,prev,now,&mut active){break;}
                last=Some((d,p));prev=now;
            }
            if let Some((d,p))=last{if d>=MIN_RUNUP{candidates.push(p);}}
        }
        // Stable order on equal distance, original engine navigation tie.
        candidates.sort_by(|a,b|((center(*a)-goat).length()).total_cmp(&(center(*b)-goat).length()));
        for start in candidates{
            if let Some(route)=reachable(w,goat,start,&mut active){return Some(Plan{target,start,route});}
        }
        None
    }
}
#[cfg(all(test,feature="qa-goat-runup-geometry"))]
#[test]
fn goat_runup_actual_flat_ground_and_reachability(){
    use crate::{world::World,math::{Vec3,IVec3},chunk::ChunkPos,block::{AIR,STONE}};
    use goat_runup_geometry::plan;
    let mut w=World::new(73);w.generate_area(ChunkPos::new(0,0),1);
    for x in -6..=22{for z in -6..=22{for y in 219..224{
        w.set_block_quiet(IVec3::new(x,y,z),if y==219{STONE}else{AIR});
    }}}
    let target=IVec3::new(8,220,8);let goat=Vec3::new(2.5,220.,10.5);
    let count=w.chunk_count();
    let west=plan(&w,goat,target,|_|true).unwrap();
    assert_eq!(west.start,IVec3::new(1,220,8));assert_eq!(west.route.last().unwrap().block_pos(),west.start);
    // West has only two valid approach cells, below source minimum.
    for y in 220..222{w.set_block_quiet(IVec3::new(5,y,8),STONE);}
    let next=plan(&w,goat,target,|_|true).unwrap();assert_ne!(next.start,west.start);
    let d=IVec3::new(next.start.x-target.x,next.start.y-target.y,next.start.z-target.z);assert!(d.x==0||d.z==0);assert_eq!(d.x.abs()+d.z.abs(),7);
    // Restrict resident active area to a single center area; no
    // manufactured candidates or paths outside that area.
    assert!(plan(&w,goat,target,|p|(6..=10).contains(&p.x)&&(6..=10).contains(&p.z)).is_none());
    assert!(plan(&w,Vec3::new(2.5,221.,10.5),target,|_|true).is_none());
    assert_eq!(w.chunk_count(),count);
    println!("GOAT_RUNUP_GEOMETRY_OK cardinal4_to7=1 nearest_reachable=1 obstructed_short_refused=1 active_boundary=1 altitude_refused=1 no_chunk_load=1 engine_flat_only=1");
}

// External selected-body session: keep the bounded route off every Mob
// record. No new ordinary save field or automatic scheduler here.
#[cfg(feature="qa-goat-runup-movement")]
pub(crate) mod goat_runup_movement{
    use super::{goat_runup_geometry::Plan,ram_policy::Windup};
    use crate::math::Vec3;
    #[derive(Clone,Copy,Debug,PartialEq)]
    pub enum Event{Approaching,Preparing,Replanned,Ready(Vec3),Refused,ClockGap}
    #[derive(Debug)]
    pub struct Session{
        pub(crate) id:u64,pub(crate) plan:Plan,pub(crate) next:usize,
        pub(crate) started:u64,pub(crate) last:u64,
        pub(crate) windup:Option<Windup>,pub(crate) done:bool,
        #[cfg(feature="qa-goat-ram-terminal")] pub(crate) ready_dir:Option<Vec3>,
        pub(crate) replans:u8,
    }
    impl Session{
        pub(crate) fn new(id:u64,plan:Plan,tick:u64)->Self{
            Self{id,plan,next:0,started:tick,last:tick,windup:None,done:false,replans:0,#[cfg(feature="qa-goat-ram-terminal")] ready_dir:None}
        }
    }
}

// Native selected ram movement and one-shot terminal outcome. The future
// App must admit hit damage/defense and retain cooldown; no ordinary AI
// scheduling or source Java trajectory parity is claimed.
#[cfg(feature="qa-goat-ram-terminal")]
pub(crate) mod goat_ram_terminal{
    use crate::math::Vec3;
    #[derive(Clone,Copy,Debug,PartialEq)]
    pub enum Reason{Hit{raw_damage:f32,dir:Vec3},Horn{dropped:bool},Blocked,Reached,Timeout}
    #[derive(Clone,Copy,Debug,PartialEq)]
    pub enum Event{Running,Finished{reason:Reason,cooldown:u16},ClockGap,Refused}
    #[derive(Debug)]
    pub struct Ram{
        pub(crate) id:u64,pub(crate) dir:Vec3,pub(crate) goal:Vec3,
        pub(crate) started:u64,pub(crate) last:u64,pub(crate) done:bool,
    }
}

#[cfg(feature="qa-goat-native-ram-app")]
pub(crate) mod goat_ram_force{
    pub const SOURCE_MOVE_ATTRIBUTE:f32=0.2;
    /// Source scalar arithmetic in native movement units, independent
    /// of our engine's subsequent movement/drag solver.
    pub fn force(speed:f32,haste:Option<u8>,slow:Option<u8>,shield:bool,baby:bool)->Option<f64>{
        if !speed.is_finite()||speed<0.{return None;}
        let count=|a:Option<u8>|a.map(|x|i32::from(x)+1).unwrap_or(0);
        let modifier=(count(haste)-count(slow))as f32*0.25;
        let base=(speed*1.65).clamp(0.2,3.0)+modifier;
        let shield_factor=if shield{0.5}else{1.0};
        Some(f64::from(base*shield_factor)*if baby{1.0}else{2.5})
    }
    /// Initial source impulse expressed as blocks per tick. Forward is
    /// the ram travel direction, away from the attacking body.
    pub fn initial(old:crate::math::Vec3,forward:crate::math::Vec3,force:f64,resistance:f64,grounded:bool)->Option<crate::math::Vec3>{
        use crate::math::Vec3;
        if !crate::vehicle::finite(old)||!crate::vehicle::finite(forward)||!force.is_finite()||!resistance.is_finite()||!(0.0..=1.0).contains(&resistance){return None;}
        let strength=force*(1.-resistance);if strength<=0.{return Some(old);}
        let dir=Vec3::new(forward.x,0.,forward.z).normalized();if dir.length()<0.99{return None;}
        let y=if grounded{(f64::from(old.y)*0.5+strength).min(0.4)as f32}else{old.y};
        Some(Vec3::new((f64::from(old.x)*0.5+f64::from(dir.x)*strength)as f32,y,(f64::from(old.z)*0.5+f64::from(dir.z)*strength)as f32))
    }
}
#[cfg(all(test,feature="qa-goat-native-ram-app"))]
#[test]
fn goat_ram_force_source_scalar_and_receiving_impulse(){
    use crate::math::Vec3;use goat_ram_force::*;
    let base=force(0.6,None,None,false,false).unwrap();
    assert!((base-f64::from(0.6f32*1.65)*2.5).abs()<1.0e-7);
    assert_eq!(force(0.6,None,None,true,false),Some(base*0.5));
    assert!((force(0.6,Some(1),Some(0),false,false).unwrap()-base-0.625).abs()<1.0e-6);
    assert_eq!(force(100.,None,None,false,false),Some(7.5));assert!(force(f32::NAN,None,None,false,false).is_none());
    let old=Vec3::new(0.4,0.2,-0.2);let d=Vec3::new(1.,0.,0.);
    let g=initial(old,d,0.5,0.,true).unwrap();assert!((g.x-0.7).abs()<1.0e-6&&(g.z+0.1).abs()<1.0e-6&&g.y==0.4);
    let a=initial(old,d,0.5,0.5,false).unwrap();assert!((a.x-0.45).abs()<1.0e-6&&a.y==old.y);
    assert_eq!(initial(old,d,0.5,1.,true),Some(old));assert!(initial(old,Vec3::ZERO,0.5,0.,true).is_none());
    println!("GOAT_FORCE_RECEIVER_CORE_OK source_scalar=1 shield_half=1 amplifier_difference=1 clamp=1 receiving_ground_cap=1 airborne_y=1 resistance=1");
}

// Private typed cooldown payload for selected native goat state.
// Persistent remaining ticks are separate from transient run-up/ram
// movement. Integration into the signed save root is a later gate.
#[cfg(feature="qa-goat-cooldown-archive")]
pub(crate) mod goat_cooldown_archive{
    use super::ram_policy::{self,Delay};
    const CAP:usize=256;const ROW:usize=19;
    #[derive(Clone,Copy,Debug,PartialEq,Eq)]
    pub struct Record{pub id:u64,pub last:u64,pub remaining:u16,pub screaming:bool}
    impl Record{
        pub fn valid(self)->bool{
            self.id!=0&&self.id&1==1&&self.id&(1u64<<63)==0&&self.remaining<=ram_policy::cooldown_bounds(self.screaming).1
        }
        pub fn restore(self,id:u64,clock:u64,screaming:bool)->Option<Delay>{
            if !self.valid()||self.id!=id||self.last!=clock||self.screaming!=screaming{return None;}
            Delay::restore(clock,self.remaining)
        }
    }
    pub fn encode(rows:&[Record])->Option<Vec<u8>>{
        if rows.len()>CAP{return None;}
        let mut rows=rows.to_vec();rows.sort_unstable_by_key(|r|r.id);
        if rows.iter().any(|r|!r.valid())||rows.windows(2).any(|r|r[0].id==r[1].id){return None;}
        let mut out=b"GRC1".to_vec();out.extend((rows.len()as u16).to_le_bytes());
        for r in rows{out.extend(r.id.to_le_bytes());out.extend(r.last.to_le_bytes());out.extend(r.remaining.to_le_bytes());out.push(u8::from(r.screaming));}
        out.extend(crate::texpack::crc32(&out).to_le_bytes());Some(out)
    }
    pub fn decode(bytes:&[u8])->Option<Vec<Record>>{
        if bytes.len()<10||&bytes[..4]!=b"GRC1"{return None;}
        let n=u16::from_le_bytes(bytes[4..6].try_into().ok()?)as usize;
        let len=6+n*ROW;
        if n>CAP||bytes.len()!=len+4||crate::texpack::crc32(&bytes[..len])!=u32::from_le_bytes(bytes[len..].try_into().ok()?){return None;}
        let mut prior=0;let mut out=Vec::with_capacity(n);
        for b in bytes[6..len].chunks_exact(ROW){
            let screaming=match b[18]{0=>false,1=>true,_=>return None};
            let r=Record{id:u64::from_le_bytes(b[..8].try_into().ok()?),last:u64::from_le_bytes(b[8..16].try_into().ok()?),
                remaining:u16::from_le_bytes(b[16..18].try_into().ok()?),screaming};
            if !r.valid()||r.id<=prior{return None;}prior=r.id;out.push(r);
        }
        Some(out)
    }
}
#[cfg(all(test,feature="qa-goat-cooldown-archive"))]
#[test]
fn goat_cooldown_archive_private_exact_resume(){
    use goat_cooldown_archive::*;
    let a=Record{id:21,last:500,remaining:600,screaming:false};
    let b=Record{id:23,last:500,remaining:150,screaming:true};
    let bytes=encode(&[b,a]).unwrap();assert_eq!(decode(&bytes),Some(vec![a,b]));assert_eq!(encode(&decode(&bytes).unwrap()),Some(bytes.clone()));
    assert!(encode(&[a,a]).is_none());assert!(encode(&[Record{remaining:301,..b}]).is_none());
    assert!(a.restore(21,501,false).is_none());assert!(a.restore(23,500,false).is_none());assert!(a.restore(21,500,true).is_none());
    let mut delay=a.restore(21,500,false).unwrap();assert_eq!(delay.remaining(),600);assert_eq!(delay.tick(501),Some(false));assert_eq!(delay.remaining(),599);
    assert_eq!(delay.tick(501),None);assert_eq!(delay.tick(503),None);
    for cut in 0..bytes.len(){assert!(decode(&bytes[..cut]).is_none());}
    let mut bad=bytes.clone();bad[24]=9;
    let end=bad.len()-4;let crc=crate::texpack::crc32(&bad[..end]).to_le_bytes();bad[end..].copy_from_slice(&crc);
    assert!(decode(&bad).is_none());
    println!("GOAT_COOLDOWN_ARCHIVE_CORE_OK exact_remaining=1 cold_tick=1 wrong_identity_variant_clock_refused=1 crc_valid_bad_flag=1 no_save_activation=1");
}

// Source GoatAi.initMemories samples the normal provider even for a
// screaming goat. Ram activity separately requires absent cooldown,
// absent breeding target and absent tempting player. The source nearest
// visible sensor and combat conditions are explicit evidence inputs.
#[cfg(feature="qa-goat-ram-readmission")]
pub(crate) mod goat_readmission{
    use super::ram_policy;
    use crate::{math::{Aabb,Vec3},mobs::MobKind,vehicle};
    pub const TARGET_RANGE:f64=16.;
    #[derive(Clone,Copy,Debug,PartialEq,Eq)]
    pub enum Identity{Player,Mob(u64)}
    #[derive(Clone,Copy,Debug)]
    pub struct Target{
        pub id:Identity,pub kind:Option<MobKind>,pub feet:Vec3,pub body:Aabb,
        pub alive:bool,pub visible:bool,pub attackable:bool,pub effective_range:f64,
    }
    #[derive(Clone,Copy,Debug)]
    pub struct Border{pub min_x:f64,pub max_x:f64,pub min_z:f64,pub max_z:f64}
    #[derive(Clone,Copy,Debug)]
    pub struct Memory{pub cooldown_absent:bool,pub breed_absent:bool,pub tempting_absent:bool,pub ram_target_absent:bool}
    impl Memory{
        pub fn permits(self)->bool{self.cooldown_absent&&self.breed_absent&&self.tempting_absent&&self.ram_target_absent}
    }
    impl Border{
        fn contains(self,b:Aabb)->bool{
            [self.min_x,self.max_x,self.min_z,self.max_z].iter().all(|x|x.is_finite())
                &&self.min_x<self.max_x&&self.min_z<self.max_z
                &&f64::from(b.min.x)>=self.min_x&&f64::from(b.max.x)<=self.max_x
                &&f64::from(b.min.z)>=self.min_z&&f64::from(b.max.z)<=self.max_z
        }
    }
    pub fn initial_cooldown(bounded:impl FnMut(u32)->Option<u32>)->Option<u16>{ram_policy::sample_cooldown(false,bounded)}
    pub fn nearest(goat_id:u64,feet:Vec3,memory:Memory,border:Border,targets:&[Target])->Option<Target>{
        if goat_id==0||!vehicle::finite(feet)||!memory.permits(){return None;}
        let mut found:Option<(Target,f64)>=None;
        let mut ids=std::collections::HashSet::new();
        for t in targets.iter().copied(){
            let key=match t.id{Identity::Player=>0,Identity::Mob(id)=>id};
            if !ids.insert(key){return None;}
            if t.id==Identity::Mob(goat_id)||t.kind==Some(MobKind::Goat)||!t.alive||!t.visible||!t.attackable
                ||!vehicle::finite(t.feet)||!vehicle::finite(t.body.min)||!vehicle::finite(t.body.max)
                ||t.body.min.x>=t.body.max.x||t.body.min.y>=t.body.max.y||t.body.min.z>=t.body.max.z
                ||!border.contains(t.body)||!t.effective_range.is_finite()||t.effective_range<=0.||t.effective_range>TARGET_RANGE{continue;}
            if matches!(t.id,Identity::Player)!=t.kind.is_none()||t.id==Identity::Mob(0){continue;}
            let d=[f64::from(t.feet.x)-f64::from(feet.x),f64::from(t.feet.y)-f64::from(feet.y),f64::from(t.feet.z)-f64::from(feet.z)];
            let d=d.iter().map(|x|x*x).sum::<f64>();if d>t.effective_range*t.effective_range{continue;}
            if found.is_none_or(|(_,prev)|d<prev){found=Some((t,d));}
        }
        found.map(|(t,_)|t)
    }
}
#[cfg(all(test,feature="qa-goat-ram-readmission"))]
#[test]
fn goat_readmission_memory_and_actual_nearest_visible_target(){
    use goat_readmission::*;
    use crate::{math::Vec3,mobs::{Mob,MobKind},world::World,chunk::ChunkPos,block::{STONE,AIR},math::IVec3,vehicle};
    let all=Memory{cooldown_absent:true,breed_absent:true,tempting_absent:true,ram_target_absent:true};
    let border=Border{min_x:-32.,max_x:32.,min_z:-32.,max_z:32.};
    let mut w=World::new(73);w.generate_area(ChunkPos::new(0,0),2);
    for x in -6..=22{for z in -6..=22{for y in 219..224{w.set_block_quiet(IVec3::new(x,y,z),if y==219{STONE}else{AIR});}}}
    let mut g=Mob::new(MobKind::Goat,Vec3::new(2.5,220.,10.5),21);
    let pig=Mob::new(MobKind::Pig,Vec3::new(8.5,220.,8.5),23);
    let other_goat=Mob::new(MobKind::Goat,Vec3::new(3.5,220.,10.5),25);
    let mk=|m:&Mob|Target{id:Identity::Mob(m.id),kind:Some(m.kind),feet:m.pos,body:m.aabb(),alive:m.health>0.,visible:true,attackable:true,effective_range:16.};
    let player_pos=Vec3::new(13.5,220.,8.5);let player=Target{id:Identity::Player,kind:None,feet:player_pos,body:vehicle::body(player_pos,0.3,1.8),alive:true,visible:true,attackable:true,effective_range:16.};
    let targets=[mk(&g),mk(&other_goat),player,mk(&pig)];
    for memory in [Memory{cooldown_absent:false,..all},Memory{breed_absent:false,..all},Memory{tempting_absent:false,..all},Memory{ram_target_absent:false,..all}]{assert!(nearest(g.id,g.pos,memory,border,&targets).is_none());}
    let target=nearest(g.id,g.pos,all,border,&targets).unwrap();assert_eq!(target.id,Identity::Mob(pig.id));
    assert_eq!(nearest(g.id,g.pos,all,border,&[Target{visible:false,..mk(&pig)},player]).unwrap().id,Identity::Player);
    assert!(nearest(g.id,g.pos,all,Border{max_x:8.,..border},&[mk(&pig),player]).is_none());
    assert!(nearest(g.id,g.pos,all,border,&[Target{effective_range:4.,..mk(&pig)}]).is_none());
    assert!(nearest(g.id,g.pos,all,border,&[mk(&pig),mk(&pig)]).is_none());
    let mut draws=0;
    for n in 0..=5400{assert_eq!(initial_cooldown(|bound|{draws+=1;assert_eq!(bound,5401);Some(n)}),Some(600+n as u16));}
    assert_eq!(draws,5401);
    // The actual selected nearest body reaches the real run-up adapter.
    let session=g.start_goat_runup(&w,target.feet.block_pos(),99,|_|true).expect("actual source run-up candidate");
    assert!(!g.goat_ramming());drop(session);
    println!("GOAT_READMISSION_CORE_OK initial_normal_provider=5401 memory_absent=4 nearest_non_goat=1 visibility_range_border=1 actual_runup=1 no_normal_activation=1");
}

// Java CountDownCooldownTicks canStillUse is positive-only, tick
// decrements the present integer, and stop erases it. The zero integer
// is still a present memory until the next behavior stop. Initial
// screaming goats use the normal cooldown provider (up to 6000).
// This is a distinct future carrier, not a widened terminal-only GRP1.
#[cfg(feature="qa-goat-ram-absent-memory")]
pub(crate) mod goat_ram_memory{
    use super::{goat_readmission,ram_policy};
    #[derive(Clone,Copy,Debug,PartialEq,Eq)]
    pub struct MemoryClock{last:u64,remaining:Option<u16>}
    #[derive(Clone,Copy,Debug,PartialEq,Eq)]
    pub enum Event{Counting(u16),Erased,Absent}
    impl MemoryClock{
        pub fn initial(tick:u64,bounded:impl FnMut(u32)->Option<u32>)->Option<Self>{
            Self::restore(tick,Some(goat_readmission::initial_cooldown(bounded)?))
        }
        pub fn restore(last:u64,remaining:Option<u16>)->Option<Self>{
            if remaining.is_some_and(|n|n>ram_policy::cooldown_bounds(false).1){return None;}
            Some(Self{last,remaining})
        }
        pub fn tick(&mut self,tick:u64)->Option<Event>{
            if self.last.checked_add(1)!=Some(tick){return None;}
            self.last=tick;
            Some(match self.remaining{
                Some(0)=>{self.remaining=None;Event::Erased},
                Some(n)=>{self.remaining=Some(n-1);Event::Counting(n-1)},
                None=>Event::Absent,
            })
        }
        pub fn absent(self)->bool{self.remaining.is_none()}
        pub fn archived(self)->(u64,Option<u16>){(self.last,self.remaining)}
        /// Terminal event occurs at the already completed current tick;
        /// never consumes a duplicate tick, and cannot overwrite a
        /// currently-present cooldown.
        pub fn finish(&mut self,tick:u64,screaming:bool,bounded:impl FnMut(u32)->Option<u32>)->bool{
            if self.last!=tick||!self.absent(){return false;}
            let Some(n)=ram_policy::sample_cooldown(screaming,bounded)else{return false;};
            self.remaining=Some(n);true
        }
    }
}
#[cfg(all(test,feature="qa-goat-ram-absent-memory"))]
#[test]
fn goat_ram_memory_initial_screamer_zero_present_and_cold_stop(){
    use goat_ram_memory::*;
    let mut m=MemoryClock::initial(5,|bound|{assert_eq!(bound,5401);Some(0)}).unwrap();
    assert_eq!(m.archived(),(5,Some(600)));assert!(!m.absent());
    assert_eq!(m.tick(7),None);assert_eq!(m.tick(5),None);
    for t in 6..=605{assert_eq!(m.tick(t),Some(Event::Counting((605-t)as u16)));}
    assert_eq!(m.archived(),(605,Some(0)));assert!(!m.absent());
    assert!(!m.finish(605,true,|_|panic!("zero is still present")));
    let mut cold=MemoryClock::restore(605,Some(0)).unwrap();
    assert_eq!(cold.tick(606),Some(Event::Erased));assert!(cold.absent());
    assert_eq!(cold.tick(606),None);assert_eq!(cold.tick(608),None);
    assert!(cold.finish(606,true,|bound|{assert_eq!(bound,201);Some(200)}));
    assert_eq!(cold.archived(),(606,Some(300)));
    assert!(!cold.finish(606,true,|_|panic!("terminal won't overwrite")));
    for t in 607..=906{assert_eq!(cold.tick(t),Some(Event::Counting((906-t)as u16)));}
    assert_eq!(cold.tick(907),Some(Event::Erased));assert_eq!(cold.tick(908),Some(Event::Absent));
    let absent=MemoryClock::restore(908,None).unwrap();assert!(absent.absent());
    assert_eq!(MemoryClock::restore(7,Some(6000)).unwrap().archived(),(7,Some(6000)));
    assert!(MemoryClock::restore(7,Some(6001)).is_none());
    println!("GOAT_RAM_ABSENT_MEMORY_OK initial6000_even_screamer=1 zero_present=1 next_tick_erases=1 cold_exact=1 terminal_no_overwrite=1 no_replay=1 native_activation_off=1");
}

// The source stores one optional integer memory, not its initial or
// terminal origin and not an extra screaming marker. Use a separate
// carrier from GRP1, whose terminal-only variant bounds stay frozen.
#[cfg(feature="qa-goat-ram-memory-profile")]
pub(crate) mod goat_ram_memory_archive{
    use super::goat_ram_memory::MemoryClock;
    const CAP:usize=256;const ROW:usize=18;
    #[derive(Clone,Copy,Debug,PartialEq,Eq)]
    pub struct Record{pub id:u64,pub last:u64,pub remaining:u16}
    impl Record{
        pub fn valid(self)->bool{self.id!=0&&self.id&1==1&&self.id&(1u64<<63)==0&&self.remaining<=6000}
        pub fn restore(self,id:u64,tick:u64)->Option<MemoryClock>{
            if !self.valid()||id!=self.id||tick!=self.last{return None;}MemoryClock::restore(tick,Some(self.remaining))
        }
    }
    pub fn encode(rows:&[Record])->Option<Vec<u8>>{
        if rows.len()>CAP{return None;}let mut rows=rows.to_vec();rows.sort_unstable_by_key(|r|r.id);
        if rows.iter().any(|r|!r.valid())||rows.windows(2).any(|x|x[0].id==x[1].id){return None;}
        let mut out=b"GMR1".to_vec();out.extend((rows.len()as u16).to_le_bytes());
        for r in rows{out.extend(r.id.to_le_bytes());out.extend(r.last.to_le_bytes());out.extend(r.remaining.to_le_bytes());}
        out.extend(crate::texpack::crc32(&out).to_le_bytes());Some(out)
    }
    pub fn decode(bytes:&[u8])->Option<Vec<Record>>{
        if bytes.len()<10||&bytes[..4]!=b"GMR1"{return None;}
        let n=u16::from_le_bytes(bytes[4..6].try_into().ok()?)as usize;let len=6+n*ROW;
        if n>CAP||bytes.len()!=len+4||crate::texpack::crc32(&bytes[..len]).to_le_bytes()!=bytes[len..]{return None;}
        let mut prev=0;let mut rows=Vec::with_capacity(n);
        for b in bytes[6..len].chunks_exact(ROW){
            let r=Record{id:u64::from_le_bytes(b[..8].try_into().ok()?),last:u64::from_le_bytes(b[8..16].try_into().ok()?),remaining:u16::from_le_bytes(b[16..].try_into().ok()?)};
            if !r.valid()||r.id<=prev{return None;}prev=r.id;rows.push(r);
        }
        Some(rows)
    }
}
#[cfg(all(test,feature="qa-goat-ram-memory-profile"))]
#[test]
fn goat_ram_memory_archive_present_zero_and_initial_normal_range(){
    use goat_ram_memory_archive::*;
    use goat_ram_memory::Event;
    let a=Record{id:21,last:700,remaining:0};let b=Record{id:23,last:700,remaining:6000};
    let bytes=encode(&[b,a]).unwrap();assert_eq!(decode(&bytes),Some(vec![a,b]));assert_eq!(encode(&decode(&bytes).unwrap()),Some(bytes.clone()));
    assert!(encode(&[a,a]).is_none());assert!(encode(&[Record{remaining:6001,..a}]).is_none());
    assert!(a.restore(21,701).is_none());assert!(a.restore(23,700).is_none());
    let mut zero=a.restore(21,700).unwrap();assert!(!zero.absent());assert_eq!(zero.tick(701),Some(Event::Erased));
    for cut in 0..bytes.len(){assert!(decode(&bytes[..cut]).is_none());}
    let mut bad=bytes.clone();let end=bad.len()-4;bad[22..24].copy_from_slice(&6001u16.to_le_bytes());let crc=crate::texpack::crc32(&bad[..end]).to_le_bytes();bad[end..].copy_from_slice(&crc);assert!(decode(&bad).is_none());
    println!("GOAT_RAM_MEMORY_ARCHIVE_OK source_optional_integer=1 zero_stored=1 normal6000_screamer=1 crc_valid_bad_range=1");
}
