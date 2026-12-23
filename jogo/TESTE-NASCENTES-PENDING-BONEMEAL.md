# QA: farinha de osso e veículos na fronteira

O App comum mantém o uso de farinha anterior. Na bancada regional, uma
muda válida cuja forma conhecida cruza uma região sem chunk residente
recusa antes do sorteio e débito. O teste controla RNG bruto, 8 recusas
sem edição e chegada que produz os mesmos 57 edits/luz que o controle.
A fronteira Veto nunca se torna Ready; a outra região Pending pode chegar.
Uma árvore obstruída em região conhecida conserva a falha que consome
farinha. Nenhuma mudança na chance, no modelo de árvore ou no solver.

Os guardas de veículos já existiam no núcleo: bloqueio de caixa valida
residência, trilho valida chunk e desembarque percorre posições residentes.
Teste App real de barco/carrinho/cavalo compara posição/assento com caminho
legado sobre a mesma geometria em 420 passos, Pending/Ready/Veto. Barco
cujo casco invade duas regiões não-residentes recusa a colocação sem débito.
Não muda a física de veículos. Geometria sintética controlada, não geração
natural nem FPS.

Outras lacunas observadas: pérola pode atravessar espaço ausente e expirar
teleportando; ação válida já consumiu o item ao lançar, por isso um
cancelamento/refund artificial seria incorreto. Explosão atual ignora
blocos ausentes como ar e pode truncar efeito/chain TNT. É necessário
provar semântica de persistência de evento, expiração e consulta de perfil
antes de habilitar qualquer geração comum. Ovo do dragão e fruta do coro
já selecionam destino residente. Não habilitar #77 em mundos comuns.
