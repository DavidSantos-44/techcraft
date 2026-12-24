# Garrafa de mel — consumo sem perda de vidro

Já existia item 723, pilha 16, nutrição 6/1,2, gole de 2 s,
remoção somente de veneno, retorno de vidro. Foods.HONEY_BOTTLE
da referência local anterior confirma a nutrição e saturação.
A duração de 2 s é a regra do jogo existente. Corrige duas
falhas verificáveis: rota genérica EatingUse (atalho R) permitia
comer mel sem retornar a garrafa/curar veneno; 40 subtrações
de 0,05 em f32 produziam resto positivo 0,782 µs, concluindo
no tick 41 em vez de 40. Mel é exclusivo da rota do gole,
com tolerância 1 µs apenas nesse item. Nenhuma outra bebida
muda de cadência.

Prova App: soltar interrompe sem consumir, tick39 ainda íntegro,
tick40 consome, fome +6 e saturação +1,2, apaga só veneno,
stack2 e 36/36 slots ocupados devolvem uma garrafa dropada,
último mel retorna vidro na mesma vaga mesmo com fome cheia.
Salva e reabre ambos os recipientes, criativo não duplica.
Regressão de abelhas/colheita e comida comum. Sem nova geração,
atlas, save ou aquisição; fonte de mel existente preservada.
