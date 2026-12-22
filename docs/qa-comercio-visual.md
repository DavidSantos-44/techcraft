# Comércio visual de aldeões — QA isolada

[Village & Pillage Java oficial](https://www.minecraft.net/en-us/article/village---pillage-out-java-)
introduz aldeões exibindo o resultado de uma troca quando veem o item
que aceitam na mão do jogador. [Yarn Java 1.21.1,
HoldTradeOffersTask](https://maven.fabricmc.net/docs/yarn-1.21.1+build.3/net/minecraft/entity/ai/brain/task/HoldTradeOffersTask.html)
e [constantes](https://maven.fabricmc.net/docs/yarn-1.21.1+build.3/constant-values.html)
verificam a alternância de 40 ticks. A constante RUN_INTERVAL=900
também existe, mas sua semântica/agenda completa não foi verificada;
não se aplica um novo relógio de reativação por conjectura.

## Critério
- Com o custo na mão, mercador elegível mostra o resultado de uma
  oferta desbloqueada e disponível. Alterna em sequência a cada
  40 ticks, reinicia com outro mercador/custo/lista e limpa ao afastar,
  ocultar por parede, abrir GUI ou reabrir mundo.
- Não cria item físico, não toca mochila, cursor, drops, XP ou usos.
  É estrutura transitória de IDs/quantidades, não um ItemStack.
- Reusa a regra de identidade de pilha simples e o oráculo de oferta
  do comércio atual. Exibição informa por tipo de custo mesmo que o
  jogador não tenha a quantidade completa; a transação continua
  exigindo o custo real. Oferta com duas entradas futuras não é
  anunciada como se fosse uma única entrada. Sem nova tabela.
- Adulto acordado, selecionável e não escondido/apavorado; sem
  profissão não mostra. O alcance da interação já existente
  (raio de 4 blocos, obstrução) é somente a seleção conservadora da
  bancada; não se afirma o alcance social, agenda, seleção de
  cliente nem sustentação de animação completos do Java.

## Arte e eficiência
Reutiliza o mesmo caminho de arte local de itens no chão (sprite
extrudado/modelo), ancorado na frente dos braços cruzados do aldeão
com o mesmo yaw/bob corporal. Não adiciona camada, textura, modelo,
shader ou consulta ao disco por frame. Catálogo de custos montado
uma vez; sem custo compatível não faz raycast. Uma lista fixa de até
10 resultados, um mercador em mira no singleplayer, no máximo um
desenho de item já existente quando há oferta.

## Teste
40 ticks cravados, ofertas esgotadas/trancadas, metadados/custo/alvo
mudando; App verifica UV/tile do caminho de arte existente, parede,
distância da interação, GUI e reabertura; zero itens/XP/usos alterados.
Não equivale a aprovação visual nem FPS no Acer. Nenhuma versão
de save ou geração de aldeão nova.

Bancada: execute `dot_qa_villager_offer_visual <pasta-nova>` para
preparar um único mundo Survival cercado, com fazendeiro nível 2,
esmeralda na primeira mão rápida e trigo na segunda. Mire no
fazendeiro segurando esmeralda por pelo menos 4 s; observe pão e
cenoura alternarem (sem abrir comércio). Troque para trigo, observe
esmeralda e confira a mochila. Abra comércio ou saia da mira:
a demonstração some. O preparador recusa pasta existente.
