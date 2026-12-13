//! Laboratório: centros de coluna e elos dirigidos, sem alterar a geração do jogo.
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Coluna {
    pub x: i32,
    pub z: i32,
    pub y: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Erro {
    Vazio,
    ForaDeFaixa,
    FonteSobe,
    SegmentoLongo,
}

/// Rasteriza na ordem do fluxo. Loop horizontal: apaga a excursão e preserva
/// a transição vertical do novo elo de entrada; a última coluna é a foz.
pub fn rasterizar(pontos: &[[f32; 3]]) -> Result<Vec<Coluna>, Erro> {
    let Some(&primeiro) = pontos.first() else {
        return Err(Erro::Vazio);
    };
    if pontos.iter().any(|p| {
        !p.iter().all(|v| v.is_finite())
            || p[0].abs() > 16_000_000.0
            || p[1].abs() > 16_000_000.0
            || !(0.0..256.0).contains(&p[2])
    }) {
        return Err(Erro::ForaDeFaixa);
    }
    if pontos.windows(2).any(|w| w[1][2] > w[0][2]) {
        return Err(Erro::FonteSobe);
    }
    let conv = |p: [f32; 3]| Coluna {
        x: p[0].round() as i32,
        z: p[1].round() as i32,
        y: p[2].floor() as i32,
    };
    let origem = conv(primeiro);
    let mut saida = vec![origem];
    let mut indices = HashMap::from([((origem.x, origem.z), 0)]);
    for par in pontos.windows(2) {
        let a = conv(par[0]);
        let b = conv(par[1]);
        let dx = (b.x - a.x).abs();
        let dz = (b.z - a.z).abs();
        let total = dx + dz;
        if total > 4096 {
            return Err(Erro::SegmentoLongo);
        }
        let (mut ix, mut iz) = (0, 0);
        for passo in 1..=total.max(1) {
            // Compare o próximo cruzamento de cada eixo; empates vão para X.
            if ix < dx && (iz == dz || (2 * ix + 1) * dz <= (2 * iz + 1) * dx) {
                ix += 1;
            } else if iz < dz {
                iz += 1;
            }
            let x = a.x + ix * (b.x - a.x).signum();
            let z = a.z + iz * (b.z - a.z).signum();
            let t = f64::from(passo) / f64::from(total.max(1));
            let y = (f64::from(par[0][2]) * (1.0 - t) + f64::from(par[1][2]) * t).floor() as i32;
            if let Some(&rep) = indices.get(&(x, z)) {
                for c in saida.drain(rep + 1..) {
                    indices.remove(&(c.x, c.z));
                }
                saida[rep].y = saida[rep].y.min(y);
            } else {
                indices.insert((x, z), saida.len());
                saida.push(Coluna {
                    x,
                    z,
                    y: y.min(saida.last().unwrap().y),
                });
            }
        }
    }
    Ok(saida)
}

/// Faixa vertical de uma queda, na coluna de chegada, não um novo topo parado.
/// O maior Y encosta lateralmente na água de origem; a base, no nível de chegada.
pub fn queda(a: Coluna, b: Coluna) -> Option<(i32, i32)> {
    (b.y < a.y).then_some((b.y + 1, a.y))
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn costura_diagonal_e_queda() {
        let r = rasterizar(&[[-17., -16., 151.], [-14., -12., 142.]]).unwrap();
        assert_eq!(r.len(), 8);
        assert_eq!((r[0].y, r[7].y), (151, 142));
        for w in r.windows(2) {
            assert_eq!((w[0].x - w[1].x).abs() + (w[0].z - w[1].z).abs(), 1);
            assert!(w[0].y >= w[1].y);
            if let Some((a, b)) = queda(w[0], w[1]) {
                assert_eq!((a, b), (w[1].y + 1, w[0].y));
            }
        }
    }
    #[test]
    fn voltas_nao_duplicam_colunas_nem_criam_subida() {
        let r = rasterizar(&[
            [0., 0., 151.],
            [2., 0., 150.],
            [0., 0., 149.],
            [0., 1., 148.],
        ])
        .unwrap();
        assert_eq!(
            r,
            vec![Coluna { x: 0, z: 0, y: 149 }, Coluna { x: 0, z: 1, y: 148 }]
        );
    }
    #[test]
    fn subida_de_entrada_nao_e_mascarada() {
        assert_eq!(
            rasterizar(&[[0., 0., 130.], [0., 1., 131.]]),
            Err(Erro::FonteSobe)
        );
    }
    #[test]
    fn entrada_invalida_e_limite_de_segmento() {
        assert_eq!(rasterizar(&[]), Err(Erro::Vazio));
        assert_eq!(rasterizar(&[[0., f32::NAN, 130.]]), Err(Erro::ForaDeFaixa));
        assert_eq!(
            rasterizar(&[[0., 0., 130.], [4097., 0., 127.]]),
            Err(Erro::SegmentoLongo)
        );
    }
}
