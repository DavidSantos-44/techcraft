# Observador — candidato QA v59

Objetivo: comportamento vanilla em seis orientações, sem varrer chunks por frame. O índice reverso consulta a célula editada uma vez e verifica somente as faces que realmente a observam; referência de seis consultas comparada bit a bit em 14.054 casos, sem confundir tempo CPU desta bancada com FPS. A face sensora observa edições reais de estado de bloco; após 100 ms de simulação (2 ticks), liga a saída oposta em 15 por 100 ms. Atraso e largura são medidos com passos de 50 ms, não equivalência completa do scheduler Java. Mudanças enquanto pendente ou ligado não adiam nem reiniciam. A leitura da face é independente do sinal adjacente. Um cubo na saída recebe sinal forte, inclusive vertical. Sem emitir pelos outros lados. Carregar um chunk não é editar um bloco; revalidação não cria pulsos. Uma edição que volta ao estado original antes do pulso ainda dispara.

Referências primárias:
- Mojang, [Block of the Week: Observer](https://www.minecraft.net/en-us/article/block-week-observer): orientação, observação de mudanças e pulso forte de dois ticks, Java/Bedrock diferentes.
- [Yarn 1.21.1+build.3 ObserverBlock](https://maven.fabricmc.net/docs/yarn-1.21.1%2Bbuild.3/net/minecraft/block/ObserverBlock.html): neighbor shape update separado de scheduled tick.

A observação de estados de inventário (suporte de poções, baú aberto), formas de trilho sem mudança de ID, a mecânica de pistão movendo o próprio observador e sincronização de todos os updates vanilla não foram verificadas. A leitura do JAR temporário não foi autorizada, portanto exatidão fina da prioridade/scheduler e colocação deve ser conferida em Java; não promover como paridade completa. Estado aceso de fornalha já tem evento separado; reconstruir cache ao reabrir não dispara. O simulador existente de redstone não replica todas as prioridades de Java.

## Save / registro / arte local
- IDs de bloco 634–645 (6 sentidos × 2 estados), Item 740; lacuna 614–633 reservada à frente de abelha, cópias de definição de ar só nesta branch, a integração substitui exatamente pela faixa reservada.
- v59 externo condicional, `OBT1` + `OBS1`, registros pendentes (dimensão, posição, ID esperado, microssegundos restantes); inclui quando há bloco ou item em portadores vanilla e referências persistentes de Tech (funil comum, drive, filtro, conduíte, padrões/pedidos de autocrafting). O perfil isolado de shulker/funil expandido tem envelope próprio e exige validação de item; não foi incluído nesta bancada. Sem observador ou Item740 referenciado, não cria rodapé. Prioridade estável por prazo/posição; tempo de dimensão inativa não corre. Saves anteriores recusam v59 em vez de interpretar IDs novos.
- Cinco camadas consecutivas depois de TILE_DANDELION (realocar a constante-base após abelhas na integração), `block/observer_front`, `observer_back`, `observer_back_on`, `observer_side`, `observer_top`. Modelos locais de bloco/item via 12 combinações facing/powered, sem guardar recursos. Fallback próprio só sem instalação. Marcação no criativo Redstone, loot/pick canônico e receita de pedregulho (6), redstone (2) e quartzo (1).

## Preparador isolado
`cargo run --example dot_qa_observador -- <pasta-nova>`. Caminho novo obrigatório; mundo QA observador:
1. Acione alavanca na frente do observador (X6 Y141 Z7). Verificar breve pulso da lâmpada atrás; não reacende por mera aproximação.
2. Plante/retire bloco no topo do observador vertical X11 Y143 Z7. Sinal forte alcança o bloco de apoio e lâmpada ao lado. Compare as seis orientações colocando o item no mundo.
3. Se for possível salvar durante uma mudança, reabrir não deve criar pulso sem causa nem deixar permanentemente ligado. O teste App verifica prazos nos dois estados sem depender da rapidez da mão do jogador.
