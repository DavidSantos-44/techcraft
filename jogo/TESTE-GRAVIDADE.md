# QA Gravidade de areia e cascalho

Mundo descartável **QA Gravidade de areia e cascalho**. Abra no jogo em Sobrevivência. Você aparece olhando para a pedra que sustenta a torre de areia (X8/Z7). Use a picareta do slot 1 para quebrar a pedra: caem 3 cubos e viram blocos no piso. A torre de cascalho fica à direita (X10/Z7): ao quebrar o apoio dela, os 3 blocos caem na tocha e viram itens, sem apagar a tocha. Nenhum outro bloco suspenso do terreno deve ser ativado por abrir o mundo.

A simulação automática usa a mesma fila da casca e prova salvar/reabrir v24 em voo antes de terminar a queda. Na tela, observe cubos visíveis caindo e luz correta perto do chão/tocha. Se testar salvar no meio, pode abrir o menu de pausa no voo (o movimento pausa com o jogo) e sair para o título; reabra só a cena descartável. Não use executável antigo depois de obter um save v24 em voo.

Caveats: não reproduz sufocação/impacto em entidades ou nuances de blocos parciais e lava contra Java 1.21.1; desenho usa cubo com material atual do atlas original/local, sem modelo externo e sem interpolação subterrânea. A prova é Linux/headless + compilação do render, não uma avaliação na tela do Acer.
