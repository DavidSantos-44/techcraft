//! Raposa da taiga (frente muse/raposa): comportamento clássico
//! aproximado — variante vermelha na taiga e de neve na taiga
//! nevada, nasce às vezes segurando um item, troca o item da boca
//! por um largado melhor (largando o anterior), caça galinha,
//! coelho e peixe com salto, dorme de dia, foge de lobo e de
//! jogador (filhote de reprodução confia e não foge), reproduz
//! com baga doce/luminosa e dropa o item segurado ao morrer.
//! Tempos/raios são aproximações declaradas, não medidos no Java.
//!
//! O mundo não tem bioma "taiga" comum: só `Biome::SnowyTaiga`
//! (temperatura < 0,28). A taiga vermelha é a faixa fria
//! temperada vizinha (0,28..0,45 em floresta/planície), que é
//! onde a raposa vermelha nasce; na taiga nevada nasce a de neve.
//! Blocos/itens 3200..=3299 reservados sem uso (nenhum bloco ou
//! item novo: a raposa usa itens existentes).
use crate::biome::Biome;
use crate::item::{
    ItemId, ITEM_COD, ITEM_COOKED_CHICKEN, ITEM_COOKED_RABBIT, ITEM_EGG, ITEM_EMERALD,
    ITEM_FEATHER, ITEM_GLOW_BERRIES, ITEM_LEATHER, ITEM_RABBIT_FOOT, ITEM_RABBIT_HIDE,
    ITEM_RAW_CHICKEN, ITEM_RAW_RABBIT, ITEM_SALMON, ITEM_SWEET_BERRIES, ITEM_TROPICAL_FISH,
    ITEM_WHEAT,
};

pub const HEALTH: f32 = 10.0;
pub const HALF_WIDTH: f32 = 0.3;
pub const HEIGHT: f32 = 0.7;
pub const WALK_SPEED: f32 = 2.2;
pub const FLEE_SPEED: f32 = 4.6;
pub const HUNT_SPEED: f32 = 4.2;
pub const DAMAGE: f32 = 2.0;
pub const SPAWN_CAP: usize = 6;
pub const GROUP_MIN: usize = 2;
pub const GROUP_MAX: usize = 4;
/// Foge de lobo neste raio e de jogador (sem confiança) no menor.
pub const FLEE_WOLF_RANGE: f32 = 16.0;
pub const FLEE_PLAYER_RANGE: f32 = 12.0;
pub const HUNT_RANGE: f32 = 16.0;
/// Salto de caça: começa neste intervalo de distância da presa.
pub const POUNCE_MIN_DIST: f32 = 2.0;
pub const POUNCE_MAX_DIST: f32 = 5.5;
pub const POUNCE_COOLDOWN_SECS: f32 = 1.6;
/// Item largado a até esta distância pode ser pego/trocado.
pub const PICKUP_RANGE: f32 = 1.6;
/// Comida na boca é comida depois deste tempo (clássico).
pub const EAT_SECS: f32 = 25.0;
/// Faixa da taiga vermelha (temperatura contínua).
pub const TAIGA_TEMP_MAX: f32 = 0.45;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Variante {
    #[default]
    Vermelha = 0,
    Neve = 1,
}

impl Variante {
    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::Vermelha),
            1 => Some(Self::Neve),
            _ => None,
        }
    }
    pub fn nome(self) -> &'static str {
        match self {
            Self::Vermelha => "raposa",
            Self::Neve => "raposa da neve",
        }
    }
}

/// Variante do local de nascimento, ou `None` fora da taiga:
/// taiga nevada -> neve; faixa fria temperada (floresta ou
/// planície com temperatura < 0,45) -> vermelha.
pub fn variante_do_local(biome: Biome, temperature: f32) -> Option<Variante> {
    match biome {
        Biome::SnowyTaiga => Some(Variante::Neve),
        Biome::Forest | Biome::Plains if temperature < TAIGA_TEMP_MAX => {
            Some(Variante::Vermelha)
        }
        _ => None,
    }
}

/// Item clássico de nascimento: ~20% nascem segurando um destes
/// (pesos aproximados da tabela clássica). `roll` é 0..1000.
pub fn item_de_nascimento(roll: u64) -> Option<ItemId> {
    // 800..1000 = segurando (20%); dentro, os pesos clássicos.
    let r = roll % 1000;
    if r < 800 {
        return None;
    }
    Some(match r - 800 {
        0..=9 => ITEM_EMERALD,        // 5% dos que seguram
        10..=39 => ITEM_EGG,          // 15%
        40..=59 => ITEM_RABBIT_FOOT,  // 10%
        60..=99 => ITEM_LEATHER,      // 20%
        100..=139 => ITEM_RABBIT_HIDE, // 20%
        140..=179 => ITEM_FEATHER,    // 20%
        _ => ITEM_WHEAT,              // 10%
    })
}

/// Comida que a raposa come da boca (e que vale mais na troca).
pub fn eh_comida(item: ItemId) -> bool {
    matches!(
        item,
        ITEM_SWEET_BERRIES
            | ITEM_GLOW_BERRIES
            | ITEM_RAW_CHICKEN
            | ITEM_COOKED_CHICKEN
            | ITEM_RAW_RABBIT
            | ITEM_COOKED_RABBIT
            | ITEM_COD
            | ITEM_SALMON
            | ITEM_TROPICAL_FISH
    )
}

/// Valor do item para a troca da boca: comida manda, depois os
/// itens clássicos de nascimento por raridade; o resto vale o
/// mínimo (pega se estiver de boca vazia, não troca por igual).
pub fn valor(item: ItemId) -> u8 {
    if eh_comida(item) {
        return 50;
    }
    match item {
        ITEM_EMERALD => 40,
        ITEM_EGG | ITEM_RABBIT_FOOT => 35,
        ITEM_LEATHER | ITEM_RABBIT_HIDE | ITEM_FEATHER => 20,
        ITEM_WHEAT => 15,
        _ => 10,
    }
}

/// Troca o item segurado pelo largado? Boca vazia pega qualquer
/// um; com item, só se o largado valer mais (clássico).
pub fn quer_trocar(segurado: Option<ItemId>, largado: ItemId) -> bool {
    segurado.is_none_or(|atual| valor(largado) > valor(atual))
}

/// Presa de caça entre os mobs (peixe vem da frota do bacalhau).
pub fn eh_presa(kind: crate::mobs::MobKind) -> bool {
    matches!(
        kind,
        crate::mobs::MobKind::Chicken | crate::mobs::MobKind::Rabbit
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raposa_variante_por_bioma_e_item_de_nascimento() {
        assert_eq!(variante_do_local(Biome::SnowyTaiga, 0.1), Some(Variante::Neve));
        assert_eq!(variante_do_local(Biome::Forest, 0.35), Some(Variante::Vermelha));
        assert_eq!(variante_do_local(Biome::Plains, 0.44), Some(Variante::Vermelha));
        assert_eq!(variante_do_local(Biome::Forest, 0.6), None);
        assert_eq!(variante_do_local(Biome::Desert, 0.3), None);
        assert_eq!(variante_do_local(Biome::Jungle, 0.3), None);
        // ~20% segurando, com todos os itens clássicos presentes.
        let mut segurando = 0;
        let mut vistos = Vec::new();
        for roll in 0..1000u64 {
            if let Some(item) = item_de_nascimento(roll) {
                segurando += 1;
                if !vistos.contains(&item) {
                    vistos.push(item);
                }
            }
        }
        assert_eq!(segurando, 200);
        for item in [
            ITEM_EMERALD, ITEM_EGG, ITEM_RABBIT_FOOT, ITEM_LEATHER,
            ITEM_RABBIT_HIDE, ITEM_FEATHER, ITEM_WHEAT,
        ] {
            assert!(vistos.contains(&item), "item clássico {item:?}");
        }
        // Troca: boca vazia pega; comida ganha de pena; igual não troca.
        assert!(quer_trocar(None, ITEM_FEATHER));
        assert!(quer_trocar(Some(ITEM_FEATHER), ITEM_SWEET_BERRIES));
        assert!(quer_trocar(Some(ITEM_FEATHER), ITEM_EMERALD));
        assert!(!quer_trocar(Some(ITEM_EMERALD), ITEM_FEATHER));
        assert!(!quer_trocar(Some(ITEM_FEATHER), ITEM_LEATHER));
        println!("RAPOSA_REGRA_OK variantes=2 nascimento_segurando=200/1000 troca=4");
    }

    use crate::drops::DroppedItem;
    use crate::item::{ItemRegistry, ItemStack};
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

    fn step(world: &World, mobs: &mut Vec<Mob>, player: Vec3, sun: f32,
        ground: &mut Vec<DroppedItem>) -> MobOutcome {
        update_mobs_full(
            mobs, world, player, true, sun, 0.05, false, None, None, None, None,
            ground, crate::golfinho::PlayerWater::Dry, false, |_| {},
        )
    }

    #[test]
    fn raposa_troca_item_da_boca_e_dropa_ao_morrer() {
        let world = arena();
        let registry = ItemRegistry::new();
        let player = Vec3::new(30.5, 101.0, 0.5);
        let mut fox = Mob::new(MobKind::Fox, Vec3::new(0.5, 101.0, 0.5), 11);
        assert_eq!(fox.health, HEALTH);
        fox.set_fox_held(Some(ItemStack::new(&registry, ITEM_FEATHER, 1)));
        // Baga doce largada perto vale mais que a pena: troca.
        let mut berry = DroppedItem::new(
            ItemStack::new(&registry, ITEM_SWEET_BERRIES, 3),
            Vec3::new(3.5, 101.3, 0.5), Vec3::ZERO);
        berry.pickup_delay = 0.0;
        let mut ground = vec![berry];
        let mut mobs = vec![fox];
        for _ in 0..200 {
            step(&world, &mut mobs, player, -0.5, &mut ground);
            if mobs[0].fox_held().is_some_and(|s| s.item == ITEM_SWEET_BERRIES) {
                break;
            }
        }
        assert_eq!(mobs[0].fox_held().map(|s| s.item), Some(ITEM_SWEET_BERRIES),
            "trocou a pena pela baga");
        assert!(ground.iter().any(|d| d.stack.item == ITEM_FEATHER),
            "largou o item anterior no chão");
        assert!(ground.iter().any(|d| d.stack.item == ITEM_SWEET_BERRIES
            && d.stack.count == 2), "pegou só 1 da pilha");
        // Item pior no chão não troca de volta.
        for _ in 0..40 {
            step(&world, &mut mobs, player, -0.5, &mut ground);
        }
        assert_eq!(mobs[0].fox_held().map(|s| s.item), Some(ITEM_SWEET_BERRIES));
        // Morta, dropa o item segurado.
        let (stacks, _xp) = mobs[0].death_loot_all(&registry);
        assert!(stacks.iter().any(|s| s.item == ITEM_SWEET_BERRIES),
            "dropou o item da boca: {stacks:?}");
        assert!(mobs[0].fox_held().is_none());
        println!("RAPOSA_ITEM_OK troca=1 largou_anterior=1 pegou_um=1 drop_morte=1");
    }

    #[test]
    fn compact_carrier_fox_refuses_named_ground_and_swaps_plain_exactly(){
        use crate::item::ItemName;
        let world=arena();let reg=ItemRegistry::new();
        let player=Vec3::new(30.5,101.,0.5);
        let mut fox=Mob::new(MobKind::Fox,Vec3::new(0.5,101.,0.5),511);
        let feather=ItemStack::new(&reg,ITEM_FEATHER,1);fox.set_fox_held(Some(feather));
        let plain=ItemStack::new(&reg,ITEM_SWEET_BERRIES,3);
        let named=ItemStack{name:ItemName::new("Baga nomeada"),..plain};
        let mut ground=vec![DroppedItem::new(named,Vec3::new(0.7,101.3,0.5),Vec3::ZERO),
            DroppedItem::new(plain,Vec3::new(3.5,101.3,0.5),Vec3::ZERO)];
        for d in &mut ground{d.pickup_delay=0.;}
        let mut mobs=vec![fox];
        for _ in 0..200{
            step(&world,&mut mobs,player,-0.5,&mut ground);
            if mobs[0].fox_held().is_some_and(|s|s.item==ITEM_SWEET_BERRIES){break;}
        }
        let one=ItemStack{count:1,..plain};
        assert_eq!(mobs[0].fox_held(),Some(one));assert!(ground.iter().any(|d|d.stack==named));
        assert!(ground.iter().any(|d|d.stack==ItemStack{count:2,..plain}));assert!(ground.iter().any(|d|d.stack==feather));
        let (stacks,_)=mobs[0].death_loot_all(&reg);assert_eq!(stacks.iter().filter(|&&s|s==one).count(),1);
        assert!(mobs[0].fox_held().is_none());assert!(ground.iter().any(|d|d.stack==named));
        println!("COMPACT_CARRIER_FOX_OK named_ground_exact=1 plain_one=1 old_exact=1 remainder_exact=1 death_one=1");
    }

    #[test]
    fn raposa_caca_galinha_com_salto_e_morde() {
        let world = arena();
        let registry = ItemRegistry::new();
        let player = Vec3::new(30.5, 101.0, 0.5);
        let fox = Mob::new(MobKind::Fox, Vec3::new(0.5, 101.0, 0.5), 21);
        let chicken = Mob::new(MobKind::Chicken, Vec3::new(4.5, 101.0, 0.5), 22);
        let mut mobs = vec![fox, chicken];
        let mut ground = Vec::new();
        let mut pounced = false;
        let mut bites = 0;
        for _ in 0..400 {
            let out = step(&world, &mut mobs, player, -0.5, &mut ground);
            if mobs[0].vel.y > 3.0 {
                pounced = true;
            }
            bites += out.mob_hits.len();
            apply_mob_hits(&mut mobs, &out.mob_hits, &registry);
            if !mobs.iter().any(|m| m.kind == MobKind::Chicken) {
                break;
            }
        }
        assert!(pounced, "saltou sobre a presa");
        assert!(bites >= 2, "mordeu até matar (HP4, dano2): {bites}");
        assert!(!mobs.iter().any(|m| m.kind == MobKind::Chicken),
            "galinha caçada morreu");
        println!("RAPOSA_CACA_OK salto=1 mordidas={bites} galinha_morta=1");
    }

    #[test]
    fn raposa_foge_de_lobo_e_jogador_mas_filhote_confia() {
        let world = arena();
        let registry = ItemRegistry::new();
        let mut ground = Vec::new();
        // Selvagem foge do jogador perto.
        let fox = Mob::new(MobKind::Fox, Vec3::new(0.5, 101.0, 0.5), 31);
        let mut mobs = vec![fox];
        step(&world, &mut mobs, Vec3::new(5.5, 101.0, 0.5), -0.5, &mut ground);
        assert_eq!(mobs[0].state, MobState::Flee, "foge do jogador");
        // Selvagem foge do lobo mesmo com jogador longe.
        let fox = Mob::new(MobKind::Fox, Vec3::new(0.5, 101.0, 0.5), 32);
        let wolf = Mob::new(MobKind::Wolf, Vec3::new(6.5, 101.0, 0.5), 33);
        let mut mobs = vec![fox, wolf];
        step(&world, &mut mobs, Vec3::new(30.5, 101.0, 0.5), -0.5, &mut ground);
        assert_eq!(mobs[0].state, MobState::Flee, "foge do lobo");
        // Reprodução com baga doce: filhote de neve confia.
        let mut a = Mob::new(MobKind::Fox, Vec3::new(0.5, 101.0, 0.5), 34);
        a.set_fox_variant(Variante::Neve);
        let mut b = Mob::new(MobKind::Fox, Vec3::new(1.5, 101.0, 0.5), 36);
        b.set_fox_variant(Variante::Neve);
        assert!(crate::breeding::feed(&mut a, ITEM_SWEET_BERRIES, 0));
        assert!(crate::breeding::feed(&mut b, ITEM_SWEET_BERRIES, 0));
        assert!(!crate::breeding::feed(&mut a, ITEM_FEATHER, 0),
            "pena não reproduz");
        let mut mobs = vec![a, b];
        crate::breeding::advance(&mut mobs, &world, 100, true);
        assert_eq!(mobs.len(), 3, "nasceu o filhote");
        let baby = mobs.iter().find(|m| m.is_juvenile()).expect("filhote");
        assert!(baby.fox_trusting(), "filhote de reprodução confia");
        assert_eq!(baby.fox_variant(), Variante::Neve, "herda a variante");
        // Confiante não foge do jogador colado.
        let mut baby_only = vec![*baby];
        step(&world, &mut baby_only, Vec3::new(2.5, 101.0, 0.5), -0.5, &mut ground);
        assert_ne!(baby_only[0].state, MobState::Flee,
            "confiante não foge do jogador");
        let _ = registry;
        println!("RAPOSA_CONFIANCA_OK foge_jogador=1 foge_lobo=1 filhote_confia=1 variante_herdada=1");
    }

    #[test]
    fn raposa_dorme_de_dia_e_acorda_a_noite_e_com_ameaca() {
        let world = arena();
        let player = Vec3::new(30.5, 101.0, 0.5);
        let fox = Mob::new(MobKind::Fox, Vec3::new(0.5, 101.0, 0.5), 41);
        let mut mobs = vec![fox];
        let mut ground = Vec::new();
        let mut slept = false;
        for _ in 0..2000 {
            step(&world, &mut mobs, player, 0.5, &mut ground);
            if mobs[0].fox_sleeping() {
                slept = true;
                break;
            }
        }
        assert!(slept, "dormiu de dia");
        // Ameaça perto acorda (e foge).
        step(&world, &mut mobs, Vec3::new(4.5, 101.0, 0.5), 0.5, &mut ground);
        assert!(!mobs[0].fox_sleeping(), "acordou com o jogador perto");
        assert_eq!(mobs[0].state, MobState::Flee);
        // Dorme de novo de dia e acorda à noite p/ passear/caçar.
        let mut slept = false;
        for _ in 0..2000 {
            step(&world, &mut mobs, player, 0.5, &mut ground);
            if mobs[0].fox_sleeping() {
                slept = true;
                break;
            }
        }
        assert!(slept, "dormiu de novo");
        step(&world, &mut mobs, player, -0.5, &mut ground);
        assert!(!mobs[0].fox_sleeping(), "acordou à noite");
        println!("RAPOSA_SONO_OK dorme_dia=1 acorda_ameaca=1 acorda_noite=1");
    }

    #[test]
    fn raposa_nasce_em_grupo_na_taiga_com_variante_do_bioma() {
        use crate::mobs::Spawner;
        // Acha, na seed da arena, um centro cuja vizinhança de
        // spawn (anel 18..36) é toda taiga nevada e outro todo
        // faixa fria temperada.
        let variante_em = |x: i32, z: i32| {
            variante_do_local(
                crate::biome::biome_at(7, x, z),
                crate::biome::climate_at(7, x, z).temperature,
            )
        };
        let centro = |quer: Variante| {
            for cz in (-8192..=8192).step_by(64) {
                for cx in (-8192..=8192).step_by(64) {
                    if variante_em(cx, cz) != Some(quer) {
                        continue;
                    }
                    let anel = [(24, 0), (-24, 0), (0, 24), (0, -24),
                        (17, 17), (-17, 17), (17, -17), (-17, -17)];
                    if anel.iter().all(|&(dx, dz)| variante_em(cx + dx, cz + dz) == Some(quer)) {
                        return Some((cx, cz));
                    }
                }
            }
            None
        };
        for quer in [Variante::Neve, Variante::Vermelha] {
            let (cx, cz) = centro(quer).expect("taiga na seed 7");
            let mut world = World::new(7);
            for x in cx - 45..=cx + 45 {
                for z in cz - 45..=cz + 45 {
                    world.set_block_quiet(IVec3::new(x, 100, z), crate::block::GRASS);
                }
            }
            let player = Vec3::new(cx as f32 + 0.5, 101.0, cz as f32 + 0.5);
            let mut spawner = Spawner::new(99);
            let mut mobs: Vec<Mob> = Vec::new();
            for _ in 0..1200 {
                if let Some(mob) = spawner.tick_difficulty_passivos(
                    &world, &mobs, player, 0.5, 0.05, 0, true) {
                    mobs.push(mob);
                }
                if mobs.iter().filter(|m| m.kind == MobKind::Fox).count() >= 2 {
                    break;
                }
            }
            let foxes: Vec<_> = mobs.iter().filter(|m| m.kind == MobKind::Fox).collect();
            assert!(foxes.len() >= 2, "grupo de raposas nasceu: {}", foxes.len());
            assert!(foxes.iter().all(|m| m.fox_variant() == quer),
                "variante {quer:?} pelo bioma");
            assert!(foxes.iter().all(|m| m.health == HEALTH));
        }
        println!("RAPOSA_SPAWN_OK grupo_neve=1 grupo_vermelha=1 variante_bioma=2");
    }
}
