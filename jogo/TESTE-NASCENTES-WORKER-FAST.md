# A/B integrado de worker QA (slices + semeadura de borda)

Integra as duas otimizações já verificadas em ramos separados. Ambas
continuam desligadas por padrão. A opção QA explícita escolhe somente
a verificação final por slices e a semeadura de borda da luz com a
mesma sequência de chamadas/pilhas. A flag é local à thread de prova
regional; o piloto inicial e mundo comum não mudam. A flag não
modifica orçamento, solver, fluxo, rios, geometria, texturas ou saves.

A/B do App real num cenário descartável do produtor:
- Mesma seed, dez provas de chegada ×169 chunks, por modo.
- P50 dos dez casos completos (inclui digest de teste), wall time de
  prova, P95 do planner/poll durante Pending, não frame GPU nem FPS.
- Igualdade de trace SHA256 de todos blocos/canais luz finais dos
  dois mundos e ticks; bytes SPR3 do App após chegada exatamente
  iguais entre A/B. Fila1, dedup24, Pending25, chegada24+1 residente
  editado, duas fontes removidas, original intacto.
- Limiar P50 de caso total pelo menos 15% menor. A contagem de
  computes de luz por wall time não é fixada pelo benchmark porque
  o orçamento existente é temporal; não se extrapola cadência de
  publicação nem FPS do Acer.
- Teste de recuperação independente usa segunda reabertura fast
  explícita no worker, descriptor recomputado e Ready50 idênticos,
  late/edited, remoção de fontes, stale, cancelamento e negativas.
  Não ativa nem altera o caminho normal de save/menu.

O custo por coorte ainda é da ordem de dezenas de segundos; o
resultado é exclusivamente QA, não solução de streaming comum.
