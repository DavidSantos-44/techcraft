# Relight: diagnóstico de agenda/residência no provider de nascentes

Ramo independente da triagem, base d6c6250 (provider fixture verde,
sem guarda antecipada). Nenhum solver novo, nenhum ajuste do orçamento
real do jogo, nenhum novo modelo de luz. O caminho de admissão original
continua chamando `process_light` wall-clock e comparando integralmente
a luz, histórico, footprint, blocos, metadados e corrente. Este
experimento não é autorização de promoção da triagem.

## Evidência que motivou

Triagem 7c456503: Windows Veto Light na referência seed7, sexta chegada
(save frio inverso), witness `(159,173,-17)` no Y interno. Diagnóstico
local 7adbf495: escolha de boca idêntica em todos seis tiles de
referência, inclusive seed7 21 writes/mesmo SpringProof; repetição
local completa encontrou o **mesmo** witness em ambos original e
triagem, fresh reverse e reopen normal reverse. Piloto seed0 e par0/-1
idênticos. A seleção não explica por si o veto; relight/streaming é
bloqueio separado. Não desativar o veto nem escolher execução favorável.

## Critério de pronto

Seed7 par canônico `(2,0)`/`(3,0)`, mesmo terreno, 169 chunks, 2 fontes
internas `(184,30,59)` e `(217,29,61)`, 21 writes. Três cenários:

1. Spring: proposta de verdade, baseline terreno natural, candidato
   save com chunks editados, footprint 21.
2. ArchivedNatural: **zero writes**, mesmos IDs/metadados/luz original,
   apenas flags edited nos mesmos chunks da proposta para o codec
   carregar antecipadamente os volumes. Controle de residência fria,
   não uma fonte artificial.
3. IdenticalArchived: ambos braços iguais com os mesmos chunks naturais
   arquivados. Zero writes e mesmo conteúdo/residência. Se divergir,
   comparar agenda/ordem antes de culpar nascente.

Sete agendas por cenário: wall (real do jogo), unidades por tick 1x1,
2x2, 4x4, 8x8, 1x4, 4x1. As unidades são diagnósticas, usam a função
existente `process_light_units_for_mesh`, não substituem a cadência do
jogo nem a prova original. Cada cenário em save frio forward e reverse;
Spring também fresh reverse; três repetições fixas wall cold reverse
por cenário, sem rerodar até passar. Total 55 casos. Mesmo horizonte
1.200 ticks após a última chegada, quiescência e todos os vetos originais;
registrar outros vetos se houver, não converter em Light nem ignorar.

Por caso: decisão, ticks, pico/backlog final de ambas filas, quantidade
de ticks com diferença de backlog/drenagem líquida (não contador de
unidades executadas, pois invalidar revisão pode devolver trabalho),
células/canais de superfície diferentes, primeiro testemunho canônico
com IDs e valores sky/block, tempo release. Quando há diferença,
recomputar ambas em **cópias descartáveis** com `relight_positions` sobre
o recorte inteiro e medir diferença restante. Esse cálculo diagnóstico
não altera os mundos testados, não remove o veto e nunca rende aceitação.

O gate deve executar os 55 casos e reportar todas as classes de resultado.
Um CI verde aqui significa matriz completa, **não equivalência nem
correção**. A decisão de solução depende dos controles. Se a diferença
persistir mesmo após recomputação canônica, investigar estado de luz e
IDs; se sumir, investigar convergência/ordem/residência. Se ocorrer antes
mesmo de nova fonte, não pode ser imputada só ao solver de nascente.
Repetir também o piloto seed0 93 writes/6 provas pelo caminho histórico e
compilar núcleo sem feature.

Limite: prova mantém 169 chunks por braço, até 2 mundos diagnósticos
adicionais apenas se houver diferença, um caso por vez. Não é teste FPS
Acer. Nenhum save pessoal, mundo vivo, main, Geral13, orçamento/shader
do jogo ou algoritmo de luz alterado.
