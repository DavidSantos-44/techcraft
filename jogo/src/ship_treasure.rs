//! Marcação e entrega sob demanda do tesouro do navio. Não substitui
//! tabelas faltantes nem os baús provisórios das ilhas existentes.
use crate::{
    block::is_chest,
    chunk::WORLD_HEIGHT,
    dimension::Dimension,
    item::{persistable_stack, ItemRegistry, ItemStack},
    math::IVec3,
    storage::{ChestState, CHEST_SLOTS},
    world::World,
};
use std::collections::HashMap;

pub const MAX_SHIP_TREASURES: usize = 512;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShipTreasure {
    pub at: IVec3,
    /// Vazio resolvido, saque já gerado, ou bloco destruído.
    pub resolved: bool,
}

impl ShipTreasure {
    pub fn valid(self) -> bool {
        (0..WORLD_HEIGHT).contains(&self.at.y)
            && (-30_000_000..=30_000_000).contains(&self.at.x)
            && (-30_000_000..=30_000_000).contains(&self.at.z)
    }

    pub fn for_marker(world: &World, marker: IVec3) -> Option<Self> {
        if world.dimension != Dimension::Final || marker.y <= 0 || marker.y >= WORLD_HEIGHT {
            return None;
        }
        let at = IVec3::new(marker.x, marker.y - 1, marker.z);
        let candidate = Self {
            at,
            resolved: false,
        };
        (candidate.valid()
            && world.get_block(marker).is_air()
            && world.is_resident(at)
            && is_chest(world.get_block(at)))
        .then_some(candidate)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Sem marcador: abertura normal do baú, sem nenhuma intervenção.
    NotRegistered,
    AlreadyResolved,
    /// A tabela não foi carregada, tem itens inválidos ou não coube.
    /// Não consome o marcador e não injeta fallback.
    Unavailable,
    Filled(usize),
}

pub fn roll_seed(seed: u64, at: IVec3) -> u64 {
    let mut k = seed
        ^ (at.x as u64).wrapping_mul(0x9e3779b97f4a7c15)
        ^ (at.z as u64).wrapping_mul(0xc2b2ae3d27d4eb4f)
        ^ (at.y as u64).wrapping_mul(0x94d049bb133111eb)
        ^ 0x656e645f74726561;
    k = (k ^ (k >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    k = (k ^ (k >> 27)).wrapping_mul(0x94d049bb133111eb);
    k ^ (k >> 31)
}

/// Abertura de uma metade já validada pela UI. Commit da pilha e do
/// registro juntos: não escreve parte de um loot nem apaga itens do jogador.
pub fn open_ship_treasure(
    world: &mut World,
    inventories: &mut HashMap<IVec3, ChestState>,
    at: IVec3,
    items: &ItemRegistry,
    roll: impl FnOnce(u64) -> Option<Vec<ItemStack>>,
) -> Outcome {
    let Some(record) = world.ship_treasures().iter().find(|v| v.at == at).copied() else {
        return Outcome::NotRegistered;
    };
    if record.resolved {
        return Outcome::AlreadyResolved;
    }
    if !world.is_resident(at) {
        return Outcome::Unavailable;
    }
    if !is_chest(world.get_block(at)) || inventories.get(&at).is_some_and(|ch| !ch.is_empty()) {
        world.resolve_ship_treasure(at);
        return Outcome::AlreadyResolved;
    }
    let Some(loot) = roll(roll_seed(world.seed, at)) else {
        return Outcome::Unavailable;
    };
    if loot.len() > CHEST_SLOTS || loot.iter().any(|&s| !persistable_stack(s, items)) {
        return Outcome::Unavailable;
    }
    let mut state = ChestState::new();
    let count = loot.len();
    // Espalha pelas 27 posições sem atropelar saques já sorteados.
    // Não promete a permutação aleatória do Minecraft.
    let seed = roll_seed(world.seed, at);
    let start = (seed % CHEST_SLOTS as u64) as usize;
    let step = [1, 2, 4, 5, 7, 8, 10, 11, 13][(seed >> 32) as usize % 9];
    for (i, stack) in loot.into_iter().enumerate() {
        state.slots[(start + i * step) % CHEST_SLOTS] = Some(stack);
    }
    inventories.insert(at, state);
    world.resolve_ship_treasure(at);
    Outcome::Filled(count)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        block::{AIR, CHEST, PURPUR_BLOCK},
        item::{ITEM_DIAMOND, ITEM_IRON_INGOT},
        save::{
            game_from_bytes, game_to_bytes_dimensions, save_version_of, SaveExtras,
            SAVE_VERSION_SHIP_TREASURE,
        },
    };

    const BASE: IVec3 = IVec3::new(15, 183, -1);
    const MARK: IVec3 = IVec3::new(15, 184, -1);

    fn arena() -> World {
        let mut world = World::new_dimension(23, Dimension::Final);
        world.set_block_quiet(BASE, CHEST);
        assert!(world.register_ship_treasure(MARK));
        assert!(!world.register_ship_treasure(MARK));
        world
    }

    fn bytes(world: &World, chests: &HashMap<IVec3, ChestState>) -> Vec<u8> {
        let w = SaveExtras {
            furnaces: &HashMap::new(),
            chests,
            button_timers: &HashMap::new(),
            enchanting: &HashMap::new(),
            anvils: &HashMap::new(),
            tech: None,
            village: None,
            endgame: None,
            structures: None,
            brewing: None,
            wither: None,
            beacons: None,
        };
        game_to_bytes_dimensions(23, world, None, &w, &[])
    }

    #[test]
    fn tesouro_navio_recusa_outro_bloco_e_recorte_sem_marcador() {
        let mut w = arena();
        let other = IVec3::new(BASE.x + 1, BASE.y, BASE.z);
        let above = other + IVec3::new(0, 1, 0);
        w.set_block_quiet(other, PURPUR_BLOCK);
        assert!(!w.register_ship_treasure(above));
        w.set_block_quiet(other, CHEST);
        w.set_block_quiet(above, PURPUR_BLOCK);
        assert!(!w.register_ship_treasure(above));
        assert_eq!(
            open_ship_treasure(
                &mut w,
                &mut HashMap::new(),
                other,
                &ItemRegistry::new(),
                |_| panic!("baú normal não sorteia tesouro")
            ),
            Outcome::NotRegistered
        );
    }

    #[test]
    fn tesouro_navio_falta_de_tabela_nao_consome_e_pilha_invalida_nao_escreve_parcial() {
        let mut w = arena();
        let mut c = HashMap::new();
        let items = ItemRegistry::new();
        assert_eq!(
            open_ship_treasure(&mut w, &mut c, BASE, &items, |_| None),
            Outcome::Unavailable
        );
        let a = ItemStack::new(&items, ITEM_DIAMOND, 2);
        let invalid = ItemStack { count: 0, ..a };
        assert_eq!(
            open_ship_treasure(&mut w, &mut c, BASE, &items, |_| Some(vec![a, invalid])),
            Outcome::Unavailable
        );
        assert!(c.is_empty());
        assert!(!w.ship_treasures()[0].resolved);
        assert_eq!(
            open_ship_treasure(&mut w, &mut c, BASE, &items, |_| Some(vec![])),
            Outcome::Filled(0)
        );
        assert!(w.ship_treasures()[0].resolved);
    }

    #[test]
    fn tesouro_navio_sorteia_uma_vez_e_save_v31_preserva_bau_esvaziado_e_moldura() {
        let mut w = arena();
        let mut chests = HashMap::new();
        let items = ItemRegistry::new();
        let f = crate::item_frame::ItemFrame::from_ship_marker(IVec3::new(12, 184, -1), 0);
        w.set_block_quiet(f.support(), PURPUR_BLOCK);
        assert!(w.register_ship_frame(f));
        let out = open_ship_treasure(&mut w, &mut chests, BASE, &items, |seed| {
            assert_eq!(seed, roll_seed(w_seed(), BASE));
            Some(vec![
                ItemStack::new(&items, ITEM_DIAMOND, 2),
                ItemStack::new(&items, ITEM_IRON_INGOT, 3),
            ])
        });
        assert_eq!(out, Outcome::Filled(2));
        assert_eq!(chests.get_mut(&BASE).unwrap().take_contents().len(), 2);
        let save = bytes(&w, &chests);
        assert_eq!(save_version_of(&save), Some(SAVE_VERSION_SHIP_TREASURE));
        let mut loaded = game_from_bytes(&save).unwrap();
        assert_eq!(loaded.world.item_frames(), &[f]);
        assert_eq!(
            loaded.world.ship_treasures(),
            &[ShipTreasure {
                at: BASE,
                resolved: true
            }]
        );
        assert_eq!(
            open_ship_treasure(
                &mut loaded.world,
                &mut loaded.chests,
                BASE,
                &items,
                |_| panic!("nunca sorteia de novo")
            ),
            Outcome::AlreadyResolved
        );
        assert!(loaded.chests[&BASE].is_empty());
    }

    fn w_seed() -> u64 {
        World::new_dimension(23, Dimension::Final).seed
    }

    #[test]
    fn tesouro_navio_quebrado_e_reposto_nao_hidrata_loot() {
        let mut w = arena();
        let items = ItemRegistry::new();
        w.set_block(BASE, AIR);
        assert!(w.ship_treasures()[0].resolved);
        w.set_block_quiet(BASE, CHEST);
        let mut saved = game_from_bytes(&bytes(&w, &HashMap::new())).unwrap();
        assert!(!saved.world.register_ship_treasure(MARK));
        assert_eq!(
            open_ship_treasure(
                &mut saved.world,
                &mut saved.chests,
                BASE,
                &items,
                |_| panic!("baú reposto não sorteia")
            ),
            Outcome::AlreadyResolved
        );
        assert!(saved.chests.is_empty());
    }
    #[test]
    fn tesouro_navio_save_exige_tag_unica_e_flag_canonica() {
        let w = arena();
        let bytes = bytes(&w, &HashMap::new());
        let found = bytes.windows(4).position(|v| v == b"SHP1").unwrap();
        // Marcador é a última seção quando não há opção de rio/offhand.
        let payload_end = bytes.len() - 4;
        assert_eq!(payload_end - found, 25);
        let rehash = |mut b: Vec<u8>| {
            let crc = crate::texpack::crc32(&b);
            b.extend_from_slice(&crc.to_le_bytes());
            b
        };
        let mut corrupt = bytes[..payload_end].to_vec();
        corrupt[payload_end - 1] = 9;
        assert!(game_from_bytes(&rehash(corrupt)).is_err());
        let mut repeated = bytes[..payload_end].to_vec();
        repeated.extend_from_slice(&bytes[found..payload_end]);
        assert!(game_from_bytes(&rehash(repeated)).is_err());
        assert!(game_from_bytes(&rehash(bytes[..found].to_vec())).is_err());
    }
}
