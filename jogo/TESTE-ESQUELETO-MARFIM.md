# Marfim · Esqueletos

Branch `astra/esqueleto-visual`, base `main` em `12f2ee9defb3e89b49f7d6f904ba24a2b62c0551` no início do trabalho. Ativação por `visual-esqueleto-astra`, incluída em `main-consolidada`.

| ID visual | ID do jogo | Exibição |
|---|---|---|
| 0 | Skeleton | Esqueleto comum |
| 1 | WitherSkeleton | Esqueleto Wither |
| 2 | Stray | Stray |
| 3 | Bogged | Bogged |

A malha é compartilhada. As 22 partes lógicas usam 25 grupos de desenho para separar capuz, musgo da cabeça e cogumelos. Cada grupo recebe transformações e cores por instância. A tosa oculta os cogumelos. Os materiais de armadura usam 0 para ausente, 1 couro, 2 ferro, 3 ouro, 4 diamante e 5 malha. A base não fornece slots de armadura nesses mobs. A galeria demonstra as camadas sem atribuir equipamento fictício aos inimigos.

O atlas de osso fornecido está embutido. O JSON contém pivôs, poses e contagens, sem a ocupação individual dos voxels. A escultura procedural reconstruída a partir dessas referências tem diferenças de detalhe. A tabela compara **quads / triângulos** por modelo em repouso, incluindo as armas e camadas de cada variante. A soma de todas as camadas inclui peças mutuamente exclusivas. O JSON informa o detalhe máximo. A grade muda de 1/32 para 1/16 aos 24 blocos e para 1/8 acima de 48. As malhas são geradas na inicialização.

| Conjunto | JSON perto | Perto | Médio | Longe |
|---|---:|---:|---:|---:|
| Corpo | 4286 / 8572 | 3175 / 6350 | 600 / 1200 | 157 / 314 |
| Comum | 4863 / 9726 | 3773 / 7546 | 693 / 1386 | 193 / 386 |
| Wither | 4435 / 8870 | 3481 / 6962 | 620 / 1240 | 163 / 326 |
| Stray | 7614 / 15228 | 6238 / 12476 | 835 / 1670 | 193 / 386 |
| Bogged | 6652 / 13304 | 5444 / 10888 | 1037 / 2074 | 193 / 386 |
| Comum mirando | 4968 / 9936 | 3939 / 7878 | 724 / 1448 | 203 / 406 |
| Comum com armadura | 7127 / 14254 | 6580 / 13160 | 798 / 1596 | 261 / 522 |
| Todas as camadas | 11921 / 23842 | 11188 / 22376 | 1335 / 2670 | 277 / 554 |

## Roteiro de cinco minutos

1. Extraia o ZIP inteiro em uma pasta nova. Abra `INICIAR.cmd`, escolha Jogar e entre em **Astra Marfim**.
2. Circule a primeira fileira e confira órbitas, costelas, aljava, espada, capuz e cogumelos. Os modelos são uma exposição sem colisão. Observe a mão e a corda durante a mira.
3. Confira os cinco materiais na segunda fileira. Afaste-se 24 e depois 49 blocos para verificar a simplificação.
4. Entre em **Marfim Arena**. Saia da cobertura e volte para trás da parede. Compare a soltura da flecha com a tentativa bloqueada.
5. Atinja o Stray e observe o flash e a desmontagem. Para reiniciar, extraia o ZIP em outra pasta.

A animação usa o estado de perseguição, a posição da câmera e os tempos de ataque já disponíveis. A mira é uma aproximação visual e pode começar com o alvo obstruído. O recuo depende do intervalo de disparo efetivo. Há espaço para 256 instâncias por nível e 16 mortes simultâneas. O desenho anterior cobre o excesso de instâncias. IA, projéteis, drops, spawn e formato do save permanecem na base.

![Poses](docs/marfim-poses.jpg)
![Variantes](docs/marfim-variantes.jpg)

## Reprodução a partir de jogo/

Use uma pasta de teste nova para os mundos. O teste gráfico exige um adaptador Vulkan e roda separadamente.

```sh
cargo test --locked --test dot_esqueleto --test astra_esqueleto
cargo test --locked --features main-consolidada --lib -- render::marfim:: skeleton stray bogged esqueleto --test-threads=1
export ASTRA_STAGE="$(mktemp -d)"
cargo run --locked --profile test --example astra_esqueleto -- "$ASTRA_STAGE"
cargo test --locked --features visual-esqueleto-astra --lib marfim_offscreen -- --ignored --nocapture
```

## Desempenho medido

Vulkan via llvmpipe, Mesa 25.0.7, LLVM 19.1.7, CPU Linux. Perfil de teste sem otimizações, 768 × 480, câmera frontal fixa sobre uma plataforma. O teste abre Astra Marfim e posiciona os modelos em filas, repetindo comum, Wither, Stray e Bogged. Com um modelo aparece somente o comum. A referência chama o desenho antigo de caixas. Marfim inclui a atualização das poses e das instâncias. As duas versões usam a mesma câmera e o mesmo piso em cada distância.

Cada célula mostra **FPS (ms por quadro)**. Mediana de três lotes de 16 quadros após descartar o primeiro lote de cada versão, alternando anterior e nova. Inclui preparação, envio e espera da GPU virtual. A cena isola o desenho dos esqueletos e do piso, sem HUD, streaming ou simulação completa. A rota oficial em Bonito na GTX 1650 e a meta de 180 FPS continuam sem validação.

| Esqueletos | Distância | Anterior | Marfim |
|---:|---:|---:|---:|
| 1 | 13 | 290,7 (3,44) | 226,3 (4,42) |
| 1 | 36 | 1236,7 (0,81) | 963,5 (1,04) |
| 1 | 56 | 1233,8 (0,81) | 1019,9 (0,98) |
| 10 | 13 | 227,2 (4,40) | 65,7 (15,21) |
| 10 | 36 | 688,6 (1,45) | 392,8 (2,55) |
| 10 | 56 | 774,4 (1,29) | 790,8 (1,26) |
| 50 | 13 | 97,7 (10,24) | 18,6 (53,85) |
| 50 | 36 | 211,9 (4,72) | 86,1 (11,61) |
| 50 | 56 | 240,2 (4,16) | 327,6 (3,05) |

Com 50 esqueletos a 13 blocos, o custo subiu de 10,24 para 53,85 ms por quadro. A queda perto é o principal risco para a aprovação. A 56 blocos o custo caiu de 4,16 para 3,05 ms. Estes resultados medem o renderizador por software.

## Verificação

Passaram os 4 testes novos de renderização e 1 de integração. No recorte executado foram 12 testes da biblioteca isolada, 13 da consolidada e 6 de integração, com sobreposição entre configurações. O teste gráfico ignorado por padrão passou na execução separada e gerou dez capturas. A suíte completa não foi executada. A compilação cruzada Win64 com main-consolidada e a verificação do ZIP passaram. A execução no Windows e a aprovação das poses em jogo permanecem pendentes.
