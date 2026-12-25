//! Condutor oceânico (conduit): bloco craftável com coração do
//! mar cercado de conchas de náutilo, ativado por armação de
//! prismarina/lanterna do mar e aura "Poder do Condutor".
//!
//! Números do clássico (Java): a armação são três anéis 5×5 que
//! se cruzam a 2 blocos do centro (42 posições únicas); ativa
//! com 16 blocos de armação, raio da aura 32/48/64/80/96
//! nos marcos 16/21/28/35/42 e, com a armação completa (42), ataca hostis
//! molhados a até 8 blocos com 4 de dano a cada 2 s. A aura só
//! pega em quem está na água ou na chuva e concede respiração
//! aquática, visão noturna e pressa de mineração (efeito único
//! `ConduitPower`, consumidores em survival/alchemy/render).
//!
//! Sem varredura global por tick: o registro de posições vive
//! no `World` (alimentado por `set_block`/inserção de chunk,
//! como observadores/masmorra) e o pulso roda 1×/s só sobre os
//! condutores registrados, contando no máximo as 42 células da
//! armação de cada um. O estado de runtime (nível/relógios) é
//! derivado do mundo e não vai para o save; bloco/item/efeito
//! persistem pelo envelope condicional v126
//! (save/condutor_profile.rs). Sem assets embutidos: textura
//! procedural própria abaixo, pacote local sobrescreve em
//! runtime (texpack).
//!
//! Divergência conhecida: não há waterlogged no motor, então o
//! bloco ocupa a célula da água e a ativação exige água em pelo
//! menos uma célula vizinha (o clássico exige o condutor
//! submerso). O núcleo flutuante girando/abertura da gaiola do
//! clássico viram partículas no pulso; o cubo é cheio.

use std::collections::HashMap;

use crate::alchemy::EffectKind;
use crate::block::{is_water, BlockId};
use crate::chunk::{Chunk, ChunkPos, CHUNK_SIZE, WORLD_HEIGHT};
use crate::item::ItemId;
use crate::math::{IVec3, Vec3};
use crate::mobs::Mob;
use crate::survival::SurvivalState;
use crate::world::World;

/// Depois do sino (3600), da masmorra QA (3610..=3616), da
/// etiqueta (3617) e do tridente QA (3618); 3619 fica de folga.
pub const BLOCO: BlockId = BlockId(3620);
pub const ITEM: ItemId = ItemId(3620);

/// Marcos da armação: ativa com 16, a faixa visual intermediária
/// permanece em 24 e a armação completa de 42 libera o ataque.
/// O raio da aura usa a contagem exata, não a faixa visual.
pub const MINIMO: u8 = 16;
pub const INTERMEDIARIO: u8 = 24;
pub const COMPLETO: u8 = 42;
/// Ataque da armação completa: alcance, dano e período.
pub const ATAQUE_RAIO: f32 = 8.0;
pub const ATAQUE_DANO: f32 = 4.0;
pub const ATAQUE_PERIODO: f32 = 2.0;
/// Pulso da aura e duração reaplicada a cada pulso (a aura
/// expira sozinha 13 s depois da última reaplicação).
pub const PULSO_PERIODO: f32 = 1.0;
pub const AURA_DURACAO: f32 = 13.0; // Java 1.21.1: 260 ticks

/// Claim do envelope condicional v126: bloco ou item novo.
pub fn is_new_block(id: BlockId) -> bool {
    id == BLOCO
}
pub fn is_new_item(id: ItemId) -> bool {
    id == ITEM
}

/// Bloco aceito na armação (clássico: prismarina, tijolos de
/// prismarina, prismarina escura ou lanterna do mar).
pub fn bloco_de_armacao(id: BlockId) -> bool {
    matches!(
        id,
        crate::monumento::PRISMARINE
            | crate::monumento::PRISMARINE_BRICKS
            | crate::monumento::DARK_PRISMARINE
            | crate::monumento::SEA_LANTERN
    )
}

/// Posição relativa é uma das 42 da armação? Três anéis 5×5 nos
/// planos que passam pelo centro (um anel = perímetro do 5×5,
/// 16 posições; os anéis dividem os 6 pontos dos eixos).
pub fn posicao_de_armacao(d: IVec3) -> bool {
    let (x, y, z) = (d.x.abs(), d.y.abs(), d.z.abs());
    (d.y == 0 && x.max(z) == 2) || (d.z == 0 && x.max(y) == 2) || (d.x == 0 && y.max(z) == 2)
}

/// Quantos blocos de armação válidos cercam o condutor (0..=42).
/// Só as 125 células do cubo 5×5×5, e só no pulso de 1 s.
pub fn contar_armacao(world: &World, pos: IVec3) -> u8 {
    let mut total = 0u8;
    for dy in -2..=2 {
        for dz in -2..=2 {
            for dx in -2..=2 {
                let d = IVec3::new(dx, dy, dz);
                if posicao_de_armacao(d) && bloco_de_armacao(world.get_block(pos + d)) {
                    total += 1;
                }
            }
        }
    }
    total
}

/// Faixa visual/ataque da armação: 0 desligado, 1/2/3 nos
/// marcos históricos 16/24/42; não determina o alcance da aura.
pub fn nivel_por_contagem(contagem: u8) -> u8 {
    if contagem >= COMPLETO {
        3
    } else if contagem >= INTERMEDIARIO {
        2
    } else if contagem >= MINIMO {
        1
    } else {
        0
    }
}

/// Alcance da aura pela quantidade de suportes: lotes completos
/// de sete suportes dão 16 blocos cada (Java 1.21.1).
pub fn raio(armacao: u8) -> i32 {
    if (MINIMO..=COMPLETO).contains(&armacao) {
        i32::from(armacao / 7) * 16
    } else {
        0
    }
}

/// Água em alguma célula vizinha (substituto do waterlogged).
pub fn agua_adjacente(world: &World, pos: IVec3) -> bool {
    [
        IVec3::new(1, 0, 0),
        IVec3::new(-1, 0, 0),
        IVec3::new(0, 1, 0),
        IVec3::new(0, -1, 0),
        IVec3::new(0, 0, 1),
        IVec3::new(0, 0, -1),
    ]
    .iter()
    .any(|&d| is_water(world.get_block(pos + d)))
}

/// Avaliação completa de um condutor: (blocos de armação, nível
/// ativo). Sem o bloco, sem água adjacente ou fora de chunk
/// residente, nível 0 (a contagem continua reportada).
pub fn avaliar(world: &World, pos: IVec3) -> (u8, u8) {
    let contagem = contar_armacao(world, pos);
    if world.get_block(pos) != BLOCO || !world.is_resident(pos) || !agua_adjacente(world, pos) {
        return (contagem, 0);
    }
    (contagem, nivel_por_contagem(contagem))
}

/// Alcance estrito pela célula dos pés, não pelo centro do jogador.
/// Distância quadrática em coordenadas de blocos; evita sqrt e
/// evita overflow na subtração de coordenadas distantes.
pub fn cobre(armacao: u8, pos: IVec3, pes: Vec3) -> bool {
    let r = f64::from(raio(armacao));
    if r == 0.0 || !pes.x.is_finite() || !pes.y.is_finite() || !pes.z.is_finite() {
        return false;
    }
    let p = pes.block_pos();
    let dx = f64::from(p.x) - f64::from(pos.x);
    let dy = f64::from(p.y) - f64::from(pos.y);
    let dz = f64::from(p.z) - f64::from(pos.z);
    dx*dx + dy*dy + dz*dz < r*r
}

/// Chuva não atravessa uma cobertura sólida, inclusive vidro.
/// Usa a superfície sólida já cacheada do chunk (invalidada ao editar),
/// não opacidade do renderer nem uma varredura por jogador/mob.
/// Água do corpo continua sendo testada separadamente; não é um
/// heightmap Java completo para todos os fluidos/waterlogged.
pub fn exposto_ao_ceu(world: &World, ponto: Vec3) -> bool {
    let x = ponto.x.floor() as i32;
    let z = ponto.z.floor() as i32;
    let y = ponto.y.floor() as i32;
    world.surface_height(x, z) <= y
}

/// Molhado para a aura/ataque: dentro da água ou exposto à
/// chuva no próprio ponto. Consulta a precipitação só quando
/// necessário (sem consultar bioma de hostil submerso ou coberto).
pub fn molhado(world: &World, ponto: Vec3, chovendo_em: Option<&impl Fn(Vec3)->bool>) -> bool {
    crate::fluid::water_contains_point(world, ponto)
        || chovendo_em.is_some_and(|local| exposto_ao_ceu(world, ponto) && local(ponto))
}

/// Runtime de um condutor registrado (derivado, fora do save).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Runtime {
    /// Último nível avaliado no pulso (0 = desligado).
    pub nivel: u8,
    /// Blocos de armação no último pulso.
    pub armacao: u8,
    /// Segundos até o próximo ataque (só nível 3 ataca).
    pub ataque_em: f32,
}

/// Registro de condutores do mundo + relógio do pulso.
#[derive(Clone, Debug, Default)]
pub struct Estado {
    pub mapa: HashMap<IVec3, Runtime>,
    relogio: f32,
}

impl Estado {
    pub fn is_empty(&self) -> bool {
        self.mapa.is_empty()
    }

    /// Edição de bloco: registra ao colocar, remove ao tirar.
    pub fn editar(&mut self, pos: IVec3, _old: BlockId, id: BlockId) {
        if id == BLOCO {
            self.mapa.entry(pos).or_default();
        } else {
            self.mapa.remove(&pos);
        }
    }

    /// Chunk entrando no mundo: indexa os condutores dele (e
    /// desindexa os do chunk residente que ele substitui).
    pub fn indexar_chunk(&mut self, chunk: &Chunk, anterior: Option<&Chunk>) {
        if let Some(old) = anterior {
            for pos in posicoes(old) {
                self.mapa.remove(&pos);
            }
        }
        for pos in posicoes(chunk) {
            self.mapa.entry(pos).or_default();
        }
    }

    /// Chunk saindo do mundo: esquece os condutores dele (eles
    /// voltam pelo `indexar_chunk` quando o chunk retornar).
    pub fn desindexar_chunk(&mut self, chunk: &Chunk) {
        for pos in posicoes(chunk) {
            self.mapa.remove(&pos);
        }
    }
}

/// Posições de condutor num chunk (inserção/remoção, nunca por tick).
/// O resumo de seção é um superconjunto de IDs e portanto só descarta
/// uma seção quando é impossível conter BLOCO. IDs altos ativam o
/// marcador conservador; um marcador antigo pode custar uma varredura,
/// nunca perder um condutor. Não cria nenhuma nova estrutura de cache.
pub fn posicoes(chunk: &Chunk) -> Vec<IVec3> {
    use crate::chunk::{SECTION_HEIGHT,SECTION_VOLUME};
    let (ox, oz) = chunk.pos.origin();
    let mut out = Vec::new();
    let side=CHUNK_SIZE as usize;
    for (section,(summary,blocks)) in chunk.section_summaries().iter()
        .zip(chunk.blocks().chunks_exact(SECTION_VOLUME)).enumerate() {
        if summary.is_empty()||!summary.any_id(|id|id==BLOCO){continue;}
        // Chunk::blocks tem a ordem x + z*16 + y*256, igual à
        // varredura anterior. Só decodifica coordenadas ao encontrar.
        for (i,&id) in blocks.iter().enumerate() {
            if id==BLOCO {
                let lx=(i%side)as i32;
                let lz=((i/side)%side)as i32;
                let y=section as i32*SECTION_HEIGHT+(i/(side*side))as i32;
                out.push(IVec3::new(ox+lx,y,oz+lz));
            }
        }
    }
    out
}

/// O que um pulso fez, para a casca desenhar partículas/loot.
#[derive(Default)]
pub struct Eventos {
    /// Condutores ativos neste pulso (posição, nível).
    pub ativos: Vec<(IVec3, u8)>,
    /// Centros dos hostis atingidos pelo ataque.
    pub atingidos: Vec<Vec3>,
    /// Hostis mortos pelo ataque (loot é da casca).
    pub mortos: Vec<Mob>,
}

/// Avança os condutores registrados. `jogador` é (pés, molhado)
/// ou `None` (morto/ausente); `chovendo_em` fornece a chuva
/// no ponto de cada mob. Fora do pulso de 1 s, não avalia nada.
pub fn tick(
    world: &World,
    estado: &mut Estado,
    dt: f32,
    jogador: Option<(Vec3, bool)>,
    survival: &mut SurvivalState,
    mobs: &mut Vec<Mob>,
    chovendo_em: Option<impl Fn(Vec3)->bool>,
) -> Eventos {
    let mut eventos = Eventos::default();
    if estado.mapa.is_empty() || !dt.is_finite() || dt <= 0.0 {
        return eventos;
    }
    estado.relogio -= dt;
    if estado.relogio > 0.0 {
        return eventos;
    }
    estado.relogio = PULSO_PERIODO;
    // Posições ordenadas: pulso determinístico entre execuções.
    let mut posicoes: Vec<IVec3> = estado.mapa.keys().copied().collect();
    posicoes.sort_unstable_by_key(|p| (p.x, p.y, p.z));
    for pos in posicoes {
        if world.get_block(pos) != BLOCO {
            // Registro órfão (edição que não passou por editar).
            estado.mapa.remove(&pos);
            continue;
        }
        let (armacao, nivel) = avaliar(world, pos);
        let runtime = estado.mapa.get_mut(&pos).expect("registrado");
        runtime.armacao = armacao;
        runtime.nivel = nivel;
        if nivel == 0 {
            runtime.ataque_em = 0.0;
            continue;
        }
        eventos.ativos.push((pos, nivel));
        if let Some((pes, molhado_jogador)) = jogador {
            if molhado_jogador && cobre(armacao, pos, pes) {
                survival.apply_player_effect(EffectKind::ConduitPower, 0, AURA_DURACAO);
            }
        }
        if nivel >= 3 {
            runtime.ataque_em -= PULSO_PERIODO;
            if runtime.ataque_em <= 0.0 {
                runtime.ataque_em = ATAQUE_PERIODO;
                atacar(world, pos, mobs, chovendo_em.as_ref(), &mut eventos);
            }
        } else {
            runtime.ataque_em = 0.0;
        }
    }
    eventos
}

/// Ataque da armação completa: hostis molhados a até 8 blocos
/// levam 4 de dano (clássico), com empurrão para fora.
fn atacar(world: &World, pos: IVec3, mobs: &mut Vec<Mob>, chovendo_em: Option<&impl Fn(Vec3)->bool>, eventos: &mut Eventos) {
    let centro = Vec3::new(pos.x as f32 + 0.5, pos.y as f32 + 0.5, pos.z as f32 + 0.5);
    for index in (0..mobs.len()).rev() {
        let mob = &mobs[index];
        if !mob.def().hostile || mob.health <= 0.0 {
            continue;
        }
        let alvo = mob.pos + Vec3::new(0.0, mob.def().height * 0.5, 0.0);
        if (alvo - centro).length() > ATAQUE_RAIO || !molhado(world, alvo, chovendo_em) {
            continue;
        }
        let dir = Vec3::new(alvo.x - centro.x, 0.0, alvo.z - centro.z);
        eventos.atingidos.push(alvo);
        if mobs[index].hurt(ATAQUE_DANO, dir) {
            eventos.mortos.push(mobs.remove(index));
        }
    }
}

/// Fallback procedural (32×32) dos dois tiles: base é a gaiola
/// de prismarina escura com núcleo brilhante; núcleo é o olho
/// aberto ciano. Desenho próprio, sem asset embutido.
pub fn pixel(tile: u16, x: i32, y: i32) -> [u8; 4] {
    use crate::texture as tex;
    let (x, y) = (x.clamp(0, 31), y.clamp(0, 31));
    let (dx, dy) = (x - 15, y - 15);
    let dist = ((dx * dx + dy * dy) as f32).sqrt();
    if tile == tex::TILE_CONDUTOR_NUCLEO {
        // Olho: anel claro, íris ciano e pupila escura.
        return if dist < 3.0 {
            [10, 40, 52, 255]
        } else if dist < 8.0 {
            [64, 220, 210, 255]
        } else if dist < 11.0 {
            [190, 245, 240, 255]
        } else {
            [24, 84, 84, 255]
        };
    }
    // Base/gaiola: moldura escura, barras nos cantos e núcleo
    // brilhante no centro (fechado = apagado é só o fallback).
    let borda = x < 3 || x > 28 || y < 3 || y > 28;
    let barra = (x < 7 || x > 24) && (y < 7 || y > 24);
    if borda || barra {
        [26, 70, 68, 255]
    } else if dist < 6.0 {
        [120, 235, 225, 255]
    } else if dist < 9.0 {
        [52, 150, 148, 255]
    } else {
        [36, 104, 102, 255]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::WATER;
    use crate::mobs::MobKind;

    /// Mundo com condutor em (8,64,8), água ao redor e `n`
    /// blocos de armação nas primeiras posições do anel.
    fn mundo_com_armacao(n: usize) -> (World, IVec3) {
        let mut world = World::new(7);
        world.generate_area(ChunkPos::new(0, 0), 1);
        let pos = IVec3::new(8, 64, 8);
        // Limpa o cubo 5×5×5 e enche de água (submerso).
        for dy in -2..=2 {
            for dz in -2..=2 {
                for dx in -2..=2 {
                    world.set_block_quiet(pos + IVec3::new(dx, dy, dz), WATER);
                }
            }
        }
        world.set_block_quiet(pos, BLOCO);
        let mut colocados = 0;
        for dy in -2..=2 {
            for dz in -2..=2 {
                for dx in -2..=2 {
                    let d = IVec3::new(dx, dy, dz);
                    if posicao_de_armacao(d) && colocados < n {
                        world.set_block_quiet(pos + d, crate::monumento::PRISMARINE);
                        colocados += 1;
                    }
                }
            }
        }
        assert_eq!(colocados, n.min(42));
        (world, pos)
    }

    #[test]
    fn armacao_tem_42_posicoes_e_marcos_16_24_42() {
        let total = (-2..=2)
            .flat_map(|dy| (-2..=2).flat_map(move |dz| (-2..=2).map(move |dx| IVec3::new(dx, dy, dz))))
            .filter(|&d| posicao_de_armacao(d))
            .count();
        assert_eq!(total, 42);
        assert_eq!(nivel_por_contagem(15), 0);
        assert_eq!(nivel_por_contagem(16), 1);
        assert_eq!(nivel_por_contagem(23), 1);
        assert_eq!(nivel_por_contagem(24), 2);
        assert_eq!(nivel_por_contagem(41), 2);
        assert_eq!(nivel_por_contagem(42), 3);
        assert_eq!([raio(0), raio(16), raio(21), raio(28), raio(35), raio(42)], [0, 32, 48, 64, 80, 96]);
    }

    #[test]
    fn condutor_shelter_glass_roof_and_cache_invalidation(){
        use crate::block::{AIR,GLASS,STONE};
        let mut w=World::new(7);let p=Vec3::new(8.5,150.5,8.5);
        let floor=IVec3::new(8,149,8);let roof=IVec3::new(8,154,8);
        w.set_block_quiet(floor,STONE);
        assert!(w.registry.get(GLASS).solid&&!w.registry.get(GLASS).opaque);
        assert!(exposto_ao_ceu(&w,p));
        assert!(!molhado(&w,p,None::<&fn(Vec3)->bool>));assert!(molhado(&w,p,Some(&|_|true)));
        // Prime and verify the existing solid surface cache, then edit.
        assert_eq!(w.surface_height(8,8),149);
        w.set_block_quiet(roof,GLASS);
        assert_eq!(w.surface_height(8,8),154);
        assert!(!exposto_ao_ceu(&w,p),"weather under a solid glass roof");
        assert!(!molhado(&w,p,Some(&|_|true)));
        assert!(exposto_ao_ceu(&w,Vec3::new(8.5,155.5,8.5)));
        w.set_block_quiet(roof,AIR);
        assert_eq!(w.surface_height(8,8),149);
        assert!(exposto_ao_ceu(&w,p));assert!(molhado(&w,p,Some(&|_|true)));
        w.set_block_quiet(roof,STONE);assert!(!exposto_ao_ceu(&w,p));
        w.set_block_quiet(p.block_pos(),WATER);assert!(molhado(&w,p,None::<&fn(Vec3)->bool>),"swimming is still wet under roof");
        // The cached highest-solid predicate must preserve prior
        // opaque roof behavior for every registered block.
        for i in 0..w.registry.len(){
            let def=w.registry.get(BlockId(i as u16));
            assert!(!def.opaque||def.solid,"opaque non-solid block {i}");
        }
        println!("CONDUTOR_SHELTER_CORE_OK glass=1 stone=1 cache_invalidation=2 wet_water=1 registry_opaque_implies_solid=1");
    }

    #[test]
    fn condutor_local_rain_core_lazy_and_local(){
        use std::cell::Cell;
        use crate::block::{AIR,GLASS,STONE};
        let mut w=World::new(7);
        let p=Vec3::new(8.5,150.5,8.5);
        let q=Vec3::new(9.5,150.5,8.5);
        for a in [p,q]{
            let cell=a.block_pos();
            w.set_block_quiet(cell+IVec3::new(0,-1,0),STONE);
            for y in cell.y..WORLD_HEIGHT{
                w.set_block_quiet(IVec3::new(cell.x,y,cell.z),AIR);
            }
        }
        let calls=Cell::new(0);
        let local=|at:Vec3|{calls.set(calls.get()+1);at.block_pos().x==8};
        assert!(molhado(&w,p,Some(&local)));
        assert!(!molhado(&w,q,Some(&local)));
        assert_eq!(calls.get(),2);
        assert!(!molhado(&w,p,None::<&fn(Vec3)->bool>));
        assert_eq!(calls.get(),2);
        w.set_block_quiet(p.block_pos()+IVec3::new(0,4,0),GLASS);
        assert!(!molhado(&w,p,Some(&local)));assert_eq!(calls.get(),2);
        w.set_block_quiet(q.block_pos(),WATER);
        assert!(molhado(&w,q,Some(&local)));assert_eq!(calls.get(),2);
        println!("CONDUTOR_LOCAL_RAIN_CORE_OK queried=2 clear_skip=1 covered_skip=1 submerged_skip=1");
    }

    #[test]
    fn ativa_desativa_por_estrutura_e_agua() {
        let (mut world, pos) = mundo_com_armacao(15);
        assert_eq!(avaliar(&world, pos), (15, 0), "15 não ativa");
        // 16º bloco (qualquer variante da armação) ativa nível 1.
        let extra = (-2..=2)
            .flat_map(|dy| (-2..=2).flat_map(move |dz| (-2..=2).map(move |dx| IVec3::new(dx, dy, dz))))
            .find(|&d| posicao_de_armacao(d) && world.get_block(pos + d) == WATER)
            .unwrap();
        world.set_block_quiet(pos + extra, crate::monumento::SEA_LANTERN);
        assert_eq!(avaliar(&world, pos), (16, 1));
        // Bloco fora da armação não conta; quebrar um desativa.
        world.set_block_quiet(pos + IVec3::new(1, 1, 1), crate::monumento::PRISMARINE);
        assert_eq!(avaliar(&world, pos), (16, 1));
        world.set_block_quiet(pos + extra, WATER);
        assert_eq!(avaliar(&world, pos), (15, 0));
        // Armação completa mas sem água adjacente: desligado.
        let (mut world, pos) = mundo_com_armacao(42);
        assert_eq!(avaliar(&world, pos), (42, 3));
        for d in [IVec3::new(1, 0, 0), IVec3::new(-1, 0, 0), IVec3::new(0, 1, 0),
                  IVec3::new(0, -1, 0), IVec3::new(0, 0, 1), IVec3::new(0, 0, -1)] {
            world.set_block_quiet(pos + d, crate::block::AIR);
        }
        assert_eq!(avaliar(&world, pos), (42, 0), "seco não ativa");
    }

    #[test]
    fn condutor_aura_core_all_support_counts_and_boundaries() {
        let p=IVec3::new(-100,120,90);
        let feet=Vec3::new(-100.,120.,90.);
        for n in 0..=u8::MAX {
            let expected=match n {
                16..=20=>32,21..=27=>48,28..=34=>64,35..=41=>80,42=>96,_=>0
            };
            assert_eq!(raio(n),expected,"support count {n}");
            if expected>0{
                let r=expected as f32;
                assert!(cobre(n,p,feet+Vec3::new(r-0.1,0.,0.)));
                assert!(!cobre(n,p,feet+Vec3::new(r,0.,0.)));
                assert!(!cobre(n,p,feet+Vec3::new(-r+0.1,0.,0.)));
                assert!(cobre(n,p,feet+Vec3::new(-r+1.1,0.,0.)));
                assert!(!cobre(n,p,feet+Vec3::new(0.75*r,0.,0.75*r)));
            }else{
                assert!(!cobre(n,p,feet));
            }
        }
        assert!(!cobre(42,p,Vec3::new(f32::NAN,0.,0.)));
        assert!(!cobre(42,IVec3::new(i32::MIN,0,0),Vec3::new(i32::MAX as f32,0.,0.)));
        println!("CONDUTOR_AURA_CORE_OK counts=256 strict=1 nonfinite=1 overflow_guard=1");
    }

    #[test]
    fn raio_por_contagem_e_aura_aplica_e_expira() {
        for (n, nivel, dentro, fora) in
            [(16usize, 1u8, 31.0f32, 32.0f32), (24, 2, 47.0, 48.0), (42, 3, 95.0, 96.0)]
        {
            let (mut world, pos) = mundo_com_armacao(n);
            assert_eq!(avaliar(&world, pos).1, nivel);
            let centro = Vec3::new(8.5, 64.5, 8.5);
            assert!(cobre(n as u8, pos, centro + Vec3::new(dentro, 0.0, 0.0)));
            assert!(!cobre(n as u8, pos, centro + Vec3::new(fora, 0.0, 0.0)));
            // Aura: molhado dentro do raio ganha o efeito; seco ou
            // fora, não. O registro vem do set_block do mundo.
            let mut survival = SurvivalState::new();
            let mut mobs = Vec::new();
            let pes = Vec3::new(8.5 + dentro, 64.01, 8.5);
            let mut estado = std::mem::take(&mut world.condutores);
            tick(&world, &mut estado, 1.0, Some((pes, true)), &mut survival, &mut mobs, None::<fn(Vec3)->bool>);
            assert!(survival.effects.has(EffectKind::ConduitPower), "nível {nivel}");
            world.condutores = estado;
            // Expira sozinho depois da duração reaplicada.
            survival.tick(AURA_DURACAO + 1.0);
            assert!(!survival.effects.has(EffectKind::ConduitPower));
            // Seco dentro do raio: sem aura.
            let mut estado = std::mem::take(&mut world.condutores);
            tick(&world, &mut estado, 1.0, Some((pes, false)), &mut survival, &mut mobs, None::<fn(Vec3)->bool>);
            assert!(!survival.effects.has(EffectKind::ConduitPower), "seco nível {nivel}");
            world.condutores = estado;
        }
    }

    #[test]
    fn ataque_so_completo_hostil_molhado_e_perto() {
        let (mut world, pos) = mundo_com_armacao(42);
        // Água no entorno do alvo próximo (hostil molhado).
        let perto = Vec3::new(11.5, 63.0, 8.5);
        world.set_block_quiet(IVec3::new(11, 63, 8), WATER);
        world.set_block_quiet(IVec3::new(11, 64, 8), WATER);
        let mut mobs = vec![
            Mob::new(MobKind::Zombie, perto, 1),
            Mob::new(MobKind::Zombie, Vec3::new(30.5, 63.0, 8.5), 2), // longe
            Mob::new(MobKind::Pig, perto, 3),                            // pacífico
        ];
        let vida = mobs[0].health;
        let mut survival = SurvivalState::new();
        let mut estado = std::mem::take(&mut world.condutores);
        // Primeiro pulso ataca; o seguinte (1 s) ainda não.
        let ev = tick(&world, &mut estado, 1.0, None, &mut survival, &mut mobs, None::<fn(Vec3)->bool>);
        assert_eq!(ev.ativos, vec![(pos, 3)]);
        assert_eq!(ev.atingidos.len(), 1);
        assert_eq!(mobs[0].health, vida - ATAQUE_DANO);
        assert_eq!(mobs.len(), 3, "ninguém morreu nem sumiu");
        let ev = tick(&world, &mut estado, 1.0, None, &mut survival, &mut mobs, None::<fn(Vec3)->bool>);
        assert!(ev.atingidos.is_empty(), "período de 2 s");
        let ev = tick(&world, &mut estado, 1.0, None, &mut survival, &mut mobs, None::<fn(Vec3)->bool>);
        assert_eq!(ev.atingidos.len(), 1);
        assert_eq!(mobs[0].health, vida - 2.0 * ATAQUE_DANO);
        world.condutores = estado;
        // Nível 2 (24) não ataca.
        let (mut world, _pos) = mundo_com_armacao(24);
        world.set_block_quiet(IVec3::new(11, 63, 8), WATER);
        world.set_block_quiet(IVec3::new(11, 64, 8), WATER);
        let mut mobs = vec![Mob::new(MobKind::Zombie, perto, 1)];
        let mut estado = std::mem::take(&mut world.condutores);
        let ev = tick(&world, &mut estado, 1.0, None, &mut survival, &mut mobs, None::<fn(Vec3)->bool>);
        assert!(ev.atingidos.is_empty());
        assert_eq!(mobs[0].health, vida);
    }

    fn index_reference(chunk:&Chunk)->Vec<IVec3>{
        let (ox,oz)=chunk.pos.origin();let mut result=Vec::new();
        for y in 0..WORLD_HEIGHT{for z in 0..CHUNK_SIZE{for x in 0..CHUNK_SIZE{
            if chunk.get(x,y,z)==BLOCO{result.push(IVec3::new(ox+x,y,oz+z));}
        }}}
        result
    }

    #[test]
    fn condutor_index_exact_order_stale_high_ids_and_rebuild(){
        use crate::block::{AIR,STONE};
        use crate::chunk::SECTION_HEIGHT;
        let mut c=Chunk::new(ChunkPos::new(-3,5));
        for (x,y,z) in [(15,0,0),(0,15,15),(8,16,3),(1,127,9),(4,128,7),(0,255,15),(15,255,15)]{
            c.set(x,y,z,BLOCO);
        }
        c.set(1,33,2,BlockId(4095)); // unknown non-conduit
        let expected=index_reference(&c);
        assert_eq!(expected.len(),7);assert_eq!(posicoes(&c),expected);
        // Stale unknown marker in a still-nonempty section is safe.
        c.set(0,15,15,AIR);c.set(15,0,0,AIR);c.set(2,1,3,STONE);
        assert!(c.section_summary(0).has_unknown_id);
        assert_eq!(posicoes(&c),index_reference(&c));
        let rebuilt=Chunk::from_blocks(c.pos,c.blocks().to_vec()).unwrap();
        assert!(!rebuilt.section_summary(0).has_unknown_id);
        assert_eq!(posicoes(&rebuilt),posicoes(&c));
        for sec in 0..crate::chunk::SECTIONS_PER_CHUNK{
            let y=sec as i32*SECTION_HEIGHT+15;
            c.set(3,y,5,BLOCO);
        }
        assert_eq!(posicoes(&c),index_reference(&c));
        // Independent native generated chunks, including negative coordinates.
        for seed in [7,42,91]{for (x,z) in [(0,0),(1,-3),(-2,4)]{
            let mut ch=crate::generation::generate_chunk(seed,ChunkPos::new(x,z));
            assert_eq!(posicoes(&ch),index_reference(&ch));
            ch.set(5,112,7,BLOCO);ch.set(11,191,8,BLOCO);
            assert_eq!(posicoes(&ch),index_reference(&ch));
        }}
        // World replacement/removal only touches that chunk's registry.
        let mut w=World::new(7);let cp=c.pos;
        let expected=posicoes(&c);
        w.insert_chunk(c);
        assert_eq!(w.condutores.mapa.len(),expected.len());
        for at in expected{assert!(w.condutores.mapa.contains_key(&at));}
        let mut replacement=Chunk::new(cp);replacement.set(1,52,3,BLOCO);
        let only=posicoes(&replacement)[0];w.insert_chunk(replacement);
        assert_eq!(w.condutores.mapa.len(),1);assert!(w.condutores.mapa.contains_key(&only));
        w.remove_chunk(cp).unwrap();assert!(w.condutores.mapa.is_empty());
        println!("CONDUTOR_INDEX_EXACT_OK boundaries=7 stale=1 rebuilt=1 generated=9 all_sections=1 lifecycle=1 order_exact=1");
    }

    #[test]
    #[ignore]
    fn condutor_index_ab_benchmark(){
        use std::{hint::black_box,time::Instant};
        use crate::{block::STONE,chunk::{SECTION_HEIGHT,SECTION_VOLUME,SECTIONS_PER_CHUNK}};
        let generated=(0..12).map(|i|crate::generation::generate_chunk(7+i as u64,ChunkPos::new(i-6,(i*3)%5-2))).collect::<Vec<_>>();
        let mut sparse=Vec::new();let mut dense=Vec::new();
        for i in 0..12 {
            let mut c=Chunk::new(ChunkPos::new(i,0));
            for y in 0..128{c.set(1,y,1,STONE);}
            c.set(5,(i*17)%240,7,BLOCO);
            c.set(6,(i*17+16)%240,8,BlockId(4095)); // other high ID
            sparse.push(c);
            let mut d=Chunk::new(ChunkPos::new(i,1));
            for sec in 0..SECTIONS_PER_CHUNK{
                d.set(2,sec as i32*SECTION_HEIGHT,4,BlockId(4095));
            }
            d.set(8,53,4,BLOCO);
            dense.push(d);
        }
        for (name,chunks) in [("generated",generated),("sparse",sparse),("all_sections_marked",dense)]{
            let full=chunks.len()*SECTION_VOLUME*SECTIONS_PER_CHUNK;
            let scan=chunks.iter().flat_map(|c|c.section_summaries()).filter(|s|!s.is_empty()&&s.any_id(|id|id==BLOCO)).count()*SECTION_VOLUME;
            for c in &chunks{assert_eq!(posicoes(c),index_reference(c));}
            let run=|f:fn(&Chunk)->Vec<IVec3>|{
                let start=Instant::now();let mut count=0;
                for _ in 0..30{for c in &chunks{count+=black_box(f(black_box(c))).len();}}
                (start.elapsed().as_secs_f64()*1000.,black_box(count))
            };
            let (mut before,mut after)=(Vec::new(),Vec::new());
            for pass in 0..11{
                let (a,b)=if pass%2==0{(run(index_reference),run(posicoes))}else{let n=run(posicoes);let old=run(index_reference);(old,n)};
                assert_eq!(a.1,b.1);before.push(a.0);after.push(b.0);
            }
            before.sort_by(f64::total_cmp);after.sort_by(f64::total_cmp);
            let (old,new)=(before[5],after[5]);
            println!("CONDUTOR_INDEX_AB cohort={name} chunks={} scanned_before={full} scanned_after={scan} old_p50_ms={old:.4} new_p50_ms={new:.4} reduction_pct={:.2}",chunks.len(),100.*(1.-new/old));
            // Declare guard before measurement: >=15% gain ordinary
            // and sparse, <=5% slowdown all marked (worst case).
            if name=="all_sections_marked"{assert!(new<=1.05*old);}
            else{assert!(new<=0.85*old);}
        }
        println!("CONDUTOR_INDEX_AB_OK order_exact=1 cohorts=3 rounds=11");
    }

    #[test]
    fn registro_segue_colocar_quebrar_e_chunk() {
        let (mut world, pos) = mundo_com_armacao(16);
        assert!(world.condutores.mapa.contains_key(&pos), "set_block registra");
        world.set_block(pos, crate::block::AIR);
        assert!(!world.condutores.mapa.contains_key(&pos), "quebrar remove");
        // Chunk que sai e volta reindexa sem duplicar.
        world.set_block(pos, BLOCO);
        let chunk = world.remove_chunk(ChunkPos::new(0, 0)).unwrap();
        assert!(!world.condutores.mapa.contains_key(&pos));
        world.insert_chunk(chunk);
        assert_eq!(world.condutores.mapa.len(), 1);
        assert!(world.condutores.mapa.contains_key(&pos));
    }

    #[test]
    fn receita_bloco_e_item_registrados() {
        // Receita clássica: 8 conchas ao redor do coração do mar.
        let receita = crate::crafting::recipes()
            .into_iter()
            .find(|r| r.output == ITEM)
            .expect("receita do condutor");
        assert_eq!((receita.width, receita.height, receita.output_count), (3, 3, 1));
        assert_eq!(receita.pattern[4], Some(crate::item::ITEM_HEART_OF_THE_SEA));
        assert_eq!(
            receita.pattern.iter().filter(|c| **c == Some(crate::item::ITEM_NAUTILUS_SHELL)).count(),
            8
        );
        let blocos = crate::block::BlockRegistry::new();
        let def = blocos.get(BLOCO);
        assert_eq!(def.name, "condutor oceanico");
        assert_eq!(def.drop, Some((ITEM, 1, 1)));
        let itens = crate::item::ItemRegistry::new();
        let item = itens.get(ITEM).expect("item do condutor");
        assert_eq!(item.name, "condutor oceanico");
        assert_eq!(item.places, Some(BLOCO));
        assert_eq!(EffectKind::ConduitPower.name(), "poder do condutor");
        assert_eq!(EffectKind::ConduitPower.id(), 22);
    }
}
