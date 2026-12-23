# A/B isolado: verificação final de coorte

Otimiza somente a comparação final dos blocos, não o solver,
relight, chegadas, metadados, água ou geometria. O índice agrupa as
posições de footprint por chunk e por índice local crescente. Entre
duas posições previstas, exige igualdade integral do slice; em caso
de diferença, recupera o primeiro voxel divergente. Em cada posição
prevista exige o bloco original e o bloco proposto (sem ignorar a
célula). Chaves Y fora do intervalo são ignoradas como na referência.
A ordem do loop de chunks, metadados e luz permanece a mesma.

Teste exato: coordenada de chunk negativa, footprint adjacente,
diferença antes/depois/dentro da footprint e no último voxel, dois
erros simultâneos, valor original alterado, chave Y fora da altura.
Os dois caminhos devem retornar exatamente o mesmo Result.

A/B: uma coorte real seed 0, 169 chunks na janela, 10 chegadas:
mesmo mundo, mesmas células, mesmas agendas, alternância A/B e B/A na
verificação final. A medição inclui indexação, metadados e luz,
mas não a geração, ticks ou GPU. Critério P50 pelo menos 15% menor e
máximo sem regressão. A duração combinada da prova inclui as duas
verificações finais; não é estimativa de FPS nem medição A/B de
todo o produtor. A rota padrão continua referência; o modo A/B é
somente teste. Não habilitar em jogo comum.
