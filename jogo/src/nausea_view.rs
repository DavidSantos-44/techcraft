//! Câmera da náusea: regra de intensidade e transformação de projeção da
//! Java 1.21.1 para a futura ingestão de baiacu. Separada da física (mirar,
//! colisão, movimento e HUD não são alterados). O chamador deve avançar
//! junto aos ticks de efeitos e usar a mesma MVP da cena para visibilidade.

use crate::math::{Mat4,Vec3,mat_mul};

#[derive(Clone, Copy, Debug, Default)]
pub struct NauseaView {
    previous: f32,
    current: f32,
    // As duas velocidades (7° e 20°/tick) repetem a fase após 360 ticks.
    phase: u16,
    subtick: f64,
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

    /// Avança o relógio visual de 20 Hz sem tocar física/efeitos.
    /// As durações antes/depois vêm do mesmo tick de SurvivalState.
    pub fn advance_frame(&mut self, dt:f32, before:u32, after:u32) {
        if !dt.is_finite() || dt <= 0.0 {return;}
        let total=self.subtick+f64::from(dt);
        let ticks=((total*20.0+1e-7).floor() as u64).min(u32::MAX as u64) as u32;
        self.subtick=(total-f64::from(ticks)*0.05).clamp(0.0,0.05);
        if ticks==0 {return;}
        // Sem náusea nem efeito residual somente o relógio muda.
        if before==0 && after==0 && self.previous==0. && self.current==0. {
            self.phase=((u32::from(self.phase)+ticks%360)%360) as u16;
            return;
        }
        let active_steps=ticks.min(1200);
        for i in 1..=active_steps {
            let remaining = if i==ticks {after} else {before.saturating_sub(i).max(after)};
            self.step(remaining);
        }
        if ticks>active_steps {self.phase=((u32::from(self.phase)+(ticks-active_steps)%360)%360) as u16;}
    }
    pub fn interpolation(&self)->f32 { (self.subtick*20.0).clamp(0.0,1.0) as f32 }

    pub fn intensity(&self, interpolation: f32) -> f32 {
        let t = interpolation.clamp(0.0,1.0);
        self.previous + (self.current-self.previous)*t
    }

    /// Mesmo espaço de câmera da projeção perspective() do TechCraft.
    /// Escala de acessibilidade 1 = padrão, 0 = sem distorção. A opção
    /// visual não deve afetar duração, fome ou veneno.
    pub fn apply(&self, projection: Mat4, interpolation: f32,
                 nausea_active: bool, screen_effect_scale: f32) -> Mat4 {
        let Some((u,factor))=self.axis_and_factor(interpolation,nausea_active,screen_effect_scale) else {return projection;};
        // R S R^-1 é uma dilatação de eixo unitário u (primeira coluna
        // da rotação). Em vez de três produtos de matrizes, usa
        // I + (s-1) uu^T. Eixo de rotação (0,1,1)/sqrt(2).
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

    fn axis_and_factor(&self, interpolation:f32, nausea_active:bool, screen_effect_scale:f32) -> Option<([f32;3],f32)> {
        let t=interpolation.clamp(0.0,1.0);
        let scale=screen_effect_scale.clamp(0.0,1.0);
        let intensity=self.intensity(t)*scale*scale;
        if intensity <= 0.0 || !intensity.is_finite() {return None;}
        let factor=(5.0/(5.0+intensity*intensity)-intensity*0.04).powi(2);
        let speed=if nausea_active {7.0} else {20.0};
        let angle=((f32::from(self.phase)+t)*speed).to_radians();
        let (sin,cos)=angle.sin_cos();
        let s=sin*std::f32::consts::FRAC_1_SQRT_2;
        Some(([cos,s,-s],factor))
    }

    /// Raios do céu precisam da transformação inversa da projeção,
    /// senão nuvens/sol não acompanham a geometria do terreno.
    pub fn sky_basis(&self,right:Vec3,up:Vec3,forward:Vec3,t:f32,active:bool,scale:f32)->(Vec3,Vec3,Vec3) {
        let Some((u,factor))=self.axis_and_factor(t,active,scale) else {return (right,up,forward);};
        let axis=right*u[0]+up*u[1]-forward*u[2];
        let strength=factor-1.0;
        (right+axis*(strength*u[0]),up+axis*(strength*u[1]),forward-axis*(strength*u[2]))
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

#[cfg(test)]
#[test]
fn nausea_ceu_inverte_exatamente_a_projecao_do_terreno() {
    use crate::math::perspective;
    let mut n=NauseaView::default();
    for _ in 0..160 {n.step(200);}
    let r=Vec3::new(1.,0.,0.);let u=Vec3::new(0.,1.,0.);let f=Vec3::new(0.,0.,-1.);
    let base=perspective(1.2,16./9.,0.1,160.);
    let mut cases=0;
    for t in [0.,0.25,0.75] {
        let (right,up,forward)=n.sky_basis(r,u,f,t,true,1.);
        let p=n.apply(base,t,true,1.);
        for x in [-0.9,0.,0.9] { for y in [-0.8,0.,0.8] {
            let tan=(1.2f32/2.).tan();
            let v=forward+right*(x*(16./9.)*tan)+up*(y*tan);
            let v=[v.x,v.y,v.z,1.];
            let clip:[f32;4]=std::array::from_fn(|j|(0..4).map(|k|p[k][j]*v[k]).sum());
            assert!((clip[0]/clip[3]-x).abs()<1e-5);
            assert!((clip[1]/clip[3]-y).abs()<1e-5);
            cases+=1;
        }}
    }
    assert_eq!(n.sky_basis(r,u,f,0.5,true,0.),(r,u,f));
    println!("NAUSEA_SKY_OK rays={cases} no_effect_identity=1");
}
