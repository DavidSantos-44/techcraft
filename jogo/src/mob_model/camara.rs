//! Silhuetas do disco saltador e do arqueiro de junco. Dimensões em px.
use super::*;
use crate::camara_desafio::{combate::Disparo, tile};
pub fn partes(tipo: Disparo, p: &MobModelParams, tempo: f32, sombrio: bool) -> Vec<MobPart> {
    let metal = tile(if sombrio { 83 } else { 2 });
    let luz = tile(if sombrio { 85 } else { 48 });
    let mut v = Vec::with_capacity(12);
    if tipo == Disparo::Vento {
        let h = 6. + (tempo * 4.).sin();
        v.push(MobPart::bx(0., h - 3., 0., 7., 7., 7., metal, luz));
        let eixo = Vec3::new(0., h * PX, 0.);
        // Três pás assimétricas ao redor do cubo flutuante.
        for i in 0..3 {
            let giro = tempo * 3. + i as f32 * std::f32::consts::TAU / 3.;
            v.push(
                MobPart::bx(7., h - 1., 0., 6., 2., 4., metal, metal).rotated(eixo, 0., giro, 0.18),
            );
            v.push(MobPart::bx(9., h, -1., 2., 4., 2., luz, luz).rotated(eixo, 0., giro, 0.18));
        }
    } else {
        v.push(MobPart::bx(0., 10., 0., 8., 11., 5., tile(3), metal));
        v.push(MobPart::bx(0., 21., 0., 7., 6., 6., metal, luz));
        v.push(MobPart::bx(0., 27., 0., 12., 2., 9., tile(1), tile(1)));
        for s in [-1., 1.] {
            let perna = if s < 0. { p.pose.leg_l } else { p.pose.leg_r };
            v.push(
                MobPart::bx(s * 2.5, 0., 0., 3., 11., 3., metal, metal).rotated(
                    Vec3::new(s * 2.5 * PX, 11. * PX, 0.),
                    perna,
                    0.,
                    0.,
                ),
            );
            v.push(MobPart::bx(s * 5., 17., -4., 2., 3., 10., metal, metal));
            v.push(
                MobPart::bx(-5., 16. + s * 5., -10., 1., 5., 2., tile(0), metal).rotated(
                    Vec3::new(-5. * PX, 18. * PX, -10. * PX),
                    s * 0.4,
                    0.,
                    0.,
                ),
            );
        }
        v.push(MobPart::bx(-5., 15., -11., 2., 6., 2., luz, luz));
        v.push(MobPart::bx(
            -5.,
            10.,
            -8.,
            0.5,
            16.,
            0.5,
            tile(88),
            tile(88),
        ));
    }
    if sombrio {
        for s in [-1., 1.] {
            v.push(MobPart::bx(
                s * 5.,
                if tipo == Disparo::Vento { 9. } else { 20. },
                0.,
                5.,
                3.,
                6.,
                tile(83),
                tile(83),
            ));
        }
    }
    v
}
