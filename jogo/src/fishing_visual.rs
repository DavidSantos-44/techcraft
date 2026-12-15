//! Apresentação da pesca: não escreve posição, relógio ou colisão da simulação.
use crate::math::Vec3;
pub const CAST_TIME: f32 = 0.24;
pub const LINE_SEGMENTS: usize = 4;

pub fn cast_pose(mut offset: [f32; 3], mut rotation: [f32; 3], left: f32) -> ([f32; 3], [f32; 3]) {
    if left > 0.0 && left < CAST_TIME {
        let lift = (std::f32::consts::PI * (1.0-left/CAST_TIME)).sin();
        offset[0] -= 0.04 * lift;
        offset[1] += 0.07 * lift;
        offset[2] -= 0.09 * lift;
        rotation[0] -= 0.32 * lift;
        rotation[2] += 0.22 * lift;
    }
    (offset,rotation)
}

pub fn display_position(previous: Option<Vec3>, current: Vec3, fraction: f32) -> Vec3 {
    previous.map_or(current, |p| p + (current-p)*fraction.clamp(0.0,1.0))
}

pub fn line_points(start:Vec3,end:Vec3) -> [Vec3;LINE_SEGMENTS+1] {
    let delta=end-start;
    let sag=(delta.length()*0.045).min(0.60);
    std::array::from_fn(|i| {
        if i==LINE_SEGMENTS {return end}
        let t=i as f32/LINE_SEGMENTS as f32;
        start+delta*t-Vec3::new(0.,4.*sag*t*(1.-t),0.)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn linha_e_gesto_sem_saltos_nos_extremos() {
        let a=Vec3::new(3.,7.,2.);
        let b=Vec3::new(10.,4.,30.);
        let line=line_points(a,b);
        assert_eq!(line[0],a);
        assert_eq!(line[LINE_SEGMENTS],b);
        assert!(line[2].y < 5.5);
        assert_eq!(display_position(Some(a),b,0.),a);
        assert_eq!(display_position(Some(a),b,1.),b);
        assert_eq!(display_position(None,b,0.),b);
        for hz in [60.,180.] {
            let mut old=a;
            for i in 1..=((hz*0.05) as usize) {
                let next=display_position(Some(a),b,i as f32/(hz*0.05));
                assert!((next-old).length() < (b-a).length()*0.34);
                old=next;
            }
        }
        assert_eq!(cast_pose([0.;3],[0.;3],0.),([0.;3],[0.;3]));
        assert_eq!(cast_pose([0.;3],[0.;3],CAST_TIME),([0.;3],[0.;3]));
        assert!(cast_pose([0.;3],[0.;3],CAST_TIME*0.5).0[1]>0.06);
    }
}
