# Interação em fronteira Pending/Veto (somente QA)

O provider de nascentes não deve fabricar terreno de fallback. O
World legado aceita set_block num chunk ausente e cria Chunk vazio
editado; portanto um clique de placement atravessando a fronteira
Pending poderia fabricar residente que posteriormente impediria o
Ready certificado. O guard de input se aplica exclusivamente se a
feature experimental de nascentes tem lane instalada no Overworld.
Antecede transação de inventário: alvo ausente não é ar editável.
Para cama/porta verifica também segunda célula; merge em laje residente
continua permitido. Balde, liberação de cod e shulker têm check
explícito antes da transação (balde já tinha guarda core de residência).

O App de prova usa lane e planejamento reais com geometria sintética
descartável, não certificação de terreno: uma região residente,
outra Pending e outra Veto. Mira/clique reais reproduzem criação de
chunk vazio no controle legado sem lane, que fica intacto. Na sessão
QA recusa bloco, cama, balde, cama pé residente/cabeça Pending e
bloco no Veto, sem consumir, criar chunk, alterar residente ou drop.
Três ações em residentes funcionam e a mesma ação recusada funciona
após publicação e chegada Ready. Controles de mira, agachar, balde e
transporte permanecem.

Não é uma política global de edição nem solução de todos acessos
síncronos de mecânicas/portal, teleporte, save legado ou criação de
mundo. Esses caminhos ainda precisam de resolver certificado antes
de qualquer ativação comum. Sem mudança em água, solver, main,
atualizador ou mundo pessoal.
