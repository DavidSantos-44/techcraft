# Funis nativos e suporte de poções — QA isolada

A referência [Mojang — Hopper](https://www.minecraft.net/en-us/article/hopper)
confirma integração com suportes de poções; a interface
[Yarn BrewingStandBlockEntity](https://maven.fabricmc.net/docs/yarn-1.21.1+build.3/net/minecraft/block/entity/BrewingStandBlockEntity.html)
descreve os slots acessíveis por face e as operações de inserção/extração.
O corpo exato dos métodos da Java 1.21.1 ainda não foi validado
independentemente nesta etapa.

O candidato `qa-common-hopper-brewing` reutiliza as regras de
ingredientes e frascos que o jogo já usa. Entrada por cima é para
ingrediente; lateral insere um frasco em cada posição livre ou pó de
blaze no combustível; embaixo retira os três frascos e o possível
frasco vazio deixado no ingrediente, sem retirar combustível nem
reagente ainda utilizável. A lógica de inserção ordenada é a mesma
dos demais endpoints. O estado do suporte só é criado quando alguma
inserção é aceita.

O observador recebe apenas mudanças da máscara de ocupação dos três
frascos; mudança de item, ingrediente ou carga não é um novo
BlockState. O comparador normal lê os cinco slots do suporte, sem
carga/preparo ocultos, e recebe notificação quando o inventário muda
por transferência ou pelo preparo. A energia do funil de saída pode
segurar os frascos até o preparo terminar.

Sem ativação padrão, sem assets externos, sem nova aprovação visual.
