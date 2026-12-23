# Seed de borda de relight: A/B isolado de prova de nascentes

Perfil da coorte real (seed 0, 169 chunks e dez chegadas): 125.150
computes de luz, 20.082 ms de duração da prova. A etapa de semeadura
de borda consumiu 11.555 ms, a maior parte da prova, seguida por
propagação do céu (1.642 ms). Não é medição de FPS.

Candidato somente na bancada: conserva ordem do perímetro e de cada
direção X-, X+, Z-, Z+, Y-, Y+. Remove array temporário de direções e
mantém níveis da célula em locais antes de escrevê-los. Cada consulta
à casca e cada push de fila permanecem na mesma ordem. O solver, sua
regra de atenuação, a pilha de propagação e a janela de tempo não
mudam. Sem cache, sem ativação padrão.

Critérios:
- Três chunks reais incluindo origem negativa, entradas iniciais
  parciais e callback rastreado: ordem/número de consultas, dois
  buffers e duas filas por chunk devem ser idênticos.
- Dez chegadas reais em cada lado A/B; comparação da coorte, SHA256 de
  todos blocos e ambos canais de luz finais em ambos mundos, número
  de ticks e controle oeste NoContainedSpring. P50 apenas da etapa
  dominante pelo menos 15% menor.
- As durações de prova incluem instrumentos/digest, não são FPS.
  O número de computes completos no A/B pode variar porque o
  orçamento de luz é temporal; não implica mudar orçamento ou
  ordenar diferentemente as chamadas dentro de uma unidade.
  Nenhuma promessa de cadência de publicação no mesmo wall time.
