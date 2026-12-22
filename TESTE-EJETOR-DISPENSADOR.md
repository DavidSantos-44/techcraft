# Ejetor / dispensador — bancada candidata

Base: integração do observador 315eb83. Esta branch não é prévia geral ou
release. Fontes: [Mojang: Dropper](https://www.minecraft.net/en-us/article/block-week--dropper),
[Yarn Java 1.21.1 DispenserBlock](https://maven.fabricmc.net/docs/yarn-1.21.1%2Bbuild.3/net/minecraft/block/DispenserBlock.html),
[Yarn constantes](https://maven.fabricmc.net/docs/yarn-1.21.1%2Bbuild.3/constant-values.html).
Sem distribuição de arquivos da Mojang.

Critério de núcleo: 24 estados de bloco 660–683 (ejetor e dispensador, 6 faces,
TRIGGERED falso/verdadeiro); 2 itens 766–767, modelo local opcional; 9 slots,
uma operação a cada borda de subida com prazo de 4 ticks de jogo, manter o
prazo se o sinal cair, não repetir se o sinal continuar. Inventário cheio
não perde item. Comparator usa capacidade normalizada. Save v70 DPR1/DPT1
externo, preservando wrappers até 59 desta base; reserva de versão confirmada
para integração posterior. Reabrir pendência e validar CRC adulterado.

Cobertura de primeira fase: ejetor em chão, baú (mesmo tampa obstruída),
outro ejetor/dispensador e fornalha (inserção por face); dispensador com balde
de água/lava em célula compatível, recolher fonte, e alguns itens comuns
(sem inventar ação especial). Química, lançamento de flecha, botes, armaduras,
farinha de osso e inventários ainda não integrados ficam pendentes. Não usar
rotina de flecha do jogador artificialmente, pois ela exclui colisão com o
próprio jogador. Não afirmar paridade da trajetória física do item, ordem
global de ticks aleatórios, localização exata da quase-conectividade ou
arte/acerto visual no Acer. A branch é QA de núcleo; não está pronta para
publicação geral de dispensador enquanto as ações especiais faltarem.
