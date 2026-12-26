# Malha · Vaca e coguvacas

Branch `astra/vaca-visual` baseada no HEAD de `main` no início do trabalho, `12f2ee9defb3e89b49f7d6f904ba24a2b62c0551`. O recurso `visual-vaca-astra` faz parte de `main-consolidada`. A integração se limita ao registro, preparo e desenho dos bovinos e aos eventos de morte e troca de mundo. O código de ordenha, tosquia, inventário, save, IA, sons e geração permanece na base.

## Como conferir no Windows

Extraia o ZIP em uma pasta nova, execute `INICIAR.cmd` e escolha Jogar.

1. **Astra Malha** é uma galeria criativa sem colisão. A primeira fileira mostra a vaca, as duas coguvacas e o bezerro. Na segunda, observe os cogumelos durante o pasto e as pernas em marcha. Circule e confira chifres, olhos, focinho, úbere e cauda. Afaste-se além de 24 e de 48 blocos.
2. **QA vacas e leite** usa os animais do jogo. Confira a ordenha da adulta com o balde e a ausência de úbere no bezerro.
3. **QA coguvacas e ensopado** traz tigelas, baldes, tesoura e trigo nos quatro primeiros espaços. Use a tigela antes de tosquiar. A conversão em vaca comum deve retirar os cogumelos e mudar a pelagem. Reabra o mundo para conferir a persistência.

![Variantes](docs/malha-variantes.jpg)
![Frente, lado, três quartos, pasto, caminhada e coguvaca pastando](docs/malha-poses.jpg)

## Identificadores e articulações

| ID do jogo | ID visual | Nome |
|---|---|---|
| Cow | 0 | Vaca |
| MooshroomRed | 1 | Coguvaca vermelha |
| MooshroomBrown | 2 | Coguvaca marrom |
| is_juvenile() | baby | Bezerro |

O JSON tem 15 peças nomeadas. Para chegar às 16 solicitadas, a mandíbula recebeu um pivô próprio para mastigar. Os grupos 0 a 2 são corpo, cabeça e focinho. Os grupos 3 a 6 são orelhas e chifres, 7 é o úbere, 8 é a cauda e 9 a 12 são as pernas. Os grupos 13 e 14 são os cogumelos do dorso e da cabeça. A mandíbula ocupa o grupo 15. O bezerro usa as escalas por parte do JSON, sem úbere. A marcha é acelerada e não há salto simulado.

O estado Graze aciona o pasto. Focinho, mandíbula, orelhas, chifres e cogumelo da cabeça herdam a rotação da cabeça. A fase de marcha move as diagonais opostas, com atraso nas orelhas, oscilação do úbere e balanço do corpo. A cabeça acompanha o jogador próximo até 24 graus na horizontal. A queda lateral usa a última pose próxima disponível e não simula colisão em terreno irregular.

## Triângulos por modelo

O atlas é o arquivo fornecido. O JSON contém poses e contagens sem a ocupação individual dos voxels. A escultura foi reconstruída pelas referências e difere em detalhe. O pedido informa 15.364 triângulos para a vaca e 19.458 para a coguvaca. O JSON registra 20.188 para a soma de todas as peças. As duas coguvacas compartilham a geometria e variam por paleta.

| Modelo | 1/32 | 1/16 | 1/8 |
|---|---:|---:|---:|
| Vaca | 13106 | 1052 | 564 |
| Coguvaca vermelha ou marrom | 15502 | 1684 | 798 |
| Bezerro | 12522 | 986 | 536 |

As grades mudam de 1/32 para 1/16 a 24 blocos e para 1/8 acima de 48. A inicialização agrega células de 2 e 4 por eixo preservando ocupação, mescla faces por cor e prepara os buffers compartilhados. O limite é de 256 instâncias por nível de detalhe. Acima dele, o jogo usa o desenho anterior para o excedente.

## Reprodução a partir de jogo/

Os exemplos precisam de pastas novas. A medição usa Vulkan e a configuração isolada.

```sh
cargo test --locked --test dot_leite --test dot_mooshroom --test dot_vaca
export ASTRA_STAGE="$(mktemp -d)/Malha"
export TECHCRAFT_TEST_STATION_ROOM="$(mktemp -d)/Estacoes"
cargo run --locked --profile test --example astra_vaca -- "$ASTRA_STAGE"
cargo run --locked --profile test --example dot_qa_vaca -- "$(mktemp -d)/Vacas"
cargo run --locked --profile test --example dot_qa_coguvaca -- "$(mktemp -d)/Coguvacas"
cargo run --locked --profile test --example dot_qa_estacoes -- "$TECHCRAFT_TEST_STATION_ROOM"
for feature in visual-vaca-astra main-consolidada
do
    cargo test --locked --features "$feature" --lib -- render::malha:: cow vaca mooshroom bovine leite milk --nocapture --test-threads=1
    cargo test --locked --features "$feature" --lib comida_contaminada_no_app -- --ignored --nocapture
done
cargo test --locked --features visual-vaca-astra --lib malha_offscreen -- --ignored --nocapture
```

## Desempenho medido

Vulkan via llvmpipe, Mesa 25.0.7, LLVM 19.1.7, CPU Linux. Perfil de teste sem otimizações, 768 × 480, câmera frontal fixa sobre uma plataforma. O teste abre Astra Malha e posiciona bovinos adultos em sequência cíclica (vaca, coguvaca vermelha e marrom) em filas, com o mesmo ciclo de marcha. A referência chama o desenho antigo de caixas. Malha inclui a atualização das poses e das instâncias. As duas versões usam a mesma câmera e o mesmo piso em cada distância.

Cada célula mostra **FPS (ms por quadro)**. Mediana de três lotes de 16 quadros após descartar o primeiro lote de cada versão, alternando anterior e nova. Inclui preparação, envio e espera da GPU virtual. A cena isola o desenho dos bovinos e do piso, sem HUD, streaming ou simulação completa. A rota oficial em Bonito na GTX 1650 e a meta de 180 FPS continuam sem validação.

| Bovinos | Distância | Anterior | Malha |
|---:|---:|---:|---:|
| 1 | 13 | 398,1 (2,51) | 229,1 (4,36) |
| 1 | 36 | 1358,3 (0,74) | 1116,4 (0,90) |
| 1 | 56 | 1547,0 (0,65) | 1352,4 (0,74) |
| 10 | 13 | 231,0 (4,33) | 51,2 (19,51) |
| 10 | 36 | 675,4 (1,48) | 537,1 (1,86) |
| 10 | 56 | 625,9 (1,60) | 640,5 (1,56) |
| 50 | 13 | 99,8 (10,02) | 17,0 (58,70) |
| 50 | 36 | 181,5 (5,51) | 101,9 (9,82) |
| 50 | 56 | 210,4 (4,75) | 235,8 (4,24) |

Com 50 bovinos a 13 blocos, o tempo por quadro subiu de 10,02 para 58,70 ms. A 56 blocos caiu de 4,75 para 4,24 ms. O desempenho de perto é o principal risco para avaliação na GTX 1650.

## Validação

| Recorte | Passaram | Falharam | Ignorados por padrão |
|---|---:|---:|---:|
| Biblioteca isolada | 22 | 0 | 2 |
| Biblioteca consolidada | 23 | 0 | 1 |
| Integração dot_leite, dot_mooshroom e dot_vaca | 11 | 0 | 0 |

Os recortes de biblioteca se sobrepõem. Os filtros também incluem correspondências parciais como ativacao. Quatro testes novos cobrem LOD, articulações durante o pasto, marcha e troca de camadas. Os ignorados foram executados separadamente e passaram. A sala de estações foi verificada nas duas configurações e o teste gráfico na isolada. O teste de coguvacas do projeto confirmou ordenha, tigela, tosquia e duas reaberturas do save.

A suíte completa não foi executada. A compilação cruzada Win64 passou e o ZIP foi verificado com o executável e os três mundos. A execução em Windows, a medição na GPU do David e a aprovação visual continuam pendentes.
