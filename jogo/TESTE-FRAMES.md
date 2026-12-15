# Medir a meta de 180 FPS no Acer
O modo de captura não troca o preset, a resolução nem o conteúdo.
Um executável comum continua sem gravar captura. O launcher da
prévia Windows liga TECHCRAFT_FRAME_TRACE=1 só para esse processo.

Crie um mundo Criativo separado com seed 10972397103727567392. Use
**Bonito**, raio 6 e sombra 1280. Faça uma passagem de voo perto de
X316/Z−246 rumo a X379/Z−231, com o F3 fechado. Saia pelo menu;
o diretório do teste recebe techcraft-frames-...csv e ...-resumo.txt.
Uma segunda partida pela mesma rota com F3 aberto permite comparar
o custo do painel, sem misturar as duas condições no resumo. Para
comparar builds, mantenha modo de tela, resolução, rota e preset.

A captura guarda até 7.200 frames, incluindo espera entre redraws
e picos de verdade, mas exclui pausa, menu, interface aberta,
troca de mundo e falta de foco. Quando fecha a janela grava tudo,
sem rede. Cada duração é atribuída ao frame anterior que executou
as etapas; draw_cpu não é tempo de GPU. HUD total inclui entidades
e viewmodel (os dois também aparecem em campos separados).
A meta 180 FPS equivale a 5,5556 ms; o resumo traz contagem de
violações, p50/p95/p99 e máximo por condição. Não confundir a
média móvel do F3 com esses percentis.

O cache da consulta de bioma da câmera preserva a resposta exata.
Na VM, seis consultas por quadro, 1.200 amostras por modo:
parado p95 0,00619→0,00003 ms; mudando de coluna
p95 0,01038→0,00174 ms. É medição isolada de CPU, não de FPS.
A captura não grava no disco entre frames e não aloca o buffer
quando desligada.
