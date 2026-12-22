# Ejetor para recipientes: candidata QA independente

Sobre d6fa790. Sem alteração na prévia geral. Mantém o envelope assinado
de caixa Shulker e funil existente (v36/v37 externo à base v70).

- Funil QA: inserção externa física de um item em campo livre, 5 slots,
  inclusive durante lock (lock interrompe a transferência do próprio
  funil, não altera a capacidade do recipiente); cooldown inicial 8
  quando vazio, não reinicia fila já ocupada. Não abre perfil fora da
  bancada assinada nem insere em chunk fora do ativo.
- Caixa Shulker QA: usa inventário físico existente e valida item aninhado.
  Caixa cheia preserva pilha origem, sem item chão.
- Suporte de poções: filtro de ingredientes/garrafas já existente; faces
  superior (reagente), laterais (garrafas ou combustível), inferior
  (reagente ou garrafas, não combustível). Cada garrafa ocupa só um
  slot. Notifica o observador somente quando ocupação muda. A documentação
  Yarn confirma interface de inventário por face; os arrays privados
  não foram lidos do JAR Java neste ambiente. Comparação visual direta
  com Java ainda necessária, especialmente inserção por baixo.
- Teste usa fontes fisicamente orientadas, alavancas, quatro ticks de
  prazo, quinta posição do funil, caixa cheia, 3 garrafas + 2 reagentes,
  combustível após reabrir save pendente, zero item no chão e duas
  reaberturas. Dispensador de itens especiais não alterado.

Referências primárias: [Mojang Hopper](https://www.minecraft.net/en-us/article/hopper),
[Mojang Dropper](https://www.minecraft.net/en-us/article/block-week--dropper),
[Mojang correção MC-111753](https://www.minecraft.net/ja-jp/article/minecraft-snapshot-17w16b),
[Yarn 1.21.1 BrewingStandBlockEntity](https://maven.fabricmc.net/docs/yarn-1.21.1%2Bbuild.3/net/minecraft/block/entity/BrewingStandBlockEntity.html).
Nenhum arquivo da Mojang incluído.
