# Candidato de reconciliação local de relight interrompido

Base 7d6825 (diagnóstico verde, **não correção**): 55 casos, 47 iguais,
8 divergências de luz com agendas assimétricas em ordem inversa. Quatro
sem nascente, duas com arquivos/IDs idênticos nos dois braços; sempre uma
célula AIR (159,173,-17) local(15,15), sky0↔1, block0, filas0/0. Relight
canônico em cópia igualou 8/8. O problema independe do solver de nascente.

## Hipótese e candidato 1

Chegada síncrona pode consumir luz parcialmente publicada de um grupo
async; se uma revisão externa invalida a fase 2, o código anterior
re-enfileira apenas `job.positions`, mas os vizinhos de dependência que
mudaram sua revisão também podem ter consumido o estado intermediário.
Candidato `qa-relight-seams` (off por padrão) inclui essas dependências
residentes alteradas na mesma fila, deduplicadas e em ordem fixa. Não
reagenda ausentes ou chunks globais. **Mesmo orçamento real de parede
`LIGHT_BUDGET_MS`**, mesmo solver, mesmo número de fases, somente uma
correção local de dependência invalidada. O caminho legado permanece
quando feature off. Se o candidato não corrigir oito casos, não promover;
identificar condição que resta sem ampliar arbitrariamente cobertura.

## Critério antes da execução

- RED sem feature experimental, oito casos assimétricos dirigidos devem
  reproduzir oito Veto SurfaceLight e filas0/0. Matriz55 baseline mede
  unidades reais enfileiradas/executadas por hook QA, tempo gasto em
  funções `process_light` e chegada/relight síncrono (elapsed CPU na VM,
  não CPU clock, não FPS). Capturas diagnósticas e relight canônico
  separados desses tempos; não substituem veto.
- GREEN feature experimental, exatamente os mesmos oito e os 55 casos:
  55/55 iguais, zero Light/Other e todos backlog0/0. Nenhum relight
  canônico de cópia necessário na aceitação. Identidade de blocks e
  corrente anterior, save frio e história por tick mantidos.
- Fonte de canto com 14 adjacente: iniciar grupo orçado, publicar fase
  parcial, inserir chunk diagonal, remover fonte, drenar unidade a
  unidade, 14→0 sem ressuscitar (inclusive diagonal), todo entorno sem
  emissão e igual após relight local de referência. Preservar regressões
  existentes de rascunho/luz/mesh/fluido, rios/cascata ativos, save real
  e piloto seed0 93 writes/6 provas. Compile padrão sem feature.
- Comparar no mesmo Windows runner total de unidades e tempo scoped
  RED/GREEN, além de filas finais. Aumento eventual deve ser informado;
  não mexer no limite real, não prometer FPS. Só considerar promoção após
  todas as provas, não reduzir visual ou enfileirar reconstrução global.

Sem ativação de produção. A triagem de bocas fica em outro ramo até o
relight estar estável. Nenhum save pessoal alterado.

## Candidato1 local não basta (de965e3e)

Ensaio dirigido Linux opt1: 6/8 iguais, 2/8 Light, filas0/0. Todos
os casos cold (inclusive terreno sem fonte e arquivos idênticos)
ficaram iguais; `Spring` fresh reverse nos orçamentos assimétricos
ainda divergiu no canto (159,173,-17). Não promover. Candidato2 amplia
a observação de revisões para diagonais do conjunto ativo (halo 3×3),
**sem** enfileirar todos os vizinhos indiscriminadamente: só as
dependências residentes cuja revisão de fato mudou entram na fila.
Mesmo orçamento, mesmo algoritmo de duas fases. Essa alteração se
baseia no canto local(15,15) e alcance horizontal até15; ainda exige
RED/GREEN completo.

## Candidato2 local também não basta / candidato3

Observação diagonal da revisão (a309e3c): alvo local Linux opt1
novamente 6/8, fresh reverse dois Light no mesmo canto, filas0/0.
O problema não se resolve só incluindo mais revisões observadas.

Candidato3 mantém revisão diagonal e muda apenas reconciliação de grupo
que efetivamente foi interrompido (ou continuação de reparo). Reusa
`relight_chunk_phase2_compare` e canais descartados por `exchange_light`
quando houve mudança, compara faces exatas antigas/novas e a entrada
lida pelo vizinho (fase1 se vizinho no grupo, anterior se fora).
Enfileira somente vizinho residente cuja face de entrada **realmente**
mudou, após concluir grupo; se revisão interromper de novo, preserva
esses avisos. A nova fila continua no mesmo orçamento de parede. Sem
fase 3 global nem reconstrução de mundo; continua com duas fases por
lote, trabalho adicional apenas fronteira modificada em reparo.

Se fase2 publicou luz parcial e outro chunk semeou essa fronteira, isso
permite reconciliar a dependência que faltava. A marca de reparo não
ativa em grupos normais sem interrupção, preservando a cadência atual.
A matriz agora registra histórico do ponto de canto específico após
chegada e drenagem para localizar a transição divergente, sem alterar
resultado. Ainda exige RED/GREEN55, filas zero, fonte removida e custos.
