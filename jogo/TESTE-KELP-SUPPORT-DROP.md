# Kelp — colapso e coleta física (bancada QA)

Continuação do KLP1 sem alterar esse formato/checkpoint, sem novo
BlockId/ItemId definitivo, render, App, scheduler, solver, loot ou
persistência DVXL. As regras anteriores de apoio são usadas sem novos
predicados Java inferidos. O evento é explícito do World descartável;
suporte conhecido intacto não quebra plantas, suporte desconhecido
não é tratado como se fosse ar (checkpoint recusado se inconsistente).
A perda conhecida do apoio remove a cadeia contígua e produz as
unidades reais de `DroppedItem` sem inserir diretamente no inventário.

Prova: 130 colocações manuais Survival (64+64+2 consumidas),
checkpoint/reopen, perda de apoio, 130 fontes de água preservadas.
Drops de bancada são três pilhas com tamanho real 64/64/2, origem
genérica no ponto da quebra; não é alegação de trajetória, posição
individual ou RNG exato da Java. A coleta usa somente o updater
`drops::update_drops` existente, player pos fixa na fixture, sem
alterar delay, física, colisão, correnteza, tamanho de pilha ou inventário.
Nove ticks sem coleta; depois um item cabe na pilha63, os 129 restantes
permanecem no chão; ao liberar três slots, entram exatamente 129,
nenhuma segunda coleta. Reopen de estado vegetal vazio preserva fontes;
drops/inventário não entram no KLP1. Sem game save ordinário.

A coleta real é prova da implantação atual TechCraft, não de paridade
com o atraso físico de drops do Java, nem teste visual do Acer.
