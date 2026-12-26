# Alazão • cavalos do TechCraft

Extraia todo o pacote Win64 em uma pasta nova. Execute **INICIAR.cmd**, escolha **Jogar** e abra **Astra Cavalos**. O gerador usa o modo criativo e a seed 7. Extraia outra cópia para recomeçar.

## Roteiro de cinco minutos

1. Veja a primeira fileira de frente e de perfil. Da esquerda para a direita ficam branco, castanho, preto, tordilho, palomino, pinto e baio. À direita está a prévia de potro. Confira a respiração, as orelhas e a cauda. Observe o focinho quando o cavalo baixar a cabeça.
2. Caminhe até a segunda fileira. Há quatro adultos domados, com sela, freio e armaduras de couro, ferro, ouro e diamante. Agache e interaja de perto para abrir o equipamento. Retire e recoloque a sela e observe se o freio acompanha a mudança.
3. Com a mão vazia, use o botão direito em um cavalo selado. Use W/A/S/D para cavalgar. Segure e solte Espaço para saltar. Desmonte com Control em terreno livre. O piso da plataforma é limitado, então vire antes da borda.
4. Afaste-se e volte. A malha muda em 24 e acima de 48 blocos. A distância de descarte original é 64. Confira crina, marcas e estabilidade das correias. Em uma cópia descartável, teste o flash e a empinada com um golpe.
5. Salve, feche e reabra. Confira posição, pelagem, marcas, sela e armadura. O potro é visual. Se domado, passa a usar a escala de adulto.

![Galope, empinada, pasto, sete pelagens, potro e quatro armaduras](docs/alazao.jpg)

## Identidade e compatibilidade

A feature `visual-cavalo-astra` integra `main-consolidada`. A pelagem é o resto do ID por 7 na ordem acima. Os bits 12, 13 e 14 ligam meias, faixa e estrela independentemente. O save já armazena o ID, a sela e o código da armadura. O ID se mantém na recarga. A interpretação visual das cores e marcas mudou em relação ao desenho de caixas. Os códigos de armadura continuam 1 couro, 2 ferro, 3 ouro e 4 diamante. O freio segue a sela porque a base não tem um item separado.

A base não modela idade. Só o exemplar não domado de ID 0xF0A10001 usa escala 0,58. Ele preserva as regras de interação e colisão da base. Não há crescimento, criação ou potros naturais novos. A marcha segue o deslocamento real. A base só movimenta a montaria controlada. A pose de pasto é uma animação ociosa sem consumo de blocos.

## Modelo

O pacote de David forneceu o atlas, as paletas, os pivôs, as poses e os totais por parte. As formas SDF foram reconstruídas pelas proporções e pelos dois renders v2 porque o JSON não lista as células individuais. O atlas de 512 × 512 fica embutido e recebe dez níveis de filtragem. A textura repete 2,4 vezes por bloco. O agrupamento de faces respeita material e zona de marca. O equipamento usa quatro camadas instanciadas. As três malhas são geradas uma vez por dispositivo.

| Grade | Voxels com equipamento | Triângulos |
|---|---:|---:|
| 1/32 | 32.961 | 9.184 |
| 1/16 | 4.156 | 2.174 |
| 1/8 | 660 | 722 |

No galope e na empinada foram usados os ângulos absolutos das poses corrigidas. A empinada levanta o tronco em 0,29 bloco para compensar o apoio traseiro e encurta a projeção da cauda. No pasto, o pescoço gira para baixo e se alonga para manter a cabeça conectada. Os ângulos positivos absolutos do arquivo, aplicados diretamente, levantariam o focinho. Os cascos usam ajuste de comprimento das canelas durante o apoio.

## Reprodução em jogo/

Use um caminho ainda inexistente.

```sh
export ASTRA_STAGE="$PWD/alazao-teste"
cargo run --locked --example astra_cavalo -- "$ASTRA_STAGE"
cargo test --locked --test dot_cavalo --test dot_cavalo_equipamento
cargo test --locked --features main-consolidada --lib -- render::alazao:: horse cavalo render::umbra::tests --test-threads=1
cargo test --locked --features visual-cavalo-astra --lib alazao_offscreen -- --ignored --nocapture
```

Para retratos, rode o último comando com ASTRA_PORTRAIT=1 e ASTRA_RGBA apontando para cavalo-CHAVE.rgba. Cada saída é RGBA8 de 1152 × 1152. Use chaves 0 a 6 para pelagens, 7 a 10 para equipamentos, 11 para potro e gallop, rear e graze para poses.

## Desempenho medido

Vulkan via llvmpipe, Mesa 25.0.7, LLVM 19.1.7, CPU Linux. Perfil de teste sem otimizações, 768 × 480, câmera frontal fixa sobre uma plataforma. O teste abre Astra Cavalos e reorganiza os cavalos em filas. A cena usa os primeiros 1, 10 ou 50 registros da sequência cíclica dos 12 cavalos, mantendo os mesmos IDs e equipamentos nas duas versões. A referência chama o desenho antigo de caixas. Alazão inclui a atualização das poses e das instâncias. As duas versões usam a mesma câmera e o mesmo piso em cada distância.

Cada célula mostra **FPS (ms por quadro)**. Mediana de três lotes de 16 quadros após descartar o primeiro lote de cada versão, alternando anterior e nova. Inclui preparação, envio e espera da GPU virtual. A cena isola o desenho dos cavalos e do piso, sem HUD, streaming ou simulação completa. A rota oficial em Bonito na GTX 1650 e a meta de 180 FPS continuam sem validação.

| Cavalos | Distância | Anterior | Alazão |
|---:|---:|---:|---:|
| 1 | 13 | 378,2 (2,64) | 266,1 (3,76) |
| 1 | 36 | 1317,3 (0,76) | 1113,3 (0,90) |
| 1 | 56 | 1280,9 (0,78) | 1290,5 (0,77) |
| 10 | 13 | 213,1 (4,69) | 82,7 (12,09) |
| 10 | 36 | 627,2 (1,59) | 416,9 (2,40) |
| 10 | 56 | 713,6 (1,40) | 752,3 (1,33) |
| 50 | 13 | 87,6 (11,42) | 16,5 (60,53) |
| 50 | 36 | 171,3 (5,84) | 94,0 (10,64) |
| 50 | 56 | 175,3 (5,70) | 260,1 (3,84) |

O custo aumentou nos níveis próximo e médio. Com 50 cavalos a 13 blocos o quadro subiu de 11,42 para 60,53 ms. A 56 blocos caiu de 5,70 para 3,84 ms. Repetir no equipamento alvo com mesmo percurso, preset, raio, resolução, seed e população antes de aprovar.


## Integração da aprovação do dono (26/12)
David aprovou visualmente a draft 172 às 03:49 BRT. O port mantém as oito
famílias anteriores, sem substituir o motor, o save ou a frota. A
animação usa os eventos existentes de empinada, e a arte/atlas fornecido
por David é mantido. O ID especial do potro só altera a pose na bancada
`qa-alazao-foal-gallery` de seed 7 e slug `astra-cavalos`. Em mundo
ordinário não há idade inventada a partir de ID; reprodução/crescimento
é uma pendência real e a colisão não foi alterada. A prova de poses
continua exibindo os 15 exemplos, inclusive o potro demonstrativo. Não
há alteração de montaria, equipamento, dano, drop ou formato de save.
O gate exige a regressão completa dual, nove famílias GPU, End ordinário
e primeiro frame Windows. FPS de software não é a GTX 1650 do David.
