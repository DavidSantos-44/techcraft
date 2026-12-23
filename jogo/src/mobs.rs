//! Mobs simples orientados a dados: passivos diurnos (porco/ovelha),
//! hostil noturno (zumbi), porco-zumbi infernal e os moradores da vila
//! (aldeão com profissão/comércio e golem protetor, ver `village.rs`),
//! IA leve sem pathfinding.
//!
//! Orçamento pensado para a GTX 1650: teto baixo de entidades, decisão
//! de IA por temporizador (não por frame), spawn/despawn por distância
//! e luz, colisão AABB eixo a eixo igual à do jogador. A casca desenha
//! os modelos de caixas; aqui é só lógica pura e testável.

use crate::alchemy::{EffectKind, EffectSet};
use crate::block::{door_info, GRASS, VOID_STONE};
use crate::endgame::{infernal_fortress_center, Projectile, ProjectileKind};
use crate::village::{tick_restock_when, Poi, PoiKind, Profession, VillagerData};
use crate::dimension::Dimension;
use crate::item::{
    ItemId, ItemRegistry, ItemStack, ITEM_GOLD_NUGGET, ITEM_RAW_MUTTON, ITEM_RAW_PORK,
    ITEM_BLAZE_ROD, ITEM_EMERALD, ITEM_ENDER_PEARL, ITEM_IRON_INGOT, ITEM_ROTTEN_FLESH,
    ITEM_WOOL, ITEM_LEATHER, ITEM_RAW_BEEF, ITEM_RAW_CHICKEN, ITEM_FEATHER,
};
use crate::math::{Aabb, IVec3, Vec3};
use crate::world::World;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MobKind {
    Pig,
    Sheep,
    Zombie,
    /// Porco-zumbi da dimensão infernal: neutro até apanhar.
    PigZombie,
    /// Aldeão da vila: profissão, comércio e rotina (village.rs).
    /// Não dá despawn: a população da vila persiste.
    Villager,
    /// Golem protetor da vila: ataca hostis próximos. Sem despawn.
    Golem,
    /// Enderman placeholder contido: alto, neutro, agride ao olhar nos
    /// olhos ou apanhar, teleporta perto do jogador e dropa a pérola
    /// da progressão final. Nasce de noite no principal e na final.
    Enderman,
    /// Blaze da fortaleza infernal: voa/paira e atira bola de fogo;
    /// dropa a vara (pó de blaze do olho do vazio).
    Blaze,
    /// Aranha noturna rápida: olho para veneno/fermentado e linha.
    Spider,
    /// Coelho passivo que pula: carne e, raro, pé para salto.
    Rabbit,
    /// Ghast infernal voador grande: bola de fogo e lágrima
    /// (regeneração). Modelo contido, sem explosão que quebra bloco.
    Ghast,
    /// Esqueleto wither da fortaleza infernal: alto, escuro, espada
    /// de pedra; golpe aplica murcha e o crânio é drop raro.
    WitherSkeleton,
    Skeleton,
    Creeper,
    /// Vaca passiva do princípio, distinta do ecossistema experimental.
    Cow,
    /// Galinha do jogo-base (não derivada do ecossistema experimental).
    Chicken,
    Squid,
    GlowSquid,
    MooshroomRed,
    MooshroomBrown,
    Wolf,
    Armadillo,
    Witch,
    Slime,
    MagmaCube,
    Husk,
    CaveSpider,
    Stray,
}

impl MobKind {
    pub fn is_slime(self)->bool{matches!(self,Self::Slime|Self::MagmaCube)}
    pub fn is_squid(self)->bool{matches!(self,Self::Squid|Self::GlowSquid)}
    pub fn is_mooshroom(self)->bool{matches!(self,Self::MooshroomRed|Self::MooshroomBrown)}
    pub fn is_bovine(self)->bool{self==Self::Cow||self.is_mooshroom()}
    /// Morador de vila: persiste longe do jogador (congela a IA) em vez
    /// de dar despawn como mob comum.
    pub fn is_village_mob(self) -> bool {
        matches!(self, MobKind::Villager | MobKind::Golem)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct MobDef {
    pub kind: MobKind,
    pub name: &'static str,
    pub max_health: f32,
    pub speed: f32,
    pub half_width: f32,
    pub height: f32,
    pub hostile: bool,
    /// Neutro: só persegue/ataca depois de apanhar (porco-zumbi).
    pub neutral: bool,
    /// Dimensão onde este mob nasce.
    pub home: Dimension,
    /// Dano por golpe (hostil) e alcance do golpe.
    pub damage: f32,
    pub attack_range: f32,
    pub attack_cooldown_secs: f32,
    /// Raio em que percebe o jogador (hostil).
    pub aggro_range: f32,
    /// Queima sob céu aberto de dia (zumbi).
    pub burns_in_day: bool,
    pub xp: (u32, u32),
    pub drop: (ItemId, u8, u8),
    /// Segundo drop (ovelha: lã além da carne).
    pub extra_drop: Option<(ItemId, u8, u8)>,
}

pub fn mob_def(kind: MobKind) -> MobDef {
    match kind {
        MobKind::Squid|MobKind::GlowSquid=>MobDef{
            kind,name:if kind==MobKind::Squid{"lula"}else{"lula brilhante"},
            max_health:10.,speed:1.5,half_width:0.4,height:0.8,hostile:false,neutral:false,
            home:Dimension::Overworld,damage:0.,attack_range:0.,attack_cooldown_secs:0.,aggro_range:0.,
            burns_in_day:false,xp:(1,3),drop:(if kind==MobKind::Squid{crate::item::ITEM_INK_SAC}else{crate::item::ITEM_GLOW_INK_SAC},1,3),
            extra_drop:None,
        },
        MobKind::Armadillo=>MobDef{kind,name:"tatu",max_health:crate::armadillo::HEALTH,speed:1.6,
            half_width:0.35,height:0.65,hostile:false,neutral:false,home:Dimension::Overworld,
            damage:0.,attack_range:0.,attack_cooldown_secs:0.,aggro_range:0.,burns_in_day:false,
            xp:(1,3),drop:(crate::item::ITEM_ARMADILLO_SCUTE,0,0),extra_drop:None},
        MobKind::Slime|MobKind::MagmaCube=>MobDef{kind,name:if kind==MobKind::Slime{"slime"}else{"cubo de magma"},
            max_health:1.,speed:3.,half_width:crate::slime::SMALL_WIDTH*0.5,height:crate::slime::SMALL_WIDTH,
            hostile:true,neutral:false,home:if kind==MobKind::Slime{Dimension::Overworld}else{Dimension::Infernal},
            damage:crate::slime::damage(kind,1),attack_range:0.,attack_cooldown_secs:0.5,
            aggro_range:16.,burns_in_day:false,xp:(1,1),drop:(if kind==MobKind::Slime{crate::item::ITEM_SLIME_BALL}else{crate::item::ITEM_MAGMA_CREAM},0,0),extra_drop:None},
        MobKind::Witch=>MobDef{kind,name:"bruxa",max_health:crate::witch::HEALTH,speed:2.5,
            half_width:crate::witch::WIDTH/2.,height:crate::witch::HEIGHT,hostile:true,neutral:false,
            home:Dimension::Overworld,damage:0.,attack_range:crate::witch::THROW_RADIUS,attack_cooldown_secs:3.,
            aggro_range:16.,burns_in_day:false,xp:(5,5),drop:(crate::item::ITEM_REDSTONE,4,8),extra_drop:None},
        MobKind::Wolf=>MobDef{kind,name:"lobo",max_health:crate::wolf::WILD_HEALTH,speed:2.0,
            half_width:0.3,height:0.85,hostile:false,neutral:true,home:Dimension::Overworld,
            damage:0.,attack_range:0.,attack_cooldown_secs:0.,aggro_range:16.,burns_in_day:false,
            xp:(0,0),drop:(crate::item::ITEM_BONE,0,0),extra_drop:None},
        MobKind::Pig => MobDef {
            kind,
            name: "porco",
            max_health: 10.0,
            speed: 1.6,
            half_width: 0.45,
            height: 0.9,
            hostile: false,
            neutral: false,
            home: Dimension::Overworld,
            damage: 0.0,
            attack_range: 0.0,
            attack_cooldown_secs: 0.0,
            aggro_range: 0.0,
            burns_in_day: false,
            xp: (1, 3),
            drop: (ITEM_RAW_PORK, 1, 3),
            extra_drop: None,
        },
        MobKind::Chicken => MobDef {
            kind,
            name: "galinha",
            max_health: 4.0,
            speed: 1.35,
            half_width: 0.20,
            height: 0.70,
            hostile: false,
            neutral: false,
            home: Dimension::Overworld,
            damage: 0.0,
            attack_range: 0.0,
            attack_cooldown_secs: 0.0,
            aggro_range: 0.0,
            burns_in_day: false,
            xp: (1, 3),
            drop: (ITEM_RAW_CHICKEN, 1, 1),
            extra_drop: Some((ITEM_FEATHER, 0, 2)),
        },
        MobKind::Cow | MobKind::MooshroomRed | MobKind::MooshroomBrown => MobDef {
            kind,
            name: match kind{MobKind::MooshroomRed=>"coguvaca vermelha",MobKind::MooshroomBrown=>"coguvaca marrom",_=>"vaca"},
            max_health: 10.0,
            speed: 1.5,
            half_width: 0.45,
            height: 1.4,
            hostile: false,
            neutral: false,
            home: Dimension::Overworld,
            damage: 0.0,
            attack_range: 0.0,
            attack_cooldown_secs: 0.0,
            aggro_range: 0.0,
            burns_in_day: false,
            xp: (1, 3),
            drop: (ITEM_RAW_BEEF, 1, 3),
            extra_drop: Some((ITEM_LEATHER, 0, 2)),
        },
        MobKind::Sheep => MobDef {
            kind,
            name: "ovelha",
            max_health: 8.0,
            speed: 1.5,
            half_width: 0.45,
            height: 1.3,
            hostile: false,
            neutral: false,
            home: Dimension::Overworld,
            damage: 0.0,
            attack_range: 0.0,
            attack_cooldown_secs: 0.0,
            aggro_range: 0.0,
            burns_in_day: false,
            xp: (1, 3),
            drop: (ITEM_WOOL, 1, 1),
            extra_drop: Some((ITEM_RAW_MUTTON, 1, 2)),
        },
        MobKind::Husk => MobDef {kind,name:"zumbi do deserto",burns_in_day:false,..mob_def(MobKind::Zombie)},
        MobKind::Zombie => MobDef {
            kind,
            name: "zumbi",
            max_health: 20.0,
            speed: 2.3,
            half_width: 0.3,
            height: 1.95,
            hostile: true,
            neutral: false,
            home: Dimension::Overworld,
            damage: 3.0,
            attack_range: 1.7,
            attack_cooldown_secs: 1.0,
            aggro_range: 20.0,
            burns_in_day: true,
            xp: (5, 5),
            drop: (ITEM_ROTTEN_FLESH, 0, 2),
            extra_drop: None,
        },
        MobKind::Villager => MobDef {
            kind,
            name: "aldeao",
            max_health: 20.0,
            speed: 2.2,
            half_width: 0.3,
            height: 1.95,
            hostile: false,
            neutral: false,
            home: Dimension::Overworld,
            damage: 0.0,
            attack_range: 0.0,
            attack_cooldown_secs: 0.0,
            aggro_range: 0.0,
            burns_in_day: false,
            xp: (0, 0),
            // Sem drop garantido: esmeralda rara, para matar aldeão não
            // virar fonte de moeda (comércio é o caminho).
            drop: (ITEM_EMERALD, 0, 0),
            extra_drop: None,
        },
        MobKind::Golem => MobDef {
            kind,
            name: "golem",
            max_health: 100.0,
            speed: 2.7,
            half_width: 0.7,
            height: 2.7,
            hostile: false,
            neutral: false,
            home: Dimension::Overworld,
            damage: 7.0,
            attack_range: 2.4,
            attack_cooldown_secs: 1.0,
            aggro_range: 20.0,
            burns_in_day: false,
            xp: (0, 0),
            drop: (ITEM_IRON_INGOT, 3, 5),
            extra_drop: None,
        },
        MobKind::Enderman => MobDef {
            kind,
            name: "enderman",
            max_health: 40.0,
            speed: 3.2,
            half_width: 0.3,
            height: 2.9,
            hostile: false,
            neutral: true,
            home: Dimension::Final,
            damage: 7.0,
            attack_range: 1.9,
            attack_cooldown_secs: 1.0,
            aggro_range: 32.0,
            burns_in_day: false,
            xp: (5, 5),
            // Sem Saque: o fallback sorteia 0 ou 1 pérola. A tabela
            // da instalação local continua tendo precedência.
            drop: (ITEM_ENDER_PEARL, 0, 1),
            extra_drop: None,
        },
        MobKind::Blaze => MobDef {
            kind,
            name: "blaze",
            max_health: 20.0,
            speed: 2.8,
            half_width: 0.35,
            height: 1.8,
            hostile: true,
            neutral: false,
            home: Dimension::Infernal,
            damage: 5.0,
            attack_range: 1.7,
            attack_cooldown_secs: 1.0,
            aggro_range: 32.0,
            burns_in_day: false,
            xp: (10, 10),
            drop: (ITEM_BLAZE_ROD, 1, 1),
            extra_drop: None,
        },
        MobKind::PigZombie => MobDef {
            kind,
            name: "porco-zumbi",
            max_health: 20.0,
            speed: 2.6,
            half_width: 0.3,
            height: 1.95,
            hostile: false,
            neutral: true,
            home: Dimension::Infernal,
            damage: 5.0,
            attack_range: 1.7,
            attack_cooldown_secs: 1.0,
            aggro_range: 24.0,
            burns_in_day: false,
            xp: (5, 5),
            drop: (ITEM_ROTTEN_FLESH, 0, 1),
            extra_drop: Some((ITEM_GOLD_NUGGET, 0, 1)),
        },
        MobKind::CaveSpider => MobDef {kind,name:"aranha das cavernas",max_health:12.,half_width:0.35,height:0.5,
            drop:(crate::item::ITEM_STRING,0,2),extra_drop:None,..mob_def(MobKind::Spider)},
        MobKind::Spider => MobDef {
            kind,
            name: "aranha",
            max_health: 16.0,
            speed: 3.4,
            half_width: 0.7,
            height: 0.9,
            hostile: true,
            neutral: false,
            home: Dimension::Overworld,
            damage: 2.0,
            attack_range: 1.9,
            attack_cooldown_secs: 1.0,
            aggro_range: 20.0,
            burns_in_day: false,
            xp: (5, 5),
            // Olho garantido nesta fase contida: é a porta do veneno
            // e do fermentado; linha vem de bônus.
            drop: (crate::item::ITEM_SPIDER_EYE, 1, 1),
            extra_drop: Some((crate::item::ITEM_STRING, 0, 2)),
        },
        MobKind::Rabbit => MobDef {
            kind,
            name: "coelho",
            max_health: 3.0,
            speed: 2.6,
            half_width: 0.25,
            height: 0.5,
            hostile: false,
            neutral: false,
            home: Dimension::Overworld,
            damage: 0.0,
            attack_range: 0.0,
            attack_cooldown_secs: 0.0,
            aggro_range: 0.0,
            burns_in_day: false,
            xp: (1, 3),
            drop: (crate::item::ITEM_RAW_RABBIT, 1, 1),
            // Pé raro: sorteio especial em death_loot_all (10%).
            extra_drop: Some((crate::item::ITEM_RABBIT_FOOT, 1, 1)),
        },
        MobKind::Creeper => MobDef {
            kind, name: "creeper", max_health: 20.0, speed: 2.45,
            half_width: 0.30, height: 1.70, hostile: true, neutral: false,
            home: Dimension::Overworld, damage: 0.0, attack_range: 0.0,
            attack_cooldown_secs: 0.0, aggro_range: 16.0,
            burns_in_day: false, xp: (5, 5),
            drop: (crate::item::ITEM_GUNPOWDER, 0, 2),
            extra_drop: None,
        },
        MobKind::Stray=>MobDef{kind,name:"esqueleto errante",height:1.99,..mob_def(MobKind::Skeleton)},
        MobKind::Skeleton => MobDef {
            kind, name: "esqueleto", max_health: 20.0, speed: 2.5,
            half_width: 0.30, height: 2.0, hostile: true, neutral: false,
            home: Dimension::Overworld, damage: 0.0, attack_range: 0.0,
            attack_cooldown_secs: 0.0, aggro_range: 18.0,
            burns_in_day: true, xp: (5, 5),
            drop: (crate::item::ITEM_BONE, 0, 2),
            extra_drop: Some((crate::item::ITEM_ARROW, 0, 2)),
        },
        MobKind::WitherSkeleton => MobDef {
            kind,
            name: "esqueleto wither",
            max_health: 20.0,
            speed: 3.0,
            half_width: 0.35,
            height: 2.4,
            hostile: true,
            neutral: false,
            home: Dimension::Infernal,
            // Espada de pedra: dano contido do golpe clássico.
            damage: 5.0,
            attack_range: 1.9,
            attack_cooldown_secs: 1.0,
            aggro_range: 24.0,
            burns_in_day: false,
            xp: (5, 5),
            drop: (crate::item::ITEM_BONE, 0, 2),
            extra_drop: Some((crate::item::ITEM_COAL, 0, 1)),
        },
        MobKind::Ghast => MobDef {
            kind,
            name: "ghast",
            max_health: 10.0,
            speed: 2.2,
            half_width: 1.6,
            height: 3.2,
            hostile: true,
            neutral: false,
            home: Dimension::Infernal,
            damage: 6.0,
            attack_range: 2.6,
            attack_cooldown_secs: 1.0,
            aggro_range: 48.0,
            burns_in_day: false,
            xp: (5, 5),
            drop: (crate::item::ITEM_GHAST_TEAR, 1, 1),
            extra_drop: Some((crate::item::ITEM_GUNPOWDER, 0, 1)),
        },
    }
}

/// Tetos de entidades vivas (orçamento de CPU/GPU).
pub const MAX_PASSIVE: usize = 8;
pub const CHICKEN_EGG_MIN_SECS: f64 = 300.0;
pub const CHICKEN_EGG_MAX_SECS: f64 = 600.0;

fn chicken_egg_delay(seed: u64) -> f64 {
    let mixed = (seed ^ (seed >> 29)).wrapping_mul(0x9e3779b97f4a7c15);
    CHICKEN_EGG_MIN_SECS + ((mixed >> 32) % 301) as f64
}
pub const MAX_HOSTILE: usize = 12;
/// Além disso o mob some (despawn), como no clássico.
pub const DESPAWN_DIST: f32 = 64.0;
/// Atração simples de curral, limitada à vizinhança carregada.
pub const FOOD_FOLLOW_RANGE: f32 = 8.0;
pub const FOOD_FOLLOW_MAX_DY: f32 = 2.0;
pub const FOOD_FOLLOW_STOP_DISTANCE: f32 = 1.4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MobState {
    Idle,
    Wander,
    Graze,
    Chase,
    /// Aldeão indo/ficando na estação de trabalho.
    Work,
    /// Aldeão voltando para casa ao anoitecer.
    Home,
    /// Aldeão dormindo perto da cama.
    Sleep,
    /// Aldeão fugindo de hostil (ou de quem bateu nele).
    Flee,
    /// Animal comum atraído por alimento; não equivale a alimentação.
    FollowFood,
    FollowOwner,
    /// Segue o par escolhido no último passo fixo de reprodução.
    Courtship,
}

#[derive(Clone, Copy, Debug)]
pub struct Mob {
    /// Identidade estável (aldeão/golem têm ID determinístico da vila;
    /// mob comum usa a seed de spawn). Save/UI de comércio usam isto.
    pub id: u64,
    pub kind: MobKind,
    /// Posição dos pés (centro da base), igual ao jogador.
    pub pos: Vec3,
    pub vel: Vec3,
    pub yaw: f32,
    pub health: f32,
    pub state: MobState,
    /// Tempo até a próxima decisão de IA.
    pub think_timer: f32,
    /// Direção de passeio atual (x, z normalizada ou zero).
    pub wander_dir: Vec3,
    pub attack_cooldown: f32,
    /// Tempo restante de raiva (mob neutro que apanhou).
    pub aggro_timer: f32,
    /// Pisca vermelho ao apanhar; também é a janela de invencibilidade.
    pub hurt_timer: f32,
    pub burn_timer: f32,
    pub age: f32,
    /// Estado de reprodução do curral, separado da fauna experimental.
    pub(crate) breeding: crate::breeding::AnimalAge,
    pub(crate) farm_kept: bool,
    /// Destino transitório publicado pelo scheduler, não escrito no save.
    pub(crate) courtship_target: Option<Vec3>,
    /// Segundos ativos até o próximo ovo; não avança em mobs congelados.
    egg_left_secs: f64,
    /// Fase da animação de andar (pernas), avança com o movimento.
    pub walk_phase: f32,
    /// Tempo restante fora d'água antes de sufocar, apenas lulas.
    pub(crate) squid_air:f32,
    pub(crate) squid_ink_pending:bool,
    /// Dados de comércio/rotina, só para aldeão.
    pub villager: Option<VillagerData>,
    /// Idade de aldeão V84, derivada do arquivo privado de vila.
    pub(crate) villager_baby:bool,
    pub(crate) villager_court_target:Option<Vec3>,
    /// Centro da vila (aldeão/golem): âncora da rotina.
    pub home_center: Option<IVec3>,
    /// Cooldown do teleporte do enderman.
    pub teleport_cooldown: f32,
    /// Cooldown do tiro do blaze.
    pub shoot_cooldown: f32,
    creeper_fuse_secs: f32,
    /// Efeitos de poção ativos (arremessável atinge mob também).
    pub effects: EffectSet,
    /// ID do registro ecológico quando este mob é projeção do
    /// ecossistema (chave de desenvolvimento); None = mob comum.
    pub eco_id: Option<u64>,
    sheared: bool,
    pig_saddled: bool,
    pub(crate) pig_controlled: bool,
    wolf_tamed:bool,wolf_sitting:bool,wolf_collar:crate::dye_palette::DyeColor,wolf_variant:crate::wolf_variant::WolfVariant,
    wolf_armor:Option<crate::item::ItemStack>,
    armadillo_roll_left:f32,
    wool_color: crate::dye_palette::DyeColor,
    rng: u64,
    pub(crate) slime:crate::slime::State,
    pub(crate) husk:crate::husk::Conversion,
    cave_climbing:bool,
    pub(crate) witch: crate::witch::Runtime,
    witch_seen:u8,witch_route:Option<crate::village_nav::RoutePrefix>,witch_retry:f32,
}

impl Mob {
    pub fn new(kind: MobKind, pos: Vec3, seed: u64) -> Self {
        Self {
            id: (seed & !(1 << 63)) | 1,
            kind,
            pos,
            vel: Vec3::ZERO,
            yaw: 0.0,
            health: mob_def(kind).max_health,
            state: MobState::Idle,
            think_timer: 0.0,
            wander_dir: Vec3::ZERO,
            attack_cooldown: 0.0,
            aggro_timer: 0.0,
            hurt_timer: 0.0,
            burn_timer: 0.0,
            age: 0.0,
            breeding: crate::breeding::AnimalAge::Adult,
            farm_kept: false,
            courtship_target: None,
            egg_left_secs: if kind == MobKind::Chicken { chicken_egg_delay(seed) } else { 0.0 },
            walk_phase: 0.0,
            squid_air:15.,squid_ink_pending:false,
            villager: None,
            villager_baby:false,
            villager_court_target:None,
            home_center: None,
            teleport_cooldown: 0.0,
            shoot_cooldown: 1.5,
            creeper_fuse_secs: 0.0,
            effects: EffectSet::new(),
            eco_id: None,
            sheared: false,
            pig_saddled: false,pig_controlled:false,
            wolf_tamed:false,wolf_sitting:false,wolf_collar:crate::dye_palette::DyeColor::Red,wolf_variant:crate::wolf_variant::WolfVariant::Pale,wolf_armor:None,
            armadillo_roll_left:0.,
            wool_color: crate::dye_palette::DyeColor::White,
            rng: seed | 1,
            slime:crate::slime::State::default(),husk:crate::husk::Conversion::default(),cave_climbing:false,
            witch: crate::witch::Runtime::default(),
            witch_seen:0,witch_route:None,witch_retry:0.,
        }
    }

    pub(crate) fn squid_record(&self)->Option<crate::squid::SquidRecord>{
        self.kind.is_squid().then_some(crate::squid::SquidRecord{id:self.id,rng:self.rng,
            glow:self.kind==MobKind::GlowSquid,ink_pending:self.squid_ink_pending,
            data:[self.pos.x,self.pos.y,self.pos.z,self.vel.x,self.vel.y,self.vel.z,
                self.wander_dir.x,self.wander_dir.y,self.wander_dir.z,self.yaw,self.health,self.age,
                self.think_timer,self.walk_phase,self.squid_air,self.aggro_timer,self.hurt_timer]})
    }
    pub(crate) fn from_squid_record(r:crate::squid::SquidRecord)->Self{
        let d=r.data;let kind=if r.glow{MobKind::GlowSquid}else{MobKind::Squid};
        let mut m=Self::new(kind,Vec3::new(d[0],d[1],d[2]),r.rng);
        m.id=r.id;m.rng=r.rng;m.vel=Vec3::new(d[3],d[4],d[5]);m.wander_dir=Vec3::new(d[6],d[7],d[8]);
        m.yaw=d[9];m.health=d[10];m.age=d[11];m.think_timer=d[12];m.walk_phase=d[13];
        m.squid_air=d[14];m.aggro_timer=d[15];m.hurt_timer=d[16];m.squid_ink_pending=r.ink_pending;
        m.state=if m.aggro_timer>0.{MobState::Flee}else{MobState::Wander};
        m
    }

    /// Sinal visual normalizado para a casca. Zero quando desarmado.
    pub fn creeper_fuse_progress(&self) -> f32 {
        if self.kind == MobKind::Creeper {
            (self.creeper_fuse_secs / CREEPER_FUSE_SECS).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    /// Inspeção do relógio de postura; None para outras espécies.
    pub fn egg_remaining_secs(&self) -> Option<f64> {
        (self.kind == MobKind::Chicken).then_some(self.egg_left_secs)
    }

    /// Só usado ao reconstruir uma galinha a partir de um registro validado.
    pub(crate) fn restore_egg_remaining(&mut self, seconds: f64) {
        if self.kind == MobKind::Chicken && seconds > 0.0 && seconds <= CHICKEN_EGG_MAX_SECS {
            self.egg_left_secs = seconds;
        }
    }

    pub fn is_juvenile(&self) -> bool {
        self.villager_baby||matches!(self.breeding, crate::breeding::AnimalAge::Juvenile { .. })
    }

    pub fn visual_scale(&self) -> f32 {
        if self.kind.is_slime(){return self.slime.size as f32;}
        if self.is_juvenile() { 0.55 } else { 1.0 }
    }

    pub fn def(&self) -> MobDef {
        let mut def = mob_def(self.kind);
        if self.kind.is_slime(){
            let n=self.slime.size;
            def.max_health=crate::slime::max_health(n);
            // Use the same engine movement conversion used by existing mobs;
            // Java attribute is documented and measured separately.
            def.speed=10.*crate::slime::move_attribute(n);
            def.damage=crate::slime::damage(self.kind,n);
            def.xp=(n as u32,n as u32);
        }
        if self.kind==MobKind::Wolf&&self.wolf_tamed{def.max_health=crate::wolf::TAMED_HEALTH;def.neutral=false;}
        let scale = self.visual_scale();
        def.half_width *= scale;
        def.height *= scale;
        def
    }

    pub fn aabb(&self) -> Aabb {
        let def = self.def();
        Aabb {
            min: Vec3::new(self.pos.x - def.half_width, self.pos.y, self.pos.z - def.half_width),
            max: Vec3::new(
                self.pos.x + def.half_width,
                self.pos.y + def.height,
                self.pos.z + def.half_width,
            ),
        }
    }

    pub fn pig_saddled(&self)->bool{self.pig_saddled&&self.kind==MobKind::Pig}
    pub(crate) fn restore_pig_saddle(&mut self,saddled:bool){
        self.pig_saddled=saddled&&self.kind==MobKind::Pig&&!self.is_juvenile()&&self.eco_id.is_none();
    }
    pub(crate) fn saddle_pig(&mut self)->bool{
        if self.kind!=MobKind::Pig||self.is_juvenile()||self.pig_saddled||self.health<=0.||self.eco_id.is_some(){return false;}
        self.pig_saddled=true;self.farm_kept=true;true
    }
    pub(crate) fn steer_pig(&mut self,world:&World,yaw:f32,controlled:bool,dt:f32){
        if !self.pig_saddled()||!dt.is_finite()||dt<=0.{return;}
        let dt=dt.min(0.05);
        // Use existing pig locomotion/collision; never interpret keys as horse movement.
        // The ridden speed is not yet calibrated against Java nor boosted.
        self.pig_controlled=true;
        if controlled {self.yaw=yaw;self.vel.x=-yaw.sin()*self.def().speed;self.vel.z=-yaw.cos()*self.def().speed;}
        else {self.vel.x=0.;self.vel.z=0.;}
        self.vel.y=(self.vel.y-32.*dt).max(-55.);
        let prior=self.pos;
        let def=self.def();
        let (pos,vel,_,_)=move_aabb(world,self.pos,self.vel,def.half_width.max(crate::physics::PLAYER_HALF_WIDTH),
            def.height+crate::physics::PLAYER_HEIGHT,dt,0.6);
        self.pos=pos;self.vel=vel;
        let moved=self.pos-prior;self.walk_phase+=moved.x.hypot(moved.z)*2.2;
    }
    pub fn armadillo_rolled(&self)->bool{self.kind==MobKind::Armadillo&&self.armadillo_roll_left>0.}
    pub(crate) fn armadillo_record(&self,now:u64)->Option<crate::armadillo::ArmadilloRecord>{
        let left=|until:u64|until.saturating_sub(now).min(u16::MAX as u64)as u16;
        let (juvenile_ticks,cooldown_ticks)=match crate::breeding::age(self,now){
            crate::breeding::AnimalAge::Juvenile{until}=>(left(until),0),
            crate::breeding::AnimalAge::Cooldown{until}=>(0,left(until)),
            _=>(0,0),
        };
        (self.kind==MobKind::Armadillo&&self.health>0.).then_some(crate::armadillo::ArmadilloRecord{
            id:self.id,rng:self.rng,pos:self.pos,yaw:self.yaw,health:self.health,roll_left:self.armadillo_roll_left,juvenile_ticks,cooldown_ticks})
    }
    pub(crate) fn from_armadillo_record(r:crate::armadillo::ArmadilloRecord,now:u64)->Self{
        let mut m=Self::new(MobKind::Armadillo,r.pos,r.rng);m.id=r.id;m.rng=r.rng;m.yaw=r.yaw;
        m.health=r.health;m.armadillo_roll_left=r.roll_left;
        m.breeding=if r.juvenile_ticks>0{crate::breeding::AnimalAge::Juvenile{until:now.saturating_add(u64::from(r.juvenile_ticks))}}
            else if r.cooldown_ticks>0{crate::breeding::AnimalAge::Cooldown{until:now.saturating_add(u64::from(r.cooldown_ticks))}}
            else{crate::breeding::AnimalAge::Adult};
        m.farm_kept=m.breeding!=crate::breeding::AnimalAge::Adult;m
    }
    pub(crate) fn armadillo_threat_tick(&mut self,threat:bool,grounded:bool,dt:f32){
        if self.kind!=MobKind::Armadillo{return;}
        if !grounded{self.armadillo_roll_left=0.;}
        else if threat{self.armadillo_roll_left=crate::armadillo::CLEAR_SECS;}
        else if self.armadillo_roll_left<=dt+1e-5{self.armadillo_roll_left=0.;}
        else{self.armadillo_roll_left-=dt;}
        if self.armadillo_rolled(){self.state=MobState::Idle;self.vel.x=0.;self.vel.z=0.;}
    }
    pub fn wolf_tamed(&self)->bool{self.kind==MobKind::Wolf&&self.wolf_tamed}
    pub fn wolf_variant(&self)->crate::wolf_variant::WolfVariant{self.wolf_variant}
    /// QA fixture only: natural spawning stays disabled.
    pub fn new_wolf_variant(pos:Vec3,seed:u64,variant:crate::wolf_variant::WolfVariant)->Self{
        let mut m=Self::new(MobKind::Wolf,pos,seed);m.wolf_variant=variant;m
    }
    pub fn wolf_collar(&self)->crate::dye_palette::DyeColor{self.wolf_collar}
    pub(crate) fn set_wolf_collar(&mut self,color:crate::dye_palette::DyeColor){
        debug_assert!(self.wolf_tamed());self.wolf_collar=color;
    }
    pub fn wolf_sitting(&self)->bool{self.wolf_tamed()&&self.wolf_sitting}
    pub fn wolf_armor(&self)->Option<crate::item::ItemStack>{if self.kind==MobKind::Wolf{self.wolf_armor}else{None}}
    pub(crate) fn wolf_equip_armor(&mut self,s:crate::item::ItemStack)->bool{
        if !self.wolf_tamed()||self.health<=0.||self.is_juvenile()||self.eco_id.is_some()||self.wolf_armor.is_some()||!crate::wolf::valid_armor(s){return false;}
        self.wolf_armor=Some(s);true
    }
    pub(crate) fn wolf_remove_armor(&mut self)->Option<crate::item::ItemStack>{
        if !self.wolf_tamed()||self.health<=0.||self.eco_id.is_some(){return None;}
        self.wolf_armor.take()
    }
    pub fn wolf_angered(&self)->bool{self.kind==MobKind::Wolf&&!self.wolf_tamed&&self.aggro_timer>0.}
    pub fn wolf_can_tame(&self)->bool{self.kind==MobKind::Wolf&&!self.wolf_tamed&&!self.wolf_angered()&&self.health>0.}
    pub(crate) fn wolf_attempt_tame(&mut self)->crate::wolf::WolfUse{
        use crate::wolf::WolfUse;
        if !self.wolf_can_tame(){return WolfUse::Ignored;}
        // Xorshift's nonzero 64-bit cycle has a multiple of three states.
        if self.next_rand()%3!=0{return WolfUse::Failed;}
        self.wolf_tamed=true;self.wolf_sitting=true;self.health=crate::wolf::TAMED_HEALTH;
        self.aggro_timer=0.;self.vel=Vec3::ZERO;self.state=MobState::Idle;
        WolfUse::Tamed
    }
    pub(crate) fn wolf_toggle_sit(&mut self)->crate::wolf::WolfUse{
        use crate::wolf::WolfUse;
        if !self.wolf_tamed()||self.health<=0.{return WolfUse::Ignored;}
        self.wolf_sitting=!self.wolf_sitting;self.state=MobState::Idle;
        if self.wolf_sitting{self.vel.x=0.;self.vel.z=0.;}
        WolfUse::OrderedSit(self.wolf_sitting)
    }
    pub(crate) fn wolf_record(&self)->Option<crate::wolf::WolfRecord>{
        (self.kind==MobKind::Wolf&&self.health>0.).then_some(crate::wolf::WolfRecord{
            id:self.id,rng:self.rng,pos:self.pos,yaw:self.yaw,health:self.health,
            anger:self.aggro_timer,tamed:self.wolf_tamed,sitting:self.wolf_sitting,collar:self.wolf_collar,variant:self.wolf_variant,armor:self.wolf_armor})
    }
    pub(crate) fn from_wolf_record(r:crate::wolf::WolfRecord)->Self{
        let mut m=Self::new(MobKind::Wolf,r.pos,r.rng);m.id=r.id;m.rng=r.rng;m.yaw=r.yaw;
        m.health=r.health;m.aggro_timer=r.anger;m.wolf_tamed=r.tamed;m.wolf_sitting=r.sitting;m.wolf_collar=r.collar;m.wolf_variant=r.variant;m.wolf_armor=r.armor;m
    }
    pub fn wool_color(&self) -> crate::dye_palette::DyeColor { self.wool_color }

    pub(crate) fn restore_wool_color(&mut self, color: crate::dye_palette::DyeColor) {
        if self.kind == MobKind::Sheep && self.eco_id.is_none() { self.wool_color = color; }
    }

    pub fn is_sheared(&self) -> bool {
        self.sheared
    }

    /// Reconstruct wool state from save or from a death event.
    pub fn restore_sheared(&mut self, sheared: bool) {
        self.sheared = sheared && self.kind == MobKind::Sheep && self.eco_id.is_none() && !self.is_juvenile();
    }

    pub(crate) fn take_wool(&mut self) -> Option<u8> {
        if self.kind != MobKind::Sheep || self.sheared || self.is_juvenile()
            || self.eco_id.is_some() || !self.health.is_finite() || self.health <= 0.0
        {
            return None;
        }
        self.sheared = true;
        Some(1 + (self.next_rand() % 3) as u8)
    }

    pub fn new_slime(kind:MobKind,pos:Vec3,seed:u64,size:u8)->Option<Self>{
        if !kind.is_slime()||!crate::slime::valid_size(size){return None;}
        let mut m=Self::new(kind,pos,seed);m.slime.size=size;m.health=crate::slime::max_health(size);Some(m)
    }
    pub fn slime_size(&self)->Option<u8>{self.kind.is_slime().then_some(self.slime.size)}
    pub(crate) fn dead_slime(kind:MobKind,pos:Vec3,id:u64,size:u8,rng:u64)->Option<Self>{
        let mut m=Self::new_slime(kind,pos,rng,size)?;m.id=id;m.rng=rng;m.health=0.;Some(m)
    }
    pub(crate) fn split_slime(&mut self,existing:&[Mob])->Vec<Mob>{
        if !self.kind.is_slime()||self.health>0.||self.slime.size<=1{return Vec::new();}
        let count=crate::slime::split_count(self.slime.size,self.next_rand()as u32);
        let mut children=Vec::with_capacity(count as usize);
        for i in 0..count{
            let pos=crate::slime::child_position(self.pos,self.slime.size,i);
            let seed=loop{let seed=self.next_rand();let id=(seed&!(1<<63))|1;
                if id!=self.id&&!existing.iter().chain(&children).any(|m:&Mob|m.id==id){break seed;}};
            let mut child=Self::new_slime(self.kind,pos,seed,self.slime.size/2).unwrap();
            child.yaw=self.rand_f32()*std::f32::consts::TAU;
            children.push(child);
        }
        children
    }
    /// Armor applies only to physical attacks; no change to magic, fire or
    /// environmental damage sources. Other species retain their prior path.
    pub fn hurt_physical(&mut self,damage:f32,dir:Vec3)->bool{
        let a=crate::slime::armor(self.kind,self.slime.size);
        let effective=if a>0.{damage*(1.-(a/5.).max(a-damage/2.).min(20.)/25.)}else{damage};
        self.hurt(effective,dir)
    }

    pub(crate) fn slime_record(&self)->Option<crate::slime::Record>{
        (self.kind.is_slime()&&self.health>0.).then_some(crate::slime::Record{id:self.id,rng:self.rng,kind:self.kind,state:self.slime,effects:self.effects,
            floats:[self.pos.x,self.pos.y,self.pos.z,self.vel.x,self.vel.y,self.vel.z,self.yaw,self.health,
                self.hurt_timer,self.burn_timer,self.age,self.walk_phase,self.think_timer,self.attack_cooldown,self.wander_dir.x,self.wander_dir.z]})
    }
    pub(crate) fn from_slime_record(r:crate::slime::Record)->Self{
        let a=r.floats;let mut m=Self::new_slime(r.kind,Vec3::new(a[0],a[1],a[2]),r.rng,r.state.size).unwrap();
        m.id=r.id;m.rng=r.rng;m.slime=r.state;m.effects=r.effects;m.vel=Vec3::new(a[3],a[4],a[5]);m.yaw=a[6];m.health=a[7];
        m.hurt_timer=a[8];m.burn_timer=a[9];m.age=a[10];m.walk_phase=a[11];m.think_timer=a[12];m.attack_cooldown=a[13];
        m.wander_dir=Vec3::new(a[14],0.,a[15]);m
    }
    pub(crate) fn husk_record(&self)->Option<crate::husk::Record>{
        ((self.kind==MobKind::Husk||self.husk.converted)&&self.health>0.).then_some(crate::husk::Record{id:self.id,rng:self.rng,kind:self.kind,state:self.husk,effects:self.effects,
            floats:[self.pos.x,self.pos.y,self.pos.z,self.vel.x,self.vel.y,self.vel.z,self.yaw,self.health,
                self.hurt_timer,self.burn_timer,self.age,self.walk_phase,self.think_timer,self.attack_cooldown,self.wander_dir.x,self.wander_dir.z]})
    }
    pub(crate) fn from_husk_record(r:crate::husk::Record)->Self{
        let a=r.floats;let mut m=Self::new(r.kind,Vec3::new(a[0],a[1],a[2]),r.rng);
        m.id=r.id;m.rng=r.rng;m.husk=r.state;m.effects=r.effects;m.vel=Vec3::new(a[3],a[4],a[5]);m.yaw=a[6];m.health=a[7];
        m.hurt_timer=a[8];m.burn_timer=a[9];m.age=a[10];m.walk_phase=a[11];m.think_timer=a[12];m.attack_cooldown=a[13];
        m.wander_dir=Vec3::new(a[14],0.,a[15]);m
    }
    pub(crate) fn cave_spider_record(&self)->Option<crate::cave_spider::Record>{
        (self.kind==MobKind::CaveSpider&&self.health>0.).then_some(crate::cave_spider::Record{id:self.id,rng:self.rng,effects:self.effects,
            floats:[self.pos.x,self.pos.y,self.pos.z,self.vel.x,self.vel.y,self.vel.z,self.yaw,self.health,
                self.hurt_timer,self.burn_timer,self.age,self.walk_phase,self.think_timer,self.attack_cooldown,self.wander_dir.x,self.wander_dir.z]})
    }
    pub(crate) fn from_cave_spider_record(r:crate::cave_spider::Record)->Self{
        let a=r.floats;let mut m=Self::new(MobKind::CaveSpider,Vec3::new(a[0],a[1],a[2]),r.rng);
        m.id=r.id;m.rng=r.rng;m.effects=r.effects;m.vel=Vec3::new(a[3],a[4],a[5]);m.yaw=a[6];m.health=a[7];
        m.hurt_timer=a[8];m.burn_timer=a[9];m.age=a[10];m.walk_phase=a[11];m.think_timer=a[12];m.attack_cooldown=a[13];
        m.wander_dir=Vec3::new(a[14],0.,a[15]);m
    }
    pub(crate) fn stray_record(&self)->Option<crate::tipped_arrow::StrayRecord>{
        (self.kind==MobKind::Stray&&self.health>0.).then_some(crate::tipped_arrow::StrayRecord{body:crate::cave_spider::Record{id:self.id,rng:self.rng,effects:self.effects,
            floats:[self.pos.x,self.pos.y,self.pos.z,self.vel.x,self.vel.y,self.vel.z,self.yaw,self.health,
                self.hurt_timer,self.burn_timer,self.age,self.walk_phase,self.think_timer,self.attack_cooldown,self.wander_dir.x,self.wander_dir.z]},shoot:self.shoot_cooldown})
    }
    pub(crate) fn from_stray_record(r:crate::tipped_arrow::StrayRecord)->Self{
        let shoot=r.shoot;let r=r.body;let a=r.floats;let mut m=Self::new(MobKind::Stray,Vec3::new(a[0],a[1],a[2]),r.rng);
        m.id=r.id;m.rng=r.rng;m.effects=r.effects;m.vel=Vec3::new(a[3],a[4],a[5]);m.yaw=a[6];m.health=a[7];
        m.hurt_timer=a[8];m.burn_timer=a[9];m.age=a[10];m.walk_phase=a[11];m.think_timer=a[12];m.attack_cooldown=a[13];
        m.wander_dir=Vec3::new(a[14],0.,a[15]);m.shoot_cooldown=shoot;m
    }
    pub(crate) fn witch_record(&self)->Option<crate::witch::Record>{
        (self.kind==MobKind::Witch&&self.health>0.).then_some(crate::witch::Record{
            id:self.id,rng:self.rng,runtime:self.witch,effects:self.effects,
            floats:[self.pos.x,self.pos.y,self.pos.z,self.vel.x,self.vel.y,self.vel.z,self.yaw,self.health,
                self.hurt_timer,self.burn_timer,self.age,self.walk_phase,self.think_timer,self.wander_dir.x,self.wander_dir.z],
        })
    }
    pub(crate) fn from_witch_record(r:crate::witch::Record)->Self{
        let a=r.floats;let mut m=Self::new(MobKind::Witch,Vec3::new(a[0],a[1],a[2]),r.rng);
        m.id=r.id;m.rng=r.rng;m.witch=r.runtime;m.effects=r.effects;m.vel=Vec3::new(a[3],a[4],a[5]);m.yaw=a[6];
        m.health=a[7];m.hurt_timer=a[8];m.burn_timer=a[9];m.age=a[10];m.walk_phase=a[11];m.think_timer=a[12];m.wander_dir=Vec3::new(a[13],0.,a[14]);m
    }

    fn tick_witch(&mut self,world:&World,dt:f32,target:Option<crate::witch::Target>,out:&mut MobOutcome){
        use crate::witch::*;
        self.witch.clock+=dt;
        if self.witch.clock+1e-6<0.05{return;}
        self.witch.clock=(self.witch.clock-0.05).max(0.);
        let effects=self.effects;
        if self.witch.drink.active.is_some(){
            if let Some(done)=self.witch.drink.tick(){crate::alchemy::apply_potion_to_mob(self,done.spec(),1.);}
        }else{
            let eyes=self.pos+Vec3::new(0.,1.62,0.);
            let ctx=DrinkContext{eyes_in_water:crate::block::is_water(world.get_block(eyes.block_pos())),
                burning_or_recent_fire:self.burn_timer>0.,health:self.health,
                target_distance_squared:target.map(|t|(t.pos-self.pos).dot(t.pos-self.pos))};
            if let Some(drink)=choose_drink(ctx,&effects,||self.rand_f32()){
                self.witch.drink.begin(drink);out.witch_sounds.push((self.pos,ActionSound::Drink));
            }
        }
        if let Some(target)=target{
            let from=self.pos+Vec3::new(0.,1.52,0.);
            let aim=target.pos+Vec3::new(0.,0.52,0.);
            let eye=self.pos+Vec3::new(0.,1.62,0.);
            let sight=target.pos+Vec3::new(0.,1.62,0.)-eye;
            let visible=sight.length()>0.01&&crate::raycast::raycast_collision(world,eye,sight,sight.length()).is_none();
            if attack_due(&mut self.witch.attack_left,&mut self.witch_seen,visible){
                if self.witch.drink.active.is_none(){
                    out.witch_sounds.push((self.pos,ActionSound::Throw));
                    let predicted=target.pos+target.velocity*0.05-self.pos;
                    let horizontal=Vec3::new(predicted.x,0.,predicted.z).length();
                    let selected=choose_throw(horizontal,target.health,&target.effects,||self.rand_f32());
                    let dir=Vec3::new(predicted.x,aim.y-self.pos.y+horizontal*0.2,predicted.z);
                    let velocity=throw_velocity(dir,||((self.next_rand()>>11)as f64)*(1.0/(1u64<<53)as f64));
                    out.projectiles.push(Projectile::splash(from,velocity,splash_item(selected))
                        .with_origin(crate::endgame::ProjectileOrigin::Mob{kind:MobKind::Witch,id:self.id}));
                }
            }
        }else{
            self.witch_seen=0;self.witch.attack_left=0;self.witch_route=None;self.witch_retry=0.;
        }
    }

    fn next_rand(&mut self) -> u64 {
        // xorshift64*: barato, determinístico por mob.
        let mut x = self.rng;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn rand_f32(&mut self) -> f32 {
        (self.next_rand() % 10_000) as f32 / 10_000.0
    }

    /// Recebe dano com knockback na direção dada. Devolve true se morreu.
    pub fn hurt(&mut self, damage: f32, knockback_dir: Vec3) -> bool {
        if damage <= 0.0 || self.health <= 0.0 {
            return false;
        }
        self.health -= damage;
        self.hurt_timer = 0.35;
        if self.def().neutral {
            // Apanhou: fica bravo por um tempo (clássico).
            self.aggro_timer = 20.0;
        }
        if self.kind == MobKind::Villager {
            // Apanhou: entra em pânico e foge por um tempo.
            self.aggro_timer = 6.0;
            self.state = MobState::Flee;
        }
        if self.kind.is_squid(){
            self.aggro_timer=5.;
            self.squid_ink_pending=true;
            if knockback_dir.length()>1e-4{self.wander_dir=knockback_dir.normalized();}
            self.think_timer=1.;
            self.state=MobState::Flee;
            return self.health<=0.;
        }
        let kb = Vec3::new(knockback_dir.x, 0.0, knockback_dir.z).normalized();
        self.vel.x += kb.x * 6.0;
        self.vel.z += kb.z * 6.0;
        self.vel.y = self.vel.y.max(3.5);
        self.health <= 0.0
    }

    /// Nado contido da arena: não modifica blocos, fluxo, iluminação
    /// nem spawn comum. Direção pseudoaleatória em 3D, propulsão em
    /// pulsos de tentáculos, fuga e sufocamento fora d'água.
    fn tick_squid(&mut self,world:&World,dt:f32){
        let def=self.def();
        let center=self.pos+Vec3::new(0.,def.height*0.5,0.);
        let wet=crate::block::is_water(world.get_block(center.block_pos()));
        if wet{
            self.squid_air=15.;
            self.think_timer-=dt;
            if self.think_timer<=0.{
                self.think_timer=1.+self.rand_f32()*2.;
                let a=self.rand_f32()*std::f32::consts::TAU;
                self.wander_dir=Vec3::new(a.cos(),self.rand_f32()-0.5,a.sin()).normalized();
                self.state=MobState::Wander;
            }
            self.walk_phase=(self.walk_phase+dt*5.)%std::f32::consts::TAU;
            let fuel=(self.walk_phase*0.5).sin().max(0.15);
            let speed=def.speed*fuel*if self.aggro_timer>0.{1.7}else{1.};
            let flow=crate::fluid::water_contact_body(world,self.pos,def.half_width,def.height);
            self.vel=self.wander_dir*speed+flow;
            if self.wander_dir.length()>1e-4{
                self.yaw=(-self.wander_dir.x).atan2(-self.wander_dir.z);
            }
        }else{
            self.squid_air-=dt;
            if self.squid_air<=-1.{
                self.squid_air=0.;self.health-=2.;self.hurt_timer=0.35;
            }
            self.vel.x*=0.75;self.vel.z*=0.75;
            self.vel.y=(self.vel.y-32.*dt).max(-12.);
        }
        let next=self.pos+self.vel*dt;
        if !world.is_resident(next.block_pos()){self.vel=Vec3::ZERO;return;}
        let (p,v,_,hit)=move_aabb(world,self.pos,self.vel,def.half_width,def.height,dt,0.);
        self.pos=p;self.vel=v;
        if hit{self.think_timer=0.;}
    }

    /// Drop + XP da morte, sorteados pelo RNG do próprio mob.
    pub fn death_loot(&mut self, registry: &ItemRegistry) -> (Option<ItemStack>, u32) {
        let (mut stacks, xp) = self.death_loot_all(registry);
        (if stacks.is_empty() { None } else { Some(stacks.remove(0)) }, xp)
    }

    /// Todos os drops da morte (ovelha dropa lã e carne), com os
    /// dados vanilla globais quando houver arquivo: tabela vanilla
    /// convertida inteira manda; senão a tabela própria abaixo.
    /// XP é sempre próprio (loot table não traz XP).
    pub fn death_loot_all(&mut self, registry: &ItemRegistry) -> (Vec<ItemStack>, u32) {
        self.death_loot_with(crate::vanilla_data::global(), registry, false)
    }

    /// Como `death_loot_all`, com dados injetáveis (teste) e o
    /// contexto de quem matou (`killed_by_player` destrava os
    /// drops raros vanilla: vara do blaze, crânio, olho...).
    pub fn death_loot_with(
        &mut self,
        data: Option<&crate::vanilla_data::VanillaData>,
        registry: &ItemRegistry,
        killed_by_player: bool,
    ) -> (Vec<ItemStack>, u32) {
        let cause=crate::vanilla_loot::LootDamageCause{
            attacker:killed_by_player.then_some(crate::vanilla_loot::LootActor::Player),
            // O chamador legado não especifica flecha/ataque direto.
            direct:None,
        };
        self.death_loot_damage(data,registry,killed_by_player,cause)
    }

    /// Entrada explícita para o futuro solver: quem causou o dano
    /// é distinto da flecha. Não inventa identidade nem crédito de XP.
    #[cfg(feature="experimental-jukebox-loot")]
    pub fn death_loot_with_cause(
        &mut self,
        data:Option<&crate::vanilla_data::VanillaData>,
        registry:&ItemRegistry,
        killed_by_player:bool,
        cause:crate::vanilla_loot::LootDamageCause,
    )->(Vec<ItemStack>,u32){
        let (stacks,xp)=self.death_loot_damage(data,registry,killed_by_player,cause);
        (stacks,if killed_by_player{xp}else{0})
    }
    fn death_loot_damage(
        &mut self,
        data:Option<&crate::vanilla_data::VanillaData>,
        registry:&ItemRegistry,
        killed_by_player:bool,
        cause:crate::vanilla_loot::LootDamageCause,
    )->(Vec<ItemStack>,u32){
        if self.is_juvenile() { return (Vec::new(), 0); }
        if let Some(table) = data.and_then(|d| d.mob_loot(self.kind)) {
            let mut ctx = crate::vanilla_loot::LootContext::new(self.next_rand());
            ctx.killed_by_player = killed_by_player;
            ctx.damage=cause;
            ctx.has_entity = true;
            ctx.slime_size=self.slime_size();
            // Pegando fogo: queimando no sol (burn_timer correndo)
            // é o sinal que temos; `furnace_smelt` assa a carne.
            ctx.on_fire = self.burn_timer > 0.0;
            let mut stacks = data.unwrap().roll_loot(table, &ctx, registry);
            if self.sheared {
                stacks.retain(|stack| crate::dye_palette::DyeColor::from_wool(stack.item).is_none());
            } else if self.kind == MobKind::Sheep {
                for stack in &mut stacks {
                    if crate::dye_palette::DyeColor::from_wool(stack.item).is_some() { stack.item = self.wool_color().wool(); }
                }
            }
            if self.pig_saddled(){stacks.push(ItemStack::new(registry,crate::item::ITEM_SADDLE,1));}
            let def = self.def();
            let xp = if def.xp.1 > def.xp.0 {
                def.xp.0 + (self.next_rand() % (def.xp.1 - def.xp.0 + 1) as u64) as u32
            } else {
                def.xp.0
            };
            return (stacks,if (self.kind.is_squid()||self.kind.is_slime())&&!killed_by_player{0}else{xp});
        }
        self.death_loot_own(registry, killed_by_player)
    }

    /// Tabela própria de drops (fallback sem arquivo vanilla e
    /// para as exceções preservadas, ex.: lã da ovelha).
    fn death_loot_own(&mut self, registry: &ItemRegistry, killed_by_player: bool) -> (Vec<ItemStack>, u32) {
        let def = self.def();
        let mut stacks = Vec::new();
        if self.kind.is_slime(){
            let n=crate::slime::fallback_loot(self.kind,self.slime.size,self.next_rand()as u32);
            if n>0{stacks.push(ItemStack::new(registry,def.drop.0,n));}
            return (stacks,if killed_by_player{self.slime.size as u32}else{0});
        }
        for (item, min, max) in [Some(def.drop), def.extra_drop].into_iter().flatten() {
            if self.sheared && item == ITEM_WOOL {
                continue;
            }
            // Pé de coelho é raro (10%), não metade das mortes.
            if self.kind == MobKind::Rabbit
                && item == crate::item::ITEM_RABBIT_FOOT
                && (!killed_by_player || self.next_rand() % 100 >= 10)
            {
                continue;
            }
            let count = if max > min {
                min + (self.next_rand() % (max - min + 1) as u64) as u8
            } else {
                min
            };
            if count > 0 {
                let item = if self.kind == MobKind::Sheep && item == ITEM_WOOL { self.wool_color().wool() }
                    else if self.kind == MobKind::Rabbit && item == crate::item::ITEM_RAW_RABBIT && self.burn_timer>0. {
                        crate::item::ITEM_COOKED_RABBIT
                    } else { item };
                stacks.push(ItemStack::new(registry, item, count));
            }
        }
        if self.kind==MobKind::Witch{
            let items=[crate::item::ITEM_GLOWSTONE_DUST,crate::item::ITEM_SUGAR,crate::item::ITEM_SPIDER_EYE,
                crate::item::ITEM_GLASS_BOTTLE,crate::item::ITEM_GUNPOWDER,crate::item::ITEM_STICK,crate::item::ITEM_STICK];
            let rolls=1+self.next_rand()%3;
            for _ in 0..rolls{let item=items[(self.next_rand()%7)as usize];let count=(self.next_rand()%3)as u8;
                if count>0 {stacks.push(ItemStack::new(registry,item,count));}}
        }
        // Candidate fallback, independent of meat cooking. Runtime Java loot
        // still takes precedence and is not supplemented here.
        if self.kind==MobKind::Stray&&killed_by_player&&self.next_rand()%2==1{
            if let Some(item)=crate::tipped_arrow::item_for_key("slowness"){stacks.push(ItemStack::new(registry,item,1));}
        }
        if self.kind==MobKind::CaveSpider&&killed_by_player&&self.next_rand()%3==2{
            stacks.push(ItemStack::new(registry,crate::item::ITEM_SPIDER_EYE,1));
        }
        if self.kind==MobKind::Rabbit && self.next_rand()%2==0 {
            stacks.push(ItemStack::new(registry,crate::item::ITEM_RABBIT_HIDE,1));
        }
        // Pool vanilla de zumbi: 2,5% sem Saque, uma das três
        // entradas equiprováveis. Só neste fallback, nunca soma
        // com a tabela importada da instalação do jogador.
        if matches!(self.kind,MobKind::Zombie|MobKind::Husk) && killed_by_player && self.next_rand() % 1000 < 25 {
            let item = [crate::item::ITEM_IRON_INGOT, crate::item::ITEM_CARROT, crate::item::ITEM_POTATO]
                [(self.next_rand() % 3) as usize];
            stacks.push(ItemStack::new(registry, item, 1));
        }
        // Crânio de wither: raro (2,5%), é a porta do chefe.
        if self.kind == MobKind::WitherSkeleton && self.next_rand() % 1000 < 25 {
            stacks.push(ItemStack::new(registry, crate::item::ITEM_WITHER_SKULL, 1));
        }
        if self.pig_saddled(){stacks.push(ItemStack::new(registry,crate::item::ITEM_SADDLE,1));}
        let xp = if def.xp.1 > def.xp.0 {
            def.xp.0 + (self.next_rand() % (def.xp.1 - def.xp.0 + 1) as u64) as u32
        } else {
            def.xp.0
        };
        (stacks,if self.kind.is_squid()&&!killed_by_player{0}else{xp})
    }
}

/// Morte de mob num passo de IA (identidade + tipo + posição).
#[derive(Clone, Copy, Debug)]
pub struct MorteMob {
    pub slime:Option<(u8,u64)>,
    pub pig_saddled:bool,
    pub wool_color: crate::dye_palette::DyeColor,
    pub sheared: bool,
    pub juvenile: bool,
    pub id: u64,
    pub eco_id: Option<u64>,
    pub kind: MobKind,
    pub pos: Vec3,
}

/// Postura ocorrida no mundo ativo durante o passo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EggDrop {
    pub chicken_id: u64,
    pub pos: Vec3,
}

impl EggDrop {
    /// Revalida na casca, caso outro sistema remova a galinha após a IA.
    pub fn is_live(self, mobs: &[Mob]) -> bool {
        mobs.iter().any(|mob| mob.id == self.chicken_id && mob.kind == MobKind::Chicken
            && mob.health.is_finite() && mob.health > 0.0 && !mob.is_juvenile() && mob.eco_id.is_none())
    }
}

/// Contato individual para a casca filtrar defesa com direção.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayerStrike {
    pub source: Vec3,
    pub damage: f32,
    pub knockback: Vec3,
    pub wither_secs: f32,
    pub husk_unarmed:bool,
    pub cave_spider_bite:bool,
}

/// O que aconteceu num passo de IA que a casca precisa aplicar.
#[derive(Clone, Debug, Default)]
pub struct MobOutcome {
    /// Dano total ao jogador neste passo.
    pub player_damage: f32,
    pub player_strikes: Vec<PlayerStrike>,
    /// Empurrão do golpe (direção horizontal, já com força).
    pub player_knockback: Vec3,
    /// Mobs que morreram (queimados etc.), para drop/XP e para o
    /// ledger do ecossistema quando eram projeção dele.
    pub deaths: Vec<MorteMob>,
    /// Ovelhas que resolveram pastar; casca aplica e invalida a malha.
    pub wool_grazes: Vec<crate::shearing::GrazeRequest>,
    /// Ovo pronto para virar drop no mundo, não um item no inventário.
    pub eggs_laid: Vec<EggDrop>,
    /// Golpes mob→mob (golem em hostil, zumbi em aldeão):
    /// (id do alvo, dano, direção do knockback). A casca aplica com
    /// `apply_mob_hits` depois do passo.
    pub mob_hits: Vec<(u64, f32, Vec3)>,
    /// Portas fechadas no caminho de aldeão/golem para a casca abrir
    /// (a IA só tem o mundo imutável).
    pub door_toggles: Vec<IVec3>,
    /// Projéteis disparados neste passo (bola de fogo do blaze).
    pub projectiles: Vec<Projectile>,
    /// Segundos de murcha para aplicar no jogador (esqueleto wither).
    pub player_wither_secs: f32,
    /// Cada posição emite o som curto apenas ao acender.
    pub creeper_ignited: Vec<Vec3>,
    /// Centro da explosão voxel: a casca usa o sistema de blocos existente.
    /// O mob já foi removido, sem evento de morte nem drop.
    pub creeper_explosions: Vec<Vec3>,
    pub squid_ink:Vec<(Vec3,bool)>,
    pub witch_sounds:Vec<(Vec3,crate::witch::ActionSound)>,
    pub husk_converted:Vec<Vec3>,
}

impl MobOutcome {
    pub fn add_player_strike(&mut self, strike: PlayerStrike) {
        self.player_strikes.push(strike);
        self.player_damage += strike.damage;
        self.player_knockback = self.player_knockback + strike.knockback;
        self.player_wither_secs = self.player_wither_secs.max(strike.wither_secs);
    }

    /// `blocked` só recebe os contatos de mob desta batida; dano de
    /// outros sistemas fica fora desta função.
    pub fn filter_player_strikes(&mut self, mut blocked: impl FnMut(&PlayerStrike) -> bool) {
        if self.player_strikes.is_empty() { return; }
        let mut damage = 0.0;
        let mut knockback = Vec3::ZERO;
        let mut wither_secs = 0.0_f32;
        self.player_strikes.retain(|hit| {
            if blocked(hit) { return false; }
            damage += hit.damage;
            knockback = knockback + hit.knockback;
            wither_secs = wither_secs.max(hit.wither_secs);
            true
        });
        self.player_damage = damage;
        self.player_knockback = knockback;
        self.player_wither_secs = wither_secs;
    }
}


pub const CREEPER_FUSE_SECS: f32 = 1.5;
pub const CREEPER_BLAST_RADIUS: i32 = 3;
pub const CREEPER_DAMAGE_REACH: f32 = 6.0;
const CREEPER_START_RANGE: f32 = 3.0;
const CREEPER_KEEP_RANGE: f32 = 5.0;

fn voxel_los(world: &World, from: Vec3, to: Vec3) -> bool {
    let ray = to - from;
    crate::raycast::raycast_solid(world, from, ray, ray.length()).is_none()
}

/// Fração das amostras verticais do jogador atingidas. A casca mede em
/// geometria intacta, antes de pedir a edição de blocos ao motor voxel.
pub fn creeper_blast_exposure(world: &World, center: Vec3, feet: Vec3) -> f32 {
    let mid = feet + Vec3::new(0.0, 0.9, 0.0);
    if (mid - center).length() > CREEPER_DAMAGE_REACH {
        return 0.0;
    }
    let count = [0.25, 0.90, 1.55].into_iter()
        .filter(|&height| voxel_los(world, center, feet + Vec3::new(0.0, height, 0.0)))
        .count();
    count as f32 / 3.0
}

/// Olhar nos olhos do enderman agride (clássico contido): se o olhar do
/// jogador aponta para a cabeça dele a até 32 blocos, sem bloco no
/// caminho, ele fica bravo por 20 s. Devolve quantos agrediram agora.
pub fn aggro_endermen_by_look(
    mobs: &mut [Mob],
    world: &World,
    eye: Vec3,
    look_dir: Vec3,
) -> usize {
    let look = look_dir.normalized();
    let mut aggroed = 0;
    for mob in mobs.iter_mut() {
        if mob.kind != MobKind::Enderman || mob.aggro_timer > 0.0 {
            continue;
        }
        let head = mob.pos + Vec3::new(0.0, 2.55, 0.0);
        let to_head = head - eye;
        let dist = to_head.length();
        if dist < 2.0 || dist > 32.0 {
            continue;
        }
        if look.dot(to_head.normalized()) < 0.985 {
            continue;
        }
        // Parede entre o jogador e ele bloqueia o olhar.
        if let Some(hit) = crate::raycast::raycast(world, eye, look, dist) {
            if hit.distance < dist - 0.5 {
                continue;
            }
        }
        mob.aggro_timer = 20.0;
        mob.state = MobState::Chase;
        aggroed += 1;
    }
    aggroed
}

/// Destino válido de teleporte do enderman perto do jogador: anel de
/// 4–8 blocos, chão sólido e 3 de altura livre (ele é alto).
fn enderman_teleport_target(mob: &mut Mob, world: &World, player_pos: Vec3) -> Option<Vec3> {
    for _ in 0..12 {
        let angle = mob.rand_f32() * std::f32::consts::TAU;
        let dist = 4.0 + mob.rand_f32() * 4.0;
        let x = (player_pos.x + angle.cos() * dist).floor() as i32;
        let z = (player_pos.z + angle.sin() * dist).floor() as i32;
        let top = (player_pos.y as i32 + 5).min(crate::chunk::WORLD_HEIGHT - 4);
        let bottom = (player_pos.y as i32 - 8).max(1);
        for ground in (bottom..=top).rev() {
            let below = IVec3::new(x, ground, z);
            let free = (1..=3).all(|dy| !world.is_solid(IVec3::new(x, ground + dy, z)));
            if world.is_solid(below) && free {
                let feet = Vec3::new(x as f32 + 0.5, ground as f32 + 1.0, z as f32 + 0.5);
                let def = mob.def();
                let body = Aabb {
                    min: feet - Vec3::new(def.half_width, 0.0, def.half_width),
                    max: feet + Vec3::new(def.half_width, def.height, def.half_width),
                };
                // Água não é obstáculo sólido, mas não é um destino
                // válido para o enderman. Reusa o contato real, sem
                // calcular corrente nem modificar o solver.
                if !crate::fluid::water_contact(world, body, false).0 {
                    return Some(feet);
                }
            }
        }
    }
    None
}

/// Aplica golpes mob→mob do passo: devolve (tipo, posição, drops, XP)
/// de quem morreu, para a casca soltar no mundo.
pub fn apply_mob_hits(
    mobs: &mut Vec<Mob>,
    hits: &[(u64, f32, Vec3)],
    registry: &ItemRegistry,
) -> Vec<(Option<u64>, MobKind, Vec3, Vec<ItemStack>, u32)> {
    let mut deaths = Vec::new();
    for (id, damage, dir) in hits {
        if let Some(index) = mobs.iter().position(|m| m.id == *id) {
            if mobs[index].hurt_physical(*damage, *dir) {
                let mut mob = mobs.remove(index);
                let (stacks,xp)=if mob.kind.is_slime(){mob.death_loot_with(crate::vanilla_data::global(),registry,false)}
                    else{mob.death_loot_all(registry)};
                if mob.kind.is_slime(){let children=mob.split_slime(mobs);mobs.extend(children);}
                deaths.push((mob.eco_id, mob.kind, mob.pos, stacks, xp));
            }
        }
    }
    deaths
}

/// Colisão eixo a eixo para uma AABB qualquer; devolve (pos, vel,
/// no_chão, bateu_na_parede). Mesmo modelo do jogador.
fn move_aabb(
    world: &World,
    mut pos: Vec3,
    mut vel: Vec3,
    half_width: f32,
    height: f32,
    dt: f32,
    step_height: f32,
) -> (Vec3, Vec3, bool, bool) {
    let delta = vel * dt;
    let mut on_ground = false;
    let mut hit_wall = false;
    for axis in [0usize, 2, 1] {
        let amount = match axis {
            0 => delta.x,
            1 => delta.y,
            _ => delta.z,
        };
        if amount == 0.0 {
            continue;
        }
        match axis {
            0 => pos.x += amount,
            1 => pos.y += amount,
            _ => pos.z += amount,
        }
        let bb = Aabb {
            min: Vec3::new(pos.x - half_width, pos.y, pos.z - half_width),
            max: Vec3::new(pos.x + half_width, pos.y + height, pos.z + half_width),
        };
        let min = bb.min.block_pos();
        let max = Vec3::new(bb.max.x - 1e-4, bb.max.y - 1e-4, bb.max.z - 1e-4).block_pos();
        'blocks: for by in min.y..=max.y {
            for bz in min.z..=max.z {
                for bx in min.x..=max.x {
                    let block = IVec3::new(bx, by, bz);
                    for shape in world.collision_boxes(block) {
                        if !bb.intersects(shape) {
                            continue;
                        }
                        // Degrau até `step_height`: sobe em vez de
                        // travar, se houver espaço em cima. Aldeão/golem
                        // sobem 1 bloco (caminho/praça da vila) sem
                        // pular — o pulo de 1 bloco era o aldeão
                        // "flutuando" da foto; os outros mobs mantêm
                        // 0,6 (laje/escada) e pulam o resto.
                        // Cerca/muro/portão (colisão 1,5) não são degrau:
                        // o topo passa da célula, então nem aldeão
                        // (step 1,0) nem mob pulando sobem neles.
                        if axis != 1
                            && shape.max.y - shape.min.y <= 1.0 + 1e-4
                            && shape.max.y - pos.y <= step_height + 1e-4
                        {
                            let lifted = Aabb {
                                min: Vec3::new(bb.min.x, shape.max.y, bb.min.z),
                                max: Vec3::new(bb.max.x, shape.max.y + height, bb.max.z),
                            };
                            let free = (lifted.min.block_pos().y
                                ..=Vec3::new(lifted.max.x - 1e-4, lifted.max.y - 1e-4, lifted.max.z - 1e-4)
                                    .block_pos()
                                    .y)
                                .all(|yy| {
                                    (lifted.min.block_pos().z
                                        ..=Vec3::new(lifted.max.x - 1e-4, lifted.max.y - 1e-4, lifted.max.z - 1e-4)
                                            .block_pos()
                                            .z)
                                        .all(|zz| {
                                            (lifted.min.block_pos().x
                                                ..=Vec3::new(lifted.max.x - 1e-4, lifted.max.y - 1e-4, lifted.max.z - 1e-4)
                                                    .block_pos()
                                                    .x)
                                                .all(|xx| {
                                                    !world
                                                        .collision_boxes(IVec3::new(xx, yy, zz))
                                                        .iter()
                                                        .any(|b| lifted.intersects(*b))
                                                })
                                        })
                                });
                            if free {
                                pos.y = shape.max.y;
                                on_ground = true;
                                continue 'blocks;
                            }
                        }
                        const EPS: f32 = 1e-4;
                        match (axis, amount > 0.0) {
                            (0, true) => pos.x = shape.min.x - half_width - EPS,
                            (0, false) => pos.x = shape.max.x + half_width + EPS,
                            (1, true) => pos.y = shape.min.y - height - EPS,
                            (1, false) => {
                                pos.y = shape.max.y;
                                on_ground = true;
                            }
                            (_, true) => pos.z = shape.min.z - half_width - EPS,
                            (_, false) => pos.z = shape.max.z + half_width + EPS,
                        }
                        match axis {
                            0 => vel.x = 0.0,
                            1 => vel.y = 0.0,
                            _ => vel.z = 0.0,
                        }
                        if axis != 1 {
                            hit_wall = true;
                        }
                        break 'blocks;
                    }
                }
            }
        }
    }
    (pos, vel, on_ground, hit_wall)
}

/// Alvo horizontal: direção e distância até um ponto (sem Y).
fn toward(from: Vec3, to: Vec3) -> (Vec3, f32) {
    let d = Vec3::new(to.x - from.x, 0.0, to.z - from.z);
    let dist = d.length();
    (if dist > 0.001 { d * (1.0 / dist) } else { Vec3::ZERO }, dist)
}

fn block_center(pos: IVec3) -> Vec3 {
    Vec3::new(pos.x as f32 + 0.5, pos.y as f32, pos.z as f32 + 0.5)
}

/// Atualiza todos os mobs um passo. `sun_elevation` > 0 é dia;
/// `player_targetable` = survival e vivo (criativo não apanha nem atrai).
///
/// Aldeão/golem não dão despawn: longe do jogador (>80) a IA congela e
/// eles só esperam (população da vila persiste; orçamento de CPU).
/// Rotina do aldeão sem pathfinding: de dia passeia pela vila e visita
/// a estação; de noite volta para a cama; hostil perto (ou pânico de
/// apanhar) faz fugir. Golem persegue hostil perto da vila. Zumbi mira
/// o aldeão mais perto se ele estiver mais perto que o jogador.
pub fn update_mobs(
    mobs: &mut Vec<Mob>,
    world: &World,
    player_pos: Vec3,
    player_targetable: bool,
    sun_elevation: f32,
    dt: f32,
) -> MobOutcome {
    update_mobs_weather(mobs, world, player_pos, player_targetable, sun_elevation, dt, false)
}

/// Como `update_mobs`, sabendo se está precipitando: hostil que queima
/// de dia não queima sob chuva (no deserto/neve a regra não vale —
/// lá não chove; checado por bioma na posição do mob).
#[allow(clippy::too_many_arguments)]
pub fn update_mobs_weather(
    mobs: &mut Vec<Mob>,
    world: &World,
    player_pos: Vec3,
    player_targetable: bool,
    sun_elevation: f32,
    dt: f32,
    precipitating: bool,
) -> MobOutcome {
    update_mobs_weather_with_food(
        mobs, world, player_pos, player_targetable, sun_elevation, dt, precipitating, None,
    )
}

/// Movimento do jogador com atração passiva por alimento na mão. O item é
/// só uma indicação de estímulo: não consulta/gasta inventário nem altera
/// idade, cooldown ou reprodução. Criativo depende do contexto de comida,
/// não da flag que controla se hostis podem atacar.
#[allow(clippy::too_many_arguments)]
pub fn update_mobs_weather_with_food(
    mobs: &mut Vec<Mob>,
    world: &World,
    player_pos: Vec3,
    player_targetable: bool,
    sun_elevation: f32,
    dt: f32,
    precipitating: bool,
    held_food: Option<ItemId>,
) -> MobOutcome {
    update_mobs_weather_with_plate_probe(mobs,world,player_pos,player_targetable,
        sun_elevation,dt,precipitating,held_food,|_|{})
}

#[allow(clippy::too_many_arguments)]
pub fn update_mobs_weather_with_plate_probe(
    mobs: &mut Vec<Mob>,
    world: &World,
    player_pos: Vec3,
    player_targetable: bool,
    sun_elevation: f32,
    dt: f32,
    precipitating: bool,
    held_food: Option<ItemId>,
    plate_contact: impl FnMut(&Mob),
) -> MobOutcome {
    update_mobs_weather_with_witch_target(mobs,world,player_pos,player_targetable,sun_elevation,dt,precipitating,held_food,None,plate_contact)
}

#[allow(clippy::too_many_arguments)]
pub fn update_mobs_weather_with_witch_target(
    mobs:&mut Vec<Mob>, world:&World, player_pos:Vec3, player_targetable:bool,
    sun_elevation:f32, dt:f32, precipitating:bool, held_food:Option<ItemId>,
    witch_target:Option<crate::witch::Target>,
    mut plate_contact:impl FnMut(&Mob),
)->MobOutcome{
    let dt = dt.min(0.05);
    let held_food = held_food.filter(|&item| {
        crate::breeding::is_livestock_food(item)
            && player_pos.x.is_finite() && player_pos.y.is_finite() && player_pos.z.is_finite()
            && world.is_resident(player_pos.block_pos())
    });
    let mut outcome = MobOutcome::default();
    let is_day = sun_elevation > 0.02;
    // Retrato do passo para IA que olha os outros (fuga, golem, zumbi):
    // posições/ids copiados antes do retain_mut, sem varrer o mundo.
    let hostiles: Vec<(u64, Vec3)> = mobs
        .iter()
        .filter(|m| m.def().hostile || (m.def().neutral && m.aggro_timer > 0.0))
        .map(|m| (m.id, m.pos))
        .collect();
    let villagers: Vec<(u64, Vec3)> = mobs
        .iter()
        .filter(|m| m.kind == MobKind::Villager)
        .map(|m| (m.id, m.pos))
        .collect();
    // Camas/estações são reivindicações duráveis derivadas da memória
    // dos aldeões; novos donos reservam no mesmo passo, não no próximo.
    let mut claims=crate::village_claims::reconcile(world,mobs,player_pos,is_day,dt);
    let mut witch_nav=crate::village_nav::NavBudget::default();
    // POIs já reservados neste passo (v13): (tipo, posição, dono).
    // A decisão da rotina confere a capacidade antes de reservar —
    // dois aldeões não disputam a mesma vaga de plantação/mercado.
    let claimed_pois: Vec<(PoiKind, IVec3, u64)> = mobs
        .iter()
        .filter_map(|m| m.villager.and_then(|v| v.poi).map(|poi| (poi.kind, poi.pos, m.id)))
        .collect();

    let mut husk_ids=if mobs.iter().any(|m|m.kind==MobKind::Husk){
        Some(mobs.iter().map(|m|m.id).collect::<std::collections::HashSet<_>>())
    }else{None};
    mobs.retain_mut(|mob| {
        if mob.kind.is_squid()&&(!world.is_resident(mob.pos.block_pos())||(mob.pos-player_pos).length()>80.){
            return true;
        }
        // New entity on conversion, not mutation of the existing health/effects.
        // Java's converted Zombie has its own ID and defaults, and copies pose.
        if mob.kind==MobKind::Husk&&mob.health>0.&&world.is_resident(mob.pos.block_pos())&&(mob.pos-player_pos).length()<=80. {
            let wet=crate::fluid::water_contains_point(world,mob.pos+Vec3::new(0.,1.74,0.));
            if mob.husk.advance(dt,wet){
                let ids=husk_ids.as_mut().unwrap();
                let seed=loop{let seed=mob.next_rand();if ids.insert((seed&!(1<<63))|1){break seed;}};
                let mut zombie=Mob::new(MobKind::Zombie,mob.pos,seed);
                zombie.yaw=mob.yaw;
                zombie.husk.converted=true;
                outcome.husk_converted.push(mob.pos);
                *mob=zombie;
                return true;
            }
        }
        let def = mob.def();
        mob.age += dt;
        mob.hurt_timer = (mob.hurt_timer - dt).max(0.0);
        mob.attack_cooldown = (mob.attack_cooldown - dt).max(0.0);
        mob.aggro_timer = (mob.aggro_timer - dt).max(0.0);
        mob.teleport_cooldown = (mob.teleport_cooldown - dt).max(0.0);
        mob.shoot_cooldown = (mob.shoot_cooldown - dt).max(0.0);
        // Efeitos de poção no mob: regeneração cura, veneno machuca
        // mas, ao contrário da murcha, não pode matar.
        for (kind, pulses) in mob.effects.tick(dt) {
            match kind {
                EffectKind::Regeneration => {
                    mob.health = (mob.health + pulses as f32).min(def.max_health);
                }
                EffectKind::Poison => {
                    if mob.health > 1.0 {
                        mob.health = (mob.health - pulses as f32*if mob.kind==MobKind::Witch{0.15}else{1.}).max(1.0);
                        mob.hurt_timer = 0.35;
                    }
                }
                EffectKind::Wither => {
                    mob.health -= pulses as f32;
                    mob.hurt_timer = 0.35;
                }
                _ => {}
            }
        }
        if mob.health <= 0.0 {
            outcome.deaths.push(MorteMob {
                slime:mob.slime_size().map(|n|(n,mob.rng)),                pig_saddled:mob.pig_saddled(),
                juvenile: mob.is_juvenile(),
                sheared: mob.is_sheared(),
                wool_color: mob.wool_color(),
                id: mob.id,
                eco_id: mob.eco_id,
                kind: mob.kind,
                pos: mob.pos,
            });
            return false;
        }

        if mob.pig_controlled&&mob.kind==MobKind::Pig{
            plate_contact(mob);return true; // motion/seat already serviced once by App
        }
        let to_player = player_pos - mob.pos;
        let dist_player = to_player.length();
        if mob.kind==MobKind::Witch && world.is_resident(mob.pos.block_pos()){
            let target=witch_target.filter(|_|player_targetable && dist_player<=def.aggro_range);
            mob.tick_witch(world,dt,target,&mut outcome);
        }
        let courtship = mob.courtship_target.filter(|&target| {
            let delta = target - mob.pos;
            matches!(mob.breeding, crate::breeding::AnimalAge::InLove { .. })
                && mob.eco_id.is_none()
                && mob.health.is_finite()
                && mob.hurt_timer <= 0.0
                && dist_player <= 80.0
                && delta.y.abs() <= crate::breeding::COURT_APPROACH_MAX_DY
                && delta.dot(delta) <= crate::breeding::COURT_APPROACH_RANGE.powi(2)
                && world.is_resident(mob.pos.block_pos())
                && world.is_resident(target.block_pos())
        });
        let follow_food = courtship.is_none() && held_food.is_some_and(|item| {
            mob.eco_id.is_none()
                && mob.health.is_finite()
                && mob.hurt_timer <= 0.0
                && mob.aggro_timer <= 0.0
                && dist_player <= FOOD_FOLLOW_RANGE
                && to_player.y.abs() <= FOOD_FOLLOW_MAX_DY
                && crate::breeding::accepts_food(mob.kind,item)&&!mob.armadillo_rolled()
                && world.is_resident(mob.pos.block_pos())
        });
        if (mob.state == MobState::FollowFood && !follow_food)
            || (mob.state == MobState::Courtship && courtship.is_none())
        {
            mob.state = MobState::Idle;
            mob.think_timer = 0.5;
            // Momentum de seguir não vira perseguição residual. Dano
            // recente conserva seu próprio impulso.
            if mob.hurt_timer <= 0.0 {
                mob.vel.x = 0.0;
                mob.vel.z = 0.0;
            }
        }
        if (mob.farm_kept||mob.kind.is_squid()||matches!(mob.kind,MobKind::Wolf|MobKind::Armadillo)) && !world.is_resident(mob.pos.block_pos()) {
            return true; // o curral não some quando seu chunk sai do streaming
        }
        if mob.kind.is_village_mob() || mob.farm_kept || mob.kind.is_squid() || matches!(mob.kind,MobKind::Wolf|MobKind::Armadillo) {
            if dist_player > 80.0 {
                return true; // longe: congela, mas não some
            }
        } else if dist_player > DESPAWN_DIST && !mob.kind.is_squid(){
            return false; // longe demais: despawn sem drop
        }

        if mob.kind.is_squid(){
            if mob.squid_ink_pending{
                outcome.squid_ink.push((mob.pos,mob.kind==MobKind::GlowSquid));
                mob.squid_ink_pending=false;
            }
            if !world.is_resident(mob.pos.block_pos()){return true;}
            mob.tick_squid(world,dt);
            if mob.health<=0.{
                outcome.deaths.push(MorteMob{slime:None,pig_saddled:mob.pig_saddled(),juvenile:false,wool_color:mob.wool_color(),sheared:false,id:mob.id,eco_id:None,kind:mob.kind,pos:mob.pos});
                return false;
            }
            return true;
        }
        if mob.kind == MobKind::Creeper {
            let primed = mob.creeper_fuse_secs > 0.0;
            let reach = if primed { CREEPER_KEEP_RANGE } else { CREEPER_START_RANGE };
            let center = mob.pos + Vec3::new(0.0, 0.85, 0.0);
            let visible = player_targetable && dist_player <= reach
                && voxel_los(world, center, player_pos + Vec3::new(0.0, 0.9, 0.0));
            if !visible {
                mob.creeper_fuse_secs = 0.0;
            } else if dt > 0.0 {
                if !primed {
                    outcome.creeper_ignited.push(center);
                }
                mob.creeper_fuse_secs += dt.min(0.05);
                if mob.creeper_fuse_secs + 1e-5 >= CREEPER_FUSE_SECS {
                    outcome.creeper_explosions.push(center);
                    return false;
                }
            }
        }

        // Zumbi sob céu aberto de dia pega fogo (1 de dano por
        // segundo) — mas não sob chuva, como no clássico.
        let raining_here = precipitating
            && crate::weather::precipitation_at(
                crate::weather::WeatherKind::Rain,
                crate::biome::biome_at(world.seed, mob.pos.x as i32, mob.pos.z as i32),
            ) == crate::weather::Precipitation::Rain;
        if def.burns_in_day && sun_elevation > 0.08 && !raining_here {
            let head = (mob.pos + Vec3::new(0.0, def.height, 0.0)).block_pos();
            if world.get_light(head).0 >= 15 {
                mob.burn_timer += dt;
                if mob.burn_timer >= 1.0 {
                    mob.burn_timer = 0.0;
                    mob.health -= 1.0;
                    mob.hurt_timer = 0.35;
                    if mob.health <= 0.0 {
                        outcome.deaths.push(MorteMob {
                            slime:mob.slime_size().map(|n|(n,mob.rng)),
                pig_saddled:mob.pig_saddled(),
                juvenile: mob.is_juvenile(),
                sheared: mob.is_sheared(),
                wool_color: mob.wool_color(),
                id: mob.id,
                eco_id: mob.eco_id,
                kind: mob.kind,
                pos: mob.pos,
            });
                        return false;
                    }
                }
            }
        }

        // Hostil mais perto (para fuga do aldeão e caça do golem).
        let nearest_hostile = hostiles
            .iter()
            .filter(|(id, _)| *id != mob.id)
            .map(|(id, pos)| (*id, *pos, (*pos - mob.pos).length()))
            .min_by(|a, b| a.2.total_cmp(&b.2));

        let mut wish = Vec3::ZERO;
        let mut speed_scale = 1.0f32;
        // Alvo de golpe mob→mob decidido neste passo.
        let mut strike: Option<(u64, Vec3)> = None;
        let mut graze_probe = false;

        if mob.armadillo_rolled(){mob.state=MobState::Idle;mob.vel.x=0.;mob.vel.z=0.;}
        else if mob.wolf_tamed() {
            if mob.wolf_sitting(){
                mob.state=MobState::Idle;
                if mob.hurt_timer<=0.{mob.vel.x=0.;mob.vel.z=0.;}
            }else{
                // Reuse the existing movement/collision path rather than
                // teleporting across walls. Distances are a QA candidate.
                let (dir,horizontal)=toward(mob.pos,player_pos);
                mob.state=MobState::FollowOwner;
                if horizontal>FOOD_FOLLOW_STOP_DISTANCE{
                    wish=dir;mob.yaw=(-dir.x).atan2(-dir.z);
                }else{mob.vel.x=0.;mob.vel.z=0.;}
            }
        } else if let Some(target) = courtship {
            mob.state = MobState::Courtship;
            let (dir, horizontal) = toward(mob.pos, target);
            if horizontal > 0.001 {
                mob.yaw = (-dir.x).atan2(-dir.z);
            }
            if horizontal > crate::breeding::COURT_STOP_DISTANCE {
                wish = dir;
                speed_scale = 0.85;
            } else {
                mob.vel.x = 0.0;
                mob.vel.z = 0.0;
            }
        } else if follow_food {
            mob.state = MobState::FollowFood;
            let (dir, horizontal) = toward(mob.pos, player_pos);
            if horizontal > 0.001 {
                mob.yaw = (-dir.x).atan2(-dir.z);
            }
            if horizontal > FOOD_FOLLOW_STOP_DISTANCE {
                wish = dir;
                speed_scale = 0.9;
            } else {
                mob.vel.x = 0.0;
                mob.vel.z = 0.0;
            }
        } else if mob.kind == MobKind::Villager {
            let own_work=mob.villager.as_ref().is_some_and(|d|claims.owns_work(mob.id,d));
            if is_day&&matches!(mob.state,MobState::Sleep|MobState::Home){
                mob.state=MobState::Idle;mob.think_timer=0.;
                if let Some(d)=mob.villager.as_mut(){d.target=None;}
            }
            if mob.state==MobState::Work&&!own_work{
                mob.state=MobState::Idle;
                if let Some(d)=mob.villager.as_mut(){d.target=None;}
            }
            if let Some(data) = mob.villager.as_mut() {
                // Descanso das trocas (relógio + condição dia/estação).
                let pos = mob.pos;
                if let Some(clock)=world.restock_clock{
                    crate::village_restock::tick_daily(world,data,pos,dt,is_day&&own_work,clock);
                }else{
                    tick_restock_when(data,dt,is_day,|work|
                        own_work&&crate::village_restock::can_access(world,work,pos));
                }
                // Reserva de POI expira (v13): vaga volta para outro.
                if data.poi_timer > 0.0 {
                    data.poi_timer -= dt;
                    if data.poi_timer <= 0.0 {
                        data.poi = None;
                    }
                }
            }
            let flee_from = if mob.aggro_timer > 0.0 {
                Some(player_pos) // pânico de apanhar: foge do jogador
            } else {
                nearest_hostile
                    .filter(|(_, _, dist)| *dist < 12.0)
                    .map(|(_, pos, _)| pos)
            };
            if let Some(threat) = flee_from {
                mob.state = MobState::Flee;
                if let Some(d)=mob.villager.as_mut(){d.poi_route=None;}
                let (away, _) = toward(threat, mob.pos);
                // Foge para longe da ameaça, com viés para a vila/casa.
                let home = mob
                    .villager
                    .map(|v| block_center(v.home))
                    .unwrap_or(mob.pos);
                let (to_home, home_dist) = toward(mob.pos, home);
                wish = if home_dist > 3.0 {
                    (away + to_home * 0.6).normalized()
                } else {
                    away
                };
                speed_scale = 1.45;
            } else if !is_day {
                // Rota real até o leito reivindicado; usar a direção
                // do próximo waypoint, nunca teleportar o aldeão.
                if let Some(head)=mob.villager.as_ref().and_then(|d|claims.bed_for(world,mob.id,d)){
                    let d=mob.villager.as_mut().unwrap();
                    match crate::village_nav::follow(world,mob.pos,head,crate::village_nav::Purpose::Bed,
                        &mut d.poi_route,&mut d.poi_route_retry,dt,&mut claims.nav){
                        crate::village_nav::Follow::Arrived=>{mob.state=MobState::Sleep;mob.vel.x=0.;mob.vel.z=0.;}
                        crate::village_nav::Follow::Move(dir)=>{mob.state=MobState::Home;wish=dir;}
                        crate::village_nav::Follow::OpenDoor(door)=>{mob.state=MobState::Home;mob.vel.x=0.;mob.vel.z=0.;if !outcome.door_toggles.contains(&door){outcome.door_toggles.push(door);}}
                        crate::village_nav::Follow::Wait=>{mob.state=MobState::Home;mob.vel.x=0.;mob.vel.z=0.;}
                    }
                }else{
                    mob.state=MobState::Idle;mob.vel.x=0.;mob.vel.z=0.;
                    if let Some(d)=mob.villager.as_mut(){d.target=None;d.poi_route=None;}
                }
            } else if let Some(target)=mob.villager_court_target.filter(|p|{
                world.villager_breed.is_some()&&world.is_resident(p.block_pos())&&(mob.pos-*p).length()<8.
            }){
                // Mesmo alvo de contato (Java speed 0.5, distância 2);
                // movimento e colisão existentes, não altera posição.
                mob.state=MobState::Courtship;
                let (dir,dist)=toward(mob.pos,target);
                if dist>0.001{mob.yaw=(-dir.x).atan2(-dir.z);}
                if dist>2.{wish=dir;speed_scale=0.5;}
                else{mob.vel.x=0.;mob.vel.z=0.;}
            } else {
                // Dia: decisão por temporizador — passear pela vila,
                // visitar a estação ou ficar parado.
                mob.think_timer -= dt;
                // Não abandona o caminho a cada curto timer de passeio.
                let going_to_work=mob.state==MobState::Work&&own_work&&mob.villager.as_ref()
                    .is_some_and(|d|!crate::village_nav::at_access(world,mob.pos,d.workstation,crate::village_nav::Purpose::Work));
                if mob.think_timer <= 0.0&&!going_to_work {
                    mob.think_timer = 2.5 + mob.rand_f32() * 3.5;
                    // Aquisição e perda de estação já foram conciliadas
                    // antes da IA, preservando prioridade e exclusividade.
                    let roll = mob.rand_f32();
                    let wander_angle = mob.rand_f32() * std::f32::consts::TAU;
                    let wander_radius = 4.0 + mob.rand_f32() * 14.0;
                    let mob_y = mob.pos.y;
                    // POI desejado pela rotina (v13): fazendeiro vai à
                    // plantação, todo mundo se reúne na praça ao
                    // entardecer (sol baixo mas ainda dia), mercado e
                    // curral entram no passeio. Posições derivam do
                    // centro da vila (mesmos deslocamentos do plano).
                    let desired_poi = mob.villager.and_then(|data| {
                        let c = data.village_center;
                        let poi = |kind: PoiKind, dx: i32, dz: i32| Poi {
                            kind,
                            pos: IVec3::new(c.x + dx, c.y + 1, c.z + dz),
                        };
                        if sun_elevation < 0.22 {
                            Some(poi(PoiKind::Meeting, 0, 0))
                        } else if data.profession == Some(Profession::Farmer) && roll < 0.45 {
                            Some(poi(PoiKind::Farm, 13, 13))
                        } else if roll < 0.55 {
                            Some(poi(PoiKind::Market, 12, -12))
                        } else if roll < 0.65 {
                            Some(poi(PoiKind::Pen, -13, 13))
                        } else {
                            None
                        }
                    });
                    // Reserva: vaga livre (capacidade do tipo) ou já
                    // era dele. Sem vaga, cai no passeio comum.
                    let poi_granted = desired_poi.filter(|poi| {
                        let taken = claimed_pois
                            .iter()
                            .filter(|(k, p, owner)| {
                                *k == poi.kind && *p == poi.pos && *owner != mob.id
                            })
                            .count();
                        taken < poi.kind.capacity()
                    });
                    if let Some(data) = mob.villager.as_mut() {
                        data.poi = poi_granted;
                        data.poi_timer = if poi_granted.is_some() { 30.0 } else { 0.0 };
                        if let Some(poi) = poi_granted {
                            let center = block_center(poi.pos);
                            data.target = Some(Vec3::new(
                                center.x + wander_angle.cos() * 1.5,
                                mob_y,
                                center.z + wander_angle.sin() * 1.5,
                            ));
                            mob.state = MobState::Wander;
                        } else if roll < 0.40 {
                            // Passeio ao redor do centro da vila.
                            let center = block_center(data.village_center);
                            data.target = Some(Vec3::new(
                                center.x + wander_angle.cos() * wander_radius,
                                mob_y,
                                center.z + wander_angle.sin() * wander_radius,
                            ));
                            mob.state = MobState::Wander;
                        } else if roll < 0.75 && own_work {
                            data.target = Some(block_center(data.workstation));
                            mob.state = MobState::Work;
                        } else {
                            data.target = None;
                            mob.state = MobState::Idle;
                        }
                    }
                }
                if mob.state==MobState::Work&&own_work{
                    let d=mob.villager.as_mut().unwrap();
                    match crate::village_nav::follow(world,mob.pos,d.workstation,crate::village_nav::Purpose::Work,
                        &mut d.poi_route,&mut d.poi_route_retry,dt,&mut claims.nav){
                        crate::village_nav::Follow::Move(dir)=>wish=dir,
                        crate::village_nav::Follow::OpenDoor(door)=>{mob.vel.x=0.;mob.vel.z=0.;if !outcome.door_toggles.contains(&door){outcome.door_toggles.push(door);}},
                        crate::village_nav::Follow::Arrived|crate::village_nav::Follow::Wait=>{mob.vel.x=0.;mob.vel.z=0.;}
                    }
                }else if let Some(target)=mob.villager.and_then(|v|v.target){
                    if let Some(d)=mob.villager.as_mut(){d.poi_route=None;}
                    let (dir,dist)=toward(mob.pos,target);
                    if dist>1.2{wish=dir;}else{mob.state=MobState::Idle;}
                }
            }
        } else if mob.kind == MobKind::Golem {
            let center = mob.home_center.map(block_center).unwrap_or(mob.pos);
            match nearest_hostile.filter(|(_, _, dist)| *dist < 20.0) {
                Some((id, pos, dist)) => {
                    mob.state = MobState::Chase;
                    let (dir, _) = toward(mob.pos, pos);
                    wish = dir;
                    if dist <= def.attack_range && mob.attack_cooldown <= 0.0 {
                        mob.attack_cooldown = def.attack_cooldown_secs;
                        strike = Some((id, dir));
                    }
                }
                None => {
                    let (dir, dist) = toward(mob.pos, center);
                    if dist > 22.0 {
                        mob.state = MobState::Home;
                        wish = dir;
                    } else {
                        mob.think_timer -= dt;
                        if mob.think_timer <= 0.0 {
                            mob.think_timer = 2.0 + mob.rand_f32() * 3.0;
                            if mob.rand_f32() < 0.6 {
                                mob.state = MobState::Wander;
                                let a = mob.rand_f32() * std::f32::consts::TAU;
                                mob.wander_dir = Vec3::new(a.cos(), 0.0, a.sin());
                            } else {
                                mob.state = MobState::Idle;
                            }
                        }
                        if mob.state == MobState::Wander {
                            wish = mob.wander_dir;
                        }
                    }
                }
            }
        } else {
            // Mob comum: hostil/neutro bravo persegue; resto passeia.
            // Zumbi prefere aldeão mais perto que o jogador (clássico).
            let villager_target = if matches!(mob.kind,MobKind::Zombie|MobKind::Husk) {
                villagers
                    .iter()
                    .map(|(id, pos)| (*id, *pos, (*pos - mob.pos).length()))
                    .filter(|(_, pos, dist)| {
                        *dist <= def.aggro_range && (pos.y - mob.pos.y).abs() < 8.0
                    })
                    .min_by(|a, b| a.2.total_cmp(&b.2))
                    .filter(|(_, _, dist)| *dist < dist_player || !player_targetable)
            } else {
                None
            };
            let height_window = if matches!(mob.kind, MobKind::Blaze | MobKind::Enderman | MobKind::Ghast) {
                16.0
            } else {
                8.0
            };
            let chasing_player = (def.hostile || mob.aggro_timer > 0.0)
                && player_targetable
                && dist_player <= def.aggro_range
                && (to_player.y).abs() < height_window;
            if let Some((id, pos, dist)) = villager_target {
                mob.state = MobState::Chase;
                let (dir, _) = toward(mob.pos, pos);
                wish = dir;
                if dist <= def.attack_range && mob.attack_cooldown <= 0.0 {
                    mob.attack_cooldown = def.attack_cooldown_secs;
                    strike = Some((id, dir));
                }
            } else if chasing_player {
                mob.state = MobState::Chase;
                let toward_player = Vec3::new(to_player.x, 0.0, to_player.z).normalized();
                if mob.kind == MobKind::Creeper {
                    wish = if mob.creeper_fuse_secs > 0.0 { Vec3::ZERO } else { toward_player };
                } else if mob.kind == MobKind::Witch {
                    // Same stop criterion from Java: five consecutive visible ticks
                    // AND squared distance <= attack-radius squared. Navigation
                    // uses the shared bounded collision solver, with doors closed.
                    if mob.witch.drink.active.is_some()||crate::witch::stop_navigation(to_player.dot(to_player),mob.witch_seen){
                        mob.witch_route=None;wish=Vec3::ZERO;
                    }else if mob.witch_seen>0{
                        // Unobstructed direction; existing physics and step solver.
                        mob.witch_route=None;wish=toward_player;
                    }else{
                        use crate::village_nav::{Follow,Purpose,follow};
                        wish=match follow(world,mob.pos,player_pos.block_pos(),Purpose::Pursuit,
                            &mut mob.witch_route,&mut mob.witch_retry,dt,&mut witch_nav){
                            Follow::Move(dir)=>dir,_=>Vec3::ZERO,
                        };
                    }
                } else if matches!(mob.kind,MobKind::Skeleton|MobKind::Stray) {
                    let horizontal = Vec3::new(to_player.x, 0.0, to_player.z).length();
                    wish = if horizontal < 5.0 {
                        toward_player * -1.0
                    } else if horizontal > 12.0 {
                        toward_player
                    } else if mob.id & 1 == 0 {
                        Vec3::new(-toward_player.z, 0.0, toward_player.x)
                    } else {
                        Vec3::new(toward_player.z, 0.0, -toward_player.x)
                    };
                    if mob.shoot_cooldown <= 0.0 {
                        let from = mob.pos + Vec3::new(0.0, 1.55, 0.0);
                        let target = player_pos + Vec3::new(0.0, 0.9, 0.0);
                        let sight = target - from;
                        // Backoff curto evita raycast a cada frame atrás de uma parede.
                        mob.shoot_cooldown = 0.25;
                        if dist_player <= 16.0 && sight.length() > 0.1
                            && crate::raycast::raycast_solid(world, from, sight, sight.length()).is_none()
                        {
                            mob.shoot_cooldown = 1.5;
                            let mut arrow=Projectile::skeleton_arrow(from,target).with_origin(crate::endgame::ProjectileOrigin::Mob{kind:mob.kind,id:mob.id});
                            if mob.kind==MobKind::Stray{arrow.arrow_effect=Some(crate::tipped_arrow::stray_effect());}
                            outcome.projectiles.push(arrow);
                        }
                    }
                } else if mob.kind == MobKind::Ghast {
                    // Ghast mantém distância longa e atira bola de
                    // fogo lenta (dá para desviar/devolver no futuro).
                    let horizontal = (to_player.x * to_player.x + to_player.z * to_player.z).sqrt();
                    wish = if horizontal < 14.0 {
                        toward_player * -1.0
                    } else if horizontal > 26.0 {
                        toward_player
                    } else {
                        Vec3::new(-toward_player.z, 0.0, toward_player.x)
                    };
                    if mob.shoot_cooldown <= 0.0 && dist_player <= 40.0 {
                        mob.shoot_cooldown = 3.5;
                        let from = mob.pos + Vec3::new(0.0, 1.6, 0.0);
                        let target = player_pos + Vec3::new(0.0, 0.9, 0.0);
                        outcome.projectiles.push(Projectile::new(
                            ProjectileKind::GhastFireball,
                            from,
                            (target - from).normalized() * 11.0,
                            6.0,
                        ).with_origin(crate::endgame::ProjectileOrigin::Mob{kind:mob.kind,id:mob.id}));
                    }
                } else if mob.kind == MobKind::Blaze {
                    // Blaze mantém distância de tiro e strafes devagar.
                    let horizontal = (to_player.x * to_player.x + to_player.z * to_player.z).sqrt();
                    wish = if horizontal < 9.0 {
                        toward_player * -1.0
                    } else if horizontal > 16.0 {
                        toward_player
                    } else {
                        Vec3::new(-toward_player.z, 0.0, toward_player.x)
                    };
                    if mob.shoot_cooldown <= 0.0 && dist_player <= 26.0 {
                        mob.shoot_cooldown = 2.5;
                        let from = mob.pos + Vec3::new(0.0, 1.3, 0.0);
                        let target = player_pos + Vec3::new(0.0, 0.9, 0.0);
                        outcome.projectiles.push(Projectile::new(
                            ProjectileKind::BlazeFireball,
                            from,
                            (target - from).normalized() * 14.0,
                            5.0,
                        ).with_origin(crate::endgame::ProjectileOrigin::Mob{kind:mob.kind,id:mob.id}));
                    }
                } else if mob.kind == MobKind::Enderman {
                    wish = toward_player;
                    // Teleporta ao apanhar ou se o jogador está longe:
                    // some e reaparece perto (sem pathfinding).
                    if mob.teleport_cooldown <= 0.0
                        && (mob.hurt_timer > 0.15 || dist_player > 12.0)
                    {
                        if let Some(dest) = enderman_teleport_target(mob, world, player_pos) {
                            mob.pos = dest;
                            mob.vel = Vec3::ZERO;
                            mob.teleport_cooldown = 4.0;
                        } else {
                            mob.teleport_cooldown = 1.0;
                        }
                    }
                } else {
                    wish = toward_player;
                }
            } else {
                let previous_think = mob.think_timer;
                mob.think_timer -= dt;
                if mob.think_timer <= 0.0 {
                    mob.think_timer = 1.5 + mob.rand_f32() * 2.5;
                    let roll = mob.rand_f32();
                    if def.hostile || def.neutral {
                        if roll < 0.6 {
                            mob.state = MobState::Wander;
                            let a = mob.rand_f32() * std::f32::consts::TAU;
                            mob.wander_dir = Vec3::new(a.cos(), 0.0, a.sin());
                        } else {
                            mob.state = MobState::Idle;
                        }
                    } else if roll < 0.45 {
                        mob.state = MobState::Wander;
                        let a = mob.rand_f32() * std::f32::consts::TAU;
                        mob.wander_dir = Vec3::new(a.cos(), 0.0, a.sin());
                    } else if roll < 0.75 {
                        mob.state = MobState::Graze;
                        graze_probe = mob.is_sheared();
                    } else {
                        mob.state = MobState::Idle;
                    }
                }
                // Reavalia após parar sobre o pasto, no máximo a cada 250 ms.
                graze_probe |= mob.is_sheared() && mob.state == MobState::Graze
                    && (previous_think * 4.0).floor() != (mob.think_timer * 4.0).floor();
                wish = match mob.state {
                    MobState::Wander => mob.wander_dir,
                    _ => Vec3::ZERO,
                };
            }
        }

        if let Some((target_id, dir)) = strike {
            outcome.mob_hits.push((target_id, (def.damage + mob.effects.attack_bonus()).max(0.0), dir));
        }
        if matches!(mob.kind,MobKind::Skeleton|MobKind::Stray|MobKind::Witch) && mob.state == MobState::Chase {
            mob.yaw = (-to_player.x).atan2(-to_player.z);
        } else if wish.length() > 0.0 {
            mob.yaw = (-wish.x).atan2(-wish.z);
        }

        // Física: gravidade, andar, pular bloco de 1 de altura se barrado.
        // Knockback decai em vez de ser apagado pelo controle direto.
        let mut slime_jump=false;
        if mob.kind.is_slime(){
            let mut state=mob.slime;
            slime_jump=state.advance(dt,mob.kind,mob.state==MobState::Chase,||mob.next_rand()as u32);
            if state.grounded&&!slime_jump{wish=Vec3::ZERO;mob.vel.x=0.;mob.vel.z=0.;}
            mob.slime=state;
        }
        let speed = if mob.kind==MobKind::Witch&&mob.witch.drink.active.is_some(){0.}
            else{def.speed * speed_scale * mob.effects.speed_multiplier()};
        // Correnteza empurra mob também (fonte parada, não); quem
        // voa não é empurrado. O knockback desconta o fluxo do
        // passo anterior para não acumular empurrão sobre empurrão.
        let flow = if matches!(mob.kind, MobKind::Blaze | MobKind::Ghast) {
            Vec3::ZERO
        } else {
            crate::fluid::water_contact_body(world, mob.pos, def.half_width, def.height)
        };
        let kb_decay = (1.0 - dt * 8.0).max(0.0);
        let knock_x = (mob.vel.x - wish.x * speed - flow.x) * kb_decay;
        let knock_z = (mob.vel.z - wish.z * speed - flow.z) * kb_decay;
        mob.vel.x = wish.x * speed + knock_x + flow.x;
        mob.vel.z = wish.z * speed + knock_z + flow.z;
        if matches!(mob.kind, MobKind::Blaze | MobKind::Ghast) {
            // Voo contido: paira acima dos pés do jogador quando
            // persegue; fora disso mantém a altura com balanço leve.
            let hover_offset = if mob.kind == MobKind::Ghast { 4.5 } else { 2.2 };
            let hover_y = if mob.state == MobState::Chase {
                player_pos.y + hover_offset
            } else {
                mob.pos.y
            };
            let bob = (mob.age * 3.0).sin() * 0.35;
            mob.vel.y = ((hover_y + bob - mob.pos.y) * 2.2).clamp(-4.0, 4.0);
        } else {
            mob.vel.y = (mob.vel.y - 32.0 * dt).max(-55.0) + flow.y * dt * 6.0;
        }
        if slime_jump{mob.vel.y=crate::slime::jump_velocity(mob.kind,mob.slime.size);}
        // Java LivingEntity.handleOnClimbable: +/-0.15 blocks/tick
        // laterally and downward capped at -0.15. Our velocities are blocks/s.
        let cave_was_climbing=mob.kind==MobKind::CaveSpider&&mob.cave_climbing;
        if cave_was_climbing{mob.vel=crate::cave_spider::clamp_climb(mob.vel);}
        let before = mob.pos;
        let step_height = if mob.kind.is_village_mob() { 1.02 } else { 0.6 };
        let (pos, vel, on_ground, hit_wall) =
            move_aabb(world, mob.pos, mob.vel, def.half_width, def.height, dt, step_height);
        mob.pos = pos;
        mob.vel = vel;
        if mob.kind.is_slime(){mob.slime.land(on_ground);}
        if mob.kind==MobKind::CaveSpider{
            // Spider.tick publishes horizontal collision as climbing; the
            // previous flag applies to this movement, not a remote wall probe.
            mob.cave_climbing=hit_wall;
            if cave_was_climbing&&hit_wall{mob.vel.y=crate::cave_spider::CLIMB_LIFT;}
        }
        if graze_probe {
            if let Some(request) = crate::shearing::graze_request(mob, world) {
                outcome.wool_grazes.push(request);
            }
        }
        // Durante a atração não pule uma barreira ao bater nela: use a
        // física existente para degraus e aguarde passagem desobstruída.
        if hit_wall && on_ground && !mob.kind.is_slime() && mob.kind!=MobKind::CaveSpider && wish.length() > 0.0 && !follow_food && courtship.is_none() {
            // Aldeão/golem abre porta fechada no caminho em vez de pular
            // contra ela (a casca alterna o bloco).
            let front = (mob.pos + wish * 0.9).block_pos();
            let door_below = door_info(world.get_block(front))
                .map(|(upper, open, _)| (upper, open));
            let door_above = door_info(
                world.get_block(IVec3::new(front.x, front.y + 1, front.z)),
            )
            .map(|(upper, open, _)| (upper, open));
            let closed_door = match (door_below, door_above) {
                (Some((false, false)), _) => Some(front),
                (_, Some((false, false))) => {
                    Some(IVec3::new(front.x, front.y + 1, front.z))
                }
                _ => None,
            };
            if mob.kind.is_village_mob() {
                if let Some(door) = closed_door {
                    if !outcome.door_toggles.contains(&door) {
                        outcome.door_toggles.push(door);
                    }
                } else {
                    mob.vel.y = 8.5;
                }
            } else if !matches!(mob.kind, MobKind::Blaze | MobKind::Ghast) {
                mob.vel.y = 8.5; // pula o degrau (sem pathfinding)
            }
        }
        let moved = mob.pos - before;
        mob.walk_phase += (moved.x * moved.x + moved.z * moved.z).sqrt() * 2.2;
        // Coelho se move pulando: no chão e querendo andar, salta.
        if mob.kind == MobKind::Rabbit && on_ground && wish.length() > 0.0 {
            mob.vel.y = 5.2;
        }

        // Golpe no jogador com cooldown.
        if (def.hostile || mob.aggro_timer > 0.0)
            && player_targetable
            && !matches!(mob.kind, MobKind::Skeleton | MobKind::Stray | MobKind::Creeper | MobKind::Wolf | MobKind::Witch)
            && if mob.kind.is_slime(){
                let player=Aabb{min:player_pos+Vec3::new(-0.3,0.,-0.3),max:player_pos+Vec3::new(0.3,1.8,0.3)};
                let eye=mob.pos+Vec3::new(0.,def.height*0.625,0.);
                let sight=player_pos+Vec3::new(0.,1.62,0.)-eye;
                // Slime playerTouch must originate in physical contact;
                // no arbitrary radius-based melee before touching.
                def.damage>0.&&mob.aabb().intersects(player)
                    &&crate::raycast::raycast_collision(world,eye,sight,sight.length()).is_none()
            }else{dist_player<=def.attack_range}
            && mob.attack_cooldown <= 0.0
        {
            mob.attack_cooldown = def.attack_cooldown_secs;
            let damage = (def.damage + mob.effects.attack_bonus()).max(0.0);
            let dir = Vec3::new(to_player.x, 0.0, to_player.z).normalized();
            outcome.add_player_strike(PlayerStrike {
                source: mob.pos,
                damage,
                knockback: dir * 7.0 + Vec3::new(0.0, 3.0, 0.0),
                husk_unarmed:mob.kind==MobKind::Husk,
                cave_spider_bite:mob.kind==MobKind::CaveSpider,
                wither_secs: if mob.kind == MobKind::WitherSkeleton {
                    crate::wither::WITHER_EFFECT_SECS
                } else { 0.0 },
            });
        }
        if mob.eco_id.is_none() && mob.health.is_finite() && mob.health > 0.0 {
            plate_contact(mob);
        }
        if mob.kind == MobKind::Chicken && !mob.is_juvenile() && mob.eco_id.is_none()
            && mob.health.is_finite() && mob.health > 0.0 && dt > 0.0
            && world.is_resident(mob.pos.block_pos())
        {
            mob.egg_left_secs -= f64::from(dt);
            if mob.egg_left_secs <= 0.0 {
                mob.egg_left_secs += chicken_egg_delay(mob.next_rand());
                outcome.eggs_laid.push(EggDrop { chicken_id: mob.id, pos: mob.pos });
            }
        }
        true
    });
    outcome
}

/// Gerador de spawns: tenta de tempos em tempos, respeitando tetos,
/// distância e luz. RNG próprio determinístico a partir da seed.
pub struct Spawner {
    timer: f32,
    rng: u64,
}

impl Spawner {
    pub fn new(seed: u64) -> Self {
        Self { timer: 1.0, rng: seed ^ 0x5EED_5EED | 1 }
    }

    fn next_rand(&mut self) -> u64 {
        let mut x = self.rng;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// Spawn na dimensão infernal: porco-zumbi sobre chão sólido
    /// perto da altura do jogador (a superfície lá é o teto, então a
    /// busca é local, não `surface_height`). Nunca dentro de lava.
    fn tick_infernal(
        &mut self,
        world: &World,
        mobs: &[Mob],
        player_pos: Vec3,
        hostile_cap: usize,
    ) -> Option<Mob> {
        // Perto da fortaleza infernal, o gerador cospe blaze (teto
        // próprio de 4): é a fonte da vara/pó da progressão final.
        let fortress = infernal_fortress_center(world.seed);
        let fortress_dist = ((fortress.x as f32 - player_pos.x).powi(2)
            + (fortress.z as f32 - player_pos.z).powi(2))
        .sqrt();
        let blazes = mobs.iter().filter(|m| m.kind == MobKind::Blaze).count();
        if fortress_dist < 44.0 && blazes < 4.min(hostile_cap) && self.next_rand() % 2 == 0 {
            for spawner in crate::endgame::blaze_spawner_positions(fortress) {
                // O alcance é tridimensional e centrado em cada gerador,
                // não no centro da fortaleza. A torre distante não pode
                // consumir a tentativa da que o jogador está visitando.
                let delta = player_pos - (block_center(spawner) + Vec3::new(0.0, 0.5, 0.0));
                if delta.dot(delta) >= 16.0 * 16.0 {
                    continue;
                }
                if world.get_block(spawner) != crate::block::BLAZE_SPAWNER {
                    continue;
                }
                let pos = Vec3::new(
                    spawner.x as f32 + 0.5,
                    spawner.y as f32 + 1.0,
                    spawner.z as f32 + 0.5,
                );
                if !world.is_solid(pos.block_pos()) {
                    let seed = self.next_rand();
                    return Some(Mob::new(MobKind::Blaze, pos, seed));
                }
            }
        }
        // Esqueleto wither: patrulha a plataforma da fortaleza
        // (teto próprio de 3) — fonte do crânio do chefe.
        let skeletons = mobs.iter().filter(|m| m.kind == MobKind::WitherSkeleton).count();
        if fortress_dist < 44.0 && skeletons < 3.min(hostile_cap) && self.next_rand() % 2 == 0 {
            for _ in 0..8 {
                let dx = (self.next_rand() % 29) as i32 - 14;
                let dz = (self.next_rand() % 15) as i32 - 7;
                let feet = IVec3::new(fortress.x + dx, fortress.y + 1, fortress.z + dz);
                let floor = IVec3::new(feet.x, feet.y - 1, feet.z);
                let free = (0..=2).all(|dy| {
                    !world.is_solid(IVec3::new(feet.x, feet.y + dy, feet.z))
                });
                if world.get_block(floor) == crate::block::INFERNAL_BRICKS && free {
                    let seed = self.next_rand();
                    return Some(Mob::new(
                        MobKind::WitherSkeleton,
                        Vec3::new(feet.x as f32 + 0.5, feet.y as f32, feet.z as f32 + 0.5),
                        seed,
                    ));
                }
            }
        }
        // Ghast: voador raro do infernal (teto 2), nasce no ar perto
        // do jogador, fora de bloco/lava — fonte da lágrima.
        let ghasts = mobs.iter().filter(|m| m.kind == MobKind::Ghast).count();
        if hostile_cap > 0 && ghasts < 2 && self.next_rand() % 100 < 22 {
            for _ in 0..8 {
                let angle = (self.next_rand() % 6283) as f32 / 1000.0;
                let dist = 20.0 + (self.next_rand() % 1400) as f32 / 100.0;
                let pos = Vec3::new(
                    player_pos.x + angle.cos() * dist,
                    player_pos.y + 5.0 + (self.next_rand() % 600) as f32 / 100.0,
                    player_pos.z + angle.sin() * dist,
                );
                let cell = pos.block_pos();
                let free = (0..=3).all(|dy| {
                    let c = IVec3::new(cell.x, cell.y + dy, cell.z);
                    !world.is_solid(c) && !crate::block::is_lava(world.get_block(c))
                });
                if free {
                    let seed = self.next_rand();
                    return Some(Mob::new(MobKind::Ghast, pos, seed));
                }
            }
        }
        let count = mobs.iter().filter(|m| m.kind == MobKind::PigZombie).count();
        if count >= hostile_cap {
            return None;
        }
        for _ in 0..8 {
            let angle = (self.next_rand() % 6283) as f32 / 1000.0;
            let dist = 16.0 + (self.next_rand() % 1600) as f32 / 100.0;
            let x = (player_pos.x + angle.cos() * dist).floor() as i32;
            let z = (player_pos.z + angle.sin() * dist).floor() as i32;
            let top = (player_pos.y as i32 + 14).min(crate::chunk::WORLD_HEIGHT - 3);
            let bottom = (player_pos.y as i32 - 28).max(2);
            for ground in (bottom..=top).rev() {
                let below = IVec3::new(x, ground, z);
                let feet = IVec3::new(x, ground + 1, z);
                let head = IVec3::new(x, ground + 2, z);
                if !world.is_solid(below)
                    || world.is_solid(feet)
                    || world.is_solid(head)
                    || crate::block::is_lava(world.get_block(feet))
                    || crate::block::is_lava(world.get_block(below))
                {
                    continue;
                }
                // Chão infernal de verdade (não teto de caverna fina
                // nem plataforma de portal): rocha/areia/cascalho/magma.
                if !matches!(
                    world.get_block(below),
                    crate::block::NETHERRACK
                        | crate::block::SOUL_SAND
                        | crate::block::GRAVEL
                        | crate::block::MAGMA
                        | crate::block::CRIMSON_LEAVES
                ) {
                    continue;
                }
                let seed = self.next_rand();
                return Some(Mob::new(
                    MobKind::PigZombie,
                    Vec3::new(x as f32 + 0.5, ground as f32 + 1.0, z as f32 + 0.5),
                    seed,
                ));
            }
        }
        None
    }

    /// Spawn na dimensão final: enderman sobre a pedra do vazio da
    /// ilha (anel de 18–36, teto próprio), sem dia/noite.
    fn tick_final(
        &mut self,
        world: &World,
        mobs: &[Mob],
        player_pos: Vec3,
        hostile_cap: usize,
    ) -> Option<Mob> {
        let count = mobs.iter().filter(|m| m.kind == MobKind::Enderman).count();
        if count >= hostile_cap.min(6) {
            return None;
        }
        for _ in 0..8 {
            let angle = (self.next_rand() % 6283) as f32 / 1000.0;
            let dist = 18.0 + (self.next_rand() % 1800) as f32 / 100.0;
            let x = (player_pos.x + angle.cos() * dist).floor() as i32;
            let z = (player_pos.z + angle.sin() * dist).floor() as i32;
            let ground = world.surface_height(x, z);
            if ground < 1 || world.get_block(IVec3::new(x, ground, z)) != VOID_STONE {
                continue;
            }
            let free = (1..=3).all(|dy| !world.is_solid(IVec3::new(x, ground + dy, z)));
            if !free {
                continue;
            }
            let seed = self.next_rand();
            return Some(Mob::new(
                MobKind::Enderman,
                Vec3::new(x as f32 + 0.5, ground as f32 + 1.0, z as f32 + 0.5),
                seed,
            ));
        }
        None
    }

    /// Tenta spawnar com o teto hostil padrão (`MAX_HOSTILE`); é o
    /// comportamento histórico, sem dificuldade. Ver `tick_difficulty`.
    pub fn tick(
        &mut self,
        world: &World,
        mobs: &[Mob],
        player_pos: Vec3,
        sun_elevation: f32,
        dt: f32,
    ) -> Option<Mob> {
        self.tick_difficulty(world, mobs, player_pos, sun_elevation, dt, MAX_HOSTILE)
    }

    /// Tenta spawnar; devolve o mob novo se conseguiu. Passivo nasce de
    /// dia sobre grama; hostil nasce de noite (ou no escuro) sobre sólido,
    /// num anel de 18–36 blocos do jogador — perto o bastante para o
    /// jogador ver, longe o bastante para não nascer na cara dele.
    ///
    /// `hostile_cap` é o teto de hostis da dificuldade (ver
    /// `shell::Difficulty::hostile_cap`): vale no principal, no
    /// infernal (porco-zumbi e blaze, este com teto próprio de 4) e na
    /// final (enderman, teto `min(hostile_cap, 6)`). Com
    /// `hostile_cap == 0` (pacífico) nenhum hostil nasce em dimensão
    /// nenhuma, mas o passivo diurno continua nascendo normalmente.
    pub fn tick_difficulty(
        &mut self,
        world: &World,
        mobs: &[Mob],
        player_pos: Vec3,
        sun_elevation: f32,
        dt: f32,
        hostile_cap: usize,
    ) -> Option<Mob> {
        self.tick_difficulty_passivos(world, mobs, player_pos, sun_elevation, dt, hostile_cap, true)
    }

    /// Como `tick_difficulty`, podendo desligar o spawn passivo
    /// espontâneo: com o ecossistema ligado, ovelha/porco/coelho vêm
    /// da população regional (projeção), não do spawner — senão haveria
    /// duas populações visíveis e a caça do jogador não fecharia a
    /// conta. Hostil continua igual.
    #[allow(clippy::too_many_arguments)]
    pub fn tick_difficulty_passivos(
        &mut self,
        world: &World,
        mobs: &[Mob],
        player_pos: Vec3,
        sun_elevation: f32,
        dt: f32,
        hostile_cap: usize,
        passivos: bool,
    ) -> Option<Mob> {
        self.timer -= dt;
        if self.timer > 0.0 {
            return None;
        }
        self.timer = 2.0;
        if world.dimension == Dimension::Infernal {
            return self.tick_infernal(world, mobs, player_pos, hostile_cap);
        }
        if world.dimension == Dimension::Final {
            return self.tick_final(world, mobs, player_pos, hostile_cap);
        }
        let passive = mobs.iter().filter(|m| matches!(m.kind, MobKind::Pig | MobKind::Sheep | MobKind::Rabbit | MobKind::Cow | MobKind::Chicken | MobKind::MooshroomRed | MobKind::MooshroomBrown)).count();
        let hostile = mobs
            .iter()
            .filter(|m| m.def().hostile || m.kind == MobKind::Enderman)
            .count();
        let is_day = sun_elevation > 0.05;
        // De dia tenta passivo; de noite, hostil. No crepúsculo, os dois.
        // Teto 0 (pacífico) nunca quer hostil: cai no passivo diurno.
        let want_hostile = if is_day {
            (passive >= MAX_PASSIVE || !passivos) && hostile < hostile_cap && sun_elevation < 0.35
        } else {
            hostile < hostile_cap
        };
        let kind = if want_hostile {
            // Noite no principal: zumbi, aranha, esqueleto e enderman.
            // Preserve a chance existente de pérola e de aranha.
            let roll = self.next_rand() % 100;
            if roll < 18 {
                MobKind::Enderman
            } else if roll < 45 {
                MobKind::Spider
            } else if roll < 65 {
                MobKind::Skeleton
            } else if roll < 85 {
                MobKind::Creeper
            } else {
                MobKind::Zombie
            }
        } else if passivos && passive < MAX_PASSIVE && sun_elevation > -0.1 {
            // Mesmo teto para os cinco passivos do jogo-base.
            match self.next_rand() % 5 {
                0 => MobKind::Pig,
                1 => MobKind::Sheep,
                2 => MobKind::Rabbit,
                3 => MobKind::Cow,
                _ => MobKind::Chicken,
            }
        } else {
            return None;
        };

        for _ in 0..6 {
            let angle = (self.next_rand() % 6283) as f32 / 1000.0;
            let dist = 18.0 + (self.next_rand() % 1800) as f32 / 100.0;
            let x = (player_pos.x + angle.cos() * dist).floor() as i32;
            let z = (player_pos.z + angle.sin() * dist).floor() as i32;
            let ground = world.surface_height(x, z);
            if ground < 1 {
                continue;
            }
            let below = IVec3::new(x, ground, z);
            let feet = IVec3::new(x, ground + 1, z);
            let head = IVec3::new(x, ground + 2, z);
            if world.is_solid(feet) || world.is_solid(head) {
                continue;
            }
            // Enderman é alto: precisa do terceiro bloco livre também.
            if kind == MobKind::Enderman
                && world.is_solid(IVec3::new(x, ground + 3, z))
            {
                continue;
            }
            // Não nasce dentro d'água/lava.
            let feet_block = world.get_block(feet);
            if feet_block == crate::block::WATER || feet_block == crate::block::LAVA {
                continue;
            }
            match kind {
                MobKind::Pig | MobKind::Sheep | MobKind::Rabbit | MobKind::Cow | MobKind::Chicken => {
                    if world.get_block(below) != GRASS {
                        continue;
                    }
                }
                MobKind::PigZombie | MobKind::Villager | MobKind::Golem | MobKind::Blaze | MobKind::Ghast | MobKind::WitherSkeleton | MobKind::Squid | MobKind::GlowSquid | MobKind::MooshroomRed | MobKind::MooshroomBrown | MobKind::Wolf | MobKind::Armadillo | MobKind::Witch | MobKind::Slime | MobKind::MagmaCube | MobKind::Husk | MobKind::CaveSpider | MobKind::Stray => {
                    // Não nasce pelo spawner comum (infernal/vila).
                    continue;
                }
                MobKind::Zombie | MobKind::Enderman | MobKind::Spider | MobKind::Skeleton | MobKind::Creeper => {
                    // Hostil pede escuro: luz do céu efetiva baixa ou noite.
                    let (sky, block) = world.get_light(feet);
                    let effective_sky = sky as f32 * sun_elevation.max(0.0);
                    if effective_sky > 7.0 || block > 7 {
                        continue;
                    }
                }
            }
            let seed = self.next_rand();
            return Some(Mob::new(
                kind,
                Vec3::new(x as f32 + 0.5, ground as f32 + 1.0, z as f32 + 0.5),
                seed,
            ));
        }
        None
    }
}

/// Raio contra a AABB do mob (método das lajes). Devolve a distância do
/// impacto, se houver, até `max_dist`.
pub fn ray_hit_mob(mob: &Mob, origin: Vec3, dir: Vec3, max_dist: f32) -> Option<f32> {
    ray_hit_box(mob.aabb(), origin, dir, max_dist)
}

pub(crate) fn ray_hit_box(bb: Aabb, origin: Vec3, dir: Vec3, max_dist: f32) -> Option<f32> {
    let mut t_min = 0.0f32;
    let mut t_max = max_dist;
    for (o, d, lo, hi) in [
        (origin.x, dir.x, bb.min.x, bb.max.x),
        (origin.y, dir.y, bb.min.y, bb.max.y),
        (origin.z, dir.z, bb.min.z, bb.max.z),
    ] {
        if d.abs() < 1e-8 {
            if o < lo || o > hi {
                return None;
            }
        } else {
            let inv = 1.0 / d;
            let mut t0 = (lo - o) * inv;
            let mut t1 = (hi - o) * inv;
            if t0 > t1 {
                std::mem::swap(&mut t0, &mut t1);
            }
            t_min = t_min.max(t0);
            t_max = t_max.min(t1);
            if t_max < t_min {
                return None;
            }
        }
    }
    Some(t_min)
}

/// Mob mais próximo atingido pelo raio, se houver.
pub fn nearest_mob_hit(
    mobs: &[Mob],
    origin: Vec3,
    dir: Vec3,
    max_dist: f32,
) -> Option<(usize, f32)> {
    let mut best: Option<(usize, f32)> = None;
    for (i, mob) in mobs.iter().enumerate() {
        if let Some(t) = ray_hit_mob(mob, origin, dir, max_dist) {
            if best.map(|(_, bt)| t < bt).unwrap_or(true) {
                best = Some((i, t));
            }
        }
    }
    best
}

#[cfg(test)]
mod qa_enderman_water_and_pearl {
    use super::*;
    use crate::{block::{BlockId, AIR, STONE, WATER, WATER_FALLING, WATER_FLOWING},
        chunk::{Chunk, ChunkPos}};

    fn arena(fluid: BlockId) -> World {
        let mut world = World::new_dimension(214, Dimension::Final);
        for cz in -1..=0 {
            for cx in -1..=0 {
                let mut chunk = Chunk::new(ChunkPos::new(cx, cz));
                for z in 0..16 {
                    for x in 0..16 {
                        chunk.set(x, 32, z, STONE);
                        chunk.set(x, 33, z, fluid);
                    }
                }
                world.insert_chunk(chunk);
            }
        }
        world
    }

    #[test]
    fn enderman_dry_teleport_never_accepts_water() {
        let player = Vec3::new(0.5, 33.0, 0.5);
        let dry = arena(AIR);
        let source = arena(WATER);
        let flowing = arena(WATER_FLOWING);
        let falling = arena(WATER_FALLING);
        let mut mixed = arena(WATER);
        for z in -16..16 {
            for x in 0..16 { mixed.set_block_quiet(IVec3::new(x,33,z), AIR); }
        }
        let mut mixed_dry=0;
        for seed in 1..=64 {
            let mut mob = Mob::new(MobKind::Enderman, player, seed);
            let destination = enderman_teleport_target(&mut mob, &dry, player)
                .expect("dry platform must remain available");
            assert_eq!(destination.y, 33.0);
            let mut mob2 = Mob::new(MobKind::Enderman, player, seed);
            assert_eq!(enderman_teleport_target(&mut mob2, &dry, player), Some(destination));
            let mut mixed_mob = Mob::new(MobKind::Enderman, player, seed);
            if let Some(at) = enderman_teleport_target(&mut mixed_mob, &mixed, player) {
                assert!(at.x >= 0.0);
                mixed_dry+=1;
            }
            for world in [&source, &flowing, &falling] {
                let mut wet_mob = Mob::new(MobKind::Enderman, player, seed);
                assert_eq!(enderman_teleport_target(&mut wet_mob, world, player), None,
                    "teleported into water, seed {seed}");
            }
        }
        assert!(mixed_dry>=60);
        println!("ENDERMAN_TELEPORT_DRY_OK seeds=64 wet_refused=192 mixed_dry={mixed_dry}");
    }

    #[test]
    fn fallback_pearls_are_zero_or_one_without_looting() {
        let registry = ItemRegistry::new();
        let pos = Vec3::new(0.0, 64.0, 0.0);
        let mut counts = [[0usize; 2]; 2];
        for (i, attribution) in [false, true].into_iter().enumerate() {
            for seed in 1..=4096 {
                let mut mob = Mob::new(MobKind::Enderman, pos, seed);
                let (stacks, _) = mob.death_loot_with(None, &registry, attribution);
                assert!(stacks.len() <= 1);
                let n = stacks.first().map_or(0, |stack| {
                    assert_eq!(stack.item, ITEM_ENDER_PEARL);
                    assert_eq!(stack.count, 1);
                    1
                });
                counts[i][n] += 1;
            }
            assert!((1843..=2253).contains(&counts[i][1]), "fallback must permit zero pearls: {counts:?}");
        }
        assert_eq!(counts[0], counts[1], "base drop not player-only");
        println!("ENDERMAN_PEARL_FALLBACK_OK trials=8192 zero={} one={}", counts[0][0]+counts[1][0], counts[0][1]+counts[1][1]);
    }
}

#[cfg(test)]
mod qa_enderman_local_loot_authority {
    use super::*;
    #[test]
    fn explicit_local_table_never_receives_fallback_pearls() {
        // Dados sintéticos, não uma cópia da tabela da Mojang; o teste
        // prova precedência de um catálogo local válido.
        let root=std::env::temp_dir().join(format!("tc-enderman-loot-{}",std::process::id()));
        let path=root.join("data/minecraft/loot_table/entities");
        std::fs::create_dir_all(&path).unwrap();
        let data_file=path.join("enderman.json");
        let fixture=br#"{"type":"minecraft:entity","pools":[{"rolls":1,"entries":[{"type":"minecraft:item","name":"minecraft:stick"}]}]}"#;
        std::fs::write(&data_file, fixture).unwrap();
        let data=crate::vanilla_data::load_from_path(&root).unwrap();
        assert!(data.mob_loot(MobKind::Enderman).is_some());
        let registry=ItemRegistry::new();
        for seed in 1..=128 {
            let mut mob=Mob::new(MobKind::Enderman,Vec3::ZERO,seed);
            let (stacks,_)=mob.death_loot_with(Some(&data),&registry,true);
            assert_eq!(stacks.len(),1);
            assert_eq!(stacks[0].item,crate::item::ITEM_STICK);
            assert_eq!(stacks[0].count,1);
        }
        assert_eq!(std::fs::read(&data_file).unwrap(),fixture);
        std::fs::remove_dir_all(root).unwrap();
        println!("ENDERMAN_LOCAL_LOOT_OK trials=128 fallback_added=0 source_unchanged=1");
    }
}
