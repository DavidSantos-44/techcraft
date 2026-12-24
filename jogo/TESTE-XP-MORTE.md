# Experiência ao morrer

Abra `Iniciar-teste-do-xp.cmd`. O atualizador está desligado.

Abra cada mundo na prévia separada do jogo principal. Você já começa
ferido e no fundo do tanque. Espere sem nadar até a tela de morte
(cerca de 16 segundos), depois clique Renascer.

1. "QA XP morte 1 - nivel dez": a barra recomeça vazia na passarela.
   Espere dois segundos na passarela, depois volte e pegue os orbes. Deve chegar ao nível 5, quase
   no 6 (70 pontos); na versão anterior da bancada chegava ao nível 7.
   Se quiser, salve e reabra antes de buscar os orbes. Devem existir uma
   única vez, sem voltar após recolher.
2. "QA XP morte 2 - progresso sem nivel": a barra inicial está quase
   cheia até o nível 1. Após morrer, nenhum orbe deve ficar no fundo.

Estas bancadas testam somente XP; nenhum ativo externo é necessário.

## Renascer perto dos orbes

Em **QA orbes com respawn perto**, você volta para a passarela perto do
local da morte. Aguarde dois segundos na passarela e volte ao tanque.
Os orbes devem ter pousado no piso, não sumido por baixo dele.
A coleta acontece uma vez, após o atraso. Este mundo também é descartável.
