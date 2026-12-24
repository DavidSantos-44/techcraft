# QA: pérola expirada não é colisão

Referência primária: [Ender Pearl, Minecraft](https://www.minecraft.net/pt-br/article/ender-pearl) descreve o teleporte para o lugar onde a pérola chega. O jogador não deve ser movido para uma posição no ar apenas porque venceu o limite de vida do projétil do motor.

Reprodução no App de Geral 25, sem alterar mundo pessoal:
- Pérola disparada pelo clique direito, sem impacto, na posição interna (10,5; 154,25; 10,5).
- Ao atingir a vida-limite, o evento é `Expired`. O App anterior o tratava como impacto, mudava posição, zerava velocidade, atribuía novo pico de queda e retirava 2 pontos de vida no modo sobrevivência.
- A posição original era (2,5; 40; 2,5), vida 20. Após o evento indevido, posição da pérola e vida 18.
- Correção: ramo terminal explícito de descarte para `Pearl + Expired`. Nenhuma alteração em física, posição do impacto real, duração-limite existente, dano já implementado, gateway, geração, assets ou formato de save.

Regressão:
1. App real: três dimensões × sobrevivência/criativo (seis casos), nenhuma movimentação, dano, mudança de velocidade/pico de queda, consumo adicional ou mudança de dimensão ao expirar.
2. App real: três impactos contra parede, incluindo subsolo do Overworld (Y exibido -42), ainda consomem uma pérola e teleportam.
3. Gateway existente: vitória, ida/volta, bloqueio por parede, falso bloco, reabertura de dois destinos permanecem nas três provas.
4. Windows: configurações render base e render cumulativa. Não há afirmação de paridade do dano de teleporte, duração de voo ou stasis chamber nesta etapa. Tais comportamentos precisam de auditoria separada da versão Java 1.21.1.

Sem código ou assets da Mojang distribuídos.
