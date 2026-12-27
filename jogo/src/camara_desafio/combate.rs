use super::*;
use crate::{
    alchemy::EffectKind,
    mobs::{Mob, MobKind},
    physics::Player,
    redstone::Redstone,
    survival::SurvivalState,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Disparo {
    Vento,
    Chuva,
}
// O Bogged real já pertence à IA/loot/modelo geral. Apenas a criatura
// de vento ainda usa a adaptação provisória da Câmara.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ArenaMember { Vento, Bogged }
#[derive(Clone, Copy)]
struct Tiro {
    pos: Vec3,
    passo: Vec3,
    vida: u8,
    tipo: Disparo,
}
#[derive(Default)]
pub struct Arena {
    tempo: f32,
    sala: Option<(i32, i32)>,
    ids: Vec<(u64, ArenaMember)>,
    tiros: Vec<Tiro>,
    relogio: u32,
}
pub fn impacto(altura: f32, densidade: u8) -> f32 {
    if altura <= 1.5 {
        return 6.;
    }
    6. + altura.min(3.) * 4.
        + (altura - 3.).clamp(0., 5.) * 2.
        + (altura - 8.).max(0.)
        + altura * 0.5 * densidade.min(5) as f32
}
impl Estado {
    #[cfg(feature="qa-slime-census-carriers")]
    pub(crate) fn owns_trial_census_member(&self,id:u64)->bool{self.arena.ids.iter().any(|(member,_)|*member==id)}
    pub fn perfil(&self, id: u64) -> Option<(Disparo, bool)> {
        let a = &self.arena;
        let tipo = a.ids.iter().find(|e| e.0 == id)?.1;
        (tipo == ArenaMember::Vento).then_some((Disparo::Vento, self.salas.get(&a.sala?)?.sombrio))
    }
    pub fn rastros(&self) -> impl Iterator<Item = (Vec3, u16)> + '_ {
        self.arena.tiros.iter().map(|t| {
            (
                t.pos,
                tile(match t.tipo {
                    Disparo::Vento => 88,
                    Disparo::Chuva => 83,
                }),
            )
        })
    }
    pub fn morte(&mut self, id: u64) -> Vec<(ItemId, u8)> {
        let a = &mut self.arena;
        let Some(i) = a.ids.iter().position(|e| e.0 == id) else {
            return vec![];
        };
        let (_, tipo) = a.ids.swap_remove(i);
        // Bogged usa exclusivamente o loot normal do MobKind; aqui só
        // registramos a baixa da onda e deixamos o chamador fazer o drop.
        let mut drops = if tipo == ArenaMember::Vento { vec![(ITEM_BREEZE_ROD, 1)] } else { vec![] };
        if let Some(recompensa) = self.salas.get_mut(&a.sala.unwrap()).and_then(Ciclo::baixa) {
            drops.extend(recompensa)
        }
        drops
    }
}
pub fn aplicar(tipo: Disparo, p: &mut Player, s: &mut SurvivalState, dir: Vec3) {
    match tipo {
        Disparo::Vento => {
            p.knockback = dir * 9.;
            p.vel.y = 6.;
        }
        Disparo::Chuva => s.effects.apply(EffectKind::Slowness, 1, 5.),
    }
}
fn vento(w: &mut World, r: &mut Redstone, v: IVec3, edits: &mut Vec<IVec3>) {
    let b = w.get_block(v);
    if let Some(n) = usar(b, false) {
        w.set_block_quiet(v, n);
        edits.push(v);
    } else if r.toggle_lever(w, v).is_some()
        || r.press_button(w, v)
        || crate::building::toggle_door(w, v).is_some()
        || crate::building::toggle_trapdoor(w, v).is_some()
    {
        edits.push(v)
    }
}
// Uma única arena residente. Uma entidade descarregada volta para a fila;
// somente mortes confirmadas dão crédito. Nunca percorre chunks distantes.
pub fn tick(
    w: &mut World,
    p: &mut Player,
    s: &mut SurvivalState,
    mobs: &mut Vec<Mob>,
    r: &mut Redstone,
    dt: f32,
) -> Vec<IVec3> {
    tick_with_omen(w,p,s,mobs,r,dt,None)
}
/// Isolated shared App Omen branch. `None` is the exact legacy path;
/// Some(_) is a read-only Trial observation and never advances a timer.
pub(crate) fn tick_with_omen(w:&mut World,p:&mut Player,s:&mut SurvivalState,mobs:&mut Vec<Mob>,r:&mut Redstone,dt:f32,shared:Option<bool>)->Vec<IVec3>{
    #[cfg(feature="qa-omen-visual14")]
    {tick_omen_inner(w,p,s,mobs,r,dt,shared,None)}
    #[cfg(not(feature="qa-omen-visual14"))]
    {tick_omen_inner(w,p,s,mobs,r,dt,shared)}
}
#[cfg(feature="qa-omen-visual14")]
struct VisualAdmission<'a>{
    bad_active:bool,trial_active:bool,visible:&'a dyn Fn(&World,&Player)->bool,
    #[cfg(feature="qa-trial-shared-clock")] direct:bool,
}
/// Only the exclusive signed Visual14 room calls this. The ray is lazily
/// evaluated after the existing chamber tick gate, not every render frame.
#[cfg(feature="qa-omen-visual14")]
pub(crate) fn tick_with_visual_omen(w:&mut World,p:&mut Player,s:&mut SurvivalState,mobs:&mut Vec<Mob>,r:&mut Redstone,dt:f32,
    bad_active:bool,trial_active:bool,visible:&dyn Fn(&World,&Player)->bool)->Vec<IVec3>{
    tick_omen_inner(w,p,s,mobs,r,dt,Some(false),Some(VisualAdmission{bad_active,trial_active,visible,#[cfg(feature="qa-trial-shared-clock")] direct:false}))
}
/// Called once for each authoritative completed tick of the signed Omen
/// frame owner. No chamber elapsed accumulator and no fractional debt.
#[cfg(feature="qa-trial-shared-clock")]
pub(crate) fn advance_visual_omen_once(w:&mut World,p:&mut Player,s:&mut SurvivalState,mobs:&mut Vec<Mob>,r:&mut Redstone,
    bad_active:bool,trial_active:bool,visible:&dyn Fn(&World,&Player)->bool)->Vec<IVec3>{
    tick_omen_inner(w,p,s,mobs,r,0.,Some(false),Some(VisualAdmission{bad_active,trial_active,visible,direct:true}))
}
fn tick_omen_inner(w:&mut World,p:&mut Player,s:&mut SurvivalState,mobs:&mut Vec<Mob>,r:&mut Redstone,dt:f32,shared:Option<bool>,
    #[cfg(feature="qa-omen-visual14")] visual:Option<VisualAdmission<'_>>,
)->Vec<IVec3>{
    let mut edits = vec![];
    let estado = &mut w.camaras;
    #[cfg(feature="qa-trial-shared-clock")]
    let direct=visual.as_ref().is_some_and(|v|v.direct);
    #[cfg(not(feature="qa-trial-shared-clock"))]
    let direct=false;
    if !direct {
        estado.arena.tempo += dt.min(0.25);
        if estado.arena.tempo < 0.05 {return edits;}
        estado.arena.tempo -= 0.05;
    }
    estado.tick = estado.tick.saturating_add(1);
    if shared.is_none(){estado.agouro = estado.agouro.saturating_sub(1);}
    let sala = local(w, p.pos);
    let atual = sala.map(|(c, _)| (c.x, c.z));
    if w.camaras.arena.sala != atual {
        let a = &mut w.camaras.arena;
        if let Some(k) = a.sala {
            if let Some(c) = w.camaras.salas.get_mut(&k) {
                c.restantes += c.vivos;
                c.vivos = 0;
            }
            mobs.retain(|m| !a.ids.iter().any(|e| e.0 == m.id));
        }
        a.sala = atual;
        a.ids.clear();
        a.tiros.clear();
    }
    let Some((cp, y)) = sala else { return edits };
    let (x, z) = (cp.x * 16, cp.z * 16);
    let mx = if plano(w.seed, cp.x.div_euclid(16), cp.z.div_euclid(16)).2 {
        7
    } else {
        8
    };
    if w.get_block(IVec3::new(x + mx, y + 1, z + 5)) != MATRIZ {
        return edits;
    }
    #[cfg(feature="qa-omen-visual14")]
    let shared=if let Some(v)=visual{
        let registered=w.camaras.salas.get(&(cp.x,cp.z)).is_some_and(|c|c.participantes.contains(&1));
        let visible=(v.visible)(w,p);
        // Java checks first-player LOS. Do not create empty room state,
        // ordinary waves or a participant while blocked/unknown.
        // Fresh Bad waits for the shared Omen end-of-frame conversion;
        // the next chamber tick can admit it as ominous directly.
        if !registered&&(!visible||v.bad_active){return edits;}
        Some(v.trial_active&&visible)
    }else{shared};
    let e = &mut w.camaras;
    let c = e.salas.entry((cp.x, cp.z)).or_default();
    c.espera = c.recarga_em(e.tick - 1);
    c.ultimo_tick = e.tick;
    let a = &mut e.arena;
    a.relogio = a.relogio.wrapping_add(1);
    if shared.is_none() && c.espera == 0 && e.pressagio {
        e.pressagio = false;
        e.agouro = TRIAL_OMEN_I_TICKS;
    }
    c.entrar(1, shared.unwrap_or(e.agouro > 0));
    if c.onda() {
        let vento = c.restantes % 2 == 1;
        let pos = Vec3::new(
            x as f32 + if vento { 5.5 } else { 10.5 },
            (y + 1) as f32,
            z as f32 + 4.5,
        );
        let mut mob = Mob::new(
            if vento {
                MobKind::Spider
            } else {
                MobKind::Bogged
            },
            pos,
            0x4ca0000000000001 + (a.relogio as u64) * 2,
        );
        if c.sombrio && vento {
            mob.health *= 1.5;
        }
        a.ids.push((
            mob.id,
            if vento {
                ArenaMember::Vento
            } else {
                ArenaMember::Bogged
            },
        ));
        mobs.push(mob);
    }
    if a.relogio % 10 == 0 {
        a.ids.retain(|&(id, tipo)| {
            let Some(m) = mobs.iter_mut().find(|m| m.id == id) else {
                c.vivos -= 1;
                c.restantes += 1;
                return false;
            };
            if a.relogio % 60 == 0 && tipo == ArenaMember::Vento {
                let pos = m.pos + Vec3::new(0., 0.75, 0.);
                let dir = (p.eye() - pos).normalized();
                m.vel = dir * 4.;
                m.vel.y = 7.;
                a.tiros.push(Tiro { pos, passo: dir * 0.55, vida: 35, tipo: Disparo::Vento });
            } // Bogged dispara exclusivamente pela IA nativa de arqueiro.
            true
        });
    }
    if c.sombrio && a.relogio % 100 == 0 {
        a.tiros.push(Tiro {
            pos: p.eye() + Vec3::new(0., 2., 0.),
            passo: Vec3::new(0., -0.3, 0.),
            vida: 15,
            tipo: Disparo::Chuva,
        })
    }
    let mut tiros = std::mem::take(&mut a.tiros);
    tiros.retain_mut(|t| {
        t.pos = t.pos + t.passo;
        t.vida -= 1;
        let v = t.pos.block_pos();
        if w.is_solid(v) || w.get_block(v) != AIR && t.tipo == Disparo::Vento {
            if t.tipo == Disparo::Vento {
                vento(w, r, v, &mut edits)
            }
            return false;
        }
        if (t.pos - (p.pos + Vec3::new(0., 1., 0.))).length() < 0.86 {
            aplicar(t.tipo, p, s, t.passo.normalized());
            return false;
        }
        t.vida != 0
    });
    w.camaras.arena.tiros = tiros;
    if w.camaras.arena.relogio % 1200 == 0 {
        for (dx, dz) in [(3, 3), (3, 7), (12, 3), (12, 7)] {
            let v = IVec3::new(x + dx, y + 1, z + dz);
            let b = w.get_block(v);
            if oxidar(b) != b {
                w.set_block_quiet(v, oxidar(b));
                edits.push(v);
            }
        }
    }
    edits
}

pub fn golpe(
    mob: &mut Mob,
    dir: Vec3,
    stack: ItemStack,
    p: &mut Player,
    pico: &mut f32,
    bonus: f32,
) -> bool {
    use crate::enchant::Enchantment::*;
    let queda = if p.vel.y < 0. && !p.flying && !p.in_water && !p.on_ground {
        *pico - p.pos.y
    } else {
        0.
    };
    let dano = (impacto(queda, stack.enchants.level(Densidade)) + bonus).max(0.);
    let antes = mob.health;
    let armadura = crate::slime::armor(mob.kind, mob.slime.size);
    let efetiva = (armadura / 5.).max(armadura - dano / 2.).min(20.);
    let reducao = efetiva / 25. * (1. - 0.15 * stack.enchants.level(Ruptura) as f32);
    let morreu = mob.hurt(dano * (1. - reducao), dir);
    if queda > 1.5 && mob.health < antes {
        *pico = p.pos.y;
        let vento = stack.enchants.level(Ventania);
        if vento > 0 {
            p.vel.y = 7. + vento as f32 * 2.;
        }
    }
    morreu
}
