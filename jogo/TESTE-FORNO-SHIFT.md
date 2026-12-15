# Shift para retirar da fornalha e do defumador

Abra um dos mundos descartáveis **QA Retirada da fornalha com Shift** ou **QA Retirada do defumador com Shift**. A estação está à frente. A mochila começa cheia, com uma pilha de 63 produtos e outra de 62 carvões.

1. Abra a estação. Shift+clique no combustível. Entram **2 carvões**, ficam **2** no slot, sem XP.
2. Shift+clique na saída. Entra **1 produto**, ficam **4** na saída. O XP salvo sai nesse momento, uma vez. Nada cai no chão e nada entra no cursor.
3. Repita Shift+clique na saída sem liberar espaço: os 4 produtos não se movem, sem novo XP. Libere um slot se quiser retirar o restante.

O caso vale para retirada, não muda o Shift do inventário para dentro da estação. A diferença em relação ao crafting é intencional: produto pronto que não cabe fica no slot da estação (Java 1.21.1, AbstractFurnaceMenu.quickMoveStack). Nenhuma mudança no saldo, arredondamento ou codecs.
