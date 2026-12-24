// Uma lira de pedra ambulante, sem olhos. As três pernas oscilam em
// fases diferentes. As lâminas superiores vibram depois do pulso sônico.
pub fn sentinela(t: f32, espera: u16) -> Vec<MobPart> {
    use crate::cidade_ancestral::tile;
    let pedra = tile(7);
    let bronze = tile(6);
    let mut partes = Vec::with_capacity(16);
    for i in 0..3 {
        let fase = i as f32 * std::f32::consts::TAU / 3.;
        let eixo = Vec3::new(0., 15. * PX, 0.);
        partes.push(MobPart::bx(0., 0., 4., 6., 16., 6., pedra, pedra).rotated(
            eixo,
            (t * 3. + fase).sin() * 0.11,
            fase,
            0.,
        ));
    }
    partes.push(MobPart::bx(0., 13., 0., 15., 7., 14., pedra, bronze));
    partes.push(MobPart::bx(0., 20., 0., 9., 6., 8., bronze, bronze));
    for s in [-1., 1.] {
        let eixo = Vec3::new(s * 6. * PX, 20. * PX, 0.);
        partes.push(
            MobPart::bx(s * 7., 18., 0., 5., 24., 7., pedra, pedra).rotated(
                eixo,
                0.,
                0.,
                s * (0.12 * (t * 2.).sin() - 0.13),
            ),
        );
        partes.push(
            MobPart::bx(s * 10., 37., 0., 4., 8., 4., bronze, bronze).rotated(
                eixo,
                0.,
                0.,
                s * (0.12 * (t * 2.).sin() - 0.13),
            ),
        );
        partes.push(
            MobPart::bx(s * 10., 14., 0., 6., 13., 8., pedra, bronze).rotated(
                eixo,
                -0.3 - (t * 3. + s).sin() * 0.25,
                0.,
                s * 0.22,
            ),
        );
    }
    for i in -2i32..=2 {
        let ond = (t * 20. + i as f32).sin() * if espera > 40 { 1.4 } else { 0.16 };
        partes.push(MobPart::bx(
            i as f32 * 2.,
            26.,
            ond,
            1.,
            12. - i.abs() as f32 * 2.,
            1.,
            bronze,
            tile(1),
        ));
    }
    partes
}
