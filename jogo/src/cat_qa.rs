//! Entidade de gato para testes de interação; sem registro em mundos comuns.
#[path = "cat_qa/visual.rs"]
pub mod visual;

use std::num::{NonZeroU32, NonZeroU64};

use crate::item::{Inventory, ITEM_COD, ITEM_SALMON};
use crate::math::{Aabb, IVec3, Vec3};
use crate::survival::GameMode;
use crate::world::World;

const HALF_WIDTH: f32 = 0.30;
const HEIGHT: f32 = 0.70;
const HEALTH: u8 = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pet {
    pub owner: NonZeroU64,
    pub ordered_sit: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cat {
    id: NonZeroU32,
    pos: Vec3,
    health: u8,
    pet: Option<Pet>,
}

impl Cat {
    /// Colocação de bancada em célula sobre piso: não usa o gerador
    /// normal, carrega chunks ou desloca o gato até achar uma posição.
    pub fn spawn(world: &World, id: NonZeroU32, p: IVec3) -> Option<Self> {
        if !world.is_resident(p) || p.y == 0 {
            return None;
        }
        let support = IVec3::new(p.x, p.y - 1, p.z);
        if !crate::block::is_full_cube(world.get_block(support))
            || !world.is_solid(support)
            || crate::block::is_fluid(world.get_block(p))
        {
            return None;
        }
        let pos = Vec3::new(p.x as f32 + 0.5, p.y as f32, p.z as f32 + 0.5);
        let cat = Self {
            id,
            pos,
            health: HEALTH,
            pet: None,
        };
        (!crate::vehicle::blocked(world, cat.bounds(), true)).then_some(cat)
    }

    pub fn id(&self) -> NonZeroU32 {
        self.id
    }
    pub fn pos(&self) -> Vec3 {
        self.pos
    }
    pub fn health(&self) -> u8 {
        self.health
    }
    #[cfg(all(feature = "render", feature = "qa-cat-arena"))]
    pub(crate) fn restore_qa_pet(&mut self, pet: Option<Pet>) {
        self.pet = pet;
    }
    pub fn pet(&self) -> Option<Pet> {
        self.pet
    }
    pub fn alive(&self) -> bool {
        self.health > 0
    }
    pub fn bounds(&self) -> Aabb {
        crate::vehicle::body(self.pos, HALF_WIDTH, HEIGHT)
    }

    pub fn hurt(&mut self, points: u8) {
        self.health = self.health.saturating_sub(points);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CatUse {
    Ignored,
    FailedTaming,
    Tamed(NonZeroU32),
    OrderedSit(bool),
}

#[derive(Clone, Copy, Debug)]
pub struct PlayerUse {
    pub player: NonZeroU64,
    pub mode: GameMode,
    pub eye: Vec3,
    pub direction: Vec3,
    pub reach: f32,
}

/// Use em um gato visível, com uma rolagem uniforme 0..3 fornecida pelo
/// chamador. Só bacalhau e salmão crus domesticam; cura,
/// reprodução, tintura e mão secundária não entram nesta bancada.
pub fn use_cat(
    world: &World,
    cats: &mut [Cat],
    inventory: &mut Inventory,
    input: PlayerUse,
    roll_three: impl FnOnce() -> u8,
) -> CatUse {
    let Some(id) = crate::vehicle::target(
        world,
        input.eye,
        input.direction,
        input.reach,
        cats.iter()
            .filter(|cat| cat.alive())
            .map(|cat| (cat.id.get(), cat.pos, cat.bounds())),
    ) else {
        return CatUse::Ignored;
    };
    let Some(cat) = cats
        .iter_mut()
        .find(|cat| cat.id.get() == id && cat.alive())
    else {
        return CatUse::Ignored;
    };
    let Some(&held) = inventory.slots.get(inventory.selected) else {
        return CatUse::Ignored;
    };
    if let Some(pet) = &mut cat.pet {
        if input.player != pet.owner || held.is_some() {
            return CatUse::Ignored;
        }
        pet.ordered_sit = !pet.ordered_sit;
        return CatUse::OrderedSit(pet.ordered_sit);
    }
    if !held.is_some_and(|item| matches!(item.item, ITEM_COD | ITEM_SALMON) && item.count > 0) {
        return CatUse::Ignored;
    }
    let roll = roll_three();
    if roll >= 3 || !input.mode.is_creative() && !inventory.consume_from(inventory.selected, 1) {
        return CatUse::Ignored;
    }
    if roll != 0 {
        return CatUse::FailedTaming;
    }
    cat.pet = Some(Pet {
        owner: input.player,
        ordered_sit: true,
    });
    CatUse::Tamed(cat.id())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        block::{STONE, WATER},
        chunk::{Chunk, ChunkPos},
        item::{ItemRegistry, ItemStack, ITEM_COOKED_COD, ITEM_COOKED_SALMON, ITEM_WHEAT},
    };

    const POS: IVec3 = IVec3::new(8, 81, 8);
    fn id(n: u32) -> NonZeroU32 {
        NonZeroU32::new(n).unwrap()
    }
    fn owner(n: u64) -> NonZeroU64 {
        NonZeroU64::new(n).unwrap()
    }

    fn scene() -> (World, [Cat; 1], Inventory, PlayerUse) {
        let mut world = World::new(7);
        world.insert_chunk(Chunk::new(ChunkPos::new(0, 0)));
        world.set_block_quiet(IVec3::new(POS.x, POS.y - 1, POS.z), STONE);
        let cat = Cat::spawn(&world, id(1), POS).unwrap();
        let input = PlayerUse {
            player: owner(1),
            mode: GameMode::Survival,
            eye: Vec3::new(8.5, 81.55, 6.0),
            direction: Vec3::new(0.0, 0.0, 1.0),
            reach: 3.0,
        };
        let mut inventory = Inventory::new();
        inventory.slots[0] = Some(ItemStack::new(&ItemRegistry::new(), ITEM_COD, 3));
        (world, [cat], inventory, input)
    }

    #[test]
    fn cat_qa_entidade_usa_dimensoes_e_piso_e_recusa_celula_invalida() {
        let (mut w, c, _, _) = scene();
        let b = c[0].bounds();
        let d = b.max - b.min;
        assert!((d.x - 0.6).abs() < 1e-5 && (d.y - 0.7).abs() < 1e-5 && (d.z - 0.6).abs() < 1e-5);
        assert_eq!(c[0].health(), 10);
        for block in [STONE, WATER] {
            w.set_block_quiet(POS, block);
            assert!(Cat::spawn(&w, id(2), POS).is_none());
        }
        assert!(Cat::spawn(&w, id(2), IVec3::new(32, 81, 8)).is_none());
        assert_eq!(w.chunk_count(), 1);
    }

    #[test]
    fn cat_qa_duas_falhas_e_um_acerto_consumem_um_peixe_por_tentativa() {
        let (w, mut c, mut inv, input) = scene();
        for (roll, count) in [(1, 2), (2, 1)] {
            assert_eq!(
                use_cat(&w, &mut c, &mut inv, input, || roll),
                CatUse::FailedTaming
            );
            assert_eq!(inv.count_item(ITEM_COD), count);
            assert_eq!(c[0].pet(), None);
        }
        assert_eq!(
            use_cat(&w, &mut c, &mut inv, input, || 0),
            CatUse::Tamed(id(1))
        );
        assert_eq!(inv.slots[0], None);
        assert_eq!(
            c[0].pet(),
            Some(Pet {
                owner: input.player,
                ordered_sit: true
            })
        );
    }

    #[test]
    fn cat_qa_salmao_cru_e_bacalhau_tem_as_mesmas_tres_chances() {
        let (w, cats, inventory, input) = scene();
        let items = ItemRegistry::new();
        for roll in 0..3 {
            let mut c = cats;
            let mut inv = inventory.clone();
            inv.slots[0] = Some(ItemStack::new(&items, ITEM_SALMON, 3));
            let mut from_cod = cats;
            let mut cod = inventory.clone();
            let a = use_cat(&w, &mut c, &mut inv, input, || roll);
            let b = use_cat(&w, &mut from_cod, &mut cod, input, || roll);
            assert_eq!((a, c), (b, from_cod));
            assert_eq!(inv.count_item(ITEM_SALMON), 2);
            assert_eq!(cod.count_item(ITEM_COD), 2);
        }
    }

    #[test]
    fn cat_qa_criativo_preserva_pilha_e_so_dono_alterna_sentado() {
        let (w, mut c, mut inv, mut input) = scene();
        input.mode = GameMode::Creative;
        assert_eq!(
            use_cat(&w, &mut c, &mut inv, input, || 0),
            CatUse::Tamed(id(1))
        );
        assert_eq!(inv.count_item(ITEM_COD), 3);
        inv.set_selected(1);
        let mut intruder = input;
        intruder.player = owner(2);
        assert_eq!(
            use_cat(&w, &mut c, &mut inv, intruder, || panic!(
                "sorteio indevido"
            )),
            CatUse::Ignored
        );
        for seated in [false, true] {
            assert_eq!(
                use_cat(&w, &mut c, &mut inv, input, || panic!("sorteio indevido")),
                CatUse::OrderedSit(seated)
            );
        }
        assert_eq!(inv.count_item(ITEM_COD), 3);
    }

    #[test]
    fn cat_qa_parede_mira_fora_de_alcance_e_morto_nao_consumem() {
        let (mut w, mut c, mut inv, input) = scene();
        let short = PlayerUse {
            reach: 1.0,
            ..input
        };
        let off = PlayerUse {
            direction: Vec3::new(-1.0, 0.0, 0.0),
            ..input
        };
        for request in [short, off] {
            assert_eq!(
                use_cat(&w, &mut c, &mut inv, request, || panic!("fora da mira")),
                CatUse::Ignored
            );
        }
        let wall = IVec3::new(8, 81, 7);
        w.set_block_quiet(wall, STONE);
        assert_eq!(
            use_cat(&w, &mut c, &mut inv, input, || panic!("obstruído")),
            CatUse::Ignored
        );
        w.set_block_quiet(wall, crate::block::AIR);
        c[0].hurt(10);
        assert_eq!(
            use_cat(&w, &mut c, &mut inv, input, || panic!("morto")),
            CatUse::Ignored
        );
        assert_eq!(inv.count_item(ITEM_COD), 3);
    }

    #[test]
    fn cat_qa_cozido_trigo_e_sorteio_invalido_nao_domesticam() {
        let (w, mut c, mut inv, input) = scene();
        let items = ItemRegistry::new();
        for item in [ITEM_COOKED_COD, ITEM_COOKED_SALMON, ITEM_WHEAT] {
            inv.slots[0] = Some(ItemStack::new(&items, item, 2));
            assert_eq!(
                use_cat(&w, &mut c, &mut inv, input, || panic!("comida inválida")),
                CatUse::Ignored
            );
            assert_eq!(inv.count_item(item), 2);
        }
        inv.slots[0] = Some(ItemStack::new(&items, ITEM_COD, 2));
        assert_eq!(use_cat(&w, &mut c, &mut inv, input, || 3), CatUse::Ignored);
        assert_eq!(inv.count_item(ITEM_COD), 2);
        assert!(c[0].pet().is_none());
    }
}

/// Percepção do objetivo de mergulho do Java. O App ainda não chama esta
/// bancada. O consumidor deve encerrar o mergulho e limpar o alvo
/// quando retornar true; não equivale à fase de fuga contínua antiga.
#[derive(Clone, Copy, Debug, Default)]
pub struct PhantomCatScan {
    next_search: u64,
    scared: bool,
}

impl PhantomCatScan {
    /// Chamado apenas na continuação de um mergulho com alvo válido.
    /// Cada gato vivo na caixa inflada chia uma vez por busca, mesmo
    /// atrás de uma parede ou quando não é domesticado.
    pub fn blocks_swoop(
        &mut self,
        tick: u64,
        phantom: Aabb,
        cats: &[Cat],
        mut hiss: impl FnMut(NonZeroU32),
    ) -> bool {
        if tick > self.next_search {
            self.next_search = tick.saturating_add(20);
            let margin = Vec3::new(16.0, 16.0, 16.0);
            let query = Aabb {
                min: phantom.min - margin,
                max: phantom.max + margin,
            };
            self.scared = false;
            for cat in cats
                .iter()
                .filter(|cat| cat.alive() && query.intersects(cat.bounds()))
            {
                self.scared = true;
                hiss(cat.id());
            }
        }
        self.scared
    }
}

/// Relógio e objetivo da bancada: não altera saves nem é chamado pelo
/// App. O chamador só devolve um alvo depois de decidir readquiri-lo.
#[derive(Default)]
pub struct CatSwoopTrial {
    tick: u64,
    scan: PhantomCatScan,
}

impl CatSwoopTrial {
    pub fn tick(&self) -> u64 { self.tick }

    pub fn advance(
        &mut self,
        world: &World,
        flight: &mut crate::phantom_flight::Flight,
        target: &mut Option<Aabb>,
        sun_exposed: bool,
        elapsed: std::time::Duration,
        cats: &[Cat],
        mut hiss: impl FnMut(NonZeroU32),
    ) -> crate::phantom_flight::FlightEvents {
        let view = crate::phantom_flight::Perception { target: *target, sun_exposed, cat: None };
        let (report, cancelled) = flight.advance_guarded(world, view, elapsed, |swoop| {
            self.tick = self.tick.saturating_add(1);
            swoop.is_some_and(|bounds| self.scan.blocks_swoop(self.tick, bounds, cats, &mut hiss))
        });
        if cancelled { *target = None; }
        report
    }
}

#[cfg(test)]
mod phantom_tests {
    use super::*;
    use crate::{
        block::STONE,
        chunk::{Chunk, ChunkPos},
        phantom_flight::Flight,
    };

    fn phantom_scene() -> (World, Flight, Aabb, Cat) {
        let mut world = World::new(7);
        world.insert_chunk(Chunk::new(ChunkPos::new(0, 0)));
        world.insert_chunk(Chunk::new(ChunkPos::new(2, 0)));
        let cat_place = IVec3::new(10, 80, 9);
        world.set_block_quiet(IVec3::new(10, 79, 9), STONE);
        let cat = Cat::spawn(&world, NonZeroU32::new(1).unwrap(), cat_place).unwrap();
        let at = Vec3::new(8.5, 81.5, 8.5);
        let mut flight = Flight::new(&world, at, 7).unwrap();
        flight.phase = crate::phantom_flight::Phase::Swoop;
        let target = Aabb { min: at - Vec3::new(0.1, 0.3, 0.1), max: at + Vec3::new(0.5, 0.3, 0.5) };
        (world, flight, target, cat)
    }

    #[test]
    fn cat_qa_phantom_cancela_impacto_limpa_alvo_e_circula_no_mesmo_lote() {
        use crate::phantom_flight::{Perception, Phase};
        use std::time::Duration;
        let (world, mut flight, hit, cat) = phantom_scene();
        let mut normal = flight;
        let dt = Duration::from_millis(250);
        assert_eq!(normal.advance(&world, Perception { target: Some(hit), cat: None,
            sun_exposed: false }, dt).impacts, 1, "controle do golpe inevitável");
        let mut trial = CatSwoopTrial::default();
        let mut target = Some(hit);
        let mut hisses = Vec::new();
        let events = trial.advance(&world, &mut flight, &mut target, false, dt, &[cat], |id| hisses.push(id));
        assert_eq!(events.impacts, 0);
        assert_eq!(target, None);
        assert_eq!(hisses, vec![cat.id()]);
        assert_eq!(trial.tick(), 5);
        assert_eq!(flight.phase, Phase::Orbit);
    }

    #[test]
    fn cat_qa_phantom_morto_ou_distante_nao_altera_voo_e_orbita_nao_busca() {
        use crate::phantom_flight::{Perception, Phase};
        use std::time::Duration;
        let (mut world, flight, hit, mut dead) = phantom_scene();
        let alive = dead;
        dead.hurt(10);
        world.set_block_quiet(IVec3::new(42, 79, 8), STONE);
        let far = Cat::spawn(&world, NonZeroU32::new(2).unwrap(), IVec3::new(42, 80, 8)).unwrap();
        let dt = Duration::from_millis(50);
        let mut normal = flight;
        let expected = normal.advance(&world, Perception { target: Some(hit), cat: None, sun_exposed: false }, dt);
        for cats in [&[][..], &[dead, far][..]] {
            let mut trial = CatSwoopTrial::default();
            let mut guarded = flight;
            let mut target = Some(hit);
            assert_eq!(trial.advance(&world, &mut guarded, &mut target, false, dt, cats,
                |_| panic!("gato não elegível chiou")), expected);
            assert_eq!(guarded.checkpoint(), normal.checkpoint());
            assert_eq!(target, Some(hit));
        }
        let mut flight = flight;
        flight.phase = Phase::Orbit;
        let mut trial = CatSwoopTrial::default();
        let mut target = Some(hit);
        trial.advance(&world, &mut flight, &mut target, false, dt, &[alive],
            |_| panic!("gato chiou durante órbita"));
        assert_eq!(target, Some(hit));
        assert_eq!(flight.phase, Phase::Orbit);
        assert_eq!(trial.tick(), 1);
        flight.phase = Phase::Swoop;
        trial.advance(&world, &mut flight, &mut target, true, dt, &[alive],
            |_| panic!("gato chiou em investida inválida ao sol"));
        assert_eq!(flight.phase, Phase::Recover);
        assert_eq!(target, Some(hit));
    }

    #[test]
    fn cat_qa_phantom_detecta_entidade_viva_na_caixa_e_respeita_relogio() {
        let mut world = World::new(7);
        for pos in [
            ChunkPos::new(0, 0),
            ChunkPos::new(1, 1),
            ChunkPos::new(2, 0),
        ] {
            world.insert_chunk(Chunk::new(pos));
        }
        let spawn = |w: &mut World, id, x, y, z| {
            w.set_block_quiet(IVec3::new(x, y - 1, z), STONE);
            Cat::spawn(w, NonZeroU32::new(id).unwrap(), IVec3::new(x, y, z)).unwrap()
        };
        // Diagonal não está numa esfera de 16; a regra usa a caixa.
        let first = spawn(&mut world, 1, 22, 80, 22);
        let mut second = spawn(&mut world, 2, 23, 80, 23);
        let mut dead = spawn(&mut world, 3, 7, 80, 7);
        let far = spawn(&mut world, 4, 42, 80, 7);
        dead.hurt(10);
        let flight = Flight::new(&world, Vec3::new(8.5, 80.5, 8.5), 7).unwrap();
        let mut query = PhantomCatScan::default();
        let mut hisses = Vec::new();
        let mut scan = |scanner: &mut PhantomCatScan, tick, cats: &[Cat]| {
            let from = hisses.len();
            let fear =
                scanner.blocks_swoop(tick, flight.bounds(), cats, |id| hisses.push(id.get()));
            (fear, hisses[from..].to_vec())
        };
        assert_eq!(scan(&mut query, 0, &[first]), (false, vec![]));
        assert_eq!(
            scan(&mut query, 1, &[first, second, dead, far]),
            (true, vec![1, 2])
        );
        second.hurt(10);
        assert_eq!(scan(&mut query, 21, &[second, dead, far]), (true, vec![]));
        assert_eq!(scan(&mut query, 22, &[second, dead, far]), (false, vec![]));
    }
}

impl Cat {
    pub(crate) fn restaurar(id:NonZeroU32,pos:Vec3,health:u8,pet:Option<Pet>)->Option<Self>{
        (crate::vehicle::finite(pos)&&(1..=HEALTH).contains(&health)).then_some(Self{id,pos,health,pet})
    }
    pub(crate) fn caminhar(&mut self,w:&World,p:Vec3){
        if !crate::vehicle::blocked(w,crate::vehicle::body(p,HALF_WIDTH,HEIGHT),true){self.pos=p}
    }
}
