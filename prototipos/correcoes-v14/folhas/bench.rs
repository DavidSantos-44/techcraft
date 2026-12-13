#![allow(dead_code)]
#[path = "ambience.rs"]
mod ambience;
use ambience::*;

fn main() {
    let ctx = ContextoParticulas {
        vegetacao: 1.0,
        vento: [9.0, 0.0],
        ..Default::default()
    };
    let copas: [[i32; 3]; 40] =
        std::array::from_fn(|i| [i as i32 % 8 - 4, 140, i as i32 / 8 - 2]);
    let mut buffer = [Particula::default(); MAX_PARTICULAS];
    let mut tempos = Vec::with_capacity(100);
    for batch in 0..110 {
        let t = std::time::Instant::now();
        for k in 0..1_000 {
            let n = particulas_com_copas(
                7, (batch * 1_000 + k) * 97,
                [0.0, 138.0, 0.0], std::hint::black_box(&ctx),
                std::hint::black_box(&copas), &mut buffer,
            );
            std::hint::black_box(&buffer[..n]);
        }
        if batch >= 10 {
            tempos.push(t.elapsed().as_nanos() as f64 / 1_000_000_000.0);
        }
    }
    tempos.sort_by(f64::total_cmp);
    println!("ms/consulta P50={:.5} P99={:.5}; {} B âncoras; {} B buffer reutilizado",
        tempos[49], tempos[98], std::mem::size_of_val(&copas), std::mem::size_of_val(&buffer));
}
