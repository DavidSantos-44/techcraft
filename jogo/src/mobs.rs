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
    /// Piglin do bastião: guarda o ouro; neutro com qualquer
    /// peça de armadura de ouro, hostil sem, alarme ao abrir
    /// baú/minerar ouro, escambo por lingote (fauna_infernal.rs).
    Piglin,
    /// Piglin bruto: guarda de elite do bastião, sempre hostil
    /// (ignora ouro, não escamba), dano 13 de machado de ouro.
    PiglinBrute,
    /// Hoglin infernal: javali hostil de investida com
    /// knockback; medo de fungo distorcido, reproduz com fungo
    /// carmesim (infernal), vira zoglin fora do infernal.
    Hoglin,
    /// Zoglin: hoglin zumbificado, ataca tudo que estiver
    /// perto (piglin foge dele).
    Zoglin,
    /// Strider: anda sobre a lava, treme fora dela; selável e
    /// guiado pela vara de fungo distorcido.
    Strider,
    /// Guardião do monumento oceânico: nada, carrega o raio e dispara.
    Guardian,
    /// Ancião guardião: maior, raio mais forte e aura de fadiga de
    /// mineração (nível III, 5 min) num raio de 50 blocos.
    ElderGuardian,
    /// Saqueador do posto avançado: guarda a torre e atira de besta
    /// (flecha mais lenta e de mais longe que a do esqueleto).
    Pillager,
    /// Gato preto da cabana da bruxa: passivo, só vagueia por perto.
    Cat,
    /// Evocador da mansão: presas do chão em linha e vexes
    /// invocados; drop garantido do totem da imortalidade.
    Evoker,
    /// Vindicador da mansão: machado de ferro, golpe pesado.
    Vindicator,
    /// Vex invocado pelo evocador: voa atravessando paredes por
    /// tempo limitado e morde com espada de ferro.
    Vex,
    /// Afogado das ruínas oceânicas: nada em 3D e ataca corpo a
    /// corpo; fora d'água anda como zumbi. Com qa-tridente, 6,25%
    /// nascem equipados e arremessam (tridente.rs).
    Drowned,
    /// Zumbi aldeão da cela do iglu: hostil como zumbi; com fraqueza
    /// ativa + maçã dourada, cura e vira aldeão (clássico).
    ZombieVillager,
    /// Camelo do deserto/vila de arenito: senta, selável e montável
    /// com dash (um jogador; ver mobs_novos.rs).
    Camel,
    /// Farejador: nasce do ovo e escava sementes antigas.
    Sniffer,
    /// Bogged: esqueleto do pântano/margem, flecha de veneno.
    Bogged,
    /// Creaking do jardim pálido: congela sob o olhar, ligado ao
    /// coração de creaking; só morre com o coração quebrado.
    Creaking,
    /// Allay: voa, coleta o item dado e entrega ao jogador;
    /// dança com toca-discos e duplica com ametista.
    Allay,
    /// Axolote: nada, caça aquáticos, finge de morto, cabe no
    /// balde e concede regeneração ao ajudar.
    Axolotl,
    /// Cabra da montanha: pula alto, investe de cabeça e pode
    /// perder o chifre batendo em bloco sólido.
    Goat,
    /// Tartaruga marinha: nada, volta à praia natal p/ botar ovos
    /// na areia; filhote cresce e dropa escama (tartaruga.rs).
    Turtle,
    /// Golfinho: neutro, nada em grupo, concede Graça do Golfinho
    /// e guia ao tesouro quando alimentado (golfinho.rs).
    Dolphin,
    /// Raposa da taiga: variante vermelha/de neve, item na boca,
    /// caça com salto, dorme de dia e foge de lobo/jogador
    /// (raposa.rs). Filhote de reprodução confia.
    Fox,
    /// Urso polar do gelo: neutro, defende o filhote, caça
    /// raposa/salmão, nada e fica em pé ao atacar (urso.rs).
    PolarBear,
    /// Panda da selva: neutro, senta e come bambu/bolo largado,
    /// personalidades por genes (panda.rs).
    Panda,
    /// Devastador do cerco: besta de guerra dos saqueadores,
    /// investida com empurrão forte e pisoteio de plantação
    /// (cerco.rs, porte PR #156).
    Ravager,
    #[cfg(feature="qa-bat-native")] Bat,
    #[cfg(feature="qa-endermite-native")] Endermite,
    #[cfg(feature="qa-parrot-body")] Parrot,
    #[cfg(feature="qa-ocelot-body")] Ocelot,
}

impl MobKind {
    pub fn is_slime(self)->bool{matches!(self,Self::Slime|Self::MagmaCube)}
    pub fn is_squid(self)->bool{matches!(self,Self::Squid|Self::GlowSquid)}
    pub fn is_guardian(self)->bool{matches!(self,Self::Guardian|Self::ElderGuardian)}
    pub fn is_illager(self)->bool{matches!(self,Self::Pillager|Self::Evoker|Self::Vindicator|Self::Vex|Self::Ravager)}
    pub fn is_undead(self)->bool{matches!(self,Self::Zombie|Self::Husk|Self::Drowned|Self::ZombieVillager)}
    pub fn is_mooshroom(self)->bool{matches!(self,Self::MooshroomRed|Self::MooshroomBrown)}
    pub fn is_bovine(self)->bool{self==Self::Cow||self.is_mooshroom()}
    /// Morador de vila: persiste longe do jogador (congela a IA) em vez
    /// de dar despawn como mob comum.
    pub fn is_piglin(self) -> bool {
        matches!(self, MobKind::Piglin | MobKind::PiglinBrute)
    }
    pub fn is_village_mob(self) -> bool {
        matches!(self, MobKind::Villager | MobKind::Golem)
    }
    /// Família esqueleto arqueiro (tiro com arco, queima de dia).
    pub fn is_skeleton(self) -> bool {
        matches!(self, MobKind::Skeleton | MobKind::Stray | MobKind::Bogged)
    }
    /// Animal de curral novo: não some longe do jogador.
    pub fn is_new_farm_mob(self) -> bool {
        matches!(
            self,
            MobKind::Camel
                | MobKind::Sniffer
                | MobKind::Goat
                | MobKind::Axolotl
                | MobKind::Allay
                | MobKind::Turtle
                | MobKind::Dolphin
                | MobKind::Fox
                | MobKind::PolarBear
                | MobKind::Panda
                | MobKind::Hoglin
                | MobKind::Strider
        )
    }
    /// Fauna infernal com IA própria (tick_fauna_infernal).
    pub fn is_fauna_infernal(self) -> bool {
        matches!(
            self,
            MobKind::Piglin
                | MobKind::PiglinBrute
                | MobKind::Hoglin
                | MobKind::Zoglin
                | MobKind::Strider
        )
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
        MobKind::Guardian|MobKind::ElderGuardian=>{
            let elder=kind==MobKind::ElderGuardian;
            MobDef{kind,name:if elder{"ancião guardião"}else{"guardião"},
            max_health:if elder{80.}else{30.},speed:if elder{1.9}else{2.4},
            half_width:if elder{0.99}else{0.425},height:if elder{1.99}else{0.85},
            hostile:true,neutral:false,home:Dimension::Overworld,
            // Dano do raio carregado (mágico no clássico); alcance 15.
            damage:if elder{8.}else{6.},attack_range:15.,attack_cooldown_secs:1.,
            aggro_range:32.,burns_in_day:false,xp:if elder{(10,10)}else{(10,10)},
            drop:if elder{(crate::item::ITEM_WET_SPONGE,1,1)}else{(crate::item::ITEM_PRISMARINE_SHARD,0,2)},
            extra_drop:Some(if elder{(crate::item::ITEM_PRISMARINE_SHARD,0,2)}else{(crate::item::ITEM_PRISMARINE_CRYSTALS,0,1)})}
        }
        MobKind::Pillager=>MobDef{kind,name:"saqueador",max_health:24.,speed:2.6,
            half_width:0.3,height:1.95,hostile:true,neutral:false,home:Dimension::Overworld,
            damage:0.,attack_range:20.,attack_cooldown_secs:2.5,aggro_range:32.,
            burns_in_day:false,xp:(5,5),drop:(crate::item::ITEM_ARROW,0,2),extra_drop:None},
        #[cfg(feature="qa-ocelot-body")]
        MobKind::Ocelot=>MobDef{kind,name:"jaguatirica",max_health:crate::ocelot_contract::MAX_HEALTH,
            speed:10.*crate::ocelot_contract::MOVEMENT_ATTRIBUTE as f32,half_width:0.30,height:0.70,
            hostile:false,neutral:false,home:Dimension::Overworld,damage:crate::ocelot_contract::ATTACK_ATTRIBUTE as f32,
            // Combat/experience remain inactive in selected-body scope. No substitute cat loot.
            attack_range:0.,attack_cooldown_secs:0.,aggro_range:0.,burns_in_day:false,
            xp:(0,0),drop:(crate::item::ITEM_STRING,0,0),extra_drop:None},
        #[cfg(feature="qa-parrot-body")]
        MobKind::Parrot=>MobDef{kind,name:"papagaio",max_health:crate::parrot_contract::MAX_HEALTH,
            speed:10.*crate::parrot_contract::MOVEMENT_ATTRIBUTE as f32,half_width:0.25,height:0.9,
            hostile:false,neutral:false,home:Dimension::Overworld,damage:crate::parrot_contract::ATTACK_ATTRIBUTE as f32,
            attack_range:0.,attack_cooldown_secs:0.,aggro_range:0.,burns_in_day:false,
            xp:(1,3),drop:(crate::item::ITEM_FEATHER,1,2),extra_drop:None},
        #[cfg(feature="qa-bat-native")]
        MobKind::Bat=>MobDef{kind,name:"morcego",max_health:6.,speed:1.7,half_width:0.25,height:0.9,hostile:false,neutral:false,home:Dimension::Overworld,damage:0.,attack_range:0.,attack_cooldown_secs:0.,aggro_range:0.,burns_in_day:false,xp:(0,0),drop:(crate::item::ITEM_STRING,0,0),extra_drop:None},
        #[cfg(feature="qa-endermite-native")]
        MobKind::Endermite=>MobDef{kind,name:"endermite",max_health:8.,speed:1.8,half_width:0.2,height:0.3,hostile:true,neutral:false,home:Dimension::Overworld,damage:2.,attack_range:1.2,attack_cooldown_secs:1.,aggro_range:16.,burns_in_day:false,xp:(3,3),drop:(crate::item::ITEM_STRING,0,0),extra_drop:None},
        MobKind::Cat=>MobDef{kind,name:"gato preto",max_health:10.,speed:2.2,
            half_width:0.3,height:0.7,hostile:false,neutral:false,home:Dimension::Overworld,
            damage:0.,attack_range:0.,attack_cooldown_secs:0.,aggro_range:0.,
            burns_in_day:false,xp:(1,3),drop:(crate::item::ITEM_STRING,0,2),extra_drop:None},
        MobKind::Evoker=>MobDef{kind,name:"evocador",
            max_health:24.,speed:2.6,half_width:0.3,height:1.95,
            hostile:true,neutral:false,home:Dimension::Overworld,
            // Dano das presas (mágico no clássico); alcance da linha.
            damage:6.,attack_range:16.,attack_cooldown_secs:3.,
            aggro_range:16.,burns_in_day:false,xp:(10,10),
            // Totem garantido + esmeralda ocasional, como no clássico.
            drop:(crate::item::ITEM_TOTEM,1,1),
            extra_drop:Some((ITEM_EMERALD,0,1))},
        MobKind::Vindicator=>MobDef{kind,name:"vindicador",
            max_health:24.,speed:3.4,half_width:0.3,height:1.95,
            hostile:true,neutral:false,home:Dimension::Overworld,
            // Machado de ferro (dano do normal clássico).
            damage:13.,attack_range:1.9,attack_cooldown_secs:1.2,
            aggro_range:16.,burns_in_day:false,xp:(5,5),
            drop:(ITEM_EMERALD,0,1),extra_drop:None},
        MobKind::Vex=>MobDef{kind,name:"vex",
            max_health:14.,speed:5.2,half_width:0.2,height:0.8,
            hostile:true,neutral:false,home:Dimension::Overworld,
            // Espada de ferro (dano do normal clássico).
            damage:9.,attack_range:1.6,attack_cooldown_secs:1.,
            aggro_range:24.,burns_in_day:false,xp:(3,3),
            drop:(ITEM_EMERALD,0,0),extra_drop:None},
        MobKind::Ravager=>MobDef{kind,name:"devastador",
            // Classico: 100 de vida, golpe 12 no normal, corpo
            // 1,95x2,2; sela garantida ao morrer.
            max_health:100.,speed:3.2,half_width:0.975,height:2.2,
            hostile:true,neutral:false,home:Dimension::Overworld,
            damage:12.,attack_range:2.8,attack_cooldown_secs:1.,
            aggro_range:32.,burns_in_day:false,xp:(20,20),
            drop:(crate::item::ITEM_SADDLE,1,1),extra_drop:None},
        MobKind::Drowned=>MobDef{kind,name:"afogado",
            max_health:20.,speed:2.6,half_width:0.3,height:1.95,
            hostile:true,neutral:false,home:Dimension::Overworld,
            // Golpe do normal clássico; na água percebe de longe.
            damage:3.,attack_range:1.7,attack_cooldown_secs:1.,
            aggro_range:24.,burns_in_day:true,xp:(5,5),
            drop:(ITEM_ROTTEN_FLESH,0,2),extra_drop:None},
        MobKind::ZombieVillager=>MobDef{kind,name:"zumbi aldeao",
            burns_in_day:true,..mob_def(MobKind::Zombie)},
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
            // Pérola garantida nesta fase contida (progressão não pode
            // depender de sorteio raro para abrir a dimensão final).
            drop: (ITEM_ENDER_PEARL, 1, 1),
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
        MobKind::Piglin => MobDef {
            kind,
            name: "piglin",
            max_health: 16.0,
            speed: 3.0,
            half_width: 0.3,
            height: 1.95,
            // Neutro: a hostilidade sem ouro/alarme é decidida
            // no tick da fauna infernal.
            hostile: false,
            neutral: true,
            home: Dimension::Infernal,
            // Espada de ouro do clássico, contida como os demais.
            damage: 5.0,
            attack_range: 1.7,
            attack_cooldown_secs: 1.0,
            aggro_range: 16.0,
            burns_in_day: false,
            xp: (5, 5),
            // O clássico não dropa nada (só equipamento, raro).
            drop: (ITEM_GOLD_NUGGET, 0, 0),
            extra_drop: None,
        },
        MobKind::PiglinBrute => MobDef {
            kind,
            name: "piglin bruto",
            max_health: 50.0,
            speed: 3.2,
            half_width: 0.35,
            height: 1.95,
            hostile: true,
            neutral: false,
            home: Dimension::Infernal,
            // Machado de ouro: dano 13 do clássico.
            damage: 13.0,
            attack_range: 1.9,
            attack_cooldown_secs: 1.2,
            aggro_range: 20.0,
            burns_in_day: false,
            xp: (20, 20),
            drop: (ITEM_GOLD_NUGGET, 0, 0),
            extra_drop: None,
        },
        MobKind::Hoglin => MobDef {
            kind, name: "hoglin", max_health: 40.0, speed: 3.4,
            half_width: 0.7, height: 1.4, hostile: true, neutral: false,
            home: Dimension::Infernal, damage: 9.0, attack_range: 1.9,
            attack_cooldown_secs: 1.0, aggro_range: 16.0,
            burns_in_day: false, xp: (5, 5),
            drop: (ITEM_RAW_PORK, 2, 4), extra_drop: Some((ITEM_LEATHER, 0, 1)),
        },
        MobKind::Zoglin => MobDef {
            kind, name: "zoglin", max_health: 40.0, speed: 3.4,
            half_width: 0.7, height: 1.4, hostile: true, neutral: false,
            home: Dimension::Infernal, damage: 8.0, attack_range: 1.9,
            attack_cooldown_secs: 1.0, aggro_range: 16.0,
            burns_in_day: false, xp: (5, 5),
            drop: (ITEM_ROTTEN_FLESH, 1, 3), extra_drop: None,
        },
        MobKind::Strider => MobDef {
            kind, name: "strider", max_health: 20.0, speed: 2.2,
            half_width: 0.45, height: 1.7, hostile: false, neutral: false,
            home: Dimension::Infernal, damage: 0.0, attack_range: 0.0,
            attack_cooldown_secs: 0.0, aggro_range: 0.0,
            burns_in_day: false, xp: (1, 3),
            drop: (crate::item::ITEM_STRING, 2, 5), extra_drop: None,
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
        MobKind::Camel => MobDef {
            kind, name: "camelo", max_health: crate::mobs_novos::CAMEL_HEALTH,
            speed: 2.2, half_width: 0.85, height: 2.375,
            hostile: false, neutral: false, home: Dimension::Overworld,
            damage: 0.0, attack_range: 0.0, attack_cooldown_secs: 0.0,
            aggro_range: 0.0, burns_in_day: false, xp: (1, 3),
            // Sem drop próprio; a sela volta pelo caminho do porco.
            drop: (crate::item::ITEM_BONE, 0, 0), extra_drop: None,
        },
        MobKind::Sniffer => MobDef {
            kind, name: "farejador", max_health: crate::mobs_novos::SNIFFER_HEALTH,
            speed: 1.8, half_width: 0.95, height: 1.75,
            hostile: false, neutral: false, home: Dimension::Overworld,
            damage: 0.0, attack_range: 0.0, attack_cooldown_secs: 0.0,
            aggro_range: 0.0, burns_in_day: false, xp: (1, 3),
            drop: (crate::item::ITEM_BONE, 0, 0), extra_drop: None,
        },
        MobKind::Bogged => MobDef {
            kind, name: "bogged", max_health: crate::mobs_novos::BOGGED_HEALTH,
            ..mob_def(MobKind::Skeleton)
        },
        MobKind::Creaking => MobDef {
            kind, name: "creaking", max_health: crate::mobs_novos::CREAKING_HEALTH,
            speed: 3.4, half_width: 0.45, height: 2.7,
            hostile: true, neutral: false, home: Dimension::Overworld,
            damage: crate::mobs_novos::CREAKING_DAMAGE, attack_range: 1.9,
            attack_cooldown_secs: 1.0, aggro_range: 32.0,
            burns_in_day: false, xp: (0, 0),
            drop: (crate::item::ITEM_BONE, 0, 0), extra_drop: None,
        },
        MobKind::Allay => MobDef {
            kind, name: "allay", max_health: crate::mobs_restantes::ALLAY_HEALTH,
            speed: crate::mobs_restantes::ALLAY_FLY_SPEED, half_width: 0.3, height: 0.6,
            hostile: false, neutral: false, home: Dimension::Overworld,
            damage: 0.0, attack_range: 0.0, attack_cooldown_secs: 0.0,
            aggro_range: 0.0, burns_in_day: false, xp: (1, 3),
            // Sem drop próprio; item dado/coletado volta na morte.
            drop: (crate::item::ITEM_BONE, 0, 0), extra_drop: None,
        },
        MobKind::Axolotl => MobDef {
            kind, name: "axolote", max_health: crate::mobs_restantes::AXOLOTL_HEALTH,
            speed: 2.6, half_width: 0.375, height: 0.42,
            hostile: false, neutral: false, home: Dimension::Overworld,
            damage: crate::mobs_restantes::AXOLOTL_DAMAGE, attack_range: 1.4,
            attack_cooldown_secs: 1.0, aggro_range: 16.0,
            burns_in_day: false, xp: (1, 3),
            drop: (crate::item::ITEM_BONE, 0, 0), extra_drop: None,
        },
        MobKind::Turtle => MobDef {
            kind, name: "tartaruga", max_health: crate::tartaruga::HEALTH,
            speed: crate::tartaruga::SWIM_SPEED,
            half_width: crate::tartaruga::HALF_WIDTH, height: crate::tartaruga::HEIGHT,
            hostile: false, neutral: false, home: Dimension::Overworld,
            damage: 0.0, attack_range: 0.0, attack_cooldown_secs: 0.0,
            aggro_range: 0.0, burns_in_day: false, xp: (1, 3),
            // Clássico: 0..=2 algas; ovo raro sai no loot próprio.
            drop: (crate::item::ITEM_SEAGRASS, 0, 2), extra_drop: None,
        },
        MobKind::Dolphin => MobDef {
            kind, name: "golfinho", max_health: crate::golfinho::HEALTH,
            speed: crate::golfinho::CRUISE_SPEED,
            half_width: crate::golfinho::HALF_WIDTH, height: crate::golfinho::HEIGHT,
            hostile: false, neutral: true, home: Dimension::Overworld,
            damage: crate::golfinho::DAMAGE, attack_range: 1.8,
            attack_cooldown_secs: 1.0, aggro_range: 32.0,
            burns_in_day: false, xp: (1, 3),
            // Clássico: 0..=1 bacalhau cru.
            drop: (crate::item::ITEM_COD, 0, 1), extra_drop: None,
        },
        MobKind::Fox => MobDef {
            kind, name: "raposa", max_health: crate::raposa::HEALTH,
            speed: crate::raposa::WALK_SPEED,
            half_width: crate::raposa::HALF_WIDTH, height: crate::raposa::HEIGHT,
            hostile: false, neutral: false, home: Dimension::Overworld,
            // Mordida da caça (galinha/coelho/peixe), não do jogador.
            damage: crate::raposa::DAMAGE, attack_range: 1.2,
            attack_cooldown_secs: 1.0, aggro_range: 0.0,
            burns_in_day: false, xp: (1, 3),
            // Sem drop próprio: só o item segurado na boca.
            drop: (crate::item::ITEM_BONE, 0, 0), extra_drop: None,
        },
        MobKind::PolarBear => MobDef {
            kind, name: "urso polar", max_health: crate::urso::HEALTH,
            speed: crate::urso::WALK_SPEED,
            half_width: crate::urso::HALF_WIDTH, height: crate::urso::HEIGHT,
            hostile: false, neutral: true, home: Dimension::Overworld,
            // Golpe de defesa/revide/caça; a casca escala por
            // dificuldade como o dos hostis.
            damage: crate::urso::DAMAGE, attack_range: crate::urso::ATTACK_RANGE,
            attack_cooldown_secs: 1.0, aggro_range: 32.0,
            burns_in_day: false, xp: (1, 3),
            // Clássico: 0..=2 bacalhau cru e 0..=2 salmão cru.
            drop: (crate::item::ITEM_COD, 0, 2),
            extra_drop: Some((crate::item::ITEM_SALMON, 0, 2)),
        },
        MobKind::Panda => MobDef {
            kind, name: "panda", max_health: crate::panda::HEALTH,
            speed: crate::panda::WALK_SPEED,
            half_width: crate::panda::HALF_WIDTH, height: crate::panda::HEIGHT,
            hostile: false, neutral: true, home: Dimension::Overworld,
            // Mordida só do agressivo revidando; os demais fogem.
            damage: crate::panda::DAMAGE, attack_range: crate::panda::ATTACK_RANGE,
            attack_cooldown_secs: 1.0, aggro_range: 32.0,
            burns_in_day: false, xp: (1, 3),
            // Clássico: 0..=2 bambus.
            drop: (crate::panda::ITEM_BAMBU, 0, 2), extra_drop: None,
        },
        MobKind::Goat => MobDef {
            kind, name: "cabra", max_health: crate::mobs_restantes::GOAT_HEALTH,
            speed: 2.4, half_width: 0.45, height: 1.3,
            hostile: false, neutral: false, home: Dimension::Overworld,
            damage: crate::mobs_restantes::GOAT_RAM_DAMAGE, attack_range: 1.6,
            attack_cooldown_secs: 1.0, aggro_range: 0.0,
            burns_in_day: false, xp: (1, 3),
            // Sem drop de morte no clássico; o chifre sai na
            // investida contra bloco sólido.
            drop: (crate::item::ITEM_BONE, 0, 0), extra_drop: None,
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

#[cfg(all(test,feature="qa-normal-egg-cow-traits-carrier"))]
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct CowFinalizedTraits{modifier_bits:u64,left_handed:bool}
#[cfg(all(test,feature="qa-normal-egg-cow-traits-carrier"))]
impl CowFinalizedTraits{
    pub(crate) fn from_bits(modifier_bits:u64,left_handed:bool)->Option<Self>{
        let value=f64::from_bits(modifier_bits);
        (value.is_finite()&&value.abs()<=0.11485000000000001&&modifier_bits!=(-0.0f64).to_bits())
            .then_some(Self{modifier_bits,left_handed})
    }
    pub(crate) fn modifier_bits(self)->u64{self.modifier_bits}
    pub(crate) fn left_handed(self)->bool{self.left_handed}
    pub(crate) fn valid(self)->bool{Self::from_bits(self.modifier_bits,self.left_handed)==Some(self)}
}
#[derive(Clone, Copy, Debug)]
pub struct Mob {
    #[cfg(feature="qa-mooshroom-stew-app")] pub(crate) mooshroom_stew:Option<crate::item::ItemId>,
    #[cfg(feature="qa-skeleton-trap-links")] pub(crate) trap_rider:bool,
    #[cfg(feature="qa-skeleton-trap-links")] pub(crate) trap_mount:Option<crate::horse::HorseId>,
    #[cfg(feature="qa-skeleton-trap-gear-native")] pub(crate) trap_equipment:Option<crate::horse::skeleton_equipment::NativeGear>,
    #[cfg(feature="qa-skeleton-trap-damage")] pub(crate) trap_damage:Option<crate::horse::skeleton_damage::DamageWindow>,
    #[cfg(feature="qa-skeleton-trap-credit")] pub(crate) trap_player_credit:u8,
    // Explicit transient signed-body selection; an ordinary or cold
    // generic body does not acquire the candidate dimensions.
    #[cfg(feature="qa-farm-source-dimensions")] source_farm_dimensions_selected:bool,
    #[cfg(feature="qa-spawn-egg-farm")] egg_spawned:bool,
    #[cfg(feature="qa-normal-egg-cow-fixture")] normal_cow_lifetime:[u64;3],
    #[cfg(all(test,feature="qa-normal-egg-cow-traits-carrier"))] normal_cow_finalized_traits:Option<CowFinalizedTraits>,
    #[cfg(feature="qa-spawn-egg-farm")] egg_rabbit_variant:Option<crate::spawn_egg_farm::RabbitVariant>,
    #[cfg(feature="qa-armadillo-threat-contract")] armadillo_source_threat_selected:bool,
    #[cfg(feature="qa-contact-hostile-archive")] contact_hostile_archive:bool,
    // Positive admission witness only. A generic constructor or cold
    // archive restoration must not manufacture a persistence decision.
    #[cfg(feature="qa-slime-census-native")] ordinary_spawn_kind:Option<MobKind>,
    #[cfg(feature="qa-creeper-finalize-native")] creeper_native_traits:Option<crate::creeper_finalize::Traits>,
    #[cfg(feature="qa-creeper-egg-direct")] creeper_egg_body:bool,
    #[cfg(feature="qa-creeper-ignite-archive")] creeper_native_fuse:crate::creeper_fuse_native::Fuse,
    #[cfg(feature="qa-creeper-tick-app")] creeper_native_entity:Option<crate::creeper_entity_native::EntityTicks>,
    #[cfg(feature="qa-masmorra")] pub de_gerador:bool,
    // Explicit transient origin only while a GQA1 body is borrowed by the
    // existing App mob step; never inferred from ID or sent to DVXL.
    #[cfg(feature="qa-golem-created-live")]
    pub(crate) golem_live_origin:Option<crate::golem_creation_plan::Origin>,
    /// Identidade estável (aldeão/golem têm ID determinístico da vila;
    /// mob comum usa a seed de spawn). Save/UI de comércio usam isto.
    pub id: u64,
    pub kind: MobKind,
    #[cfg(feature="qa-bat-native")] pub(crate) bat_roosting:bool,
    #[cfg(feature="qa-ocelot-body")] pub(crate) ocelot_trusting:bool,
    #[cfg(feature="qa-ocelot-breed-core")] pub(crate) ocelot_reproduction:crate::ocelot_breed::Lifecycle,
    #[cfg(feature="qa-ocelot-body")] pub(crate) ocelot_age_ticks:u64,
    #[cfg(feature="qa-parrot-party-app")] pub(crate) parrot_party:crate::parrot_party::Party,
    #[cfg(feature="qa-parrot-wander-app")] pub(crate) parrot_wander:Option<crate::parrot_wander::Wander>,
    #[cfg(feature="qa-parrot-body")] pub(crate) parrot_variant:crate::parrot_contract::Variant,
    #[cfg(feature="qa-parrot-body")] pub(crate) parrot_tamed:bool,
    #[cfg(feature="qa-parrot-body")] pub(crate) parrot_sitting:bool,
    #[cfg(feature="qa-parrot-body")] pub(crate) parrot_ride_ticks:u16,
    #[cfg(feature="qa-endermite-native")] pub(crate) endermite_lifetime:crate::endermite_native::Life,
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
    /// Transient preparation for a throw. Never written into the save.
    #[cfg(feature="visual-golem-astra")]
    pub(crate) throw_ready: f32,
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
    // Origem positiva dos moradores da mansão, não inferida pela posição.
    pub(crate) mansion_post: Option<IVec3>,
    /// Cooldown do teleporte do enderman.
    pub teleport_cooldown: f32,
    /// Cooldown do tiro do blaze.
    pub shoot_cooldown: f32,
    creeper_fuse_secs: f32,
    pub creeper_charged: bool,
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
    pub(crate) cave_climbing:bool,
    pub(crate) witch: crate::witch::Runtime,
    witch_seen:u8,witch_route:Option<crate::village_nav::RoutePrefix>,witch_retry:f32,
    /// Carga do raio do guardião (0..=BEAM_CHARGE_SECS).
    pub beam_charge:f32,
    /// Presas do evocador em voo para o chão: (posição, atraso s).
    fangs:[(Vec3,f32);16],
    fang_count:u8,
    /// Alterna presas/invocação a cada conjuração do evocador.
    cast_vex_next:bool,
    /// Cura do zumbi aldeão em andamento (segundos restantes; 0 =
    /// não está curando). Ao zerar, vira aldeão.
    pub cure_timer:f32,
    /// Camelo sentado (não anda; levanta ao apanhar/montar).
    camel_sitting:bool,
    /// Dash do camelo montado: tempo restante e recarga.
    dash_left:f32,
    dash_cooldown:f32,
    /// Farejador: tempo até farejar de novo e farejando/escavando.
    sniff_cooldown:f32,
    sniff_left:f32,
    /// Bogged já tosquiado (sem cogumelos nas costas).
    bogged_sheared:bool,
    /// Coração que ancora o creaking (None = sem âncora, morre).
    creaking_heart:Option<IVec3>,
    /// Congelado pelo olhar neste passo (modelo/olhos).
    creaking_observed:bool,
    /// Resina pendente: ferido/ativado, o próximo passo pede à casca
    /// aglomerados ao redor do coração (MobOutcome::resin_hearts).
    creaking_resin_pending:bool,
    /// Allay: item dado pelo jogador (1) e pilha coletada.
    allay_given:Option<crate::item::ItemStack>,
    allay_carry:Option<crate::item::ItemStack>,
    allay_carry_cap:u8,
    allay_dancing:bool,
    allay_dup_cooldown:f32,
    /// Axolote: variante de cor, fingindo de morto e ar fora
    /// d'água.
    axolotl_variant:u8,
    axolotl_play_dead:f32,
    axolotl_air:f32,
    /// Cabra: chifres restantes, berra, e a investida
    /// (recarga/preparo/carga/direção travada).
    goat_horns:u8,
    goat_screaming:bool,
    #[cfg(feature="qa-spawn-egg-goat-native")] goat_source_traits:Option<crate::goat_egg_traits::Traits>,
    goat_ram_cooldown:f32,
    goat_prepare:f32,
    goat_ram_left:f32,
    goat_ram_dir:Vec3,
    goat_ram_hit:bool,
    #[cfg(feature="qa-goat-source-horn")] goat_source_horn_selected:bool,
    #[cfg(feature="qa-goat-native-ram-app")] pub(crate) goat_native_owned:bool,
    /// Tartaruga: praia natal (célula do ovo/spawn), grávida a
    /// caminho de botar e tempo cavando na areia.
    turtle_home:Option<IVec3>,
    turtle_pregnant:bool,
    turtle_lay_left:f32,
    /// Golfinho: tesouro da guia (alimentado), voltando p/ perto
    /// do jogador depois de guiar, umidade fora d'água, ar
    /// submerso, recarga do pulo e agressor mob (None = jogador
    /// quando bravo).
    dolphin_guide:Option<IVec3>,
    dolphin_return:bool,
    dolphin_moist:f32,
    dolphin_air:f32,
    dolphin_leap_cooldown:f32,
    dolphin_leap_left:f32,
    dolphin_anger_mob:Option<u64>,
    /// Raposa: variante, item na boca (1), confiança (filhote de
    /// reprodução), sono diurno restante, recarga do salto de
    /// caça, tempo até comer a comida da boca e peixe mirado
    /// (transitório, publicado pela casca a cada passo).
    fox_variant:crate::raposa::Variante,
    fox_held:Option<crate::item::ItemStack>,
    fox_trusting:bool,
    fox_sleep_left:f32,
    fox_pounce_cooldown:f32,
    fox_eat_left:f32,
    pub(crate) fox_fish:Option<(u32,Vec3)>,
    /// Urso polar: agressor mob (None = jogador quando bravo,
    /// padrão do `hurt`), tempo em pé do golpe e salmão mirado
    /// (transitório, publicado pela casca a cada passo).
    bear_anger_mob:Option<u64>,
    bear_stand_left:f32,
    #[cfg(feature="qa-spawn-egg-polar-bear")] bear_client_pose:crate::urso::SourceStandPose,
    pub(crate) bear_fish:Option<(u32,Vec3)>,
    /// Panda: genes (principal, oculto), comida na boca com
    /// tempo de comer sentado, tempo sentado/rolando, espirro
    /// do filhote e agressor mob (None = jogador quando bravo).
    panda_genes:(crate::panda::Personalidade,crate::panda::Personalidade),
    panda_held:Option<crate::item::ItemStack>,
    panda_eat_left:f32,
    panda_sit_left:f32,
    panda_roll_left:f32,
    panda_sneeze_left:f32,
    panda_anger_mob:Option<u64>,
    /// Fauna infernal: ira de alarme, escambo, conversão e
    /// brilho espectral (transitório, fauna_infernal.rs).
    pub(crate) infernal:crate::fauna_infernal::Estado,
    /// Cerco a vila: capitao/onda/patrulha/brilho do sino.
    pub cerco:crate::cerco::Flags,
    /// Corda (trela): ancora no jogador ou numa cerca.
    pub leash:Option<crate::vela_corda::LeashAnchor>,
}

impl Mob {
    #[cfg(feature="qa-slime-census-native")]
    pub(crate) fn positive_ordinary_spawn(&mut self){
        #[cfg(feature="qa-creeper-egg-direct")] if self.creeper_egg_body{return;}
        use MobKind::*;
        if matches!(self.kind,Zombie|Spider|Skeleton|Creeper|Enderman|Slime){
            self.ordinary_spawn_kind=Some(self.kind);
        }
    }
    #[cfg(all(feature="qa-slime-census-native",feature="qa-endermite-ordinary"))]
    pub(crate) fn mark_ordinary_endermite(&mut self){
        // Only the real ordinary pearl origin and validated EMD1 restore
        // call this. Signed EMQ1 room identity and generic constructors
        // cannot be promoted merely from their MobKind.
        if self.kind==MobKind::Endermite&&self.id!=crate::endermite_native::ID{
            self.ordinary_spawn_kind=Some(self.kind);
        }
    }
    #[cfg(feature="qa-slime-census-native")]
    pub(crate) fn native_census_persistence(&self)->crate::slime_population::Persistence{
        use crate::slime_population::Persistence;
        #[cfg(feature="qa-skeleton-trap-links")] if self.trap_rider{return Persistence::Yes;}
        // Mansion materialization/restoration carries an actual validated
        // structure post; the reference explicitly makes these residents persistent.
        if self.mansion_post.is_some()&&matches!(self.kind,MobKind::Evoker|MobKind::Vindicator){return Persistence::Yes;}
        // Refuse a changed kind, retained farm or special origin rather
        // than guessing from a generic ID or location.
        #[cfg(feature="qa-masmorra")] if self.de_gerador{return Persistence::Unknown;}
        if self.ordinary_spawn_kind==Some(self.kind)&&!self.farm_kept&&self.eco_id.is_none(){
            #[cfg(feature="qa-endermite-ordinary")]
            if self.kind==MobKind::Endermite&&self.endermite_lifetime.name.is_some(){return Persistence::Yes;}
            Persistence::No
        }else{Persistence::Unknown}
    }
    pub fn new(kind: MobKind, pos: Vec3, seed: u64) -> Self {
        Self {
            #[cfg(feature="qa-mooshroom-stew-app")] mooshroom_stew:None,
            #[cfg(feature="qa-skeleton-trap-links")] trap_rider:false,
            #[cfg(feature="qa-skeleton-trap-links")] trap_mount:None,
            #[cfg(feature="qa-skeleton-trap-gear-native")] trap_equipment:None,
            #[cfg(feature="qa-skeleton-trap-damage")] trap_damage:None,
            #[cfg(feature="qa-skeleton-trap-credit")] trap_player_credit:0,
            #[cfg(feature="qa-farm-source-dimensions")] source_farm_dimensions_selected:false,
            #[cfg(feature="qa-spawn-egg-farm")] egg_spawned:false,
            #[cfg(feature="qa-normal-egg-cow-fixture")] normal_cow_lifetime:[0;3],
            #[cfg(all(test,feature="qa-normal-egg-cow-traits-carrier"))] normal_cow_finalized_traits:None,
            #[cfg(feature="qa-spawn-egg-farm")] egg_rabbit_variant:None,
            #[cfg(feature="qa-armadillo-threat-contract")] armadillo_source_threat_selected:false,
            #[cfg(feature="qa-contact-hostile-archive")] contact_hostile_archive:false,
            #[cfg(feature="qa-slime-census-native")] ordinary_spawn_kind:None,
            #[cfg(feature="qa-creeper-finalize-native")] creeper_native_traits:None,
            #[cfg(feature="qa-creeper-egg-direct")] creeper_egg_body:false,
            #[cfg(feature="qa-creeper-ignite-archive")] creeper_native_fuse:Default::default(),
            #[cfg(feature="qa-creeper-tick-app")] creeper_native_entity:None,
            #[cfg(feature="qa-masmorra")]
            de_gerador:false,
            #[cfg(feature="qa-golem-created-live")]
            golem_live_origin:None,
            id: (seed & !(1 << 63)) | 1,
            kind,
            #[cfg(feature="qa-bat-native")] bat_roosting:false,
            #[cfg(feature="qa-ocelot-body")] ocelot_trusting:false,
            #[cfg(feature="qa-ocelot-breed-core")] ocelot_reproduction:Default::default(),
            #[cfg(feature="qa-ocelot-body")] ocelot_age_ticks:0,
            #[cfg(feature="qa-parrot-party-app")] parrot_party:Default::default(),
            #[cfg(feature="qa-parrot-wander-app")] parrot_wander:None,
            #[cfg(feature="qa-parrot-body")] parrot_variant:crate::parrot_contract::Variant::RedBlue,
            #[cfg(feature="qa-parrot-body")] parrot_tamed:false,
            #[cfg(feature="qa-parrot-body")] parrot_sitting:false,
            #[cfg(feature="qa-parrot-body")] parrot_ride_ticks:0,
            #[cfg(feature="qa-endermite-native")] endermite_lifetime:Default::default(),
            pos,
            vel: Vec3::ZERO,
            yaw: 0.0,
            health: if kind==MobKind::Panda
                && crate::panda::fenotipo(crate::panda::gene_do_sorteio(seed),
                    crate::panda::gene_do_sorteio(seed>>17^0x9e37))
                    ==crate::panda::Personalidade::Fraco {
                crate::panda::WEAK_HEALTH
            } else { mob_def(kind).max_health },
            state: MobState::Idle,
            think_timer: 0.0,
            wander_dir: Vec3::ZERO,
            attack_cooldown: 0.0,
            #[cfg(feature="visual-golem-astra")]
            throw_ready: 0.,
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
            mansion_post: None,
            teleport_cooldown: 0.0,
            shoot_cooldown: 1.5,
            creeper_fuse_secs: 0.0,
            creeper_charged: false,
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
            witch_seen:0,witch_route:None,witch_retry:0.,beam_charge:0.,fangs:[(Vec3::ZERO,0.);16],fang_count:0,cast_vex_next:false,cure_timer:0.,
            camel_sitting:false,dash_left:0.,dash_cooldown:0.,
            sniff_cooldown:crate::mobs_novos::SNIFFER_DIG_MIN_SECS,sniff_left:0.,
            bogged_sheared:false,creaking_heart:None,creaking_observed:false,creaking_resin_pending:false,
            allay_given:None,allay_carry:None,allay_carry_cap:64,
            allay_dancing:false,allay_dup_cooldown:0.,
            axolotl_variant:crate::mobs_restantes::axolotl_variant_from_roll(seed),
            axolotl_play_dead:0.,axolotl_air:crate::mobs_restantes::AXOLOTL_AIR_SECS,
            goat_horns:crate::mobs_restantes::goat_horns_from_roll(seed),
            goat_screaming:crate::mobs_restantes::goat_screaming_from_roll(seed),
            #[cfg(feature="qa-spawn-egg-goat-native")] goat_source_traits:None,
            goat_ram_cooldown:6.,goat_prepare:0.,goat_ram_left:0.,
            goat_ram_dir:Vec3::ZERO,goat_ram_hit:false,
            #[cfg(feature="qa-goat-source-horn")] goat_source_horn_selected:false,
            #[cfg(feature="qa-goat-native-ram-app")] goat_native_owned:false,
            turtle_home:None,turtle_pregnant:false,turtle_lay_left:0.,
            dolphin_guide:None,dolphin_return:false,
            dolphin_moist:crate::golfinho::MOIST_SECS,
            dolphin_air:crate::golfinho::AIR_SECS,
            dolphin_leap_cooldown:2.,dolphin_leap_left:0.,dolphin_anger_mob:None,
            fox_variant:crate::raposa::Variante::Vermelha,fox_held:None,
            fox_trusting:false,fox_sleep_left:0.,fox_pounce_cooldown:0.,
            fox_eat_left:crate::raposa::EAT_SECS,fox_fish:None,
            bear_anger_mob:None,bear_stand_left:0.,bear_fish:None,
            #[cfg(feature="qa-spawn-egg-polar-bear")] bear_client_pose:crate::urso::SourceStandPose::default(),
            panda_genes:(crate::panda::gene_do_sorteio(seed),
                crate::panda::gene_do_sorteio(seed>>17^0x9e37)),
            panda_held:None,panda_eat_left:0.,panda_sit_left:0.,
            panda_roll_left:0.,panda_sneeze_left:crate::panda::SNEEZE_MIN_SECS
                +((seed>>23)%70)as f32,
            panda_anger_mob:None,
            infernal:crate::fauna_infernal::Estado::default(),
            cerco:crate::cerco::Flags::default(),
            leash:None,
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

    #[cfg(feature="qa-creeper-native-visual-clock")]
    pub(crate) fn native_creeper_visual_fraction(&self,partial:f32)->Option<f32>{
        if self.kind!=MobKind::Creeper||!self.native_creeper_entity_attached(){return None;}
        self.creeper_native_fuse.render_fraction(partial)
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
        #[cfg(feature="qa-ocelot-breed-core")]
        if self.kind==MobKind::Ocelot{return self.ocelot_reproduction.age<0;}
        self.villager_baby||matches!(self.breeding, crate::breeding::AnimalAge::Juvenile { .. })
    }

    pub fn visual_scale(&self) -> f32 {
        #[cfg(feature="qa-ocelot-breed-core")]
        if self.kind==MobKind::Ocelot{return if self.ocelot_reproduction.age<0{0.5}else{1.};}
        if self.kind.is_slime(){return self.slime.size as f32;}
        if self.is_juvenile() {
            // Filhote de tartaruga é bem menor (0,36 x 0,12).
            #[cfg(feature="qa-farm-source-dimensions")]
            if self.source_farm_dimensions_selected&&crate::creeper_game_damage::source_farm_dimensions(self.kind,true).is_some(){return 0.5;}
            #[cfg(feature="qa-spawn-egg-polar-bear")]
            if self.source_farm_dimensions_selected&&self.kind==MobKind::PolarBear{return 0.5;}
            #[cfg(feature="qa-spawn-egg-goat-native")]
            if self.source_farm_dimensions_selected&&self.kind==MobKind::Goat{return 0.5;}
            if self.kind==MobKind::Turtle{crate::tartaruga::BABY_SCALE}else{0.55}
        } else { 1.0 }
    }

    /// Afogado equipado com tridente (qa-tridente; determinístico
    /// pelo id, sem campo novo no save). Sem a feature, nunca.
    pub fn has_trident(&self) -> bool {
        #[cfg(feature="qa-tridente")]
        return self.kind == MobKind::Drowned && crate::tridente::equipado(self.id);
        #[cfg(not(feature="qa-tridente"))]
        return false;
    }
    #[cfg(feature="qa-creeper-ignite-archive")]
    pub(crate) fn native_creeper_fuse_state(&self)->Option<crate::creeper_fuse_native::Persisted>{
        self.creeper_native_fuse.persisted(self.creeper_charged)
    }
    #[cfg(feature="qa-creeper-ignite-archive")]
    pub(crate) fn ignite_native_creeper(&mut self)->bool{
        if !crate::creeper_native_archive::confirmed(self)||!self.health.is_finite()||self.health<=0.
            ||self.native_creeper_fuse_state().is_none(){return false;}
        self.creeper_native_fuse.ignite();true
    }
    #[cfg(all(test,feature="qa-creeper-ignite-archive"))]
    pub(crate) fn native_creeper_fuse_probe(&mut self)->u8{
        self.creeper_native_fuse.before_ai(self.creeper_charged);self.creeper_native_fuse.ticks()
    }
    #[cfg(feature="qa-creeper-tick-app")]
    pub(crate) fn native_creeper_entity_attached(&self)->bool{self.creeper_native_entity.is_some()}
    #[cfg(feature="qa-creeper-tick-app")]
    pub(crate) fn attach_native_creeper_entity(&mut self,id:i32)->bool{
        if !crate::creeper_native_archive::confirmed(self)||self.creeper_native_entity.is_some()
            ||self.health<=0.||!self.health.is_finite(){return false;}
        self.creeper_native_entity=Some(crate::creeper_entity_native::EntityTicks::new(id));true
    }
    #[cfg(feature="qa-creeper-tick-app")]
    pub(crate) fn native_creeper_entity_step(&mut self,completed_tick:u64,current:Option<crate::creeper_fuse_native::Observation>,
        cached:Option<crate::creeper_fuse_native::Observation>,move_enabled:bool,can_claim:bool)->Option<crate::creeper_entity_native::Receipt>{
        if !crate::creeper_native_archive::confirmed(self)||self.health<=0.||!self.health.is_finite(){return None;}
        self.creeper_native_entity.as_mut()?.step(&mut self.creeper_native_fuse,self.creeper_charged,completed_tick,current,cached,move_enabled,can_claim)
    }
    #[cfg(feature="qa-creeper-ai-app")]
    pub(crate) fn native_creeper_ai_step(&mut self,tick:u64,input:crate::creeper_entity_native::AiInput,
        draws:&mut impl crate::slime_spawn::NaturalDraws)->Option<crate::creeper_entity_native::AiReceipt>{
        if !crate::creeper_native_archive::confirmed(self)||!self.health.is_finite()||self.health<=0.
            ||!crate::vehicle::finite(self.vel){return None;}
        let receipt=self.creeper_native_entity.as_mut()?.step_native_ai(&mut self.creeper_native_fuse,self.creeper_charged,tick,input,draws)?;
        if receipt.liquid_jump{
            // Java jumpInLiquid adds f32 0.04 promoted to f64, in
            // blocks/tick; the engine's velocity is blocks/second.
            self.vel.y=((f64::from(self.vel.y)/20.+f64::from(0.04f32))*20.)as f32;
        }
        Some(receipt)
    }
    #[cfg(feature="qa-general58-stage")]
    pub(crate) fn begin_native_creeper_room(&mut self,runtime_id:i32)->bool{
        if !self.native_creeper_entity_attached()&&!self.attach_native_creeper_entity(runtime_id){return false;}
        let Some(entity)=self.creeper_native_entity.as_mut()else{return false;};
        entity.begin_room_target_gate();true
    }
    #[cfg(feature="qa-creeper-tick-app")]
    pub(crate) fn native_creeper_entity_snapshot(&self)->Option<(i32,i32,u8,bool)>{
        self.creeper_native_entity.map(|e|(e.runtime_id(),e.entity_tick(),self.creeper_native_fuse.ticks(),e.movement_owned()))
    }
    #[cfg(feature="qa-creeper-finalize-native")]
    pub(crate) fn native_creeper_traits(&self)->Option<crate::creeper_finalize::Traits>{
        (self.kind==MobKind::Creeper).then_some(self.creeper_native_traits).flatten()
    }
    #[cfg(feature="qa-creeper-finalize-native")]
    pub(crate) fn set_native_creeper_traits(&mut self,traits:crate::creeper_finalize::Traits)->bool{
        if self.kind!=MobKind::Creeper||!traits.valid(){return false;}
        self.creeper_native_traits=Some(traits);true
    }
    /// Explicit direct egg origin; not a natural ordinary census receipt.
    /// The body remains its real native Creeper and has a single NCR1
    /// carrier under the signed CGE1 outer witness. Never a farm row.
    #[cfg(feature="qa-creeper-egg-direct")]
    pub(crate) fn creeper_egg_body(&self)->bool{self.creeper_egg_body}
    #[cfg(feature="qa-creeper-egg-direct")]
    pub(crate) fn mark_creeper_egg_body(&mut self)->bool{
        if self.kind!=MobKind::Creeper||self.id==0||self.id&1==0||self.native_creeper_traits().is_none()
            ||self.ordinary_spawn_kind.is_some()||self.farm_kept||self.eco_id.is_some()||self.egg_spawned||self.is_juvenile(){return false;}
        #[cfg(feature="qa-masmorra")] if self.de_gerador{return false;}
        self.creeper_egg_body=true;true
    }
    #[cfg(feature="qa-farm-source-dimensions")]
    pub(crate) fn select_source_farm_dimensions(&mut self)->bool{
        let selected=crate::creeper_game_damage::source_farm_dimensions(self.kind,self.is_juvenile()).is_some();
        // The bear has its own verified age scale, without enlarging the
        // creeper farm damage classification to unverified body types.
        #[cfg(feature="qa-spawn-egg-polar-bear")] let selected=selected||self.kind==MobKind::PolarBear;
        #[cfg(feature="qa-spawn-egg-goat-native")] let selected=selected||self.kind==MobKind::Goat;
        self.source_farm_dimensions_selected=selected;selected
    }
    #[cfg(feature="qa-spawn-egg-farm")]
    pub(crate) fn mark_egg_spawned(&mut self)->bool{
        #[cfg(feature="qa-normal-egg-cow-fixture")]
        if self.normal_cow_marker().is_some(){return false}
        let supported=matches!(self.kind,MobKind::Chicken|MobKind::Cow|MobKind::Pig|MobKind::Sheep);
        #[cfg(feature="qa-spawn-egg-mooshroom")] let supported=supported||self.kind.is_mooshroom();
        #[cfg(feature="qa-spawn-egg-polar-bear")] let supported=supported||self.kind==MobKind::PolarBear;
        if !supported||!self.select_source_farm_dimensions(){return false;}
        self.egg_spawned=true;true
    }
    #[cfg(feature="qa-spawn-egg-farm")]
    pub(crate) fn mark_egg_rabbit(&mut self,v:crate::spawn_egg_farm::RabbitVariant)->bool{if self.kind!=MobKind::Rabbit||!self.select_source_farm_dimensions(){return false;}self.egg_rabbit_variant=Some(v);self.egg_spawned=true;true}
    #[cfg(feature="qa-spawn-egg-farm")]
    pub(crate) fn egg_rabbit_variant(&self)->Option<crate::spawn_egg_farm::RabbitVariant>{self.egg_rabbit_variant}
    #[cfg(feature="qa-spawn-egg-farm")]
    pub(crate) fn egg_spawned(&self)->bool{self.egg_spawned}
    #[cfg(feature="qa-normal-egg-cow-fixture")]
    pub(crate) fn normal_cow_marker(&self)->Option<crate::normal_egg_origin_core::Marker>{
        let [lo,hi,token]=self.normal_cow_lifetime;
        let instance=crate::normal_egg_origin_core::Instance::from_observed(u128::from(lo)|(u128::from(hi)<<64))?;
        (token!=0).then_some(crate::normal_egg_origin_core::Marker{instance,token})
    }
    /// Only selected adult Cow in the explicit app fixture. The normal
    /// lifetime stamp is independent of the signed QA origin bit.
    #[cfg(feature="qa-normal-egg-cow-fixture")]
    pub(crate) fn mark_normal_cow(&mut self,marker:crate::normal_egg_origin_core::Marker,from_detached:bool)->bool{
        if !crate::save::normal_egg_profile::fixture_access()||self.kind!=MobKind::Cow||self.id==0||self.id&1==0||self.id>u64::MAX>>1
            ||!self.farm_kept||self.eco_id.is_some()||self.is_juvenile()||self.normal_cow_lifetime!=[0;3]||marker.token==0
            ||self.egg_spawned!=from_detached||!self.select_source_farm_dimensions(){return false}
        let raw=marker.instance.raw();self.normal_cow_lifetime=[raw as u64,(raw>>64) as u64,marker.token];self.egg_spawned=false;true
    }
    #[cfg(all(test,feature="qa-normal-egg-cow-traits-carrier"))]
    pub(crate) fn normal_cow_finalized_traits(&self)->Option<CowFinalizedTraits>{self.normal_cow_finalized_traits}
    /// Private raw metadata carrier only; the actual Cow attribute base,
    /// AI and source-world RNG owner are deliberately not selected.
    #[cfg(all(test,feature="qa-normal-egg-cow-traits-carrier"))]
    pub(crate) fn mark_normal_cow_finalized(&mut self,marker:crate::normal_egg_origin_core::Marker,
        from_detached:bool,traits:CowFinalizedTraits)->bool{
        if crate::save::normal_egg_profile::finalized::scope_instance()!=Some(marker.instance.raw())
            ||self.normal_cow_finalized_traits.is_some()||!traits.valid(){return false}
        if !self.mark_normal_cow(marker,from_detached){return false}
        self.normal_cow_finalized_traits=Some(traits);true
    }

    #[cfg(feature="qa-spawn-egg-goat-native")]
    pub(crate) fn mark_goat_source(&mut self,t:crate::goat_egg_traits::Traits)->bool{
        if self.kind!=MobKind::Goat||!t.valid()||t.baby!=self.is_juvenile()||!self.select_source_farm_dimensions()||!self.select_goat_source_horn_qa(){return false;}
        self.egg_spawned=true;self.apply_goat_source_traits(t);true
    }
    #[cfg(feature="qa-spawn-egg-goat-native")]
    fn apply_goat_source_traits(&mut self,t:crate::goat_egg_traits::Traits){
        self.goat_horns=t.horns.count_ones()as u8;self.goat_screaming=t.screaming;
        self.goat_ram_cooldown=f32::from(t.ram)/20.;self.goat_source_traits=Some(t);
    }
    #[cfg(feature="qa-spawn-egg-goat-native")]
    pub(crate) fn goat_source_traits_for_age(&self,baby:bool)->Option<crate::goat_egg_traits::Traits>{
        self.goat_source_traits.map(|mut t|{t.age_boundary(baby);t})
    }
    #[cfg(feature="qa-spawn-egg-goat-native")]
    pub(crate) fn goat_parent_traits(&self)->crate::goat_egg_traits::Traits{
        self.goat_source_traits_for_age(self.is_juvenile()).unwrap_or(crate::goat_egg_traits::Traits{
            // Legacy parent supplies only its known screaming bit; horns
            // are irrelevant to child finalization, not reconstructed.
            horns:0,screaming:self.goat_screaming(),baby:self.is_juvenile(),long_jump:0,ram:0})
    }
    #[cfg(feature="qa-spawn-egg-goat-native")]
    pub(crate) fn goat_source_horn_mask(&self)->Option<u8>{self.goat_source_traits_for_age(self.is_juvenile()).map(|t|t.horns)}
    #[cfg(feature="qa-spawn-egg-goat-native")]
    pub(crate) fn sync_goat_source_age(&mut self){
        if let Some(t)=self.goat_source_traits_for_age(self.is_juvenile()){self.apply_goat_source_traits(t);}
    }
    #[cfg(feature="qa-spawn-egg-goat-native")]
    pub(crate) fn complete_selected_goat_memory(&mut self,ticks:u64){
        if let Some(mut t)=self.goat_source_traits_for_age(self.is_juvenile()){t.advance_memory(ticks);self.apply_goat_source_traits(t);}
    }
    #[cfg(feature="qa-spawn-egg-goat-native")]
    fn reset_selected_goat_ram(&mut self)->bool{
        let Some(mut t)=self.goat_source_traits else{return false};
        let p=self.pos.block_pos();let mut draw=crate::slime_spawn::SchedulerRandom::for_chunk(self.next_rand(),0,crate::chunk::ChunkPos::from_world(p.x,p.z));
        if t.reset_ram(&mut draw){self.apply_goat_source_traits(t);}
        true
    }
    fn reset_goat_ram_cooldown(&mut self){
        #[cfg(feature="qa-spawn-egg-goat-native")] if self.reset_selected_goat_ram(){return}
        let(lo,hi)=if self.goat_screaming{crate::mobs_restantes::GOAT_SCREAMING_COOLDOWN_SECS}else{crate::mobs_restantes::GOAT_RAM_COOLDOWN_SECS};
        self.goat_ram_cooldown=lo+self.rand_f32()*(hi-lo);
    }
    /// Called only after the real horn drop has committed. Selected
    /// side masks never drift from the legacy count bridge.
    fn commit_goat_horn_loss(&mut self){
        #[cfg(feature="qa-spawn-egg-goat-native")]
        if let Some(mut t)=self.goat_source_traits{
            use crate::goat_egg_traits::Side;
            let side=match t.horns{
                1=>Side::Left,2=>Side::Right,3=>{
                    let p=self.pos.block_pos();let mut rng=crate::slime_spawn::SchedulerRandom::for_chunk(self.next_rand(),0,crate::chunk::ChunkPos::from_world(p.x,p.z));
                    let Some(side)=t.dropped_side(&mut rng)else{return};side
                },_=>return};
            if t.commit_horn(side){self.apply_goat_source_traits(t);}return;
        }
        self.goat_horns-=1;
    }
    #[cfg(feature="qa-farm-source-dimensions")]
    pub(crate) fn source_farm_dimensions_selected(&self)->bool{self.source_farm_dimensions_selected}
    pub fn def(&self) -> MobDef {
        let mut def = mob_def(self.kind);
        #[cfg(feature="qa-creeper-finalize-native")]
        if let Some(traits)=self.native_creeper_traits(){def.aggro_range=traits.follow_range()as f32;}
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
        if self.kind==MobKind::Panda
            &&self.panda_personalidade()==crate::panda::Personalidade::Fraco{
            def.max_health=crate::panda::WEAK_HEALTH;
        }
        #[cfg(feature="qa-farm-source-dimensions")]
        if let Some((width,height,_))=self.source_farm_dimensions_selected.then(||crate::creeper_game_damage::source_farm_dimensions(self.kind,self.is_juvenile())).flatten(){
            def.half_width=width*0.5;def.height=height;return def;
        }
        #[cfg(feature="qa-spawn-egg-goat-native")]
        if let Some(t)=self.goat_source_traits_for_age(self.is_juvenile()){def.damage=t.attack_damage();}
        let scale = self.visual_scale();
        def.half_width *= scale;
        def.height *= scale;
        def
    }

    #[cfg(feature="qa-ocelot-body")]
    pub(crate) fn new_selected_ocelot(pos:Vec3,id:u64)->Option<Self>{
        crate::ocelot_contract::Ocelot::new(id)?;
        if !crate::vehicle::finite(pos){return None;}
        let m=Self::new(MobKind::Ocelot,pos,id);(m.id==id).then_some(m)
    }
    #[cfg(feature="qa-ocelot-body")]
    pub(crate) fn ocelot_held_interact(&mut self,inv:&mut crate::item::Inventory,items:&ItemRegistry,
        ctx:crate::ocelot_contract::UseContext,draw:impl FnMut(u32)->Option<u32>)->crate::ocelot_contract::UseResult{
        use crate::ocelot_contract::{Ocelot,UseResult};
        if self.kind!=MobKind::Ocelot||self.eco_id.is_some(){return UseResult::Refused;}
        let mut o=Ocelot{id:self.id,health:self.health,trusting:self.ocelot_trusting,age_ticks:self.ocelot_age_ticks};
        let result=o.interact(inv,items,ctx,draw);
        self.ocelot_trusting=o.trusting;
        result
    }
    #[cfg(feature="qa-ocelot-breed-core")]
    pub(crate) fn ocelot_full_food_interact(&mut self,inv:&mut crate::item::Inventory,items:&ItemRegistry,
        ctx:crate::ocelot_contract::UseContext,actor:u64,draw:impl FnMut(u32)->Option<u32>)->crate::ocelot_breed::FoodResult{
        use crate::ocelot_breed::FoodResult;
        // Actual Ocelot trust branch has priority. Only AnimalFood
        // delegates, using the same selected stack exactly once.
        let result=self.ocelot_held_interact(inv,items,ctx,draw);
        if result!=crate::ocelot_contract::UseResult::AnimalFood{return FoodResult::Trust(result);}
        FoodResult::Animal(self.ocelot_reproduction.feed(inv,items,actor,ctx.creative))
    }
    #[cfg(feature="qa-parrot-body")]
    pub(crate) fn new_selected_parrot(pos:Vec3,id:u64,draw:impl FnMut(u32)->Option<u32>)->Option<Self>{
        if id==0||((id&!(1u64<<63))|1)!=id||!crate::vehicle::finite(pos){return None;}
        let variant=crate::parrot_contract::Variant::initial(draw)?;
        let mut m=Self::new(MobKind::Parrot,pos,id);if m.id!=id{return None;}
        m.parrot_variant=variant;Some(m)
    }
    #[cfg(feature="qa-parrot-body")]
    pub(crate) fn parrot_held_interact(&mut self,inv:&mut crate::item::Inventory,items:&ItemRegistry,
        ctx:crate::parrot_contract::UseContext,draw:impl FnMut(u32)->Option<u32>)->crate::parrot_contract::UseResult{
        use crate::parrot_contract::{Parrot,UseResult,COOKIE_POISON_TICKS};
        if self.kind!=MobKind::Parrot||self.eco_id.is_some()||self.id==0{return UseResult::Refused;}
        let poison=self.effects.get(EffectKind::Poison).map(|e|(e.remaining*20.).round().clamp(0.,f32::from(COOKIE_POISON_TICKS))as u16).unwrap_or(0);
        let mut p=Parrot{id:self.id,variant:self.parrot_variant,health:self.health,tamed:self.parrot_tamed,
            ordered_sit:self.parrot_sitting,poison_ticks:poison};
        let result=p.interact(inv,items,ctx,draw);
        self.parrot_tamed=p.tamed;self.parrot_sitting=p.ordered_sit;
        if let UseResult::Cookie{poison_ticks,request_lethal_damage,..}=result{
            self.effects.apply_java_periodic(EffectKind::Poison,0,u32::from(poison_ticks));
            if request_lethal_damage{self.hurt(f32::MAX,Vec3::ZERO);}
        }
        result
    }
    #[cfg(feature="qa-parrot-flight")]
    pub(crate) fn tick_selected_parrot_follow(&mut self,w:&World,f:&mut crate::parrot_contract::flight::Flight,
        tick:u64,owner:Vec3,owner_valid:bool,mut active:impl FnMut(IVec3)->bool)->crate::parrot_contract::flight::Event{
        use crate::parrot_contract::{self,flight::Event};
        if self.kind!=MobKind::Parrot||self.id!=f.id||self.health<=0.||!self.health.is_finite()||!crate::vehicle::finite(owner){return Event::Refused;}
        if f.last.checked_add(1)!=Some(tick){return Event::ClockGap;}
        f.last=tick;self.parrot_ride_ticks=self.parrot_ride_ticks.saturating_add(1).min(101);
        if !owner_valid||!self.parrot_tamed||self.parrot_sitting{
            f.following=false;self.vel=Vec3::ZERO;return Event::Idle;
        }
        let delta=owner-self.pos;let d=delta.length();
        if !d.is_finite()||!active(self.pos.block_pos())||!w.is_resident(self.pos.block_pos()){return Event::Refused;}
        if f.following&&d<=1.{f.following=false;self.vel=Vec3::ZERO;return Event::NearOwner;}
        if !f.following&&d<5.{self.vel=Vec3::ZERO;return Event::Idle;}
        if d>=12.{f.following=false;self.vel=Vec3::ZERO;return Event::Remote;}
        f.following=true;
        // Source goal speed multiplier 1, original engine flight
        // conversion of the factual flying attribute, direct resident
        // collision only (not Java flying pathfinder/teleport parity).
        let speed=10.*parrot_contract::FLYING_ATTRIBUTE as f32*self.effects.speed_multiplier();
        let step=delta.normalized()*(speed*0.05).min(d.max(0.));
        let next=self.pos+step;let def=self.def();
        if !active(next.block_pos())||!w.is_resident(next.block_pos())||crate::block::is_water(w.get_block(next.block_pos()))
            ||crate::vehicle::blocked(w,crate::vehicle::body(next,def.half_width,def.height),true){
            self.vel=Vec3::ZERO;return Event::Blocked;
        }
        let(old,vel)=(self.pos,step*20.0);
        let(pos,vel,_,wall)=move_aabb(w,self.pos,vel,def.half_width,def.height,0.05,0.);
        self.pos=pos;self.vel=vel;
        if wall||(pos-next).length()>0.02{self.vel=Vec3::ZERO;return Event::Blocked;}
        if (self.pos-old).length()>0.0001{
            self.yaw=(-step.x).atan2(-step.z);self.walk_phase+=(self.pos-old).length()*4.;
        }
        self.state=MobState::FollowOwner;Event::Moved
    }
    #[cfg(feature="qa-ocelot-ground-move")]
    pub(crate) fn tick_selected_ocelot_ground(&mut self,w:&World,s:&mut crate::ocelot_ground::Session,tick:u64,target:Option<crate::ocelot_goal::Target>,mut active:impl FnMut(IVec3)->bool)->crate::ocelot_ground::Event{
        use crate::{ocelot_ground::{self,Event},ocelot_goal};
        if let Err(e)=s.tick_goal(self,tick,target){return e;}
        let native_def=self.def();
        if !ocelot_ground::ground_check_body(w,self.pos,native_def.half_width,native_def.height,&mut active){self.vel=Vec3::ZERO;return Event::Blocked;}
        let Some(t)=target else{self.vel=Vec3::ZERO;self.state=MobState::Idle;return Event::Idle;};
        let (direction,speed,out)=if s.goal.running(){
            let Some(speed)=s.goal.speed(self,t)else{self.vel=Vec3::ZERO;self.state=MobState::Idle;return Event::Idle;};
            (t.pos-self.pos,speed,Event::Tempted)
        }else if let Some(speed)=ocelot_goal::avoid_speed(self,t){(self.pos-t.pos,speed,Event::Fleeing)}
        else{self.vel=Vec3::ZERO;self.state=MobState::Idle;return Event::Idle;};
        let flat=Vec3::new(direction.x,0.,direction.z);
        if flat.length()<0.0001{self.vel=Vec3::ZERO;return Event::Idle;}
        let speed=10.*crate::ocelot_contract::MOVEMENT_ATTRIBUTE as f32*speed as f32*self.effects.speed_multiplier();
        let step=flat.normalized()*(speed*0.05).min(flat.length());let desired=self.pos+step;let def=self.def();
        if !ocelot_ground::ground_check_body(w,desired,def.half_width,def.height,&mut active){self.vel=Vec3::ZERO;return Event::Blocked;}
        let old=self.pos;let(pos,vel,_,wall)=move_aabb(w,self.pos,Vec3::new(step.x*20.,-0.1,step.z*20.),def.half_width,def.height,0.05,0.);
        self.pos=pos;self.vel=vel;
        if wall||(pos-desired).length()>0.02{self.vel=Vec3::ZERO;return Event::Blocked;}
        if (pos-old).length()>0.0001{self.yaw=(-step.x).atan2(-step.z);self.walk_phase+=(pos-old).length()*4.;}
        self.state=if out==Event::Tempted{MobState::FollowFood}else{MobState::Flee};out
    }
    #[cfg(feature="qa-parrot-perch-core")]
    pub(crate) fn tick_selected_parrot_perch(&mut self,w:&World,state:&mut crate::parrot_perch::Perch,tick:u64,mut active:impl FnMut(IVec3)->bool)->crate::parrot_perch::Event{
        use crate::parrot_perch::{self,Event};
        if self.kind!=MobKind::Parrot||self.id!=state.id||self.health<=0.||!self.health.is_finite()||!crate::vehicle::finite(self.pos){return Event::Refused;}
        if state.last.checked_add(1)!=Some(tick){return Event::ClockGap;}
        state.last=tick;
        if self.parrot_sitting||self.parrot_tamed{state.target=None;self.vel=Vec3::ZERO;return Event::Idle;}
        let Some(target)=state.target else{return Event::Idle;};
        if !active(self.pos.block_pos())||!w.is_resident(self.pos.block_pos())||!parrot_perch::valid_tree_pos(w,target,&mut active){
            state.target=None;self.vel=Vec3::ZERO;return Event::Blocked;
        }
        let destination=parrot_perch::bottom_center(target);let delta=destination-self.pos;let distance=delta.length();
        if !distance.is_finite(){state.target=None;self.vel=Vec3::ZERO;return Event::Refused;}
        if distance<0.02{state.target=None;self.vel=Vec3::ZERO;self.state=MobState::Idle;return Event::Arrived;}
        let speed=10.*crate::parrot_contract::FLYING_ATTRIBUTE as f32*self.effects.speed_multiplier();
        // Conservative two-leg approach to the top of the perch: rise
        // before crossing the support, descend only after horizontal
        // alignment. Every leg still passes actual collision; this is
        // not a claim of complete Java pathfinding.
        let flat=Vec3::new(delta.x,0.,delta.z);
        let clearance=destination.y+0.08;
        let travel=if flat.length()>0.02&&self.pos.y<clearance-0.001{Vec3::new(0.,clearance-self.pos.y,0.)}
            else if flat.length()>0.02{flat}else{delta};
        let stride=(speed*0.05).min(travel.length());let step=travel.normalized()*stride;
        let next=if travel==delta&&stride>=travel.length(){destination}else{self.pos+step};let def=self.def();
        if !active(next.block_pos())||!w.is_resident(next.block_pos())||crate::block::fluid_info(w.get_block(next.block_pos())).is_some()
            ||crate::vehicle::blocked(w,crate::vehicle::body(next,def.half_width,def.height),true){
            #[cfg(test)] eprintln!("PARROT_PERCH_BLOCKED_STEP from={:?} next={:?} target={:?}",self.pos,next,target);
            state.target=None;self.vel=Vec3::ZERO;return Event::Blocked;
        }
        let old=self.pos;let(pos,vel,_,wall)=move_aabb(w,self.pos,(next-self.pos)*20.,def.half_width,def.height,0.05,0.);
        self.pos=pos;self.vel=vel;
        if wall||(pos-next).length()>0.02{
            #[cfg(test)] eprintln!("PARROT_PERCH_BLOCKED_COLLISION from={:?} next={:?} actual={:?} wall={wall}",old,next,pos);
            state.target=None;self.vel=Vec3::ZERO;return Event::Blocked;
        }
        if (pos-old).length()>0.0001{self.yaw=(-step.x).atan2(-step.z);self.walk_phase+=(pos-old).length()*4.;}
        self.state=MobState::Wander;Event::Moved
    }
    #[cfg(feature="qa-ocelot-breed-app")]
    pub(crate) fn tick_selected_ocelot_court_motion(&mut self,w:&World,partner:Vec3,mut active:impl FnMut(IVec3)->bool)->crate::ocelot_ground::Event{
        use crate::ocelot_ground::{self,Event};
        if self.kind!=MobKind::Ocelot||!self.ocelot_reproduction.in_love()||self.health<=0.||!self.health.is_finite()||!crate::vehicle::finite(partner){return Event::Refused;}
        let delta=partner-self.pos;let flat=Vec3::new(delta.x,0.,delta.z);let distance=flat.length();
        if !distance.is_finite()||delta.length()>8.||distance<=1.3{self.vel=Vec3::ZERO;self.state=MobState::Idle;return Event::Idle;}
        // Source BreedGoal speed modifier .8 (52013886415). A bounded
        // direct ground path here, not claimed as the full Java navigator.
        let def=self.def();let speed=10.*crate::ocelot_contract::MOVEMENT_ATTRIBUTE as f32*0.8*self.effects.speed_multiplier();
        let step=flat.normalized()*(speed*0.05).min(distance-1.3);let desired=self.pos+step;
        if !ocelot_ground::ground_check_body(w,self.pos,def.half_width,def.height,&mut active)
            ||!ocelot_ground::ground_check_body(w,desired,def.half_width,def.height,&mut active){self.vel=Vec3::ZERO;return Event::Blocked;}
        let old=self.pos;let(pos,vel,_,wall)=move_aabb(w,self.pos,Vec3::new(step.x*20.,-0.1,step.z*20.),def.half_width,def.height,0.05,0.);
        self.pos=pos;self.vel=vel;
        if wall||(pos-desired).length()>0.02{self.vel=Vec3::ZERO;return Event::Blocked;}
        if (pos-old).length()>0.0001{self.yaw=(-step.x).atan2(-step.z);self.walk_phase+=(pos-old).length()*4.;}
        self.state=MobState::Courtship;Event::Tempted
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
    /// Sela em montaria selável (porco, camelo ou strider).
    pub fn mount_saddled(&self)->bool{
        self.pig_saddled&&matches!(self.kind,MobKind::Pig|MobKind::Camel|MobKind::Strider)
    }
    pub(crate) fn restore_pig_saddle(&mut self,saddled:bool){
        self.pig_saddled=saddled&&matches!(self.kind,MobKind::Pig|MobKind::Camel|MobKind::Strider)
            &&!self.is_juvenile()&&self.eco_id.is_none();
    }
    pub(crate) fn saddle_pig(&mut self)->bool{
        if !matches!(self.kind,MobKind::Pig|MobKind::Camel|MobKind::Strider)||self.is_juvenile()||self.pig_saddled||self.health<=0.||self.eco_id.is_some(){return false;}
        self.pig_saddled=true;self.farm_kept=true;true
    }
    // ---- Fauna infernal (fauna_infernal.rs) ----
    /// Brilho da flecha espectral restante (s); 0 = sem brilho.
    pub fn brilho_left(&self)->f32{self.infernal.brilho_left.max(0.)}
    pub(crate) fn aplicar_brilho(&mut self){
        self.infernal.brilho_left=crate::fauna_infernal::BRILHO_SECS;
    }
    /// Examinando lingote do escambo (modelo/olhar).
    pub fn escambando(&self)->bool{
        self.kind==MobKind::Piglin&&self.infernal.troca_left>0.
    }
    #[cfg(feature="qa-barter-escrow")]
    fn take_barter_escrow(&mut self)->Option<crate::drops::DroppedItem>{
        let escrow=self.infernal.escrow.take();
        if escrow.is_some(){self.infernal.troca_left=0.;}
        escrow.map(|e|e.drop)
    }
    /// Strider fora da lava treme (modelo sacode).
    pub fn strider_tremendo(&self,world:&World)->bool{
        self.kind==MobKind::Strider&&!sobre_lava(world,self.pos)
    }
    pub fn camel_sitting(&self)->bool{self.kind==MobKind::Camel&&self.camel_sitting}
    pub fn camel_dashing(&self)->bool{self.kind==MobKind::Camel&&self.dash_left>0.}
    pub fn sniffer_sniffing(&self)->bool{self.kind==MobKind::Sniffer&&self.sniff_left>0.}
    pub(crate) fn set_sniff_cooldown(&mut self,secs:f32){self.sniff_cooldown=secs;}
    pub fn bogged_sheared(&self)->bool{self.kind==MobKind::Bogged&&self.bogged_sheared}
    pub fn creaking_heart(&self)->Option<IVec3>{
        (self.kind==MobKind::Creaking).then_some(self.creaking_heart).flatten()
    }
    pub fn creaking_observed(&self)->bool{self.kind==MobKind::Creaking&&self.creaking_observed}
    pub(crate) fn set_creaking_heart(&mut self,heart:IVec3){
        if self.kind==MobKind::Creaking{self.creaking_heart=Some(heart);}
    }
    /// Filhote recém-nascido (ovo do farejador): cresce no relógio
    /// de reprodução comum. O `until` é absoluto no relógio do
    /// curral; quem restaura/nasce sem relógio usa um horizonte
    /// grande e a alimentação encurta, como nos demais filhotes
    /// restaurados sem idade conhecida.
    pub(crate) fn make_juvenile(&mut self){
        self.breeding=crate::breeding::AnimalAge::Juvenile{
            until:crate::breeding::GROW_TICKS,
        };
    }
    /// Tesoura no bogged: tira os cogumelos das costas (2 cogumelos,
    /// como no clássico); só uma vez.
    pub(crate) fn shear_bogged(&mut self)->bool{
        if self.kind!=MobKind::Bogged||self.bogged_sheared||self.health<=0.{return false;}
        self.bogged_sheared=true;true
    }
    // ---- Allay / axolote / cabra (mobs_restantes.rs) ----
    pub fn allay_given(&self)->Option<crate::item::ItemStack>{
        (self.kind==MobKind::Allay).then_some(self.allay_given).flatten()
    }
    pub fn allay_carry(&self)->Option<crate::item::ItemStack>{
        (self.kind==MobKind::Allay).then_some(self.allay_carry).flatten()
    }
    pub fn allay_dancing(&self)->bool{self.kind==MobKind::Allay&&self.allay_dancing}
    /// Entrega um item ao allay: ele passa a buscar itens iguais
    /// no chão. `cap` é o tamanho máximo da pilha coletada
    /// (max_stack do item, decidido pela casca com o registro).
    pub(crate) fn give_allay_item(&mut self,stack:crate::item::ItemStack,cap:u8)->bool{
        let Some(real_cap)=crate::farm_save::compact_carrier_capacity(stack)else{return false;};
        if self.kind!=MobKind::Allay||self.health<=0.||self.allay_given.is_some()||cap==0{return false;}
        let mut given=stack;given.count=1;
        self.allay_given=Some(given);
        self.allay_carry_cap=cap.min(real_cap);
        self.farm_kept=true;
        true
    }
    /// Replace the held item only AFTER the real selected inventory stack
    /// passes compact-carrier validation and survival consumption succeeds.
    /// Outer Some means transaction committed; old stack, if any, is
    /// returned unchanged to the caller for inventory/drop delivery.
    pub(crate) fn exchange_allay_item(&mut self,inventory:&mut crate::item::Inventory,
        creative:bool)->Option<Option<crate::item::ItemStack>>{
        if self.kind!=MobKind::Allay||self.health<=0.{return None;}
        let slot=inventory.selected;
        let stack=inventory.slots.get(slot).copied().flatten()?;
        let cap=crate::farm_save::compact_carrier_capacity(stack)?;
        if !creative&&!inventory.consume_from(slot,1){return None;}
        let old=self.allay_given.replace(crate::item::ItemStack{count:1,..stack});
        self.allay_carry_cap=cap;self.farm_kept=true;Some(old)
    }
    /// Mão vazia no allay: devolve o item dado (a pilha coletada
    /// ele entrega sozinho perto do jogador).
    pub(crate) fn take_allay_item(&mut self)->Option<crate::item::ItemStack>{
        if self.kind!=MobKind::Allay{return None;}
        self.allay_given.take()
    }
    pub(crate) fn restore_allay(&mut self,given:Option<crate::item::ItemStack>,
        carry:Option<crate::item::ItemStack>){
        if self.kind==MobKind::Allay{
            self.allay_given=given;self.allay_carry=carry;
            self.allay_carry_cap=given.or(carry).and_then(crate::farm_save::compact_carrier_capacity).unwrap_or(64);
        }
    }
    #[cfg(test)]
    pub(crate) fn restore_allay_carry(&mut self,carry:Option<crate::item::ItemStack>){
        if self.kind==MobKind::Allay{self.allay_carry=carry;}
    }
    /// Duplicação com fragmento de ametista: só dançando perto
    /// de toca-discos tocando, com recarga longa. A casca spawna
    /// o novo allay e consome o fragmento se isto devolver true.
    pub(crate) fn try_duplicate_allay(&mut self)->bool{
        if self.kind!=MobKind::Allay||self.health<=0.||!self.allay_dancing
            ||self.allay_dup_cooldown>0.{return false;}
        self.allay_dup_cooldown=crate::mobs_restantes::ALLAY_DUPLICATE_COOLDOWN_SECS;
        true
    }
    pub fn axolotl_variant(&self)->u8{self.axolotl_variant}
    pub fn axolotl_playing_dead(&self)->bool{
        self.kind==MobKind::Axolotl&&self.axolotl_play_dead>0.
    }
    pub(crate) fn set_axolotl_variant(&mut self,variant:u8){
        if self.kind==MobKind::Axolotl{
            self.axolotl_variant=variant.min(crate::mobs_restantes::AXOLOTL_VARIANTS-1);
        }
    }
    #[cfg(test)]
    pub(crate) fn set_axolotl_air(&mut self,secs:f32){self.axolotl_air=secs;}
    #[cfg(feature="qa-goat-source-horn")]
    pub(crate) fn select_goat_source_horn_qa(&mut self)->bool{
        if self.kind!=MobKind::Goat||self.eco_id.is_some()||self.id==0||!self.health.is_finite()||self.health<=0.{return false;}
        self.goat_source_horn_selected=true;true
    }
    #[cfg(all(test,feature="qa-goat-horn-atomic"))]
    pub(crate) fn arm_goat_ram_fixture(&mut self,dir:Vec3)->bool{
        if !self.select_goat_source_horn_qa(){return false;}
        self.goat_ram_left=1.4;self.goat_ram_dir=dir;self.goat_ram_hit=false;self.farm_kept=true;true
    }
    #[cfg(feature="qa-general65-stage")]
    pub(crate) fn arm_goat_horn_stage_ram(&mut self,dir:Vec3)->bool{
        if !self.select_goat_source_horn_qa(){return false;}
        self.goat_ram_left=1.4;self.goat_ram_dir=dir;self.goat_ram_hit=false;true
    }
    #[cfg(feature="qa-goat-runup-movement")]
    pub(crate) fn start_goat_runup(&mut self,w:&World,target:IVec3,tick:u64,active:impl FnMut(IVec3)->bool)->Option<crate::mobs_restantes::goat_runup_movement::Session>{
        use crate::mobs_restantes::{goat_runup_geometry as geo,goat_runup_movement::Session};
        // The selected fixture is adult, resident and not already ramming.
        // Baby hit rules and ordinary AI admission are separate.
        if self.kind!=MobKind::Goat||self.eco_id.is_some()||self.id==0||self.is_juvenile()||self.goat_ramming()
            ||!self.health.is_finite()||self.health<=0.{return None;}
        let p=geo::plan(w,self.pos,target,active)?;
        if !self.select_goat_source_horn_qa(){return None;}
        self.goat_prepare=0.;self.vel=Vec3::ZERO;
        Some(Session::new(self.id,p,tick))
    }
    #[cfg(feature="qa-goat-runup-movement")]
    pub(crate) fn tick_goat_runup(&mut self,w:&World,s:&mut crate::mobs_restantes::goat_runup_movement::Session,target:IVec3,tick:u64,mut active:impl FnMut(IVec3)->bool)->crate::mobs_restantes::goat_runup_movement::Event{
        use crate::mobs_restantes::{goat_runup_geometry as geo,goat_runup_movement::Event,ram_policy as timing};
        if s.done||self.id!=s.id||self.kind!=MobKind::Goat||!self.goat_source_horn_selected||self.health<=0.||!self.health.is_finite(){return Event::Refused;}
        if s.last.checked_add(1)!=Some(tick){return Event::ClockGap;}
        s.last=tick;
        let refuse=|m:&mut Mob,s:&mut crate::mobs_restantes::goat_runup_movement::Session|{s.done=true;m.goat_prepare=0.;m.vel=Vec3::ZERO;m.state=MobState::Idle;Event::Refused};
        if tick.saturating_sub(s.started)>=u64::from(timing::PREPARE_TIMEOUT){return refuse(self,s);}
        // Target block change invalidates the route and the reached-start
        // timestamp. The same bounded attempt does not gain extra time.
        if target!=s.plan.target{
            let Some(new)=geo::plan(w,self.pos,target,&mut active)else{return refuse(self,s);};
            s.plan=new;s.next=0;s.windup=None;s.replans=s.replans.saturating_add(1);
            self.goat_prepare=0.;self.vel=Vec3::ZERO;return Event::Replanned;
        }
        if let Some(p)=s.plan.route.get(s.next).copied(){
            let delta=p-self.pos;let planar=Vec3::new(delta.x,0.,delta.z);let len=planar.length();
            if delta.y.abs()>0.05{return refuse(self,s);}
            #[cfg(feature="qa-goat-native-ram-app")]
            let max_speed=10.*crate::mobs_restantes::goat_ram_force::SOURCE_MOVE_ATTRIBUTE*timing::PREPARE_SPEED_MULTIPLIER*self.effects.speed_multiplier();
            #[cfg(not(feature="qa-goat-native-ram-app"))]
            let max_speed=self.def().speed*timing::PREPARE_SPEED_MULTIPLIER;
            let advance=(max_speed*0.05).min(len);
            let step=if len>0.0001{planar*(advance/len)}else{Vec3::ZERO};
            let desired=self.pos+step;
            if !geo::checked_step(w,self.pos,desired,&mut active){return refuse(self,s);}
            let def=self.def();let (pos,vel,_,wall)=move_aabb(w,self.pos,Vec3::new(step.x/0.05,-0.1,step.z/0.05),def.half_width,def.height,0.05,0.);
            self.pos=pos;self.vel=vel;
            if wall||(pos-desired).length()>0.02{return refuse(self,s);}
            self.state=MobState::Chase;
            if advance>0.0001{self.yaw=(-step.x).atan2(-step.z);self.walk_phase+=advance*4.;}
            if (p-self.pos).length()<0.02{s.next+=1;}
            if s.next<s.plan.route.len(){return Event::Approaching;}
        }
        let start=Vec3::new(s.plan.start.x as f32+0.5,s.plan.start.y as f32,s.plan.start.z as f32+0.5);
        if (self.pos-start).length()>0.03||!geo::checked_step(w,self.pos,self.pos,&mut active){return refuse(self,s);}
        let target_pos=Vec3::new(target.x as f32+0.5,target.y as f32,target.z as f32+0.5);
        let offset=target_pos-self.pos;let dir=Vec3::new(offset.x,0.,offset.z).normalized();
        self.yaw=(-dir.x).atan2(-dir.z);self.vel=Vec3::ZERO;self.state=MobState::Graze;
        let wind=s.windup.get_or_insert_with(||timing::Windup::at_validated_start(tick));
        self.goat_prepare=1.;
        if wind.ready(tick)==Some(true){
            // A one-shot ready receipt; the actual ram target/hit/terminal
            // adapter is a separate step, not a fabricated strike.
            s.done=true;self.goat_prepare=0.;
            #[cfg(feature="qa-goat-ram-terminal")] {s.ready_dir=Some(dir);}
            return Event::Ready(dir);
        }
        Event::Preparing
    }
    #[cfg(feature="qa-goat-ram-terminal")]
    pub(crate) fn begin_goat_ram(&mut self,s:&mut crate::mobs_restantes::goat_runup_movement::Session)->Option<crate::mobs_restantes::goat_ram_terminal::Ram>{
        use crate::mobs_restantes::{goat_ram_terminal::Ram,ram_policy};
        if self.id!=s.id||!s.done||!self.goat_source_horn_selected||self.goat_ramming()||self.health<=0.{return None;}
        let dir=s.ready_dir.take()?;
        let target=s.plan.target;
        let goal=Vec3::new(target.x as f32+0.5,target.y as f32,target.z as f32+0.5);
        // Exact engine center target for this bounded flat adapter, not a
        // claim about Java's edge-coordinate or pathfinder implementation.
        if !dir.x.is_finite()||!dir.z.is_finite()||dir.length()<0.99{return None;}
        self.goat_ram_dir=dir;self.goat_ram_hit=false;
        self.goat_ram_left=f32::from(ram_policy::RAM_TIMEOUT)/20.;
        self.goat_prepare=0.;self.state=MobState::Chase;
        Some(Ram{id:self.id,dir,goal,started:s.last,last:s.last,done:false})
    }
    #[cfg(feature="qa-goat-ram-terminal")]
    pub(crate) fn tick_goat_ram(&mut self,w:&World,r:&mut crate::mobs_restantes::goat_ram_terminal::Ram,tick:u64,
        target_body:Option<Aabb>,ground:&mut Vec<crate::drops::DroppedItem>,
        mut active:impl FnMut(IVec3)->bool,mut bounded:impl FnMut(u32)->Option<u32>)->crate::mobs_restantes::goat_ram_terminal::Event{
        use crate::mobs_restantes::{self as mr,goat_ram_terminal::{Event,Reason},ram_policy};
        if r.done||r.id!=self.id||!self.goat_source_horn_selected||self.health<=0.||self.kind!=MobKind::Goat{return Event::Refused;}
        if r.last.checked_add(1)!=Some(tick){return Event::ClockGap;}
        r.last=tick;self.goat_ram_left=(self.goat_ram_left-0.05).max(0.);
        let mut finish=|m:&mut Mob,r:&mut crate::mobs_restantes::goat_ram_terminal::Ram,mut reason:Reason,bounded:&mut dyn FnMut(u32)->Option<u32>|{
            r.done=true;m.goat_ram_left=0.;m.vel=Vec3::ZERO;m.state=MobState::Idle;
            // Validate the bounded delay before any horn or hit receipt.
            let Some(cooldown)=ram_policy::sample_cooldown(m.goat_screaming,bounded)else{return Event::Refused;};
            #[cfg(feature="qa-spawn-egg-goat-native")]
            if let Some(mut t)=m.goat_source_traits{t.ram=cooldown;m.apply_goat_source_traits(t);}
            if matches!(reason,Reason::Horn{..}){
                let dropped=mr::stage_source_horn_drop(w,m.pos+Vec3::new(0.,0.8,0.),ground);
                if dropped{m.commit_goat_horn_loss();}
                reason=Reason::Horn{dropped};
            }
            if matches!(reason,Reason::Hit{..}){m.goat_ram_hit=true;}
            // The selected App adapter must store and honor this receipt.
            Event::Finished{reason,cooldown}
        };
        if tick.saturating_sub(r.started)>=u64::from(ram_policy::RAM_TIMEOUT){return finish(self,r,Reason::Timeout,&mut bounded);}
        if !active(self.pos.block_pos())||!w.is_resident(self.pos.block_pos()){
            r.done=true;self.goat_ram_left=0.;self.vel=Vec3::ZERO;return Event::Refused;
        }
        // Actual body contact precedes the block snap predicate. Do not
        // synthesize a strike merely because the target block was reached.
        if target_body.is_some_and(|b|b.intersects(self.aabb())){
            let reason=Reason::Hit{raw_damage:self.def().damage,dir:r.dir};
            return finish(self,r,reason,&mut bounded);
        }
        #[cfg(feature="qa-goat-native-ram-app")]
        let speed=10.*mr::goat_ram_force::SOURCE_MOVE_ATTRIBUTE*ram_policy::RAM_SPEED_MULTIPLIER*self.effects.speed_multiplier();
        #[cfg(not(feature="qa-goat-native-ram-app"))]
        let speed=self.def().speed*ram_policy::RAM_SPEED_MULTIPLIER;
        let horizontal=r.dir*speed;
        if self.goat_horns>0&&!self.is_juvenile()&&mr::source_horn_contact(w,self.pos,horizontal).is_some(){
            return finish(self,r,Reason::Horn{dropped:false},&mut bounded);
        }
        let remaining=(r.goal-self.pos).dot(r.dir);
        if remaining<=0.02{return finish(self,r,Reason::Reached,&mut bounded);}
        let delta=r.dir*(remaining.min(speed*0.05));let next=self.pos+delta;
        if !active(next.block_pos())||!w.is_resident(next.block_pos()){
            r.done=true;self.goat_ram_left=0.;self.vel=Vec3::ZERO;return Event::Refused;
        }
        let def=self.def();
        let (pos,vel,_,wall)=move_aabb(w,self.pos,Vec3::new(delta.x/0.05,-0.1,delta.z/0.05),def.half_width,def.height,0.05,0.);
        self.pos=pos;self.vel=vel;self.yaw=(-r.dir.x).atan2(-r.dir.z);self.walk_phase+=delta.length()*4.;self.state=MobState::Chase;
        if wall{return finish(self,r,Reason::Blocked,&mut bounded);}
        Event::Running
    }
    pub fn goat_horns(&self)->u8{if self.kind==MobKind::Goat{self.goat_horns}else{0}}
    pub fn goat_screaming(&self)->bool{self.kind==MobKind::Goat&&self.goat_screaming}
    pub fn goat_preparing(&self)->bool{self.kind==MobKind::Goat&&self.goat_prepare>0.}
    pub fn goat_ramming(&self)->bool{self.kind==MobKind::Goat&&self.goat_ram_left>0.}
    #[cfg(any(test,feature="qa-goat-ordinary-horn-proof"))]
    pub(crate) fn set_goat_ram_cooldown(&mut self,secs:f32){self.goat_ram_cooldown=secs;}
    pub fn turtle_home(&self)->Option<IVec3>{
        (self.kind==MobKind::Turtle).then_some(self.turtle_home).flatten()
    }
    pub fn turtle_pregnant(&self)->bool{
        self.kind==MobKind::Turtle&&self.turtle_pregnant
    }
    pub(crate) fn set_turtle_home(&mut self,home:IVec3){
        if self.kind==MobKind::Turtle{self.turtle_home=Some(home);}
    }
    pub(crate) fn restore_turtle(&mut self,home:Option<IVec3>,pregnant:bool){
        if self.kind==MobKind::Turtle{
            self.turtle_home=home;self.turtle_pregnant=pregnant;
        }
    }
    /// Par reprodutivo fechou: a fêmea fica grávida e volta à
    /// praia natal p/ botar (o macho só entra em recarga).
    pub(crate) fn make_turtle_pregnant(&mut self){
        if self.kind==MobKind::Turtle&&!self.is_juvenile(){
            self.turtle_pregnant=true;
            self.turtle_lay_left=0.;
            if self.turtle_home.is_none(){
                self.turtle_home=Some(self.pos.block_pos());
            }
        }
    }
    pub fn dolphin_guide(&self)->Option<IVec3>{
        (self.kind==MobKind::Dolphin).then_some(self.dolphin_guide).flatten()
    }
    pub fn dolphin_returning(&self)->bool{
        self.kind==MobKind::Dolphin&&self.dolphin_return
    }
    pub(crate) fn set_dolphin_guide(&mut self,guide:Option<IVec3>){
        if self.kind==MobKind::Dolphin{
            self.dolphin_guide=guide;self.dolphin_return=false;
        }
    }
    pub(crate) fn restore_dolphin(&mut self,guide:Option<IVec3>,moist_secs:f32){
        if self.kind==MobKind::Dolphin{
            self.dolphin_guide=guide;
            self.dolphin_moist=moist_secs.clamp(0.,crate::golfinho::MOIST_SECS);
        }
    }
    pub fn dolphin_moist_secs(&self)->f32{
        if self.kind==MobKind::Dolphin{self.dolphin_moist.max(0.)}else{0.}
    }
    #[cfg(test)]
    pub(crate) fn set_dolphin_moist(&mut self,secs:f32){self.dolphin_moist=secs;}
    // ---- Raposa (raposa.rs) ----
    pub fn fox_variant(&self)->crate::raposa::Variante{self.fox_variant}
    pub fn fox_held(&self)->Option<crate::item::ItemStack>{
        (self.kind==MobKind::Fox).then_some(self.fox_held).flatten()
    }
    pub fn fox_trusting(&self)->bool{self.kind==MobKind::Fox&&self.fox_trusting}
    pub fn fox_sleeping(&self)->bool{
        self.kind==MobKind::Fox&&self.state==MobState::Sleep
    }
    pub(crate) fn set_fox_variant(&mut self,variant:crate::raposa::Variante){
        if self.kind==MobKind::Fox{self.fox_variant=variant;}
    }
    pub(crate) fn set_fox_held(&mut self,held:Option<crate::item::ItemStack>){
        if self.kind==MobKind::Fox&&held.is_none_or(|s|crate::farm_save::compact_carrier_capacity(s).is_some()){
            self.fox_held=held.map(|mut s|{s.count=1;s});
            self.fox_eat_left=crate::raposa::EAT_SECS;
        }
    }
    /// Filhote de reprodução: confia no jogador (não foge) e
    /// persiste no curral, como no clássico.
    pub(crate) fn make_fox_trusting(&mut self){
        if self.kind==MobKind::Fox{
            self.fox_trusting=true;self.farm_kept=true;
        }
    }
    pub(crate) fn restore_fox(&mut self,variant:crate::raposa::Variante,
        held:Option<crate::item::ItemStack>,trusting:bool){
        if self.kind==MobKind::Fox{
            self.fox_variant=variant;
            self.fox_held=held.map(|mut s|{s.count=1;s});
            self.fox_trusting=trusting;
            self.fox_eat_left=crate::raposa::EAT_SECS;
        }
    }
    // ---- Urso polar (urso.rs) ----
    /// Em pé atacando (modelo levanta o tronco).
    pub fn bear_standing(&self)->bool{
        self.kind==MobKind::PolarBear&&self.bear_stand_left>0.
    }
    /// 0..=1 do gesto de ficar em pé, p/ o modelo.
    pub fn bear_stand_progress(&self)->f32{
        if self.kind!=MobKind::PolarBear{return 0.;}
        #[cfg(feature="qa-spawn-egg-polar-bear")]
        if self.egg_spawned{return self.bear_client_pose.progress();}
        (self.bear_stand_left/crate::urso::STAND_SECS).clamp(0.,1.)
    }
    #[cfg(feature="qa-spawn-egg-polar-bear")]
    pub(crate) fn complete_selected_bear_visual(&mut self,ticks:u64,partial:f32){
        if self.kind!=MobKind::PolarBear||!self.egg_spawned{return}
        let standing=self.bear_standing();self.bear_client_pose.advance(standing,ticks,partial);
    }
    // ---- Panda (panda.rs) ----
    pub fn panda_genes(&self)->(crate::panda::Personalidade,crate::panda::Personalidade){
        self.panda_genes
    }
    pub fn panda_personalidade(&self)->crate::panda::Personalidade{
        crate::panda::fenotipo(self.panda_genes.0,self.panda_genes.1)
    }
    pub fn panda_held(&self)->Option<crate::item::ItemStack>{
        (self.kind==MobKind::Panda).then_some(self.panda_held).flatten()
    }
    /// Sentado (comendo ou preguiçoso descansando): modelo senta.
    pub fn panda_sitting(&self)->bool{
        self.kind==MobKind::Panda&&(self.panda_held.is_some()||self.panda_sit_left>0.)
    }
    /// Rolando (brincalhão): 0..=1 do giro p/ o modelo.
    pub fn panda_roll_progress(&self)->f32{
        if self.kind!=MobKind::Panda||self.panda_roll_left<=0.{return 0.;}
        (1.-self.panda_roll_left/1.2).clamp(0.,1.)
    }
    pub(crate) fn set_panda_genes(&mut self,
        principal:crate::panda::Personalidade,oculto:crate::panda::Personalidade){
        if self.kind!=MobKind::Panda{return;}
        self.panda_genes=(principal,oculto);
        // Fraco tem metade da vida; ao trocar o gene, ajusta o teto.
        let max=self.def().max_health;
        if self.health>max{self.health=max;}
    }
    pub(crate) fn restore_panda(&mut self,
        principal:crate::panda::Personalidade,oculto:crate::panda::Personalidade){
        self.set_panda_genes(principal,oculto);
    }
    #[cfg(test)]
    pub(crate) fn set_panda_sneeze_left(&mut self,secs:f32){
        self.panda_sneeze_left=secs;
    }
    pub(crate) fn restore_goat(&mut self,horns:u8,screaming:bool){
        if self.kind==MobKind::Goat{
            self.goat_horns=horns.min(2);self.goat_screaming=screaming;
        }
    }
    /// Camelo montado: WASD relativo à câmera (como o cavalo), sem
    /// vara; espaço dispara o dash com recarga. Um assento só —
    /// singleplayer não tem segundo jogador para o banco de trás.
    pub(crate) fn steer_camel(&mut self,world:&World,yaw:f32,forward:f32,side:f32,dash:bool,dt:f32){
        if self.kind!=MobKind::Camel||!self.mount_saddled()||!dt.is_finite()||dt<=0.{return;}
        let dt=dt.min(0.05);
        self.pig_controlled=true;
        self.camel_sitting=false;
        self.dash_cooldown=(self.dash_cooldown-dt).max(0.);
        if dash&&self.dash_cooldown<=0.&&forward>0.{
            self.dash_left=crate::mobs_novos::CAMEL_DASH_SECS;
            self.dash_cooldown=crate::mobs_novos::CAMEL_DASH_COOLDOWN_SECS;
        }
        self.dash_left=(self.dash_left-dt).max(0.);
        let speed=if self.dash_left>0.{crate::mobs_novos::CAMEL_DASH_SPEED}
            else{crate::mobs_novos::CAMEL_RIDE_SPEED};
        let (sin,cos)=(yaw.sin(),yaw.cos());
        // Frente da câmera = (-sin,-cos); direita = (cos,-sin).
        let wish=Vec3::new(-sin*forward+cos*side,0.,-cos*forward-sin*side);
        let wish=if wish.length()>1.{wish.normalized()}else{wish};
        if wish.length()>0.01{self.yaw=(-wish.x).atan2(-wish.z);}
        self.vel.x=wish.x*speed;
        self.vel.z=wish.z*speed;
        self.vel.y=(self.vel.y-32.*dt).max(-55.);
        let prior=self.pos;
        let def=self.def();
        let (pos,vel,_,_)=move_aabb(world,self.pos,self.vel,def.half_width.max(crate::physics::PLAYER_HALF_WIDTH),
            def.height+crate::physics::PLAYER_HEIGHT,dt,1.02);
        self.pos=pos;self.vel=vel;
        let moved=self.pos-prior;self.walk_phase+=moved.x.hypot(moved.z)*2.2;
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
    /// Strider montado: guiado pela vara de fungo distorcido
    /// na direção da câmera (como o porco); rápido sobre a
    /// lava, lento e tremendo fora dela. Sem vara, para.
    pub(crate) fn steer_strider(&mut self,world:&World,yaw:f32,controlled:bool,dt:f32){
        if self.kind!=MobKind::Strider||!self.mount_saddled()||!dt.is_finite()||dt<=0.{return;}
        let dt=dt.min(0.05);
        self.pig_controlled=true;
        let na_lava=sobre_lava(world,self.pos);
        let speed=if na_lava{4.4}else{1.4};
        if controlled {self.yaw=yaw;self.vel.x=-yaw.sin()*speed;self.vel.z=-yaw.cos()*speed;}
        else {self.vel.x=0.;self.vel.z=0.;}
        // Flutua na superfície da lava em vez de afundar nela.
        if na_lava{
            let topo=self.pos.block_pos().y as f32;
            self.vel.y=((topo-self.pos.y)*8.).clamp(-2.,2.);
        }else{
            self.vel.y=(self.vel.y-32.*dt).max(-55.);
        }
        let prior=self.pos;
        let def=self.def();
        let (pos,vel,_,_)=move_aabb(world,self.pos,self.vel,def.half_width.max(crate::physics::PLAYER_HALF_WIDTH),
            def.height+crate::physics::PLAYER_HEIGHT,dt,0.6);
        self.pos=pos;self.vel=vel;
        let moved=self.pos-prior;self.walk_phase+=moved.x.hypot(moved.z)*2.2;
    }
    /// Transient explicit selection for a disposable signed room.
    /// Generic construction and ARD1/ARD2 restore never select it.
    #[cfg(feature="qa-armadillo-threat-contract")]
    pub fn select_armadillo_source_threat_qa(&mut self)->bool{
        if self.kind!=MobKind::Armadillo||self.eco_id.is_some()||self.id==0||!self.health.is_finite()||self.health<=0.{return false;}
        self.armadillo_source_threat_selected=true;true
    }
    #[cfg(feature="qa-armadillo-threat-contract")]
    pub fn armadillo_source_threat_selected(&self)->bool{self.armadillo_source_threat_selected}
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
    /// Java 1.21.1 Wolf.interactMob repair: same owner (singleplayer
    /// tamed), sitting pose, damaged equipped body armor, exact scute.
    /// Direct shrink(1) applies even in Creative. Native durability uses
    /// remaining points, so Java's damage subtraction becomes +8.
    #[cfg(feature="qa-wolf-armor-repair")]
    pub(crate) fn wolf_repair_armor_held(&mut self,player:&mut crate::survival::SurvivalState,registry:&crate::item::ItemRegistry)->bool{
        if !self.wolf_tamed()||!self.wolf_sitting()||!self.health.is_finite()||self.health<=0.
            ||self.eco_id.is_some()||player.is_dead(){return false;}
        let Some(mut armor)=self.wolf_armor else{return false;};
        if !crate::wolf::valid_armor(armor)||!crate::item::persistable_stack(armor,registry){return false;}
        let Some(left)=armor.durability else{return false;};
        if left>=crate::wolf::ARMOR_DURABILITY{return false;}
        let slot=player.inventory.selected;
        let Some(scute)=player.inventory.slots.get(slot).copied().flatten()else{return false;};
        if scute.item!=crate::item::ITEM_ARMADILLO_SCUTE||!crate::item::persistable_stack(scute,registry){return false;}
        armor.durability=Some((left+crate::wolf::ARMOR_DURABILITY/8).min(crate::wolf::ARMOR_DURABILITY));
        // All validation precedes the single debit; no operation afterwards
        // can fail under exclusive ownership of the mob and inventory.
        if !player.inventory.consume_from(slot,1){return false;}
        self.wolf_armor=Some(armor);true
    }
    /// Java reads FOOD *after* consume. A last survival unit has no
    /// components, hence the fallback nutrition=1. Creative retains FOOD.
    #[cfg(feature="qa-wolf-health-care")]
    pub(crate) fn wolf_heal_held(&mut self,player:&mut crate::survival::SurvivalState,registry:&crate::item::ItemRegistry)->bool {
        if !self.wolf_tamed()||!self.health.is_finite()||self.health<=0.||self.health>=self.def().max_health
            ||self.eco_id.is_some()||player.is_dead(){return false;}
        let slot=player.inventory.selected;
        let Some(stack)=player.inventory.slots.get(slot).copied().flatten()else{return false;};
        if !crate::wolf::wolf_food(stack.item)||!crate::item::persistable_stack(stack,registry){return false;}
        if !player.mode.is_creative()&&!player.inventory.consume_from(slot,1){return false;}
        let nutrition=player.inventory.slots.get(slot).copied().flatten()
            .and_then(|s|registry.get(s.item).and_then(|d|d.food).map(|f|f.hunger)).unwrap_or(1);
        self.health=(self.health+2.*f32::from(nutrition)).min(self.def().max_health);true
    }
    /// The source-aware caller admits only ordinary player survival melee.
    /// Preserve the engine's existing hit response; HP damage is absorbed
    /// by the armor. This does not alter generic damage or other mobs.
    #[cfg(feature="qa-wolf-armor-absorb")]
    pub(crate) fn wolf_absorb_melee(&mut self,damage:f32,dir:Vec3,registry:&crate::item::ItemRegistry)->Option<crate::wolf::ArmorAbsorption>{
        if !self.wolf_tamed()||!self.health.is_finite()||self.health<=0.||self.eco_id.is_some(){return None;}
        let plan=crate::wolf::absorb_plain_melee(self.wolf_armor?,damage,registry)?;
        self.wolf_armor=plan.remaining;
        if self.wolf_sitting(){self.wolf_toggle_sit();}
        self.hurt_timer=0.35;
        let kb=Vec3::new(dir.x,0.,dir.z).normalized();
        self.vel.x+=kb.x*6.;self.vel.z+=kb.z*6.;self.vel.y=self.vel.y.max(3.5);
        Some(plan)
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
    pub(crate) fn slime_origin_known(&self)->bool{
        #[cfg(feature="qa-slime-origin-native")] {self.kind==MobKind::Slime&&self.native_census_persistence()==crate::slime_population::Persistence::No}
        #[cfg(not(feature="qa-slime-origin-native"))] {false}
    }
    pub(crate) fn dead_slime(kind:MobKind,pos:Vec3,id:u64,size:u8,rng:u64,ordinary:bool)->Option<Self>{
        let mut m=Self::new_slime(kind,pos,rng,size)?;m.id=id;m.rng=rng;m.health=0.;
        #[cfg(feature="qa-slime-origin-native")] if ordinary&&kind==MobKind::Slime{m.positive_ordinary_spawn();}
        #[cfg(not(feature="qa-slime-origin-native"))] let _=ordinary;
        Some(m)
    }
    fn slime_death_receipt(&self)->Option<(u8,u64,bool)>{self.slime_size().map(|n|(n,self.rng,self.slime_origin_known()))}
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
            #[cfg(feature="qa-slime-origin-native")] if self.slime_origin_known(){child.positive_ordinary_spawn();}
            children.push(child);
        }
        children
    }
    /// Armor applies only to physical attacks; no change to magic, fire or
    /// environmental damage sources. Other species retain their prior path.
    pub fn hurt_physical(&mut self,damage:f32,dir:Vec3)->bool{
        #[cfg(feature="qa-skeleton-trap-combat")] if let Some(died)=self.hurt_selected_trap(damage,dir,crate::horse::skeleton_equipment::DamageSource::MELEE){return died;}
        let a=crate::slime::armor(self.kind,self.slime.size);
        let effective=if a>0.{damage*(1.-(a/5.).max(a-damage/2.).min(20.)/25.)}else{damage};
        self.hurt(effective,dir)
    }

    #[cfg(feature="qa-skeleton-trap-combat")]
    pub(crate) fn hurt_arrow_physical(&mut self,damage:f32,dir:Vec3)->bool{
        if let Some(died)=self.hurt_selected_trap(damage,dir,crate::horse::skeleton_equipment::DamageSource::ARROW){return died;}
        self.hurt_physical(damage,dir)
    }
    pub(crate) fn slime_record(&self)->Option<crate::slime::Record>{
        (self.kind.is_slime()&&self.health>0.).then_some(crate::slime::Record{id:self.id,rng:self.rng,kind:self.kind,state:self.slime,effects:self.effects,
            #[cfg(feature="qa-slime-origin-native")] ordinary:self.slime_origin_known(),
            floats:[self.pos.x,self.pos.y,self.pos.z,self.vel.x,self.vel.y,self.vel.z,self.yaw,self.health,
                self.hurt_timer,self.burn_timer,self.age,self.walk_phase,self.think_timer,self.attack_cooldown,self.wander_dir.x,self.wander_dir.z]})
    }
    pub(crate) fn from_slime_record(r:crate::slime::Record)->Self{
        let a=r.floats;let mut m=Self::new_slime(r.kind,Vec3::new(a[0],a[1],a[2]),r.rng,r.state.size).unwrap();
        m.id=r.id;m.rng=r.rng;m.slime=r.state;m.effects=r.effects;m.vel=Vec3::new(a[3],a[4],a[5]);m.yaw=a[6];m.health=a[7];
        m.hurt_timer=a[8];m.burn_timer=a[9];m.age=a[10];m.walk_phase=a[11];m.think_timer=a[12];m.attack_cooldown=a[13];
        m.wander_dir=Vec3::new(a[14],0.,a[15]);
        #[cfg(feature="qa-slime-origin-native")] if r.ordinary&&r.kind==MobKind::Slime{m.positive_ordinary_spawn();}
        m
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
        (self.kind==MobKind::CaveSpider&&self.health>0.).then(||self.registro_corpo())
    }
    #[cfg(feature="qa-contact-hostile-archive")]
    pub(crate) fn eligible_contact_hostile_archive(&self)->bool{
        #[cfg(feature="qa-skeleton-trap-links")] if self.trap_rider{return false}
        if !matches!(self.kind,MobKind::Zombie|MobKind::Skeleton)||self.villager.is_some()||self.eco_id.is_some()
            ||self.is_juvenile()||self.farm_kept||self.mansion_post.is_some()||self.home_center.is_some(){return false;}
        #[cfg(feature="qa-masmorra")]
        if self.de_gerador{return false;}
        true
    }
    #[cfg(feature="qa-contact-hostile-archive")]
    pub(crate) fn mark_contact_hostile_archive(&mut self)->bool{
        if !self.eligible_contact_hostile_archive(){return false;}
        self.contact_hostile_archive=true;true
    }
    #[cfg(feature="qa-contact-hostile-archive")]
    pub(crate) fn contact_hostile_archive_marked(&self)->bool{self.contact_hostile_archive}
    pub(crate) fn registro_corpo(&self)->crate::cave_spider::Record{
        crate::cave_spider::Record{id:self.id,rng:self.rng,effects:self.effects,
            floats:[self.pos.x,self.pos.y,self.pos.z,self.vel.x,self.vel.y,self.vel.z,self.yaw,self.health,
                self.hurt_timer,self.burn_timer,self.age,self.walk_phase,self.think_timer,self.attack_cooldown,self.wander_dir.x,self.wander_dir.z]}
    }
    pub(crate) fn from_cave_spider_record(r:crate::cave_spider::Record)->Self{
        Self::de_registro_corpo(MobKind::CaveSpider,r)
    }
    pub(crate) fn de_registro_corpo(kind:MobKind,r:crate::cave_spider::Record)->Self{
        let a=r.floats;let mut m=Self::new(kind,Vec3::new(a[0],a[1],a[2]),r.rng);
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
    #[cfg(feature="qa-hut-cat-native")]
    pub(crate) fn hut_cat_record(&self)->Option<crate::hut_cat_native::Record>{
        (self.kind==MobKind::Cat&&self.health>0.).then_some(crate::hut_cat_native::Record{
            id:self.id,rng:self.rng,home:self.home_center,state:self.state,effects:self.effects,
            floats:[self.pos.x,self.pos.y,self.pos.z,self.vel.x,self.vel.y,self.vel.z,self.yaw,self.health,
                self.hurt_timer,self.burn_timer,self.age,self.walk_phase,self.think_timer,self.attack_cooldown,self.aggro_timer,
                self.wander_dir.x,self.wander_dir.y,self.wander_dir.z],
        })
    }
    #[cfg(feature="qa-hut-cat-native")]
    pub(crate) fn from_hut_cat_record(r:crate::hut_cat_native::Record)->Self{
        let a=r.floats;let mut m=Self::new(MobKind::Cat,Vec3::new(a[0],a[1],a[2]),r.rng);
        m.id=r.id;m.rng=r.rng;m.home_center=r.home;m.state=r.state;m.effects=r.effects;
        m.vel=Vec3::new(a[3],a[4],a[5]);m.yaw=a[6];m.health=a[7];m.hurt_timer=a[8];m.burn_timer=a[9];
        m.age=a[10];m.walk_phase=a[11];m.think_timer=a[12];m.attack_cooldown=a[13];m.aggro_timer=a[14];
        m.wander_dir=Vec3::new(a[15],a[16],a[17]);m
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

    #[cfg(feature="qa-skeleton-trap-credit")]
    pub(crate) fn note_selected_trap_player_hit(&mut self){
        if self.trap_rider&&self.trap_equipment.is_some()&&self.kind==MobKind::Skeleton{self.trap_player_credit=100;}
    }
    #[cfg(feature="qa-skeleton-trap-credit")]
    pub(crate) fn selected_trap_credit_tick(&mut self){
        if self.health>0.{self.trap_player_credit=self.trap_player_credit.saturating_sub(1);}
    }
    #[cfg(feature="qa-skeleton-trap-credit")]
    pub(crate) fn selected_recent_credit(&self)->bool{self.trap_rider&&self.trap_player_credit>0}
    #[cfg(feature="qa-skeleton-trap-credit")]
    fn selected_trap_death_receipt(&self)->Option<TrapDeathLoot>{
        if !self.trap_rider||self.kind!=MobKind::Skeleton||self.health>0.{return None}
        Some(TrapDeathLoot{gear:self.trap_equipment?,rng:self.rng,credit:self.trap_player_credit,burn:self.burn_timer})
    }
    #[cfg(feature="qa-skeleton-trap-item-app")]
    pub(crate) fn qa_select_credited_gear_kind(&mut self,items:&ItemRegistry,wanted:crate::horse::skeleton_equipment::Gear)->bool{
        if !self.trap_rider||self.trap_equipment.is_none()||self.kind!=MobKind::Skeleton{return false}
        for seed in 1..=16384{
            let mut probe=*self;probe.rng=seed;probe.health=0.;
            let(d,_)=probe.death_loot_with(None,items,true);
            if d.iter().any(|s|s.durability.is_some_and(|v|v>=3)&&s.components.skeleton_gear().is_some_and(|(g,_)|g==wanted)){
                self.rng=seed;return true
            }
        }false
    }
    #[cfg(feature="qa-skeleton-trap-item-app")]
    pub(crate) fn qa_select_credited_gear_loot_draw(&mut self,items:&ItemRegistry)->bool{
        if !self.trap_rider||self.trap_equipment.is_none()||self.kind!=MobKind::Skeleton{return false}
        // Only the disposable process proof uses this fixture selector. Normal
        // play still uses the body's existing RNG without rerolling.
        for seed in 1..=16384{
            let mut probe=*self;probe.rng=seed;probe.health=0.;
            let (d,_)=probe.death_loot_with(None,items,true);
            if d.iter().any(|s|!s.components.is_empty()){self.rng=seed;return true}
        }
        false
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
        #[cfg(feature="qa-armadillo-source-shell")]
        let damage=crate::armadillo::source_shell_raw(self,damage);
        if damage <= 0.0 || self.health <= 0.0 {
            return false;
        }
        // Selected native trap bodies use the actual source cooldown
        // difference, not unconditional immunity during the initial 60.
        #[cfg(feature="qa-skeleton-trap-damage")]
        let damage=if let Some(window)=&mut self.trap_damage{
            let Some(hit)=window.hit(damage,false)else{return false};
            if !hit.full{self.health-=hit.amount;return self.health<=0.}
            hit.amount
        }else{damage};
        if self.kind == MobKind::Creaking && self.creaking_heart.is_some() {
            // O dano é desviado para o coração: bater no creaking
            // não adianta, tem que quebrar o coração no tronco. A
            // resina brota no tronco ao redor do coração.
            self.hurt_timer = 0.35;
            self.creaking_resin_pending = true;
            return false;
        }
        if self.kind == MobKind::Camel {
            self.camel_sitting = false;
        }
        self.health -= damage;
        self.hurt_timer = 0.35;
        if self.def().neutral {
            // Apanhou: fica bravo por um tempo (clássico).
            self.aggro_timer = 20.0;
        }
        if self.kind==MobKind::Dolphin&&self.health>0.{
            // Bravo com quem bateu (jogador, salvo apply_mob_hits
            // corrigir p/ o mob agressor); a guia é abandonada e
            // o grupo inteiro revida (espalhado no passo da IA).
            self.dolphin_anger_mob=None;
            self.dolphin_guide=None;
            self.dolphin_return=false;
        }
        if self.kind==MobKind::PolarBear&&self.health>0.{
            // Bravo com quem bateu (jogador, salvo apply_mob_hits
            // corrigir p/ o mob agressor); o adulto também lê
            // esta raiva no filhote p/ defendê-lo.
            self.bear_anger_mob=None;
        }
        if self.kind==MobKind::Panda&&self.health>0.{
            // Agressivo revida quem bateu; os demais fogem dele
            // (aggro_timer marca o agressor, a IA decide).
            self.panda_anger_mob=None;
            self.panda_sit_left=0.;
            self.panda_held=None;
            self.aggro_timer=if self.panda_personalidade()
                ==crate::panda::Personalidade::Agressivo{20.}else{6.};
        }
        if self.kind == MobKind::Villager {
            // Apanhou: entra em pânico e foge por um tempo.
            self.aggro_timer = 6.0;
            self.state = MobState::Flee;
        }
        if self.kind==MobKind::Axolotl&&self.health>0.{
            // Finge de morto ao apanhar (mais provável com pouca
            // vida): para, regenera e os predadores o ignoram.
            let roll=self.next_rand();
            let half=crate::mobs_restantes::AXOLOTL_HEALTH*0.5;
            if (self.health<=half&&roll%2==0)||roll%4==0{
                self.axolotl_play_dead=crate::mobs_restantes::AXOLOTL_PLAY_DEAD_SECS;
                self.state=MobState::Idle;
            }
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


    /// Duracao ativa do raio: guardiao 80 ticks (4s), anciao 60 (3s).
    fn beam_active_duration(&self)->f32{
        if self.kind==MobKind::ElderGuardian{3.0}else{BEAM_CHARGE_SECS}
    }
    /// Progresso visual do raio (0 desarmado, 1 disparando).
    pub fn beam_progress(&self)->f32{
        if self.kind.is_guardian(){(self.beam_charge/self.beam_active_duration()).clamp(0.,1.)}else{0.}
    }

    /// Guardião/ancião: nada em 3D, mantém distância de tiro, carrega
    /// o raio com linha de vista e dispara dano mágico; ancião ainda
    /// irradia fadiga de mineração. Fora d'água sufoca como a lula.
    fn tick_guardian(&mut self,world:&World,dt:f32,player_pos:Vec3,player_targetable:bool,out:&mut MobOutcome){
        let def=self.def();
        let center=self.pos+Vec3::new(0.,def.height*0.5,0.);
        let wet=crate::block::is_water(world.get_block(center.block_pos()));
        let to_player=player_pos+Vec3::new(0.,0.9,0.)-center;
        let dist=to_player.length();
        // Aura do ancião: fadiga III por 5 min dentro de 50 blocos.
        if self.kind==MobKind::ElderGuardian&&player_targetable&&dist<=50.{
            out.player_mining_fatigue_secs=out.player_mining_fatigue_secs.max(300.);
        }
        if wet{
            self.squid_air=15.;
            // Raio: carrega com vista limpa até 15 blocos; perder a
            // vista ou o alcance descarrega (dá para se esconder).
            let sees=player_targetable&&dist<=15.&&dist>0.1
                &&voxel_los(world,center,player_pos+Vec3::new(0.,0.9,0.));
            if sees{
                self.state=MobState::Chase;
                self.beam_charge+=dt;
                out.guardian_beams.push((center,player_pos+Vec3::new(0.,0.9,0.),self.beam_progress()));
                if self.beam_charge>=self.beam_active_duration(){
                    self.beam_charge=0.;
                    out.add_player_strike(PlayerStrike {
                        #[cfg(feature="qa-player-contact-app")] identified_zombie:None,
                        source:center,damage:def.damage,
                        knockback:Vec3::ZERO,wither_secs:0.,
                        husk_unarmed:false,cave_spider_bite:false,
                    });
                }
            }else{
                // Perder vista/alcance cancela a carga na hora (o goal
                // Java perde o alvo e o raio ativo); nada de reusar
                // carga parcial ao readquirir. Auditoria dot db07dad6.
                self.beam_charge=0.;
            }
            // Nado: aproxima até a faixa de tiro, recua se colado;
            // sem alvo, patrulha ao redor do centro do monumento.
            self.think_timer-=dt;
            let wish=if player_targetable&&dist<=def.aggro_range{
                if dist>10.{to_player.normalized()}
                else if dist<5.{to_player.normalized()*-1.}
                else{Vec3::new(-to_player.z,0.,to_player.x).normalized()}
            }else{
                if self.think_timer<=0.{
                    self.think_timer=1.5+self.rand_f32()*2.;
                    let a=self.rand_f32()*std::f32::consts::TAU;
                    self.wander_dir=Vec3::new(a.cos(),(self.rand_f32()-0.5)*0.6,a.sin()).normalized();
                    self.state=MobState::Wander;
                }
                let mut dir=self.wander_dir;
                if let Some(home)=self.home_center{
                    let home_pos=Vec3::new(home.x as f32+0.5,home.y as f32+6.,home.z as f32+0.5);
                    if (home_pos-center).length()>24.{dir=(home_pos-center).normalized();}
                }
                dir
            };
            let flow=crate::fluid::water_contact_body(world,self.pos,def.half_width,def.height);
            self.vel=wish*def.speed+flow;
            if wish.length()>1e-4{self.yaw=(-wish.x).atan2(-wish.z);}
            self.walk_phase=(self.walk_phase+dt*4.)%std::f32::consts::TAU;
        }else{
            self.beam_charge=0.;
            self.squid_air-=dt;
            if self.squid_air<=-1.{self.squid_air=0.;self.health-=2.;self.hurt_timer=0.35;}
            self.vel.x*=0.75;self.vel.z*=0.75;
            self.vel.y=(self.vel.y-32.*dt).max(-12.);
        }
        let next=self.pos+self.vel*dt;
        if !world.is_resident(next.block_pos()){self.vel=Vec3::ZERO;return;}
        let (p,v,_,hit)=move_aabb(world,self.pos,self.vel,def.half_width,def.height,dt,0.);
        self.pos=p;self.vel=v;
        if hit{self.think_timer=0.;}
    }

    /// Afogado na água: nada em 3D rumo ao jogador (percebe de
    /// longe submerso, como no clássico) e golpeia corpo a corpo;
    /// sem alvo, patrulha ao redor do centro da ruína. Fora d'água
    /// quem anda é o tick genérico (zumbi terrestre).
    fn tick_drowned(&mut self,world:&World,dt:f32,player_pos:Vec3,player_targetable:bool,out:&mut MobOutcome){
        let def=self.def();
        let center=self.pos+Vec3::new(0.,def.height*0.5,0.);
        let to_player=player_pos+Vec3::new(0.,0.9,0.)-center;
        let dist=to_player.length();
        self.attack_cooldown=(self.attack_cooldown-dt).max(0.);
        let wish=if player_targetable&&dist<=def.aggro_range&&dist>0.1{
            self.state=MobState::Chase;
            // Equipado arremessa de longe (qa-tridente), com
            // backoff curto p/ nao raycastar atras de parede.
            #[cfg(feature="qa-tridente")]
            if self.has_trident()&&dist>3.5&&dist<=crate::tridente::ALCANCE_AFOGADO
                &&self.shoot_cooldown<=0.{
                self.shoot_cooldown=0.25;
                let from=center+Vec3::new(0.,0.6,0.);
                let target=player_pos+Vec3::new(0.,0.9,0.);
                let sight=target-from;
                if crate::raycast::raycast_solid(world,from,sight,sight.length()).is_none(){
                    self.shoot_cooldown=crate::tridente::RECARGA_AFOGADO;
                    out.projectiles.push(crate::endgame::Projectile::tridente_afogado(from,target)
                        .with_origin(crate::endgame::ProjectileOrigin::Mob{kind:self.kind,id:self.id}));
                }
            }
            if dist<=def.attack_range+0.6&&self.attack_cooldown<=0.{
                self.attack_cooldown=def.attack_cooldown_secs;
                let dir=to_player.normalized();
                out.add_player_strike(PlayerStrike {
                    #[cfg(feature="qa-player-contact-app")] identified_zombie:None,
                    source:self.pos,damage:def.damage,
                    knockback:Vec3::new(dir.x,0.,dir.z).normalized()*5.+Vec3::new(0.,2.,0.),
                    wither_secs:0.,husk_unarmed:false,cave_spider_bite:false,
                });
            }
            // Equipado mantem distancia de arremesso; desarmado
            // (ou sem a feature) nada ate o golpe, como antes.
            if self.has_trident()&&dist<7.{
                let d=to_player.normalized();
                Vec3::new(-d.x,d.y*0.3,-d.z).normalized()
            }else{to_player.normalized()}
        }else{
            self.state=MobState::Wander;
            self.think_timer-=dt;
            if self.think_timer<=0.{
                self.think_timer=1.5+self.rand_f32()*2.;
                let a=self.rand_f32()*std::f32::consts::TAU;
                self.wander_dir=Vec3::new(a.cos(),(self.rand_f32()-0.5)*0.6,a.sin()).normalized();
            }
            let mut dir=self.wander_dir;
            if let Some(home)=self.home_center{
                let home_pos=Vec3::new(home.x as f32+0.5,home.y as f32+2.,home.z as f32+0.5);
                if (home_pos-self.pos).length()>16.{dir=(home_pos-self.pos).normalized();}
            }
            dir
        };
        let flow=crate::fluid::water_contact_body(world,self.pos,def.half_width,def.height);
        self.vel=wish*def.speed+flow;
        if wish.length()>1e-4{self.yaw=(-wish.x).atan2(-wish.z);}
        self.walk_phase=(self.walk_phase+dt*8.)%std::f32::consts::TAU;
        if !world.is_resident(self.pos.block_pos()){self.vel=Vec3::ZERO;return;}
        let (p,v,_,hit)=move_aabb(world,self.pos,self.vel,def.half_width,def.height,dt,0.);
        self.pos=p;self.vel=v;
        if hit{self.think_timer=0.;}
    }

    /// Começa a cura do zumbi aldeão (clássico): exige fraqueza
    /// ativa (poção arremessável) e maçã dourada na mão. Devolve
    /// true se a cura começou (o chamador consome a maçã).
    pub fn try_start_cure(&mut self,held:crate::item::ItemId)->bool{
        // Tagged ALZ1 residents retain their existing QA cure path. Do not
        // silently start the separate, non-persisted igloo timer for them.
        #[cfg(feature="qa-aldeia")]
        if crate::aldeia_zumbi::infectado(self){return false;}
        if self.kind!=MobKind::ZombieVillager||self.cure_timer>0.||self.health<=0.{
            return false;
        }
        if held!=crate::item::ITEM_GOLDEN_APPLE{
            return false;
        }
        if !self.effects.has(crate::alchemy::EffectKind::Weakness){
            return false;
        }
        // 2 a 4 minutos (clássico: 3-5, encurtado p/ o ritmo daqui).
        self.cure_timer=120.+(self.id%121)as f32;
        true
    }

    /// Avança a cura; ao terminar, vira aldeão sem profissão
    /// ancorado onde está (persistente como os da vila).
    fn tick_cure(&mut self,dt:f32){
        #[cfg(feature="qa-aldeia")]
        if crate::aldeia_zumbi::infectado(self){return;}
        if self.kind!=MobKind::ZombieVillager||self.cure_timer<=0.{
            return;
        }
        self.cure_timer-=dt;
        if self.cure_timer>0.{
            return;
        }
        self.cure_timer=0.;
        self.kind=MobKind::Villager;
        self.health=mob_def(MobKind::Villager).max_health;
        self.state=MobState::Idle;
        self.aggro_timer=0.;
        let home=self.home_center.unwrap_or_else(||self.pos.block_pos());
        let at=self.pos.block_pos();
        self.villager=Some(crate::village::VillagerData::new(None,at,home,at,home));
        self.home_center=Some(home);
    }

    /// Vex: voa direto ao jogador atravessando paredes (clássico),
    /// com balanço senoidal; morde no alcance e some sozinho quando
    /// o tempo de invocação acaba (30–90 s pela seed).
    fn tick_vex(&mut self,world:&World,dt:f32,player_pos:Vec3,player_targetable:bool,out:&mut MobOutcome){
        let def=self.def();
        let lifetime=30.+(self.id%61)as f32;
        if self.age>lifetime{self.health=0.;return;}
        let target=player_pos+Vec3::new(0.,0.9,0.);
        let to=target-(self.pos+Vec3::new(0.,0.4,0.));
        let dist=to.length();
        if player_targetable&&dist<=def.aggro_range{
            self.state=MobState::Chase;
            let bob=(self.age*6.).sin()*1.6;
            let wish=to.normalized();
            self.vel=wish*def.speed+Vec3::new(0.,bob,0.);
            self.yaw=(-wish.x).atan2(-wish.z);
            if dist<=def.attack_range&&self.attack_cooldown<=0.{
                self.attack_cooldown=def.attack_cooldown_secs;
                out.add_player_strike(PlayerStrike {
                    #[cfg(feature="qa-player-contact-app")] identified_zombie:None,
                    source:self.pos,damage:def.damage,
                    knockback:Vec3::new(wish.x,0.,wish.z).normalized()*5.+Vec3::new(0.,2.,0.),
                    wither_secs:0.,husk_unarmed:false,cave_spider_bite:false,
                });
            }
        }else{
            self.state=MobState::Wander;
            self.think_timer-=dt;
            if self.think_timer<=0.{
                self.think_timer=1.5+self.rand_f32()*2.;
                let a=self.rand_f32()*std::f32::consts::TAU;
                self.wander_dir=Vec3::new(a.cos(),(self.rand_f32()-0.5)*0.8,a.sin()).normalized();
            }
            let mut dir=self.wander_dir;
            if let Some(home)=self.home_center{
                let home_pos=Vec3::new(home.x as f32+0.5,home.y as f32+6.,home.z as f32+0.5);
                if (home_pos-self.pos).length()>20.{dir=(home_pos-self.pos).normalized();}
            }
            self.vel=dir*def.speed*0.5;
            if dir.length()>1e-4{self.yaw=(-dir.x).atan2(-dir.z);}
        }
        self.walk_phase=(self.walk_phase+dt*10.)%std::f32::consts::TAU;
        let next=self.pos+self.vel*dt;
        if world.is_resident(next.block_pos()){self.pos=next;}
    }

    /// Presas do evocador: avançam o atraso; ao morder, dano mágico
    /// em quem estiver sobre a presa. Publica as ativas p/ a casca.
    /// Allay: voa com colisão (não atravessa parede como o vex).
    /// Com item dado, busca itens iguais no chão, coleta até
    /// encher a pilha e entrega perto do jogador; sem item,
    /// paira passeando perto de onde está (ou do jogador, se já
    /// recebeu item alguma vez — farm_kept). Dança perto de
    /// toca-discos tocando (`jukebox` é a posição dele).
    fn tick_allay(&mut self,world:&World,dt:f32,player_pos:Vec3,
        jukebox:Option<Vec3>,ground:&mut Vec<crate::drops::DroppedItem>){
        use crate::mobs_restantes as mr;
        self.allay_dup_cooldown=(self.allay_dup_cooldown-dt).max(0.);
        self.allay_dancing=jukebox.is_some_and(|pos|
            (pos-self.pos).length()<=mr::ALLAY_DANCE_RANGE);
        let center=self.pos+Vec3::new(0.,0.3,0.);
        // Alvo de coleta: item igual mais perto, com espaço na pilha.
        let mut target:Option<Vec3>=None;
        let mut speed=mr::ALLAY_FLY_SPEED;
        if let Some(given)=self.allay_given.filter(|s|crate::farm_save::compact_carrier_capacity(*s).is_some()){
            let carry_count=self.allay_carry.map_or(0,|c|c.count);
            if carry_count<self.allay_carry_cap&&self.allay_carry.is_none_or(|c|c.item==given.item&&crate::farm_save::compact_carrier_capacity(c).is_some()){
                let mut best:Option<(usize,f32)>=None;
                for (i,drop) in ground.iter().enumerate(){
                    if drop.stack.item!=given.item||drop.pickup_delay>0.
                        ||crate::farm_save::compact_carrier_capacity(drop.stack).is_none(){continue;}
                    let dist=(drop.pos-center).length();
                    if dist<=mr::ALLAY_SEARCH_RANGE
                        &&best.is_none_or(|(_,d)|dist<d){
                        best=Some((i,dist));
                    }
                }
                if let Some((i,dist))=best{
                    if dist<1.3{
                        // Coleta o que cabe; o resto fica no chão.
                        let room=self.allay_carry_cap-carry_count;
                        let take=room.min(ground[i].stack.count);
                        if take>0{
                            match &mut self.allay_carry{
                                Some(carry)=>carry.count+=take,
                                None=>{
                                    let mut stack=ground[i].stack;
                                    stack.count=take;
                                    self.allay_carry=Some(stack);
                                }
                            }
                            ground[i].stack.count-=take;
                            if ground[i].stack.count==0{ground.swap_remove(i);}
                        }
                    }else{
                        target=Some(ground[i].pos);
                        speed=mr::ALLAY_COLLECT_SPEED;
                    }
                }
            }
        }
        if target.is_none()&&(self.allay_given.is_some()||self.allay_carry.is_some()){
                // Mesmo sem item dado, a pilha antiga tem de voltar
                // intacta; nunca misturar com o novo item-alvo.
                let deliver_at=player_pos+Vec3::new(0.,1.2,0.);
                if self.allay_carry.is_some(){
                    if (deliver_at-center).length()<2.2{
                        if let Some(carry)=self.allay_carry.take(){
                            let mut drop=crate::drops::DroppedItem::new(
                                carry,center,
                                (deliver_at-center).normalized()*2.5
                                    +Vec3::new(0.,1.2,0.));
                            drop.pickup_delay=0.;
                            ground.push(drop);
                        }
                    }else{
                        target=Some(deliver_at);
                        speed=mr::ALLAY_COLLECT_SPEED;
                    }
                }else if (deliver_at-center).length()>3.5{
                    target=Some(deliver_at);
                }
        }
        if target.is_none()&&self.allay_dancing{
            // Dançando: gira/balança no lugar perto do toca-discos.
            if let Some(pos)=jukebox{
                let a=self.age*2.4;
                target=Some(pos+Vec3::new(a.cos()*2.2,1.6+(self.age*5.).sin()*0.35,a.sin()*2.2));
                speed=mr::ALLAY_FLY_SPEED*0.8;
            }
        }
        if target.is_none(){
            // Passeio pairando ao redor da âncora.
            self.think_timer-=dt;
            if self.think_timer<=0.{
                self.think_timer=2.+self.rand_f32()*3.;
                let a=self.rand_f32()*std::f32::consts::TAU;
                self.wander_dir=Vec3::new(a.cos(),(self.rand_f32()-0.5)*0.7,a.sin()).normalized();
                self.state=MobState::Wander;
            }
            let anchor=if self.farm_kept{player_pos}else{self.pos};
            if (anchor-center).length()>24.{
                target=Some(anchor+Vec3::new(0.,2.,0.));
            }else{
                target=Some(center+self.wander_dir*4.);
                speed=mr::ALLAY_FLY_SPEED*0.55;
            }
        }
        let to=target.unwrap()-center;
        let dist=to.length();
        let wish=if dist>0.25{to.normalized()*speed.min(dist*2.2+0.6)}else{Vec3::ZERO};
        // Suaviza a velocidade (voo com inércia leve).
        self.vel=self.vel+(wish-self.vel)*(dt*4.).min(1.);
        if wish.length()>0.2{self.yaw=(-wish.x).atan2(-wish.z);}
        self.walk_phase=(self.walk_phase+dt*9.)%std::f32::consts::TAU;
        if !world.is_resident(self.pos.block_pos()){self.vel=Vec3::ZERO;return;}
        let def=self.def();
        let (pos,vel,_,hit)=move_aabb(world,self.pos,self.vel,def.half_width,def.height,dt,1.02);
        self.pos=pos;self.vel=vel;
        if hit{self.think_timer=0.;self.vel.y=self.vel.y.max(1.6);}
    }

    /// Axolote: nada em 3D, caça aquáticos do retrato do passo
    /// (`prey`: id, posição, tipo, vida), finge de morto parado
    /// regenerando e sufoca fora d'água depois do ar acabar.
    #[allow(clippy::too_many_arguments)]
    fn tick_axolotl(&mut self,world:&World,dt:f32,player_pos:Vec3,
        prey:&[(u64,Vec3,MobKind,f32)],out:&mut MobOutcome){
        use crate::mobs_restantes as mr;
        let def=self.def();
        let center=self.pos+Vec3::new(0.,def.height*0.5,0.);
        let wet=crate::block::is_water(world.get_block(center.block_pos()));
        self.attack_cooldown=(self.attack_cooldown-dt).max(0.);
        if wet{self.axolotl_air=mr::AXOLOTL_AIR_SECS;}
        if self.axolotl_play_dead>0.{
            self.axolotl_play_dead=(self.axolotl_play_dead-dt).max(0.);
            self.state=MobState::Idle;
            // Regenera fingindo de morto (1 a cada 2 s).
            self.health=(self.health+dt*0.5).min(def.max_health);
            self.vel=self.vel*0.8;
            if wet{self.vel.y=(self.vel.y-dt*1.5).max(-0.8);}
            else{self.vel.y=(self.vel.y-32.*dt).max(-12.);}
            if world.is_resident(self.pos.block_pos()){
                let (pos,vel,_,_)=move_aabb(world,self.pos,self.vel,def.half_width,def.height,dt,0.);
                self.pos=pos;self.vel=vel;
            }
            return;
        }
        if !wet{
            self.axolotl_air-=dt;
            if self.axolotl_air<=-1.{
                self.axolotl_air=0.;self.health-=2.;self.hurt_timer=0.35;
            }
            // Se debate no seco, sem andar de verdade.
            self.think_timer-=dt;
            if self.think_timer<=0.{
                self.think_timer=0.7+self.rand_f32();
                let a=self.rand_f32()*std::f32::consts::TAU;
                self.wander_dir=Vec3::new(a.cos(),0.,a.sin());
                self.vel.y=3.2;
            }
            self.vel.x=self.wander_dir.x*0.8;
            self.vel.z=self.wander_dir.z*0.8;
            self.vel.y=(self.vel.y-32.*dt).max(-12.);
            if world.is_resident(self.pos.block_pos()){
                let (pos,vel,_,hit)=move_aabb(world,self.pos,self.vel,def.half_width,def.height,dt,0.6);
                self.pos=pos;self.vel=vel;
                if hit{self.think_timer=0.;}
            }
            return;
        }
        // Caça: presa aquática viva mais perto.
        let target=prey.iter()
            .filter(|(id,_,kind,hp)|*id!=self.id&&*hp>0.&&mr::axolotl_prey(*kind))
            .map(|(id,pos,_,hp)|(*id,*pos,(*pos-center).length(),*hp))
            .filter(|(_,_,dist,_)|*dist<=def.aggro_range)
            .min_by(|a,b|a.2.total_cmp(&b.2));
        let wish=if let Some((id,pos,dist,hp))=target{
            self.state=MobState::Chase;
            if dist<=def.attack_range+0.5&&self.attack_cooldown<=0.{
                self.attack_cooldown=def.attack_cooldown_secs;
                let dir=(pos-center).normalized();
                out.mob_hits.push((id,def.damage,dir,Some(self.id)));
                // Matou ajudando: regeneração p/ o jogador perto.
                if hp<=def.damage&&(player_pos-center).length()<=32.{
                    out.player_regen_secs=out.player_regen_secs.max(mr::AXOLOTL_HELP_REGEN_SECS);
                }
            }
            (pos+Vec3::new(0.,0.3,0.)-center).normalized()
        }else{
            self.state=MobState::Wander;
            self.think_timer-=dt;
            if self.think_timer<=0.{
                self.think_timer=1.5+self.rand_f32()*2.5;
                let a=self.rand_f32()*std::f32::consts::TAU;
                self.wander_dir=Vec3::new(a.cos(),(self.rand_f32()-0.5)*0.8,a.sin()).normalized();
            }
            self.wander_dir
        };
        let flow=crate::fluid::water_contact_body(world,self.pos,def.half_width,def.height);
        let speed=def.speed*if self.state==MobState::Chase{1.35}else{0.8};
        self.vel=wish*speed+flow;
        if wish.length()>1e-4{self.yaw=(-wish.x).atan2(-wish.z);}
        self.walk_phase=(self.walk_phase+dt*7.)%std::f32::consts::TAU;
        if !world.is_resident(self.pos.block_pos()){self.vel=Vec3::ZERO;return;}
        let (pos,vel,_,hit)=move_aabb(world,self.pos,self.vel,def.half_width,def.height,dt,0.);
        self.pos=pos;self.vel=vel;
        if hit{self.think_timer=0.;}
    }

    /// Tartaruga: nada em 3D, anda devagar em terra, grávida volta
    /// à praia natal e cava na areia p/ botar; filhote seco procura
    /// água; adulta em terra volta p/ a água. Cortejo/comida na mão
    /// (decididos pelo passo) têm prioridade sobre o passeio.
    fn tick_turtle(&mut self,world:&World,dt:f32,player_pos:Vec3,
        courtship:Option<Vec3>,follow_food:bool,out:&mut MobOutcome){
        let def=self.def();
        let center=self.pos+Vec3::new(0.,def.height*0.5,0.);
        let wet=crate::block::is_water(world.get_block(center.block_pos()))
            ||crate::block::is_water(world.get_block(self.pos.block_pos()));
        if self.turtle_home.is_none()&&!self.is_juvenile(){
            self.turtle_home=Some(self.pos.block_pos());
        }
        // Postura: grávida, em terra, perto de casa e com areia
        // livre — cava ~2 s e bota 1..=4 ovos.
        if self.turtle_pregnant&&!wet{
            if let Some(home)=self.turtle_home{
                let (dir,dist)=toward(self.pos,block_center(home));
                if dist<=2.5{
                    if let Some(spot)=crate::tartaruga::lay_spot(world,home){
                        self.state=MobState::Idle;
                        self.vel.x=0.;self.vel.z=0.;
                        self.vel.y=(self.vel.y-32.*dt).max(-12.);
                        self.turtle_lay_left+=dt;
                        self.walk_phase=(self.walk_phase+dt*9.)%std::f32::consts::TAU;
                        if self.turtle_lay_left>=2.0{
                            let count=crate::tartaruga::lay_count(self.next_rand());
                            out.turtle_eggs.push((spot,count));
                            self.turtle_pregnant=false;
                            self.turtle_lay_left=0.;
                        }
                        self.move_turtle(world,dt,wet);
                        return;
                    }
                }
                let _=dir;
            }
        }else{
            self.turtle_lay_left=0.;
        }
        // Alvo do passo, em ordem de prioridade clássica.
        let mut target:Option<Vec3>=None;
        if let Some(at)=courtship{
            target=Some(at);self.state=MobState::Courtship;
        }else if follow_food{
            target=Some(player_pos);self.state=MobState::FollowFood;
        }else if self.turtle_pregnant{
            target=self.turtle_home.map(block_center);self.state=MobState::Home;
        }else if !wet{
            // Seca: filhote e adulta procuram água por perto.
            target=self.nearest_water(world);
            self.state=if target.is_some(){MobState::Wander}else{MobState::Idle};
        }else if let Some(home)=self.turtle_home{
            // Nadando longe demais da praia natal: volta p/ perto.
            let (_,dist)=toward(self.pos,block_center(home));
            if dist>48.{
                target=Some(block_center(home));self.state=MobState::Home;
            }
        }
        let wish=if let Some(at)=target{
            let (dir,dist)=toward(self.pos,at);
            let stop=if self.state==MobState::FollowFood{1.4}else{0.6};
            if dist<=stop&&self.state!=MobState::Home{
                self.state=MobState::Idle;Vec3::ZERO
            }else if wet{
                // Mira um pouco abaixo da superfície ao nadar p/ alvo.
                let dy=(at.y+0.2-center.y).clamp(-1.,1.);
                Vec3::new(dir.x,dy*0.6,dir.z).normalized()
            }else{dir}
        }else{
            // Passeio: nova direção a cada decisão; em terra, pausas.
            self.think_timer-=dt;
            if self.think_timer<=0.{
                self.think_timer=1.5+self.rand_f32()*2.5;
                if !wet&&self.rand_f32()<0.45{
                    self.wander_dir=Vec3::ZERO;self.state=MobState::Idle;
                }else{
                    let a=self.rand_f32()*std::f32::consts::TAU;
                    let dy=if wet{(self.rand_f32()-0.5)*0.7}else{0.};
                    self.wander_dir=Vec3::new(a.cos(),dy,a.sin()).normalized();
                    self.state=MobState::Wander;
                }
            }
            self.wander_dir
        };
        let speed=if wet{crate::tartaruga::SWIM_SPEED}
            else{crate::tartaruga::LAND_SPEED}
            *if self.is_juvenile(){0.8}else{1.};
        if wet{
            let flow=crate::fluid::water_contact_body(world,self.pos,def.half_width,def.height);
            self.vel=wish*speed+flow;
            // Flutua perto da superfície sem alvo vertical.
            if wish.y.abs()<0.05{
                self.vel.y=(self.vel.y+dt*1.2).min(0.5);
            }
        }else{
            self.vel.x=wish.x*speed;
            self.vel.z=wish.z*speed;
            self.vel.y=(self.vel.y-32.*dt).max(-12.);
        }
        if wish.length()>1e-4{
            self.yaw=(-wish.x).atan2(-wish.z);
            self.walk_phase=(self.walk_phase+dt*if wet{7.}else{5.})
                %std::f32::consts::TAU;
        }
        // Corda puxa/rompe igual à lula.
        if let Some(anchor)=self.leash{
            let anchor_pos=match anchor{
                crate::vela_corda::LeashAnchor::Player=>player_pos+Vec3::new(0.,0.9,0.),
                crate::vela_corda::LeashAnchor::Fence(at)=>
                    Vec3::new(at.x as f32+0.5,at.y as f32+0.75,at.z as f32+0.5),
            };
            match crate::vela_corda::leash_pull(self.pos,anchor_pos){
                crate::vela_corda::LeashPull::Break=>{
                    self.leash=None;out.leash_breaks.push(self.pos);
                }
                crate::vela_corda::LeashPull::Pull{dir,speed_scale}=>{
                    self.vel=self.vel+dir*(1.6*speed_scale);
                }
                _=>{}
            }
        }
        self.move_turtle(world,dt,wet);
    }

    fn move_turtle(&mut self,world:&World,dt:f32,wet:bool){
        let def=self.def();
        if !world.is_resident(self.pos.block_pos()){self.vel=Vec3::ZERO;return;}
        let step=if wet{0.}else{0.6};
        let (pos,vel,_,hit)=move_aabb(world,self.pos,self.vel,def.half_width,def.height,dt,step);
        self.pos=pos;self.vel=vel;
        if hit{self.think_timer=0.;}
    }

    /// Água mais perto num anel curto (só quando seca; custo
    /// limitado e sem alocação).
    fn nearest_water(&self,world:&World)->Option<Vec3>{
        let base=self.pos.block_pos();
        let mut best:Option<(i32,Vec3)>=None;
        for r in 1..=12i32{
            for dz in -r..=r{
                for dx in -r..=r{
                    if dx.abs().max(dz.abs())!=r{continue;}
                    for dy in [0,-1,1,-2]{
                        let cell=IVec3::new(base.x+dx,base.y+dy,base.z+dz);
                        if crate::block::is_water(world.get_block(cell)){
                            let at=block_center(cell);
                            if best.is_none_or(|(d,_)|r<d){best=Some((r,at));}
                        }
                    }
                }
            }
            if best.is_some(){break;}
        }
        best.map(|(_,at)|at)
    }


    /// Golfinho: nada rápido em grupo, pula fora d'água p/
    /// respirar, segue barco/nadador correndo concedendo a graça,
    /// guia ao tesouro quando alimentado e volta p/ perto do
    /// jogador, revida em grupo quem feriu um deles e sufoca
    /// fora d'água depois de 2 min (chuva poupa). `pod` é o
    /// retrato dos golfinhos do passo; `anger_pos` é a posição
    /// do mob agressor, quando o alvo não é o jogador.
    #[allow(clippy::too_many_arguments)]
    fn tick_dolphin(&mut self,world:&World,dt:f32,player_pos:Vec3,
        player_targetable:bool,player_water:crate::golfinho::PlayerWater,
        precipitating:bool,pod:&[(u64,Vec3)],anger_pos:Option<Vec3>,
        out:&mut MobOutcome){
        use crate::golfinho as g;
        let def=self.def();
        let center=self.pos+Vec3::new(0.,def.height*0.5,0.);
        let wet=crate::block::is_water(world.get_block(center.block_pos()))
            ||crate::block::is_water(world.get_block(self.pos.block_pos()));
        let head_out=!crate::block::is_water(
            world.get_block((self.pos+Vec3::new(0.,def.height,0.)).block_pos()));
        self.dolphin_leap_cooldown=(self.dolphin_leap_cooldown-dt).max(0.);
        // Umidade: molhado ou sob chuva renova os 2 min; seco,
        // conta e sufoca 1/s depois que acaba (clássico).
        if wet||precipitating{
            self.dolphin_moist=g::MOIST_SECS;
        }else{
            self.dolphin_moist-=dt;
            if self.dolphin_moist<=-1.{
                self.dolphin_moist=0.;self.health-=1.;self.hurt_timer=0.35;
            }
        }
        // Ar: cabeça fora d'água respira; submerso demais afoga.
        if head_out{
            self.dolphin_air=g::AIR_SECS;
        }else{
            self.dolphin_air-=dt;
            if self.dolphin_air<=-1.{
                self.dolphin_air=0.;self.health-=1.;self.hurt_timer=0.35;
            }
        }
        // Graça do Golfinho p/ quem nada correndo por perto.
        if player_targetable{
            let grant=g::grace_grant(player_water,(player_pos-center).length());
            if grant>0.{
                out.player_dolphin_grace_secs=out.player_dolphin_grace_secs.max(grant);
            }
        }
        if !wet{
            // No ar do pulo: balística, mantendo o embalo. Encalhado
            // no seco: se debate em direção à água mais perto.
            let below=world.is_solid(IVec3::new(
                self.pos.x.floor() as i32,(self.pos.y-0.1).floor() as i32,
                self.pos.z.floor() as i32));
            if below&&self.vel.y<=0.{
                self.think_timer-=dt;
                if self.think_timer<=0.{
                    self.think_timer=0.7+self.rand_f32();
                    if let Some(at)=self.nearest_water(world){
                        let (dir,_)=toward(self.pos,at);
                        self.wander_dir=dir;
                    }else{
                        let a=self.rand_f32()*std::f32::consts::TAU;
                        self.wander_dir=Vec3::new(a.cos(),0.,a.sin());
                    }
                    self.vel.y=3.4;
                }
                self.vel.x=self.wander_dir.x*1.6;
                self.vel.z=self.wander_dir.z*1.6;
            }
            self.vel.y=(self.vel.y-32.*dt).max(-14.);
            if self.vel.x.abs()+self.vel.z.abs()>0.1{
                self.yaw=(-self.vel.x).atan2(-self.vel.z);
            }
            self.walk_phase=(self.walk_phase+dt*9.)%std::f32::consts::TAU;
            self.move_dolphin(world,dt);
            return;
        }
        // Alvo do passo, em ordem de prioridade clássica.
        let angry=self.aggro_timer>0.;
        let mut target:Option<Vec3>=None;
        let mut speed=g::CRUISE_SPEED;
        let mut stop=0.6f32;
        if angry{
            // Revide: mob agressor se houver, senão o jogador.
            let at=if self.dolphin_anger_mob.is_some(){anger_pos}
                else if player_targetable{Some(player_pos+Vec3::new(0.,0.9,0.))}
                else{None};
            if let Some(at)=at{
                target=Some(at);speed=g::FAST_SPEED;stop=0.0;
                self.state=MobState::Chase;
                let dist=(at-center).length();
                if dist<=def.attack_range&&self.attack_cooldown<=0.{
                    self.attack_cooldown=def.attack_cooldown_secs;
                    let dir=(at-center).normalized();
                    if let Some(id)=self.dolphin_anger_mob{
                        out.mob_hits.push((id,def.damage,dir,Some(self.id)));
                    }else{
                        out.add_player_strike(PlayerStrike {
                            #[cfg(feature="qa-player-contact-app")] identified_zombie:None,
                            source:center,damage:def.damage,
                            knockback:Vec3::new(dir.x,0.25,dir.z)*4.5,
                            wither_secs:0.,husk_unarmed:false,
                            cave_spider_bite:false,
                        });
                    }
                }
            }
        }
        if target.is_none(){
            if let Some(guide)=self.dolphin_guide{
                // Guia ao tesouro: nada na direção dele perto da
                // superfície; chegou, volta p/ perto do jogador.
                let at=block_center(guide);
                let (_,dist)=toward(self.pos,at);
                if dist<=g::GUIDE_ARRIVE_DIST{
                    self.dolphin_guide=None;
                    self.dolphin_return=true;
                }else{
                    target=Some(Vec3::new(at.x,center.y,at.z));
                    speed=g::FAST_SPEED;stop=0.0;
                    self.state=MobState::Home;
                }
            }
        }
        if target.is_none()&&self.dolphin_return{
            let (_,dist)=toward(self.pos,player_pos);
            if dist<=4.{
                self.dolphin_return=false;
            }else{
                target=Some(player_pos+Vec3::new(0.,0.4,0.));
                speed=g::FAST_SPEED;stop=2.5;
                self.state=MobState::FollowOwner;
            }
        }
        if target.is_none()&&player_water.followable(){
            // Segue barco/nadador correndo ao lado (sem encostar).
            let dist=(player_pos-center).length();
            if dist<=g::FOLLOW_RANGE{
                target=Some(player_pos+Vec3::new(0.,0.2,0.));
                speed=(g::FAST_SPEED).max(dist*0.7).min(11.);
                stop=2.2;
                self.state=MobState::FollowOwner;
            }
        }
        if target.is_none(){
            // Coesão do grupo: longe do centro do grupo, volta.
            let mut centroid=Vec3::ZERO;
            let mut n=0u32;
            for &(id,pos) in pod{
                if id!=self.id&&(pos-self.pos).length()<=g::POD_ALERT_RADIUS{
                    centroid=centroid+pos;n+=1;
                }
            }
            if n>0{
                centroid=centroid*(1./n as f32);
                if (centroid-self.pos).length()>8.{
                    target=Some(centroid);stop=3.0;
                    self.state=MobState::Wander;
                }
            }
        }
        let wish=if let Some(at)=target{
            let delta=at-center;
            let dist=delta.length();
            if dist<=stop{
                self.state=MobState::Idle;Vec3::ZERO
            }else{
                delta.normalized()
            }
        }else{
            // Passeio em grupo: nova direção a cada decisão, com
            // viés p/ perto da superfície (respirar/pular).
            self.think_timer-=dt;
            if self.think_timer<=0.{
                self.think_timer=1.2+self.rand_f32()*2.2;
                let a=self.rand_f32()*std::f32::consts::TAU;
                let mut depth=0i32;
                while depth<24&&crate::block::is_water(world.get_block(
                    IVec3::new(self.pos.x.floor() as i32,
                        self.pos.y.floor() as i32+depth,
                        self.pos.z.floor() as i32))){
                    depth+=1;
                }
                let dy=if depth>5{0.55}else{(self.rand_f32()-0.5)*0.6};
                self.wander_dir=Vec3::new(a.cos(),dy,a.sin()).normalized();
                self.state=MobState::Wander;
            }
            self.wander_dir
        };
        // Sem ar sobrando, sobe p/ respirar antes de qualquer alvo.
        let wish=if self.dolphin_air<30.&&!head_out{
            Vec3::new(wish.x*0.4,1.,wish.z*0.4).normalized()
        }else{wish};
        let flow=crate::fluid::water_contact_body(world,self.pos,def.half_width,def.height);
        if self.dolphin_leap_left>0.{
            // Arco do pulo: a vertical é balística, sem o nado
            // apagar o embalo a cada passo.
            self.dolphin_leap_left=(self.dolphin_leap_left-dt).max(0.);
            self.vel.x=wish.x*speed+flow.x;
            self.vel.z=wish.z*speed+flow.z;
            self.vel.y=(self.vel.y-32.*dt).max(-14.);
        }else{
            self.vel=wish*speed+flow;
        }
        // Pulo fora d'água: perto da superfície, em movimento e
        // com recarga vencida — arco balístico e volta p/ água.
        let near_surface=head_out||!crate::block::is_water(world.get_block(
            (self.pos+Vec3::new(0.,def.height+0.8,0.)).block_pos()));
        if near_surface&&self.dolphin_leap_cooldown<=0.
            &&(wish.length()>0.1||self.state==MobState::FollowOwner)
            &&self.rand_f32()<dt*0.8{
            self.dolphin_leap_cooldown=3.+self.rand_f32()*5.;
            self.dolphin_leap_left=0.9;
            self.vel.y=9.2;
            let dir=if wish.length()>0.1{wish}
                else{Vec3::new(-self.yaw.sin(),0.,-self.yaw.cos())};
            self.vel.x=dir.x*speed.max(5.5);
            self.vel.z=dir.z*speed.max(5.5);
        }
        if wish.length()>1e-4{
            self.yaw=(-wish.x).atan2(-wish.z);
            self.walk_phase=(self.walk_phase+dt*8.)%std::f32::consts::TAU;
        }
        // Corda puxa/rompe igual à tartaruga.
        if let Some(anchor)=self.leash{
            let anchor_pos=match anchor{
                crate::vela_corda::LeashAnchor::Player=>player_pos+Vec3::new(0.,0.9,0.),
                crate::vela_corda::LeashAnchor::Fence(at)=>
                    Vec3::new(at.x as f32+0.5,at.y as f32+0.75,at.z as f32+0.5),
            };
            match crate::vela_corda::leash_pull(self.pos,anchor_pos){
                crate::vela_corda::LeashPull::Break=>{
                    self.leash=None;out.leash_breaks.push(self.pos);
                }
                crate::vela_corda::LeashPull::Pull{dir,speed_scale}=>{
                    self.vel=self.vel+dir*(1.6*speed_scale);
                }
                _=>{}
            }
        }
        self.move_dolphin(world,dt);
    }

    fn move_dolphin(&mut self,world:&World,dt:f32){
        let def=self.def();
        if !world.is_resident(self.pos.block_pos()){self.vel=Vec3::ZERO;return;}
        let (pos,vel,_,hit)=move_aabb(world,self.pos,self.vel,def.half_width,def.height,dt,0.6);
        self.pos=pos;self.vel=vel;
        if hit{self.think_timer=0.;}
    }

    /// Raposa: foge de lobo/jogador (confiante não foge do
    /// jogador), segue baga na mão e o par no cortejo, caça
    /// galinha/coelho/peixe com salto, pega item largado melhor
    /// que o da boca largando o anterior, come a comida da boca
    /// com o tempo, dorme de dia se estiver segura e passeia à
    /// noite. `prey`/`wolves` são retratos do passo; o peixe
    /// mirado vem da casca em `fox_fish`.
    #[allow(clippy::too_many_arguments)]
    fn tick_fox(&mut self,world:&World,dt:f32,player_pos:Vec3,
        player_targetable:bool,is_day:bool,courtship:Option<Vec3>,
        follow_food:bool,prey:&[(u64,Vec3)],wolves:&[Vec3],
        ground_items:&mut Vec<crate::drops::DroppedItem>,
        out:&mut MobOutcome){
        use crate::raposa as r;
        let def=self.def();
        self.fox_pounce_cooldown=(self.fox_pounce_cooldown-dt).max(0.);
        // Comida na boca: come depois de um tempo e se cura um pouco.
        if self.fox_held.is_some_and(|s|r::eh_comida(s.item)&&crate::farm_save::compact_carrier_capacity(s).is_some()){
            self.fox_eat_left-=dt;
            if self.fox_eat_left<=0.{
                self.fox_held=None;
                self.health=(self.health+2.).min(def.max_health);
            }
        }
        // Ameaça mais perto: lobo sempre; jogador só sem confiança
        // e sem baga na mão (a baga atrai em vez de espantar).
        let mut threat:Option<Vec3>=None;
        let mut threat_dist=f32::MAX;
        for &at in wolves{
            let d=(at-self.pos).length();
            if d<r::FLEE_WOLF_RANGE&&d<threat_dist{threat=Some(at);threat_dist=d;}
        }
        if player_targetable&&!self.fox_trusting&&!follow_food&&courtship.is_none(){
            let d=(player_pos-self.pos).length();
            if d<r::FLEE_PLAYER_RANGE&&d<threat_dist{threat=Some(player_pos);}
        }
        // Sono diurno: dorme se segura; acorda com ameaça, dano,
        // noite, cortejo ou baga na mão.
        if self.fox_sleep_left>0.{
            self.fox_sleep_left-=dt;
            if !is_day||threat.is_some()||self.hurt_timer>0.
                ||courtship.is_some()||follow_food{
                self.fox_sleep_left=0.;
                if self.state==MobState::Sleep{self.state=MobState::Idle;}
            }else{
                self.state=MobState::Sleep;
                self.vel.x=0.;self.vel.z=0.;
                self.vel.y=(self.vel.y-32.*dt).max(-12.);
                self.move_fox(world,dt,Vec3::ZERO);
                return;
            }
        }
        let mut wish=Vec3::ZERO;
        let mut speed=r::WALK_SPEED;
        let mut pounce=false;
        if let Some(at)=threat{
            // Foge da ameaça em disparada.
            self.state=MobState::Flee;
            let (away,_)=toward(at,self.pos);
            wish=away;speed=r::FLEE_SPEED;
        }else if let Some(at)=courtship{
            self.state=MobState::Courtship;
            let (dir,dist)=toward(self.pos,at);
            if dist>crate::breeding::COURT_STOP_DISTANCE{wish=dir;}
        }else if follow_food{
            self.state=MobState::FollowFood;
            let (dir,dist)=toward(self.pos,player_pos);
            if dist>FOOD_FOLLOW_STOP_DISTANCE{wish=dir;}
        }else{
            // Caça: presa mob ou peixe mais perto no raio.
            let mut target:Option<(Vec3,Option<u64>)>=None;
            let mut best=r::HUNT_RANGE;
            for &(id,at) in prey{
                let d=(at-self.pos).length();
                if d<best{best=d;target=Some((at,Some(id)));}
            }
            if let Some((_,at))=self.fox_fish{
                let d=(at-self.pos).length();
                if d<best{best=d;target=Some((at,None));}
            }
            // Item largado melhor que o da boca, perto: vai pegar.
            let mut item_at:Option<(usize,Vec3)>=None;
            for (i,drop) in ground_items.iter().enumerate(){
                if drop.pickup_delay>0.||crate::farm_save::compact_carrier_capacity(drop.stack).is_none(){continue;}
                let d=(drop.pos-self.pos).length();
                if d<=8.&&r::quer_trocar(self.fox_held.map(|s|s.item),drop.stack.item)
                    &&item_at.is_none_or(|(_,at)|(at-self.pos).length()>d){
                    item_at=Some((i,drop.pos));
                }
            }
            if let Some((at,prey_id))=target{
                self.state=MobState::Chase;
                let (dir,dist)=toward(self.pos,at);
                wish=dir;speed=r::HUNT_SPEED;
                if dist<=def.attack_range&&self.attack_cooldown<=0.{
                    self.attack_cooldown=def.attack_cooldown_secs;
                    match prey_id{
                        Some(id)=>out.mob_hits.push((id,def.damage,dir,Some(self.id))),
                        None=>if let Some((fish_id,_))=self.fox_fish{
                            out.fox_fish_bites.push((fish_id,def.damage as u8));
                        },
                    }
                }else if (r::POUNCE_MIN_DIST..=r::POUNCE_MAX_DIST).contains(&dist)
                    &&self.fox_pounce_cooldown<=0.{
                    // Salto de caça sobre a presa.
                    pounce=true;
                    self.fox_pounce_cooldown=r::POUNCE_COOLDOWN_SECS;
                }
            }else if let Some((index,at))=item_at{
                self.state=MobState::Wander;
                let (dir,dist)=toward(self.pos,at);
                if dist<=r::PICKUP_RANGE{
                    // Troca: pega 1 do largado e larga o anterior.
                    let mut taken=ground_items[index].stack;
                    taken.count=1;
                    ground_items[index].stack.count-=1;
                    if ground_items[index].stack.count==0{
                        ground_items.swap_remove(index);
                    }
                    if let Some(old)=self.fox_held.replace(taken){
                        let mut drop=crate::drops::DroppedItem::new(
                            old,self.pos+Vec3::new(0.,0.4,0.),
                            Vec3::new(-dir.x*1.2,1.8,-dir.z*1.2));
                        // Não repega o que acabou de largar na troca.
                        drop.pickup_delay=2.0;
                        ground_items.push(drop);
                    }
                    self.fox_eat_left=r::EAT_SECS;
                }else{
                    wish=dir;speed=r::HUNT_SPEED*0.8;
                }
            }else if is_day{
                // De dia, sem nada p/ fazer: cochila um tempo e
                // passeia um pouco entre os sonos.
                self.think_timer-=dt;
                if self.think_timer<=0.{
                    if self.rand_f32()<0.6{
                        self.fox_sleep_left=15.+self.rand_f32()*25.;
                        self.think_timer=8.+self.rand_f32()*10.;
                    }else{
                        self.think_timer=2.+self.rand_f32()*3.;
                        let a=self.rand_f32()*std::f32::consts::TAU;
                        self.wander_dir=Vec3::new(a.cos(),0.,a.sin());
                        self.state=MobState::Wander;
                    }
                }
                if self.state==MobState::Wander{wish=self.wander_dir;}
            }else{
                // À noite passeia/caça (a caça já foi tentada acima).
                self.think_timer-=dt;
                if self.think_timer<=0.{
                    self.think_timer=1.5+self.rand_f32()*2.5;
                    if self.rand_f32()<0.35{
                        self.wander_dir=Vec3::ZERO;self.state=MobState::Idle;
                    }else{
                        let a=self.rand_f32()*std::f32::consts::TAU;
                        self.wander_dir=Vec3::new(a.cos(),0.,a.sin());
                        self.state=MobState::Wander;
                    }
                }
                wish=self.wander_dir;
            }
        }
        if wish.length()>1e-4{
            self.yaw=(-wish.x).atan2(-wish.z);
            self.walk_phase=(self.walk_phase+dt*speed*2.2)%std::f32::consts::TAU;
        }
        // Corda puxa/rompe igual à tartaruga.
        let mut pull_dir=Vec3::ZERO;
        if let Some(anchor)=self.leash{
            let anchor_pos=match anchor{
                crate::vela_corda::LeashAnchor::Player=>player_pos+Vec3::new(0.,0.9,0.),
                crate::vela_corda::LeashAnchor::Fence(at)=>
                    Vec3::new(at.x as f32+0.5,at.y as f32+0.75,at.z as f32+0.5),
            };
            match crate::vela_corda::leash_pull(self.pos,anchor_pos){
                crate::vela_corda::LeashPull::Break=>{
                    self.leash=None;out.leash_breaks.push(self.pos);
                }
                crate::vela_corda::LeashPull::Pull{dir,speed_scale}=>{
                    pull_dir=dir*(1.6*speed_scale);
                }
                _=>{}
            }
        }
        self.vel.x=wish.x*speed+pull_dir.x;
        self.vel.z=wish.z*speed+pull_dir.z;
        self.vel.y=(self.vel.y-32.*dt).max(-12.);
        if pounce{
            // Arco do salto: embalo p/ frente e p/ cima.
            self.vel.x=wish.x*r::HUNT_SPEED*1.35;
            self.vel.z=wish.z*r::HUNT_SPEED*1.35;
            self.vel.y=6.4;
        }
        self.move_fox(world,dt,wish);
    }

    fn move_fox(&mut self,world:&World,dt:f32,wish:Vec3){
        let def=self.def();
        if !world.is_resident(self.pos.block_pos()){self.vel=Vec3::ZERO;return;}
        let (pos,vel,on_ground,hit)=move_aabb(
            world,self.pos,self.vel,def.half_width,def.height,dt,0.6);
        self.pos=pos;self.vel=vel;
        // Barrada por degrau de 1 bloco andando: pula, como os demais.
        if hit&&on_ground&&wish.length()>0.{
            self.vel.y=8.5;
        }
    }


    /// Panda: neutro — agressivo revida quem o fere, os demais
    /// fogem; senta e come bambu/bolo largado; personalidades
    /// simples (preguiçoso senta e anda devagar, brincalhão
    /// rola/pula, preocupado foge do jogador, fraco espirra
    /// mais, marrom é só a pelagem). Filhote espirra e às vezes
    /// dropa bola de slime no chão.
    #[allow(clippy::too_many_arguments)]
    fn tick_panda(&mut self,world:&World,dt:f32,player_pos:Vec3,
        player_targetable:bool,courtship:Option<Vec3>,follow_food:bool,
        positions:&[(u64,Vec3)],ground_items:&mut Vec<crate::drops::DroppedItem>,
        out:&mut MobOutcome){
        use crate::panda::{self as p, Personalidade as Pers};
        let def=self.def();
        let pers=self.panda_personalidade();
        self.panda_sit_left=(self.panda_sit_left-dt).max(0.);
        self.panda_roll_left=(self.panda_roll_left-dt).max(0.);
        // Espirro do filhote (fraco: mais seguido e mais meleca).
        if self.is_juvenile(){
            self.panda_sneeze_left-=dt;
            if self.panda_sneeze_left<=0.{
                let span=if pers==Pers::Fraco{30.}else{
                    p::SNEEZE_MAX_SECS-p::SNEEZE_MIN_SECS};
                self.panda_sneeze_left=p::SNEEZE_MIN_SECS+self.rand_f32()*span;
                let chance=if pers==Pers::Fraco{
                    p::WEAK_SNEEZE_SLIME_PERCENT}else{p::SNEEZE_SLIME_PERCENT};
                if self.next_rand()%100<chance{
                    let registry=crate::item::ItemRegistry::new();
                    let stack=crate::item::ItemStack::new(
                        &registry,crate::item::ITEM_SLIME_BALL,1);
                    let mut drop=crate::drops::DroppedItem::new(
                        stack,self.pos+Vec3::new(0.,0.5,0.),
                        Vec3::new(-self.yaw.sin()*1.2,1.6,-self.yaw.cos()*1.2));
                    drop.pickup_delay=0.5;
                    ground_items.push(drop);
                }
                // O espirro assusta o próprio filhote (pula).
                self.vel.y=self.vel.y.max(3.5);
            }
        }
        // Comendo sentado: para, mastiga e se cura um pouco.
        if self.panda_held.is_some(){
            self.panda_eat_left-=dt;
            self.state=MobState::Idle;
            self.vel.x=0.;self.vel.z=0.;
            self.vel.y=(self.vel.y-32.*dt).max(-12.);
            if self.panda_eat_left<=0.{
                self.panda_held=None;
                self.health=(self.health+2.).min(def.max_health);
            }
            self.move_panda(world,dt,Vec3::ZERO);
            return;
        }
        // Agressor mob que sumiu: a raiva acaba.
        let anger_pos=self.panda_anger_mob.and_then(|id|
            positions.iter().find(|(mid,_)|*mid==id).map(|(_,pos)|*pos));
        if self.panda_anger_mob.is_some()&&anger_pos.is_none(){
            self.panda_anger_mob=None;self.aggro_timer=0.;
        }
        let mut wish=Vec3::ZERO;
        let mut speed=p::WALK_SPEED;
        if pers==Pers::Preguicoso{speed*=0.6;}
        let attacker:Option<(Option<u64>,Vec3)>=if self.aggro_timer>0.{
            match anger_pos{
                Some(at)=>Some((self.panda_anger_mob,at)),
                None=>player_targetable.then_some((None,player_pos)),
            }
        }else{None};
        if let Some((mob_id,at))=attacker{
            if pers==Pers::Agressivo&&!self.is_juvenile(){
                // Revida: persegue e morde.
                self.state=MobState::Chase;
                let (dir,dist)=toward(self.pos,at);
                wish=dir;speed=p::CHASE_SPEED;
                if dist<=def.attack_range&&self.attack_cooldown<=0.{
                    self.attack_cooldown=def.attack_cooldown_secs;
                    match mob_id{
                        Some(id)=>out.mob_hits.push((id,def.damage,dir,Some(self.id))),
                        None=>out.add_player_strike(PlayerStrike {
                            #[cfg(feature="qa-player-contact-app")] identified_zombie:None,
                            source:self.pos,damage:def.damage,
                            knockback:dir*4.+Vec3::new(0.,2.,0.),
                            wither_secs:0.,husk_unarmed:false,
                            cave_spider_bite:false,
                        }),
                    }
                }
            }else{
                // Os demais fogem de quem bateu.
                self.state=MobState::Flee;
                let (away,_)=toward(at,self.pos);
                wish=away;speed=p::FLEE_SPEED;
            }
        }else if pers==Pers::Preocupado&&player_targetable
            &&courtship.is_none()&&!follow_food
            &&(player_pos-self.pos).length()<8.{
            // Preocupado evita o jogador de perto.
            self.state=MobState::Flee;
            let (away,_)=toward(player_pos,self.pos);
            wish=away;speed=p::FLEE_SPEED*0.85;
        }else if let Some(at)=courtship{
            self.state=MobState::Courtship;
            let (dir,dist)=toward(self.pos,at);
            if dist>crate::breeding::COURT_STOP_DISTANCE{wish=dir;}
        }else if follow_food&&pers!=Pers::Preguicoso{
            // Preguiçoso não segue bambu na mão (clássico aprox.).
            self.state=MobState::FollowFood;
            let (dir,dist)=toward(self.pos,player_pos);
            if dist>FOOD_FOLLOW_STOP_DISTANCE{wish=dir;}
        }else{
            // Bambu/bolo largado perto: vai, pega, senta e come.
            let mut item_at:Option<(usize,Vec3)>=None;
            for (i,drop) in ground_items.iter().enumerate(){
                if drop.pickup_delay>0.||!p::eh_comida_largada(drop.stack.item){
                    continue;
                }
                let d=(drop.pos-self.pos).length();
                if d<=p::FOOD_SEEK_RANGE
                    &&item_at.is_none_or(|(_,at)|(at-self.pos).length()>d){
                    item_at=Some((i,drop.pos));
                }
            }
            if let Some((index,at))=item_at{
                let (dir,dist)=toward(self.pos,at);
                if dist<=p::PICKUP_RANGE{
                    let mut taken=ground_items[index].stack;
                    taken.count=1;
                    ground_items[index].stack.count-=1;
                    if ground_items[index].stack.count==0{
                        ground_items.swap_remove(index);
                    }
                    self.panda_held=Some(taken);
                    self.panda_eat_left=p::EAT_SECS;
                    self.state=MobState::Idle;
                }else{
                    self.state=MobState::Wander;
                    wish=dir;speed=p::WALK_SPEED*1.2;
                }
            }else{
                // Passeio com pausas; preguiçoso senta por muito
                // tempo, brincalhão rola e pula de vez em quando.
                self.think_timer-=dt;
                if self.think_timer<=0.{
                    let roll=self.rand_f32();
                    if pers==Pers::Preguicoso&&roll<0.65{
                        self.panda_sit_left=10.+self.rand_f32()*20.;
                        self.think_timer=self.panda_sit_left;
                        self.wander_dir=Vec3::ZERO;
                        self.state=MobState::Idle;
                    }else if pers==Pers::Brincalhao&&roll<0.35{
                        self.panda_roll_left=1.2;
                        self.think_timer=3.+self.rand_f32()*4.;
                        let a=self.rand_f32()*std::f32::consts::TAU;
                        self.wander_dir=Vec3::new(a.cos(),0.,a.sin());
                        self.state=MobState::Wander;
                        self.vel.y=self.vel.y.max(5.5);
                    }else if roll<0.4{
                        self.think_timer=2.+self.rand_f32()*3.;
                        self.wander_dir=Vec3::ZERO;
                        self.state=MobState::Idle;
                        if pers!=Pers::Brincalhao{
                            self.panda_sit_left=self.think_timer;
                        }
                    }else{
                        self.think_timer=2.+self.rand_f32()*3.;
                        let a=self.rand_f32()*std::f32::consts::TAU;
                        self.wander_dir=Vec3::new(a.cos(),0.,a.sin());
                        self.state=MobState::Wander;
                    }
                }
                if self.panda_roll_left>0.{
                    wish=self.wander_dir;speed=p::CHASE_SPEED*0.8;
                }else if self.panda_sit_left<=0.{
                    wish=self.wander_dir;
                }
            }
        }
        if wish.length()>1e-4{
            self.yaw=(-wish.x).atan2(-wish.z);
            self.walk_phase=(self.walk_phase+dt*speed*1.8)%std::f32::consts::TAU;
        }
        // Corda puxa/rompe igual ao urso.
        let mut pull_dir=Vec3::ZERO;
        if let Some(anchor)=self.leash{
            let anchor_pos=match anchor{
                crate::vela_corda::LeashAnchor::Player=>player_pos+Vec3::new(0.,0.9,0.),
                crate::vela_corda::LeashAnchor::Fence(at)=>
                    Vec3::new(at.x as f32+0.5,at.y as f32+0.75,at.z as f32+0.5),
            };
            match crate::vela_corda::leash_pull(self.pos,anchor_pos){
                crate::vela_corda::LeashPull::Break=>{
                    self.leash=None;out.leash_breaks.push(self.pos);
                }
                crate::vela_corda::LeashPull::Pull{dir,speed_scale}=>{
                    pull_dir=dir*(1.6*speed_scale);
                }
                _=>{}
            }
        }
        self.vel.x=wish.x*speed+pull_dir.x;
        self.vel.z=wish.z*speed+pull_dir.z;
        self.vel.y=(self.vel.y-32.*dt).max(-12.);
        self.move_panda(world,dt,wish);
    }

    fn move_panda(&mut self,world:&World,dt:f32,wish:Vec3){
        let def=self.def();
        if !world.is_resident(self.pos.block_pos()){self.vel=Vec3::ZERO;return;}
        let (pos,vel,on_ground,hit)=move_aabb(
            world,self.pos,self.vel,def.half_width,def.height,dt,0.6);
        self.pos=pos;self.vel=vel;
        if hit&&on_ground&&wish.length()>0.{
            self.vel.y=8.5;
        }
    }

    /// Urso polar: neutro — revida quem o fere, defende o
    /// filhote (jogador perto dele ou agressor dele), caça
    /// raposa e salmão, nada flutuando e fica em pé ao golpear.
    /// Filhote segue o adulto mais perto e não ataca. Retratos
    /// do passo: `cubs` (posição, agressor mob, raiva restante),
    /// `adults`, `foxes` e `positions` p/ resolver o agressor;
    /// o salmão mirado vem da casca em `bear_fish`.
    #[allow(clippy::too_many_arguments)]
    fn tick_bear(&mut self,world:&World,dt:f32,player_pos:Vec3,
        player_targetable:bool,cubs:&[(Vec3,Option<u64>,f32)],
        adults:&[Vec3],foxes:&[(u64,Vec3)],positions:&[(u64,Vec3)],
        out:&mut MobOutcome){
        use crate::urso as u;
        let def=self.def();
        self.bear_stand_left=(self.bear_stand_left-dt).max(0.);
        // Agressor mob que sumiu/morreu: a raiva acaba.
        let anger_pos=self.bear_anger_mob.and_then(|id|
            positions.iter().find(|(mid,_)|*mid==id).map(|(_,pos)|*pos));
        if self.bear_anger_mob.is_some()&&anger_pos.is_none(){
            self.bear_anger_mob=None;self.aggro_timer=0.;
        }
        #[derive(Clone,Copy)]
        enum Alvo{Player,Mob(u64,Vec3),Fish(u32,Vec3)}
        let mut alvo:Option<Alvo>=None;
        let mut wish=Vec3::ZERO;
        let mut speed=u::WALK_SPEED;
        if self.is_juvenile(){
            if self.hurt_timer>0.&&player_targetable
                &&(player_pos-self.pos).length()<8.{
                // Filhote ferido foge do jogador (não revida).
                self.state=MobState::Flee;
                let (away,_)=toward(player_pos,self.pos);
                wish=away;speed=u::CHASE_SPEED*0.8;
            }else if let Some(&at)=adults.iter()
                .min_by(|a,b|(**a-self.pos).length().total_cmp(&(**b-self.pos).length())){
                // Segue o adulto mais perto, sem grudar.
                let (dir,dist)=toward(self.pos,at);
                if dist>2.5{
                    self.state=MobState::Wander;
                    wish=dir;speed=u::WALK_SPEED*1.4;
                }else{
                    self.state=MobState::Idle;
                }
            }
        }else{
            // Filhote ligado mais perto (defesa e retorno).
            let cub=cubs.iter()
                .map(|&(at,anger,aggro)|(at,anger,aggro,(at-self.pos).length()))
                .filter(|&(_,_,_,d)|d<=u::CUB_LINK_RANGE)
                .min_by(|a,b|a.3.total_cmp(&b.3));
            if let Some(at)=anger_pos{
                alvo=self.bear_anger_mob.map(|id|Alvo::Mob(id,at));
            }else if self.aggro_timer>0.&&player_targetable{
                alvo=Some(Alvo::Player);
            }else if let Some((cub_at,cub_anger,cub_aggro,_))=cub{
                // Defesa do filhote: agressor dele manda; depois
                // quem o feriu (jogador) e quem chega perto dele.
                if let Some((id,at))=cub_anger.and_then(|id|
                    positions.iter().find(|(mid,_)|*mid==id)
                        .map(|(_,pos)|(id,*pos))){
                    alvo=Some(Alvo::Mob(id,at));
                }else if player_targetable
                    &&(cub_aggro>0.
                        ||(player_pos-cub_at).length()<=u::PLAYER_NEAR_CUB_RANGE){
                    alvo=Some(Alvo::Player);
                }
            }
            if alvo.is_none(){
                // Caça: raposa ou salmão mais perto no raio.
                let mut best=u::HUNT_RANGE;
                for &(id,at) in foxes{
                    let d=(at-self.pos).length();
                    if d<best{best=d;alvo=Some(Alvo::Mob(id,at));}
                }
                if let Some((fish_id,at))=self.bear_fish{
                    let d=(at-self.pos).length();
                    if d<best{alvo=Some(Alvo::Fish(fish_id,at));}
                }
            }
            match alvo{
                Some(Alvo::Player)=>{
                    self.state=MobState::Chase;
                    let (dir,dist)=toward(self.pos,player_pos);
                    wish=dir;speed=u::CHASE_SPEED;
                    if dist<=def.attack_range{
                        self.bear_stand_left=u::STAND_SECS;
                        if self.attack_cooldown<=0.{
                            self.attack_cooldown=def.attack_cooldown_secs;
                            out.add_player_strike(PlayerStrike {
                                #[cfg(feature="qa-player-contact-app")] identified_zombie:None,
                                source:self.pos,damage:def.damage,
                                knockback:dir*4.+Vec3::new(0.,2.,0.),
                                wither_secs:0.,husk_unarmed:false,
                                cave_spider_bite:false,
                            });
                        }
                    }
                }
                Some(Alvo::Mob(id,at))=>{
                    self.state=MobState::Chase;
                    let (dir,dist)=toward(self.pos,at);
                    wish=dir;speed=u::CHASE_SPEED;
                    if dist<=def.attack_range{
                        self.bear_stand_left=u::STAND_SECS;
                        if self.attack_cooldown<=0.{
                            self.attack_cooldown=def.attack_cooldown_secs;
                            out.mob_hits.push((id,def.damage,dir,Some(self.id)));
                        }
                    }
                }
                Some(Alvo::Fish(fish_id,at))=>{
                    self.state=MobState::Chase;
                    let (dir,dist)=toward(self.pos,at);
                    wish=dir;speed=u::CHASE_SPEED;
                    if dist<=def.attack_range+0.4&&self.attack_cooldown<=0.{
                        self.attack_cooldown=def.attack_cooldown_secs;
                        out.bear_fish_bites.push((fish_id,def.damage as u8));
                    }
                }
                None=>{
                    if let Some((cub_at,_,_,cub_dist))=cub{
                        if cub_dist>10.{
                            // Não se afasta do filhote.
                            let (dir,_)=toward(self.pos,cub_at);
                            self.state=MobState::Wander;
                            wish=dir;
                        }
                    }
                    if wish.length()<=1e-4{
                        self.think_timer-=dt;
                        if self.think_timer<=0.{
                            self.think_timer=2.+self.rand_f32()*3.;
                            if self.rand_f32()<0.4{
                                self.wander_dir=Vec3::ZERO;
                                self.state=MobState::Idle;
                            }else{
                                let a=self.rand_f32()*std::f32::consts::TAU;
                                self.wander_dir=Vec3::new(a.cos(),0.,a.sin());
                                self.state=MobState::Wander;
                            }
                        }
                        wish=self.wander_dir;
                    }
                }
            }
        }
        if wish.length()>1e-4{
            self.yaw=(-wish.x).atan2(-wish.z);
            self.walk_phase=(self.walk_phase+dt*speed*1.8)%std::f32::consts::TAU;
        }
        // Corda puxa/rompe igual à raposa.
        let mut pull_dir=Vec3::ZERO;
        if let Some(anchor)=self.leash{
            let anchor_pos=match anchor{
                crate::vela_corda::LeashAnchor::Player=>player_pos+Vec3::new(0.,0.9,0.),
                crate::vela_corda::LeashAnchor::Fence(at)=>
                    Vec3::new(at.x as f32+0.5,at.y as f32+0.75,at.z as f32+0.5),
            };
            match crate::vela_corda::leash_pull(self.pos,anchor_pos){
                crate::vela_corda::LeashPull::Break=>{
                    self.leash=None;out.leash_breaks.push(self.pos);
                }
                crate::vela_corda::LeashPull::Pull{dir,speed_scale}=>{
                    pull_dir=dir*(1.6*speed_scale);
                }
                _=>{}
            }
        }
        // Nado: flutua com a cabeça fora d'água e nada na
        // direção do desejo; fora d'água, gravidade comum.
        let in_water=crate::block::is_water(
            world.get_block((self.pos+Vec3::new(0.,0.7,0.)).block_pos()));
        let head_wet=crate::block::is_water(
            world.get_block((self.pos+Vec3::new(0.,1.3,0.)).block_pos()));
        if in_water{
            speed=speed.min(u::SWIM_SPEED).max(u::WALK_SPEED);
            if head_wet{
                self.vel.y=2.2;
            }else{
                self.vel.y=(self.vel.y-8.*dt).max(-0.8);
            }
        }else{
            self.vel.y=(self.vel.y-32.*dt).max(-12.);
        }
        self.vel.x=wish.x*speed+pull_dir.x;
        self.vel.z=wish.z*speed+pull_dir.z;
        self.move_bear(world,dt,wish,in_water);
    }

    fn move_bear(&mut self,world:&World,dt:f32,wish:Vec3,in_water:bool){
        let def=self.def();
        if !world.is_resident(self.pos.block_pos()){self.vel=Vec3::ZERO;return;}
        let (pos,vel,on_ground,hit)=move_aabb(
            world,self.pos,self.vel,def.half_width,def.height,dt,0.6);
        self.pos=pos;self.vel=vel;
        // Degrau de 1 bloco ou margem da água: pula p/ subir.
        if hit&&(on_ground||in_water)&&wish.length()>0.{
            self.vel.y=8.5;
        }
    }

    /// IA da fauna infernal (porte PR #155): piglin neutro com
    /// ouro/alarme/escambo/fuga, bruto sempre hostil, hoglin
    /// com medo de fungo distorcido, zoglin que ataca tudo e
    /// strider sobre a lava. Conversão fora do infernal em
    /// 15 s (piglin/bruto -> porco-zumbi, hoglin -> zoglin).
    #[allow(clippy::too_many_arguments)]
    fn tick_fauna_infernal(&mut self,world:&World,dt:f32,player_pos:Vec3,
        player_targetable:bool,player_wears_gold:bool,
        snapshot:&[(u64,MobKind,Vec3,bool)],
        courtship:Option<Vec3>,follow_food:bool,
        ground_items:&mut Vec<crate::drops::DroppedItem>,
        #[cfg(feature="qa-barter-escrow")] barter_scope:Option<&crate::fauna_infernal::BarterQa>,
        #[cfg(feature="qa-barter-escrow")] barter_refunds:&mut Vec<crate::drops::DroppedItem>,
        out:&mut MobOutcome){
        use crate::fauna_infernal as fi;
        #[cfg(feature="qa-barter-escrow")]
        let barter_qa=barter_scope.is_some();
        let def=self.def();
        self.infernal.ira_alarme=(self.infernal.ira_alarme-dt).max(0.);
        self.infernal.brilho_left=(self.infernal.brilho_left-dt).max(0.);
        self.infernal.fuga_left=(self.infernal.fuga_left-dt).max(0.);
        // Conversão fora da dimensão infernal (15 s).
        if world.dimension!=Dimension::Infernal
            && matches!(self.kind,MobKind::Piglin|MobKind::PiglinBrute|MobKind::Hoglin){
            self.infernal.fora_secs+=dt;
            if self.infernal.fora_secs>=fi::CONVERSAO_SECS{
                #[cfg(feature="qa-barter-escrow")]
                if let Some(refund)=self.take_barter_escrow(){barter_refunds.push(refund);}
                self.kind=if self.kind==MobKind::Hoglin{
                    MobKind::Zoglin
                }else{
                    MobKind::PigZombie
                };
                self.health=self.health.min(self.def().max_health);
                self.infernal=fi::Estado::default();
                self.aggro_timer=0.;
                self.state=MobState::Idle;
                return;
            }
        }else{
            self.infernal.fora_secs=0.;
        }
        let dist_player=(player_pos-self.pos).length();
        let mut wish=Vec3::ZERO;
        let mut speed=def.speed;
        // Alvo de golpe: jogador ou mob (id, posição).
        enum Alvo{Player,Mob(u64,Vec3)}
        let mut alvo:Option<Alvo>=None;

        // Varredura de fuga a 4 Hz (blocos): piglin foge de
        // lanterna de alma, hoglin de fungo distorcido.
        if self.infernal.fuga_left<=0.
            && matches!(self.kind,MobKind::Piglin|MobKind::Hoglin){
            self.infernal.fuga_left=0.25;
            self.infernal.fuga_x=0.;self.infernal.fuga_z=0.;
            let (raio,blocos):(i32,&[crate::block::BlockId])=if self.kind==MobKind::Piglin{
                (fi::FUGA_RAIO as i32,&[crate::bastiao::SOUL_LANTERN,crate::bastiao::SOUL_LANTERN_HANGING])
            }else{
                (fi::HOGLIN_MEDO_RAIO as i32,&[fi::BLOCO_FUNGO_DISTORCIDO])
            };
            let centro=self.pos.block_pos();
            let mut perto:Option<(f32,Vec3)>=None;
            for dx in -raio..=raio{
                for dz in -raio..=raio{
                    for dy in -1..=1{
                        let at=IVec3::new(centro.x+dx,centro.y+dy,centro.z+dz);
                        if blocos.contains(&world.get_block(at)){
                            let pos=block_center(at);
                            let d=(pos-self.pos).length();
                            if perto.is_none_or(|(pd,_)|d<pd){perto=Some((d,pos));}
                        }
                    }
                }
            }
            if let Some((_,pos))=perto{
                let (away,_)=toward(pos,self.pos);
                self.infernal.fuga_x=away.x;self.infernal.fuga_z=away.z;
                self.infernal.fuga_left=0.6;
            }
        }
        let fuga_bloco=Vec3::new(self.infernal.fuga_x,0.,self.infernal.fuga_z);

        match self.kind{
            MobKind::Piglin=>{
                // Foge de zoglin próximo e de lanterna de alma.
                let zoglin=snapshot.iter()
                    .filter(|(_,k,_,_)|*k==MobKind::Zoglin)
                    .map(|(_,_,pos,_)|(*pos,(*pos-self.pos).length()))
                    .filter(|(_,d)|*d<fi::FUGA_RAIO)
                    .min_by(|a,b|a.1.total_cmp(&b.1));
                if self.infernal.troca_left>0.{
                    // Examinando o lingote: parado, olhando o
                    // jogador; no fim devolve o prêmio no chão.
                    self.state=MobState::Idle;
                    self.infernal.troca_left-=dt;
                    let finished=self.infernal.troca_left<=0.;
                    #[cfg(feature="qa-barter-escrow")]
                    let finished=finished || (barter_qa&&self.infernal.troca_left<=1e-5);
                    if finished{
                        self.infernal.troca_left=0.;
                        #[cfg(feature="qa-barter-escrow")]
                        if barter_qa && self.take_barter_escrow().is_none(){return;}
                        let registry=ItemRegistry::new();
                        let premio=fi::premio_escambo(self.next_rand(),&registry);
                        let (dir,_)=toward(self.pos,player_pos);
                        let mut drop=crate::drops::DroppedItem::new(
                            premio,self.pos+Vec3::new(0.,0.6,0.),
                            dir*1.6+Vec3::new(0.,2.2,0.));
                        drop.pickup_delay=0.2;
                        ground_items.push(drop);
                    }
                }else if let Some((pos,_))=zoglin{
                    self.state=MobState::Flee;
                    let (away,_)=toward(pos,self.pos);
                    wish=away;speed=def.speed*1.25;
                }else if fuga_bloco.length()>0.{
                    self.state=MobState::Flee;
                    wish=fuga_bloco;speed=def.speed*1.25;
                }else if self.is_juvenile(){
                    if dist_player<9.{
                        self.state=MobState::Flee;
                        let (away,_)=toward(player_pos,self.pos);
                        wish=away;speed=def.speed*1.1;
                    }
                }else if player_targetable
                    &&(self.infernal.ira_alarme>0.||self.aggro_timer>0.||!player_wears_gold)
                    &&dist_player<=def.aggro_range.max(fi::ALARME_RAIO){
                    // Sem ouro, com ira de alarme ou apanhou:
                    // hostil mesmo vestindo ouro no alarme.
                    alvo=Some(Alvo::Player);
                }else{
                    // Calmo: procura lingote de ouro largado p/
                    // escambo; senão caça hoglin perto (clássico).
                    let ouro=ground_items.iter().enumerate()
                        .filter(|(_,d)|d.stack.item==crate::item::ITEM_GOLD_INGOT
                            &&d.stack.count>0 && {
                                #[cfg(feature="qa-barter-escrow")]
                                { !barter_qa || self.infernal.ira_alarme<=0. }
                                #[cfg(not(feature="qa-barter-escrow"))]
                                { true }
                            })
                        .map(|(i,d)|(i,d.pos,(d.pos-self.pos).length()))
                        .filter(|(_,_,d)|*d<10.)
                        .min_by(|a,b|a.2.total_cmp(&b.2));
                    if let Some((i,pos,dist))=ouro{
                        if dist<1.4{
                            let item=&mut ground_items[i];
                            #[cfg(feature="qa-barter-escrow")]
                            if let Some(scope)=barter_scope {
                                let Some(escrow)=fi::capture_gold(scope,*item) else{return;};
                                if self.infernal.escrow.is_some(){return;}
                                self.infernal.escrow=Some(escrow);
                            }
                            item.stack.count-=1;
                            if item.stack.count==0{ground_items.remove(i);}
                            self.infernal.troca_left=fi::ESCAMBO_EXAMINA_SECS;
                            self.state=MobState::Idle;
                        }else{
                            self.state=MobState::Wander;
                            let (dir,_)=toward(self.pos,pos);
                            wish=dir;
                        }
                    }else if let Some((id,pos))=snapshot.iter()
                        .filter(|(_,k,_,juv)|*k==MobKind::Hoglin&&!juv)
                        .map(|(id,_,pos,_)|(*id,*pos,(*pos-self.pos).length()))
                        .filter(|(_,_,d)|*d<12.)
                        .min_by(|a,b|a.2.total_cmp(&b.2))
                        .map(|(id,pos,_)|(id,pos)){
                        alvo=Some(Alvo::Mob(id,pos));
                    }
                }
            }
            MobKind::PiglinBrute=>{
                // Sempre hostil: ignora ouro e não escamba.
                if player_targetable&&dist_player<=def.aggro_range.max(fi::ALARME_RAIO){
                    alvo=Some(Alvo::Player);
                }
            }
            MobKind::Hoglin=>{
                if fuga_bloco.length()>0.&&!self.is_juvenile(){
                    self.state=MobState::Flee;
                    wish=fuga_bloco;speed=def.speed*1.2;
                }else if self.is_juvenile(){
                    // Filhote foge do jogador e segue o adulto.
                    if player_targetable&&dist_player<9.{
                        self.state=MobState::Flee;
                        let (away,_)=toward(player_pos,self.pos);
                        wish=away;speed=def.speed*1.1;
                    }else if let Some(at)=snapshot.iter()
                        .filter(|(_,k,_,juv)|*k==MobKind::Hoglin&&!juv)
                        .map(|(_,_,pos,_)|*pos)
                        .min_by(|a,b|(*a-self.pos).length().total_cmp(&(*b-self.pos).length())){
                        let (dir,dist)=toward(self.pos,at);
                        if dist>2.5{self.state=MobState::Wander;wish=dir;}
                        else{self.state=MobState::Idle;}
                    }
                }else if player_targetable&&dist_player<=def.aggro_range{
                    alvo=Some(Alvo::Player);
                }
            }
            MobKind::Zoglin=>{
                // Ataca tudo que estiver perto: o mob ou o
                // jogador mais próximo (menos outro zoglin).
                let mob=snapshot.iter()
                    .filter(|(id,k,_,_)|*id!=self.id&&*k!=MobKind::Zoglin)
                    .map(|(id,_,pos,_)|(*id,*pos,(*pos-self.pos).length()))
                    .filter(|(_,_,d)|*d<=def.aggro_range)
                    .min_by(|a,b|a.2.total_cmp(&b.2));
                let jogador=player_targetable&&dist_player<=def.aggro_range;
                alvo=match mob{
                    Some((id,pos,d))if !jogador||d<dist_player=>Some(Alvo::Mob(id,pos)),
                    _ if jogador=>Some(Alvo::Player),
                    _=>None,
                };
            }
            MobKind::Strider=>{
                if self.is_juvenile(){
                    // Filhote segue o adulto (no clássico vai no
                    // pescoço; aqui acompanha colado).
                    if let Some(at)=snapshot.iter()
                        .filter(|(_,k,_,juv)|*k==MobKind::Strider&&!juv)
                        .map(|(_,_,pos,_)|*pos)
                        .min_by(|a,b|(*a-self.pos).length().total_cmp(&(*b-self.pos).length())){
                        let (dir,dist)=toward(self.pos,at);
                        if dist>1.6{self.state=MobState::Wander;wish=dir;speed=def.speed*1.5;}
                        else{self.state=MobState::Idle;}
                    }
                }
            }
            _=>{}
        }
        // Reprodução/atração por comida mandam sobre o passeio
        // (hoglin com fungo carmesim, strider com distorcido),
        // mas não sobre fuga nem alvo.
        if alvo.is_none()&&self.state!=MobState::Flee
            &&matches!(self.kind,MobKind::Hoglin|MobKind::Strider)
            &&!self.is_juvenile(){
            if let Some(target)=courtship{
                self.state=MobState::Courtship;
                let (dir,dist)=toward(self.pos,target);
                if dist>crate::breeding::COURT_STOP_DISTANCE{wish=dir;speed=def.speed*0.85;}
                else{wish=Vec3::ZERO;}
            }else if follow_food{
                self.state=MobState::FollowFood;
                let (dir,dist)=toward(self.pos,player_pos);
                if dist>2.5{wish=dir;speed=def.speed*0.9;}
                else{wish=Vec3::ZERO;}
            }
        }
        if let Some(alvo)=alvo{
            self.state=MobState::Chase;
            let (at,id)=match alvo{
                Alvo::Player=>(player_pos,None),
                Alvo::Mob(id,pos)=>(pos,Some(id)),
            };
            let (dir,dist)=toward(self.pos,at);
            wish=dir;
            if dist<=def.attack_range&&self.attack_cooldown<=0.{
                self.attack_cooldown=def.attack_cooldown_secs;
                let knock=match self.kind{
                    MobKind::Hoglin=>dir*10.+Vec3::new(0.,5.,0.),
                    MobKind::Zoglin=>dir*8.+Vec3::new(0.,4.,0.),
                    _=>dir*7.+Vec3::new(0.,3.,0.),
                };
                match id{
                    Some(id)=>out.mob_hits.push((id,def.damage,knock,Some(self.id))),
                    None=>out.add_player_strike(PlayerStrike {
                        #[cfg(feature="qa-player-contact-app")] identified_zombie:None,
                        source:self.pos,damage:def.damage,knockback:knock,
                        wither_secs:0.,husk_unarmed:false,cave_spider_bite:false,
                    }),
                }
            }
        }else if wish.length()<=1e-4&&self.infernal.troca_left<=0.{
            // Passeio por temporizador, como o mob comum.
            self.think_timer-=dt;
            if self.think_timer<=0.{
                self.think_timer=1.5+self.rand_f32()*2.5;
                if self.rand_f32()<0.55{
                    self.state=MobState::Wander;
                    let a=self.rand_f32()*std::f32::consts::TAU;
                    self.wander_dir=Vec3::new(a.cos(),0.,a.sin());
                }else{
                    self.state=MobState::Idle;
                    self.wander_dir=Vec3::ZERO;
                }
            }
            wish=self.wander_dir;
            speed=def.speed*0.55;
        }
        if wish.length()>1e-4{
            self.yaw=(-wish.x).atan2(-wish.z);
        }else if self.infernal.troca_left>0.{
            let (dir,_)=toward(self.pos,player_pos);
            if dir.length()>1e-4{self.yaw=(-dir.x).atan2(-dir.z);}
        }
        // Corda puxa/rompe igual à raposa/urso.
        let mut pull_dir=Vec3::ZERO;
        if let Some(anchor)=self.leash{
            let anchor_pos=match anchor{
                crate::vela_corda::LeashAnchor::Player=>player_pos+Vec3::new(0.,0.9,0.),
                crate::vela_corda::LeashAnchor::Fence(at)=>
                    Vec3::new(at.x as f32+0.5,at.y as f32+0.75,at.z as f32+0.5),
            };
            match crate::vela_corda::leash_pull(self.pos,anchor_pos){
                crate::vela_corda::LeashPull::Break=>{
                    self.leash=None;out.leash_breaks.push(self.pos);
                }
                crate::vela_corda::LeashPull::Pull{dir,speed_scale}=>{
                    pull_dir=dir*(1.6*speed_scale);
                }
                _=>{}
            }
        }
        // Strider flutua sobre a lava; fora dela anda devagar
        // (e treme, ver modelo). Os demais, gravidade comum.
        let na_lava=self.kind==MobKind::Strider&&sobre_lava(world,self.pos);
        if na_lava{
            let topo=self.pos.block_pos().y as f32;
            self.vel.y=((topo-self.pos.y)*8.).clamp(-2.,2.);
        }else{
            if self.kind==MobKind::Strider{speed=speed.min(1.4);}
            self.vel.y=(self.vel.y-32.*dt).max(-55.);
        }
        let kb_decay=(1.0-dt*8.0).max(0.0);
        let knock_x=(self.vel.x-wish.x*speed-pull_dir.x)*kb_decay;
        let knock_z=(self.vel.z-wish.z*speed-pull_dir.z)*kb_decay;
        self.vel.x=wish.x*speed+pull_dir.x+knock_x;
        self.vel.z=wish.z*speed+pull_dir.z+knock_z;
        if !world.is_resident(self.pos.block_pos()){self.vel=Vec3::ZERO;return;}
        let (pos,vel,on_ground,hit)=move_aabb(
            world,self.pos,self.vel,def.half_width,def.height,dt,0.6);
        let moved=pos-self.pos;
        self.pos=pos;self.vel=vel;
        self.walk_phase+=moved.x.hypot(moved.z)*2.2;
        if hit&&(on_ground||na_lava)&&wish.length()>0.{
            self.vel.y=8.5;
        }
    }

    fn tick_fangs(&mut self,dt:f32,player_pos:Vec3,player_targetable:bool,village_targets:&[(u64,Vec3)],out:&mut MobOutcome){
        let mut kept=0u8;
        for i in 0..self.fang_count as usize{
            let (pos,delay)=self.fangs[i];
            let delay=delay-dt;
            if delay<=0.{
                if player_targetable
                    &&(pos.x-player_pos.x).abs()<=0.8
                    &&(pos.z-player_pos.z).abs()<=0.8
                    &&(pos.y-player_pos.y).abs()<=1.6{
                    out.add_player_strike(PlayerStrike {
                        #[cfg(feature="qa-player-contact-app")] identified_zombie:None,
                        source:pos,damage:self.def().damage,
                        knockback:Vec3::new(0.,3.,0.),
                        wither_secs:0.,husk_unarmed:false,cave_spider_bite:false,
                    });
                }
                for &(id,vpos) in village_targets{
                    if (pos.x-vpos.x).abs()<=0.8&&(pos.z-vpos.z).abs()<=0.8
                        &&(pos.y-vpos.y).abs()<=1.6{
                        out.mob_hits.push((id,self.def().damage,Vec3::ZERO,Some(self.id)));
                    }
                }
                out.evoker_fangs.push((pos,1.));
            }else{
                out.evoker_fangs.push((pos,(1.-delay/1.2).clamp(0.,1.)));
                self.fangs[kept as usize]=(pos,delay);
                kept+=1;
            }
        }
        self.fang_count=kept;
    }

    /// Conjuração do evocador: alterna linha de presas rumo ao
    /// jogador (anel se ele estiver colado) e invocação de 3 vexes
    /// (teto de vexes vivos por perto respeitado pelo chamador).
    fn cast_evoker(&mut self,world:&World,player_pos:Vec3,vex_alive:usize,out:&mut MobOutcome){
        self.cast_vex_next=!self.cast_vex_next;
        if self.cast_vex_next{
            if vex_alive>=8{return;}
            for i in 0..3{
                let seed=self.next_rand();
                let a=(i as f32)*std::f32::consts::TAU/3.+self.age;
                let pos=self.pos+Vec3::new(a.cos()*1.5,1.2,a.sin()*1.5);
                let mut vex=Mob::new(MobKind::Vex,pos,seed);
                vex.home_center=self.home_center;
                vex.cerco.onda=self.cerco.onda;
                out.summoned_mobs.push(vex);
            }
            return;
        }
        let to=Vec3::new(player_pos.x-self.pos.x,0.,player_pos.z-self.pos.z);
        let dist=to.length();
        self.fang_count=0;
        if dist<3.{
            // Anel defensivo ao redor do evocador.
            for i in 0..8{
                let a=i as f32*std::f32::consts::TAU/8.;
                let pos=Vec3::new(self.pos.x+a.cos()*2.,self.pos.y,self.pos.z+a.sin()*2.);
                self.fangs[self.fang_count as usize]=(pos,0.4+i as f32*0.05);
                self.fang_count+=1;
            }
        }else{
            let dir=to.normalized();
            for i in 0..12{
                let step=1.5+i as f32*1.1;
                let mut pos=self.pos+dir*step;
                // Presa nasce no chão da coluna (procura sólido abaixo).
                let col=pos.block_pos();
                for dy in -4..=4{
                    let cell=IVec3::new(col.x,col.y+dy,col.z);
                    if world.is_solid(cell){pos.y=(cell.y+1)as f32;}
                }
                self.fangs[self.fang_count as usize]=(pos,0.35+i as f32*0.07);
                self.fang_count+=1;
            }
        }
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
        #[cfg(feature="qa-barter-escrow")]
        let escrow=self.take_barter_escrow();
        #[cfg(feature="qa-skeleton-trap-credit")] let killed_by_player=killed_by_player||self.selected_recent_credit();
        let (stacks,xp)=self.death_loot_damage_inner(data,registry,killed_by_player,cause);
        #[cfg(feature="qa-barter-escrow")]
        let stacks=if let Some(e)=escrow{let mut s=stacks;s.insert(0,e.stack);s}else{stacks};
        #[cfg(feature="qa-skeleton-trap-items")]
        let stacks=if self.health<=0.&&self.trap_rider&&self.kind==MobKind::Skeleton{
            if let Some(gear)=self.trap_equipment.take(){
                let mut stacks=stacks;
                if killed_by_player{
                    let mut draw=crate::slime_spawn::SchedulerRandom::for_chunk(self.next_rand(),self.id,crate::chunk::ChunkPos::from_world(self.pos.block_pos().x,self.pos.block_pos().z));
                    if let Some(drops)=crate::horse::skeleton_equipment::drop_selected_equipment(&gear,true,registry,&mut draw){stacks.extend(drops);}
                }
                stacks
            }else{stacks}
        }else{stacks};
        (stacks,xp)
    }
    fn death_loot_damage_inner(
        &mut self,
        data:Option<&crate::vanilla_data::VanillaData>,
        registry:&ItemRegistry,
        killed_by_player:bool,
        cause:crate::vanilla_loot::LootDamageCause,
    )->(Vec<ItemStack>,u32){
        if self.is_juvenile() {
            // Filhote não dropa loot/XP, mas o item da boca da
            // raposa volta ao chão (clássico).
            let held=if self.kind==MobKind::Fox{self.fox_held.take()}else{None};
            return (held.into_iter().collect(), 0);
        }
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
            if self.mount_saddled(){stacks.push(ItemStack::new(registry,crate::item::ITEM_SADDLE,1));}
        // Capitao do cerco: estandarte dos saqueadores garantido.
        if self.cerco.capitao{stacks.push(ItemStack::new(registry,crate::item::ITEM_OMINOUS_BANNER,1));}
            if self.kind==MobKind::PiglinBrute&&killed_by_player&&self.next_rand()%1000<85{
                stacks.push(ItemStack::new(registry,crate::fauna_infernal::ITEM_MACHADO_OURO,1));
            }
            // Tridente do afogado equipado tambem com tabela
            // vanilla (equipamento nao vem na tabela importada);
            // guarda contra duplicar se ela um dia resolver.
            #[cfg(feature="qa-tridente")]
            if self.has_trident()&&killed_by_player
                &&stacks.iter().all(|s|s.item!=crate::tridente::ITEM_TRIDENTE)
                &&self.next_rand()%1000<85{
                stacks.push(ItemStack::new(registry,crate::tridente::ITEM_TRIDENTE,1));
            }
            if self.kind==MobKind::Allay{
                if let Some(given)=self.allay_given.take(){stacks.push(given);}
                if let Some(carry)=self.allay_carry.take(){stacks.push(carry);}
            }
            if self.kind==MobKind::Fox{
                if let Some(held)=self.fox_held.take(){stacks.push(held);}
            }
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
        // Concha de náutilo do afogado: rara (clássico ~3% equipado;
        // aqui simplificado sem equipamento).
        // Molde mare do guardiao anciao (~20% classico).
        if self.kind==MobKind::ElderGuardian && self.next_rand() % 100 < 20 {
            stacks.push(ItemStack::new(registry, crate::item::ITEM_TRIM_TIDE, 1));
        }
        if self.kind==MobKind::Drowned && killed_by_player && self.next_rand() % 1000 < 30 {
            stacks.push(ItemStack::new(registry, crate::item::ITEM_NAUTILUS_SHELL, 1));
        }
        // Tridente do afogado equipado: equipamento raro (8,5%
        // classico) so quando o jogador mata, igual a besta.
        #[cfg(feature="qa-tridente")]
        if self.has_trident() && killed_by_player && self.next_rand() % 1000 < 85 {
            stacks.push(ItemStack::new(registry, crate::tridente::ITEM_TRIDENTE, 1));
        }
        if matches!(self.kind,MobKind::Zombie|MobKind::Husk|MobKind::ZombieVillager) && killed_by_player && self.next_rand() % 1000 < 25 {
            let item = [crate::item::ITEM_IRON_INGOT, crate::item::ITEM_CARROT, crate::item::ITEM_POTATO]
                [(self.next_rand() % 3) as usize];
            stacks.push(ItemStack::new(registry, item, 1));
        }
        // Crânio de wither: raro (2,5%), é a porta do chefe.
        if self.kind == MobKind::WitherSkeleton && self.next_rand() % 1000 < 25 {
            stacks.push(ItemStack::new(registry, crate::item::ITEM_WITHER_SKULL, 1));
        }
        // Besta do saqueador: drop raro (8,5% no clássico) só
        // quando o jogador mata.
        if self.kind==MobKind::Pillager&&killed_by_player&&self.next_rand()%1000<85{
            stacks.push(ItemStack::new(registry,crate::item::ITEM_CROSSBOW,1));
        }
        // Machado do vindicador: equipamento raro (clássico ~8,5%).
        if self.kind==MobKind::Vindicator&&killed_by_player&&self.next_rand()%1000<85{
            stacks.push(ItemStack::new(registry,crate::item::ITEM_IRON_AXE,1));
        }
        // Machado de ouro do bruto: equipamento raro (~8,5%).
        if self.kind==MobKind::PiglinBrute&&killed_by_player&&self.next_rand()%1000<85{
            stacks.push(ItemStack::new(registry,crate::fauna_infernal::ITEM_MACHADO_OURO,1));
        }
        // Ovo de tartaruga raro no drop da adulta (pedido da
        // frente; a tabela vanilla importada, quando houver,
        // manda no lugar desta).
        if self.kind==MobKind::Turtle&&killed_by_player
            &&self.next_rand()%100<crate::tartaruga::RARE_EGG_PERCENT{
            stacks.push(ItemStack::new(registry,crate::item::ITEM_TURTLE_EGG,1));
        }
        if self.kind.is_guardian()&&self.next_rand()%5==0{
            stacks.push(ItemStack::new(registry,crate::item::ITEM_COD,1));
        }
        if self.mount_saddled(){stacks.push(ItemStack::new(registry,crate::item::ITEM_SADDLE,1));}
        if self.kind==MobKind::Allay{
            if let Some(given)=self.allay_given.take(){stacks.push(given);}
            if let Some(carry)=self.allay_carry.take(){stacks.push(carry);}
        }
        if self.kind==MobKind::Fox{
            if let Some(held)=self.fox_held.take(){stacks.push(held);}
        }
        let xp = if def.xp.1 > def.xp.0 {
            def.xp.0 + (self.next_rand() % (def.xp.1 - def.xp.0 + 1) as u64) as u32
        } else {
            def.xp.0
        };
        (stacks,if self.kind.is_squid()&&!killed_by_player{0}else{xp})
    }
}

/// Selected environmental death carries native gear/RNG and transient credit.
#[cfg(feature="qa-skeleton-trap-credit")]
#[derive(Clone,Copy,Debug)]
pub(crate) struct TrapDeathLoot{gear:crate::horse::skeleton_equipment::NativeGear,rng:u64,credit:u8,burn:f32}
#[cfg(feature="qa-skeleton-trap-credit")]
impl TrapDeathLoot{
    pub(crate) fn restore(self,id:u64,pos:Vec3)->Mob{
        let mut m=Mob::new(MobKind::Skeleton,pos,id);m.id=id;m.trap_rider=true;m.trap_equipment=Some(self.gear);
        m.rng=self.rng;m.trap_player_credit=self.credit;m.burn_timer=self.burn;m.health=0.;m
    }
}
/// Morte de mob num passo de IA (identidade + tipo + posição).
#[derive(Clone, Copy, Debug)]
pub struct MorteMob {
    #[cfg(feature="qa-skeleton-trap-credit")] pub(crate) trap_loot:Option<TrapDeathLoot>,
    /// Morreu amarrado: a casca dropa a trela.
    pub leashed:bool,
    pub slime:Option<(u8,u64,bool)>,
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
    #[cfg(feature="qa-player-contact-app")] pub(crate) identified_zombie:Option<u64>,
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
    /// (alvo, dano, knockback, agressor mob se houver).
    pub mob_hits: Vec<(u64, f32, Vec3, Option<u64>)>,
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
    /// Segundos de fadiga de mineração III para aplicar no jogador
    /// (aura do ancião guardião).
    pub player_mining_fatigue_secs:f32,
    /// Raios de guardião em carga neste passo: (origem, alvo, 0..1).
    pub guardian_beams:Vec<(Vec3,Vec3,f32)>,
    /// Vexes invocados pelo evocador neste passo (a casca adiciona).
    pub summoned_mobs:Vec<Mob>,
    /// Presas do evocador ativas: (posição, progresso 0..1 até morder).
    pub evoker_fangs:Vec<(Vec3,f32)>,
    /// Sementes antigas escavadas pelo farejador: (posição, item).
    pub dig_drops:Vec<(Vec3,ItemId)>,
    /// Chifres arrancados da cabra batendo a investida em bloco
    /// sólido: posições onde o item cai.
    pub horn_drops:Vec<Vec3>,
    /// Segundos de Regeneração I para o jogador (axolote matou
    /// uma presa ajudando); a casca também limpa fadiga.
    pub player_regen_secs:f32,
    /// Cordas que romperam neste passo (posição p/ dropar a trela).
    pub leash_breaks:Vec<Vec3>,
    /// Corações de creaking feridos/ativados neste passo: a casca
    /// planta aglomerados de resina ao redor (jardim_palido).
    pub resin_hearts:Vec<IVec3>,
    /// Postura da tartaruga grávida: (célula, quantidade 1..=4);
    /// a casca planta o bloco de ovo e invalida a malha.
    pub turtle_eggs:Vec<(IVec3,u8)>,
    /// Segundos de Graça do Golfinho p/ aplicar no jogador
    /// (nadando correndo perto de golfinho).
    pub player_dolphin_grace_secs:f32,
    /// Mordidas de raposa em peixe da frota do bacalhau:
    /// (id do peixe, dano); a casca aplica na frota e dropa o loot.
    pub fox_fish_bites:Vec<(u32,u8)>,
    /// Mordidas de urso polar em salmão da frota: idem.
    pub bear_fish_bites:Vec<(u32,u8)>,
    /// Plantacao pisoteada pelo devastador: a casca quebra.
    pub trampled:Vec<IVec3>,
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
/// Tempo de carga do raio do guardião antes do disparo.
pub const BEAM_CHARGE_SECS: f32 = 4.0;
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
                return Some(Vec3::new(x as f32 + 0.5, ground as f32 + 1.0, z as f32 + 0.5));
            }
        }
    }
    None
}

/// Aplica golpes mob→mob do passo: devolve (tipo, posição, drops, XP)
/// de quem morreu, para a casca soltar no mundo.
pub fn apply_mob_hits(
    mobs: &mut Vec<Mob>,
    hits: &[(u64, f32, Vec3, Option<u64>)],
    registry: &ItemRegistry,
) -> Vec<(Option<u64>, MobKind, Vec3, Vec<ItemStack>, u32)> {
    let mut deaths = Vec::new();
    for (id, damage, dir, source) in hits {
        if let Some(index) = mobs.iter().position(|m| m.id == *id) {
            #[cfg(feature="visual-golem-astra")]
            let before=mobs[index].health;
            let died = mobs[index].hurt_physical(*damage, *dir);
            #[cfg(feature="visual-golem-astra")]
            if !died && mobs[index].health < before &&
                source.is_some_and(|src| mobs.iter().any(|m|m.id==src&&m.kind==MobKind::Golem)) {
                mobs[index].vel.y=mobs[index].vel.y.max(8.5);
            }
            if !died && mobs[index].kind == MobKind::Dolphin {
                // Quem feriu foi um mob: o grupo revida nele, não
                // no jogador (hurt assume jogador por padrão).
                if let Some(source) = source.filter(|src| *src != *id) {
                    mobs[index].dolphin_anger_mob = Some(source);
                }
            }
            if !died && mobs[index].kind == MobKind::Panda {
                if let Some(source) = source.filter(|src| *src != *id) {
                    mobs[index].panda_anger_mob = Some(source);
                }
            }
            if !died && mobs[index].kind == MobKind::PolarBear {
                // Idem urso: revida o mob agressor; se a vítima
                // é filhote, o adulto lê isto e defende.
                if let Some(source) = source.filter(|src| *src != *id) {
                    mobs[index].bear_anger_mob = Some(source);
                }
            }
            if died {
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

/// Pés sobre lava (strider anda/flutua nela).
pub(crate) fn sobre_lava(world:&World,pos:Vec3)->bool{
    crate::block::is_lava(world.get_block(pos.block_pos()+IVec3::new(0,-1,0)))
        ||crate::block::is_lava(world.get_block(pos.block_pos()))
}

/// Alarme do bastião: abrir baú ou minerar ouro irrita
/// piglin e bruto num raio de 18 por 30 s (mesmo vestindo
/// ouro). Devolve quantos foram alertados.
pub fn alarme_piglin(mobs:&mut [Mob],at:Vec3)->usize{
    let mut alertados=0;
    for mob in mobs.iter_mut(){
        if mob.kind.is_piglin()&&mob.health>0.
            &&(mob.pos-at).length()<=crate::fauna_infernal::ALARME_RAIO{
            mob.infernal.ira_alarme=crate::fauna_infernal::ALARME_IRA_SECS;
            mob.infernal.troca_left=0.;
            alertados+=1;
        }
    }
    alertados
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
    plate_contact:impl FnMut(&Mob),
)->MobOutcome{
    update_mobs_weather_with_look(mobs,world,player_pos,player_targetable,
        sun_elevation,dt,precipitating,held_food,witch_target,None,plate_contact)
}

/// Como `update_mobs_weather_with_witch_target`, sabendo a direção
/// da câmera do jogador: é o que congela o creaking sob o olhar.
/// Sem direção (`None`), o creaking se move (testes/legado).
#[allow(clippy::too_many_arguments)]
pub fn update_mobs_weather_with_look(
    mobs:&mut Vec<Mob>, world:&World, player_pos:Vec3, player_targetable:bool,
    sun_elevation:f32, dt:f32, precipitating:bool, held_food:Option<ItemId>,
    witch_target:Option<crate::witch::Target>,
    player_look:Option<Vec3>,
    plate_contact:impl FnMut(&Mob),
)->MobOutcome{
    update_mobs_full(mobs,world,player_pos,player_targetable,sun_elevation,dt,
        precipitating,held_food,witch_target,player_look,None,&mut Vec::new(),
        crate::golfinho::PlayerWater::Dry,false,plate_contact)
}

/// Como `update_mobs`, sabendo o que o jogador faz na água
/// (nadando correndo/de barco): é o que faz o golfinho seguir e
/// conceder a Graça do Golfinho.
#[allow(clippy::too_many_arguments)]
pub fn update_mobs_water(
    mobs:&mut Vec<Mob>, world:&World, player_pos:Vec3, player_targetable:bool,
    sun_elevation:f32, dt:f32, player_water:crate::golfinho::PlayerWater,
)->MobOutcome{
    update_mobs_full(mobs,world,player_pos,player_targetable,sun_elevation,dt,
        false,None,None,None,None,&mut Vec::new(),player_water,false,|_|{})
}

/// Passo completo da IA: além do olhar do jogador, sabe onde há
/// toca-discos tocando (allay dança/duplica) e enxerga os itens
/// no chão (allay coleta/entrega mexendo na lista da casca).
#[allow(clippy::too_many_arguments)]
pub fn update_mobs_full(
    mobs:&mut Vec<Mob>, world:&World, player_pos:Vec3, player_targetable:bool,
    sun_elevation:f32, dt:f32, precipitating:bool, held_food:Option<ItemId>,
    witch_target:Option<crate::witch::Target>,
    player_look:Option<Vec3>,
    jukebox_pos:Option<Vec3>,
    ground_items:&mut Vec<crate::drops::DroppedItem>,
    player_water:crate::golfinho::PlayerWater,
    player_wears_gold:bool,
    plate_contact:impl FnMut(&Mob),
)->MobOutcome{
    update_mobs_full_impl(mobs,world,player_pos,player_targetable,sun_elevation,dt,
        precipitating,held_food,witch_target,player_look,jukebox_pos,ground_items,
        player_water,player_wears_gold,#[cfg(feature="qa-barter-escrow")] None,#[cfg(feature="qa-goat-ordinary-horn")] None,plate_contact)
}

#[cfg(feature="qa-barter-escrow")]
#[allow(clippy::too_many_arguments)]
pub(crate) fn update_mobs_barter_qa(
    scope:&crate::fauna_infernal::BarterQa,
    mobs:&mut Vec<Mob>, world:&World, player_pos:Vec3, player_targetable:bool,
    sun_elevation:f32, dt:f32, precipitating:bool, held_food:Option<ItemId>,
    witch_target:Option<crate::witch::Target>,
    player_look:Option<Vec3>, jukebox_pos:Option<Vec3>,
    ground_items:&mut Vec<crate::drops::DroppedItem>,
    player_water:crate::golfinho::PlayerWater,player_wears_gold:bool,
    plate_contact:impl FnMut(&Mob),
)->Option<MobOutcome>{
    if !scope.owns(world) || mobs.iter().any(|m| m.escambando()&&m.infernal.escrow.is_none()
        || m.infernal.escrow.is_some_and(|e|!scope.accepts(e))){
        return None;
    }
    Some(update_mobs_full_impl(mobs,world,player_pos,player_targetable,sun_elevation,dt,
        precipitating,held_food,witch_target,player_look,jukebox_pos,ground_items,player_water,
        player_wears_gold,Some(scope),#[cfg(feature="qa-goat-ordinary-horn")] None,plate_contact))
}

/// App-only ordinary retained goat context; no selected scene capability.
#[cfg(feature="qa-goat-ordinary-horn")]
pub(crate) struct OrdinaryGoatHornScope<'a>{
    pub items:&'a ItemRegistry,
    pub active:&'a dyn Fn(IVec3)->bool,
}
#[allow(clippy::too_many_arguments)]
pub(crate) fn update_mobs_app(
    mobs:&mut Vec<Mob>, world:&World, player_pos:Vec3, player_targetable:bool,
    sun_elevation:f32, dt:f32, precipitating:bool, held_food:Option<ItemId>,
    witch_target:Option<crate::witch::Target>,
    player_look:Option<Vec3>, jukebox_pos:Option<Vec3>,
    ground_items:&mut Vec<crate::drops::DroppedItem>,
    player_water:crate::golfinho::PlayerWater,player_wears_gold:bool,
    #[cfg(feature="qa-goat-ordinary-horn")] goat_scope:Option<OrdinaryGoatHornScope<'_>>,
    plate_contact:impl FnMut(&Mob),
)->MobOutcome{
    update_mobs_full_impl(mobs,world,player_pos,player_targetable,sun_elevation,dt,
        precipitating,held_food,witch_target,player_look,jukebox_pos,ground_items,player_water,
        player_wears_gold,#[cfg(feature="qa-barter-escrow")] None,#[cfg(feature="qa-goat-ordinary-horn")] goat_scope,plate_contact)
}

fn update_mobs_full_impl(
    mobs:&mut Vec<Mob>, world:&World, player_pos:Vec3, player_targetable:bool,
    sun_elevation:f32, dt:f32, precipitating:bool, held_food:Option<ItemId>,
    witch_target:Option<crate::witch::Target>,
    player_look:Option<Vec3>,
    jukebox_pos:Option<Vec3>,
    ground_items:&mut Vec<crate::drops::DroppedItem>,
    player_water:crate::golfinho::PlayerWater,
    player_wears_gold:bool,
    #[cfg(feature="qa-barter-escrow")] barter_scope:Option<&crate::fauna_infernal::BarterQa>,
    #[cfg(feature="qa-goat-ordinary-horn")] goat_scope:Option<OrdinaryGoatHornScope<'_>>,
    mut plate_contact:impl FnMut(&Mob),
)->MobOutcome{
    let dt = dt.min(0.05);
    #[cfg(feature="qa-endermite-native")]
    let resident_mite=mobs.iter().find(|m|m.kind==MobKind::Endermite&&m.health>0.&&world.is_resident(m.pos.block_pos())).map(|m|(m.id,m.pos));
    let held_food = held_food.filter(|&item| {
        crate::breeding::is_livestock_food(item)
            && player_pos.x.is_finite() && player_pos.y.is_finite() && player_pos.z.is_finite()
            && world.is_resident(player_pos.block_pos())
    });
    let mut outcome = MobOutcome::default();
    let is_day = sun_elevation > 0.02;
    // Retrato do passo para IA que olha os outros (fuga, golem, zumbi):
    // posições/ids copiados antes do retain_mut, sem varrer o mundo.
    let hostiles: Vec<_> = mobs
        .iter()
        .filter(|m| m.def().hostile || (m.def().neutral && m.aggro_timer > 0.0))
        .map(|m|{
            #[cfg(feature="qa-golem-created-live")]
            { (m.id,m.pos,m.kind) }
            #[cfg(not(feature="qa-golem-created-live"))]
            { (m.id,m.pos) }
        })
        .collect();
    let vex_alive = mobs.iter().filter(|m| m.kind == MobKind::Vex && m.health > 0.0).count();
    // Retrato p/ a fauna infernal (zoglin ataca tudo, piglin
    // foge de zoglin e caça hoglin, filhotes seguem adultos).
    // Só monta se houver algum deles vivo.
    let fauna_snapshot:Vec<(u64,MobKind,Vec3,bool)>=
        if mobs.iter().any(|m|m.kind.is_fauna_infernal()&&m.health>0.){
            mobs.iter().filter(|m|m.health>0.)
                .map(|m|(m.id,m.kind,m.pos,m.is_juvenile())).collect()
        }else{Vec::new()};
    let villagers: Vec<(u64, Vec3)> = mobs
        .iter()
        .filter(|m| m.kind == MobKind::Villager)
        .map(|m| (m.id, m.pos))
        .collect();
    // Alvos da vila p/ invasor de onda: aldeoes e o golem
    // defensor (cerco.rs); zumbi segue mirando so aldeao.
    let village_targets: Vec<(u64, Vec3)> = mobs
        .iter()
        .filter(|m| matches!(m.kind, MobKind::Villager | MobKind::Golem) && m.health > 0.0)
        .map(|m| (m.id, m.pos))
        .collect();
    // Retrato das presas aquáticas p/ o axolote caçar sem
    // emprestar a lista inteira dentro do retain_mut.
    let prey: Vec<(u64, Vec3, MobKind, f32)> = mobs
        .iter()
        .filter(|m| crate::mobs_restantes::axolotl_prey(m.kind) && m.health > 0.0)
        .map(|m| (m.id, m.pos, m.kind, m.health))
        .collect();
    // Retrato p/ a raposa: presas (galinha/coelho) e predadores
    // dos quais fugir (lobo e urso polar). Só monta se houver
    // raposa viva (custo zero no resto do jogo).
    let (fox_prey,fox_wolves):(Vec<(u64,Vec3)>,Vec<Vec3>)=
        if mobs.iter().any(|m|m.kind==MobKind::Fox&&m.health>0.){
            (mobs.iter()
                .filter(|m|crate::raposa::eh_presa(m.kind)&&m.health>0.)
                .map(|m|(m.id,m.pos)).collect(),
             mobs.iter()
                .filter(|m|matches!(m.kind,MobKind::Wolf|MobKind::PolarBear)
                    &&m.health>0.)
                .map(|m|m.pos).collect())
        }else{(Vec::new(),Vec::new())};
    // Retrato p/ o urso polar: filhotes (defesa), adultos
    // (filhote segue), raposas (caça) e posições p/ resolver o
    // agressor mob. Só monta se houver urso vivo.
    let (bear_cubs,bear_adults,bear_foxes,bear_positions):
        (Vec<(Vec3,Option<u64>,f32)>,Vec<Vec3>,Vec<(u64,Vec3)>,Vec<(u64,Vec3)>)=
        if mobs.iter().any(|m|m.kind==MobKind::PolarBear&&m.health>0.){
            (mobs.iter()
                .filter(|m|m.kind==MobKind::PolarBear&&m.is_juvenile()&&m.health>0.)
                .map(|m|(m.pos,m.bear_anger_mob,m.aggro_timer)).collect(),
             mobs.iter()
                .filter(|m|m.kind==MobKind::PolarBear&&!m.is_juvenile()&&m.health>0.)
                .map(|m|m.pos).collect(),
             mobs.iter()
                .filter(|m|crate::urso::eh_presa(m.kind)&&m.health>0.)
                .map(|m|(m.id,m.pos)).collect(),
             mobs.iter().filter(|m|m.health>0.).map(|m|(m.id,m.pos)).collect())
        }else{(Vec::new(),Vec::new(),Vec::new(),Vec::new())};
    // Posições p/ o panda resolver o agressor mob.
    let panda_positions:Vec<(u64,Vec3)>=
        if mobs.iter().any(|m|m.kind==MobKind::Panda&&m.health>0.){
            mobs.iter().filter(|m|m.health>0.).map(|m|(m.id,m.pos)).collect()
        }else{Vec::new()};
    // Retrato do grupo de golfinhos + revide coletivo: quem feriu
    // um deles apanha do grupo inteiro num raio clássico.
    let pod: Vec<(u64, Vec3)> = mobs
        .iter()
        .filter(|m| m.kind == MobKind::Dolphin && m.health > 0.0)
        .map(|m| (m.id, m.pos))
        .collect();
    if !pod.is_empty() {
        let angry: Vec<(Vec3, Option<u64>, f32)> = mobs
            .iter()
            .filter(|m| m.kind == MobKind::Dolphin && m.health > 0.0 && m.aggro_timer > 0.0)
            .map(|m| (m.pos, m.dolphin_anger_mob, m.aggro_timer))
            .collect();
        if !angry.is_empty() {
            for mob in mobs.iter_mut() {
                if mob.kind != MobKind::Dolphin || mob.health <= 0.0 {
                    continue;
                }
                for &(at, anger_mob, timer) in &angry {
                    if (mob.pos - at).length() <= crate::golfinho::POD_ALERT_RADIUS
                        && timer > mob.aggro_timer
                    {
                        mob.aggro_timer = timer;
                        mob.dolphin_anger_mob = anger_mob;
                        mob.dolphin_guide = None;
                        mob.dolphin_return = false;
                    }
                }
            }
        }
    }
    // Posições p/ resolver o agressor mob de cada golfinho bravo.
    let mob_positions: Vec<(u64, Vec3)> = if pod.is_empty() {
        Vec::new()
    } else {
        mobs.iter().filter(|m| m.health > 0.0).map(|m| (m.id, m.pos)).collect()
    };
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
    #[cfg(feature="qa-barter-escrow")]
    let mut barter_refunds=Vec::new();
    mobs.retain_mut(|mob| {
        #[cfg(feature="qa-endermite-native")]
        if mob.kind==MobKind::Endermite && mob.health>0.{
            if !world.is_resident(mob.pos.block_pos()){return true;}
            if mob.endermite_lifetime.advance(dt){return false;} // expiry without a death/loot event
        }
        #[cfg(feature="qa-barter-escrow")]
        if let Some(escrow)=mob.infernal.escrow {
            if !barter_scope.is_some_and(|scope|scope.owns(world)&&scope.accepts(escrow)){
                return true; // wrong/unscoped simulation never exports the escrow
            }
            if mob.infernal.troca_left<=0. || mob.health<=0. {
                if let Some(refund)=mob.take_barter_escrow(){barter_refunds.push(refund);}
            }
        }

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
        // Brilho da flecha espectral apaga em qualquer mob
        // (a fauna infernal também decrementa no tick dela;
        // aqui é o caminho genérico, sem dobrar: o ramo dela
        // retorna antes de chegar aqui? não — este ponto é
        // anterior ao ramo, então só os demais decrementam).
        if !mob.kind.is_fauna_infernal(){
            mob.infernal.brilho_left=(mob.infernal.brilho_left-dt).max(0.);
        }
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
            #[cfg(feature="qa-barter-escrow")]
            if let Some(refund)=mob.take_barter_escrow(){barter_refunds.push(refund);}

            // Allay morto devolve item dado/coletado ao chão
            // (o fantasma do loot só sorteia XP; ver casca).
            if mob.kind==MobKind::Allay{
                for stack in [mob.allay_given.take(),mob.allay_carry.take()]
                    .into_iter().flatten(){
                    let mut drop=crate::drops::DroppedItem::new(
                        stack,mob.pos+Vec3::new(0.,0.4,0.),Vec3::new(0.,1.6,0.));
                    drop.pickup_delay=0.;
                    ground_items.push(drop);
                }
            }
            // Panda morto larga a comida da boca no chão.
            if mob.kind==MobKind::Panda{
                if let Some(held)=mob.panda_held.take(){
                    let mut drop=crate::drops::DroppedItem::new(
                        held,mob.pos+Vec3::new(0.,0.4,0.),Vec3::new(0.,1.6,0.));
                    drop.pickup_delay=0.;
                    ground_items.push(drop);
                }
            }
            // Raposa morta larga o item da boca no chão.
            if mob.kind==MobKind::Fox{
                if let Some(held)=mob.fox_held.take(){
                    let mut drop=crate::drops::DroppedItem::new(
                        held,mob.pos+Vec3::new(0.,0.4,0.),Vec3::new(0.,1.6,0.));
                    drop.pickup_delay=0.;
                    ground_items.push(drop);
                }
            }
            outcome.deaths.push(MorteMob{#[cfg(feature="qa-skeleton-trap-credit")] trap_loot:mob.selected_trap_death_receipt(),
                leashed:mob.leash.is_some(),
                slime:mob.slime_death_receipt(),                pig_saddled:mob.pig_saddled(),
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

        #[cfg(feature="qa-goat-native-ram-app")]
        if mob.kind==MobKind::Goat&&mob.goat_native_owned{
            plate_contact(mob);return true; // completed native tick owns motion
        }
        // Selected parrot avoids generic ground AI, but keeps real effects,
        // hurt timer and ordinary death receipts above.
        #[cfg(feature="qa-parrot-body")]
        if mob.kind==MobKind::Parrot{return true;}
        #[cfg(feature="qa-ocelot-body")]
        if mob.kind==MobKind::Ocelot{return true;} // no generic cat AI or natural registration
        #[cfg(feature="qa-bat-native")]
        if mob.kind==MobKind::Bat{
            crate::bat_native::step(mob,world,player_pos,player_targetable,dt);
            return true; // ambient: no gravity, pressure plates or food AI
        }
        if mob.pig_controlled&&matches!(mob.kind,MobKind::Pig|MobKind::Camel|MobKind::Strider){
            plate_contact(mob);return true; // motion/seat already serviced once by App
        }
        let to_player = player_pos - mob.pos;
        let dist_player = to_player.length();
        #[cfg(feature="qa-skeleton-trap-links")] if mob.trap_rider&&(dist_player>80.||!world.is_resident(mob.pos.block_pos())){return true;}
        #[cfg(feature="qa-endermite-ordinary")]
        if mob.kind==MobKind::Endermite&&mob.endermite_lifetime.name.is_some()&&dist_player>80.{return true;}

        #[cfg(feature="qa-endermite-native")]
        let endermite_target=if mob.kind==MobKind::Enderman&&mob.aggro_timer<=0.{
            resident_mite.map(|(id,p)|(id,p,(p-mob.pos).length())).filter(|(_,p,d)|*d<=32.
                &&voxel_los(world,mob.pos+Vec3::new(0.,1.5,0.),*p+Vec3::new(0.,0.15,0.)))
        }else{None};
        #[cfg(not(feature="qa-endermite-native"))] let endermite_target:Option<(u64,Vec3,f32)>=None;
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
        #[cfg(feature="qa-aldeia")]
        if mob.kind==MobKind::Zombie && mob.villager.is_some()
            && (dist_player>80. || !world.is_resident(mob.pos.block_pos())) { return true; }
        if (mob.leash.is_some()||mob.farm_kept||mob.kind.is_squid()||mob.kind.is_guardian()||mob.kind.is_illager()||matches!(mob.kind,MobKind::Wolf|MobKind::Armadillo|MobKind::Drowned|MobKind::ZombieVillager|MobKind::Camel|MobKind::Sniffer|MobKind::Creaking|MobKind::Allay|MobKind::Axolotl|MobKind::Turtle)) && !world.is_resident(mob.pos.block_pos()) {
            return true; // o curral não some quando seu chunk sai do streaming
        }
        if mob.kind.is_village_mob() || mob.leash.is_some() || mob.farm_kept || mob.kind.is_squid() || mob.kind.is_guardian() || mob.kind.is_illager() || matches!(mob.kind,MobKind::Wolf|MobKind::Armadillo|MobKind::Drowned|MobKind::ZombieVillager|MobKind::Camel|MobKind::Sniffer|MobKind::Creaking|MobKind::Allay|MobKind::Axolotl|MobKind::Turtle) {
            if dist_player > 80.0 {
                return true; // longe: congela, mas não some
            }
        } else if dist_player > DESPAWN_DIST && !mob.kind.is_squid(){
            #[cfg(feature="qa-barter-escrow")]
            if let Some(refund)=mob.take_barter_escrow(){barter_refunds.push(refund);}
            return false; // longe demais: despawn sem loot
        }

        if mob.kind.is_squid(){
            if mob.squid_ink_pending{
                outcome.squid_ink.push((mob.pos,mob.kind==MobKind::GlowSquid));
                mob.squid_ink_pending=false;
            }
            if !world.is_resident(mob.pos.block_pos()){return true;}
            // Lula amarrada: a corda puxa/rompe igual, empurrando
            // a velocidade depois do nado proprio.
            let squid_leash = mob.leash.map(|anchor| {
                let anchor_pos = match anchor {
                    crate::vela_corda::LeashAnchor::Player => player_pos + Vec3::new(0.0, 0.9, 0.0),
                    crate::vela_corda::LeashAnchor::Fence(at) =>
                        Vec3::new(at.x as f32 + 0.5, at.y as f32 + 0.75, at.z as f32 + 0.5),
                };
                crate::vela_corda::leash_pull(mob.pos, anchor_pos)
            });
            mob.tick_squid(world,dt);
            match squid_leash {
                Some(crate::vela_corda::LeashPull::Break) => {
                    mob.leash = None;
                    outcome.leash_breaks.push(mob.pos);
                }
                Some(crate::vela_corda::LeashPull::Pull { dir, speed_scale }) => {
                    mob.vel = mob.vel + dir * (1.6 * speed_scale);
                }
                _ => {}
            }
            if mob.health<=0.{
                outcome.deaths.push(MorteMob{#[cfg(feature="qa-skeleton-trap-credit")] trap_loot:mob.selected_trap_death_receipt(),leashed:mob.leash.is_some(),slime:None,pig_saddled:mob.pig_saddled(),juvenile:false,wool_color:mob.wool_color(),sheared:false,id:mob.id,eco_id:None,kind:mob.kind,pos:mob.pos});
                return false;
            }
            return true;
        }
        if mob.kind.is_guardian(){
            if !world.is_resident(mob.pos.block_pos()){return true;}
            mob.tick_guardian(world,dt,player_pos,player_targetable,&mut outcome);
            if mob.health<=0.{
                outcome.deaths.push(MorteMob{#[cfg(feature="qa-skeleton-trap-credit")] trap_loot:mob.selected_trap_death_receipt(),leashed:mob.leash.is_some(),slime:None,pig_saddled:mob.pig_saddled(),juvenile:false,wool_color:mob.wool_color(),sheared:false,id:mob.id,eco_id:None,kind:mob.kind,pos:mob.pos});
                return false;
            }
            return true;
        }
        if mob.kind==MobKind::ZombieVillager{
            mob.tick_cure(dt);
        }
        if mob.kind==MobKind::Drowned
            && crate::block::is_water(world.get_block((mob.pos+Vec3::new(0.,0.9,0.)).block_pos())){
            if !world.is_resident(mob.pos.block_pos()){return true;}
            mob.tick_drowned(world,dt,player_pos,player_targetable,&mut outcome);
            if mob.health<=0.{
                outcome.deaths.push(MorteMob{#[cfg(feature="qa-skeleton-trap-credit")] trap_loot:mob.selected_trap_death_receipt(),leashed:mob.leash.is_some(),slime:None,pig_saddled:mob.pig_saddled(),juvenile:false,wool_color:mob.wool_color(),sheared:false,id:mob.id,eco_id:None,kind:mob.kind,pos:mob.pos});
                return false;
            }
            return true;
        }
        if mob.kind==MobKind::Vex{
            if !world.is_resident(mob.pos.block_pos()){return true;}
            mob.tick_vex(world,dt,player_pos,player_targetable,&mut outcome);
            if mob.health<=0.{
                outcome.deaths.push(MorteMob{#[cfg(feature="qa-skeleton-trap-credit")] trap_loot:mob.selected_trap_death_receipt(),leashed:mob.leash.is_some(),slime:None,pig_saddled:mob.pig_saddled(),juvenile:false,wool_color:mob.wool_color(),sheared:false,id:mob.id,eco_id:None,kind:mob.kind,pos:mob.pos});
                return false;
            }
            return true;
        }
        if mob.kind==MobKind::Allay{
            if !world.is_resident(mob.pos.block_pos()){return true;}
            mob.tick_allay(world,dt,player_pos,jukebox_pos,ground_items);
            plate_contact(mob);
            return true;
        }
        if mob.kind==MobKind::Axolotl{
            if !world.is_resident(mob.pos.block_pos()){return true;}
            mob.tick_axolotl(world,dt,player_pos,&prey,&mut outcome);
            if mob.health<=0.{
                outcome.deaths.push(MorteMob{#[cfg(feature="qa-skeleton-trap-credit")] trap_loot:mob.selected_trap_death_receipt(),leashed:mob.leash.is_some(),slime:None,pig_saddled:false,juvenile:false,wool_color:mob.wool_color(),sheared:false,id:mob.id,eco_id:None,kind:mob.kind,pos:mob.pos});
                return false;
            }
            plate_contact(mob);
            return true;
        }
        if mob.kind==MobKind::Turtle{
            if !world.is_resident(mob.pos.block_pos()){return true;}
            mob.tick_turtle(world,dt,player_pos,courtship,follow_food,&mut outcome);
            if mob.health<=0.{
                outcome.deaths.push(MorteMob{#[cfg(feature="qa-skeleton-trap-credit")] trap_loot:mob.selected_trap_death_receipt(),leashed:mob.leash.is_some(),slime:None,pig_saddled:false,juvenile:mob.is_juvenile(),wool_color:mob.wool_color(),sheared:false,id:mob.id,eco_id:None,kind:mob.kind,pos:mob.pos});
                return false;
            }
            plate_contact(mob);
            return true;
        }
        if mob.kind==MobKind::Dolphin{
            if !world.is_resident(mob.pos.block_pos()){return true;}
            let anger_pos=mob.dolphin_anger_mob.and_then(|id|
                mob_positions.iter().find(|(mid,_)|*mid==id).map(|(_,pos)|*pos));
            if mob.dolphin_anger_mob.is_some()&&anger_pos.is_none(){
                // Agressor sumiu/morreu: a raiva acaba.
                mob.dolphin_anger_mob=None;mob.aggro_timer=0.;
            }
            mob.tick_dolphin(world,dt,player_pos,player_targetable,
                player_water,precipitating,&pod,anger_pos,&mut outcome);
            if mob.health<=0.{
                outcome.deaths.push(MorteMob{#[cfg(feature="qa-skeleton-trap-credit")] trap_loot:mob.selected_trap_death_receipt(),leashed:mob.leash.is_some(),slime:None,pig_saddled:false,juvenile:mob.is_juvenile(),wool_color:mob.wool_color(),sheared:false,id:mob.id,eco_id:None,kind:mob.kind,pos:mob.pos});
                return false;
            }
            plate_contact(mob);
            return true;
        }
        if mob.kind==MobKind::Fox{
            if !world.is_resident(mob.pos.block_pos()){return true;}
            mob.tick_fox(world,dt,player_pos,player_targetable,is_day,
                courtship,follow_food,&fox_prey,&fox_wolves,
                ground_items,&mut outcome);
            if mob.health<=0.{
                outcome.deaths.push(MorteMob{#[cfg(feature="qa-skeleton-trap-credit")] trap_loot:mob.selected_trap_death_receipt(),leashed:mob.leash.is_some(),slime:None,pig_saddled:false,juvenile:mob.is_juvenile(),wool_color:mob.wool_color(),sheared:false,id:mob.id,eco_id:None,kind:mob.kind,pos:mob.pos});
                return false;
            }
            plate_contact(mob);
            return true;
        }
        if mob.kind==MobKind::PolarBear{
            if !world.is_resident(mob.pos.block_pos()){return true;}
            mob.tick_bear(world,dt,player_pos,player_targetable,
                &bear_cubs,&bear_adults,&bear_foxes,&bear_positions,
                &mut outcome);
            if mob.health<=0.{
                outcome.deaths.push(MorteMob{#[cfg(feature="qa-skeleton-trap-credit")] trap_loot:mob.selected_trap_death_receipt(),leashed:mob.leash.is_some(),slime:None,pig_saddled:false,juvenile:mob.is_juvenile(),wool_color:mob.wool_color(),sheared:false,id:mob.id,eco_id:None,kind:mob.kind,pos:mob.pos});
                return false;
            }
            plate_contact(mob);
            return true;
        }
        if mob.kind==MobKind::Panda{
            if !world.is_resident(mob.pos.block_pos()){return true;}
            mob.tick_panda(world,dt,player_pos,player_targetable,
                courtship,follow_food,&panda_positions,
                ground_items,&mut outcome);
            if mob.health<=0.{
                outcome.deaths.push(MorteMob{#[cfg(feature="qa-skeleton-trap-credit")] trap_loot:mob.selected_trap_death_receipt(),leashed:mob.leash.is_some(),slime:None,pig_saddled:false,juvenile:mob.is_juvenile(),wool_color:mob.wool_color(),sheared:false,id:mob.id,eco_id:None,kind:mob.kind,pos:mob.pos});
                return false;
            }
            plate_contact(mob);
            return true;
        }
        if mob.kind.is_fauna_infernal(){
            if !world.is_resident(mob.pos.block_pos()){return true;}
            mob.tick_fauna_infernal(world,dt,player_pos,player_targetable,
                player_wears_gold,&fauna_snapshot,courtship,follow_food,
                ground_items,#[cfg(feature="qa-barter-escrow")] barter_scope,
                #[cfg(feature="qa-barter-escrow")] &mut barter_refunds,&mut outcome);
            if mob.health<=0.{
                #[cfg(feature="qa-barter-escrow")]
                if let Some(refund)=mob.take_barter_escrow(){barter_refunds.push(refund);}

                outcome.deaths.push(MorteMob{#[cfg(feature="qa-skeleton-trap-credit")] trap_loot:mob.selected_trap_death_receipt(),leashed:mob.leash.is_some(),slime:None,pig_saddled:false,juvenile:mob.is_juvenile(),wool_color:mob.wool_color(),sheared:false,id:mob.id,eco_id:None,kind:mob.kind,pos:mob.pos});
                return false;
            }
            plate_contact(mob);
            return true;
        }
        if mob.kind==MobKind::Evoker{
            mob.tick_fangs(dt,player_pos,player_targetable,&village_targets,&mut outcome);
        }
        #[cfg(feature="qa-creeper-tick-app")] let clocked_creeper=mob.native_creeper_entity_attached();
        #[cfg(not(feature="qa-creeper-tick-app"))] let clocked_creeper=false;
        if mob.kind == MobKind::Creeper && !clocked_creeper {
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
        let legacy_sun = def.burns_in_day;
        #[cfg(feature="qa-skeleton-trap-sun")] let legacy_sun=legacy_sun&&!(mob.trap_rider&&mob.trap_equipment.is_some());
        if legacy_sun && sun_elevation > 0.08 && !raining_here {
            let head = (mob.pos + Vec3::new(0.0, def.height, 0.0)).block_pos();
            if world.get_light(head).0 >= 15 {
                mob.burn_timer += dt;
                if mob.burn_timer >= 1.0 {
                    mob.burn_timer = 0.0;
                    mob.health -= 1.0;
                    mob.hurt_timer = 0.35;
                    if mob.health <= 0.0 {
                        outcome.deaths.push(MorteMob{#[cfg(feature="qa-skeleton-trap-credit")] trap_loot:mob.selected_trap_death_receipt(),
                            leashed:mob.leash.is_some(),
                            slime:mob.slime_death_receipt(),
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
            .filter(|h| {
                #[cfg(feature="qa-golem-created-live")]
                if let Some(origin)=mob.golem_live_origin{
                    use crate::golem_creation_plan::{self,TargetGate,TargetType};
                    if h.2==MobKind::Creeper&&golem_creation_plan::target_gate(origin,TargetType::Creeper)==TargetGate::Excluded{return false;}
                }
                h.0 != mob.id
            })
            .map(|h| (h.0,h.1,(h.1-mob.pos).length()))
            .min_by(|a, b| a.2.total_cmp(&b.2));

        let mut wish = Vec3::ZERO;
        let mut speed_scale = 1.0f32;
        // Alvo de golpe mob→mob decidido neste passo.
        let mut strike: Option<(u64, Vec3)> = None;
        let mut graze_probe = false;

        // Corda: puxa a partir de ~6 blocos da ancora, rompe a ~10
        // (dropa a trela) ou se a cerca sumiu. Dentro do alcance a
        // IA normal manda; lobo sentado continua sentado.
        let leash_pull = mob.leash.and_then(|anchor| {
            if mob.wolf_sitting() { return None; }
            let anchor_pos = match anchor {
                crate::vela_corda::LeashAnchor::Player => player_pos + Vec3::new(0.0, 0.9, 0.0),
                crate::vela_corda::LeashAnchor::Fence(at) => {
                    if world.get_block(at) != crate::block::OAK_FENCE {
                        return Some(crate::vela_corda::LeashPull::Break);
                    }
                    Vec3::new(at.x as f32 + 0.5, at.y as f32 + 0.75, at.z as f32 + 0.5)
                }
            };
            match crate::vela_corda::leash_pull(mob.pos, anchor_pos) {
                crate::vela_corda::LeashPull::Free => None,
                pull => Some(pull),
            }
        });
        if mob.armadillo_rolled(){mob.state=MobState::Idle;mob.vel.x=0.;mob.vel.z=0.;}
        else if let Some(pull) = leash_pull {
            match pull {
                crate::vela_corda::LeashPull::Break => {
                    mob.leash = None;
                    outcome.leash_breaks.push(mob.pos);
                }
                crate::vela_corda::LeashPull::Pull { dir, speed_scale: scale } => {
                    mob.state = MobState::FollowOwner;
                    wish = dir;
                    speed_scale = scale;
                    if dir.length() > 0.001 { mob.yaw = (-dir.x).atan2(-dir.z); }
                }
                crate::vela_corda::LeashPull::Free => {}
            }
        }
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
                    #[cfg(feature="visual-golem-astra")]
                    let ready = {
                        mob.throw_ready = if dist<=def.attack_range && mob.attack_cooldown<=0.14 {
                            (mob.throw_ready + dt / 0.14).min(1.)
                        }else{0.};
                        mob.throw_ready>=1.
                    };
                    #[cfg(not(feature="visual-golem-astra"))]
                    let ready=true;
                    if ready && dist <= def.attack_range && mob.attack_cooldown <= 0.0 {
                        #[cfg(feature="visual-golem-astra")]
                        {mob.throw_ready=0.;}
                        mob.attack_cooldown = def.attack_cooldown_secs;
                        strike = Some((id, dir));
                    }
                }
                None => {
                    #[cfg(feature="visual-golem-astra")]
                    {mob.throw_ready=0.;}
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
        } else if mob.kind == MobKind::Camel {
            // Senta por um tempo, levanta e passeia (o clássico senta
            // sozinho quando ocioso); apanhar/montar levanta na hora.
            mob.think_timer -= dt;
            if mob.think_timer <= 0.0 {
                if mob.camel_sitting {
                    mob.camel_sitting = false;
                    mob.think_timer = 6.0 + mob.rand_f32() * 10.0;
                    mob.state = MobState::Wander;
                    let a = mob.rand_f32() * std::f32::consts::TAU;
                    mob.wander_dir = Vec3::new(a.cos(), 0.0, a.sin());
                } else if mob.rand_f32() < 0.45 {
                    mob.camel_sitting = true;
                    mob.think_timer = 5.0 + mob.rand_f32() * 9.0;
                    mob.state = MobState::Idle;
                } else {
                    mob.think_timer = 2.5 + mob.rand_f32() * 4.0;
                    mob.state = MobState::Wander;
                    let a = mob.rand_f32() * std::f32::consts::TAU;
                    mob.wander_dir = Vec3::new(a.cos(), 0.0, a.sin());
                }
            }
            if mob.camel_sitting {
                mob.state = MobState::Idle;
                mob.vel.x = 0.0;
                mob.vel.z = 0.0;
            } else if mob.state == MobState::Wander {
                wish = mob.wander_dir;
                speed_scale = 0.7;
            }
        } else if mob.kind == MobKind::Sniffer {
            // Fareja e escava sementes antigas sobre solo mole; fora
            // dele só passeia. Filhote não escava.
            if mob.sniff_left > 0.0 {
                mob.state = MobState::Graze;
                mob.vel.x = 0.0;
                mob.vel.z = 0.0;
                mob.sniff_left -= dt;
                if mob.sniff_left <= 0.0 {
                    let roll = mob.next_rand();
                    outcome.dig_drops.push((
                        mob.pos + Vec3::new(0.0, 0.4, 0.0),
                        crate::mobs_novos::dug_seed(roll),
                    ));
                    let span = crate::mobs_novos::SNIFFER_DIG_MAX_SECS
                        - crate::mobs_novos::SNIFFER_DIG_MIN_SECS;
                    mob.sniff_cooldown =
                        crate::mobs_novos::SNIFFER_DIG_MIN_SECS + mob.rand_f32() * span;
                }
            } else {
                mob.sniff_cooldown -= dt;
                let feet = mob.pos.block_pos();
                let below = world.get_block(IVec3::new(feet.x, feet.y - 1, feet.z));
                if mob.sniff_cooldown <= 0.0
                    && !mob.is_juvenile()
                    && crate::mobs_novos::diggable_soil(below)
                {
                    mob.sniff_left = crate::mobs_novos::SNIFFER_SNIFF_SECS;
                    mob.state = MobState::Graze;
                } else {
                    mob.think_timer -= dt;
                    if mob.think_timer <= 0.0 {
                        mob.think_timer = 2.0 + mob.rand_f32() * 3.5;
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
                        speed_scale = 0.8;
                    }
                }
            }
        } else if mob.kind == MobKind::Creaking {
            // Sem coração (ou coração quebrado) ele se desfaz; de dia
            // some até a próxima noite. Sob o olhar do jogador,
            // congela; sem ser olhado, caça.
            let heart_ok = mob.creaking_heart.is_some_and(|heart| {
                world.get_block(heart) == crate::mobs_novos::CREAKING_HEART
            });
            if !heart_ok || is_day {
                mob.health = 0.0;
                outcome.deaths.push(MorteMob{#[cfg(feature="qa-skeleton-trap-credit")] trap_loot:mob.selected_trap_death_receipt(),
                    leashed: mob.leash.is_some(),
                    slime: None,
                    pig_saddled: false,
                    juvenile: false,
                    sheared: false,
                    wool_color: mob.wool_color(),
                    id: mob.id,
                    eco_id: mob.eco_id,
                    kind: mob.kind,
                    pos: mob.pos,
                });
                return false;
            }
            let eye = player_pos + Vec3::new(0.0, 1.62, 0.0);
            let observed = player_targetable
                && player_look.is_some_and(|look| {
                    crate::mobs_novos::creaking_observed(eye, look, mob.pos)
                        && voxel_los(
                            world,
                            eye,
                            mob.pos + Vec3::new(0.0, 1.4, 0.0),
                        )
                });
            if mob.creaking_resin_pending {
                mob.creaking_resin_pending = false;
                if let Some(heart) = mob.creaking_heart {
                    if !outcome.resin_hearts.contains(&heart) {
                        outcome.resin_hearts.push(heart);
                    }
                }
            }
            mob.creaking_observed = observed;
            if observed {
                mob.state = MobState::Idle;
                mob.vel.x = 0.0;
                mob.vel.z = 0.0;
            } else {
                mob.state = MobState::Chase;
                let heart = mob.creaking_heart.unwrap();
                let heart_pos = block_center(heart);
                let from_heart = (mob.pos - heart_pos).length();
                if player_targetable
                    && dist_player <= def.aggro_range
                    && from_heart <= crate::mobs_novos::CREAKING_LEASH
                {
                    let (dir, _) = toward(mob.pos, player_pos);
                    wish = dir;
                } else if from_heart > 8.0 {
                    let (dir, _) = toward(mob.pos, heart_pos);
                    wish = dir;
                }
            }
        } else if mob.kind == MobKind::Goat {
            // Cabra: passeia/pasta e pula alto; de tempos em
            // tempos abaixa a cabeça e investe no jogador. Bater
            // a investida em bloco sólido pode arrancar o chifre
            // (tratado depois da física, com hit_wall).
            use crate::mobs_restantes as mr;
            #[cfg(feature="qa-spawn-egg-goat-native")] let source_goat=mob.goat_source_traits.is_some();
            #[cfg(not(feature="qa-spawn-egg-goat-native"))] let source_goat=false;
            if !source_goat{mob.goat_ram_cooldown=(mob.goat_ram_cooldown-dt).max(0.);}
            let reset_cooldown=|mob:&mut Mob|mob.reset_goat_ram_cooldown();
            if mob.goat_ram_left>0.{
                mob.state=MobState::Chase;
                mob.goat_ram_left=(mob.goat_ram_left-dt).max(0.);
                wish=mob.goat_ram_dir;
                speed_scale=mr::GOAT_RAM_SPEED/def.speed;
                if player_targetable&&!mob.goat_ram_hit&&dist_player<1.35{
                    mob.goat_ram_hit=true;
                    mob.goat_ram_left=0.;
                    reset_cooldown(mob);
                    let kb=if mob.goat_screaming{17.}else{13.};
                    outcome.add_player_strike(PlayerStrike {
                        #[cfg(feature="qa-player-contact-app")] identified_zombie:None,
                        source:mob.pos,damage:def.damage,
                        knockback:mob.goat_ram_dir*kb+Vec3::new(0.,3.5,0.),
                        wither_secs:0.,husk_unarmed:false,cave_spider_bite:false,
                    });
                }else if mob.goat_ram_left<=0.{
                    reset_cooldown(mob);
                }
            }else if mob.goat_prepare>0.{
                mob.state=MobState::Graze;
                mob.vel.x=0.;mob.vel.z=0.;
                let (dir,_)=toward(mob.pos,player_pos);
                mob.yaw=(-dir.x).atan2(-dir.z);
                mob.goat_prepare-=dt;
                if mob.goat_prepare<=0.{
                    mob.goat_ram_dir=dir;
                    mob.goat_ram_left=1.4;
                    mob.goat_ram_hit=false;
                }
            }else if mob.goat_ram_cooldown<=0.&&player_targetable
                &&!mob.is_juvenile()
                &&(4.0..=mr::GOAT_RAM_RANGE).contains(&dist_player)
                &&(to_player.y).abs()<3.
                &&voxel_los(world,mob.pos+Vec3::new(0.,1.,0.),
                    player_pos+Vec3::new(0.,0.9,0.)){
                mob.goat_prepare=mr::GOAT_RAM_PREPARE_SECS;
                mob.state=MobState::Graze;
            }else{
                mob.think_timer-=dt;
                if mob.think_timer<=0.{
                    mob.think_timer=2.+mob.rand_f32()*3.5;
                    let roll=mob.rand_f32();
                    if roll<0.55{
                        mob.state=MobState::Wander;
                        let a=mob.rand_f32()*std::f32::consts::TAU;
                        mob.wander_dir=Vec3::new(a.cos(),0.,a.sin());
                        // Salto longo de montanha (sem dano de
                        // queda neste motor, como os demais mobs).
                        if mob.rand_f32()<0.35&&mob.vel.y.abs()<0.5{
                            mob.vel.y=10.5;
                        }
                    }else if roll<0.8{
                        mob.state=MobState::Graze;
                    }else{
                        mob.state=MobState::Idle;
                    }
                }
                if mob.state==MobState::Wander{
                    wish=mob.wander_dir;
                    speed_scale=0.85;
                }
            }
        } else {
            // Mob comum: hostil/neutro bravo persegue; resto passeia.
            // Zumbi prefere aldeão mais perto que o jogador (clássico).
            let onda_illager = mob.cerco.onda
                && matches!(mob.kind,MobKind::Pillager|MobKind::Vindicator|MobKind::Evoker|MobKind::Ravager);
            let villager_target = if matches!(mob.kind,MobKind::Zombie|MobKind::Husk|MobKind::ZombieVillager) || onda_illager {
                let pool = if onda_illager { &village_targets } else { &villagers };
                pool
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
            #[cfg(feature="qa-creeper-native-pursuit")]
            let chasing_player=match mob.creeper_native_entity.and_then(|e|e.native_ai_selected()){
                // Native proof has one local player identity. Its
                // TARGET receipt is authoritative, not legacy radius
                // proximity or the unrelated MOVE selector.
                Some(target)=>target==Some(1)&&player_targetable,
                None=>chasing_player,
            };
            if let Some((id, pos, dist)) = endermite_target.or(villager_target) {
                mob.state = MobState::Chase;
                let (dir, _) = toward(mob.pos, pos);
                if mob.kind == MobKind::Pillager {
                    // Besteiro da onda: mantem distancia e atira
                    // no aldeao/golem (dano contido do PR; a
                    // flecha visual segue mirando o jogador).
                    wish = if dist < 5.0 { dir * -1.0 }
                        else if dist > 12.0 { dir }
                        else { Vec3::new(-dir.z, 0.0, dir.x) };
                    if dist <= 20.0 && mob.shoot_cooldown <= 0.0 {
                        mob.shoot_cooldown = 2.5;
                        outcome.mob_hits.push((id, 4.0, dir, Some(mob.id)));
                    }
                } else if mob.kind == MobKind::Evoker {
                    wish = if dist < 6.0 { dir * -1.0 }
                        else if dist > 11.0 { dir }
                        else { Vec3::new(-dir.z, 0.0, dir.x) };
                    if mob.shoot_cooldown <= 0.0 {
                        mob.shoot_cooldown = 3.0;
                        mob.cast_evoker(world, pos, vex_alive, &mut outcome);
                    }
                } else {
                    wish = dir;
                    if dist <= def.attack_range && mob.attack_cooldown <= 0.0 {
                        mob.attack_cooldown = def.attack_cooldown_secs;
                        strike = Some((id, dir));
                    }
                }
            } else if chasing_player {
                mob.state = MobState::Chase;
                let toward_player = Vec3::new(to_player.x, 0.0, to_player.z).normalized();
                if mob.kind == MobKind::Creeper {
                    #[cfg(feature="qa-creeper-tick-app")]
                    let stopped=mob.creeper_native_entity.map_or(mob.creeper_fuse_secs>0.0,|e|e.movement_owned());
                    #[cfg(not(feature="qa-creeper-tick-app"))] let stopped=mob.creeper_fuse_secs>0.0;
                    wish = if stopped { Vec3::ZERO } else { toward_player };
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
                } else if mob.kind == MobKind::Evoker {
                    // Mantém distância de conjuração e alterna presas
                    // e vexes a cada 3 s com linha de vista.
                    let horizontal = Vec3::new(to_player.x, 0.0, to_player.z).length();
                    wish = if horizontal < 6.0 {
                        toward_player * -1.0
                    } else if horizontal > 11.0 {
                        toward_player
                    } else {
                        Vec3::new(-toward_player.z, 0.0, toward_player.x)
                    };
                    if mob.shoot_cooldown <= 0.0 {
                        let from = mob.pos + Vec3::new(0.0, 1.6, 0.0);
                        let target = player_pos + Vec3::new(0.0, 0.9, 0.0);
                        mob.shoot_cooldown = 0.25;
                        if voxel_los(world, from, target) {
                            mob.shoot_cooldown = 3.0;
                            mob.cast_evoker(world, player_pos, vex_alive, &mut outcome);
                        }
                    }
                } else if matches!(mob.kind,MobKind::Skeleton|MobKind::Stray|MobKind::Bogged|MobKind::Pillager)
                    || mob.has_trident() {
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
                        // Besta do saqueador: alcança mais longe,
                        // mas recarrega devagar (2,5s contra 1,5s).
                        let (range, cooldown) = if mob.kind == MobKind::Pillager {
                            (20.0, 2.5)
                        } else if mob.has_trident() {
                            (16.0, 3.0) // alcance/recarga do tridente (tridente.rs)
                        } else {
                            (16.0, 1.5)
                        };
                        if dist_player <= range && sight.length() > 0.1
                            && crate::raycast::raycast_solid(world, from, sight, sight.length()).is_none()
                        {
                            mob.shoot_cooldown = cooldown;
                            // Afogado equipado arremessa o tridente,
                            // nao flecha (qa-tridente).
                            #[cfg(feature="qa-tridente")]
                            let arremessou_tridente = mob.has_trident();
                            #[cfg(not(feature="qa-tridente"))]
                            let arremessou_tridente = false;
                            if arremessou_tridente {
                                #[cfg(feature="qa-tridente")]
                                outcome.projectiles.push(Projectile::tridente_afogado(from,target)
                                    .with_origin(crate::endgame::ProjectileOrigin::Mob{kind:mob.kind,id:mob.id}));
                            } else {
                                let mut arrow=Projectile::skeleton_arrow(from,target).with_origin(crate::endgame::ProjectileOrigin::Mob{kind:mob.kind,id:mob.id});
                                if mob.kind==MobKind::Stray{arrow.arrow_effect=Some(crate::tipped_arrow::stray_effect());}
                                if mob.kind==MobKind::Bogged{arrow.arrow_effect=Some(crate::tipped_arrow::bogged_effect());}
                                outcome.projectiles.push(arrow);
                            }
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

        #[cfg(feature="qa-creeper-tick-app")] if mob.creeper_native_entity.is_some_and(|e|e.movement_owned()) {
            wish=Vec3::ZERO;strike=None;
        }
        if let Some((target_id, dir)) = strike {
            outcome.mob_hits.push((target_id, (def.damage + mob.effects.attack_bonus()).max(0.0), dir, Some(mob.id)));
        }
        if matches!(mob.kind,MobKind::Skeleton|MobKind::Stray|MobKind::Bogged|MobKind::Witch|MobKind::Pillager|MobKind::Evoker) && mob.state == MobState::Chase {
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
        #[cfg(feature="qa-goat-source-horn")]
        let source_goat_snap=mob.kind==MobKind::Goat&&mob.goat_source_horn_selected&&mob.goat_ram_left>0.
            &&crate::mobs_restantes::source_horn_contact(world,before,mob.vel).is_some();
        #[cfg(not(feature="qa-goat-source-horn"))]
        let source_goat_snap=false;
        #[cfg(feature="qa-goat-ordinary-horn")]
        let ordinary_horn=goat_scope.as_ref().filter(|scope|{
            #[cfg(feature="qa-goat-source-horn")] if mob.goat_source_horn_selected{return false;}
            #[cfg(feature="qa-spawn-egg-goat-native")] if mob.goat_source_traits.is_some(){return false;}
            #[cfg(feature="qa-goat-native-ram-app")] if mob.goat_native_owned{return false;}
            world.dimension==crate::dimension::Dimension::Overworld&&mob.kind==MobKind::Goat
                &&mob.farm_kept&&mob.eco_id.is_none()&&mob.id!=0&&mob.health.is_finite()&&mob.health>0.
                &&mob.goat_ram_left>0.&&(scope.active)(before.block_pos())
        });
        #[cfg(feature="qa-goat-ordinary-horn")]
        let ordinary_goat_snap=ordinary_horn.is_some()&&crate::mobs_restantes::ordinary_source_horn_contact(world,before,mob.vel).is_some();
        #[cfg(not(feature="qa-goat-ordinary-horn"))]
        let ordinary_goat_snap=false;
        let step_height = if mob.kind.is_village_mob() { 1.02 } else { 0.6 };
        #[cfg(not(feature="qa-skeleton-trap-links"))]
        let (pos, vel, on_ground, hit_wall) = move_aabb(world, mob.pos, mob.vel, def.half_width, def.height, dt, step_height);
        #[cfg(feature="qa-skeleton-trap-links")]
        let (pos, vel, on_ground, hit_wall) = if mob.trap_mount.is_some(){(mob.pos,Vec3::ZERO,false,false)}else{move_aabb(world,mob.pos,mob.vel,def.half_width,def.height,dt,step_height)};
        mob.pos = pos;
        mob.vel = vel;
        if mob.kind==MobKind::Goat&&mob.goat_ram_left>0.&&(hit_wall||source_goat_snap||ordinary_goat_snap){
            // Investida bateu em bloco sólido: pode arrancar um
            // chifre (item cai onde bateu).
            mob.goat_ram_left=0.;
            mob.reset_goat_ram_cooldown();
            if mob.goat_horns>0&&!mob.is_juvenile(){
                #[cfg(feature="qa-goat-ordinary-horn")]
                let ordinary=if let Some(scope)=ordinary_horn{
                    let pos=mob.pos+Vec3::new(0.,0.8,0.);
                    if ordinary_goat_snap&&crate::mobs_restantes::stage_ordinary_source_horn_drop(world,pos,ground_items,scope.items){
                        mob.commit_goat_horn_loss();
                    }
                    true
                }else{false};
                #[cfg(not(feature="qa-goat-ordinary-horn"))]
                let ordinary=false;
                if !ordinary{
                #[cfg(feature="qa-goat-source-horn")]
                let drop_horn=if mob.goat_source_horn_selected{source_goat_snap}else{crate::mobs_restantes::horn_drops_from_roll(mob.next_rand())};
                #[cfg(not(feature="qa-goat-source-horn"))]
                let drop_horn=crate::mobs_restantes::horn_drops_from_roll(mob.next_rand());
                if drop_horn{
                    let pos=mob.pos+Vec3::new(0.,0.8,0.);
                    #[cfg(feature="qa-goat-horn-atomic")]
                    let directly=mob.goat_source_horn_selected;
                    #[cfg(not(feature="qa-goat-horn-atomic"))]
                    let directly=false;
                    if directly{
                        #[cfg(feature="qa-goat-horn-atomic")]
                        if crate::mobs_restantes::stage_source_horn_drop(world,pos,ground_items){
                            mob.commit_goat_horn_loss();
                        }
                    }else{
                        mob.commit_goat_horn_loss();
                        outcome.horn_drops.push(pos);
                    }
                }
                }
            }
        }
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

        // Golpe no jogador com cooldown. A positive PlayerCreated
        // origin excludes every player even if an unrelated path has
        // set a nonzero anger timer. Ordinary golems keep base rules.
        #[cfg(feature="qa-golem-created-live")]
        let player_origin_excluded=mob.golem_live_origin.is_some_and(|origin|{
            use crate::golem_creation_plan::{self,TargetGate,TargetType};
            golem_creation_plan::target_gate(origin,TargetType::Player)==TargetGate::Excluded
        });
        #[cfg(not(feature="qa-golem-created-live"))]
        let player_origin_excluded=false;
        if endermite_target.is_none() && !player_origin_excluded && (def.hostile || mob.aggro_timer > 0.0)
            && player_targetable
            && !matches!(mob.kind, MobKind::Skeleton | MobKind::Stray | MobKind::Bogged | MobKind::Creeper | MobKind::Wolf | MobKind::Witch | MobKind::Pillager | MobKind::Evoker | MobKind::Vex)
            && if mob.kind.is_slime(){
                let player=Aabb{min:player_pos+Vec3::new(-0.3,0.,-0.3),max:player_pos+Vec3::new(0.3,1.8,0.3)};
                let eye=mob.pos+Vec3::new(0.,def.height*0.625,0.);
                let sight=player_pos+Vec3::new(0.,1.62,0.)-eye;
                // Slime playerTouch must originate in physical contact;
                // no arbitrary radius-based melee before touching.
                def.damage>0.&&mob.aabb().intersects(player)
                    &&crate::raycast::raycast_collision(world,eye,sight,sight.length()).is_none()
            }else{
                #[cfg(feature="qa-endermite-native")]
                if mob.kind==MobKind::Endermite{
                    let eye=mob.pos+Vec3::new(0.,0.18,0.);let delta=player_pos+Vec3::new(0.,0.4,0.)-eye;
                    dist_player<=def.attack_range&&crate::raycast::raycast_collision(world,eye,delta,delta.length()).is_none()
                }else{dist_player<=def.attack_range}
                #[cfg(not(feature="qa-endermite-native"))] {dist_player<=def.attack_range}
            }
            && mob.attack_cooldown <= 0.0
        {
            mob.attack_cooldown = def.attack_cooldown_secs;
            let damage = (def.damage + mob.effects.attack_bonus()).max(0.0);
            let dir = Vec3::new(to_player.x, 0.0, to_player.z).normalized();
            outcome.add_player_strike(PlayerStrike {
                #[cfg(feature="qa-player-contact-app")] identified_zombie:(mob.kind==MobKind::Zombie).then_some(mob.id),
                source: mob.pos,
                damage,
                knockback: if mob.kind == MobKind::Ravager {
                    dir * 10.0 + Vec3::new(0.0, 4.0, 0.0)
                } else {
                    dir * 7.0 + Vec3::new(0.0, 3.0, 0.0)
                },
                husk_unarmed:mob.kind==MobKind::Husk,
                cave_spider_bite:mob.kind==MobKind::CaveSpider,
                wither_secs: if mob.kind == MobKind::WitherSkeleton {
                    crate::wither::WITHER_EFFECT_SECS
                } else { 0.0 },
            });
        }
        if mob.kind == MobKind::Ravager && mob.state == MobState::Chase {
            // Pisoteio: plantacao sob o corpo quebra (a casca
            // aplica; devastador classico destroi a lavoura).
            let feet = mob.pos.block_pos();
            for dx in -1..=1 {
                for dz in -1..=1 {
                    let cell = feet + IVec3::new(dx, 0, dz);
                    if crate::block::is_crop(world.get_block(cell))
                        && !outcome.trampled.contains(&cell)
                    {
                        outcome.trampled.push(cell);
                    }
                }
            }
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
    #[cfg(feature="qa-barter-escrow")]
    ground_items.extend(barter_refunds);
    outcome
}

/// Gerador de spawns: tenta de tempos em tempos, respeitando tetos,
/// distância e luz. RNG próprio determinístico a partir da seed.
pub struct Spawner {
    timer: f32,
    /// Temporizador próprio do gerador de aranhas das cavernas da
    /// mina abandonada (independente do spawn comum, como no
    /// clássico: atraso sorteado entre ativações).
    cave_spider_timer: f32,
    guardian_timer: f32,
    /// Camelo do deserto e creaking do jardim pálido têm ritmo
    /// próprio, fora do sorteio comum de passivo/hostil.
    camel_timer: f32,
    creaking_timer: f32,
    goat_timer: f32,
    axolotl_timer: f32,
    turtle_timer: f32,
    dolphin_timer: f32,
    fox_timer: f32,
    /// Grupo de raposas já sorteado, entregue uma por chamada.
    fox_queue: Vec<Mob>,
    bear_timer: f32,
    /// Adulto/filhotes de urso já sorteados, um por chamada.
    bear_queue: Vec<Mob>,
    panda_timer: f32,
    /// Grupo de pandas já sorteado, entregue um por chamada.
    panda_queue: Vec<Mob>,
    /// Grupo de golfinhos já sorteado, entregue um por chamada
    /// (a assinatura do spawner devolve um mob por vez).
    dolphin_queue: Vec<Mob>,
    rng: u64,
}

impl Spawner {
    pub fn new(seed: u64) -> Self {
        Self { timer: 1.0, cave_spider_timer: 3.0, guardian_timer: 2.0,
            camel_timer: 3.0, creaking_timer: 2.0, goat_timer: 3.0,
            axolotl_timer: 3.0, turtle_timer: 3.0, dolphin_timer: 3.0,
            fox_timer: 3.0, fox_queue: Vec::new(),
            bear_timer: 3.0, bear_queue: Vec::new(),
            panda_timer: 3.0, panda_queue: Vec::new(),
            dolphin_queue: Vec::new(), rng: seed ^ 0x5EED_5EED | 1 }
    }

    /// Camelo selvagem: de dia, sobre areia do deserto, em anel ao
    /// redor do jogador, teto pequeno (o clássico gera em grupo
    /// raro; aqui um por ativação até o teto).
    fn tick_camel_spawner(&mut self,world:&World,mobs:&[Mob],player_pos:Vec3)->Option<Mob>{
        if crate::biome::biome_at(world.seed,player_pos.x.floor() as i32,player_pos.z.floor() as i32)
            !=crate::biome::Biome::Desert{return None;}
        if mobs.iter().filter(|m|m.kind==MobKind::Camel).count()>=4{return None;}
        for _ in 0..8{
            let angle=(self.next_rand()%6283)as f32/1000.0;
            let dist=20.0+(self.next_rand()%1600)as f32/100.0;
            let x=(player_pos.x+angle.cos()*dist).floor()as i32;
            let z=(player_pos.z+angle.sin()*dist).floor()as i32;
            if crate::biome::biome_at(world.seed,x,z)!=crate::biome::Biome::Desert{continue;}
            let ground=world.surface_height(x,z);
            if ground<1||world.get_block(IVec3::new(x,ground,z))!=crate::block::SAND{continue;}
            if (1..=3).any(|dy|world.is_solid(IVec3::new(x,ground+dy,z))){continue;}
            let seed=self.next_rand();
            return Some(Mob::new(MobKind::Camel,
                Vec3::new(x as f32+0.5,ground as f32+1.0,z as f32+0.5),seed));
        }
        None
    }

    /// Creaking: à noite, um por coração de creaking em tronco
    /// pálido perto do jogador (o coração ancora; quebrou, morreu).
    fn tick_creaking_spawner(&mut self,world:&World,mobs:&[Mob],player_pos:Vec3,hostile_cap:usize)->Option<Mob>{
        if hostile_cap==0{return None;}
        for heart in crate::mobs_novos::hearts_near(world,player_pos){
            if mobs.iter().any(|m|m.kind==MobKind::Creaking&&m.creaking_heart()==Some(heart)){
                continue;
            }
            // Nasce no chão perto do tronco, fora da vista direta
            // imediata do jogador quando dá.
            for _ in 0..8{
                let dx=(self.next_rand()%13)as i32-6;
                let dz=(self.next_rand()%13)as i32-6;
                let (x,z)=(heart.x+dx,heart.z+dz);
                let ground=world.surface_height(x,z);
                if ground<1{continue;}
                if (1..=3).any(|dy|world.is_solid(IVec3::new(x,ground+dy,z))){continue;}
                let pos=Vec3::new(x as f32+0.5,ground as f32+1.0,z as f32+0.5);
                if (pos-player_pos).length()<6.0{continue;}
                let seed=self.next_rand();
                let mut mob=Mob::new(MobKind::Creaking,pos,seed);
                mob.set_creaking_heart(heart);
                mob.creaking_resin_pending=true;
                return Some(mob);
            }
        }
        None
    }

    /// Cabra selvagem: de dia, sobre pedra/grama/neve das
    /// montanhas, em anel ao redor do jogador, teto pequeno.
    fn tick_goat_spawner(&mut self,world:&World,mobs:&[Mob],player_pos:Vec3)->Option<Mob>{
        if crate::biome::biome_at(world.seed,player_pos.x.floor() as i32,player_pos.z.floor() as i32)
            !=crate::biome::Biome::Mountains{return None;}
        if mobs.iter().filter(|m|m.kind==MobKind::Goat).count()>=6{return None;}
        for _ in 0..8{
            let angle=(self.next_rand()%6283)as f32/1000.0;
            let dist=18.0+(self.next_rand()%1800)as f32/100.0;
            let x=(player_pos.x+angle.cos()*dist).floor()as i32;
            let z=(player_pos.z+angle.sin()*dist).floor()as i32;
            if crate::biome::biome_at(world.seed,x,z)!=crate::biome::Biome::Mountains{continue;}
            let ground=world.surface_height(x,z);
            if ground<1{continue;}
            let below=world.get_block(IVec3::new(x,ground,z));
            if !matches!(below,crate::block::STONE|GRASS|crate::block::SNOW_BLOCK
                |crate::block::GRAVEL|crate::block::DEEPSLATE){continue;}
            if (1..=2).any(|dy|world.is_solid(IVec3::new(x,ground+dy,z))){continue;}
            let seed=self.next_rand();
            return Some(Mob::new(MobKind::Goat,
                Vec3::new(x as f32+0.5,ground as f32+1.0,z as f32+0.5),seed));
        }
        None
    }

    /// Axolote: água subterrânea com musgo/azaleia por perto
    /// (lush cave contida), em anel ao redor do jogador e na
    /// altura dele, teto pequeno. Sem musgo por perto não nasce
    /// (rio/lago de superfície não é casa de axolote).
    fn tick_axolotl_spawner(&mut self,world:&World,mobs:&[Mob],player_pos:Vec3)->Option<Mob>{
        if mobs.iter().filter(|m|m.kind==MobKind::Axolotl).count()>=4{return None;}
        for _ in 0..10{
            let angle=(self.next_rand()%6283)as f32/1000.0;
            let dist=10.0+(self.next_rand()%1400)as f32/100.0;
            let x=(player_pos.x+angle.cos()*dist).floor()as i32;
            let z=(player_pos.z+angle.sin()*dist).floor()as i32;
            let y0=player_pos.y.floor()as i32;
            for dy in [0,-1,1,-2,2,-3,3]{
                let cell=IVec3::new(x,y0+dy,z);
                if !crate::block::is_water(world.get_block(cell)){continue;}
                if !world.is_solid(IVec3::new(x,cell.y-1,z)){continue;}
                // Musgo/azaleia num raio curto = lush cave.
                let lush=(-3..=3).any(|dx|(-2..=2).any(|dy2|(-3..=3).any(|dz|{
                    matches!(world.get_block(IVec3::new(x+dx,cell.y+dy2,z+dz)),
                        crate::cavernas::MOSS_BLOCK|crate::cavernas::AZALEA
                        |crate::cavernas::FLOWERING_AZALEA)
                })));
                if !lush{continue;}
                let seed=self.next_rand();
                return Some(Mob::new(MobKind::Axolotl,
                    Vec3::new(x as f32+0.5,cell.y as f32+0.2,z as f32+0.5),seed));
            }
        }
        None
    }

    /// Tartaruga selvagem: de dia, sobre areia de praia quente
    /// (bioma praia + temperatura contínua), em anel ao redor do
    /// jogador, teto pequeno. Nasce já com a praia natal marcada
    /// e persistida no curral (não dá despawn, como no clássico).
    fn tick_turtle_spawner(&mut self,world:&World,mobs:&[Mob],player_pos:Vec3)->Option<Mob>{
        if mobs.iter().filter(|m|m.kind==MobKind::Turtle).count()
            >=crate::tartaruga::SPAWN_CAP{return None;}
        for _ in 0..10{
            let angle=(self.next_rand()%6283)as f32/1000.0;
            let dist=16.0+(self.next_rand()%2000)as f32/100.0;
            let x=(player_pos.x+angle.cos()*dist).floor()as i32;
            let z=(player_pos.z+angle.sin()*dist).floor()as i32;
            if crate::biome::biome_at(world.seed,x,z)!=crate::biome::Biome::Beach{continue;}
            if crate::biome::climate_at(world.seed,x,z).temperature
                <crate::tartaruga::WARM_BEACH_TEMP{continue;}
            let ground=world.surface_height(x,z);
            if ground<1||world.get_block(IVec3::new(x,ground,z))!=crate::block::SAND{continue;}
            if !world.get_block(IVec3::new(x,ground+1,z)).is_air(){continue;}
            let seed=self.next_rand();
            let pos=Vec3::new(x as f32+0.5,ground as f32+1.0,z as f32+0.5);
            let mut mob=Mob::new(MobKind::Turtle,pos,seed);
            mob.farm_kept=true;
            mob.set_turtle_home(IVec3::new(x,ground+1,z));
            return Some(mob);
        }
        None
    }

    /// Raposa selvagem: grupo de 2..=4 na taiga (vermelha na
    /// faixa fria temperada, de neve na taiga nevada), em anel
    /// ao redor do jogador, teto pequeno. ~20% nascem segurando
    /// item clássico e ~5% filhotes (sem confiança: só o de
    /// reprodução confia).
    fn tick_fox_spawner(&mut self,world:&World,mobs:&[Mob],player_pos:Vec3){
        let vivos=mobs.iter().filter(|m|m.kind==MobKind::Fox).count()
            +self.fox_queue.len();
        if vivos>=crate::raposa::SPAWN_CAP{return;}
        for _ in 0..10{
            let angle=(self.next_rand()%6283)as f32/1000.0;
            let dist=18.0+(self.next_rand()%1800)as f32/100.0;
            let x=(player_pos.x+angle.cos()*dist).floor()as i32;
            let z=(player_pos.z+angle.sin()*dist).floor()as i32;
            let biome=crate::biome::biome_at(world.seed,x,z);
            let temp=crate::biome::climate_at(world.seed,x,z).temperature;
            let Some(variant)=crate::raposa::variante_do_local(biome,temp)
                else{continue;};
            let group=crate::raposa::GROUP_MIN
                +(self.next_rand()%(crate::raposa::GROUP_MAX
                    -crate::raposa::GROUP_MIN+1)as u64)as usize;
            let offsets=[(0,0),(2,1),(-2,1),(1,-2)];
            let mut placed=0;
            for &(dx,dz) in offsets.iter().take(group){
                if vivos+placed>=crate::raposa::SPAWN_CAP{break;}
                let (cx,cz)=(x+dx,z+dz);
                let ground=world.surface_height(cx,cz);
                if ground<1{continue;}
                let below=world.get_block(IVec3::new(cx,ground,cz));
                if !matches!(below,GRASS|crate::block::SNOW_BLOCK
                    |crate::block::SNOW_LAYER){continue;}
                if (1..=2).any(|dy|world.is_solid(IVec3::new(cx,ground+dy,cz))){
                    continue;
                }
                let feet=world.get_block(IVec3::new(cx,ground+1,cz));
                if crate::block::is_water(feet)
                    ||crate::block::is_lava(feet){continue;}
                let seed=self.next_rand();
                let pos=Vec3::new(cx as f32+0.5,ground as f32+1.0,cz as f32+0.5);
                let mut mob=Mob::new(MobKind::Fox,pos,seed);
                mob.set_fox_variant(variant);
                if let Some(item)=crate::raposa::item_de_nascimento(self.next_rand()){
                    let registry=crate::item::ItemRegistry::new();
                    mob.set_fox_held(Some(crate::item::ItemStack::new(&registry,item,1)));
                }
                if self.next_rand()%20==0{mob.make_juvenile();}
                self.fox_queue.push(mob);
                placed+=1;
            }
            if placed>0{return;}
        }
    }


    /// Panda selvagem: grupo de 1–2 na selva, sobre grama/
    /// podzol (perto de bambu quando há), em anel ao redor do
    /// jogador, teto pequeno. Grupo entregue um por chamada;
    /// genes sorteados na criação de cada um.
    fn tick_panda_spawner(&mut self,world:&World,mobs:&[Mob],player_pos:Vec3){
        let vivos=mobs.iter().filter(|m|m.kind==MobKind::Panda).count()
            +self.panda_queue.len();
        if vivos>=crate::panda::SPAWN_CAP{return;}
        for _ in 0..10{
            let angle=(self.next_rand()%6283)as f32/1000.0;
            let dist=18.0+(self.next_rand()%1800)as f32/100.0;
            let x=(player_pos.x+angle.cos()*dist).floor()as i32;
            let z=(player_pos.z+angle.sin()*dist).floor()as i32;
            if crate::biome::biome_at(world.seed,x,z)
                !=crate::biome::Biome::Jungle{continue;}
            let grupo=1+(self.next_rand()%2)as usize;
            let offsets=[(0,0),(2,1)];
            let mut placed=0;
            for &(dx,dz) in offsets.iter().take(grupo){
                if vivos+placed>=crate::panda::SPAWN_CAP{break;}
                let (cx,cz)=(x+dx,z+dz);
                let ground=world.surface_height(cx,cz);
                if ground<1{continue;}
                let below=world.get_block(IVec3::new(cx,ground,cz));
                if !matches!(below,GRASS|crate::panda::PODZOL){continue;}
                if (1..=2).any(|dy|world.is_solid(IVec3::new(cx,ground+dy,cz))){
                    continue;
                }
                let seed=self.next_rand();
                let pos=Vec3::new(cx as f32+0.5,ground as f32+1.0,cz as f32+0.5);
                self.panda_queue.push(Mob::new(MobKind::Panda,pos,seed));
                placed+=1;
            }
            if placed>0{return;}
            self.panda_queue.retain(|m|m.kind!=MobKind::Panda);
        }
    }

    /// Urso polar selvagem: adulto sozinho ou com 1–2 filhotes
    /// na taiga nevada/oceano congelado (urso::local_de_spawn),
    /// sobre neve/gelo/grama nevada, em anel ao redor do
    /// jogador, teto pequeno. Grupo entregue um por chamada.
    fn tick_bear_spawner(&mut self,world:&World,mobs:&[Mob],player_pos:Vec3){
        let vivos=mobs.iter().filter(|m|m.kind==MobKind::PolarBear).count()
            +self.bear_queue.len();
        if vivos>=crate::urso::SPAWN_CAP{return;}
        for _ in 0..10{
            let angle=(self.next_rand()%6283)as f32/1000.0;
            let dist=18.0+(self.next_rand()%1800)as f32/100.0;
            let x=(player_pos.x+angle.cos()*dist).floor()as i32;
            let z=(player_pos.z+angle.sin()*dist).floor()as i32;
            let biome=crate::biome::biome_at(world.seed,x,z);
            let temp=crate::biome::climate_at(world.seed,x,z).temperature;
            if !crate::urso::local_de_spawn(biome,temp){continue;}
            let cubs=crate::urso::filhotes_do_grupo(self.next_rand());
            let offsets=[(0,0),(2,1),(-2,1)];
            let mut placed=0;
            for (i,&(dx,dz)) in offsets.iter().take(1+cubs).enumerate(){
                if vivos+placed>=crate::urso::SPAWN_CAP{break;}
                let (cx,cz)=(x+dx,z+dz);
                let ground=world.surface_height(cx,cz);
                if ground<1{continue;}
                let below=world.get_block(IVec3::new(cx,ground,cz));
                if !matches!(below,GRASS|crate::block::SNOW_BLOCK
                    |crate::block::SNOW_LAYER|crate::block::ICE
                    |crate::estruturas_restantes::PACKED_ICE){continue;}
                if (1..=2).any(|dy|world.is_solid(IVec3::new(cx,ground+dy,cz))){
                    continue;
                }
                let feet=world.get_block(IVec3::new(cx,ground+1,cz));
                if crate::block::is_water(feet)
                    ||crate::block::is_lava(feet){continue;}
                let seed=self.next_rand();
                let pos=Vec3::new(cx as f32+0.5,ground as f32+1.0,cz as f32+0.5);
                let mut mob=Mob::new(MobKind::PolarBear,pos,seed);
                if i>0{mob.make_juvenile();}
                self.bear_queue.push(mob);
                placed+=1;
            }
            // Sem adulto não entrega filhote órfão.
            if placed>0
                &&self.bear_queue.iter().any(|m|!m.is_juvenile()){
                return;
            }
            self.bear_queue.retain(|m|m.kind!=MobKind::PolarBear);
        }
    }

    /// Golfinho selvagem: grupo de 3..=5 em oceano não congelado,
    /// em anel ao redor do jogador, teto pequeno. O grupo inteiro
    /// é sorteado de uma vez e entregue um por chamada.
    fn tick_dolphin_spawner(&mut self,world:&World,mobs:&[Mob],player_pos:Vec3){
        let vivos=mobs.iter().filter(|m|m.kind==MobKind::Dolphin).count()
            +self.dolphin_queue.len();
        if vivos>=crate::golfinho::SPAWN_CAP{return;}
        let y=crate::generation::SEA_LEVEL-3;
        for _ in 0..12{
            let angle=(self.next_rand()%6283)as f32/1000.0;
            let dist=20.0+(self.next_rand()%2000)as f32/100.0;
            let x=(player_pos.x+angle.cos()*dist).floor()as i32;
            let z=(player_pos.z+angle.sin()*dist).floor()as i32;
            if !crate::golfinho::spawn_site_ok(world.seed,x,z){continue;}
            let wet=|cx:i32,cz:i32|{
                world.is_resident(IVec3::new(cx,y,cz))
                    &&crate::block::is_water(world.get_block(IVec3::new(cx,y,cz)))
                    &&crate::block::is_water(world.get_block(IVec3::new(cx,y+1,cz)))
            };
            if !wet(x,z){continue;}
            let pod_size=crate::golfinho::POD_MIN
                +(self.next_rand()%(crate::golfinho::POD_MAX-crate::golfinho::POD_MIN+1)as u64)as usize;
            let offsets=[(0,0),(2,1),(-2,1),(1,-2),(-1,-2)];
            let mut placed=0;
            for &(dx,dz) in offsets.iter().take(pod_size){
                if vivos+placed>=crate::golfinho::SPAWN_CAP{break;}
                let (cx,cz)=(x+dx,z+dz);
                if !wet(cx,cz)||!crate::golfinho::spawn_site_ok(world.seed,cx,cz){continue;}
                let seed=self.next_rand();
                let pos=Vec3::new(cx as f32+0.5,y as f32+0.3,cz as f32+0.5);
                let mut mob=Mob::new(MobKind::Dolphin,pos,seed);
                // Filhote ocasional no grupo (clássico ~10%).
                if self.next_rand()%10==0{mob.make_juvenile();}
                self.dolphin_queue.push(mob);
                placed+=1;
            }
            if placed>0{return;}
        }
    }

    fn next_rand(&mut self) -> u64 {
        let mut x = self.rng;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn tick_cave_spider_spawner(
        &mut self,
        world: &World,
        mobs: &[Mob],
        player_pos: Vec3,
    ) -> Option<Mob> {
        for spawner in crate::mineshaft::spawners_near(
            world.seed,
            player_pos.x.floor() as i32,
            player_pos.z.floor() as i32,
        ) {
            let center = block_center(spawner) + Vec3::new(0.0, 0.5, 0.0);
            let delta = player_pos - center;
            if delta.dot(delta) >= 16.0 * 16.0 {
                continue;
            }
            if world.get_block(spawner) != crate::block::CAVE_SPIDER_SPAWNER {
                continue;
            }
            let nearby = mobs
                .iter()
                .filter(|m| {
                    m.kind == MobKind::CaveSpider
                        && (m.pos - center).length() < 9.0
                })
                .count();
            if nearby >= 6 {
                continue;
            }
            for _ in 0..8 {
                let dx = (self.next_rand() % 5) as i32 - 2;
                let dy = (self.next_rand() % 3) as i32 - 1;
                let dz = (self.next_rand() % 5) as i32 - 2;
                let cell = IVec3::new(spawner.x + dx, spawner.y + dy, spawner.z + dz);
                if world.is_solid(cell)
                    || crate::block::is_lava(world.get_block(cell))
                {
                    continue;
                }
                let seed = self.next_rand();
                return Some(Mob::new(
                    MobKind::CaveSpider,
                    Vec3::new(cell.x as f32 + 0.5, cell.y as f32, cell.z as f32 + 0.5),
                    seed,
                ));
            }
        }
        None
    }


    /// Guardiões repovoam o monumento (teto 6 por perto), nascendo
    /// nos postos de patrulha dentro d'água, como no clássico.
    fn tick_guardian_spawner(&mut self,world:&World,mobs:&[Mob],player_pos:Vec3)->Option<Mob>{
        let plan=crate::monumento::plan_near(world.seed,player_pos.x as i32,player_pos.z as i32)?;
        let center=Vec3::new(plan.center.x as f32,plan.center.y as f32,plan.center.z as f32);
        if (player_pos-center).length()>72.{return None;}
        let nearby=mobs.iter().filter(|m|m.kind==MobKind::Guardian&&(m.pos-center).length()<48.).count();
        if nearby>=6{return None;}
        for _ in 0..8{
            let post=plan.guardian_posts[(self.next_rand()%plan.guardian_posts.len() as u64)as usize];
            let dx=(self.next_rand()%9)as i32-4;
            let dz=(self.next_rand()%9)as i32-4;
            let cell=IVec3::new(post.x+dx,post.y,post.z+dz);
            if !crate::block::is_water(world.get_block(cell)){continue;}
            let seed=self.next_rand();
            let mut mob=Mob::new(MobKind::Guardian,
                Vec3::new(cell.x as f32+0.5,cell.y as f32,cell.z as f32+0.5),seed);
            mob.home_center=Some(plan.center);
            return Some(mob);
        }
        None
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
        // Bastião: guardas piglin/bruto nos postos do plano (tetos
        // próprios de 6/2 perto da estrutura) e gerador de cubos de
        // magma (raio 16 do bloco, teto 6) — mesmo padrão da
        // fortaleza/mina. Pacífico (teto 0) não gera nenhum.
        if hostile_cap > 0 {
            if let Some(plan) = crate::bastiao::bastion_near(
                world.seed,
                player_pos.x.floor() as i32,
                player_pos.z.floor() as i32,
            ) {
                let center = block_center(plan.center);
                let dist2 = (player_pos - center).dot(player_pos - center);
                if dist2 < 56.0 * 56.0 {
                    // Gerador de magma primeiro: é o coração do fosso.
                    let spawner_center =
                        block_center(plan.spawner) + Vec3::new(0.0, 0.5, 0.0);
                    let sdelta = player_pos - spawner_center;
                    if sdelta.dot(sdelta) < 16.0 * 16.0
                        && world.get_block(plan.spawner)
                            == crate::bastiao::MAGMA_CUBE_SPAWNER
                        && mobs
                            .iter()
                            .filter(|m| {
                                m.kind == MobKind::MagmaCube
                                    && (m.pos - spawner_center).length() < 9.0
                            })
                            .count()
                            < 6
                        && self.next_rand() % 2 == 0
                    {
                        for _ in 0..8 {
                            let dx = (self.next_rand() % 5) as i32 - 2;
                            let dy = (self.next_rand() % 3) as i32 - 1;
                            let dz = (self.next_rand() % 5) as i32 - 2;
                            let cell = IVec3::new(
                                plan.spawner.x + dx,
                                plan.spawner.y + dy,
                                plan.spawner.z + dz,
                            );
                            if world.is_solid(cell)
                                || crate::block::is_lava(world.get_block(cell))
                            {
                                continue;
                            }
                            let size = [1u8, 2, 2, 4][(self.next_rand() % 4) as usize];
                            let seed = self.next_rand();
                            if let Some(mob) = Mob::new_slime(
                                MobKind::MagmaCube,
                                Vec3::new(
                                    cell.x as f32 + 0.5,
                                    cell.y as f32,
                                    cell.z as f32 + 0.5,
                                ),
                                seed,
                                size,
                            ) {
                                return Some(mob);
                            }
                        }
                    }
                    // Guardas: bruto tem prioridade quando falta bruto.
                    let piglins = mobs
                        .iter()
                        .filter(|m| {
                            m.kind == MobKind::Piglin && (m.pos - center).length() < 48.0
                        })
                        .count();
                    let brutes = mobs
                        .iter()
                        .filter(|m| {
                            m.kind == MobKind::PiglinBrute
                                && (m.pos - center).length() < 48.0
                        })
                        .count();
                    let want_brute = brutes < 2.min(hostile_cap);
                    let want_piglin = piglins < 6.min(hostile_cap);
                    if (want_brute || want_piglin) && self.next_rand() % 2 == 0 {
                        // Bruto primeiro; se nenhum posto de bruto
                        // serve (ex.: jogador colado neles), tenta
                        // piglin na mesma ativação.
                        for brute in [true, false] {
                            if (brute && !want_brute) || (!brute && !want_piglin) {
                                continue;
                            }
                            let posts: Vec<IVec3> = plan
                                .guards
                                .iter()
                                .filter(|(_, b)| *b == brute)
                                .map(|(pos, _)| *pos)
                                .collect();
                            for _ in 0..8 {
                                if posts.is_empty() {
                                    break;
                                }
                                let post =
                                    posts[(self.next_rand() as usize) % posts.len()];
                                // Posto livre: chão sólido e corpo sem bloco.
                                let free = world.is_solid(IVec3::new(post.x, post.y - 1, post.z))
                                    && !world.is_solid(post)
                                    && !world.is_solid(IVec3::new(post.x, post.y + 1, post.z))
                                    && !crate::block::is_lava(world.get_block(post));
                                // Não nasce colado no jogador.
                                let pdelta = player_pos - block_center(post);
                                if !free || pdelta.dot(pdelta) < 5.0 * 5.0 {
                                    continue;
                                }
                                let seed = self.next_rand();
                                return Some(Mob::new(
                                    if brute {
                                        MobKind::PiglinBrute
                                    } else {
                                        MobKind::Piglin
                                    },
                                    Vec3::new(
                                        post.x as f32 + 0.5,
                                        post.y as f32,
                                        post.z as f32 + 0.5,
                                    ),
                                    seed,
                                ));
                            }
                        }
                    }
                }
            }
        }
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
        // Hoglin e strider naturais: célula determinística por
        // (seed, região do jogador) — sem relógio; tetos próprios
        // e vizinhança impedem duplicar na mesma região.
        if hostile_cap>0{
            let player_cell=player_pos.block_pos();
            let hoglins=mobs.iter().filter(|m|m.kind==MobKind::Hoglin).count();
            if hoglins<crate::fauna_infernal::HOGLIN_TETO.min(hostile_cap){
                let (x,z)=crate::fauna_infernal::celula_spawn(world.seed,player_cell,1);
                let top=(player_pos.y as i32+14).min(crate::chunk::WORLD_HEIGHT-3);
                let bottom=(player_pos.y as i32-28).max(2);
                for ground in (bottom..=top).rev(){
                    let below=IVec3::new(x,ground,z);
                    let feet=IVec3::new(x,ground+1,z);
                    if !world.is_solid(below)||world.is_solid(feet)
                        ||world.is_solid(IVec3::new(x,ground+2,z))
                        ||crate::block::is_lava(world.get_block(feet)){
                        continue;
                    }
                    if !matches!(world.get_block(below),
                        crate::block::NETHERRACK|crate::block::SOUL_SAND
                        |crate::block::CRIMSON_LEAVES|crate::block::MAGMA){
                        continue;
                    }
                    let pos=Vec3::new(x as f32+0.5,ground as f32+1.,z as f32+0.5);
                    if mobs.iter().any(|m|m.kind==MobKind::Hoglin
                        &&(m.pos-pos).length()<24.){
                        break;
                    }
                    let seed=self.next_rand();
                    let mut mob=Mob::new(MobKind::Hoglin,pos,seed);
                    // Às vezes filhote junto do grupo (segue adulto).
                    if seed%5==0{mob.make_juvenile();}
                    return Some(mob);
                }
            }
            let striders=mobs.iter().filter(|m|m.kind==MobKind::Strider).count();
            if striders<crate::fauna_infernal::STRIDER_TETO{
                let (x,z)=crate::fauna_infernal::celula_spawn(world.seed,player_cell,2);
                // Superfície de lava perto da altura do jogador.
                let top=(player_pos.y as i32+10).min(crate::chunk::WORLD_HEIGHT-3);
                let bottom=(player_pos.y as i32-20).max(2);
                for y in (bottom..=top).rev(){
                    let cell=IVec3::new(x,y,z);
                    if !crate::block::is_lava(world.get_block(cell))
                        ||world.is_solid(IVec3::new(x,y+1,z))
                        ||world.is_solid(IVec3::new(x,y+2,z)){
                        continue;
                    }
                    let pos=Vec3::new(x as f32+0.5,y as f32+1.,z as f32+0.5);
                    if mobs.iter().any(|m|m.kind==MobKind::Strider
                        &&(m.pos-pos).length()<24.){
                        break;
                    }
                    let seed=self.next_rand();
                    let mut mob=Mob::new(MobKind::Strider,pos,seed);
                    if seed%5==0{mob.make_juvenile();}
                    return Some(mob);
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
        self.tick_difficulty_passivos_surface(world,mobs,player_pos,sun_elevation,dt,hostile_cap,passivos,None)
    }

    // Legacy special producers and timers retain their behavior. Only
    // the final common Overworld hostile surface roll receives the
    // additional shared census ceiling and active-site predicate.
    #[cfg(feature="qa-monster-mix-shared-cap")]
    pub(crate) fn ordinary_surface_due(&self,dt:f32)->bool{self.timer-dt<=0.0}
    pub(crate) fn tick_difficulty_passivos_surface(
        &mut self,world:&World,mobs:&[Mob],player_pos:Vec3,sun_elevation:f32,
        dt:f32,hostile_cap:usize,passivos:bool,
        surface_policy:Option<(bool,&dyn Fn(IVec3)->bool)>
    )->Option<Mob>{
        // Gerador da mina abandonada: jogador a até 16 blocos do
        // bloco gerador (raio do clássico), teto de 6 aranhas das
        // cavernas por perto, nasce em célula livre ao redor dele
        // (teia não colide, então nasce dentro da própria teia).
        // Pacífico (teto 0) não gera. Um mob por ativação (o
        // clássico tenta até 4; limitação assumida da assinatura).
        if world.dimension == Dimension::Overworld && hostile_cap > 0 {
            self.guardian_timer -= dt;
            if self.guardian_timer <= 0.0 {
                self.guardian_timer = 4.0;
                if let Some(mob) = self.tick_guardian_spawner(world, mobs, player_pos) {
                    return Some(mob);
                }
            }
            self.cave_spider_timer -= dt;
            if self.cave_spider_timer <= 0.0 {
                self.cave_spider_timer = 2.0;
                if let Some(mob) = self.tick_cave_spider_spawner(world, mobs, player_pos) {
                    // Atraso do clássico: 200..800 ticks (10..40 s).
                    self.cave_spider_timer =
                        10.0 + (self.next_rand() % 3000) as f32 / 100.0;
                    return Some(mob);
                }
            }
            // Creaking só à noite, ancorado no coração do tronco.
            if sun_elevation < 0.0 {
                self.creaking_timer -= dt;
                if self.creaking_timer <= 0.0 {
                    self.creaking_timer = 4.0;
                    if let Some(mob) =
                        self.tick_creaking_spawner(world, mobs, player_pos, hostile_cap)
                    {
                        return Some(mob);
                    }
                }
            }
        }
        // Camelo do deserto de dia (passivo, fora do teto comum).
        if world.dimension == Dimension::Overworld && passivos && sun_elevation > 0.05 {
            self.camel_timer -= dt;
            if self.camel_timer <= 0.0 {
                self.camel_timer = 8.0;
                if let Some(mob) = self.tick_camel_spawner(world, mobs, player_pos) {
                    return Some(mob);
                }
            }
            // Cabra da montanha de dia, mesmo ritmo contido.
            self.goat_timer -= dt;
            if self.goat_timer <= 0.0 {
                self.goat_timer = 8.0;
                if let Some(mob) = self.tick_goat_spawner(world, mobs, player_pos) {
                    return Some(mob);
                }
            }
        }
        // Tartaruga da praia quente de dia (passivo, fora do teto comum).
        if world.dimension == Dimension::Overworld && passivos && sun_elevation > 0.05 {
            self.turtle_timer -= dt;
            if self.turtle_timer <= 0.0 {
                self.turtle_timer = 8.0;
                if let Some(mob) = self.tick_turtle_spawner(world, mobs, player_pos) {
                    return Some(mob);
                }
            }
        }
        // Golfinho do oceano não congelado: qualquer hora, em
        // grupo (fila entregue um por chamada).
        if world.dimension == Dimension::Overworld && passivos {
            if let Some(mob) = self.dolphin_queue.pop() {
                return Some(mob);
            }
            self.dolphin_timer -= dt;
            if self.dolphin_timer <= 0.0 {
                self.dolphin_timer = 8.0;
                self.tick_dolphin_spawner(world, mobs, player_pos);
                if let Some(mob) = self.dolphin_queue.pop() {
                    return Some(mob);
                }
            }
        }
        // Raposa da taiga: grupo de 2..=4, fila entregue uma
        // por chamada (variante pelo bioma do local).
        if world.dimension == Dimension::Overworld && passivos && sun_elevation > -0.1 {
            if let Some(mob) = self.fox_queue.pop() {
                return Some(mob);
            }
            self.fox_timer -= dt;
            if self.fox_timer <= 0.0 {
                self.fox_timer = 8.0;
                self.tick_fox_spawner(world, mobs, player_pos);
                if let Some(mob) = self.fox_queue.pop() {
                    return Some(mob);
                }
            }
        }
        // Urso polar do gelo: adulto às vezes com filhotes,
        // fila entregue um por chamada.
        if world.dimension == Dimension::Overworld && passivos && sun_elevation > -0.1 {
            if let Some(mob) = self.bear_queue.pop() {
                return Some(mob);
            }
            self.bear_timer -= dt;
            if self.bear_timer <= 0.0 {
                self.bear_timer = 8.0;
                self.tick_bear_spawner(world, mobs, player_pos);
                if let Some(mob) = self.bear_queue.pop() {
                    return Some(mob);
                }
            }
        }
        // Panda da selva: grupo de 1–2, fila um por chamada.
        if world.dimension == Dimension::Overworld && passivos && sun_elevation > -0.1 {
            if let Some(mob) = self.panda_queue.pop() {
                return Some(mob);
            }
            self.panda_timer -= dt;
            if self.panda_timer <= 0.0 {
                self.panda_timer = 8.0;
                self.tick_panda_spawner(world, mobs, player_pos);
                if let Some(mob) = self.panda_queue.pop() {
                    return Some(mob);
                }
            }
        }
        // Axolote da lush cave: qualquer hora (é subterrâneo).
        if world.dimension == Dimension::Overworld && passivos {
            self.axolotl_timer -= dt;
            if self.axolotl_timer <= 0.0 {
                self.axolotl_timer = 6.0;
                if let Some(mob) = self.tick_axolotl_spawner(world, mobs, player_pos) {
                    return Some(mob);
                }
            }
        }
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
        let want_hostile=want_hostile&&surface_policy.as_ref().is_none_or(|(allow,_)|*allow);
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
            if want_hostile&&surface_policy.as_ref().is_some_and(|(_,accept)|!accept(feet)){continue;}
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
                #[cfg(feature="qa-bat-native")] MobKind::Bat=>continue,
                #[cfg(feature="qa-parrot-body")] MobKind::Parrot=>continue,
                #[cfg(feature="qa-ocelot-body")] MobKind::Ocelot=>continue,
                #[cfg(feature="qa-endermite-native")] MobKind::Endermite=>continue,
                MobKind::Pig | MobKind::Sheep | MobKind::Rabbit | MobKind::Cow | MobKind::Chicken => {
                    if world.get_block(below) != GRASS {
                        continue;
                    }
                }
                MobKind::PigZombie | MobKind::Villager | MobKind::Golem | MobKind::Blaze | MobKind::Ghast | MobKind::WitherSkeleton | MobKind::Squid | MobKind::GlowSquid | MobKind::MooshroomRed | MobKind::MooshroomBrown | MobKind::Wolf | MobKind::Armadillo | MobKind::Witch | MobKind::Slime | MobKind::MagmaCube | MobKind::Husk | MobKind::CaveSpider | MobKind::Stray | MobKind::Piglin | MobKind::PiglinBrute | MobKind::Guardian | MobKind::ElderGuardian | MobKind::Pillager | MobKind::Cat | MobKind::Evoker | MobKind::Vindicator | MobKind::Vex | MobKind::Drowned | MobKind::ZombieVillager | MobKind::Camel | MobKind::Sniffer | MobKind::Bogged | MobKind::Creaking | MobKind::Allay | MobKind::Axolotl | MobKind::Goat | MobKind::Turtle | MobKind::Dolphin | MobKind::Fox | MobKind::PolarBear | MobKind::Panda | MobKind::Hoglin | MobKind::Zoglin | MobKind::Strider | MobKind::Ravager => {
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
            // Java 1.21 restringe Bogged natural aos pântanos/pântanos
            // de mangue; água em margem ou rio não é substituto. Esses
            // biomas ainda não existem no gerador; não converta Skeleton
            // em outro mob nem gaste um roll extra no spawner comum.
            // The old surface-only path can still be used without a
            // source catalogue. Do not admit a Creeper onto glass, air,
            // unsupported shape, nonresident cells or a lit block.
            if kind==MobKind::Creeper {
                let support=world.get_block(below);
                if !world.is_resident(below)||!world.is_resident(feet)||!world.is_resident(head)
                    ||!matches!(support,crate::block::STONE|crate::block::DIRT|crate::block::GRASS|crate::block::SAND|crate::block::COBBLESTONE|crate::block::DEEPSLATE|crate::block::GRAVEL)
                    ||!crate::block::is_full_cube(support)||!world.registry.get(support).solid||world.get_light(feet).1!=0{continue;}
            }
            let seed = self.next_rand();
            let mob=Mob::new(kind,Vec3::new(x as f32+0.5,ground as f32+1.,z as f32+0.5),seed);
            if kind==MobKind::Creeper&&(crate::physics::aabb_collides(world,mob.aabb())||mobs.iter().any(|m|m.health>0.&&m.aabb().intersects(mob.aabb()))){continue;}
            #[cfg(feature="qa-slime-census-native")]
            let mob={let mut mob=mob;if want_hostile{mob.positive_ordinary_spawn();}mob};
            return Some(mob);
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

/// Visual charge only. A strike must intersect the body's horizontal footprint.
pub fn charge_at_strike(mobs:&mut [Mob],strike:Vec3){
    for m in mobs.iter_mut().filter(|m|m.kind==MobKind::Creeper&&m.health>0.){
        let d=strike-m.pos;
        let def=m.def();
        if d.x.abs()<=def.half_width && d.z.abs()<=def.half_width
            && (-1.0..=def.height).contains(&d.y) {
            m.creeper_charged=true;
        }
    }
}

#[cfg(all(test,feature="qa-goat-ordinary-horn"))]
#[test]
fn goat_ordinary_horn_atomic_capacity_and_wild_legacy(){
    use crate::{drops::{DroppedItem,DROP_ARCHIVE_LIMIT},item::ITEM_GOAT_HORN};
    let mut w=World::new(20);
    for x in 5..=13{for z in 5..=13{
        w.set_block_quiet(IVec3::new(x,100,z),crate::block::GRASS);
        for y in 101..=104{w.set_block_quiet(IVec3::new(x,y,z),crate::block::AIR);}
    }}
    w.set_block_quiet(IVec3::new(9,101,8),crate::block::STONE);
    let items=ItemRegistry::new();
    let stack=ItemStack::new(&items,ITEM_GOAT_HORN,1);
    let item=DroppedItem::new(stack,Vec3::new(6.5,101.,6.5),Vec3::ZERO);
    let body=|kept:bool|{
        let mut m=Mob::new(MobKind::Goat,Vec3::new(8.5,101.,8.5),21);
        m.farm_kept=kept;m.goat_ram_left=1.4;m.goat_ram_dir=Vec3::new(1.,0.,0.);m.goat_ram_hit=false;m
    };
    let player=Vec3::new(16.5,101.,8.5);
    let active=|_:IVec3|true;
    let apply=|mobs:&mut Vec<Mob>,drops:&mut Vec<DroppedItem>,ordinary:bool|update_mobs_app(mobs,&w,player,false,0.5,0.05,false,None,None,None,None,drops,
        crate::golfinho::PlayerWater::Dry,false,ordinary.then_some(OrdinaryGoatHornScope{items:&items,active:&active}),|_|{});
    let mut m=vec![body(true)];let initial=m[0].goat_horns();
    let mut drops=vec![item;DROP_ARCHIVE_LIMIT];let out=apply(&mut m,&mut drops,true);
    assert_eq!(m[0].goat_horns(),initial);assert_eq!(drops.len(),DROP_ARCHIVE_LIMIT);assert!(out.horn_drops.is_empty());
    m=vec![body(true)];drops=vec![DroppedItem{age:f32::NAN,..item}];let out=apply(&mut m,&mut drops,true);
    assert_eq!(m[0].goat_horns(),initial);assert_eq!(drops.len(),1);assert!(out.horn_drops.is_empty());
    m=vec![body(true)];drops.clear();let out=apply(&mut m,&mut drops,true);
    assert_eq!(m[0].goat_horns(),initial-1);assert_eq!(drops.len(),1);assert_eq!(drops[0].stack.item,ITEM_GOAT_HORN);assert!(out.horn_drops.is_empty());
    let mut wild=vec![body(false)];let mut legacy=wild.clone();let mut a=Vec::new();let mut b=Vec::new();
    let o=apply(&mut wild,&mut a,true);let old=apply(&mut legacy,&mut b,false);
    assert_eq!(wild[0].goat_horns(),legacy[0].goat_horns());assert_eq!(wild[0].farm_kept,legacy[0].farm_kept);
    assert_eq!(o.horn_drops,old.horn_drops);assert!(a.is_empty()&&b.is_empty());
    println!("GOAT_ORDINARY_HORN_ATOMIC_OK full_archive_refused=1 malformed_refused=1 direct_once=1 wild_legacy_equal=1");
}

#[cfg(all(test,feature="qa-creeper-native-pursuit"))]
#[test]
fn creeper_native_pursuit_actual_move_obeys_selected_player(){
    use crate::{chunk::ChunkPos,block::{AIR,STONE},creeper_entity_native::AiInput,
        creeper_target_native::{Candidate,Observation},creeper_float_native::Contact,slime_spawn::NaturalDraws};
    let mut world=World::new(81);world.ensure_chunk(ChunkPos::new(0,0));
    for x in 1..15{for z in 1..15{world.set_block_quiet(IVec3::new(x,249,z),STONE);for y in 250..254{world.set_block_quiet(IVec3::new(x,y,z),AIR);}}}
    let at=Vec3::new(5.5,250.,5.5);let player=Vec3::new(10.5,250.,5.5);
    let mut m=Mob::new(MobKind::Creeper,at,711);let mut init=crate::slime_spawn::SchedulerRandom::direct_reference_seed(5);
    assert!(crate::creeper_finalize::apply(&mut m,&mut init));m.positive_ordinary_spawn();m.think_timer=10.;m.state=MobState::Idle;
    assert!(m.attach_native_creeper_entity(1));
    struct Draw(u32);
    impl NaturalDraws for Draw{fn unit(&mut self)->Option<f32>{panic!("dry float shouldn't draw")}fn bounded(&mut self,n:u32)->Option<u32>{assert_eq!(n,5);Some(self.0)}}
    let input=AiInput{candidate:Candidate::Known(Observation{identity:1,can_attack:true,distance_sq:25.,visible:true,visibility:1.}),
        contact:Some(Contact{water:0.,lava:0.}),current_follow:m.native_creeper_traits().unwrap().follow_range(),eye_height:1.45,
        target_control:true,move_control:true,jump_control:true};
    assert!(!m.native_creeper_ai_step(1,input,&mut Draw(1)).unwrap().target.started);
    let mut mobs=vec![m];let out=update_mobs(&mut mobs,&world,player,true,0.,0.05);
    assert_eq!(mobs[0].state,MobState::Idle);assert_eq!(mobs[0].pos.x,at.x);assert!(out.creeper_ignited.is_empty());
    let before=mobs[0].pos.x;
    assert!(mobs[0].native_creeper_ai_step(2,input,&mut Draw(0)).unwrap().target.target.is_none()); // alternate
    assert!(mobs[0].native_creeper_ai_step(3,input,&mut Draw(0)).unwrap().target.started);
    let out=update_mobs(&mut mobs,&world,player,true,0.,0.05);
    assert_eq!(mobs[0].state,MobState::Chase);assert!(mobs[0].pos.x>before);assert!(out.creeper_ignited.is_empty());
    // No generic radius bypass when player loses eligibility; no normal
    // legacy fuse for this attached source. Unattached legacy still moves.
    let before=mobs[0].pos.x;mobs[0].vel.x=0.;mobs[0].state=MobState::Idle;
    let _=update_mobs(&mut mobs,&world,player,false,0.,0.05);assert_eq!(mobs[0].pos.x,before);
    let mut legacy=vec![Mob::new(MobKind::Creeper,at,772)];let _=update_mobs(&mut legacy,&world,player,true,0.,0.05);
    assert_eq!(legacy[0].state,MobState::Chase);assert!(legacy[0].pos.x>at.x);
    println!("CREEPER_NATIVE_PURSUIT_OK no_acquisition_no_move=1 actual_selected_moves=1 no_legacy_fuse=1 ineligible_no_pursuit=1 legacy_unchanged=1");
}

#[cfg(all(test,feature="qa-goat-source-horn"))]
#[test]
fn goat_source_horn_real_ram_terminal_receipt(){
    use crate::block::{self,BlockId};
    fn case(bottom:BlockId,above:BlockId,horns:u8,juvenile:bool)->(u8,usize){
        let mut w=World::new(20);
        for x in 5..=13{for z in 5..=13{
            w.set_block_quiet(IVec3::new(x,100,z),block::GRASS);
            for y in 101..=104{w.set_block_quiet(IVec3::new(x,y,z),block::AIR);}
        }}
        w.set_block_quiet(IVec3::new(9,101,8),bottom);w.set_block_quiet(IVec3::new(9,102,8),above);
        let mut m=Mob::new(MobKind::Goat,Vec3::new(8.5,101.,8.5),21);
        assert!(m.select_goat_source_horn_qa());m.goat_horns=horns;
        m.goat_ram_left=1.4;m.goat_ram_dir=Vec3::new(1.,0.,0.);m.goat_ram_hit=false;
        if juvenile{m.breeding=crate::breeding::AnimalAge::Juvenile{until:24000};}
        let mut mobs=vec![m];let mut drops=Vec::new();let mut count=0;
        let player=Vec3::new(16.5,101.,8.5);
        for _ in 0..5{
            let out=update_mobs_full(&mut mobs,&w,player,false,0.5,0.05,false,None,None,None,None,&mut drops,
                crate::golfinho::PlayerWater::Dry,false,|_|{});
            count+=out.horn_drops.len();
        }
        (mobs[0].goat_horns(),count+drops.len())
    }
    assert_eq!(case(block::STONE,block::AIR,2,false),(1,1));
    assert_eq!(case(block::AIR,block::STONE,2,false),(1,1));
    assert_eq!(case(block::DIRT,block::DIRT,2,false),(2,0));
    assert_eq!(case(block::GLASS,block::GLASS,2,false),(2,0));
    assert_eq!(case(block::COBBLESTONE,block::COBBLESTONE,2,false),(2,0));
    assert_eq!(case(block::STONE,block::STONE,0,false),(0,0));
    assert_eq!(case(block::STONE,block::STONE,2,true),(2,0));
    println!("GOAT_SOURCE_HORN_RAM_OK actual_update=1 bottom_and_above=1 untagged_no_horn=3 no_horns_no_drop=1 juvenile_no_drop=1 once=1");
}

#[cfg(all(test,feature="qa-goat-horn-atomic"))]
#[test]
fn goat_source_horn_atomic_archive_refusal(){
    use crate::{drops::{DroppedItem,DROP_ARCHIVE_LIMIT},math::Vec3,item::{ItemStack,ITEM_GOAT_HORN}};
    let mut w=World::new(20);
    for x in 5..=13{for z in 5..=13{
        w.set_block_quiet(IVec3::new(x,100,z),crate::block::GRASS);
        for y in 101..=104{w.set_block_quiet(IVec3::new(x,y,z),crate::block::AIR);}
    }}
    w.set_block_quiet(IVec3::new(9,101,8),crate::block::STONE);
    let stack=ItemStack::new(&ItemRegistry::new(),ITEM_GOAT_HORN,1);
    let item=DroppedItem::new(stack,Vec3::new(6.5,101.,6.5),Vec3::ZERO);
    let mut m=Mob::new(MobKind::Goat,Vec3::new(8.5,101.,8.5),21);
    assert!(m.arm_goat_ram_fixture(Vec3::new(1.,0.,0.)));let initial=m.goat_horns();
    let mut mobs=vec![m];let mut drops=vec![item;DROP_ARCHIVE_LIMIT];
    let player=Vec3::new(16.5,101.,8.5);
    let out=update_mobs_full(&mut mobs,&w,player,false,0.5,0.05,false,None,None,None,None,&mut drops,
        crate::golfinho::PlayerWater::Dry,false,|_|{});
    assert_eq!(mobs[0].goat_horns(),initial);assert_eq!(drops.len(),DROP_ARCHIVE_LIMIT);assert!(out.horn_drops.is_empty());
    drops.clear();drops.push(DroppedItem{age:f32::NAN,..item});
    mobs[0].pos=Vec3::new(8.5,101.,8.5);assert!(mobs[0].arm_goat_ram_fixture(Vec3::new(1.,0.,0.)));
    let out=update_mobs_full(&mut mobs,&w,player,false,0.5,0.05,false,None,None,None,None,&mut drops,
        crate::golfinho::PlayerWater::Dry,false,|_|{});
    assert_eq!(mobs[0].goat_horns(),initial);assert_eq!(drops.len(),1);assert!(out.horn_drops.is_empty());
    drops.clear();mobs[0].pos=Vec3::new(8.5,101.,8.5);assert!(mobs[0].arm_goat_ram_fixture(Vec3::new(1.,0.,0.)));
    let out=update_mobs_full(&mut mobs,&w,player,false,0.5,0.05,false,None,None,None,None,&mut drops,
        crate::golfinho::PlayerWater::Dry,false,|_|{});
    assert_eq!(mobs[0].goat_horns(),initial-1);assert_eq!(drops.len(),1);assert_eq!(drops[0].stack.item,ITEM_GOAT_HORN);
    assert!(out.horn_drops.is_empty());
    println!("GOAT_HORN_ATOMIC_OK full_archive_refused=1 invalid_archive_refused=1 horn_and_drop_once=1 no_legacy_double_receipt=1");
}

#[cfg(all(test,feature="qa-goat-runup-movement"))]
#[test]
fn goat_runup_real_body_tick_and_target_replan(){
    use crate::{block::{STONE,AIR},mobs_restantes::{goat_runup_movement::Event,ram_policy}};
    let mut world=World::new(73);world.generate_area(crate::chunk::ChunkPos::new(0,0),1);
    for x in -6..=22{for z in -6..=22{for y in 219..224{
        world.set_block_quiet(IVec3::new(x,y,z),if y==219{STONE}else{AIR});
    }}}
    let mut goat=Mob::new(MobKind::Goat,Vec3::new(2.5,220.,10.5),21);
    let horns=goat.goat_horns();let target=IVec3::new(8,220,8);
    let mut s=goat.start_goat_runup(&world,target,0,|_|true).unwrap();
    assert_eq!(goat.tick_goat_runup(&world,&mut s,target,2,|_|true),Event::ClockGap);
    assert_eq!(goat.tick_goat_runup(&world,&mut s,target,0,|_|true),Event::ClockGap);
    let mut n=0;let mut reached=None;let mut moved=false;
    while n<80{
        n+=1;let old=goat.pos;let e=goat.tick_goat_runup(&world,&mut s,target,n,|_|true);
        let d=(goat.pos-old).length();assert!(d<=goat.def().speed*ram_policy::PREPARE_SPEED_MULTIPLIER*0.05+0.01);moved|=d>0.001;
        match e{Event::Approaching=>{},Event::Preparing=>{reached=Some(n);break;},other=>panic!("unexpected {other:?}")}
    }
    let reached=reached.expect("actual body reached run-up");assert!(moved);assert!(goat.goat_preparing());
    // Move target before wind-up finishes; old timestamp cannot authorize launch.
    let changed=IVec3::new(8,220,9);n+=1;
    assert_eq!(goat.tick_goat_runup(&world,&mut s,changed,n,|_|true),Event::Replanned);
    assert!(!goat.goat_preparing());
    let mut again=None;let mut ready=None;
    while n<u64::from(ram_policy::PREPARE_TIMEOUT)-1{
        n+=1;
        match goat.tick_goat_runup(&world,&mut s,changed,n,|_|true){
            Event::Approaching=>{},Event::Preparing=>{again.get_or_insert(n);},
            Event::Ready(dir)=>{assert!(dir.x.is_finite()&&dir.z.is_finite());ready=Some(n);break;},
            other=>panic!("unexpected {other:?}"),
        }
    }
    let again=again.expect("reached new run-up");
    assert_eq!(ready,Some(again+20));assert!(again>reached);assert_eq!(s.replans,1);
    assert_eq!(goat.tick_goat_runup(&world,&mut s,changed,n+1,|_|true),Event::Refused);
    assert_eq!(goat.goat_horns(),horns);assert!(!goat.goat_ramming());
    println!("GOAT_RUNUP_MOVEMENT_OK actual_body=1 max_step=1 moved_target_replan=1 windup20=1 one_ready=1 no_fake_ram=1");
}

#[cfg(all(test,feature="qa-goat-ram-terminal"))]
#[test]
fn goat_ram_actual_body_hit_and_stone_dirt_terminal(){
    use crate::{block::{STONE,DIRT,AIR},mobs_restantes::{goat_runup_movement::Event as Prep,goat_ram_terminal::{Event,Reason}},vehicle};
    let mk_world=||{
        let mut w=World::new(73);w.generate_area(crate::chunk::ChunkPos::new(0,0),1);
        for x in -6..=22{for z in -6..=22{for y in 219..224{
            w.set_block_quiet(IVec3::new(x,y,z),if y==219{STONE}else{AIR});
        }}}w
    };
    let ready=|w:&World|{
        let mut goat=Mob::new(MobKind::Goat,Vec3::new(2.5,220.,10.5),21);
        let target=IVec3::new(8,220,8);let mut s=goat.start_goat_runup(w,target,0,|_|true).unwrap();
        for n in 1..160u64{
            match goat.tick_goat_runup(w,&mut s,target,n,|_|true){
                Prep::Ready(_)=>{
                    let r=goat.begin_goat_ram(&mut s).unwrap();assert!(goat.begin_goat_ram(&mut s).is_none());
                    return(goat,r);
                },
                Prep::Approaching|Prep::Preparing=>{},
                e=>panic!("unexpected prep {e:?}"),
            }
        }
        panic!("windup not ready")
    };
    for wall in [None,Some(STONE),Some(DIRT)]{
        let mut w=mk_world();let(mut goat,mut r)=ready(&w);
        let horns=goat.goat_horns();let mut drops=Vec::new();let t=r.last;
        if let Some(b)=wall{
            // Insert obstruction AFTER ready receipt; the source run-up
            // corridor was valid until the actual ram.
            let at=(goat.pos+r.dir*3.).block_pos();
            for y in at.y..at.y+2{w.set_block_quiet(IVec3::new(at.x,y,at.z),b);}
        }
        let target=wall.is_none().then(||vehicle::body(Vec3::new(8.5,220.,8.5),0.3,1.8));
        assert_eq!(goat.tick_goat_ram(&w,&mut r,t+2,target,&mut drops,|_|true,|_|panic!("gap cannot draw")),Event::ClockGap);
        let mut terminal=None;let mut draws=0;
        for n in t+1..=t+200{
            let e=goat.tick_goat_ram(&w,&mut r,n,target,&mut drops,|_|true,|b|{draws+=1;assert!(b==5401||b==201);Some(0)});
            if let Event::Finished{reason,cooldown}=e{assert_eq!(cooldown,if goat.goat_screaming(){100}else{600});terminal=Some((n,reason));break;}
            assert_eq!(e,Event::Running);
        }
        let(n,reason)=terminal.expect("terminal");
        assert_eq!(draws,1);assert_eq!(goat.tick_goat_ram(&w,&mut r,n+1,target,&mut drops,|_|true,|_|panic!("terminal cannot draw again")),Event::Refused);
        assert!(!goat.goat_ramming());
        match wall{
            None=>{assert!(matches!(reason,Reason::Hit{raw_damage:2.,..}));assert_eq!(goat.goat_horns(),horns);assert!(drops.is_empty());},
            Some(b) if b==STONE=>{assert_eq!(reason,Reason::Horn{dropped:true});assert_eq!(goat.goat_horns(),horns-1);assert_eq!(drops.len(),1);},
            Some(_)=>{assert_eq!(reason,Reason::Blocked);assert_eq!(goat.goat_horns(),horns);assert!(drops.is_empty());},
        }
    }
    println!("GOAT_RAM_TERMINAL_OK actual_body=1 hit_receipt=1 tagged_horn=1 dirt_blocked=1 cooldown_once=1 no_replay=1");
}

#[cfg(all(test,feature="qa-parrot-body"))]
#[test]
fn parrot_native_selected_body_interacts_with_real_effects(){
    use crate::{item::{Inventory,ItemStack,ITEM_SEEDS,ITEM_COOKIE},parrot_contract::{UseContext,UseResult,Variant}};
    let p=Vec3::new(8.5,141.,8.5);let mut m=Mob::new_selected_parrot(p,912001,|b|{assert_eq!(b,5);Some(3)}).unwrap();
    assert_eq!(m.kind,MobKind::Parrot);assert_eq!(m.id,912001);assert_eq!(m.parrot_variant,Variant::YellowBlue);
    assert_eq!(m.health,6.);assert_eq!(m.def().half_width,0.25);assert_eq!(m.def().height,0.9);
    let reg=ItemRegistry::new();let mut inv=Inventory::new();inv.slots[0]=Some(ItemStack::new(&reg,ITEM_SEEDS,2));
    let ctx=UseContext{creative:false,owned_by_actor:true,grounded:true,invulnerable:false};
    assert_eq!(m.parrot_held_interact(&mut inv,&reg,ctx,|_|Some(9)),UseResult::TameAttempt{success:false,debited:true});
    assert!(!m.parrot_tamed);assert_eq!(inv.slots[0].unwrap().count,1);
    assert_eq!(m.parrot_held_interact(&mut inv,&reg,ctx,|_|Some(0)),UseResult::TameAttempt{success:true,debited:true});
    assert!(m.parrot_tamed);assert_eq!(inv.slots[0],None);
    assert_eq!(m.parrot_held_interact(&mut inv,&reg,ctx,|_|panic!("already tame")),UseResult::Sit{ordered:true});
    assert!(m.parrot_sitting);
    inv.slots[0]=Some(ItemStack::new(&reg,ITEM_COOKIE,2));
    let out=m.parrot_held_interact(&mut inv,&reg,UseContext{invulnerable:true,..ctx},|_|panic!("cookie"));
    assert_eq!(out,UseResult::Cookie{poison_ticks:900,request_lethal_damage:false,debited:true});
    assert_eq!(m.effects.get(EffectKind::Poison).unwrap().remaining,45.);
    assert_eq!(m.health,6.);
    assert_eq!(m.parrot_held_interact(&mut inv,&reg,ctx,|_|panic!("cookie")),UseResult::Cookie{poison_ticks:900,request_lethal_damage:true,debited:true});
    assert!(m.health<=0.);assert!(m.effects.has(EffectKind::Poison));assert_eq!(inv.slots[0],None);
    let mut cow=Mob::new(MobKind::Cow,p,912002);
    inv.slots[0]=Some(ItemStack::new(&reg,ITEM_SEEDS,1));let before=inv.clone();
    assert_eq!(cow.parrot_held_interact(&mut inv,&reg,ctx,|_|panic!("wrong entity")),UseResult::Refused);assert_eq!(inv,before);
    println!("PARROT_NATIVE_BODY_OK source_width_height=1 variant=1 mob_health=1 actual_inventory=1 actual_poison900=1 actual_hurt=1 no_spawn_or_save=1");
}

#[cfg(all(test,feature="qa-parrot-flight"))]
#[test]
fn parrot_selected_native_flight_follow_hysteresis_and_collision(){
    use crate::{parrot_contract::flight::{Flight,Event},block::{AIR,STONE}};
    let mut w=World::new(73);w.generate_area(crate::chunk::ChunkPos::new(0,0),1);
    for x in -6..22{for z in -6..22{for y in 220..225{w.set_block_quiet(IVec3::new(x,y,z),AIR);}}}
    let p=Vec3::new(2.5,221.,8.5);let mut m=Mob::new_selected_parrot(p,914001,|_|Some(2)).unwrap();
    m.parrot_tamed=true;let mut f=Flight::new(m.id,0);
    let close=p+Vec3::new(4.9,0.,0.);
    assert_eq!(m.tick_selected_parrot_follow(&w,&mut f,1,close,true,|_|true),Event::Idle);
    let target=p+Vec3::new(6.,0.,0.);
    assert_eq!(m.tick_selected_parrot_follow(&w,&mut f,1,target,true,|_|true),Event::ClockGap);
    let mut near=false;let mut t=1;
    while t<70{t+=1;let old=m.pos;let e=m.tick_selected_parrot_follow(&w,&mut f,t,target,true,|_|true);
        assert!((m.pos-old).length()<=0.201);
        match e{Event::Moved=>{},Event::NearOwner=>{near=true;break;},other=>panic!("unexpected {other:?}")}
    }
    assert!(near);assert!((m.pos-target).length()<=1.0);
    let old=m.pos;m.parrot_sitting=true;t+=1;
    assert_eq!(m.tick_selected_parrot_follow(&w,&mut f,t,target+Vec3::new(6.,0.,0.),true,|_|true),Event::Idle);assert_eq!(m.pos,old);
    m.parrot_sitting=false;
    let target=m.pos+Vec3::new(-6.,0.,0.);
    let near_wall=(m.pos+Vec3::new(-0.6,0.,0.)).block_pos();
    for y in near_wall.y..=near_wall.y+1{w.set_block_quiet(IVec3::new(near_wall.x,y,near_wall.z),STONE);}
    let mut blocked=false;for _ in 0..8{t+=1;if m.tick_selected_parrot_follow(&w,&mut f,t,target,true,|_|true)==Event::Blocked{blocked=true;break;}}
    assert!(blocked);
    let old=m.pos;t+=1;
    assert_eq!(m.tick_selected_parrot_follow(&w,&mut f,t,old+Vec3::new(20.,0.,0.),true,|_|true),Event::Remote);assert_eq!(m.pos,old);
    assert!(m.parrot_ride_ticks>20);println!("PARROT_FLIGHT_SELECTED_OK actual_body=1 start5_stop1=1 max_step=1 sit_stop=1 collision=1 remote_no_teleport=1 tick_once=1 no_default=1");
}

#[cfg(all(test,feature="qa-ocelot-body"))]
#[test]
fn ocelot_native_selected_body_real_inventory_no_cat_conversion(){
    use crate::{item::{Inventory,ItemStack,ITEM_COD,ITEM_SALMON},ocelot_contract::{UseContext,UseResult}};
    let p=Vec3::new(8.5,141.,8.5);
    assert!(Mob::new_selected_ocelot(p,2).is_none());assert!(Mob::new_selected_ocelot(Vec3::new(f32::NAN,1.,1.),931001).is_none());
    let mut m=Mob::new_selected_ocelot(p,931001).unwrap();
    assert_eq!(m.def().half_width,0.30);assert_eq!(m.def().height,0.70);
    assert_eq!(m.def().damage,3.);assert_eq!(m.health,10.);assert_eq!(m.kind,MobKind::Ocelot);
    let reg=ItemRegistry::new();let mut inv=Inventory::new();inv.slots[0]=Some(ItemStack::new(&reg,ITEM_COD,2));
    let ctx=UseContext{creative:false,temptation_running:Some(true),squared_distance:8.999};
    assert_eq!(m.ocelot_held_interact(&mut inv,&reg,ctx,|n|{assert_eq!(n,3);Some(2)}),UseResult::TrustAttempt{success:false,debited:true});
    assert!(!m.ocelot_trusting);assert_eq!(inv.slots[0].unwrap().count,1);
    assert_eq!(m.ocelot_held_interact(&mut inv,&reg,ctx,|_|Some(0)),UseResult::TrustAttempt{success:true,debited:true});
    assert!(m.ocelot_trusting);assert_eq!(m.kind,MobKind::Ocelot);assert_eq!(m.id,931001);assert_eq!(inv.slots[0],None);
    inv.slots[0]=Some(ItemStack::new(&reg,ITEM_SALMON,1));let before=inv.clone();
    assert_eq!(m.ocelot_held_interact(&mut inv,&reg,ctx,|_|panic!("permanent trust")),UseResult::AnimalFood);
    let mut c=Mob::new(MobKind::Cat,p,931003);
    assert_eq!(c.ocelot_held_interact(&mut inv,&reg,ctx,|_|panic!("distinct animal")),UseResult::Refused);
    assert_eq!(inv,before);
    println!("OCELOT_NATIVE_BODY_OK width_06_height_07=1 health10=1 attack3=1 actual_inventory=1 permanent_trust=1 no_cat_conversion=1 no_ordinary_spawn_save=1");
}

#[cfg(all(test,feature="qa-ocelot-breed-core"))]
#[test]
fn ocelot_baby_source_dimensions_follow_native_age_boundary(){
    let mut m=Mob::new_selected_ocelot(Vec3::new(2.,220.,2.),931001).unwrap();
    assert_eq!((m.def().half_width,m.def().height,m.visual_scale()),(0.30,0.70,1.));
    m.ocelot_reproduction=crate::ocelot_breed::Lifecycle::baby();
    assert!(m.is_juvenile());assert_eq!((m.def().half_width,m.def().height,m.visual_scale()),(0.15,0.35,0.5));
    assert!((m.aabb().max.y-m.aabb().min.y-0.35).abs()<0.0001);
    m.ocelot_reproduction.age=-1;assert!(m.ocelot_reproduction.tick());assert!(!m.is_juvenile());
    assert_eq!((m.def().half_width,m.def().height,m.visual_scale()),(0.30,0.70,1.));
    println!("OCELOT_BABY_DIMENSIONS_OK source_age_scale_half=1 native_aabb=1 age_boundary=1 adult_restored=1");
}

#[cfg(all(test,feature="qa-ocelot-breed-app"))]
#[test]
fn ocelot_court_motion_source_speed_real_wall_no_teleport(){
    use crate::chunk::ChunkPos;use crate::ocelot_ground::Event;use crate::block::{AIR,STONE};
    let mut w=World::new(936);w.generate_area(ChunkPos::new(0,0),1);
    for z in 1..=15{for x in 1..=15{for y in 219..223{w.set_block_quiet(IVec3::new(x,y,z),if y==219{STONE}else{AIR});}}}
    let origin=Vec3::new(5.5,220.,5.5);let partner=Vec3::new(11.5,220.,5.5);
    let mut m=Mob::new_selected_ocelot(origin,931101).unwrap();m.ocelot_reproduction.love=600;
    for _ in 0..20{let old=m.pos;assert_eq!(m.tick_selected_ocelot_court_motion(&w,partner,|_|true),Event::Tempted);assert!((m.pos-old).length()<=0.121);}
    assert!((m.pos.x-origin.x-2.4).abs()<0.02);
    let mut b=Mob::new_selected_ocelot(origin,931103).unwrap();b.ocelot_reproduction.love=600;
    for y in 220..223{w.set_block_quiet(IVec3::new(7,y,5),STONE);}
    let mut stopped=false;for _ in 0..40{if b.tick_selected_ocelot_court_motion(&w,partner,|_|true)==Event::Blocked{stopped=true;break;}}
    assert!(stopped&&b.pos.x<7.);println!("OCELOT_COURT_MOTION_OK source08=1 actual_ground=1 wall_refused=1 no_teleport=1");
}

#[cfg(all(test,feature="qa-spawn-egg-goat-native"))]
#[test]
fn spawn_egg_goat_selected_side_commits_only_native_drop(){
    use crate::{drops::{DroppedItem,DROP_ARCHIVE_LIMIT},item::{ItemStack,ITEM_GOAT_HORN},goat_egg_traits::Traits};
    let mut w=World::new(20);
    for x in 5..=13{for z in 5..=13{
        w.set_block_quiet(IVec3::new(x,100,z),crate::block::GRASS);
        for y in 101..=104{w.set_block_quiet(IVec3::new(x,y,z),crate::block::AIR);}
    }}
    w.set_block_quiet(IVec3::new(9,101,8),crate::block::STONE);
    let stack=ItemStack::new(&ItemRegistry::new(),ITEM_GOAT_HORN,1);
    let item=DroppedItem::new(stack,Vec3::new(6.5,101.,6.5),Vec3::ZERO);
    let mut m=Mob::new(MobKind::Goat,Vec3::new(8.5,101.,8.5),91);
    assert!(m.mark_goat_source(Traits{horns:2,screaming:true,baby:false,long_jump:500,ram:0}));
    assert!(m.arm_goat_ram_fixture(Vec3::new(1.,0.,0.)));
    let mut mobs=vec![m];let mut drops=vec![item;DROP_ARCHIVE_LIMIT];let player=Vec3::new(16.5,101.,8.5);
    let out=update_mobs_full(&mut mobs,&w,player,false,0.5,0.05,false,None,None,None,None,&mut drops,crate::golfinho::PlayerWater::Dry,false,|_|{});
    assert_eq!(mobs[0].goat_source_horn_mask(),Some(2));assert_eq!(drops.len(),DROP_ARCHIVE_LIMIT);assert!(out.horn_drops.is_empty());
    drops.clear();mobs[0].pos=Vec3::new(8.5,101.,8.5);assert!(mobs[0].arm_goat_ram_fixture(Vec3::new(1.,0.,0.)));
    let out=update_mobs_full(&mut mobs,&w,player,false,0.5,0.05,false,None,None,None,None,&mut drops,crate::golfinho::PlayerWater::Dry,false,|_|{});
    assert_eq!(mobs[0].goat_source_horn_mask(),Some(0));assert_eq!(mobs[0].goat_horns(),0);assert_eq!(drops.len(),1);assert_eq!(drops[0].stack.item,ITEM_GOAT_HORN);assert!(out.horn_drops.is_empty());
    assert!((100..=300).contains(&mobs[0].goat_source_traits_for_age(false).unwrap().ram));
    println!("SPAWN_EGG_GOAT_SIDE_DROP_OK actual_source_tag=1 full_archive_refusal=1 selected_right_once=1 source_scream_delay=1");
}

#[cfg(all(test,feature="qa-monster-mix-shared-cap"))]
#[test]
fn monster_shared_cap_special_spawner_unmodified(){
    use crate::chunk::{Chunk,ChunkPos};
    let seed=73;
    let p=(-16..=16).flat_map(|z|(-16..=16).map(move|x|(x*128,z*128)))
        .find_map(|(x,z)|crate::mineshaft::spawners_near(seed,x,z).into_iter().next()).expect("actual mineshaft plan");
    let mut world=World::new(seed);
    let cp=ChunkPos::from_world(p.x,p.z);
    for dz in -1..=1{for dx in -1..=1{let c=cp.offset(dx,dz);world.insert_chunk(Chunk::new(c));}}
    for dy in -1..=1{for dz in -2..=2{for dx in -2..=2{world.set_block_quiet(p+IVec3::new(dx,dy,dz),crate::block::AIR);}}}
    world.set_block_quiet(p,crate::block::CAVE_SPIDER_SPAWNER);
    let player=Vec3::new(p.x as f32+0.5,p.y as f32+1.,p.z as f32+0.5);
    let mut old=Spawner::new(seed);let mut gated=Spawner::new(seed);
    let a=old.tick_difficulty_passivos(&world,&[],player,-1.,3.,12,false).expect("actual cave spawn");
    let deny=|_:IVec3|false;
    let b=gated.tick_difficulty_passivos_surface(&world,&[],player,-1.,3.,12,false,Some((false,&deny))).expect("actual cave spawn unchanged");
    assert_eq!(a.kind,MobKind::CaveSpider);assert_eq!(a.kind,b.kind);assert_eq!(a.id,b.id);assert_eq!(a.pos,b.pos);
    assert_eq!(old.cave_spider_timer.to_bits(),gated.cave_spider_timer.to_bits());assert_eq!(old.rng,gated.rng);
    println!("MONSTER_SHARED_SPECIAL_OK exact_cave_spider_body=1 timer=1 rng=1 natural_denied=1");
}
