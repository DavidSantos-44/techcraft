# QA: seleção exata do frustum — somente seis planos

Pai verde: `62e63ac74972866ddc91a1e188f33ac5c664cca4` (run 51250995514). O math.rs é idêntico ao do Geral22 auditado. Sem mexer no G22, pacote, resolução, distância, malha, shader, ordem de desenho ou assets.

**Critério antes de testar:** igualdade de seleção e ordem em todos os casos, incluindo ±0, NaN, infinito e contato; ganho P50 ≥15% no terreno e sombra, P95 não pior que 5%; off não pior que 5%; custo de construção incluído. Modelo de 13×13 chunks, 16 seções, distribuição **sintética** de ocupação e câmeras. Não é cena GPU nem FPS do Acer.

A tentativa global de usar seleção por bits também nos quatro planos das entidades foi rejeitada: +1,9% de custo P50 em sides, apesar de −19,1% terreno e −21,2% sombra. A tentativa de enum por AABB foi rejeitada ao incluir construção da matriz: off +9–10% P50 terreno. A implementação final decide **uma vez antes da travessia**, no próprio caminho de terreno e sombra do encoder. Off chama o Frustum antigo, não cria máscaras. On seleciona os bits min/max com a mesma condição de sinal; a expressão flutuante, early-out e sort estável não mudam. Side-only usa o Frustum original, sem flag/máscara.

Resultados locais em três execuções de rustc -O, usando o math.rs e o dispatch reais, 240 frames pareados por cenário (20 repetições/frame, ordem A/off/on rotativa):

| Cenário | P50 antigo → on (µs) | Ganho P50 | Ganho P95 |
|---|---:|---:|---:|
| Terreno | 4,889 → 3,990 / 4,880 → 3,979 / 4,909 → 4,019 | 18,1–18,5% | 18,8–22,4% |
| Sombra | 9,282 → 6,651 / 9,241 → 6,623 / 9,345 → 6,695 | 28,3–28,4% | 18,0–29,1% |

Off: terreno P50 1,25–2,52% melhor, P95 pior no máximo 3,34%; sombra P50 praticamente igual, P95 pior no máximo 2,67%. 120.098 comparações especiais, mais 307.680 seções em 240 visões, resultado e ordem exatos. Máscara preparada de 168 bytes (Frustum antigo 96), criada apenas no caminho on. As medidas são microbenchmark de CPU, ganhos absolutos cerca de 0,9 µs/2,6 µs; não são FPS.

Ativação **apenas QA**: feature `qa-frustum-positive-mask` + ambiente `TECHCRAFT_PERF_FRUSTUM_MASK=1` antes de iniciar processo. Sem feature ou sem valor exatamente 1, caminho anterior. A flag é lida uma vez no processo, fora da travessia. O gate testa os modos separados, listas do encoder e ordem de sombra; não há adoção automática. Nenhum asset original ou pacote distribuído.
