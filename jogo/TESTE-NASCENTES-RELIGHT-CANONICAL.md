# S9 — candidato local canônico (QA, não ativado)

S7 isolou luz final dependente de agenda sem fontes. S8 atomic phase2 e invalidação fluido não resolveram. Este ramo independente usa rascunho **intrínseco** de cada vizinho: a mesma fase1 de relight integral que exclui todos vizinhos residentes. Phase2 do alvo lê somente intrínsecos atuais dos quatro vizinhos; nunca luz publicada dependente da ordem de grupos. Cache FIFO/LRU 64, revisão externa do chunk verificada antes da publicação; mudança luminosa do próprio fluido invalida versão. Uma unidade é cálculo de miss ou final. Chegada/edição marca cruz; apenas QA. O caminho síncrono legado de chegada continua ativo (trabalho duplicado conservador), portanto ainda não é integração otimizada do App. Não modifica cálculo BFS, blocos, ticks, solver água ou mundo normal.

## Resultado local release (CPU VM)
361 chunks, terreno natural: baseline 319 divergências de luz total, candidato zero entre agendas 1/32 E zero versus relight integral existente. História/IDs de todos blocos iguais, filas vazias em 1980/1946 ticks.
- P50 chamada unidades1 122,953→107,760 us; unidades32 2661,006→2005,645 us.
- P95 unidades1 216,531→204,613 us; unidades32 4876,261→3785,373 us.
- CPU medido do scheduler relight 253,943→236,340 ms e 1951,728→1388,884 ms. Não inclui todo frame ou GPU.
- Cache arrays peak 8.519.680 B, 64 entradas + draft final; pending peak86/31, misses1359/3551.

Mesma terceira coorte leste-leste proposta com todas fontes: zero diffs light total 1/32 e referência integral, 218 alterações esperadas de bloco, 7 chunks editados, todos os demais blocos e histórico iguais ao natural, superfície idêntica, filas vazias (1970/1946 ticks). P95 163,622/3787,286 us; peak8.519.680 B. Glowstone vizinho14→0 sem rascunho ressuscitado, resultado bitwise igual ao relight integral. Marker `SPRING_CANONICAL_LIGHT_DIAGNOSTIC_OK exact=1 source_exact=1 writes=218`.

**Não é admissão da terceira coorte**: apenas uma chegada reaberta ordem normal, falta recertificar 14 chegadas globais com orçamento e guards/App. S6 legado conserva política sem candidato. Não ligar normal, não afirmar 180 FPS ou solução #77.
