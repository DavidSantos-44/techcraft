# Fabricar com Shift em inventário quase cheio

Abra **QA Fabricacao com Shift**, um mundo descartável. O inventário já começa cheio: primeiro slot da barra 59 tábuas, segundo slot 4 troncos, os demais com pedra.

1. Abra a bancada à frente. Pegue os 4 troncos, clique **três vezes com o botão direito na mesma célula da grade** para pôr 3 e devolva o tronco do cursor ao segundo slot. Assim o inventário continua sem slots vazios.
2. Segure **Shift** e clique com o **botão esquerdo** no resultado. As tábuas vão de **59 a 64**, **3 tábuas caem no chão** e **1 tronco** fica na grade. Um segundo Shift+clique, sem abrir espaço, não consome o tronco restante.
3. Sem Shift, botão esquerdo continua produzindo um lote no cursor; botão direito único conserva a regra já existente de pôr um lote inteiro no inventário.

O mesmo gesto funciona na grade pessoal 2×2. O teste automatizado do bolo confere que não fabrica com inventário cheio, fabrica um com um slot livre e devolve os três baldes vazios uma vez. A regra de capacidade parcial foi conferida no JAR oficial Java 1.21.1 (`CraftingMenu.quickMoveStack` e `InventoryMenu.quickMoveStack`): transfere o que cabe e derruba só a sobra do último lote. Mantém a ordem de ocupação de slots já usada pelo inventário do TechCraft.
