# Funil comum — endpoints verticais de forno

Referência oficial [Hopper, Minecraft.net](https://www.minecraft.net/en-us/article/hopper):
entrada por cima, resultado por baixo, combustível pela lateral;
[API Yarn 1.21.1 build 3 — AbstractFurnaceBlockEntity](https://maven.fabricmc.net/docs/yarn-1.21.1%2Bbuild.3/net/minecraft/block/entity/AbstractFurnaceBlockEntity.html):
slots de topo, fundo e lateral separados, API de extração por face.
A página oficial [Bucket](https://www.minecraft.net/ja-jp/article/taking-inventory-bucket)
registra o uso de lava como combustível e a coleta de água da esponja
em balde no forno. O acesso ao bytecode oficial não estava disponível
neste ambiente; a regra detalhada dos baldes/ordem de slots ainda exige
conferência independente da referência Java local.

Porta o scheduler nativo de 5 slots para funis verticais próximos
de fornalhas/defumadores, sem IDs ou formato de save adicionais. O
funil superior insere somente no slot de entrada mesmo se o item não
tiver receita; não usa o heurístico antigo que redirecionava carvão
para combustível. O funil inferior tenta primeiro a saída, depois
balde vazio ou de água no slot de combustível, nunca combustível
normal ou balde de lava. O XP do forno continua guardado para retirada
manual, sem entrega extra ao jogador durante automação. Não inventa
um forno onde não existe bloco real; abre estado vazio apenas quando
uma primeira transferência é efetivamente feita. Protege transações
com destino cheio/incompatível, energia redstone e cooldown nativo.

Provas locais: matriz de slots e inventário cheio, inserção em forno
não aberto, fluxo real App seed 73 com dois minérios, dois lingotes,
balde devolvido e XP retido, dois reopens; ordem dos cinco slots
conservada. Feature isolada `qa-common-hopper-furnace`, não ativada
em `main-consolidada`. A porta lateral/orientação do funil, coleta
no chão, alto-forno, timing integral Vanilla e todos os demais
recipientes ainda requerem trabalho.

## Núcleo lateral (ainda sem colocação ou renderização)
A feature `qa-common-hopper-facing` adiciona o contrato de direção
explícita: lado oposto à face clicada; ambas as faces verticais resultam
em saída para baixo. O núcleo transfere para a face indicada, tira
sempre de cima, combustível somente pela lateral do forno, aceita um
balde vazio quando a vaga de combustível está vazia e não alimenta a
compoteira por um lado. Os quatro casos são testados inclusive nas
bordas de chunks, com um baú abaixo como controle. As chamadas reais da
App permanecem para baixo até a variante de bloco, save e geometria
serem certificadas. Nenhuma afirmação de orientação jogável neste passo.
