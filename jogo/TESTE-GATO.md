# Felpa • Gato visual

Base `c1a911cecaddf2100b9d3c090b7474e89445091d` da main. Branch `astra/gato-visual`. Draft para revisão visual.

![Frente, passo, sentado, perfil, sono e caça](docs/felpa.jpg)

O renderer usa 17 partes, traseiras articuladas, rabo ligado ponta a ponta, coleira em camada com sino e 16 tinturas. A pintura procedural usa as referências de cor do pacote do David e dispensa arquivos externos. O shader escolhe a pelagem por instância em lotes por parte e LOD. O gato preto existente da cabana usa o visual na configuração consolidada. A arena de gatos e a galeria usam o mesmo renderer.

## Galeria e persistência

Com o jogo fechado, copie `jogo/qa/felpa/astra-gatos` para `mundos/astra-gatos` na instalação desta branch com `main-consolidada`. Preserve uma cópia se o destino já existir. Abra **Astra Gatos**. O nome da pasta e a seed 20261227 identificam a galeria. Da fileira mais distante para a mais próxima, da esquerda para a direita, o mapa de IDs de pelagem é

| 1ª coluna | 2ª | 3ª | 4ª |
|---|---|---|---|
| 0 Laranja listrado | 1 Preto | 2 Branco | 3 Tricolor |
| 4 Siamês | 5 Cinza listrado | 6 Frajola | 7 Vermelho listrado |
| 8 Persa creme | 9 Ragdoll | 10 Jellie | 0 Laranja filhote |

![Onze pelagens e filhote](docs/felpa-pelagens.jpg)

1. Observe as orelhas, canelas e curva do rabo sentado. Confira a respiração durante o sono, o passo e o bote.
2. Mire perto da base de cada gato. Use mão vazia para alternar a ordem de sentar, corantes dos slots internos 1–16 para tingir e peixe do 17 para domesticar o Jellie.
3. Salve, volte ao título e reabra. Confira a nova cor, a ordem e a domesticação. Os marcadores sob o piso registram os estados da galeria no formato DVXL existente.

## Geometria

| Grade | Base com coleira | Sono |
|---|---:|---:|
| 1/32 | 7.276 | 7.088 |
| 1/16 | 1.160 | 1.092 |
| 1/8 | 496 | 454 |

Primeira seleção em 6,5 e 9,5 blocos. Ao afastar, troca em 7 e 10. Ao aproximar, abaixo de 9 e 6. A referência indica 8.616 e 8.148 triângulos no perto. O JSON fornece poses e paletas sem a lista bruta de voxels. A escultura procedural e a fusão de faces geraram contagens menores. O filhote usa 0,52 e fator relativo de 1,24 na cabeça e orelhas, escolhido para a proporção infantil.

## Desempenho

Vulkan llvmpipe em CPU, 768×480, terreno seed 20261212, câmera a 23 blocos, LOD distante. Teste fora da tela com animação, envio, desenho e sincronização, 10 quadros de aquecimento e 20 medidos por rodada. Cada célula mostra FPS / ms médios.

| Gatos | Rodada 1 | Rodada 2 | Rodada 3 | Mediana |
|---:|---:|---:|---:|---:|
| 1 | 198,10 / 5,048 | 226,84 / 4,408 | 165,82 / 6,031 | 198,10 / 5,048 |
| 10 | 112,70 / 8,873 | 59,30 / 16,865 | 132,97 / 7,521 | 112,70 / 8,873 |
| 50 | 56,58 / 17,674 | 30,61 / 32,669 | 47,18 / 21,194 | 47,18 / 21,194 |

Pior quadro com 50 gatos em 74,464 ms. A mediana ficou abaixo de 180 FPS com 10 e 50. Faltam medições na GTX 1650 com simulação completa e LOD próximo.

## Limites e testes

A galeria demonstra sono, caça e bote com atores em posições fixas. A interação usa a posição de origem. Não houve ampliação da IA, distribuição natural das 11 pelagens ou mudança global de save. Ronronar apenas visual. Atrasos de orelhas e cauda por fase. A aprovação visual continua pendente.

Com `render,qa-cat-arena`, filtro `felpa cat_` na biblioteca, 39 passaram, 0 falharam, 2 ignorados. Benchmark ignorado por padrão executado separadamente. Verificados geometria, juntas, LOD e recarga dos 12 registros. Em cópia da galeria, o teste abriu pelo fluxo do jogo, alterou cor e ordem, domesticou o Jellie, salvou, voltou ao título e reabriu.

Na configuração final `cargo test --locked --no-default-features --features main-consolidada --lib -- felpa cat_ --nocapture`, 44 passaram, 0 falharam, 1 ignorado por exigir pacote descartável e JAR sintético. Inclui o gato natural da cabana e a galeria. Os dois recortes se sobrepõem. A suíte completa não foi executada.
