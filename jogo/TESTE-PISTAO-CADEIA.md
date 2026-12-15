# QA Pistão de 12 blocos

Abra somente **QA Pistão de 12 blocos**. Da posição inicial, avance para norte pelas quatro alavancas alinhadas em X4. Ligue e desligue cada uma:

1. **Z3, vazio:** a cabeça aparece e some sem mover nenhum bloco.
2. **Z6, 12 blocos:** toda a fileira anda uma célula, atravessando a divisa de chunk. A glowstone da ponta ilumina da posição nova. Ao desligar, a cabeça some e a fileira não volta. Salve com esse pistão ligado e reabra: não empurra pela segunda vez.
3. **Z9, 13 blocos:** a fileira inteira fica imóvel. Tire o último bloco sem desligar para verificar que o pistão tenta novamente.
4. **Z12, obsidiana:** nada se move quando o último bloco é imóvel.

A cabeça usa a colisão atual, removida quando recolhe (a física já existente deixa o jogador cair). Esta frente não inclui empurrão animado de entidades, blocos frágeis quebrando ao contato, gravidade de areia/cascalho, pistão grudento, gelatina/mel, faces verticais ou quase-conectividade. Só cubos explicitamente sem inventário/estado externo são movidos; IDs e save continuam iguais.

Referência: [Mojang, Block of the Month: Sticky Piston](https://www.minecraft.net/pt-pt/article/sticky-piston), para teto de 12, deslocamento de uma célula e limitações de materiais. A comparação de ordem de atualização Java não foi testada.

Água: a água-fonte em célula de destino continua substituível como já era no TechCraft; esta é uma regressão local, não confirmação de paridade Java.
