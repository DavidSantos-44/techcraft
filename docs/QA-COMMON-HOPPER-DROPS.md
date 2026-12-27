# Coleta de itens caídos pelo funil — etapa de QA

Candidato opt-in `qa-common-hopper-drops`. A referência oficial
[Mojang — Hopper](https://www.minecraft.net/en-us/article/hopper)
estabelece coleta de itens caídos de cima, inventário de cinco pilhas
e bloqueio por redstone; [Yarn 1.21.1](https://maven.fabricmc.net/docs/yarn-1.21.1+build.3/net/minecraft/block/entity/HopperBlockEntity.html)
expõe a coleta de entidades e o inventário de entrada. O limite preciso
do volume e todos os casos de sucção da Java ainda não foram
independentemente confirmados.

Nesta etapa, considera-se a interseção estrita do corpo de drop já
existente no TechCraft com a célula aberta acima do funil (ar ou água).
Não há busca através de inventários, blocos sólidos ou lava, nem prova
da cavidade interna. Índice por célula ativa, construído uma vez por
tick em ordem dos drops, evita busca de todos os drops por cada funil.
A remoção dos drops consumidos só acontece no fim do tick, após todos
os funis ativos; não há duplicata quando volumes vizinhos se cruzam.

A coleta ocorre após o empurrar/puxar normal. Cooldown e redstone
coíbem a coleta; delay do jogador não a coíbe. Uma entidade é capturada
na ordem dos slots, até a capacidade de cinco espaços. Se ficar
parcial, sua pilha é reduzida mantendo posição, velocidade, idade e
delay; o cooldown por coleta completa é oito ticks. A semântica exata
de cooldown de inserção parcial precisa de evidência Java adicional.

Um funil novo virado para baixo pode ganhar o dono nativo se os dois
endpoints atuais não forem máquinas, conduítes ou correias legadas;
não converte funil antigo isolado só por um drop passar em cima.
Cenas privadas anteriores mantêm seus donos. Persistência usa HPC1,
sem alterar o formato do registro comum de drops.

Sem ativação padrão, sem assets ou avaliação visual/Acer nesta etapa.
