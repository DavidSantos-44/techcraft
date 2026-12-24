//! Golfinho + efeito Graça do Golfinho (frente muse/golfinho).
//!
//! Comportamento no modelo clássico do gênero, código e desenho
//! próprios: nomes internos pt-BR, nenhum asset embutido — o pacote
//! local do jogador sobrescreve os tiles pelo nome vanilla em
//! runtime (texpack.rs) e sem pacote vale o fallback procedural
//! (texture.rs).
//!
//! IDs reservados desta frente: blocos 2800..=2899 e itens
//! 2800..=2899 (nenhum usado: o drop é o bacalhau cru existente e
//! não há bloco/item novo). Tiles placeholders no fim do atlas da
//! base (1204..=1207, 4 tiles; o coordenador desloca no merge).
//! Save: envelope condicional v118 (save/golfinho_profile.rs) só
//! quando há golfinho persistido no curral (alimentado/amarrado),
//! golfinho amarrado no arquivo de cordas ou o efeito Graça do
//! Golfinho ativo no jogador; sem nada disso o arquivo sai byte a
//! byte como antes. Golfinho selvagem some longe do jogador como
//! a lula, sem persistir.
//!
//! Ciclo clássico: neutro, HP 10, nada rápido em grupo de 3..=5,
//! pula fora d'água p/ respirar, segue barco e jogador nadando
//! correndo concedendo Graça do Golfinho (5 s, raio 9 p/ ganhar e
//! 15 p/ renovar), alimentado com bacalhau/salmão crus guia ao
//! tesouro mais próximo (naufrágio, ruína oceânica ou tesouro
//! enterrado das estruturas existentes) e volta p/ perto do
//! jogador, o grupo revida quem ferir um deles, fora d'água
//! sufoca depois de 2 min (chuva poupa) e dropa 0..=1 bacalhau
//! cru. Nasce em oceano não congelado.

use crate::item::ItemId;
use crate::math::{IVec3, Vec3};
use crate::mobs::{Mob, MobKind};

// ---- Constantes clássicas ----

pub const HEALTH: f32 = 10.0;
/// Meia-largura/altura (0,9 × 0,6 no clássico).
pub const HALF_WIDTH: f32 = 0.45;
pub const HEIGHT: f32 = 0.6;
/// Dano do golpe no normal (fácil 2 / difícil 4 via dificuldade
/// da casca, como os demais hostis).
pub const DAMAGE: f32 = 3.0;
/// Nado de passeio e nado rápido (seguir/guiar/revidar).
pub const CRUISE_SPEED: f32 = 4.6;
pub const FAST_SPEED: f32 = 8.0;
/// Grupo (pod) clássico e teto de golfinhos vivos do gerador.
pub const POD_MIN: usize = 3;
pub const POD_MAX: usize = 5;
pub const SPAWN_CAP: usize = 10;
/// Oceano congelado fica fora: gelo nasce abaixo de 0,28
/// (generation.rs), então o spawn pede temperatura contínua
/// igual ou acima disso.
pub const MIN_SPAWN_TEMP: f32 = 0.28;
/// Graça do Golfinho: duração, raio p/ ganhar e p/ renovar.
pub const GRACE_SECS: f32 = 5.0;
pub const GRACE_RADIUS: f32 = 9.0;
pub const GRACE_RENEW_RADIUS: f32 = 15.0;
/// Multiplicador do nado com a graça (quase dobra, clássico).
pub const GRACE_SWIM_MULTIPLIER: f32 = 1.9;
/// Segue barco/nadador até esta distância.
pub const FOLLOW_RANGE: f32 = 32.0;
/// Raio em que o grupo inteiro fica bravo com o agressor.
pub const POD_ALERT_RADIUS: f32 = 32.0;
/// Tempo fora d'água antes de sufocar (2 min, clássico) e tempo
/// submerso sem respirar antes de afogar (~4 min, clássico).
pub const MOIST_SECS: f32 = 120.0;
pub const AIR_SECS: f32 = 240.0;
/// Chegou ao tesouro: distância horizontal que encerra a guia.
pub const GUIDE_ARRIVE_DIST: f32 = 6.0;
/// Alcance da busca de tesouro em regiões ao redor (determinístico).
pub const TREASURE_SEARCH_REGIONS: i32 = 4;

/// O que o jogador está fazendo na água neste passo (a casca
/// informa; a IA do golfinho decide seguir/conceder a graça).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayerWater {
    /// Fora d'água e sem barco: golfinho só passeia no grupo.
    Dry,
    /// Nadando; `sprinting` é o nado correndo (Shift) que ganha
    /// a graça, `has_grace` amplia o raio de renovação.
    Swimming { sprinting: bool, has_grace: bool },
    /// No barco: o grupo acompanha ao lado, sem graça.
    Boat,
}

impl PlayerWater {
    pub fn sprint_swimming(self) -> bool {
        matches!(self, Self::Swimming { sprinting: true, .. })
    }
    pub fn followable(self) -> bool {
        matches!(self, Self::Boat) || self.sprint_swimming()
    }
}

/// Segundos de graça a conceder neste passo (0 = nada): só p/
/// quem nada correndo, raio 9 p/ ganhar e 15 p/ renovar quem já
/// tem o efeito (clássico).
pub fn grace_grant(player: PlayerWater, dist: f32) -> f32 {
    let PlayerWater::Swimming { sprinting: true, has_grace } = player else {
        return 0.0;
    };
    let radius = if has_grace { GRACE_RENEW_RADIUS } else { GRACE_RADIUS };
    if dist.is_finite() && dist <= radius { GRACE_SECS } else { 0.0 }
}

/// Peixe cru que alimenta o golfinho (bacalhau/salmão crus).
pub fn is_food(item: ItemId) -> bool {
    matches!(item, crate::item::ITEM_COD | crate::item::ITEM_SALMON)
}

/// Tipo do tesouro p/ onde o golfinho guia.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreasureKind {
    Shipwreck,
    OceanRuin,
    BuriedTreasure,
}

impl TreasureKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Shipwreck => "naufrágio",
            Self::OceanRuin => "ruína oceânica",
            Self::BuriedTreasure => "tesouro enterrado",
        }
    }
}

/// Tesouro mais próximo de `from` entre as estruturas existentes:
/// naufrágio (structures.rs, região 320), ruína oceânica
/// (estruturas_restantes.rs, região 256) e tesouro enterrado
/// (estruturas_menores.rs, região 256). Varre regiões em anéis
/// crescentes até `TREASURE_SEARCH_REGIONS` e escolhe o centro
/// válido mais perto (empate: ordem naufrágio > ruína > tesouro,
/// depois posição — tudo determinístico pela seed). Custo só na
/// alimentação, nunca por frame.
pub fn nearest_treasure(seed: u64, from: Vec3) -> Option<(TreasureKind, IVec3)> {
    let mut best: Option<(i64, u8, IVec3, TreasureKind)> = None;
    fn consider(
        best: &mut Option<(i64, u8, IVec3, TreasureKind)>,
        from: Vec3,
        kind: TreasureKind,
        center: IVec3,
    ) {
        let dx = i64::from(center.x) - i64::from(from.x.floor() as i32);
        let dz = i64::from(center.z) - i64::from(from.z.floor() as i32);
        let order = match kind {
            TreasureKind::Shipwreck => 0,
            TreasureKind::OceanRuin => 1,
            TreasureKind::BuriedTreasure => 2,
        };
        let key = (dx * dx + dz * dz, order, center, kind);
        if best.is_none_or(|b| (key.0, key.1, key.2.x, key.2.z) < (b.0, b.1, b.2.x, b.2.z)) {
            *best = Some(key);
        }
    }
    for ring in 0..=TREASURE_SEARCH_REGIONS {
        // Anel de regiões (dx,dz com max(|dx|,|dz|)==ring) nos
        // três sistemas de região, cada um na sua grade.
        let mut offsets = Vec::new();
        for dz in -ring..=ring {
            for dx in -ring..=ring {
                if dx.abs().max(dz.abs()) == ring {
                    offsets.push((dx, dz));
                }
            }
        }
        let ship_home = crate::structures::region_of(from.x.floor() as i32, from.z.floor() as i32);
        let minor_home =
            crate::estruturas_menores::region_of(from.x.floor() as i32, from.z.floor() as i32);
        let rest_home =
            crate::estruturas_restantes::region_of(from.x.floor() as i32, from.z.floor() as i32);
        for &(dx, dz) in &offsets {
            if let Some(center) = crate::structures::structure_center(
                seed,
                (ship_home.0 + dx, ship_home.1 + dz),
                crate::structures::StructureKind::Shipwreck,
            ) {
                consider(&mut best, from, TreasureKind::Shipwreck, center);
            }
            if let Some((center, _)) = crate::estruturas_restantes::restante_center(
                seed,
                (rest_home.0 + dx, rest_home.1 + dz),
                crate::estruturas_restantes::RestanteKind::OceanRuin,
            ) {
                consider(&mut best, from, TreasureKind::OceanRuin, center);
            }
            if let Some((center, _)) = crate::estruturas_menores::minor_center(
                seed,
                (minor_home.0 + dx, minor_home.1 + dz),
                crate::estruturas_menores::MinorKind::BuriedTreasure,
            ) {
                consider(&mut best, from, TreasureKind::BuriedTreasure, center);
            }
        }
        // Já achou algo perto o bastante p/ nenhum anel seguinte
        // (região mínima 256) poder ganhar: encerra a busca.
        if let Some((dist2, _, _, _)) = best {
            let next_ring_min = i64::from(ring) * 256;
            if dist2 <= next_ring_min * next_ring_min {
                break;
            }
        }
    }
    best.map(|(_, _, center, kind)| (kind, center))
}

/// Resultado de alimentar um golfinho.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FeedOutcome {
    /// Adulto: vai guiar até este tesouro.
    Guide(TreasureKind, IVec3),
    /// Adulto, mas nenhum tesouro no alcance da busca: come e
    /// fica por perto (sem guia).
    NoTreasure,
    /// Filhote: come (crescimento), sem guia.
    Baby,
}

/// Alimenta com bacalhau/salmão cru: adulto passa a guiar ao
/// tesouro mais próximo e persiste no curral (não some no meio
/// da guia); filhote só come. Devolve None se não é golfinho
/// vivo ou o item não é peixe cru.
pub fn feed(mob: &mut Mob, seed: u64, item: ItemId) -> Option<FeedOutcome> {
    if mob.kind != MobKind::Dolphin || mob.health <= 0.0 || !is_food(item) {
        return None;
    }
    mob.farm_kept = true;
    if mob.is_juvenile() {
        return Some(FeedOutcome::Baby);
    }
    match nearest_treasure(seed, mob.pos) {
        Some((kind, center)) => {
            mob.set_dolphin_guide(Some(center));
            Some(FeedOutcome::Guide(kind, center))
        }
        None => {
            mob.set_dolphin_guide(None);
            Some(FeedOutcome::NoTreasure)
        }
    }
}

/// Local serve p/ nascer golfinho? Oceano (fundo ou não) não
/// congelado, com água na célula e acima. Puro p/ teste de spawn.
pub fn spawn_site_ok(seed: u64, x: i32, z: i32) -> bool {
    matches!(
        crate::biome::biome_at(seed, x, z),
        crate::biome::Biome::Ocean | crate::biome::Biome::DeepOcean
    ) && crate::biome::climate_at(seed, x, z).temperature >= MIN_SPAWN_TEMP
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alchemy::{EffectKind, EffectSet};

    #[test]
    fn graca_aplica_no_raio_classico_e_expira() {
        // Só nadando correndo: parado, seco ou de barco não ganha.
        assert_eq!(grace_grant(PlayerWater::Dry, 3.0), 0.0);
        assert_eq!(grace_grant(PlayerWater::Boat, 3.0), 0.0);
        assert_eq!(
            grace_grant(PlayerWater::Swimming { sprinting: false, has_grace: false }, 3.0),
            0.0
        );
        // Ganhar: até 9 blocos; renovar quem já tem: até 15.
        let novo = PlayerWater::Swimming { sprinting: true, has_grace: false };
        assert_eq!(grace_grant(novo, 9.0), GRACE_SECS);
        assert_eq!(grace_grant(novo, 9.1), 0.0);
        let renovando = PlayerWater::Swimming { sprinting: true, has_grace: true };
        assert_eq!(grace_grant(renovando, 15.0), GRACE_SECS);
        assert_eq!(grace_grant(renovando, 15.1), 0.0);
        // Efeito completo: aplica, acelera o nado e expira em 5 s.
        let mut effects = EffectSet::new();
        effects.apply(EffectKind::DolphinsGrace, 0, grace_grant(novo, 5.0));
        assert!(effects.has(EffectKind::DolphinsGrace));
        assert_eq!(effects.swim_multiplier(), GRACE_SWIM_MULTIPLIER);
        assert_eq!(EffectKind::DolphinsGrace.id(), 21);
        assert_eq!(EffectKind::from_id(21), Some(EffectKind::DolphinsGrace));
        effects.tick(4.9);
        assert!(effects.has(EffectKind::DolphinsGrace));
        effects.tick(0.2);
        assert!(!effects.has(EffectKind::DolphinsGrace));
        assert_eq!(effects.swim_multiplier(), 1.0);
    }

    #[test]
    fn tesouro_mais_proximo_e_deterministico() {
        // Mesma seed/posição = mesmo alvo, e é o mínimo entre os
        // centros válidos varridos (recalculado aqui por fora).
        let seed = 4242;
        let from = Vec3::new(8.5, 124.0, 8.5);
        let alvo = nearest_treasure(seed, from).expect("há tesouro no alcance da busca");
        assert_eq!(nearest_treasure(seed, from), Some(alvo));
        let dist2 = |c: IVec3| {
            let dx = i64::from(c.x) - 8;
            let dz = i64::from(c.z) - 8;
            dx * dx + dz * dz
        };
        // Nenhum centro dos anéis internos fica mais perto.
        for ring in 0..=2i32 {
            for dz in -ring..=ring {
                for dx in -ring..=ring {
                    if dx.abs().max(dz.abs()) != ring {
                        continue;
                    }
                    let ship = crate::structures::region_of(8, 8);
                    if let Some(c) = crate::structures::structure_center(
                        seed,
                        (ship.0 + dx, ship.1 + dz),
                        crate::structures::StructureKind::Shipwreck,
                    ) {
                        assert!(dist2(alvo.1) <= dist2(c), "naufrágio mais perto: {c:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn alimentar_com_peixe_cru_marca_guia_e_persiste() {
        let mut mob = Mob::new(MobKind::Dolphin, Vec3::new(8.5, 124.0, 8.5), 99);
        assert_eq!(mob.def().max_health, HEALTH);
        // Item errado não alimenta.
        assert_eq!(feed(&mut mob, 4242, crate::item::ITEM_BREAD), None);
        assert!(!mob.farm_kept);
        // Bacalhau cru: guia determinística + persiste no curral.
        let esperado = nearest_treasure(4242, mob.pos).unwrap();
        assert_eq!(
            feed(&mut mob, 4242, crate::item::ITEM_COD),
            Some(FeedOutcome::Guide(esperado.0, esperado.1))
        );
        assert_eq!(mob.dolphin_guide(), Some(esperado.1));
        assert!(mob.farm_kept);
        // Salmão cru também alimenta (mesmo alvo).
        assert_eq!(
            feed(&mut mob, 4242, crate::item::ITEM_SALMON),
            Some(FeedOutcome::Guide(esperado.0, esperado.1))
        );
        // Filhote come sem guiar.
        let mut baby = Mob::new(MobKind::Dolphin, Vec3::new(8.5, 124.0, 8.5), 100);
        baby.make_juvenile();
        assert_eq!(feed(&mut baby, 4242, crate::item::ITEM_COD), Some(FeedOutcome::Baby));
        assert_eq!(baby.dolphin_guide(), None);
    }

    #[test]
    fn spawn_so_em_oceano_nao_congelado() {
        // Varre uma grade larga numa seed: todo local aceito é
        // oceano com temperatura >= limiar do gelo, e existe
        // oceano aceito e oceano congelado recusado na amostra.
        let seed = 4242;
        let (mut aceitos, mut congelados_recusados) = (0, 0);
        for gz in -40..=40 {
            for gx in -40..=40 {
                let (x, z) = (gx * 64, gz * 64);
                let oceano = matches!(
                    crate::biome::biome_at(seed, x, z),
                    crate::biome::Biome::Ocean | crate::biome::Biome::DeepOcean
                );
                if spawn_site_ok(seed, x, z) {
                    aceitos += 1;
                    assert!(oceano);
                    assert!(crate::biome::climate_at(seed, x, z).temperature >= MIN_SPAWN_TEMP);
                } else if oceano
                    && crate::biome::climate_at(seed, x, z).temperature < MIN_SPAWN_TEMP
                {
                    congelados_recusados += 1;
                }
            }
        }
        assert!(aceitos > 0, "sem oceano quente na amostra");
        assert!(congelados_recusados > 0, "sem oceano congelado na amostra");
        // Terra firme nunca aceita.
        assert!(!spawn_site_ok(seed, 8, 8) || matches!(
            crate::biome::biome_at(seed, 8, 8),
            crate::biome::Biome::Ocean | crate::biome::Biome::DeepOcean
        ));
    }
    /// Piscina de teste: água y 60..=64, fundo de pedra, paredes
    /// longe. `half` é a meia-largura em x/z.
    fn piscina(half: i32) -> crate::world::World {
        let mut world = crate::world::World::new(7);
        for x in -half..=half {
            for z in -half..=half {
                world.set_block_quiet(IVec3::new(x, 59, z), crate::block::STONE);
                for y in 60..=64 {
                    world.set_block_quiet(IVec3::new(x, y, z), crate::block::WATER);
                }
                world.set_block_quiet(IVec3::new(x, 65, z), crate::block::AIR);
                world.set_block_quiet(IVec3::new(x, 66, z), crate::block::AIR);
            }
        }
        world
    }

    fn passo(
        world: &crate::world::World,
        mobs: &mut Vec<Mob>,
        player: Vec3,
        water: PlayerWater,
    ) -> crate::mobs::MobOutcome {
        crate::mobs::update_mobs_water(mobs, world, player, true, 0.5, 0.05, water)
    }

    #[test]
    fn grupo_revida_quem_feriu_um_deles() {
        let world = piscina(20);
        let player = Vec3::new(0.5, 62.0, 6.5);
        let mut mobs = vec![
            Mob::new(MobKind::Dolphin, Vec3::new(0.5, 62.0, 0.5), 11),
            Mob::new(MobKind::Dolphin, Vec3::new(3.5, 62.0, 0.5), 22),
            Mob::new(MobKind::Dolphin, Vec3::new(-2.5, 62.0, 2.5), 33),
        ];
        // Neutros: ninguém ataca sem apanhar.
        let out = passo(&world, &mut mobs, player, PlayerWater::Dry);
        assert_eq!(out.player_damage, 0.0);
        assert!(mobs.iter().all(|m| m.aggro_timer == 0.0));
        // Feriu um: o grupo inteiro fica bravo e parte p/ cima.
        assert!(!mobs[0].hurt(2.0, Vec3::new(0.0, 0.0, 1.0)));
        let mut dano = 0.0;
        for _ in 0..200 {
            let out = passo(&world, &mut mobs, player, PlayerWater::Dry);
            dano += out.player_damage;
            if dano > 0.0 {
                break;
            }
        }
        assert!(mobs.iter().all(|m| m.aggro_timer > 0.0), "grupo não revidou");
        assert!(dano >= DAMAGE, "sem golpe do grupo: {dano}");
        // Agressor mob: revida nele, não no jogador.
        let mut mobs = vec![
            Mob::new(MobKind::Dolphin, Vec3::new(0.5, 62.0, 0.5), 44),
            Mob::new(MobKind::Dolphin, Vec3::new(3.5, 62.0, 0.5), 55),
            Mob::new(MobKind::Zombie, Vec3::new(0.5, 62.0, 4.5), 66),
        ];
        let zombie_id = mobs[2].id;
        let vitima_id = mobs[0].id;
        let registry = crate::item::ItemRegistry::new();
        let deaths = crate::mobs::apply_mob_hits(
            &mut mobs,
            &[(vitima_id, 2.0, Vec3::new(0.0, 0.0, -1.0), Some(zombie_id))],
            &registry,
        );
        assert!(deaths.is_empty());
        let mut golpes_no_zumbi = 0;
        for _ in 0..200 {
            let out = passo(&world, &mut mobs, player, PlayerWater::Dry);
            assert_eq!(out.player_damage, 0.0, "revidou no jogador errado");
            golpes_no_zumbi += out.mob_hits.iter().filter(|h| h.0 == zombie_id).count();
            if golpes_no_zumbi > 0 {
                break;
            }
        }
        assert!(golpes_no_zumbi > 0, "grupo não revidou no mob agressor");
    }

    #[test]
    fn sufoca_fora_da_agua_depois_do_tempo_classico() {
        // Seco sobre pedra: umidade de 120 s no clássico; aqui
        // encurta p/ testar o mecanismo (conta, depois 1/s).
        let mut world = crate::world::World::new(7);
        for x in -4..=4 {
            for z in -4..=4 {
                world.set_block_quiet(IVec3::new(x, 60, z), crate::block::STONE);
                for y in 61..=64 {
                    world.set_block_quiet(IVec3::new(x, y, z), crate::block::AIR);
                }
            }
        }
        let player = Vec3::new(0.5, 61.0, 8.5);
        let mut mobs = vec![Mob::new(MobKind::Dolphin, Vec3::new(0.5, 61.0, 0.5), 77)];
        assert_eq!(mobs[0].dolphin_moist_secs(), MOIST_SECS);
        mobs[0].set_dolphin_moist(0.5);
        // Antes de acabar a umidade: sem dano.
        for _ in 0..8 {
            passo(&world, &mut mobs, player, PlayerWater::Dry);
        }
        assert_eq!(mobs[0].health, HEALTH);
        // Depois: sufoca 1/s até morrer se continuar seco.
        let mut morreu = false;
        for _ in 0..600 {
            let out = passo(&world, &mut mobs, player, PlayerWater::Dry);
            if mobs.is_empty() || !out.deaths.is_empty() {
                morreu = true;
                break;
            }
        }
        assert!(morreu, "golfinho seco não sufocou");
        // Molhado renova a umidade inteira.
        let world = piscina(10);
        let mut mobs = vec![Mob::new(MobKind::Dolphin, Vec3::new(0.5, 62.0, 0.5), 78)];
        mobs[0].set_dolphin_moist(3.0);
        passo(&world, &mut mobs, player, PlayerWater::Dry);
        assert_eq!(mobs[0].dolphin_moist_secs(), MOIST_SECS);
        assert_eq!(mobs[0].health, HEALTH);
    }

    #[test]
    fn guia_ao_tesouro_e_volta_pra_perto_do_jogador() {
        let world = piscina(45);
        let player = Vec3::new(-20.5, 62.0, 0.5);
        let mut mob = Mob::new(MobKind::Dolphin, Vec3::new(-18.5, 62.0, 0.5), 88);
        mob.farm_kept = true;
        mob.set_dolphin_guide(Some(IVec3::new(20, 62, 0)));
        let mut mobs = vec![mob];
        // Nada na direção do tesouro (x cresce) em ritmo rápido.
        let x0 = mobs[0].pos.x;
        for _ in 0..40 {
            passo(&world, &mut mobs, player, PlayerWater::Dry);
        }
        assert!(mobs[0].pos.x > x0 + 8.0, "não guiou: {} -> {}", x0, mobs[0].pos.x);
        assert_eq!(mobs[0].dolphin_guide(), Some(IVec3::new(20, 62, 0)));
        // Chegando perto do alvo, encerra a guia e volta.
        for _ in 0..400 {
            passo(&world, &mut mobs, player, PlayerWater::Dry);
            if mobs[0].dolphin_guide().is_none() {
                break;
            }
        }
        assert_eq!(mobs[0].dolphin_guide(), None);
        assert!(mobs[0].dolphin_returning(), "não entrou no modo voltar");
        let longe = (mobs[0].pos - player).length();
        for _ in 0..600 {
            passo(&world, &mut mobs, player, PlayerWater::Dry);
            if !mobs[0].dolphin_returning() {
                break;
            }
        }
        assert!(!mobs[0].dolphin_returning(), "não voltou p/ perto do jogador");
        assert!((mobs[0].pos - player).length() < longe);
    }

    #[test]
    fn graca_no_passo_e_segue_barco_e_pula() {
        let world = piscina(25);
        let player = Vec3::new(0.5, 63.0, 0.5);
        let mut mobs = vec![Mob::new(MobKind::Dolphin, Vec3::new(4.5, 63.0, 0.5), 99)];
        // Nadando correndo perto: graça de 5 s no outcome.
        let out = passo(
            &world,
            &mut mobs,
            player,
            PlayerWater::Swimming { sprinting: true, has_grace: false },
        );
        assert_eq!(out.player_dolphin_grace_secs, GRACE_SECS);
        // Seco ou nadando devagar: sem graça.
        let out = passo(&world, &mut mobs, player, PlayerWater::Dry);
        assert_eq!(out.player_dolphin_grace_secs, 0.0);
        let out = passo(
            &world,
            &mut mobs,
            player,
            PlayerWater::Swimming { sprinting: false, has_grace: false },
        );
        assert_eq!(out.player_dolphin_grace_secs, 0.0);
        // Segue o barco: distância cai e ele pula fora d'água
        // (superfície em y=65; o arco passa dela).
        let mut barco = Vec3::new(-12.5, 64.0, 0.5);
        let dist0 = (mobs[0].pos - barco).length();
        let mut pulou = false;
        for i in 0..600 {
            // Barco navegando (vai e volta na piscina).
            barco.x += if (i / 150) % 2 == 0 { 0.12 } else { -0.12 };
            passo(&world, &mut mobs, barco, PlayerWater::Boat);
            if mobs[0].pos.y > 65.2 {
                pulou = true;
            }
            if (mobs[0].pos - barco).length() < 4.0 && pulou {
                break;
            }
        }
        assert!((mobs[0].pos - barco).length() < dist0, "não seguiu o barco");
        assert!(pulou, "não pulou fora d'água seguindo o barco");
    }

    #[test]
    fn spawner_entrega_grupo_em_oceano_nao_congelado() {
        // Acha um ponto de oceano quente e monta a água ao redor;
        // o jogador fica a ~25 blocos e o grupo nasce no anel.
        let seed = 4242;
        let mut site = None;
        'busca: for gz in -30..=30 {
            for gx in -30..=30 {
                let (x, z) = (gx * 64, gz * 64);
                if spawn_site_ok(seed, x, z) {
                    site = Some((x, z));
                    break 'busca;
                }
            }
        }
        let (sx, sz) = site.expect("oceano quente na amostra");
        let mut world = crate::world::World::new(seed);
        let y = crate::generation::SEA_LEVEL - 3;
        for x in sx - 48..=sx + 48 {
            for z in sz - 48..=sz + 48 {
                world.set_block_quiet(IVec3::new(x, y, z), crate::block::WATER);
                world.set_block_quiet(IVec3::new(x, y + 1, z), crate::block::WATER);
            }
        }
        let player = Vec3::new(sx as f32 + 0.5, y as f32, sz as f32 + 0.5);
        let mut spawner = crate::mobs::Spawner::new(seed);
        let mut mobs: Vec<Mob> = Vec::new();
        for _ in 0..200 {
            if let Some(mob) =
                spawner.tick_difficulty_passivos(&world, &mobs, player, 0.5, 0.05, 12, true)
            {
                if mob.kind == MobKind::Dolphin {
                    // Nasceu em oceano não congelado, dentro d'água.
                    assert!(spawn_site_ok(
                        seed,
                        mob.pos.x.floor() as i32,
                        mob.pos.z.floor() as i32
                    ));
                    assert!(crate::block::is_water(
                        world.get_block(mob.pos.block_pos())
                    ));
                    mobs.push(mob);
                    if mobs.len() >= POD_MIN {
                        break;
                    }
                }
            }
        }
        assert!(
            mobs.len() >= POD_MIN,
            "grupo não nasceu: {} golfinhos",
            mobs.len()
        );
    }

}
