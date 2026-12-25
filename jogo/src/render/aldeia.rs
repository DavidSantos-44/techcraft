use super::*;
use crate::{
    aldeia_zumbi::*,
    item::*,
    math::Aabb,
    mob_model::{mob_parts, MobModelParams},
};
#[derive(Copy, Clone)]
enum Alvo {
    Visita,
    Lhama(usize),
    Doente(usize),
}
impl App {
    pub(super) fn tick_aldeia(&mut self, dt: f32) {
        if self.world.dimension != Dimension::Overworld {
            return;
        }
        let mut a = std::mem::take(&mut self.world.aldeia);
        let dias = if self.day.paused {
            0.
        } else {
            dt / self.day.day_length_secs.max(1.)
        };
        if let Some(b) = a.ciclo(&self.world, self.player.pos, dias, !self.day.is_day()) {
            let v = a.visita.as_ref().unwrap();
            let tile = if b == Bebida::Leite {
                crate::texture::TILE_WOOL
            } else {
                crate::texture::TILE_WATER_BOTTLE
            };
            self.particles
                .spawn_burst(v.pos + Vec3::new(0., 1.5, 0.), tile, 8, 1., 1., 0.65);
        }
        a.caravana(&self.world, self.player.pos, dt);
        self.world.aldeia = a;
    }
    fn alvo_aldeia(&self, o: Vec3, d: Vec3, interacao: bool) -> Option<Alvo> {
        let a = &self.world.aldeia;
        let mut t = 3.8;
        let mut alvo = None;
        let mut testar = |pos: Vec3, r: f32, x: Alvo| {
            let bb = Aabb {
                min: pos - Vec3::new(r, 0., r),
                max: pos + Vec3::new(r, 1.85, r),
            };
            if let Some(s) = crate::endgame::ray_hit_aabb(bb, o, d, t) {
                t = s;
                alvo = Some(x)
            }
        };
        if let Some(v) = a.visita.as_ref().filter(|v| !v.invisivel) {
            testar(v.pos, 0.35, Alvo::Visita)
        }
        for (i, l) in a.lhamas.iter().enumerate() {
            testar(l.pos, 0.48, Alvo::Lhama(i))
        }
        if !interacao {
            return alvo.filter(|_| raycast(&self.world, o, d, t).is_none());
        }
        if alvo.is_none() && self.held_stack().map(|s| s.item) != Some(ITEM_GOLDEN_APPLE) {
            return None;
        }
        if let Some((i, s)) = nearest_mob_hit(&self.mobs, o, d, t) {
            let m = &self.mobs[i];
            if !infectado(m) {
                return None;
            }
            alvo = Some(Alvo::Doente(i));
            t = s;
        }
        if raycast(&self.world, o, d, t).is_some() {
            None
        } else {
            alvo
        }
    }
    pub(super) fn usar_aldeia(&mut self, o: Vec3, d: Vec3, click: bool) -> bool {
        let Some(alvo) = self.alvo_aldeia(o, d, true) else {
            return false;
        };
        if !click {
            return true;
        }
        let a = &mut self.world.aldeia;
        let i = &mut self.survival.inventory;
        match alvo {
            Alvo::Doente(k) => return curar(&mut self.mobs[k], i),
            Alvo::Visita => {
                a.visita.as_mut().unwrap().usar(i, &self.items);
            }
            Alvo::Lhama(k) => {
                let l = &mut a.lhamas[k];
                if l.domada && i.held().map(|s| s.item) == Some(ITEM_STRING) {
                    a.lider = if a.lider == Some(k) { None } else { Some(k) }
                } else {
                    l.usar(i, &self.items)
                }
            }
        }
        true
    }
    pub(super) fn golpe_aldeia(&mut self, o: Vec3, d: Vec3) -> bool {
        let Some(Alvo::Lhama(k)) = self.alvo_aldeia(o, d, true) else {
            return false;
        };
        if self.attack_cooldown > 0. {
            return true;
        }
        self.attack_cooldown = 0.4;
        let dano =
            attack_damage(self.held_stack(), &self.items) + self.survival.effects.attack_bonus();
        crate::survival::damage_held_on_melee_hit(&mut self.survival, &self.items);
        let a = &mut self.world.aldeia;
        let l = &mut a.lhamas[k];
        l.vida -= dano;
        if l.vida > 0. {
            let boca = l.pos + Vec3::new(0., 1.5, 0.);
            for n in 0..7 {
                self.particles.spawn_burst(
                    boca + (o - boca) * (n as f32 / 7.),
                    crate::texture::TILE_WOOL,
                    1,
                    0.2,
                    1.,
                    0.25,
                );
            }
            if self.survival.mode == GameMode::Survival {
                self.survival.damage_reduced(1., &self.items);
            }
        } else {
            let mut l = a.lhamas.remove(k);
            a.lider = None;
            l.carga.push(ItemStack::new(&self.items, ITEM_LEATHER, 1));
            if l.bau {
                l.carga.push(ItemStack::new(&self.items, ITEM_CHEST, 1))
            }
            if let Some(c) = l.cor {
                l.carga.push(ItemStack::new(&self.items, c.wool(), 1))
            }
            for s in l.carga {
                self.drops
                    .push(DroppedItem::new(s, l.pos, Vec3::new(0., 2., 0.)));
            }
        }
        true
    }
    pub(super) fn desenhar_aldeia(&self, out: &mut Vec<GpuVertex>) {
        let a = &self.world.aldeia;
        let perto =
            |p: Vec3| (p - self.player.pos).length() < 70. && self.world.is_resident(p.block_pos());
        if let Some(v) = a
            .visita
            .as_ref()
            .filter(|v| (!v.invisivel || v.gole > 0.) && perto(v.pos))
        {
            let delta = self.player.pos - v.pos;
            self.boss_vertices(
                out,
                &mob_parts(MobKind::Villager, &MobModelParams::idle()),
                v.pos,
                delta.x.atan2(delta.z),
                [0.55, 0.85, 1.],
                self.light_at(v.pos),
            );
        }
        if let Some(v) = a.visita.as_ref().filter(|v| v.gole > 0. && perto(v.pos)) {
            let t = if v.invisivel {
                crate::texture::TILE_WATER_BOTTLE
            } else {
                crate::texture::TILE_WOOL
            };
            let pos = v.pos
                + (self.player.pos - v.pos).normalized() * 0.38
                + Vec3::new(0., 1.2 + 0.3 * (v.gole * 2.6).sin(), 0.);
            push_box(
                out,
                pos,
                Vec3::new(-0.1, -0.14, -0.1),
                Vec3::new(0.1, 0.14, 0.1),
                0.,
                t,
                t,
                [1.; 3],
                self.light_at(pos),
            );
        }
        if let Some(l) = a
            .lider
            .and_then(|k| a.lhamas.get(k))
            .filter(|l| perto(l.pos))
        {
            let f = self.player.look_dir();
            let r = f.cross(Vec3::new(0., 1., 0.)).normalized();
            push_fishing_line(
                out,
                self.player.eye() + f * 0.6 + r * 0.35 - Vec3::new(0., 0.3, 0.),
                l.pos + Vec3::new(0., 1.25, 0.),
                r,
                self.light_at(l.pos),
            );
        }
        for l in a.lhamas.iter().filter(|l| perto(l.pos)) {
            self.boss_vertices(
                out,
                &crate::mob_model::lhama(l),
                l.pos,
                l.yaw,
                [1., 0.94, 0.85],
                self.light_at(l.pos),
            );
        }
    }
    pub(super) fn dica_aldeia(&self) -> Option<String> {
        let a = &self.world.aldeia;
        if a.visita.is_none() && a.lhamas.is_empty() {
            return None;
        }
        Some(
            match self.alvo_aldeia(self.player.eye(), self.player.look_dir(), false)? {
                Alvo::Doente(_) => "Use fraqueza e maca dourada".into(),
                Alvo::Visita => {
                    let v = a.visita.as_ref()?;
                    let k = v.indice as usize;
                    let o = v.ofertas()[k];
                    format!("Ambulante  {}x {} por {} esmeraldas  |  Restam {}  |  Mao vazia troca oferta",o.result_count,self.items.get(o.result_item)?.name,o.cost_count,o.max_uses-v.usos[k])
                }
                Alvo::Lhama(k) => {
                    let l = &a.lhamas[k];
                    if !l.domada {
                        "Lhama  |  Ofereca trigo".into()
                    } else {
                        format!("Lhama  |  Forca {}  |  Bau {}/{}  |  Linha para guiar  |  La para decorar",l.forca,l.carga.len(),l.capacidade())
                    }
                }
            },
        )
    }
}
#[test]
fn aldeia_app() {
    use crate::alchemy::{all_potions, EffectKind, PotionKind};
    let mut a = App::build(AudioEngine::silent_for_test);
    a.world = World::new(993);
    a.base_seed = 993;
    a.screen = ShellScreen::Playing;
    a.eco = None;
    a.world
        .insert_chunk(crate::chunk::Chunk::new(ChunkPos::new(0, 0)));
    let base = Vec3::new(8.5, 150., 8.5);
    a.player = Player::new(base + Vec3::new(0., 0., 2.5));
    a.survival = SurvivalState::new();
    a.survival.mode = GameMode::Survival;
    a.world.aldeia.chegar(base, 993);
    a.survival.inventory.slots[0] = Some(ItemStack::new(&a.items, ITEM_EMERALD, 6));
    a.use_right(true);
    assert_eq!(a.world.aldeia.visita.as_ref().unwrap().usos[0], 1);
    let mut out = vec![];
    a.desenhar_aldeia(&mut out);
    assert!(!out.is_empty());
    a.player.pos.x += 2.;
    a.survival.inventory.slots[0] = Some(ItemStack::new(&a.items, ITEM_WHEAT, 1));
    a.use_right(true);
    assert!(a.world.aldeia.lhamas[1].domada);
    let before = a.survival.health;
    assert!(a.golpe_aldeia(a.player.eye(), a.player.look_dir()));
    assert!(a.survival.health < before);
    a.player.pos.x += 3.;
    let mut m = Mob::new(MobKind::Villager, base + Vec3::new(5., 0., 0.), 987);
    let h = m.pos.block_pos();
    m.villager = Some(crate::village::VillagerData::new(
        Some(crate::village::Profession::Farmer),
        h,
        h,
        h,
        h,
    ));
    infectar(&mut m);
    let alvo = m.pos;
    a.mobs.push(m);
    let pocao = all_potions()
        .into_iter()
        .find(|s| s.splash && s.kind == PotionKind::Effect(EffectKind::Weakness))
        .unwrap()
        .item_id();
    a.splash_impact(alvo, pocao);
    a.survival.inventory.slots[0] = Some(ItemStack::new(&a.items, ITEM_GOLDEN_APPLE, 1));
    a.use_right(true);
    assert_eq!(a.mobs.last().unwrap().kind, MobKind::Villager);
    let pasta = std::env::temp_dir().join(format!(
        "aldeia-app-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let entrada =
        crate::shell::create_world_entry(&pasta, "Teste", 993, GameMode::Survival.name()).unwrap();
    let path = entrada.save_path.clone();
    a.current_world = Some(entrada);
    assert!(a.save_game(), "{}", a.error_message);
    let mut b = App::build(AudioEngine::silent_for_test);
    b.load_save_in_preview_scope(&path, None).unwrap();
    assert_eq!(b.world.aldeia, a.world.aldeia);
    std::fs::remove_dir_all(pasta).unwrap();
}

#[test]
fn g39_infected_native_resident_app_reopens(){
    use crate::alchemy::EffectKind;
    struct Temp(std::path::PathBuf);
    impl Drop for Temp{fn drop(&mut self){let _=std::fs::remove_dir_all(&self.0);}}
    let mut a=App::build(AudioEngine::silent_for_test);
    a.world=World::new(993);a.base_seed=993;a.inactive.clear();
    a.world.insert_chunk(crate::chunk::Chunk::new(ChunkPos::new(0,0)));
    a.screen=ShellScreen::Playing;a.eco=None;a.grabbed=true;a.ui_open=false;
    let pos=Vec3::new(8.5,150.,8.5);let home=pos.block_pos();
    a.spawn=pos+Vec3::new(0.,0.,2.5);a.world_spawn=a.spawn;a.player=Player::new(a.spawn);
    a.survival=SurvivalState::new();a.survival.mode=GameMode::Survival;
    let mut m=Mob::new(MobKind::Villager,pos,987);
    let id=m.id;
    let data=crate::village::VillagerData::new(Some(crate::village::Profession::Farmer),home,home,home,home);
    m.villager=Some(data);m.home_center=Some(home);infectar(&mut m);
    assert_eq!(m.kind,MobKind::ZombieVillager);
    assert_eq!(crate::vanilla_loot::mob_vanilla_id(m.kind),"zombie_villager");
    assert_eq!(crate::advancement::mob_entity_key(m.kind),"minecraft:zombie_villager");
    let mut out=vec![];a.mob_vertices(&mut out,&m);
    assert!(out.iter().any(|v|v.tile==crate::texture::TILE_ZOMBIE_VILLAGER_BODY as u32));
    assert!(out.iter().any(|v|v.tile==crate::texture::TILE_ZOMBIE_VILLAGER_FACE as u32));
    a.mobs.push(m);
    a.survival.inventory.slots[0]=Some(ItemStack::new(&a.items,ITEM_GOLDEN_APPLE,1));
    let temp=Temp(std::env::temp_dir().join(format!("tc-g39-infected-{}",std::process::id())));
    let entry=crate::shell::create_world_entry(&temp.0,"Residente QA",993,GameMode::Survival.name()).unwrap();
    a.current_world=Some(entry.clone());assert!(a.save_game(),"{}",a.error_message);
    let bytes=std::fs::read(&entry.save_path).unwrap();
    assert_eq!(crate::save::save_version_of(&bytes),Some(u32::from_le_bytes(*b"ALZ1")));
    let mut b=App::build(AudioEngine::silent_for_test);b.current_world=Some(entry.clone());
    b.load_save_in_preview_scope(&entry.save_path,None).unwrap();
    let idx=b.mobs.iter().position(|mob|mob.id==id).unwrap();
    assert_eq!(b.mobs[idx].kind,MobKind::ZombieVillager);
    assert_eq!(b.mobs[idx].villager.unwrap().profession,data.profession);
    assert_eq!(b.mobs[idx].home_center,Some(home));
    assert_eq!(b.mobs[idx].cure_timer,0.);
    assert_eq!(b.survival.inventory.count_item(ITEM_GOLDEN_APPLE),1);
    out.clear();b.mob_vertices(&mut out,&b.mobs[idx]);
    assert!(out.iter().any(|v|v.tile==crate::texture::TILE_ZOMBIE_VILLAGER_FACE as u32));
    b.world.insert_chunk(crate::chunk::Chunk::new(ChunkPos::new(0,0)));
    b.screen=ShellScreen::Playing;b.grabbed=true;b.ui_open=false;
    b.player=Player::new(a.spawn);
    b.use_right(true);assert_eq!(b.mobs[idx].kind,MobKind::ZombieVillager);
    assert_eq!(b.survival.inventory.count_item(ITEM_GOLDEN_APPLE),1);
    b.mobs[idx].effects.apply(EffectKind::Weakness,0,30.);
    assert!(!b.mobs[idx].try_start_cure(ITEM_GOLDEN_APPLE)); // do not cross into native timer
    b.use_right(true);assert_eq!(b.mobs[idx].kind,MobKind::Villager);
    assert_eq!(b.mobs[idx].id,id);
    assert_eq!(b.mobs[idx].villager.unwrap().profession,data.profession);
    assert_eq!(b.survival.inventory.count_item(ITEM_GOLDEN_APPLE),0);
    assert!(b.save_game(),"{}",b.error_message);
    b.load_save_in_preview_scope(&entry.save_path,None).unwrap();
    let resumed=b.mobs.iter().find(|mob|mob.id==id).unwrap();
    assert_eq!(resumed.kind,MobKind::Villager);
    assert_eq!(resumed.villager.unwrap().profession,data.profession);
    assert_eq!(b.survival.inventory.count_item(ITEM_GOLDEN_APPLE),0);
    println!("G39_NATIVE_INFECTED_APP_OK id_preserved=1 native_face_body=1 loot_key=1 advancement_key=1 native_reopens=2 weakness_refused=1 legacy_cure_retained=1 no_native_timer=1");
}
