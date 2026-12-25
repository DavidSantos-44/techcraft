//! Sistemas locais da Cidade do Silêncio. Os relógios usam ticks de 50 ms.
use crate::{
    block::BlockId,
    chunk::ChunkPos,
    item::*,
    math::{IVec3, Vec3},
    world::World,
};
pub mod guardiao;
pub mod ruinas;
use guardiao::Guardiao;
// IDs remapeados no merge do PR #154: os 1150..=1155 do Astra
// colidiam com o jogo atual (blocos e itens ate 3003). Blocos
// 3100..=3104 e itens 3100..=3105, so com qa-cidade-ancestral.
// Bloco e item sao espacos separados: quem liga os dois e a
// tabela BLOCOS/ITENS abaixo, nunca a igualdade numerica.
pub const VEIA: BlockId = BlockId(3100);
pub const SENSOR: BlockId = BlockId(3101);
pub const GRITADOR: BlockId = BlockId(3102);
pub const CATALISADOR: BlockId = BlockId(3103);
pub const VELA: BlockId = BlockId(3104);
pub const BLOCOS: [BlockId; 5] = [VEIA, SENSOR, GRITADOR, CATALISADOR, VELA];
pub const ITEM_VEIA: ItemId = ItemId(3100);
pub const ITEM_SENSOR: ItemId = ItemId(3101);
pub const ITEM_GRITADOR: ItemId = ItemId(3102);
pub const ITEM_CATALISADOR: ItemId = ItemId(3103);
pub const ITEM_VELA: ItemId = ItemId(3104);
pub const FRAGMENTO: ItemId = ItemId(3105);
/// Item de cada bloco (mesmo indice de BLOCOS) + o fragmento,
/// que nao coloca bloco.
pub const ITENS: [ItemId; 6] = [
    ITEM_VEIA,
    ITEM_SENSOR,
    ITEM_GRITADOR,
    ITEM_CATALISADOR,
    ITEM_VELA,
    FRAGMENTO,
];
pub const NOMES: [&str; 6] = [
    "Veia de trevas",
    "Sensor sonoro",
    "Gritador",
    "Catalisador",
    "Vela de âmbar",
    "Fragmento de disco",
];
pub fn tile(i: u16) -> u16 {
    // Faixa fixa no fim do atlas: 1251..=1258.
    crate::texture::TILE_CIDADE_FIRST + i
}
pub fn pixel(i: u16, x: u32, y: u32) -> [u8; 4] {
    let (x, y) = (x / 4, y / 4);
    let (a, b) = (x.abs_diff(8), y.abs_diff(8));
    let c = match i {
        0 if (x + 2 * y) % 9 < 2 || (x + 16 - y) % 11 == 0 => [32, 136, 136],
        1 if a + b == 5 || a + b <= 1 => [48, 229, 212],
        2 if (a == 3 || a == 6) && b <= 5 => [214, 198, 158],
        3 if (a + b) % 4 == 0 => [127, 211, 165],
        4 if a <= 2 && y >= 6 => [248, 183, 98],
        4 if a + b.min(5) <= 6 && y < 6 && a <= 1 => [255, 247, 196],
        4 => return [0; 4],
        5 if x >= y && a * a + b * b < 48 && a + b > 2 => [81, 178, 153],
        5 => return [0; 4],
        6 if a <= 1 && b <= 4 => [245, 141, 57],
        7 if b % 4 == 0 => [93, 151, 139],
        _ => [12, 25 + ((x * 5 + y * 7) % 13) as u8, 42],
    };
    [c[0], c[1], c[2], 255]
}
pub fn indexado(b: BlockId) -> bool {
    matches!(b, SENSOR | GRITADOR | CATALISADOR)
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Evento {
    Passo = 1,
    Corrida = 2,
    Impacto = 3,
    Porta = 6,
    Dano = 7,
    Bau = 10,
    Quebra = 12,
    Coloca = 13,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pulso {
    pub pos: IVec3,
    pub forca: u8,
    pub frequencia: u8,
    pub ticks: u8,
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(crate) struct FaseNatural {pub pos:IVec3,pub aviso:u8,pub restantes:u8}
#[derive(Default, Debug)]
pub struct Estado {
    pub avisos: u8,
    pub decaimento: u16,
    pub intervalo: u16,
    pub trevas: u16,
    pub guardiao: Option<Guardiao>,
    pub pulsos: Vec<Pulso>,
    /// Lista negativa legada CTS1 (catalisador). A autorização é positiva
    /// no chunk gerado, independente de esta lista conter a posição.
    pub(crate) gritadores_sem_invocacao: Vec<IVec3>,
    /// Gritos de alarme colocados/espalhados têm recarga local de 90
    /// ticks, sem tocar o rastreador global de aviso do jogador.
    pub(crate) gritos_locais: Vec<(IVec3,u8)>,
    /// Aviso capturado pelo BE no início; só responde no fim de 90 ticks.
    pub(crate) fase_natural:Option<FaseNatural>,
    /// Último alvo survival observado pelo App. Só para resposta no
    /// onRemove, que não recebe o jogador. Não é dado persistente.
    pub(crate) alvo_ultimo:Option<Vec3>,
    pub(crate) surgiu_ao_remover:bool,
    pub(crate) tempo: f32,
    pub(crate) ambiente: u16,
}
#[derive(Default)]
pub struct Retorno {
    pub mudou: Vec<IVec3>,
    pub grito: Option<IVec3>,
    pub ataque: Option<guardiao::Ataque>,
    pub som: Option<IVec3>,
    pub surgir: bool,
}
impl Estado {
    fn limpar_gritador(&mut self,p:IVec3) {
        self.gritadores_sem_invocacao.retain(|&q|q!=p);
        self.gritos_locais.retain(|&(q,_)|q!=p);
    }
    pub fn sinal(&self, p: IVec3) -> u8 {
        self.pulsos
            .iter()
            .find(|v| v.pos == p && v.ticks > 10)
            .map_or(0, |v| v.forca)
    }
    pub fn nevoa(&self, intensidade: f32) -> f32 {
        let r = self.trevas as f32;
        (r / 30.).min(1.) * (0.76 + 0.22 * (r * 0.07854).sin()) * intensidade.clamp(0., 1.)
    }
}
pub fn meio(p: IVec3) -> Vec3 {
    Vec3::new(p.x as f32 + 0.5, p.y as f32 + 0.5, p.z as f32 + 0.5)
}
fn distancia(p: IVec3, q: IVec3) -> f32 {
    (meio(p) - meio(q)).length()
}
fn la(w: &World, p: IVec3) -> bool {
    crate::dye_palette::DyeColor::from_block(w.get_block(p)).is_some()
}
fn abafado(w: &World, p: IVec3, q: IVec3) -> bool {
    let d = meio(q) - meio(p);
    let n = (d.length() * 3.).ceil() as u32;
    (1..n).any(|i| la(w, (meio(p) + d * (i as f32 / n as f32)).block_pos()))
}
// Consulta somente os índices dos chunks que cruzam o raio. A ordem local
// independe de quando os chunks chegaram ou foram restaurados.
fn proximos(w: &World, p: IVec3, r: i32, alvo: BlockId, oclusao: bool) -> Vec<(IVec3, f32)> {
    let mut lista = Vec::new();
    for z in (p.z - r).div_euclid(16)..=(p.z + r).div_euclid(16) {
        for x in (p.x - r).div_euclid(16)..=(p.x + r).div_euclid(16) {
            if let Some(c) = w.chunk(ChunkPos::new(x, z)) {
                for &i in &c.ecos {
                    let i = i as i32;
                    let q = IVec3::new(x * 16 + i % 16, i / 256, z * 16 + (i / 16) % 16);
                    let d = distancia(p, q);
                    if d <= r as f32 && w.get_block(q) == alvo && (!oclusao || !abafado(w, p, q)) {
                        lista.push((q, d))
                    }
                }
            }
        }
    }
    lista.sort_unstable_by_key(|(v, d)| (d.to_bits(), v.x, v.y, v.z));
    lista
}
// Java 1.21.1: WardenSpawnTracker MAX=4, cooldown=200,
// decaimento após 12000 ticks completos. SculkShriekerBlockEntity
// só chama o rastreador quando CAN_SUMMON; alarme local dura 90 ticks.
pub(crate) const AVISOS_MAX:u8=4;
pub(crate) const INTERVALO_AVISO:u16=200;
pub(crate) const DECAIMENTO_AVISO:u16=12000;
pub(crate) const GRITO_LOCAL_TICKS:u8=90;
pub(crate) const TREVA_RESPOSTA_TICKS:u16=260;
// Java 1.21.1 tryRespond: resposta só com warning>0; tentativa de
// invocação no aviso 4. Preservamos o candidato/guardião único do Astra.
fn responder(w:&mut World,fase:FaseNatural,alvo:Option<Vec3>,out:&mut Retorno){
    if fase.aviso==0{return;}
    if fase.aviso>=AVISOS_MAX&&w.cidade.guardiao.is_none(){
        if let Some(g)=Guardiao::nascer(w,fase.pos){w.cidade.guardiao=Some(g);out.surgir=true;}
    }
    // Warden.applyDarknessAround: raio estrito 40, duração260;
    // MobEffectUtil não renova se a duração do mesmo efeito >=200.
    if alvo.is_some_and(|a|(a-meio(fase.pos)).length()<40.)&&w.cidade.trevas<200{
        w.cidade.trevas=TREVA_RESPOSTA_TICKS;
    }
}
/// Java SculkShriekerBlock.onRemove é a exceção: remover enquanto
/// SHRIEKING responde imediatamente, antes de perder a origem do BE.
pub(crate) fn remover_gritador(w:&mut World,p:IVec3){
    if w.cidade.fase_natural.is_some_and(|f|f.pos==p){
        let fase=w.cidade.fase_natural.take().unwrap();
        if w.gritador_natural(p){
            let mut out=Retorno::default();let alvo=w.cidade.alvo_ultimo;
            responder(w,fase,alvo,&mut out);w.cidade.surgiu_ao_remover|=out.surgir;
        }
    }
    w.cidade.limpar_gritador(p);
}

pub fn gritar(w: &mut World, p: IVec3, jogador: Vec3, out: &mut Retorno) {
    if w.get_block(p) != GRITADOR || (meio(p) - jogador).length() > 32. {
        return;
    }
    if !w.gritador_natural(p) {
        let e=&mut w.cidade;
        if e.gritos_locais.iter().any(|&(q,_)|q==p) || e.gritos_locais.len()>=64 {return;}
        e.gritos_locais.push((p,GRITO_LOCAL_TICKS));
        out.grito=Some(p);
        return;
    }
    // O rastreador original recusa se um Warden intersecta caixa de
    // lado 48 centrada no gritador. Preserva-se o único guardião do Astra.
    let c=meio(p);let d=Vec3::new(24.,24.,24.);
    let area=crate::math::Aabb{min:c-d,max:c+d};
    if w.cidade.intervalo>0 || w.cidade.fase_natural.is_some() || w.cidade.guardiao.as_ref().is_some_and(|g|g.caixa().intersects(area)) {return;}
    if !w.fixar_gritador_ativo(p){return;}
    let e = &mut w.cidade;
    out.grito = Some(p);
    e.intervalo = INTERVALO_AVISO;
    e.decaimento = DECAIMENTO_AVISO;
    e.avisos = (e.avisos + 1).min(AVISOS_MAX);
    e.fase_natural=Some(FaseNatural{pos:p,aviso:e.avisos,restantes:GRITO_LOCAL_TICKS});
}
pub fn publicar(
    w: &mut World,
    p: IVec3,
    tipo: Evento,
    jogador: Vec3,
    agachado: bool,
    passo_velado: u8,
) -> Retorno {
    let mut out = Retorno::default();
    let passo = matches!(tipo, Evento::Passo | Evento::Corrida);
    if passo && (agachado || la(w, p + IVec3::new(0, -1, 0))) || la(w, p) {
        return out;
    }
    #[cfg(feature="qa-swift-sneak-native")]
    let raio={let _=passo_velado;8};
    #[cfg(not(feature="qa-swift-sneak-native"))]
    let raio = if passo {8 - 2 * passo_velado.min(3) as i32}else{8};
    if let Some(g) = &w.cidade.guardiao {
        let q = g.pos.block_pos();
        if distancia(p, q) <= raio as f32 * 2. && !abafado(w, p, q) {
            w.cidade.guardiao.as_mut().unwrap().ouvir(meio(p), tipo);
        }
    }
    for (q, d) in proximos(w, p, raio, SENSOR, true) {
        if w.cidade.pulsos.len() >= 64 {
            break;
        }
        if w.cidade.pulsos.iter().any(|a| a.pos == q) {
            continue;
        }
        let forca = 15 - ((d / 8. * 15.) as u8).min(14);
        w.cidade.pulsos.push(Pulso {
            pos: q,
            forca,
            frequencia: tipo as u8,
            ticks: 40,
        });
        out.mudou.push(q);
        out.som.get_or_insert(q);
        if let Some(&(s, _)) = proximos(w, q, 8, GRITADOR, true).first() {
            gritar(w, s, jogador, &mut out)
        }
    }
    out
}
pub fn avancar(w: &mut World, alvo: Option<Vec3>, dt: f32) -> Retorno {
    let mut out = Retorno::default();
    w.cidade.alvo_ultimo=alvo;
    out.surgir=std::mem::take(&mut w.cidade.surgiu_ao_remover);
    w.cidade.tempo += dt.clamp(0., 0.25);
    while w.cidade.tempo >= 0.05 {
        let e = &mut w.cidade;
        e.tempo -= 0.05;
        e.ambiente = e.ambiente.wrapping_add(1);
        e.intervalo = e.intervalo.saturating_sub(1);
        e.trevas = e.trevas.saturating_sub(1);
        if e.avisos > 0 {
            // No Java o relógio começa em 0 e testa >=12000 ANTES
            // de incrementar; o aviso cai no tick 12001, não 12000.
            if e.decaimento == 0 {
                e.avisos -= 1;
                e.decaimento = DECAIMENTO_AVISO;
            } else {
                e.decaimento -= 1;
            }
        }
        e.gritos_locais.retain_mut(|(_,ticks)|{*ticks=ticks.saturating_sub(1);*ticks!=0});
        e.pulsos.retain_mut(|v| {
            v.ticks -= 1;
            if v.ticks == 10 {
                out.mudou.push(v.pos)
            }
            v.ticks != 0
        });
        let fase=e.fase_natural.take().map(|mut f|{
            f.restantes=f.restantes.saturating_sub(1);f
        });
        if let Some(f)=fase.filter(|f|f.restantes>0){e.fase_natural=Some(f);}
        if let Some(mut g) = e.guardiao.take() {
            let a = g.tick(w, alvo);
            if a.is_some() {
                out.ataque = a;
            }
            if !g.sumiu() {
                w.cidade.guardiao = Some(g)
            }
        }
        // Responde depois do tick do guardião já existente: um novo
        // guardião nasce no tick 90 com idade0/emergência intacta.
        if let Some(f)=fase.filter(|f|f.restantes==0){
            if w.gritador_natural(f.pos){responder(w,f,alvo,&mut out);}
        }
    }
    out
}
// Cada bloco convertido consome exatamente um ponto. O excedente continua
// para o sistema normal de orbes. Não substitui contêineres nem construções.
pub fn espalhar(w: &mut World, p: IVec3, xp: u32) -> Vec<IVec3> {
    let mut mudou = vec![];
    if xp == 0 || proximos(w, p, 8, CATALISADOR, false).is_empty() {
        return mudou;
    }
    for r in 0i32..=4 {
        for dx in -r..=r {
            for dz in -r..=r {
                if dx.abs().max(dz.abs()) != r {
                    continue;
                }
                let q = p + IVec3::new(dx, -1, dz);
                use crate::block::{AIR, DEEPSLATE, DIRT, STONE, STONE_BRICKS};
                if !matches!(w.get_block(q), STONE | DEEPSLATE | DIRT | STONE_BRICKS)
                    || w.get_block(q + IVec3::new(0, 1, 0)) != AIR
                {
                    continue;
                }
                let h = crate::structures::hash_region(w.seed, (q.x, q.z), q.y as u64);
                let b = match h % 32 {
                    0 => GRITADOR,
                    1..=3 => SENSOR,
                    _ => VEIA,
                };
                w.set_block_quiet(q, b);
                if b == GRITADOR && !w.cidade.gritadores_sem_invocacao.contains(&q) {
                    w.cidade.gritadores_sem_invocacao.push(q);
                }
                mudou.push(q);
                if mudou.len() >= xp.min(32) as usize {
                    return mudou;
                }
            }
        }
    }
    mudou
}


#[cfg(all(test,feature="qa-swift-sneak-native"))]
#[test]
fn swift_sneak_native_does_not_change_vibration_radius(){
    let p=IVec3::new(4,150,4);let sensor=IVec3::new(10,150,4);
    for level in 0..=3{
        let mut w=World::new(73);w.set_block_quiet(p,crate::block::AIR);w.set_block_quiet(sensor,SENSOR);
        publicar(&mut w,p,Evento::Passo,meio(p),false,level);
        assert_eq!(w.cidade.pulsos.len(),1);assert_eq!(w.cidade.pulsos[0].pos,sensor);
        w.cidade.pulsos.clear();publicar(&mut w,p,Evento::Passo,meio(p),true,level);
        assert!(w.cidade.pulsos.is_empty());
    }
    println!("SWIFT_SNEAK_NATIVE_VIBRATION_OK walking_all_levels=1 crouched_silent=1");
}
