# Adapter App da lava Nether V113 — QA independente

Parent `8ae371c96de5286ce92559087ca22d57cc3e376c` (runtime escopo G24).
Sem AVN1, sem G25, sem package ou mudança de main.

- Somente o caminho dedicado de T autenticado com os dois marcadores
  abre V113 pelo App. O adapter mantém Session própria, bloqueia
  conteúdo marcado de outros wrappers e usa o writer completo do App
  (player, dimensões, extras e descobertas) antes da persistência
  validada. Novo mundo/sessão comum limpa o binding da arena.
- A arena tem degrau de observação acima do fluido. Sua fonte começa
  ausente, para despejar com balde real. O probe utiliza App::use_right
  e a própria fila FluidSystem do App, 10/5/30 ticks e 7/7/3 níveis.
  O teste chama a fila diretamente para isolar o fluxo do cenário
  (não é uma medição do frame, render ou desempenho); saves/reopens
  são do App real. O controle usa água e lava comum sem marcar V113,
  a cópia sem marcador é recusada antes de trocar mundo.
- O binário render é executado sem janela, GPU ou dispositivo de
  áudio no gate, com pacote sintético apenas para validar binding;
  o .jar sintético não contém recursos Mojang; o App pode acionar seu loader
  normal, que deve cair no fallback. Não toca saves pessoais.
- Scope runtime comprovado Linux/Windows; gate do adapter separado
  precisa provar o App antes de qualquer futura promoção. Altura da
  fonte/queda, cantos Java e atraso variável não homologados.
