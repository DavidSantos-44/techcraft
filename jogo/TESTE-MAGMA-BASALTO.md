# Basalto · Cubo de magma

Base de main em `12f2ee9defb3e89b49f7d6f904ba24a2b62c0551`. A opção `visual-magma-astra` entra em `main-consolidada`. O identificador `MobKind::MagmaCube` conserva o nome “cubo de magma”. A frente usa o salto, a divisão, o dano, a imunidade, os drops e o save da base.

![Frente, três quartos, aberto, tamanhos, preparação e subida](docs/basalto.jpg)

## Modelo

O atlas original do ZIP está embutido. O JSON descreve as poses e contagens, sem registrar a ocupação de cada voxel. A crosta, as fissuras e as ilhas no núcleo são reconstruções procedurais guiadas pelos renders. A localização individual das rachaduras e as contagens por peça diferem da referência.

| Índice interno | Peça |
|---|---|
| 0 | Topo com olhos e boca |
| 1 | Camada intermediária |
| 2–5 | Bases dianteiras e traseiras, esquerda e direita |
| 6 | Núcleo de lava |
| 7–8 | Brasas e fumaça |

As escalas 0,5, 1 e 2 usam as mesmas malhas instanciadas. As poses fechada, esmagada, esticada, em salto e aberta usam os parâmetros do JSON. A animação lê o contador de salto, velocidade vertical e contato com o solo. O topo fecha depois da camada central. O retorno usa uma oscilação amortecida. O impulso dos filhos é visual, preservando as posições calculadas pela divisão existente.

A emissão de lava independe da luz ambiente e não ilumina blocos vizinhos. Cada evento gera até 36 faíscas com vida de 0,5 a 1 s. O lote de cada peça comporta 256 instâncias por nível, então eventos simultâneos podem perder partículas.

| Distância | Grade | Fechado | Aberto |
|---|---|---:|---:|
| Menos de 16 blocos | 1/32 | 17.892 | 20.832 |
| 16 a 36 | 1/16 | 2.948 | 4.106 |
| Acima de 36 | 1/8 | 486 | 486 |

Triângulos sem partículas. O núcleo fica fora do desenho em repouso. Longe, uma caixa voxelizada incorpora o padrão de rachaduras e o rosto, em uma chamada instanciada para todo o grupo. As malhas são calculadas na inicialização.

## Medição

Vulkan em CPU llvmpipe, Mesa 25.0.7 e LLVM 19.1.7, teste fora da tela em 768 × 480. Seed 20261212, câmera fixa, salto simulado com fases distintas. Uma entidade de tamanho 2 a 31 blocos ou grupos mistos de tamanhos 2, 1 e 4 em cinco profundidades. A cena fica acima do terreno e inclui o envio do chunk. Cada configuração teve uma rodada prévia e 10 quadros de aquecimento antes de 20 medições sincronizadas. Sem LOD força detalhe máximo. O ensaio inclui atualização visual, buffers e desenho. Exclui simulação completa, interface e apresentação em janela. A máquina não possui GTX 1650.

| Cubos | LOD | FPS médio | Média em ms | Pior em ms |
|---:|---|---:|---:|---:|
| 1 | desligado | 493,52 | 2,026 | 2,174 |
| 1 | ligado | 889,55 | 1,124 | 1,316 |
| 10 | desligado | 48,87 | 20,464 | 26,796 |
| 10 | ligado | 117,17 | 8,535 | 48,665 |
| 50 | desligado | 12,16 | 82,218 | 169,138 |
| 50 | ligado | 31,85 | 31,402 | 49,156 |

Com 10 e 50 cubos a média ficou abaixo de 180 FPS nesta máquina. O LOD melhorou as médias nas três cargas, mas o pior quadro com 10 cubos demorou mais. A amostra curta não identifica a causa desse pico.

## Verificação em jogo

Na pasta `jogo`, os comandos para reproduzir os testes são

```sh
cargo test --locked --features visual-magma-astra --lib -- basalto:: slime --nocapture
cargo test --locked --features visual-magma-astra --lib basalto_offscreen -- --ignored --nocapture
RUST_MIN_STACK=16777216 TECHCRAFT_PERF_VISIBLE_QUEUE=1 cargo test --locked --features main-consolidada --lib -- --test-threads=3
```

Na configuração isolada passaram 10 testes, sem falhas. O benchmark manual ignorado pelo filtro passou separadamente. Os testes novos cobrem escala, divisão, poses, ocultação do núcleo e transição de LOD. As seis capturas foram produzidas pelo renderizador em modo retrato.

Biblioteca consolidada, por nome único após retomada, com o mesmo binário de teste: **1.315 aprovados, 93 ignorados, 0 falhas pendentes** em 1.408 testes. A execução inicial parou por estouro de pilha em `packed_shulker_machine_carrier_app`. A retomada dos 601 testes sem resultado positivo ou ignorado usou pilha de 16 MiB e passou no dispensador. A única falha restante, `connectivity_retention_actual_app_stream_edit_device`, passou isoladamente com a variável exigida pelo próprio teste. O comando consolidado acima reúne os dois ajustes. A suíte não foi repetida inteira em uma única execução com ambos.
