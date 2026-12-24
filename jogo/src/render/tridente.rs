//! Casca do tridente (porte PR #158): arremesso do jogador,
//! volta da Lealdade, impulso da Correnteza, raio da Canalização
//! e desenho do lançamento/afogado equipado. A física e os
//! números moram em `crate::tridente`.

use super::*;
use crate::{enchant::Enchantment as Enc, tridente as tri};

impl App {
    pub(super) fn lancar_tridente(&mut self, olho: Vec3, dir: Vec3) {
        if self.world.tridente.lancado.is_some() || self.attack_cooldown > 0.0 {
            return;
        }
        let Some(stack) = self.held_stack().filter(|s| s.item == tri::ITEM_TRIDENTE) else {
            return;
        };
        let correnteza = stack.enchants.level(Enc::Correnteza);
        if correnteza > 0 {
            // Correnteza: só molhado (água ou chuva sob céu aberto)
            // e fora de montaria; impulsiona em vez de arremessar.
            let molhado = crate::fluid::water_contains_point(&self.world, self.player.pos)
                || (self.weather.kind.is_precipitating()
                    && crate::weather::exposed_to_sky(&self.world, olho.block_pos())
                    && self.weather.raining_at(crate::biome::biome_at(
                        self.world.seed,
                        olho.block_pos().x,
                        olho.block_pos().z,
                    )));
            if !molhado || self.player.seated {
                return;
            }
            let impulso = dir * (10.0 + correnteza as f32 * 5.0);
            self.player.knockback = Vec3::new(impulso.x, 0.0, impulso.z);
            self.player.vel.y = impulso.y;
            self.attack_cooldown = 0.75;
            if !self.survival.mode.is_creative() {
                crate::survival::damage_held_tool(&mut self.survival, &self.items);
            }
            self.play_at_block(Sound::WaterSplash, olho.block_pos());
            return;
        }
        self.attack_cooldown = 0.5;
        if !self.survival.mode.is_creative() {
            crate::survival::damage_held_tool(&mut self.survival, &self.items);
        }
        // Relê a pilha depois do desgaste: é ela que voa e volta.
        let inv = &mut self.survival.inventory;
        let Some(stack) = inv.slots[inv.selected].take() else {
            return;
        };
        self.world.tridente.lancado = Some((
            stack,
            tri::Tiro {
                pos: olho,
                vel: dir * tri::VELOCIDADE_JOGADOR,
                voltando: false,
                idade: 0.0,
                criativo: self.survival.mode.is_creative(),
            },
        ));
        self.play_at_block(Sound::WaterSplash, olho.block_pos());
    }

    pub(super) fn tick_tridente(&mut self, dt: f32) {
        let Some((stack, mut tiro)) = self.world.tridente.lancado.take() else {
            return;
        };
        let olho = self.player.eye();
        // Subpassos p/ o tridente rápido não atravessar mob fino.
        let passos = 4;
        for _ in 0..passos {
            match tri::passo(&mut tiro, stack, &self.world, &self.mobs, olho, dt / passos as f32) {
                tri::Evento::Voando => {}
                tri::Evento::Recuperar => {
                    if let Some(resto) = self.survival.inventory.add(stack, &self.items) {
                        self.drops.push(DroppedItem::new(resto, olho, Vec3::ZERO));
                    }
                    return;
                }
                tri::Evento::Cair => {
                    self.drops.push(DroppedItem::new(stack, tiro.pos, Vec3::ZERO));
                    return;
                }
                tri::Evento::AcertouMob { indice, cai } => {
                    let kind = self.mobs[indice].kind;
                    let pos = self.mobs[indice].pos;
                    let mut dano = tri::DANO_ARREMESSO + tri::bonus_empalacao(Some(stack), kind);
                    // Canalização: raio em tempestade sob céu aberto.
                    if stack.enchants.level(Enc::Canalizacao) > 0
                        && self.weather.kind == WeatherKind::Thunder
                        && crate::weather::exposed_to_sky(&self.world, pos.block_pos())
                    {
                        self.weather.flash = 1.0;
                        self.lightning_pos = Some(pos + Vec3::new(0.0, 1.0, 0.0));
                        self.play_at_block(Sound::Thunder, pos.block_pos());
                        dano += 5.0;
                    }
                    let dir = tiro.vel.normalized();
                    if self.mobs[indice].hurt_physical(dano, dir) {
                        let mob = self.mobs.remove(indice);
                        let (kind, pos) = (mob.kind, mob.pos);
                        self.mob_loot(kind, pos, Some(mob), true);
                    }
                    if cai {
                        self.drops.push(DroppedItem::new(stack, tiro.pos, Vec3::ZERO));
                        return;
                    }
                    break;
                }
            }
        }
        self.world.tridente.lancado = Some((stack, tiro));
    }

    pub(super) fn modelo_tridente(&self, out: &mut Vec<GpuVertex>, time: f32) {
        if let Some((_, tiro)) = &self.world.tridente.lancado {
            push_flat_drop(out, tiro.pos, time * 6.0, tri::tile(), self.light_at(tiro.pos));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app_com_tridente(encantos: &[(Enc, u8)]) -> App {
        let mut a = App::build(AudioEngine::silent_for_test);
        a.world = World::new(7);
        a.world.insert_chunk(crate::chunk::Chunk::new(ChunkPos::new(0, 0)));
        for x in 0..16 {
            for z in 0..16 {
                a.world.set_block_quiet(IVec3::new(x, 99, z), crate::block::STONE);
            }
        }
        a.player = Player::new(Vec3::new(8.5, 100.0, 8.5));
        a.survival = SurvivalState::new();
        a.survival.mode = GameMode::Survival;
        let mut stack = ItemStack::new(&a.items, tri::ITEM_TRIDENTE, 1);
        for &(e, n) in encantos {
            stack.enchants.set(e, n);
        }
        a.survival.inventory.slots[0] = Some(stack);
        a.survival.inventory.selected = 0;
        a
    }

    #[test]
    fn tridente_app_lealdade_acerta_afogado_e_volta() {
        let mut a = app_com_tridente(&[(Enc::Lealdade, 3), (Enc::Empalacao, 5)]);
        // Afogado equipado (seed 25) na mira, a 6 blocos.
        let mob = Mob::new(MobKind::Drowned, Vec3::new(8.5, 100.0, 14.5), 25);
        assert!(mob.has_trident());
        let vida = mob.health;
        a.mobs = vec![mob];
        let olho = a.player.eye();
        a.lancar_tridente(olho, Vec3::new(0.0, 0.02, 1.0).normalized());
        assert!(a.survival.inventory.slots[0].is_none(), "saiu da mão");
        for _ in 0..200 {
            a.tick_tridente(0.05);
            if a.world.tridente.lancado.is_none() {
                break;
            }
        }
        assert!(a.world.tridente.lancado.is_none(), "não voltou");
        assert_eq!(
            a.survival.inventory.slots[0].map(|s| s.item),
            Some(tri::ITEM_TRIDENTE),
            "lealdade devolveu à mão"
        );
        // 8 do arremesso + 12,5 de empalação = morte do afogado.
        assert!(a.mobs.is_empty() || a.mobs[0].health < vida - 20.0);
    }

    #[test]
    fn tridente_app_sem_lealdade_vira_drop() {
        let mut a = app_com_tridente(&[]);
        let olho = a.player.eye();
        a.lancar_tridente(olho, Vec3::new(0.0, 0.3, 1.0).normalized());
        for _ in 0..200 {
            a.tick_tridente(0.05);
            if a.world.tridente.lancado.is_none() {
                break;
            }
        }
        assert!(a.world.tridente.lancado.is_none());
        assert!(
            a.drops.iter().any(|d| d.stack.item == tri::ITEM_TRIDENTE),
            "sem lealdade cai como drop"
        );
    }

    #[test]
    fn tridente_app_correnteza_so_molhado() {
        let mut a = app_com_tridente(&[(Enc::Correnteza, 3)]);
        let olho = a.player.eye();
        // Seco: não impulsiona nem consome.
        a.lancar_tridente(olho, Vec3::new(0.0, 0.0, 1.0));
        assert_eq!(a.player.knockback, Vec3::ZERO);
        assert!(a.survival.inventory.slots[0].is_some());
        // Na água: impulsiona e o tridente fica na mão.
        for y in 100..103 {
            a.world.set_block_quiet(IVec3::new(8, y, 8), crate::block::WATER);
        }
        a.attack_cooldown = 0.0;
        a.lancar_tridente(olho, Vec3::new(0.0, 0.0, 1.0));
        assert!(a.player.knockback.z > 10.0, "impulso {:?}", a.player.knockback);
        assert!(a.survival.inventory.slots[0].is_some());
        assert!(a.world.tridente.lancado.is_none());
    }

    #[test]
    fn tridente_app_canalizacao_na_tempestade() {
        let mut a = app_com_tridente(&[(Enc::Canalizacao, 1)]);
        a.weather.kind = WeatherKind::Thunder;
        let mob = Mob::new(MobKind::Zombie, Vec3::new(8.5, 100.0, 13.5), 11);
        a.mobs = vec![mob];
        let olho = a.player.eye();
        a.lancar_tridente(olho, Vec3::new(0.0, 0.02, 1.0).normalized());
        for _ in 0..100 {
            a.tick_tridente(0.05);
            if a.lightning_pos.is_some() {
                break;
            }
        }
        assert!(a.lightning_pos.is_some(), "canalização chamou o raio");
    }
}
