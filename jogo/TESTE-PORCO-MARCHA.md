# Marcha · Porco

Branch `astra/porco-visual` baseada no HEAD de `main` no início desta frente, `12f2ee9defb3e89b49f7d6f904ba24a2b62c0551`. O recurso `visual-porco-astra` entra em `main-consolidada`. O registro usa o desenho por instâncias do projeto e conserva o caminho anterior como reserva.

## Conferência no Windows

Extraia o ZIP inteiro em uma pasta nova e execute `INICIAR.cmd`. Escolha Jogar.

1. **Astra Marcha** é uma galeria criativa. A primeira fileira exibe o porco comum fuçando, o selado, o leitão e o enlameado. Circule para conferir a espiral da cauda, as orelhas e a fivela.
2. A segunda fileira combina sela e lama e mostra a marcha no lugar. As figuras da galeria são demonstrações sem colisão. Afaste-se até passar de 24 e 48 blocos.
3. **QA montaria de porco** é a cena de sobrevivência já existente. Use a sela do primeiro espaço, monte e selecione a cenoura no palito do segundo. Desmonte, salve e reabra para conferir a sela. Para restaurar os mundos, extraia o ZIP em outra pasta.

![Variantes](docs/marcha-variantes.jpg)
![Frente, lado, três quartos, fuçar, marcha e sela](docs/marcha-poses.jpg)

## Identificadores

| ID interno | Exibição |
|---|---|
| MobKind::Pig | Porco |
| pig_saddled() | Porco selado |
| is_juvenile() | Leitão |
| mud | Porco enlameado |
| saddle + mud | Porco selado e enlameado |

Os grupos 0 a 5 são corpo, cabeça, focinho, orelhas esquerda e direita e rabo. Os grupos 6 a 9 são as pernas dianteiras e traseiras em pares esquerda/direita. O grupo 10 é a sela e os grupos 11 e 12 são torrões no corpo e na cabeça. O leitão usa escalas 0,55 no corpo, 0,85 na cabeça, 0,80 no focinho e nas orelhas, 0,60 na cauda e 0,50 nas pernas.

O estado Graze ativa os empurrões do focinho. A fase de marcha do jogo comanda os pares diagonais e o atraso das orelhas. A cabeça acompanha o jogador próximo dentro de 24 graus na horizontal. O material de dano e a queda lateral usam sinais de combate existentes. A lama é local e aparece sobre o bloco MUD, sem persistência ao sair dele. Não há alterações na IA, na montaria, no inventário, no formato do save ou nos demais mobs.

## Triângulos por modelo

O JSON do David traz contagens, poses e pivôs, sem a ocupação de cada voxel. A geometria foi reconstruída pelas referências do pacote e usa o atlas enviado. A referência tem 10.052 triângulos no comum e 15.530 no conjunto. Há diferenças de detalhe. A malha combina faces por cor e agrega células de 2 e 4 por eixo nos níveis mais distantes. Perto fica abaixo de 24 blocos, médio entre 24 e 48 inclusive, longe acima de 48. Cada nível usa buffers compartilhados preparados na inicialização, com até 256 instâncias por grupo.

| Modelo | 1/32 | 1/16 | 1/8 |
|---|---:|---:|---:|
| Comum e leitão | 9002 | 552 | 362 |
| Selado | 10346 | 754 | 490 |
| Enlameado | 11620 | 1560 | 840 |
| Selado e enlameado | 12964 | 1762 | 968 |

## Como reproduzir em jogo/

O teste de montaria precisa de uma cópia descartável do mundo. Os comandos criam duas pastas independentes. O teste gráfico requer Vulkan.

```sh
cargo test --locked --test dot_porco_montaria
cargo test --locked --features main-consolidada --lib -- render::marcha:: pig porco --nocapture --test-threads=1
export ASTRA_STAGE="$(mktemp -d)/Marcha"
export TECHCRAFT_TEST_GENERAL_PIG_ROOT="$(mktemp -d)/Montaria"
cargo run --locked --profile test --example astra_porco -- "$ASTRA_STAGE"
cargo run --locked --profile test --example dot_qa_porco_montaria -- "$TECHCRAFT_TEST_GENERAL_PIG_ROOT"
cargo test --locked --features visual-porco-astra --lib -- render::marcha:: pig porco --nocapture --test-threads=1
cargo test --locked --features visual-porco-astra --lib pig_ride_prepared_app -- --ignored --nocapture
cargo test --locked --features visual-porco-astra --lib marcha_offscreen -- --ignored --nocapture
```

## Desempenho medido

Vulkan via llvmpipe, Mesa 25.0.7, LLVM 19.1.7, CPU Linux. Perfil de teste sem otimizações, 768 × 480, câmera frontal fixa sobre uma plataforma. O teste abre Astra Marcha e posiciona porcos adultos comuns em filas, com o mesmo ciclo de marcha. A referência chama o desenho antigo de caixas. Marcha inclui a atualização das poses e das instâncias. As duas versões usam a mesma câmera e o mesmo piso em cada distância.

Cada célula mostra **FPS (ms por quadro)**. Mediana de três lotes de 16 quadros após descartar o primeiro lote de cada versão, alternando anterior e nova. Inclui preparação, envio e espera da GPU virtual. A cena isola o desenho dos porcos e do piso, sem HUD, streaming ou simulação completa. A rota oficial em Bonito na GTX 1650 e a meta de 180 FPS continuam sem validação.

| Porcos | Distância | Anterior | Marcha |
|---:|---:|---:|---:|
| 1 | 13 | 307,7 (3,25) | 270,9 (3,69) |
| 1 | 36 | 1413,6 (0,71) | 1308,9 (0,76) |
| 1 | 56 | 1410,4 (0,71) | 1260,1 (0,79) |
| 10 | 13 | 275,3 (3,63) | 88,5 (11,31) |
| 10 | 36 | 785,7 (1,27) | 762,0 (1,31) |
| 10 | 56 | 767,5 (1,30) | 964,7 (1,04) |
| 50 | 13 | 123,0 (8,13) | 25,2 (39,62) |
| 50 | 36 | 256,3 (3,90) | 245,3 (4,08) |
| 50 | 56 | 272,5 (3,67) | 386,6 (2,59) |

Com 50 porcos a 13 blocos, o custo subiu de 8,13 para 39,62 ms por quadro. A 56 blocos caiu de 3,67 para 2,59 ms. A regressão de perto é o principal risco a conferir na placa do David.

## Testes e limites

| Recorte | Passaram | Falharam | Ignorados por padrão |
|---|---:|---:|---:|
| Biblioteca isolada | 8 | 0 | 2 |
| Biblioteca consolidada | 8 | 0 | 1 |
| dot_porco_montaria | 1 | 0 | 0 |

Os recortes se sobrepõem. Incluem três testes novos de geometria e LOD, cascos e focinho, camadas e queda. O teste gráfico passou separadamente, com dez capturas e uma medição. O teste de montaria preparado passou separadamente em ambas as configurações com uma cópia nova por execução. Houve uma falha adicional de deslocamento ao repetir o teste sobre o save já alterado pela primeira execução. O teste salva junto à parede, por isso é necessário recriar a cópia a cada repetição. Nenhum teste existente foi alterado.

A suíte completa não foi executada. A compilação cruzada Win64, a conferência do executável dentro do ZIP e a leitura dos dois mundos passaram. A abertura no Windows e a avaliação visual em jogo ficam pendentes. A queda usa a última pose próxima quando disponível. Não há simulação física de contato com terrenos irregulares.
