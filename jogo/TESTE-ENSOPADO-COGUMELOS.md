# Ensopado de cogumelos — fechamento QA

O item existente 625 já tem receita sem forma de um cogumelo marrom,
um vermelho e uma tigela; pilha 1, fome 6, saturação 7,2, tigela
devolvida no mesmo slot após 32 ticks, sem alteração de ID, save,
mundo ou atlas. A auditoria local de referência já realizada para
Java 1.21.1 contém o campo Foods.MUSHROOM_STEW e helper de nutrição
6, modificador de saturação 0,6 e componente de resto. A receita
do jogador pode ser comparada sem distribuir nem baixar dados:

`TECHCRAFT_TEST_STEW_JAVA=<jar local> cargo test --locked --test dot_cogumelos mushroom_stew_real_local_recipe_1211 -- --ignored`.

Prova do App: todas as 24 permutações do 2×2, rejeição de cogumelos
iguais, craft com inventário cheio recusado, fome cheia recusada,
consumo no tick final, devolução exata da tigela e duas reaberturas
na versão original de save. A única mudança de runtime é mapear
sprite plano do drop de tigela e ensopado para arte da instalação
local, completando atlas, hotbar, inventário, criativo e drop.

## Ensopado suspeito: ainda não habilitado

A referência já auditada comprova o alimento-base Foods.SUSPICIOUS_STEW
com o mesmo helper de nutrição 6, mas não comprova os componentes de
efeito das flores individuais e duração Java 1.21.1. Esse conteúdo não
está nos dados locais disponíveis nesta bancada. A consulta adicional
externa não foi autorizada; sem download e sem inventar efeitos. O
motor ainda não representa Saturation/Blindness como efeitos e precisa
de prova de representação, persistência, crafting e consumo sem
perda/duplicação. ITEM795/V101 ficam reservados, não foram adicionados,
e nenhuma receita falsa é exposta. Não há mudança de geração comum.
