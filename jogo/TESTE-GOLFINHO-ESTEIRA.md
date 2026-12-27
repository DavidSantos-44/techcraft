## Esteira • Golfinho

Base de main `12f2ee9defb3e89b49f7d6f904ba24a2b62c0551`. Branch `astra/golfinho-visual`. Draft para revisão, sem merge.

![Frente, três quartos, perfil, vista superior, nado e salto](docs/esteira.jpg)

### Integração

- `esteira` identifica o renderizador de `MobKind::Dolphin` → Golfinho. Ativo por `visual-golfinho-astra`, incluído em `main-consolidada`. Reutiliza o mob, a escala juvenil, o movimento e a trajetória balística existentes. Nenhuma mudança em IA, spawn, hitbox, alimentação, Graça do Golfinho ou save.
- Nove peças com volumes sobrepostos, atlas original incorporado e pivôs e ângulos do JSON em constantes. A referência contém poses e contagens, sem a ocupação individual dos voxels. A reconstrução procedural usa os renders para definir os volumes. O detalhe próximo tem 362 triângulos acima dos 16.660 da referência.
- A onda vertical usa fase acumulada por indivíduo e amplitude crescente até a cauda. A velocidade controla frequência e amplitude. A direção orienta o corpo, a variação de rumo controla a rolagem e a peitoral interna recolhe. A pose de salto entra ao sair da água e ganha peso no ápice. A onda é contínua, com ajustes das peitorais baseados na referência de nado.
- A renderização acompanha a passagem do centro pela superfície. Bolhas, rastro e espuma usam o sistema de partículas até 32 blocos. Cruzamentos fora de vista podem não gerar partículas. A revisão em água no jogo ainda cabe ao David.
- Malhas pré-calculadas por grade, com agrupamento de voxels e instâncias por peça. Até 128 animais por nível antes de recorrer ao desenho anterior. Buffers de transformações e fila de partículas reservados na inicialização.

| Distância em blocos | Grade | Triângulos por animal |
|---|---|---:|
| <16 | 1/32 | 17.022 |
| 16–32 | 1/16 | 2.474 |
| >32 | 1/8 | 930 |

### Desempenho

Vulkan offscreen em CPU llvmpipe Mesa 25.0.7, perfil test, 768 × 480, terreno de seed 20261212, câmera a 14 blocos do centro. Poses animadas com um salto a cada quatro indivíduos. Dez quadros de aquecimento, vinte cronometrados com espera de conclusão por quadro.

| Golfinhos | FPS | Média em ms | Pior em ms |
|---:|---:|---:|---:|
| 1 | 474,51 | 2,107 | 2,969 |
| 10 | 75,59 | 13,229 | 18,538 |
| 50 | 25,17 | 39,726 | 67,418 |

O ensaio inclui poses, envio de instâncias e desenho. Exclui simulação, água, partículas, interface e apresentação. Os grupos de 10 e 50 ficaram abaixo de 180 FPS neste ambiente. Sem GTX 1650 disponível, a meta na placa segue pendente.

### Revisão manual

1. Em oceano não congelado, observar um adulto e um filhote de perfil e por cima. Conferir o movimento vertical e a continuidade das juntas.
2. Nadar ao lado do animal, mudar de direção e acompanhar a rolagem e as peitorais.
3. Conferir a saída, o arco e a reentrada de bico com respingos. Cruzar 16 e 32 blocos e retornar.

### Testes

- Biblioteca com `visual-golfinho-astra`, quatro threads, sem filtro — 1.082 aprovados, 0 falhas, 50 ignorados.
- Filtros `esteira dolphin golfinho` — 14 aprovados, 0 falhas em cada configuração, tanto com `visual-golfinho-astra` quanto com `main-consolidada`. Os casos se repetem. Incluem 240 amostras da onda e distâncias dos pivôs, amplitude, capacidade do lote, LOD, spawn e persistência.
- `cargo test --locked --features visual-golfinho-astra --lib -- esteira_offscreen --ignored --nocapture` — benchmark manual aprovado separadamente. Seis capturas adicionais com o renderizador novo.
