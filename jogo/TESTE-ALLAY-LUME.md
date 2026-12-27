# Lume · Allay

Base da main no início da frente em `12f2ee9defb3e89b49f7d6f904ba24a2b62c0551`. Branch `astra/allay-visual`. Draft para revisão sem merge.

![Frente, três quartos, dança e pose de segurar](docs/lume.jpg)

Os retratos isolam a geometria e as articulações. Não incluem o inventário nem as partículas da simulação.

## Modelo e integração

- ID interno `lume` → Allay, associado a `MobKind::Allay`. Cabeça 0, corpo 1, braços 2–3, pernas 4–5, asas superiores 6–7, inferiores 8–9. As camadas item, notas e partículas usam os sistemas existentes.
- Arte procedural baseada nos renders, pivôs e poses do pacote, com o atlas RGBA original embutido. O JSON informa contagens sem fornecer a ocupação voxel a voxel. A reconstrução tem 5.990 triângulos perto, 706 no médio e 264 longe, incluindo as quatro asas. Difere dos 9.534 da referência base. Os 10.680 da dança incluem camadas que dependem da cena em jogo.
- Grades 1/32 abaixo de 16 blocos, 1/16 de 16 a 32 e 1/8 acima. Malhas geradas uma vez e buffers reutilizados. As asas são superfícies escalonadas em todos os níveis, com contorno simplificado à distância.
- O passe local das asas roda depois de opacos e céu. Usa alpha do atlas de 132/255, duas faces, teste de profundidade sem escrita e brilho próprio. Ordena os centros das asas de todos os LODs de trás para frente. Cada asa tem uma chamada de desenho para preservar a ordem. A ordenação não intercala as asas com água e vidro e não resolve interseções por pixel.
- Flutuação de ±0,06, atraso da cabeça, piscar, braços de equilíbrio ou de carga, pernas pendentes, batida defasada com resposta à subida e à aceleração, dança pelo estado de jukebox, flash e queda com giro. O objeto usa o item dado ou coletado, com a rotina de itens do jogo. As notas usam pequenos grupos de partículas ascendentes para funcionar sem pacote externo. Sem alterações de IA, inventário, save, outros mobs ou CI.

## Desempenho

Vulkan llvmpipe em CPU, Mesa 25.0.7, perfil de teste, 768×480 fora da tela. Chunk de seed 20261212, câmera a 12 blocos do centro, poses alternadas de dança e flutuação começando pela dança. Quatro asas translúcidas por instância em todas as cargas. Dez quadros de aquecimento e vinte medidos, com sincronização a cada quadro. Inclui poses, ordenação, envio, terreno e desenho. Exclui simulação, partículas, itens, interface e apresentação.

| Allays | FPS | Média ms | Pior quadro ms |
|---:|---:|---:|---:|
| 1 | 326,88 | 3,059 | 4,695 |
| 10 | 89,78 | 11,138 | 13,741 |
| 50 | 14,36 | 69,647 | 267,857 |

As duas maiores cargas ficaram abaixo de 180 FPS. Não havia GTX 1650 disponível. Validação em hardware e revisão em jogo pendentes.

## Testes

- `cargo test --locked --features visual-allay-astra --lib -- lume:: allay --nocapture` passou em nove casos, zero falhas. O benchmark manual ignorado nessa rodada passou separadamente com `cargo test --locked --features visual-allay-astra --lib lume_offscreen -- --ignored --nocapture`.
- `cargo test --locked --no-default-features --features main-consolidada --lib -- lume:: allay --nocapture` passou nos mesmos nove casos, zero falhas, zero ignorados e 1.398 filtrados. Inclui 100 poses com verificação das quatro asas sem escala, limiares e malhas de LOD, coleta, troca, entrega, morte, dança, duplicação e compatibilidade de save. Não foi gerado build release por espaço disponível.

Para revisar no jogo, observe as asas contra uma parede clara e no escuro. Dê um item ao Allay, solte outro igual e acompanhe a entrega. Toque um disco perto dele e confira a dança, o objeto e as notas. Afaste-se além de 16 e 32 blocos.
