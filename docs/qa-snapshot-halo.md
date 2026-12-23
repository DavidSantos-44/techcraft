# QA: captura de halo inteiramente residente, byte exato

Pai Geral24 `de89b9436563ee93e5e8bd8e66a7f83af32307d0`, tree
`a97d3cfbfb4c012e8b202e2f08fa9fda20b997f2`.
Feature exclusiva `qa-snapshot-halo`, opt-in de processo
`TECHCRAFT_PERF_SNAPSHOT_HALO=1`. Sem flag/feature, comportamento
antigo. Nenhuma alteração de blocos, água, luz, presets, ordem de mesh,
save, atualizador ou pacote. Não é medida de FPS Acer.

## Perfil antes de propor o candidato

Seed7, mundo real 5×5 em selva/floresta (-15,-35). O perfil foi
instrumentado no mesmo `capture_world`/kernel `capture_sampled`;
cada snapshot instrumentado foi comparado com captura normal.
O interior já usa 4.096 linhas contíguas por canal. O halo de
1 bloco tem 68×256=17.408 células. A origem dos oito vizinhos já é
resolvida uma vez, mas por célula ainda há classificação X/Z,
rem_euclid, lookup de referência e cópia escalar dos três canais.

| Estado | Capturas | Total | Alocação | Interior | Halo | % halo |
|---|---:|---:|---:|---:|---:|---:|
| 8/8 residentes | 360 | 28,384 ms | 5,324 ms | 1,751 ms | 21,083 ms | 74,28% |
| Ausências reais | 280 | 21,673 ms | 4,389 ms | 1,424 ms | 15,711 ms | 72,49% |

O limiar para tentar era halo >=25%; mediu 74,28%, portanto
o candidato foi implementado. Perfil temporizado separado da medição
A/B, sem contaminar os números do ganho.

## Caminho candidato

Somente se os **oito** vizinhos residentes já estiverem disponíveis:
linhas norte/sul de 16 valores contíguos (512 linhas) por canal,
laterais oeste/leste com stride fixo (8.192 células), quatro cantos
(1.024 células). Todos os 17.408 voxels são copiados com os mesmos
BlockIds, sky e block light; sem amostragem de coordenada de mundo,
sem rem_euclid ou lookup célula a célula. A mesma função inicializa
interior e metadados para ambos os caminhos; o restante da captura
(id summaries, river columns, furnace/barrel) é igual. Não há
unsafe nem cache persistente. Qualquer vizinho ausente usa integralmente
o caminho antigo, incluindo espelhamento de água/lava e céu de dimensão.
A flag é lida uma vez por processo.

## Uma comparação final Linux release

Critério prévio: P50 >=10% de ganho na captura inteira dos residentes,
contraposto sem regressão >5%, igualdade integral do snapshot.
24 pares A/B em ordem alternada, quatro aquecimentos; mesmas
snapshots/cena e mesmo binário. Inclui alocação, cópia completa,
metadados e descarte. As medições são CPU, não FPS.

| Cena | Capturas/amostra | P50 legado→novo | Ganho | P95 legado→novo |
|---|---:|---:|---:|---:|
| 9 chunks residentes |108|6,639885→3,027599 ms|54,40%|7,025186→3,287294 ms|
| 7 chunks com ausentes |84|5,012122→4,982999 ms|0,58%|5,336342→5,037900 ms|

Residente: aproximadamente 61,48→28,03 microssegundos por captura
na carga medida. Contraposto não piorou. Critério atingido.

## Igualdade e cobertura

- 16 snapshots reais, 82.944 células por snapshot, todos os campos
tipados idênticos (IDs u16, ambos canais u8, metadados, resumos).
274.412 vértices com todos os floats comparados pelos bits e índices
opacos/translúcidos e ordem idênticos. App worker com env=0/1
comparado diretamente ao modo explícito.
- 30 capturas sintéticas, três dimensões, todos 256 níveis Y, IDs
altos inclusive desconhecido, 16 valores distintos em ambos canais,
todas as oito orientações de ausência e nenhum vizinho; all-resident
também conferido contra coordenada de mundo em cada voxel do halo.
- Não foram incluídos ativos Java ou pacotes. Gate Windows verifica
prova, água, thread/meshing, build núcleo/App e o mesmo critério A/B.
