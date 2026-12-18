//! Base isolada de queda lenta. A Mojang confirma a receita de poção
//! estranha + membrana e a proteção contra dano de queda.
//! Não expõe itens via registro nem modifica física/saves normais até
//! que duração, descida e todos os portadores persistidos sejam verificados.
use crate::{
    alchemy::{potion_spec, PotionKind, PotionVariant},
    item::{ItemId, ITEM_PHANTOM_MEMBRANE},
};

/// Fora da faixa 500–583, que termina antes dos minérios. Reservado,
/// mas só deve entrar no ItemRegistry junto com física e guarda de save.
pub const BASE_DRINK_ID: ItemId = ItemId(666);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BrewPlan {
    pub output: ItemId,
    pub membranes: u8,
}

/// Rota base confirmada. Forma arremessável, redstone e tempos não são
/// ativados por este módulo.
pub fn plan_base_brew(bottle: ItemId, reagent: ItemId) -> Option<BrewPlan> {
    if reagent != ITEM_PHANTOM_MEMBRANE {
        return None;
    }
    let input = potion_spec(bottle)?;
    if input.kind != PotionKind::Awkward || input.variant != PotionVariant::Base || input.splash {
        return None;
    }
    Some(BrewPlan { output: BASE_DRINK_ID, membranes: 1 })
}

/// Atualiza a referência para dano de queda e descarta apenas o trecho
/// protegido. A altura anterior ao movimento contempla também o tick
/// em que se toca o chão. O chamador escolhe se havia efeito naquele
/// tick; o relógio não entra neste cálculo.
pub fn reset_protected_fall(fall_peak_y: &mut f32, landed_or_current_y: f32, protected_step: bool) {
    if protected_step && landed_or_current_y.is_finite() {
        *fall_peak_y = landed_or_current_y;
    }
}

/// Perfil de medição, sem constantes presumidas do Java. Só o QA
/// fornece valores. Desde que não haja perfil, o jogo mantém o update
/// e os números anteriores.
#[derive(Clone, Copy, Debug)]
pub struct DescentProfile {
    acceleration: f32,
    terminal: f32,
}

impl DescentProfile {
    pub fn new(acceleration: f32, terminal: f32) -> Option<Self> {
        (acceleration.is_finite() && terminal.is_finite()
            && acceleration > 0. && acceleration < -crate::physics::GRAVITY
            && terminal > 0. && terminal < 55.)
            .then_some(Self { acceleration, terminal })
    }

    pub(crate) fn step(self, vy: f32, dt: f32) -> f32 {
        (vy - self.acceleration * dt).max(-self.terminal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        alchemy::{all_potions, brew_step, potion_item, PotionSpec},
        item::{ItemRegistry, ITEM_EMERALD_ORE, ITEM_NETHER_WART, ITEM_WATER_BOTTLE},
    };

    #[test]
    fn reserva_fora_dos_ids_legados_e_nao_ativa_pocao_no_jogo_base() {
        let items = ItemRegistry::new();
        assert_eq!(potion_spec(ITEM_EMERALD_ORE), None);
        assert_eq!(potion_spec(BASE_DRINK_ID), None);
        assert!(items.get(BASE_DRINK_ID).is_none());
        for spec in all_potions() {
            let id = potion_item(spec);
            assert_ne!(id, BASE_DRINK_ID);
            assert_eq!(potion_spec(id), Some(spec));
            assert!(items.get(id).is_some(), "{spec:?}");
        }
    }

    #[test]
    fn rota_base_pede_garrafa_estranha_e_exatamente_uma_membrana() {
        let awkward = brew_step(ITEM_WATER_BOTTLE, ITEM_NETHER_WART).unwrap();
        assert_eq!(awkward, ItemId(506));
        let expected = Some(BrewPlan { output: BASE_DRINK_ID, membranes: 1 });
        assert_eq!(plan_base_brew(awkward, ITEM_PHANTOM_MEMBRANE), expected);
        assert_eq!(plan_base_brew(ITEM_WATER_BOTTLE, ITEM_PHANTOM_MEMBRANE), None);
        assert_eq!(plan_base_brew(awkward, ITEM_NETHER_WART), None);
        let splash = potion_item(PotionSpec {
            kind: PotionKind::Awkward, variant: PotionVariant::Base, splash: true,
        });
        assert_eq!(plan_base_brew(splash, ITEM_PHANTOM_MEMBRANE), None);
        assert_eq!(brew_step(awkward, ITEM_PHANTOM_MEMBRANE), None); // isolado até integração
    }

    #[test]
    fn protege_o_pouso_sem_apagar_queda_depois_que_o_efeito_cessa() {
        let mut peak = 81.;
        reset_protected_fall(&mut peak, 60., true);
        reset_protected_fall(&mut peak, 42., true);
        assert_eq!(crate::survival::fall_damage(peak - 42.), 0.);
        reset_protected_fall(&mut peak, 30., false);
        assert_eq!(peak, 42.);
        assert!(crate::survival::fall_damage(peak - 30.) > 0.);
        reset_protected_fall(&mut peak, f32::NAN, true);
        assert_eq!(peak, 42.);
    }
    #[test]
    fn fisica_headless_com_perfil_injetado_nao_inverte_subida_ou_voo() {
        use crate::{block::STONE, math::{IVec3, Vec3}, physics::Player, world::World};

        assert!(DescentProfile::new(f32::NAN, 2.).is_none());
        assert!(DescentProfile::new(1., 0.).is_none());
        assert!(DescentProfile::new(-crate::physics::GRAVITY, 4.).is_none());
        // Valores de teste, não calibração do Minecraft.
        let profile = DescentProfile::new(1.9, 4.).unwrap();
        let mut world = World::new(18);
        let floor = 215;
        for x in -2..=2 {
            for z in -2..=2 {
                world.set_block_quiet(IVec3::new(x, floor, z), STONE);
            }
        }
        let spawn = Vec3::new(0.5, floor as f32 + 15., 0.5);
        let mut original = Player::new(spawn);
        let mut slowed = Player::new(spawn);
        let mut seen_original_landing = false;
        let mut peak = spawn.y;
        for _ in 0..40 {
            original.update(&world, Vec3::ZERO, false, false, 0.05);
            slowed.update_with_fall_profile(&world, Vec3::ZERO, false, false, 0.05, Some(profile));
            reset_protected_fall(&mut peak, slowed.pos.y, true);
            seen_original_landing |= original.on_ground;
        }
        assert!(seen_original_landing);
        assert!(slowed.pos.y > original.pos.y + 2.);
        for _ in 0..200 {
            if slowed.on_ground { break; }
            slowed.update_with_fall_profile(&world, Vec3::ZERO, false, false, 0.05, Some(profile));
            reset_protected_fall(&mut peak, slowed.pos.y, true);
        }
        assert!(slowed.on_ground);
        assert_eq!(crate::survival::fall_damage(peak - slowed.pos.y), 0.);

        for (flying, vy) in [(true,-5.), (false,6.)] {
            let mut a = Player::new(spawn);
            a.flying = flying;
            a.vel.y = vy;
            let mut b = Player::new(spawn);
            b.flying = flying;
            b.vel.y = vy;
            a.update(&world, Vec3::ZERO, false, false, 0.05);
            b.update_with_fall_profile(&world, Vec3::ZERO, false, false, 0.05, Some(profile));
            assert_eq!(a.pos, b.pos);
            assert_eq!(a.vel, b.vel);
        }
    }

}
