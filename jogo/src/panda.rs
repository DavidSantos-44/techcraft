//! Panda + bambu + andaime (frente muse/panda-bambu).
//!
//! Comportamento clássico aproximado (tempos/raios declarados,
//! não medidos no Java): panda HP20 neutro na selva, senta e
//! come bambu/bolo largado, personalidades por gene principal +
//! oculto (fraco/marrom recessivos), filhote espirra e às vezes
//! dropa bola de slime, reproduz com bambu só com bambu plantado
//! por perto, dropa 0–2 bambus. Bambu é planta alta que cresce
//! em terra/grama/podzol/terra grossa, quebra em cadeia e gera
//! em moitas na selva (com podzol embaixo, como na selva de
//! bambu clássica). Andaime sobe/desce por dentro, plataforma
//! em cima, extensão horizontal clássica aproximada (clicar na
//! lateral estende a ponte; clicar no topo empilha a torre),
//! distância de apoio 0–6 e quebra em cadeia sem apoio.
//!
//! IDs reservados 3400–3499: blocos 3400 broto, 3401 caule,
//! 3402 caule folhoso, 3403–3409 andaime (distância 0–6),
//! 3410 tábuas de bambu, 3411 mosaico, 3412 bloco de bambu,
//! 3413 podzol (não existia). Itens nos mesmos números onde há
//! item (3400 bambu, 3403 andaime, 3410–3413). Tiles novos só
//! no fim do atlas (1268–1280, 13 tiles; fauna infernal 1281–1292, atlas 1293).
use crate::block::{BlockId, DIRT, GRASS};
use crate::item::ItemId;
use crate::math::IVec3;
use crate::world::World;

// ---- Panda ----
pub const HEALTH: f32 = 20.0;
/// Panda fraco: metade da vida (clássico).
pub const WEAK_HEALTH: f32 = 10.0;
pub const HALF_WIDTH: f32 = 0.65;
pub const HEIGHT: f32 = 1.25;
pub const WALK_SPEED: f32 = 1.7;
pub const CHASE_SPEED: f32 = 3.6;
pub const FLEE_SPEED: f32 = 3.2;
/// Dano da mordida do agressivo (clássico normal).
pub const DAMAGE: f32 = 6.0;
pub const ATTACK_RANGE: f32 = 1.9;
pub const SPAWN_CAP: usize = 4;
/// Item largado que ele busca p/ sentar e comer.
pub const FOOD_SEEK_RANGE: f32 = 8.0;
pub const PICKUP_RANGE: f32 = 1.3;
pub const EAT_SECS: f32 = 3.0;
/// Reprodução clássica: pelo menos 8 bambus plantados num
/// raio de 5 blocos do panda alimentado.
pub const BREED_BAMBOO_NEAR: usize = 8;
pub const BREED_BAMBOO_RADIUS: i32 = 5;
/// Espirro do filhote: intervalo sorteado e chance de meleca.
pub const SNEEZE_MIN_SECS: f32 = 20.0;
pub const SNEEZE_MAX_SECS: f32 = 90.0;
pub const SNEEZE_SLIME_PERCENT: u64 = 14;
/// Fraco espirra bem mais (clássico aproximado).
pub const WEAK_SNEEZE_SLIME_PERCENT: u64 = 35;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Personalidade {
    Normal,
    Preguicoso,
    Brincalhao,
    Preocupado,
    Agressivo,
    Fraco,
    Marrom,
}

impl Personalidade {
    pub const ALL: [Self; 7] = [
        Self::Normal, Self::Preguicoso, Self::Brincalhao,
        Self::Preocupado, Self::Agressivo, Self::Fraco, Self::Marrom,
    ];
    pub fn nome(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Preguicoso => "preguiçoso",
            Self::Brincalhao => "brincalhão",
            Self::Preocupado => "preocupado",
            Self::Agressivo => "agressivo",
            Self::Fraco => "fraco",
            Self::Marrom => "marrom",
        }
    }
    /// Fraco/marrom só aparecem com os dois genes iguais.
    pub fn recessiva(self) -> bool {
        matches!(self, Self::Fraco | Self::Marrom)
    }
    pub fn to_u8(self) -> u8 {
        Self::ALL.iter().position(|&p| p == self).unwrap() as u8
    }
    pub fn from_u8(v: u8) -> Option<Self> {
        Self::ALL.get(v as usize).copied()
    }
}

/// Gene sorteado p/ panda selvagem (pesos aproximados do
/// clássico: normal é o mais comum; recessivos, raros).
pub fn gene_do_sorteio(roll: u64) -> Personalidade {
    match roll % 32 {
        0..=10 => Personalidade::Normal,
        11..=15 => Personalidade::Preguicoso,
        16..=20 => Personalidade::Preocupado,
        21..=24 => Personalidade::Brincalhao,
        25..=27 => Personalidade::Agressivo,
        28..=29 => Personalidade::Fraco,
        _ => Personalidade::Marrom,
    }
}

/// Personalidade visível dos dois genes: recessiva só com os
/// dois iguais; senão manda o principal (recessivo sozinho
/// aparece como normal).
pub fn fenotipo(principal: Personalidade, oculto: Personalidade) -> Personalidade {
    if principal.recessiva() {
        if principal == oculto { principal } else { Personalidade::Normal }
    } else {
        principal
    }
}

/// Genes do filhote: um gene sorteado de cada pai (principal
/// ou oculto), com mutação rara de um deles (aproximação do
/// clássico). `rolls` são três sorteios independentes.
pub fn genes_do_filhote(
    pai: (Personalidade, Personalidade),
    mae: (Personalidade, Personalidade),
    rolls: (u64, u64, u64),
) -> (Personalidade, Personalidade) {
    let mut principal = if rolls.0 % 2 == 0 { pai.0 } else { pai.1 };
    let mut oculto = if rolls.1 % 2 == 0 { mae.0 } else { mae.1 };
    if rolls.2 % 32 == 0 {
        principal = gene_do_sorteio(rolls.2 / 32);
    } else if rolls.2 % 32 == 1 {
        oculto = gene_do_sorteio(rolls.2 / 32);
    }
    (principal, oculto)
}

/// Comida que o panda pega do chão p/ sentar e comer.
pub fn eh_comida_largada(item: ItemId) -> bool {
    item == ITEM_BAMBU || item == crate::item::ITEM_CAKE
}

// ---- Bambu / andaime / podzol: IDs ----
pub const BROTO: BlockId = BlockId(3400);
pub const CAULE: BlockId = BlockId(3401);
pub const CAULE_FOLHOSO: BlockId = BlockId(3402);
pub const ANDAIME_FIRST: BlockId = BlockId(3403);
pub const ANDAIME_LAST: BlockId = BlockId(3409);
pub const TABUAS: BlockId = BlockId(3410);
pub const MOSAICO: BlockId = BlockId(3411);
pub const BLOCO_BAMBU: BlockId = BlockId(3412);
pub const PODZOL: BlockId = BlockId(3413);
pub const LAST: BlockId = PODZOL;

pub const ITEM_BAMBU: ItemId = ItemId(3400);
pub const ITEM_ANDAIME: ItemId = ItemId(3403);
pub const ITEM_TABUAS: ItemId = ItemId(3410);
pub const ITEM_MOSAICO: ItemId = ItemId(3411);
pub const ITEM_BLOCO_BAMBU: ItemId = ItemId(3412);
pub const ITEM_PODZOL: ItemId = ItemId(3413);

/// Altura máxima sorteada da coluna (clássico ~12–16).
pub const BAMBU_ALTURA_MAX: i32 = 16;

pub fn eh_bambu(id: BlockId) -> bool {
    matches!(id, BROTO | CAULE | CAULE_FOLHOSO)
}

/// Distância de apoio do andaime (0 = apoiado embaixo).
pub fn andaime_distancia(id: BlockId) -> Option<u8> {
    (ANDAIME_FIRST.0..=ANDAIME_LAST.0)
        .contains(&id.0)
        .then(|| (id.0 - ANDAIME_FIRST.0) as u8)
}
pub fn eh_andaime(id: BlockId) -> bool {
    andaime_distancia(id).is_some()
}
pub fn andaime_block(distancia: u8) -> BlockId {
    BlockId(ANDAIME_FIRST.0 + u16::from(distancia.min(6)))
}

/// Solo onde o bambu planta (clássico: terra, grama, podzol,
/// terra grossa e afins; aqui os que existem no mundo).
pub fn solo_de_bambu(id: BlockId) -> bool {
    matches!(id, DIRT | GRASS | PODZOL | crate::arqueologia::COARSE_DIRT)
}

pub fn pode_plantar_bambu(world: &World, pos: IVec3) -> bool {
    world.is_resident(pos)
        && world.get_block(pos).is_air()
        && solo_de_bambu(world.get_block(pos + IVec3::new(0, -1, 0)))
}

/// Altura da coluna de bambu que contém `pos` (0 se não for).
pub fn altura_coluna(world: &World, pos: IVec3) -> i32 {
    if !eh_bambu(world.get_block(pos)) {
        return 0;
    }
    let mut base = pos.y;
    while eh_bambu(world.get_block(IVec3::new(pos.x, base - 1, pos.z))) {
        base -= 1;
    }
    let mut top = pos.y;
    while eh_bambu(world.get_block(IVec3::new(pos.x, top + 1, pos.z))) {
        top += 1;
    }
    top - base + 1
}

/// Cresce um passo: broto vira caule; topo do caule ganha um
/// segmento novo (o antigo topo folhoso vira caule e o novo
/// nasce folhoso) até a altura máxima. Devolve células mudadas.
pub fn crescer_bambu(world: &mut World, pos: IVec3) -> Vec<IVec3> {
    let id = world.get_block(pos);
    if id == BROTO {
        if !solo_de_bambu(world.get_block(pos + IVec3::new(0, -1, 0))) {
            return Vec::new();
        }
        world.set_block(pos, CAULE_FOLHOSO);
        return vec![pos];
    }
    if !eh_bambu(id) {
        return Vec::new();
    }
    // Só o topo cresce.
    let above = pos + IVec3::new(0, 1, 0);
    if eh_bambu(world.get_block(above)) || !world.get_block(above).is_air() {
        return Vec::new();
    }
    if altura_coluna(world, pos) >= BAMBU_ALTURA_MAX {
        return Vec::new();
    }
    let mut changed = Vec::new();
    if id == CAULE_FOLHOSO {
        world.set_block(pos, CAULE);
        changed.push(pos);
    }
    world.set_block(above, CAULE_FOLHOSO);
    changed.push(above);
    changed
}

/// Bambus plantados num raio (reprodução do panda).
pub fn bambus_perto(world: &World, centro: IVec3, raio: i32) -> usize {
    let mut count = 0;
    for y in centro.y - 2..=centro.y + 4 {
        for z in centro.z - raio..=centro.z + raio {
            for x in centro.x - raio..=centro.x + raio {
                if eh_bambu(world.get_block(IVec3::new(x, y, z))) {
                    count += 1;
                }
            }
        }
    }
    count
}

/// Quebra em cadeia do bambu: remove a coluna acima de `editado`
/// que perdeu o apoio (solo ou bambu embaixo). Devolve as
/// células removidas (a casca dropa 1 bambu de cada).
pub fn quebrar_bambu_sem_apoio(world: &mut World, editado: IVec3) -> Vec<IVec3> {
    let mut removed = Vec::new();
    let mut at = editado + IVec3::new(0, 1, 0);
    loop {
        let id = world.get_block(at);
        if !eh_bambu(id) {
            break;
        }
        let below = world.get_block(at + IVec3::new(0, -1, 0));
        if solo_de_bambu(below) || eh_bambu(below) {
            break;
        }
        world.set_block(at, crate::block::AIR);
        removed.push(at);
        at = at + IVec3::new(0, 1, 0);
    }
    removed
}

// ---- Andaime: apoio, colocação e quebra em cadeia ----

fn apoio_embaixo(world: &World, pos: IVec3) -> bool {
    let below = pos + IVec3::new(0, -1, 0);
    let id = world.get_block(below);
    // Apoiado: sólido comum ou andaime (a torre se sustenta).
    eh_andaime(id) || (world.is_solid(below) && !eh_bambu(id))
}

/// Distância que um andaime novo teria em `pos` (None = sem
/// apoio: cairia). 0 com apoio embaixo; senão vizinho + 1 até 6.
pub fn andaime_distancia_em(world: &World, pos: IVec3) -> Option<u8> {
    if apoio_embaixo(world, pos) {
        return Some(0);
    }
    let mut best: Option<u8> = None;
    for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
        if let Some(d) = andaime_distancia(
            world.get_block(IVec3::new(pos.x + dx, pos.y, pos.z + dz)),
        ) {
            best = Some(best.map_or(d + 1, |b: u8| b.min(d + 1)));
        }
    }
    best.filter(|&d| d <= 6)
}

/// Alvo clássico aproximado da colocação do andaime:
/// - mirando andaime pelo topo: empilha em cima dele;
/// - mirando andaime pela lateral: estende a ponte nessa
///   direção, pulando os andaimes já colocados (até o limite
///   de distância 6);
/// - mirando outro bloco: célula da face, se tiver apoio.
/// Devolve (célula, distância) ou None (recusa sem consumir).
pub fn andaime_alvo(
    world: &World,
    hit: IVec3,
    normal: IVec3,
) -> Option<(IVec3, u8)> {
    let hit_id = world.get_block(hit);
    if eh_andaime(hit_id) && normal.y > 0 {
        // Torre: sobe a partir do andaime mirado, pulando os
        // que já estão empilhados (clássico).
        let mut at = hit + IVec3::new(0, 1, 0);
        while eh_andaime(world.get_block(at)) {
            at = at + IVec3::new(0, 1, 0);
        }
        if world.get_block(at).is_air() && world.is_resident(at) {
            return Some((at, 0));
        }
        return None;
    }
    if eh_andaime(hit_id) && normal.y == 0 {
        // Ponte: anda na direção da face até a primeira célula
        // livre; a distância dela decide se aguenta.
        let mut at = hit + normal;
        while eh_andaime(world.get_block(at)) {
            at = at + normal;
        }
        if !world.get_block(at).is_air() || !world.is_resident(at) {
            return None;
        }
        return andaime_distancia_em(world, at).map(|d| (at, d));
    }
    let at = hit + normal;
    if !world.get_block(at).is_air() || !world.is_resident(at) {
        return None;
    }
    andaime_distancia_em(world, at).map(|d| (at, d))
}

/// Reconcilia andaimes perto de uma edição: recalcula
/// distâncias (BFS a partir dos apoiados) e remove os que
/// ficaram sem apoio (quebra em cadeia). Varredura limitada
/// ao redor da edição. Devolve (mudadas, removidas).
pub fn reconciliar_andaimes(
    world: &mut World,
    editado: IVec3,
) -> (Vec<IVec3>, Vec<IVec3>) {
    use std::collections::{HashMap, VecDeque};
    // Coleta andaimes numa caixa ao redor da edição (a ponte
    // máxima tem 6 de vão; a torre, altura livre p/ cima).
    let mut cells: Vec<IVec3> = Vec::new();
    for y in editado.y - 2..=editado.y + 24 {
        for z in editado.z - 8..=editado.z + 8 {
            for x in editado.x - 8..=editado.x + 8 {
                let at = IVec3::new(x, y, z);
                if eh_andaime(world.get_block(at)) {
                    cells.push(at);
                }
            }
        }
    }
    if cells.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let set: std::collections::HashSet<IVec3> = cells.iter().copied().collect();
    let mut dist: HashMap<IVec3, u8> = HashMap::new();
    let mut queue: VecDeque<IVec3> = VecDeque::new();
    for &at in &cells {
        let below = at + IVec3::new(0, -1, 0);
        let below_id = world.get_block(below);
        // Apoiado em sólido comum ou em andaime fora da caixa
        // (torre alta continua sustentada pelo trecho de fora).
        if (world.is_solid(below) && !eh_andaime(below_id) && !eh_bambu(below_id))
            || (eh_andaime(below_id) && !set.contains(&below))
        {
            dist.insert(at, 0);
            queue.push_back(at);
        }
    }
    while let Some(at) = queue.pop_front() {
        let d = dist[&at];
        // Em cima de andaime apoiado também é distância 0.
        let above = at + IVec3::new(0, 1, 0);
        if set.contains(&above) && !dist.contains_key(&above) {
            dist.insert(above, 0);
            queue.push_back(above);
        }
        if d < 6 {
            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let next = IVec3::new(at.x + dx, at.y, at.z + dz);
                if set.contains(&next) && !dist.contains_key(&next) {
                    dist.insert(next, d + 1);
                    queue.push_back(next);
                }
            }
        }
    }
    let (mut changed, mut removed) = (Vec::new(), Vec::new());
    for at in cells {
        match dist.get(&at) {
            Some(&d) => {
                let want = andaime_block(d);
                if world.get_block(at) != want {
                    world.set_block(at, want);
                    changed.push(at);
                }
            }
            None => {
                world.set_block(at, crate::block::AIR);
                removed.push(at);
            }
        }
    }
    (changed, removed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::{AIR, GRASS, STONE};
    use crate::drops::DroppedItem;
    use crate::item::{ItemRegistry, ITEM_CAKE, ITEM_SLIME_BALL, ITEM_WHEAT};
    use crate::math::Vec3;
    use crate::mobs::{update_mobs_full, Mob, MobKind, MobOutcome};

    fn arena() -> World {
        let mut world = World::new(7);
        for x in -40..=40 {
            for z in -40..=40 {
                world.set_block_quiet(IVec3::new(x, 100, z), GRASS);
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
    fn panda_bambu_cresce_quebra_e_andaime_apoia() {
        let mut world = arena();
        // Planta em grama, terra, podzol; recusa pedra/ar.
        for (x, solo) in [(0, GRASS), (2, DIRT), (4, PODZOL),
            (6, crate::arqueologia::COARSE_DIRT)] {
            world.set_block_quiet(IVec3::new(x, 100, 0), solo);
            assert!(pode_plantar_bambu(&world, IVec3::new(x, 101, 0)), "solo {solo:?}");
        }
        world.set_block_quiet(IVec3::new(8, 100, 0), STONE);
        assert!(!pode_plantar_bambu(&world, IVec3::new(8, 101, 0)));
        // Broto -> caule folhoso -> coluna alta com topo folhoso.
        let base = IVec3::new(0, 101, 0);
        world.set_block(base, BROTO);
        assert_eq!(crescer_bambu(&mut world, base), vec![base]);
        assert_eq!(world.get_block(base), CAULE_FOLHOSO);
        let mut top = base;
        for _ in 0..20 {
            let changed = crescer_bambu(&mut world, top);
            if changed.is_empty() { break; }
            top = top + IVec3::new(0, 1, 0);
        }
        assert_eq!(altura_coluna(&world, base), BAMBU_ALTURA_MAX);
        assert_eq!(world.get_block(top), CAULE_FOLHOSO);
        assert_eq!(world.get_block(base), CAULE);
        // Quebra em cadeia: tirar a base derruba a coluna toda.
        world.set_block(base, AIR);
        let removed = quebrar_bambu_sem_apoio(&mut world, base);
        assert_eq!(removed.len() as i32, BAMBU_ALTURA_MAX - 1);
        assert_eq!(altura_coluna(&world, top), 0);
        // Andaime: torre pelo topo, ponte pela lateral até 6,
        // sétimo vão recusa, e sem apoio quebra em cadeia.
        let pe = IVec3::new(10, 101, 0);
        let (at, d) = andaime_alvo(&world, IVec3::new(10, 100, 0),
            IVec3::new(0, 1, 0)).unwrap();
        assert_eq!((at, d), (pe, 0));
        world.set_block(pe, andaime_block(d));
        let (at, d) = andaime_alvo(&world, pe, IVec3::new(0, 1, 0)).unwrap();
        assert_eq!(at, pe + IVec3::new(0, 1, 0));
        world.set_block(at, andaime_block(d));
        // Ponte a partir do topo da torre (y=102), 6 vãos.
        let topo = pe + IVec3::new(0, 1, 0);
        for i in 1..=6 {
            let (at, d) = andaime_alvo(&world, topo, IVec3::new(1, 0, 0))
                .unwrap_or_else(|| panic!("vão {i} devia caber"));
            assert_eq!(at, topo + IVec3::new(i, 0, 0));
            assert_eq!(d, i as u8);
            world.set_block(at, andaime_block(d));
        }
        assert!(andaime_alvo(&world, topo, IVec3::new(1, 0, 0)).is_none(),
            "sétimo vão sem apoio recusa");
        // Tirar o pé da torre: tudo cai em cadeia.
        world.set_block(pe, AIR);
        let (_changed, removed) = reconciliar_andaimes(&mut world, pe);
        assert_eq!(removed.len(), 7, "topo + 6 da ponte caem");
        assert!(!eh_andaime(world.get_block(topo)));
        println!("PANDA_BAMBU_OK solos=4 altura={BAMBU_ALTURA_MAX} cadeia=1 ponte6=1 queda=7");
    }

    #[test]
    fn panda_genes_personalidades_e_drop() {
        use Personalidade::*;
        // Recessivo só com os dois genes iguais.
        assert_eq!(fenotipo(Marrom, Marrom), Marrom);
        assert_eq!(fenotipo(Marrom, Normal), Normal);
        assert_eq!(fenotipo(Fraco, Fraco), Fraco);
        assert_eq!(fenotipo(Agressivo, Marrom), Agressivo);
        // Filhote de dois portadores de marrom pode nascer marrom.
        let mut viu_marrom = false;
        for a in 0..8u64 {
            for b in 0..8u64 {
                let (p, o) = genes_do_filhote(
                    (Normal, Marrom), (Normal, Marrom), (a, b, 7));
                viu_marrom |= fenotipo(p, o) == Marrom;
            }
        }
        assert!(viu_marrom);
        // HP/drop: adulto 20 (fraco 10), dropa 0–2 bambus.
        let registry = ItemRegistry::new();
        let (mut viu_bambu, mut viu_vazio) = (false, false);
        for seed in 1..=200u64 {
            let mut panda = Mob::new(MobKind::Panda, Vec3::ZERO, seed);
            let esperado = if panda.panda_personalidade() == Fraco {
                WEAK_HEALTH
            } else {
                HEALTH
            };
            assert_eq!(panda.health, esperado);
            let (stacks, _xp) = panda.death_loot_all(&registry);
            if stacks.is_empty() { viu_vazio = true; }
            for stack in stacks {
                assert_eq!(stack.item, ITEM_BAMBU);
                assert!(stack.count <= 2);
                viu_bambu = true;
            }
        }
        assert!(viu_bambu && viu_vazio);
        // Todas as personalidades nascem do sorteio de genes.
        let mut vistas = [false; 7];
        for roll in 0..64u64 {
            vistas[gene_do_sorteio(roll).to_u8() as usize] = true;
            vistas[fenotipo(gene_do_sorteio(roll),
                gene_do_sorteio(roll + 100)).to_u8() as usize] = true;
        }
        assert!(vistas.iter().all(|&v| v), "7 personalidades: {vistas:?}");
        println!("PANDA_GENES_OK recessivo=1 filhote_marrom=1 drop_bambu=1 hp20_10=1");
    }

    #[test]
    fn panda_senta_e_come_bambu_e_bolo_largados() {
        for comida in [ITEM_BAMBU, ITEM_CAKE] {
            let world = arena();
            let mut panda = Mob::new(MobKind::Panda, Vec3::new(0.5, 101.0, 0.5), 41);
            panda.set_panda_genes(Personalidade::Normal, Personalidade::Normal);
            panda.health = 10.0;
            let mut mobs = vec![panda];
            let registry = ItemRegistry::new();
            let mut drop = DroppedItem::new(
                crate::item::ItemStack::new(&registry, comida, 1),
                Vec3::new(4.5, 101.2, 0.5), Vec3::ZERO);
            drop.pickup_delay = 0.0;
            let mut ground = vec![drop];
            let (mut sentou, mut comeu) = (false, false);
            for _ in 0..600 {
                step(&world, &mut mobs, Vec3::new(30.5, 101.0, 0.5), &mut ground);
                sentou |= mobs[0].panda_sitting();
                if ground.is_empty() && mobs[0].panda_held().is_none()
                    && mobs[0].health > 10.0 {
                    comeu = true;
                    break;
                }
            }
            assert!(sentou, "sentou p/ comer {comida:?}");
            assert!(comeu, "comeu e se curou {comida:?}");
        }
        // Trigo largado não interessa.
        let world = arena();
        let mut panda = Mob::new(MobKind::Panda, Vec3::new(0.5, 101.0, 0.5), 43);
        panda.set_panda_genes(Personalidade::Normal, Personalidade::Normal);
        let mut mobs = vec![panda];
        let registry = ItemRegistry::new();
        let mut drop = DroppedItem::new(
            crate::item::ItemStack::new(&registry, ITEM_WHEAT, 1),
            Vec3::new(2.5, 101.2, 0.5), Vec3::ZERO);
        drop.pickup_delay = 0.0;
        let mut ground = vec![drop];
        for _ in 0..100 {
            step(&world, &mut mobs, Vec3::new(30.5, 101.0, 0.5), &mut ground);
        }
        assert_eq!(ground.len(), 1, "trigo ficou no chão");
        println!("PANDA_COME_OK bambu=1 bolo=1 senta=1 trigo_nao=1");
    }

    #[test]
    fn panda_agressivo_revida_e_outros_fogem() {
        let world = arena();
        // Agressivo ferido persegue e morde o jogador.
        let mut panda = Mob::new(MobKind::Panda, Vec3::new(0.5, 101.0, 0.5), 51);
        panda.set_panda_genes(Personalidade::Agressivo, Personalidade::Normal);
        panda.hurt(2.0, Vec3::new(1.0, 0.0, 0.0));
        let mut mobs = vec![panda];
        let mut ground = Vec::new();
        let mut dano = 0.0;
        for _ in 0..300 {
            dano += step(&world, &mut mobs, Vec3::new(6.5, 101.0, 0.5), &mut ground)
                .player_damage;
            if dano > 0.0 { break; }
        }
        assert!(dano >= DAMAGE, "agressivo revidou: {dano}");
        // Normal ferido foge, não morde; neutro sem dano idem.
        for (genes, ferido) in [
            ((Personalidade::Normal, Personalidade::Normal), true),
            ((Personalidade::Agressivo, Personalidade::Normal), false),
        ] {
            let mut panda = Mob::new(MobKind::Panda, Vec3::new(0.5, 101.0, 0.5), 53);
            panda.set_panda_genes(genes.0, genes.1);
            if ferido {
                panda.hurt(2.0, Vec3::new(1.0, 0.0, 0.0));
            }
            let mut mobs = vec![panda];
            let mut dano = 0.0;
            for _ in 0..200 {
                dano += step(&world, &mut mobs, Vec3::new(3.5, 101.0, 0.5),
                    &mut ground).player_damage;
            }
            assert_eq!(dano, 0.0, "sem revide (ferido={ferido})");
            if ferido {
                assert!(mobs[0].pos.x < 0.0, "fugiu do agressor: x={}", mobs[0].pos.x);
            }
        }
        println!("PANDA_AGGRO_OK agressivo_revida=1 normal_foge=1 neutro=1");
    }

    #[test]
    fn panda_reproduz_com_bambu_perto_de_bambu() {
        let mut world = arena();
        // Sem bambu plantado perto: recusado, sem consumir.
        let mut a = Mob::new(MobKind::Panda, Vec3::new(0.5, 101.0, 0.5), 61);
        let mut b = Mob::new(MobKind::Panda, Vec3::new(2.5, 101.0, 0.5), 63);
        assert!(crate::breeding::accepts_food(MobKind::Panda, ITEM_BAMBU));
        assert!(!crate::breeding::feed_in_world(&mut a, ITEM_BAMBU, 0, &world));
        // Moita de bambu ao lado (8+ segmentos no raio).
        for (x, z) in [(-2, -2), (-2, 2), (4, -2), (4, 2)] {
            for y in 101..=103 {
                world.set_block_quiet(IVec3::new(x, y, z),
                    if y == 103 { CAULE_FOLHOSO } else { CAULE });
            }
        }
        assert!(bambus_perto(&world, IVec3::new(0, 101, 0),
            BREED_BAMBOO_RADIUS) >= BREED_BAMBOO_NEAR);
        a.set_panda_genes(Personalidade::Normal, Personalidade::Marrom);
        b.set_panda_genes(Personalidade::Normal, Personalidade::Marrom);
        assert!(crate::breeding::feed_in_world(&mut a, ITEM_BAMBU, 0, &world));
        assert!(crate::breeding::feed_in_world(&mut b, ITEM_BAMBU, 0, &world));
        let mut mobs = vec![a, b];
        let mut births = 0;
        for now in (0..1200u64).step_by(20) {
            births += crate::breeding::tick(&mut mobs, &world, now);
            // Aproxima o par (o cortejo anda na casca).
            if mobs.len() >= 2 {
                mobs[1].pos = mobs[0].pos + Vec3::new(1.0, 0.0, 0.0);
            }
            if births > 0 { break; }
        }
        assert_eq!(births, 1, "nasceu filhote");
        let baby = mobs.iter().find(|m| m.is_juvenile()).unwrap();
        assert_eq!(baby.kind, MobKind::Panda);
        println!("PANDA_REPRODUZ_OK sem_bambu_recusa=1 com_moita_nasce=1");
    }

    #[test]
    fn panda_filhote_espirra_e_dropa_meleca() {
        let world = arena();
        let mut viu_meleca = false;
        for seed in 1..=40u64 {
            let mut baby = Mob::new(MobKind::Panda, Vec3::new(0.5, 101.0, 0.5), seed);
            baby.make_juvenile();
            baby.set_panda_sneeze_left(0.01);
            let mut mobs = vec![baby];
            let mut ground = Vec::new();
            for _ in 0..20 {
                step(&world, &mut mobs, Vec3::new(30.5, 101.0, 0.5), &mut ground);
                if ground.iter().any(|d| d.stack.item == ITEM_SLIME_BALL) {
                    viu_meleca = true;
                }
            }
            if viu_meleca { break; }
        }
        assert!(viu_meleca, "espirro às vezes dropa bola de slime");
        println!("PANDA_ESPIRRO_OK meleca=1");
    }

    #[test]
    fn andaime_sobe_desce_e_plataforma() {
        use crate::physics::Player;
        let mut world = arena();
        // Torre de 3 andaimes sobre a grama.
        for y in 101..=103 {
            world.set_block_quiet(IVec3::new(0, y, 0), andaime_block(0));
        }
        // Dentro da torre, pulo sobe atravessando as plataformas.
        let mut player = Player::new(Vec3::new(0.5, 101.0, 0.5));
        for _ in 0..200 {
            player.update(&world, Vec3::ZERO, true, false, 0.05);
            if player.pos.y > 104.0 { break; }
        }
        assert!(player.pos.y > 104.0, "subiu a torre: y={}", player.pos.y);
        // Em cima, a plataforma segura (não cai através).
        let mut player = Player::new(Vec3::new(0.5, 106.0, 0.5));
        for _ in 0..100 {
            player.update(&world, Vec3::ZERO, false, false, 0.05);
        }
        assert!((player.pos.y - 104.0).abs() < 0.01,
            "plataforma segura no topo: y={}", player.pos.y);
        assert!(player.on_ground);
        // Control (down/agachar) desce por dentro até o chão.
        player.sneaking = true;
        for _ in 0..300 {
            player.update(&world, Vec3::ZERO, false, true, 0.05);
            if player.pos.y <= 101.01 { break; }
        }
        assert!(player.pos.y <= 101.01, "desceu por dentro: y={}", player.pos.y);
        println!("ANDAIME_FISICA_OK sobe=1 plataforma=1 desce_control=1");
    }

    #[test]
    fn panda_nasce_na_selva_e_bambu_gera_na_selva() {
        use crate::mobs::Spawner;
        // Centro cuja vizinhança de spawn é toda selva.
        let centro = (|| {
            for cz in (-12288..=12288).step_by(48) {
                for cx in (-12288..=12288).step_by(48) {
                    if crate::biome::biome_at(7, cx, cz) != crate::biome::Biome::Jungle {
                        continue;
                    }
                    let anel = [(24, 0), (-24, 0), (0, 24), (0, -24),
                        (17, 17), (-17, 17), (17, -17), (-17, -17)];
                    if anel.iter().all(|&(dx, dz)| {
                        crate::biome::biome_at(7, cx + dx, cz + dz)
                            == crate::biome::Biome::Jungle
                    }) {
                        return Some((cx, cz));
                    }
                }
            }
            None
        })().expect("selva na seed 7");
        let (cx, cz) = centro;
        let mut world = World::new(7);
        for x in cx - 45..=cx + 45 {
            for z in cz - 45..=cz + 45 {
                world.set_block_quiet(IVec3::new(x, 100, z), GRASS);
            }
        }
        let player = Vec3::new(cx as f32 + 0.5, 101.0, cz as f32 + 0.5);
        let mut viu = false;
        for seed in 1..=40u64 {
            let mut spawner = Spawner::new(seed);
            let mut mobs: Vec<Mob> = Vec::new();
            for _ in 0..400 {
                if let Some(mob) = spawner.tick_difficulty_passivos(
                    &world, &mobs, player, 0.5, 0.05, 0, true) {
                    mobs.push(mob);
                }
            }
            let pandas: Vec<_> = mobs.iter()
                .filter(|m| m.kind == MobKind::Panda).collect();
            assert!(pandas.len() <= SPAWN_CAP);
            viu |= !pandas.is_empty();
            if viu { break; }
        }
        assert!(viu, "panda nasceu na selva");
        // Geração: chunk de selva tem moita de bambu com podzol.
        let mut viu_bambu = false;
        let mut viu_podzol = false;
        'outer: for cz2 in -40..40 {
            for cx2 in -40..40 {
                if crate::biome::biome_at(7, cx2 * 16 + 8, cz2 * 16 + 8)
                    != crate::biome::Biome::Jungle {
                    continue;
                }
                let chunk = crate::generation::generate_chunk(
                    7, crate::chunk::ChunkPos::new(cx2, cz2));
                for y in 0..crate::chunk::WORLD_HEIGHT {
                    for z in 0..16 {
                        for x in 0..16 {
                            let id = chunk.get(x, y, z);
                            viu_bambu |= eh_bambu(id);
                            viu_podzol |= id == PODZOL;
                        }
                    }
                }
                if viu_bambu && viu_podzol { break 'outer; }
            }
        }
        assert!(viu_bambu, "bambu gerou na selva");
        assert!(viu_podzol, "podzol gerou na selva");
        println!("PANDA_SPAWN_OK selva=1 bambu_geracao=1 podzol=1");
    }
}
