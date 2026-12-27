//! Cobre completo: conjunto clássico de construção/redstone com
//! oxidação em 4 estágios, cera de favo de mel e raspagem com
//! machado. Já existiam minério (15/236), cobre bruto, barra e o
//! bloco de cobre (2102, ferraria); as famílias das Câmaras QA
//! (1000+) são perfil experimental separado e não mudam aqui.
//! Código e desenho próprios; texturas dos arquivos do jogador em
//! runtime pelos nomes vanilla, com fallback procedural.
//!
//! IDs reservados desta frente: blocos e itens 2900..=2999.
//! Blocos usados 2900..=2982, itens 2900..=2965 (2907 livre).
//! Tiles novos no fim do atlas em 1208..=1245 (38 tiles).
//! Save: envelope condicional v119 (ver save/cobre_profile.rs),
//! só quando há bloco/item/estado novo; sem forçar legado.
//!
//! Layout de blocos (oxidação 0..3 no ID, exceto porta/alçapão):
//! - 2900..=2903 bloco de cobre (2102 é o estágio 0 legado)
//! - 2904..=2907 cobre cortado
//! - 2908..=2923 escada de cobre cortado (estágio*4 + direção)
//! - 2924..=2935 laje de cobre cortado (estágio*3 + posição)
//! - 2936..=2939 grade de cobre
//! - 2940..=2943 lâmpada apagada, 2944..=2947 acesa (por estágio)
//! - 2948..=2963 porta (mesma ordem da de carvalho)
//! - 2964..=2979 alçapão (mesma ordem do de carvalho)
//! - 2980 para-raios, 2981 para-raios energizado
//! - 2982 bloco de cobre bruto
//!
//! A cera não tem diferença visual no clássico, então mora num
//! mapa por posição no `World` (como a cor da vela), junto com a
//! oxidação da porta/alçapão — geometria (metade/aberto/direção)
//! vezes 4 estágios vezes cera não cabia nos 100 IDs. O mapa só
//! guarda entrada quando difere do padrão (sem cera, estágio 0).

use crate::block::BlockId;
use crate::item::ItemId;
use crate::math::IVec3;
use crate::world::World;
use std::collections::HashMap;

pub const BLOCO_FIRST: BlockId = BlockId(2900);
pub const CORTADO_FIRST: BlockId = BlockId(2904);
pub const ESCADA_FIRST: BlockId = BlockId(2908);
pub const LAJE_FIRST: BlockId = BlockId(2924);
pub const GRADE_FIRST: BlockId = BlockId(2936);
pub const LAMPADA_FIRST: BlockId = BlockId(2940);
pub const PORTA_FIRST: BlockId = BlockId(2948);
pub const ALCAPAO_FIRST: BlockId = BlockId(2964);
pub const PARA_RAIOS: BlockId = BlockId(2980);
pub const PARA_RAIOS_ON: BlockId = BlockId(2981);
pub const BLOCO_BRUTO: BlockId = BlockId(2982);
pub const LAST: BlockId = BLOCO_BRUTO;
/// Bloco de cobre original da ferraria: estágio 0 sem cera.
pub const BLOCO_LEGADO: BlockId = crate::ferraria::COPPER_BLOCK;

pub const ITEM_PARA_RAIOS: ItemId = ItemId(2964);
pub const ITEM_BLOCO_BRUTO: ItemId = ItemId(2965);
pub const ITEM_LAST: ItemId = ITEM_BLOCO_BRUTO;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Familia {
    Bloco,
    Cortado,
    Escada,
    Laje,
    Grade,
    Lampada,
    Porta,
    Alcapao,
}

impl Familia {
    pub const ALL: [Familia; 8] = [
        Familia::Bloco, Familia::Cortado, Familia::Escada, Familia::Laje,
        Familia::Grade, Familia::Lampada, Familia::Porta, Familia::Alcapao,
    ];
    /// Oxidação mora no ID (porta/alçapão guardam no mapa).
    fn oxidacao_no_id(self) -> bool {
        !matches!(self, Familia::Porta | Familia::Alcapao)
    }
    fn item_base(self) -> u16 {
        match self {
            Familia::Bloco => 2900,
            Familia::Cortado => 2908,
            Familia::Escada => 2916,
            Familia::Laje => 2924,
            Familia::Grade => 2932,
            Familia::Lampada => 2940,
            Familia::Porta => 2948,
            Familia::Alcapao => 2956,
        }
    }
}

/// Nomes pt-BR por família, estágio e cera (índice
/// `familia*8 + encerado*4 + estágio`), na ordem de `Familia::ALL`.
const NOMES: [&str; 64] = [
    "bloco de cobre", "bloco de cobre exposto", "bloco de cobre desgastado", "bloco de cobre oxidado",
    "bloco de cobre encerado", "bloco de cobre exposto encerado", "bloco de cobre desgastado encerado", "bloco de cobre oxidado encerado",
    "cobre cortado", "cobre cortado exposto", "cobre cortado desgastado", "cobre cortado oxidado",
    "cobre cortado encerado", "cobre cortado exposto encerado", "cobre cortado desgastado encerado", "cobre cortado oxidado encerado",
    "escada de cobre cortado", "escada de cobre cortado exposta", "escada de cobre cortado desgastada", "escada de cobre cortado oxidada",
    "escada de cobre cortado encerada", "escada de cobre cortado exposta encerada", "escada de cobre cortado desgastada encerada", "escada de cobre cortado oxidada encerada",
    "laje de cobre cortado", "laje de cobre cortado exposta", "laje de cobre cortado desgastada", "laje de cobre cortado oxidada",
    "laje de cobre cortado encerada", "laje de cobre cortado exposta encerada", "laje de cobre cortado desgastada encerada", "laje de cobre cortado oxidada encerada",
    "grade de cobre", "grade de cobre exposta", "grade de cobre desgastada", "grade de cobre oxidada",
    "grade de cobre encerada", "grade de cobre exposta encerada", "grade de cobre desgastada encerada", "grade de cobre oxidada encerada",
    "lampada de cobre", "lampada de cobre exposta", "lampada de cobre desgastada", "lampada de cobre oxidada",
    "lampada de cobre encerada", "lampada de cobre exposta encerada", "lampada de cobre desgastada encerada", "lampada de cobre oxidada encerada",
    "porta de cobre", "porta de cobre exposta", "porta de cobre desgastada", "porta de cobre oxidada",
    "porta de cobre encerada", "porta de cobre exposta encerada", "porta de cobre desgastada encerada", "porta de cobre oxidada encerada",
    "alcapao de cobre", "alcapao de cobre exposto", "alcapao de cobre desgastado", "alcapao de cobre oxidado",
    "alcapao de cobre encerado", "alcapao de cobre exposto encerado", "alcapao de cobre desgastado encerado", "alcapao de cobre oxidado encerado",
];

pub fn nome(familia: Familia, stage: u8, waxed: bool) -> &'static str {
    NOMES[familia as usize * 8 + usize::from(waxed) * 4 + stage.min(3) as usize]
}

/// Cores médias por estágio (hotbar/reserva e fallback).
pub const CORES: [[f32; 3]; 4] = [
    [0.85, 0.48, 0.32],
    [0.72, 0.50, 0.40],
    [0.42, 0.62, 0.55],
    [0.32, 0.66, 0.58],
];

pub fn bloco(stage: u8) -> BlockId { BlockId(BLOCO_FIRST.0 + stage.min(3) as u16) }
pub fn cortado(stage: u8) -> BlockId { BlockId(CORTADO_FIRST.0 + stage.min(3) as u16) }
pub fn escada(stage: u8, facing: u8) -> BlockId {
    BlockId(ESCADA_FIRST.0 + stage.min(3) as u16 * 4 + (facing % 4) as u16)
}
pub fn laje(stage: u8, position: u8) -> BlockId {
    BlockId(LAJE_FIRST.0 + stage.min(3) as u16 * 3 + position.min(2) as u16)
}
pub fn grade(stage: u8) -> BlockId { BlockId(GRADE_FIRST.0 + stage.min(3) as u16) }
pub fn lampada(stage: u8, lit: bool) -> BlockId {
    BlockId(LAMPADA_FIRST.0 + u16::from(lit) * 4 + stage.min(3) as u16)
}
pub fn porta(upper: bool, open: bool, facing: u8) -> BlockId {
    let group = u16::from(open) * 8 + u16::from(upper) * 4;
    BlockId(PORTA_FIRST.0 + group + (facing % 4) as u16)
}
pub fn alcapao(top: bool, open: bool, facing: u8) -> BlockId {
    let group = u16::from(open) * 8 + u16::from(top) * 4;
    BlockId(ALCAPAO_FIRST.0 + group + (facing % 4) as u16)
}

/// Família e estágio guardado no ID (`None` no estágio de
/// porta/alçapão, que mora no mapa; e fora do conjunto).
pub fn familia_de(id: BlockId) -> Option<(Familia, Option<u8>)> {
    let some = |f: Familia, s: u16| Some((f, Some(s as u8)));
    match id.0 {
        x if x == BLOCO_LEGADO.0 => some(Familia::Bloco, 0),
        2900..=2903 => some(Familia::Bloco, id.0 - 2900),
        2904..=2907 => some(Familia::Cortado, id.0 - 2904),
        2908..=2923 => some(Familia::Escada, (id.0 - 2908) / 4),
        2924..=2935 => some(Familia::Laje, (id.0 - 2924) / 3),
        2936..=2939 => some(Familia::Grade, id.0 - 2936),
        2940..=2947 => some(Familia::Lampada, (id.0 - 2940) % 4),
        2948..=2963 => Some((Familia::Porta, None)),
        2964..=2979 => Some((Familia::Alcapao, None)),
        _ => None,
    }
}

pub fn is_cobre(id: BlockId) -> bool {
    familia_de(id).is_some() || matches!(id, PARA_RAIOS | PARA_RAIOS_ON | BLOCO_BRUTO)
}
/// Oxida com o tempo (todas as famílias; para-raios e bloco
/// bruto não oxidam, como no clássico).
pub fn oxidavel(id: BlockId) -> bool { familia_de(id).is_some() }
pub fn is_porta(id: BlockId) -> bool { (PORTA_FIRST.0..PORTA_FIRST.0 + 16).contains(&id.0) }
pub fn is_alcapao(id: BlockId) -> bool { (ALCAPAO_FIRST.0..ALCAPAO_FIRST.0 + 16).contains(&id.0) }
pub fn is_lampada(id: BlockId) -> bool { (LAMPADA_FIRST.0..LAMPADA_FIRST.0 + 8).contains(&id.0) }
pub fn lampada_acesa(id: BlockId) -> Option<bool> {
    is_lampada(id).then(|| id.0 >= LAMPADA_FIRST.0 + 4)
}
/// Luz da lâmpada acesa por estágio (clássico 15/12/8/4).
pub fn lampada_luz(stage: u8) -> u8 { [15, 12, 8, 4][stage.min(3) as usize] }
pub fn is_para_raios(id: BlockId) -> bool { matches!(id, PARA_RAIOS | PARA_RAIOS_ON) }

/// Item da família/estágio/cera. O bloco estágio 0 sem cera é o
/// item antigo da ferraria (2140), para não duplicar.
pub fn item(familia: Familia, stage: u8, waxed: bool) -> ItemId {
    let stage = stage.min(3);
    if familia == Familia::Bloco {
        if stage == 0 && !waxed {
            return crate::item::ITEM_COPPER_BLOCK;
        }
        // 2900..=2902 estágios 1..3, 2903..=2906 encerados 0..3.
        return ItemId(if waxed { 2903 + stage as u16 } else { 2899 + stage as u16 });
    }
    ItemId(familia.item_base() + u16::from(waxed) * 4 + stage as u16)
}

pub fn item_info(id: ItemId) -> Option<(Familia, u8, bool)> {
    if id == crate::item::ITEM_COPPER_BLOCK {
        return Some((Familia::Bloco, 0, false));
    }
    match id.0 {
        2900..=2902 => Some((Familia::Bloco, (id.0 - 2899) as u8, false)),
        2903..=2906 => Some((Familia::Bloco, (id.0 - 2903) as u8, true)),
        _ => Familia::ALL[1..].iter().find_map(|&f| {
            let d = id.0.checked_sub(f.item_base())?;
            (d < 8).then_some((f, (d % 4) as u8, d >= 4))
        }),
    }
}

/// Bloco canônico que o item coloca (a casca escolhe direção,
/// metade e aplica estágio/cera da porta/alçapão no mapa).
pub fn places(id: ItemId) -> Option<BlockId> {
    if id == ITEM_PARA_RAIOS {
        return Some(PARA_RAIOS);
    }
    if id == ITEM_BLOCO_BRUTO {
        return Some(BLOCO_BRUTO);
    }
    let (familia, stage, _) = item_info(id)?;
    Some(match familia {
        Familia::Bloco => bloco(stage),
        Familia::Cortado => cortado(stage),
        Familia::Escada => escada(stage, 0),
        Familia::Laje => laje(stage, 0),
        Familia::Grade => grade(stage),
        Familia::Lampada => lampada(stage, false),
        Familia::Porta => porta(false, false, 0),
        Familia::Alcapao => alcapao(false, false, 0),
    })
}

/// Item canônico do bloco (pick/toque suave), sem cera: a casca
/// corrige estágio/cera da porta/alçapão pelo mapa quando mira.
pub fn item_for_block(id: BlockId) -> Option<ItemId> {
    if is_para_raios(id) {
        return Some(ITEM_PARA_RAIOS);
    }
    if id == BLOCO_BRUTO {
        return Some(ITEM_BLOCO_BRUTO);
    }
    let (familia, stage) = familia_de(id)?;
    Some(item(familia, stage.unwrap_or(0), false))
}

// ---- Estado por posição (cera + oxidação da porta/alçapão) ----
// Byte: bit0 = cera, bits1..2 = estágio (só porta/alçapão).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Estado {
    pub familia: Familia,
    pub stage: u8,
    pub waxed: bool,
}

pub fn estado(world: &World, pos: IVec3) -> Option<Estado> {
    let id = world.get_block(pos);
    let (familia, stage_id) = familia_de(id)?;
    let byte = world.cobre_estados.get(&pos).copied().unwrap_or(0);
    Some(Estado {
        familia,
        stage: stage_id.unwrap_or((byte >> 1) & 3),
        waxed: byte & 1 != 0,
    })
}

fn gravar_byte(world: &mut World, pos: IVec3, familia: Familia, stage: u8, waxed: bool) {
    let byte = u8::from(waxed)
        | if familia.oxidacao_no_id() { 0 } else { (stage.min(3) << 1) };
    if byte == 0 {
        world.cobre_estados.remove(&pos);
    } else {
        world.cobre_estados.insert(pos, byte);
    }
}

/// Troca o estágio no ID preservando a variante geométrica.
fn com_estagio(id: BlockId, stage: u8) -> BlockId {
    let stage = stage.min(3) as u16;
    match familia_de(id) {
        Some((Familia::Bloco, _)) => bloco(stage as u8),
        Some((Familia::Cortado, _)) => cortado(stage as u8),
        Some((Familia::Escada, _)) => escada(stage as u8, ((id.0 - 2908) % 4) as u8),
        Some((Familia::Laje, _)) => laje(stage as u8, ((id.0 - 2924) % 3) as u8),
        Some((Familia::Grade, _)) => grade(stage as u8),
        Some((Familia::Lampada, _)) => lampada(stage as u8, lampada_acesa(id).unwrap_or(false)),
        _ => id,
    }
}

/// Posições do conjunto na célula (porta = as duas metades).
fn celulas(world: &World, pos: IVec3) -> Vec<IVec3> {
    let id = world.get_block(pos);
    if is_porta(id) {
        let upper = (id.0 - PORTA_FIRST.0) / 4 % 2 == 1;
        let lower = if upper { pos + IVec3::new(0, -1, 0) } else { pos };
        vec![lower, lower + IVec3::new(0, 1, 0)]
    } else {
        vec![pos]
    }
}

/// Define estágio/cera do conjunto inteiro. Devolve as posições
/// alteradas (para remesh); vazio se não é cobre oxidável.
pub fn definir(world: &mut World, pos: IVec3, stage: u8, waxed: bool) -> Vec<IVec3> {
    let Some(atual) = estado(world, pos) else { return Vec::new() };
    let stage = stage.min(3);
    let mut changed = Vec::new();
    for cell in celulas(world, pos) {
        let id = world.get_block(cell);
        if familia_de(id).map(|(f, _)| f) != Some(atual.familia) {
            continue;
        }
        if atual.familia.oxidacao_no_id() {
            let next = com_estagio(id, stage);
            if next != id {
                world.set_block_quiet(cell, next);
            }
        }
        gravar_byte(world, cell, atual.familia, stage, waxed);
        changed.push(cell);
    }
    changed
}

/// Encerar com favo de mel: para a oxidação. False se já encerado
/// ou não é cobre oxidável.
pub fn encerar(world: &mut World, pos: IVec3) -> Option<Vec<IVec3>> {
    let e = estado(world, pos)?;
    if e.waxed {
        return None;
    }
    Some(definir(world, pos, e.stage, true))
}

/// Raspar com machado (ou raio direto): tira a cera, senão volta
/// um estágio. False no estágio 0 sem cera.
pub fn raspar(world: &mut World, pos: IVec3) -> Option<Vec<IVec3>> {
    let e = estado(world, pos)?;
    if e.waxed {
        Some(definir(world, pos, e.stage, false))
    } else if e.stage > 0 {
        Some(definir(world, pos, e.stage - 1, false))
    } else {
        None
    }
}

/// Avança um estágio se puder (sem cera, abaixo do máximo).
pub fn oxidar_um(world: &mut World, pos: IVec3) -> Option<Vec<IVec3>> {
    let e = estado(world, pos)?;
    if e.waxed || e.stage >= 3 {
        return None;
    }
    Some(definir(world, pos, e.stage + 1, false))
}

/// Item que a célula dropa (estágio/cera certos). Laje dupla
/// dropa 2 pela tabela do bloco; aqui só o item.
pub fn drop_item(world: &World, pos: IVec3) -> Option<ItemId> {
    let e = estado(world, pos)?;
    Some(item(e.familia, e.stage, e.waxed))
}

/// Drop certo de um bloco já removido (explosão): estágio do ID
/// ou do byte do mapa (porta/alçapão), cera do byte.
pub fn drop_item_de(id: BlockId, byte: u8) -> Option<ItemId> {
    let (familia, stage_id) = familia_de(id)?;
    Some(item(familia, stage_id.unwrap_or((byte >> 1) & 3), byte & 1 != 0))
}

/// Aplica estágio/cera do item recém-colocado (porta/alçapão e
/// cera de qualquer família; estágio das outras já vai no ID).
pub fn aplicar_item(world: &mut World, pos: IVec3, id: ItemId) {
    let Some((familia, stage, waxed)) = item_info(id) else { return };
    if estado(world, pos).map(|e| e.familia) != Some(familia) {
        return;
    }
    definir(world, pos, stage, waxed);
}

// ---- Oxidação por random tick ----

/// Chance base por acerto do random tick (1 em N). O tick de
/// agricultura sorteia 128 posições/0,2 s num raio de 16: um
/// bloco isolado perto do jogador avança em média em ~3 h de
/// jogo por estágio — bem mais rápido que o clássico (meses),
/// para a pátina ser visível numa sessão, sem virar instantânea.
pub const OXIDACAO_UM_EM: u64 = 512;

/// Fator dos vizinhos (aproximação do clássico): cobre menos
/// oxidado por perto (Manhattan ≤ 4) segura a oxidação; estágio
/// 0 é 25% mais lento. Devolve o multiplicador 0..=1.
pub fn fator_vizinhos(world: &World, pos: IVec3, stage: u8) -> f32 {
    let (mut total, mut mesmo_ou_mais) = (0u32, 0u32);
    for dx in -4i32..=4 {
        for dy in -4i32..=4 {
            for dz in -4i32..=4 {
                if dx.abs() + dy.abs() + dz.abs() > 4 || (dx, dy, dz) == (0, 0, 0) {
                    continue;
                }
                let at = pos + IVec3::new(dx, dy, dz);
                if let Some(e) = estado(world, at) {
                    total += 1;
                    if e.stage >= stage {
                        mesmo_ou_mais += 1;
                    }
                }
            }
        }
    }
    let frac = (mesmo_ou_mais + 1) as f32 / (total + 1) as f32;
    let mut fator = frac * frac;
    if stage == 0 {
        fator *= 0.75;
    }
    fator
}

/// Um acerto de random tick nesta célula. `roll`/`roll2` vêm do
/// RNG do chamador; a varredura de vizinhos só roda quando o
/// primeiro sorteio passa (orçamento: quase nunca).
pub fn tentar_oxidar(world: &mut World, pos: IVec3, roll: u64, roll2: u64) -> Vec<IVec3> {
    let Some(e) = estado(world, pos) else { return Vec::new() };
    if e.waxed || e.stage >= 3 || roll % OXIDACAO_UM_EM != 0 {
        return Vec::new();
    }
    let fator = fator_vizinhos(world, pos, e.stage);
    if (roll2 % 1000) as f32 >= fator * 1000.0 {
        return Vec::new();
    }
    oxidar_um(world, pos).unwrap_or_default()
}

// ---- Atraso da porta/alçapão e pulso do para-raios ----

/// Atraso de abertura/fechamento por estágio, em ticks de jogo
/// (clássico: 0/2/4/6).
pub fn atraso(stage: u8) -> u16 { [0, 2, 4, 6][stage.min(3) as usize] }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Acao {
    Porta(bool),
    Alcapao(bool),
    ParaRaioDesligar,
}

#[derive(Clone, Copy, Debug)]
pub struct Pendente {
    pub pos: IVec3,
    pub acao: Acao,
    pub ticks: u16,
}

fn agendar(world: &mut World, pos: IVec3, acao: Acao, ticks: u16) -> Vec<IVec3> {
    // Um pendente por posição/ação: o comando novo substitui.
    world.cobre_pendentes.retain(|p| !(p.pos == pos && std::mem::discriminant(&p.acao) == std::mem::discriminant(&acao)));
    if ticks == 0 {
        return executar(world, pos, acao);
    }
    world.cobre_pendentes.push(Pendente { pos, acao, ticks });
    Vec::new()
}

fn executar(world: &mut World, pos: IVec3, acao: Acao) -> Vec<IVec3> {
    match acao {
        Acao::Porta(open) => {
            let id = world.get_block(pos);
            let Some((upper, _, facing)) = crate::block::door_info(id).filter(|_| is_porta(id))
            else { return Vec::new() };
            let lower = if upper { pos + IVec3::new(0, -1, 0) } else { pos };
            let top = lower + IVec3::new(0, 1, 0);
            let mut changed = Vec::new();
            for (cell, up) in [(lower, false), (top, true)] {
                if is_porta(world.get_block(cell)) {
                    world.set_block_quiet(cell, porta(up, open, facing));
                    changed.push(cell);
                }
            }
            changed
        }
        Acao::Alcapao(open) => {
            let id = world.get_block(pos);
            let Some((top, _, facing)) = crate::block::trapdoor_info(id).filter(|_| is_alcapao(id))
            else { return Vec::new() };
            world.set_block_quiet(pos, alcapao(top, open, facing));
            vec![pos]
        }
        Acao::ParaRaioDesligar => {
            if world.get_block(pos) == PARA_RAIOS_ON {
                world.set_block_quiet(pos, PARA_RAIOS);
                vec![pos]
            } else {
                Vec::new()
            }
        }
    }
}

/// Pede abrir/fechar a porta com o atraso do estágio. Devolve as
/// posições já alteradas (atraso 0) para remesh/som.
pub fn agendar_porta(world: &mut World, pos: IVec3, open: bool) -> Vec<IVec3> {
    let Some(e) = estado(world, pos).filter(|e| e.familia == Familia::Porta) else {
        return Vec::new();
    };
    agendar(world, pos, Acao::Porta(open), atraso(e.stage))
}

pub fn agendar_alcapao(world: &mut World, pos: IVec3, open: bool) -> Vec<IVec3> {
    let Some(e) = estado(world, pos).filter(|e| e.familia == Familia::Alcapao) else {
        return Vec::new();
    };
    agendar(world, pos, Acao::Alcapao(open), atraso(e.stage))
}

/// Alterna a porta na mão (clique direito), com atraso.
pub fn alternar_porta(world: &mut World, pos: IVec3) -> Option<Vec<IVec3>> {
    let id = world.get_block(pos);
    if !is_porta(id) {
        return None;
    }
    let (_, open, _) = crate::block::door_info(id)?;
    // Se já há pendente, alterna a partir do alvo dele.
    let alvo = world.cobre_pendentes.iter()
        .find(|p| p.pos == pos && matches!(p.acao, Acao::Porta(_)))
        .map(|p| match p.acao { Acao::Porta(o) => !o, _ => !open })
        .unwrap_or(!open);
    Some(agendar_porta(world, pos, alvo))
}

pub fn alternar_alcapao(world: &mut World, pos: IVec3) -> Option<Vec<IVec3>> {
    let id = world.get_block(pos);
    if !is_alcapao(id) {
        return None;
    }
    let (_, open, _) = crate::block::trapdoor_info(id)?;
    let alvo = world.cobre_pendentes.iter()
        .find(|p| p.pos == pos && matches!(p.acao, Acao::Alcapao(_)))
        .map(|p| match p.acao { Acao::Alcapao(o) => !o, _ => !open })
        .unwrap_or(!open);
    Some(agendar_alcapao(world, pos, alvo))
}

/// Avança os pendentes a 20 ticks/s. Devolve posições alteradas.
pub fn tick_pendentes(world: &mut World, dt: f32) -> Vec<IVec3> {
    if world.cobre_pendentes.is_empty() {
        world.cobre_relogio = 0.0;
        return Vec::new();
    }
    world.cobre_relogio += dt.min(0.25);
    let mut changed = Vec::new();
    while world.cobre_relogio >= 0.05 {
        world.cobre_relogio -= 0.05;
        let mut prontos = Vec::new();
        world.cobre_pendentes.retain_mut(|p| {
            p.ticks = p.ticks.saturating_sub(1);
            if p.ticks == 0 {
                prontos.push(*p);
                false
            } else {
                true
            }
        });
        for p in prontos {
            changed.extend(executar(world, p.pos, p.acao));
        }
        if world.cobre_pendentes.is_empty() {
            world.cobre_relogio = 0.0;
            break;
        }
    }
    changed
}

// ---- Para-raios ----

/// Raio de atração clássico (blocos, horizontal).
pub const PARA_RAIO_ALCANCE: i32 = 128;
/// Sinal 15 por 8 ticks de jogo, como no clássico.
pub const PARA_RAIO_TICKS: u16 = 8;

/// Para-raios que atrai um raio mirado em `strike`: o mais perto
/// dentro do alcance, com céu livre acima. `None` = cai onde mirou.
pub fn atrair_raio(world: &World, strike: IVec3) -> Option<IVec3> {
    world.para_raios.iter()
        .filter(|p| (p.x - strike.x).abs() <= PARA_RAIO_ALCANCE
            && (p.z - strike.z).abs() <= PARA_RAIO_ALCANCE
            && is_para_raios(world.get_block(**p))
            && world.get_light(**p + IVec3::new(0, 1, 0)).0 >= 15)
        .min_by_key(|p| (p.x - strike.x).pow(2) + (p.z - strike.z).pow(2))
        .copied()
}

/// Raio caiu no para-raios: energiza e agenda desligar.
pub fn disparar_para_raio(world: &mut World, pos: IVec3) -> Vec<IVec3> {
    if !is_para_raios(world.get_block(pos)) {
        return Vec::new();
    }
    world.set_block_quiet(pos, PARA_RAIOS_ON);
    world.cobre_pendentes.retain(|p| !(p.pos == pos && p.acao == Acao::ParaRaioDesligar));
    world.cobre_pendentes.push(Pendente { pos, acao: Acao::ParaRaioDesligar, ticks: PARA_RAIO_TICKS });
    vec![pos]
}

// ---- Tiles (1208..=1245, ver texture.rs) ----

pub fn tile_bloco(stage: u8) -> u16 {
    if stage == 0 { crate::texture::TILE_COPPER_BLOCK }
    else { crate::texture::TILE_COBRE_BLOCO_FIRST + stage.min(3) as u16 - 1 }
}
pub fn tile_cortado(stage: u8) -> u16 { crate::texture::TILE_COBRE_CORTADO_FIRST + stage.min(3) as u16 }
pub fn tile_grade(stage: u8) -> u16 { crate::texture::TILE_COBRE_GRADE_FIRST + stage.min(3) as u16 }
pub fn tile_lampada(stage: u8, lit: bool) -> u16 {
    crate::texture::TILE_COBRE_LAMPADA_FIRST + u16::from(lit) * 4 + stage.min(3) as u16
}
pub fn tile_porta(stage: u8, upper: bool) -> u16 {
    crate::texture::TILE_COBRE_PORTA_FIRST + u16::from(upper) * 4 + stage.min(3) as u16
}
pub fn tile_porta_item(stage: u8) -> u16 {
    crate::texture::TILE_COBRE_PORTA_ITEM_FIRST + stage.min(3) as u16
}
pub fn tile_alcapao(stage: u8) -> u16 { crate::texture::TILE_COBRE_ALCAPAO_FIRST + stage.min(3) as u16 }

/// Tile da célula para o meshing quando o estágio mora no mapa
/// (porta/alçapão); `None` = tile da definição do bloco.
pub fn tile_da_celula(id: BlockId, byte: u8) -> Option<u16> {
    let stage = (byte >> 1) & 3;
    if is_porta(id) {
        let upper = (id.0 - PORTA_FIRST.0) / 4 % 2 == 1;
        Some(tile_porta(stage, upper))
    } else if is_alcapao(id) {
        Some(tile_alcapao(stage))
    } else {
        None
    }
}

/// Estados do chunk para o snapshot de meshing (local, ordenado),
/// no padrão das cores de vela.
pub fn estados_do_chunk(world: &World, pos: crate::chunk::ChunkPos) -> Vec<([i32; 3], u8)> {
    if world.cobre_estados.is_empty() {
        return Vec::new();
    }
    let (ox, oz) = pos.origin();
    let mut out: Vec<([i32; 3], u8)> = world.cobre_estados.iter()
        .filter(|(at, _)| (0..16).contains(&(at.x - ox)) && (0..16).contains(&(at.z - oz)))
        .map(|(at, b)| ([at.x - ox, at.y, at.z - oz], *b))
        .collect();
    out.sort_unstable();
    out
}

impl World {
    pub fn cobre_estados(&self) -> &HashMap<IVec3, u8> { &self.cobre_estados }
    /// Restaura do save validando célula a célula (bloco oxidável
    /// residente); devolve quantos entraram.
    pub fn restore_cobre_estados(&mut self, estados: HashMap<IVec3, u8>) -> usize {
        self.cobre_estados = estados.into_iter()
            .filter(|(at, b)| *b != 0 && *b < 8 && self.is_resident(*at)
                && oxidavel(self.get_block(*at)))
            .collect();
        self.cobre_estados.len()
    }
    /// Reconstrói o conjunto de para-raios após carregar (varre só
    /// chunks editados residentes, como as velas acesas).
    pub fn rebuild_para_raios(&mut self) {
        self.para_raios.clear();
        let mut found = Vec::new();
        for chunk in self.chunks() {
            let cp = chunk.pos;
            if !chunk.edited {
                continue;
            }
            for y in 0..crate::chunk::WORLD_HEIGHT {
                for lz in 0..16 {
                    for lx in 0..16 {
                        if is_para_raios(chunk.get(lx, y, lz)) {
                            found.push(IVec3::new(cp.x * 16 + lx, y, cp.z * 16 + lz));
                        }
                    }
                }
            }
        }
        self.para_raios.extend(found);
    }
}

/// Fallback procedural dos tiles 1208..=1245 (desenho próprio,
/// 32×32): pátina por estágio sobre o motivo de cada família.
/// O pacote do jogador sobrescreve pelos nomes vanilla (texpack).
pub fn pixel(t: u16, x: i32, y: i32) -> [u8; 4] {
    use crate::texture as tex;
    let hash = |salt: u64| -> f32 {
        let mut h = (t as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ (x as i64 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
            ^ (y as i64 as u64).wrapping_mul(0x1656_6679_19E3_779D)
            ^ salt.wrapping_mul(0x85EB_CA6B);
        h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((h ^ (h >> 31)) % 10_000) as f32 / 10_000.0
    };
    let grain = |base: [f32; 3], salt: u64| -> [u8; 4] {
        let f = 0.86 + hash(salt) * 0.28;
        [
            (base[0] * f * 255.0).min(255.0) as u8,
            (base[1] * f * 255.0).min(255.0) as u8,
            (base[2] * f * 255.0).min(255.0) as u8,
            255,
        ]
    };
    // Estágio e família a partir do tile.
    let (familia, stage, lit) = if (tex::TILE_COBRE_BLOCO_FIRST..tex::TILE_COBRE_BLOCO_FIRST + 3).contains(&t) {
        (Familia::Bloco, (t - tex::TILE_COBRE_BLOCO_FIRST + 1) as u8, false)
    } else if (tex::TILE_COBRE_CORTADO_FIRST..tex::TILE_COBRE_CORTADO_FIRST + 4).contains(&t) {
        (Familia::Cortado, (t - tex::TILE_COBRE_CORTADO_FIRST) as u8, false)
    } else if (tex::TILE_COBRE_GRADE_FIRST..tex::TILE_COBRE_GRADE_FIRST + 4).contains(&t) {
        (Familia::Grade, (t - tex::TILE_COBRE_GRADE_FIRST) as u8, false)
    } else if (tex::TILE_COBRE_LAMPADA_FIRST..tex::TILE_COBRE_LAMPADA_FIRST + 8).contains(&t) {
        let d = t - tex::TILE_COBRE_LAMPADA_FIRST;
        (Familia::Lampada, (d % 4) as u8, d >= 4)
    } else if (tex::TILE_COBRE_PORTA_FIRST..tex::TILE_COBRE_PORTA_FIRST + 8).contains(&t) {
        (Familia::Porta, ((t - tex::TILE_COBRE_PORTA_FIRST) % 4) as u8, false)
    } else if (tex::TILE_COBRE_PORTA_ITEM_FIRST..tex::TILE_COBRE_PORTA_ITEM_FIRST + 4).contains(&t) {
        (Familia::Porta, (t - tex::TILE_COBRE_PORTA_ITEM_FIRST) as u8, true)
    } else if (tex::TILE_COBRE_ALCAPAO_FIRST..tex::TILE_COBRE_ALCAPAO_FIRST + 4).contains(&t) {
        (Familia::Alcapao, (t - tex::TILE_COBRE_ALCAPAO_FIRST) as u8, false)
    } else if t == tex::TILE_COBRE_PARA_RAIOS || t == tex::TILE_COBRE_PARA_RAIOS_ON {
        (Familia::Bloco, 0, t == tex::TILE_COBRE_PARA_RAIOS_ON)
    } else {
        // Bloco bruto: grumos de cobre sobre pedra escura.
        let grumo = hash(7100) > 0.62;
        return if grumo { grain([0.85, 0.48, 0.30], 7101) } else { grain([0.42, 0.36, 0.32], 7102) };
    };
    let base = CORES[stage as usize];
    let dark = [base[0] * 0.62, base[1] * 0.62, base[2] * 0.62];
    // Manchas de pátina adiantada nos estágios intermediários.
    let mancha = stage > 0 && stage < 3 && hash(7110) > 0.72;
    let patina = if mancha { CORES[(stage + 1) as usize] } else { base };
    match familia {
        Familia::Bloco => {
            let borda = x == 0 || y == 0 || x == 31 || y == 31;
            if borda { grain(dark, 7111) } else { grain(patina, 7112) }
        }
        Familia::Cortado | Familia::Escada | Familia::Laje => {
            // Placas 2×2 com junta escura, como o cortado clássico.
            let junta = x % 16 == 0 || y % 16 == 0 || x == 31 || y == 31;
            let relevo = (x % 16 == 1 || y % 16 == 1) && !junta;
            if junta { grain(dark, 7113) }
            else if relevo { grain([patina[0] * 1.12, patina[1] * 1.12, patina[2] * 1.12], 7114) }
            else { grain(patina, 7115) }
        }
        Familia::Grade => {
            // Moldura + travessas com vãos vazados.
            let moldura = x < 3 || y < 3 || x > 28 || y > 28;
            let travessa = (14..=17).contains(&x) || (14..=17).contains(&y);
            if moldura || travessa { grain(patina, 7116) } else { [0, 0, 0, 0] }
        }
        Familia::Lampada => {
            let moldura = x < 4 || y < 4 || x > 27 || y > 27 || x == 15 || x == 16 || y == 15 || y == 16;
            if moldura {
                grain(dark, 7117)
            } else if lit {
                let brilho = [1.0, 0.88, 0.70, 0.52][stage as usize];
                grain([1.0 * brilho, 0.82 * brilho, 0.45 * brilho], 7118)
            } else {
                grain([patina[0] * 0.55, patina[1] * 0.45, patina[2] * 0.35], 7119)
            }
        }
        Familia::Porta => {
            if lit {
                // Ícone do item: folha inteira com janela e maçaneta.
                let folha = (8..=23).contains(&x) && (2..=29).contains(&y);
                if !folha { return [0, 0, 0, 0]; }
                let janela = (11..=20).contains(&x) && (5..=12).contains(&y);
                let macaneta = (19..=21).contains(&x) && (16..=18).contains(&y);
                if janela { grain(dark, 7120) }
                else if macaneta { grain([0.25, 0.22, 0.20], 7121) }
                else { grain(patina, 7122) }
            } else {
                let painel = (5..=26).contains(&x) && (5..=26).contains(&y)
                    && !(8..=23).contains(&x) || (5..=26).contains(&y) && (x == 5 || x == 26);
                let janela = (11..=20).contains(&x) && (6..=13).contains(&y);
                if janela { grain(dark, 7123) }
                else if painel || x == 0 || x == 31 { grain(dark, 7124) }
                else { grain(patina, 7125) }
            }
        }
        Familia::Alcapao => {
            let moldura = x < 3 || y < 3 || x > 28 || y > 28;
            let ripa = y % 8 == 0;
            let vao = (6..=9).contains(&x) && (6..=25).contains(&y)
                || (22..=25).contains(&x) && (6..=25).contains(&y);
            if vao && !ripa { [0, 0, 0, 0] }
            else if moldura || ripa { grain(dark, 7126) }
            else { grain(patina, 7127) }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::AIR;

    fn mundo() -> World { World::new(4242) }
    const P: IVec3 = IVec3::new(8, 160, 8);

    #[test]
    fn cobre_ids_dentro_da_faixa_reservada() {
        assert_eq!(BLOCO_FIRST.0, 2900);
        assert!(LAST.0 <= 2999 && ITEM_LAST.0 <= 2999);
        for f in Familia::ALL {
            for stage in 0..4 {
                for waxed in [false, true] {
                    let id = item(f, stage, waxed);
                    if !(f == Familia::Bloco && stage == 0 && !waxed) {
                        assert!((2900..=2999).contains(&id.0), "{f:?} {stage} {waxed}");
                    }
                    assert_eq!(item_info(id), Some((f, stage, waxed)));
                    assert!(places(id).is_some());
                }
            }
        }
        // Tiles 1208..=1245 (38), sem deslocar o atlas existente.
        assert_eq!(crate::texture::TILE_COBRE_FIRST, (1208+crate::texture::ATLAS_PROFILE_OFFSET) as u16);
        assert_eq!(crate::texture::TILE_COBRE_LAST, (1245+crate::texture::ATLAS_PROFILE_OFFSET) as u16);
        assert_eq!(crate::texture::ATLAS_LAYERS, (1300+crate::texture::ATLAS_PROFILE_OFFSET) as u32+crate::texture::SPECIES_LOG_END_LAYERS as u32+crate::texture::END_CHORUS_EXTRA+crate::texture::COMMON_COMPOSTER_EXTRA+crate::texture::LILY_PAD_EXTRA+crate::texture::VINE_EXTRA); // +8 faixa Cidade Ancestral QA (1251..=1258) // +5 betula (abelha/mel)
    }

    #[test]
    fn cobre_oxidacao_avanca_e_encerrado_nao() {
        let mut w = mundo();
        w.set_block_quiet(P, bloco(0));
        // Sorteio que passa + vizinhos vazios (fator 0,75 no estágio 0).
        assert_eq!(tentar_oxidar(&mut w, P, 0, 0), vec![P]);
        assert_eq!(w.get_block(P), bloco(1));
        // Sorteio que falha não avança.
        assert!(tentar_oxidar(&mut w, P, 1, 0).is_empty());
        assert_eq!(w.get_block(P), bloco(1));
        // Encerado não oxida nem com sorteio bom.
        assert!(encerar(&mut w, P).is_some());
        assert!(tentar_oxidar(&mut w, P, 0, 0).is_empty());
        assert_eq!(estado(&w, P), Some(Estado { familia: Familia::Bloco, stage: 1, waxed: true }));
        // Bloco legado 2102 também oxida (vira o estágio 1 novo).
        assert!(raspar(&mut w, P).is_some(), "tira a cera antes");
        w.set_block_quiet(P, BLOCO_LEGADO);
        assert_eq!(tentar_oxidar(&mut w, P, 0, 0), vec![P]);
        assert_eq!(w.get_block(P), bloco(1));
        // Estágio máximo para.
        w.set_block_quiet(P, bloco(3));
        assert!(tentar_oxidar(&mut w, P, 0, 0).is_empty());
    }

    #[test]
    fn cobre_vizinho_menos_oxidado_segura() {
        let mut w = mundo();
        w.set_block_quiet(P, bloco(2));
        let isolado = fator_vizinhos(&w, P, 2);
        assert_eq!(isolado, 1.0);
        // Cercado de cobre novo: fator cai muito.
        for d in [IVec3::new(1, 0, 0), IVec3::new(-1, 0, 0), IVec3::new(0, 0, 1), IVec3::new(0, 0, -1)] {
            w.set_block_quiet(P + d, bloco(0));
        }
        let cercado = fator_vizinhos(&w, P, 2);
        assert!(cercado < 0.1, "fator {cercado}");
        // roll2 alto não passa com o fator baixo.
        assert!(tentar_oxidar(&mut w, P, 0, 999).is_empty());
        assert_eq!(w.get_block(P), bloco(2));
    }

    #[test]
    fn cobre_machado_raspa_cera_e_estagio() {
        let mut w = mundo();
        w.set_block_quiet(P, escada(3, 2));
        assert!(encerar(&mut w, P).is_some());
        assert!(encerar(&mut w, P).is_none(), "já encerado");
        // Primeira raspagem tira só a cera.
        assert!(raspar(&mut w, P).is_some());
        assert_eq!(estado(&w, P), Some(Estado { familia: Familia::Escada, stage: 3, waxed: false }));
        assert_eq!(w.get_block(P), escada(3, 2), "direção preservada");
        // Depois volta estágio a estágio até o 0, onde para.
        for stage in [2, 1, 0] {
            assert!(raspar(&mut w, P).is_some());
            assert_eq!(w.get_block(P), escada(stage, 2));
        }
        assert!(raspar(&mut w, P).is_none());
        assert!(w.cobre_estados().is_empty(), "mapa limpo no padrão");
    }

    #[test]
    fn cobre_porta_estado_no_mapa_e_drop_certo() {
        let mut w = mundo();
        let lower = P;
        let upper = P + IVec3::new(0, 1, 0);
        w.set_block_quiet(lower, porta(false, false, 1));
        w.set_block_quiet(upper, porta(true, false, 1));
        // Colocar item oxidado encerado grava as duas metades.
        aplicar_item(&mut w, lower, item(Familia::Porta, 3, true));
        assert_eq!(estado(&w, lower), Some(Estado { familia: Familia::Porta, stage: 3, waxed: true }));
        assert_eq!(estado(&w, upper), estado(&w, lower));
        assert_eq!(drop_item(&w, lower), Some(item(Familia::Porta, 3, true)));
        // Oxidação forçada não passa do máximo nem com cera.
        assert!(oxidar_um(&mut w, lower).is_none());
        assert!(raspar(&mut w, upper).is_some(), "raspa a cera pela metade de cima");
        assert_eq!(estado(&w, lower).unwrap().waxed, false);
        assert!(oxidar_um(&mut w, lower).is_none(), "já no máximo");
        assert!(raspar(&mut w, lower).is_some());
        assert_eq!(estado(&w, upper).unwrap().stage, 2);
        // Quebrar limpa o mapa (hook do set_block).
        w.set_block_quiet(lower, AIR);
        assert!(!w.cobre_estados().contains_key(&lower));
    }

    #[test]
    fn cobre_lampada_luz_por_estagio() {
        assert_eq!([0, 1, 2, 3].map(lampada_luz), [15, 12, 8, 4]);
        let reg = crate::block::BlockRegistry::new();
        for stage in 0..4 {
            assert_eq!(reg.get(lampada(stage, true)).emission, lampada_luz(stage));
            assert_eq!(reg.get(lampada(stage, false)).emission, 0);
            assert_eq!(reg.get(lampada(stage, true)).drop,
                Some((item(Familia::Lampada, stage, false), 1, 1)));
        }
    }

    #[test]
    fn cobre_porta_abre_mais_lento_oxidada() {
        assert_eq!([0, 1, 2, 3].map(atraso), [0, 2, 4, 6]);
        let mut w = mundo();
        w.set_block_quiet(P, porta(false, false, 0));
        w.set_block_quiet(P + IVec3::new(0, 1, 0), porta(true, false, 0));
        // Estágio 0: abre na hora.
        assert_eq!(alternar_porta(&mut w, P).unwrap().len(), 2);
        assert_eq!(crate::block::door_info(w.get_block(P)), Some((false, true, 0)));
        // Oxidada: espera 6 ticks (0,3 s).
        definir(&mut w, P, 3, false);
        assert!(alternar_porta(&mut w, P).unwrap().is_empty());
        assert_eq!(crate::block::door_info(w.get_block(P)), Some((false, true, 0)), "ainda aberta");
        assert!(tick_pendentes(&mut w, 0.2).is_empty());
        assert_eq!(tick_pendentes(&mut w, 0.1).len(), 2);
        assert_eq!(crate::block::door_info(w.get_block(P)), Some((false, false, 0)));
        assert_eq!(estado(&w, P).unwrap().stage, 3, "estágio sobrevive ao abrir/fechar");
    }

    #[test]
    fn cobre_para_raios_atrai_e_sinaliza() {
        let mut w = mundo();
        // Céu livre: coluna vazia acima do para-raios (set_block
        // religa a luz do céu do chunk novo).
        w.set_block(P, PARA_RAIOS);
        assert!(w.para_raios.contains(&P));
        // Dentro do alcance clássico atrai; fora, não.
        assert_eq!(atrair_raio(&w, P + IVec3::new(100, 0, 0)), Some(P));
        assert_eq!(atrair_raio(&w, P + IVec3::new(200, 0, 0)), None);
        // Dispara: energizado (fonte 15) por 8 ticks.
        assert_eq!(disparar_para_raio(&mut w, P), vec![P]);
        assert_eq!(w.get_block(P), PARA_RAIOS_ON);
        assert!(crate::redstone::is_source_on(PARA_RAIOS_ON));
        assert!(tick_pendentes(&mut w, 0.3).is_empty());
        assert_eq!(w.get_block(P), PARA_RAIOS_ON);
        assert_eq!(tick_pendentes(&mut w, 0.15), vec![P]);
        assert_eq!(w.get_block(P), PARA_RAIOS);
        // Quebrar remove do conjunto.
        w.set_block_quiet(P, AIR);
        assert!(w.para_raios.is_empty());
    }

    #[test]
    fn cobre_lampada_alterna_com_pulso_redstone() {
        use crate::block::{LEVER_OFF, LEVER_ON};
        let mut w = mundo();
        let lever = P + IVec3::new(1, 0, 0);
        w.set_block(P, lampada(1, false));
        w.set_block(lever, LEVER_OFF);
        let mut rs = crate::redstone::Redstone::new();
        let pulso = |w: &mut World, rs: &mut crate::redstone::Redstone| {
            w.set_block(lever, LEVER_ON);
            rs.notify(lever);
            rs.tick(w, 0.05);
            w.set_block(lever, LEVER_OFF);
            rs.notify(lever);
            rs.tick(w, 0.05);
        };
        pulso(&mut w, &mut rs);
        assert_eq!(w.get_block(P), lampada(1, true), "pulso liga e fica");
        assert_eq!(lampada_luz(1), 12);
        pulso(&mut w, &mut rs);
        assert_eq!(w.get_block(P), lampada(1, false), "segundo pulso desliga");
        // Sinal segurado não realterna.
        w.set_block(lever, LEVER_ON);
        rs.notify(lever);
        rs.tick(&mut w, 0.05);
        rs.notify(P);
        rs.tick(&mut w, 0.05);
        assert_eq!(w.get_block(P), lampada(1, true));
    }

    #[test]
    fn cobre_porta_redstone_respeita_atraso() {
        use crate::block::{LEVER_OFF, LEVER_ON};
        let mut w = mundo();
        w.set_block(P, porta(false, false, 0));
        w.set_block(P + IVec3::new(0, 1, 0), porta(true, false, 0));
        definir(&mut w, P, 3, false);
        let lever = P + IVec3::new(1, 0, 0);
        w.set_block(lever, LEVER_ON);
        let mut rs = crate::redstone::Redstone::new();
        rs.notify(lever);
        rs.tick(&mut w, 0.05);
        assert_eq!(crate::block::door_info(w.get_block(P)), Some((false, false, 0)),
            "oxidada não abre no mesmo tick");
        assert!(tick_pendentes(&mut w, 0.25).is_empty());
        assert_eq!(tick_pendentes(&mut w, 0.1).len(), 2);
        assert_eq!(crate::block::door_info(w.get_block(P)), Some((false, true, 0)));
        // Desligar também espera o estágio.
        w.set_block(lever, LEVER_OFF);
        rs.notify(lever);
        rs.tick(&mut w, 0.05);
        assert_eq!(crate::block::door_info(w.get_block(P)), Some((false, true, 0)));
        // dt por chamada tem teto de 0,25 s (frame): duas chamadas.
        tick_pendentes(&mut w, 0.25);
        tick_pendentes(&mut w, 0.1);
        assert_eq!(crate::block::door_info(w.get_block(P)), Some((false, false, 0)));
    }

    #[test]
    fn cobre_receitas_do_conjunto() {
        use crate::crafting::{recipes, CraftingGrid};
        use crate::item::{
            ItemRegistry, ItemStack, ITEM_BLAZE_ROD, ITEM_COPPER_BLOCK, ITEM_COPPER_INGOT,
            ITEM_HONEYCOMB, ITEM_RAW_COPPER, ITEM_REDSTONE,
        };
        let recipes = recipes();
        let items = ItemRegistry::new();
        let preview = |cells: &[Option<crate::item::ItemId>]| {
            let mut g = CraftingGrid::new(3, 3);
            g.cells = cells.iter()
                .map(|id| id.map(|id| ItemStack::new(&items, id, 1)))
                .collect();
            g.preview(&recipes, &items).map(|s| (s.item, s.count))
        };
        let b = Some(ITEM_COPPER_BLOCK);
        // 4 blocos -> 4 cortados.
        assert_eq!(preview(&[b, b, None, b, b, None, None, None, None]),
            Some((item(Familia::Cortado, 0, false), 4)));
        // Porta: 6 barras -> 3; alçapão: 6 barras -> 2.
        let i = Some(ITEM_COPPER_INGOT);
        assert_eq!(preview(&[i, i, None, i, i, None, i, i, None]),
            Some((item(Familia::Porta, 0, false), 3)));
        assert_eq!(preview(&[i, i, i, i, i, i, None, None, None]),
            Some((item(Familia::Alcapao, 0, false), 2)));
        // Para-raios: 3 barras verticais.
        assert_eq!(preview(&[i, None, None, i, None, None, i, None, None]),
            Some((ITEM_PARA_RAIOS, 1)));
        // Lâmpada: 3 blocos + vara de blaze + redstone -> 4.
        assert_eq!(preview(&[b, b, b, None, Some(ITEM_BLAZE_ROD), None,
                              None, Some(ITEM_REDSTONE), None]),
            Some((item(Familia::Lampada, 0, false), 4)));
        // Grade: 4 cortados -> 1; escada 6 -> 4; laje 3 -> 6.
        let c = Some(item(Familia::Cortado, 2, false));
        assert_eq!(preview(&[c, c, None, c, c, None, None, None, None]),
            Some((item(Familia::Grade, 2, false), 1)));
        assert_eq!(preview(&[c, None, None, c, c, None, c, c, c]),
            Some((item(Familia::Escada, 2, false), 4)));
        assert_eq!(preview(&[c, c, c, None, None, None, None, None, None]),
            Some((item(Familia::Laje, 2, false), 6)));
        // Encerar qualquer variante com favo (sem forma).
        assert_eq!(preview(&[Some(item(Familia::Porta, 3, false)), Some(ITEM_HONEYCOMB),
                              None, None, None, None, None, None, None]),
            Some((item(Familia::Porta, 3, true), 1)));
        // Bloco bruto: 9 brutos -> 1, e volta 9.
        let r = Some(ITEM_RAW_COPPER);
        assert_eq!(preview(&[r, r, r, r, r, r, r, r, r]),
            Some((ITEM_BLOCO_BRUTO, 1)));
        assert_eq!(preview(&[Some(ITEM_BLOCO_BRUTO), None, None,
                              None, None, None, None, None, None]),
            Some((ITEM_RAW_COPPER, 9)));
    }
}
