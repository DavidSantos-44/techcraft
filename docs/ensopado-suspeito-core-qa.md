# Ensopado suspeito — núcleo de planejamento (somente QA headless)

Referência factual do cliente oficial Minecraft Java 1.21.1, SHA-1 verificado 30c73b1c5da787909b2f73340419fdf13b9def88. Auditoria em memória, sem extrair/distribuir JAR, assets ou código Mojang. Conferidos tipo especial da receita, conjunto `small_flowers` com 14 identidades, referências a tigela, cogumelos marrom/vermelho e à tag. Os estados de flor no registro referem-se aos seguintes efeitos/durações (em ticks):

| Flores | Efeito | Ticks |
|---|---|---:|
| Dente-de-leão, orquídea azul | Saturação | 7 |
| Papoula, flor-tocha | Visão noturna | 100 |
| Alho-silvestre | Resistência ao fogo | 80 |
| Centáurea-azul (azure bluet) | Cegueira | 160 |
| Tulipas vermelha, laranja, branca, rosa | Fraqueza | 180 |
| Margarida | Regeneração | 160 |
| Centáurea (cornflower) | Salto | 120 |
| Lírio-do-vale | Veneno | 240 |
| Rosa do Wither | Wither | 160 |

A função pura calcula espécie/efeito e quatro índices de débito, não consome. O adaptador da grade real aceita apenas papoula (ITEM_FLOWER, mapeamento explícito Java poppy existente) e dente-de-leão (ITEM720), e recusa itens não representados, quantidades inválidas e grades malformadas. Sem tags sintéticas em gameplay, não altera a receita normal do ensopado de cogumelos, sem item/ID novo. Outros efeitos são especificações conceituais, não aplicados. Sem save, UI, receita ativa, geração comum, loot, comércio, consumo ou textura novos.

Gates: 336 permutações das 14 identidades, nove efeitos e 96 permutações em grades reais 2×2 ou 3×3, sete recusas com a grade intacta; feature ausente por padrão e excluída mesmo quando render está ativa. Regra de alimentação/retorno de tigela e componente persistido ainda exigem prova de execução: o ensaio de nutrição no cliente não fechou. Saturação e cegueira não existem no efeito runtime anterior; a integração futura deverá representá-las exatamente, proteger os portadores de itens e preservar versões anteriores de save. Não há promessa de paridade completa nem prévia jogável deste recorte.
