//! Cerco à vila (porte das partes novas do PR #156 do Astra,
//! adaptado ao sistema existente — sem mergear a estrutura
//! duplicada do PR): devastador, invasão em ondas, mau
//! presságio do capitão, herói da vila e sino.
//!
//! Mansão, posto, saqueador, evocador, vindicador, vex, allay
//! e o totem já estavam integrados (mansao.rs, mobs.rs); aqui
//! mora só o que faltava. Os invasores são `Mob` de verdade
//! (IA, modelo e drops do sistema comum), marcados com
//! [`Flags`]; o estado do cerco vive no `World` e persiste no
//! envelope condicional v125 (save/cerco_profile.rs).
//!
//! IDs reservados da frente: bloco/item 3600 (sino da vila).
//! Tiles 1293..=1295 no fim do atlas (sino, devastador
//! corpo/rosto); o pacote externo do David sobrescreve em
//! runtime (texpack) e o fallback procedural abaixo é desenho
//! próprio, sem asset embutido.

use crate::block::BlockId;
use crate::item::ItemId;
use crate::math::{IVec3, Vec3};
use crate::mobs::{Mob, MobKind};
use crate::shell::Difficulty;
use crate::world::World;

pub const BLOCO_SINO: BlockId = BlockId(3600);
pub const ITEM_SINO: ItemId = ItemId(3600);

/// Claim do envelope condicional v125: bloco ou item novo.
pub fn is_new_block(id: BlockId) -> bool {
    id == BLOCO_SINO
}
pub fn is_new_item(id: ItemId) -> bool {
    id == ITEM_SINO
}

/// Mau presságio ao matar o capitão fora de invasão: 100 min
/// (clássico), em segundos de jogo.
pub const PRESSAGIO_SECS: f32 = 6000.0;
/// Herói da vila ao vencer o cerco: 40 min (clássico).
pub const HEROI_SECS: f32 = 2400.0;
/// Sino destaca invasores neste raio, por este tempo.
pub const SINO_RAIO: f32 = 48.0;
pub const SINO_BRILHO_SECS: f32 = 6.0;
/// Teto de invasores vivos por onda (orçamento do PR).
pub const LIMITE_ONDA: usize = 12;
/// Intervalo entre patrulhas de saqueadores perto do jogador.
pub const PATRULHA_INTERVALO_SECS: f32 = 90.0;
/// Distância do centro da vila que dispara o cerco com o
/// presságio ativo (entrar na vila, clássico contido).
pub const DISPARO_RAIO: f32 = 32.0;

/// Marcas do cerco num mob (transitórias, exceto no snapshot
/// da onda que o envelope v125 grava).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Flags {
    /// Capitão com estandarte: morto pelo jogador fora de
    /// invasão, concede mau presságio e dropa o estandarte.
    pub capitao: bool,
    /// Membro da onda atual da invasão.
    pub onda: bool,
    /// Membro de patrulha (não nasce outra enquanto houver).
    pub patrulha: bool,
    /// Destaque do sino, segundos restantes.
    pub brilho: f32,
}

/// Ondas por dificuldade (clássico): pacífico não invade.
pub fn ondas(d: Difficulty) -> u8 {
    match d {
        Difficulty::Peaceful => 0,
        Difficulty::Easy => 3,
        Difficulty::Normal => 5,
        Difficulty::Hard => 7,
    }
}

/// Preço com desconto do herói da vila (PR: −1/3, mínimo 1;
/// oferta de 20 sai por 14).
pub fn preco(n: u8, heroi: bool) -> u8 {
    if heroi {
        n.saturating_sub((n / 3).max(1)).max(1)
    } else {
        n
    }
}

/// Onde o sino nasce na praça da vila (canto do anel do poço,
/// sobre o piso da praça; village.rs carimba).
pub fn sino_pos(centro: IVec3) -> IVec3 {
    centro + IVec3::new(2, 1, 2)
}

fn meio(p: IVec3) -> Vec3 {
    Vec3::new(p.x as f32 + 0.5, p.y as f32, p.z as f32 + 0.5)
}

fn hash(seed: u64, a: i32, b: i32, salt: u64) -> u64 {
    let mut h = seed
        ^ salt
        ^ (a as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (b as i64 as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    h ^= h >> 29;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 32;
    h | 1
}

/// Chão livre perto da célula: sólido embaixo, 3 de ar acima.
fn livre(w: &World, c: IVec3) -> Option<Vec3> {
    for y in [1, 2, 0, 3, -1, 4, -2, 5, -3] {
        let p = c + IVec3::new(0, y, 0);
        if w.is_resident(p)
            && w.is_solid(p + IVec3::new(0, -1, 0))
            && (0..3).all(|h| !w.is_solid(p + IVec3::new(0, h, 0)))
        {
            return Some(meio(p));
        }
    }
    None
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Invasao {
    pub centro: IVec3,
    pub onda: u8,
    pub total: u8,
    /// Pausa entre ondas, em segundos (tick de 1 s).
    pub espera: f32,
    /// Invasores da onda atual ao nascer (barra de progresso).
    pub inicial: u8,
}

/// Registro de um invasor vivo p/ o envelope v125: a casca
/// fotografa antes de salvar, a leitura restaura como `Mob`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Membro {
    pub kind: MobKind,
    pub id: u64,
    pub pos: Vec3,
    pub yaw: f32,
    pub health: f32,
    pub capitao: bool,
}

/// Espécies que podem ser membro de onda (código do save).
pub const ESPECIES_ONDA: [MobKind; 6] = [
    MobKind::Pillager,
    MobKind::Vindicator,
    MobKind::Evoker,
    MobKind::Ravager,
    MobKind::Witch,
    MobKind::Vex,
];

#[derive(Clone, Debug, PartialEq)]
pub struct Estado {
    pub pressagio: f32,
    pub heroi: f32,
    pub invasao: Option<Invasao>,
    pub derrota: bool,
    pub patrulha_cooldown: f32,
    /// Último toque do sino (posição, segundos de destaque).
    pub sino: Option<(Vec3, f32)>,
    /// Snapshot dos invasores vivos (só p/ gravar o save).
    pub membros: Vec<Membro>,
    /// Snapshot positivo das mansões, dentro do mesmo envelope v125.
    pub(crate) moradores_mansao:Vec<crate::mansao::MoradorSalvo>,
}

impl Default for Estado {
    fn default() -> Self {
        Self {
            pressagio: 0.0,
            heroi: 0.0,
            invasao: None,
            derrota: false,
            // Primeira patrulha só depois do intervalo (PR:
            // relógio >= 900 passos de 0,1 s).
            patrulha_cooldown: PATRULHA_INTERVALO_SECS,
            sino: None,
            membros: Vec::new(),
            moradores_mansao:Vec::new(),
        }
    }
}

/// O que o tick de 1 s fez, p/ a casca tocar som/avisar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Evento {
    Nada,
    Comecou,
    Onda(u8),
    Vitoria,
    Derrota,
}

impl Estado {
    pub fn vazio(&self) -> bool {
        self.pressagio <= 0.0
            && self.heroi <= 0.0
            && self.invasao.is_none()
            && !self.derrota
            && self.membros.is_empty() && self.moradores_mansao.is_empty()
    }

    /// Capitão morto pelo jogador fora de invasão concede o
    /// mau presságio (clássico). Devolve se concedeu.
    pub fn capitao_morto(&mut self) -> bool {
        if self.invasao.is_some() {
            return false;
        }
        self.pressagio = PRESSAGIO_SECS;
        true
    }

    /// Toque do sino: destaca invasores e saqueadores perto.
    pub fn tocar_sino(&mut self, pos: Vec3, mobs: &mut [Mob]) {
        self.sino = Some((pos, SINO_BRILHO_SECS));
        for m in mobs.iter_mut() {
            if m.health > 0.0
                && (m.pos - pos).length() <= SINO_RAIO
                && (m.cerco.onda
                    || matches!(
                        m.kind,
                        MobKind::Pillager
                            | MobKind::Vindicator
                            | MobKind::Evoker
                            | MobKind::Ravager
                            | MobKind::Vex
                    ))
            {
                m.cerco.brilho = SINO_BRILHO_SECS;
            }
        }
    }

    /// Relógios do cerco (por frame, dt real).
    pub fn passo(&mut self, dt: f32, mobs: &mut [Mob]) {
        self.pressagio = (self.pressagio - dt).max(0.0);
        self.heroi = (self.heroi - dt).max(0.0);
        self.patrulha_cooldown = (self.patrulha_cooldown - dt).max(0.0);
        self.sino = self
            .sino
            .and_then(|(p, t)| (t > dt).then_some((p, t - dt)));
        for m in mobs.iter_mut() {
            if m.cerco.brilho > 0.0 {
                m.cerco.brilho = (m.cerco.brilho - dt).max(0.0);
            }
        }
    }

    /// Invasores vivos que seguram a onda (vex invocado não
    /// segura: some sozinho, como no PR).
    pub fn restantes(&self, mobs: &[Mob]) -> usize {
        mobs.iter()
            .filter(|m| m.cerco.onda && m.health > 0.0 && m.kind != MobKind::Vex)
            .count()
    }

    pub fn progresso(&self, mobs: &[Mob]) -> Option<(String, f32)> {
        let r = self.invasao.as_ref()?;
        Some((
            format!("INVASAO  {}/{}", r.onda, r.total),
            (self.restantes(mobs) as f32 / r.inicial.max(1) as f32).min(1.0),
        ))
    }

    fn aldeoes_vivos(centro: IVec3, mobs: &[Mob]) -> usize {
        mobs.iter()
            .filter(|m| {
                m.kind == MobKind::Villager
                    && m.health > 0.0
                    && m.villager.is_some_and(|v| v.village_center == centro)
            })
            .count()
    }

    /// Entrada única para criar a onda zero. O legado e a bancada
    /// de agouro usam a mesma estrutura, limites e Estado.
    fn iniciar(&mut self, centro: IVec3, d: Difficulty) -> Evento {
        if self.invasao.is_some() || ondas(d) == 0 { return Evento::Nada; }
        self.pressagio = 0.0;
        self.derrota = false;
        self.invasao = Some(Invasao {
            centro, onda: 0, total: ondas(d), espera: 0.0, inicial: 0,
        });
        Evento::Comecou
    }

    /// Restrito ao adaptador QA de agouro. Mesma vila habitada
    /// que o cerco conhece; nenhuma nova busca/onda é criada.
    #[cfg(feature="qa-camaras")]
    pub(crate) fn qa_omen_vila(&self, w: &World, origem: Vec3,
        d: Difficulty, mobs: &[Mob]) -> Option<IVec3> {
        if self.invasao.is_some() || self.pressagio > 0.0 || ondas(d) == 0
            || w.dimension != crate::dimension::Dimension::Overworld
            || !origem.x.is_finite() || !origem.y.is_finite() || !origem.z.is_finite()
            || origem.x.abs()>30_000_000. || origem.z.abs()>30_000_000.
            || !(0.0..crate::chunk::WORLD_HEIGHT as f32).contains(&origem.y) {
            return None;
        }
        self.vila_perto(w, origem).filter(|&c| w.is_resident(c) && Self::aldeoes_vivos(c,mobs)>0)
    }

    #[cfg(feature="qa-camaras")]
    pub(crate) fn qa_omen_iniciar(&mut self, w: &World, origem: Vec3,
        centro: IVec3, d: Difficulty, mobs: &[Mob]) -> Evento {
        if self.qa_omen_vila(w,origem,d,mobs) != Some(centro) {
            return Evento::Nada;
        }
        self.iniciar(centro,d)
    }

    /// Tick de 1 s junto da ativação das vilas: dispara o
    /// cerco ao entrar numa vila com presságio, avança ondas,
    /// resolve vitória/derrota e solta patrulha de tempos em
    /// tempos (só sobrevivência, decidido pela casca).
    pub fn vila(
        &mut self,
        w: &World,
        jogador: Vec3,
        d: Difficulty,
        mobs: &mut Vec<Mob>,
    ) -> Evento {
        if self.invasao.is_none() {
            if self.pressagio > 0.0 && ondas(d) > 0 {
                if let Some(centro) = self.vila_perto(w, jogador) {
                    if Self::aldeoes_vivos(centro, mobs) > 0 {
                        return self.iniciar(centro, d);
                    }
                }
            }
            return Evento::Nada;
        }
        let r = *self.invasao.as_ref().unwrap();
        if (meio(r.centro) - jogador).length() > 64.0 || !w.is_resident(r.centro) {
            return Evento::Nada; // longe: cerco congela, não some
        }
        if Self::aldeoes_vivos(r.centro, mobs) == 0 || d == Difficulty::Peaceful {
            self.derrota = Self::aldeoes_vivos(r.centro, mobs) == 0;
            mobs.retain(|m| !m.cerco.onda);
            self.invasao = None;
            self.membros.clear();
            return Evento::Derrota;
        }
        if self.restantes(mobs) > 0 {
            return Evento::Nada;
        }
        if r.onda == r.total {
            self.heroi = HEROI_SECS;
            mobs.retain(|m| !m.cerco.onda);
            self.invasao = None;
            self.membros.clear();
            return Evento::Vitoria;
        }
        let inv = self.invasao.as_mut().unwrap();
        if inv.espera > 0.0 {
            inv.espera -= 1.0;
            return Evento::Nada;
        }
        let n = r.onda + 1;
        let qtd = 2 + n as usize / 2;
        let bruxa = n >= 2;
        let total_membros = qtd + bruxa as usize;
        if total_membros > LIMITE_ONDA {
            return Evento::Nada;
        }
        // Anel ao redor do centro; alarga o raio se o terreno
        // não der chão livre (PR: raio 14 fixo).
        let mut pontos = Vec::new();
        for raio in [14.0f32, 18.0, 22.0, 26.0] {
            for i in 0..32 {
                let a = (i as f32 * 0.618 + n as f32) * std::f32::consts::TAU;
                let q = r.centro
                    + IVec3::new((a.cos() * raio) as i32, 0, (a.sin() * raio) as i32);
                if let Some(pos) = livre(w, q) {
                    if !pontos.contains(&pos) {
                        pontos.push(pos);
                    }
                }
                if pontos.len() == total_membros {
                    break;
                }
            }
            if pontos.len() == total_membros {
                break;
            }
        }
        if pontos.len() < total_membros {
            return Evento::Nada; // tenta de novo no próximo segundo
        }
        let inv = self.invasao.as_mut().unwrap();
        inv.onda = n;
        inv.espera = 3.0;
        inv.inicial = total_membros as u8;
        for (i, &pos) in pontos.iter().enumerate().take(qtd) {
            let kind = match i {
                0 if n >= 3 => MobKind::Ravager,
                1 if n >= 3 => MobKind::Evoker,
                0 | 2 => MobKind::Vindicator,
                _ => MobKind::Pillager,
            };
            let mut m = Mob::new(
                kind,
                pos,
                hash(w.seed, r.centro.x, r.centro.z, 0xCE0C0 + n as u64 * 16 + i as u64),
            );
            m.cerco.onda = true;
            // Capitao com estandarte nas ondas tardias (banner
            // de drop; pressagio nao, ja esta em invasao).
            m.cerco.capitao = n >= 4 && kind == MobKind::Pillager
                && !mobs.iter().any(|x| x.cerco.onda && x.cerco.capitao);
            m.home_center = Some(r.centro);
            mobs.push(m);
        }
        if bruxa {
            let mut m = Mob::new(
                MobKind::Witch,
                pontos[qtd],
                hash(w.seed, r.centro.x, r.centro.z, 0xCE0C0 + n as u64 * 16 + 15),
            );
            m.cerco.onda = true;
            m.home_center = Some(r.centro);
            mobs.push(m);
        }
        Evento::Onda(n)
    }

    #[cfg(feature="qa-omen-app")]
    pub(crate) fn qa_omen_center_for_origin(&self,w:&World,origin:Vec3)->Option<IVec3>{self.vila_perto(w,origin)}
    fn vila_perto(&self, w: &World, jogador: Vec3) -> Option<IVec3> {
        let q = jogador.block_pos();
        let (rx, rz) = crate::village::region_of(q.x, q.z);
        let mut melhor: Option<(IVec3, f32)> = None;
        for dz in -1..=1 {
            for dx in -1..=1 {
                if let Some(c) = crate::village::village_center(w.seed, (rx + dx, rz + dz)) {
                    let dist = (meio(c) - jogador).length();
                    if dist <= DISPARO_RAIO
                        && melhor.is_none_or(|(_, bd)| dist < bd)
                    {
                        melhor = Some((c, dist));
                    }
                }
            }
        }
        melhor.map(|(c, _)| c)
    }

    /// Patrulha: três saqueadores (o primeiro capitão) perto
    /// do jogador, de tempos em tempos, sem invasão ativa e
    /// sem patrulha anterior viva. É a fonte do presságio fora
    /// do posto/mansão.
    pub fn patrulhar(&mut self, w: &World, jogador: Vec3, mobs: &mut Vec<Mob>) -> bool {
        if self.invasao.is_some()
            || self.patrulha_cooldown > 0.0
            || mobs.iter().any(|m| m.cerco.patrulha && m.health > 0.0)
        {
            return false;
        }
        let h = hash(w.seed, jogador.x as i32, jogador.z as i32, 0x9A70);
        let x = jogador.x as i32 + if h % 2 == 0 { 26 } else { -26 };
        let mut nasceu = 0;
        for i in 0..3 {
            let z = jogador.z as i32 + i * 2;
            let q = IVec3::new(x, crate::generation::terrain_height(w.seed, x, z), z);
            if let Some(pos) = livre(w, q) {
                let mut m = Mob::new(
                    MobKind::Pillager,
                    pos,
                    hash(w.seed, x, z, 0x9A70 + i as u64),
                );
                m.cerco.patrulha = true;
                m.cerco.capitao = nasceu == 0;
                mobs.push(m);
                nasceu += 1;
            }
        }
        if nasceu > 0 {
            self.patrulha_cooldown = PATRULHA_INTERVALO_SECS;
            true
        } else {
            false
        }
    }

    /// Fotografa os invasores vivos p/ o save (a casca chama
    /// antes de gravar, como o snapshot das bruxas).
    pub fn snapshot(&mut self, mobs: &[Mob]) {
        self.moradores_mansao=mobs.iter().filter_map(crate::mansao::snapshot_morador).collect();
        self.moradores_mansao.sort_unstable_by_key(|r|(r.post.x,r.post.y,r.post.z));
        self.membros = mobs
            .iter()
            .filter(|m| m.cerco.onda && m.health > 0.0)
            .map(|m| Membro {
                kind: m.kind,
                id: m.id,
                pos: m.pos,
                yaw: m.yaw,
                health: m.health,
                capitao: m.cerco.capitao,
            })
            .collect();
    }

    /// Restaura os invasores do snapshot como mobs de verdade.
    pub fn restaurar(&self) -> Vec<Mob> {
        self.membros
            .iter()
            .map(|r| {
                let mut m = Mob::new(r.kind, r.pos, r.id);
                m.id = r.id;
                m.yaw = r.yaw;
                m.health = r.health;
                m.cerco.onda = true;
                m.cerco.capitao = r.capitao;
                m.home_center = self.invasao.map(|i| i.centro);
                m
            })
            .collect()
    }
}

/// Fallback procedural dos tiles do cerco (desenho próprio):
/// sino dourado com armação de madeira, devastador cinzento
/// de olhos verdes. Coordenadas 0..32 como os demais pixels.
pub fn pixel(tile: u16, x: i32, y: i32) -> [u8; 4] {
    use crate::texture as tex;
    let (x, y) = (x.clamp(0, 31), y.clamp(0, 31));
    let a = x.min(31 - x);
    if tile == tex::TILE_SINO {
        // Armação de madeira nas bordas e no topo.
        if y < 4 || y > 27 || a < 3 {
            return [93, 58, 32, 255];
        }
        // Corpo do sino: estreita no topo, abre na boca.
        let largura = 4 + (y - 4) / 3;
        if a >= 16 - largura {
            let brilho = if a > 11 { 20 } else { 0 };
            return [232 + brilho, 178 + brilho / 2, 64, 255];
        }
        return [52, 38, 28, 255];
    }
    if tile == tex::TILE_DEVASTADOR_ROSTO {
        // Olhos verdes estreitos e focinho escuro.
        if (8..=12).contains(&y) && ((6..=10).contains(&x) || (21..=25).contains(&x)) {
            return [46, 196, 96, 255];
        }
        if y > 21 && (10..=21).contains(&x) {
            return [74, 70, 78, 255];
        }
        if y > 26 && ((8..=9).contains(&x) || (22..=23).contains(&x)) {
            return [222, 216, 200, 255]; // presas
        }
    }
    // Corpo: couro cinzento com manchas e faixa de sela.
    let mancha = ((x * 7 + y * 13) % 11) < 3;
    if (12..=17).contains(&y) && tile == tex::TILE_DEVASTADOR_CORPO {
        return [96, 72, 48, 255]; // sela de couro
    }
    if mancha {
        [104, 100, 110, 255]
    } else {
        [128, 124, 134, 255]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::STONE;
    use crate::chunk::{Chunk, ChunkPos};
    use crate::village::{Profession, VillagerData};

    fn centro() -> IVec3 {
        crate::village::village_center(1000, (0, 0)).unwrap()
    }
    fn p(x: i32) -> Vec3 {
        meio(centro() + IVec3::new(x, 1, 0))
    }
    fn pista() -> World {
        let mut w = World::new(1000);
        let c = centro();
        let cp = ChunkPos::from_world(c.x, c.z);
        let mut chunks = vec![];
        for x in -2..=2 {
            for z in -2..=2 {
                let mut ch = Chunk::new(cp.offset(x, z));
                for a in 0..16 {
                    for b in 0..16 {
                        ch.set(a, c.y, b, STONE);
                    }
                }
                ch.edited = true;
                chunks.push(ch);
            }
        }
        w.insert_chunks_batch(chunks);
        w
    }
    fn aldeao() -> Mob {
        let c = centro();
        let mut m = Mob::new(MobKind::Villager, p(1), 781);
        m.villager = Some(VillagerData::new(Some(Profession::Farmer), c, c, c, c));
        m
    }
    fn com_pressagio() -> Estado {
        let mut e = Estado::default();
        assert!(e.capitao_morto());
        assert_eq!(e.pressagio, PRESSAGIO_SECS);
        e
    }

    #[test]
    fn cerco_ondas_por_dificuldade_e_preco_heroi() {
        assert_eq!(ondas(Difficulty::Peaceful), 0);
        assert_eq!(ondas(Difficulty::Easy), 3);
        assert_eq!(ondas(Difficulty::Normal), 5);
        assert_eq!(ondas(Difficulty::Hard), 7);
        assert_eq!(preco(20, true), 14);
        assert_eq!(preco(20, false), 20);
        assert_eq!(preco(1, true), 1);
        assert_eq!(preco(3, true), 2);
    }

    #[test]
    fn cerco_invasao_completa_ate_heroi() {
        let w = pista();
        for (d, total) in [
            (Difficulty::Easy, 3),
            (Difficulty::Normal, 5),
            (Difficulty::Hard, 7),
        ] {
            let mut e = com_pressagio();
            let mut mobs = vec![aldeao()];
            // Longe da vila não dispara.
            assert_eq!(e.vila(&w, p(80), d, &mut mobs), Evento::Nada);
            assert!(e.invasao.is_none());
            let mut max = 0;
            for _ in 0..60 {
                let ev = e.vila(&w, p(0), d, &mut mobs);
                if ev == Evento::Vitoria {
                    break;
                }
                let r = e.invasao.expect("invasão ativa");
                max = max.max(r.onda);
                assert!(e.restantes(&mobs) <= LIMITE_ONDA);
                if r.onda >= 2 && e.restantes(&mobs) > 0 {
                    assert!(
                        mobs.iter().any(|m| m.kind == MobKind::Witch && m.cerco.onda),
                        "bruxa da onda {}",
                        r.onda
                    );
                }
                if r.onda >= 3 && e.restantes(&mobs) > 0 {
                    assert!(mobs.iter().any(|m| m.kind == MobKind::Ravager));
                    assert!(mobs.iter().any(|m| m.kind == MobKind::Evoker));
                }
                // Mata a onda inteira e espera a próxima.
                for m in mobs.iter_mut().filter(|m| m.cerco.onda) {
                    m.health = 0.0;
                }
                mobs.retain(|m| m.kind == MobKind::Villager);
            }
            assert_eq!(max, total);
            assert_eq!(e.heroi, HEROI_SECS);
            assert!(!e.derrota && e.invasao.is_none());
        }
        println!("CERCO_OK ondas=3/5/7 bruxa=2+ devastador=3+ heroi=2400s");
    }

    #[test]
    fn cerco_derrota_e_pacifico() {
        let w = pista();
        let mut e = com_pressagio();
        let mut mobs = vec![aldeao()];
        assert_eq!(
            e.vila(&w, p(0), Difficulty::Peaceful, &mut mobs),
            Evento::Nada
        );
        assert!(e.invasao.is_none() && e.pressagio > 0.0);
        assert_eq!(
            e.vila(&w, p(0), Difficulty::Normal, &mut mobs),
            Evento::Comecou
        );
        mobs[0].health = 0.0;
        assert_eq!(
            e.vila(&w, p(0), Difficulty::Normal, &mut mobs),
            Evento::Derrota
        );
        assert!(e.derrota && e.heroi == 0.0 && e.invasao.is_none());
    }

    #[test]
    fn cerco_sino_destaca_e_patrulha_tem_capitao() {
        let w = pista();
        let mut e = Estado::default();
        let mut mobs = vec![Mob::new(MobKind::Pillager, p(4), 42)];
        e.tocar_sino(p(3), &mut mobs);
        assert_eq!(mobs[0].cerco.brilho, SINO_BRILHO_SECS);
        e.passo(2.0, &mut mobs);
        assert_eq!(mobs[0].cerco.brilho, SINO_BRILHO_SECS - 2.0);
        // Patrulha: nasce com capitão e não repete viva.
        e.patrulha_cooldown = 0.0;
        let mut mobs = vec![];
        assert!(e.patrulhar(&w, p(0), &mut mobs));
        assert_eq!(mobs.iter().filter(|m| m.cerco.capitao).count(), 1);
        assert!(mobs.iter().all(|m| m.kind == MobKind::Pillager));
        e.patrulha_cooldown = 0.0;
        assert!(!e.patrulhar(&w, p(0), &mut mobs));
    }

    #[test]
    fn cerco_snapshot_restaura_onda() {
        let w = pista();
        let mut e = com_pressagio();
        let mut mobs = vec![aldeao()];
        e.vila(&w, p(0), Difficulty::Normal, &mut mobs);
        e.vila(&w, p(0), Difficulty::Normal, &mut mobs);
        assert!(e.restantes(&mobs) > 0);
        e.snapshot(&mobs);
        let restaurados = e.restaurar();
        assert_eq!(restaurados.len(), e.membros.len());
        assert!(restaurados.iter().all(|m| m.cerco.onda && m.health > 0.0));
        assert_eq!(e.restantes(&restaurados), e.restantes(&mobs));
    }
}
