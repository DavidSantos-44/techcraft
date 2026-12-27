# Argento · Peixe-prata

Base da main em `12f2ee9defb3e89b49f7d6f904ba24a2b62c0551`. A opção `visual-silverfish-astra` integra `main-consolidada`. A entidade continua sendo `masmorra::Peixe`, com nome de exibição Peixe-prata. IA, colisão, população, dano e persistência permanecem intactos.

![Frente, três quartos, lateral e movimento](docs/argento.jpg)

## Modelo

O atlas original do ZIP está embutido. O JSON inclui poses, pivôs e totais, sem a ocupação individual de cada voxel. A escultura procedural segue os renders. A distribuição por peça, as manchas e o relevo são aproximações. Escala em jogo de 0,4.

| Índice em argento | Peça |
|---|---|
| 0 | Cabeça com olhos laterais |
| 1–6 | Segmentos com placas sobrepostas e saias |
| 7 | Último segmento da cauda |
| 8–9 | Antenas esquerda e direita |
| 10–17 | Quatro pares de pernas |
| 18–20 | Cerdas esquerda, central e direita |

A fase da marcha acompanha o deslocamento horizontal. O corpo ondula com atraso progressivo, as pernas alternam e as cerdas oscilam em contrafase. Em repouso as antenas exploram e o dorso respira. A quebra de pedra infestada e a liberação de vizinhos por dano acionam uma saída de 0,26 s com inclinação das placas.

O movimento nativo avança a cada 0,25 s. O desenho interpola esse passo e pode ficar até um passo atrás da colisão. A masmorra identifica peixes por posição no vetor. Uma troca de posição no vetor ao voltar para a pedra pode interromper a continuidade da animação.

| Distância | Grade | Triângulos |
|---|---|---:|
| Menos de 12 blocos | 1/32 | 11.466 |
| 12 a 26 | 1/16 | 3.818 |
| Acima de 26 até o corte nativo | 1/8 | 1.422 |

Malhas preparadas na inicialização e instanciadas por peça e nível. No último nível as antenas e cerdas usam hastes retas.

## Verificação

Na pasta `jogo`

```sh
cargo test --locked --features visual-silverfish-astra --lib -- argento:: masmorra --nocapture
cargo test --locked --features visual-silverfish-astra --lib argento_offscreen -- --ignored --nocapture
cargo test --locked --features main-consolidada --lib -- argento:: masmorra --nocapture
```

Na configuração isolada passaram 7 testes com 0 falhas. O benchmark manual ignorado pelo filtro passou separadamente. Na consolidada passaram 8 testes, com 0 falhas, 0 ignorados e 1.400 filtrados. Cobertura direcionada de poses, interpolação, LOD, masmorra, gerador e reabertura de save. A suíte completa ficou fora desta execução.

## Desempenho

Vulkan por CPU llvmpipe em 768 × 480, seed 20261212. Cena sintética acima do terreno, câmera fixa a cinco blocos, todas as instâncias em detalhe próximo, animações de marcha defasadas em posições fixas. O limite do jogo é 24 peixes. A carga de 50 foi criada diretamente no renderizador. Cada rodada descarta 10 quadros e mede 20 com sincronização. Inclui poses, envio de instâncias e desenho do chunk e dos peixes. Exclui IA, janela e interface. A GTX 1650 não estava disponível.

| Peixes | FPS médio | Média em ms | Pior quadro em ms |
|---:|---:|---:|---:|
| 1 | 510,97 | 1,957 | 2,133 |
| 10 | 90,63 | 11,034 | 27,089 |
| 50 | 18,24 | 54,814 | 241,376 |

Com 10 e 50 peixes a média ficou abaixo de 180 FPS neste ambiente. Houve um pico de 241,376 ms com 50 instâncias. A amostra curta não permite atribuir uma causa ao pico nem prever os resultados na GPU do David.
