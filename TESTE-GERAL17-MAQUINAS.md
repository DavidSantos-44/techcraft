# Geral17 + máquinas — integração QA, não pacote

Base Geral17 1e1d8d22581b78a701d72a68e49598cdda58ea09, mais ejetor/
dispensador, recipientes e projéteis validados isoladamente. Mantém IDs
660–683 / itens 766–767 e quatro lâminas APÓS TILE_PAINTING_ITEM, sem
deslocar as anteriores; placeholders 646–659 continuam reservados.
DPT1/DPR1 v70 por fora de PNF1 v63 → VRC2 v62 → OBS1 v59 → v58…49.
Flag de chunk 512 provisória para a máquina, sem colisão nesta base.
Tech helper de referências único. Inventários de ejetor contendo quadro
e observador também acionam wrappers respectivos (inclusive sem quadro
colocado). Sem novo arquivo de terceiros.

Teste cumulativo: quatorze wrappers, 2 reaberturas, prazo 200000 µs,
2 corrupções CRC válidas recusadas, retirada só do ejetor/lever retorna
bytes exatos do v63. App misto comércio + quadro + ovelha + abelhas +
placa + observador + máquina: prazo parcial, uma transferência para chão,
save/reopen duas vezes, sem repetição; estoque/dia preservados.
Projéteis de máquina usam o mesmo HangingTarget de Geral17 —
flecha e bola de neve atingem quadro antes do bloco de suporte mesmo
com jogador atual Creative (não são dele). Preserva regressões próprias
de pintura, faces de entidades, cache coluna/superfície, água, malha,
arco e escudo. Preparador descartável H/V/balde apenas, sem artifact.

Escopo ainda QA; não representa todas as ações especiais do dispensador
e não valida em tela Acer/Java. Consulte TESTE-DISPENSADOR-PROJETEIS.md
para limites de cinemática/persistência/owner e TESTE-EJETOR-RECIPIENTES.md
para os perfis existentes de funil/Shulker/poções. Jukebox e versões
64–69 são outras frentes reservadas, não incorporadas aqui.
