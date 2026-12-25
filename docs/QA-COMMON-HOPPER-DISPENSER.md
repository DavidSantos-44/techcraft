# Funil nativo, ejetor e dispensador — QA isolada

A referência [Mojang — Hopper](https://www.minecraft.net/en-us/article/hopper)
confirma que ambos os blocos são endpoints do funil. O candidato
`qa-common-hopper-dispenser` liga as operações de inserção e extração
aos nove slots do inventário nativo que já pertence ao bloco.
O bico do funil determina o recipiente de saída; o de entrada continua
sempre diretamente acima, independente da direção do ejetor.
Uma transferência é uma unidade, primeira vaga/compatível em ordem
crescente. Inventário ausente/inválido não é criado por uma leitura
ou utilizado para debitar a origem. Os slots de inventário e os
prazos de pulso continuam no dono existente DPT1, o funil em HPC1.

A mesma fila de redstone do bloco recebe notificação de inventário
após transferência; observadores continuam observando estado de
bloco, e não alteração de inventário. A prova comum usa lado do
ejetor, esvaziamento de um dispensador pelo fundo (inclusive slot9),
sinal analógico, acionamento de ejetor para baú por três pulsos e
duas reaberturas nativas. Sem ativação padrão, assets ou aprovação
visual.
