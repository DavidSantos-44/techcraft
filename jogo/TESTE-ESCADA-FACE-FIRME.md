# QA: escada de mão na face alta de um degrau

Abra **QA Escada de mao na face alta**, um mundo descartável em Sobrevivência.

1. A mira nasce no degrau de pedra embaixo da escada de mão. Use a escada de mão do slot 1 e clique direito para completar a primeira peça. Ande para frente contra ela para subir.
2. Na base, tente fazer o mesmo na face baixa do degrau isolado à direita. A peça não é colocada e não sai do inventário.
3. Com a picareta do slot 2, quebre o degrau de baixo da coluna (acesse pelo lado oposto da escada de mão). Cai só a peça que perdeu apoio, não o restante da coluna.

A torre atravessa a costura X=16. O exemplo reabre o mesmo v16 de antes do patch e testa a mira, subida e queda. A referência de contato é o binário oficial do Java 1.21.1: escadas de mão verificam a face em que estão apoiadas, não se todo o bloco é um cubo. Variantes de degrau invertido, canto e água não mudaram.
