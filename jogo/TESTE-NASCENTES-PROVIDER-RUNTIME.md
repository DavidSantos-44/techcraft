# Canal regional das nascentes (QA, não ativado no jogo comum)

O canal recebe snapshots de decisões previamente certificados. A prova
real da coorte seed 0 (25 + 25 chunks, 10 provas de chegada) permanece
fora do App; o worker novo não calcula uma única prova, nem gera terreno.
Ready carrega a cópia de um chunk já certificado; Pending e Veto nunca
retornam chunk, nem recorrem ao gerador seco/comum. A fila de pedidos, a
de respostas e os pedidos em voo têm limites explícitos (16 tickets,
filas de 18). Cada decisão anterior está congelada por identidade
do mundo/seed/perfil/receita; publicação de revisão estrangeira,
repetida ou que substitui Ready/Veto é rejeitada. A época do streamer e
o serial protegem contra resposta cancelada, recarregamento e repetição
de uma mesma posição. A resposta Pending retira o pedido de in-flight;
no planner, posição pendente só volta ao plano após nova revisão, se
ficou residente/foi editada ou se saiu e reentrou na região. Veto
não acorda com nova revisão. Prime só ativa chunks residentes quando
esse perfil QA está instalado, sem gerar fallback no frame.

Provas executáveis em Windows/Linux pelo workflow desta branch:
- core: filas, identidade, revisão, cancelamento, duplicação, planner
  com editado prioritário e custo isolado de 256 frames/169 posições
  (raio 6), sem worker/GPU/mesh;
- App: coorte certificada antes da instalação, 25 pedidos Pending
  drenados, 64 frames sem reemissão; publicação estrangeira não
  acorda a fila, revisão válida admite 25 chegadas/malhas via
  plan_streaming/insert_ready reais; 1.325 ticks com histórico de água,
  luz superficial e metadados comparados ao controle; prime desconhecido
  não cria terreno; troca de save da mesma seed desconecta o canal.
- App: cenário sintético de controle do transporte exercita cancelamento,
  retorno à mesma posição, Veto e ausência de fallback. Não representa
  uma prova de terreno original.
- modo comum: os mesmos testes de geração/streaming e água aprovadas,
  sem feature. Nenhuma física ou formato de save mudou.

Apenas a feature QA compila este estado opcional. O construtor que
instala um snapshot no App e o produtor de snapshots ainda pertencem
à bancada de testes. Nenhum menu/env novo ativa o provider, e o save
normal não reata identidade ao reabrir; a prova SPR2 anterior continua
uma fixture, não um formato novo. Portal do Nether não é autorizado
nesta sessão finita de QA (a rota pode prime/gerar synchronous em
região desconhecida); a rota comum está intacta. Não existe ainda
frequência original Java comprovada ou solução de streaming ilimitado:
uma publicação futura precisa ser certificada fora do frame e
vinculada com um perfil persistido/verificado. As medidas relatam só
CPU da VM em trabalho isolado, nunca FPS/GPU do Acer.
