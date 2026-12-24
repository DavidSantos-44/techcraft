# QA: impacto de pérola, colisão e dano de queda

Continuação isolada da cinemática Java 1.21.1, sobre a base Geral25. Não faz parte de uma prévia nem modifica o gameplay padrão.

## Prova de colisão do terreno TechCraft

Um segmento de um tick usa o movimento anterior. As caixas reais do terreno (incluindo laje) deixam passar acima/impedem na metade ocupada. Água em-fonte/corrente não é o alvo de colisão. Gateway é evento distinto; célula não residente é ausência pendente, não impacto inventado. Os resultados marcados como bloco delimitam apenas a parte do terreno: a futura integração deve arbitrar entidades e molduras, verificar carregamento/dimensão/owner e a política de portal. Não existe suposição de igualdade bitwise do DDA float do TechCraft com o double do Java.

## Dano de fonte fall

Auditoria factual Java 1.21.1 de tags de dano, LivingEntity e encantamentos: `fall` ignora armadura-base e desgaste, mas não Resistance, enchantments, cooldown comum nem absorção. Admissão raw 20/10 ticks antes de reduzir; Resistance usa (25−5×(amp+1))/25, limitado a zero; Protection soma um EPF por nível e Feather Falling três por nível, cap20, passa 1−EPF/25. Depois absorção e HP.

A função QA usa o estado real de SurvivalState para Proteção, Resistance, absorção e saúde; Feather Falling é argumento explícito 0..4 de uma futura integração de botas, **não** um nível persistido/reinterpretado em save. Teleporte do owner é planejado separadamente e não desaparece por dano recusado. Não altera dano normal de queda, inventário de encantamentos, render, gateway aprovado, App ou formatos de save.

Referência de comportamento geral: [Minecraft Ender Pearl](https://www.minecraft.net/en-us/article/ender-pearl). Auditoria factual da referência oficial 1.21.1, sem código ou assets da Mojang no repositório.

Gate dedicado verifica seis focais, regressão do núcleo e feature-off. CI e testes reais do terreno não equivalem a aprovação na tela ou garantia de implementação completa.
