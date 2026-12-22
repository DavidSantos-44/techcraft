# Dispensador de farinha (QA isolada)

Referência funcional: [Minecraft: Block of the Week — Dropper](https://www.minecraft.net/en-us/article/block-week--dropper), e [Java 1.21.1 BoneMealItem](https://maven.fabricmc.net/docs/yarn-1.21.1%2Bbuild.3/net/minecraft/item/BoneMealItem.html). O dispensador usa a farinha no alvo frontal; o ejetor continua tratando-a como um item. Não há cópia de código/arte de terceiros.

Esta fatia reaproveita a aplicação já existente para trigo, cenoura, batata, beterraba, caules e mudas suportadas. A taxa e estágios existentes não são modificados; gramado, vegetação subaquática e funções ausentes não são implementadas aqui. Alvo inválido/maduro não consome nem ejeta. Muda válida que não cresce consome. Pulso de 4 ticks mantém contrato existente, inclusive save durante atraso. Nenhum ID, formato ou atlas novo. O jogador Criativo não torna infinito o estoque da máquina.

Gate Windows: App real com atraso e duas reaberturas, controles direcionais/maduro/bloqueado, ejetor sem adubar; árvore compara todos os blocos e iluminação de 2.300 células contra a rotina aprovada do jogador com mesma semente. Regressões da farinha e árvores já existentes. Sem prévia pública ou pacote.
