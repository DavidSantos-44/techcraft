//! Câmera da náusea: regra de intensidade e transformação de projeção da
//! Java 1.21.1 para a futura ingestão de baiacu. Separada da física (mirar,
//! colisão, movimento e HUD não são alterados). O chamador deve avançar
//! junto aos ticks de efeitos e usar a mesma MVP da cena para visibilidade.

use crate::math::{Mat4,mat_mul};

#[derive(Clone, Copy, Debug, Default)]
pub struct NauseaView {
    previous: f32,
    current: f32,
    // As duas velocidades (7° e 20°/tick) repetem a fase após 360 ticks.
    phase: u16,
}

impl NauseaView {
    /// Recebe a duração observável no tick da câmera, após efeitos
    /// atualizados. Na Java, o trecho final de até 60 ticks já perde
    /// intensidade, embora o efeito ainda conste na lista de status.
    pub fn step(&mut self, remaining_ticks: u32) {
        self.phase = (self.phase + 1) % 360;
        self.previous = self.current;
        let delta = if remaining_ticks > 60 { 1.0/150.0 } else { -0.05 };
        self.current = (self.current + delta).clamp(0.0,1.0);
    }

    pub fn intensity(&self, interpolation: f32) -> f32 {
        let t = interpolation.clamp(0.0,1.0);
        self.previous + (self.current-self.previous)*t
    }

    /// Mesmo espaço de câmera da projeção perspective() do TechCraft.
    /// Escala de acessibilidade 1 = padrão, 0 = sem distorção. A opção
    /// visual não deve afetar duração, fome ou veneno.
    pub fn apply(&self, projection: Mat4, interpolation: f32,
                 nausea_active: bool, screen_effect_scale: f32) -> Mat4 {
        let t=interpolation.clamp(0.0,1.0);
        let scale=screen_effect_scale.clamp(0.0,1.0);
        let intensity=self.intensity(t)*scale*scale;
        if intensity <= 0.0 || !intensity.is_finite() { return projection; }
        let factor=(5.0/(5.0+intensity*intensity)-intensity*0.04).powi(2);
        let speed=if nausea_active {7.0} else {20.0};
        let angle=((f32::from(self.phase)+t)*speed).to_radians();
        // R S R^-1 é uma dilatação de eixo unitário u (primeira coluna
        // da rotação). Em vez de três produtos de matrizes, usa
        // I + (s-1) uu^T. Eixo de rotação (0,1,1)/sqrt(2).
        let (sin,cos)=angle.sin_cos();
        let s=sin*std::f32::consts::FRAC_1_SQRT_2;
        let u=[cos,s,-s];
        let strength=1.0/factor-1.0;
        let mut distort=[[0.;4];4];
        for col in 0..3 {
            for row in 0..3 {
                distort[col][row]=(if col==row {1.0} else {0.0})+strength*u[col]*u[row];
            }
        }
        distort[3][3]=1.0;
        mat_mul(projection,distort)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::perspective;

    fn mul_vec(m:Mat4,v:[f32;4])->[f32;4] {
        std::array::from_fn(|row|(0..4).map(|i|m[i][row]*v[i]).sum())
    }
    fn rotate(v:[f32;4],a:f32)->[f32;4] {
        // Rodrigues independente do caminho reduzido de produção.
        let (s,c)=a.sin_cos();
        let n=std::f32::consts::FRAC_1_SQRT_2;
        let axis=[0.,n,n];
        let dot=n*(v[1]+v[2]);
        let cross=[n*(v[2]-v[1]),n*v[0],-n*v[0]];
        [v[0]*c+cross[0]*s+axis[0]*dot*(1.-c),
         v[1]*c+cross[1]*s+axis[1]*dot*(1.-c),
         v[2]*c+cross[2]*s+axis[2]*dot*(1.-c),v[3]]
    }

    #[test]
    fn nausea_ticks_rampa_e_fim_distintos_da_duracao() {
        let mut n=NauseaView::default();
        let p=perspective(1.2,16./9.,0.1,128.);
        assert_eq!(n.apply(p,0.5,false,1.),p);
        for elapsed in 1..=300 {
            // 300 ticks de status, depois do primeiro decremento.
            n.step(300-elapsed);
            if elapsed==75 { assert!((n.intensity(1.)-0.5).abs()<1e-5); }
            if elapsed==150 { assert!((n.intensity(1.)-1.).abs()<1e-5); }
            if elapsed==240 { assert!((n.intensity(1.)-0.95).abs()<1e-5); }
            if elapsed==259 { assert!(n.intensity(1.)<1e-5); }
        }
        assert_eq!(n.apply(p,1.,false,1.),p);
        n.step(300);
        for _ in 0..149 { n.step(200); }
        for _ in 0..20 { n.step(0); }
        n.step(0);
        assert_eq!(n.apply(p,0.5,false,1.),p);
        println!("NAUSEA_RAMP_OK grow_ticks=150 tail_threshold=60 fade_ticks=20 idle_identity=1");
    }

    #[test]
    fn transformacao_projetiva_equivale_rotacao_escala_rotacao_inversa() {
        let p=perspective(1.2,1.75,0.1,160.);
        let mut n=NauseaView::default();
        let mut checks=0;
        for tick in 0..360 {
            n.step(if tick<240 {300-tick} else {0});
            for t in [0.0,0.25,0.9] {
                for accessibility in [0.,0.5,1.] {
                    for active in [false,true] {
                        let i=n.intensity(t)*accessibility*accessibility;
                        let actual=n.apply(p,t,active,accessibility);
                        if i==0. {
                            assert_eq!(actual,p);
                        } else {
                            let a=((f32::from(n.phase)+t)*if active{7.}else{20.}).to_radians();
                            let factor=(5.0/(5.0+i*i)-i*0.04).powi(2);
                            for v in [[1.,2.,-8.,1.],[-2.,1.5,-2.,1.],[0.,0.,-4.,1.]] {
                                let mut v1=rotate(v,-a);
                                v1[0]/=factor;
                                let expected=mul_vec(p,rotate(v1,a));
                                let got=mul_vec(actual,v);
                                assert!(expected.iter().zip(got).all(|(x,y)|(x-y).abs()<2e-4));
                                checks+=1;
                            }
                        }
                    }
                }
            }
        }
        assert!(checks>4000);
        println!("NAUSEA_MATRIX_OK checks={checks} accessibility_zero=1 phase_wrap=1");
    }
}
