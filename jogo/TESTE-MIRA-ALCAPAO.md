# Mira no vão do alçapão

Abra o mundo descartável **QA Mira no vao do alcapao**. À frente há um baú atrás de um alçapão baixo fechado; três blocos à direita, outro atrás de um alçapão aberto.

1. Mire no centro do baú e clique com o botão direito. O baú abre, mesmo havendo folha fina no voxel à frente. Repita no outro.
2. Feche o baú e mire diretamente a madeira da folha, não o vão. O clique muda apenas o alçapão.
3. Segure o botão esquerdo mirando o baú pelo vão: a rachadura deve aparecer no baú, não no alçapão. Solte antes de quebrá-lo se quiser repetir.

A seleção usa a caixa existente de 3/16, como o alçapão de Java 1.21.1 (JAR e mapeamentos oficiais, `TrapDoorBlock.getShape`). Testes executam clique e mineração pelo App, inclusive normal da face interna e Ctrl para colocar um único bloco. Nenhuma mudança na colisão, na mira de projéteis, de entidades ou de baldes, nem no save.
