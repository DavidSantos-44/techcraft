# Corte espacial dos chunks do End

Filtra ilhas e pilares pelo limite seguro da caixa de cada chunk antes de consultar colunas. Preserva ordem das ilhas e enquadramento exato na borda; sem reduzir raio de visão, sombras, luz ou detalhe. Mantém forma antiga disponível apenas para teste A/B.

Em 564 chunks, 12 seeds (ilha central, pilares, costa, baú/coro e vazio), todas as células de bloco e luz do céu/bloco são idênticas. Medição Linux, mesma distribuição de 2.256 chamadas por variante, alternando a ordem: p50 0,276 → 0,190 ms, p95 0,464 → 0,343 ms. Mede geração síncrona isolada com build de teste otimizado, não FPS, latência da janela nem GTX do jogador. Gate Windows separado.
