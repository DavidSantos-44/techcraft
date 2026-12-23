# QA: destino de Enderman e saque-base de pérolas

Referências primárias:
- [Ender Pearl, Minecraft](https://www.minecraft.net/en-us/article/ender-pearl): chance-base de metade para uma pérola; Saque altera o limite.
- [Enderman, Minecraft](https://www.minecraft.net/en-us/article/enderman): comportamento de evitar líquidos.
- [Java Snapshot 19w35a](https://www.minecraft.net/en-us/article/minecraft-snapshot-19w35a): correção de teleporte de Enderman para dentro d'água (MC-145587).

Problemas demonstrados no TechCraft Geral 25:
1. Quando não existe uma tabela válida da instalação local, o fallback garante uma pérola por morte. Antes, 4096 mortes no lote sem atribuição ao jogador deram 4096 pérolas, nenhuma zero.
2. O destino de teleporte verificava sólido/livre, mas água não é sólida. No seed1, a busca retornava (-4,5;33;0,5) dentro de uma plataforma totalmente submersa.

Correções: fallback 0..1 pela rolagem existente do mob e veto do corpo intersectando água real no destino. Reutiliza `fluid::water_contact(..., false)`, sem corrente ou alteração do sistema de água. Mantém ordem de tentativa, RNG do mob, busca e demais estados no seco; tabela de loot da instalação, quando convertida, continua autoritativa.

Critério e resultados Linux:
- 64 sementes em seco e 192 recusas em fonte, corrente e queda; 64/64 destinos secos no cenário misto.
- 8192 rolagens (duas atribuições): 4098 com zero, 4094 com uma; nenhuma pilha inválida.
- 128 mortes com catálogo sintético local de gravetos: não acrescenta pérolas; arquivo local idêntico.
- 9 regressões de fluido no núcleo padrão.

A distribuição é do RNG do TechCraft, não promessa de reproduzir a sequência do RNG Java. Não se afirma paridade de Saque, XP, reação a chuva, água como dano, IA completa, alcance de teleporte ou transporte de blocos neste recorte. Nenhum formato de save, código de Mojang ou asset distribuído.
