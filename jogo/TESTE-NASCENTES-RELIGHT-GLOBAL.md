# S10 — recertificar 14 chegadas globais (QA offline)

Sem afrouxar critérios de S6: seed0, três coortes propostas, janela 361; compara o natural contra todas as fontes em todos os três miolos, região fria, fresco/reaberto, ordem normal/inversa (14 casos). Alterna unidades de relight 1/32; usa candidato canônico test-only de S9. Exige histórico fluido idêntico e nenhum footprint movido, IDs de todos blocos fora/do footprint, metadados rio/aquífero, vetores de água existentes na vizinhança, superfície igual, e luz TOTAL de ambos igual ao relight integral de referência **antes** da recomputação diagnóstica. Não altera solver. Após todos checks, snapshot somente offline prova frio exato e edição prevalece.

Tempo mede a simulação (sem extração/comparação) e o custo offline todo. Se exceder orçamento diagnóstico 25 s, sessão real limitada mantém Veto terminal do terceiro tile (50 Ready da primeira dupla); não publica a terceira no runtime. Candidato continua test-only com relight síncrono legado na chegada, não é pacote/App/fidelidade completa nem medição FPS.

Prova Linux release local: 14/14, 218 writes, cold/edição/luz total/solver=1. Simulação 41.644 s; total offline 55.251 s, orçamento 25 s: **Veto**, runtime_admitted=0. Pico cache 8.519.680 B, pior P95 de lote 8.769 ms, não FPS. Não promover.
