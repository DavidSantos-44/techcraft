# Faísca · Blaze v2

Base de main em `12f2ee9defb3e89b49f7d6f904ba24a2b62c0551`. A branch `astra/blaze-visual` habilita `visual-blaze-astra` em `main-consolidada`.

![Faísca de frente, de lado e carregando o disparo](docs/faisca.jpg)

## Integração

- `MobKind::Blaze` → Blaze. `ProjectileKind::BlazeFireball` → bola de fogo. Não há novos IDs de save.
- Partes lógicas de 0 a 17 na ordem cabeça, núcleo, bastões 00 a 11, partículas e bolas de fogo 0 a 2. As instâncias compartilham as malhas de cabeça, núcleo, bastão, esfera, partícula e sombra. O desenho em lotes adapta a infraestrutura original da frente Velo e a grade do projeto.
- O atlas vem do ZIP enviado. O JSON contém contagens, poses e pivôs, sem mapa individual dos voxels. Reconstruí a geometria pelas vistas da v2. A posição segue os três raios e alturas, com fases iniciais de 0°, 45° e 22°. A rotação local combina inclinação radial para fora e inclinação tangencial de +34°, −40° e +46°. Na carga, os raios crescem 22% e a inclinação tangencial cresce 25%.
- A oscilação vertical tem amplitude de 0,14 bloco. O shader usa a cor do atlas independentemente da luz do mundo. As capturas usam luz de cena zerada. A sombra circular procura o primeiro bloco sólido até 11 blocos abaixo. Não há bloom nem luz propagada no terreno.
- A carga visual usa a perseguição, distância e recarga existentes. A base dispara um projétil a cada 2,5 s. As três esferas saem com intervalo visual de 115 ms e convergem na trajetória desse projétil. Colisão ou remoção encerram a sequência. Não há impactos extras. IA, dano, loot e save permanecem intactos.
- Brasas e fumaça têm trajetórias independentes da rotação. O tempo de vida varia de 0,6 a 1,2 s para brasas e de 1 a 2 s para fumaça. O emissor acompanha a posição do mob. O nível médio reduz a quantidade pela metade e o distante a desliga. Os buffers são reutilizados. Acima de 128 mobs por nível, o excedente usa o desenho anterior.

## Reprodução em jogo/

```bash
cargo test --locked --features visual-blaze-astra --lib -- faisca:: blaze --nocapture
cargo test --locked --features visual-blaze-astra --lib faisca_offscreen -- --ignored --nocapture
cargo test --locked --features main-consolidada --lib -- faisca:: blaze --nocapture
cargo test --locked --test dot_blaze_proximidade
```

## Triângulos

| Grade | Distância em blocos | Base | Ataque |
|---|---|---:|---:|
| 1/32 | < 24 | 6.170 | 7.814 |
| 1/16 | 24 a 48 | 2.052 | 2.370 |
| 1/8 | > 48 | 1.210 | 1.324 |

Contagem da cabeça, núcleo, 12 instâncias de bastão e três esferas durante a carga. Cada partícula ativa e a sombra acrescentam 12 triângulos. A referência inclui uma camada de partículas fixa e informa 7.306 e 9.190. A reconstrução difere em contagem e detalhes. Nos níveis reduzidos os grupos de 2³ ou 4³ voxels recebem correção de espessura nos bastões.

## Desempenho

Vulkan com llvmpipe Mesa 25.0.7, CPU Linux, perfil de teste, 768 × 480. Terreno opaco gerado na origem com seed 20261212. Câmera a 13 blocos do centro, mesmos grupos e posições nas duas versões. Os índices pares simulam carga. O ensaio compara o desenho anterior com a nova preparação de instâncias e o desenho em lotes. Uma rodada de aquecimento por versão, seguida por 110 quadros por versão, descartando os 10 iniciais. Inclui espera pela GPU virtual a cada quadro. O tempo médio por quadro é 1.000 dividido pelo FPS medido.

| Blazes | Anterior FPS | Anterior ms | Faísca FPS | Faísca ms |
|---:|---:|---:|---:|---:|
| 1 | 710,86 | 1,41 | 382,87 | 2,61 |
| 10 | 305,64 | 3,27 | 104,84 | 9,54 |
| 50 | 106,99 | 9,35 | 28,61 | 34,95 |

O desempenho regrediu nos três grupos. Com 50 blazes o custo subiu para quase 35 ms por quadro mesmo com as malhas reutilizadas. O ensaio fora da tela não inclui HUD, simulação do mundo nem streaming. A meta de 180 FPS na GTX 1650 permanece sem validação.

## Resultados

A seleção de biblioteca passou nos mesmos 5 testes com a frente isolada e consolidada. Inclui três testes novos de geometria e LOD, diagonais e sentido dos anéis, carga e sequência visual. O teste gráfico ignorado por padrão na frente isolada passou separadamente. Na integração de proximidade dos geradores, 3 passaram. Nenhuma falha nessas execuções. A suíte completa não foi executada.
