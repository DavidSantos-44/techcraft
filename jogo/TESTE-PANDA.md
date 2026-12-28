# Bambu • Panda

Base `c1a911cecaddf2100b9d3c090b7474e89445091d` da main. Branch `astra/panda-visual`. Revisão visual pendente.

![Frente, perfil, comendo, deitado e rolando](docs/bambu.jpg)

## Instalação e roteiro

Use uma compilação da branch com `main-consolidada`. O recurso isolado é `visual-panda-astra`. Copie `jogo/qa/bambu/astra-pandas` para dentro da pasta `mundos` do jogo. Preserve uma cópia se já houver uma pasta com esse nome. Mantenha o nome da pasta e abra **Astra Pandas**.

As quatro fileiras, da mais distante para a mais próxima, vistas do ponto inicial

| Esquerda | Centro-esquerda | Centro-direita | Direita |
|---|---|---|---|
| Normal | Preguiçoso | Brincalhão | Preocupado |
| Agressivo | Fraco | Marrom | Filhote fraco |
| Comendo | Deitado | Rolando | Filhote normal |
| Filhote comendo | Filhote deitado | Filhote rolando | Livre |

1. Aproxime-se das duas primeiras fileiras. Compare sobrancelhas, olhos, lágrimas, língua e dentes. Afaste-se e volte para conferir as trocas de detalhe.
2. Observe as patas segurando o bambu, o movimento da mandíbula e a redução do talo. Acompanhe o ciclo do giro e a respiração no descanso.
3. Salve, volte ao título e reabra. Compare as sete personalidades e os filhotes. O curral persiste os dois genes e a idade. As fases das animações reiniciam.
4. Para observar a IA livre, use pandas da selva em outro mundo. Solte bambu no chão. Para cruzar, ofereça bambu perto de pelo menos oito blocos de bambu no raio de cinco. Na tempestade, observe o preocupado. O espirro do filhote pode render uma bola de slime.

O cenário de exposição fixa as posições e demonstra as poses de 15 pandas do curral, IDs 8200–8214, na pasta `astra-pandas` com seed 20261229. Fora dessa demonstração, o renderer lê a movimentação, o alimento, a idade e os temporizadores dos pandas nativos.

## Modelo e estados

![Sete personalidades e filhote](docs/bambu-genes.jpg)

`MobKind::Panda` → Panda. O ID visual é `bambu`. A numeração das personalidades segue `Personalidade::ALL`.

| ID | Nome | 1/32 | 1/16 | 1/8 |
|---|---|---:|---:|---:|
| 0 | Normal | 18.496 | 1.410 | 488 |
| 1 | Preguiçoso | 18.580 | 1.434 | 512 |
| 2 | Brincalhão | 18.604 | 1.422 | 500 |
| 3 | Preocupado | 18.604 | 1.434 | 488 |
| 4 | Agressivo | 18.722 | 1.446 | 500 |
| 5 | Fraco | 18.668 | 1.458 | 512 |
| 6 | Marrom | 18.496 | 1.410 | 488 |
| — | Normal com bambu | 18.750 | 1.474 | 522 |

Os valores são triângulos por animal. O modelo usa poses e cores do JSON e do atlas do David. O pacote não lista os voxels individuais. A escultura é procedural, sem arquivos externos obrigatórios. A malha é compartilhada pelas sete personalidades e pelas duas idades. O marrom troca de paleta por instância. A escala do filhote é 0,5 com fator adicional de 1,18 na cabeça e nas peças ligadas a ela, escolhido porque o pacote só especifica o aumento proporcional.

Lotes por parte e LOD, com passagem separada para lágrimas translúcidas e sem escrita de profundidade nessa passagem. Seleção inicial em 10,5 e 20,5 blocos. Ao afastar, troca em 11 e 21. Ao aproximar, abaixo de 10 e 20. A malha distante omite sobrancelhas e lágrimas. O contato durante as rotações usa uma tabela calculada na inicialização a partir da malha próxima.

O projeto já tinha genes, mutação, reprodução, alimentação, vida reduzida, ataque e chance de slime. A integração acrescenta partículas, susto de adultos a menos de cinco blocos do espirro, tremor e fuga durante tempestade. A fuga usa a direção oposta ao jogador, sem localizar o ponto de cada raio. O ataque usa a voz procedural existente do panda. Orelhas com atraso por fase. A pose de sono usa as pausas sentadas do preguiçoso sem comida.

## Desempenho

Vulkan llvmpipe Mesa 25.0.7 em CPU, 768 × 480. Renderização fora da tela sobre terreno de seed 20261212, distância central de 23 blocos e mesma câmera. As sete personalidades se alternam por índice. O grupo de 50 ocupa cinco fileiras, algumas mais próximas da câmera. Primeiro quadro de cada série com o renderer já criado. Por rodada, 10 quadros de aquecimento e 20 cronometrados com animação, envio de instâncias, desenho e sincronização. FPS / tempo médio de quadro em ms.

| Pandas | Rodada 1 | Rodada 2 | Rodada 3 | Mediana |
|---:|---:|---:|---:|---:|
| 1 | 268,66 / 3,722 | 273,73 / 3,653 | 308,47 / 3,242 | 273,73 / 3,653 |
| 10 | 169,74 / 5,891 | 197,23 / 5,070 | 206,54 / 4,842 | 197,23 / 5,070 |
| 50 | 56,08 / 17,832 | 77,76 / 12,860 | 67,35 / 14,847 | 67,35 / 14,847 |

Pior quadro de 35,315 ms com 50 pandas. Esse grupo ficou abaixo de 180 FPS nas três rodadas. A meta na GTX 1650 com simulação completa permanece sem validação. A cena mede principalmente o LOD distante e parte do médio. O LOD próximo não foi medido isoladamente.

## Verificação

`cargo test --locked --features visual-panda-astra --lib -- panda bambu` teve 13 aprovados, 0 falhas e 1 ignorado por padrão. O benchmark ignorado foi executado à parte. Inclui contagens por variante, histerese, espirro com susto, fuga durante tempestade e 260 amostras de contato do giro e descanso nas duas idades. O teste de save compara os registros de curral e abre uma cópia do mundo pelo menu, salva, volta ao título, reabre e verifica os genes e a condição de filhote de cada panda.

Suíte consolidada com `RUST_MIN_STACK=16777216 TECHCRAFT_PERF_VISIBLE_QUEUE=1 cargo test --locked --no-default-features --features main-consolidada --lib -- --test-threads=3` no commit `29a1141`. Dos 1.649 testes, 1.555 passaram, 93 foram ignorados e `ambience::testes::invalidar_copas_custo_linear_no_pior_caso` excedeu o limite de 2 ms com 2,485043 ms por chamada. Com o mesmo binário em três execuções isoladas, passou em 0,417609, 0,519447 e 0,308229 ms. Contando cada teste uma vez após a repetição, 1.556 passaram e 93 foram ignorados. A execução conjunta teve a falha de tempo descrita acima. Nenhum teste existente foi alterado.

