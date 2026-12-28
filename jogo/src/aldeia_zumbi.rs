//! Visitas e caravanas da prévia. A lista local é limitada, inclusive no disco.
use crate::{
    block::{BlockId, AIR},
    dye_palette::DyeColor,
    item::*,
    math::{IVec3, Vec3},
    mobs::{Mob, MobKind},
    village::{offer, TradeOffer},
    world::World,
};
/// Teia da mina abandonada ja existe na G35 (COBWEB=947,
/// TILE_COBWEB, texpack block/cobweb): o porte reusa, sem camada
/// extra de atlas nem registro duplicado (decisao Geral 36).
pub const TEIA: BlockId = crate::block::COBWEB;
pub fn tile() -> u16 {
    crate::texture::TILE_COBWEB
}
/// QA residents have retained profession/home data. The old ALZ1
/// carrier used Zombie with that metadata; the typed resident uses the
/// native ZombieVillager ID. A normal zombie or igloo resident has no
/// such metadata and must not be enrolled in this carrier.
pub fn infectado(m: &Mob) -> bool {
    matches!(m.kind, MobKind::Zombie | MobKind::ZombieVillager) && m.villager.is_some()
}
pub fn infectar(m: &mut Mob) {
    m.kind = MobKind::ZombieVillager;
}
pub fn curar(m: &mut Mob, i: &mut Inventory) -> bool {
    if !infectado(m)
        || m.health <= 0.
        || m.effects
            .amplifier(crate::alchemy::EffectKind::Weakness)
            .is_none()
        || i.held().map(|s| s.item) != Some(ITEM_GOLDEN_APPLE)
        || !i.consume_from(i.selected, 1)
    {
        return false;
    }
    let mut novo = Mob::new(MobKind::Villager, m.pos, m.id);
    novo.id = m.id;
    novo.villager = m.villager;
    novo.home_center = m.home_center;
    *m = novo;
    true
}
/// Dedicated merchant UI proof room; existing ALZ1 remains unchanged.
#[cfg(feature="qa-trader-native-menu")]
pub mod trader_menu_scope {
    pub const SLUG:&str="qa-comerciante-menu";
    pub const SEED:u64=0x545241444552;
    pub const ROOT_MARKER:&str="qa-trader-menu-root.txt";
    pub const ROOM_MARKER:&str="qa-trader-menu-room.txt";
    pub const ROOT_MAGIC:&[u8]=b"TECHCRAFT TRADER MENU ROOT 1\n";
    pub const ROOM_MAGIC:&[u8]=b"TECHCRAFT TRADER MENU ROOM 1\n";
}
/// Separate signed room, never reuses the active trade menu stage.
#[cfg(feature="qa-llama-player-lead")]
pub mod llama_lead_scope{
    pub const SLUG:&str="qa-lhama-trela";
    pub const SEED:u64=0x4c4541444c4c;
    pub const ROOT_MARKER:&str="qa-llama-lead-root.txt";
    pub const ROOM_MARKER:&str="qa-llama-lead-room.txt";
    pub const ROOT_MAGIC:&[u8]=b"TECHCRAFT LLAMA LEAD ROOT 1\n";
    pub const ROOM_MAGIC:&[u8]=b"TECHCRAFT LLAMA LEAD ROOM 1\n";
}
pub const MAX: usize = 12;
#[derive(Clone, Debug, PartialEq)]
pub struct Lhama {
    pub pos: Vec3,
    pub forca: u8,
    pub vida: f32,
    pub domada: bool,
    pub cor: Option<DyeColor>,
    /// None = legacy wool decoration; Some(true) = actual paid red
    /// carpet, Some(false) = Creative red carpet with no item debit.
    pub red_carpet_paid: Option<bool>,
    /// Exactly one canonical lead paid by the Survival player.
    #[cfg(feature="qa-llama-player-lead")] pub paid_player_lead:bool,
    pub bau: bool,
    pub carga: Vec<ItemStack>,
    pub yaw: f32,
}
impl Lhama {
    pub fn nova(pos: Vec3, forca: u8) -> Self {
        Self {
            pos,
            forca: forca.clamp(1, 5),
            vida: 22.,
            domada: false,
            cor: None,
            red_carpet_paid:None,
            #[cfg(feature="qa-llama-player-lead")] paid_player_lead:false,
            bau: false,
            carga: vec![],
            yaw: 0.,
        }
    }
    #[cfg(feature="qa-llama-player-lead")]
    pub fn attach_paid_lead(&mut self,i:&mut Inventory,r:&ItemRegistry)->bool{
        if self.paid_player_lead||!self.domada||self.vida<=0. {return false;}
        let Some(held)=i.held()else{return false;};
        if (ItemStack{count:1,..held})!=ItemStack::new(r,ITEM_LEAD,1)
            ||!i.consume_from(i.selected,1){return false;}
        self.paid_player_lead=true;true
    }
    #[cfg(feature="qa-llama-player-lead")]
    pub fn release_paid_lead(&mut self,r:&ItemRegistry)->Option<ItemStack>{
        std::mem::take(&mut self.paid_player_lead).then(||ItemStack::new(r,ITEM_LEAD,1))
    }
    /// Use the existing 6/10 carrier. Movement is the local llama's
    /// terrain-supported step, not a claim of exact Java elasticity.
    #[cfg(feature="qa-llama-player-lead")]
    pub fn step_paid_lead(&mut self,w:&World,anchor:Vec3,dt:f32)->bool{
        if !self.paid_player_lead{return false;}
        use crate::vela_corda::{leash_pull,LeashPull,LEASH_PULL_DIST};
        match leash_pull(self.pos,anchor){
            LeashPull::Break=>true,
            LeashPull::Free=>false,
            LeashPull::Pull{dir,speed_scale}=>{
                let dist=(anchor-self.pos).length();
                let q=self.pos+dir*(dt.max(0.).min(0.05)*4.*speed_scale).min(dist-LEASH_PULL_DIST);
                let b=q.block_pos();
                if let Some(s)=apoio(w,b.x,b.z,b.y){self.pos=Vec3::new(q.x,s.y,q.z);self.yaw=dir.x.atan2(dir.z);}
                false
            }
        }
    }
    pub fn capacidade(&self) -> usize {
        if self.bau {
            3 * self.forca as usize
        } else {
            0
        }
    }
    pub fn usar(&mut self, i: &mut Inventory, r: &ItemRegistry) {
        self.usar_com_modo(i,r,false)
    }
    pub fn usar_com_modo(&mut self,i:&mut Inventory,r:&ItemRegistry,creative:bool){
        let Some(s) = i.held() else {
            if let Some(&c) = self.carga.last() {
                if i.room_for(&c, r) >= c.count {
                    i.add(c, r);
                    self.carga.pop();
                }
            }
            return;
        };
        if !self.domada {
            if s.item == ITEM_WHEAT && i.consume_from(i.selected, 1) {
                self.domada = true
            }
            return;
        }
        if !self.bau && s.item == ITEM_CHEST {
            self.bau = i.consume_from(i.selected, 1);
            return;
        }
        // G38 only registers red carpet (Item1804). A wool block is
        // not a blanket item; it may still be put in cargo if a chest is
        // installed. Keep every legacy decoration without converting it.
        if s.item==ITEM_RED_CARPET {
            if self.cor.is_none()&&(creative||i.consume_from(i.selected,1)){
                self.cor=Some(DyeColor::Red);
                self.red_carpet_paid=Some(!creative);
            }
            return;
        }
        if self.carga.len() < self.capacidade() && crate::save::alz1_cargo_stack(s,r) {
            self.carga.push(s);
            i.slots[i.selected] = None;
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Comerciante {
    pub pos: Vec3,
    pub restante: f32,
    pub invisivel: bool,
    pub usos: [u8; 4],
    pub indice: u8,
    pub gole: f32,
    pub cor: DyeColor,
}
/// A situação da oferta é derivada do mesmo plano atômico usado na
/// compra. Não persiste nem muda a tabela de ofertas da prévia.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompraEstado {
    Pronta,
    Selecionar,
    Indisponivel,
    Esgotada,
    MaoInvalida,
    SemSaldo,
    SemEspaco,
}
impl CompraEstado {
    pub fn dica(self) -> &'static str {
        match self {
            Self::Pronta=>"Botao direito: comprar",
            Self::Selecionar=>"Mao vazia: proxima oferta",
            Self::Indisponivel=>"Oferta indisponivel",
            Self::Esgotada=>"Esgotado",
            Self::MaoInvalida=>"Use esmeralda comum",
            Self::SemSaldo=>"Esmeraldas insuficientes",
            Self::SemEspaco=>"Inventario cheio",
        }
    }
}
impl Comerciante {
    pub fn ofertas(&self) -> [TradeOffer; 4] {
        [
            offer(1, ITEM_EMERALD, 3, ITEM_SAPLING, 1, 5, 0),
            offer(1, ITEM_EMERALD, 1, self.cor.dye(), 3, 8, 0),
            offer(1, ITEM_EMERALD, 2, ITEM_CACTUS, 1, 4, 0),
            offer(1, ITEM_EMERALD, 2, ITEM_ICE, 2, 3, 0),
        ]
    }
    pub fn oferta_atual(&self) -> Option<(usize, TradeOffer)> {
        let k=self.indice as usize;
        self.ofertas().get(k).copied().map(|o|(k,o))
    }
    fn preparar_compra(&self,i:&Inventory,r:&ItemRegistry)->Result<(usize,Inventory),CompraEstado>{
        if self.invisivel{return Err(CompraEstado::Indisponivel);}
        let (k,o)=self.oferta_atual().ok_or(CompraEstado::Indisponivel)?;
        let Some(held)=i.held() else{return Err(CompraEstado::Selecionar);};
        if self.usos[k]>=o.max_uses{return Err(CompraEstado::Esgotada);}
        // A mão inicia esta compra direta QA. Uma esmeralda especial
        // não deve autorizar um débito de esmeraldas comuns escondidas.
        if (ItemStack{count:1,..held})!=ItemStack::new(r,o.cost_item,1){
            return Err(CompraEstado::MaoInvalida);
        }
        let mut inv=i.clone();
        if !inv.remove_plain_item(o.cost_item,o.cost_count.into()){
            return Err(CompraEstado::SemSaldo);
        }
        // Teste após o débito tentativo: pagar pode liberar exatamente
        // o slot que o resultado precisa, inclusive mochila lotada.
        if inv.add(ItemStack::new(r,o.result_item,o.result_count),r).is_some(){
            return Err(CompraEstado::SemEspaco);
        }
        Ok((k,inv))
    }
    pub fn estado_compra(&self,i:&Inventory,r:&ItemRegistry)->CompraEstado{
        // Um plano sobre 36 slots (sem alocação/efeito), somente ao
        // consultar o vendedor na mira. A confirmação recalcula.
        self.preparar_compra(i,r).map_or_else(|e|e,|_|CompraEstado::Pronta)
    }
    pub fn usar(&mut self,i:&mut Inventory,r:&ItemRegistry)->bool{
        match self.preparar_compra(i,r){
            Ok((k,inv))=>{*i=inv;self.usos[k]+=1;true}
            Err(CompraEstado::Selecionar)=>{self.indice=(self.indice+1)%4;false}
            Err(_)=>false,
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Estado {
    pub espera: f32,
    pub visita: Option<Comerciante>,
    pub lhamas: Vec<Lhama>,
    pub lider: Option<usize>,
    pub rodada: u32,
}
impl Default for Estado {
    fn default() -> Self {
        Self {
            espera: 0.5,
            visita: None,
            lhamas: vec![],
            lider: None,
            rodada: 0,
        }
    }
}
fn apoio(w: &World, x: i32, z: i32, y: i32) -> Option<Vec3> {
    for h in [y, y + 1, y - 1] {
        let p = IVec3::new(x, h, z);
        if w.is_resident(p)
            && w.is_solid(IVec3::new(x, h - 1, z))
            && w.get_block(p) == AIR
            && w.get_block(IVec3::new(x, h + 1, z)) == AIR
        {
            return Some(Vec3::new(x as f32 + 0.5, h as f32, z as f32 + 0.5));
        }
    }
    None
}
impl Estado {
    pub(crate) fn valid_cargo(&self,r:&ItemRegistry)->bool{
        self.lhamas.iter().all(|l|l.carga.len()<=l.capacidade()&&l.carga.iter().all(|&s|crate::save::alz1_cargo_stack(s,r)))
    }
    #[cfg(feature="qa-llama-player-lead")]
    pub fn has_paid_leads(&self)->bool{self.lhamas.iter().any(|l|l.paid_player_lead)}
    pub fn chegar(&mut self, pos: Vec3, seed: u64) -> bool {
        if self.visita.is_some() || self.lhamas.len() + 2 > MAX {
            return false;
        }
        let h = seed
            .wrapping_add(self.rodada as u64)
            .wrapping_mul(0x9e3779b97f4a7c15);
        self.rodada = self.rodada.wrapping_add(1);
        self.visita = Some(Comerciante {
            pos,
            restante: 3.,
            invisivel: false,
            usos: [0; 4],
            indice: 0,
            gole: 0.,
            cor: DyeColor::ALL[(h >> 60) as usize],
        });
        for (k, x) in [-2., 2.].into_iter().enumerate() {
            self.lhamas.push(Lhama::nova(
                pos + Vec3::new(x, 0., 0.),
                1 + ((h >> (8 * k)) % 5) as u8,
            ))
        }
        true
    }
    pub fn ciclo(&mut self, w: &World, p: Vec3, dias: f32, noite: bool) -> Option<Bebida> {
        if let Some(v) = &mut self.visita {
            v.restante -= dias;
            v.gole = (v.gole - dias * 600.).max(0.);
            if v.restante <= 0. {
                self.visita = None;
                self.lhamas.retain(|l| l.domada);
                self.lider = None;
                self.espera = 1.;
            } else if v.invisivel != noite {
                v.invisivel = noite;
                v.gole = 1.2;
                return Some(if noite {
                    Bebida::Invisibilidade
                } else {
                    Bebida::Leite
                });
            }
        } else {
            self.espera -= dias;
            if self.espera <= 0. {
                self.espera = 0.025;
                let b = p.block_pos();
                for (dx, dz) in [(12, 0), (-12, 0), (0, 12), (0, -12)] {
                    let (x, z) = (b.x + dx, b.z + dz);
                    let y = w.surface_height(x, z) + 1;
                    if (y - b.y).abs() > 5
                        || ![-2, 2]
                            .iter()
                            .all(|d| apoio(w, x + d, z, y).is_some_and(|q| q.y == y as f32))
                    {
                        continue;
                    }
                    if let Some(q) = apoio(w, x, z, y) {
                        if self.chegar(q, w.seed) {
                            break;
                        }
                    }
                }
            }
        }
        None
    }
    pub fn caravana(&mut self, w: &World, p: Vec3, dt: f32) {
        let Some(k) = self.lider else { return };
        let mut alvo = p;
        for j in 0..self.lhamas.len() {
            let n = (k + j) % self.lhamas.len();
            let l = &self.lhamas[n];
            if !l.domada {
                continue;
            }
            let mut d = alvo - l.pos;
            d.y = 0.;
            let dist = d.length();
            if dist > 16. {
                if j == 0 {
                    self.lider = None;
                    return;
                }
                continue;
            }
            // Follow the previous tick's position, so a turn travels down the line.
            alvo = l.pos;
            let step = passo_caravana(dist, dt);
            if step > 0. {
                let q = l.pos + d.normalized() * step;
                if self.lhamas.iter().enumerate().any(|(i, other)| {
                    i != n && bloqueia_passagem(l.pos, q, other.pos)
                }) {
                    continue;
                }
                let l = &mut self.lhamas[n];
                let b = q.block_pos();
                if let Some(s) = apoio(w, b.x, b.z, b.y) {
                    l.pos = Vec3::new(q.x, s.y, q.z);
                    l.yaw = d.x.atan2(d.z);
                }
            }
        }
    }
}
#[derive(Debug, PartialEq)]
pub enum Bebida {
    Invisibilidade,
    Leite,
}

fn passo_caravana(dist: f32, dt: f32) -> f32 {
    let gap = dist - 1.9;
    if gap <= 0.002 || dt <= 0.0 {
        return 0.0;
    }
    // Ease into the stop. Bound long ticks so a single step cannot skip a neighbour.
    let t = dt.min(0.1);
    (4.0 * t).min(gap * (1.0 - (-6.0 * t).exp()))
}

fn bloqueia_passagem(from: Vec3, to: Vec3, other: Vec3) -> bool {
    if (other.y - from.y).abs() >= 1.9 {
        return false;
    }
    let distance2 = |p: Vec3| (p.x - other.x).powi(2) + (p.z - other.z).powi(2);
    let next = distance2(to);
    // A crowded spawn must still be able to separate.
    next < 0.96 * 0.96 && next < distance2(from)
}

#[cfg(test)]
mod testes_caravana {
    use super::*;

    #[test]
    fn caravana_assenta_sem_ultrapassar() {
        for hz in [30, 60, 180] {
            let dt = 1.0 / hz as f32;
            let mut gap = 8.0;
            for _ in 0..hz * 5 {
                gap -= passo_caravana(gap, dt);
                assert!(gap >= 1.9);
            }
            assert!(gap <= 1.9021);
            assert_eq!(passo_caravana(gap, dt), 0.0);
        }
    }

    #[test]
    fn caravana_respeita_vizinho_e_permite_afastamento() {
        let p = |x| Vec3::new(x, 0.0, 0.0);
        assert!(bloqueia_passagem(p(1.1), p(0.8), p(0.0)));
        assert!(!bloqueia_passagem(p(0.5), p(0.8), p(0.0)));
        assert!(passo_caravana(10.0, 3.0) <= 0.4);
    }
}
