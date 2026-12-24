# QA: portão na costura
Abra `Iniciar-teste-do-portao.cmd`. O atualizador está desligado.
Abra **QA Portao na costura** no pacote isolado, não no seu mundo principal.

1. Você nasce mirando o portão alinhado com as cercas (X=16, Z=7). Os braços encostam nos postes. Fechado, bloqueia a passagem.
2. Clique com o botão direito e ande pelo portão. A passagem é livre e os braços continuam presos aos postes.
3. Volte e vire para a outra montagem (X=16, Z=11). A cerca ao lado está perpendicular: não deve criar braço em direção ao portão, aberto nem fechado.

A linha X=16 é fronteira de chunks. Referência: [correção MC-9565, Mojang](https://www.minecraft.net/en-us/article/minecraft-snapshot-17w16b).
