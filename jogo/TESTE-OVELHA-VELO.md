# Velo · Ovelhas

Base de main em `12f2ee9defb3e89b49f7d6f904ba24a2b62c0551`. Branch `astra/ovelha-visual`. A opção `visual-ovelha-astra` faz parte de `main-consolidada`.

## Modelo

O atlas de 256 × 256 veio do pacote da ovelha. O JSON informa contagens, pivôs, poses e escalas, sem a lista de voxels nem o mapa de amostras. Reconstruí a superfície com base nas vistas enviadas e escolhi as amostras do atlas pelas cores. A pose de pasto ajusta a altura do pivô ao comprimento do focinho. A marcha alterna diagonais, com movimento de tronco, orelhas e cauda. A mandíbula desloca a base do focinho no shader.

IDs de parte de 0 a 10 em ordem — corpo, lã, cabeça, lã da cabeça, orelha esquerda, orelha direita, rabo, dianteira esquerda, dianteira direita, traseira esquerda e traseira direita. A pele é desenhada apenas na tosquiada, que mantém a lã da cabeça e perde o rabo. O cordeiro usa as escalas individuais do JSON.

A ordem dos IDs segue `DyeColor` para preservar a ligação com o jogo. De 0 a 15 — branca, laranja, magenta, azul-claro, amarela, lima, rosa, cinza, cinza-claro, ciano, roxa, azul, marrom, verde, vermelha e preta. 16 é o efeito arco-íris. Não encontrei um gatilho de nome especial. Para conferir, defina `TECHCRAFT_VELO_ID` com o ID decimal da ovelha antes de abrir o jogo. O efeito é visual e a lã coletada conserva a cor do save.

O código reutiliza a grade e a fusão de faces do projeto e adapta o desenho instanciado da frente Pluma. A tosquia dispara partículas do sistema existente tingidas pela cor da lã. A IA, o spawn, a reprodução, a tosquia, o pasto e o formato do save permanecem na base.

## Geometria

Uma malha por parte em cada nível, compartilhada entre cores. Até 256 ovelhas por nível, com desenho anterior para o excedente. A contagem completa inclui a pele interna, como na referência de 21.848 triângulos. A referência tosquiada tem 11.364.

| Grade | Distância | Completa | Tosquiada |
|---|---|---:|---:|
| 1/32 | < 24 | 14.086 | 5.430 |
| 1/16 | 24 a 48 | 2.092 | 400 |
| 1/8 | > 48 | 464 | 226 |

## Testes a partir de jogo/

```bash
cargo test --locked --test dot_tesoura
cargo test --locked --features visual-ovelha-astra --lib -- velo:: sheep ovelha --nocapture
cargo test --locked --features visual-ovelha-astra --lib velo_offscreen -- --ignored --nocapture
```

A integração dot_tesoura passou nos 8 testes, incluindo corantes, coleta, recrescimento e cruzamento. A seleção de biblioteca passou em 8 testes, com 3 ignorados por padrão. Os três novos verificam LOD e partes, restauração das 16 cores nos dois estados de tosquia com envio às instâncias, escala de cabeça e diagonais da marcha. O teste de cor cria registros de animais, sem forçar mudanças na distribuição de spawn natural. A suíte inteira não foi executada.

Rodei separadamente o teste gráfico e a cena descartável de ovelhas. A cena preparada com três adultas e os 16 corantes passou por tingimento, tosquia, coleta, portão, cruzamento, nascimento do cordeiro laranja e duas reaberturas. O teste de cena dos outros alimentos ficou ignorado.

Com `main-consolidada` e os mesmos filtros, 8 passaram, zero falhas e 2 ignorados. As seleções se sobrepõem.

## Desempenho

| Ovelhas | Anterior médio | Anterior 1% low | Velo médio | Velo 1% low |
|---:|---:|---:|---:|---:|
| 1 | 877,77 | 205,59 | 471,43 | 96,31 |
| 10 | 379,76 | 194,62 | 47,45 | 7,27 |
| 50 | 83,07 | 6,49 | 16,80 | 4,41 |

Todos os valores em FPS. Vulkan por software em CPU Linux, llvmpipe Mesa 25.0.7, perfil de teste, 768 × 480. Terreno opaco do chunk normal na origem, seed 20261212, câmera fixa a 13 blocos do centro, mesmas posições, movimentos e cores nas duas versões. Medição fora da tela com espera pela GPU a cada quadro. Após uma rodada de aquecimento de cada versão, descartei mais 10 quadros e medi 100 por versão. O 1% low corresponde ao inverso do tempo do pior quadro dessa amostra curta.

Houve regressão nos três tamanhos de rebanho, especialmente com 10 e 50 ovelhas próximas. A fusão de faces, a omissão do corpo coberto, a reutilização de buffers, os lotes por parte e o descarte lateral no jogo reduzem trabalho. A geometria próxima ainda custa mais que o visual anterior. O ensaio isola a cena, sem a simulação completa, HUD e carregamento contínuo do mundo. Faltam a medição em jogo normal na GTX 1650, a validação dos 180 FPS e a aprovação visual do David.

![Velo em pé, pastando, tosquiada, cordeiro e arco-íris](docs/velo.jpg)
