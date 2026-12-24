# Prévia: comer segurando

Abra `Iniciar-teste-do-comer.cmd` em pasta separada e entre em **QA comer segurando**. Você começa com fome, pão e ensopado nos dois primeiros atalhos e 36/36 espaços ocupados.

1. Selecione o pão. Um toque curto não consome. Segure por cerca de 1,6 s: a fome e a pilha só mudam ao terminar. Manter o botão inicia outra porção do mesmo alimento, se ainda houver fome. O atalho R também precisa ser segurado.
2. Repita soltando no fim, trocando de slot ou abrindo inventário antes da conclusão. Confirme que nada foi gasto. Ao retomar, é necessário cumprir o tempo inteiro.
3. Com 36 slots ocupados, coma um ensopado. A tigela deve voltar ao próprio slot uma única vez, sem apagar outro item.
4. Em Survival e com fome cheia, a maçã dourada ainda é utilizável e só aplica o efeito já existente ao terminar. A fruta do coro só teleporta ao fim. Em Criativo, usar o coro não gasta a fruta.
5. Verifique bolo, leite e alimento destinado a animais separadamente; não passam pela nova cadência.

Padrão Java de 1,6 s (32 passos a 20 Hz), documentado nas notas oficiais [Java 1.20.5](https://feedback.minecraft.net/hc/en-us/articles/26136167989005-Minecraft-Java-Edition-1-20-5-Armored-Paws) e [Java 1.21.2](https://www.minecraft.net/pt-br/article/minecraft-java-edition-1-21-2). Nenhuma mudança de save. A ação em progresso é descartada ao trocar de mundo.
