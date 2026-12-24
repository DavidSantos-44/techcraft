# QA: mira na metade vazia da laje
Abra **QA Mira na metade vazia da laje** no pacote isolado, em Sobrevivência.

1. Você nasce mirando o bloco de lã por cima da laje inferior. Sem mexer o mouse, segure o botão esquerdo: deve quebrar **a lã**, não a laje.
2. Ao lado há uma laje superior. Mire abaixo dela, pela abertura acima do pedestal. A mira pega a lã atrás; se mirar na parte sólida da laje, pega a laje.
3. Selecione a laje do slot 1 e olhe um pouco para baixo, para o topo da primeira laje. Um clique direito funde as duas. Agora a metade de cima é sólida e bloqueia a mira.

As bancadas atravessam X=16, fronteira de chunks. A prova headless reabre o v16 e compara a seleção pela metade vazia, troca da normal em Y e a fusão após clicar na face real. A mira de colisão, fluido e projéteis não foi mudada. A forma de referência foi conferida no binário oficial do Java 1.21.1 (laje inferior/superior), não comparada em janela.
