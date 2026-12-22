# Acesso S com clique de mineração e física do App

Base f02e293b, que provou poço de 106 blocos de altura, 64 sólidos,
seed0 top (165,91,52), pé (165,-15,52), água descendente
(164,-15,56), 93 voxels/duas fontes preservados. Não muda o
roteiro S existente nem o pacote Geral15, nem o gerador.

Critério App headless: criação real assíncrona modo Criativo,
spawn normal (166,84,33), voo da tecla F (estado equivalente),
sobe a altura segura e navega usando Player.update e colisão,
sem atribuir posição. Mira vertical, 64 blocos removidos
exclusivamente por break_tick real, Control desce; não remove
piso nem bloco fora do poço. Fila de fluidos e luz volta a zero
após 1.200 ticks. Compara todos os IDs do prime com referência,
exceto os 64 cortes deliberados, inclui toda água. Save pelo App
e reabertura em outro App mantém posição e água, controle
existente idêntico byte a byte. Sem GPU, sem FPS do Acer, sem
testar entrada física de teclado/mouse pela janela, sem mundo
pessoal. Se falhar, manter rota geométrica certificada e
diagnosticar a falha real, não inventar câmera ou nova fonte.

## Primeiro gate e ajuste de navegação

Windows 51006501445 criou seed0 com 2 fontes/93 writes/6 checks,
mas não subiu na vertical do spawn real. Não houve mineração.
O novo controlador busca coluna de decolagem natural no raio12,
sem quebrar copa, e reproduz o percurso de até 5 níveis por
Player.update. Reduz ganho analógico de aproximação no voo
(de 4 para 1,5, considerando 11 blocos/s). Mesmos critérios de
acesso, 64 cortes reais, água e save. Perfil teste opt1/debug0
em vez de release, pois é validação comportamental, não medida
CPU. Sem alteração da física do jogo.
