//! Tartaruga marinha + capacete de tartaruga + poção do mestre
//! tartaruga (frente muse/tartaruga-capacete).
//!
//! Comportamento no modelo clássico do gênero, código e desenho
//! próprios: nomes internos pt-BR, nenhum asset embutido — o pacote
//! local do jogador sobrescreve os tiles pelos nomes vanilla em
//! runtime (texpack.rs) e sem pacote vale o fallback procedural
//! (texture.rs).
//!
//! IDs reservados desta frente: blocos 2600..=2612, itens
//! 2600..=2609. Tiles placeholders no fim do atlas da base
//! (1193..=1203, 11 tiles; o coordenador desloca no merge).
//! Save: envelope condicional v116 (save/tartaruga_profile.rs) só
//! quando há tartaruga no curral, item novo ou ovo/alga colocado;
//! sem nada disso o arquivo sai byte a byte como antes.
//!
//! Ciclo clássico: adulta nada e passeia na praia natal; reproduz
//! com alga marinha; a fêmea grávida volta à praia onde nasceu,
//! cava na areia e bota 1..=4 ovos (bloco com quantidade e estágio
//! de rachadura); ovo eclode à noite virando filhote; filhote
//! cresce (alga acelera) e ao virar adulto dropa 1 escama; adulta
//! dropa 0..=2 algas e, raro, 1 ovo. Capacete de 5 escamas:
//! armadura 2, durabilidade 275, aceita enfeite, reparo com
//! escama e concede respiração aquática de 10 s renovada fora
//! d'água (dentro, o efeito conta até acabar). Poção do mestre
//! tartaruga: poção estranha + capacete no suporte, lentidão +
//! resistência (ver alchemy.rs).

use crate::block::{BlockId, SAND};
use crate::item::{ItemId, ItemRegistry, ItemStack};
use crate::math::{IVec3, Vec3};
use crate::mobs::{Mob, MobKind};
use crate::world::World;

// ---- IDs (faixas reservadas 2600..=2699) ----

/// Bloco do ovo: 2600 + (quantidade-1)*3 + estágio (0..=2).
pub const EGG_FIRST: BlockId = BlockId(2600);
pub const EGG_LAST: BlockId = BlockId(2611);
/// Alga marinha (planta aquática, item colocável).
pub const SEAGRASS: BlockId = BlockId(2612);
pub const LAST: BlockId = SEAGRASS;

pub const ITEM_SCUTE: ItemId = ItemId(2600);
pub const ITEM_HELMET: ItemId = ItemId(2601);
pub const ITEM_EGG: ItemId = ItemId(2602);
pub const ITEM_SEAGRASS: ItemId = ItemId(2603);
/// Poção do mestre tartaruga: 2604 + variante*2 + arremessável
/// (variante 0 base, 1 longa, 2 forte) — ver alchemy.rs.
pub const ITEM_POTION_FIRST: ItemId = ItemId(2604);
pub const ITEM_POTION_LAST: ItemId = ItemId(2609);

pub fn is_new_item(item: ItemId) -> bool {
    (ITEM_SCUTE.0..=ITEM_POTION_LAST.0).contains(&item.0)
}
pub fn is_new_block(id: BlockId) -> bool {
    (EGG_FIRST.0..=LAST.0).contains(&id.0)
}

// ---- Constantes clássicas ----

pub const HEALTH: f32 = 30.0;
/// Meia-largura/altura da adulta (1,2 × 0,4 no clássico).
pub const HALF_WIDTH: f32 = 0.6;
pub const HEIGHT: f32 = 0.4;
/// Filhote é bem menor que o filhote genérico (0,36 × 0,12).
pub const BABY_SCALE: f32 = 0.3;
/// Velocidades contidas: lenta em terra, mais rápida nadando.
pub const LAND_SPEED: f32 = 0.9;
pub const SWIM_SPEED: f32 = 2.2;
/// Teto de tartarugas vivas do gerador de praia.
pub const SPAWN_CAP: usize = 5;
/// Praia quente: bioma praia com temperatura contínua mínima.
pub const WARM_BEACH_TEMP: f32 = 0.5;
/// Capacete: pontos de armadura e durabilidade clássicos.
pub const HELMET_POINTS: u8 = 2;
pub const HELMET_DURABILITY: u16 = 275;
/// Respiração aquática concedida pelo capacete fora d'água.
pub const HELMET_BREATH_SECS: f32 = 10.0;
/// Chance do ovo raro no drop da adulta (morta pelo jogador).
pub const RARE_EGG_PERCENT: u64 = 5;

// ---- Ovo: quantidade × estágio ----

/// (quantidade 1..=4, estágio 0..=2) do bloco de ovo, se for ovo.
pub fn egg_state(id: BlockId) -> Option<(u8, u8)> {
    if !(EGG_FIRST.0..=EGG_LAST.0).contains(&id.0) {
        return None;
    }
    let n = id.0 - EGG_FIRST.0;
    Some(((n / 3) as u8 + 1, (n % 3) as u8))
}

pub fn egg_block(count: u8, stage: u8) -> BlockId {
    debug_assert!((1..=4).contains(&count) && stage <= 2);
    BlockId(EGG_FIRST.0 + (count.clamp(1, 4) as u16 - 1) * 3 + stage.min(2) as u16)
}

pub fn is_egg(id: BlockId) -> bool {
    egg_state(id).is_some()
}

/// Ovo só assenta sobre areia (clássico; areia vermelha não existe
/// como bloco próprio nesta base).
pub fn egg_supported(world: &World, pos: IVec3) -> bool {
    world.get_block(IVec3::new(pos.x, pos.y - 1, pos.z)) == SAND
}

/// Alga só dentro d'água, sobre fundo sólido.
pub fn seagrass_supported(world: &World, pos: IVec3) -> bool {
    crate::block::is_water(world.get_block(pos))
        && world.is_solid(IVec3::new(pos.x, pos.y - 1, pos.z))
}

/// Um passo de eclosão num ovo conhecido. `roll` é o sorteio do
/// random tick; devolve true se o bloco mudou (estágio ou eclosão).
/// Estágio avança devagar de dia e rápido à noite; a eclosão final
/// só acontece à noite, como no clássico. Filhotes nascem com a
/// praia natal = posição do ovo e já persistidos no curral.
pub fn egg_step(
    world: &mut World,
    mobs: &mut Vec<Mob>,
    pos: IVec3,
    is_night: bool,
    roll: u64,
    now: u64,
) -> bool {
    let Some((count, stage)) = egg_state(world.get_block(pos)) else {
        return false;
    };
    if !world.is_resident(pos) || !egg_supported(world, pos) {
        return false;
    }
    if stage < 2 {
        // Noite: 1/8 por toque; dia: 1/128 (quase só racha à noite).
        let hit = if is_night { roll % 8 == 0 } else { roll % 128 == 0 };
        if !hit {
            return false;
        }
        world.set_block(pos, egg_block(count, stage + 1));
        return true;
    }
    if !is_night || roll % 4 != 0 {
        return false;
    }
    // Eclode: um filhote por ovo do bloco, todos na mesma célula
    // (o clássico espalha na célula do ovo e eles se separam).
    world.set_block(pos, crate::block::AIR);
    let spare = crate::farm_save::CAP
        .saturating_sub(mobs.iter().filter(|m| m.farm_kept).count());
    for i in 0..u32::from(count).min(spare as u32) {
        let mut id = crate::eggs::hatch_roll(
            (pos.x as u64) << 32 ^ (pos.z as u64 & 0xffff_ffff) ^ ((pos.y as u64) << 8),
            now.wrapping_add(u64::from(i) + 1),
        ) | (1 << 63)
            | 1;
        while mobs.iter().any(|m| m.id == id) {
            id = id.wrapping_add(2) | (1 << 63);
        }
        let at = Vec3::new(pos.x as f32 + 0.5, pos.y as f32, pos.z as f32 + 0.5);
        let mut baby = Mob::new(MobKind::Turtle, at, id);
        baby.id = id;
        baby.farm_kept = true;
        baby.breeding = crate::breeding::AnimalAge::Juvenile {
            until: now.saturating_add(crate::breeding::GROW_TICKS),
        };
        baby.set_turtle_home(pos);
        mobs.push(baby);
    }
    true
}

/// Random tick dos ovos ao redor do jogador, no mesmo ritmo e
/// raio da agricultura (128 tentativas a cada 0,2 s na casca).
/// Devolve as posições alteradas para remesh.
pub fn tick_eggs(
    world: &mut World,
    mobs: &mut Vec<Mob>,
    center: IVec3,
    attempts: usize,
    is_night: bool,
    now: u64,
    rng: &mut crate::farming::FarmRng,
) -> Vec<IVec3> {
    let mut changed = Vec::new();
    for _ in 0..attempts {
        let pos = IVec3::new(
            center.x + (rng.next() % 33) as i32 - 16,
            center.y + (rng.next() % 13) as i32 - 6,
            center.z + (rng.next() % 33) as i32 - 16,
        );
        if is_egg(world.get_block(pos)) && egg_step(world, mobs, pos, is_night, rng.next(), now) {
            changed.push(pos);
        }
    }
    changed
}

// ---- Praia natal / postura ----

/// Célula de postura válida: ar sobre areia, residente.
pub fn lay_cell(world: &World, pos: IVec3) -> bool {
    world.is_resident(pos)
        && world.get_block(pos).is_air()
        && egg_supported(world, pos)
}

/// Procura onde botar perto da praia natal: a própria célula de
/// casa e anéis ao redor (determinístico, sem sorteio). Devolve a
/// primeira célula livre sobre areia.
pub fn lay_spot(world: &World, home: IVec3) -> Option<IVec3> {
    for r in 0..=3i32 {
        for dz in -r..=r {
            for dx in -r..=r {
                if dx.abs().max(dz.abs()) != r {
                    continue;
                }
                for dy in [0, 1, -1, 2, -2] {
                    let pos = IVec3::new(home.x + dx, home.y + dy, home.z + dz);
                    if lay_cell(world, pos) {
                        return Some(pos);
                    }
                }
            }
        }
    }
    None
}

/// Quantidade de ovos da postura (1..=4, clássico) pelo sorteio.
pub fn lay_count(roll: u64) -> u8 {
    1 + (roll % 4) as u8
}

// ---- Capacete ----

/// Renova a respiração aquática de 10 s se o capacete está vestido
/// e a cabeça fora d'água. `EffectSet::apply` só estende, então
/// poção mais longa nunca é encurtada pelo capacete. Devolve true
/// se o efeito está garantido neste passo.
pub fn helmet_breath(state: &mut crate::survival::SurvivalState, head_in_water: bool) -> bool {
    if head_in_water
        || state.armor[0].is_none_or(|s| s.item != ITEM_HELMET || s.count == 0)
    {
        return false;
    }
    state.effects.apply(
        crate::alchemy::EffectKind::WaterBreathing,
        0,
        HELMET_BREATH_SECS,
    );
    true
}

/// Filhote de tartaruga cujo crescimento vence neste relógio do
/// curral: a casca dropa a escama quando ele virar adulto no passo.
pub fn growth_due(mob: &Mob, now: u64) -> bool {
    mob.kind == MobKind::Turtle
        && matches!(
            mob.breeding,
            crate::breeding::AnimalAge::Juvenile { until } if until <= now
        )
}

/// Escama que cai quando o filhote vira adulto (1, clássico).
pub fn growth_scute(registry: &ItemRegistry) -> ItemStack {
    ItemStack::new(registry, ITEM_SCUTE, 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::AIR;

    fn praia() -> (World, IVec3) {
        let mut world = World::new(777);
        let sand = IVec3::new(8, 100, 8);
        world.set_block(sand, SAND);
        (world, IVec3::new(8, 101, 8))
    }

    #[test]
    fn ids_e_estados_do_ovo() {
        for count in 1..=4u8 {
            for stage in 0..=2u8 {
                assert_eq!(egg_state(egg_block(count, stage)), Some((count, stage)));
            }
        }
        assert_eq!(egg_block(1, 0), BlockId(2600));
        assert_eq!(egg_block(4, 2), BlockId(2611));
        assert_eq!(egg_state(SEAGRASS), None);
        assert!(is_new_item(ITEM_SCUTE) && is_new_item(ITEM_POTION_LAST));
        assert!(!is_new_item(ItemId(2610)));
        assert_eq!(lay_count(0), 1);
        assert_eq!(lay_count(3), 4);
    }

    #[test]
    fn ovo_eclode_a_noite_e_filhote_nasce_na_praia() {
        let (mut world, pos) = praia();
        world.set_block(pos, egg_block(3, 2));
        let mut mobs = Vec::new();
        // De dia não eclode nem com sorteio favorável.
        assert!(!egg_step(&mut world, &mut mobs, pos, false, 0, 100));
        assert_eq!(world.get_block(pos), egg_block(3, 2));
        // À noite, sorteio desfavorável espera; favorável eclode.
        assert!(!egg_step(&mut world, &mut mobs, pos, true, 1, 100));
        assert!(egg_step(&mut world, &mut mobs, pos, true, 0, 100));
        assert_eq!(world.get_block(pos), AIR);
        assert_eq!(mobs.len(), 3);
        for baby in &mobs {
            assert_eq!(baby.kind, MobKind::Turtle);
            assert!(baby.is_juvenile() && baby.farm_kept);
            assert_eq!(baby.turtle_home(), Some(pos));
            assert_eq!(baby.pos, Vec3::new(8.5, 101.0, 8.5));
        }
        // IDs distintos.
        let mut ids: Vec<u64> = mobs.iter().map(|m| m.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), 3);
    }

    #[test]
    fn ovo_racha_mais_rapido_a_noite() {
        let (mut world, pos) = praia();
        world.set_block(pos, egg_block(2, 0));
        let mut mobs = Vec::new();
        // roll=8: múltiplo de 8 (noite avança), não de 128 (dia não).
        assert!(!egg_step(&mut world, &mut mobs, pos, false, 8, 0));
        assert!(egg_step(&mut world, &mut mobs, pos, true, 8, 0));
        assert_eq!(world.get_block(pos), egg_block(2, 1));
        // Sem areia embaixo não avança.
        world.set_block(IVec3::new(8, 100, 8), crate::block::STONE);
        assert!(!egg_step(&mut world, &mut mobs, pos, true, 0, 0));
    }

    #[test]
    fn postura_procura_areia_perto_de_casa() {
        let (mut world, pos) = praia();
        assert_eq!(lay_spot(&world, pos), Some(pos));
        // Casa ocupada: acha a areia vizinha.
        world.set_block(pos, egg_block(1, 0));
        world.set_block(IVec3::new(9, 100, 8), SAND);
        assert_eq!(lay_spot(&world, pos), Some(IVec3::new(9, 101, 8)));
        // Sem areia nenhuma: nada.
        let (mut vazia, pos2) = praia();
        vazia.set_block(IVec3::new(8, 100, 8), crate::block::STONE);
        assert_eq!(lay_spot(&vazia, pos2), None);
    }

    #[test]
    fn capacete_renova_respiracao_fora_da_agua() {
        use crate::alchemy::EffectKind;
        let registry = ItemRegistry::new();
        let mut state = crate::survival::SurvivalState::new();
        // Sem capacete: nada.
        assert!(!helmet_breath(&mut state, false));
        state.armor[0] = Some(ItemStack::new(&registry, ITEM_HELMET, 1));
        assert!(helmet_breath(&mut state, false));
        let e = state.effects.get(EffectKind::WaterBreathing).unwrap();
        assert_eq!((e.amplifier, e.remaining), (0, HELMET_BREATH_SECS));
        // Dentro d'água não renova: o efeito conta até acabar.
        state.effects.tick(4.0);
        assert!(!helmet_breath(&mut state, true));
        assert_eq!(
            state.effects.get(EffectKind::WaterBreathing).unwrap().remaining,
            6.0
        );
        // Poção longa não é encurtada pelo capacete.
        state.effects.apply(EffectKind::WaterBreathing, 0, 180.0);
        assert!(helmet_breath(&mut state, false));
        assert_eq!(
            state.effects.get(EffectKind::WaterBreathing).unwrap().remaining,
            180.0
        );
        // Def do capacete: armadura 2, durabilidade 275, slot cabeça.
        let def = registry.get(ITEM_HELMET).unwrap();
        let armor = def.armor.unwrap();
        assert_eq!(armor.slot, crate::item::ArmorSlot::Helmet);
        assert_eq!(armor.points, HELMET_POINTS);
        assert_eq!(armor.max_durability, HELMET_DURABILITY);
    }

    #[test]
    fn receita_capacete_cinco_escamas() {
        let recipes = crate::crafting::recipes();
        let e = Some(ITEM_SCUTE);
        let grid = [e, e, e, e, None, e, None, None, None];
        let hit = crate::crafting::find_recipe(&recipes, &grid, 3, 3)
            .expect("desenho clássico casa");
        assert_eq!(hit.output, ITEM_HELMET);
        assert_eq!(hit.output_count, 1);
        // Quatro escamas não fazem capacete.
        let curta = [e, e, e, e, None, None, None, None, None];
        assert!(crate::crafting::find_recipe(&recipes, &curta, 3, 3)
            .is_none_or(|r| r.output != ITEM_HELMET));
        // Enfeite aceita e reparo é com escama.
        assert!(crate::ferraria::is_trimmable_item(ITEM_HELMET));
        let registry = ItemRegistry::new();
        let stack = ItemStack::new(&registry, ITEM_HELMET, 1);
        assert_eq!(crate::enchant::repair_material(stack, &registry), Some(ITEM_SCUTE));
    }

    #[test]
    fn reproduz_com_alga_e_femea_bota_na_praia_natal() {
        let (world, home) = praia();
        let mut mobs = vec![
            Mob::new(MobKind::Turtle, Vec3::new(8.5, 101.0, 8.5), 11),
            Mob::new(MobKind::Turtle, Vec3::new(9.5, 101.0, 8.5), 22),
        ];
        for mob in &mut mobs {
            mob.farm_kept = true;
            mob.set_turtle_home(home);
            assert!(crate::breeding::feed(mob, ITEM_SEAGRASS, 0));
        }
        // Cortejo fecha sem filhote direto: uma fica grávida.
        for now in 0..=crate::breeding::COURTSHIP_TICKS {
            crate::breeding::advance(&mut mobs, &world, now, true);
        }
                assert_eq!(mobs.len(), 2, "sem filhote na hora");
        assert_eq!(mobs.iter().filter(|m| m.turtle_pregnant()).count(), 1);
        // Grávida já em casa, em terra: cava ~2 s e bota 1..=4.
        let player = Vec3::new(8.5, 101.0, 20.5);
        let mut eggs = Vec::new();
        for _ in 0..80 {
            let out = crate::mobs::update_mobs(&mut mobs, &world, player, true, 0.5, 0.1);
            eggs.extend(out.turtle_eggs);
            if !eggs.is_empty() {
                break;
            }
        }
                assert_eq!(eggs.len(), 1);
        assert_eq!(eggs[0].0, home);
        assert!((1..=4).contains(&eggs[0].1));
        assert!(mobs.iter().all(|m| !m.turtle_pregnant()));
    }

    #[test]
    fn filhote_cresce_e_escama_cai() {
        let (mut world, pos) = praia();
        world.set_block(pos, egg_block(1, 2));
        let mut mobs = Vec::new();
        assert!(egg_step(&mut world, &mut mobs, pos, true, 0, 100));
        let baby = &mut mobs[0];
        assert!(baby.is_juvenile());
        assert!(!growth_due(baby, 100));
        // Alga acelera o crescimento do filhote.
        let antes = match baby.breeding {
            crate::breeding::AnimalAge::Juvenile { until } => until,
            _ => panic!("filhote"),
        };
        assert!(crate::breeding::feed(baby, ITEM_SEAGRASS, 100));
        let depois = match baby.breeding {
            crate::breeding::AnimalAge::Juvenile { until } => until,
            _ => panic!("filhote"),
        };
        assert!(depois < antes);
        // No vencimento, a casca dropa exatamente 1 escama.
        assert!(growth_due(baby, depois));
        let registry = ItemRegistry::new();
        let scute = growth_scute(&registry);
        assert_eq!((scute.item, scute.count), (ITEM_SCUTE, 1));
    }

    #[test]
    fn pocao_do_mestre_tartaruga_preparo_e_efeitos() {
        use crate::alchemy::{
            brew_step, potion_spec, EffectKind, PotionKind, PotionSpec, PotionVariant,
        };
        let awkward = PotionSpec {
            kind: PotionKind::Awkward,
            variant: PotionVariant::Base,
            splash: false,
        }
        .item_id();
        let base = brew_step(awkward, ITEM_HELMET).expect("estranha + capacete");
        assert_eq!(base, ITEM_POTION_FIRST);
        let spec = potion_spec(base).unwrap();
        assert_eq!(spec.kind, PotionKind::MestreTartaruga);
        // Lentidão IV + resistência III por 20 s.
        assert_eq!(
            spec.effects(),
            [
                (EffectKind::Slowness, 3, 20.0),
                (EffectKind::Resistance, 2, 20.0)
            ]
        );
        // Longa dobra o tempo; forte sobe os níveis; pólvora arremessa.
        let longa = brew_step(base, crate::item::ITEM_REDSTONE).unwrap();
        assert_eq!(potion_spec(longa).unwrap().effects()[0].2, 40.0);
        let forte = brew_step(base, crate::item::ITEM_GLOWSTONE_DUST).unwrap();
        assert_eq!(
            potion_spec(forte).unwrap().effects(),
            [
                (EffectKind::Slowness, 5, 20.0),
                (EffectKind::Resistance, 3, 20.0)
            ]
        );
        let splash = brew_step(base, crate::item::ITEM_GUNPOWDER).unwrap();
        assert_eq!(splash, ItemId(ITEM_POTION_FIRST.0 + 1));
        assert_eq!(potion_spec(splash).unwrap().effects()[0].2, 15.0);
        // Beber aplica os dois efeitos no jogador.
        let mut state = crate::survival::SurvivalState::new();
        crate::alchemy::apply_potion_to_player(&mut state, spec, 1.0);
        assert_eq!(state.effects.get(EffectKind::Slowness).unwrap().amplifier, 3);
        assert_eq!(state.effects.get(EffectKind::Resistance).unwrap().amplifier, 2);
    }
}
