# Resumo de IDs novos das seções

A tabela conservadora de blocos de uma seção registrava até 512 IDs.
Qualquer ID acima (pilares purpur, blocos do End, novas lãs e placas)
forçava a considerar toda consulta como possivelmente positiva,
mesmo sem água ou modelos relevantes. Amplia para 1024 IDs e guarda
a última palavra não vazia, ignorando a cauda normalmente vazia.
ID ≥1024 continua conservador. A máscara nunca perde ID presente:
bits antigos podem causar trabalho adicional, mas não pulo incorreto.
A reconstrução a partir de blocos reais limpa bits obsoletos.

Critério: marcas altas, removidas, reconstruídas e fora do limite
sem falso negativo; A/B na fila de bordas do fluido com duas seeds
de terreno real, blocos altos e controle sem blocos altos. 40 casos,
incluindo prime da reabertura e fluxo real na divisa. Toda fila de
eventos (posições e prazos) deve ser idêntica, e scans devem diminuir.
A suíte de água e render preserva física e geometria aprovadas.

Mudança é somente CPU/memória do resumo, não altera orçamento do
solver, save, atlas, qualidade visual ou FPS alvo. Métricas de tempo
são CPU Windows; não são FPS do Acer. Memória por seção reportada pelo teste.
