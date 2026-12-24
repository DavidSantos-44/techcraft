# Som do balde: duas bancadas descartáveis

Abra a prévia na pasta extraída, separada do TechCraft principal.
Os dois mundos desta pasta não são seus saves. Ambos começam no modo
Sobrevivência, com os baldes na barra rápida. Use clique direito.
Tire o mudo e deixe o volume de efeitos ligado. Não é preciso ouvir
som na hora de trocar de slot; escute apenas a ação do balde.

1. Mundo "QA som do balde 1 - agua e lava"
   - Pedra no meio: com o balde vazio (slot 1), mire na pedra e clique.
     Nada deve acontecer nem tocar. Julgue o clique, não os passos.
   - Bacia clara à esquerda: suba na borda e mire para baixo, no meio.
     Recolha a água; deve tocar um som curto. Mire no piso dentro da
     bacia e devolva; deve tocar outro, sem espalhar pela sala.
   - Bacia dourada à direita: use o balde vazio no slot 2. Recolha e
     devolva a lava do mesmo jeito, sem entrar na bacia.
2. Mundo "QA som do balde 2 - Nether"
   - Bacia clara vazia: suba na borda. Coloque a água do slot 1 mirando
     o piso dentro da bacia. Deve chiar, gastar o balde e não deixar água.
   - Bacia dourada com caldeirão: use o slot 2 e mire no caldeirão.
     Deve tocar o despejo, encher e manter a água. Clique novamente com
     o mesmo balde agora vazio: deve tocar o recolhimento.

## Som original e fallback

A prévia não inclui sons da Mojang. Se o Minecraft Java estiver instalado pelo
launcher na pasta padrão do Windows, o TechCraft encontra os arquivos sozinho
em `%APPDATA%\.minecraft\assets`, sem copiar nada. O `jogo.log` indica qual
pacote foi selecionado e quais sons ficaram no fallback do TechCraft.

Só se o Java estiver em outro local, aponte `SONS_MINECRAFT` para a pasta
`assets` que contém `indexes` e `objects` antes de abrir o iniciador.
Para comparar com o som próprio do TechCraft, defina `SONS_MINECRAFT=off`
no processo antes de abrir. O iniciador da prévia desliga o atualizador.
Não copie saves originais para esta pasta.
