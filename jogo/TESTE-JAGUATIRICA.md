# Roseta • Jaguatirica

Branch `astra/jaguatirica-visual` sobre `c1a911cecaddf2100b9d3c090b7474e89445091d`. Draft para revisão do David.

![Frente, perfil, espreita, corrida, sentada e filhote](docs/roseta.jpg)

## Como reproduzir

Use uma compilação desta branch com `main-consolidada`. A opção isolada é `visual-jaguatirica-astra`. Copie `jogo/qa/roseta/astra-jaguatiricas` para a pasta `mundos` do jogo. Preserve a pasta anterior se já existir. Abra **Astra Jaguatiricas**.

* Olhando do ponto inicial, a fila ao fundo mostra adultas e a próxima mostra filhotes. Da esquerda para a direita, base, espreita com bote, corrida e sentada. Observe o encontro entre canela e pata, os anéis da cauda e a ponta curvada.
* Fique parado para a nona jaguatirica se aproximar e sentar. Corra perto dela para provocar a fuga. A resposta usa distância e velocidade, sem coleira, dono ou domesticação permanente.
* Mantenha o piso intacto. Salve, volte ao título e reabra. Os marcadores sob a plataforma e a posição de cada estação determinam idade e pose. A visitante reinicia a aproximação após recarregar.

## Implementação e limites

ID visual `roseta` → Jaguatirica. IDs 0–3 representam adultas, 4–7 filhotes e 8 a visitante. A base não tinha um tipo de mob para essa espécie. O comportamento está limitado à plataforma do mundo de teste (pasta e seed 20261228). As oito estações demonstram as poses no lugar. A visitante tem movimento local, sem navegação por obstáculos. Não há spawn natural nem combate com presas. Sem alterações de formato do save ou dos gatos domésticos.

As 16 partes usam os pivôs das quatro poses do JSON. A lista individual de voxels não consta no arquivo. A escultura procedural reconstrói os volumes com base nas vistas fornecidas. Paleta do JSON e tons do atlas transcritos para o renderer, sem textura externa obrigatória. Filhote em escala 0,55 com fator adicional 1,20 para cabeça e orelhas, escolhido porque o anexo só especifica o aumento relativo. Atraso de orelhas e cauda por defasagem da onda de marcha. As pontas das canelas e os elos da cauda são calculados a partir da articulação seguinte.

| Grade | Triângulos por indivíduo |
|---|---:|
| 1/32 | 4.910 |
| 1/16 | 854 |
| 1/8 | 436 |

Malhas compartilhadas por idade e pose, instâncias por parte e LOD. Seleção inicial em 6,5 e 9,5 blocos. Ao afastar, troca em 7 e 10. Ao aproximar, abaixo de 9 e 6.

## Medições

Vulkan llvmpipe Mesa 25.0.7 em CPU, 768 × 480, terreno de seed 20261212, distância central de 23 blocos, LOD distante. Três rodadas com 10 quadros de aquecimento e 20 medidos cada. Animação, envio de instâncias, desenho e sincronização fora da tela. Valores em FPS / ms médios por quadro.

| Animais | Rodada 1 | Rodada 2 | Rodada 3 | Mediana |
|---:|---:|---:|---:|---:|
| 1 | 221,91 / 4,506 | 150,98 / 6,624 | 274,39 / 3,644 | 221,91 / 4,506 |
| 10 | 125,70 / 7,955 | 129,71 / 7,709 | 189,11 / 5,288 | 129,71 / 7,709 |
| 50 | 67,44 / 14,827 | 81,89 / 12,212 | 66,51 / 15,036 | 67,44 / 14,827 |

Pior quadro com 50 animais em 66,313 ms. As medianas com 10 e 50 ficaram abaixo de 180 FPS. A meta na GTX 1650 com simulação completa e detalhe próximo permanece sem validação.

## Testes

Com `cargo test --locked --features visual-jaguatirica-astra --lib -- roseta`, 3 passaram, 0 falharam, 1 ignorado por padrão (benchmark executado separadamente). Verificados os limites de LOD, a contagem de triângulos, as juntas em 61 pontos entre espreita e sentada nas duas idades, aproximação e fuga. A galeria foi salva, aberta no fluxo do menu, salva novamente em uma cópia e reaberta com as oito estações intactas.

A biblioteca com `main-consolidada` e `RUST_MIN_STACK=16777216` registrou 1.554 aprovados, 1 falha e 93 ignorados. A falha em `connectivity_retention_actual_app_stream_edit_device` se repetiu sem a variável de ambiente exigida na primeira asserção. Com `TECHCRAFT_PERF_VISIBLE_QUEUE=1`, o mesmo binário passou no teste isolado. Total por teste único após a repetição **1.555 aprovados, 93 ignorados, 0 falhas pendentes**. A suíte inteira não foi repetida com a variável. Nenhum teste existente foi alterado.

