# Camelo • Duna

Base `c1a911cecaddf2100b9d3c090b7474e89445091d` da main. Branch `astra/camelo-visual`. Revisão visual pendente do David. Sem merge.

![Oito vistas do camelo](docs/duna.jpg)

## Integração

- `MobKind::Camel` → camelo, registro 8 do curral. Duna é o renderizador. Os índices de 0 a 21 seguem os nomes anotados em `src/render/duna/reference.rs`. A feature `visual-camelo-astra` entra em `main-consolidada`.
- O ZIP contém transformações, paleta, contagens e renders. A grade individual dos voxels não veio no JSON. Reconstruí os volumes por código, com as cinco poses e cores do pacote. A granularidade foi calibrada para o orçamento total. A coincidência de contagens não implica igualdade voxel a voxel. O jogo funciona sem o ZIP, PNG ou arquivos externos.
- Marcha lateral, ruminação, movimento de orelhas e cauda, descanso, elevação pela frente e depois pelo quadril, impulso. A base das patas fica nivelada durante a mudança de altura. Ajustei os pivôs de apoio para a espessura do pé e derivei a transformação da sela sentada, ausente nessa pose. O filhote usa escala 0,55 com fator adicional 1,23 na cabeça, mandíbula e orelhas. Não aceita sela e busca um adulto próximo.
- Mantive o cacto, a sela e o dash nativos (0,55 s com recarga de 2,75 s). O estado sentado usa o campo opcional ALG1 de tipo 8. Registros antigos sem o campo continuam válidos. A fração intermediária da animação e a ocupação dos bancos são transitórias. Evite abrir saves novos com versões antigas.
- No singleplayer o jogador controla o banco frontal. Uma galinha ou coelho próximo preso à corda do jogador embarca atrás, sem controle. Há verificação de espaço para ambos e de destinos separados ao desmontar. Não há segundo jogador. Os bancos acompanham altura e direção, com aproximação durante a inclinação e o dash.

## Mundo de teste

Copie `qa/duna/astra-camelos` para `mundos/astra-camelos` junto à instalação desta branch, preservando o nome da pasta. Evite substituir um mundo já existente. Abra **Astra Camelos**. Plataforma de teste elevada, fique longe da borda.

1. À frente há um adulto interativo selado e uma galinha na corda. Use a mão vazia e clique com o botão direito no camelo. A galinha ocupa o banco traseiro. Use WASD, W + espaço para o impulso e Ctrl para sair onde houver espaço. A plataforma é curta.
2. As seis estações fixas mostram adulto sem sela, filhote, sentado, meio-levantando, marcha lateral no lugar e dash. São demonstrações de pose restritas à seed 20261230 e ao nome de pasta acima. Use o sétimo camelo para montar.
3. Salve, volte ao título e reabra. O teste automatizado também confere diretamente os valores restaurados antes de exibir as poses fixas.

## Malhas e desempenho

Três malhas compartilhadas, instâncias agrupadas por peça e nível. Limite de 128 instâncias por peça por nível. Seleção inicial a 10,5 e 20,5 blocos, com histerese de meio bloco e corte após 64. O nível distante simplifica o focinho e a manta.

| Grade | Sem sela | Com sela |
|---|---:|---:|
| 1/32 | 25.146 | 32.104 |
| 1/16 | 2.228 | 2.512 |
| 1/8 | 886 | 1.100 |

## Desempenho observado

Vulkan em CPU llvmpipe LLVM 19.1.7, Mesa 25.0.7, sem GPU dedicada. Teste fora da tela com terreno, câmera a 23 blocos do centro, 768 × 480, seed 20261212, marcha e sela alternada por índice. Cada repetição mede 20 quadros após 10 de aquecimento, com espera da GPU. Inclui transformações, upload e renderização. Não inclui o ciclo completo de simulação, interface ou apresentação. A cena privilegia os níveis médio e distante. A meta de 180 FPS na GTX 1650 permanece sem validação.

| Camelos | FPS nas três execuções | Mediana de FPS | Mediana do tempo médio por quadro | Pior quadro |
|---:|---|---:|---:|---:|
| 1 | 292,84 / 263,49 / 301,67 | 292,84 | 3,415 ms | 10,397 ms |
| 10 | 99,89 / 147,58 / 162,03 | 147,58 | 6,776 ms | 48,414 ms |
| 50 | 34,77 / 41,18 / 28,79 | 34,77 | 28,757 ms | 102,776 ms |

Com 10 e 50 animais todas as execuções ficaram abaixo de 180 FPS. Para repetir, use `cargo test --locked --features visual-camelo-astra --lib duna_offscreen -- --ignored --nocapture`. As capturas usam o mesmo pipeline com piso de teste. Da esquerda para a direita, frente, perfil, sem sela e filhote na primeira fila. Marcha, sentado, levantando e dash na segunda.

## Testes

- `cargo test --locked --features visual-camelo-astra --lib -- camel duna pig_saddle --nocapture` · 9 passaram, 0 falharam, 1 benchmark ignorado pelo teste normal e executado à parte. Inclui continuidade dos joelhos, pares laterais, altura das patas em 101 pontos, LOD, sela do filhote, recarga do dash, persistência e desembarque com obstáculos.
- `cargo test --locked --no-default-features --features main-consolidada --lib -- --test-threads=3` · 1.555 passaram, 0 falharam, 93 ignorados. As contagens das duas execuções se sobrepõem.
