# Íris · Axolote

Branch `astra/axolotl-visual` criada da main em `12f2ee9defb3e89b49f7d6f904ba24a2b62c0551`. Draft para revisão, sem merge.

![Frente, três quartos, lateral, marrom, dourado, ciano, azul, fingindo de morto e vista superior](docs/iris.jpg)

## Integração

- `iris` → Axolote, ligado a `MobKind::Axolotl`. Índices de desenho 0 cabeça, 1 corpo, 2 cauda, 3–8 guelras, 9–12 pernas, 13 membrana da cauda. A camada de bolhas usa o sistema de partículas existente. Registro por `visual-axolotl-astra` no perfil consolidado.
- O pacote traz atlas rosa, poses, nomes de cores, contagens e imagens. Não traz a ocupação por voxel nem paletas numéricas das quatro variantes adicionais. Reconstituí a geometria em Rust e ajustei as paletas pela imagem das cores. As cinco variantes compartilham malhas. Mantive a regra de raridade do azul.
- Nado com rotação progressiva entre cabeça, corpo e cauda. As guelras acompanham a cabeça e oscilam com fases diferentes. As pernas remam e alternam em terra. A transição para barriga para cima e a volta usam 0,35 s em cada extremo do temporizador de dez segundos existente. O dano continua sujeito à condição original para disparar o comportamento.
- Bolhas pequenas com partículas claras do jogo perto do animal. Malhas e espaço de instâncias pré-alocados. A nadadeira vertical acompanha a mesma transformação da cauda e usa alfa 209/255 do atlas, dupla face, teste de profundidade sem escrita após os opacos. Ordenação entre nadadeiras por distância ao centro, separada de água e vidro.
- Triângulos medidos por animal com a nadadeira e sem partículas, 10.810 em 1/32 abaixo de 16 blocos, 1.546 em 1/16 entre 16 e 32 e 540 em 1/8 acima de 32. A referência base tem 14.970. As guelras distantes perdem as plumas e a membrana mantém um plano com contorno simplificado.

## Medição

Vulkan por software em CPU, llvmpipe Mesa 25.0.7, perfil de teste. Cena fora da tela a 768×480, chunk de seed 20261212, câmera a 12 blocos do centro. Modelos nadando com nadadeiras translúcidas e alternância entre cinco cores nos grupos. Dez quadros de aquecimento e vinte cronometrados por carga com espera por quadro. Inclui poses, envio, ordenação, terreno e desenho. Exclui simulação, partículas, interface e apresentação.

| Axolotes | FPS | Média ms | Pior quadro ms |
|---:|---:|---:|---:|
| 1 | 136,79 | 7,310 | 22,036 |
| 10 | 52,95 | 18,885 | 24,236 |
| 50 | 8,61 | 116,162 | 358,005 |

Todas as cargas ficaram abaixo de 180 FPS neste ambiente. A GTX 1650 não estava disponível. Validação no jogo completo e revisão visual pelo David pendentes.

## Testes

- `cargo test --locked --features visual-axolotl-astra --lib -- iris:: axolotl --nocapture` passou em três casos. O benchmark manual ignorado nessa rodada passou separadamente com `cargo test --locked --features visual-axolotl-astra --lib iris_offscreen -- --ignored --nocapture`.
- `cargo test --locked --no-default-features --features main-consolidada --lib -- iris:: axolotl axolote mobs_restantes:: --nocapture` passou em 15 casos, zero falhas, zero ignorados, 1.392 filtrados. Inclui poses, paletas por índice, vínculo da cauda à membrana, LOD, nado, caça, regeneração, sufocamento e spawn. A primeira tentativa de link falhou com o disco cheio. Após liberar espaço de artefatos de teste, a execução terminou com sucesso.

Para revisar, observe o rosto e as seis guelras, depois a cauda de lado contra um bloco claro. Compare o nado com a marcha em terra e a transição para barriga para cima quando o comportamento for ativado. Cruze 16 e 32 blocos de distância.
