# Cache experimental de nascentes: comparação de prova e terreno puro

Base `ebd02370`, nenhuma versão de save modificada. Ramo independente
`dot/nascentes-cache-prova`, somente feature experimental. Não habilita
gerador padrão, regiões globais, nem mudança de shader, água ou física.

## Critério definido antes da medição

1. A/B das mesmas 9 seeds fixas, com modos antigo e novo na mesma máquina,
   release, ordem alternada. 1 admitida e 8 vetadas (3 Current, 5 sem
   nascente confinada), decisões/testemunhos canônicos idênticos, todos os
   writes, 25 chunks, IDs, luz, metadados e vetores de corrente bit a bit.
   Nenhuma mudança das seis provas de chegada, ticks ou relight. Testes
   adversariais de diferenças de luz, bloco normal e footprint devem vetar.
2. Três pares seed0; P50 das duas fases de admissão ao menos 15% menor
   e P50 do worker ao menos 5% menor no Windows release. Se não atingir,
   registrar e não promover por desempenho; reportar ambos os números.
3. Cache de terreno regional puro para dois recortes adjacentes 13×13,
   três seeds/casos (duas coordenadas negativas), mesmos 338 pedidos/caso,
   1014 chunks comparados integralmente. Esperado 104 sobrepostos/caso,
   redução de 30,8% de gerações com cap 169; medir tempo. Dois Arcs
   simultâneos da mesma entrada têm identidade; despejo/recriação mantém
   bytes, trocar perfil/seed não reutiliza handle. Sem tocar mundo vivo.
4. Rota geométrica seca de referência seed0 permanece 140 passos/151 cortes,
   93 writes intactos após escavação simulada e quiescência.

## Mudança de custo

A tabela de índices dos 93 writes de seed0 é calculada uma vez, agrupada
por chunk, reutilizada pelas seis provas de chegada. Em vez de procurar
cada voxel no hash map, comparar fatias contíguas de IDs sem writes e
verificar cada índice modificado, incluindo ID original exato. Canais
sky/block acima de Y interno112 são comparados pelas fatias exatas. Se
houver diferença, retorna a primeira coordenada na mesma ordem linear.
Sem checksum, resumo, tolerância ou pular chunk; o teste de história por
tick é mantido. Vizinhança de corrente é a mesma, deduplicada e ordenada
canonicamente para tornar testemunho de veto reprodutível. Modo antigo
mantido para A/B, apenas no ramo experimental.

As seis provas aceitas percorrem 534 volumes de 65.536 blocos: 34.996.224
buscas hash do modo antigo contra 558 verificações de writes indexados,
mas **todos os 34.996.224 IDs continuam comparados**. Surface light
permanece comparação integral da faixa, sem modificar computação de luz.
A admissão também custa simulação/relight, portanto a razão da contagem
não é estimativa de tempo nem FPS.

`RegionalTerrainCache` separado prepara dependências canônicas de
um perfil Overworld/seed fixo, mantém LRU de no máximo 169 volumes puros
(aproximadamente 42 MiB de dados de blocos+canais, sem contar metadados,
Arcs de jobs e alocadores). Uma referência entregue a worker permanece
imutável após evicção; o cache não representa resident chunks, não guarda
resultados de prova, não publica fonte nem reaplica plano sobre save. Nunca
usar resposta de cache de outra seed/versão. Não substitui necessidade de
prova multi-tile e provider único descrita na arquitetura regional.

Medições release do runner são tempo de geração/preparação, não Acer FPS.
