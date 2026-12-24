# Prévia: bússola do spawn

Abra `Iniciar-teste-da-bussola.cmd` em pasta separada e entre em **QA bússola e spawn**. A bússola está no primeiro slot. A coluna de pedra vermelha marca o spawn original; a dourada fica perto do ponto de renascer do jogador.

1. Olhe para a coluna vermelha. Na barra e na mão, a ponta vermelha deve apontar para cima (à sua frente).
2. Vire até a coluna ficar à direita, atrás e à esquerda. Compare a agulha com a direção relativa. A coluna dourada não deve virar o alvo.
3. Em outro mundo descartável, fabrique uma bússola com pó de redstone no centro e quatro barras de ferro nas laterais. No Nether ou no End ela gira sem indicar um destino.

A bússola é do spawn do mundo, não da cama. Usa 32 quadros procedurais ou os quadros opcionais lidos da instalação Java ao iniciar, nunca incluídos no pacote. A agulha do HUD é desenhada junto ao ícone, sem carregar texturas em uso. Não inclui magnetita, bússola de recuperação ou mapa. O giro fora do Overworld é uma aproximação, não medição da animação do Minecraft Java.
