# Geral25: opt-in autenticado de captura do halo

Pai exato `b4837e39e80e8b5fa798c248580432cc5fa9da7b`, árvore
`4c439b8cafe7a3e6ef3b12708eca92b5ba35714b`. Ramo QA independente:
nenhuma modificação da prévia Geral25 publicada, pacotes, main, saves
pessoais ou atualizador. A otimização importada é a já verde
`e6e82fe8ee93e0abf3a3d8e69036a7475f6217de`, Windows run51279608407.

## Escopo de lançamento

A feature `qa-snapshot-halo` sozinha não ativa nada. A capacidade
`snapshot_halo_qa: true` deve estar no manifesto de uma nova bancada
assinada (a montagem só escreve o campo se explicitamente chamada com
`-IncluirSnapshotHalo`). O launcher habilita `TECHCRAFT_PERF_SNAPSHOT_HALO=1`
apenas em M-B, com identidade de executável, JAR e save inicial
validada. T/N/S/M-A rejeitam a flag; modo normal ignora a flag herdada.
M-B sem capacidade continua legado; com capacidade mas sem flag/valor
incorreto recusa. Manifesto com tipo errado recusa. Binding do main
é instalado antes de save/log e retém a autorização imutável. A/B
headless sem main continua permitido para provas isoladas.

## Igualdade e medição

O caminho rápido é a cópia exata validada no ramo separado: somente
8/8 residentes; qualquer ausência usa integralmente o fallback,
incluindo fluidos. Sem alteração de malha, iluminação, água, qualidade
ou formato de save. O App A/B M fornece:

* `snapshot_halo=0/1` do modo efetivamente autenticado.
* `SNAPSHOT_HALO_APP composite=1 total=... resident=... direct=...
  missing=... legacy=... resident_samples=... resident_p50_ms=...
  resident_p95_ms=...`: tipos de captura obtidos no ponto real de
  dispatch; contador da própria captura na thread do App, inclusive
  tentativas que eventualmente precisem ser reenfileiradas. A/B verifica que A nunca
  usa direto e B usa direto exatamente quando todos os vizinhos existem.
  A distribuição de residentes limita amostras a 4096; contagem total
  permanece exata.
* M A/B é **composto** (malha, entidades, HUD, fila, frustum e halo).
  Não isola FPS do halo e não representa benchmark Acer. O gate de
  desempenho separado da captura mediu efeito isolado, sem outros
  toggles. Windows residente P50 14,3926→6,8047 ms/108 capturas
  (-52,72%), ausentes P50 11,0474→11,2010 ms/84 (+1,39%).

## Provas reais sem save pessoal

A ferramenta headless reutiliza `mesh_ab_scene::prepare_fresh`; não
duplica a implementação. Script Python usa o executável real e
`--techcraft-launch-root-check` nas cinco raízes descartáveis,
preparação real, cópias hash-idênticas, reutilização vetada, nenhum
save/log alterado. Em M-A/B a própria execução de prova faz duas capturas em memória,
8/8 e ausente, compara com legado e exige contador real 2/1/0 ou 1.
Verifica B autorizada, flag ausente/incorreta
recusada, flag herdada nos quatro modos não-B recusada, modo normal
off, manifesto legado off e manifesto malformado recusado.

Gate Windows compila App e preparador original, testa os contadores,
executa prova PowerShell real do processo e o próprio launcher
M A/B com `-ProvarProcesso` numa cópia descartável, sem janela
nem publicação. Sem passar este gate, não integrar em pacote.
